//! Strict reading of one Markdown document's frontmatter.
//!
//! Only the leading fenced block is read; the body is never parsed. Every
//! location is a byte span in the whole document, translated from the YAML
//! payload's own offsets.

use std::collections::BTreeMap;

use biscuit_file::frontmatter::{FrontmatterEnvelopeError, extract_frontmatter_block, line_spans};
use biscuit_file::serde_yaml_ng::{self, Mapping, Value};
use biscuit_file::{YamlDiagnosticCode, YamlPathSegment, analyze_yaml, locate_yaml_key, locate_yaml_value};
use serde::Deserialize;
use sniff::filesystem::docs::{BlastRadiusParse, parse_blast_radius_detailed};

use crate::report::{DiagnosticCode, Span};
use crate::side::{MAX_DOCUMENT_HEADER_BYTES, MAX_FRONTMATTER_BYTES};

pub(super) const BLAST_RADIUS: &str = "blast_radius";
pub(super) const KIND: &str = "kind";

/// Elements past this many in one `blast_radius` are located at the field
/// rather than individually: each lookup is a lexical scan of the payload.
const MAX_LOCATED_ELEMENTS: usize = 256;

/// What one document's content says, independent of side and path, so it
/// is computed once per content digest.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum DocFacts {
    /// The frontmatter payload exceeds [`MAX_FRONTMATTER_BYTES`].
    FrontmatterTooLarge { location: Span },
    /// The frontmatter cannot be read as one strict YAML mapping.
    Malformed(Vec<Problem>),
    /// No frontmatter, or a readable one (possibly without declarations).
    Read(Declarations),
}

/// A located strictness problem; never carries YAML text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Problem {
    pub code: DiagnosticCode,
    pub location: Option<Span>,
}

/// The `kind` field, which only classifies the document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum KindFact {
    Absent,
    Written(String),
    Invalid { location: Option<Span> },
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Declarations {
    pub kind: KindFact,
    pub blast_radius: BlastRadiusParse,
    /// The `blast_radius` value (or key, when the value has no single-line
    /// span).
    pub field_location: Option<Span>,
    /// Located elements by index; an element missing here falls back to
    /// `field_location`.
    pub element_locations: BTreeMap<usize, Span>,
    /// `(raw, interpreted_target)` for every `blast_radius` string whose
    /// interpretation can vary by checkout root or host OS (rooted paths,
    /// backslash-bearing paths, and Windows drive prefixes). The comparison
    /// identity binds them; `None` means documentation matching rejects the
    /// entry as invalid.
    pub interpreted: Vec<(String, Option<String>)>,
}

impl Declarations {
    fn none() -> Self {
        Self {
            kind: KindFact::Absent,
            blast_radius: BlastRadiusParse::default(),
            field_location: None,
            element_locations: BTreeMap::new(),
            interpreted: Vec::new(),
        }
    }

    pub(super) fn element_location(&self, index: usize) -> Option<Span> {
        self.element_locations.get(&index).copied().or(self.field_location)
    }
}

