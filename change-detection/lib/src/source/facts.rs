//! Path-free facts projected from Tree Hugger's captured analysis of one
//! file's text. Byte ranges index that text; nothing here is serialized.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::PathBuf;

use tree_hugger::{
    CapturedRustAnalysis, Confidence as TreeConfidence, LimitReason, ProgrammingLanguage, RustPathAttribute,
    SourceFile, SymbolKindV2, SymbolRecord, SymbolScope, TextSpan, VisibilityLevel,
};

use crate::report::{Confidence, Container};
use crate::side::ModuleDecl;

/// The identity every captured Rust text is analyzed under, so facts depend
/// on content alone.
pub(super) const NEUTRAL_IDENTITY: &str = "captured.rs";

#[derive(Debug)]
pub(super) struct FileFacts {
    pub decls: Vec<Decl>,
    pub occurrences: Vec<Occ>,
    pub syntax_errors: Vec<Range<usize>>,
    pub macros: Vec<MacroUse>,
    pub modules: Vec<ModuleDecl>,
    /// Owner IDs whose reference coverage Tree Hugger limited because of
    /// indirect (trait) dispatch.
    pub dispatch_limited: HashSet<String>,
    /// Owner IDs whose reference coverage was limited by an unexpanded
    /// macro.
    pub macro_limited: HashSet<String>,
    /// Every `impl` block's header (before its body), and whether it
    /// implements a trait. An `impl` is not a declaration: a header edit is
    /// only an unassigned range.
    pub impl_headers: Vec<ImplHeader>,
}

#[derive(Debug)]
pub(super) struct ImplHeader {
    pub span: Range<usize>,
    pub trait_impl: bool,
}

/// One declaration record, located in the file's text.
#[derive(Debug)]
pub(super) struct Decl {
    /// File-local Tree Hugger symbol ID: joins occurrences to records only.
    pub id: String,
    pub kind: String,
    /// The in-file qualified name.
    pub name: String,
    /// The declared name alone.
    pub simple_name: String,
    pub containment: Vec<Container>,
    /// Containing declarations' IDs, outermost first (absent when the
    /// container is not a record of this file).
    pub container_ids: Vec<String>,
    /// Attributes, documentation and the declaration itself.
    pub span: Range<usize>,
    /// The whole declaration item (Tree Hugger's `declaration_spans`), never
    /// only its name.
    pub declaration: Range<usize>,
    pub body: Option<Range<usize>>,
    pub doc: Option<Range<usize>>,
    pub attributes: Vec<Range<usize>>,
    /// The declaration can be named outside its module (any `pub` form).
    pub visible: bool,
    /// Tree Hugger's source-derived test flag (test attribute or
    /// `cfg(test)` item).
    pub source_test: bool,
    /// A test function: a `#[test]` or `#[<path>::test]` attribute.
    pub test_function: bool,
    /// A `cfg` or `cfg_attr` attribute on the declaration itself.
    pub cfg: bool,
}

#[derive(Debug)]
pub(super) struct Occ {
    pub owner: Option<String>,
    pub owner_span: Range<usize>,
    pub target: Option<String>,
    pub target_name: String,
    pub candidates: Vec<String>,
    pub span: Range<usize>,
    pub confidence: Confidence,
}

#[derive(Debug)]
pub(super) struct MacroUse {
    /// `include!` (or a path ending in `::include`): code the analysis
    /// cannot see.
    pub include: bool,
    pub span: Range<usize>,
}

impl FileFacts {
    /// Analyze `text` under the neutral identity; `None` when Tree Hugger
    /// cannot.
    pub(super) fn analyze(text: &str) -> Option<Self> {
        #[cfg(feature = "test-fixtures")]
        crate::testing::record(crate::testing::Parser::Rust, text.as_bytes());
        let analysis = SourceFile::from_identified_source(
            PathBuf::from(NEUTRAL_IDENTITY),
            ProgrammingLanguage::Rust,
            text.to_string(),
        )
        .parse()
        .ok()?
        .captured_rust_analysis()
        .ok()?;
        Some(Self::project(&analysis, text))
    }

