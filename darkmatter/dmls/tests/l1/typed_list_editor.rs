//! A list read typed in the editor from the list's declaration: the slot
//! worker's background observation reads and parses a `kind: list` (or a
//! registered host's list kind) through the editor's guarded reads, never
//! renders it, and publishes each uncontracted literal-file `load_data`
//! call's declaration-only rows type. Completion, hover, and the
//! undeclared-member warning read those facts; a missing, refused, not yet
//! observed, or stale observation adds nothing.
//!
//! Boundary: the LSP protocol (an in-memory `Connection` driving the real
//! server, overlay, slot worker, registrations, and `permissions` loading)
//! and the filesystem (list files, the user `.darkmatter.yaml`, and a
//! format 4 host bundle under the fixture's own `HOME`). One cell also
//! composes the same document in-process. L1: no terminal, no editor
//! process, no window, no network.

use std::path::{Path, PathBuf};

use crate::common;
use crate::host_fixtures::{Bundle, MANIFEST_NAME};

use common::{LspFixture, LspWorkspace};
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::{ComposeContext, ComposeOptions, ComposeRequest, RequestSnapshot};
use serde_json::{Value, json};

const MEMBER: &str = "dm.expression.undeclared_member";

/// A `$state` that refuses every undeclared key, declaring the generated
/// fields and the template keys so a composed row passes it.
const CLOSED_STATE: &str = "$state:\n    $constraints: { closed: true }\n    name: string\n    id: string\n    index: number\n    count: number\n    is_first: boolean\n    is_last: boolean\n    seen: boolean\n    slug: string\n";

/// The template: `seen` asks whether the sentinel exists, so a rendered row
/// would put `sentinel.txt` in the observation's reads (and its watches).
const TEMPLATE: &str = "template:\n    seen: \"{{ file_exists('./sentinel.txt') }}\"\n    slug: \"{{ name }}-app\"\n";

fn roster(state: &str, list: &str) -> String {
    format!("kind: list\n{state}{TEMPLATE}list: {list}\n")
}

fn closed_roster() -> String {
    roster(CLOSED_STATE, "[WezTerm, Ghostty]")
}

fn open_roster() -> String {
    roster("", "[WezTerm, Ghostty]")
}

/// A document whose eligible `apps` property reads `call`, and whose body
/// maps the same call (`body` is the callback's body over `app`).
fn doc(call: &str, body: &str) -> String {
    format!("---\napps: \"{{{{ {call} }}}}\"\n---\n\n{{{{ map({call}, app => {body}) }}}}\n")
}

const CALL: &str = "load_data('./roster.yaml')";

// ── Fixture helpers ────────────────────────────────────────────────────────

/// A canonical workspace whose fixture `HOME` pre-approves `file_read`.
fn workspace_root(workspace: &LspWorkspace, file_read: &[&str]) -> PathBuf {
    let root = biscuit_file::canonicalize_simplified(workspace.path()).unwrap();
    write_user_config(&root, &permissions(file_read));
    root
}

fn permissions(file_read: &[&str]) -> String {
    if file_read.is_empty() {
        return "permissions:\n    file-read: []\n".to_string();
    }
    let list: String = file_read.iter().map(|entry| format!("        - \"{entry}\"\n")).collect();
    format!("permissions:\n    file-read:\n{list}")
}

fn write_user_config(root: &Path, text: &str) {
    write(root, "home/.darkmatter.yaml", text);
}

fn write(root: &Path, name: &str, text: &str) -> PathBuf {
    let path = root.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, text).unwrap();
    path
}

fn snapshot(root: &Path) -> RequestSnapshot {
    RequestSnapshot::new(root).with_home(Some(root.join("home")))
}

fn params(root: &Path) -> Value {
    let root_uri = url::Url::from_directory_path(root).unwrap();
    json!({
        "processId": null,
        "capabilities": {
            "workspace": { "didChangeWatchedFiles": { "dynamicRegistration": true, "relativePatternSupport": true } },
            "textDocument": {
                "hover": { "contentFormat": ["markdown"] },
                "completion": { "completionItem": { "snippetSupport": false } }
            }
        },
        "workspaceFolders": [ { "uri": root_uri.as_str(), "name": "lists" } ]
    })
}

