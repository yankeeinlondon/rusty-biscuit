//! Comparison facts: what one version of a file says about each of its
//! declarations, reduced to fingerprints that two versions can be compared
//! by without keeping either syntax tree.
//!
//! Every fact is read from the declaration nodes the definitions pass
//! extracts, so a declaration here is exactly a record of the same file, in
//! record order, with the record's kind, scope, in-file qualified name and
//! sibling ordinal. Facts are path-free: the same bytes at another path give
//! the same facts.
//!
//! A declaration's *owned* syntax is its declaration node (with a Rust
//! item's outer attributes, a Python decorator list, an ECMAScript `export`
//! or a C++ `template<…>` header) minus every item or member declared inside
//! it, their attributes and their documentation. Locals stay part of the
//! item or member that encloses them. Its fingerprints are BLAKE3 digests of
//! that syntax framed by node kind, with each leaf token's kind and text
//! length-prefixed:
//!
//! - `header`: everything outside the body, except the declaration's own
//!   name token (so a rename alone does not change it) and its attached
//!   documentation. A Rust impl member's header also folds in the enclosing
//!   impl's written trait and the rest of its header (self type, generics,
//!   `where` clause, attributes), so same-named members of `impl Display for
//!   A` and `impl Display for B` differ;
//! - `body`: a callable's body as extraction bounds it, a field's or
//!   variable's initializer, a type's member list (with the members
//!   dropped);
//! - `docs`: the attached documentation as extraction reads it, plus Rust
//!   `#[doc = …]` attributes;
//! - `text`: the raw owned text, ordinary comments and layout included, for
//!   telling a formatting-only edit from no edit.
//!
//! Ordinary comments never enter `header` or `body`, while layout that
//! changes the parse (Python indentation, an ECMAScript line break that
//! ends a statement) does, because it changes the tree. When a member is
//! dropped, the `,`/`;` separators of the list it sat in and any wrapper
//! left empty go with it, so inserting, removing, editing or reordering
//! members leaves the container's fingerprints unchanged.
//!
//! A file whose parse holds any `ERROR` or `MISSING` node has no facts
//! ([`ComparisonFacts::Unanalyzable`]): recovery can hide declarations and
//! manufacture removals. Other commands keep their ordinary recovery.

use std::collections::HashMap;
use std::ops::Range;

use serde::Serialize;
use tree_sitter::Node;

use crate::error::TreeHuggerError;
use crate::file::extract::{
    CallableBody, body_node_for_declaration, callable_body, declaration_for_context, doc_comment_nodes,
    find_child_by_kind, impl_of_member,
};
use crate::file::extract::attributes::rust_attribute;
use crate::file::parents::IndexedParent as _;
use crate::file::tree_file::{ExtractedSymbol, MetadataSelection, TreeFile};
use crate::shared::schema_v2::record_qualified_name;
use crate::shared::{ProgrammingLanguage, SymbolKind, SymbolKindV2, SymbolScope};

/// A BLAKE3 digest.
pub type Fingerprint = [u8; 32];

/// What a comparison can know about one version of a file.
///
/// Serializes (fingerprints as lowercase hex) only for inspection, such as
/// `hug cache dump`; it is never part of a serialized index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ComparisonFacts {
    /// The parse was clean.
    Analyzable(FileFacts),
    /// The comparison parse contained an ERROR or MISSING node.
    Unanalyzable {
        /// What was found, for the report.
        reason: String,
        /// The start byte of the first offending node in source order.
        byte: u32,
    },
}

/// The comparison facts of a file that parsed cleanly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileFacts {
    /// One entry per declaration the definitions pass extracts, ALL kinds and scopes, in record order.
    pub declarations: Vec<DeclarationFacts>,
    /// Significant syntax leaves outside every item/member declaration's owned ranges (imports, file-level statements), in source order.
    pub file_atoms: Vec<Atom>,
    /// BLAKE3 of the raw text outside every item/member owned range (formatting mode).
    #[serde(serialize_with = "hex")]
    pub file_text: Fingerprint,
}

