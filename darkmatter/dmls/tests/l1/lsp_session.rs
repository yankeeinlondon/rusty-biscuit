//! Level-1 integration tests: full LSP conversations over an in-memory
//! connection pair (`lsp_server::Connection::memory()`), driven by the shared
//! [`common::LspFixture`].
//!
//! These sessions are in-memory (no real terminal, PTY, or network resource),
//! so they run in the standard `just test` gate with no terminal harness.

use crate::common;

use std::time::Duration;

use common::{LspFixture, LspWorkspace, TeardownEvent};
use dmls::overlay::expressions;
use lsp_server::{RequestId, Response};
use serde_json::{Value, json};

/// A minimal repository Git discovery accepts, without running `git`.
fn init_repository(root: &std::path::Path) {
    std::fs::create_dir_all(root.join(".git/objects")).unwrap();
    std::fs::create_dir_all(root.join(".git/refs/heads")).unwrap();
    std::fs::write(root.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    std::fs::write(
        root.join(".git/config"),
        "[core]\n\trepositoryformatversion = 0\n\tbare = false\n",
    )
    .unwrap();
}

fn neovim_like_initialize_params(root: &std::path::Path) -> Value {
    let root_uri = url::Url::from_directory_path(root).unwrap();
    json!({
        "processId": null,
        "clientInfo": { "name": "Neovim", "version": "0.11.0" },
        "capabilities": {
            "general": { "positionEncodings": ["utf-8", "utf-16", "utf-32"] },
            "workspace": { "configuration": true },
            "textDocument": { "foldingRange": { "lineFoldingOnly": true } }
        },
        "workspaceFolders": [
            { "uri": root_uri.as_str(), "name": "scratch" }
        ]
    })
}

fn watched_initialize_params(root: &std::path::Path) -> Value {
    let mut params = neovim_like_initialize_params(root);
    params["clientInfo"] = json!({ "name": "Watched Client", "version": "1.0" });
    params["capabilities"]["workspace"]["didChangeWatchedFiles"] =
        json!({ "dynamicRegistration": true });
    params
}

#[test]
fn initialize_open_change_shutdown() {
    let workspace = LspWorkspace::new();
    std::fs::write(
        workspace.path().join(".dmls.toml"),
        "[schema]\nslow_validation_ms = 150\n",
    )
    .unwrap();

    let mut fixture = LspFixture::start(&workspace);
    let result = fixture.initialize(neovim_like_initialize_params(workspace.path()));

    // Negotiation: first client-offered encoding DMLS supports.
    assert_eq!(result["capabilities"]["positionEncoding"], json!("utf-8"));
    // Full document sync with open/close.
    assert_eq!(
        result["capabilities"]["textDocumentSync"]["change"],
        json!(1)
    );
    assert_eq!(
        result["capabilities"]["textDocumentSync"]["openClose"],
        json!(true)
    );
    assert_eq!(result["serverInfo"]["name"], json!("dmls"));

    // Open → change → close a scratch document (full-sync lifecycle).
    let doc_uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    fixture.notify(
        "textDocument/didOpen",
        json!({
            "textDocument": {
                "uri": doc_uri.as_str(),
                "languageId": "markdown",
                "version": 1,
                "text": "---\ntitle: Scratch\n---\n\n# Hello\n"
            }
        }),
    );
    fixture.notify(
        "textDocument/didChange",
        json!({
            "textDocument": { "uri": doc_uri.as_str(), "version": 2 },
            "contentChanges": [ { "text": "# Hello 💡\n" } ]
        }),
    );
    fixture.notify(
        "textDocument/didSave",
        json!({ "textDocument": { "uri": doc_uri.as_str() } }),
    );
    fixture.notify(
        "textDocument/didClose",
        json!({ "textDocument": { "uri": doc_uri.as_str() } }),
    );

    // Configuration reload path stays alive mid-session.
    fixture.notify(
        "workspace/didChangeConfiguration",
        json!({ "settings": { "dmls": { "schema": { "strict": true } } } }),
    );

    // Hover is implemented now; the document was just closed, so it answers a
    // successful null (not MethodNotFound, not a hang).
    let response = fixture.request(
        "textDocument/hover",
        json!({
            "textDocument": { "uri": doc_uri.as_str() },
            "position": { "line": 0, "character": 0 }
        }),
    );
    assert!(
        response.error.is_none(),
        "hover must not error: {:?}",
        response.error
    );
    assert_eq!(response.result, Some(Value::Null));

    // A genuinely unimplemented method still answers MethodNotFound. Range
    // formatting is explicitly post-v1 (only whole-document formatting ships).
    let response = fixture.request(
        "textDocument/rangeFormatting",
        json!({
            "textDocument": { "uri": doc_uri.as_str() },
            "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 0, "character": 0 } },
            "options": { "tabSize": 2, "insertSpaces": true }
        }),
    );
    assert_eq!(
        response.error.expect("rangeFormatting unimplemented").code,
        -32601
    );

    fixture.shutdown();
}

#[test]
fn default_negotiation_is_utf16() {
    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start(&workspace);
    let result = fixture.initialize(json!({
        "processId": null,
        "capabilities": {}
    }));
    assert_eq!(result["capabilities"]["positionEncoding"], json!("utf-16"));
    fixture.shutdown();
}

const DOC_A: &str = "---\ntitle: A\n---\n\n# Overview\n\nSee [top](#overview) and [b](b.md#target) and [missing](nope.md).\n\n## Details\n\n- one\n- two\n";
const DOC_B: &str = "# Target\n";

fn open(fixture: &LspFixture<'_>, uri: &str, text: &str) {
    fixture.notify(
        "textDocument/didOpen",
        json!({
            "textDocument": {
                "uri": uri,
                "languageId": "markdown",
                "version": 1,
                "text": text
            }
        }),
    );
}

/// The `dm.schema.prepare` diagnostics on a consumer whose `$schema` names a
/// YAML file with no `$schema` property, after checking that the retired
/// missing-envelope advisory is never emitted.
fn no_schema_property_errors<'a>(diagnostics: &'a [Value], file: &str) -> Vec<&'a Value> {
    assert!(
        diagnostics
            .iter()
            .all(|diagnostic| !crate::common::matches_event_code(diagnostic, "schema/missing")),
        "the loader no longer emits the missing-envelope advisory: {diagnostics:?}"
    );
    diagnostics
        .iter()
        .filter(|diagnostic| {
            crate::common::matches_event_code(diagnostic, "dm.schema.prepare")
                && diagnostic["message"].as_str().is_some_and(|message| {
                    message.contains(&format!(
                        "{file}` is not a valid schema definition: it has no `$schema` property"
                    ))
                })
        })
        .collect()
}

#[test]
fn bare_sidecar_without_schema_property_errors_on_consumer_and_tracks_dependency_changes() {
    let workspace = LspWorkspace::new();
    let sidecar_path = workspace.path().join("schema.yaml");
    let document_path = workspace.path().join("doc.md");
    let bare_sidecar = "source_marker: string(required)\nspec: 'file(eager; required)'\ncaller_spec: 'file(eager; required)'\n";
    let enveloped_sidecar = "$schema:\n  source_marker: string(required)\n  spec: 'file(eager; required)'\n  caller_spec: 'file(eager; required)'\n";
    let document = "---\n$schema: ./schema.yaml\ntitle: Hello\n---\nBody\n";
    std::fs::write(&sidecar_path, bare_sidecar).unwrap();
    std::fs::write(&document_path, document).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let document_uri = url::Url::from_file_path(&document_path).unwrap();
    let sidecar_uri = url::Url::from_file_path(&sidecar_path).unwrap();
    open(&fixture, document_uri.as_str(), document);

    let initial = fixture.wait_for_diagnostics(document_uri.as_str());
    let errors = no_schema_property_errors(&initial, "schema.yaml");
    assert_eq!(errors.len(), 1, "consumer diagnostics: {initial:?}");
    let error = errors[0];
    assert_eq!(error["source"], json!("darkmatter.schema"));
    assert_eq!(error["severity"], json!(1));
    assert_eq!(
        error["range"],
        json!({
            "start": { "line": 1, "character": 9 },
            "end": { "line": 1, "character": 22 }
        })
    );
    assert!(
        error["message"]
            .as_str()
            .unwrap()
            .contains(&sidecar_path.display().to_string()),
        "error message: {}",
        error["message"]
    );

    open(&fixture, sidecar_uri.as_str(), bare_sidecar);
    let sidecar_diagnostics = fixture.wait_for_diagnostics(sidecar_uri.as_str());
    assert!(
        no_schema_property_errors(&sidecar_diagnostics, "schema.yaml").is_empty(),
        "the error belongs only to the consuming Markdown document: {sidecar_diagnostics:?}"
    );
    fixture.notify(
        "textDocument/didClose",
        json!({ "textDocument": { "uri": sidecar_uri.as_str() } }),
    );
    fixture.flush_server();
    while fixture
        .take_buffered_diagnostics(document_uri.as_str())
        .is_some()
    {}

    std::fs::write(&sidecar_path, enveloped_sidecar).unwrap();
    fixture.notify(
        "textDocument/didSave",
        json!({ "textDocument": { "uri": document_uri.as_str() } }),
    );
    let corrected = fixture.wait_for_diagnostics(document_uri.as_str());
    assert!(
        corrected
            .iter()
            .all(|diagnostic| !crate::common::matches_event_code(diagnostic, "dm.schema.prepare")),
        "correcting the sidecar must clear the error: {corrected:?}"
    );

    std::fs::write(&sidecar_path, bare_sidecar).unwrap();
    fixture.notify(
        "textDocument/didSave",
        json!({ "textDocument": { "uri": document_uri.as_str() } }),
    );
    let restored = fixture.wait_for_diagnostics(document_uri.as_str());
    assert_eq!(
        no_schema_property_errors(&restored, "schema.yaml").len(),
        1,
        "the error must return once after a repeated read/write/read: {restored:?}"
    );

    fixture.shutdown();
}

#[test]
fn bare_sidecar_rejection_reports_once_for_root_union_and_rejects_raw_yaml_json_schema() {
    let workspace = LspWorkspace::new();
    let bare_path = workspace.path().join("bare.yaml");
    let raw_path = workspace.path().join("raw.yaml");
    let union_path = workspace.path().join("union.md");
    let raw_document_path = workspace.path().join("raw.md");
    let bare = "source_marker: string(required)\nspec: 'file(eager; required)'\ncaller_spec: 'file(eager; required)'\n";
    let raw = "type: object\nproperties:\n  title:\n    type: string\n";
    let union_document =
        "---\n$schema:\n  - ./bare.yaml\n  - ./bare.yaml\ntitle: Hello\n---\nBody\n";
    let raw_document = "---\n$schema: ./raw.yaml\ntitle: Hello\n---\nBody\n";
    std::fs::write(&bare_path, bare).unwrap();
    std::fs::write(&raw_path, raw).unwrap();
    std::fs::write(&union_path, union_document).unwrap();
    std::fs::write(&raw_document_path, raw_document).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let union_uri = url::Url::from_file_path(&union_path).unwrap();
    open(&fixture, union_uri.as_str(), union_document);
    let union_diagnostics = fixture.wait_for_diagnostics(union_uri.as_str());
    assert_eq!(
        no_schema_property_errors(&union_diagnostics, "bare.yaml").len(),
        1,
        "duplicate reference arms must produce one error: {union_diagnostics:?}"
    );

    // Raw JSON Schema keywords in YAML no longer make a file loadable: with no
    // `$schema` property it is rejected like any other bare mapping.
    let raw_uri = url::Url::from_file_path(&raw_document_path).unwrap();
    open(&fixture, raw_uri.as_str(), raw_document);
    let raw_diagnostics = fixture.wait_for_diagnostics(raw_uri.as_str());
    assert_eq!(
        no_schema_property_errors(&raw_diagnostics, "raw.yaml").len(),
        1,
        "raw YAML JSON Schema must be rejected: {raw_diagnostics:?}"
    );

    fixture.shutdown();
}

/// Requests `textDocument/hover` at `(line, character)` and returns the rendered
/// Markdown body (empty string on a null hover). Collapses the request +
/// `contents.value` extraction that hover assertions would otherwise repeat.
fn hover_markup(fixture: &mut LspFixture<'_>, uri: &str, line: u32, character: u32) -> String {
    hover_value(fixture, uri, line, character)["contents"]["value"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

/// The whole `textDocument/hover` result, for assertions that also pin the
/// response `range` (the source span the hover was anchored to).
fn hover_value(fixture: &mut LspFixture<'_>, uri: &str, line: u32, character: u32) -> Value {
    fixture
        .request(
            "textDocument/hover",
            json!({
                "textDocument": { "uri": uri },
                "position": { "line": line, "character": character }
            }),
        )
        .result
        .expect("hover result")
}

#[test]
fn layer0_provider_round_trips() {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("a.md"), DOC_A).unwrap();
    std::fs::write(workspace.path().join("b.md"), DOC_B).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));

    let a_uri = url::Url::from_file_path(workspace.path().join("a.md")).unwrap();
    let b_uri = url::Url::from_file_path(workspace.path().join("b.md")).unwrap();
    // Open both buffers so the graph holds them regardless of startup timing.
    open(&fixture, b_uri.as_str(), DOC_B);
    open(&fixture, a_uri.as_str(), DOC_A);

    // documentSymbol: Overview (H1) with Details (H2) nested inside it.
    let symbols = fixture
        .request(
            "textDocument/documentSymbol",
            json!({ "textDocument": { "uri": a_uri.as_str() } }),
        )
        .result
        .expect("symbols");
    let symbols = symbols.as_array().expect("nested symbols");
    assert_eq!(symbols.len(), 1);
    assert_eq!(symbols[0]["name"], json!("Overview"));
    assert_eq!(symbols[0]["children"][0]["name"], json!("Details"));

    // definition on `[b](b.md#target)` → a location in b.md.
    let definition = fixture
        .request(
            "textDocument/definition",
            json!({
                "textDocument": { "uri": a_uri.as_str() },
                "position": { "line": 6, "character": 30 }
            }),
        )
        .result
        .expect("definition");
    let locations = definition.as_array().expect("definition array");
    assert_eq!(locations.len(), 1);
    assert!(
        locations[0]["uri"].as_str().unwrap().ends_with("b.md"),
        "definition should point at b.md: {:?}",
        locations[0]
    );

    // references on the self-anchor link `[top](#overview)` → the link itself.
    let references = fixture
        .request(
            "textDocument/references",
            json!({
                "textDocument": { "uri": a_uri.as_str() },
                "position": { "line": 6, "character": 12 },
                "context": { "includeDeclaration": false }
            }),
        )
        .result
        .expect("references");
    assert!(
        !references.as_array().unwrap().is_empty(),
        "expected backlinks"
    );

    // documentLink: at least the three in-body links resolve to targets.
    let links = fixture
        .request(
            "textDocument/documentLink",
            json!({ "textDocument": { "uri": a_uri.as_str() } }),
        )
        .result
        .expect("links");
    assert!(links.as_array().unwrap().len() >= 2);

    // foldingRange: frontmatter fold present (line 0 → 2).
    let folds = fixture
        .request(
            "textDocument/foldingRange",
            json!({ "textDocument": { "uri": a_uri.as_str() } }),
        )
        .result
        .expect("folds");
    let folds = folds.as_array().expect("fold array");
    assert!(
        folds.iter().any(|f| f["startLine"] == json!(0)),
        "expected a frontmatter fold at line 0: {folds:?}"
    );

    // completion: anchor completion after `b.md#` offers b.md's heading slug.
    let completions = fixture
        .request(
            "textDocument/completion",
            json!({
                "textDocument": { "uri": a_uri.as_str() },
                "position": { "line": 6, "character": 34 }
            }),
        )
        .result
        .expect("completions");
    let items = completions.as_array().expect("completion array");
    assert!(
        items.iter().any(|item| item["label"] == json!("target")),
        "expected `target` anchor completion: {items:?}"
    );

    // hover on `[b](b.md#target)` previews b.md's title/heading.
    let hover = fixture
        .request(
            "textDocument/hover",
            json!({
                "textDocument": { "uri": a_uri.as_str() },
                "position": { "line": 6, "character": 30 }
            }),
        )
        .result
        .expect("hover");
    assert!(
        hover["contents"]["value"]
            .as_str()
            .unwrap()
            .contains("Target"),
        "hover should mention the target: {hover:?}"
    );

    fixture.shutdown();
}

#[test]
fn broken_link_diagnostic_updates_on_edit() {
    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));

    let uri = url::Url::from_file_path(workspace.path().join("notes.md")).unwrap();
    // A same-document anchor (resolves) plus a broken relative path.
    open(
        &fixture,
        uri.as_str(),
        "# Heading\n\n[ok](#heading) and [bad](nope.md)\n",
    );

    let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
    assert_eq!(
        diagnostics.len(),
        1,
        "expected one broken-link diagnostic: {diagnostics:?}"
    );
    assert_eq!(diagnostics[0]["code"], json!("link/missing-file"));
    assert_eq!(diagnostics[0]["source"], json!("darkmatter.links"));

    // Fix the broken link; diagnostics clear.
    fixture.notify(
        "textDocument/didChange",
        json!({
            "textDocument": { "uri": uri.as_str(), "version": 2 },
            "contentChanges": [ { "text": "# Heading\n\n[ok](#heading) and [good](#heading)\n" } ]
        }),
    );
    let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
    assert!(
        diagnostics.is_empty(),
        "diagnostics should clear: {diagnostics:?}"
    );

    fixture.shutdown();
}

#[test]
fn server_rescan_fallback_tracks_unopened_files_on_save() {
    // Spec acceptance criterion 2 for watcher-less clients: a ServerRescan
    // client (Neovim-on-Linux shape — no reliable file watcher) must still see
    // an unopened file's create/delete. Its only trigger is a save, so a
    // `didSave` drives a workspace rescan that reconciles the graph.
    let workspace = LspWorkspace::new();
    let a_path = workspace.path().join("a.md");
    let b_path = workspace.path().join("b.md");
    let a_text = "# A\n\n[to b](b.md)\n";
    // a.md links to b.md, which does not exist yet.
    std::fs::write(&a_path, a_text).unwrap();

    // Advertise workDoneProgress so the test can wait for the startup disk walk
    // to finish; otherwise the background scan could adopt b.md itself and mask
    // the save-driven rescan under test. Neovim's keyed defaults still select
    // `ServerRescan` regardless of the progress capability.
    let mut init = neovim_like_initialize_params(workspace.path());
    init["capabilities"]["window"] = json!({ "workDoneProgress": true });

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(init);
    fixture.wait_for_startup_complete();

    let a_uri = url::Url::from_file_path(&a_path).unwrap();
    open(&fixture, a_uri.as_str(), a_text);

    // The unopened, absent b.md makes the link broken.
    let diagnostics = fixture.wait_for_diagnostics(a_uri.as_str());
    assert!(
        diagnostics
            .iter()
            .any(|d| crate::common::matches_event_code(d, "link/missing-file")),
        "expected a broken-link diagnostic while b.md is absent: {diagnostics:?}"
    );

    // Create b.md on disk (never opened) and save a.md: the rescan adopts it and
    // the link resolves.
    std::fs::write(&b_path, "# B\n").unwrap();
    fixture.notify(
        "textDocument/didSave",
        json!({ "textDocument": { "uri": a_uri.as_str() } }),
    );
    let diagnostics = fixture.wait_for_diagnostics(a_uri.as_str());
    assert!(
        diagnostics.is_empty(),
        "creating b.md on disk should clear the broken link after a save: {diagnostics:?}"
    );

    // Delete b.md and save again: the rescan drops it and the link breaks anew.
    std::fs::remove_file(&b_path).unwrap();
    fixture.notify(
        "textDocument/didSave",
        json!({ "textDocument": { "uri": a_uri.as_str() } }),
    );
    let diagnostics = fixture.wait_for_diagnostics(a_uri.as_str());
    assert!(
        diagnostics
            .iter()
            .any(|d| crate::common::matches_event_code(d, "link/missing-file")),
        "deleting b.md on disk should re-break the link after a save: {diagnostics:?}"
    );

    fixture.shutdown();
}

/// Whether `diagnostic` is the skipped-trigger warning DMLS publishes on the
/// trigger file named `trigger_file_name`.
fn is_invalid_trigger_warning(diagnostic: &Value, trigger_file_name: &str) -> bool {
    crate::common::matches_event_code(diagnostic, "dm.schema.invalid_trigger")
        && diagnostic["severity"] == json!(2)
        && diagnostic["source"] == json!("darkmatter.schema")
        && diagnostic["message"].as_str().is_some_and(|message| {
            message.starts_with("ignoring invalid schema trigger ")
                && message.contains(trigger_file_name)
        })
}

/// A trigger whose payload disappears is skipped, not retained: the consumer
/// loses the trigger's property and the open envelope gets one warning.
#[test]
fn trigger_payload_failure_drops_the_trigger_and_warns_on_the_envelope() {
    let workspace = LspWorkspace::new();
    // A repository, so the open envelope's own context has the workspace as
    // its tree root and `schemas/` as a schema root: its refresh reports the
    // failed scan itself rather than waiting for the consumer's transition.
    init_repository(workspace.path());
    let schemas = workspace.path().join("schemas");
    std::fs::create_dir(&schemas).unwrap();
    std::fs::write(
        workspace.path().join(".dmls.toml"),
        "[schema]\nstrict = true\n",
    )
    .unwrap();
    let envelope_path = schemas.join("prompt.trigger.yaml");
    let payload_path = schemas.join("prompt.yaml");
    let document_path = workspace.path().join("prompt.md");
    let envelope =
        "kind: schema-trigger\nmatch:\n  prompt: string(required)\n$schema: prompt.yaml\n";
    let payload = "$schema:\n  model: string(required)\n";
    let document = "---\nprompt: hello\n---\n\nBody\n";
    std::fs::write(&envelope_path, envelope).unwrap();
    std::fs::write(&payload_path, payload).unwrap();
    std::fs::write(&document_path, document).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let envelope_uri = url::Url::from_file_path(&envelope_path).unwrap();
    let document_uri = url::Url::from_file_path(&document_path).unwrap();
    open(&fixture, envelope_uri.as_str(), envelope);
    let initial_envelope = fixture.wait_for_diagnostics(envelope_uri.as_str());
    assert!(
        initial_envelope.is_empty(),
        "valid envelope diagnostics: {initial_envelope:?}"
    );
    open(&fixture, document_uri.as_str(), document);

    let initial = fixture.wait_for_diagnostics(document_uri.as_str());
    assert!(
        initial.iter().any(|diagnostic| {
            crate::common::matches_event_code(diagnostic, "parameters/missing")
                && diagnostic["message"]
                    .as_str()
                    .is_some_and(|message| message.contains("model"))
        }),
        "the trigger must initially contribute its required property: {initial:?}"
    );
    // Drop what opening the consumer may have published for the envelope,
    // so the wait below reads a post-save publication.
    fixture.flush_server();
    while fixture.take_buffered_diagnostics(envelope_uri.as_str()).is_some() {}

    std::fs::remove_file(&payload_path).unwrap();
    fixture.notify(
        "textDocument/didSave",
        json!({ "textDocument": { "uri": envelope_uri.as_str() } }),
    );

    let envelope_diagnostics = fixture.wait_for_diagnostics(envelope_uri.as_str());
    assert_eq!(
        envelope_diagnostics
            .iter()
            .filter(|diagnostic| is_invalid_trigger_warning(diagnostic, "prompt.trigger.yaml"))
            .count(),
        1,
        "the skipping scan must publish exactly one invalid-trigger warning on the envelope: \
         {envelope_diagnostics:?}"
    );
    assert!(
        !envelope_diagnostics
            .iter()
            .any(|diagnostic| {
                crate::common::matches_event_code(diagnostic, "dm.schema.prepare")
                    && diagnostic["severity"] == json!(1)
            }),
        "a parseable envelope must not carry a schema-load error: {envelope_diagnostics:?}"
    );

    let dropped = latest_diagnostics(&mut fixture, document_uri.as_str());
    assert!(
        !requires_model(&dropped),
        "the skipped trigger's property must no longer apply to the consumer: {dropped:?}"
    );

    fixture.shutdown();
}

/// Removing an unopened trigger's payload publishes a file-level
/// invalid-trigger warning on the envelope and drops the trigger from its
/// consumer; restoring the payload clears the warning and the trigger applies
/// again.
fn closed_trigger_envelope_diagnostic_round_trip(client_watched: bool) {
    let workspace = LspWorkspace::new();
    let schemas = workspace.path().join("schemas");
    std::fs::create_dir(&schemas).unwrap();
    std::fs::write(
        workspace.path().join(".dmls.toml"),
        "[schema]\nstrict = true\n",
    )
    .unwrap();
    let envelope_path = schemas.join("prompt.trigger.yaml");
    let payload_path = schemas.join("prompt.yaml");
    let document_path = workspace.path().join("prompt.md");
    let envelope =
        "kind: schema-trigger\nmatch:\n  prompt: string(required)\n$schema: prompt.yaml\n";
    let payload = "$schema:\n  model: string(required)\n";
    let document = "---\nprompt: hello\n---\n\nBody\n";
    std::fs::write(&envelope_path, envelope).unwrap();
    std::fs::write(&payload_path, payload).unwrap();
    std::fs::write(&document_path, document).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    let init = if client_watched {
        watched_initialize_params(workspace.path())
    } else {
        neovim_like_initialize_params(workspace.path())
    };
    fixture.initialize(init);
    let envelope_uri = url::Url::from_file_path(&envelope_path).unwrap();
    let payload_uri = url::Url::from_file_path(&payload_path).unwrap();
    let document_uri = url::Url::from_file_path(&document_path).unwrap();
    open(&fixture, document_uri.as_str(), document);
    let initial = fixture.wait_for_diagnostics(document_uri.as_str());
    assert!(
        initial.iter().any(|diagnostic| {
            crate::common::matches_event_code(diagnostic, "parameters/missing")
                && diagnostic["message"]
                    .as_str()
                    .is_some_and(|message| message.contains("model"))
        }),
        "the trigger must initially contribute its required property: {initial:?}"
    );

    std::fs::remove_file(&payload_path).unwrap();
    if client_watched {
        fixture.notify(
            "workspace/didChangeWatchedFiles",
            json!({ "changes": [{ "uri": payload_uri.as_str(), "type": 3 }] }),
        );
    } else {
        fixture.notify(
            "textDocument/didSave",
            json!({ "textDocument": { "uri": document_uri.as_str() } }),
        );
    }

    let failed = fixture.wait_for_diagnostics(envelope_uri.as_str());
    assert_eq!(
        failed
            .iter()
            .filter(|diagnostic| is_invalid_trigger_warning(diagnostic, "prompt.trigger.yaml"))
            .count(),
        1,
        "an unopened envelope must receive one invalid-trigger warning: {failed:?}"
    );
    let dropped = latest_diagnostics(&mut fixture, document_uri.as_str());
    assert!(
        !requires_model(&dropped),
        "the consumer must stop applying the skipped trigger's schema: {dropped:?}"
    );

    std::fs::write(&payload_path, payload).unwrap();
    if client_watched {
        fixture.notify(
            "workspace/didChangeWatchedFiles",
            json!({ "changes": [{ "uri": payload_uri.as_str(), "type": 1 }] }),
        );
    } else {
        fixture.notify(
            "textDocument/didSave",
            json!({ "textDocument": { "uri": document_uri.as_str() } }),
        );
    }
    let repaired = fixture.wait_for_diagnostics(envelope_uri.as_str());
    assert!(
        repaired.is_empty(),
        "repair must clear the unopened envelope: {repaired:?}"
    );
    let restored = latest_diagnostics(&mut fixture, document_uri.as_str());
    assert!(
        requires_model(&restored),
        "repair must restore the trigger's property on the consumer: {restored:?}"
    );

    fixture.shutdown();
}

#[test]
fn server_rescan_publishes_and_clears_unopened_trigger_envelope_diagnostic() {
    closed_trigger_envelope_diagnostic_round_trip(false);
}

#[test]
fn client_watcher_publishes_and_clears_unopened_trigger_envelope_diagnostic() {
    closed_trigger_envelope_diagnostic_round_trip(true);
}

#[test]
fn repairing_trigger_payload_clears_open_envelope_immediately() {
    let workspace = LspWorkspace::new();
    let schemas = workspace.path().join("schemas");
    std::fs::create_dir(&schemas).unwrap();
    let envelope_path = schemas.join("prompt.trigger.yaml");
    let payload_path = schemas.join("prompt.yaml");
    let document_path = workspace.path().join("prompt.md");
    let envelope =
        "kind: schema-trigger\nmatch:\n  prompt: string(required)\n$schema: prompt.yaml\n";
    let document = "---\nprompt: hello\n---\n\nBody\n";
    std::fs::write(&envelope_path, envelope).unwrap();
    std::fs::write(&document_path, document).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let envelope_uri = url::Url::from_file_path(&envelope_path).unwrap();
    let document_uri = url::Url::from_file_path(&document_path).unwrap();
    open(&fixture, envelope_uri.as_str(), envelope);
    open(&fixture, document_uri.as_str(), document);
    fixture.flush_server();
    let failed = fixture.wait_for_diagnostics(envelope_uri.as_str());
    assert!(
        failed
            .iter()
            .any(|diagnostic| is_invalid_trigger_warning(diagnostic, "prompt.trigger.yaml")),
        "the open envelope must receive its invalid-trigger warning: {failed:?}"
    );
    let _ = fixture.wait_for_diagnostics(document_uri.as_str());

    std::fs::write(&payload_path, "$schema:\n  model: string(required)\n").unwrap();
    fixture.notify(
        "textDocument/didSave",
        json!({ "textDocument": { "uri": document_uri.as_str() } }),
    );
    fixture.flush_server();

    let repaired = fixture.wait_for_diagnostics_params(envelope_uri.as_str());
    assert_eq!(
        repaired["version"],
        json!(1),
        "open-envelope diagnostics must be versioned"
    );
    assert_eq!(
        repaired["diagnostics"],
        json!([]),
        "repair must clear the open envelope"
    );

    fixture.shutdown();
}

/// The diagnostics last published for `uri` once the server is idle.
fn latest_diagnostics(fixture: &mut LspFixture<'_>, uri: &str) -> Vec<Value> {
    fixture.flush_server();
    // The buffered take returns the latest publication first; the
    // earlier ones still buffered are dropped.
    let latest = fixture.wait_for_diagnostics_params(uri);
    while fixture.take_buffered_diagnostics(uri).is_some() {}
    latest["diagnostics"].as_array().cloned().unwrap_or_default()
}

fn requires_model(diagnostics: &[Value]) -> bool {
    diagnostics.iter().any(|diagnostic| {
        crate::common::matches_event_code(diagnostic, "parameters/missing")
            && diagnostic["message"].as_str().is_some_and(|message| message.contains("model"))
    })
}

#[test]
fn saving_an_open_trigger_buffer_updates_consumers_and_unsaved_edits_do_not() {
    let workspace = LspWorkspace::new();
    let schemas = workspace.path().join("schemas");
    std::fs::create_dir(&schemas).unwrap();
    std::fs::write(workspace.path().join(".dmls.toml"), "[schema]\nstrict = true\n").unwrap();
    let envelope_path = schemas.join("prompt.trigger.yaml");
    let document_path = workspace.path().join("prompt.md");
    let envelope = "kind: schema-trigger\nmatch:\n  prompt: string(required)\n$schema: prompt.yaml\n";
    let retargeted = "kind: schema-trigger\nmatch:\n  task: string(required)\n$schema: prompt.yaml\n";
    let document = "---\nprompt: hello\n---\n\nBody\n";
    std::fs::write(&envelope_path, envelope).unwrap();
    std::fs::write(schemas.join("prompt.yaml"), "$schema:\n  model: string(required)\n").unwrap();
    std::fs::write(&document_path, document).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(watched_initialize_params(workspace.path()));
    let envelope_uri = url::Url::from_file_path(&envelope_path).unwrap();
    let document_uri = url::Url::from_file_path(&document_path).unwrap();
    open(&fixture, document_uri.as_str(), document);
    assert!(requires_model(&latest_diagnostics(&mut fixture, document_uri.as_str())));
    fixture.notify(
        "textDocument/didOpen",
        json!({ "textDocument": {
            "uri": envelope_uri.as_str(), "languageId": "yaml", "version": 1, "text": envelope
        } }),
    );

    // An unsaved edit of the open envelope does not reach its consumers.
    fixture.notify(
        "textDocument/didChange",
        json!({
            "textDocument": { "uri": envelope_uri.as_str(), "version": 2 },
            "contentChanges": [{ "text": retargeted }]
        }),
    );
    assert!(
        requires_model(&latest_diagnostics(&mut fixture, document_uri.as_str())),
        "an unsaved schema edit must not change consuming documents"
    );

    // Saving it does, with no watched-file event.
    std::fs::write(&envelope_path, retargeted).unwrap();
    fixture.notify(
        "textDocument/didSave",
        json!({ "textDocument": { "uri": envelope_uri.as_str() } }),
    );
    assert!(
        !requires_model(&latest_diagnostics(&mut fixture, document_uri.as_str())),
        "saving the open envelope must refresh its consumers"
    );

    fixture.shutdown();
}

