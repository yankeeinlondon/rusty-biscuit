//! Data-file loading, offset traversal, and operator application.
//!
//! Every supported sequence source (Markdown frontmatter, YAML, JSON, JSON5,
//! JSONL, NDJSON) is
//! loaded into one common [`serde_json::Value`] model so the offset and
//! operator layers above never branch on file format. The line-delimited
//! formats are the exception the model has to carry: their root is always the
//! list, so an offset against one is a typed error rather than a lookup miss.

use std::path::Path;

use darkmatter::markdown::MappingOrders;
use serde_json::{Map, Value};

use super::super::error::{CompositionError, SequenceLoadCause, SequenceSite, SourceParseStage};
use super::super::json_util::json_type_name;
use super::grammar::SourceOperator;
use crate::json_duplicates::{DuplicateKey, DuplicateScan};

/// Computes a `template(expr)` name for one item.
///
/// Injected so this module stays free of the expression engine and its
/// resolution context: the operator layer only needs "expression plus item
/// fields yields a value", not the lookup machinery behind it.
pub type TemplateEvaluator<'a> =
    &'a dyn Fn(&str, &Map<String, Value>) -> Result<Value, CompositionError>;

/// The document formats a sequence source may be read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceFormat {
    /// YAML (`.yaml` / `.yml`).
    Yaml,
    /// JSON (`.json`).
    Json,
    /// JSON5 (`.json5`).
    Json5,
    /// Line-delimited JSON (`.jsonl` / `.ndjson`).
    LineDelimited,
}

impl SourceFormat {
    /// Classify by file extension. Unknown extensions fall back to YAML, which
    /// is a superset of JSON and matches the pre-existing behavior of treating
    /// an extensionless sequence reference as YAML.
    pub fn for_path(path: &Path) -> Self {
        match path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str()
        {
            "json" => Self::Json,
            "json5" => Self::Json5,
            "jsonl" | "ndjson" => Self::LineDelimited,
            _ => Self::Yaml,
        }
    }

    /// `true` when the format's root is always the list, making `->` invalid.
    pub fn is_line_delimited(self) -> bool {
        matches!(self, Self::LineDelimited)
    }
}

/// A loaded data document plus the authored key order of its mappings.
///
/// [`Self::orders`] is populated for YAML, JSON, and JSON5 — every format a
/// `kind: task` / `kind: group` / `kind: group-catalog` document may be
/// authored in — so a lifecycle `set:` keeps its source order whichever one
/// the author chose. A line-delimited file records no order: its root is the
/// list and it cannot author a task or group document, so its index is empty
/// and consumers keep canonical `serde_json::Map` order.
#[derive(Debug, Clone, Default)]
pub struct LoadedDocument {
    /// The document in the common value model.
    pub value: Value,
    /// Authored key order for every mapping in the document.
    pub orders: MappingOrders,
}

/// Load a data file into the common value model.
///
/// A Markdown file is parsed by Darkmatter's own read of it; every other
/// format reads the file once and parses that text through
/// [`load_document_from_text`].
///
/// ## Errors
///
/// [`CompositionError::SequenceSourceRead`] when the file cannot be read, and
/// [`CompositionError::SequenceSourceParse`] carrying the typed lower-layer
/// parse cause and the operation that failed, including
/// [`SequenceLoadCause::DuplicateKey`] for a JSON, JSON5, JSONL, or NDJSON
/// object that repeats a key (YAML and frontmatter reject one in their own
/// parser). Both are sited at the file; the caller that knows which construct
/// referenced it names it ([`CompositionError::referenced_as`]).
pub fn load_document(path: &Path) -> Result<LoadedDocument, CompositionError> {
    load_document_with_markdown(path).map(|(document, _)| document)
}

/// The data projection and, for Markdown, the parse that supplied it.
pub(crate) fn load_document_with_markdown(
    path: &Path,
) -> Result<(LoadedDocument, Option<darkmatter::markdown::Markdown>), CompositionError> {
    if is_markdown(path) {
        return load_markdown_document(path).map(|(document, markdown)| (document, Some(markdown)));
    }
    let text = crate::composition::read_local_text(path).map_err(|source| CompositionError::SequenceSourceRead {
        field: None,
        path: path.to_path_buf(),
        site: Box::new(SequenceSite::file(path)),
        source,
    })?;
    load_document_from_text(path, &text).map(|document| (document, None))
}

