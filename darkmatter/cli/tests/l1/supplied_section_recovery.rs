//! A `prologue:`/`epilogue:` value no authored position places (supplied by
//! `--state` or `--set`) is reported once when `md compose` recovers it, on
//! the ordinary and lifecycle routes, in plain and JSON output, including
//! when a later stop fails the run. Repeated slots and repeated child
//! occurrences each keep their own row.

use crate::common::CliProcessFixture;
use serde_json::{Value, json};

const MISSING: &str = "transclude/missing-file";
const ALLOW: &[&str] = &["--allow", "missing-transclusions"];
const KEYS: [&str; 2] = ["prologue", "epilogue"];
const FLAGS: [&str; 2] = ["--state", "--set"];

/// A lifecycle key that routes `md compose` through its lifecycle host.
const LIFECYCLE: &str = "initialize:\n  - stdout: init\n";

struct Run {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

struct Case {
    fixture: CliProcessFixture,
    lifecycle: bool,
}

impl Case {
    fn new(name: &str, lifecycle: bool) -> Self {
        Self { fixture: CliProcessFixture::named(name), lifecycle }
    }

    /// Writes `doc.md`, adding the lifecycle key on that route.
    fn document(&self, frontmatter: &str, body: &str) {
        let event = if self.lifecycle { LIFECYCLE } else { "" };
        self.fixture.write_file("cwd/doc.md", &format!("---\ntitle: doc\n{event}{frontmatter}---\n{body}"));
    }

    fn file(&self, name: &str, text: &str) {
        self.fixture.write_file(format!("cwd/{name}"), text);
    }

    fn run(&self, args: &[&str]) -> Run {
        let output = self.fixture.command().arg("compose").args(args).arg("doc.md").output().unwrap();
        Run {
            code: output.status.code(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        }
    }

    /// The JSON report of a run with `args`.
    fn report(&self, args: &[&str]) -> (Option<i32>, Value) {
        let run = self.run(&[args, &["--output", "json"]].concat());
        let report = serde_json::from_str(&run.stdout).unwrap_or_else(|_| panic!("{}\n{}", run.stdout, run.stderr));
        (run.code, report)
    }
}

fn rows<'r>(report: &'r Value, code: &str) -> Vec<&'r Value> {
    report["diagnostics"].as_array().unwrap().iter().filter(|row| row["code"] == code).collect()
}

/// Every reference-family row, whatever its code or grade.
fn reference_rows(report: &Value) -> Vec<&Value> {
    report["diagnostics"].as_array().unwrap().iter()
        .filter(|row| row["code"].as_str().is_some_and(|code| matches!(code, "transclude/missing-file" | "link/missing-file" | "image/missing-file")))
        .collect()
}

/// The missing-transclusion entries in plain output.
fn plain_rows(stderr: &str) -> usize {
    stderr.matches(&format!(" ({MISSING})\n")).count()
}

/// Asserts `row` is the reference check's error for a supplied `key` value:
/// its file with no line, and a message naming the section.
fn assert_supplied_row(row: &Value, key: &str, shape: &str) {
    assert_eq!(row["severity"], "error", "{shape}: {row}");
    assert_eq!(row["detail"]["reference"], "./clip.md", "{shape}: {row}");
    assert!(row["location"]["file"].as_str().unwrap().ends_with("doc.md"), "{shape}: {row}");
    assert_eq!(row["location"]["line"], Value::Null, "{shape}: {row}");
    assert_eq!(row["location"]["column"], Value::Null, "{shape}: {row}");
    let message = row["message"].as_str().unwrap_or_default();
    assert!(message.contains(&format!("`{key}:`")), "{shape}: {row}");
}

