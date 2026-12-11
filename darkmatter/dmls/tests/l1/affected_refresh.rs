//! Level-1 sessions for which open documents a change publishes again.
//!
//! A narrowed change publishes only the documents it reaches, so those tests
//! keep an unrelated document open and assert nothing is published for it. A
//! change nothing narrows (a file appearing, a registry going stale) is
//! asserted only through the dependent document's new findings.
//!
//! Every document is written to disk before it is opened: opening a buffer
//! with no file behind it makes a file appear, which refreshes everything.

use std::path::{Path, PathBuf};

use crate::claudine_schema_discovery as claudine;
use crate::common::{LspFixture, LspWorkspace, matches_event_code};
use dmls::work_counters::work_counts;
use serde_json::{Value, json};

const MISSING_ANCHOR: &str = "link/missing-anchor";
const BROKEN_PATH: &str = "link/missing-file";
const AMBIGUOUS_TARGET: &str = "link/malformed";
const CYCLE: &str = "transclude/cycle";
const NOT_ALLOWED: &str = "sequence/not-allowed";

/// Broken, so a publication for it could not be mistaken for an empty one.
const CONTROL: &str = "# Control\n\n[gone](gone.md)\n";

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn uri(path: &Path) -> String {
    url::Url::from_file_path(path).unwrap().to_string()
}

fn has(diagnostics: &[Value], code: &str) -> bool {
    diagnostics.iter().any(|diagnostic| matches_event_code(diagnostic, code))
}

/// Whether a finding is reported on the property at `pointer`.
fn faults(diagnostics: &[Value], pointer: &str) -> bool {
    diagnostics.iter().any(|diagnostic| diagnostic["data"]["instance_path"] == json!(pointer))
}

/// A session with `control.md` open, and whatever else the test opens.
struct Session<'w> {
    fixture: LspFixture<'w>,
    root: PathBuf,
    control: String,
}

impl<'w> Session<'w> {
    /// Writes `files`, then starts a server on the workspace holding them.
    fn start(workspace: &'w LspWorkspace, files: &[(&str, &str)]) -> Self {
        let root = root_of(workspace);
        for (name, text) in files {
            write(&root.join(name), text);
        }
        Self::over(LspFixture::start(workspace), root)
    }

    fn over(mut fixture: LspFixture<'w>, root: PathBuf) -> Self {
        let control = root.join("control.md");
        write(&control, CONTROL);
        fixture.initialize(json!({
            "processId": null,
            "capabilities": { "workspace": { "didChangeWatchedFiles": { "dynamicRegistration": true } } },
            "workspaceFolders": [{ "uri": url::Url::from_directory_path(&root).unwrap().as_str(), "name": "w" }]
        }));
        let control = uri(&control);
        let mut session = Self { fixture, root, control };
        session.open("control.md");
        session.settle();
        session
    }

    fn uri(&self, name: &str) -> String {
        uri(&self.root.join(name))
    }

    /// Opens `name` with its text on disk.
    fn open(&self, name: &str) {
        let text = std::fs::read_to_string(self.root.join(name)).unwrap();
        let language = if name.ends_with(".md") { "markdown" } else { "yaml" };
        self.fixture.notify(
            "textDocument/didOpen",
            json!({ "textDocument": { "uri": self.uri(name), "languageId": language, "version": 1, "text": text } }),
        );
    }

    fn edit(&self, name: &str, version: i32, text: &str) {
        self.fixture.notify(
            "textDocument/didChange",
            json!({ "textDocument": { "uri": self.uri(name), "version": version }, "contentChanges": [{ "text": text }] }),
        );
    }

    fn close(&self, name: &str) {
        self.fixture.notify("textDocument/didClose", json!({ "textDocument": { "uri": self.uri(name) } }));
    }

    /// Writes `text` to `name` and reports it with `kind` (1 created, 2
    /// changed).
    fn save_and_report(&self, name: &str, text: &str, kind: u8) {
        write(&self.root.join(name), text);
        self.fixture.notify(
            "workspace/didChangeWatchedFiles",
            json!({ "changes": [{ "uri": self.uri(name), "type": kind }] }),
        );
    }

    /// Waits until the server is idle and discards what it published.
    fn settle(&mut self) {
        self.fixture.wait_for_registry_jobs();
        self.fixture.discard_diagnostics();
    }

