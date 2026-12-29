//! Nested body steps and explicit prompt tasks use their graph's mode.

use std::{fs, process::Output};

use serde_json::Value;

use crate::common::CliProcessFixture;

const BODY: &str = "Chained body marker.";
const INLINE: &str = "Inline prompt marker.";
const WHOLE: &str = "sequence: [{name: outer, sequence: ./child.md}]\n";
const SELECTED: &str = "sequence: [{name: outer, sequence: './child.md -> rows'}]\n";
const ROWS: &str = "rows: [{name: inner}]\n";
const LIST: &str = "sequence: [{name: inner}]\n";

fn doc(fields: &str, body: &str) -> String {
    format!("---\n{fields}---\n{body}\n")
}

fn root(fields: &str, body: &str) -> String {
    doc(&format!("agent: goose\n{fields}"), body)
}

fn workflow(fields: &str) -> String {
    format!("# Executable fixture\nagent: goose\n{fields}")
}

fn child(fields: &str, body: &str) -> String {
    doc(&format!("prompt: {INLINE}\n{fields}"), body)
}

fn stage(name: &str, files: &[(&str, String)]) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    fixture.install_fake_provider("goose");
    for (path, contents) in files {
        fs::write(fixture.cwd().join(path), contents).unwrap();
    }
    fixture
}

fn command(fixture: &CliProcessFixture) -> assert_cmd::Command {
    let mut command = fixture.command();
    command.env("FAKE_DIR", fixture.cwd().join("launches"));
    command
}

fn run(fixture: &CliProcessFixture, args: &[&str]) -> Output {
    command(fixture).args(args).output().unwrap()
}

fn entry(fixture: &CliProcessFixture) -> &str {
    if fixture.cwd().join("seq.yaml").is_file() {
        "seq.yaml"
    } else {
        "seq.md"
    }
}

fn sequence(fixture: &CliProcessFixture, flags: &[&str]) -> Output {
    command(fixture).args(["sequence", entry(fixture)]).args(flags).output().unwrap()
}

fn dry(fixture: &CliProcessFixture, flags: &[&str], exit: i32) -> Output {
    let output = command(fixture).args(["sequence", entry(fixture), "--dry-run"]).args(flags).output().unwrap();
    assert_eq!(output.status.code(), Some(exit), "{output:?}");
    assert!(!fixture.cwd().join("launches").exists(), "{output:?}");
    output
}

fn report(fixture: &CliProcessFixture, exit: i32) -> Value {
    serde_json::from_slice(&dry(fixture, &["--json"], exit).stdout).unwrap()
}

fn errors(report: &Value) -> Vec<&Value> {
    report["diagnostics"].as_array().unwrap().iter().filter(|row| row["severity"] == "error").collect()
}

fn launch(fixture: &CliProcessFixture, index: usize) -> String {
    fs::read_to_string(fixture.cwd().join(format!("launches/launch-{index}.txt"))).unwrap()
}

fn assert_no_launch(fixture: &CliProcessFixture, index: usize) {
    assert!(!fixture.cwd().join(format!("launches/launch-{index}.txt")).exists());
}

fn assert_dry_body(fixture: &CliProcessFixture, flags: &[&str], expected: &str) {
    let dry = dry(fixture, flags, 0);
    assert_eq!(String::from_utf8_lossy(&dry.stdout).trim(), expected, "{dry:?}");
}

fn assert_both_body(fixture: &CliProcessFixture, flags: &[&str], expected: &str) {
    assert_dry_body(fixture, flags, expected);
    let live = command(fixture).args(["sequence", "seq.yaml", "--silent"]).args(flags).output().unwrap();
    assert_eq!(live.status.code(), Some(0), "{live:?}");
    assert_eq!(launch(fixture, 1).trim(), expected, "{live:?}");
    assert_no_launch(fixture, 2);
}

fn assert_live_refusal(fixture: &CliProcessFixture, message: &str) {
    let live = sequence(fixture, &[]);
    assert_eq!(live.status.code(), Some(1), "{live:?}");
    assert!(crate::common::report_words(&String::from_utf8_lossy(&live.stderr)).contains(message), "{live:?}");
    assert_no_launch(fixture, 1);
}

fn assert_trail(row: &Value, labels: &[&str]) {
    let found: Vec<_> = row["trail"].as_array().unwrap().iter().filter_map(|entry| entry["label"].as_str()).collect();
    assert_eq!(found, labels, "{row:#}");
}

const COLLISION_HINT: &str = "Give the parallel legs distinct inline-compose targets. To write to the same file, put the writers in one nested `sequence:`.";

fn assert_collision_guidance(stderr: &[u8]) {
    let text = String::from_utf8_lossy(stderr);
    // The renderer may wrap at a hyphen (`inline-` / `compose`), and where it
    // wraps depends on the path length, so a line ending in `-` joins the next.
    let words = text.lines()
        .map(|line| line.split_whitespace().filter(|word| *word != "┃").collect::<Vec<_>>().join(" "))
        .fold(String::new(), |mut joined, line| {
            if !joined.is_empty() && !joined.ends_with('-') { joined.push(' '); }
            joined.push_str(&line);
            joined
        });
    assert!(words.contains(COLLISION_HINT), "{text}");
    assert!(!words.contains("run the group sequentially"), "{text}");
}

macro_rules! chained_routes {
    ($($name:ident: $files:expr => $expected:expr;)*) => {$(
        #[test]
        fn $name() {
            let fixture = stage(stringify!($name), &$files);
            assert_both_body(&fixture, &[], $expected);
        }
    )*};
}

chained_routes! {
    whole_nested_uses_markdown: [("seq.yaml", workflow(WHOLE)), ("child.md", doc(LIST, BODY))] => BODY;
    selected_nested_uses_markdown: [("seq.yaml", workflow(SELECTED)), ("child.md", child(ROWS, BODY))] => BODY;
    task_file_nested_uses_markdown: [
        ("seq.yaml", workflow("sequence: [{name: outer, task: ./task.yaml}]\n")),
        ("task.yaml", "kind: task\nsequence: ./child.md\n".to_string()),
        ("child.md", doc(LIST, BODY)),
    ] => BODY;
    inline_nested_uses_markdown_even_when_the_root_probe_is_inline: [
        ("seq.yaml", workflow(&format!("prompt: {INLINE}\nsequence: [{{name: outer, sequence: [{{name: inner, prompt: ./body.md}}]}}]\n"))),
        ("body.md", BODY.to_string()),
    ] => BODY;
    nested_sections_supply_chained_body: [
        ("seq.yaml", workflow(WHOLE)),
        ("child.md", doc(&format!("{LIST}prologue: ./section.md\n"), "")),
        ("section.md", "Section marker.".to_string()),
    ] => "Section marker.";
}

#[test]
fn a_nested_body_stays_empty_with_an_authored_inline_value() {
    let fixture = stage("nested-blank", &[("seq.yaml", workflow(SELECTED)), ("child.md", child(ROWS, ""))]);
    let report = report(&fixture, 2);
    let errors = errors(&report);
    assert_eq!(errors.len(), 1, "{report:#}");
    assert_eq!(errors[0]["code"], "sequence/missing", "{report:#}");
    assert_trail(errors[0], &["outer", "inner"]);
    assert_live_refusal(&fixture, "empty");
}

#[test]
fn a_nested_body_reports_its_own_missing_reference() {
    let fixture = stage("nested-reference", &[
        ("seq.yaml", workflow(WHOLE)),
        ("child.md", doc(&format!("description: Missing body reference\n{LIST}"), "::file ./missing-body.md")),
    ]);
    let report = report(&fixture, 2);
    let errors = errors(&report);
    assert_eq!(errors.len(), 1, "{report:#}");
    assert_eq!(errors[0]["code"], "transclude/missing-file");
    assert_eq!(errors[0]["location"]["line"], 5);
    assert_eq!(errors[0]["detail"]["reference"], "./missing-body.md");
    assert_trail(errors[0], &["outer", "inner"]);
    assert_live_refusal(&fixture, "missing-body.md");
}

#[test]
fn a_nested_body_ignores_the_inline_values_missing_reference() {
    let fixture = stage("nested-inline-reference", &[
        ("seq.yaml", workflow(SELECTED)),
        ("child.md", doc(&format!("prompt: |-\n  ::file ./missing-inline.md\n{ROWS}"), BODY)),
    ]);
    assert_both_body(&fixture, &[], BODY);
}

macro_rules! interactivity_cases {
    ($($name:ident: $interactive:literal, $prompt:expr;)*) => {$(
        #[test]
        fn $name() {
            let fixture = stage(stringify!($name), &[
                ("seq.yaml", workflow(SELECTED)),
                ("child.md", doc(&format!("{ROWS}interactive: {}\n{}", $interactive, $prompt), BODY)),
            ]);
            if $interactive {
                assert_dry_body(&fixture, &[], BODY);
                let marker = fixture.cwd().join("provider.log");
                let live = command(&fixture).env("PROVIDER_MARKER", &marker)
                    .args(["sequence", "seq.yaml", "--silent"]).output().unwrap();
                assert_eq!(live.status.code(), Some(0), "{live:?}");
                assert_eq!(fs::read_to_string(marker).unwrap().lines().count(), 1);
            } else {
                assert_both_body(&fixture, &[], BODY);
            }
        }
    )*};
}

interactivity_cases! {
    interactive_nested_with_inline_field: true, "prompt: Inline prompt marker.\n";
    interactive_nested_without_inline_field: true, "";
    noninteractive_nested_with_inline_field: false, "prompt: Inline prompt marker.\n";
    noninteractive_nested_without_inline_field: false, "";
}

const REPEATED: &str = "  - {name: first, sequence: './child.md -> rows'}\n  - {name: second, sequence: 'child.md -> rows'}\n";
const EXPLICIT: &str = "  - {name: explicit, prompt: ./child.md}\n";

#[test]
fn repeated_selected_rows_share_chained_mode_across_spellings() {
    let fixture = stage("repeated-chained", &[
        ("seq.yaml", workflow(&format!("sequence:\n{REPEATED}"))),
        ("child.md", child(ROWS, BODY)),
    ]);
    let output = dry(&fixture, &[], 0);
    assert_eq!(String::from_utf8_lossy(&output.stdout).matches(BODY).count(), 2, "{output:?}");
    assert!(!String::from_utf8_lossy(&output.stdout).contains(INLINE), "{output:?}");
    let live = sequence(&fixture, &["--silent"]);
    assert_eq!(live.status.code(), Some(0), "{live:?}");
    assert_eq!(launch(&fixture, 1).trim(), BODY);
    assert_eq!(launch(&fixture, 2).trim(), BODY);
    assert_no_launch(&fixture, 3);
}

