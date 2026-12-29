//! The authored line a terminal shows under a record's location
//! (`Diagnostic::excerpt`): each producer that proves an authored location
//! attaches the line it located against, at that location's file, line, and
//! column, and never one for a supplied value, an inserted construct, or a
//! default. The excerpt is display-only: it is never serialized and never
//! part of a record's equality, and a merge moves it only with the location
//! it proves.

use std::path::{Path, PathBuf};

use darkmatter::findings::{FindingSink, Subject};
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::expression::{Diagnostic, DiagnosticExcerpt, DiagnosticSource, Severity};
use darkmatter::markdown::compose::report_diagnostics::{
    error_diagnostics, reference_issue_diagnostics, reference_issue_legacy_diagnostic, warning_diagnostics,
};
use darkmatter::markdown::compose::{ComposeContext, ComposeFailure, ComposeOptions, ComposeReport, ComposeWarning};
use darkmatter::markdown::reference::ReferenceGraphOptions;
use darkmatter::markdown::reference::validate::ReferenceValidationOptions;
use serde_json::json;
use tempfile::TempDir;

fn options_in(dir: &Path, path: &Path) -> ComposeOptions {
    ComposeOptions::new_with_context(ComposeContext::capture_for_content(dir, "")).with_source_file(path.to_path_buf())
}

fn write(dir: &Path, name: &str, content: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, content).unwrap();
    path
}

type Composed = Result<(Markdown, ComposeReport), Box<ComposeFailure>>;

fn compose(dir: &Path, content: &str, options: impl FnOnce(ComposeOptions) -> ComposeOptions) -> (PathBuf, Composed) {
    let path = write(dir, "doc.md", content);
    let request = crate::request_support::request_at(dir, options(options_in(dir, &path)));
    let result = Markdown::try_from(path.as_path()).unwrap().compose_with_warnings(&request);
    (path, result)
}

/// The one record of `content`'s failed composition, or of its failed load.
fn failed(dir: &Path, content: &str) -> (PathBuf, Diagnostic) {
    failed_with(dir, content, |options| options)
}

fn failed_with(dir: &Path, content: &str, options: impl FnOnce(ComposeOptions) -> ComposeOptions) -> (PathBuf, Diagnostic) {
    let path = write(dir, "doc.md", content);
    let error = match Markdown::try_from(path.as_path()) {
        Err(error) => error,
        Ok(_) => compose(dir, content, options).1.err().unwrap_or_else(|| panic!("fails: {content}")).error,
    };
    let records = error_diagnostics(&error);
    let [record] = records.as_slice() else { panic!("one record: {records:#?}") };
    (path, record.clone())
}

/// The record of `content`'s warning with `code`.
fn warned(dir: &Path, content: &str, code: &str) -> (PathBuf, Diagnostic) {
    let (path, result) = compose(dir, content, |options| options);
    let (_, report) = result.unwrap_or_else(|failure| panic!("composes: {}", failure.error));
    let warnings: Vec<&ComposeWarning> = report.warnings.iter().filter(|warning| warning.code.as_deref() == Some(code)).collect();
    let records = warning_diagnostics(warnings);
    let [record] = records.as_slice() else { panic!("one {code} record: {:#?}", report.warnings) };
    (path, record.clone())
}

/// The reference-validation records of `content`.
fn reference_records(dir: &Path, content: &str) -> (PathBuf, Vec<Diagnostic>) {
    let path = write(dir, "doc.md", content);
    let request = crate::request_support::request_at(dir, ComposeOptions::new_with_context(ComposeContext::capture_for_content(dir, "")));
    let report = Markdown::try_from(path.as_path())
        .unwrap()
        .validate_references(ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(&request)))
        .expect("validation runs");
    (path, reference_issue_diagnostics(&report.issues))
}

fn record_naming<'r>(records: &'r [Diagnostic], reference: &str) -> &'r Diagnostic {
    records
        .iter()
        .find(|record| record.reference_details.as_ref().and_then(|details| details.reference.as_deref()) == Some(reference))
        .unwrap_or_else(|| panic!("a record of {reference}: {records:#?}"))
}

