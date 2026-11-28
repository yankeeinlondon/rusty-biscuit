//! The Perl package resolver (script imports).
//!
//! A module name `Foo::Bar` is the one captured file `lib/Foo/Bar.pm` or
//! `Foo/Bar.pm` under the scope root, and must declare `package Foo::Bar`.
//! A sub call is bound through the package's symbol table as Perl builds it
//! at compile time, from package-only facts of each file ([`facts`]):
//!
//! - a qualified `Foo::Bar::f()` names `f` of a captured package: its one
//!   named sub, or the one sub a `use` in that package imports;
//! - a bare `f()` in package `P` names `P`'s own sub in the same file, or
//!   the sub one `use Module LIST` of `P` imports through `Exporter`, from a
//!   literal list (names or `:tags`) the module's literal `@EXPORT`,
//!   `@EXPORT_OK` or `%EXPORT_TAGS` allows, following the module's own
//!   forwarding (its re-export report) to the originating sub.
//!
//! Any second provider, a custom `import`, an `@INC` edit, a typeglob
//! assignment, a string `eval`, a computed list or `require`, and method
//! calls (inheritance) are a [`ResolutionLimit`]. User contract:
//! `tree-hugger/docs/blast-radius.md`.

mod facts;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use facts::{Facts, ImportList, Package, package_of};

use super::resolver::{Lookup, PackageResolver, ResolutionLimit, ResolverContext, RouteKind, RouteStep, Target, UseSite};
use crate::file::source_file::SourceFile;
use crate::shared::{
    FileSymbolIndex, Occurrence, ReexportCoverageState, ReexportForm, ReexportLimitReason, ReexportReport, SymbolKindV2,
    SymbolScope,
};

use ResolutionLimit as Limit;

/// Import and forwarding hops followed before a route is declined.
const MAX_DEPTH: usize = 32;

pub(crate) fn build(cx: &ResolverContext<'_>) -> Box<dyn PackageResolver> {
    Box::new(PerlResolver::new(cx))
}

struct PerlFile {
    source: SourceFile,
    /// In-file qualified names of the non-local subs.
    subs: HashSet<String>,
    reexports: Option<ReexportReport>,
    facts: OnceLock<Arc<Facts>>,
}

impl PerlFile {
    fn facts(&self) -> Arc<Facts> {
        self.facts.get_or_init(|| Arc::new(Facts::parse(self.source.source()))).clone()
    }
}

struct PerlResolver {
    root: PathBuf,
    files: HashMap<PathBuf, PerlFile>,
    site_facts: Mutex<HashMap<String, Arc<Facts>>>,
}

type Res<T> = Result<T, Limit>;
type Bound = (Target, Vec<RouteStep>);

/// What an import provides for one name.
enum Provided {
    No,
    /// A module outside the package, for an explicitly listed name.
    Outside,
    /// A module outside the package by its default or a tag: it may or may
    /// not provide the name.
    MaybeOutside,
    Sub(Bound),
}

/// How an import asks for a name.
#[derive(Clone, Copy)]
enum Asked<'a> {
    Explicit,
    Default,
    Tag(&'a str),
}

/// One file read for a lookup: the use site or an input.
///
/// A use site's imports and written references come from its own source,
/// while the subs it defines (its place in the package) come from the
/// resolver's input at its path when there is one: the base file when a
/// removed sub is traced.
struct FileView {
    path: PathBuf,
    facts: Arc<Facts>,
    /// The facts whose named subs count; `facts` itself for an input.
    defines: Arc<Facts>,
    subs: HashSet<String>,
}