/// Read the frontmatter of a document whose leading bytes are `bytes`;
/// `complete` says they are the whole document, so the end of `bytes` is
/// the end of the file rather than a cut. `repo_root` is passed through to
/// Sniff's path normalization.
pub(super) fn read_document(bytes: &[u8], complete: bool, repo_root: &std::path::Path) -> DocFacts {
    #[cfg(feature = "test-fixtures")]
    crate::testing::record(crate::testing::Parser::Documentation, bytes);
    let window_len = bytes.len().min(MAX_DOCUMENT_HEADER_BYTES);
    let truncated = !complete || window_len < bytes.len();
    let (text, invalid_utf8) = match std::str::from_utf8(&bytes[..window_len]) {
        Ok(text) => (text, false),
        Err(error) => {
            let valid = &bytes[..error.valid_up_to()];
            // An incomplete final character is the window's cut only when
            // the file goes on past it; at the end of the file it is damage.
            let invalid = error.error_len().is_some() || !truncated;
            (std::str::from_utf8(valid).unwrap_or_default(), invalid)
        }
    };
    let cut = truncated || text.len() < window_len;
    let start = Span::starting_at(text, 0);

    let extraction = match extract_frontmatter_block(text) {
        Ok(extraction) => extraction,
        Err(FrontmatterEnvelopeError::FenceMismatch { .. }) => {
            return DocFacts::Malformed(vec![Problem {
                code: DiagnosticCode::MalformedDocument,
                location: Some(start),
            }]);
        }
    };
    let Some(extraction) = extraction else {
        if cut && opens_with_fence(text) {
            // The closing fence may lie past what was scanned or decoded.
            return if invalid_utf8 {
                DocFacts::Malformed(vec![Problem {
                    code: DiagnosticCode::MalformedDocument,
                    location: Some(Span::starting_at(text, text.len())),
                }])
            } else {
                DocFacts::FrontmatterTooLarge { location: start }
            };
        }
        return DocFacts::Read(Declarations::none());
    };
    if extraction.yaml.len() > MAX_FRONTMATTER_BYTES {
        return DocFacts::FrontmatterTooLarge { location: start };
    }
    // A closing fence ending exactly at the cut may be a longer line.
    if cut && extraction.block_span.end == text.len() && !text.ends_with(['\n', '\r']) {
        return if invalid_utf8 {
            DocFacts::Malformed(vec![Problem {
                code: DiagnosticCode::MalformedDocument,
                location: Some(Span::starting_at(text, text.len())),
            }])
        } else {
            DocFacts::FrontmatterTooLarge { location: start }
        };
    }

    let payload = Payload {
        text,
        yaml: extraction.yaml,
        base: extraction.yaml_span.start,
    };
    match payload.load_strict() {
        Err(problems) => DocFacts::Malformed(problems),
        Ok(None) => DocFacts::Read(Declarations::none()),
        Ok(Some(root)) => DocFacts::Read(payload.declarations(&root, repo_root)),
    }
}

/// How many leading bytes of a document [`read_document`] needs to reach
/// the same result as it would on the whole document. A prefix shorter
/// than the document is read with `complete: false`; one equal to it, which
/// only a document within [`MAX_DOCUMENT_HEADER_BYTES`] can have, with
/// `complete: true`.
///
/// That is through the terminator of the first closing line: the next `---`
/// line after a `---` opener, or the next line repeating a near-miss opener
/// (a dash run of four or more), whose YAML interior alone decides
/// [`read_document`]'s near-miss diagnostic. It is nothing for a document
/// whose first line cannot open a fence or whose near-miss opener is never
/// repeated (either reads as having no frontmatter), and the whole window
/// otherwise (an unclosed `---` fence, or a closing line that ends at the
/// cut, the end of the file, or invalid UTF-8).
///
/// The decision is structural: lines split and trim exactly as
/// `extract_frontmatter_block` and [`opens_with_fence`] see them, no YAML
/// is parsed, and nothing past the deciding line is examined (or
/// UTF-8-validated) except the byte after a lone-CR terminator, which tells
/// it from CRLF; only the terminator search of a line holding an invalid
/// byte reads on to that line's end. Each line's search stops at its first
/// CR or LF, so the work is linear in the bytes examined. The per-content
/// cache behind [`read_document`] holds the only semantic parse. A
/// [`crate::side::DocumentHeader`] keeps this length as `selected`.
pub(crate) fn header_len(bytes: &[u8]) -> usize {
    let (kept, _scanned) = header_scan(bytes);
    kept
}

/// [`header_len`] and how many leading bytes the decision examined.
pub(super) fn header_scan(bytes: &[u8]) -> (usize, usize) {
    let mut scan = HeaderScan::new(bytes);
    let kept = match scan.envelope() {
        Envelope::Absent => 0,
        Envelope::Closed { end, terminated: true } => end,
        Envelope::Closed { terminated: false, .. } | Envelope::Undecided => scan.window.len(),
    };
    scan.record();
    (kept, scan.scanned)
}

