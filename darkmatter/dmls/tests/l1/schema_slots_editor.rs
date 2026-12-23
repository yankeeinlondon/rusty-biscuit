//! Schema slots in the editor: a document whose `$schema` holds a
//! `{{ load_data(…) }}` slot is resolved on the slot worker, never on a
//! request, and served from the worker's last installed snapshot.
//!
//! Boundary: the LSP protocol (an in-memory `Connection` driving the real
//! server, router, overlay, slot worker, and `permissions` loading), the
//! filesystem (data files and the user `.darkmatter.yaml` under the
//! fixture's own `HOME`), and Git (a repository built with `git` for the
//! commit-rule cell). F2, L1: no terminal, no editor process, and no window.
//!
//! The data file lies outside any repository in every cell but the Git
//! ones, so its read is decided by the user's `permissions.file-read` under
//! the fixture `HOME` (which the cells that need approval set to admit
//! nothing), or an in-memory approval given through `dmls.grantSlotRead`.

use std::path::{Path, PathBuf};

use crate::common;

use common::{LspFixture, LspWorkspace};
use serde_json::{Value, json};

const SCHEMA_DOC: &str = "---\n$schema:\n  os: enum({{ load_data(\"./os.yaml\", \"string[]\") }})\nos: Linux\n---\n\n# Doc\n";

/// A workspace whose `os.yaml` lists `members`, under user permissions
/// admitting no read; returns the canonical workspace folder.
fn workspace_with_data(workspace: &LspWorkspace, members: &[&str]) -> PathBuf {
    let root = biscuit_file::canonicalize_simplified(workspace.path()).unwrap();
    write_members(&root.join("os.yaml"), members);
    write_user_config(&root, NO_READS);
    root
}

/// A `permissions` block pre-approving no read.
const NO_READS: &str = "permissions:\n    file-read: []\n";

fn write_members(path: &Path, members: &[&str]) {
    let text: String = members.iter().map(|member| format!("- {member}\n")).collect();
    std::fs::write(path, text).unwrap();
}

/// The fixture `HOME`'s user configuration.
fn user_config(root: &Path) -> PathBuf {
    root.join("home").join(".darkmatter.yaml")
}

fn write_user_config(root: &Path, text: &str) {
    let path = user_config(root);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// The user's `permissions.file-read` admitting exactly `entries`.
fn permit(root: &Path, entries: &[&str]) {
    let list: String = entries.iter().map(|entry| format!("        - \"{entry}\"\n")).collect();
    write_user_config(root, &format!("permissions:\n    file-read:\n{list}"));
}

/// Admits `file` (in the workspace folder, beside `doc.md`) in the user's
/// `permissions.file-read`, relative to the reading document.
fn allow_file_persisted(root: &Path, file: &Path) {
    let relative = file.strip_prefix(root).expect("a workspace file");
    permit(root, &[&format!("./{}", biscuit_file::to_forward_slash_string(relative))]);
}

fn snapshot(root: &Path) -> darkmatter::markdown::compose::RequestSnapshot {
    darkmatter::markdown::compose::RequestSnapshot::new(root).with_home(Some(root.join("home")))
}

/// Initialize params for a client that watches files, with relative
/// patterns, so the server registers its slot watches.
fn params(root: &Path) -> Value {
    let root_uri = url::Url::from_directory_path(root).unwrap();
    json!({
        "processId": null,
        "capabilities": {
            "general": { "positionEncodings": ["utf-8"] },
            "workspace": {
                "didChangeWatchedFiles": { "dynamicRegistration": true, "relativePatternSupport": true }
            },
            "textDocument": { "hover": { "contentFormat": ["markdown"] } }
        },
        "workspaceFolders": [ { "uri": root_uri.as_str(), "name": "slots" } ]
    })
}

fn uri(path: &Path) -> String {
    url::Url::from_file_path(path).unwrap().to_string()
}

fn open(fixture: &LspFixture, path: &Path, text: &str, version: i32) {
    let language = match path.extension().and_then(|extension| extension.to_str()) {
        Some("md") | None => "markdown",
        Some(extension) => extension,
    };
    fixture.notify(
        "textDocument/didOpen",
        json!({ "textDocument": { "uri": uri(path), "languageId": language, "version": version, "text": text } }),
    );
}

fn change(fixture: &LspFixture, path: &Path, text: &str, version: i32) {
    fixture.notify(
        "textDocument/didChange",
        json!({ "textDocument": { "uri": uri(path), "version": version }, "contentChanges": [ { "text": text } ] }),
    );
}

fn watched_change(fixture: &LspFixture, path: &Path, kind: u32) {
    fixture.notify("workspace/didChangeWatchedFiles", json!({ "changes": [ { "uri": uri(path), "type": kind } ] }));
}

fn codes(diagnostics: &[Value]) -> Vec<String> {
    diagnostics.iter().filter_map(|diagnostic| diagnostic["code"].as_str().map(str::to_string)).collect()
}

fn with_code<'d>(diagnostics: &'d [Value], code: &str) -> Vec<&'d Value> {
    diagnostics.iter().filter(|diagnostic| crate::common::matches_event_code(diagnostic, code)).collect()
}

/// Opens `doc` and returns the diagnostics published once its first slot
/// job is installed.
fn open_and_resolve(fixture: &mut LspFixture, doc: &Path, text: &str) -> Vec<Value> {
    open(fixture, doc, text, 1);
    assert!(fixture.wait_for_slot_prepared(), "the first job is installed");
    fixture.flush_server();
    fixture.wait_for_diagnostics(&uri(doc))
}

/// The message of the schema problem on `os`, if any.
fn invalid_os(diagnostics: &[Value]) -> Option<String> {
    diagnostics
        .iter()
        .find(|diagnostic| diagnostic["data"]["instance_path"] == json!("/os"))
        .map(|diagnostic| diagnostic["message"].as_str().unwrap().to_string())
}

#[test]
fn a_persisted_grant_resolves_the_slot_and_the_frontmatter_is_judged_against_the_loaded_members() {
    let workspace = LspWorkspace::new();
    let root = workspace_with_data(&workspace, &["Linux", "macOS"]);
    allow_file_persisted(&root, &root.join("os.yaml"));
    let doc = root.join("doc.md");
    let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
    fixture.initialize(params(&root));

    let diagnostics = open_and_resolve(&mut fixture, &doc, SCHEMA_DOC);
    assert!(
        with_code(&diagnostics, "dm.schema.slot_pending").is_empty()
            && with_code(&diagnostics, "schema/not-approved/non-interactive").is_empty(),
        "{diagnostics:#?}"
    );
    assert_eq!(invalid_os(&diagnostics), None, "Linux is a loaded member: {diagnostics:#?}");

    change(&fixture, &doc, &SCHEMA_DOC.replace("os: Linux", "os: BeOS"), 2);
    fixture.flush_server();
    let diagnostics = fixture.wait_for_diagnostics(&uri(&doc));
    let message = invalid_os(&diagnostics).unwrap_or_else(|| panic!("BeOS is rejected: {diagnostics:#?}"));
    assert!(message.contains("macOS"), "the problem names the loaded members: {message}");
}

#[test]
fn an_unapproved_read_is_reported_at_the_slot_and_the_frontmatter_is_never_judged_unconstrained() {
    let workspace = LspWorkspace::new();
    let root = workspace_with_data(&workspace, &["Linux"]);
    let doc = root.join("doc.md");
    // `title: 3` would be a problem under any schema; an unresolved
    // template validates nothing, so it is not reported.
    let text = SCHEMA_DOC.replace("os: Linux", "os: BeOS\ntitle: 3");
    let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
    fixture.initialize(params(&root));

    let diagnostics = open_and_resolve(&mut fixture, &doc, &text);
    let approval = with_code(&diagnostics, "schema/not-approved/non-interactive");
    assert_eq!(approval.len(), 1, "{diagnostics:#?}");
    let slot_start = text.find("{{").unwrap();
    let line = text[..slot_start].matches('\n').count();
    assert_eq!(approval[0]["range"]["start"]["line"], json!(line), "ranged at the slot: {:#?}", approval[0]);
    assert_eq!(approval[0]["severity"], json!(2));
    let choices = approval[0]["data"]["choices"].as_array().expect("grant choices");
    assert!(choices.iter().any(|choice| choice["decision"] == json!("allow") && choice["scope"] == json!("persisted")));
    assert!(choices.iter().any(|choice| choice["decision"] == json!("deny")));
    assert_eq!(
        codes(&diagnostics).iter().filter(|code| !matches!(code.as_str(), "schema/not-approved/non-interactive" | "dm.schema.slot_pending")).count(),
        0,
        "no schema verdict without a resolved schema: {diagnostics:#?}"
    );
    // Nothing prompts: the server asked the client nothing but watcher
    // registrations.
    assert!(
        fixture
            .buffered_server_requests()
            .iter()
            .all(|request| request.method == "client/registerCapability" || request.method == "client/unregisterCapability"
                || request.method == "window/workDoneProgress/create"),
        "{:?}",
        fixture.buffered_server_requests().iter().map(|request| &request.method).collect::<Vec<_>>()
    );
}

/// The workspace folder is the server's home here, so the data file has a
/// portable `~/` spelling that "always allow" can save.
#[test]
fn a_quick_fix_runs_the_grant_command_which_saves_the_permission_and_refreshes_the_document() {
    let workspace = LspWorkspace::new();
    let root = workspace_with_data(&workspace, &["Linux", "macOS"]);
    let config = root.join(".darkmatter.yaml");
    std::fs::write(&config, NO_READS).unwrap();
    let doc = root.join("doc.md");
    let text = SCHEMA_DOC.replace("os: Linux", "os: BeOS");
    let home_snapshot = darkmatter::markdown::compose::RequestSnapshot::new(&root).with_home(Some(root.clone()));
    let mut fixture = LspFixture::start_with_snapshot(&workspace, home_snapshot);
    fixture.initialize(params(&root));
    let diagnostics = open_and_resolve(&mut fixture, &doc, &text);
    let approval = with_code(&diagnostics, "schema/not-approved/non-interactive")[0].clone();

    let actions = fixture.request(
        "textDocument/codeAction",
        json!({
            "textDocument": { "uri": uri(&doc) },
            "range": approval["range"],
            "context": { "diagnostics": [approval] }
        }),
    );
    let actions = actions.result.expect("code actions");
    let persisted = actions
        .as_array()
        .unwrap()
        .iter()
        .find(|action| {
            action["command"]["arguments"][0]["decision"] == json!("allow")
                && action["command"]["arguments"][0]["kind"] == json!("file")
                && action["command"]["arguments"][0]["scope"] == json!("persisted")
        })
        .unwrap_or_else(|| panic!("a persisted file grant: {actions:#?}"))
        .clone();
    assert_eq!(persisted["kind"], json!("quickfix"));
    assert!(persisted.get("edit").is_none(), "a grant never edits the workspace");
    assert_eq!(persisted["command"]["command"], json!("dmls.grantSlotRead"));

    let response = fixture.request(
        "workspace/executeCommand",
        json!({ "command": "dmls.grantSlotRead", "arguments": persisted["command"]["arguments"] }),
    );
    assert!(response.error.is_none(), "{:?}", response.error);
    let saved = std::fs::read_to_string(&config).expect("the user configuration");
    assert!(saved.contains("~/os.yaml"), "the exact portable entry is saved: {saved}");
    assert_ne!(saved, NO_READS, "{saved}");

    assert!(fixture.wait_for_slot_prepared(), "the grant refreshes the document");
    fixture.flush_server();
    let diagnostics = fixture.wait_for_diagnostics(&uri(&doc));
    assert!(with_code(&diagnostics, "schema/not-approved/non-interactive").is_empty(), "{diagnostics:#?}");
    let message = invalid_os(&diagnostics).unwrap_or_else(|| panic!("BeOS is rejected: {diagnostics:#?}"));
    assert!(message.contains("Linux"), "{message}");
}

#[test]
fn a_once_grant_resolves_for_this_server_process_and_is_never_saved() {
    let workspace = LspWorkspace::new();
    let root = workspace_with_data(&workspace, &["Linux"]);
    let doc = root.join("doc.md");
    let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
    fixture.initialize(params(&root));
    let diagnostics = open_and_resolve(&mut fixture, &doc, SCHEMA_DOC);
    assert_eq!(with_code(&diagnostics, "schema/not-approved/non-interactive").len(), 1, "{diagnostics:#?}");

    let response = fixture.request(
        "workspace/executeCommand",
        json!({
            "command": "dmls.grantSlotRead",
            "arguments": [ {
                "decision": "allow",
                "kind": "file",
                "target": root.join("os.yaml").display().to_string(),
                "scope": "once"
            } ]
        }),
    );
    assert!(response.error.is_none(), "{:?}", response.error);
    assert!(fixture.wait_for_slot_prepared());
    fixture.flush_server();
    let diagnostics = fixture.wait_for_diagnostics(&uri(&doc));
    assert!(codes(&diagnostics).iter().all(|code| !crate::common::matches_event_prefix(code, "dm.schema.slot_")), "{diagnostics:#?}");
    assert_eq!(std::fs::read_to_string(user_config(&root)).unwrap(), NO_READS, "a once grant is kept in memory only");
}