    /// What was last published for `name` since the session last settled.
    fn published(&mut self, name: &str) -> Option<Vec<Value>> {
        let uri = self.uri(name);
        let params = self.fixture.take_buffered_diagnostics(&uri)?;
        Some(params["diagnostics"].as_array().cloned().unwrap_or_default())
    }

    /// The findings the messages sent since the session last settled
    /// published for `name`, having published nothing for the control.
    fn narrowed(&mut self, name: &str) -> Vec<Value> {
        self.fixture.wait_for_registry_jobs();
        self.assert_control_untouched();
        let found = self.published(name).unwrap_or_else(|| panic!("nothing was published for {name}"));
        self.settle();
        found
    }

    fn assert_control_untouched(&mut self) {
        let control = self.control.clone();
        assert_eq!(self.fixture.take_buffered_diagnostics(&control), None, "an unrelated document was published");
    }

    /// [`Self::narrowed`] for a change that refreshes every document.
    fn refreshed(&mut self, name: &str) -> Vec<Value> {
        self.fixture.wait_for_registry_jobs();
        let found = self.published(name).unwrap_or_else(|| panic!("nothing was published for {name}"));
        self.settle();
        found
    }
}

fn root_of(workspace: &LspWorkspace) -> PathBuf {
    biscuit_file::canonicalize_simplified(workspace.path()).unwrap()
}

#[test]
fn opening_editing_and_closing_a_document_publishes_it_alone() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace, &[("doc.md", "# One\n")]);
    session.open("doc.md");
    assert!(session.narrowed("doc.md").is_empty());

    let before = work_counts();
    session.edit("doc.md", 2, "# Two\n");
    session.fixture.barrier();
    let work = work_counts().since(before);
    assert_eq!((work.overlay_builds, work.publishes), (1, 1), "{work:?}");
    session.assert_control_untouched();
    session.settle();

    session.close("doc.md");
    assert!(session.narrowed("doc.md").is_empty());
}

#[test]
fn a_heading_edited_away_and_back_publishes_the_document_that_links_to_it() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace, &[("a.md", "[b](b.md#target)\n"), ("b.md", "# Target\n")]);
    session.open("a.md");
    session.open("b.md");
    session.settle();

    session.edit("b.md", 2, "# Renamed\n");
    assert!(has(&session.narrowed("a.md"), MISSING_ANCHOR));
    session.edit("b.md", 3, "# Target\n");
    assert!(session.narrowed("a.md").is_empty());
}

#[test]
fn closing_a_buffer_publishes_the_documents_whose_links_it_satisfied() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace, &[("a.md", "[b](b.md#target)\n"), ("b.md", "# Saved\n")]);
    session.open("a.md");
    session.open("b.md");
    session.edit("b.md", 2, "# Target\n");
    session.settle();

    session.close("b.md");
    assert!(has(&session.narrowed("a.md"), MISSING_ANCHOR), "the saved file has no such heading");
}

#[test]
fn closing_an_unedited_buffer_publishes_none_of_its_referrers() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace, &[("a.md", "[b](b.md#target)\n\n::file ./b.md\n"), ("b.md", "# Target\n")]);
    session.open("a.md");
    session.settle();
    session.open("b.md");
    session.narrowed("b.md");
    session.close("b.md");
    session.fixture.wait_for_registry_jobs();
    assert_eq!(session.published("a.md"), None);
}

#[test]
fn a_second_wiki_candidate_opened_over_its_file_publishes_the_document_that_links_to_it() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace, &[("a.md", "[[note]]\n"), ("x/note.md", "# Note\n")]);
    session.open("a.md");
    session.settle();

    // Unreported, so only its buffer brings it into the workspace.
    write(&session.root.join("y/note.md"), "# Note\n");
    session.open("y/note.md");
    assert!(has(&session.narrowed("a.md"), AMBIGUOUS_TARGET));
    session.close("y/note.md");
    assert!(session.narrowed("a.md").is_empty());
}

