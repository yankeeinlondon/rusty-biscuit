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

/// A `start` write to a union's discriminant keeps the arm it selects, so
/// the other arm's requirement is no error; without it, it is.
#[test]
fn required_property_dry_run_arm_start_moves_away_from_is_no_error() {
    let union = "---\nagent: goose\n$schema:\n    - mode: literal(a)\n      revision: string(required)\n    - mode: literal(b)\n      note: string\nmode: a\n";
    let fixture = stage("rp-dry-union", &[
        ("written.md", &format!("{union}start:\n    - set: {{mode: b}}\n---\nMode {{{{ mode }}}}.\n")),
        ("unwritten.md", &format!("{union}---\nMode {{{{ mode }}}}.\n")),
    ]);
    let written = report(&fixture, &["compose", "written.md"], 0);
    assert!(rows(&written, CODE).is_empty(), "arm b stays viable: {written:#}");

    let unwritten = report(&fixture, &["compose", "unwritten.md"], 2);
    let found = rows(&unwritten, CODE);
    assert_eq!(found.len(), 1, "{unwritten:#}");
    assert_eq!(detail(found[0]), ("revision", "missing", "certain"));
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
    // The excerpt marks the declaration line.
    assert!(human.lines().any(|line| line.contains('▶') && line.contains("revision: string(required)")), "{human}");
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

/// A declaration inside a root union, inside a referenced file's root union,
/// or inside one file of a `$schema` sequence is placed at its own site: the
/// union arm's property, or the reference that names the file, with the
/// file's declaration related. `line` is the site in `prompt.md`; `related`
/// the declaring file and line, if any.
fn assert_shape_located(case: &str, prompt: &str, line: u64, related: Option<(&str, u64)>) {
    let fixture = stage("rp-dry-shapes", &[
        ("union.yaml", "$schema:\n    - kind: literal(a)\n    - kind: literal(b)\n      revision: string(required)\n"),
        ("a.yaml", "$schema:\n    kind: literal(a)\n"),
        ("b.yaml", "$schema:\n    kind: literal(b)\n    revision: string(required)\n"),
        ("prompt.md", prompt),
    ]);
    let report = report(&fixture, &["compose", "prompt.md"], 2);
    let found = rows(&report, CODE);
    assert_eq!(found.len(), 1, "{case}: {report:#}");
    let row = found[0];
    assert_eq!((file_name(&row["location"]), row["location"]["line"].as_u64()), ("prompt.md", Some(line)), "{case}: {row:#}");
    let declared = row["related"].as_array().and_then(|related| related.first())
        .map(|related| if related["source"].is_object() { &related["source"] } else { related });
    assert_eq!(declared.map(|declared| (file_name(declared), declared["line"].as_u64().unwrap())), related, "{case}: {row:#}");
}

#[test]
fn required_property_dry_run_root_union_locates_the_declaration() {
    assert_shape_located(
        "root union",
        "---\nagent: goose\nkind: b\n$schema:\n    - kind: literal(a)\n    - kind: literal(b)\n      revision: string(required)\n---\nRevision.\n",
        7,
        None,
    );
}

#[test]
fn required_property_dry_run_referenced_root_union_locates_the_declaration() {
    assert_shape_located(
        "referenced root union",
        "---\nagent: goose\nkind: b\n$schema: ./union.yaml\n---\nRevision.\n",
        4,
        Some(("union.yaml", 4)),
    );
}

#[test]
fn required_property_dry_run_sequence_of_references_locates_the_declaration() {
    assert_shape_located(
        "sequence of references",
        "---\nagent: goose\nkind: b\n$schema:\n    - ./a.yaml\n    - ./b.yaml\n---\nRevision.\n",
        6,
        Some(("b.yaml", 3)),
    );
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

/// A task prompt whose own `initialize` rewrites its file is read again
/// after that event, so the value it writes is no certain miss, as a task
/// and as a root `start` prep target alike.
#[test]
fn required_property_dry_run_initialize_rewrite_of_its_own_file_is_no_error() {
    let needs = "---\n$schema:\n    summary: string(required)\ninitialize:\n    - set_frontmatter: [\"./needs.md\", \"summary\", \"ready\"]\n---\nSummary: {{ summary || '(pending)' }}\n";
    assert_no_completion_error("task-self-rewrite", &[
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence:\n  - name: first\n    prompt: ./needs.md\n"),
        ("needs.md", needs),
    ], &["sequence", "seq.yaml"]);
    assert_no_completion_error("target-self-rewrite", &[
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence:\n  - name: plain\n    prompt: ./plain.md\nstart:\n  - prep: ./needs.md\n"),
        ("plain.md", "Plain.\n"),
        ("needs.md", needs),
    ], &["sequence", "seq.yaml"]);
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

/// An earlier `shell:` task may write anything the reader reads, so its
/// finding is possible, never a certain error.
#[test]
fn required_property_dry_run_earlier_shell_task_is_no_certain_error() {
    let fixture = stage("rp-dry-earlier-shell", &[
        ("needs.md", "---\n$schema:\n    summary: string(required)\n---\nSummary.\n"),
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence:\n  - name: publish\n    shell: \"publish ./needs.md\"\n  - name: read\n    prompt: ./needs.md\n"),
    ]);
    crate::common::write_shell_permissions(fixture.home(), "prefix publish\n");
    let report = report(&fixture, &["sequence", "seq.yaml"], 1);
    let found = rows(&report, CODE);
    assert_eq!(found.len(), 1, "{report:#}");
    assert_eq!(found[0]["severity"], "warn", "{report:#}");
    assert_eq!(detail(found[0]), ("summary", "missing", "possible"), "{report:#}");
}

const ENTRY_PREP_NEEDS: &str = "---\n$schema:\n    summary: string(required)\n---\nSummary.\n";
const ENTRY_PREP_SEQ: &str = "kind: sequence\nagent: goose\nsequence:\n  - name: first\n    prompt: ./caller.md\n";

/// A `prep` at the top of a prompt task's own `start` runs the target the
/// barrier judges: its certain refusal is an error row at the target's
/// declaration, under the calling task.
#[test]
fn required_property_dry_run_entry_prep_target_is_judged() {
    let fixture = stage("rp-dry-entry-prep", &[
        ("needs.md", ENTRY_PREP_NEEDS),
        ("caller.md", "---\nstart:\n    - prep: ./needs.md\n---\nCaller.\n"),
        ("seq.yaml", ENTRY_PREP_SEQ),
    ]);
    let refused = report(&fixture, &["sequence", "seq.yaml"], 2);
    let found = rows(&refused, CODE);
    assert_eq!(found.len(), 1, "{refused:#}");
    let row = found[0];
    assert_eq!(row["severity"], "error", "{refused:#}");
    assert_eq!(detail(row), ("summary", "missing", "certain"));
    assert_eq!(file_name(&row["location"]), "needs.md", "{row:#}");
    assert_eq!(row["location"]["line"], 3, "{row:#}");
    let task = row["trail"].as_array().unwrap().iter().find(|frame| frame["frame"] == "task").unwrap();
    assert_eq!(task["label"], "first", "{row:#}");
}

/// Under `when:` the `prep` may not run, so its target is no certain error.
#[test]
fn required_property_dry_run_guarded_entry_prep_target_is_no_error() {
    let guarded = stage("rp-dry-entry-prep-guarded", &[
        ("needs.md", ENTRY_PREP_NEEDS),
        ("caller.md", "---\nstart:\n    - when: \"fm.go == true\"\n      then:\n          - prep: ./needs.md\n---\nCaller.\n"),
        ("seq.yaml", ENTRY_PREP_SEQ),
    ]);
    let guarded = report(&guarded, &["sequence", "seq.yaml"], 0);
    assert!(rows(&guarded, CODE).is_empty(), "{guarded:#}");
}

/// A dry run's exit code and its `output/required-property` errors.
fn completion_errors(fixture: &CliProcessFixture, args: &[&str]) -> (Option<i32>, Vec<Value>) {
    let output = fixture
        .command()
        .env("NO_COLOR", "1")
        .env("FAKE_DIR", fixture.cwd().join("launches"))
        .args(args)
        .args(["--dry-run", "--json"])
        .output()
        .unwrap();
    assert!(!fixture.cwd().join("launches").exists(), "a dry run launched a provider");
    let report: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&output.stdout)));
    let errors = rows(&report, CODE).into_iter().filter(|row| row["severity"] == "error").cloned().collect();
    (output.status.code(), errors)
}

