//! The TypeScript/JavaScript package resolver.
//!
//! A written reference is proven when one route binds it: an ESM import
//! (named, default, namespace), a literal unshadowed `require` (its
//! namespace, a destructured member or a statically named member), named and
//! wildcard re-exports followed until a cycle, local `export` lists,
//! definite CommonJS export objects, and member access through `this` in a
//! declared class, a written TypeScript type, or a construction in a binding
//! the file never reassigns.
//! Specifiers resolve against the captured files only: relative paths with
//! extension, TypeScript-substitution and `index` probing, `tsconfig.json`
//! (`jsconfig.json` for JavaScript importers when present) `baseUrl` and
//! `paths`, and the package's own name through `package.json` `exports`.
//! Everything else is a [`ResolutionLimit`]. User contract:
//! `tree-hugger/docs/blast-radius.md`.

mod facts;
mod specifier;
mod tsconfig;

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use facts::{Exported, FileFacts, ImportKind, Loader, LocalValue, Receiver};
use specifier::{ExportMatch, Probe};
use tsconfig::TsConfig;

use super::config::ConfigLimit;
use super::resolver::{self, Lookup, PackageResolver, ResolutionLimit, ResolverContext, RouteKind, RouteStep, Target, UseSite};
use crate::file::source_file::SourceFile;
use crate::package::manifest::{ExportCondition, NodeExports, load_node_manifest};
use crate::shared::{
    Confidence, FileSymbolIndex, Occurrence, ProgrammingLanguage, ReexportCoverageState, ReexportEvidence, ReexportForm, SymbolKindV2,
    SymbolRecord, SymbolRef, SymbolScope, TextSpan,
};

/// Re-export chains longer than this are not followed.
const MAX_HOPS: usize = 64;

struct Module {
    path: PathBuf,
    typescript: bool,
    source: SourceFile,
    index: FileSymbolIndex,
}

/// The `paths`/`baseUrl` configuration one importer language reads.
enum Aliases {
    None,
    Config(TsConfig),
    /// The configuration is unusable: bare specifiers are not proven.
    /// Relative specifiers never consult `paths` or `baseUrl`, so their
    /// proofs stand.
    Limited,
}

/// The package's own name and `exports`.
enum SelfName {
    None,
    Package { name: String, exports: NodeExports },
    Limited,
}

type FactsKey = (ProgrammingLanguage, bool, String);

struct EcmaResolver {
    root: PathBuf,
    modules: Vec<Module>,
    by_path: HashMap<PathBuf, usize>,
    typescript_aliases: Aliases,
    javascript_aliases: Aliases,
    self_name: SelfName,
    limits: Vec<ConfigLimit>,
    /// Parsed facts by language, grammar and content hash.
    facts: Mutex<HashMap<FactsKey, Option<Arc<FileFacts>>>>,
}

/// Why a step of a lookup failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fail {
    Missing,
    Limited(ResolutionLimit),
}

/// What a name or value is bound to.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Bound {
    Declaration(Target),
    /// A module's namespace object.
    Namespace(usize),
    /// A value with no declaration record.
    Nothing,
}

type Found = Result<(Bound, Vec<RouteStep>), Fail>;