fn open_trigger_failure_transfer_round_trip(envelope_first: bool) {
    let workspace = LspWorkspace::new();
    let schemas = workspace.path().join("schemas");
    std::fs::create_dir(&schemas).unwrap();
    let envelope_a_path = schemas.join("a.trigger.yaml");
    let envelope_b_path = schemas.join("b.trigger.yaml");
    let payload_a_path = schemas.join("a.yaml");
    let payload_b_path = schemas.join("b.yaml");
    let document_path = workspace.path().join("consumer.md");
    let envelope_a = "kind: schema-trigger\nmatch:\n  prompt: string(required)\n$schema: a.yaml\n";
    let envelope_b = "kind: schema-trigger\nmatch:\n  other: string(required)\n$schema: b.yaml\n";
    let document = "---\nprompt: hello\n---\n\nBody\n";
    std::fs::write(&envelope_a_path, envelope_a).unwrap();
    std::fs::write(&envelope_b_path, envelope_b).unwrap();
    std::fs::write(&payload_b_path, "$schema:\n  beta: string\n").unwrap();
    std::fs::write(&document_path, document).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let envelope_a_uri = url::Url::from_file_path(&envelope_a_path).unwrap();
    let envelope_b_uri = url::Url::from_file_path(&envelope_b_path).unwrap();
    let document_uri = url::Url::from_file_path(&document_path).unwrap();
    if envelope_first {
        open(&fixture, envelope_a_uri.as_str(), envelope_a);
        open(&fixture, document_uri.as_str(), document);
    } else {
        open(&fixture, document_uri.as_str(), document);
        open(&fixture, envelope_a_uri.as_str(), envelope_a);
    }
    fixture.flush_server();
    let _ = fixture.wait_for_diagnostics(document_uri.as_str());
    let failed_a = fixture.wait_for_diagnostics(envelope_a_uri.as_str());
    assert!(
        failed_a
            .iter()
            .any(|diagnostic| is_invalid_trigger_warning(diagnostic, "a.trigger.yaml")),
        "envelope A must initially own the invalid-trigger warning: {failed_a:?}"
    );

    std::fs::write(&payload_a_path, "$schema:\n  alpha: string\n").unwrap();
    std::fs::remove_file(&payload_b_path).unwrap();
    fixture.notify(
        "textDocument/didSave",
        json!({ "textDocument": { "uri": document_uri.as_str() } }),
    );
    fixture.flush_server();

    let repaired_a = fixture.wait_for_diagnostics_params(envelope_a_uri.as_str());
    assert_eq!(
        repaired_a["version"],
        json!(1),
        "open envelope A must be versioned"
    );
    assert_eq!(
        repaired_a["diagnostics"],
        json!([]),
        "envelope A must clear immediately"
    );
    let failed_b = fixture.wait_for_diagnostics_params(envelope_b_uri.as_str());
    assert!(
        failed_b["version"].is_null(),
        "closed envelope B must remain file-level"
    );
    assert!(
        failed_b["diagnostics"]
            .as_array()
            .is_some_and(|diagnostics| {
                diagnostics
                    .iter()
                    .any(|diagnostic| is_invalid_trigger_warning(diagnostic, "b.trigger.yaml"))
            }),
        "envelope B must receive the invalid-trigger warning immediately: {failed_b:?}"
    );

    fixture.shutdown();
}

#[test]
fn trigger_failure_transfer_republishes_open_envelope_for_either_open_order() {
    open_trigger_failure_transfer_round_trip(true);
    open_trigger_failure_transfer_round_trip(false);
}

#[test]
fn wiki_link_navigation_diagnostics_and_completion() {
    let workspace = LspWorkspace::new();
    let notes = workspace.path().join("notes");
    std::fs::create_dir_all(&notes).unwrap();
    std::fs::write(notes.join("Target.md"), "# Target\n\n## Section\n").unwrap();
    let source = "# Source\n\n[[Target]] and [[Target#Section]] and [[No Such Note]]\n";
    std::fs::write(notes.join("Source.md"), source).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));

    let source_uri = url::Url::from_file_path(notes.join("Source.md")).unwrap();
    let target_uri = url::Url::from_file_path(notes.join("Target.md")).unwrap();
    open(&fixture, target_uri.as_str(), "# Target\n\n## Section\n");
    open(&fixture, source_uri.as_str(), source);

    // definition on `[[Target]]` → Target.md.
    let definition = fixture
        .request(
            "textDocument/definition",
            json!({
                "textDocument": { "uri": source_uri.as_str() },
                "position": { "line": 2, "character": 4 }
            }),
        )
        .result
        .expect("definition");
    let locations = definition.as_array().expect("definition array");
    assert_eq!(locations.len(), 1);
    assert!(locations[0]["uri"].as_str().unwrap().ends_with("Target.md"));

    // The unresolved wiki target publishes a `link/missing-file` warning.
    let diagnostics = fixture.wait_for_diagnostics(source_uri.as_str());
    assert!(
        diagnostics
            .iter()
            .any(|d| crate::common::matches_event_code(d, "link/missing-file")
                && d["source"] == json!("darkmatter.wiki")),
        "expected an unresolved wiki diagnostic: {diagnostics:?}"
    );

    // completion inside `[[Ta` offers the Target document.
    let completions = fixture
        .request(
            "textDocument/completion",
            json!({
                "textDocument": { "uri": source_uri.as_str() },
                "position": { "line": 2, "character": 4 }
            }),
        )
        .result
        .expect("completions");
    assert!(
        completions
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["label"] == json!("Target")),
        "expected a Target completion: {completions:?}"
    );

    // hover on `[[Target#Section]]` mentions the resolved target.
    let hover = fixture
        .request(
            "textDocument/hover",
            json!({
                "textDocument": { "uri": source_uri.as_str() },
                "position": { "line": 2, "character": 20 }
            }),
        )
        .result
        .expect("hover");
    assert!(
        hover["contents"]["value"]
            .as_str()
            .unwrap()
            .contains("Section"),
        "hover should mention the heading: {hover:?}"
    );

    fixture.shutdown();
}

#[test]
fn config_reload_reindexes_wiki_roots() {
    // A `workspace/didChangeConfiguration` that narrows `wiki.wiki_root` must
    // rebuild the wiki resolution universe and re-publish diagnostics without a
    // server restart: a link that resolves under the default roots becomes
    // unresolved once the root is narrowed.
    let workspace = LspWorkspace::new();
    let notes = workspace.path().join("notes");
    std::fs::create_dir_all(&notes).unwrap();
    std::fs::write(notes.join("Target.md"), "# Target\n").unwrap();
    // A root-relative link whose two segments only match Target's canonical path
    // while the wiki root is the workspace folder (`notes/Target`).
    let source = "# Source\n\n[[/notes/Target]]\n";
    std::fs::write(notes.join("Source.md"), source).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));

    let source_uri = url::Url::from_file_path(notes.join("Source.md")).unwrap();
    let target_uri = url::Url::from_file_path(notes.join("Target.md")).unwrap();
    open(&fixture, target_uri.as_str(), "# Target\n");
    open(&fixture, source_uri.as_str(), source);

    // Default wiki roots (the workspace folder) resolve the root-relative link,
    // so no unresolved-wiki diagnostic is published.
    let diagnostics = fixture.wait_for_diagnostics(source_uri.as_str());
    assert!(
        !diagnostics
            .iter()
            .any(|d| crate::common::matches_event_code(d, "link/missing-file")),
        "link should resolve under default wiki roots: {diagnostics:?}"
    );

    // Narrow `wiki.wiki_root` to `notes`: Target's canonical path shortens to
    // `Target`, so the two-segment root-relative link no longer matches.
    fixture.notify(
        "workspace/didChangeConfiguration",
        json!({ "settings": { "dmls": { "wiki": { "wiki_root": "notes" } } } }),
    );

    // The reload rebuilds the graph and re-publishes: the link is now unresolved.
    let diagnostics = fixture.wait_for_diagnostics(source_uri.as_str());
    assert!(
        diagnostics
            .iter()
            .any(|d| crate::common::matches_event_code(d, "link/missing-file")
                && d["source"] == json!("darkmatter.wiki")),
        "narrowing wiki_root without restart should break the link: {diagnostics:?}"
    );

    fixture.shutdown();
}

/// A frontmatter document with an inline `$schema` declaring a required
/// `title` and an enum `status`; `title` is intentionally missing.
const SCHEMA_DOC: &str = "---\n$schema:\n  title: string(required)\n  status: enum(draft, published)\nstatus: draft\n---\n\n# Doc\n";

#[test]
fn frontmatter_schema_intelligence() {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("doc.md"), SCHEMA_DOC).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));

    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    open(&fixture, uri.as_str(), SCHEMA_DOC);

    // `required` is a compose-time contract (the value is injected via CLI /
    // seed / interactive prompt), so the absent required `title` is NOT an
    // edit-time error in the default non-strict mode. Strict mode re-enables it;
    // the strict/non-strict rule itself is covered by classify()'s unit tests.
    let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
    assert!(
        !diagnostics
            .iter()
            .any(|d| crate::common::matches_event_code(d, "parameters/missing")),
        "missing_required must be suppressed in non-strict mode: {diagnostics:?}"
    );

    // Key completion offers the schema-declared `title` (a required key).
    let completions = fixture
        .request(
            "textDocument/completion",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 4, "character": 0 }
            }),
        )
        .result
        .expect("completions");
    assert!(
        completions
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["label"] == json!("title")),
        "expected a `title` key completion: {completions:?}"
    );

    // Value completion after `status:` offers the enum members.
    let values = fixture
        .request(
            "textDocument/completion",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 4, "character": 8 }
            }),
        )
        .result
        .expect("value completions");
    assert!(
        values
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["label"] == json!("published")),
        "expected enum value completion: {values:?}"
    );

    // Hover on the `status` key describes the enum, styled per docs/hover.md:
    // the type is bold (never inline code) and the enum members are italic.
    let markup = hover_markup(&mut fixture, uri.as_str(), 4, 2);
    assert!(
        markup.contains("Type: **") && !markup.contains("Type: `"),
        "type must render bold, not inline code: {markup}"
    );
    assert!(
        markup.contains("Values: _draft_, _published_"),
        "enum members must render italic: {markup}"
    );

    fixture.shutdown();
}

/// A document whose inline `$schema` declares a nested inline object
/// (`settings`), exercising completion and hover for keys nested one level
/// under a mapping. `level` is intentionally absent from the authored
/// `settings` mapping so key completion has something to offer.
const NESTED_SCHEMA_DOC: &str = "---\n$schema:\n  settings:\n    mode: enum(dev, prod)\n    path: file\n    level: number\nsettings:\n  mode: dev\n  path: other.md\n---\n\n# Doc\n";

#[test]
fn frontmatter_nested_schema_intelligence() {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("doc.md"), NESTED_SCHEMA_DOC).unwrap();
    // A sibling document so the nested `file(...)` value completion has a target.
    std::fs::write(workspace.path().join("other.md"), "# Other\n").unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));

    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    open(&fixture, uri.as_str(), NESTED_SCHEMA_DOC);

    // Nested key completion: on the indented `mode` key line (line 7), the
    // enclosing `settings` inline object offers its not-yet-present `level` key.
    let keys = fixture
        .request(
            "textDocument/completion",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 7, "character": 2 }
            }),
        )
        .result
        .expect("nested key completions");
    assert!(
        keys.as_array()
            .unwrap()
            .iter()
            .any(|item| item["label"] == json!("level")),
        "expected a nested `level` key completion: {keys:?}"
    );

    // Nested enum value completion: after `mode: ` (line 7) offer the enum
    // members declared on the nested `mode` atom.
    let enum_values = fixture
        .request(
            "textDocument/completion",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 7, "character": 8 }
            }),
        )
        .result
        .expect("nested enum value completions");
    assert!(
        enum_values
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["label"] == json!("prod")),
        "expected a nested enum value completion: {enum_values:?}"
    );

    // Nested `file(...)` value completion: after `path: ` (line 8) offer the
    // sibling workspace document.
    let file_values = fixture
        .request(
            "textDocument/completion",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 8, "character": 8 }
            }),
        )
        .result
        .expect("nested file value completions");
    assert!(
        file_values
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["label"] == json!("other.md")),
        "expected a nested file-path value completion: {file_values:?}"
    );

    // Nested hover: on the `mode` key (line 7) describes the enum, resolved
    // through the `settings` inline object.
    let hover = fixture
        .request(
            "textDocument/hover",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 7, "character": 4 }
            }),
        )
        .result
        .expect("nested hover");
    assert!(
        hover["contents"]["value"]
            .as_str()
            .unwrap_or_default()
            .contains("dev"),
        "nested hover should describe the enum: {hover:?}"
    );

    fixture.shutdown();
}

/// A document whose inline `$schema` declares a top-level `file` property and a
/// nested inline object (`settings`) with its own `file` property, so both a
/// top-level and a nested frontmatter value are `file(...)`-typed and navigable.
const FILE_NAV_DOC: &str = "---\n$schema:\n  home: file\n  settings:\n    doc: file\nhome: top.md\nsettings:\n  doc: nested.md\n---\n\n# Doc\n";

#[test]
fn frontmatter_nested_file_navigation() {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("doc.md"), FILE_NAV_DOC).unwrap();
    std::fs::write(workspace.path().join("top.md"), "# Top\n").unwrap();
    std::fs::write(workspace.path().join("nested.md"), "# Nested\n").unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));

    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    open(&fixture, uri.as_str(), FILE_NAV_DOC);

    // definition on the NESTED `settings.doc` value (line 7, `doc: nested.md`)
    // resolves through the `settings` inline object to nested.md.
    let definition = fixture
        .request(
            "textDocument/definition",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 7, "character": 10 }
            }),
        )
        .result
        .expect("nested definition");
    let locations = definition.as_array().expect("definition array");
    assert_eq!(locations.len(), 1, "nested file definition: {locations:?}");
    assert!(
        locations[0]["uri"].as_str().unwrap().ends_with("nested.md"),
        "nested definition should reach nested.md: {locations:?}"
    );

    // The existing top-level `file(...)` navigation (line 5, `home: top.md`)
    // still resolves through the same code path.
    let definition = fixture
        .request(
            "textDocument/definition",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 5, "character": 8 }
            }),
        )
        .result
        .expect("top-level definition");
    let locations = definition.as_array().expect("definition array");
    assert!(
        locations
            .iter()
            .any(|loc| loc["uri"].as_str().unwrap().ends_with("top.md")),
        "top-level definition should reach top.md: {locations:?}"
    );

    // documentLink yields a link over the nested value's span (targeting
    // nested.md) alongside the top-level one.
    let links = fixture
        .request(
            "textDocument/documentLink",
            json!({ "textDocument": { "uri": uri.as_str() } }),
        )
        .result
        .expect("links");
    let links = links.as_array().expect("link array");
    let nested_link = links.iter().find(|link| {
        link["target"]
            .as_str()
            .is_some_and(|target| target.ends_with("nested.md"))
    });
    let nested_link = nested_link.expect("a document link over the nested file value");
    // The link's range sits on the nested value line (line 7), not a stray line.
    assert_eq!(
        nested_link["range"]["start"]["line"],
        json!(7),
        "{nested_link:?}"
    );
    assert!(
        links.iter().any(|link| link["target"]
            .as_str()
            .is_some_and(|t| t.ends_with("top.md"))),
        "top-level file link must still be produced: {links:?}"
    );

    fixture.shutdown();
}

/// A document whose inline `$schema` types `license` as `file` and whose value
/// is a bare extensionless filename (`LICENSE`). A dot/slash heuristic would drop
/// it; once the schema confirms the `file` type it must navigate.
const EXTENSIONLESS_FILE_DOC: &str =
    "---\n$schema:\n  license: file\nlicense: LICENSE\n---\n\n# Doc\n";

#[test]
fn frontmatter_extensionless_file_navigation() {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("doc.md"), EXTENSIONLESS_FILE_DOC).unwrap();
    // The extensionless target must exist so resolution has something to reach.
    std::fs::write(workspace.path().join("LICENSE"), "All rights reserved.\n").unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));

    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    open(&fixture, uri.as_str(), EXTENSIONLESS_FILE_DOC);

    // definition on the `license` value (line 3, `license: LICENSE`) resolves to
    // the extensionless LICENSE file.
    let definition = fixture
        .request(
            "textDocument/definition",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 3, "character": 12 }
            }),
        )
        .result
        .expect("extensionless definition");
    let locations = definition.as_array().expect("definition array");
    assert_eq!(
        locations.len(),
        1,
        "extensionless file definition: {locations:?}"
    );
    assert!(
        locations[0]["uri"].as_str().unwrap().ends_with("LICENSE"),
        "definition should reach the LICENSE file: {locations:?}"
    );

    // documentLink yields a link over the value's span targeting LICENSE.
    let links = fixture
        .request(
            "textDocument/documentLink",
            json!({ "textDocument": { "uri": uri.as_str() } }),
        )
        .result
        .expect("links");
    let links = links.as_array().expect("link array");
    let license_link = links
        .iter()
        .find(|link| {
            link["target"]
                .as_str()
                .is_some_and(|target| target.ends_with("LICENSE"))
        })
        .expect("a document link over the extensionless file value");
    assert_eq!(
        license_link["range"]["start"]["line"],
        json!(3),
        "{license_link:?}"
    );

    fixture.shutdown();
}

/// A document whose inline `$schema` declares `asset` as a property-level union
/// whose completable arm (`file`) is *second*. The single-atom `primary_atom`
/// path would resolve only the first (`string`) arm and offer no completion, so
/// this exercises capability-specific arm selection for value completion.
const UNION_VALUE_DOC: &str =
    "---\n$schema:\n  asset:\n    - string\n    - file\nasset: \n---\n\n# Doc\n";

#[test]
fn frontmatter_union_value_completion() {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("doc.md"), UNION_VALUE_DOC).unwrap();
    // A sibling document so the `file(...)` arm's value completion has a target.
    std::fs::write(workspace.path().join("other.md"), "# Other\n").unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));

    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    open(&fixture, uri.as_str(), UNION_VALUE_DOC);

    // Value completion after `asset: ` (line 5) offers the sibling document,
    // driven by the union's *second* (`file`) arm.
    let values = fixture
        .request(
            "textDocument/completion",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 5, "character": 7 }
            }),
        )
        .result
        .expect("value completions");
    assert!(
        values
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["label"] == json!("other.md")),
        "expected a file-path value completion from the second union arm: {values:?}"
    );

    fixture.shutdown();
}

/// A document whose inline `$schema` declares `home` as a property-level union
/// whose `file` arm is *second*, so a file value is only navigable if
/// navigation consults every arm rather than just the first.
const UNION_FILE_NAV_DOC: &str =
    "---\n$schema:\n  home:\n    - string\n    - file\nhome: top.md\n---\n\n# Doc\n";

#[test]
fn frontmatter_union_file_navigation() {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("doc.md"), UNION_FILE_NAV_DOC).unwrap();
    std::fs::write(workspace.path().join("top.md"), "# Top\n").unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));

    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    open(&fixture, uri.as_str(), UNION_FILE_NAV_DOC);

    // definition on `home: top.md` (line 5) resolves through the second union
    // (`file`) arm to top.md.
    let definition = fixture
        .request(
            "textDocument/definition",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 5, "character": 8 }
            }),
        )
        .result
        .expect("definition");
    let locations = definition.as_array().expect("definition array");
    assert!(
        locations
            .iter()
            .any(|loc| loc["uri"].as_str().unwrap().ends_with("top.md")),
        "union file arm definition should reach top.md: {locations:?}"
    );

    // documentLink produces a link over the value targeting top.md.
    let links = fixture
        .request(
            "textDocument/documentLink",
            json!({ "textDocument": { "uri": uri.as_str() } }),
        )
        .result
        .expect("links");
    assert!(
        links
            .as_array()
            .expect("link array")
            .iter()
            .any(|link| link["target"]
                .as_str()
                .is_some_and(|t| t.ends_with("top.md"))),
        "union file arm should produce a document link: {links:?}"
    );

    fixture.shutdown();
}

/// A document whose inline `$schema` declares `settings` as a property-level
/// union whose inline-object arm is *second*. Nested-key intelligence must
/// descend that arm even though the first arm (`string`) is not an object.
const UNION_NESTED_DOC: &str = "---\n$schema:\n  settings:\n    - string\n    - mode: enum(dev, prod)\n      path: file\n      level: number\nsettings:\n  mode: dev\n  path: nested.md\n---\n\n# Doc\n";

#[test]
fn frontmatter_union_nested_schema_intelligence() {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("doc.md"), UNION_NESTED_DOC).unwrap();
    std::fs::write(workspace.path().join("nested.md"), "# Nested\n").unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));

    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    open(&fixture, uri.as_str(), UNION_NESTED_DOC);

    // Nested key completion: on the `mode` line (line 8), the second-arm inline
    // object offers its not-yet-present `level` key.
    let keys = fixture
        .request(
            "textDocument/completion",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 8, "character": 2 }
            }),
        )
        .result
        .expect("nested key completions");
    assert!(
        keys.as_array()
            .unwrap()
            .iter()
            .any(|item| item["label"] == json!("level")),
        "expected a nested `level` key completion through the union arm: {keys:?}"
    );

    // Nested enum value completion: after `mode: ` (line 8) offers the enum
    // members declared on the second-arm inline object's `mode` atom.
    let enum_values = fixture
        .request(
            "textDocument/completion",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 8, "character": 8 }
            }),
        )
        .result
        .expect("nested enum value completions");
    assert!(
        enum_values
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["label"] == json!("prod")),
        "expected a nested enum value completion through the union arm: {enum_values:?}"
    );

    // Nested `file(...)` value completion: after `path: ` (line 9) offers the
    // sibling document.
    let file_values = fixture
        .request(
            "textDocument/completion",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 9, "character": 8 }
            }),
        )
        .result
        .expect("nested file value completions");
    assert!(
        file_values
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["label"] == json!("nested.md")),
        "expected a nested file-path value completion through the union arm: {file_values:?}"
    );

    // Nested definition on `path: nested.md` (line 9) resolves through the
    // union's inline-object arm to nested.md.
    let definition = fixture
        .request(
            "textDocument/definition",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 9, "character": 10 }
            }),
        )
        .result
        .expect("nested definition");
    assert!(
        definition
            .as_array()
            .expect("definition array")
            .iter()
            .any(|loc| loc["uri"].as_str().unwrap().ends_with("nested.md")),
        "nested union-arm definition should reach nested.md: {definition:?}"
    );

    fixture.shutdown();
}

#[test]
fn claudine_extension_is_pure_config() {
    // Criterion 6: a Claudine prompt activates a schema baseline through
    // configuration alone — no Claudine-specific code path exists in DMLS.
    let workspace = LspWorkspace::new();
    std::fs::write(
        workspace.path().join(".dmls.toml"),
        "[schema.extensions.claudine]\npath = \"claudine.yaml\"\nglobs = [\".claude/**\"]\n",
    )
    .unwrap();
    std::fs::write(
        workspace.path().join("claudine.yaml"),
        "$schema:\n  provider: enum(claude, openai; required)\n  model: string\n",
    )
    .unwrap();
    let claude_dir = workspace.path().join(".claude");
    std::fs::create_dir_all(&claude_dir).unwrap();
    let prompt = "---\nprovider: bogus\n---\n\n# Prompt\n";
    std::fs::write(claude_dir.join("prompt.md"), prompt).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));

    let uri = url::Url::from_file_path(claude_dir.join("prompt.md")).unwrap();
    open(&fixture, uri.as_str(), prompt);

    // The extension baseline validates the prompt: `provider: bogus` is not an
    // enum member, so a `darkmatter.schema` diagnostic is published.
    let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
    assert!(
        diagnostics
            .iter()
            .any(|d| d["source"] == json!("darkmatter.schema")),
        "expected an extension-schema diagnostic: {diagnostics:?}"
    );

    // Completion offers the extension-declared `model` key (present keys are
    // excluded, so only the not-yet-typed `model` from Claudine shows).
    let completions = fixture
        .request(
            "textDocument/completion",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 1, "character": 0 }
            }),
        )
        .result
        .expect("completions");
    assert!(
        completions
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["label"] == json!("model")),
        "expected the Claudine `model` key completion: {completions:?}"
    );

    fixture.shutdown();
}

#[test]
fn cancelled_request_answers_request_cancelled() {
    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(json!({ "processId": null, "capabilities": {} }));

    // A cancellation that beats its request: the router's ledger answers
    // the request with RequestCanceled (-32800) instead of dispatching it.
    fixture.notify("$/cancelRequest", json!({ "id": 99 }));
    let id = RequestId::from(99);
    fixture.send_request_with_id(id.clone(), "textDocument/hover", json!({}));
    let response = fixture.expect_response(id);
    let error = response.error.expect("cancelled request answers an error");
    assert_eq!(error.code, -32800);

    fixture.shutdown();
}

/// Layer-3 Darkmatter DSL overlay: directive hover + navigation, interpolation
/// hover with a static frontmatter-backed value, and the DSL diagnostic family
/// (unknown directive, broken transclusion, unknown fenced language).
const DSL_DOC: &str = "---\ntitle: Guide\n---\n\n# Guide\n\n::file ./intro.md\n\n::file ./missing.md\n\n::frobnicate x\n\nHello {{ title }}.\n\n```nosuchlang\ncode\n```\n";
const INTRO_DOC: &str = "# Intro\n\nWelcome.\n";

#[test]
fn interpolated_transclusion_target_does_not_report_broken_path() {
    let workspace = LspWorkspace::new();
    let text = "---\n$schema:\n  log: file\n---\n\n::file {{log}}\n";
    let path = workspace.path().join("nullable.md");
    std::fs::write(&path, text).unwrap();
    let uri = url::Url::from_file_path(path).unwrap();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    open(&fixture, uri.as_str(), text);
    let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
    let broken: Vec<_> = diagnostics
        .iter()
        .filter(|diagnostic| crate::common::matches_event_code(diagnostic, "transclude/missing-file"))
        .collect();
    assert!(broken.is_empty(), "interpolated targets must not report broken_path: {diagnostics:?}");
    fixture.shutdown();
}

#[test]
fn nullable_transclusion_diagnostic_matrix() {
    let workspace = LspWorkspace::new();
    let text = "---\n$schema:\n  optional: file\n  guarded: file\n  outer: file\n  required: 'file(required)'\n  defaulted: \"file(default('fallback.md'))\"\n---\n\n::file {{optional}}\n\n::block when=\"file_exists(guarded)\"\n::file {{guarded}}\n::end-block\n\n::block when=\"file_exists(outer)\"\n::block when=\"true\"\n::file {{outer}}\n::end-block\n::end-block\n\n::file {{required}}\n::file {{defaulted}}\n::file prefix-{{optional}}.md\n::file {{optional || required}}\n::file missing.md\n";
    let path = workspace.path().join("matrix.md");
    std::fs::write(&path, text).unwrap();
    let uri = url::Url::from_file_path(path).unwrap();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    open(&fixture, uri.as_str(), text);
    let diagnostics = fixture.wait_for_diagnostics(uri.as_str());

    let broken: Vec<_> = diagnostics
        .iter()
        .filter(|diagnostic| crate::common::matches_event_code(diagnostic, "transclude/missing-file"))
        .collect();
    assert_eq!(
        broken.len(),
        1,
        "interpolated targets must not report broken_path: {diagnostics:?}"
    );
    assert_eq!(broken[0]["range"], range_of(text, "missing.md"));

    let nullable: Vec<_> = diagnostics
        .iter()
        .filter(|diagnostic| crate::common::matches_event_code(diagnostic, "transclude/missing"))
        .collect();
    // `defaulted` is filled whenever it is missing or `null`, so only
    // `optional` may be null.
    assert_eq!(nullable.len(), 1, "unexpected nullable diagnostics: {diagnostics:?}");
    for (diagnostic, (expression, root)) in nullable.iter().zip([("{{optional}}", "optional")]) {
        assert_eq!(diagnostic["source"], json!("darkmatter.compose"));
        assert_eq!(diagnostic["severity"], json!(2));
        assert_eq!(diagnostic["range"], range_of(text, expression));
        assert_eq!(
            diagnostic["message"],
            json!(format!(
                "`{root}` may be null here; a null `::file` target transcludes nothing. Guard with `::block when=\"file_exists({root})\"`, bind a non-null value, or make the parameter required."
            ))
        );
    }
    fixture.shutdown();
}

#[test]
fn dsl_overlay_navigation_hover_and_diagnostics() {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("guide.md"), DSL_DOC).unwrap();
    std::fs::write(workspace.path().join("intro.md"), INTRO_DOC).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));

    let guide_uri = url::Url::from_file_path(workspace.path().join("guide.md")).unwrap();
    let intro_uri = url::Url::from_file_path(workspace.path().join("intro.md")).unwrap();
    open(&fixture, intro_uri.as_str(), INTRO_DOC);
    open(&fixture, guide_uri.as_str(), DSL_DOC);

    // Directive hover on the `::file ./intro.md` target (line 6) describes the
    // directive and resolves its target.
    let hover = fixture
        .request(
            "textDocument/hover",
            json!({
                "textDocument": { "uri": guide_uri.as_str() },
                "position": { "line": 6, "character": 10 }
            }),
        )
        .result
        .expect("hover");
    let hover_text = hover["contents"]["value"].as_str().unwrap_or_default();
    assert!(
        hover_text.contains("::file"),
        "directive hover: {hover_text}"
    );
    assert!(
        hover_text.contains("intro.md"),
        "resolved target: {hover_text}"
    );

    // Definition on the same target jumps into intro.md.
    let definition = fixture
        .request(
            "textDocument/definition",
            json!({
                "textDocument": { "uri": guide_uri.as_str() },
                "position": { "line": 6, "character": 10 }
            }),
        )
        .result
        .expect("definition");
    let locations = definition.as_array().expect("definition array");
    assert!(
        locations
            .iter()
            .any(|loc| loc["uri"] == json!(intro_uri.as_str())),
        "definition should reach intro.md: {locations:?}"
    );

    // Interpolation hover on `{{ title }}` (line 12) shows the static value.
    let hover = fixture
        .request(
            "textDocument/hover",
            json!({
                "textDocument": { "uri": guide_uri.as_str() },
                "position": { "line": 12, "character": 9 }
            }),
        )
        .result
        .expect("interpolation hover");
    let hover_text = hover["contents"]["value"].as_str().unwrap_or_default();
    assert!(
        hover_text.contains("Guide"),
        "static value from frontmatter: {hover_text}"
    );

    // Diagnostics: unknown directive, broken transclusion, unknown fence language.
    let diagnostics = fixture.wait_for_diagnostics(guide_uri.as_str());
    let codes: Vec<&str> = diagnostics
        .iter()
        .filter_map(|diagnostic| diagnostic["code"].as_str())
        .collect();
    assert!(codes.contains(&"directive/unknown"), "codes: {codes:?}");
    assert!(
        codes.contains(&"transclude/missing-file"),
        "codes: {codes:?}"
    );
    assert!(
        codes.contains(&"code-block/unknown"),
        "codes: {codes:?}"
    );

    fixture.shutdown();
}

/// Compose-parity: a directive-name completion after `::` offers the catalog.
#[test]
fn dsl_directive_name_completion() {
    let workspace = LspWorkspace::new();
    let text = "# Doc\n\n::fi\n";
    std::fs::write(workspace.path().join("doc.md"), text).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    open(&fixture, uri.as_str(), text);

    let completion = fixture
        .request(
            "textDocument/completion",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 2, "character": 4 }
            }),
        )
        .result
        .expect("completion");
    let items = completion.as_array().expect("completion array");
    let labels: Vec<&str> = items
        .iter()
        .filter_map(|item| item["label"].as_str())
        .collect();
    assert!(labels.contains(&"::file"), "labels: {labels:?}");
    assert!(labels.contains(&"::file-links"), "labels: {labels:?}");

    fixture.shutdown();
}

/// Compose-parity (no false positives): a document whose directives,
/// interpolation, block pairing, and fenced language are all valid emits **no**
/// Layer-3 DSL diagnostic. Only brokenness `md compose` would also reject is
/// flagged.
const VALID_DSL_DOC: &str = "---\ntitle: Guide\n---\n\n# Guide\n\n::file ./intro.md\n\n::block when=\"true\"\ncontent\n::end-block\n\nHello {{ title }} on {{ ctx.today }}.\n\n```rust\nfn main() {}\n```\n";

#[test]
fn dsl_valid_document_has_no_dsl_diagnostics() {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("guide.md"), VALID_DSL_DOC).unwrap();
    std::fs::write(workspace.path().join("intro.md"), INTRO_DOC).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let guide_uri = url::Url::from_file_path(workspace.path().join("guide.md")).unwrap();
    let intro_uri = url::Url::from_file_path(workspace.path().join("intro.md")).unwrap();
    open(&fixture, intro_uri.as_str(), INTRO_DOC);
    open(&fixture, guide_uri.as_str(), VALID_DSL_DOC);

    let diagnostics = fixture.wait_for_diagnostics(guide_uri.as_str());
    let dsl_codes: Vec<&str> = diagnostics
        .iter()
        .filter_map(|diagnostic| diagnostic["code"].as_str())
        .filter(|code| {
            crate::common::matches_event_prefix(code, "dm.directive.")
                || crate::common::matches_event_prefix(code, "dm.transclusion.")
                || crate::common::matches_event_prefix(code, "dm.expression.")
                || crate::common::matches_event_prefix(code, "dm.security.")
                || crate::common::matches_event_prefix(code, "dm.fence.")
        })
        .collect();
    assert!(
        dsl_codes.is_empty(),
        "valid doc must have no DSL diagnostics: {dsl_codes:?}"
    );

    fixture.shutdown();
}

