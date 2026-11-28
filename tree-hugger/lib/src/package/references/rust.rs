//! The Rust package resolver: crate roots from `Cargo.toml`, each root's
//! module tree, and name, path, glob and member lookups over them.
//!
//! What it proves and what it reports as limited is the Rust row of the
//! resolution table in `tree-hugger/docs/blast-radius.md`. Every lookup
//! collects all candidate bindings (direct declarations and named imports
//! before globs, per namespace) and proves only a single one; a
//! conditional, ambiguous or unmodeled route is a [`ResolutionLimit`].

mod crates;
mod facts;
mod lookup;
mod members;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use rayon::prelude::*;
use tree_sitter::Tree;

use super::config::ConfigLimit;
use super::resolver::{
    ImplClause, Lookup, PackageResolver, ResolutionLimit, ResolverContext, RouteStep, Target, UseSite,
};
use crate::package::manifest::load_cargo_manifest;
use crate::shared::{Occurrence, SymbolRecord, SymbolRef, SymbolScope};
use lookup::SiteScope;
use crates::Graph;
use facts::FileFacts;

/// A declaration's input and name-token start: how its record is found.
type DeclKey = (usize, u32);

/// What a written name or path segment binds to.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Res {
    /// A module item; `module` is the module node it was found in.
    Item { file: usize, local: usize, index: usize, module: usize },
    /// An enum variant of the item at `(file, local, index)`.
    Variant { file: usize, local: usize, index: usize, variant: usize },
    /// An associated item of an `impl` block or trait.
    Assoc { file: usize, name_start: u32, return_type: Option<String> },
    Field { file: usize, name_start: u32 },
    Module(usize),
    /// Something outside the package: another crate, the standard library,
    /// the prelude or a primitive.
    Extern,
    Limit(ResolutionLimit),
}

/// One candidate binding with the route that reached it.
#[derive(Debug, Clone)]
struct Cand {
    res: Res,
    ns: u8,
    route: Vec<RouteStep>,
    cfg: bool,
}

impl Cand {
    fn limit(limit: ResolutionLimit) -> Self {
        Self { res: Res::Limit(limit), ns: facts::ANY, route: Vec::new(), cfg: false }
    }

    fn of(res: Res, ns: u8) -> Self {
        Self { res, ns, route: Vec::new(), cfg: false }
    }
}

/// An associated item of an `impl` block, indexed by the self type.
#[derive(Debug, Clone)]
struct ImplMember {
    file: usize,
    name: String,
    name_start: u32,
    return_type: Option<String>,
    cfg: bool,
    trait_name: Option<String>,
}

/// A use site's parse and facts, memoized by source hash.
struct SiteSyntax {
    tree: Tree,
    facts: FileFacts,
    local_impl_owners: OnceLock<HashMap<u32, u32>>,
}

pub(crate) struct RustResolver {
    paths: Vec<PathBuf>,
    by_path: HashMap<PathBuf, usize>,
    facts: Vec<Arc<FileFacts>>,
    /// Item and member records by name-token start: in-file qualified names.
    records: Vec<HashMap<u32, String>>,
    graph: Graph,
    config_limit: Option<ConfigLimit>,
    impls: HashMap<DeclKey, Vec<ImplMember>>,
    /// Member names some `impl` block declares for a self type that could
    /// not be resolved: a member lookup by such a name is not provable.
    unplaced_members: HashSet<String>,
    /// Names trait items declare: a type may have them through a default
    /// method or a blanket impl the index does not place.
    trait_members: HashSet<String>,
    macros: HashSet<String>,
    sites: Mutex<HashMap<String, Arc<SiteSyntax>>>,
    /// Input source hashes: a use site with its input's bytes needs no
    /// overlay.
    hashes: Vec<String>,
    memo: Mutex<lookup::Memo>,
}