impl PerlResolver {
    fn new(cx: &ResolverContext<'_>) -> Self {
        let files = cx
            .files
            .iter()
            .map(|input| {
                let file = PerlFile {
                    source: input.source.clone(),
                    subs: subs(input.index),
                    reexports: input.index.reexports.clone(),
                    facts: OnceLock::new(),
                };
                (input.path.to_path_buf(), file)
            })
            .collect();
        Self { root: cx.scope.root.clone(), files, site_facts: Mutex::new(HashMap::new()) }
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

    fn input_view(&self, path: &Path) -> Option<FileView> {
        let file = self.files.get(path)?;
        let facts = file.facts();
        Some(FileView { path: path.to_path_buf(), facts: facts.clone(), defines: facts, subs: file.subs.clone() })
    }

    /// Every file that declares `package`, the site's own view first.
    fn package_files(&self, site: &FileView, package: &str) -> Vec<FileView> {
        let mut views = Vec::new();
        if site.facts.declares(package) {
            views.push(FileView { path: site.path.clone(), facts: site.facts.clone(), defines: site.defines.clone(), subs: site.subs.clone() });
        }
        let mut paths: Vec<&PathBuf> = self.files.keys().filter(|path| **path != site.path).collect();
        paths.sort();
        for path in paths {
            let view = self.input_view(path).expect("an input");
            if view.facts.declares(package) {
                views.push(view);
            }
        }
        views
    }

    /// The one captured file of `module`, `None` when no captured file is
    /// it (a module outside the package).
    fn module_file(&self, module: &str) -> Res<Option<PathBuf>> {
        let mut relative = PathBuf::new();
        for segment in module.split("::") {
            if segment.is_empty() || !segment.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                return Err(Limit::UnsupportedForm);
            }
            relative.push(segment);
        }
        let relative = relative.with_extension("pm");
        let found: Vec<PathBuf> =
            [self.root.join("lib").join(&relative), self.root.join(&relative)].into_iter().filter(|path| self.files.contains_key(path)).collect();
        match found.as_slice() {
            [] => Ok(None),
            [one] => Ok(Some(one.clone())),
            _ => Err(Limit::AmbiguousModuleRoute),
        }
    }

    /// `name` in `package` as the files `views` build its symbol table:
    /// their named subs and their imports into it.
    fn binding(&self, views: &[FileView], package: &Package, name: &str, depth: usize) -> Res<Option<Bound>> {
        if depth > MAX_DEPTH {
            return Err(Limit::UnsupportedForm);
        }
        let qualified = match package {
            Some(package) => format!("{package}::{name}"),
            None => name.to_string(),
        };
        let mut found: Vec<Bound> = Vec::new();
        let mut outside = 0;
        let mut maybe_outside = false;
        for view in views {
            let facts = &view.facts;
            if facts.typeglobs.iter().any(|glob| glob.rsplit("::").next() == Some(name)) {
                return Err(Limit::UnmodeledScopeRule);
            }
            if facts.string_eval {
                return Err(Limit::UnsupportedForm);
            }
            if facts.import_calls || facts.dynamic_require {
                return Err(Limit::DynamicImport);
            }
            if facts.packages.get(package).is_some_and(|exports| exports.autoload) {
                return Err(Limit::UnsupportedForm);
            }
            let defined = view.defines.subs.iter().filter(|sub| sub.name == name && sub.package == *package).count();
            if defined > 0 {
                if defined > 1 {
                    return Err(Limit::AmbiguousBinding);
                }
                if !view.subs.contains(&qualified) {
                    return Err(Limit::UnsupportedForm);
                }
                found.push((Target { path: view.path.clone(), qualified_name: qualified.clone() }, Vec::new()));
            }
            for import in facts.uses.iter().filter(|import| import.package == *package) {
                if import.module.starts_with(|c: char| c.is_lowercase()) {
                    // A pragma: `constant`, `subs` and `vars` can name subs.
                    let names = matches!(&import.list, ImportList::Names(names) if names.iter().any(|item| item == name));
                    if names || (import.list == ImportList::Computed && matches!(import.module.as_str(), "constant" | "subs")) {
                        return Err(Limit::UnsupportedForm);
                    }
                    continue;
                }
                let asked = match &import.list {
                    ImportList::Default => Some(Asked::Default),
                    ImportList::Computed => return Err(Limit::UnsupportedForm),
                    ImportList::Names(items) => {
                        if items.iter().any(|item| item.starts_with(['!', '/', '-'])) {
                            return Err(Limit::UnsupportedForm);
                        }
                        if items.iter().any(|item| item == name) {
                            Some(Asked::Explicit)
                        } else {
                            // Each tag is asked on its own; one that holds
                            // the name provides it.
                            let mut provided = None;
                            for tag in items.iter().filter_map(|item| item.strip_prefix(':')) {
                                if !matches!(self.export(&import.module, name, Asked::Tag(tag), depth + 1)?, Provided::No) {
                                    provided = Some(Asked::Tag(tag));
                                    break;
                                }
                            }
                            provided
                        }
                    }
                };
                let Some(asked) = asked else { continue };
                if facts.dynamic_inc {
                    return Err(Limit::DynamicImport);
                }
                match self.export(&import.module, name, asked, depth + 1)? {
                    Provided::No => {}
                    Provided::Outside => outside += 1,
                    Provided::MaybeOutside => maybe_outside = true,
                    Provided::Sub((target, mut route)) => {
                        route.insert(0, RouteStep { kind: RouteKind::Import, path: view.path.clone(), span: import.span.clone() });
                        found.push((target, route));
                    }
                }
            }
        }
        let mut targets: Vec<&Target> = found.iter().map(|(target, _)| target).collect();
        targets.dedup();
        match (targets.len() + outside, maybe_outside) {
            (0, _) => Ok(None),
            (1, true) => Err(Limit::OutsideScope),
            (1, false) => Ok(found.into_iter().next()),
            _ => Err(Limit::AmbiguousBinding),
        }
    }

