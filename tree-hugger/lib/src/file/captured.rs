//! Rust facts read from one parsed file and nothing else (`CapturedRustAnalysis`).
//!
//! [`TreeFile::captured_rust_analysis`] serves callers that analyze bytes
//! captured from somewhere other than the live checkout (a Git blob, an index
//! entry): every fact is read from the parsed text, and no step consults the
//! filesystem around [`TreeFile::file`], which need not exist. Pair it with
//! [`SourceFile::from_identified_source`](crate::SourceFile::from_identified_source).

use std::collections::HashMap;

use tree_sitter::Node;

use crate::error::TreeHuggerError;
use crate::file::extract::attributes::rust_attribute;
use crate::file::extract::find_child_by_kind;
use crate::file::extract::range_for_node;
use crate::file::extract::text_span_from_code_range;
use crate::file::query::{Capability, SymbolQuery};
use crate::file::tree_file::TreeFile;
use crate::shared::{FileSymbolIndex, ProgrammingLanguage, SymbolId, TextSpan};

/// The capabilities [`TreeFile::captured_rust_analysis`] computes.
const CAPTURED_CAPABILITIES: [Capability; 5] = [
    Capability::Occurrences,
    Capability::Semantics,
    Capability::StructuredDocs,
    Capability::Reexports,
    Capability::Flags,
];

/// What one Rust file's text establishes on its own.
///
/// `index` is unfinished: qualified names are in-file, no predicate is
/// applied, and `visibility.is_test` comes from the source alone (test
/// attributes, `cfg(test)` items), never from the file-wide rules that read a
/// package layout. A caller that knows the file is test code applies that
/// itself.
#[derive(Debug, Clone)]
pub struct CapturedRustAnalysis {
    /// Declarations, containment, occurrences with their coverage, semantics,
    /// structured docs, flags and the re-export report.
    pub index: FileSymbolIndex,
    /// The capabilities `index` holds, in canonical order (the requested
    /// ones and their prerequisites).
    pub completed_capabilities: Vec<Capability>,
    /// Where the parser recovered from a syntax error, in tree order. Only
    /// locations: no message or source context is kept.
    pub syntax_errors: Vec<TextSpan>,
    /// Every body-less `mod name;`, in source order.
    pub module_declarations: Vec<RustModuleDeclaration>,
    /// Every outer attribute (`#[...]`), in source order.
    pub attribute_spans: Vec<TextSpan>,
    /// Every outer doc comment (`///`, `/** */`), in source order. Records
    /// carry no Rust `doc_span`, so this locates documentation.
    pub doc_comment_spans: Vec<TextSpan>,
    /// Every macro invocation (`name!(...)`), outermost first in source
    /// order. Nested invocations inside a token tree are not parsed.
    pub macro_invocations: Vec<RustMacroInvocation>,
    /// The whole declaration node of every record in `index`, keyed by its
    /// ID, without the outer attributes and doc comments before it.
    ///
    /// A record's `source.declaration_span` is only its name for kinds the
    /// definition query captures without a context node (`const`,
    /// `macro_rules!`, struct and union fields, enum variants); here those
    /// span their whole item, initializer, rules, type and discriminant
    /// included. Every other record's span equals its `declaration_span`.
    pub declaration_spans: HashMap<SymbolId, TextSpan>,
    /// Every comment that is not an outer doc comment (`//`, `/* */`, and
    /// inner `//!`, `/*! */`), in source order.
    pub comment_spans: Vec<TextSpan>,
    /// Every `impl` block, in source order. An `impl` is not a declaration
    /// record; its members are, contained by the self type.
    pub impl_blocks: Vec<RustImplBlock>,
}

/// One `impl` block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RustImplBlock {
    pub span: TextSpan,
    /// From `impl` (or a leading `unsafe`) to the body's opening brace,
    /// exclusive: generics, the trait, the self type and the `where` clause.
    pub header: TextSpan,
    /// `impl Trait for Type` rather than an inherent `impl Type`.
    pub trait_impl: bool,
}

/// One out-of-line module declaration (`mod name;`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RustModuleDeclaration {
    pub name: String,
    pub span: TextSpan,
    /// The inline `mod name { ... }` blocks enclosing the declaration,
    /// outermost first. An enclosing function or block is not a module and
    /// is skipped.
    pub inline_ancestry: Vec<RustInlineModule>,
    /// The declaration's own `#[path]`.
    pub path: RustPathAttribute,
    /// A `cfg` or `cfg_attr` attribute sits on the declaration or on an
    /// enclosing inline module.
    pub conditional: bool,
}

/// One inline module enclosing a [`RustModuleDeclaration`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RustInlineModule {
    pub name: String,
    /// A `#[path]` on an inline module changes the directory its
    /// out-of-line children resolve in.
    pub path: RustPathAttribute,
}

