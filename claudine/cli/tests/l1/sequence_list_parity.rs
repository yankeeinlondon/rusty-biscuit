//! Sequence parity for authored lists through the real `claudine sequence`
//! invocation path (`2026-11-26-list-documents`, Phase 4 "Verify sequence
//! parity"): a Markdown sequence reading a whole `kind: list` file renders
//! its rows with the caller's setter and its root `initialize` writes, as
//! the library renders them (`claudine/lib/tests/l1/sequence_list_parity.rs`),
//! and a list's typed requirement failure reaches the document's `blocked`
//! handler with its original code and detail.
//!
//! Every run uses the compiled `claudine-fake-goose`, which records each
//! launch's prompt; no real provider starts.

// The fake provider is a `test-fixtures` binary.
#![cfg(feature = "test-fixtures")]

use std::fs;
use std::path::{Path, PathBuf};

use crate::common;
use common::{CliProcessFixture, strip_ansi};

/// The compiled fake Goose as the fixture's `goose`.
fn install_goose(workspace: &CliProcessFixture) {
    let goose = workspace.bin_dir().join(format!("goose{}", std::env::consts::EXE_SUFFIX));
    if !goose.exists() {
        workspace.install_fake_provider("goose");
    }
}

fn write(workspace: &CliProcessFixture, name: &str, body: &str) -> PathBuf {
    let path = workspace.cwd().join(name);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(&path, body).unwrap();
    path
}

/// A real run of `claudine sequence --goose` on `file` with `extra_args`:
/// whether it succeeded, its stderr, and each launch's prompt in order.
fn run(workspace: &CliProcessFixture, file: &Path, extra_args: &[&str]) -> (bool, String, Vec<String>) {
    run_with_writes(workspace, file, extra_args, None)
}

fn run_with_writes(
    workspace: &CliProcessFixture, file: &Path, extra_args: &[&str], inline_target: Option<&Path>,
) -> (bool, String, Vec<String>) {
    install_goose(workspace);
    let launches = workspace.home().join("fake-goose");
    let mut command = workspace.command();
    command.env("FAKE_DIR", &launches)
        .args(["sequence", "--goose", "--yolo"])
        .args(extra_args)
        .arg(file);
    if let Some(target) = inline_target {
        let text = fs::read_to_string(target).unwrap();
        let first = write(workspace, "first-reply.md", &format!("{text}First reply.\n"));
        let second = write(workspace, "second-reply.md", &format!("{text}Second reply.\n"));
        command.env("FAKE_FIRST_REWRITE_PATH", target).env("FAKE_FIRST_REWRITE_FROM", first)
            .env("FAKE_SECOND_REWRITE_PATH", target).env("FAKE_SECOND_REWRITE_FROM", second);
    }
    let output = command.output().unwrap();
    assert!(!workspace.audio_spool().exists());
    let prompts = (1..).map_while(|n| fs::read_to_string(launches.join(format!("launch-{n}.txt"))).ok()).collect();
    (output.status.success(), strip_ansi(&String::from_utf8_lossy(&output.stderr)), prompts)
}

/// The `Step …` line of each launch's prompt, `Step ` and the final `.`
/// removed.
fn step_lines(prompts: &[String]) -> Vec<String> {
    prompts
        .iter()
        .flat_map(|prompt| prompt.lines())
        .map(str::trim)
        .filter(|line| line.starts_with("Step "))
        .map(|line| line.trim_start_matches("Step ").trim_end_matches('.').to_string())
        .collect()
}