    /// What `use module LIST` provides for `name`, asked as `asked`.
    fn export(&self, module: &str, name: &str, asked: Asked<'_>, depth: usize) -> Res<Provided> {
        if depth > MAX_DEPTH {
            return Err(Limit::UnsupportedForm);
        }
        let Some(path) = self.module_file(module)? else {
            return Ok(match asked {
                Asked::Explicit => Provided::Outside,
                Asked::Default | Asked::Tag(_) => Provided::MaybeOutside,
            });
        };
        let view = self.input_view(&path).expect("a module file is an input");
        let package = Some(module.to_string());
        if !view.facts.declares(module) {
            return Err(Limit::UnsupportedForm);
        }
        let exports = view.facts.packages.get(&package).cloned().unwrap_or_default();
        if exports.custom_import {
            return Err(Limit::DynamicImport);
        }
        if !exports.exporter {
            return Err(Limit::UnsupportedForm);
        }
        let listed = match asked {
            Asked::Explicit => exports.export.iter().chain(&exports.export_ok).any(|item| item == name),
            Asked::Default => exports.export.iter().any(|item| item == name),
            Asked::Tag("DEFAULT") => exports.export.iter().any(|item| item == name),
            Asked::Tag(tag) => exports.tags.get(tag).is_some_and(|items| items.iter().any(|item| item == name)),
        };
        if !listed {
            return if exports.computed { Err(Limit::UnsupportedForm) } else { Ok(Provided::No) };
        }
        if exports.conditional {
            return Err(Limit::ConditionalDeclaration);
        }
        self.module_sub(&view, module, name, depth).map(|bound| bound.map_or(Provided::Outside, Provided::Sub))
    }

    /// The sub `name` an exporting module's package binds: its own named
    /// sub, or the one its re-export report forwards.
    fn module_sub(&self, view: &FileView, module: &str, name: &str, depth: usize) -> Res<Option<Bound>> {
        let report = self.files.get(&view.path).and_then(|file| file.reexports.as_ref()).ok_or(Limit::UnsupportedForm)?;
        let reasons: Vec<ReexportLimitReason> = match report.coverage.state {
            ReexportCoverageState::Limited => report.coverage.limits.iter().map(|limit| limit.reason).collect(),
            _ => Vec::new(),
        };
        if reasons.contains(&ReexportLimitReason::DynamicForwarding) {
            return Err(Limit::DynamicImport);
        }
        if reasons.iter().any(|reason| matches!(reason, ReexportLimitReason::ParseError | ReexportLimitReason::GrammarGap)) {
            return Err(Limit::UnsupportedForm);
        }
        if view.facts.typeglobs.iter().any(|glob| glob.rsplit("::").next() == Some(name)) {
            return Err(Limit::UnmodeledScopeRule);
        }
        let package = Some(module.to_string());
        let defined = view.facts.subs.iter().filter(|sub| sub.name == name && sub.package == package).count();
        let forwards: Vec<_> = report
            .entries
            .iter()
            .filter(|entry| entry.form == ReexportForm::Named && entry.scope.as_deref() == Some(module) && entry.exported_name.as_deref() == Some(name))
            .collect();
        match (defined, forwards.as_slice()) {
            (1, []) => {
                let qualified = format!("{module}::{name}");
                if !view.subs.contains(&qualified) {
                    return Err(Limit::UnsupportedForm);
                }
                Ok(Some((Target { path: view.path.clone(), qualified_name: qualified }, Vec::new())))
            }
            (0, [entry]) => {
                if entry.conditional {
                    return Err(Limit::ConditionalDeclaration);
                }
                if reasons.contains(&ReexportLimitReason::ReboundBinding) {
                    return Err(Limit::UnmodeledScopeRule);
                }
                let (Some(source), Some(original)) = (entry.source.as_deref(), entry.original_name.as_deref()) else {
                    return Err(Limit::UnsupportedForm);
                };
                let step = RouteStep { kind: RouteKind::Reexport, path: view.path.clone(), span: entry.statement_span.clone() };
                match self.export(source, original, Asked::Explicit, depth + 1)? {
                    Provided::Sub((target, mut route)) => {
                        route.insert(0, step);
                        Ok(Some((target, route)))
                    }
                    Provided::Outside | Provided::MaybeOutside => Ok(None),
                    Provided::No => Err(Limit::UnsupportedForm),
                }
            }
            // Listed but neither defined nor forwarded: with a complete
            // report and no other route that installs subs, the package binds
            // nothing (a removed sub); otherwise a route not modeled may.
            (0, []) => {
                let exports = view.facts.packages.get(&package);
                if reasons.is_empty() && !view.facts.string_eval && !exports.is_some_and(|exports| exports.autoload) {
                    Ok(None)
                } else {
                    Err(Limit::UnsupportedForm)
                }
            }
            _ => Err(Limit::AmbiguousBinding),
        }
    }

