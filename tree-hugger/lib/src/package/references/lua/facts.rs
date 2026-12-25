//! Package-only facts of one Lua chunk: what each written `table.field`
//! receiver is bound to (a local bound once to a literal `require`, the
//! chunk's own returned table, or something unproven), the table the chunk
//! returns, writes through `require` aliases, and loader-state edits.
//!
//! Every name is resolved where it is written, by Lua's lexical scoping: a
//! `local` is visible after its statement to the end of its block, a
//! `local function` also in its own body, parameters and loop variables in
//! their body.

use std::collections::{HashMap, HashSet};

use tree_sitter::{Node, Parser};

use crate::file::extract::text_span_for_node;
use crate::package::references::resolver::ResolutionLimit;
use crate::shared::{ProgrammingLanguage, TextSpan};

/// What a written receiver (`m` in `m.f`) is bound to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Receiver {
    /// A local bound once, and never written through, to
    /// `require("<module>")`; `statement` is its declaration.
    Required { module: String, statement: TextSpan },
    /// The chunk's own returned table.
    Own { table: String },
    Limited(ResolutionLimit),
}

#[derive(Debug, Clone)]
pub(super) struct Member {
    pub field: String,
    pub receiver: Receiver,
}

/// A write through a `require` alias: the field (`None` when the alias is
/// handed to other code, which may change any field).
pub(super) type Mutation = (String, Option<String>);

#[derive(Debug, Default)]
pub(super) struct Facts {
    /// Field accesses (`t.f`, `t:f`) by the start byte of the field name.
    pub members: HashMap<usize, Member>,
    /// The chunk-level local table constructor the chunk's final
    /// `return NAME` returns.
    pub returned_table: Option<String>,
    /// The chunk names `package.path`, `package.cpath`, `package.loaded`,
    /// `package.preload`, `package.searchers` or `package.loaders`, or
    /// indexes `package` by a computed key.
    pub loader_state: bool,
    pub mutations: Vec<Mutation>,
}

/// Where a name is bound at one site.
#[derive(Clone, Copy)]
enum Decl<'t> {
    /// A `local` declaration (or `local function`), with the name's
    /// position among its names.
    Local { statement: Node<'t>, index: usize },
    /// A parameter or loop variable.
    Bound,
    Global,
}

type Key = (usize, String);

impl Facts {
    pub fn parse(source: &str) -> Self {
        let mut parser = Parser::new();
        let mut facts = Self::default();
        let tree = ProgrammingLanguage::Lua
            .tree_sitter_language()
            .ok()
            .and_then(|grammar| parser.set_language(&grammar).ok())
            .and_then(|()| parser.parse(source, None));
        let Some(tree) = tree else { return facts };
        let root = tree.root_node();
        let mut scan = Scan { source, reassigned: HashSet::new(), field_writes: HashMap::new(), escaped: HashSet::new(), require_written: false };
        scan.collect_writes(root);
        let returned = scan.returned_table(root);
        facts.returned_table = returned.as_ref().map(|(name, _)| name.clone());
        let mut aliases: HashMap<Key, String> = HashMap::new();
        let mut stack = vec![root];
        while let Some(node) = stack.pop() {
            let mut cursor = node.walk();
            stack.extend(node.children(&mut cursor));
            if node.kind() != "variable_declaration" {
                continue;
            }
            for (position, name) in declared_names(node).into_iter().enumerate() {
                let value = value_of(node, position).map(unparenthesized);
                if let Some(Ok(module)) = value.filter(|value| value.kind() == "function_call").map(|call| scan.required(call)) {
                    aliases.insert(scan.key(node, scan.text(name)), module);
                }
            }
        }
        let mut stack = vec![root];
        while let Some(node) = stack.pop() {
            let mut cursor = node.walk();
            stack.extend(node.children(&mut cursor));
            let field = match node.kind() {
                "dot_index_expression" => node.child_by_field_name("field"),
                "method_index_expression" => node.child_by_field_name("method"),
                "bracket_index_expression" => {
                    if scan.is_package(node) {
                        facts.loader_state = true;
                    }
                    None
                }
                _ => None,
            };
            let Some(field) = field.filter(|field| field.kind() == "identifier") else { continue };
            let name = scan.text(field).to_string();
            if scan.is_package(node) && matches!(name.as_str(), "path" | "cpath" | "loaded" | "preload" | "searchers" | "loaders") {
                facts.loader_state = true;
            }
            let receiver = scan.receiver(node, returned.as_ref());
            facts.members.insert(field.start_byte(), Member { field: name, receiver });
        }
        for (key, module) in &aliases {
            if scan.escaped.contains(key) {
                facts.mutations.push((module.clone(), None));
            }
            for field in scan.field_writes.get(key).into_iter().flatten() {
                facts.mutations.push((module.clone(), field.clone()));
            }
        }
        facts
    }
}