/// A Markdown sequence reading a whole `kind: list` file: each row's
/// template defaults read the caller's setter (`team`, over the authored
/// value) and what the root's `initialize` wrote (`shift`, over the
/// authored `day`; the default is named `on_shift` because a default that
/// names itself reads itself as unset), ordered
/// defaults build on one another, an explicit `null` stays, and IDs avoid
/// collisions, exactly as the library's parity tests render the same
/// roster.
#[test]
fn a_whole_list_renders_with_the_callers_setter_and_initialize_writes() {
    let workspace = CliProcessFixture::named("sequence-list-parity");
    write(
        &workspace,
        "lists/roster.yaml",
        "kind: list\ntemplate:\n    slug: \"{{ kebab_case(name) }}\"\n    file: \"{{ slug }}.md\"\n    note: filled\n    crew: \"{{ team }}\"\n    on_shift: \"{{ shift }}\"\nlist:\n    - Alpha One\n    - name: a\n      note: null\n    - name: a-2\n      slug: own\n    - a\n",
    );
    let root = write(
        &workspace,
        "flow.md",
        "---\nteam: nobody\nshift: day\ninitialize:\n  - set:\n      shift: night\nsequence: ./lists/roster.yaml\n---\nStep {{ seq.name }}|{{ seq.id }}|{{ seq.index }}/{{ seq.count }}|{{ seq.slug }}|{{ seq.file }}|{{ seq.note == null ? 'null' : seq.note }}|{{ seq.crew }}|{{ seq.on_shift }}.\n",
    );

    let (success, stderr, prompts) = run(&workspace, &root, &["team=core"]);

    assert!(success, "stderr:\n{stderr}");
    assert_eq!(
        step_lines(&prompts),
        [
            "Alpha One|alpha-one|1/4|alpha-one|alpha-one.md|filled|core|night",
            "a|a|2/4|a|a.md|null|core|night",
            "a-2|a-2|3/4|own|own.md|filled|core|night",
            "a|a-3|4/4|a|a.md|filled|core|night",
        ],
        "stderr:\n{stderr}"
    );
}

/// A list's caller requirement the run does not supply is the typed
/// `list/invalid-value`. The list is rendered before any task starts, so
/// the root's `blocked` handler, the reachable failure event there, selects
/// it by code and reads its original detail (the property, the reason, the
/// calling document, and the list source); `failure` does not run and no
/// step launches.
#[test]
fn a_list_requirement_reaches_the_blocked_handler_with_its_code_and_detail() {
    let workspace = CliProcessFixture::named("sequence-list-parity");
    write(&workspace, "lists/roster.yaml", "kind: list\n$schema:\n    research_prompt: string(required)\nlist: [a]\n");
    let root = write(
        &workspace,
        "flow.md",
        "---\nsequence: ./lists/roster.yaml\nblocked:\n  - when: \"(err.code == 'list/invalid-type' || err.code == 'list/invalid-value')\"\n    then:\n      - append_line: [handled.txt, \"{{ err.code }}|{{ err.detail.key }}|{{ err.detail.property }}|{{ err.detail.reason }}|{{ err.detail.document }}|{{ err.detail.file }}\"]\nfailure:\n  - append_line: [handled.txt, \"failure ran\"]\n---\nStep {{ seq.name }}.\n",
    );

    let (success, stderr, prompts) = run(&workspace, &root, &[]);

    assert!(!success, "the requirement fails the run");
    assert!(prompts.is_empty(), "no step launched: {prompts:?}");
    let handled = fs::read_to_string(workspace.cwd().join("handled.txt"))
        .unwrap_or_else(|error| panic!("the handler ran ({error}); stderr:\n{stderr}"));
    let lines: Vec<&str> = handled.lines().collect();
    let [line] = lines.as_slice() else { panic!("one handler line: {handled}") };
    let fields: Vec<&str> = line.split('|').collect();
    assert_eq!(fields[..4], ["list/invalid-value", "research_prompt", "/$schema/research_prompt", "missing"], "{handled}");
    assert_eq!(Path::new(fields[4]).file_name().and_then(|name| name.to_str()), Some("flow.md"), "{handled}");
    let source = Path::new(fields[5]);
    assert_eq!(source.file_name().and_then(|name| name.to_str()), Some("roster.yaml"), "{handled}");
    assert_eq!(source.parent().and_then(Path::file_name).and_then(|name| name.to_str()), Some("lists"), "{handled}");
}

#[test]
fn direct_markdown_sequence_runs_a_null_prompt_as_compose() {
    let workspace = CliProcessFixture::named("sequence-states-direct-compose");
    let root = write(&workspace, "flow.md", "---\nprompt: null\nsequence: [draft, final]\n---\nStep {{ seq.name }}.\n");
    let (success, stderr, prompts) = run(&workspace, &root, &[]);
    assert!(success, "{stderr}");
    assert_eq!(step_lines(&prompts), ["draft", "final"]);
}