/// Opens `body` as a document and returns its classified expression diagnostic codes.
fn body_expression_codes(body: &str) -> Vec<String> {
    let workspace = LspWorkspace::new();
    let text = format!("---\ntitle: Escapes\n---\n\n{body}\n");
    std::fs::write(workspace.path().join("escapes.md"), &text).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(workspace.path().join("escapes.md")).unwrap();
    open(&fixture, uri.as_str(), &text);

    let codes = fixture
        .wait_for_diagnostics(uri.as_str())
        .iter()
        .filter_map(|diagnostic| diagnostic["code"].as_str())
        .filter(|code| crate::common::matches_event_prefix(code, "dm.expression."))
        .map(str::to_string)
        .collect();
    fixture.shutdown();
    codes
}

#[test]
fn backslash_escaped_foreign_template_examples_have_no_expression_diagnostics() {
    // The deprecated single-pipe form documented in
    // `claudine/docs/topics/unified-events.md` is not Darkmatter syntax.
    let example = r#"{{env.VAR | "default"}}"#;
    assert!(
        body_expression_codes(&format!("Old form: {example}"))
            .contains(&"expression/malformed".to_string()),
        "the unescaped control case must be diagnosed"
    );

    let codes = body_expression_codes(&format!(
        "Old form: \\{example}, spelled \\{{\\{{env.VAR | \"default\"}}}}, inline `\\{example}`"
    ));
    assert!(codes.is_empty(), "escaped examples must be inert: {codes:?}");
}

/// A schema-declared-but-unset property is a valid body interpolation, and
/// `json5` / `mermaid` are recognized fenced languages: none of the three emit a
/// DSL diagnostic. The `spec` property is declared by the inline `$schema` (a
/// caller-supplied `file` parameter) yet never set in the document frontmatter,
/// exactly the compose-time-merge pattern; `{{ spec }}` must not be flagged as
/// an unknown identifier, and its hover surfaces the schema type/description.
const SCHEMA_PROPERTY_DOC: &str = "---\ntitle: Review\n$schema:\n  spec: file(required) -> the specification file being reviewed\n---\n\n# Review\n\nReviewing {{ spec }}.\n\n```json5\n{ id: \"one\" }\n```\n\n```mermaid\ngraph TD; A-->B;\n```\n";

#[test]
fn schema_declared_property_and_json5_mermaid_have_no_dsl_diagnostics() {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("review.md"), SCHEMA_PROPERTY_DOC).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(workspace.path().join("review.md")).unwrap();
    open(&fixture, uri.as_str(), SCHEMA_PROPERTY_DOC);

    let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
    let codes: Vec<&str> = diagnostics
        .iter()
        .filter_map(|diagnostic| diagnostic["code"].as_str())
        .collect();
    assert!(
        !diagnostics.iter().any(|diagnostic| {
            common::matches_event_code(diagnostic, "dm.expression.undeclared_property")
        }),
        "schema-declared `spec` must not be flagged: {diagnostics:?}"
    );
    assert!(
        !codes.contains(&"code-block/unknown"),
        "json5 and mermaid are recognized: {codes:?}"
    );

    // Hover on `{{ spec }}` (line 8, `spec` starts at character 13) surfaces the
    // schema type and description even though the property is unset.
    let hover = fixture
        .request(
            "textDocument/hover",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 8, "character": 14 }
            }),
        )
        .result
        .expect("interpolation hover");
    let hover_text = hover["contents"]["value"].as_str().unwrap_or_default();
    assert!(
        hover_text.contains("file"),
        "schema type in hover: {hover_text}"
    );
    assert!(
        hover_text.contains("the specification file being reviewed"),
        "schema description in hover: {hover_text}"
    );
    // The name appears once (in the `**Expression**` header); the schema details
    // carry no second `**`spec`**` heading.
    assert!(
        !hover_text.contains("**`spec`**"),
        "property name must not render twice: {hover_text}"
    );

    fixture.shutdown();
}

/// Layer-3 shell awareness reaches into `::shell-block` bodies: a disallowed
/// command inside the block is flagged with `shell/not-approved/rejected`,
/// ranged on the offending body line, while a benign sibling line is not — and
/// hovering a body command line shows the command with a policy verdict.
const SHELL_BLOCK_DOC: &str = "---\ntitle: Shell\n---\n\n# Shell\n\n::shell-block\necho hello\nrm -rf /tmp/danger\n::end-block\n";

#[test]
fn dsl_shell_block_body_disallowed_command_is_diagnosed() {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("doc.md"), SHELL_BLOCK_DOC).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    open(&fixture, uri.as_str(), SHELL_BLOCK_DOC);

    let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
    let security: Vec<&Value> = diagnostics
        .iter()
        .filter(|diagnostic| crate::common::matches_event_code(diagnostic, "shell/not-approved/rejected"))
        .collect();
    assert_eq!(
        security.len(),
        1,
        "one shell-block line is disallowed: {diagnostics:?}"
    );
    // Ranged on the `rm -rf` body line (0-indexed line 8), not the benign echo.
    assert_eq!(
        security[0]["range"]["start"]["line"],
        json!(8),
        "diagnostic must sit on the offending body line: {:?}",
        security[0]
    );

    fixture.shutdown();
}

#[test]
fn dsl_shell_block_body_hover_shows_policy_verdict() {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("doc.md"), SHELL_BLOCK_DOC).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    open(&fixture, uri.as_str(), SHELL_BLOCK_DOC);

    // Hover on the `echo hello` body line (line 7) shows the command + verdict.
    let hover = fixture
        .request(
            "textDocument/hover",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 7, "character": 2 }
            }),
        )
        .result
        .expect("shell-block body hover");
    let hover_text = hover["contents"]["value"].as_str().unwrap_or_default();
    assert!(hover_text.contains("Shell command"), "hover: {hover_text}");
    assert!(
        hover_text.contains("echo hello"),
        "hover command: {hover_text}"
    );
    assert!(
        hover_text.contains("Policy:"),
        "hover verdict: {hover_text}"
    );

    fixture.shutdown();
}

/// A `::shell-block` whose body lines are all benign emits no security
/// diagnostic — no false positive on valid shell scripts.
const BENIGN_SHELL_BLOCK_DOC: &str =
    "---\ntitle: Shell\n---\n\n# Shell\n\n::shell-block\necho hello\ngit status\n::end-block\n";

#[test]
fn dsl_shell_block_benign_body_has_no_security_diagnostic() {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("doc.md"), BENIGN_SHELL_BLOCK_DOC).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    open(&fixture, uri.as_str(), BENIGN_SHELL_BLOCK_DOC);

    let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
    let has_security = diagnostics
        .iter()
        .any(|diagnostic| crate::common::matches_event_code(diagnostic, "shell/not-approved/rejected"));
    assert!(
        !has_security,
        "benign shell block must not be flagged: {diagnostics:?}"
    );

    fixture.shutdown();
}

/// A block-quoted `::shell-block` still exposes its real command to policy: the
/// shared library splitter strips the `> ` marker, so a disallowed command
/// inside a quoted block is flagged (a naive line split would classify the `>`
/// marker as the executable and miss it).
const QUOTED_SHELL_BLOCK_DOC: &str =
    "---\ntitle: Shell\n---\n\n# Shell\n\n> ::shell-block\n> rm -rf /tmp/danger\n> ::end-block\n";

#[test]
fn dsl_quoted_shell_block_body_disallowed_command_is_diagnosed() {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("doc.md"), QUOTED_SHELL_BLOCK_DOC).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    open(&fixture, uri.as_str(), QUOTED_SHELL_BLOCK_DOC);

    let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
    let security: Vec<&Value> = diagnostics
        .iter()
        .filter(|diagnostic| crate::common::matches_event_code(diagnostic, "shell/not-approved/rejected"))
        .collect();
    assert_eq!(
        security.len(),
        1,
        "quoted shell-block command must be classified past the `>` marker: {diagnostics:?}"
    );

    fixture.shutdown();
}

// ── Phase 10: rename, code actions, formatting ──

/// A VS Code-like client: resource operations, file operations, rename prepare
/// support, and completion — the full editing surface.
fn vscode_like_initialize_params(root: &std::path::Path) -> Value {
    let root_uri = url::Url::from_directory_path(root).unwrap();
    json!({
        "processId": null,
        "clientInfo": { "name": "Visual Studio Code", "version": "1.90.0" },
        "capabilities": {
            "general": { "positionEncodings": ["utf-16"] },
            "workspace": {
                "configuration": true,
                "workspaceEdit": {
                    "documentChanges": true,
                    "resourceOperations": ["create", "rename", "delete"]
                },
                "fileOperations": { "willRename": true }
            },
            "textDocument": {
                "rename": { "prepareSupport": true },
                "codeAction": {},
                "foldingRange": {}
            }
        },
        "workspaceFolders": [ { "uri": root_uri.as_str(), "name": "scratch" } ]
    })
}

/// Every `newText` in a WorkspaceEdit result, from `documentChanges` or `changes`.
fn collect_new_texts(edit: &Value) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(ops) = edit["documentChanges"].as_array() {
        for op in ops {
            if let Some(edits) = op["edits"].as_array() {
                out.extend(
                    edits
                        .iter()
                        .filter_map(|e| e["newText"].as_str().map(str::to_string)),
                );
            }
        }
    }
    if let Some(changes) = edit["changes"].as_object() {
        for edits in changes.values() {
            if let Some(edits) = edits.as_array() {
                out.extend(
                    edits
                        .iter()
                        .filter_map(|e| e["newText"].as_str().map(str::to_string)),
                );
            }
        }
    }
    out
}

/// Every document URI touched by a WorkspaceEdit result.
fn collect_edit_uris(edit: &Value) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(ops) = edit["documentChanges"].as_array() {
        for op in ops {
            if let Some(uri) = op["textDocument"]["uri"].as_str() {
                out.push(uri.to_string());
            }
        }
    }
    if let Some(changes) = edit["changes"].as_object() {
        out.extend(changes.keys().cloned());
    }
    out
}

#[test]
fn formatting_returns_the_library_clean_transaction_output() {
    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(vscode_like_initialize_params(workspace.path()));

    let doc_uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    // Headings without surrounding blank lines are kept as authored; the
    // defaults pad the list, renumber it, and label the fence.
    let source = "# Title\nParagraph one.\n## Sub\n1. a\n3. b\n\n```\ncode\n```\n";
    open(&fixture, doc_uri.as_str(), source);

    let edits = fixture
        .request(
            "textDocument/formatting",
            json!({
                "textDocument": { "uri": doc_uri.as_str() },
                "options": { "tabSize": 2, "insertSpaces": true }
            }),
        )
        .result
        .expect("formatting");
    let edits = edits.as_array().expect("formatting edits");
    assert_eq!(edits.len(), 1, "whole-document replacement expected");

    // The edit is exactly the library transaction's output.
    let expected = darkmatter::markdown::cleanup::clean_document(
        &darkmatter::markdown::cleanup::CleanRequest {
            source,
            overrides: &Default::default(),
            workspace: Some(&Default::default()),
            document_path: None,
        },
        || {
            Ok::<_, std::convert::Infallible>(darkmatter::markdown::schemas::CleanSchemaConfig::new(
                biscuit_file::FileResolutionContext::new(workspace.path()),
            ))
        },
    )
    .expect("clean_document runs")
    .text;
    assert_eq!(
        expected,
        "# Title\nParagraph one.\n## Sub\n\n1. a\n2. b\n\n```text\ncode\n```\n"
    );
    assert_eq!(edits[0]["newText"], json!(expected));

    fixture.shutdown();
}

#[test]
fn code_action_creates_missing_wiki_note() {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("note.md"), "See [[NewNote]].\n").unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(vscode_like_initialize_params(workspace.path()));

    let note_uri = url::Url::from_file_path(workspace.path().join("note.md")).unwrap();
    open(&fixture, note_uri.as_str(), "See [[NewNote]].\n");

    // The unresolved-target diagnostic drives the create action.
    let diagnostics = fixture.wait_for_diagnostics(note_uri.as_str());
    let unresolved = diagnostics
        .iter()
        .find(|d| crate::common::matches_event_code(d, "link/missing-file"))
        .expect("unresolved wiki diagnostic")
        .clone();

    let actions = fixture
        .request(
            "textDocument/codeAction",
            json!({
                "textDocument": { "uri": note_uri.as_str() },
                "range": unresolved["range"],
                "context": { "diagnostics": [unresolved] }
            }),
        )
        .result
        .expect("code actions");
    let actions = actions.as_array().expect("action array");
    let creates_note = actions.iter().any(|action| {
        action["edit"]["documentChanges"]
            .as_array()
            .is_some_and(|ops| {
                ops.iter().any(|op| {
                    op["kind"] == json!("create")
                        && op["uri"]
                            .as_str()
                            .is_some_and(|uri| uri.ends_with("NewNote.md"))
                })
            })
    });
    assert!(
        creates_note,
        "expected a create-wiki-note action: {actions:?}"
    );

    fixture.shutdown();
}

const RENAME_DOC_A: &str = "# Overview\n\n[top](#overview)\n";
const RENAME_DOC_B: &str = "See [[doc_a#Overview]].\n";

#[test]
fn heading_rename_rewrites_references() {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("doc_a.md"), RENAME_DOC_A).unwrap();
    std::fs::write(workspace.path().join("doc_b.md"), RENAME_DOC_B).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(vscode_like_initialize_params(workspace.path()));

    let a_uri = url::Url::from_file_path(workspace.path().join("doc_a.md")).unwrap();
    let b_uri = url::Url::from_file_path(workspace.path().join("doc_b.md")).unwrap();
    open(&fixture, b_uri.as_str(), RENAME_DOC_B);
    open(&fixture, a_uri.as_str(), RENAME_DOC_A);

    // prepareRename on the heading returns its text range and current title.
    let prepared = fixture
        .request(
            "textDocument/prepareRename",
            json!({
                "textDocument": { "uri": a_uri.as_str() },
                "position": { "line": 0, "character": 4 }
            }),
        )
        .result
        .expect("prepareRename");
    assert_eq!(prepared["placeholder"], json!("Overview"));

    // rename rewrites the heading, the slug anchor, and the wiki reference.
    let edit = fixture
        .request(
            "textDocument/rename",
            json!({
                "textDocument": { "uri": a_uri.as_str() },
                "position": { "line": 0, "character": 4 },
                "newName": "Summary"
            }),
        )
        .result
        .expect("rename edit");
    let new_texts = collect_new_texts(&edit);
    // Text-form links (heading + wiki exact text) get the new title; the
    // Markdown slug anchor gets the new slug.
    assert!(new_texts.contains(&"Summary".to_string()), "{new_texts:?}");
    assert!(new_texts.contains(&"summary".to_string()), "{new_texts:?}");
    let uris = collect_edit_uris(&edit);
    assert!(
        uris.iter().any(|uri| uri.ends_with("doc_b.md")),
        "cross-document wiki reference must be rewritten: {uris:?}"
    );

    fixture.shutdown();
}

#[test]
fn rename_refuses_ambiguous_heading() {
    let workspace = LspWorkspace::new();
    let source = "# Same\n\ntext\n\n# Same\n";
    std::fs::write(workspace.path().join("dup.md"), source).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(vscode_like_initialize_params(workspace.path()));

    let uri = url::Url::from_file_path(workspace.path().join("dup.md")).unwrap();
    open(&fixture, uri.as_str(), source);

    // prepareRename refuses (null) on an ambiguous heading.
    let prepared = fixture
        .request(
            "textDocument/prepareRename",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 0, "character": 3 }
            }),
        )
        .result
        .expect("prepareRename result");
    assert_eq!(prepared, Value::Null);

    // rename returns an error rather than a partial edit (spec criterion 9).
    let response = fixture.request(
        "textDocument/rename",
        json!({
            "textDocument": { "uri": uri.as_str() },
            "position": { "line": 0, "character": 3 },
            "newName": "Renamed"
        }),
    );
    assert!(response.error.is_some(), "ambiguous rename must error");

    fixture.shutdown();
}

#[test]
fn will_rename_files_updates_and_refuses() {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("note1.md"), "See [[note2]].\n").unwrap();
    std::fs::write(workspace.path().join("note2.md"), "# Note Two\n").unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(vscode_like_initialize_params(workspace.path()));

    let note1 = url::Url::from_file_path(workspace.path().join("note1.md")).unwrap();
    let note2 = url::Url::from_file_path(workspace.path().join("note2.md")).unwrap();
    open(&fixture, note1.as_str(), "See [[note2]].\n");
    open(&fixture, note2.as_str(), "# Note Two\n");

    // Safe rename: `[[note2]]` becomes `[[renamed]]`.
    let renamed = url::Url::from_file_path(workspace.path().join("renamed.md")).unwrap();
    let edit = fixture
        .request(
            "workspace/willRenameFiles",
            json!({
                "files": [ { "oldUri": note2.as_str(), "newUri": renamed.as_str() } ]
            }),
        )
        .result
        .expect("willRenameFiles edit");
    let new_texts = collect_new_texts(&edit);
    assert!(new_texts.contains(&"renamed".to_string()), "{new_texts:?}");

    // Conflict: renaming onto an existing tracked document refuses (null).
    let response = fixture
        .request(
            "workspace/willRenameFiles",
            json!({
                "files": [ { "oldUri": note2.as_str(), "newUri": note1.as_str() } ]
            }),
        )
        .result
        .expect("willRenameFiles result");
    assert_eq!(
        response,
        Value::Null,
        "rename onto an existing file must refuse"
    );

    fixture.shutdown();
}

// ── Modal-and-autocomplete Phase 4: interpolation assistance end-to-end ──

#[test]
fn initialize_advertises_period_completion_trigger() {
    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start(&workspace);
    let result = fixture.initialize(json!({ "processId": null, "capabilities": {} }));

    // D3: `.` joins the trigger set without dropping any existing trigger.
    let triggers = result["capabilities"]["completionProvider"]["triggerCharacters"]
        .as_array()
        .expect("completion trigger characters")
        .clone();
    for trigger in ["/", "(", "#", "."] {
        assert!(
            triggers.contains(&json!(trigger)),
            "`{trigger}` must be an advertised completion trigger: {triggers:?}"
        );
    }

    fixture.shutdown();
}

/// A document whose frontmatter carries a `ctx.packages` key and whose body
/// interpolates the same variable, so the two hover surfaces can be compared.
const CTX_HOVER_DOC: &str = "---\nctx:\n  packages: []\n---\n\n# Doc\n\nList: {{ ctx.packages }}\n";

#[test]
fn interpolation_ctx_hover_matches_frontmatter_block() {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("doc.md"), CTX_HOVER_DOC).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    open(&fixture, uri.as_str(), CTX_HOVER_DOC);

    let block = expressions::format_ctx_hover_block(
        expressions::ctx_descriptor("packages").expect("`packages` is a known context variable"),
    );

    // Interpolation hover on `{{ ctx.packages }}` (line 7): the catalog-derived
    // type and description are present, plus the interpolation-only note.
    let hover = fixture
        .request(
            "textDocument/hover",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 7, "character": 12 }
            }),
        )
        .result
        .expect("interpolation hover");
    let interpolation_text = hover["contents"]["value"].as_str().unwrap_or_default();
    assert!(
        interpolation_text.contains("string[]"),
        "catalog type: {interpolation_text}"
    );
    assert!(
        interpolation_text.contains(&block),
        "catalog-backed block must be the shared formatter's bytes: {interpolation_text}"
    );
    assert!(
        interpolation_text.contains("_compose_ time"),
        "passive compose-time note must be appended: {interpolation_text}"
    );
    // The hover range is the complete `{{ ... }}` expression.
    assert_eq!(
        hover["range"]["start"],
        json!({ "line": 7, "character": 6 })
    );
    assert_eq!(hover["range"]["end"], json!({ "line": 7, "character": 24 }));

    // Frontmatter hover on the `packages` key under `ctx:` (line 2): the same
    // catalog-backed block byte-for-byte, without the compose-time note.
    let hover = fixture
        .request(
            "textDocument/hover",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 2, "character": 3 }
            }),
        )
        .result
        .expect("frontmatter ctx hover");
    let frontmatter_text = hover["contents"]["value"].as_str().unwrap_or_default();
    assert_eq!(
        frontmatter_text.trim_end(),
        block,
        "frontmatter ctx hover must be exactly the shared catalog block"
    );
    assert!(
        !frontmatter_text.contains("compose"),
        "the compose-time note is interpolation-specific: {frontmatter_text}"
    );

    fixture.shutdown();
}

/// A heading that carries an interpolation, so the heading's hover span
/// contains the expression's.
const HEADING_INTERPOLATION_DOC: &str =
    "---\nctx:\n  packages: []\n---\n\n# Packages: {{ ctx.packages }}\n";

#[test]
fn interpolation_hover_inside_a_heading_wins_over_the_heading_hover() {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("doc.md"), HEADING_INTERPOLATION_DOC).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    open(&fixture, uri.as_str(), HEADING_INTERPOLATION_DOC);

    let on_expression = hover_value(&mut fixture, uri.as_str(), 5, 18);
    let markup = on_expression["contents"]["value"].as_str().unwrap_or_default();
    assert!(markup.contains("string[]"), "expression hover expected: {markup}");
    assert!(!markup.contains("Anchor:"), "heading hover must not win: {markup}");
    assert_eq!(on_expression["range"]["start"], json!({ "line": 5, "character": 12 }));

    let on_heading_text = hover_markup(&mut fixture, uri.as_str(), 5, 4);
    assert!(
        on_heading_text.contains("Anchor:"),
        "heading text keeps the heading hover: {on_heading_text}"
    );

    fixture.shutdown();
}

/// A document whose body interpolates `ctx.packages` reached through index
/// access (`ctx.packages[0]`), so the D2 hover contract is verified end-to-end
/// for a ctx variable that is the root of an `Index` node — not just a direct
/// `ctx.packages` reference.
const INDEX_CTX_DOC: &str =
    "---\nctx:\n  packages: []\n---\n\n# Doc\n\nItem: {{ ctx.packages[0] }}\n";

#[test]
fn interpolation_ctx_hover_surfaces_through_index_access() {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("doc.md"), INDEX_CTX_DOC).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    open(&fixture, uri.as_str(), INDEX_CTX_DOC);

    let block = expressions::format_ctx_hover_block(
        expressions::ctx_descriptor("packages").expect("`packages` is a known context variable"),
    );

    // Hover on the `packages` portion of `ctx.packages[0]` (line 7). The body
    // line is `Item: {{ ctx.packages[0] }}`: `Item: ` is 6 columns, `{{ ` lands
    // at columns 6-8, so `ctx` begins at column 9 and `packages` at column 13.
    // The negotiated encoding is UTF-8, so byte offsets equal character columns.
    let hover = fixture
        .request(
            "textDocument/hover",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 7, "character": 13 }
            }),
        )
        .result
        .expect("interpolation hover");
    let text = hover["contents"]["value"].as_str().unwrap_or_default();
    assert!(text.contains("string[]"), "catalog type surfaces: {text}");
    assert!(
        text.contains(&block),
        "catalog-backed block must be the shared formatter's bytes: {text}"
    );
    assert!(
        text.contains("_compose_ time"),
        "passive compose-time note must be appended: {text}"
    );

    // The hover range spans the complete `{{ ctx.packages[0] }}` expression
    // (D2): `{{` opens at column 6 and `}}` closes at column 27 (exclusive).
    assert_eq!(
        hover["range"]["start"],
        json!({ "line": 7, "character": 6 })
    );
    assert_eq!(hover["range"]["end"], json!({ "line": 7, "character": 27 }));

    fixture.shutdown();
}

/// An astral character (💡, two UTF-16 units) precedes the open interpolation,
/// so the negotiated UTF-16 position path is exercised: `ctx.pa` spans UTF-16
/// columns 6..12 even though its byte span starts at 8.
const ASTRAL_CTX_COMPLETION_DOC: &str = "# Doc\n\n💡 {{ ctx.pa\n";

#[test]
fn ctx_completion_shape_under_utf16_astral_prefix() {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("doc.md"), ASTRAL_CTX_COMPLETION_DOC).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    // VS Code-like client: offers UTF-16 only, so positions are UTF-16 columns.
    fixture.initialize(vscode_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    open(&fixture, uri.as_str(), ASTRAL_CTX_COMPLETION_DOC);

    let completions = fixture
        .request(
            "textDocument/completion",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 2, "character": 12 }
            }),
        )
        .result
        .expect("completions");
    let items = completions.as_array().expect("completion array");
    let packages = items
        .iter()
        .find(|item| item["label"] == json!("ctx.packages"))
        .expect("`ctx.pa` offers `ctx.packages`");

    // D3: `detail` is the rendered type, `documentation` is eager Markdown.
    let descriptor = expressions::ctx_descriptor("packages").unwrap();
    assert_eq!(packages["kind"], json!(6), "kind VARIABLE: {packages:?}");
    assert_eq!(packages["detail"], json!("string[]"));
    assert_eq!(packages["documentation"]["kind"], json!("markdown"));
    assert_eq!(
        packages["documentation"]["value"],
        json!(descriptor.description)
    );
    // The eager `textEdit` replaces exactly the typed token, in UTF-16 columns
    // (start 6, not the byte column 8 — the astral 💡 counts as two units).
    assert_eq!(packages["textEdit"]["newText"], json!("ctx.packages"));
    assert_eq!(
        packages["textEdit"]["range"]["start"],
        json!({ "line": 2, "character": 6 })
    );
    assert_eq!(
        packages["textEdit"]["range"]["end"],
        json!({ "line": 2, "character": 12 })
    );

    fixture.shutdown();
}

const FUNCTION_COMPLETION_DOC: &str = "# Doc\n\nValue: {{ len\n";

#[test]
fn function_completion_shape() {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("doc.md"), FUNCTION_COMPLETION_DOC).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    open(&fixture, uri.as_str(), FUNCTION_COMPLETION_DOC);

    let completions = fixture
        .request(
            "textDocument/completion",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 2, "character": 13 }
            }),
        )
        .result
        .expect("completions");
    let items = completions.as_array().expect("completion array");
    let length = items
        .iter()
        .find(|item| item["textEdit"]["newText"] == json!("length"))
        .expect("`len` offers `length` with bare-name insertion");

    // D4: untyped signature label, typed-signature detail (`| error` exactly
    // when fallible), eager Markdown documentation, bare-name insertion.
    let descriptor = expressions::function_descriptor("length").unwrap();
    assert_eq!(length["label"], json!(descriptor.signature));
    assert_eq!(length["detail"], json!(descriptor.typed_signature()));
    assert_eq!(
        length["detail"].as_str().unwrap().ends_with("| error"),
        descriptor.fallible,
        "typed signature carries `| error` exactly when fallible: {length:?}"
    );
    assert_eq!(length["documentation"]["kind"], json!("markdown"));
    assert_eq!(
        length["documentation"]["value"],
        json!(descriptor.description)
    );
    assert_eq!(
        length["textEdit"]["range"]["start"],
        json!({ "line": 2, "character": 10 })
    );
    assert_eq!(
        length["textEdit"]["range"]["end"],
        json!({ "line": 2, "character": 13 })
    );

    fixture.shutdown();
}

const CODE_LINK_COMPLETION_DOC: &str = "# Doc\n\nSee {{ code_l\n";

/// DMLS offers `code_link` from the shared catalog, with bare-name insertion
/// and the catalog's signature and description.
#[test]
fn function_completion_offers_code_link() {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("doc.md"), CODE_LINK_COMPLETION_DOC).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    open(&fixture, uri.as_str(), CODE_LINK_COMPLETION_DOC);

    let completions = fixture
        .request(
            "textDocument/completion",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 2, "character": 13 }
            }),
        )
        .result
        .expect("completions");
    let items = completions.as_array().expect("completion array");
    let code_link = items
        .iter()
        .find(|item| item["textEdit"]["newText"] == json!("code_link"))
        .unwrap_or_else(|| panic!("`code_l` offers `code_link`; got {items:?}"));

    let descriptor = expressions::function_descriptor("code_link").unwrap();
    assert_eq!(code_link["label"], json!(descriptor.signature));
    assert_eq!(code_link["label"], json!("code_link(file)"));
    assert_eq!(code_link["detail"], json!(descriptor.typed_signature()));
    assert_eq!(
        code_link["documentation"]["value"],
        json!(descriptor.description)
    );
    assert_eq!(
        code_link["textEdit"]["range"]["start"],
        json!({ "line": 2, "character": 7 })
    );

    fixture.shutdown();
}

/// Dasherized identifiers. Line 8 holds a kebab name; lines 9 and 10 hold
/// dashes the lexer must not join (spaced subtraction and `foo--bar`).
const KEBAB_NAVIGATION_DOC: &str = "---\nspec-name: alpha\nfoo: fval\nbar: bval\na: aval\nb: bval2\n---\n\nK: {{ spec-name }}\nS: {{ a - b }}\nD: {{ foo--bar }}\n";

fn completion_edit_start(fixture: &mut LspFixture<'_>, uri: &str, line: u32, character: u32, label: &str) -> Option<Value> {
    let completions = fixture
        .request(
            "textDocument/completion",
            json!({
                "textDocument": { "uri": uri },
                "position": { "line": line, "character": character }
            }),
        )
        .result
        .expect("completions");
    completions
        .as_array()
        .expect("completion array")
        .iter()
        .find(|item| item["textEdit"]["newText"] == json!(label))
        .map(|item| item["textEdit"]["range"]["start"].clone())
}

#[test]
fn kebab_identifier_navigation_resolves_at_every_cursor_position() {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("doc.md"), KEBAB_NAVIGATION_DOC).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    open(&fixture, uri.as_str(), KEBAB_NAVIGATION_DOC);

    // `K: {{ spec-name }}` — the name spans columns 6..15; column 10 is the dash.
    for character in 6..=15 {
        let hover = hover_markup(&mut fixture, uri.as_str(), 8, character);
        assert!(
            hover.contains("from frontmatter `spec-name`"),
            "hover at column {character}: {hover}"
        );

        let definition = fixture
            .request(
                "textDocument/definition",
                json!({
                    "textDocument": { "uri": uri.as_str() },
                    "position": { "line": 8, "character": character }
                }),
            )
            .result
            .expect("definition");
        assert_eq!(
            definition.as_array().and_then(|locations| locations.first()).map(|location| location["range"].clone()),
            Some(json!({ "start": { "line": 1, "character": 0 }, "end": { "line": 1, "character": 9 } })),
            "definition at column {character}: {definition}"
        );

        assert_eq!(
            completion_edit_start(&mut fixture, uri.as_str(), 8, character, "spec-name"),
            Some(json!({ "line": 8, "character": 6 })),
            "completion at column {character} must replace the whole kebab partial"
        );
    }

    // `S: {{ a - b }}` — spaced subtraction keeps two operands.
    let on_b = hover_markup(&mut fixture, uri.as_str(), 9, 10);
    assert!(on_b.contains("from frontmatter `b`"), "{on_b}");
    assert_eq!(
        completion_edit_start(&mut fixture, uri.as_str(), 9, 11, "b"),
        Some(json!({ "line": 9, "character": 10 }))
    );

    // `D: {{ foo--bar }}` — the double dash never joins.
    let on_foo = hover_markup(&mut fixture, uri.as_str(), 10, 7);
    assert!(on_foo.contains("from frontmatter `foo`"), "{on_foo}");
    let on_bar = hover_markup(&mut fixture, uri.as_str(), 10, 12);
    assert!(on_bar.contains("from frontmatter `bar`"), "{on_bar}");
    assert_eq!(
        completion_edit_start(&mut fixture, uri.as_str(), 10, 14, "bar"),
        Some(json!({ "line": 10, "character": 11 }))
    );
    let definition = fixture
        .request(
            "textDocument/definition",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 10, "character": 12 }
            }),
        )
        .result
        .expect("definition");
    assert!(
        definition.as_array().is_none_or(Vec::is_empty),
        "`foo--bar` is not a bare variable and must not jump anywhere: {definition}"
    );

    fixture.shutdown();
}

const FUNCTION_HOVER_DOC: &str = "# Doc\n\nA: {{ as_csv(items) }} and {{ mystery(items) }}\n";

#[test]
fn function_call_hover_known_and_unknown() {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("doc.md"), FUNCTION_HOVER_DOC).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    open(&fixture, uri.as_str(), FUNCTION_HOVER_DOC);

    // Hover inside `as_csv(...)` renders the typed signature + description.
    let hover = fixture
        .request(
            "textDocument/hover",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 2, "character": 8 }
            }),
        )
        .result
        .expect("function hover");
    let hover_text = hover["contents"]["value"].as_str().unwrap_or_default();
    let as_csv = expressions::function_descriptor("as_csv").unwrap();
    assert!(
        hover_text.contains(&expressions::format_function_block(as_csv)),
        "known function renders the catalog block: {hover_text}"
    );
    // The hover range remains the complete `{{ ... }}` expression.
    assert_eq!(
        hover["range"]["start"],
        json!({ "line": 2, "character": 3 })
    );
    assert_eq!(hover["range"]["end"], json!({ "line": 2, "character": 22 }));

    // An unknown function shows its error entry before the parsed-expression help.
    let hover = fixture
        .request(
            "textDocument/hover",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 2, "character": 32 }
            }),
        )
        .result
        .expect("unknown-function hover");
    let hover_text = hover["contents"]["value"].as_str().unwrap_or_default();
    let entry = hover_text.lines().next().unwrap_or_default();
    assert!(
        entry.contains("Unknown Function: mystery") && entry.contains("(expression/unknown)"),
        "unknown function leads with its classified error entry: {hover_text}"
    );
    assert!(
        hover_text.contains("**Expression**") && hover_text.contains("`mystery(items)`"),
        "unknown function keeps parsed-expression help after its error entry: {hover_text}"
    );
    assert!(
        !hover_text.contains("**`mystery"),
        "no catalog block may be synthesized for an unknown function: {hover_text}"
    );

    fixture.shutdown();
}

