//! The C++ rules of the native resolver ([`super::c`]): namespaces,
//! qualified paths, namespace-scope `using`, and class members.
//!
//! Unqualified names are looked up from the innermost enclosing namespace
//! outwards. At each namespace the candidates are its own declarations, its
//! named `using` declarations (followed from the file's re-export evidence)
//! and, as a fallback, the names of a `using namespace` directive whose
//! nominated namespace appears there (the nearest namespace enclosing both
//! the directive and the nominated namespace); two different bindings at
//! one level are ambiguous. A qualified path resolves its first segment the
//! same way (namespaces are open, so any file's declaration of one serves)
//! and then names its members exactly. Members of a class resolve only from
//! a written type or a written class path; inherited, virtual and
//! overloaded members, members of templates, and names inside out-of-line or
//! in-class member bodies that the class scope could capture are limited.

use tree_sitter::Node;

use super::c::facts::compact;
use super::c::{Cand, FileId, Found, Limit, Local, NativeFile, NativeResolver, Res, Site, callable, local};
use super::resolver::{Lookup, RouteKind, RouteStep};
use crate::shared::{Occurrence, SymbolKindV2, SymbolRecord, SymbolScope};

/// `using` chains followed before a route is declined as unsupported.
const MAX_DEPTH: usize = 16;

type KindFilter = fn(SymbolKindV2) -> bool;

fn any_kind(_: SymbolKindV2) -> bool {
    true
}

fn scope_kind(kind: SymbolKindV2) -> bool {
    matches!(kind, SymbolKindV2::Namespace | SymbolKindV2::Class | SymbolKindV2::Type | SymbolKindV2::Enum | SymbolKindV2::TypeAlias)
}

fn type_kind(kind: SymbolKindV2) -> bool {
    matches!(kind, SymbolKindV2::Class | SymbolKindV2::Type | SymbolKindV2::Enum | SymbolKindV2::TypeAlias)
}

fn join(scope: &str, name: &str) -> String {
    if scope.is_empty() { name.to_string() } else { format!("{scope}::{name}") }
}

/// `a::b` as `["a", "a::b"]`.
fn prefixes(scope: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for segment in scope.split("::").filter(|segment| !segment.is_empty()) {
        current = join(&current, segment);
        out.push(current.clone());
    }
    out
}

fn common_prefix(left: &str, right: &str) -> String {
    let mut out = String::new();
    for (a, b) in left.split("::").zip(right.split("::")) {
        if a != b || a.is_empty() {
            break;
        }
        out = join(&out, a);
    }
    out
}

/// The namespaces enclosing `node`, outermost first (`["geo", "geo::inner"]`).
fn context(node: Node<'_>, source: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut current = node.parent();
    while let Some(parent) = current {
        if parent.kind() == "namespace_definition"
            && let Some(name) = parent.child_by_field_name("name")
        {
            names.push(compact(name, source));
        }
        current = parent.parent();
    }
    names.reverse();
    let mut out = Vec::new();
    let mut scope = String::new();
    for name in names {
        scope = join(&scope, &name);
        out.push(scope.clone());
    }
    out
}

/// Innermost namespace first, then the global namespace.
fn levels(context: &[String], global: bool) -> Vec<String> {
    if global {
        return vec![String::new()];
    }
    context.iter().rev().cloned().chain(std::iter::once(String::new())).collect()
}

fn chain(mut first: Vec<RouteStep>, rest: Vec<RouteStep>) -> Vec<RouteStep> {
    for step in rest {
        if !first.contains(&step) {
            first.push(step);
        }
    }
    first
}

/// Whether `decl` of `file` is the namespace-scope declaration `full`.
fn declares(file: &NativeFile, decl: &crate::package::references::c::Decl, full: &str) -> bool {
    if decl.scope == SymbolScope::Local {
        return false;
    }
    if file.is_cpp() {
        return decl.scope == SymbolScope::Item && decl.qualified == full;
    }
    // A C header's declarations are all global.
    !full.contains("::") && decl.name == full && (decl.scope == SymbolScope::Item || decl.kind == SymbolKindV2::EnumVariant)
}