struct Scan<'s> {
    source: &'s str,
    /// Locals written after their declaration.
    reassigned: HashSet<Key>,
    /// Fields written through a local (`None`: an unknown key).
    field_writes: HashMap<Key, Vec<Option<String>>>,
    /// Locals handed to a call as an argument.
    escaped: HashSet<Key>,
    /// The global `require` is written somewhere in the chunk.
    require_written: bool,
}

impl<'s> Scan<'s> {
    fn text(&self, node: Node<'_>) -> &'s str {
        node.utf8_text(self.source.as_bytes()).unwrap_or_default()
    }

    fn key(&self, statement: Node<'_>, name: &str) -> Key {
        (statement.id(), name.to_string())
    }

    /// The local an identifier resolves to, as a key.
    fn local_key(&self, identifier: Node<'_>) -> Option<Key> {
        match resolve(identifier, self.source) {
            Decl::Local { statement, .. } => Some(self.key(statement, self.text(identifier))),
            _ => None,
        }
    }

    fn collect_writes(&mut self, node: Node<'_>) {
        let targets: Vec<Node<'_>> = match node.kind() {
            "assignment_statement" if node.parent().is_some_and(|parent| parent.kind() != "variable_declaration") => {
                targets_and_values(node).0
            }
            "function_declaration" if keyword(node) == Some("function") => node.child_by_field_name("name").into_iter().collect(),
            "arguments" => {
                for argument in named_children(node) {
                    let argument = unparenthesized(argument);
                    if argument.kind() == "identifier"
                        && let Some(key) = self.local_key(argument)
                    {
                        self.escaped.insert(key);
                    }
                }
                Vec::new()
            }
            _ => Vec::new(),
        };
        for target in targets {
            match target.kind() {
                "identifier" => match resolve(target, self.source) {
                    Decl::Local { statement, .. } => {
                        self.reassigned.insert(self.key(statement, self.text(target)));
                    }
                    Decl::Global if self.text(target) == "require" => self.require_written = true,
                    _ => {}
                },
                "dot_index_expression" | "method_index_expression" | "bracket_index_expression" => {
                    let mut base = target;
                    let mut field = index_field(target, self.source);
                    while let Some(table) = base.child_by_field_name("table").map(unparenthesized) {
                        if table.kind() == "identifier" {
                            if let Some(key) = self.local_key(table) {
                                self.field_writes.entry(key).or_default().push(field.clone());
                            }
                            break;
                        }
                        // A write into a nested table (`m.a.b = v`) changes
                        // an unknown field of the outer one.
                        field = None;
                        base = table;
                    }
                }
                _ => {}
            }
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            self.collect_writes(child);
        }
    }

    /// The chunk's final `return NAME` of a chunk-level local declared
    /// with a table constructor and never reassigned.
    fn returned_table(&self, root: Node<'_>) -> Option<(String, usize)> {
        let last = named_children(root).into_iter().last()?;
        if last.kind() != "return_statement" {
            return None;
        }
        let values: Vec<Node<'_>> = named_children(last).into_iter().flat_map(named_children).collect();
        let [value] = values.as_slice() else { return None };
        let value = unparenthesized(*value);
        if value.kind() != "identifier" {
            return None;
        }
        let Decl::Local { statement, index } = resolve(value, self.source) else { return None };
        let chunk_level = statement.parent().is_some_and(|parent| parent.kind() == "chunk");
        let constructor = value_of(statement, index).is_some_and(|init| unparenthesized(init).kind() == "table_constructor");
        let name = self.text(value).to_string();
        (chunk_level && constructor && !self.reassigned.contains(&self.key(statement, &name))).then(|| (name, statement.id()))
    }

    fn is_package(&self, index: Node<'_>) -> bool {
        index.child_by_field_name("table").map(unparenthesized).is_some_and(|table| {
            table.kind() == "identifier" && self.text(table) == "package" && matches!(resolve(table, self.source), Decl::Global)
        })
    }

