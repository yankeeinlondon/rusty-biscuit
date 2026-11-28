//! Package-only syntax facts of one Go file: its package clause, build
//! constraint, imports, top-level declarations, methods and struct shapes,
//! plus the lexical binding search a use site needs.

use std::collections::HashMap;

use tree_sitter::{Node, Parser, Tree};

use crate::file::extract::text_span_for_node;
use crate::shared::TextSpan;

/// How an import spec names its package in the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ImportName {
    /// No name: the imported package's own package clause.
    Default,
    Alias(String),
    Dot,
    Blank,
}

#[derive(Debug, Clone)]
pub(super) struct Import {
    pub name: ImportName,
    pub path: String,
    pub spec: TextSpan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TopKind {
    Func,
    /// A defined type (`type T struct{}`, `type D Other`).
    Type,
    /// `type A = B`.
    Alias,
    Var,
    Const,
}

#[derive(Debug, Clone)]
pub(super) struct TopDecl {
    pub name: String,
    pub name_start: u32,
    pub kind: TopKind,
    /// The written type (a `var`'s, an alias's or defined type's right-hand
    /// side) as a byte range of the file.
    pub type_range: Option<(usize, usize)>,
}

#[derive(Debug, Clone)]
pub(super) struct Method {
    /// The receiver's base type name (`T` of `(p *T)`).
    pub receiver: String,
    pub name: String,
    pub name_start: u32,
}

#[derive(Debug, Clone, Default)]
pub(super) enum Shape {
    Struct {
        fields: Vec<(String, u32)>,
        /// An embedded field promotes members the model does not follow.
        embedded: bool,
    },
    Interface,
    #[default]
    Other,
}

#[derive(Debug, Default)]
pub(super) struct Facts {
    /// The package clause name and the clause's span.
    pub package: Option<(String, TextSpan)>,
    /// A `//go:build` or `// +build` line before the package clause.
    pub build_constraint: bool,
    pub imports: Vec<Import>,
    pub top: Vec<TopDecl>,
    pub methods: Vec<Method>,
    pub shapes: HashMap<String, Shape>,
}

pub(super) struct Syntax {
    pub tree: Tree,
    pub text: String,
    pub facts: Facts,
}

pub(super) fn parse(text: &str) -> Option<Syntax> {
    let mut parser = Parser::new();
    parser.set_language(&tree_sitter_go::LANGUAGE.into()).ok()?;
    let tree = parser.parse(text, None)?;
    let facts = extract(tree.root_node(), text);
    Some(Syntax { tree, text: text.to_string(), facts })
}

pub(super) fn text<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    node.utf8_text(source.as_bytes()).unwrap_or_default()
}

fn extract(root: Node<'_>, source: &str) -> Facts {
    let mut facts = Facts::default();
    let mut cursor = root.walk();
    for node in root.children(&mut cursor) {
        match node.kind() {
            "comment" if facts.package.is_none() => {
                let comment = text(node, source);
                if comment.starts_with("//go:build") || comment.starts_with("// +build") {
                    facts.build_constraint = true;
                }
            }
            "package_clause" => {
                let mut inner = node.walk();
                if let Some(name) = node.children(&mut inner).find(|child| child.kind() == "package_identifier") {
                    facts.package = Some((text(name, source).to_string(), text_span_for_node(node)));
                }
            }
            "import_declaration" => imports(node, source, &mut facts.imports),
            "function_declaration" => {
                if let Some(name) = node.child_by_field_name("name") {
                    facts.top.push(top(name, source, TopKind::Func, None));
                }
            }
            "method_declaration" => {
                let receiver = node.child_by_field_name("receiver").and_then(|list| receiver_type(list, source));
                if let (Some(receiver), Some(name)) = (receiver, node.child_by_field_name("name")) {
                    facts.methods.push(Method {
                        receiver,
                        name: text(name, source).to_string(),
                        name_start: name.start_byte() as u32,
                    });
                }
            }
            "type_declaration" => type_declaration(node, source, &mut facts),
            "var_declaration" | "const_declaration" => {
                let kind = if node.kind() == "var_declaration" { TopKind::Var } else { TopKind::Const };
                for spec in specs(node, if kind == TopKind::Var { "var_spec" } else { "const_spec" }) {
                    let range = spec.child_by_field_name("type").map(|node| (node.start_byte(), node.end_byte()));
                    let mut inner = spec.walk();
                    for name in spec.children_by_field_name("name", &mut inner) {
                        facts.top.push(top(name, source, kind, range));
                    }
                }
            }
            _ => {}
        }
    }
    facts
}

fn top(name: Node<'_>, source: &str, kind: TopKind, type_range: Option<(usize, usize)>) -> TopDecl {
    TopDecl { name: text(name, source).to_string(), name_start: name.start_byte() as u32, kind, type_range }
}

/// The `kind` specs of a declaration, looking through grouped lists.
pub(super) fn specs<'t>(declaration: Node<'t>, kind: &str) -> Vec<Node<'t>> {
    let mut found = Vec::new();
    let mut cursor = declaration.walk();
    for child in declaration.children(&mut cursor) {
        if child.kind() == kind {
            found.push(child);
        } else if child.kind().ends_with("_list") {
            let mut inner = child.walk();
            found.extend(child.children(&mut inner).filter(|node| node.kind() == kind));
        }
    }
    found
}

