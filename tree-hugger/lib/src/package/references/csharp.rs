//! The C# package resolver.
//!
//! The package's types are keyed by their fully qualified names (the written
//! namespaces, block or file-scoped, plus the type nesting). A written
//! reference is bound with C#'s lookup order over facts parsed from the use
//! site's own source ([`facts`]): locals and parameters, members of the
//! enclosing types, then each enclosing namespace from the innermost out
//! (its types and namespaces, then the `using` aliases, `using` namespaces
//! and `using static` types of that namespace declaration). A written
//! qualified path is followed segment by segment. Members resolve only on a
//! written type: a type name for static members, or a receiver whose type is
//! written (a typed local or parameter, a field's or property's declared
//! type, `this`); a method or property through a receiver is proven only
//! when it is nonvirtual or its type is sealed. `global using`, project
//! usings, partial types, overloads, generic and extension methods,
//! inherited members and `TypeForwardedTo` targets are a
//! [`ResolutionLimit`]. User contract: `tree-hugger/docs/blast-radius.md`.

mod facts;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use facts::{Facts, UsingForm};

use super::java::namespaces::{FactsMemo, MemberKind, Res, Table, Value, Vis, Want, finish, type_path};
use super::resolver::{Lookup, PackageResolver, ResolutionLimit, ResolverContext, RouteKind, RouteStep, Target, UseSite};
use crate::shared::{Occurrence, OccurrenceKind, ReexportCaveat, SymbolRecord, SymbolRef};

use ResolutionLimit as Limit;

const MAX_DEPTH: usize = 16;

pub(crate) fn build(cx: &ResolverContext<'_>) -> Box<dyn PackageResolver> {
    Box::new(CSharpResolver::new(cx))
}

struct CSharpResolver {
    table: Table,
    files: HashMap<PathBuf, (String, Arc<Facts>)>,
    memo: FactsMemo<Facts>,
    /// Types named by `[assembly: TypeForwardedTo(typeof(T))]`, as written.
    forwarded: Vec<String>,
    /// Targets of every package `global using` directive.
    global_usings: Vec<UsingForm>,
    /// Simple names of the package's types.
    simple_names: HashSet<String>,
    /// Names of extension methods.
    extensions: HashSet<String>,
}