#[test]
fn a_grant_command_with_an_invalid_target_is_refused_and_changes_nothing() {
    let workspace = LspWorkspace::new();
    let root = workspace_with_data(&workspace, &["Linux"]);
    let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
    fixture.initialize(params(&root));
    for argument in [
        json!({ "decision": "allow", "kind": "file", "target": "relative/os.yaml", "scope": "persisted" }),
        json!({ "decision": "maybe", "kind": "file", "target": root.join("os.yaml").display().to_string(), "scope": "once" }),
        json!({ "decision": "allow", "kind": "file", "target": root.join("os.yaml").display().to_string(), "scope": "forever" }),
        json!("allow file /x"),
    ] {
        let response = fixture.request("workspace/executeCommand", json!({ "command": "dmls.grantSlotRead", "arguments": [argument] }));
        assert!(response.error.is_some(), "refused: {argument}");
    }
    let response = fixture.request("workspace/executeCommand", json!({ "command": "dmls.noSuchCommand", "arguments": [] }));
    assert!(response.error.is_some());
    assert_eq!(std::fs::read_to_string(user_config(&root)).unwrap(), NO_READS);
}

#[test]
fn a_saved_change_to_the_data_file_refreshes_the_snapshot_through_its_watch() {
    let workspace = LspWorkspace::new();
    let root = workspace_with_data(&workspace, &["Linux"]);
    let data = root.join("os.yaml");
    allow_file_persisted(&root, &data);
    let doc = root.join("doc.md");
    let text = SCHEMA_DOC.replace("os: Linux", "os: Haiku");
    let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
    fixture.initialize(params(&root));
    open_and_resolve(&mut fixture, &doc, &text);

    // The server registered a watcher for the data file itself.
    let registration = fixture
        .buffered_server_requests()
        .iter()
        .rev()
        .find(|request| request.params["registrations"][0]["id"] == json!("dmls-schema-slot-watchers"))
        .unwrap_or_else(|| panic!("a slot watch registration"))
        .clone();
    let watchers = registration.params["registrations"][0]["registerOptions"]["watchers"].as_array().unwrap().clone();
    assert!(
        watchers.iter().any(|watcher| watcher["globPattern"]["pattern"] == json!("os.yaml")),
        "{watchers:#?}"
    );

    write_members(&data, &["Linux", "Haiku"]);
    watched_change(&fixture, &data, 2);
    assert!(fixture.wait_for_slot_prepared());
    fixture.flush_server();
    let diagnostics = fixture.wait_for_diagnostics(&uri(&doc));
    assert_eq!(invalid_os(&diagnostics), None, "{diagnostics:#?}");
}

#[test]
fn creating_a_missing_data_file_refreshes_the_snapshot() {
    let workspace = LspWorkspace::new();
    let root = biscuit_file::canonicalize_simplified(workspace.path()).unwrap();
    let data = root.join("os.yaml");
    allow_file_persisted(&root, &data);
    let doc = root.join("doc.md");
    let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
    fixture.initialize(params(&root));
    let diagnostics = open_and_resolve(&mut fixture, &doc, SCHEMA_DOC);
    let failures: Vec<&Value> = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic["severity"] == json!(1) && diagnostic["source"] == json!("darkmatter.schema"))
        .collect();
    assert!(!failures.is_empty(), "the missing file fails the slot: {diagnostics:#?}");

    write_members(&data, &["Linux"]);
    watched_change(&fixture, &data, 1);
    assert!(fixture.wait_for_slot_prepared(), "the created file refreshes the document");
    fixture.flush_server();
    let diagnostics = fixture.wait_for_diagnostics(&uri(&doc));
    assert!(
        diagnostics.iter().all(|diagnostic| diagnostic["source"] != json!("darkmatter.schema")),
        "{diagnostics:#?}"
    );
}

#[test]
fn while_a_refresh_is_held_the_last_good_snapshot_is_served_marked_stale() {
    let workspace = LspWorkspace::new();
    let root = workspace_with_data(&workspace, &["Linux"]);
    let data = root.join("os.yaml");
    allow_file_persisted(&root, &data);
    let doc = root.join("doc.md");
    let text = SCHEMA_DOC.replace("os: Linux", "os: Haiku");
    let mut fixture = LspFixture::start_with_slot_gate(&workspace, snapshot(&root));
    fixture.initialize(params(&root));
    open(&fixture, &doc, &text, 1);
    fixture.release_slot_job();
    assert!(fixture.wait_for_slot_prepared());
    fixture.flush_server();
    let first = fixture.wait_for_diagnostics(&uri(&doc));
    assert!(invalid_os(&first).is_some());
    assert!(with_code(&first, "dm.schema.slot_pending").is_empty(), "{first:#?}");
    let current = completion_items(&mut fixture, &doc, 3, 4);
    assert_eq!(labels(&current), ["Linux"], "{current:#?}");
    assert!(current.iter().all(|item| item.get("detail").is_none()), "control: current: {current:#?}");

    write_members(&data, &["Linux", "Haiku"]);
    watched_change(&fixture, &data, 2);
    fixture.wait_for_event(dmls::StartupEvent::SlotPreparing);
    fixture.barrier();
    let held = fixture.wait_for_diagnostics(&uri(&doc));
    assert!(invalid_os(&held).is_some(), "the last-good verdict is kept: {held:#?}");
    let pending = with_code(&held, "dm.schema.slot_pending");
    assert_eq!(pending.len(), 1, "marked stale, never current: {held:#?}");
    assert_eq!(pending[0]["severity"], json!(3));
    let hover = fixture.request(
        "textDocument/hover",
        json!({ "textDocument": { "uri": uri(&doc) }, "position": { "line": 3, "character": 1 } }),
    );
    let value = hover.result.expect("hover")["contents"]["value"].as_str().unwrap_or_default().to_string();
    assert!(value.contains("stale"), "{value}");
    let stale = completion_items(&mut fixture, &doc, 3, 4);
    assert!(
        !stale.is_empty() && stale.iter().all(|item| item["detail"].as_str().is_some_and(|detail| detail.contains(STALE_NOTE))),
        "R1-F5: every candidate says it is stale: {stale:#?}"
    );
    assert_eq!(without_detail(&stale), without_detail(&current), "labels, edits, and order are unchanged");

    fixture.release_slot_job();
    assert!(fixture.wait_for_slot_prepared());
    fixture.flush_server();
    let refreshed = fixture.wait_for_diagnostics(&uri(&doc));
    assert_eq!(invalid_os(&refreshed), None, "{refreshed:#?}");
    assert!(with_code(&refreshed, "dm.schema.slot_pending").is_empty(), "{refreshed:#?}");
    let refreshed = completion_items(&mut fixture, &doc, 3, 4);
    assert!(labels(&refreshed).contains(&"Haiku".to_string()), "{refreshed:#?}");
    assert!(refreshed.iter().all(|item| item.get("detail").is_none()), "control: current again: {refreshed:#?}");
}

/// The note a candidate served from a refreshing snapshot carries.
const STALE_NOTE: &str = "Schema slots stale";
/// The note a candidate offered before the template first resolves carries.
const PENDING_NOTE: &str = "Schema slots pending";

/// The completion items at `line`:`character` of `doc`, in response order.
fn completion_items(fixture: &mut LspFixture, doc: &Path, line: u32, character: u32) -> Vec<Value> {
    let response = fixture.request(
        "textDocument/completion",
        json!({ "textDocument": { "uri": uri(doc) }, "position": { "line": line, "character": character } }),
    );
    let result = response.result.expect("completion");
    result["items"].as_array().or_else(|| result.as_array()).cloned().unwrap_or_default()
}

fn labels(items: &[Value]) -> Vec<String> {
    items.iter().filter_map(|item| item["label"].as_str().map(str::to_string)).collect()
}

/// `items` with their `detail` removed, so a decorated list compares equal
/// to the undecorated one it came from.
fn without_detail(items: &[Value]) -> Vec<Value> {
    items
        .iter()
        .cloned()
        .map(|mut item| {
            item.as_object_mut().unwrap().remove("detail");
            item
        })
        .collect()
}

#[test]
fn a_held_slot_job_never_delays_a_completion_and_the_template_offers_its_literal_members() {
    let workspace = LspWorkspace::new();
    let root = workspace_with_data(&workspace, &["Linux"]);
    allow_file_persisted(&root, &root.join("os.yaml"));
    let doc = root.join("doc.md");
    let text = "---\n$schema:\n  os: enum(Haiku, {{ load_data(\"./os.yaml\", \"string[]\") }})\nos: \n---\n";
    let mut fixture = LspFixture::start_with_slot_gate(&workspace, snapshot(&root));
    fixture.initialize(params(&root));
    let before = darkmatter::work_counters::snapshot().get(darkmatter::work_counters::Work::SlotResolution);
    open(&fixture, &doc, text, 1);
    fixture.wait_for_event(dmls::StartupEvent::SlotPreparing);

    let completion = fixture.request(
        "textDocument/completion",
        json!({ "textDocument": { "uri": uri(&doc) }, "position": { "line": 3, "character": 4 } }),
    );
    let items = completion.result.expect("completion answered while the job is held");
    let labels: Vec<&str> = items["items"]
        .as_array()
        .or_else(|| items.as_array())
        .into_iter()
        .flatten()
        .filter_map(|item| item["label"].as_str())
        .collect();
    assert!(labels.contains(&"Haiku"), "the literal member: {labels:?}");
    assert!(!labels.contains(&"Linux"), "no slot member before the slot resolves: {labels:?}");
    let pending = fixture.wait_for_diagnostics(&uri(&doc));
    assert!(!with_code(&pending, "dm.schema.slot_pending").is_empty(), "{pending:#?}");
    assert_eq!(
        darkmatter::work_counters::snapshot().get(darkmatter::work_counters::Work::SlotResolution),
        before,
        "no request evaluated a slot"
    );

    fixture.release_slot_job();
    assert!(fixture.wait_for_slot_prepared());
    assert!(
        darkmatter::work_counters::snapshot().get(darkmatter::work_counters::Work::SlotResolution) > before,
        "control: the worker's evaluation is counted"
    );
    let completion = fixture.request(
        "textDocument/completion",
        json!({ "textDocument": { "uri": uri(&doc) }, "position": { "line": 3, "character": 4 } }),
    );
    let items = completion.result.expect("completion");
    let labels: Vec<&str> = items["items"]
        .as_array()
        .or_else(|| items.as_array())
        .into_iter()
        .flatten()
        .filter_map(|item| item["label"].as_str())
        .collect();
    assert!(labels.contains(&"Linux") && labels.contains(&"Haiku"), "{labels:?}");
}

#[test]
fn a_newer_edit_of_the_template_cancels_the_job_in_flight() {
    let workspace = LspWorkspace::new();
    let root = workspace_with_data(&workspace, &["Linux"]);
    std::fs::write(root.join("other.yaml"), "- Haiku\n").unwrap();
    permit(&root, &["./*.yaml"]);
    let doc = root.join("doc.md");
    let mut fixture = LspFixture::start_with_slot_gate(&workspace, snapshot(&root));
    fixture.initialize(params(&root));
    open(&fixture, &doc, SCHEMA_DOC, 1);
    fixture.wait_for_event(dmls::StartupEvent::SlotPreparing);

    change(&fixture, &doc, &SCHEMA_DOC.replace("./os.yaml", "./other.yaml"), 2);
    fixture.barrier();
    fixture.release_slot_job();
    assert!(!fixture.wait_for_slot_prepared(), "the superseded job is not installed");
    fixture.release_slot_job();
    assert!(fixture.wait_for_slot_prepared(), "the newer job is");
    fixture.flush_server();
    let diagnostics = fixture.wait_for_diagnostics(&uri(&doc));
    let message = invalid_os(&diagnostics).unwrap_or_else(|| panic!("Linux is not in other.yaml: {diagnostics:#?}"));
    assert!(message.contains("Haiku"), "{message}");
}