/// One lookup's walk.
struct Walk<'r> {
    resolver: &'r NativeResolver,
    site: &'r Site,
    /// Site-file `using`s at or after this byte are not yet in effect.
    pos: usize,
}

impl Walk<'_> {
    fn exists_namespace(&self, full: &str) -> bool {
        let (cands, _) = self.resolver.gather(self.site, |file, decl| decl.kind == SymbolKindV2::Namespace && declares(file, decl, full));
        !cands.is_empty()
    }

    /// Declarations named `full`; open namespaces collapse into one
    /// binding when `scope` is set.
    fn direct(&self, full: &str, kinds: KindFilter, scope: bool) -> Res<Option<Found>> {
        let (cands, limits) = self.resolver.gather(self.site, |file, decl| kinds(decl.kind) && declares(file, decl, full));
        if scope && limits.is_empty() && !cands.is_empty() && cands.iter().all(|cand| cand.decl.kind == SymbolKindV2::Namespace) {
            let first: &Cand<'_> = &cands[0];
            return Ok(Some(Found {
                id: first.id,
                decl: first.decl.clone(),
                kinds: vec![SymbolKindV2::Namespace],
                route: self.site.tu.route(first.id),
            }));
        }
        self.resolver.decide(self.site, cands, limits)
    }

    /// `using`s of the translation unit in effect for the site.
    fn usings(&self) -> Vec<(FileId, &NativeFile, &crate::package::references::c::Using)> {
        let mut out = Vec::new();
        for (id, _) in &self.site.tu.definite {
            let file = self.resolver.file(self.site, *id);
            for using in &file.usings {
                if *id == FileId::Site && using.span.start_byte as usize >= self.pos {
                    continue;
                }
                out.push((*id, file, using));
            }
        }
        out
    }

    fn step(&self, id: FileId, file: &NativeFile, span: &crate::shared::TextSpan, kind: RouteKind) -> Vec<RouteStep> {
        let kind = match (kind, id) {
            (RouteKind::Reexport, FileId::Site) => RouteKind::Import,
            (kind, _) => kind,
        };
        let mut route = self.site.tu.route(id);
        route.push(RouteStep { kind, path: file.path.clone(), span: span.clone() });
        route
    }

    /// Unqualified lookup of `name` from `context`.
    fn name(&self, context: &[String], name: &str, kinds: KindFilter, global: bool, scope: bool, depth: usize) -> Res<Option<Found>> {
        if depth > MAX_DEPTH {
            return Err(Limit::UnsupportedForm);
        }
        let usings = self.usings();
        for level in levels(context, global) {
            let mut found: Vec<Found> = Vec::new();
            let mut external = false;
            if let Some(direct) = self.direct(&join(&level, name), kinds, scope)? {
                found.push(direct);
            }
            for (id, file, using) in &usings {
                if using.named.as_deref() != Some(name) || using.scope != level {
                    continue;
                }
                if using.conditional || file.facts().in_conditional(using.span.start_byte as usize) {
                    return Err(Limit::ConditionalDeclaration);
                }
                let global = using.source.starts_with("::");
                let mut segments: Vec<String> =
                    using.source.trim_start_matches("::").split("::").filter(|part| !part.is_empty()).map(str::to_string).collect();
                segments.push(name.to_string());
                match self.path(&prefixes(&using.scope), &segments, kinds, global, scope, depth + 1)? {
                    Some(target) => {
                        let route = chain(self.step(*id, file, &using.span, RouteKind::Reexport), target.route.clone());
                        found.push(Found { route, ..target });
                    }
                    None => external = true,
                }
            }
            let mut fallback: Vec<Found> = Vec::new();
            for (id, file, using) in &usings {
                if using.named.is_some() || !(using.scope.is_empty() || context.contains(&using.scope)) {
                    continue;
                }
                let Some(nominated) = self.nominated(using) else { continue };
                if common_prefix(&using.scope, &nominated) != level {
                    continue;
                }
                let conditional = using.conditional || file.facts().in_conditional(using.span.start_byte as usize);
                match self.direct(&join(&nominated, name), kinds, scope) {
                    Ok(None) => {}
                    Ok(Some(_)) | Err(_) if conditional => return Err(Limit::ConditionalDeclaration),
                    Ok(Some(target)) => {
                        let route = chain(self.step(*id, file, &using.span, RouteKind::Glob), target.route.clone());
                        fallback.push(Found { route, ..target });
                    }
                    Err(limit) => return Err(limit),
                }
            }
            found.extend(fallback);
            if found.is_empty() {
                if external {
                    return Ok(None);
                }
                continue;
            }
            if external {
                return Err(Limit::AmbiguousBinding);
            }
            let first = &found[0];
            let same = |other: &Found| other.id == first.id && other.decl.qualified == first.decl.qualified;
            let collapses = scope && found.iter().all(|other| other.kinds == [SymbolKindV2::Namespace] && other.decl.qualified == first.decl.qualified);
            if !collapses && !found.iter().all(same) {
                return Err(Limit::AmbiguousBinding);
            }
            return Ok(Some(found.swap_remove(0)));
        }
        Ok(None)
    }

    /// The namespace a `using namespace` directive nominates, if the package
    /// declares it.
    fn nominated(&self, using: &crate::package::references::c::Using) -> Option<String> {
        if let Some(rooted) = using.source.strip_prefix("::") {
            return self.exists_namespace(rooted).then(|| rooted.to_string());
        }
        levels(&prefixes(&using.scope), false)
            .into_iter()
            .map(|level| join(&level, &using.source))
            .find(|candidate| self.exists_namespace(candidate))
    }

    /// A written path: its first segment by unqualified lookup, the rest by
    /// exact member names.
    fn path(&self, context: &[String], segments: &[String], kinds: KindFilter, global: bool, scope: bool, depth: usize) -> Res<Option<Found>> {
        let Some((last, qualifiers)) = segments.split_last() else { return Err(Limit::UnsupportedForm) };
        if qualifiers.is_empty() {
            return self.name(context, last, kinds, global, scope, depth);
        }
        let Some(first) = self.name(context, &qualifiers[0], scope_kind, global, true, depth)? else { return Ok(None) };
        if first.kinds.contains(&SymbolKindV2::TypeAlias) {
            return Err(Limit::UnsupportedForm);
        }
        let first_file = self.resolver.file(self.site, first.id);
        let mut container = first_file.cpp_name(&first.decl);
        let mut container_found = first;
        for segment in &qualifiers[1..] {
            let full = join(&container, segment);
            let Some(next) = self.member_path(&container_found, &full, scope_kind, true)? else { return Ok(None) };
            if next.kinds.contains(&SymbolKindV2::TypeAlias) {
                return Err(Limit::UnsupportedForm);
            }
            container = full;
            container_found = Found { route: chain(container_found.route.clone(), next.route.clone()), ..next };
        }
        let full = join(&container, last);
        let found = self.member_path(&container_found, &full, kinds, scope)?;
        Ok(found.map(|found| Found { route: chain(container_found.route.clone(), found.route.clone()), ..found }))
    }

    /// The declaration `full` inside the namespace or class `container`.
    fn member_path(&self, container: &Found, full: &str, kinds: KindFilter, scope: bool) -> Res<Option<Found>> {
        if container.kinds.contains(&SymbolKindV2::Namespace) {
            return self.direct(full, kinds, scope);
        }
        let file = self.resolver.file(self.site, container.id);
        let name = full.rsplit("::").next().unwrap_or(full);
        let found = self.resolver.member_of(self.site, container, name)?;
        Ok(found.filter(|found| found.kinds.iter().any(|kind| kinds(*kind)) && file.cpp_name(&found.decl) == full))
    }
}

