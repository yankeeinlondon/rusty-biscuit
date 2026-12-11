//! Empty prompts name the input whose text is actually composed.

use std::{fs, path::Path, process::Output};

use rstest::rstest;
use serde_json::Value;

use crate::common::{CliProcessFixture, strip_ansi};

const ROOT: &str = "root.md";
const ROOT_TASK: &str = "tasks.yaml";
const CHILD: &str = "prompt.md";
const BODY: &str = "Text already in the Markdown body.\n";
const BODY_TASK: &str = "sequence: [{name: body-step}]\n";
const PROMPT_TASK: &str = "sequence: [{name: prompt-step, prompt: ./prompt.md}]\n";
const PROMPT_EDIT: &str = "Write prompt text in the frontmatter `prompt:` value.";

fn document(fields: &str, body: &str) -> String {
    format!("---\nagent: goose\n{fields}---\n{body}")
}

fn stage(files: &[(&str, String)]) -> CliProcessFixture {
    let fixture = CliProcessFixture::named("empty-inline-prompt");
    fixture.install_fake_provider("goose");
    for (name, text) in files {
        write(&fixture, name, text);
    }
    fixture
}

fn write(fixture: &CliProcessFixture, file: &str, text: &str) {
    fs::write(fixture.cwd().join(file), text).unwrap();
}

fn run(fixture: &CliProcessFixture, args: &[&str]) -> Output {
    fixture.command().env("PROVIDER_MARKER", fixture.cwd().join("launches"))
        .args(args).output().unwrap()
}

fn dry(fixture: &CliProcessFixture, command: &str, extra: &[&str], exit: i32) -> Value {
    dry_file(fixture, command, ROOT, extra, exit)
}

