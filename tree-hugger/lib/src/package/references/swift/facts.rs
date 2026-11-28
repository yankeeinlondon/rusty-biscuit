//! Package-only syntax facts of one Swift file: its imports, top-level
//! declarations and nominal types with their members, plus the lexical
//! binding search a use site needs.

use tree_sitter::{Node, Parser, Tree};

use crate::file::extract::text_span_for_node;
use crate::shared::TextSpan;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Access {
    Private,
    FilePrivate,
    Internal,
    Package,
    Public,
}

#[derive(Debug, Clone)]
pub(super) struct Import {
    /// The module name (the path's first segment).
    pub module: String,
    /// The declaration a selective import (`import struct M.T`) names.
    pub selected: Option<String>,
    pub exported: bool,
    pub testable: bool,
    pub conditional: bool,
    pub statement: TextSpan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TypeKind {
    Struct,
    Class,
    Enum,
    Actor,
    Protocol,
}

#[derive(Debug, Clone)]
pub(super) struct Member {
    pub name: String,
    pub name_start: u32,
    /// A stored property (not computed, not a method).
    pub stored: bool,
    /// Usable on the type (`static`, `class`, an enum case, a nested type).
    pub on_type: bool,
    /// `static` or `final`: no subclass can override it.
    pub fixed: bool,
    pub conditional: bool,
}

#[derive(Debug, Clone)]
pub(super) struct TypeDecl {
    pub name: String,
    pub name_start: u32,
    pub kind: TypeKind,
    pub final_class: bool,
    pub inherits: bool,
    pub members: Vec<Member>,
}

#[derive(Debug, Clone)]
pub(super) struct Top {
    pub name: String,
    pub name_start: u32,
    pub access: Access,
    pub conditional: bool,
    /// Its index in [`Facts::types`] for a nominal type.
    pub ty: Option<usize>,
    /// A `typealias`'s written type, as a byte range.
    pub alias: Option<(usize, usize)>,
}

#[derive(Debug, Default)]
pub(super) struct Facts {
    pub imports: Vec<Import>,
    pub top: Vec<Top>,
    pub types: Vec<TypeDecl>,
    /// Members declared in `extension`s, by extended type name.
    pub extensions: Vec<(String, Member)>,
}

pub(super) struct Syntax {
    pub tree: Tree,
    pub text: String,
    pub facts: Facts,
}

pub(super) fn parse(text: &str) -> Option<Syntax> {
    let mut parser = Parser::new();
    parser.set_language(&tree_sitter_swift::LANGUAGE.into()).ok()?;
    let tree = parser.parse(text, None)?;
    let facts = extract(tree.root_node(), text);
    Some(Syntax { tree, text: text.to_string(), facts })
}

pub(super) fn text<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    node.utf8_text(source.as_bytes()).unwrap_or_default()
}

/// The children of `node` with whether each sits between `#if` and
/// `#endif` sibling directives.
fn guarded_children(node: Node<'_>) -> Vec<(Node<'_>, bool)> {
    let mut open = 0usize;
    let mut out = Vec::new();
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "directive" {
            match child.child(0).map(|token| token.kind()) {
                Some("#if") => open += 1,
                Some("#endif") => open = open.saturating_sub(1),
                _ => {}
            }
            continue;
        }
        out.push((child, open > 0));
    }
    out
}

fn modifiers_text(node: Node<'_>, source: &str) -> String {
    let mut cursor = node.walk();
    let found = node.children(&mut cursor).find(|child| child.kind() == "modifiers");
    found.map(|modifiers| text(modifiers, source).to_string()).unwrap_or_default()
}

fn has_word(haystack: &str, word: &str) -> bool {
    haystack.split(|c: char| !c.is_alphanumeric() && c != '_').any(|part| part == word)
}

fn access(modifiers: &str) -> Access {
    if has_word(modifiers, "public") || has_word(modifiers, "open") {
        Access::Public
    } else if has_word(modifiers, "package") {
        Access::Package
    } else if has_word(modifiers, "fileprivate") {
        Access::FilePrivate
    } else if has_word(modifiers, "private") {
        Access::Private
    } else {
        Access::Internal
    }
}

