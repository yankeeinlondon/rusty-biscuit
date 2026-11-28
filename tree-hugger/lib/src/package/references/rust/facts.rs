//! Package-only Rust syntax facts of one source: its modules (the file root
//! and inline `mod x { … }` blocks), their declarations, `mod` items, `use`
//! trees, `impl` blocks and item-position macros, read once from a parse
//! and never persisted.
//!
//! Declarations are keyed by their name token's start byte, which is how the
//! resolver finds the matching record (and so its in-file qualified name)
//! in the file's index.
use std::{borrow::Cow, collections::HashMap};

use tree_sitter::{Node, Parser, Tree};

use super::super::resolver::ImplClause;
use crate::analysis::name_identity;
use crate::file::extract::classify::text_span_for_node;
use crate::file::extract::relations::terminal_name;
use crate::file::extract::rust_impl::impl_header;
use crate::shared::{ProgrammingLanguage, TextSpan};

/// Namespaces a name can occupy.
pub(super) const TYPE: u8 = 1;
pub(super) const VALUE: u8 = 2;
pub(super) const MACRO: u8 = 4;
pub(super) const ANY: u8 = TYPE | VALUE | MACRO;

/// A declared visibility.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Vis {
    Pub,
    Crate,
    Super,
    /// Private, or `pub(self)`.
    Module,
    /// `pub(in path)`.
    In(Vec<String>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ItemKind {
    Fn,
    Const,
    Static,
    Struct,
    Union,
    Enum,
    Trait,
    TypeAlias,
    Macro,
    /// `extern crate x [as y]`; `self_crate` for `extern crate self`.
    ExternCrate { self_crate: bool },
}

impl ItemKind {
    pub(super) fn is_type(self) -> bool {
        matches!(self, Self::Struct | Self::Union | Self::Enum | Self::Trait | Self::TypeAlias)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MemberKind {
    Field,
    Variant,
    /// An associated function, method, const or type.
    Assoc,
}

/// A member declared inside an item or `impl` block.
#[derive(Debug, Clone)]
pub(super) struct Member {
    pub name: String,
    pub name_start: u32,
    pub kind: MemberKind,
    /// A field's declared type, or a function's declared return type.
    pub type_text: Option<String>,
    pub cfg: bool,
    /// A struct-like variant's fields.
    pub fields: Vec<Member>,
}

/// A named item of a module.
#[derive(Debug, Clone)]
pub(super) struct Item {
    pub name: String,
    pub name_start: u32,
    pub ns: u8,
    pub kind: ItemKind,
    pub vis: Vis,
    pub cfg: bool,
    /// Fields, variants or trait items.
    pub members: Vec<Member>,
}

/// A `mod` item.
#[derive(Debug, Clone)]
pub(super) struct ModDecl {
    pub name: String,
    pub name_start: u32,
    pub vis: Vis,
    pub cfg: bool,
    pub no_implicit_prelude: bool,
    /// A literal `#[path = "…"]`.
    pub path_attr: Option<String>,
    /// A `#[cfg_attr(…, path = …)]` makes the route conditional.
    pub conditional_path: bool,
    /// The inline module's index in [`FileFacts::modules`]; `None` for
    /// `mod x;`.
    pub inline: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum UseKind {
    /// Binds `name` to the path (all namespaces the path names).
    Named { name: String },
    /// `path::*`.
    Glob,
}

/// One leaf of a `use` tree.
#[derive(Debug, Clone)]
pub(super) struct UseEntry {
    pub vis: Vis,
    /// The written path: the imported item's for a named leaf, the module's
    /// for a glob. A leading `::` is kept as an empty first segment.
    pub path: Vec<String>,
    pub kind: UseKind,
    /// The leaf as written (`parse`, `parse as p`, `*`).
    pub span: TextSpan,
    pub cfg: bool,
    /// The block a `use` inside a body is scoped to.
    pub block: Option<(u32, u32)>,
}

/// A block-local item whose identity the package resolver does not index.
#[derive(Debug, Clone)]
pub(super) struct BlockItem {
    pub scope: (u32, u32),
    pub name: String,
    pub ns: u8,
    pub cfg: bool,
}

/// An `impl` block.
#[derive(Debug, Clone)]
pub(super) struct ImplFacts {
    /// The self type's path without generic arguments; `None` for a type
    /// that is not a path.
    pub self_path: Option<Vec<String>>,
    /// The implemented trait's path without generic arguments.
    pub trait_path: Option<Vec<String>>,
    pub start: u32,
    pub members: Vec<Member>,
    pub cfg: bool,
}

/// One module of a file: the root or an inline module.
#[derive(Debug, Clone, Default)]
pub(super) struct ModFacts {
    /// The inline module names from the file root.
    pub inline: Vec<String>,
    pub span: (u32, u32),
    pub items: Vec<Item>,
    pub mods: Vec<ModDecl>,
    pub uses: Vec<UseEntry>,
    pub impls: Vec<ImplFacts>,
    /// An item-position macro invocation may declare names nothing here
    /// records.
    pub has_item_macro: bool,
    pub no_implicit_prelude: bool,
}

/// The facts of one source.
#[derive(Debug, Clone, Default)]
pub(super) struct FileFacts {
    /// The file root first, then inline modules in source order.
    pub modules: Vec<ModFacts>,
    pub impl_clauses: Vec<ImplClause>,
    pub block_items: Vec<BlockItem>,
    pub no_std: bool,
    /// A type parameter binds throughout the item that declares it.
    type_parameters: HashMap<String, Vec<(u32, u32)>>,
}

impl FileFacts {
    /// The innermost module whose span contains `byte`.
    pub(super) fn module_at(&self, byte: u32) -> usize {
        let mut best = 0;
        for (at, module) in self.modules.iter().enumerate().skip(1) {
            if module.span.0 <= byte && byte < module.span.1 && module.inline.len() >= self.modules[best].inline.len() {
                best = at;
            }
        }
        best
    }

    /// The start of the closest item that binds the name as a type parameter.
    pub(super) fn type_parameter_start(&self, byte: u32, name: &str) -> Option<u32> {
        if self.type_parameters.is_empty() {
            return None;
        }
        let key = name_key(name);
        let scopes = self.type_parameters.get(key.as_ref())?;
        let module_start = self.modules[self.module_at(byte)].span.0;
        // A nested item cannot use an outer parameter. Its unqualified name
        // still hits that binding unless an inner declaration shadows it.
        scopes.iter().filter_map(|&(start, end)| (module_start <= start && start <= byte && byte < end).then_some(start)).max()
    }

    pub(super) fn module_by_inline(&self, inline: &[String]) -> Option<&ModFacts> {
        self.modules.iter().find(|module| module.inline == inline)
    }
}

pub(super) fn parse(source: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser.set_language(&tree_sitter_rust::LANGUAGE.into()).ok()?;
    parser.parse(source, None)
}

pub(super) fn text<'s>(node: Node<'_>, source: &'s str) -> &'s str {
    node.utf8_text(source.as_bytes()).unwrap_or_default()
}

/// Rust bindings compare names without raw spelling or Unicode composition differences.
pub(super) fn name_key(written: &str) -> Cow<'_, str> {
    name_identity::key(ProgrammingLanguage::Rust, written)
}

/// The facts of `tree`, parsed from `source`.
pub(super) fn extract(tree: &Tree, source: &str) -> FileFacts {
    let root = tree.root_node();
    let mut facts = FileFacts::default();
    facts.modules.push(ModFacts { span: (0, source.len() as u32 + 1), ..ModFacts::default() });
    module_items(root, 0, source, &mut facts);
    body_facts(root, source, &mut facts);
    facts.impl_clauses.sort_unstable_by_key(|clause| clause.span.start_byte);
    facts
}

/// The direct items of the module `at` whose item list is `list`.
fn module_items(list: Node<'_>, at: usize, source: &str, facts: &mut FileFacts) {
    let mut cursor = list.walk();
    let children: Vec<Node<'_>> = list.named_children(&mut cursor).collect();
    for node in children {
        let cfg = is_conditional(node, source);
        let vis = visibility(node, source);
        let name_of = |node: Node<'_>| node.child_by_field_name("name").map(|name| (name_key(text(name, source)).into_owned(), name.start_byte() as u32));
        let push = |facts: &mut FileFacts, kind: ItemKind, ns: u8, members: Vec<Member>| {
            if let Some((name, name_start)) = name_of(node) {
                facts.modules[at].items.push(Item { name, name_start, ns, kind, vis: vis.clone(), cfg, members });
            }
        };
        match node.kind() {
            "inner_attribute_item" => {
                let has = |name| crate::file::extract::attributes::rust_attribute_matches(node, source, |attribute| name == attribute);
                facts.modules[at].no_implicit_prelude |= has("no_implicit_prelude");
                facts.no_std |= at == 0 && has("no_std");
            }
            "function_item" | "function_signature_item" => push(facts, ItemKind::Fn, VALUE, Vec::new()),
            "const_item" => push(facts, ItemKind::Const, VALUE, Vec::new()),
            "static_item" => push(facts, ItemKind::Static, VALUE, Vec::new()),
            "type_item" => push(facts, ItemKind::TypeAlias, TYPE, Vec::new()),
            "macro_definition" => push(facts, ItemKind::Macro, MACRO, Vec::new()),
            "struct_item" | "union_item" => {
                let body = node.child_by_field_name("body");
                let ns = if node.kind() == "union_item" { TYPE } else { struct_namespaces(body) };
                let kind = if node.kind() == "union_item" { ItemKind::Union } else { ItemKind::Struct };
                push(facts, kind, ns, body.map(|body| fields(body, source)).unwrap_or_default());
            }
            "enum_item" => {
                let variants = node.child_by_field_name("body").map(|body| variants(body, source)).unwrap_or_default();
                push(facts, ItemKind::Enum, TYPE, variants);
            }
            "trait_item" => {
                let members = node.child_by_field_name("body").map(|body| assoc_members(body, source)).unwrap_or_default();
                push(facts, ItemKind::Trait, TYPE, members);
            }
            "extern_crate_declaration" => {
                let crate_name = node.child_by_field_name("name").map(|name| text(name, source)).unwrap_or_default();
                let bound = node.child_by_field_name("alias").or_else(|| node.child_by_field_name("name"));
                if let Some(bound) = bound {
                    facts.modules[at].items.push(Item {
                        name: name_key(text(bound, source)).into_owned(),
                        name_start: bound.start_byte() as u32,
                        ns: TYPE,
                        kind: ItemKind::ExternCrate { self_crate: crate_name == "self" },
                        vis,
                        cfg,
                        members: Vec::new(),
                    });
                }
            }
            "mod_item" => {
                let Some((name, name_start)) = name_of(node) else { continue };
                let (path_attr, conditional_path) = path_attribute(node, source);
                let inline = node.child_by_field_name("body").map(|body| {
                    let mut child_inline = facts.modules[at].inline.clone();
                    child_inline.push(name.clone());
                    let index = facts.modules.len();
                    facts.modules.push(ModFacts {
                        inline: child_inline,
                        span: (node.start_byte() as u32, node.end_byte() as u32),
                        ..ModFacts::default()
                    });
                    module_items(body, index, source, facts);
                    index
                });
                let no_implicit_prelude = crate::file::extract::attributes::rust_has_outer_attribute(
                    node, source, |name| name == "no_implicit_prelude",
                );
                facts.modules[at].mods.push(ModDecl { name, name_start, vis, cfg, no_implicit_prelude, path_attr, conditional_path, inline });
            }
            "use_declaration" => {
                let mut entries = Vec::new();
                use_tree(node.child_by_field_name("argument"), &[], source, &mut entries);
                for (path, kind, span) in entries {
                    facts.modules[at].uses.push(UseEntry { vis: vis.clone(), path, kind, span, cfg, block: None });
                }
            }
            "impl_item" => {
                let segments = |field: &str| node.child_by_field_name(field).and_then(|path| type_path(path, source));
                facts.modules[at].impls.push(ImplFacts {
                    self_path: segments("type"),
                    trait_path: segments("trait"),
                    start: node.start_byte() as u32,
                    members: node.child_by_field_name("body").map(|body| assoc_members(body, source)).unwrap_or_default(),
                    cfg,
                });
            }
            "macro_invocation" | "expression_statement" if is_item_macro(node) => facts.modules[at].has_item_macro = true,
            _ => {}
        }
    }
}

fn is_item_macro(node: Node<'_>) -> bool {
    node.kind() == "macro_invocation" || node.named_child(0).is_some_and(|child| child.kind() == "macro_invocation")
}

fn fields(body: Node<'_>, source: &str) -> Vec<Member> {
    let mut cursor = body.walk();
    body.named_children(&mut cursor)
        .filter(|field| field.kind() == "field_declaration")
        .filter_map(|field| {
            let name = field.child_by_field_name("name")?;
            Some(Member {
                name: name_key(text(name, source)).into_owned(),
                name_start: name.start_byte() as u32,
                kind: MemberKind::Field,
                type_text: field.child_by_field_name("type").map(|ty| text(ty, source).to_string()),
                cfg: is_conditional(field, source),
                fields: Vec::new(),
            })
        })
        .collect()
}

fn variants(body: Node<'_>, source: &str) -> Vec<Member> {
    let mut cursor = body.walk();
    body.named_children(&mut cursor)
        .filter(|variant| variant.kind() == "enum_variant")
        .filter_map(|variant| {
            let name = variant.child_by_field_name("name")?;
            let fields = variant
                .child_by_field_name("body")
                .filter(|body| body.kind() == "field_declaration_list")
                .map(|body| fields(body, source))
                .unwrap_or_default();
            Some(Member {
                name: name_key(text(name, source)).into_owned(),
                name_start: name.start_byte() as u32,
                kind: MemberKind::Variant,
                type_text: None,
                cfg: is_conditional(variant, source),
                fields,
            })
        })
        .collect()
}

/// The associated items of a trait or `impl` body.
fn assoc_members(body: Node<'_>, source: &str) -> Vec<Member> {
    let mut cursor = body.walk();
    body.named_children(&mut cursor)
        .filter(|item| {
            matches!(item.kind(), "function_item" | "function_signature_item" | "const_item" | "type_item" | "associated_type")
        })
        .filter_map(|item| {
            let name = item.child_by_field_name("name")?;
            Some(Member {
                name: name_key(text(name, source)).into_owned(),
                name_start: name.start_byte() as u32,
                kind: MemberKind::Assoc,
                type_text: item.child_by_field_name("return_type").map(|ty| text(ty, source).to_string()),
                cfg: is_conditional(item, source),
                fields: Vec::new(),
            })
        })
        .collect()
}

/// Whether an attribute before `node` makes it conditional (`#[cfg]`,
/// `#[cfg_attr]`).
pub(super) fn is_conditional(node: Node<'_>, source: &str) -> bool {
    crate::file::extract::attributes::rust_has_outer_attribute(node, source, |name| matches!(name, "cfg" | "cfg_attr"))
}

/// The outer attributes written before `node`, as text.
fn attributes<'s>(node: Node<'_>, source: &'s str) -> impl Iterator<Item = &'s str> {
    let mut found = Vec::new();
    let mut previous = node.prev_sibling();
    while let Some(sibling) = previous {
        match sibling.kind() {
            "attribute_item" => found.push(text(sibling, source)),
            "line_comment" | "block_comment" => {}
            _ => break,
        }
        previous = sibling.prev_sibling();
    }
    found.into_iter()
}

/// A literal `#[path = "…"]` of a `mod` item, and whether a `cfg_attr`
/// sets one conditionally.
fn path_attribute(node: Node<'_>, source: &str) -> (Option<String>, bool) {
    let mut path = None;
    let mut conditional = false;
    for attribute in attributes(node, source) {
        let inner = attribute.trim_start_matches("#[").trim_end_matches(']').trim();
        if inner.starts_with("cfg_attr") && inner.contains("path") {
            conditional = true;
        } else if let Some(rest) = inner.strip_prefix("path") {
            let rest = rest.trim_start();
            if let Some(value) = rest.strip_prefix('=') {
                let value = value.trim();
                path = value.strip_prefix('"').and_then(|value| value.strip_suffix('"')).map(str::to_string);
                if path.is_none() {
                    conditional = true;
                }
            }
        }
    }
    (path, conditional)
}

pub(super) fn visibility(node: Node<'_>, source: &str) -> Vis {
    let mut cursor = node.walk();
    let Some(modifier) = node.named_children(&mut cursor).find(|child| child.kind() == "visibility_modifier") else {
        return Vis::Module;
    };
    let written: String = text(modifier, source).chars().filter(|c| !c.is_whitespace()).collect();
    match written.as_str() {
        "pub" => Vis::Pub,
        "pub(crate)" | "crate" => Vis::Crate,
        "pub(super)" => Vis::Super,
        "pub(self)" => Vis::Module,
        other => match other.strip_prefix("pub(in").and_then(|rest| rest.strip_suffix(')')) {
            Some(path) => Vis::In(path.split("::").map(|name| name_key(name).into_owned()).collect()),
            None => Vis::Pub,
        },
    }
}

/// The leaves of a `use` tree under `prefix`.
fn use_tree(node: Option<Node<'_>>, prefix: &[String], source: &str, out: &mut Vec<(Vec<String>, UseKind, TextSpan)>) {
    let Some(node) = node else { return };
    let with = |segments: Vec<String>| [prefix, segments.as_slice()].concat();
    match node.kind() {
        "identifier" | "crate" | "self" | "super" | "scoped_identifier" => {
            let path = with(path_segments(node, source));
            if let Some(last) = path.last().cloned() {
                // `use a::{self}` binds the list's own last segment.
                let (path, name) = if last == "self" && path.len() > 1 {
                    let path = path[..path.len() - 1].to_vec();
                    let name = path.last().cloned().unwrap_or_default();
                    (path, name)
                } else {
                    (path, last)
                };
                out.push((path, UseKind::Named { name }, text_span_for_node(node)));
            }
        }
        "use_as_clause" => {
            let path = node.child_by_field_name("path").map(|path| with(path_segments(path, source))).unwrap_or_default();
            let Some(alias) = node.child_by_field_name("alias") else { return };
            let name = name_key(text(alias, source)).into_owned();
            if name == "_" {
                return;
            }
            let path = if path.last().is_some_and(|last| last == "self") && path.len() > 1 { path[..path.len() - 1].to_vec() } else { path };
            out.push((path, UseKind::Named { name }, text_span_for_node(node)));
        }
        "use_wildcard" => {
            let mut cursor = node.walk();
            let path = node.named_children(&mut cursor).next().map(|path| with(path_segments(path, source))).unwrap_or_else(|| prefix.to_vec());
            out.push((path, UseKind::Glob, text_span_for_node(node)));
        }
        "scoped_use_list" => {
            let path = node.child_by_field_name("path").map(|path| with(path_segments(path, source))).unwrap_or_else(|| prefix.to_vec());
            use_tree(node.child_by_field_name("list"), &path, source, out);
        }
        "use_list" => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                use_tree(Some(child), prefix, source, out);
            }
        }
        _ => {}
    }
}

/// A written path's segments; a leading `::` is an empty first segment.
pub(super) fn path_segments(node: Node<'_>, source: &str) -> Vec<String> {
    match node.kind() {
        "scoped_identifier" | "scoped_type_identifier" => {
            let mut segments = match node.child_by_field_name("path") {
                Some(path) => path_segments(path, source),
                None => vec![String::new()],
            };
            if let Some(name) = node.child_by_field_name("name") {
                segments.push(name_key(text(name, source)).into_owned());
            }
            segments
        }
        "generic_type" | "generic_function" | "generic_type_with_turbofish" => node
            .child_by_field_name("type")
            .or_else(|| node.child_by_field_name("function"))
            .map(|inner| path_segments(inner, source))
            .unwrap_or_default(),
        _ => vec![name_key(text(node, source)).into_owned()],
    }
}

/// The path of a type node without generic arguments; `None` for a type
/// that is not a (possibly instantiated) path.
pub(super) fn type_path(node: Node<'_>, source: &str) -> Option<Vec<String>> {
    match node.kind() {
        "type_identifier" | "identifier" | "scoped_type_identifier" | "scoped_identifier" | "generic_type" => {
            let segments = path_segments(node, source);
            segments.iter().all(|segment| segment.is_empty() || is_identifier(segment)).then_some(segments)
        }
        _ => None,
    }
}

pub(super) fn is_identifier(text: &str) -> bool {
    let name = name_key(text);
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_alphabetic() || c == '_') && chars.all(|c| c.is_alphanumeric() || c == '_')
}

