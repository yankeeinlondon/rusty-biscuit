//! The Lua package resolver (script imports).
//!
//! A module name `a.b` is the one captured file `a/b.lua` or `a/b/init.lua`
//! under the scope root, the default searcher's layout. A written
//! `alias.member` (or `alias:member`) is proven when `alias` resolves, by
//! Lua's lexical scoping, to a local bound once to a literal
//! `require("a.b")` through the global, unshadowed `require`, nothing
//! writes the alias or a field through it or hands it to other code, and
//! the module returns an unchanged local table (its re-export report is
//! complete) that defines `member` once, or forwards it definitely
//! ([`ReexportForm::Named`], or the whole module through
//! `return require(...)`). Inside a module, `M.member` through its own
//! returned table is proven the same way. Every other form, and any chunk
//! that edits the loader state (`package.path`, `package.loaded`, …), is a
//! [`ResolutionLimit`]. User contract: `tree-hugger/docs/blast-radius.md`.

mod facts;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use facts::{Facts, Receiver};

use super::resolver::{Lookup, PackageResolver, ResolutionLimit, ResolverContext, RouteKind, RouteStep, Target, UseSite};
use crate::file::source_file::SourceFile;
use crate::shared::{
    FileSymbolIndex, Occurrence, ReexportCoverageState, ReexportForm, ReexportLimitReason, ReexportReport, SymbolScope,
};

use ResolutionLimit as Limit;

/// Forwarding hops followed before a route is declined as unsupported.
const MAX_DEPTH: usize = 32;

pub(crate) fn build(cx: &ResolverContext<'_>) -> Box<dyn PackageResolver> {
    Box::new(LuaResolver::new(cx))
}

struct Chunk {
    source: SourceFile,
    /// In-file qualified names of the non-local records.
    records: HashMap<String, usize>,
    reexports: Option<ReexportReport>,
    facts: OnceLock<Arc<Facts>>,
}

impl Chunk {
    fn facts(&self) -> Arc<Facts> {
        self.facts.get_or_init(|| Arc::new(Facts::parse(self.source.source()))).clone()
    }
}

struct LuaResolver {
    root: PathBuf,
    files: HashMap<PathBuf, Chunk>,
    /// Whether any chunk edits the loader state, and every field any chunk
    /// writes through a `require` alias, computed on first use.
    shared: OnceLock<(bool, HashSet<Mutation>)>,
    site_facts: Mutex<HashMap<String, Arc<Facts>>>,
}

type Res<T> = Result<T, Limit>;
/// A `(module, field)` written through a `require` alias; `None` for any
/// field.
type Mutation = (String, Option<String>);
type Found = Option<(Target, Vec<RouteStep>)>;

/// The parts of a module chunk a member lookup reads.
struct ModuleView<'v> {
    path: &'v Path,
    facts: Arc<Facts>,
    records: &'v HashMap<String, usize>,
    reexports: Option<&'v ReexportReport>,
}

impl LuaResolver {
    fn new(cx: &ResolverContext<'_>) -> Self {
        let files = cx
            .files
            .iter()
            .map(|input| {
                let chunk = Chunk {
                    source: input.source.clone(),
                    records: records(input.index),
                    reexports: input.index.reexports.clone(),
                    facts: OnceLock::new(),
                };
                (input.path.to_path_buf(), chunk)
            })
            .collect();
        Self { root: cx.scope.root.clone(), files, shared: OnceLock::new(), site_facts: Mutex::new(HashMap::new()) }
    }

    fn facts_of_site(&self, site: &UseSite<'_>) -> Arc<Facts> {
        if let Some(file) = self.files.get(site.path)
            && file.source.hash() == site.source.hash()
        {
            return file.facts();
        }
        let mut memo = self.site_facts.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        memo.entry(site.source.hash().to_string()).or_insert_with(|| Arc::new(Facts::parse(site.source.source()))).clone()
    }

