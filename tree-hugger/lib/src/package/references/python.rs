//! The Python package resolver.
//!
//! Modules are the regular packages (directories holding `__init__.py`) and
//! modules of the scope root (flat layout) and of `src/` (src layout); a
//! file reachable through no chain of regular packages from either root is
//! outside the module tree. `pyproject.toml` only makes the scope a package;
//! build-backend configuration is never interpreted.
//!
//! A written reference is bound with Python's scope rules over package-only
//! facts parsed from the use site's own source ([`facts`]): function,
//! comprehension and class scopes, then the module, its star imports
//! (followed only through a literal `__all__`), then builtins. Imports are
//! followed into the package's modules through forwarding `__init__.py`
//! imports. Members resolve only from written receiver types: an annotated
//! parameter or local, a local bound once to a package class call, or
//! `self`/`cls` in a method. Everything else is a [`ResolutionLimit`].
//! User contract: `tree-hugger/docs/blast-radius.md`.

mod facts;

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use facts::{AllNames, Binding, BindingKind, Facts, Import, ImportForm, Receiver, ScopeKind, Written, dotted};

use super::resolver::{self, Lookup, PackageResolver, ResolutionLimit, ResolverContext, RouteKind, RouteStep, Target, UseSite};
use crate::file::source_file::SourceFile;
use crate::shared::{FileSymbolIndex, Occurrence, SymbolKindV2, SymbolRecord, SymbolRef, SymbolScope};

use ResolutionLimit as Limit;

/// Forwarding hops followed before a route is declined as unsupported.
const MAX_DEPTH: usize = 48;

pub(crate) fn build(cx: &ResolverContext<'_>) -> Box<dyn PackageResolver> {
    Box::new(PythonResolver::new(cx))
}

struct ModuleFile {
    source: SourceFile,
    /// Non-local records by in-file qualified name.
    records: HashMap<String, Vec<SymbolKindV2>>,
    facts: OnceLock<Arc<Facts>>,
}

impl ModuleFile {
    fn facts(&self) -> Arc<Facts> {
        self.facts.get_or_init(|| Arc::new(Facts::parse(self.source.source()))).clone()
    }
}

struct PythonResolver {
    files: HashMap<PathBuf, ModuleFile>,
    /// Dotted module name to the files that define it (more than one is a
    /// conflicting root).
    modules: HashMap<String, Vec<PathBuf>>,
    /// Module names by file.
    names: HashMap<PathBuf, Vec<String>>,
    /// Module names some file would have if every directory were a
    /// package (namespace packages, unplaced files): an import of one is
    /// not provably absent.
    unplaced: HashSet<String>,
    /// Use-site facts by source hash (a base-mode site is not an input).
    site_facts: Mutex<HashMap<String, Arc<Facts>>>,
}

/// What a name or attribute evaluates to.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Value {
    /// A declaration of the package.
    Decl(Target),
    Module(String),
    /// An instance of the package class.
    Instance(Target),
    /// Outside the package: a builtin, an outside module or its members.
    External,
    /// A function-local value, or a member without a declaration: it is no
    /// package declaration itself, and an attribute of it is limited by the
    /// reason.
    Local(Limit),
}

type Res<T> = Result<T, Limit>;