pub(crate) fn build(cx: &ResolverContext<'_>) -> Box<dyn PackageResolver> {
    let root = cx.scope.root.clone();
    let mut limits: Vec<ConfigLimit> = Vec::new();
    let mut unreadable: Vec<&str> = Vec::new();
    for limit in &cx.config.unreadable {
        let name = limit.path.file_name().and_then(|name| name.to_str());
        if let Some(name @ ("package.json" | "tsconfig.json" | "jsconfig.json")) = name {
            unreadable.push(name);
            limits.push(limit.clone());
        }
    }
    let mut load_aliases = |file: &str| -> Option<Aliases> {
        if unreadable.contains(&file) {
            return Some(Aliases::Limited);
        }
        let config = cx.config.get(file)?;
        Some(match tsconfig::load(&config.path, &config.bytes, &root) {
            Ok(loaded) => Aliases::Config(loaded),
            Err(limit) => {
                limits.push(limit);
                Aliases::Limited
            }
        })
    };
    let typescript_aliases = load_aliases("tsconfig.json");
    let javascript_aliases = load_aliases("jsconfig.json");
    // JavaScript importers read `jsconfig.json`, else the TypeScript
    // project's configuration (`allowJs`).
    let (typescript_aliases, javascript_aliases) = match (typescript_aliases, javascript_aliases) {
        (typescript, Some(javascript)) => (typescript.unwrap_or(Aliases::None), javascript),
        (Some(typescript), None) => {
            let javascript = match &typescript {
                Aliases::None => Aliases::None,
                Aliases::Config(config) => Aliases::Config(config.clone()),
                Aliases::Limited => Aliases::Limited,
            };
            (typescript, javascript)
        }
        (None, None) => (Aliases::None, Aliases::None),
    };
    let self_name = if unreadable.contains(&"package.json") {
        SelfName::Limited
    } else {
        match cx.config.get("package.json") {
            None => SelfName::None,
            Some(file) => match load_node_manifest(&file.path, &file.bytes) {
                Err(error) => {
                    limits.push(ConfigLimit::from_manifest_error(&error));
                    SelfName::Limited
                }
                Ok(manifest) => {
                    if let NodeExports::Unsupported(limitation) = &manifest.exports {
                        limits.push(ConfigLimit::from_limitation(&file.path, limitation));
                    }
                    match manifest.name {
                        Some(name) => SelfName::Package { name, exports: manifest.exports },
                        None => SelfName::None,
                    }
                }
            },
        }
    };
    let modules: Vec<Module> = cx
        .files
        .iter()
        .map(|input| Module {
            path: input.path.to_path_buf(),
            typescript: input.index.language == ProgrammingLanguage::TypeScript,
            source: input.source.clone(),
            index: input.index.clone(),
        })
        .collect();
    let by_path = modules.iter().enumerate().map(|(at, module)| (module.path.clone(), at)).collect();
    Box::new(EcmaResolver {
        root,
        modules,
        by_path,
        typescript_aliases,
        javascript_aliases,
        self_name,
        limits,
        facts: Mutex::new(HashMap::new()),
    })
}

fn lookup(found: Found) -> Lookup {
    match found {
        Ok((Bound::Declaration(target), route)) => Lookup::Unique { target, route },
        Ok(_) | Err(Fail::Missing) => Lookup::Missing,
        Err(Fail::Limited(limit)) => Lookup::Limited(limit),
    }
}

fn limited(limit: ResolutionLimit) -> Fail {
    Fail::Limited(limit)
}

fn step(kind: RouteKind, path: &Path, span: &TextSpan) -> RouteStep {
    RouteStep { kind, path: path.to_path_buf(), span: span.clone() }
}

fn prepend(first: RouteStep, found: Found) -> Found {
    found.map(|(bound, mut route)| {
        route.insert(0, first);
        (bound, route)
    })
}

/// The top-level declaration named `name` in `index` (not a member or local).
fn top_level<'i>(index: &'i FileSymbolIndex, name: &str) -> Option<&'i SymbolRecord> {
    index.symbols.iter().find(|record| record.scope == SymbolScope::Item && record.identity.qualified_name == name)
}

fn record_at(index: &FileSymbolIndex, offset: u32) -> Option<&SymbolRecord> {
    index.symbols.iter().find(|record| record.source.name_span.as_ref().is_some_and(|span| span.start_byte == offset))
}

fn occurrence_at(index: &FileSymbolIndex, offset: u32) -> Option<&Occurrence> {
    index.occurrences.iter().find(|occurrence| occurrence.span.start_byte == offset)
}

/// A use site with its parsed facts.
struct SiteCx<'s> {
    site: &'s UseSite<'s>,
    facts: Arc<FileFacts>,
    typescript: bool,
}

impl EcmaResolver {
    fn facts_of(&self, source: &SourceFile) -> Option<Arc<FileFacts>> {
        let tsx = source.path().extension().is_some_and(|extension| extension == "tsx");
        let key = (source.language(), tsx, source.hash().to_string());
        if let Some(known) = self.facts.lock().ok()?.get(&key) {
            return known.clone();
        }
        let collected = facts::collect(source).map(Arc::new);
        self.facts.lock().ok()?.insert(key, collected.clone());
        collected
    }

