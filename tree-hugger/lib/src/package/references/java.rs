//! The Java package resolver.
//!
//! The package's types are keyed by their fully qualified names (the written
//! `package` plus the type nesting); a file without a `package` declaration
//! is in the unnamed package. A written reference is bound with Java's
//! lookup order over facts parsed from the use site's own source
//! ([`facts`]): locals and parameters, fields of the enclosing classes and
//! single static imports, then types (type parameters, member types of the
//! enclosing classes, the compilation unit, single-type imports, the same
//! package), then packages. A written qualified path is followed segment by
//! segment. Members resolve only on a written type: a type name for static
//! members, or a receiver whose type is written (a typed local or
//! parameter, a field's declared type, `this`); a method through a receiver
//! is proven only when it is `final`, `private` or `static`, or its class is
//! `final`. Wildcard imports, inherited members, overloads, annotation-
//! generated members and module declarations are a [`ResolutionLimit`].
//! User contract: `tree-hugger/docs/blast-radius.md`.

mod facts;
pub(super) mod namespaces;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use facts::Facts;
use namespaces::{FactsMemo, MemberKind, Res, Table, Value, Vis, Want, finish, type_path};

use super::resolver::{Lookup, PackageResolver, ResolutionLimit, ResolverContext, RouteKind, RouteStep, UseSite};
use crate::shared::{Occurrence, OccurrenceKind, SymbolRecord, SymbolRef};

use ResolutionLimit as Limit;

/// Field-type hops followed before a lookup is declined.
const MAX_DEPTH: usize = 16;

pub(crate) fn build(cx: &ResolverContext<'_>) -> Box<dyn PackageResolver> {
    Box::new(JavaResolver::new(cx))
}

struct JavaResolver {
    table: Table,
    /// Input facts by path, with their source hash.
    files: HashMap<PathBuf, (String, Arc<Facts>)>,
    memo: FactsMemo<Facts>,
}

impl JavaResolver {
    fn new(cx: &ResolverContext<'_>) -> Self {
        let mut files = HashMap::new();
        let mut types = Vec::new();
        for input in cx.files {
            let facts = Facts::parse(input.source.source(), input.path);
            types.extend(facts.types.iter().cloned());
            files.insert(input.path.to_path_buf(), (input.source.hash().to_string(), Arc::new(facts)));
        }
        Self { table: Table::new(cx.files, types, false, '.'), files, memo: FactsMemo::default() }
    }

    fn site_facts(&self, site: &UseSite<'_>) -> Arc<Facts> {
        if let Some((hash, facts)) = self.files.get(site.path)
            && hash == site.source.hash()
        {
            return facts.clone();
        }
        self.memo.get(site.source, |source| Facts::parse(source, site.path))
    }

    fn lookup(&self, site: &UseSite<'_>, pos: usize, written: &str, name: &str, kind: OccurrenceKind) -> Lookup {
        let facts = self.site_facts(site);
        if facts.module {
            return Lookup::Limited(Limit::UnsupportedForm);
        }
        let cx = Cx { resolver: self, facts: &facts, path: site.path };
        let mut route = Vec::new();
        if let Some(import) = facts.import_at(pos) {
            let Some(import) = import.map(|index| &facts.imports[index]) else {
                return finish(&self.table, Ok(Value::Namespace(written.to_string())), route, ".");
            };
            route.push(RouteStep { kind: RouteKind::Import, path: site.path.to_path_buf(), span: import.span.clone() });
            return finish(&self.table, cx.absolute(written), route, ".");
        }
        let segments: Vec<&str> = written.split('.').collect();
        if segments.last() != Some(&name) || !segments.iter().all(|segment| identifier(segment)) {
            return Lookup::Limited(if written.contains(['(', ')', '[', ']']) {
                Limit::UnwrittenReceiverType
            } else {
                Limit::UnsupportedForm
            });
        }
        if facts.case_tokens.contains(&pos) {
            return Lookup::Limited(Limit::UnwrittenReceiverType);
        }
        let type_context = facts.type_tokens.contains(&pos);
        let want = |position: usize| if position + 1 == segments.len() && kind == OccurrenceKind::Call { Want::Call } else { Want::Value };
        let value = (|| {
            let mut value = if type_context {
                cx.type_or_package(segments[0], pos, &mut route)?
            } else {
                cx.head(segments[0], pos, want(0), &mut route)?
            };
            for (position, segment) in segments.iter().enumerate().skip(1) {
                value = cx.attr(value, segment, want(position), pos, 0)?;
            }
            Ok(value)
        })();
        finish(&self.table, value, route, ".")
    }
}

