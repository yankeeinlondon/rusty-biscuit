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
    let workspace = LspWorkspace::new();
    write(&workspace.path().join(".git/HEAD"), "ref: refs/heads/main\n");
    write(&workspace.path().join(".git/config"), "[core]\nrepositoryformatversion = 0\nbare = false\n");
    std::fs::create_dir_all(workspace.path().join(".git/objects")).unwrap();
    std::fs::create_dir_all(workspace.path().join(".git/refs/heads")).unwrap();
    write(&workspace.path().join("schemas/user-event-template.trigger.yaml"), trigger);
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
    assert!(title_items.as_array().unwrap().iter().any(|item| item["label"] == "err.detail.name"), "{title_items:#?}");

    let invalid = template.replace("name: nmae", "name: 123");
    assert_ne!(invalid, template, "the example field is load-bearing");
    assert!(darkmatter::user_events::template::PreparedTemplate::parse("interpolate/undefined-untyped", &invalid).is_err());
    changed(&fixture, &uri, 2, &invalid);
    let failures = diagnostics(&mut fixture, &uri);
    let failure = failures.iter().find(|found| found["data"]["classification"] == "schema/malformed")
        .unwrap_or_else(|| panic!("{failures:#?}"));
    assert!(failure["message"].as_str().unwrap().contains("detail"), "{failure:#?}");
    assert_eq!(failure["data"]["path"], "example.detail.name", "{failure:#?}");
    crate::common::assert_claimed("dmls.schema_documents", failure);
    let expected = position(&invalid, invalid.find("name: 123").unwrap());
    assert_eq!(failure["range"]["start"], expected, "{failure:#?}");

    let completion = format!("{template}\n{{{{ err.detail.na }}}}\n{{{{  }}}}\n");
    changed(&fixture, &uri, 3, &completion);
    let at = completion.rfind("detail.na").unwrap() + "detail.na".len();
    let response = fixture.request("textDocument/completion", json!({
        "textDocument": {"uri": uri}, "position": position(&completion, at)
    }));
    assert!(response.error.is_none(), "{response:#?}");
    let items = response.result.unwrap();
    assert!(items.as_array().unwrap().iter().any(|item| item["label"] == "err.detail.name"), "{items:#?}");
    let root_at = completion.rfind("{{  }}").unwrap() + 3;
    let response = fixture.request("textDocument/completion", json!({
        "textDocument": {"uri": uri}, "position": position(&completion, root_at)
    }));
    assert!(response.error.is_none(), "{response:#?}");
    let roots = response.result.unwrap();
    let roots = roots.as_array().unwrap();
    assert!(roots.iter().any(|item| item["label"] == "err"), "{roots:#?}");
    assert!(!roots.iter().any(|item| matches!(item["label"].as_str(), Some("detail" | "code" | "i" | "title" | "env" | "ctx" | "fm" | "load_data" | "run" | "file_exists"))), "{roots:#?}");
    assert!(roots.iter().any(|item| item["label"] == "upper") && roots.iter().any(|item| item["label"] == "template_value"), "{roots:#?}");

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
    let workspace = LspWorkspace::new();
    write(&workspace.path().join(".git/HEAD"), "ref: refs/heads/main\n");
    write(&workspace.path().join(".git/config"), "[core]\nrepositoryformatversion = 0\nbare = false\n");
    std::fs::create_dir_all(workspace.path().join(".git/objects")).unwrap();
    std::fs::create_dir_all(workspace.path().join(".git/refs/heads")).unwrap();
    write(&workspace.path().join("schemas/user-event-template.trigger.yaml"), trigger);
    let text = format!("{template}\n{{{{ false ? load_data('missing.yaml') : err.detail.name }}}}\n");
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
    assert_eq!(failure["data"]["reason"], "effectful_call", "{failure:#?}");
    assert_eq!(failure["data"]["user_event"]["detail"]["reason"], "effectful_call", "{failure:#?}");
    assert_eq!(failure["data"]["subject"], "load_data", "{failure:#?}");
    assert!(!workspace.path().join("missing.yaml").exists());
    #[cfg(feature = "effects-instrumentation")]
    assert_eq!(effects_before, (darkmatter::effects::engine_build_count(), darkmatter::effects::network_attempt_count()));
    fixture.shutdown();
}