fn uri(path: &Path) -> String {
    url::Url::from_file_path(path).unwrap().to_string()
}

fn open(fixture: &LspFixture, path: &Path, text: &str) {
    let language = if path.extension().is_some_and(|extension| extension == "md") { "markdown" } else { "yaml" };
    fixture.notify(
        "textDocument/didOpen",
        json!({ "textDocument": { "uri": uri(path), "languageId": language, "version": 1, "text": text } }),
    );
}

fn watched_change(fixture: &LspFixture, paths: &[&Path], kind: u32) {
    let changes: Vec<Value> = paths.iter().map(|path| json!({ "uri": uri(path), "type": kind })).collect();
    fixture.notify("workspace/didChangeWatchedFiles", json!({ "changes": changes }));
}

fn server<'w>(workspace: &'w LspWorkspace, root: &Path) -> LspFixture<'w> {
    let mut fixture = LspFixture::start_with_snapshot(workspace, snapshot(root));
    fixture.initialize(params(root));
    fixture
}

/// A server whose slot worker holds every job until it is released.
fn gated_server<'w>(workspace: &'w LspWorkspace, root: &Path) -> LspFixture<'w> {
    let mut fixture = LspFixture::start_with_slot_options(workspace, snapshot(root), true, None, None);
    fixture.initialize(params(root));
    fixture
}

/// Waits for the next installed slot job (a superseded or outdated result
/// is dropped and its refresh runs again), then returns `doc`'s latest
/// diagnostics.
fn settle(fixture: &mut LspFixture, doc: &Path) -> Vec<Value> {
    while !fixture.wait_for_slot_prepared() {}
    fixture.flush_server();
    fixture.wait_for_diagnostics(&uri(doc))
}

/// [`settle`] on a gated server: releases one job at a time until one
/// installs, returning whether each finished job installed.
fn settle_gated(fixture: &mut LspFixture, doc: &Path) -> (Vec<bool>, Vec<Value>) {
    let mut installed = Vec::new();
    loop {
        fixture.release_slot_job();
        installed.push(fixture.wait_for_slot_prepared());
        if installed.last() == Some(&true) {
            break;
        }
    }
    fixture.flush_server();
    (installed, fixture.wait_for_diagnostics(&uri(doc)))
}

fn open_and_observe(fixture: &mut LspFixture, doc: &Path, text: &str) -> Vec<Value> {
    open(fixture, doc, text);
    settle(fixture, doc)
}

fn with_code<'d>(diagnostics: &'d [Value], code: &str) -> Vec<&'d Value> {
    diagnostics.iter().filter(|diagnostic| crate::common::matches_event_code(diagnostic, code)).collect()
}

fn completion_labels(fixture: &mut LspFixture, doc: &Path, line: usize, character: usize) -> Vec<String> {
    let response = fixture.request(
        "textDocument/completion",
        json!({ "textDocument": { "uri": uri(doc) }, "position": { "line": line, "character": character } }),
    );
    let result = response.result.unwrap_or(Value::Null);
    let items = result.get("items").cloned().unwrap_or(result);
    items.as_array().map(|items| items.iter().filter_map(|item| item["label"].as_str().map(str::to_string)).collect()).unwrap_or_default()
}

/// The completion labels just after the last `needle` (which ends in `.`)
/// in `text`.
fn members_after(fixture: &mut LspFixture, doc: &Path, text: &str, needle: &str) -> Vec<String> {
    let at = text.rfind(needle).unwrap_or_else(|| panic!("no `{needle}`")) + needle.len();
    let line = text[..at].matches('\n').count();
    let character = at - text[..at].rfind('\n').map_or(0, |newline| newline + 1);
    completion_labels(fixture, doc, line, character)
}

/// The file names the slot watches cover so far.
fn slot_watch_patterns(fixture: &LspFixture) -> Vec<String> {
    fixture
        .buffered_server_requests()
        .iter()
        .filter(|request| request.method == "client/registerCapability")
        .flat_map(|request| request.params["registrations"].as_array().cloned().unwrap_or_default())
        .filter(|registration| registration["id"] == json!("dmls-schema-slot-watchers"))
        .flat_map(|registration| registration["registerOptions"]["watchers"].as_array().cloned().unwrap_or_default())
        .filter_map(|watcher| watcher["globPattern"]["pattern"].as_str().map(str::to_string))
        .collect()
}