#[test]
fn direct_markdown_sequence_runs_its_inline_prompt() {
    let workspace = CliProcessFixture::named("sequence-states-direct-inline");
    let root = write(&workspace, "flow.md", "---\nprompt: 'Step {{ seq.name }}.'\nsequence: [draft, final]\n---\n");
    let (success, stderr, prompts) = run_with_writes(&workspace, &root, &[], Some(&root));
    assert!(success, "{stderr}");
    assert_eq!(step_lines(&prompts), ["draft", "final"]);
    assert!(fs::read_to_string(&root).unwrap().contains("Second reply."));
}

#[rstest::rstest]
#[case::inline("[draft, final]")]
#[case::whole_list("./rows.yaml")]
fn yaml_prompt_call_runs_a_markdown_sequence_with_filtered_caller_inputs(#[case] rows: &str) {
    let workspace = CliProcessFixture::named("sequence-states-prompt-call");
    write(&workspace, "rows.yaml", "kind: list\nlist: [draft, final]\n");
    write(&workspace, "child.md", &format!("---\n$schema:\n  private: 'string(isolated)'\nprivate: child\nsequence: {rows}\ninitialize:\n  - set: {{stage: ready}}\n  - append_line: [child-events.log, initialized]\n---\nStep {{{{ seq.name }}}} {{{{ team }}}} {{{{ region }}}} {{{{ private }}}} {{{{ stage }}}}.\n"));
    let root = write(&workspace, "flow.yaml", "team: parent\ndefault-values: {region: inherited, private: rejected}\nprivate: hidden\ninitialize: [{set: {private: hidden-at-runtime}}]\nsuccess: [{append_line: [outputs.log, '{{ as_json(seq.outputs) }}']}]\nsequence:\n  - name: call\n    prompt: ./child.md\n    with: {team: explicit}\n");
    let (success, stderr, prompts) = run(&workspace, &root, &[]);
    assert!(success, "{stderr}");
    assert_eq!(step_lines(&prompts), ["draft explicit inherited child ready", "final explicit inherited child ready"]);
    assert_eq!(fs::read_to_string(workspace.cwd().join("child-events.log")).unwrap().lines().collect::<Vec<_>>(), ["initialized"]);
    let outputs = fs::read_to_string(workspace.cwd().join("outputs.log")).unwrap();
    let outputs: serde_json::Value = serde_json::from_str(&outputs).unwrap();
    assert!(outputs[0].as_array().is_some_and(|rows| rows.len() == 2), "{outputs}");
    assert_eq!(outputs.as_array().unwrap().len(), 1);
}

#[rstest::rstest]
#[case::inline("template: {stage_label: '{{ stage }}'}\nsequence: [draft, final]\n")]
#[case::whole_list("sequence: ./rows.yaml\n")]
fn yaml_sequence_call_runs_an_inline_markdown_sequence_after_its_initialize(#[case] rows: &str) {
    let workspace = CliProcessFixture::named("sequence-states-sequence-call");
    write(&workspace, "rows.yaml", "kind: list\nlist: [draft, final]\ntemplate: { stage_label: '{{ stage }}' }\n");
    let child = write(&workspace, "child.md", &format!("---\n$schema:\n  private: string(isolated)\nprivate: child\nprompt: 'Step {{{{ seq.name }}}} {{{{ seq.stage_label }}}} {{{{ region }}}} {{{{ private }}}}.'\n{rows}initialize:\n  - set: {{stage: ready}}\n---\n"));
    let root = write(&workspace, "flow.yaml", "default-values: {region: inherited, private: rejected}\nprivate: hidden\nsequence: [{name: call, sequence: ./child.md, with: {private: explicit}}]\n");
    let (success, stderr, prompts) = run_with_writes(&workspace, &root, &[], Some(&child));
    assert!(success, "{stderr}");
    assert_eq!(step_lines(&prompts), ["draft ready inherited explicit", "final ready inherited explicit"]);
    assert!(fs::read_to_string(&child).unwrap().contains("Second reply."));
}

#[test]
fn a_called_markdown_body_uses_the_inherited_agent_default_without_a_provider_flag() {
    let workspace = CliProcessFixture::named("sequence-body-agent-default");
    install_goose(&workspace);
    write(&workspace, "child.md", "---\nsequence: [draft]\n---\nStep {{ seq.name }} via {{ agent }}.\n");
    let root = write(&workspace, "flow.yaml", "default-values: {agent: goose}\nsequence: [{name: call, prompt: ./child.md}]\n");
    let launches = workspace.home().join("fake-goose");
    let output = workspace.command().env("FAKE_DIR", &launches).args(["sequence", "--yolo"]).arg(root).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(step_lines(&[fs::read_to_string(launches.join("launch-1.txt")).unwrap()]), ["draft via goose"]);
}

