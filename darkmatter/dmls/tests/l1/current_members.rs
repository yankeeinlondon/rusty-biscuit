//! The `current` members a registered host adds (`kind: namespace-schema`,
//! `namespace: current`, `extend: true`) reach the editor only for a document
//! that host identifies: completion, hover, the call diagnostic, and the
//! definition of an extension member all read the selected catalog. The same
//! Markdown unidentified, or under a host that adds nothing, has no such
//! member, and Darkmatter's own members are offered everywhere.

use serde_json::Value;

use crate::claudine_host::{ARTIFACT, TRIGGER, artifact_for, install, marked, namespaces};
use crate::common::{LspFixture, LspWorkspace};
use crate::host_fixtures::Bundle;
use crate::union_item_editor::{initialize_params, offset_of, open_text, request};

const CURRENT: &str = "\
kind: namespace-schema
namespace: current
extend: true
$schema:
    claudine_pid: \"number(integer; min(1); required) -> The Claudine process.\"
    agent_pid: \"number(integer; min(1)) | null -> The agent process, once started.\"
";

/// The Claudine-shaped host with `current` extended by [`CURRENT`] when
/// `extend`, its artifact bound to the catalog its namespace files form.
fn host(extend: bool) -> Bundle {
    let mut files = namespaces(&crate::claudine_host::namespace("seq"));
    if extend {
        files.push(("schemas/current.yaml".to_string(), CURRENT.to_string()));
    }
    let mut bundle = Bundle {
        host: "claudine".to_string(),
        version: "0.0.1".to_string(),
        files: Vec::new(),
        lifecycle: "schemas/globals.lifecycle.json".to_string(),
        members: Default::default(),
    }
    .with_file("schemas/claudine.yaml", TRIGGER);
    for (path, text) in &files {
        bundle = bundle.with_file(path, text);
    }
    bundle.with_member("schemas/globals.lifecycle.json", &artifact_for(ARTIFACT, &files))
}

fn session<'w>(workspace: &'w LspWorkspace, bundle: &Bundle) -> LspFixture<'w> {
    install(workspace.path(), bundle);
    let mut fixture = LspFixture::start(workspace);
    fixture.initialize(initialize_params(workspace.path()));
    fixture
}

fn labels(result: &Value) -> Vec<String> {
    let items = result.get("items").unwrap_or(result);
    items
        .as_array()
        .map(|items| items.iter().filter_map(|item| item["label"].as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

fn hover_text(result: &Value) -> String {
    result["contents"]["value"].as_str().unwrap_or_default().to_string()
}

const BODY: &str = "---\ntitle: pids\n---\n\n{{ current.cl }}\n\n{{ min(current.claudine_pid, 5) }} {{ current.agent_pid }}\n";

const MISUSE: &str = "---\ntitle: pids\n---\n\n{{ keys(current.claudine_pid) }}\n";

/// What the editor shows for [`BODY`] and [`MISUSE`] as `marked` or not:
/// the completion labels after `current.cl`, the hover on `claudine_pid`,
/// and the diagnostics of the misuse.
struct Views {
    completion: Vec<String>,
    hover: String,
    misuse: Vec<Value>,
}

fn views(fixture: &mut LspFixture<'_>, workspace: &LspWorkspace, identified: bool) -> Views {
    let shape = |text: &str| if identified { marked(text) } else { text.to_string() };
    let text = shape(BODY);
    let (document, _) = open_text(fixture, workspace, "pids.md", &text);
    let completion = labels(&request(fixture, "textDocument/completion", &document, offset_of(&text, "current.cl", true)));
    let hover = hover_text(&request(fixture, "textDocument/hover", &document, offset_of(&text, "claudine_pid,", false)));
    let (_, misuse) = open_text(fixture, workspace, "misuse.md", &shape(MISUSE));
    Views { completion, hover, misuse }
}

fn names_keys(diagnostics: &[Value]) -> bool {
    diagnostics.iter().any(|d| d["message"].as_str().is_some_and(|m| m.contains("keys")))
}

#[test]
fn an_identified_document_sees_the_hosts_current_members() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let workspace = LspWorkspace::new();
    let mut fixture = session(&workspace, &host(true));
    let seen = views(&mut fixture, &workspace, true);
    assert!(seen.completion.contains(&"current.claudine_pid".to_string()), "{:?}", seen.completion);
    assert!(
        seen.hover.contains("current.claudine_pid") && seen.hover.contains("The Claudine process."),
        "{}",
        seen.hover
    );
    assert!(names_keys(&seen.misuse), "the misuse is refused: {:?}", seen.misuse);

    // The same Markdown, identified by no host: no such member.
    let unseen = views(&mut fixture, &workspace, false);
    assert!(!unseen.completion.iter().any(|label| label.contains("claudine_pid")), "{:?}", unseen.completion);
    assert!(!unseen.hover.contains("The Claudine process."), "{}", unseen.hover);
    fixture.shutdown();
}

/// Identical Markdown under a host whose catalog adds nothing to `current`
/// offers only Darkmatter's own members.
#[test]
fn another_host_without_the_extension_adds_no_member() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let workspace = LspWorkspace::new();
    let mut fixture = session(&workspace, &host(false));
    let seen = views(&mut fixture, &workspace, true);
    assert!(!seen.completion.iter().any(|label| label.contains("claudine_pid")), "{:?}", seen.completion);
    assert!(!seen.hover.contains("The Claudine process."), "{}", seen.hover);
    let text = marked("---\ntitle: pids\n---\n\n{{ current.ti }}\n");
    let (document, _) = open_text(&mut fixture, &workspace, "base.md", &text);
    let base = labels(&request(&mut fixture, "textDocument/completion", &document, offset_of(&text, "current.ti", true)));
    assert!(base.contains(&"current.time".to_string()), "{base:?}");
    fixture.shutdown();
}

/// Go-to-definition of an extension member lands on its key in the
/// installed namespace file.
#[test]
fn an_extension_member_defines_at_its_installed_namespace_key() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let workspace = LspWorkspace::new();
    let mut fixture = session(&workspace, &host(true));
    let text = marked(BODY);
    let (document, _) = open_text(&mut fixture, &workspace, "pids.md", &text);
    let found = request(&mut fixture, "textDocument/definition", &document, offset_of(&text, "agent_pid", false) + 2);
    let location = found.as_array().and_then(|all| all.first()).cloned().unwrap_or(found);
    let uri = location["uri"].as_str().unwrap_or_default();
    assert!(uri.ends_with("/schemas/current.yaml"), "{location}");
    let line = location["range"]["start"]["line"].as_u64().unwrap();
    assert_eq!(CURRENT.lines().nth(line as usize).map(str::trim_start).map(|l| l.starts_with("agent_pid")), Some(true), "{location}");
    fixture.shutdown();
}