/// Whether `bytes` open with a closed frontmatter envelope, by the same
/// structural decision as [`header_len`]: a `---` line closed by the next
/// `---` line, or a near-miss dash run closed by the next line repeating
/// it. `complete` says `bytes` is the whole document, so a closing line
/// ending at its last byte is the end of the file rather than a cut.
///
/// Rust source cannot open with either line, so Cargo module discovery
/// takes this as proof that a Markdown path is not a Rust module. Only the
/// first [`MAX_DOCUMENT_HEADER_BYTES`] are scanned: a closing line past them
/// gives `false`, whatever `complete` says.
pub(crate) fn opens_closed_envelope(bytes: &[u8], complete: bool) -> bool {
    let mut scan = HeaderScan::new(bytes);
    let closed = match scan.envelope() {
        Envelope::Closed { terminated: true, .. } => true,
        Envelope::Closed { end, terminated: false } => complete && end == bytes.len(),
        Envelope::Absent | Envelope::Undecided => false,
    };
    scan.record();
    closed
}

/// What the leading lines of a document's header window open with.
enum Envelope {
    /// No fence: the first line cannot open one, or a near-miss opener is
    /// never repeated.
    Absent,
    /// The closing line ends at `end`, after its terminator when
    /// `terminated`, otherwise at the cut, the end of the file, or invalid
    /// UTF-8.
    Closed { end: usize, terminated: bool },
    /// A `---` opener with no closing line in the window.
    Undecided,
}

/// One line of the window's valid UTF-8 prefix, as `line_spans` splits it
/// (LF, CRLF, and lone-CR terminators).
struct ScannedLine<'a> {
    content: &'a str,
    /// Just past the terminator, or past the content when unterminated.
    end: usize,
    terminated: bool,
}

struct HeaderScan<'a> {
    window: &'a [u8],
    /// The furthest byte any line search examined, including the byte after
    /// a CR that tells CRLF from a lone CR.
    scanned: usize,
    /// The bytes every line search examined, summed: each search starts at
    /// the previous line's end and stops at the first terminator, so this
    /// stays within `scanned` plus one byte per lone CR.
    searched: usize,
}

impl<'a> HeaderScan<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self {
            window: &bytes[..bytes.len().min(MAX_DOCUMENT_HEADER_BYTES)],
            scanned: 0,
            searched: 0,
        }
    }

    /// Count one line search that started at `start` and examined the bytes
    /// before `end`.
    fn examine(&mut self, start: usize, end: usize) {
        self.scanned = self.scanned.max(end);
        self.searched += end - start;
    }

    fn record(&self) {
        #[cfg(feature = "test-fixtures")]
        crate::testing::record(crate::testing::Parser::DocumentHeader, &self.window[..self.scanned]);
    }

    fn envelope(&mut self) -> Envelope {
        let bom = if self.window.starts_with("\u{feff}".as_bytes()) { 3 } else { 0 };
        // Any character other than a dash or whitespace rules out both
        // `---` and a near-miss opener on this first line, which
        // `extract_frontmatter_block` and `opens_with_fence` split alike.
        let first = match self.line(bom, could_open) {
            Some(Some(line)) => line,
            Some(None) | None => return Envelope::Absent,
        };
        let run = first.content.trim();
        let near_miss = run.len() >= 4 && run.bytes().all(|byte| byte == b'-');
        if run == "---" || near_miss {
            return match self.closing(first.end, run) {
                Some(line) => Envelope::Closed { end: line.end, terminated: line.terminated },
                // `detect_near_miss_fence` reads only the lines up to the
                // first repetition; without one the document has no
                // frontmatter.
                None if near_miss => Envelope::Absent,
                None => Envelope::Undecided,
            };
        }
        Envelope::Absent
    }

    /// The first later line whose trimmed content is `fence`.
    fn closing(&mut self, mut start: usize, fence: &str) -> Option<ScannedLine<'a>> {
        while let Some(line) = self.any_line(start) {
            if line.content.trim() == fence {
                return Some(line);
            }
            start = line.end;
        }
        None
    }

    /// The line starting at `start` as [`HeaderScan::line`] reads it when
    /// every character is allowed, or `None` when the decoded text ends
    /// there. Each line is found with one terminator search, which stops at
    /// the line's first CR or LF, and checked with one UTF-8 validation,
    /// rather than decoded character by character, because an undecided
    /// `---` opener searches the whole window. A line holding an invalid byte
    /// is still searched to its terminator.
    fn any_line(&mut self, start: usize) -> Option<ScannedLine<'a>> {
        let rest = &self.window[start..];
        let (terminator, examined) = line_end(rest);
        self.examine(start, start + examined);
        let (content_len, terminator) = match terminator {
            Some((content_len, terminator)) => (content_len, Some(terminator)),
            None => (rest.len(), None),
        };
        match std::str::from_utf8(&rest[..content_len]) {
            Ok(_) if content_len == 0 && terminator.is_none() => None,
            Ok(content) => Some(ScannedLine {
                content,
                end: start + content_len + terminator.unwrap_or(0),
                terminated: terminator.is_some(),
            }),
            // An invalid or incomplete character ends the decoded text, and
            // the line with it.
            Err(error) => {
                let valid = error.valid_up_to();
                (valid > 0).then(|| ScannedLine {
                    content: std::str::from_utf8(&rest[..valid]).unwrap_or_default(),
                    end: start + valid,
                    terminated: false,
                })
            }
        }
    }

    /// The line starting at `start`: `Some(None)` when the decoded text ends
    /// there, `None` as soon as a character fails `allowed`.
    fn line(&mut self, start: usize, allowed: impl Fn(char) -> bool) -> Option<Option<ScannedLine<'a>>> {
        let window = self.window;
        let mut at = start;
        let (terminator, examined) = loop {
            let Some(&byte) = window.get(at) else { break (None, at) };
            if byte == b'\n' || byte == b'\r' {
                let next = window.get(at + 1);
                let crlf = byte == b'\r' && next == Some(&b'\n');
                let peeked = byte == b'\r' && next.is_some();
                break (Some(1 + usize::from(crlf)), at + 1 + usize::from(peeked));
            }
            // An invalid or incomplete character ends the decoded text.
            let Some(decoded) = decode(&window[at..]) else { break (None, at + 1) };
            if !allowed(decoded) {
                self.examine(start, at + decoded.len_utf8());
                return None;
            }
            at += decoded.len_utf8();
        };
        self.examine(start, examined);
        let content = std::str::from_utf8(&window[start..at]).unwrap_or_default();
        Some(match terminator {
            Some(len) => Some(ScannedLine {
                content,
                end: at + len,
                terminated: true,
            }),
            None if at == start => None,
            None => Some(ScannedLine {
                content,
                end: at,
                terminated: false,
            }),
        })
    }
}