/// The comparison facts of one declaration. Byte ranges are offsets into
/// the analyzed source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeclarationFacts {
    pub kind: SymbolKindV2,
    pub scope: SymbolScope,
    pub name: String,
    /// The in-file qualified name, exactly the record's (no scan-root
    /// prefix).
    pub qualified_name: String,
    /// The record's sibling ordinal among declarations of the same kind and
    /// qualified name.
    pub ordinal: u32,
    /// Rust: the enclosing impl's written trait as its significant tokens
    /// (`fmt::Display`, `From<u8>`); `None` otherwise.
    pub impl_trait: Option<String>,
    /// Rust: the fingerprint of the enclosing impl's written self type and
    /// the rest of its header besides the trait; `None` otherwise.
    #[serde(serialize_with = "optional_hex")]
    pub context: Option<Fingerprint>,
    /// The index (into `declarations`) of the nearest enclosing item or
    /// member declaration; always lower than this declaration's own.
    pub parent: Option<u32>,
    /// The whole owned declaration, preceding Rust attributes included.
    pub declaration: Range<u32>,
    pub name_span: Range<u32>,
    /// From the first to the last attached documentation node.
    pub doc_span: Option<Range<u32>>,
    #[serde(serialize_with = "hex")]
    pub header: Fingerprint,
    #[serde(serialize_with = "hex")]
    pub body: Fingerprint,
    #[serde(serialize_with = "hex")]
    pub docs: Fingerprint,
    /// The raw owned text, ordinary comments and layout included.
    #[serde(serialize_with = "hex")]
    pub text: Fingerprint,
    /// Whether the body holds a significant token beyond structural
    /// delimiters (`{}`, `()`, `[]`, `;`, `,`).
    pub body_significant: bool,
}

/// A significant syntax leaf outside every item and member.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Atom {
    /// xxHash64 of the leaf's kind and text.
    pub hash: u64,
    pub range: Range<u32>,
}

fn hex<S: serde::Serializer>(fingerprint: &Fingerprint, serializer: S) -> Result<S::Ok, S::Error> {
    let text: String = fingerprint.iter().map(|byte| format!("{byte:02x}")).collect();
    serializer.serialize_str(&text)
}

fn optional_hex<S: serde::Serializer>(fingerprint: &Option<Fingerprint>, serializer: S) -> Result<S::Ok, S::Error> {
    match fingerprint {
        Some(fingerprint) => hex(fingerprint, serializer),
        None => serializer.serialize_none(),
    }
}

/// The comparison facts of `file`, from its own run of the definitions pass
/// over every kind.
///
/// ## Errors
///
/// As the definitions pass: a query that fails to compile.
pub(crate) fn extract(file: &TreeFile) -> Result<ComparisonFacts, TreeHuggerError> {
    file.with_parent_index(|| {
        if let Some(failure) = syntax_failure(file.root_node()) {
            return Ok(failure);
        }
        let definitions = file.definitions(&MetadataSelection::ALL)?;
        Ok(from_definitions(file, &definitions.symbols))
    })
}

/// The comparison facts of `file` from `symbols`, a definitions run of
/// [`MetadataSelection::ALL`] (whose doc comments the `docs` fingerprints
/// read).
pub(crate) fn from_definitions(file: &TreeFile, symbols: &[ExtractedSymbol<'_>]) -> ComparisonFacts {
    if let Some(failure) = syntax_failure(file.root_node()) {
        return failure;
    }
    ComparisonFacts::Analyzable(build(file, symbols))
}

/// The first `ERROR` or `MISSING` node in source order, as the reason the
/// file has no facts.
fn syntax_failure(root: Node<'_>) -> Option<ComparisonFacts> {
    if !root.has_error() {
        return None;
    }
    let mut cursor = root.walk();
    loop {
        let node = cursor.node();
        if node.is_missing() {
            return Some(ComparisonFacts::Unanalyzable {
                reason: format!("a missing `{}`", node.kind()),
                byte: offset(node.start_byte()),
            });
        }
        if node.is_error() {
            return Some(ComparisonFacts::Unanalyzable {
                reason: "a syntax error".to_string(),
                byte: offset(node.start_byte()),
            });
        }
        if node.has_error() && cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                // `has_error` held but no node said why.
                return Some(ComparisonFacts::Unanalyzable {
                    reason: "a syntax error".to_string(),
                    byte: offset(root.start_byte()),
                });
            }
        }
    }
}