impl CSharpResolver {
    fn new(cx: &ResolverContext<'_>) -> Self {
        let mut files = HashMap::new();
        let mut types = Vec::new();
        let mut forwarded = Vec::new();
        let mut global_usings = Vec::new();
        for input in cx.files {
            let facts = Facts::parse(input.source.source(), input.path);
            types.extend(facts.types.iter().cloned());
            global_usings.extend(facts.usings.iter().filter(|using| using.global).map(|using| using.form.clone()));
            for entry in input.index.reexports.iter().flat_map(|report| &report.entries) {
                if entry.caveats.contains(&ReexportCaveat::SourceUnresolved)
                    && let Some(name) = &entry.exported_name
                {
                    forwarded.push(name.strip_prefix("global::").unwrap_or(name).to_string());
                }
            }
            files.insert(input.path.to_path_buf(), (input.source.hash().to_string(), Arc::new(facts)));
        }
        let simple_names = types.iter().map(|decl| decl.fqn.rsplit('.').next().unwrap_or(&decl.fqn).to_string()).collect();
        let extensions =
            types.iter().flat_map(|decl| decl.members.iter().filter(|member| member.extension).map(|member| member.name.clone())).collect();
        Self {
            table: Table::new(cx.files, types, false, '.'),
            files,
            memo: FactsMemo::default(),
            forwarded,
            global_usings,
            simple_names,
            extensions,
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

    /// Settles a value, withholding a type a `TypeForwardedTo` forwards out
    /// of the package (its target assembly is not in the file).
    fn settle(&self, value: Res<Value>, route: Vec<RouteStep>) -> Lookup {
        let owner = match &value {
            Ok(Value::Type(index) | Value::Member(index, _)) => Some(*index),
            _ => None,
        };
        if let Some(index) = owner {
            let fqn = &self.table.types[index].fqn;
            if self.forwarded.iter().any(|name| name == fqn || fqn.ends_with(&format!(".{name}"))) {
                return Lookup::Limited(Limit::OutsideScope);
            }
        }
        finish(&self.table, value, route, ".")
    }

    fn lookup(&self, site: &UseSite<'_>, pos: usize, written: &str, name: &str, kind: OccurrenceKind) -> Lookup {
        let facts = self.site_facts(site);
        let cx = Cx { resolver: self, facts: &facts, path: site.path };
        let mut route = Vec::new();
        let written = written.strip_prefix("global::").unwrap_or(written);
        if let Some(using) = facts.usings.iter().find(|using| using.span.start_byte as usize <= pos && pos < using.span.end_byte as usize) {
            route.push(RouteStep { kind: RouteKind::Import, path: site.path.to_path_buf(), span: using.span.clone() });
            return self.settle(cx.namespace_or_type(written, &using.namespace), route);
        }
        let segments: Vec<&str> = written.split('.').collect();
        if segments.last() != Some(&name) || !segments.iter().all(|segment| identifier(segment)) {
            return Lookup::Limited(if written.contains(['(', ')', '[', ']']) {
                Limit::UnwrittenReceiverType
            } else {
                Limit::UnsupportedForm
            });
        }
        let type_context = facts.type_tokens.contains(&pos);
        // `new T()` is a call written where only a type can be.
        let call = kind == OccurrenceKind::Call && !type_context;
        let want = |position: usize| if position + 1 == segments.len() && call { Want::Call } else { Want::Value };
        let value = (|| {
            let mut value = cx.head(segments[0], pos, want(0), type_context, &mut route)?;
            for (position, segment) in segments.iter().enumerate().skip(1) {
                value = cx.attr(value, segment, want(position), pos, 0)?;
            }
            Ok(value)
        })();
        self.settle(value, route)
    }
}

impl PackageResolver for CSharpResolver {
    fn resolve(&self, site: &UseSite<'_>, occurrence: &Occurrence) -> Lookup {
        let written = occurrence.target.qualified_name.as_deref().unwrap_or(&occurrence.target.name);
        self.lookup(site, occurrence.span.start_byte as usize, written, &occurrence.target.name, occurrence.kind)
    }

    fn resolve_relation(&self, site: &UseSite<'_>, record: &SymbolRecord, target: &SymbolRef) -> Lookup {
        let written = target.qualified_name.as_deref().unwrap_or(&target.name);
        let facts = self.site_facts(site);
        let cx = Cx { resolver: self, facts: &facts, path: site.path };
        let mut route = Vec::new();
        let value = cx.type_text(written, record.source.declaration_span.start_byte as usize, &mut route);
        self.settle(value, route)
    }

    /// `using` aliases elsewhere in the package that name `target`'s type.
    fn exposed_names(&self, target: &Target) -> Vec<String> {
        let mut names = BTreeSet::new();
        for (path, (_, facts)) in &self.files {
            let cx = Cx { resolver: self, facts, path };
            for using in &facts.usings {
                let UsingForm::Alias { alias, target: written } = &using.form else { continue };
                if let Ok(Value::Type(index)) = cx.namespace_or_type(written, &using.namespace)
                    && self.table.type_target(index).is_ok_and(|found| found == *target)
                {
                    names.insert(alias.clone());
                }
            }
        }
        names.into_iter().collect()
    }
}

fn identifier(segment: &str) -> bool {
    let segment = segment.strip_prefix('@').unwrap_or(segment);
    segment.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_') && segment.chars().all(|c| c.is_alphanumeric() || c == '_')
}

struct Cx<'a> {
    resolver: &'a CSharpResolver,
    facts: &'a Facts,
    path: &'a Path,
}

impl Cx<'_> {
    fn table(&self) -> &Table {
        &self.resolver.table
    }

    fn top_at(&self, pos: usize) -> Option<String> {
        self.facts.scopes.enclosing(pos).last().and_then(|scope| scope.fqn.clone())
    }

    /// `internal` is treated as accessible: the package is one assembly.
    fn accessible(&self, vis: Vis, top: &str, pos: usize) -> Res<()> {
        match vis {
            Vis::Public | Vis::Package => Ok(()),
            Vis::Private | Vis::Protected if self.top_at(pos).as_deref() == Some(top) => Ok(()),
            Vis::Private | Vis::Protected => Err(Limit::UnmodeledScopeRule),
        }
    }

    fn type_value(&self, index: usize, pos: usize) -> Res<Value> {
        let decl = &self.table().types[index];
        self.accessible(decl.vis, &decl.top, pos)?;
        Ok(Value::Type(index))
    }