fn recovered_once(name: &str, lifecycle: bool) {
    for key in KEYS {
        for flag in FLAGS {
            let shape = format!("{name} {key} {flag}");
            let case = Case::new(name, lifecycle);
            case.document("", "Visible body.\n");
            let value = json!({ key: "./clip.md" }).to_string();
            let args = [ALLOW, &[flag, &value]].concat();

            let (code, report) = case.report(&args);
            assert_eq!(code, Some(0), "{shape}: {report:#}");
            assert!(report["document"].as_str().unwrap().contains("Visible body."), "{shape}: {report:#}");
            assert_eq!(report["summary"]["broken"], 1, "{shape}: {report:#}");
            let [row] = reference_rows(&report)[..] else { panic!("{shape}: one row: {report:#}") };
            assert_supplied_row(row, key, &shape);

            let plain = case.run(&args);
            assert_eq!(plain.code, Some(0), "{shape}: {}", plain.stderr);
            assert!(plain.stdout.contains("Visible body."), "{shape}: {}", plain.stdout);
            assert_eq!(plain_rows(&plain.stderr), 1, "{shape}: {}", plain.stderr);
            assert_eq!(plain.stderr.matches(&format!("No file exists at `./clip.md`, which `{key}:` names.")).count(), 1, "{shape}: {}", plain.stderr);
            assert!(plain.stderr.contains("0 ok, 1 broken"), "{shape}: {}", plain.stderr);

            // An empty `--set` list clears it, and so does the target under
            // `--state` (a `--set` value reaches the target too, which would
            // then include itself).
            let empty = json!({ key: [] }).to_string();
            let (code, report) = case.report(&[ALLOW, &["--set", &empty]].concat());
            assert_eq!((code, reference_rows(&report).len()), (Some(0), 0), "{shape} []: {report:#}");
            assert_eq!(report["summary"]["broken"], 0, "{shape} []: {report:#}");
            if flag == "--state" {
                case.file("clip.md", "Clipped.\n");
                let (code, report) = case.report(&args);
                assert_eq!((code, reference_rows(&report).len()), (Some(0), 0), "{shape} created: {report:#}");
                assert!(report["document"].as_str().unwrap().contains("Clipped."), "{shape}: {report:#}");
            }
        }
    }
}

#[test]
fn ordinary_supplied_section_recovery_is_one_row() {
    recovered_once("supplied_once", false);
}

#[test]
fn lifecycle_supplied_section_recovery_is_one_row() {
    recovered_once("supplied_once_lifecycle", true);
}

/// An `initialize` `set` and a schema default supply a section too.
#[test]
fn an_assigned_or_defaulted_section_recovery_is_one_row() {
    for key in KEYS {
        for (name, lifecycle, frontmatter) in [
            ("assigned", false, format!("initialize:\n  - set:\n      {key}: ./clip.md\n")),
            ("assigned_over", false, format!("initialize:\n  - set:\n      {key}: ./clip.md\n{key}: ./old.md\n")),
            ("defaulted", false, format!("$schema:\n  {key}: string(default(./clip.md))\n")),
            ("defaulted_lifecycle", true, format!("$schema:\n  {key}: string(default(./clip.md))\n")),
        ] {
            let case = Case::new(name, lifecycle);
            case.file("old.md", "Old.\n");
            case.document(&frontmatter, "Visible body.\n");
            let (code, report) = case.report(ALLOW);
            assert_eq!(code, Some(0), "{name} {key}: {report:#}");
            assert_eq!(report["summary"]["broken"], 1, "{name} {key}: {report:#}");
            assert_eq!(reference_rows(&report).len(), 1, "{name} {key}: {report:#}");
        }
    }
}

/// One row per slot per occurrence: `(setter value, body, rows)`. A `--set`
/// value reaches each included child too; `--state` fills only the root.
fn repeated(name: &str, lifecycle: bool) {
    let child_twice = "::file ./child.md\n\n::file ./child.md\n\nVisible.\n";
    let child_once = "::file ./child.md\n\nVisible.\n";
    let list = |key: &str, n: usize| json!({ key: vec!["./clip.md"; n] }).to_string();
    let both = json!({ "prologue": "./clip.md", "epilogue": "./clip.md" }).to_string();
    let cases: Vec<(&str, String, &str, usize)> = vec![
        ("--set", list("prologue", 2), "Visible.\n", 2),
        ("--set", list("epilogue", 2), "Visible.\n", 2),
        ("--state", list("prologue", 2), "Visible.\n", 2),
        ("--state", list("epilogue", 2), "Visible.\n", 2),
        ("--set", list("prologue", 1), "Visible.\n", 1),
        ("--set", both.clone(), "Visible.\n", 2),
        ("--state", both.clone(), "Visible.\n", 2),
        // The root slot and one slot in each of the child's occurrences.
        ("--set", json!({ "prologue": "./clip.md" }).to_string(), child_twice, 3),
        ("--set", json!({ "prologue": "./clip.md" }).to_string(), child_once, 2),
        ("--set", list("epilogue", 2), child_twice, 6),
        ("--set", both, child_twice, 6),
        ("--state", json!({ "prologue": "./clip.md" }).to_string(), child_twice, 1),
    ];
    let case = Case::new(name, lifecycle);
    case.file("child.md", "Child.\n");
    for (flag, value, body, expected) in cases {
        let shape = format!("{name} {flag} {value} {body:?}");
        case.document("", body);
        let args = [ALLOW, &[flag, &value]].concat();
        let (code, report) = case.report(&args);
        assert_eq!(code, Some(0), "{shape}: {report:#}");
        let rows = reference_rows(&report);
        assert_eq!(rows.len(), expected, "{shape}: {report:#}");
        assert!(rows.iter().all(|row| row["severity"] == "error" && row["message"].as_str().is_some_and(|message| message.contains("Create the file"))), "{shape}: {report:#}");
        assert_eq!(report["summary"]["broken"], expected, "{shape}: {report:#}");
        let plain = case.run(&args);
        assert_eq!(plain.code, Some(0), "{shape}: {}", plain.stderr);
        assert_eq!(plain_rows(&plain.stderr), expected, "{shape}: {}", plain.stderr);
    }
}