fn shared_registration(name: &str, rows: &str) {
    let fixture = stage(name, &[
        ("seq.yaml", workflow(&format!("sequence:\n{rows}"))),
        ("child.md", child(ROWS, BODY)),
        ("changed-1.md", child(ROWS, "First inline edit.")),
        ("changed-2.md", child(ROWS, "Second inline edit.")),
    ]);
    let output = dry(&fixture, &[], 0);
    let preview = String::from_utf8_lossy(&output.stdout);
    assert_eq!(preview.matches(INLINE).count(), 2, "{output:?}");
    assert!(!preview.contains(BODY), "{output:?}");
    let target = fixture.cwd().join("child.md");
    assert_eq!(fs::read_to_string(&target).unwrap(), child(ROWS, BODY));
    let live = command(&fixture)
        .env("FAKE_FIRST_REWRITE_PATH", &target)
        .env("FAKE_FIRST_REWRITE_FROM", fixture.cwd().join("changed-1.md"))
        .env("FAKE_SECOND_REWRITE_PATH", &target)
        .env("FAKE_SECOND_REWRITE_FROM", fixture.cwd().join("changed-2.md"))
        .args(["sequence", "seq.yaml", "--silent"]).output().unwrap();
    assert_eq!(live.status.code(), Some(0), "{live:?}");
    for index in [1, 2] {
        let prompt = launch(&fixture, index);
        assert!(prompt.contains(INLINE) && !prompt.contains(BODY), "{prompt}");
    }
    assert!(fs::read_to_string(target).unwrap().contains("Second inline edit."));
    assert_no_launch(&fixture, 3);
}

#[test]
fn selected_body_uses_the_registration_of_a_later_explicit_prompt() {
    shared_registration("later-registration", &format!("  - {{name: nested, sequence: 'child.md -> rows'}}\n{EXPLICIT}"));
}

#[test]
fn selected_body_uses_the_registration_of_an_earlier_explicit_prompt() {
    shared_registration("earlier-registration", &format!("{EXPLICIT}  - {{name: nested, sequence: './child.md -> rows'}}\n"));
}

fn assert_inline_route(name: &str, args: &[&str], files: &[(&str, String)], target: &str, replacement: String) {
    let fixture = stage(name, files);
    let path = fixture.cwd().join(target);
    let before = fs::read_to_string(&path).unwrap();
    fs::write(fixture.cwd().join("replacement.md"), replacement).unwrap();
    let preview = command(&fixture).args(args).arg("--dry-run").output().unwrap();
    assert_eq!(preview.status.code(), Some(0), "{preview:?}");
    let text = String::from_utf8_lossy(&preview.stdout);
    assert!(text.contains(INLINE) && !text.contains(BODY), "{text}");
    assert_no_launch(&fixture, 1);
    assert_eq!(fs::read_to_string(&path).unwrap(), before);
    let live = command(&fixture).args(args).arg("--silent")
        .env("FAKE_FIRST_REWRITE_PATH", &path)
        .env("FAKE_FIRST_REWRITE_FROM", fixture.cwd().join("replacement.md"))
        .output().unwrap();
    assert_eq!(live.status.code(), Some(0), "{live:?}");
    let prompt = launch(&fixture, 1);
    assert!(prompt.contains(INLINE) && !prompt.contains(BODY), "{prompt}");
    assert_no_launch(&fixture, 2);
    assert!(fs::read_to_string(path).unwrap().contains("Finished edit."));
}

#[test]
fn direct_compose_selects_the_body() {
    let fixture = stage("direct-body", &[("doc.md", root(&format!("prompt: {INLINE}\n"), BODY))]);
    let dry = run(&fixture, &["compose", "doc.md", "--dry-run"]);
    assert_eq!(dry.status.code(), Some(0), "{dry:?}");
    assert_eq!(String::from_utf8_lossy(&dry.stdout).trim(), BODY);
    assert_no_launch(&fixture, 1);
    let live = run(&fixture, &["compose", "doc.md", "--silent"]);
    assert_eq!(live.status.code(), Some(0), "{live:?}");
    assert_eq!(launch(&fixture, 1).trim(), BODY);
    assert_no_launch(&fixture, 2);
}

#[test]
fn direct_inline_compose_selects_the_prompt_property() {
    let fields = format!("prompt: {INLINE}\n");
    assert_inline_route("direct-inline", &["inline-compose", "doc.md"],
        &[("doc.md", root(&fields, BODY))], "doc.md", root(&fields, "Finished edit."));
}

#[test]
fn root_body_step_selects_the_root_inline_prompt() {
    let fields = format!("prompt: {INLINE}\n{LIST}");
    assert_inline_route("root-inline", &["sequence", "seq.md"],
        &[("seq.md", root(&fields, BODY))], "seq.md", root(&fields, "Finished edit."));
}

#[test]
fn root_with_referenced_rows_selects_the_root_inline_prompt() {
    let fields = format!("prompt: {INLINE}\nsequence: ./child.md\n");
    assert_inline_route("root-referenced-inline", &["sequence", "seq.md"],
        &[("seq.md", root(&fields, BODY)), ("child.md", doc(LIST, "Other body."))],
        "seq.md", root(&fields, "Finished edit."));
}

#[test]
fn explicit_prompt_uses_its_registered_inline_mode() {
    assert_inline_route("explicit-inline", &["sequence", "seq.yaml"], &[
        ("seq.yaml", workflow("sequence: [{name: explicit, prompt: ./child.md}]\n")),
        ("child.md", child("", BODY)),
    ], "child.md", child("", "Finished edit."));
}

#[test]
fn explicit_prompt_without_a_prompt_property_stays_chained() {
    let fixture = stage("explicit-chain", &[
        ("seq.yaml", workflow("sequence: [{name: explicit, prompt: ./child.md}]\n")),
        ("child.md", BODY.to_string()),
    ]);
    assert_both_body(&fixture, &[], BODY);
}

fn input_fixture(name: &str, route: &str, rows: &str, required: &str) -> CliProcessFixture {
    stage(name, &[
        ("seq.yaml", workflow(route)),
        ("child.md", child(&format!("{rows}$schema: {{topic: '{required}'}}\n"), "Topic is {{ topic }}.")),
    ])
}

fn missing_topic(fixture: &CliProcessFixture, trail: &[&str], live_message: &str) {
    let report = report(fixture, 2);
    let errors = errors(&report);
    assert_eq!(errors.len(), 1, "{report:#}");
    assert_eq!(errors[0]["code"], "parameters/missing", "{report:#}");
    assert!(errors[0]["message"].as_str().unwrap().contains("topic"), "{report:#}");
    assert_trail(errors[0], trail);
    assert_live_refusal(fixture, live_message);
}

/// A selected body step is a prompt: its non-eager `topic` is not a launch
/// finding. Its hooks are masked and nothing else supplies `topic`, so the
/// sequence-wide check refuses it before any task starts, and the dry run
/// reports that refusal at the declaration.
#[test]
fn selected_nested_body_defers_ordinary_inputs() {
    let fixture = input_fixture("required-selected", SELECTED, ROWS, "string(required)");
    let report = report(&fixture, 2);
    let errors = errors(&report);
    assert_eq!(errors.len(), 1, "{report:#}");
    assert_eq!(errors[0]["code"], "output/required-property", "{report:#}");
    assert_eq!(errors[0]["detail"], serde_json::json!({"property": "topic", "problem": "missing", "certainty": "certain"}), "{report:#}");
    assert_eq!((&errors[0]["location"]["line"], &errors[0]["location"]["column"]), (&Value::from(4), &Value::from(11)), "{report:#}");
    assert!(report["diagnostics"].as_array().unwrap().iter().all(|row| row["code"] != "parameters/missing"), "{report:#}");

    let live = sequence(&fixture, &[]);
    assert_eq!(live.status.code(), Some(1), "{live:?}");
    let words = crate::common::report_words(&String::from_utf8_lossy(&live.stderr));
    assert!(words.contains("output/required-property"), "{live:?}");
    assert!(!words.contains("parameters/missing"), "{live:?}");
    assert_no_launch(&fixture, 1);
}

#[test]
fn selected_nested_body_requires_eager_inputs() {
    let fixture = input_fixture("eager-selected", SELECTED, ROWS, "string(required;eager)");
    missing_topic(&fixture, &["outer", "inner"], "parameters/missing");
}

#[test]
fn supplied_topic_reaches_the_selected_body() {
    let fixture = input_fixture("supplied-selected", SELECTED, ROWS, "string(required)");
    assert_both_body(&fixture, &["topic=caller"], "Topic is caller.");
}

#[test]
fn a_whole_owner_still_reports_its_own_required_input() {
    let fixture = stage("required-whole", &[
        ("seq.yaml", workflow(WHOLE)),
        ("child.md", doc(&format!("{LIST}$schema: {{topic: 'string(required)'}}\n"), "Topic is {{ topic }}.")),
    ]);
    missing_topic(&fixture, &["outer"], "topic");
}

const PARALLEL: &str = "  - name: box\n    group:\n      tasks:\n        - {name: left, sequence: './child.md -> rows'}\n        - {name: right, sequence: 'child.md -> rows'}\n";

#[test]
fn parallel_selected_bodies_can_share_a_chained_document() {
    let fixture = stage("parallel-chained", &[
        ("seq.yaml", workflow(&format!("sequence:\n{PARALLEL}"))),
        ("child.md", child(ROWS, BODY)),
    ]);
    let output = dry(&fixture, &[], 0);
    assert_eq!(String::from_utf8_lossy(&output.stdout).matches(BODY).count(), 2, "{output:?}");
    let live = sequence(&fixture, &["--silent"]);
    assert_eq!(live.status.code(), Some(0), "{live:?}");
    assert_eq!(launch(&fixture, 1).trim(), BODY);
    assert_eq!(launch(&fixture, 2).trim(), BODY);
    assert_no_launch(&fixture, 3);
    assert_eq!(fs::read_to_string(fixture.cwd().join("child.md")).unwrap(), child(ROWS, BODY));
}

fn collision(name: &str, rows: &str) {
    let fixture = stage(name, &[
        ("seq.yaml", workflow(&format!("sequence:\n{rows}"))),
        ("child.md", child(ROWS, BODY)),
    ]);
    let report = report(&fixture, 2);
    let errors = errors(&report);
    assert_eq!(errors.len(), 1, "{report:#}");
    assert_trail(errors[0], &["box"]);
    let message = errors[0]["message"].as_str().unwrap();
    assert!(message.contains("write back") && message.contains("left, right") && message.contains(COLLISION_HINT), "{report:#}");
    assert_live_refusal(&fixture, "write back");
}

#[test]
fn parallel_selected_bodies_collide_when_registered_before_the_group() {
    collision("parallel-early-registration", &format!("{EXPLICIT}{PARALLEL}"));
}

#[test]
fn parallel_selected_bodies_collide_when_registered_after_the_group() {
    collision("parallel-late-registration", &format!("{PARALLEL}{EXPLICIT}"));
}

fn refreshed_group(name: &str, root_fields: &str) -> CliProcessFixture {
    let group = "kind: group\nname: box\ntasks:\n  - {name: left, sequence: './child.md -> rows'}\n";
    stage(name, &[
        ("seq.yaml", workflow(root_fields)),
        ("writer.md", "Writer marker.".to_string()),
        ("child.md", child(ROWS, BODY)),
        ("group.yaml", format!("{group}  - {{name: right, side_effect: {{ensure_file: kept.md}}}}\n")),
        ("edited.yaml", format!("{group}  - {{name: right, sequence: 'child.md -> rows'}}\n")),
    ])
}