    /// A `using` target, resolved from the namespace that declares it
    /// outward, without the usings themselves.
    fn namespace_or_type(&self, written: &str, namespace: &str) -> Res<Value> {
        let written = written.strip_prefix("global::").unwrap_or(written);
        let Some(path) = type_path(written) else { return Ok(Value::External) };
        let mut segments = path.split('.');
        let head = segments.next().unwrap_or_default();
        let mut level = namespace.to_string();
        let mut value = loop {
            let found = self.in_namespace(&level, head)?;
            if found != Value::External {
                break found;
            }
            match level.rsplit_once('.') {
                Some((outer, _)) => level = outer.to_string(),
                None if level.is_empty() => break Value::External,
                None => level.clear(),
            }
        };
        for segment in segments {
            value = match value {
                Value::Namespace(namespace) => self.in_namespace(&namespace, segment)?,
                Value::Type(index) => {
                    match self.table().type_named(&format!("{}.{segment}", self.table().types[index].fqn))? {
                        Some(nested) => Value::Type(nested),
                        None => Value::External,
                    }
                }
                other => other,
            };
        }
        Ok(value)
    }

    fn in_namespace(&self, namespace: &str, segment: &str) -> Res<Value> {
        let fqn = if namespace.is_empty() { segment.to_string() } else { format!("{namespace}.{segment}") };
        Ok(match self.table().type_named(&fqn)? {
            Some(index) => Value::Type(index),
            None if self.table().is_namespace(&fqn) => Value::Namespace(fqn),
            None => Value::External,
        })
    }

    fn type_text(&self, written: &str, pos: usize, route: &mut Vec<RouteStep>) -> Res<Value> {
        let Some(path) = type_path(written) else { return Ok(Value::External) };
        let mut segments = path.split('.');
        let mut value = self.head(segments.next().unwrap_or_default(), pos, Want::Value, true, route)?;
        for segment in segments {
            value = self.attr(value, segment, Want::Value, pos, 0)?;
        }
        Ok(value)
    }

    /// The first segment of a written path.
    fn head(&self, name: &str, pos: usize, want: Want, type_context: bool, route: &mut Vec<RouteStep>) -> Res<Value> {
        let table = self.table();
        if name == "this" {
            return match self.facts.scopes.enclosing(pos).first().and_then(|scope| scope.fqn.as_ref()) {
                Some(fqn) => Ok(table.type_named(fqn)?.map_or(Value::External, Value::Instance)),
                None => Ok(Value::External),
            };
        }
        if name == "base" {
            return Err(Limit::UnmodeledScopeRule);
        }
        if !type_context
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
        let parameter = self.facts.scopes.type_param_start(name.strip_prefix('@').unwrap_or(name), pos);
        for scope in self.facts.scopes.enclosing(pos) {
            if parameter.is_some_and(|start| start >= scope.start) {
                break;
            }
            let Some(fqn) = &scope.fqn else { continue };
            let Some(index) = table.type_named(fqn)? else { continue };
            if let Some(nested) = table.type_named(&format!("{fqn}.{name}"))? {
                return self.type_value(nested, pos);
            }
            if type_context {
                continue;
            }
            if let Some(member) = table.member(index, name, want, false)? {
                let decl = &table.types[index];
                let found = &decl.members[member];
                if want == Want::Call && !found.fixed && !decl.is_final {
                    return Err(Limit::MultipleMemberCandidates);
                }
                return Ok(Value::Member(index, member));
            }
        }
        if parameter.is_some() {
            return Ok(Value::External);
        }
        let levels = self.facts.levels(pos);
        for level in &levels {
            if want == Want::Value {
                let found = self.in_namespace(level, name)?;
                if let Value::Type(index) = found {
                    let decl = &table.types[index];
                    if decl.path != self.path
                        && let Some(span) = &decl.namespace_span
                    {
                        route.push(RouteStep { kind: RouteKind::Module, path: decl.path.clone(), span: span.clone() });
                    }
                    return self.type_value(index, pos);
                }
                if found != Value::External {
                    return Ok(found);
                }
            }
            if let Some(value) = self.usings(level, name, want, pos, route)? {
                return Ok(value);
            }
        }
        // A `global using` of any file, or a project-level using the
        // package configuration does not show, may bring the name in.
        for form in &self.resolver.global_usings {
            if self.form_supplies(form, name, want)? {
                return Err(Limit::UnsupportedForm);
            }
        }
        if want == Want::Value && self.resolver.simple_names.contains(name) {
            return Err(Limit::UnsupportedConfig);
        }
        Ok(Value::External)
    }