#[test]
fn git_catalog_descriptors_reach_lsp_completion_and_hover() {
    // A sample of the Git-derived context, each with the category its
    // `category(...)` annotation in `context-variables.yaml` names.
    let git_context: Vec<_> = [
        ("branch", "Repository"),
        ("recent_commits", "Repository"),
        ("merge_conflicts", "File Changes"),
    ]
    .into_iter()
    .map(|(name, category)| {
        let descriptor = expressions::ctx_descriptor(name)
            .unwrap_or_else(|| panic!("the shipped context lost `{name}`"));
        assert_eq!(descriptor.category, category, "category of `ctx.{name}`");
        descriptor
    })
    .collect();
    assert_eq!(
        git_context
            .iter()
            .map(|descriptor| {
                (
                    descriptor.required,
                    descriptor.display_type.is_array,
                    descriptor.display_type.to_string(),
                )
            })
            .collect::<Vec<_>>(),
        [
            (false, false, "string".to_string()),
            (true, true, "string[]".to_string()),
            (true, true, "string[]".to_string()),
        ],
        "branch is a nullable scalar string; recent_commits and merge_conflicts are required string arrays"
    );

    let git_functions: Vec<_> = expressions::function_descriptors()
        .iter()
        .filter(|descriptor| &*descriptor.category == "Git")
        .collect();
    assert_eq!(
        git_functions
            .iter()
            .map(|descriptor| &*descriptor.signature)
            .collect::<Vec<_>>(),
        // Alphabetical within the category, overloads in authored order.
        [
            "branch_exists_on_remote()",
            "branch_exists_on_remote(branch)",
            "branch_exists_on_remote(branch, remote)",
            "predict_conflicts(branch)",
            "recent_commits(count)",
            "remote_vendor([remote])",
        ],
        "the shipped Git function signature set changed"
    );

    let mut text = String::from("# Git catalog parity\n\n");
    let mut context_positions = Vec::new();
    for descriptor in &git_context {
        let hover_line = text.lines().count() as u32;
        text.push_str(&format!("Hover: {{{{ ctx.{} }}}}\n", descriptor.name));
        let completion_line = text.lines().count() as u32;
        let completion_source = format!("Complete: {{{{ ctx.{}", descriptor.name);
        let completion_character = completion_source.len() as u32;
        text.push_str(&completion_source);
        text.push('\n');
        context_positions.push((
            *descriptor,
            hover_line,
            completion_line,
            completion_character,
        ));
    }
    let mut function_positions = Vec::new();
    for function in &git_functions {
        let function_name = function.signature.split('(').next().expect("function name");
        let hover_line = if expressions::function_descriptor(function_name) == Some(*function) {
            let line = text.lines().count() as u32;
            text.push_str(&format!(
                "Function: {{{{ {function_name}(\"feature/example\") }}}}\n"
            ));
            Some(line)
        } else {
            None
        };
        let completion_line = text.lines().count() as u32;
        let completion_source = format!("Complete: {{{{ {function_name}");
        let completion_character = completion_source.len() as u32;
        text.push_str(&completion_source);
        text.push('\n');
        function_positions.push((*function, hover_line, completion_line, completion_character));
    }
    let mut root_positions = Vec::new();
    for root in ["ctx", "current"] {
        let line = text.lines().count() as u32;
        let source = format!("Members: {{{{ {root}.");
        root_positions.push((root, line, source.len() as u32));
        text.push_str(&source);
        text.push('\n');
    }

    let workspace = LspWorkspace::new();
    let path = workspace.path().join("doc.md");
    std::fs::write(&path, &text).unwrap();
    let uri = url::Url::from_file_path(&path).unwrap();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    open(&fixture, uri.as_str(), &text);

    for (descriptor, hover_line, completion_line, completion_character) in context_positions {
        let label = format!("ctx.{}", descriptor.name);
        let completion = fixture
            .request(
                "textDocument/completion",
                json!({
                    "textDocument": { "uri": uri.as_str() },
                    "position": { "line": completion_line, "character": completion_character }
                }),
            )
            .result
            .expect("context completion");
        let item = completion
            .as_array()
            .expect("completion array")
            .iter()
            .find(|item| item["textEdit"]["newText"] == json!(label))
            .unwrap_or_else(|| panic!("completion missing catalog descriptor `{label}`"));
        assert_eq!(item["detail"], json!(descriptor.display_type.to_string()));
        assert_eq!(item["documentation"]["kind"], json!("markdown"));
        assert_eq!(
            item["documentation"]["value"],
            json!(descriptor.description)
        );

        let hover = fixture
            .request(
                "textDocument/hover",
                json!({
                    "textDocument": { "uri": uri.as_str() },
                    "position": { "line": hover_line, "character": 12 }
                }),
            )
            .result
            .expect("context hover");
        let hover_text = hover["contents"]["value"].as_str().unwrap_or_default();
        assert!(
            hover_text.contains(&expressions::format_ctx_hover_block(descriptor)),
            "context hover must use the shipped descriptor: {hover_text}"
        );
        // The category annotation groups reports; it is not part of the type.
        assert!(
            !hover_text.contains("category(") && !item.to_string().contains("category("),
            "`{label}` shows no category annotation: {hover_text} / {item}"
        );
    }

    for (function, hover_line, completion_line, completion_character) in function_positions {
        let function_name = function.signature.split('(').next().expect("function name");
        let completion = fixture
            .request(
                "textDocument/completion",
                json!({
                    "textDocument": { "uri": uri.as_str() },
                    "position": {
                        "line": completion_line,
                        "character": completion_character
                    }
                }),
            )
            .result
            .expect("function completion");
        let item = completion
            .as_array()
            .expect("completion array")
            .iter()
            .find(|item| {
                item["label"] == json!(function.signature)
                    && item["textEdit"]["newText"] == json!(function_name)
            })
            .unwrap_or_else(|| panic!("completion missing Git signature `{}`", function.signature));
        assert_eq!(item["detail"], json!(function.typed_signature()));
        assert_eq!(item["documentation"]["value"], json!(function.description));

        let Some(hover_line) = hover_line else {
            continue;
        };
        let hover = fixture
            .request(
                "textDocument/hover",
                json!({
                    "textDocument": { "uri": uri.as_str() },
                    "position": { "line": hover_line, "character": 15 }
                }),
            )
            .result
            .expect("function hover");
        let hover_text = hover["contents"]["value"].as_str().unwrap_or_default();
        assert!(
            hover_text.contains(&expressions::format_function_block(function)),
            "function hover must use the shipped descriptor: {hover_text}"
        );
    }

    // `ctx` and `current` share the context type: completion after either
    // root offers every member in declaration order.
    let declared: Vec<&str> = expressions::context_descriptors()
        .iter()
        .map(|descriptor| descriptor.name)
        .collect();
    for (root, line, character) in root_positions {
        let completion = fixture
            .request(
                "textDocument/completion",
                json!({
                    "textDocument": { "uri": uri.as_str() },
                    "position": { "line": line, "character": character }
                }),
            )
            .result
            .expect("member completion");
        let prefix = format!("{root}.");
        let members: Vec<&str> = completion
            .as_array()
            .expect("completion array")
            .iter()
            .filter_map(|item| item["label"].as_str()?.strip_prefix(prefix.as_str()))
            .collect();
        assert_eq!(
            members, declared,
            "`{root}.` completion follows the declaration order"
        );
    }

    // A typed read checks the same through either root: `branch` is a
    // string, so `min` refuses it; the integer `timestamp` is accepted.
    let typed = "# Typed reads\n\n\
        {{ min(ctx.branch, 5) }}\n\n\
        {{ min(current.branch, 5) }}\n\n\
        {{ min(ctx.timestamp, 5) }}\n\n\
        {{ min(current.timestamp, 5) }}\n\n\
        {{ current.branch }}\n";
    let typed_path = workspace.path().join("typed.md");
    std::fs::write(&typed_path, typed).unwrap();
    let typed_uri = url::Url::from_file_path(&typed_path).unwrap();
    open(&fixture, typed_uri.as_str(), typed);
    let diagnostics = fixture.wait_for_diagnostics(typed_uri.as_str());
    let refused: Vec<u64> = diagnostics
        .iter()
        .filter(|diagnostic| {
            diagnostic["message"]
                .as_str()
                .is_some_and(|message| message.contains("min"))
        })
        .filter_map(|diagnostic| diagnostic["range"]["start"]["line"].as_u64())
        .collect();
    assert_eq!(refused, [2, 4], "only the string reads are refused: {diagnostics:#?}");

    let branch = expressions::ctx_descriptor("branch").expect("branch");
    let hover = fixture
        .request(
            "textDocument/hover",
            json!({
                "textDocument": { "uri": typed_uri.as_str() },
                "position": { "line": 10, "character": 13 }
            }),
        )
        .result
        .expect("current member hover");
    let hover_text = hover["contents"]["value"].as_str().unwrap_or_default();
    assert!(
        hover_text.contains("current.branch")
            && hover_text.contains(&branch.display_type.to_string())
            && hover_text.contains(branch.description),
        "`current.branch` hover shows the shared member: {hover_text}"
    );
    assert!(!hover_text.contains("category("), "{hover_text}");

    fixture.shutdown();
}

const PROSE_PERIOD_DOC: &str = "# Doc\n\nplain prose ctx.\n";

#[test]
fn period_trigger_outside_interpolation_offers_nothing() {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("doc.md"), PROSE_PERIOD_DOC).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    open(&fixture, uri.as_str(), PROSE_PERIOD_DOC);

    // The advertised `.` trigger fires in ordinary prose: the DSL provider's
    // open-interpolation guard offers nothing (D3/criterion 4).
    let completions = fixture
        .request(
            "textDocument/completion",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 2, "character": 16 },
                "context": { "triggerKind": 2, "triggerCharacter": "." }
            }),
        )
        .result
        .expect("completion result");
    assert_eq!(
        completions,
        json!([]),
        "a period outside an open interpolation must produce no completion items"
    );

    fixture.shutdown();
}

// ── Phase 5: semantic tokens end-to-end ──
//
// The V1 legend indices, mirrored here as the wire contract the session tests
// assert against (kept in lock-step with `semantic_legend::legend`).
const TT_MACRO: u32 = 0;
const TT_PROPERTY: u32 = 3;
const TT_STRING: u32 = 4;
const TM_INTERPOLATION: u32 = 1 << 0;
const TM_INERT: u32 = 1 << 1;
const TM_DIRECTIVE: u32 = 1 << 2;
const TM_CLOSER: u32 = 1 << 3;
const TM_WIKI: u32 = 1 << 4;

/// One decoded absolute semantic token: `(line, character, length, type, modifiers)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Tok {
    line: u32,
    character: u32,
    length: u32,
    token_type: u32,
    modifiers: u32,
}

fn tok(line: u32, character: u32, length: u32, token_type: u32, modifiers: u32) -> Tok {
    Tok {
        line,
        character,
        length,
        token_type,
        modifiers,
    }
}

/// A minimal valid `textDocument.semanticTokens` client capability.
fn semantic_tokens_client_capability() -> Value {
    json!({
        "requests": { "full": true, "range": true },
        "tokenTypes": [],
        "tokenModifiers": [],
        "formats": []
    })
}

/// Initialize params for a semantic-token-capable client. `encoding` is the only
/// position encoding the client offers, so the negotiated encoding is
/// deterministic; `refresh` advertises `workspace.semanticTokens.refreshSupport`.
fn semantic_capable_params(root: &std::path::Path, encoding: &str, refresh: bool) -> Value {
    let mut params = neovim_like_initialize_params(root);
    params["capabilities"]["general"]["positionEncodings"] = json!([encoding]);
    params["capabilities"]["textDocument"]["semanticTokens"] = semantic_tokens_client_capability();
    if refresh {
        params["capabilities"]["workspace"]["semanticTokens"] = json!({ "refreshSupport": true });
    }
    params
}

/// Reverses the LSP relative-delta encoding in a semantic-token response back to
/// absolute `(line, character, length, type, modifiers)` tuples.
fn decode_tokens(result: &Value) -> Vec<Tok> {
    let data = result["data"]
        .as_array()
        .expect("semantic-token data array");
    assert_eq!(
        data.len() % 5,
        0,
        "token data must be 5-integer groups: {data:?}"
    );
    let mut out = Vec::new();
    let mut line = 0u32;
    let mut character = 0u32;
    for group in data.chunks(5) {
        let field = |index: usize| group[index].as_u64().expect("token integer") as u32;
        let (delta_line, delta_start) = (field(0), field(1));
        if delta_line == 0 {
            character += delta_start;
        } else {
            line += delta_line;
            character = delta_start;
        }
        out.push(Tok {
            line,
            character,
            length: field(2),
            token_type: field(3),
            modifiers: field(4),
        });
    }
    out
}

fn semantic_full(fixture: &mut LspFixture<'_>, uri: &str) -> Vec<Tok> {
    let result = fixture
        .request(
            "textDocument/semanticTokens/full",
            json!({ "textDocument": { "uri": uri } }),
        )
        .result
        .expect("full semantic tokens");
    decode_tokens(&result)
}

fn semantic_range(
    fixture: &mut LspFixture<'_>,
    uri: &str,
    start: (u32, u32),
    end: (u32, u32),
) -> Vec<Tok> {
    let result = fixture
        .request(
            "textDocument/semanticTokens/range",
            json!({
                "textDocument": { "uri": uri },
                "range": {
                    "start": { "line": start.0, "character": start.1 },
                    "end": { "line": end.0, "character": end.1 }
                }
            }),
        )
        .result
        .expect("range semantic tokens");
    decode_tokens(&result)
}

/// Every semantic-token response must be strictly `(line, character)`-ordered
/// with no overlapping decoded span (spec criteria 4 and 10).
fn assert_ordered_nonoverlapping(tokens: &[Tok]) {
    for pair in tokens.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        assert!(
            (a.line, a.character) < (b.line, b.character),
            "tokens not strictly (line, char)-ordered: {a:?} then {b:?}"
        );
        if a.line == b.line {
            assert!(
                a.character + a.length <= b.character,
                "tokens overlap: {a:?} then {b:?}"
            );
        }
    }
}

#[test]
fn semantic_tokens_capability_is_gated_on_client_support() {
    // Criterion 6: only a client advertising `textDocument.semanticTokens` sees
    // the provider capability, and it publishes the frozen V1 legend with full +
    // range and no delta support.
    let workspace = LspWorkspace::new();

    let mut capable = LspFixture::start(&workspace);
    let result = capable.initialize(semantic_capable_params(workspace.path(), "utf-16", false));
    let provider = result["capabilities"]["semanticTokensProvider"].clone();
    assert_eq!(
        provider["legend"]["tokenTypes"],
        json!([
            "macro", "function", "variable", "property", "string", "number", "operator"
        ]),
        "capable client must receive the frozen token-type legend: {provider}"
    );
    assert_eq!(
        provider["legend"]["tokenModifiers"],
        json!([
            "interpolation",
            "inert",
            "directive",
            "closer",
            "wiki",
            "injected",
            "defaultLibrary",
            "readonly"
        ]),
        "capable client must receive the frozen modifier legend: {provider}"
    );
    assert_eq!(
        provider["full"],
        json!(true),
        "full support advertised: {provider}"
    );
    assert_eq!(
        provider["range"],
        json!(true),
        "range support advertised: {provider}"
    );
    assert!(
        provider["delta"].is_null(),
        "v1 advertises no delta support: {provider}"
    );
    capable.shutdown();

    // An incapable client (default Neovim params carry no `semanticTokens`
    // capability) sees no provider entry at all.
    let mut incapable = LspFixture::start(&workspace);
    let result = incapable.initialize(neovim_like_initialize_params(workspace.path()));
    assert!(
        result["capabilities"]["semanticTokensProvider"].is_null(),
        "incapable client must not see a semantic-token provider: {result}"
    );
    incapable.shutdown();
}

#[test]
fn semantic_tokens_full_interpolations_ordinary_inert_and_multiline() {
    // Criteria 1 and 4: an ordinary `{{ }}` interpolation, a `{{{ }}}` inert
    // literal, and a multi-line interpolation split into one token per line.
    let workspace = LspWorkspace::new();
    let text = "{{ title }} and {{{ verbatim }}}\n{{ a\nb }}\n";
    std::fs::write(workspace.path().join("doc.md"), text).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(semantic_capable_params(workspace.path(), "utf-16", false));
    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    open(&fixture, uri.as_str(), text);

    let full = semantic_full(&mut fixture, uri.as_str());
    assert_eq!(
        full,
        vec![
            tok(0, 0, 11, TT_MACRO, TM_INTERPOLATION),
            tok(0, 16, 16, TT_MACRO, TM_INTERPOLATION | TM_INERT),
            tok(1, 0, 4, TT_MACRO, TM_INTERPOLATION),
            tok(2, 0, 4, TT_MACRO, TM_INTERPOLATION),
        ]
    );
    assert_ordered_nonoverlapping(&full);

    fixture.shutdown();
}

#[test]
fn semantic_tokens_full_directive_token_classes() {
    // Criterion 2: keyword, structured target, option key, and option value, plus
    // the `closer` modifier on a structural closer.
    let workspace = LspWorkspace::new();
    let text = "::file ./doc.md when=env.DEBUG\n::end-block\n";
    std::fs::write(workspace.path().join("doc.md"), text).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(semantic_capable_params(workspace.path(), "utf-16", false));
    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    open(&fixture, uri.as_str(), text);

    let full = semantic_full(&mut fixture, uri.as_str());
    assert_eq!(
        full,
        vec![
            tok(0, 0, 6, TT_MACRO, TM_DIRECTIVE),              // ::file
            tok(0, 7, 8, TT_STRING, TM_DIRECTIVE),             // ./doc.md
            tok(0, 16, 4, TT_PROPERTY, TM_DIRECTIVE),          // when
            tok(0, 21, 9, TT_STRING, TM_DIRECTIVE),            // env.DEBUG
            tok(1, 0, 11, TT_MACRO, TM_DIRECTIVE | TM_CLOSER), // ::end-block
        ]
    );
    assert_ordered_nonoverlapping(&full);

    fixture.shutdown();
}

#[test]
fn semantic_tokens_full_wiki_segments_identical_for_resolved_and_unresolved() {
    // Criterion 3: bracket/separator machinery is `macro.wiki`, inner segments are
    // `string.wiki`, and the token shape is identical whether the target resolves.
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("Target.md"), "# Target\n").unwrap();
    let text = "[[doc#H|Alias]]\n\n[[Target]] and [[Missing]]\n";
    std::fs::write(workspace.path().join("Source.md"), text).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(semantic_capable_params(workspace.path(), "utf-16", false));
    let uri = url::Url::from_file_path(workspace.path().join("Source.md")).unwrap();
    open(&fixture, uri.as_str(), text);

    let full = semantic_full(&mut fixture, uri.as_str());
    assert_ordered_nonoverlapping(&full);

    // `[[doc#H|Alias]]`: brackets and `#`/`|` separators macro.wiki, segments string.wiki.
    let line0: Vec<Tok> = full
        .iter()
        .copied()
        .filter(|token| token.line == 0)
        .collect();
    assert_eq!(
        line0,
        vec![
            tok(0, 0, 2, TT_MACRO, TM_WIKI),  // [[
            tok(0, 2, 3, TT_STRING, TM_WIKI), // doc
            tok(0, 5, 1, TT_MACRO, TM_WIKI),  // #
            tok(0, 6, 1, TT_STRING, TM_WIKI), // H
            tok(0, 7, 1, TT_MACRO, TM_WIKI),  // |
            tok(0, 8, 5, TT_STRING, TM_WIKI), // Alias
            tok(0, 13, 2, TT_MACRO, TM_WIKI), // ]]
        ]
    );

    // The resolved `[[Target]]` and the unresolved `[[Missing]]` share a shape.
    let shape = |tokens: &[Tok]| {
        tokens
            .iter()
            .map(|token| (token.token_type, token.modifiers))
            .collect::<Vec<_>>()
    };
    let resolved: Vec<Tok> = full
        .iter()
        .copied()
        .filter(|token| token.line == 2 && token.character < 11)
        .collect();
    let unresolved: Vec<Tok> = full
        .iter()
        .copied()
        .filter(|token| token.line == 2 && token.character >= 15)
        .collect();
    assert_eq!(
        shape(&resolved),
        shape(&unresolved),
        "resolved and unresolved wiki links must share a token shape: {resolved:?} vs {unresolved:?}"
    );

    fixture.shutdown();
}

#[test]
fn semantic_tokens_encoding_utf8_vs_utf16_on_non_ascii() {
    // Criterion 4: the same interpolation lands at a different column in UTF-8 vs
    // UTF-16 because the preceding `é` is two bytes but one UTF-16 unit.
    let workspace = LspWorkspace::new();
    let text = "é {{ x }}\n";
    std::fs::write(workspace.path().join("doc.md"), text).unwrap();
    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();

    let mut utf8 = LspFixture::start(&workspace);
    utf8.initialize(semantic_capable_params(workspace.path(), "utf-8", false));
    open(&utf8, uri.as_str(), text);
    let utf8_tokens = semantic_full(&mut utf8, uri.as_str());
    // Byte column: "é " is 3 bytes.
    assert_eq!(utf8_tokens, vec![tok(0, 3, 7, TT_MACRO, TM_INTERPOLATION)]);
    utf8.shutdown();

    let mut utf16 = LspFixture::start(&workspace);
    utf16.initialize(semantic_capable_params(workspace.path(), "utf-16", false));
    open(&utf16, uri.as_str(), text);
    let utf16_tokens = semantic_full(&mut utf16, uri.as_str());
    // UTF-16 column: "é " is 2 units.
    assert_eq!(utf16_tokens, vec![tok(0, 2, 7, TT_MACRO, TM_INTERPOLATION)]);
    utf16.shutdown();
}

#[test]
fn semantic_tokens_crlf_multiline_splits_per_line() {
    // Criterion 4: a multi-line interpolation in a CRLF document splits per line,
    // excluding the line terminators.
    let workspace = LspWorkspace::new();
    let text = "{{ a\r\nb }}\r\n";
    std::fs::write(workspace.path().join("doc.md"), text).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(semantic_capable_params(workspace.path(), "utf-16", false));
    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    open(&fixture, uri.as_str(), text);

    let full = semantic_full(&mut fixture, uri.as_str());
    assert_eq!(
        full,
        vec![
            tok(0, 0, 4, TT_MACRO, TM_INTERPOLATION), // {{ a
            tok(1, 0, 4, TT_MACRO, TM_INTERPOLATION), // b }}
        ]
    );
    assert_ordered_nonoverlapping(&full);

    fixture.shutdown();
}

#[test]
fn semantic_tokens_range_is_full_intersected() {
    // Criterion 9: a range response is exactly the full response intersected and
    // clipped to the requested half-open range — including a boundary inside a
    // token and a range that crosses a line ending.
    let workspace = LspWorkspace::new();
    let text = "{{aaa}} {{bbb}}\nzz {{ccc}}\n";
    std::fs::write(workspace.path().join("doc.md"), text).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(semantic_capable_params(workspace.path(), "utf-16", false));
    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    open(&fixture, uri.as_str(), text);

    let full = semantic_full(&mut fixture, uri.as_str());
    assert_eq!(
        full,
        vec![
            tok(0, 0, 7, TT_MACRO, TM_INTERPOLATION),
            tok(0, 8, 7, TT_MACRO, TM_INTERPOLATION),
            tok(1, 3, 7, TT_MACRO, TM_INTERPOLATION),
        ]
    );

    // A single-line range whose start lands inside the first token.
    let single = semantic_range(&mut fixture, uri.as_str(), (0, 3), (0, 10));
    assert_eq!(
        single,
        vec![
            tok(0, 3, 4, TT_MACRO, TM_INTERPOLATION), // "{{aaa}}" clipped to cols 3..7
            tok(0, 8, 2, TT_MACRO, TM_INTERPOLATION), // "{{bbb}}" clipped to cols 8..10
        ]
    );
    assert_ordered_nonoverlapping(&single);

    // A range crossing the line ending: line-0 tail plus a clipped line-1 head.
    let across = semantic_range(&mut fixture, uri.as_str(), (0, 10), (1, 6));
    assert_eq!(
        across,
        vec![
            tok(0, 10, 5, TT_MACRO, TM_INTERPOLATION), // "{{bbb}}" clipped to cols 10..15
            tok(1, 3, 3, TT_MACRO, TM_INTERPOLATION),  // "{{ccc}}" clipped to cols 3..6
        ]
    );
    assert_ordered_nonoverlapping(&across);

    fixture.shutdown();
}

#[test]
fn semantic_tokens_family_precedence_full_and_range() {
    // Criterion 10: an interpolation inside a directive option value proves F1
    // owns the `{{ }}` bytes and clips the F2 string around it, and the wiki
    // separators exercise structural-subtoken precedence — for both requests.
    let workspace = LspWorkspace::new();
    let text = "::file ./z.md when=\"{{ e }}\"\nSee [[doc#H]] here.\n";
    std::fs::write(workspace.path().join("doc.md"), text).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(semantic_capable_params(workspace.path(), "utf-16", false));
    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    open(&fixture, uri.as_str(), text);

    let full = semantic_full(&mut fixture, uri.as_str());
    assert_eq!(
        full,
        vec![
            tok(0, 0, 6, TT_MACRO, TM_DIRECTIVE),      // ::file
            tok(0, 7, 6, TT_STRING, TM_DIRECTIVE),     // ./z.md
            tok(0, 14, 4, TT_PROPERTY, TM_DIRECTIVE),  // when
            tok(0, 19, 1, TT_STRING, TM_DIRECTIVE),    // opening quote (F2, clipped)
            tok(0, 20, 7, TT_MACRO, TM_INTERPOLATION), // {{ e }} (F1 owns the interior)
            tok(0, 27, 1, TT_STRING, TM_DIRECTIVE),    // closing quote (F2, clipped)
            tok(1, 4, 2, TT_MACRO, TM_WIKI),           // [[
            tok(1, 6, 3, TT_STRING, TM_WIKI),          // doc
            tok(1, 9, 1, TT_MACRO, TM_WIKI),           // # (structural separator over the frame)
            tok(1, 10, 1, TT_STRING, TM_WIKI),         // H
            tok(1, 11, 2, TT_MACRO, TM_WIKI),          // ]]
        ]
    );
    assert_ordered_nonoverlapping(&full);

    // A range starting inside the interpolation keeps the precedence: F1 owns the
    // interior, the trailing quote stays F2.
    let ranged = semantic_range(&mut fixture, uri.as_str(), (0, 22), (0, 28));
    assert_eq!(
        ranged,
        vec![
            tok(0, 22, 5, TT_MACRO, TM_INTERPOLATION), // "{{ e }}" clipped to cols 22..27
            tok(0, 27, 1, TT_STRING, TM_DIRECTIVE),    // closing quote
        ]
    );
    assert_ordered_nonoverlapping(&ranged);

    fixture.shutdown();
}

#[test]
fn semantic_tokens_master_switch_toggles_and_requests_refresh() {
    // Criterion 7: a runtime `true -> false -> true` master-switch transition
    // suppresses and restores emission without a restart, requesting a refresh
    // each time the capable client honors one.
    let workspace = LspWorkspace::new();
    let text = "Body {{ title }} here.\n";
    std::fs::write(workspace.path().join("doc.md"), text).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(semantic_capable_params(workspace.path(), "utf-16", true));
    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    open(&fixture, uri.as_str(), text);

    let enabled = semantic_full(&mut fixture, uri.as_str());
    assert_eq!(enabled, vec![tok(0, 5, 11, TT_MACRO, TM_INTERPOLATION)]);

    // Disable → refresh requested, then a live request returns an empty stream.
    fixture.notify(
        "workspace/didChangeConfiguration",
        json!({ "settings": { "dmls": { "semantic_tokens": { "enable": false } } } }),
    );
    assert!(
        fixture.wait_for_server_request("workspace/semanticTokens/refresh"),
        "disabling emission must request a refresh"
    );
    assert!(
        semantic_full(&mut fixture, uri.as_str()).is_empty(),
        "the master switch must suppress emission without a restart"
    );

    // Re-enable → refresh requested again, tokens return identically.
    fixture.notify(
        "workspace/didChangeConfiguration",
        json!({ "settings": { "dmls": { "semantic_tokens": { "enable": true } } } }),
    );
    assert!(
        fixture.wait_for_server_request("workspace/semanticTokens/refresh"),
        "re-enabling emission must request a refresh"
    );
    assert_eq!(semantic_full(&mut fixture, uri.as_str()), enabled);

    fixture.shutdown();
}

#[test]
fn semantic_tokens_two_configs_issue_distinct_refreshes_routed_through_loop() {
    // Criterion 7, through the real router loop: two token-affecting config
    // changes sent before either refresh is answered must issue two distinct
    // `workspace/semanticTokens/refresh` request ids, and routing a success and
    // an error `Message::Response` back into the `RefreshLedger` must neither
    // terminate nor disturb the session.
    let workspace = LspWorkspace::new();
    let text = "Body {{ title }} here.\n";
    std::fs::write(workspace.path().join("doc.md"), text).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(semantic_capable_params(workspace.path(), "utf-16", true));
    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    open(&fixture, uri.as_str(), text);

    let enabled = semantic_full(&mut fixture, uri.as_str());
    assert_eq!(enabled, vec![tok(0, 5, 11, TT_MACRO, TM_INTERPOLATION)]);

    // Two token-affecting changes back-to-back, before replying to either
    // refresh: disabling then re-enabling the master switch each warrants a
    // refresh, so the ledger must allocate two ids in flight at once.
    fixture.notify(
        "workspace/didChangeConfiguration",
        json!({ "settings": { "dmls": { "semantic_tokens": { "enable": false } } } }),
    );
    fixture.notify(
        "workspace/didChangeConfiguration",
        json!({ "settings": { "dmls": { "semantic_tokens": { "enable": true } } } }),
    );

    let first = fixture
        .take_server_request("workspace/semanticTokens/refresh")
        .expect("first refresh request");
    let second = fixture
        .take_server_request("workspace/semanticTokens/refresh")
        .expect("second refresh request");
    assert_ne!(
        first.id, second.id,
        "two in-flight refreshes must carry distinct request ids: {:?} vs {:?}",
        first.id, second.id
    );

    // Answer the first with a success and the second with a client rejection;
    // both route through the loop's `Message::Response` arm. The error must be
    // retired at warn (not fail the loop), the success retired quietly.
    fixture.respond(Response::new_ok(first.id.clone(), Value::Null));
    fixture.respond(Response::new_err(
        second.id.clone(),
        -32803,
        "client rejected refresh".to_string(),
    ));

    // The session stays fully responsive: a normal follow-up request answers,
    // and the net `false -> true` toggle leaves the token stream restored.
    assert_eq!(
        semantic_full(&mut fixture, uri.as_str()),
        enabled,
        "the server must remain responsive after routing both refresh responses"
    );

    fixture.shutdown();
}

#[test]
fn semantic_tokens_config_applies_without_refresh_capability() {
    // Criterion 7: a client that does not honor refresh still sees the new config
    // on every later request, and the server sends no refresh it cannot use.
    let workspace = LspWorkspace::new();
    let text = "Body {{ title }} here.\n";
    std::fs::write(workspace.path().join("doc.md"), text).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(semantic_capable_params(workspace.path(), "utf-16", false));
    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    open(&fixture, uri.as_str(), text);

    assert_eq!(
        semantic_full(&mut fixture, uri.as_str()),
        vec![tok(0, 5, 11, TT_MACRO, TM_INTERPOLATION)]
    );

    fixture.notify(
        "workspace/didChangeConfiguration",
        json!({ "settings": { "dmls": { "semantic_tokens": { "enable": false } } } }),
    );
    // The next request (which also pumps any server-initiated message) reflects
    // the new config.
    assert!(
        semantic_full(&mut fixture, uri.as_str()).is_empty(),
        "config must apply to later requests even without refresh support"
    );
    assert!(
        !fixture
            .buffered_server_requests()
            .iter()
            .any(|request| request.method == "workspace/semanticTokens/refresh"),
        "a refresh must not be sent to a client that does not support it"
    );

    fixture.shutdown();
}

