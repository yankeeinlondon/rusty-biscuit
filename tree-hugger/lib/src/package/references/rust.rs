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
use std::sync::{Arc, Mutex};

use rayon::prelude::*;
use tree_sitter::Tree;

use super::config::ConfigLimit;
use super::resolver::{
    DisabledResolver, Lookup, MemberSite, PackageResolver, ResolutionLimit, ResolverContext, RouteStep, Target, UseSite,
};
use crate::package::manifest::load_cargo_manifest;
use crate::shared::{Occurrence, SymbolRecord, SymbolRef, SymbolScope};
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
}

pub(crate) struct RustResolver {
    paths: Vec<PathBuf>,
    by_path: HashMap<PathBuf, usize>,
    facts: Vec<Arc<FileFacts>>,
    /// Item and member records by name-token start: in-file qualified names.
    records: Vec<HashMap<u32, String>>,
    graph: Graph,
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
    if let Some(limit) = cx.config.unreadable.iter().find(|limit| limit.path.file_name().is_some_and(|name| name == "Cargo.toml")) {
        return Box::new(DisabledResolver { limits: vec![limit.clone()] });
    }
    let manifest = match cx.config.get("Cargo.toml") {
        None => None,
        Some(file) => match load_cargo_manifest(&file.path, &file.bytes) {
            Ok(manifest) => Some(manifest),
            Err(error) => return Box::new(DisabledResolver { limits: vec![ConfigLimit::from_manifest_error(&error)] }),
        },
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
                    let cands = self.resolve_path(&cx, module, path, facts::TYPE, None, 0);
                    match self.single(&cands) {
                        Some(Res::Item { file, local, index, .. }) if self.item(file, local, index).kind.is_type() => {
                            Some((file, self.item(file, local, index).name_start))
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

    /// The single non-limit resolution of `cands`, if there is exactly one.
    fn single(&self, cands: &[Cand]) -> Option<Res> {
        let mut found: Option<&Res> = None;
        for cand in cands {
            if matches!(cand.res, Res::Limit(_)) {
                return None;
            }
            match found {
                Some(known) if self.key(known) == self.key(&cand.res) => {}
                Some(_) => return None,
                None => found = Some(&cand.res),
            }
        }
        found.cloned()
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
        if let Some(limit) = cands.iter().find_map(|cand| match cand.res {
            Res::Limit(limit) => Some(limit),
            _ => None,
        }) {
            return Lookup::Limited(limit);
        }
        let mut distinct: Vec<&Cand> = Vec::new();
        for cand in &cands {
            if !distinct.iter().any(|known| self.key(&known.res) == self.key(&cand.res)) {
                distinct.push(cand);
            }
        }
        match distinct.as_slice() {
            [] => Lookup::Missing,
            [one] if one.res == Res::Extern => Lookup::Missing,
            [one] => match self.target(&one.res) {
                Some(target) => Lookup::Unique { target, route: one.route.clone() },
                None => Lookup::Limited(ResolutionLimit::UnsupportedForm),
            },
            many if many.iter().any(|cand| cand.cfg) => Lookup::Limited(ResolutionLimit::ConditionalDeclaration),
            _ => Lookup::Limited(ResolutionLimit::AmbiguousBinding),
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
        let syntax = Arc::new(SiteSyntax { tree, facts });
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

impl PackageResolver for RustResolver {
    fn resolve(&self, site: &UseSite<'_>, occurrence: &Occurrence) -> Lookup {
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
        let form = members::written_form(node, source);
        let cx = self.site_cx(file, site, &syntax.facts);
        self.across(file, &syntax.facts, span.start_byte, |module| self.resolve_form(&cx, module, &syntax, source, node, &form))
    }

    fn resolve_relation(&self, site: &UseSite<'_>, record: &SymbolRecord, target: &SymbolRef) -> Lookup {
        let Some(&file) = self.by_path.get(site.path) else { return Lookup::Limited(ResolutionLimit::ModuleNotInTree) };
        let Some(syntax) = self.site_syntax(site) else { return Lookup::Limited(ResolutionLimit::UnsupportedForm) };
        let written = target.name.split('<').next().unwrap_or_default().trim();
        let segments: Vec<String> = written.split("::").map(|part| part.trim().to_string()).collect();
        if !segments.iter().all(|segment| segment.is_empty() || facts::is_identifier(segment)) {
            return Lookup::Limited(ResolutionLimit::UnsupportedForm);
        }
        let declaration = &record.source.declaration_span;
        // Where the clause is written: the declaration itself for a
        // supertrait, else each `impl` block naming the trait for it.
        let mut bytes: Vec<u32> = Vec::new();
        let is_trait_record = record.kind == crate::shared::SymbolKindV2::Trait;
        if is_trait_record {
            bytes.push(declaration.start_byte);
        } else {
            for module in &syntax.facts.modules {
                for block in &module.impls {
                    let names_trait = block.trait_path.as_ref().is_some_and(|path| *path == segments);
                    let contains = block.span.0 <= declaration.start_byte && declaration.end_byte <= block.span.1;
                    let for_type = block.self_path.as_ref().and_then(|path| path.last()).is_some_and(|last| *last == record.identity.name);
                    if names_trait && (contains || for_type) {
                        bytes.push(block.span.0);
                    }
                }
            }
        }
        let cx = self.site_cx(file, site, &syntax.facts);
        let answers: Vec<Lookup> = bytes
            .into_iter()
            .map(|byte| {
                self.across(file, &syntax.facts, byte, |module| {
                    self.conclude(self.resolve_path(&cx, module, &segments, facts::TYPE, None, 0))
                })
            })
            .collect();
        match answers.split_first() {
            None => Lookup::Limited(ResolutionLimit::UnsupportedForm),
            Some((first, rest)) if rest.iter().all(|other| other == first) => first.clone(),
            Some(_) => Lookup::Limited(ResolutionLimit::AmbiguousBinding),
        }
    }

    fn member_sites(&self, site: &UseSite<'_>) -> Vec<MemberSite> {
        let Some(syntax) = self.site_syntax(site) else { return Vec::new() };
        let file = self.by_path.get(site.path).copied();
        self.member_sites_of(file, Some(site), &syntax, site.source.source())
    }

    fn member_names(&self, path: &Path) -> Vec<String> {
        self.by_path.get(path).map(|&file| self.facts[file].member_names.iter().cloned().collect()).unwrap_or_default()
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
