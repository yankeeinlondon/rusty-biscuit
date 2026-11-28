//! The C and C++ (native family) package resolver: textual includes.
//!
//! A use is looked up in its translation unit: the use site's own file plus
//! every header reached through unconditional quoted `#include`s whose path,
//! relative to the including file, names a file of the inventory, followed
//! recursively. A conventional include guard is not a conditional. Headers
//! the preprocessor might also reach (angle includes or quoted paths that
//! only match through include directories, conditional includes, computed
//! includes) are uncertain alternatives: a name they could declare is
//! limited, never guessed. A `.h` header is always parsed as C, whoever
//! includes it; a header that does not parse as C limits every binding into
//! it.
//!
//! The binding must be unique. A declaration-only binding (a function
//! prototype, an `extern` variable, a member function declared without a
//! body) binds to that declaration only when no separate definition of the
//! name exists in the package: linking a declaration to a definition in
//! another file is never proven, so such a use is
//! [`ResolutionLimit::UnsupportedForm`] for both the declaration and the
//! definition. A visible definition wins over its own prototypes. `static`
//! definitions have internal linkage and are never a link target.
//!
//! C rules live here (ordinary and tag name spaces, block scopes,
//! macros, fields through a written tagged struct type); the C++ additions
//! (namespaces, qualified paths, `using`, class members) are in
//! [`super::cpp`]. User contract: `tree-hugger/docs/blast-radius.md`.

pub(crate) mod facts;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use facts::{Facts, IncludeForm, WrittenType, text};
use tree_sitter::{Node, Tree};

use super::cpp;
use super::resolver::{Lookup, PackageResolver, ResolverContext, RouteKind, RouteStep, Target, UseSite};
use crate::file::source_file::SourceFile;
use crate::shared::{
    FileSymbolIndex, Modifier, Occurrence, OccurrenceKind, ProgrammingLanguage, SymbolKindV2, SymbolRecord, SymbolRef,
    SymbolScope, TextSpan,
};

pub(crate) use super::resolver::ResolutionLimit as Limit;

pub(crate) type Res<T> = Result<T, Limit>;

pub(crate) fn build(cx: &ResolverContext<'_>) -> Box<dyn PackageResolver> {
    Box::new(NativeResolver::new(cx))
}

/// One non-local declaration of a file.
#[derive(Debug, Clone)]
pub(crate) struct Decl {
    pub name: String,
    /// The in-file qualified name (`Point.x` in C, `geo::Shape::w` in C++).
    pub qualified: String,
    pub kind: SymbolKindV2,
    pub scope: SymbolScope,
    pub body: bool,
    pub static_storage: bool,
    /// A C++ `static` member.
    pub static_member: bool,
    pub is_virtual: bool,
    /// The name token's start byte.
    pub at: usize,
}

/// A namespace-scope `using` from the file's C++ re-export evidence.
#[derive(Debug, Clone)]
pub(crate) struct Using {
    /// The named form's name; `None` for `using namespace`.
    pub named: Option<String>,
    /// The qualifier (named form) or the nominated namespace, as written.
    pub source: String,
    /// The enclosing namespace; empty at file scope.
    pub scope: String,
    pub span: TextSpan,
    pub conditional: bool,
}

pub(crate) struct NativeFile {
    pub path: PathBuf,
    pub language: ProgrammingLanguage,
    source: SourceFile,
    pub decls: Vec<Decl>,
    pub usings: Vec<Using>,
    /// The re-export evidence is limited (damaged `using`, module syntax).
    pub reexports_limited: bool,
    facts: OnceLock<Arc<Facts>>,
}

impl NativeFile {
    fn new(path: &Path, source: &SourceFile, index: &FileSymbolIndex) -> Self {
        let decls = index.symbols.iter().filter(|record| record.scope != SymbolScope::Local).map(decl).collect();
        let report = index.reexports.as_ref();
        let usings = report
            .into_iter()
            .flat_map(|report| &report.entries)
            .filter_map(|entry| {
                use crate::shared::ReexportForm as F;
                let named = match entry.form {
                    F::Named => Some(entry.exported_name.clone()?),
                    F::Wildcard if entry.caveats.contains(&crate::shared::ReexportCaveat::FallbackLookup) => None,
                    _ => return None,
                };
                Some(Using {
                    named,
                    source: entry.source.clone()?,
                    scope: entry.scope.clone().unwrap_or_default(),
                    span: entry.statement_span.clone(),
                    conditional: entry.conditional,
                })
            })
            .collect();
        let reexports_limited = report.is_some_and(|report| !report.coverage.limits.is_empty());
        Self {
            path: path.to_path_buf(),
            language: index.language,
            source: source.clone(),
            decls,
            usings,
            reexports_limited,
            facts: OnceLock::new(),
        }
    }

