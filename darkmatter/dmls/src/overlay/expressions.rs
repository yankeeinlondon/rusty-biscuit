//! Layer-3 interpolation overlay: request-time analysis of `{{ … }}`
//! expressions.
//!
//! Interpolation regions come from the library [`ExpressionFinder`] (which skips
//! fenced code exactly as compose does); the inner expression is parsed with the
//! Phase-8 [`parse_spanned`] so the language server sees the same AST — and the
//! same byte-offset [`ParseError`] — that `md compose` does. Nothing here reads
//! `env`, captures `ctx`, or executes anything: static value resolution is
//! frontmatter-backed only.

use darkmatter::markdown::compose::context::{
    ContextVariableDescriptor, context_variable_descriptors,
};
use darkmatter::markdown::compose::expression::{
    Availability, BinaryOp, BindingError, ExpressionError, ExpressionFinder, ExpressionFunctionDescriptor, ExpressionLintKind,
    ParseError,
    SpannedExpr, SpannedExprKind, expression_function_descriptors,
    function_descriptors as catalog_function_overloads,
    BindingView, ReservedRootDescriptor, RootMembers, ScopedType, Shape, TypeScope, branch_scope,
    identifier_prefix_start, is_whole_value_span, lint_expression,
    parse_spanned, reserved_root_descriptors, static_variable_reads, validate_expression,
};
use darkmatter::markdown::schemas::catalog::{CURRENT_ROOT, CurrentMemberOrigin, GlobalCatalog};
use simplified_schema::expression::scan::expression_region_at;
use simplified_schema::simplified::serialize_property_atom;
use simplified_schema::{Constraint, PropertyDef, TypeExpr};
use simplified_schema::{DecodedScalar, decode_scalar, decode_scalar_node};
use darkmatter::markdown::span::SourceSpan;
use serde::{Deserialize, Serialize};


use crate::overlay::event_views::StackEvent;
use crate::overlay::{FmEntry, FmScalarStyle, FmValueKind, FrontmatterAst};

/// One `{{{ … }}}` interpolation literal with a document-relative span.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Literal {
    /// Byte span of the whole `{{{ … }}}` construct (braces included).
    pub outer: SourceSpan,
    /// The literal content between `{{{` and `}}}`, preserved verbatim.
    pub content: String,
}

/// All body interpolation literals at or after `body_base` (frontmatter literals
/// are not body literals), in document order.
pub fn literals(text: &str, body_base: usize) -> Vec<Literal> {
    ExpressionFinder::new(text)
        .scan()
        .literals
        .into_iter()
        .filter(|literal| literal.start >= body_base)
        .map(|literal| Literal {
            outer: literal.start..literal.end,
            content: literal.content,
        })
        .collect()
}

/// The literal whose span contains `offset`, if any.
pub fn literal_at(text: &str, body_base: usize, offset: usize) -> Option<Literal> {
    literals(text, body_base)
        .into_iter()
        .find(|literal| literal.outer.start <= offset && offset <= literal.outer.end)
}

/// One `{{ … }}` interpolation with document-relative spans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interpolation {
    /// Byte span of the whole `{{ … }}` construct (braces included).
    pub outer: SourceSpan,
    /// Byte span of the trimmed inner expression text.
    pub inner: SourceSpan,
    /// The trimmed inner expression text.
    pub text: String,
}

/// All body interpolations at or after `body_base` (frontmatter interpolation is
/// the frontmatter provider's concern), in document order.
pub fn interpolations(text: &str, body_base: usize) -> Vec<Interpolation> {
    ExpressionFinder::new(text)
        .find_all()
        .into_iter()
        .filter(|location| location.start >= body_base)
        .map(|location| {
            let inner_start = location.start + 2;
            let inner_slice = &text[inner_start..location.end - 2];
            let leading = inner_slice.len() - inner_slice.trim_start().len();
            let trimmed_start = inner_start + leading;
            Interpolation {
                outer: location.start..location.end,
                inner: trimmed_start..trimmed_start + location.expression.len(),
                text: location.expression,
            }
        })
        .collect()
}

/// The interpolation whose inner expression span contains `offset`, if any.
pub fn interpolation_at(text: &str, body_base: usize, offset: usize) -> Option<Interpolation> {
    interpolations(text, body_base)
        .into_iter()
        .find(|interpolation| interpolation.outer.start <= offset && offset <= interpolation.outer.end)
}

// ── Frontmatter scalar projection ──────────────────────────────────────────

/// How offsets in one frontmatter scalar's analyzed text map back to authored
/// document bytes.
///
/// There is no single correct rule for every YAML scalar: flow quotes and
/// escapes must be decoded before parsing, literal blocks keep raw line breaks
/// behind a header and indentation, and folding or a tag changes the text the
/// evaluator sees. Only styles with an exact map are ever ranged precisely or
/// edited; everything else widens to the whole scalar and offers no edit.
/// Matching a decoded span to a separately scanned raw span by ordinal is never
/// used: repeated spans, escapes, and folding make "the nth span" too weak.
///
/// A multi-line value with no exact map (a folded or literal block, a plain
/// or quoted scalar continued across lines) may still carry a *cursor map*:
/// the shared multi-line decoder's map, kept only when its decoded text is
/// the parser's value. Editor requests read it through
/// [`cursor_offset`](Self::cursor_offset) and [`locate`](Self::locate) to
/// find what is under a cursor; it never makes the scalar exact, so
/// diagnostics keep the whole-scalar range and no edit encodes into it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScalarProjection {
    /// The authored value node span — the fallback range.
    scalar: SourceSpan,
    mode: ProjectionMode,
    /// The decoded-to-authored map of a [`ProjectionMode::Whole`] scalar,
    /// with document offsets; `None` when the decoder disagrees with the
    /// parser or the value is tagged.
    cursor_map: Option<DecodedScalar>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ProjectionMode {
    /// Analyzed text is the authored slice starting at `base`: an untagged
    /// single-line plain scalar.
    Plain { base: usize },
    /// Analyzed text is the authored slice starting at `base`, header and
    /// indentation included: an untagged literal block. Only individual
    /// `{{ … }}` spans are analyzed in these coordinates; YAML indentation is
    /// ordinary expression whitespace.
    Literal { base: usize },
    /// Analyzed text is the decoded value of an untagged single-line quoted
    /// scalar, mapped through `map` (raw offsets relative to `base`).
    Quoted { base: usize, double: bool, map: DecodedScalar },
    /// No exact map: folded, tagged, multi-line flow, or a decode mismatch.
    Whole,
}

impl ScalarProjection {
    /// The projection and analyzed text for a whole scalar value, such as an
    /// expression-typed schema value.
    ///
    /// Exact only for untagged, single-line plain, single-quoted, and
    /// double-quoted scalars whose decoded text equals the parser's value; a
    /// literal block is not exact here because its header precedes the value.
    /// Returns `None` for a non-scalar entry.
    pub fn for_value(entry: &FmEntry, document: &str) -> Option<(Self, String)> {
        let scalar = entry.scalar.as_ref().filter(|_| entry.kind == FmValueKind::Scalar)?;
        let whole = || {
            let cursor_map = (!entry.tagged).then(|| multi_line_map(entry, document, scalar)).flatten();
            (Self { scalar: entry.value_span.clone(), mode: ProjectionMode::Whole, cursor_map }, scalar.clone())
        };
        let Some(raw) = document.get(entry.value_span.clone()) else {
            return Some(whole());
        };
        if entry.tagged || raw.contains(['\n', '\r']) {
            return Some(whole());
        }
        let base = entry.value_span.start;
        let exact = match entry.scalar_style? {
            FmScalarStyle::Plain if raw == scalar => ProjectionMode::Plain { base },
            style @ (FmScalarStyle::SingleQuoted | FmScalarStyle::DoubleQuoted) => {
                match decode_scalar(raw).filter(|map| map.decoded() == scalar) {
                    Some(map) => ProjectionMode::Quoted {
                        base,
                        double: style == FmScalarStyle::DoubleQuoted,
                        map,
                    },
                    None => return Some(whole()),
                }
            }
            _ => return Some(whole()),
        };
        Some((Self { scalar: entry.value_span.clone(), mode: exact, cursor_map: None }, scalar.clone()))
    }

    /// The projection and analyzed text of an alias (`*name`) to a scalar:
    /// the definition's text, ranged on the alias, where the value is used.
    /// Never exact. `None` for any other entry or an unresolved alias.
    pub fn for_alias(entry: &FmEntry) -> Option<(Self, String)> {
        let target = entry.alias_target.as_ref().filter(|_| entry.kind == FmValueKind::Alias)?;
        Some((Self { scalar: entry.value_span.clone(), mode: ProjectionMode::Whole, cursor_map: None }, target.to_string()))
    }

    /// Whether ranges and edits in this scalar are exact.
    pub fn is_exact(&self) -> bool {
        self.mode != ProjectionMode::Whole
    }

    /// The authored value node span.
    pub fn scalar_span(&self) -> SourceSpan {
        self.scalar.clone()
    }

    /// Projects an analyzed-text range to authored document bytes, or `None`
    /// without an exact map.
    pub fn project(&self, range: std::ops::Range<usize>) -> Option<SourceSpan> {
        match &self.mode {
            ProjectionMode::Plain { base } | ProjectionMode::Literal { base } => {
                Some(base + range.start..base + range.end)
            }
            ProjectionMode::Quoted { base, map, .. } => {
                map.project(range).map(|raw| base + raw.start..base + raw.end)
            }
            ProjectionMode::Whole => None,
        }
    }

    /// The exact authored range, else the whole scalar.
    pub fn range(&self, range: std::ops::Range<usize>) -> SourceSpan {
        self.project(range).unwrap_or_else(|| self.scalar.clone())
    }

    /// The analyzed-text offset for a document offset inside the scalar, or
    /// `None` without an exact map.
    pub fn analyzed_offset(&self, document_offset: usize) -> Option<usize> {
        match &self.mode {
            ProjectionMode::Plain { base } | ProjectionMode::Literal { base } => {
                Some(document_offset.saturating_sub(*base))
            }
            ProjectionMode::Quoted { base, map, .. } => {
                Some(map.decoded_offset(document_offset.saturating_sub(*base)))
            }
            ProjectionMode::Whole => None,
        }
    }

    /// The analyzed-text offset for a document cursor inside the scalar: the
    /// exact map's, else the cursor map's for a cursor on the
    /// scalar's authored text. `None` when neither describes the cursor.
    ///
    /// For locating what a cursor is on only; a range to report or edit goes
    /// through [`project`](Self::project).
    pub fn cursor_offset(&self, document_offset: usize) -> Option<usize> {
        if let Some(offset) = self.analyzed_offset(document_offset) {
            return Some(offset);
        }
        let map = self.cursor_map.as_ref()?;
        let start = map.raw_offset(0)?;
        let end = map.raw_offset(map.decoded().len())?;
        (start..=end).contains(&document_offset).then(|| map.decoded_offset(document_offset))
    }

    /// The authored range of an analyzed-text range: the exact map's, else
    /// the cursor map's. `None` when neither describes it.
    ///
    /// For reading what is authored there (a cursor match, a hover's or a
    /// semantic token's range); never for an edit or a diagnostic, which
    /// keep the exact map's ranges.
    pub fn locate(&self, range: std::ops::Range<usize>) -> Option<SourceSpan> {
        self.project(range.clone()).or_else(|| self.cursor_map.as_ref()?.project(range))
    }

    /// Encodes analyzed text as an authored fragment of this scalar's style, so
    /// it can replace a projected range without changing how the rest of the
    /// scalar decodes. `None` when no safe encoding exists.
    pub fn encode_fragment(&self, text: &str) -> Option<String> {
        match &self.mode {
            ProjectionMode::Literal { .. } => Some(text.to_string()),
            ProjectionMode::Plain { .. } => {
                let unsafe_plain = text.contains(['\n', '\r', '\t', ',', '[', ']', '{', '}'])
                    || text.contains(": ")
                    || text.contains(" #")
                    || text.ends_with(':');
                (!unsafe_plain).then(|| text.to_string())
            }
            ProjectionMode::Quoted { double: false, .. } => {
                (!text.contains(['\n', '\r'])).then(|| text.replace('\'', "''"))
            }
            ProjectionMode::Quoted { double: true, .. } => {
                let mut encoded = String::with_capacity(text.len());
                for character in text.chars() {
                    match character {
                        '\\' => encoded.push_str("\\\\"),
                        '"' => encoded.push_str("\\\""),
                        '\n' => encoded.push_str("\\n"),
                        '\t' => encoded.push_str("\\t"),
                        other if other.is_control() => return None,
                        other => encoded.push(other),
                    }
                }
                Some(encoded)
            }
            ProjectionMode::Whole => None,
        }
    }

    /// Nested `{{ … }}` spans inside `text`'s quoted string literals, through
    /// Darkmatter's shared lint, projected to authored bytes. `text` is the
    /// analyzed expression starting at analyzed offset `offset`; the rewrite,
    /// when offered, replaces exactly that expression's authored range.
    pub fn nested_span_lints(
        &self,
        document: &str,
        text: &str,
        offset: usize,
    ) -> Vec<ProjectedNestedSpan> {
        let project =
            |range: std::ops::Range<usize>| self.project(offset + range.start..offset + range.end);
        lint_expression(text)
            .into_iter()
            .map(|lint| {
                let ExpressionLintKind::NestedSpanInStringLiteral { literal, nested } = lint.kind;
                let literal_is_single_line = project(literal)
                    .and_then(|span| document.get(span))
                    .is_some_and(|authored| !authored.contains(['\n', '\r']));
                let replacement = lint
                    .suggestion
                    .filter(|_| literal_is_single_line)
                    .and_then(|suggestion| {
                        Some((project(0..text.len())?, self.encode_fragment(&suggestion)?))
                    });
                ProjectedNestedSpan {
                    range: project(lint.span).unwrap_or_else(|| self.scalar.clone()),
                    nested,
                    replacement,
                }
            })
            .collect()
    }
}

/// One `{{ … }}` span inside a string-valued frontmatter scalar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrontmatterInterpolation<'a> {
    /// The scalar entry holding the span.
    pub entry: &'a FmEntry,
    /// The entry's arena index, for O(depth) [`FrontmatterAst::path_at`].
    pub index: usize,
    /// The trimmed expression text the analysis parses.
    pub text: String,
    /// Whether the span is the scalar's entire (trimmed) decoded value — the
    /// syntax shape an owner may evaluate as a whole value. Whether that owner
    /// is single-pass is the caller's decision.
    pub whole_value: bool,
    /// Outer `{{ … }}` range in analyzed-text coordinates.
    outer: std::ops::Range<usize>,
    /// Trimmed inner expression range in analyzed-text coordinates.
    inner: std::ops::Range<usize>,
    projection: ScalarProjection,
}

/// A nested-span lint projected into authored document coordinates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectedNestedSpan {
    /// The nested `{{ … }}` range, or the whole scalar without an exact map.
    pub range: SourceSpan,
    /// The nested span's trimmed expression text.
    pub nested: String,
    /// The whole-expression rewrite as a YAML-style-encoded replacement for the
    /// linted expression's authored range (for an interpolation, its
    /// [`FrontmatterInterpolation::inner_span`]). `None` when the lint has no
    /// suggestion, the scalar has no exact map, the flagged literal's authored
    /// slice spans a line break, or no safe encoding exists.
    pub replacement: Option<(SourceSpan, String)>,
}

