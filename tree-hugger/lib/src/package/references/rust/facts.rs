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
use crate::file::extract::attributes::{rust_attribute_node, rust_cfg_gate, rust_module_attribute, rust_outer_attribute_nodes};
pub(super) use crate::file::extract::attributes::{RustModulePath as ModulePath, rust_is_conditional as is_conditional};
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
    ExternCrate,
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

/// Receiver syntax for a dot-call candidate. Paths can also name items
/// without a receiver.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum MethodReceiver {
    Value,
    Shared,
    Mutable,
    Explicit(String),
}

/// A member declared inside an item or `impl` block.
#[derive(Debug, Clone)]
pub(super) struct Member {
    pub name: String,
    pub name_start: u32,
    pub end: u32,
    pub kind: MemberKind,
    /// A field's declared type, or a function's declared return type.
    pub type_text: Option<String>,
    pub receiver: Option<MethodReceiver>,
    pub vis: Vis,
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
    /// The original crate name in an `extern crate` declaration.
    pub extern_name: Option<String>,
    pub derives: Vec<String>,
    pub parameters: super::generics::DeclaredParameters,
    pub alias_type: Option<TypeOutline>,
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
    /// The written outer attributes, which tell same-named declarations
    /// apart across checkouts (see [`FileFacts::twin`]).
    pub attributes: String,
    /// See [`listing::conditions`](super::listing::conditions).
    pub conditions: Vec<String>,
    pub no_implicit_prelude: bool,
    pub path: ModulePath,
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
    /// `use path as _` can bring trait methods into scope without a name.
    Anonymous,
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
    pub self_type: TypeOutline,
    pub generics: super::generics::WrittenImpl,
    /// The implemented trait's path without generic arguments.
    pub trait_path: Option<Vec<String>>,
    pub start: u32,
    pub end: u32,
    pub members: Vec<Member>,
    /// Closest lexical activation gate surrounding the impl.
    pub gate: Option<(u32, u32)>,
    /// A block-local module can add a nonlocal impl through an unmodeled namespace.
    pub unmodeled_scope: bool,
}

/// The outer self-type evidence required to rule out a named owner.
#[derive(Debug, Clone)]
pub(super) enum TypeOutline {
    Path(Vec<String>),
    Indirect,
    Unknown,
}

impl TypeOutline {
    fn read(ty: Option<Node<'_>>, source: &str) -> Self {
        let Some(ty) = ty else { return Self::Unknown };
        if matches!(ty.kind(), "reference_type" | "pointer_type") {
            Self::Indirect
        } else {
            type_path(ty, source).map_or(Self::Unknown, Self::Path)
        }
    }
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
    /// A path inside a module controls the directory of its descendants.
    pub inner_path: ModulePath,
    pub inner_cfg: bool,
    /// The [conditions](super::listing::conditions) of the module's inner
    /// attributes.
    pub inner_conditions: Vec<String>,
}

/// One step of an inline module's authored route: the declared name and its
/// [twin](FileFacts::twin) discriminator.
pub(super) type InlineStep = (String, Option<(String, usize)>);

/// The facts of one source.
#[derive(Debug, Clone, Default)]
pub(super) struct FileFacts {
    /// The file root first, then inline modules in source order.
    pub modules: Vec<ModFacts>,
    pub impl_clauses: Vec<ImplClause>,
    pub block_items: Vec<BlockItem>,
    pub no_std: bool,
    /// Names written in attributes and format strings.
    pub text_uses: Vec<super::text_uses::TextUse>,
    /// Every `type Alias = Aliased;`, as (last segment of Aliased, Alias).
    pub type_aliases: Vec<(String, String)>,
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