/// Where one declaration's syntax lies, before any fingerprint is taken.
struct Shape<'tree> {
    /// The owned syntax in source order: a Rust item's outer attributes
    /// (and comments between them), then the declaration node.
    roots: Vec<Node<'tree>>,
    owned: Range<usize>,
    name: Range<usize>,
    doc_ranges: Vec<Range<usize>>,
    body: Option<Range<usize>>,
    docs: Fingerprint,
    impl_item: Option<Node<'tree>>,
    /// An item or member, whose syntax its enclosing declarations drop.
    primary: bool,
}

fn build(file: &TreeFile, symbols: &[ExtractedSymbol<'_>]) -> FileFacts {
    let source = file.source();
    let language = file.language;
    let shapes: Vec<Shape<'_>> = symbols.iter().map(|symbol| shape(symbol, language, source)).collect();
    let parents = parents(&shapes);

    // Indexes ordered by start, outermost first, for finding what each
    // declaration contains.
    let mut order: Vec<usize> = (0..shapes.len()).collect();
    order.sort_by_key(|&index| (shapes[index].owned.start, std::cmp::Reverse(shapes[index].owned.end), index));

    let mut contexts: HashMap<usize, (Option<String>, Fingerprint)> = HashMap::new();
    let mut ordinals: HashMap<(SymbolKindV2, String), u32> = HashMap::new();
    let mut declarations = Vec::with_capacity(shapes.len());
    for (index, (symbol, shape)) in symbols.iter().zip(&shapes).enumerate() {
        let kind = SymbolKindV2::from(symbol.symbol.kind);
        let qualified_name = record_qualified_name(&symbol.symbol).to_string();
        let slot = ordinals.entry((kind, qualified_name.clone())).or_insert(0);
        let ordinal = *slot;
        *slot += 1;

        let mut excluded = shape.doc_ranges.clone();
        let first = order.partition_point(|&other| shapes[other].owned.start < shape.owned.start);
        for &other in order[first..].iter().take_while(|&&other| shapes[other].owned.start < shape.owned.end) {
            let nested = &shapes[other];
            if other != index
                && nested.primary
                && nested.owned.end <= shape.owned.end
                && nested.owned != shape.owned
            {
                excluded.push(nested.owned.clone());
                excluded.extend(nested.doc_ranges.iter().cloned());
            }
        }
        let excluded = merged(excluded);

        let mut walk = Walk::new(source, language, &excluded, shape.owned.start);
        walk.name = Some(shape.name.clone());
        walk.body = shape.body.clone();
        for root in &shape.roots {
            walk.visit(*root, Zone::Header);
        }
        let (impl_trait, context) = match shape.impl_item {
            Some(impl_item) => {
                let (written, context) = contexts
                    .entry(impl_item.id())
                    .or_insert_with(|| impl_context(impl_item, language, source))
                    .clone();
                walk.header.push(IMPL);
                frame(&mut walk.header, written.as_deref().unwrap_or_default());
                walk.header.extend_from_slice(&context);
                (written, Some(context))
            }
            None => (None, None),
        };
        let body_significant = walk.body_significant;
        let header = digest(&walk.header);
        let body = digest(&walk.body_bytes);
        let text = walk.text.finish(shape.owned.end);
        declarations.push(DeclarationFacts {
            kind,
            scope: symbol.symbol.scope,
            name: symbol.symbol.name.clone(),
            qualified_name,
            ordinal,
            impl_trait,
            context,
            parent: parents[index].map(|parent| u32::try_from(parent).unwrap_or(u32::MAX)),
            declaration: span(&shape.owned),
            name_span: span(&shape.name),
            doc_span: hull(&shape.doc_ranges).map(|range| span(&range)),
            header,
            body,
            docs: shape.docs,
            text,
            body_significant,
        });
    }

    let outside = merged(
        shapes
            .iter()
            .filter(|shape| shape.primary)
            .flat_map(|shape| std::iter::once(shape.owned.clone()).chain(shape.doc_ranges.iter().cloned()))
            .collect(),
    );
    let mut walk = Walk::new(source, language, &outside, 0);
    walk.atoms = Some(Vec::new());
    walk.visit(file.root_node(), Zone::Header);
    let file_atoms = walk.atoms.take().unwrap_or_default();
    let file_text = walk.text.finish(source.len());
    FileFacts { declarations, file_atoms, file_text }
}

fn shape<'tree>(symbol: &ExtractedSymbol<'tree>, language: ProgrammingLanguage, source: &str) -> Shape<'tree> {
    let node = owned_node(symbol, language);
    let mut roots = vec![node];
    let mut doc_ranges = Vec::new();
    let mut doc_attributes = Vec::new();
    if language == ProgrammingLanguage::Rust {
        let (attributes, docs) = rust_outer_run(node, source);
        roots = attributes;
        roots.push(node);
        for (range, value) in docs {
            doc_ranges.push(range);
            doc_attributes.push(value);
        }
    }
    let host = if symbol.anchor.id() != symbol.name.id() {
        Some(declaration_for_context(symbol.anchor))
    } else {
        (symbol.symbol.scope != SymbolScope::Local).then_some(symbol.declaration)
    };
    if let Some(host) = host {
        doc_ranges.extend(doc_comment_nodes(host, language, source).iter().map(Node::byte_range));
    }
    doc_ranges.sort_by_key(|range| (range.start, range.end));

    let mut docs = vec![DOCS];
    match &symbol.symbol.doc_comment {
        Some(doc) => {
            docs.push(1);
            frame(&mut docs, doc);
        }
        None => docs.push(0),
    }
    for value in &doc_attributes {
        frame(&mut docs, value);
    }

    // The name is always inside what the declaration owns.
    let name = symbol.name.byte_range();
    let owned = roots.first().map_or(node.start_byte(), Node::start_byte).min(name.start)..node.end_byte().max(name.end);
    Shape {
        roots,
        owned,
        name,
        doc_ranges,
        body: body_range(symbol, node, language),
        docs: digest(&docs),
        impl_item: (language == ProgrammingLanguage::Rust).then(|| impl_of_member(symbol.declaration)).flatten(),
        primary: symbol.symbol.scope != SymbolScope::Local,
    }
}