    fn site<'s>(&self, site: &'s UseSite<'s>) -> Result<SiteCx<'s>, Fail> {
        let facts = self.facts_of(site.source).ok_or(limited(ResolutionLimit::UnsupportedForm))?;
        Ok(SiteCx { site, facts, typescript: site.index.language == ProgrammingLanguage::TypeScript })
    }

    fn exists(&self, path: &Path) -> bool {
        self.by_path.contains_key(path)
    }

    fn probed(&self, base: &Path, typescript: bool, exact_only: bool) -> Result<Option<usize>, Fail> {
        if !base.starts_with(&self.root) {
            return Err(limited(ResolutionLimit::OutsideScope));
        }
        match specifier::probe(base, typescript, exact_only, |path| self.exists(path)) {
            Probe::Found(path) => Ok(self.by_path.get(&path).copied()),
            Probe::NotFound => Ok(None),
            Probe::Ambiguous => Err(limited(ResolutionLimit::AmbiguousModuleRoute)),
        }
    }

    /// The module `specifier` names from `importer`.
    fn module(&self, importer: &Path, typescript: bool, specifier: &str, loader: Loader) -> Result<usize, Fail> {
        let relative = specifier == "." || specifier == ".." || specifier.starts_with("./") || specifier.starts_with("../");
        if relative {
            let dir = importer.parent().unwrap_or(&self.root);
            return self.probed(&specifier::join(dir, specifier), typescript, false)?.ok_or(Fail::Missing);
        }
        if specifier.starts_with("node:") {
            return Err(Fail::Missing);
        }
        if specifier.is_empty() || specifier.starts_with('/') || specifier.starts_with('#') || specifier.contains(':') {
            return Err(limited(ResolutionLimit::UnsupportedForm));
        }
        let aliases = if typescript { &self.typescript_aliases } else { &self.javascript_aliases };
        match aliases {
            Aliases::Limited => return Err(limited(ResolutionLimit::UnsupportedConfig)),
            Aliases::None => {}
            Aliases::Config(config) => {
                if let Some(targets) = specifier::match_paths(&config.paths, specifier) {
                    let mut outside = false;
                    for target in targets {
                        match self.probed(&specifier::join(&config.paths_base, &target), typescript, false) {
                            Ok(Some(found)) => return Ok(found),
                            Ok(None) => {}
                            Err(Fail::Limited(ResolutionLimit::OutsideScope)) => outside = true,
                            Err(fail) => return Err(fail),
                        }
                    }
                    if outside {
                        return Err(limited(ResolutionLimit::OutsideScope));
                    }
                }
                if let Some(base) = &config.base_url
                    && let Some(found) = self.probed(&specifier::join(base, specifier), typescript, false)?
                {
                    return Ok(found);
                }
            }
        }
        self.self_module(typescript, specifier, loader)
    }

    /// The module the package's own name and a subpath name.
    fn self_module(&self, typescript: bool, specifier: &str, loader: Loader) -> Result<usize, Fail> {
        let (name, exports) = match &self.self_name {
            SelfName::Limited => return Err(limited(ResolutionLimit::UnsupportedConfig)),
            SelfName::None => return Err(Fail::Missing),
            SelfName::Package { name, exports } => (name, exports),
        };
        let subpath = if specifier == name {
            ".".to_string()
        } else if let Some(rest) = specifier.strip_prefix(name.as_str()).and_then(|rest| rest.strip_prefix('/')) {
            format!("./{rest}")
        } else {
            // Another package's specifier binds nothing of this one.
            return Err(Fail::Missing);
        };
        match exports {
            NodeExports::Unsupported(_) => Err(limited(ResolutionLimit::UnsupportedConfig)),
            NodeExports::Blocked => Err(Fail::Missing),
            NodeExports::Absent if subpath == "." => Err(limited(ResolutionLimit::UnsupportedForm)),
            NodeExports::Absent => self.probed(&specifier::join(&self.root, &subpath), typescript, false)?.ok_or(Fail::Missing),
            NodeExports::Subpaths(subpaths) => {
                let mut active = vec![match loader {
                    Loader::Import => ExportCondition::Import,
                    Loader::Require => ExportCondition::Require,
                }];
                active.push(ExportCondition::Default);
                if typescript {
                    active.push(ExportCondition::Types);
                }
                match specifier::match_exports(subpaths, &subpath, &active) {
                    ExportMatch::Target(target) => {
                        self.probed(&specifier::join(&self.root, &target), typescript, true)?.ok_or(Fail::Missing)
                    }
                    ExportMatch::Blocked | ExportMatch::Unlisted => Err(Fail::Missing),
                }
            }
        }
    }