pub(crate) fn build(cx: &ResolverContext<'_>) -> Box<dyn PackageResolver> {
    let (manifest, config_limit) = if let Some(limit) = cx.config.unreadable.iter().find(|limit| {
        limit.path.file_name().is_some_and(|name| name == "Cargo.toml")
    }) {
        (None, Some(limit.clone()))
    } else if let Some(file) = cx.config.get("Cargo.toml") {
        match load_cargo_manifest(&file.path, &file.bytes) {
            Ok(manifest) => (Some(manifest), None),
            Err(error) => (None, Some(ConfigLimit::from_manifest_error(&error))),
        }
    } else {
        (None, None)
    };
    let facts: Vec<Arc<FileFacts>> = cx
        .files
        .par_iter()
        .map(|input| {
            let source = input.source.source();
            Arc::new(facts::parse(source).map(|tree| facts::extract(&tree, source)).unwrap_or_default())
        })
        .collect();
    let records = cx
        .files
        .iter()
        .map(|input| {
            input
                .index
                .symbols
                .iter()
                .filter(|record| record.scope != SymbolScope::Local)
                .filter_map(|record| {
                    let start = record.source.name_span.as_ref()?.start_byte;
                    Some((start, record.identity.qualified_name.clone()))
                })
                .collect()
        })
        .collect();
    let paths: Vec<PathBuf> = cx.files.iter().map(|input| input.path.to_path_buf()).collect();
    let path_refs: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
    let graph = match &manifest {
        Some(manifest) => crates::build(manifest, &cx.scope.root, &path_refs, &facts),
        None => Graph::default(),
    };
    let mut resolver = RustResolver {
        by_path: paths.iter().enumerate().map(|(at, path)| (path.clone(), at)).collect(),
        paths,
        facts,
        records,
        graph,
        config_limit,
        impls: HashMap::new(),
        unplaced_members: HashSet::new(),
        trait_members: HashSet::new(),
        macros: HashSet::new(),
        sites: Mutex::new(HashMap::new()),
        hashes: cx.files.iter().map(|input| input.source.hash().to_string()).collect(),
        memo: Mutex::new(HashMap::new()),
    };
    resolver.index_members();
    Box::new(resolver)
}

impl RustResolver {
    /// Places every `impl` block's members under its resolved self type.
    fn index_members(&mut self) {
        for facts in &self.facts {
            for module in &facts.modules {
                for item in &module.items {
                    if item.kind == facts::ItemKind::Trait {
                        self.trait_members.extend(item.members.iter().map(|member| member.name.clone()));
                    }
                    if item.kind == facts::ItemKind::Macro {
                        self.macros.insert(item.name.clone());
                    }
                }
            }
        }
        let mut placed: HashMap<(usize, u32), Option<DeclKey>> = HashMap::new();
        let cx = lookup::Cx::new(None, Some(&self.memo));
        for module in 0..self.graph.mods.len() {
            let node = &self.graph.mods[module];
            let (file, local) = (node.file, node.local);
            for block in &self.facts[file].modules[local].impls {
                let Some(first) = block.members.first() else { continue };
                let owner = block.self_path.as_ref().and_then(|path| {
                    let scope = SiteScope { facts: &self.facts[file], byte: block.start };
                    let cands = self.resolve_path(&cx, module, path, facts::TYPE, Some(&scope), 0);
                    match self.binding(&cands) {
                        Ok(Some(Cand { res: Res::Item { file, local, index, .. }, .. })) if self.item(*file, *local, *index).kind.is_type() => {
                            Some((*file, self.item(*file, *local, *index).name_start))
                        }
                        _ => None,
                    }
                });
                let slot = placed.entry((file, first.name_start)).or_insert(owner);
                if *slot != owner {
                    *slot = None;
                }
            }
        }
        for facts_at in 0..self.facts.len() {
            for module in &self.facts[facts_at].modules {
                for block in &module.impls {
                    let Some(first) = block.members.first() else { continue };
                    let trait_name = block.trait_path.as_ref().and_then(|path| path.last().cloned());
                    match placed.get(&(facts_at, first.name_start)).copied().flatten() {
                        Some(owner) => {
                            let entry = self.impls.entry(owner).or_default();
                            for member in &block.members {
                                entry.push(ImplMember {
                                    file: facts_at,
                                    name: member.name.clone(),
                                    name_start: member.name_start,
                                    return_type: member.type_text.clone(),
                                    cfg: member.cfg || block.cfg,
                                    trait_name: trait_name.clone(),
                                });
                            }
                        }
                        // Outside the package, unprovable, or in no module
                        // tree: a lookup by these names proves nothing.
                        None => self.unplaced_members.extend(block.members.iter().map(|member| member.name.clone())),
                    }
                }
            }
        }
    }