/// The node a declaration owns: the larger of its anchor and declaration
/// when one holds the other, climbed through the wrappers that belong to it
/// alone (a Python decorator list, an ECMAScript `export`, a C++ template
/// header).
fn owned_node<'tree>(symbol: &ExtractedSymbol<'tree>, language: ProgrammingLanguage) -> Node<'tree> {
    let (anchor, declaration) = (symbol.anchor, symbol.declaration);
    let mut node = if holds(declaration, anchor) { declaration } else { anchor };
    while let Some(parent) = node.indexed_parent() {
        let wraps = match (language, parent.kind()) {
            (ProgrammingLanguage::Python, "decorated_definition") => true,
            (ProgrammingLanguage::JavaScript | ProgrammingLanguage::TypeScript, "export_statement") => {
                parent.child_by_field_name("declaration").is_some_and(|child| child.id() == node.id())
            }
            (ProgrammingLanguage::Cpp, "template_declaration") => true,
            _ => false,
        };
        if !wraps {
            break;
        }
        node = parent;
    }
    node
}

fn holds(outer: Node<'_>, inner: Node<'_>) -> bool {
    outer.start_byte() <= inner.start_byte() && inner.end_byte() <= outer.end_byte()
}

/// A Rust item's outer attribute run: the siblings from its first
/// attribute up to the item (comments between them included), and the
/// `#[doc = …]` attributes among them with their values.
fn rust_outer_run<'tree>(item: Node<'tree>, source: &str) -> (Vec<Node<'tree>>, Vec<(Range<usize>, String)>) {
    let mut run = Vec::new();
    let mut kept = 0;
    let mut prev = item.prev_sibling();
    while let Some(sibling) = prev {
        match sibling.kind() {
            "attribute_item" => {
                run.push(sibling);
                kept = run.len();
            }
            "line_comment" | "block_comment" => run.push(sibling),
            _ => break,
        }
        prev = sibling.prev_sibling();
    }
    run.truncate(kept);
    run.reverse();
    let docs = run
        .iter()
        .filter(|node| node.kind() == "attribute_item")
        .filter_map(|node| {
            let attribute = rust_attribute(find_child_by_kind(*node, "attribute")?, source);
            (attribute.name == "doc").then(|| (node.byte_range(), attribute.value.unwrap_or_default()))
        })
        .collect();
    (run, docs)
}