impl PythonResolver {
    fn new(cx: &ResolverContext<'_>) -> Self {
        let root = cx.scope.root.as_path();
        let mut files = HashMap::new();
        let mut package_dirs: HashSet<PathBuf> = HashSet::new();
        for input in cx.files {
            if input.path.file_name().is_some_and(|name| name == "__init__.py")
                && let Some(dir) = input.path.parent()
            {
                package_dirs.insert(dir.to_path_buf());
            }
            let mut records: HashMap<String, Vec<SymbolKindV2>> = HashMap::new();
            for record in input.index.symbols.iter().filter(|record| record.scope != SymbolScope::Local) {
                records.entry(record.identity.qualified_name.clone()).or_default().push(record.kind);
            }
            files.insert(input.path.to_path_buf(), ModuleFile { source: input.source.clone(), records, facts: OnceLock::new() });
        }
        let mut modules: HashMap<String, Vec<PathBuf>> = HashMap::new();
        let mut names: HashMap<PathBuf, Vec<String>> = HashMap::new();
        let mut unplaced: HashSet<String> = HashSet::new();
        for path in files.keys() {
            for name in module_names(root, None, path) {
                let mut prefix = String::new();
                for segment in name.split('.') {
                    if !prefix.is_empty() {
                        prefix.push('.');
                    }
                    prefix.push_str(segment);
                    unplaced.insert(prefix.clone());
                }
            }
            let placed = module_names(root, Some(&package_dirs), path);
            for name in &placed {
                modules.entry(name.clone()).or_default().push(path.clone());
            }
            names.insert(path.clone(), placed);
        }
        for paths in modules.values_mut() {
            paths.sort();
        }
        unplaced.retain(|name| !modules.contains_key(name));
        Self { files, modules, names, unplaced, site_facts: Mutex::new(HashMap::new()) }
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

    fn walk<'w>(&'w self, site: Option<&'w UseSite<'w>>) -> Walk<'w> {
        let site = site.map(|site| (site, self.facts_of_site(site)));
        Walk { resolver: self, site, visiting: RefCell::new(HashSet::new()) }
    }

    fn lookup(&self, site: &UseSite<'_>, pos: usize, written: &str, name: &str) -> Lookup {
        let walk = self.walk(Some(site));
        let facts = walk.site_facts();
        let mut route = Vec::new();
        let result = if facts.in_import_statement(pos) {
            walk.import_occurrence(site.path, &facts, pos, &mut route)
        } else {
            match dotted(written) {
                Some(text) if text.rsplit('.').next() == Some(name) => walk.expr(site.path, &facts, pos, &text, &mut route, 0),
                Some(_) => Err(Limit::UnsupportedForm),
                None => Err(Limit::UnwrittenReceiverType),
            }
        };
        match result {
            Ok(Value::Decl(target)) => Lookup::Unique { target, route },
            // A file that loads modules dynamically may bind any name.
            _ if facts.dynamic => Lookup::Limited(Limit::DynamicImport),
            Ok(_) => Lookup::Missing,
            Err(limit) => Lookup::Limited(limit),
        }
    }
}

impl PackageResolver for PythonResolver {
    fn resolve(&self, site: &UseSite<'_>, occurrence: &Occurrence) -> Lookup {
        let written = occurrence.target.qualified_name.as_deref().unwrap_or(&occurrence.target.name);
        self.lookup(site, occurrence.span.start_byte as usize, written, &occurrence.target.name)
    }

    fn resolve_relation(&self, site: &UseSite<'_>, record: &SymbolRecord, target: &SymbolRef) -> Lookup {
        // The base's path as written, comments, whitespace and a
        // subscript aside (`Shape` for `Shape[int]`).
        let written = super::resolver::written_path(target.qualified_name.as_deref().unwrap_or(&target.name), true);
        let written = written.split('[').next().unwrap_or_default();
        let name = written.rsplit('.').next().unwrap_or(written).to_string();
        // A class header is evaluated in the scope around the class.
        self.lookup(site, record.source.declaration_span.start_byte as usize, written, &name)
    }

    fn exposed_names(&self, target: &Target) -> Vec<String> {
        let walk = self.walk(None);
        let mut names = BTreeSet::new();
        let mut paths: Vec<&PathBuf> = self.files.keys().collect();
        paths.sort();
        for path in paths {
            let facts = self.files[path].facts();
            for scope in &facts.scopes {
                for (bound, bindings) in &scope.bindings {
                    for binding in bindings {
                        let BindingKind::Import(Import { form: ImportForm::From { module, name }, .. }) = &binding.kind else {
                            continue;
                        };
                        if name == bound {
                            continue;
                        }
                        let found = walk
                            .module_spec(path, module)
                            .and_then(|module| match module {
                                Some(module) => walk.module_attr(&module, name, &mut Vec::new(), 0),
                                None => Ok(Value::External),
                            });
                        if found == Ok(Value::Decl(target.clone())) {
                            names.insert(bound.clone());
                        }
                    }
                }
            }
        }
        names.into_iter().collect()
    }