impl FrontmatterInterpolation<'_> {
    /// The projection this span's ranges go through.
    pub fn projection(&self) -> &ScalarProjection {
        &self.projection
    }

    /// The authored `{{ … }}` range, else the whole scalar.
    pub fn outer_span(&self) -> SourceSpan {
        self.projection.range(self.outer.clone())
    }

    /// Where [`text`](Self::text) starts in the scalar's analyzed text.
    pub fn analyzed_start(&self) -> usize {
        self.inner.start
    }

    /// The authored `{{ … }}` range through [`ScalarProjection::locate`],
    /// which a multi-line scalar's cursor map also answers: for matching a
    /// cursor and for a hover's range, never an edit.
    pub fn located_outer(&self) -> Option<SourceSpan> {
        self.projection.locate(self.outer.clone())
    }

    /// The offset into [`text`](Self::text) of a document cursor inside this
    /// span's located `{{ … }}`; `None` when the cursor is elsewhere, before
    /// the expression's text, or in a scalar neither map describes.
    pub fn cursor_offset(&self, document_offset: usize) -> Option<usize> {
        if !self.located_outer()?.contains(&document_offset) {
            return None;
        }
        let offset = self.projection.cursor_offset(document_offset)?.checked_sub(self.inner.start)?;
        (offset <= self.text.len()).then_some(offset)
    }

    /// The authored range of a range of [`text`](Self::text) through
    /// [`ScalarProjection::locate`]; never an edit.
    pub fn locate(&self, range: std::ops::Range<usize>) -> Option<SourceSpan> {
        self.projection.locate(self.inner.start + range.start..self.inner.start + range.end)
    }

    /// The exact authored range of the trimmed inner expression.
    pub fn inner_span(&self) -> Option<SourceSpan> {
        self.projection.project(self.inner.clone())
    }

    /// Projects a range of [`text`](Self::text) to authored bytes, or `None`
    /// without an exact map.
    pub fn project(&self, range: std::ops::Range<usize>) -> Option<SourceSpan> {
        self.projection
            .project(self.inner.start + range.start..self.inner.start + range.end)
    }

    /// Nested `{{ … }}` spans inside this expression's quoted string literals,
    /// through Darkmatter's shared lint, projected to authored bytes.
    pub fn nested_span_lints(&self, document: &str) -> Vec<ProjectedNestedSpan> {
        self.projection.nested_span_lints(document, &self.text, self.inner.start)
    }
}

/// Every `{{ … }}` span inside a string-valued frontmatter scalar, at any depth
/// (sequence items included), in document order.
///
/// Passive: scanning and projection only, with no composition, shell, or I/O.
/// Aliases are not scalar entries and contribute nothing at the alias site.
pub fn frontmatter_interpolations<'a>(
    document: &str,
    ast: &'a FrontmatterAst,
) -> Vec<FrontmatterInterpolation<'a>> {
    let mut out = Vec::new();
    for (index, entry) in ast.entries().iter().enumerate() {
        out.extend(scalar_interpolations(document, entry, index));
    }
    out
}

/// The `{{ … }}` spans inside the one scalar entry `entry` (arena `index`), in
/// order: the per-scalar step of [`frontmatter_interpolations`], for a caller
/// that needs one scalar without scanning the document. Empty for a
/// non-scalar entry.
pub fn scalar_interpolations<'a>(
    document: &str,
    entry: &'a FmEntry,
    index: usize,
) -> Vec<FrontmatterInterpolation<'a>> {
    let Some(scalar) = entry.scalar.as_deref().filter(|_| entry.kind == FmValueKind::Scalar) else {
        return Vec::new();
    };
    if !scalar.contains("{{") {
        return Vec::new();
    }
    let whole_value = is_whole_value_span(scalar);
    let Some((projection, analyzed, scan_from)) = interpolation_text(entry, document) else {
        return Vec::new();
    };
    ExpressionFinder::find_all_plain(&analyzed[scan_from..])
        .into_iter()
        .map(|location| {
            let start = scan_from + location.start;
            let end = scan_from + location.end;
            let inner_slice = &analyzed[start + 2..end - 2];
            let leading = inner_slice.len() - inner_slice.trim_start().len();
            let inner_start = start + 2 + leading;
            FrontmatterInterpolation {
                entry,
                index,
                inner: inner_start..inner_start + location.expression.len(),
                text: location.expression,
                whole_value,
                outer: start..end,
                projection: projection.clone(),
            }
        })
        .collect()
}

/// The text a string scalar's `{{ … }}` spans are read in, its projection to
/// authored bytes, and the analyzed offset where spans may begin (past a
/// literal block's header line, which may carry a comment). `None` for a
/// non-scalar entry.
pub fn interpolation_text(entry: &FmEntry, document: &str) -> Option<(ScalarProjection, String, usize)> {
    match (entry.scalar_style, entry.tagged, document.get(entry.value_span.clone())) {
        (Some(FmScalarStyle::Literal), false, Some(raw)) if entry.kind == FmValueKind::Scalar => {
            let body = raw.find('\n').map_or(raw.len(), |newline| newline + 1);
            let projection = ScalarProjection {
                scalar: entry.value_span.clone(),
                mode: ProjectionMode::Literal { base: entry.value_span.start },
                cursor_map: None,
            };
            Some((projection, raw.to_string(), body))
        }
        _ => ScalarProjection::for_value(entry, document).map(|(projection, analyzed)| (projection, analyzed, 0)),
    }
}

/// The shared multi-line decoder's map of `entry`'s value (document
/// offsets), when its decoded text is `scalar`, the parser's value: folded
/// and literal blocks, and plain or quoted scalars continued across lines.
/// `None` on any disagreement, so the map never describes other text.
fn multi_line_map(entry: &FmEntry, document: &str, scalar: &str) -> Option<DecodedScalar> {
    let start = entry.value_span.start;
    let line_start = document.get(..start)?.rfind('\n').map_or(0, |at| at + 1);
    // The column of the block collection holding the value: its key, or the
    // `-` of its sequence entry.
    let parent_indent = match &entry.key_span {
        Some(key) => key.start.checked_sub(line_start)?,
        None => document[line_start..start].rfind('-').unwrap_or(0),
    };
    let (map, _) = decode_scalar_node(document, start, parent_indent)?;
    (map.decoded() == scalar).then_some(map)
}

/// Parses an expression, span-carrying, with the one grammar every surface
/// shares: `{{ }}` interpolation, `::block when=`, lifecycle conditions, and
/// Expression-typed frontmatter values (the `expression` schema format
/// validates with the same parser, so a value the schema accepts is never
/// diagnosed as malformed here).
///
/// ## Errors
///
/// Returns the [`ParseError`] (with a byte-offset `position` into the
/// expression text) exactly as the compose parser would.
pub fn parse(expression: &str) -> Result<SpannedExpr, ParseError> {
    parse_spanned(expression)
}

/// The leading identifier of an expression — a bare `Variable` name, or the
/// root of a member-access / index / function chain. Used to classify an
/// expression and to navigate a bare variable to its frontmatter key.
pub fn root_identifier(expr: &SpannedExpr) -> Option<String> {
    match &expr.kind {
        SpannedExprKind::Variable(name) => Some(name.clone()),
        SpannedExprKind::MemberAccess { base, .. } | SpannedExprKind::Index { base, .. } => {
            root_identifier(base)
        }
        _ => None,
    }
}

/// The name of the deepest [`SpannedExprKind::FunctionCall`] whose
/// function-name identifier contains `offset` (a byte offset into `source`),
/// if any.
///
/// Only a cursor on the function-name identifier itself resolves; an offset on
/// an argument, parenthesis, or comma does not, so the caller's ctx/frontmatter
/// hover can take over for the inner expression. Nested calls like
/// `as_csv(length(x))` answer for the inner call only when the cursor sits on
/// the inner name.
///
/// `source` is the expression text the spans index into; the
/// `source.get(name_span) == name` check filters out synthetic `and`/`or`
/// calls lowered from `&&`/`||` operators, whose call span begins at the left
/// operand rather than at a name token.
pub fn function_call_at<'a>(
    expr: &'a SpannedExpr,
    source: &str,
    offset: usize,
) -> Option<&'a str> {
    if offset < expr.span.start || offset > expr.span.end {
        return None;
    }
    let children: Vec<&SpannedExpr> = match &expr.kind {
        SpannedExprKind::UnaryNot(inner)
        | SpannedExprKind::UnaryMinus(inner)
        | SpannedExprKind::Paren(inner) => vec![inner],
        SpannedExprKind::Binary { left, right, .. }
        | SpannedExprKind::Comparison { left, right, .. } => vec![left, right],
        SpannedExprKind::Index { base, index } => vec![base, index],
        SpannedExprKind::MemberAccess { base, .. } => vec![base],
        SpannedExprKind::LogicalOr { left, right } => vec![left, right],
        SpannedExprKind::Ternary {
            condition,
            then_branch,
            else_branch,
        } => vec![condition, then_branch, else_branch],
        SpannedExprKind::ArrayLiteral(items) => items.iter().collect(),
        SpannedExprKind::ObjectLiteral(entries) => {
            entries.iter().map(|entry| entry.value()).collect()
        }
        SpannedExprKind::FunctionCall { args, .. } => args.iter().collect(),
        SpannedExprKind::CallbackCall { args, .. } => args.iter().map(|arg| arg.expression()).collect(),
        _ => Vec::new(),
    };
    for child in children {
        if let Some(name) = function_call_at(child, source, offset) {
            return Some(name);
        }
    }
    match &expr.kind {
        SpannedExprKind::FunctionCall { name, .. } | SpannedExprKind::CallbackCall { name, .. } => {
            let name_span = expr.span.start..expr.span.start + name.len();
            // Exclusive end so a cursor on `(` does not match; the source-text
            // check rejects synthetic `and`/`or` calls whose span starts at the
            // left operand, not at a name token.
            if offset >= name_span.start
                && offset < name_span.end
                && source.get(name_span) == Some(name.as_str())
            {
                Some(name)
            } else {
                None
            }
        }
        _ => None,
    }
}

/// The deepest sub-expression whose span contains `offset` (a byte offset into
/// the expression text), if any.
///
/// Used by the interpolation hover to find which sub-expression (e.g. a
/// `ctx.packages` argument inside `as_csv(ctx.packages)`) is under the cursor,
/// so the ctx/frontmatter hover path can serve it after
/// [`function_call_at`] declines on a non-name offset.
pub fn expression_at(expr: &SpannedExpr, offset: usize) -> Option<&SpannedExpr> {
    if offset < expr.span.start || offset > expr.span.end {
        return None;
    }
    let children: Vec<&SpannedExpr> = match &expr.kind {
        SpannedExprKind::UnaryNot(inner)
        | SpannedExprKind::UnaryMinus(inner)
        | SpannedExprKind::Paren(inner) => vec![inner],
        SpannedExprKind::Binary { left, right, .. }
        | SpannedExprKind::Comparison { left, right, .. } => vec![left, right],
        SpannedExprKind::Index { base, index } => vec![base, index],
        SpannedExprKind::MemberAccess { base, .. } => vec![base],
        SpannedExprKind::LogicalOr { left, right } => vec![left, right],
        SpannedExprKind::Ternary {
            condition,
            then_branch,
            else_branch,
        } => vec![condition, then_branch, else_branch],
        SpannedExprKind::ArrayLiteral(items) => items.iter().collect(),
        SpannedExprKind::ObjectLiteral(entries) => {
            entries.iter().map(|entry| entry.value()).collect()
        }
        SpannedExprKind::FunctionCall { args, .. } => args.iter().collect(),
        SpannedExprKind::CallbackCall { args, .. } => args.iter().map(|arg| arg.expression()).collect(),
        _ => Vec::new(),
    };
    for child in children {
        if let Some(found) = expression_at(child, offset) {
            return Some(found);
        }
    }
    Some(expr)
}

/// The completion partial being typed inside an open `{{` at `offset`, and the
/// document offset where it begins. `None` when the cursor is not inside an
/// interpolation.
pub fn completion_partial(text: &str, offset: usize) -> Option<(usize, &str)> {
    let body_start = expression_body_start(text, offset)?;
    let token_start = identifier_prefix_start(&text[..offset]).max(body_start);
    Some((token_start, &text[token_start..offset]))
}

/// The offset just past the `{{` of the complete or still-open expression
/// holding `offset`, under the shared scanner's string, brace, literal, and
/// escape rules, so a `}}` or `{{` inside a quoted string neither closes nor
/// opens a region. `None` outside every expression.
pub fn expression_body_start(text: &str, offset: usize) -> Option<usize> {
    expression_region_at(text, offset, &[]).map(|region| region.start + 2)
}

/// All context-variable descriptors, in catalog display order.
///
/// The descriptor-returning access surface for `ctx.*` completion and hover:
/// it preserves the full [`ContextVariableDescriptor`] — name, rendered
/// `display_type`, ownership flags, and description — instead of the lossy
/// `(name, description)` projection it replaces.
pub fn context_descriptors() -> &'static [ContextVariableDescriptor] {
    context_variable_descriptors()
}

/// The eager reserved root whose members are the context variables (`ctx`),
/// taken from Darkmatter's [`reserved_root_descriptors`] so DMLS keeps no root
/// name of its own.
pub fn context_root() -> &'static ReservedRootDescriptor {
    eager_root(RootMembers::ContextVariables)
}

/// The reserved root whose members are the document's frontmatter (`fm`),
/// from Darkmatter's catalog.
pub fn document_root() -> &'static ReservedRootDescriptor {
    eager_root(RootMembers::DocumentFrontmatter)
}

fn eager_root(members: RootMembers) -> &'static ReservedRootDescriptor {
    reserved_root_descriptors()
        .iter()
        .find(|root| root.members == members && root.mirrors.is_none())
        .expect("Darkmatter catalogs exactly one eager root per member set")
}

/// The context-variable descriptor whose bare tail name is `name` (e.g.
/// `"today"`, `"packages"`), if any. The lookup is exact and case-sensitive.
pub fn ctx_descriptor(name: &str) -> Option<&'static ContextVariableDescriptor> {
    context_variable_descriptors()
        .iter()
        .find(|descriptor| descriptor.name == name)
}

/// All expression-function descriptors, in catalog display order.
///
/// The descriptor-returning access surface for function completion and hover:
/// each [`ExpressionFunctionDescriptor`] carries the untyped `signature`, the
/// typed [`ExpressionFunctionDescriptor::typed_signature`], and the description.
pub fn function_descriptors() -> &'static [ExpressionFunctionDescriptor] {
    expression_function_descriptors()
}

/// Every overload of the function `name` names, resolved by Darkmatter the way
/// dispatch resolves it: case-insensitive, by canonical name or registered
/// alias (`isString` finds `is_string`). Empty for an unknown name.
pub fn function_overloads(name: &str) -> &'static [ExpressionFunctionDescriptor] {
    catalog_function_overloads(name)
}

/// The first overload of the function `name` names (see
/// [`function_overloads`]), if any.
pub fn function_descriptor(name: &str) -> Option<&'static ExpressionFunctionDescriptor> {
    function_overloads(name).first()
}

/// Whether `name` (a `ctx.NAME` tail) is a known context variable.
///
/// Thin wrapper over [`ctx_descriptor`]; new work that needs any other datum
/// (type, description) must take the descriptor directly.
pub fn is_ctx_name(name: &str) -> bool {
    ctx_descriptor(name).is_some()
}

/// The description of a function by its bare name (`length`, `relative`, …).
///
/// Thin wrapper over [`function_descriptor`]; new work that needs the typed
/// signature must take the descriptor directly.
pub fn function_description(name: &str) -> Option<&'static str> {
    function_descriptor(name).map(|descriptor| &*descriptor.description)
}

/// Renders the shared catalog-backed Markdown block for a `ctx.*` hover.
///
/// This is the single authority for that block: both the interpolation hover
/// ([`crate::providers::dsl`]) and the frontmatter `ctx.*` hover
/// ([`crate::providers::frontmatter`]) render it, so the two surfaces can never
/// drift. It carries the qualified name (`ctx.<name>`), the rendered
/// `display_type`, the read-only/Darkmatter-owned ownership note, and the
/// description — but not any surface-specific trailer (the interpolation
/// compose-time note is appended by its caller).
pub fn format_ctx_hover_block(descriptor: &ContextVariableDescriptor) -> String {
    format!(
        "**`ctx.{}`** ({}) — read-only, Darkmatter-owned\n\n{}",
        descriptor.name, descriptor.display_type, descriptor.description
    )
}