fn walk<'r>(resolver: &'r NativeResolver, site: &'r Site, pos: usize) -> Walk<'r> {
    Walk { resolver, site, pos }
}

/// A limit that applies to any name read inside a member body, where the
/// class scope comes first: an out-of-line definition (its qualifier's
/// scope is not modeled), or an in-class body of a class with bases or with
/// a member of that name anywhere in the package.
fn member_context(resolver: &NativeResolver, site: &Site, node: Node<'_>, name: &str) -> Option<Limit> {
    let mut current = node.parent();
    while let Some(parent) = current {
        match parent.kind() {
            "function_definition" => {
                let mut declarator = parent.child_by_field_name("declarator");
                while let Some(part) = declarator {
                    if part.kind() == "qualified_identifier" {
                        return Some(Limit::UnmodeledScopeRule);
                    }
                    declarator = part.child_by_field_name("declarator").or_else(|| match part.kind() {
                        "reference_declarator" | "parenthesized_declarator" | "attributed_declarator" => part.named_child(0),
                        _ => None,
                    });
                }
            }
            "field_declaration_list" => {
                let based = parent.parent().is_some_and(|class| {
                    let mut cursor = class.walk();
                    class.children(&mut cursor).any(|child| child.kind() == "base_class_clause")
                });
                let member = resolver
                    .all(site)
                    .any(|(_, file)| file.decls.iter().any(|decl| decl.scope == SymbolScope::Member && decl.name == name));
                if based || member {
                    return Some(Limit::UnmodeledScopeRule);
                }
            }
            _ => {}
        }
        current = parent.parent();
    }
    None
}