    fn records_consulted(&self) -> bool {
        true
    }
}

/// The dotted module names of `path`: one per root (the scope root, `src/`)
/// it is reachable from through regular packages (`package_dirs`; any
/// directory when `None`). `.pyi` stubs are not runtime modules.
fn module_names(root: &Path, package_dirs: Option<&HashSet<PathBuf>>, path: &Path) -> Vec<String> {
    let mut names = Vec::new();
    if path.extension().is_none_or(|extension| extension != "py") {
        return names;
    }
    for base in [root.to_path_buf(), root.join("src")] {
        let Ok(relative) = path.strip_prefix(&base) else { continue };
        let parts: Vec<String> = relative.iter().map(|part| part.to_string_lossy().into_owned()).collect();
        let Some((file, dirs)) = parts.split_last() else { continue };
        let mut dir = base.clone();
        let placed = dirs.iter().all(|part| {
            dir.push(part);
            package_dirs.is_none_or(|dirs| dirs.contains(&dir))
        });
        if !placed {
            continue;
        }
        let mut segments: Vec<&str> = dirs.iter().map(String::as_str).collect();
        let stem = file.strip_suffix(".py").unwrap_or(file);
        if stem != "__init__" {
            segments.push(stem);
        }
        let valid = !segments.is_empty() && segments.iter().all(|segment| dotted(segment).is_some_and(|d| d == *segment));
        if valid {
            names.push(segments.join("."));
        }
    }
    names
}

/// One lookup's walk through the package.
struct Walk<'w> {
    resolver: &'w PythonResolver,
    /// The use site and its facts; its own source wins over an input at the
    /// same path.
    site: Option<(&'w UseSite<'w>, Arc<Facts>)>,
    /// `(file, name)` pairs being followed, so cycles terminate.
    visiting: RefCell<HashSet<(PathBuf, String)>>,
}