/// The excerpt `record` shows, which names exactly its location.
fn excerpt_of(record: &Diagnostic) -> &DiagnosticExcerpt {
    let excerpt = record.excerpt().unwrap_or_else(|| panic!("an excerpt: {record:#?}"));
    assert_eq!(Some(excerpt.line()), record.source.as_ref().and_then(|source| source.line), "{record:#?}");
    excerpt
}

/// `(text, caret)` of `record`'s excerpt.
fn shown(record: &Diagnostic) -> (&str, Option<usize>) {
    let excerpt = excerpt_of(record);
    (excerpt.text(), excerpt.caret())
}

fn position(record: &Diagnostic) -> (Option<usize>, Option<usize>) {
    let source = record.source.as_ref().expect("located");
    (source.line, source.column)
}

#[test]
fn a_body_expression_failure_shows_its_line_with_the_caret_at_the_construct() {
    let dir = TempDir::new().unwrap();
    let (_, record) = failed(dir.path(), "---\nname: ada\n---\nHello {{ upper(name }}.\n");
    assert_eq!(position(&record), (Some(4), Some(7)), "{record:#?}");
    assert_eq!(shown(&record), ("Hello {{ upper(name }}.", Some(6)));
}

#[test]
fn a_crlf_document_shows_its_line_without_the_carriage_return() {
    let dir = TempDir::new().unwrap();
    let (_, record) = failed(dir.path(), "---\r\nname: ada\r\n---\r\nHello {{ upper(name }}.\r\nmore\r\n");
    assert_eq!(position(&record), (Some(4), Some(7)), "{record:#?}");
    assert_eq!(shown(&record), ("Hello {{ upper(name }}.", Some(6)));
}

#[test]
fn a_frontmatter_expression_failure_shows_its_key_line() {
    let dir = TempDir::new().unwrap();
    let (_, record) = failed(dir.path(), "---\ntitle: \"{{ 1 / 0 }}\"\n---\nbody\n");
    assert_eq!(position(&record), (Some(2), Some(9)), "{record:#?}");
    assert_eq!(shown(&record), ("title: \"{{ 1 / 0 }}\"", Some(8)));
}

#[test]
fn a_yaml_syntax_error_shows_the_file_line_it_names() {
    let dir = TempDir::new().unwrap();
    for content in ["---\ntitle: [unclosed\n---\nbody\n", "---\nok: 1\nbad: \"é\" x\n---\nbody\n"] {
        let (_, record) = failed(dir.path(), content);
        assert_eq!(record.code, "dm.frontmatter.yaml_parse", "{record:#?}");
        let (Some(line), Some(column)) = position(&record) else { panic!("{record:#?}") };
        let authored = content.lines().nth(line - 1).unwrap();
        // The YAML column counts characters; the caret is that character's byte.
        let caret = authored.char_indices().map(|(byte, _)| byte).chain([authored.len()]).nth(column - 1);
        assert_eq!(shown(&record), (authored, caret), "{content:?}");
    }
}

#[test]
fn a_schema_mismatch_shows_the_authored_value() {
    let dir = TempDir::new().unwrap();
    let (_, record) = failed(dir.path(), "---\ncount: hello\n$schema:\n  count: number(required)\n---\nbody\n");
    assert_eq!(record.code, simplified_schema::SCHEMA_TYPE_MISMATCH_CODE);
    assert_eq!(position(&record), (Some(2), Some(8)), "{record:#?}");
    assert_eq!(shown(&record), ("count: hello", Some(7)));
}

