//! Package-only facts of one C# file: its namespace declarations, `using`
//! directives, type declarations with their members, and the lexical scopes
//! a lookup reads.

use std::collections::HashSet;
use std::path::Path;

use tree_sitter::{Node, Parser};

use super::super::java::namespaces::{
    Local, Member, MemberKind, Scopes, TypeDecl, TypeScope, Vis, all_children, named_children, text,
};
use crate::file::extract::text_span_for_node;
use crate::shared::{ProgrammingLanguage, TextSpan};

#[derive(Debug, Clone)]
pub(super) enum UsingForm {
    /// `using A.B;`
    Namespace(String),
    /// `using X = A.B;`
    Alias { alias: String, target: String },
    /// `using static A.B;`
    Static(String),
}

#[derive(Debug, Clone)]
pub(super) struct Using {
    pub form: UsingForm,
    pub global: bool,
    pub conditional: bool,
    /// The namespace declaration it belongs to (empty for the compilation
    /// unit).
    pub namespace: String,
    /// The namespace body it applies to.
    pub start: usize,
    pub end: usize,
    pub span: TextSpan,
}

/// One namespace declaration's body.
#[derive(Debug, Clone)]
pub(super) struct NamespaceScope {
    pub name: String,
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Default)]
pub(super) struct Facts {
    pub usings: Vec<Using>,
    pub namespaces: Vec<NamespaceScope>,
    pub types: Vec<TypeDecl>,
    pub scopes: Scopes,
    pub type_tokens: HashSet<usize>,
}

impl Facts {
    pub fn parse(source: &str, path: &Path) -> Self {
        let mut parser = Parser::new();
        let tree = ProgrammingLanguage::CSharp.tree_sitter_language().ok().and_then(|grammar| parser.set_language(&grammar).ok()).and_then(|()| parser.parse(source, None));
        let mut walker = Walker { source, path, facts: Facts::default(), namespace_span: None };
        if let Some(tree) = tree {
            let root = tree.root_node();
            walker.declarations(root, "", None, (0, source.len()), false);
            let mut stack = vec![root];
            while let Some(node) = stack.pop() {
                if node.kind() == "identifier" && type_position(node) {
                    walker.facts.type_tokens.insert(node.start_byte());
                }
                stack.extend(named_children(node));
            }
        }
        walker.facts
    }

    /// The namespace levels around `pos`, innermost first, ending with the
    /// global namespace (`""`).
    pub fn levels(&self, pos: usize) -> Vec<String> {
        let innermost = self
            .namespaces
            .iter()
            .filter(|scope| scope.start <= pos && pos < scope.end)
            .max_by_key(|scope| scope.start)
            .map_or(String::new(), |scope| scope.name.clone());
        let mut levels = Vec::new();
        let mut current = innermost;
        loop {
            levels.push(current.clone());
            match current.rsplit_once('.') {
                Some((outer, _)) => current = outer.to_string(),
                None if current.is_empty() => break,
                None => current = String::new(),
            }
        }
        levels
    }

    /// The `using` directives that apply at `pos` for the namespace level
    /// `level`.
    pub fn usings_at(&self, level: &str, pos: usize) -> impl Iterator<Item = &Using> {
        self.usings
            .iter()
            .filter(move |using| !using.global && using.namespace == level && using.start <= pos && pos < using.end)
    }
}

/// Whether an identifier is written where only a type or namespace can be.
fn type_position(node: Node<'_>) -> bool {
    let Some(parent) = node.parent() else { return false };
    let field = (0..parent.child_count())
        .find(|index| parent.child(*index as u32) == Some(node))
        .and_then(|index| parent.field_name_for_child(index as u32));
    matches!(field, Some("type" | "returns"))
        || matches!(
            parent.kind(),
            "qualified_name" | "base_list" | "type_argument_list" | "type_parameter_constraint" | "array_type" | "nullable_type"
                | "attribute"
        )
}

