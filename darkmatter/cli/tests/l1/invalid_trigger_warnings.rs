//! `md` delivery of the schema triggers discovery skips as invalid
//! (`schema/malformed`) through each command's normal invocation
//! path: `md compose`, `md schema validate`, `md schema triggers`, and
//! `md clean`, in ordinary and report modes.
//!
//! Every fixture is an isolated repository whose `schemas/` root holds the
//! incident trigger: a `memory.yaml` with unsupported envelope keys and a
//! null `match:`. The library proves the classification matrix in-process;
//! these tests prove each command shows, carries, or withholds the warning.

use crate::common;

use common::CliProcessFixture;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Output;

const CODE: &str = "schema/malformed";
/// The warning's opening words, without whitespace (see [`stderr_of`]).
const WARNING: &str = "■Warning:";
const INCIDENT: &str =
    "kind: schema-trigger\ntitle: memory\nnotes: Memory notes\nmatch:\n$schema: memory-payload.yaml\n";
const VALID_TRIGGER: &str = "kind: schema-trigger\nmatch:\n  kind: enum(prompt; required)\n$schema: prompt.yaml\n";
const VALID_PAYLOAD: &str = "$schema:\n  owner: string(required)\n";

/// Writes `content` at `relative` (`/`-separated) under `root` and returns
/// the path in `root`'s spelling, joined component by component so it uses
/// the native separator throughout, as `md` names it in a warning.
fn write(root: &Path, relative: &str, content: &str) -> PathBuf {
    let path = relative.split('/').fold(root.to_path_buf(), |path, component| path.join(component));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, content).unwrap();
    path
}

fn initialize_repository(root: &Path) {
    let git_dir = root.join(".git");
    std::fs::create_dir_all(git_dir.join("objects")).unwrap();
    std::fs::create_dir_all(git_dir.join("refs/heads")).unwrap();
    std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    std::fs::write(git_dir.join("config"), "[core]\nrepositoryformatversion = 0\nbare = false\n").unwrap();
}

/// A repository with the incident trigger at `schemas/memory.yaml`.
fn incident_repository(process: &CliProcessFixture) -> PathBuf {
    let root = process.cwd();
    initialize_repository(root);
    write(root, "schemas/memory.yaml", INCIDENT)
}

/// The incident trigger plus a valid `prompt` trigger requiring `owner`.
fn mixed_repository(process: &CliProcessFixture) {
    incident_repository(process);
    write(process.cwd(), "schemas/prompt.trigger.yaml", VALID_TRIGGER);
    write(process.cwd(), "schemas/prompt.yaml", VALID_PAYLOAD);
}

/// Runs `md` with `args` on a wide, colorless terminal, so a warning is one
/// unwrapped row whatever the temporary directory's length.
fn run(process: &CliProcessFixture, args: &[&str]) -> Output {
    process.command_builder().plain_terminal(1000, 50).build().args(args).output().expect("md runs")
}

fn stdout_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// Stderr without styling, frames, whitespace, or hyphens: a warning row
/// wraps at its own width, hyphenating a long path where it breaks, and the
/// break moves with the temporary directory's length on each OS. Compare
/// against [`compact`] fragments.
fn stderr_of(output: &Output) -> String {
    compact(&common::unwrapped(&String::from_utf8_lossy(&output.stderr)))
}

fn compact(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace() && *c != '-').collect()
}

/// The `schema/malformed` template's account of a trigger envelope with
/// keys it does not declare.
const ENVELOPE_KEYS: &str = "holds keys the trigger grammar does not declare";

/// The stderr warning names the trigger, says it was ignored, and gives the
/// envelope's reason, never blaming a document's `$schema`.
fn assert_incident_warning(stderr: &str) {
    assert_eq!(stderr.matches(&compact(&format!("({CODE})"))).count(), 1, "exactly one trigger warning: {stderr}");
    for fragment in ["memory.yaml", ENVELOPE_KEYS] {
        assert!(stderr.contains(&compact(fragment)), "`{fragment}` not in {stderr}");
    }
    assert!(!stderr.contains("CompositionError"), "{stderr}");
}

/// The `{source, code, path, message}` row for the incident trigger.
fn assert_incident_row(row: &Value, trigger: &Path) {
    let mut keys: Vec<&str> = row.as_object().expect("a row object").keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["code", "message", "path", "source"], "{row:#}");
    assert_eq!(row["code"], "dm.schema.invalid_trigger", "{row:#}");
    assert_eq!(row["source"], "darkmatter.schema", "{row:#}");
    let path = PathBuf::from(row["path"].as_str().expect("a disk trigger has a path"));
    assert_eq!(
        biscuit_file::canonicalize_simplified(&path).unwrap(),
        biscuit_file::canonicalize_simplified(trigger).unwrap(),
        "{row:#}"
    );
    let message = row["message"].as_str().unwrap();
    assert!(
        message.starts_with("ignoring invalid schema trigger") && message.contains("found unknown keys: title, notes"),
        "{row:#}"
    );
}

#[derive(Clone, Copy)]
enum ComposeOutput {
    Text,
    Json,
}