const SKIPPING_NEEDS: &str = "---\n$schema:\n    summary: string(required)\ninitialize:\n    - skip\n---\nSummary.\n";

/// A call the run never reaches, or a prompt whose own `initialize` leaves
/// before its check, asserts no completion failure: no error, no exit 2.
fn assert_no_completion_error(label: &str, files: &[(&str, &str)], args: &[&str]) {
    let fixture = stage(&format!("rp-dry-unreachable-{label}"), files);
    let (exit, errors) = completion_errors(&fixture, args);
    assert!(errors.is_empty(), "{label}: {errors:#?}");
    assert_ne!(exit, Some(2), "{label}");
}

#[test]
fn required_property_dry_run_root_prep_after_a_stop_is_no_error() {
    assert_no_completion_error("stopped-prep", &[
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence:\n  - name: plain\n    prompt: ./plain.md\nstart:\n  - when: \"true\"\n    then: [stop]\n  - prep: ./needs.md\n"),
        ("plain.md", "Plain.\n"),
        ("needs.md", ENTRY_PREP_NEEDS),
    ], &["sequence", "seq.yaml"]);
}

/// A dry run's single `output/required-property` row for a call an
/// undecidable `stop` may bypass: a possible warning at the target's
/// declaration, exit 1.
fn assert_possibly_called_row(label: &str, files: &[(&str, &str)], subject: Option<&str>) {
    let fixture = stage(&format!("rp-dry-maybe-stopped-{label}"), files);
    let report = report(&fixture, &["sequence", "seq.yaml"], 1);
    let found = rows(&report, CODE);
    assert_eq!(found.len(), 1, "{label}: {report:#}");
    let row = found[0];
    assert_eq!(row["severity"], "warn", "{label}: {row:#}");
    assert_eq!(detail(row), ("summary", "missing", "possible"), "{label}");
    assert_eq!(file_name(&row["location"]), "needs.md", "{label}: {row:#}");
    let task = row["trail"].as_array().into_iter().flatten().find(|frame| frame["frame"] == "task");
    assert_eq!(task.map(|frame| frame["label"].as_str().unwrap()), subject, "{label}: {row:#}");
}