/// A module's `#[path]` attribute as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RustPathAttribute {
    Absent,
    /// `#[path = "..."]` with a plain or raw string literal and no escape
    /// sequence: the value is the literal's content.
    Literal(String),
    /// A `#[path]` whose value is not such a literal, more than one
    /// `#[path]`, or a `path` inside `cfg_attr`: the location cannot be read
    /// from the text alone.
    Unsupported,
}

/// One macro invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RustMacroInvocation {
    /// The macro's path as written, without `!` (`vec`, `std::include`).
    pub name: String,
    pub span: TextSpan,
}

impl TreeFile {
    /// The Rust facts this file's text establishes, from this one parsed
    /// tree, without reading the filesystem.
    ///
    /// Unlike [`query`](Self::query) the index is never finished, so the
    /// file-wide test rules (which look for the nearest `Cargo.toml`) and
    /// qualified-name prefixes are not applied.
    ///
    /// ## Errors
    ///
    /// Returns [`TreeHuggerError::UnsupportedLanguage`] for a file that is
    /// not Rust, and any error of the analysis passes.
    pub fn captured_rust_analysis(&self) -> Result<CapturedRustAnalysis, TreeHuggerError> {
        if self.language != ProgrammingLanguage::Rust {
            return Err(TreeHuggerError::UnsupportedLanguage { path: self.file.clone() });
        }
        let query = SymbolQuery::new().capabilities(CAPTURED_CAPABILITIES);
        let result = crate::analysis::run_query(self, &query)?;
        let syntax_errors = self
            .syntax_diagnostics()
            .iter()
            .map(|diagnostic| text_span_from_code_range(&diagnostic.range))
            .collect();
        let mut syntax = SyntaxFacts::default();
        syntax.walk(self.root_node(), self.source());
        let declaration_spans = declaration_spans(self.root_node(), &result.index);
        Ok(CapturedRustAnalysis {
            declaration_spans,
            comment_spans: syntax.comments,
            impl_blocks: syntax.impls,
            index: result.index,
            completed_capabilities: result.completed_capabilities,
            syntax_errors,
            module_declarations: syntax.modules,
            attribute_spans: syntax.attributes,
            doc_comment_spans: syntax.doc_comments,
            macro_invocations: syntax.macros,
        })
    }
}

#[derive(Default)]
struct SyntaxFacts {
    modules: Vec<RustModuleDeclaration>,
    attributes: Vec<TextSpan>,
    doc_comments: Vec<TextSpan>,
    comments: Vec<TextSpan>,
    impls: Vec<RustImplBlock>,
    macros: Vec<RustMacroInvocation>,
}

impl SyntaxFacts {
    /// One preorder pass over the tree. A macro invocation's token tree is
    /// not descended into: its contents are tokens, not items.
    fn walk(&mut self, root: Node<'_>, source: &str) {
        let mut stack = vec![root];
        while let Some(node) = stack.pop() {
            match node.kind() {
                "attribute_item" => self.attributes.push(span_of(node)),
                "line_comment" | "block_comment" => {
                    if is_outer_doc_comment(source.get(node.byte_range()).unwrap_or_default()) {
                        self.doc_comments.push(span_of(node));
                    } else {
                        self.comments.push(span_of(node));
                    }
                    continue;
                }
                "macro_invocation" => {
                    let name = node
                        .child_by_field_name("macro")
                        .and_then(|path| source.get(path.byte_range()))
                        .map(|name| name.split_whitespace().collect::<String>())
                        .unwrap_or_default();
                    self.macros.push(RustMacroInvocation { name, span: span_of(node) });
                    continue;
                }
                "impl_item" => {
                    let span = span_of(node);
                    let header = match node.child_by_field_name("body") {
                        Some(body) => TextSpan {
                            end: span_of(body).start,
                            end_byte: body.start_byte() as u32,
                            ..span.clone()
                        },
                        None => span.clone(),
                    };
                    let trait_impl = node.child_by_field_name("trait").is_some();
                    self.impls.push(RustImplBlock { span, header, trait_impl });
                }
                "mod_item" if node.child_by_field_name("body").is_none() => {
                    if let Some(declaration) = module_declaration(node, source) {
                        self.modules.push(declaration);
                    }
                }
                _ => {}
            }
            let mut cursor = node.walk();
            let children: Vec<Node<'_>> = node.children(&mut cursor).collect();
            stack.extend(children.into_iter().rev());
        }
    }
}