#[test]
fn markdown_row_action_precedes_initialize_and_provider_launch() {
    let workspace = CliProcessFixture::named("sequence-state-refusal");
    let root = write(
        &workspace, "flow.md",
        "---\ninitialize: [{append_line: [trace.log, initialized]}]\nsequence:\n  - {name: refused, shell: null}\n---\nStep {{ seq.name }}.\n",
    );
    let (success, stderr, prompts) = run(&workspace, &root, &[]);
    assert!(!success, "{stderr}");
    assert!(stderr.contains("■ Error: Sequence Option Is Not Allowed Here (sequence/not-allowed)"), "{stderr}");
    assert!(stderr.contains("Row 1 (refused) of this Markdown sequence declares the `shell` action"), "{stderr}");
    assert!(prompts.is_empty());
    assert!(!workspace.cwd().join("trace.log").exists());
}

#[test]
fn markdown_expression_row_refusal_reaches_blocked_after_initialize() {
    let workspace = CliProcessFixture::named("sequence-state-blocked");
    let root = write(
        &workspace, "flow.md",
        "---\nsequence: '{{ rows }}'\ninitialize:\n  - set: {rows: [{name: refused, shell: null}]}\n  - append_line: [trace.log, initialized]\nstart: [{append_line: [trace.log, started]}]\nblocked:\n  - when: \"(err.code == 'sequence/not-allowed')\"\n    then:\n      - append_line: [trace.log, '{{ err.detail.row }} {{ err.detail.property }}']\nfinalize: [{append_line: [trace.log, finalized]}]\n---\nStep {{ seq.name }}.\n",
    );
    let (success, stderr, prompts) = run(&workspace, &root, &[]);
    assert!(!success, "{stderr}");
    assert!(prompts.is_empty());
    let events = fs::read_to_string(workspace.cwd().join("trace.log")).unwrap_or_else(|error| panic!("{error}: {stderr}"));
    assert_eq!(events.lines().collect::<Vec<_>>(), ["initialized", "1 shell", "finalized"]);
}

