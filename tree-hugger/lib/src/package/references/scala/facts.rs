//! Package-only syntax facts of one Scala file: its package path, top-level
//! definitions with their template members, imports and exports, plus the
//! lexical binding search a use site needs.

use tree_sitter::{Node, Parser, Tree};

use crate::file::extract::text_span_for_node;
use crate::shared::{ProgrammingLanguage, TextSpan};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DefKind {
    Class,
    Trait,
    Object,
    Enum,
    Def,
    Val,
    Type,
    /// A Scala 3 `extension` method.
    Extension,
}

#[derive(Debug, Clone)]
pub(super) struct Def {
    pub name: String,
    pub name_start: u32,
    pub kind: DefKind,
    pub final_: bool,
    pub inherits: bool,
    /// Template members, enum cases and `val`/`var` (or case class)
    /// constructor parameters.
    pub members: Vec<Def>,
    /// The template body's exports.
    pub exports: Vec<Clause>,
    /// A `type` alias's written type, as a byte range.
    pub alias: Option<(usize, usize)>,
}

/// One selector of an import or export clause.
#[derive(Debug, Clone)]
pub(super) struct Selector {
    pub name: String,
    /// The bound name; `None` hides the name (`C => _`, `C as _`).
    pub bound: Option<String>,
}

/// An `import` or `export` clause.
#[derive(Debug, Clone)]
pub(super) struct Clause {
    /// The written qualifier path (`a.b` of `import a.b.C`).
    pub prefix: Vec<String>,
    pub selectors: Vec<Selector>,
    pub wildcard: bool,
    /// Several clauses the grammar joined into one node (`export a.b, c.d`),
    /// whose boundaries are lost.
    pub joined: bool,
    /// The enclosing block, template body or file. The import is visible
    /// from its statement onward within this range.
    pub scope: (usize, usize),
    pub statement: TextSpan,
}

#[derive(Debug, Default)]
pub(super) struct Facts {
    /// The file's package path (`a.b.c` from `package a.b` / `package c`);
    /// empty for the root package.
    pub package: String,
    /// Every package whose members are visible: each prefix a chained
    /// package clause opens.
    pub open_packages: Vec<String>,
    pub package_clause: Option<TextSpan>,
    /// A packaging block (`package p { … }`) the model does not place.
    pub packaging: bool,
    pub defs: Vec<Def>,
    pub imports: Vec<Clause>,
    /// Top-level exports, which the model does not follow.
    pub top_exports: bool,
    /// A `given`, `implicit` definition or `extension`, which can add
    /// members to any type.
    pub conversions: bool,
}

pub(super) struct Syntax {
    pub tree: Tree,
    pub text: String,
    pub facts: Facts,
}

pub(super) fn parse(text: &str) -> Option<Syntax> {
    let mut parser = Parser::new();
    parser.set_language(&ProgrammingLanguage::Scala.tree_sitter_language().ok()?).ok()?;
    let tree = parser.parse(text, None)?;
    let facts = extract(tree.root_node(), text);
    Some(Syntax { tree, text: text.to_string(), facts })
}

pub(super) fn text<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    node.utf8_text(source.as_bytes()).unwrap_or_default()
}

/// A name as written, without backquotes.
pub(super) fn bare(node: Node<'_>, source: &str) -> String {
    text(node, source).trim_matches('`').to_string()
}

fn modifiers(node: Node<'_>, source: &str) -> String {
    let mut cursor = node.walk();
    let found = node.children(&mut cursor).find(|child| child.kind() == "modifiers");
    found.map(|modifiers| text(modifiers, source).to_string()).unwrap_or_default()
}

fn has_word(haystack: &str, word: &str) -> bool {
    haystack.split(|c: char| !c.is_alphanumeric() && c != '_').any(|part| part == word)
}