fn impl_clause(node: Node<'_>, source: &str) -> Option<ImplClause> {
    let trait_node = node.child_by_field_name("trait")?;
    let header = impl_header(node, source)?;
    if header.is_negative {
        return None;
    }
    let base = header.trait_base?;
    let trait_path = type_path(trait_node, source)?;
    let self_type = node.child_by_field_name("type").and_then(|node| {
        Some((type_path(node, source)?, text_span_for_node(terminal_name(node)?)))
    });
    Some(ImplClause { written: base.text, span: base.source_span?, trait_path, self_type })
}

fn struct_namespaces(body: Option<Node<'_>>) -> u8 {
    if body.is_some_and(|body| body.kind() == "field_declaration_list") { TYPE } else { TYPE | VALUE }
}

/// Block bindings and type parameters.
fn body_facts(root: Node<'_>, source: &str, facts: &mut FileFacts) {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.kind() == "impl_item"
            && let Some(clause) = impl_clause(node, source)
        {
            facts.impl_clauses.push(clause);
        }
        if node.kind() == "block" {
            let block = (node.start_byte() as u32, node.end_byte() as u32);
            let module = facts.module_at(block.0);
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                match child.kind() {
                    "use_declaration" => {
                        let mut entries = Vec::new();
                        use_tree(child.child_by_field_name("argument"), &[], source, &mut entries);
                        let cfg = is_conditional(child, source);
                        for (path, kind, span) in entries {
                            facts.modules[module].uses.push(UseEntry { vis: Vis::Module, path, kind, span, cfg, block: Some(block) });
                        }
                    }
                    _ => {
                        let ns = match child.kind() {
                            "function_item" | "const_item" | "static_item" => VALUE,
                            "struct_item" => struct_namespaces(child.child_by_field_name("body")),
                            "enum_item" | "union_item" | "trait_item" | "type_item" | "mod_item" | "extern_crate_declaration" => TYPE,
                            "macro_definition" => MACRO,
                            _ => continue,
                        };
                        let name = child.child_by_field_name("alias").or_else(|| child.child_by_field_name("name"));
                        if let Some(name) = name {
                            facts.block_items.push(BlockItem {
                                scope: block, name: name_key(text(name, source)).into_owned(), ns, cfg: is_conditional(child, source),
                            });
                        }
                    }
                }
            }
        }
        if node.kind() == "type_parameters"
            && let Some(owner) = node.parent()
        {
            let scope = (owner.start_byte() as u32, owner.end_byte() as u32);
            let mut cursor = node.walk();
            for parameter in node.named_children(&mut cursor).filter(|child| child.kind() == "type_parameter") {
                if let Some(name) = parameter.child_by_field_name("name") {
                    let key = name_key(text(name, source));
                    facts.type_parameters.entry(key.into_owned()).or_default().push(scope);
                }
            }
        }
        let mut cursor = node.walk();
        stack.extend(node.children(&mut cursor));
    }
}
