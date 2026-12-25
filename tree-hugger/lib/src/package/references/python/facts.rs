//! Package-only binding facts of one Python file: its scopes, the names
//! each scope binds and how, its import statements, its literal `__all__`
//! and the dynamic forms that withhold proofs.
//!
//! Python binds a name in a scope wherever the scope assigns it, regardless
//! of statement order, so facts are a set of bindings per scope rather than
//! a flow. Annotations and default values of a `def` belong to the
//! enclosing scope; a scope's lookup range is only its body.

use std::collections::{BTreeSet, HashMap};

use tree_sitter::{Node, Parser};

use crate::file::extract::text_span_for_node;
use crate::shared::{ProgrammingLanguage, TextSpan};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ScopeKind {
    Module,
    Function,
    Class,
    Comprehension,
}

#[derive(Debug)]
pub(super) struct Scope {
    pub kind: ScopeKind,
    pub parent: Option<usize>,
    /// The byte range names are looked up in.
    pub start: usize,
    pub end: usize,
    /// The in-file qualified name of the `def`/`class` (`Point.norm`).
    pub qualified: String,
    pub bindings: HashMap<String, Vec<Binding>>,
    /// Names declared `global` or `nonlocal` here.
    pub free: BTreeSet<String>,
    /// Bindings this model cannot enumerate (`match` capture patterns).
    pub opaque: bool,
    /// Star imports of this scope.
    pub stars: Vec<Star>,
    /// A class's written bases, each with a position in its enclosing scope.
    pub bases: Vec<Written>,
}

/// A dotted expression as written, with a byte position whose scope it is
/// evaluated in; `text` is `None` for any other expression form.
#[derive(Debug, Clone)]
pub(super) struct Written {
    pub text: Option<String>,
    pub pos: usize,
}

#[derive(Debug, Clone)]
pub(super) struct Binding {
    pub kind: BindingKind,
    /// Nested in an `if`, `try`, loop, `with` or `match` of its scope.
    pub conditional: bool,
}

#[derive(Debug, Clone)]
pub(super) enum BindingKind {
    /// A `def` or `class`, by in-file qualified name.
    Def { qualified: String },
    Import(Import),
    Param { annotation: Option<Written>, receiver: Option<Receiver> },
    /// A plain `name = …` or `name: T = …`; `ctor` is a call's callee.
    Assign { annotation: Option<Written>, ctor: Option<Written> },
    /// `name: T` without a value; binds only in a function.
    Annotated(Written),
    /// Every other binding form (loop and `with` targets, `except` names,
    /// destructuring, augmented assignment, `del`, walrus).
    Other,
}

/// What the first parameter of a method holds.
#[derive(Debug, Clone)]
pub(super) enum Receiver {
    /// An instance of the class with this in-file qualified name.
    Instance(String),
    /// The class itself (`@classmethod`).
    Class(String),
}

#[derive(Debug, Clone)]
pub(super) struct Import {
    pub form: ImportForm,
    pub statement: TextSpan,
}

#[derive(Debug, Clone)]
pub(super) enum ImportForm {
    /// `import a.b` (binds the module `a`) or `import a.b as x` (binds
    /// `a.b`): `module` is what was written, `bound` the module the name
    /// holds.
    Module { module: String, bound: String },
    /// `from module import name [as alias]`; `module` may be relative.
    From { module: String, name: String },
}

#[derive(Debug, Clone)]
pub(super) struct Star {
    pub module: String,
    pub conditional: bool,
    pub statement: TextSpan,
}

/// A `from … import` name as written in its statement.
#[derive(Debug, Clone)]
pub(super) struct FromName {
    pub start: usize,
    pub end: usize,
    pub module: String,
    pub name: String,
    pub statement: TextSpan,
}

/// The module's `__all__`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum AllNames {
    Absent,
    Literal(Vec<String>),
    /// Computed, edited, conditional or assigned more than once.
    Unsupported,
}