/// The body as extraction bounds it: a callable's body ([`callable_body`]),
/// a field's or variable's initializer, a type's member list. An enum
/// variant's payload and discriminant are its header.
fn body_range(symbol: &ExtractedSymbol<'_>, owned: Node<'_>, language: ProgrammingLanguage) -> Option<Range<usize>> {
    let callable_range = |body: CallableBody<'_>| match body {
        CallableBody::Node(node) => Some(node.byte_range()),
        CallableBody::Run { first, last } => Some(first.start_byte()..last.end_byte()),
        CallableBody::EmptyAt(_) => None,
    };
    let kind = symbol.symbol.kind;
    if kind.is_function() {
        return match callable_body(symbol.declaration, language) {
            Some(body) => callable_range(body),
            // `const f = () => …`: the function is the initializer.
            None => initializer(symbol.name, owned)
                .and_then(|value| callable_body(value, language))
                .and_then(callable_range),
        };
    }
    match kind {
        SymbolKind::EnumVariant => None,
        SymbolKind::Field | SymbolKind::Property | SymbolKind::Variable | SymbolKind::Constant => {
            initializer(symbol.name, owned).map(|value| value.byte_range())
        }
        _ => body_node_for_declaration(symbol.anchor)
            .or_else(|| body_node_for_declaration(symbol.declaration))
            .map(|body| body.byte_range()),
    }
}

/// The initializer of the binding `name` declares: the nearest `value` or
/// `right` field after the name, below `owned`.
fn initializer<'tree>(name: Node<'tree>, owned: Node<'tree>) -> Option<Node<'tree>> {
    let mut current = name.indexed_parent();
    while let Some(node) = current {
        for field in ["value", "right"] {
            if let Some(value) = node.child_by_field_name(field)
                && value.start_byte() >= name.end_byte()
            {
                return Some(value);
            }
        }
        if node.id() == owned.id() {
            return None;
        }
        current = node.indexed_parent();
    }
    None
}

/// The written trait of `impl_item` and the fingerprint of the rest of its
/// header (attributes, generics, self type, `where` clause).
fn impl_context(impl_item: Node<'_>, language: ProgrammingLanguage, source: &str) -> (Option<String>, Fingerprint) {
    let trait_node = impl_item.child_by_field_name("trait");
    let written = trait_node.map(|node| {
        let mut text = String::new();
        significant_text(node, source, &mut text);
        text
    });
    let (mut roots, docs) = rust_outer_run(impl_item, source);
    roots.push(impl_item);
    let mut excluded: Vec<Range<usize>> = docs.into_iter().map(|(range, _)| range).collect();
    excluded.extend(trait_node.map(|node| node.byte_range()));
    excluded.extend(impl_item.child_by_field_name("body").map(|node| node.byte_range()));
    let excluded = merged(excluded);
    let mut walk = Walk::new(source, language, &excluded, 0);
    for root in roots {
        walk.visit(root, Zone::Header);
    }
    (written, digest(&walk.header))
}

/// The leaf texts of `node`, comments skipped, concatenated without layout.
fn significant_text(node: Node<'_>, source: &str, text: &mut String) {
    if is_comment(node) {
        return;
    }
    if node.child_count() == 0 {
        text.push_str(source.get(node.byte_range()).unwrap_or_default());
        return;
    }
    let mut cursor = node.walk();
    let children: Vec<Node<'_>> = node.children(&mut cursor).collect();
    for child in children {
        significant_text(child, source, text);
    }
}