fn imports(declaration: Node<'_>, source: &str, out: &mut Vec<Import>) {
    for spec in specs(declaration, "import_spec") {
        let Some(path) = spec.child_by_field_name("path") else { continue };
        let path = text(path, source).trim_matches(|c| c == '"' || c == '`').to_string();
        let name = match spec.child_by_field_name("name") {
            None => ImportName::Default,
            Some(name) => match name.kind() {
                "dot" => ImportName::Dot,
                "blank_identifier" => ImportName::Blank,
                _ => ImportName::Alias(text(name, source).to_string()),
            },
        };
        out.push(Import { name, path, spec: text_span_for_node(spec) });
    }
}

fn type_declaration(node: Node<'_>, source: &str, facts: &mut Facts) {
    let mut cursor = node.walk();
    for spec in node.children(&mut cursor) {
        let kind = match spec.kind() {
            "type_spec" => TopKind::Type,
            "type_alias" => TopKind::Alias,
            _ => continue,
        };
        let (Some(name), Some(written)) = (spec.child_by_field_name("name"), spec.child_by_field_name("type")) else {
            continue;
        };
        let range = Some((written.start_byte(), written.end_byte()));
        facts.top.push(top(name, source, kind, range));
        let shape = match written.kind() {
            "struct_type" => struct_shape(written, source),
            "interface_type" => Shape::Interface,
            _ => Shape::Other,
        };
        if kind == TopKind::Type {
            facts.shapes.insert(text(name, source).to_string(), shape);
        }
    }
}

fn struct_shape(node: Node<'_>, source: &str) -> Shape {
    let mut fields = Vec::new();
    let mut embedded = false;
    let mut stack = vec![node];
    while let Some(current) = stack.pop() {
        if current.kind() == "field_declaration" {
            let mut cursor = current.walk();
            let names: Vec<Node<'_>> = current.children_by_field_name("name", &mut cursor).collect();
            if names.is_empty() {
                embedded = true;
            }
            fields.extend(names.into_iter().map(|name| (text(name, source).to_string(), name.start_byte() as u32)));
            continue;
        }
        if current.kind() == "struct_type" && current != node {
            continue;
        }
        let mut cursor = current.walk();
        stack.extend(current.children(&mut cursor));
    }
    Shape::Struct { fields, embedded }
}

/// The base type name of a method receiver list (`(p *T[K])` → `T`).
fn receiver_type(list: Node<'_>, source: &str) -> Option<String> {
    let mut cursor = list.walk();
    let parameter = list.children(&mut cursor).find(|child| child.kind() == "parameter_declaration")?;
    let mut written = parameter.child_by_field_name("type")?;
    loop {
        match written.kind() {
            "pointer_type" | "parenthesized_type" => written = written.named_child(0)?,
            "generic_type" => written = written.child_by_field_name("type")?,
            "type_identifier" => return Some(text(written, source).to_string()),
            _ => return None,
        }
    }
}

/// The node of `range` (the outermost with exactly that extent).
pub(super) fn node_at(tree: &Tree, range: (usize, usize)) -> Option<Node<'_>> {
    let mut node = tree.root_node().descendant_for_byte_range(range.0, range.1)?;
    while let Some(parent) = node.parent() {
        if parent.start_byte() != range.0 || parent.end_byte() != range.1 {
            break;
        }
        node = parent;
    }
    (node.start_byte() == range.0 && node.end_byte() == range.1).then_some(node)
}

/// A lexical binding of a name in a function.
#[derive(Debug, Clone, Copy)]
pub(super) enum Local<'t> {
    /// Bound with this written type node.
    Typed(Node<'t>),
    /// Bound to this value expression (a composite literal or `&` of one
    /// gives its type).
    Value(Node<'t>),
    /// Any other binding (a range variable, a type switch alias, a local
    /// type, a multi-value assignment).
    Opaque,
}

/// The innermost lexical binding of `name` visible at `node`, or `None`
/// when no enclosing function scope binds it.
pub(super) fn local_binding<'t>(node: Node<'t>, name: &str, source: &str) -> Option<Local<'t>> {
    let pos = node.start_byte();
    let mut current = node;
    while let Some(scope) = current.parent() {
        let found = match scope.kind() {
            "function_declaration" | "method_declaration" | "func_literal" => signature_binding(scope, name, source),
            "block" | "expression_case" | "type_case" | "default_case" => statements_binding(scope, name, pos, source),
            "communication_case" => scope
                .child_by_field_name("communication")
                .filter(|statement| statement.kind() == "receive_statement" && statement.end_byte() <= pos)
                .and_then(|statement| statement.child_by_field_name("left"))
                .filter(|left| list_has(*left, name, source))
                .map(|_| Local::Opaque),
            "if_statement" | "expression_switch_statement" | "type_switch_statement" | "for_statement" => {
                clause_binding(scope, name, pos, source)
            }
            _ => None,
        };
        if found.is_some() {
            return found;
        }
        current = scope;
    }
    None
}