/// Item nodes whose name the definition query captures: the node a
/// record's whole declaration is.
const DECLARATION_KINDS: [&str; 14] = [
    "const_item",
    "static_item",
    "macro_definition",
    "field_declaration",
    "enum_variant",
    "function_item",
    "function_signature_item",
    "struct_item",
    "union_item",
    "enum_item",
    "trait_item",
    "type_item",
    "associated_type",
    "mod_item",
];

/// [`CapturedRustAnalysis::declaration_spans`]: the parent of each record's
/// name node when it is a declaration item enclosing the record's span.
/// Locals and parameters (a `let` or pattern parent) keep their span.
fn declaration_spans(root: Node<'_>, index: &FileSymbolIndex) -> HashMap<SymbolId, TextSpan> {
    index
        .symbols
        .iter()
        .map(|record| {
            let declared = &record.source.declaration_span;
            let whole = record
                .source
                .name_span
                .as_ref()
                .and_then(|name| root.descendant_for_byte_range(name.start_byte as usize, name.end_byte as usize))
                .and_then(|name| name.parent())
                .filter(|parent| DECLARATION_KINDS.contains(&parent.kind()))
                .map(span_of)
                .filter(|whole| whole.start_byte <= declared.start_byte && declared.end_byte <= whole.end_byte);
            (record.id.clone(), whole.unwrap_or_else(|| declared.clone()))
        })
        .collect()
}

/// `///` (not `////`) and `/**` (not `/***` or the empty `/**/`).
fn is_outer_doc_comment(text: &str) -> bool {
    (text.starts_with("///") && !text.starts_with("////"))
        || (text.starts_with("/**") && !text.starts_with("/***") && text != "/**/")
}

fn span_of(node: Node<'_>) -> TextSpan {
    text_span_from_code_range(&range_for_node(node))
}

fn module_declaration(node: Node<'_>, source: &str) -> Option<RustModuleDeclaration> {
    let name = source.get(node.child_by_field_name("name")?.byte_range())?.to_string();
    let own = ModuleAttributes::of(node, source);
    let mut conditional = own.conditional;
    let mut inline_ancestry = Vec::new();
    let mut current = node.parent();
    while let Some(ancestor) = current {
        if ancestor.kind() == "mod_item"
            && let Some(ancestor_name) = ancestor.child_by_field_name("name")
        {
            let attributes = ModuleAttributes::of(ancestor, source);
            conditional |= attributes.conditional;
            inline_ancestry.push(RustInlineModule {
                name: source.get(ancestor_name.byte_range()).unwrap_or_default().to_string(),
                path: attributes.path,
            });
        }
        current = ancestor.parent();
    }
    inline_ancestry.reverse();
    Some(RustModuleDeclaration {
        name,
        span: span_of(node),
        inline_ancestry,
        path: own.path,
        conditional,
    })
}

/// The outer attributes of one `mod_item` that decide where and whether it
/// is compiled.
struct ModuleAttributes {
    path: RustPathAttribute,
    conditional: bool,
}

impl ModuleAttributes {
    fn of(item: Node<'_>, source: &str) -> Self {
        let mut path = RustPathAttribute::Absent;
        let mut conditional = false;
        let mut prev = item.prev_sibling();
        while let Some(sibling) = prev {
            match sibling.kind() {
                "attribute_item" => {
                    if let Some(attribute) = find_child_by_kind(sibling, "attribute") {
                        let written = rust_attribute(attribute, source);
                        match written.name.as_str() {
                            "path" => {
                                path = match (&path, literal_path(attribute, source)) {
                                    (RustPathAttribute::Absent, Some(value)) => RustPathAttribute::Literal(value),
                                    _ => RustPathAttribute::Unsupported,
                                };
                            }
                            "cfg" => conditional = true,
                            "cfg_attr" => {
                                conditional = true;
                                let names_path = written.arguments.iter().flatten().skip(1).any(|argument| {
                                    argument == "path" || argument.starts_with("path=") || argument.starts_with("path(")
                                });
                                if names_path {
                                    path = RustPathAttribute::Unsupported;
                                }
                            }
                            _ => {}
                        }
                    }
                }
                "line_comment" | "block_comment" => {}
                _ => break,
            }
            prev = sibling.prev_sibling();
        }
        Self { path, conditional }
    }
}

/// The content of `#[path = "..."]`'s value when it is a plain or raw string
/// literal without escape sequences.
fn literal_path(attribute: Node<'_>, source: &str) -> Option<String> {
    let value = attribute.child_by_field_name("value")?;
    if !matches!(value.kind(), "string_literal" | "raw_string_literal") {
        return None;
    }
    let mut cursor = value.walk();
    let mut content = String::new();
    for child in value.named_children(&mut cursor) {
        match child.kind() {
            "string_content" => content.push_str(source.get(child.byte_range())?),
            _ => return None,
        }
    }
    Some(content)
}
