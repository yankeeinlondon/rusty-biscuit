//! Level-1 sessions for what a request reuses of the document's last
//! analysis, and what makes it analyze the document again.

use std::path::{Path, PathBuf};

use crate::common::{LspFixture, LspWorkspace, matches_event_code};
use dmls::StartupEvent;
use dmls::work_counters::{WorkCounts, work_counts};
use lsp_server::RequestId;
use serde_json::{Value, json};

/// Its body holds a misspelled name, whose hover shows the lines around it,
/// and an unparsable key reference, which has a quick fix.
const DOC: &str = "---\nname: Ada\nfoo--bar: x\n---\n\n# Heading\n\nBefore.\nHello {{ nmae }}\nAfter.\n\n{{ foo--bar }}\n";

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn uri(path: &Path) -> String {
    url::Url::from_file_path(path).unwrap().to_string()
}

/// Overlay builds and provider diagnostics runs since `before`.
fn analyses_since(before: WorkCounts) -> (usize, usize) {
    let work = work_counts().since(before);
    (work.overlay_builds, work.provider_diagnostic_runs)
}

struct Session<'w> {
    fixture: LspFixture<'w>,
    root: PathBuf,
}

impl<'w> Session<'w> {
    /// Writes `files` and starts `fixture`'s session over them.
    fn start(workspace: &'w LspWorkspace, files: &[(&str, &str)], fixture: LspFixture<'w>) -> Self {
        let root = biscuit_file::canonicalize_simplified(workspace.path()).unwrap();
        for (name, text) in files {
            write(&root.join(name), text);
        }
        let mut session = Self { fixture, root };
        session.fixture.initialize(json!({
            "processId": null,
            "capabilities": {
                "textDocument": { "hover": { "contentFormat": ["plaintext"] } },
                "workspace": { "didChangeWatchedFiles": { "dynamicRegistration": true } }
            },
            "workspaceFolders": [{ "uri": url::Url::from_directory_path(&session.root).unwrap().as_str(), "name": "w" }]
        }));
        session
    }

    /// A session with `text` open and its diagnostics published.
    fn over(workspace: &'w LspWorkspace, text: &str) -> Self {
        let mut session = Self::start(workspace, &[("doc.md", text)], LspFixture::start(workspace));
        session.open("doc.md", text);
        session.fixture.wait_for_registry_jobs();
        session
    }

    fn uri(&self, name: &str) -> String {
        uri(&self.root.join(name))
    }

    fn open(&self, name: &str, text: &str) {
        self.fixture.notify(
            "textDocument/didOpen",
            json!({ "textDocument": { "uri": self.uri(name), "languageId": "markdown", "version": 1, "text": text } }),
        );
    }

    fn edit(&self, name: &str, version: i32, text: &str) {
        self.fixture.notify(
            "textDocument/didChange",
            json!({ "textDocument": { "uri": self.uri(name), "version": version }, "contentChanges": [{ "text": text }] }),
        );
    }

    /// `doc.md` with the position of `needle`.
    fn at(&self, text: &str, needle: &str) -> Value {
        let (line, found) = text.lines().enumerate().find(|(_, line)| line.contains(needle)).unwrap();
        json!({
            "textDocument": { "uri": self.uri("doc.md") },
            "position": { "line": line, "character": found.find(needle).unwrap() + 1 }
        })
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let response = self.fixture.request(method, params);
        assert!(response.error.is_none(), "{method}: {response:?}");
        response.result.unwrap_or_default()
    }

    fn hover(&mut self, text: &str, needle: &str) -> Value {
        self.request("textDocument/hover", self.at(text, needle))
    }

    fn symbols(&mut self) -> String {
        let document = json!({ "textDocument": { "uri": self.uri("doc.md") } });
        self.request("textDocument/documentSymbol", document).to_string()
    }

    fn published(&mut self) -> Vec<Value> {
        let uri = self.uri("doc.md");
        let params = self.fixture.take_buffered_diagnostics(&uri).expect("diagnostics were published");
        params["diagnostics"].as_array().cloned().unwrap_or_default()
    }
}

