//! Written reference forms at a use site, and member access from written
//! types: `self`, typed parameters and locals, struct literals, constructors
//! whose declared return type is the type itself, and declared field types.
//! A receiver whose type is not written is
//! [`ResolutionLimit::UnwrittenReceiverType`].

use tree_sitter::Node;

use super::facts::{self, ItemKind, TYPE, VALUE, text};
use super::lookup::{Cx, SiteScope};
use super::{Cand, Res, RustResolver, SiteSyntax};
use crate::file::extract::classify::text_span_for_node;
use crate::package::references::resolver::{Lookup, MemberSite, ResolutionLimit, UseSite};
use crate::shared::OccurrenceKind;

/// How a reference is written.
pub(super) enum Form<'t> {
    /// A path (one segment or more) whose last segment is in `ns`.
    /// `in_macro`: reconstructed from a macro's token tree.
    Path { segments: Vec<String>, ns: u8, in_macro: bool },
    /// `receiver.name(…)`.
    Method { receiver: Node<'t> },
    /// `self.name` inside a macro's token tree.
    SelfMember { call: bool },
    /// A macro invocation's name.
    Macro,
    Limit(ResolutionLimit),
}

fn is_in(node: Node<'_>, kinds: &[&str]) -> bool {
    let mut current = node.parent();
    while let Some(parent) = current {
        if kinds.contains(&parent.kind()) {
            return true;
        }
        current = parent.parent();
    }
    false
}

fn field_is(parent: Node<'_>, field: &str, node: Node<'_>) -> bool {
    parent.child_by_field_name(field).is_some_and(|child| child.id() == node.id())
}

/// The namespaces a path node's last segment is looked up in.
fn namespaces(path: Node<'_>) -> u8 {
    let Some(parent) = path.parent() else { return TYPE | VALUE };
    match parent.kind() {
        "scoped_identifier" | "scoped_type_identifier" if field_is(parent, "path", path) => TYPE,
        "call_expression" if field_is(parent, "function", path) => VALUE,
        "generic_function" => namespaces(parent),
        "struct_expression" | "struct_pattern" => TYPE,
        _ if matches!(path.kind(), "type_identifier" | "scoped_type_identifier") => TYPE,
        _ => TYPE | VALUE,
    }
}

/// The written form of the reference whose name token is `node`.
pub(super) fn written_form<'t>(node: Node<'t>, source: &str) -> Form<'t> {
    if is_in(node, &["attribute_item", "inner_attribute_item"]) {
        return Form::Limit(ResolutionLimit::UnsupportedForm);
    }
    let Some(parent) = node.parent() else { return Form::Limit(ResolutionLimit::UnsupportedForm) };
    if parent.kind() == "token_tree" {
        if is_in(node, &["macro_definition"]) {
            return Form::Limit(ResolutionLimit::UnsupportedForm);
        }
        return macro_form(node, parent, source);
    }
    let name = text(node, source).to_string();
    match parent.kind() {
        "macro_invocation" if field_is(parent, "macro", node) => Form::Macro,
        "scoped_identifier" | "scoped_type_identifier" if field_is(parent, "name", node) => {
            if is_in(node, &["use_declaration"]) {
                return Form::Limit(ResolutionLimit::UnsupportedForm);
            }
            let ns = namespaces(parent);
            Form::Path { segments: facts::path_segments(parent, source), ns, in_macro: false }
        }
        "field_expression" if field_is(parent, "field", node) => match parent.child_by_field_name("value") {
            Some(receiver) => Form::Method { receiver },
            None => Form::Limit(ResolutionLimit::UnsupportedForm),
        },
        _ => Form::Path { segments: vec![name], ns: namespaces(node), in_macro: false },
    }
}