#[test]
fn a_supplied_value_shows_no_document_line() {
    let dir = TempDir::new().unwrap();
    let (_, record) = failed_with(
        dir.path(),
        "---\ncount: 1\n$schema:\n  count: number(required)\n---\nbody\n",
        |options| options.with_set_overrides(json!({ "count": "hello" })),
    );
    assert_eq!(record.code, simplified_schema::SCHEMA_TYPE_MISMATCH_CODE, "{record:#?}");
    assert_eq!(record.source.as_ref().and_then(|source| source.line), None, "{record:#?}");
    assert!(record.excerpt().is_none() && record.display.excerpt.is_none(), "{record:#?}");
}

#[test]
fn a_missing_inclusion_shows_the_directive_in_composition_and_in_the_reference_check() {
    let dir = TempDir::new().unwrap();
    let content = "# Doc\n\n::file ./missing.md\n";
    let (_, failure) = failed_with(dir.path(), content, |options| options.with_fail_fast(true));
    assert_eq!(position(&failure), (Some(3), Some(1)), "{failure:#?}");
    assert_eq!(shown(&failure), ("::file ./missing.md", Some(0)));

    let (_, records) = reference_records(dir.path(), content);
    let record = record_naming(&records, "./missing.md");
    let (Some(line), Some(column)) = position(record) else { panic!("{record:#?}") };
    assert_eq!(line, 3);
    assert_eq!(shown(record), ("::file ./missing.md", Some(column - 1)));
}

#[test]
fn a_reference_on_a_bom_line_counts_its_caret_past_the_mark() {
    let dir = TempDir::new().unwrap();
    let (_, records) = reference_records(dir.path(), "\u{FEFF}See [gone](./gone.md).\r\n");
    let record = record_naming(&records, "./gone.md");
    assert_eq!(position(record), (Some(1), Some(5)), "{record:#?}");
    assert_eq!(shown(record), ("See [gone](./gone.md).", Some(4)));
}

#[test]
fn an_inserted_reference_shows_no_line_and_an_authored_one_beside_it_does() {
    let dir = TempDir::new().unwrap();
    let (_, records) = reference_records(dir.path(), "---\nlink: \"[i](./i.md)\"\n---\nA {{ link }} then [a](./a.md)\n");
    let inserted = record_naming(&records, "./i.md");
    assert!(inserted.source.as_ref().is_some_and(|source| source.inserted), "{inserted:#?}");
    assert!(inserted.excerpt().is_none() && inserted.display.excerpt.is_none(), "{inserted:#?}");

    let authored = record_naming(&records, "./a.md");
    assert_eq!(position(authored), (Some(4), Some(19)), "{authored:#?}");
    assert_eq!(shown(authored), ("A {{ link }} then [a](./a.md)", Some(18)));
}

#[test]
fn an_undeclared_property_warning_shows_its_line_without_a_caret() {
    let dir = TempDir::new().unwrap();
    let code = ComposeWarning::UNDECLARED_PROPERTY_CODE;
    let (_, body) = warned(dir.path(), "---\na: 1\n---\n\n{{ nosuch }}\n", code);
    assert_eq!(position(&body), (Some(5), None), "{body:#?}");
    assert_eq!(shown(&body), ("{{ nosuch }}", None));

    let (_, key) = warned(dir.path(), "---\na: \"{{ nosuch }}\"\n---\nb\n", code);
    assert_eq!(position(&key), (Some(2), None), "{key:#?}");
    assert_eq!(shown(&key), ("a: \"{{ nosuch }}\"", None));
}

#[test]
fn display_metadata_changes_neither_the_wire_nor_equality() {
    let dir = TempDir::new().unwrap();
    let (_, record) = failed(dir.path(), "Hello {{ upper(name }}.\n");
    assert!(record.excerpt().is_some(), "{record:#?}");
    let bare = record.clone().with_excerpt(None);
    let noted = record.clone().with_display_note("failure: no-match");
    assert_eq!(record, bare);
    assert_eq!(record, noted);
    assert_eq!(serde_json::to_value(&record).unwrap(), serde_json::to_value(&bare).unwrap());
    assert_eq!(serde_json::to_value(&noted).unwrap(), serde_json::to_value(&bare).unwrap());

    // The reference check's published record is unchanged too.
    let (_, records) = reference_records(dir.path(), "[gone](./gone.md)\n");
    let mut issue_records = records.clone();
    for record in &mut issue_records {
        *record = record.clone().with_excerpt(None);
    }
    assert_eq!(records, issue_records);
    assert!(records.iter().all(|record| record.excerpt().is_some()), "{records:#?}");
}