/// The bound identifiers of a declaration's `pattern` (`let (a, b) = …`).
pub(super) fn pattern_names<'t>(pattern: Node<'t>) -> Vec<Node<'t>> {
    let mut found = Vec::new();
    let mut stack = vec![pattern];
    while let Some(node) = stack.pop() {
        if node.kind() == "simple_identifier" {
            found.push(node);
            continue;
        }
        if matches!(node.kind(), "type_annotation" | "user_type") {
            continue;
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
    }
    found
}

fn property_names<'t>(declaration: Node<'t>) -> Vec<Node<'t>> {
    let mut cursor = declaration.walk();
    let patterns: Vec<Node<'t>> = declaration.children_by_field_name("name", &mut cursor).collect();
    patterns.into_iter().flat_map(pattern_names).collect()
}

fn extract(root: Node<'_>, source: &str) -> Facts {
    let mut facts = Facts::default();
    for (node, conditional) in guarded_children(root) {
        let modifiers = modifiers_text(node, source);
        match node.kind() {
            "import_declaration" => {
                let mut cursor = node.walk();
                let Some(path) = node.named_children(&mut cursor).find(|child| child.kind() == "identifier") else { continue };
                let mut inner = path.walk();
                let segments: Vec<&str> =
                    path.named_children(&mut inner).filter(|part| part.kind() == "simple_identifier").map(|part| text(part, source)).collect();
                let Some(module) = segments.first() else { continue };
                let mut tokens = node.walk();
                let selective = node.children(&mut tokens).any(|child| {
                    matches!(child.kind(), "typealias" | "struct" | "class" | "enum" | "protocol" | "let" | "var" | "func")
                });
                facts.imports.push(Import {
                    module: (*module).to_string(),
                    selected: if selective { segments.last().map(|name| (*name).to_string()) } else { None },
                    exported: modifiers.contains("@_exported"),
                    testable: modifiers.contains("@testable"),
                    conditional,
                    statement: text_span_for_node(node),
                });
            }
            "function_declaration" => {
                if let Some(name) = node.child_by_field_name("name") {
                    facts.top.push(top(name, source, &modifiers, conditional, None, None));
                }
            }
            "property_declaration" => {
                for name in property_names(node) {
                    facts.top.push(top(name, source, &modifiers, conditional, None, None));
                }
            }
            "typealias_declaration" => {
                let mut cursor = node.walk();
                let parts: Vec<Node<'_>> = node.children_by_field_name("name", &mut cursor).collect();
                if let [name, written, ..] = parts.as_slice() {
                    let range = Some((written.start_byte(), written.end_byte()));
                    facts.top.push(top(*name, source, &modifiers, conditional, None, range));
                }
            }
            "class_declaration" | "protocol_declaration" => {
                let kind = node.child_by_field_name("declaration_kind").map(|kind| text(kind, source)).unwrap_or("protocol");
                let Some(name) = node.child_by_field_name("name") else { continue };
                let body = node.child_by_field_name("body");
                let members = body.map(|body| members(body, source, kind == "enum")).unwrap_or_default();
                if kind == "extension" {
                    let extended = text(name, source).to_string();
                    facts.extensions.extend(members.into_iter().map(|member| (extended.clone(), member)));
                    continue;
                }
                let kind = match kind {
                    "struct" => TypeKind::Struct,
                    "class" => TypeKind::Class,
                    "enum" => TypeKind::Enum,
                    "actor" => TypeKind::Actor,
                    _ => TypeKind::Protocol,
                };
                let mut cursor = node.walk();
                let inherits = node.children(&mut cursor).any(|child| child.kind() == "inheritance_specifier");
                facts.types.push(TypeDecl {
                    name: text(name, source).to_string(),
                    name_start: name.start_byte() as u32,
                    kind,
                    final_class: has_word(&modifiers, "final"),
                    inherits,
                    members,
                });
                let ty = Some(facts.types.len() - 1);
                facts.top.push(top(name, source, &modifiers, conditional, ty, None));
            }
            _ => {}
        }
    }
    facts
}

