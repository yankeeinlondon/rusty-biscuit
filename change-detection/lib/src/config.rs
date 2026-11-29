//! Structured comparison of TOML, JSON, and YAML values (Rule 7).
//!
//! Each format has a strict loader that turns one side's bytes into the
//! shared [`Value`] tree or a list of located [`Problem`]s; nothing here ever
//! keeps parser message text. [`ParseCache`] shares one parse per
//! `(format, content digest)` between the generic diff and the Cargo readers.
//! The wire contract is the "Configuration changes" section of
//! `docs/report.md`.

mod json_loader;
mod toml_loader;
mod yaml_loader;

#[cfg(test)]
mod tests;

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::rc::Rc;

use biscuit_file::toml_crate::value::Datetime;

use crate::report::{
    Analysis, ConfigChange, ConfigChangeKind, ConfigFormat, Diagnostic, DiagnosticCode, Digest,
    GitPath, Limit, LimitCode, Side, SideOrBoth, Span, ValueType,
};
use crate::side::Findings;

/// The configuration format of `path`, chosen by its file name: `.toml`,
/// `.json`, `.yaml`, or `.yml` (ASCII case-insensitive), and the Cargo
/// lockfile name `Cargo.lock`.
pub(crate) fn format_for(path: &[u8]) -> Option<ConfigFormat> {
    let name = path.rsplit(|byte| *byte == b'/').next().unwrap_or(path);
    if name == b"Cargo.lock" {
        return Some(ConfigFormat::Toml);
    }
    let ends_with = |suffix: &[u8]| {
        name.len() > suffix.len() && name[name.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
    };
    if ends_with(b".toml") {
        Some(ConfigFormat::Toml)
    } else if ends_with(b".json") {
        Some(ConfigFormat::Json)
    } else if ends_with(b".yaml") || ends_with(b".yml") {
        Some(ConfigFormat::Yaml)
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// Value model

/// One parsed value. `span` is the byte range the parser established for it
/// (TOML only; JSON and YAML locations come from locators on demand).
#[derive(Debug, Clone)]
pub(crate) struct Value {
    pub kind: Kind,
    pub span: Option<Range<usize>>,
}

/// A mapping keyed by literal key text, independent of source order.
pub(crate) type Mapping = BTreeMap<String, Member>;

/// One mapping entry: the key's span (when established) and its value.
#[derive(Debug, Clone)]
pub(crate) struct Member {
    pub key_span: Option<Range<usize>>,
    pub value: Value,
}

#[derive(Debug, Clone)]
pub(crate) enum Kind {
    Null,
    Boolean(bool),
    Integer(i128),
    Float(f64),
    String(String),
    /// A TOML date and/or time; its [`ValueType`] follows which parts exist.
    Datetime(Datetime),
    Array(Vec<Value>),
    Mapping(Mapping),
}

impl Value {
    pub(crate) fn new(kind: Kind, span: Option<Range<usize>>) -> Self {
        Self { kind, span }
    }

    pub(crate) fn value_type(&self) -> ValueType {
        match &self.kind {
            Kind::Null => ValueType::Null,
            Kind::Boolean(_) => ValueType::Boolean,
            Kind::Integer(_) => ValueType::Integer,
            Kind::Float(_) => ValueType::Float,
            Kind::String(_) => ValueType::String,
            Kind::Array(_) => ValueType::Array,
            Kind::Mapping(_) => ValueType::Mapping,
            Kind::Datetime(datetime) => match (datetime.date, datetime.time, datetime.offset) {
                (_, _, Some(_)) => ValueType::OffsetDatetime,
                (Some(_), Some(_), None) => ValueType::LocalDatetime,
                (Some(_), None, None) => ValueType::LocalDate,
                (None, _, None) => ValueType::LocalTime,
            },
        }
    }

    pub(crate) fn as_mapping(&self) -> Option<&Mapping> {
        match &self.kind {
            Kind::Mapping(mapping) => Some(mapping),
            _ => None,
        }
    }

    pub(crate) fn as_str(&self) -> Option<&str> {
        match &self.kind {
            Kind::String(text) => Some(text),
            _ => None,
        }
    }

    pub(crate) fn as_bool(&self) -> Option<bool> {
        match self.kind {
            Kind::Boolean(value) => Some(value),
            _ => None,
        }
    }

    pub(crate) fn as_integer(&self) -> Option<i128> {
        match self.kind {
            Kind::Integer(value) => Some(value),
            _ => None,
        }
    }

    pub(crate) fn as_array(&self) -> Option<&[Value]> {
        match &self.kind {
            Kind::Array(items) => Some(items),
            _ => None,
        }
    }

    /// Semantic equality: mapping order and spans are ignored, scalar types
    /// are exact, and arrays compare element by element in order.
    pub(crate) fn same(&self, other: &Value) -> bool {
        match (&self.kind, &other.kind) {
            (Kind::Null, Kind::Null) => true,
            (Kind::Boolean(a), Kind::Boolean(b)) => a == b,
            (Kind::Integer(a), Kind::Integer(b)) => a == b,
            // Bit equality keeps `0.0` and `-0.0` distinct; every NaN is one value.
            (Kind::Float(a), Kind::Float(b)) => (a.is_nan() && b.is_nan()) || a.to_bits() == b.to_bits(),
            (Kind::String(a), Kind::String(b)) => a == b,
            (Kind::Datetime(a), Kind::Datetime(b)) => a == b,
            (Kind::Array(a), Kind::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.same(y)),
            (Kind::Mapping(a), Kind::Mapping(b)) => {
                a.len() == b.len()
                    && a.iter().zip(b).all(|((ka, va), (kb, vb))| ka == kb && va.value.same(&vb.value))
            }
            _ => false,
        }
    }
}

// ---------------------------------------------------------------------------
// Parsed documents and the cache

/// A successfully loaded document and the text its spans index.
#[derive(Debug)]
pub(crate) struct Document {
    pub format: ConfigFormat,
    pub text: String,
    pub root: Value,
}

/// One reason a document could not be loaded. `at` is a byte range in the
/// document text (`end == start` when only a start is known).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Problem {
    pub code: DiagnosticCode,
    pub at: Option<Range<usize>>,
}

impl Problem {
    pub(crate) fn new(code: DiagnosticCode, at: Option<Range<usize>>) -> Self {
        Self { code, at }
    }
}

/// A document that failed to load. `text` is absent when the bytes are not
/// UTF-8, so no location can be given.
#[derive(Debug)]
pub(crate) struct Malformed {
    pub text: Option<String>,
    pub problems: Vec<Problem>,
}

impl Malformed {
    /// Push one located diagnostic per problem, for `operation` on `side`.
    pub(crate) fn report(&self, operation: Analysis, side: Side, path: &GitPath, findings: &mut Findings) {
        for problem in &self.problems {
            let mut diagnostic = Diagnostic::error(problem.code, operation).side(side).path(path.clone());
            if let (Some(text), Some(at)) = (&self.text, &problem.at) {
                diagnostic = diagnostic.location(span_of(text, at));
            }
            findings.diagnostic(diagnostic);
        }
    }
}

#[derive(Debug)]
pub(crate) enum Parsed {
    Valid(Document),
    Malformed(Malformed),
}

/// The span of byte range `at` in `text`; a start-only span when the range
/// is empty.
pub(crate) fn span_of(text: &str, at: &Range<usize>) -> Span {
    if at.end > at.start {
        Span::of(text, at.start, at.end)
    } else {
        Span::starting_at(text, at.start)
    }
}

/// Parses shared within one report, keyed by format and content digest, so
/// both the configuration diff and the Cargo readers use the same tree.
#[derive(Debug, Default)]
pub(crate) struct ParseCache {
    entries: RefCell<HashMap<(ConfigFormat, Digest), Rc<Parsed>>>,
}

impl ParseCache {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// The parse of `bytes` as `format`, computed once per distinct content.
    pub(crate) fn parse(&self, format: ConfigFormat, bytes: &[u8]) -> Rc<Parsed> {
        let key = (format, Digest::of_bytes(bytes));
        if let Some(parsed) = self.entries.borrow().get(&key) {
            return parsed.clone();
        }
        let parsed = Rc::new(load(format, bytes));
        self.entries.borrow_mut().insert(key, parsed.clone());
        parsed
    }
}

fn load(format: ConfigFormat, bytes: &[u8]) -> Parsed {
    #[cfg(feature = "test-fixtures")]
    crate::testing::record(crate::testing::Parser::Config, bytes);
    let Ok(text) = std::str::from_utf8(bytes) else {
        return Parsed::Malformed(Malformed {
            text: None,
            problems: vec![Problem::new(DiagnosticCode::MalformedDocument, None)],
        });
    };
    let result = match format {
        ConfigFormat::Toml => toml_loader::load(text),
        ConfigFormat::Json => json_loader::load(text),
        ConfigFormat::Yaml => yaml_loader::load(text),
    };
    match result {
        Ok(root) => Parsed::Valid(Document {
            format,
            text: text.to_owned(),
            root,
        }),
        Err(problems) => Parsed::Malformed(Malformed {
            text: Some(text.to_owned()),
            problems,
        }),
    }
}

// ---------------------------------------------------------------------------
// Comparison

/// Result of comparing one configuration file's side(s) within one format.
pub(crate) struct ConfigComparison {
    pub changes: Vec<ConfigChange>,
    /// `true` when every compared side parsed validly in `format`.
    pub analyzed: bool,
}

/// Compare one changed file's two sides. Each side is `(path, bytes)`; the
/// file's side is implied by its argument position.
///
/// A malformed side gets located `config` diagnostics and one
/// `structured_comparison_unavailable` limit, and no changes are returned
/// for the file. Equal values with different bytes yield one `bytes_only`
/// record with key `[]`; identical bytes parse once through `cache` so
/// malformed renames and mode changes still report their diagnostics, and
/// valid identical bytes yield no changes. A side that exists only on one
/// end is reported as the root key `[]` being added or removed.
pub(crate) fn compare_file(
    old: Option<(&GitPath, &[u8])>,
    new: Option<(&GitPath, &[u8])>,
    format: ConfigFormat,
    cache: &ParseCache,
    findings: &mut Findings,
) -> ConfigComparison {
    let old_parsed = old.map(|(path, bytes)| (path, cache.parse(format, bytes)));
    let new_parsed = new.map(|(path, bytes)| (path, cache.parse(format, bytes)));

    let mut malformed_sides: Vec<(Side, &GitPath)> = Vec::new();
    for (side, parsed) in [(Side::Old, &old_parsed), (Side::New, &new_parsed)] {
        if let Some((path, parsed)) = parsed
            && let Parsed::Malformed(malformed) = parsed.as_ref()
        {
            malformed.report(Analysis::Config, side, path, findings);
            malformed_sides.push((side, path));
        }
    }
    match malformed_sides.as_slice() {
        [] => {}
        [(_, old_path), (_, new_path)] if old_path == new_path => {
            findings.limit(unavailable(SideOrBoth::Both, old_path));
            return ConfigComparison {
                changes: Vec::new(),
                analyzed: false,
            };
        }
        sides => {
            for (side, path) in sides {
                findings.limit(unavailable((*side).into(), path));
            }
            return ConfigComparison {
                changes: Vec::new(),
                analyzed: false,
            };
        }
    }

    if let (Some((_, old_bytes)), Some((_, new_bytes))) = (old, new)
        && old_bytes == new_bytes
    {
        return ConfigComparison {
            changes: Vec::new(),
            analyzed: true,
        };
    }

    let document = |parsed: &Option<(&GitPath, Rc<Parsed>)>| -> Option<Rc<Parsed>> {
        parsed.as_ref().map(|(_, parsed)| parsed.clone())
    };
    let (old_doc, new_doc) = (document(&old_parsed), document(&new_parsed));
    let old_doc = old_doc.as_deref().and_then(valid);
    let new_doc = new_doc.as_deref().and_then(valid);

    let record = |key: Vec<String>, change: ConfigChangeKind| ConfigChange {
        old_path: old.map(|(path, _)| path.clone()),
        new_path: new.map(|(path, _)| path.clone()),
        format,
        key,
        change,
        old_type: None,
        new_type: None,
        old_location: None,
        new_location: None,
    };

    let changes = match (old_doc, new_doc) {
        (None, None) => {
            return ConfigComparison {
                changes: Vec::new(),
                analyzed: false,
            };
        }
        (None, Some(new_doc)) => vec![ConfigChange {
            new_type: Some(new_doc.root.value_type()),
            ..record(Vec::new(), ConfigChangeKind::Added)
        }],
        (Some(old_doc), None) => vec![ConfigChange {
            old_type: Some(old_doc.root.value_type()),
            ..record(Vec::new(), ConfigChangeKind::Removed)
        }],
        (Some(old_doc), Some(new_doc)) => {
            let mut deltas = Vec::new();
            let root_old = Located { value: &old_doc.root, key_span: None };
            let root_new = Located { value: &new_doc.root, key_span: None };
            diff(Some(root_old), Some(root_new), &mut Vec::new(), &mut deltas);
            if deltas.is_empty() {
                vec![record(Vec::new(), ConfigChangeKind::BytesOnly)]
            } else {
                deltas
                    .into_iter()
                    .map(|delta| {
                        let change = match (&delta.old, &delta.new) {
                            (None, _) => ConfigChangeKind::Added,
                            (_, None) => ConfigChangeKind::Removed,
                            (Some(a), Some(b)) if a.value.value_type() == b.value.value_type() => {
                                ConfigChangeKind::ValueChanged
                            }
                            _ => ConfigChangeKind::TypeChanged,
                        };
                        ConfigChange {
                            old_type: delta.old.as_ref().map(|located| located.value.value_type()),
                            new_type: delta.new.as_ref().map(|located| located.value.value_type()),
                            old_location: delta.old.as_ref().and_then(|located| locate(old_doc, &delta.key, located)),
                            new_location: delta.new.as_ref().and_then(|located| locate(new_doc, &delta.key, located)),
                            ..record(delta.key, change)
                        }
                    })
                    .collect()
            }
        }
    };
    ConfigComparison {
        changes,
        analyzed: true,
    }
}

fn valid(parsed: &Parsed) -> Option<&Document> {
    match parsed {
        Parsed::Valid(document) => Some(document),
        Parsed::Malformed(_) => None,
    }
}

fn unavailable(side: SideOrBoth, path: &GitPath) -> Limit {
    Limit::new(LimitCode::StructuredComparisonUnavailable, Analysis::Config)
        .side(side)
        .path(path.clone())
}

#[derive(Clone, Copy)]
struct Located<'a> {
    value: &'a Value,
    key_span: Option<&'a Range<usize>>,
}

struct Delta<'a> {
    key: Vec<String>,
    old: Option<Located<'a>>,
    new: Option<Located<'a>>,
}