const MAYBE_STOPPED_ROOT: &str =
    "kind: sequence\nagent: goose\ngo: true\nstart:\n  - when: \"fm.go == true\"\n    then: [stop]\n  - prep: ./needs.md\nsequence:\n  - name: plain\n    prompt: ./plain.md\n";

fn assert_root_call_after_a_possible_stop_warns(call: &str) {
    let root = MAYBE_STOPPED_ROOT.replace("- prep:", &format!("- {call}:"));
    assert_possibly_called_row(&format!("root-{call}"), &[
        ("seq.yaml", &root),
        ("plain.md", "Plain.\n"),
        ("needs.md", ENTRY_PREP_NEEDS),
    ], None);
}

#[test]
fn required_property_dry_run_root_prep_after_a_possible_stop_is_a_warning() {
    assert_root_call_after_a_possible_stop_warns("prep");
}

#[test]
fn required_property_dry_run_root_proxy_after_a_possible_stop_is_a_warning() {
    assert_root_call_after_a_possible_stop_warns("proxy");
}

#[test]
fn required_property_dry_run_task_call_after_a_possible_stop_is_a_warning() {
    assert_possibly_called_row("task-start", &[
        ("needs.md", ENTRY_PREP_NEEDS),
        ("caller.md", "---\ngo: true\nstart:\n    - when: \"fm.go == true\"\n      then: [stop]\n    - prep: ./needs.md\n---\nCaller.\n"),
        ("seq.yaml", ENTRY_PREP_SEQ),
    ], Some("first"));
}

#[test]
fn required_property_dry_run_prep_target_whose_initialize_skips_is_no_error() {
    assert_no_completion_error("target-skip", &[
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence:\n  - name: plain\n    prompt: ./plain.md\nstart:\n  - prep: ./needs.md\n"),
        ("plain.md", "Plain.\n"),
        ("needs.md", SKIPPING_NEEDS),
    ], &["sequence", "seq.yaml"]);
}

#[test]
fn required_property_dry_run_task_whose_initialize_skips_is_no_error() {
    assert_no_completion_error("task-skip", &[
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence:\n  - name: first\n    prompt: ./needs.md\n"),
        ("needs.md", SKIPPING_NEEDS),
    ], &["sequence", "seq.yaml"]);
}