#[test]
fn an_edit_publishes_every_document_that_includes_it_and_the_cycle_it_opens_and_clears() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(
        &workspace,
        &[("a.md", "::file ./b.md\n"), ("b.md", "::file ./c.md\n"), ("c.md", "One\n")],
    );
    session.open("a.md");
    session.open("c.md");
    session.settle();

    session.edit("c.md", 2, "Two\n");
    assert!(session.narrowed("a.md").is_empty(), "a transitive includer");
    session.edit("c.md", 3, "::file ./a.md\n");
    assert!(has(&session.narrowed("a.md"), CYCLE));
    session.edit("c.md", 4, "Two\n");
    assert!(session.narrowed("a.md").is_empty());
}

#[test]
fn an_unsaved_schema_edit_and_its_close_publish_the_document_the_schema_judges() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(
        &workspace,
        &[
            ("doc.md", "---\n$schema: ./shape.yaml\ncount: 1\n---\n\nBody\n"),
            ("shape.yaml", "$schema:\n  count: number\n"),
        ],
    );
    session.open("doc.md");
    session.open("shape.yaml");
    session.settle();

    session.edit("shape.yaml", 2, "$schema:\n  count: boolean\n");
    assert!(faults(&session.narrowed("doc.md"), "/count"));
    session.close("shape.yaml");
    assert!(session.narrowed("doc.md").is_empty());
}

/// Starts a session whose `doc.md` takes `os`'s members from `os.md`'s
/// frontmatter, which it may read, through a schema slot.
fn slot_session(workspace: &LspWorkspace, gated: bool) -> Session<'_> {
    let root = root_of(workspace);
    write(&root.join("os.md"), "---\nos: [Linux]\n---\n");
    write(
        &root.join("doc.md"),
        "---\n$schema:\n  os: |-\n    enum({{ frontmatter(\"./os.md\", \"os\") }})\nos: Haiku\n---\n\n# Doc\n",
    );
    write(&root.join("home/.darkmatter.yaml"), "permissions:\n    file-read:\n        - \"./os.md\"\n");
    let snapshot = darkmatter::markdown::compose::RequestSnapshot::new(&root).with_home(Some(root.join("home")));
    let fixture = LspFixture::start_with_slot_options(workspace, snapshot, gated, None, None);
    Session::over(fixture, root)
}

#[test]
fn an_unsaved_buffer_a_schema_slot_reads_publishes_the_document_that_reads_it() {
    let workspace = LspWorkspace::new();
    let mut session = slot_session(&workspace, false);
    session.open("doc.md");
    assert!(session.fixture.wait_for_slot_prepared());
    assert!(faults(&session.narrowed("doc.md"), "/os"), "Haiku is not listed on disk");
    session.open("os.md");
    assert!(session.fixture.wait_for_slot_prepared());
    session.settle();

    session.edit("os.md", 2, "---\nos: [Linux, Haiku]\n---\n");
    assert!(session.fixture.wait_for_slot_prepared());
    assert!(!faults(&session.narrowed("doc.md"), "/os"), "the unsaved member is loaded");
}

#[test]
fn a_slot_result_whose_read_changed_while_it_ran_publishes_its_document_alone() {
    let workspace = LspWorkspace::new();
    let mut session = slot_session(&workspace, true);
    session.open("os.md");
    session.open("doc.md");
    session.fixture.wait_for_event(dmls::StartupEvent::SlotPreparing);
    session.settle();

    session.edit("os.md", 2, "---\nos: [Linux, Haiku]\n---\n");
    session.settle();
    session.fixture.release_slot_job();
    assert!(!session.fixture.wait_for_slot_prepared(), "the result predates the edit");
    session.narrowed("doc.md");

    session.fixture.open_slot_gate();
    assert!(session.fixture.wait_for_slot_prepared());
    assert!(!faults(&session.narrowed("doc.md"), "/os"));
}

/// A session with `owner.md` open, whose rows come from `rows.yaml`, also
/// open and holding the key no row may have.
fn sequence_session(workspace: &LspWorkspace) -> Session<'_> {
    let fixture = claudine::Fixture::with_sequence_states(workspace.path());
    fixture.document("rows.yaml", "kind: list\nlist:\n  - name: draft\n    shell: null\n");
    fixture.document("owner.md", "---\nsequence: ./rows.yaml\n---\nReview {{ seq.name }}.\n");
    let root = fixture.repo().join("claudine/lib/tasks");
    write(&root.join("control.md"), CONTROL);
    let mut lsp = LspFixture::start_with_snapshot(workspace, fixture.snapshot());
    lsp.initialize(claudine::initialize_params(&fixture.repo()));
    let mut session = Session { fixture: lsp, control: uri(&root.join("control.md")), root };
    session.open("control.md");
    session.open("rows.yaml");
    session.open("owner.md");
    while !session.fixture.wait_for_slot_prepared() {}
    assert!(has(&session.refreshed("rows.yaml"), NOT_ALLOWED), "the owner's finding is on the rows it reads");
    session
}