/// Mappings recurse by key; every other value (arrays included) is compared
/// whole.
fn diff<'a>(old: Option<Located<'a>>, new: Option<Located<'a>>, key: &mut Vec<String>, out: &mut Vec<Delta<'a>>) {
    match (old, new) {
        (Some(a), Some(b)) => {
            if let (Some(map_a), Some(map_b)) = (a.value.as_mapping(), b.value.as_mapping()) {
                let mut names: Vec<&String> = map_a.keys().chain(map_b.keys()).collect();
                names.sort();
                names.dedup();
                for name in names {
                    let child = |map: &'a Mapping| {
                        map.get(name).map(|member| Located {
                            value: &member.value,
                            key_span: member.key_span.as_ref(),
                        })
                    };
                    key.push(name.clone());
                    diff(child(map_a), child(map_b), key, out);
                    key.pop();
                }
            } else if !a.value.same(b.value) {
                out.push(Delta { key: key.clone(), old, new });
            }
        }
        (None, None) => {}
        _ => out.push(Delta { key: key.clone(), old, new }),
    }
}

/// Where the entry at `key` was written on one side: the key's span for
/// TOML, the value's start for JSON, the key's span for block YAML. The
/// root has no location.
fn locate(document: &Document, key: &[String], located: &Located<'_>) -> Option<Span> {
    if key.is_empty() {
        return None;
    }
    let text = document.text.as_str();
    match document.format {
        ConfigFormat::Toml => located
            .key_span
            .or(located.value.span.as_ref())
            .map(|at| span_of(text, at)),
        ConfigFormat::Json => {
            biscuit_file::locate_json(text, &json_pointer(key)).map(|start| Span::starting_at(text, start))
        }
        ConfigFormat::Yaml => {
            let path: Vec<biscuit_file::YamlPathSegment> =
                key.iter().map(|segment| biscuit_file::YamlPathSegment::Key(segment.clone())).collect();
            biscuit_file::locate_yaml_key(text, &path).map(|at| span_of(text, &at))
        }
    }
}

/// An RFC 6901 pointer for literal key segments (`~` → `~0`, `/` → `~1`).
pub(crate) fn json_pointer(key: &[String]) -> String {
    let mut pointer = String::new();
    for segment in key {
        pointer.push('/');
        pointer.push_str(&segment.replace('~', "~0").replace('/', "~1"));
    }
    pointer
}
