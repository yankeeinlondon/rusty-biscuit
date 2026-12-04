//! The PHP package resolver.
//!
//! Declarations are keyed by their namespace-qualified names: classes,
//! interfaces, traits and enums, functions, and `const` constants, each
//! with the namespace written around it. A captured declaration is the
//! binding regardless of how the package is loaded: Composer autoload rules
//! and include order are never interpreted, so a name is proven only through
//! its namespace identity. Each written name is bound by PHP's name
//! resolution over facts parsed from the use site's own source ([`facts`]):
//! a fully qualified name as written, `namespace\…`, a `use` alias of its
//! kind (class, `use function`, `use const`), else the current namespace.
//! An unqualified function or constant whose namespaced name is not
//! declared falls back to the global one at run time, which is not proven.
//! Members resolve only on a written class: `Class::member` for static
//! members and constants, `self::`, or a receiver whose class is written
//! (a typed parameter the function never reassigns, a typed property,
//! `$this` in a method); a method through a receiver is proven only when it
//! is `final` or `private`, or its class is `final`. Late static binding,
//! `parent::`, traits, magic methods, `class_alias`, variable includes and
//! dynamic member names are a [`ResolutionLimit`]. User contract:
//! `tree-hugger/docs/blast-radius.md`.

mod facts;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use facts::{ClassRef, Facts, ObjRef, Role, UseKind};

use super::java::namespaces::{FactsMemo, MemberKind, Res, Table, Value, Vis, Want, finish};
use super::resolver::{Lookup, PackageResolver, ResolutionLimit, ResolverContext, RouteKind, RouteStep, Target, UseSite};
use crate::shared::{Occurrence, SymbolRecord, SymbolRef};

use ResolutionLimit as Limit;

pub(crate) fn build(cx: &ResolverContext<'_>) -> Box<dyn PackageResolver> {
    Box::new(PhpResolver::new(cx))
}

/// A function or constant declaration of the package.
#[derive(Debug, Clone)]
struct Declared {
    path: PathBuf,
    fqn: String,
    conditional: bool,
}

struct PhpResolver {
    table: Table,
    files: HashMap<PathBuf, (String, Arc<Facts>)>,
    memo: FactsMemo<Facts>,
    /// By lowercased name.
    functions: HashMap<String, Vec<Declared>>,
    /// By lowercased namespace and exact name.
    constants: HashMap<String, Vec<Declared>>,
    /// Names any file gives `define()`.
    defines: HashSet<String>,
    /// Some file calls `class_alias()`.
    class_alias: bool,
}

/// Functions and namespaces are case-insensitive; constant names are not.
fn constant_key(fqn: &str) -> String {
    match fqn.rsplit_once('\\') {
        Some((namespace, name)) => format!("{}\\{name}", namespace.to_lowercase()),
        None => fqn.to_string(),
    }
}

fn join(namespace: &str, name: &str) -> String {
    if namespace.is_empty() { name.to_string() } else { format!("{namespace}\\{name}") }
}

const BUILTIN_CONSTANTS: &[&str] = &["true", "false", "null"];

impl PhpResolver {
    fn new(cx: &ResolverContext<'_>) -> Self {
        let mut files = HashMap::new();
        let mut types = Vec::new();
        let mut functions: HashMap<String, Vec<Declared>> = HashMap::new();
        let mut constants: HashMap<String, Vec<Declared>> = HashMap::new();
        let mut defines = HashSet::new();
        let mut class_alias = false;
        for input in cx.files {
            let facts = Facts::parse(input.source.source(), input.path);
            types.extend(facts.types.iter().cloned());
            for decl in &facts.functions {
                functions.entry(decl.fqn.to_lowercase()).or_default().push(Declared {
                    path: input.path.to_path_buf(),
                    fqn: decl.fqn.clone(),
                    conditional: decl.conditional,
                });
            }
            for decl in &facts.constants {
                constants.entry(constant_key(&decl.fqn)).or_default().push(Declared {
                    path: input.path.to_path_buf(),
                    fqn: decl.fqn.clone(),
                    conditional: decl.conditional,
                });
            }
            defines.extend(facts.defines.iter().cloned());
            class_alias |= facts.class_alias;
            files.insert(input.path.to_path_buf(), (input.source.hash().to_string(), Arc::new(facts)));
        }
        Self {
            table: Table::new(cx.files, types, true, '\\'),
            files,
            memo: FactsMemo::default(),
            functions,
            constants,
            defines,
            class_alias,
        }
    }