#[derive(Debug)]
pub(super) struct Facts {
    /// Index 0 is the module.
    pub scopes: Vec<Scope>,
    pub from_names: Vec<FromName>,
    /// Byte ranges of every import statement.
    pub import_statements: Vec<(usize, usize)>,
    pub all: AllNames,
    /// `importlib`, `__import__` or `sys.path` appear.
    pub dynamic: bool,
    /// `setattr`/`delattr` is called.
    pub setattr: bool,
    /// Objects of attribute assignments (`Point.norm = …`), as written.
    pub mutated: BTreeSet<String>,
    /// Names any scope declares `global`.
    pub globals: BTreeSet<String>,
}

impl Facts {
    pub fn parse(source: &str) -> Self {
        let mut parser = Parser::new();
        let tree = ProgrammingLanguage::Python
            .tree_sitter_language()
            .ok()
            .and_then(|grammar| parser.set_language(&grammar).ok())
            .and_then(|()| parser.parse(source, None));
        let mut walker = Walker {
            source,
            facts: Facts {
                scopes: vec![new_scope(ScopeKind::Module, None, 0, source.len(), String::new())],
                from_names: Vec::new(),
                import_statements: Vec::new(),
                all: AllNames::Absent,
                dynamic: false,
                setattr: false,
                mutated: BTreeSet::new(),
                globals: BTreeSet::new(),
            },
            all_ops: Vec::new(),
        };
        match tree {
            Some(tree) => walker.children(tree.root_node(), 0, false),
            None => walker.facts.scopes[0].opaque = true,
        }
        let mut facts = walker.facts;
        facts.all = match walker.all_ops.as_slice() {
            [] => AllNames::Absent,
            [Some(names)] => AllNames::Literal(names.clone()),
            _ => AllNames::Unsupported,
        };
        facts
    }

    /// The innermost scope whose lookup range holds `pos`.
    pub fn scope_at(&self, pos: usize) -> usize {
        let mut best = 0;
        for (index, scope) in self.scopes.iter().enumerate() {
            let inner = &self.scopes[best];
            if scope.start <= pos && pos < scope.end && scope.end - scope.start <= inner.end - inner.start {
                best = index;
            }
        }
        best
    }

    pub fn class_scope(&self, qualified: &str) -> Option<&Scope> {
        self.scopes.iter().find(|scope| scope.kind == ScopeKind::Class && scope.qualified == qualified)
    }

    pub fn in_import_statement(&self, pos: usize) -> bool {
        self.import_statements.iter().any(|(start, end)| *start <= pos && pos < *end)
    }
}

fn new_scope(kind: ScopeKind, parent: Option<usize>, start: usize, end: usize, qualified: String) -> Scope {
    Scope {
        kind,
        parent,
        start,
        end,
        qualified,
        bindings: HashMap::new(),
        free: BTreeSet::new(),
        opaque: false,
        stars: Vec::new(),
        bases: Vec::new(),
    }
}

struct Walker<'s> {
    source: &'s str,
    facts: Facts,
    /// Each module-level binding of `__all__`: its literal names, or `None`.
    all_ops: Vec<Option<Vec<String>>>,
}

const COMPREHENSIONS: &[&str] = &["list_comprehension", "set_comprehension", "dictionary_comprehension", "generator_expression"];
const COMPOUND: &[&str] = &["if_statement", "try_statement", "while_statement", "with_statement", "for_statement", "match_statement"];