/// The codes composing `text` as `root/name` fails with, sorted; empty
/// when it composes.
fn compose_codes(root: &Path, name: &str, text: &str) -> Vec<String> {
    let path = write(root, name, text);
    let options =
        ComposeOptions::new_with_context(ComposeContext::capture_for_content(root, "")).with_source_file(path.clone());
    let request = ComposeRequest::prepare(options, &snapshot(root)).expect("request");
    let error = match Markdown::try_from(path.as_path()).expect("document loads").compose_with(&request) {
        Ok(_) => return Vec::new(),
        Err(error) => error,
    };
    let mut codes: Vec<String> = darkmatter::markdown::compose::report_diagnostics::error_diagnostics(&error)
        .into_iter()
        .map(|record| record.code.clone())
        .collect();
    codes.sort();
    codes
}

// ── Typing from the declaration ────────────────────────────────────────────

/// A closed `$state` proves `app.slugg` undeclared, while the template key
/// `slug` and a generated field complete; nothing renders (the template's
/// sentinel read never happens), and the property holding the call gets no
/// value-based warning.
#[test]
fn a_closed_list_types_its_rows_and_proves_a_misspelling() {
    let workspace = LspWorkspace::new();
    let root = workspace_root(&workspace, &["./roster.yaml", "./sentinel.txt"]);
    write(&root, "roster.yaml", &closed_roster());
    write(&root, "sentinel.txt", "present\n");
    let doc_path = root.join("doc.md");
    let text = doc(CALL, "app.slugg");
    let mut fixture = server(&workspace, &root);
    let diagnostics = open_and_observe(&mut fixture, &doc_path, &text);

    let found = with_code(&diagnostics, MEMBER);
    assert_eq!(found.len(), 1, "{diagnostics:#?}");
    assert_eq!(found[0]["severity"], json!(2), "{:#?}", found[0]);
    assert!(found[0]["message"].as_str().unwrap().contains("slugg"), "{:#?}", found[0]);
    assert!(with_code(&diagnostics, "dm.expression.evaluation_failure").is_empty(), "{diagnostics:#?}");

    let labels = members_after(&mut fixture, &doc_path, &text, "app.");
    for member in ["app.slug", "app.seen", "app.name", "app.is_first"] {
        assert!(labels.iter().any(|label| label == member), "{member}: {labels:?}");
    }

    let watched = slot_watch_patterns(&fixture);
    assert!(watched.iter().any(|pattern| pattern == "roster.yaml"), "the list was read: {watched:?}");
    assert!(!watched.iter().any(|pattern| pattern == "sentinel.txt"), "no template ran: {watched:?}");
}

/// An open `$state` (here, none) still types the rows for completion but
/// never proves a member undeclared.
#[test]
fn an_open_list_completes_but_never_warns() {
    let workspace = LspWorkspace::new();
    let root = workspace_root(&workspace, &["./roster.yaml"]);
    write(&root, "roster.yaml", &open_roster());
    let doc_path = root.join("doc.md");
    let text = doc(CALL, "app.slugg");
    let mut fixture = server(&workspace, &root);
    let diagnostics = open_and_observe(&mut fixture, &doc_path, &text);
    assert!(with_code(&diagnostics, MEMBER).is_empty(), "{diagnostics:#?}");
    let labels = members_after(&mut fixture, &doc_path, &text, "app.");
    assert!(labels.iter().any(|label| label == "app.slug"), "{labels:?}");
}

/// A property that is the read itself types references to it: `apps`
/// completes with the rows' members.
#[test]
fn a_property_holding_the_read_is_typed_by_the_declaration() {
    let workspace = LspWorkspace::new();
    let root = workspace_root(&workspace, &["./roster.yaml"]);
    write(&root, "roster.yaml", &closed_roster());
    let doc_path = root.join("doc.md");
    let text = format!("---\napps: \"{{{{ ({CALL}) }}}}\"\n---\n\n{{{{ map(apps, a => a.name) }}}}\n");
    let mut fixture = server(&workspace, &root);
    open_and_observe(&mut fixture, &doc_path, &text);
    let labels = members_after(&mut fixture, &doc_path, &text, "a.");
    assert!(labels.iter().any(|label| label == "a.slug") && labels.iter().any(|label| label == "a.index"), "{labels:?}");
}