    fn lookup(&self, site: &UseSite<'_>, occurrence: &Occurrence) -> Res<Option<Bound>> {
        let name = occurrence.target.name.as_str();
        let facts = self.facts_of_site(site);
        let pos = occurrence.span.start_byte as usize;
        let written = occurrence.target.qualified_name.as_deref().unwrap_or(name);
        if facts.in_statement(pos) || name.starts_with(['$', '@', '%', '&', '*']) {
            return Err(Limit::UnsupportedForm);
        }
        if let Some((receiver, _)) = written.split_once("->") {
            // A method call dispatches through `@ISA` at run time.
            return Err(if receiver.starts_with('$') { Limit::UnwrittenReceiverType } else { Limit::UnsupportedForm });
        }
        if facts.lexical_subs.iter().any(|(lexical, start, end)| lexical == name && *start < pos && pos < *end) {
            return Err(Limit::UnmodeledScopeRule);
        }
        let site_view = match self.input_view(site.path) {
            Some(input) => FileView { path: input.path, facts, defines: input.defines, subs: input.subs },
            None => FileView { path: site.path.to_path_buf(), defines: facts.clone(), facts, subs: subs(site.index) },
        };
        match written.rsplit_once("::") {
            Some((qualifier, last)) if last == name => {
                let package = package_of(qualifier.trim_start_matches("::"));
                let views = match &package {
                    None => vec![site_view],
                    Some(package) => self.package_files(&site_view, package),
                };
                if views.is_empty() {
                    return Ok(None);
                }
                let found = self.binding(&views, &package, name, 0)?;
                // The written package is a module path segment of the route.
                Ok(found.map(|(target, mut route)| {
                    if let Some(package) = &package
                        && let Some(view) = views.iter().find(|view| view.path == target.path).or(views.first())
                        && let Some(span) = view.facts.package_statements.get(package)
                    {
                        route.insert(0, RouteStep { kind: RouteKind::Module, path: view.path.clone(), span: span.clone() });
                    }
                    (target, route)
                }))
            }
            Some(_) => Err(Limit::UnsupportedForm),
            None => {
                let package = site_view.facts.package_at(pos);
                // Another file of the same package may define the name too,
                // when both are loaded.
                if let Some(package) = &package {
                    let elsewhere = self
                        .package_files(&site_view, package)
                        .iter()
                        .filter(|view| view.path != site_view.path)
                        .any(|view| view.defines.subs.iter().any(|sub| sub.name == name && sub.package.as_deref() == Some(package)));
                    if elsewhere {
                        return Err(Limit::AmbiguousBinding);
                    }
                }
                self.binding(std::slice::from_ref(&site_view), &package, name, 0)
            }
        }
    }
}

impl PackageResolver for PerlResolver {
    fn resolve(&self, site: &UseSite<'_>, occurrence: &Occurrence) -> Lookup {
        match self.lookup(site, occurrence) {
            Ok(Some((target, route))) => Lookup::Unique { target, route },
            Ok(None) => Lookup::Missing,
            Err(limit) => Lookup::Limited(limit),
        }
    }
}

fn subs(index: &FileSymbolIndex) -> HashSet<String> {
    index
        .symbols
        .iter()
        .filter(|record| record.scope != SymbolScope::Local && matches!(record.kind, SymbolKindV2::Function | SymbolKindV2::Method))
        .map(|record| record.identity.qualified_name.clone())
        .collect()
}