    fn item(&self, file: usize, local: usize, index: usize) -> &facts::Item {
        &self.facts[file].modules[local].items[index]
    }

    /// One binding after comparing routes to the same declaration. Prefer a
    /// route that can supply the binding in every configuration.
    fn binding<'a>(&self, cands: &'a [Cand]) -> Result<Option<&'a Cand>, ResolutionLimit> {
        let Some(first) = cands.first() else { return Ok(None) };
        let distinct = cands.iter().skip(1).any(|cand| match (&first.res, &cand.res) {
            // Equal limits can name different declarations the resolver does
            // not index, such as a gated and a definite block-local type.
            (Res::Limit(left), Res::Limit(right)) => left != right || first.cfg || cand.cfg,
            (left, right) => self.key(left) != self.key(right),
        });
        if distinct && cands.iter().any(|cand| cand.cfg) {
            return Err(ResolutionLimit::ConditionalDeclaration);
        }
        if let Some(limit) = cands.iter().find_map(|cand| match cand.res {
            Res::Limit(limit) => Some(limit),
            _ => None,
        }) {
            return Err(limit);
        }
        if distinct {
            return Err(ResolutionLimit::AmbiguousBinding);
        }
        Ok(Some(cands.iter().find(|cand| !cand.cfg).unwrap_or(first)))
    }

    /// The declaration identity of a resolution, for deduplication.
    fn key(&self, res: &Res) -> Option<DeclKey> {
        match res {
            Res::Item { file, local, index, .. } => Some((*file, self.item(*file, *local, *index).name_start)),
            Res::Variant { file, local, index, variant } => {
                Some((*file, self.item(*file, *local, *index).members[*variant].name_start))
            }
            Res::Assoc { file, name_start, .. } | Res::Field { file, name_start } => Some((*file, *name_start)),
            Res::Module(module) => {
                Some(self.graph.mods[*module].decl.unwrap_or((usize::MAX, self.graph.root_of(*module) as u32)))
            }
            Res::Extern => Some((usize::MAX, u32::MAX)),
            Res::Limit(_) => None,
        }
    }

    /// The lookup `cands` proves: one package declaration, nothing in the
    /// package, or the limit that stops a proof.
    fn conclude(&self, cands: Vec<Cand>) -> Lookup {
        match self.binding(&cands) {
            Ok(None) | Ok(Some(Cand { res: Res::Extern, .. })) => Lookup::Missing,
            Ok(Some(one)) => match self.target(&one.res) {
                Some(target) => Lookup::Unique { target, route: one.route.clone() },
                None => Lookup::Limited(ResolutionLimit::UnsupportedForm),
            },
            Err(limit) => Lookup::Limited(limit),
        }
    }

    fn target(&self, res: &Res) -> Option<Target> {
        let (file, start) = self.key(res)?;
        let qualified_name = self.records.get(file)?.get(&start)?.clone();
        Some(Target { path: self.paths[file].clone(), qualified_name })
    }

    /// The parse and facts of `site`'s source.
    fn site_syntax(&self, site: &UseSite<'_>) -> Option<Arc<SiteSyntax>> {
        let hash = site.source.hash();
        if let Some(found) = self.sites.lock().ok()?.get(hash) {
            return Some(found.clone());
        }
        let source = site.source.source();
        let tree = facts::parse(source)?;
        let facts = facts::extract(&tree, source);
        let syntax = Arc::new(SiteSyntax { tree, facts, local_impl_owners: OnceLock::new() });
        self.sites.lock().ok()?.insert(hash.to_string(), syntax.clone());
        Some(syntax)
    }

    /// The lookup context of a use site in input `file`: the shared memo when
    /// the site holds its input's bytes, else an overlay of its own facts.
    fn site_cx<'a>(&'a self, file: usize, site: &UseSite<'_>, facts: &'a FileFacts) -> lookup::Cx<'a> {
        let mut cx = if self.hashes[file] == site.source.hash() {
            lookup::Cx::new(None, Some(&self.memo))
        } else {
            lookup::Cx::new(Some((file, facts)), None)
        };
        cx.site = Some(facts);
        cx
    }

    /// The module nodes the code at `byte` of `site` lives in: one per
    /// crate (and module route) reaching its file.
    fn positions(&self, file: usize, facts: &FileFacts, byte: u32) -> Result<Vec<usize>, ResolutionLimit> {
        let inline = &facts.modules[facts.module_at(byte)].inline;
        let roots = self.graph.at.get(&(file, 0)).cloned().unwrap_or_default();
        if roots.is_empty() {
            return Err(if self.graph.ambiguous.contains(&file) {
                ResolutionLimit::AmbiguousModuleRoute
            } else {
                ResolutionLimit::ModuleNotInTree
            });
        }
        let mut found = Vec::new();
        for root in roots {
            let mut module = root;
            for name in inline {
                let children = self.graph.mods[module].children.get(name).map(Vec::as_slice).unwrap_or_default();
                match children {
                    [(crates::Child::Mod(child), _, _)] => module = *child,
                    [(crates::Child::Limit(limit), _, _)] => return Err(*limit),
                    [] => return Err(ResolutionLimit::ModuleNotInTree),
                    _ => return Err(ResolutionLimit::ConditionalDeclaration),
                }
            }
            found.push(module);
        }
        Ok(found)
    }

    /// Runs `at` in every module position of `byte` and keeps an answer
    /// only when all agree.
    fn across(&self, file: usize, facts: &FileFacts, byte: u32, at: impl Fn(usize) -> Lookup) -> Lookup {
        let positions = match self.positions(file, facts, byte) {
            Ok(positions) => positions,
            Err(limit) => return Lookup::Limited(limit),
        };
        let mut answers = positions.into_iter().map(at);
        let Some(first) = answers.next() else { return Lookup::Limited(ResolutionLimit::ModuleNotInTree) };
        let same = |left: &Lookup, right: &Lookup| match (left, right) {
            (Lookup::Unique { target: a, .. }, Lookup::Unique { target: b, .. }) => a == b,
            _ => left == right,
        };
        for other in answers {
            if !same(&first, &other) {
                return Lookup::Limited(ResolutionLimit::AmbiguousModuleRoute);
            }
        }
        first
    }
}

