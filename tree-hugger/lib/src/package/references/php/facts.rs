//! Package-only facts of one PHP file: its namespace blocks, `use` imports,
//! class-like, function and constant declarations, the variables of each
//! function, the dynamic forms that withhold proofs, and the role of every
//! written name (class, function, constant, member).

use std::collections::{HashMap, HashSet};
use std::path::Path;

use tree_sitter::{Node, Parser};

use super::super::java::namespaces::{Member, MemberKind, TypeDecl, TypeScope, Vis, all_children, named_children, text};
use crate::file::extract::text_span_for_node;
use crate::shared::{ProgrammingLanguage, TextSpan};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum UseKind {
    Class,
    Function,
    Const,
}

#[derive(Debug, Clone)]
pub(super) struct Use {
    pub kind: UseKind,
    /// The imported name, without a leading `\`.
    pub fqn: String,
    pub alias: String,
    pub block: usize,
    pub conditional: bool,
    pub span: TextSpan,
}

/// One namespace block: a braced body, or a `namespace X;` statement up to
/// the next one.
#[derive(Debug, Clone)]
pub(super) struct Block {
    pub name: String,
    pub start: usize,
    pub end: usize,
    pub span: Option<TextSpan>,
}

/// A function, method or closure body.
#[derive(Debug, Clone)]
pub(super) struct Callable {
    pub start: usize,
    pub end: usize,
    /// The class a method (or a closure inside one) is declared in.
    pub class: Option<String>,
    /// A closure: `$this` may be rebound.
    pub closure: bool,
    /// Parameters with their written class type.
    pub params: HashMap<String, Option<String>>,
    /// Variables assigned anywhere in the body.
    pub assigned: HashSet<String>,
    /// `$$name`, `extract()` or `compact()` appear.
    pub dynamic: bool,
}

/// A function or constant declaration.
#[derive(Debug, Clone)]
pub(super) struct Decl {
    pub fqn: String,
    pub conditional: bool,
}

/// What a class reference of a static access names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ClassRef {
    Named(String),
    SelfRef,
    StaticRef,
    ParentRef,
    /// A variable or expression (`$class::m()`).
    Dynamic,
}

/// The object of an instance access.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ObjRef {
    Var(String),
    /// `$var->prop`.
    Prop(String, String),
    Other,
}

/// What a written name names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Role {
    Class(String),
    Function(String),
    Constant(String),
    /// A name inside a `use` statement: the full imported name.
    Imported(UseKind, String),
    Static { class: ClassRef, name: String, call: bool },
    Instance { object: ObjRef, name: String, call: bool },
    /// A namespace segment of a qualified name.
    Namespace,
}

#[derive(Debug, Default)]
pub(super) struct Facts {
    pub blocks: Vec<Block>,
    pub uses: Vec<Use>,
    pub types: Vec<TypeDecl>,
    pub type_scopes: Vec<TypeScope>,
    pub functions: Vec<Decl>,
    pub constants: Vec<Decl>,
    /// Names given to `define()`.
    pub defines: HashSet<String>,
    pub callables: Vec<Callable>,
    /// Roles by the start byte of the name token.
    pub roles: HashMap<usize, Role>,
    /// An `include`/`require` whose operand is not a literal path.
    pub dynamic_include: bool,
    /// `eval` is used.
    pub eval: bool,
    /// `class_alias()` is called.
    pub class_alias: bool,
}

const CLASS_KINDS: &[&str] = &["class_declaration", "interface_declaration", "trait_declaration", "enum_declaration"];
const CONDITIONAL: &[&str] = &[
    "if_statement",
    "else_clause",
    "else_if_clause",
    "switch_statement",
    "while_statement",
    "do_statement",
    "for_statement",
    "foreach_statement",
    "try_statement",
];
const MAGIC: &[&str] = &["__call", "__callstatic", "__get", "__set", "__isset", "__unset"];