/// Renders the shared catalog-backed Markdown block for a function-call hover.
///
/// Carries the typed signature (e.g. `as_csv(list: any[]) -> string | error`)
/// and the description. Used by the D5 function-call hover and available as the
/// D4 completion documentation source.
///
/// The provider-query functions additionally carry
/// [`query_vocabulary_block`]'s inline vocabulary, so hover answers the
/// authoring question without navigation — including in a workspace where the
/// linked topic doc does not ship. Completion documentation deliberately keeps
/// only the (response-boundary–resolved) link: a completion popup is a
/// one-line surface, not a reference table.
pub fn format_function_block(descriptor: &ExpressionFunctionDescriptor) -> String {
    format_function_overloads_block(std::slice::from_ref(descriptor))
}

/// [`format_function_block`] for every overload of one function: each
/// overload's typed signature and description, in catalog order, then the
/// query vocabulary once. One overload renders exactly as
/// [`format_function_block`].
pub fn format_function_overloads_block(overloads: &[ExpressionFunctionDescriptor]) -> String {
    let mut block = overloads
        .iter()
        .map(|descriptor| format!("**`{}`**\n\n{}", descriptor.typed_signature(), descriptor.description))
        .collect::<Vec<_>>()
        .join("\n\n");
    if let Some(vocabulary) = overloads.first().and_then(|descriptor| query_vocabulary_block(&descriptor.name)) {
        block.push_str("\n\n");
        block.push_str(vocabulary);
    }
    block
}

/// The compact authored-query vocabulary for `pr_list` / `cicd_list` — the keys,
/// the closed enum values, and the bounds an author needs while typing a query
/// object.
///
/// Kept in sync with the `## Provider Query Vocabulary` section of
/// `docs/topics/darkmatter-expressions.md` by
/// `embedded_vocabulary_matches_the_topic_doc`, which fails on any key or enum
/// value that exists in one and not the other. That doc remains the authority
/// for the prose; this is the summary that fits in a hover.
fn query_vocabulary_block(function: &str) -> Option<&'static str> {
    match function {
        "pr_list" => Some(concat!(
            "**Query keys** — `remote`, `state`, `draft`, `source_branch`, ",
            "`target_branch`, `author`, `assignee`, `reviewer`, `labels`, ",
            "`milestone`, `search`, `commit`, `created_after`, `created_before`, ",
            "`updated_after`, `updated_before`, `sort`, `direction`, `limit`\n\n",
            "**Enums** — `state`: `open`, `closed`, `merged` · ",
            "`sort`: `created`, `updated`, `provider-default` · ",
            "`direction`: `ascending`, `descending`\n\n",
            "**Bounds** — `limit` defaults to 20, hard maximum 100; results are ",
            "newest-first. Unknown keys, invalid enum values, inverted date ",
            "ranges, and `sort: \"provider-default\"` combined with `direction` ",
            "are rejected before any provider request.",
        )),
        "cicd_list" => Some(concat!(
            "**Query keys** — `remote`, `statuses`, `name`, `stage`, `workflow`, ",
            "`parent`, `branch`, `commit`, `actor`, `trigger`, `created_after`, ",
            "`created_before`, `updated_after`, `updated_before`, `direction`, ",
            "`limit`\n\n",
            "**Enums** — `statuses`: `success`, `failed`, `cancelled`, `queued`, ",
            "`running`, `manual`, `skipped` · ",
            "`direction`: `ascending`, `descending`\n\n",
            "**Bounds** — `limit` defaults to 20, hard maximum 100; results are ",
            "newest-first. `stage` is honored only where the provider exposes ",
            "stage data (GitLab). Unknown keys, invalid enum values, and ",
            "inverted date ranges are rejected before any provider request.",
        )),
        _ => None,
    }
}

/// The kind of an [`ExprCompletion`] candidate, so a caller can map it onto its
/// own LSP `CompletionItemKind` without this module depending on `lsp-types`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExprCompletionKind {
    /// A same-document top-level frontmatter key.
    FrontmatterKey,
    /// A fully qualified `ctx.<name>` context variable.
    ContextVariable,
    /// A reserved expression root from Darkmatter's catalog (`fm`).
    ReservedRoot,
    /// An expression function.
    Function,
    /// A lexical local of an enclosing callback or collection body.
    LocalBinding,
}

/// One completion candidate for an expression context — either a body `{{ }}`
/// interpolation or an Expression-typed frontmatter value. Presentation-neutral:
/// every field is derived from the one catalog descriptor (or a frontmatter
/// key), and LSP lowering happens in the provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExprCompletion {
    /// The completion label — the untyped `signature` for functions.
    pub label: String,
    /// The eagerly inserted text — the bare name for functions (no snippet, no
    /// synthesized parentheses), the fully qualified `ctx.<name>` for context
    /// variables, the key for frontmatter keys.
    pub insert_text: String,
    /// The candidate kind.
    pub kind: ExprCompletionKind,
    /// The rendered `display_type` (`ctx.*`) or `typed_signature()` (functions).
    pub detail: Option<String>,
    /// The catalog description, ready to lower to eager Markdown documentation.
    pub documentation: Option<String>,
}

/// Catalog + frontmatter-key completion candidates matching `partial`
/// (prefix-based, case-sensitive): same-document top-level frontmatter keys,
/// the frontmatter root and, once `partial` starts with `fm.`, its qualified
/// `fm.<key>` members, fully qualified `ctx.*` variables, and expression
/// functions.
///
/// The single authority for expression completion so the body-interpolation and
/// Expression-typed-frontmatter surfaces can never drift. A key named after a
/// retired root (`doc`, `current_env`) is an ordinary frontmatter key here.
pub fn completion_candidates(partial: &str, frontmatter_keys: &[String]) -> Vec<ExprCompletion> {
    let mut items = Vec::new();

    for key in frontmatter_keys {
        if key.starts_with(partial) {
            items.push(ExprCompletion {
                label: key.clone(),
                insert_text: key.clone(),
                kind: ExprCompletionKind::FrontmatterKey,
                detail: Some("frontmatter key".to_string()),
                documentation: None,
            });
        }
    }

    let root = document_root();
    if root.name.starts_with(partial) {
        items.push(ExprCompletion {
            label: root.name.to_string(),
            insert_text: root.name.to_string(),
            kind: ExprCompletionKind::ReservedRoot,
            detail: Some("reserved root".to_string()),
            documentation: Some(root.description.to_string()),
        });
    }
    if let Some(member) = partial.strip_prefix(root.name).and_then(|rest| rest.strip_prefix('.')) {
        for key in frontmatter_keys {
            let label = format!("{}.{key}", root.name);
            // Only keys the dotted form reaches as one path; others need
            // bracket access, which this completion does not author.
            let reachable = matches!(
                parse(&label).map(|expr| expr.kind),
                Ok(SpannedExprKind::Variable(path)) if path == label
            );
            if key.starts_with(member) && reachable {
                items.push(ExprCompletion {
                    insert_text: label.clone(),
                    label,
                    kind: ExprCompletionKind::FrontmatterKey,
                    detail: Some("frontmatter key".to_string()),
                    documentation: None,
                });
            }
        }
    }

    for descriptor in context_descriptors() {
        let label = format!("{}.{}", context_root().name, descriptor.name);
        if label.starts_with(partial) {
            items.push(ExprCompletion {
                insert_text: label.clone(),
                label,
                kind: ExprCompletionKind::ContextVariable,
                detail: Some(descriptor.display_type.to_string()),
                documentation: Some(descriptor.description.to_string()),
            });
        }
    }

    // A function is offered under its canonical name only, once per overload.
    // Typing a registered alias (`isStr` for `isstring`, matched
    // case-insensitively as dispatch matches it) offers the canonical too.
    let alias_partial = partial.to_ascii_lowercase();
    for descriptor in function_descriptors() {
        let name = &*descriptor.name;
        let alias_matches = !partial.is_empty()
            && descriptor.aliases.iter().any(|alias| alias.starts_with(&alias_partial));
        if name.starts_with(partial) || alias_matches {
            items.push(ExprCompletion {
                label: descriptor.signature.to_string(),
                insert_text: name.to_string(),
                kind: ExprCompletionKind::Function,
                detail: Some(descriptor.typed_signature()),
                documentation: Some(descriptor.description.to_string()),
            });
        }
    }

    items
}

/// [`completion_candidates`] and the host's `extra` candidates as seen from
/// `site`: the lexical locals visible there (`name` and `local.name`) are
/// offered, and a frontmatter key a local shadows is not (`fm.<key>` still
/// reaches it).
///
/// Locals come from the library's scope inventory and are typed by it; this
/// reads names and declared types, and resolves nothing. `site` decides
/// which labels are offered. `presented` is the same site over the
/// compatibility projection hover reads, when the document has one: each
/// local's detail text is its type there, so a named type used at one
/// authored site reads as written, inline, as hover shows it, and members
/// that both scopes describe are listed in its order.
pub fn scoped_completion_candidates(
    partial: &str,
    frontmatter_keys: &[String],
    extra: impl IntoIterator<Item = ExprCompletion>,
    site: &TypeScope<'_>,
    presented: Option<&TypeScope<'_>>,
) -> Vec<ExprCompletion> {
    let locals: Vec<String> = site
        .lexical()
        .map(|layer| layer.names().into_iter().map(str::to_string).collect())
        .unwrap_or_default();
    let mut items: Vec<ExprCompletion> = completion_candidates(partial, frontmatter_keys)
        .into_iter()
        .chain(extra)
        .filter(|item| !(item.kind == ExprCompletionKind::FrontmatterKey && locals.contains(&item.label)))
        .collect();
    if locals.is_empty() {
        return items;
    }
    let root = local_root_name();
    if root.starts_with(partial) {
        items.push(ExprCompletion {
            label: root.to_string(),
            insert_text: root.to_string(),
            kind: ExprCompletionKind::ReservedRoot,
            detail: Some("reserved root".to_string()),
            documentation: Some("The bindings of enclosing callbacks and collection bodies.".to_string()),
        });
    }
    for name in &locals {
        let detail = local_detail(site, presented, name);
        for label in [name.clone(), format!("{root}.{name}")] {
            if label.starts_with(partial) {
                items.push(ExprCompletion {
                    insert_text: label.clone(),
                    label,
                    kind: ExprCompletionKind::LocalBinding,
                    detail: Some(detail.clone()),
                    documentation: None,
                });
            }
        }
    }
    items.extend(local_member_candidates(partial, &locals, site, presented));
    items.sort_by_key(|item| item.kind != ExprCompletionKind::LocalBinding);
    items
}

/// The properties of a lexical local's object type after `name.` (or
/// `local.name.`), typed by the library's [`TypeScope`]: a local whose type
/// is unknown, such as the elements of a computed `load_data` contract,
/// offers nothing. Only keys the dotted form reaches as one path are offered.
///
/// `site` decides which keys are offered; their order is the one `presented`
/// gives them when it types the same path ([`rank_by_presentation`]).
fn local_member_candidates(
    partial: &str,
    locals: &[String],
    site: &TypeScope<'_>,
    presented: Option<&TypeScope<'_>>,
) -> Vec<ExprCompletion> {
    let Some((base, member)) = partial.rsplit_once('.') else {
        return Vec::new();
    };
    let root = local_root_name();
    let path = base.strip_prefix(root).and_then(|rest| rest.strip_prefix('.')).unwrap_or(base);
    let head = path.split('.').next().unwrap_or(path);
    if !locals.iter().any(|name| name == head) {
        return Vec::new();
    }
    let Some(mut keys) = member_keys(site, path) else {
        return Vec::new();
    };
    if let Some(order) = presented.and_then(|presented| member_keys(presented, path)) {
        rank_by_presentation(&mut keys, &order);
    }
    keys.iter()
        .map(String::as_str)
        .filter(|key| key.starts_with(member))
        .filter_map(|key| {
            let label = format!("{base}.{key}");
            let reachable = matches!(
                parse(&label).map(|expr| expr.kind),
                Ok(SpannedExprKind::Variable(read)) if read == label
            );
            reachable.then(|| ExprCompletion {
                insert_text: label.clone(),
                label,
                kind: ExprCompletionKind::LocalBinding,
                detail: Some(local_detail(site, presented, &format!("{path}.{key}"))),
                documentation: None,
            })
        })
        .collect()
}

/// The keys of the object alternatives of `path`'s type at `scope`, first
/// declaration first, or `None` when `scope` does not type `path` as one or
/// more alternatives. A stored named type offers the keys its definition
/// declares, as the same type written inline does, even when its use is
/// constrained.
fn member_keys(scope: &TypeScope<'_>, path: &str) -> Option<Vec<String>> {
    let ty = scope.type_of_expr(&darkmatter::markdown::compose::expression::Expr::Variable(path.to_string()))?;
    let Shape::Arms { arms, .. } = ty.shape().with_member_references_opened(scope.definitions()) else {
        return None;
    };
    let mut keys: Vec<String> = Vec::new();
    for arm in arms.iter().filter(|arm| !arm.is_array) {
        if let TypeExpr::InlineObject(shape) = &arm.ty {
            for key in shape.properties.keys() {
                if !keys.contains(key) {
                    keys.push(key.clone());
                }
            }
        }
    }
    Some(keys)
}

/// Reorders the `keys` that `order` also lists into `order`'s sequence,
/// within the positions they already hold; a key `order` does not list
/// keeps its position.
///
/// The ordinary scope orders a union's alternatives by a sort key that
/// spells a stored type by its name, so storing a nested type can reorder
/// the alternatives and with them the first declaration of each key. The
/// compatibility scope (`presented`) writes single-use types inline, as the
/// pre-change editor did, so its order is the one completion keeps. The
/// ordinary scope still decides which keys exist.
fn rank_by_presentation(keys: &mut [String], order: &[String]) {
    let slots: Vec<usize> = (0..keys.len()).filter(|&index| order.contains(&keys[index])).collect();
    let mut ranked: Vec<String> = slots.iter().map(|&index| keys[index].clone()).collect();
    ranked.sort_by_key(|key| order.iter().position(|candidate| candidate == key));
    for (slot, key) in slots.into_iter().zip(ranked) {
        keys[slot] = key;
    }
}

/// The lexical scope at a cursor, including unfinished callback bodies.
/// Recovery only supplies a placeholder and missing delimiters; the shared
/// parser and branch analysis still decide every binding and projected type.
pub fn cursor_scope<'d>(expression: &str, offset: usize, site: &TypeScope<'d>) -> TypeScope<'d> {
    let offset = offset.min(expression.len());
    if let Ok(parsed) = parse(expression) {
        return branch_scope(&parsed, &(offset..offset), site.clone());
    }
    let prefix = &expression[..offset];
    let start = identifier_prefix_start(prefix);
    let mut recovered = format!("{}null", &prefix[..start]);
    let Ok(tokens) = darkmatter::markdown::compose::expression::Lexer::new(&recovered).tokenize_all() else {
        return site.clone();
    };
    use darkmatter::markdown::compose::expression::Token;
    let mut closing = Vec::new();
    for token in tokens {
        match token {
            Token::LParen => closing.push(')'),
            Token::LBracket => closing.push(']'),
            Token::LBrace => closing.push('}'),
            Token::RParen | Token::RBracket | Token::RBrace => { closing.pop(); }
            _ => {}
        }
    }
    recovered.extend(closing.into_iter().rev());
    parse(&recovered).map(|parsed| branch_scope(&parsed, &(start..start), site.clone())).unwrap_or_else(|_| site.clone())
}

/// Callback declaration and arrow spans from the shared parser, including
/// nested callbacks. The owner is the function receiving the callback.
pub fn callback_bindings(expr: &SpannedExpr) -> Vec<(&str, &str, SourceSpan, SourceSpan)> {
    fn walk<'a>(expr: &'a SpannedExpr, out: &mut Vec<(&'a str, &'a str, SourceSpan, SourceSpan)>) {
        if let SpannedExprKind::CallbackCall { name, args } = &expr.kind {
            for arg in args {
                if let darkmatter::markdown::compose::expression::SpannedCallArgument::Callback(callback) = arg {
                    let fields: Vec<_> = match &callback.pattern {
                        darkmatter::markdown::compose::expression::SpannedBindingPattern::Identifier(value) => vec![value],
                        darkmatter::markdown::compose::expression::SpannedBindingPattern::Fields(fields) => fields.iter().collect(),
                    };
                    for field in fields {
                        out.push((name, &field.value, field.span.clone(), callback.arrow.clone()));
                    }
                }
            }
        }
        for child in children(expr) { walk(child, out); }
    }
    let mut out = Vec::new();
    walk(expr, &mut out);
    out
}

