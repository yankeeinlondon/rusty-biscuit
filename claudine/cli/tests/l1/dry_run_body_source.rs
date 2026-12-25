//! Body steps preview the document they compose in a live sequence.

use std::fs;
use std::process::Output;

use serde_json::Value;

use crate::common::CliProcessFixture;

const ROOT_BODY: &str = "Invocation prompt.";
const LIST_BODY: &str = "List document body.";
const LIST: &str = "sequence: [{name: body}]\n";
const WHOLE: &str = "sequence: ./list.md\n";
const MISSING: &str = "transclude/missing-file";
const NO_EXECUTABLE: &str = "sequence/missing";
const SCHEMA: &str = "parameters/invalid-value";

fn document(fields: &str, body: &str) -> String {
    format!("---\nagent: goose\n{fields}---\n{body}\n")
}

fn list(body: &str) -> String {
    format!("---\nkind: sequence\n{LIST}---\n{body}\n")
}

fn staged(name: &str, root: &str, files: &[(&str, String)]) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    fixture.install_fake_provider("goose");
    fixture.install_fake_provider("opencode");
    let path = if root.starts_with("---") { "seq.md" } else { "seq.yaml" };
    fs::write(fixture.cwd().join(path), root).unwrap();
    for (path, content) in files {
        fs::write(fixture.cwd().join(path), content).unwrap();
    }
    fixture
}

fn run(fixture: &CliProcessFixture, args: &[&str]) -> Output {
    let path = if fixture.cwd().join("seq.yaml").is_file() { "seq.yaml" } else { "seq.md" };
    fixture.command()
        .env("FAKE_DIR", fixture.cwd().join("launches"))
        .args(["sequence", path])
        .args(args)
        .output().unwrap()
}

fn preview(fixture: &CliProcessFixture, args: &[&str], exit: i32) -> Output {
    let mut flags = vec!["--dry-run"];
    flags.extend_from_slice(args);
    let output = run(fixture, &flags);
    assert_eq!(output.status.code(), Some(exit), "{output:?}");
    assert!(!fixture.cwd().join("launches").exists(), "{output:?}");
    output
}

fn report(fixture: &CliProcessFixture, exit: i32) -> Value {
    let output = preview(fixture, &["--json"], exit);
    serde_json::from_slice(&output.stdout).unwrap()
}

fn errors(report: &Value) -> Vec<&Value> {
    report["diagnostics"].as_array().unwrap().iter().filter(|row| row["severity"] == "error").collect()
}

fn file(row: &Value) -> &str {
    row["location"]["file"].as_str().unwrap().rsplit(['/', '\\']).next().unwrap()
}

fn assert_prompt(fixture: &CliProcessFixture, args: &[&str], expected: &str) {
    let dry = preview(fixture, args, 0);
    assert_eq!(String::from_utf8_lossy(&dry.stdout).trim(), expected, "{dry:?}");
    assert_launched_prompt(fixture, args, expected);
}

fn assert_launched_prompt(fixture: &CliProcessFixture, args: &[&str], expected: &str) {
    let mut flags = vec!["--silent"];
    flags.extend_from_slice(args);
    let live = run(fixture, &flags);
    assert_eq!(live.status.code(), Some(0), "{live:?}");
    let prompt = fs::read_to_string(fixture.cwd().join("launches/launch-1.txt")).unwrap();
    assert_eq!(prompt.trim(), expected);
    assert!(!fixture.cwd().join("launches/launch-2.txt").exists());
}

fn assert_live_refusal(fixture: &CliProcessFixture) {
    let live = run(fixture, &["--silent"]);
    assert_eq!(live.status.code(), Some(1), "{live:?}");
    assert!(!fixture.cwd().join("launches").exists(), "{live:?}");
}

macro_rules! list_sources {
    ($($name:ident: $source:literal, $file:literal, $content:expr;)*) => {$(
        #[test]
        fn $name() {
            let root = document(&format!("sequence: {}\n", $source), ROOT_BODY);
            let fixture = staged(stringify!($name), &root, &[($file, $content)]);
            assert_prompt(&fixture, &[], ROOT_BODY);
        }
    )*};
}

list_sources! {
    whole_markdown_empty: "./list.md", "list.md", list("");
    whole_markdown_body: "./list.md", "list.md", list(LIST_BODY);
    whole_markdown_unreadable_body: "./list.md", "list.md", list("::file ./absent.md");
    whole_yaml: "./list.yaml", "list.yaml", format!("kind: sequence\n{LIST}");
    whole_json: "./list.json", "list.json", r#"{"kind":"sequence","sequence":[{"name":"body"}]}"#.into();
    whole_json5: "./list.json5", "list.json5", "{kind: 'sequence', sequence: [{name: 'body'},],}".into();
    raw_yaml: "./list.yaml", "list.yaml", "- {name: body}\n".into();
    offset_yaml: "'./list.yaml -> rows'", "list.yaml", "rows: [{name: body}]\n".into();
}