#[test]
fn a_sequence_finding_is_cleared_from_its_source_by_the_owners_edit() {
    let workspace = LspWorkspace::new();
    let mut session = sequence_session(&workspace);
    session.edit("owner.md", 2, "---\ntitle: Alone\n---\nReview.\n");
    assert!(!has(&session.narrowed("rows.yaml"), NOT_ALLOWED));
}

#[test]
fn a_sequence_finding_is_cleared_from_its_source_by_the_owners_close() {
    let workspace = LspWorkspace::new();
    let mut session = sequence_session(&workspace);
    session.close("owner.md");
    assert!(!has(&session.narrowed("rows.yaml"), NOT_ALLOWED));
}

#[test]
fn a_saved_trigger_publishes_the_documents_it_types() {
    let workspace = LspWorkspace::new();
    let trigger = |ty: &str| format!("kind: schema-trigger\nmatch:\n  prompt: string(required)\n$schema:\n  count: {ty}\n");
    let mut session = Session::start(
        &workspace,
        &[("doc.md", "---\nprompt: x\ncount: 1\n---\n\nBody\n"), ("schemas/count.trigger.yaml", &trigger("number"))],
    );
    session.open("doc.md");
    assert!(!faults(&session.refreshed("doc.md"), "/count"));

    write(&session.root.join("schemas/count.trigger.yaml"), &trigger("boolean"));
    let saved = session.uri("schemas/count.trigger.yaml");
    session.fixture.notify("textDocument/didSave", json!({ "textDocument": { "uri": saved } }));
    assert!(faults(&session.refreshed("doc.md"), "/count"));
}

#[test]
fn an_unsaved_kind_definition_publishes_the_documents_of_that_kind() {
    let workspace = LspWorkspace::new();
    crate::yaml_document_session::init_repository(workspace.path());
    let definition = |owner: &str| format!("kind: yaml-schema\n$schema:\n    kind: literal(roster; required)\n    owner: {owner}\n");
    let mut session = Session::start(
        &workspace,
        &[("schemas/roster.yaml", &definition("string")), ("team.yaml", "kind: roster\nowner: ops\n")],
    );
    session.open("team.yaml");
    session.open("schemas/roster.yaml");
    assert!(!faults(&session.refreshed("team.yaml"), "/owner"));

    session.edit("schemas/roster.yaml", 2, &definition("number"));
    assert!(faults(&session.refreshed("team.yaml"), "/owner"));
}

#[test]
fn a_reported_second_wiki_candidate_publishes_the_document_that_links_to_it() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace, &[("a.md", "[[note]]\n"), ("x/note.md", "# Note\n")]);
    session.open("a.md");
    session.settle();
    session.save_and_report("y/note.md", "# Note\n", 1);
    assert!(has(&session.refreshed("a.md"), AMBIGUOUS_TARGET));
}

#[test]
fn a_reported_missing_link_target_publishes_the_document_that_links_to_it() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace, &[("a.md", "[b](b.md)\n")]);
    session.open("a.md");
    assert!(has(&session.refreshed("a.md"), BROKEN_PATH));
    session.save_and_report("b.md", "# B\n", 1);
    assert!(session.refreshed("a.md").is_empty());
}

/// The heading a stale parse was missing is found, though the link that
/// wants it resolved to nothing.
#[test]
fn a_reported_edit_of_a_closed_file_restores_the_heading_a_link_wants() {
    for link in ["[b](b.md#target)\n", "[[b#Target]]\n"] {
        restores_the_heading(link);
    }
}

fn restores_the_heading(link: &str) {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace, &[("a.md", link), ("b.md", "# Other\n")]);
    session.open("a.md");
    assert!(has(&session.refreshed("a.md"), MISSING_ANCHOR));
    session.save_and_report("b.md", "# Target\n", 2);
    assert!(session.refreshed("a.md").is_empty());
}