/// The reserved root that always names a lexical local, from the library's
/// root catalog.
fn local_root_name() -> &'static str {
    darkmatter::markdown::compose::expression::LOCAL_ROOT
}

/// `local: <type>` for the binding `name`, typed at `presented` when that
/// scope types it, else at `site`.
fn local_detail(site: &TypeScope<'_>, presented: Option<&TypeScope<'_>>, name: &str) -> String {
    let read = darkmatter::markdown::compose::expression::Expr::Variable(name.to_string());
    let ty = presented.and_then(|presented| presented.type_of_expr(&read)).or_else(|| site.type_of_expr(&read));
    match ty {
        Some(ty) => format!("local: {}", type_text(&ty)),
        None => local_root_name().to_string(),
    }
}

/// The hover block for a host global or one of its members (`seq`,
/// `seq.index`), from the host catalogs of the document's selected host view
/// (a registered host's catalog, built from its namespace files). `None`
/// when no catalog declares the root or the member. Only the declared shape
/// is shown; which events may read the global is the host's.
pub fn host_global_hover(name: &str, catalogs: &[GlobalCatalog]) -> Option<String> {
    let (root, member) = match name.split_once('.') {
        Some((root, member)) => (root, Some(member)),
        None => (name, None),
    };
    let declaration = catalogs.iter().find_map(|catalog| catalog.global(root))?;
    let shape = declaration.shape()?;
    match member {
        None => {
            let members: Vec<String> = shape.properties.keys().map(|key| format!("`{key}`")).collect();
            Some(format!("**`{root}`** — host global\n\nMembers: {}", members.join(", ")))
        }
        Some(member) => {
            let def = shape.properties.get(member.split('.').next().unwrap_or(member))?;
            Some(format!("**`{root}.{member}`** — {}", member_summary(def)))
        }
    }
}

/// `type — description` for one catalog member.
fn member_summary(def: &PropertyDef) -> String {
    let atoms: Vec<_> = match def {
        PropertyDef::Single(atom) => vec![atom],
        PropertyDef::Union(atoms) => atoms.iter().collect(),
    };
    let types: Vec<String> = atoms
        .iter()
        .map(|atom| match &atom.ty {
            TypeExpr::InlineObject(_) => if atom.is_array { "object[]".to_string() } else { "object".to_string() },
            _ => {
                let mut bare = (*atom).clone();
                bare.description = None;
                // A `category(...)` only places the member under a report
                // heading; it is not part of the type a reader writes against.
                bare.constraints.retain(|constraint| !matches!(constraint, Constraint::Category(_)));
                bare.array_constraints.retain(|constraint| !matches!(constraint, Constraint::Category(_)));
                serialize_property_atom(&bare)
            }
        })
        .collect();
    let description = atoms.iter().find_map(|atom| atom.description.as_deref());
    match description {
        Some(description) => format!("`{}` — {description}", types.join(" | ")),
        None => format!("`{}`", types.join(" | ")),
    }
}

/// The members of the reserved `current` root under the selected host's
/// catalogs: the built-in members, then those the host's extension adds.
/// Darkmatter's own catalog when no host catalog is selected.
fn current_catalog(catalogs: &[GlobalCatalog]) -> &GlobalCatalog {
    catalogs.first().unwrap_or_else(|| GlobalCatalog::darkmatter())
}

/// Completion candidates for `current.<member>` matching `partial`, once
/// `partial` names `current` and a `.`: every member the selected catalog
/// admits, built-in first. Reads declarations only.
pub fn current_member_candidates(partial: &str, catalog: &GlobalCatalog) -> Vec<ExprCompletion> {
    let Some(member) = current_member_path(partial) else {
        return Vec::new();
    };
    catalog
        .current_members()
        .filter(|candidate| candidate.name.starts_with(member))
        .map(|candidate| {
            let label = format!("{CURRENT_ROOT}.{}", candidate.name);
            ExprCompletion {
                insert_text: label.clone(),
                label,
                kind: ExprCompletionKind::ContextVariable,
                detail: Some(current_member_detail(candidate.origin).to_string()),
                documentation: Some(member_summary(candidate.definition)),
            }
        })
        .collect()
}

/// Where one of Darkmatter's built-in globals, or one of its members, is
/// declared among the compiled-in schema sources.
#[derive(Debug, Clone, Copy)]
pub struct BuiltInDeclaration<'a> {
    /// The declaring file's repository-relative path.
    pub source: &'a str,
    /// 1-based.
    pub line: usize,
    /// 1-based, in characters.
    pub column: usize,
    /// The text declared there.
    pub label: &'a str,
}

/// Where the built-in global `root`, or its member `member`, is declared.
/// `None` for any other root, and for a member its declaration does not name.
pub fn built_in_declaration<'a>(root: &'a str, member: Option<&'a str>) -> Option<BuiltInDeclaration<'a>> {
    let provenance = GlobalCatalog::darkmatter().global(root)?.provenance()?;
    Some(match member {
        None => BuiltInDeclaration { source: &provenance.source, line: provenance.line, column: provenance.column, label: root },
        Some(member) => {
            let at = provenance.members.get(member)?;
            BuiltInDeclaration { source: &at.source, line: at.line, column: at.column, label: member }
        }
    })
}

/// The hover line naming the compiled-in file that declares the built-in
/// global or member `name` (`env`, `err.code.x`), if one does.
fn declared_in(name: &str) -> Option<String> {
    let mut segments = name.split('.');
    let at = built_in_declaration(segments.next()?, segments.next())?;
    Some(format!("Declared in `{}`.", at.source))
}

/// The hover block for `current.<member>` (and a path below it) under the
/// selected catalog: the member's declared type and description, observed
/// when the expression is evaluated. `None` for a path the catalog does not
/// admit.
pub fn current_member_hover(name: &str, catalog: &GlobalCatalog) -> Option<String> {
    let path = current_member_path(name)?;
    let member = catalog.current_member(path.split('.').next().unwrap_or(path))?;
    let declared = match member.origin {
        CurrentMemberOrigin::Base => {
            built_in_declaration(CURRENT_ROOT, Some(member.name)).map(|at| format!(" Declared in `{}`.", at.source)).unwrap_or_default()
        }
        CurrentMemberOrigin::Extension => String::new(),
    };
    Some(format!(
        "**`{CURRENT_ROOT}.{path}`** — {}\n\n{}, observed when the expression is evaluated.{declared}",
        member_summary(member.definition),
        current_member_detail(member.origin),
    ))
}

fn current_member_detail(origin: CurrentMemberOrigin) -> &'static str {
    match origin {
        CurrentMemberOrigin::Base => "built-in `current` member",
        CurrentMemberOrigin::Extension => "host `current` member",
    }
}


/// Completion candidates for host globals matching `partial`: each declared
/// root, and once `partial` names a root and a `.`, its declared members;
/// and the members of `current` the selected catalog admits.
pub fn host_global_candidates(partial: &str, catalogs: &[GlobalCatalog]) -> Vec<ExprCompletion> {
    let mut items = current_member_candidates(partial, current_catalog(catalogs));
    for declaration in catalogs.iter().flat_map(GlobalCatalog::globals) {
        let root = declaration.name();
        let Some(shape) = declaration.shape() else { continue };
        if root.starts_with(partial) {
            items.push(ExprCompletion {
                label: root.to_string(),
                insert_text: root.to_string(),
                kind: ExprCompletionKind::ReservedRoot,
                detail: Some("host global".to_string()),
                documentation: host_global_hover(root, catalogs),
            });
        }
        if let Some(member) = partial.strip_prefix(root).and_then(|rest| rest.strip_prefix('.')) {
            for (key, def) in &shape.properties {
                if key.starts_with(member) {
                    let label = format!("{root}.{key}");
                    items.push(ExprCompletion {
                        label: label.clone(),
                        insert_text: label,
                        kind: ExprCompletionKind::ContextVariable,
                        detail: Some("host global member".to_string()),
                        documentation: Some(member_summary(def)),
                    });
                }
            }
        }
    }
    items
}

/// The hover block for a global the host's registry declares for `event`
/// (`err`, `timing`) or one of its members: the declaration's description, its
/// availability in that event, and the member's shape from Darkmatter's
/// global catalog. `None` when the event's view does not declare the root.
pub fn event_global_hover(name: &str, event: &StackEvent) -> Option<String> {
    let (root, member) = match name.split_once('.') {
        Some((root, member)) => (root, Some(member)),
        None => (name, None),
    };
    let global = event.globals().global(root)?;
    let mut block = format!(
        "**`{root}`** — {}\n\nIn `{}`: {}",
        global.description(),
        event.name(),
        global.availability()
    );
    if let Some(member) = member
        && let Some(def) = GlobalCatalog::darkmatter()
            .global(root)
            .and_then(|declaration| declaration.member(member))
    {
        block.push_str(&format!("\n\n**`{root}.{member}`** — {}", member_summary(def)));
    }
    Some(block)
}

/// Completion candidates for the globals `event` may read: each root its view
/// declares and does not make unavailable, and, once `partial` names one and
/// a `.`, its members from Darkmatter's global catalog.
pub fn event_global_candidates(partial: &str, event: &StackEvent) -> Vec<ExprCompletion> {
    let mut items = Vec::new();
    for global in event.globals().globals() {
        if matches!(global.availability(), Availability::Unavailable(_)) {
            continue;
        }
        let root = global.root();
        if root.starts_with(partial) {
            items.push(ExprCompletion {
                label: root.to_string(),
                insert_text: root.to_string(),
                kind: ExprCompletionKind::ReservedRoot,
                detail: Some("lifecycle global".to_string()),
                documentation: event_global_hover(root, event),
            });
        }
        let shape = GlobalCatalog::darkmatter().global(root).and_then(|declaration| declaration.shape());
        if let Some(member) = partial.strip_prefix(root).and_then(|rest| rest.strip_prefix('.'))
            && let Some(shape) = shape
        {
            for (key, def) in &shape.properties {
                if key.starts_with(member) {
                    let label = format!("{root}.{key}");
                    items.push(ExprCompletion {
                        label: label.clone(),
                        insert_text: label,
                        kind: ExprCompletionKind::ContextVariable,
                        detail: Some("lifecycle global member".to_string()),
                        documentation: Some(member_summary(def)),
                    });
                }
            }
        }
    }
    items
}

/// The Markdown body of an expression hover, for body `{{ }}` interpolation and
/// Expression-typed frontmatter values alike. `expr_offset` is the cursor's byte offset into
/// `expression`; `site` is the type scope enclosing the whole expression (its
/// body `::block` guards, or unguarded). Pure so the D2/D5 classification is
/// unit-testable.
///
/// The single authority for expression hover markdown. See
/// [`hover_markdown_from`] for the shared classification rule.
pub fn hover_markdown(
    expression: &str,
    expr_offset: usize,
    site: &TypeScope<'_>,
    frontmatter_scalar: impl Fn(&str) -> Option<String>,
    schema_property: impl Fn(&str) -> Option<String>,
) -> String {
    hover_markdown_from(
        parse(expression),
        expression,
        expr_offset,
        site,
        frontmatter_scalar,
        schema_property,
        None,
    )
}

/// [`hover_markdown`] for an expression already parsed out of a larger
/// authored value, such as a `::map` callback's body: `expression` is the
/// text its spans index and `expr_offset` the cursor's offset into it.
pub fn hover_markdown_parsed(
    parsed: SpannedExpr,
    expression: &str,
    expr_offset: usize,
    site: &TypeScope<'_>,
    frontmatter_scalar: impl Fn(&str) -> Option<String>,
    schema_property: impl Fn(&str) -> Option<String>,
) -> String {
    hover_markdown_from(Ok(parsed), expression, expr_offset, site, frontmatter_scalar, schema_property, None)
}

/// The expression hover for an expression inside `event`'s lifecycle stack:
/// identical to [`hover_markdown`], except that a root the event's view declares
/// ([`event_global_hover`]) shadows a same-named frontmatter key, as it does
/// when the stack runs.
pub fn hover_markdown_in_event(
    expression: &str,
    expr_offset: usize,
    site: &TypeScope<'_>,
    frontmatter_scalar: impl Fn(&str) -> Option<String>,
    schema_property: impl Fn(&str) -> Option<String>,
    event: &StackEvent,
) -> String {
    hover_markdown_from(
        parse(expression),
        expression,
        expr_offset,
        site,
        frontmatter_scalar,
        schema_property,
        Some(event),
    )
}

/// The shared hover-markdown formatter over an already-parsed expression, so
/// every entry point renders identically once parsed.
/// `expr_offset` is the cursor's byte offset into `expression`.
///
/// The D2 classification rule: only an explicitly `ctx.`-qualified root receives
/// context-variable metadata — a bare identifier is a frontmatter variable even
/// when its name matches a known `ctx.*` tail, and an unknown `ctx.<name>` keeps
/// the generic hover without borrowing a similarly named bare key's value. A bare
/// identifier with no static frontmatter value falls back to `schema_property` —
/// the effective schema's type/constraints/description for a declared-but-unset
/// property — before the generic function-name description. When a guard
/// refines the identifier's type at the cursor ([`local_type`]), a final line
/// gives that local type. Nothing here evaluates the expression or reads
/// `ctx.*`.
fn hover_markdown_from(
    parsed: Result<SpannedExpr, ParseError>,
    expression: &str,
    expr_offset: usize,
    site: &TypeScope<'_>,
    frontmatter_scalar: impl Fn(&str) -> Option<String>,
    schema_property: impl Fn(&str) -> Option<String>,
    event: Option<&StackEvent>,
) -> String {
    let mut value = match &parsed {
        Ok(expr) => format!("**Expression**\n\n`{}`", expr.erase()),
        Err(_) => format!("**Expression** (unparsed)\n\n`{expression}`"),
    };
    let Ok(expr) = parsed else {
        return value;
    };

    let bindings = callback_bindings(&expr);
    if let Some((owner, name, declaration, _)) = bindings.iter().find(|(_, _, span, _)| span.contains(&expr_offset))
        && let Some(body) = callback_body_for_declaration(&expr, declaration)
    {
        let inner = branch_scope(&expr, &body.span, site.clone());
        if let Some(ty) = inner.type_of_expr(&darkmatter::markdown::compose::expression::Expr::Variable((*name).to_string())) {
            value.push_str(&format!("\n\n**Parameter** `{name}` of `{owner}`\n\n{}", local_binding_line(name, &ty)));
            return value;
        }
    }
    let cursor_site = branch_scope(&expr, &(expr_offset..expr_offset), site.clone());
    let site = &cursor_site;

    // D5: a cursor on a known function-name identifier wins.
    if let Some(name) = function_call_at(&expr, expression, expr_offset) {
        let overloads = function_overloads(name);
        if !overloads.is_empty() {
            value.push_str(&format!("\n\n{}", format_function_overloads_block(overloads)));
            return value;
        }
    }

    // Resolve the identifier against the sub-expression under the cursor (e.g.
    // a `ctx.packages` argument inside a call) rather than the top-level
    // expression, so an argument's ctx/frontmatter hover is not shadowed by
    // the enclosing call.
    let Some(sub_expr) = expression_at(&expr, expr_offset) else {
        return value;
    };
    let Some(name) = root_identifier(sub_expr) else {
        return value;
    };
    let frontmatter_member = name
        .strip_prefix(document_root().name)
        .and_then(|rest| rest.strip_prefix('.'));
    // A lexical local shadows every document property of the same name, so
    // its scoped type is the whole answer (frontmatter and schema lookups
    // would describe a different binding).
    if site.resolves_to_local(&name) {
        if let Some(ty) = scoped_type(&expr, sub_expr, site) {
            value.push_str(&format!("\n\n{}", local_binding_line(&name, &ty)));
            let root = name.strip_prefix("local.").unwrap_or(&name).split('.').next().unwrap_or(&name);
            if let Some(span) = site.lexical().and_then(|layer| layer.span_of_name(root))
                && let Some((owner, _, _, _)) = bindings.iter().find(|(_, _, declaration, _)| declaration == span)
            {
                value.push_str(&format!("\n\nParameter of `{owner}`."));
            }
        }
        return value;
    }
    if let Some(tail) = name
        .strip_prefix(context_root().name)
        .and_then(|rest| rest.strip_prefix('.'))
    {
        if let Some(descriptor) = ctx_descriptor(tail) {
            value.push_str(&format!(
                "\n\n{}\n\nThe `ctx` variable is evaluated at _compose_ time (rather than now).",
                format_ctx_hover_block(descriptor)
            ));
            if let Some(line) = declared_in(&name) {
                value.push_str(&format!(" {line}"));
            }
        }
    } else if let Some(block) = current_member_path(&name)
        .is_some()
        .then(|| current_member_hover(&name, site.declared().global_catalog().unwrap_or_else(|| GlobalCatalog::darkmatter())))
    {
        // The reserved path wins over a same-named document property; a
        // member the catalog does not admit has no description.
        if let Some(block) = block {
            value.push_str(&format!("\n\n{block}"));
        }
    } else if let Some(root) = reserved_root_descriptors().iter().find(|root| root.name == name) {
        // A reserved root shadows a same-named frontmatter key, so its catalog
        // description wins over any static value.
        value.push_str(&format!("\n\n**`{}`** — {}", root.name, root.description));
        if let Some(line) = declared_in(&name) {
            value.push_str(&format!("\n\n{line}"));
        }
    } else if let Some(block) = event.and_then(|event| event_global_hover(&name, event)) {
        // An event's global shadows a same-named frontmatter key.
        value.push_str(&format!("\n\n{block}"));
        if let Some(line) = declared_in(&name) {
            value.push_str(&format!("\n\n{line}"));
        }
    } else if let Some(member) = frontmatter_member {
        if let Some(scalar) = frontmatter_scalar(member) {
            value.push_str(&format!("\n\nStatic value: `{scalar}` (from frontmatter `{member}`)"));
        } else if let Some(block) = schema_property(member) {
            value.push_str(&format!("\n\n{block}"));
        }
    } else if let Some(scalar) = frontmatter_scalar(&name) {
        value.push_str(&format!("\n\nStatic value: `{scalar}` (from frontmatter `{name}`)"));
    } else if let Some(block) = schema_property(&name) {
        value.push_str(&format!("\n\n{block}"));
    } else if let Some(descriptor) = function_descriptor(&name) {
        value.push_str(&format!("\n\nFunction: {}", descriptor.description));
    }
    if let Some(line) = local_type_line(&expr, sub_expr, site) {
        value.push_str(&format!("\n\n{line}"));
    }
    value
}

