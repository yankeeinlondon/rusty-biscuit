//! The `current` members a registered host adds (`kind: namespace-schema`,
//! `namespace: current`, `extend: true`) reach the editor only for a document
//! that host identifies: completion, hover, the call diagnostic, and the
//! definition of an extension member all read the selected catalog. The same
//! Markdown unidentified, or under a host that adds nothing, has no such
//! member, and Darkmatter's own members are offered everywhere. `ctx` never
//! gains a host's `current` member.

use serde_json::Value;

use crate::claudine_host::{ARTIFACT, TRIGGER, artifact_for, install, marked, namespaces};
use crate::common::{LspFixture, LspWorkspace};
use crate::host_fixtures::Bundle;
use crate::union_item_editor::{initialize_params, offset_of, open_text, request};

pub(crate) const CURRENT: &str = "\
kind: namespace-schema
namespace: current
extend: true
$schema:
    claudine_pid: \"number(integer; min(1); required) -> The Claudine process.\"
    agent_pid: \"number(integer; min(1)) | null -> The agent process, once started.\"
";

/// [`CURRENT`] with its members written as one flow mapping.
const CURRENT_INLINE: &str = "\
kind: namespace-schema
namespace: current
extend: true
$schema: { claudine_pid: \"number(integer; min(1); required) -> The Claudine process.\", \"agent_pid\": \"number(integer; min(1)) | null -> The agent process, once started.\" }
";

/// The Claudine-shaped host with `current` extended by [`CURRENT`] when
/// `extend`, its artifact bound to the catalog its namespace files form.
pub(crate) fn host(extend: bool) -> Bundle {
    host_extended_by(extend.then_some(CURRENT))
}

/// The Claudine-shaped host with `current` extended by `current`, if any.
pub(crate) fn host_extended_by(current: Option<&str>) -> Bundle {
    let mut files = namespaces(&crate::claudine_host::namespace("seq"));
    if let Some(current) = current {
        files.push(("schemas/current.yaml".to_string(), current.to_string()));
    }
    let mut bundle = Bundle {
        format_version: 3,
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

pub(crate) fn session<'w>(workspace: &'w LspWorkspace, bundle: &Bundle) -> LspFixture<'w> {
    install(workspace.path(), bundle);
    let mut fixture = LspFixture::start(workspace);
    fixture.initialize(initialize_params(workspace.path()));
    fixture
}

pub(crate) fn labels(result: &Value) -> Vec<String> {
    let items = result.get("items").unwrap_or(result);
    items
        .as_array()
        .map(|items| items.iter().filter_map(|item| item["label"].as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

pub(crate) fn hover_text(result: &Value) -> String {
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

    // The host extends `current` only: `ctx` offers and describes no PID.
    let text = marked("---\ntitle: pids\n---\n\n{{ ctx.c }}\n\n{{ ctx.claudine_pid }} {{ ctx.agent_pid }}\n");
    let (document, _) = open_text(&mut fixture, &workspace, "ctx-pids.md", &text);
    let offered = labels(&request(&mut fixture, "textDocument/completion", &document, offset_of(&text, "ctx.c", true)));
    assert!(offered.contains(&"ctx.cwd".to_string()), "{offered:?}");
    assert!(!offered.iter().any(|label| label.contains("_pid")), "{offered:?}");
    for (member, description) in [("claudine_pid }}", "The Claudine process."), ("agent_pid }}", "The agent process")] {
        let shown = hover_text(&request(&mut fixture, "textDocument/hover", &document, offset_of(&text, member, false)));
        assert!(!shown.contains(description) && !shown.contains("Darkmatter-owned"), "{member}: {shown}");
    }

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

/// The one definition a request found, as `(file name, line, start
/// character, end character)`, 0-based; `None` for no definition.
pub(crate) fn defined_at(found: &Value) -> Option<(String, u64, u64, u64)> {
    let location = found.as_array().map_or(Some(found), |all| all.first())?;
    let uri = location["uri"].as_str()?;
    let range = &location["range"];
    Some((
        uri.rsplit('/').next()?.to_string(),
        range["start"]["line"].as_u64()?,
        range["start"]["character"].as_u64()?,
        range["end"]["character"].as_u64()?,
    ))
}

/// The 0-based `(line, character)` of member `key`'s key in `text`.
pub(crate) fn key_in(text: &str, key: &str) -> (u64, u64) {
    text.lines()
        .enumerate()
        .find_map(|(line, content)| {
            let at = content.find(&format!("{key}:")).or_else(|| content.find(&format!("\"{key}\":")))?;
            Some((line as u64, at as u64))
        })
        .unwrap_or_else(|| panic!("`{key}` in {text}"))
}

/// Go-to-definition of an extension member lands on its key in the
/// installed namespace file, block or inline: the flow mapping's keys, a
/// quoted one included, never their values.
#[test]
fn an_extension_member_defines_at_its_installed_namespace_key() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    for (current, claudine_at, agent_at) in [(CURRENT, (4, 4), (5, 4)), (CURRENT_INLINE, (3, 11), key_in(CURRENT_INLINE, "agent_pid"))] {
        assert_eq!(key_in(current, "claudine_pid"), claudine_at);
        let workspace = LspWorkspace::new();
        let mut fixture = session(&workspace, &host_extended_by(Some(current)));
        let text = marked(BODY);
        let (document, _) = open_text(&mut fixture, &workspace, "pids.md", &text);
        for (needle, (line, character), len) in [("claudine_pid,", claudine_at, 12), ("agent_pid", agent_at, 9)] {
            let found = request(&mut fixture, "textDocument/definition", &document, offset_of(&text, needle, false) + 2);
            assert_eq!(defined_at(&found), Some(("current.yaml".to_string(), line, character, character + len)), "{current}: {found}");
        }
        fixture.shutdown();
    }
}

/// The frontmatter sites the editor reads as expressions (a title
/// interpolation, a lifecycle `when` guard, an `info` interpolation) define
/// a PID read and a host-global member read where the body does.
const FRONTMATTER_READS: &str = concat!(
    "---\n",
    "title: \"Run {{ current.claudine_pid }}\"\n",
    "start:\n",
    "  - when: current.agent_pid != null\n",
    "    then:\n",
    "      - info: \"agent {{ current.agent_pid }} at {{ seq.index }}\"\n",
    "---\n\n",
    "Body {{ seq.index }}\n",
);

/// The definitions of [`FRONTMATTER_READS`]'s reads, in order: the title's
/// `claudine_pid`, the guard's and the `info`'s `agent_pid`, and the `info`'s
/// and body's `seq.index`.
fn frontmatter_definitions(fixture: &mut LspFixture<'_>, workspace: &LspWorkspace, text: &str) -> Vec<Option<(String, u64, u64, u64)>> {
    let (document, _) = open_text(fixture, workspace, "fm.md", text);
    let mut at = |offset: usize| defined_at(&request(fixture, "textDocument/definition", &document, offset));
    vec![
        at(offset_of(text, "claudine_pid }}", false) + 3),
        at(offset_of(text, "agent_pid != null", false) + 3),
        at(offset_of(text, "agent_pid }}", false) + 3),
        at(offset_of(text, "index }}\"", false) + 2),
        at(offset_of(text, "Body {{ seq.index", true) - 2),
    ]
}

#[test]
fn frontmatter_expression_reads_define_where_body_reads_do() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let seq = crate::claudine_host::namespace("seq");
    let (index_line, index_character) = key_in(&seq, "index");
    let index = Some(("seq.yaml".to_string(), index_line, index_character, index_character + 5));
    for current in [CURRENT, CURRENT_INLINE] {
        let workspace = LspWorkspace::new();
        let mut fixture = session(&workspace, &host_extended_by(Some(current)));
        let found = frontmatter_definitions(&mut fixture, &workspace, &marked(FRONTMATTER_READS));
        let pid = |key: &str, len: u64| {
            let (line, character) = key_in(current, key);
            Some(("current.yaml".to_string(), line, character, character + len))
        };
        assert_eq!(
            found,
            [pid("claudine_pid", 12), pid("agent_pid", 9), pid("agent_pid", 9), index.clone(), index.clone()],
            "{current}"
        );
        fixture.shutdown();
    }
}

/// A host that adds no PID members, and a document no host identifies, get
/// no Claudine definition target from the same reads.
#[test]
fn other_hosts_gain_no_claudine_definition_targets() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let seq = crate::claudine_host::namespace("seq");
    let (index_line, index_character) = key_in(&seq, "index");
    let index = Some(("seq.yaml".to_string(), index_line, index_character, index_character + 5));
    let workspace = LspWorkspace::new();
    let mut fixture = session(&workspace, &host(false));
    let found = frontmatter_definitions(&mut fixture, &workspace, &marked(FRONTMATTER_READS));
    assert_eq!(found, [None, None, None, index.clone(), index], "only the host's own global defines");
    let unidentified = frontmatter_definitions(&mut fixture, &workspace, FRONTMATTER_READS);
    assert!(unidentified.iter().all(Option::is_none), "{unidentified:?}");
    fixture.shutdown();
}

/// Go-to-definition of a Darkmatter member lands on its key in Darkmatter's
/// context partial when the workspace holds it, and goes nowhere otherwise.
#[test]
fn a_base_member_defines_in_the_context_partial_of_the_checkout() {
    const PARTIAL: &str = include_str!("../../../registration/partials/context-variables.yaml");
    let workspace = LspWorkspace::new();
    let mut fixture = session(&workspace, &host(false));
    let text = "---\ntitle: day\n---\n\n{{ current.today }}\n";
    let (document, _) = open_text(&mut fixture, &workspace, "day.md", text);
    let at = offset_of(text, "today", false) + 1;
    let absent = request(&mut fixture, "textDocument/definition", &document, at);
    assert!(absent.is_null() || absent.as_array().is_some_and(Vec::is_empty), "{absent}");
    fixture.shutdown();

    let workspace = LspWorkspace::new();
    let partial = workspace.path().join("darkmatter/registration/partials/context-variables.yaml");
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

/// A member or bracket step on bare `current` reads the key listing's `null`
/// placeholder, not the live member, so the numeric call on it is refused
/// where the dotted read, parenthesized or not, is accepted.
#[test]
fn a_placeholder_selector_is_refused_where_the_dotted_read_is_not() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let text = "---\ntitle: pids\n---\n\n\
        {{ min(current.claudine_pid, 5) }}\n\n\
        {{ min((current.claudine_pid), 5) }}\n\n\
        {{ min(current['claudine_pid'], 5) }}\n\n\
        {{ min((current).claudine_pid, 5) }}\n";
    let workspace = LspWorkspace::new();
    let mut fixture = session(&workspace, &host(true));
    let (_, diagnostics) = open_text(&mut fixture, &workspace, "placeholder.md", &marked(text));
    let marked_text = marked(text);
    let line_of = |needle: &str| marked_text.lines().position(|line| line.contains(needle)).unwrap() as u64;
    let refused: Vec<u64> = diagnostics
        .iter()
        .filter(|d| d["message"].as_str().is_some_and(|m| m.contains("min")))
        .filter_map(|d| d["range"]["start"]["line"].as_u64())
        .collect();
    assert!(refused.contains(&line_of("current['claudine_pid']")), "{diagnostics:?}");
    assert!(refused.contains(&line_of("(current).claudine_pid")), "{diagnostics:?}");
    assert!(!refused.contains(&line_of("min(current.claudine_pid")), "{diagnostics:?}");
    assert!(!refused.contains(&line_of("(current.claudine_pid)")), "{diagnostics:?}");
    fixture.shutdown();
}

/// The library's committed test host catalog and its facts companion:
/// `project_label(name: string)` registers `reject_sources(name, [number])`,
/// so a number is a type error before any conversion. A function signature
/// refuses `string(no-coerce)`, so this registration fact is how a host
/// declares a text-only parameter.
const PROJECT_CATALOG: &str = include_str!("../../../lib/tests/fixtures/host_functions/project.yaml");
const PROJECT_FACTS: &str = include_str!("../../../lib/tests/fixtures/host_functions/project.facts.json");

/// The text-only control in the body and the frontmatter: the PID reads are
/// refused, the text literal and the numeric uses are not.
const TEXT_ONLY: &str = "---\n\
    title: \"{{ project_label(current.claudine_pid) }}\"\n\
    ---\n\n\
    {{ project_label('pids') }}\n\n\
    {{ project_label(current.claudine_pid) }}\n\n\
    {{ project_label(current.agent_pid || 0) }}\n\n\
    {{ min(current.agent_pid || 0, 5) }} {{ min(current.claudine_pid, 5) }}\n\n\
    {{ project_label(42) }}\n";

/// The 0-based lines of [`TEXT_ONLY`] (marked) with an incompatible call
/// under `bundle` with the project catalog added, and the line starting
/// with a needle.
fn text_only_refusals(bundle: &Bundle) -> (Vec<u64>, impl Fn(&str) -> u64 + use<>) {
    let bundle = bundle
        .clone()
        .with_file("schemas/project.yaml", PROJECT_CATALOG)
        .with_member("schemas/project.facts.json", PROJECT_FACTS);
    let workspace = LspWorkspace::new();
    let mut fixture = session(&workspace, &bundle);
    let text = marked(TEXT_ONLY);
    let (_, diagnostics) = open_text(&mut fixture, &workspace, "text-only.md", &text);
    fixture.shutdown();
    let mut lines: Vec<u64> = diagnostics
        .iter()
        .filter(|d| crate::common::matches_event_code(d, "dm.expression.incompatible_call"))
        .filter_map(|d| d["range"]["start"]["line"].as_u64())
        .collect();
    lines.sort();
    lines.dedup();
    (lines, move |needle: &str| text.lines().position(|line| line.starts_with(needle)).unwrap() as u64)
}

/// A text-only host parameter refuses either PID in the body and the
/// frontmatter, as the shared call check does, and accepts a text literal,
/// while the numeric uses of both PIDs pass.
#[test]
fn a_text_only_parameter_refuses_either_pid_in_body_and_frontmatter() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let (refused, line_of) = text_only_refusals(&host(true));
    let expected: Vec<u64> = [
        "title:",
        "{{ project_label(current.claudine_pid)",
        "{{ project_label(current.agent_pid || 0)",
        "{{ project_label(42)",
    ]
    .iter()
    .map(|needle| line_of(needle))
    .collect();
    assert_eq!(refused, expected, "only the numeric arguments to the text-only parameter are refused");
}

/// Under a host without the extension the same Markdown reads an unknown
/// member, never a type mismatch: only the literal number is refused.
#[test]
fn a_text_only_parameter_without_the_extension_reads_an_unknown_member() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let (refused, line_of) = text_only_refusals(&host(false));
    assert_eq!(refused, [line_of("{{ project_label(42)")]);
}
