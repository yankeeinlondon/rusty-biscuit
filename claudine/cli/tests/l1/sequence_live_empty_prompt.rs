//! Empty chained prompts keep their cause and remedy through a live task result.

use std::{fs, process::Output};

use rstest::rstest;
use serde_json::{Value, json};

use crate::common::{CliProcessFixture, marks_in, strip_ansi};

const BODY: &str = "Review the patch.\n";
const BLOCK: &str = "::block when=\"review\"\nReview the patch.\n::end-block\n";
const CONDITION: &str = "Every block was left out because its condition was false";
const BLOCK_HINT: &str = "Supply values that make a condition true";
const BODY_HINT: &str = "Write the body text.";
const RENDERED_HINT: &str = "Add text to the body";
const CHILD: &str = "prompt.md";
const ENABLED_BLOCK: &str = "::block when=\"true\"\n{{ blank }}\n::end-block\n";

#[derive(Clone, Copy)]
enum Route {
    Prompt,
    Standalone,
    Nested,
    Serial,
    ParallelCatalog,
    Loop,
    NestedBody,
}

impl Route {
    fn stage(self, corrected: bool) -> CliProcessFixture {
        let fixture = CliProcessFixture::named("sequence-live-empty-prompt");
        fixture.install_fake_provider("goose");
        let review = if corrected { "review: true\n" } else { "review: false\n" };
        let (root, fields, body) = match self {
            Self::Prompt => (
                "sequence: [{name: review-task, prompt: ./prompt.md}]\nfailure:\n  - append_line: [task-error.log, '{{ err.code }} {{ err.message }}']\nblocked:\n  - append_line: [blocked.log, 'blocked']\n",
                "",
                if corrected { BODY } else { "" },
            ),
            Self::Standalone => {
                write(&fixture, "task.yaml", "kind: task\nname: standalone-task\nprompt: ./prompt.md\n");
                ("sequence: [{name: standalone-task, task: ./task.yaml}]\n", "", " \t \n")
            }
            Self::Nested => {
                write(&fixture, "nested.yaml",
                    "kind: sequence\nsequence: [{name: review-task, prompt: ./prompt.md}]\n",
                );
                ("sequence: [{name: nested-step, sequence: ./nested.yaml}]\n", review, BLOCK)
            }
            Self::Serial => (
                "sequence:\n  - name: serial-step\n    group:\n      max_parallel: 1\n      tasks: [{name: failed-leg, prompt: ./prompt.md}]\n",
                "blank: ''\n",
                "{{ blank }}\n",
            ),
            Self::ParallelCatalog => {
                write(&fixture, "groups.yaml", "kind: group-catalog\ngroups:\n  - name: selected\n    max_parallel: 2\n    tasks:\n      - {name: failed-leg, prompt: ./prompt.md}\n      - {name: healthy-leg, prompt: ./healthy.md}\n");
                write(&fixture, "healthy.md", "Independent healthy prompt.\n");
                ("sequence: [{name: catalog-step, group: selected@./groups.yaml}]\n", review, BLOCK)
            }
            Self::Loop => {
                let fields = format!("{review}loop: {{until: 'loop.count >= 1', max: 1}}\n");
                write(&fixture, CHILD, &document(&fields, BLOCK));
                ("sequence: [{name: loop-step, prompt: ./prompt.md}]\n", "", "")
            }
            Self::NestedBody => {
                write(&fixture, "nested.md", &document(
                    &format!("kind: sequence\n{review}sequence: [{{name: review-task}}]\n"),
                    BLOCK,
                ));
                ("sequence: [{name: nested-step, sequence: ./nested.md}]\n", "", "")
            }
        };
        write(&fixture, "root.yaml", &format!("kind: sequence\nagent: goose\n{root}"));
        if !matches!(self, Self::Loop | Self::NestedBody) {
            write(&fixture, CHILD, &document(fields, body));
        }
        fixture
    }
}

fn document(fields: &str, body: &str) -> String {
    format!("---\nagent: goose\n{fields}---\n{body}")
}

fn write(fixture: &CliProcessFixture, file: &str, text: &str) {
    fs::write(fixture.cwd().join(file), text).unwrap();
}

fn run(fixture: &CliProcessFixture, args: &[&str]) -> Output {
    fixture.command()
        .env("FAKE_DIR", fixture.cwd().join("launches"))
        .args(args).output().unwrap()
}

fn stderr(output: &Output) -> String {
    strip_ansi(&String::from_utf8_lossy(&output.stderr))
        .lines()
        .map(|line| line.trim_start_matches(['┃', '│', '|']).trim())
        .flat_map(str::split_whitespace)
        .collect::<Vec<_>>()
        .join(" ")
}