#[test]
fn template_missing_and_malformed_frontmatter_keep_passive_authoring_identity() {
    let template = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let trigger = include_str!("../../../schemas/user-event-template.trigger.yaml");
    let workspace = LspWorkspace::new();
    write(&workspace.path().join(".git/HEAD"), "ref: refs/heads/main\n");
    write(&workspace.path().join(".git/config"), "[core]\nrepositoryformatversion = 0\nbare = false\n");
    std::fs::create_dir_all(workspace.path().join(".git/objects")).unwrap();
    std::fs::create_dir_all(workspace.path().join(".git/refs/heads")).unwrap();
    write(&workspace.path().join("schemas/user-event-template.trigger.yaml"), trigger);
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

const RESUME: &str = include_str!("../../../user-events/lifecycle/not-allowed/resume/event.md");
const RESUME_PATH: &str = "user-events/lifecycle/not-allowed/resume/event.md";

/// A repository holding the template authoring trigger, with `text` written
/// and opened at `relative`.
fn open_template<'w>(workspace: &'w LspWorkspace, relative: &str, text: &str) -> (LspFixture<'w>, String) {
    write(&workspace.path().join(".git/HEAD"), "ref: refs/heads/main\n");
    write(&workspace.path().join(".git/config"), "[core]\nrepositoryformatversion = 0\nbare = false\n");
    std::fs::create_dir_all(workspace.path().join(".git/objects")).unwrap();
    std::fs::create_dir_all(workspace.path().join(".git/refs/heads")).unwrap();
    write(&workspace.path().join("schemas/user-event-template.trigger.yaml"), include_str!("../../../schemas/user-event-template.trigger.yaml"));
    let path = workspace.path().join(relative);
    write(&path, text);
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    let mut fixture = LspFixture::start(workspace);
    fixture.initialize(initialize(workspace.path()));
    fixture.notify("textDocument/didOpen", json!({"textDocument": {
        "uri": uri, "languageId": "markdown", "version": 1, "text": text
    }}));
    (fixture, uri)
}

/// The completion labels at `offset`.
fn labels(fixture: &mut LspFixture<'_>, uri: &str, text: &str, offset: usize) -> Vec<String> {
    let response = fixture.request("textDocument/completion", json!({
        "textDocument": {"uri": uri}, "position": position(text, offset)
    }));
    assert!(response.error.is_none(), "{response:#?}");
    let result = response.result.unwrap_or(Value::Null);
    let items = result.get("items").unwrap_or(&result).as_array().cloned().unwrap_or_default();
    items.iter().filter_map(|item| item["label"].as_str().map(str::to_string)).collect()
}

/// The offset just past the first `marker` after `after` in `text`.
fn past(text: &str, after: &str, marker: &str) -> usize {
    let from = text.find(after).unwrap_or_else(|| panic!("`{after}` in template"));
    from + text[from..].find(marker).unwrap_or_else(|| panic!("`{marker}` after `{after}`")) + marker.len()
}

