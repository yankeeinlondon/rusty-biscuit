//! Body steps use the composed prompt, including the document's own sections.

use std::fs;

use serde_json::Value;

use crate::common::CliProcessFixture;
use crate::dry_run_network_approval::Responder;

const SECTION: &str = "The section supplies the prompt.";
const BODY: &str = "The body supplies the prompt.";
const INLINE: &str = "The inline value supplies the prompt.";
const ROW: &str = "sequence: [{name: body}]\n";
const PROLOGUE: &str = "prologue: ./section.md\n";
const EPILOGUE: &str = "epilogue: ./section.md\n";

const REFERENCE: &str = "transclude/missing-file";
const EMPTY: &str = "body/empty";
const NO_EXECUTABLE: &str = "sequence/missing";
const NO_MARKDOWN_ACTION: &str = "sequence/missing";

fn stage(name: &str, files: &[(&str, String)]) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    fixture.install_fake_provider("goose");
    for (name, text) in files {
        fs::write(fixture.cwd().join(name), text).unwrap();
    }
    fixture
}

fn root(list: &str, settings: &str, body: &str) -> String {
    format!("---\nkind: sequence\nagent: goose\n{list}{settings}---\n{body}")
}

fn prompt(settings: &str, body: &str) -> String {
    format!("---\n{settings}---\n{body}")
}

fn workflow(list: &str, settings: &str) -> String {
    format!("agent: goose\n{list}{settings}")
}

fn run(fixture: &CliProcessFixture, file: &str, args: impl IntoIterator<Item = impl AsRef<std::ffi::OsStr>>) -> std::process::Output {
    fixture.command()
        .env("FAKE_DIR", fixture.cwd().join("launches"))
        .args(["sequence", file])
        .args(args)
        .output().unwrap()
}

fn dry_report(fixture: &CliProcessFixture, file: &str, args: &[&str], exit: i32) -> Value {
    let output = run(fixture, file, ["--dry-run", "--json"].into_iter().chain(args.iter().copied()));
    let report: Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|err| panic!("{err}: {}", String::from_utf8_lossy(&output.stderr)));
    assert_eq!(output.status.code(), Some(exit), "{report:#?}");
    assert!(!fixture.cwd().join("launches").exists(), "{report:#?}");
    report
}

fn errors(report: &Value) -> Vec<&Value> {
    report["diagnostics"].as_array().unwrap().iter().filter(|row| row["severity"] == "error").collect()
}

fn assert_preview(fixture: &CliProcessFixture, file: &str, expected: &str) {
    let output = run(fixture, file, &["--dry-run"]);
    assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), expected);
    assert!(!fixture.cwd().join("launches").exists());
}

fn assert_live_prompt(fixture: &CliProcessFixture, file: &str, expected: &str) {
    let output = run(fixture, file, &["--silent"]);
    assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stderr));
    let prompt = fs::read_to_string(fixture.cwd().join("launches/launch-1.txt")).unwrap();
    assert_eq!(prompt.trim(), expected);
    assert!(!fixture.cwd().join("launches/launch-2.txt").exists());
}

fn assert_live_refusal(fixture: &CliProcessFixture, file: &str, args: &[&str], cause: &str) {
    let output = run(fixture, file, args);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    // A long temp path moves the terminal's wrap point into the cause.
    let stderr = String::from_utf8_lossy(&output.stderr).replace('┃', " ");
    let stderr = stderr.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(stderr.contains(cause), "{output:?}");
    assert!(!fixture.cwd().join("launches").exists());
}

macro_rules! present_sections {
    ($($name:ident: $file:literal, $files:expr, $text:expr;)*) => {$(
        #[test]
        fn $name() {
            let fixture = stage(stringify!($name), &$files);
            assert_preview(&fixture, $file, $text);
            assert_live_prompt(&fixture, $file, $text);
        }
    )*};
}

present_sections! {
    markdown_prologue: "seq.md", [("seq.md", root(ROW, PROLOGUE, "")), ("section.md", SECTION.into())], SECTION;
    markdown_epilogue: "seq.md", [("seq.md", root(ROW, EPILOGUE, "")), ("section.md", SECTION.into())], SECTION;
    yaml_prologue: "seq.yaml", [("seq.yaml", format!("kind: sequence\nagent: goose\n{ROW}{PROLOGUE}")), ("section.md", SECTION.into())], SECTION;
    inline_sequence_prologue: "seq.yaml", [
        ("seq.yaml", workflow("sequence: [{name: outer, sequence: [{name: body, prompt: ./body.md}]}]\n", "")),
        ("body.md", prompt(PROLOGUE, "")),
        ("section.md", SECTION.into()),
    ], SECTION;
    referenced_sequence_prologue: "seq.yaml", [
        ("seq.yaml", workflow("sequence: [{name: outer, sequence: ./nested.md}]\n", "")),
        ("nested.md", root(ROW, PROLOGUE, "")),
        ("section.md", SECTION.into()),
    ], SECTION;
    raw_yaml_rows: "seq.md", [
        ("seq.md", root("sequence: ./rows.yaml\n", PROLOGUE, "")),
        ("rows.yaml", "- name: body\n".into()),
        ("section.md", SECTION.into()),
    ], SECTION;
    selected_yaml_rows: "seq.md", [
        ("seq.md", root("sequence: './rows.yaml -> rows'\n", PROLOGUE, "")),
        ("rows.yaml", "rows: [{name: body}]\n".into()),
        ("section.md", SECTION.into()),
    ], SECTION;
    referenced_prompt_prologue: "seq.yaml", [
        ("seq.yaml", workflow("sequence: [{name: explicit, prompt: ./child.md}]\n", "")),
        ("child.md", format!("---\n{PROLOGUE}---\n")),
        ("section.md", SECTION.into()),
    ], SECTION;
    explicit_task_with_root_section: "seq.yaml", [
        ("seq.yaml", workflow("sequence: [{name: explicit, prompt: ./child.md}]\n", PROLOGUE)),
        ("child.md", BODY.into()),
        ("section.md", SECTION.into()),
    ], BODY;
    literal_body: "seq.md", [("seq.md", root(ROW, "", BODY))], BODY;
    body_directive: "seq.md", [("seq.md", root(ROW, "", "::file ./section.md\n")), ("section.md", SECTION.into())], SECTION;
    inline_section: "seq.md", [("seq.md", root(ROW, &format!("epilogue: '{SECTION}'\n"), ""))], SECTION;
}