/// The segments of a written path and whether it is rooted (`::f`).
fn segments(written: &str) -> (Vec<String>, bool) {
    let global = written.starts_with("::");
    let parts = written.trim_start_matches("::").split("::").map(str::to_string).collect();
    (parts, global)
}

/// The verdict when no lookup route binds `written`: a declaration of that
/// path elsewhere (not included, or behind an alias) is not provably
/// unrelated.
fn unbound(resolver: &NativeResolver, site: &Site, written: &str, name: &str, first: &str) -> Lookup {
    let (path, _) = segments(written);
    let full = path.join("::");
    let elsewhere = resolver.all(site).any(|(_, file)| {
        file.decls.iter().any(|decl| {
            let declared = file.cpp_name(decl);
            declared == full || declared.ends_with(&format!("::{full}"))
        })
    });
    let aliased = site.tu.definite.iter().any(|(id, _)| {
        let file = resolver.file(site, *id);
        file.facts().namespace_aliases.contains(first)
            || file.decls.iter().any(|decl| decl.name == first && decl.kind == SymbolKindV2::TypeAlias)
    });
    match path.len() {
        1 => resolver.nothing_visible(site, name),
        _ if elsewhere || aliased => Lookup::Limited(Limit::UnsupportedForm),
        // The path names something outside the package (`std::max`).
        _ => Lookup::Missing,
    }
}

/// The binding of one C++ occurrence that is not a field access.
pub(crate) fn lookup(resolver: &NativeResolver, site: &Site, node: Node<'_>, occurrence: &Occurrence, call: bool) -> Lookup {
    let source = resolver.source(site);
    let name = occurrence.target.name.as_str();
    let written = occurrence.target.qualified_name.as_deref().unwrap_or(name);
    if written.contains('<') || node.parent().is_some_and(|parent| parent.kind() == "template_method") {
        return Lookup::Limited(Limit::UnsupportedForm);
    }
    if site.tu.definite.iter().any(|(id, _)| resolver.file(site, *id).reexports_limited) {
        return Lookup::Limited(Limit::UnsupportedForm);
    }
    let (path, global) = segments(written);
    let facts = site.file.facts();
    let pos = node.start_byte();
    if path.len() == 1 && !global {
        match local(node, name, source, true) {
            Local::None => {}
            Local::Bound(_) => return Lookup::Missing,
            Local::Limited(limit) => return Lookup::Limited(limit),
        }
        if let Some(limit) = member_context(resolver, site, node, name) {
            return Lookup::Limited(limit);
        }
        // A dependent call is bound at instantiation.
        if call && facts.in_template(pos) {
            return Lookup::Limited(Limit::UnsupportedForm);
        }
        let enumerator = site.tu.definite.iter().any(|(id, _)| {
            let file = resolver.file(site, *id);
            file.is_cpp() && file.decls.iter().any(|decl| decl.kind == SymbolKindV2::EnumVariant && decl.name == name)
        });
        if enumerator {
            return Lookup::Limited(Limit::UnsupportedForm);
        }
    }
    if let Some(limit) = resolver.preprocessor_limit(site, node, name) {
        return Lookup::Limited(limit);
    }
    let walk = walk(resolver, site, pos);
    let found = walk.path(&context(node, source), &path, any_kind, global, false, 0);
    match found {
        Err(limit) => Lookup::Limited(limit),
        Ok(None) => unbound(resolver, site, written, name, &path[0]),
        Ok(Some(found)) if call && !callable(&found.kinds, true) => Lookup::Limited(Limit::UnsupportedForm),
        Ok(Some(found)) => {
            if call && path.len() == 1 && has_arguments(node) && adl_candidates(resolver, site, name, &found) {
                return Lookup::Limited(Limit::AmbiguousBinding);
            }
            resolver.unique(site, found)
        }
    }
}