/// The [`CompositionError::SequenceSourceParse`] of `path` failing at `stage`.
fn parse_failure(path: &Path, stage: SourceParseStage, source: SequenceLoadCause) -> CompositionError {
    CompositionError::SequenceSourceParse {
        field: None,
        path: path.to_path_buf(),
        stage,
        site: Box::new(SequenceSite::file(path)),
        source,
    }
}

/// `error`, a failure reading `text`, proven written at byte `offset` of it,
/// with the line it was written on (the caller's text is not kept past the
/// failure); unchanged when the offset is not a position of `text`.
fn at_offset(mut error: CompositionError, text: &str, offset: Option<usize>) -> CompositionError {
    use darkmatter::findings::DiagnosticExcerpt;
    use darkmatter::user_events::source::CapturedSite;

    if let CompositionError::SequenceSourceParse { site, .. } = &mut error
        && let Some(offset) = offset
        && let Some((line, column)) = biscuit_file::source_position(text, offset)
    {
        site.position = Some((line, column));
        site.captured = DiagnosticExcerpt::at_offset(site.file.clone(), text, offset, line, column).map(|excerpt| {
            Box::new(excerpt.with_site(CapturedSite::data_text(site.file.clone(), std::sync::Arc::from(text), offset..offset)))
        });
    }
    error
}

/// The byte offset in `text` where a YAML parser failure was reported, when
/// the parser gave one (a second document has none).
fn yaml_error_offset(error: &biscuit_file::YamlError) -> Option<usize> {
    match error {
        biscuit_file::YamlError::Parse(error) => error.location().map(|location| location.index()),
        _ => None,
    }
}

/// [`load_document`] over `text`, the content of the YAML, JSON, JSON5,
/// JSONL, or NDJSON file at `path`, which is not read: a caller that already
/// holds the file's bytes parses exactly those. `path` selects the format and
/// names the file in errors.
///
/// A Markdown path is not a data format here: its frontmatter parser takes
/// its own read ([`load_markdown_document`]).
///
/// ## Errors
///
/// As [`load_document`], with the same text for the same content.
pub fn load_document_from_text(path: &Path, text: &str) -> Result<LoadedDocument, CompositionError> {
    match SourceFormat::for_path(path) {
        SourceFormat::Yaml => load_yaml_data(path, text).map(|(loaded, _)| loaded),
        SourceFormat::Json | SourceFormat::Json5 => {
            let json5 = biscuit_file::Json5::from_str(text).map_err(|e| {
                let error = parse_failure(path, SourceParseStage::Json5, SequenceLoadCause::Json5(e));
                at_offset(error, text, biscuit_file::json5_parse_error_offset(text))
            })?;
            // `serde_json::Value` keeps the last of two equal keys, so the
            // raw text is checked before that conversion is trusted.
            let scan_failure = |e| parse_failure(path, SourceParseStage::DuplicateKey, SequenceLoadCause::Json5(e));
            if let DuplicateScan(Some(duplicate)) = json5.deserialize_raw::<DuplicateScan>().map_err(scan_failure)? {
                let offset = biscuit_file::locate_json5(text, &duplicate.pointer);
                return Err(at_offset(duplicate_error(duplicate, path, None), text, offset));
            }
            let orders = json5
                .deserialize_raw::<MappingOrders>()
                .map_err(|e| parse_failure(path, SourceParseStage::Json5, SequenceLoadCause::Json5(e)))?;
            Ok(LoadedDocument {
                value: json5.as_json_value().clone(),
                orders,
            })
        }
        SourceFormat::LineDelimited => Ok(LoadedDocument {
            value: load_line_delimited(path, text)?.0,
            orders: MappingOrders::default(),
        }),
    }
}

