//! L1: `--dry-run` grades a prompt's required, non-`eager` properties with
//! the completion analysis the real run's admission check uses, for the
//! proposed invocation: a proven refusal of `compose` is an error (exit 2),
//! every other completion finding a warning (exit 1), and a property an
//! early writer, a caller, or an inline prompt's own wording accounts for is
//! clean. The finding is the registered `output/required-property` row at
//! the property's declaration, and it replaces the generic missing input.

use std::fs;

use serde_json::Value;

use crate::common::{CliProcessFixture, strip_ansi};

const CODE: &str = "output/required-property";

/// A fixture with the compiled fake installed as `goose` and `files`
/// written into its launch directory.
fn stage(name: &str, files: &[(&str, &str)]) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    fixture.install_fake_provider("goose");
    for (path, text) in files {
        fs::write(fixture.cwd().join(path), text).unwrap();
    }
    fixture
}

/// `claudine <args> --dry-run`, asserting its exit code and that nothing
/// launched or ran: no provider launch and no lifecycle marker.
fn dry(fixture: &CliProcessFixture, args: &[&str], exit: i32) -> std::process::Output {
    let output = fixture
        .command()
        .env("NO_COLOR", "1")
        .env("FAKE_DIR", fixture.cwd().join("launches"))
        .args(args)
        .arg("--dry-run")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(exit), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(!fixture.cwd().join("launches").exists(), "a dry run launched a provider");
    assert!(!fixture.cwd().join("marker.log").exists(), "a dry run ran a lifecycle action");
    output
}

/// The `--json` envelope of a dry run.
fn report(fixture: &CliProcessFixture, args: &[&str], exit: i32) -> Value {
    let mut args = args.to_vec();
    args.push("--json");
    let output = dry(fixture, &args, exit);
    serde_json::from_slice(&output.stdout).unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&output.stdout)))
}

fn rows<'a>(report: &'a Value, code: &str) -> Vec<&'a Value> {
    report["diagnostics"].as_array().unwrap().iter().filter(|row| row["code"] == code).collect()
}

/// No missing-input row of any kind.
fn assert_no_missing_input(report: &Value) {
    for code in ["parameters/missing", "composition.missing_properties"] {
        assert!(rows(report, code).is_empty(), "{report:#}");
    }
}

fn detail(row: &Value) -> (&str, &str, &str) {
    let detail = &row["detail"];
    (detail["property"].as_str().unwrap(), detail["problem"].as_str().unwrap(), detail["certainty"].as_str().unwrap())
}

fn file_name(location: &Value) -> &str {
    location["file"].as_str().unwrap().rsplit(['/', '\\']).next().unwrap()
}

/// The spec's reproduction with `revision`'s writer replaced by `start`.
fn revision_doc(events: &str) -> String {
    format!("---\nagent: goose\n$schema:\n    revision: string(required)\n{events}---\nRevision {{{{ revision }}}}.\n")
}

#[test]
fn required_property_dry_run_start_writer_is_clean() {
    let fixture = stage("rp-dry-start", &[(
        "prompt.md",
        &revision_doc("start:\n    - append_line: [\"./marker.log\", \"started\"]\n    - set:\n          revision: \"ready\"\n"),
    )]);
    let report = report(&fixture, &["compose", "prompt.md"], 0);
    assert!(rows(&report, CODE).is_empty(), "{report:#}");
    assert_no_missing_input(&report);
}

#[test]
fn required_property_dry_run_certain_refusal_is_an_error_at_the_declaration() {
    let fixture = stage("rp-dry-refusal", &[("prompt.md", &revision_doc(""))]);
    let report = report(&fixture, &["compose", "prompt.md"], 2);
    let found = rows(&report, CODE);
    assert_eq!(found.len(), 1, "{report:#}");
    let row = found[0];
    assert_eq!(row["severity"], "error", "{report:#}");
    assert_eq!(detail(row), ("revision", "missing", "certain"));
    assert_eq!(row["message"].as_str().unwrap().split(". ").next().unwrap(), "The required property `revision` is missing at completion", "{row:#}");
    assert_eq!(file_name(&row["location"]), "prompt.md", "{row:#}");
    assert_eq!(row["location"]["line"], 4, "{row:#}");
    assert_no_missing_input(&report);

    let human = strip_ansi(&String::from_utf8_lossy(&dry(&fixture, &["compose", "prompt.md"], 2).stderr));
    let words = crate::common::report_words(&human);
    assert!(words.contains("Required Prompt Property"), "{human}");
    assert!(words.contains("The required property `revision` is missing at completion."), "{human}");
    assert!(words.contains("prompt.md:4"), "{human}");
    assert_eq!(human.matches("Required Prompt Property").count(), 1, "{human}");
}