struct Walker<'s> {
    source: &'s str,
    path: &'s Path,
    facts: Facts,
    /// The namespace declaration being walked.
    namespace_span: Option<TextSpan>,
}

#[derive(Clone)]
struct Outer {
    fqn: String,
    top: String,
    interface: bool,
}

const TYPE_KINDS: &[&str] = &[
    "class_declaration",
    "struct_declaration",
    "interface_declaration",
    "enum_declaration",
    "record_declaration",
    "record_struct_declaration",
    "delegate_declaration",
];

const CALLABLES: &[&str] = &[
    "method_declaration",
    "constructor_declaration",
    "destructor_declaration",
    "operator_declaration",
    "conversion_operator_declaration",
    "local_function_statement",
    "lambda_expression",
    "anonymous_method_expression",
    "accessor_declaration",
];

fn is_preproc(kind: &str) -> bool {
    matches!(kind, "preproc_if" | "preproc_elif" | "preproc_else" | "preproc_ifdef")
}

impl<'s> Walker<'s> {
    /// Walks a compilation unit or namespace body for usings, namespaces
    /// and types. `range` is where its usings apply.
    fn declarations(&mut self, node: Node<'_>, namespace: &str, outer: Option<&Outer>, range: (usize, usize), conditional: bool) {
        let mut namespace = namespace.to_string();
        let mut range = range;
        for child in named_children(node) {
            match child.kind() {
                "using_directive" => self.using(child, &namespace, range, conditional),
                "namespace_declaration" => {
                    let Some(name) = child.child_by_field_name("name") else { continue };
                    let full = join(&namespace, &compact(text(name, self.source)));
                    let Some(body) = child.child_by_field_name("body") else { continue };
                    let scope = (body.start_byte(), body.end_byte());
                    self.facts.namespaces.push(NamespaceScope { name: full.clone(), start: scope.0, end: scope.1 });
                    let outer_span = self.namespace_span.replace(text_span_for_node(child));
                    self.declarations(body, &full, None, scope, conditional);
                    self.namespace_span = outer_span;
                }
                "file_scoped_namespace_declaration" => {
                    let Some(name) = child.child_by_field_name("name") else { continue };
                    namespace = join(&namespace, &compact(text(name, self.source)));
                    range = (child.start_byte(), range.1);
                    self.facts.namespaces.push(NamespaceScope { name: namespace.clone(), start: range.0, end: range.1 });
                    self.namespace_span = Some(text_span_for_node(child));
                    // Older grammars nest the declarations under it.
                    self.declarations(child, &namespace, None, range, conditional);
                }
                kind if TYPE_KINDS.contains(&kind) => self.type_declaration(child, &namespace, outer, conditional),
                kind if is_preproc(kind) => self.declarations(child, &namespace, outer, range, true),
                _ => {}
            }
        }
    }

    fn using(&mut self, node: Node<'_>, namespace: &str, range: (usize, usize), conditional: bool) {
        let tokens: Vec<String> = all_children(node).iter().filter(|child| !child.is_named()).map(|child| child.kind().to_string()).collect();
        let global = tokens.iter().any(|token| token == "global");
        let target = named_children(node)
            .into_iter()
            .rfind(|child| matches!(child.kind(), "identifier" | "qualified_name" | "generic_name" | "alias_qualified_name"));
        let Some(target) = target else { return };
        let target_text = compact(text(target, self.source));
        let form = match node.child_by_field_name("name") {
            Some(alias) if alias != target => UsingForm::Alias { alias: text(alias, self.source).to_string(), target: target_text },
            _ if tokens.iter().any(|token| token == "static") => UsingForm::Static(target_text),
            _ => UsingForm::Namespace(target_text),
        };
        self.facts.usings.push(Using {
            form,
            global,
            conditional,
            namespace: namespace.to_string(),
            start: range.0,
            end: range.1,
            span: text_span_for_node(node),
        });
    }