    fn project(analysis: &CapturedRustAnalysis, text: &str) -> Self {
        let records = &analysis.index.symbols;
        let by_id: HashMap<&str, &SymbolRecord> = records.iter().map(|record| (record.id.0.as_str(), record)).collect();
        let doc_comments: Vec<Range<usize>> = analysis.doc_comment_spans.iter().map(range).collect();
        let comments: Vec<Range<usize>> = analysis.comment_spans.iter().map(range).collect();
        let mut leading_spans: Vec<Range<usize>> =
            analysis.attribute_spans.iter().map(range).chain(doc_comments.iter().cloned()).collect();
        leading_spans.sort_by_key(|span| (span.start, span.end));
        let leading = Leading { spans: &leading_spans, doc_comments: &doc_comments, comments: &comments };

        // Parameters and function-local bindings are part of their
        // function's signature or body, not declarations of their own.
        let decls = records
            .iter()
            .filter(|record| record.kind != SymbolKindV2::Parameter && record.scope != SymbolScope::Local)
            .map(|record| {
                let declaration = analysis.declaration_spans.get(&record.id).unwrap_or(&record.source.declaration_span);
                project_record(record, range(declaration), &by_id, &leading, text)
            })
            .collect();
        let occurrences = analysis
            .index
            .occurrences
            .iter()
            .map(|occurrence| Occ {
                owner: occurrence.owner.as_ref().and_then(|owner| owner.id.as_ref()).map(|id| id.0.clone()),
                owner_span: range(&occurrence.owner_span),
                target: occurrence.target.id.as_ref().map(|id| id.0.clone()),
                target_name: occurrence.target.name.clone(),
                candidates: occurrence
                    .candidates
                    .iter()
                    .filter_map(|candidate| candidate.id.as_ref().map(|id| id.0.clone()))
                    .collect(),
                span: range(&occurrence.span),
                confidence: match occurrence.confidence {
                    TreeConfidence::Scoped => Confidence::Scoped,
                    TreeConfidence::NameOnly => Confidence::NameOnly,
                    TreeConfidence::Unresolved => Confidence::Unresolved,
                },
            })
            .collect();
        let mut dispatch_limited = HashSet::new();
        let mut macro_limited = HashSet::new();
        for coverage in &analysis.index.reference_coverage {
            let Some(owner) = coverage.owner.as_ref().and_then(|owner| owner.id.as_ref()) else { continue };
            if coverage.reasons.contains(&LimitReason::IndirectDispatch) {
                dispatch_limited.insert(owner.0.clone());
            }
            if coverage.reasons.contains(&LimitReason::UnexpandedMacro) {
                macro_limited.insert(owner.0.clone());
            }
        }
        let macros = analysis
            .macro_invocations
            .iter()
            .map(|invocation| MacroUse {
                include: invocation.name == "include" || invocation.name.ends_with("::include"),
                span: range(&invocation.span),
            })
            .collect();
        let modules = analysis
            .module_declarations
            .iter()
            .map(|module| {
                let ancestor_path = module.inline_ancestry.iter().any(|ancestor| ancestor.path != RustPathAttribute::Absent);
                ModuleDecl {
                    name: module.name.clone(),
                    inline_ancestry: module.inline_ancestry.iter().map(|ancestor| ancestor.name.clone()).collect(),
                    path_attribute: match &module.path {
                        RustPathAttribute::Literal(value) => Some(value.clone()),
                        _ => None,
                    },
                    // A `#[path]` on an enclosing inline module moves the
                    // directory this one resolves in, which a literal
                    // module walk does not model.
                    unsupported_path_attribute: module.path == RustPathAttribute::Unsupported || ancestor_path,
                    conditional: module.conditional,
                }
            })
            .collect();
        Self {
            decls,
            occurrences,
            syntax_errors: analysis.syntax_errors.iter().map(range).collect(),
            macros,
            modules,
            dispatch_limited,
            macro_limited,
            impl_headers: analysis
                .impl_blocks
                .iter()
                .map(|block| ImplHeader { span: range(&block.header), trait_impl: block.trait_impl })
                .collect(),
        }
    }
}

/// What may precede a declaration and belong to it.
struct Leading<'a> {
    /// Outer attributes and doc comments, sorted by start.
    spans: &'a [Range<usize>],
    /// The doc comments among `spans`, sorted by start.
    doc_comments: &'a [Range<usize>],
    /// Ordinary comments, sorted by start: they may sit between a
    /// declaration and its attributes without detaching them.
    comments: &'a [Range<usize>],
}