#[test]
fn the_reference_check_record_keeps_its_wire_with_an_excerpt() {
    let dir = TempDir::new().unwrap();
    let path = write(dir.path(), "doc.md", "[gone](./gone.md)\n");
    let request = crate::request_support::request_at(dir.path(), ComposeOptions::new_with_context(ComposeContext::capture_for_content(dir.path(), "")));
    let report = Markdown::try_from(path.as_path())
        .unwrap()
        .validate_references(ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(&request)))
        .unwrap();
    let legacy = reference_issue_legacy_diagnostic(&report.issues[0]);
    assert_eq!(shown(&legacy), ("[gone](./gone.md)", Some(0)));
    let value = serde_json::to_value(&legacy).unwrap();
    assert!(value.get("display").is_none() && value.get("excerpt").is_none(), "{value:#}");
}

fn finding(line: Option<(usize, usize)>) -> Diagnostic {
    let file = Some(PathBuf::from("/work/doc.md"));
    let source = match line {
        Some((line, column)) => DiagnosticSource::at(file, line, column),
        None => DiagnosticSource::file_only(file),
    };
    Diagnostic::projected("dm.expression.parse_failure", Severity::Error, "cannot parse", None).with_source(source)
}

fn excerpt_at(line: usize, column: usize, text: &str) -> Option<DiagnosticExcerpt> {
    Some(DiagnosticExcerpt::of_line(Some(PathBuf::from("/work/doc.md")), text, line, Some(column), Some(column - 1)))
}

#[test]
fn a_merge_that_locates_a_file_only_record_takes_the_located_excerpt() {
    let mut sink = FindingSink::new();
    let subject = sink.register_subject(Subject::document("doc.md", None));
    sink.push(subject, finding(None));
    sink.push(subject, finding(Some((2, 3))).with_excerpt(excerpt_at(2, 3, "a {{ x( }}")));
    let report = sink.finish();
    let [held] = report.diagnostics()[..] else { panic!("{:#?}", report.diagnostics()) };
    assert_eq!(position(held), (Some(2), Some(3)));
    assert_eq!(shown(held), ("a {{ x( }}", Some(2)));
}

#[test]
fn a_location_change_drops_a_stale_excerpt() {
    // A file-only record carrying an excerpt of another location shows none.
    let stale = finding(None).with_excerpt(excerpt_at(9, 1, "elsewhere"));
    assert!(stale.excerpt().is_none());

    let mut sink = FindingSink::new();
    let subject = sink.register_subject(Subject::document("doc.md", None));
    sink.push(subject, stale);
    sink.push(subject, finding(Some((2, 3))));
    let report = sink.finish();
    let [held] = report.diagnostics()[..] else { panic!("{:#?}", report.diagnostics()) };
    assert_eq!(position(held), (Some(2), Some(3)));
    assert!(held.excerpt().is_none() && held.display.excerpt.is_none(), "{held:#?}");

    // Moving a record drops the excerpt of its old location.
    let mut moved = finding(Some((2, 3))).with_excerpt(excerpt_at(2, 3, "a {{ x( }}"));
    moved.set_location(Some(DiagnosticSource::at(Some(PathBuf::from("/work/doc.md")), 4, 1)));
    assert!(moved.excerpt().is_none() && moved.display.excerpt.is_none());
}