impl<'s> Walker<'s> {
    fn text(&self, node: Node<'_>) -> &'s str {
        &self.source[node.byte_range()]
    }

    fn children(&mut self, node: Node<'_>, scope: usize, conditional: bool) {
        let mut cursor = node.walk();
        let children: Vec<Node<'_>> = node.named_children(&mut cursor).collect();
        for child in children {
            self.visit(child, scope, conditional);
        }
    }

    /// Records a binding other than a plain assignment (see `assignment`).
    fn bind(&mut self, scope: usize, name: &str, kind: BindingKind, conditional: bool) {
        if scope == 0 && name == "__all__" {
            self.all_ops.push(None);
        }
        self.facts.scopes[scope].bindings.entry(name.to_string()).or_default().push(Binding { kind, conditional });
    }

    /// The nearest scope that is not a comprehension (walrus targets).
    fn binding_scope(&self, mut scope: usize) -> usize {
        while self.facts.scopes[scope].kind == ScopeKind::Comprehension {
            scope = self.facts.scopes[scope].parent.unwrap_or(0);
        }
        scope
    }

    fn written(&self, node: Option<Node<'_>>, pos: usize) -> Option<Written> {
        node.map(|node| Written { text: dotted(self.text(node)), pos })
    }

    fn visit(&mut self, node: Node<'_>, scope: usize, conditional: bool) {
        match node.kind() {
            "decorated_definition" => {
                let static_like = decorators(node, self.source);
                let mut cursor = node.walk();
                let children: Vec<Node<'_>> = node.named_children(&mut cursor).collect();
                for child in children {
                    match child.kind() {
                        "function_definition" => self.function(child, scope, conditional, &static_like),
                        "class_definition" => self.class(child, scope, conditional),
                        _ => self.visit(child, scope, conditional),
                    }
                }
            }
            "function_definition" => self.function(node, scope, conditional, &[]),
            "class_definition" => self.class(node, scope, conditional),
            "lambda" => {
                let Some(body) = node.child_by_field_name("body") else { return };
                let inner = self.push_scope(ScopeKind::Function, scope, body, String::new());
                if let Some(parameters) = node.child_by_field_name("parameters") {
                    self.parameters(parameters, scope, inner, node.start_byte(), None);
                }
                self.visit(body, inner, false);
            }
            kind if COMPREHENSIONS.contains(&kind) => {
                let inner = self.push_scope(ScopeKind::Comprehension, scope, node, String::new());
                let mut cursor = node.walk();
                let children: Vec<Node<'_>> = node.named_children(&mut cursor).collect();
                for child in children {
                    if child.kind() == "for_in_clause" {
                        if let Some(left) = child.child_by_field_name("left") {
                            self.targets(left, inner, false);
                        }
                        if let Some(right) = child.child_by_field_name("right") {
                            self.visit(right, inner, false);
                        }
                    } else {
                        self.visit(child, inner, false);
                    }
                }
            }
            "import_statement" => self.import(node, scope, conditional),
            "import_from_statement" => self.import_from(node, scope, conditional),
            "future_import_statement" => {}
            "global_statement" | "nonlocal_statement" => {
                let mut cursor = node.walk();
                let names: Vec<String> =
                    node.named_children(&mut cursor).filter(|c| c.kind() == "identifier").map(|c| self.text(c).to_string()).collect();
                if node.kind() == "global_statement" {
                    self.facts.globals.extend(names.iter().cloned());
                }
                self.facts.scopes[scope].free.extend(names);
            }
            "assignment" => self.assignment(node, scope, conditional),
            "augmented_assignment" => {
                if let Some(left) = node.child_by_field_name("left") {
                    self.targets(left, scope, conditional);
                }
                if let Some(right) = node.child_by_field_name("right") {
                    self.visit(right, scope, conditional);
                }
            }
            "named_expression" => {
                if let Some(name) = node.child_by_field_name("name") {
                    let target = self.binding_scope(scope);
                    let name = self.text(name).to_string();
                    self.bind(target, &name, BindingKind::Other, true);
                }
                if let Some(value) = node.child_by_field_name("value") {
                    self.visit(value, scope, conditional);
                }
            }
            "for_statement" => {
                if let Some(left) = node.child_by_field_name("left") {
                    self.targets(left, scope, true);
                }
                let mut cursor = node.walk();
                let children: Vec<Node<'_>> = node.named_children(&mut cursor).collect();
                for child in children {
                    if Some(child) != node.child_by_field_name("left") {
                        self.visit(child, scope, true);
                    }
                }
            }
            "as_pattern" => {
                if let Some(alias) = node.child_by_field_name("alias") {
                    self.targets(alias, scope, true);
                }
                let mut cursor = node.walk();
                let children: Vec<Node<'_>> = node.named_children(&mut cursor).collect();
                for child in children {
                    if Some(child) != node.child_by_field_name("alias") {
                        self.visit(child, scope, true);
                    }
                }
            }
            "except_clause" => {
                if let Some(alias) = node.child_by_field_name("alias") {
                    self.targets(alias, scope, true);
                }
                self.children(node, scope, true);
            }
            "delete_statement" => {
                self.children_as_targets(node, scope, conditional);
            }
            "type_alias_statement" => {
                if let Some(left) = node.child_by_field_name("left") {
                    let name = self.text(left).to_string();
                    self.bind(scope, &name, BindingKind::Other, conditional);
                }
            }
            "match_statement" => {
                self.facts.scopes[scope].opaque = true;
                self.children(node, scope, true);
            }
            kind if COMPOUND.contains(&kind) => self.children(node, scope, true),
            "call" => {
                if let Some(function) = node.child_by_field_name("function") {
                    match self.text(function) {
                        "setattr" | "delattr" => self.facts.setattr = true,
                        "__import__" => self.facts.dynamic = true,
                        _ => {}
                    }
                }
                self.children(node, scope, conditional);
            }
            "attribute" => {
                let text = self.text(node);
                if text.starts_with("sys.path") {
                    self.facts.dynamic = true;
                }
                if node.child_by_field_name("object").is_some_and(|object| self.text(object) == "__all__") && scope == 0 {
                    self.all_ops.push(None);
                }
                self.children(node, scope, conditional);
            }
            _ => self.children(node, scope, conditional),
        }
    }

    fn push_scope(&mut self, kind: ScopeKind, parent: usize, range: Node<'_>, qualified: String) -> usize {
        self.facts.scopes.push(new_scope(kind, Some(parent), range.start_byte(), range.end_byte(), qualified));
        self.facts.scopes.len() - 1
    }

    fn qualify(&self, scope: usize, name: &str) -> String {
        let outer = &self.facts.scopes[scope].qualified;
        if outer.is_empty() { name.to_string() } else { format!("{outer}.{name}") }
    }

    fn function(&mut self, node: Node<'_>, scope: usize, conditional: bool, decorators: &[String]) {
        let Some(name) = node.child_by_field_name("name").map(|name| self.text(name).to_string()) else { return };
        let qualified = self.qualify(scope, &name);
        self.bind(scope, &name, BindingKind::Def { qualified: qualified.clone() }, conditional);
        let Some(body) = node.child_by_field_name("body") else { return };
        let inner = self.push_scope(ScopeKind::Function, scope, body, qualified);
        let receiver = (self.facts.scopes[scope].kind == ScopeKind::Class).then(|| {
            let class = self.facts.scopes[scope].qualified.clone();
            if decorators.iter().any(|d| d == "staticmethod") {
                None
            } else if decorators.iter().any(|d| d == "classmethod") {
                Some(Receiver::Class(class))
            } else {
                Some(Receiver::Instance(class))
            }
        });
        if let Some(parameters) = node.child_by_field_name("parameters") {
            self.parameters(parameters, scope, inner, node.start_byte(), receiver.flatten());
        }
        self.visit(body, inner, false);
    }

    fn class(&mut self, node: Node<'_>, scope: usize, conditional: bool) {
        let Some(name) = node.child_by_field_name("name").map(|name| self.text(name).to_string()) else { return };
        let qualified = self.qualify(scope, &name);
        self.bind(scope, &name, BindingKind::Def { qualified: qualified.clone() }, conditional);
        let mut bases = Vec::new();
        if let Some(superclasses) = node.child_by_field_name("superclasses") {
            let mut cursor = superclasses.walk();
            for base in superclasses.named_children(&mut cursor) {
                if base.kind() != "keyword_argument" && base.kind() != "comment" {
                    bases.push(Written { text: dotted(self.text(base)), pos: node.start_byte() });
                }
            }
            self.visit(superclasses, scope, conditional);
        }
        let Some(body) = node.child_by_field_name("body") else { return };
        let inner = self.push_scope(ScopeKind::Class, scope, body, qualified);
        self.facts.scopes[inner].bases = bases;
        self.visit(body, inner, false);
    }

    /// Binds a parameter list in `inner`; annotations and defaults are
    /// evaluated in `outer` at `pos`.
    fn parameters(&mut self, parameters: Node<'_>, outer: usize, inner: usize, pos: usize, mut receiver: Option<Receiver>) {
        let mut cursor = parameters.walk();
        let children: Vec<Node<'_>> = parameters.named_children(&mut cursor).collect();
        for parameter in children {
            let (name, annotation) = match parameter.kind() {
                "identifier" => (Some(parameter), None),
                "typed_parameter" => {
                    let mut inner_cursor = parameter.walk();
                    let name = parameter.named_children(&mut inner_cursor).find(|c| c.kind() == "identifier");
                    (name, parameter.child_by_field_name("type"))
                }
                "default_parameter" | "typed_default_parameter" => {
                    if let Some(value) = parameter.child_by_field_name("value") {
                        self.visit(value, outer, false);
                    }
                    (parameter.child_by_field_name("name").filter(|n| n.kind() == "identifier"), parameter.child_by_field_name("type"))
                }
                "list_splat_pattern" | "dictionary_splat_pattern" => {
                    let mut inner_cursor = parameter.walk();
                    let name = parameter.named_children(&mut inner_cursor).find(|c| c.kind() == "identifier");
                    (name, None)
                }
                _ => (None, None),
            };
            let Some(name) = name else {
                if parameter.kind() == "tuple_pattern" {
                    self.targets(parameter, inner, false);
                }
                continue;
            };
            let first_receiver = if parameter.kind() == "identifier" || parameter.kind() == "typed_parameter" {
                receiver.take()
            } else {
                receiver = None;
                None
            };
            let name = self.text(name).to_string();
            let annotation = self.written(annotation, pos);
            self.bind(inner, &name, BindingKind::Param { annotation, receiver: first_receiver }, false);
        }
    }

    fn assignment(&mut self, node: Node<'_>, scope: usize, conditional: bool) {
        let left = node.child_by_field_name("left");
        let right = node.child_by_field_name("right");
        let annotation = node.child_by_field_name("type");
        if let Some(left) = left {
            if left.kind() == "identifier" {
                let name = self.text(left).to_string();
                let annotation = self.written(annotation, node.start_byte());
                if scope == 0 && name == "__all__" {
                    self.all_ops.push(right.and_then(|right| literal_strings(right, self.source)).filter(|_| !conditional));
                }
                let kind = match (right, annotation) {
                    (None, Some(annotation)) => {
                        if self.facts.scopes[scope].kind == ScopeKind::Function {
                            Some(BindingKind::Annotated(annotation))
                        } else {
                            None
                        }
                    }
                    (None, None) => None,
                    (Some(right), annotation) => {
                        let ctor = (right.kind() == "call")
                            .then(|| right.child_by_field_name("function"))
                            .flatten()
                            .map(|function| Written { text: dotted(self.text(function)), pos: right.start_byte() });
                        Some(BindingKind::Assign { annotation, ctor })
                    }
                };
                if let Some(kind) = kind {
                    // Not `bind`: this `__all__` assignment was recorded above.
                    self.facts.scopes[scope].bindings.entry(name).or_default().push(Binding { kind, conditional });
                }
            } else {
                self.targets(left, scope, conditional);
            }
        }
        if let Some(annotation) = annotation {
            self.visit(annotation, scope, conditional);
        }
        if let Some(right) = right {
            self.visit(right, scope, conditional);
        }
    }

    fn children_as_targets(&mut self, node: Node<'_>, scope: usize, conditional: bool) {
        let mut cursor = node.walk();
        let children: Vec<Node<'_>> = node.named_children(&mut cursor).collect();
        for child in children {
            self.targets(child, scope, conditional);
        }
    }

    /// Binds every name a target pattern assigns as [`BindingKind::Other`].
    fn targets(&mut self, node: Node<'_>, scope: usize, conditional: bool) {
        match node.kind() {
            "identifier" => {
                let name = self.text(node).to_string();
                self.bind(scope, &name, BindingKind::Other, conditional);
            }
            "attribute" => {
                if let Some(object) = node.child_by_field_name("object") {
                    self.facts.mutated.insert(self.text(object).to_string());
                }
                self.visit(node, scope, conditional);
            }
            "subscript" => self.visit(node, scope, conditional),
            _ => self.children_as_targets(node, scope, conditional),
        }
    }

    fn import(&mut self, node: Node<'_>, scope: usize, conditional: bool) {
        self.facts.import_statements.push((node.start_byte(), node.end_byte()));
        let statement = text_span_for_node(node);
        let mut cursor = node.walk();
        let names: Vec<Node<'_>> = node.children_by_field_name("name", &mut cursor).collect();
        for name in names {
            let (module, bound_name, bound) = match name.kind() {
                "aliased_import" => {
                    let Some(module) = name.child_by_field_name("name").map(|n| self.text(n).to_string()) else { continue };
                    let Some(alias) = name.child_by_field_name("alias").map(|n| self.text(n).to_string()) else { continue };
                    (module.clone(), alias, module)
                }
                _ => {
                    let module = self.text(name).to_string();
                    let first = module.split('.').next().unwrap_or_default().to_string();
                    (module, first.clone(), first)
                }
            };
            if module.split('.').next() == Some("importlib") {
                self.facts.dynamic = true;
            }
            let form = ImportForm::Module { module, bound };
            self.bind(scope, &bound_name, BindingKind::Import(Import { form, statement: statement.clone() }), conditional);
        }
    }

    fn import_from(&mut self, node: Node<'_>, scope: usize, conditional: bool) {
        self.facts.import_statements.push((node.start_byte(), node.end_byte()));
        let statement = text_span_for_node(node);
        let Some(module) = node.child_by_field_name("module_name").map(|n| self.text(n).split_whitespace().collect::<String>()) else {
            return;
        };
        if module.split('.').next() == Some("importlib") {
            self.facts.dynamic = true;
        }
        let mut cursor = node.walk();
        if node.named_children(&mut cursor).any(|child| child.kind() == "wildcard_import") {
            self.facts.scopes[scope].stars.push(Star { module, conditional, statement });
            return;
        }
        let mut cursor = node.walk();
        let names: Vec<Node<'_>> = node.children_by_field_name("name", &mut cursor).collect();
        for name in names {
            let (original, bound) = match name.kind() {
                "aliased_import" => (name.child_by_field_name("name"), name.child_by_field_name("alias")),
                _ => (Some(name), Some(name)),
            };
            let (Some(original), Some(bound)) = (original, bound) else { continue };
            let imported = self.text(original).to_string();
            self.facts.from_names.push(FromName {
                start: original.start_byte(),
                end: original.end_byte(),
                module: module.clone(),
                name: imported.clone(),
                statement: statement.clone(),
            });
            let form = ImportForm::From { module: module.clone(), name: imported };
            let bound = self.text(bound).to_string();
            self.bind(scope, &bound, BindingKind::Import(Import { form, statement: statement.clone() }), conditional);
        }
    }
}

/// The decorator names of a decorated definition (`staticmethod`).
fn decorators(node: Node<'_>, source: &str) -> Vec<String> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor)
        .filter(|child| child.kind() == "decorator")
        .map(|decorator| source[decorator.byte_range()].trim_start_matches('@').trim().to_string())
        .collect()
}

/// `text` when it is a dotted identifier path (`P`, `pm.Point`), quotes of
/// a string annotation removed.
pub(super) fn dotted(text: &str) -> Option<String> {
    let text: String = text.split_whitespace().collect();
    let text = text.trim_matches(|c| c == '"' || c == '\'');
    let valid = !text.is_empty()
        && text.split('.').all(|segment| {
            segment.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_')
                && segment.chars().all(|c| c.is_alphanumeric() || c == '_')
        });
    valid.then(|| text.to_string())
}

/// The strings of a list or tuple holding only plain string literals.
fn literal_strings(node: Node<'_>, source: &str) -> Option<Vec<String>> {
    if !matches!(node.kind(), "list" | "tuple") {
        return None;
    }
    let mut cursor = node.walk();
    let mut names = Vec::new();
    for item in node.named_children(&mut cursor) {
        if item.kind() == "comment" {
            continue;
        }
        if item.kind() != "string" {
            return None;
        }
        let mut inner = item.walk();
        let mut content = String::new();
        for part in item.named_children(&mut inner) {
            match part.kind() {
                "string_start" => {
                    let prefix = &source[part.byte_range()];
                    if prefix.chars().any(|c| matches!(c, 'f' | 'F' | 'b' | 'B')) {
                        return None;
                    }
                }
                "string_content" => content.push_str(&source[part.byte_range()]),
                "string_end" => {}
                _ => return None,
            }
        }
        names.push(content);
    }
    Some(names)
}