impl Leading<'_> {
    /// `gap` holds only whitespace and ordinary comments.
    fn is_blank(&self, gap: Range<usize>, text: &str) -> bool {
        let mut at = gap.start;
        let first = self.comments.partition_point(|comment| comment.end <= gap.start);
        for comment in self.comments[first..].iter().take_while(|comment| comment.start < gap.end) {
            if comment.start < at || comment.end > gap.end {
                return false;
            }
            if !text.get(at..comment.start).is_some_and(|between| between.trim().is_empty()) {
                return false;
            }
            at = comment.end;
        }
        text.get(at..gap.end).is_some_and(|rest| rest.trim().is_empty())
    }
}

fn project_record(
    record: &SymbolRecord,
    declaration: Range<usize>,
    by_id: &HashMap<&str, &SymbolRecord>,
    leading: &Leading<'_>,
    text: &str,
) -> Decl {
    let body = record.source.body_span.as_ref().map(range);

    // Outer attributes and doc comments are siblings before the declaration
    // node: extend it backwards over each one separated from it only by
    // whitespace and ordinary comments.
    let mut start = declaration.start;
    let mut attributes = Vec::new();
    let mut doc: Option<Range<usize>> = None;
    let mut next = leading.spans.partition_point(|span| span.end <= start);
    while next > 0 {
        let candidate = &leading.spans[next - 1];
        if !leading.is_blank(candidate.end..start, text) {
            break;
        }
        if leading.doc_comments.binary_search_by_key(&candidate.start, |span| span.start).is_ok() {
            doc = Some(match doc {
                Some(doc) => candidate.start..doc.end,
                None => candidate.clone(),
            });
        } else {
            attributes.push(candidate.clone());
        }
        start = candidate.start;
        next -= 1;
    }
    attributes.reverse();
    let end = declaration.end;

    let mut containment = Vec::new();
    let mut container_ids = Vec::new();
    let mut current = record.relations.container.as_ref();
    let mut guard = by_id.len() + 1;
    let mut fallback_kind = record.identity.container_kind;
    while let Some(container) = current {
        guard = guard.saturating_sub(1);
        if guard == 0 {
            break;
        }
        match container.id.as_ref().and_then(|id| by_id.get(id.0.as_str())) {
            Some(parent) => {
                containment.push(Container { kind: kind_name(parent.kind), name: parent.identity.name.clone() });
                container_ids.push(parent.id.0.clone());
                fallback_kind = parent.identity.container_kind;
                current = parent.relations.container.as_ref();
            }
            None => {
                containment.push(Container {
                    kind: fallback_kind.map_or_else(|| "unknown".to_string(), kind_name),
                    name: container.name.clone(),
                });
                break;
            }
        }
    }
    containment.reverse();
    container_ids.reverse();

    Decl {
        id: record.id.0.clone(),
        kind: kind_name(record.kind),
        name: record.identity.qualified_name.clone(),
        simple_name: record.identity.name.clone(),
        containment,
        container_ids,
        span: start..end,
        declaration,
        body,
        doc,
        attributes,
        visible: matches!(
            record.visibility.level,
            VisibilityLevel::Public | VisibilityLevel::Crate | VisibilityLevel::Package | VisibilityLevel::Protected
                | VisibilityLevel::Internal
        ),
        source_test: record.visibility.is_test,
        test_function: record
            .attributes
            .iter()
            .any(|attribute| attribute.name == "test" || attribute.name.ends_with("::test")),
        cfg: record.attributes.iter().any(|attribute| attribute.name == "cfg" || attribute.name == "cfg_attr"),
    }
}

fn range(span: &TextSpan) -> Range<usize> {
    span.start_byte as usize..span.end_byte as usize
}

/// A kind as the report spells it: `function`, `enum_variant`, ...
fn kind_name(kind: SymbolKindV2) -> String {
    let debug = format!("{kind:?}");
    let mut name = String::with_capacity(debug.len() + 2);
    for (index, character) in debug.char_indices() {
        if character.is_ascii_uppercase() {
            if index > 0 {
                name.push('_');
            }
            name.push(character.to_ascii_lowercase());
        } else {
            name.push(character);
        }
    }
    name
}