fn launched_prompt(fixture: &CliProcessFixture) -> String {
    let launches = fixture.cwd().join("launches");
    assert!(!launches.join("launch-2.txt").exists());
    fs::read_to_string(launches.join("launch-1.txt")).unwrap()
}

#[rstest]
#[case::prompt(Route::Prompt, "review-task", CHILD, "Nothing is written after the frontmatter", BODY_HINT, None)]
#[case::standalone(Route::Standalone, "standalone-task", CHILD, "holds only whitespace", BODY_HINT, None)]
#[case::nested(Route::Nested, "nested-step", CHILD, CONDITION, BLOCK_HINT, Some(5))]
#[case::serial_group(Route::Serial, "failed-leg", CHILD, "rendered to nothing", RENDERED_HINT, None)]
#[case::parallel_catalog(Route::ParallelCatalog, "failed-leg", CHILD, CONDITION, BLOCK_HINT, Some(5))]
#[case::looping_prompt(Route::Loop, "loop-step", CHILD, CONDITION, BLOCK_HINT, Some(6))]
#[case::nested_body(Route::NestedBody, "nested-step", "nested.md", CONDITION, BLOCK_HINT, Some(7))]
fn live_task_reports_the_body_cause(
    #[case] route: Route,
    #[case] occurrence: &str,
    #[case] file: &str,
    #[case] cause: &str,
    #[case] hint: &str,
    #[case] line: Option<usize>,
) {
    let fixture = route.stage(false);
    let output = run(&fixture, &["sequence", "root.yaml"]);
    let report = stderr(&output);
    assert_eq!(output.status.code(), Some(1), "{report}");
    assert!(report.contains("step 1/1 failed"), "{report}");
    assert!(!report.contains("Sequence preflight found"), "{report}");
    for expected in [occurrence, file, cause, hint] {
        assert!(report.contains(expected), "missing {expected:?} in {report}");
    }
    if let Some(line) = line {
        assert!(report.contains("- `review`") && !report.contains("`review` at line"), "{report}");
        assert!(marks_in(fixture.cwd(), &strip_ansi(&String::from_utf8_lossy(&output.stderr)), &format!("{file}:{line}")), "the opener is marked: {report}");
    } else {
        assert!(!report.contains("its condition was false"), "{report}");
    }
    assert!(!report.contains("in frontmatter `prompt:`"), "{report}");
    if matches!(route, Route::ParallelCatalog) {
        assert!(report.contains("healthy-leg") && report.contains("succeeded"), "{report}");
        assert_eq!(launched_prompt(&fixture).trim(), "Independent healthy prompt.");
    } else {
        assert!(!fixture.cwd().join("launches").exists(), "{report}");
    }
    if matches!(route, Route::Prompt) {
        let lifecycle = fs::read_to_string(fixture.cwd().join("task-error.log")).unwrap();
        assert!(lifecycle.starts_with("body/empty ") && lifecycle.contains(cause), "{lifecycle}");
        assert!(!fixture.cwd().join("blocked.log").exists());
    }
}