#[test]
fn ordinary_repeated_supplied_slots_keep_their_rows() {
    repeated("supplied_repeated", false);
}

#[test]
fn lifecycle_repeated_supplied_slots_keep_their_rows() {
    repeated("supplied_repeated_lifecycle", true);
}

/// A `set` on two directives reaching one child: one row per occurrence.
#[test]
fn a_directive_set_section_keeps_one_row_per_child_occurrence() {
    for lifecycle in [false, true] {
        let case = Case::new("directive_set_section", lifecycle);
        case.file("child.md", "Child.\n");
        let directive = "::file ./child.md set.prologue=\"./clip.md\"\n";
        for occurrences in [2, 1] {
            case.document("", &format!("{}Visible.\n", format!("{directive}\n").repeat(occurrences)));
            let (code, report) = case.report(ALLOW);
            assert_eq!(code, Some(0), "{report:#}");
            let rows = reference_rows(&report);
            assert_eq!(rows.len(), occurrences, "{report:#}");
            assert!(rows.iter().all(|row| row["location"]["file"].as_str().unwrap().ends_with("child.md")), "{report:#}");
            assert_eq!(report["summary"]["broken"], occurrences, "{report:#}");
        }
    }
}

/// A policy stop after composition began adds only its own row: an empty
/// body denied, or a tolerated child failure denied.
fn denied_after_composition(name: &str, lifecycle: bool) {
    for key in KEYS {
        for flag in FLAGS {
            for (body, deny, broken) in [
                ("", "body/empty", 1),
                // `--set` reaches the failing child, whose slot is its own.
                ("Visible.\n\n::file ./child.md\n", "expression/arguments/invalid-value", if flag == "--set" { 2 } else { 1 }),
            ] {
                let shape = format!("{name} {key} {flag} {deny}");
                let case = Case::new(name, lifecycle);
                case.file("child.md", "{{ 1 / 0 }}\n");
                case.document("", body);
                let value = json!({ key: "./clip.md" }).to_string();
                let args = [ALLOW, &[flag, &value]].concat();

                let (code, allowed) = case.report(&args);
                assert_eq!(code, Some(0), "{shape} control: {allowed:#}");
                assert!(allowed["document"].is_string(), "{shape} control: {allowed:#}");

                let args = [&args[..], &["--deny", deny]].concat();
                let (code, report) = case.report(&args);
                assert_eq!(code, Some(1), "{shape}: {report:#}");
                assert_eq!(report["document"], Value::Null, "{shape}: {report:#}");
                assert_eq!(report["summary"]["broken"], broken, "{shape}: {report:#}");
                assert_eq!(rows(&report, MISSING).len(), broken, "{shape}: {report:#}");
                assert_eq!(reference_rows(&report).len(), broken, "{shape}: {report:#}");
                assert_eq!(rows(&report, deny).len(), 1, "{shape}: {report:#}");

                let plain = case.run(&args);
                assert_eq!(plain.code, Some(1), "{shape}: {}", plain.stderr);
                assert!(plain.stdout.is_empty(), "{shape}: {}", plain.stdout);
                assert_eq!(plain_rows(&plain.stderr), broken, "{shape}: {}", plain.stderr);
                assert_eq!(plain.stderr.matches(deny).count(), 1, "{shape}: {}", plain.stderr);
            }
        }
    }
}

