//! Package-only facts of one Java file: its package, imports, type
//! declarations with their members, and the lexical scopes a lookup reads.

use std::collections::HashSet;
use std::path::Path;

use tree_sitter::{Node, Parser};

use super::namespaces::{Local, Member, MemberKind, Scopes, TypeDecl, TypeScope, Vis, all_children, named_children, text};
use crate::file::extract::text_span_for_node;
use crate::shared::TextSpan;

#[derive(Debug, Clone)]
pub(super) struct Import {
    /// The dotted path as written, without `.*`.
    pub path: String,
    pub is_static: bool,
    pub wildcard: bool,
    pub span: TextSpan,
}

#[derive(Debug, Default)]
pub(super) struct Facts {
    pub package: String,
    pub package_span: Option<TextSpan>,
    pub imports: Vec<Import>,
    pub types: Vec<TypeDecl>,
    pub scopes: Scopes,
    /// Byte ranges of the package and import declarations.
    pub headers: Vec<(usize, usize, Option<usize>)>,
    /// A `module-info.java` module declaration.
    pub module: bool,
    /// Start bytes of names written where only a type can be (a declared
    /// type, `new T()`, an annotation).
    pub type_tokens: HashSet<usize>,
    /// Start bytes of bare names in a `case` label, which name a constant of
    /// the selector's (unwritten) enum type.
    pub case_tokens: HashSet<usize>,
}

/// Annotations that never generate members.
const PLAIN_ANNOTATIONS: &[&str] = &["Deprecated", "FunctionalInterface", "SuppressWarnings", "SafeVarargs", "Override"];

const TYPE_KINDS: &[&str] =
    &["class_declaration", "interface_declaration", "enum_declaration", "record_declaration", "annotation_type_declaration"];

impl Facts {
    pub fn parse(source: &str, path: &Path) -> Self {
        let mut parser = Parser::new();
        let tree = parser.set_language(&tree_sitter_java::LANGUAGE.into()).ok().and_then(|()| parser.parse(source, None));
        let mut walker = Walker { source, path, facts: Facts::default() };
        if let Some(tree) = tree {
            let root = tree.root_node();
            for child in named_children(root) {
                match child.kind() {
                    "package_declaration" => {
                        if let Some(name) = named_children(child).into_iter().find(|n| matches!(n.kind(), "identifier" | "scoped_identifier")) {
                            walker.facts.package = compact(text(name, source));
                        }
                        walker.facts.package_span = Some(text_span_for_node(child));
                        walker.facts.headers.push((child.start_byte(), child.end_byte(), None));
                    }
                    "import_declaration" => walker.import(child),
                    "module_declaration" => walker.facts.module = true,
                    _ => {}
                }
            }
            for child in named_children(root) {
                walker.visit(child, None, None);
            }
            let mut stack = vec![root];
            while let Some(node) = stack.pop() {
                let typed = matches!(node.kind(), "type_identifier")
                    || node.parent().is_some_and(|parent| {
                        matches!(parent.kind(), "marker_annotation" | "annotation" | "scoped_type_identifier")
                            && parent.child_by_field_name("name").is_some_and(|name| name == node)
                    });
                if typed {
                    walker.facts.type_tokens.insert(node.start_byte());
                }
                if node.kind() == "identifier" && node.parent().is_some_and(|parent| parent.kind() == "switch_label") {
                    walker.facts.case_tokens.insert(node.start_byte());
                }
                stack.extend(named_children(node));
            }
        }
        walker.facts
    }

    /// The import declaration holding `pos`, as its index.
    pub fn import_at(&self, pos: usize) -> Option<Option<usize>> {
        self.headers.iter().find(|(start, end, _)| *start <= pos && pos < *end).map(|(_, _, import)| *import)
    }
}

fn compact(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

struct Walker<'s> {
    source: &'s str,
    path: &'s Path,
    facts: Facts,
}

/// The enclosing type of a declaration being walked.
#[derive(Clone)]
struct Outer {
    fqn: String,
    top: String,
    interface: bool,
}

impl<'s> Walker<'s> {
    fn import(&mut self, node: Node<'_>) {
        let children = all_children(node);
        let is_static = children.iter().any(|child| child.kind() == "static");
        let wildcard = children.iter().any(|child| child.kind() == "asterisk");
        let Some(name) = children.iter().find(|n| matches!(n.kind(), "identifier" | "scoped_identifier")) else { return };
        self.facts.headers.push((node.start_byte(), node.end_byte(), Some(self.facts.imports.len())));
        self.facts.imports.push(Import {
            path: compact(text(*name, self.source)),
            is_static,
            wildcard,
            span: text_span_for_node(node),
        });
    }