#[test]
fn a_host_fills_only_missing_report_excerpts_without_changing_report_data() {
    let path = PathBuf::from("doc.md");
    let mut sink = FindingSink::new();
    let subject = sink.register_subject(Subject::document("document", Some(path.clone())));
    let first = Diagnostic::actionable("dm.expression.parse_failure", Severity::Error, "first", "fix it")
        .with_source(DiagnosticSource::at(Some(path.clone()), 2, 1));
    let second = Diagnostic::actionable("dm.expression.parse_failure", Severity::Error, "second", "fix it")
        .with_source(DiagnosticSource::at(Some(path.clone()), 3, 1))
        .with_excerpt(Some(DiagnosticExcerpt::of_line(Some(path.clone()), "original", 3, Some(1), Some(0))));
    sink.push(subject, first);
    sink.push(subject, second);
    let before = sink.finish();
    let data = serde_json::to_value(before.diagnostics()).unwrap();
    let after = before.clone().filling_excerpts(|record| {
        Some(DiagnosticExcerpt::of_line(Some(path.clone()), "retained", record.source.as_ref()?.line?, Some(1), Some(0)))
    });
    assert_eq!(before, after);
    assert_eq!(data, serde_json::to_value(after.diagnostics()).unwrap());
    assert_eq!(after.diagnostics()[0].excerpt().unwrap().text(), "retained");
    assert_eq!(after.diagnostics()[1].excerpt().unwrap().text(), "original");
    let stale = before.filling_excerpts(|_| Some(DiagnosticExcerpt::of_line(Some(path.clone()), "wrong line", 99, Some(1), Some(0))));
    assert!(stale.diagnostics()[0].excerpt().is_none());
}

/// The primary captured site of `record`, which proves its location.
fn captured_of(record: &Diagnostic) -> &darkmatter::user_events::source::CapturedSite {
    record.captured().unwrap_or_else(|| panic!("a captured site: {record:#?}"))
}

fn marked_lines(site: &darkmatter::user_events::source::CapturedSite) -> Vec<String> {
    darkmatter::user_events::source::excerpt(site, 2).lines.into_iter().filter(|line| line.marked).map(|line| line.text).collect()
}

#[test]
fn a_schema_mismatch_captures_its_authored_property() {
    let dir = TempDir::new().unwrap();
    let (path, record) = failed(dir.path(), "---\ncount: hello\n$schema:\n  count: number(required)\n---\nbody\n");
    let site = captured_of(&record);
    assert_eq!(site.file(), Some(path.as_path()));
    assert_eq!(site.value_text(), Some("hello"));
    assert_eq!(marked_lines(site), ["count: hello"]);
    let event = record.event.occurrence().expect("a classified event");
    let shared = event.source_for(darkmatter::user_events::source::ExcerptTarget::Primary).expect("the event's site");
    assert!(std::sync::Arc::ptr_eq(record.display.captured.as_ref().unwrap(), &shared) || *shared == *site);
}

#[test]
fn a_supplied_value_captures_no_authored_site() {
    let dir = TempDir::new().unwrap();
    let (_, record) = failed_with(
        dir.path(),
        "---\ncount: 1\n$schema:\n  count: number(required)\n---\nbody\n",
        |options| options.with_set_overrides(json!({ "count": "hello" })),
    );
    assert!(record.display.captured.is_none(), "{record:#?}");
    let event = record.event.occurrence().expect("a classified event");
    assert!(event.source_for(darkmatter::user_events::source::ExcerptTarget::Primary).is_none());
}

#[test]
fn a_transcluded_document_value_is_captured_in_the_document_that_wrote_it() {
    let dir = TempDir::new().unwrap();
    let child = write(dir.path(), "child.md", "---\ncount: hello\n$schema:\n  count: number(required)\n---\nchild body\n");
    let (_, result) = compose(dir.path(), "---\ntitle: parent\n---\n::file ./child.md\n", |options| options.with_fail_fast(true));
    let failure = result.expect_err("the child's schema fails the run");
    let records = error_diagnostics(&failure.error);
    let record = records.iter().find(|record| record.display.captured.is_some()).unwrap_or_else(|| panic!("{records:#?}"));
    let site = captured_of(record);
    // A transcluded file is recorded by its resolved path, which on macOS
    // differs from the temporary directory's symlinked spelling.
    assert_eq!(site.file(), Some(biscuit_file::canonicalize_simplified(&child).unwrap().as_path()));
    assert_eq!(marked_lines(site), ["count: hello"]);
    assert!(!site.source().contains("parent"), "the child's own text, never the including document's");
}