fn shown(hover: &Value) -> &str {
    hover["contents"]["value"].as_str().unwrap_or_else(|| panic!("no hover: {hover}"))
}

#[test]
fn requests_on_a_published_document_analyze_nothing() {
    let workspace = LspWorkspace::new();
    let mut session = Session::over(&workspace, DOC);
    let published = session.published();
    let fixable = published
        .iter()
        .find(|row| matches_event_code(row, "dm.expression.undeclared_property") && row["range"]["start"]["line"] == 11)
        .unwrap_or_else(|| panic!("{published:#?}"))
        .clone();
    let document = json!({ "textDocument": { "uri": session.uri("doc.md") } });

    let before = work_counts();
    assert!(shown(&session.hover(DOC, "nmae")).contains("Undefined Variable: nmae"));
    let completions = session.request("textDocument/completion", session.at(DOC, "nmae"));
    assert!(!completions.as_array().unwrap().is_empty());
    let tokens = session.request("textDocument/semanticTokens/full", document.clone());
    assert!(!tokens["data"].as_array().unwrap().is_empty(), "{tokens}");
    assert!(session.symbols().contains("Heading"));
    let actions = session.request(
        "textDocument/codeAction",
        json!({ "textDocument": document["textDocument"], "range": fixable["range"], "context": { "diagnostics": [fixable] } }),
    );
    assert_eq!(actions[0]["kind"], "quickfix", "{actions}");
    assert_eq!(analyses_since(before), (0, 0));
    session.fixture.shutdown();
}

#[test]
fn a_request_that_reads_a_referenced_document_runs_the_diagnostics_again_over_the_same_overlay() {
    let workspace = LspWorkspace::new();
    let text = "---\nname: Ada\n---\n\n[other](other.md)\n";
    let files = [("doc.md", text), ("other.md", "# Elsewhere\n")];
    let mut session = Session::start(&workspace, &files, LspFixture::start(&workspace));
    session.open("doc.md", text);
    session.fixture.wait_for_registry_jobs();

    let before = work_counts();
    let first = session.hover(text, "other.md");
    assert!(shown(&first).contains("Elsewhere"), "{first}");
    assert_eq!(analyses_since(before), (0, 1));
    let before = work_counts();
    assert_eq!(session.hover(text, "other.md"), first);
    assert_eq!(analyses_since(before), (0, 0));
    session.fixture.shutdown();
}

/// The refresh of an edit a request analyzed first publishes what the
/// request computed, and a later change to what it read still reaches it.
#[test]
fn a_refresh_publishes_the_analysis_of_the_request_before_it() {
    let workspace = LspWorkspace::new();
    let doc = |count: &str| format!("---\n$schema: ./shape.yaml\ncount: {count}\n---\n\n# Heading\n\nBody\n");
    let files = [("doc.md", &*doc("1")), ("shape.yaml", "$schema:\n  count: number\n")];
    let mut session = Session::start(&workspace, &files, LspFixture::start_with_inbox_gate(&workspace));
    session.open("doc.md", &doc("1"));
    session.fixture.wait_for_registry_jobs();
    session.fixture.discard_diagnostics();

    session.fixture.hold_inbox();
    session.edit("doc.md", 2, &doc("wrong"));
    let hover = session.at(&doc("wrong"), "Heading");
    session.fixture.send_request_with_id(RequestId::from(900), "textDocument/hover", hover);
    session.fixture.wait_for_admitted("textDocument/hover");
    let before = work_counts();
    session.fixture.release_inbox_hold();
    session.fixture.barrier();
    let work = work_counts().since(before);
    assert_eq!((work.overlay_builds, work.provider_diagnostic_runs, work.publishes), (1, 1, 1), "{work:?}");
    let faulted = |found: Vec<Value>| found.iter().any(|row| row["data"]["instance_path"] == "/count");
    assert!(faulted(session.published()));

    write(&session.root.join("shape.yaml"), "$schema:\n  count: string\n");
    let changed = json!({ "changes": [{ "uri": session.uri("shape.yaml"), "type": 2 }] });
    session.fixture.notify("workspace/didChangeWatchedFiles", changed);
    session.fixture.wait_for_registry_jobs();
    assert!(!faulted(session.published()), "the changed schema accepts it");
    session.fixture.shutdown();
}