    fn receiver(&self, index: Node<'_>, returned: Option<&(String, usize)>) -> Receiver {
        let Some(table) = index.child_by_field_name("table").map(unparenthesized) else {
            return Receiver::Limited(ResolutionLimit::UnsupportedForm);
        };
        if table.kind() != "identifier" {
            return Receiver::Limited(ResolutionLimit::UnwrittenReceiverType);
        }
        let name = self.text(table);
        let Decl::Local { statement, index: position } = resolve(table, self.source) else {
            return Receiver::Limited(ResolutionLimit::UnwrittenReceiverType);
        };
        let key = self.key(statement, name);
        if self.reassigned.contains(&key) {
            return Receiver::Limited(ResolutionLimit::UnmodeledScopeRule);
        }
        if returned.is_some_and(|(table, id)| table == name && *id == statement.id()) {
            return Receiver::Own { table: name.to_string() };
        }
        let Some(value) = value_of(statement, position).map(unparenthesized) else {
            // `local ok, m = pcall(require, "a.b")`: a later name takes an
            // extra result of the last call.
            let loads = last_value(statement).is_some_and(|last| last.kind() == "function_call" && contains_identifier(last, "require", self.source));
            let limit = if loads { ResolutionLimit::DynamicImport } else { ResolutionLimit::UnwrittenReceiverType };
            return Receiver::Limited(limit);
        };
        match value.kind() {
            "function_call" => match self.required(value) {
                Ok(module) => {
                    if self.escaped.contains(&key) || self.field_writes.contains_key(&key) {
                        return Receiver::Limited(ResolutionLimit::UnmodeledScopeRule);
                    }
                    Receiver::Required { module, statement: text_span_for_node(statement) }
                }
                Err(limit) => Receiver::Limited(limit),
            },
            "binary_expression" if contains_call(value, "require", self.source) => {
                Receiver::Limited(ResolutionLimit::ConditionalDeclaration)
            }
            _ => Receiver::Limited(ResolutionLimit::UnwrittenReceiverType),
        }
    }

    /// The module of `require("<literal>")` through the global, unshadowed
    /// `require`.
    fn required(&self, call: Node<'_>) -> Result<String, ResolutionLimit> {
        let Some(callee) = call.child_by_field_name("name").map(unparenthesized).filter(|name| name.kind() == "identifier") else {
            return Err(ResolutionLimit::UnwrittenReceiverType);
        };
        match self.text(callee) {
            "require" => {}
            "pcall" | "xpcall" if contains_identifier(call, "require", self.source) => return Err(ResolutionLimit::DynamicImport),
            _ => return Err(ResolutionLimit::UnwrittenReceiverType),
        }
        if self.require_written || !matches!(resolve(callee, self.source), Decl::Global) {
            return Err(ResolutionLimit::DynamicImport);
        }
        let arguments = call.child_by_field_name("arguments").map(named_children).unwrap_or_default();
        let [argument] = arguments.as_slice() else { return Err(ResolutionLimit::DynamicImport) };
        literal_string(unparenthesized(*argument), self.source).map(str::to_string).ok_or(ResolutionLimit::DynamicImport)
    }
}

fn named_children(node: Node<'_>) -> Vec<Node<'_>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).filter(|child| child.kind() != "comment").collect()
}