/// A relation target's written path without generic arguments
/// (`geo::Shape` in `geo::Shape<u8>`).
fn relation_segments(target: &SymbolRef) -> Vec<String> {
    let written = target.name.split('<').next().unwrap_or_default().trim();
    written.split("::").map(|part| part.trim().to_string()).collect()
}

impl PackageResolver for RustResolver {
    fn resolve(&self, site: &UseSite<'_>, occurrence: &Occurrence) -> Lookup {
        if self.config_limit.is_some() {
            return Lookup::Limited(ResolutionLimit::UnsupportedConfig);
        }
        let Some(&file) = self.by_path.get(site.path) else { return Lookup::Limited(ResolutionLimit::ModuleNotInTree) };
        let Some(syntax) = self.site_syntax(site) else { return Lookup::Limited(ResolutionLimit::UnsupportedForm) };
        let source = site.source.source();
        let span = &occurrence.span;
        let Some(node) = syntax
            .tree
            .root_node()
            .descendant_for_byte_range(span.start_byte as usize, span.end_byte as usize)
            .filter(|node| node.start_byte() == span.start_byte as usize && node.end_byte() == span.end_byte as usize)
        else {
            return Lookup::Limited(ResolutionLimit::UnsupportedForm);
        };
        if occurrence.field_use.is_some() {
            return self.resolve_field(file, site, &syntax, source, node);
        }
        let form = members::written_form(node, source);
        let cx = self.site_cx(file, site, &syntax.facts);
        self.across(file, &syntax.facts, span.start_byte, |module| self.resolve_form(&cx, module, &syntax, source, node, &form))
    }