/// A workspace pass installs each scope it prepares at once and reports
/// only when it ends, so between two scopes nothing has told dispatch that
/// anything was installed.
#[test]
fn a_registry_installed_but_not_yet_reported_is_not_answered_from_the_old_analysis() {
    let workspace = LspWorkspace::new();
    let trigger = |name: &str| format!("kind: schema-trigger\nmatch:\n  {name}: string(required)\n$schema:\n  count: number\n");
    let mut files = Vec::new();
    for repo in ["first", "second"] {
        std::fs::create_dir_all(workspace.path().join(repo).join(".git/objects")).unwrap();
        std::fs::create_dir_all(workspace.path().join(repo).join(".git/refs/heads")).unwrap();
        write(&workspace.path().join(repo).join(".git/HEAD"), "ref: refs/heads/main\n");
        write(&workspace.path().join(repo).join(".git/config"), "[core]\n\trepositoryformatversion = 0\n\tbare = false\n");
        files.push(format!("{repo}/schemas/count.trigger.yaml"));
    }
    for file in &files {
        write(&workspace.path().join(file), &trigger("prompt"));
    }
    let mut fixture = LspFixture::start_with_registry_probe_gate(&workspace);
    let folder = |name: &str| json!({ "uri": url::Url::from_directory_path(workspace.path().join(name)).unwrap().as_str(), "name": name });
    fixture.initialize(json!({
        "processId": null,
        "capabilities": { "workspace": { "didChangeWatchedFiles": { "dynamicRegistration": true } } },
        "workspaceFolders": [folder("first"), folder("second")]
    }));
    // Prepared by neither scope, so its requests never wait for one.
    let doc = uri(&workspace.path().join("second/plain.md"));
    write(&workspace.path().join("second/plain.md"), "# Plain\n");
    fixture.notify(
        "textDocument/didOpen",
        json!({ "textDocument": { "uri": doc, "languageId": "markdown", "version": 1, "text": "# Plain\n" } }),
    );
    fixture.flush_server();

    let changed = workspace.path().join(&files[0]);
    write(&changed, &trigger("headline"));
    fixture.notify("workspace/didChangeWatchedFiles", json!({ "changes": [{ "uri": uri(&changed), "type": 2 }] }));
    fixture.wait_for_event(StartupEvent::WorkspaceProbePreparing);
    fixture.barrier();
    let ask = |fixture: &mut LspFixture<'_>| {
        let before = work_counts();
        let symbols = fixture.request("textDocument/documentSymbol", json!({ "textDocument": { "uri": doc } }));
        assert!(symbols.result.unwrap_or_default().to_string().contains("Plain"));
        analyses_since(before)
    };
    assert_eq!(ask(&mut fixture), (0, 0), "nothing is installed while the first scope is held");

    fixture.release_registry_probe();
    fixture.wait_for_event(StartupEvent::WorkspaceProbePreparing);
    assert_eq!(ask(&mut fixture), (1, 0), "the first scope is installed, and the second is held");
    assert_eq!(ask(&mut fixture), (0, 0));

    fixture.open_registry_probe_gate();
    fixture.shutdown();
}

#[test]
fn a_reopened_document_is_analyzed_again() {
    let workspace = LspWorkspace::new();
    let mut session = Session::over(&workspace, DOC);
    assert!(session.symbols().contains("Heading"));
    let before = work_counts();
    let uri = session.uri("doc.md");
    session.fixture.notify("textDocument/didClose", json!({ "textDocument": { "uri": uri } }));
    assert_eq!(session.symbols(), "[]", "a closed document has no analysis to answer from");
    // The version the closed buffer had, with other text.
    session.open("doc.md", &DOC.replace("Heading", "Reopened"));
    session.fixture.barrier();
    assert_eq!(analyses_since(before), (1, 1));
    let symbols = session.symbols();
    assert!(symbols.contains("Reopened") && !symbols.contains("Heading"), "{symbols}");
    session.fixture.shutdown();
}