/// A path written in a macro's token tree, read from the tokens around
/// `node` without expanding anything.
fn macro_form<'t>(node: Node<'t>, tree: Node<'t>, source: &str) -> Form<'t> {
    let mut cursor = tree.walk();
    let tokens: Vec<Node<'t>> = tree.children(&mut cursor).collect();
    let Some(at) = tokens.iter().position(|token| token.id() == node.id()) else {
        return Form::Limit(ResolutionLimit::UnsupportedForm);
    };
    let is_segment = |token: Node<'_>| matches!(token.kind(), "identifier" | "crate" | "self" | "super");
    let mut segments = vec![text(node, source).to_string()];
    let mut start = at;
    while start >= 2 && tokens[start - 1].kind() == "::" && is_segment(tokens[start - 2]) {
        segments.insert(0, text(tokens[start - 2], source).to_string());
        start -= 2;
    }
    if start >= 1 && tokens[start - 1].kind() == "::" {
        if start >= 2 && !matches!(tokens[start - 2].kind(), "," | "(" | "[" | "{" | ";" | "=") {
            return Form::Limit(ResolutionLimit::UnsupportedForm);
        }
        segments.insert(0, String::new());
    }
    let next = tokens.get(at + 1);
    let call = next.is_some_and(|token| token.kind() == "token_tree" && text(*token, source).starts_with('('));
    if start >= 1 && tokens[start - 1].kind() == "." {
        if segments.len() == 1 && start >= 2 && tokens[start - 2].kind() == "self" && (start < 3 || tokens[start - 3].kind() != ".") {
            return Form::SelfMember { call };
        }
        return Form::Limit(ResolutionLimit::UnwrittenReceiverType);
    }
    let ns = match next.map(|token| token.kind()) {
        Some("::") => TYPE,
        Some("!") => return Form::Macro,
        _ if call => VALUE,
        Some("token_tree") if next.is_some_and(|token| text(*token, source).starts_with('{')) => TYPE,
        _ => TYPE | VALUE,
    };
    Form::Path { segments, ns, in_macro: true }
}

/// Whether `pattern` binds `name`.
fn binds(pattern: Option<Node<'_>>, name: &str, source: &str) -> bool {
    let Some(pattern) = pattern else { return false };
    let mut stack = vec![pattern];
    while let Some(node) = stack.pop() {
        match node.kind() {
            // A guard or a macro in a pattern binds nothing.
            "token_tree" => {}
            "match_pattern" => stack.extend(node.named_child(0).filter(|first| {
                node.child_by_field_name("condition").is_none_or(|condition| condition.id() != first.id())
            })),
            "identifier" | "shorthand_field_identifier" if text(node, source) == name => {
                let qualified = node.parent().is_some_and(|parent| {
                    matches!(parent.kind(), "scoped_identifier" | "scoped_type_identifier")
                        || (matches!(parent.kind(), "struct_pattern" | "tuple_struct_pattern") && field_is(parent, "type", node))
                });
                if !qualified {
                    return true;
                }
            }
            _ => {
                let mut cursor = node.walk();
                stack.extend(node.named_children(&mut cursor));
            }
        }
    }
    false
}

/// The pattern-binding forms around a use that this module does not type.
fn untyped_binder(node: Node<'_>, name: &str, source: &str) -> bool {
    match node.kind() {
        "match_arm" | "for_expression" | "let_condition" => binds(node.child_by_field_name("pattern"), name, source),
        "closure_expression" => binds(node.child_by_field_name("parameters"), name, source),
        _ => false,
    }
}

/// Whether a local binding of `name` is in scope at `node`.
fn binds_local(node: Node<'_>, name: &str, source: &str) -> bool {
    let byte = node.start_byte();
    let mut current = node.parent();
    while let Some(scope) = current {
        match scope.kind() {
            "block" => {
                let mut cursor = scope.walk();
                let bound = scope.named_children(&mut cursor).take_while(|child| child.start_byte() < byte).any(|child| {
                    child.kind() == "let_declaration" && binds(child.child_by_field_name("pattern"), name, source)
                });
                if bound {
                    return true;
                }
            }
            "function_item" => return binds(scope.child_by_field_name("parameters"), name, source),
            "impl_item" | "trait_item" | "mod_item" | "source_file" => return false,
            _ if untyped_binder(scope, name, source) => return true,
            _ => {}
        }
        current = scope.parent();
    }
    false
}

/// The type parameters of the items enclosing `node`.
fn type_parameters_in_scope(node: Node<'_>, name: &str, source: &str) -> bool {
    let mut current = node.parent();
    while let Some(scope) = current {
        if let Some(list) = scope.child_by_field_name("type_parameters") {
            let mut cursor = list.walk();
            let declared = list.named_children(&mut cursor).any(|param| {
                param.kind() == "type_parameter"
                    && param.child_by_field_name("name").is_some_and(|param| text(param, source) == name)
            });
            if declared {
                return true;
            }
        }
        current = scope.parent();
    }
    false
}