#[test]
fn an_inherited_value_never_captures_the_receiving_documents_text() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "child.md", "---\n$schema:\n  count: number(required)\n---\nchild body\n");
    let (_, result) = compose(dir.path(), "---\ncount: hello\n---\n::file ./child.md\n", |options| options);
    let records = match result {
        Ok((_, report)) => warning_diagnostics(report.warnings.iter()),
        Err(failure) => error_diagnostics(&failure.error),
    };
    assert!(!records.is_empty(), "the inherited value fails the child's schema");
    for record in records {
        if let Some(site) = record.display.captured.as_ref() {
            assert!(site.file().is_some_and(|file| file.ends_with("doc.md")), "an inherited value names its author: {record:#?}");
        }
    }
}

#[test]
fn a_capture_survives_the_file_changing_or_disappearing() {
    let dir = TempDir::new().unwrap();
    let path = write(dir.path(), "doc.md", "---\ncount: hello\n$schema:\n  count: number(required)\n---\nbody\n");
    let request = crate::request_support::request_at(dir.path(), options_in(dir.path(), &path));
    let failure = Markdown::try_from(path.as_path()).unwrap().compose_with_warnings(&request).expect_err("fails");
    std::fs::write(&path, "---\nother: 1\n---\n").unwrap();
    let changed = error_diagnostics(&failure.error);
    std::fs::remove_file(&path).unwrap();
    let removed = error_diagnostics(&failure.error);
    for records in [changed, removed] {
        let [record] = records.as_slice() else { panic!("one record: {records:#?}") };
        assert_eq!(marked_lines(captured_of(record)), ["count: hello"]);
    }
}

#[test]
fn a_lifecycle_placement_refusal_captures_the_property_that_authored_it() {
    use darkmatter::lifecycle::md_host;
    use darkmatter::markdown::compose::report_diagnostics::WithAuthoredSource;

    let dir = TempDir::new().unwrap();
    let path = write(dir.path(), "doc.md", "---\ntitle: x\ninitialize:\n  - shell: echo hi\n---\nbody\n");
    let md = Markdown::try_from(path.as_path()).unwrap();
    let frontmatter = json!({ "title": "x", "initialize": [{ "shell": "echo hi" }] });
    let error = md_host::parse_lifecycle(&frontmatter, &path, Some(md.frontmatter())).expect_err("shell is refused at initialize");
    let wrapped = WithAuthoredSource::new(error, &path, &md);
    assert_eq!(wrapped.to_string(), wrapped.inner().to_string());
    let records = error_diagnostics(&wrapped);
    let record = records.iter().find(|record| record.event.occurrence().is_some()).unwrap_or_else(|| panic!("{records:#?}"));
    let site = captured_of(record);
    assert_eq!(site.file(), Some(path.as_path()));
    assert_eq!(record.source.as_ref().and_then(|source| source.line), Some(4));
    assert_eq!(marked_lines(site), ["  - shell: echo hi"]);
    let event = record.event.occurrence().unwrap();
    assert_eq!(event.facts().location.as_ref().and_then(|location| location.line).map(usize::from), Some(4));
}

