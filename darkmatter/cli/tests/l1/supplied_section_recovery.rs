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

/// One test per `KEYS` × `FLAGS` row of a recovery route, and one
/// empty-`--set` control per key: that control's arguments are the same for
/// both setters, so it runs once per route and key, not once per row.
macro_rules! recovery_tests {
    ($($module:ident: ($name:literal, $lifecycle:literal);)*) => {
        $(
            mod $module {
                use super::*;

                key_flag_rows! {
                    $name, $lifecycle;
                    prologue_state: "prologue" "--state",
                    prologue_set: "prologue" "--set",
                    epilogue_state: "epilogue" "--state",
                    epilogue_set: "epilogue" "--set",
                }

                #[test]
                fn prologue_empty_set_supplies_nothing() {
                    cleared_by_empty_set(concat!($name, "_prologue_empty_set"), $lifecycle, "prologue");
                }

                #[test]
                fn epilogue_empty_set_supplies_nothing() {
                    cleared_by_empty_set(concat!($name, "_epilogue_empty_set"), $lifecycle, "epilogue");
                }

                pub(super) const CLEARED: &[&str] = &["prologue", "epilogue"];
            }
        )*

        const RECOVERY_TESTS: &[(&str, &[(&str, &str)], &[&str])] = &[$((stringify!($module), $module::ROWS, $module::CLEARED)),*];
    };
}

macro_rules! key_flag_rows {
    ($name:literal, $lifecycle:literal; $($row:ident: $key:literal $flag:literal,)*) => {
        $(
            #[test]
            fn $row() {
                recovered_once(concat!($name, "_", stringify!($row)), $lifecycle, $key, $flag);
            }
        )*

        pub(super) const ROWS: &[(&str, &str)] = &[$(($key, $flag)),*];
    };
}

recovery_tests! {
    ordinary_supplied_section_recovery_is_one_row: ("supplied_once", false);
    lifecycle_supplied_section_recovery_is_one_row: ("supplied_once_lifecycle", true);
}

/// The stops `denied_after_composition` denies: `(name, body, denied code,
/// broken rows under --set)`. `--set` reaches the failing child, whose slot is
/// its own; `--state` fills only the root, so it always has one.
const STOP_CAUSES: [(&str, &str, &str, usize); 2] = [
    ("empty_body", "", "body/empty", 1),
    ("child_failure", "Visible.\n\n::file ./child.md\n", "expression/arguments/invalid-value", 2),
];

/// One test per `KEYS` × `FLAGS` × `STOP_CAUSES` row of a denial route.
macro_rules! denial_tests {
    ($($module:ident: ($name:literal, $lifecycle:literal);)*) => {
        $(
            mod $module {
                use super::*;

                denial_rows! {
                    $name, $lifecycle;
                    prologue_state_empty_body: "prologue" "--state" "empty_body",
                    prologue_state_child_failure: "prologue" "--state" "child_failure",
                    prologue_set_empty_body: "prologue" "--set" "empty_body",
                    prologue_set_child_failure: "prologue" "--set" "child_failure",
                    epilogue_state_empty_body: "epilogue" "--state" "empty_body",
                    epilogue_state_child_failure: "epilogue" "--state" "child_failure",
                    epilogue_set_empty_body: "epilogue" "--set" "empty_body",
                    epilogue_set_child_failure: "epilogue" "--set" "child_failure",
                }
            }
        )*

        const DENIAL_TESTS: &[(&str, &[(&str, &str, &str)])] = &[$((stringify!($module), $module::ROWS)),*];
    };
}

macro_rules! denial_rows {
    ($name:literal, $lifecycle:literal; $($row:ident: $key:literal $flag:literal $cause:literal,)*) => {
        $(
            #[test]
            fn $row() {
                denied_after_composition(concat!($name, "_", stringify!($row)), $lifecycle, $key, $flag, $cause);
            }
        )*

        pub(super) const ROWS: &[(&str, &str, &str)] = &[$(($key, $flag, $cause)),*];
    };
}

denial_tests! {
    ordinary_denial_keeps_one_supplied_section_row: ("supplied_denied", false);
    lifecycle_denial_keeps_one_supplied_section_row: ("supplied_denied_lifecycle", true);
}

/// A `KEYS`, `FLAGS`, or `STOP_CAUSES` value without a generated test would
/// never run.
#[test]
fn every_key_and_flag_has_a_generated_test() {
    let table: Vec<_> = KEYS.iter().flat_map(|key| FLAGS.map(|flag| (*key, flag))).collect();
    for (module, rows, cleared) in RECOVERY_TESTS {
        assert_eq!(*rows, table, "{module}: add the row to `recovery_tests!`");
        assert_eq!(*cleared, KEYS, "{module}: add the key's empty-`--set` control to `recovery_tests!`");
    }
    let table: Vec<_> = table.iter().flat_map(|(key, flag)| STOP_CAUSES.map(|(cause, ..)| (*key, *flag, cause))).collect();
    for (module, rows) in DENIAL_TESTS {
        assert_eq!(*rows, table, "{module}: add the row to `denial_tests!`");
    }
}

