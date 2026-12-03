//! F2/L1: the real LSP server edits shipped templates in memory. Authoring
//! checks share the catalog parser and never compose a document or its facts.

use std::path::Path;

use crate::common::{LspFixture, LspWorkspace};
use serde_json::{Value, json};

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn initialize(root: &Path) -> Value {
    json!({
        "processId": null,
        "capabilities": {"general": {"positionEncodings": ["utf-8"]}},
        "workspaceFolders": [{"uri": url::Url::from_directory_path(root).unwrap().as_str(), "name": "events"}]
    })
}

fn changed(fixture: &LspFixture<'_>, uri: &str, version: i32, text: &str) {
    fixture.notify("textDocument/didChange", json!({
        "textDocument": {"uri": uri, "version": version},
        "contentChanges": [{"text": text}]
    }));
}

fn diagnostics(fixture: &mut LspFixture<'_>, uri: &str) -> Vec<Value> {
    fixture.flush_server();
    let latest = fixture.wait_for_diagnostics_params(uri);
    while fixture.take_buffered_diagnostics(uri).is_some() {}
    latest["diagnostics"].as_array().unwrap().clone()
}

fn position(text: &str, offset: usize) -> Value {
    let prefix = &text[..offset];
    json!({"line": prefix.bytes().filter(|byte| *byte == b'\n').count(), "character": prefix.rsplit('\n').next().unwrap().len()})
}

#[test]
fn shipped_template_in_memory_edit_checks_detail_and_completes_facts_only() {
    let template = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let trigger = include_str!("../../../schemas/user-event-template.trigger.yaml");
    let definition = include_str!("../../../schemas/partials/user-event-template.yaml");
    let workspace = LspWorkspace::new();
    write(&workspace.path().join(".git/HEAD"), "ref: refs/heads/main\n");
    write(&workspace.path().join(".git/config"), "[core]\nrepositoryformatversion = 0\nbare = false\n");
    std::fs::create_dir_all(workspace.path().join(".git/objects")).unwrap();
    std::fs::create_dir_all(workspace.path().join(".git/refs/heads")).unwrap();
    write(&workspace.path().join("schemas/user-event-template.trigger.yaml"), trigger);
    write(&workspace.path().join("schemas/partials/user-event-template.yaml"), definition);
    let path = workspace.path().join("user-events/interpolate/undefined-untyped/event.md");
    write(&path, template);
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(initialize(workspace.path()));
    fixture.notify("textDocument/didOpen", json!({"textDocument": {
        "uri": uri, "languageId": "markdown", "version": 1, "text": template
    }}));
    let control = diagnostics(&mut fixture, &uri);
    assert!(control.is_empty(), "{control:#?}");
    let title_at = template.find("detail.name").unwrap() + "detail.name".len();
    let response = fixture.request("textDocument/completion", json!({
        "textDocument": {"uri": uri}, "position": position(template, title_at)
    }));
    assert!(response.error.is_none(), "{response:#?}");
    let title_items = response.result.unwrap();
    assert!(title_items.as_array().unwrap().iter().any(|item| item["label"] == "detail.name"), "{title_items:#?}");

    let invalid = template.replace("name: nmae", "name: 123");
    assert_ne!(invalid, template, "the example field is load-bearing");
    assert!(darkmatter::user_events::template::PreparedTemplate::parse("interpolate/undefined-untyped", &invalid).is_err());
    changed(&fixture, &uri, 2, &invalid);
    let failures = diagnostics(&mut fixture, &uri);
    let failure = failures.iter().find(|found| found["data"]["classification"] == "schema/malformed")
        .unwrap_or_else(|| panic!("{failures:#?}"));
    assert!(failure["message"].as_str().unwrap().contains("detail"), "{failure:#?}");
    assert_eq!(failure["data"]["path"], "example.detail.name", "{failure:#?}");
    let expected = position(&invalid, invalid.find("name: 123").unwrap());
    assert_eq!(failure["range"]["start"], expected, "{failure:#?}");

    let completion = format!("{template}\n{{{{ detail.na }}}}\n{{{{  }}}}\n");
    changed(&fixture, &uri, 3, &completion);
    let at = completion.rfind("detail.na").unwrap() + "detail.na".len();
    let response = fixture.request("textDocument/completion", json!({
        "textDocument": {"uri": uri}, "position": position(&completion, at)
    }));
    assert!(response.error.is_none(), "{response:#?}");
    let items = response.result.unwrap();
    assert!(items.as_array().unwrap().iter().any(|item| item["label"] == "detail.name"), "{items:#?}");
    let root_at = completion.rfind("{{  }}").unwrap() + 3;
    let response = fixture.request("textDocument/completion", json!({
        "textDocument": {"uri": uri}, "position": position(&completion, root_at)
    }));
    assert!(response.error.is_none(), "{response:#?}");
    let roots = response.result.unwrap();
    assert!(roots.as_array().unwrap().iter().any(|item| item["label"] == "detail"), "{roots:#?}");
    assert!(!roots.as_array().unwrap().iter().any(|item| matches!(item["label"].as_str(), Some("title" | "env" | "ctx" | "load_data"))), "{roots:#?}");

    changed(&fixture, &uri, 4, template);
    let repaired = diagnostics(&mut fixture, &uri);
    assert!(repaired.is_empty(), "{repaired:#?}");
    fixture.shutdown();
}

