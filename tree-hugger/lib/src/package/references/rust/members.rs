//! Written reference forms at a use site, and member access from written
//! types: `self`, typed parameters and locals, struct literals, constructors
//! whose declared return type is the type itself, and declared field types.
//! A receiver whose type is not written is
//! [`ResolutionLimit::UnwrittenReceiverType`].

use tree_sitter::Node;

use super::facts::{self, ItemKind, TYPE, VALUE, text};
use super::lookup::{Cx, SiteScope};
use super::{Cand, Res, RustResolver, SiteSyntax};
use crate::analysis::field_uses::rust_field_site;
use crate::analysis::scope::{Boundary, rust as lexical};
use crate::package::references::resolver::{Lookup, ResolutionLimit, UseSite};
use crate::shared::FieldAccess;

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
        _ if path.kind() == "identifier" => VALUE,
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
    let mut bound = false;
    lexical::pattern_names(pattern, &mut |node, _| bound |= facts::name_key(text(node, source)) == name);
    bound
}

/// A visible pattern binding whose receiver type is unwritten.
fn untyped_binder(scope: Node<'_>, byte: usize, name: &str, source: &str) -> bool {
    let binds_pattern = |node: Node<'_>| binds(node.child_by_field_name("pattern"), name, source);
    match scope.kind() {
        "match_arm" => scope.child_by_field_name("pattern").and_then(|pattern| pattern.named_child(0))
            .is_some_and(|pattern| binds(Some(pattern), name, source)),
        "for_expression" => byte >= lexical::for_visible_from(scope) && binds_pattern(scope),
        "if_expression" | "while_expression" => scope.child_by_field_name("condition").is_some_and(|condition| {
            let visible = |binding: Node<'_>| {
                binding.kind() == "let_condition" && binding.end_byte() <= byte
                    && lexical::conditional_end(binding).is_none_or(|end| byte < end)
                    && binds_pattern(binding)
            };
            if condition.kind() == "let_chain" {
                let mut cursor = condition.walk();
                condition.named_children(&mut cursor).any(visible)
            } else {
                visible(condition)
            }
        }),
        _ => false,
    }
}