    pub fn facts(&self) -> Arc<Facts> {
        self.facts
            .get_or_init(|| {
                let parsed = facts::parse(self.language, self.source.source());
                Arc::new(parsed.map(|tree| facts::read(&tree, self.source.source())).unwrap_or_default())
            })
            .clone()
    }

    pub fn is_cpp(&self) -> bool {
        self.language == ProgrammingLanguage::Cpp
    }

    /// The qualified name in C++ spelling (C members join with `.`).
    pub fn cpp_name(&self, decl: &Decl) -> String {
        if self.is_cpp() { decl.qualified.clone() } else { decl.qualified.replace('.', "::") }
    }

    pub fn target(&self, decl: &Decl) -> Target {
        Target { path: self.path.clone(), qualified_name: decl.qualified.clone() }
    }

    /// A definition other files can link to, or a visible one that wins
    /// over its prototypes.
    pub fn is_definition(&self, decl: &Decl) -> bool {
        match decl.kind {
            SymbolKindV2::Function | SymbolKindV2::Method | SymbolKindV2::Constructor => decl.body,
            SymbolKindV2::Variable => decl.scope == SymbolScope::Item && !self.facts().is_extern_only(decl.at),
            _ => false,
        }
    }
}

fn decl(record: &SymbolRecord) -> Decl {
    let at = record.source.name_span.as_ref().unwrap_or(&record.source.declaration_span).start_byte as usize;
    Decl {
        name: record.identity.name.clone(),
        qualified: record.identity.qualified_name.clone(),
        kind: record.kind,
        scope: record.scope,
        body: record.source.body_span.is_some(),
        static_storage: record.modifiers.contains(&Modifier::StaticStorage),
        static_member: record.modifiers.contains(&Modifier::Static),
        is_virtual: record
            .modifiers
            .iter()
            .any(|modifier| matches!(modifier, Modifier::Custom(word) if word == "virtual" || word == "override")),
        at,
    }
}

/// A file of a translation unit: the use site's own source, or an input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum FileId {
    Site,
    Input(usize),
}

/// What a use site's translation unit reaches.
#[derive(Debug, Default)]
pub(crate) struct Tu {
    /// Proven reachable, in include order, each with its include route.
    pub definite: Vec<(FileId, Vec<RouteStep>)>,
    /// Possibly reachable, with why it is uncertain.
    pub maybe: Vec<(FileId, Limit)>,
    /// A computed `#include` could reach any file.
    pub dynamic: bool,
}

impl Tu {
    pub fn route(&self, id: FileId) -> Vec<RouteStep> {
        self.definite.iter().find(|(file, _)| *file == id).map(|(_, route)| route.clone()).unwrap_or_default()
    }
}

/// A use site parsed once: its tree, its file model and its translation
/// unit.
pub(crate) struct Site {
    pub tree: Tree,
    pub file: NativeFile,
    pub tu: Tu,
}

/// One proven binding.
#[derive(Debug, Clone)]
pub(crate) struct Found {
    pub id: FileId,
    pub decl: Decl,
    /// Every record kind under the target (a struct and its same-named
    /// typedef share one).
    pub kinds: Vec<SymbolKindV2>,
    pub route: Vec<RouteStep>,
}

/// A candidate declaration reached by a lookup.
#[derive(Clone, Copy)]
pub(crate) struct Cand<'a> {
    pub id: FileId,
    pub file: &'a NativeFile,
    pub decl: &'a Decl,
}

/// What the block scopes around a use bind its name to.
pub(crate) enum Local {
    None,
    /// A local declaration, with its written type when it has one.
    Bound(WrittenType),
    Limited(Limit),
}

pub(crate) struct NativeResolver {
    root: PathBuf,
    pub files: Vec<NativeFile>,
    by_path: HashMap<PathBuf, usize>,
    sites: Mutex<HashMap<String, Arc<Site>>>,
}

impl NativeResolver {
    fn new(cx: &ResolverContext<'_>) -> Self {
        let files: Vec<NativeFile> = cx.files.iter().map(|input| NativeFile::new(input.path, input.source, input.index)).collect();
        let by_path = files.iter().enumerate().map(|(position, file)| (file.path.clone(), position)).collect();
        Self { root: cx.scope.root.clone(), files, by_path, sites: Mutex::new(HashMap::new()) }
    }

    fn site(&self, site: &UseSite<'_>) -> Option<Arc<Site>> {
        let key = format!("{}\0{}", site.path.display(), site.source.hash());
        let mut memo = self.sites.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(found) = memo.get(&key) {
            return Some(found.clone());
        }
        let language = site.index.language;
        let tree = facts::parse(language, site.source.source())?;
        let file = NativeFile::new(site.path, site.source, site.index);
        let _ = file.facts.set(Arc::new(facts::read(&tree, site.source.source())));
        let tu = self.translation_unit(&file);
        let built = Arc::new(Site { tree, file, tu });
        memo.insert(key, built.clone());
        Some(built)
    }