impl Walk<'_> {
    fn site_facts(&self) -> Arc<Facts> {
        self.site.as_ref().map(|(_, facts)| facts.clone()).expect("a site walk")
    }

    fn facts(&self, path: &Path) -> Res<Arc<Facts>> {
        resolver::consult(path);
        if let Some((site, facts)) = &self.site
            && site.path == path
        {
            return Ok(facts.clone());
        }
        self.resolver.files.get(path).map(ModuleFile::facts).ok_or(Limit::ModuleNotInTree)
    }

    fn kinds(&self, path: &Path, qualified: &str) -> Vec<SymbolKindV2> {
        resolver::consult(path);
        if let Some((site, _)) = &self.site
            && site.path == path
        {
            return site_kinds(site.index, qualified);
        }
        self.resolver.files.get(path).and_then(|file| file.records.get(qualified)).cloned().unwrap_or_default()
    }

    fn is_class(&self, target: &Target) -> bool {
        self.kinds(&target.path, &target.qualified_name).contains(&SymbolKindV2::Class)
    }

    /// The declaration `qualified` of `path`, which must have a record.
    fn declared(&self, path: &Path, qualified: &str) -> Res<Value> {
        if self.kinds(path, qualified).is_empty() {
            return Err(Limit::UnsupportedForm);
        }
        Ok(Value::Decl(Target { path: path.to_path_buf(), qualified_name: qualified.to_string() }))
    }

    /// The single file of `module`, or `None` when no file of the package
    /// can be it.
    fn module_file(&self, module: &str) -> Res<Option<PathBuf>> {
        match self.resolver.modules.get(module).map(Vec::as_slice) {
            Some([one]) => Ok(Some(one.clone())),
            Some([_, _, ..]) => Err(Limit::AmbiguousModuleRoute),
            _ if self.resolver.unplaced.contains(module) => Err(Limit::ModuleNotInTree),
            _ => Ok(None),
        }
    }

    /// The package module an import statement in `path` names, or `None`
    /// when no file of the package provides it (an outside module, or a
    /// relative module that does not exist).
    fn module_spec(&self, path: &Path, spec: &str) -> Res<Option<String>> {
        let dots = spec.chars().take_while(|c| *c == '.').count();
        if dots == 0 {
            return self.absolute(spec);
        }
        let rest = &spec[dots..];
        let names = self.resolver.names.get(path).map(Vec::as_slice).unwrap_or_default();
        let name = match names {
            [one] => one,
            [] => return Err(Limit::ModuleNotInTree),
            _ => return Err(Limit::AmbiguousModuleRoute),
        };
        let mut parts: Vec<&str> = name.split('.').collect();
        if path.file_name().is_none_or(|file| file != "__init__.py") {
            parts.pop();
        }
        for _ in 1..dots {
            if parts.pop().is_none() {
                return Err(Limit::ModuleNotInTree);
            }
        }
        if parts.is_empty() {
            return Err(Limit::ModuleNotInTree);
        }
        let mut module = parts.join(".");
        if !rest.is_empty() {
            module.push('.');
            module.push_str(rest);
        }
        Ok(self.module_file(&module)?.map(|_| module))
    }

    fn absolute(&self, spec: &str) -> Res<Option<String>> {
        let mut prefix = String::new();
        for segment in spec.split('.') {
            if !prefix.is_empty() {
                prefix.push('.');
            }
            prefix.push_str(segment);
            if self.module_file(&prefix)?.is_none() {
                return Ok(None);
            }
        }
        Ok(Some(spec.to_string()))
    }

    /// A dotted expression evaluated at `pos` of `path`.
    fn expr(&self, path: &Path, facts: &Facts, pos: usize, text: &str, route: &mut Vec<RouteStep>, depth: usize) -> Res<Value> {
        let mut segments = text.split('.');
        let head = segments.next().unwrap_or_default();
        let mut value = self.name_at(path, facts, pos, head, route, depth)?;
        for segment in segments {
            value = self.attr(value, segment, route, depth)?;
        }
        Ok(value)
    }

    /// Python's lookup of `name` at `pos`: enclosing function and
    /// comprehension scopes (a class body only when innermost), the module,
    /// its star imports, then builtins.
    fn name_at(&self, path: &Path, facts: &Facts, pos: usize, name: &str, route: &mut Vec<RouteStep>, depth: usize) -> Res<Value> {
        let mut index = facts.scope_at(pos);
        let mut innermost = true;
        loop {
            let scope = &facts.scopes[index];
            if scope.kind != ScopeKind::Class || innermost {
                if scope.opaque {
                    return Err(Limit::UnsupportedForm);
                }
                if scope.free.contains(name) {
                    return Err(Limit::UnmodeledScopeRule);
                }
                if let Some(bindings) = scope.bindings.get(name) {
                    return match scope.kind {
                        ScopeKind::Module => self.module_value(path, facts, name, bindings, route, RouteKind::Import, depth),
                        ScopeKind::Function => self.local_value(path, facts, bindings, route, depth),
                        ScopeKind::Class | ScopeKind::Comprehension => Err(Limit::UnmodeledScopeRule),
                    };
                }
            }
            innermost = false;
            match scope.parent {
                Some(parent) => index = parent,
                None => break,
            }
        }
        if facts.globals.contains(name) {
            return Err(Limit::UnmodeledScopeRule);
        }
        Ok(self.stars(path, facts, name, route, depth)?.unwrap_or(Value::External))
    }

    /// The value of a module-level name bound by `bindings` in `path`.
    /// `kind` is the route step an import binding adds.
    #[allow(clippy::too_many_arguments)]
    fn module_value(
        &self,
        path: &Path,
        facts: &Facts,
        name: &str,
        bindings: &[Binding],
        route: &mut Vec<RouteStep>,
        kind: RouteKind,
        depth: usize,
    ) -> Res<Value> {
        if facts.globals.contains(name) {
            return Err(Limit::UnmodeledScopeRule);
        }
        if bindings.iter().any(|binding| binding.conditional) {
            return Err(Limit::ConditionalDeclaration);
        }
        match bindings {
            [one] => match &one.kind {
                BindingKind::Def { qualified } => self.declared(path, qualified),
                BindingKind::Import(import) => self.follow_import(path, facts, import, route, kind, depth),
                BindingKind::Assign { .. } => self.declared(path, name),
                BindingKind::Param { .. } | BindingKind::Annotated(_) | BindingKind::Other => Err(Limit::UnmodeledScopeRule),
            },
            // `import pkg` and `import pkg.math` bind the same module object.
            [Binding { kind: BindingKind::Import(first), .. }, rest @ ..] if rest.iter().all(|other| same_import(first, other)) => {
                self.follow_import(path, facts, first, route, kind, depth)
            }
            _ => Err(Limit::UnmodeledScopeRule),
        }
    }

    /// The value of a function-local name: an import is followed; any other
    /// binding is a local whose type comes only from a written annotation,
    /// a method receiver or a single class construction.
    fn local_value(&self, path: &Path, facts: &Facts, bindings: &[Binding], route: &mut Vec<RouteStep>, depth: usize) -> Res<Value> {
        if let [Binding { kind: BindingKind::Import(import), conditional }] = bindings {
            if *conditional {
                return Err(Limit::ConditionalDeclaration);
            }
            return self.follow_import(path, facts, import, route, RouteKind::Import, depth);
        }
        if bindings.iter().any(|binding| matches!(binding.kind, BindingKind::Import(_))) {
            return Err(Limit::UnmodeledScopeRule);
        }
        let annotations: Vec<&Written> = bindings
            .iter()
            .filter_map(|binding| match &binding.kind {
                BindingKind::Param { annotation: Some(annotation), .. }
                | BindingKind::Assign { annotation: Some(annotation), .. }
                | BindingKind::Annotated(annotation) => Some(annotation),
                _ => None,
            })
            .collect();
        let typed = match (bindings, annotations.as_slice()) {
            ([Binding { kind: BindingKind::Param { receiver: Some(receiver), .. }, .. }], _) => match receiver {
                Receiver::Instance(class) => match self.declared(path, class) {
                    Ok(Value::Decl(target)) => Ok(Value::Instance(target)),
                    other => other,
                },
                Receiver::Class(class) => self.declared(path, class),
            },
            (_, [annotation]) => self.instance_of(path, facts, annotation, depth),
            ([Binding { kind: BindingKind::Assign { ctor: Some(ctor), .. }, .. }], []) => self.instance_of(path, facts, ctor, depth),
            _ => Err(Limit::UnwrittenReceiverType),
        };
        Ok(typed.unwrap_or_else(Value::Local))
    }

    /// The instance a written type or constructor callee denotes; only a
    /// package class proves one.
    fn instance_of(&self, path: &Path, facts: &Facts, written: &Written, depth: usize) -> Res<Value> {
        let Some(text) = &written.text else { return Err(Limit::UnsupportedForm) };
        match self.expr(path, facts, written.pos, text, &mut Vec::new(), depth + 1)? {
            Value::Decl(target) if self.is_class(&target) => Ok(Value::Instance(target)),
            _ => Err(Limit::UnwrittenReceiverType),
        }
    }

    fn follow_import(
        &self,
        path: &Path,
        facts: &Facts,
        import: &Import,
        route: &mut Vec<RouteStep>,
        kind: RouteKind,
        depth: usize,
    ) -> Res<Value> {
        if facts.dynamic {
            return Err(Limit::DynamicImport);
        }
        route.push(RouteStep { kind, path: path.to_path_buf(), span: import.statement.clone() });
        match &import.form {
            ImportForm::Module { module, bound } => match self.absolute(module)? {
                Some(_) => Ok(Value::Module(bound.clone())),
                None => Ok(Value::External),
            },
            ImportForm::From { module, name } => match self.module_spec(path, module)? {
                Some(module) => self.module_attr(&module, name, route, depth + 1),
                None => Ok(Value::External),
            },
        }
    }

    /// The occurrence of an imported name inside its own import statement
    /// (`Point` in `from .math import Point as P`); a module path segment is
    /// no declaration.
    fn import_occurrence(&self, path: &Path, facts: &Facts, pos: usize, route: &mut Vec<RouteStep>) -> Res<Value> {
        let Some(from) = facts.from_names.iter().find(|from| from.start <= pos && pos < from.end) else {
            return Ok(Value::External);
        };
        if facts.dynamic {
            return Err(Limit::DynamicImport);
        }
        route.push(RouteStep { kind: RouteKind::Import, path: path.to_path_buf(), span: from.statement.clone() });
        match self.module_spec(path, &from.module)? {
            Some(module) => self.module_attr(&module, &from.name, route, 1),
            None => Ok(Value::External),
        }
    }

    /// `module.name`: the module's own binding, a name its star imports
    /// forward, then a submodule of a package.
    fn module_attr(&self, module: &str, name: &str, route: &mut Vec<RouteStep>, depth: usize) -> Res<Value> {
        if depth > MAX_DEPTH {
            return Err(Limit::UnsupportedForm);
        }
        let Some(path) = self.module_file(module)? else { return Ok(Value::External) };
        let key = (path.clone(), name.to_string());
        if !self.visiting.borrow_mut().insert(key.clone()) {
            return Err(Limit::UnsupportedForm);
        }
        let result = self.module_attr_in(module, &path, name, route, depth);
        self.visiting.borrow_mut().remove(&key);
        result
    }

    fn module_attr_in(&self, module: &str, path: &Path, name: &str, route: &mut Vec<RouteStep>, depth: usize) -> Res<Value> {
        let facts = self.facts(path)?;
        let scope = &facts.scopes[0];
        if scope.opaque {
            return Err(Limit::UnsupportedForm);
        }
        if let Some(bindings) = scope.bindings.get(name) {
            return self.module_value(path, &facts, name, bindings, route, RouteKind::Reexport, depth);
        }
        if let Some(value) = self.stars(path, &facts, name, route, depth)? {
            return Ok(value);
        }
        let submodule = format!("{module}.{name}");
        if path.file_name().is_some_and(|file| file == "__init__.py") && self.module_file(&submodule)?.is_some() {
            return Ok(Value::Module(submodule));
        }
        if scope.bindings.contains_key("__getattr__") {
            return Err(Limit::UnsupportedForm);
        }
        if facts.dynamic {
            return Err(Limit::DynamicImport);
        }
        Ok(Value::External)
    }

    /// The value module-level star imports of `path` give `name`, or `None`
    /// when none does. A package module's star is followed only through its
    /// literal `__all__`.
    fn stars(&self, path: &Path, facts: &Facts, name: &str, route: &mut Vec<RouteStep>, depth: usize) -> Res<Option<Value>> {
        let mut found: Option<(Value, Vec<RouteStep>)> = None;
        let mut outside = false;
        for star in &facts.scopes[0].stars {
            let Some(module) = self.module_spec(path, &star.module)? else {
                outside = true;
                continue;
            };
            let target = self.facts(&self.module_file(&module)?.ok_or(Limit::ModuleNotInTree)?)?;
            match &target.all {
                AllNames::Literal(names) if !names.iter().any(|exported| exported == name) => continue,
                AllNames::Literal(_) => {}
                AllNames::Absent if name.starts_with('_') => continue,
                AllNames::Absent | AllNames::Unsupported => return Err(Limit::UnsupportedForm),
            }
            if star.conditional {
                return Err(Limit::ConditionalDeclaration);
            }
            let mut steps = vec![RouteStep { kind: RouteKind::Glob, path: path.to_path_buf(), span: star.statement.clone() }];
            let value = self.module_attr(&module, name, &mut steps, depth + 1)?;
            match &found {
                Some((known, _)) if *known != value => return Err(Limit::AmbiguousBinding),
                Some(_) => {}
                None => found = Some((value, steps)),
            }
        }
        let Some((value, steps)) = found else { return Ok(None) };
        if outside {
            // An outside star import may bind the same name.
            return Err(Limit::AmbiguousBinding);
        }
        if facts.dynamic {
            return Err(Limit::DynamicImport);
        }
        route.extend(steps);
        Ok(Some(value))
    }

    fn attr(&self, value: Value, name: &str, route: &mut Vec<RouteStep>, depth: usize) -> Res<Value> {
        match value {
            Value::Module(module) => self.module_attr(&module, name, route, depth + 1),
            Value::Decl(target) if self.is_class(&target) => self.class_member(&target, name, depth + 1),
            Value::Decl(_) => Err(Limit::UnsupportedForm),
            Value::Instance(target) => self.class_member(&target, name, depth + 1),
            Value::External => Ok(Value::External),
            Value::Local(limit) => Err(limit),
        }
    }

    /// The member `name` of a package class: its own unique binding, else a
    /// unique one of its resolved package bases.
    fn class_member(&self, class: &Target, name: &str, depth: usize) -> Res<Value> {
        if depth > MAX_DEPTH {
            return Err(Limit::UnsupportedForm);
        }
        let facts = self.facts(&class.path)?;
        let Some(scope) = facts.class_scope(&class.qualified_name) else { return Err(Limit::UnsupportedForm) };
        let simple = class.qualified_name.rsplit('.').next().unwrap_or(&class.qualified_name);
        if facts.setattr || facts.mutated.contains(simple) || facts.mutated.contains(&class.qualified_name) {
            return Err(Limit::UnmodeledScopeRule);
        }
        if scope.opaque {
            return Err(Limit::UnsupportedForm);
        }
        if let Some(bindings) = scope.bindings.get(name) {
            if bindings.iter().any(|binding| binding.conditional) {
                return Err(Limit::ConditionalDeclaration);
            }
            return match bindings.as_slice() {
                [one] => match &one.kind {
                    BindingKind::Def { qualified } => self.declared(&class.path, qualified),
                    BindingKind::Assign { .. } => self.declared(&class.path, &format!("{}.{name}", class.qualified_name)),
                    _ => Err(Limit::UnmodeledScopeRule),
                },
                _ => Err(Limit::MultipleMemberCandidates),
            };
        }
        if scope.bindings.contains_key("__getattr__") || scope.bindings.contains_key("__getattribute__") {
            return Err(Limit::UnsupportedForm);
        }
        let mut found: Option<Target> = None;
        let mut unknown_base = false;
        for base in &scope.bases {
            let Some(text) = &base.text else { return Err(Limit::UnwrittenReceiverType) };
            if text == "object" {
                continue;
            }
            match self.expr(&class.path, &facts, base.pos, text, &mut Vec::new(), depth + 1)? {
                Value::Decl(base) if self.is_class(&base) => {
                    if let Value::Decl(member) = self.class_member(&base, name, depth + 1)? {
                        if found.as_ref().is_some_and(|known| *known != member) {
                            return Err(Limit::MultipleMemberCandidates);
                        }
                        found = Some(member);
                    }
                }
                _ => unknown_base = true,
            }
        }
        match found {
            Some(_) if unknown_base => Err(Limit::MultipleMemberCandidates),
            Some(member) => Ok(Value::Decl(member)),
            // An instance attribute, or a member of an outside base.
            None => Ok(Value::Local(Limit::UnwrittenReceiverType)),
        }
    }
}

fn site_kinds(index: &FileSymbolIndex, qualified: &str) -> Vec<SymbolKindV2> {
    index
        .symbols
        .iter()
        .filter(|record| record.scope != SymbolScope::Local && record.identity.qualified_name == qualified)
        .map(|record| record.kind)
        .collect()
}

fn same_import(first: &Import, binding: &Binding) -> bool {
    let BindingKind::Import(other) = &binding.kind else { return false };
    match (&first.form, &other.form) {
        (ImportForm::Module { bound: left, .. }, ImportForm::Module { bound: right, .. }) => left == right,
        (ImportForm::From { module: lm, name: ln }, ImportForm::From { module: rm, name: rn }) => lm == rm && ln == rn,
        _ => false,
    }
}