/// For each declaration, the nearest earlier item or member whose owned
/// range strictly holds its own.
fn parents(shapes: &[Shape<'_>]) -> Vec<Option<usize>> {
    let mut order: Vec<usize> = (0..shapes.len()).collect();
    order.sort_by_key(|&index| (shapes[index].owned.start, std::cmp::Reverse(shapes[index].owned.end), index));
    let mut parents = vec![None; shapes.len()];
    let mut open: Vec<usize> = Vec::new();
    for index in order {
        let owned = &shapes[index].owned;
        while open.last().is_some_and(|&top| shapes[top].owned.end <= owned.start) {
            open.pop();
        }
        parents[index] = open.iter().rev().copied().find(|&candidate| {
            let outer = &shapes[candidate].owned;
            candidate < index && outer.start <= owned.start && owned.end <= outer.end && outer != owned
        });
        if shapes[index].primary {
            open.push(index);
        }
    }
    parents
}

/// Sorted, disjoint ranges covering `ranges`.
fn merged(mut ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    ranges.retain(|range| !range.is_empty());
    ranges.sort_by_key(|range| (range.start, range.end));
    let mut merged: Vec<Range<usize>> = Vec::with_capacity(ranges.len());
    for range in ranges {
        match merged.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => merged.push(range),
        }
    }
    merged
}

fn hull(ranges: &[Range<usize>]) -> Option<Range<usize>> {
    let start = ranges.iter().map(|range| range.start).min()?;
    let end = ranges.iter().map(|range| range.end).max()?;
    Some(start..end)
}

fn offset(byte: usize) -> u32 {
    u32::try_from(byte).unwrap_or(u32::MAX)
}

fn span(range: &Range<usize>) -> Range<u32> {
    offset(range.start)..offset(range.end)
}

fn digest(bytes: &[u8]) -> Fingerprint {
    biscuit_hash::blake3_hash_bytes(bytes)
}

// Frame tags. Every variable-length value after a tag is length-prefixed
// ([`frame`]), so no two different token streams share an encoding.
const OPEN: u8 = 1;
const CLOSE: u8 = 2;
const LEAF: u8 = 3;
const BODY: u8 = 4;
const IMPL: u8 = 5;
const DOCS: u8 = 6;
/// Stands for dropped syntax in raw text; never a byte of UTF-8.
const DROPPED: u8 = 0xFF;

fn frame(bytes: &mut Vec<u8>, text: &str) {
    bytes.extend_from_slice(&u32::try_from(text.len()).unwrap_or(u32::MAX).to_le_bytes());
    bytes.extend_from_slice(text.as_bytes());
}

fn is_comment(node: Node<'_>) -> bool {
    node.kind().contains("comment")
}

fn is_delimiter(kind: &str) -> bool {
    matches!(kind, "{" | "}" | "(" | ")" | "[" | "]" | ";" | ",")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Zone {
    Header,
    Body,
}

/// One pass over owned syntax, building the framed header and body streams
/// and the raw text together.
struct Walk<'a> {
    source: &'a str,
    language: ProgrammingLanguage,
    /// Sorted, disjoint ranges whose syntax is dropped.
    excluded: &'a [Range<usize>],
    /// Left out of the header (the text keeps it).
    name: Option<Range<usize>>,
    body: Option<Range<usize>>,
    header: Vec<u8>,
    body_bytes: Vec<u8>,
    text: Text<'a>,
    body_significant: bool,
    /// Collected for the file-level walk only.
    atoms: Option<Vec<Atom>>,
}

impl<'a> Walk<'a> {
    fn new(source: &'a str, language: ProgrammingLanguage, excluded: &'a [Range<usize>], start: usize) -> Self {
        Self {
            source,
            language,
            excluded,
            name: None,
            body: None,
            header: Vec::new(),
            body_bytes: Vec::new(),
            text: Text { source, bytes: Vec::new(), last_end: start, dropped: false },
            body_significant: false,
            atoms: None,
        }
    }