#[test]
fn required_property_dry_run_compose_whose_initialize_leaves_is_no_error() {
    for (label, initialize) in [("compose-skip", "    - skip\n"), ("compose-maybe-skip", "    - when: \"fm.go == true\"\n      then: [skip]\n")] {
        let document = format!("---\nagent: goose\n$schema:\n    summary: string(required)\ninitialize:\n{initialize}---\nSummary.\n");
        assert_no_completion_error(label, &[("needs.md", &document)], &["compose", "needs.md"]);
    }
}

#[test]
fn required_property_dry_run_root_initialize_skip_is_no_error() {
    assert_no_completion_error("root-initialize-skip", &[
        ("seq.yaml", "kind: sequence\nagent: goose\ninitialize:\n  - skip\nsequence:\n  - name: first\n    prompt: ./needs.md\n"),
        ("needs.md", ENTRY_PREP_NEEDS),
    ], &["sequence", "seq.yaml"]);
}

/// An eager property a task prompt's own `initialize` writes into its file
/// is read after that event: the dry run reports neither a missing input nor
/// a launch refusal for it.
#[test]
fn required_property_dry_run_eager_value_its_own_initialize_writes_is_no_error() {
    let fixture = stage("rp-dry-eager-self-rewrite", &[
        ("needs.md", "---\n$schema:\n    summary: string(required; eager)\ninitialize:\n    - set_frontmatter: [\"./needs.md\", \"summary\", \"ready\"]\n---\nSummary: {{ summary || '(pending)' }}\n"),
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence:\n  - name: first\n    prompt: ./needs.md\n"),
    ]);
    let output = fixture.command().env("NO_COLOR", "1").args(["sequence", "seq.yaml", "--dry-run", "--json"]).output().unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&output.stdout)));
    let errors: Vec<&Value> = report["diagnostics"].as_array().unwrap().iter().filter(|row| row["severity"] == "error").collect();
    assert!(errors.is_empty(), "{report:#}");
    assert_ne!(output.status.code(), Some(2), "{report:#}");
}

/// A task prompt whose own `initialize` rewrites keys of its file known only
/// when it runs may supply an eager input before the reread it launches
/// from: the dry run leaves its inputs unchecked rather than missing.
#[test]
fn required_property_dry_run_eager_value_its_own_initialize_may_write_is_no_error() {
    let fixture = stage("rp-dry-eager-self-rewrite-unknown", &[
        ("needs.md", "---\n$schema:\n    summary: string(required; eager)\nfield: summary\ninitialize:\n    - set_frontmatter: [\"./needs.md\", \"{{ field }}\", \"ready\"]\n---\nSummary: {{ summary || '(pending)' }}\n"),
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence:\n  - name: first\n    prompt: ./needs.md\n"),
    ]);
    let output = fixture.command().env("NO_COLOR", "1").args(["sequence", "seq.yaml", "--dry-run", "--json"]).output().unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&output.stdout)));
    let errors: Vec<&Value> = report["diagnostics"].as_array().unwrap().iter().filter(|row| row["severity"] == "error").collect();
    assert!(errors.is_empty(), "{report:#}");
    assert_ne!(output.status.code(), Some(2), "{report:#}");
}

/// Control: a selection hint is read before any `initialize`, by `compose`
/// and by a sequence task alike, so a wrong-typed hint the task prompt's
/// own `initialize` would rewrite is refused before that event in the run,
/// and the dry run reports the same refusal.
#[test]
fn required_property_dry_run_hint_its_own_initialize_rewrites_is_refused_like_the_run() {
    let fixture = stage("rp-dry-hint-self-rewrite", &[
        ("needs.md", "---\ninteractive: sometimes\ninitialize:\n    - set_frontmatter: [\"./needs.md\", \"interactive\", false]\n---\nPlain.\n"),
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence:\n  - name: first\n    prompt: ./needs.md\n"),
    ]);
    let report = report(&fixture, &["sequence", "seq.yaml"], 2);
    let found = rows(&report, "parameters/invalid-type");
    assert_eq!(found.len(), 1, "{report:#}");

    let live = fixture.command().env("FAKE_DIR", fixture.cwd().join("launches")).args(["sequence", "seq.yaml"]).output().unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&live.stderr));
    assert!(!live.status.success(), "{stderr}");
    assert!(crate::common::report_words(&stderr).contains("parameters/invalid-type"), "{stderr}");
    assert!(!fixture.cwd().join("launches/launch-1.txt").exists());
}