/// The repository's `permissions` count only as committed (the commit
/// rule): a working-copy widening admits nothing until it is committed, and
/// the commit's index event refreshes the document through its watch.
#[test]
fn committing_a_repository_permission_refreshes_the_document_through_the_index_watch() {
    let workspace = LspWorkspace::new();
    let root = workspace_with_data(&workspace, &["Linux"]);
    std::fs::write(root.join("doc.md"), SCHEMA_DOC).unwrap();
    std::fs::write(root.join(".darkmatter.yaml"), NO_READS).unwrap();
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["add", "-A"]);
    git(&root, &["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "commit", "-q", "-m", "fixture"]);
    std::fs::write(root.join(".darkmatter.yaml"), "permissions:\n    file-read:\n        - \"&os.yaml\"\n").unwrap();
    let doc = root.join("doc.md");
    let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
    fixture.initialize(params(&root));
    let diagnostics = open_and_resolve(&mut fixture, &doc, SCHEMA_DOC);
    assert_eq!(
        with_code(&diagnostics, "schema/not-approved/non-interactive").len(),
        1,
        "an uncommitted widening admits nothing: {diagnostics:#?}"
    );
    let registration = fixture
        .buffered_server_requests()
        .iter()
        .rev()
        .find(|request| request.params["registrations"][0]["id"] == json!("dmls-schema-slot-watchers"))
        .expect("a slot watch registration")
        .clone();
    let patterns: Vec<&str> = registration.params["registrations"][0]["registerOptions"]["watchers"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|watcher| watcher["globPattern"]["pattern"].as_str())
        .collect();
    assert!(patterns.contains(&"index") && patterns.contains(&"HEAD"), "{patterns:?}");

    git(&root, &["add", ".darkmatter.yaml"]);
    git(&root, &["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "commit", "-q", "-m", "widen"]);
    watched_change(&fixture, &root.join(".git").join("index"), 2);
    assert!(fixture.wait_for_slot_prepared(), "the index event refreshes the document");
    fixture.flush_server();
    let diagnostics = fixture.wait_for_diagnostics(&uri(&doc));
    assert!(
        codes(&diagnostics).iter().all(|code| !crate::common::matches_event_prefix(code, "dm.schema.slot_")),
        "the committed widening admits the file: {diagnostics:#?}"
    );
}

fn git(root: &Path, args: &[&str]) {
    let status = std::process::Command::new("git")
        .args(args)
        .current_dir(root)
        .env("GIT_CONFIG_GLOBAL", if cfg!(windows) { "NUL" } else { "/dev/null" })
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .status()
        .expect("git runs");
    assert!(status.success(), "git {args:?}");
}

#[test]
fn a_slot_syntax_error_is_reported_passively_without_a_slot_job() {
    let workspace = LspWorkspace::new();
    let root = workspace_with_data(&workspace, &["Linux"]);
    let doc = root.join("doc.md");
    let text = SCHEMA_DOC.replace("load_data(\"./os.yaml\", \"string[]\")", "load_data(\"./os.yaml\",");
    let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
    fixture.initialize(params(&root));
    open(&fixture, &doc, &text, 1);
    fixture.flush_server();
    let diagnostics = fixture.wait_for_diagnostics(&uri(&doc));
    let errors: Vec<&Value> = diagnostics.iter().filter(|diagnostic| diagnostic["severity"] == json!(1)).collect();
    assert_eq!(errors.len(), 1, "{diagnostics:#?}");
    assert!(errors[0]["message"].as_str().unwrap().contains("slot"), "{:#?}", errors[0]);
    assert_eq!(errors[0]["range"]["start"]["line"], json!(2), "at the definition: {:#?}", errors[0]);
    assert!(invalid_os(&diagnostics).is_none(), "nothing is validated against a broken schema");
}

/// A client without file watchers gets the save-driven fallback: a save
/// re-`stat`s every path the installed resolution read.
#[test]
fn without_watchers_a_save_re_checks_the_slot_inputs_by_stat() {
    let workspace = LspWorkspace::new();
    let root = workspace_with_data(&workspace, &["Linux"]);
    let data = root.join("os.yaml");
    allow_file_persisted(&root, &data);
    let doc = root.join("doc.md");
    let text = SCHEMA_DOC.replace("os: Linux", "os: Haiku");
    let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
    let root_uri = url::Url::from_directory_path(&root).unwrap();
    fixture.initialize(json!({
        "processId": null,
        "capabilities": { "general": { "positionEncodings": ["utf-8"] } },
        "workspaceFolders": [ { "uri": root_uri.as_str(), "name": "slots" } ]
    }));
    let diagnostics = open_and_resolve(&mut fixture, &doc, &text);
    assert!(invalid_os(&diagnostics).is_some());

    write_members(&data, &["Linux", "Haiku"]);
    fixture.notify("textDocument/didSave", json!({ "textDocument": { "uri": uri(&doc) } }));
    assert!(fixture.wait_for_slot_prepared(), "the save re-check refreshes the document");
    fixture.flush_server();
    let diagnostics = fixture.wait_for_diagnostics(&uri(&doc));
    assert_eq!(invalid_os(&diagnostics), None, "{diagnostics:#?}");
}

/// A workspace (a repository with no commit, whose working-copy and user
/// `permissions` admit no read) whose `a.trigger.yaml` selects `topic:
/// sandbox` and declares `os` as an enum read from `data/os.yaml`; returns
/// the canonical root.
fn trigger_slot_workspace(workspace: &LspWorkspace) -> PathBuf {
    let root = biscuit_file::canonicalize_simplified(workspace.path()).unwrap();
    std::fs::create_dir_all(root.join(".git/objects")).unwrap();
    std::fs::create_dir_all(root.join(".git/refs/heads")).unwrap();
    std::fs::write(root.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    std::fs::write(root.join(".git/config"), "[core]\n\trepositoryformatversion = 0\n\tbare = false\n").unwrap();
    std::fs::create_dir_all(root.join("schemas")).unwrap();
    std::fs::write(
        root.join("schemas/a.trigger.yaml"),
        "kind: schema-trigger\nmatch:\n  topic: literal(sandbox; required)\n$schema:\n    os: enum({{ load_data(\"../data/os.yaml\", \"string[]\") }}; required)\n",
    )
    .unwrap();
    std::fs::create_dir_all(root.join("data")).unwrap();
    write_members(&root.join("data/os.yaml"), &["macOS", "Linux"]);
    std::fs::create_dir_all(root.join("docs")).unwrap();
    std::fs::write(root.join(".darkmatter.yaml"), NO_READS).unwrap();
    write_user_config(&root, NO_READS);
    root
}

/// A trigger slot under a property the document redeclares is discarded:
/// the editor never schedules a slot job for it or reports it.
#[test]
fn a_trigger_slot_the_document_redeclares_is_never_pending_or_reported() {
    let workspace = LspWorkspace::new();
    let root = trigger_slot_workspace(&workspace);
    let doc = root.join("docs/doc.md");
    let text = "---\n$schema:\n    os: string\ntopic: sandbox\nos: Windows\n---\n\n# Doc\n";
    let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
    fixture.initialize(params(&root));

    open(&fixture, &doc, text, 1);
    fixture.flush_server();
    let diagnostics = fixture.wait_for_diagnostics(&uri(&doc));
    assert!(codes(&diagnostics).iter().all(|code| !crate::common::matches_event_prefix(code, "dm.schema.")), "{diagnostics:#?}");
}

/// The control: with nothing replacing `os`, the trigger's unapproved read
/// is reported at its slot.
#[test]
fn a_selected_trigger_slot_with_no_override_reports_its_unapproved_read() {
    let workspace = LspWorkspace::new();
    let root = trigger_slot_workspace(&workspace);
    let doc = root.join("docs/doc.md");
    let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
    fixture.initialize(params(&root));

    let diagnostics = open_and_resolve(&mut fixture, &doc, "---\ntopic: sandbox\nos: Windows\n---\n\n# Doc\n");
    assert_eq!(with_code(&diagnostics, "schema/not-approved/non-interactive").len(), 1, "{diagnostics:#?}");
}

// ── Compatibility hover over a resolved template ─────────────────────────────
//
// Ordinary preparation stores a named object even when it is used once;
// hover presents the single use inline, as written, also when the schema
// holding it is a template the slot worker resolved and a request serves
// from its pins.

/// `box`, an object used at one authored site.
const BOX_FIELDS: &str = "{ width: number -> The box width, depth: number }";

/// The hover of the single-use `solo` object, as it showed before every
/// named object was stored.
const INLINE_SOLO: &str = "**`solo`**\n\nType: **object**";

/// The hover inside the first `needle` in `text`, opened as `doc`.
fn hover_text_at(fixture: &mut LspFixture, doc: &Path, text: &str, needle: &str) -> String {
    let found = text.find(needle).unwrap_or_else(|| panic!("`{needle}` in {text:?}"));
    // A leading newline only anchors the needle at a line start.
    let offset = found + usize::from(needle.starts_with('\n'));
    let line = text[..offset].matches('\n').count();
    let character = offset - text[..offset].rfind('\n').map_or(0, |newline| newline + 1);
    let hover = fixture.request(
        "textDocument/hover",
        json!({ "textDocument": { "uri": uri(doc) }, "position": { "line": line, "character": character + 1 } }),
    );
    hover.result.expect("hover")["contents"]["value"].as_str().unwrap_or_default().to_string()
}

/// A document whose own `$schema` holds a `load_data` slot and imports the
/// single-use `box`: once the slot resolves, `solo` hovers inline while the
/// value is still judged.
#[test]
fn a_resolved_local_slot_keeps_the_single_use_object_inline_on_hover() {
    let workspace = LspWorkspace::new();
    let root = workspace_with_data(&workspace, &["Linux", "macOS"]);
    allow_file_persisted(&root, &root.join("os.yaml"));
    std::fs::write(root.join("types.yaml"), format!("kind: schema\ntypes:\n  box: \"{BOX_FIELDS}\"\n")).unwrap();
    let doc = root.join("doc.md");
    let text = "---\n$schema:\n  os: enum({{ load_data(\"./os.yaml\", \"string[]\") }})\n  solo: \"box@./types.yaml\"\nos: Linux\nsolo:\n  width: 1\n---\n\n# Doc\n";
    let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
    fixture.initialize(params(&root));

    let diagnostics = open_and_resolve(&mut fixture, &doc, text);
    assert!(codes(&diagnostics).iter().all(|code| !crate::common::matches_event_prefix(code, "dm.schema.")), "{diagnostics:#?}");
    assert_eq!(hover_text_at(&mut fixture, &doc, text, "\nsolo:"), INLINE_SOLO);
    assert!(hover_text_at(&mut fixture, &doc, text, "width:").ends_with("The box width"));

    change(&fixture, &doc, &text.replace("width: 1", "width: wide"), 2);
    fixture.flush_server();
    let diagnostics = fixture.wait_for_diagnostics(&uri(&doc));
    assert!(
        diagnostics.iter().any(|diagnostic| diagnostic["data"]["instance_path"] == json!("/solo/width")),
        "the ordinary view still judges the value: {diagnostics:#?}"
    );
}

/// A selected trigger's template contributes the single-use `box`: the
/// inline presentation survives the request's replay of the worker's pins.
#[test]
fn a_selected_trigger_slots_single_use_object_hovers_inline_from_the_pins() {
    let workspace = LspWorkspace::new();
    let root = trigger_slot_workspace(&workspace);
    std::fs::write(
        root.join("schemas/a.trigger.yaml"),
        format!(
            "kind: schema-trigger\nmatch:\n  topic: literal(sandbox; required)\ntypes:\n  box: \"{BOX_FIELDS}\"\n$schema:\n    os: enum({{{{ load_data(\"../data/os.yaml\", \"string[]\") }}}}; required)\n    solo: box\n"
        ),
    )
    .unwrap();
    permit(&root, &["&data/os.yaml"]);
    let doc = root.join("docs/doc.md");
    let text = "---\ntopic: sandbox\nos: Linux\nsolo:\n  width: 1\n---\n\n# Doc\n";
    let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
    fixture.initialize(params(&root));

    let diagnostics = open_and_resolve(&mut fixture, &doc, text);
    assert!(codes(&diagnostics).iter().all(|code| !crate::common::matches_event_prefix(code, "dm.schema.")), "{diagnostics:#?}");
    assert_eq!(hover_text_at(&mut fixture, &doc, text, "\nsolo:"), INLINE_SOLO);
}

// ── Compatibility hover of a template type's returned import ─────────────────
//
// R2-F1: a template whose slot returns a type that imports a file. The
// projection replays the worker's pinned resolution with the reads its host
// approved, from the texts read then, so the single use still hovers inline.

/// A document whose inline `$schema` types `solo` with a template returning
/// the import.
const RETURNED_IMPORT_DOC: &str =
    "---\n$schema:\n  solo: \"{{ 'box@./types.yaml' }}\"\nsolo:\n  width: 1\n---\n\n# Doc\n";

/// R2-F1.1: the inline template's returned import is judged and hovers
/// inline.
#[test]
fn an_inline_template_returning_an_import_hovers_the_single_use_inline() {
    let workspace = LspWorkspace::new();
    let root = workspace_with_data(&workspace, &[]);
    allow_file_persisted(&root, &root.join("types.yaml"));
    std::fs::write(root.join("types.yaml"), format!("kind: schema\ntypes:\n  box: \"{BOX_FIELDS}\"\n")).unwrap();
    let doc = root.join("doc.md");
    let text = RETURNED_IMPORT_DOC;
    let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
    fixture.initialize(params(&root));

    let diagnostics = open_and_resolve(&mut fixture, &doc, text);
    assert!(codes(&diagnostics).iter().all(|code| !crate::common::matches_event_prefix(code, "dm.schema.")), "{diagnostics:#?}");
    assert_eq!(hover_text_at(&mut fixture, &doc, text, "\nsolo:"), INLINE_SOLO);
    assert!(hover_text_at(&mut fixture, &doc, text, "width:").ends_with("The box width"));
}

/// R2-F1.2: the same template in a referenced schema file.
#[test]
fn a_referenced_schema_files_template_returning_an_import_hovers_inline() {
    let workspace = LspWorkspace::new();
    let root = workspace_with_data(&workspace, &[]);
    allow_file_persisted(&root, &root.join("types.yaml"));
    std::fs::write(root.join("types.yaml"), format!("kind: schema\ntypes:\n  box: \"{BOX_FIELDS}\"\n")).unwrap();
    std::fs::write(root.join("local.yaml"), "$schema:\n  solo: \"{{ 'box@./types.yaml' }}\"\n").unwrap();
    let doc = root.join("doc.md");
    let text = "---\n$schema: ./local.yaml\nsolo:\n  width: 1\n---\n\n# Doc\n";
    let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
    fixture.initialize(params(&root));

    let diagnostics = open_and_resolve(&mut fixture, &doc, text);
    assert!(codes(&diagnostics).iter().all(|code| !crate::common::matches_event_prefix(code, "dm.schema.")), "{diagnostics:#?}");
    assert_eq!(hover_text_at(&mut fixture, &doc, text, "\nsolo:"), INLINE_SOLO);
}

/// R2-F1.3: a selected workspace trigger whose template returns its sibling
/// library's type.
#[test]
fn a_selected_triggers_template_returning_a_sibling_import_hovers_inline() {
    let workspace = LspWorkspace::new();
    let root = trigger_slot_workspace(&workspace);
    std::fs::write(root.join("schemas/library.yaml"), format!("kind: schema\ntypes:\n  box: \"{BOX_FIELDS}\"\n")).unwrap();
    std::fs::write(
        root.join("schemas/a.trigger.yaml"),
        "kind: schema-trigger\nmatch:\n  topic: literal(sandbox; required)\n$schema:\n    solo: \"{{ 'box@./library.yaml' }}\"\n",
    )
    .unwrap();
    permit(&root, &["&schemas/library.yaml"]);
    let doc = root.join("docs/doc.md");
    let text = "---\ntopic: sandbox\nsolo:\n  width: 1\n---\n\n# Doc\n";
    let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
    fixture.initialize(params(&root));

    let diagnostics = open_and_resolve(&mut fixture, &doc, text);
    assert!(codes(&diagnostics).iter().all(|code| !crate::common::matches_event_prefix(code, "dm.schema.")), "{diagnostics:#?}");
    assert_eq!(hover_text_at(&mut fixture, &doc, text, "\nsolo:"), INLINE_SOLO);
}

/// A workspace whose home registers the `acme` release with its widget
/// trigger typing `widget` by a template returning `reference`, every read
/// of `.acme/schemas/` granted, and an unlisted `schemas/stray.yaml` (a
/// string `size`) on the disk beside the listed library; returns the root.
fn installed_template_workspace(workspace: &LspWorkspace, reference: &str) -> PathBuf {
    use crate::host_fixtures::Bundle;

    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let root = biscuit_file::canonicalize_simplified(workspace.path()).unwrap();
    crate::registered_host_views::repository(&root, &[]);
    let trigger =
        format!("kind: schema-trigger\nmatch:\n    widget: object(required)\n$schema:\n    widget: \"{{{{ '{reference}' }}}}\"\n");
    Bundle::acme().with_file("schemas/widget.yaml", &trigger).write_to(&root.join("home/.acme"));
    std::fs::write(
        root.join("home/.acme/schemas/stray.yaml"),
        "kind: schema\ntypes:\n    widget:\n        size: \"string -> The stray size.\"\n",
    )
    .unwrap();
    write_user_config(
        &root,
        "register:\n  - ./.acme/darkmatter-host.yaml\npermissions:\n    file-read:\n        - \"~/.acme/schemas/**\"\n",
    );
    root
}

/// R2-F1.4: an installed host's trigger returns `widget@./library.yaml`
/// from its verified release. The hover is inline and describes the
/// verified member.
#[test]
fn an_installed_hosts_template_returning_a_member_import_hovers_inline_from_the_release() {
    let workspace = LspWorkspace::new();
    let root = installed_template_workspace(&workspace, "widget@./library.yaml");
    let doc = root.join("notes/widget.md");
    let text = "---\nwidget:\n  size: 1\n---\n\nBody\n";
    let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
    fixture.initialize(params(&root));

    let diagnostics = open_and_resolve(&mut fixture, &doc, text);
    assert!(diagnostics.is_empty(), "{diagnostics:#?}");
    let widget = hover_text_at(&mut fixture, &doc, text, "\nwidget:");
    assert!(widget.starts_with("**`widget`**\n\nType: **object**"), "{widget}");
    let size = hover_text_at(&mut fixture, &doc, text, "size:");
    assert!(size.contains("Type: **number**") && size.contains("The widget's size."), "{size}");
}

/// R2-F1.7 through presentation: a template returning the unlisted file
/// beside the release is refused at its slot, and hover never describes
/// the unlisted file's bytes.
#[test]
fn an_installed_hosts_template_returning_an_unlisted_file_is_refused_and_never_hovered() {
    let workspace = LspWorkspace::new();
    let root = installed_template_workspace(&workspace, "widget@./stray.yaml");
    let doc = root.join("notes/widget.md");
    let text = "---\nwidget:\n  size: three\n---\n\nBody\n";
    let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
    fixture.initialize(params(&root));

    let diagnostics = open_and_resolve(&mut fixture, &doc, text);
    let trigger = uri(&root.join("home/.acme/schemas/widget.yaml"));
    assert!(
        diagnostics.iter().any(|diagnostic| diagnostic["relatedInformation"][0]["location"]["uri"] == json!(trigger)),
        "the refusal is reported at the slot: {diagnostics:#?}"
    );
    let size = hover_text_at(&mut fixture, &doc, text, "size:");
    assert!(!size.contains("The stray size."), "{size}");
    let widget = hover_text_at(&mut fixture, &doc, text, "\nwidget:");
    assert!(!widget.contains("string"), "{widget}");
}

/// R2-F1.5: a returned scalar import beside a property that imports the
/// single-use `box` directly from the same library: the scalar resolves
/// and `solo` still hovers inline.
#[test]
fn a_returned_scalar_import_leaves_a_direct_single_use_import_inline() {
    let workspace = LspWorkspace::new();
    let root = workspace_with_data(&workspace, &[]);
    allow_file_persisted(&root, &root.join("types.yaml"));
    std::fs::write(
        root.join("types.yaml"),
        format!("kind: schema\ntypes:\n  box: \"{BOX_FIELDS}\"\n  Status: enum(on, off)\n"),
    )
    .unwrap();
    let doc = root.join("doc.md");
    let text = "---\n$schema:\n  status: \"{{ 'Status@./types.yaml' }}\"\n  solo: \"box@./types.yaml\"\nstatus: on\nsolo:\n  width: 1\n---\n\n# Doc\n";
    let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
    fixture.initialize(params(&root));

    let diagnostics = open_and_resolve(&mut fixture, &doc, text);
    assert!(codes(&diagnostics).iter().all(|code| !crate::common::matches_event_prefix(code, "dm.schema.")), "{diagnostics:#?}");
    assert_eq!(hover_text_at(&mut fixture, &doc, text, "\nsolo:"), INLINE_SOLO);

    let wrong = text.replace("status: on", "status: dim");
    change(&fixture, &doc, &wrong, 2);
    fixture.flush_server();
    let diagnostics = fixture.wait_for_diagnostics(&uri(&doc));
    assert!(
        diagnostics.iter().any(|diagnostic| diagnostic["data"]["instance_path"] == json!("/status")),
        "the returned scalar import is judged: {diagnostics:#?}"
    );
}

/// The parity control: the returned import is opened once for both views
/// (a save armed for its second open never happens), and a later save of
/// it advances diagnostics and hover together, the single use still
/// inline.
#[test]
fn a_save_of_a_returned_import_advances_both_views() {
    use crate::generation_reads::{BOX_SAVED, BOX_TYPES, NUMBER_HOVER, SAVED_HOVER, disarm, instance_paths, save_at_open};

    let workspace = LspWorkspace::new();
    let root = workspace_with_data(&workspace, &[]);
    allow_file_persisted(&root, &root.join("types.yaml"));
    let types = root.join("types.yaml");
    std::fs::write(&types, BOX_TYPES).unwrap();
    let doc = root.join("doc.md");
    let text = RETURNED_IMPORT_DOC;
    let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
    let mut params = params(&root);
    params["capabilities"]["workspace"]["didChangeWatchedFiles"] = json!({ "dynamicRegistration": true });
    fixture.initialize(params);
    save_at_open(&types, 2, BOX_SAVED);
    let diagnostics = open_and_resolve(&mut fixture, &doc, text);
    assert!(codes(&diagnostics).iter().all(|code| !crate::common::matches_event_prefix(code, "dm.schema.")), "{diagnostics:#?}");
    assert_eq!(hover_text_at(&mut fixture, &doc, text, "\nsolo:"), INLINE_SOLO);
    assert_eq!(hover_text_at(&mut fixture, &doc, text, "width:"), NUMBER_HOVER);
    assert!(disarm(), "no second open of the returned import");

    std::fs::write(&types, BOX_SAVED).unwrap();
    watched_change(&fixture, &types, 2);
    let mut diagnostics = fixture.wait_for_diagnostics(&uri(&doc));
    if !with_code(&diagnostics, "dm.schema.slot_pending").is_empty() {
        assert!(fixture.wait_for_slot_prepared(), "the changed import is resolved again");
        fixture.flush_server();
        diagnostics = fixture.wait_for_diagnostics(&uri(&doc));
    }
    assert!(instance_paths(&diagnostics).contains(&"/solo/width"), "{diagnostics:#?}");
    assert_eq!(hover_text_at(&mut fixture, &doc, text, "\nsolo:"), INLINE_SOLO);
    assert_eq!(hover_text_at(&mut fixture, &doc, text, "width:"), SAVED_HOVER);
}

/// Opens `doc` (`text`), whose template returns a recursive import that
/// selects `nested`. The moment the worker first opens `nested`, a closer
/// match holding [`BOX_SAVED`] appears at `closer`: diagnostics and hover,
/// whose replay of the worker's pins follows, still describe `nested`, and
/// so do both views prepared again from the pins after an edit.
///
/// [`BOX_SAVED`]: crate::generation_reads::BOX_SAVED
fn assert_pinned_selection_survives_a_closer_match(
    workspace: &LspWorkspace,
    root: &Path,
    doc: &Path,
    text: &str,
    (nested, closer): (&Path, &Path),
) {
    use crate::generation_reads::{BOX_SAVED, BOX_TYPES, NUMBER_HOVER, create_at_open, disarm};

    std::fs::create_dir_all(nested.parent().expect("a folder")).unwrap();
    std::fs::write(nested, BOX_TYPES).unwrap();
    let mut fixture = LspFixture::start_with_snapshot(workspace, snapshot(root));
    fixture.initialize(params(root));
    create_at_open(nested, 1, closer, BOX_SAVED);
    let diagnostics = open_and_resolve(&mut fixture, doc, text);
    assert!(!disarm() && closer.is_file(), "the closer match appeared while the worker resolved");
    assert!(codes(&diagnostics).iter().all(|code| !crate::common::matches_event_prefix(code, "dm.schema.")), "{diagnostics:#?}");
    assert_eq!(hover_text_at(&mut fixture, doc, text, "\nsolo:"), INLINE_SOLO, "the replay keeps the compatibility view");
    assert_eq!(hover_text_at(&mut fixture, doc, text, "width:"), NUMBER_HOVER, "the worker's selected file");

    let edited = text.replace("width: 1", "width: 2");
    change(&fixture, doc, &edited, 2);
    fixture.flush_server();
    let diagnostics = fixture.wait_for_diagnostics(&uri(doc));
    assert!(codes(&diagnostics).iter().all(|code| !crate::common::matches_event_prefix(code, "dm.schema.")), "{diagnostics:#?}");
    assert_eq!(hover_text_at(&mut fixture, doc, &edited, "\nsolo:"), INLINE_SOLO);
    assert_eq!(hover_text_at(&mut fixture, doc, &edited, "width:"), NUMBER_HOVER);
}

/// R3-F1.5: an inline template returning a recursive import. A closer
/// match created after the worker's result never reaches the replay that
/// hover presents.
#[test]
fn an_inline_templates_recursive_import_replays_its_recorded_selection() {
    let workspace = LspWorkspace::new();
    let root = workspace_with_data(&workspace, &[]);
    // The recursive search probes the document's own folder first.
    permit(&root, &["../*", "./**"]);
    let text = "---\n$schema:\n  solo: \"{{ 'box@%types.yaml' }}\"\nsolo:\n  width: 1\n---\n\n# Doc\n";
    let found = (root.join("lib/types.yaml"), root.join("types.yaml"));
    assert_pinned_selection_survives_a_closer_match(&workspace, &root, &root.join("doc.md"), text, (&found.0, &found.1));
}

/// R3-F1.5: the same template in a referenced schema file.
#[test]
fn a_referenced_templates_recursive_import_replays_its_recorded_selection() {
    let workspace = LspWorkspace::new();
    let root = workspace_with_data(&workspace, &[]);
    std::fs::write(root.join("local.yaml"), "$schema:\n  solo: \"{{ 'box@%types.yaml' }}\"\n").unwrap();
    // The recursive search probes the schema file's own folder first.
    permit(&root, &["../*", "./**"]);
    let text = "---\n$schema: ./local.yaml\nsolo:\n  width: 1\n---\n\n# Doc\n";
    let found = (root.join("lib/types.yaml"), root.join("types.yaml"));
    assert_pinned_selection_survives_a_closer_match(&workspace, &root, &root.join("doc.md"), text, (&found.0, &found.1));
}

/// R3-F1.5: a selected workspace trigger whose template returns a
/// recursive import, found below its schema root.
#[test]
fn a_selected_triggers_recursive_import_replays_its_recorded_selection() {
    let workspace = LspWorkspace::new();
    let root = trigger_slot_workspace(&workspace);
    std::fs::write(
        root.join("schemas/a.trigger.yaml"),
        "kind: schema-trigger\nmatch:\n  topic: literal(sandbox; required)\n$schema:\n    solo: \"{{ 'box@%types.yaml' }}\"\n",
    )
    .unwrap();
    // The recursive search probes the repository root, which no `&`
    // pattern names (the fixture's home is `<root>/home`), then the folders
    // below it.
    permit(&root, &["~/../../*", "&*", "&**"]);
    let text = "---\ntopic: sandbox\nsolo:\n  width: 1\n---\n\n# Doc\n";
    let found = (root.join("schemas/lib/types.yaml"), root.join("schemas/types.yaml"));
    assert_pinned_selection_survives_a_closer_match(&workspace, &root, &root.join("docs/doc.md"), text, (&found.0, &found.1));
}

/// A template returning a recursive import is resolved again once a nearer
/// match, or only its folder, is reported. The process-wide resolution
/// cache, which the first result entered, never serves the old match.
fn a_templates_search_is_made_again(report: &str) {
    use crate::generation_reads::{BOX_SAVED, BOX_TYPES, NUMBER_HOVER, SAVED_HOVER};

    let workspace = LspWorkspace::new();
    let root = workspace_with_data(&workspace, &[]);
    permit(&root, &["../*", "./**"]);
    std::fs::create_dir_all(root.join("lib/deep")).unwrap();
    std::fs::write(root.join("lib/deep/types.yaml"), BOX_TYPES).unwrap();
    let doc = root.join("doc.md");
    let text = "---\n$schema:\n  solo: \"{{ 'box@%types.yaml' }}\"\nsolo:\n  width: 1\n---\n\n# Doc\n";
    let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
    fixture.initialize(params(&root));
    let diagnostics = open_and_resolve(&mut fixture, &doc, text);
    assert!(diagnostics.is_empty(), "{diagnostics:#?}");
    assert_eq!(hover_text_at(&mut fixture, &doc, text, "width:"), NUMBER_HOVER);

    std::fs::write(root.join("lib/types.yaml"), BOX_SAVED).unwrap();
    watched_change(&fixture, &root.join(report), 2);
    assert!(fixture.wait_for_slot_prepared(), "the template is resolved again");
    fixture.flush_server();
    assert_eq!(hover_text_at(&mut fixture, &doc, text, "width:"), SAVED_HOVER, "the nearer file");
}

#[test]
fn a_reported_nearer_file_moves_a_templates_recursive_import() {
    a_templates_search_is_made_again("lib/types.yaml");
}

#[test]
fn a_reported_folder_moves_a_templates_recursive_import() {
    a_templates_search_is_made_again("lib");
}

/// The LSP range (UTF-8 positions, which the fixture negotiates) of the
/// `nth` `{{ … }}` in `text`.
fn slot_range(text: &str, nth: usize) -> Value {
    let start = text.match_indices("{{").nth(nth).expect("a slot").0;
    let end = start + text[start..].find("}}").expect("a closed slot") + 2;
    let position = |offset: usize| {
        let before = &text[..offset];
        let line_start = before.rfind('\n').map_or(0, |at| at + 1);
        json!({ "line": before.matches('\n').count(), "character": offset - line_start })
    };
    json!({ "start": position(start), "end": position(end) })
}

/// R1-F3.9: an inline slot's record is ranged at the span the library
/// proved for it, the same one `md compose` reports. A double-quoted
/// carrier's escapes keep its authored text from equaling the expression,
/// and a second slot with the same expression is a different slot; each is
/// ranged at its own bytes.
#[test]
fn an_inline_slot_is_ranged_at_its_own_authored_bytes_through_a_quoted_carrier() {
    let workspace = LspWorkspace::new();
    let root = workspace_with_data(&workspace, &["Linux"]);
    let doc = root.join("doc.md");
    let text = "---\n$schema:\n  os: \"enum({{ load_data(\\\"./os.yaml\\\", \\\"string[]\\\") }})\"\n  arch: enum({{ load_data(\"./os.yaml\", \"string[]\") }})\nos: Linux\n---\n\n# Doc\n";
    let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
    fixture.initialize(params(&root));

    let diagnostics = open_and_resolve(&mut fixture, &doc, text);
    let mut ranges: Vec<Value> =
        with_code(&diagnostics, "schema/not-approved/non-interactive").iter().map(|diagnostic| diagnostic["range"].clone()).collect();
    ranges.sort_by_key(|range| range["start"]["line"].as_u64());
    assert_eq!(ranges, vec![slot_range(text, 0), slot_range(text, 1)], "{diagnostics:#?}");
}

/// R1-F3.23: the unsaved buffer is the text positions are proven in. An
/// edit above the `$schema` moves the published range with it once the
/// edited buffer resolves, and a record of the earlier revision is never
/// placed at bytes it no longer names.
#[test]
fn an_unsaved_edit_above_the_schema_moves_the_slot_range() {
    let workspace = LspWorkspace::new();
    let root = workspace_with_data(&workspace, &["Linux"]);
    let doc = root.join("doc.md");
    let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
    fixture.initialize(params(&root));
    let diagnostics = open_and_resolve(&mut fixture, &doc, SCHEMA_DOC);
    let approval = with_code(&diagnostics, "schema/not-approved/non-interactive");
    assert_eq!(approval.iter().map(|diagnostic| diagnostic["range"].clone()).collect::<Vec<_>>(), vec![slot_range(SCHEMA_DOC, 0)]);

    let edited = SCHEMA_DOC.replacen("---\n", "---\ntitle: Moved\nsummary: down\n", 1);
    change(&fixture, &doc, &edited, 2);
    assert!(fixture.wait_for_slot_prepared(), "the edited buffer resolves");
    fixture.flush_server();
    let diagnostics = fixture.wait_for_diagnostics(&uri(&doc));
    let approval = with_code(&diagnostics, "schema/not-approved/non-interactive");
    assert_eq!(approval.iter().map(|diagnostic| diagnostic["range"].clone()).collect::<Vec<_>>(), vec![slot_range(&edited, 0)], "{diagnostics:#?}");
}

/// R1-F3.27: a trigger slot is ranged at the document's frontmatter, and
/// its related information points at the slot in the trigger file.
#[test]
fn a_trigger_slot_points_at_its_position_in_the_trigger_file() {
    let workspace = LspWorkspace::new();
    let root = trigger_slot_workspace(&workspace);
    let doc = root.join("docs/doc.md");
    let trigger = std::fs::read_to_string(root.join("schemas/a.trigger.yaml")).unwrap();
    let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
    fixture.initialize(params(&root));

    let diagnostics = open_and_resolve(&mut fixture, &doc, "---\ntopic: sandbox\nos: Windows\n---\n\n# Doc\n");
    let approval = with_code(&diagnostics, "schema/not-approved/non-interactive");
    assert_eq!(approval.len(), 1, "{diagnostics:#?}");
    let related = &approval[0]["relatedInformation"][0]["location"];
    assert_eq!(related["uri"], json!(uri(&root.join("schemas/a.trigger.yaml"))), "{:#?}", approval[0]);
    assert_eq!(related["range"]["start"], slot_range(&trigger, 0)["start"], "{:#?}", approval[0]);
}

/// A trigger slot written after `🧪 café` on its line: the related
/// information's character is counted in the client's negotiated encoding.
#[test]
fn a_trigger_slot_after_non_ascii_text_is_pointed_at_in_the_clients_encoding() {
    let trigger = "kind: schema-trigger\nmatch:\n  topic: literal(sandbox; required)\n$schema: {note: 'string -> 🧪 café', os: 'enum({{ load_data(\"../data/os.yaml\", \"string[]\") }}; required)'}\n";
    let before = &trigger[..trigger.find("{{").unwrap()];
    let prefix = &before[before.rfind('\n').unwrap() + 1..];
    for (encoding, character) in [("utf-8", prefix.len()), ("utf-16", prefix.encode_utf16().count())] {
        let workspace = LspWorkspace::new();
        let root = trigger_slot_workspace(&workspace);
        std::fs::write(root.join("schemas/a.trigger.yaml"), trigger).unwrap();
        let doc = root.join("docs/doc.md");
        let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
        let mut initialize = params(&root);
        initialize["capabilities"]["general"]["positionEncodings"] = json!([encoding]);
        fixture.initialize(initialize);

        let diagnostics = open_and_resolve(&mut fixture, &doc, "---\ntopic: sandbox\nos: Windows\n---\n\n# Doc\n");
        let approval = with_code(&diagnostics, "schema/not-approved/non-interactive");
        assert_eq!(approval.len(), 1, "{encoding}: {diagnostics:#?}");
        let related = &approval[0]["relatedInformation"][0]["location"];
        assert_eq!(related["range"]["start"], json!({ "line": 3, "character": character }), "{encoding}: {:#?}", approval[0]);
    }
}

/// R1-F5: every editor response projected from a template's snapshot says
/// so when that snapshot is not current: candidates from every completion
/// site, a body expression's hover, and a quick fix that inserts a value
/// the slots supplied. Each cell checks the current snapshot first (no
/// note), holds a refresh after the data changes (the note), and, where the
/// state can end, releases it (no note again).
mod stale_responses {
    use super::*;

    /// A gated server with `text` opened as `doc.md` over an `os.yaml`
    /// holding `before`, resolved once. Returns the fixture, the document,
    /// the data file, and the resolved diagnostics.
    fn resolved<'w>(workspace: &'w LspWorkspace, text: &str, before: &str) -> (LspFixture<'w>, PathBuf, PathBuf, Vec<Value>) {
        let root = biscuit_file::canonicalize_simplified(workspace.path()).unwrap();
        let data = root.join("os.yaml");
        std::fs::write(&data, before).unwrap();
        allow_file_persisted(&root, &data);
        let doc = root.join("doc.md");
        let mut fixture = LspFixture::start_with_slot_gate(workspace, snapshot(&root));
        fixture.initialize(params(&root));
        open(&fixture, &doc, text, 1);
        fixture.release_slot_job();
        assert!(fixture.wait_for_slot_prepared());
        fixture.flush_server();
        let diagnostics = fixture.wait_for_diagnostics(&uri(&doc));
        (fixture, doc, data, diagnostics)
    }

    /// Writes `after` to the data file, waits until its refresh is held,
    /// and returns the diagnostics published while it is.
    fn hold_refresh(fixture: &mut LspFixture, doc: &Path, data: &Path, after: &str) -> Vec<Value> {
        std::fs::write(data, after).unwrap();
        watched_change(fixture, data, 2);
        fixture.wait_for_event(dmls::StartupEvent::SlotPreparing);
        fixture.barrier();
        fixture.wait_for_diagnostics(&uri(doc))
    }

    fn all_noted(items: &[Value], note: &str) -> bool {
        !items.is_empty() && items.iter().all(|item| item["detail"].as_str().is_some_and(|detail| detail.contains(note)))
    }

    fn hover_text(fixture: &mut LspFixture, doc: &Path, line: u32, character: u32) -> String {
        let hover = fixture.request(
            "textDocument/hover",
            json!({ "textDocument": { "uri": uri(doc) }, "position": { "line": line, "character": character } }),
        );
        hover.result.expect("hover")["contents"]["value"].as_str().unwrap_or_default().to_string()
    }

    #[test]
    fn an_array_item_candidate_from_a_refreshing_snapshot_is_marked_stale() {
        let workspace = LspWorkspace::new();
        let text = "---\n$schema:\n  os: enum({{ load_data(\"./os.yaml\", \"string[]\") }})[]\nos:\n  - \n---\n";
        let (mut fixture, doc, data, _) = resolved(&workspace, text, "- Linux\n");
        let current = completion_items(&mut fixture, &doc, 4, 4);
        assert_eq!(labels(&current), ["Linux"], "{current:#?}");
        assert!(current.iter().all(|item| item.get("detail").is_none()), "{current:#?}");

        hold_refresh(&mut fixture, &doc, &data, "- Linux\n- Haiku\n");
        let stale = completion_items(&mut fixture, &doc, 4, 4);
        assert!(all_noted(&stale, STALE_NOTE), "{stale:#?}");
        assert_eq!(without_detail(&stale), without_detail(&current));
    }

    #[test]
    fn a_union_value_candidate_from_a_refreshing_snapshot_is_marked_stale() {
        let workspace = LspWorkspace::new();
        let text = "---\n$schema:\n  os: enum({{ load_data(\"./os.yaml\", \"string[]\") }}) | number\nos: \n---\n";
        let (mut fixture, doc, data, _) = resolved(&workspace, text, "- Linux\n");
        let current = completion_items(&mut fixture, &doc, 3, 4);
        assert!(labels(&current).contains(&"Linux".to_string()), "{current:#?}");
        assert!(current.iter().all(|item| item.get("detail").is_none()), "{current:#?}");

        hold_refresh(&mut fixture, &doc, &data, "- Linux\n- Haiku\n");
        let stale = completion_items(&mut fixture, &doc, 3, 4);
        assert!(all_noted(&stale, STALE_NOTE), "{stale:#?}");
        assert_eq!(without_detail(&stale), without_detail(&current));
    }

    #[test]
    fn a_union_item_candidate_from_a_refreshing_snapshot_is_marked_stale() {
        let workspace = LspWorkspace::new();
        let text = "---\n$schema:\n  os: (enum({{ load_data(\"./os.yaml\", \"string[]\") }}) | number)[]\nos:\n  - \n---\n";
        let (mut fixture, doc, data, _) = resolved(&workspace, text, "- Linux\n");
        let current = completion_items(&mut fixture, &doc, 4, 4);
        assert!(labels(&current).contains(&"Linux".to_string()), "{current:#?}");
        assert!(current.iter().all(|item| item.get("detail").is_none()), "{current:#?}");

        hold_refresh(&mut fixture, &doc, &data, "- Linux\n- Haiku\n");
        let stale = completion_items(&mut fixture, &doc, 4, 4);
        assert!(all_noted(&stale, STALE_NOTE), "{stale:#?}");
        assert_eq!(without_detail(&stale), without_detail(&current));
    }

    #[test]
    fn a_suggestion_from_a_refreshing_snapshot_is_marked_stale() {
        let workspace = LspWorkspace::new();
        let text = "---\n$schema:\n  os: string(suggest({{ load_data(\"./os.yaml\", \"string[]\") }}))[]\nos:\n  - \n---\n";
        let (mut fixture, doc, data, _) = resolved(&workspace, text, "- Linux\n");
        let current = completion_items(&mut fixture, &doc, 4, 4);
        assert_eq!(labels(&current), ["Linux"], "{current:#?}");
        assert!(current.iter().all(|item| item.get("detail").is_none()), "{current:#?}");

        hold_refresh(&mut fixture, &doc, &data, "- Linux\n- Haiku\n");
        let stale = completion_items(&mut fixture, &doc, 4, 4);
        assert!(all_noted(&stale, STALE_NOTE), "{stale:#?}");
        assert_eq!(without_detail(&stale), without_detail(&current));
    }

    #[test]
    fn literal_candidates_offered_before_the_first_resolution_are_marked_pending() {
        let workspace = LspWorkspace::new();
        let root = workspace_with_data(&workspace, &["Linux"]);
        allow_file_persisted(&root, &root.join("os.yaml"));
        let doc = root.join("doc.md");
        let text = "---\n$schema:\n  os: enum(Haiku, {{ load_data(\"./os.yaml\", \"string[]\") }})\nos: \n---\n";
        let mut fixture = LspFixture::start_with_slot_gate(&workspace, snapshot(&root));
        fixture.initialize(params(&root));
        open(&fixture, &doc, text, 1);
        fixture.wait_for_event(dmls::StartupEvent::SlotPreparing);

        let pending = completion_items(&mut fixture, &doc, 3, 4);
        assert_eq!(labels(&pending), ["Haiku"], "{pending:#?}");
        assert!(all_noted(&pending, PENDING_NOTE), "the literal parts alone never look complete: {pending:#?}");

        fixture.release_slot_job();
        assert!(fixture.wait_for_slot_prepared());
        let resolved = completion_items(&mut fixture, &doc, 3, 4);
        assert!(labels(&resolved).contains(&"Linux".to_string()), "{resolved:#?}");
        assert!(resolved.iter().all(|item| item.get("detail").is_none()), "control: {resolved:#?}");
    }

    #[test]
    fn a_body_expression_hover_from_a_refreshing_snapshot_is_marked_stale() {
        let workspace = LspWorkspace::new();
        // `os` is unset, so the hover describes the schema's members rather
        // than a static value.
        let text = "---\n$schema:\n  os: enum({{ load_data(\"./os.yaml\", \"string[]\") }})\n---\n\n{{ os }}\n";
        let (mut fixture, doc, data, _) = resolved(&workspace, text, "- Linux\n");
        let current = hover_text(&mut fixture, &doc, 5, 3);
        assert!(current.contains("Linux") && !current.contains(STALE_NOTE), "{current}");

        hold_refresh(&mut fixture, &doc, &data, "- Linux\n- Haiku\n");
        let stale = hover_text(&mut fixture, &doc, 5, 3);
        assert!(stale.contains(STALE_NOTE), "{stale}");

        fixture.release_slot_job();
        assert!(fixture.wait_for_slot_prepared());
        let refreshed = hover_text(&mut fixture, &doc, 5, 3);
        assert!(refreshed.contains("Haiku") && !refreshed.contains(STALE_NOTE), "control: {refreshed}");
    }

    #[test]
    fn a_quick_fix_inserting_a_slot_value_from_a_refreshing_snapshot_is_marked_stale() {
        let workspace = LspWorkspace::new();
        // A missing required key is reported only in strict mode.
        std::fs::write(workspace.path().join(".dmls.toml"), "[schema]\nstrict = true\n").unwrap();
        let text = "---\n$schema:\n  os: literal({{ load_data(\"./os.yaml\", \"string[]\")[0] }}; required)\ntitle: Doc\n---\n";
        let (mut fixture, doc, data, diagnostics) = resolved(&workspace, text, "- Linux\n");
        let add_key = |fixture: &mut LspFixture, diagnostics: &[Value]| {
            let missing = with_code(diagnostics, "parameters/missing");
            assert_eq!(missing.len(), 1, "{diagnostics:#?}");
            let actions = fixture.request(
                "textDocument/codeAction",
                json!({
                    "textDocument": { "uri": uri(&doc) },
                    "range": missing[0]["range"],
                    "context": { "diagnostics": [missing[0]] }
                }),
            );
            let actions = actions.result.expect("code actions");
            actions
                .as_array()
                .unwrap()
                .iter()
                .find(|action| action["title"].as_str().is_some_and(|title| title.starts_with("Add required key")))
                .unwrap_or_else(|| panic!("an add-key fix: {actions:#?}"))
                .clone()
        };
        let current = add_key(&mut fixture, &diagnostics);
        assert!(current.to_string().contains("os: Linux"), "{current:#?}");
        assert_eq!(current["title"], json!("Add required key `os`"));

        let held = hold_refresh(&mut fixture, &doc, &data, "- macOS\n");
        let stale = add_key(&mut fixture, &held);
        assert!(stale.to_string().contains("os: Linux"), "the last-good value: {stale:#?}");
        assert!(stale["title"].as_str().unwrap().contains("stale"), "{stale:#?}");
    }
}

/// R1-F4: an open buffer is what a slot reads of any file it depends on,
/// whatever the file's extension. Each format row first rejects `Haiku`
/// against the data file on disk; the only edit then adds `Haiku` to the
/// unsaved buffer, and the completed refresh accepts it while the disk file
/// stays as it was.
mod unsaved_buffers {
    use super::*;
    use biscuit_file::DataFormat;

    /// A document whose `os` is an enum of what `expression` evaluates to,
    /// in a block carrier (the contracts hold `:` and quotes), set to `Haiku`.
    fn document(expression: &str) -> String {
        format!("---\n$schema:\n  os: |-\n    enum({{{{ {expression} }}}})\nos: Haiku\n---\n\n# Doc\n")
    }

    struct Case {
        file: &'static str,
        expression: &'static str,
        disk: &'static str,
        unsaved: &'static str,
    }

    /// A started server on a workspace holding `case.file` with its disk
    /// text (granted), whose document already rejected `Haiku`, and whose
    /// data file is open with its disk text.
    fn opened<'w>(workspace: &'w LspWorkspace, case: &Case) -> (LspFixture<'w>, PathBuf, PathBuf) {
        let root = biscuit_file::canonicalize_simplified(workspace.path()).unwrap();
        let data = root.join(case.file);
        std::fs::write(&data, case.disk).unwrap();
        allow_file_persisted(&root, &data);
        let doc = root.join("doc.md");
        let mut fixture = LspFixture::start_with_snapshot(workspace, snapshot(&root));
        fixture.initialize(params(&root));
        let text = document(case.expression);
        let diagnostics = open_and_resolve(&mut fixture, &doc, &text);
        assert!(invalid_os(&diagnostics).is_some(), "Haiku is not listed on disk: {diagnostics:#?}");
        open(&fixture, &data, case.disk, 1);
        assert!(fixture.wait_for_slot_prepared(), "opening the data file refreshes the document");
        (fixture, data, doc)
    }

    fn edit_accepts_haiku(fixture: &mut LspFixture, data: &Path, doc: &Path, case: &Case) {
        change(fixture, data, case.unsaved, 2);
        assert!(fixture.wait_for_slot_prepared(), "the buffer edit refreshes the document");
        fixture.flush_server();
        let diagnostics = fixture.wait_for_diagnostics(&uri(doc));
        assert!(codes(&diagnostics).iter().all(|code| !crate::common::matches_event_prefix(code, "dm.schema.slot_")), "{diagnostics:#?}");
        assert_eq!(invalid_os(&diagnostics), None, "the unsaved member is loaded: {diagnostics:#?}");
        assert_eq!(std::fs::read_to_string(data).unwrap(), case.disk, "the disk file is untouched");
    }

    fn unsaved_member_is_loaded(case: &Case) {
        let workspace = LspWorkspace::new();
        let (mut fixture, data, doc) = opened(&workspace, case);
        edit_accepts_haiku(&mut fixture, &data, &doc, case);
    }

    /// One `#[test]` per row, so nextest runs them in parallel; `FILES`
    /// lists the rows for [`every_loadable_format_has_a_row`].
    macro_rules! format_rows {
        ($($name:ident: $file:literal, $expression:literal, $disk:literal => $unsaved:literal;)*) => {
            $(
                #[test]
                fn $name() {
                    unsaved_member_is_loaded(&Case { file: $file, expression: $expression, disk: $disk, unsaved: $unsaved });
                }
            )*
            const FILES: &[&str] = &[$($file),*];
        };
    }

    format_rows! {
        yaml: "os.yaml", r#"load_data("./os.yaml", "string[]")"#, "- Linux\n" => "- Linux\n- Haiku\n";
        json: "os.json", r#"load_data("./os.json", "string[]")"#, "[\"Linux\"]\n" => "[\"Linux\", \"Haiku\"]\n";
        json5: "os.json5", r#"load_data("./os.json5", "string[]")"#, "['Linux',]\n" => "['Linux', 'Haiku',]\n";
        jsonl: "os.jsonl", r#"load_data("./os.jsonl", "string[]")"#, "\"Linux\"\n" => "\"Linux\"\n\"Haiku\"\n";
        toml: "os.toml", r#"load_data("./os.toml", "{ os: string[] }").os"#, "os = [\"Linux\"]\n" => "os = [\"Linux\", \"Haiku\"]\n";
        csv: "os.csv", r#"map(load_data("./os.csv", "{ os: string, kernel: string }[]"), row => row.os)"#, "os,kernel\nLinux,linux\n" => "os,kernel\nLinux,linux\nHaiku,haiku\n";
        tsv: "os.tsv", r#"map(load_data("./os.tsv", "{ os: string, kernel: string }[]"), row => row.os)"#, "os\tkernel\nLinux\tlinux\n" => "os\tkernel\nLinux\tlinux\nHaiku\thaiku\n";
        markdown: "os.md", r#"frontmatter("./os.md", "os")"#, "---\nos: [Linux]\n---\n" => "---\nos: [Linux, Haiku]\n---\n";
    }

    /// The extension of a format a slot can read a file in (`load_data`'s
    /// formats, and Markdown through `frontmatter`); a new format fails to
    /// compile here until it is given a row.
    fn readable_extension(format: DataFormat) -> Option<&'static str> {
        match format {
            DataFormat::Yaml => Some("yaml"),
            DataFormat::Json => Some("json"),
            DataFormat::Json5 => Some("json5"),
            DataFormat::Jsonl => Some("jsonl"),
            DataFormat::Toml => Some("toml"),
            DataFormat::Csv => Some("csv"),
            DataFormat::Tsv => Some("tsv"),
            DataFormat::Markdown => Some("md"),
            DataFormat::Pdf | DataFormat::Text => None,
        }
    }

    #[test]
    fn every_loadable_format_has_a_row() {
        let formats = [
            DataFormat::Yaml,
            DataFormat::Json,
            DataFormat::Json5,
            DataFormat::Jsonl,
            DataFormat::Toml,
            DataFormat::Csv,
            DataFormat::Tsv,
            DataFormat::Markdown,
            DataFormat::Pdf,
            DataFormat::Text,
        ];
        for extension in formats.into_iter().filter_map(readable_extension) {
            assert!(
                FILES.iter().any(|file| Path::new(file).extension().is_some_and(|found| found == extension)),
                "no unsaved-buffer row reads a .{extension} file"
            );
        }
    }

    /// Closing the buffer returns the slot to the file on disk.
    #[test]
    fn closing_the_buffer_reverts_to_the_disk_contents() {
        let case = Case {
            file: "os.toml",
            expression: r#"load_data("./os.toml", "{ os: string[] }").os"#,
            disk: "os = [\"Linux\"]\n",
            unsaved: "os = [\"Linux\", \"Haiku\"]\n",
        };
        let workspace = LspWorkspace::new();
        let (mut fixture, data, doc) = opened(&workspace, &case);
        edit_accepts_haiku(&mut fixture, &data, &doc, &case);

        fixture.notify("textDocument/didClose", json!({ "textDocument": { "uri": uri(&data) } }));
        assert!(fixture.wait_for_slot_prepared(), "closing the buffer refreshes the document");
        fixture.flush_server();
        let diagnostics = fixture.wait_for_diagnostics(&uri(&doc));
        assert!(invalid_os(&diagnostics).is_some(), "the disk file lists no Haiku: {diagnostics:#?}");
    }

    /// A contract's named-type import is read through its open buffer
    /// whatever its extension (a `.schema` file is a YAML schema document).
    #[test]
    fn an_imported_schema_with_an_unusual_extension_is_read_from_its_buffer() {
        let workspace = LspWorkspace::new();
        let root = biscuit_file::canonicalize_simplified(workspace.path()).unwrap();
        let (data, types) = (root.join("os.yaml"), root.join("os.schema"));
        std::fs::write(&data, "- Linux\n- Haiku\n").unwrap();
        let disk = "kind: schema\ntypes:\n  Os: enum(Linux)[]\n";
        std::fs::write(&types, disk).unwrap();
        permit(&root, &["./os.yaml", "./os.schema"]);
        let doc = root.join("doc.md");
        let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
        fixture.initialize(params(&root));
        let text = document(r#"load_data("./os.yaml", "Os@./os.schema")"#);
        let diagnostics = open_and_resolve(&mut fixture, &doc, &text);
        assert!(
            invalid_os(&diagnostics).is_some() || !codes(&diagnostics).is_empty(),
            "the disk contract has no Haiku: {diagnostics:#?}"
        );

        open(&fixture, &types, disk, 1);
        assert!(fixture.wait_for_slot_prepared());
        change(&fixture, &types, "kind: schema\ntypes:\n  Os: enum(Linux, Haiku)[]\n", 2);
        assert!(fixture.wait_for_slot_prepared(), "the import's buffer edit refreshes the document");
        fixture.flush_server();
        let diagnostics = fixture.wait_for_diagnostics(&uri(&doc));
        assert!(codes(&diagnostics).is_empty(), "the unsaved contract admits Haiku: {diagnostics:#?}");
    }
}

/// A slot calling a captured-context function resolves on the worker: the
/// worker's session captures the group the slot's call reads from the
/// document's context when the slot runs. The defaults are typed on any
/// host (an address list's length, a boolean, `""` outside a repository);
/// the clock and `PATH` probes are the controls.
mod captured_functions {
    use super::*;

    fn resolves_on_the_worker(declaration: &str) {
        let workspace = LspWorkspace::new();
        let root = biscuit_file::canonicalize_simplified(workspace.path()).unwrap();
        let doc = root.join("doc.md");
        let text = format!("---\n$schema:\n  value: \"{declaration}\"\n---\n\n# Doc\n");
        let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
        fixture.initialize(params(&root));
        let diagnostics = open_and_resolve(&mut fixture, &doc, &text);
        assert!(codes(&diagnostics).iter().all(|code| !crate::common::matches_event_prefix(code, "dm.schema.slot_")), "{diagnostics:#?}");
    }

    /// One `#[test]` per function, so each fails on its own.
    macro_rules! function_rows {
        ($($name:ident: $declaration:literal;)*) => {
            $(
                #[test]
                fn $name() {
                    resolves_on_the_worker($declaration);
                }
            )*
        };
    }

    function_rows! {
        ipv4: "number(default({{ length(ipv4()) }}))";
        ipv6: "number(default({{ length(ipv6()) }}))";
        has_agentic_cli: "boolean(default({{ has_agentic_cli('kimi') }}))";
        package: "string(default({{ package('./child') }}))";
        package_area: "string(default({{ package_area('./child') }}))";
        is_today: "boolean(default({{ is_today('2024-06-16') }}))";
        has_command: "boolean(default({{ has_command('git') }}))";
    }
}

/// Template types in the editor: a slot that supplies a property's whole
/// type (`status: "{{ … }}"`) is pending until the slot worker resolves it.
/// While it is, hover and completion name the property and say its type is
/// pending, claiming no requiredness, values, or nested keys, and the
/// frontmatter gets no verdict; static siblings keep everything they offer.
/// The returned definition's own reads (its imports, and an import's missing
/// candidate) are watched like any slot read, so an unsaved edit or a
/// created file re-resolves the document.
mod template_types {
    use super::*;

    /// `status` is a template type read from `status.yaml` (an object whose
    /// `type` is the definition), marked `(required)`; `kind` is static.
    const TEMPLATE_DOC: &str = "---\n$schema:\n  status: \"{{ load_data('./status.yaml', '{ type: string }').type }}(required)\"\n  kind: enum(note, task)\nstatus: bogus\nkind: \n---\n";
    /// The line of `status: bogus` and of `kind: `.
    const STATUS_LINE: u32 = 4;
    const KIND_LINE: u32 = 5;

    /// A workspace whose `status.yaml` returns `definition`, with its folder
    /// admitted by the user's permissions; returns the canonical root.
    fn granted_workspace(workspace: &LspWorkspace, definition: &str) -> PathBuf {
        let root = biscuit_file::canonicalize_simplified(workspace.path()).unwrap();
        write_type(&root, definition);
        allow_dir_persisted(&root);
        root
    }

    fn write_type(root: &Path, definition: &str) {
        std::fs::write(root.join("status.yaml"), format!("type: \"{definition}\"\n")).unwrap();
    }

    /// Admits every file below the reading document's folder in the user's
    /// permissions of the workspace at `root`.
    fn allow_dir_persisted(root: &Path) {
        permit(root, &["./**"]);
    }

    fn hover_text(fixture: &mut LspFixture, doc: &Path, line: u32, character: u32) -> String {
        let hover = fixture.request(
            "textDocument/hover",
            json!({ "textDocument": { "uri": uri(doc) }, "position": { "line": line, "character": character } }),
        );
        hover.result.expect("hover")["contents"]["value"].as_str().unwrap_or_default().to_string()
    }

    /// The diagnostic on the value at `pointer`, if any: a verdict on it.
    fn verdict_at<'d>(diagnostics: &'d [Value], pointer: &str) -> Option<&'d Value> {
        diagnostics.iter().find(|diagnostic| diagnostic["data"]["instance_path"] == json!(pointer))
    }

    #[test]
    fn a_pending_template_type_claims_nothing_and_the_resolved_type_replaces_it() {
        let workspace = LspWorkspace::new();
        let root = granted_workspace(&workspace, "enum(draft, published)");
        let doc = root.join("doc.md");
        let mut fixture = LspFixture::start_with_slot_gate(&workspace, snapshot(&root));
        fixture.initialize(params(&root));
        open(&fixture, &doc, TEMPLATE_DOC, 1);
        fixture.wait_for_event(dmls::StartupEvent::SlotPreparing);

        // Pending: the property, "type pending", nothing else claimed.
        let hover = hover_text(&mut fixture, &doc, STATUS_LINE, 1);
        assert!(hover.contains("**`status`**") && hover.contains("type pending"), "{hover}");
        assert!(!hover.contains("Required") && !hover.contains("Values") && !hover.contains("Default"), "{hover}");
        assert!(hover.contains(PENDING_NOTE), "{hover}");
        let values = completion_items(&mut fixture, &doc, STATUS_LINE, 8);
        assert!(values.is_empty(), "no value is invented for a pending type: {values:#?}");
        // A static sibling is unaffected.
        let kinds = completion_items(&mut fixture, &doc, KIND_LINE, 6);
        assert_eq!(labels(&kinds), ["note", "task"], "{kinds:#?}");
        let kind_hover = hover_text(&mut fixture, &doc, KIND_LINE, 1);
        assert!(kind_hover.contains("_note_") && kind_hover.contains("_task_"), "{kind_hover}");
        let pending = fixture.wait_for_diagnostics(&uri(&doc));
        assert!(!with_code(&pending, "dm.schema.slot_pending").is_empty(), "{pending:#?}");
        assert!(verdict_at(&pending, "/status").is_none(), "no verdict while pending: {pending:#?}");
        assert!(verdict_at(&pending, "/kind").is_none(), "nothing is judged while pending: {pending:#?}");

        fixture.release_slot_job();
        assert!(fixture.wait_for_slot_prepared());
        fixture.flush_server();
        let resolved = fixture.wait_for_diagnostics(&uri(&doc));
        assert!(with_code(&resolved, "dm.schema.slot_pending").is_empty(), "{resolved:#?}");
        let message = verdict_at(&resolved, "/status")
            .and_then(|diagnostic| diagnostic["message"].as_str())
            .unwrap_or_else(|| panic!("bogus is judged by the resolved type: {resolved:#?}"));
        assert!(message.contains("draft") && message.contains("published"), "{message}");
        let hover = hover_text(&mut fixture, &doc, STATUS_LINE, 1);
        assert!(!hover.contains("type pending") && !hover.contains(PENDING_NOTE), "{hover}");
        assert!(hover.contains("Required") && hover.contains("_draft_"), "{hover}");
        let values = completion_items(&mut fixture, &doc, STATUS_LINE, 8);
        assert_eq!(labels(&values), ["draft", "published"], "{values:#?}");
    }

    #[test]
    fn key_completion_marks_a_pending_template_type_and_never_its_suffix_requiredness() {
        let workspace = LspWorkspace::new();
        let root = granted_workspace(&workspace, "enum(draft, published)");
        let doc = root.join("doc.md");
        // No `status` key yet; the cursor is on the empty last line.
        let text = TEMPLATE_DOC.replace("status: bogus\nkind: \n", "kind: note\n\n");
        let mut fixture = LspFixture::start_with_slot_gate(&workspace, snapshot(&root));
        fixture.initialize(params(&root));
        open(&fixture, &doc, &text, 1);
        fixture.wait_for_event(dmls::StartupEvent::SlotPreparing);

        let keys = completion_items(&mut fixture, &doc, 5, 0);
        let status = keys.iter().find(|item| item["label"] == json!("status")).unwrap_or_else(|| panic!("{keys:#?}"));
        let detail = status["detail"].as_str().unwrap_or_default();
        assert!(detail.contains("type pending") && !detail.contains("(required)"), "{status:#?}");

        fixture.release_slot_job();
        assert!(fixture.wait_for_slot_prepared());
        fixture.flush_server();
        let keys = completion_items(&mut fixture, &doc, 5, 0);
        let status = keys.iter().find(|item| item["label"] == json!("status")).unwrap_or_else(|| panic!("{keys:#?}"));
        assert_eq!(status["detail"], json!("(required)"), "control: resolved: {status:#?}");
    }

    /// A pending arm of a property-level union hides nothing its static arm
    /// offers.
    #[test]
    fn a_static_union_arm_beside_a_pending_template_type_keeps_its_values_and_hover() {
        let workspace = LspWorkspace::new();
        let root = granted_workspace(&workspace, "enum(draft, published)");
        let doc = root.join("doc.md");
        let text = "---\n$schema:\n  status: \"{{ load_data('./status.yaml', '{ type: string }').type }} | boolean\"\nstatus: \n---\n";
        let mut fixture = LspFixture::start_with_slot_gate(&workspace, snapshot(&root));
        fixture.initialize(params(&root));
        open(&fixture, &doc, text, 1);
        fixture.wait_for_event(dmls::StartupEvent::SlotPreparing);

        let values = completion_items(&mut fixture, &doc, 3, 8);
        assert_eq!(labels(&values), ["true", "false"], "{values:#?}");
        let hover = hover_text(&mut fixture, &doc, 3, 1);
        assert!(hover.contains("type pending") && hover.contains("**boolean**"), "{hover}");

        fixture.release_slot_job();
        assert!(fixture.wait_for_slot_prepared());
        fixture.flush_server();
        let values = labels(&completion_items(&mut fixture, &doc, 3, 8));
        for expected in ["draft", "published", "true", "false"] {
            assert!(values.contains(&expected.to_string()), "{expected} once resolved: {values:?}");
        }
    }

    /// A template type in a grouped union nested as a union arm is pending
    /// in hover and diagnostics, then resolved and judged like a top-level
    /// one (before nested grouped unions were substituted, resolution
    /// failed with one slot unresolved).
    #[test]
    fn a_template_type_in_a_nested_grouped_union_is_pending_then_resolved() {
        let workspace = LspWorkspace::new();
        let root = granted_workspace(&workspace, "enum(draft, published)");
        let doc = root.join("doc.md");
        let text = "---\n$schema:\n  status: \"number | ({{ load_data('./status.yaml', '{ type: string }').type }} | boolean)[]\"\nstatus: [bogus]\n---\n";
        let mut fixture = LspFixture::start_with_slot_gate(&workspace, snapshot(&root));
        fixture.initialize(params(&root));
        open(&fixture, &doc, text, 1);
        fixture.wait_for_event(dmls::StartupEvent::SlotPreparing);

        // Hover describes a property-level union by its first arm; the
        // pending slot shows as the schema's pending note, never a presence.
        let hover = hover_text(&mut fixture, &doc, 3, 1);
        assert!(hover.contains(PENDING_NOTE) && !hover.contains("Required"), "{hover}");
        let pending = fixture.wait_for_diagnostics(&uri(&doc));
        assert!(!with_code(&pending, "dm.schema.slot_pending").is_empty(), "{pending:#?}");

        fixture.release_slot_job();
        assert!(fixture.wait_for_slot_prepared());
        fixture.flush_server();
        let resolved = fixture.wait_for_diagnostics(&uri(&doc));
        assert!(with_code(&resolved, "dm.schema.slot_pending").is_empty(), "{resolved:#?}");
        assert!(with_code(&resolved, "dm.schema.slot_failed").is_empty(), "{resolved:#?}");
        let judged = resolved
            .iter()
            .any(|diagnostic| diagnostic["data"]["instance_path"].as_str().is_some_and(|path| path.starts_with("/status")));
        assert!(judged, "bogus is judged by the resolved type: {resolved:#?}");
        let hover = hover_text(&mut fixture, &doc, 3, 1);
        assert!(!hover.contains(PENDING_NOTE), "{hover}");
    }

    #[test]
    fn a_newer_edit_cancels_the_template_type_job_in_flight() {
        let workspace = LspWorkspace::new();
        let root = granted_workspace(&workspace, "enum(draft, published)");
        std::fs::write(root.join("other.yaml"), "type: \"enum(bogus)\"\n").unwrap();
        let doc = root.join("doc.md");
        let mut fixture = LspFixture::start_with_slot_gate(&workspace, snapshot(&root));
        fixture.initialize(params(&root));
        open(&fixture, &doc, TEMPLATE_DOC, 1);
        fixture.wait_for_event(dmls::StartupEvent::SlotPreparing);

        change(&fixture, &doc, &TEMPLATE_DOC.replace("./status.yaml", "./other.yaml"), 2);
        fixture.barrier();
        fixture.release_slot_job();
        assert!(!fixture.wait_for_slot_prepared(), "the superseded job publishes nothing");
        fixture.release_slot_job();
        assert!(fixture.wait_for_slot_prepared(), "the newer job is installed");
        fixture.flush_server();
        let diagnostics = fixture.wait_for_diagnostics(&uri(&doc));
        assert!(codes(&diagnostics).iter().all(|code| !crate::common::matches_event_prefix(code, "dm.schema.slot_")), "{diagnostics:#?}");
        assert!(verdict_at(&diagnostics, "/status").is_none(), "bogus is a member of other.yaml's type: {diagnostics:#?}");
    }

    /// A failed refresh first serves the last-good resolution marked stale,
    /// then the failure: an error at the slot, no verdict, and the template's
    /// literal parts with the type pending again.
    #[test]
    fn a_failed_refresh_serves_the_last_good_type_marked_stale_then_the_failure() {
        let workspace = LspWorkspace::new();
        let root = granted_workspace(&workspace, "enum(draft, published)");
        let doc = root.join("doc.md");
        let mut fixture = LspFixture::start_with_slot_gate(&workspace, snapshot(&root));
        fixture.initialize(params(&root));
        open(&fixture, &doc, TEMPLATE_DOC, 1);
        fixture.release_slot_job();
        assert!(fixture.wait_for_slot_prepared());
        fixture.flush_server();
        let first = fixture.wait_for_diagnostics(&uri(&doc));
        assert!(verdict_at(&first, "/status").is_some(), "{first:#?}");

        write_type(&root, "enum(");
        watched_change(&fixture, &root.join("status.yaml"), 2);
        fixture.wait_for_event(dmls::StartupEvent::SlotPreparing);
        fixture.barrier();
        let held = fixture.wait_for_diagnostics(&uri(&doc));
        assert!(verdict_at(&held, "/status").is_some(), "the last-good verdict is kept: {held:#?}");
        assert_eq!(with_code(&held, "dm.schema.slot_pending").len(), 1, "marked stale: {held:#?}");
        let hover = hover_text(&mut fixture, &doc, STATUS_LINE, 1);
        assert!(hover.contains("_draft_") && hover.contains(STALE_NOTE), "{hover}");
        let stale = completion_items(&mut fixture, &doc, STATUS_LINE, 8);
        assert!(
            !stale.is_empty() && stale.iter().all(|item| item["detail"].as_str().is_some_and(|detail| detail.contains(STALE_NOTE))),
            "{stale:#?}"
        );

        fixture.release_slot_job();
        assert!(fixture.wait_for_slot_prepared());
        fixture.flush_server();
        let failed = fixture.wait_for_diagnostics(&uri(&doc));
        let errors = with_code(&failed, "schema/malformed");
        assert_eq!(errors.len(), 1, "{failed:#?}");
        assert_eq!(errors[0]["severity"], json!(1), "{failed:#?}");
        assert!(verdict_at(&failed, "/status").is_none(), "nothing is judged against a failed type: {failed:#?}");
        // The failed template offers its literal parts again: the type is
        // pending, and nothing of the last-good type is left.
        let hover = hover_text(&mut fixture, &doc, STATUS_LINE, 1);
        assert!(hover.contains("type pending") && hover.contains(PENDING_NOTE), "{hover}");
        assert!(!hover.contains("_draft_") && !hover.contains("Required"), "{hover}");
        let values = completion_items(&mut fixture, &doc, STATUS_LINE, 8);
        assert!(values.is_empty(), "{values:#?}");
        let kinds = completion_items(&mut fixture, &doc, KIND_LINE, 6);
        assert_eq!(labels(&kinds), ["note", "task"], "the static sibling is kept: {kinds:#?}");
    }

    /// `owner`'s type is `Person`, imported by the returned definition from
    /// `types.yaml`; `role` admits only what that file lists.
    const IMPORT_DOC: &str = "---\n$schema:\n  owner: \"{{ 'Person@./types.yaml' }}\"\nowner:\n  role: guest\n---\n";

    fn types_file(roles: &str) -> String {
        format!("kind: schema\ntypes:\n  Person:\n    role: enum({roles})\n")
    }

    #[test]
    fn an_unsaved_edit_to_a_returned_import_re_resolves_the_document() {
        let workspace = LspWorkspace::new();
        let root = biscuit_file::canonicalize_simplified(workspace.path()).unwrap();
        let types = root.join("types.yaml");
        let disk = types_file("admin");
        std::fs::write(&types, &disk).unwrap();
        allow_dir_persisted(&root);
        let doc = root.join("doc.md");
        let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
        fixture.initialize(params(&root));
        let diagnostics = open_and_resolve(&mut fixture, &doc, IMPORT_DOC);
        assert!(verdict_at(&diagnostics, "/owner/role").is_some(), "guest is not on disk: {diagnostics:#?}");

        open(&fixture, &types, &disk, 1);
        assert!(fixture.wait_for_slot_prepared(), "opening the import refreshes the document");
        change(&fixture, &types, &types_file("admin, guest"), 2);
        assert!(fixture.wait_for_slot_prepared(), "the unsaved edit refreshes the document");
        fixture.flush_server();
        let diagnostics = fixture.wait_for_diagnostics(&uri(&doc));
        assert!(codes(&diagnostics).iter().all(|code| !crate::common::matches_event_prefix(code, "dm.schema.slot_")), "{diagnostics:#?}");
        assert!(verdict_at(&diagnostics, "/owner/role").is_none(), "the unsaved import is read: {diagnostics:#?}");
        assert_eq!(std::fs::read_to_string(&types).unwrap(), disk, "the disk file is untouched");
    }

    /// An unsaved buffer at an implicit relative import's first candidate
    /// (beside the document) is its file: the import reads it with a grant
    /// for the document's folder alone, never reaching the repository-root
    /// file after it.
    #[test]
    fn a_new_unsaved_file_at_a_returned_import_first_candidate_is_its_file() {
        let workspace = LspWorkspace::new();
        let root = biscuit_file::canonicalize_simplified(workspace.path()).unwrap();
        git(&root, &["init", "-q"]);
        std::fs::create_dir_all(root.join("lib")).unwrap();
        std::fs::create_dir_all(root.join("doc")).unwrap();
        std::fs::write(root.join("lib/types.yaml"), types_file("admin")).unwrap();
        // `./**` is judged from `doc/doc.md`: the document's folder alone.
        allow_dir_persisted(&root);
        let doc = root.join("doc/doc.md");
        let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
        fixture.initialize(params(&root));
        open(&fixture, &root.join("doc/lib/types.yaml"), &types_file("admin, guest"), 1);

        let diagnostics =
            open_and_resolve(&mut fixture, &doc, &IMPORT_DOC.replace("Person@./types.yaml", "Person@lib/types.yaml"));

        assert!(codes(&diagnostics).iter().all(|code| !crate::common::matches_event_prefix(code, "dm.schema.slot_")), "{diagnostics:#?}");
        assert!(verdict_at(&diagnostics, "/owner/role").is_none(), "the unsaved file admits guest: {diagnostics:#?}");
        assert!(!root.join("doc/lib/types.yaml").exists(), "the buffer is never saved");
    }

    #[test]
    fn creating_a_missing_returned_import_re_resolves_the_document() {
        let workspace = LspWorkspace::new();
        let root = biscuit_file::canonicalize_simplified(workspace.path()).unwrap();
        allow_dir_persisted(&root);
        let doc = root.join("doc.md");
        let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
        fixture.initialize(params(&root));
        let missing = open_and_resolve(&mut fixture, &doc, IMPORT_DOC);
        let failures: Vec<&Value> = missing.iter().filter(|diagnostic| diagnostic["severity"] == json!(1)).collect();
        assert!(!failures.is_empty(), "a missing import fails the type: {missing:#?}");
        assert!(verdict_at(&missing, "/owner/role").is_none(), "{missing:#?}");

        let types = root.join("types.yaml");
        std::fs::write(&types, types_file("admin")).unwrap();
        watched_change(&fixture, &types, 1);
        assert!(fixture.wait_for_slot_prepared(), "the created candidate refreshes the document");
        fixture.flush_server();
        let diagnostics = fixture.wait_for_diagnostics(&uri(&doc));
        assert!(codes(&diagnostics).iter().all(|code| !crate::common::matches_event_prefix(code, "dm.schema.slot_")), "{diagnostics:#?}");
        let message = verdict_at(&diagnostics, "/owner/role")
            .and_then(|diagnostic| diagnostic["message"].as_str())
            .unwrap_or_else(|| panic!("guest is judged by the created import: {diagnostics:#?}"));
        assert!(message.contains("admin"), "{message}");
    }
}
/// A slot whose resolution failed still offers the template's literal
/// parts (said to be pending), never the failed list and never nothing.
#[test]
fn a_failed_slot_still_offers_the_template_literal_members() {
    let workspace = LspWorkspace::new();
    let root = biscuit_file::canonicalize_simplified(workspace.path()).unwrap();
    let data = root.join("os.yaml");
    std::fs::write(&data, "a: [\n").unwrap();
    allow_file_persisted(&root, &data);
    let doc = root.join("doc.md");
    let text = "---\n$schema:\n  os: enum(Haiku, {{ load_data(\"./os.yaml\", \"string[]\") }})\nos: \n---\n";
    let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
    fixture.initialize(params(&root));
    let diagnostics = open_and_resolve(&mut fixture, &doc, text);
    let errors: Vec<&Value> = diagnostics.iter().filter(|diagnostic| diagnostic["severity"] == json!(1)).collect();
    assert_eq!(codes(&errors.into_iter().cloned().collect::<Vec<_>>()), ["data/malformed"], "{diagnostics:#?}");
    let items = completion_items(&mut fixture, &doc, 3, 4);
    assert_eq!(labels(&items), ["Haiku"], "{items:#?}");
    assert!(items.iter().all(|item| item["detail"].as_str().is_some_and(|detail| detail.contains(PENDING_NOTE))), "{items:#?}");
}