impl Facts {
    pub fn parse(source: &str, path: &Path) -> Self {
        let mut parser = Parser::new();
        let tree = ProgrammingLanguage::Php.tree_sitter_language().ok().and_then(|grammar| parser.set_language(&grammar).ok()).and_then(|()| parser.parse(source, None));
        let mut walker = Walker { source, path, facts: Facts::default() };
        walker.facts.blocks.push(Block { name: String::new(), start: 0, end: source.len(), span: None });
        if let Some(tree) = tree {
            let root = tree.root_node();
            let mut block = 0;
            for child in named_children(root) {
                if child.kind() == "namespace_definition" {
                    let name = child.child_by_field_name("name").map(|name| compact(text(name, source))).unwrap_or_default();
                    match child.child_by_field_name("body") {
                        Some(body) => {
                            walker.facts.blocks.push(Block {
                                name,
                                start: body.start_byte(),
                                end: body.end_byte(),
                                span: Some(text_span_for_node(child)),
                            });
                            let inner = walker.facts.blocks.len() - 1;
                            walker.walk(body, &Cx { block: inner, class: None, conditional: false, callable: None });
                        }
                        None => {
                            walker.facts.blocks.push(Block {
                                name,
                                start: child.start_byte(),
                                end: source.len(),
                                span: Some(text_span_for_node(child)),
                            });
                            if let Some(previous) = walker.facts.blocks.get_mut(block)
                                && block != 0
                            {
                                previous.end = child.start_byte();
                            }
                            block = walker.facts.blocks.len() - 1;
                        }
                    }
                    continue;
                }
                walker.walk(child, &Cx { block, class: None, conditional: false, callable: None });
            }
        }
        walker.facts
    }

    /// The namespace block holding `pos`.
    pub fn block_at(&self, pos: usize) -> usize {
        let mut best = 0;
        for (index, block) in self.blocks.iter().enumerate().skip(1) {
            if block.start <= pos && pos < block.end {
                best = index;
            }
        }
        best
    }

    /// The innermost function body holding `pos`.
    pub fn callable_at(&self, pos: usize) -> Option<&Callable> {
        self.callables.iter().filter(|callable| callable.start <= pos && pos < callable.end).max_by_key(|callable| callable.start)
    }

    /// The innermost class body holding `pos`.
    pub fn class_at(&self, pos: usize) -> Option<&str> {
        self.type_scopes
            .iter()
            .filter(|scope| scope.start <= pos && pos < scope.end)
            .max_by_key(|scope| scope.start)
            .and_then(|scope| scope.fqn.as_deref())
    }
}

fn compact(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

fn join(namespace: &str, name: &str) -> String {
    if namespace.is_empty() { name.to_string() } else { format!("{namespace}\\{name}") }
}

#[derive(Clone)]
struct Cx {
    block: usize,
    class: Option<String>,
    conditional: bool,
    callable: Option<usize>,
}

struct Walker<'s> {
    source: &'s str,
    path: &'s Path,
    facts: Facts,
}

impl<'s> Walker<'s> {
    fn namespace(&self, cx: &Cx) -> String {
        self.facts.blocks[cx.block].name.clone()
    }

    /// The token a written name is keyed by: its last `name`.
    fn key(node: Node<'_>) -> usize {
        match node.kind() {
            "qualified_name" | "relative_name" => {
                node.child_by_field_name("name").or_else(|| named_children(node).into_iter().last()).unwrap_or(node).start_byte()
            }
            _ => node.start_byte(),
        }
    }

    fn role(&mut self, node: Node<'_>, role: Role) {
        if matches!(node.kind(), "qualified_name" | "relative_name") {
            // Every segment before the name is a namespace.
            let mut stack = vec![node];
            while let Some(current) = stack.pop() {
                for child in named_children(current) {
                    match child.kind() {
                        "namespace_name" => stack.push(child),
                        "name" => {
                            self.facts.roles.entry(child.start_byte()).or_insert(Role::Namespace);
                        }
                        _ => {}
                    }
                }
            }
        }
        self.facts.roles.insert(Self::key(node), role);
    }

    fn written(&self, node: Node<'_>) -> String {
        compact(text(node, self.source))
    }

    fn class_ref(&mut self, scope: Node<'_>) -> ClassRef {
        match scope.kind() {
            "relative_scope" => match text(scope, self.source).to_ascii_lowercase().as_str() {
                "self" => ClassRef::SelfRef,
                "static" => ClassRef::StaticRef,
                _ => ClassRef::ParentRef,
            },
            "name" | "qualified_name" | "relative_name" => {
                let written = self.written(scope);
                self.role(scope, Role::Class(written.clone()));
                ClassRef::Named(written)
            }
            _ => ClassRef::Dynamic,
        }
    }