fn callback_body_for_declaration<'a>(expr: &'a SpannedExpr, declaration: &SourceSpan) -> Option<&'a SpannedExpr> {
    if let SpannedExprKind::CallbackCall { args, .. } = &expr.kind {
        for arg in args {
            if let darkmatter::markdown::compose::expression::SpannedCallArgument::Callback(callback) = arg
                && callback.pattern_span.start <= declaration.start && declaration.end <= callback.pattern_span.end
            {
                return Some(&callback.body);
            }
        }
    }
    children(expr).into_iter().find_map(|child| callback_body_for_declaration(child, declaration))
}

/// The type of `node` (a node of `expr`) at `site` extended by the branch
/// facts of `expr` that enclose it, when an enclosing guard refined its
/// declaration or proves it present. `None` for an unrefined type and for a
/// node that reads no stable subject (a function result, a computed index).
///
/// Every fact comes from Darkmatter's [`TypeScope::assume`] through
/// [`branch_scope`]; DMLS decides none itself. Static: both branches of a
/// ternary get their own side's type, whichever would run.
pub fn local_type(expr: &SpannedExpr, node: &SpannedExpr, site: &TypeScope<'_>) -> Option<ScopedType> {
    let ty = scoped_type(expr, node, site)?;
    (ty.is_refined() || ty.guard_presence().is_some()).then_some(ty)
}

/// The type of `node` at its own branch of `expr` under `site`, refined or
/// not; the one read [`local_type`] and the local-binding hover share.
fn scoped_type(expr: &SpannedExpr, node: &SpannedExpr, site: &TypeScope<'_>) -> Option<ScopedType> {
    branch_scope(expr, &node.span, site.clone()).type_of_expr(&node.erase())
}

/// The hover line for a read of the lexical local `path`: its declared or
/// result type, with the guards that narrowed it when any did.
fn local_binding_line(path: &str, ty: &ScopedType) -> String {
    let mut guards: Vec<String> = Vec::new();
    for origin in ty.refinements().iter().chain(ty.guard_presence()) {
        let label = format!("`{}`", origin.label());
        if !guards.contains(&label) {
            guards.push(label);
        }
    }
    let text = type_text(ty);
    if guards.is_empty() {
        format!("Local `{path}`: `{text}`")
    } else {
        format!("Local `{path}`: `{text}` (narrowed by {})", guards.join(", "))
    }
}

/// The hover line giving [`local_type`] and the guards that narrowed it, or
/// `None` when no guard refined `node` there. Shared by the expression hover
/// and the shell-command hovers, whose `{{ }}` holes are typed the same way.
pub fn local_type_line(expr: &SpannedExpr, node: &SpannedExpr, site: &TypeScope<'_>) -> Option<String> {
    let local = local_type(expr, node, site)?;
    let mut guards: Vec<String> = Vec::new();
    for origin in local.refinements().iter().chain(local.guard_presence()) {
        let label = format!("`{}`", origin.label());
        if !guards.contains(&label) {
            guards.push(label);
        }
    }
    Some(format!("Type here: `{}` (narrowed by {})", type_text(&local), guards.join(", ")))
}

/// A scoped type as type text: its non-null alternatives in the schema
/// grammar, then `null` when it is still admitted.
pub fn type_text(ty: &ScopedType) -> String {
    shape_text(ty.shape())
}

/// [`type_text`] for a bare [`Shape`], such as one entry type of a source.
pub fn shape_text(shape: &Shape) -> String {
    match shape {
        Shape::Unknown { non_null: true } => "unknown (not null)".to_string(),
        Shape::Unknown { non_null: false } => "unknown".to_string(),
        Shape::Arms { arms, nullable } => {
            let mut parts: Vec<String> = arms
                .iter()
                .map(|arm| {
                    let mut arm = arm.clone();
                    arm.description = None;
                    serialize_property_atom(&arm)
                })
                .collect();
            if *nullable {
                // The JSON spelling, so DMLS keeps no root names of its own.
                parts.push(serde_json::Value::Null.to_string());
            }
            parts.join(" | ")
        }
    }
}

/// Whether a bare root `name` is an undeclared document property: one the
/// Darkmatter binding `view` classifies as a document property (not a reserved
/// namespace, declared global, or `null`) that no frontmatter key, schema
/// property, or expression function names. The single authority for the check
/// so the body-interpolation and frontmatter-expression diagnostics agree.
///
/// DMLS passes the view [`validation_view`](crate::overlay::event_views::validation_view)
/// builds for the expression's site. Any dotted path is treated as declared; callers pass a root. The caller
/// supplies frontmatter-key and schema-property membership.
pub fn is_undeclared_property(
    name: &str,
    view: &BindingView,
    is_frontmatter_key: impl Fn(&str) -> bool,
    is_schema_property: impl Fn(&str) -> bool,
) -> bool {
    if name.contains('.') || !view.names_document_property(name) {
        return false;
    }
    if function_description(name).is_some() {
        return false;
    }
    if is_frontmatter_key(name) {
        return false;
    }
    !is_schema_property(name)
}

/// Each call in `expr` to a function outside Darkmatter's closed catalog, as
/// `(name, span)` with the span on the name in `source` (the text `expr` was
/// parsed from). Darkmatter's passive [`validate_expression`] decides against
/// the baseline view, in every branch, without evaluating anything.
pub fn unknown_function_calls(expr: &SpannedExpr, source: &str) -> Vec<(String, SourceSpan)> {
    validate_expression(expr, &BindingView::baseline())
        .into_iter()
        .filter_map(|(call, error)| match error {
            ExpressionError::UnknownFunction { name } => {
                let name_span = call.start..call.start + name.len();
                let span = if source.get(name_span.clone()) == Some(name.as_str()) { name_span } else { call };
                Some((name, span))
            }
            _ => None,
        })
        .collect()
}

/// Each read in `expr` of a global `view` declares unavailable, as `(span,
/// message)`: Darkmatter's passive [`validate_expression`] decides, and the
/// message is its error, which names the scope and the view's reason. A
/// same-named frontmatter key is never read in its place.
pub fn unavailable_global_reads(expr: &SpannedExpr, view: &BindingView) -> Vec<(SourceSpan, String)> {
    validate_expression(expr, view)
        .into_iter()
        .filter_map(|(span, error)| match error {
            ExpressionError::Binding(binding) => match *binding {
                BindingError::Unavailable(unavailable) => Some((span, unavailable.to_string())),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// Typed unavailable bindings for event classification at the editor boundary.
pub(crate) fn unavailable_global_findings(
    expr: &SpannedExpr,
    view: &BindingView,
) -> Vec<(SourceSpan, darkmatter::markdown::compose::expression::binding::UnavailableBinding)> {
    validate_expression(expr, view).into_iter().filter_map(|(span, error)| match error {
        ExpressionError::Binding(binding) => match *binding {
            BindingError::Unavailable(unavailable) => Some((span, *unavailable)),
            _ => None,
        },
        _ => None,
    }).collect()
}

/// The message for a `dm.expression.unknown_function` diagnostic.
pub fn unknown_function_message(name: &str) -> String {
    format!("`{name}` is not a Darkmatter expression function")
}

/// The replacement a dash-separated-key quick-fix applies over its
/// diagnostic's range. Carried as `Diagnostic.data` (Ruling R-8) so the
/// code-action provider never reads the message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyReferenceFix {
    /// The frontmatter key the subtraction's source spells.
    pub key: String,
    /// The expression text that references `key`: the bare key when it lexes
    /// as one identifier, otherwise `fm['key']`.
    pub replacement: String,
}

/// One `dm.expression.undeclared_property` finding. Spans index the
/// expression text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UndeclaredPropertyFinding {
    /// An unhandled `Variable` whose root is an undeclared document property.
    Property {
        /// The root (first dotted segment).
        root: String,
        /// The `Variable` node's span.
        span: SourceSpan,
    },
    /// A subtraction whose whitespace-free source is exactly a frontmatter
    /// key. It replaces the generic findings for its operands.
    DashSeparatedKey {
        /// The subtraction as authored.
        authored: String,
        /// The key its whitespace-free source spells.
        key: String,
        /// The subtraction's span.
        span: SourceSpan,
        /// `None` when no replacement could be proven to reparse as a
        /// reference to the key.
        fix: Option<KeyReferenceFix>,
    },
}

/// Every undeclared-property finding for one parsed expression.
///
/// `reparse` is the parser `expr` came from; a quick-fix is offered
/// only when the edited expression reparses with the replacement as a single
/// reference to the key. `is_undeclared` classifies a root; `is_key` answers
/// whether a top-level frontmatter key is present or declared.
/// `forbidden_quote` is a quote character the replacement must not contain
/// (the YAML quote style around a frontmatter value).
///
/// Absence handling follows the library's static walk
/// ([`static_variable_reads`]): intentional absence handling plus the shared
/// branch facts, so the second `x` of `x && x` or `x ? x : 'none'` is silent
/// while a false ternary branch and a sibling path are not. It checks both
/// branches, each under its own side's facts, because it cannot know which
/// runs; the runtime warns only for the branch it reads.
pub fn undeclared_property_findings(
    expr: &SpannedExpr,
    source: &str,
    reparse: fn(&str) -> Result<SpannedExpr, ParseError>,
    is_undeclared: impl Fn(&str) -> bool,
    is_key: impl Fn(&str) -> bool,
    forbidden_quote: Option<char>,
) -> Vec<UndeclaredPropertyFinding> {
    let undeclared: Vec<(String, SourceSpan)> = static_variable_reads(expr)
        .into_iter()
        .filter(|read| !read.handles_absence && is_undeclared(read.root()))
        .map(|read| (read.root().to_string(), read.span))
        .collect();
    if undeclared.is_empty() {
        return Vec::new();
    }

    let mut dash_keys = Vec::new();
    collect_dash_keys(expr, source, &undeclared, &is_key, &mut dash_keys);

    let mut findings: Vec<UndeclaredPropertyFinding> = undeclared
        .into_iter()
        .filter(|(_, span)| !dash_keys.iter().any(|(chain, _)| contains(chain, span)))
        .map(|(root, span)| UndeclaredPropertyFinding::Property { root, span })
        .collect();
    findings.extend(dash_keys.into_iter().map(|(span, key)| {
        UndeclaredPropertyFinding::DashSeparatedKey {
            authored: source[span.clone()].to_string(),
            fix: key_reference_fix(source, &span, &key, reparse, forbidden_quote),
            key,
            span,
        }
    }));
    findings.sort_by_key(|finding| match finding {
        UndeclaredPropertyFinding::Property { span, .. }
        | UndeclaredPropertyFinding::DashSeparatedKey { span, .. } => span.start,
    });
    findings
}

fn contains(outer: &SourceSpan, inner: &SourceSpan) -> bool {
    outer.start <= inner.start && inner.end <= outer.end
}

/// The outermost subtraction chains (`a- b`, `foo--bar`, `a - b - c`) whose
/// whitespace-free source is a key and which contain an undeclared read. A chain
/// holds only variables, unary minus, and subtraction; any literal or other
/// operator makes it ordinary arithmetic.
fn collect_dash_keys(
    expr: &SpannedExpr,
    source: &str,
    undeclared: &[(String, SourceSpan)],
    is_key: &impl Fn(&str) -> bool,
    out: &mut Vec<(SourceSpan, String)>,
) {
    if matches!(expr.kind, SpannedExprKind::Binary { op: BinaryOp::Sub, .. })
        && is_dash_chain(expr)
        && undeclared.iter().any(|(_, span)| contains(&expr.span, span))
        && let Some(authored) = source.get(expr.span.clone())
    {
        let key: String = authored.chars().filter(|c| !c.is_whitespace()).collect();
        if is_key(&key) {
            out.push((expr.span.clone(), key));
            return;
        }
    }
    for child in children(expr) {
        collect_dash_keys(child, source, undeclared, is_key, out);
    }
}

fn is_dash_chain(expr: &SpannedExpr) -> bool {
    match &expr.kind {
        SpannedExprKind::Variable(path) => !path.contains('.'),
        SpannedExprKind::UnaryMinus(inner) => is_dash_chain(inner),
        SpannedExprKind::Binary {
            op: BinaryOp::Sub,
            left,
            right,
        } => is_dash_chain(left) && is_dash_chain(right),
        _ => false,
    }
}

/// The first replacement for `span` that reparses as exactly one reference
/// to `key`: the bare key, then `fm['key']`.
fn key_reference_fix(
    source: &str,
    span: &SourceSpan,
    key: &str,
    reparse: fn(&str) -> Result<SpannedExpr, ParseError>,
    forbidden_quote: Option<char>,
) -> Option<KeyReferenceFix> {
    let bare = key.to_string();
    let quote = ['\'', '"']
        .into_iter()
        .find(|quote| Some(*quote) != forbidden_quote && !key.contains(*quote))
        .filter(|_| !key.contains('\\'));
    let bracket = quote.map(|quote| format!("{}[{quote}{key}{quote}]", document_root().name));
    std::iter::once(bare)
        .chain(bracket)
        .find(|replacement| {
            let edited = format!("{}{replacement}{}", &source[..span.start], &source[span.end..]);
            let Ok(parsed) = reparse(&edited) else {
                return false;
            };
            let target = span.start..span.start + replacement.len();
            node_with_span(&parsed, &target).is_some_and(|node| references_key(node, key))
        })
        .map(|replacement| KeyReferenceFix {
            key: key.to_string(),
            replacement,
        })
}

fn references_key(node: &SpannedExpr, key: &str) -> bool {
    match &node.kind {
        SpannedExprKind::Variable(path) => path == key,
        SpannedExprKind::Index { base, index } => {
            matches!(&base.kind, SpannedExprKind::Variable(root) if root == document_root().name)
                && matches!(&index.kind, SpannedExprKind::StringLiteral(literal) if literal == key)
        }
        _ => false,
    }
}

fn node_with_span<'a>(expr: &'a SpannedExpr, span: &SourceSpan) -> Option<&'a SpannedExpr> {
    if expr.span == *span {
        return Some(expr);
    }
    children(expr)
        .into_iter()
        .find_map(|child| node_with_span(child, span))
}