#[test]
fn template_completion_offers_only_the_admitted_grammar() {
    let text = format!(concat!(
        "{}\n",
        "::map err.detail.changed\n",
        "M1 {{{{ i. }}}} {{{{ i }}}}\n",
        "::end-map\n",
        "O1 {{{{ err. }}}} {{{{ err.location. }}}} {{{{ i }}}}\n",
        "::cod\n",
        "::code {{{{ err.location }}}} con\n",
        "::block when=\"err.detail.ch\n",
        "::map err.detail.\n",
    ), RESUME);
    let workspace = LspWorkspace::new();
    let (mut fixture, uri) = open_template(&workspace, RESUME_PATH, &text);

    let item = labels(&mut fixture, &uri, &text, past(&text, "M1", "i."));
    for member in ["i.property", "i.before", "i.after"] {
        assert!(item.iter().any(|label| label == member), "{member}: {item:?}");
    }
    let roots = labels(&mut fixture, &uri, &text, past(&text, "M1", "{{ i"));
    assert!(roots.iter().any(|label| label == "i"), "`i` is bound inside the map: {roots:?}");
    let outside = labels(&mut fixture, &uri, &text, past(&text, "O1", "{{ i"));
    assert!(!outside.iter().any(|label| label == "i"), "`i` is unbound after the map: {outside:?}");

    let err = labels(&mut fixture, &uri, &text, past(&text, "O1", "err."));
    for member in ["err.code", "err.detail", "err.location", "err.related", "err.app"] {
        assert!(err.iter().any(|label| label == member), "{member}: {err:?}");
    }
    let location = labels(&mut fixture, &uri, &text, past(&text, "O1", "err.location."));
    assert!(location.iter().any(|label| label == "err.location.file"), "{location:?}");
    assert!(!location.iter().any(|label| label.ends_with(".line") || label.ends_with(".column")), "coordinates are never offered: {location:?}");

    let directives = labels(&mut fixture, &uri, &text, past(&text, "O1", "::cod"));
    assert_eq!(directives, ["::code"]);
    let options = labels(&mut fixture, &uri, &text, past(&text, "::code {{ err.location }} con", "con"));
    assert_eq!(options, ["context="]);
    let condition = labels(&mut fixture, &uri, &text, past(&text, "::block when=\"err.detail.ch", "ch"));
    assert_eq!(condition, ["err.detail.changed"]);
    let source = labels(&mut fixture, &uri, &text, past(&text, "::map err.detail.\n", "detail."));
    assert!(source.iter().any(|label| label == "err.detail.changed"), "{source:?}");
    assert!(!source.iter().any(|label| label == "err.detail.upper" || label == "upper"), "{source:?}");

    // `detail-usage` keys are the declared leaves; values are the consumers.
    let keys = labels(&mut fixture, &uri, &text, past(&text, "detail-usage:", "    c"));
    for leaf in ["certain", "changed[].property", "changed[].before", "changed[].after"] {
        assert!(keys.iter().any(|label| label == leaf), "{leaf}: {keys:?}");
    }
    let consumers = labels(&mut fixture, &uri, &text, past(&text, "detail-usage:", "reason: "));
    assert_eq!(consumers, ["lifecycle", "report"]);
    fixture.shutdown();
}

/// The data and range of the one template refusal `text` publishes.
fn refusal(text: &str) -> Value {
    let workspace = LspWorkspace::new();
    let (mut fixture, uri) = open_template(&workspace, RESUME_PATH, text);
    let found = diagnostics(&mut fixture, &uri);
    fixture.shutdown();
    let [only] = found.as_slice() else { panic!("{found:#?}") };
    let event = &only["data"]["user_event"];
    assert_eq!(only["code"], event["code"], "{only:#?}");
    assert_eq!(only["code"], only["data"]["classification"], "{only:#?}");
    assert_eq!(only["severity"], 1, "{only:#?}");
    assert_eq!(event["app"], "dmls", "{only:#?}");
    assert_eq!(event["detail"]["reason"], only["data"]["reason"], "the typed reason, never the prose: {only:#?}");
    assert_eq!(event["detail"]["name"], only["data"]["subject"], "{only:#?}");
    if only["code"].as_str().is_some_and(|code| code.starts_with("schema/")) {
        crate::common::assert_claimed("dmls.schema_documents", only);
    }
    if only["code"].as_str().is_some_and(|code| code.starts_with("directive/")) {
        crate::common::assert_claimed("dmls.template_directives", only);
    }
    only.clone()
}

/// Asserts `found` is `code` with `reason` and `subject`, ranged over `needle`
/// (its first occurrence after `after`).
fn assert_refusal(text: &str, found: &Value, code: &str, reason: &str, subject: &str, after: &str, needle: &str) {
    assert_eq!(found["code"], code, "{found:#?}");
    assert_eq!(found["data"]["reason"], reason, "{found:#?}");
    assert_eq!(found["data"]["subject"], subject, "{found:#?}");
    let end = past(text, after, needle);
    assert_eq!(found["range"], json!({"start": position(text, end - needle.len()), "end": position(text, end)}), "{found:#?}");
}