    fn resolve_relation(&self, site: &UseSite<'_>, record: &SymbolRecord, target: &SymbolRef) -> Lookup {
        self.resolve_impl_path(site, record.source.declaration_span.start_byte, &relation_segments(target))
    }

    fn impl_clauses(&self, site: &UseSite<'_>) -> &[ImplClause] {
        self.by_path.get(site.path).map_or(&[], |&file| &self.facts[file].impl_clauses)
    }

    fn resolve_impl_path(&self, site: &UseSite<'_>, byte: u32, path: &[String]) -> Lookup {
        if self.config_limit.is_some() {
            return Lookup::Limited(ResolutionLimit::UnsupportedConfig);
        }
        let Some(&file) = self.by_path.get(site.path) else { return Lookup::Limited(ResolutionLimit::ModuleNotInTree) };
        if !path.iter().all(|segment| segment.is_empty() || facts::is_identifier(segment)) {
            return Lookup::Limited(ResolutionLimit::UnsupportedForm);
        }
        let syntax;
        let facts = if self.hashes[file] == site.source.hash() {
            self.facts[file].as_ref()
        } else {
            let Some(overlay) = self.site_syntax(site) else { return Lookup::Limited(ResolutionLimit::UnsupportedForm) };
            syntax = overlay;
            &syntax.facts
        };
        let cx = self.site_cx(file, site, facts);
        self.across(file, facts, byte, |module| {
            let scope = SiteScope { facts, byte };
            self.conclude(self.resolve_path(&cx, module, path, facts::TYPE, Some(&scope), 0))
        })
    }

    fn local_impl_owner(&self, site: &UseSite<'_>, self_name: u32) -> Option<u32> {
        let syntax = self.site_syntax(site)?;
        let owners = syntax.local_impl_owners.get_or_init(|| {
            crate::file::parents::with_parent_index(&syntax.tree, || {
                crate::file::tree_file::rust_local_impl_owners(
                    syntax.tree.root_node(), site.source.source(), &site.index.symbols,
                )
            })
        });
        owners.get(&self_name).copied()
    }

    fn config_limits(&self) -> Vec<ConfigLimit> {
        self.config_limit.iter().cloned().collect()
    }

    fn exposed_names(&self, target: &Target) -> Vec<String> {
        let cx = lookup::Cx::new(None, Some(&self.memo));
        let mut names: Vec<String> = Vec::new();
        for module in 0..self.graph.mods.len() {
            let node = &self.graph.mods[module];
            for entry in &self.facts[node.file].modules[node.local].uses {
                let facts::UseKind::Named { name } = &entry.kind else { continue };
                if entry.block.is_some() || entry.path.last() == Some(name) || names.contains(name) {
                    continue;
                }
                let cands = self.resolve_path(&cx, module, &entry.path, facts::ANY, None, 0);
                if let Lookup::Unique { target: found, .. } = self.conclude(cands)
                    && found == *target
                {
                    names.push(name.clone());
                }
            }
        }
        names
    }
}