    fn shared(&self) -> &(bool, HashSet<Mutation>) {
        self.shared.get_or_init(|| {
            let mut loader_state = false;
            let mut mutations = HashSet::new();
            for chunk in self.files.values() {
                let facts = chunk.facts();
                loader_state |= facts.loader_state;
                mutations.extend(facts.mutations.iter().cloned());
            }
            (loader_state, mutations)
        })
    }

    /// The one captured file of `module`, `None` when no captured file is
    /// it (a module outside the package).
    fn module_file(&self, module: &str) -> Res<Option<&PathBuf>> {
        let segments: Vec<&str> = module.split('.').collect();
        let valid = segments.iter().all(|segment| {
            segment.chars().next().is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
                && segment.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        });
        if !valid {
            return Err(Limit::UnsupportedForm);
        }
        let mut base = self.root.clone();
        for segment in &segments {
            base.push(segment);
        }
        let flat = base.with_extension("lua");
        let init = base.join("init.lua");
        let found: Vec<&PathBuf> = [flat, init].iter().filter_map(|path| self.files.get_key_value(path).map(|(key, _)| key)).collect();
        match found.as_slice() {
            [] => Ok(None),
            [one] => Ok(Some(*one)),
            _ => Err(Limit::AmbiguousModuleRoute),
        }
    }

    fn view(&self, path: &Path) -> Option<ModuleView<'_>> {
        let (path, chunk) = self.files.get_key_value(path)?;
        Some(ModuleView { path, facts: chunk.facts(), records: &chunk.records, reexports: chunk.reexports.as_ref() })
    }

    /// `field` of the table `module` returns.
    fn member(&self, module: &str, field: &str, depth: usize) -> Res<Found> {
        if depth > MAX_DEPTH {
            return Err(Limit::UnsupportedForm);
        }
        let mutations = &self.shared().1;
        if mutations.contains(&(module.to_string(), None)) || mutations.contains(&(module.to_string(), Some(field.to_string()))) {
            return Err(Limit::UnmodeledScopeRule);
        }
        let Some(path) = self.module_file(module)? else { return Ok(None) };
        let view = self.view(path).expect("a module file is an input");
        self.field(&view, field, depth)
    }

    /// `field` of the table the chunk `view` returns.
    fn field(&self, view: &ModuleView<'_>, field: &str, depth: usize) -> Res<Found> {
        let report = view.reexports.ok_or(Limit::UnsupportedForm)?;
        if report.coverage.state == ReexportCoverageState::Limited {
            let reason = report.coverage.limits.iter().map(|limit| limit.reason).min();
            return Err(reason.map_or(Limit::UnsupportedForm, limit_of));
        }
        let forward = |kind: RouteKind, entry: &crate::shared::ReexportEntry, module: &str, name: &str| -> Res<Found> {
            if entry.conditional {
                return Err(Limit::ConditionalDeclaration);
            }
            let step = RouteStep { kind, path: view.path.to_path_buf(), span: entry.statement_span.clone() };
            Ok(self.member(module, name, depth + 1)?.map(|(target, mut route)| {
                route.insert(0, step);
                (target, route)
            }))
        };
        if let Some(entry) = report.entries.iter().find(|entry| entry.form == ReexportForm::Module) {
            let source = entry.source.as_deref().ok_or(Limit::UnsupportedForm)?;
            return forward(RouteKind::Reexport, entry, source, field);
        }
        let Some(table) = view.facts.returned_table.as_deref() else { return Err(Limit::UnsupportedForm) };
        let named: Vec<_> = report.entries.iter().filter(|entry| entry.exported_name.as_deref() == Some(field)).collect();
        match named.as_slice() {
            [] => {}
            [entry] if entry.form == ReexportForm::Named => {
                let (Some(source), Some(original)) = (entry.source.as_deref(), entry.original_name.as_deref()) else {
                    return Err(Limit::UnsupportedForm);
                };
                return forward(RouteKind::Reexport, entry, source, original);
            }
            _ => return Err(Limit::UnsupportedForm),
        }
        let qualified = format!("{table}.{field}");
        let count = |name: &str| view.records.get(name).copied().unwrap_or(0);
        let method = format!("{table}:{field}");
        let qualified = if count(&qualified) == 0 && count(&method) > 0 { method } else { qualified };
        match count(&qualified) {
            0 => Ok(None),
            1 => Ok(Some((Target { path: view.path.to_path_buf(), qualified_name: qualified }, Vec::new()))),
            _ => Err(Limit::AmbiguousBinding),
        }
    }
}