    fn object_ref(&self, object: Node<'_>) -> ObjRef {
        match object.kind() {
            "variable_name" => ObjRef::Var(text(object, self.source).trim_start_matches('$').to_string()),
            "member_access_expression" => {
                match (object.child_by_field_name("object"), object.child_by_field_name("name")) {
                    (Some(inner), Some(name)) if inner.kind() == "variable_name" && name.kind() == "name" => ObjRef::Prop(
                        text(inner, self.source).trim_start_matches('$').to_string(),
                        text(name, self.source).to_string(),
                    ),
                    _ => ObjRef::Other,
                }
            }
            _ => ObjRef::Other,
        }
    }

    fn walk(&mut self, node: Node<'_>, cx: &Cx) {
        let kind = node.kind();
        if CLASS_KINDS.contains(&kind) {
            self.class(node, cx);
            return;
        }
        match kind {
            "namespace_use_declaration" => {
                self.use_declaration(node, cx);
                return;
            }
            "function_definition" | "method_declaration" | "anonymous_function" | "arrow_function" => {
                self.callable(node, cx);
                return;
            }
            "const_declaration" if cx.class.is_none() => {
                for element in named_children(node).into_iter().filter(|n| n.kind() == "const_element") {
                    if let Some(name) = named_children(element).into_iter().find(|n| n.kind() == "name") {
                        let fqn = join(&self.namespace(cx), text(name, self.source));
                        self.facts.constants.push(Decl { fqn, conditional: cx.conditional });
                    }
                }
            }
            "include_expression" | "include_once_expression" | "require_expression" | "require_once_expression" => {
                let literal = named_children(node).first().is_some_and(|operand| literal_path(*operand));
                if !literal {
                    self.facts.dynamic_include = true;
                }
            }
            "function_call_expression" => {
                if let Some(function) = node.child_by_field_name("function")
                    && matches!(function.kind(), "name" | "qualified_name" | "relative_name")
                {
                    let written = self.written(function);
                    let bare = written.trim_start_matches('\\').to_ascii_lowercase();
                    match bare.as_str() {
                        "define" => {
                            if let Some(name) = first_string(node, self.source) {
                                self.facts.defines.insert(name);
                            }
                        }
                        "class_alias" => self.facts.class_alias = true,
                        "eval" => self.facts.eval = true,
                        "extract" | "compact" | "get_defined_vars" => self.dynamic(cx),
                        _ => {}
                    }
                    self.role(function, Role::Function(written));
                }
            }
            "object_creation_expression" => {
                if let Some(class) = named_children(node).into_iter().find(|n| matches!(n.kind(), "name" | "qualified_name" | "relative_name")) {
                    let written = self.written(class);
                    self.role(class, Role::Class(written));
                }
            }
            "scoped_call_expression" | "scoped_property_access_expression" | "class_constant_access_expression" => {
                let children = named_children(node);
                let scope = node.child_by_field_name("scope").or_else(|| children.first().copied());
                let name = node.child_by_field_name("name").or_else(|| children.get(1).copied());
                if let (Some(scope), Some(name)) = (scope, name) {
                    let class = self.class_ref(scope);
                    let (token, member) = match name.kind() {
                        "name" => (name, text(name, self.source).to_string()),
                        "variable_name" if kind == "scoped_property_access_expression" => {
                            let inner = named_children(name).into_iter().find(|n| n.kind() == "name").unwrap_or(name);
                            (inner, text(inner, self.source).to_string())
                        }
                        _ => (name, String::new()),
                    };
                    if !member.is_empty() && member != "class" {
                        self.facts.roles.insert(token.start_byte(), Role::Static {
                            class,
                            name: member,
                            call: kind == "scoped_call_expression",
                        });
                    }
                }
            }
            "member_call_expression" | "nullsafe_member_call_expression" | "member_access_expression" | "nullsafe_member_access_expression" => {
                if let (Some(object), Some(name)) = (node.child_by_field_name("object"), node.child_by_field_name("name"))
                    && name.kind() == "name"
                {
                    let object = self.object_ref(object);
                    self.facts.roles.insert(name.start_byte(), Role::Instance {
                        object,
                        name: text(name, self.source).to_string(),
                        call: kind.ends_with("call_expression"),
                    });
                }
            }
            "named_type" => {
                if let Some(class) = named_children(node).into_iter().find(|n| matches!(n.kind(), "name" | "qualified_name" | "relative_name")) {
                    let written = self.written(class);
                    self.role(class, Role::Class(written));
                }
            }
            "base_clause" | "class_interface_clause" | "use_declaration" => {
                for class in named_children(node).into_iter().filter(|n| matches!(n.kind(), "name" | "qualified_name" | "relative_name")) {
                    let written = self.written(class);
                    self.role(class, Role::Class(written));
                }
            }
            "binary_expression" => {
                let instanceof = all_children(node).iter().any(|child| child.kind() == "instanceof");
                if instanceof
                    && let Some(right) = node.child_by_field_name("right")
                    && matches!(right.kind(), "name" | "qualified_name" | "relative_name")
                {
                    let written = self.written(right);
                    self.role(right, Role::Class(written));
                }
            }
            "qualified_name" | "relative_name" | "name" => {
                if !self.facts.roles.contains_key(&Self::key(node)) && constant_position(node) {
                    let written = self.written(node);
                    self.role(node, Role::Constant(written));
                }
                return;
            }
            "assignment_expression" | "augmented_assignment_expression" | "reference_assignment_expression" => {
                if let Some(left) = node.child_by_field_name("left") {
                    self.assigned(left, cx);
                }
            }
            "global_declaration" | "static_variable_declaration" | "unset_statement" => {
                for child in named_children(node) {
                    self.assigned(child, cx);
                }
            }
            "foreach_statement" => {
                let mut cursor = node.walk();
                let target = node.children(&mut cursor).skip_while(|child| child.kind() != "as")
                    .skip(1).find(|child| child.is_named() && child.kind() != "comment");
                if let Some(target) = target {
                    self.assigned(target, cx);
                }
            }
            "catch_clause" => {
                if let Some(name) = node.child_by_field_name("name") {
                    self.assigned(name, cx);
                }
            }
            "dynamic_variable_name" => self.dynamic(cx),
            _ => {}
        }
        let inner = if CONDITIONAL.contains(&kind) { Cx { conditional: true, ..cx.clone() } } else { cx.clone() };
        for child in named_children(node) {
            self.walk(child, &inner);
        }
    }