    /// What `module` exports as `name`, following forwards.
    fn export(&self, module: usize, name: &str, stack: &mut Vec<(usize, String)>) -> Found {
        if stack.iter().any(|(at, known)| *at == module && known == name) {
            return Err(Fail::Missing);
        }
        if stack.len() >= MAX_HOPS {
            return Err(limited(ResolutionLimit::UnsupportedForm));
        }
        stack.push((module, name.to_string()));
        let found = self.export_step(module, name, stack);
        stack.pop();
        found
    }

    fn export_step(&self, at: usize, name: &str, stack: &mut Vec<(usize, String)>) -> Found {
        let module = &self.modules[at];
        resolver::consult(&module.path);
        let facts = self.facts_of(&module.source).ok_or(limited(ResolutionLimit::UnsupportedForm))?;
        if facts.unsupported_export {
            return Err(limited(ResolutionLimit::UnsupportedForm));
        }
        let mut explicit: Vec<Found> = facts
            .exports
            .iter()
            .filter(|(exported, _)| exported == name)
            .filter_map(|(_, value)| self.local_export(module, value))
            .collect();
        // Overload signatures and merged declarations export one name from
        // several statements; any that resolves speaks for the rest.
        if explicit.iter().any(Result::is_ok) {
            explicit.retain(Result::is_ok);
        }
        let report = module.index.reexports.as_ref();
        let entries = report.map(|report| report.entries.as_slice()).unwrap_or_default();
        // A CommonJS member the re-export report forwards is its entry's.
        let forwarded = entries.iter().any(|entry| entry.exported_name.as_deref() == Some(name));
        if !facts.cjs_uncertain && !forwarded {
            for (_, value) in facts.cjs.iter().filter(|(exported, _)| exported == name) {
                explicit.push(self.local_export(module, value).unwrap_or(Err(limited(ResolutionLimit::UnsupportedForm))));
            }
        }
        let mut wildcards = Vec::new();
        for entry in entries {
            let loader = if entry.evidence == ReexportEvidence::Declared { Loader::Require } else { Loader::Import };
            if matches!(entry.form, ReexportForm::Wildcard | ReexportForm::Module) {
                wildcards.push((entry, loader));
                continue;
            }
            if entry.exported_name.as_deref() != Some(name) {
                continue;
            }
            let found = if entry.conditional {
                Err(limited(ResolutionLimit::ConditionalDeclaration))
            } else if entry.evidence == ReexportEvidence::Exposed {
                Err(limited(ResolutionLimit::UnsupportedForm))
            } else {
                match (entry.form, entry.source.as_deref(), entry.original_name.as_deref()) {
                    (ReexportForm::Named, Some(source), Some(original)) => {
                        self.module(&module.path, module.typescript, source, loader).and_then(|target| {
                            prepend(step(RouteKind::Reexport, &module.path, &entry.statement_span), self.export(target, original, stack))
                        })
                    }
                    (ReexportForm::Namespace, Some(source), _) => self
                        .module(&module.path, module.typescript, source, loader)
                        .map(|target| (Bound::Namespace(target), vec![step(RouteKind::Reexport, &module.path, &entry.statement_span)])),
                    _ => Err(limited(ResolutionLimit::UnsupportedForm)),
                }
            };
            explicit.push(found);
        }
        if let Some(found) = settle(explicit) {
            return found;
        }
        if name != "default" && !wildcards.is_empty() {
            let mut found: Vec<Found> = Vec::new();
            for (entry, loader) in wildcards {
                let one = if entry.conditional {
                    Err(limited(ResolutionLimit::ConditionalDeclaration))
                } else if entry.evidence == ReexportEvidence::Exposed {
                    Err(limited(ResolutionLimit::UnsupportedForm))
                } else {
                    match entry.source.as_deref() {
                        Some(source) => self.module(&module.path, module.typescript, source, loader).and_then(|target| {
                            let kind = if entry.form == ReexportForm::Wildcard { RouteKind::Glob } else { RouteKind::Module };
                            prepend(step(kind, &module.path, &entry.statement_span), self.export(target, name, stack))
                        }),
                        None => Err(limited(ResolutionLimit::UnsupportedForm)),
                    }
                };
                if one != Err(Fail::Missing) {
                    found.push(one);
                }
            }
            if let Some(found) = settle(found) {
                return found;
            }
        }
        let complete = report.is_some_and(|report| report.coverage.state != ReexportCoverageState::Limited);
        if !complete || facts.cjs_uncertain || (facts.has_cjs && name == "default") {
            return Err(limited(ResolutionLimit::UnsupportedForm));
        }
        Err(Fail::Missing)
    }