#[test]
fn inline_list_uses_the_invocation_body() {
    let fixture = staged("inline-body-source", &document(LIST, ROOT_BODY), &[]);
    assert_prompt(&fixture, &[], ROOT_BODY);
}

#[test]
fn whole_list_uses_invocations_provider_model_environment_and_input() {
    let root = document(
        &format!("{WHOLE}model: root-model\n$schema: {{ topic: 'string(required)' }}\n"),
        "{{ env.AGENT }} / {{ env.MODEL }} / {{ topic }}",
    );
    let list = format!("---\nkind: sequence\nagent: opencode\n{LIST}---\n{LIST_BODY}");
    let fixture = staged("whole-list-launch-values", &root, &[("list.md", list)]);
    assert_prompt(&fixture, &["topic=caller"], "goose / root-model / caller");
}

#[test]
fn whole_list_cannot_supply_the_invocations_provider() {
    let root = document(WHOLE, ROOT_BODY).replace("agent: goose", "agent: opencode");
    let source = format!("---\nkind: sequence\nagent: goose\n{LIST}---\n{LIST_BODY}");
    let fixture = staged("whole-list-root-model-refusal", &root, &[("list.md", source)]);
    let report = report(&fixture, 2);
    let errors = errors(&report);
    assert_eq!(errors.len(), 1, "{report:#}");
    assert_eq!(errors[0]["code"], "agent/missing", "{report:#}");
    assert_live_refusal(&fixture);
}

#[test]
fn whole_list_keeps_the_invocations_inline_prompt() {
    let root = document(&format!("{WHOLE}prompt: Inline invocation prompt.\n"), "");
    let fixture = staged("whole-list-inline-mode", &root, &[("list.md", list(LIST_BODY))]);
    let dry = preview(&fixture, &[], 0);
    let preview = String::from_utf8_lossy(&dry.stdout);
    assert!(preview.contains("Inline invocation prompt.") && !preview.contains(LIST_BODY), "{dry:?}");
    assert!(String::from_utf8_lossy(&dry.stderr).contains("composes the `prompt` of seq.md"), "{dry:?}");
    let live = run(&fixture, &["--silent"]);
    // Fake Goose records the prompt but does not perform inline write-back.
    assert_eq!(live.status.code(), Some(1), "{live:?}");
    let prompt = fs::read_to_string(fixture.cwd().join("launches/launch-1.txt")).unwrap();
    assert!(prompt.contains("Inline invocation prompt."), "{prompt}");
    assert!(!prompt.contains(LIST_BODY), "{prompt}");
}

#[test]
fn whole_list_preserves_its_schema_verdict_while_previewing_the_root() {
    let list = format!("---\nkind: sequence\nmode: true\n{LIST}---\n{LIST_BODY}");
    let fixture = staged("whole-list-own-schema", &document(WHOLE, ROOT_BODY), &[("list.md", list)]);
    let dry = preview(&fixture, &[], 2);
    assert_eq!(String::from_utf8_lossy(&dry.stdout).trim(), ROOT_BODY, "{dry:?}");
    let report = report(&fixture, 2);
    let errors = errors(&report);
    assert_eq!(errors.len(), 1, "{report:#}");
    assert_eq!(errors[0]["code"], SCHEMA, "{report:#}");
    assert_eq!(file(errors[0]), "list.md", "{report:#}");
    assert_eq!(errors[0]["location"]["line"], 3, "{report:#}");
    assert_live_refusal(&fixture);
}

#[test]
fn a_whole_lists_failure_does_not_replace_the_invocations_schema_blocker() {
    let root = document(&format!("{WHOLE}mode: true\n"), ROOT_BODY);
    let list = format!("---\nkind: sequence\nmode: true\n{LIST}---\n{LIST_BODY}");
    let fixture = staged("whole-list-and-root-schema", &root, &[("list.md", list)]);
    let report = report(&fixture, 2);
    let errors = errors(&report);
    assert_eq!(errors.len(), 2, "{report:#}");
    assert!(errors.iter().all(|row| row["code"] == SCHEMA), "{report:#}");
    assert_eq!(errors.iter().map(|row| file(row)).collect::<Vec<_>>(), ["seq.md", "list.md"], "{report:#}");
    let preview = report["diagnostics"].as_array().unwrap().iter().find(|row| {
        row["code"] == "dm.check.not_checked"
            && row["message"].as_str().is_some_and(|message| message.starts_with("not checked: preview"))
    }).unwrap();
    assert_eq!(std::path::Path::new(preview["related"][0]["source"]["file"].as_str().unwrap()).file_name().unwrap().to_str().unwrap(), "seq.md", "{report:#}");
    assert_live_refusal(&fixture);
}