fn extract(root: Node<'_>, source: &str) -> Facts {
    let mut facts = Facts::default();
    let mut cursor = root.walk();
    for node in root.named_children(&mut cursor) {
        match node.kind() {
            "package_clause" => {
                if node.child_by_field_name("body").is_some() {
                    facts.packaging = true;
                    continue;
                }
                let Some(name) = node.child_by_field_name("name") else { continue };
                let mut inner = name.walk();
                for part in name.named_children(&mut inner).filter(|part| part.kind() == "identifier") {
                    if !facts.package.is_empty() {
                        facts.package.push('.');
                    }
                    facts.package.push_str(&bare(part, source));
                }
                facts.open_packages.push(facts.package.clone());
                facts.package_clause = Some(text_span_for_node(node));
            }
            "import_declaration" => {
                if let Some(clause) = clause(node, source, (root.start_byte(), root.end_byte())) {
                    facts.imports.push(clause);
                }
            }
            "export_declaration" => facts.top_exports = true,
            _ => {
                if let Some(def) = definition(node, source) {
                    facts.defs.push(def);
                }
            }
        }
    }
    // Imports inside templates and blocks are visible in their scope.
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        let conversion = match node.kind() {
            "given_definition" | "extension_definition" => true,
            "class_definition" | "function_definition" | "object_definition" => has_word(&modifiers(node, source), "implicit"),
            _ => false,
        };
        facts.conversions |= conversion;
        let mut inner = node.walk();
        for child in node.named_children(&mut inner) {
            if child.kind() == "import_declaration" && node != root {
                if let Some(clause) = clause(child, source, (node.start_byte(), node.end_byte())) {
                    facts.imports.push(clause);
                }
            } else {
                stack.push(child);
            }
        }
    }
    facts
}

fn definition(node: Node<'_>, source: &str) -> Option<Def> {
    let modifiers = modifiers(node, source);
    let kind = match node.kind() {
        "class_definition" => DefKind::Class,
        "trait_definition" => DefKind::Trait,
        "object_definition" => DefKind::Object,
        "enum_definition" => DefKind::Enum,
        "function_definition" | "function_declaration" => DefKind::Def,
        "val_definition" | "var_definition" | "val_declaration" | "var_declaration" => DefKind::Val,
        "type_definition" => DefKind::Type,
        "extension_definition" => DefKind::Extension,
        _ => return None,
    };
    let name = if kind == DefKind::Extension {
        let mut cursor = node.walk();
        node.named_children(&mut cursor)
            .find(|child| child.kind() == "function_definition")
            .and_then(|function| function.child_by_field_name("name"))?
    } else {
        node.child_by_field_name("name").or_else(|| node.child_by_field_name("pattern")).filter(|name| name.kind() != "tuple_pattern")?
    };
    let mut cursor = node.walk();
    let case = node.children(&mut cursor).any(|child| child.kind() == "case");
    let body = node.child_by_field_name("body").filter(|body| matches!(body.kind(), "template_body" | "enum_body"));
    let (mut members, exports) = body.map(|body| template(body, source)).unwrap_or_default();
    if let Some(parameters) = node.child_by_field_name("class_parameters") {
        let mut inner = parameters.walk();
        for parameter in parameters.named_children(&mut inner) {
            let mut tokens = parameter.walk();
            let field = case || parameter.children(&mut tokens).any(|token| matches!(token.kind(), "val" | "var"));
            if let (true, Some(name)) = (field, parameter.child_by_field_name("name")) {
                members.push(leaf(name, source, DefKind::Val, false));
            }
        }
    }
    let alias = (kind == DefKind::Type).then(|| node.child_by_field_name("type")).flatten().map(|written| (written.start_byte(), written.end_byte()));
    Some(Def {
        name: bare(name, source),
        name_start: name.start_byte() as u32,
        kind,
        final_: has_word(&modifiers, "final"),
        inherits: node.child_by_field_name("extend").is_some() || node.child_by_field_name("derive").is_some(),
        members,
        exports,
        alias,
    })
}

fn template(body: Node<'_>, source: &str) -> (Vec<Def>, Vec<Clause>) {
    let mut members = Vec::new();
    let mut exports = Vec::new();
    let mut stack = vec![body];
    while let Some(node) = stack.pop() {
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            match child.kind() {
                "export_declaration" => {
                    if let Some(clause) = clause(child, source, (body.start_byte(), body.end_byte())) {
                        exports.push(clause);
                    }
                }
                "enum_case_definitions" => stack.push(child),
                "simple_enum_case" | "full_enum_case" => {
                    if let Some(name) = child.child_by_field_name("name") {
                        members.push(leaf(name, source, DefKind::Object, true));
                    }
                }
                _ => {
                    if let Some(mut def) = definition(child, source) {
                        def.final_ |= matches!(def.kind, DefKind::Object | DefKind::Class | DefKind::Trait | DefKind::Enum);
                        members.push(def);
                    }
                }
            }
        }
    }
    (members, exports)
}