fn compact(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

impl RustResolver {
    pub(super) fn resolve_form(
        &self,
        cx: &Cx<'_>,
        module: usize,
        syntax: &SiteSyntax,
        source: &str,
        node: Node<'_>,
        form: &Form<'_>,
    ) -> Lookup {
        let name = text(node, source);
        match form {
            Form::Limit(limit) => Lookup::Limited(*limit),
            Form::Macro if self.macros.contains(name) => Lookup::Limited(ResolutionLimit::UnsupportedForm),
            Form::Macro => Lookup::Missing,
            Form::Path { segments, ns, in_macro } => {
                if *in_macro && segments.len() == 1 && binds_local(node, name, source) {
                    return Lookup::Limited(ResolutionLimit::UnmodeledScopeRule);
                }
                let first = segments[0].as_str();
                if first != "Self" && type_parameters_in_scope(node, first, source) {
                    return Lookup::Limited(ResolutionLimit::UnsupportedForm);
                }
                if first == "Self" {
                    let owner = match self.self_type(cx, module, node, source) {
                        Ok(owner) => owner,
                        Err(limit) => return Lookup::Limited(limit),
                    };
                    let mut cands = vec![Cand::of(owner, TYPE)];
                    for segment in &segments[1..] {
                        cands = self.step(cx, module, cands, segment, 0);
                    }
                    return self.conclude(cands);
                }
                let site = SiteScope { facts: &syntax.facts, byte: node.start_byte() as u32 };
                self.conclude(self.resolve_path(cx, module, segments, *ns, Some(&site), 0))
            }
            Form::Method { receiver } => match self.receiver_type(cx, module, *receiver, source) {
                Ok(owner) => self.conclude(self.type_members(&owner, name, false)),
                Err(limit) => Lookup::Limited(limit),
            },
            Form::SelfMember { call } => match self.self_type(cx, module, node, source) {
                Ok(owner) if *call => self.conclude(self.type_members(&owner, name, false)),
                Ok(owner) => self.field_lookup(&owner, name),
                Err(limit) => Lookup::Limited(limit),
            },
        }
    }

    /// The type `Self` names at `node`: the enclosing `impl` block's self
    /// type, or the enclosing trait.
    fn self_type(&self, cx: &Cx<'_>, module: usize, node: Node<'_>, source: &str) -> Result<Res, ResolutionLimit> {
        let mut current = node.parent();
        while let Some(scope) = current {
            let path = match scope.kind() {
                "impl_item" => scope.child_by_field_name("type").and_then(|ty| facts::type_path(ty, source)),
                "trait_item" => scope.child_by_field_name("name").map(|name| vec![text(name, source).to_string()]),
                "function_item" | "closure_expression" | "block" | "declaration_list" => {
                    current = scope.parent();
                    continue;
                }
                _ if scope.parent().is_none() || scope.kind() == "mod_item" => break,
                _ => {
                    current = scope.parent();
                    continue;
                }
            };
            let Some(path) = path else { return Err(ResolutionLimit::UnsupportedForm) };
            return self.type_of_path(cx, module, &path, Some(scope.start_byte() as u32));
        }
        Err(ResolutionLimit::UnsupportedForm)
    }

    /// The package type (or something outside the package) `path` names;
    /// `at`, for a type written at the use site, adds that position's block
    /// scope.
    fn type_of_path(&self, cx: &Cx<'_>, module: usize, path: &[String], at: Option<u32>) -> Result<Res, ResolutionLimit> {
        let scope = at.and_then(|byte| cx.site.map(|facts| SiteScope { facts, byte }));
        let cands = self.resolve_path(cx, module, path, TYPE, scope.as_ref(), 0);
        if let Some(limit) = cands.iter().find_map(|cand| match cand.res {
            Res::Limit(limit) => Some(limit),
            _ => None,
        }) {
            return Err(limit);
        }
        match self.single(&cands) {
            Some(res @ Res::Item { file, local, index, .. }) if self.item(file, local, index).kind.is_type() => Ok(res),
            Some(res @ (Res::Variant { .. } | Res::Extern)) => Ok(res),
            Some(_) => Err(ResolutionLimit::UnsupportedForm),
            None if cands.is_empty() => Ok(Res::Extern),
            None => Err(ResolutionLimit::AmbiguousBinding),
        }
    }

    /// The type a written type names, through `&`, `&mut` and a standard
    /// `Box`, `Rc` or `Arc` no package binding shadows.
    fn type_of_text(
        &self,
        cx: &Cx<'_>,
        module: usize,
        written: &str,
        at: Option<u32>,
        self_type: &dyn Fn() -> Result<Res, ResolutionLimit>,
    ) -> Result<Res, ResolutionLimit> {
        let mut rest = written.trim();
        while let Some(after) = rest.strip_prefix('&') {
            rest = after.trim_start();
            if rest.starts_with('\'') {
                rest = rest.split_once(char::is_whitespace).map_or("", |(_, after)| after).trim_start();
            }
            if let Some(after) = rest.strip_prefix("mut ") {
                rest = after.trim_start();
            }
        }
        let (base, arguments) = match rest.find('<') {
            Some(open) if rest.ends_with('>') => (&rest[..open], Some(&rest[open + 1..rest.len() - 1])),
            Some(_) => return Err(ResolutionLimit::UnsupportedForm),
            None => (rest, None),
        };
        let segments: Vec<String> = base.split("::").map(|segment| segment.trim().to_string()).collect();
        if !segments.iter().enumerate().all(|(at, segment)| facts::is_identifier(segment) || (at == 0 && segment.is_empty())) {
            return Err(ResolutionLimit::UnsupportedForm);
        }
        if segments == ["Self"] {
            return self_type();
        }
        let wrapper = segments.last().is_some_and(|last| matches!(last.as_str(), "Box" | "Rc" | "Arc"));
        if wrapper && let Some(inner) = arguments.filter(|inner| !inner.contains(',')) {
            let scope = at.and_then(|byte| cx.site.map(|facts| SiteScope { facts, byte }));
            return match self.conclude(self.resolve_path(cx, module, &segments, TYPE, scope.as_ref(), 0)) {
                Lookup::Missing => self.type_of_text(cx, module, inner, at, self_type),
                Lookup::Limited(limit) => Err(limit),
                Lookup::Unique { .. } => self.type_of_path(cx, module, &segments, at),
            };
        }
        self.type_of_path(cx, module, &segments, at)
    }

    /// The written type of the value `expr`.
    fn receiver_type(&self, cx: &Cx<'_>, module: usize, expr: Node<'_>, source: &str) -> Result<Res, ResolutionLimit> {
        match expr.kind() {
            "self" => self.self_type(cx, module, expr, source),
            "identifier" => self.binding_type(cx, module, expr, source),
            "field_expression" => {
                let base = self.receiver_type(cx, module, expr.child_by_field_name("value").ok_or(ResolutionLimit::UnsupportedForm)?, source)?;
                let field = expr.child_by_field_name("field").map(|field| text(field, source)).unwrap_or_default();
                let Res::Item { file, local, index, module: owner_module } = base else {
                    return Err(ResolutionLimit::UnwrittenReceiverType);
                };
                let item = self.item(file, local, index);
                let Some(written) = item
                    .members
                    .iter()
                    .find(|member| member.kind == facts::MemberKind::Field && member.name == field)
                    .and_then(|member| member.type_text.clone())
                else {
                    return Err(ResolutionLimit::UnwrittenReceiverType);
                };
                let owner = base.clone();
                self.type_of_text(cx, owner_module, &written, None, &|| Ok(owner.clone()))
            }
            "parenthesized_expression" | "reference_expression" | "unary_expression" => {
                let inner = expr.child_by_field_name("value").or_else(|| expr.named_child((expr.named_child_count() as u32).saturating_sub(1)));
                match inner {
                    Some(inner) if expr.kind() != "unary_expression" || text(expr, source).starts_with('*') => {
                        self.receiver_type(cx, module, inner, source)
                    }
                    _ => Err(ResolutionLimit::UnwrittenReceiverType),
                }
            }
            _ => Err(ResolutionLimit::UnwrittenReceiverType),
        }
    }

    /// The written type of the local or parameter `ident` refers to.
    fn binding_type(&self, cx: &Cx<'_>, module: usize, ident: Node<'_>, source: &str) -> Result<Res, ResolutionLimit> {
        let name = text(ident, source);
        let byte = ident.start_byte();
        let self_type = || self.self_type(cx, module, ident, source);
        let mut current = ident.parent();
        while let Some(scope) = current {
            match scope.kind() {
                "block" => {
                    let mut cursor = scope.walk();
                    let declaration = scope
                        .named_children(&mut cursor)
                        .take_while(|child| child.start_byte() < byte)
                        .filter(|child| child.kind() == "let_declaration" && binds(child.child_by_field_name("pattern"), name, source))
                        .last();
                    if let Some(declaration) = declaration {
                        return self.let_type(cx, module, declaration, source, &self_type);
                    }
                }
                "function_item" => {
                    let Some(parameters) = scope.child_by_field_name("parameters") else { break };
                    let mut cursor = parameters.walk();
                    for parameter in parameters.named_children(&mut cursor) {
                        let pattern = parameter.child_by_field_name("pattern");
                        if pattern.is_some_and(|pattern| pattern.kind() == "identifier" && text(pattern, source) == name) {
                            let written = parameter.child_by_field_name("type").map(|ty| text(ty, source)).unwrap_or_default();
                            return self.type_of_text(cx, module, written, Some(parameter.start_byte() as u32), &self_type);
                        }
                        if binds(pattern, name, source) {
                            return Err(ResolutionLimit::UnwrittenReceiverType);
                        }
                    }
                    break;
                }
                "impl_item" | "trait_item" | "mod_item" | "source_file" => break,
                _ if untyped_binder(scope, name, source) => return Err(ResolutionLimit::UnwrittenReceiverType),
                _ => {}
            }
            current = scope.parent();
        }
        Err(ResolutionLimit::UnwrittenReceiverType)
    }

    /// The type a `let` declares: its written type, a struct literal's type,
    /// or `T::f(…)` whose declared return type is `Self` or `T`.
    fn let_type(
        &self,
        cx: &Cx<'_>,
        module: usize,
        declaration: Node<'_>,
        source: &str,
        self_type: &dyn Fn() -> Result<Res, ResolutionLimit>,
    ) -> Result<Res, ResolutionLimit> {
        if declaration.child_by_field_name("pattern").is_none_or(|pattern| pattern.kind() != "identifier") {
            return Err(ResolutionLimit::UnwrittenReceiverType);
        }
        if let Some(ty) = declaration.child_by_field_name("type") {
            return self.type_of_text(cx, module, text(ty, source), Some(declaration.start_byte() as u32), self_type);
        }
        let Some(value) = declaration.child_by_field_name("value") else { return Err(ResolutionLimit::UnwrittenReceiverType) };
        match value.kind() {
            "struct_expression" => {
                let path = value.child_by_field_name("name").map(|name| facts::path_segments(name, source)).unwrap_or_default();
                if path == ["Self"] {
                    return self_type();
                }
                self.type_of_path(cx, module, &path, Some(value.start_byte() as u32))
            }
            "call_expression" => {
                let Some(function) = value.child_by_field_name("function") else { return Err(ResolutionLimit::UnwrittenReceiverType) };
                if !matches!(function.kind(), "scoped_identifier" | "generic_function") {
                    return Err(ResolutionLimit::UnwrittenReceiverType);
                }
                let path = facts::path_segments(function, source);
                let Some((_, qualifier)) = path.split_last().filter(|(_, qualifier)| !qualifier.is_empty()) else {
                    return Err(ResolutionLimit::UnwrittenReceiverType);
                };
                // A qualifier that is not a type makes this an ordinary call.
                let owner = if qualifier == ["Self"] { self_type() } else { self.type_of_path(cx, module, qualifier, Some(value.start_byte() as u32)) }
                    .map_err(|_| ResolutionLimit::UnwrittenReceiverType)?;
                let Res::Item { file, local, index, .. } = owner else { return Err(ResolutionLimit::UnwrittenReceiverType) };
                let owner_name = self.item(file, local, index).name.clone();
                let constructor = self.type_members(&owner, path.last().map(String::as_str).unwrap_or_default(), false);
                match self.single(&constructor) {
                    Some(Res::Assoc { return_type: Some(returned), .. }) => {
                        let returned = returned.split('<').next().unwrap_or_default().trim();
                        if returned == "Self" || returned == owner_name {
                            Ok(owner)
                        } else {
                            Err(ResolutionLimit::UnwrittenReceiverType)
                        }
                    }
                    _ => Err(ResolutionLimit::UnwrittenReceiverType),
                }
            }
            _ => Err(ResolutionLimit::UnwrittenReceiverType),
        }
    }

    /// The field `name` of the type `owner`.
    fn field_lookup(&self, owner: &Res, name: &str) -> Lookup {
        match owner {
            Res::Extern => Lookup::Missing,
            Res::Item { file, local, index, .. }
                if !matches!(self.item(*file, *local, *index).kind, ItemKind::Struct | ItemKind::Union) =>
            {
                Lookup::Limited(ResolutionLimit::UnsupportedForm)
            }
            _ => {
                let fields: Vec<Cand> =
                    self.type_members(owner, name, true).into_iter().filter(|cand| matches!(cand.res, Res::Field { .. } | Res::Limit(_))).collect();
                if fields.is_empty() && self.derefs(owner) {
                    return Lookup::Limited(ResolutionLimit::UnsupportedForm);
                }
                self.conclude(fields)
            }
        }
    }

    /// Field reads and writes, struct-literal fields and struct-pattern
    /// fields of `syntax`, each with its lookup.
    pub(super) fn member_sites_of(
        &self,
        file: Option<usize>,
        site: Option<&UseSite<'_>>,
        syntax: &SiteSyntax,
        source: &str,
    ) -> Vec<MemberSite> {
        let mut sites = Vec::new();
        let cx = match (file, site) {
            (Some(file), Some(site)) => self.site_cx(file, site, &syntax.facts),
            _ => Cx::default(),
        };
        let lookup_at = |byte: usize, at: &dyn Fn(usize) -> Lookup| -> Lookup {
            match file {
                Some(file) => self.across(file, &syntax.facts, byte as u32, at),
                None => Lookup::Limited(ResolutionLimit::ModuleNotInTree),
            }
        };
        let mut stack = vec![syntax.tree.root_node()];
        while let Some(node) = stack.pop() {
            match node.kind() {
                "token_tree" | "attribute_item" | "inner_attribute_item" | "macro_definition" => continue,
                "field_expression" => {
                    let is_call = node
                        .parent()
                        .is_some_and(|parent| parent.kind() == "call_expression" && field_is(parent, "function", node));
                    if let (false, Some(field), Some(value)) =
                        (is_call, node.child_by_field_name("field").filter(|field| field.kind() == "field_identifier"), node.child_by_field_name("value"))
                    {
                        let name = text(field, source).to_string();
                        let lookup = lookup_at(node.start_byte(), &|module| match self.receiver_type(&cx, module, value, source) {
                            Ok(owner) => self.field_lookup(&owner, &name),
                            Err(limit) => Lookup::Limited(limit),
                        });
                        sites.push(MemberSite {
                            span: text_span_for_node(field),
                            written: compact(text(node, source)),
                            name,
                            kind: OccurrenceKind::Usage,
                            lookup,
                        });
                    }
                }
                "struct_expression" | "struct_pattern" => {
                    let type_field = if node.kind() == "struct_expression" { "name" } else { "type" };
                    if let Some(type_node) = node.child_by_field_name(type_field) {
                        let path = facts::path_segments(type_node, source);
                        let owner_at = |module: usize| -> Result<Res, ResolutionLimit> {
                            if path == ["Self"] {
                                self.self_type(&cx, module, node, source)
                            } else {
                                self.type_of_path(&cx, module, &path, Some(node.start_byte() as u32))
                            }
                        };
                        let written_type = compact(text(type_node, source));
                        for field in struct_fields(node) {
                            let name = text(field, source).to_string();
                            let lookup = lookup_at(node.start_byte(), &|module| match owner_at(module) {
                                Ok(owner) => self.field_lookup(&owner, &name),
                                Err(limit) => Lookup::Limited(limit),
                            });
                            sites.push(MemberSite {
                                span: text_span_for_node(field),
                                written: format!("{written_type} {{ {name}"),
                                name,
                                kind: OccurrenceKind::Usage,
                                lookup,
                            });
                        }
                    }
                }
                _ => {}
            }
            let mut cursor = node.walk();
            stack.extend(node.named_children(&mut cursor));
        }
        sites.sort_by_key(|site| site.span.start_byte);
        sites
    }
}

/// The field name tokens of a struct literal or struct pattern.
fn struct_fields(node: Node<'_>) -> Vec<Node<'_>> {
    let mut fields = Vec::new();
    let container = if node.kind() == "struct_expression" { node.child_by_field_name("body") } else { Some(node) };
    let Some(container) = container else { return fields };
    let mut cursor = container.walk();
    for child in container.named_children(&mut cursor) {
        let name = match child.kind() {
            "field_initializer" => child.child_by_field_name("field"),
            "field_pattern" => child.child_by_field_name("name"),
            "shorthand_field_initializer" => {
                let mut inner = child.walk();
                child.named_children(&mut inner).find(|part| part.kind() == "identifier")
            }
            _ => None,
        };
        fields.extend(name.filter(|name| name.kind() != "integer_literal"));
    }
    fields
}