    pub fn file<'a>(&'a self, site: &'a Site, id: FileId) -> &'a NativeFile {
        match id {
            FileId::Site => &site.file,
            FileId::Input(position) => &self.files[position],
        }
    }

    /// Every file of the package: the site's own model in place of its input.
    pub fn all<'a>(&'a self, site: &'a Site) -> impl Iterator<Item = (FileId, &'a NativeFile)> {
        std::iter::once((FileId::Site, &site.file)).chain(
            self.files.iter().enumerate().filter(|(_, file)| file.path != site.file.path).map(|(at, file)| (FileId::Input(at), file)),
        )
    }

    fn id_of(&self, site_path: &Path, path: &Path) -> Option<FileId> {
        if path == site_path {
            return Some(FileId::Site);
        }
        self.by_path.get(path).map(|&position| FileId::Input(position))
    }

    /// The inventory file a quoted include names relative to its includer.
    fn relative(&self, site_path: &Path, includer: &Path, written: &str) -> Option<FileId> {
        let joined = normalize(&includer.parent()?.join(written))?;
        if !joined.starts_with(&self.root) {
            return None;
        }
        self.id_of(site_path, &joined)
    }

    /// Inventory files an include directory could make `written` name.
    fn by_suffix(&self, site_path: &Path, written: &str) -> Vec<FileId> {
        let written = Path::new(written);
        if written.is_absolute() || written.components().any(|part| !matches!(part, Component::Normal(_))) {
            return Vec::new();
        }
        let mut found: Vec<FileId> = self
            .files
            .iter()
            .filter(|file| file.path.ends_with(written))
            .filter_map(|file| self.id_of(site_path, &file.path))
            .collect();
        found.dedup();
        found
    }

    fn translation_unit(&self, site_file: &NativeFile) -> Tu {
        let site_path = site_file.path.clone();
        let get = |id: FileId| match id {
            FileId::Site => site_file,
            FileId::Input(position) => &self.files[position],
        };
        let mut tu = Tu::default();
        let mut seen: HashSet<FileId> = HashSet::new();
        let mut maybe: Vec<(FileId, Limit)> = Vec::new();
        // Depth first, in include order, so each route is the textual one.
        let mut stack: Vec<(FileId, Vec<RouteStep>)> = vec![(FileId::Site, Vec::new())];
        while let Some((id, route)) = stack.pop() {
            if !seen.insert(id) {
                continue;
            }
            let file = get(id);
            tu.definite.push((id, route.clone()));
            let mut next = Vec::new();
            for include in &file.facts().includes {
                match &include.form {
                    IncludeForm::Quoted(written) => match self.relative(&site_path, &file.path, written) {
                        Some(target) if include.conditional => maybe.push((target, Limit::ConditionalDeclaration)),
                        Some(target) => {
                            let mut route = route.clone();
                            route.push(RouteStep { kind: RouteKind::Import, path: file.path.clone(), span: include.span.clone() });
                            next.push((target, route));
                        }
                        None => maybe.extend(self.by_suffix(&site_path, written).into_iter().map(|id| (id, Limit::AmbiguousModuleRoute))),
                    },
                    IncludeForm::Angle(written) => {
                        maybe.extend(self.by_suffix(&site_path, written).into_iter().map(|id| (id, Limit::AmbiguousModuleRoute)));
                    }
                    IncludeForm::Computed => tu.dynamic = true,
                }
            }
            stack.extend(next.into_iter().rev());
        }
        // Whatever an uncertain header reaches is uncertain too.
        let mut maybe_seen: HashSet<FileId> = HashSet::new();
        while let Some((id, limit)) = maybe.pop() {
            if seen.contains(&id) || !maybe_seen.insert(id) {
                continue;
            }
            tu.maybe.push((id, limit));
            let file = get(id);
            for include in &file.facts().includes {
                match &include.form {
                    IncludeForm::Quoted(written) => match self.relative(&site_path, &file.path, written) {
                        Some(target) => maybe.push((target, limit)),
                        None => maybe.extend(self.by_suffix(&site_path, written).into_iter().map(|id| (id, limit))),
                    },
                    IncludeForm::Angle(written) => maybe.extend(self.by_suffix(&site_path, written).into_iter().map(|id| (id, limit))),
                    IncludeForm::Computed => tu.dynamic = true,
                }
            }
        }
        tu
    }

    /// The declarations of the translation unit matching `wanted`, and the
    /// limits of the uncertain ones.
    pub fn gather<'a>(&'a self, site: &'a Site, wanted: impl Fn(&NativeFile, &Decl) -> bool) -> (Vec<Cand<'a>>, BTreeSet<Limit>) {
        let mut cands = Vec::new();
        let mut limits = BTreeSet::new();
        for (id, _) in &site.tu.definite {
            let file = self.file(site, *id);
            for decl in file.decls.iter().filter(|decl| wanted(file, decl)) {
                if file.facts().in_conditional(decl.at) {
                    limits.insert(Limit::ConditionalDeclaration);
                } else {
                    cands.push(Cand { id: *id, file, decl });
                }
            }
        }
        for (id, limit) in &site.tu.maybe {
            let file = self.file(site, *id);
            if file.decls.iter().any(|decl| wanted(file, decl)) {
                limits.insert(*limit);
            }
        }
        if site.tu.dynamic {
            let reached: HashSet<FileId> =
                site.tu.definite.iter().map(|(id, _)| *id).chain(site.tu.maybe.iter().map(|(id, _)| *id)).collect();
            let others = self.all(site).filter(|(id, _)| !reached.contains(id));
            if others.into_iter().any(|(_, file)| file.decls.iter().any(|decl| wanted(file, decl))) {
                limits.insert(Limit::DynamicImport);
            }
        }
        (cands, limits)
    }

    /// The one binding among `cands`, `None` when there are none.
    pub fn decide(&self, site: &Site, mut cands: Vec<Cand<'_>>, limits: BTreeSet<Limit>) -> Res<Option<Found>> {
        if let Some(limit) = limits.into_iter().next() {
            return Err(limit);
        }
        if cands.is_empty() {
            return Ok(None);
        }
        // The preprocessor replaces a macro name before anything else sees it.
        if cands.iter().any(|cand| cand.decl.kind == SymbolKindV2::Macro) {
            cands.retain(|cand| cand.decl.kind == SymbolKindV2::Macro);
        }
        if cands.iter().any(|cand| cand.file.facts().has_error) {
            return Err(Limit::UnsupportedForm);
        }
        if cands.iter().any(|cand| cand.file.is_cpp() && cand.file.facts().in_template(cand.decl.at)) {
            return Err(Limit::UnsupportedForm);
        }
        let linkish = |cand: &Cand<'_>| {
            matches!(
                cand.decl.kind,
                SymbolKindV2::Function | SymbolKindV2::Method | SymbolKindV2::Constructor | SymbolKindV2::Variable
            )
        };
        let mut targets: Vec<Target> = cands.iter().map(|cand| cand.file.target(cand.decl)).collect();
        targets.sort();
        targets.dedup();
        let pick = |target: &Target| -> Found {
            let matching: Vec<&Cand<'_>> = cands.iter().filter(|cand| cand.file.target(cand.decl) == *target).collect();
            let first = matching[0];
            Found {
                id: first.id,
                decl: first.decl.clone(),
                kinds: matching.iter().map(|cand| cand.decl.kind).collect(),
                route: site.tu.route(first.id),
            }
        };
        if !cands.iter().all(linkish) {
            if cands.iter().any(linkish) || targets.len() > 1 {
                return Err(Limit::AmbiguousBinding);
            }
            return Ok(Some(pick(&targets[0])));
        }
        if overloaded(&cands) {
            return Err(Limit::MultipleMemberCandidates);
        }
        let definitions: BTreeSet<Target> =
            cands.iter().filter(|cand| cand.file.is_definition(cand.decl)).map(|cand| cand.file.target(cand.decl)).collect();
        match definitions.len() {
            1 => Ok(Some(pick(definitions.first().expect("one definition")))),
            0 if targets.len() == 1 => {
                let target = &targets[0];
                let first = &cands[0];
                let qualified = first.file.is_cpp().then(|| first.file.cpp_name(first.decl));
                if self.defined_elsewhere(site, &first.decl.name, Some(target), qualified.as_deref()) {
                    return Err(Limit::UnsupportedForm);
                }
                Ok(Some(pick(target)))
            }
            _ => Err(Limit::AmbiguousBinding),
        }
    }

    /// Whether a definition of `name` that another file could link to (not
    /// `static`) exists in the package outside `except`. `qualified` is the
    /// C++ spelling of a C++ declaration being linked: only a definition of
    /// that name, or one recorded under its bare name (an out-of-line
    /// `int A::f() {}`), can be its definition.
    pub fn defined_elsewhere(&self, site: &Site, name: &str, except: Option<&Target>, qualified: Option<&str>) -> bool {
        self.all(site).any(|(_, file)| {
            file.decls.iter().any(|decl| {
                decl.name == name
                    && !decl.static_storage
                    && file.is_definition(decl)
                    && except.is_none_or(|except| file.target(decl) != *except)
                    && qualified.is_none_or(|qualified| file.cpp_name(decl) == qualified || decl.qualified == decl.name)
            })
        })
    }

    /// Whether the translation unit defines a function-like macro `name`.
    pub fn is_fn_macro(&self, site: &Site, name: &str) -> bool {
        site.tu.definite.iter().any(|(id, _)| self.file(site, *id).facts().fn_macros.contains(name))
    }

    /// Limits that hold for any name of the use at `node`: an argument of a
    /// function-like macro (it may paste or stringize it), an `#undef`.
    pub fn preprocessor_limit(&self, site: &Site, node: Node<'_>, name: &str) -> Option<Limit> {
        let mut current = node.parent();
        while let Some(parent) = current {
            if parent.kind() == "argument_list"
                && let Some(call) = parent.parent()
                && call.kind() == "call_expression"
                && let Some(function) = call.child_by_field_name("function")
                && function.kind() == "identifier"
                && self.is_fn_macro(site, text(function, site.file.source.source()))
            {
                return Some(Limit::UnsupportedForm);
            }
            current = parent.parent();
        }
        if site.tu.definite.iter().any(|(id, _)| self.file(site, *id).facts().undefs.contains(name)) {
            return Some(Limit::UnmodeledScopeRule);
        }
        None
    }

    /// The verdict when no declaration of the package is visible.
    pub fn nothing_visible(&self, site: &Site, name: &str) -> Lookup {
        // An implicit declaration, or one a build flag injects, may still
        // link to a definition.
        if self.defined_elsewhere(site, name, None, None) {
            return Lookup::Limited(Limit::UnsupportedForm);
        }
        if site.tu.definite.iter().any(|(id, _)| self.file(site, *id).facts().pasting) {
            return Lookup::Limited(Limit::UnsupportedForm);
        }
        Lookup::Missing
    }

    pub fn source<'a>(&self, site: &'a Site) -> &'a str {
        site.file.source.source()
    }

    fn lookup_occurrence(&self, site: &Site, occurrence: &Occurrence) -> Lookup {
        let span = &occurrence.span;
        let root = site.tree.root_node();
        let Some(node) = root.descendant_for_byte_range(span.start_byte as usize, span.end_byte as usize) else {
            return Lookup::Limited(Limit::UnsupportedForm);
        };
        let name = occurrence.target.name.as_str();
        if text(node, self.source(site)) != name {
            return Lookup::Limited(Limit::UnsupportedForm);
        }
        let call = occurrence.kind == OccurrenceKind::Call;
        if let Some(parent) = node.parent()
            && parent.kind() == "field_expression"
            && parent.child_by_field_name("field").is_some_and(|field| field.id() == node.id())
        {
            return self.finish(site, self.member(site, parent, name));
        }
        if site.file.is_cpp() {
            return cpp::lookup(self, site, node, occurrence, call);
        }
        self.unqualified_c(site, node, name, call)
    }

    fn unqualified_c(&self, site: &Site, node: Node<'_>, name: &str, call: bool) -> Lookup {
        match local(node, name, self.source(site), false) {
            Local::None => {}
            Local::Bound(_) => return Lookup::Missing,
            Local::Limited(limit) => return Lookup::Limited(limit),
        }
        if let Some(limit) = self.preprocessor_limit(site, node, name) {
            return Lookup::Limited(limit);
        }
        let tag = is_tag_use(node);
        let (cands, limits) = self.gather(site, |file, decl| c_matches(file, decl, name, tag));
        match self.decide(site, cands, limits) {
            Err(limit) => Lookup::Limited(limit),
            Ok(None) => self.nothing_visible(site, name),
            Ok(Some(found)) if call && !callable(&found.kinds, false) => Lookup::Limited(Limit::UnsupportedForm),
            Ok(Some(found)) => self.unique(site, found),
        }
    }

    pub fn unique(&self, site: &Site, found: Found) -> Lookup {
        Lookup::Unique { target: self.file(site, found.id).target(&found.decl), route: found.route }
    }

    /// A member or path lookup's verdict.
    pub fn finish(&self, site: &Site, result: Res<Option<Found>>) -> Lookup {
        match result {
            Ok(Some(found)) => self.unique(site, found),
            Ok(None) => Lookup::Missing,
            Err(limit) => Lookup::Limited(limit),
        }
    }

    /// The field or member a field access `receiver.name` / `receiver->name`
    /// binds to, from the receiver's written type.
    pub fn member(&self, site: &Site, access: Node<'_>, name: &str) -> Res<Option<Found>> {
        let cpp = site.file.is_cpp();
        if cpp && site.file.facts().in_template(access.start_byte()) {
            return Err(Limit::UnsupportedForm);
        }
        let source = self.source(site);
        let operator = access.child_by_field_name("operator").map(|operator| text(operator, source)).unwrap_or_default();
        let receiver = access.child_by_field_name("argument").ok_or(Limit::UnsupportedForm)?;
        let written = self.receiver_type(site, receiver)?;
        match (operator, written.pointers()) {
            ("->", Some(1)) | (".", Some(0)) => {}
            (_, None) => return Err(Limit::UnwrittenReceiverType),
            _ => return Err(Limit::UnsupportedForm),
        }
        let class = self.type_target(site, &written, receiver)?;
        self.member_of(site, &class, name)
    }

    /// The struct, union or class a written type names.
    fn type_target(&self, site: &Site, written: &WrittenType, at: Node<'_>) -> Res<Found> {
        let found = if site.file.is_cpp() {
            let (path, global) = match written {
                WrittenType::Tag { name, .. } => (vec![name.clone()], false),
                WrittenType::Named { path, global, .. } => (path.clone(), *global),
                WrittenType::Other => return Err(Limit::UnwrittenReceiverType),
            };
            cpp::type_path(self, site, at, &path, global)?
        } else {
            let WrittenType::Tag { name, .. } = written else {
                // A typedef name: the tagged type behind it is not followed.
                return Err(Limit::UnsupportedForm);
            };
            let (cands, limits) = self.gather(site, |file, decl| c_matches(file, decl, name, true));
            self.decide(site, cands, limits)?
        };
        let found = found.ok_or(Limit::UnsupportedForm)?;
        let class_like = found.kinds.iter().any(|kind| matches!(kind, SymbolKindV2::Type | SymbolKindV2::Class));
        if !class_like || !found.decl.body {
            return Err(Limit::UnsupportedForm);
        }
        Ok(found)
    }

    /// The member `name` declared by `class`.
    pub fn member_of(&self, site: &Site, class: &Found, name: &str) -> Res<Option<Found>> {
        let file = self.file(site, class.id);
        let joiner = if file.is_cpp() { "::" } else { "." };
        let wanted = format!("{}{joiner}{name}", class.decl.qualified);
        let members: Vec<&Decl> =
            file.decls.iter().filter(|decl| decl.scope == SymbolScope::Member && decl.qualified == wanted).collect();
        let based = file.facts().bases.contains(&class.decl.at);
        let Some(&first) = members.first() else {
            return if based { Err(Limit::UnmodeledScopeRule) } else { Ok(None) };
        };
        let cands: Vec<Cand<'_>> = members.iter().map(|decl| Cand { id: class.id, file, decl }).collect();
        if overloaded(&cands) {
            return Err(Limit::MultipleMemberCandidates);
        }
        let method = matches!(first.kind, SymbolKindV2::Method | SymbolKindV2::Constructor);
        if method {
            // A base class may declare the member virtual, so an own member
            // of a derived class can still dispatch elsewhere.
            let is_static = members.iter().all(|decl| decl.static_member);
            if members.iter().any(|decl| decl.is_virtual) || (based && !is_static) {
                return Err(Limit::MultipleMemberCandidates);
            }
            let qualified = file.is_cpp().then(|| file.cpp_name(first));
            if !members.iter().any(|decl| decl.body)
                && self.defined_elsewhere(site, name, Some(&file.target(first)), qualified.as_deref())
            {
                return Err(Limit::UnsupportedForm);
            }
        }
        let mut route = class.route.clone();
        if route.is_empty() {
            route = site.tu.route(class.id);
        }
        Ok(Some(Found { id: class.id, decl: first.clone(), kinds: members.iter().map(|decl| decl.kind).collect(), route }))
    }

    /// The written type of a receiver expression.
    fn receiver_type(&self, site: &Site, node: Node<'_>) -> Res<WrittenType> {
        let source = self.source(site);
        match node.kind() {
            "identifier" => {
                let name = text(node, source);
                match local(node, name, source, site.file.is_cpp()) {
                    Local::Bound(written) => return Ok(written),
                    Local::Limited(limit) => return Err(limit),
                    Local::None => {}
                }
                let found = if site.file.is_cpp() {
                    cpp::value_path(self, site, node, name)?
                } else {
                    let (cands, limits) = self.gather(site, |file, decl| c_matches(file, decl, name, false));
                    self.decide(site, cands, limits)?
                };
                self.declared_type(site, found)
            }
            "parenthesized_expression" => self.receiver_type(site, node.named_child(0).ok_or(Limit::UnsupportedForm)?),
            "pointer_expression" => {
                let operator = node.child_by_field_name("operator").map(|operator| text(operator, source));
                let argument = node.child_by_field_name("argument").ok_or(Limit::UnsupportedForm)?;
                match operator {
                    Some("*") => match self.receiver_type(site, argument)?.deref() {
                        WrittenType::Other => Err(Limit::UnsupportedForm),
                        written => Ok(written),
                    },
                    _ => Err(Limit::UnwrittenReceiverType),
                }
            }
            "field_expression" => {
                let field = node.child_by_field_name("field").ok_or(Limit::UnsupportedForm)?;
                if field.kind() != "field_identifier" {
                    return Err(Limit::UnsupportedForm);
                }
                let found = self.member(site, node, text(field, source))?;
                self.declared_type(site, found)
            }
            _ => Err(Limit::UnwrittenReceiverType),
        }
    }

    fn declared_type(&self, site: &Site, found: Option<Found>) -> Res<WrittenType> {
        let found = found.ok_or(Limit::UnwrittenReceiverType)?;
        if !found.kinds.iter().any(|kind| matches!(kind, SymbolKindV2::Variable | SymbolKindV2::Field)) {
            return Err(Limit::UnsupportedForm);
        }
        match self.file(site, found.id).facts().types.get(&found.decl.at) {
            Some(WrittenType::Other) | None => Err(Limit::UnwrittenReceiverType),
            Some(written) => Ok(written.clone()),
        }
    }
}