/// An explicit `as` owns its call's type even beside an uncontracted read
/// of the same list the declaration types; a literal `null` contract is no
/// contract, so the declaration types it.
#[test]
fn an_explicit_contract_owns_typing_and_a_null_one_does_not() {
    let workspace = LspWorkspace::new();
    let root = workspace_root(&workspace, &["./roster.yaml"]);
    write(&root, "roster.yaml", &closed_roster());
    let mut fixture = server(&workspace, &root);

    let typed = "load_data('./roster.yaml', '{ name: string, other: string }[]')";
    let doc_path = root.join("typed.md");
    let text = format!("---\napps: \"{{{{ {CALL} }}}}\"\n---\n\n{{{{ map({typed}, app => app.other) }}}}\n");
    let diagnostics = open_and_observe(&mut fixture, &doc_path, &text);
    assert!(with_code(&diagnostics, MEMBER).is_empty(), "{diagnostics:#?}");
    let labels = members_after(&mut fixture, &doc_path, &text, "app.");
    assert!(labels.iter().any(|label| label == "app.other"), "{labels:?}");
    assert!(!labels.iter().any(|label| label == "app.slug"), "the contract types it: {labels:?}");

    let nulled = "load_data('./roster.yaml', null)";
    let doc_path = root.join("nulled.md");
    let text = doc(nulled, "app.slugg");
    let diagnostics = open_and_observe(&mut fixture, &doc_path, &text);
    assert_eq!(with_code(&diagnostics, MEMBER).len(), 1, "{diagnostics:#?}");
}

/// The `loaddata` alias reads and is typed like `load_data`.
#[test]
fn the_alias_is_typed_too() {
    let workspace = LspWorkspace::new();
    let root = workspace_root(&workspace, &["./roster.yaml"]);
    write(&root, "roster.yaml", &closed_roster());
    let doc_path = root.join("doc.md");
    let text = doc("loaddata('./roster.yaml')", "app.slugg");
    let mut fixture = server(&workspace, &root);
    let diagnostics = open_and_observe(&mut fixture, &doc_path, &text);
    assert_eq!(with_code(&diagnostics, MEMBER).len(), 1, "{diagnostics:#?}");
}

/// A list with no rows still has a declaration to type its rows from.
#[test]
fn an_empty_list_is_still_typed() {
    let workspace = LspWorkspace::new();
    let root = workspace_root(&workspace, &["./roster.yaml"]);
    write(&root, "roster.yaml", &roster(CLOSED_STATE, "[]"));
    let doc_path = root.join("doc.md");
    let text = doc(CALL, "app.slugg");
    let mut fixture = server(&workspace, &root);
    let diagnostics = open_and_observe(&mut fixture, &doc_path, &text);
    assert_eq!(with_code(&diagnostics, MEMBER).len(), 1, "{diagnostics:#?}");
    let labels = members_after(&mut fixture, &doc_path, &text, "app.");
    assert!(labels.iter().any(|label| label == "app.slug"), "{labels:?}");
}

/// A template that fails when it runs (an undefined function) is never run
/// in the editor, so the list still types the call with no warning; an
/// explicit composition of the same document renders it and fails.
#[test]
fn an_unrenderable_list_types_in_the_editor_and_fails_to_compose() {
    let workspace = LspWorkspace::new();
    let root = workspace_root(&workspace, &["./roster.yaml"]);
    write(&root, "roster.yaml", "kind: list\ntemplate:\n    slug: \"{{ no_such_function(name) }}\"\nlist: [WezTerm]\n");
    let doc_path = root.join("doc.md");
    let text = doc(CALL, "app.slug");
    let mut fixture = server(&workspace, &root);
    let diagnostics = open_and_observe(&mut fixture, &doc_path, &text);
    assert!(diagnostics.iter().all(|diagnostic| diagnostic["severity"] != json!(1)), "{diagnostics:#?}");
    assert!(with_code(&diagnostics, "dm.expression.evaluation_failure").is_empty(), "{diagnostics:#?}");
    let labels = members_after(&mut fixture, &doc_path, &text, "app.");
    assert!(labels.iter().any(|label| label == "app.slug"), "{labels:?}");

    let codes = compose_codes(&root, "composed.md", &text);
    assert!(codes.iter().any(|code| code == "dm.list.template_expression"), "{codes:?}");
}