    fn dynamic(&mut self, cx: &Cx) {
        if let Some(index) = cx.callable {
            self.facts.callables[index].dynamic = true;
        }
    }

    fn assigned(&mut self, node: Node<'_>, cx: &Cx) {
        let Some(index) = cx.callable else { return };
        let mut stack = vec![node];
        while let Some(current) = stack.pop() {
            if current.kind() == "variable_name" {
                let name = text(current, self.source).trim_start_matches('$').to_string();
                self.facts.callables[index].assigned.insert(name);
            } else if !matches!(current.kind(), "member_access_expression" | "subscript_expression" | "scoped_property_access_expression") {
                stack.extend(named_children(current));
            }
        }
    }

    fn use_declaration(&mut self, node: Node<'_>, cx: &Cx) {
        let tokens: Vec<&str> = all_children(node).iter().filter(|child| !child.is_named()).map(|child| child.kind()).collect();
        let declared = if tokens.contains(&"function") {
            UseKind::Function
        } else if tokens.contains(&"const") {
            UseKind::Const
        } else {
            UseKind::Class
        };
        let prefix = named_children(node).into_iter().find(|n| n.kind() == "namespace_name").map(|n| self.written(n));
        let mut clauses: Vec<Node<'_>> = named_children(node).into_iter().filter(|n| n.kind() == "namespace_use_clause").collect();
        if let Some(group) = node.child_by_field_name("body") {
            clauses.extend(named_children(group).into_iter().filter(|n| n.kind() == "namespace_use_clause"));
        }
        let span = text_span_for_node(node);
        for clause in clauses {
            let clause_tokens: Vec<&str> = all_children(clause).iter().filter(|child| !child.is_named()).map(|child| child.kind()).collect();
            let kind = if clause_tokens.contains(&"function") {
                UseKind::Function
            } else if clause_tokens.contains(&"const") {
                UseKind::Const
            } else {
                declared
            };
            let alias_node = clause.child_by_field_name("alias");
            let Some(name) = named_children(clause).into_iter().find(|n| Some(*n) != alias_node && matches!(n.kind(), "name" | "qualified_name"))
            else {
                continue;
            };
            let written = self.written(name);
            let written = written.trim_start_matches('\\');
            let fqn = match &prefix {
                Some(prefix) => format!("{}\\{written}", prefix.trim_start_matches('\\')),
                None => written.to_string(),
            };
            let alias = alias_node
                .map(|alias| text(alias, self.source).to_string())
                .unwrap_or_else(|| fqn.rsplit('\\').next().unwrap_or(&fqn).to_string());
            self.role(name, Role::Imported(kind, fqn.clone()));
            self.facts.uses.push(Use { kind, fqn, alias, block: cx.block, conditional: cx.conditional, span: span.clone() });
        }
    }