/// Go-to-definition of a Darkmatter member lands on its key in Darkmatter's
/// context partial when the workspace holds it, and goes nowhere otherwise.
#[test]
fn a_base_member_defines_in_the_context_partial_of_the_checkout() {
    const PARTIAL: &str = include_str!("../../../schemas/partials/context-variables.yaml");
    let workspace = LspWorkspace::new();
    let mut fixture = session(&workspace, &host(false));
    let text = "---\ntitle: day\n---\n\n{{ current.today }}\n";
    let (document, _) = open_text(&mut fixture, &workspace, "day.md", text);
    let at = offset_of(text, "today", false) + 1;
    let absent = request(&mut fixture, "textDocument/definition", &document, at);
    assert!(absent.is_null() || absent.as_array().is_some_and(Vec::is_empty), "{absent}");
    fixture.shutdown();

    let workspace = LspWorkspace::new();
    let partial = workspace.path().join("darkmatter/schemas/partials/context-variables.yaml");
    std::fs::create_dir_all(partial.parent().unwrap()).unwrap();
    std::fs::write(&partial, PARTIAL).unwrap();
    let mut fixture = session(&workspace, &host(false));
    let (document, _) = open_text(&mut fixture, &workspace, "day.md", text);
    let found = request(&mut fixture, "textDocument/definition", &document, at);
    let location = found.as_array().and_then(|all| all.first()).cloned().unwrap_or(found);
    assert!(location["uri"].as_str().unwrap_or_default().ends_with("partials/context-variables.yaml"), "{location}");
    let line = location["range"]["start"]["line"].as_u64().unwrap() as usize;
    assert_eq!(PARTIAL.lines().nth(line).map(str::trim_start).map(|l| l.starts_with("today:")), Some(true), "{location}");
    fixture.shutdown();
}

/// Frontmatter and lifecycle expressions read the same selected catalog as
/// the body: a misuse is refused in each.
#[test]
fn frontmatter_and_lifecycle_sites_check_the_selected_members() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let text = "---\ntitle: \"{{ keys(current.claudine_pid) }}\"\non:\n    start:\n        - set:\n            agent: \"{{ first(current.agent_pid || 1) }}\"\n---\n\nBody\n";
    let workspace = LspWorkspace::new();
    let mut fixture = session(&workspace, &host(true));
    let (_, identified) = open_text(&mut fixture, &workspace, "fm.md", &marked(text));
    let lines: Vec<u64> = identified
        .iter()
        .filter(|d| d["message"].as_str().is_some_and(|m| m.contains("keys") || m.contains("first")))
        .filter_map(|d| d["range"]["start"]["line"].as_u64())
        .collect();
    assert!(lines.contains(&2) && lines.contains(&6), "{identified:?}");
    fixture.shutdown();
}