fn top(
    name: Node<'_>,
    source: &str,
    modifiers: &str,
    conditional: bool,
    ty: Option<usize>,
    alias: Option<(usize, usize)>,
) -> Top {
    Top {
        name: text(name, source).to_string(),
        name_start: name.start_byte() as u32,
        access: access(modifiers),
        conditional,
        ty,
        alias,
    }
}

fn members(body: Node<'_>, source: &str, enumeration: bool) -> Vec<Member> {
    let mut out = Vec::new();
    for (node, conditional) in guarded_children(body) {
        let modifiers = modifiers_text(node, source);
        let is_static = has_word(&modifiers, "static");
        let mut cursor = node.walk();
        let class_keyword = node.children(&mut cursor).any(|child| child.kind() == "class");
        let fixed = is_static || has_word(&modifiers, "final");
        let member = |name: Node<'_>, stored: bool, on_type: bool| Member {
            name: text(name, source).to_string(),
            name_start: name.start_byte() as u32,
            stored,
            on_type,
            fixed,
            conditional,
        };
        match node.kind() {
            "function_declaration" | "protocol_function_declaration" => {
                if let Some(name) = node.child_by_field_name("name") {
                    out.push(member(name, false, is_static || class_keyword));
                }
            }
            "property_declaration" | "protocol_property_declaration" => {
                let mut inner = node.walk();
                let computed = node.children(&mut inner).any(|child| child.kind() == "computed_property");
                let names = if node.kind() == "property_declaration" {
                    property_names(node)
                } else {
                    let mut inner = node.walk();
                    node.named_children(&mut inner).filter(|child| child.kind() == "pattern").flat_map(pattern_names).collect()
                };
                for name in names {
                    out.push(member(name, !computed && node.kind() == "property_declaration", is_static || class_keyword));
                }
            }
            "enum_entry" if enumeration => {
                let mut inner = node.walk();
                for name in node.children_by_field_name("name", &mut inner) {
                    out.push(Member { fixed: true, ..member(name, false, true) });
                }
            }
            "class_declaration" | "protocol_declaration" | "typealias_declaration" => {
                let mut inner = node.walk();
                if let Some(name) = node.child_by_field_name("name").or_else(|| node.children_by_field_name("name", &mut inner).next()) {
                    out.push(Member { fixed: true, ..member(name, false, true) });
                }
            }
            _ => {}
        }
    }
    out
}

/// A lexical binding of a name in a callable.
#[derive(Debug, Clone, Copy)]
pub(super) enum Local<'t> {
    /// Bound with this written type node.
    Typed(Node<'t>),
    /// Bound once to this value expression.
    Value(Node<'t>),
    /// Any other provable binding (a loop variable, a local function).
    Opaque,
    /// A binding whose scope the model does not follow (`if let`,
    /// `while let`, `case let`).
    Unmodeled,
}

/// The written type of a parameter: its last named child that is a type.
fn parameter_type(parameter: Node<'_>) -> Option<Node<'_>> {
    let mut cursor = parameter.walk();
    parameter.named_children(&mut cursor).filter(|child| child.kind() != "simple_identifier").last()
}

/// The innermost lexical binding of `name` visible at `node`.
pub(super) fn local_binding<'t>(node: Node<'t>, name: &str, source: &str) -> Option<Local<'t>> {
    let pos = node.start_byte();
    let mut current = node;
    while let Some(scope) = current.parent() {
        if generic_parameter(scope, name, source) {
            return Some(Local::Opaque);
        }
        let found = match scope.kind() {
            "function_declaration" | "init_declaration" | "subscript_declaration" => {
                let mut cursor = scope.walk();
                let parameters: Vec<Node<'t>> = scope.named_children(&mut cursor).filter(|child| child.kind() == "parameter").collect();
                parameters
                    .into_iter()
                    .find(|parameter| parameter.child_by_field_name("name").is_some_and(|bound| text(bound, source) == name))
                    .map(|parameter| parameter_type(parameter).map_or(Local::Opaque, Local::Typed))
            }
            "lambda_literal" => {
                let mut found = None;
                let mut stack = vec![scope];
                while let Some(inner) = stack.pop() {
                    if inner.kind() == "lambda_parameter"
                        && inner.child_by_field_name("name").is_some_and(|bound| text(bound, source) == name)
                    {
                        found = Some(Local::Opaque);
                    }
                    if inner.kind() == "statements" {
                        continue;
                    }
                    let mut cursor = inner.walk();
                    stack.extend(inner.named_children(&mut cursor));
                }
                // `$0` and friends never collide with a declaration name.
                found
            }
            "statements" => statements_binding(scope, name, pos, source),
            "if_statement" | "while_statement" | "guard_statement" | "switch_entry" | "catch_block" | "repeat_while_statement" => {
                binds_anywhere(scope, name, source, Some(current)).then_some(Local::Unmodeled)
            }
            "for_statement" => scope
                .child_by_field_name("item")
                .filter(|item| pattern_names(*item).iter().any(|bound| text(*bound, source) == name))
                .map(|_| Local::Opaque),
            _ => None,
        };
        if found.is_some() {
            return found;
        }
        current = scope;
    }
    None
}