    /// The binding the `using` directives of one namespace level give
    /// `name`.
    fn usings(&self, level: &str, name: &str, want: Want, pos: usize, route: &mut Vec<RouteStep>) -> Res<Option<Value>> {
        let table = self.table();
        let usings: Vec<_> = self.facts.usings_at(level, pos).collect();
        if want == Want::Value {
            let aliases: Vec<_> = usings
                .iter()
                .filter(|using| matches!(&using.form, UsingForm::Alias { alias, .. } if alias == name))
                .collect();
            if let Some(using) = aliases.first() {
                if aliases.len() > 1 {
                    return Err(Limit::AmbiguousBinding);
                }
                if using.conditional {
                    return Err(Limit::ConditionalDeclaration);
                }
                let UsingForm::Alias { target, .. } = &using.form else { unreachable!() };
                let value = self.namespace_or_type(target, &using.namespace)?;
                route.push(RouteStep { kind: RouteKind::Import, path: self.path.to_path_buf(), span: using.span.clone() });
                return Ok(Some(match value {
                    Value::Type(index) => self.type_value(index, pos)?,
                    other => other,
                }));
            }
        }
        let mut found: Option<(Value, RouteStep)> = None;
        for using in &usings {
            let candidate = match &using.form {
                UsingForm::Namespace(written) if want == Want::Value => match self.namespace_or_type(written, &using.namespace)? {
                    Value::Namespace(namespace) => {
                        table.type_named(&format!("{namespace}.{name}"))?.map(|index| (Value::Type(index), RouteKind::Glob))
                    }
                    _ => None,
                },
                UsingForm::Static(written) => match self.namespace_or_type(written, &using.namespace)? {
                    Value::Type(index) => {
                        let nested = if want == Want::Value { table.type_named(&format!("{}.{name}", table.types[index].fqn))? } else { None };
                        match nested {
                            Some(nested) => Some((Value::Type(nested), RouteKind::Import)),
                            None => match table.member(index, name, want, false)? {
                                Some(member) if table.types[index].members[member].is_static => {
                                    let decl = &table.types[index];
                                    self.accessible(decl.members[member].vis, &decl.top, pos)?;
                                    Some((Value::Member(index, member), RouteKind::Import))
                                }
                                _ => None,
                            },
                        }
                    }
                    _ => None,
                },
                _ => None,
            };
            let Some((value, kind)) = candidate else { continue };
            if using.conditional {
                return Err(Limit::ConditionalDeclaration);
            }
            match &found {
                Some((known, _)) if *known != value => return Err(Limit::AmbiguousBinding),
                Some(_) => {}
                None => found = Some((value, RouteStep { kind, path: self.path.to_path_buf(), span: using.span.clone() })),
            }
        }
        Ok(found.map(|(value, step)| {
            route.push(step);
            value
        }))
    }

    /// Whether a `global using` directive may supply `name`.
    fn form_supplies(&self, form: &UsingForm, name: &str, want: Want) -> Res<bool> {
        Ok(match form {
            UsingForm::Alias { alias, .. } => want == Want::Value && alias == name,
            UsingForm::Namespace(written) => {
                want == Want::Value && matches!(self.table().type_named(&format!("{written}.{name}")), Ok(Some(_)) | Err(_))
            }
            UsingForm::Static(written) => match self.table().type_named(written) {
                Ok(Some(index)) => !matches!(self.table().member(index, name, want, false), Ok(None)),
                Ok(None) => false,
                Err(_) => true,
            },
        })
    }

    fn attr(&self, value: Value, segment: &str, want: Want, pos: usize, depth: usize) -> Res<Value> {
        let table = self.table();
        match value {
            Value::Namespace(namespace) => match self.in_namespace(&namespace, segment)? {
                Value::Type(index) => self.type_value(index, pos),
                other => Ok(other),
            },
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
                self.accessible(found.vis, &decl.top, pos)?;
                Ok(Value::Member(index, member))
            }
            Value::Instance(index) => {
                let Some(member) = table.member(index, segment, want, false)? else {
                    // An extension method may supply the name.
                    if want == Want::Call && self.resolver.extensions.contains(segment) {
                        return Err(Limit::UnsupportedForm);
                    }
                    return Ok(Value::External);
                };
                let decl = &table.types[index];
                let found = &decl.members[member];
                self.accessible(found.vis, &decl.top, pos)?;
                if matches!(found.kind, MemberKind::Method | MemberKind::Property | MemberKind::Event) && !found.fixed && !decl.is_final {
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