    fn callable(&mut self, node: Node<'_>, cx: &Cx) {
        let kind = node.kind();
        if kind == "function_definition"
            && cx.class.is_none()
            && let Some(name) = node.child_by_field_name("name")
        {
            let fqn = join(&self.namespace(cx), text(name, self.source));
            self.facts.functions.push(Decl { fqn, conditional: cx.conditional || cx.callable.is_some() });
        }
        let mut params = HashMap::new();
        if let Some(parameters) = node.child_by_field_name("parameters") {
            for param in named_children(parameters) {
                let Some(name) = param.child_by_field_name("name") else { continue };
                let ty = param.child_by_field_name("type").and_then(|ty| match ty.kind() {
                    "named_type" => named_children(ty).first().map(|class| self.written(*class)),
                    "optional_type" => named_children(ty)
                        .into_iter()
                        .find(|n| n.kind() == "named_type")
                        .and_then(|named| named_children(named).first().map(|class| self.written(*class))),
                    _ => None,
                });
                params.insert(text(name, self.source).trim_start_matches('$').to_string(), ty);
            }
        }
        let closure = matches!(kind, "anonymous_function" | "arrow_function");
        let class = cx.class.clone();
        self.facts.callables.push(Callable {
            start: node.start_byte(),
            end: node.end_byte(),
            class,
            closure,
            params,
            assigned: HashSet::new(),
            dynamic: false,
        });
        let index = self.facts.callables.len() - 1;
        // An arrow function reads its parent's variables by value.
        let inner = Cx { block: cx.block, class: cx.class.clone(), conditional: true, callable: Some(index) };
        for child in named_children(node) {
            if Some(child) != node.child_by_field_name("name") {
                self.walk(child, &inner);
            }
        }
    }

    fn class(&mut self, node: Node<'_>, cx: &Cx) {
        let Some(name) = node.child_by_field_name("name").map(|name| text(name, self.source).to_string()) else { return };
        let fqn = join(&self.namespace(cx), &name);
        let has_final = named_children(node).iter().any(|child| child.kind() == "final_modifier");
        let has_supers = named_children(node).iter().any(|child| matches!(child.kind(), "base_clause" | "class_interface_clause"));
        let mut decl = TypeDecl {
            path: self.path.to_path_buf(),
            fqn: fqn.clone(),
            namespace: self.namespace(cx),
            top: fqn.clone(),
            is_final: has_final || node.kind() == "enum_declaration",
            is_partial: false,
            opaque: false,
            has_supers,
            conditional: cx.conditional || cx.callable.is_some(),
            vis: Vis::Public,
            members: Vec::new(),
            namespace_span: self.facts.blocks[cx.block].span.clone(),
        };
        let inner = Cx { block: cx.block, class: Some(fqn.clone()), conditional: cx.conditional, callable: cx.callable };
        for child in named_children(node) {
            if matches!(child.kind(), "base_clause" | "class_interface_clause") {
                self.walk(child, &inner);
            }
        }
        let Some(body) = node.child_by_field_name("body") else {
            self.facts.types.push(decl);
            return;
        };
        self.facts.type_scopes.push(TypeScope { fqn: Some(fqn.clone()), start: body.start_byte(), end: body.end_byte() });
        for item in named_children(body) {
            let modifiers: Vec<String> = named_children(item)
                .into_iter()
                .filter(|n| n.kind().ends_with("_modifier"))
                .map(|n| text(n, self.source).to_ascii_lowercase())
                .collect();
            let has = |word: &str| modifiers.iter().any(|m| m == word);
            let vis = if has("private") {
                Vis::Private
            } else if has("protected") {
                Vis::Protected
            } else {
                Vis::Public
            };
            let member = |name: String, kind: MemberKind, written_type: Option<String>| Member {
                name,
                kind,
                is_static: has("static") || matches!(kind, MemberKind::Constant | MemberKind::Variant),
                fixed: kind != MemberKind::Method || has("final") || has("private"),
                vis,
                written_type,
                generic: false,
                extension: false,
                conditional: false,
                pos: item.start_byte(),
            };
            match item.kind() {
                "method_declaration" => {
                    if let Some(name) = item.child_by_field_name("name") {
                        let name = text(name, self.source).to_string();
                        if MAGIC.contains(&name.to_ascii_lowercase().as_str()) {
                            decl.opaque = true;
                        }
                        decl.members.push(member(name, MemberKind::Method, None));
                    }
                }
                "property_declaration" => {
                    let ty = item.child_by_field_name("type").and_then(|ty| match ty.kind() {
                        "named_type" => named_children(ty).first().map(|class| self.written(*class)),
                        "optional_type" => named_children(ty)
                            .into_iter()
                            .find(|n| n.kind() == "named_type")
                            .and_then(|named| named_children(named).first().map(|class| self.written(*class))),
                        _ => None,
                    });
                    for element in named_children(item).into_iter().filter(|n| n.kind() == "property_element") {
                        if let Some(name) = element.child_by_field_name("name") {
                            let name = text(name, self.source).trim_start_matches('$').to_string();
                            decl.members.push(member(name, MemberKind::Field, ty.clone()));
                        }
                    }
                }
                "const_declaration" => {
                    for element in named_children(item).into_iter().filter(|n| n.kind() == "const_element") {
                        if let Some(name) = named_children(element).into_iter().find(|n| n.kind() == "name") {
                            decl.members.push(member(text(name, self.source).to_string(), MemberKind::Constant, None));
                        }
                    }
                }
                "enum_case" => {
                    if let Some(name) = item.child_by_field_name("name") {
                        decl.members.push(member(text(name, self.source).to_string(), MemberKind::Variant, None));
                    }
                }
                // Trait members, and their conflict resolution, are not
                // modeled.
                "use_declaration" => decl.opaque = true,
                _ => {}
            }
            self.walk(item, &inner);
        }
        self.facts.types.push(decl);
    }
}

