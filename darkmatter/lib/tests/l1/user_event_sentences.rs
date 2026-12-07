//! Shared proof that an event carries facts, never a sentence its producer
//! wrote: neither the prepared message nor any string in `detail` may contain
//! one.

use darkmatter::user_events::catalog::EventOccurrence;
use serde_json::Value;

fn strings<'a>(value: &'a Value, found: &mut Vec<&'a str>) {
    match value {
        Value::String(text) => found.push(text),
        Value::Array(items) => items.iter().for_each(|item| strings(item, found)),
        Value::Object(map) => map.values().for_each(|item| strings(item, found)),
        _ => {}
    }
}

/// Fail when the prepared message or any `detail` string contains one of
/// `sentences`, the text the producing code wrote for its own `Display`.
#[track_caller]
pub fn assert_no_generated_sentence<S: AsRef<str>>(occurrence: &EventOccurrence, sentences: &[S]) {
    let event = occurrence.finished();
    let facts = occurrence.facts();
    let mut detail = Vec::new();
    strings(facts.detail(), &mut detail);
    for sentence in sentences.iter().map(AsRef::as_ref).filter(|sentence| !sentence.trim().is_empty()) {
        let code = facts.classification.as_str();
        assert!(!event.message().contains(sentence), "{code}: the message repeats a generated sentence `{sentence}`:\n{}", event.message());
        for text in &detail {
            assert!(!text.contains(sentence), "{code}: a detail string carries a generated sentence `{sentence}`: {:#}", facts.detail());
        }
    }
}