fn recovered_once(name: &str, lifecycle: bool, key: &str, flag: &str) {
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

    // Creating the target clears the row under `--state` (a `--set` value
    // reaches the target too, which would then include itself).
    if flag == "--state" {
        case.file("clip.md", "Clipped.\n");
        let (code, report) = case.report(&args);
        assert_eq!((code, reference_rows(&report).len()), (Some(0), 0), "{shape} created: {report:#}");
        assert!(report["document"].as_str().unwrap().contains("Clipped."), "{shape}: {report:#}");
    }
}

/// An empty `--set` list for `key` supplies no section, so nothing is
/// checked or broken.
fn cleared_by_empty_set(name: &str, lifecycle: bool, key: &str) {
    let case = Case::new(name, lifecycle);
    case.document("", "Visible body.\n");
    let empty = json!({ key: [] }).to_string();
    let (code, report) = case.report(&[ALLOW, &["--set", &empty]].concat());
    assert_eq!((code, reference_rows(&report).len()), (Some(0), 0), "{name} []: {report:#}");
    assert_eq!(report["summary"]["broken"], 0, "{name} []: {report:#}");
}

/// An `initialize` `set` and a schema default supply a section too.
fn assigned_or_defaulted(key: &str) {
    for (name, lifecycle, frontmatter) in [
        ("assigned", false, format!("initialize:\n  - set:\n      {key}: ./clip.md\n")),
        ("assigned_over", false, format!("initialize:\n  - set:\n      {key}: ./clip.md\n{key}: ./old.md\n")),
        ("defaulted", false, format!("$schema:\n  {key}: string(default(./clip.md))\n")),
        ("defaulted_lifecycle", true, format!("$schema:\n  {key}: string(default(./clip.md))\n")),
    ] {
        let case = Case::new(&format!("{name}_{key}"), lifecycle);
        case.file("old.md", "Old.\n");
        case.document(&frontmatter, "Visible body.\n");
        let (code, report) = case.report(ALLOW);
        assert_eq!(code, Some(0), "{name} {key}: {report:#}");
        assert_eq!(report["summary"]["broken"], 1, "{name} {key}: {report:#}");
        assert_eq!(reference_rows(&report).len(), 1, "{name} {key}: {report:#}");
    }
}

macro_rules! key_tests {
    ($($key:ident,)*) => {
        mod an_assigned_or_defaulted_section_recovery_is_one_row {
            use super::*;

            $(
                #[test]
                fn $key() {
                    assigned_or_defaulted(stringify!($key));
                }
            )*
        }

        const KEY_TESTS: &[&str] = &[$(stringify!($key)),*];
    };
}

key_tests! {
    prologue,
    epilogue,
}

/// A `KEYS` value without a generated test would never run.
#[test]
fn every_key_has_a_generated_test() {
    assert_eq!(KEY_TESTS, KEYS, "add the key to `key_tests!`");
}

/// One row per slot per occurrence: `(row, flag, setter value, body, rows)`.
/// A `--set` value reaches each included child too; `--state` fills only the
/// root.
fn repeated_cases() -> Vec<(&'static str, &'static str, String, &'static str, usize)> {
    let child_twice = "::file ./child.md\n\n::file ./child.md\n\nVisible.\n";
    let child_once = "::file ./child.md\n\nVisible.\n";
    let list = |key: &str, n: usize| json!({ key: vec!["./clip.md"; n] }).to_string();
    let both = json!({ "prologue": "./clip.md", "epilogue": "./clip.md" }).to_string();
    vec![
        ("set_two_prologues", "--set", list("prologue", 2), "Visible.\n", 2),
        ("set_two_epilogues", "--set", list("epilogue", 2), "Visible.\n", 2),
        ("state_two_prologues", "--state", list("prologue", 2), "Visible.\n", 2),
        ("state_two_epilogues", "--state", list("epilogue", 2), "Visible.\n", 2),
        ("set_one_prologue", "--set", list("prologue", 1), "Visible.\n", 1),
        ("set_both", "--set", both.clone(), "Visible.\n", 2),
        ("state_both", "--state", both.clone(), "Visible.\n", 2),
        // The root slot and one slot in each of the child's occurrences.
        ("set_prologue_child_twice", "--set", json!({ "prologue": "./clip.md" }).to_string(), child_twice, 3),
        ("set_prologue_child_once", "--set", json!({ "prologue": "./clip.md" }).to_string(), child_once, 2),
        ("set_two_epilogues_child_twice", "--set", list("epilogue", 2), child_twice, 6),
        ("set_both_child_twice", "--set", both, child_twice, 6),
        ("state_prologue_child_twice", "--state", json!({ "prologue": "./clip.md" }).to_string(), child_twice, 1),
    ]
}