    fn site_facts(&self, site: &UseSite<'_>) -> Arc<Facts> {
        if let Some((hash, facts)) = self.files.get(site.path)
            && hash == site.source.hash()
        {
            return facts.clone();
        }
        self.memo.get(site.source, |source| Facts::parse(source, site.path))
    }

    fn declared(&self, found: Option<&Vec<Declared>>) -> Res<Option<Value>> {
        match found.map(Vec::as_slice) {
            None | Some([]) => Ok(None),
            Some([one]) if one.conditional => Err(Limit::ConditionalDeclaration),
            Some([one]) => Ok(Some(Value::Decl(self.table.target(&one.path, &one.fqn)?))),
            Some(_) => Err(Limit::AmbiguousBinding),
        }
    }

    fn lookup(&self, site: &UseSite<'_>, pos: usize) -> Lookup {
        let facts = self.site_facts(site);
        let Some(role) = facts.roles.get(&pos) else { return Lookup::Limited(Limit::UnsupportedForm) };
        let cx = Cx { resolver: self, facts: &facts, path: site.path, pos };
        let mut route = Vec::new();
        let value = match role {
            Role::Namespace => Ok(Value::Namespace(String::new())),
            Role::Imported(kind, fqn) => {
                if let Some(using) = facts.uses.iter().find(|using| using.span.start_byte as usize <= pos && pos < using.span.end_byte as usize) {
                    route.push(RouteStep { kind: RouteKind::Import, path: site.path.to_path_buf(), span: using.span.clone() });
                }
                cx.qualified(*kind, fqn)
            }
            Role::Class(written) => cx.class(written, &mut route),
            Role::Function(written) => cx.name(UseKind::Function, written, &mut route),
            Role::Constant(written) => cx.name(UseKind::Const, written, &mut route),
            Role::Static { class, name, call } => cx.static_member(class, name, *call, &mut route),
            Role::Instance { object, name, call } => cx.instance_member(object, name, *call, &mut route),
        };
        let value = match value {
            Ok(Value::External) if facts.dynamic_include || facts.eval => Err(Limit::DynamicImport),
            other => other,
        };
        finish(&self.table, value, route, "::")
    }
}

impl PackageResolver for PhpResolver {
    fn resolve(&self, site: &UseSite<'_>, occurrence: &Occurrence) -> Lookup {
        self.lookup(site, occurrence.span.start_byte as usize)
    }

    fn resolve_relation(&self, site: &UseSite<'_>, record: &SymbolRecord, target: &SymbolRef) -> Lookup {
        let written = target.qualified_name.as_deref().unwrap_or(&target.name);
        let facts = self.site_facts(site);
        let pos = record.source.declaration_span.start_byte as usize;
        let cx = Cx { resolver: self, facts: &facts, path: site.path, pos };
        let mut route = Vec::new();
        let value = cx.class(written, &mut route);
        finish(&self.table, value, route, "::")
    }

    /// `use … as Alias` names elsewhere in the package that import `target`.
    fn exposed_names(&self, target: &Target) -> Vec<String> {
        let mut names = BTreeSet::new();
        for (path, (_, facts)) in &self.files {
            for using in &facts.uses {
                let last = using.fqn.rsplit('\\').next().unwrap_or(&using.fqn);
                if using.alias == last {
                    continue;
                }
                let cx = Cx { resolver: self, facts, path, pos: using.span.start_byte as usize };
                let found = cx.qualified(using.kind, &using.fqn);
                let found = match found {
                    Ok(Value::Type(index)) => self.table.type_target(index).ok(),
                    Ok(Value::Decl(found)) => Some(found),
                    _ => None,
                };
                if found.as_ref() == Some(target) {
                    names.insert(using.alias.clone());
                }
            }
        }
        names.into_iter().collect()
    }
}

/// One lookup's view of a file at a position.
struct Cx<'a> {
    resolver: &'a PhpResolver,
    facts: &'a Facts,
    path: &'a Path,
    pos: usize,
}