macro_rules! missing_sections {
    ($($name:ident: $file:literal, $files:expr, $owner:literal, $line:expr, $key:literal;)*) => {$(
        #[test]
        fn $name() {
            let fixture = stage(stringify!($name), &$files);
            let report = dry_report(&fixture, $file, &[], 2);
            let rows = errors(&report);
            assert_eq!(rows.len(), 1, "{report:#?}");
            assert_eq!(rows[0]["code"], REFERENCE, "{report:#?}");
            let file = rows[0]["location"]["file"].as_str().unwrap();
            assert_eq!(file.rsplit(['/', '\\']).next(), Some($owner));
            assert_eq!(rows[0]["location"]["line"].as_u64(), $line, "{report:#?}");
            assert_eq!(rows[0]["detail"]["construct"], format!("{}:", $key), "{report:#?}");
            assert!(rows[0]["message"].as_str().unwrap().contains(&format!("`{}:`", $key)), "{report:#?}");
            assert_live_refusal(&fixture, $file, &[], "section.md");
        }
    )*};
}

missing_sections! {
    missing_markdown_prologue: "seq.md", [("seq.md", root(ROW, PROLOGUE, ""))], "seq.md", Some(5), "prologue";
    missing_markdown_epilogue: "seq.md", [("seq.md", root(ROW, EPILOGUE, ""))], "seq.md", Some(5), "epilogue";
    missing_yaml_prologue: "seq.yaml", [("seq.yaml", format!("kind: sequence\nagent: goose\n{ROW}{PROLOGUE}"))], "seq.yaml", None, "prologue";
    missing_referenced_sequence_prologue: "seq.yaml", [
        ("seq.yaml", workflow("sequence: [{name: outer, sequence: ./nested.md}]\n", "")),
        ("nested.md", root(ROW, PROLOGUE, "")),
    ], "nested.md", Some(5), "prologue";
}

#[test]
fn missing_inline_sequence_section_keeps_root_and_child_attribution() {
    let fixture = stage("missing-inline-sequence-section", &[
        ("seq.yaml", workflow("sequence: [{name: outer, sequence: [{name: body, prompt: ./body.md}]}]\n", PROLOGUE)),
        ("body.md", prompt(PROLOGUE, "")),
    ]);
    let report = dry_report(&fixture, "seq.yaml", &[], 2);
    let rows = errors(&report);
    assert_eq!(rows.len(), 2, "{report:#?}");
    assert!(rows.iter().all(|row| row["code"] == REFERENCE && row["detail"]["reference"] == "./section.md"), "{report:#?}");
    assert!(rows[0]["location"]["file"].as_str().unwrap().ends_with("seq.yaml"), "{report:#?}");
    assert!(rows[1]["location"]["file"].as_str().unwrap().ends_with("body.md"), "{report:#?}");
    assert_eq!(rows[1]["location"]["line"], 2, "{report:#?}");
    assert!(rows[0]["trail"].as_array().is_some_and(Vec::is_empty), "{report:#?}");
    assert_eq!(rows[1]["trail"][0]["label"], "outer");
    assert_eq!(rows[1]["trail"][1]["label"], "body");
    assert_live_refusal(&fixture, "seq.yaml", &[], "The run stopped at: pre-flight");
}

#[test]
fn literal_inline_prompt_needs_no_body() {
    let fixture = stage("literal-inline-prompt", &[("seq.md", root(ROW, &format!("prompt: '{INLINE}'\n"), ""))]);
    let output = run(&fixture, "seq.md", &["--dry-run"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stdout).lines().any(|line| line == INLINE));
    assert!(!fixture.cwd().join("launches").exists());
    let marker = fixture.cwd().join("provider.log");
    let output = fixture.command()
        .env("PROVIDER_MARKER", &marker)
        .env("FAKE_INLINE_DOCUMENT", fixture.cwd().join("seq.md"))
        .args(["sequence", "seq.md", "--silent"])
        .output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(fs::read_to_string(marker).unwrap().lines().count(), 1);
}

macro_rules! nested_yaml_refusals {
    ($($name:ident: $file:literal, $files:expr, $owner:literal;)*) => {$(
        #[test]
        fn $name() {
            let fixture = stage(stringify!($name), &$files);
            let report = dry_report(&fixture, $file, &[], 2);
            let rows = errors(&report);
            assert_eq!(rows.len(), 1, "{report:#?}");
            let message = rows[0]["message"].as_str().unwrap();
            assert!(message.contains("is not a Markdown document") && message.contains($owner), "{report:#?}");
            assert_eq!(rows[0]["trail"][1]["label"], "body");
            assert_live_refusal(&fixture, $file, &[], "is not a Markdown document");
        }
    )*};
}

nested_yaml_refusals! {
    nested_body_in_yaml_invocation: "seq.yaml", [
        ("seq.yaml", format!("kind: sequence\nagent: goose\nsequence: [{{name: outer, sequence: [{{name: body}}]}}]\n{PROLOGUE}")),
        ("section.md", SECTION.into()),
    ], "seq.yaml";
    nested_body_in_referenced_yaml: "seq.yaml", [
        ("seq.yaml", workflow("sequence: [{name: outer, sequence: ./nested.yaml}]\n", "")),
        ("nested.yaml", format!("kind: sequence\nagent: goose\n{ROW}{PROLOGUE}")),
        ("section.md", SECTION.into()),
    ], "nested.yaml";
}

#[test]
fn initialized_section_is_unchecked() {
    let fixture = stage("initialized-body-section", &[("seq.md", root(
        ROW,
        &format!("{PROLOGUE}initialize:\n  - ensure_file: [section.md, '{SECTION}']\n"),
        "",
    ))]);
    let report = dry_report(&fixture, "seq.md", &[], 0);
    assert!(errors(&report).is_empty(), "{report:#?}");
    let unchecked: Vec<_> = report["diagnostics"].as_array().unwrap().iter()
        .filter(|row| row["code"] == "dm.check.not_checked").collect();
    assert_eq!(unchecked.len(), 1, "{report:#?}");
    assert!(unchecked[0]["message"].as_str().unwrap().contains("section.md"), "{report:#?}");
    assert!(!fixture.cwd().join("section.md").exists());
    assert_live_prompt(&fixture, "seq.md", SECTION);
}

/// Section text the caller or the root's `initialize` supplies is composed
/// like text the document writes, so the body step runs.
macro_rules! supplied_sections {
    ($($name:ident: $initialize:expr, $args:expr;)*) => {$(
        #[test]
        fn $name() {
            let settings = format!("prologue: []\nepilogue: []\n{}", $initialize);
            let fixture = stage(stringify!($name), &[("seq.md", root(ROW, &settings, "")), ("section.md", SECTION.into())]);
            let args: &[&str] = $args;
            dry_report(&fixture, "seq.md", args, 0);
            let output = run(&fixture, "seq.md", args);
            assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stderr));
            let prompt = fs::read_to_string(fixture.cwd().join("launches/launch-1.txt")).unwrap();
            assert_eq!(prompt.trim(), SECTION);
        }
    )*};
}

