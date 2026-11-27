//! The package-only syntax facts the ecma resolver reads from one source's
//! own text: its import bindings, what each local value was declared as,
//! the receiver of each member access, and its local ESM and CommonJS
//! exports. Facts are keyed by byte offsets of name tokens, so they join the
//! file's records and occurrences by span; nothing here is persisted.

use std::collections::HashMap;

use tree_sitter::Node;

use crate::file::extract::text_span_for_node;
use crate::file::source_file::SourceFile;
use crate::shared::TextSpan;

/// How a module binding is loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Loader {
    Import,
    Require,
}

/// What an import binding takes from its module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ImportKind {
    /// One export by name (`default` for a default import).
    Named(String),
    /// The whole module (`import * as m`, TypeScript `import m = require()`).
    Namespace,
}

#[derive(Debug, Clone)]
pub(crate) struct ImportBinding {
    pub kind: ImportKind,
    pub specifier: String,
    pub loader: Loader,
    pub statement: TextSpan,
}

/// What a declarator or parameter was written as, for member receivers.
#[derive(Debug, Clone)]
pub(crate) enum LocalValue {
    /// An annotation naming one type; the offset of the type's name.
    Typed(u32),
    /// An annotation the resolver does not model (union, nested, array).
    TypedOther,
    /// `const x = new C()`; the offset of `C`.
    Constructed(u32),
    /// A construction or require result in a `let`/`var` binding that the
    /// file assigns again.
    Reassignable,
    /// `require('literal')`.
    Required { specifier: String, statement: TextSpan },
    /// `import()`, or `require` of a computed specifier.
    Dynamic,
}

/// The receiver of a member access.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Receiver {
    /// A plain identifier; its offset.
    Identifier(u32),
    /// `this` in a method of a declared class; the offset of the class name.
    This(u32),
    /// Anything else.
    Other,
}

/// What a local export names.
#[derive(Debug, Clone)]
pub(crate) enum Exported {
    /// The declaration whose name starts at this offset.
    Declaration(u32),
    /// A module-level name (`export { a }`, `export default a`, `exports.x = a`).
    Name(String),
    /// A value with no declaration record (`export default 1`).
    Anonymous,
}

#[derive(Debug, Default)]
pub(crate) struct FileFacts {
    /// By the offset of the local name.
    pub imports: HashMap<u32, ImportBinding>,
    /// By the offset of the declared name.
    pub locals: HashMap<u32, LocalValue>,
    /// By the offset of the member name.
    pub receivers: HashMap<u32, Receiver>,
    /// Local ESM exports, by exported name; forwarding `export … from`
    /// statements are the re-export report's.
    pub exports: Vec<(String, Exported)>,
    /// CommonJS `module.exports` / `exports` members, by exported name.
    pub cjs: Vec<(String, Exported)>,
    /// The file assigns CommonJS exports at all.
    pub has_cjs: bool,
    cjs_whole: usize,
    cjs_members: bool,
    /// CommonJS exports the resolver cannot read definitely: the whole
    /// object replaced by a non-literal, a spread, or mixed and repeated
    /// assignments.
    pub cjs_uncertain: bool,
    /// TypeScript `export =` or `export import`.
    pub unsupported_export: bool,
    /// `let`/`var` declarators with a construction or require value, by
    /// offset and name, settled against `assigned` once the walk ends.
    mutable: Vec<(u32, String)>,
    /// Identifiers written to by an assignment or update anywhere.
    assigned: std::collections::HashSet<String>,
}