fn unparenthesized(mut node: Node<'_>) -> Node<'_> {
    while node.kind() == "parenthesized_expression" {
        let inner = named_children(node);
        let [inner] = inner.as_slice() else { break };
        node = *inner;
    }
    node
}

fn keyword(statement: Node<'_>) -> Option<&'static str> {
    statement.child(0).map(|first| first.kind())
}

fn list_names(list: Node<'_>) -> Vec<Node<'_>> {
    let mut cursor = list.walk();
    list.children_by_field_name("name", &mut cursor).collect()
}

fn targets_and_values(assignment: Node<'_>) -> (Vec<Node<'_>>, Vec<Node<'_>>) {
    let mut targets = Vec::new();
    let mut values = Vec::new();
    for child in named_children(assignment) {
        match child.kind() {
            "variable_list" => targets = list_names(child),
            "expression_list" => values = named_children(child),
            _ => {}
        }
    }
    (targets, values)
}

/// The names a `local` declaration (or `local function`) declares, in order.
fn declared_names(statement: Node<'_>) -> Vec<Node<'_>> {
    match (statement.kind(), keyword(statement)) {
        ("variable_declaration", _) => named_children(statement)
            .into_iter()
            .flat_map(|child| match child.kind() {
                "variable_list" => list_names(child),
                "assignment_statement" => targets_and_values(child).0,
                _ => Vec::new(),
            })
            .collect(),
        ("function_declaration", Some("local")) => statement.child_by_field_name("name").into_iter().collect(),
        _ => Vec::new(),
    }
}

/// The initializer of the `index`th name of a `local` declaration.
fn value_of(statement: Node<'_>, index: usize) -> Option<Node<'_>> {
    if statement.kind() != "variable_declaration" {
        return None;
    }
    let assignment = named_children(statement).into_iter().find(|child| child.kind() == "assignment_statement")?;
    targets_and_values(assignment).1.get(index).copied()
}

/// The last initializer of a `local` declaration.
fn last_value(statement: Node<'_>) -> Option<Node<'_>> {
    let assignment = named_children(statement).into_iter().find(|child| child.kind() == "assignment_statement")?;
    targets_and_values(assignment).1.last().copied().map(unparenthesized)
}

fn declares(statement: Node<'_>, name: &str, source: &str) -> Option<usize> {
    if keyword(statement) == Some("global") {
        return None;
    }
    declared_names(statement)
        .iter()
        .position(|declared| declared.kind() == "identifier" && declared.utf8_text(source.as_bytes()).ok() == Some(name))
}

/// The declaration `identifier` refers to at its own site.
fn resolve<'t>(identifier: Node<'t>, source: &str) -> Decl<'t> {
    let Ok(name) = identifier.utf8_text(source.as_bytes()) else { return Decl::Bound };
    let mut child = identifier;
    while let Some(parent) = child.parent() {
        match parent.kind() {
            "chunk" | "block" => {
                let found = named_children(parent)
                    .into_iter()
                    .rev()
                    .filter(|statement| statement.end_byte() <= child.start_byte())
                    .find_map(|statement| declares(statement, name, source).map(|index| (statement, index)));
                if let Some((statement, index)) = found {
                    return Decl::Local { statement, index };
                }
            }
            "repeat_statement" if parent.child_by_field_name("condition") == Some(child) => {
                let found = parent
                    .child_by_field_name("body")
                    .into_iter()
                    .flat_map(named_children)
                    .rev()
                    .find_map(|statement| declares(statement, name, source).map(|index| (statement, index)));
                if let Some((statement, index)) = found {
                    return Decl::Local { statement, index };
                }
            }
            "function_declaration" | "function_definition" if parent.child_by_field_name("body") == Some(child) => {
                let parameters = parent.child_by_field_name("parameters");
                let mut cursor = parent.walk();
                let is_parameter = parameters.is_some_and(|parameters| {
                    parameters
                        .children_by_field_name("name", &mut cursor)
                        .any(|parameter| parameter.utf8_text(source.as_bytes()).ok() == Some(name))
                });
                if is_parameter {
                    return Decl::Bound;
                }
                if let Some(index) = declares(parent, name, source) {
                    return Decl::Local { statement: parent, index };
                }
            }
            "for_statement" if parent.child_by_field_name("body") == Some(child) => {
                let clause = parent.child_by_field_name("clause");
                let variables: Vec<Node<'t>> = match clause {
                    Some(clause) if clause.kind() == "for_numeric_clause" => clause.child_by_field_name("name").into_iter().collect(),
                    Some(clause) => named_children(clause).into_iter().filter(|list| list.kind() == "variable_list").flat_map(list_names).collect(),
                    None => Vec::new(),
                };
                if variables.iter().any(|variable| variable.utf8_text(source.as_bytes()).ok() == Some(name)) {
                    return Decl::Bound;
                }
            }
            _ => {}
        }
        child = parent;
    }
    Decl::Global
}

/// The field name an index expression writes; `None` for a computed key.
fn index_field(index: Node<'_>, source: &str) -> Option<String> {
    let field = match index.kind() {
        "dot_index_expression" => index.child_by_field_name("field")?,
        "method_index_expression" => index.child_by_field_name("method")?,
        _ => return literal_string(index.child_by_field_name("field")?, source).map(str::to_string),
    };
    field.utf8_text(source.as_bytes()).ok().map(str::to_string)
}

/// A string literal whose spelling is its value.
fn literal_string<'s>(node: Node<'_>, source: &'s str) -> Option<&'s str> {
    if node.kind() != "string" {
        return None;
    }
    let content = node.child_by_field_name("content")?;
    if content.named_child_count() > 0 {
        return None;
    }
    let value = content.utf8_text(source.as_bytes()).ok()?;
    (!value.is_empty() && !value.starts_with(['\n', '\r'])).then_some(value)
}

fn contains_call(node: Node<'_>, name: &str, source: &str) -> bool {
    if node.kind() == "function_call"
        && node.child_by_field_name("name").map(unparenthesized).is_some_and(|callee| callee.utf8_text(source.as_bytes()).ok() == Some(name))
    {
        return true;
    }
    named_children(node).into_iter().any(|child| contains_call(child, name, source))
}

fn contains_identifier(node: Node<'_>, name: &str, source: &str) -> bool {
    if node.kind() == "identifier" && node.utf8_text(source.as_bytes()).ok() == Some(name) {
        return true;
    }
    named_children(node).into_iter().any(|child| contains_identifier(child, name, source))
}