    fn type_declaration(&mut self, node: Node<'_>, namespace: &str, outer: Option<&Outer>, conditional: bool) {
        let kind = node.kind();
        let Some(name) = node.child_by_field_name("name").map(|name| text(name, self.source).to_string()) else { return };
        let fqn = match outer {
            Some(outer) => format!("{}.{name}", outer.fqn),
            None => join(namespace, &name),
        };
        let top = outer.map_or_else(|| fqn.clone(), |outer| outer.top.clone());
        let keywords = modifiers(node, self.source);
        let has = |word: &str| keywords.iter().any(|k| k == word);
        let interface = kind == "interface_declaration";
        let range = (node.start_byte(), node.end_byte());
        if let Some(params) = node.child_by_field_name("type_parameters") {
            self.type_params(params, range);
        }
        let has_supers = kind != "enum_declaration" && named_children(node).iter().any(|child| child.kind() == "base_list");
        let mut decl = TypeDecl {
            path: self.path.to_path_buf(),
            fqn: fqn.clone(),
            namespace: namespace.to_string(),
            top: top.clone(),
            is_final: has("sealed")
                || has("static")
                || matches!(kind, "struct_declaration" | "enum_declaration" | "record_struct_declaration"),
            is_partial: has("partial"),
            // A record's positional members and a delegate's `Invoke` are
            // not written as members.
            opaque: matches!(kind, "record_declaration" | "record_struct_declaration" | "delegate_declaration"),
            has_supers,
            conditional,
            vis: visibility(&keywords, outer.is_some_and(|outer| outer.interface), outer.is_none()),
            members: Vec::new(),
            namespace_span: self.namespace_span.clone(),
        };
        let here = Outer { fqn, top, interface };
        let Some(body) = node.child_by_field_name("body") else {
            self.facts.types.push(decl);
            return;
        };
        self.facts.scopes.types.push(TypeScope { fqn: Some(here.fqn.clone()), start: body.start_byte(), end: body.end_byte() });
        let mut items: Vec<(Node<'_>, bool)> = named_children(body).into_iter().map(|item| (item, conditional)).collect();
        let mut nested = Vec::new();
        while let Some((item, item_conditional)) = items.pop() {
            let keywords = modifiers(item, self.source);
            let has = |word: &str| keywords.iter().any(|k| k == word);
            let vis = visibility(&keywords, interface, false);
            let virtual_ = has("virtual") || has("abstract") || (has("override") && !has("sealed")) || (interface && !has("static"));
            let mut push = |name: String, kind: MemberKind, written_type: Option<String>, generic: bool, extension: bool| {
                decl.members.push(Member {
                    name,
                    kind,
                    is_static: has("static") || has("const") || kind == MemberKind::Constant || kind == MemberKind::Variant,
                    fixed: !virtual_,
                    vis,
                    written_type,
                    generic,
                    extension,
                    conditional: item_conditional,
                    pos: item.start_byte(),
                });
            };
            match item.kind() {
                "field_declaration" | "event_field_declaration" => {
                    let Some(declaration) = named_children(item).into_iter().find(|n| n.kind() == "variable_declaration") else { continue };
                    let ty = declaration.child_by_field_name("type").map(|ty| compact(text(ty, self.source)));
                    let kind = if item.kind() == "event_field_declaration" {
                        MemberKind::Event
                    } else if has("const") {
                        MemberKind::Constant
                    } else {
                        MemberKind::Field
                    };
                    for declarator in named_children(declaration).into_iter().filter(|n| n.kind() == "variable_declarator") {
                        if let Some(member) = declarator.child_by_field_name("name").or_else(|| declarator.named_child(0)) {
                            push(text(member, self.source).to_string(), kind, ty.clone(), false, false);
                        }
                    }
                }
                "property_declaration" | "event_declaration" => {
                    let Some(member) = item.child_by_field_name("name") else { continue };
                    let ty = item.child_by_field_name("type").map(|ty| compact(text(ty, self.source)));
                    let kind = if item.kind() == "event_declaration" { MemberKind::Event } else { MemberKind::Property };
                    push(text(member, self.source).to_string(), kind, ty, false, false);
                }
                "method_declaration" => {
                    let Some(member) = item.child_by_field_name("name") else { continue };
                    let extension = item
                        .child_by_field_name("parameters")
                        .and_then(|params| named_children(params).into_iter().find(|n| n.kind() == "parameter"))
                        .is_some_and(|first| modifiers(first, self.source).iter().any(|k| k == "this"));
                    let generic = item.child_by_field_name("type_parameters").is_some();
                    push(text(member, self.source).to_string(), MemberKind::Method, None, generic, extension);
                }
                "constructor_declaration" => push(name.clone(), MemberKind::Constructor, None, false, false),
                "enum_member_declaration" => {
                    if let Some(member) = item.child_by_field_name("name") {
                        push(text(member, self.source).to_string(), MemberKind::Variant, Some(name.clone()), false, false);
                    }
                }
                kind if TYPE_KINDS.contains(&kind) => nested.push((item, item_conditional)),
                kind if is_preproc(kind) => items.extend(named_children(item).into_iter().map(|child| (child, true))),
                _ => {}
            }
            if !TYPE_KINDS.contains(&item.kind()) && !is_preproc(item.kind()) {
                self.walk(item, None);
            }
        }
        self.facts.types.push(decl);
        for (item, item_conditional) in nested {
            self.type_declaration(item, namespace, Some(&here), item_conditional);
        }
    }

    fn type_params(&mut self, params: Node<'_>, range: (usize, usize)) {
        for param in named_children(params).into_iter().filter(|n| n.kind() == "type_parameter") {
            if let Some(name) = param.child_by_field_name("name").or_else(|| named_children(param).into_iter().find(|n| n.kind() == "identifier")) {
                let written = text(name, self.source);
                let name = written.strip_prefix('@').unwrap_or(written).to_string();
                self.facts.scopes.type_params.push((name, range.0, range.1));
            }
        }
    }

    /// Walks a member for locals; `callable` is the innermost callable range.
    fn walk(&mut self, node: Node<'_>, callable: Option<(usize, usize)>) {
        let kind = node.kind();
        let mut callable = callable;
        if CALLABLES.contains(&kind) {
            let range = (node.start_byte(), node.end_byte());
            if let Some(params) = node.child_by_field_name("type_parameters") {
                self.type_params(params, range);
            }
            if kind == "local_function_statement"
                && let (Some(name), Some(parent)) = (node.child_by_field_name("name"), node.parent())
            {
                self.local(name, None, (parent.start_byte(), parent.end_byte()), parent.start_byte());
            }
            if kind == "lambda_expression"
                && let Some(params) = node.child_by_field_name("parameters")
                && params.kind() == "implicit_parameter"
            {
                self.local(params, None, range, range.0);
            }
            callable = Some(range);
        }
        if TYPE_KINDS.contains(&kind) {
            return;
        }
        match kind {
            "parameter" => {
                if let (Some(name), Some(range)) = (node.child_by_field_name("name"), callable) {
                    self.local(name, node.child_by_field_name("type"), range, range.0);
                }
            }
            "variable_declaration" => {
                let owner = node.parent().filter(|parent| parent.kind() == "local_declaration_statement").unwrap_or(node);
                let scope = owner.parent().unwrap_or(owner);
                let ty = node.child_by_field_name("type");
                for declarator in named_children(node).into_iter().filter(|n| n.kind() == "variable_declarator") {
                    if let Some(name) = declarator.child_by_field_name("name") {
                        self.local(name, ty, (scope.start_byte(), scope.end_byte()), node.start_byte());
                    } else if let Some(pattern) = named_children(declarator).into_iter().find(|part| part.kind() == "tuple_pattern") {
                        self.tuple_locals(pattern, scope);
                    }
                }
            }
            "foreach_statement" => {
                if let (Some(left), Some(body)) = (node.child_by_field_name("left"), node.child_by_field_name("body")) {
                    match left.kind() {
                        "identifier" => self.local(left, node.child_by_field_name("type"), (body.start_byte(), body.end_byte()), body.start_byte()),
                        "tuple_pattern" => self.tuple_locals(left, body),
                        _ => {}
                    }
                }
            }
            "catch_declaration" => {
                if let Some(name) = node.child_by_field_name("name") {
                    let scope = node.parent().unwrap_or(node);
                    self.local(name, node.child_by_field_name("type"), (scope.start_byte(), scope.end_byte()), node.start_byte());
                }
            }
            "declaration_expression" | "declaration_pattern" | "recursive_pattern" | "single_variable_designation" => {
                let name = if kind == "single_variable_designation" {
                    named_children(node).into_iter().find(|n| n.kind() == "identifier")
                } else {
                    node.child_by_field_name("name")
                };
                if let (Some(name), Some(scope)) = (name, expression_variable_scope(node)) {
                    self.local(name, node.child_by_field_name("type"), (scope.start_byte(), scope.end_byte()), scope.start_byte());
                }
            }
            _ => {}
        }
        for child in named_children(node) {
            self.walk(child, callable);
        }
    }

    fn tuple_locals(&mut self, pattern: Node<'_>, scope: Node<'_>) {
        let mut cursor = pattern.walk();
        for child in pattern.named_children(&mut cursor) {
            match child.kind() {
                "identifier" if text(child, self.source) != "_" => {
                    self.local(child, None, (scope.start_byte(), scope.end_byte()), scope.start_byte());
                }
                "tuple_pattern" => self.tuple_locals(child, scope),
                _ => {}
            }
        }
    }

    fn local(&mut self, name: Node<'_>, ty: Option<Node<'_>>, scope: (usize, usize), pos: usize) {
        let written_type = ty.filter(|ty| ty.kind() != "implicit_type").map(|ty| compact(text(ty, self.source)));
        self.facts.scopes.locals.push(Local {
            name: text(name, self.source).to_string(),
            scope_start: scope.0,
            scope_end: scope.1,
            pos,
            written_type,
        });
    }
}

/// The declaration space of an expression or pattern variable.
fn expression_variable_scope(mut node: Node<'_>) -> Option<Node<'_>> {
    while let Some(parent) = node.parent() {
        match parent.kind() {
            "block" | "switch_expression_arm" | "switch_section" | "switch_statement" | "catch_clause"
            | "while_statement" | "do_statement" | "for_statement"
            | "using_statement" | "fixed_statement" | "lock_statement" | "arrow_expression_clause"
            | "lambda_expression" | "anonymous_method_expression" => return Some(parent),
            "foreach_statement" if parent.child_by_field_name("left") == Some(node) => return parent.child_by_field_name("body"),
            "foreach_statement" => return Some(parent),
            "if_statement" if ["consequence", "alternative"].into_iter().any(|field| parent.child_by_field_name(field) == Some(node)) => return Some(node),
            kind if TYPE_KINDS.contains(&kind) => return None,
            _ => node = parent,
        }
    }
    None
}

fn compact(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

fn join(namespace: &str, name: &str) -> String {
    if namespace.is_empty() { name.to_string() } else { format!("{namespace}.{name}") }
}

fn modifiers(node: Node<'_>, source: &str) -> Vec<String> {
    named_children(node).into_iter().filter(|child| child.kind() == "modifier").map(|child| text(child, source).trim().to_string()).collect()
}

fn visibility(keywords: &[String], in_interface: bool, top_level: bool) -> Vis {
    let has = |word: &str| keywords.iter().any(|k| k == word);
    if has("public") || (in_interface && !has("private")) {
        Vis::Public
    } else if has("private") && !has("protected") {
        Vis::Private
    } else if has("protected") {
        Vis::Protected
    } else if has("internal") || top_level {
        Vis::Package
    } else {
        Vis::Private
    }
}