#[test]
fn whole_list_cannot_hide_a_missing_invocation_reference() {
    let fixture = staged(
        "whole-list-root-reference", &document(WHOLE, "::file ./absent.md"), &[("list.md", list(LIST_BODY))],
    );
    let report = report(&fixture, 2);
    let errors = errors(&report);
    assert_eq!(errors.len(), 1, "{report:#}");
    assert_eq!(errors[0]["code"], MISSING, "{report:#}");
    assert_eq!(file(errors[0]), "seq.md", "{report:#}");
    assert_eq!(errors[0]["location"]["line"], 5, "{report:#}");
    assert_eq!(errors[0]["trail"][0]["label"], "body", "{report:#}");
    assert_live_refusal(&fixture);
}

#[test]
fn whole_list_cannot_supply_an_empty_invocation_prompt() {
    let rows = format!("---\nkind: sequence\nsequence:\n  - name: body\n---\n{LIST_BODY}");
    let fixture = staged("whole-list-root-empty", &document(WHOLE, ""), &[("list.md", rows)]);
    let report = report(&fixture, 2);
    let errors = errors(&report);
    assert_eq!(errors.len(), 1, "{report:#}");
    assert_eq!(errors[0]["code"], NO_EXECUTABLE, "{report:#}");
    assert_eq!(file(errors[0]), "list.md", "{report:#}");
    assert_eq!(errors[0]["location"]["line"], 4, "{report:#}");
    assert!(errors[0]["message"].as_str().unwrap().contains("seq.md"), "{report:#}");
    assert_live_refusal(&fixture);
}

#[test]
fn nested_list_uses_its_own_body() {
    let root = "kind: sequence\nagent: goose\nsequence: [{name: nested, sequence: ./list.md}]\n";
    let fixture = staged("nested-body-source", root, &[("list.md", list(LIST_BODY))]);
    assert_prompt(&fixture, &[], LIST_BODY);
}

#[test]
fn whole_list_body_and_explicit_steps_reuse_the_same_root_reference_finding() {
    let rows = "kind: sequence\n# Executable list\nsequence: [{name: body}, {name: explicit, prompt: ./prompt.md}]\n";
    let fixture = staged(
        "whole-list-mixed-probes", &document("sequence: ./list.yaml\n", "::file ./absent.md"),
        &[("list.yaml", rows.into()), ("prompt.md", "Explicit prompt.".into())],
    );
    let report = report(&fixture, 2);
    let errors = errors(&report);
    assert_eq!(errors.len(), 1, "{report:#}");
    assert_eq!(errors[0]["code"], MISSING, "{report:#}");
    assert_eq!(file(errors[0]), "seq.md", "{report:#}");
    assert_live_refusal(&fixture);
}

#[test]
fn whole_list_keeps_the_explicit_steps_position_specific_probe() {
    let rows = "kind: sequence\n# Executable list\nsequence:\n  - name: body\n  - name: explicit\n    prompt: ./prompt.md\n";
    let fixture = staged(
        "whole-list-position-probes", &document("sequence: ./list.yaml\n", "{{ seq.index == 1 ? 'Body prompt.' : 10 / 0 }}"),
        &[("list.yaml", rows.into()), ("prompt.md", "Explicit prompt.".into())],
    );
    let report = report(&fixture, 2);
    let errors = errors(&report);
    assert_eq!(errors.len(), 1, "{report:#}");
    assert_eq!(errors[0]["code"], "expression/arguments/invalid-value", "{report:#}");
    assert_eq!(file(errors[0]), "seq.md", "{report:#}");
    let related = &errors[0]["related"][0];
    assert!(related["note"].as_str().unwrap().contains("`explicit`"), "{report:#}");
    assert_eq!(related["line"], 5, "{report:#}");
    assert_live_refusal(&fixture);
}

fn whole_yaml_list_with_invocation_section() -> CliProcessFixture {
    let root = document("sequence: ./list.yaml\nprologue: ./included.md\n", "");
    staged("whole-yaml-root-section", &root, &[
        ("list.yaml", format!("kind: sequence\n{LIST}")),
        ("included.md", ROOT_BODY.into()),
    ])
}

#[test]
fn whole_yaml_list_previews_the_invocation_section() {
    let fixture = whole_yaml_list_with_invocation_section();
    let dry = preview(&fixture, &[], 0);
    assert_eq!(String::from_utf8_lossy(&dry.stdout).trim(), ROOT_BODY, "{dry:?}");
}