supplied_sections! {
    caller_prologue: "", &["prologue=The section supplies the prompt."];
    caller_epilogue: "", &["epilogue=The section supplies the prompt."];
    initialized_prologue: "initialize: [{set: {prologue: The section supplies the prompt.}}]\n", &[];
}

/// A supplied section file reaches the file's own composition too, which then
/// includes itself: the dry run and the real run report that cycle.
#[test]
fn a_caller_section_file_is_judged_as_the_run_composes_it() {
    let fixture = stage("caller-section-file", &[("seq.md", root(ROW, "prologue: []\n", "")), ("section.md", SECTION.into())]);
    let args = ["prologue=./section.md"];
    let report = dry_report(&fixture, "seq.md", &args, 2);
    let rows = errors(&report);
    assert!(
        !rows.is_empty() && rows.iter().all(|row| row["message"].as_str().unwrap().contains("cycle")),
        "{report:#?}"
    );
    assert_live_refusal(&fixture, "seq.md", &args, "cycle");
}

macro_rules! empty_controls {
    ($($name:ident: $file:literal, $files:expr, $args:expr, $code:expr, $cause:literal;)*) => {$(
        #[test]
        fn $name() {
            let fixture = stage(stringify!($name), &$files);
            let report = dry_report(&fixture, $file, $args, 2);
            let rows = errors(&report);
            assert_eq!(rows.len(), 1, "{report:#?}");
            assert_eq!(rows[0]["code"], $code, "{report:#?}");
            assert_live_refusal(&fixture, $file, $args, $cause);
        }
    )*};
}

empty_controls! {
    blank_markdown: "seq.md", [("seq.md", root(ROW, "", ""))], &[], NO_MARKDOWN_ACTION, "has nothing to run for its rows";
    blank_yaml: "seq.yaml", [("seq.yaml", format!("kind: sequence\nagent: goose\n{ROW}"))], &[], NO_EXECUTABLE, "YAML file has no body";
    whitespace_section: "seq.md", [("seq.md", root(ROW, PROLOGUE, "")), ("section.md", "  \n\n".into())], &[], EMPTY, "empty";
    caller_empty_prologue: "seq.md", [("seq.md", root(ROW, "prologue: []\n", ""))], &["prologue=[]"], EMPTY, "empty";
}

/// A body step takes no `with:`, so a section written there is refused as a
/// misplaced option rather than read as the body's section.
#[test]
fn task_with_prologue() {
    let fixture = stage("task_with_prologue", &[
        ("seq.yaml", workflow("sequence: [{name: body, with: {prologue: ./section.md}}]\n", "")),
        ("section.md", SECTION.into()),
    ]);
    let report = dry_report(&fixture, "seq.yaml", &[], 2);
    let rows = errors(&report);
    assert_eq!(rows.len(), 1, "{report:#?}");
    assert_eq!(rows[0]["code"], "sequence/not-allowed", "{report:#?}");
    assert_live_refusal(&fixture, "seq.yaml", &[], "A step that runs the document's body takes no `with`");
}

#[test]
fn group_leg_requires_its_own_executable() {
    let fixture = stage("section-is-not-group-leg-executable", &[
        ("seq.yaml", workflow("sequence: [{name: group, group: {tasks: [{name: leg}]}}]\n", PROLOGUE)),
        ("section.md", SECTION.into()),
    ]);
    let report = dry_report(&fixture, "seq.yaml", &[], 2);
    let rows = errors(&report);
    assert_eq!(rows.len(), 1, "{report:#?}");
    assert!(rows[0]["message"].as_str().unwrap().contains("executable"), "{report:#?}");
    assert_live_refusal(&fixture, "seq.yaml", &[], "executable");
}

#[test]
fn section_awaiting_network_approval_is_unchecked() {
    let server = Responder::start();
    let prologue = format!("prologue: {}\n", server.url("/prologue.md"));
    let fixture = stage("body-section-network-approval", &[("seq.md", root(ROW, &prologue, ""))]);
    fs::write(fixture.home().join(".darkmatter.yaml"), "permissions:\n  network: ask\n").unwrap();
    let report = dry_report(&fixture, "seq.md", &[], 0);
    assert!(errors(&report).is_empty(), "{report:#?}");
    assert!(report["diagnostics"].as_array().unwrap().iter().any(|row| {
        row["code"] == "dm.check.not_checked"
            && row["message"].as_str().unwrap().contains("needs network approval")
    }), "{report:#?}");
    assert_eq!(server.requests(), 0);
}

const NESTED_ROW: &str = "sequence: [{name: outer, sequence: ./nested.md}]\n";
const NESTED_WORKFLOW: &str = "sequence: [{name: outer, sequence: ./nested.yaml}]\n";
const NESTED_PROMPT: &str = "sequence: [{name: body, prompt: ./nested.md}]\n";
const SELECTED_BODY: &str = "sequence: [{name: selected, sequence: './nested.md -> rows'}]\n";
const OLD_SECTION: &str = "The old section.";
const BODY_WRITE: &str = "append_line: [nested.md, 'The section supplies the prompt.']";
const ADD_PROLOGUE: &str = "set_frontmatter: [nested.md, prologue, ./section.md]";
const ADD_EPILOGUE: &str = "set_frontmatter: [./nested.md, epilogue, ./section.md]";