    fn is_excluded(&self, range: &Range<usize>) -> bool {
        if range.is_empty() {
            return false;
        }
        let after = self.excluded.partition_point(|excluded| excluded.start <= range.start);
        after > 0 && range.end <= self.excluded[after - 1].end
    }

    fn buffer(&mut self, zone: Zone) -> &mut Vec<u8> {
        match zone {
            Zone::Header => &mut self.header,
            Zone::Body => &mut self.body_bytes,
        }
    }

    /// ECMAScript statement terminators are left out: whether a statement
    /// ends at a `;` or a line break is already the tree's shape.
    fn is_significant(&self, kind: &str) -> bool {
        !(kind == ";" && matches!(self.language, ProgrammingLanguage::JavaScript | ProgrammingLanguage::TypeScript))
    }

    fn visit(&mut self, node: Node<'_>, mut zone: Zone) {
        let range = node.byte_range();
        if self.is_excluded(&range) {
            self.text.drop(range.end);
            return;
        }
        if is_comment(node) {
            self.text.token(range);
            return;
        }
        if zone == Zone::Header
            && !range.is_empty()
            && self.body.as_ref().is_some_and(|body| body.start <= range.start && range.end <= body.end)
        {
            zone = Zone::Body;
            self.header.push(BODY);
        }
        if zone == Zone::Header && self.name.as_ref() == Some(&range) {
            self.text.token(range);
            return;
        }
        if node.child_count() == 0 {
            if range.is_empty() {
                return;
            }
            self.text.token(range.clone());
            let kind = node.kind();
            if !self.is_significant(kind) {
                return;
            }
            let text = self.source.get(range.clone()).unwrap_or_default();
            if let Some(atoms) = &mut self.atoms {
                let mut keyed = String::with_capacity(kind.len() + text.len() + 1);
                keyed.push_str(kind);
                keyed.push('\0');
                keyed.push_str(text);
                atoms.push(Atom { hash: biscuit_hash::xx_hash(&keyed), range: span(&range) });
            }
            if zone == Zone::Body && !is_delimiter(kind) {
                self.body_significant = true;
            }
            let buffer = self.buffer(zone);
            buffer.push(LEAF);
            frame(buffer, kind);
            frame(buffer, text);
            return;
        }

        let mut cursor = node.walk();
        let children: Vec<Node<'_>> = node.children(&mut cursor).collect();
        let drops_children = children.iter().any(|child| self.is_excluded(&child.byte_range()));
        let buffer = self.buffer(zone);
        let mark = buffer.len();
        buffer.push(OPEN);
        frame(buffer, node.kind());
        let opened = buffer.len();
        for child in children {
            // The separators of a list that lost members go with them.
            if drops_children && !child.is_named() && matches!(child.kind(), "," | ";") {
                self.text.drop(child.end_byte());
                continue;
            }
            self.visit(child, zone);
        }
        let buffer = self.buffer(zone);
        if drops_children && buffer.len() == opened {
            // A wrapper that held only dropped syntax leaves no trace.
            buffer.truncate(mark);
        } else {
            buffer.push(CLOSE);
        }
    }
}

/// Raw text with each run of dropped syntax (and the layout around it)
/// replaced by one [`DROPPED`] byte.
struct Text<'a> {
    source: &'a str,
    bytes: Vec<u8>,
    last_end: usize,
    dropped: bool,
}

impl Text<'_> {
    fn token(&mut self, range: Range<usize>) {
        self.gap(range.start);
        self.bytes.extend_from_slice(self.source.as_bytes().get(range.clone()).unwrap_or_default());
        self.last_end = self.last_end.max(range.end);
    }

    fn drop(&mut self, end: usize) {
        self.dropped = true;
        self.last_end = self.last_end.max(end);
    }

    fn gap(&mut self, until: usize) {
        if self.dropped {
            self.bytes.push(DROPPED);
            self.dropped = false;
        } else if until > self.last_end {
            self.bytes.extend_from_slice(self.source.as_bytes().get(self.last_end..until).unwrap_or_default());
        }
    }

    fn finish(mut self, end: usize) -> Fingerprint {
        self.gap(end);
        digest(&self.bytes)
    }
}