fn has_arguments(node: Node<'_>) -> bool {
    node.parent()
        .filter(|parent| parent.kind() == "call_expression")
        .and_then(|call| call.child_by_field_name("arguments"))
        .is_some_and(|arguments| arguments.named_child_count() > 0)
}

/// Whether argument-dependent lookup could add a namespace function of the
/// same name.
fn adl_candidates(resolver: &NativeResolver, site: &Site, name: &str, found: &Found) -> bool {
    let chosen = resolver.file(site, found.id).target(&found.decl);
    site.tu.definite.iter().any(|(id, _)| {
        let file = resolver.file(site, *id);
        file.is_cpp()
            && file.decls.iter().any(|decl| {
                decl.kind == SymbolKindV2::Function
                    && decl.scope == SymbolScope::Item
                    && decl.name == name
                    && decl.qualified.contains("::")
                    && file.target(decl) != chosen
            })
    })
}

/// The class a written type path names.
pub(crate) fn type_path(resolver: &NativeResolver, site: &Site, at: Node<'_>, path: &[String], global: bool) -> Res<Option<Found>> {
    let walk = walk(resolver, site, at.start_byte());
    let found = walk.path(&context(at, resolver.source(site)), path, type_kind, global, false, 0)?;
    if found.as_ref().is_some_and(|found| found.kinds.contains(&SymbolKindV2::TypeAlias)) {
        return Err(Limit::UnsupportedForm);
    }
    Ok(found)
}

/// The namespace-scope variable an unqualified receiver names.
pub(crate) fn value_path(resolver: &NativeResolver, site: &Site, node: Node<'_>, name: &str) -> Res<Option<Found>> {
    if node.kind() == "this" {
        return Err(Limit::UnwrittenReceiverType);
    }
    if let Some(limit) = member_context(resolver, site, node, name) {
        return Err(limit);
    }
    let walk = walk(resolver, site, node.start_byte());
    walk.path(&context(node, resolver.source(site)), &[name.to_string()], any_kind, false, false, 0)
}

/// The binding of a class's written base.
pub(crate) fn relation(resolver: &NativeResolver, site: &Site, record: &SymbolRecord, written: &str) -> Lookup {
    let start = record.source.declaration_span.start_byte as usize;
    let Some(node) = site.tree.root_node().descendant_for_byte_range(start, start) else {
        return Lookup::Limited(Limit::UnsupportedForm);
    };
    if written.contains('<') {
        return Lookup::Limited(Limit::UnsupportedForm);
    }
    let (path, global) = segments(written);
    match type_path(resolver, site, node, &path, global) {
        Err(limit) => Lookup::Limited(limit),
        Ok(None) => unbound(resolver, site, written, path.last().map_or(written, String::as_str), &path[0]),
        Ok(Some(found)) => resolver.unique(site, found),
    }
}