// ── What adds nothing ──────────────────────────────────────────────────────

/// A missing list adds no member warning and no row type; creating it (a
/// watch event for the missed candidate) types the call.
#[test]
fn a_missing_list_is_untyped_until_it_is_created() {
    let workspace = LspWorkspace::new();
    let root = workspace_root(&workspace, &["./roster.yaml"]);
    let doc_path = root.join("doc.md");
    let text = doc(CALL, "app.slugg");
    let mut fixture = server(&workspace, &root);
    let diagnostics = open_and_observe(&mut fixture, &doc_path, &text);
    assert!(with_code(&diagnostics, MEMBER).is_empty(), "{diagnostics:#?}");
    let labels = members_after(&mut fixture, &doc_path, &text, "app.");
    assert!(!labels.iter().any(|label| label == "app.slug"), "{labels:?}");

    let list = write(&root, "roster.yaml", &closed_roster());
    watched_change(&fixture, &[&list], 1);
    let diagnostics = settle(&mut fixture, &doc_path);
    assert_eq!(with_code(&diagnostics, MEMBER).len(), 1, "{diagnostics:#?}");
}

/// A list the permissions do not let the editor read adds nothing, with no
/// warning of any kind; approving it in the configuration types the call.
#[test]
fn a_denied_list_is_untyped_until_the_permission_changes() {
    let workspace = LspWorkspace::new();
    let root = workspace_root(&workspace, &[]);
    write(&root, "roster.yaml", &closed_roster());
    let doc_path = root.join("doc.md");
    let text = doc(CALL, "app.slugg");
    let mut fixture = server(&workspace, &root);
    let diagnostics = open_and_observe(&mut fixture, &doc_path, &text);
    assert!(with_code(&diagnostics, MEMBER).is_empty(), "{diagnostics:#?}");
    assert!(with_code(&diagnostics, "dm.expression.evaluation_failure").is_empty(), "{diagnostics:#?}");

    write_user_config(&root, &permissions(&["./roster.yaml"]));
    let config = root.join("home").join(".darkmatter.yaml");
    watched_change(&fixture, &[&config], 2);
    fixture.notify("workspace/didChangeConfiguration", json!({ "settings": {} }));
    let diagnostics = settle(&mut fixture, &doc_path);
    assert_eq!(with_code(&diagnostics, MEMBER).len(), 1, "{diagnostics:#?}");
}

/// Before the first observation installs, the call is untyped.
#[test]
fn nothing_is_typed_before_the_observation_installs() {
    let workspace = LspWorkspace::new();
    let root = workspace_root(&workspace, &["./roster.yaml"]);
    write(&root, "roster.yaml", &closed_roster());
    let doc_path = root.join("doc.md");
    let text = doc(CALL, "app.slugg");
    let mut fixture = gated_server(&workspace, &root);
    open(&fixture, &doc_path, &text);
    fixture.round_trip();
    let labels = members_after(&mut fixture, &doc_path, &text, "app.");
    assert!(!labels.iter().any(|label| label == "app.slug"), "loading: {labels:?}");
    let diagnostics = fixture.wait_for_diagnostics(&uri(&doc_path));
    assert!(with_code(&diagnostics, MEMBER).is_empty(), "loading: {diagnostics:#?}");

    let (_, diagnostics) = settle_gated(&mut fixture, &doc_path);
    assert_eq!(with_code(&diagnostics, MEMBER).len(), 1, "{diagnostics:#?}");
}

// ── Freshness ──────────────────────────────────────────────────────────────

/// Editing the list file from closed to open withdraws the warning.
#[test]
fn an_edited_list_file_refreshes_the_facts() {
    let workspace = LspWorkspace::new();
    let root = workspace_root(&workspace, &["./roster.yaml"]);
    let list = write(&root, "roster.yaml", &closed_roster());
    let doc_path = root.join("doc.md");
    let text = doc(CALL, "app.slugg");
    let mut fixture = server(&workspace, &root);
    let diagnostics = open_and_observe(&mut fixture, &doc_path, &text);
    assert_eq!(with_code(&diagnostics, MEMBER).len(), 1, "{diagnostics:#?}");

    std::fs::write(&list, open_roster()).unwrap();
    watched_change(&fixture, &[&list], 2);
    let diagnostics = settle(&mut fixture, &doc_path);
    assert!(with_code(&diagnostics, MEMBER).is_empty(), "{diagnostics:#?}");
}