    /// The authored route of inline module `local` from the file root: each
    /// enclosing declaration's name and [twin](Self::twin) discriminator.
    /// Unlike the index, it survives edits elsewhere in the file, so it
    /// locates the same module in another checkout of the file
    /// ([`module_by_route`](Self::module_by_route)).
    pub(super) fn inline_route(&self, local: usize) -> Vec<InlineStep> {
        let mut route = Vec::new();
        let mut at = local;
        while at != 0 {
            let Some((parent, index)) = self.modules.iter().enumerate().find_map(|(parent, module)| {
                module.mods.iter().position(|decl| decl.inline == Some(at)).map(|index| (parent, index))
            }) else {
                break;
            };
            route.push((self.modules[parent].mods[index].name.clone(), self.twin(parent, index)));
            at = parent;
        }
        route.reverse();
        route
    }

    /// The inline module at the end of `route` (see
    /// [`inline_route`](Self::inline_route)) in this source, if it has one.
    pub(super) fn module_by_route(&self, route: &[InlineStep]) -> Option<usize> {
        let mut at = 0;
        for (name, twin) in route {
            let decls = &self.modules[at].mods;
            at = (0..decls.len())
                .find(|&index| decls[index].inline.is_some() && decls[index].name == *name && self.twin(at, index) == *twin)
                .and_then(|index| decls[index].inline)?;
        }
        Some(at)
    }

    /// Which of several `mod` declarations of one name in module `module`
    /// the one at `index` is: `None` when the name is declared once there,
    /// else its written outer attributes and its position among the
    /// same-named declarations with the same attributes. It depends on that
    /// module's own declarations only, so reordering `cfg` twins or editing
    /// unrelated modules keeps each twin's value.
    pub(super) fn twin(&self, module: usize, index: usize) -> Option<(String, usize)> {
        let decls = &self.modules[module].mods;
        let decl = &decls[index];
        decls.iter().filter(|other| other.name == decl.name).nth(1)?;
        let earlier = decls[..index].iter().filter(|other| other.name == decl.name && other.attributes == decl.attributes).count();
        Some((decl.attributes.clone(), earlier))
    }
}

pub(super) fn parse(source: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser.set_language(&ProgrammingLanguage::Rust.tree_sitter_language().ok()?).ok()?;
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
pub(super) fn extract(
    tree: &Tree,
    source: &str,
    macro_scopes: Option<&mut crate::analysis::rust_macro::ArgumentScopes>,
) -> FileFacts {
    let root = tree.root_node();
    let mut facts = FileFacts::default();
    facts.modules.push(ModFacts { span: (0, source.len() as u32 + 1), ..ModFacts::default() });
    module_items(root, 0, source, &mut facts);
    body_facts(root, source, &mut facts, macro_scopes);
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
                let derives = if matches!(kind, ItemKind::Struct | ItemKind::Enum | ItemKind::Union) {
                    crate::file::extract::attributes::rust_derives(node, source)
                } else {
                    Vec::new()
                };
                let parameters = if kind.is_type() {
                    super::generics::DeclaredParameters::read(node, source)
                } else {
                    super::generics::DeclaredParameters::default()
                };
                let alias_type = (kind == ItemKind::TypeAlias)
                    .then(|| TypeOutline::read(node.child_by_field_name("type"), source));
                facts.modules[at].items.push(Item {
                    name, name_start, ns, kind, extern_name: None, derives, parameters, alias_type, vis: vis.clone(), cfg, members,
                });
            }
        };
        match node.kind() {
            "inner_attribute_item" => {
                let has = |name| crate::file::extract::attributes::rust_attribute_matches(node, source, |attribute| name == attribute);
                facts.modules[at].no_implicit_prelude |= has("no_implicit_prelude");
                facts.no_std |= at == 0 && has("no_std");
                if let Some(attribute) = rust_attribute_node(node) {
                    let (path, cfg) = rust_module_attribute(attribute, source);
                    let module = &mut facts.modules[at];
                    module.inner_path = std::mem::take(&mut module.inner_path).followed_by(path);
                    module.inner_cfg |= cfg;
                    module.inner_conditions.extend(super::listing::conditions(attribute, source));
                }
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
                        kind: ItemKind::ExternCrate,
                        extern_name: Some(name_key(crate_name).into_owned()),
                        derives: Vec::new(),
                        parameters: super::generics::DeclaredParameters::default(),
                        alias_type: None,
                        vis,
                        cfg,
                        members: Vec::new(),
                    });
                }
            }
            "mod_item" => {
                let Some((name, name_start)) = name_of(node) else { continue };
                let mut path = ModulePath::Conventional;
                let mut cfg = false;
                // The first active path takes precedence over any later paths.
                let attributes: Vec<_> = rust_outer_attribute_nodes(node).collect();
                let written = attributes.iter().map(|&attribute| text(attribute, source)).collect::<Vec<_>>().join("\n");
                let conditions = attributes.iter().rev().flat_map(|&attribute| super::listing::conditions(attribute, source)).collect();
                for attribute in attributes.into_iter().rev() {
                    let (attribute_path, conditional_item) = rust_module_attribute(attribute, source);
                    path = path.followed_by(attribute_path);
                    cfg |= conditional_item;
                }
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
                facts.modules[at].mods.push(ModDecl { name, name_start, vis, cfg, attributes: written, conditions, no_implicit_prelude, path, inline });
            }
            "use_declaration" => {
                let mut entries = Vec::new();
                use_tree(node.child_by_field_name("argument"), &[], source, &mut entries);
                for (path, kind, span) in entries {
                    facts.modules[at].uses.push(UseEntry { vis: vis.clone(), path, kind, span, cfg, block: None });
                }
            }
            "impl_item" => facts.modules[at].impls.push(impl_facts(node, source, cfg)),
            "macro_invocation" | "expression_statement" if is_item_macro(node) => facts.modules[at].has_item_macro = true,
            _ => {}
        }
    }
}