pub(crate) fn load_yaml_data(path: &Path, text: &str) -> Result<(LoadedDocument, biscuit_file::Yaml), CompositionError> {
    let yaml = biscuit_file::Yaml::from_str(text).map_err(|error| {
        let offset = yaml_error_offset(&error);
        at_offset(parse_failure(path, SourceParseStage::Yaml, SequenceLoadCause::Yaml(error)), text, offset)
    })?;
    let orders = MappingOrders::collect(yaml.value());
    let value = yaml.as_json().map_err(|error| {
        parse_failure(path, SourceParseStage::YamlConversion, SequenceLoadCause::Yaml(error))
    })?;
    Ok((LoadedDocument { value, orders }, yaml))
}

/// `true` for a `.md`/`.markdown` path, whose data is its frontmatter.
pub(crate) fn is_markdown(path: &Path) -> bool {
    path.extension().and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("md") || extension.eq_ignore_ascii_case("markdown"))
}

/// A Markdown file's frontmatter in the common value model, with its parse.
pub(crate) fn load_markdown_document(
    path: &Path,
) -> Result<(LoadedDocument, darkmatter::markdown::Markdown), CompositionError> {
    let markdown = darkmatter::markdown::Markdown::try_from(path).map_err(|source| CompositionError::MarkdownLoad {
        path: path.to_path_buf(),
        source: super::super::error::MarkdownLoadCause::Parse(Box::new(source)),
    })?;
    let document = LoadedDocument {
        value: super::super::prepare::frontmatter_to_value(markdown.frontmatter()),
        orders: markdown.frontmatter().mapping_orders().clone(),
    };
    Ok((document, markdown))
}

/// Parse JSONL/NDJSON `text` into an array, one entry per non-blank line.
///
/// A failure is placed in the file's frame: a record's parser column counts
/// bytes of the trimmed record, so it is moved to the record's start in
/// `text` before it becomes a position.
pub(super) fn load_line_delimited(
    path: &Path, text: &str,
) -> Result<(Value, Vec<biscuit_file::json_lines::JsonLineRecord>), CompositionError> {
    let mut items = Vec::new();
    let mut records = Vec::new();
    let mut line_start = 0;
    for (offset, raw) in text.split_inclusive('\n').enumerate() {
        let offset_in_source = line_start;
        let record_start = line_start + (raw.len() - raw.trim_start().len());
        line_start += raw.len();
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let in_record = |within: usize| {
            let mut at = record_start + within.min(line.len());
            while !text.is_char_boundary(at) {
                at -= 1;
            }
            Some(at)
        };
        let line_failure = |e: serde_json::Error| {
            let within = e.column().saturating_sub(1);
            let error = parse_failure(
                path,
                SourceParseStage::JsonLine,
                SequenceLoadCause::JsonLine { line: offset + 1, source: e },
            );
            at_offset(error, text, in_record(within))
        };
        if let DuplicateScan(Some(duplicate)) = serde_json::from_str::<DuplicateScan>(line).map_err(line_failure)? {
            let within = biscuit_file::locate_json(line, &duplicate.pointer);
            return Err(at_offset(duplicate_error(duplicate, path, Some(offset + 1)), text, within.and_then(in_record)));
        }
        let value: Value = serde_json::from_str(line).map_err(line_failure)?;
        items.push(value);
        records.push(biscuit_file::json_lines::JsonLineRecord {
            line: offset + 1, offset: offset_in_source, text: record_start..record_start + line.len(),
        });
    }
    Ok((Value::Array(items), records))
}

/// The located parse failure a sequence source reports for `duplicate`.
fn duplicate_error(duplicate: DuplicateKey, file: &Path, line: Option<usize>) -> CompositionError {
    let mut error = parse_failure(file, SourceParseStage::DuplicateKey, SequenceLoadCause::DuplicateKey {
        key: duplicate.key.clone(),
        path: if duplicate.path.is_empty() { "<root>".to_string() } else { duplicate.path.clone() },
        line,
    });
    // A data document's own property path: `sequence[1].group.name`.
    if let CompositionError::SequenceSourceParse { site, .. } = &mut error
        && line.is_none()
    {
        site.property = Some(if duplicate.path.is_empty() { duplicate.key } else { format!("{}.{}", duplicate.path, duplicate.key) });
    }
    error
}