fn leaf(name: Node<'_>, source: &str, kind: DefKind, final_: bool) -> Def {
    Def {
        name: bare(name, source),
        name_start: name.start_byte() as u32,
        kind,
        final_,
        inherits: false,
        members: Vec::new(),
        exports: Vec::new(),
        alias: None,
    }
}

/// An import or export clause; `None` for a form the model does not read.
fn clause(node: Node<'_>, source: &str, scope: (usize, usize)) -> Option<Clause> {
    let mut cursor = node.walk();
    let mut prefix: Vec<String> =
        node.children_by_field_name("path", &mut cursor).filter(|part| part.kind() == "identifier").map(|part| bare(part, source)).collect();
    let mut selectors = Vec::new();
    let mut wildcard = false;
    let mut inner = node.walk();
    let tail = node.named_children(&mut inner).find(|child| matches!(child.kind(), "namespace_selectors" | "namespace_wildcard"));
    match tail {
        None => {
            let name = prefix.pop()?;
            selectors.push(Selector { bound: Some(name.clone()), name });
        }
        Some(wild) if wild.kind() == "namespace_wildcard" => {
            if text(wild, source).trim() == "given" {
                return None;
            }
            wildcard = true;
        }
        Some(list) => {
            let mut items = list.walk();
            for item in list.named_children(&mut items) {
                match item.kind() {
                    "identifier" => {
                        let name = bare(item, source);
                        selectors.push(Selector { bound: Some(name.clone()), name });
                    }
                    "arrow_renamed_identifier" | "as_renamed_identifier" => {
                        let (Some(name), Some(alias)) = (item.child_by_field_name("name"), item.child_by_field_name("alias")) else {
                            return None;
                        };
                        let bound = (alias.kind() != "wildcard" && text(alias, source) != "_").then(|| bare(alias, source));
                        selectors.push(Selector { name: bare(name, source), bound });
                    }
                    "namespace_wildcard" | "wildcard" => {
                        if text(item, source).trim() != "given" {
                            wildcard = true;
                        }
                    }
                    _ => return None,
                }
            }
        }
    }
    let mut tokens = node.walk();
    let joined = node.children(&mut tokens).any(|child| child.kind() == ",");
    Some(Clause { prefix, selectors, wildcard, joined, scope, statement: text_span_for_node(node) })
}

/// A lexical binding of a name.
#[derive(Debug, Clone, Copy)]
pub(super) enum Local<'t> {
    /// Bound with this written type node.
    Typed(Node<'t>),
    /// Bound once to this value expression.
    Value(Node<'t>),
    /// Any other binding (a pattern variable, a lambda parameter, a local
    /// definition, a type parameter).
    Opaque,
}

fn parameters_binding<'t>(list: Node<'t>, name: &str, source: &str) -> Option<Local<'t>> {
    let mut cursor = list.walk();
    for parameter in list.named_children(&mut cursor) {
        let Some(bound) = parameter.child_by_field_name("name") else { continue };
        if bare(bound, source) == name {
            return Some(parameter.child_by_field_name("type").map_or(Local::Opaque, Local::Typed));
        }
    }
    None
}

fn type_parameter(scope: Node<'_>, name: &str, pos: usize, source: &str) -> bool {
    let declares = |parameters: Node<'_>| {
        let mut cursor = parameters.walk();
        if parameters.children_by_field_name("name", &mut cursor).any(|bound| bare(bound, source) == name) {
            return true;
        }
        parameters.named_children(&mut cursor).any(|parameter| {
            matches!(parameter.kind(), "covariant_type_parameter" | "contravariant_type_parameter")
                && parameter.child_by_field_name("name").is_some_and(|bound| bare(bound, source) == name)
        })
    };
    if matches!(scope.kind(), "type_parameters" | "type_lambda") {
        return declares(scope);
    }
    // Methods place both value and type clauses in the `parameters` field.
    let mut cursor = scope.walk();
    scope
        .named_children(&mut cursor)
        .filter(|child| child.kind() == "type_parameters" && child.start_byte() <= pos)
        .any(declares)
}