#[test]
fn semantic_tokens_wiki_enable_suppresses_only_f4() {
    // Criterion 7: `wiki.enable = false` drops F4 wiki tokens while leaving F1
    // interpolation tokens untouched.
    let workspace = LspWorkspace::new();
    let text = "{{ a }} [[doc]]\n";
    std::fs::write(workspace.path().join("doc.md"), text).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(semantic_capable_params(workspace.path(), "utf-16", false));
    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    open(&fixture, uri.as_str(), text);

    let full = semantic_full(&mut fixture, uri.as_str());
    assert!(
        full.iter().any(|token| token.modifiers & TM_WIKI != 0),
        "wiki tokens must be present by default: {full:?}"
    );

    fixture.notify(
        "workspace/didChangeConfiguration",
        json!({ "settings": { "dmls": { "wiki": { "enable": false } } } }),
    );
    let suppressed = semantic_full(&mut fixture, uri.as_str());
    assert!(
        suppressed
            .iter()
            .all(|token| token.modifiers & TM_WIKI == 0),
        "wiki.enable = false must suppress every F4 token: {suppressed:?}"
    );
    assert_eq!(
        suppressed,
        vec![tok(0, 0, 7, TT_MACRO, TM_INTERPOLATION)],
        "the F1 interpolation must survive the wiki gate: {suppressed:?}"
    );

    fixture.shutdown();
}

#[test]
fn meta_schema_phase1_schema_hover_uses_nominal_type() {
    let workspace = LspWorkspace::new();
    let text = "---\n$schema:\n  title: string\ntitle: Hello\n---\nBody\n";
    let path = workspace.path().join("doc.md");
    std::fs::write(&path, text).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(path).unwrap();
    open(&fixture, uri.as_str(), text);

    let markup = hover_markup(&mut fixture, uri.as_str(), 1, 2);
    println!("{markup}");
    assert!(
        markup.contains("Type: **schema**"),
        "schema hover: {markup}"
    );
    assert!(!markup.contains("Type: **any**"), "schema hover: {markup}");
    assert!(
        markup.contains("Declares an inline SimplifiedSchema mapping"),
        "schema control hover includes the base description: {markup}"
    );

    fixture.shutdown();
}

#[test]
fn meta_schema_phase7_inline_hover_completion_and_diagnostics() {
    let workspace = LspWorkspace::new();
    let valid = concat!(
        "---\n",
        "$schema:\n",
        "  definition: type-definition\n",
        "  quoted_definition: type-definition\n",
        "definition:\n",
        "  - string(required)\n",
        "  - nested: number\n",
        "quoted_definition: 'number(required)'\n",
        "---\n\nbody\n",
    );
    let valid_path = workspace.path().join("valid.md");
    std::fs::write(&valid_path, valid).unwrap();

    let partial = "---\n$schema:\n  title: str\n---\n\nbody\n";
    let partial_path = workspace.path().join("partial.md");
    std::fs::write(&partial_path, partial).unwrap();

    let invalid = concat!(
        "---\n",
        "$schema:\n",
        "  definition: type-definition\n",
        "definition: string(nope)\n",
        "---\n\nbody\n",
    );
    let invalid_path = workspace.path().join("invalid.md");
    std::fs::write(&invalid_path, invalid).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));

    let valid_uri = url::Url::from_file_path(valid_path).unwrap();
    open(&fixture, valid_uri.as_str(), valid);
    let hover = hover_markup(&mut fixture, valid_uri.as_str(), 4, 3);
    assert!(hover.contains("Type: **type-definition**"), "{hover}");
    assert!(hover.contains("Declares: **string | object**"), "{hover}");
    assert!(hover.contains("Required"), "{hover}");
    let quoted_hover = hover_markup(&mut fixture, valid_uri.as_str(), 7, 3);
    assert!(
        quoted_hover.contains("Declares: **number**"),
        "{quoted_hover}"
    );
    assert!(quoted_hover.contains("Required"), "{quoted_hover}");

    let partial_uri = url::Url::from_file_path(partial_path).unwrap();
    open(&fixture, partial_uri.as_str(), partial);
    let completion = fixture
        .request(
            "textDocument/completion",
            json!({
                "textDocument": { "uri": partial_uri.as_str() },
                "position": { "line": 2, "character": 12 }
            }),
        )
        .result
        .expect("inline schema completion");
    assert!(
        completion
            .as_array()
            .expect("completion array")
            .iter()
            .any(|item| item["label"] == json!("string")),
        "inline schema completion is descriptor-driven: {completion:?}"
    );

    let invalid_uri = url::Url::from_file_path(invalid_path).unwrap();
    open(&fixture, invalid_uri.as_str(), invalid);
    let diagnostics = fixture.wait_for_diagnostics(invalid_uri.as_str());
    let specialized: Vec<&Value> = diagnostics
        .iter()
        .filter(|diagnostic| crate::common::matches_event_code(diagnostic, "dm.schema.invalid_type_definition"))
        .collect();
    assert_eq!(specialized.len(), 1, "{diagnostics:?}");
    assert!(
        diagnostics
            .iter()
            .all(|diagnostic| !crate::common::matches_event_code(diagnostic, "parameters/invalid-value")),
        "the generic keyword failure is replaced: {diagnostics:?}"
    );
    // The unknown constraint token, not the whole value.
    assert_eq!(
        specialized[0]["range"]["start"],
        json!({ "line": 3, "character": 19 })
    );
    assert_eq!(
        specialized[0]["range"]["end"],
        json!({ "line": 3, "character": 23 })
    );

    fixture.shutdown();
}

/// A block-sequence `type-definition` value's span starts at its first `-`,
/// partway into the line. The malformed arm after it is still ranged exactly,
/// at its unknown constraint token, because the value is read from the start
/// of that line with every item's authored column intact; read from the `-`,
/// the first item would seem to continue onto the second.
#[test]
fn a_malformed_arm_after_the_first_block_sequence_item_is_ranged_exactly() {
    let workspace = LspWorkspace::new();
    let text = concat!(
        "---\n",
        "$schema:\n",
        "  definition: type-definition\n",
        "definition:\n",
        "  - number\n",
        "  - boolean(bogus(1))\n",
        "---\n\nbody\n",
    );
    let path = workspace.path().join("sequence-arm.md");
    std::fs::write(&path, text).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(path).unwrap();
    open(&fixture, uri.as_str(), text);

    let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
    let definition_errors: Vec<&Value> = diagnostics
        .iter()
        .filter(|diagnostic| crate::common::matches_event_code(diagnostic, "dm.schema.invalid_type_definition"))
        .collect();
    assert_eq!(definition_errors.len(), 1, "{diagnostics:#?}");
    assert_eq!(
        definition_errors[0]["range"],
        json!({
            "start": { "line": 5, "character": 12 },
            "end": { "line": 5, "character": 17 }
        }),
        "{diagnostics:#?}"
    );

    fixture.shutdown();
}

#[test]
fn schema_definition_errors_are_independent_and_property_ranged() {
    let workspace = LspWorkspace::new();
    let text = concat!(
        "---\n",
        "$schema:\n",
        "  bad_string: string(integer)\n",
        "  valid_neighbor: string(required;eager)\n",
        "  bad_boolean: boolean(min(1))\n",
        "valid_neighbor: ready\n",
        "---\n\nbody\n",
    );
    let path = workspace.path().join("aggregate-errors.md");
    std::fs::write(&path, text).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(path).unwrap();
    open(&fixture, uri.as_str(), text);

    let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
    let mut definition_errors: Vec<&Value> = diagnostics
        .iter()
        .filter(|diagnostic| {
            crate::common::matches_event_code(diagnostic, "dm.schema.invalid_type_definition")
        })
        .collect();
    definition_errors.sort_by_key(|diagnostic| {
        diagnostic["range"]["start"]["line"].as_u64().unwrap()
    });
    assert_eq!(definition_errors.len(), 2, "{diagnostics:#?}");
    assert_eq!(
        definition_errors[0]["range"],
        json!({
            "start": { "line": 2, "character": 14 },
            "end": { "line": 2, "character": 29 }
        })
    );
    assert_eq!(
        definition_errors[1]["range"],
        json!({
            "start": { "line": 4, "character": 15 },
            "end": { "line": 4, "character": 30 }
        })
    );

    let hover = hover_markup(&mut fixture, uri.as_str(), 3, 20);
    assert!(hover.contains("Type: **type-definition**"), "{hover}");
    assert!(hover.contains("Declares: **string**"), "{hover}");
    assert!(hover.contains("Eager"), "{hover}");
    assert!(!hover.contains("bad_string"), "{hover}");
    assert!(!hover.contains("bad_boolean"), "{hover}");

    fixture.shutdown();
}

/// Darkmatter's single authority for `eager` wording. Every DMLS surface
/// (completion detail, both hover bodies) must reproduce this string; a
/// DMLS-local paraphrase is the drift this fixture group exists to catch.
fn eager_catalog_description() -> &'static str {
    darkmatter::markdown::schemas::schema_constraint_descriptors()
        .iter()
        .find(|descriptor| descriptor.keyword == "eager")
        .expect("the Darkmatter catalog declares `eager`")
        .description
}

#[test]
fn eager_schema_fixture_is_clean_and_catalog_driven() {
    let workspace = LspWorkspace::new();
    // `spec` is declared `file(eager)` and deliberately omitted: eager alone
    // never obliges presence, so an absent eager-only property is clean.
    let text = concat!(
        "---\n",
        "$schema:\n",
        "  prompt: string(required;eager)\n",
        "  attempts: number(eager)\n",
        "  metadata: object(eager)\n",
        "  researched_on: datetime(eager)\n",
        "  spec: file(eager)\n",
        "prompt: Research the products\n",
        "attempts: 1\n",
        "metadata: {}\n",
        "researched_on: '2026-09-05T00:00:00Z'\n",
        "---\n\nbody\n",
    );
    let path = workspace.path().join("eager-types.md");
    std::fs::write(&path, text).unwrap();

    let partial = "---\n$schema:\n  prompt: string(ea\n---\n\nbody\n";
    let partial_path = workspace.path().join("eager-completion.md");
    std::fs::write(&partial_path, partial).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(path).unwrap();
    open(&fixture, uri.as_str(), text);
    let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
    assert!(
        diagnostics.is_empty(),
        "valid eager declarations must produce no diagnostics: {diagnostics:#?}"
    );

    let partial_uri = url::Url::from_file_path(partial_path).unwrap();
    open(&fixture, partial_uri.as_str(), partial);
    let completion = fixture
        .request(
            "textDocument/completion",
            json!({
                "textDocument": { "uri": partial_uri.as_str() },
                "position": { "line": 2, "character": 19 }
            }),
        )
        .result
        .expect("eager constraint completion");
    let eager = completion
        .as_array()
        .expect("completion array")
        .iter()
        .find(|item| item["label"] == json!("eager"))
        .expect("Darkmatter's eager descriptor reaches DMLS completion");
    // Catalog-driven: byte-identical to `schema_constraint_descriptors()`.
    assert_eq!(eager["detail"], json!(eager_catalog_description()));
    // …and the wording states the independent-axis contract rather than the
    // retired "eager requires the containing property" claim.
    let detail = eager["detail"].as_str().expect("string detail");
    assert!(
        detail.contains("absence is allowed unless `required` is also declared"),
        "the eager completion must say absence is allowed: {detail}"
    );
    assert!(
        !detail.contains("Requires the containing property"),
        "the retired presence claim must not return: {detail}"
    );

    fixture.shutdown();
}

/// Strict mode is the only mode that can discriminate `eager` from `required`:
/// outside it DMLS suppresses *every* `missing_required`, so a default-mode
/// fixture would stay green even if eager were compiled as a presence rule.
///
/// Every property here is omitted. Four must stay clean: `spec` (eager-only
/// scalar), `items` (`file(eager)[]`, eager owned by the items), `refs`
/// (`file[](eager)`, eager owned by the array property), and `notes` (plain
/// optional, the no-constraint control). `plan` (`required; eager`) is the sole
/// permitted diagnosed absence.
const STRICT_EAGER_ABSENCE_DOC: &str = concat!(
    "---\n",
    "$schema:\n",
    "  spec: string(eager)\n",
    "  items: file(eager)[]\n",
    "  refs: file[](eager)\n",
    "  notes: string\n",
    "  plan: string(required; eager)\n",
    "title: Hello\n",
    "---\n",
    "\n",
    "body\n",
);

#[test]
fn strict_mode_diagnoses_absent_required_eager_but_never_absent_eager_only() {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join(".dmls.toml"), "[schema]\nstrict = true\n").unwrap();
    let path = workspace.path().join("absence.md");
    std::fs::write(&path, STRICT_EAGER_ABSENCE_DOC).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(&path).unwrap();
    open(&fixture, uri.as_str(), STRICT_EAGER_ABSENCE_DOC);

    let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
    let missing: Vec<&Value> = diagnostics
        .iter()
        .filter(|diagnostic| crate::common::matches_event_code(diagnostic, "parameters/missing"))
        .collect();
    assert_eq!(
        missing.len(),
        1,
        "only the `required; eager` control may be diagnosed absent: {diagnostics:#?}"
    );
    let message = missing[0]["message"].as_str().expect("message");
    assert!(message.contains("plan"), "{message}");
    for eager_only in ["spec", "items", "refs", "notes"] {
        assert!(
            !message.contains(eager_only),
            "`{eager_only}` is optional and must not be diagnosed absent: {message}"
        );
    }
    assert_eq!(missing[0]["severity"], json!(1), "{:#?}", missing[0]);
    assert_eq!(missing[0]["source"], json!("darkmatter.schema"));
    // Ranged on the frontmatter mapping that should have carried the key —
    // a missing key has no value node of its own.
    assert_eq!(
        missing[0]["range"],
        json!({
            "start": { "line": 1, "character": 0 },
            "end": { "line": 8, "character": 0 }
        }),
        "{:#?}",
        missing[0]
    );

    fixture.shutdown();
}

/// How many required properties a document declares must not change *whether*
/// their absence is reported.
///
/// `jsonschema` 0.42 compiled no `required` validator at all when a `required`
/// array held exactly two names and its parent object also carried
/// `properties`, on the assumption that the `properties` compiler would emit a
/// fused properties-plus-required validator — which it only did below an
/// internal 15-property threshold. Every Darkmatter document is merged against
/// a 16-property baseline, so every strict-mode document with exactly two
/// required properties published a false-clean verdict while one, three, and
/// four all diagnosed correctly. Upstream fixed the shape in 0.46.1; this
/// workspace runs 0.55.
///
/// Each case is `(file stem, document, diagnosed property names, closing
/// `---` line)`. A missing key has no value node, so the diagnostic ranges the
/// frontmatter mapping: line 1 through the closing fence. That end line moves
/// with each fixture, so pinning it per case is a real range assertion rather
/// than a restatement of the document.
#[allow(clippy::type_complexity)]
const STRICT_REQUIRED_COUNT_CASES: &[(&str, &str, &[&str], u32)] = &[
    (
        "one",
        concat!(
            "---\n",
            "$schema:\n",
            "  alpha: string(required)\n",
            "title: Hello\n",
            "---\n",
            "\n",
            "body\n",
        ),
        &["alpha"],
        4,
    ),
    // The regressing case: exactly two, required-only. Also the review's
    // "two required-only properties" control.
    (
        "two",
        concat!(
            "---\n",
            "$schema:\n",
            "  alpha: string(required)\n",
            "  bravo: string(required)\n",
            "title: Hello\n",
            "---\n",
            "\n",
            "body\n",
        ),
        &["alpha", "bravo"],
        5,
    ),
    (
        "three",
        concat!(
            "---\n",
            "$schema:\n",
            "  alpha: string(required)\n",
            "  bravo: string(required)\n",
            "  charlie: string(required)\n",
            "title: Hello\n",
            "---\n",
            "\n",
            "body\n",
        ),
        &["alpha", "bravo", "charlie"],
        6,
    ),
    (
        "four",
        concat!(
            "---\n",
            "$schema:\n",
            "  alpha: string(required)\n",
            "  bravo: string(required)\n",
            "  charlie: string(required)\n",
            "  delta: string(required)\n",
            "title: Hello\n",
            "---\n",
            "\n",
            "body\n",
        ),
        &["alpha", "bravo", "charlie", "delta"],
        7,
    ),
    // Two `required; eager`: presence is owned by `required`, so adding
    // `eager` must neither add nor remove a diagnosis.
    (
        "two_required_eager",
        concat!(
            "---\n",
            "$schema:\n",
            "  alpha: string(required; eager)\n",
            "  bravo: string(required; eager)\n",
            "title: Hello\n",
            "---\n",
            "\n",
            "body\n",
        ),
        &["alpha", "bravo"],
        5,
    ),
    // One of the pair supplied: exactly the omitted one is diagnosed. Under
    // the upstream defect this case was silent too.
    (
        "two_one_supplied",
        concat!(
            "---\n",
            "$schema:\n",
            "  alpha: string(required)\n",
            "  bravo: string(required)\n",
            "alpha: supplied\n",
            "title: Hello\n",
            "---\n",
            "\n",
            "body\n",
        ),
        &["bravo"],
        6,
    ),
];

#[test]
fn strict_mode_reports_every_absent_required_property_at_any_required_count() {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join(".dmls.toml"), "[schema]\nstrict = true\n").unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));

    for (stem, document, expected, fence_line) in STRICT_REQUIRED_COUNT_CASES {
        let path = workspace.path().join(format!("{stem}.md"));
        std::fs::write(&path, document).unwrap();
        let uri = url::Url::from_file_path(&path).unwrap();
        open(&fixture, uri.as_str(), document);

        let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
        let missing: Vec<&Value> = diagnostics
            .iter()
            .filter(|diagnostic| crate::common::matches_event_code(diagnostic, "parameters/missing"))
            .collect();

        assert_eq!(
            missing.len(),
            expected.len(),
            "[{stem}] expected {} missing-required diagnostics: {diagnostics:#?}",
            expected.len(),
        );

        // Matched by name rather than by position: publish order is not part
        // of the contract, one diagnostic per omitted property is.
        for property in *expected {
            let named: Vec<&&Value> = missing
                .iter()
                .filter(|diagnostic| {
                    diagnostic["message"]
                        .as_str()
                        .is_some_and(|message| message.contains(property))
                })
                .collect();
            assert_eq!(
                named.len(),
                1,
                "[{stem}] exactly one diagnostic must name `{property}`: {missing:#?}"
            );
            let diagnostic = named[0];
            assert_eq!(diagnostic["severity"], json!(1), "[{stem}] {diagnostic:#?}");
            assert_eq!(diagnostic["source"], json!("darkmatter.schema"));
            assert_eq!(
                diagnostic["range"],
                json!({
                    "start": { "line": 1, "character": 0 },
                    "end": { "line": fence_line, "character": 0 }
                }),
                "[{stem}] {diagnostic:#?}"
            );
        }
    }

    fixture.shutdown();
}

/// `attempts` is eager-only and supplied with a non-numeric scalar; `spec` is
/// eager-only and supplied with a mapping where a file reference belongs. Both
/// must be diagnosed by the shared Darkmatter validator at the *value* range.
/// `notes` (eager-only, valid) and `plan` (eager-only, absent) are the controls
/// that must stay clean.
const SUPPLIED_EAGER_VALUE_DOC: &str = concat!(
    "---\n",
    "$schema:\n",
    "  attempts: number(eager)\n",
    "  spec: file(eager)\n",
    "  notes: string(eager)\n",
    "  plan: file(eager)\n",
    "attempts: not-a-number\n",
    "spec:\n",
    "  nested: 1\n",
    "notes: fine\n",
    "---\n",
    "\n",
    "body\n",
);

#[test]
fn supplied_invalid_eager_values_are_diagnosed_on_the_value_range() {
    let workspace = LspWorkspace::new();
    let path = workspace.path().join("supplied.md");
    std::fs::write(&path, SUPPLIED_EAGER_VALUE_DOC).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(&path).unwrap();
    open(&fixture, uri.as_str(), SUPPLIED_EAGER_VALUE_DOC);

    let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
    let attempts = diagnostics
        .iter()
        .find(|diagnostic| {
            crate::common::matches_event_code(diagnostic, "parameters/invalid-type")
                && diagnostic["message"]
                    .as_str()
                    .is_some_and(|message| message.contains("not-a-number"))
        })
        .unwrap_or_else(|| panic!("a supplied eager scalar must still be typed: {diagnostics:#?}"));
    assert_eq!(attempts["source"], json!("darkmatter.schema"));
    assert_eq!(attempts["severity"], json!(1));
    // Exactly the scalar on line 6, not the `$schema` block and not the
    // property definition on line 2.
    assert_eq!(
        attempts["range"],
        json!({
            "start": { "line": 6, "character": 10 },
            "end": { "line": 6, "character": 22 }
        }),
        "{attempts:#?}"
    );

    // A mapping where a `file(eager)` reference belongs is rejected on the
    // supplied value, whose span covers the nested mapping only.
    let spec = diagnostics
        .iter()
        .find(|diagnostic| {
            matches!(
                diagnostic["code"].as_str(),
                Some("parameters/invalid-type" | "parameters/invalid-value")
            ) && diagnostic["range"]["start"]["line"] == json!(8)
        })
        .unwrap_or_else(|| panic!("a supplied eager file value must be typed: {diagnostics:#?}"));
    assert_eq!(
        spec["range"],
        json!({
            "start": { "line": 8, "character": 2 },
            "end": { "line": 9, "character": 0 }
        }),
        "{spec:#?}"
    );

    // Controls: the valid eager sibling and the absent eager sibling are clean.
    for control in ["notes", "plan"] {
        assert!(
            diagnostics.iter().all(|diagnostic| {
                diagnostic["message"]
                    .as_str()
                    .is_none_or(|message| !message.contains(control))
            }),
            "`{control}` must not be diagnosed: {diagnostics:#?}"
        );
    }
    assert!(
        diagnostics
            .iter()
            .all(|diagnostic| !crate::common::matches_event_code(diagnostic, "parameters/missing")),
        "eager alone never obliges presence: {diagnostics:#?}"
    );

    fixture.shutdown();
}

/// One `$schema` property `p` declared as `declaration` and supplied as
/// `value`, so both hover surfaces can be requested from the same document.
///
/// Line 2 is always the definition (`  p: …`) and line 3 the instance (`p: …`),
/// which keeps every fixture's expected hover ranges identical.
fn single_property_document(declaration: &str, value: &str) -> String {
    format!("---\n$schema:\n  p: {declaration}\np: {value}\n---\n\nbody\n")
}

/// The `$schema` definition key `p` on line 2.
const DEFINITION_KEY: (u32, u32) = (2, 2);
/// The frontmatter instance key `p` on line 3.
const INSTANCE_KEY: (u32, u32) = (3, 0);

/// Opens a fresh single-property document and returns
/// `(definition_hover, instance_hover)` — the two hover responses AC4 and AC8
/// contrast. Each declaration gets its own file so an earlier fixture's
/// diagnostics or overlay state cannot leak into the next.
fn hover_surfaces(
    fixture: &mut LspFixture<'_>,
    workspace: &std::path::Path,
    name: &str,
    declaration: &str,
    value: &str,
) -> (Value, Value) {
    let text = single_property_document(declaration, value);
    let path = workspace.join(name);
    std::fs::write(&path, &text).unwrap();
    let uri = url::Url::from_file_path(&path).unwrap();
    open(fixture, uri.as_str(), &text);
    let definition = hover_value(fixture, uri.as_str(), DEFINITION_KEY.0, DEFINITION_KEY.1);
    let instance = hover_value(fixture, uri.as_str(), INSTANCE_KEY.0, INSTANCE_KEY.1);
    (definition, instance)
}

fn hover_body(hover: &Value) -> &str {
    hover["contents"]["value"].as_str().unwrap_or_default()
}

/// The four `required`/`eager` cells, on both hover surfaces, through a real
/// LSP session: `(declaration, instance value, shows Required, shows eager)`.
const HOVER_MATRIX: &[(&str, &str, bool, bool)] = &[
    ("string", "alpha", false, false),
    ("string(eager)", "alpha", false, true),
    ("string(required)", "alpha", true, false),
    ("string(required; eager)", "alpha", true, true),
    // Array placement: `file(eager)[]` owns the items, `file[](eager)` owns the
    // property. Neither spelling makes the property present.
    ("file(eager)[]", "[]", false, true),
    ("file[](eager)", "[]", false, true),
    // Array-level `required` is a presence rule and must keep its marker.
    ("file[](required)", "[]", true, false),
    ("file[](required; eager)", "[]", true, true),
];

#[test]
fn eager_and_required_hover_independently_on_both_surfaces() {
    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let description = eager_catalog_description();

    for (index, (declaration, value, shows_required, shows_eager)) in
        HOVER_MATRIX.iter().enumerate()
    {
        let (definition, instance) = hover_surfaces(
            &mut fixture,
            workspace.path(),
            &format!("matrix-{index}.md"),
            declaration,
            value,
        );
        for (surface, hover) in [("definition", &definition), ("instance", &instance)] {
            let body = hover_body(hover);
            assert!(
                body.starts_with("**`p`**"),
                "`{declaration}` {surface} hover must describe `p`: {body}"
            );
            assert_eq!(
                body.contains("Required"),
                *shows_required,
                "`{declaration}` {surface} hover presence marker: {body}"
            );
            assert_eq!(
                body.contains(description),
                *shows_eager,
                "`{declaration}` {surface} hover eager wording: {body}"
            );
        }

        // Ranges stay on the hovered key: the property definition inside
        // `$schema`, and the supplied instance key — never the `$schema` block.
        assert_eq!(
            definition["range"],
            json!({
                "start": { "line": 2, "character": 2 },
                "end": { "line": 2, "character": 3 }
            }),
            "`{declaration}` definition range"
        );
        assert_eq!(
            instance["range"],
            json!({
                "start": { "line": 3, "character": 0 },
                "end": { "line": 3, "character": 1 }
            }),
            "`{declaration}` instance range"
        );
    }

    fixture.shutdown();
}

/// A property-level union whose *first* arm is eager, and a nested inline
/// object whose child is eager. Both must reach the same catalog wording that
/// the flat matrix above proves, without gaining a presence marker.
#[test]
fn union_arms_and_nested_properties_disclose_eager_without_presence() {
    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let description = eager_catalog_description();

    // Union: `p` is `string(eager) | number`. The union key stays on line 2, so
    // both hover ranges match the flat matrix exactly.
    let union_text = concat!(
        "---\n",
        "$schema:\n",
        "  p:\n",
        "    - string(eager)\n",
        "    - number\n",
        "p: alpha\n",
        "---\n",
        "\n",
        "body\n",
    );
    let union_path = workspace.path().join("union.md");
    std::fs::write(&union_path, union_text).unwrap();
    let union_uri = url::Url::from_file_path(&union_path).unwrap();
    open(&fixture, union_uri.as_str(), union_text);

    let definition = hover_value(&mut fixture, union_uri.as_str(), 2, 2);
    assert!(hover_body(&definition).contains("Declares: **string | number**"), "{definition}");
    assert_eq!(
        definition["range"],
        json!({
            "start": { "line": 2, "character": 2 },
            "end": { "line": 2, "character": 3 }
        })
    );
    let instance = hover_value(&mut fixture, union_uri.as_str(), 5, 0);
    assert_eq!(
        instance["range"],
        json!({
            "start": { "line": 5, "character": 0 },
            "end": { "line": 5, "character": 1 }
        })
    );
    for (surface, hover) in [("definition", &definition), ("instance", &instance)] {
        let body = hover_body(hover);
        assert!(
            body.contains(description),
            "an eager union arm must disclose timing on {surface} hover: {body}"
        );
        assert!(
            !body.contains("Required"),
            "an eager union arm must not claim presence on {surface} hover: {body}"
        );
    }

    // Nested inline object: the eager child is described on its own instance
    // key, and its parent object — which carries no constraint — is not.
    let nested_text = concat!(
        "---\n",
        "$schema:\n",
        "  outer:\n",
        "    inner: string(eager)\n",
        "outer:\n",
        "  inner: delta\n",
        "---\n",
        "\n",
        "body\n",
    );
    let nested_path = workspace.path().join("nested.md");
    std::fs::write(&nested_path, nested_text).unwrap();
    let nested_uri = url::Url::from_file_path(&nested_path).unwrap();
    open(&fixture, nested_uri.as_str(), nested_text);

    let inner = hover_value(&mut fixture, nested_uri.as_str(), 5, 2);
    let inner_body = hover_body(&inner);
    assert!(inner_body.starts_with("**`inner`**"), "{inner_body}");
    assert!(inner_body.contains(description), "{inner_body}");
    assert!(!inner_body.contains("Required"), "{inner_body}");
    assert_eq!(
        inner["range"],
        json!({
            "start": { "line": 5, "character": 2 },
            "end": { "line": 5, "character": 7 }
        })
    );

    let outer_body = hover_body(&hover_value(&mut fixture, nested_uri.as_str(), 4, 0)).to_string();
    assert!(outer_body.starts_with("**`outer`**"), "{outer_body}");
    assert!(
        !outer_body.contains(description),
        "an unconstrained parent must not inherit its child's eager timing: {outer_body}"
    );

    fixture.shutdown();
}

#[test]
fn original_voip_schema_definitions_are_clean() {
    let workspace = LspWorkspace::new();
    let text = concat!(
        "$schema: \n",
        "    prompt: string(required;eager)\n",
        "    last_updated: date(required)\n",
        "    researched_by: string(required)\n",
        "    products: object[](required)\n",
    );
    let path = workspace.path().join("voip-schema.yaml");
    std::fs::write(&path, text).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(path).unwrap();
    open(&fixture, uri.as_str(), text);
    let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
    // The file is also data on the root-`$schema` route, which reports each
    // required property it lacks; the declarations themselves are clean.
    let schema: Vec<&Value> =
        diagnostics.iter().filter(|diagnostic| diagnostic["source"] == json!("darkmatter.schema")).collect();
    assert!(
        schema.iter().all(|diagnostic| crate::common::matches_event_code(diagnostic, "parameters/missing")),
        "the original voip.md schema block must have no declaration diagnostics: {diagnostics:#?}"
    );
    assert_eq!(schema.len(), 4, "{diagnostics:#?}");

    fixture.shutdown();
}

#[test]
fn referenced_schema_conversion_error_keeps_origin_and_reference_fallback() {
    let workspace = LspWorkspace::new();
    let schema = "$schema:\n  bad_string: string(integer)\n";
    let schema_path = workspace.path().join("schema.yaml");
    std::fs::write(&schema_path, schema).unwrap();

    let text = "---\n$schema: ./schema.yaml\n---\n\nbody\n";
    let path = workspace.path().join("document.md");
    std::fs::write(&path, text).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(path).unwrap();
    let schema_uri = url::Url::from_file_path(schema_path.canonicalize().unwrap()).unwrap();
    open(&fixture, uri.as_str(), text);

    let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
    let error = diagnostics
        .iter()
        .find(|diagnostic| {
            crate::common::matches_event_code(diagnostic, "dm.schema.invalid_type_definition")
        })
        .unwrap_or_else(|| panic!("referenced conversion diagnostic: {diagnostics:#?}"));
    assert_eq!(
        error["range"],
        json!({
            "start": { "line": 1, "character": 9 },
            "end": { "line": 1, "character": 22 }
        })
    );
    assert_eq!(
        error["relatedInformation"][0]["location"]["uri"],
        json!(schema_uri.as_str())
    );

    fixture.shutdown();
}

/// Hover activates over every region a semantic owner activates, not only the
/// owner's own key.
///
/// Completion routes through the longest semantic owner prefix, so a nested
/// entry inside any property declared `schema` or `type-definition` is one
/// complete type definition. Hover previously required the hovered entry to be
/// the owner itself and to be declared `type-definition`, so both nested forms
/// below offered completion but no hover.
#[test]
fn meta_schema_hover_covers_entries_nested_under_semantic_owners() {
    let workspace = LspWorkspace::new();

    // (file, text, hover line, hover character, expected `Declares:` value)
    let cases = [
        (
            "schema-owner.md",
            concat!(
                "---\n",
                "$schema:\n",
                "  config: schema\n",
                "config:\n",
                "  title: string(required)\n",
                "---\n\nbody\n",
            ),
            4u32,
            3u32,
            "string",
        ),
        (
            "type-definition-owner.md",
            concat!(
                "---\n",
                "$schema:\n",
                "  definition: type-definition\n",
                "definition:\n",
                "  nested: number(required)\n",
                "---\n\nbody\n",
            ),
            4u32,
            3u32,
            "number",
        ),
    ];

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    for (name, text, line, character, declares) in cases {
        let path = workspace.path().join(name);
        std::fs::write(&path, text).unwrap();
        let uri = url::Url::from_file_path(path).unwrap();
        open(&fixture, uri.as_str(), text);
        let hover = hover_markup(&mut fixture, uri.as_str(), line, character);
        assert!(
            hover.contains("Type: **type-definition**"),
            "{name}: {hover}"
        );
        assert!(
            hover.contains(&format!("Declares: **{declares}**")),
            "{name}: {hover}"
        );
        assert!(hover.contains("Required"), "{name}: {hover}");
    }
    fixture.shutdown();
}