/// Walk a dot-notation offset path into a loaded document.
///
/// ## Errors
///
/// Returns [`CompositionError::SequenceOffsetMissing`] naming the full path
/// attempted and the segment that failed, or
/// [`CompositionError::SequenceOffsetNotAList`] with the type actually found.
pub fn apply_offset<'a>(root: &'a Value, path: &str) -> Result<&'a Value, CompositionError> {
    let mut current = root;
    let mut walked = String::new();

    for segment in path.split('.') {
        if !walked.is_empty() {
            walked.push('.');
        }
        walked.push_str(segment);

        current = current.get(segment).ok_or_else(|| {
            CompositionError::SequenceOffsetMissing {
                path: path.to_string(),
                failed_at: walked.clone(),
                found: json_type_name(current).to_string(),
                site: Box::new(SequenceSite { property: Some(walked.clone()), ..SequenceSite::unlocated() }),
            }
        })?;
    }
    Ok(current)
}

/// Coerce a resolved document node into the list of items to normalize.
///
/// ## Errors
///
/// Returns [`CompositionError::SequenceOffsetNotAList`] when the node is not an
/// array. `path` is the offset that reached it, or `None` for the document root.
pub fn expect_list(value: &Value, path: Option<&str>) -> Result<Vec<Value>, CompositionError> {
    value
        .as_array()
        .cloned()
        .ok_or_else(|| CompositionError::SequenceOffsetNotAList {
            path: path.unwrap_or("<root>").to_string(),
            found: json_type_name(value).to_string(),
            site: Box::new(SequenceSite { property: path.map(str::to_string), ..SequenceSite::unlocated() }),
        })
}

/// Apply the reference's operator to every item.
///
/// ## Errors
///
/// Every failure names the zero-based item index that caused it, unlocated:
/// the caller knows the file the items came from.
pub fn apply_operator(
    items: Vec<Value>,
    operator: &SourceOperator,
    evaluate_template: TemplateEvaluator<'_>,
) -> Result<Vec<Value>, CompositionError> {
    items
        .into_iter()
        .enumerate()
        .map(|(index, item)| apply_operator_to_item(index, item, operator, evaluate_template))
        .collect()
}

fn apply_operator_to_item(
    index: usize,
    item: Value,
    operator: &SourceOperator,
    evaluate_template: TemplateEvaluator<'_>,
) -> Result<Value, CompositionError> {
    let Value::Object(mut map) = item else {
        return Err(CompositionError::SequenceOperatorItemNotObject {
            operator: operator.verb().to_string(),
            index,
            found: json_type_name(&item).to_string(),
            site: Box::new(SequenceSite::unlocated()),
        });
    };

    match operator {
        SourceOperator::Map { from, .. } | SourceOperator::Name { from, .. } => {
            let (to, remove) = match operator {
                SourceOperator::Map { to, .. } => (to.as_str(), true),
                _ => ("name", false),
            };
            if !darkmatter::markdown::lists::reference::project_field(&mut map, from, to, remove) {
                return Err(missing_operator_field(from, operator, index));
            }
        }
        SourceOperator::Template { expr } => {
            let rendered = evaluate_template(expr, &map)?;
            let name = match &rendered {
                Value::String(s) => s.clone(),
                Value::Null => String::new(),
                other => other.to_string(),
            };
            if name.trim().is_empty() {
                return Err(CompositionError::SequenceOperatorEmptyName {
                    index,
                    expression: expr.clone(),
                    site: Box::new(SequenceSite::unlocated()),
                });
            }
            map.insert("name".to_string(), Value::String(name));
        }
    }

    Ok(Value::Object(map))
}

pub(super) fn missing_operator_field(field: &str, operator: &SourceOperator, index: usize) -> CompositionError {
    CompositionError::SequenceOperatorMissingField {
        operator: operator.verb().to_string(),
        index,
        field: field.to_string(),
        site: Box::new(SequenceSite::unlocated()),
    }
}