/// Where the first line of `bytes` ends, as `line_spans` splits lines: the
/// offset of its LF, CRLF, or lone-CR terminator and the terminator's
/// length, then how many leading bytes the search examined (through the
/// terminator, and one byte past a CR to tell CRLF from a lone CR). Neither
/// byte occurs inside a multi-byte UTF-8 character.
fn line_end(bytes: &[u8]) -> (Option<(usize, usize)>, usize) {
    // One search for whichever terminator comes first: searching for LF
    // alone would read past every lone CR before it, and the next line would
    // read those bytes again. `memchr2` stays fast in unoptimized builds.
    let Some(at) = memchr::memchr2(b'\n', b'\r', bytes) else {
        return (None, bytes.len());
    };
    match (bytes[at], bytes.get(at + 1)) {
        (b'\n', _) => (Some((at, 1)), at + 1),
        (_, Some(b'\n')) => (Some((at, 2)), at + 2),
        (_, Some(_)) => (Some((at, 1)), at + 2),
        (_, None) => (Some((at, 1)), at + 1),
    }
}

fn could_open(character: char) -> bool {
    character == '-' || character.is_whitespace()
}

/// The character at the start of `bytes`, or `None` when it is not valid
/// (or not complete) UTF-8.
fn decode(bytes: &[u8]) -> Option<char> {
    if let Some(&byte) = bytes.first().filter(|byte| byte.is_ascii()) {
        return Some(char::from(byte));
    }
    let chunk = &bytes[..bytes.len().min(4)];
    let valid = match std::str::from_utf8(chunk) {
        Ok(text) => text,
        Err(error) => std::str::from_utf8(&chunk[..error.valid_up_to()]).unwrap_or_default(),
    };
    valid.chars().next()
}