/// Every pattern-key form is a complete definition with hover, in both inline
/// and standalone schemas.
///
/// The shared schema model keeps pattern keys on `SchemaShape::pattern_keys`,
/// separate from the literal `properties` map, and the source projector spans
/// both. The region walk that feeds hover previously read only `properties`,
/// so `<string>` and friends parsed and had spans but never became hoverable.
#[test]
fn meta_schema_hover_covers_pattern_keys_inline_and_standalone() {
    let workspace = LspWorkspace::new();

    const BODY: &str = concat!(
        "  \"<string>\": string(required)\n",
        "  \"<starting::x-509>\": number\n",
        "  \"<ending::.md>\": boolean\n",
        "  \"<pattern::[0-9_]$>\": string\n",
    );
    // Each pattern-key line, paired with the type it declares. Line numbers are
    // resolved per document below because the two envelopes differ in prelude.
    let expected = ["string", "number", "boolean", "string"];

    let inline = format!("---\n$schema:\n{BODY}---\n\nbody\n");
    // (file, text, line of the first pattern key)
    let standalone = [
        ("pure.yaml", format!("$schema:\n{BODY}"), 1u32),
        // Pattern keys belong to a schema object, so the tagged envelope
        // exports them through `$schema`; a `types` table refuses them.
        ("tagged.yaml", format!("kind: schema\n$schema:\n{BODY}"), 2),
    ];

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));

    let inline_path = workspace.path().join("inline.md");
    std::fs::write(&inline_path, &inline).unwrap();
    let inline_uri = url::Url::from_file_path(inline_path).unwrap();
    open(&fixture, inline_uri.as_str(), &inline);
    let diagnostics = fixture.wait_for_diagnostics(inline_uri.as_str());
    assert!(
        diagnostics.iter().all(|diagnostic| diagnostic["source"] != json!("darkmatter.links")),
        "schema pattern keys must not be diagnosed as Markdown links: {diagnostics:?}"
    );
    for (index, declares) in expected.iter().enumerate() {
        let line = 2 + index as u32;
        // Character 4 sits inside the quoted `<…>` key on every line.
        let hover = hover_markup(&mut fixture, inline_uri.as_str(), line, 4);
        assert!(
            hover.contains("Type: **type-definition**"),
            "inline line {line}: {hover}"
        );
        assert!(
            hover.contains(&format!("Declares: **{declares}**")),
            "inline line {line}: {hover}"
        );
    }

    for (name, text, first_line) in standalone {
        let path = workspace.path().join(name);
        std::fs::write(&path, &text).unwrap();
        let uri = url::Url::from_file_path(path).unwrap();
        open(&fixture, uri.as_str(), &text);
        let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
        assert!(
            diagnostics.iter().all(|diagnostic| diagnostic["source"] != json!("darkmatter.links")),
            "{name}: schema pattern keys must not be diagnosed as Markdown links: {diagnostics:?}"
        );
        for (index, declares) in expected.iter().enumerate() {
            let line = first_line + index as u32;
            let hover = hover_markup(&mut fixture, uri.as_str(), line, 4);
            assert!(
                hover.contains("Type: **type-definition**"),
                "{name} line {line}: {hover}"
            );
            assert!(
                hover.contains(&format!("Declares: **{declares}**")),
                "{name} line {line}: {hover}"
            );
        }
    }

    fixture.shutdown();
}

/// Making standalone schema regions authoritative must not disturb the
/// Markdown substrate's own autolink hover.
///
/// This is the exact token the arbitration hands to the schema layer inside a
/// standalone envelope. In ordinary prose no envelope is activated, so it is
/// nothing but an autolink and must still hover as one.
#[test]
fn markdown_autolink_hover_survives_standalone_schema_arbitration() {
    let workspace = LspWorkspace::new();
    let text = "# Doc\n\n<starting::x-509>\n";
    let path = workspace.path().join("doc.md");
    std::fs::write(&path, text).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(path).unwrap();
    open(&fixture, uri.as_str(), text);
    let autolink = hover_markup(&mut fixture, uri.as_str(), 2, 5);
    assert!(
        autolink.contains("Unresolved link"),
        "autolink hover: {autolink}"
    );
    fixture.shutdown();
}

#[test]
fn meta_schema_phase7_standalone_pure_and_tagged_completion() {
    let workspace = LspWorkspace::new();
    let cases = [
        (
            "pure.yaml",
            "$schema:\n  title: str\n",
            1u32,
            12u32,
            "string",
        ),
        (
            "pure-union.yaml",
            "$schema:\n  - ./sch\n",
            1u32,
            9u32,
            "./schema.yaml",
        ),
        (
            "tagged.yaml",
            "kind: schema\ntypes:\n  title: str\n",
            2u32,
            12u32,
            "string",
        ),
    ];

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    for (name, text, line, character, expected) in cases {
        let path = workspace.path().join(name);
        std::fs::write(&path, text).unwrap();
        let uri = url::Url::from_file_path(path).unwrap();
        open(&fixture, uri.as_str(), text);
        let completion = fixture
            .request(
                "textDocument/completion",
                json!({
                    "textDocument": { "uri": uri.as_str() },
                    "position": { "line": line, "character": character }
                }),
            )
            .result
            .expect("standalone completion");
        assert!(
            completion
                .as_array()
                .expect("completion array")
                .iter()
                .any(|item| item["label"] == json!(expected)),
            "{name} must activate by content: {completion:?}"
        );
    }
    fixture.shutdown();
}

/// A pure standalone document whose whole payload is a scalar file reference
/// still receives schema-declaration completion.
///
/// The value being authored sits on the top-level `$schema` line itself, which
/// no mapping encloses, so activation cannot be recovered from the ancestor
/// chain the way every nested standalone form is. Before the fix the provider
/// bailed out before any file-reference candidate was offered.
#[test]
fn meta_schema_standalone_scalar_reference_completion() {
    // (name, text, character, expected label)
    let cases = [
        ("empty.yaml", "$schema: \n", 9u32),
        ("partial.yaml", "$schema: ./sch\n", 14),
        ("complete.yaml", "$schema: ./schema.yaml\n", 22),
    ];

    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    for (name, body, character) in cases {
        for crlf in [false, true] {
            let text = if crlf {
                body.replace('\n', "\r\n")
            } else {
                body.to_string()
            };
            let file = if crlf {
                format!("crlf-{name}")
            } else {
                name.to_string()
            };
            let path = workspace.path().join(&file);
            std::fs::write(&path, &text).unwrap();
            let uri = url::Url::from_file_path(path).unwrap();
            open(&fixture, uri.as_str(), &text);
            let completion = fixture
                .request(
                    "textDocument/completion",
                    json!({
                        "textDocument": { "uri": uri.as_str() },
                        "position": { "line": 0, "character": character }
                    }),
                )
                .result
                .expect("standalone scalar reference completion");
            let items = completion.as_array().expect("completion array");
            let offered = items
                .iter()
                .find(|item| item["label"] == json!("./schema.yaml"))
                .unwrap_or_else(|| panic!("{file}: no reference candidate: {completion:?}"));
            // The replaced range is the authored reference token, so an
            // accepted candidate overwrites what was typed rather than
            // appending to it.
            let range = &offered["textEdit"]["range"];
            assert_eq!(
                range["end"],
                json!({ "line": 0, "character": character }),
                "{file}"
            );
            assert_eq!(range["start"]["line"], json!(0), "{file}");
            assert_eq!(range["start"]["character"], json!(9), "{file}");
        }
    }
    fixture.shutdown();
}

/// The scalar-reference form keeps its completion while the buffer is
/// momentarily unparseable, on the same last-good state every other standalone
/// form relies on.
#[test]
fn meta_schema_standalone_scalar_reference_completion_survives_malformed_edit() {
    let workspace = LspWorkspace::new();
    let valid = "kind: schema\n$schema: ./schema.yaml\n";
    let malformed = "kind: schema\n$schema: ./schema.yaml\n\tbad\n";
    let path = workspace.path().join("scalar-reference.yaml");
    std::fs::write(&path, valid).unwrap();
    // The `schema` kind check resolves the exported reference.
    std::fs::write(workspace.path().join("schema.yaml"), "$schema:\n  title: string\n").unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(path).unwrap();
    open(&fixture, uri.as_str(), valid);
    assert!(fixture.wait_for_diagnostics(uri.as_str()).is_empty());

    fixture.notify(
        "textDocument/didChange",
        json!({
            "textDocument": { "uri": uri.as_str(), "version": 2 },
            "contentChanges": [ { "text": malformed } ]
        }),
    );
    let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| crate::common::matches_event_code(diagnostic, "schema/malformed")),
        "the current malformed buffer owns diagnostics: {diagnostics:?}"
    );

    let completion = fixture
        .request(
            "textDocument/completion",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 1, "character": 14 }
            }),
        )
        .result
        .expect("last-good scalar reference completion");
    assert!(
        completion
            .as_array()
            .expect("completion array")
            .iter()
            .any(|item| item["label"] == json!("./schema.yaml")),
        "last-good standalone state keeps scalar-reference completion alive: {completion:?}"
    );

    fixture.shutdown();
}

#[test]
fn meta_schema_phase7_standalone_last_good_keeps_completion_and_current_diagnostic() {
    let workspace = LspWorkspace::new();
    let valid = "kind: schema\n$schema:\n  title: string\n";
    let malformed = "kind: schema\n$schema:\n  title: str(\n";
    let path = workspace.path().join("schema.yaml");
    std::fs::write(&path, valid).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(path).unwrap();
    open(&fixture, uri.as_str(), valid);
    assert!(fixture.wait_for_diagnostics(uri.as_str()).is_empty());

    fixture.notify(
        "textDocument/didChange",
        json!({
            "textDocument": { "uri": uri.as_str(), "version": 2 },
            "contentChanges": [ { "text": malformed } ]
        }),
    );
    let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| { crate::common::matches_event_code(diagnostic, "dm.schema.invalid_type_definition") }),
        "the current malformed definition owns diagnostics: {diagnostics:?}"
    );

    let completion = fixture
        .request(
            "textDocument/completion",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 2, "character": 12 }
            }),
        )
        .result
        .expect("last-good completion");
    assert!(
        completion
            .as_array()
            .expect("completion array")
            .iter()
            .any(|item| item["label"] == json!("string")),
        "last-good schema state keeps completion alive: {completion:?}"
    );
    let hover = hover_markup(&mut fixture, uri.as_str(), 2, 3);
    assert!(hover.contains("Type: **type-definition**"), "{hover}");
    assert!(hover.contains("Declares: **string**"), "{hover}");

    fixture.shutdown();
}

/// A schema document may carry a `description` before its `kind`; the
/// lexical claim must still recognize it mid-edit, or the description would
/// drop the last-good model the moment the payload stops parsing.
#[test]
fn meta_schema_standalone_with_description_keeps_last_good_while_mid_edit() {
    let workspace = LspWorkspace::new();
    let valid = "description: Feature reviews\nkind: schema\n$schema:\n  title: string\n";
    let malformed = "description: Feature reviews\nkind: schema\n$schema:\n  title: str(\n";
    let path = workspace.path().join("schema.yaml");
    std::fs::write(&path, valid).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(path).unwrap();
    open(&fixture, uri.as_str(), valid);
    assert!(fixture.wait_for_diagnostics(uri.as_str()).is_empty());

    fixture.notify(
        "textDocument/didChange",
        json!({
            "textDocument": { "uri": uri.as_str(), "version": 2 },
            "contentChanges": [ { "text": malformed } ]
        }),
    );
    let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| crate::common::matches_event_code(diagnostic, "dm.schema.invalid_type_definition")),
        "the current malformed definition owns diagnostics: {diagnostics:?}"
    );
    let completion = fixture
        .request(
            "textDocument/completion",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 3, "character": 12 }
            }),
        )
        .result
        .expect("last-good completion");
    assert!(
        completion
            .as_array()
            .expect("completion array")
            .iter()
            .any(|item| item["label"] == json!("string")),
        "last-good schema state keeps completion alive: {completion:?}"
    );
    let hover = hover_markup(&mut fixture, uri.as_str(), 3, 3);
    assert!(hover.contains("Declares: **string**"), "{hover}");

    fixture.shutdown();
}

#[test]
fn meta_schema_explicit_mapping_pairs_retain_last_good_assistance() {
    let workspace = LspWorkspace::new();
    let valid = "? kind\n: schema\n? types\n:\n  title: string\n";
    // An unterminated constraint list. A bare `nope` is a local reference and
    // parses.
    let malformed = "? kind\n: schema\n? types\n:\n  title: nope(\n";
    let path = workspace.path().join("explicit-mapping.yaml");
    std::fs::write(&path, valid).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(path).unwrap();
    open(&fixture, uri.as_str(), valid);
    assert!(fixture.wait_for_diagnostics(uri.as_str()).is_empty());

    let labels = completion_labels(&mut fixture, uri.as_str(), 4, 13);
    assert!(
        labels.iter().any(|label| label == "string"),
        "valid explicit-key envelope offers semantic completion: {labels:?}"
    );
    let hover = hover_markup(&mut fixture, uri.as_str(), 4, 3);
    assert!(
        hover.contains("Type: **type-definition**") && hover.contains("Declares: **string**"),
        "valid explicit-key envelope activates semantic hover: {hover}"
    );

    fixture.notify(
        "textDocument/didChange",
        json!({
            "textDocument": { "uri": uri.as_str(), "version": 2 },
            "contentChanges": [ { "text": malformed } ]
        }),
    );
    let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| crate::common::matches_event_code(diagnostic, "dm.schema.invalid_type_definition")),
        "the current explicit-key buffer owns diagnostics: {diagnostics:?}"
    );

    let labels = completion_labels(&mut fixture, uri.as_str(), 4, 10);
    assert!(
        labels.iter().any(|label| label == "number"),
        "the retained explicit-key model keeps completion alive: {labels:?}"
    );
    let hover = hover_markup(&mut fixture, uri.as_str(), 4, 3);
    assert!(
        hover.contains("Type: **type-definition**") && hover.contains("Declares: **string**"),
        "the retained explicit-key model keeps hover alive: {hover}"
    );

    fixture.shutdown();
}

#[test]
fn meta_schema_compact_explicit_pair_union_keeps_schema_assistance() {
    let workspace = LspWorkspace::new();
    let source = concat!(
        "kind: schema\n",
        "types:\n",
        "  choice:\n",
        "    - ? nested\n",
        "      : string\n",
        "    - number\n",
    );
    let path = workspace.path().join("compact-explicit-mapping.yaml");
    std::fs::write(&path, source).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(path).unwrap();
    open(&fixture, uri.as_str(), source);
    let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
    assert!(
        diagnostics
            .iter()
            .all(|diagnostic| !crate::common::matches_event_code(diagnostic, "schema/malformed")),
        "valid compact explicit mapping pair is not malformed: {diagnostics:?}"
    );

    let labels = completion_labels(&mut fixture, uri.as_str(), 4, 12);
    assert!(
        labels.iter().any(|label| label == "string"),
        "compact explicit mapping pair retains semantic completion: {labels:?}"
    );
    let hover = hover_markup(&mut fixture, uri.as_str(), 3, 9);
    assert!(
        hover.contains("Type: **type-definition**")
            && hover.contains("Declares: **object | number**"),
        "compact explicit mapping pair retains semantic hover: {hover}"
    );

    fixture.shutdown();
}

/// A block tagged document authored `types` first must retain its last-good
/// model when edited into a buffer whose nested payload holds a valid YAML
/// plain scalar with a mid-scalar quote (`  title: foo-"bar`).
///
/// The block scanner used to run that indented line through cross-line quote
/// tracking, where a token-blind `-` boundary let the `"` open a quote that
/// swallowed the following top-level `kind: schema` line — so the activation
/// claim returned `None`, the overlay was dropped, and diagnostics, completion,
/// and hover all went dark on exactly the keystroke last-good exists for
/// (violating AC9). The authoritative parser instead recognizes the tagged
/// envelope and reports the invalid `title` definition, so DMLS must keep
/// serving the last-good model.
#[test]
fn meta_schema_standalone_types_first_retains_last_good_across_nested_quote_edit() {
    let workspace = LspWorkspace::new();
    let valid = "types:\n  title: string\nkind: schema\n";
    let malformed = "types:\n  title: foo-\"bar\nkind: schema\n";
    let path = workspace.path().join("types-first.yaml");
    std::fs::write(&path, valid).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(path).unwrap();
    open(&fixture, uri.as_str(), valid);
    assert!(fixture.wait_for_diagnostics(uri.as_str()).is_empty());

    // The `title` key declares a type-definition in the valid buffer.
    let hover = hover_markup(&mut fixture, uri.as_str(), 1, 3);
    assert!(
        hover.contains("Type: **type-definition**") && hover.contains("Declares: **string**"),
        "valid tagged envelope activates semantic intelligence: {hover}"
    );

    fixture.notify(
        "textDocument/didChange",
        json!({
            "textDocument": { "uri": uri.as_str(), "version": 2 },
            "contentChanges": [ { "text": malformed } ]
        }),
    );

    // Diagnostics stay available: the current malformed buffer owns them.
    let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| crate::common::matches_event_code(diagnostic, "dm.schema.invalid_type_definition")),
        "the current malformed definition owns diagnostics: {diagnostics:?}"
    );

    // Completion stays available from the retained last-good model.
    let completion = fixture
        .request(
            "textDocument/completion",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 1, "character": 9 }
            }),
        )
        .result
        .expect("last-good completion");
    assert!(
        completion
            .as_array()
            .expect("completion array")
            .iter()
            .any(|item| item["label"] == json!("string")),
        "last-good tagged state keeps completion alive: {completion:?}"
    );

    // Hover stays available: still the last-good `string`, not the buffer's
    // current `foo-"bar`.
    let hover = hover_markup(&mut fixture, uri.as_str(), 1, 3);
    assert!(
        hover.contains("Type: **type-definition**") && hover.contains("Declares: **string**"),
        "the retained tagged model survives the malformed edit: {hover}"
    );

    fixture.shutdown();
}

/// Flow-only indicators inside a top-level block plain scalar must not hide a
/// later tagged envelope claim. The current malformed buffer owns diagnostics,
/// while completion and hover continue to use the valid model opened at the
/// same source positions.
#[test]
fn meta_schema_standalone_block_plain_flow_indicator_retains_last_good() {
    let workspace = LspWorkspace::new();
    let malformed = "notes: foo{ \"bar\nkind: schema\ntypes:\n  title: nope(\n";
    let poison_line_len = malformed.lines().next().unwrap().len();
    let valid = format!(
        "#{}\nkind: schema\ntypes:\n  title: string\n",
        " ".repeat(poison_line_len - 1)
    );
    let path = workspace.path().join("block-plain-flow-indicator.yaml");
    std::fs::write(&path, &valid).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(path).unwrap();
    open(&fixture, uri.as_str(), &valid);
    assert!(fixture.wait_for_diagnostics(uri.as_str()).is_empty());

    let hover = hover_markup(&mut fixture, uri.as_str(), 3, 3);
    assert!(
        hover.contains("Type: **type-definition**") && hover.contains("Declares: **string**"),
        "valid tagged envelope activates semantic intelligence: {hover}"
    );

    fixture.notify(
        "textDocument/didChange",
        json!({
            "textDocument": { "uri": uri.as_str(), "version": 2 },
            "contentChanges": [ { "text": malformed } ]
        }),
    );

    // The unsupported `notes` key makes the envelope itself invalid: the
    // `schema` kind's definition rejects it, on the key, and the envelope's
    // admission of the same text against the same definition is not repeated.
    let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
    assert!(
        diagnostics.iter().any(|diagnostic| {
            crate::common::matches_event_code(diagnostic, "parameters/unknown")
                && diagnostic["severity"] == json!(1)
                && diagnostic["message"].as_str().is_some_and(|message| message.contains("notes"))
        }),
        "the current malformed envelope owns diagnostics: {diagnostics:?}"
    );
    assert!(
        diagnostics.iter().all(|diagnostic| !crate::common::matches_event_code(diagnostic, "schema/malformed")),
        "{diagnostics:?}"
    );

    let labels = completion_labels(&mut fixture, uri.as_str(), 3, 9);
    assert!(
        labels.iter().any(|label| label == "string"),
        "the retained tagged model keeps completion alive: {labels:?}"
    );

    let hover = hover_markup(&mut fixture, uri.as_str(), 3, 3);
    assert!(
        hover.contains("Type: **type-definition**") && hover.contains("Declares: **string**"),
        "the retained tagged model survives the malformed edit: {hover}"
    );

    fixture.shutdown();
}

/// A flow-authored tagged envelope with `types` before `kind` must retain the
/// same last-good assistance as its block-style equivalent when a nested
/// definition becomes the valid YAML plain scalar `foo- "bar`. The hyphen is
/// mid-token even though whitespace follows it, so the quote remains inert.
#[test]
fn meta_schema_standalone_flow_types_first_retains_last_good_across_plain_quote_edit() {
    let workspace = LspWorkspace::new();
    let valid = "{types: {title: string}, kind: schema}\n";
    let malformed = "{types: {title: foo- \"bar}, kind: schema}\n";
    let path = workspace.path().join("flow-types-first.yaml");
    std::fs::write(&path, valid).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(path).unwrap();
    open(&fixture, uri.as_str(), valid);
    assert!(fixture.wait_for_diagnostics(uri.as_str()).is_empty());

    let hover = hover_markup(&mut fixture, uri.as_str(), 0, 10);
    assert!(
        hover.contains("Type: **type-definition**") && hover.contains("Declares: **string**"),
        "valid flow envelope activates semantic intelligence: {hover}"
    );

    fixture.notify(
        "textDocument/didChange",
        json!({
            "textDocument": { "uri": uri.as_str(), "version": 2 },
            "contentChanges": [ { "text": malformed } ]
        }),
    );

    let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| crate::common::matches_event_code(diagnostic, "dm.schema.invalid_type_definition")),
        "the current malformed definition owns diagnostics: {diagnostics:?}"
    );

    let labels = completion_labels(&mut fixture, uri.as_str(), 0, 16);
    assert!(
        labels.iter().any(|label| label == "string"),
        "the retained flow model keeps completion alive: {labels:?}"
    );

    let hover = hover_markup(&mut fixture, uri.as_str(), 0, 10);
    assert!(
        hover.contains("Type: **type-definition**") && hover.contains("Declares: **string**"),
        "the retained flow model survives the malformed edit: {hover}"
    );

    fixture.shutdown();
}

/// Flow presentation is not a second dialect: the authoritative standalone
/// parser accepts a YAML mapping however it is written, so a flow-authored
/// envelope seeds the same last-good model a block one does. The activation
/// claim consulted during a malformed edit must agree, or the overlay is
/// dropped and the retained model dies on exactly the keystroke it exists for.
///
/// Completion inside these envelopes has its own coverage in
/// [`meta_schema_standalone_flow_completion_locates_the_cursor_structurally`];
/// what this test owns is the retained *model*.
#[test]
fn meta_schema_standalone_flow_envelopes_retain_last_good_across_malformed_edit() {
    // (file, valid, malformed, character inside the `title` key token)
    let cases = [
        (
            "flow-exports.yaml",
            "{kind: schema, \"$schema\": {\"title\": \"string\"}}\n",
            "{kind: schema, \"$schema\": {\"title\": \"str(\"}}\n",
            30u32,
        ),
        (
            "flow-tagged.yaml",
            "{kind: schema, types: {title: string}}\n",
            "{kind: schema, types: {title: str(}}\n",
            25,
        ),
    ];

    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));

    for (name, valid, malformed, hover_character) in cases {
        let path = workspace.path().join(name);
        std::fs::write(&path, valid).unwrap();
        let uri = url::Url::from_file_path(path).unwrap();
        open(&fixture, uri.as_str(), valid);
        assert!(
            fixture.wait_for_diagnostics(uri.as_str()).is_empty(),
            "{name}: a valid flow envelope is clean"
        );
        let hover = hover_markup(&mut fixture, uri.as_str(), 0, hover_character);
        assert!(
            hover.contains("Type: **type-definition**") && hover.contains("Declares: **string**"),
            "{name}: flow presentation activates semantic intelligence: {hover}"
        );

        fixture.notify(
            "textDocument/didChange",
            json!({
                "textDocument": { "uri": uri.as_str(), "version": 2 },
                "contentChanges": [ { "text": malformed } ]
            }),
        );
        let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
        assert!(
            diagnostics.iter().any(|diagnostic| {
                crate::common::matches_event_code(diagnostic, "dm.schema.invalid_type_definition")
            }),
            "{name}: the current malformed buffer owns diagnostics: {diagnostics:?}"
        );

        // A dropped overlay answers hover with nothing, so this is the retained
        // last-good model talking — it still declares `string`, not the `str`
        // the buffer now says.
        let hover = hover_markup(&mut fixture, uri.as_str(), 0, hover_character);
        assert!(
            hover.contains("Type: **type-definition**") && hover.contains("Declares: **string**"),
            "{name}: the retained flow model survives a malformed edit: {hover}"
        );
    }

    fixture.shutdown();
}

/// Semantic completion locates a flow cursor structurally, not by indentation.
///
/// The standalone parser accepts block and flow mappings equally, so every
/// document it recognizes owes completion. A one-line flow envelope has no
/// `key:` line and no indentation ancestry, so the block cursor model answered
/// nothing for any of the forms below — in the valid state as well as the
/// malformed one the last-good model exists to serve.
///
/// The two sequence forms are the interesting pair: an outer array is a root
/// union whose arms are mappings (the flow cursor must see through it to the
/// arm's own key), while a union-valued item is a mapping entry whose *value*
/// is a sequence (the flow cursor must stop at the entry and leave the arms to
/// the shared type-expression cursor authority).
#[test]
fn meta_schema_standalone_flow_completion_locates_the_cursor_structurally() {
    // (file, valid, malformed, character just past the authored prefix, label)
    let cases = [
        (
            "pure.yaml",
            r#"{"$schema": {"title": "string"}}"#,
            r#"{"$schema": {"title": "str("}}"#,
            26u32,
            "string",
        ),
        (
            "tagged.yaml",
            "{kind: schema, types: {title: string}}",
            "{kind: schema, types: {title: str(}}",
            33,
            "string",
        ),
        (
            "nested.yaml",
            "{$schema: {config: {title: string}}}",
            "{$schema: {config: {title: str(}}}",
            30,
            "string",
        ),
        (
            "outer-array.yaml",
            "{$schema: [{title: string}, {name: number}]}",
            "{$schema: [{title: string}, {name: num(}]}",
            38,
            "number",
        ),
        (
            "union-item.yaml",
            "{$schema: {title: [string, number]}}",
            "{$schema: {title: [string, num(]}}",
            30,
            "number",
        ),
    ];

    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));

    for (name, valid, malformed, character, label) in cases {
        let path = workspace.path().join(name);
        let valid = format!("{valid}\n");
        let malformed = format!("{malformed}\n");
        std::fs::write(&path, &valid).unwrap();
        let uri = url::Url::from_file_path(path).unwrap();
        open(&fixture, uri.as_str(), &valid);
        assert!(
            fixture.wait_for_diagnostics(uri.as_str()).is_empty(),
            "{name}: the valid flow envelope must parse cleanly"
        );
        let labels = completion_labels(&mut fixture, uri.as_str(), 0, character);
        assert!(
            labels.iter().any(|offered| offered == label),
            "{name}: a valid flow envelope owes completion: {labels:?}"
        );

        fixture.notify(
            "textDocument/didChange",
            json!({
                "textDocument": { "uri": uri.as_str(), "version": 2 },
                "contentChanges": [ { "text": malformed } ]
            }),
        );
        // Which code is published depends on the envelope's shape (a root union
        // fails as a whole declaration, a mapping entry as one definition); what
        // matters here is that the *current* buffer owns the error while the
        // retained model keeps answering.
        let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic["source"] == json!("darkmatter.schema")),
            "{name}: the current malformed buffer owns diagnostics: {diagnostics:?}"
        );
        let labels = completion_labels(&mut fixture, uri.as_str(), 0, character);
        assert!(
            labels.iter().any(|offered| offered == label),
            "{name}: the retained flow model owes completion too: {labels:?}"
        );
    }

    fixture.shutdown();
}

/// Writes the shipped baseline's `fm` partial and the sibling partials it
/// imports three directories below `workspace`, as in the repository, so its
/// `../../../content-policy/schemas/content-policy.yaml` import finds
/// `policy`. The partials' directory is not named `schemas`, so DMLS does not
/// also read the buffer as a schema-trigger candidate.
fn write_shipped_baseline_layout(
    workspace: &LspWorkspace,
    baseline: &str,
    siblings: [(&str, &str); 2],
    policy: &str,
) -> std::path::PathBuf {
    let path = workspace.path().join("darkmatter/docs/baseline/fm.yaml");
    let policy_path = workspace.path().join("content-policy/schemas/content-policy.yaml");
    let siblings = siblings.map(|(name, text)| (path.with_file_name(name), text));
    let files = [(path.clone(), baseline), (policy_path, policy)].into_iter().chain(siblings);
    for (target, text) in files {
        std::fs::create_dir_all(target.parent().expect("parent")).unwrap();
        std::fs::write(target, text).unwrap();
    }
    path
}

#[test]
fn meta_schema_phase7_shipped_schema_provider_path() {
    let workspace = LspWorkspace::new();
    let shipped =
        biscuit_test_harness::manifest_dir!().join("../registration/partials/fm.yaml");
    let text = std::fs::read_to_string(&shipped).expect("read shipped Darkmatter schema");
    let policy = include_str!("../../../../content-policy/schemas/content-policy.yaml");
    let siblings = [
        ("style.yaml", include_str!("../../../registration/partials/style.yaml")),
        ("context-variables.yaml", include_str!("../../../registration/partials/context-variables.yaml")),
    ];
    let path = write_shipped_baseline_layout(&workspace, &text, siblings, policy);

    let schema_line = text
        .lines()
        .position(|line| line.trim_start().starts_with("\"$schema\":"))
        .expect("shipped $schema definition") as u32;
    let schema_column = text
        .lines()
        .nth(schema_line as usize)
        .and_then(|line| line.find("$schema"))
        .expect("shipped $schema column") as u32;

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(path).unwrap();
    open(&fixture, uri.as_str(), &text);
    assert!(fixture.wait_for_diagnostics(uri.as_str()).is_empty());

    let hover = hover_markup(&mut fixture, uri.as_str(), schema_line, schema_column);
    assert!(hover.contains("Type: **type-definition**"), "{hover}");
    // The baseline's `$schema` member sits inside the partial's `fm` type,
    // whose definition the hover describes.
    assert!(hover.contains("Declares: **object**"), "{hover}");

    fixture.shutdown();
}

#[test]
fn meta_schema_phase6_shipped_schema_activation_and_current_error() {
    let workspace = LspWorkspace::new();
    let shipped =
        biscuit_test_harness::manifest_dir!().join("../registration/partials/fm.yaml");
    let text = std::fs::read_to_string(&shipped).expect("read shipped Darkmatter schema");
    let policy = include_str!("../../../../content-policy/schemas/content-policy.yaml");
    let siblings = [
        ("style.yaml", include_str!("../../../registration/partials/style.yaml")),
        ("context-variables.yaml", include_str!("../../../registration/partials/context-variables.yaml")),
    ];
    let path = write_shipped_baseline_layout(&workspace, &text, siblings, policy);

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(path).unwrap();
    open(&fixture, uri.as_str(), &text);
    let initial = fixture.wait_for_diagnostics(uri.as_str());
    assert!(
        initial.is_empty(),
        "the real shipped schema must activate and parse cleanly: {initial:?}"
    );

    let malformed = "$schema:\n\tbad: string\n";
    fixture.notify(
        "textDocument/didChange",
        json!({
            "textDocument": { "uri": uri.as_str(), "version": 2 },
            "contentChanges": [ { "text": malformed } ]
        }),
    );
    // The partial claims no `kind`: it is data of its root `$schema`, and a
    // buffer that does not load is the YAML loader's one parse problem. The
    // installed host registrations may republish version 1 first: a YAML
    // kind can be a registered host's.
    let current = loop {
        let params = fixture.wait_for_diagnostics_params(uri.as_str());
        if params["version"] == json!(2) {
            break params["diagnostics"].as_array().cloned().unwrap_or_default();
        }
    };
    assert_eq!(current.len(), 1, "the malformed current buffer must own exactly one diagnostic: {current:?}");
    assert_eq!(current[0]["code"], json!("frontmatter/malformed"), "{current:?}");
    assert_eq!(
        current[0]["range"]["start"],
        json!({ "line": 1, "character": 0 })
    );

    fixture.shutdown();
}