fn assert_unchecked_prompt(
    name: &str,
    files: &[(&str, String)],
    section_check: &str,
    task: &str,
    expected_launches: &[&str],
) {
    let fixture = stage(name, files);
    let report = dry_report(&fixture, "seq.yaml", &[], 0);
    assert!(errors(&report).is_empty(), "{report:#?}");
    let unchecked: Vec<_> = report["diagnostics"].as_array().unwrap().iter()
        .filter(|row| row["code"] == "dm.check.not_checked"
            && row["message"].as_str().unwrap().contains(&format!("not checked: {section_check}")))
        .collect();
    assert_eq!(unchecked.len(), 1, "{report:#?}");
    let trail = unchecked[0]["trail"].as_array().unwrap();
    assert!(trail.iter().any(|frame| frame["label"] == task), "{report:#?}");
    for (name, before) in files {
        assert_eq!(&fs::read_to_string(fixture.cwd().join(name)).unwrap(), before, "dry run wrote {name}");
    }
    let dry = run(&fixture, "seq.yaml", &["--dry-run"]);
    let preview = String::from_utf8_lossy(&dry.stdout);
    assert_eq!(dry.status.code(), Some(0), "{dry:?}");
    assert!(!preview.contains(OLD_SECTION) && !preview.contains(SECTION), "{preview}");
    assert!(!fixture.cwd().join("launches").exists());

    let output = run(&fixture, "seq.yaml", &["--silent"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    for (index, expected) in expected_launches.iter().enumerate() {
        let actual = fs::read_to_string(fixture.cwd().join(format!("launches/launch-{}.txt", index + 1))).unwrap();
        assert_eq!(actual.trim(), *expected);
    }
    assert!(!fixture.cwd().join(format!("launches/launch-{}.txt", expected_launches.len() + 1)).exists());
}

macro_rules! nested_rereads {
    ($($name:ident: $list:expr, $root_events:expr, $prompt_settings:expr, $nested_events:expr, $check:expr, $extra:expr, $launches:expr;)*) => {$(
        #[test]
        fn $name() {
            let mut files = vec![
                ("seq.yaml", workflow($list, $root_events)),
                ("nested.yaml", workflow(NESTED_PROMPT, $nested_events)),
                ("nested.md", prompt($prompt_settings, "")),
                ("section.md", SECTION.into()),
                ("blank.md", " \n".into()),
                ("old.md", OLD_SECTION.into()),
            ];
            files.extend($extra);
            assert_unchecked_prompt(stringify!($name), &files, $check, "body", $launches);
        }
    )*};
}

nested_rereads! {
    entry_adds_prologue: NESTED_WORKFLOW, "", "", &format!("initialize: [{{{ADD_PROLOGUE}}}]\n"), "transclusion", [], &[SECTION];
    entry_adds_epilogue: NESTED_WORKFLOW, "", "", &format!("start: [{{{ADD_EPILOGUE}}}]\n"), "transclusion", [], &[SECTION];
    entry_replaces_blank: NESTED_WORKFLOW, "", "prologue: ./blank.md\n", &format!("start: [{{{ADD_PROLOGUE}}}]\n"), "transclusion", [], &[SECTION];
    entry_replaces_old_text: NESTED_WORKFLOW, "", "epilogue: ./old.md\n", &format!("initialize: [{{{ADD_EPILOGUE}}}]\n"), "transclusion", [], &[SECTION];
    entry_appends_body: NESTED_WORKFLOW, "", "", &format!("initialize: [{{{BODY_WRITE}}}]\n"), "prompt body", [], &[SECTION];
    entry_appends_body_via_dot: NESTED_WORKFLOW, "", "", &format!("initialize: [{{{}}}]\n", BODY_WRITE.replace("nested.md", "./nested.md")), "prompt body", [], &[SECTION];
    root_start_adds_section: NESTED_WORKFLOW, &format!("start: [{{{ADD_PROLOGUE}}}]\n"), "", "", "transclusion", [], &[SECTION];
    group_start_adds_section: &format!("sequence:\n  - name: group\n    group:\n      start: [{{{ADD_PROLOGUE}}}]\n      tasks: [{{name: outer, sequence: ./nested.yaml}}]\n"), "", "", "", "transclusion", [], &[SECTION];
    task_file_references_rewritten_sequence: "sequence: [{name: outer, task: ./task.yaml}]\n", "", "", &format!("initialize: [{{{ADD_PROLOGUE}}}]\n"), "transclusion",
        [("task.yaml", "kind: task\nsequence: ./nested.yaml\n".into())], &[SECTION];
    earlier_side_effect_adds_section: &format!("sequence:\n  - name: write\n    side_effect: {{{ADD_PROLOGUE}}}\n  - name: outer\n    sequence: ./nested.yaml\n"), "", "", "", "transclusion", [], &[SECTION];
    prompt_success_adds_section: "sequence: [{name: write, prompt: ./writer.md}, {name: outer, sequence: ./nested.yaml}]\n", "", "", "", "transclusion",
        [("writer.md", format!("---\nsuccess: [{{{ADD_PROLOGUE}}}]\n---\n{BODY}"))], &[BODY, SECTION];
    earlier_group_success_adds_section: &format!("sequence:\n  - name: write\n    group:\n      success: [{{{ADD_PROLOGUE}}}]\n      tasks: [{{name: inner, side_effect: {{ensure_file: note.md}}}}]\n  - name: outer\n    sequence: ./nested.yaml\n"), "", "", "", "transclusion", [], &[SECTION];
    earlier_group_finalize_adds_section: &format!("sequence:\n  - name: write\n    group:\n      finalize: [{{{ADD_PROLOGUE}}}]\n      tasks: [{{name: inner, side_effect: {{ensure_file: note.md}}}}]\n  - name: outer\n    sequence: ./nested.yaml\n"), "", "", "", "transclusion", [], &[SECTION];
    earlier_sequence_success_adds_section: &format!("sequence:\n  - name: write\n    success: [{{{ADD_PROLOGUE}}}]\n    sequence: [{{name: inner, side_effect: {{ensure_file: note.md}}}}]\n  - name: outer\n    sequence: ./nested.yaml\n"), "", "", "", "transclusion", [], &[SECTION];
    earlier_sequence_finalize_adds_section: &format!("sequence:\n  - name: write\n    finalize: [{{{ADD_PROLOGUE}}}]\n    sequence: [{{name: inner, side_effect: {{ensure_file: note.md}}}}]\n  - name: outer\n    sequence: ./nested.yaml\n"), "", "", "", "transclusion", [], &[SECTION];
    entry_merges_literal_section: NESTED_WORKFLOW, "", "", "initialize: [{merge_frontmatter: [nested.md, '{{ {prologue: \"./section.md\"} }}']}]\n", "transclusion", [], &[SECTION];
    entry_rewrites_through_template: NESTED_WORKFLOW, "", "", "destination: nested.md\ninitialize: [{set_frontmatter: ['{{ destination }}', prologue, ./section.md]}]\n", "transclusion", [], &[SECTION];
}

fn assert_replaced_missing_section(name: &str, key: &str, writer: &str) {
    let files = [
        ("seq.yaml", workflow(NESTED_WORKFLOW, "")),
        // An explicit prompt task checks static references before the writer.
        ("nested.yaml", workflow(
            SELECTED_BODY,
            &format!("initialize: [{{{writer}}}]\n"),
        )),
        ("nested.md", prompt(&format!("rows: [{{name: body}}]\n{key}: ./missing.md\n"), "")),
        ("section.md", SECTION.into()),
    ];
    assert_unchecked_prompt(name, &files, "transclusion", "body", &[SECTION]);
}

#[test]
fn entry_replaces_missing_prologue() {
    assert_replaced_missing_section("entry-replaces-missing-prologue", "prologue", ADD_PROLOGUE);
}

#[test]
fn entry_replaces_missing_epilogue() {
    assert_replaced_missing_section("entry-replaces-missing-epilogue", "epilogue", ADD_EPILOGUE);
}

#[test]
fn writer_precedes_selected_markdown() {
    let files = [
        ("seq.yaml", workflow(
            &format!("sequence:\n  - name: write\n    side_effect: {{{ADD_PROLOGUE}}}\n  - name: outer\n    sequence: './nested.md -> rows'\n"),
            "")),
        ("nested.md", "---\nrows: [{name: body}]\n---\n".into()),
        ("section.md", SECTION.into()),
    ];
    assert_unchecked_prompt("writer-before-selected-markdown", &files, "transclusion", "body", &[SECTION]);
}

#[test]
fn inline_nested_start_rewrites_the_child_prompt_before_use() {
    let steps = "sequence:\n  - name: outer\n    start: [{set_frontmatter: [nested.md, prologue, ./section.md]}]\n    sequence: [{name: body, prompt: ./nested.md}]\n";
    assert_unchecked_prompt(
        "inline-nested-start-rereads",
        &[("seq.yaml", workflow(steps, "")), ("nested.md", prompt("", "")), ("section.md", SECTION.into())],
        "transclusion",
        "body",
        &[SECTION],
    );
}

#[test]
fn rewriting_a_section_keeps_an_independent_body_reference() {
    let fixture = stage("rewritten-section-independent-include", &[
        ("seq.yaml", workflow(NESTED_ROW, "")),
        ("nested.md", root(ROW, &format!("prologue: ./stale.md\ninitialize: [{{{ADD_PROLOGUE}}}]\n"), "::file ./different.md\n")),
        ("section.md", SECTION.into()),
    ]);
    let report = dry_report(&fixture, "seq.yaml", &[], 2);
    let rows = errors(&report);
    assert_eq!(rows.len(), 1, "{report:#?}");
    assert_eq!(rows[0]["code"], REFERENCE);
    assert_eq!(rows[0]["location"]["line"], 8);
    assert_eq!(rows[0]["detail"]["reference"], "./different.md");
    assert_live_refusal(&fixture, "seq.yaml", &[], "different.md");
}

#[test]
fn writing_an_unrelated_key_keeps_the_known_section() {
    let fixture = stage("unrelated-key-known-section", &[
        ("seq.yaml", workflow(NESTED_ROW, "")),
        ("nested.md", root(ROW, "prologue: ./old.md\ninitialize: [{set_frontmatter: [nested.md, ready, true]}]\n", "")),
        ("old.md", OLD_SECTION.into()),
    ]);
    assert_preview(&fixture, "seq.yaml", OLD_SECTION);
    assert_live_prompt(&fixture, "seq.yaml", OLD_SECTION);
}

empty_controls! {
    entry_writes_elsewhere: "seq.yaml", [
        ("seq.yaml", workflow(NESTED_WORKFLOW, "")),
        ("nested.yaml", workflow(NESTED_PROMPT, "initialize: [{set_frontmatter: [other.md, prologue, ./section.md]}]\n")),
        ("nested.md", prompt("", "")),
        ("other.md", "Other.\n".into()), ("section.md", SECTION.into()),
    ], &[], EMPTY, "empty";
    completion_is_after_own_body: "seq.yaml", [
        ("seq.yaml", workflow(NESTED_WORKFLOW, "")),
        ("nested.yaml", workflow(NESTED_PROMPT, &format!("finalize: [{{{ADD_PROLOGUE}}}]\n"))),
        ("nested.md", prompt("", "")),
        ("section.md", SECTION.into()),
    ], &[], EMPTY, "empty";
    entry_ensures_and_edits_unrelated_field: "seq.yaml", [
        ("seq.yaml", workflow(NESTED_WORKFLOW, "")),
        ("nested.yaml", workflow(NESTED_PROMPT, "initialize: [{ensure_file: nested.md}, {set_frontmatter: [nested.md, ready, true]}]\n")),
        ("nested.md", prompt("", "")),
    ], &[], EMPTY, "empty";
    root_body_probe_is_before_task_append: "seq.md", [
        ("seq.md", root("sequence: ./steps.yaml\n", "", "")),
        ("steps.yaml", "sequence: [{name: writer, side_effect: {append_line: [seq.md, Later.]}}, {name: body}]\n".into()),
    ], &[], NO_EXECUTABLE, "empty";
}

#[test]
fn root_references_are_checked_before_start_changes_the_root() {
    let fixture = stage("root-reference-precedes-start", &[
        ("seq.md", root(ROW, "prologue: ./stale.md\nstart: [{set_frontmatter: [seq.md, prologue, ./section.md]}]\n", "")),
        ("section.md", SECTION.into()),
    ]);
    let report = dry_report(&fixture, "seq.md", &[], 2);
    let rows = errors(&report);
    assert_eq!(rows.len(), 1, "{report:#?}");
    assert_eq!(rows[0]["code"], REFERENCE);
    assert_live_refusal(&fixture, "seq.md", &[], "stale.md");
}

fn prompt_after_write(action: &str, frontmatter: &str) -> Vec<(&'static str, String)> {
    vec![
        ("seq.yaml", workflow(&format!("sequence:\n  - name: write\n    side_effect: {{{action}}}\n  - name: reader\n    prompt: ./nested.md\n"), "")),
        ("nested.md", format!("---\n{frontmatter}---\n")),
        ("section.md", SECTION.into()),
        ("blank.md", " \n".into()),
        ("other.md", "---\nready: true\n---\n".into()),
    ]
}

#[test]
fn explicit_chained_prompt_sees_a_section_added_at_its_turn() {
    assert_unchecked_prompt(
        "explicit-chained-added-section", &prompt_after_write(ADD_PROLOGUE, ""),
        "transclusion", "reader", &[SECTION],
    );
}

#[test]
fn explicit_chained_prompt_sees_a_blank_section_replaced_at_its_turn() {
    assert_unchecked_prompt(
        "explicit-chained-replaced-blank", &prompt_after_write(ADD_EPILOGUE, "epilogue: ./blank.md\n"),
        "transclusion", "reader", &[SECTION],
    );
}

empty_controls! {
    explicit_chained_prompt_replacement_elsewhere_keeps_the_empty_failure: "seq.yaml",
        prompt_after_write("set_frontmatter: [other.md, epilogue, ./section.md]", "epilogue: ./blank.md\n"), &[], EMPTY, "empty";
}

#[test]
fn explicit_prompt_static_reference_still_refuses_before_the_writer() {
    let files = prompt_after_write(ADD_PROLOGUE, "prologue: ./stale.md\n");
    let fixture = stage("explicit-reference-precedes-writer", &files);
    let report = dry_report(&fixture, "seq.yaml", &[], 2);
    let rows = errors(&report);
    assert_eq!(rows.len(), 1, "{report:#?}");
    assert_eq!(rows[0]["code"], REFERENCE);
    assert_live_refusal(&fixture, "seq.yaml", &[], "stale.md");
    assert_eq!(fs::read_to_string(fixture.cwd().join("nested.md")).unwrap(), files[1].1);
}

fn inline_written_prompt(name: &str, files: &[(&str, String)], command: &[&str], document: &str, check: &str) {
    let fixture = stage(name, files);
    let marker = fixture.cwd().join("provider.log");
    let path = fixture.cwd().join(document);
    let output = fixture.command().env("PROVIDER_MARKER", &marker).args(command).args(["--dry-run", "--json"]).output().unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|err| panic!("{err}: {output:?}"));
    assert_eq!(output.status.code(), Some(0), "{report:#?}");
    assert!(errors(&report).is_empty(), "{report:#?}");
    assert!(report["diagnostics"].as_array().unwrap().iter().any(|row| row["code"] == "dm.check.not_checked"
        && row["message"].as_str().unwrap().contains(&format!("not checked: {check}"))), "{report:#?}");
    assert!(!marker.exists());
    for (name, before) in files {
        assert_eq!(&fs::read_to_string(fixture.cwd().join(name)).unwrap(), before);
    }
    let output = fixture.command().env("PROVIDER_MARKER", &marker).env("FAKE_INLINE_DOCUMENT", &path)
        .args(command).arg("--silent").output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(fs::read_to_string(marker).unwrap().lines().count(), 1);
    assert!(fs::read_to_string(path).unwrap().contains("Agent-written body."));
}

#[test]
fn explicit_inline_prompt_sees_a_section_added_at_its_turn() {
    inline_written_prompt(
        "explicit-inline-section", &prompt_after_write(ADD_PROLOGUE, "prompt: ''\n"),
        &["sequence", "seq.yaml"], "nested.md", "transclusion",
    );
}

#[test]
fn explicit_inline_prompt_sees_a_prompt_replaced_at_its_turn() {
    inline_written_prompt(
        "explicit-inline-prompt", &prompt_after_write("set_frontmatter: [nested.md, prompt, New.]", "prompt: ''\n"),
        &["sequence", "seq.yaml"], "nested.md", "frontmatter value",
    );
}

fn direct_section(key: &str, destination: &str, inline: bool) -> Vec<(&'static str, String)> {
    let prompt = if inline { "prompt: ''\n" } else { "" };
    vec![
        ("doc.md", format!("---\n{prompt}agent: goose\ninitialize: [{{set_frontmatter: [{destination}, {key}, ./section.md]}}]\n---\n")),
        ("section.md", SECTION.into()),
        ("other.md", "---\nready: true\n---\n".into()),
    ]
}

#[test]
fn direct_compose_initializer_adds_an_absent_section() {
    let files = direct_section("prologue", "doc.md", false);
    let fixture = stage("compose-adds-section", &files);
    let output = fixture.command().args(["compose", "doc.md", "--dry-run", "--json"]).output().unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(0), "{report:#?}");
    assert!(errors(&report).is_empty(), "{report:#?}");
    assert!(report["diagnostics"].as_array().unwrap().iter().any(|row| row["code"] == "dm.check.not_checked"
        && row["message"].as_str().unwrap().contains("not checked: transclusion")));
    assert_eq!(fs::read_to_string(fixture.cwd().join("doc.md")).unwrap(), files[0].1);
    let output = fixture.command().env("FAKE_DIR", fixture.cwd().join("launches"))
        .args(["compose", "doc.md", "--silent"]).output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(fs::read_to_string(fixture.cwd().join("launches/launch-1.txt")).unwrap().trim(), SECTION);
    assert!(!fixture.cwd().join("launches/launch-2.txt").exists());
}