    /// What one local export of `module` binds; `None` for a name that is
    /// an import (the re-export report forwards it).
    fn local_export(&self, module: &Module, value: &Exported) -> Option<Found> {
        Some(match value {
            Exported::Anonymous => Ok((Bound::Nothing, Vec::new())),
            Exported::Declaration(offset) => match record_at(&module.index, *offset) {
                Some(record) => Ok((Bound::Declaration(target(&module.path, record)), Vec::new())),
                None => Err(limited(ResolutionLimit::UnsupportedForm)),
            },
            Exported::Name(local) => match top_level(&module.index, local) {
                Some(record) => Ok((Bound::Declaration(target(&module.path, record)), Vec::new())),
                None if module.index.imports.iter().any(|import| &import.name == local) => return None,
                None => Err(limited(ResolutionLimit::UnsupportedForm)),
            },
        })
    }

    /// What the import binding whose local name starts at `offset` binds.
    fn import(&self, cx: &SiteCx<'_>, offset: u32) -> Found {
        let binding = cx.facts.imports.get(&offset).ok_or(limited(ResolutionLimit::UnsupportedForm))?;
        let module = self.module(cx.site.path, cx.typescript, &binding.specifier, binding.loader)?;
        let first = step(RouteKind::Import, cx.site.path, &binding.statement);
        match &binding.kind {
            ImportKind::Named(name) => prepend(first, self.export(module, name, &mut Vec::new())),
            ImportKind::Namespace => Ok((Bound::Namespace(module), vec![first])),
        }
    }

    /// What the identifier `occurrence` of the site denotes as a receiver:
    /// a namespace, or the declaration whose members it reaches (the
    /// declaration itself, or the written type of a value). Static and
    /// instance members share one qualified name, so the two need no
    /// distinction.
    fn value(&self, cx: &SiteCx<'_>, occurrence: &Occurrence) -> Found {
        if let Some(span) = &occurrence.import_span {
            return self.import(cx, span.start_byte);
        }
        let index = cx.site.index;
        let Some(id) = &occurrence.target.id else {
            return Err(limited(ResolutionLimit::UnwrittenReceiverType));
        };
        let record = index.symbols.iter().find(|record| &record.id == id).ok_or(limited(ResolutionLimit::UnwrittenReceiverType))?;
        if record.scope == SymbolScope::Item && is_container(record.kind) {
            return Ok((Bound::Declaration(target(cx.site.path, record)), Vec::new()));
        }
        let offset = record.source.name_span.as_ref().map(|span| span.start_byte);
        match offset.and_then(|offset| cx.facts.locals.get(&offset)) {
            Some(LocalValue::Typed(at) | LocalValue::Constructed(at)) => self.type_at(cx, *at),
            Some(LocalValue::TypedOther) => Err(limited(ResolutionLimit::UnsupportedForm)),
            Some(LocalValue::Reassignable) => Err(limited(ResolutionLimit::UnmodeledScopeRule)),
            Some(LocalValue::Dynamic) => Err(limited(ResolutionLimit::DynamicImport)),
            Some(LocalValue::Required { specifier, statement }) => {
                if require_shadowed(index) {
                    return Err(limited(ResolutionLimit::DynamicImport));
                }
                let module = self.module(cx.site.path, cx.typescript, specifier, Loader::Require)?;
                Ok((Bound::Namespace(module), vec![step(RouteKind::Import, cx.site.path, statement)]))
            }
            None => Err(limited(ResolutionLimit::UnwrittenReceiverType)),
        }
    }