#[test]
fn template_dead_branch_call_is_forbidden_without_evaluation() {
    #[cfg(feature = "effects-instrumentation")]
    let effects_before = (darkmatter::effects::engine_build_count(), darkmatter::effects::network_attempt_count());
    let template = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let trigger = include_str!("../../../schemas/user-event-template.trigger.yaml");
    let definition = include_str!("../../../schemas/partials/user-event-template.yaml");
    let workspace = LspWorkspace::new();
    write(&workspace.path().join(".git/HEAD"), "ref: refs/heads/main\n");
    write(&workspace.path().join(".git/config"), "[core]\nrepositoryformatversion = 0\nbare = false\n");
    std::fs::create_dir_all(workspace.path().join(".git/objects")).unwrap();
    std::fs::create_dir_all(workspace.path().join(".git/refs/heads")).unwrap();
    write(&workspace.path().join("schemas/user-event-template.trigger.yaml"), trigger);
    write(&workspace.path().join("schemas/partials/user-event-template.yaml"), definition);
    let text = format!("{template}\n{{{{ false ? load_data('missing.yaml') : detail.name }}}}\n");
    let path = workspace.path().join("user-events/interpolate/undefined-untyped/event.md");
    write(&path, &text);
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(initialize(workspace.path()));
    fixture.notify("textDocument/didOpen", json!({"textDocument": {
        "uri": uri, "languageId": "markdown", "version": 1, "text": text
    }}));
    let failures = diagnostics(&mut fixture, &uri);
    let failure = failures.iter().find(|found| found["data"]["classification"] == "expression/not-allowed")
        .unwrap_or_else(|| panic!("{failures:#?}"));
    assert!(failure["range"]["start"]["line"].as_u64().unwrap() >= template.lines().count() as u64, "{failure:#?}");
    assert!(!workspace.path().join("missing.yaml").exists());
    #[cfg(feature = "effects-instrumentation")]
    assert_eq!(effects_before, (darkmatter::effects::engine_build_count(), darkmatter::effects::network_attempt_count()));
    fixture.shutdown();
}

#[test]
fn template_missing_and_malformed_frontmatter_keep_passive_authoring_identity() {
    let template = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let trigger = include_str!("../../../schemas/user-event-template.trigger.yaml");
    let definition = include_str!("../../../schemas/partials/user-event-template.yaml");
    let workspace = LspWorkspace::new();
    write(&workspace.path().join(".git/HEAD"), "ref: refs/heads/main\n");
    write(&workspace.path().join(".git/config"), "[core]\nrepositoryformatversion = 0\nbare = false\n");
    std::fs::create_dir_all(workspace.path().join(".git/objects")).unwrap();
    std::fs::create_dir_all(workspace.path().join(".git/refs/heads")).unwrap();
    write(&workspace.path().join("schemas/user-event-template.trigger.yaml"), trigger);
    write(&workspace.path().join("schemas/partials/user-event-template.yaml"), definition);
    let missing = template.split_once("\n---\n").unwrap().1;
    let path = workspace.path().join("user-events/interpolate/undefined-untyped/event.md");
    write(&path, missing);
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(initialize(workspace.path()));
    fixture.notify("textDocument/didOpen", json!({"textDocument": {
        "uri": uri, "languageId": "markdown", "version": 1, "text": missing
    }}));
    let failures = diagnostics(&mut fixture, &uri);
    assert!(failures.iter().any(|found| found["data"]["classification"] == "schema/malformed"), "{failures:#?}");

    let malformed = "---\ntitle: [\n---\n";
    changed(&fixture, &uri, 2, malformed);
    let failures = diagnostics(&mut fixture, &uri);
    assert!(failures.iter().any(|found| found["data"]["classification"] == "schema/malformed"), "{failures:#?}");

    changed(&fixture, &uri, 3, template);
    let repaired = diagnostics(&mut fixture, &uri);
    assert!(repaired.is_empty(), "{repaired:#?}");
    fixture.shutdown();
}