/// Whether a generic declaration (`func f<T>`, `struct S<T>`) declares the
/// type parameter `name`.
fn generic_parameter(scope: Node<'_>, name: &str, source: &str) -> bool {
    let mut cursor = scope.walk();
    let Some(parameters) = scope.children(&mut cursor).find(|child| child.kind() == "type_parameters") else { return false };
    let mut inner = parameters.walk();
    parameters.named_children(&mut inner).any(|parameter| {
        let mut names = parameter.walk();
        parameter.named_children(&mut names).any(|part| part.kind() == "type_identifier" && text(part, source) == name)
    })
}

/// Whether the header of a conditional statement binds `name` (outside
/// `from`, the child the use was found in).
fn binds_anywhere(scope: Node<'_>, name: &str, source: &str, from: Option<Node<'_>>) -> bool {
    let mut stack = vec![scope];
    while let Some(node) = stack.pop() {
        if Some(node) == from || node.kind() == "statements" && node != scope {
            continue;
        }
        if node.kind() == "simple_identifier" && text(node, source) == name {
            let bound = node.parent().is_some_and(|parent| {
                parent.kind() == "pattern"
                    || parent.child_by_field_name("bound_identifier") == Some(node)
                    || parent.kind() == "switch_pattern"
            });
            if bound {
                return true;
            }
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
    }
    false
}

fn statements_binding<'t>(scope: Node<'t>, name: &str, pos: usize, source: &str) -> Option<Local<'t>> {
    let mut cursor = scope.walk();
    let mut found = None;
    for statement in scope.named_children(&mut cursor) {
        if statement.start_byte() >= pos {
            break;
        }
        let ended = statement.end_byte() <= pos;
        let binding = match statement.kind() {
            "property_declaration" if ended => {
                let names = property_names(statement);
                names.iter().any(|bound| text(*bound, source) == name).then(|| {
                    let single = names.len() == 1;
                    let mut inner = statement.walk();
                    let annotation = statement
                        .children(&mut inner)
                        .find(|child| child.kind() == "type_annotation")
                        .and_then(|annotation| annotation.child_by_field_name("name"));
                    match (single, annotation, statement.child_by_field_name("value")) {
                        (true, Some(written), _) => Local::Typed(written),
                        (true, None, Some(value)) => Local::Value(value),
                        _ => Local::Opaque,
                    }
                })
            }
            "function_declaration" | "class_declaration" | "protocol_declaration" | "typealias_declaration" => statement
                .child_by_field_name("name")
                .filter(|bound| text(*bound, source) == name)
                .map(|_| Local::Opaque),
            // `guard let x` binds after the statement, in the enclosing
            // block.
            "guard_statement" if ended => binds_anywhere(statement, name, source, None).then_some(Local::Opaque),
            _ => None,
        };
        if binding.is_some() {
            found = binding;
        }
    }
    found
}