    /// Walks `node` for declarations and scopes. `outer` is the enclosing
    /// type, `callable` the enclosing method, constructor or lambda range.
    fn visit(&mut self, node: Node<'_>, outer: Option<&Outer>, callable: Option<(usize, usize)>) {
        let kind = node.kind();
        if TYPE_KINDS.contains(&kind) {
            self.type_declaration(node, outer);
            return;
        }
        match kind {
            "object_creation_expression" => {
                // An anonymous class body: its supertype is not modeled.
                for child in named_children(node) {
                    if child.kind() == "class_body" {
                        self.facts.scopes.types.push(TypeScope { fqn: None, start: child.start_byte(), end: child.end_byte() });
                    }
                }
            }
            "method_declaration" | "constructor_declaration" | "compact_constructor_declaration" | "lambda_expression" => {
                let range = (node.start_byte(), node.end_byte());
                if let Some(params) = node.child_by_field_name("type_parameters") {
                    self.type_params(params, range);
                }
                if kind == "lambda_expression"
                    && let Some(params) = node.child_by_field_name("parameters")
                {
                    match params.kind() {
                        "identifier" => self.local(params, None, range, range.0),
                        "inferred_parameters" => {
                            for param in named_children(params) {
                                self.local(param, None, range, range.0);
                            }
                        }
                        _ => {}
                    }
                }
                for child in named_children(node) {
                    self.visit(child, outer, Some(range));
                }
                return;
            }
            "formal_parameter" | "spread_parameter" => {
                if let Some(range) = callable {
                    let name = node.child_by_field_name("name").or_else(|| {
                        named_children(node).into_iter().find(|n| n.kind() == "variable_declarator").and_then(|d| d.child_by_field_name("name"))
                    });
                    if let Some(name) = name {
                        let ty = node.child_by_field_name("type").or_else(|| named_children(node).into_iter().find(|n| n.kind().ends_with("type") || n.kind() == "type_identifier"));
                        self.local(name, ty, range, range.0);
                    }
                }
            }
            "local_variable_declaration" => {
                let scope = node.parent().map_or((node.start_byte(), node.end_byte()), |parent| (parent.start_byte(), parent.end_byte()));
                let ty = node.child_by_field_name("type");
                for declarator in named_children(node).into_iter().filter(|n| n.kind() == "variable_declarator") {
                    if let Some(name) = declarator.child_by_field_name("name") {
                        self.local(name, ty, scope, node.start_byte());
                    }
                }
            }
            "catch_formal_parameter" | "enhanced_for_statement" | "resource" => {
                let scope = match kind {
                    "catch_formal_parameter" => node.parent().unwrap_or(node),
                    "resource" => node.parent().and_then(|parent| parent.parent()).unwrap_or(node),
                    _ => node,
                };
                if let Some(name) = node.child_by_field_name("name") {
                    let ty = node.child_by_field_name("type");
                    self.local(name, ty, (scope.start_byte(), scope.end_byte()), node.start_byte());
                }
            }
            "instanceof_expression" | "type_pattern" | "record_pattern_component" => {
                let name = node.child_by_field_name("name").or_else(|| {
                    (kind != "instanceof_expression").then(|| named_children(node).into_iter().rev().find(|n| n.kind() == "identifier")).flatten()
                });
                if let (Some(name), Some(range)) = (name, callable) {
                    // A pattern variable's scope is flow-dependent: it
                    // shadows throughout the callable.
                    self.local(name, None, range, range.0);
                }
            }
            _ => {}
        }
        for child in named_children(node) {
            self.visit(child, outer, callable);
        }
    }

    fn local(&mut self, name: Node<'_>, ty: Option<Node<'_>>, scope: (usize, usize), pos: usize) {
        let written_type = ty.map(|ty| text(ty, self.source)).filter(|ty| *ty != "var").map(compact);
        self.facts.scopes.locals.push(Local {
            name: text(name, self.source).to_string(),
            scope_start: scope.0,
            scope_end: scope.1,
            pos,
            written_type,
        });
    }

    fn type_params(&mut self, params: Node<'_>, range: (usize, usize)) {
        for param in named_children(params).into_iter().filter(|n| n.kind() == "type_parameter") {
            if let Some(name) = named_children(param).into_iter().find(|n| matches!(n.kind(), "type_identifier" | "identifier")) {
                self.facts.scopes.type_params.push((text(name, self.source).to_string(), range.0, range.1));
            }
        }
    }

