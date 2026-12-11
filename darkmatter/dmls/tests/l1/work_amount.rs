//! How much work each ordinary editor action costs a settled session with an
//! unrelated document open: the language server's performance contract,
//! stated as counts rather than times.
//!
//! The files are fixed here and the registry is settled before counting
//! starts, so every count is the action's own. Finer cases live with the
//! mechanism they exercise (`coalescing`, `affected_refresh`,
//! `analysis_reuse`, `repository_contexts`).

use std::path::{Path, PathBuf};

use crate::common::{LspFixture, LspWorkspace};
use dmls::context::context_build_count;
use dmls::work_counters::{WorkCounts, work_counts};
use serde_json::{Value, json};
use simplified_schema::work_counters::source_opens;

const EDITED_SCHEMA: &str = "$schema:\n  title: string\n";
const OTHER_SCHEMA: &str = "$schema:\n  count: number\n";
/// The unrelated document's `count` is wrong and its link is broken, so it
/// has findings a needless publish would repeat.
const OTHER: &str = "---\n$schema: ./other.schema.yaml\ncount: many\n---\n\n# Other\n\n[gone](gone.md)\n";

/// The edited document, with `line` in its body.
fn edited(line: &str) -> String {
    format!("---\n$schema: ./edited.schema.yaml\ntitle: One\n---\n\n# Heading\n\n{line}\n")
}

/// The work done since a point in the session.
struct Work {
    counts: WorkCounts,
    contexts: usize,
    /// Reads of the unrelated document's schema.
    other_schema_opens: usize,
}

struct Session<'w> {
    fixture: LspFixture<'w>,
    root: PathBuf,
}

impl<'w> Session<'w> {
    /// Opens `edited.md` and `other.md`, both in one repository and neither
    /// referring to the other, and settles.
    fn start(workspace: &'w LspWorkspace, fixture: LspFixture<'w>) -> Self {
        let root = biscuit_file::canonicalize_simplified(workspace.path()).unwrap();
        crate::yaml_document_session::init_repository(&root);
        let files = [
            ("edited.schema.yaml", EDITED_SCHEMA),
            ("other.schema.yaml", OTHER_SCHEMA),
            ("edited.md", &*edited("First.")),
            ("other.md", OTHER),
            ("closed.md", "# Closed\n"),
        ];
        for (name, text) in files {
            std::fs::write(root.join(name), text).unwrap();
        }
        let mut session = Self { fixture, root };
        let before = session.mark();
        session.fixture.initialize(json!({
            "processId": null,
            "capabilities": { "workspace": { "didChangeWatchedFiles": { "dynamicRegistration": true } } },
            "workspaceFolders": [{ "uri": url::Url::from_directory_path(&session.root).unwrap().as_str(), "name": "w" }]
        }));

        session.open("other.md", OTHER);
        session.open("edited.md", &edited("First."));
        session.fixture.wait_for_registry_jobs();
        let started = session.since(&before);
        assert!(started.contexts > 0, "the repository's context was built, so a rebuild would show");
        assert!(started.other_schema_opens > 0, "the unrelated schema was read, so a reread would show");
        assert!(started.counts.root_assemblies > 0, "its root was assembled, so a reassembly would show");
        let findings = session.take_published("other.md");
        assert!(!findings.last().unwrap()["diagnostics"].as_array().unwrap().is_empty(), "{findings:#?}");
        session.fixture.discard_diagnostics();
        session
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    fn uri(&self, name: &str) -> String {
        uri(&self.path(name))
    }

    fn open(&self, name: &str, text: &str) {
        self.fixture.notify(
            "textDocument/didOpen",
            json!({ "textDocument": { "uri": self.uri(name), "languageId": "markdown", "version": 1, "text": text } }),
        );
    }

    fn edit(&self, version: i32, line: &str) {
        self.fixture.notify(
            "textDocument/didChange",
            json!({
                "textDocument": { "uri": self.uri("edited.md"), "version": version },
                "contentChanges": [{ "text": edited(line) }]
            }),
        );
    }

    /// Waits until the server has nothing left to do. Sends no request, which
    /// could itself analyze a document.
    fn settle(&mut self) {
        self.fixture.barrier();
        self.fixture.wait_for_registry_jobs();
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let response = self.fixture.request(method, params);
        assert!(response.error.is_none(), "{method}: {response:?}");
        response.result.unwrap_or_default()
    }

    /// The publications buffered for `name`, oldest first.
    fn take_published(&mut self, name: &str) -> Vec<Value> {
        let uri = self.uri(name);
        let mut published: Vec<_> = std::iter::from_fn(|| self.fixture.take_buffered_diagnostics(&uri)).collect();
        published.reverse();
        published
    }

    fn mark(&self) -> Work {
        Work {
            counts: work_counts(),
            contexts: context_build_count(),
            other_schema_opens: source_opens(&self.path("other.schema.yaml")),
        }
    }

    fn since(&self, before: &Work) -> Work {
        let now = self.mark();
        Work {
            counts: now.counts.since(before.counts),
            contexts: now.contexts - before.contexts,
            other_schema_opens: now.other_schema_opens - before.other_schema_opens,
        }
    }
}

fn uri(path: &Path) -> String {
    url::Url::from_file_path(path).unwrap().to_string()
}

#[test]
fn one_body_edit_analyzes_and_publishes_the_edited_document_alone() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace, LspFixture::start(&workspace));

    let before = session.mark();
    session.edit(2, "Second.");
    session.settle();

    let work = session.since(&before);
    assert_eq!(work.counts.overlay_builds, 1, "{:?}", work.counts);
    assert_eq!(work.counts.publishes, 1, "{:?}", work.counts);
    assert!(work.counts.root_assemblies <= 1, "at most the edited document's: {:?}", work.counts);
    assert_eq!(work.contexts, 0, "no context was rebuilt");
    assert_eq!(work.other_schema_opens, 0, "the unrelated schema was not read again");
    let published = session.take_published("edited.md");
    assert_eq!(published.len(), 1, "{published:#?}");
    assert_eq!(published[0]["version"], 2);
    assert_eq!(session.take_published("other.md"), Vec::<Value>::new());
    session.fixture.shutdown();
}