/// Parses `source` and collects its facts; `None` when it cannot be parsed.
pub(crate) fn collect(source: &SourceFile) -> Option<FileFacts> {
    let tree = source.clone().parse().ok()?;
    let root = tree.root_node();
    let text = tree.source();
    let mut facts = FileFacts::default();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        match node.kind() {
            "import_statement" => import_statement(&mut facts, node, text),
            "export_statement" => export_statement(&mut facts, node, text),
            "variable_declarator" => declarator(&mut facts, node, text),
            "required_parameter" | "optional_parameter" => parameter(&mut facts, node),
            "member_expression" => member(&mut facts, node),
            "assignment_expression" | "augmented_assignment_expression" | "for_in_statement" => {
                if let Some(left) = node.child_by_field_name("left") {
                    assigned(&mut facts, left, text);
                }
            }
            "update_expression" => {
                if let Some(argument) = node.child_by_field_name("argument") {
                    assigned(&mut facts, argument, text);
                }
            }
            "expression_statement" if node.parent().is_some_and(|parent| parent.kind() == "program") => {
                commonjs(&mut facts, node, text);
            }
            _ => {}
        }
        let mut cursor = node.walk();
        stack.extend(node.children(&mut cursor));
    }
    for (offset, name) in std::mem::take(&mut facts.mutable) {
        if facts.assigned.contains(&name) {
            facts.locals.insert(offset, LocalValue::Reassignable);
        }
    }
    facts.has_cjs = facts.cjs_whole > 0 || facts.cjs_members;
    let mut seen = std::collections::HashSet::new();
    // A repeated whole-object assignment, or one mixed with member
    // assignments, is order-dependent; so is a member assigned twice.
    if facts.cjs_whole > 1
        || (facts.cjs_whole > 0 && facts.cjs_members)
        || facts.cjs.iter().any(|(name, _)| !seen.insert(name.clone()))
    {
        facts.cjs_uncertain = true;
    }
    Some(facts)
}

/// Records the identifiers a write target binds: a plain name, or every
/// name in a destructuring pattern (a member target writes no binding).
fn assigned(facts: &mut FileFacts, target: Node<'_>, text: &str) {
    match target.kind() {
        "identifier" | "shorthand_property_identifier_pattern" => {
            facts.assigned.insert(text_of(target, text).to_string());
        }
        "member_expression" | "subscript_expression" => {}
        _ => {
            let mut cursor = target.walk();
            for child in target.named_children(&mut cursor) {
                assigned(facts, child, text);
            }
        }
    }
}

fn text_of<'t>(node: Node<'_>, text: &'t str) -> &'t str {
    node.utf8_text(text.as_bytes()).unwrap_or_default()
}

/// The content of a plain string literal; `None` for anything computed.
fn literal(node: Node<'_>, text: &str) -> Option<String> {
    if node.kind() != "string" {
        return None;
    }
    let written = text_of(node, text);
    let inner = written.get(1..written.len().checked_sub(1)?)?;
    (!inner.contains('\\')).then(|| inner.to_string())
}

fn start(node: Node<'_>) -> u32 {
    u32::try_from(node.start_byte()).unwrap_or(u32::MAX)
}

fn import_statement(facts: &mut FileFacts, node: Node<'_>, text: &str) {
    let statement = text_span_for_node(node);
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        match child.kind() {
            "import_clause" => {
                let Some(specifier) = node.child_by_field_name("source").and_then(|source| literal(source, text)) else {
                    continue;
                };
                let mut bind = |local: Node<'_>, kind: ImportKind| {
                    facts.imports.insert(start(local), ImportBinding {
                        kind,
                        specifier: specifier.clone(),
                        loader: Loader::Import,
                        statement: statement.clone(),
                    });
                };
                let mut inner = child.walk();
                for part in child.named_children(&mut inner) {
                    match part.kind() {
                        "identifier" => bind(part, ImportKind::Named("default".into())),
                        "namespace_import" => {
                            if let Some(local) = part.named_child(0) {
                                bind(local, ImportKind::Namespace);
                            }
                        }
                        "named_imports" => {
                            let mut specifiers = part.walk();
                            for item in part.named_children(&mut specifiers).filter(|item| item.kind() == "import_specifier") {
                                let Some(name) = item.child_by_field_name("name") else { continue };
                                let imported = literal(name, text).unwrap_or_else(|| text_of(name, text).to_string());
                                let local = item.child_by_field_name("alias").unwrap_or(name);
                                bind(local, ImportKind::Named(imported));
                            }
                        }
                        _ => {}
                    }
                }
            }
            "import_require_clause" => {
                let (Some(local), Some(specifier)) =
                    (child.named_child(0), child.child_by_field_name("source").and_then(|source| literal(source, text)))
                else {
                    continue;
                };
                facts.imports.insert(start(local), ImportBinding {
                    kind: ImportKind::Namespace,
                    specifier,
                    loader: Loader::Require,
                    statement: statement.clone(),
                });
            }
            _ => {}
        }
    }
}

fn has_token(node: Node<'_>, token: &str) -> bool {
    let mut cursor = node.walk();
    node.children(&mut cursor).any(|child| !child.is_named() && child.kind() == token)
}