#[rstest::rstest]
#[case::inline(true)]
#[case::referenced_list(false)]
fn inline_list_and_load_data_share_prepared_rows_and_live_results(#[case] inline: bool) {
    use serde_json::{Value, json};

    let declarations = r#"$state:
  rank: number(required)
template:
  rank: "7"
  crew: "{{ team }}"
  on_shift: "{{ shift }}"
  origin: "{{ load_data(input).who }}"
  note: filled
"#;
    let rows = "  - a\n  - name: a-2\n    rank: 8\n    note: null\n  - a\n";
    let workspace = CliProcessFixture::named("sequence-state-live-parity");
    write(&workspace, "input.json", r#"{"who":"caller"}"#);
    write(&workspace, "docs/input.json", r#"{"who":"owner"}"#);
    write(&workspace, "docs/lists/input.json", r#"{"who":"list"}"#);
    write(&workspace, "docs/lists/rows.yaml", &format!("kind: list\n{declarations}list:\n{rows}"));
    write(&workspace, ".darkmatter.yaml", "permissions:\n  file-read: ['&**/*.json', '&**/*.yaml']\n");
    let source = if inline {
        format!("{declarations}sequence:\n{rows}")
    } else {
        "sequence: ./lists/rows.yaml\n".into()
    };
    let root = write(&workspace, "docs/flow.md", &format!(r#"---
$schema:
  input: file(required)
team: authored
shift: day
initialize:
  - set: {{shift: night}}
success:
  - append_line: [outputs.json, '{{{{ as_json(seq.outputs) }}}}']
{source}---
Step {{{{ as_json([seq]) }}}}.
Data {{{{ as_json(load_data('./lists/rows.yaml')) }}}}.
"#));
    let (success, stderr, prompts) = run(&workspace, &root, &["team=core", "input=input.json"]);
    assert!(success, "{stderr}");
    assert_eq!(prompts.len(), 3, "{stderr}");
    // Both sequence sources and load_data must produce this exact row contract.
    let expected = json!([
        {"name": "a", "id": "a", "index": 1, "count": 3, "is_first": true, "is_last": false,
            "rank": "7", "crew": "core", "on_shift": "night", "origin": "caller", "note": "filled"},
        {"name": "a-2", "id": "a-2", "index": 2, "count": 3, "is_first": false, "is_last": false,
            "rank": 8, "crew": "core", "on_shift": "night", "origin": "caller", "note": null},
        {"name": "a", "id": "a-3", "index": 3, "count": 3, "is_first": false, "is_last": true,
            "rank": "7", "crew": "core", "on_shift": "night", "origin": "caller", "note": "filled"},
    ]);
    for (index, prompt) in prompts.iter().enumerate() {
        let mut lines = prompt.lines().map(str::trim);
        let row = lines.find_map(|line| line.strip_prefix("Step ")).unwrap_or_else(|| panic!("{prompt}"));
        let mut wrapped: [Value; 1] = serde_json::from_str(row.strip_suffix('.').unwrap()).expect("serialized sequence state");
        let row = &mut wrapped[0];
        let map = row.as_object_mut().unwrap();
        assert!(map.remove("run_id").unwrap().is_string());
        for key in ["previous", "next", "outputs"] {
            assert!(map.remove(key).is_some(), "{key}");
        }
        let data = lines.find_map(|line| line.strip_prefix("Data ")).unwrap_or_else(|| panic!("{prompt}"));
        let data: Value = serde_json::from_str(data.strip_suffix('.').unwrap()).expect("serialized load_data rows");
        assert_eq!(row, &expected[index], "row {index}");
        assert_eq!(data, expected, "{prompt}");
    }
    let outputs: Value = serde_json::from_str(&fs::read_to_string(workspace.cwd().join("docs/outputs.json")).unwrap()).unwrap();
    assert_eq!(outputs, json!(["", "", ""]));
    assert_eq!(stderr.matches("via Goose").count(), prompts.len(), "{stderr}");
}

#[test]
fn prologue_only_markdown_sequence_launches_a_body_for_each_row() {
    let workspace = CliProcessFixture::named("sequence-state-prologue");
    let root = write(&workspace, "flow.md", "---\nprologue: 'Step {{ seq.name }}.'\nsequence: [draft, final]\n---\n");
    let (success, stderr, prompts) = run(&workspace, &root, &[]);
    assert!(success, "{stderr}");
    assert_eq!(step_lines(&prompts), ["draft", "final"]);
}

#[test]
fn a_retried_loop_uses_the_first_list_order_and_template_values() {
    let workspace = CliProcessFixture::named("sequence-state-frozen");
    let list = write(&workspace, "rows.yaml", "kind: list\ntemplate: {label: '{{ stage }}'}\nlist: [draft, final]\n");
    let replacement = write(&workspace, "replacement.yaml", "kind: list\ntemplate: {label: changed}\nlist: [added]\n");
    let root = write(&workspace, "flow.md", r#"---
stage: original
sequence: ./rows.yaml
loop:
  max: 2
  until: 'loop.count >= 2'
failure:
  - retry:
      max_attempts: 1
      with: {stage: retried}
---
Step {{ seq.name }} {{ seq.id }} {{ seq.label }}.
"#);
    install_goose(&workspace);
    let launches = workspace.home().join("fake-goose");
    let output = workspace.command()
        .env("FAKE_DIR", &launches)
        .env("FAKE_FIRST_REWRITE_PATH", &list)
        .env("FAKE_FIRST_REWRITE_FROM", &replacement)
        .env("FAKE_PLAN", "fail,ok,ok,ok,ok")
        .args(["sequence", "--goose", "--yolo"])
        .arg(&root)
        .output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let prompts: Vec<_> = (1..).map_while(|n| fs::read_to_string(launches.join(format!("launch-{n}.txt"))).ok()).collect();
    assert_eq!(step_lines(&prompts), [
        "draft draft original", "draft draft original", "final final original", "draft draft original", "final final original",
    ]);
    assert_eq!(fs::read(&list).unwrap(), fs::read(&replacement).unwrap());
}

#[test]
fn a_whole_yaml_workflow_keeps_the_supplied_research_prompt_in_its_dry_run() {
    let workspace = CliProcessFixture::named("sequence-state-legacy-preview");
    workspace.initialize_repository();
    install_goose(&workspace);
    write(&workspace, "research.md", "The research preview for {{ seq.name }}.\n");
    write(&workspace, "tasks.yaml", "kind: sequence\ntemplate: {prompt: '{{ research_prompt }}'}\nsequence: [draft, final]\n");
    let root = write(&workspace, "fleet.md", "---\nagent: goose\ninitialize:\n  - set: {research_prompt: '@research.md'}\nsequence: ./tasks.yaml\n---\n");
    let output = workspace.command()
        .args(["sequence", "--dry-run", "research_prompt=@research.md"])
        .arg(root).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("The research preview for draft."), "{stdout}");
    assert!(stdout.contains("The research preview for final."), "{stdout}");
}

#[test]
fn whole_list_template_refusal_reaches_live_blocked_with_the_authored_site() {
    let workspace = CliProcessFixture::named("sequence-state-live-template");
    let list = write(&workspace, "rows.yaml", include_str!("../fixtures/sequence-states/forbidden-actions.yaml"));
    let root = write(&workspace, "run.md", r#"---
agent: goose
sequence: ./rows.yaml
initialize: [{append_line: [events.log, initialized]}]
start: [{append_line: [events.log, started]}]
blocked:
  - when: "(err.code == 'sequence/not-allowed')"
    then:
      - append_line: [events.log, '{{ as_json([err.detail]) }}']
finalize: [{append_line: [events.log, finalized]}]
---
Review {{ seq.name }}.
"#);
    let (success, stderr, prompts) = run(&workspace, &root, &[]);
    assert!(!success, "{stderr}");
    assert!(prompts.is_empty(), "{prompts:?}");
    assert!(common::marks_in(workspace.cwd(), &stderr, "rows.yaml:3:3"), "{stderr}");
    let events = fs::read_to_string(workspace.cwd().join("events.log")).unwrap();
    let lines: Vec<_> = events.lines().collect();
    let ["initialized", detail, "finalized"] = lines.as_slice() else { panic!("{events}\n{stderr}") };
    let detail: serde_json::Value = serde_json::from_str(detail).unwrap();
    assert_eq!(detail[0]["document"], biscuit_file::to_forward_slash_string(&root));
    assert_eq!(detail[0]["source"], biscuit_file::to_forward_slash_string(&list));
    assert_eq!(detail[0]["property"], "shell");
    assert!(detail[0].get("row").is_none(), "{detail:#}");
    assert!(detail[0].get("name").is_none(), "{detail:#}");
}

#[test]
fn a_called_computed_state_failure_stops_the_parent_before_the_next_row() {
    let workspace = CliProcessFixture::named("sequence-state-call-refusal");
    write(&workspace, "child.md", r#"---
sequence: '{{ rows }}'
initialize:
  - append_line: [events.log, child-initialized]
  - set: {rows: [{name: refused, shell: null}]}
start: [{append_line: [events.log, child-started]}]
blocked:
  - when: "(err.code == 'sequence/not-allowed')"
    then:
      - append_line: [events.log, 'child-blocked {{ err.detail.row }} {{ err.detail.property }}']
finalize: [{append_line: [events.log, child-finalized]}]
---
Step {{ seq.name }}.
"#);
    let root = write(&workspace, "run.yaml", r#"kind: sequence
start: [{append_line: [events.log, parent-started]}]
failure: [{append_line: [events.log, 'parent-failure {{ err.code }}']}]
finalize: [{append_line: [events.log, parent-finalized]}]
sequence:
  - {name: call, sequence: ./child.md}
  - {name: next, side_effect: {append_line: [events.log, next-row]}}
"#);
    let (success, stderr, prompts) = run(&workspace, &root, &[]);
    assert!(!success, "{stderr}");
    assert!(prompts.is_empty(), "{prompts:?}");
    let events = fs::read_to_string(workspace.cwd().join("events.log")).unwrap_or_else(|error| panic!("{error}: {stderr}"));
    assert_eq!(events.lines().collect::<Vec<_>>(), [
        "parent-started", "child-initialized", "child-blocked 1 shell", "child-finalized",
        "parent-failure sequence/not-allowed", "parent-finalized",
    ], "{stderr}");
}

#[test]
fn a_passive_or_unapproved_shell_source_never_launches_the_source() {
    let workspace = CliProcessFixture::named("sequence-state-shell-source");
    install_goose(&workspace);
    workspace.install_fake_provider("record-rows");
    let root = write(&workspace, "run.md", r#"---
agent: goose
sequence: '$(record-rows)'
initialize: [{append_line: [events.log, initialized]}]
start: [{append_line: [events.log, started]}]
---
Step {{ seq.name }}.
"#);
    let marker = workspace.cwd().join("launched.log");
    let dry = workspace.command().env("PROVIDER_MARKER", &marker)
        .args(["sequence", "--dry-run", "--json"]).arg(&root).output().unwrap();
    assert!(dry.status.success(), "{}", String::from_utf8_lossy(&dry.stderr));
    let report: serde_json::Value = serde_json::from_slice(&dry.stdout).unwrap();
    assert!(report["diagnostics"].as_array().unwrap().iter().any(|row| row["code"] == "dm.check.not_checked"), "{report:#}");
    assert!(!workspace.cwd().join("events.log").exists());
    assert!(!marker.exists());

    let live = workspace.command().env("PROVIDER_MARKER", &marker)
        .arg("sequence").arg(&root).output().unwrap();
    let stderr = String::from_utf8_lossy(&live.stderr);
    assert!(!live.status.success(), "{stderr}");
    assert!(stderr.contains("(shell/not-approved/non-interactive)") && stderr.contains("record-rows"), "{stderr}");
    assert_eq!(fs::read_to_string(workspace.cwd().join("events.log")).unwrap().trim(), "initialized");
    assert!(!marker.exists());
}

/// A list of prompt rows launches the same prompts, on the same provider,
/// with the same results whether it is written inline or in a plain list
/// file, at the root or in a nested call. No provider flag is passed: every
/// row's provider is the sender's fallback, and each row's document keeps the
/// value it authors, takes the call's `with:` over it, and inherits the rest.
#[rstest::rstest]
#[case::root_inline(false, false)]
#[case::root_extracted(false, true)]
#[case::nested_inline(true, false)]
#[case::nested_extracted(true, true)]
fn an_extracted_list_launches_as_its_inline_list_does(#[case] nested: bool, #[case] extracted: bool) {
    const ROWS: &str = "- { name: inherits, prompt: ./leaf.md }\n- { name: explicit, prompt: ./own.md, with: { topic: explicit } }\n- { name: own, prompt: ./own.md }\n";
    let workspace = CliProcessFixture::named("sequence-extracted-list-launches");
    install_goose(&workspace);
    write(&workspace, "leaf.md", "Step {{ topic }} {{ region }} via {{ agent }}.\n");
    write(&workspace, "own.md", "---\ntopic: own\n---\nStep {{ topic }} {{ region }} via {{ agent }}.\n");
    write(&workspace, "rows.yaml", ROWS);
    let indent = if nested { "      " } else { "  " };
    let list = match extracted {
        true => " ./rows.yaml\n".to_string(),
        false => format!("\n{}", ROWS.lines().map(|line| format!("{indent}{line}\n")).collect::<String>()),
    };
    let call = if nested { format!("sequence:\n  - name: outer\n    sequence:{list}") } else { format!("sequence:{list}") };
    let root = write(&workspace, "flow.yaml", &format!(
        "kind: sequence\ntopic: parent\ndefault-values: {{ agent: goose, region: fallback }}\nsuccess: [{{ append_line: [outputs.log, '{{{{ as_json(seq.outputs) }}}}'] }}]\n{call}"
    ));
    let launches = workspace.home().join("fake-goose");
    let output = workspace.command().env("FAKE_DIR", &launches).args(["sequence", "--yolo"]).arg(root).output().unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(output.status.success(), "{stderr}");
    let prompts: Vec<String> = (1..).map_while(|n| fs::read_to_string(launches.join(format!("launch-{n}.txt"))).ok()).collect();
    assert_eq!(step_lines(&prompts), ["parent fallback via goose", "explicit fallback via goose", "own fallback via goose"], "{stderr}");
    let outputs: serde_json::Value = serde_json::from_str(&fs::read_to_string(workspace.cwd().join("outputs.log")).unwrap()).unwrap();
    let rows = if nested { &outputs[0] } else { &outputs };
    assert_eq!(rows.as_array().map(Vec::len), Some(3), "{outputs}");
    assert_eq!(outputs.as_array().map(Vec::len), Some(if nested { 1 } else { 3 }), "{outputs}");
}