#[test]
fn five_requests_after_an_edit_analyze_nothing_more() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace, LspFixture::start(&workspace));
    session.edit(2, "Second.");
    session.settle();

    let before = session.mark();
    let document = json!({ "uri": session.uri("edited.md") });
    let hover = session.request(
        "textDocument/hover",
        json!({ "textDocument": document, "position": { "line": 2, "character": 2 } }),
    );
    assert!(hover.to_string().contains("title"), "{hover}");
    let tokens = session.request("textDocument/semanticTokens/full", json!({ "textDocument": document }));
    assert!(tokens["data"].is_array(), "{tokens}");
    let symbols = session.request("textDocument/documentSymbol", json!({ "textDocument": document }));
    assert!(symbols.to_string().contains("Heading"), "{symbols}");
    let folds = session.request("textDocument/foldingRange", json!({ "textDocument": document }));
    assert!(folds.is_array(), "{folds}");
    let actions = session.request(
        "textDocument/codeAction",
        json!({
            "textDocument": document,
            "range": { "start": { "line": 7, "character": 0 }, "end": { "line": 7, "character": 1 } },
            "context": { "diagnostics": [] }
        }),
    );
    assert!(actions.is_array() || actions.is_null(), "{actions}");
    session.settle();

    let work = session.since(&before);
    assert_eq!((work.counts.overlay_builds, work.counts.provider_diagnostic_runs), (0, 0), "{:?}", work.counts);
    session.fixture.shutdown();
}

#[test]
fn twenty_staged_edits_refresh_at_most_twice_and_publish_the_last() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace, LspFixture::start_with_inbox_gate(&workspace));

    session.fixture.hold_inbox();
    let before = session.mark();
    for version in 2..=21 {
        session.edit(version, &format!("Version {version}."));
    }
    for _ in 2..=21 {
        session.fixture.wait_for_admitted("textDocument/didChange");
    }
    session.fixture.release_inbox_hold();
    session.settle();

    let work = session.since(&before);
    assert!((1..=2).contains(&work.counts.refresh_batches), "{:?}", work.counts);
    let published = session.take_published("edited.md");
    assert_eq!(published.last().expect("the burst was published")["version"], 21);
    assert_eq!(session.take_published("other.md"), Vec::<Value>::new());
    session.fixture.shutdown();
}

#[test]
fn a_watched_change_to_an_unrelated_document_costs_nothing() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace, LspFixture::start(&workspace));

    let before = session.mark();
    std::fs::write(session.path("closed.md"), "# Changed\n").unwrap();
    session.fixture.notify(
        "workspace/didChangeWatchedFiles",
        json!({ "changes": [{ "uri": session.uri("closed.md"), "type": 2 }] }),
    );
    session.settle();

    let work = session.since(&before);
    assert_eq!(work.contexts, 0, "no context was rebuilt");
    assert_eq!((work.counts.overlay_builds, work.counts.publishes), (0, 0), "{:?}", work.counts);
    session.fixture.shutdown();
}