/// A job dispatched before an open buffer replaced the list read the old
/// (closed) text: its result is outdated and never installs, and the
/// warning it would carry is never published again; the refresh reads the
/// buffer (open).
#[test]
fn a_stale_result_is_not_reintroduced_after_a_buffer_replaces_the_list() {
    let workspace = LspWorkspace::new();
    let root = workspace_root(&workspace, &["./roster.yaml"]);
    let list = write(&root, "roster.yaml", &closed_roster());
    let doc_path = root.join("doc.md");
    let text = doc(CALL, "app.slugg");
    let mut fixture = gated_server(&workspace, &root);
    open(&fixture, &doc_path, &text);
    fixture.round_trip();
    let (_, diagnostics) = settle_gated(&mut fixture, &doc_path);
    assert_eq!(with_code(&diagnostics, MEMBER).len(), 1, "{diagnostics:#?}");

    // A document edit demands a job, held, over the closed file.
    fixture.notify(
        "textDocument/didChange",
        json!({ "textDocument": { "uri": uri(&doc_path), "version": 2 }, "contentChanges": [ { "text": format!("{text}\n") } ] }),
    );
    fixture.round_trip();
    open(&fixture, &list, &open_roster());
    fixture.round_trip();
    let labels = members_after(&mut fixture, &doc_path, &text, "app.");
    assert!(!labels.iter().any(|label| label == "app.slug"), "stale, withheld: {labels:?}");

    let (installed, diagnostics) = settle_gated(&mut fixture, &doc_path);
    assert!(with_code(&diagnostics, MEMBER).is_empty(), "{installed:?} {diagnostics:#?}");
    let labels = members_after(&mut fixture, &doc_path, &text, "app.");
    assert!(labels.iter().any(|label| label == "app.slug"), "the buffer types it: {labels:?}");
    fixture.flush_server();
    for diagnostics in std::iter::from_fn(|| fixture.take_buffered_diagnostics(&uri(&doc_path))) {
        let diagnostics = diagnostics["diagnostics"].as_array().cloned().unwrap_or_default();
        assert!(with_code(&diagnostics, MEMBER).is_empty(), "never reintroduced: {diagnostics:#?}");
    }
}

// ── Registered list kinds ──────────────────────────────────────────────────

const CREW_PATH: &str = "schemas/crew.yaml";

/// A format 4 `crew` list kind whose host execution key is `key`.
fn crew_kind(key: &str) -> String {
    format!(
        "kind: yaml-schema\n$schema:\n    kind: literal(crew; required)\n    members: \"(string | {{ name: string(required) }})[](required)\"\nlist-rendering:\n    rows-property: members\n    execution-keys: [{key}]\n    reserved-keys: []\n    execution-only-keys: []\n    reserved-template-keys: [{key}]\n"
    )
}

fn crew_bundle(key: &str) -> Bundle {
    Bundle::acme().with_format(4).with_file(CREW_PATH, &crew_kind(key))
}

/// A registered list kind is recognized in the observation, and replacing
/// the registration (its execution key renamed) refreshes the facts.
#[test]
fn a_registration_replacement_refreshes_a_registered_list_kind() {
    let workspace = LspWorkspace::new();
    let root = biscuit_file::canonicalize_simplified(workspace.path()).unwrap();
    for dir in [".git/objects", ".git/refs/heads"] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
    }
    std::fs::write(root.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    write_user_config(
        &root,
        "register:\n    - ./host/darkmatter-host.yaml\npermissions:\n    file-read:\n        - \"./crew.yaml\"\n",
    );
    let host = root.join("home/host");
    crew_bundle("prompt").write_to(&host);
    write(&root, "crew.yaml", "kind: crew\nmembers: [ada, bo]\n");
    let doc_path = root.join("doc.md");
    let text = doc("load_data('./crew.yaml')", "app.name");
    let mut fixture = server(&workspace, &root);
    open_and_observe(&mut fixture, &doc_path, &text);
    let labels = members_after(&mut fixture, &doc_path, &text, "app.");
    assert!(labels.iter().any(|label| label == "app.prompt"), "{labels:?}");
    assert!(labels.iter().any(|label| label == "app.is_last"), "{labels:?}");

    crew_bundle("agent").write_to(&host);
    let manifest = host.join(MANIFEST_NAME);
    let member = host.join(CREW_PATH);
    watched_change(&fixture, &[&manifest, &member], 2);
    settle(&mut fixture, &doc_path);
    let labels = members_after(&mut fixture, &doc_path, &text, "app.");
    assert!(labels.iter().any(|label| label == "app.agent"), "{labels:?}");
    assert!(!labels.iter().any(|label| label == "app.prompt"), "{labels:?}");
}

