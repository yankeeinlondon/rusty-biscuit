//! Where a list's failing schema declaration is reported through
//! `load_data`: a malformed field of an inline `$state` or `$schema` at that
//! field; a malformed declaration in a schema file the list names in that
//! file, at the refused declaration's pointer and the position proven in the
//! text the resolution read, with the list's reference kept as a related
//! location; and a reference that cannot be followed at the reference.
//!
//! Every fixture lives in its own temporary directory.

use std::path::PathBuf;

use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::expression::{DataLocation, Diagnostic};
use darkmatter::markdown::compose::report_diagnostics::error_diagnostics;
use darkmatter::markdown::compose::{ComposeFailure, ComposeOptions};
use darkmatter::markdown::lists::{ListError, ListErrorCode, ListReason};
use tempfile::TempDir;

struct Fixture {
    _temp: TempDir,
    root: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let temp = TempDir::new().expect("temp dir");
        let root = biscuit_file::canonicalize_simplified(temp.path()).expect("canonical temp dir");
        Self { _temp: temp, root }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    fn write(&self, name: &str, text: &str) {
        std::fs::write(self.path(name), text).expect("write fixture");
    }

    fn entry(&self, name: &str) -> String {
        biscuit_file::to_forward_slash_string(&self.path(name))
    }

    /// The failure of reading `roster.yaml` with `load_data`.
    fn failure(&self) -> Box<ComposeFailure> {
        self.write("doc.md", "{{ as_json(load_data('./roster.yaml')) }}\n");
        let document = self.path("doc.md");
        let request = crate::request_support::request(ComposeOptions::new().with_source_file(&document));
        match Markdown::try_from(document.as_path()).expect("document loads").compose_with_warnings(&request) {
            Ok((composed, _)) => panic!("the read rendered: {}", composed.content()),
            Err(failure) => failure,
        }
    }
}

#[track_caller]
fn only_record(failure: &ComposeFailure) -> Diagnostic {
    let records = error_diagnostics(&failure.error);
    assert_eq!(records.len(), 1, "{records:#?}");
    records.into_iter().next().expect("one record")
}

#[track_caller]
fn list_failure(failure: &ComposeFailure) -> ListError {
    ListError::find_in(&failure.error).cloned().unwrap_or_else(|| panic!("no list failure in: {}", failure.error))
}

fn located(file: String, pointer: &str, at: Option<(usize, usize)>) -> Option<DataLocation> {
    Some(DataLocation {
        file,
        pointer: Some(pointer.to_string()),
        line: at.map(|(line, _)| line),
        column: at.map(|(_, column)| column),
        byte_offset: None,
    })
}

/// The 1-based line and column of the first `needle` in `text`.
fn position_of(text: &str, needle: &str) -> (usize, usize) {
    let offset = text.find(needle).unwrap_or_else(|| panic!("`{needle}` is in the text"));
    let before = &text[..offset];
    (before.matches('\n').count() + 1, offset - before.rfind('\n').map_or(0, |at| at + 1) + 1)
}

const MALFORMED: &str = "\"number(min(\"";