/// An `md` lifecycle call failure is located inside its call scalar: the
/// record's line and column are the surplus operand's, through plain,
/// quoted, and block scalars, and an aliased call keeps only its anchor.
#[test]
fn a_lifecycle_call_form_failure_is_located_inside_its_scalar() {
    use darkmatter::lifecycle::md_host;
    use darkmatter::markdown::compose::report_diagnostics::WithAuthoredSource;

    let dir = TempDir::new().unwrap();
    for (name, text, caret) in [
        ("plain.md", "---\ncomposed:\n  - shell('echo', 1)\n---\nbody\n", true),
        ("double.md", "---\ncomposed:\n  - \"shell('echo', 1)\"\n---\nbody\n", true),
        ("block.md", "---\ncomposed:\n  - >-\n    shell('echo',\n    1)\n---\nbody\n", true),
        ("alias.md", "---\nx: &call \"shell('echo', 1)\"\ncomposed:\n  - *call\n---\nbody\n", false),
    ] {
        let path = write(dir.path(), name, text);
        let md = Markdown::try_from(path.as_path()).unwrap();
        let error = md_host::parse_lifecycle(&serde_json::to_value(md.frontmatter().as_map()).unwrap(), &path, Some(md.frontmatter())).expect_err("one operand too many");
        let records = error_diagnostics(&WithAuthoredSource::new(error, &path, &md));
        let record = records.iter().find(|record| record.event.occurrence().is_some()).unwrap_or_else(|| panic!("{records:#?}"));
        let occurrence = record.event.occurrence().unwrap();
        assert_eq!(occurrence.facts().classification.as_str(), "expression/arguments/too-many", "{name}");
        assert_eq!(occurrence.facts().detail()["mapping_options"], json!(["on_error"]), "{name}");
        let source = record.source.as_ref().unwrap();
        if caret {
            let operand = text.rfind("1)").unwrap();
            let before = &text[..operand];
            let expected = (before.matches('\n').count() + 1, before.rsplit('\n').next().unwrap().chars().count() + 1);
            assert_eq!((source.line, source.column), (Some(expected.0), Some(expected.1)), "{name}");
            assert_eq!(captured_of(record).caret(), Some(operand), "{name}");
        } else {
            assert_eq!(source.column, None, "{name}: an alias is never projected into");
        }
    }
}

/// The documents a late `shell` call read is refused in, one per scalar
/// form, each with the read's authored line and column.
const LATE_SHELL_READ_FORMS: [(&str, &str, (usize, usize)); 4] = [
    ("plain.md", "---\nfailed:\n  - shell('echo ' + err.message)\n---\nBody\n", (3, 21)),
    ("double.md", "---\nfailed:\n  - \"shell('echo ' + err.message)\"\n---\nBody\n", (3, 22)),
    ("block.md", "---\nfailed:\n  - |-\n    shell('echo ' + err.message)\n---\nBody\n", (4, 21)),
    ("multiline.md", "---\nfailed:\n  - |-\n    shell(\n      'echo ' + err.message)\n---\nBody\n", (5, 17)),
];

/// A `shell` call refused for a read that has no value at approval is
/// located at the read, not at its operand, through every scalar form.
#[test]
fn a_late_shell_call_read_is_located_at_the_read_inside_its_scalar() {
    use darkmatter::lifecycle::md_host;
    use darkmatter::lifecycle::preflight::PreflightError;
    use darkmatter::markdown::compose::report_diagnostics::WithAuthoredSource;

    let dir = TempDir::new().unwrap();
    for (name, text, expected) in LATE_SHELL_READ_FORMS {
        let path = write(dir.path(), name, text);
        let md = Markdown::try_from(path.as_path()).unwrap();
        let frontmatter = serde_json::to_value(md.frontmatter().as_map()).unwrap();
        let mut config = md_host::parse_lifecycle(&frontmatter, &path, Some(md.frontmatter())).expect("the call parses");
        let request = crate::request_support::request_at(dir.path(), options_in(dir.path(), &path));
        let error = md_host::stamp_lifecycle_shells(&mut config, &frontmatter, &md, &request, &path).expect_err("a late read");
        let PreflightError::LifecycleCall(error) = error else { panic!("{name}: {error:?}") };
        let records = error_diagnostics(&WithAuthoredSource::new(*error, &path, &md));
        let record = records.iter().find(|record| record.event.occurrence().is_some()).unwrap_or_else(|| panic!("{records:#?}"));
        assert_eq!(record.event.occurrence().unwrap().facts().classification.as_str(), "lifecycle/not-allowed/shell-call", "{name}");
        let source = record.source.as_ref().unwrap();
        assert_eq!((source.line, source.column), (Some(expected.0), Some(expected.1)), "{name}");
        let caret = captured_of(record).caret().expect("a proven column");
        assert!(text[caret..].starts_with("err.message"), "{name}: caret at {caret}");
    }
}

