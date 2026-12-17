//! Written reference forms at a use site, and member access from written
//! types: `self`, typed parameters and locals, struct literals, constructors
//! whose declared return type is the type itself, and declared field types.
//! A receiver whose type is not written is
//! [`ResolutionLimit::UnwrittenReceiverType`].

use tree_sitter::Node;

use super::facts::{self, ItemKind, MethodReceiver, TYPE, VALUE, text};
use super::generics::{Argument, arguments_node, split_arguments};
use super::lookup::{Cx, SiteScope, blanket_conversion_trait, standard_trait_method};
use super::{Cand, MemberLookup, Res, RustResolver, SelectedMember, SiteSyntax, StandardPointer, StandardReceiver};
use crate::analysis::field_uses::rust_field_site;
use crate::analysis::rust_macro;
use crate::analysis::scope::{Boundary, rust as lexical};
use crate::file::extract::{next_syntax_sibling, prev_syntax_sibling};
use crate::package::references::resolver::{Lookup, ResolutionLimit, UseSite};
use crate::shared::FieldAccess;

/// How a reference is written.
pub(super) enum Form<'t> {
    /// A path (one segment or more) whose last segment is in `ns`.
    /// `in_macro`: reconstructed from a macro's token tree.
    Path { segments: Vec<String>, qualifier: Option<Node<'t>>, ns: u8, in_macro: bool },
    /// A bare pattern name can match a value item or introduce a binding.
    Pattern,
    /// `receiver.name(…)`.
    Method { receiver: Node<'t> },
    /// `self.name` inside a macro's token tree.
    SelfMember { call: bool },
    /// A macro invocation's name.
    Macro,
    Limit(ResolutionLimit),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layer {
    Shared,
    Mutable,
    Raw,
    Standard(StandardPointer),
}

enum TypeText<'s> {
    Type(&'s str),
    Expression(&'s str),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Receiver {
    owner: Res,
    arguments: Vec<Argument>,
    /// Innermost to outermost, so an explicit `*` removes exactly one layer.
    layers: Vec<Layer>,
}

impl Receiver {
    fn named(owner: Res) -> Self {
        Self { owner, arguments: Vec::new(), layers: Vec::new() }
    }

    fn instantiated(&self) -> (&Res, &[Argument]) {
        (&self.owner, &self.arguments)
    }

    fn nominal(&self) -> Self {
        Self { owner: self.owner.clone(), arguments: self.arguments.clone(), layers: Vec::new() }
    }

    fn with(mut self, layer: Layer) -> Self {
        self.layers.push(layer);
        self
    }

    /// The receiver's candidate order before any custom dereference.
    fn nominal_rank(&self, style: &MethodReceiver) -> Option<usize> {
        Self::rank(&self.layers, style)
    }

    fn rank(outer: &[Layer], style: &MethodReceiver) -> Option<usize> {
        let depth = outer.len();
        match style {
            MethodReceiver::Value => Some(3 * depth),
            MethodReceiver::Shared if outer.first() == Some(&Layer::Shared) => Some(3 * (depth - 1)),
            MethodReceiver::Shared => Some(3 * depth + 1),
            MethodReceiver::Mutable if outer.first() == Some(&Layer::Mutable) => Some(3 * (depth - 1)),
            MethodReceiver::Mutable => Some(3 * depth + 2),
            MethodReceiver::Explicit(_) => None,
        }
    }

    fn standard_wrapper_precedes(&self, trait_name: &str, style: &MethodReceiver, earlier: impl Fn(usize) -> bool) -> bool {
        // Each library impl requires the immediate inner type to implement
        // the trait. Dereferencing a non-implementing layer can still reach
        // any implementing layer already encountered.
        self.layers.iter().take_while(|&&layer| match trait_name {
            "Iterator" | "DoubleEndedIterator" | "ExactSizeIterator" => {
                matches!(layer, Layer::Mutable | Layer::Standard(StandardPointer::Box))
            }
            "Ord" => matches!(layer, Layer::Shared | Layer::Mutable
                | Layer::Standard(StandardPointer::Box | StandardPointer::Rc | StandardPointer::Arc)),
            _ => false,
        }).enumerate().any(|(index, _)| Self::rank(&self.layers[index + 1..], style).is_some_and(&earlier))
    }

    fn direct(&self) -> Result<&Res, ResolutionLimit> {
        if self.layers.is_empty() { Ok(&self.owner) } else { Err(ResolutionLimit::UnsupportedForm) }
    }

    fn field_owner(&self) -> Result<&Res, ResolutionLimit> {
        if self.layers.contains(&Layer::Raw) {
            Err(ResolutionLimit::UnsupportedForm)
        } else if matches!(self.owner, Res::Extern(_) | Res::StandardTrait(_) | Res::StandardVariant) {
            Err(ResolutionLimit::OutsideScope)
        } else {
            Ok(&self.owner)
        }
    }
}

fn written_layer(written: &str) -> Option<(&str, Layer)> {
    fn keyword<'a>(text: &'a str, word: &str) -> Option<&'a str> {
        text.strip_prefix(word).filter(|after| after.starts_with(char::is_whitespace))
    }
    if let Some(after) = written.strip_prefix('&') {
        let mut inner = after.trim_start();
        if let Some(lifetime) = inner.strip_prefix('\'') {
            let end = lifetime.find(|ch: char| !ch.is_alphanumeric() && ch != '_').unwrap_or(lifetime.len());
            inner = lifetime[end..].trim_start();
        }
        return Some(match keyword(inner, "mut") {
            Some(after) => (after.trim_start(), Layer::Mutable),
            None => (inner, Layer::Shared),
        });
    }
    let after = written.strip_prefix('*')?.trim_start();
    keyword(after, "const").or_else(|| keyword(after, "mut")).map(|inner| (inner.trim_start(), Layer::Raw))
}

/// Earlier built-in receiver methods and blanket trait methods. Defaults
/// supplied by a standard trait impl are handled from the impl's identity.
fn built_in_method(layer: Layer, name: &str) -> bool {
    if matches!(name, "borrow" | "borrow_mut" | "to_owned" | "clone_into" | "to_string"
        | "as_ref" | "as_mut" | "deref" | "deref_mut" | "drop" | "type_id"
        | "eq" | "ne" | "cmp" | "partial_cmp" | "lt" | "le" | "gt" | "ge" | "hash" | "fmt")
    {
        return true;
    }
    match layer {
        Layer::Shared | Layer::Standard(_) if matches!(name, "clone" | "clone_from") => true,
        Layer::Standard(_) => matches!(name, "assume_init" | "downcast" | "downcast_unchecked" | "into_array"
            | "as_fd" | "as_raw_fd" | "as_handle" | "as_raw_handle" | "as_socket" | "as_raw_socket"),
        _ => false,
    }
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
        return macro_form(node, source);
    }
    let name = text(node, source).to_string();
    match parent.kind() {
        "macro_invocation" if field_is(parent, "macro", node) => Form::Macro,
        "scoped_identifier" | "scoped_type_identifier" if field_is(parent, "name", node) => {
            if is_in(node, &["use_declaration"]) {
                return Form::Limit(ResolutionLimit::UnsupportedForm);
            }
            let ns = namespaces(parent);
            Form::Path { segments: facts::path_segments(parent, source), qualifier: parent.child_by_field_name("path"), ns, in_macro: false }
        }
        "field_expression" if field_is(parent, "field", node) => match parent.child_by_field_name("value") {
            Some(receiver) => Form::Method { receiver },
            None => Form::Limit(ResolutionLimit::UnsupportedForm),
        },
        _ if matches!(node.kind(), "identifier" | "shorthand_field_identifier") && bare_pattern_site(node) => Form::Pattern,
        _ => Form::Path { segments: vec![name], qualifier: None, ns: namespaces(node), in_macro: false },
    }
}

