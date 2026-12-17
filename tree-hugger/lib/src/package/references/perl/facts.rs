//! Package-only facts of one Perl file: its package regions, named subs,
//! `use` imports with their literal lists, each package's Exporter
//! interface, and the forms that can install a sub by a route this model
//! does not follow (typeglob assignment, `->import`, string `eval`, a
//! computed `require`, `@INC` edits).
//!
//! Named subs and `use` run at compile time, so neither is conditional on
//! the code around it; an export list assigned under a condition or in a
//! sub is.

use std::collections::HashMap;

use tree_sitter::{Node, Parser};

use crate::file::extract::text_span_for_node;
use crate::shared::{ProgrammingLanguage, TextSpan};

/// A package; `None` is `main`.
pub(super) type Package = Option<String>;

#[derive(Debug, Clone)]
struct Region {
    start: usize,
    end: usize,
    package: Package,
}

#[derive(Debug, Clone)]
pub(super) struct Sub {
    pub name: String,
    pub package: Package,
}

/// The import list of `use Module LIST`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ImportList {
    /// No list: the module's `@EXPORT`.
    Default,
    /// A literal list (`qw(..)`, quoted strings, `()`), `&` dropped.
    Names(Vec<String>),
    /// Anything else.
    Computed,
}

#[derive(Debug, Clone)]
pub(super) struct Use {
    pub module: String,
    pub package: Package,
    pub list: ImportList,
    pub span: TextSpan,
}

/// One package's Exporter interface.
#[derive(Debug, Clone, Default)]
pub(super) struct Exports {
    /// `import` is inherited from `Exporter`.
    pub exporter: bool,
    pub export: Vec<String>,
    pub export_ok: Vec<String>,
    pub tags: HashMap<String, Vec<String>>,
    /// An export list not read as literals.
    pub computed: bool,
    /// An export list assigned under a condition, in a loop or in a sub.
    pub conditional: bool,
    /// The package defines its own `import` or `unimport`.
    pub custom_import: bool,
    /// The package defines `AUTOLOAD`.
    pub autoload: bool,
}

#[derive(Debug, Default)]
pub(super) struct Facts {
    regions: Vec<Region>,
    /// The first `package` statement of each named package.
    pub package_statements: HashMap<String, TextSpan>,
    pub subs: Vec<Sub>,
    pub uses: Vec<Use>,
    pub packages: HashMap<Package, Exports>,
    /// Names assigned through a typeglob (`*name = …`), as written.
    pub typeglobs: Vec<String>,
    /// `Module->import(..)` (or `unimport`, `export_to_level`) is called.
    pub import_calls: bool,
    /// `@INC` is named, or `use lib` takes a computed list.
    pub dynamic_inc: bool,
    /// A string `eval`.
    pub string_eval: bool,
    /// `require` of anything but a bareword module name, or `do FILE`.
    pub dynamic_require: bool,
    /// Lexical subs (`my sub f`): name and the byte range they are visible in.
    pub lexical_subs: Vec<(String, usize, usize)>,
    /// Byte ranges of `use`, `no`, `require` and `package` statements,
    /// whose names are not sub references.
    statements: Vec<(usize, usize)>,
}

impl Facts {
    pub fn parse(source: &str) -> Self {
        let mut facts = Self::default();
        let mut parser = Parser::new();
        let tree = ProgrammingLanguage::Perl
            .tree_sitter_language()
            .ok()
            .and_then(|grammar| parser.set_language(&grammar).ok())
            .and_then(|()| parser.parse(source, None));
        let Some(tree) = tree else {
            facts.string_eval = true;
            return facts;
        };
        let root = tree.root_node();
        let mut walk = Walk { source, facts: &mut facts };
        walk.regions(root);
        walk.visit(root, false, false);
        facts
    }

    /// The package in effect at byte `pos`.
    pub fn package_at(&self, pos: usize) -> Package {
        self.regions
            .iter()
            .filter(|region| region.start <= pos && pos < region.end)
            .max_by_key(|region| region.start)
            .and_then(|region| region.package.clone())
    }

    pub fn declares(&self, package: &str) -> bool {
        self.package_statements.contains_key(package)
    }

    pub fn in_statement(&self, pos: usize) -> bool {
        self.statements.iter().any(|(start, end)| *start <= pos && pos < *end)
    }
}

/// `main` and the empty name (`::f`) are the default package.
pub(super) fn package_of(name: &str) -> Package {
    match name {
        "" | "main" => None,
        other => Some(other.to_string()),
    }
}