#[test]
fn required_property_dry_run_conditional_writer_is_advisory() {
    let fixture = stage("rp-dry-advisory", &[(
        "prompt.md",
        &revision_doc("start:\n    - when: \"write_it\"\n      then:\n          - set: {revision: \"ready\"}\n"),
    )]);
    let report = report(&fixture, &["compose", "prompt.md"], 1);
    let found = rows(&report, CODE);
    assert_eq!(found.len(), 1, "{report:#}");
    assert_eq!(found[0]["severity"], "warn", "{report:#}");
    assert_eq!(detail(found[0]), ("revision", "missing", "possible"));
    assert_eq!(found[0]["location"]["line"], 4, "{report:#}");
    assert!(found[0]["message"].as_str().unwrap().starts_with("The required property `revision` may be missing at completion."), "{report:#}");
    assert_no_missing_input(&report);
}

#[test]
fn required_property_dry_run_caller_value_is_clean() {
    let fixture = stage("rp-dry-caller", &[("prompt.md", &revision_doc(""))]);
    let report = report(&fixture, &["compose", "prompt.md", "revision=given"], 0);
    assert!(rows(&report, CODE).is_empty(), "{report:#}");
    assert_no_missing_input(&report);
}

/// A document with no loop composes its own values and the caller's: its
/// `initialize` `set` never reaches what the admission check reads. The dry
/// run proves the refusal the real run makes, which launches nothing.
#[test]
fn required_property_dry_run_initialize_set_matches_the_live_refusal() {
    let fixture = stage("rp-dry-initialize", &[("prompt.md", &revision_doc("initialize:\n    - set:\n          revision: \"ready\"\n"))]);
    assert_refused_like_the_live_run(&fixture, &["compose", "prompt.md"], "revision");
}

/// The dry run of `args` grades `property` certainly missing, and the live
/// run of the same command refuses it before any provider launch.
fn assert_refused_like_the_live_run(fixture: &CliProcessFixture, args: &[&str], property: &str) {
    let report = report(fixture, args, 2);
    let found = rows(&report, CODE);
    assert_eq!(found.len(), 1, "{report:#}");
    assert_eq!((found[0]["severity"].as_str().unwrap(), detail(found[0])), ("error", (property, "missing", "certain")));

    let live = fixture.command().env("FAKE_DIR", fixture.cwd().join("launches")).args(args).output().unwrap();
    let stderr = String::from_utf8_lossy(&live.stderr);
    assert!(!live.status.success(), "{stderr}");
    assert!(crate::common::report_words(&strip_ansi(&stderr)).contains(CODE), "{stderr}");
    assert!(!fixture.cwd().join("launches/launch-1.txt").exists(), "the refused prompt launched");
}

/// A property a referenced schema file declares is reported at the
/// document's `$schema`, with the file's declaration as a related location.
#[test]
fn required_property_dry_run_referenced_declaration_is_related() {
    let fixture = stage("rp-dry-referenced", &[
        ("schema.yaml", "$schema:\n    revision: string(required)\n"),
        ("prompt.md", "---\nagent: goose\n$schema: ./schema.yaml\n---\nRevision.\n"),
    ]);
    let report = report(&fixture, &["compose", "prompt.md"], 2);
    let found = rows(&report, CODE);
    assert_eq!(found.len(), 1, "{report:#}");
    let row = found[0];
    assert_eq!((file_name(&row["location"]), &row["location"]["line"]), ("prompt.md", &Value::from(3)), "{row:#}");
    let related = &row["related"][0];
    let declared = if related["source"].is_object() { &related["source"] } else { related };
    assert_eq!((file_name(declared), &declared["line"]), ("schema.yaml", &Value::from(2)), "{row:#}");
}