/// The name tokens a declaration introduces.
fn declared_names<'t>(declaration: Node<'t>) -> Vec<Node<'t>> {
    match declaration.kind() {
        "lexical_declaration" | "variable_declaration" => {
            let mut cursor = declaration.walk();
            declaration
                .named_children(&mut cursor)
                .filter(|child| child.kind() == "variable_declarator")
                .filter_map(|declarator| declarator.child_by_field_name("name"))
                .filter(|name| name.kind() == "identifier")
                .collect()
        }
        "ambient_declaration" => {
            let mut cursor = declaration.walk();
            declaration.named_children(&mut cursor).flat_map(declared_names).collect()
        }
        _ => declaration.child_by_field_name("name").into_iter().collect(),
    }
}

fn export_statement(facts: &mut FileFacts, node: Node<'_>, text: &str) {
    if node.child_by_field_name("source").is_some() {
        return;
    }
    let default = has_token(node, "default");
    if let Some(declaration) = node.child_by_field_name("declaration") {
        if declaration.kind() == "import_alias" {
            facts.unsupported_export = true;
            return;
        }
        let names = declared_names(declaration);
        if default {
            let exported = names.first().map_or(Exported::Anonymous, |name| Exported::Declaration(start(*name)));
            facts.exports.push(("default".into(), exported));
        } else {
            for name in names {
                facts.exports.push((text_of(name, text).to_string(), Exported::Declaration(start(name))));
            }
        }
        return;
    }
    if let Some(value) = node.child_by_field_name("value") {
        let exported = match value.kind() {
            "identifier" => Exported::Name(text_of(value, text).to_string()),
            _ => match value.child_by_field_name("name") {
                Some(name) if matches!(value.kind(), "class" | "function_expression" | "function") => {
                    Exported::Declaration(start(name))
                }
                _ => Exported::Anonymous,
            },
        };
        facts.exports.push(("default".into(), exported));
        return;
    }
    let mut cursor = node.walk();
    for clause in node.named_children(&mut cursor).filter(|child| child.kind() == "export_clause") {
        let mut specifiers = clause.walk();
        for item in clause.named_children(&mut specifiers).filter(|item| item.kind() == "export_specifier") {
            let Some(name) = item.child_by_field_name("name") else { continue };
            let local = text_of(name, text).to_string();
            let exported = item
                .child_by_field_name("alias")
                .map_or_else(|| local.clone(), |alias| literal(alias, text).unwrap_or_else(|| text_of(alias, text).to_string()));
            facts.exports.push((exported, Exported::Name(local)));
        }
    }
    if has_token(node, "=") {
        facts.unsupported_export = true;
    }
}

fn type_value(annotation: Node<'_>) -> LocalValue {
    let Some(written) = annotation.named_child(0) else { return LocalValue::TypedOther };
    let named = match written.kind() {
        "type_identifier" => Some(written),
        "generic_type" => written.child_by_field_name("name").filter(|name| name.kind() == "type_identifier"),
        _ => None,
    };
    named.map_or(LocalValue::TypedOther, |name| LocalValue::Typed(start(name)))
}

fn declarator(facts: &mut FileFacts, node: Node<'_>, text: &str) {
    let Some(name) = node.child_by_field_name("name").filter(|name| name.kind() == "identifier") else { return };
    if let Some(annotation) = node.child_by_field_name("type") {
        facts.locals.insert(start(name), type_value(annotation));
        return;
    }
    let Some(mut value) = node.child_by_field_name("value") else { return };
    if value.kind() == "await_expression"
        && let Some(inner) = value.named_child(0)
    {
        value = inner;
    }
    let constant = node.parent().is_some_and(|declaration| {
        declaration.kind() == "lexical_declaration" && declaration.child(0).is_some_and(|keyword| keyword.kind() == "const")
    });
    let fact = match value.kind() {
        "new_expression" => match value.child_by_field_name("constructor").filter(|class| class.kind() == "identifier") {
            Some(class) => LocalValue::Constructed(start(class)),
            None => return,
        },
        "call_expression" => {
            let Some(function) = value.child_by_field_name("function") else { return };
            match function.kind() {
                "import" => LocalValue::Dynamic,
                "identifier" if text_of(function, text) == "require" => {
                    let arguments: Vec<Node<'_>> = value
                        .child_by_field_name("arguments")
                        .map(|arguments| {
                            let mut cursor = arguments.walk();
                            arguments.named_children(&mut cursor).collect()
                        })
                        .unwrap_or_default();
                    match arguments.as_slice() {
                        [argument] => match literal(*argument, text) {
                            Some(specifier) => LocalValue::Required {
                                specifier,
                                statement: text_span_for_node(node.parent().unwrap_or(node)),
                            },
                            None => LocalValue::Dynamic,
                        },
                        _ => LocalValue::Dynamic,
                    }
                }
                _ => return,
            }
        }
        _ => return,
    };
    if !constant {
        facts.mutable.push((start(name), text_of(name, text).to_string()));
    }
    facts.locals.insert(start(name), fact);
}