/// R1-F3.7: a template the slot worker resolved, served from its pins on
/// both views. Once resolved, an edit of the document re-assembles the
/// template's import while a save lands at its second open: diagnostics and
/// hover still describe the version the first open read, and the save's
/// notification advances both.
#[test]
fn a_resolved_local_slots_two_views_read_its_import_once() {
    use crate::generation_reads::{BOX_SAVED, BOX_TYPES, NUMBER_HOVER, SAVED_HOVER, disarm, instance_paths, save_at_open};

    let workspace = LspWorkspace::new();
    let root = workspace_with_data(&workspace, &["Linux", "macOS"]);
    allow_file_persisted(&root, &root.join("os.yaml"));
    let types = root.join("types.yaml");
    std::fs::write(&types, BOX_TYPES).unwrap();
    let doc = root.join("doc.md");
    let text = "---\n$schema:\n  os: enum({{ load_data(\"./os.yaml\", \"string[]\") }})\n  solo: \"box@./types.yaml\"\nos: Linux\nsolo:\n  width: 1\n---\n\n# Doc\n";
    let mut fixture = LspFixture::start_with_snapshot(&workspace, snapshot(&root));
    let mut params = params(&root);
    params["capabilities"]["workspace"]["didChangeWatchedFiles"] = json!({ "dynamicRegistration": true });
    fixture.initialize(params);
    let diagnostics = open_and_resolve(&mut fixture, &doc, text);
    assert!(codes(&diagnostics).iter().all(|code| !crate::common::matches_event_prefix(code, "dm.schema.")), "{diagnostics:#?}");

    let edited = text.replace("width: 1", "width: 2");
    save_at_open(&types, 2, BOX_SAVED);
    change(&fixture, &doc, &edited, 2);
    fixture.flush_server();
    let diagnostics = fixture.wait_for_diagnostics(&uri(&doc));
    assert!(codes(&diagnostics).iter().all(|code| !crate::common::matches_event_prefix(code, "dm.schema.")), "{diagnostics:#?}");
    assert_eq!(hover_text_at(&mut fixture, &doc, &edited, "\nsolo:"), INLINE_SOLO);
    assert_eq!(hover_text_at(&mut fixture, &doc, &edited, "width:"), NUMBER_HOVER);
    assert!(disarm(), "no second open saw a save");

    std::fs::write(&types, BOX_SAVED).unwrap();
    watched_change(&fixture, &types, 2);
    let mut diagnostics = fixture.wait_for_diagnostics(&uri(&doc));
    if !with_code(&diagnostics, "dm.schema.slot_pending").is_empty() {
        assert!(fixture.wait_for_slot_prepared(), "the changed import is resolved again");
        fixture.flush_server();
        diagnostics = fixture.wait_for_diagnostics(&uri(&doc));
    }
    assert!(instance_paths(&diagnostics).contains(&"/solo/width"), "{diagnostics:#?}");
    assert_eq!(hover_text_at(&mut fixture, &doc, &edited, "width:"), SAVED_HOVER);
}