impl Cx<'_> {
    fn table(&self) -> &Table {
        &self.resolver.table
    }

    fn namespace(&self) -> &str {
        &self.facts.blocks[self.facts.block_at(self.pos)].name
    }

    /// The `use` import of `kind` aliased `alias` in the current block.
    fn imported(&self, kind: UseKind, alias: &str, route: &mut Vec<RouteStep>) -> Res<Option<String>> {
        let block = self.facts.block_at(self.pos);
        let matches = |name: &str| if kind == UseKind::Const { name == alias } else { name.eq_ignore_ascii_case(alias) };
        let found: Vec<_> =
            self.facts.uses.iter().filter(|using| using.block == block && using.kind == kind && matches(&using.alias)).collect();
        let Some(using) = found.first() else { return Ok(None) };
        if found.len() > 1 {
            return Err(Limit::AmbiguousBinding);
        }
        if using.conditional {
            return Err(Limit::ConditionalDeclaration);
        }
        route.push(RouteStep { kind: RouteKind::Import, path: self.path.to_path_buf(), span: using.span.clone() });
        Ok(Some(using.fqn.clone()))
    }

    /// A fully qualified name of `kind`.
    fn qualified(&self, kind: UseKind, fqn: &str) -> Res<Value> {
        let fqn = fqn.trim_start_matches('\\');
        match kind {
            UseKind::Class => Ok(match self.table().type_named(fqn)? {
                Some(index) => Value::Type(index),
                None if self.resolver.class_alias => return Err(Limit::UnsupportedForm),
                None => Value::External,
            }),
            UseKind::Function => Ok(self.resolver.declared(self.resolver.functions.get(&fqn.to_lowercase()))?.unwrap_or(Value::External)),
            UseKind::Const => Ok(self.resolver.declared(self.resolver.constants.get(&constant_key(fqn)))?.unwrap_or(Value::External)),
        }
    }

    /// A qualified or relative name: its fully qualified form.
    fn expand(&self, written: &str, route: &mut Vec<RouteStep>) -> Res<Option<String>> {
        if let Some(rest) = written.strip_prefix('\\') {
            return Ok(Some(rest.to_string()));
        }
        if written.len() > 10 && written[..10].eq_ignore_ascii_case("namespace\\") {
            return Ok(Some(join(self.namespace(), &written[10..])));
        }
        let Some((first, rest)) = written.split_once('\\') else { return Ok(None) };
        // The first segment of a qualified name uses the class imports.
        Ok(Some(match self.imported(UseKind::Class, first, route)? {
            Some(prefix) => format!("{prefix}\\{rest}"),
            None => join(self.namespace(), written),
        }))
    }

    fn class(&self, written: &str, route: &mut Vec<RouteStep>) -> Res<Value> {
        let lower = written.to_ascii_lowercase();
        if matches!(lower.as_str(), "self" | "static") {
            return self.own_class(lower == "static");
        }
        if lower == "parent" {
            return Err(Limit::UnmodeledScopeRule);
        }
        if let Some(fqn) = self.expand(written, route)? {
            return self.qualified(UseKind::Class, &fqn);
        }
        if let Some(fqn) = self.imported(UseKind::Class, written, route)? {
            return self.qualified(UseKind::Class, &fqn);
        }
        let value = self.qualified(UseKind::Class, &join(self.namespace(), written))?;
        if let Value::Type(index) = value {
            let decl = &self.table().types[index];
            if decl.path != self.path
                && let Some(span) = &decl.namespace_span
            {
                route.push(RouteStep { kind: RouteKind::Module, path: decl.path.clone(), span: span.clone() });
            }
        }
        Ok(value)
    }

    /// `self` (or late-bound `static`) inside a class body.
    fn own_class(&self, late: bool) -> Res<Value> {
        if late {
            return Err(Limit::MultipleMemberCandidates);
        }
        match self.facts.class_at(self.pos) {
            Some(fqn) => Ok(self.table().type_named(fqn)?.map_or(Value::External, Value::Type)),
            None => Ok(Value::External),
        }
    }

    /// An unqualified, qualified or fully qualified function or constant.
    fn name(&self, kind: UseKind, written: &str, route: &mut Vec<RouteStep>) -> Res<Value> {
        if kind == UseKind::Const && BUILTIN_CONSTANTS.contains(&written.to_ascii_lowercase().as_str()) {
            return Ok(Value::External);
        }
        if let Some(fqn) = self.expand(written, route)? {
            return self.qualified(kind, &fqn);
        }
        if let Some(fqn) = self.imported(kind, written, route)? {
            return self.qualified(kind, &fqn);
        }
        let namespace = self.namespace().to_string();
        let local = self.qualified(kind, &join(&namespace, written))?;
        if local != Value::External || namespace.is_empty() {
            if let Value::Decl(target) = &local
                && target.path != self.path
                && let Some(span) = self.namespace_span(&target.path, &namespace)
            {
                route.push(RouteStep { kind: RouteKind::Module, path: target.path.clone(), span });
            }
            if namespace.is_empty() && kind == UseKind::Const && self.resolver.defines.contains(written) {
                return Err(Limit::UnsupportedForm);
            }
            return Ok(local);
        }
        // PHP falls back to the global name when the namespaced one is not
        // defined at run time.
        let global = self.qualified(kind, written)?;
        let defined = kind == UseKind::Const && self.resolver.defines.contains(written);
        if global != Value::External || defined { Err(Limit::AmbiguousBinding) } else { Ok(Value::External) }
    }

    /// The namespace declaration of `path` named `namespace`.
    fn namespace_span(&self, path: &Path, namespace: &str) -> Option<crate::shared::TextSpan> {
        let (_, facts) = self.resolver.files.get(path)?;
        facts.blocks.iter().find(|block| block.name.eq_ignore_ascii_case(namespace)).and_then(|block| block.span.clone())
    }

    fn accessible(&self, vis: Vis, owner: &str) -> Res<()> {
        match vis {
            Vis::Public | Vis::Package => Ok(()),
            _ if self.facts.class_at(self.pos).is_some_and(|class| class.eq_ignore_ascii_case(owner)) => Ok(()),
            _ => Err(Limit::UnmodeledScopeRule),
        }
    }

    fn static_member(&self, class: &ClassRef, name: &str, call: bool, route: &mut Vec<RouteStep>) -> Res<Value> {
        let owner = match class {
            ClassRef::Named(written) => self.class(written, route)?,
            ClassRef::SelfRef => self.own_class(false)?,
            ClassRef::StaticRef => self.own_class(true)?,
            ClassRef::ParentRef => return Err(Limit::UnmodeledScopeRule),
            ClassRef::Dynamic => return Err(Limit::UnsupportedForm),
        };
        let Value::Type(index) = owner else { return Ok(Value::External) };
        let want = if call { Want::Call } else { Want::Value };
        let Some(member) = self.table().member(index, name, want, call)? else { return Ok(Value::External) };
        let decl = &self.table().types[index];
        let found = &decl.members[member];
        if !found.is_static {
            return Err(Limit::UnsupportedForm);
        }
        self.accessible(found.vis, &decl.fqn)?;
        Ok(Value::Member(index, member))
    }

    fn instance_member(&self, object: &ObjRef, name: &str, call: bool, route: &mut Vec<RouteStep>) -> Res<Value> {
        let Value::Instance(index) = self.object(object, route)? else { return Ok(Value::External) };
        let want = if call { Want::Call } else { Want::Value };
        let Some(member) = self.table().member(index, name, want, call)? else { return Ok(Value::External) };
        let decl = &self.table().types[index];
        let found = &decl.members[member];
        self.accessible(found.vis, &decl.fqn)?;
        if found.kind == MemberKind::Method && !found.fixed && !decl.is_final {
            return Err(Limit::MultipleMemberCandidates);
        }
        Ok(Value::Member(index, member))
    }

    /// The package class instance an object expression holds.
    fn object(&self, object: &ObjRef, route: &mut Vec<RouteStep>) -> Res<Value> {
        match object {
            ObjRef::Var(var) => self.variable(var, route),
            ObjRef::Prop(var, prop) => {
                let Value::Instance(index) = self.variable(var, route)? else { return Ok(Value::External) };
                let Some(member) = self.table().member(index, prop, Want::Value, false)? else { return Ok(Value::External) };
                let decl = &self.table().types[index];
                let found = &decl.members[member];
                let Some(written) = &found.written_type else { return Err(Limit::UnwrittenReceiverType) };
                let Some((_, facts)) = self.resolver.files.get(&decl.path) else { return Err(Limit::ModuleNotInTree) };
                let owner = Cx { resolver: self.resolver, facts, path: &decl.path, pos: found.pos };
                Ok(match owner.class(written, &mut Vec::new())? {
                    Value::Type(index) => Value::Instance(index),
                    _ => Value::External,
                })
            }
            ObjRef::Other => Err(Limit::UnwrittenReceiverType),
        }
    }

    fn variable(&self, var: &str, route: &mut Vec<RouteStep>) -> Res<Value> {
        let Some(callable) = self.facts.callable_at(self.pos) else { return Err(Limit::UnwrittenReceiverType) };
        if var == "this" {
            if callable.closure {
                // A closure's `$this` may be rebound (`Closure::bind`).
                return Err(Limit::UnmodeledScopeRule);
            }
            let Some(class) = &callable.class else { return Ok(Value::External) };
            return Ok(self.table().type_named(class)?.map_or(Value::External, Value::Instance));
        }
        if callable.dynamic {
            return Err(Limit::UnmodeledScopeRule);
        }
        match callable.params.get(var) {
            Some(Some(written)) => {
                if callable.assigned.contains(var) {
                    return Err(Limit::UnmodeledScopeRule);
                }
                Ok(match self.class(written, route)? {
                    Value::Type(index) => Value::Instance(index),
                    _ => Value::External,
                })
            }
            _ => Err(Limit::UnwrittenReceiverType),
        }
    }
}
