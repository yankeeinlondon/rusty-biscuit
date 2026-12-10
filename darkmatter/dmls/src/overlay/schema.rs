//! Effective-schema assembly for the frontmatter overlay.
//!
//! Reproduces the compose precedence (design "Extension baselines"): the
//! Darkmatter base baseline by default, extension baselines from
//! [`DmlsConfig`] whose activation globs match the document merged over it
//! (Claudine is pure data — a `claudine.yaml` path plus `.claude/**` globs,
//! zero Claudine-specific code), and the document's own `$schema` on top. The
//! library ([`darkmatter::markdown::schemas`]) remains the semantic authority;
//! this module only decides *which* baselines apply and hands the layered
//! result to [`DarkmatterSchemas::site_schema_for`], whose pending-template
//! answer becomes an [`AssemblyError`] carrying the document template.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use biscuit_file::FileResolutionContext;
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::ComposeSource;
use darkmatter::markdown::schemas::completion::DefinitionLookup;
use darkmatter::markdown::schemas::resolve::resolve_schema;
use simplified_schema::resolve::merge_baseline;
use simplified_schema::simplified::query::resolved_alternatives;
use darkmatter::markdown::schemas::{DarkmatterSchemas, DocumentTemplate, EffectiveSchema, SiteSchema, darkmatter_base_json_schema_ref, effective_property_shape};
use simplified_schema::triggers::TriggerRegistry;
use simplified_schema::{
    Constraint, DefKey, Definition, DefinitionTable, PatternKey, PropertyAtom, PropertyDef, SchemaArm, SchemaAdvisory,
    SchemaError, SchemaShape, SchemaSourceMap, SchemaSourcePath, SchemaSpanKind, SchemaRoot, SimplifiedType,
    StandaloneSchemaDocument, StandaloneSchemaEnvelope, TypeExpr, ValidationStage, mapping_separator,
};
use globset::{Glob, GlobSetBuilder};
use serde_json::Value;

use crate::config::{DmlsConfig, SchemaExtensionConfig};

use super::{FrontmatterAst, SchemaOutcome};

/// The semantic schema grammar activated for one authored value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetaSchemaKind {
    /// One complete SimplifiedSchema property definition.
    TypeDefinition,
    /// One complete `$schema` declaration.
    Schema,
}

/// One frontmatter value whose effective definition activates meta-schema
/// intelligence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrontmatterSchemaValue {
    /// RFC 6901 pointer to the authored value.
    pub pointer: String,
    /// Every semantic meta-type arm on the effective property definition.
    pub kinds: Vec<MetaSchemaKind>,
    /// Whether every `schema` arm carries the `mapping` option, so the value
    /// is a table of named declarations (read as a standalone `types` table
    /// is) rather than a schema object.
    pub table: bool,
    /// Document-relative span of the complete authored value.
    pub value_span: Range<usize>,
}

/// One complete property definition classified for future semantic consumers.
#[derive(Debug, Clone, PartialEq)]
pub struct SemanticTypeRegion {
    /// The semantic role of the complete authored value.
    pub kind: MetaSchemaKind,
    /// Authored property name.
    pub name: String,
    /// Structural path shared with the passive schema source map.
    pub path: SchemaSourcePath,
    /// Exact authored mapping-key span.
    pub key_span: Range<usize>,
    /// Exact authored complete-definition span.
    pub definition_span: Range<usize>,
    /// Parsed definition denoted by the authored value.
    pub definition: PropertyDef,
}

/// Projects every complete definition in a parsed schema as a semantic region.
pub fn semantic_type_regions(
    schema: &SchemaRoot,
    source_map: &SchemaSourceMap,
) -> Vec<SemanticTypeRegion> {
    let mut regions = Vec::new();
    match schema {
        SchemaRoot::Single(shape) => {
            collect_semantic_type_regions(
                shape,
                &SchemaSourcePath::root(),
                source_map,
                &mut regions,
            );
        }
        SchemaRoot::Union(arms) => {
            for (index, arm) in arms.iter().enumerate() {
                if let SchemaArm::Inline(shape) = arm {
                    collect_semantic_type_regions(
                        shape,
                        &SchemaSourcePath::root().union_arm(index),
                        source_map,
                        &mut regions,
                    );
                }
            }
        }
    }
    regions
}

/// Complete definitions from both the export and its local type table.
pub fn standalone_type_regions(model: &StandaloneSchemaDocument) -> Vec<SemanticTypeRegion> {
    let mut regions = model.schema().map_or_else(Vec::new, |schema| semantic_type_regions(schema, &model.source_map));
    if let (Some(types), Some(source_map)) = (&model.local_types, &model.local_type_source_map) {
        regions.extend(semantic_type_regions(&SchemaRoot::Single(types.clone()), source_map));
    }
    regions
}

fn collect_semantic_type_regions(
    shape: &SchemaShape,
    parent: &SchemaSourcePath,
    source_map: &SchemaSourceMap,
    regions: &mut Vec<SemanticTypeRegion>,
) {
    for (name, definition) in shape_definitions(shape) {
        let path = parent.property(&name);
        if let (Some(key_span), Some(definition_span)) = (
            source_map.spans(&path, SchemaSpanKind::MappingKey).first(),
            source_map.spans(&path, SchemaSpanKind::Definition).first(),
        ) {
            regions.push(SemanticTypeRegion {
                kind: MetaSchemaKind::TypeDefinition,
                name: name.clone(),
                path: path.clone(),
                key_span: key_span.clone(),
                definition_span: definition_span.clone(),
                definition: definition.clone(),
            });
        }

        for (index, atom) in atoms(definition).iter().enumerate() {
            let TypeExpr::InlineObject(nested) = &atom.ty else {
                continue;
            };
            let nested_path = if matches!(definition, PropertyDef::Union(_)) {
                path.union_arm(index)
            } else {
                path.clone()
            };
            collect_semantic_type_regions(nested, &nested_path, source_map, regions);
        }
    }
}

/// Every complete definition on a shape, paired with the authored mapping key
/// the schema source map indexes it under.
///
/// Literal properties and pattern keys are stored on separate
/// [`SchemaShape`] fields, but the source projector records both under the
/// verbatim authored key, so a region walk that reads only `properties` would
/// silently drop every `<string>` / `<starting::…>` definition.
fn shape_definitions(shape: &SchemaShape) -> Vec<(String, &PropertyDef)> {
    shape
        .properties
        .iter()
        .map(|(name, definition)| (name.clone(), definition))
        .chain(
            shape
                .pattern_keys
                .iter()
                .map(|pattern| (pattern_key_source(&pattern.key), &pattern.def)),
        )
        .collect()
}

/// The `<…>` mapping key a pattern key was authored as.
fn pattern_key_source(key: &PatternKey) -> String {
    match key {
        PatternKey::CatchAll => "<string>".to_string(),
        PatternKey::Starting(prefix) => format!("<starting::{prefix}>"),
        PatternKey::Ending(suffix) => format!("<ending::{suffix}>"),
        PatternKey::Pattern(regex) => format!("<pattern::{regex}>"),
    }
}

/// Whether `offset` falls inside a complete definition of an activated
/// standalone schema document.
///
/// Pattern keys are authored as `<starting::…>`, `<ending::…>`, and
/// `<pattern::…>`, which are also well-formed CommonMark autolinks. The
/// substrate reads a standalone YAML buffer as Markdown like any other, so
/// without this test it claims those keys as links before the schema layer is
/// ever asked.
pub fn standalone_semantic_region_covers(state: &SchemaAuthoringState, offset: usize) -> bool {
    let SchemaAuthoringState::Standalone { model: Some(model), .. } = state else {
        return false;
    };
    standalone_type_regions(model)
        .iter()
        .any(|region| region.key_span.contains(&offset) || region.definition_span.contains(&offset))
}

/// Parsed schema-authoring state attached to a [`super::DocumentOverlay`].
#[derive(Debug, Clone)]
pub enum SchemaAuthoringState {
    /// No effective semantic type or standalone content envelope activates.
    Inactive,
    /// Semantic meta-type values in Markdown frontmatter.
    Frontmatter(Vec<FrontmatterSchemaValue>),
    /// A standalone pure or tagged SimplifiedSchema authoring document.
    Standalone {
        /// Envelope claimed by the current buffer.
        envelope: StandaloneSchemaEnvelope,
        /// Fresh or retained last-good semantic model and structural source map.
        model: Option<Arc<StandaloneSchemaDocument>>,
        /// Whether `model` belongs to an earlier valid buffer version.
        stale: bool,
        /// Parse failure owned by the current buffer.
        error: Option<Arc<SchemaError>>,
    },
}

/// Builds typed frontmatter activation from the effective schema.
pub fn frontmatter_authoring(
    ast: Option<&FrontmatterAst>,
    outcome: &SchemaOutcome,
) -> SchemaAuthoringState {
    let Some(ast) = ast else {
        return SchemaAuthoringState::Inactive;
    };
    let shape = effective_shape(outcome);
    let definitions = outcome_definitions(outcome);
    let mut values = Vec::new();
    for (index, entry) in ast.entries().iter().enumerate() {
        // Sequence interiors belong to the value that owns the sequence: the
        // semantic parsers locate them through `locate_schema_value`, so an item
        // is never a semantic value of its own.
        if ast.is_in_sequence(index) {
            continue;
        }
        // The authored key chain, not `dotted.split('.')`: a property named
        // `build.target` is one key, and splitting it would look up a nested
        // `build` → `target` path that does not exist, silently dropping the
        // property's declared semantic meta-type.
        let path = ast.key_path_at(index);
        // A YAML document's `$schema` selected by its `kind` is data, typed
        // by the definition like any other property.
        let schema_reference = ast.schema_entry().is_some();
        if schema_reference && path.len() > 1 && path[0] == "$schema" {
            continue;
        }
        let (kinds, table) = if schema_reference && path == ["$schema"] {
            (vec![MetaSchemaKind::Schema], false)
        } else {
            with_def_at_path(&shape, &path, definitions, |definition| {
                (meta_schema_kinds(definition, definitions), is_schema_table(definition, definitions))
            })
            .unwrap_or_default()
        };
        if !kinds.is_empty() {
            values.push(FrontmatterSchemaValue {
                pointer: entry.pointer.clone(),
                kinds,
                table,
                value_span: entry.value_span.clone(),
            });
        }
    }
    if values.is_empty() {
        SchemaAuthoringState::Inactive
    } else {
        SchemaAuthoringState::Frontmatter(values)
    }
}

