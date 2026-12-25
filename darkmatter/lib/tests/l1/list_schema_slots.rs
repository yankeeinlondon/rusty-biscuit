//! A list's `$state` and `$schema` templates resolve in the live request that
//! reads the list: a pure `{{ … }}` slot runs with no enclosing slot, its
//! result validates the rows and the caller, a slot reading a file nothing
//! granted fails with the slot's approval code (never as an invalid
//! declaration) and leaves that file unread, and a dry run defers that read
//! instead of asking. Inside a document's schema slot the list's slot keeps
//! resolving through the enclosing session.
//!
//! Every fixture lives in its own temporary directory with its own home, so
//! no test reads this repository, the process directory, or the developer's
//! configuration.

use std::collections::HashMap;
use std::path::PathBuf;

use darkmatter::markdown::compose::passive::{DeferralReason, DeferredConstruct};
use darkmatter::markdown::compose::report_diagnostics::error_diagnostics;
use darkmatter::markdown::compose::{ComposeContext, ComposeFailure, ComposeOptions, ComposeRequest, DataRuntime, RequestSnapshot};
use darkmatter::markdown::Markdown;
use serde_json::{Value, json};
use tempfile::TempDir;

struct Fixture {
    _temp: TempDir,
    root: PathBuf,
    home: PathBuf,
}

impl Fixture {
    /// A fixture whose home pre-approves exactly `grants`.
    fn new(grants: &[&str]) -> Self {
        let temp = TempDir::new().expect("temp dir");
        let root = biscuit_file::canonicalize_simplified(temp.path()).expect("canonical temp dir").join("work");
        let home = root.with_file_name("home");
        std::fs::create_dir_all(&root).expect("work dir");
        crate::slot_support::write_user_permissions(&home, grants);
        Self { _temp: temp, root, home }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.path(name);
        std::fs::write(&path, text).expect("write fixture");
        path
    }

    fn entry(&self, name: &str) -> String {
        biscuit_file::to_forward_slash_string(&self.path(name))
    }

    fn request(&self, options: ComposeOptions) -> ComposeRequest {
        let snapshot = RequestSnapshot::new(&self.root).with_home(Some(self.home.clone())).with_env(HashMap::new());
        ComposeRequest::prepare(options, &snapshot).expect("request")
    }

    /// Composes `text` as `doc.md` with `runtime` as the command's data
    /// runtime.
    fn compose(&self, text: &str, runtime: &DataRuntime) -> Result<String, Box<ComposeFailure>> {
        let document = self.write("doc.md", text);
        let options = ComposeOptions::new().with_source_file(&document).with_data_runtime(runtime.clone());
        Markdown::try_from(document.as_path())
            .expect("document")
            .compose_with_warnings(&self.request(options))
            .map(|(composed, _)| composed.content().to_string())
    }
}

/// `doc.md` rendering `load_data('./roster.yaml')` as JSON under
/// `frontmatter` (none when empty).
fn reader(frontmatter: &str) -> String {
    let body = "{{ as_json([load_data('./roster.yaml')]) }}\n";
    if frontmatter.is_empty() { body.to_string() } else { format!("---\n{frontmatter}\n---\n{body}") }
}

fn rows(content: &str) -> Value {
    let wrapped: Value = serde_json::from_str(content.trim()).unwrap_or_else(|error| panic!("{content:?}: {error}"));
    wrapped[0].clone()
}

fn codes(failure: &ComposeFailure) -> Vec<String> {
    error_diagnostics(&failure.error).into_iter().map(|record| record.code).collect()
}

const PURE_STATE: &str = "kind: list\n$state:\n    name: \"enum({{ ['WezTerm'] }})\"\nlist:\n    - WezTerm\n";

#[test]
fn a_pure_state_slot_resolves_in_the_request_and_validates_the_rows() {
    let fixture = Fixture::new(&[]);
    fixture.write("roster.yaml", PURE_STATE);
    let content = fixture.compose(&reader(""), &DataRuntime::new()).unwrap_or_else(|failure| panic!("{}", failure.error));
    assert_eq!(rows(&content)[0]["name"], json!("WezTerm"), "{content}");

    fixture.write("roster.yaml", "kind: list\n$state:\n    name: \"enum({{ ['WezTerm'] }})\"\nlist:\n    - Kitty\n");
    let failure = fixture.compose(&reader(""), &DataRuntime::new()).expect_err("the resolved enum refuses Kitty");
    assert_eq!(codes(&failure), vec!["dm.list.state".to_string()], "{}", failure.error);
}

#[test]
fn a_pure_requirement_slot_resolves_then_checks_the_caller() {
    let fixture = Fixture::new(&[]);
    fixture.write("roster.yaml", "kind: list\n$schema:\n    app: \"enum({{ ['WezTerm'] }})\"\nlist: [a]\n");
    let content =
        fixture.compose(&reader("app: WezTerm"), &DataRuntime::new()).unwrap_or_else(|failure| panic!("{}", failure.error));
    assert_eq!(rows(&content)[0]["name"], json!("a"), "{content}");

    let failure = fixture.compose(&reader("app: Kitty"), &DataRuntime::new()).expect_err("the caller does not match");
    assert_eq!(codes(&failure), vec!["dm.list.requirement".to_string()], "{}", failure.error);
}