fn parameter(facts: &mut FileFacts, node: Node<'_>) {
    let Some(pattern) = node.child_by_field_name("pattern").filter(|pattern| pattern.kind() == "identifier") else { return };
    if let Some(annotation) = node.child_by_field_name("type") {
        facts.locals.insert(start(pattern), type_value(annotation));
    }
}

fn member(facts: &mut FileFacts, node: Node<'_>) {
    let (Some(object), Some(property)) = (node.child_by_field_name("object"), node.child_by_field_name("property")) else {
        return;
    };
    let receiver = match object.kind() {
        "identifier" => Receiver::Identifier(start(object)),
        "this" => enclosing_class(node).map_or(Receiver::Other, Receiver::This),
        _ => Receiver::Other,
    };
    facts.receivers.insert(start(property), receiver);
}

/// The name offset of the declared class whose method `this` is in. A
/// non-arrow function, an object-literal method or a class expression in
/// between rebinds or hides it.
fn enclosing_class(node: Node<'_>) -> Option<u32> {
    let mut current = node.parent();
    while let Some(ancestor) = current {
        match ancestor.kind() {
            "function_declaration" | "function_expression" | "function" | "generator_function_declaration"
            | "generator_function" | "class" | "program" => return None,
            "method_definition" if ancestor.parent().is_none_or(|parent| parent.kind() != "class_body") => return None,
            "class_declaration" | "abstract_class_declaration" => {
                return ancestor.child_by_field_name("name").map(start);
            }
            _ => {}
        }
        current = ancestor.parent();
    }
    None
}

/// `module.exports = { … }`, `module.exports.x = …` and `exports.x = …` at
/// file level.
fn commonjs(facts: &mut FileFacts, node: Node<'_>, text: &str) {
    let Some(assignment) = node.named_child(0).filter(|child| child.kind() == "assignment_expression") else { return };
    let (Some(left), Some(right)) = (assignment.child_by_field_name("left"), assignment.child_by_field_name("right")) else {
        return;
    };
    if left.kind() != "member_expression" {
        return;
    }
    let path = text_of(left, text).replace(char::is_whitespace, "");
    let value = |value: Node<'_>| match value.kind() {
        "identifier" => Exported::Name(text_of(value, text).to_string()),
        _ => Exported::Anonymous,
    };
    if path == "module.exports" {
        facts.cjs_whole += 1;
        if right.kind() != "object" {
            facts.cjs_uncertain = true;
            return;
        }
        let mut cursor = right.walk();
        for entry in right.named_children(&mut cursor) {
            match entry.kind() {
                "shorthand_property_identifier" => {
                    let name = text_of(entry, text).to_string();
                    facts.cjs.push((name.clone(), Exported::Name(name)));
                }
                "pair" => {
                    let (Some(key), Some(item)) = (entry.child_by_field_name("key"), entry.child_by_field_name("value")) else {
                        continue;
                    };
                    let key = match key.kind() {
                        "property_identifier" => text_of(key, text).to_string(),
                        "string" => match literal(key, text) {
                            Some(key) => key,
                            None => {
                                facts.cjs_uncertain = true;
                                continue;
                            }
                        },
                        _ => {
                            facts.cjs_uncertain = true;
                            continue;
                        }
                    };
                    facts.cjs.push((key, value(item)));
                }
                "comment" => {}
                _ => facts.cjs_uncertain = true,
            }
        }
        return;
    }
    let member = path.strip_prefix("module.exports.").or_else(|| path.strip_prefix("exports."));
    if let Some(member) = member {
        if !member.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$') {
            facts.cjs_uncertain = true;
            return;
        }
        facts.cjs_members = true;
        facts.cjs.push((member.to_string(), value(right)));
    }
}
