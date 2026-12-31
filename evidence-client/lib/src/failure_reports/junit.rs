//! A strict reader for the JUnit XML report Nextest writes.
//!
//! A report either reads whole or is refused with the byte offset and element
//! path of the first problem; a prefix of a killed run's report never reads as
//! a small passing one. The one field read leniently is a test case's `time`:
//! an unusable value means unknown timing, while the case's outcome stands.
//!
//! Outcomes follow `scripts/ci-rollup.rs::parse_junit`: a `<failure>` or
//! `<error>` child fails a case, `<skipped>` skips it, and the first of those
//! decides. Nextest's retry records (`<flakyFailure>`, `<flakyError>`,
//! `<rerunFailure>`, `<rerunError>`) change nothing, so a test that passed on
//! a retry is passed and one whose every attempt failed is failed by its own
//! `<failure>`.
//!
//! Nextest reports each setup script as a `<testsuite>` named
//! `@setup-script:{script-id}` holding one `<testcase>` for the script. Those
//! suites are validated like any other and then left out of the result: a
//! setup script is not a test.

use std::collections::BTreeSet;

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use thiserror::Error;

/// The `<testsuite>` name prefix Nextest gives a setup script.
pub const SETUP_SCRIPT_PREFIX: &str = "@setup-script:";

/// One Nextest run's report.
#[derive(Debug, Clone, PartialEq)]
pub struct NextestReport {
    /// The root `<testsuites>` element's `name` (the Nextest run's name).
    pub name: String,
    /// Every test case, in document order; empty for a run of zero tests.
    pub cases: Vec<TestCase>,
}

/// One test case. `(binary, name)` is unique within a report.
#[derive(Debug, Clone, PartialEq)]
pub struct TestCase {
    /// The enclosing `<testsuite>` name: the Nextest binary ID
    /// (`repo-deps::bin/ci-build`).
    pub binary: String,
    pub name: String,
    pub outcome: TestOutcome,
    /// Seconds; `None` when unknown (a missing, empty, negative, nonnumeric,
    /// or nonfinite `time`) and always for a skipped case.
    pub duration: Option<f64>,
    /// The first `<failure>`/`<error>`'s `message` attribute and its text and
    /// CDATA content, newline-separated when both are present, unsanitized.
    /// `None` unless failed.
    pub failure: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestOutcome {
    Passed,
    Failed,
    Skipped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JunitErrorKind {
    /// Not well-formed XML, including a duplicate attribute, a mismatched end
    /// tag, an undecodable value, or a DTD.
    Malformed,
    /// The document ended inside an element, or has no root at all.
    Truncated,
    /// Content after the root element closed, including a second root.
    TrailingContent,
    /// An element where Nextest never writes one: a root other than
    /// `<testsuites>`, a `<testsuite>` outside it, or a `<testcase>` outside a
    /// `<testsuite>`.
    Nesting,
    /// A required `name` attribute is absent or empty.
    MissingName,
    /// A second suite with one binary ID, or a second case with one name in
    /// a binary.
    DuplicateIdentity,
}

/// Why a report was refused, and where.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("JUnit report at byte {offset} ({path}): {detail}")]
pub struct JunitError {
    pub kind: JunitErrorKind,
    /// Byte offset into the report of the first problem.
    pub offset: u64,
    /// The open elements at that point, `/`-separated, with each suite and
    /// case's name in brackets once known.
    pub path: String,
    pub detail: String,
}

enum Frame {
    Root,
    Suite { binary: String, setup: bool },
    Case(OpenCase),
    /// A `<failure>` or `<error>` whose content is being collected.
    Diagnostic,
    Other,
}

struct OpenCase {
    name: String,
    outcome: TestOutcome,
    time: Option<f64>,
    /// The deciding `<failure>`/`<error>`'s `message`, then its content.
    failure: Option<(Option<String>, String)>,
}

struct Parser<'a> {
    reader: Reader<&'a [u8]>,
    stack: Vec<(String, Frame)>,
    root_closed: bool,
    name: Option<String>,
    cases: Vec<TestCase>,
    binaries: BTreeSet<String>,
    case_names: BTreeSet<String>,
}

/// Read one Nextest JUnit report.
///
/// # Errors
///
/// A [`JunitError`] for any report that is not exactly one complete
/// `<testsuites>` root of uniquely named suites and cases.
pub fn parse_nextest_report(bytes: &[u8]) -> Result<NextestReport, JunitError> {
    let mut parser = Parser {
        reader: Reader::from_reader(bytes),
        stack: Vec::new(),
        root_closed: false,
        name: None,
        cases: Vec::new(),
        binaries: BTreeSet::new(),
        case_names: BTreeSet::new(),
    };
    parser.run()?;
    let name = parser.name.ok_or_else(|| JunitError {
        kind: JunitErrorKind::Truncated,
        offset: parser.reader.buffer_position(),
        path: String::new(),
        detail: "no <testsuites> root".to_owned(),
    })?;
    Ok(NextestReport { name, cases: parser.cases })
}

impl Parser<'_> {
    fn run(&mut self) -> Result<(), JunitError> {
        loop {
            let event = match self.reader.read_event() {
                Ok(event) => event,
                Err(error) => {
                    let offset = self.reader.error_position();
                    return Err(self.error_at(offset, JunitErrorKind::Malformed, error.to_string()));
                }
            };
            match event {
                Event::Start(element) => self.open(&element, false)?,
                Event::Empty(element) => self.open(&element, true)?,
                Event::End(_) => self.close()?,
                Event::Text(text) => {
                    let content = text.xml_content().map_err(|error| self.error(JunitErrorKind::Malformed, error.to_string()))?;
                    self.text(&content)?;
                }
                Event::CData(data) => {
                    let content = data.xml_content().map_err(|error| self.error(JunitErrorKind::Malformed, error.to_string()))?;
                    self.text(&content)?;
                }
                Event::GeneralRef(reference) => {
                    let resolved = match reference.resolve_char_ref() {
                        Ok(Some(character)) => character.to_string(),
                        Ok(None) => {
                            let name = reference.decode().map_err(|error| self.error(JunitErrorKind::Malformed, error.to_string()))?;
                            quick_xml::escape::unescape(&format!("&{name};"))
                                .map_err(|error| self.error(JunitErrorKind::Malformed, error.to_string()))?
                                .into_owned()
                        }
                        Err(error) => return Err(self.error(JunitErrorKind::Malformed, error.to_string())),
                    };
                    self.text(&resolved)?;
                }
                Event::DocType(_) => {
                    return Err(self.error(JunitErrorKind::Malformed, "a DTD is not part of a Nextest report".to_owned()));
                }
                Event::Decl(_) | Event::PI(_) | Event::Comment(_) => {}
                Event::Eof => {
                    if !self.stack.is_empty() {
                        return Err(self.error(
                            JunitErrorKind::Truncated,
                            format!("the report ends inside {} open element(s)", self.stack.len()),
                        ));
                    }
                    return Ok(());
                }
            }
        }
    }