#[test]
fn moving_a_finding_drops_a_capture_that_no_longer_proves_its_site() {
    let dir = TempDir::new().unwrap();
    let (_, record) = failed(dir.path(), "---\ncount: hello\n$schema:\n  count: number(required)\n---\nbody\n");
    let mut moved = record.clone();
    moved.set_location(Some(DiagnosticSource::at(Some(dir.path().join("other.md")), 2, 1)));
    assert!(moved.captured().is_none() && moved.display.captured.is_none(), "{moved:#?}");
    let mut refined = record;
    let source = refined.source.clone();
    refined.set_location(source);
    assert!(refined.captured().is_some(), "an unchanged site keeps its capture");
}

/// The shell refusal's template places `::code {{ err.location }}`: its
/// entry draws the captured lines without a gutter and replaces the legacy
/// one-line excerpt, while an unclassified record keeps its own line.
#[test]
fn a_classified_refusal_places_its_captured_excerpt_instead_of_the_legacy_line() {
    use biscuit_terminal::components::renderable::TerminalRenderable;
    use darkmatter::findings::DiagnosticEntry;
    use darkmatter::lifecycle::md_host;
    use darkmatter::markdown::compose::report_diagnostics::WithAuthoredSource;
    use darkmatter::user_events::presentation::LogEntry;

    let dir = TempDir::new().unwrap();
    let path = write(dir.path(), "doc.md", "---\ntitle: x\ninitialize:\n  - shell: echo hi\n---\nbody\n");
    let md = Markdown::try_from(path.as_path()).unwrap();
    let frontmatter = json!({ "title": "x", "initialize": [{ "shell": "echo hi" }] });
    let error = md_host::parse_lifecycle(&frontmatter, &path, Some(md.frontmatter())).expect_err("shell is refused at initialize");
    let records = error_diagnostics(&WithAuthoredSource::new(error, &path, &md));
    let record = records.iter().find(|record| record.event.occurrence().is_some()).unwrap_or_else(|| panic!("{records:#?}"));
    let record = record.clone().with_excerpt(Some(DiagnosticExcerpt::of_line(Some(path.clone()), "  - shell: echo hi", 4, None, None)));
    let occurrence = record.event.occurrence().unwrap();
    std::fs::remove_file(&path).unwrap();
    let entry = LogEntry::new(occurrence, Some(dir.path()));
    assert!(entry.plain().contains("▶   - shell: echo hi"), "{}", entry.plain());
    for (view, label) in [(entry.plain(), "┃ doc.md\n"), (entry.markdown(), "[doc.md](")] {
        assert_eq!(view.matches(label).count(), 1, "{view}");
        assert!(view.contains("  - shell: echo hi"), "{view}");
        assert!(view.contains("initialize:"), "{view}");
        assert!(!view.contains("4 │"), "{view}");
    }
    let legacy = Diagnostic::projected("legacy/record", Severity::Error, "unclassified", None)
        .with_source(DiagnosticSource::at(Some(path.clone()), 4, 3))
        .with_excerpt(Some(DiagnosticExcerpt::of_line(Some(path.clone()), "  - shell: echo hi", 4, Some(3), Some(2))));
    let rendered = DiagnosticEntry::new(&legacy, Some(dir.path())).render(&biscuit_terminal::terminal::Terminal::from_output_options(
        &renderable::OutputOptions::new(renderable::Width::Unlimited, renderable::TerminalProfile::plain()),
    ));
    assert!(rendered.contains("┃ ▶   - shell: echo hi"), "{rendered}");
}
