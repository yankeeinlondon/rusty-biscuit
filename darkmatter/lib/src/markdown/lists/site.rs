//! Where a list's failing schema declaration is written.
//!
//! Two questions, one per stage. Statically ([`definition_failure`]): which
//! field of an inline declaration its parser rejects, so the shared carrier
//! check reports `/$state/name` rather than `/$state`; it parses the value
//! and reads nothing. After resolution ([`resolution_site`]): which file and
//! declaration a resolver failure is about, proven in the texts the
//! resolution itself read. A failure inside a file the list's declaration
//! names is reported there, at the refused declaration's pointer and (when
//! that text proves it) its line and column, and keeps the list's reference
//! as the call site. A reference that cannot be followed is reported where
//! it was written. Nothing here searches text for a reference.

use std::path::{Path, PathBuf};

use serde_json::Value;
use simplified_schema::resolve::buffers::ReadSources;
use simplified_schema::yaml_documents::{declaration_segments, load_yaml_document, source_path_segments};
use simplified_schema::{SchemaError, SchemaSourceId, SchemaSourcePath};

use super::declaration::pointer_token;
use crate::config::load::line_column;

/// The key a lone declaration is written under while it is located.
const UNIT: &str = "declaration";

/// The carriers a schema file's declaration paths are relative to.
const FILE_CARRIERS: &[&str] = &["$schema", "types"];

/// The definition failure of one declaration `unit` (an inline mapping or a
/// reference: a whole carrier, or one root-union arm), as the shared parser
/// reports it, with the segments below `unit` of the rejected declaration
/// (empty for `unit` itself). `None` when `unit` parses. Passive: a
/// reference is classified, never followed, and a `{{ … }}` slot is judged
/// as written.
pub(crate) fn definition_failure(unit: &Value) -> Option<(Vec<String>, SchemaError)> {
    let yaml = serde_yaml_ng::to_value(unit).ok()?;
    let error = simplified_schema::parse_schema_declaration(&yaml).err()?;
    let segments = located_segments(unit, &error).unwrap_or_default();
    Some((segments, error))
}

/// The segments below `unit` of the declaration whose failure is `error`:
/// `unit` is written as JSON (which is YAML) under one key and located by
/// the same parser, so a union arm or nested property keeps its path.
fn located_segments(unit: &Value, error: &SchemaError) -> Option<Vec<String>> {
    let text = serde_json::to_string(&serde_json::json!({ UNIT: unit })).ok()?;
    let failure = simplified_schema::locate_carrier_definition_failure(&text, UNIT)?;
    if failure.error.to_string() != error.to_string() {
        return None;
    }
    let loaded = load_yaml_document(&text, Path::new("")).ok()?;
    let segments = declaration_segments(&loaded, &text, &failure.path, &[UNIT], None)?;
    Some(segments.into_iter().skip(1).collect())
}

/// Where a resolution failure of a list's schema declaration is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DeclarationSite {
    pub file: PathBuf,
    /// RFC 6901 pointer in [`Self::file`].
    pub pointer: String,
    /// 1-based line and character column, when a text the resolution read
    /// proves it.
    pub position: Option<(usize, usize)>,
    /// The pointer of the list's declaration that names [`Self::file`], when
    /// that is another file.
    pub reference: Option<String>,
}

/// Where `error`, raised while resolving `value` (the list's declaration at
/// `carrier`, a pointer in `list_file`), is: in a file it named when the
/// failure is there, else at the declaration in the list that the resolver
/// recorded, else at the carrier. `texts` are the schema texts that
/// resolution read.
pub(crate) fn resolution_site(
    error: &SchemaError,
    value: &Value,
    carrier: &str,
    list_file: &Path,
    texts: &ReadSources,
) -> DeclarationSite {
    if let Some((file, pointer, position)) = in_target(error, list_file, texts) {
        let reference = Some(reference_pointer(value, carrier));
        return DeclarationSite { file, pointer, position, reference };
    }
    let segments = inline_segments(error, value).unwrap_or_default();
    let pointer = segments.iter().fold(carrier.to_string(), |pointer, segment| format!("{pointer}/{}", pointer_token(segment)));
    DeclarationSite { file: list_file.to_path_buf(), pointer, position: None, reference: None }
}

type Located = (PathBuf, String, Option<(usize, usize)>);

/// The file other than `list_file` that `error` is about, the most deeply
/// named one first, with the refused declaration's pointer and position.
fn in_target(error: &SchemaError, list_file: &Path, texts: &ReadSources) -> Option<Located> {
    match error {
        SchemaError::ReferencedSchema { path, source } => {
            in_target(source, list_file, texts).or_else(|| Some(in_file(path, Some(source), None, texts)))
        }
        SchemaError::SchemaDocument { path, source, span, .. } if path != list_file => source
            .as_deref()
            .and_then(|source| in_target(source, list_file, texts))
            .or_else(|| Some(in_file(path, source.as_deref(), span.as_ref().map(|span| span.start), texts))),
        SchemaError::Aggregate { errors } => errors.first().and_then(|first| in_target(first, list_file, texts)),
        SchemaError::CompositionReference { source, .. } | SchemaError::ComposedMember { source, .. } => {
            in_target(source, list_file, texts).or_else(|| referenced_site(error, list_file, texts))
        }
        _ => referenced_site(error, list_file, texts),
    }
}