fn refresh_group(fixture: &CliProcessFixture, bodies: usize) {
    let live = command(fixture).args(["sequence", "seq.yaml", "--silent"])
        .env("FAKE_FIRST_REWRITE_PATH", fixture.cwd().join("group.yaml"))
        .env("FAKE_FIRST_REWRITE_FROM", fixture.cwd().join("edited.yaml"))
        .output().unwrap();
    assert_eq!(live.status.code(), Some(0), "{live:?}");
    for body in 0..bodies {
        assert_eq!(launch(fixture, body * 2 + 1).trim(), "Writer marker.");
        assert_eq!(launch(fixture, body * 2 + 2).trim(), BODY);
    }
    assert_no_launch(fixture, bodies * 2 + 1);
    assert!(fixture.cwd().join("kept.md").exists());
}

#[test]
fn a_refresh_keeps_the_original_parallel_legs_and_their_mode() {
    let fixture = refreshed_group("parallel-frozen", "sequence: [{name: writer, prompt: ./writer.md}, {name: box, group: ./group.yaml}]\n");
    refresh_group(&fixture, 1);
}

#[test]
fn a_root_retry_keeps_the_original_parallel_legs_and_their_mode() {
    let fixture = refreshed_group("parallel-frozen-retry", "\
ready: false
failure: [{retry: {max_attempts: 1, with: {ready: true}}}]
sequence:
  - {name: writer, prompt: ./writer.md}
  - {name: box, group: ./group.yaml}
  - name: gate
    sequence: []
    start: [{when: '!ready', then: [{error: not-ready}]}]
");
    refresh_group(&fixture, 2);
}

#[test]
fn failed_explicit_legs_do_not_claim_implicit_body_write_back() {
    let fixture = stage("failed-parallel-prompts", &[
        ("seq.yaml", workflow(&format!("sequence:\n{PARALLEL}{EXPLICIT}"))),
        ("child.md", child("rows: [{name: lookup, prompt: ./missing.md}]\n", BODY)),
    ]);
    let report = report(&fixture, 2);
    let errors = errors(&report);
    assert_eq!(errors.len(), 2, "{report:#}");
    for (error, leg) in errors.into_iter().zip(["left", "right"]) {
        assert_eq!(error["code"], "sequence/missing-file", "{report:#}");
        assert_trail(error, &["box", leg, "lookup"]);
    }
    assert_live_refusal(&fixture, "missing.md");
}

const SECOND_PARALLEL: &str = "  - name: second
    group:
      tasks:
        - {name: front, prompt: ./second.md}
        - {name: back, prompt: second.md}
";
const REGISTER: &str = "  - {name: register, prompt: ./child.md}\n";
const CAUSE: &str = "finalize:
  - append_line: [cause.log, '{{ err.code }} {{ err.type }} {{ err.disposition }} {{ err.origin }}']
  - append_line: [cause.log, '{{ err.message }}']
";

fn competing_writers(
    name: &str,
    rows: &str,
    registered: bool,
    files: &[(&str, String)],
) -> CliProcessFixture {
    let fixture = stage(name, &[
        ("seq.yaml", workflow(&format!("sequence:\n{rows}{CAUSE}"))),
        ("child.md", if registered { child(ROWS, BODY) } else { doc(ROWS, BODY) }),
        ("second.md", child(ROWS, "Second body marker.")),
    ]);
    for (name, contents) in files {
        fs::write(fixture.cwd().join(name), contents).unwrap();
    }
    fixture
}

fn assert_primary(fixture: &CliProcessFixture, primary: &str) -> Output {
    assert_primary_code(fixture, "sequence/conflict", primary)
}

fn assert_primary_code(fixture: &CliProcessFixture, code: &str, primary: &str) -> Output {
    let output = sequence(fixture, &[]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let cause = fs::read_to_string(fixture.cwd().join("cause.log"))
        .unwrap_or_else(|error| panic!("missing finalize cause ({error}): {output:?}"));
    let lines: Vec<_> = cause.lines().collect();
    assert!(lines.len() >= 2, "the finished event message follows its metadata: {cause}");
    let category = code.split_once('/').map_or(code, |(category, _)| category);
    assert_eq!(lines[0], format!("{code} {category} correctable author"), "{cause}");
    let message = lines[1..].join("\n").replace("\\`", "`").replace("\\<", "<");
    assert!(message.contains(primary), "expected {primary} in {cause}");
    assert_no_launch(fixture, 1);
    output
}

fn assert_collisions(fixture: &CliProcessFixture, expected: &[(&[&str], &str, &str, &str)]) {
    let report = report(fixture, 2);
    let errors = errors(&report);
    assert_eq!(errors.len(), expected.len(), "{report:#}");
    for (row, &(trail, file, first, second)) in errors.into_iter().zip(expected) {
        assert_trail(row, trail);
        let message = row["message"].as_str().unwrap();
        for part in ["write back", file, first, second, COLLISION_HINT] {
            assert!(message.contains(part), "expected {part} in {message}");
        }
    }
}

macro_rules! ordered_collisions {
    ($($name:ident: $rows:expr, $registered:expr, $files:expr => $expected:expr, $primary:expr;)*) => {$(
        #[test]
        fn $name() {
            let fixture = competing_writers(stringify!($name), &$rows, $registered, &$files);
            assert_collisions(&fixture, $expected);
            assert_collision_guidance(&assert_primary(&fixture, $primary).stderr);
        }
    )*};
}

const FIRST: (&[&str], &str, &str, &str) = (&["box"], "child.md", "left", "right");
const SECOND: (&[&str], &str, &str, &str) = (&["second"], "second.md", "front", "back");

#[test]
fn explicit_write_back_collision_guidance_with_same_spelling() {
    explicit_write_back_collision_guidance("explicit-same", &SECOND_PARALLEL.replace("./second.md", "second.md"));
}

#[test]
fn explicit_write_back_collision_guidance_with_alias_spelling() {
    explicit_write_back_collision_guidance("explicit-alias", SECOND_PARALLEL);
}

#[test]
fn capacity_one_retains_write_back_collision_guidance() {
    explicit_write_back_collision_guidance(
        "explicit-cap-one",
        &SECOND_PARALLEL.replace("    group:\n", "    group:\n      max_parallel: 1\n"),
    );
}

fn explicit_write_back_collision_guidance(name: &str, rows: &str) {
    let fixture = competing_writers(name, rows, true, &[]);
    assert_collisions(&fixture, &[SECOND]);
    let human = dry(&fixture, &[], 2);
    assert_eq!(String::from_utf8_lossy(&human.stderr).matches("would write back").count(), 1, "{human:?}");
    assert_collision_guidance(&human.stderr);
    assert_collision_guidance(&assert_primary(&fixture, "second.md").stderr);
}

#[test]
fn retired_serial_group_guidance_identifies_nested_sequence() {
    let rows = SECOND_PARALLEL.replace("    group:\n", "    group:\n      execution: serial\n");
    let fixture = competing_writers("retired-serial-group", &rows, true, &[]);
    let report = report(&fixture, 2);
    let errors = errors(&report);
    assert_eq!(errors.len(), 1, "{report:#}");
    let removed = errors[0];
    assert_eq!(removed["code"], "lifecycle/removed", "{removed:#}");
    assert_eq!(removed["location"]["line"], 6, "{removed:#}");
    assert_trail(removed, &["second"]);
    let detail = &removed["detail"];
    assert_eq!((detail["rule"].as_str(), detail["owner"].as_str(), detail["value"].as_str()), (Some("sequence_key"), Some("group"), Some("serial")), "{removed:#}");
    assert!(removed["message"].as_str().unwrap().contains("For work that must run in order, use a nested `sequence:`."), "{removed:#}");
    assert_primary_code(&fixture, "lifecycle/removed", "`execution` is no longer a key of a group, and a sequence that uses it does not run.");
}

#[test]
fn distinct_parallel_write_back_targets_launch_both_writers() {
    let rows = SECOND_PARALLEL
        .replace("    group:\n", "    group:\n      max_parallel: 1\n")
        .replace("prompt: second.md", "prompt: ./child.md");
    let fixture = competing_writers("distinct-write-back", &rows, true, &[
        ("edited-second.md", child(ROWS, "Edited second target.")),
        ("edited-child.md", child(ROWS, "Edited child target.")),
    ]);
    dry(&fixture, &[], 0);
    let live = command(&fixture)
        .env("FAKE_FIRST_REWRITE_PATH", fixture.cwd().join("second.md"))
        .env("FAKE_FIRST_REWRITE_FROM", fixture.cwd().join("edited-second.md"))
        .env("FAKE_SECOND_REWRITE_PATH", fixture.cwd().join("child.md"))
        .env("FAKE_SECOND_REWRITE_FROM", fixture.cwd().join("edited-child.md"))
        .args(["sequence", "seq.yaml"]).output().unwrap();
    assert_eq!(live.status.code(), Some(0), "{live:?}");
    assert!(launch(&fixture, 1).contains(INLINE));
    assert!(launch(&fixture, 2).contains(INLINE));
    assert_no_launch(&fixture, 3);
    assert!(fs::read_to_string(fixture.cwd().join("second.md")).unwrap().contains("Edited second target."));
    assert!(fs::read_to_string(fixture.cwd().join("child.md")).unwrap().contains("Edited child target."));
}

#[test]
fn nested_sequence_can_write_the_same_target_twice() {
    let rows = "  - name: revisions
    sequence:
      - {name: first, prompt: ./child.md}
      - {name: second, prompt: child.md}
";
    shared_registration("ordered-write-back", rows);
}

const GROUP_LEGS: &str = "  - {name: left, sequence: './child.md -> rows'}\n  - {name: right, sequence: 'child.md -> rows'}\n";
const NESTED_PARALLEL: &str = "  - name: box
    group:
      tasks:
        - {name: left, sequence: './child.md -> rows'}
        - {name: right, sequence: 'child.md -> rows'}
        - {name: front, prompt: ./second.md}
        - {name: back, prompt: second.md}
        - {name: extra, prompt: second.md}
";

ordered_collisions! {
    registration_after_competing_groups:
        format!("{PARALLEL}{SECOND_PARALLEL}{REGISTER}"), true, []
        => &[FIRST, SECOND], "child.md";
    registration_between_competing_groups:
        format!("{PARALLEL}{}{SECOND_PARALLEL}", REGISTER.replace("./child.md", "child.md")),
        true, [] => &[FIRST, SECOND], "child.md";
    registration_before_competing_groups:
        format!("{REGISTER}{PARALLEL}{SECOND_PARALLEL}"), true, []
        => &[FIRST, SECOND], "child.md";
    genuine_earlier_competing_group:
        format!("{SECOND_PARALLEL}{PARALLEL}{REGISTER}"), true, []
        => &[SECOND, FIRST], "second.md";
    competing_groups_without_registration:
        format!("{PARALLEL}{SECOND_PARALLEL}"), true, []
        => &[SECOND], "second.md";
    competing_groups_with_chained_registration:
        format!("{PARALLEL}{SECOND_PARALLEL}{REGISTER}"), false, []
        => &[SECOND], "second.md";
    referenced_group_conflict_precedes_competing_group:
        format!("  - {{name: box, group: ./group.yaml}}\n{SECOND_PARALLEL}{REGISTER}"), true,
        [("group.yaml", format!("kind: group\nname: file-box\ntasks:\n{GROUP_LEGS}"))]
        => &[FIRST, SECOND], "child.md";
    selected_catalog_group_conflict_precedes_competing_group:
        format!("  - {{name: box, group: file-box@./groups.yaml}}\n{SECOND_PARALLEL}{REGISTER}"), true,
        [("groups.yaml", format!("kind: group-catalog\ngroups:\n  - name: file-box\n    tasks:\n{}", indent(GROUP_LEGS, 4)))]
        => &[FIRST, SECOND], "child.md";
    standalone_task_group_conflict_precedes_competing_group:
        format!("  - {{name: box, task: ./task.yaml}}\n{SECOND_PARALLEL}{REGISTER}"), true,
        [("task.yaml", format!("kind: task\ngroup:\n  tasks:\n{}", indent(GROUP_LEGS, 2)))]
        => &[FIRST, SECOND], "child.md";
    referenced_sequence_preserves_conflict_order:
        format!("  - {{name: enclosing, sequence: ./nested.yaml}}\n{SECOND_PARALLEL}"), true,
        [("nested.yaml", format!("kind: sequence\nsequence:\n{PARALLEL}{REGISTER}"))]
        => &[(&["enclosing", "box"], "child.md", "left", "right"), SECOND], "child.md";
    nested_group_preserves_conflict_order:
        format!("  - name: enclosing\n    group:\n      tasks:\n{}{REGISTER}", indent(&format!("{PARALLEL}{SECOND_PARALLEL}"), 6)), true, []
        => &[(&["enclosing", "box"], "child.md", "left", "right"), (&["enclosing", "second"], "second.md", "front", "back")], "child.md";
    same_group_keeps_deferred_and_immediate_targets:
        format!("{NESTED_PARALLEL}{REGISTER}"), true, []
        => &[FIRST, (&["box"], "second.md", "front", "back")], "child.md";
    same_group_keeps_two_immediate_targets:
        format!("{REGISTER}{NESTED_PARALLEL}"), true, []
        => &[FIRST, (&["box"], "second.md", "front", "back")], "child.md";
    same_group_keeps_two_deferred_targets:
        format!("{}{REGISTER}  - {{name: register-second, prompt: ./second.md}}\n", NESTED_PARALLEL
            .replace("prompt: ./second.md", "sequence: './second.md -> rows'")
            .replace("prompt: second.md", "sequence: 'second.md -> rows'")), true, []
        => &[FIRST, (&["box"], "second.md", "front", "back")], "child.md";
}

fn indent(lines: &str, spaces: usize) -> String {
    let prefix = " ".repeat(spaces);
    lines.lines().map(|line| format!("{prefix}{line}\n")).collect()
}

fn discovery_refusal(name: &str, rows: &str) {
    let fixture = competing_writers(name, rows, true, &[]);
    assert_primary_code(&fixture, "sequence/missing-file", "The `prompt:` reference `./absent.md` names no file");
    let report = report(&fixture, 2);
    let errors = errors(&report);
    assert_eq!(errors.len(), 2, "{report:#}");
    assert_trail(errors[0], &["box"]);
    assert!(errors[0]["message"].as_str().unwrap().contains("child.md"), "{report:#}");
    assert_trail(errors[1], &["missing"]);
    assert_eq!(errors[1]["code"], "sequence/missing-file", "{report:#}");
}

const MISSING: &str = "  - {name: missing, prompt: ./absent.md}\n";

#[test]
fn later_discovery_refusal_beats_an_immediate_collision() {
    discovery_refusal("discovery-before-immediate", &format!("{REGISTER}{PARALLEL}{MISSING}"));
}

#[test]
fn later_discovery_refusal_beats_a_deferred_collision() {
    discovery_refusal("discovery-before-deferred", &format!("{PARALLEL}{MISSING}{REGISTER}"));
}

const BROKEN_GROUP: &str = "  - {name: broken, group: {tasks: []}}\n";
const BROKEN_GROUP_CAUSE: &str = "The group declares no tasks. Give its `tasks:` at least one task.";

fn graph_refusal(name: &str, rows: &str, code: &str, primary: &str, trails: &[&[&str]]) {
    let fixture = competing_writers(name, rows, true, &[]);
    assert_primary_code(&fixture, code, primary);
    assert_graph_rows(&fixture, trails);
}

fn assert_graph_rows(fixture: &CliProcessFixture, trails: &[&[&str]]) {
    let report = report(fixture, 2);
    let errors = errors(&report);
    assert_eq!(errors.len(), trails.len(), "{report:#}");
    for (row, trail) in errors.into_iter().zip(trails) {
        assert_trail(row, trail);
        let message = row["message"].as_str().unwrap().replace("\\`", "`");
        if *trail == ["broken"] {
            assert!(message.contains(BROKEN_GROUP_CAUSE), "{message}");
        } else {
            assert!(message.contains("write back") && message.contains("child.md"), "{message}");
        }
    }
}

#[test]
fn earlier_deferred_collision_beats_a_later_graph_refusal() {
    graph_refusal("collision-before-graph", &format!("{PARALLEL}{BROKEN_GROUP}{REGISTER}"),
        "sequence/conflict", "child.md", &[&["box"], &["broken"]]);
}

#[test]
fn earlier_graph_refusal_beats_a_later_proven_collision() {
    graph_refusal("graph-before-collision", &format!("{BROKEN_GROUP}{PARALLEL}{REGISTER}"),
        "sequence/invalid-type", BROKEN_GROUP_CAUSE, &[&["broken"], &["box"]]);
}

#[test]
fn earlier_unregistered_candidate_leaves_the_graph_refusal_primary() {
    graph_refusal("unregistered-before-graph", &format!("{PARALLEL}{BROKEN_GROUP}"),
        "sequence/invalid-type", BROKEN_GROUP_CAUSE, &[&["broken"]]);
}

#[test]
fn dynamic_plan_registrations_settle_earlier_collisions_before_a_graph_refusal() {
    let fixture = competing_writers("dynamic-collision-before-graph", "", true, &[
        ("seq.yaml", workflow(&format!("rows:\n{PARALLEL}{BROKEN_GROUP}{REGISTER}sequence: '{{{{ rows }}}}'\n{CAUSE}"))),
    ]);
    assert_primary(&fixture, "child.md");
    assert_graph_rows(&fixture, &[&["box"], &["broken"]]);
}

#[test]
fn referenced_rows_keep_discovered_registrations_before_a_graph_refusal() {
    let fixture = competing_writers("referenced-rows-collision-before-graph", "", true, &[
        ("seq.yaml", workflow(&format!("sequence: './steps.yaml -> rows'\n{CAUSE}"))),
        ("steps.yaml", format!("rows:\n{PARALLEL}{BROKEN_GROUP}{REGISTER}")),
    ]);
    assert_primary(&fixture, "child.md");
    assert_graph_rows(&fixture, &[&["box"], &["broken"]]);
}

#[test]
fn overlapping_nested_groups_report_their_own_cross_leg_collisions() {
    let foreign_leg = "  - {name: outsider, sequence: './child.md -> rows'}\n";
    let rows = format!("  - name: enclosing\n    group:\n      tasks:\n{}{REGISTER}", indent(&format!("{PARALLEL}{foreign_leg}"), 6));
    let fixture = competing_writers("inner-and-outer-collisions", &rows, true, &[]);
    assert_primary(&fixture, "left, right");
    assert_collisions(&fixture, &[
        (&["enclosing"], "child.md", "box", "outsider"),
        (&["enclosing", "box"], "child.md", "left", "right"),
    ]);
}

fn retry_with_edited_registration(name: &str, body_tasks: &str) {
    let fields = format!("ready: false
failure:
  - set_frontmatter: [child.md, prompt, '{INLINE}']
  - retry: {{max_attempts: 1, with: {{ready: true}}}}
sequence:
{body_tasks}  - name: gate
    sequence: []
    start: [{{when: '!ready', then: [{{error: not-ready}}]}}]
");
    let fixture = stage(name, &[
        ("seq.yaml", workflow(&fields)),
        ("child.md", doc(ROWS, BODY)),
    ]);
    let live = sequence(&fixture, &["--silent"]);
    assert_eq!(live.status.code(), Some(0), "{live:?}");
    for index in 1..=6 {
        assert_eq!(launch(&fixture, index).trim(), BODY, "{live:?}");
    }
    assert_no_launch(&fixture, 7);
    assert!(fs::read_to_string(fixture.cwd().join("child.md")).unwrap().contains(INLINE));
}

#[test]
fn root_retry_keeps_earlier_chained_registration() {
    retry_with_edited_registration("retry-earlier-registration", &format!("{REGISTER}{PARALLEL}"));
}

#[test]
fn root_retry_keeps_later_chained_registration() {
    retry_with_edited_registration("retry-later-registration", &format!("{PARALLEL}{REGISTER}"));
}

fn assert_registration_report(fixture: &CliProcessFixture, refusal: &str, has_first: bool) -> Value {
    let report = report(fixture, 2);
    let rows = errors(&report);
    let messages: Vec<_> = rows.iter().map(|row| row["message"].as_str().unwrap()).collect();
    for (target, expected, trail) in [
        ("child.md", usize::from(has_first), &["box"][..]),
        ("second.md", 1, &["second"][..]),
    ] {
        let matches: Vec<_> = rows.iter().zip(&messages).filter_map(|(row, message)| {
            (message.contains("write back") && message.contains(target)).then_some(*row)
        }).collect();
        assert_eq!(matches.len(), expected, "{report:#}");
        for row in matches {
            assert_trail(row, trail);
        }
    }
    if !refusal.is_empty() {
        // A lifecycle template names the refused key only in its typed
        // `property`, which the title carries.
        assert!(rows.iter().zip(&messages).any(|(row, message)| message.contains(refusal)
            || row["detail"]["property"].as_str().is_some_and(|property| property.contains(refusal))), "{report:#}");
    }
    report
}

#[test]
fn a_rejected_group_cannot_register_the_earlier_write_back() {
    let registering = "  - {name: registering, group: {max_parallel: 0, tasks: [{name: writer, prompt: ./child.md}]}}\n";
    let fixture = competing_writers("rejected-group-collision", &format!("{PARALLEL}{registering}{SECOND_PARALLEL}"), true, &[]);
    assert_primary_code(&fixture, "sequence/invalid-type", "max_parallel");
    assert_registration_report(&fixture, "max_parallel", false);
}

#[test]
fn a_group_with_a_failed_start_cannot_register_the_earlier_write_back() {
    let registering = "  - name: registering
    group:
      start:
        - shell: 'echo {{ err.message }}'
      tasks: [{name: writer, prompt: ./child.md}]
";
    let fixture = competing_writers("group-start-collision", &format!("{PARALLEL}{registering}{SECOND_PARALLEL}"), true, &[]);
    assert_primary_code(&fixture, "expression/not-allowed", "err");
    assert_registration_report(&fixture, "err", false);
}

const REGISTER_GROUP: &str = "  - name: registering
    group:
      max_parallel: 0
      tasks: [{name: writer, prompt: ./child.md}]
";

#[allow(clippy::too_many_arguments)]
fn registration_admission_coded(
    name: &str,
    rows: &str,
    files: &[(&str, String)],
    code: &str,
    refusal: &str,
    refusal_trail: &[&str],
    primary: &str,
    has_first: bool,
) {
    let fixture = competing_writers(name, rows, true, files);
    assert_primary_code(&fixture, code, primary);
    assert_admission_report(&fixture, refusal, refusal_trail, has_first);
}

/// The dry report of an admission case: which write-backs registered, and
/// the refused row's trail and, for a referenced file, its property.
fn assert_admission_report(fixture: &CliProcessFixture, refusal: &str, refusal_trail: &[&str], has_first: bool) {
    let report = assert_registration_report(fixture, refusal, has_first);
    if !refusal.is_empty() {
        let row = errors(&report).into_iter()
            .find(|row| row["message"].as_str().unwrap().contains(refusal))
            .unwrap_or_else(|| panic!("{report:#}"));
        assert_trail(row, refusal_trail);
        if let Some(file) = refusal_trail.last().filter(|label| label.ends_with(".yaml")) {
            let leaf = row["trail"].as_array().unwrap().last().unwrap();
            assert!(leaf["property"].as_str().is_some_and(|path| path.ends_with(refusal)), "{row:#}");
            let source = leaf["file"].as_str().map(std::path::Path::new)
                .and_then(|path| path.file_name()).and_then(|name| name.to_str());
            assert_eq!(source, Some(*file), "{row:#}");
        }
    }
}

macro_rules! registration_admission_cases {
    ($($name:ident: $rows:expr, $files:expr => $code:literal, $refusal:expr, $trail:expr, $primary:expr, $has_first:expr;)*) => {$(
        #[test]
        fn $name() {
            registration_admission_coded(stringify!($name), &$rows, &$files, $code, $refusal, $trail, $primary, $has_first);
        }
    )*};
}

registration_admission_cases! {
    valid_group_registers_earlier_candidate:
        format!("{PARALLEL}{}{SECOND_PARALLEL}", REGISTER_GROUP.replace("0", "1")), []
        => "sequence/conflict", "", &[], "child.md", true;
    empty_null_group_capacity_is_unlimited:
        format!("{PARALLEL}{}{SECOND_PARALLEL}", REGISTER_GROUP.replace("0", "")), []
        => "sequence/conflict", "", &[], "child.md", true;
    reserved_group_variable_does_not_register:
        format!("{PARALLEL}{}{SECOND_PARALLEL}", REGISTER_GROUP.replace("max_parallel: 0", "variables: {legs: x}")), []
        => "sequence/invalid-type", "`variables` names `legs`, which the executor reserves", &["registering"], "`variables` names `legs`, which the executor reserves", false;
    graph_refusal_before_groups_stays_primary:
        format!("{REGISTER_GROUP}{PARALLEL}{SECOND_PARALLEL}"), []
        => "sequence/invalid-type", "max_parallel", &["registering"], "max_parallel", false;
    later_rejected_registration_leaves_second_group_primary:
        format!("{PARALLEL}{SECOND_PARALLEL}{REGISTER_GROUP}"), []
        => "sequence/conflict", "max_parallel", &["registering"], "second.md", false;
    independent_registration_after_rejected_group_restores_first_collision:
        format!("{PARALLEL}{REGISTER_GROUP}{SECOND_PARALLEL}{REGISTER}"), []
        => "sequence/conflict", "max_parallel", &["registering"], "child.md", true;
    unrelated_registration_leaves_second_group_primary:
        format!("{PARALLEL}{SECOND_PARALLEL}{}", REGISTER.replace("./child.md", "./second.md")), []
        => "sequence/conflict", "", &[], "second.md", false;
    referenced_registering_group_respects_capacity:
        format!("{PARALLEL}  - {{name: registering, group: ./register.yaml}}\n{SECOND_PARALLEL}"),
        [("register.yaml", "kind: group\nname: writer\nmax_parallel: 0\ntasks: [{name: writer, prompt: ./child.md}]\n".into())]
        => "sequence/invalid-type", "max_parallel", &["registering", "register.yaml"], "max_parallel", false;
    admitted_referenced_group_registers:
        format!("{PARALLEL}  - {{name: registering, group: ./register.yaml}}\n{SECOND_PARALLEL}"),
        [("register.yaml", "kind: group\nname: writer\nmax_parallel: 1\ntasks: [{name: writer, prompt: ./child.md}]\n".into())]
        => "sequence/conflict", "", &[], "child.md", true;
    rejected_selected_catalog_group_does_not_register:
        format!("{PARALLEL}  - {{name: registering, group: writer@./groups.yaml}}\n{SECOND_PARALLEL}"),
        [("groups.yaml", "kind: group-catalog\ngroups:\n  - name: other\n    tasks: [{name: writer, prompt: ./child.md}]\n  - name: writer\n    max_parallel: 0\n    tasks: [{name: writer, prompt: ./child.md}]\n".into())]
        => "sequence/invalid-type", "max_parallel", &["registering", "groups.yaml"], "max_parallel", false;
    admitted_selected_catalog_group_registers:
        format!("{PARALLEL}  - {{name: registering, group: writer@./groups.yaml}}\n{SECOND_PARALLEL}"),
        [("groups.yaml", "kind: group-catalog\ngroups:\n  - name: writer\n    max_parallel: 1\n    tasks: [{name: writer, prompt: ./child.md}]\n".into())]
        => "sequence/conflict", "", &[], "child.md", true;
    rejected_group_of_referenced_sequence_does_not_register:
        format!("{PARALLEL}  - {{name: enclosing, sequence: ./register.yaml}}\n{SECOND_PARALLEL}"),
        [("register.yaml", format!("kind: sequence\nsequence:\n{REGISTER_GROUP}"))]
        => "sequence/invalid-type", "max_parallel", &["enclosing", "registering"], "max_parallel", false;
    rejected_group_of_inline_sequence_does_not_register:
        format!("{PARALLEL}  - name: enclosing\n    sequence:\n{}{SECOND_PARALLEL}", indent(REGISTER_GROUP, 4)), []
        => "sequence/invalid-type", "max_parallel", &["enclosing", "registering"], "max_parallel", false;
    rejected_group_of_group_leg_does_not_register:
        format!("{PARALLEL}  - name: enclosing\n    group:\n      tasks:\n{}{SECOND_PARALLEL}", indent(REGISTER_GROUP, 6)), []
        => "sequence/invalid-type", "max_parallel", &["enclosing", "registering"], "max_parallel", false;
    rejected_group_from_selected_rows_does_not_register:
        String::new(),
        [("seq.yaml", workflow(&format!("sequence: './steps.yaml -> rows'\n{CAUSE}"))),
         ("steps.yaml", format!("rows:\n{PARALLEL}{REGISTER_GROUP}{SECOND_PARALLEL}"))]
        => "sequence/invalid-type", "max_parallel", &["registering"], "max_parallel", false;
    rejected_group_from_whole_root_reference_does_not_register:
        String::new(),
        [("seq.yaml", workflow(&format!("sequence: './steps.yaml'\n{CAUSE}"))),
         ("steps.yaml", format!("kind: sequence\nsequence:\n{PARALLEL}{REGISTER_GROUP}{SECOND_PARALLEL}"))]
        => "sequence/invalid-type", "max_parallel", &["registering"], "max_parallel", false;
    rejected_group_from_expression_rows_does_not_register:
        String::new(),
        [("seq.yaml", workflow(&format!("rows:\n{PARALLEL}{REGISTER_GROUP}{SECOND_PARALLEL}sequence: '{{{{ rows }}}}'\n{CAUSE}")))]
        => "sequence/invalid-type", "max_parallel", &["registering"], "max_parallel", false;
    valid_group_from_expression_rows_registers:
        String::new(),
        [("seq.yaml", workflow(&format!("rows:\n{PARALLEL}{}{SECOND_PARALLEL}sequence: '{{{{ rows }}}}'\n{CAUSE}", REGISTER_GROUP.replace("0", "1"))))]
        => "sequence/conflict", "", &[], "child.md", true;
}

/// A standalone task file whose group refuses `max_parallel: 0`. The live
/// and dry routes are separate tests because each needs its own run and the
/// two are independent: the live verdict is not the dry run's oracle here.
fn rejected_standalone_task_group(name: &str) -> CliProcessFixture {
    competing_writers(
        name,
        &format!("{PARALLEL}  - {{name: enclosing, task: ./register.yaml}}\n{SECOND_PARALLEL}"),
        true,
        &[("register.yaml", "kind: task\ngroup:\n  max_parallel: 0\n  tasks: [{name: writer, prompt: ./child.md}]\n".into())],
    )
}

#[test]
fn rejected_standalone_task_group_live_refuses() {
    let fixture = rejected_standalone_task_group("rejected-standalone-task-group-live");
    assert_primary_code(&fixture, "sequence/invalid-type", "max_parallel");
}

#[test]
fn rejected_standalone_task_group_dry_does_not_register() {
    let fixture = rejected_standalone_task_group("rejected-standalone-task-group-dry");
    assert_admission_report(&fixture, "max_parallel", &["enclosing", "register.yaml"], false);
}

const LEG_NAME_REFUSAL: &str = "Task 1 of the group has no usable `name`: a name is text that is not empty.";

macro_rules! rejected_leg_names {
    ($($name:ident: $field:expr;)*) => {$(
        #[test]
        fn $name() {
            let group = format!("  - name: registering\n    group:\n      tasks:\n        - {{{}prompt: ./child.md}}\n", $field);
            let fixture = competing_writers(stringify!($name), &format!("{PARALLEL}{group}{SECOND_PARALLEL}"), true, &[]);
            assert_primary_code(&fixture, "sequence/invalid-type", LEG_NAME_REFUSAL);
            let report = assert_registration_report(&fixture, LEG_NAME_REFUSAL, false);
            let refused = errors(&report).into_iter().find(|row| row["detail"]["rule"] == "group_leg_name_missing").unwrap_or_else(|| panic!("{report:#}"));
            assert_eq!(refused["detail"]["item"], 1, "{refused:#}");
        }
    )*};
}

rejected_leg_names! {
    absent_leg_name_cannot_register: "";
    null_leg_name_cannot_register: "name: null, ";
    numeric_leg_name_cannot_register: "name: 5, ";
    empty_leg_name_cannot_register: "name: '', ";
    whitespace_leg_name_cannot_register: "name: '  ', ";
}

registration_admission_cases! {
    rejected_duplicate_leg_cannot_register:
        format!("{PARALLEL}  - name: registering\n    group:\n      tasks:\n        - {{name: same, prompt: ./second.md}}\n        - {{name: same, prompt: ./child.md}}\n{SECOND_PARALLEL}"), []
        => "sequence/invalid-type", "Task 2 of the group repeats the name `same`.", &["registering", "same"], "Task 2 of the group repeats the name `same`.", false;
    admitted_first_leg_can_register_beside_a_duplicate:
        format!("{PARALLEL}  - name: registering\n    group:\n      tasks:\n        - {{name: same, prompt: ./child.md}}\n        - {{name: same, prompt: ./second.md}}\n{SECOND_PARALLEL}"), []
        => "sequence/conflict", "Task 2 of the group repeats the name `same`.", &["registering", "same"], "child.md", true;
    distinct_leg_names_register_both_prompts:
        format!("{PARALLEL}  - name: registering\n    group:\n      tasks:\n        - {{name: first, prompt: ./second.md}}\n        - {{name: same, prompt: ./child.md}}\n{SECOND_PARALLEL}"), []
        => "sequence/conflict", "", &[], "child.md", true;
    inline_sequence_without_its_schema_cannot_register:
        format!("{PARALLEL}  - name: registering\n    $schema: ./missing.yaml\n    sequence: [{{name: writer, prompt: ./child.md}}]\n{SECOND_PARALLEL}"), []
        => "schema/missing-file", "missing.yaml", &["registering"], "missing.yaml", false;
    inline_sequence_with_a_malformed_schema_cannot_register:
        format!("{PARALLEL}  - name: registering\n    $schema: ./broken.yaml\n    sequence: [{{name: writer, prompt: ./child.md}}]\n{SECOND_PARALLEL}"),
        [("broken.yaml", "required-key: 'string(invalid('".into())]
        => "schema/malformed", "schema", &["registering"], "schema", false;
    inline_sequence_state_admits_valid_registration_beside_a_refused_row:
        format!("{PARALLEL}  - name: registering\n    $state: {{needed: 'string(required)'}}\n    sequence:\n      - {{name: writer, prompt: ./child.md, needed: yes}}\n      - {{name: sibling, prompt: ./second.md}}\n{SECOND_PARALLEL}"), []
        => "sequence/conflict", "needed", &["registering", "sibling"], "child.md", true;
    inline_sequence_schema_and_state_admit_valid_registration:
        format!("{PARALLEL}  - name: registering\n    $schema: {{tag: 'string'}}\n    $state: {{needed: 'string(required)'}}\n    sequence: [{{name: writer, prompt: ./child.md, needed: yes}}]\n{SECOND_PARALLEL}"), []
        => "sequence/conflict", "", &[], "child.md", true;
}

/// An inline container's `$state` is the shared list renderer's: an
/// unloadable declaration and its refused row retain typed classifications.
#[test]
fn inline_sequence_without_its_state_cannot_register() {
    registration_admission_coded(
        "inline_sequence_without_its_state_cannot_register",
        &format!("{PARALLEL}  - name: registering\n    $state: ./missing.yaml\n    sequence: [{{name: writer, prompt: ./child.md}}]\n{SECOND_PARALLEL}"),
        &[],
        "schema/missing-file",
        "missing.yaml", &["registering"], "missing.yaml", false,
    );
}

#[test]
fn inline_sequence_state_rejects_only_the_invalid_rows_registration() {
    registration_admission_coded(
        "inline_sequence_state_rejects_only_the_invalid_rows_registration",
        &format!("{PARALLEL}  - name: registering\n    $state: {{needed: 'string(required)'}}\n    sequence:\n      - {{name: writer, prompt: ./child.md}}\n      - {{name: sibling, prompt: ./second.md, needed: yes}}\n{SECOND_PARALLEL}"),
        &[],
        "list/invalid-value",
        "needed", &["registering", "writer"], "needed", false,
    );
}

#[test]
fn inline_lifecycle_shape_is_refused_before_the_graph() {
    let registering = REGISTER_GROUP.replace("max_parallel: 0", "start: 5");
    let fixture = competing_writers("early-lifecycle-collision", &format!("{PARALLEL}{registering}{SECOND_PARALLEL}"), true, &[]);
    assert_live_refusal(&fixture, "A lifecycle event takes a list of actions or a dictionary of verbs, and a number is written.");
    assert!(!fixture.cwd().join("cause.log").exists());
    assert_registration_report(&fixture, "start", false);
}

#[test]
fn an_invalid_loop_cap_is_refused_before_collision_selection() {
    let registering = REGISTER_GROUP.replace("max_parallel: 0", "loop: {while: 'true', max: 0}");
    let fixture = competing_writers("early-loop-collision", &format!("{PARALLEL}{registering}{SECOND_PARALLEL}"), true, &[]);
    assert_live_refusal(&fixture, "`max` is 0, and a loop runs at least one pass. Set it to 1 or more.");
    assert!(!fixture.cwd().join("cause.log").exists());
    assert_registration_report(&fixture, "max", false);
}


#[test]
fn removed_external_group_grammar_does_not_register() {
    let rows = format!("{PARALLEL}  - {{name: registering, group: ./register.yaml}}\n{SECOND_PARALLEL}");
    let file = "kind: group\nname: writer\nexecution: parallel\ntasks: [{name: writer, prompt: ./child.md}]\n";
    let fixture = competing_writers("removed-group-grammar-collision", &rows, true, &[("register.yaml", file.into())]);
    assert_primary_code(&fixture, "lifecycle/removed", "`execution` is no longer a key of a group, and a sequence that uses it does not run.");
    let report = assert_registration_report(&fixture, "execution", false);
    let removed = errors(&report).into_iter().find(|row| row["code"] == "parameters/removed").unwrap();
    assert_trail(removed, &["registering"]);
}

registration_admission_cases! {
    admitted_standalone_task_group_registers:
        format!("{PARALLEL}  - {{name: enclosing, task: ./register.yaml}}\n{SECOND_PARALLEL}"),
        [("register.yaml", "kind: task\ngroup:\n  max_parallel: 1\n  tasks: [{name: writer, prompt: ./child.md}]\n".into())]
        => "sequence/conflict", "", &[], "child.md", true;
    admitted_group_of_referenced_sequence_registers:
        format!("{PARALLEL}  - {{name: enclosing, sequence: ./register.yaml}}\n{SECOND_PARALLEL}"),
        [("register.yaml", format!("kind: sequence\nsequence:\n{}", REGISTER_GROUP.replace("0", "1")))]
        => "sequence/conflict", "", &[], "child.md", true;
    admitted_group_of_inline_sequence_registers:
        format!("{PARALLEL}  - name: enclosing\n    sequence:\n{}{SECOND_PARALLEL}", indent(&REGISTER_GROUP.replace("0", "1"), 4)), []
        => "sequence/conflict", "", &[], "child.md", true;
    admitted_group_of_group_leg_registers:
        format!("{PARALLEL}  - name: enclosing\n    group:\n      tasks:\n{}{SECOND_PARALLEL}", indent(&REGISTER_GROUP.replace("0", "1"), 6)), []
        => "sequence/conflict", "", &[], "child.md", true;
    admitted_group_from_selected_rows_registers:
        String::new(),
        [("seq.yaml", workflow(&format!("sequence: './steps.yaml -> rows'\n{CAUSE}"))),
         ("steps.yaml", format!("rows:\n{PARALLEL}{}{SECOND_PARALLEL}", REGISTER_GROUP.replace("0", "1")))]
        => "sequence/conflict", "", &[], "child.md", true;
    admitted_group_from_whole_root_reference_registers:
        String::new(),
        [("seq.yaml", workflow(&format!("sequence: './steps.yaml'\n{CAUSE}"))),
         ("steps.yaml", format!("kind: sequence\nsequence:\n{PARALLEL}{}{SECOND_PARALLEL}", REGISTER_GROUP.replace("0", "1")))]
        => "sequence/conflict", "", &[], "child.md", true;
}

#[test]
fn inline_sequences_with_invalid_lifecycle_shapes_cannot_register() {
    let registering = "  - {name: registering, start: 5, sequence: [{name: writer, prompt: ./child.md}]}\n";
    let fixture = competing_writers("early-sequence-lifecycle-collision", &format!("{PARALLEL}{registering}{SECOND_PARALLEL}"), true, &[]);
    assert_live_refusal(&fixture, "A lifecycle event takes a list of actions or a dictionary of verbs, and a number is written.");
    assert!(!fixture.cwd().join("cause.log").exists());
    assert_registration_report(&fixture, "start", false);
}

const STEP_DATA: &str = "parameters/invalid-value";

/// The remedy paragraph a selection-key finding's template writes for its
/// typed `placement`, in the sentence case the record's hint used.
fn step_remedy(row: &Value) -> String {
    let message = row["message"].as_str().unwrap();
    let remedy = message.split("\n\n").find(|paragraph| paragraph.starts_with("To choose") || paragraph.starts_with("Remove"))
        .unwrap_or_else(|| panic!("no remedy: {row:#}"));
    let mut text = remedy.trim_end_matches('.').to_string();
    text.replace_range(..1, &text[..1].to_lowercase());
    text
}
const UNRESOLVED_PROVIDER: &str = "agent/missing";

fn findings_with_code<'a>(envelope: &'a Value, code: &str) -> Vec<&'a Value> {
    envelope["diagnostics"].as_array().unwrap().iter().filter(|row| row["code"] == code).collect()
}

fn selection_data_sites(report: &Value) -> Vec<(&str, &str, u64, u64)> {
    findings_with_code(report, STEP_DATA).iter().map(|row| {
        let frame = row["trail"].as_array().unwrap().last().unwrap();
        (
            frame["label"].as_str().unwrap(),
            frame["property"].as_str().unwrap(),
            row["location"]["line"].as_u64().unwrap_or(0),
            row["location"]["column"].as_u64().unwrap_or(0),
        )
    }).collect()
}

#[test]
fn selection_data_locates_template_keys_and_row_overrides() {
    let fixture = stage("root-template-selection-data", &[
        ("seq.yaml", "# Selection data\ntemplate:\n  shell: echo ok\n  agent: goose\n  model: custom\nsequence:\n  - name: supplied\n  - name: authored\n    agent: opencode\n    model: row-model\n".into()),
    ]);
    crate::common::write_shell_permissions(fixture.home(), "exact echo ok");
    let value = report(&fixture, 1);
    assert!(errors(&value).is_empty(), "{value:#}");
    assert_eq!(selection_data_sites(&value), [
        ("supplied", "template.agent", 4, 3),
        ("supplied", "template.model", 5, 3),
        ("authored", "sequence[1].agent", 9, 5),
        ("authored", "sequence[1].model", 10, 5),
    ]);
}

#[test]
fn selection_data_uses_the_nested_lists_own_template() {
    let fixture = stage("nested-template-selection-data", &[
        ("seq.yaml", "# Selection data\ntemplate:\n  model: root-model\nsequence:\n  - name: outer\n    template:\n      shell: echo ok\n      agent: goose\n    sequence:\n      - name: inner\n        model: row-model\n".into()),
    ]);
    crate::common::write_shell_permissions(fixture.home(), "exact echo ok");
    let value = report(&fixture, 1);
    assert!(errors(&value).is_empty(), "{value:#}");
    assert_eq!(selection_data_sites(&value), [
        ("outer", "template.model", 3, 3),
        ("inner", "sequence[0].template.agent", 8, 7),
        ("inner", "sequence[0].sequence[0].model", 11, 9),
    ]);
    assert_trail(findings_with_code(&value, STEP_DATA)[1], &["outer", "inner"]);
}

#[test]
fn selection_data_locates_the_referenced_formal_yaml_template() {
    let fixture = stage("formal-yaml-template-selection-data", &[
        ("seq.md", doc("sequence: ./child.yaml\n", "")),
        ("child.yaml", "kind: sequence\ntemplate:\n  shell: echo ok\n  model: custom\nsequence: [{name: effect}]\n".into()),
    ]);
    crate::common::write_shell_permissions(fixture.home(), "exact echo ok");
    let value = report(&fixture, 1);
    assert!(errors(&value).is_empty(), "{value:#}");
    assert_eq!(selection_data_sites(&value), [("effect", "template.model", 4, 3)]);
    assert!(findings_with_code(&value, STEP_DATA)[0]["location"]["file"].as_str().unwrap().ends_with("child.yaml"), "{value:#}");
}

const PROMPT_SELECTION_TEMPLATE: &str = "template:\n  prompt: ./prompt.md\n  agent: goose\nsequence:\n  - name: supplied\n";

#[test]
fn selection_data_locates_the_template_in_live_advice() {
    let fixture = stage("live-template-selection-data", &[
        ("seq.yaml", workflow(PROMPT_SELECTION_TEMPLATE)),
        ("prompt.md", "Hi.\n".into()),
    ]);
    let live = sequence(&fixture, &[]);
    assert_eq!(live.status.code(), Some(0), "{live:?}");
    assert!(crate::common::marks_in(fixture.cwd(), &String::from_utf8_lossy(&live.stderr), "seq.yaml:5:3"), "{live:?}");
    assert_eq!(launch(&fixture, 1).trim(), "Hi.");
}

#[test]
fn selection_data_locates_the_template_in_failed_preflight() {
    let fixture = stage("blocked-template-selection-data", &[
        ("seq.yaml", workflow(&format!("{PROMPT_SELECTION_TEMPLATE}  - name: missing\n    prompt: ./missing.md\n"))),
        ("prompt.md", "Hi.\n".into()),
    ]);
    let live = sequence(&fixture, &[]);
    assert_eq!(live.status.code(), Some(1), "{live:?}");
    let stderr = String::from_utf8_lossy(&live.stderr);
    assert_eq!(crate::common::marks(&stderr, "seq.yaml:5:3", &fs::read_to_string(fixture.cwd().join("seq.yaml")).unwrap()), 2, "{stderr}");
    assert_no_launch(&fixture, 1);
}

#[test]
fn selection_data_on_a_prompt_uses_its_own_mapping_and_preserves_a_quoted_model() {
    let source = |keys: &str| workflow(&format!("sequence:\n  - name: ask\n    prompt: ./prompt.md\n{keys}"));
    let fixture = stage("prompt-selection-data", &[
        ("seq.yaml", source("    agent: goose\n    model: 'vendor: custom'\n")),
        ("prompt.md", "Hi.\n".into()),
    ]);
    for agent in ["goose", "'goose'"] {
        fs::write(fixture.cwd().join("seq.yaml"), source(&format!("    agent: {agent}\n    model: 'vendor: custom'\n"))).unwrap();
        let value = report(&fixture, 1);
        assert!(errors(&value).is_empty(), "{value:#}");
        let hints: Vec<_> = findings_with_code(&value, STEP_DATA).into_iter().map(step_remedy).collect();
        assert_eq!(hints, [
            "to choose the provider, set `agent:` in the task's `with:` or provide a fallback in `default-values:`",
            "to choose the model, set `model:` in the task's `with:` or provide a fallback in `default-values:`",
        ]);
    }
    fs::write(fixture.cwd().join("seq.yaml"), source("    with: {agent: goose, model: 'vendor: custom'}\n")).unwrap();
    assert!(findings_with_code(&report(&fixture, 0), STEP_DATA).is_empty());
}

#[test]
fn selection_data_on_body_points_to_its_document() {
    let root = |extra: &str| doc(&format!("sequence:\n  - name: body\n{extra}"), BODY);
    let fixture = stage("body-selection-data", &[("seq.md", root("    agent: goose\n    model: 'custom'\n"))]);
    for agent in ["goose", "'goose'"] {
        fs::write(fixture.cwd().join("seq.md"), root(&format!("    agent: {agent}\n    model: 'custom'\n"))).unwrap();
        let value = report(&fixture, 2);
        let hints: Vec<_> = findings_with_code(&value, STEP_DATA).into_iter().map(step_remedy).collect();
        assert_eq!(hints, [
            "to choose the provider, set `agent:` in the frontmatter of the document this step composes",
            "to choose the model, set `model:` in the frontmatter of the document this step composes",
        ]);
        let unresolved = findings_with_code(&value, UNRESOLVED_PROVIDER);
        assert_eq!(unresolved.len(), 1, "{value:#}");
        assert_eq!(unresolved[0]["detail"]["document"], "seq.md", "{unresolved:?}");
        assert!(unresolved[0]["message"].as_str().unwrap().contains("Add `agent: <provider>` to `seq.md`"), "{unresolved:?}");
    }
    fs::write(fixture.cwd().join("seq.md"), doc("agent: goose\nmodel: 'custom'\nsequence: [{name: body}]\n", BODY)).unwrap();
    assert!(findings_with_code(&report(&fixture, 0), STEP_DATA).is_empty());
}

#[test]
fn selection_data_on_an_effect_can_be_removed_when_unused() {
    let source = |keys: &str| workflow(&format!(
        "sequence:\n  - name: shell\n    shell: echo ok\n{keys}  - name: effect\n    side_effect: {{set: {{greeting: hi}}}}\n{keys}",
    ));
    let fixture = stage("effect-selection-data", &[("seq.yaml", source("    agent: 'goose'\n    model: 'custom'\n"))]);
    crate::common::write_shell_permissions(fixture.home(), "exact echo ok");
    let value = report(&fixture, 1);
    let rows = findings_with_code(&value, STEP_DATA);
    assert_eq!(rows.len(), 4, "{value:#}");
    for (index, label) in ["shell", "effect"].into_iter().enumerate() {
        for (offset, key) in ["agent", "model"].into_iter().enumerate() {
            let row = rows[index * 2 + offset];
            assert_trail(row, &[label]);
            assert_eq!(step_remedy(row), format!("remove `{key}:` if the sequence does not read `seq.{key}`"));
        }
    }
    fs::write(fixture.cwd().join("seq.yaml"), source("")).unwrap();
    assert!(findings_with_code(&report(&fixture, 0), STEP_DATA).is_empty());
}

/// Every container kind whose rows hold one prompt: `keys` go on each
/// container row and `overlay` on each child prompt task. Each case stages
/// its final files once, so a test is one spawn.
fn container_selection(name: &str, keys: &str, overlay: &str) -> CliProcessFixture {
    let seq = workflow(&format!(
        "sequence:
  - name: inline-group
    group: {{tasks: [{{name: leg, prompt: ./prompt.md{overlay}}}]}}
{keys}  - name: group-file
    group: ./group.yaml
{keys}  - name: catalog
    group: chosen@./catalog.yaml
{keys}  - name: inline-sequence
    sequence: [{{name: child, prompt: ./prompt.md{overlay}}}]
{keys}  - name: sequence-file
    sequence: ./child.yaml
{keys}  - name: task-container
    task: ./container.yaml
{keys}",
    ));
    stage(name, &[
        ("group.yaml", format!("kind: group\ntasks: [{{name: leg, prompt: ./prompt.md{overlay}}}]\n")),
        ("catalog.yaml", format!("kind: group-catalog\ngroups: [{{name: chosen, tasks: [{{name: leg, prompt: ./prompt.md{overlay}}}]}}]\n")),
        ("child.yaml", format!("# Executable fixture\nsequence: [{{name: child, prompt: ./prompt.md{overlay}}}]\n")),
        ("container.yaml", format!("kind: task\nsequence: [{{name: child, prompt: ./prompt.md{overlay}}}]\n")),
        ("prompt.md", "Hi.\n".into()),
        ("seq.yaml", seq),
    ])
}

#[test]
fn selection_data_on_containers_points_to_the_child_prompt() {
    let fixture = container_selection("container-selection-data", "    agent: goose\n    model: custom\n", "");
    let value = report(&fixture, 1);
    assert!(errors(&value).is_empty(), "{value:#}");
    let rows = findings_with_code(&value, STEP_DATA);
    let labels = ["inline-group", "group-file", "catalog", "inline-sequence", "sequence-file", "task-container"];
    assert_eq!(rows.len(), labels.len() * 2, "{value:#}");
    for (index, label) in labels.into_iter().enumerate() {
        for (offset, (noun, key)) in [("provider", "agent"), ("model", "model")].into_iter().enumerate() {
            let row = rows[index * 2 + offset];
            assert_trail(row, &[label]);
            assert_eq!(step_remedy(row), format!("to choose the {noun}, put `{key}:` in the `with:` of the child prompt task that needs it"));
        }
    }
}

/// The correction the warning above advises: the same containers with the
/// selection moved into each child prompt's `with:` report no selection data.
#[test]
fn selection_data_in_child_prompt_overrides_is_accepted() {
    let fixture = container_selection("container-selection-overrides", "", ", with: {agent: goose, model: custom}");
    assert!(findings_with_code(&report(&fixture, 0), STEP_DATA).is_empty());
}

fn reference_source(agent: &str, suffix: &str) -> String {
    format!("# Selection data\nsequence:\n  - name: ask\n    task: ./review.yaml\n    agent: {agent}\n{suffix}")
}

#[test]
fn a_referenced_prompt_uses_the_terminal_task_file_in_all_reports() {
    let fixture = stage("reference-selection-data", &[
        ("seq.yaml", reference_source("['goose']", "    model: 'vendor: custom'\n")),
        ("review.yaml", "kind: task\ntask: ./terminal.yaml\n".into()),
        ("terminal.yaml", "kind: task\nprompt: ./prompt.md\n".into()),
        ("prompt.md", "Hi.\n".into()),
    ]);
    let location = "`with:` beside `prompt:` in `terminal.yaml`";
    let value = report(&fixture, 2);
    let rows = findings_with_code(&value, STEP_DATA);
    assert_eq!(rows.len(), 2, "{value:#}");
    assert_trail(rows[0], &["ask"]);
    assert_eq!(rows[0]["location"]["line"], 5);
    assert_eq!(rows[0]["location"]["column"], 5);
    assert_eq!(step_remedy(rows[0]), format!("to choose the provider, set `agent:` in {location}"));
    assert_eq!(step_remedy(rows[1]), format!("to choose the model, set `model:` in {location}"));
    let unresolved = findings_with_code(&value, UNRESOLVED_PROVIDER);
    assert_eq!(unresolved.len(), 1, "{value:#}");
    assert_eq!(unresolved[0]["detail"]["step_agent"], "movable");
    assert_eq!(unresolved[0]["detail"]["inputs_file"], "terminal.yaml");
    assert!(
        unresolved[0]["message"].as_str().unwrap().contains(&format!("Move `agent:` and its value into {location}, or run with `--provider goose`")),
        "{unresolved:?}"
    );
    let human = dry(&fixture, &[], 2);
    let human = String::from_utf8_lossy(&human.stderr).split_whitespace().filter(|word| *word != "┃").collect::<Vec<_>>().join(" ");
    assert!(human.contains(location), "{human}");
    assert!(!human.contains("`--provider ["), "{human}");
}

fn live_reference_fixture(name: &str, tail: &str) -> CliProcessFixture {
    stage(name, &[
        ("seq.yaml", workflow(&format!("sequence:\n  - name: ask\n    task: ./review.yaml\n    agent: 'goose'\n{tail}"))),
        ("review.yaml", "kind: task\ntask: ./terminal.yaml\n".into()),
        ("terminal.yaml", "kind: task\nprompt: ./prompt.md\n".into()),
        ("prompt.md", "Hi.\n".into()),
    ])
}

fn assert_live_task_mapping(stderr: &[u8]) {
    let text = String::from_utf8_lossy(stderr);
    let normalized = text.split_whitespace().filter(|word| *word != "┃").collect::<Vec<_>>().join(" ");
    assert!(normalized.contains("`with:` beside `prompt:` in `terminal.yaml`"), "{text}");
}

#[test]
fn a_referenced_prompt_uses_its_mapping_in_live_advice() {
    let fixture = live_reference_fixture("referenced-prompt-live-advice", "");
    let live = sequence(&fixture, &[]);
    assert_eq!(live.status.code(), Some(0), "{live:?}");
    assert_live_task_mapping(&live.stderr);
    assert_eq!(launch(&fixture, 1).trim(), "Hi.");
}

#[test]
fn a_referenced_prompt_uses_its_mapping_in_a_stopped_preflight() {
    let fixture = live_reference_fixture(
        "referenced-prompt-live-refusal",
        "  - name: missing\n    prompt: ./missing.md\n",
    );
    let live = sequence(&fixture, &[]);
    assert_eq!(live.status.code(), Some(1), "{live:?}");
    assert_live_task_mapping(&live.stderr);
    assert_no_launch(&fixture, 1);
}

#[test]
fn an_unreadable_task_reference_offers_no_prompt_mapping() {
    let fixture = stage("missing-referenced-selection-data", &[
        ("seq.yaml", reference_source("goose", "")),
        ("review.yaml", "kind: task\ntask: ./unreadable.yaml\n".into()),
    ]);
    let value = report(&fixture, 2);
    let rows = findings_with_code(&value, STEP_DATA);
    assert_eq!(rows.len(), 1, "{value:#}");
    assert_eq!(step_remedy(rows[0]), "remove `agent:` if the sequence does not read `seq.agent`");
    assert_eq!(errors(&value).len(), 1, "{value:#}");
}

#[test]
fn a_prompt_file_accepts_the_suggested_provider_flag_or_its_own_mapping() {
    let fixture = stage("referenced-provider-list", &[
        ("seq.yaml", reference_source("[goose]", "")),
        ("review.yaml", "kind: task\nprompt: ./prompt.md\n".into()),
        ("prompt.md", "Hi.\n".into()),
    ]);
    let value = report(&fixture, 2);
    let unresolved = findings_with_code(&value, UNRESOLVED_PROVIDER);
    assert_eq!(unresolved.len(), 1, "{value:#}");
    assert_eq!(unresolved[0]["detail"]["suggestion"], "goose", "{value:#}");
    let explicit = dry(&fixture, &["--json", "--provider", "goose"], 1);
    let explicit: Value = serde_json::from_slice(&explicit.stdout).unwrap();
    assert!(errors(&explicit).is_empty(), "{explicit:#}");
    fs::write(fixture.cwd().join("seq.yaml"), "sequence: [{name: ask, task: ./review.yaml}]\n").unwrap();
    fs::write(fixture.cwd().join("review.yaml"), "kind: task\nprompt: ./prompt.md\nwith: {agent: ['goose']}\n").unwrap();
    assert!(findings_with_code(&report(&fixture, 0), UNRESOLVED_PROVIDER).is_empty());
}

#[test]
fn a_referenced_effect_has_no_prompt_mapping() {
    let fixture = stage("referenced-effect-selection-data", &[
        ("seq.yaml", reference_source("'goose'", "    model: custom\n")),
        ("review.yaml", "kind: task\nshell: echo ok\n".into()),
    ]);
    crate::common::write_shell_permissions(fixture.home(), "exact echo ok");
    let value = report(&fixture, 1);
    let rows = findings_with_code(&value, STEP_DATA);
    assert_eq!(rows.len(), 2, "{value:#}");
    assert_eq!(step_remedy(rows[0]), "remove `agent:` if the sequence does not read `seq.agent`");
    assert_eq!(step_remedy(rows[1]), "remove `model:` if the sequence does not read `seq.model`");
    fs::write(fixture.cwd().join("seq.yaml"), "sequence: [{name: ask, task: ./review.yaml}]\n").unwrap();
    assert!(findings_with_code(&report(&fixture, 0), STEP_DATA).is_empty());
}

#[test]
fn a_provider_repair_does_not_recommend_moving_an_invalid_value() {
    let source = |agent: &str| format!("# Selection data\nsequence: [{{name: ask, prompt: ./prompt.md, agent: {agent}}}]\n");
    let fixture = stage("malformed-provider-selection-data", &[
        ("seq.yaml", source("{provider: goose}")),
        ("prompt.md", "Hi.\n".into()),
    ]);
    let value = report(&fixture, 2);
    let rows = findings_with_code(&value, UNRESOLVED_PROVIDER);
    assert_eq!(rows.len(), 1, "{value:#}");
    assert_eq!(rows[0]["detail"]["step_agent"], "unusable");
    assert!(
        rows[0]["message"].as_str().unwrap().contains("Set `agent:` to an installed provider in the task's `with:`, or run with `--provider <provider>`"),
        "{rows:?}"
    );
    fs::write(fixture.cwd().join("seq.yaml"), source("goose")).unwrap();
    let value = report(&fixture, 2);
    let rows = findings_with_code(&value, UNRESOLVED_PROVIDER);
    assert_eq!(rows.len(), 1, "{value:#}");
    assert_eq!((&rows[0]["detail"]["step_agent"], &rows[0]["detail"]["suggestion"]), (&Value::from("movable"), &Value::from("goose")));
    assert!(
        rows[0]["message"].as_str().unwrap().contains("Move `agent:` and its value into the task's `with:`, or run with `--provider goose`"),
        "{rows:?}"
    );
}

#[test]
fn an_ambiguous_task_provider_list_must_be_resolved_at_its_source() {
    let fixture = stage("ambiguous-provider-list", &[
        ("seq.yaml", "# Selection data\nsequence: [{name: ask, prompt: ./prompt.md, with: {agent: [goose, opencode]}}]\n".into()),
        ("prompt.md", "---\nagent: goose\n---\nHi.\n".into()),
    ]);
    fixture.install_fake_provider("opencode");
    let value = report(&fixture, 2);
    let rows = findings_with_code(&value, UNRESOLVED_PROVIDER);
    assert_eq!(rows.len(), 1, "{value:#}");
    assert_eq!(rows[0]["detail"]["reason"], "multiple_installed");
    assert_eq!(rows[0]["detail"]["installed"], serde_json::json!(["goose", "opencode"]));
    let output = dry(&fixture, &["--json", "--provider", "goose"], 2);
    let with_fallback: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(findings_with_code(&with_fallback, UNRESOLVED_PROVIDER).len(), 1);
    fs::write(fixture.cwd().join("seq.yaml"), "sequence: [{name: ask, prompt: ./prompt.md, with: {agent: goose}}]\n").unwrap();
    assert!(findings_with_code(&report(&fixture, 0), UNRESOLVED_PROVIDER).is_empty());
}

#[test]
fn a_referenced_with_value_is_located_at_its_own_file() {
    let fixture = stage("referenced-with-source", &[
        ("seq.yaml", workflow("sequence: [{name: ask, task: ./review.yaml}]\n")),
        ("review.yaml", "kind: task\nprompt: ./prompt.md\nwith:\n  timeout: no-such-duration\n".into()),
        ("prompt.md", "Hi.\n".into()),
    ]);
    let value = report(&fixture, 2);
    let rows = findings_with_code(&value, "parameters/invalid-value");
    assert_eq!(rows.len(), 1, "{value:#}");
    assert!(rows[0]["location"]["file"].as_str().unwrap().ends_with("review.yaml"), "{value:#}");
    assert_eq!(rows[0]["location"]["line"], 4);
    assert_trail(rows[0], &["ask"]);
    fs::write(fixture.cwd().join("review.yaml"), "kind: task\nprompt: ./prompt.md\nwith: {timeout: 30s}\n").unwrap();
    assert!(errors(&report(&fixture, 0)).is_empty());
}

macro_rules! selection_data_file_cases {
    ($($name:ident: $reference:literal, $file:literal, $text:literal, $line:literal;)*) => {$(
        #[test]
        fn $name() {
            let fixture = stage(stringify!($name), &[
                ("seq.yaml", workflow(&format!("sequence: [{{name: outer, sequence: {}}}]\n", $reference))),
                ($file, $text.into()),
            ]);
            let value = report(&fixture, 1);
            let rows = findings_with_code(&value, STEP_DATA);
            assert_eq!(rows.len(), 1, "{value:#}");
            let row = rows[0];
            assert_eq!(step_remedy(row), "remove `agent:` if the sequence does not read `seq.agent`");
            assert!(row["location"]["file"].as_str().unwrap().ends_with($file), "{row:#}");
            assert_eq!(row["location"]["line"], $line, "{row:#}");
            assert_trail(row, &["outer", "row"]);
        }
    )*};
}

selection_data_file_cases! {
    selection_data_from_yaml: "./child.yaml", "child.yaml", "- name: row\n  shell: echo ok\n  agent: goose\n", 3;
    selection_data_from_json5: "./child.json5", "child.json5", "[{name: 'row', shell: 'echo ok', agent: 'goose'},]\n", 1;
    selection_data_from_json_lines: "./child.jsonl", "child.jsonl", "\n{\"name\":\"row\", \"shell\":\"echo ok\", \"agent\":\"goose\"}\n", 2;
    selection_data_from_selected_markdown: "'./child.md -> rows'", "child.md", "---\nrows:\n  - name: row\n    shell: echo ok\n    agent: goose\n---\n", 5;
}

#[test]
fn a_step_provider_hint_only_names_a_runnable_provider() {
    let fixture = stage("unavailable-step-provider", &[
        ("seq.yaml", "sequence: [{name: ask, prompt: ./prompt.md, agent: opencode}]\n".into()),
        ("prompt.md", "Hi.\n".into()),
    ]);
    let value = report(&fixture, 2);
    let rows = findings_with_code(&value, UNRESOLVED_PROVIDER);
    assert_eq!(rows.len(), 1, "{value:#}");
    assert_eq!(rows[0]["detail"]["step_agent"], "unusable");
    assert!(
        rows[0]["message"].as_str().unwrap().contains("Set `agent:` to an installed provider in the task's `with:`, or run with `--provider <provider>`"),
        "{rows:?}"
    );
    let output = dry(&fixture, &["--json", "--provider", "goose"], 1);
    let fixed: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(errors(&fixed).is_empty(), "{fixed:#}");
}