    /// The declaration a written type or constructor name at `offset` binds.
    fn type_at(&self, cx: &SiteCx<'_>, offset: u32) -> Found {
        let occurrence = occurrence_at(cx.site.index, offset).ok_or(limited(ResolutionLimit::UnwrittenReceiverType))?;
        match self.value(cx, occurrence)? {
            (Bound::Declaration(target), route) => Ok((Bound::Declaration(target), route)),
            _ => Err(limited(ResolutionLimit::UnsupportedForm)),
        }
    }

    /// The member `name` of the declaration `owner`.
    fn member_of(&self, cx: &SiteCx<'_>, owner: Target, name: &str, route: Vec<RouteStep>) -> Found {
        resolver::consult(&owner.path);
        let index = if owner.path == cx.site.path {
            cx.site.index
        } else {
            &self.modules[*self.by_path.get(&owner.path).ok_or(limited(ResolutionLimit::ModuleNotInTree))?].index
        };
        let qualified = format!("{}.{name}", owner.qualified_name);
        if index.symbols.iter().any(|record| record.scope != SymbolScope::Local && record.identity.qualified_name == qualified) {
            return Ok((Bound::Declaration(Target { path: owner.path, qualified_name: qualified }), route));
        }
        let declared = index.symbols.iter().find(|record| record.identity.qualified_name == owner.qualified_name);
        match declared {
            Some(record) if is_container(record.kind) && record.relations.extends.is_empty() => Err(Fail::Missing),
            _ => Err(limited(ResolutionLimit::UnsupportedForm)),
        }
    }

    fn member(&self, cx: &SiteCx<'_>, receiver: Receiver, name: &str) -> Found {
        match receiver {
            Receiver::Identifier(offset) => {
                let occurrence =
                    occurrence_at(cx.site.index, offset).ok_or(limited(ResolutionLimit::UnwrittenReceiverType))?;
                match self.value(cx, occurrence)? {
                    (Bound::Namespace(module), route) => {
                        let found = self.export(module, name, &mut Vec::new());
                        found.map(|(bound, rest)| (bound, route.into_iter().chain(rest).collect()))
                    }
                    (Bound::Declaration(owner), route) => self.member_of(cx, owner, name, route),
                    (Bound::Nothing, _) => Err(Fail::Missing),
                }
            }
            Receiver::This(offset) => {
                let class = record_at(cx.site.index, offset).ok_or(limited(ResolutionLimit::UnwrittenReceiverType))?;
                self.member_of(cx, target(cx.site.path, class), name, Vec::new())
            }
            Receiver::Other => Err(limited(ResolutionLimit::UnwrittenReceiverType)),
        }
    }

    fn resolve_found(&self, site: &UseSite<'_>, occurrence: &Occurrence) -> Found {
        let cx = self.site(site)?;
        if let Some(span) = &occurrence.import_span {
            return self.import(&cx, span.start_byte);
        }
        match cx.facts.receivers.get(&occurrence.span.start_byte) {
            Some(receiver) => self.member(&cx, *receiver, &occurrence.target.name),
            None => match self.required_member(&cx, occurrence) {
                Some(found) => found,
                // A name bound by nothing in its file: a global, which a
                // script elsewhere may declare.
                None => Err(limited(ResolutionLimit::UnmodeledScopeRule)),
            },
        }
    }