/// Every parser state the shared tolerant parser-state authority distinguishes,
/// end to end through the protocol.
///
/// Each case is a value the schema grammar cannot parse yet, so nothing here can
/// be answered by re-parsing: the completion must come from the cursor's
/// structural role. The last three cases additionally prove the projection seam
/// — multibyte content, CRLF line endings, and quoted scalars all report ranges
/// in authored document bytes.
#[test]
fn meta_schema_completion_reads_parser_state_for_partially_authored_values() {
    const ACTIVATION: &str = "$schema:\n  definition: type-definition\n";

    // (name, frontmatter body after ACTIVATION, line, character, expected label)
    let cases = [
        // The innermost `(` belongs to `pattern(...)`, so a delimiter search
        // cannot see that the cursor is back in `string`'s constraint list.
        (
            "second-constraint.md",
            "definition: string(pattern(^a); re\n",
            3u32,
            34u32,
            "required",
        ),
        // The postfix `[](…)` list carries the array constraint surface, not
        // the `type-definition` item atom's (default / required / generated).
        (
            "array-constraints.md",
            "definition: type-definition[](mi\n",
            3,
            32,
            "min",
        ),
        // An inline object is not a token under a comma/bracket splitter.
        (
            "inline-object.md",
            "definition: '{ child: str'\n",
            3,
            25,
            "string",
        ),
        // A union arm authored as a block-sequence item keeps its own state.
        (
            "union-arm.md",
            "definition:\n  - string\n  - string(mi\n",
            5,
            13,
            "min",
        ),
        // Double-quoted projection.
        (
            "double-quoted.md",
            "definition: \"string(mi\"\n",
            3,
            22,
            "min",
        ),
        // Multibyte content inside the value being completed.
        ("utf8.md", "definition: enum(café)[](mi\n", 3, 27, "min"),
    ];

    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));

    for (name, body, line, character, expected) in cases {
        for crlf in [false, true] {
            let text = format!("---\n{ACTIVATION}{body}---\n\nbody\n");
            let text = if crlf {
                text.replace('\n', "\r\n")
            } else {
                text
            };
            let file = if crlf {
                format!("crlf-{name}")
            } else {
                name.to_string()
            };
            let path = workspace.path().join(&file);
            std::fs::write(&path, &text).unwrap();
            let uri = url::Url::from_file_path(path).unwrap();
            open(&fixture, uri.as_str(), &text);
            let completion = fixture
                .request(
                    "textDocument/completion",
                    json!({
                        "textDocument": { "uri": uri.as_str() },
                        "position": { "line": line, "character": character }
                    }),
                )
                .result
                .expect("completion result");
            let items = completion.as_array().expect("completion array");
            let offered = items
                .iter()
                .find(|item| item["label"] == json!(expected))
                .unwrap_or_else(|| panic!("{file}: {expected} not offered: {completion:?}"));
            // The replaced range is the authored token, located by the parser
            // rather than by searching the decoded text.
            let range = &offered["textEdit"]["range"];
            assert_eq!(
                range["end"],
                json!({ "line": line, "character": character }),
                "{file}"
            );
            assert_eq!(range["start"]["line"], json!(line), "{file}");
            assert!(
                range["start"]["character"].as_u64().unwrap() < u64::from(character),
                "{file}: a partial token must be replaced, not appended: {range:?}"
            );
        }
    }

    fixture.shutdown();
}

/// A top-level `value` property typed as a **mixed union** of a semantic
/// meta-type arm and one ordinary `arm`, in both arm orders
/// (`semantic_first`), with `value_line` as the authored instance.
fn mixed_semantic_union_doc(
    semantic: &str,
    semantic_first: bool,
    arm: &str,
    value_line: &str,
) -> String {
    let semantic_arm = format!("    - {semantic}");
    let other = format!("    - \"{arm}\"");
    let (first, second) = if semantic_first {
        (semantic_arm, other)
    } else {
        (other, semantic_arm)
    };
    format!("---\n$schema:\n  value:\n{first}\n{second}\n{value_line}\n---\n\nbody\n")
}

fn codes(diagnostics: &[Value]) -> Vec<String> {
    diagnostics
        .iter()
        .filter_map(|diagnostic| diagnostic["code"].as_str().map(str::to_string))
        .collect()
}

#[test]
fn mixed_semantic_union_gates_the_specialized_diagnostic_on_whole_union_failure() {
    // Activation records the semantic kind when *any* arm carries it, so the
    // specialized diagnostic must additionally prove the whole union rejected
    // the value — otherwise a sibling arm that validly accepts it is diagnosed.
    //
    // (semantic type, specialized code, sibling arm, value the sibling accepts,
    //  value no arm accepts)
    let cases = [
        (
            "type-definition",
            "schema/malformed",
            "string",
            "value: hello",
            "value:\n  a: 1",
        ),
        (
            "schema",
            "schema/malformed",
            "string",
            "value: https://example.com/schema.yaml",
            "value:\n  a: 1",
        ),
    ];

    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));

    let mut counter = 0usize;
    for (semantic, expected_code, arm, accepted, rejected) in cases {
        for semantic_first in [true, false] {
            for (value_line, whole_union_fails) in [(accepted, false), (rejected, true)] {
                counter += 1;
                let text = mixed_semantic_union_doc(semantic, semantic_first, arm, value_line);
                let path = workspace.path().join(format!("union-{counter}.md"));
                std::fs::write(&path, &text).unwrap();
                let uri = url::Url::from_file_path(path).unwrap();
                open(&fixture, uri.as_str(), &text);
                let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
                let present = diagnostics.iter().any(|diagnostic| {
                    common::matches_event_code(diagnostic, expected_code)
                });
                assert_eq!(
                    present, whole_union_fails,
                    "{semantic} (semantic_first={semantic_first}, `{value_line}`): \
                     expected {expected_code} present={whole_union_fails}: {diagnostics:?}"
                );
            }
        }
    }

    fixture.shutdown();
}

#[test]
fn single_arm_semantic_type_keeps_its_specialized_diagnostic() {
    // The common non-union path is unchanged: one specialized diagnostic, and
    // the generic custom-keyword problem it replaces stays suppressed.
    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));

    let text = "---\n$schema:\n  value: type-definition\nvalue: string(nope)\n---\n\nbody\n";
    let path = workspace.path().join("single-arm.md");
    std::fs::write(&path, text).unwrap();
    let uri = url::Url::from_file_path(path).unwrap();
    open(&fixture, uri.as_str(), text);
    let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
    let codes = codes(&diagnostics);
    assert_eq!(
        diagnostics
            .iter()
            .filter(|diagnostic| {
                common::matches_event_code(diagnostic, "schema/malformed")
                    && diagnostic["data"]["user_event"]["detail"]["property"] == json!("value")
            })
            .count(),
        1,
        "exactly one specialized diagnostic: {diagnostics:?}"
    );
    assert!(
        !codes.iter().any(|code| code == "parameters/invalid-value"),
        "the generic custom-keyword diagnostic stays replaced: {diagnostics:?}"
    );

    fixture.shutdown();
}

#[test]
fn mixed_semantic_union_completion_merges_sibling_arm_candidates() {
    // `[type-definition, enum(foo, bar)]` activates semantic authoring on one
    // arm; the enum arm's members must still reach the merged union list.
    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));

    for semantic_first in [true, false] {
        let text = mixed_semantic_union_doc(
            "type-definition",
            semantic_first,
            "enum(foo, bar)",
            "value: ",
        );
        let file = format!("union-completion-{semantic_first}.md");
        let path = workspace.path().join(&file);
        std::fs::write(&path, &text).unwrap();
        let uri = url::Url::from_file_path(path).unwrap();
        open(&fixture, uri.as_str(), &text);
        let completion = fixture
            .request(
                "textDocument/completion",
                json!({
                    "textDocument": { "uri": uri.as_str() },
                    "position": { "line": 5, "character": 7 }
                }),
            )
            .result
            .expect("completion result");
        let labels: Vec<&str> = completion
            .as_array()
            .expect("completion array")
            .iter()
            .filter_map(|item| item["label"].as_str())
            .collect();
        for expected in ["foo", "bar", "string"] {
            assert!(
                labels.contains(&expected),
                "{file}: `{expected}` must be offered by the merged union: {labels:?}"
            );
        }
    }

    fixture.shutdown();
}

/// The LSP range of `needle`'s first occurrence in an ASCII fixture.
fn range_of(text: &str, needle: &str) -> Value {
    let start = text.find(needle).expect("fixture substring");
    let line = text[..start].matches('\n').count() as u32;
    let line_start = text[..start].rfind('\n').map_or(0, |index| index + 1);
    let character = (start - line_start) as u32;
    json!({
        "start": { "line": line, "character": character },
        "end": { "line": line, "character": character + needle.len() as u32 }
    })
}

/// The LSP range covering an entire ASCII fixture.
fn whole_document_range(text: &str) -> Value {
    let line = text.matches('\n').count() as u32;
    let line_start = text.rfind('\n').map_or(0, |index| index + 1);
    json!({
        "start": { "line": 0, "character": 0 },
        "end": { "line": line, "character": (text.len() - line_start) as u32 }
    })
}

/// A rejected standalone declaration must carry its classified schema event
/// over the smallest offending value or union arm. Only a buffer that is not
/// parseable YAML uses a whole-document range; inner definitions identify the
/// rejected property in their structured detail.
///
/// The ranges are the point of this test: a whole-document range on any of the
/// first four cases is the defect it exists to catch.
#[test]
fn standalone_outer_declaration_errors_are_shape_coded_and_precisely_ranged() {
    // (file, text, expected code, offending substring — `None` = whole buffer)
    let cases: [(&str, &str, &str, Option<&str>); 7] = [
        (
            "export-empty-union.yaml",
            "kind: schema\n$schema: []\n",
            "schema/malformed",
            Some("[]"),
        ),
        (
            "tagged-empty-union.yaml",
            "kind: schema\ntypes: []\n",
            "schema/malformed",
            Some("[]"),
        ),
        (
            "export-invalid-arm.yaml",
            "kind: schema\n$schema:\n  - title: string\n  - 42\n",
            "schema/malformed",
            Some("42"),
        ),
        (
            "export-invalid-reference.yaml",
            "kind: schema\n$schema: \"   \"\n",
            "schema/malformed-path",
            Some("\"   \""),
        ),
        (
            // A tab cannot indent YAML, so this never becomes a mapping at all.
            "malformed.yaml",
            "kind: schema\n$schema:\n\tbad: string\n",
            "schema/malformed",
            None,
        ),
        (
            "export-invalid-inner.yaml",
            "kind: schema\n$schema:\n  title: str(\n",
            "schema/malformed",
            Some("str("),
        ),
        (
            "tagged-invalid-inner.yaml",
            "kind: schema\ntypes:\n  title: str(\n",
            "schema/malformed",
            Some("str("),
        ),
    ];

    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    for (file, text, expected_code, offending) in cases {
        let path = workspace.path().join(file);
        std::fs::write(&path, text).unwrap();
        let uri = url::Url::from_file_path(path).unwrap();
        open(&fixture, uri.as_str(), text);
        let diagnostics = fixture.wait_for_diagnostics(uri.as_str());

        let owned: Vec<&Value> = diagnostics
            .iter()
            .filter(|diagnostic| diagnostic["source"] == json!("darkmatter.schema"))
            .collect();
        assert_eq!(
            owned.len(),
            1,
            "{file}: exactly one schema-document diagnostic: {diagnostics:?}"
        );
        assert!(common::matches_event_code(owned[0], expected_code), "{file}: {diagnostics:?}");
        if file.contains("invalid-inner") {
            assert_eq!(owned[0]["data"]["user_event"]["detail"]["property"], json!("title"), "{file}");
        }

        let expected_range = match offending {
            Some(needle) => range_of(text, needle),
            None => whole_document_range(text),
        };
        let reported = diagnostics
            .iter()
            .find(|diagnostic| crate::common::matches_event_code(diagnostic, expected_code))
            .expect("the asserted diagnostic");
        assert_eq!(
            reported["range"], expected_range,
            "{file}: the range must cover only the offending value: {reported:?}"
        );
    }

    fixture.shutdown();
}

/// Standalone reference declarations must reach the same declaration parser an
/// inline `$schema` value does.
///
/// A scalar payload is a whole-file reference — a valid, *active* standalone
/// schema document — while an invalid or remote reference arm is rejected on
/// the arm's own range. Before declaration-parser parity the library stored
/// union arms unchecked, so the two invalid-arm cases published nothing at all,
/// and it rejected every scalar payload, so the valid case published
/// `document_malformed`.
#[test]
fn standalone_reference_declarations_match_the_shared_declaration_parser() {
    // (file, text, offending substring and event code — `None` = a valid, active document)
    let cases = [
        // None of these targets exist on disk: classification is passive, so a
        // valid reference must not depend on the file being present.
        (
            "valid-scalar-reference.yaml",
            "kind: schema\n$schema: ./other.yaml\n",
            None,
        ),
        (
            "whitespace-arm.yaml",
            "kind: schema\n$schema: [\"   \"]\n",
            Some(("\"   \"", "schema/malformed-path")),
        ),
        (
            "remote-arm.yaml",
            "kind: schema\n$schema: [https://example.com/schema.yaml]\n",
            Some(("https://example.com/schema.yaml", "schema/not-allowed")),
        ),
        (
            // The valid first arm must not launder the invalid second one.
            "mixed-union.yaml",
            "kind: schema\n$schema:\n  - ./valid.yaml\n  - https://example.com/schema.yaml\n",
            Some(("https://example.com/schema.yaml", "schema/not-allowed")),
        ),
        (
            "valid-reference-union.yaml",
            "kind: schema\n$schema:\n  - ./a.yaml\n  - ./b.yaml\n",
            None,
        ),
    ];

    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    for (file, text, offending) in cases {
        let path = workspace.path().join(file);
        std::fs::write(&path, text).unwrap();
        let uri = url::Url::from_file_path(path).unwrap();
        open(&fixture, uri.as_str(), text);
        let diagnostics = fixture.wait_for_diagnostics(uri.as_str());

        let owned: Vec<&Value> = diagnostics
            .iter()
            .filter(|diagnostic| diagnostic["source"] == json!("darkmatter.schema"))
            .collect();

        let Some((needle, expected_code)) = offending else {
            assert!(
                owned.is_empty(),
                "{file}: a syntactically valid reference declaration is an active \
                 standalone schema document, not a malformed one: {diagnostics:?}"
            );
            continue;
        };

        assert_eq!(
            owned.len(),
            1,
            "{file}: an unchecked reference arm must not be silently accepted: {diagnostics:?}"
        );
        assert!(common::matches_event_code(owned[0], expected_code), "{file}: {diagnostics:?}");
        let reported = diagnostics
            .iter()
            .find(|diagnostic| crate::common::matches_event_code(diagnostic, expected_code))
            .expect("the asserted diagnostic");
        assert_eq!(
            reported["range"],
            range_of(text, needle),
            "{file}: the range must cover only the offending arm: {reported:?}"
        );
    }

    fixture.shutdown();
}

// ── Query-vocabulary documentation links ────────────────────────────────────

/// Installs a copy of the real topic doc at its repository-relative location
/// under `root`, so a resolved `file://` target lands on the same headings the
/// shipped doc carries.
fn install_topic_doc(root: &std::path::Path) -> std::path::PathBuf {
    let source = biscuit_test_harness::manifest_dir!()
        .join("../docs/topics/darkmatter-expressions.md");
    let destination = root.join("darkmatter/docs/topics/darkmatter-expressions.md");
    std::fs::create_dir_all(destination.parent().unwrap()).unwrap();
    std::fs::copy(&source, &destination).expect("the shipped topic doc is readable");
    destination
}

/// The first Markdown link destination in `markdown` whose target names the
/// query-vocabulary anchor, if any.
fn vocabulary_destination(markdown: &str) -> Option<String> {
    let mut rest = markdown;
    while let Some(open) = rest.find("](") {
        let after = &rest[open + 2..];
        let close = after.find(')')?;
        let destination = &after[..close];
        if destination.contains("provider-query-vocabulary") {
            return Some(destination.to_string());
        }
        rest = &after[close..];
    }
    None
}

/// Asserts `destination` is an absolute `file://` URI whose path exists and
/// whose fragment names a real heading in the file it points at — i.e. that
/// following the link actually arrives at the vocabulary.
fn assert_destination_navigates(destination: &str) {
    assert!(
        destination.starts_with("file:///"),
        "the emitted target must be absolute, got `{destination}`"
    );
    let url = url::Url::parse(destination).expect("the emitted target parses as a URL");
    let path = url
        .to_file_path()
        .expect("the emitted target converts back to a filesystem path");
    assert!(path.is_file(), "the emitted target must exist: {path:?}");

    let fragment = url.fragment().expect("the emitted target keeps its anchor");
    let content = std::fs::read_to_string(&path).unwrap();
    let resolved = content
        .lines()
        .filter_map(|line| line.strip_prefix("## "))
        .any(|heading| github_slug(heading) == fragment);
    assert!(
        resolved,
        "`#{fragment}` must resolve to a heading in {path:?}"
    );
}

/// A GitHub-style heading slug — the anchor form an editor resolves.
fn github_slug(heading: &str) -> String {
    heading
        .trim()
        .to_ascii_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_ascii_alphanumeric() || c == '-' => Some(c),
            _ => None,
        })
        .collect()
}

/// The review-20 contract: the query-vocabulary target a client receives must
/// be navigable from a document that is **not** a sibling of the topic doc.
/// The authored `darkmatter-expressions.md#…` spelling is sibling-relative, so
/// an editor resolves it against the active file; the response boundary must
/// therefore hand back an absolute `file://` URI instead.
#[test]
fn vocabulary_link_resolves_from_a_document_outside_the_topic_directory() {
    let workspace = LspWorkspace::new();
    install_topic_doc(workspace.path());

    // Deliberately nested, and nowhere near `darkmatter/docs/topics/`.
    let document = workspace.path().join("notes/deep/nested/page.md");
    std::fs::create_dir_all(document.parent().unwrap()).unwrap();
    let text = "# Notes\n\nRecent work: {{ pr_list(5) }}\n";
    std::fs::write(&document, text).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(&document).unwrap();
    open(&fixture, uri.as_str(), text);

    // Hover on the `pr_list` function name (D5).
    let line = 2;
    let character = text
        .lines()
        .nth(line as usize)
        .unwrap()
        .find("pr_list")
        .unwrap() as u32
        + 1;
    let hover = hover_markup(&mut fixture, uri.as_str(), line, character);
    assert!(hover.contains("pr_list"), "{hover}");
    let hovered = vocabulary_destination(&hover)
        .unwrap_or_else(|| panic!("hover must carry a vocabulary link: {hover}"));
    assert_destination_navigates(&hovered);

    // Hover additionally answers the question inline, so the reader never has
    // to follow the link at all.
    assert!(hover.contains("**Query keys**"), "{hover}");
    assert!(hover.contains("`target_branch`"), "{hover}");

    // Completion documentation (D4) is the second promised surface.
    let completion_text = "# Notes\n\nRecent work: {{ pr_li\n";
    fixture.notify(
        "textDocument/didChange",
        json!({
            "textDocument": { "uri": uri.as_str(), "version": 2 },
            "contentChanges": [{ "text": completion_text }]
        }),
    );
    let items = fixture
        .request(
            "textDocument/completion",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 2, "character": 29 }
            }),
        )
        .result
        .expect("completions");
    let items = items.as_array().expect("completion array");
    let documented: Vec<&Value> = items
        .iter()
        // The query overload links its vocabulary; `pr_list(count)` takes none.
        .filter(|item| item["label"] == json!("pr_list(query)"))
        .collect();
    assert!(
        !documented.is_empty(),
        "expected `pr_list` completions: {items:?}"
    );
    for item in documented {
        let documentation = item["documentation"]["value"]
            .as_str()
            .unwrap_or_else(|| panic!("completion documentation: {item:?}"));
        let target = vocabulary_destination(documentation).unwrap_or_else(|| {
            panic!("completion documentation must carry a vocabulary link: {documentation}")
        });
        assert_destination_navigates(&target);
    }

    fixture.shutdown();
}

/// The complement: with no topic doc reachable from the document, no dead
/// relative target may reach the client on either surface. The vocabulary is
/// embedded in hover, so dropping the link costs the reader nothing.
#[test]
fn an_unshipped_topic_doc_yields_no_dead_link_on_either_surface() {
    let workspace = LspWorkspace::new();
    let document = workspace.path().join("page.md");
    let text = "# Notes\n\nRecent work: {{ cicd_list(5) }}\n";
    std::fs::write(&document, text).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(&document).unwrap();
    open(&fixture, uri.as_str(), text);

    let character = text.lines().nth(2).unwrap().find("cicd_list").unwrap() as u32 + 1;
    let hover = hover_markup(&mut fixture, uri.as_str(), 2, character);
    assert!(hover.contains("cicd_list"), "{hover}");
    assert!(
        !hover.contains("darkmatter-expressions.md"),
        "an unresolvable relative target must not reach the client: {hover}"
    );
    assert!(vocabulary_destination(&hover).is_none(), "{hover}");
    // The reader still gets the vocabulary, which is the point of the link.
    assert!(hover.contains("**Query keys**"), "{hover}");
    assert!(hover.contains("`workflow`"), "{hover}");
    assert!(hover.contains("provider query vocabulary"), "{hover}");

    let completion_text = "# Notes\n\nRecent work: {{ cicd_li\n";
    fixture.notify(
        "textDocument/didChange",
        json!({
            "textDocument": { "uri": uri.as_str(), "version": 2 },
            "contentChanges": [{ "text": completion_text }]
        }),
    );
    let items = fixture
        .request(
            "textDocument/completion",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "position": { "line": 2, "character": 31 }
            }),
        )
        .result
        .expect("completions");
    for item in items.as_array().expect("completion array") {
        let documentation = item["documentation"]["value"].as_str().unwrap_or_default();
        assert!(
            !documentation.contains("darkmatter-expressions.md"),
            "an unresolvable relative target must not reach the client: {documentation}"
        );
    }

    fixture.shutdown();
}

/// Requests `textDocument/completion` and returns the item labels.
fn completion_labels(
    fixture: &mut LspFixture<'_>,
    uri: &str,
    line: u32,
    character: u32,
) -> Vec<String> {
    let result = fixture
        .request(
            "textDocument/completion",
            json!({
                "textDocument": { "uri": uri },
                "position": { "line": line, "character": character }
            }),
        )
        .result
        .expect("completion result");
    result
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item["label"].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// Semantic activation, completion ancestors, and hover must be addressed by the
/// structural frontmatter AST, not by dotted strings, line indentation, or a raw
/// `:` search.
///
/// Every key here is one a text-derived path cannot spell. `build.target` was
/// split into a nested `build` → `target` lookup that resolves to nothing, so
/// its declared `type-definition` never activated. `host: port` was truncated at
/// its embedded colon. `a/b` and `c~d` are the RFC 6901 escape characters, so
/// they prove the pointer encoding round-trips (`~1` / `~0`) rather than
/// colliding with a real path separator.
#[test]
fn structural_paths_survive_quoted_and_punctuated_frontmatter_keys() {
    let workspace = LspWorkspace::new();
    let text = concat!(
        "---\n",
        "\"$schema\":\n",
        "  \"build.target\": type-definition\n",
        "  \"a/b\": string\n",
        "  \"c~d\": number\n",
        "  \"host: port\": string\n",
        "  outer:\n",
        "    inner: string\n",
        "\"build.target\": string(required)\n",
        "\"a/b\": alpha\n",
        "\"c~d\": 3\n",
        "\"host: port\": beta\n",
        "outer:\n",
        "  inner: gamma\n",
        "---\n\nbody\n",
    );
    let path = workspace.path().join("punctuated.md");
    std::fs::write(&path, text).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(path).unwrap();
    open(&fixture, uri.as_str(), text);

    // The `.`-bearing key resolves to its own declaration, so its semantic
    // meta-type activates.
    let dotted = hover_markup(&mut fixture, uri.as_str(), 8, 3);
    assert!(
        dotted.contains("type-definition"),
        "`build.target` must resolve as one key, not a nested `build` → `target` \
         path: {dotted}"
    );

    // The remaining punctuation classes each resolve to a declared property.
    for (line, character, key) in [(9, 2, "a/b"), (10, 2, "c~d"), (11, 3, "host: port")] {
        let hover = hover_markup(&mut fixture, uri.as_str(), line, character);
        assert!(
            !hover.is_empty(),
            "`{key}` must resolve to its declaration: {hover:?}"
        );
    }

    // Nested mappings still resolve through the structural parent chain.
    let nested = hover_markup(&mut fixture, uri.as_str(), 13, 3);
    assert!(!nested.is_empty(), "`outer.inner` must resolve: {nested:?}");

    fixture.shutdown();
}

/// Completion must take its owner key and ancestor chain from the AST.
///
/// A quoted ancestor is the sharpest case: `"$schema"` written with quotes is
/// the reserved `$schema` path, but a `split(':')` reconstruction keeps the
/// quotes and matches nothing. The `.`-bearing owner key is the same failure one
/// level down. Both are exercised with LF and CRLF, since a line-scanning
/// implementation is where line-ending handling goes wrong.
#[test]
fn meta_schema_completion_owner_and_ancestors_come_from_the_ast() {
    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));

    // (file stem, source, completion line, completion character, why)
    let cases: [(&str, &str, u32, u32, &str); 2] = [
        (
            "quoted-schema",
            "---\n\"$schema\":\n  title: str\n---\n\nbody\n",
            2,
            12,
            "a quoted `\"$schema\"` ancestor is still the reserved `$schema` path",
        ),
        (
            "dotted-owner",
            concat!(
                "---\n\"$schema\":\n  \"build.target\": type-definition\n",
                "\"build.target\": str\n---\n\nbody\n",
            ),
            3,
            19,
            "the owner key is `build.target`, not the text before the first `:`",
        ),
    ];

    for (stem, lf_text, line, character, why) in cases {
        for (ending, suffix) in [("\n", "lf"), ("\r\n", "crlf")] {
            let text = lf_text.replace('\n', ending);
            let path = workspace.path().join(format!("{stem}-{suffix}.md"));
            std::fs::write(&path, &text).unwrap();
            let uri = url::Url::from_file_path(&path).unwrap();
            open(&fixture, uri.as_str(), &text);

            let labels = completion_labels(&mut fixture, uri.as_str(), line, character);
            assert!(
                labels.iter().any(|label| label == "string"),
                "{stem} ({suffix}): {why}; got {labels:?}"
            );
        }
    }

    fixture.shutdown();
}

/// A malformed edit elsewhere in the block must not cost the line being authored
/// its semantic ownership.
///
/// The last-good tree is consulted per entry — its key token is re-read at the
/// span it recorded — so an unrelated broken value leaves untouched keys
/// structurally owned instead of surrendering every one of them at once.
#[test]
fn malformed_buffer_retains_structural_ownership_of_untouched_keys() {
    let workspace = LspWorkspace::new();
    let good = concat!(
        "---\n",
        "\"$schema\":\n",
        "  \"build.target\": type-definition\n",
        "\"build.target\": str\n",
        "---\n\nbody\n",
    );
    let path = workspace.path().join("last-good.md");
    std::fs::write(&path, good).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(path).unwrap();
    open(&fixture, uri.as_str(), good);
    assert!(
        completion_labels(&mut fixture, uri.as_str(), 3, 19)
            .iter()
            .any(|l| l == "string"),
        "baseline: the valid buffer completes"
    );

    // Break the YAML on a *later* line, leaving lines 0-3 byte-identical.
    let head = &good[..good.find("---\n\nbody").unwrap()];
    let broken = format!("{head}bad: [unclosed\n---\n\nbody\n");
    fixture.notify(
        "textDocument/didChange",
        json!({
            "textDocument": { "uri": uri.as_str(), "version": 2 },
            "contentChanges": [ { "text": broken } ]
        }),
    );

    let labels = completion_labels(&mut fixture, uri.as_str(), 3, 19);
    assert!(
        labels.iter().any(|label| label == "string"),
        "a malformed value on a later line must not cost `build.target` its \
         declared `type-definition` ownership; got {labels:?}"
    );

    fixture.shutdown();
}

/// Completion must address the value being authored by its **complete**
/// structural key path, not by one decoded ancestor name.
///
/// Two whole classes of activation are invisible to a single-segment owner. A
/// nested semantic property is recorded at `/parameter/type` — the authoring
/// shape the meta-schema feature itself uses — while a search keyed on the first
/// ancestor looks for `/parameter` and finds nothing. A top-level key holding
/// `/` or `~` is recorded RFC 6901-encoded (`/a~1b`, `/c~0d`), so comparing it
/// against the decoded `a/b` / `c~d` never matches. Each shape is exercised in
/// its scalar and `[]` sequence form, under LF and CRLF.
#[test]
fn meta_schema_completion_matches_complete_structural_pointers() {
    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));

    // (file stem, source, line, character, expected label, why)
    let cases: [(&str, &str, u32, u32, &str, &str); 8] = [
        (
            "nested-type-definition",
            "---\n$schema:\n  parameter:\n    type: type-definition\nparameter:\n  type: str\n---\n\nbody\n",
            5,
            11,
            "string",
            "a nested `type-definition` is recorded at `/parameter/type`",
        ),
        (
            "nested-schema",
            "---\n$schema:\n  nested:\n    decl: schema\nnested:\n  decl: ./\n---\n\nbody\n",
            5,
            10,
            "./schema.yaml",
            "a nested `schema` is recorded at `/nested/decl`",
        ),
        (
            "slash-key",
            "---\n$schema:\n  \"a/b\": type-definition\n\"a/b\": str\n---\n\nbody\n",
            3,
            10,
            "string",
            "`a/b` is recorded encoded as `/a~1b`",
        ),
        (
            "tilde-key",
            "---\n$schema:\n  \"c~d\": type-definition\n\"c~d\": str\n---\n\nbody\n",
            3,
            10,
            "string",
            "`c~d` is recorded encoded as `/c~0d`",
        ),
        (
            "nested-type-definition-array",
            "---\n$schema:\n  parameter:\n    type: type-definition[]\nparameter:\n  type:\n    - str\n---\n\nbody\n",
            6,
            9,
            "string",
            "the `[]` form of a nested `type-definition`",
        ),
        (
            "nested-schema-array",
            "---\n$schema:\n  nested:\n    decl: schema[]\nnested:\n  decl:\n    - ./\n---\n\nbody\n",
            6,
            8,
            "./schema.yaml",
            "the `[]` form of a nested `schema`",
        ),
        (
            "slash-key-array",
            "---\n$schema:\n  \"a/b\": type-definition[]\n\"a/b\":\n  - str\n---\n\nbody\n",
            4,
            7,
            "string",
            "the `[]` form of an RFC 6901-escaped `/` owner",
        ),
        (
            "tilde-key-array",
            "---\n$schema:\n  \"c~d\": type-definition[]\n\"c~d\":\n  - str\n---\n\nbody\n",
            4,
            7,
            "string",
            "the `[]` form of an RFC 6901-escaped `~` owner",
        ),
    ];

    // Collected rather than asserted per case: each row is an independent
    // activation class, and one failure must not hide the other seven.
    let mut failures = Vec::new();
    for (stem, lf_text, line, character, expected, why) in cases {
        for (ending, suffix) in [("\n", "lf"), ("\r\n", "crlf")] {
            let text = lf_text.replace('\n', ending);
            let path = workspace.path().join(format!("{stem}-{suffix}.md"));
            std::fs::write(&path, &text).unwrap();
            let uri = url::Url::from_file_path(&path).unwrap();
            open(&fixture, uri.as_str(), &text);

            let labels = completion_labels(&mut fixture, uri.as_str(), line, character);
            if !labels.iter().any(|label| label == expected) {
                failures.push(format!(
                    "{stem} ({suffix}): {why}; expected {expected:?} in {labels:?}"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));

    fixture.shutdown();
}

/// Last-good retention must cover the complete-pointer shapes too.
///
/// The nested and escaped owners resolve through the same per-entry
/// still-placed check as flat keys, so a malformed value on a later line must
/// leave them structurally owned rather than surrendering their activation.
#[test]
fn malformed_buffer_retains_nested_and_escaped_semantic_owners() {
    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));

    // (file stem, source, line, character)
    let cases: [(&str, &str, u32, u32); 3] = [
        (
            "retain-nested",
            "---\n$schema:\n  parameter:\n    type: type-definition\nparameter:\n  type: str\n",
            5,
            11,
        ),
        (
            "retain-slash",
            "---\n$schema:\n  \"a/b\": type-definition\n\"a/b\": str\n",
            3,
            10,
        ),
        (
            "retain-tilde",
            "---\n$schema:\n  \"c~d\": type-definition\n\"c~d\": str\n",
            3,
            10,
        ),
    ];

    for (stem, head, line, character) in cases {
        let good = format!("{head}---\n\nbody\n");
        let path = workspace.path().join(format!("{stem}.md"));
        std::fs::write(&path, &good).unwrap();
        let uri = url::Url::from_file_path(&path).unwrap();
        open(&fixture, uri.as_str(), &good);
        assert!(
            completion_labels(&mut fixture, uri.as_str(), line, character)
                .iter()
                .any(|label| label == "string"),
            "{stem}: baseline valid buffer must complete"
        );

        let broken = format!("{head}bad: [unclosed\n---\n\nbody\n");
        fixture.notify(
            "textDocument/didChange",
            json!({
                "textDocument": { "uri": uri.as_str(), "version": 2 },
                "contentChanges": [ { "text": broken } ]
            }),
        );

        let labels = completion_labels(&mut fixture, uri.as_str(), line, character);
        assert!(
            labels.iter().any(|label| label == "string"),
            "{stem}: a malformed value on a later line must not cost the owner \
             its declared semantic activation; got {labels:?}"
        );
    }

    fixture.shutdown();
}