fn bare_pattern_site(node: Node<'_>) -> bool {
    let mut part = node;
    while let Some(parent) = part.parent() {
        let root = match parent.kind() {
            "let_declaration" | "let_condition" | "parameter" | "for_expression" => parent.child_by_field_name("pattern"),
            "match_pattern" => lexical::match_binding_pattern(parent),
            "closure_parameters" => Some(part),
            kind if kind.ends_with("_pattern") => {
                part = parent;
                continue;
            }
            _ => return false,
        };
        let mut found = false;
        lexical::pattern_names(root.filter(|root| *root == part), &mut |name, bare| found |= bare && name == node);
        return found;
    }
    false
}

/// A path written in a macro's token tree, read from the tokens around
/// `node` without expanding anything.
fn macro_form<'t>(node: Node<'t>, source: &str) -> Form<'t> {
    let mut segments = vec![text(node, source).to_string()];
    let Ok(start) = rust_macro::path_start(node, |segment| segments.push(text(segment, source).to_string())) else {
        return Form::Limit(ResolutionLimit::UnsupportedForm);
    };
    if start.is_some_and(|token| token.kind() == "::") {
        segments.push(String::new());
    }
    segments.reverse();
    let next = next_syntax_sibling(node);
    let call = next.is_some_and(|token| token.kind() == "token_tree" && text(token, source).starts_with('('));
    if let Some(dot) = prev_syntax_sibling(start.unwrap_or(node)).filter(|token| token.kind() == ".") {
        if segments.len() == 1 && prev_syntax_sibling(dot).is_some_and(|receiver| {
            receiver.kind() == "self" && prev_syntax_sibling(receiver).is_none_or(|token| token.kind() != ".")
        }) {
            return Form::SelfMember { call };
        }
        return Form::Limit(ResolutionLimit::UnwrittenReceiverType);
    }
    let ns = match next.map(|token| token.kind()) {
        Some("::") => TYPE,
        Some("!") => return Form::Macro,
        _ if call => VALUE,
        Some("token_tree") if next.is_some_and(|token| text(token, source).starts_with('{')) => TYPE,
        _ => TYPE | VALUE,
    };
    Form::Path { segments, qualifier: None, ns, in_macro: true }
}

