//! YAML through Biscuit File's loader: one document, string keys only, and
//! no tags anywhere in the tree. Aliases arrive already resolved; a merge
//! key (`<<`) stays an ordinary literal key.
//!
//! Every problem is located: at the parser's position, the second
//! document's marker, the nearest locatable enclosing key, or else the
//! document start.

use biscuit_file::serde_yaml_ng::Value as YamlValue;
use biscuit_file::frontmatter::line_spans;
use biscuit_file::{Yaml, YamlError, YamlPathSegment};

use super::{Kind, Mapping, Member, Problem, Value};
use crate::report::DiagnosticCode;

pub(super) fn load(text: &str) -> Result<Value, Vec<Problem>> {
    let yaml = Yaml::from_str(text).map_err(|error| vec![problem_of(text, &error)])?;
    let mut problems = Vec::new();
    let value = convert(text, yaml.value(), &mut Vec::new(), &mut problems);
    if problems.is_empty() { Ok(value) } else { Err(problems) }
}

fn problem_of(text: &str, error: &YamlError) -> Problem {
    let YamlError::Parse(error) = error else {
        return Problem::new(DiagnosticCode::MalformedDocument, Some(0..0));
    };
    // The message is used only to choose a code; it never leaves here.
    let message = error.to_string();
    let code = if message.contains("more than one document") {
        DiagnosticCode::MultipleDocuments
    } else if message.contains("duplicate entry") {
        DiagnosticCode::DuplicateKey
    } else {
        DiagnosticCode::MalformedDocument
    };
    // The multiple-document error carries no position of its own.
    let at = match code {
        DiagnosticCode::MultipleDocuments => second_document(text),
        _ => error.location().map(|location| location.index()),
    }
    .unwrap_or(0);
    Problem::new(code, Some(at..at))
}

/// Offset of the line that starts a second document: a `---` marker after
/// content, or the first content after a `...` end marker.
fn second_document(text: &str) -> Option<usize> {
    let is_marker = |line: &str, marker: &str| {
        line.strip_prefix(marker).is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '\t']))
    };
    let (mut content, mut ended) = (false, false);
    for span in line_spans(text) {
        let line = &text[span.start..span.content_end];
        if is_marker(line, "---") {
            if content || ended {
                return Some(span.start);
            }
        } else if is_marker(line, "...") {
            ended = content;
        } else if !line.trim().is_empty() && !line.trim_start().starts_with('#') && !line.starts_with('%') {
            if ended {
                return Some(span.start);
            }
            content = true;
        }
    }
    None
}

fn convert(text: &str, value: &YamlValue, path: &mut Vec<String>, problems: &mut Vec<Problem>) -> Value {
    let kind = match value {
        YamlValue::Null => Kind::Null,
        YamlValue::Bool(flag) => Kind::Boolean(*flag),
        YamlValue::Number(number) => {
            if let Some(integer) = number.as_i64() {
                Kind::Integer(integer.into())
            } else if let Some(integer) = number.as_u64() {
                Kind::Integer(integer.into())
            } else if let Some(float) = number.as_f64() {
                Kind::Float(float)
            } else {
                problems.push(Problem::new(DiagnosticCode::MalformedDocument, Some(locate(text, path))));
                Kind::Null
            }
        }
        YamlValue::String(text) => Kind::String(text.clone()),
        YamlValue::Sequence(items) => Kind::Array(
            items
                .iter()
                .map(|item| convert(text, item, path, problems))
                .collect(),
        ),
        YamlValue::Mapping(entries) => {
            let mut mapping = Mapping::new();
            for (key, item) in entries {
                let YamlValue::String(key) = key else {
                    problems.push(Problem::new(DiagnosticCode::UnsupportedKeyType, Some(locate(text, path))));
                    continue;
                };
                path.push(key.clone());
                let value = convert(text, item, path, problems);
                path.pop();
                mapping.insert(key.clone(), Member { key_span: None, value });
            }
            Kind::Mapping(mapping)
        }
        YamlValue::Tagged(_) => {
            problems.push(Problem::new(DiagnosticCode::UnsupportedTag, Some(locate(text, path))));
            Kind::Null
        }
    };
    Value::new(kind, None)
}

/// The key span of the nearest block-mapping entry enclosing `path` that
/// the locator can establish (flow collections have none), else the
/// document start.
fn locate(text: &str, path: &[String]) -> std::ops::Range<usize> {
    let segments: Vec<YamlPathSegment> = path.iter().map(|key| YamlPathSegment::Key(key.clone())).collect();
    (1..=segments.len())
        .rev()
        .find_map(|len| biscuit_file::locate_yaml_key(text, &segments[..len]))
        .unwrap_or(0..0)
}