    fn open(&mut self, element: &BytesStart<'_>, empty: bool) -> Result<(), JunitError> {
        let tag = String::from_utf8_lossy(element.local_name().as_ref()).into_owned();
        if self.root_closed {
            return Err(self.error(JunitErrorKind::TrailingContent, format!("<{tag}> after the root element")));
        }
        // Every attribute is read once, so a duplicate is refused wherever it
        // appears, not only on the attributes this reader uses.
        let attributes = self.attributes(element)?;
        let attribute = |key: &str| attributes.iter().find(|(name, _)| name == key).map(|(_, value)| value.as_str());
        let parent = self.stack.last().map(|(_, frame)| frame);
        let frame = match (tag.as_str(), parent) {
            ("testsuites", None) => {
                self.name = Some(self.required_name(attribute("name"), &tag)?);
                Frame::Root
            }
            (_, None) => return Err(self.error(JunitErrorKind::Nesting, format!("root <{tag}>, not <testsuites>"))),
            ("testsuite", Some(Frame::Root)) => {
                let binary = self.required_name(attribute("name"), &tag)?;
                if !self.binaries.insert(binary.clone()) {
                    return Err(self.error(JunitErrorKind::DuplicateIdentity, format!("a second suite `{binary}`")));
                }
                self.case_names.clear();
                let setup = binary.starts_with(SETUP_SCRIPT_PREFIX);
                Frame::Suite { binary, setup }
            }
            ("testsuite", _) => return Err(self.error(JunitErrorKind::Nesting, "<testsuite> outside <testsuites>".to_owned())),
            (_, Some(Frame::Root)) => {
                return Err(self.error(JunitErrorKind::Nesting, format!("<{tag}> directly inside <testsuites>")));
            }
            ("testcase", Some(Frame::Suite { .. })) => {
                let name = self.required_name(attribute("name"), &tag)?;
                if !self.case_names.insert(name.clone()) {
                    return Err(self.error(JunitErrorKind::DuplicateIdentity, format!("a second case `{name}`")));
                }
                // The one lenient field: any unusable time is unknown timing.
                let time = attribute("time")
                    .and_then(|time| time.trim().parse::<f64>().ok())
                    .filter(|seconds| seconds.is_finite() && *seconds >= 0.0);
                Frame::Case(OpenCase { name, outcome: TestOutcome::Passed, time, failure: None })
            }
            ("testcase", _) => return Err(self.error(JunitErrorKind::Nesting, "<testcase> outside <testsuite>".to_owned())),
            (outcome @ ("failure" | "error" | "skipped"), Some(Frame::Case(case))) if case.outcome == TestOutcome::Passed => {
                let skipped = outcome == "skipped";
                let message = attribute("message").map(str::to_owned);
                let Some((_, Frame::Case(case))) = self.stack.last_mut() else { unreachable!("matched a case frame above") };
                if skipped {
                    case.outcome = TestOutcome::Skipped;
                    Frame::Other
                } else {
                    case.outcome = TestOutcome::Failed;
                    case.failure = Some((message, String::new()));
                    Frame::Diagnostic
                }
            }
            _ => Frame::Other,
        };
        if empty {
            self.stack.push((tag, frame));
            self.close()
        } else {
            self.stack.push((tag, frame));
            Ok(())
        }
    }