/// A schema-root definition of the kind (without list metadata) shadows the
/// registered list kind in the observation as in composition: no host list
/// facts are offered while it exists, and removing it refreshes the
/// decision, whose inputs the observation watched.
#[test]
fn a_shadowed_list_kind_offers_no_list_facts_until_the_shadow_is_removed() {
    let workspace = LspWorkspace::new();
    let root = biscuit_file::canonicalize_simplified(workspace.path()).unwrap();
    for dir in [".git/objects", ".git/refs/heads"] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
    }
    std::fs::write(root.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    write_user_config(
        &root,
        "register:\n    - ./host/darkmatter-host.yaml\npermissions:\n    file-read:\n        - \"./crew.yaml\"\n        - \"./schemas/crew.yaml\"\n",
    );
    crew_bundle("prompt").write_to(&root.join("home/host"));
    write(&root, "crew.yaml", "kind: crew\nmembers: [ada]\n");
    let shadow = write(
        &root,
        "schemas/crew.yaml",
        "kind: yaml-schema\n$schema:\n    kind: literal(crew; required)\n    members: unknown[]\n",
    );
    let doc_path = root.join("doc.md");
    let text = doc("load_data('./crew.yaml')", "app.name");
    let mut fixture = server(&workspace, &root);
    open_and_observe(&mut fixture, &doc_path, &text);
    let labels = members_after(&mut fixture, &doc_path, &text, "app.");
    for host_field in ["app.prompt", "app.is_last", "app.slug"] {
        assert!(!labels.iter().any(|label| label == host_field), "{host_field} while shadowed: {labels:?}");
    }

    std::fs::remove_file(&shadow).unwrap();
    watched_change(&fixture, &[&shadow], 3);
    settle(&mut fixture, &doc_path);
    let labels = members_after(&mut fixture, &doc_path, &text, "app.");
    assert!(labels.iter().any(|label| label == "app.prompt"), "{labels:?}");
    assert!(labels.iter().any(|label| label == "app.is_last"), "{labels:?}");
}

/// A registered list written with the built-in `list:` rows key (Claudine's
/// retired `kind: sequence` form) publishes one `dm.list.invalid_root` at
/// that key advising both edits, and no generic missing-`members` problem.
#[test]
fn rows_under_list_in_a_registered_list_kind_publish_the_migration_at_the_key() {
    let workspace = LspWorkspace::new();
    let root = biscuit_file::canonicalize_simplified(workspace.path()).unwrap();
    for dir in [".git/objects", ".git/refs/heads"] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
    }
    std::fs::write(root.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    write_user_config(&root, "register:\n    - ./host/darkmatter-host.yaml\n");
    crew_bundle("prompt").write_to(&root.join("home/host"));
    let text = "kind: crew\nlist: [ada]\n";
    let path = write(&root, "crew.yaml", text);
    let mut fixture = server(&workspace, &root);
    open(&fixture, &path, text);
    fixture.flush_server();
    let diagnostics = fixture.wait_for_diagnostics(&uri(&path));
    let [record] = with_code(&diagnostics, "dm.list.invalid_root")[..] else {
        panic!("one record: {diagnostics:#?}");
    };
    assert_eq!(record["range"]["start"], json!({ "line": 1, "character": 0 }), "{diagnostics:#?}");
    let message = record["message"].as_str().unwrap_or_default();
    assert!(message.contains("Rename `list:` to `members:`") && message.contains("set `kind: list`"), "{message}");
    assert!(with_code(&diagnostics, "parameters/missing").is_empty(), "{diagnostics:#?}");
}