impl PackageResolver for LuaResolver {
    fn resolve(&self, site: &UseSite<'_>, occurrence: &Occurrence) -> Lookup {
        let facts = self.facts_of_site(site);
        let Some(member) = facts.members.get(&(occurrence.span.start_byte as usize)) else {
            return Lookup::Limited(Limit::UnsupportedForm);
        };
        if member.field != occurrence.target.name {
            return Lookup::Limited(Limit::UnsupportedForm);
        }
        let found = match &member.receiver {
            Receiver::Limited(limit) => Err(*limit),
            // The chunk's module position, and so the table it exports, comes
            // from the resolver's own input at the site's path (the base chunk
            // when a removed member is traced).
            Receiver::Own { table } => match self.view(site.path) {
                Some(view) if view.facts.returned_table.as_deref() == Some(table.as_str()) => self.field(&view, &member.field, 0),
                Some(_) => Err(Limit::UnsupportedForm),
                None => {
                    let records = records(site.index);
                    let view = ModuleView { path: site.path, facts: facts.clone(), records: &records, reexports: site.index.reexports.as_ref() };
                    self.field(&view, &member.field, 0)
                }
            },
            Receiver::Required { module, statement } => {
                if facts.loader_state || self.shared().0 {
                    Err(Limit::DynamicImport)
                } else {
                    let step = RouteStep { kind: RouteKind::Import, path: site.path.to_path_buf(), span: statement.clone() };
                    self.member(module, &member.field, 0).map(|found| {
                        found.map(|(target, mut route)| {
                            route.insert(0, step);
                            (target, route)
                        })
                    })
                }
            }
        };
        match found {
            Ok(Some((target, route))) => Lookup::Unique { target, route },
            Ok(None) => Lookup::Missing,
            Err(limit) => Lookup::Limited(limit),
        }
    }

    fn exposed_names(&self, target: &Target) -> Vec<String> {
        let mut names = BTreeSet::new();
        for chunk in self.files.values() {
            let Some(report) = &chunk.reexports else { continue };
            for entry in &report.entries {
                let (Some(exported), Some(original), Some(source)) =
                    (entry.exported_name.as_deref(), entry.original_name.as_deref(), entry.source.as_deref())
                else {
                    continue;
                };
                if exported != original
                    && let Ok(Some((found, _))) = self.member(source, original, 1)
                    && found == *target
                {
                    names.insert(exported.to_string());
                }
            }
        }
        names.into_iter().collect()
    }
}

fn records(index: &FileSymbolIndex) -> HashMap<String, usize> {
    let mut records = HashMap::new();
    for record in index.symbols.iter().filter(|record| record.scope != SymbolScope::Local) {
        *records.entry(record.identity.qualified_name.clone()).or_insert(0) += 1;
    }
    records
}

/// The resolution limit a re-export coverage limit stands for.
fn limit_of(reason: ReexportLimitReason) -> Limit {
    match reason {
        ReexportLimitReason::ReboundBinding => Limit::UnmodeledScopeRule,
        ReexportLimitReason::ShadowedGlobal | ReexportLimitReason::DynamicForwarding => Limit::DynamicImport,
        ReexportLimitReason::ParseError
        | ReexportLimitReason::GrammarGap
        | ReexportLimitReason::ComputedExportList
        | ReexportLimitReason::CrossFileExportList
        | ReexportLimitReason::UnexpandedMacro => Limit::UnsupportedForm,
    }
}