/// A malformed field in a schema file the list's `$state` or `$schema` names
/// is reported in that file, at the field, with the list's reference as the
/// related location; the typed failure carries both.
#[test]
fn a_malformed_field_in_a_referenced_schema_file_is_reported_there() {
    let informal = format!("$schema:\n    name: {MALFORMED}\n");
    let kinded = format!("kind: schema\n$schema:\n    title: string\n    name: {MALFORMED}\n");
    for (roster, target, reference) in [
        ("kind: list\n$state: ./state.yaml\nlist: [ada]\n", informal.as_str(), "/$state"),
        ("kind: list\n$state: ./state.yaml\nlist: [ada]\n", kinded.as_str(), "/$state"),
        ("kind: list\n$schema: ./state.yaml\nlist: [ada]\n", informal.as_str(), "/$schema"),
        ("kind: list\n$state: [{title: string}, ./state.yaml]\nlist: [ada]\n", informal.as_str(), "/$state/1"),
    ] {
        let fixture = Fixture::new();
        fixture.write("roster.yaml", roster);
        fixture.write("state.yaml", target);
        let failure = fixture.failure();
        let record = only_record(&failure);
        assert_eq!(record.code, "dm.list.invalid_declaration", "{record:#?}");
        assert_eq!(
            record.data_location,
            located(fixture.entry("state.yaml"), "/$schema/name", Some(position_of(target, MALFORMED))),
            "{roster}"
        );
        assert_eq!(record.related.len(), 1, "{record:#?}");
        let call = &record.related[0].source;
        assert_eq!(call.file.as_deref(), Some(fixture.path("roster.yaml").as_path()));
        let arm = if reference.ends_with("/1") { "./state.yaml" } else { reference.trim_start_matches('/') };
        let (line, column) = position_of(roster, arm);
        let column = if reference.ends_with("/1") { column } else { column + arm.len() + 2 };
        assert_eq!((call.line, call.column), (Some(line), Some(column)), "{roster}: {record:#?}");

        let error = list_failure(&failure);
        assert_eq!(error.source_file(), Some(fixture.path("state.yaml").as_path()));
        assert_eq!(error.property(), "/$schema/name");
        assert_eq!(error.reference(), Some((fixture.path("roster.yaml").as_path(), reference)));
        assert_eq!(error.reason(), Some(ListReason::Invalid));
        assert_eq!(error.snapshot().detail["source"], fixture.path("state.yaml").to_string_lossy().as_ref());
    }
}

/// A malformed inline field is reported at that field, whether the list has
/// rows or not, and in a union arm at that arm's field.
#[test]
fn a_malformed_inline_field_is_reported_at_the_field() {
    for (roster, pointer) in [
        (format!("kind: list\n$state:\n    title: string\n    name: {MALFORMED}\nlist: [ada]\n"), "/$state/name"),
        (format!("kind: list\n$schema:\n    name: {MALFORMED}\nlist: []\n"), "/$schema/name"),
        (format!("kind: list\n$state:\n    - title: string\n    - name: {MALFORMED}\nlist: [ada]\n"), "/$state/1/name"),
    ] {
        let fixture = Fixture::new();
        fixture.write("roster.yaml", &roster);
        let failure = fixture.failure();
        let record = only_record(&failure);
        assert_eq!(record.code, "dm.list.invalid_declaration", "{record:#?}");
        assert_eq!(record.data_location, located(fixture.entry("roster.yaml"), pointer, Some(position_of(&roster, MALFORMED))));
        assert!(record.related.is_empty(), "{record:#?}");
        let error = list_failure(&failure);
        assert_eq!((error.property(), error.reason(), error.reference()), (pointer, Some(ListReason::Invalid), None));
    }
}

/// Controls: a reference to a file that does not exist is reported where it
/// is written, and a template that does not parse at its field.
#[test]
fn an_unresolved_reference_and_a_malformed_template_stay_at_the_list() {
    let fixture = Fixture::new();
    let roster = "kind: list\n$state: ./absent.yaml\nlist: [ada]\n";
    fixture.write("roster.yaml", roster);
    let failure = fixture.failure();
    let record = only_record(&failure);
    assert_eq!(record.data_location, located(fixture.entry("roster.yaml"), "/$state", Some(position_of(roster, "./absent"))));
    assert!(record.related.is_empty(), "{record:#?}");
    let error = list_failure(&failure);
    assert_eq!((error.code(), error.reason(), error.reference()), (ListErrorCode::InvalidDeclaration, Some(ListReason::Unresolved), None));

    let roster = "kind: list\ntemplate:\n    slug: \"{{ ( }}\"\nlist: [ada]\n";
    fixture.write("roster.yaml", roster);
    let record = only_record(&fixture.failure());
    assert_eq!(record.code, "dm.list.invalid_declaration");
    assert_eq!(record.data_location, located(fixture.entry("roster.yaml"), "/template/slug", Some(position_of(roster, "\"{{"))));
}