fn impl_facts(node: Node<'_>, source: &str, cfg: bool) -> ImplFacts {
    let segments = |field: &str| node.child_by_field_name(field).and_then(|path| type_path(path, source));
    ImplFacts {
        self_type: TypeOutline::read(node.child_by_field_name("type"), source),
        generics: super::generics::WrittenImpl::read(node, source),
        trait_path: segments("trait"),
        start: node.start_byte() as u32,
        end: node.end_byte() as u32,
        members: node.child_by_field_name("body").map(|body| assoc_members(body, source)).unwrap_or_default(),
        gate: cfg.then_some((node.start_byte() as u32, node.end_byte() as u32)),
        unmodeled_scope: false,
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
                end: field.end_byte() as u32,
                kind: MemberKind::Field,
                type_text: field.child_by_field_name("type").map(|ty| text(ty, source).to_string()),
                receiver: None,
                vis: visibility(field, source),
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
                end: variant.end_byte() as u32,
                kind: MemberKind::Variant,
                type_text: None,
                receiver: None,
                vis: Vis::Pub,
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
                end: item.end_byte() as u32,
                kind: MemberKind::Assoc,
                type_text: item.child_by_field_name("return_type").map(|ty| text(ty, source).to_string()),
                receiver: self_parameter(item).map(|parameter| receiver_style(parameter, source)),
                vis: visibility(item, source),
                cfg: is_conditional(item, source),
                fields: Vec::new(),
            })
        })
        .collect()
}

pub(super) fn standard_root(name: &str) -> Option<&'static str> {
    match name_key(name).as_ref() {
        "std" => Some("std"),
        "core" => Some("core"),
        "alloc" => Some("alloc"),
        _ => None,
    }
}