const INLINE_SCHEMA: &str = "$schema:\n    summary: string(required)\n";

#[test]
fn required_property_dry_run_inline_exact_mention_is_clean() {
    let fixture = stage("rp-dry-inline-mention", &[(
        "page.md",
        &format!("---\nagent: goose\n{INLINE_SCHEMA}prompt: \"Review the page and set `summary` in its frontmatter.\"\n---\nPage.\n"),
    )]);
    let report = report(&fixture, &["inline-compose", "page.md"], 0);
    assert!(rows(&report, CODE).is_empty(), "{report:#}");
    assert_no_missing_input(&report);
}

#[test]
fn required_property_dry_run_inline_without_mention_warns() {
    let fixture = stage("rp-dry-inline-plain", &[(
        "page.md",
        &format!("---\nagent: goose\n{INLINE_SCHEMA}prompt: \"Review the page and provide a summary-line.\"\n---\nPage.\n"),
    )]);
    let report = report(&fixture, &["inline-compose", "page.md"], 1);
    let found = rows(&report, CODE);
    assert_eq!(found.len(), 1, "{report:#}");
    assert_eq!((found[0]["severity"].as_str().unwrap(), detail(found[0])), ("warn", ("summary", "missing", "certain")));
    assert_eq!(found[0]["location"]["line"], 4, "{report:#}");
    assert_no_missing_input(&report);
}

/// Each sequence occurrence carries its own finding under its task, and a
/// finding in one task does not stop the check of the next.
#[test]
fn required_property_dry_run_sequence_occurrences_report_each_task() {
    let fixture = stage("rp-dry-sequence", &[
        ("needs.md", "---\n$schema:\n    summary: string(required)\n---\nSummary.\n"),
        ("scores.md", "---\n$schema:\n    score: number(required)\n---\nScore.\n"),
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence:\n  - name: first\n    prompt: ./needs.md\n  - name: second\n    prompt: ./scores.md\n"),
    ]);
    let report = report(&fixture, &["sequence", "seq.yaml"], 2);
    let found = rows(&report, CODE);
    let graded: Vec<_> = found
        .iter()
        .map(|row| {
            let task = row["trail"].as_array().unwrap().iter().find(|frame| frame["frame"] == "task").unwrap()["label"].as_str().unwrap();
            (task, row["severity"].as_str().unwrap(), detail(row), file_name(&row["location"]), row["location"]["line"].as_u64().unwrap())
        })
        .collect();
    assert_eq!(graded, vec![
        ("first", "error", ("summary", "missing", "certain"), "needs.md", 3),
        ("second", "error", ("score", "missing", "certain"), "scores.md", 3),
    ], "{report:#}");
    assert_no_missing_input(&report);
}

/// A task prompt's own `initialize` `set` does not reach its values either.
#[test]
fn required_property_dry_run_task_initialize_set_matches_the_live_refusal() {
    let fixture = stage("rp-dry-task-initialize", &[
        ("needs.md", "---\n$schema:\n    summary: string(required)\ninitialize:\n    - set:\n          summary: \"ready\"\n---\nSummary {{ summary }}.\n"),
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence:\n  - name: first\n    prompt: ./needs.md\n"),
    ]);
    assert_refused_like_the_live_run(&fixture, &["sequence", "seq.yaml"], "summary");
}

/// A value an earlier task writes is known only at launch: the dry run
/// leaves its completion `not checked` rather than warning, as its input
/// check does.
#[test]
fn required_property_dry_run_earlier_writer_is_not_checked() {
    let fixture = stage("rp-dry-earlier-writer", &[
        ("needs.md", "---\n$schema:\n    summary: string(required)\n---\nSummary.\n"),
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence:\n  - name: publish\n    side_effect: {set: {summary: \"ready\"}}\n  - name: read\n    prompt: ./needs.md\n"),
    ]);
    let report = report(&fixture, &["sequence", "seq.yaml"], 0);
    assert!(rows(&report, CODE).is_empty(), "{report:#}");
    assert!(
        rows(&report, "dm.check.not_checked").iter().any(|row| row["message"].as_str().unwrap().starts_with("not checked: completion of `summary`")),
        "{report:#}"
    );
    assert_no_missing_input(&report);
}