/// Returns the standalone envelope lexically claimed by the current text.
///
/// This recognizes only top-level YAML mapping entries, in either block or
/// flow presentation — the authoritative parser
/// ([`parse_standalone_schema_document`](simplified_schema::parse_standalone_schema_document))
/// accepts a mapping regardless of presentation, so a claim that saw only
/// block style would drop the retained model of a flow-authored document at
/// the first malformed keystroke.
///
/// A real YAML parse is unavailable here by construction: this runs on text
/// that is *already known* to be unparseable, on every keystroke. The
/// recognizer is therefore lexical — one linear scan, no backtracking — and
/// tolerant of truncated or otherwise broken input. It still refuses ordinary
/// YAML and raw JSON Schema, which carry a top-level key the informal
/// envelope does not admit
/// ([`StandaloneSchemaEnvelope::admits_top_level_key`]) and never carry
/// `kind: schema` or `kind: yaml-schema`. A whole YAML document is a schema
/// document only by its `kind`, so only the `Tagged`, `YamlSchema`, and
/// callable catalog (`expression-schema`, `mutation-schema`) claims serve it;
/// the informal (`Pure`) claim serves other buffers alone.
pub fn standalone_envelope_claim(text: &str) -> Option<StandaloneSchemaEnvelope> {
    let top_level = match flow_mapping_start(text) {
        Some(start) => flow_top_level_entries(&text[start + 1..]),
        None => block_top_level_entries(text),
    };
    let kind = top_level
        .iter()
        .find(|(key, _)| key == "kind")
        .and_then(|(_, value)| lexical_scalar(value));
    match kind.as_deref() {
        Some("schema") => return Some(StandaloneSchemaEnvelope::Tagged),
        Some("yaml-schema") => return Some(StandaloneSchemaEnvelope::YamlSchema),
        Some("expression-schema") => return Some(StandaloneSchemaEnvelope::ExpressionSchema),
        Some("mutation-schema") => return Some(StandaloneSchemaEnvelope::MutationSchema),
        _ => {}
    }
    (top_level.iter().any(|(key, _)| key == "$schema")
        && top_level
            .iter()
            .all(|(key, _)| StandaloneSchemaEnvelope::Pure.admits_top_level_key(key)))
    .then_some(StandaloneSchemaEnvelope::Pure)
}

/// Top-level implicit or explicit pairs of a block mapping.
fn block_top_level_entries(text: &str) -> Vec<(String, String)> {
    let mut entries = Vec::new();
    let mut quote: Option<char> = None;
    let mut explicit_key = None;
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        // A line typed while a top-level quoted scalar is still open is that
        // scalar's continuation, not a mapping entry: `description: 'multi`
        // followed by a literal `kind: schema` line is one ordinary key, and
        // reading the continuation as structure would tag the document as an
        // envelope the authoritative parser refuses. Only such an already-open
        // continuation advances cross-line quote state.
        if quote.is_some() {
            advance_quote_state(line, &mut quote);
            continue;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed == "---" || trimmed == "..." {
            continue;
        }
        // An indented line is nested payload, never a top-level entry. With no
        // top-level quote open it must not advance quote state either: a quote
        // inside the nested value (`  title: foo-"bar`) is that value's own
        // business, and letting it open top-level quote state would swallow the
        // following top-level key and drop a genuine envelope's retained model.
        if line.chars().next().is_some_and(char::is_whitespace) {
            continue;
        }
        if let Some(key) = explicit_key.take() {
            let Some(value) = explicit_indicator_content(line, ':') else {
                continue;
            };
            advance_quote_state(value, &mut quote);
            entries.push((key, value.trim().to_string()));
            continue;
        }
        if let Some(key) = explicit_indicator_content(line, '?') {
            explicit_key = lexical_scalar(key.trim());
            continue;
        }
        // A top-level line advances quote state so its own value may open a
        // multi-line quoted scalar (`description: "multi`) whose following
        // continuation lines close it.
        advance_quote_state(line, &mut quote);
        let Some(colon) = mapping_separator(line, false) else {
            continue;
        };
        let (key, value) = (&line[..colon], &line[colon + 1..]);
        let Some(key) = lexical_scalar(key.trim()) else {
            continue;
        };
        entries.push((key, value.trim().to_string()));
    }
    entries
}

fn explicit_indicator_content(source: &str, indicator: char) -> Option<&str> {
    let rest = source.strip_prefix(indicator)?;
    (rest.is_empty() || rest.starts_with(char::is_whitespace)).then_some(rest.trim_start())
}

/// Advances quoted-scalar state by one character taken from inside an active
/// quoted scalar.
///
/// Two YAML rules a "the same quote character closes it" scan gets wrong, both
/// of which let an authored quote escape its scalar and expose the commas and
/// colons the recognizer treats as structure:
///
/// - inside a double-quoted scalar `\` escapes the next character, so `\"` is
///   not a terminator;
/// - inside a single-quoted scalar `\` is *not* an escape, but `''` denotes a
///   literal `'`.
///
/// ## Returns
///
/// Whether `next` was absorbed as the second half of a `''` pair. A caller
/// echoing its input must then consume and echo that character too, so the
/// scalar is kept verbatim.
fn step_quoted(
    quote: &mut Option<char>,
    escaped: &mut bool,
    ch: char,
    next: Option<char>,
) -> bool {
    let Some(open) = *quote else {
        return false;
    };
    if *escaped {
        *escaped = false;
    } else if open == '"' && ch == '\\' {
        *escaped = true;
    } else if ch == open {
        if open == '\'' && next == Some('\'') {
            return true;
        }
        *quote = None;
    }
    false
}