/// A standalone inner property definition whose key contains punctuation must
/// identify the rejected property in its schema event and keep its own range.
///
/// A dotted lookup string cannot distinguish the property `build.target` from
/// the nested path `build` → `target`, so with both authored it resolved to
/// whichever appeared first — ranging a *valid* sibling definition instead of
/// the rejected one. The nested/flat pair is deliberate: it is the collision the
/// dotted spelling is blind to.
#[test]
fn standalone_inner_definition_diagnostics_address_punctuated_keys() {
    // (file, text, offending substring, property)
    let cases: [(&str, &str, &str, &str); 3] = [
        (
            "pure-dotted.yaml",
            "$schema:\n  build:\n    target: number\n  \"build.target\": str(\n",
            "str(",
            "build.target",
        ),
        (
            "pure-slash.yaml",
            "$schema:\n  a:\n    b: number\n  \"a/b\": str(\n",
            "str(",
            "a/b",
        ),
        (
            "tagged-colon.yaml",
            "kind: schema\ntypes:\n  \"host: port\": str(\n",
            "str(",
            "host: port",
        ),
    ];

    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    for (file, text, offending, property) in cases {
        let path = workspace.path().join(file);
        std::fs::write(&path, text).unwrap();
        let uri = url::Url::from_file_path(path).unwrap();
        open(&fixture, uri.as_str(), text);
        let diagnostics = fixture.wait_for_diagnostics(uri.as_str());

        assert!(
            diagnostics.iter().any(|diagnostic| {
                common::matches_event_code(diagnostic, "schema/malformed")
                    && diagnostic["data"]["user_event"]["detail"]["property"] == json!(property)
            }),
            "{file}: a punctuated key must retain its inner-definition detail: {diagnostics:?}"
        );
        let reported = diagnostics
            .iter()
            .find(|d| crate::common::matches_event_code(d, "dm.schema.invalid_type_definition"))
            .expect("the inner-definition diagnostic");
        assert_eq!(
            reported["range"],
            range_of(text, offending),
            "{file}: the range must cover only the offending value: {reported:?}"
        );
    }

    fixture.shutdown();
}

// ── Session cleanup ownership (spec.md "Own network, process, and rendering
// resources": bounded cleanup on success, failure, and cancellation) ──

/// A failing assertion must not detach the server worker: teardown runs during
/// the unwind, waits for the worker within `common::SERVER_EXIT_BOUND`, and only
/// then is the workspace released.
///
/// The proof is ordering, not liveness. The worker records — from its own
/// thread, as the last thing it does — whether the workspace root still exists
/// at the instant its body returns, and `LspWorkspace`'s drop records the
/// deletion. A teardown that detached the worker instead of waiting for it
/// would let the delete land first, so the recorded sequence, not merely the
/// absence of a hang, is what distinguishes the two.
///
/// The 300 ms worker epilogue is what makes that distinction deterministic: an
/// undelayed worker finishes so soon after the connection closes that a
/// detaching teardown would usually still win the race by accident.
#[test]
fn server_worker_finishes_before_workspace_release_during_unwind() {
    let workspace = LspWorkspace::new();
    let observations = workspace.observations();

    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut fixture =
            LspFixture::start_with_worker_epilogue_delay(&workspace, Duration::from_millis(300));
        fixture.initialize(neovim_like_initialize_params(workspace.path()));
        panic!("simulate a failing assertion mid-session");
    }));
    assert!(outcome.is_err(), "the failure path must unwind");

    // Everything above has dropped the fixture; the workspace is still alive
    // here because the fixture borrowed it.
    assert_eq!(
        observations.events(),
        vec![TeardownEvent::WorkerFinished {
            workspace_present: true
        }],
        "the unwinding fixture must reap its server worker, and must observe the \
         workspace still present when it does"
    );

    drop(workspace);
    assert_eq!(
        observations.events(),
        vec![
            TeardownEvent::WorkerFinished {
                workspace_present: true
            },
            TeardownEvent::WorkspaceReleased,
        ],
        "the workspace must be deleted strictly after the worker finished"
    );
}

/// Requirement 3: every operand position, in a body interpolation and in an
/// Expression-typed frontmatter value. Each `B*`/`F*` line holds exactly one
/// flagged identifier, except `B2` (both ternary branches). `S*` lines handle
/// absence and must stay silent; `D*` lines spell a dash-separated key.
const OPERAND_DOC: &str = concat!(
    "---\n",
    "$schema:\n",
    "  f1: expression\n",
    "  f2: expression\n",
    "  f3: expression\n",
    "  f4: expression\n",
    "  f5: expression\n",
    "  f6: expression\n",
    "  f7: expression\n",
    "known: 1\n",
    "ok: true\n",
    "foo--bar: x\n",
    "a-b: y\n",
    "iteration-1: 3\n",
    "f1: known - fm_bin\n",
    "f2: \"known ? fm_then : known\"\n",
    "f3: abs(fm_arg)\n",
    "f4: known || fm_rhs\n",
    "f5: \"fm_quiet ? fm_quiet : is_null(fm_other)\"\n",
    "f6: 'foo--bar'\n",
    "f7: a- b\n",
    "---\n",
    "\n",
    "B1: {{ known - bin_op }}\n",
    "B2: {{ known ? then_b : else_b }}\n",
    "B3: {{ abs(fn_arg) }}\n",
    "B4: {{ known || rhs_var }}\n",
    "B5: {{ is_empty(lower(nested)) }}\n",
    "S1: {{ quiet1 || \"d\" }} {{ quiet2 ? quiet2 : \"none\" }} {{ is_null(quiet3) }} {{ isEmpty(quiet4) }}\n",
    "S2: {{ ok ? known : null }} {{ repo }} {{ fm['typo-key'] }}\n",
    "D1: {{ foo--bar }}\n",
    "D2: {{ a- b }}\n",
    "D3: {{ iteration - 1 }} {{ c_op - d_op }}\n",
);

/// `(line, start character, end character)` of `needle` on the line that
/// starts with `marker`. ASCII, so UTF-16 columns are byte columns.
fn span_on(doc: &str, marker: &str, needle: &str) -> (u64, u64, u64) {
    let (line, text) = doc
        .lines()
        .enumerate()
        .find(|(_, text)| text.starts_with(marker))
        .unwrap_or_else(|| panic!("no line starting with {marker}"));
    let start = text.find(needle).unwrap_or_else(|| panic!("{needle} not on {marker}"));
    (line as u64, start as u64, (start + needle.len()) as u64)
}

fn diagnostic_span(diagnostic: &Value) -> (u64, u64, u64) {
    let range = &diagnostic["range"];
    assert_eq!(range["start"]["line"], range["end"]["line"], "{diagnostic}");
    (
        range["start"]["line"].as_u64().unwrap(),
        range["start"]["character"].as_u64().unwrap(),
        range["end"]["character"].as_u64().unwrap(),
    )
}

fn undeclared_property_diagnostics(diagnostics: &[Value]) -> Vec<Value> {
    diagnostics
        .iter()
        .filter(|diagnostic| crate::common::matches_event_code(diagnostic, "dm.expression.undeclared_property"))
        .cloned()
        .collect()
}

fn open_operand_doc(fixture: &mut LspFixture<'_>, workspace: &LspWorkspace) -> (String, Vec<Value>) {
    std::fs::write(workspace.path().join("operands.md"), OPERAND_DOC).unwrap();
    fixture.initialize(vscode_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(workspace.path().join("operands.md")).unwrap();
    open(fixture, uri.as_str(), OPERAND_DOC);
    let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
    (uri.as_str().to_string(), undeclared_property_diagnostics(&diagnostics))
}

#[test]
fn undeclared_property_fires_in_every_operand_position_at_warning_severity() {
    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start(&workspace);
    let (_, unknown) = open_operand_doc(&mut fixture, &workspace);

    let expected = vec![
        (span_on(OPERAND_DOC, "f1:", "fm_bin"), "darkmatter.frontmatter"),
        (span_on(OPERAND_DOC, "f2:", "fm_then"), "darkmatter.frontmatter"),
        (span_on(OPERAND_DOC, "f3:", "fm_arg"), "darkmatter.frontmatter"),
        // `||` has one absence rule everywhere: its left operand is an absence
        // check, its right operand an ordinary read, so `f4`'s `fm_rhs` is
        // reported exactly like `B4`'s body `rhs_var`.
        (span_on(OPERAND_DOC, "f4:", "fm_rhs"), "darkmatter.frontmatter"),
        (span_on(OPERAND_DOC, "f6:", "foo--bar"), "darkmatter.frontmatter"),
        (span_on(OPERAND_DOC, "f7:", "a- b"), "darkmatter.frontmatter"),
        (span_on(OPERAND_DOC, "B1:", "bin_op"), "darkmatter.compose"),
        (span_on(OPERAND_DOC, "B2:", "then_b"), "darkmatter.compose"),
        (span_on(OPERAND_DOC, "B2:", "else_b"), "darkmatter.compose"),
        (span_on(OPERAND_DOC, "B3:", "fn_arg"), "darkmatter.compose"),
        (span_on(OPERAND_DOC, "B4:", "rhs_var"), "darkmatter.compose"),
        (span_on(OPERAND_DOC, "B5:", "nested"), "darkmatter.compose"),
        // A bare runtime-context name is a document property, never `ctx.repo`.
        (span_on(OPERAND_DOC, "S2:", "repo"), "darkmatter.compose"),
        (span_on(OPERAND_DOC, "D1:", "foo--bar"), "darkmatter.compose"),
        (span_on(OPERAND_DOC, "D2:", "a- b"), "darkmatter.compose"),
        (span_on(OPERAND_DOC, "D3:", "iteration"), "darkmatter.compose"),
        (span_on(OPERAND_DOC, "D3:", "c_op"), "darkmatter.compose"),
        (span_on(OPERAND_DOC, "D3:", "d_op"), "darkmatter.compose"),
    ];

    let mut actual: Vec<((u64, u64, u64), String)> = unknown
        .iter()
        .map(|diagnostic| {
            assert_eq!(diagnostic["severity"], json!(2), "WARNING at both sites: {diagnostic}");
            (diagnostic_span(diagnostic), diagnostic["source"].as_str().unwrap().to_string())
        })
        .collect();
    actual.sort();
    let mut expected: Vec<((u64, u64, u64), String)> = expected
        .into_iter()
        .map(|(range, source)| (range, source.to_string()))
        .collect();
    expected.sort();
    assert_eq!(actual, expected, "{unknown:#?}");

    // The generic message names the root; the key-level one names the key.
    let message_at = |range: (u64, u64, u64)| {
        unknown
            .iter()
            .find(|diagnostic| diagnostic_span(diagnostic) == range)
            .map(|diagnostic| diagnostic["message"].as_str().unwrap().to_string())
            .unwrap()
    };
    assert!(message_at(span_on(OPERAND_DOC, "B1:", "bin_op")).starts_with("`bin_op` is an undeclared document property (unknown type; `null` unless supplied at runtime)"));
    assert!(message_at(span_on(OPERAND_DOC, "D1:", "foo--bar")).contains("frontmatter key `foo--bar` exists"));

    fixture.shutdown();
}

/// Requirement 3 for Expression-typed values authored across lines: literal
/// and folded block scalars, a multi-line double-quoted scalar, and multibyte
/// text before the flagged identifier. Each `blk_*`/`dq_*`/`mb_*` identifier is
/// unknown and must be flagged at its own authored range.
const BLOCK_OPERAND_DOC: &str = concat!(
    "---\n",
    "$schema:\n",
    "  g1: expression\n",
    "  g2: expression\n",
    "  g3: expression\n",
    "  g4: expression\n",
    "known: 1\n",
    "g1: |\n",
    "  known - blk_bin\n",
    "  || lower(blk_arg)\n",
    "g2: >-\n",
    "  known ? blk_then\n",
    "  : blk_else\n",
    "g3: \"known ||\n",
    "  dq_rhs\"\n",
    "g4: |2-\n",
    "    \"naïve café\" || mb_var\n",
    "---\n",
    "\n",
    "body\n",
);

/// `(line, start, end)` of the only occurrence of `needle` in `doc`, in the
/// UTF-16 columns LSP positions use.
fn utf16_span(doc: &str, needle: &str) -> (u64, u64, u64) {
    let (line, text) = doc
        .split('\n')
        .enumerate()
        .find(|(_, text)| text.contains(needle))
        .unwrap_or_else(|| panic!("{needle} not in the document"));
    let start = text[..text.find(needle).unwrap()].encode_utf16().count();
    (line as u64, start as u64, (start + needle.encode_utf16().count()) as u64)
}

#[test]
#[ignore = "alias and block-scalar projection are not yet ported onto ScalarProjection; see darkmatter/fixes/2026-09-20-alias-projection-port"]
fn undeclared_properties_in_block_and_multi_line_expression_values_warn_at_their_own_ranges() {
    for (name, text) in [
        ("blocks.md", BLOCK_OPERAND_DOC.to_string()),
        ("blocks-crlf.md", BLOCK_OPERAND_DOC.replace('\n', "\r\n")),
    ] {
        let workspace = LspWorkspace::new();
        let mut fixture = LspFixture::start(&workspace);
        std::fs::write(workspace.path().join(name), &text).unwrap();
        fixture.initialize(vscode_like_initialize_params(workspace.path()));
        let uri = url::Url::from_file_path(workspace.path().join(name)).unwrap();
        open(&fixture, uri.as_str(), &text);
        let unknown = undeclared_property_diagnostics(&fixture.wait_for_diagnostics(uri.as_str()));

        let mut actual: Vec<(u64, u64, u64)> = unknown
            .iter()
            .map(|diagnostic| {
                assert_eq!(diagnostic["severity"], json!(2), "WARNING: {diagnostic}");
                assert_eq!(diagnostic["source"], json!("darkmatter.frontmatter"), "{diagnostic}");
                diagnostic_span(diagnostic)
            })
            .collect();
        actual.sort();
        let mut expected: Vec<(u64, u64, u64)> =
            ["blk_bin", "blk_arg", "blk_then", "blk_else", "dq_rhs", "mb_var"]
                .into_iter()
                .map(|needle| utf16_span(BLOCK_OPERAND_DOC, needle))
                .collect();
        expected.sort();
        assert_eq!(actual, expected, "{name}: {unknown:#?}");

        fixture.shutdown();
    }
}

/// Requirement 3 for Expression-typed values behind YAML node properties: a
/// tag, an anchor, both in either order, and an alias. Each `tag_*`/`anc_*`/
/// `ali_*` identifier is unknown and must be flagged once, where it is
/// authored. `dup_*` and the malformed `&mal` sit behind redefined anchors,
/// whose definition is not provable from the text: they are diagnosed on the
/// alias token instead (`café`/`naïve` keys make its UTF-16 columns differ
/// from bytes), each distinct issue once and without a quick-fix.
const NODE_PROPERTY_DOC: &str = concat!(
    "---\n",
    "$schema:\n",
    "  t1: expression\n",
    "  t2: expression\n",
    "  t3: expression\n",
    "  t4: expression\n",
    "  t5: expression\n",
    "  t6: expression\n",
    "  t7: expression\n",
    "  café: expression\n",
    "  naïve: expression\n",
    "  t9: expression\n",
    "known: 1\n",
    "t1: !!str known - tag_bin\n",
    "t2: !<tag:yaml.org,2002:str> \"known ? tag_then : lower(tag_arg)\"\n",
    "t3: !!str |-\n",
    "  \"naïve café\" || tag_block\n",
    "t4: &reused !!str '\"naïve café\" || anc_both'\n",
    "t5: *reused\n",
    "t6: !!str &late \"\\\"naïve café\\\" || anc_late\"\n",
    "defaults:\n",
    "  - cond: &only >-\n",
    "      \"naïve café\"\n",
    "      || ali_only\n",
    "t7: *only\n",
    "first: &dup known || dup_first\n",
    "second: &dup known - dup_second - dup_second - dup_other\n",
    "café: *dup\n",
    "bad1: &mal '1 +'\n",
    "bad2: &mal 'known || lower('\n",
    "naïve: *mal\n",
    "t9: !!str '\"naïve café\" || lower('\n",
    "---\n",
    "\n",
    "body\n",
);

#[test]
#[ignore = "alias and block-scalar projection are not yet ported onto ScalarProjection; see darkmatter/fixes/2026-09-20-alias-projection-port"]
fn tagged_anchored_and_aliased_expression_values_are_diagnosed_once_where_authored() {
    for (name, text) in [
        ("properties.md", NODE_PROPERTY_DOC.to_string()),
        ("properties-crlf.md", NODE_PROPERTY_DOC.replace('\n', "\r\n")),
    ] {
        let workspace = LspWorkspace::new();
        let mut fixture = LspFixture::start(&workspace);
        std::fs::write(workspace.path().join(name), &text).unwrap();
        fixture.initialize(vscode_like_initialize_params(workspace.path()));
        let uri = url::Url::from_file_path(workspace.path().join(name)).unwrap();
        open(&fixture, uri.as_str(), &text);
        let diagnostics = fixture.wait_for_diagnostics(uri.as_str());

        let unknown = undeclared_property_diagnostics(&diagnostics);
        let mut actual: Vec<(u64, u64, u64)> = unknown
            .iter()
            .map(|diagnostic| {
                assert_eq!(diagnostic["severity"], json!(2), "WARNING: {diagnostic}");
                assert_eq!(diagnostic["source"], json!("darkmatter.frontmatter"), "{diagnostic}");
                diagnostic_span(diagnostic)
            })
            .collect();
        actual.sort();
        // `*dup` carries two distinct issues on one range; the repeated
        // `dup_second` collapses into one of them.
        let mut expected: Vec<(u64, u64, u64)> = [
            "tag_bin", "tag_then", "tag_arg", "tag_block", "anc_both", "anc_late", "ali_only", "*dup", "*dup",
        ]
        .into_iter()
        .map(|needle| utf16_span(NODE_PROPERTY_DOC, needle))
        .collect();
        expected.sort();
        assert_eq!(actual, expected, "{name}: {unknown:#?}");

        let alias_token = utf16_span(NODE_PROPERTY_DOC, "*dup");
        assert_eq!(alias_token, (27, 6, 10), "UTF-16 columns, not the byte offset 7");
        let mut on_the_alias: Vec<&str> = unknown
            .iter()
            .filter(|diagnostic| diagnostic_span(diagnostic) == alias_token)
            .map(|diagnostic| {
                assert!(diagnostic["data"].get("replacement").is_none(), "no fix on an alias token: {diagnostic}");
                diagnostic["message"].as_str().unwrap()
            })
            .collect();
        on_the_alias.sort();
        assert_eq!(on_the_alias.len(), 2, "{on_the_alias:#?}");
        assert!(on_the_alias[0].contains("`dup_other`") && on_the_alias[1].contains("`dup_second`"), "{on_the_alias:#?}");

        let mut malformed: Vec<(u64, u64, u64)> = diagnostics
            .iter()
            .filter(|diagnostic| crate::common::matches_event_code(diagnostic, "expression/malformed"))
            .map(|diagnostic| {
                assert_eq!(diagnostic["severity"], json!(2), "WARNING: {diagnostic}");
                diagnostic_span(diagnostic)
            })
            .collect();
        malformed.sort();
        assert_eq!(
            malformed,
            [utf16_span(NODE_PROPERTY_DOC, "*mal"), utf16_span(NODE_PROPERTY_DOC, "\"naïve café\" || lower(")],
            "{name}: {diagnostics:#?}"
        );
        assert_eq!(utf16_span(NODE_PROPERTY_DOC, "*mal"), (30, 7, 11));

        fixture.shutdown();
    }
}

/// The fix for an aliased expression edits the anchor's scalar, so its
/// replacement avoids that scalar's quote, not anything at the alias token.
#[test]
#[ignore = "alias and block-scalar projection are not yet ported onto ScalarProjection; see darkmatter/fixes/2026-09-20-alias-projection-port"]
fn an_aliased_dash_separated_key_fix_avoids_the_defining_scalars_quote() {
    let text = concat!(
        "---\n",
        "$schema:\n",
        "  when: expression\n",
        "foo--bar: x\n",
        "defaults:\n",
        "  - &cond 'foo--bar'\n",
        "when: *cond\n",
        "---\n",
        "\n",
        "body\n",
    );
    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start(&workspace);
    std::fs::write(workspace.path().join("alias-fix.md"), text).unwrap();
    fixture.initialize(vscode_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(workspace.path().join("alias-fix.md")).unwrap();
    open(&fixture, uri.as_str(), text);
    let unknown = undeclared_property_diagnostics(&fixture.wait_for_diagnostics(uri.as_str()));

    assert_eq!(unknown.len(), 1, "{unknown:#?}");
    assert_eq!(diagnostic_span(&unknown[0]), (5, 11, 19), "inside the anchored scalar: {}", unknown[0]);
    assert_eq!(unknown[0]["data"]["key"], "foo--bar", "{}", unknown[0]);
    assert_eq!(unknown[0]["data"]["replacement"], "fm[\"foo--bar\"]", "{}", unknown[0]);

    fixture.shutdown();
}

/// Behind a redefined anchor the same finding lands on the alias token, where
/// a replacement range would be wrong: it carries no fix.
#[test]
#[ignore = "alias and block-scalar projection are not yet ported onto ScalarProjection; see darkmatter/fixes/2026-09-20-alias-projection-port"]
fn a_dash_separated_key_behind_an_unprovable_alias_offers_no_fix() {
    let text = concat!(
        "---\n",
        "$schema:\n",
        "  when: expression\n",
        "foo--bar: x\n",
        "defaults:\n",
        "  - &cond 'other'\n",
        "  - &cond 'foo--bar'\n",
        "when: *cond\n",
        "---\n",
        "\n",
        "body\n",
    );
    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start(&workspace);
    std::fs::write(workspace.path().join("alias-no-fix.md"), text).unwrap();
    fixture.initialize(vscode_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(workspace.path().join("alias-no-fix.md")).unwrap();
    open(&fixture, uri.as_str(), text);
    let unknown = undeclared_property_diagnostics(&fixture.wait_for_diagnostics(uri.as_str()));

    assert_eq!(unknown.len(), 1, "{unknown:#?}");
    assert_eq!(diagnostic_span(&unknown[0]), (7, 6, 11), "the alias token: {}", unknown[0]);
    assert_eq!(unknown[0]["severity"], json!(2), "WARNING: {}", unknown[0]);
    assert!(unknown[0]["data"].get("replacement").is_none(), "{}", unknown[0]);
    let actions = fixture
        .request(
            "textDocument/codeAction",
            json!({
                "textDocument": { "uri": uri.as_str() },
                "range": unknown[0]["range"],
                "context": { "diagnostics": [unknown[0]] }
            }),
        )
        .result
        .expect("code actions");
    assert!(actions.as_array().is_none_or(Vec::is_empty), "{actions:#?}");

    fixture.shutdown();
}

/// An alias is analyzed in the node the YAML parser resolved it to, which no
/// reading of the text has to find: a `-` sequence item with an explicit
/// indentation indicator, a multi-line plain scalar in a nested mapping, an
/// anchor whose name a comment and a string repeat, a scalar on the line after
/// its anchor, and an anchor redefined only after the alias. `*shape` is a
/// collection and reports nothing; `a7` reads `&later` after its redefinition
/// and keeps the alias token.
const RESOLVED_ALIAS_DOC: &str = concat!(
    "---\n",
    "$schema:\n",
    "  a1: expression\n",
    "  a2: expression\n",
    "  a3: expression\n",
    "  a4: expression\n",
    "  a5: expression\n",
    "  a6: expression\n",
    "  a7: expression\n",
    "known: 1\n",
    "defs:\n",
    "  - &seq |2-\n",
    "      \"naïve café\" || ali_seq\n",
    "  - nested:\n",
    "      deep: &deep known ||\n",
    "        ali_deep\n",
    "  - &noted '\"naïve café\" || ali_noted' # see &noted\n",
    "  - \"mentions &noted too\"\n",
    "  - &shape { a: 1 }\n",
    "next: &next\n",
    "  known || ali_next\n",
    "early: &later known || ali_before\n",
    "a1: *seq\n",
    "a2: *deep\n",
    "a3: *noted\n",
    "a4: *next\n",
    "a5: *later\n",
    "a6: *shape\n",
    "again: &later known || ali_after\n",
    "a7: *later\n",
    "---\n",
    "\n",
    "body\n",
);

#[test]
#[ignore = "alias and block-scalar projection are not yet ported onto ScalarProjection; see darkmatter/fixes/2026-09-20-alias-projection-port"]
fn aliases_are_analyzed_in_the_definition_the_yaml_parser_resolved() {
    for (name, text) in [
        ("resolved.md", RESOLVED_ALIAS_DOC.to_string()),
        ("resolved-crlf.md", RESOLVED_ALIAS_DOC.replace('\n', "\r\n")),
    ] {
        let workspace = LspWorkspace::new();
        let mut fixture = LspFixture::start(&workspace);
        std::fs::write(workspace.path().join(name), &text).unwrap();
        fixture.initialize(vscode_like_initialize_params(workspace.path()));
        let uri = url::Url::from_file_path(workspace.path().join(name)).unwrap();
        open(&fixture, uri.as_str(), &text);
        let unknown = undeclared_property_diagnostics(&fixture.wait_for_diagnostics(uri.as_str()));

        let mut actual: Vec<(u64, u64, u64)> = unknown
            .iter()
            .map(|diagnostic| {
                assert_eq!(diagnostic["severity"], json!(2), "WARNING: {diagnostic}");
                assert_eq!(diagnostic["source"], json!("darkmatter.frontmatter"), "{diagnostic}");
                diagnostic_span(diagnostic)
            })
            .collect();
        actual.sort();
        let redefined = span_on(RESOLVED_ALIAS_DOC, "a7:", "*later");
        let mut expected: Vec<(u64, u64, u64)> = ["ali_seq", "ali_deep", "ali_noted", "ali_next", "ali_before"]
            .into_iter()
            .map(|needle| utf16_span(RESOLVED_ALIAS_DOC, needle))
            .chain([redefined])
            .collect();
        expected.sort();
        assert_eq!(actual, expected, "{name}: {unknown:#?}");

        let on_the_alias = unknown
            .iter()
            .find(|diagnostic| diagnostic_span(diagnostic) == redefined)
            .expect("asserted above");
        assert!(on_the_alias["message"].as_str().unwrap().contains("`ali_after`"), "{on_the_alias}");

        fixture.shutdown();
    }
}

#[test]
fn dash_separated_key_carries_its_replacement_and_quick_fix() {
    let workspace = LspWorkspace::new();
    let mut fixture = LspFixture::start(&workspace);
    let (uri, unknown) = open_operand_doc(&mut fixture, &workspace);
    let at = |marker: &str, needle: &str| {
        let range = span_on(OPERAND_DOC, marker, needle);
        unknown
            .iter()
            .find(|diagnostic| diagnostic_span(diagnostic) == range)
            .unwrap_or_else(|| panic!("no diagnostic at {marker} {needle}: {unknown:#?}"))
            .clone()
    };

    let cases = [
        (at("D1:", "foo--bar"), "foo--bar", "fm['foo--bar']"),
        (at("D2:", "a- b"), "a-b", "a-b"),
        // Single-quoted YAML: the replacement must not use `'`.
        (at("f6:", "foo--bar"), "foo--bar", "fm[\"foo--bar\"]"),
        (at("f7:", "a- b"), "a-b", "a-b"),
    ];
    for (diagnostic, key, replacement) in &cases {
        assert_eq!(diagnostic["data"]["key"], json!(key), "structured data: {diagnostic}");
        assert_eq!(diagnostic["data"]["replacement"], json!(replacement), "structured data: {diagnostic}");
        assert_eq!(diagnostic["data"]["user_event"]["detail"]["suggestion"], json!(key), "{diagnostic}");
        // With `data` echoed, and without it (a client that drops `data`): the
        // same single edit over the subtraction.
        let mut stripped = diagnostic.clone();
        stripped.as_object_mut().unwrap().remove("data");
        for sent in [diagnostic.clone(), stripped] {
            let actions = fixture
                .request(
                    "textDocument/codeAction",
                    json!({
                        "textDocument": { "uri": uri },
                        "range": sent["range"],
                        "context": { "diagnostics": [sent] }
                    }),
                )
                .result
                .expect("code actions");
            let actions = actions.as_array().expect("action array");
            assert_eq!(actions.len(), 1, "{actions:#?}");
            assert_eq!(actions[0]["kind"], json!("quickfix"));
            assert_eq!(collect_new_texts(&actions[0]["edit"]), [replacement.to_string()]);
            let edit_range = &actions[0]["edit"]["documentChanges"][0]["edits"][0]["range"];
            assert_eq!(edit_range, &diagnostic["range"], "{actions:#?}");
        }
    }

    // Ambiguous arithmetic has passive event data but no replacement or fix.
    for (marker, needle) in [("D3:", "iteration"), ("B1:", "bin_op")] {
        let diagnostic = at(marker, needle);
        assert!(diagnostic["data"].get("replacement").is_none(), "{diagnostic}");
        let actions = fixture
            .request(
                "textDocument/codeAction",
                json!({
                    "textDocument": { "uri": uri },
                    "range": diagnostic["range"],
                    "context": { "diagnostics": [diagnostic] }
                }),
            )
            .result
            .expect("code actions");
        assert!(actions.as_array().is_none_or(Vec::is_empty), "{actions:#?}");
    }

    fixture.shutdown();
}

#[test]
fn a_frontmatter_less_document_never_reports_undeclared_properties() {
    let text = "# No frontmatter\n\n{{ mystery - other }} {{ a ? b : lower(c) }} {{ foo--bar }}\n";
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("bare.md"), text).unwrap();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(workspace.path().join("bare.md")).unwrap();
    open(&fixture, uri.as_str(), text);

    let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
    assert!(
        undeclared_property_diagnostics(&diagnostics).is_empty(),
        "any name could be a `--set` value: {diagnostics:#?}"
    );

    fixture.shutdown();
}

/// The 2026-10-17 incident file (`schemas/feature-review.yaml` mid-edit) with
/// its first comment line replaced by a `kind: schema-trigger` claim and one
/// character before the line-17 error replaced by a non-BMP character, so the
/// error stays at character column 93 while its UTF-8 and UTF-16 offsets
/// differ from each other and from the character count.
fn claimed_incident_envelope() -> String {
    let incident = include_str!("../../../lib/tests/fixtures/triggers/feature-review-incident.yaml");
    let mut lines: Vec<String> = incident.split('\n').map(str::to_string).collect();
    assert!(lines[0].starts_with('#'), "{}", lines[0]);
    lines[0] = "kind: schema-trigger".to_string();
    assert!(lines[16].contains("every finding"), "{}", lines[16]);
    lines[16] = lines[16].replacen("every finding", "😀very finding", 1);
    lines.join("\n")
}

/// A claimed envelope that is not valid YAML is diagnosed at the parser's
/// position, converted into the negotiated encoding (never byte columns).
#[test]
fn a_claimed_unparseable_trigger_envelope_is_diagnosed_at_its_yaml_position() {
    let envelope = claimed_incident_envelope();
    let line = &envelope.split('\n').nth(16).unwrap();
    let colon = line.find("): <title>").unwrap() + 1;
    assert_eq!(line[..colon].chars().count(), 92, "the error stays at character column 93");
    for (encoding, character) in [
        ("utf-16", line[..colon].encode_utf16().count()),
        ("utf-8", colon),
    ] {
        let workspace = LspWorkspace::new();
        init_repository(workspace.path());
        let schemas = workspace.path().join("schemas");
        std::fs::create_dir(&schemas).unwrap();
        let path = schemas.join("broken.yaml");
        std::fs::write(&path, &envelope).unwrap();
        let mut params = neovim_like_initialize_params(workspace.path());
        params["capabilities"]["general"]["positionEncodings"] = json!([encoding]);
        let mut fixture = LspFixture::start(&workspace);
        let result = fixture.initialize(params);
        assert_eq!(result["capabilities"]["positionEncoding"], json!(encoding));
        let uri = url::Url::from_file_path(&path).unwrap();
        open(&fixture, uri.as_str(), &envelope);

        // Startup's registry preparation already published the closed
        // file's diagnostic; the open buffer's publication is versioned.
        let diagnostics = loop {
            let params = fixture.wait_for_diagnostics_params(uri.as_str());
            if !params["version"].is_null() {
                break params["diagnostics"].as_array().cloned().unwrap_or_default();
            }
        };
        let trigger: Vec<&Value> = diagnostics
            .iter()
            .filter(|diagnostic| crate::common::matches_event_code(diagnostic, "dm.schema.prepare"))
            .collect();
        assert_eq!(trigger.len(), 1, "{encoding}: {diagnostics:#?}");
        let message = trigger[0]["message"].as_str().unwrap();
        assert!(message.contains("is not valid YAML at line 17, column 93"), "{encoding}: {message}");
        assert!(!message.contains("match expression"), "{encoding}: {message}");
        assert_eq!(
            trigger[0]["range"]["start"],
            json!({ "line": 16, "character": character }),
            "{encoding}: {diagnostics:#?}"
        );
        assert_eq!(trigger[0]["range"]["end"]["line"], json!(16), "{encoding}");
        fixture.shutdown();
    }
}

/// The incident file verbatim: an ordinary schema-root file that is not valid
/// YAML and does not claim the envelope gets no trigger diagnostic.
#[test]
fn an_unclaimed_unparseable_schema_root_file_gets_no_trigger_diagnostic() {
    let incident = include_str!("../../../lib/tests/fixtures/triggers/feature-review-incident.yaml");
    let workspace = LspWorkspace::new();
    init_repository(workspace.path());
    let schemas = workspace.path().join("schemas");
    std::fs::create_dir(&schemas).unwrap();
    let path = schemas.join("feature-review.yaml");
    std::fs::write(&path, incident).unwrap();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(neovim_like_initialize_params(workspace.path()));
    let uri = url::Url::from_file_path(&path).unwrap();
    open(&fixture, uri.as_str(), incident);

    let diagnostics = fixture.wait_for_diagnostics(uri.as_str());
    assert!(
        diagnostics.iter().all(|diagnostic| {
            !diagnostic["message"].as_str().unwrap_or_default().contains("schema-trigger")
        }),
        "{diagnostics:#?}"
    );
    fixture.shutdown();
}