#[test]
fn whole_yaml_list_launches_the_invocation_section() {
    let fixture = whole_yaml_list_with_invocation_section();
    assert_launched_prompt(&fixture, &[], ROOT_BODY);
}

#[test]
fn whole_list_keeps_the_invocation_timeout_verdict() {
    let root = document(&format!("{WHOLE}step_timeout_warn: banana\n"), ROOT_BODY);
    let fixture = staged("whole-list-root-timeout", &root, &[("list.md", list(LIST_BODY))]);
    let report = report(&fixture, 2);
    let errors = errors(&report);
    assert_eq!(errors.len(), 1, "{report:#}");
    assert_eq!(errors[0]["code"], "parameters/invalid-value", "{report:#}");
    assert_eq!(file(errors[0]), "seq.md", "{report:#}");
    assert_eq!(errors[0]["location"]["line"], 4, "{report:#}");
    assert_live_refusal(&fixture);
}

/// A body step takes no `with:`: the row is refused where the list wrote it,
/// never read as an overlay of the document it composes.
fn assert_body_with_refused(fixture: &CliProcessFixture) {
    let report = report(fixture, 2);
    let errors = errors(&report);
    assert_eq!(errors.len(), 1, "{report:#}");
    assert_eq!(errors[0]["code"], "sequence/not-allowed", "{report:#}");
    assert_eq!(file(errors[0]), "list.md", "{report:#}");
    assert_live_refusal(fixture);
}

#[test]
fn whole_list_body_with_is_refused() {
    let rows = "---\nkind: sequence\nsequence: [{name: body, with: {topic: Overlay}}]\n---\n";
    let root = document(&format!("{WHOLE}topic: Invocation\n"), "{{ topic }}");
    let fixture = staged("whole-list-body-with", &root, &[("list.md", rows.into())]);
    assert_body_with_refused(&fixture);
}

#[test]
fn nested_list_body_falls_back_to_the_enclosing_agent() {
    let root = "kind: sequence\nagent: goose\nsequence: [{name: nested, sequence: ./list.md}]\n";
    let fixture = staged("nested-body-agent-fallback", root, &[("list.md", list("{{ env.AGENT }}"))]);
    assert_prompt(&fixture, &[], "goose");
}

#[test]
fn nested_list_body_preserves_its_empty_agent_refusal() {
    let root = "kind: sequence\ndefault-values: {agent: goose}\nsequence: [{name: nested, sequence: ./list.md}]\n";
    let nested = format!("---\nkind: sequence\nagent: []\n{LIST}---\n{LIST_BODY}");
    let fixture = staged("nested-body-empty-agent", root, &[("list.md", nested)]);
    let report = report(&fixture, 2);
    let errors = errors(&report);
    assert_eq!(errors.len(), 1, "{report:#}");
    assert_eq!(file(errors[0]), "list.md", "{report:#}");
    assert_eq!(errors[0]["location"]["line"], 3, "{report:#}");
    assert_eq!(errors[0]["code"], "parameters/invalid-value", "{report:#}");
    assert_eq!(errors[0]["detail"]["reason"], "empty_agent_list", "{report:#}");
    assert!(errors[0]["message"].as_str().unwrap().contains("`agent` list needs at least one entry"), "{report:#}");
    let live = run(&fixture, &["--silent"]);
    assert_eq!(live.status.code(), Some(1), "{live:?}");
    assert!(String::from_utf8_lossy(&live.stderr).contains("needs at least one entry"), "{live:?}");
    assert!(!fixture.cwd().join("launches").exists(), "{live:?}");
}

#[test]
fn nested_list_body_with_is_refused() {
    let root = "kind: sequence\nagent: goose\nsequence: [{name: nested, sequence: ./list.md}]\n";
    let list = "---\nkind: sequence\nagent: goose\ntopic: Enclosing\nsequence: [{name: body, with: {topic: Overlay}}]\n---\n{{ topic }}";
    let fixture = staged("nested-body-with", root, &[("list.md", list.into())]);
    assert_body_with_refused(&fixture);
}

#[test]
fn all_invalid_body_positions_keep_the_invocations_reference_check() {
    let fixture = staged(
        "invalid-body-positions", &document("sequence: [null]\n", "::file ./absent.md"), &[],
    );
    let report = report(&fixture, 2);
    let errors = errors(&report);
    assert_eq!(errors.len(), 2, "{report:#}");
    let row = errors.iter().find(|row| row["code"] == MISSING).unwrap();
    assert_eq!(file(row), "seq.md", "{report:#}");
    assert_live_refusal(&fixture);
}