/// Whether function candidates of one name declare different parameter
/// types (C++ overloads).
fn overloaded(cands: &[Cand<'_>]) -> bool {
    let signatures: BTreeSet<String> = cands
        .iter()
        .filter(|cand| cand.file.is_cpp() && matches!(cand.decl.kind, SymbolKindV2::Function | SymbolKindV2::Method))
        .filter_map(|cand| cand.file.facts().signatures.get(&cand.decl.at).cloned())
        .collect();
    signatures.len() > 1
}

/// Whether a candidate of a C translation unit can be named `name` in the
/// ordinary or the tag name space.
pub(crate) fn c_matches(file: &NativeFile, decl: &Decl, name: &str, tag: bool) -> bool {
    if decl.name != name {
        return false;
    }
    let tag_kind = matches!(decl.kind, SymbolKindV2::Type | SymbolKindV2::Enum | SymbolKindV2::Class);
    let placed = decl.scope == SymbolScope::Item || (!file.is_cpp() && decl.kind == SymbolKindV2::EnumVariant);
    placed && tag_kind == tag && !(file.is_cpp() && decl.qualified.contains("::"))
}

/// Whether a binding of `kinds` can be called.
pub(crate) fn callable(kinds: &[SymbolKindV2], cpp: bool) -> bool {
    kinds.iter().any(|kind| {
        matches!(
            kind,
            SymbolKindV2::Function | SymbolKindV2::Method | SymbolKindV2::Constructor | SymbolKindV2::Macro | SymbolKindV2::Variable
        ) || (cpp && matches!(kind, SymbolKindV2::Class | SymbolKindV2::Type | SymbolKindV2::TypeAlias))
    })
}


/// Whether `node` is the tag of a `struct`, `union` or `enum` specifier.
fn is_tag_use(node: Node<'_>) -> bool {
    node.parent().is_some_and(|parent| {
        matches!(parent.kind(), "struct_specifier" | "union_specifier" | "enum_specifier")
            && parent.child_by_field_name("name").is_some_and(|name| name.id() == node.id())
    })
}

/// The block-scope binding of `name` at `node`: a parameter, a local
/// declaration before it, a local typedef or tagged type.
pub(crate) fn local(node: Node<'_>, name: &str, source: &str, cpp: bool) -> Local {
    let pos = node.start_byte();
    let tag = is_tag_use(node);
    let mut current = node.parent();
    while let Some(scope) = current {
        let found = match scope.kind() {
            "compound_statement" => block(scope, name, pos, source, tag, cpp),
            "function_definition" => function_declarator(scope).and_then(|declarator| parameters(declarator, name, source)),
            "lambda_expression" => scope.child_by_field_name("declarator").and_then(|declarator| parameters(declarator, name, source)),
            "catch_clause" => scope.child_by_field_name("parameters").and_then(|list| parameter_list(list, name, source)),
            "for_statement" => scope.child_by_field_name("initializer").and_then(|init| declaration(init, name, pos, source, tag)),
            "for_range_loop" => scope.child_by_field_name("body")
                .filter(|body| body.start_byte() <= pos)
                .and_then(|_| declaration(scope, name, pos, source, tag))
                .or_else(|| initializer_declaration(scope, name, pos, source, tag)),
            "if_statement" | "switch_statement" | "while_statement" if cpp => scope.child_by_field_name("condition")
                .filter(|condition| condition.kind() == "condition_clause")
                .and_then(|condition| {
                    condition.child_by_field_name("value").filter(|value| value.kind() == "declaration")
                        .and_then(|decl| declaration(decl, name, pos, source, tag))
                        .or_else(|| initializer_declaration(condition, name, pos, source, tag))
                }),
            _ => None,
        };
        if let Some(found) = found {
            return found;
        }
        current = scope.parent();
    }
    Local::None
}

fn initializer_declaration(node: Node<'_>, name: &str, pos: usize, source: &str, tag: bool) -> Option<Local> {
    node.child_by_field_name("initializer")
        .and_then(|initializer| initializer.named_child(0))
        .filter(|inner| inner.kind() == "declaration")
        .and_then(|inner| declaration(inner, name, pos, source, tag))
}

fn function_declarator(definition: Node<'_>) -> Option<Node<'_>> {
    let mut current = definition.child_by_field_name("declarator")?;
    loop {
        if current.kind() == "function_declarator" {
            return Some(current);
        }
        current = current.child_by_field_name("declarator").or_else(|| match current.kind() {
            "reference_declarator" | "parenthesized_declarator" | "attributed_declarator" => current.named_child(0),
            _ => None,
        })?;
    }
}

fn parameters(declarator: Node<'_>, name: &str, source: &str) -> Option<Local> {
    parameter_list(declarator.child_by_field_name("parameters")?, name, source)
}

fn parameter_list(list: Node<'_>, name: &str, source: &str) -> Option<Local> {
    let mut cursor = list.walk();
    let found = list.named_children(&mut cursor).find_map(|parameter| {
        facts::declared(parameter, source).into_iter().find(|(declared, _)| text(*declared, source) == name)
    });
    found.map(|(_, written)| Local::Bound(written))
}

/// A declaration statement's binding of `name`, if it is complete before
/// `pos`.
fn declaration(node: Node<'_>, name: &str, pos: usize, source: &str, tag: bool) -> Option<Local> {
    if tag {
        let defines = node.child_by_field_name("type").is_some_and(|ty| {
            matches!(ty.kind(), "struct_specifier" | "union_specifier" | "enum_specifier")
                && ty.child_by_field_name("body").is_some()
                && ty.child_by_field_name("name").is_some_and(|tag| text(tag, source) == name && tag.end_byte() <= pos)
        });
        return defines.then_some(Local::Bound(WrittenType::Other));
    }
    let mut names = Vec::new();
    let mut cursor = node.walk();
    for declarator in node.children_by_field_name("declarator", &mut cursor) {
        facts::declarator_names(declarator, 0, false, &mut names);
    }
    let (_, _, _) = names.iter().find(|(declared, _, _)| text(*declared, source) == name && declared.end_byte() <= pos)?;
    // A block-scope function declaration redeclares an outer function.
    if is_function_declarator(node, name, source) {
        return Some(Local::Limited(Limit::UnmodeledScopeRule));
    }
    let written = facts::declared(node, source)
        .into_iter()
        .find(|(declared, _)| text(*declared, source) == name)
        .map(|(_, written)| written)
        .unwrap_or(WrittenType::Other);
    Some(Local::Bound(written))
}

fn is_function_declarator(node: Node<'_>, name: &str, source: &str) -> bool {
    let mut cursor = node.walk();
    node.children_by_field_name("declarator", &mut cursor).any(|declarator| {
        let mut current = Some(declarator);
        while let Some(part) = current {
            if part.kind() == "function_declarator" {
                return part.child_by_field_name("declarator").is_some_and(|inner| text(inner, source) == name);
            }
            current = part.child_by_field_name("declarator");
        }
        false
    })
}

fn block(scope: Node<'_>, name: &str, pos: usize, source: &str, tag: bool, cpp: bool) -> Option<Local> {
    let mut cursor = scope.walk();
    for item in scope.named_children(&mut cursor) {
        if item.start_byte() >= pos {
            break;
        }
        let found = match item.kind() {
            "declaration" => declaration(item, name, pos, source, tag),
            "type_definition" if !tag => {
                let mut names = Vec::new();
                let mut inner = item.walk();
                for declarator in item.children_by_field_name("declarator", &mut inner) {
                    facts::declarator_names(declarator, 0, false, &mut names);
                }
                names.iter().any(|(declared, _, _)| text(*declared, source) == name).then_some(Local::Bound(WrittenType::Other))
            }
            "using_declaration" | "alias_declaration" | "namespace_alias_definition" if cpp => {
                Some(Local::Limited(Limit::UnmodeledScopeRule))
            }
            _ => None,
        };
        if found.is_some() {
            return found;
        }
    }
    None
}

/// `path` with `.` and `..` folded; `None` when it climbs above its root.
fn normalize(path: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    return None;
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    Some(out)
}

impl PackageResolver for NativeResolver {
    fn resolve(&self, site: &UseSite<'_>, occurrence: &Occurrence) -> Lookup {
        let Some(parsed) = self.site(site) else { return Lookup::Limited(Limit::UnsupportedForm) };
        self.lookup_occurrence(&parsed, occurrence)
    }

    fn resolve_relation(&self, site: &UseSite<'_>, record: &SymbolRecord, target: &SymbolRef) -> Lookup {
        let Some(parsed) = self.site(site) else { return Lookup::Limited(Limit::UnsupportedForm) };
        if !parsed.file.is_cpp() {
            return Lookup::Limited(Limit::UnsupportedForm);
        }
        let written = target.qualified_name.as_deref().unwrap_or(&target.name);
        cpp::relation(self, &parsed, record, written)
    }
}