/// Whether a pattern binds `name` (a lowercase variable or `name @ …`).
fn pattern_binds(pattern: Node<'_>, name: &str, source: &str) -> bool {
    let mut stack = vec![pattern];
    while let Some(node) = stack.pop() {
        if node.kind() == "identifier" && bare(node, source) == name {
            let in_type = node.parent().is_some_and(|parent| parent.kind().contains("type"));
            let stable = node.parent().is_some_and(|parent| parent.kind() == "stable_identifier");
            if !in_type && !stable && name.starts_with(|c: char| c.is_lowercase() || c == '_') {
                return true;
            }
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
    }
    false
}

/// The innermost lexical binding of `name` visible at `node`, short of a
/// template's members, which the caller looks up.
pub(super) fn local_binding<'t>(node: Node<'t>, name: &str, source: &str) -> Option<Local<'t>> {
    let pos = node.start_byte();
    let bare_type = node.kind() == "type_identifier";
    let type_context = bare_type || node.kind() == "stable_type_identifier";
    let mut current = node;
    while let Some(scope) = current.parent() {
        let found = match scope.kind() {
            "function_definition" | "function_declaration" | "given_definition" | "extension_definition" if !bare_type => {
                let mut cursor = scope.walk();
                let lists: Vec<Node<'t>> = scope.children(&mut cursor).filter(|child| child.kind() == "parameters").collect();
                lists.into_iter().find_map(|list| parameters_binding(list, name, source))
            }
            "class_definition" if !bare_type => scope.child_by_field_name("class_parameters").and_then(|list| parameters_binding(list, name, source)),
            "lambda_expression" if !bare_type => scope.child_by_field_name("parameters").and_then(|parameters| {
                if parameters.kind() == "identifier" {
                    (bare(parameters, source) == name).then_some(Local::Opaque)
                } else {
                    parameters_binding(parameters, name, source).map(|_| Local::Opaque)
                }
            }),
            "case_clause" if !bare_type => scope.child_by_field_name("pattern").filter(|pattern| pattern_binds(*pattern, name, source)).map(|_| Local::Opaque),
            "for_expression" if !bare_type => for_binding(scope, name, pos, source),
            "block" | "indented_block" => block_binding(scope, name, pos, source, bare_type),
            _ => None,
        };
        if found.is_some() {
            return found;
        }
        if type_context && type_parameter(scope, name, pos, source) {
            return Some(Local::Opaque);
        }
        current = scope;
    }
    None
}

fn for_binding<'t>(scope: Node<'t>, name: &str, pos: usize, source: &str) -> Option<Local<'t>> {
    let mut cursor = scope.walk();
    let enumerators = scope.children_by_field_name("enumerators", &mut cursor)
        .find(|child| child.kind() == "enumerators")?;
    let mut cursor = enumerators.walk();
    enumerators.named_children(&mut cursor).take_while(|entry| entry.end_byte() <= pos)
        .filter_map(|entry| entry.named_child(0).filter(|first| first.kind() != "guard"))
        .any(|pattern| pattern_binds(pattern, name, source))
        .then_some(Local::Opaque)
}

fn block_binding<'t>(scope: Node<'t>, name: &str, pos: usize, source: &str, bare_type: bool) -> Option<Local<'t>> {
    let mut cursor = scope.walk();
    for statement in scope.named_children(&mut cursor) {
        match statement.kind() {
            "val_definition" | "var_definition" if !bare_type && statement.end_byte() <= pos => {
                let Some(pattern) = statement.child_by_field_name("pattern") else { continue };
                if pattern.kind() == "identifier" && bare(pattern, source) == name {
                    return Some(match (statement.child_by_field_name("type"), statement.child_by_field_name("value")) {
                        (Some(written), _) => Local::Typed(written),
                        (None, Some(value)) => Local::Value(value),
                        _ => Local::Opaque,
                    });
                }
                if pattern.kind() != "identifier" && pattern_binds(pattern, name, source) {
                    return Some(Local::Opaque);
                }
            }
            // A block's local definitions are visible throughout it.
            "function_definition" | "object_definition" | "class_definition" | "trait_definition" | "type_definition"
                if (!bare_type || !matches!(statement.kind(), "function_definition" | "object_definition"))
                    && statement.child_by_field_name("name").is_some_and(|bound| bare(bound, source) == name) =>
            {
                return Some(Local::Opaque);
            }
            _ => {}
        }
    }
    None
}