/// [`assert_no_generated_sentence`] over the `Display` of `error` and of every
/// error in its source chain, plus `inner`, the message fields the chain does
/// not expose.
#[track_caller]
pub fn assert_no_inner_sentence(error: &(dyn std::error::Error + 'static), occurrence: &EventOccurrence, inner: &[&str]) {
    let mut sentences: Vec<String> = inner.iter().map(|sentence| (*sentence).to_string()).collect();
    let mut current = Some(error);
    while let Some(error) = current {
        sentences.push(error.to_string());
        current = error.source();
    }
    assert_no_generated_sentence(occurrence, &sentences);
}

/// Detail fields that quote someone else's words wherever they are declared,
/// with whose words they are.
const QUOTED: &[(&str, &str)] = &[
    ("parser_message", "a third-party parser: YAML, JSON, JSON5, URL, Markdown, glob, ignore file, or highlighter"),
    ("parser_error", "the data file's parser"),
    ("validator_message", "the JSON Schema validator"),
    ("provider_message", "an agent provider, a spawned program, or the HTTP client"),
    ("native_line", "a line of the provider's own output"),
    ("renderer_message", "the render-tree renderer"),
    ("os_error", "the operating system"),
    ("git_error", "Git"),
    ("glob_error", "the glob compiler"),
    ("host_error", "the host tool whose registered function refused a call"),
    ("provider_error", "the Git provider client's refusal of a query"),
    ("authored_message", "the document author's own `message:` text"),
];

/// Sentence-shaped names that are not sentences, or are a document or schema
/// author's words, in exactly these templates.
const AUTHORED_OR_TOKEN: &[(&str, &str, &str)] = &[
    ("parameters/missing", "description", "the schema author's description of the input"),
    ("parameters/removed", "replacement", "the schema author's replacement advice"),
    ("config/invalid-value", "replacement", "the configuration schema's replacement advice"),
    ("lifecycle/removed", "replacement", "the name that replaces a renamed event or a retired name"),
    ("integration/malformed", "cause", "the reason token of the schema refusal behind it"),
    ("directive/malformed", "text", "the directive line as written"),
    ("image/malformed-url", "failure", "the resolver's failure class token"),
    ("image/missing-file", "failure", "the resolver's failure class token"),
    ("image/unsupported", "failure", "the resolver's failure class token"),
    ("link/malformed", "failure", "the resolver's failure class token"),
    ("link/malformed-url", "failure", "the resolver's failure class token"),
    ("link/missing-file", "failure", "the resolver's failure class token"),
    ("parameters/malformed-path", "failure", "the resolver's failure class token"),
    ("parameters/missing-file", "failure", "the resolver's failure class token"),
    ("sequence/missing-file", "failure", "the resolver's failure class token"),
    ("system/file/not-readable", "failure", "the resolver's failure class token"),
    ("transclude/malformed-path", "failure", "the resolver's failure class token"),
    ("transclude/malformed-url", "failure", "the resolver's failure class token"),
    ("transclude/missing-file", "failure", "the resolver's failure class token"),
    ("transclude/not-approved", "failure", "the resolver's failure class token"),
    ("transclude/not-readable", "failure", "the resolver's failure class token"),
    ("transclude/not-ready", "failure", "the resolver's failure class token"),
];

/// Fields a Darkmatter producer still fills with a sentence it wrote. Each
/// entry leaves when its producer sends typed facts.
const PENDING_DARKMATTER: &[(&str, &str, &str)] = &[
];

/// Fields only Claudine's producers still fill with a sentence.
const PENDING_CLAUDINE: &[(&str, &str, &str)] = &[
    ("lifecycle/failed", "description", "a failed action (Darkmatter's untyped executor failures included), prep, initialize, or requeue with no classified cause"),
];

/// A [`QUOTED`] name that some producer of the template still fills with a
/// Darkmatter sentence; the name stays legitimate for the template's
/// external quotations.
const QUOTED_BUT_ALSO_OWN: &[(&str, &str, &str)] = &[
];

fn sentence_capable(name: &str) -> bool {
    const NAMES: [&str; 12] =
        ["description", "replacement", "message", "failure", "cause", "explanation", "detail", "summary", "text", "why", "note", "hint"];
    const ENDINGS: [&str; 7] = ["_message", "_error", "_line", "_text", "_description", "_explanation", "_summary"];
    NAMES.contains(&name) || ENDINGS.iter().any(|ending| name.ends_with(ending)) || name.starts_with("note_") || name.starts_with("hint_")
}

/// Every free-string detail field a shipped template declares under a
/// sentence-shaped name, as `(template, field)`.
fn declared_sentence_fields() -> Vec<(&'static str, String)> {
    let mut found = Vec::new();
    for (prefix, source) in darkmatter::user_events::catalog::embedded_sources() {
        let frontmatter = source.split("\n---").next().unwrap_or_default();
        for line in frontmatter.lines() {
            let Some((name, declared)) = line.trim_start().split_once(": ") else { continue };
            let is_string = declared == "string" || declared.starts_with("string ") || declared.starts_with("string(");
            if line.starts_with(' ') && is_string && sentence_capable(name) {
                found.push((*prefix, name.to_string()));
            }
        }
    }
    found.sort();
    found.dedup();
    found
}

/// A shipped template may declare a sentence-shaped string in `detail` only
/// where this file says whose words it carries. A new such field, in any
/// template, fails here until it is a typed fact or is listed with its owner.
#[test]
fn no_shipped_detail_declares_an_unowned_sentence_field() {
    let declared = declared_sentence_fields();
    assert!(declared.len() > 100, "the scan found only {} fields", declared.len());
    let exact: Vec<(&str, &str)> = AUTHORED_OR_TOKEN.iter().chain(PENDING_DARKMATTER).chain(PENDING_CLAUDINE)
        .map(|(template, field, _)| (*template, *field)).collect();
    let unowned: Vec<_> = declared.iter()
        .filter(|(template, field)| !QUOTED.iter().any(|(name, _)| name == field) && !exact.contains(&(*template, field.as_str())))
        .collect();
    assert!(unowned.is_empty(), "sentence-shaped detail fields with no stated owner: {unowned:?}");

    let stale: Vec<(&str, &str)> = exact.iter().copied().chain(QUOTED_BUT_ALSO_OWN.iter().map(|(template, field, _)| (*template, *field)))
        .filter(|(template, field)| !declared.iter().any(|(found, name)| found == template && name == field))
        .collect();
    assert!(stale.is_empty(), "listed fields no template declares any more: {stale:?}");
    for (name, _) in QUOTED {
        assert!(declared.iter().any(|(_, field)| field == name), "no template declares the quotation `{name}`");
    }
}