    /// What a file-locally scoped use of a required member's local binds;
    /// `None` when the use is not scoped to such a name.
    ///
    /// A use scoped to a record is that record's: a required member when
    /// the record is its local, else proven to be another local. A use the
    /// scoping binds without a record (a renamed destructured local) is the
    /// member's only when the file declares that name once.
    fn required_member(&self, cx: &SiteCx<'_>, occurrence: &Occurrence) -> Option<Found> {
        if occurrence.confidence != Confidence::Scoped {
            return None;
        }
        let name = &occurrence.target.name;
        let members = &cx.facts.required_members;
        let binding = match &occurrence.target.id {
            Some(id) => {
                let record = cx.site.index.symbols.iter().find(|record| &record.id == id)?;
                let offset = record.source.name_span.as_ref()?.start_byte;
                match members.get(&offset) {
                    Some(binding) => binding,
                    None if members.values().any(|binding| &binding.local == name) => return Some(Err(Fail::Missing)),
                    None => return None,
                }
            }
            None => {
                let mut named = members.values().filter(|binding| &binding.local == name);
                let binding = named.next()?;
                if named.next().is_some() || !declared_once(cx, name) {
                    return Some(Err(limited(ResolutionLimit::UnmodeledScopeRule)));
                }
                binding
            }
        };
        if require_shadowed(cx.site.index) {
            return Some(Err(limited(ResolutionLimit::DynamicImport)));
        }
        let (None, Some(member)) = (binding.limit, &binding.member) else {
            return Some(Err(limited(binding.limit.unwrap_or(ResolutionLimit::UnsupportedForm))));
        };
        let first = step(RouteKind::Import, cx.site.path, &binding.statement);
        Some(self.module(cx.site.path, cx.typescript, &binding.specifier, Loader::Require).and_then(|module| {
            prepend(first, self.export(module, member, &mut Vec::new()))
        }))
    }
}

fn settle(found: Vec<Found>) -> Option<Found> {
    let first = found.first()?.clone();
    if found.iter().all(|other| other.as_ref().map(|(bound, _)| bound) == first.as_ref().map(|(bound, _)| bound)) {
        return Some(first);
    }
    if let Some(limit) = found.iter().find_map(|one| match one {
        Err(Fail::Limited(limit)) => Some(*limit),
        _ => None,
    }) && found.iter().filter(|one| one.is_ok()).count() <= 1
    {
        return Some(Err(Fail::Limited(limit)));
    }
    Some(Err(limited(ResolutionLimit::AmbiguousBinding)))
}

fn target(path: &Path, record: &SymbolRecord) -> Target {
    Target { path: path.to_path_buf(), qualified_name: record.identity.qualified_name.clone() }
}

fn is_container(kind: SymbolKindV2) -> bool {
    matches!(
        kind,
        SymbolKindV2::Class | SymbolKindV2::Interface | SymbolKindV2::Enum | SymbolKindV2::Namespace | SymbolKindV2::Module
    )
}

/// Whether the only identifier token spelling `name` that is not a use is
/// its declaration. A token the occurrences do not cover counts as another
/// declaration, so an unmodeled form limits rather than proves.
fn declared_once(cx: &SiteCx<'_>, name: &str) -> bool {
    let uses: BTreeSet<u32> = cx
        .site
        .index
        .occurrences
        .iter()
        .filter(|occurrence| occurrence.target.name == name)
        .map(|occurrence| occurrence.span.start_byte)
        .collect();
    cx.facts.member_tokens.get(name).is_some_and(|tokens| tokens.iter().filter(|token| !uses.contains(token)).count() == 1)
}

/// Whether `text` may call `import()`: the keyword followed by an opening
/// parenthesis, wherever written. A superset (a comment or string counts),
/// since it only selects a file for analysis.
pub(super) fn writes_dynamic_import(text: &str) -> bool {
    text.match_indices("import").any(|(at, _)| text[at + "import".len()..].trim_start().starts_with('('))
}

/// Whether the file binds `require` itself, so a call of it is not the
/// CommonJS loader.
fn require_shadowed(index: &FileSymbolIndex) -> bool {
    index.symbols.iter().any(|record| record.identity.name == "require") || index.imports.iter().any(|import| import.name == "require")
}

/// Whether the import record is a default import (`import d from`), read
/// from the statement text before its local name.
fn default_import(source: &str, import: &crate::shared::ImportRecord) -> bool {
    let Some(statement) = &import.statement_span else { return false };
    let before = source.get(statement.start_byte as usize..import.span.start_byte as usize).unwrap_or("{");
    before.trim_start().starts_with("import") && !before.contains(['{', '*', '='])
}

impl PackageResolver for EcmaResolver {
    fn resolve(&self, site: &UseSite<'_>, occurrence: &Occurrence) -> Lookup {
        lookup(self.resolve_found(site, occurrence))
    }