/// Advances cross-line quoted-scalar state by one physical line of a block
/// mapping.
///
/// A quote character opens a scalar only where a scalar may begin — line start,
/// or immediately after a structural indicator for the active presentation
/// (see [`is_scalar_boundary`]). Elsewhere it is ordinary text: the plain
/// scalars `don't`, `foo-"bar`, and `foo{ "bar` must not open a quote that
/// swallows every following line and drops a genuine envelope's retained
/// model. A flow collection opened at a block node boundary switches to flow
/// semantics until its matching delimiter closes.
fn advance_quote_state(line: &str, quote: &mut Option<char>) {
    let mut chars = line.chars().peekable();
    let mut escaped = false;
    let mut at_scalar_start = true;
    let mut previous_space = true;
    let mut presentation = ScalarPresentation::Block;
    let mut flow_depth = 0usize;
    let mut after_node = false;
    while let Some(ch) = chars.next() {
        if quote.is_some() {
            if step_quoted(quote, &mut escaped, ch, chars.peek().copied()) {
                chars.next();
            }
            after_node = quote.is_none();
            continue;
        }
        match ch {
            '#' if previous_space => return,
            '\'' | '"' if at_scalar_start => *quote = Some(ch),
            '{' | '[' if presentation == ScalarPresentation::Flow || at_scalar_start => {
                presentation = ScalarPresentation::Flow;
                flow_depth += 1;
            }
            '}' | ']' if presentation == ScalarPresentation::Flow => {
                flow_depth = flow_depth.saturating_sub(1);
                if flow_depth == 0 {
                    presentation = ScalarPresentation::Block;
                }
            }
            _ => {}
        }
        previous_space = ch.is_whitespace();
        at_scalar_start = is_scalar_boundary(
            ch,
            at_scalar_start,
            after_node,
            chars.peek().copied(),
            presentation,
        ) || (at_scalar_start && previous_space);
        if !previous_space {
            after_node = matches!(ch, '}' | ']');
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ScalarPresentation {
    Block,
    Flow,
}

/// Whether `ch` is a structural indicator that begins a fresh scalar position,
/// judged by the current scalar position and the character `next` that follows
/// it.
///
/// YAML indicators are context-sensitive. `-` is structural only when it is
/// already at a scalar boundary and is followed by whitespace or end of line;
/// a mid-token `-` remains plain-scalar content even when whitespace follows
/// it. `[`, `{`, and `,` begin scalar positions only in flow presentation; in
/// block presentation they are content once a plain scalar has begun.
///
/// `:` is a mapping value indicator when whitespace or end of line follows it.
/// In flow presentation it is one also when a flow indicator follows it, or
/// when it does not continue a plain scalar: `after_node` says it directly
/// follows a quoted scalar or closed collection (`{"a":1}`). Elsewhere it is
/// plain-scalar content, as in `a:'b` or `http://x`, so the quote after it
/// stays content too.
fn is_scalar_boundary(
    ch: char,
    at_scalar_start: bool,
    after_node: bool,
    next: Option<char>,
    presentation: ScalarPresentation,
) -> bool {
    match ch {
        '[' | '{' | ',' => presentation == ScalarPresentation::Flow,
        '-' => at_scalar_start && next.is_none_or(char::is_whitespace),
        ':' => {
            next.is_none_or(char::is_whitespace)
                || (presentation == ScalarPresentation::Flow
                    && (at_scalar_start
                        || after_node
                        || next.is_some_and(|next| matches!(next, ',' | '[' | ']' | '{' | '}'))))
        }
        _ => false,
    }
}

/// Byte offset of the `{` opening a whole-document flow mapping, skipping
/// leading blank lines, comments, and document markers. `None` when the first
/// content is anything else, which leaves block scanning in charge.
fn flow_mapping_start(text: &str) -> Option<usize> {
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed == "---" || trimmed == "..." {
            offset += line.len();
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        return trimmed.starts_with('{').then_some(offset + indent);
    }
    None
}

/// Top-level `key: value` entries of a flow mapping. `inner` starts
/// immediately after the opening `{`.
///
/// Only a depth-0 `,` and a depth-0 `:` that YAML reads as a value indicator
/// (see [`is_scalar_boundary`]) delimit entries, so nested flow collections and
/// quoted scalars (which is where a raw JSON Schema hides its `://` and its
/// commas) cannot be mistaken for top-level structure. A quote opens such a
/// scalar only at a YAML scalar boundary; a quote embedded in plain content is
/// inert. Unterminated input yields whatever entries were complete, which is
/// exactly what a mid-edit buffer needs.
fn flow_top_level_entries(inner: &str) -> Vec<(String, String)> {
    let mut entries = Vec::new();
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut in_comment = false;
    let mut at_scalar_start = true;
    let mut previous_space = true;
    let mut key: Option<String> = None;
    let mut token = String::new();
    let mut escaped = false;
    let mut after_node = false;
    let mut chars = inner.chars().peekable();

    while let Some(ch) = chars.next() {
        if in_comment {
            if ch == '\n' {
                in_comment = false;
                previous_space = true;
            }
            continue;
        }
        if quote.is_some() {
            token.push(ch);
            if step_quoted(&mut quote, &mut escaped, ch, chars.peek().copied())
                && let Some(doubled) = chars.next()
            {
                token.push(doubled);
            }
            at_scalar_start = false;
            previous_space = false;
            after_node = quote.is_none();
            continue;
        }
        let mut structural_value_boundary = false;
        let boundary = is_scalar_boundary(
            ch,
            at_scalar_start,
            after_node,
            chars.peek().copied(),
            ScalarPresentation::Flow,
        );
        match ch {
            '\'' | '"' if at_scalar_start => {
                token.push(ch);
                quote = Some(ch);
                escaped = false;
            }
            '#' if previous_space => in_comment = true,
            '{' | '[' => {
                depth += 1;
                token.push(ch);
            }
            '}' | ']' if depth > 0 => {
                depth -= 1;
                token.push(ch);
            }
            // The outermost `}` closes the mapping; anything after it belongs
            // to a second document and is not this envelope's business.
            '}' => {
                push_flow_entry(&mut entries, &mut key, &mut token);
                break;
            }
            ':' if boundary && depth == 0 && key.is_none() => {
                key = Some(std::mem::take(&mut token));
                structural_value_boundary = true;
            }
            ',' if depth == 0 => push_flow_entry(&mut entries, &mut key, &mut token),
            _ => token.push(ch),
        }
        previous_space = ch.is_whitespace();
        at_scalar_start =
            structural_value_boundary || boundary || (at_scalar_start && previous_space);
        if !previous_space {
            after_node = matches!(ch, '}' | ']');
        }
    }
    push_flow_entry(&mut entries, &mut key, &mut token);
    entries
}

/// Records one flow entry and resets the scanner's per-entry state. A fragment
/// with no `:` separator, or whose key is not a readable scalar, is dropped
/// rather than guessed at — over-claiming here would activate DMLS on text the
/// authoritative parser would refuse.
fn push_flow_entry(
    entries: &mut Vec<(String, String)>,
    key: &mut Option<String>,
    token: &mut String,
) {
    let value = std::mem::take(token);
    let Some(key) = key.take() else {
        return;
    };
    if let Some(key) = lexical_scalar(key.trim()) {
        entries.push((key, value.trim().to_string()));
    }
}

fn lexical_scalar(source: &str) -> Option<String> {
    let value: serde_yaml_ng::Value = serde_yaml_ng::from_str(source).ok()?;
    value.as_str().map(str::to_string)
}

/// A cursor's structural position inside a YAML **flow** collection.
///
/// Block presentation hands a cursor its key and its ancestry through line
/// indentation. A flow collection has neither: `{$schema: {title: string}}` is
/// one line at column zero. The authoritative parser accepts both
/// presentations, so the capabilities that locate a cursor must too.
pub(crate) struct FlowCursor {
    /// Document byte offset of the delimiter opening the *outermost* flow
    /// collection. A flow value can be the value of an ordinary block key, so
    /// the block ancestry above this offset remains the caller's to resolve
    /// with the same block helpers it already uses.
    pub(crate) root_start: usize,
    /// Mapping keys enclosing the cursor *within* the flow collection,
    /// outermost first. Sequences are transparent: like a block `- ` item they
    /// contribute nesting but no key.
    pub(crate) ancestors: Vec<String>,
    /// The key whose value the cursor is authoring.
    pub(crate) key: String,
    /// Document byte offset where that value's authored text begins.
    pub(crate) value_start: usize,
}

/// One enclosing flow collection.
struct FlowFrame {
    /// Byte offset of the `{` or `[` that opened it.
    start: usize,
    /// Whether it is a mapping (`{`) rather than a sequence (`[`).
    mapping: bool,
    /// The key this collection is the value of. `None` at the flow root and for
    /// a collection authored as a sequence element.
    label: Option<String>,
    /// The key whose value is currently being authored, once its `:` was read.
    key: Option<String>,
    /// Where that value's text begins, once a non-space character was typed.
    value_start: Option<usize>,
}

/// Locates a cursor inside a flow collection, or `None` when `offset` is in
/// ordinary block context (where indentation already answers the question).
///
/// A real parse is unavailable by construction — this runs on every keystroke,
/// including on text that does not parse — so the walk is lexical, linear, and
/// shares its quoted-scalar rules with [`standalone_envelope_claim`]'s scanner.
/// A delimiter only opens a collection where a YAML scalar may begin, so a `{`
/// inside a plain scalar (`title: a {b`) is text rather than structure.
///
/// The cursor's own value text is deliberately *not* interpreted here: the
/// innermost enclosing mapping entry is reported whole, so the union arms,
/// inline objects, and constraint lists inside it stay the business of the
/// shared tolerant type-expression cursor authority.
pub(crate) fn flow_value_cursor(text: &str, offset: usize) -> Option<FlowCursor> {
    let frames = flow_frames(text, offset)?;
    let root_start = frames.first()?.start;
    // Sequences carry no key of their own, so a cursor in one is authoring the
    // value of the nearest enclosing mapping entry — the same reading block
    // presentation gives `key: [a, b`.
    let mapping = frames.iter().rposition(|frame| frame.mapping)?;
    let frame = &frames[mapping];
    Some(FlowCursor {
        root_start,
        ancestors: frames[..=mapping].iter().filter_map(|f| f.label.clone()).collect(),
        key: frame.key.clone()?,
        value_start: frame.value_start.unwrap_or(offset),
    })
}

/// The offset of the `[` opening a flow sequence that holds `offset` and is
/// itself a block value (no flow mapping encloses it), however many lines
/// it spans; `None` elsewhere. [`flow_value_cursor`] has no key to report
/// for such a cursor, which belongs to the block key above the bracket.
pub(crate) fn block_flow_sequence_start(text: &str, offset: usize) -> Option<usize> {
    let frames = flow_frames(text, offset)?;
    let root = frames.first()?;
    (!frames.iter().any(|frame| frame.mapping)).then_some(root.start)
}

/// The flow collections enclosing `offset`, outermost first.
fn flow_frames(text: &str, offset: usize) -> Option<Vec<FlowFrame>> {
    let prefix = text.get(..offset)?;
    let mut frames: Vec<FlowFrame> = Vec::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut in_comment = false;
    let mut at_scalar_start = true;
    let mut previous_space = true;
    let mut after_node = false;
    let mut token = String::new();
    let mut chars = prefix.char_indices().peekable();

    while let Some((index, ch)) = chars.next() {
        if in_comment {
            if ch == '\n' {
                in_comment = false;
                previous_space = true;
                at_scalar_start = true;
            }
            continue;
        }
        if quote.is_some() {
            token.push(ch);
            let next = chars.peek().map(|(_, ch)| *ch);
            if step_quoted(&mut quote, &mut escaped, ch, next)
                && let Some((_, doubled)) = chars.next()
            {
                token.push(doubled);
            }
            previous_space = false;
            at_scalar_start = false;
            after_node = quote.is_none();
            continue;
        }
        let indicator = ch == ':'
            && is_scalar_boundary(
                ch,
                at_scalar_start,
                after_node,
                chars.peek().map(|(_, next)| *next),
                ScalarPresentation::Flow,
            );
        match ch {
            '#' if previous_space => in_comment = true,
            '\'' | '"' if at_scalar_start => {
                note_flow_value_start(&mut frames, index);
                quote = Some(ch);
                escaped = false;
                token.push(ch);
            }
            '{' | '[' if at_scalar_start => {
                note_flow_value_start(&mut frames, index);
                let label = frames
                    .last()
                    .filter(|frame| frame.mapping)
                    .and_then(|frame| frame.key.clone());
                frames.push(FlowFrame {
                    start: index,
                    mapping: ch == '{',
                    label,
                    key: None,
                    value_start: None,
                });
                token.clear();
            }
            '}' | ']' => {
                frames.pop();
                token.clear();
            }
            ':' if indicator
                && frames.last().is_some_and(|frame| frame.mapping && frame.key.is_none()) =>
            {
                let key = lexical_scalar(token.trim())
                    .unwrap_or_else(|| token.trim().to_string());
                let frame = frames.last_mut().expect("guarded above");
                frame.key = Some(key);
                frame.value_start = None;
                token.clear();
            }
            ',' if !frames.is_empty() => {
                let frame = frames.last_mut().expect("guarded above");
                frame.key = None;
                frame.value_start = None;
                token.clear();
            }
            _ => {
                if !ch.is_whitespace() {
                    note_flow_value_start(&mut frames, index);
                }
                token.push(ch);
            }
        }
        previous_space = ch.is_whitespace();
        at_scalar_start = indicator
            || matches!(ch, ',' | '-' | '[' | '{')
            || (at_scalar_start && previous_space);
        if !previous_space {
            after_node = matches!(ch, '}' | ']');
        }
    }

    Some(frames)
}

fn note_flow_value_start(frames: &mut [FlowFrame], index: usize) {
    if let Some(frame) = frames.last_mut()
        && frame.key.is_some()
        && frame.value_start.is_none()
    {
        frame.value_start = Some(index);
    }
}

/// The document's editor property shape (see
/// [`EffectiveSchema::property_shape`]), without discriminant narrowing: a
/// root `$schema` union contributes every inline arm's properties, merged.
fn effective_shape(outcome: &SchemaOutcome) -> SchemaShape {
    match outcome {
        SchemaOutcome::Ready(Some(bundle)) => {
            bundle.effective.property_shape(&bundle.extension_shapes, &Value::Null)
        }
        _ => effective_property_shape(&[], None, &Value::Null),
    }
}

/// Where a [`TypeExpr::Ref`] in the outcome's shape is looked up: the
/// bundle's definitions, or none when no schema was assembled.
fn outcome_definitions(outcome: &SchemaOutcome) -> &dyn DefinitionLookup {
    match outcome {
        SchemaOutcome::Ready(Some(bundle)) => bundle.as_ref(),
        _ => &NoDefinitions,
    }
}

fn merge_shape(base: &mut SchemaShape, incoming: &SchemaShape) {
    for (name, definition) in &incoming.properties {
        let definition = match base.properties.get(name) {
            Some(existing) => merge_defs(existing, definition),
            None => definition.clone(),
        };
        base.properties.insert(name.clone(), definition);
    }
}

/// Reads the definition at a key path, descending each ancestor's merged
/// inline-object alternatives and opening one recursive reference per step.
///
/// `read` borrows the definition because it may live in a merge that lasts
/// only as long as the walk.
fn with_def_at_path<R>(
    shape: &SchemaShape,
    path: &[&str],
    definitions: &dyn DefinitionLookup,
    read: impl FnOnce(&PropertyDef) -> R,
) -> Option<R> {
    let (key, rest) = path.split_first()?;
    let definition = shape.properties.get(*key)?;
    if rest.is_empty() {
        return Some(read(definition));
    }
    with_def_at_path(&*inline_shape(definition, definitions)?, rest, definitions, read)
}

/// The properties of a definition's inline objects: one object borrowed as
/// authored, several merged in alternative order.
fn inline_shape<'a>(
    definition: &'a PropertyDef,
    definitions: &'a dyn DefinitionLookup,
) -> Option<Cow<'a, SchemaShape>> {
    let mut shapes = alternatives(definition, definitions).into_iter().filter_map(|atom| match &atom.ty {
        TypeExpr::InlineObject(shape) => Some(shape),
        _ => None,
    });
    let first = shapes.next()?;
    let Some(second) = shapes.next() else {
        return Some(Cow::Borrowed(first));
    };
    let mut merged = SchemaShape::default();
    for shape in [first, second].into_iter().chain(shapes) {
        merge_shape(&mut merged, shape);
    }
    Some(Cow::Owned(merged))
}

fn merge_defs(existing: &PropertyDef, incoming: &PropertyDef) -> PropertyDef {
    let mut merged = atoms(existing).to_vec();
    for atom in atoms(incoming) {
        if !merged.contains(atom) {
            merged.push(atom.clone());
        }
    }
    if merged.len() == 1 {
        PropertyDef::Single(merged.remove(0))
    } else {
        PropertyDef::Union(merged)
    }
}

fn meta_schema_kinds(definition: &PropertyDef, definitions: &dyn DefinitionLookup) -> Vec<MetaSchemaKind> {
    let mut kinds = Vec::new();
    for atom in alternatives(definition, definitions) {
        let kind = match atom.ty {
            TypeExpr::Primitive(SimplifiedType::TypeDefinition) => MetaSchemaKind::TypeDefinition,
            TypeExpr::Primitive(SimplifiedType::Schema) => MetaSchemaKind::Schema,
            // A pending template type activates no schema authoring: whether
            // it returns `type-definition` or `schema` is unknown until it
            // resolves, and a resolved schema serves the returned type.
            TypeExpr::Slot(_) => continue,
            _ => continue,
        };
        if !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }
    kinds
}

/// Whether `definition` has a `schema` arm and every one carries `mapping`.
fn is_schema_table(definition: &PropertyDef, definitions: &dyn DefinitionLookup) -> bool {
    let mut schema_arms = alternatives(definition, definitions)
        .into_iter()
        .filter(|atom| matches!(atom.ty, TypeExpr::Primitive(SimplifiedType::Schema)))
        .peekable();
    schema_arms.peek().is_some()
        && schema_arms.all(|atom| atom.constraints.iter().any(|constraint| matches!(constraint, Constraint::Mapping)))
}

fn atoms(definition: &PropertyDef) -> &[PropertyAtom] {
    match definition {
        PropertyDef::Single(atom) => std::slice::from_ref(atom),
        PropertyDef::Union(atoms) => atoms,
    }
}

/// The value alternatives of a definition, as the library's
/// [`resolved_alternatives`] reads them: union-typed references replaced by
/// their arms, and a recursive reference at the top of the definition by its
/// definition's alternatives (one level, never the closure).
fn alternatives<'a>(definition: &'a PropertyDef, definitions: &'a dyn DefinitionLookup) -> Vec<&'a PropertyAtom> {
    resolved_alternatives(definition, definitions)
        .into_iter()
        .map(|alternative| alternative.atom)
        .collect()
}

/// The assembled schema for one document: the effective schema plus the
/// frontmatter JSON it validates (both derived from the same parsed document,
/// so diagnostics never re-parse).
#[derive(Clone)]
pub struct SchemaBundle {
    /// The document kind's contract, or the layered Markdown schema.
    pub effective: EffectiveSchema,
    /// Non-fatal findings discovered while resolving referenced schemas.
    pub advisories: Vec<SchemaAdvisory>,
    /// The document's frontmatter as JSON. On the ordinary Markdown route,
    /// `$schema` is a control key and is stripped.
    pub frontmatter_json: Value,
    /// Whether the kind's schema validates the frontmatter as data.
    pub(crate) standalone_kind: bool,
    /// The SimplifiedSchema shapes of the matched extension baselines.
    ///
    /// `effective.simplified` carries only the document's own `$schema`, and
    /// the effective schema's trigger shapes only the matching trigger
    /// payloads; the extension shapes are kept separately so completion and
    /// hover can offer extension-declared keys even when the document has no
    /// `$schema` of its own. [`EffectiveSchema::property_shape`] layers all
    /// three.
    pub extension_shapes: Vec<SchemaShape>,
    /// Extension-baseline dependency files (each matched extension's own path
    /// plus its imports/examples), sorted and deduplicated. These are NOT on
    /// `effective.dependencies()` because extension baselines are merged into the
    /// baseline JSON schema *before* the effective schema is assembled, so their
    /// edges never reach [`EffectiveSchema::dependencies`]. The overlay cache
    /// content-hashes them alongside the effective dependencies so editing a
    /// configured extension baseline (or a type it imports) invalidates the
    /// cached bundle.
    pub extension_dependencies: Vec<PathBuf>,
    /// The recursive definitions the matched extension baselines' shapes
    /// reach, one table per entry of [`Self::extension_shapes`] that has any.
    ///
    /// The extensions are merged into the baseline JSON before the effective
    /// schema exists, so [`EffectiveSchema::definition`] cannot see these
    /// tables; the bundle's [`DefinitionLookup`] searches them after it.
    pub extension_definitions: Vec<Arc<DefinitionTable>>,
    /// Whether a layer of the effective schema is a template whose slots
    /// were resolved (served from the slot worker's pinned snapshot).
    pub templated: bool,
    /// The same document assembled under the editor's compatibility
    /// projection, which stores only named types used at two or more
    /// authored sites: what hover presents
    /// ([`DocumentOverlay::presentation`](super::DocumentOverlay::presentation)).
    /// Completion labels, validation, and diagnostics read this bundle;
    /// completion's type details read the projection. `None` when
    /// this bundle stores no definition (the projection would equal it) or
    /// the projection failed.
    pub presentation: Option<Arc<SchemaBundle>>,
}

impl SchemaBundle {
    /// Whether any layer stores a definition, so the compatibility
    /// projection of the same inputs can differ from this bundle.
    pub(crate) fn stores_definitions(&self) -> bool {
        !self.effective.layered_definitions().is_empty() || !self.extension_definitions.is_empty()
    }
}

/// How [`assemble`] treats a template layer.
#[derive(Clone, Copy)]
pub(crate) enum SlotUse<'a> {
    /// No session: a template stays [`SchemaError::UnresolvedSlots`].
    None,
    /// Serve only what `session` already pinned (the request path: nothing
    /// is evaluated, nothing a slot names is read).
    Pins(&'a Arc<darkmatter::markdown::schemas::slots::SlotSession>),
    /// Resolve through `session` (the slot worker).
    Resolve(&'a Arc<darkmatter::markdown::schemas::slots::SlotSession>),
}

/// Every [`TypeExpr::Ref`] an editor walk meets in the bundle's shapes is
/// opened here: the effective schema's tables (document `$schema` and matched
/// trigger payloads), then the extension tables. Each call opens exactly one
/// definition, so a walk sees only the definitions its cursor path reaches.
impl DefinitionLookup for SchemaBundle {
    fn lookup_definition(&self, key: &DefKey) -> Option<&Definition> {
        crate::work_counters::note_definition_lookup(key);
        self.effective
            .definition(key)
            .or_else(|| self.extension_definitions.iter().find_map(|table| table.get(key)))
    }
}

/// The lookup for a document with no assembled schema: every reference
/// offers nothing.
pub(crate) struct NoDefinitions;

impl DefinitionLookup for NoDefinitions {
    fn lookup_definition(&self, _key: &DefKey) -> Option<&Definition> {
        None
    }
}

/// Why [`assemble`] produced no bundle.
#[derive(Debug)]
pub(crate) struct AssemblyError {
    /// The cause shares the representation used by the overlay and slot cache.
    pub(crate) error: Arc<SchemaError>,
    /// The document layer of a schema whose slots are unresolved
    /// ([`SchemaError::UnresolvedSlots`]), which types expression sites
    /// until a snapshot is served; `None` for every other failure and for a
    /// document layer with no SimplifiedSchema root.
    pub(crate) template: Option<Arc<DocumentTemplate>>,
}

impl From<SchemaError> for AssemblyError {
    fn from(error: SchemaError) -> Self {
        Self { error: Arc::new(error), template: None }
    }
}

/// Assembles the effective schema for a document.
///
/// ## Returns
///
/// `Ok(Some(bundle))` for every document with frontmatter (the base baseline
/// always applies); `Ok(None)` only when the document has no frontmatter map.
///
/// ## Errors
///
/// Propagates [`SchemaError`] ([`AssemblyError::error`]) from extension loading, baseline merging, `$schema`
/// resolution, or validator construction so the caller can range a
/// `dm.schema.prepare` / `dm.schema.invalid_schema_shape` diagnostic. A
/// template left unresolved is [`SchemaError::UnresolvedSlots`] with its
/// [`AssemblyError::template`].
#[allow(clippy::too_many_arguments)]
pub(crate) fn assemble(
    doc_path: &Path,
    document_text: &str,
    config: &DmlsConfig,
    workspace_roots: &[PathBuf],
    trigger_registry: Option<TriggerRegistry>,
    registered_hosts: Option<&Arc<darkmatter::config::registration::RegisteredHosts>>,
    file_context: &FileResolutionContext,
    slots: SlotUse<'_>,
) -> Result<Option<SchemaBundle>, AssemblyError> {
    let md: Markdown = document_text.into();
    let md = md.with_source(ComposeSource::File(doc_path.to_path_buf()));
    if md.frontmatter().as_map().is_empty() && md.frontmatter().raw_source().is_none() {
        return Ok(None);
    }

    let schemas = DarkmatterSchemas::new(file_context.clone());
    let schemas = match registered_hosts {
        Some(hosts) => schemas.with_registered_hosts(Arc::clone(hosts)),
        None => schemas,
    };
    if let Some(effective) = schemas.prepare_registered_frontmatter_kind(&md)? {
        return Ok(Some(SchemaBundle {
            advisories: effective.advisories().to_vec(),
            effective,
            frontmatter_json: Value::Object(md.frontmatter().as_map().iter()
                .map(|(key, value)| (key.clone(), value.clone())).collect()),
            standalone_kind: true,
            extension_shapes: Vec::new(),
            extension_dependencies: Vec::new(),
            extension_definitions: Vec::new(),
            templated: false,
            presentation: None,
        }));
    }

    let combined =
        ValidationStage::Resolve.time(|| combined_baseline(doc_path, config, workspace_roots, file_context))?;
    let CombinedBaseline {
        baseline,
        extension_shapes,
        dependencies,
        extension_definitions,
    } = combined;
    // File values and `$schema` references resolve through the document's
    // repository context, as `md compose` from the repository root resolves
    // them.
    let mut schemas = ValidationStage::Resolve.time(|| match baseline {
        Some(baseline) => schemas.with_baseline_json_schema(baseline),
        None => schemas.with_darkmatter_baseline_json_schema(),
    })?;
    if let Some(registry) = trigger_registry {
        schemas = schemas.with_trigger_registry(registry);
    }
    schemas = match slots {
        SlotUse::None => schemas,
        SlotUse::Pins(session) => schemas.with_slot_session(Arc::clone(session)).with_slot_pins_only(true),
        SlotUse::Resolve(session) => schemas.with_slot_session(Arc::clone(session)),
    };

    let effective = match schemas.site_schema_for(&md)? {
        SiteSchema::Effective(effective) => effective,
        SiteSchema::Template { template, unresolved } => {
            return Err(AssemblyError {
                error: Arc::new(SchemaError::UnresolvedSlots(unresolved)),
                template: template.map(Arc::new),
            });
        }
    };
    match effective {
        Some(effective) => Ok(Some(SchemaBundle {
            advisories: effective.advisories().to_vec(),
            effective,
            frontmatter_json: frontmatter_json(&md),
            standalone_kind: false,
            extension_shapes,
            extension_dependencies: dependencies,
            extension_definitions,
            // Only a served snapshot can make a template assemble.
            templated: !matches!(slots, SlotUse::None) && !schemas.pending_templates_for(&md).is_empty(),
            presentation: None,
        })),
        None => Ok(None),
    }
}

/// A matched user-event template uses its declaration as data, while its
/// expressions read only event facts. Filename resemblance alone never
/// activates this authoring mode.
pub(crate) fn user_event_template_prefix(
    ctx: &crate::providers::DocumentContext<'_>,
) -> Option<String> {
    ctx.overlay?.user_event_template.clone()
}

/// The nearest workspace folder containing a document, which gates trigger
/// discovery (the schema roots themselves come from the document's context).
///
/// Documents outside all workspace folders intentionally return `None` and
/// never discover triggers.
pub fn trigger_boundary(doc_path: &Path, workspace_roots: &[PathBuf]) -> Option<PathBuf> {
    let workspace = workspace_roots
        .iter()
        .filter(|root| doc_path.starts_with(root))
        .max_by_key(|root| root.components().count())?;
    Some(workspace.clone())
}

/// The Darkmatter base baseline with matching extension baselines merged over
/// it, plus the matched extensions' SimplifiedSchema shapes and dependency
/// files.
struct CombinedBaseline {
    /// `None` retains the shared built-in baseline; `Some` is materialized only
    /// when an extension must be merged over it.
    baseline: Option<Value>,
    extension_shapes: Vec<SchemaShape>,
    dependencies: Vec<PathBuf>,
    extension_definitions: Vec<Arc<DefinitionTable>>,
}

/// The Darkmatter base baseline with every matching extension baseline merged
/// over it (extension wins over base; a later extension wins over an earlier),
/// alongside the matched extensions' SimplifiedSchema shapes.
fn combined_baseline(
    doc_path: &Path,
    config: &DmlsConfig,
    workspace_roots: &[PathBuf],
    context: &FileResolutionContext,
) -> Result<CombinedBaseline, SchemaError> {
    let mut baseline: Option<Value> = None;
    let mut shapes = Vec::new();
    let mut definitions = Vec::new();
    let mut dependencies: BTreeSet<PathBuf> = BTreeSet::new();
    for extension in config.schema.extensions.values() {
        if !extension_matches(doc_path, extension, workspace_roots) {
            continue;
        }
        let resolved = load_extension_schema(extension, workspace_roots, context)?;
        if let Some(SchemaRoot::Single(shape)) = &resolved.simplified {
            shapes.push(shape.clone());
            if !resolved.definitions.is_empty() {
                definitions.push(Arc::clone(&resolved.definitions));
            }
        }
        // The extension file's own path (via `referenced_files`, since
        // `load_extension_schema` resolves a `Value::String(path)`) plus the
        // types it imports and examples it references are dependency edges the
        // overlay cache must hash — they never reach `effective.dependencies()`
        // because the extension is merged into the baseline before assembly.
        dependencies.extend(resolved.referenced_files.iter().cloned());
        dependencies.extend(resolved.imports.iter().cloned());
        dependencies.extend(resolved.examples.iter().cloned());
        // `merge_baseline(under, over)` lets `over` win — the extension
        // overrides the base, matching compose's layering.
        let lower = baseline
            .as_ref()
            .unwrap_or_else(|| darkmatter_base_json_schema_ref());
        baseline = Some(merge_baseline(lower, resolved.json_schema)?);
    }
    Ok(CombinedBaseline {
        baseline,
        extension_shapes: shapes,
        dependencies: dependencies.into_iter().collect(),
        extension_definitions: definitions,
    })
}

/// Loads one extension's SimplifiedSchema (or JSON Schema) file.
fn load_extension_schema(
    extension: &SchemaExtensionConfig,
    workspace_roots: &[PathBuf],
    context: &FileResolutionContext,
) -> Result<simplified_schema::resolve::ResolvedSchema, SchemaError> {
    let path = resolve_extension_path(&extension.path, workspace_roots);
    let base_dir = path.parent().unwrap_or_else(|| Path::new(".")).to_path_buf();
    // Drive resolution through the same file-reference path a `$schema` string
    // uses, so YAML/JSON disambiguation matches document references.
    let value = Value::String(path.to_string_lossy().into_owned());
    // An extension is a baseline layer: it applies before any slot could be
    // resolved, so a template is refused as a baseline would be.
    resolve_schema(&value, &base_dir, context).map_err(|error| {
        darkmatter::markdown::schemas::slots::codes::refuse_slots_in_extension(&path, error)
    })
}

/// Resolves an extension's configured path: relative paths anchor on the first
/// workspace root.
fn resolve_extension_path(path: &Path, workspace_roots: &[PathBuf]) -> PathBuf {
    if path.is_absolute() {
        return path.to_path_buf();
    }
    workspace_roots
        .first()
        .map(|root| root.join(path))
        .unwrap_or_else(|| path.to_path_buf())
}

/// Whether `doc_path` matches an extension's activation globs. An extension
/// with no globs never auto-activates.
fn extension_matches(
    doc_path: &Path,
    extension: &SchemaExtensionConfig,
    workspace_roots: &[PathBuf],
) -> bool {
    if extension.globs.is_empty() {
        return false;
    }
    let relative = relative_to_root(doc_path, workspace_roots);
    let mut builder = GlobSetBuilder::new();
    for pattern in &extension.globs {
        if let Ok(glob) = Glob::new(pattern) {
            builder.add(glob);
        }
    }
    match builder.build() {
        Ok(set) => set.is_match(&relative),
        Err(_) => false,
    }
}

/// The document path relative to its first ancestor workspace root (else the
/// path itself), for glob matching.
fn relative_to_root(doc_path: &Path, workspace_roots: &[PathBuf]) -> PathBuf {
    for root in workspace_roots {
        if let Ok(relative) = doc_path.strip_prefix(root) {
            return relative.to_path_buf();
        }
    }
    doc_path.to_path_buf()
}

/// The document frontmatter as JSON, with the `$schema` control key removed.
fn frontmatter_json(md: &Markdown) -> Value {
    let map = md.frontmatter().as_map();
    let mut object = serde_json::Map::with_capacity(map.len());
    for (key, value) in map {
        if key == "$schema" {
            continue;
        }
        object.insert(key.clone(), value.clone());
    }
    Value::Object(object)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assembly_error_fits_the_result_size_budget() {
        assert!(std::mem::size_of::<AssemblyError>() <= 136);
    }

    fn config_with_extension(globs: &[&str], path: &str) -> DmlsConfig {
        let mut config = DmlsConfig::default();
        config.schema.extensions.insert(
            "claudine".to_string(),
            SchemaExtensionConfig {
                path: PathBuf::from(path),
                globs: globs.iter().map(|g| g.to_string()).collect(),
            },
        );
        config
    }

    #[test]
    fn test_base_baseline_applies_without_schema() {
        let bundle = assemble(
            Path::new("/w/doc.md"),
            "---\ntitle: Hello\n---\n\nbody\n",
            &DmlsConfig::default(),
            &[PathBuf::from("/w")],
            None,
            None,
            &crate::context::test_support::workspace_context(),
            SlotUse::None,
        )
        .expect("assembles")
        .expect("has frontmatter");
        // A plain title validates cleanly against the base baseline (which
        // allows additional properties).
        let report = bundle.effective.validate(&bundle.frontmatter_json);
        assert!(report.valid, "unexpected problems: {:?}", report.problems);
    }

    #[test]
    fn test_no_frontmatter_yields_none() {
        let bundle = assemble(
            Path::new("/w/doc.md"),
            "# Just a body\n",
            &DmlsConfig::default(),
            &[PathBuf::from("/w")],
            None,
            None,
            &crate::context::test_support::workspace_context(),
            SlotUse::None,
        )
        .expect("assembles");
        assert!(bundle.is_none());
    }

    #[test]
    fn test_extension_glob_gates_activation() {
        // The extension path does not exist, so activation must be attempted
        // only when the glob matches (a non-matching doc never loads it).
        let config = config_with_extension(&[".claude/**"], "missing-schema.yaml");
        let outside = assemble(
            Path::new("/w/notes/x.md"),
            "---\ntitle: A\n---\n\nbody\n",
            &config,
            &[PathBuf::from("/w")],
            None,
            None,
            &crate::context::test_support::workspace_context(),
            SlotUse::None,
        );
        // Outside `.claude/**`: extension never loaded, assembly succeeds.
        assert!(outside.is_ok());
    }

    #[test]
    fn test_relative_to_root() {
        assert_eq!(
            relative_to_root(Path::new("/w/.claude/p.md"), &[PathBuf::from("/w")]),
            PathBuf::from(".claude/p.md")
        );
        assert_eq!(
            relative_to_root(Path::new("/other/p.md"), &[PathBuf::from("/w")]),
            PathBuf::from("/other/p.md")
        );
    }

    #[test]
    fn test_extension_matches_respects_globs() {
        let extension = SchemaExtensionConfig {
            path: PathBuf::from("claudine.yaml"),
            globs: vec![".claude/**".to_string()],
        };
        let roots = [PathBuf::from("/w")];
        assert!(extension_matches(Path::new("/w/.claude/p.md"), &extension, &roots));
        assert!(!extension_matches(Path::new("/w/notes/p.md"), &extension, &roots));
        let no_globs = SchemaExtensionConfig {
            path: PathBuf::from("x.yaml"),
            globs: Vec::new(),
        };
        assert!(!extension_matches(Path::new("/w/.claude/p.md"), &no_globs, &roots));
    }

    #[test]
    fn semantic_type_regions_project_existing_activation_state() {
        let source = concat!(
            "$schema:\n",
            "  scalar: 'string(required)'\n",
            "  native:\n",
            "    nested: number\n",
            "  union:\n",
            "    - string\n",
            "    - item: boolean\n",
        );
        let model = simplified_schema::parse_standalone_schema_document(
            source,
            Path::new("/w/schema.yaml"),
        )
        .expect("classification")
        .expect("standalone schema");

        let schema = model.schema().expect("mapping payload is an inline schema");
        let regions = semantic_type_regions(schema, &model.source_map);
        let names: Vec<&str> = regions.iter().map(|region| region.name.as_str()).collect();
        assert!(names.contains(&"scalar"), "{regions:#?}");
        assert!(names.contains(&"native"), "{regions:#?}");
        assert!(names.contains(&"union"), "{regions:#?}");
        assert!(names.contains(&"nested"), "{regions:#?}");
        assert!(names.contains(&"item"), "{regions:#?}");
        assert!(regions.iter().all(|region| region.kind == MetaSchemaKind::TypeDefinition));
        for region in regions {
            assert!(!region.definition_span.is_empty(), "{region:#?}");
            assert!(!region.key_span.is_empty(), "{region:#?}");
            assert_eq!(&source[region.key_span.clone()], region.name);
        }
    }

    /// The claim must track the authoritative parser, which accepts a mapping
    /// in either presentation. A block-only claim silently drops the retained
    /// model of every flow-authored envelope the moment it is mid-edit.
    #[test]
    fn envelope_claim_recognizes_block_and_flow_presentation() {
        for pure in [
            "$schema:\n  title: string\n",
            "? $schema\n:\n  title: string\n",
            "{\"$schema\":{\"title\":\"string\"}}",
            "{$schema: {title: string}}\n",
            "---\n{ \"$schema\": { \"title\": \"str\" } }\n",
            // Truncated mid-edit: the closing braces are not typed yet.
            "{\"$schema\": {\"title\": \"str",
            // An informal envelope may carry a `description` beside `types`.
            "description: Feature reviews\n$schema:\n  title: string\n",
            "description: Reviews\ntypes:\n  Id: string\n$schema:\n  id: Id@this\n",
            "{description: Reviews, $schema: {title: string}}",
            // ... and a `categories` list, as the tagged envelope may.
            "categories: [Core]\n$schema:\n  title: string\ntypes:\n  Id: string\n",
        ] {
            assert_eq!(
                standalone_envelope_claim(pure),
                Some(StandaloneSchemaEnvelope::Pure),
                "{pure:?}"
            );
        }

        for tagged in [
            "kind: schema\ntypes:\n  title: string\n",
            "? kind\n: schema\n? types\n:\n  title: string\n",
            "{kind: schema, types: {title: string}}",
            "kind: schema\ndescription: Reviews\n$schema:\n  title: string\n",
            "{\"types\": {\"title\": \"str\"}, \"kind\": \"schema\"}",
        ] {
            assert_eq!(
                standalone_envelope_claim(tagged),
                Some(StandaloneSchemaEnvelope::Tagged),
                "{tagged:?}"
            );
        }

        for yaml_schema in [
            "kind: yaml-schema\n$schema:\n  kind: literal(roster; required)\n",
            "{kind: yaml-schema, $schema: {kind: literal(roster; required)}}",
            // Truncated mid-edit.
            "kind: yaml-schema\n$schema:\n  kind: literal(ros",
        ] {
            assert_eq!(
                standalone_envelope_claim(yaml_schema),
                Some(StandaloneSchemaEnvelope::YamlSchema),
                "{yaml_schema:?}"
            );
        }

        for inert in [
            "title: ordinary yaml\n",
            "{\"title\": \"ordinary flow yaml\"}",
            // Raw JSON Schema: `$schema` is present but not the sole key, and
            // its `://` and `,` are inside quoted scalars.
            "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"type\":\"object\"}",
            "{kind: config, types: {title: string}}",
            "[1, 2, 3]\n",
            // A key the informal envelope does not admit declines.
            "description: Reviews\ntitle: x\n$schema:\n  title: string\n",
            "kind: config\ndescription: Reviews\n$schema:\n  title: string\n",
        ] {
            assert_eq!(standalone_envelope_claim(inert), None, "{inert:?}");
        }
    }

    /// An escaped quote must not end the scanner's quoted region early: a
    /// prematurely closed scalar re-opens on the real closing quote and
    /// swallows the top-level `,` that separates the document's other keys,
    /// collapsing ordinary YAML into a sole-`$schema` pure claim.
    ///
    /// The claim must agree with the authoritative parser in both directions,
    /// so each case is asserted against
    /// `parse_standalone_schema_document`'s own classification.
    #[test]
    fn envelope_claim_tracks_escapes_in_quoted_scalars() {
        for inert in [
            // Raw JSON Schema whose `$schema` value carries an escaped quote.
            r#"{"$schema":"https://example.com/quo\"ted","type":"object"}"#,
            // A trailing backslash inside a *single*-quoted scalar is literal
            // text, not an escape, so the following `,` is still a separator.
            r#"{'$schema': 'a\', 'type': 'object'}"#,
            // Doubled `''` is a literal quote inside a single-quoted scalar.
            r#"{'$schema': 'quo''ted', 'type': 'object'}"#,
            // Block presentation: a multi-line quoted value whose continuation
            // lines look like top-level entries.
            "description: \"some text\nkind: schema\n\"\n",
            "description: 'multi\nkind: schema\n'\n",
            "description: \"escaped \\\" quote\"\ntype: object\n",
        ] {
            assert_eq!(standalone_envelope_claim(inert), None, "{inert:?}");
            assert!(
                matches!(
                    simplified_schema::parse_standalone_schema_document(
                        inert,
                        Path::new("/w/schema.yaml"),
                    ),
                    Ok(None)
                ),
                "the authoritative parser must also decline {inert:?}"
            );
        }

        // The false-negative direction: a genuine sole-`$schema` envelope whose
        // value hides a `,` and a `:` behind an escaped quote must still
        // activate.
        for (pure, presentation) in [
            (r#"{"$schema": "a\", b: c"}"#, "flow"),
            (r#"{"$schema": {"title": "a \" quote"}}"#, "flow nested"),
            ("$schema:\n  title: \"a \\\" quote\"\n", "block"),
            ("$schema:\n  title: 'it''s a string'\n", "block doubled quote"),
        ] {
            assert_eq!(
                standalone_envelope_claim(pure),
                Some(StandaloneSchemaEnvelope::Pure),
                "{presentation}: {pure:?}"
            );
        }

        for (tagged, presentation) in [
            (r#"{"kind": "schema", "title": "a\", b"}"#, "flow"),
            ("kind: schema\ntitle: \"a\\\" quote\"\n", "block"),
        ] {
            assert_eq!(
                standalone_envelope_claim(tagged),
                Some(StandaloneSchemaEnvelope::Tagged),
                "{presentation}: {tagged:?}"
            );
        }
    }

    /// A quote opened inside a nested (indented) payload must not leak into
    /// top-level quote state and hide a later top-level key.
    ///
    /// `title: foo-"bar` is a valid YAML plain scalar (a `"` mid-plain-scalar
    /// is literal), so the authoritative parser recognizes the tagged envelope
    /// and returns `Err` for the invalid `title` definition. The lexical claim
    /// must agree — returning `Some(Tagged)` so DMLS retains last-good
    /// completion/hover/diagnostics — regardless of authored key order.
    #[test]
    fn envelope_claim_agrees_with_parser_on_nested_plain_scalar_quote() {
        // Both tagged key orders: the indented poison line must not poison the
        // top-level scan (part 1 — indented lines do not advance quote state).
        for carrier in [
            concat!("types:\n", "  title: foo-\"bar\n", "kind: schema\n"),
            concat!("kind: schema\n", "types:\n", "  title: foo-\"bar\n"),
        ] {
            assert!(
                simplified_schema::parse_standalone_schema_document(
                    carrier,
                    Path::new("/w/schema.yaml"),
                )
                .is_err(),
                "the authoritative parser recognizes the envelope and rejects the type: {carrier:?}"
            );
            assert_eq!(
                standalone_envelope_claim(carrier),
                Some(StandaloneSchemaEnvelope::Tagged),
                "{carrier:?}"
            );
        }

        // Part 2 — a `-"` mid-plain-scalar on a *top-level* line must not open a
        // cross-line quote that swallows the deciding `kind` key. The extra
        // top-level `notes` key makes the parser reject the recognized
        // envelope, so `Some(Tagged)` still agrees with it.
        let top_level_poison =
            concat!("notes: foo-\"bar\n", "kind: schema\n", "types:\n", "  x: string\n");
        assert!(
            simplified_schema::parse_standalone_schema_document(
                top_level_poison,
                Path::new("/w/schema.yaml"),
            )
            .is_err(),
            "the parser recognizes the tagged envelope (and rejects the stray key)"
        );
        assert_eq!(
            standalone_envelope_claim(top_level_poison),
            Some(StandaloneSchemaEnvelope::Tagged),
            "{top_level_poison:?}"
        );

        // Part 1 isolation: an indented value that legitimately opens an
        // unclosed quoted scalar (`  title: "str`) makes the whole buffer
        // unparseable, but the top-level `kind`/`types` structure must still be
        // read so the last-good tagged model is retained. A quote opened inside
        // indented payload must not advance top-level quote state. (The
        // authoritative parser cannot adjudicate an unparseable buffer;
        // retaining last-good is the claim's own job, so no parity assert here.)
        let indented_open_quote = concat!("types:\n", "  title: \"str\n", "kind: schema\n");
        assert_eq!(
            standalone_envelope_claim(indented_open_quote),
            Some(StandaloneSchemaEnvelope::Tagged),
            "{indented_open_quote:?}"
        );

        // The inert direction: ordinary YAML carrying the same mid-scalar quote
        // and no envelope tag must stay unclaimed, in agreement with the parser.
        for inert in ["title: foo-\"bar\n", concat!("types:\n", "  title: foo-\"bar\n")] {
            assert_eq!(standalone_envelope_claim(inert), None, "{inert:?}");
            assert!(
                matches!(
                    simplified_schema::parse_standalone_schema_document(
                        inert,
                        Path::new("/w/schema.yaml"),
                    ),
                    Ok(None)
                ),
                "the authoritative parser must also decline {inert:?}"
            );
        }
    }

    /// Flow collections use the same YAML scalar-boundary rule as block
    /// mappings: a quote embedded in a plain scalar is content, not an opener.
    /// Nested braces must still affect only flow depth so the following
    /// top-level `kind` entry remains visible in either tagged key order.
    #[test]
    fn envelope_claim_agrees_with_parser_on_flow_nested_plain_scalar_quote() {
        for carrier in [
            r#"{types: {title: foo-"bar}, kind: schema}"#,
            r#"{kind: schema, types: {title: foo-"bar}}"#,
            r#"{types: {title: foo- "bar}, kind: schema}"#,
            r#"{kind: schema, types: {title: foo- "bar}}"#,
        ] {
            assert!(
                simplified_schema::parse_standalone_schema_document(
                    carrier,
                    Path::new("/w/schema.yaml"),
                )
                .is_err(),
                "the authoritative parser recognizes the envelope and rejects the type: {carrier:?}"
            );
            assert_eq!(
                standalone_envelope_claim(carrier),
                Some(StandaloneSchemaEnvelope::Tagged),
                "{carrier:?}"
            );
        }

        for inert in [
            r#"{types: {title: foo-"bar}}"#,
            r#"{kind: config, types: {title: foo-"bar}}"#,
            r#"{types: {title: foo- "bar}}"#,
            r#"{kind: config, types: {title: foo- "bar}}"#,
        ] {
            assert_eq!(standalone_envelope_claim(inert), None, "{inert:?}");
            assert!(
                matches!(
                    simplified_schema::parse_standalone_schema_document(
                        inert,
                        Path::new("/w/schema.yaml"),
                    ),
                    Ok(None)
                ),
                "the authoritative parser must also decline {inert:?}"
            );
        }
    }

    /// Flow-only indicators are ordinary content after a block plain scalar
    /// begins. The lexical claim must agree with the authoritative parser for
    /// every indicator, while an actual flow collection opened at the value
    /// boundary must still retain flow quote semantics.
    #[test]
    fn envelope_claim_distinguishes_block_plain_scalars_from_flow_collections() {
        for indicator in ['[', '{', ','] {
            let value = format!("foo{indicator} \"bar");
            // `notes` is outside the tagged envelope's keys, so the parser
            // recognizes the envelope and rejects it.
            let tagged = format!(
                "notes: {value}\nkind: schema\ntypes:\n  title: nope\n"
            );
            serde_yaml_ng::from_str::<serde_yaml_ng::Value>(&tagged).unwrap_or_else(|error| {
                panic!("block carrier must be valid YAML: {tagged:?}: {error}")
            });
            assert!(
                simplified_schema::parse_standalone_schema_document(
                    &tagged,
                    Path::new("/w/schema.yaml"),
                )
                .is_err(),
                "the authoritative parser recognizes the tagged envelope: {tagged:?}"
            );
            assert_eq!(
                standalone_envelope_claim(&tagged),
                Some(StandaloneSchemaEnvelope::Tagged),
                "block indicator {indicator:?}: {tagged:?}"
            );

            let inert = format!("description: {value}\nsetting: enabled\n");
            serde_yaml_ng::from_str::<serde_yaml_ng::Value>(&inert).unwrap_or_else(|error| {
                panic!("ordinary carrier must be valid YAML: {inert:?}: {error}")
            });
            assert!(
                matches!(
                    simplified_schema::parse_standalone_schema_document(
                        &inert,
                        Path::new("/w/schema.yaml"),
                    ),
                    Ok(None)
                ),
                "the authoritative parser must decline ordinary YAML: {inert:?}"
            );
            assert_eq!(
                standalone_envelope_claim(&inert),
                None,
                "ordinary block indicator {indicator:?}: {inert:?}"
            );
        }

        let open_flow_quote =
            "description: {note: \"open\nkind: schema\ntypes:\n  title: string\n";
        assert_eq!(
            standalone_envelope_claim(open_flow_quote),
            None,
            "a flow collection opened at a block value boundary keeps its quote state"
        );
    }

    /// A `:` is a value indicator only where YAML reads one: inside a plain
    /// key or value (`a:'b`) it is content, and so is the quote after it. An
    /// adjacent `:` after a quoted flow key (`{"a":1}`) still separates.
    #[test]
    fn envelope_claim_reads_a_content_colon_as_plain_scalar_content() {
        use StandaloneSchemaEnvelope::{Pure, Tagged};
        for (text, expected) in [
            // Controls.
            ("{kind: schema, types: {t: string}}", Some(Tagged)),
            ("{\"a\":1, kind: schema, types: {t: string}}", Some(Tagged)),
            ("a:'b: 1\nkind: schema\ntypes:\n  t: string\n", Some(Tagged)),
            ("$schema: ./a.yaml\n", Some(Pure)),
            // A quote after a content colon in a flow key or value.
            ("{a:'b: 1, kind: schema, types: {t: string}}", Some(Tagged)),
            ("{a:\"b: 1, kind: schema, types: {t: string}}", Some(Tagged)),
            ("{x: a:'b, kind: schema, types: {t: string}}", Some(Tagged)),
            ("{a:'b: 1, c: 2}", None),
            // A content colon or quoted colon in a block key.
            ("$schema:x: ./a.yaml\n", None),
            ("'a: b': c\n$schema: ./a.yaml\n", None),
            ("$schema: ./a.yaml\n'a: b': c\n", None),
            ("\"a: b\": c\n$schema: ./a.yaml\n", None),
        ] {
            let recognized = !matches!(
                simplified_schema::parse_standalone_schema_document(
                    text,
                    Path::new("/w/schema.yaml"),
                ),
                Ok(None)
            );
            assert_eq!(recognized, expected.is_some(), "parser disagrees with the row: {text:?}");
            assert_eq!(standalone_envelope_claim(text), expected, "{text:?}");
        }
    }

    /// The flow cursor reads a content colon as part of a plain key or value,
    /// so the quote after it cannot swallow the key being authored.
    #[test]
    fn flow_value_cursor_reads_a_content_colon_as_plain_scalar_content() {
        for (prefix, key, ancestors) in [
            ("{title: ", "title", vec![]),
            ("{a:'b: 1, title: ", "title", vec![]),
            ("{a:\"b: 1, title: ", "title", vec![]),
            ("{x: a:'b, title: ", "title", vec![]),
            ("{\"x\":1, title: ", "title", vec![]),
            ("{types: {a:'b: string, c: ", "c", vec!["types"]),
            ("{a:'b: ", "a:'b", vec![]),
        ] {
            let cursor = flow_value_cursor(prefix, prefix.len())
                .unwrap_or_else(|| panic!("{prefix:?}"));
            assert_eq!(cursor.key, key, "{prefix:?}");
            assert_eq!(cursor.ancestors, ancestors, "{prefix:?}");
            assert_eq!(cursor.value_start, prefix.len(), "{prefix:?}");
        }
    }

    /// Pattern keys live on `SchemaShape::pattern_keys`, not in the literal
    /// `properties` map, so a region walk reading only `properties` projects
    /// none of them despite the source projector spanning both.
    #[test]
    fn semantic_type_regions_project_every_pattern_key_form() {
        let source = concat!(
            "$schema:\n",
            "  \"<string>\": string(required)\n",
            "  \"<starting::x-509>\": number\n",
            "  \"<ending::.md>\": boolean\n",
            "  \"<pattern::[0-9_]$>\": string\n",
        );
        let model = simplified_schema::parse_standalone_schema_document(
            source,
            Path::new("/w/schema.yaml"),
        )
        .expect("classification")
        .expect("standalone schema");

        let schema = model.schema().expect("mapping payload is an inline schema");
        let regions = semantic_type_regions(schema, &model.source_map);
        let names: Vec<&str> = regions.iter().map(|region| region.name.as_str()).collect();
        for expected in
            ["<string>", "<starting::x-509>", "<ending::.md>", "<pattern::[0-9_]$>"]
        {
            assert!(names.contains(&expected), "missing {expected}: {regions:#?}");
        }
        for region in regions {
            assert!(!region.definition_span.is_empty(), "{region:#?}");
            assert!(!region.key_span.is_empty(), "{region:#?}");
            assert_eq!(region.kind, MetaSchemaKind::TypeDefinition);
        }
    }

    fn shape(yaml: &str) -> SchemaShape {
        let SchemaRoot::Single(shape) =
            simplified_schema::parse_yaml_schema(&serde_yaml_ng::from_str(yaml).unwrap()).unwrap()
        else {
            panic!("one object");
        };
        shape
    }

    #[test]
    fn def_lookup_reads_the_root_and_a_single_object_in_place() {
        let root = shape("title: string\nouter: '{ middle: { leaf: schema } }'\n");
        fn object(definition: &PropertyDef) -> &SchemaShape {
            match definition {
                PropertyDef::Single(PropertyAtom { ty: TypeExpr::InlineObject(shape), .. }) => shape,
                other => panic!("one inline object: {other:?}"),
            }
        }
        let at = |path: &[&str]| with_def_at_path(&root, path, &NoDefinitions, std::ptr::from_ref);

        assert_eq!(at(&["title"]), Some(std::ptr::from_ref(&root.properties["title"])));
        let middle = &object(&root.properties["outer"]).properties["middle"];
        assert_eq!(at(&["outer", "middle"]), Some(std::ptr::from_ref(middle)));
        let leaf = &object(middle).properties["leaf"];
        assert_eq!(at(&["outer", "middle", "leaf"]), Some(std::ptr::from_ref(leaf)));

        assert_eq!(at(&[]), None);
        assert_eq!(at(&["absent"]), None);
        assert_eq!(at(&["outer", "absent"]), None);
        assert_eq!(at(&["title", "leaf"]), None, "a scalar has no properties");
        assert_eq!(at(&["outer.middle"]), None, "a dotted key is one key");
    }

    /// The semantic classification of every authored value typed by a union
    /// of objects, a schema table, a literal dotted key, and a recursive type
    /// reached through a merge.
    #[test]
    fn authoring_classifies_through_merged_unions_and_recursive_types() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("types.yaml"),
            concat!(
                "$schema:\n",
                "  node: \"{ leaf: schema, table: schema(mapping), next: node }\"\n",
                "  wrap:\n",
                "    - \"{ both: schema, same: type-definition, next: node }\"\n",
                "    - string\n",
                "    - \"{ both: type-definition, same: type-definition, second: schema }\"\n",
                "  mixed:\n",
                "    - \"{ t: schema(mapping) }\"\n",
                "    - \"{ t: schema }\"\n",
                "  build.target: type-definition\n",
            ),
        )
        .unwrap();
        let text = concat!(
            "---\n$schema: ./types.yaml\n",
            "wrap:\n",
            "  both: string\n",
            "  same: string\n",
            "  second: {a: string}\n",
            "  undeclared: string\n",
            "  next:\n",
            "    leaf: {a: string}\n",
            "    next:\n",
            "      table: {a: string}\n",
            "      next:\n",
            "        leaf: {a: string}\n",
            "mixed:\n",
            "  t: {a: string}\n",
            "build.target: string\n",
            "---\nBody\n",
        );
        let path = dir.path().join("doc.md");
        let roots = [dir.path().to_path_buf()];
        let bundle = assemble(
            &path,
            text,
            &DmlsConfig::default(),
            &roots,
            None,
            None,
            &crate::context::test_support::workspace_context(),
            SlotUse::None,
        )
        .unwrap_or_else(|error| panic!("assembles: {}", error.error))
        .expect("has frontmatter");
        let ast = FrontmatterAst::parse(text).unwrap().ast.unwrap();

        let state = frontmatter_authoring(Some(&ast), &SchemaOutcome::Ready(Some(Arc::new(bundle))));

        let SchemaAuthoringState::Frontmatter(values) = state else {
            panic!("expected frontmatter activation: {state:?}");
        };
        let found: Vec<_> = values
            .iter()
            .map(|value| (value.pointer.as_str(), value.kinds.as_slice(), value.table))
            .collect();
        use MetaSchemaKind::{Schema, TypeDefinition};
        assert_eq!(
            found,
            [
                ("/$schema", &[Schema][..], false),
                ("/wrap/both", &[Schema, TypeDefinition][..], false),
                ("/wrap/same", &[TypeDefinition][..], false),
                ("/wrap/second", &[Schema][..], false),
                ("/wrap/next/leaf", &[Schema][..], false),
                ("/wrap/next/next/table", &[Schema][..], true),
                ("/wrap/next/next/next/leaf", &[Schema][..], false),
                ("/mixed/t", &[Schema][..], false),
                ("/build.target", &[TypeDefinition][..], false),
            ]
        );
    }
}