pub(crate) fn children(expr: &SpannedExpr) -> Vec<&SpannedExpr> {
    match &expr.kind {
        SpannedExprKind::UnaryNot(inner)
        | SpannedExprKind::UnaryMinus(inner)
        | SpannedExprKind::Paren(inner) => vec![inner],
        SpannedExprKind::Binary { left, right, .. }
        | SpannedExprKind::Comparison { left, right, .. } => vec![left, right],
        SpannedExprKind::Index { base, index } => vec![base, index],
        SpannedExprKind::MemberAccess { base, .. } => vec![base],
        SpannedExprKind::LogicalOr { left, right } => vec![left, right],
        SpannedExprKind::Ternary {
            condition,
            then_branch,
            else_branch,
        } => vec![condition, then_branch, else_branch],
        SpannedExprKind::ArrayLiteral(items) => items.iter().collect(),
        SpannedExprKind::ObjectLiteral(entries) => {
            entries.iter().map(|entry| entry.value()).collect()
        }
        SpannedExprKind::FunctionCall { args, .. } => args.iter().collect(),
        SpannedExprKind::CallbackCall { args, .. } => args.iter().map(|arg| arg.expression()).collect(),
        _ => Vec::new(),
    }
}

/// The human-readable message for a finding. Code actions read
/// [`KeyReferenceFix`] from `Diagnostic.data`, never this text.
pub fn undeclared_property_message(finding: &UndeclaredPropertyFinding) -> String {
    match finding {
        UndeclaredPropertyFinding::Property { root, .. } => format!(
            "`{root}` is an undeclared document property (unknown type; `null` unless supplied at \
             runtime)"
        ),
        UndeclaredPropertyFinding::DashSeparatedKey {
            authored, key, fix: Some(fix), ..
        } => format!(
            "`{authored}` is a subtraction, but frontmatter key `{key}` exists; reference it as `{}`",
            fix.replacement
        ),
        UndeclaredPropertyFinding::DashSeparatedKey { authored, key, .. } => format!(
            "`{authored}` is a subtraction, but frontmatter key `{key}` exists"
        ),
    }
}

/// The expression completion partial being typed inside an Expression-typed
/// frontmatter value, and the document offset where it begins.
///
/// `value_text` is the authored text of the value from its start to the cursor;
/// `value_start` is that value start's document offset. The token is the
/// trailing identifier partial under the lexer's identifier rule (so `ctx.to`,
/// `as_csv(ctx.pa`'s `ctx.pa`, a bare `len`, and a kebab `spec-na` all resolve). Always `Some` — an empty partial
/// offers the full catalog — so the caller decides whether the value is
/// Expression-typed before calling.
pub fn value_completion_partial(value_text: &str, value_start: usize) -> (usize, &str) {
    let token_rel = identifier_prefix_start(value_text);
    (value_start + token_rel, &value_text[token_rel..])
}

/// The path below the reserved `current` root that `name` reads, if it
/// reads one.
pub fn current_member_path(name: &str) -> Option<&str> {
    name.strip_prefix(CURRENT_ROOT)?.strip_prefix('.')
}