fn dry_file(fixture: &CliProcessFixture, command: &str, file: &str, extra: &[&str], exit: i32) -> Value {
    let args = [&[command, file, "--dry-run", "--json"][..], extra].concat();
    let output = run(fixture, &args);
    assert_eq!(output.status.code(), Some(exit), "{output:?}");
    assert!(!fixture.cwd().join("launches").exists(), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

fn empty_row(report: &Value) -> &Value {
    let rows: Vec<_> = report["diagnostics"].as_array().unwrap().iter()
        .filter(|row| row["severity"] == "error").collect();
    assert_eq!(rows.len(), 1, "{report:#}");
    assert_eq!(rows[0]["code"], "body/empty", "{report:#}");
    darkmatter::user_events::producer_contracts::check_record(&["claudine_cli.document_check_body"], rows[0]).unwrap_or_else(|mismatch| panic!("{mismatch}"));
    rows[0]
}

fn location(row: &Value, file: &str, line: usize) {
    let source = &row["location"];
    assert_eq!(source["file"].as_str().and_then(|path| Path::new(path).file_name()).and_then(|name| name.to_str()), Some(file), "{row}");
    assert_eq!(source["line"], line, "{row}");
}

/// A frontmatter inline prompt's finding: the `reason` token, the input, and
/// the template's remedy naming `prompt:` rather than the Markdown body.
fn prompt_finding(row: &Value, reason: &str) {
    assert_eq!(row["detail"]["reason"], reason, "{row}");
    assert_eq!(row["detail"]["input"], "frontmatter", "{row}");
    assert!(row["message"].as_str().unwrap().contains("inline prompt"), "{row}");
    assert!(row["message"].as_str().unwrap().contains(PROMPT_EDIT), "{row}");
    assert!(!row["message"].as_str().unwrap().contains("after the frontmatter"), "{row}");
}

fn refusal(fixture: &CliProcessFixture, args: &[&str]) -> String {
    let output = run(fixture, args);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(!fixture.cwd().join("launches").exists(), "{output:?}");
    plain_stderr(&output)
}

fn plain_stderr(output: &Output) -> String {
    strip_ansi(&String::from_utf8_lossy(&output.stderr)).lines()
        .map(|line| line.trim_start_matches(['┃', '│', '|']).trim()).collect::<Vec<_>>().join(" ")
}

#[rstest]
#[case::empty("\"\"", "authored_empty", "holds no text")]
#[case::spaces("\"   \"", "whitespace", "holds only whitespace")]
fn direct_inline_empty_prompt_describes_the_property(#[case] prompt: &str, #[case] token: &str, #[case] reason: &str) {
    let fields = format!("prompt: {prompt}\n");
    let fixture = stage(&[(ROOT, document(&fields, BODY))]);
    let report = dry(&fixture, "inline-compose", &[], 2);
    let row = empty_row(&report);
    prompt_finding(row, token);
    assert!(row["message"].as_str().unwrap().contains(reason), "{row}");
    location(row, ROOT, 3);

    write(&fixture, ROOT, &document(&fields, &format!("{BODY}More text.\n")));
    let live = refusal(&fixture, &["inline-compose", ROOT]);
    assert!(live.contains(reason) && live.contains("`prompt:`"), "{live}");
    assert!(live.contains("root.md:3:9"), "{live}");
    assert!(!live.contains("after its frontmatter") && !live.contains("after the frontmatter"), "{live}");
}

#[test]
fn a_corrected_inline_value_reaches_the_provider() {
    let fixture = stage(&[(ROOT, document("prompt: Review the document.\n", BODY))]);
    assert!(dry(&fixture, "inline-compose", &[], 0)["diagnostics"].as_array().unwrap().is_empty());
    let path = fixture.cwd().join(ROOT);
    let output = fixture.command().env("PROVIDER_MARKER", fixture.cwd().join("launches"))
        .env("FAKE_INLINE_DOCUMENT", &path).args(["inline-compose", ROOT, "--silent"]).output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(fs::read_to_string(fixture.cwd().join("launches")).unwrap().lines().count(), 1);
}

#[rstest]
#[case::body_step(BODY_TASK, ROOT)]
#[case::prompt_document(PROMPT_TASK, CHILD)]
fn sequence_uses_the_document_that_supplies_the_inline_prompt(#[case] tasks: &str, #[case] supplier: &str) {
    let (entry, root) = if supplier == ROOT {
        (ROOT, document(&format!("prompt: \"\"\n{tasks}"), BODY))
    } else {
        (ROOT_TASK, format!("kind: sequence\nagent: goose\n{tasks}"))
    };
    let fixture = stage(&[(entry, root), (CHILD, document("prompt: \"\"\n", BODY))]);
    let report = dry_file(&fixture, "sequence", entry, &[], 2);
    let row = empty_row(&report);
    prompt_finding(row, "authored_empty");
    location(row, supplier, 3);
    let live = refusal(&fixture, &["sequence", entry]);
    assert!(live.contains("inline prompt") && live.contains("`prompt:`"), "{live}");
    if supplier == ROOT {
        assert!(live.contains("The run stopped at:"), "{live}");
    }
}

#[test]
fn a_separate_executable_can_run_with_an_empty_root_prompt() {
    let fixture = stage(&[
        (ROOT_TASK, format!("kind: sequence\nagent: goose\nprompt: \"\"\n{PROMPT_TASK}")),
        (CHILD, "This task has its own prompt body.\n".to_string()),
    ]);
    dry_file(&fixture, "sequence", ROOT_TASK, &[], 0);
    let output = run(&fixture, &["sequence", ROOT_TASK, "--silent"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(fs::read_to_string(fixture.cwd().join("launches")).unwrap().lines().count(), 1);
}

#[test]
fn a_formal_yaml_root_locates_its_own_inline_prompt() {
    let file = "root.yaml";
    let text = "kind: sequence\r\nagent: goose\r\nprompt: \"\"\r\nsequence: [{name: body-step}]\r\n";
    let fixture = stage(&[(file, text.to_string())]);
    let report = dry_file(&fixture, "sequence", file, &[], 2);
    let row = empty_row(&report);
    prompt_finding(row, "authored_empty");
    location(row, file, 3);
    assert_eq!(row["location"]["column"], 9, "{row}");
}

const BLOCK: &str = "::block when=\"review\"\nReview it.\n::end-block\n";

#[test]
fn an_excluded_inline_block_has_a_prompt_relative_line() {
    let fixture = stage(&[(ROOT, document("review: false\nprompt: |-\n  ::block when=\"review\"\n  Review it.\n  ::end-block\n", BODY))]);
    let report = dry(&fixture, "inline-compose", &[], 2);
    let row = empty_row(&report);
    prompt_finding(row, "excluded_blocks");
    let message = row["message"].as_str().unwrap();
    assert!(message.contains("- `review` in the inline prompt") && !message.contains("line 1"), "{row}");
    assert_eq!(row["detail"]["blocks"][0]["line"], 1, "{row}");
    location(row, ROOT, 4);
    let live = refusal(&fixture, &["inline-compose", ROOT]);
    assert!(live.contains("in the inline prompt") && live.contains("`review`") && !live.contains("line 1"), "{live}");
    let output = run(&fixture, &["inline-compose", ROOT, "--dry-run"]);
    let human = crate::common::report_words(&format!("{}\n{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr)));
    assert!(human.contains("in the inline prompt") && !human.contains("line 1 of the inline prompt") && !human.contains("rendered to nothing because"), "{human}");
}

#[test]
fn a_chained_block_keeps_its_file_line_and_body_hint() {
    let fixture = stage(&[(ROOT, document("review: false\n", &format!("  {BLOCK}")))]);
    let report = dry(&fixture, "compose", &[], 2);
    let row = empty_row(&report);
    assert_eq!(row["detail"]["reason"], "excluded_blocks", "{row}");
    assert_eq!((&row["detail"]["blocks"][0]["condition"], &row["detail"]["blocks"][0]["line"]), (&Value::from("review"), &Value::from(5)), "{row}");
    assert!(row["message"].as_str().unwrap().contains("add text outside the conditional blocks"), "{row}");
    location(row, ROOT, 5);
    assert_eq!(row["location"]["column"], 3, "{row}");
}

/// The placed excerpt of a chained prompt's excluded block is cut from the
/// prompt file, in the preview and in the live refusal.
#[test]
fn a_chained_block_shows_the_lines_around_its_opener() {
    let fixture = stage(&[(ROOT, document("review: false\n", BLOCK))]);
    let expected = "root.md:5:1 ▶ ::block when=\"review\" ^ Review it. ::end-block";
    for args in [&["compose", ROOT, "--dry-run"][..], &["compose", ROOT]] {
        let output = run(&fixture, args);
        let text = format!("{}\n{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        let words = crate::common::report_words(&text);
        assert!(words.contains("(body/empty)") && words.contains(expected), "{args:?}: {words}");
        assert!(!words.contains("▶ review: false"), "{args:?}: {words}");
    }
}

fn mixed_inline(through_sequence: bool) -> (CliProcessFixture, &'static str, &'static str) {
    let fields = "review: false\nblank: ''\nprompt: |-\n  ::block when=\"review\"\n  Review it.\n  ::end-block\n  ::block when=\"true\"\n  {{ blank }}\n  ::end-block\n";
    if through_sequence {
        (stage(&[(ROOT_TASK, format!("kind: sequence\nagent: goose\n{PROMPT_TASK}")), (CHILD, document(fields, BODY))]), "sequence", CHILD)
    } else {
        (stage(&[(ROOT, document(fields, BODY))]), "inline-compose", ROOT)
    }
}

#[rstest]
#[case::direct(false)]
#[case::task(true)]
fn a_mixed_inline_prompt_keeps_its_authored_value_in_the_dry_report(#[case] through_sequence: bool) {
    let (fixture, command, file) = mixed_inline(through_sequence);
    let entry = if through_sequence { ROOT_TASK } else { ROOT };
    let report = dry_file(&fixture, command, entry, &[], 2);
    let row = empty_row(&report);
    prompt_finding(row, "empty_rendered");
    assert!(!row["message"].as_str().unwrap().contains("every block"), "{row}");
    location(row, file, 5);
    assert_eq!(row["location"]["column"], 9, "{row}");
}

#[rstest]
#[case::direct(false)]
#[case::task(true)]
fn a_mixed_inline_prompt_keeps_its_authored_value_in_live_failure(#[case] through_sequence: bool) {
    let (fixture, command, file) = mixed_inline(through_sequence);
    let entry = if through_sequence { ROOT_TASK } else { ROOT };
    let live = refusal(&fixture, &[command, entry]);
    assert!(live.contains(&format!("{file}:5:9")), "{live}");
    assert!(live.contains("rendered to nothing") && live.contains(PROMPT_EDIT), "{live}");
    assert!(live.contains("`prompt:`") && !live.contains("every block"), "{live}");
}

#[test]
fn an_inline_expression_rendering_nothing_points_to_its_prompt_value() {
    let fixture = stage(&[(ROOT, document("blank: ''\nprompt: '{{ blank }}'\n", BODY))]);
    let report = dry(&fixture, "inline-compose", &[], 2);
    let row = empty_row(&report);
    prompt_finding(row, "empty_rendered");
    assert!(!row["message"].as_str().unwrap().contains("condition"), "{row}");
    location(row, ROOT, 4);
}

#[rstest]
#[case::direct_prologue("inline-compose", ROOT, ROOT, "prologue: ./section.md\n")]
#[case::direct_epilogue("inline-compose", ROOT, ROOT, "epilogue: ./section.md\n")]
#[case::task_prologue("sequence", ROOT_TASK, CHILD, "prologue: ./section.md\n")]
#[case::task_epilogue("sequence", ROOT_TASK, CHILD, "epilogue: ./section.md\n")]
#[case::yaml_prologue("sequence", "root.yaml", "root.yaml", "prologue: ./section.md\n")]
#[case::yaml_epilogue("sequence", "root.yaml", "root.yaml", "epilogue: ./section.md\n")]
#[case::inline_section("inline-compose", ROOT, ROOT, "prologue: '{{ blank }}'\nblank: ''\n")]
fn an_empty_inline_section_points_to_the_prompt_value(
    #[case] command: &str,
    #[case] input: &str,
    #[case] supplier: &str,
    #[case] section: &str,
    #[values(false, true)] live: bool,
) {
    let fixture = stage(&[("section.md", "---\nblank: ''\n---\n{{ blank }}\n".into())]);
    let doc = if supplier == "root.yaml" {
        format!("kind: sequence\nagent: goose\nprompt: \"\"\n{section}{BODY_TASK}")
    } else {
        document(&format!("prompt: \"\"\n{section}"), "")
    };
    if supplier == CHILD {
        write(&fixture, ROOT_TASK, &format!("kind: sequence\nagent: goose\n{PROMPT_TASK}"));
    }
    write(&fixture, supplier, &doc);
    if live {
        let live = refusal(&fixture, &[command, input]);
        assert!(live.contains("rendered to nothing") && live.contains(PROMPT_EDIT), "{live}");
        assert!(live.contains(&format!("{supplier}:3:9")), "{live}");
        if supplier == "root.yaml" {
            assert!(live.contains("The run stopped at:"), "{live}");
        }
    } else {
        let report = dry_file(&fixture, command, input, &[], 2);
        let row = empty_row(&report);
        prompt_finding(row, "empty_rendered");
        location(row, supplier, 3);
        assert_eq!(row["location"]["column"], 9, "{row}");
    }
}

#[test]
fn filling_the_yaml_prompt_value_supplies_text_alongside_a_blank_section() {
    let fixture = stage(&[
        ("section.md", "---\nblank: ''\n---\n{{ blank }}\n".into()),
        ("root.yaml", format!("kind: sequence\nagent: goose\nprompt: Review the prompt.\nprologue: ./section.md\n{BODY_TASK}")),
    ]);
    let report = dry_file(&fixture, "sequence", "root.yaml", &[], 0);
    let [info] = report["diagnostics"].as_array().unwrap().as_slice() else { panic!("{report:#}") };
    assert_eq!(info["code"], "composition.no_executable", "{report:#}");
    assert_eq!(info["severity"], "info", "{report:#}");
}

#[test]
fn an_empty_caller_prompt_attributes_the_winning_input() {
    let fixture = stage(&[(ROOT, document("prompt: Authored text.\n", BODY))]);
    let report = dry(&fixture, "inline-compose", &["prompt="], 2);
    let row = empty_row(&report);
    assert_eq!(row["detail"]["input"], "caller", "{row}");
    assert!(row["message"].as_str().unwrap().contains("supplied `prompt=` or `--set` value"), "{row}");
    assert!(row["location"]["file"].is_null(), "{row}");
    let live = refusal(&fixture, &["inline-compose", ROOT, "prompt="]);
    assert!(live.contains("inline prompt") && live.contains("`prompt=`"), "{live}");
    dry(&fixture, "inline-compose", &["prompt=Replacement text."], 0);
}

fn stage_task_overlay(prompt: &str) -> CliProcessFixture {
    let task = format!("sequence:\n  - name: prompt-step\n    prompt: ./prompt.md\n    with:\n      prompt: {prompt}\n");
    let child = document("prompt: Authored text.\n", BODY);
    stage(&[(ROOT_TASK, format!("kind: sequence\nagent: goose\n{task}")), (CHILD, child)])
}

#[test]
fn an_empty_task_overlay_locates_its_winning_input() {
    let fixture = stage_task_overlay("\"\"");
    let report = dry_file(&fixture, "sequence", ROOT_TASK, &[], 2);
    let row = empty_row(&report);
    assert_eq!(row["detail"]["input"], "task_with", "{row}");
    assert!(row["message"].as_str().unwrap().contains("the task's `with.prompt` value"), "{row}");
    location(row, ROOT_TASK, 7);
}

#[test]
fn a_live_empty_task_overlay_names_its_winning_input() {
    let fixture = stage_task_overlay("\"\"");
    let live = refusal(&fixture, &["sequence", ROOT_TASK]);
    assert!(live.contains("inline prompt") && live.contains("overlay's `prompt` value"), "{live}");
}

#[test]
fn a_corrected_task_overlay_previews_cleanly() {
    let fixture = stage_task_overlay("Replacement text.");
    dry_file(&fixture, "sequence", ROOT_TASK, &[], 0);
}

#[rstest]
#[case::empty("\"\"", 1, false)]
#[case::corrected("Replacement text.", 0, true)]
fn a_proxy_target_attributes_an_empty_prompt_to_the_handoff(#[case] prompt: &str, #[case] exit: i32, #[case] launches: bool) {
    let route = format!("prompt: Route.\ninitialize:\n  - proxy: {{target: './prompt.md', with: {{prompt: {prompt}}}}}\n");
    let fixture = stage(&[(ROOT, document(&route, BODY)), (CHILD, document("prompt: Authored text.\n", BODY))]);
    let output = fixture.command().env("PROVIDER_MARKER", fixture.cwd().join("launches"))
        .env("FAKE_INLINE_DOCUMENT", fixture.cwd().join(CHILD)).args(["inline-compose", ROOT, "--silent"]).output().unwrap();
    assert_eq!(output.status.code(), Some(exit), "{output:?}");
    assert_eq!(fixture.cwd().join("launches").exists(), launches, "{output:?}");
    if !launches {
        let live = plain_stderr(&output);
        assert!(live.contains("Empty Inline Prompt") && live.contains("lifecycle overlay's `prompt` value"), "{live}");
    }
}