/// The declaration a resolver recorded for `error` when another file wrote
/// it: a reference that file makes and cannot follow.
fn referenced_site(error: &SchemaError, list_file: &Path, texts: &ReadSources) -> Option<Located> {
    let (site, spelled) = simplified_schema::yaml_documents::reference_site(error)?;
    let SchemaSourceId::File(path) = &site.source else { return None };
    if path == list_file {
        return None;
    }
    let found = text_of(path, texts).and_then(|text| {
        let loaded = load_yaml_document(text, path).ok()?;
        let segments = declaration_segments(&loaded, text, &site.path, FILE_CARRIERS, spelled)?;
        let start = loaded.byte_range(&simplified_schema::yaml_documents::locating_problem(&segments))?.start;
        Some((segments, position(text, start)))
    });
    let (segments, at) = found.map_or((Vec::new(), None), |(segments, at)| (segments, Some(at)));
    Some((path.clone(), pointer(&segments), at))
}

/// The refused declaration in the schema file `path`: the definition the
/// standalone parser rejects (when it is `cause`), else the file itself at
/// the resolver's `offset`. Without `path`'s text, its file alone.
fn in_file(path: &Path, cause: Option<&SchemaError>, offset: Option<usize>, texts: &ReadSources) -> Located {
    let Some(text) = text_of(path, texts) else { return (path.to_path_buf(), String::new(), None) };
    let definition = simplified_schema::locate_standalone_definition_failure(text)
        .filter(|failure| cause.is_none_or(|cause| failure.error.to_string() == cause.to_string()));
    if let Some(failure) = definition {
        let segments = load_yaml_document(text, path)
            .ok()
            .and_then(|loaded| declaration_segments(&loaded, text, &failure.path, FILE_CARRIERS, None))
            .unwrap_or_default();
        let at = failure.authored_span.or(failure.value_span).map(|span| span.start).or(offset);
        return (path.to_path_buf(), pointer(&segments), at.map(|start| position(text, start)));
    }
    (path.to_path_buf(), String::new(), offset.map(|start| position(text, start)))
}

/// The declaration below the list's own carrier `value` that the resolver
/// recorded for `error`, as far as `value` holds it.
fn inline_segments(error: &SchemaError, value: &Value) -> Option<Vec<String>> {
    let cause = match error {
        SchemaError::Aggregate { errors } => errors.first()?,
        other => other,
    };
    let (site, _) = simplified_schema::yaml_documents::reference_site(cause)?;
    if !matches!(site.source, SchemaSourceId::InlineDocument) {
        return None;
    }
    Some(existing(value, &site.path))
}

/// The longest prefix of `path`'s segments that names a node of `value`.
fn existing(value: &Value, path: &SchemaSourcePath) -> Vec<String> {
    let segments = source_path_segments(path);
    (0..=segments.len())
        .rev()
        .map(|depth| segments[..depth].to_vec())
        .find(|segments| value.pointer(&pointer(segments)).is_some())
        .unwrap_or_default()
}

/// The pointer of the reference in the list's declaration `value` at
/// `carrier`: the carrier itself, or its one reference arm in a union.
fn reference_pointer(value: &Value, carrier: &str) -> String {
    match value {
        Value::Array(arms) => {
            let mut references = arms.iter().enumerate().filter(|(_, arm)| arm.is_string());
            match (references.next(), references.next()) {
                (Some((index, _)), None) => format!("{carrier}/{index}"),
                _ => carrier.to_string(),
            }
        }
        _ => carrier.to_string(),
    }
}

fn text_of<'t>(path: &Path, texts: &'t ReadSources) -> Option<&'t str> {
    texts.iter().find(|(read, _)| read == path).map(|(_, text)| text.as_ref())
}

fn position(text: &str, offset: usize) -> (usize, usize) {
    let at = line_column(text, offset);
    (at.line, at.column)
}

fn pointer(segments: &[String]) -> String {
    segments.iter().map(|segment| format!("/{}", pointer_token(segment))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_inline_failure_is_located_at_its_field() {
        let (segments, error) = definition_failure(&json!({ "name": "number(min(" })).expect("fails");
        assert_eq!(segments, ["name"]);
        assert!(matches!(error, SchemaError::Grammar { .. }), "{error:?}");
        let (segments, _) = definition_failure(&json!({ "a": { "b": "string(" } })).expect("fails");
        assert_eq!(segments, ["a", "b"]);
    }

    #[test]
    fn a_valid_or_slotted_declaration_and_a_reference_parse() {
        assert!(definition_failure(&json!({ "name": "string(required)" })).is_none());
        assert!(definition_failure(&json!({ "name": "enum({{ ['a'] }})" })).is_none());
        assert!(definition_failure(&json!("./state.yaml")).is_none());
        assert!(definition_failure(&json!({})).is_none());
    }
}