/// Whether an include operand is a literal path (`'a.php'`,
/// `__DIR__ . '/a.php'`).
fn literal_path(node: Node<'_>) -> bool {
    match node.kind() {
        "string" | "encapsed_string" => named_children(node).iter().all(|child| child.kind() == "string_content"),
        "parenthesized_expression" => named_children(node).first().is_some_and(|inner| literal_path(*inner)),
        "binary_expression" => {
            let parts = named_children(node);
            parts.len() == 2 && parts.iter().all(|part| part.kind() == "name" || literal_path(*part))
        }
        "name" => true,
        _ => false,
    }
}

/// The first argument of a call when it is a plain string literal.
fn first_string(call: Node<'_>, source: &str) -> Option<String> {
    let arguments = call.child_by_field_name("arguments")?;
    let first = named_children(arguments).into_iter().find(|n| n.kind() == "argument")?;
    let string = named_children(first).into_iter().find(|n| matches!(n.kind(), "string" | "encapsed_string"))?;
    let content = named_children(string).into_iter().find(|n| n.kind() == "string_content")?;
    Some(text(content, source).to_string())
}

/// Whether a bare or qualified name stands where an expression reads a
/// constant (not a declaration name, a type, a label or a named argument).
fn constant_position(node: Node<'_>) -> bool {
    let Some(parent) = node.parent() else { return false };
    if parent.kind() == "argument" && parent.child_by_field_name("name") == Some(node) {
        return false;
    }
    !matches!(
        parent.kind(),
        "class_declaration"
            | "interface_declaration"
            | "trait_declaration"
            | "enum_declaration"
            | "enum_case"
            | "function_definition"
            | "method_declaration"
            | "const_element"
            | "namespace_definition"
            | "namespace_name"
            | "namespace_use_clause"
            | "qualified_name"
            | "relative_name"
            | "variable_name"
            | "property_element"
            | "named_type"
            | "relative_scope"
            | "attribute"
            | "goto_statement"
            | "named_label_statement"
            | "use_declaration"
            | "use_instead_of_clause"
            | "use_as_clause"
            | "base_clause"
            | "class_interface_clause"
            | "function_call_expression"
            | "object_creation_expression"
            | "scoped_call_expression"
            | "class_constant_access_expression"
            | "scoped_property_access_expression"
            | "member_call_expression"
            | "member_access_expression"
            | "nullsafe_member_call_expression"
            | "nullsafe_member_access_expression"
    )
}