#[test]
fn ordinary_denial_keeps_one_supplied_section_row() {
    denied_after_composition("supplied_denied", false);
}

#[test]
fn lifecycle_denial_keeps_one_supplied_section_row() {
    denied_after_composition("supplied_denied_lifecycle", true);
}

/// Stops before composition keep the reference row alone, beside only the
/// independent dependency refusal.
#[test]
fn an_early_stop_keeps_one_supplied_section_row() {
    for lifecycle in [false, true] {
        for flag in FLAGS {
            let value = json!({ "prologue": "./clip.md" }).to_string();
            let case = Case::new("supplied_early_stop", lifecycle);
            case.document("", "Visible.\n");
            let (code, report) = case.report(&[flag, &value]);
            assert_eq!(code, Some(1), "{report:#}");
            assert_eq!(report["document"], Value::Null, "{report:#}");
            assert_eq!(reference_rows(&report).len(), 1, "{report:#}");
            assert_eq!(report["diagnostics"].as_array().unwrap().iter().filter(|row| row["severity"] != "info").count(), 1, "{report:#}");

            case.document("name: '$(touch marker)'\nepilogue: './{{ name }}.md'\n", "Visible.\n");
            let (code, report) = case.report(&[ALLOW, &[flag, &value]].concat());
            assert_eq!(code, Some(1), "{report:#}");
            assert_eq!(report["document"], Value::Null, "{report:#}");
            assert_eq!(reference_rows(&report).len(), 1, "{report:#}");
            assert_eq!(rows(&report, "transclude/not-ready").len(), 1, "{report:#}");
            assert!(!case.fixture.cwd().join("marker").exists(), "the command ran");
        }
    }
}

/// Authored, computed, and quoted-body targets keep one recovered reference
/// with its authored position; a stdin target keeps composition's one warning.
#[test]
fn located_and_compose_only_recoveries_keep_one_report() {
    for lifecycle in [false, true] {
        for (frontmatter, body, line) in [
            ("prologue: ./clip.md\n", "Visible.\n", true),
            ("name: clip\nepilogue: './{{ name }}.md'\n", "Visible.\n", true),
            ("", "Visible.\n\n::file \"./clip.md\"\n", true),
        ] {
            let case = Case::new("located_recovery", lifecycle);
            case.document(frontmatter, body);
            let (code, report) = case.report(ALLOW);
            assert_eq!(code, Some(0), "{report:#}");
            let [row] = reference_rows(&report)[..] else { panic!("one row: {report:#}") };
            assert_eq!(row["severity"], "error", "{report:#}");
            assert_eq!(row["location"]["line"].is_u64(), line, "{report:#}");
            assert_eq!(report["summary"]["broken"], 1, "{report:#}");
            let plain = case.run(ALLOW);
            assert_eq!(plain_rows(&plain.stderr), 1, "{}", plain.stderr);
        }

        let case = Case::new("stdin_recovery", lifecycle);
        let gone = biscuit_file::to_forward_slash_string(&case.fixture.cwd().join("gone.md"));
        let event = if lifecycle { LIFECYCLE } else { "" };
        for body in [format!("---\n{event}---\n::file {gone}\n\nVisible.\n"), format!("---\n{event}prologue: {gone:?}\n---\nVisible.\n")] {
            let output = case.fixture.command().args(["compose", "--output", "json"]).args(ALLOW)
                .write_stdin(body.clone()).output().unwrap();
            let report: Value = serde_json::from_slice(&output.stdout).expect("one JSON report");
            assert_eq!(output.status.code(), Some(0), "{body}: {report:#}");
            let [row] = reference_rows(&report)[..] else { panic!("{body}: one row: {report:#}") };
            assert_eq!(row["severity"], "warn", "{body}: {report:#}");
            let plain = case.fixture.command().arg("compose").args(ALLOW).write_stdin(body.clone()).output().unwrap();
            let stderr = String::from_utf8_lossy(&plain.stderr);
            assert_eq!(plain_rows(&stderr), 1, "{body}: {stderr}");
        }
    }
}