fn parameter_binds(parameter: Node<'_>, name: &str, source: &str) -> bool {
    let pattern = if parameter.kind() == "parameter" { parameter.child_by_field_name("pattern") } else { Some(parameter) };
    binds(pattern, name, source)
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
                    child.kind() == "let_declaration" && child.end_byte() <= byte
                        && binds(child.child_by_field_name("pattern"), name, source)
                });
                if bound {
                    return true;
                }
            }
            "function_item" | "closure_expression" => {
                if let Some(parameters) = scope.child_by_field_name("parameters")
                    && scope.child_by_field_name("body").is_some_and(|body| body.start_byte() <= byte)
                {
                    let mut cursor = parameters.walk();
                    if parameters.named_children(&mut cursor).any(|parameter| parameter_binds(parameter, name, source)) {
                        return true;
                    }
                }
                if scope.kind() == "function_item" {
                    return false;
                }
            }
            _ if lexical::boundary(scope) != Boundary::None => return false,
            _ if untyped_binder(scope, byte, name, source) => return true,
            _ => {}
        }
        current = scope.parent();
    }
    false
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
        let name = facts::name_key(text(node, source));
        let name = name.as_ref();
        match form {
            Form::Limit(limit) => Lookup::Limited(*limit),
            Form::Macro if self.macros.contains(name) => Lookup::Limited(ResolutionLimit::UnsupportedForm),
            Form::Macro => Lookup::Missing,
            Form::Path { segments, ns, in_macro } => {
                if *in_macro && segments.len() == 1 && binds_local(node, name, source) {
                    return Lookup::Limited(ResolutionLimit::UnmodeledScopeRule);
                }
                let first = segments[0].as_str();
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
                "trait_item" => scope.child_by_field_name("name").map(|name| vec!["self".to_string(), text(name, source).to_string()]),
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

    /// The package type (or something outside the package) `path` names.
    fn type_of_path(&self, cx: &Cx<'_>, module: usize, path: &[String], at: Option<u32>) -> Result<Res, ResolutionLimit> {
        let site = at.and_then(|byte| cx.site.map(|facts| SiteScope { facts, byte }));
        let cands = self.resolve_path(cx, module, path, TYPE, site.as_ref(), 0);
        match self.binding(&cands)?.map(|candidate| &candidate.res) {
            Some(res @ Res::Item { file, local, index, .. }) if self.item(*file, *local, *index).kind.is_type() => Ok(res.clone()),
            Some(res @ (Res::Variant { .. } | Res::Extern)) => Ok(res.clone()),
            Some(_) => Err(ResolutionLimit::UnsupportedForm),
            None => Ok(Res::Extern),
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
        let wrapper = segments.last().is_some_and(|last| matches!(facts::name_key(last).as_ref(), "Box" | "Rc" | "Arc"));
        if wrapper && let Some(inner) = arguments.filter(|inner| !inner.contains(',')) {
            let site = at.and_then(|byte| cx.site.map(|facts| SiteScope { facts, byte }));
            return match self.conclude(self.resolve_path(cx, module, &segments, TYPE, site.as_ref(), 0)) {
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
                let field = expr.child_by_field_name("field").map(|field| facts::name_key(text(field, source))).unwrap_or_default();
                let Res::Item { file, local, index, module: owner_module } = base else {
                    return Err(ResolutionLimit::UnwrittenReceiverType);
                };
                let item = self.item(file, local, index);
                let mut candidates = item.members.iter().filter(|member| member.kind == facts::MemberKind::Field && member.name == field);
                let first = candidates.next().ok_or(ResolutionLimit::UnwrittenReceiverType)?;
                // A historical use carries today's imports, while the
                // field declaration and its imports belong to the base.
                let mut cx = Cx::new(None, Some(&self.memo));
                cx.site = Some(&self.facts[file]);
                let member_type = |member: &facts::Member| {
                    let written = member.type_text.as_deref().ok_or(ResolutionLimit::UnwrittenReceiverType)?;
                    self.type_of_text(&cx, owner_module, written, Some(member.name_start), &|| Ok(base.clone()))
                };
                let first_type = member_type(first);
                if (first.cfg || candidates.clone().any(|member| member.cfg))
                    && candidates.any(|candidate| member_type(candidate) != first_type)
                {
                    return Err(ResolutionLimit::ConditionalDeclaration);
                }
                first_type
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
        let name = facts::name_key(text(ident, source));
        let name = name.as_ref();
        let byte = ident.start_byte();
        let self_type = || self.self_type(cx, module, ident, source);
        let mut gated = None;
        let mut current = ident.parent();
        while let Some(scope) = current {
            match scope.kind() {
                "block" => {
                    let mut cursor = scope.walk();
                    let declarations: Vec<_> = scope
                        .named_children(&mut cursor)
                        .take_while(|child| child.start_byte() < byte)
                        .filter(|child| child.kind() == "let_declaration" && child.end_byte() <= byte
                            && binds(child.child_by_field_name("pattern"), name, source))
                        .collect();
                    for declaration in declarations.into_iter().rev() {
                        let ty = self.let_type(cx, module, declaration, source, &self_type);
                        if gated.as_ref().is_some_and(|alternative| alternative != &ty) {
                            return Err(ResolutionLimit::ConditionalDeclaration);
                        }
                        if !facts::is_conditional(declaration, source) {
                            return ty;
                        }
                        gated = Some(ty);
                    }
                }
                "function_item" | "closure_expression" => {
                    let Some(parameters) = scope.child_by_field_name("parameters") else { break };
                    let mut cursor = parameters.walk();
                    let candidates: Vec<_> = parameters.named_children(&mut cursor)
                        .filter(|&parameter| parameter_binds(parameter, name, source))
                        .collect();
                    if let Some((&first, alternatives)) = candidates.split_first() {
                        let parameter_type = |parameter: Node<'_>| {
                            let pattern = parameter.child_by_field_name("pattern");
                            if pattern.is_none_or(|pattern| pattern.kind() != "identifier") {
                                return Err(ResolutionLimit::UnwrittenReceiverType);
                            }
                            let written = parameter.child_by_field_name("type").map(|ty| text(ty, source)).unwrap_or_default();
                            self.type_of_text(cx, module, written, Some(parameter.start_byte() as u32), &self_type)
                        };
                        let first_type = parameter_type(first);
                        if gated.as_ref().is_some_and(|alternative| alternative != &first_type)
                            || ((facts::is_conditional(first, source) || alternatives.iter().any(|&parameter| facts::is_conditional(parameter, source)))
                                && alternatives.iter().any(|&parameter| parameter_type(parameter) != first_type))
                        {
                            return Err(ResolutionLimit::ConditionalDeclaration);
                        }
                        return first_type;
                    }
                    if scope.kind() == "function_item" {
                        break;
                    }
                }
                _ if lexical::boundary(scope) != Boundary::None => break,
                _ if untyped_binder(scope, byte, name, source) => {
                    return Err(if gated.is_some() {
                        ResolutionLimit::ConditionalDeclaration
                    } else {
                        ResolutionLimit::UnwrittenReceiverType
                    });
                }
                _ => {}
            }
            current = scope.parent();
        }
        gated.unwrap_or(Err(ResolutionLimit::UnwrittenReceiverType))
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
            return self.type_of_text(cx, module, text(ty, source), Some(ty.start_byte() as u32), self_type);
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
                let owner = if qualifier == ["Self"] { self_type() } else { self.type_of_path(cx, module, qualifier, Some(function.start_byte() as u32)) }
                    .map_err(|limit| match limit {
                        ResolutionLimit::ConditionalDeclaration => limit,
                        _ => ResolutionLimit::UnwrittenReceiverType,
                    })?;
                if !matches!(owner, Res::Item { .. }) {
                    return Err(ResolutionLimit::UnwrittenReceiverType);
                }
                let constructor = self.type_members(&owner, path.last().map(String::as_str).unwrap_or_default(), false);
                match self.binding(&constructor) {
                    Ok(Some(Cand { res: Res::Assoc { file, name_start, return_type: Some(returned) }, .. })) => {
                        let returned = returned.split('<').next().unwrap_or_default().trim();
                        if returned == "Self" || self.names_type_at(*file, *name_start, returned, &owner)? {
                            Ok(owner)
                        } else {
                            Err(ResolutionLimit::UnwrittenReceiverType)
                        }
                    }
                    Err(ResolutionLimit::ConditionalDeclaration) => Err(ResolutionLimit::ConditionalDeclaration),
                    _ => Err(ResolutionLimit::UnwrittenReceiverType),
                }
            }
            _ => Err(ResolutionLimit::UnwrittenReceiverType),
        }
    }

    /// Whether the type `written` at byte `at` of input `file` (a
    /// constructor's return type) is the declaration `owner`: resolved from
    /// where it is written, so `-> Kid` in an impl of `other::Kid` written
    /// beside another `Kid` names that other type.
    fn names_type_at(&self, file: usize, at: u32, written: &str, owner: &Res) -> Result<bool, ResolutionLimit> {
        let segments: Vec<String> = written.split("::").map(|segment| segment.trim().to_string()).collect();
        if !segments.iter().all(|segment| facts::is_identifier(segment)) {
            return Ok(false);
        }
        let facts = &self.facts[file];
        let site = SiteScope { facts, byte: at };
        let cx = Cx::new(None, Some(&self.memo));
        let found = self.across(file, facts, at, |module| self.conclude(self.resolve_path(&cx, module, &segments, TYPE, Some(&site), 0)));
        match found {
            Lookup::Limited(ResolutionLimit::ConditionalDeclaration) => Err(ResolutionLimit::ConditionalDeclaration),
            Lookup::Unique { target, .. } => Ok(self.target(owner).as_ref() == Some(&target)),
            _ => Ok(false),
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

    /// The field a field-use occurrence's name token `node` names, from
    /// the receiver's written type or the struct path written before it.
    pub(super) fn resolve_field(&self, file: usize, site: &UseSite<'_>, syntax: &SiteSyntax, source: &str, node: Node<'_>) -> Lookup {
        let Some(field) = rust_field_site(node) else { return Lookup::Limited(ResolutionLimit::UnsupportedForm) };
        let cx = self.site_cx(file, site, &syntax.facts);
        let name = text(node, source);
        let holder = field.holder;
        self.across(file, &syntax.facts, holder.start_byte() as u32, |module| {
            let owner = match field.access {
                FieldAccess::Read | FieldAccess::Write => self.receiver_type(&cx, module, field.receiver, source),
                FieldAccess::Initializer | FieldAccess::Pattern => {
                    let path = facts::path_segments(field.receiver, source);
                    if path == ["Self"] {
                        self.self_type(&cx, module, holder, source)
                    } else {
                        self.type_of_path(&cx, module, &path, Some(holder.start_byte() as u32))
                    }
                }
            };
            match owner {
                Ok(owner) => self.field_lookup(&owner, name),
                Err(limit) => Lookup::Limited(limit),
            }
        })
    }
}