#[test]
fn a_command_makes_the_document_analyzed_again() {
    let workspace = LspWorkspace::new();
    let mut session = Session::over(&workspace, DOC);
    let before = work_counts();
    session.request("workspace/executeCommand", json!({ "command": "dmls.refreshSchemaSlots", "arguments": [] }));
    session.fixture.barrier();
    assert_eq!(analyses_since(before), (1, 1));
    session.fixture.shutdown();
}

/// While the slot worker resolves what a document's schema asked for,
/// requests reuse the analysis that asked; its result replaces it.
#[test]
fn requests_reuse_an_analysis_that_waits_for_a_schema_slot() {
    let workspace = LspWorkspace::new();
    let root = biscuit_file::canonicalize_simplified(workspace.path()).unwrap();
    let text = "---\n$schema:\n  os: |-\n    enum({{ frontmatter(\"./os.md\", \"os\") }})\nos: Haiku\n---\n\n# Doc\n";
    write(&root.join("home/.darkmatter.yaml"), "permissions:\n    file-read:\n        - \"./os.md\"\n");
    let snapshot = darkmatter::markdown::compose::RequestSnapshot::new(&root).with_home(Some(root.join("home")));
    let files = [("doc.md", text), ("os.md", "---\nos: [Linux]\n---\n")];
    let fixture = LspFixture::start_with_slot_options(&workspace, snapshot, true, None, None);
    let mut session = Session::start(&workspace, &files, fixture);
    session.open("doc.md", text);
    session.fixture.wait_for_event(StartupEvent::SlotPreparing);
    session.fixture.wait_for_registry_jobs();

    let before = work_counts();
    session.hover(text, "Doc");
    assert_eq!(analyses_since(before), (0, 0));

    session.fixture.discard_diagnostics();
    session.fixture.open_slot_gate();
    assert!(session.fixture.wait_for_slot_prepared());
    session.fixture.barrier();
    assert!(session.published().iter().any(|row| row["data"]["instance_path"] == "/os"), "Haiku is not listed");
    session.fixture.shutdown();
}

#[test]
fn a_reused_finding_keeps_the_excerpt_it_was_found_with_until_the_text_changes() {
    let workspace = LspWorkspace::new();
    let files = [("doc.md", DOC)];
    let mut session = Session::start(&workspace, &files, LspFixture::start_with_inbox_gate(&workspace));
    session.open("doc.md", DOC);
    session.fixture.wait_for_registry_jobs();

    let before = work_counts();
    let first = session.hover(DOC, "nmae");
    let excerpt = |hover: &Value, line: &str| shown(hover).contains(line);
    assert!(excerpt(&first, "Hello {{ nmae }}") && excerpt(&first, "Before."), "{first}");
    // Equal as a whole, the observation time included.
    assert_eq!(session.hover(DOC, "nmae"), first);
    assert_eq!(analyses_since(before), (0, 0));

    let edited = DOC.replace("Hello", "Goodbye").replace("Before.", "Ahead.");
    session.fixture.hold_inbox();
    session.edit("doc.md", 2, &edited);
    let params = session.at(&edited, "nmae");
    session.fixture.send_request_with_id(RequestId::from(901), "textDocument/hover", params);
    session.fixture.wait_for_admitted("textDocument/hover");
    session.fixture.release_inbox_hold();
    let hover = session.fixture.expect_response(RequestId::from(901)).result.unwrap();
    assert!(excerpt(&hover, "Goodbye {{ nmae }}") && excerpt(&hover, "Ahead."), "{hover}");
    assert!(!excerpt(&hover, "Hello") && !excerpt(&hover, "Before."), "{hover}");
    session.fixture.shutdown();
}