/// The roster is granted; the file its `$state` slot reads is not.
const READING_STATE: &str =
    "kind: list\n$state:\n    name: \"enum({{ load_data('./names.json') }})\"\nlist:\n    - WezTerm\n";

#[test]
fn an_ungranted_state_slot_read_needs_approval_and_reads_nothing() {
    let fixture = Fixture::new(&[]);
    fixture.write("roster.yaml", READING_STATE);
    fixture.write("names.json", "[\"WezTerm\"]\n");
    let runtime = DataRuntime::new();
    let failure = fixture.compose(&reader(""), &runtime).expect_err("the slot's read needs approval");
    assert_eq!(codes(&failure), vec!["dm.schema.slot_approval_required".to_string()], "{}", failure.error);
    let records = error_diagnostics(&failure.error);
    let needed = records[0].grants_needed.as_ref().unwrap_or_else(|| panic!("{records:#?}"));
    // A grant names the native path; the read set uses the slash spelling.
    let target = fixture.path("names.json").to_string_lossy().into_owned();
    assert!(!needed.is_empty() && needed.iter().all(|grant| grant.target == target), "{needed:?}");
    assert!(!runtime.read_set().contains(&fixture.entry("names.json")), "{:?}", runtime.read_set());
}

#[test]
fn a_granted_state_slot_read_resolves() {
    let fixture = Fixture::new(&[]);
    fixture.write("roster.yaml", READING_STATE);
    fixture.write("names.json", "[\"WezTerm\"]\n");
    crate::slot_support::write_user_permissions(&fixture.home, &["./names.json"]);
    let runtime = DataRuntime::new();
    let content = fixture.compose(&reader(""), &runtime).unwrap_or_else(|failure| panic!("{}", failure.error));
    assert_eq!(rows(&content)[0]["name"], json!("WezTerm"), "{content}");
    assert!(runtime.read_set().contains(&fixture.entry("names.json")), "{:?}", runtime.read_set());
}

/// A dry run runs a pure slot, and defers an ungranted read instead of
/// asking or calling the declaration invalid.
#[test]
fn a_dry_run_runs_a_pure_slot_and_defers_an_ungranted_one() {
    let fixture = Fixture::new(&[]);
    fixture.write("names.json", "[\"WezTerm\"]\n");
    let dry_run = |roster: &str| {
        fixture.write("roster.yaml", roster);
        let document = fixture.write("doc.md", &reader(""));
        let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(&fixture.root, ""))
            .with_source_file(&document)
            .with_dry_run();
        let session = options.passive_session().cloned().expect("a dry run's session");
        let composed = Markdown::try_from(document.as_path())
            .expect("document")
            .compose_with(&fixture.request(options))
            .map(|(composed, _)| composed.content().to_string());
        (composed, session.deferrals())
    };

    let (pure, deferrals) = dry_run(PURE_STATE);
    let pure = pure.unwrap_or_else(|error| panic!("the pure slot runs: {error}"));
    assert_eq!(rows(&pure)[0]["name"], json!("WezTerm"), "{pure}");
    assert!(deferrals.is_empty(), "{deferrals:?}");

    let (reading, deferrals) = dry_run(READING_STATE);
    let reading = reading.unwrap_or_else(|error| panic!("the ungranted read defers: {error}"));
    assert_eq!(reading.trim_end(), reader("").trim_end(), "the call stays as written");
    let deferral = deferrals.iter().find(|deferral| deferral.construct == DeferredConstruct::Interpolation);
    let deferral = deferral.unwrap_or_else(|| panic!("{deferrals:?}"));
    assert!(matches!(deferral.reason, DeferralReason::ReadNeedsApproval { .. }), "{deferral:?}");
}

/// Control: read from a document's own schema slot, the list's slot
/// resolves through the enclosing session.
#[test]
fn a_list_read_inside_a_schema_slot_resolves_the_lists_slot() {
    let fixture = Fixture::new(&[]);
    fixture.write("roster.yaml", PURE_STATE);
    crate::slot_support::write_user_permissions(&fixture.home, &["./roster.yaml"]);
    let text = "---\n$schema:\n    count: \"number(min({{ length(load_data('./roster.yaml')) }}))\"\ncount: 1\n---\n\nBody.\n";
    let content = fixture.compose(text, &DataRuntime::new()).unwrap_or_else(|failure| panic!("{}", failure.error));
    assert!(content.contains("Body."), "{content}");
}

/// Control: inside a document's schema slot, the list's own slot is still
/// judged by its reads' grants: granting the roster grants nothing it reads.
#[test]
fn a_list_read_inside_a_schema_slot_keeps_the_slot_gate() {
    let fixture = Fixture::new(&[]);
    fixture.write("roster.yaml", READING_STATE);
    fixture.write("names.json", "[\"WezTerm\"]\n");
    crate::slot_support::write_user_permissions(&fixture.home, &["./roster.yaml"]);
    let text = "---\n$schema:\n    count: \"number(min({{ length(load_data('./roster.yaml')) }}))\"\ncount: 1\n---\n\nBody.\n";
    let runtime = DataRuntime::new();
    let failure = fixture.compose(text, &runtime).expect_err("the list's slot read is not granted");
    assert_eq!(codes(&failure), vec!["dm.schema.slot_approval_required".to_string()], "{}", failure.error);
    assert!(!runtime.read_set().contains(&fixture.entry("names.json")), "{:?}", runtime.read_set());
}
