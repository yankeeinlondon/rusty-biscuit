//! The package-only syntax facts the ecma resolver reads from one source's
//! own text: its import bindings, what each local value was declared as,
//! the receiver of each member access, and its local ESM and CommonJS
//! exports. Facts are keyed by byte offsets of name tokens, so they join the
//! file's records and occurrences by span; nothing here is persisted.

use std::collections::HashMap;

use tree_sitter::Node;

use super::super::resolver::ResolutionLimit;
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

/// A local bound to one member of a `require` (or dynamic `import()`)
/// result: `const { read } = require('./api')`, `const { read: parse } = …`
/// (`{ ["read"]: parse }`), `const parse = require('./api').read`
/// (`["read"]`), or a callback parameter pattern of
/// `import('./api').then(({ read }) => …)`.
#[derive(Debug, Clone)]
pub(crate) struct RequiredMember {
    pub local: String,
    /// The member's exported name: the outer key for a local in a nested
    /// pattern (`{ read: { name } }` binds `name` under `read`). `None` for
    /// a key the file computes (`{ [key]: parse }`), which may be any
    /// member; `limit` is then set.
    pub member: Option<String>,
    /// Empty when `limit` is set.
    pub specifier: String,
    pub statement: TextSpan,
    /// Why the binding cannot be proven: a computed specifier or dynamic
    /// `import()`, a default value, nested pattern, computed key or
    /// fallback (`require('./api') || {}`), or a `let`/`var` binding the
    /// file assigns again.
    pub limit: Option<ResolutionLimit>,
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
    /// By the offset of the local name.
    pub required_members: HashMap<u32, RequiredMember>,
    /// The offset of every identifier token spelling a required member's
    /// local name, declarations and uses alike.
    pub member_tokens: HashMap<String, Vec<u32>>,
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
            "call_expression" => import_callback(&mut facts, node, text),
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
        if !facts.assigned.contains(&name) {
            continue;
        }
        match facts.required_members.get_mut(&offset) {
            Some(member) => member.limit = member.limit.or(Some(ResolutionLimit::UnmodeledScopeRule)),
            None => {
                facts.locals.insert(offset, LocalValue::Reassignable);
            }
        }
    }
    if !facts.required_members.is_empty() {
        member_tokens(&mut facts, root, text);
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

/// The content of a plain string literal, or a template literal without
/// substitutions; `None` for anything computed.
fn literal(node: Node<'_>, text: &str) -> Option<String> {
    let plain = match node.kind() {
        "string" => true,
        "template_string" => {
            let mut cursor = node.walk();
            !node.named_children(&mut cursor).any(|child| child.kind() == "template_substitution")
        }
        _ => false,
    };
    if !plain {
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

/// `value` without the wrappers that leave its runtime value unchanged:
/// parentheses, `await`, and TypeScript's `as`, `satisfies`, `<T>` and
/// non-null `!`.
fn unwrapped(mut value: Node<'_>) -> Node<'_> {
    while matches!(
        value.kind(),
        "parenthesized_expression" | "await_expression" | "as_expression" | "satisfies_expression" | "non_null_expression" | "type_assertion"
    ) {
        // The expression is the first named child; a type, where written,
        // follows it (`<T>` precedes it, but is a `type_arguments` node).
        let mut cursor = value.walk();
        let Some(inner) = value.named_children(&mut cursor).find(|child| child.kind() != "type_arguments") else { break };
        value = inner;
    }
    value
}

/// What loads the module `value` evaluates to, wrappers aside:
/// `Some(Ok(specifier))` for `require(literal)`, `Some(Err(limit))` for a
/// computed `require` or a dynamic `import()`, `None` for anything else.
fn loaded(value: Node<'_>, text: &str) -> Option<Result<String, ResolutionLimit>> {
    let value = unwrapped(value);
    if value.kind() != "call_expression" {
        return None;
    }
    let function = value.child_by_field_name("function")?;
    if function.kind() == "import" {
        return Some(Err(ResolutionLimit::DynamicImport));
    }
    if function.kind() != "identifier" || text_of(function, text) != "require" {
        return None;
    }
    let arguments: Vec<Node<'_>> = value
        .child_by_field_name("arguments")
        .map(|arguments| {
            let mut cursor = arguments.walk();
            arguments.named_children(&mut cursor).collect()
        })
        .unwrap_or_default();
    Some(match arguments.as_slice() {
        [argument] => literal(*argument, text).ok_or(ResolutionLimit::DynamicImport),
        _ => Err(ResolutionLimit::DynamicImport),
    })
}

/// `loaded`, also through a fallback (`require('./api') || {}`, `?? {}`),
/// with the limit the fallback imposes: which operand the value is
/// depends on the module value's truthiness, which the resolver does not
/// model, and the fallback may supply a member of its own.
fn loaded_or_fallback(value: Node<'_>, text: &str) -> Option<(Result<String, ResolutionLimit>, Option<ResolutionLimit>)> {
    let value = unwrapped(value);
    if value.kind() == "binary_expression"
        && value.child_by_field_name("operator").is_some_and(|operator| matches!(operator.kind(), "||" | "??"))
    {
        let source = loaded(value.child_by_field_name("left")?, text)?;
        return Some((source, Some(ResolutionLimit::UnsupportedForm)));
    }
    loaded(value, text).map(|source| (source, None))
}

/// Whether `node` is in a `const` declaration.
fn constant(node: Node<'_>) -> bool {
    node.parent().is_some_and(|declaration| {
        declaration.kind() == "lexical_declaration" && declaration.child(0).is_some_and(|keyword| keyword.kind() == "const")
    })
}

/// Records the members a declarator binds from a loaded module: an object
/// pattern over it, or a statically named member of it. A type annotation
/// on the declarator changes neither.
fn required_members(facts: &mut FileFacts, node: Node<'_>, name: Node<'_>, value: Node<'_>, text: &str) {
    let binder = Binder { statement: text_span_for_node(node.parent().unwrap_or(node)), constant: constant(node) };
    if name.kind() == "identifier" {
        let value = unwrapped(value);
        let (object, member) = match value.kind() {
            "member_expression" => {
                let property = value.child_by_field_name("property").filter(|property| property.kind() == "property_identifier");
                (value.child_by_field_name("object"), property.map(|property| text_of(property, text).to_string()))
            }
            // `[key]` with a computed key may be any member.
            "subscript_expression" => {
                (value.child_by_field_name("object"), value.child_by_field_name("index").and_then(|index| literal(index, text)))
            }
            _ => return,
        };
        let Some((source, fallback)) = object.and_then(|object| loaded_or_fallback(object, text)) else { return };
        binder.bind(facts, name, member, &source, fallback, text);
        return;
    }
    let Some((source, fallback)) = loaded_or_fallback(value, text) else { return };
    binder.pattern(facts, name, &source, fallback, text);
}

/// Records the members a parameter pattern binds from a dynamic import's
/// result: `import('./api').then(({ read }) => …)`, or a `function`
/// callback. Like the `await import()` declarator, each is limited.
fn import_callback(facts: &mut FileFacts, node: Node<'_>, text: &str) {
    let Some(function) = node.child_by_field_name("function").filter(|function| function.kind() == "member_expression") else {
        return;
    };
    let is_then = function.child_by_field_name("property").is_some_and(|property| text_of(property, text) == "then");
    let imported = function.child_by_field_name("object").map(unwrapped).is_some_and(|object| {
        object.kind() == "call_expression" && object.child_by_field_name("function").is_some_and(|callee| callee.kind() == "import")
    });
    if !is_then || !imported {
        return;
    }
    let Some(callback) = node.child_by_field_name("arguments").and_then(|arguments| arguments.named_child(0)) else { return };
    if !matches!(callback.kind(), "arrow_function" | "function_expression" | "function") {
        return;
    }
    let Some(mut pattern) = callback.child_by_field_name("parameters").and_then(|parameters| parameters.named_child(0)) else {
        return;
    };
    // TypeScript wraps the pattern in a parameter node; either language may
    // give it a default (`({ read } = {})`).
    if matches!(pattern.kind(), "required_parameter" | "optional_parameter") {
        let Some(inner) = pattern.child_by_field_name("pattern") else { return };
        pattern = inner;
    }
    if pattern.kind() == "assignment_pattern" {
        let Some(left) = pattern.child_by_field_name("left") else { return };
        pattern = left;
    }
    if pattern.kind() != "object_pattern" {
        return;
    }
    let binder = Binder { statement: text_span_for_node(node), constant: true };
    binder.pattern(facts, pattern, &Err(ResolutionLimit::DynamicImport), None, text);
}

/// Where a required member's bindings were written.
struct Binder {
    statement: TextSpan,
    /// A `let`/`var` binding is settled against later writes.
    constant: bool,
}

impl Binder {
    fn bind(
        &self,
        facts: &mut FileFacts,
        local: Node<'_>,
        member: Option<String>,
        source: &Result<String, ResolutionLimit>,
        limit: Option<ResolutionLimit>,
        text: &str,
    ) {
        let (specifier, limit) = match source {
            Ok(specifier) => (specifier.clone(), limit),
            Err(source_limit) => (String::new(), Some(*source_limit)),
        };
        let limit = if member.is_none() { limit.or(Some(ResolutionLimit::UnsupportedForm)) } else { limit };
        let local_name = text_of(local, text).to_string();
        if !self.constant {
            facts.mutable.push((start(local), local_name.clone()));
        }
        facts.required_members.insert(start(local), RequiredMember {
            local: local_name,
            member,
            specifier,
            statement: self.statement.clone(),
            limit,
        });
    }

    /// The members an object pattern over the loaded module binds; `limit`
    /// applies to every one.
    fn pattern(
        &self,
        facts: &mut FileFacts,
        pattern: Node<'_>,
        source: &Result<String, ResolutionLimit>,
        limit: Option<ResolutionLimit>,
        text: &str,
    ) {
        if pattern.kind() != "object_pattern" {
            return;
        }
        let mut cursor = pattern.walk();
        for entry in pattern.named_children(&mut cursor) {
            match entry.kind() {
                "shorthand_property_identifier_pattern" => {
                    self.bind(facts, entry, Some(text_of(entry, text).to_string()), source, limit, text);
                }
                // `{ read = fallback }`: the default stands in when the member
                // is undefined, which no declaration record settles.
                "object_assignment_pattern" => {
                    if let Some(left) =
                        entry.child_by_field_name("left").filter(|left| left.kind() == "shorthand_property_identifier_pattern")
                    {
                        let member = Some(text_of(left, text).to_string());
                        self.bind(facts, left, member, source, limit.or(Some(ResolutionLimit::UnsupportedForm)), text);
                    }
                }
                "pair_pattern" => {
                    let (Some(key), Some(value)) = (entry.child_by_field_name("key"), entry.child_by_field_name("value")) else {
                        continue;
                    };
                    // A literal computed key (`["read"]`) names the member as
                    // `read` does; any other computed key may be any member.
                    let member = match key.kind() {
                        "property_identifier" => Some(text_of(key, text).to_string()),
                        "computed_property_name" => key.named_child(0).and_then(|inner| literal(inner, text)),
                        _ => match literal(key, text) {
                            Some(member) => Some(member),
                            None => continue,
                        },
                    };
                    match value.kind() {
                        "identifier" => self.bind(facts, value, member, source, limit, text),
                        // A default value (`{ read: parse = f }`), or a pattern
                        // over the member's own members: each local is kept,
                        // unproven, under the member written as the key.
                        _ => {
                            let mut locals = Vec::new();
                            pattern_locals(value, &mut locals);
                            for local in locals {
                                self.bind(
                                    facts,
                                    local,
                                    member.clone(),
                                    source,
                                    limit.or(Some(ResolutionLimit::UnsupportedForm)),
                                    text,
                                );
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

/// The identifiers a destructuring pattern binds (a default value's
/// expression binds none).
fn pattern_locals<'t>(pattern: Node<'t>, out: &mut Vec<Node<'t>>) {
    match pattern.kind() {
        "identifier" | "shorthand_property_identifier_pattern" => out.push(pattern),
        "assignment_pattern" | "object_assignment_pattern" => {
            if let Some(left) = pattern.child_by_field_name("left") {
                pattern_locals(left, out);
            }
        }
        "pair_pattern" => {
            if let Some(value) = pattern.child_by_field_name("value") {
                pattern_locals(value, out);
            }
        }
        _ => {
            let mut cursor = pattern.walk();
            for child in pattern.named_children(&mut cursor) {
                pattern_locals(child, out);
            }
        }
    }
}

fn member_tokens(facts: &mut FileFacts, root: Node<'_>, text: &str) {
    let locals: std::collections::HashSet<&str> = facts.required_members.values().map(|member| member.local.as_str()).collect();
    let mut tokens: HashMap<String, Vec<u32>> = HashMap::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if matches!(node.kind(), "identifier" | "shorthand_property_identifier_pattern" | "shorthand_property_identifier") {
            let name = text_of(node, text);
            if locals.contains(name) {
                tokens.entry(name.to_string()).or_default().push(start(node));
            }
        }
        let mut cursor = node.walk();
        stack.extend(node.children(&mut cursor));
    }
    facts.member_tokens = tokens;
}

fn declarator(facts: &mut FileFacts, node: Node<'_>, text: &str) {
    if let (Some(name), Some(value)) = (node.child_by_field_name("name"), node.child_by_field_name("value")) {
        required_members(facts, node, name, value, text);
    }
    let Some(name) = node.child_by_field_name("name").filter(|name| name.kind() == "identifier") else { return };
    let value = node.child_by_field_name("value").map(unwrapped);
    let loaded = value.and_then(|value| loaded(value, text));
    // A literal `require` names the module the local is, whatever type the
    // annotation describes it as.
    if let Some(annotation) = node.child_by_field_name("type")
        && !matches!(loaded, Some(Ok(_)))
    {
        facts.locals.insert(start(name), type_value(annotation));
        return;
    }
    let Some(value) = value else { return };
    let constant = constant(node);
    let fact = match (value.kind(), loaded) {
        (_, Some(Ok(specifier))) => {
            LocalValue::Required { specifier, statement: text_span_for_node(node.parent().unwrap_or(node)) }
        }
        (_, Some(Err(_))) => LocalValue::Dynamic,
        ("new_expression", None) => match value.child_by_field_name("constructor").filter(|class| class.kind() == "identifier") {
            Some(class) => LocalValue::Constructed(start(class)),
            None => return,
        },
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