    fn type_declaration(&mut self, node: Node<'_>, outer: Option<&Outer>) {
        let kind = node.kind();
        let Some(name) = node.child_by_field_name("name").map(|name| text(name, self.source).to_string()) else { return };
        let fqn = match outer {
            Some(outer) => format!("{}.{name}", outer.fqn),
            None if self.facts.package.is_empty() => name.clone(),
            None => format!("{}.{name}", self.facts.package),
        };
        let top = outer.map_or_else(|| fqn.clone(), |outer| outer.top.clone());
        let (keywords, annotations) = modifiers(node, self.source);
        let interface = matches!(kind, "interface_declaration" | "annotation_type_declaration");
        let vis = visibility(&keywords, outer.is_some_and(|outer| outer.interface));
        let has_supers = ["superclass", "interfaces"].iter().any(|field| node.child_by_field_name(field).is_some())
            || named_children(node).iter().any(|child| matches!(child.kind(), "extends_interfaces" | "superclass" | "super_interfaces"));
        let generated = annotations.iter().any(|annotation| !PLAIN_ANNOTATIONS.contains(&annotation.as_str()));
        let range = (node.start_byte(), node.end_byte());
        if let Some(params) = node.child_by_field_name("type_parameters") {
            self.type_params(params, range);
        }
        let mut decl = TypeDecl {
            path: self.path.to_path_buf(),
            fqn: fqn.clone(),
            namespace: self.facts.package.clone(),
            top: top.clone(),
            is_final: keywords.iter().any(|k| k == "final") || matches!(kind, "enum_declaration" | "record_declaration"),
            is_partial: false,
            opaque: generated || kind == "record_declaration",
            has_supers,
            conditional: false,
            vis,
            members: Vec::new(),
            namespace_span: self.facts.package_span.clone(),
        };
        let here = Outer { fqn, top, interface };
        let Some(body) = node.child_by_field_name("body") else {
            self.facts.types.push(decl);
            return;
        };
        self.facts.scopes.types.push(TypeScope { fqn: Some(here.fqn.clone()), start: body.start_byte(), end: body.end_byte() });
        let mut nested = Vec::new();
        let mut items = named_children(body);
        if let Some(position) = items.iter().position(|item| item.kind() == "enum_body_declarations") {
            let declarations = items.remove(position);
            items.extend(named_children(declarations));
        }
        let mut walked = Vec::new();
        for item in items {
            if !TYPE_KINDS.contains(&item.kind()) {
                walked.push(item);
            }
            match item.kind() {
                "field_declaration" | "constant_declaration" => {
                    let (keywords, _) = modifiers(item, self.source);
                    let ty = item.child_by_field_name("type").map(|ty| compact(text(ty, self.source)));
                    for declarator in named_children(item).into_iter().filter(|n| n.kind() == "variable_declarator") {
                        let Some(member) = declarator.child_by_field_name("name") else { continue };
                        decl.members.push(Member {
                            name: text(member, self.source).to_string(),
                            kind: MemberKind::Field,
                            is_static: interface || keywords.iter().any(|k| k == "static"),
                            fixed: true,
                            vis: visibility(&keywords, interface),
                            written_type: ty.clone(),
                            generic: false,
                            extension: false,
                            conditional: false,
                            pos: item.start_byte(),
                        });
                    }
                }
                "method_declaration" | "constructor_declaration" | "compact_constructor_declaration" => {
                    let (keywords, _) = modifiers(item, self.source);
                    let constructor = item.kind() != "method_declaration";
                    let member = if constructor {
                        name.clone()
                    } else {
                        let Some(member) = item.child_by_field_name("name") else { continue };
                        text(member, self.source).to_string()
                    };
                    let has = |word: &str| keywords.iter().any(|k| k == word);
                    let is_static = has("static");
                    decl.members.push(Member {
                        name: member,
                        kind: if constructor { MemberKind::Constructor } else { MemberKind::Method },
                        is_static,
                        fixed: is_static || has("private") || has("final"),
                        vis: visibility(&keywords, interface),
                        written_type: None,
                        generic: item.child_by_field_name("type_parameters").is_some(),
                        extension: false,
                        conditional: false,
                        pos: item.start_byte(),
                    });
                }
                "enum_constant" => {
                    if let Some(member) = item.child_by_field_name("name") {
                        decl.members.push(Member {
                            name: text(member, self.source).to_string(),
                            kind: MemberKind::Variant,
                            is_static: true,
                            fixed: true,
                            vis: Vis::Public,
                            written_type: Some(name.clone()),
                            generic: false,
                            extension: false,
                            conditional: false,
                            pos: item.start_byte(),
                        });
                    }
                }
                kind if TYPE_KINDS.contains(&kind) => nested.push(item),
                _ => {}
            }
        }
        self.facts.types.push(decl);
        for item in walked {
            self.visit(item, Some(&here), None);
        }
        for item in nested {
            self.type_declaration(item, Some(&here));
        }
    }
}

/// The modifier keywords and annotation names of a declaration.
fn modifiers(node: Node<'_>, source: &str) -> (Vec<String>, Vec<String>) {
    let Some(modifiers) = named_children(node).into_iter().find(|child| child.kind() == "modifiers") else {
        return (Vec::new(), Vec::new());
    };
    let mut keywords = Vec::new();
    let mut annotations = Vec::new();
    for child in all_children(modifiers) {
        match child.kind() {
            "marker_annotation" | "annotation" => {
                if let Some(name) = child.child_by_field_name("name") {
                    let written = text(name, source);
                    annotations.push(written.rsplit('.').next().unwrap_or(written).to_string());
                }
            }
            _ if !child.is_named() => keywords.push(text(child, source).to_string()),
            _ => {}
        }
    }
    (keywords, annotations)
}

fn visibility(keywords: &[String], in_interface: bool) -> Vis {
    let has = |word: &str| keywords.iter().any(|k| k == word);
    if has("public") || in_interface && !has("private") {
        Vis::Public
    } else if has("private") {
        Vis::Private
    } else if has("protected") {
        Vis::Protected
    } else {
        Vis::Package
    }
}