/// A bare pattern may read a declaration while a binding mode always binds.
fn binds<'t>(
    pattern: Option<Node<'t>>,
    name: &str,
    source: &str,
    is_value: &impl Fn(Node<'t>) -> bool,
) -> bool {
    let mut bound = false;
    lexical::pattern_names(pattern, &mut |node, bare| {
        bound |= facts::name_key(text(node, source)) == name && (!bare || !is_value(node));
    });
    bound
}

/// A visible pattern binding whose receiver type is unwritten.
fn untyped_binder<'t>(scope: Node<'t>, byte: usize, matches: &impl Fn(Option<Node<'t>>) -> bool) -> bool {
    let binds_pattern = |node: Node<'t>| matches(node.child_by_field_name("pattern"));
    match scope.kind() {
        "match_arm" => scope.child_by_field_name("pattern").and_then(lexical::match_binding_pattern)
            .is_some_and(|pattern| matches(Some(pattern))),
        "for_expression" => byte >= lexical::for_visible_from(scope) && binds_pattern(scope),
        "if_expression" | "while_expression" => scope.child_by_field_name("condition").is_some_and(|condition| {
            let visible = |binding: Node<'t>| {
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

fn parameter_binds<'t>(parameter: Node<'t>, matches: &impl Fn(Option<Node<'t>>) -> bool) -> bool {
    let pattern = if parameter.kind() == "parameter" { parameter.child_by_field_name("pattern") } else { Some(parameter) };
    matches(pattern)
}

/// Whether the matching local binding is in scope at `node`.
fn binds_local<'t>(node: Node<'t>, matches: &impl Fn(Option<Node<'t>>) -> bool) -> bool {
    let byte = node.start_byte();
    let mut current = node.parent();
    while let Some(scope) = current {
        match scope.kind() {
            "block" => {
                let mut cursor = scope.walk();
                let bound = scope.named_children(&mut cursor).take_while(|child| child.start_byte() < byte).any(|child| {
                    child.kind() == "let_declaration" && child.end_byte() <= byte
                        && matches(child.child_by_field_name("pattern"))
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
                    if parameters.named_children(&mut cursor).any(|parameter| parameter_binds(parameter, matches)) {
                        return true;
                    }
                }
                if scope.kind() == "function_item" {
                    return false;
                }
            }
            _ if lexical::boundary(scope) != Boundary::None => return false,
            _ if untyped_binder(scope, byte, matches) => return true,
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
            Form::Pattern => {
                let candidates = self.pattern_candidates(cx, module, node, name);
                match Self::binding(&candidates) {
                    Ok(Some(candidate)) if self.pattern_value(candidate) => {
                        if candidate.cfg {
                            Lookup::Limited(ResolutionLimit::ConditionalDeclaration)
                        } else if candidate.res == Res::StandardVariant {
                            Lookup::Limited(ResolutionLimit::OutsideScope)
                        } else {
                            self.conclude(candidates)
                        }
                    }
                    Ok(Some(Cand { res: Res::Extern(_), .. })) => Lookup::Limited(ResolutionLimit::OutsideScope),
                    Ok(_) => Lookup::Local,
                    Err(limit) => Lookup::Limited(limit),
                }
            }
            Form::Path { segments, qualifier, ns, in_macro } => {
                if segments.len() == 1 && ns & VALUE != 0 && binds_local(node, &|pattern| {
                    binds(pattern, name, source, &|binding| self.definite_pattern_value(cx, module, binding, name))
                }) {
                    return if *in_macro { Lookup::Limited(ResolutionLimit::UnmodeledScopeRule) } else { Lookup::Local };
                }
                let first = segments[0].as_str();
                let site = SiteScope { facts: &syntax.facts, byte: node.start_byte() as u32 };
                if first == "Self" {
                    let owner = match self.self_type(cx, module, node, source) {
                        Ok(owner) => owner,
                        Err(limit) => return Lookup::Limited(limit),
                    };
                    let nominal = match owner.direct() {
                        Ok(nominal) => nominal.clone(),
                        Err(limit) => return Lookup::Limited(limit),
                    };
                    let mut cands = vec![Cand::of(nominal, TYPE)];
                    for (index, segment) in segments[1..].iter().enumerate() {
                        let arguments = if index == 0 { owner.arguments.as_slice() } else { &[] };
                        cands = self.instantiated_step(cx, (module, Some(site.byte)), cands, segment, arguments, 0);
                    }
                    return self.conclude(cands);
                }
                if let Some(arguments) = qualifier.and_then(arguments_node)
                    && let Some((last, path)) = segments.split_last()
                {
                    let Some(written) = text(arguments, source).strip_prefix('<').and_then(|written| written.strip_suffix('>')) else {
                        return Lookup::Limited(ResolutionLimit::UnsupportedForm);
                    };
                    let mut arguments = self.generic_arguments(cx, module, written, Some(site.byte));
                    let owner = self.resolve_path(cx, module, path, TYPE, Some(&site), 0);
                    if let Ok(Some(candidate)) = Self::binding(&owner) {
                        self.complete_arguments(&candidate.res, &mut arguments);
                    }
                    return self.conclude(self.instantiated_step(cx, (module, Some(site.byte)), owner, last, &arguments, 0)
                        .into_iter().filter(|cand| cand.ns & ns != 0).collect());
                }
                self.conclude(self.resolve_path(cx, module, segments, *ns, Some(&site), 0))
            }
            Form::Method { receiver } => match self.receiver_type(cx, module, *receiver, source) {
                Ok(receiver) => self.method_lookup(cx, module, node.start_byte() as u32, &receiver, name),
                Err(limit) => Lookup::Limited(limit),
            },
            Form::SelfMember { call } => match self.self_receiver(cx, module, node, source) {
                Ok(receiver) if *call => self.method_lookup(cx, module, node.start_byte() as u32, &receiver, name),
                Ok(receiver) => self.receiver_field(module, &receiver, name),
                Err(limit) => Lookup::Limited(limit),
            },
        }
    }

    fn pattern_candidates(&self, cx: &Cx<'_>, module: usize, binding: Node<'_>, name: &str) -> Vec<Cand> {
        let site = cx.site.map(|facts| SiteScope { facts, byte: binding.start_byte() as u32 });
        self.resolve_path(cx, module, &[name.to_string()], VALUE, site.as_ref(), 0)
    }

    fn pattern_value(&self, candidate: &Cand) -> bool {
        match candidate.res {
            Res::Item { file, local, index, .. } => matches!(self.item(file, local, index).kind, ItemKind::Const | ItemKind::Struct),
            Res::Variant { .. } | Res::StandardVariant => true,
            _ => false,
        }
    }

    /// Whether an authored pattern name resolves to a definite value item.
    fn definite_pattern_value(&self, cx: &Cx<'_>, module: usize, binding: Node<'_>, name: &str) -> bool {
        let candidates = self.pattern_candidates(cx, module, binding, name);
        matches!(Self::binding(&candidates), Ok(Some(candidate)) if !candidate.cfg && self.pattern_value(candidate))
    }

    /// `Self` is the full type in the enclosing impl, including its layers.
    fn self_type(&self, cx: &Cx<'_>, module: usize, node: Node<'_>, source: &str) -> Result<Receiver, ResolutionLimit> {
        let mut current = node.parent();
        while let Some(scope) = current {
            let at = Some(scope.start_byte() as u32);
            match scope.kind() {
                "impl_item" => {
                    let ty = scope.child_by_field_name("type").ok_or(ResolutionLimit::UnsupportedForm)?;
                    return self.type_of_text(cx, module, TypeText::Type(text(ty, source)), at, &|| Err(ResolutionLimit::UnsupportedForm));
                }
                "trait_item" => {
                    let name = scope.child_by_field_name("name").ok_or(ResolutionLimit::UnsupportedForm)?;
                    let path = ["self".to_string(), text(name, source).to_string()];
                    return self.type_of_path(cx, module, &path, at).map(Receiver::named);
                }
                "mod_item" => break,
                _ => current = scope.parent(),
            }
        }
        Err(ResolutionLimit::UnsupportedForm)
    }

    /// A `self` expression uses the actual receiver parameter of its method.
    fn self_receiver(&self, cx: &Cx<'_>, module: usize, node: Node<'_>, source: &str) -> Result<Receiver, ResolutionLimit> {
        let mut current = node.parent();
        while let Some(scope) = current {
            if scope.kind() == "function_item" {
                let parameter = facts::self_parameter(scope).ok_or(ResolutionLimit::UnwrittenReceiverType)?;
                let self_type = || self.self_type(cx, module, scope, source);
                return match parameter.child_by_field_name("type") {
                    Some(ty) => self.type_of_text(cx, module, TypeText::Type(text(ty, source)), Some(ty.start_byte() as u32), &self_type),
                    None => match facts::receiver_style(parameter, source) {
                        MethodReceiver::Shared => self_type().map(|receiver| receiver.with(Layer::Shared)),
                        MethodReceiver::Mutable => self_type().map(|receiver| receiver.with(Layer::Mutable)),
                        _ => self_type(),
                    },
                };
            }
            current = scope.parent();
        }
        Err(ResolutionLimit::UnwrittenReceiverType)
    }

    /// The package or external type a written path names.
    pub(super) fn type_of_path(&self, cx: &Cx<'_>, module: usize, path: &[String], at: Option<u32>) -> Result<Res, ResolutionLimit> {
        let site = at.and_then(|byte| cx.site.map(|facts| SiteScope { facts, byte }));
        let cands = self.resolve_path(cx, module, path, TYPE, site.as_ref(), 0);
        match Self::binding(&cands)? {
            Some(Cand { res: res @ Res::Item { file, local, index, .. }, .. })
                if self.item(*file, *local, *index).kind.is_type() => Ok(res.clone()),
            Some(Cand { res: res @ (Res::Variant { .. } | Res::Extern(_) | Res::StandardPointer(_) | Res::StandardTrait(_)
                | Res::StandardVariant | Res::Unbound), .. }) => Ok(res.clone()),
            Some(_) => Err(ResolutionLimit::UnsupportedForm),
            None => Ok(Res::Unbound),
        }
    }

    /// The written type preserves every built-in reference and identified
    /// standard pointer until the member lookup can apply its access rules.
    /// Only a type position or explicit list fixes the omitted defaults.
    fn type_of_text(
        &self,
        cx: &Cx<'_>,
        module: usize,
        written: TypeText<'_>,
        at: Option<u32>,
        self_type: &dyn Fn() -> Result<Receiver, ResolutionLimit>,
    ) -> Result<Receiver, ResolutionLimit> {
        let (written, type_position) = match written {
            TypeText::Type(written) => (written, true),
            TypeText::Expression(written) => (written, false),
        };
        let mut rest = written.trim();
        let mut outer = Vec::new();
        while let Some((after, layer)) = written_layer(rest) {
            rest = after;
            outer.push(layer);
        }
        let (base, arguments) = match rest.find('<') {
            Some(open) if rest.ends_with('>') => (&rest[..open], Some(&rest[open + 1..rest.len() - 1])),
            Some(_) => return Err(ResolutionLimit::UnsupportedForm),
            None => (rest, None),
        };
        let base = if arguments.is_some() { base.trim_end().strip_suffix("::").unwrap_or(base) } else { base };
        let segments: Vec<String> = base.split("::").map(|segment| segment.trim().to_string()).collect();
        if !segments.iter().enumerate().all(|(at, segment)| facts::is_identifier(segment) || (at == 0 && segment.is_empty())) {
            return Err(ResolutionLimit::UnsupportedForm);
        }
        let mut receiver = if segments == ["Self"] {
            self_type()?
        } else {
            match self.type_of_path(cx, module, &segments, at)? {
                Res::StandardPointer(pointer) => {
                    let inner = arguments.and_then(|written| split_arguments(written).next()).ok_or(ResolutionLimit::UnsupportedForm)?;
                    self.type_of_text(cx, module, TypeText::Type(inner), at, self_type)?.with(Layer::Standard(pointer))
                }
                owner => {
                    let mut receiver = Receiver::named(owner);
                    if let Some(arguments) = arguments {
                        receiver.arguments = self.generic_arguments(cx, module, arguments, at);
                    }
                    if type_position || arguments.is_some() {
                        self.complete_arguments(&receiver.owner, &mut receiver.arguments);
                    }
                    receiver
                }
            }
        };
        receiver.layers.extend(outer.into_iter().rev());
        Ok(receiver)
    }

    /// The written type of the value `expr`.
    fn receiver_type(&self, cx: &Cx<'_>, module: usize, expr: Node<'_>, source: &str) -> Result<Receiver, ResolutionLimit> {
        match expr.kind() {
            "self" => self.self_receiver(cx, module, expr, source),
            "identifier" => self.binding_type(cx, module, expr, source),
            "field_expression" => {
                let receiver = expr.child_by_field_name("value").ok_or(ResolutionLimit::UnsupportedForm)?;
                let base = self.receiver_type(cx, module, receiver, source)?;
                let field = expr.child_by_field_name("field").map(|field| facts::name_key(text(field, source))).unwrap_or_default();
                let owner = base.field_owner()?;
                if *owner == Res::Unbound {
                    return Ok(base);
                }
                let Res::Item { file, local, index, module: owner_module } = *owner else {
                    return Err(ResolutionLimit::UnwrittenReceiverType);
                };
                let item = self.item(file, local, index);
                let mut candidates = item.members.iter().filter(|member| member.kind == facts::MemberKind::Field && member.name == field);
                let first = candidates.next().ok_or(ResolutionLimit::UnwrittenReceiverType)?;
                if first.cfg && candidates.clone().all(|member| member.cfg) && self.receiver_derefs(module, &base) {
                    return Err(ResolutionLimit::ConditionalDeclaration);
                }
                // The field's own imports belong to the declaration's side.
                let mut cx = Cx::new(None, Some(&self.memo));
                cx.site = Some(&self.facts[file]);
                let member_type = |member: &facts::Member| {
                    let written = member.type_text.as_deref().ok_or(ResolutionLimit::UnwrittenReceiverType)?;
                    self.type_of_text(&cx, owner_module, TypeText::Type(written), Some(member.name_start), &|| Ok(base.nominal()))
                };
                let first_type = member_type(first);
                if (first.cfg || candidates.clone().any(|member| member.cfg))
                    && candidates.any(|candidate| member_type(candidate) != first_type)
                {
                    return Err(ResolutionLimit::ConditionalDeclaration);
                }
                first_type
            }
            "parenthesized_expression" => {
                let inner = expr.named_child((expr.named_child_count() as u32).saturating_sub(1)).ok_or(ResolutionLimit::UnwrittenReceiverType)?;
                self.receiver_type(cx, module, inner, source)
            }
            "reference_expression" => {
                let inner = expr.child_by_field_name("value").ok_or(ResolutionLimit::UnwrittenReceiverType)?;
                let mut cursor = expr.walk();
                let layer = if expr.children(&mut cursor).any(|part| part.kind() == "raw") {
                    Layer::Raw
                } else if expr.named_children(&mut cursor).any(|part| part.kind() == "mutable_specifier") {
                    Layer::Mutable
                } else {
                    Layer::Shared
                };
                self.receiver_type(cx, module, inner, source).map(|receiver| receiver.with(layer))
            }
            "unary_expression" if text(expr, source).starts_with('*') => {
                let inner = expr.named_child((expr.named_child_count() as u32).saturating_sub(1)).ok_or(ResolutionLimit::UnwrittenReceiverType)?;
                let mut receiver = self.receiver_type(cx, module, inner, source)?;
                receiver.layers.pop().ok_or(ResolutionLimit::UnsupportedForm)?;
                Ok(receiver)
            }
            _ => Err(ResolutionLimit::UnwrittenReceiverType),
        }
    }

    /// The written type of the local or parameter `ident` refers to.
    fn binding_type(&self, cx: &Cx<'_>, module: usize, ident: Node<'_>, source: &str) -> Result<Receiver, ResolutionLimit> {
        let name = facts::name_key(text(ident, source));
        let name = name.as_ref();
        let byte = ident.start_byte();
        let matches = |pattern| binds(pattern, name, source, &|binding| self.definite_pattern_value(cx, module, binding, name));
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
                            && matches(child.child_by_field_name("pattern")))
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
                        .filter(|&parameter| parameter_binds(parameter, &matches))
                        .collect();
                    if let Some((&first, alternatives)) = candidates.split_first() {
                        let parameter_type = |parameter: Node<'_>| {
                            let pattern = parameter.child_by_field_name("pattern");
                            if pattern.is_none_or(|pattern| pattern.kind() != "identifier") {
                                return Err(ResolutionLimit::UnwrittenReceiverType);
                            }
                            let written = parameter.child_by_field_name("type").map(|ty| text(ty, source)).unwrap_or_default();
                            self.type_of_text(cx, module, TypeText::Type(written), Some(parameter.start_byte() as u32), &self_type)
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
                _ if untyped_binder(scope, byte, &matches) => {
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
        self_type: &dyn Fn() -> Result<Receiver, ResolutionLimit>,
    ) -> Result<Receiver, ResolutionLimit> {
        if declaration.child_by_field_name("pattern").is_none_or(|pattern| pattern.kind() != "identifier") {
            return Err(ResolutionLimit::UnwrittenReceiverType);
        }
        if let Some(ty) = declaration.child_by_field_name("type") {
            return self.type_of_text(cx, module, TypeText::Type(text(ty, source)), Some(ty.start_byte() as u32), self_type);
        }
        let Some(value) = declaration.child_by_field_name("value") else { return Err(ResolutionLimit::UnwrittenReceiverType) };
        match value.kind() {
            "struct_expression" => {
                let name = value.child_by_field_name("name").ok_or(ResolutionLimit::UnwrittenReceiverType)?;
                self.type_of_text(cx, module, TypeText::Expression(text(name, source)), Some(name.start_byte() as u32), self_type)
            }
            "call_expression" => {
                let Some(function) = value.child_by_field_name("function") else { return Err(ResolutionLimit::UnwrittenReceiverType) };
                if !matches!(function.kind(), "scoped_identifier" | "generic_function") {
                    return Err(ResolutionLimit::UnwrittenReceiverType);
                }
                let path = function.child_by_field_name("function").unwrap_or(function);
                let name = path.child_by_field_name("name").ok_or(ResolutionLimit::UnwrittenReceiverType)?;
                let qualifier = path.child_by_field_name("path").ok_or(ResolutionLimit::UnwrittenReceiverType)?;
                // A qualifier that is not a type makes this an ordinary call.
                let at = Some(qualifier.start_byte() as u32);
                let owner = self.type_of_text(cx, module, TypeText::Expression(text(qualifier, source)), at, self_type)
                    .map_err(|limit| match limit {
                        ResolutionLimit::ConditionalDeclaration | ResolutionLimit::OutsideScope => limit,
                        _ => ResolutionLimit::UnwrittenReceiverType,
                    })?;
                match owner.direct()? {
                    Res::Extern(_) | Res::StandardPointer(_) | Res::StandardTrait(_) | Res::StandardVariant => {
                        return Err(ResolutionLimit::OutsideScope);
                    }
                    Res::Item { file, local, index, .. } if self.item(*file, *local, *index).kind != ItemKind::Trait => {}
                    _ => return Err(ResolutionLimit::UnwrittenReceiverType),
                }
                let constructor = self.qualified_members(cx, (module, at), owner.instantiated(), text(name, source));
                match Self::binding(&constructor) {
                    Ok(Some(Cand { res: Res::Assoc { file, module: declared, name_start, return_type: Some(returned), .. }, .. })) => {
                        let mut declared_cx = Cx::new(None, Some(&self.memo));
                        declared_cx.site = Some(&self.facts[*file]);
                        let result = self.type_of_text(&declared_cx, *declared, TypeText::Type(returned), Some(*name_start), &|| Ok(owner.clone()))
                            .map_err(|limit| match limit {
                                ResolutionLimit::ConditionalDeclaration => limit,
                                _ => ResolutionLimit::UnwrittenReceiverType,
                            })?;
                        // One source can be mounted in both the library and a
                        // binary. The declaration's physical report ID is
                        // shared, but its Rust type identity is per module.
                        if result.direct().is_ok_and(|returned| returned == &owner.owner) {
                            Ok(result)
                        } else {
                            Err(ResolutionLimit::UnwrittenReceiverType)
                        }
                    }
                    Err(limit @ (ResolutionLimit::ConditionalDeclaration | ResolutionLimit::OutsideScope)) => Err(limit),
                    _ => Err(ResolutionLimit::UnwrittenReceiverType),
                }
            }
            _ => Err(ResolutionLimit::UnwrittenReceiverType),
        }
    }

    /// Method lookup checks fallback candidates when a direct member can
    /// disappear. An authored dereference can supply a member of another type.
    fn method_lookup(&self, cx: &Cx<'_>, module: usize, byte: u32, receiver: &Receiver, name: &str) -> Lookup {
        if let Err(limit) = receiver.field_owner() {
            return Lookup::Limited(limit);
        }
        let candidates = if receiver.owner == Res::Unbound {
            Vec::new()
        } else {
            self.member_candidates(receiver.instantiated(), name, Some((cx, module, Some(byte))))
        };
        if candidates.len() > 1 {
            let immediate: Vec<_> = candidates.iter().filter(|candidate| {
                let Res::Assoc { file, module, name_start, receiver: Some(style), inherent: true, .. } = &candidate.res else {
                    return false;
                };
                self.method_rank(receiver, (*file, *module, *name_start), style) == Some(0)
            }).cloned().collect();
            if immediate.len() == 1 && !immediate[0].cfg && !candidates.iter().any(|candidate| {
                matches!(candidate.res, Res::Limit(ResolutionLimit::MultipleMemberCandidates))
            }) {
                return self.conclude(immediate);
            }
            return Lookup::Limited(ResolutionLimit::MultipleMemberCandidates);
        }
        let candidate = match Self::binding(&candidates) {
            Ok(candidate) => candidate,
            Err(limit) => return Lookup::Limited(limit),
        };
        let mut unplaced_methods = self.unplaced_members.get(name).into_iter().flatten()
            .filter_map(|member| member.receiver.as_ref());
        if candidate.is_none() && unplaced_methods.clone().next().is_some() {
            return Lookup::Limited(ResolutionLimit::MultipleMemberCandidates);
        }
        let conditional = candidate.is_some_and(|candidate| candidate.cfg);
        if (conditional || candidate.is_none()) && self.receiver_derefs(module, receiver) {
            return Lookup::Limited(if conditional {
                ResolutionLimit::ConditionalDeclaration
            } else {
                ResolutionLimit::UnsupportedForm
            });
        }
        let (rank, inherent, selected, selected_style) = if let Some(candidate) = candidate {
            let Res::Assoc { file, module: declared, name_start, receiver: Some(style), inherent, tr, .. } = &candidate.res else {
                return Lookup::Limited(ResolutionLimit::UnsupportedForm);
            };
            if matches!(style, MethodReceiver::Mutable) && receiver.layers.iter().any(|layer| {
                matches!(layer, Layer::Shared | Layer::Standard(StandardPointer::Rc | StandardPointer::Arc))
            }) {
                return Lookup::Limited(ResolutionLimit::UnsupportedForm);
            }
            let Some(rank) = self.method_rank(receiver, (*file, *declared, *name_start), style) else {
                return Lookup::Limited(ResolutionLimit::UnsupportedForm);
            };
            if rank == 0 && *inherent && !conditional {
                return self.conclude(candidates);
            }
            // A gated impl does not rule out another impl of this trait.
            let selected = tr.as_deref().filter(|_| !conditional)
                .map(|tr| SelectedMember { tr, declaration: (*file, *name_start) });
            (rank, *inherent, selected, Some(style))
        } else {
            (usize::MAX, false, None, None)
        };
        let earlier_rank = |candidate| conditional || candidate < rank || (!inherent && candidate == rank);
        let earlier = |style: &MethodReceiver| {
            receiver.nominal_rank(style).is_none_or(earlier_rank)
        };
        let limited = |reason| Lookup::Limited(if conditional { ResolutionLimit::ConditionalDeclaration } else { reason });
        // A different self type can implement the selected trait on an
        // earlier layer. At the first rank, the same receiver signature
        // instead requires the selected self type.
        let lookup = MemberLookup::Dot { selected, earlier_layer: rank > 0 && !receiver.layers.is_empty() };
        let package_trait = self.inherited_member(cx, (module, Some(byte)), receiver.instantiated(), name, lookup, |style, unplaced| {
            style.is_some_and(|style| (unplaced && !receiver.layers.is_empty()) || earlier(style))
        });
        let unplaced = unplaced_methods.any(|style| !receiver.layers.is_empty() || earlier(style));
        let conversion = blanket_conversion_trait(name).filter(|tr| standard_trait_method(tr, name).flatten().is_some());
        let standard_receiver = |candidate: StandardReceiver<'_>| match candidate {
            StandardReceiver::Nominal(style) => earlier(style),
            StandardReceiver::Wrapped { trait_name, style } => style.or(selected_style)
                .is_some_and(|style| receiver.standard_wrapper_precedes(trait_name, style, earlier_rank)),
        };
        if package_trait
            || self.standard_trait_may_supply_method(cx, (module, Some(byte)), receiver.instantiated(), name, lookup, standard_receiver)
            || unplaced
            || conversion.is_some_and(|tr| self.implicit_prelude_supplies_trait(module, tr))
            || receiver.layers.iter().any(|layer| built_in_method(*layer, name))
        {
            return limited(ResolutionLimit::MultipleMemberCandidates);
        }
        if self.may_have_unmodeled_trait_impl(module, &receiver.owner) {
            return limited(ResolutionLimit::AmbiguousModuleRoute);
        }
        if self.outside_member_fallback(cx, (module, Some(byte)), name, conversion) {
            return limited(ResolutionLimit::OutsideScope);
        }
        self.conclude(candidates)
    }

    fn method_rank(&self, receiver: &Receiver, declared: (usize, usize, u32), style: &MethodReceiver) -> Option<usize> {
        match style {
            MethodReceiver::Explicit(written) => self.matches_explicit_receiver(declared, written, receiver).then_some(0),
            _ => receiver.nominal_rank(style),
        }
    }

    fn matches_explicit_receiver(&self, declared: (usize, usize, u32), written: &str, receiver: &Receiver) -> bool {
        let (file, module, byte) = declared;
        let mut cx = Cx::new(None, Some(&self.memo));
        cx.site = Some(&self.facts[file]);
        let expected = self.type_of_text(&cx, module, TypeText::Type(written), Some(byte), &|| Ok(receiver.nominal()));
        expected.as_ref() == Ok(receiver)
    }

    fn receiver_derefs(&self, module: usize, receiver: &Receiver) -> bool {
        receiver.owner != Res::Unbound && self.derefs(module, &receiver.owner, &receiver.arguments)
    }

    fn receiver_field(&self, module: usize, receiver: &Receiver, name: &str) -> Lookup {
        let owner = match receiver.field_owner() {
            Ok(owner) => owner,
            Err(limit) => return Lookup::Limited(limit),
        };
        let fields = self.field_candidates(owner, name);
        if fields.first().is_none_or(|field| field.cfg) && self.receiver_derefs(module, receiver) {
            return Lookup::Limited(if fields.is_empty() {
                ResolutionLimit::UnsupportedForm
            } else {
                ResolutionLimit::ConditionalDeclaration
            });
        }
        self.conclude_field(fields, owner)
    }

    /// Fields declared by the written owner. Only value receivers admit implicit dereferencing.
    fn field_candidates(&self, owner: &Res, name: &str) -> Vec<Cand> {
        match owner {
            Res::Unbound => Vec::new(),
            Res::Extern(_) | Res::StandardPointer(_) | Res::StandardTrait(_) | Res::StandardVariant => vec![Cand::limit(ResolutionLimit::OutsideScope)],
            Res::Item { file, local, index, .. }
                if !matches!(self.item(*file, *local, *index).kind, ItemKind::Struct | ItemKind::Union) =>
            {
                vec![Cand::limit(ResolutionLimit::UnsupportedForm)]
            }
            _ => self.type_fields(owner, name).into_iter()
                .filter(|cand| matches!(cand.res, Res::Field { .. } | Res::Limit(_))).collect(),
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
            match field.access {
                FieldAccess::Read | FieldAccess::Write => match self.receiver_type(&cx, module, field.receiver, source) {
                    Ok(receiver) => self.receiver_field(module, &receiver, name),
                    Err(limit) => Lookup::Limited(limit),
                },
                FieldAccess::Initializer | FieldAccess::Pattern => {
                    let self_type = || self.self_type(&cx, module, holder, source);
                    let receiver = self.type_of_text(&cx, module, TypeText::Expression(text(field.receiver, source)), Some(holder.start_byte() as u32), &self_type);
                    match receiver {
                        Ok(receiver) => match receiver.direct() {
                            Ok(owner) => self.conclude_field(self.field_candidates(owner, name), owner),
                            Err(limit) => Lookup::Limited(limit),
                        },
                        Err(limit) => Lookup::Limited(limit),
                    }
                }
            }
        })
    }
}