#[test]
fn template_refusals_publish_their_typed_reason_at_the_token() {
    let text = format!("{RESUME}\n::shell echo hi\n");
    assert_refusal(&text, &refusal(&text), "directive/not-allowed", "forbidden_directive", "::shell", "\n::shell", "::shell");

    let text = RESUME.replace("::code {{ err.location }}", "::code {{ err.location }} lines=3");
    assert_refusal(&text, &refusal(&text), "directive/invalid-option", "unknown_option", "lines", "::code", "lines");

    let text = format!("{RESUME}\nAt {{{{ err.location.line }}}}.\n");
    let found = refusal(&text);
    assert_eq!(found["code"], "expression/not-allowed", "{found:#?}");
    assert_eq!(found["data"]["reason"], "coordinate_read", "{found:#?}");
    assert_eq!(found["data"]["subject"], "err.location.line", "{found:#?}");
    assert_eq!(found["range"]["start"]["line"], text.lines().count() - 1, "{found:#?}");

    let declared = "{ property: string(required), before: string, after: string }[]";
    assert!(RESUME.contains(declared), "the shipped declaration this case extends");
    let positioned = RESUME.replace(declared, "{ property: string(required), before: string, after: string, file: string, line: number }[]");
    let text = format!("{positioned}\nAt {{{{ err.detail.changed[0].line }}}}.\n");
    let found = refusal(&text);
    assert_eq!(found["code"], "expression/not-allowed", "{found:#?}");
    assert_eq!(found["data"]["reason"], "coordinate_read", "{found:#?}");
    assert_eq!(found["data"]["subject"], "err.detail.changed[].line", "{found:#?}");
    assert_eq!(found["range"]["start"]["line"], text.lines().count() - 1, "{found:#?}");

    let text = format!("{RESUME}\n{{{{ my_host_function(err.code) }}}}\n");
    let found = refusal(&text);
    assert_eq!(found["code"], "expression/not-allowed", "{found:#?}");
    assert_eq!(found["data"]["reason"], "host_call", "{found:#?}");
    assert_eq!(found["data"]["subject"], "my_host_function", "{found:#?}");
    assert_eq!(found["range"]["start"]["line"], text.lines().count() - 1, "{found:#?}");

    let text = RESUME.replace("        certain: boolean", "        extra: string\n        certain: boolean");
    assert_refusal(&text, &refusal(&text), "schema/not-allowed", "unread_detail", "extra", "$schema:", "extra");

    let text = RESUME.replace("    reason: lifecycle\n", "    reason: lifecycle\n    nope: report\n");
    assert_refusal(&text, &refusal(&text), "schema/unknown", "unknown_usage_path", "nope", "detail-usage:", "nope");
}

/// A template's own `err` is the record it declares; its cause is whatever
/// record a guard proves, as in a handler.
#[test]
fn a_guarded_cause_is_typed_by_the_causes_own_code() {
    let template = include_str!("../../../user-events/lifecycle/failed/event.md");
    let guarded = "\n::block when=\"err.cause.code == 'shell/failed' && err.cause.detail.exit_code != null\"\n{{ err.cause.detail.exit_code }}\n::end-block\n\n::block when=\"err.cause.detail.stderr != null\"\n{{ err.cause.detail.stderr }}\n::end-block\n";
    let text = format!("{template}{guarded}");
    let workspace = LspWorkspace::new();
    let (mut fixture, uri) = open_template(&workspace, "user-events/lifecycle/failed/event.md", &text);
    let _ = diagnostics(&mut fixture, &uri);
    let mut hover = |needle: &str| {
        let response = fixture.request("textDocument/hover", json!({
            "textDocument": {"uri": uri}, "position": position(&text, text.rfind(needle).unwrap() + needle.len() - 1)
        }));
        assert!(response.error.is_none(), "{response:#?}");
        response.result.unwrap_or(Value::Null)["contents"]["value"].as_str().unwrap_or_default().to_string()
    };
    let typed = hover("err.cause.detail.exit_code");
    assert!(typed.contains("number(integer)"), "{typed}");
    let unguarded = hover("err.cause.detail.stderr");
    assert!(!unguarded.contains("string"), "no guard proves the code: {unguarded}");
    fixture.shutdown();
}