#[rstest]
#[case::prompt(Route::Prompt)]
#[case::nested(Route::Nested)]
#[case::looping_prompt(Route::Loop)]
#[case::nested_body(Route::NestedBody)]
fn restoring_body_content_launches_the_same_task(#[case] route: Route) {
    let fixture = route.stage(true);
    let output = run(&fixture, &["sequence", "root.yaml"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(launched_prompt(&fixture).trim(), BODY.trim());
    assert!(!fixture.cwd().join("task-error.log").exists());
}

#[rstest]
#[case::nested(Route::Nested, CHILD, 5, ["nested-step", "review-task"])]
#[case::parallel_catalog(Route::ParallelCatalog, CHILD, 5, ["catalog-step", "failed-leg"])]
#[case::nested_body(Route::NestedBody, "nested.md", 7, ["nested-step", "review-task"])]
fn the_dry_report_keeps_the_task_occurrence(
    #[case] route: Route,
    #[case] file: &str,
    #[case] line: usize,
    #[case] occurrence: [&str; 2],
) {
    let fixture = route.stage(false);
    let output = run(&fixture, &["sequence", "root.yaml", "--dry-run", "--json"]);
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let errors: Vec<_> = report["diagnostics"].as_array().unwrap().iter()
        .filter(|row| row["severity"] == "error").collect();
    assert_eq!(errors.len(), 1, "{report:#}");
    let row = errors[0];
    assert_eq!(row["code"], "body/empty", "{row}");
    assert_eq!(row["detail"]["reason"], "excluded_blocks", "{row}");
    assert_eq!((&row["detail"]["blocks"][0]["condition"], &row["detail"]["blocks"][0]["line"]), (&json!("review"), &json!(line)), "{row}");
    assert!(row["message"].as_str().unwrap().contains(BLOCK_HINT), "{row}");
    assert!(row["location"]["file"].as_str().unwrap().ends_with(file), "{row}");
    let trail: Vec<_> = row["trail"].as_array().unwrap().iter()
        .map(|frame| frame["label"].as_str().unwrap()).collect();
    assert_eq!(trail, occurrence, "{row}");
    assert!(!fixture.cwd().join("launches").exists());
}

#[test]
fn the_catalog_preview_keeps_the_healthy_leg() {
    let fixture = Route::ParallelCatalog.stage(false);
    let output = run(&fixture, &["sequence", "root.yaml", "--dry-run"]);
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "Independent healthy prompt.");
    assert!(!fixture.cwd().join("launches").exists());
}

#[rstest]
#[case::direct_compose(&["compose", CHILD], 5)]
#[case::invocation_body(&["sequence", CHILD], 6)]
fn body_failure_controls_keep_their_cause_and_hint(#[case] args: &[&str], #[case] line: usize) {
    let fixture = CliProcessFixture::named("sequence-live-empty-body-control");
    fixture.install_fake_provider("goose");
    let fields = if args[0] == "sequence" {
        "review: false\nsequence: [{name: review-body}]\n"
    } else {
        "review: false\n"
    };
    write(&fixture, CHILD, &document(fields, BLOCK));
    let output = run(&fixture, args);
    let report = stderr(&output);
    assert_eq!(output.status.code(), Some(1), "{report}");
    assert!(report.contains("- `review`") && !report.contains("`review` at line") && report.contains(BLOCK_HINT), "{report}");
    assert!(marks_in(fixture.cwd(), &strip_ansi(&String::from_utf8_lossy(&output.stderr)), &format!("{CHILD}:{line}")), "the opener is marked: {report}");
    assert!(!fixture.cwd().join("launches").exists(), "{report}");
}

#[rstest]
#[case::empty_at_task_turn(false, 1)]
#[case::still_has_content(true, 0)]
fn a_root_body_step_uses_the_condition_at_its_turn(#[case] review: bool, #[case] exit: i32) {
    let fixture = CliProcessFixture::named("sequence-live-empty-root-body");
    fixture.install_fake_provider("goose");
    write(&fixture, "root.yaml", "kind: sequence\nagent: goose\nreview: true\nsequence:\n  - {name: writer, prompt: ./writer.md}\n  - {name: body-task, prompt: ./body.md}\n");
    write(&fixture, "body.md", &document("", BLOCK));
    write(&fixture, "writer.md", &document(
        &format!("success:\n  - set: {{review: {review}}}\n"),
        "Writer prompt.\n",
    ));
    let output = run(&fixture, &["sequence", "root.yaml"]);
    let report = stderr(&output);
    assert_eq!(output.status.code(), Some(exit), "{report}");
    let launches = fixture.cwd().join("launches");
    assert_eq!(fs::read_to_string(launches.join("launch-1.txt")).unwrap().trim(), "Writer prompt.");
    if review {
        assert_eq!(fs::read_to_string(launches.join("launch-2.txt")).unwrap().trim(), BODY.trim());
        assert!(!report.contains(BLOCK_HINT), "{report}");
    } else {
        assert!(report.contains("step 2/2 failed") && !report.contains("Sequence preflight found"), "{report}");
        assert!(!report.contains("`review` at line"), "{report}");
        for expected in ["body-task", "body.md", CONDITION, "- `review`", "▶ ::block", BLOCK_HINT] {
            assert!(report.contains(expected), "missing {expected:?} in {report}");
        }
        assert!(!launches.join("launch-2.txt").exists());
    }
}

#[test]
fn a_chained_prompt_handoff_keeps_the_target_body_cause() {
    let fixture = CliProcessFixture::named("sequence-live-empty-handoff");
    fixture.install_fake_provider("goose");
    write(&fixture, "root.yaml", "kind: sequence\nagent: goose\nsequence: [{name: handoff-task, prompt: ./prompt.md}]\n");
    write(&fixture, CHILD, &document(
        "initialize:\n  - proxy: {target: './target.md'}\n",
        "Original prompt.\n",
    ));
    write(&fixture, "target.md", &document("review: false\n", BLOCK));
    let output = run(&fixture, &["sequence", "root.yaml"]);
    let report = stderr(&output);
    assert_eq!(output.status.code(), Some(1), "{report}");
    for expected in ["handoff-task", "target.md", CONDITION, BLOCK_HINT] {
        assert!(report.contains(expected), "missing {expected:?} in {report}");
    }
    assert!(!fixture.cwd().join("launches").exists(), "{report}");
}

#[derive(Clone, Copy)]
enum MixedRoute {
    Compose,
    Group,
    Invocation,
}

impl MixedRoute {
    fn stage(self, blank: &str) -> (CliProcessFixture, [&'static str; 2]) {
        let fixture = CliProcessFixture::named("mixed-empty-body");
        fixture.install_fake_provider("goose");
        let fields = format!("review: false\nblank: '{blank}'\n");
        let enabled_body = format!("{BLOCK}{ENABLED_BLOCK}");
        let outside_body = format!("{BLOCK}\n{{{{ blank }}}}\n");
        let args = match self {
            Self::Compose => {
                write(&fixture, CHILD, &document(&fields, &enabled_body));
                ["compose", CHILD]
            }
            Self::Group => {
                write(&fixture, CHILD, &document(&fields, &outside_body));
                write(&fixture, "group.yaml", "kind: sequence\nagent: goose\nsequence:\n  - name: serial-step\n    group:\n      max_parallel: 1\n      tasks: [{name: failed-leg, prompt: ./prompt.md}]\nfailure:\n  - append_line: [task-error.log, '{{ err.code }} {{ err.message }}']\n");
                ["sequence", "group.yaml"]
            }
            Self::Invocation => {
                write(&fixture, CHILD, &document(&format!("{fields}sequence: [{{name: body-task}}]\n"), &outside_body));
                ["sequence", CHILD]
            }
        };
        (fixture, args)
    }
}

#[rstest]
#[case::direct(MixedRoute::Compose)]
#[case::group(MixedRoute::Group)]
#[case::invocation(MixedRoute::Invocation)]
fn a_mixed_empty_body_is_generic_in_the_live_failure(#[case] route: MixedRoute) {
    let (fixture, args) = route.stage("");
    let result = run(&fixture, &args);
    let report = stderr(&result);
    assert_eq!(result.status.code(), Some(1), "{report}");
    assert!(report.contains(CHILD), "{report}");
    assert!(report.contains("rendered to nothing") && report.contains(RENDERED_HINT), "{report}");
    assert!(!report.contains("every block") && !report.contains(BLOCK_HINT), "{report}");
    assert!(!fixture.cwd().join("launches").exists(), "{report}");
    match route {
        MixedRoute::Group => {
            assert!(report.contains("step 1/1 failed") && report.contains("failed-leg"), "{report}");
            assert!(!report.contains("Sequence preflight found"), "{report}");
            let lifecycle = fs::read_to_string(fixture.cwd().join("task-error.log")).unwrap();
            assert!(lifecycle.starts_with("body/empty ") && lifecycle.contains("rendered to nothing"), "{lifecycle}");
        }
        MixedRoute::Invocation => assert!(report.contains("The run stopped at:"), "{report}"),
        MixedRoute::Compose => {}
    }
}

#[rstest]
#[case::direct(MixedRoute::Compose)]
#[case::group(MixedRoute::Group)]
#[case::invocation(MixedRoute::Invocation)]
fn a_mixed_empty_body_is_generic_in_the_dry_finding(#[case] route: MixedRoute) {
    let (fixture, args) = route.stage("");
    let output = run(&fixture, &[args[0], args[1], "--dry-run", "--json"]);
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let rows: Vec<_> = report["diagnostics"].as_array().unwrap().iter()
        .filter(|row| row["severity"] == "error").collect();
    let [row] = rows.as_slice() else { panic!("{report:#}") };
    assert_eq!(row["code"], "body/empty", "{row}");
    assert_eq!(row["detail"]["reason"], "empty_rendered", "{row}");
    assert!(row["message"].as_str().unwrap().contains(RENDERED_HINT), "{row}");
    assert!(row["location"]["file"].as_str().unwrap().ends_with(CHILD), "{row}");
    assert!(row["location"]["line"].is_null() && row["location"]["column"].is_null(), "{row}");
    if matches!(route, MixedRoute::Group) {
        let trail: Vec<_> = row["trail"].as_array().unwrap().iter()
            .map(|frame| frame["label"].as_str().unwrap()).collect();
        assert_eq!(trail, ["serial-step", "failed-leg"], "{row}");
    }
    assert!(!fixture.cwd().join("launches").exists());
}

#[test]
fn a_visible_value_in_the_mixed_group_lets_the_leg_launch() {
    let (fixture, args) = MixedRoute::Group.stage("Visible prompt.");
    let output = run(&fixture, &args);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(launched_prompt(&fixture).trim(), "Visible prompt.");
    assert!(!fixture.cwd().join("task-error.log").exists());
}

#[rstest]
#[case::direct_prologue("prologue", false)]
#[case::direct_epilogue("epilogue", false)]
#[case::task_prologue("prologue", true)]
#[case::task_epilogue("epilogue", true)]
fn an_empty_section_offers_an_edit_that_supplies_text(
    #[case] section: &str,
    #[case] task: bool,
    #[values(false, true)] live: bool,
) {
    let fixture = Route::Prompt.stage(false);
    write(&fixture, CHILD, &document(&format!("{section}: ./section.md\n"), ""));
    write(&fixture, "section.md", "---\nblank: ''\n---\n{{ blank }}\n");
    let args = if task { ["sequence", "root.yaml"] } else { ["compose", CHILD] };

    if live {
        let live = run(&fixture, &args);
        let report = stderr(&live);
        assert_eq!(live.status.code(), Some(1), "{report}");
        assert!(report.contains("rendered to nothing") && report.contains(RENDERED_HINT), "{report}");
        assert!(!report.contains("The body has content"), "{report}");
        if task {
            assert!(report.contains("step 1/1 failed") && report.contains("review-task"), "{report}");
            let lifecycle = fs::read_to_string(fixture.cwd().join("task-error.log")).unwrap();
            assert!(lifecycle.starts_with("body/empty ") && lifecycle.contains("rendered to nothing"), "{lifecycle}");
        }
    } else {
        let dry = run(&fixture, &[args[0], args[1], "--dry-run", "--json"]);
        assert_eq!(dry.status.code(), Some(2), "{dry:?}");
        let report: Value = serde_json::from_slice(&dry.stdout).unwrap();
        let rows: Vec<_> = report["diagnostics"].as_array().unwrap().iter()
            .filter(|row| row["severity"] == "error").collect();
        let [row] = rows.as_slice() else { panic!("{report:#}") };
        assert_eq!(row["code"], "body/empty", "{row}");
        assert_eq!(row["detail"]["reason"], "empty_rendered", "{row}");
        assert!(row["message"].as_str().unwrap().contains(RENDERED_HINT), "{row}");
        assert!(row["location"]["file"].as_str().unwrap().ends_with(CHILD), "{row}");
        assert!(row["location"]["line"].is_null() && row["location"]["column"].is_null(), "{row}");
    }
    assert!(!fixture.cwd().join("launches").exists());
}

#[test]
fn a_section_with_text_launches_a_bodyless_chained_task() {
    let fixture = Route::Prompt.stage(false);
    write(&fixture, CHILD, &document("prologue: ./section.md\n", ""));
    write(&fixture, "section.md", "Text from the section.\n");
    let live = run(&fixture, &["sequence", "root.yaml"]);
    assert_eq!(live.status.code(), Some(0), "{}", stderr(&live));
    assert_eq!(launched_prompt(&fixture).trim(), "Text from the section.");
}

#[rstest]
#[case::include("", "::file ./content.md\n")]
#[case::prologue("prologue: ./content.md\n", "")]
#[case::epilogue("epilogue: ./content.md\n", "")]
fn a_blank_included_body_is_independent_of_the_false_block(#[case] fields: &str, #[case] body: &str) {
    let fixture = CliProcessFixture::named("empty-sections-beside-block");
    fixture.install_fake_provider("goose");
    write(&fixture, CHILD, &document(&format!("review: false\nblank: ''\n{fields}"), &format!("{BLOCK}\n{body}")));
    write(&fixture, "content.md", "{{ blank }}\n");
    let output = run(&fixture, &["compose", CHILD, "--dry-run", "--json"]);
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let rows: Vec<_> = report["diagnostics"].as_array().unwrap().iter()
        .filter(|row| row["severity"] == "error").collect();
    let [row] = rows.as_slice() else { panic!("{report:#}") };
    assert_eq!(row["code"], "body/empty", "{row}");
    assert_eq!(row["detail"]["reason"], "empty_rendered", "{row}");
    assert!(row["message"].as_str().unwrap().contains(RENDERED_HINT), "{row}");
    assert!(row["location"]["line"].is_null(), "{row}");
    assert!(!fixture.cwd().join("launches").exists());
}