fn has_drive_prefix(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

/// Whether Sniff's native `Path` normalization of `raw` can differ across
/// checkout roots or operating systems.
///
/// Checking both `raw` and Sniff's normalized `Path` catches spellings such as
/// `./C:src/lib.rs` whose leading `.` removal exposes a Windows drive prefix.
/// Portable slash-separated relative paths (such as `src/lib.rs` or
/// `./src/./lib.rs`) return `false`, keeping their comparison identity
/// identical on every host and checkout location.
fn is_context_sensitive_path(raw: &str, normalized: &std::path::Path) -> bool {
    let path = std::path::Path::new(raw);
    path.is_absolute()
        || path.has_root()
        || raw.contains('\\')
        || has_drive_prefix(raw)
        || normalized.to_str().is_some_and(has_drive_prefix)
}

/// Whether the first line of `text`, split as `extract_frontmatter_block`
/// splits it (LF, CRLF, or lone CR) and without a BOM, trims to `---`.
fn opens_with_fence(text: &str) -> bool {
    let (terminator, _) = line_end(text.as_bytes());
    let first = &text[..terminator.map_or(text.len(), |(at, _)| at)];
    first.strip_prefix('\u{feff}').unwrap_or(first).trim() == "---"
}

/// The YAML payload and where it sits in the document.
struct Payload<'a> {
    /// The decoded document prefix all spans index into.
    text: &'a str,
    yaml: &'a str,
    /// Byte offset of `yaml` in `text`.
    base: usize,
}