#[test]
fn direct_inline_initializer_adds_an_absent_section() {
    inline_written_prompt(
        "inline-adds-section", &direct_section("epilogue", "./doc.md", true),
        &["inline-compose", "doc.md"], "doc.md", "transclusion",
    );
}

#[test]
fn direct_initializer_adding_a_section_to_a_sibling_keeps_empty_failure() {
    let fixture = stage("compose-section-elsewhere", &direct_section("prologue", "other.md", false));
    let output = fixture.command().args(["compose", "doc.md", "--dry-run", "--json"]).output().unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(2), "{report:#?}");
    let rows = errors(&report);
    assert_eq!(rows.len(), 1, "{report:#?}");
    assert_eq!(rows[0]["code"], EMPTY);
    let output = fixture.command().env("FAKE_DIR", fixture.cwd().join("launches"))
        .args(["compose", "doc.md", "--silent"]).output().unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(!fixture.cwd().join("launches").exists());
}

#[test]
fn a_section_expression_reads_the_rewritten_key_at_the_body_turn() {
    let fixture = stage("nested-section-expression-reread", &[
        ("seq.yaml", workflow(NESTED_WORKFLOW, "")),
        ("nested.yaml", workflow(NESTED_PROMPT, "initialize: [{set_frontmatter: [nested.md, which, ./section.md]}]\n")),
        ("nested.md", prompt("which: ./old.md\nprologue: '{{ which }}'\n", BODY)),
        ("section.md", SECTION.into()),
        ("old.md", OLD_SECTION.into()),
    ]);
    let report = dry_report(&fixture, "seq.yaml", &[], 0);
    assert!(errors(&report).is_empty(), "{report:#?}");
    assert!(report["diagnostics"].as_array().unwrap().iter().any(|row|
        row["code"] == "dm.check.not_checked" && row["message"].as_str().unwrap().contains("reads `which`")));
    assert_preview(&fixture, "seq.yaml", BODY);
    let output = run(&fixture, "seq.yaml", &["--silent"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let prompt = fs::read_to_string(fixture.cwd().join("launches/launch-1.txt")).unwrap();
    assert!(prompt.contains(SECTION) && prompt.contains(BODY) && !prompt.contains(OLD_SECTION), "{prompt}");
}

#[test]
fn a_body_condition_reads_the_rewritten_key_at_the_body_turn() {
    let fixture = stage("nested-body-condition-reread", &[
        ("seq.yaml", workflow(NESTED_WORKFLOW, "")),
        ("nested.yaml", workflow(NESTED_PROMPT, "initialize: [{set_frontmatter: [nested.md, ready, true]}]\n")),
        ("nested.md", prompt("ready: false\n",
            "::block when=\"ready\"\nThe body supplies the prompt.\n::end-block\n")),
    ]);
    let report = dry_report(&fixture, "seq.yaml", &[], 0);
    assert!(errors(&report).is_empty(), "{report:#?}");
    assert!(report["diagnostics"].as_array().unwrap().iter().any(|row| row["code"] == "dm.check.not_checked"
        && row["message"].as_str().unwrap().contains("`::block` condition")), "{report:#?}");
    assert_live_prompt(&fixture, "seq.yaml", BODY);
}

#[test]
fn a_nested_reference_policy_rewrite_defers_the_old_warning() {
    let fixture = stage("nested-reference-policy-reread", &[
        ("seq.yaml", workflow(NESTED_WORKFLOW, "")),
        ("nested.yaml", workflow(SELECTED_BODY, "initialize: [{set_frontmatter: [nested.md, ignore_invalid, false]}]\n")),
        ("nested.md", prompt("rows: [{name: body}]\nignore_invalid: true\n",
            "Body.\n\n::file ./missing.md\n")),
    ]);
    let report = dry_report(&fixture, "seq.yaml", &[], 0);
    assert!(report["diagnostics"].as_array().unwrap().iter().any(|row|
        row["code"] == "dm.check.not_checked" && row["message"].as_str().unwrap().contains("`ignore_invalid`")), "{report:#?}");
    assert!(report["diagnostics"].as_array().unwrap().iter().all(|row| row["code"] != REFERENCE), "{report:#?}");
    assert_live_refusal(&fixture, "seq.yaml", &[], "missing.md");
}

#[test]
fn append_leaves_the_body_unchecked_and_rehearses_its_known_section() {
    let fixture = stage("append-preserves-known-section", &[
        ("seq.yaml", workflow(NESTED_WORKFLOW, "")),
        ("nested.yaml", workflow(NESTED_PROMPT, &format!("initialize: [{{{BODY_WRITE}}}]\n"))),
        ("nested.md", prompt("prologue: ./old.md\n", BODY)),
        ("old.md", OLD_SECTION.into()),
    ]);
    let report = dry_report(&fixture, "seq.yaml", &[], 0);
    assert!(errors(&report).is_empty(), "{report:#?}");
    assert!(report["diagnostics"].as_array().unwrap().iter().any(|row| row["code"] == "dm.check.not_checked"
        && row["message"].as_str().unwrap().contains("not checked: prompt body")), "{report:#?}");
    assert_preview(&fixture, "seq.yaml", OLD_SECTION);
    let output = run(&fixture, "seq.yaml", &["--silent"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let prompt = fs::read_to_string(fixture.cwd().join("launches/launch-1.txt")).unwrap();
    assert!(prompt.contains(OLD_SECTION) && prompt.contains(BODY) && prompt.contains(SECTION), "{prompt}");
}

#[test]
fn append_can_finish_an_open_body_directive() {
    let fixture = stage("append-finishes-open-block", &[
        ("seq.yaml", workflow(NESTED_WORKFLOW, "")),
        ("nested.yaml", workflow(NESTED_PROMPT, "initialize: [{append_line: [nested.md, '::end-block']}]\n")),
        ("nested.md", prompt("",
            "::block when=\"true\"\nThe body supplies the prompt.\n")),
    ]);
    let report = dry_report(&fixture, "seq.yaml", &[], 0);
    assert!(errors(&report).is_empty(), "{report:#?}");
    assert!(report["diagnostics"].as_array().unwrap().iter().any(|row| row["code"] == "dm.check.not_checked"
        && row["message"].as_str().unwrap().contains("not checked: prompt body")), "{report:#?}");
    assert_live_prompt(&fixture, "seq.yaml", BODY);
}

#[test]
fn append_elsewhere_keeps_an_open_body_directive_error() {
    let fixture = stage("unrelated-append-open-block", &[
        ("seq.yaml", workflow(NESTED_ROW, "")),
        ("nested.md", root(ROW, "initialize: [{append_line: [other.md, '::end-block']}]\n",
            "::block when=\"true\"\nThe body supplies the prompt.\n")),
    ]);
    let report = dry_report(&fixture, "seq.yaml", &[], 2);
    let rows = errors(&report);
    assert_eq!(rows.len(), 1, "{report:#?}");
    assert_eq!(rows[0]["code"], "directive/unclosed");
    assert_live_refusal(&fixture, "seq.yaml", &[], "Unclosed Directive");
}

#[test]
fn an_old_blank_root_section_is_checked_before_start_replaces_it() {
    let fixture = stage("early-blank-root-section", &[
        ("seq.md", root(ROW, "prologue: ./blank.md\nstart: [{set_frontmatter: [seq.md, prologue, ./section.md]}]\n", "")),
        ("blank.md", " \n".into()),
        ("section.md", SECTION.into()),
    ]);
    let report = dry_report(&fixture, "seq.md", &[], 2);
    let rows = errors(&report);
    assert_eq!(rows.len(), 1, "{report:#?}");
    assert_eq!(rows[0]["code"], EMPTY);
    assert_live_refusal(&fixture, "seq.md", &[], "empty");
}

#[test]
fn root_initializer_rewrite_only_reaches_the_root_body_after_preflight() {
    let fixture = stage("root-init-section-after-probe", &[
        ("seq.md", root(ROW, "initialize: [{set_frontmatter: [seq.md, prologue, ./section.md]}]\n", BODY)),
        ("section.md", SECTION.into()),
    ]);
    let report = dry_report(&fixture, "seq.md", &[], 0);
    assert!(report["diagnostics"].as_array().unwrap().iter().any(|row|
        row["code"] == "dm.check.not_checked" && row["message"].as_str().unwrap().contains("not checked: transclusion")), "{report:#?}");
    assert_preview(&fixture, "seq.md", BODY);
    let output = run(&fixture, "seq.md", &["--silent"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let prompt = fs::read_to_string(fixture.cwd().join("launches/launch-1.txt")).unwrap();
    assert!(prompt.contains(SECTION) && prompt.contains(BODY), "{prompt}");
}

#[test]
fn root_initializer_rewrite_before_nested_graph_discovery_stays_unchecked() {
    let files = [
        ("seq.yaml", workflow(NESTED_ROW, &format!("initialize: [{{{ADD_PROLOGUE}}}]\n"))),
        ("nested.md", root(ROW, "", "")),
        ("section.md", SECTION.into()),
    ];
    let fixture = stage("root-init-rewrites-nested-graph", &files);
    let report = dry_report(&fixture, "seq.yaml", &[], 0);
    assert!(report["diagnostics"].as_array().unwrap().iter().any(|row|
        row["code"] == "dm.check.not_checked" && row["message"].as_str().unwrap().contains("nested.md")), "{report:#?}");
    assert_eq!(fs::read_to_string(fixture.cwd().join("nested.md")).unwrap(), files[1].1);
    assert_live_prompt(&fixture, "seq.yaml", SECTION);
}

fn selected_markdown_after_write(destination: &str) -> Vec<(&'static str, String)> {
    vec![
        ("seq.yaml", workflow(
            &format!("sequence:\n  - name: write\n    side_effect: {{set_frontmatter: [{destination}, prologue, ./section.md]}}\n  - name: outer\n    sequence: './nested.md -> rows'\n"),
            "")),
        ("nested.md", "---\nrows: [{name: body}]\nprologue: '{{ 3 / 0 }}'\n---\n".into()),
        ("section.md", SECTION.into()),
        ("other.md", "Other.\n".into()),
    ]
}

#[test]
fn selected_markdown_does_not_evaluate_an_obsolete_section_expression() {
    assert_unchecked_prompt(
        "selected-obsolete-section", &selected_markdown_after_write("nested.md"),
        "transclusion", "body", &[SECTION],
    );
}

#[test]
fn selected_markdown_still_evaluates_an_unmodified_section_expression() {
    let fixture = stage("selected-unchanged-section", &selected_markdown_after_write("other.md"));
    let report = dry_report(&fixture, "seq.yaml", &[], 2);
    let rows = errors(&report);
    assert_eq!(rows.len(), 1, "{report:#?}");
    assert_eq!(rows[0]["code"], "expression/arguments/invalid-value");
    let output = run(&fixture, "seq.yaml", &["--silent"]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(!fixture.cwd().join("launches").exists());
}

#[test]
fn a_nested_raw_yaml_list_still_requires_a_markdown_body_source() {
    let fixture = stage("raw-yaml-ineligible-for-body", &[
        ("seq.yaml", workflow("sequence: [{name: outer, sequence: ./nested.yaml}]\n",
            "start: [{append_line: [nested.yaml, '# Later.']}]\n")),
        ("nested.yaml", "- name: body\n".into()),
    ]);
    let report = dry_report(&fixture, "seq.yaml", &[], 2);
    let rows = errors(&report);
    assert_eq!(rows.len(), 1, "{report:#?}");
    assert!(rows[0]["message"].as_str().unwrap().contains("is not a Markdown document"), "{report:#?}");
    assert_live_refusal(&fixture, "seq.yaml", &[], "is not a Markdown document");
}

fn projected_task_values(action: &str, frontmatter: &str) -> Vec<(&'static str, String)> {
    vec![
        ("seq.yaml", workflow(
            &format!("sequence:\n  - name: writer\n    side_effect: {{{action}}}\n  - name: outer\n    sequence: './nested.md -> rows'\n"),
            "patch: {ready: true}\n")),
        ("nested.md", format!("---\nrows: [{{name: body}}]\n{frontmatter}---\n::block when=\"ready\"\n{BODY}\n::end-block\n")),
        ("other.md", "Other.\n".into()),
    ]
}

#[test]
fn a_task_reread_skips_the_rewritten_ordinary_expression() {
    let files = projected_task_values("set_frontmatter: [nested.md, ready, true]", "ready: '{{ 3 / 0 }}'\n");
    let fixture = stage("rewrite-ordinary-expression", &files);
    let report = dry_report(&fixture, "seq.yaml", &[], 0);
    assert!(errors(&report).is_empty(), "{report:#?}");
    assert!(report["diagnostics"].as_array().unwrap().iter().any(|row|
        row["code"] == "dm.check.not_checked" && row["message"].as_str().unwrap().contains("`::block` condition")), "{report:#?}");
    assert_eq!(fs::read_to_string(fixture.cwd().join("nested.md")).unwrap(), files[1].1);
    assert_live_prompt(&fixture, "seq.yaml", BODY);
}

#[test]
fn an_unrelated_key_keeps_the_ordinary_expression_refusal() {
    let files = projected_task_values("set_frontmatter: [nested.md, other, true]", "ready: '{{ 3 / 0 }}'\n");
    let fixture = stage("keep-ordinary-expression", &files);
    let report = dry_report(&fixture, "seq.yaml", &[], 2);
    let rows = errors(&report);
    assert_eq!(rows.len(), 1, "{report:#?}");
    assert!(rows[0]["message"].as_str().unwrap().contains("Division by zero"), "{report:#?}");
    assert_live_refusal(&fixture, "seq.yaml", &[], "Division by zero");
}

#[test]
fn an_unknown_merge_can_supply_an_absent_document_value() {
    let files = projected_task_values("merge_frontmatter: [nested.md, '{{ patch }}']", "");
    let fixture = stage("merge-adds-ordinary-value", &files);
    let report = dry_report(&fixture, "seq.yaml", &[], 0);
    let rows = report["diagnostics"].as_array().unwrap();
    assert!(rows.iter().all(|row| row["code"] != "interpolate/undefined-untyped" && row["code"] != "condition/undefined-untyped"), "{report:#?}");
    assert!(rows.iter().any(|row| row["code"] == "dm.check.not_checked"
        && row["message"].as_str().unwrap().contains("not checked: preview")), "{report:#?}");
    assert_eq!(fs::read_to_string(fixture.cwd().join("nested.md")).unwrap(), files[1].1);
    assert_live_prompt(&fixture, "seq.yaml", BODY);
}

#[test]
fn an_unknown_merge_into_another_file_keeps_the_empty_verdict() {
    let files = projected_task_values("merge_frontmatter: [other.md, '{{ patch }}']", "ready: false\n");
    let fixture = stage("unrelated-unknown-merge", &files);
    let report = dry_report(&fixture, "seq.yaml", &[], 2);
    let rows = errors(&report);
    assert_eq!(rows.len(), 1, "{report:#?}");
    assert_eq!(rows[0]["code"], EMPTY, "{report:#?}");
    assert_live_refusal(&fixture, "seq.yaml", &[], "empty");
}

#[test]
fn the_root_probe_keeps_its_empty_verdict_before_an_unknown_merge() {
    let steps = "sequence:\n  - name: writer\n    side_effect: {merge_frontmatter: [seq.md, '{{ patch }}']}\n  - name: body\n";
    let source = root(
        "sequence: ./steps.yaml\n",
        "patch: {ready: true}\nready: false\n",
        "::block when=\"ready\"\nBody.\n::end-block\n",
    );
    let fixture = stage("root-probe-before-unknown-merge", &[("seq.md", source), ("steps.yaml", steps.into())]);
    let report = dry_report(&fixture, "seq.md", &[], 2);
    let rows = errors(&report);
    assert_eq!(rows.len(), 1, "{report:#?}");
    assert_eq!(rows[0]["code"], EMPTY, "{report:#?}");
    assert_live_refusal(&fixture, "seq.md", &[], "empty");
}