    fn close(&mut self) -> Result<(), JunitError> {
        let Some((_, frame)) = self.stack.pop() else {
            return Err(self.error(JunitErrorKind::Malformed, "an end tag with no open element".to_owned()));
        };
        match frame {
            Frame::Root => self.root_closed = true,
            Frame::Case(case) => {
                let Some((_, Frame::Suite { binary, setup })) = self.stack.last() else {
                    unreachable!("a case frame is only pushed inside a suite frame")
                };
                if !*setup {
                    let duration = if case.outcome == TestOutcome::Skipped { None } else { case.time };
                    let failure = case.failure.map(|(message, text)| match message {
                        Some(message) if text.is_empty() => message,
                        Some(message) => format!("{message}\n{text}"),
                        None => text,
                    });
                    self.cases.push(TestCase {
                        binary: binary.clone(),
                        name: case.name,
                        outcome: case.outcome,
                        duration,
                        failure,
                    });
                }
            }
            Frame::Suite { .. } | Frame::Diagnostic | Frame::Other => {}
        }
        Ok(())
    }

    fn text(&mut self, content: &str) -> Result<(), JunitError> {
        if self.stack.is_empty() {
            if content.trim().is_empty() {
                return Ok(());
            }
            let kind = if self.root_closed { JunitErrorKind::TrailingContent } else { JunitErrorKind::Nesting };
            return Err(self.error(kind, "text outside the root element".to_owned()));
        }
        // Content anywhere below the open diagnostic, nested elements
        // included, belongs to it.
        let diagnostic = self.stack.iter().rposition(|(_, frame)| matches!(frame, Frame::Diagnostic));
        if let Some(index) = diagnostic {
            let case = self.stack[..index].iter_mut().rev().find_map(|(_, frame)| match frame {
                Frame::Case(case) => Some(case),
                _ => None,
            });
            if let Some(OpenCase { failure: Some((_, text)), .. }) = case {
                text.push_str(content);
            }
        }
        Ok(())
    }

    fn attributes(&self, element: &BytesStart<'_>) -> Result<Vec<(String, String)>, JunitError> {
        let mut attributes = Vec::new();
        for attribute in element.attributes() {
            let attribute = attribute.map_err(|error| self.error(JunitErrorKind::Malformed, error.to_string()))?;
            let key = String::from_utf8_lossy(attribute.key.local_name().as_ref()).into_owned();
            let value = attribute
                .unescape_value()
                .map_err(|error| self.error(JunitErrorKind::Malformed, format!("attribute `{key}`: {error}")))?;
            attributes.push((key, value.into_owned()));
        }
        Ok(attributes)
    }

    fn required_name(&self, name: Option<&str>, tag: &str) -> Result<String, JunitError> {
        match name {
            Some(name) if !name.is_empty() => Ok(name.to_owned()),
            _ => Err(self.error(JunitErrorKind::MissingName, format!("<{tag}> has no name"))),
        }
    }

    fn error(&self, kind: JunitErrorKind, detail: String) -> JunitError {
        self.error_at(self.reader.buffer_position(), kind, detail)
    }

    fn error_at(&self, offset: u64, kind: JunitErrorKind, detail: String) -> JunitError {
        let path = self
            .stack
            .iter()
            .map(|(tag, frame)| match frame {
                Frame::Suite { binary, .. } => format!("{tag}[{binary}]"),
                Frame::Case(case) => format!("{tag}[{}]", case.name),
                _ => tag.clone(),
            })
            .collect::<Vec<_>>()
            .join("/");
        JunitError { kind, offset, path, detail }
    }
}