impl Payload<'_> {
    fn span(&self, range: std::ops::Range<usize>) -> Span {
        Span::of(self.text, self.base + range.start, self.base + range.end)
    }

    fn point(&self, offset: usize) -> Span {
        Span::starting_at(self.text, self.base + offset)
    }

    fn problem(&self, code: DiagnosticCode, offset: Option<usize>) -> Problem {
        Problem {
            code,
            location: Some(self.point(offset.unwrap_or(0))),
        }
    }

    /// The single root mapping, `None` for an empty payload, or every
    /// strictness problem found.
    fn load_strict(&self) -> Result<Option<Mapping>, Vec<Problem>> {
        let mut documents = Vec::new();
        for document in serde_yaml_ng::Deserializer::from_str(self.yaml) {
            match Value::deserialize(document) {
                Ok(value) => documents.push(value),
                Err(error) => {
                    let offset = error.location().map(|location| location.index());
                    // The deserializer repeats a failure forever.
                    return Err(vec![if documents.is_empty() {
                        self.first_document_failure(offset)
                    } else {
                        self.problem(DiagnosticCode::TrailingContent, offset)
                    }]);
                }
            }
        }
        if documents.len() > 1 {
            return Err(vec![
                self.problem(DiagnosticCode::MultipleDocuments, self.second_document_marker()),
            ]);
        }
        let root = match documents.pop() {
            None | Some(Value::Null) => return Ok(None),
            Some(Value::Mapping(root)) => root,
            Some(_) => return Err(vec![self.problem(DiagnosticCode::MalformedDocument, None)]),
        };
        let mut problems = Vec::new();
        self.check_mapping(&root, &mut Vec::new(), &mut problems);
        if problems.is_empty() {
            Ok(Some(root))
        } else {
            Err(problems)
        }
    }

    /// A parse failure of the only (first) document. Serde reports a
    /// duplicate key at the enclosing mapping, so the lexical analysis
    /// supplies the duplicate's own span: it reports every occurrence of a
    /// conflicting key in source order, and the first repeated spelling is
    /// the first redefinition.
    fn first_document_failure(&self, offset: Option<usize>) -> Problem {
        let analysis = analyze_yaml(self.yaml);
        let occurrences: Vec<_> = analysis
            .diagnostics()
            .iter()
            .filter(|diagnostic| diagnostic.code == YamlDiagnosticCode::DuplicateKey)
            .map(|diagnostic| diagnostic.span.clone())
            .collect();
        let spelling = |range: &std::ops::Range<usize>| self.yaml.get(range.clone());
        let duplicate = occurrences
            .iter()
            .enumerate()
            .find(|(at, range)| occurrences[..*at].iter().any(|earlier| spelling(earlier) == spelling(range)))
            .map(|(_, range)| range.clone())
            .or_else(|| occurrences.first().cloned());
        match duplicate {
            Some(range) => Problem {
                code: DiagnosticCode::DuplicateKey,
                location: Some(self.span(range)),
            },
            None => self.problem(DiagnosticCode::MalformedDocument, offset),
        }
    }

    /// Offset of the first line that starts a second document (`---` or
    /// `...` followed by whitespace or the line end).
    fn second_document_marker(&self) -> Option<usize> {
        line_spans(self.yaml).into_iter().find_map(|line| {
            let content = &self.yaml[line.start..line.content_end];
            let is_marker = ["---", "..."].iter().any(|marker| {
                content
                    .strip_prefix(marker)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '\t']))
            });
            is_marker.then_some(line.start)
        })
    }

    fn check_strict(&self, value: &Value, path: &mut Vec<YamlPathSegment>, problems: &mut Vec<Problem>) {
        match value {
            Value::Tagged(_) => problems.push(Problem {
                code: DiagnosticCode::UnsupportedTag,
                location: Some(self.locate_nearest(path)),
            }),
            Value::Sequence(items) => {
                for (index, item) in items.iter().enumerate() {
                    path.push(YamlPathSegment::Index(index));
                    self.check_strict(item, path, problems);
                    path.pop();
                }
            }
            Value::Mapping(mapping) => self.check_mapping(mapping, path, problems),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
        }
    }

    fn check_mapping(&self, mapping: &Mapping, path: &mut Vec<YamlPathSegment>, problems: &mut Vec<Problem>) {
        for (key, item) in mapping {
            let Value::String(key) = key else {
                problems.push(Problem {
                    code: DiagnosticCode::UnsupportedKeyType,
                    location: Some(self.locate_nearest(path)),
                });
                continue;
            };
            path.push(YamlPathSegment::Key(key.clone()));
            self.check_strict(item, path, problems);
            path.pop();
        }
    }

    /// The span of the value at `path`, or of its nearest locatable
    /// ancestor, or the payload start.
    fn locate_nearest(&self, path: &[YamlPathSegment]) -> Span {
        (1..=path.len())
            .rev()
            .find_map(|len| self.locate(&path[..len]))
            .unwrap_or_else(|| self.point(0))
    }

    /// The value's span, or its key's when the value has no single-line span.
    fn locate(&self, path: &[YamlPathSegment]) -> Option<Span> {
        locate_yaml_value(self.yaml, path)
            .map(|location| location.span)
            .or_else(|| locate_yaml_key(self.yaml, path))
            .map(|range| self.span(range))
    }

    fn declarations(&self, root: &Mapping, repo_root: &std::path::Path) -> Declarations {
        let kind = match root.get(KIND) {
            None => KindFact::Absent,
            Some(Value::String(kind)) => KindFact::Written(kind.clone()),
            Some(_) => KindFact::Invalid {
                location: self.locate(&[YamlPathSegment::Key(KIND.to_owned())]),
            },
        };
        let value = root.get(BLAST_RADIUS);
        let blast_radius = parse_blast_radius_detailed(value, repo_root);
        let field = YamlPathSegment::Key(BLAST_RADIUS.to_owned());
        let field_location = value.and_then(|_| self.locate(std::slice::from_ref(&field)));
        let element_locations = match value {
            Some(Value::Sequence(items)) => (0..items.len().min(MAX_LOCATED_ELEMENTS))
                .filter_map(|index| {
                    let path = [field.clone(), YamlPathSegment::Index(index)];
                    locate_yaml_value(self.yaml, &path).map(|location| (index, self.span(location.span)))
                })
                .collect(),
            _ => BTreeMap::new(),
        };
        let interpreted = match value {
            Some(Value::Sequence(items)) => blast_radius
                .entries
                .iter()
                .filter_map(|entry| {
                    let Some(Value::String(raw)) = items.get(entry.index) else {
                        return None;
                    };
                    is_context_sensitive_path(raw, &entry.path)
                        .then(|| (raw.clone(), super::relative_target(&entry.path)))
                })
                .collect(),
            _ => Vec::new(),
        };
        Declarations {
            kind,
            blast_radius,
            field_location,
            element_locations,
            interpreted,
        }
    }
}

#[cfg(test)]
mod tests;