impl PackageResolver for JavaResolver {
    fn resolve(&self, site: &UseSite<'_>, occurrence: &Occurrence) -> Lookup {
        let written = occurrence.target.qualified_name.as_deref().unwrap_or(&occurrence.target.name);
        self.lookup(site, occurrence.span.start_byte as usize, written, &occurrence.target.name, occurrence.kind)
    }

    fn resolve_relation(&self, site: &UseSite<'_>, record: &SymbolRecord, target: &SymbolRef) -> Lookup {
        let written = target.qualified_name.as_deref().unwrap_or(&target.name);
        let facts = self.site_facts(site);
        let cx = Cx { resolver: self, facts: &facts, path: site.path };
        let mut route = Vec::new();
        // A class header is evaluated outside the class body.
        let value = cx.type_text(written, record.source.declaration_span.start_byte as usize, &mut route);
        finish(&self.table, value, route, ".")
    }
}

fn identifier(segment: &str) -> bool {
    segment.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_' || c == '$')
        && segment.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$')
}

/// One lookup's view of a file: its facts and path.
struct Cx<'a> {
    resolver: &'a JavaResolver,
    facts: &'a Facts,
    path: &'a Path,
}

impl Cx<'_> {
    fn table(&self) -> &Table {
        &self.resolver.table
    }

    /// The outermost type around `pos`, for private access.
    fn top_at(&self, pos: usize) -> Option<String> {
        self.facts.scopes.enclosing(pos).last().and_then(|scope| scope.fqn.clone())
    }

    fn accessible(&self, vis: Vis, namespace: &str, top: &str, pos: usize) -> Res<()> {
        let ok = match vis {
            Vis::Public => true,
            Vis::Package | Vis::Protected => self.facts.package == namespace,
            Vis::Private => self.top_at(pos).as_deref() == Some(top),
        };
        // A protected member from another package is reachable only in a
        // subclass, which is inherited lookup.
        if ok { Ok(()) } else { Err(Limit::UnmodeledScopeRule) }
    }

    fn type_value(&self, index: usize, pos: usize) -> Res<Value> {
        let decl = &self.table().types[index];
        self.accessible(decl.vis, &decl.namespace, &decl.top, pos)?;
        Ok(Value::Type(index))
    }

    /// A fully qualified path, as an import writes it.
    fn absolute(&self, written: &str) -> Res<Value> {
        let mut segments = written.split('.');
        let head = segments.next().unwrap_or_default();
        let mut value = match self.table().type_named(head)? {
            Some(index) => Value::Type(index),
            None if self.table().is_namespace(head) => Value::Namespace(head.to_string()),
            None => return Ok(Value::External),
        };
        for segment in segments {
            value = match value {
                Value::Namespace(namespace) => self.in_namespace(&namespace, segment)?,
                Value::Type(index) => {
                    let fqn = format!("{}.{segment}", self.table().types[index].fqn);
                    match self.table().type_named(&fqn)? {
                        Some(nested) => Value::Type(nested),
                        None => match self.table().member(index, segment, Want::Value, false) {
                            Ok(Some(member)) => Value::Member(index, member),
                            // A static import names methods and fields alike.
                            _ => match self.table().member(index, segment, Want::Call, false)? {
                                Some(member) => Value::Member(index, member),
                                None => Value::External,
                            },
                        },
                    }
                }
                other => other,
            };
        }
        Ok(value)
    }

    fn in_namespace(&self, namespace: &str, segment: &str) -> Res<Value> {
        let fqn = format!("{namespace}.{segment}");
        Ok(match self.table().type_named(&fqn)? {
            Some(index) => Value::Type(index),
            None if self.table().is_namespace(&fqn) => Value::Namespace(fqn),
            None => Value::External,
        })
    }

    /// A written type (`Point`, `geo.Point`, `List<Point>`) at `pos`.
    fn type_text(&self, written: &str, pos: usize, route: &mut Vec<RouteStep>) -> Res<Value> {
        let Some(path) = type_path(written) else { return Ok(Value::External) };
        let mut segments = path.split('.');
        let mut value = self.type_or_package(segments.next().unwrap_or_default(), pos, route)?;
        for segment in segments {
            value = self.attr(value, segment, Want::Value, pos, 0)?;
        }
        Ok(value)
    }

    fn type_or_package(&self, name: &str, pos: usize, route: &mut Vec<RouteStep>) -> Res<Value> {
        match self.simple_type(name, pos, route)? {
            Value::External if self.table().is_namespace(name) => Ok(Value::Namespace(name.to_string())),
            value => Ok(value),
        }
    }

    /// Java's scope of a simple type name at `pos`.
    fn simple_type(&self, name: &str, pos: usize, route: &mut Vec<RouteStep>) -> Res<Value> {
        let table = self.table();
        let parameter = self.facts.scopes.type_param_start(name, pos);
        for scope in self.facts.scopes.enclosing(pos) {
            if parameter.is_some_and(|start| start >= scope.start) {
                break;
            }
            let Some(fqn) = &scope.fqn else { continue };
            if let Some(index) = table.type_named(&format!("{fqn}.{name}"))? {
                return self.type_value(index, pos);
            }
        }
        if parameter.is_some() {
            return Ok(Value::External);
        }
        let package = &self.facts.package;
        let qualify = |name: &str| if package.is_empty() { name.to_string() } else { format!("{package}.{name}") };
        if self.facts.types.iter().any(|decl| decl.fqn == qualify(name))
            && let Some(index) = table.type_named(&qualify(name))?
        {
            return Ok(Value::Type(index));
        }
        let single: Vec<_> = self
            .facts
            .imports
            .iter()
            .filter(|import| !import.is_static && !import.wildcard && import.path.rsplit('.').next() == Some(name))
            .collect();
        if let Some(import) = single.first() {
            if single.iter().any(|other| other.path != import.path) {
                return Err(Limit::AmbiguousBinding);
            }
            return match table.type_named(&import.path)? {
                Some(index) => {
                    route.push(RouteStep { kind: RouteKind::Import, path: self.path.to_path_buf(), span: import.span.clone() });
                    self.type_value(index, pos)
                }
                None => Ok(Value::External),
            };
        }
        if let Some(index) = table.type_named(&qualify(name))? {
            let decl = &table.types[index];
            if decl.path != self.path
                && let Some(span) = &decl.namespace_span
            {
                route.push(RouteStep { kind: RouteKind::Module, path: decl.path.clone(), span: span.clone() });
            }
            return self.type_value(index, pos);
        }
        for import in self.facts.imports.iter().filter(|import| import.wildcard) {
            if table.type_named(&format!("{}.{name}", import.path)).map_or(true, |found| found.is_some()) {
                return Err(Limit::UnsupportedForm);
            }
        }
        Ok(Value::External)
    }

    /// The first segment of a written expression path.
    fn head(&self, name: &str, pos: usize, want: Want, route: &mut Vec<RouteStep>) -> Res<Value> {
        let table = self.table();
        if name == "this" {
            return match self.facts.scopes.enclosing(pos).first() {
                Some(scope) => match &scope.fqn {
                    Some(fqn) => Ok(table.type_named(fqn)?.map_or(Value::External, Value::Instance)),
                    None => Err(Limit::UnsupportedForm),
                },
                None => Ok(Value::External),
            };
        }
        if name == "super" {
            return Err(Limit::UnmodeledScopeRule);
        }
        if want == Want::Value
            && let Some(local) = self.facts.scopes.local(name, pos, false)
        {
            return match &local.written_type {
                Some(written) => Ok(match self.type_text(written, local.pos, &mut Vec::new())? {
                    Value::Type(index) => Value::Instance(index),
                    _ => Value::External,
                }),
                None => Ok(Value::Local(Limit::UnwrittenReceiverType)),
            };
        }
        for scope in self.facts.scopes.enclosing(pos) {
            let Some(fqn) = &scope.fqn else { return Err(Limit::UnmodeledScopeRule) };
            let Some(index) = table.type_named(fqn)? else { continue };
            if let Some(member) = table.member(index, name, want, false)? {
                let decl = &table.types[index];
                let found = &decl.members[member];
                if want == Want::Call && !found.fixed && !decl.is_final {
                    // An implicit `this` call dispatches virtually.
                    return Err(Limit::MultipleMemberCandidates);
                }
                return Ok(Value::Member(index, member));
            }
        }
        if let Some(value) = self.static_import(name, want, pos, route)? {
            return Ok(value);
        }
        if want == Want::Call {
            return Ok(Value::External);
        }
        self.type_or_package(name, pos, route)
    }

    /// A member named by a single static import, else a limit when a
    /// static wildcard of a package type may supply it.
    fn static_import(&self, name: &str, want: Want, pos: usize, route: &mut Vec<RouteStep>) -> Res<Option<Value>> {
        let table = self.table();
        let single: Vec<_> = self
            .facts
            .imports
            .iter()
            .filter(|import| import.is_static && !import.wildcard && import.path.rsplit('.').next() == Some(name))
            .collect();
        if let Some(import) = single.first() {
            if single.iter().any(|other| other.path != import.path) {
                return Err(Limit::AmbiguousBinding);
            }
            let owner = import.path.rsplit_once('.').map_or("", |(owner, _)| owner);
            let Some(index) = table.type_named(owner)? else { return Ok(None) };
            let Some(member) = table.member(index, name, want, false)? else { return Ok(None) };
            let decl = &table.types[index];
            let found = &decl.members[member];
            if !found.is_static {
                return Ok(None);
            }
            self.accessible(found.vis, &decl.namespace, &decl.top, pos)?;
            route.push(RouteStep { kind: RouteKind::Import, path: self.path.to_path_buf(), span: import.span.clone() });
            return Ok(Some(Value::Member(index, member)));
        }
        for import in self.facts.imports.iter().filter(|import| import.is_static && import.wildcard) {
            if let Some(index) = table.type_named(&import.path)?
                && !matches!(table.member(index, name, want, false), Ok(None))
            {
                return Err(Limit::UnsupportedForm);
            }
        }
        Ok(None)
    }

    /// `value.segment`.
    fn attr(&self, value: Value, segment: &str, want: Want, pos: usize, depth: usize) -> Res<Value> {
        let table = self.table();
        match value {
            Value::Namespace(namespace) => {
                let found = self.in_namespace(&namespace, segment)?;
                match found {
                    Value::Type(index) => self.type_value(index, pos),
                    other => Ok(other),
                }
            }
            Value::Type(index) => {
                if want == Want::Value
                    && let Some(nested) = table.type_named(&format!("{}.{segment}", table.types[index].fqn))?
                {
                    return self.type_value(nested, pos);
                }
                let Some(member) = table.member(index, segment, want, false)? else { return Ok(Value::External) };
                let decl = &table.types[index];
                let found = &decl.members[member];
                if !found.is_static {
                    return Err(Limit::UnsupportedForm);
                }
                self.accessible(found.vis, &decl.namespace, &decl.top, pos)?;
                Ok(Value::Member(index, member))
            }
            Value::Instance(index) => {
                let Some(member) = table.member(index, segment, want, false)? else { return Ok(Value::External) };
                let decl = &table.types[index];
                let found = &decl.members[member];
                self.accessible(found.vis, &decl.namespace, &decl.top, pos)?;
                if found.kind == MemberKind::Method && !found.fixed && !decl.is_final {
                    return Err(Limit::MultipleMemberCandidates);
                }
                Ok(Value::Member(index, member))
            }
            Value::Member(index, member) => {
                let receiver = self.declared_type(index, member, depth)?;
                self.attr(receiver, segment, want, pos, depth + 1)
            }
            Value::External | Value::Decl(_) => Ok(Value::External),
            Value::Local(limit) => Err(limit),
        }
    }

    /// The value a field holds: an instance of its declared package type.
    fn declared_type(&self, index: usize, member: usize, depth: usize) -> Res<Value> {
        if depth > MAX_DEPTH {
            return Err(Limit::UnsupportedForm);
        }
        let decl = &self.table().types[index];
        let found = &decl.members[member];
        if found.kind == MemberKind::Method {
            return Err(Limit::UnwrittenReceiverType);
        }
        let Some(written) = &found.written_type else { return Err(Limit::UnwrittenReceiverType) };
        let Some((_, facts)) = self.resolver.files.get(&decl.path) else { return Err(Limit::ModuleNotInTree) };
        let owner = Cx { resolver: self.resolver, facts, path: &decl.path };
        Ok(match owner.type_text(written, found.pos, &mut Vec::new())? {
            Value::Type(index) => Value::Instance(index),
            _ => Value::External,
        })
    }
}