#[cfg(test)]
mod frontmatter_inventory_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use darkmatter::markdown::compose::expression::DeclaredTypes;

    /// The declared layer of a document with no schema or frontmatter.
    static UNTYPED: DeclaredTypes<'static> = DeclaredTypes::new(None);

    fn untyped() -> TypeScope<'static> {
        TypeScope::unguarded(&UNTYPED)
    }

    /// Findings for `source` where `keys` are the document's
    /// frontmatter keys.
    fn findings_for(source: &str, keys: &[&str], forbidden_quote: Option<char>) -> Vec<UndeclaredPropertyFinding> {
        let expr = parse(source).unwrap();
        undeclared_property_findings(
            &expr,
            source,
            parse,
            |root| is_undeclared_property(root, &BindingView::baseline(), |name| keys.contains(&name), |_| false),
            |key| keys.contains(&key),
            forbidden_quote,
        )
    }

    fn generic(source: &str, keys: &[&str]) -> Vec<(String, String)> {
        findings_for(source, keys, None)
            .into_iter()
            .map(|finding| match finding {
                UndeclaredPropertyFinding::Property { root, span } => (root, source[span].to_string()),
                other => panic!("{source}: expected only generic findings, got {other:?}"),
            })
            .collect()
    }

    fn dash(source: &str, keys: &[&str], forbidden_quote: Option<char>) -> (String, String, Option<String>) {
        match findings_for(source, keys, forbidden_quote).as_slice() {
            [UndeclaredPropertyFinding::DashSeparatedKey { authored, key, span, fix }] => {
                assert_eq!(&source[span.clone()], authored);
                (authored.clone(), key.clone(), fix.as_ref().map(|fix| fix.replacement.clone()))
            }
            other => panic!("{source}: expected one dash-separated-key finding, got {other:?}"),
        }
    }

    fn pair(root: &str, text: &str) -> (String, String) {
        (root.to_string(), text.to_string())
    }

    #[test]
    fn every_operand_position_is_checked_at_its_own_span() {
        let keys = ["known"];
        assert_eq!(generic("known - bin", &keys), [pair("bin", "bin")]);
        assert_eq!(
            generic("known ? then_b : else_b", &keys),
            [pair("then_b", "then_b"), pair("else_b", "else_b")]
        );
        assert_eq!(generic("abs(arg)", &keys), [pair("arg", "arg")]);
        assert_eq!(generic("is_empty(lower(arg))", &keys), [pair("arg", "arg")]);
        assert_eq!(generic("known || rhs", &keys), [pair("rhs", "rhs")]);
        assert_eq!(generic("user.name + 1", &keys), [pair("user", "user.name")]);
    }

    #[test]
    fn handled_absence_and_known_roots_are_silent() {
        for source in [
            "maybe || \"d\"",
            "maybe ? maybe : \"none\"",
            "is_null(maybe)",
            "isEmpty(maybe)",
            "lower(maybe)",
            "ok ? known : null",
            "current.cwd",
            "fm.anything-at-all",
            "ctx.nope",
            "length",
        ] {
            let found = generic(source, &["known", "ok"]);
            assert!(found.is_empty(), "{source}: {found:?}");
        }
        assert_eq!(generic("is_empty(lower(nested))", &[]), [pair("nested", "nested")]);
        // A bare runtime-context name is a document property, never `ctx.repo`.
        assert_eq!(generic("repo", &[]), [pair("repo", "repo")]);
        // `doc` is an ordinary property name, not a built-in root: silent when
        // declared, an undeclared-property finding otherwise.
        assert!(generic("doc.title", &["doc"]).is_empty());
        assert_eq!(generic("doc.title", &[]), [pair("doc", "doc.title")]);
        // So is the retired lazy root `current_env`.
        assert!(generic("current_env.HOME", &["current_env"]).is_empty());
        assert_eq!(generic("current_env.HOME", &[]), [pair("current_env", "current_env.HOME")]);
    }

    /// `current_env` is not a built-in root: completion offers it only when
    /// the document declares it, and hover reads the declared frontmatter value
    /// or schema property instead of a reserved-root description.
    #[test]
    fn current_env_completes_and_hovers_only_as_a_declared_property() {
        let offered = |keys: &[String]| -> Vec<(String, ExprCompletionKind)> {
            completion_candidates("current", keys)
                .into_iter()
                .filter(|candidate| candidate.label.starts_with("current_env"))
                .map(|candidate| (candidate.label, candidate.kind))
                .collect()
        };
        assert!(offered(&[]).is_empty(), "no built-in `current_env` root");
        assert_eq!(
            offered(&["current_env".to_string()]),
            [("current_env".to_string(), ExprCompletionKind::FrontmatterKey)]
        );
        assert!(reserved_root_descriptors().iter().all(|root| root.name != "current_env"));

        let declared = hover_markdown(
            "current_env",
            3,
            &untyped(),
            |name| (name == "current_env").then(|| "userland".to_string()),
            |_| None,
        );
        assert!(declared.contains("Static value: `userland` (from frontmatter `current_env`)"), "{declared}");
        assert!(!declared.contains("reserved"), "{declared}");

        let from_schema =
            hover_markdown("current_env", 3, &untyped(), |_| None, |name| (name == "current_env").then(|| "SCHEMA-BLOCK".to_string()));
        assert!(from_schema.contains("SCHEMA-BLOCK"), "{from_schema}");
    }

    #[test]
    fn a_subtraction_spelling_a_key_is_one_finding_with_the_right_replacement() {
        assert_eq!(
            dash("foo--bar", &["foo--bar"], None),
            ("foo--bar".into(), "foo--bar".into(), Some("fm['foo--bar']".into()))
        );
        assert_eq!(
            dash("a- b", &["a-b"], None),
            ("a- b".into(), "a-b".into(), Some("a-b".into()))
        );
        // The YAML quote style around a frontmatter value picks the other quote.
        assert_eq!(dash("foo--bar", &["foo--bar"], Some('\'')).2.as_deref(), Some("fm[\"foo--bar\"]"));
        // Only the chain that spells the key is replaced; the outer subtraction
        // stays arithmetic after the fix.
        let (authored, _, fix) = match findings_for("a- b - known", &["a-b", "known"], None).as_slice() {
            [UndeclaredPropertyFinding::DashSeparatedKey { authored, key, fix, .. }] => {
                (authored.clone(), key.clone(), fix.clone())
            }
            other => panic!("{other:?}"),
        };
        assert_eq!(authored, "a- b");
        assert_eq!(fix.map(|fix| fix.replacement).as_deref(), Some("a-b"));
    }

    #[test]
    fn ambiguous_arithmetic_keeps_generic_findings_and_no_fix() {
        // No key spells the subtraction.
        assert_eq!(generic("c - d", &[]), [pair("c", "c"), pair("d", "d")]);
        // A literal operand is ordinary arithmetic even when a key matches.
        assert_eq!(generic("iteration - 1", &["iteration-1"]), [pair("iteration", "iteration")]);
        // Both operands known: intentional arithmetic, nothing to report.
        assert!(findings_for("a - b", &["a", "b", "a-b"], None).is_empty());
    }

    #[test]
    fn a_key_no_replacement_can_reference_gets_no_fix() {
        assert_eq!(key_reference_fix("x", &(0..1), "it's \"q\"", parse, None), None);
        let fix = key_reference_fix("x", &(0..1), "it's", parse, None).expect("double-quoted bracket");
        assert_eq!(fix.replacement, "fm[\"it's\"]");
    }

    #[test]
    fn the_fix_payload_round_trips_through_json() {
        let fix = KeyReferenceFix {
            key: "foo--bar".into(),
            replacement: "fm['foo--bar']".into(),
        };
        let value = serde_json::to_value(&fix).unwrap();
        assert_eq!(value, serde_json::json!({ "key": "foo--bar", "replacement": "fm['foo--bar']" }));
        assert_eq!(serde_json::from_value::<KeyReferenceFix>(value).unwrap(), fix);
    }

    #[test]
    fn test_interpolations_found_and_spanned() {
        let text = "# Body\n\nHello {{ title }} and {{ ctx.today }}.\n";
        let found = interpolations(text, 0);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].text, "title");
        assert_eq!(&text[found[0].inner.clone()], "title");
        assert_eq!(&text[found[0].outer.clone()], "{{ title }}");
    }

    #[test]
    fn test_body_base_filters_frontmatter_region() {
        let text = "---\ntitle: {{ seed }}\n---\n\n{{ body_var }}\n";
        let body_base = text.find("\n\n").unwrap() + 2;
        let found = interpolations(text, body_base);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].text, "body_var");
    }

    #[test]
    fn test_root_identifier_keeps_dotted_variable() {
        // The lexer keeps dotted paths as a single `Variable` token.
        let expr = parse("ctx.today").unwrap();
        assert_eq!(root_identifier(&expr).as_deref(), Some("ctx.today"));
        let bare = parse("title").unwrap();
        assert_eq!(root_identifier(&bare).as_deref(), Some("title"));
    }

    #[test]
    fn test_completion_partial_inside_open_interpolation() {
        let text = "value {{ ctx.to";
        let (start, partial) = completion_partial(text, text.len()).unwrap();
        // The dotted namespace is part of the completion partial.
        assert_eq!(partial, "ctx.to");
        assert_eq!(&text[start..], "ctx.to");
        // Closed region offers nothing.
        assert!(completion_partial("value {{ x }} after", 19).is_none());
    }

    #[test]
    fn completion_partial_follows_a_nested_type_string_in_an_open_interpolation() {
        let text = r#"value {{ load_data(f, "{a: {b: string}}") "#;
        let (start, partial) = completion_partial(text, text.len()).unwrap();
        assert_eq!((start, partial), (text.len(), ""));

        let typed = format!("{text}|| fm.ti");
        let (start, partial) = completion_partial(&typed, typed.len()).unwrap();
        assert_eq!(partial, "fm.ti");
        assert_eq!(&typed[start..], "fm.ti");
    }

    #[test]
    fn completion_partial_ignores_a_closer_inside_a_string() {
        let text = r#"{{ f("}}") + x"#;
        let (_, partial) = completion_partial(text, text.len()).unwrap();
        assert_eq!(partial, "x");
        // The real closer after the string still closes the region.
        let closed = r#"{{ f("}}") }} after"#;
        assert!(completion_partial(closed, closed.len()).is_none());
    }

    #[test]
    fn completion_partial_keeps_prose_apostrophes_out_of_later_regions() {
        let text = "{{ don't }} it's fine {{ x }} and more }} {{ ctx.to";
        let (start, partial) = completion_partial(text, text.len()).unwrap();
        assert_eq!(partial, "ctx.to");
        assert_eq!(start, text.rfind("ctx").unwrap());
        // Between the second expression and the next opener is prose.
        let prose = text.find("and more").unwrap();
        assert!(completion_partial(text, prose).is_none());
    }

    #[test]
    fn completion_partial_declines_literals_and_escaped_openers() {
        let literal = "{{{ ctx.to }}}";
        assert!(completion_partial(literal, literal.find("to").unwrap()).is_none());
        let escaped = r"\{{ ctx.to";
        assert!(completion_partial(escaped, escaped.len()).is_none());
        let unescaped = r"\\{{ ctx.to";
        assert_eq!(completion_partial(unescaped, unescaped.len()).unwrap().1, "ctx.to");
    }

    #[test]
    fn expression_body_start_skips_a_quoted_opener() {
        let text = r#"{{ f("{{") + x"#;
        assert_eq!(expression_body_start(text, text.len()), Some(2));
    }

    #[test]
    fn test_parse_error_position_is_byte_offset() {
        let error = parse("1 +").unwrap_err();
        assert!(error.position <= 3);
    }

    #[test]
    fn test_ctx_descriptor_returns_full_catalog_entry() {
        let today = ctx_descriptor("today").expect("`today` is a known context variable");
        assert_eq!(today.name, "today");
        assert!(!today.description.is_empty());
        // Thin wrapper agrees with the descriptor lookup.
        assert!(is_ctx_name("today"));
        assert!(ctx_descriptor("definitely_not_a_ctx_var").is_none());
        assert!(!is_ctx_name("definitely_not_a_ctx_var"));
    }

    #[test]
    fn test_ctx_descriptor_preserves_rendered_array_type() {
        // The lossy `(name, description)` projection discarded this; the
        // descriptor accessor keeps the rendered `string[]` array type.
        let packages = ctx_descriptor("packages").expect("`packages` is a known context variable");
        assert_eq!(packages.display_type.to_string(), "string[]");
    }

    #[test]
    fn test_function_descriptor_returns_typed_signature() {
        let length = function_descriptor("length").expect("`length` is a known function");
        assert_eq!(&*length.name, "length");
        // Thin wrapper agrees with the descriptor lookup.
        assert_eq!(function_description("length"), Some(&*length.description));
        assert!(function_descriptor("definitely_not_a_function").is_none());
        assert!(function_description("definitely_not_a_function").is_none());
    }

    /// Criterion 57: a registered alias, in any case, resolves to its
    /// canonical's overloads exactly as dispatch resolves it, and typing an
    /// alias completes the canonical; no alias is ever listed as a function.
    #[test]
    fn an_alias_resolves_and_completes_as_its_canonical() {
        let canonical = function_overloads("is_string");
        assert!(!canonical.is_empty());
        assert!(canonical[0].aliases.contains(&"isstring".into()), "{:?}", canonical[0].aliases);
        for spelling in ["isString", "isstring", "IS_STRING"] {
            assert_eq!(function_overloads(spelling), canonical, "`{spelling}`");
        }

        let offered: Vec<_> = completion_candidates("isStr", &[])
            .into_iter()
            .filter(|candidate| candidate.kind == ExprCompletionKind::Function)
            .collect();
        assert_eq!(offered.len(), canonical.len(), "{offered:#?}");
        assert!(offered.iter().all(|candidate| candidate.insert_text == "is_string"), "{offered:#?}");

        let functions: Vec<_> = completion_candidates("", &[])
            .into_iter()
            .filter(|candidate| candidate.kind == ExprCompletionKind::Function)
            .collect();
        assert_eq!(functions.len(), expression_function_descriptors().len());
        assert!(functions.iter().all(|candidate| candidate.insert_text != "isstring"));
    }

    /// Every overload of a function hovers together, in catalog order.
    #[test]
    fn overloads_hover_together() {
        let overloads = function_overloads("code_link");
        assert_eq!(overloads.len(), 2);
        let block = format_function_overloads_block(overloads);
        let first = block.find(&overloads[0].typed_signature()).expect("first overload");
        let second = block.find(&overloads[1].typed_signature()).expect("second overload");
        assert!(first < second, "{block}");
        assert_eq!(format_function_overloads_block(&overloads[..1]), format_function_block(&overloads[0]));
    }

    // The exact-text pins below were captured from the pre-owned-descriptor
    // catalog, so they prove the hover and completion text survived that
    // refactor byte for byte. A failure here means user-visible output changed.

    #[test]
    fn overloaded_function_hover_block_is_pinned_exactly() {
        assert_eq!(
            format_function_overloads_block(function_overloads("link")),
            "**`link(file: file | null) -> string | null | error`**\n\n\
             Creates a Markdown link to a local file, using its relative path as the link text and its \
             absolute path as the destination. HTTP(S) URLs are rejected because they need a description; \
             null passes through.\n\n\
             **`link(target: file | null, desc: string | null) -> string | null | error`**\n\n\
             Creates a Markdown link to a local file or an HTTP(S) URL with the given description as its \
             text; null passes through."
        );
    }

    #[test]
    fn single_signature_function_hover_block_is_pinned_exactly() {
        assert_eq!(
            format_function_overloads_block(function_overloads("round")),
            "**`round(x: numberlike, [fallback: number]) -> number`**\n\n\
             Rounds a number or numeric text to the nearest whole number, halfway values away from zero. \
             When `x` is not a number or numeric text, a supplied `fallback` is rounded and returned \
             instead; without one the call is a type error."
        );
    }

    #[test]
    fn function_completion_items_are_pinned_exactly() {
        let function_items: Vec<ExprCompletion> = completion_candidates("", &[])
            .into_iter()
            .filter(|candidate| candidate.insert_text == "link" || candidate.insert_text == "round")
            .collect();
        let expected = [
            ExprCompletion {
                label: "round(x, [fallback])".to_string(),
                insert_text: "round".to_string(),
                kind: ExprCompletionKind::Function,
                detail: Some("round(x: numberlike, [fallback: number]) -> number".to_string()),
                documentation: Some(
                    "Rounds a number or numeric text to the nearest whole number, halfway values away from \
                     zero. When `x` is not a number or numeric text, a supplied `fallback` is rounded and \
                     returned instead; without one the call is a type error."
                        .to_string(),
                ),
            },
            ExprCompletion {
                label: "link(file)".to_string(),
                insert_text: "link".to_string(),
                kind: ExprCompletionKind::Function,
                detail: Some("link(file: file | null) -> string | null | error".to_string()),
                documentation: Some(
                    "Creates a Markdown link to a local file, using its relative path as the link text and \
                     its absolute path as the destination. HTTP(S) URLs are rejected because they need a \
                     description; null passes through."
                        .to_string(),
                ),
            },
            ExprCompletion {
                label: "link(target, desc)".to_string(),
                insert_text: "link".to_string(),
                kind: ExprCompletionKind::Function,
                detail: Some("link(target: file | null, desc: string | null) -> string | null | error".to_string()),
                documentation: Some(
                    "Creates a Markdown link to a local file or an HTTP(S) URL with the given description as \
                     its text; null passes through."
                        .to_string(),
                ),
            },
        ];
        assert_eq!(function_items, expected);
    }

    #[test]
    fn test_function_descriptor_fallible_signature_has_error_suffix() {
        // `recent_commits` is fallible, so its typed signature carries the
        // `| error` union suffix that the untyped `signature` lacks.
        let recent = function_descriptor("recent_commits").expect("`recent_commits` is a known function");
        assert!(recent.fallible);
        assert!(recent.signature.contains("recent_commits("));
        assert!(!recent.signature.contains("| error"));
        assert!(recent.typed_signature().ends_with("| error"));
    }

    #[test]
    fn remote_functions_and_closed_enum_reach_passive_descriptors() {
        for name in [
            "branch_exists_on_remote",
            "remote_vendor",
            "pr",
            "pr_list",
            "cicd",
            "cicd_list",
        ] {
            assert!(function_descriptor(name).is_some(), "missing {name}");
        }

        let vendor = function_descriptor("remote_vendor").unwrap();
        let typed = vendor.typed_signature();
        assert!(typed.contains("enum('',github,gitlab,gitea,forgejo"), "{typed}");
        assert!(typed.ends_with("| error"));
    }

    #[test]
    fn shipped_catalog_descriptors_all_reach_completion() {
        let candidates = completion_candidates("", &[]);

        for descriptor in context_descriptors() {
            let label = format!("ctx.{}", descriptor.name);
            let candidate = candidates
                .iter()
                .find(|candidate| candidate.label == label)
                .unwrap_or_else(|| panic!("context descriptor `{label}` missing from completion"));
            assert_eq!(candidate.kind, ExprCompletionKind::ContextVariable);
            assert_eq!(candidate.insert_text, label);
            assert_eq!(candidate.detail.as_deref(), Some(descriptor.display_type.to_string().as_str()));
            assert_eq!(candidate.documentation.as_deref(), Some(descriptor.description));
        }

        for descriptor in function_descriptors() {
            let name = &*descriptor.name;
            let candidate = candidates
                .iter()
                .find(|candidate| {
                    *candidate.label == *descriptor.signature && candidate.insert_text == name
                })
                .unwrap_or_else(|| {
                    panic!("function descriptor `{}` missing from completion", descriptor.signature)
                });
            assert_eq!(candidate.kind, ExprCompletionKind::Function);
            assert_eq!(candidate.detail, Some(descriptor.typed_signature()));
            assert_eq!(candidate.documentation.as_deref(), Some(&*descriptor.description));
        }
    }

    /// Hover must answer the authoring question on its own: the compact
    /// vocabulary is inline, so no navigation — and no shipped topic doc — is
    /// required to read the keys, enums, and bounds.
    #[test]
    fn list_query_hover_embeds_the_vocabulary_and_completion_does_not() {
        for (name, expected_key) in [("pr_list", "`target_branch`"), ("cicd_list", "`workflow`")] {
            let descriptor = function_descriptor(name).unwrap();
            let block = format_function_block(descriptor);
            assert!(block.contains("**Query keys**"), "{block}");
            assert!(block.contains(expected_key), "{block}");
            assert!(block.contains("**Enums**"), "{block}");
            assert!(block.contains("hard maximum 100"), "{block}");
        }
        // The other function's keys never leak into this one's block.
        assert!(!format_function_block(function_descriptor("pr_list").unwrap()).contains("`workflow`"));
        assert!(!format_function_block(function_descriptor("cicd_list").unwrap()).contains("`draft`"));
        // A non-query function carries no vocabulary at all.
        assert!(!format_function_block(function_descriptor("length").unwrap()).contains("**Query keys**"));

        // Completion documentation stays the one-line catalog description.
        for candidate in completion_candidates("pr_list", &[]) {
            let documentation = candidate.documentation.as_deref().unwrap_or_default();
            assert!(!documentation.contains("**Query keys**"), "{documentation}");
        }
    }

    /// The embedded vocabulary is a summary of
    /// `docs/topics/darkmatter-expressions.md`, which stays the authority. A key
    /// or enum value present in one and absent from the other is drift, and the
    /// hover would then teach an authoring vocabulary the engine does not honor.
    #[test]
    fn embedded_vocabulary_matches_the_topic_doc() {
        let doc = std::fs::read_to_string(
            biscuit_test_harness::manifest_dir!()
                .join("../docs/topics/darkmatter-expressions.md"),
        )
        .expect("darkmatter-expressions.md should be readable");

        for (function, section) in [
            ("pr_list", "### `pr_list(query)` keys"),
            ("cicd_list", "### `cicd_list(query)` keys"),
        ] {
            let start = doc.find(section).expect("vocabulary section exists");
            let table = &doc[start..];
            let end = table[section.len()..]
                .find("\n### ")
                .map(|offset| offset + section.len())
                .unwrap_or(table.len());
            let documented = table_keys(&table[..end]);
            let embedded = backticked(query_vocabulary_block(function).expect("embedded block"));

            for key in &documented {
                assert!(
                    embedded.contains(key),
                    "`{key}` is documented for {function} but missing from the embedded vocabulary"
                );
            }
            // Every embedded key must be a real one; the enum/bounds paragraphs
            // reference keys the table also lists, so the check is symmetric.
            for key in &embedded {
                assert!(
                    documented.contains(key) || is_enum_value_or_prose(key),
                    "`{key}` is embedded for {function} but not documented in the topic doc"
                );
            }
        }

        // Closed enum values must agree with the doc's enum table.
        let enums = doc
            .find("### Closed enum values")
            .map(|start| backticked(&doc[start..start + 600]))
            .expect("closed enum table exists");
        for value in ["open", "closed", "merged", "created", "updated", "provider-default",
            "ascending", "descending", "success", "failed", "cancelled", "queued",
            "running", "manual", "skipped"]
        {
            assert!(
                enums.iter().any(|found| found == value),
                "`{value}` missing from the doc's enum table"
            );
            let blocks = format!(
                "{}{}",
                query_vocabulary_block("pr_list").unwrap(),
                query_vocabulary_block("cicd_list").unwrap()
            );
            assert!(blocks.contains(value), "`{value}` missing from the embedded enums");
        }
    }

    /// The key names in the first column of a Markdown key table — a row's
    /// leading cell, which may name a pair (`created_after` / `created_before`).
    /// The section heading is not a row, so its own backticks stay out.
    fn table_keys(section: &str) -> Vec<String> {
        section
            .lines()
            .filter(|line| line.starts_with('|'))
            .filter_map(|line| line.split('|').nth(1))
            .flat_map(backticked)
            .collect()
    }

    /// Every backtick-quoted token in `text`, deduplicated.
    fn backticked(text: &str) -> Vec<String> {
        let mut found = Vec::new();
        let mut rest = text;
        while let Some(open) = rest.find('`') {
            let after = &rest[open + 1..];
            let Some(close) = after.find('`') else { break };
            let token = &after[..close];
            if !token.is_empty() && !found.iter().any(|seen: &String| seen == token) {
                found.push(token.to_string());
            }
            rest = &after[close + 1..];
        }
        found
    }

    /// Tokens the embedded block quotes that are enum values or bound examples
    /// rather than query keys — they are checked against the doc's enum table
    /// and prose separately.
    fn is_enum_value_or_prose(token: &str) -> bool {
        matches!(
            token,
            "open" | "closed" | "merged"
                | "created" | "updated" | "provider-default"
                | "ascending" | "descending"
                | "success" | "failed" | "cancelled" | "queued" | "running" | "manual" | "skipped"
                | "sort: \"provider-default\""
        )
    }

    /// The spec requires function hover to link to the authored query
    /// vocabulary. Both promised surfaces — D5 hover and D4 completion
    /// documentation — must carry the link for `pr_list` and `cicd_list`.
    /// Both emit `MarkupKind::Markdown`, so the Markdown link renders.
    ///
    /// This asserts the *authored* spelling, which is what the catalog carries.
    /// [`crate::overlay::doc_links`] rewrites it to a resolvable target at the
    /// LSP response boundary; `tests/l1/lsp_session.rs` proves that end of it.
    #[test]
    fn list_query_functions_link_to_the_vocabulary_in_hover_and_completion() {
        const LINK: &str = "(darkmatter-expressions.md#provider-query-vocabulary)";

        let candidates = completion_candidates("", &[]);
        for name in ["pr_list", "cicd_list"] {
            let descriptor =
                function_descriptor(name).unwrap_or_else(|| panic!("`{name}` must be in the catalog"));

            // D5 function-call hover.
            let block = format_function_block(descriptor);
            assert!(
                block.contains(LINK),
                "`{name}` hover block must link to the query vocabulary: {block}"
            );

            // D4 completion documentation, on the query overload (the
            // `count` overload takes no query).
            let query = format!("{name}(query)");
            let documented = candidates
                .iter()
                .filter(|candidate| candidate.label == query)
                .collect::<Vec<_>>();
            assert!(!documented.is_empty(), "`{name}` must reach completion");
            for candidate in documented {
                assert_eq!(candidate.kind, ExprCompletionKind::Function);
                let documentation = candidate
                    .documentation
                    .as_deref()
                    .unwrap_or_else(|| panic!("`{name}` completion must carry documentation"));
                assert!(
                    documentation.contains(LINK),
                    "`{name}` completion documentation must link to the query vocabulary: {documentation}"
                );
            }
        }
    }

    #[test]
    fn test_function_call_at_finds_deepest_call() {
        let source = "as_csv(length(items))";
        let expr = parse(source).unwrap();
        let inner = source.find("length").unwrap();
        // Cursor on the inner call's name resolves to that call.
        assert_eq!(function_call_at(&expr, source, inner + 1), Some("length"));
        // Cursor on the outer name resolves to the outer call.
        assert_eq!(function_call_at(&expr, source, 1), Some("as_csv"));
        // Cursor on an argument, parenthesis, or comma claims nothing — the
        // caller's ctx/frontmatter hover path takes over.
        assert_eq!(function_call_at(&expr, source, source.find("items").unwrap()), None);
        assert_eq!(function_call_at(&expr, source, source.find("(").unwrap()), None);
        assert_eq!(function_call_at(&expr, source, source.rfind(")").unwrap()), None);
        // Outside the expression entirely, and on a non-call expression: none.
        assert_eq!(function_call_at(&expr, source, source.len() + 5), None);
        let plain = parse("title").unwrap();
        assert_eq!(function_call_at(&plain, "title", 2), None);
    }

    #[test]
    fn function_and_expression_lookup_descend_into_collection_literals() {
        let source = "pr_list({ state: [fallback(\"open\", status)] })";
        let expr = parse(source).unwrap();
        let fallback = source.find("fallback").unwrap();
        assert_eq!(
            function_call_at(&expr, source, fallback + 1),
            Some("fallback")
        );

        let status = source.find("status").unwrap();
        let sub = expression_at(&expr, status + 1).unwrap();
        assert_eq!(root_identifier(sub).as_deref(), Some("status"));
    }

    #[test]
    fn callback_cursor_scopes_keep_nested_ownership_and_restore_outer_bindings() {
        let declared = darkmatter::markdown::compose::expression::DeclaredTypes::for_schema(None);
        let site = TypeScope::unguarded(&declared);
        let source = "map([{name: 'outer'}], p => [map([1], p -> p), p.name, fm.p])";
        for (needle, expected) in [("p -> p", "literal(1.0)"), ("p.name", "literal(outer)")] {
            let at = source.find(needle).unwrap() + if needle == "p -> p" { 5 } else { 1 };
            let hover = hover_markdown(source, at, &site, |_| Some("document".into()), |_| None);
            assert!(hover.contains("Local `p"), "{hover}");
            assert!(hover.contains(expected), "{hover}");
            assert!(hover.contains("Parameter of `map`"), "{hover}");
            assert!(!hover.contains("from frontmatter"), "{hover}");
        }
        let declaration = hover_markdown(source, source.find("p =>").unwrap(), &site, |_| None, |_| None);
        assert!(declaration.contains("**Parameter** `p` of `map`"), "{declaration}");
        let frontmatter = hover_markdown(source, source.find("fm.p").unwrap() + 1, &site, |_| Some("document".into()), |_| None);
        assert!(frontmatter.contains("from frontmatter `p`"), "{frontmatter}");
        let source = "[map([1], p => p), p]";
        assert!(cursor_scope(source, source.rfind('p').unwrap(), &site).lexical().is_none());
        let source = "map(p, p => p)";
        assert!(cursor_scope(source, 4, &site).lexical().is_none());
    }

    #[test]
    fn callback_completion_recovers_incomplete_bodies_and_prioritizes_locals() {
        let declared = darkmatter::markdown::compose::expression::DeclaredTypes::for_schema(None);
        let site = TypeScope::unguarded(&declared);
        for source in ["map([1], p => ", "map([1], p -> local.p", "map([{key: 1}], {key} => ke"] {
            let scope = cursor_scope(source, source.len(), &site);
            let candidates = scoped_completion_candidates("", &["p".into(), "title".into()], [], &scope, None);
            assert_eq!(candidates[0].kind, ExprCompletionKind::LocalBinding, "{source}");
            assert!(candidates.iter().any(|item| item.label.starts_with("local.")), "{source}");
            assert!(!candidates.iter().any(|item| item.label == "p" && item.kind == ExprCompletionKind::FrontmatterKey && source.contains("p =>")));
        }
        assert!(cursor_scope("map([1], p", 10, &site).lexical().is_none());
    }

    #[test]
    fn presentation_ranks_only_the_keys_it_lists_and_leaves_the_rest_in_place() {
        let owned = |keys: &[&str]| keys.iter().map(|key| key.to_string()).collect::<Vec<_>>();
        let mut keys = owned(&["home", "extra", "lead", "deputy"]);
        rank_by_presentation(&mut keys, &owned(&["deputy", "home", "lead", "absent"]));
        assert_eq!(keys, owned(&["deputy", "extra", "home", "lead"]));
    }

    #[test]
    fn local_member_completion_offers_the_properties_the_library_types() {
        let declared = darkmatter::markdown::compose::expression::DeclaredTypes::for_schema(None);
        let site = TypeScope::unguarded(&declared);
        let members = |source: &str, partial: &str| -> Vec<String> {
            let scope = cursor_scope(source, source.len(), &site);
            scoped_completion_candidates(partial, &[], [], &scope, None)
                .into_iter()
                .filter(|item| item.label.starts_with(partial) && item.label.contains('.'))
                .map(|item| item.label)
                .collect()
        };
        let typed = r#"map(load_data("hosts.yaml", "{ name: string, port: number }[]"), h => h."#;
        assert_eq!(members(typed, "h."), ["h.name", "h.port"]);
        assert_eq!(members(&format!("{typed}na"), "h.na"), ["h.name"]);
        let local = r#"map(load_data("hosts.yaml", "{ name: string }[]"), h => local.h."#;
        assert_eq!(members(local, "local.h."), ["local.h.name"]);
        let computed = r#"map(load_data("hosts.yaml", t), h => h."#;
        assert!(members(computed, "h.").is_empty());
        let named = r#"map(load_data("hosts.yaml", "Host@./types.yaml[]"), h => h."#;
        assert!(members(named, "h.").is_empty());
    }

    #[test]
    fn function_and_expression_lookup_descend_into_inline_callbacks() {
        let source = "map(items, p => upper(p.name))";
        let expr = parse(source).unwrap();
        assert_eq!(function_call_at(&expr, source, 1), Some("map"));
        assert_eq!(function_call_at(&expr, source, source.find("upper").unwrap() + 1), Some("upper"));
        let member = expression_at(&expr, source.find("p.name").unwrap() + 2).unwrap();
        assert_eq!(root_identifier(member).as_deref(), Some("p.name"));
    }

    #[test]
    fn test_expression_at_finds_deepest_subexpression() {
        let source = "as_csv(ctx.packages)";
        let expr = parse(source).unwrap();
        // Cursor on `ctx.packages` (the argument) finds that Variable.
        let sub = expression_at(&expr, 8).expect("cursor on argument finds sub-expression");
        assert_eq!(root_identifier(sub).as_deref(), Some("ctx.packages"));
        // Cursor on the function name finds the FunctionCall itself.
        let sub = expression_at(&expr, 1).expect("cursor on name finds function call");
        assert!(matches!(sub.kind, SpannedExprKind::FunctionCall { .. }));
        // Cursor outside the expression finds nothing.
        assert!(expression_at(&expr, source.len() + 5).is_none());
    }

    #[test]
    fn test_format_ctx_hover_block_carries_name_type_ownership_description() {
        let packages = ctx_descriptor("packages").expect("`packages` is a known context variable");
        let block = format_ctx_hover_block(packages);
        assert!(block.contains("**`ctx.packages`**"));
        assert!(block.contains("(string[])"));
        assert!(block.contains("read-only, Darkmatter-owned"));
        assert!(block.contains(packages.description));
    }

    #[test]
    fn test_format_function_block_carries_typed_signature_and_description() {
        let recent = function_descriptor("recent_commits").expect("`recent_commits` is a known function");
        let block = format_function_block(recent);
        assert!(block.contains(&recent.typed_signature()));
        assert!(block.contains("| error"));
        assert!(block.contains(&*recent.description));
    }

    /// More-context plan 4.7: every added `ctx.*` variable and function is
    /// discoverable by completion and hover from descriptors alone. The
    /// runtime bindings for most of these functions are still pending and fail
    /// when called, so hover succeeding with the typed signature and no
    /// runtime error text shows DMLS never evaluates them.
    #[test]
    fn more_context_names_reach_completion_and_hover_without_evaluation() {
        let candidates = completion_candidates("", &[]);
        for variable in [
            "self", "last_updated", "hash", "id", "sid", "hostname", "tailnet", "gateway",
            "gateway_v6", "recent_commits",
        ] {
            let label = format!("ctx.{variable}");
            assert!(candidates.iter().any(|candidate| candidate.label == label), "missing {label}");
        }

        for (expression, name, typed) in [
            (
                "recent_commits(3)",
                "recent_commits",
                "recent_commits(count: number(integer;min(1))) -> recent-commits | error",
            ),
            (
                "ping_under(\"10.0.0.1\", 50)",
                "ping_under",
                "ping_under(address: ip-address, timeout: number, [attempts: number(integer;min(1);max(100))]) -> boolean | enum(unstable) | null | error",
            ),
            (
                "has_agentic_cli(\"kimi_code\")",
                "has_agentic_cli",
                "has_agentic_cli(agent: agentic-cli | null) -> boolean | error",
            ),
            (
                "as_markdown(\"x\")",
                "as_markdown",
                "as_markdown(content: string | null) -> string | null | error",
            ),
            ("has_binary(\"sh\")", "has_binary", "has_binary(name_or_path: string | null) -> boolean"),
        ] {
            assert!(
                candidates.iter().any(|candidate| candidate.insert_text == name
                    && candidate.detail.as_deref().is_some_and(|detail| detail.contains(typed))),
                "completion for {name} must carry `{typed}`"
            );
            let hover = hover_markdown(expression, 1, &untyped(), |_| None, |_| None);
            assert!(hover.contains(typed), "{hover}");
            assert!(!hover.contains("not implemented"), "hover must not evaluate: {hover}");
        }

        let recent = ctx_descriptor("recent_commits").unwrap();
        // The function and the variable describe each other.
        assert!(function_descriptor("recent_commits").unwrap().description.contains("`ctx.recent_commits`"));
        assert!(recent.description.contains("`recent_commits(count)`"));
    }

    #[test]
    fn literals_finds_simple_literal_and_excludes_expressions() {
        let text = "Hello {{{ name }}} and {{ title }}.";
        let found = literals(text, 0);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].content, " name ");
        assert_eq!(&text[found[0].outer.clone()],
            "{{{ name }}}"
        );
    }

    #[test]
    fn literals_inside_inline_code_are_found() {
        let text = "Code: `{{{ also_this }}}`";
        let found = literals(text, 0);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].content, " also_this ");
    }

    #[test]
    fn literals_body_base_filters_frontmatter_region() {
        let text = "---\ntitle: {{{ seed }}}\n---\n\n{{{ body_var }}}\n";
        let body_base = text.find("\n\n").unwrap() + 2;
        let found = literals(text, body_base);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].content, " body_var ");
    }

    #[test]
    fn literal_at_matches_cursor_on_braces_and_content() {
        let text = "See {{{ name }}}.";
        let literal = literal_at(text, 0, text.find("{{{").unwrap()).expect("on opening brace");
        assert_eq!(literal.content, " name ");

        let inside = literal_at(text, 0, text.find('n').unwrap()).expect("on content");
        assert_eq!(inside.content, " name ");

        let end = literal_at(text, 0, text.find("}}}.").unwrap() + 2).expect("on closing brace");
        assert_eq!(end.content, " name ");

        assert!(literal_at(text, 0, 2).is_none());
    }

    #[test]
    fn literal_containing_expression_is_inert() {
        let text = "{{{ {{ x }} }}}";
        let found = literals(text, 0);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].content, " {{ x }} ");
        assert!(interpolations(text, 0).is_empty());
    }

    #[test]
    fn interpolations_inside_fenced_code_are_not_surfaced() {
        // Semantic-token parity with diagnostics: a `{{ … }}` written inside a
        // fenced code block must not become a token.
        let text = "Real {{ shown }}\n\n```\n{{ hidden }}\n```\n";
        let found = interpolations(text, 0);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].text, "shown");
    }

    #[test]
    fn literals_inside_fenced_code_are_not_surfaced() {
        let text = "Real {{{ shown }}}\n\n```\n{{{ hidden }}}\n```\n";
        let found = literals(text, 0);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].content, " shown ");
    }

    #[test]
    fn unclosed_interpolation_yields_no_token() {
        // An unclosed or otherwise malformed construct emits nothing; guessing an
        // end span would make token output flicker while the user types.
        assert!(interpolations("Hello {{ title", 0).is_empty());
        assert!(interpolations("Hello {{ title }", 0).is_empty());
    }

    #[test]
    fn one_grammar_keeps_logical_or_and_lowers_logical_and() {
        // Every surface parses `||` to one `LogicalOr` node, rendered as
        // authored; `&&` still lowers to a synthetic `and(...)` call.
        assert_eq!(parse("a && b").unwrap().erase().to_string(), "and(a, b)");
        assert_eq!(parse("a || b").unwrap().erase().to_string(), "a || b");
        assert!(parse(r#"is_agent() && os == "macos""#).is_ok());
    }

    #[test]
    fn hover_shows_logical_or_as_authored() {
        let no_fm = |_: &str| None;
        let no_schema = |_: &str| None;
        let hover = hover_markdown("a || b", 0, &untyped(), no_fm, no_schema);
        assert!(hover.contains("`a || b`"), "{hover}");
        assert!(!hover.contains("or(a, b)"), "{hover}");
        // A function-call name inside a `||` expression still enriches.
        let source = "is_empty(title) || is_string(title)";
        let fn_offset = source.find("is_empty").unwrap() + 2;
        let enriched = hover_markdown(source, fn_offset, &untyped(), no_fm, no_schema);
        let is_empty = function_descriptor("is_empty").expect("`is_empty` is a known function");
        assert!(enriched.contains(&format_function_block(is_empty)), "{enriched}");
    }

    /// Dasherized identifiers: every DMLS cursor scan agrees with the lexer.
    mod dasherized_identifiers {
        use super::*;

        fn kebab_scalar(name: &str) -> Option<String> {
            match name {
                "spec-name" => Some("alpha".to_string()),
                "foo" => Some("fval".to_string()),
                "bar" => Some("bval".to_string()),
                _ => None,
            }
        }

        #[test]
        fn completion_partial_joins_a_kebab_name_at_every_cursor_position() {
            let text = "K: {{ spec-name }}";
            let start = text.find("spec").unwrap();
            for offset in start..=start + "spec-name".len() {
                let (token_start, partial) = completion_partial(text, offset).unwrap();
                assert_eq!(token_start, start, "offset {offset}");
                assert_eq!(partial, &text[start..offset], "offset {offset}");
            }
        }

        #[test]
        fn completion_partial_does_not_merge_non_joining_dashes() {
            for (text, partial) in [
                ("{{ foo--ba", "ba"),
                ("{{ foo--", ""),
                ("{{ a - b", "b"),
                ("{{ a -b", "b"),
                ("{{ a- b", "b"),
                ("{{ a -", ""),
                ("{{ 4-2", "2"),
            ] {
                let (token_start, found) = completion_partial(text, text.len()).unwrap();
                assert_eq!(found, partial, "for {text:?}");
                assert_eq!(token_start, text.len() - partial.len(), "for {text:?}");
            }
        }

        #[test]
        fn value_completion_partial_follows_the_same_rule() {
            for (value, partial) in [
                ("spec-na", "spec-na"),
                ("upper(fm.spec-", "fm.spec-"),
                ("is-draft && has-rev", "has-rev"),
                ("foo--ba", "ba"),
                ("a - b", "b"),
                ("ctx.to", "ctx.to"),
            ] {
                let (start, found) = value_completion_partial(value, 100);
                assert_eq!(found, partial, "for {value:?}");
                assert_eq!(start, 100 + value.len() - partial.len(), "for {value:?}");
            }
        }

        #[test]
        fn hover_resolves_a_kebab_name_at_every_offset_beside_logical_or() {
            let expression = "spec-name || foo";
            for offset in 0..="spec-name".len() {
                let markdown = hover_markdown(expression, offset, &untyped(), kebab_scalar, |_| None);
                assert!(
                    markdown.contains("from frontmatter `spec-name`"),
                    "offset {offset}: {markdown}"
                );
            }
        }

        #[test]
        fn hover_keeps_double_dash_operands_separate() {
            let expression = "foo--bar";
            let on_foo = hover_markdown(expression, 1, &untyped(), kebab_scalar, |_| None);
            assert!(on_foo.contains("from frontmatter `foo`"), "{on_foo}");
            let on_bar = hover_markdown(expression, expression.len() - 1, &untyped(), kebab_scalar, |_| None);
            assert!(on_bar.contains("from frontmatter `bar`"), "{on_bar}");
        }

        #[test]
        fn root_identifier_keeps_the_whole_kebab_path() {
            let expr = parse("fm.spec-name").unwrap();
            assert_eq!(root_identifier(&expr).as_deref(), Some("fm.spec-name"));
        }
    }
}
