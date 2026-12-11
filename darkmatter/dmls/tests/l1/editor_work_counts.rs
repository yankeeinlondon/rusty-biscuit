//! The work counters an editor session moves: overlay builds, provider
//! diagnostics runs, refresh batches, and publishes.

use crate::common::{LspFixture, LspWorkspace};
use dmls::work_counters::{WorkCounts, work_counts};
use serde_json::{Value, json};

/// The session's editor counters, without the reads, hashes, and index work
/// other tests cover.
fn editor_work(counts: WorkCounts) -> WorkCounts {
    WorkCounts {
        overlay_builds: counts.overlay_builds,
        provider_diagnostic_runs: counts.provider_diagnostic_runs,
        refresh_batches: counts.refresh_batches,
        publishes: counts.publishes,
        ..WorkCounts::default()
    }
}

fn initialize_params(workspace: &LspWorkspace) -> Value {
    json!({
        "processId": null,
        "rootUri": url::Url::from_directory_path(workspace.path()).unwrap().as_str(),
        "capabilities": {}
    })
}

#[test]
fn an_edit_and_a_hover_each_count_the_work_they_cause() {
    let workspace = LspWorkspace::new();
    let uri = url::Url::from_file_path(workspace.path().join("doc.md")).unwrap();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(initialize_params(&workspace));
    fixture.notify(
        "textDocument/didOpen",
        json!({ "textDocument": {
            "uri": uri.as_str(), "languageId": "markdown", "version": 1,
            "text": "---\ntitle: One\n---\n\n# Heading\n"
        } }),
    );
    fixture.flush_server();

    let before = work_counts();
    fixture.notify(
        "textDocument/didChange",
        json!({
            "textDocument": { "uri": uri.as_str(), "version": 2 },
            "contentChanges": [{ "text": "---\ntitle: One\n---\n\n# Heading\n\nEdited.\n" }]
        }),
    );
    fixture.flush_server();
    assert_eq!(
        editor_work(work_counts().since(before)),
        WorkCounts {
            overlay_builds: 1,
            provider_diagnostic_runs: 1,
            refresh_batches: 1,
            publishes: 1,
            ..WorkCounts::default()
        }
    );

    let before = work_counts();
    let hover = fixture.request(
        "textDocument/hover",
        json!({ "textDocument": { "uri": uri.as_str() }, "position": { "line": 1, "character": 2 } }),
    );
    assert!(hover.result.is_some_and(|result| !result.is_null()), "the hover ran");
    let hovered = editor_work(work_counts().since(before));
    assert!(hovered.overlay_builds > 0, "{hovered:?}");
    assert_eq!(hovered.provider_diagnostic_runs, 1, "{hovered:?}");
    assert_eq!((hovered.refresh_batches, hovered.publishes), (0, 0), "{hovered:?}");
    fixture.shutdown();
}