pub(super) fn self_parameter(function: Node<'_>) -> Option<Node<'_>> {
    let parameters = function.child_by_field_name("parameters")?;
    let mut cursor = parameters.walk();
    parameters.named_children(&mut cursor).find(|parameter| {
        parameter.kind() == "self_parameter"
            || parameter.child_by_field_name("pattern").is_some_and(|pattern| pattern.kind() == "self")
    })
}

pub(super) fn receiver_style(parameter: Node<'_>, source: &str) -> MethodReceiver {
    let reference = match parameter.child_by_field_name("type") {
        Some(ty) if text(ty, source) == "Self" => return MethodReceiver::Value,
        Some(ty) if ty.kind() == "reference_type" && ty.child_by_field_name("type").is_some_and(|inner| text(inner, source) == "Self") => ty,
        Some(ty) => return MethodReceiver::Explicit(text(ty, source).to_string()),
        None if text(parameter, source).starts_with('&') => parameter,
        None => return MethodReceiver::Value,
    };
    let mut cursor = reference.walk();
    if reference.named_children(&mut cursor).any(|part| part.kind() == "mutable_specifier") {
        MethodReceiver::Mutable
    } else {
        MethodReceiver::Shared
    }
}

/// Impl items in blocks are visible where their self type is visible.
/// Their lexical ancestors still control whether they are compiled.
fn enclosing_impl(node: Node<'_>, source: &str, module: &ModFacts) -> Option<ImplFacts> {
    let parent = node.parent()?;
    let local_module = parent.kind() == "declaration_list"
        && parent.parent().is_some_and(|owner| owner.kind() == "mod_item" && owner.start_byte() as u32 != module.span.0);
    if parent.kind() != "block" && !local_module {
        return None;
    }
    let mut implementation = impl_facts(node, source, is_conditional(node, source));
    for ancestor in std::iter::successors(Some(parent), Node::parent)
        .take_while(|ancestor| ancestor.kind() != "source_file"
            && !(ancestor.kind() == "mod_item" && ancestor.start_byte() as u32 == module.span.0))
    {
        if implementation.gate.is_none() && rust_cfg_gate(ancestor, source) {
            implementation.gate = Some((ancestor.start_byte() as u32, ancestor.end_byte() as u32));
        }
        implementation.unmodeled_scope |= ancestor.kind() == "mod_item";
    }
    Some(implementation)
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
            let path = if path.last().is_some_and(|last| last == "self") && path.len() > 1 { path[..path.len() - 1].to_vec() } else { path };
            let kind = if name == "_" { UseKind::Anonymous } else { UseKind::Named { name } };
            out.push((path, kind, text_span_for_node(node)));
        }
        "use_wildcard" => {
            let mut cursor = node.walk();
            let path = node.named_children(&mut cursor).next().map(|path| with(path_segments(path, source)))
                .unwrap_or_else(|| use_list_prefix(node, prefix));
            out.push((path, UseKind::Glob, text_span_for_node(node)));
        }
        "scoped_use_list" => {
            let path = node.child_by_field_name("path").map(|path| with(path_segments(path, source)))
                .unwrap_or_else(|| use_list_prefix(node, prefix));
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

fn use_list_prefix(node: Node<'_>, prefix: &[String]) -> Vec<String> {
    let mut cursor = node.walk();
    if node.children(&mut cursor).any(|child| child.kind() == "::") {
        return vec![String::new()];
    }
    prefix.to_vec()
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

/// Block bindings, type parameters, type aliases and names written in text.
fn body_facts(
    root: Node<'_>,
    source: &str,
    facts: &mut FileFacts,
    mut macro_scopes: Option<&mut crate::analysis::rust_macro::ArgumentScopes>,
) {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        super::text_uses::record(node, source, &mut facts.text_uses);
        if node.kind() == "type_item" {
            facts.type_aliases.extend(super::text_uses::type_alias(node, source));
        }
        if let Some(scopes) = macro_scopes.as_deref_mut() {
            match node.kind() {
                "token_tree" => scopes.record(node, source),
                "use_as_clause" => scopes.record_alias(node, source),
                _ => {}
            }
        }
        if node.kind() == "impl_item" {
            if let Some(clause) = impl_clause(node, source) {
                facts.impl_clauses.push(clause);
            }
            let at = facts.module_at(node.start_byte() as u32);
            let module = &mut facts.modules[at];
            if let Some(implementation) = enclosing_impl(node, source, module) {
                module.impls.push(implementation);
            }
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