/// The `repeated_cases` row named `row`, in a fixture of its own.
fn repeated(name: &str, lifecycle: bool, row: &str) {
    let case = Case::new(&format!("{name}_{row}"), lifecycle);
    case.file("child.md", "Child.\n");
    let (_, flag, value, body, expected) = repeated_cases().into_iter().find(|case| case.0 == row).expect("a `repeated_cases` row");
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

/// One test per `repeated_cases` row on each route.
macro_rules! repeated_tests {
    ($($row:ident,)*) => {
        mod ordinary_repeated_supplied_slots_keep_their_rows {
            use super::*;

            $(
                #[test]
                fn $row() {
                    repeated("supplied_repeated", false, stringify!($row));
                }
            )*
        }

        mod lifecycle_repeated_supplied_slots_keep_their_rows {
            use super::*;

            $(
                #[test]
                fn $row() {
                    repeated("supplied_repeated_lifecycle", true, stringify!($row));
                }
            )*
        }

        const REPEATED_TESTS: &[&str] = &[$(stringify!($row)),*];
    };
}

repeated_tests! {
    set_two_prologues,
    set_two_epilogues,
    state_two_prologues,
    state_two_epilogues,
    set_one_prologue,
    set_both,
    state_both,
    set_prologue_child_twice,
    set_prologue_child_once,
    set_two_epilogues_child_twice,
    set_both_child_twice,
    state_prologue_child_twice,
}

/// A `repeated_cases` row without a generated test would never run, and a
/// name used twice would run two rows in one fixture.
#[test]
fn every_repeated_case_has_a_generated_test() {
    let table: Vec<_> = repeated_cases().into_iter().map(|case| case.0).collect();
    assert_eq!(table, REPEATED_TESTS, "add the row to `repeated_tests!`");
    assert_eq!(table.iter().collect::<std::collections::BTreeSet<_>>().len(), table.len(), "row names are unique");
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
/// body denied, or a tolerated child failure denied (`cause` names the
/// `STOP_CAUSES` row). The allowed run is the positive control.
fn denied_after_composition(name: &str, lifecycle: bool, key: &str, flag: &str, cause: &str) {
    let (_, body, deny, set_broken) = STOP_CAUSES.into_iter().find(|row| row.0 == cause).expect("a `STOP_CAUSES` row");
    let broken = if flag == "--set" { set_broken } else { 1 };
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

/// Stops before composition keep the reference row alone, beside only the
/// independent dependency refusal.
fn early_stop(name: &str, lifecycle: bool) {
    for flag in FLAGS {
        let value = json!({ "prologue": "./clip.md" }).to_string();
        let case = Case::new(&format!("{name}_{}", flag.trim_start_matches('-')), lifecycle);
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

mod an_early_stop_keeps_one_supplied_section_row {
    use super::*;

    #[test]
    fn ordinary() {
        early_stop("supplied_early_stop", false);
    }

    #[test]
    fn lifecycle() {
        early_stop("supplied_early_stop_lifecycle", true);
    }
}

/// Authored, computed, and quoted-body targets keep one recovered reference
/// with its authored position.
fn located(name: &str, lifecycle: bool) {
    for (frontmatter, body, line) in [
        ("prologue: ./clip.md\n", "Visible.\n", true),
        ("name: clip\nepilogue: './{{ name }}.md'\n", "Visible.\n", true),
        ("", "Visible.\n\n::file \"./clip.md\"\n", true),
    ] {
        let case = Case::new(name, lifecycle);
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
}

/// A stdin target keeps composition's one warning.
fn stdin_recovered(name: &str, lifecycle: bool) {
    let case = Case::new(name, lifecycle);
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

mod located_and_compose_only_recoveries_keep_one_report {
    use super::*;

    #[test]
    fn ordinary_located() {
        located("located_recovery", false);
    }

    #[test]
    fn lifecycle_located() {
        located("located_recovery_lifecycle", true);
    }

    #[test]
    fn ordinary_stdin() {
        stdin_recovered("stdin_recovery", false);
    }

    #[test]
    fn lifecycle_stdin() {
        stdin_recovered("stdin_recovery_lifecycle", true);
    }
}