impl ComposeOutput {
    fn args<'a>(self, document: &'a str, options: &[&'a str]) -> Vec<&'a str> {
        let mut args = vec!["compose"];
        args.extend_from_slice(options);
        if matches!(self, Self::Json) {
            args.extend(["--output", "json"]);
        }
        args.push(document);
        args
    }
}

macro_rules! compose_output_cases {
    ($test:ident; $($case:ident: ($($arg:expr),*)),+ $(,)?) => {
        mod $test {
            use super::*;

            $(
                mod $case {
                    use super::*;

                    #[test]
                    fn text() {
                        super::super::$test($($arg,)* ComposeOutput::Text);
                    }

                    #[test]
                    fn json() {
                        super::super::$test($($arg,)* ComposeOutput::Json);
                    }
                }
            )+
        }
    };
}

macro_rules! compose_lifecycle_cases {
    ($test:ident) => {
        compose_output_cases! {
            $test;
            direct: (LIFECYCLES[0]),
            lifecycle: (LIFECYCLES[1]),
        }
    };
}

// ── md compose ──────────────────────────────────────────────────────────────

/// The incident end to end: a `$schema`-less prompt beside the invalid
/// trigger composes, its transcluded child shares the one warning.
#[test]
fn compose_beside_the_incident_trigger_succeeds_with_one_warning() {
    let process = CliProcessFixture::new();
    incident_repository(&process);
    write(process.cwd(), "docs/child.md", "---\ntitle: child\n---\nChild body\n");
    let document = write(process.cwd(), "docs/prompt.md", "---\ntitle: prompt\n---\nPrompt body\n\n::file ./child.md\n");

    let output = run(&process, &["compose", document.to_str().unwrap()]);
    assert!(output.status.success(), "{output:?}");
    let stdout = stdout_of(&output);
    assert!(stdout.contains("Prompt body") && stdout.contains("Child body"), "{stdout}");
    assert!(!stdout.contains(WARNING), "the warning never reaches stdout: {stdout}");
    assert_incident_warning(&stderr_of(&output));
}

#[test]
fn compose_json_output_carries_the_warning_as_a_diagnostic_and_not_on_stderr() {
    let process = CliProcessFixture::new();
    incident_repository(&process);
    let document = write(process.cwd(), "docs/prompt.md", "---\ntitle: prompt\n---\nPrompt body\n");

    let output = run(&process, &["compose", "--output", "json", document.to_str().unwrap()]);
    assert!(output.status.success(), "{output:?}");
    assert!(!stderr_of(&output).contains(WARNING), "{output:?}");
    let report: Value = serde_json::from_slice(&output.stdout).expect("one JSON report");
    assert_eq!(report["outcome"], "success", "{report:#}");
    let rows: Vec<&Value> =
        report["diagnostics"].as_array().unwrap().iter().filter(|row| row["code"] == CODE).collect();
    assert_eq!(rows.len(), 1, "{report:#}");
    assert_eq!(rows[0]["severity"], "warn", "{report:#}");
    assert_eq!(rows[0]["detail"]["reason"], "trigger_match", "{report:#}");
    // Unsupported keys have no position, and the file is still known.
    assert!(rows[0]["location"]["file"].as_str().unwrap().ends_with("memory.yaml"), "{report:#}");
    assert_eq!(rows[0]["location"]["line"], Value::Null, "{report:#}");
    assert_eq!(rows[0]["location"]["column"], Value::Null, "{report:#}");
    assert!(report["document"].as_str().unwrap().contains("Prompt body"), "{report:#}");
}

/// A malformed envelope's YAML error position is the record's `source`, on
/// the trigger file; the ordinary run's stderr row still spells it out.
#[test]
fn compose_json_output_places_a_malformed_envelope_at_its_yaml_error() {
    let process = CliProcessFixture::new();
    initialize_repository(process.cwd());
    let trigger = write(process.cwd(), "schemas/broken.yaml", "kind: schema-trigger\nmatch: [unclosed\n");
    let document = write(process.cwd(), "docs/prompt.md", "---\ntitle: prompt\n---\nPrompt body\n");

    let output = run(&process, &["compose", "--output", "json", document.to_str().unwrap()]);
    assert!(output.status.success(), "{output:?}");
    let report: Value = serde_json::from_slice(&output.stdout).expect("one JSON report");
    let rows: Vec<&Value> =
        report["diagnostics"].as_array().unwrap().iter().filter(|row| row["code"] == CODE).collect();
    let [row] = rows[..] else { panic!("one trigger row: {report:#}") };
    let file = PathBuf::from(row["location"]["file"].as_str().expect("the trigger file: {report:#}"));
    assert_eq!(
        biscuit_file::canonicalize_simplified(&file).unwrap(),
        biscuit_file::canonicalize_simplified(&trigger).unwrap(),
        "{report:#}"
    );
    assert_eq!(row["location"]["line"], 3, "{report:#}");
    assert_eq!(row["location"]["column"], 1, "{report:#}");

    let ordinary = run(&process, &["compose", document.to_str().unwrap()]);
    assert!(ordinary.status.success(), "{ordinary:?}");
    let stderr = stderr_of(&ordinary);
    assert_eq!(stderr.matches(WARNING).count(), 1, "{stderr}");
    assert!(stderr.contains(&compact("The schema-trigger file is not valid YAML.")) && stderr.contains(&compact("schemas/broken.yaml:3:1")), "{stderr}");
}

/// A validation failure under a valid neighboring trigger still fails, and
/// the warning discovered before it is delivered with it.
#[test]
fn compose_keeps_the_warning_when_a_valid_trigger_rejects_the_document() {
    let process = CliProcessFixture::new();
    mixed_repository(&process);
    let document = write(process.cwd(), "docs/prompt.md", "---\nkind: prompt\n---\nPrompt body\n");

    let output = run(&process, &["compose", document.to_str().unwrap()]);
    assert!(!output.status.success(), "the valid trigger still enforces `owner`: {output:?}");
    assert!(!stdout_of(&output).contains("Prompt body"), "{output:?}");
    let stderr = stderr_of(&output);
    assert_incident_warning(&stderr);
    assert!(stderr.contains("owner"), "{stderr}");
}

/// A missing authored `$schema` keeps its existing error and the warning.
#[test]
fn compose_keeps_the_warning_when_the_authored_schema_fails_to_load() {
    let process = CliProcessFixture::new();
    incident_repository(&process);
    let document = write(process.cwd(), "docs/prompt.md", "---\n$schema: ./missing.yaml\n---\nPrompt body\n");

    let output = run(&process, &["compose", document.to_str().unwrap()]);
    assert!(!output.status.success(), "{output:?}");
    let stderr = stderr_of(&output);
    assert_incident_warning(&stderr);
    assert!(stderr.contains(&compact("missing.yaml")), "{stderr}");
}

/// `--deny` of the code, or of everything, makes the warning blocking: no
/// document is written and the warning, not a schema-load error, is shown.
#[test]
fn compose_deny_of_the_code_or_all_stops_before_writing_the_document() {
    for deny in [CODE, "all"] {
        let process = CliProcessFixture::new();
        incident_repository(&process);
        let document = write(process.cwd(), "docs/prompt.md", "---\ntitle: prompt\n---\nPrompt body\n");

        let output = run(&process, &["compose", "--deny", deny, document.to_str().unwrap()]);
        assert!(!output.status.success(), "--deny {deny}: {output:?}");
        assert!(!stdout_of(&output).contains("Prompt body"), "--deny {deny}: {output:?}");
        let stderr = stderr_of(&output);
        assert!(
            stderr.contains(&compact("memory.yaml")) && stderr.contains(&compact(ENVELOPE_KEYS)),
            "--deny {deny}: {stderr}"
        );
        assert!(!stderr.contains(&compact("schema load failed")), "--deny {deny}: {stderr}");

        let report = run(&process, &["compose", "--output", "json", "--deny", deny, document.to_str().unwrap()]);
        assert!(!report.status.success(), "--deny {deny}: {report:?}");
        let report: Value = serde_json::from_slice(&report.stdout).expect("one JSON report");
        assert!(report["document"].is_null(), "--deny {deny}: {report:#}");
        let row = report["diagnostics"].as_array().unwrap().iter().find(|row| row["code"] == CODE);
        assert_eq!(row.map(|row| &row["severity"]), Some(&Value::from("warn")), "--deny {deny}: {report:#}");
    }
}

#[test]
fn compose_with_schema_triggers_disabled_reports_nothing() {
    let process = CliProcessFixture::new();
    incident_repository(&process);
    let document = write(process.cwd(), "docs/prompt.md", "---\ntitle: prompt\n---\nPrompt body\n");

    let output = run(&process, &["compose", "--disable", "schema-triggers", document.to_str().unwrap()]);
    assert!(output.status.success(), "{output:?}");
    assert!(stdout_of(&output).contains("Prompt body"), "{output:?}");
    assert!(!stderr_of(&output).contains(WARNING), "{output:?}");
}

/// Discovery skipping a trigger never makes it referenceable: an authored
/// `$schema` naming the ignored file fails with the existing error.
#[test]
fn compose_of_a_document_referencing_the_ignored_trigger_still_fails() {
    let process = CliProcessFixture::new();
    initialize_repository(process.cwd());
    write(process.cwd(), "schemas/memory.trigger.yaml", INCIDENT);
    let document =
        write(process.cwd(), "docs/prompt.md", "---\n$schema: ../schemas/memory.trigger.yaml\n---\nPrompt body\n");

    let output = run(&process, &["compose", document.to_str().unwrap()]);
    assert!(!output.status.success(), "{output:?}");
    assert!(!stdout_of(&output).contains("Prompt body"), "{output:?}");
    assert!(stderr_of(&output).contains(&compact("schema-trigger file")), "{output:?}");
}

/// The `schema/malformed` rows of a `--output json` run,
/// after checking that stderr carries no warning row.
fn report_trigger_rows(output: &Output) -> (Value, usize) {
    assert!(!stderr_of(output).contains(WARNING), "the report carries the warning: {output:?}");
    let report: Value = serde_json::from_slice(&output.stdout).expect("one JSON report");
    let rows = report["diagnostics"].as_array().unwrap().iter().filter(|row| row["code"] == CODE).count();
    (report, rows)
}

/// `--shell` inspects without composing, and still reports the trigger its
/// walk skipped, beside an unchanged shell report.
#[test]
fn compose_shell_report_keeps_the_warning() {
    let process = CliProcessFixture::new();
    incident_repository(&process);
    let document = write(process.cwd(), "docs/prompt.md", "---\ntitle: prompt\n---\nPrompt body\n");

    let output = run(&process, &["compose", "--shell", document.to_str().unwrap()]);
    assert!(output.status.success(), "{output:?}");
    let stdout = stdout_of(&output);
    assert!(stdout.contains("No shell commands discovered."), "{stdout}");
    assert!(!compact(&stdout).contains(WARNING), "{stdout}");
    assert_incident_warning(&stderr_of(&output));
}

/// A `--shell` walk that fails keeps its error and the warning found first.
#[test]
fn compose_shell_report_failure_keeps_the_warning() {
    let process = CliProcessFixture::new();
    incident_repository(&process);
    let document = write(process.cwd(), "docs/prompt.md", "---\n$schema: ./missing.yaml\n---\nPrompt body\n");

    let output = run(&process, &["compose", "--shell", document.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let stderr = stderr_of(&output);
    assert_incident_warning(&stderr);
    assert!(stderr.contains(&compact("missing.yaml")), "{stderr}");
}

/// A lifecycle whose `initialize` skips the document never composes it; the
/// warning its frontmatter bootstrap found is still delivered, on stderr or
/// in the report.
#[test]
fn compose_lifecycle_skipped_by_initialize_keeps_the_bootstrap_warning() {
    let process = CliProcessFixture::new();
    incident_repository(&process);
    let document = write(process.cwd(), "docs/prompt.md", "---\ninitialize:\n  - skip\n---\nPrompt body\n");

    let output = run(&process, &["compose", document.to_str().unwrap()]);
    assert!(output.status.success(), "{output:?}");
    assert!(!stdout_of(&output).contains("Prompt body"), "{output:?}");
    assert_incident_warning(&stderr_of(&output));

    let output = run(&process, &["compose", "--output", "json", document.to_str().unwrap()]);
    assert!(output.status.success(), "{output:?}");
    let (report, rows) = report_trigger_rows(&output);
    assert_eq!(rows, 1, "{report:#}");
    assert_eq!(report["outcome"], "success", "{report:#}");
    assert!(report["document"].is_null(), "{report:#}");
}

/// A lifecycle that composes finds the trigger in its call check, its
/// bootstrap, and its composition, and reports it once, on success and on
/// an authored-schema failure, in both output modes.
fn compose_lifecycle_past_initialize_warns_once(frontmatter: &str, succeeds: bool, mode: ComposeOutput) {
    let process = CliProcessFixture::new();
    incident_repository(&process);
    let document = write(
        process.cwd(),
        "docs/prompt.md",
        &format!("---\n{frontmatter}initialize:\n  - info: start\n---\nPrompt body\n"),
    );

    let output = run(&process, &mode.args(document.to_str().unwrap(), &[]));
    match mode {
        ComposeOutput::Text => {
            assert_eq!(output.status.success(), succeeds, "{output:?}");
            assert_eq!(stdout_of(&output).contains("Prompt body"), succeeds, "{output:?}");
            assert_incident_warning(&stderr_of(&output));
        }
        ComposeOutput::Json => {
            assert_eq!(output.status.success(), succeeds, "{output:?}");
            let (report, rows) = report_trigger_rows(&output);
            assert_eq!(rows, 1, "{report:#}");
            assert_eq!(report["outcome"], if succeeds { "success" } else { "failure" }, "{report:#}");
        }
    }
}
compose_output_cases! {
    compose_lifecycle_past_initialize_warns_once;
    valid: ("", true),
    missing_schema: ("$schema: ./missing.yaml\n", false),
}

/// A lifecycle call the passive check rejects stops the run before any
/// composition; the trigger that check's schema discovery skipped is
/// delivered with the rejection.
#[test]
fn compose_lifecycle_call_rejection_keeps_the_warning() {
    let process = CliProcessFixture::new();
    incident_repository(&process);
    let document = write(
        process.cwd(),
        "docs/prompt.md",
        "---\ncomposed:\n  - stdout: '{{ min(true, 5) }}'\n---\nPrompt body\n",
    );

    let output = run(&process, &["compose", document.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let stderr = stderr_of(&output);
    assert_incident_warning(&stderr);
    assert!(stderr.contains(&compact("Error: Wrong Argument Type: min")), "{stderr}");
    assert!(stderr.contains(&compact("so the call can never succeed")), "{stderr}");
    assert!(!stderr.contains(&compact("can never bind")), "{stderr}");

    let output = run(&process, &["compose", "--output", "json", document.to_str().unwrap()]);
    let (report, rows) = report_trigger_rows(&output);
    assert_eq!(rows, 1, "{report:#}");
    assert_eq!(report["outcome"], "failure", "{report:#}");
}

/// A lifecycle call warning `--deny` blocks stops the run before the
/// bootstrap; the trigger the call check found is delivered with it.
#[test]
fn compose_lifecycle_blocked_call_warning_keeps_the_warning() {
    let process = CliProcessFixture::new();
    incident_repository(&process);
    let document = write(
        process.cwd(),
        "docs/prompt.md",
        "---\ncomposed:\n  - stdout: '{{ file_exists(\"\") }}'\n---\nPrompt body\n",
    );
    let deny = ["compose", "--deny", "expression/arguments/invalid-value"];

    let output = run(&process, &[&deny[..], &[document.to_str().unwrap()]].concat());
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_incident_warning(&stderr_of(&output));

    let output = run(&process, &[&deny[..], &["--output", "json", document.to_str().unwrap()]].concat());
    let (report, rows) = report_trigger_rows(&output);
    assert_eq!(rows, 1, "{report:#}");
    assert_eq!(report["outcome"], "failure", "{report:#}");
}

/// Unresolved references refuse the document before it composes, with or
/// without a lifecycle; the refusal (exit 1) still carries the warning.
fn compose_reference_refusal_keeps_the_warning(lifecycle: &str, mode: ComposeOutput) {
    let process = CliProcessFixture::new();
    incident_repository(&process);
    let document = write(
        process.cwd(),
        "docs/prompt.md",
        &format!("---\ntitle: prompt\n{lifecycle}---\nPrompt body\n\n::file ./nope.md\n"),
    );

    let output = run(&process, &mode.args(document.to_str().unwrap(), &[]));
    match mode {
        ComposeOutput::Text => {
            assert_eq!(output.status.code(), Some(1), "{lifecycle:?}: {output:?}");
            let stderr = stderr_of(&output);
            assert_incident_warning(&stderr);
            assert!(stderr.contains(&compact("nope.md")), "{lifecycle:?}: {stderr}");
        }
        ComposeOutput::Json => {
            assert_eq!(output.status.code(), Some(1), "{lifecycle:?}: {output:?}");
            let (report, rows) = report_trigger_rows(&output);
            assert_eq!(rows, 1, "{lifecycle:?}: {report:#}");
        }
    }
}
compose_lifecycle_cases!(compose_reference_refusal_keeps_the_warning);

/// A repository whose only invalid trigger is in package `alpha`'s own
/// `schemas/` root, beside `alpha/docs/child.md`: a document outside `alpha`
/// discovers it only through that transcluded child's context.
fn child_only_trigger_repository(process: &CliProcessFixture) -> PathBuf {
    let root = process.cwd();
    initialize_repository(root);
    write(root, "Cargo.toml", "[workspace]\nmembers = [\"alpha\"]\n");
    write(root, "alpha/Cargo.toml", "[package]\nname = \"alpha\"\nversion = \"0.1.0\"\nedition = \"2024\"\n");
    write(root, "alpha/src/lib.rs", "");
    write(root, "alpha/docs/child.md", "---\ntitle: child\n---\nChild body\n");
    write(root, "alpha/schemas/memory.yaml", INCIDENT)
}

/// A root control with no transclusion cannot discover the child's trigger.
#[test]
fn the_root_cannot_see_the_child_only_warning() {
    let process = CliProcessFixture::new();
    child_only_trigger_repository(&process);
    let control = write(process.cwd(), "docs/control.md", "---\ntitle: control\n---\nControl body\n");
    let output = run(&process, &["compose", control.to_str().unwrap()]);
    assert!(output.status.success(), "{output:?}");
    assert!(!stderr_of(&output).contains(WARNING), "the root's context holds no invalid trigger: {output:?}");
}

/// Reference validation reports the child's trigger once even when the
/// unresolved reference keeps composition from starting.
fn compose_reference_refusal_keeps_a_child_only_warning(lifecycle: &str, mode: ComposeOutput) {
    let process = CliProcessFixture::new();
    let trigger = child_only_trigger_repository(&process);
    let document = write(
        process.cwd(),
        "docs/prompt.md",
        &format!("---\ntitle: prompt\n{lifecycle}---\nPrompt body\n\n::file ../alpha/docs/child.md\n\n::file ./nope.md\n"),
    );

    let output = run(&process, &mode.args(document.to_str().unwrap(), &[]));
    match mode {
        ComposeOutput::Text => {
            assert_eq!(output.status.code(), Some(1), "{lifecycle:?}: {output:?}");
            let stderr = stderr_of(&output);
            assert_incident_warning(&stderr);
            assert!(stderr.contains(&compact("nope.md")), "{lifecycle:?}: {stderr}");
        }
        ComposeOutput::Json => {
            assert_eq!(output.status.code(), Some(1), "{lifecycle:?}: {output:?}");
            let (report, rows) = report_trigger_rows(&output);
            assert_eq!(rows, 1, "{lifecycle:?}: {report:#}");
            let row = report["diagnostics"].as_array().unwrap().iter().find(|row| row["code"] == CODE).unwrap();
            assert_eq!(row["severity"], "warn", "{report:#}");
            assert!(row["location"]["file"].as_str().is_some_and(|file| biscuit_file::canonicalize_simplified(std::path::Path::new(file)).unwrap() == biscuit_file::canonicalize_simplified(&trigger).unwrap()), "names alpha's trigger: {report:#}");
        }
    }
}
compose_lifecycle_cases!(compose_reference_refusal_keeps_a_child_only_warning);

/// Reported (recovered) reference issues let the document compose; the
/// child-only trigger reference validation found and the composition found
/// again is reported once.
fn compose_reference_report_and_composition_share_a_child_only_warning(lifecycle: &str, mode: ComposeOutput) {
    let process = CliProcessFixture::new();
    child_only_trigger_repository(&process);
    let document = write(
        process.cwd(),
        "docs/prompt.md",
        &format!("---\ntitle: prompt\n{lifecycle}---\nPrompt body [gone](./nope.md)\n\n::file ../alpha/docs/child.md\n"),
    );

    let output = run(&process, &mode.args(document.to_str().unwrap(), &["--allow", "missing-hyperlinks"]));
    match mode {
        ComposeOutput::Text => {
            assert!(output.status.success(), "{lifecycle:?}: {output:?}");
            assert!(stdout_of(&output).contains("Child body"), "{lifecycle:?}: {output:?}");
            assert_incident_warning(&stderr_of(&output));
        }
        ComposeOutput::Json => {
            assert!(output.status.success(), "{lifecycle:?}: {output:?}");
            let (report, rows) = report_trigger_rows(&output);
            assert_eq!(rows, 1, "{lifecycle:?}: {report:#}");
        }
    }
}
compose_lifecycle_cases!(compose_reference_report_and_composition_share_a_child_only_warning);

/// An `error` in `initialize` ends the run before composition (`failed` and
/// `finalize` run, exit 1); the trigger the bootstrap found is delivered once
/// with that failure.
#[test]
fn compose_lifecycle_failing_in_initialize_keeps_the_bootstrap_warning() {
    let process = CliProcessFixture::new();
    incident_repository(&process);
    let document = write(
        process.cwd(),
        "docs/prompt.md",
        "---\ninitialize:\n  - error: \"initialize broke\"\nfailed:\n  - warn: \"cleanup ran\"\n---\nPrompt body\n",
    );

    let output = run(&process, &["compose", document.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(!stdout_of(&output).contains("Prompt body"), "{output:?}");
    let stderr = stderr_of(&output);
    assert_incident_warning(&stderr);
    assert!(stderr.contains(&compact("initialize broke")), "{stderr}");
    assert!(stderr.contains(&compact("cleanup ran")), "{stderr}");

    let output = run(&process, &["compose", "--output", "json", document.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let (report, rows) = report_trigger_rows(&output);
    assert_eq!(rows, 1, "{report:#}");
    assert_eq!(report["outcome"], "failure", "{report:#}");
    assert!(report.to_string().contains("initialize broke"), "{report:#}");
}

/// A lifecycle `shell` that stops preparation before composition, because
/// its placeholder reads a missing value or because the preflight refuses it
/// (no approval is possible on a non-interactive run), never runs; the
/// bootstrap's trigger is delivered once with that failure.
fn compose_lifecycle_shell_failing_in_preparation_keeps_the_bootstrap_warning(command: &str, failure: &str, mode: ComposeOutput) {
    let process = CliProcessFixture::new();
    incident_repository(&process);
    let document = write(
        process.cwd(),
        "docs/prompt.md",
        &format!("---\ncomposed:\n  - shell: \"{command}\"\n---\nPrompt body\n"),
    );

    let output = run(&process, &mode.args(document.to_str().unwrap(), &[]));
    match mode {
        ComposeOutput::Text => {
            assert_eq!(output.status.code(), Some(1), "{command}: {output:?}");
            assert!(!stdout_of(&output).contains("lifecycle-shell-ran"), "{command}: {output:?}");
            let stderr = stderr_of(&output);
            assert_incident_warning(&stderr);
            assert!(stderr.contains(&compact(failure)), "{command}: {stderr}");
        }
        ComposeOutput::Json => {
            assert_eq!(output.status.code(), Some(1), "{command}: {output:?}");
            let (report, rows) = report_trigger_rows(&output);
            assert_eq!(rows, 1, "{command}: {report:#}");
            assert_eq!(report["outcome"], "failure", "{command}: {report:#}");
        }
    }
}
compose_output_cases! {
    compose_lifecycle_shell_failing_in_preparation_keeps_the_bootstrap_warning;
    missing_value: ("echo {{ nope }}", "A shell command reads `nope`, which has no value when the command runs"),
    approval_required: ("echo lifecycle-shell-ran", "needs approval"),
}

/// A composed document that cannot be delivered fails after composition,
/// before the warnings that follow the document; the warning still reaches
/// stderr, with or without a lifecycle. `md compose` renders nothing, so the
/// failure is the host refusing to open `--show`'s file.
#[test]
fn compose_show_failure_keeps_the_warning() {
    let process = CliProcessFixture::new();
    incident_repository(&process);
    for lifecycle in ["", "initialize:\n  - info: start\n"] {
        let document = write(
            process.cwd(),
            "docs/prompt.md",
            &format!("---\n{lifecycle}title: prompt\n---\n# Prompt\n"),
        );

        let output = process
            .command_builder()
            .plain_terminal(1000, 50)
            .application_input("MD_DRY_RUN", "fail")
            .build()
            .args(["compose", "--show", document.to_str().unwrap()])
            .output()
            .expect("md runs");
        assert_eq!(output.status.code(), Some(1), "{lifecycle:?}: {output:?}");
        let stderr = stderr_of(&output);
        assert_incident_warning(&stderr);
        // A lifecycle run reports the failed `write` as a classified event,
        // which words the cause itself.
        let expected = if lifecycle.is_empty() { "Failed to open markdown output" } else { "The composed document could not be opened for viewing." };
        assert!(stderr.contains(&compact(expected)), "{lifecycle:?}: {stderr}");
    }
}

// ── md schema validate ─────────────────────────────────────────────────────

/// Pretty mode: one stderr warning for the invocation, however many files
/// discover the trigger, and the exit status stays success.
#[test]
fn schema_validate_warns_once_on_stderr_for_several_files() {
    let process = CliProcessFixture::new();
    incident_repository(&process);
    let first = write(process.cwd(), "docs/a.md", "---\ntitle: a\n---\n");
    let second = write(process.cwd(), "docs/b.md", "---\ntitle: b\n---\n");

    let output = run(&process, &["schema", "validate", first.to_str().unwrap(), second.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(stdout_of(&output).matches("is valid").count(), 2, "{output:?}");
    assert!(!stdout_of(&output).contains(WARNING), "{output:?}");
    assert_incident_warning(&stderr_of(&output));
}

/// JSON mode: the row rides the first file's `warnings`; the second file,
/// which discovered the same trigger, has none.
#[test]
fn schema_validate_json_attaches_a_shared_warning_to_the_first_file() {
    let process = CliProcessFixture::new();
    let trigger = incident_repository(&process);
    let first = write(process.cwd(), "docs/a.md", "---\ntitle: a\n---\n");
    let second = write(process.cwd(), "docs/b.md", "---\ntitle: b\n---\n");

    let output =
        run(&process, &["schema", "validate", "--output", "json", first.to_str().unwrap(), second.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(!stderr_of(&output).contains(WARNING), "{output:?}");
    let records = common::schema_validate_records(&output.stdout);
    assert_eq!(records.len(), 2, "{records:#?}");
    assert_eq!(records[0]["valid"], true, "{records:#?}");
    let warnings = records[0]["warnings"].as_array().expect("the first file carries the warning");
    assert_eq!(warnings.len(), 1, "{records:#?}");
    assert_incident_row(&warnings[0], &trigger);
    assert!(records[1].get("warnings").is_none(), "{records:#?}");
}

/// Triggers are told apart by their full path, never by file name: two
/// packages each holding an invalid `schemas/memory.yaml` give one warning
/// each, each on the record of the file that discovered it.
#[test]
fn schema_validate_json_keeps_same_named_triggers_of_two_packages_distinct() {
    let process = CliProcessFixture::new();
    let root = process.cwd();
    initialize_repository(root);
    write(root, "Cargo.toml", "[workspace]\nmembers = [\"alpha\", \"beta\"]\n");
    let mut triggers = Vec::new();
    let mut documents = Vec::new();
    for package in ["alpha", "beta"] {
        write(root, &format!("{package}/Cargo.toml"), &format!("[package]\nname = \"{package}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n"));
        write(root, &format!("{package}/src/lib.rs"), "");
        triggers.push(write(root, &format!("{package}/schemas/memory.yaml"), INCIDENT));
        documents.push(write(root, &format!("{package}/docs/notes.md"), "---\ntitle: notes\n---\n"));
    }

    let output = run(
        &process,
        &["schema", "validate", "--output", "json", documents[0].to_str().unwrap(), documents[1].to_str().unwrap()],
    );
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(!stderr_of(&output).contains(WARNING), "{output:?}");
    let records = common::schema_validate_records(&output.stdout);
    assert_eq!(records.len(), 2, "{records:#?}");
    for (record, trigger) in records.iter().zip(&triggers) {
        let warnings = record["warnings"].as_array().expect("each file carries its own package's warning");
        assert_eq!(warnings.len(), 1, "{records:#?}");
        assert_incident_row(&warnings[0], trigger);
    }
}

/// A validation failure keeps its exit status and fields, and the record
/// retains the discovery warning found before it.
#[test]
fn schema_validate_json_failure_keeps_the_discovery_warning() {
    let process = CliProcessFixture::new();
    mixed_repository(&process);
    let trigger = process.cwd().join("schemas/memory.yaml");
    let document = write(process.cwd(), "docs/prompt.md", "---\nkind: prompt\n---\n");

    let output = run(&process, &["schema", "validate", "--output", "json", document.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let record = common::schema_validate_record(&output.stdout);
    assert_eq!(record["valid"], false, "{record:#}");
    assert!(record["problems"].as_array().unwrap().iter().any(|problem| problem["property"] == "owner"), "{record:#}");
    let warnings = record["warnings"].as_array().expect("the failure keeps its warning");
    assert_eq!(warnings.len(), 1, "{record:#}");
    assert_incident_row(&warnings[0], &trigger);
}

/// A schema failure after discovery keeps the failure exit and the warning.
#[test]
fn schema_validate_json_schema_error_keeps_the_discovery_warning() {
    let process = CliProcessFixture::new();
    let trigger = incident_repository(&process);
    let document = write(process.cwd(), "docs/prompt.md", "---\n$schema: ./missing.yaml\n---\n");

    let output = run(&process, &["schema", "validate", "--output", "json", document.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let record = common::schema_validate_record(&output.stdout);
    assert_eq!(record["error"], "schema", "{record:#}");
    assert_incident_row(&record["warnings"][0], &trigger);
}

/// Assignments coerce and re-resolve against the recovered registry: the
/// valid trigger still applies beside an invalid one in either filename
/// order.
#[test]
fn schema_validate_assignments_use_the_valid_trigger_beside_an_invalid_one() {
    for invalid in ["schemas/a-memory.yaml", "schemas/z-memory.yaml"] {
        let process = CliProcessFixture::new();
        initialize_repository(process.cwd());
        write(process.cwd(), invalid, INCIDENT);
        write(process.cwd(), "schemas/prompt.trigger.yaml", VALID_TRIGGER);
        write(process.cwd(), "schemas/prompt.yaml", VALID_PAYLOAD);
        let document = write(process.cwd(), "docs/prompt.md", "---\ntitle: x\n---\n");
        let document = document.to_str().unwrap();

        let assigned = run(&process, &["schema", "validate", document, "kind=prompt", "owner=me"]);
        assert_eq!(assigned.status.code(), Some(0), "{invalid}: {assigned:?}");
        let stderr = stderr_of(&assigned);
        assert_eq!(stderr.matches(WARNING).count(), 1, "{invalid}: {stderr}");
        let file_name = Path::new(invalid).file_name().unwrap().to_str().unwrap();
        assert!(stderr.contains(&compact(file_name)), "{invalid}: {stderr}");

        let missing = run(&process, &["schema", "validate", document, "kind=prompt"]);
        assert_eq!(missing.status.code(), Some(1), "{invalid}: the trigger requires owner: {missing:?}");
        assert!(stdout_of(&missing).contains("owner"), "{invalid}: {missing:?}");
    }
}

#[test]
fn schema_validate_with_schema_triggers_disabled_reports_nothing() {
    let process = CliProcessFixture::new();
    incident_repository(&process);
    let document = write(process.cwd(), "docs/a.md", "---\ntitle: a\n---\n");

    let output = run(&process, &["schema", "validate", "--disable", "schema-triggers", document.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(!stderr_of(&output).contains(WARNING), "{output:?}");
}

// ── md schema triggers ─────────────────────────────────────────────────────

/// The warning, with its reason, goes to stderr once; the trace on stdout
/// names the skipped trigger without repeating the warning, and the valid
/// neighbor is still traced and matched.
#[test]
fn schema_triggers_warns_on_stderr_and_lists_the_skipped_trigger_on_stdout() {
    let process = CliProcessFixture::new();
    mixed_repository(&process);
    let document = write(process.cwd(), "docs/prompt.md", "---\nkind: prompt\nowner: me\n---\n");

    let output = run(&process, &["schema", "triggers", document.to_str().unwrap()]);
    assert!(output.status.success(), "{output:?}");
    let stdout = stdout_of(&output);
    let skipped = stdout.find("Skipped invalid triggers:").expect("a skipped-triggers section");
    let triggers = stdout.find("Triggers:").expect("the triggers section");
    let section = &stdout[skipped..triggers];
    assert!(section.contains("memory.yaml") && section.contains(CODE), "{stdout}");
    assert!(stdout[triggers..].contains("prompt.trigger.yaml — matched"), "{stdout}");
    assert!(!compact(&stdout).contains(WARNING), "the warning is not repeated on stdout: {stdout}");
    assert!(!stdout.contains("found unknown keys"), "the warning is not repeated on stdout: {stdout}");
    assert_incident_warning(&stderr_of(&output));
}

#[test]
fn schema_triggers_reports_none_skipped_for_a_valid_root() {
    let process = CliProcessFixture::new();
    initialize_repository(process.cwd());
    write(process.cwd(), "schemas/prompt.trigger.yaml", VALID_TRIGGER);
    write(process.cwd(), "schemas/prompt.yaml", VALID_PAYLOAD);
    let document = write(process.cwd(), "docs/prompt.md", "---\nkind: prompt\n---\n");

    let output = run(&process, &["schema", "triggers", document.to_str().unwrap()]);
    assert!(output.status.success(), "{output:?}");
    let stdout = stdout_of(&output);
    let skipped = stdout.find("Skipped invalid triggers:").expect("a skipped-triggers section");
    assert!(stdout[skipped..].lines().nth(1).is_some_and(|line| line.contains("none")), "{stdout}");
}

// ── md clean ────────────────────────────────────────────────────────────────

#[test]
fn clean_beside_the_incident_trigger_succeeds_with_one_stderr_warning() {
    let process = CliProcessFixture::new();
    incident_repository(&process);
    let document = write(process.cwd(), "docs/prompt.md", "---\ntitle: prompt\n---\nPrompt body\n");

    let output = run(&process, &["clean", document.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(stdout_of(&output), "---\ntitle: prompt\n---\nPrompt body\n", "{output:?}");
    assert_incident_warning(&stderr_of(&output));
}

/// `--output json` keeps the version-1 envelope, adds the top-level `warnings`
/// array beside an unchanged `diagnostics`, and keeps stderr clean.
#[test]
fn clean_json_carries_the_warning_in_the_top_level_warnings_array() {
    let process = CliProcessFixture::new();
    let trigger = incident_repository(&process);
    let document = write(process.cwd(), "docs/prompt.md", "---\ntitle: prompt\n---\nPrompt body\n");

    let output = run(&process, &["clean", "--output", "json", document.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(output.stderr.is_empty(), "report mode never repeats the warning: {output:?}");
    let report: Value = serde_json::from_slice(&output.stdout).expect("the JSON envelope");
    assert_eq!(report["version"], 1, "{report:#}");
    assert_eq!(report["diagnostics"], Value::Array(Vec::new()), "{report:#}");
    assert_eq!(report["applied"], Value::Array(Vec::new()), "{report:#}");
    assert_eq!(report["changed"], false, "{report:#}");
    let warnings = report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{report:#}");
    assert_incident_row(&warnings[0], &trigger);
}

#[test]
fn clean_with_schema_triggers_disabled_reports_nothing() {
    let process = CliProcessFixture::new();
    incident_repository(&process);
    let document = write(process.cwd(), "docs/prompt.md", "---\ntitle: prompt\n---\nPrompt body\n");

    let output = run(&process, &["clean", "--disable", "schema-triggers", document.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");

    let output = run(&process, &["clean", "--output", "json", "--disable", "schema-triggers", document.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["warnings"], Value::Array(Vec::new()), "{report:#}");
}

/// An ordinary clean that fails on its authored `$schema` still writes the
/// warning discovered before the failure to stderr, once, beside the error.
#[test]
fn clean_keeps_the_warning_when_the_authored_schema_fails_to_load() {
    let process = CliProcessFixture::new();
    incident_repository(&process);
    let document = write(process.cwd(), "docs/prompt.md", "---\n$schema: ./missing.yaml\n---\nPrompt body\n");

    let output = run(&process, &["clean", document.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    let stderr = stderr_of(&output);
    assert_incident_warning(&stderr);
    assert!(stderr.contains(&compact("missing.yaml")), "{stderr}");
}

/// `--output json` failing on its authored `$schema` still writes the
/// version-1 envelope with the retained warning in `warnings`, carries the
/// schema error in `run_diagnostics`, exits 1, and leaves stderr empty.
#[test]
fn clean_json_schema_failure_carries_the_warning_in_the_envelope() {
    let process = CliProcessFixture::new();
    let trigger = incident_repository(&process);
    let document = write(process.cwd(), "docs/prompt.md", "---\n$schema: ./missing.yaml\n---\nPrompt body\n");

    let output = run(&process, &["clean", "--output", "json", document.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(output.stderr.is_empty(), "a data output writes nothing to stderr: {output:?}");
    let report: Value = serde_json::from_slice(&output.stdout).expect("the JSON envelope");
    assert_eq!(report["outcome"], "failure", "{report:#}");
    let schema_error = report["run_diagnostics"].to_string();
    assert!(schema_error.contains("missing.yaml"), "the schema error is in the payload: {report:#}");
    assert_eq!(report["version"], 1, "{report:#}");
    assert_eq!(report["frontmatter"]["present"], true, "{report:#}");
    assert_eq!(report["diagnostics"], Value::Array(Vec::new()), "{report:#}");
    assert_eq!(report["applied"], Value::Array(Vec::new()), "{report:#}");
    assert_eq!(report["changed"], false, "{report:#}");
    let warnings = report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{report:#}");
    assert_incident_row(&warnings[0], &trigger);
}

// ── shell approval and preparation ─────────────────────────────────────────

/// Composes once and checks the warning in the requested output format.
fn assert_compose_warns_once(
    process: &CliProcessFixture, document: &Path, code: i32, fragment: &str, mode: ComposeOutput,
) -> Output {
    let output = run(process, &mode.args(document.to_str().unwrap(), &[]));
    assert_eq!(output.status.code(), Some(code), "{output:?}");
    match mode {
        ComposeOutput::Text => {
            let stderr = stderr_of(&output);
            assert_incident_warning(&stderr);
            assert!(stderr.contains(&compact(fragment)), "{stderr}");
        }
        ComposeOutput::Json => {
            let (report, rows) = report_trigger_rows(&output);
            assert_eq!(rows, 1, "{report:#}");
            assert_eq!(report["outcome"], if code == 0 { "success" } else { "failure" }, "{report:#}");
        }
    }
    output
}

/// A shell no policy approves stops a non-interactive run in preparation.
/// The trigger the preparation walk skipped is delivered with the refusal.
fn compose_approval_failure_keeps_the_root_warning(mode: ComposeOutput) {
    let process = CliProcessFixture::new();
    incident_repository(&process);
    let document = write(process.cwd(), "docs/prompt.md", "---\ntitle: prompt\n---\nPrompt body\n\n::shell echo review-probe\n");

    let output = assert_compose_warns_once(&process, &document, 1, "needs approval", mode);
    if matches!(mode, ComposeOutput::Text) {
        assert!(!stdout_of(&output).contains("review-probe"));
    }
}
compose_output_cases!(compose_approval_failure_keeps_the_root_warning; root: ());

/// Writes `docs/prompt.md` with `lifecycle` frontmatter lines and `body`.
fn prompt_with(process: &CliProcessFixture, lifecycle: &str, body: &str) -> PathBuf {
    write(process.cwd(), "docs/prompt.md", &format!("---\ntitle: prompt\n{lifecycle}---\nParent body\n\n{body}"))
}

const LIFECYCLES: [&str; 2] = ["", "initialize:\n  - info: start\n"];
const CHILD_AND_SHELL: &str = "::file ../alpha/docs/child.md\n\n::shell echo review-probe\n";

/// A trigger only a child composition skips holds is found by the
/// preparation walk alone; ordinary and lifecycle runs deliver it once. The
/// root's bootstrap finds no trigger, so it cannot stand in for the walk.
fn compose_skipping_a_child_keeps_its_child_only_warning(lifecycle: &str, mode: ComposeOutput) {
    let process = CliProcessFixture::new();
    child_only_trigger_repository(&process);
    let document = prompt_with(&process, lifecycle, "::file ../alpha/docs/child.md when=false");
    assert_compose_warns_once(&process, &document, 0, "", mode);
}
compose_lifecycle_cases!(compose_skipping_a_child_keeps_its_child_only_warning);

/// Preparation that refuses an unapproved shell delivers the child-only
/// trigger its walk found, in ordinary and lifecycle runs.
fn compose_approval_failure_keeps_a_child_only_warning(lifecycle: &str, mode: ComposeOutput) {
    let process = CliProcessFixture::new();
    child_only_trigger_repository(&process);
    let document = prompt_with(&process, lifecycle, CHILD_AND_SHELL);
    assert_compose_warns_once(&process, &document, 1, "needs approval", mode);
}
compose_lifecycle_cases!(compose_approval_failure_keeps_a_child_only_warning);

/// An exclusion asking about the shell keeps the walk's child-only trigger.
fn compose_exclusion_keeps_a_child_only_warning(lifecycle: &str, mode: ComposeOutput) {
    let process = CliProcessFixture::new();
    child_only_trigger_repository(&process);
    process.shell_permissions(&["prefix echo", "!exact echo review-probe"]);
    let document = prompt_with(&process, lifecycle, CHILD_AND_SHELL);
    assert_compose_warns_once(&process, &document, 1, "removes this command's approval", mode);
}
compose_lifecycle_cases!(compose_exclusion_keeps_a_child_only_warning);

/// The prompt whose earlier child holds the only trigger and whose later
/// sibling names a schema that does not exist.
fn sibling_failure_prompt(process: &CliProcessFixture, lifecycle: &str) -> PathBuf {
    child_only_trigger_repository(process);
    write(process.cwd(), "docs/bad.md", "---\ntitle: bad\n$schema: ./missing.yaml\n---\nBad body\n");
    prompt_with(process, lifecycle, "::file ../alpha/docs/child.md\n\n::file ./bad.md\n")
}

/// A later sibling's failure keeps the trigger an earlier sibling's walk
/// found, through inspection and ordinary composition.
#[test]
fn inspecting_a_later_siblings_failure_keeps_an_earlier_child_only_warning() {
    let process = CliProcessFixture::new();
    let document = sibling_failure_prompt(&process, "");

    let output = run(&process, &["compose", "--shell", document.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let stderr = stderr_of(&output);
    assert_incident_warning(&stderr);
    assert!(stderr.contains(&compact("missing.yaml")), "{stderr}");
}

fn a_later_siblings_failure_keeps_an_earlier_child_only_warning(lifecycle: &str, mode: ComposeOutput) {
    let process = CliProcessFixture::new();
    let document = sibling_failure_prompt(&process, lifecycle);

    assert_compose_warns_once(&process, &document, 1, "missing.yaml", mode);
}
compose_lifecycle_cases!(a_later_siblings_failure_keeps_an_earlier_child_only_warning);

// ── explicit denial before effects ─────────────────────────────────────────

/// [`run`] with the host's `PATH`, for a document whose approved shell is `git`.
fn run_with_git(process: &CliProcessFixture, args: &[&str]) -> Output {
    process.command_builder().plain_terminal(1000, 50).host_path().build().args(args).output().expect("md runs")
}

/// Writes a prompt whose approved `git init` of `docs/{marker}` comes before
/// `child`, and returns it with the marker the shell would create.
fn approved_effect_prompt(process: &CliProcessFixture, lifecycle: &str, marker: &str, child: &str) -> (PathBuf, PathBuf) {
    process.shell_permissions(&["prefix git"]);
    let document = prompt_with(process, lifecycle, &format!("::shell git init --quiet {marker}\n\n{child}\n"));
    (document, process.cwd().join("docs").join(marker))
}

/// The policy stop keeps the trigger warning and precedes the approved shell.
fn compose_deny_of_a_childs_warning_stops_before_an_approved_shell(
    lifecycle: &str, child: &str, deny: &str, mode: ComposeOutput,
) {
    let process = CliProcessFixture::new();
    let trigger = child_only_trigger_repository(&process);
    let (document, marker) = approved_effect_prompt(&process, lifecycle, "ran-marker", child);
    let output = run_with_git(&process, &mode.args(document.to_str().unwrap(), &["--deny", deny]));
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    match mode {
        ComposeOutput::Text => {
            let stderr = stderr_of(&output);
            assert!(stderr.contains(&compact("memory.yaml")) && stderr.contains(&compact(ENVELOPE_KEYS)), "{stderr}");
            // A denied warning stops the run (exit 1) and keeps its grade.
            assert!(stderr.contains(&format!("({CODE})")) && !stderr.contains("■Error"), "the policy stop: {stderr}");
            assert_eq!(stderr.matches(WARNING).count(), 1, "shown once: {stderr}");
            assert!(!stderr.contains(&compact("schema load failed")), "{stderr}");
        }
        ComposeOutput::Json => {
            let (report, rows) = report_trigger_rows(&output);
            assert_eq!(rows, 1, "{report:#}");
            assert_eq!(report["outcome"], "failure", "{report:#}");
            assert!(report["document"].is_null(), "{report:#}");
            let row = report["diagnostics"].as_array().unwrap().iter().find(|row| row["code"] == CODE).unwrap();
            assert_eq!(row["severity"], "warn", "{report:#}");
            let message = row["detail"]["reason"].as_str().unwrap();
            assert!(row["location"]["file"].as_str().is_some_and(|file| biscuit_file::canonicalize_simplified(std::path::Path::new(file)).unwrap() == biscuit_file::canonicalize_simplified(&trigger).unwrap()) && message == "trigger_match", "{report:#}");
        }
    }
    assert!(!marker.exists(), "the approved shell ran before the stop");
}

const SKIPPED_ALPHA_CHILD: &str = "::file ../alpha/docs/child.md when=false";
const ACTIVE_ALPHA_CHILD: &str = "::file ../alpha/docs/child.md";

compose_output_cases! {
    compose_deny_of_a_childs_warning_stops_before_an_approved_shell;
    skipped_direct_code: (LIFECYCLES[0], SKIPPED_ALPHA_CHILD, CODE),
    skipped_direct_all: (LIFECYCLES[0], SKIPPED_ALPHA_CHILD, "all"),
    skipped_lifecycle_code: (LIFECYCLES[1], SKIPPED_ALPHA_CHILD, CODE),
    skipped_lifecycle_all: (LIFECYCLES[1], SKIPPED_ALPHA_CHILD, "all"),
    active_direct_code: (LIFECYCLES[0], ACTIVE_ALPHA_CHILD, CODE),
    active_lifecycle_code: (LIFECYCLES[1], ACTIVE_ALPHA_CHILD, CODE),
}

/// The default policy warns about the skipped child and runs the approved
/// shell.
#[test]
fn compose_without_deny_runs_the_approved_shell_and_warns() {
    let process = CliProcessFixture::new();
    child_only_trigger_repository(&process);
    let (document, marker) = approved_effect_prompt(&process, LIFECYCLES[0], "allowed-marker", SKIPPED_ALPHA_CHILD);
    let output = run_with_git(&process, &["compose", document.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_incident_warning(&stderr_of(&output));
    assert!(marker.exists(), "the default policy runs the approved shell");
}

/// `--shell` inspection runs nothing, so a denial does not change it: it
/// still lists the shell and warns about the skipped child's trigger.
#[test]
fn compose_shell_inspection_under_deny_warns_without_running_anything() {
    let process = CliProcessFixture::new();
    child_only_trigger_repository(&process);
    let (document, marker) = approved_effect_prompt(&process, LIFECYCLES[0], "ran-marker", SKIPPED_ALPHA_CHILD);

    let output = run_with_git(&process, &["compose", "--shell", "--deny", CODE, document.to_str().unwrap()]);

    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(stdout_of(&output).contains("git init --quiet ran-marker"), "{output:?}");
    assert_incident_warning(&stderr_of(&output));
    assert!(!marker.exists(), "inspection runs nothing");
}