    fn resolve_relation(&self, site: &UseSite<'_>, record: &SymbolRecord, target: &SymbolRef) -> Lookup {
        let declaration = &record.source.declaration_span;
        let header_end = record.source.body_span.as_ref().map_or(declaration.end_byte, |body| body.start_byte);
        let text = site.source.source();
        let in_header = |occurrence: &&Occurrence| {
            occurrence.span.start_byte >= declaration.start_byte && occurrence.span.end_byte <= header_end
        };
        // The clause's terminal name: the token its record carries.
        let Some(terminal) = target.source_span.as_ref() else { return Lookup::Limited(ResolutionLimit::UnsupportedForm) };
        // The path the clause spells, comments, whitespace and type
        // arguments aside (`Geo.Shape` for `Geo /* docs */ . Shape<T>`).
        let path = resolver::written_path(&target.name, false);
        let path = path.split('<').next().unwrap_or_default();
        // A qualified clause (`extends Geo.Shape`, `implements Geo.Shape`)
        // is the member of its written receiver, as `Geo.Shape` is anywhere
        // else; a longer path is a form not modeled.
        if let Some((receiver, member)) = path.split_once('.') {
            if member.contains('.') {
                return Lookup::Limited(ResolutionLimit::UnsupportedForm);
            }
            // The receiver is the token the clause writes before its
            // terminal name, only a `.` (and comments) between them.
            let Some(receiver) = site.index.occurrences.iter().filter(in_header).find(|occurrence| {
                occurrence.target.name == receiver
                    && occurrence.span.end_byte <= terminal.start_byte
                    && text
                        .get(occurrence.span.end_byte as usize..terminal.start_byte as usize)
                        .is_some_and(|gap| resolver::written_path(gap, false) == ".")
            }) else {
                return Lookup::Limited(ResolutionLimit::UnsupportedForm);
            };
            let found = self.site(site).and_then(|cx| self.member(&cx, Receiver::Identifier(receiver.span.start_byte), member));
            return lookup(found);
        }
        let written = site.index.occurrences.iter().filter(in_header).find(|occurrence| {
            occurrence.span.start_byte == terminal.start_byte && occurrence.target.name == path
        });
        match written {
            Some(occurrence) => self.resolve(site, occurrence),
            None => Lookup::Limited(ResolutionLimit::UnsupportedForm),
        }
    }

    fn exposed_names(&self, target: &Target) -> Vec<String> {
        let mut names: BTreeSet<String> = BTreeSet::new();
        let binds = |found: Found| matches!(found, Ok((Bound::Declaration(found), _)) if &found == target);
        for (at, module) in self.modules.iter().enumerate() {
            if module.path == target.path
                && let Some(facts) = self.facts_of(&module.source)
            {
                for (exported, value) in facts.exports.iter().chain(&facts.cjs) {
                    if exported != "default" && self.local_export(module, value).is_some_and(binds) {
                        names.insert(exported.clone());
                    }
                }
            }
            for entry in module.index.reexports.iter().flat_map(|report| &report.entries) {
                if let (ReexportForm::Named, Some(exported), Some(original)) =
                    (entry.form, entry.exported_name.as_deref(), entry.original_name.as_deref())
                    && exported != original
                    && exported != "default"
                    && binds(self.export(at, exported, &mut Vec::new()))
                {
                    names.insert(exported.to_string());
                }
            }
            for import in &module.index.imports {
                if let Some(specifier) = import.source.as_deref()
                    && default_import(module.source.source(), import)
                {
                    let found = self
                        .module(&module.path, module.typescript, specifier, Loader::Import)
                        .and_then(|found| self.export(found, "default", &mut Vec::new()));
                    if binds(found) {
                        names.insert(import.name.clone());
                    }
                }
            }
        }
        names.into_iter().collect()
    }

    fn module_locals(&self, site: &UseSite<'_>) -> Vec<(String, Option<String>)> {
        if !site.index.occurrences.iter().any(|occurrence| occurrence.target.name == "require")
            && !writes_dynamic_import(site.source.source())
        {
            return Vec::new();
        }
        let Some(facts) = self.facts_of(site.source) else { return Vec::new() };
        facts.required_members.values().map(|binding| (binding.local.clone(), binding.member.clone())).collect()
    }

    fn config_limits(&self) -> Vec<ConfigLimit> {
        self.limits.clone()
    }

    fn records_consulted(&self) -> bool {
        true
    }
}