struct Walk<'a> {
    source: &'a str,
    facts: &'a mut Facts,
}

impl Walk<'_> {
    fn text(&self, node: Node<'_>) -> &str {
        node.utf8_text(self.source.as_bytes()).unwrap_or_default()
    }

    fn package_name(&self, statement: Node<'_>) -> Option<String> {
        statement.named_children(&mut statement.walk()).find(|child| child.kind() == "package_name").map(|name| self.text(name).to_string())
    }

    /// A `package NAME;` runs to the next one in its block (or the block's
    /// end); `package NAME { … }` is its block.
    fn regions(&mut self, node: Node<'_>) {
        let mut cursor = node.walk();
        let children: Vec<Node<'_>> = node.children(&mut cursor).collect();
        for (at, child) in children.iter().enumerate() {
            if child.kind() == "package_statement" {
                let name = self.package_name(*child);
                let block = child.named_children(&mut child.walk()).find(|part| part.kind() == "block");
                let header_end = block.map_or(child.end_byte(), |block| block.start_byte());
                self.facts.statements.push((child.start_byte(), header_end));
                if let Some(name) = &name {
                    self.facts.package_statements.entry(name.clone()).or_insert_with(|| text_span_for_node(*child));
                }
                let package = name.as_deref().and_then(package_of);
                let (start, end) = match block {
                    Some(block) => (block.start_byte(), block.end_byte()),
                    None => {
                        let next = children[at + 1..]
                            .iter()
                            .find(|later| later.kind() == "package_statement" && !later.named_children(&mut later.walk()).any(|part| part.kind() == "block"));
                        (child.start_byte(), next.map_or(node.end_byte(), |next| next.start_byte()))
                    }
                };
                self.facts.regions.push(Region { start, end, package });
            }
            self.regions(*child);
        }
    }

    fn exports(&mut self, at: usize) -> &mut Exports {
        let package = self.facts.package_at(at);
        self.facts.packages.entry(package).or_default()
    }

    fn visit(&mut self, node: Node<'_>, in_sub: bool, conditional: bool) {
        match node.kind() {
            "use_no_statement" => {
                self.facts.statements.push((node.start_byte(), node.end_byte()));
                self.use_statement(node);
                return;
            }
            "use_parent_statement" => {
                self.facts.statements.push((node.start_byte(), node.end_byte()));
                let names = node.named_children(&mut node.walk()).filter_map(|child| self.items(child)).flatten().any(|item| item == "Exporter");
                if names {
                    self.exports(node.start_byte()).exporter = true;
                }
                return;
            }
            "require_statement" => {
                self.facts.statements.push((node.start_byte(), node.end_byte()));
                if !node.named_children(&mut node.walk()).any(|child| child.kind() == "package_name") {
                    self.facts.dynamic_require = true;
                }
                return;
            }
            "function_definition" => {
                let lexical = node.children(&mut node.walk()).any(|child| child.kind() == "scope");
                if let Some(name) = node.children(&mut node.walk()).find(|child| child.kind() == "identifier")
                    && lexical
                {
                    let end = node.parent().map_or(node.end_byte(), |parent| parent.end_byte());
                    self.facts.lexical_subs.push((self.text(name).to_string(), node.start_byte(), end));
                } else if let Some(name) = node.children(&mut node.walk()).find(|child| child.kind() == "identifier") {
                    let name = self.text(name).to_string();
                    let package = self.facts.package_at(node.start_byte());
                    match name.as_str() {
                        "import" | "unimport" => self.exports(node.start_byte()).custom_import = true,
                        "AUTOLOAD" => self.exports(node.start_byte()).autoload = true,
                        _ => {}
                    }
                    self.facts.subs.push(Sub { name, package });
                }
                self.children(node, true, conditional);
                return;
            }
            "anonymous_function" => {
                self.children(node, true, conditional);
                return;
            }
            "binary_expression" => self.assignment(node, in_sub, conditional),
            "call_expression_with_spaced_args" | "call_expression_with_args_with_brackets" => self.call(node, in_sub, conditional),
            "method_invocation" => {
                let method = node.children(&mut node.walk()).skip_while(|child| child.kind() != "arrow_operator").nth(1).map(|method| self.text(method).to_string());
                if method.is_some_and(|method| matches!(method.as_str(), "import" | "unimport" | "export_to_level")) {
                    self.facts.import_calls = true;
                }
            }
            "array_variable" | "array_element_expression" | "scalar_variable" => {
                let text = self.text(node);
                if text == "@INC" || text.starts_with("$INC[") {
                    self.facts.dynamic_inc = true;
                }
            }
            "single_line_statement" => {
                self.children(node, in_sub, true);
                return;
            }
            kind if is_conditional_kind(kind) => {
                self.children(node, in_sub, true);
                return;
            }
            _ => {}
        }
        self.children(node, in_sub, conditional);
    }

    fn children(&mut self, node: Node<'_>, in_sub: bool, conditional: bool) {
        let mut cursor = node.walk();
        let children: Vec<Node<'_>> = node.children(&mut cursor).collect();
        for child in children {
            self.visit(child, in_sub, conditional);
        }
    }

    fn use_statement(&mut self, node: Node<'_>) {
        if node.child(0).is_none_or(|keyword| keyword.kind() != "use") {
            return;
        }
        let mut cursor = node.walk();
        let mut named = node.named_children(&mut cursor).filter(|child| child.kind() != "comment");
        let Some(module) = named.next().filter(|child| child.kind() == "package_name").map(|module| self.text(module).to_string()) else {
            return;
        };
        let arguments: Vec<Node<'_>> = named.filter(|child| child.kind() != "version").collect();
        let list = match arguments.as_slice() {
            [] => ImportList::Default,
            [only] => self.items(*only).map_or(ImportList::Computed, ImportList::Names),
            _ => ImportList::Computed,
        };
        match module.as_str() {
            "Exporter" => {
                if matches!(&list, ImportList::Names(names) if names.iter().any(|name| name == "import")) {
                    self.exports(node.start_byte()).exporter = true;
                }
                return;
            }
            "base" | "parent" => {
                if matches!(&list, ImportList::Names(names) if names.iter().any(|name| name == "Exporter")) {
                    self.exports(node.start_byte()).exporter = true;
                }
                return;
            }
            "lib" => {
                if list == ImportList::Computed {
                    self.facts.dynamic_inc = true;
                }
                return;
            }
            _ => {}
        }
        let package = self.facts.package_at(node.start_byte());
        self.facts.uses.push(Use { module, package, list, span: text_span_for_node(node) });
    }

    /// The names of a literal list: `qw(..)`, `("a", 'b')`, one string, or
    /// `()`. `None` when any element is not a plain string.
    fn items(&self, node: Node<'_>) -> Option<Vec<String>> {
        let mut items = Vec::new();
        self.collect_items(node, &mut items).then_some(items)
    }

    fn collect_items(&self, node: Node<'_>, items: &mut Vec<String>) -> bool {
        match node.kind() {
            "word_list_qw" => {
                let mut cursor = node.walk();
                for word in node.named_children(&mut cursor).filter(|child| child.kind() == "list_item") {
                    items.push(normalize(self.text(word)));
                }
                true
            }
            "string_single_quoted" | "string_double_quoted" => {
                if node.named_child_count() > 0 {
                    return false;
                }
                let text = self.text(node);
                items.push(normalize(text.get(1..text.len().saturating_sub(1)).unwrap_or_default()));
                true
            }
            "array" => {
                let mut cursor = node.walk();
                node.named_children(&mut cursor)
                    .filter(|child| !matches!(child.kind(), "normal_comma" | "fat_comma" | "comment"))
                    .all(|child| self.collect_items(child, items))
            }
            _ => false,
        }
    }

    fn assignment(&mut self, node: Node<'_>, in_sub: bool, conditional: bool) {
        let mut cursor = node.walk();
        let children: Vec<Node<'_>> = node.children(&mut cursor).collect();
        let Some(left) = children.first().copied() else { return };
        if !children.iter().any(|child| !child.is_named() && child.kind() == "=") {
            return;
        }
        let glob = if left.kind() == "typeglob" {
            Some(left)
        } else {
            left.named_children(&mut left.walk()).find(|child| child.kind() == "typeglob")
        };
        if let Some(glob) = glob {
            let name = self.text(glob).trim_start_matches('*').to_string();
            self.facts.typeglobs.push(name);
            return;
        }
        let Some(value) = children.iter().rev().copied().find(|child| child.is_named()) else { return };
        let variable = match left.kind() {
            "variable_declaration" => {
                let our = left.children(&mut left.walk()).any(|child| child.kind() == "scope" && self.text(child) == "our");
                if our { left.named_children(&mut left.walk()).last() } else { None }
            }
            "array_variable" | "hash_variable" => Some(left),
            _ => None,
        };
        let Some(variable) = variable else { return };
        let name = self.text(variable).trim_start_matches(['@', '%']).to_string();
        let readable = !in_sub;
        let at = node.start_byte();
        match name.as_str() {
            "EXPORT" | "EXPORT_OK" => {
                let items = if readable { self.items(value) } else { None };
                let exports = self.exports(at);
                exports.conditional |= conditional || in_sub;
                match items {
                    Some(items) if name == "EXPORT" => exports.export.extend(items),
                    Some(items) => exports.export_ok.extend(items),
                    None => exports.computed = true,
                }
            }
            "EXPORT_TAGS" => {
                let tags = if readable { self.tags(value) } else { None };
                let exports = self.exports(at);
                exports.conditional |= conditional || in_sub;
                match tags {
                    Some(tags) => exports.tags.extend(tags),
                    None => exports.computed = true,
                }
            }
            "ISA" if self.items(value).is_some_and(|items| items.iter().any(|item| item == "Exporter")) => {
                self.exports(at).exporter = true;
            }
            _ => {}
        }
    }

    /// `(name => [qw(..)], ..)`; the keys parse as barewords or strings.
    fn tags(&self, value: Node<'_>) -> Option<HashMap<String, Vec<String>>> {
        if value.kind() != "array" {
            return None;
        }
        let mut tags = HashMap::new();
        let mut key: Option<String> = None;
        let mut cursor = value.walk();
        for child in value.named_children(&mut cursor) {
            match child.kind() {
                "fat_comma" | "normal_comma" | "comment" => {}
                "call_expression_with_bareword" => key = Some(self.text(child).to_string()),
                "string_single_quoted" | "string_double_quoted" => key = Some(self.items(child)?.pop()?),
                "array_ref" => {
                    let mut items = Vec::new();
                    let mut inner = child.walk();
                    for element in child.named_children(&mut inner) {
                        if !self.collect_items(element, &mut items) {
                            return None;
                        }
                    }
                    tags.insert(key.take()?, items);
                }
                _ => return None,
            }
        }
        Some(tags)
    }

    /// `push @EXPORT_OK, ..`, `push @ISA, 'Exporter'`, and string `eval`.
    fn call(&mut self, node: Node<'_>, in_sub: bool, conditional: bool) {
        let mut cursor = node.walk();
        let children: Vec<Node<'_>> = node.named_children(&mut cursor).collect();
        let function = children.first().map(|function| self.text(*function).to_string()).unwrap_or_default();
        match function.as_str() {
            "eval" => {
                self.facts.string_eval = true;
                return;
            }
            "do" => {
                self.facts.dynamic_require = true;
                return;
            }
            _ => {}
        }
        if !matches!(function.as_str(), "push" | "unshift") {
            return;
        }
        let Some(arguments) = children.get(1) else { return };
        let mut cursor = arguments.walk();
        let parts: Vec<Node<'_>> = arguments.named_children(&mut cursor).filter(|part| !matches!(part.kind(), "normal_comma" | "comment")).collect();
        let Some((target, rest)) = parts.split_first() else { return };
        let name = self.text(*target).to_string();
        let mut items = Vec::new();
        let readable = rest.iter().all(|part| self.collect_items(*part, &mut items));
        let at = node.start_byte();
        match name.as_str() {
            "@ISA" if readable && items.iter().any(|item| item == "Exporter") => self.exports(at).exporter = true,
            "@EXPORT" | "@EXPORT_OK" => {
                let exports = self.exports(at);
                exports.conditional |= conditional || in_sub;
                if !readable || in_sub {
                    exports.computed = true;
                } else if name == "@EXPORT" {
                    exports.export.extend(items);
                } else {
                    exports.export_ok.extend(items);
                }
            }
            _ => {}
        }
    }
}

fn normalize(raw: &str) -> String {
    let trimmed = raw.trim();
    trimmed.strip_prefix('&').unwrap_or(trimmed).to_string()
}

/// Statement kinds whose body runs only under a condition or in a loop.
fn is_conditional_kind(kind: &str) -> bool {
    kind != "function_definition"
        && matches!(kind.split('_').next(), Some("if" | "unless" | "elsif" | "else" | "for" | "foreach" | "while" | "until"))
}