fn signature_binding<'t>(scope: Node<'t>, name: &str, source: &str) -> Option<Local<'t>> {
    for field in ["receiver", "type_parameters", "parameters", "result"] {
        let Some(list) = scope.child_by_field_name(field) else { continue };
        let mut cursor = list.walk();
        for parameter in list.children(&mut cursor) {
            if !matches!(
                parameter.kind(),
                "parameter_declaration" | "variadic_parameter_declaration" | "type_parameter_declaration"
            ) {
                continue;
            }
            let mut inner = parameter.walk();
            let named = parameter.children_by_field_name("name", &mut inner).any(|bound| text(bound, source) == name);
            if named {
                return Some(match (parameter.kind(), parameter.child_by_field_name("type")) {
                    ("parameter_declaration", Some(written)) => Local::Typed(written),
                    _ => Local::Opaque,
                });
            }
        }
    }
    None
}

fn list_has(list: Node<'_>, name: &str, source: &str) -> bool {
    let mut cursor = list.walk();
    list.named_children(&mut cursor).any(|item| item.kind() == "identifier" && text(item, source) == name)
}

/// The binding a declaration statement before `pos` gives `name`.
fn statement_binding<'t>(statement: Node<'t>, name: &str, pos: usize, source: &str) -> Option<Local<'t>> {
    if statement.end_byte() > pos {
        return None;
    }
    match statement.kind() {
        "short_var_declaration" => {
            let left = statement.child_by_field_name("left")?;
            let mut cursor = left.walk();
            let names: Vec<Node<'t>> = left.named_children(&mut cursor).collect();
            let at = names.iter().position(|bound| text(*bound, source) == name)?;
            let right = statement.child_by_field_name("right");
            let values: Vec<Node<'t>> = right
                .map(|right| {
                    let mut inner = right.walk();
                    right.named_children(&mut inner).collect()
                })
                .unwrap_or_default();
            Some(if values.len() == names.len() { Local::Value(values[at]) } else { Local::Opaque })
        }
        "var_declaration" | "const_declaration" => {
            let kind = if statement.kind() == "var_declaration" { "var_spec" } else { "const_spec" };
            for spec in specs(statement, kind) {
                let mut cursor = spec.walk();
                let names: Vec<Node<'t>> = spec.children_by_field_name("name", &mut cursor).collect();
                let Some(at) = names.iter().position(|bound| text(*bound, source) == name) else { continue };
                if let Some(written) = spec.child_by_field_name("type") {
                    return Some(Local::Typed(written));
                }
                let values: Vec<Node<'t>> = spec
                    .child_by_field_name("value")
                    .map(|value| {
                        let mut inner = value.walk();
                        value.named_children(&mut inner).collect()
                    })
                    .unwrap_or_default();
                return Some(if values.len() == names.len() { Local::Value(values[at]) } else { Local::Opaque });
            }
            None
        }
        "type_declaration" => {
            let mut cursor = statement.walk();
            let declares = statement.named_children(&mut cursor).any(|spec| {
                spec.child_by_field_name("name").is_some_and(|bound| text(bound, source) == name)
            });
            declares.then_some(Local::Opaque)
        }
        _ => None,
    }
}

fn statements_binding<'t>(scope: Node<'t>, name: &str, pos: usize, source: &str) -> Option<Local<'t>> {
    let mut found = None;
    let mut cursor = scope.walk();
    for child in scope.named_children(&mut cursor) {
        let statements: Vec<Node<'t>> = if child.kind() == "statement_list" {
            let mut inner = child.walk();
            child.named_children(&mut inner).collect()
        } else {
            vec![child]
        };
        for statement in statements {
            // The earliest declaration is the variable; a later `:=` of the
            // same name in the same block only assigns it.
            if found.is_none() {
                found = statement_binding(statement, name, pos, source);
            }
        }
    }
    found
}

/// A binding in the header of an `if`, `switch` or `for` statement.
fn clause_binding<'t>(scope: Node<'t>, name: &str, pos: usize, source: &str) -> Option<Local<'t>> {
    if let Some(initializer) = scope.child_by_field_name("initializer")
        && let Some(found) = statement_binding(initializer, name, pos, source)
    {
        return Some(found);
    }
    if scope.kind() == "type_switch_statement"
        && let Some(alias) = scope.child_by_field_name("alias")
        && list_has(alias, name, source)
    {
        return Some(Local::Opaque);
    }
    let mut cursor = scope.walk();
    for child in scope.named_children(&mut cursor) {
        match child.kind() {
            "for_clause" => {
                if let Some(initializer) = child.child_by_field_name("initializer")
                    && let Some(found) = statement_binding(initializer, name, pos, source)
                {
                    return Some(found);
                }
            }
            "range_clause" if child.end_byte() <= pos => {
                let declares = text(child, source).contains(":=");
                if declares && child.child_by_field_name("left").is_some_and(|left| list_has(left, name, source)) {
                    return Some(Local::Opaque);
                }
            }
            _ => {}
        }
    }
    None
}
