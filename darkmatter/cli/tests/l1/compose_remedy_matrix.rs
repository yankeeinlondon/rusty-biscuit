//! `md compose` names each problem's fix for the construct that wrote it,
//! on every route: the JSON `detail.hint` (or the message of a template that
//! states the remedy itself), the human report, the lifecycle
//! route, and the run that recovers a missing target. The hint
//! names the construct's own edit and no other construct's, and one edit
//! clears the finding.

use crate::common;

use common::CliProcessFixture;
use serde_json::Value;

/// A defect a construct wrote: the frontmatter and body that raise it, the
/// other files it needs, the token its hint names, the tokens it must not
/// name, and the one edit (a file and its new text) that fixes it.
struct Case {
    name: &'static str,
    frontmatter: &'static str,
    body: &'static str,
    files: &'static [(&'static str, &'static str)],
    token: &'static str,
    absent: &'static [&'static str],
    /// Whether `--allow missing-transclusions` recovers it.
    recoverable: bool,
    fix: (&'static str, &'static str),
}

const NOT_FILE: &[&str] = &["`::code`", "`prologue:`", "`epilogue:`"];
const NOT_CODE: &[&str] = &["`::file`", "`prologue:`", "`epilogue:`"];
const NOT_PROLOGUE: &[&str] = &["`::file`", "`::code`", "`epilogue:`"];
const NOT_EPILOGUE: &[&str] = &["`::file`", "`::code`", "`prologue:`"];

const CASES: &[Case] = &[
    Case { name: "file-missing", frontmatter: "", body: "# Doc\n\n::file ./gone.md\n", files: &[], token: "`::file`", absent: NOT_FILE, recoverable: true, fix: ("gone.md", "Gone.\n") },
    Case { name: "code-missing", frontmatter: "", body: "# Doc\n\n::code ./gone.rs\n", files: &[], token: "`::code`", absent: NOT_CODE, recoverable: true, fix: ("gone.rs", "fn main() {}\n") },
    Case { name: "prologue-missing", frontmatter: "prologue: ./intro.md\n", body: "# Doc\n", files: &[], token: "`prologue:`", absent: NOT_PROLOGUE, recoverable: true, fix: ("intro.md", "Intro.\n") },
    Case { name: "epilogue-missing", frontmatter: "epilogue: ./outro.md\n", body: "# Doc\n", files: &[], token: "`epilogue:`", absent: NOT_EPILOGUE, recoverable: true, fix: ("outro.md", "Outro.\n") },
    Case {
        name: "file-unsupported",
        frontmatter: "",
        body: "# Doc\n\n::file ./notes.txt\n",
        files: &[("notes.txt", "notes\n")],
        token: "`::code`",
        absent: &["`prologue:`", "`epilogue:`"],
        recoverable: false,
        fix: ("doc.md", "---\ntitle: doc\n---\n# Doc\n\n::code ./notes.txt\n"),
    },
    Case {
        name: "prologue-unsupported",
        frontmatter: "prologue: ./notes.txt\n",
        body: "# Doc\n",
        files: &[("notes.txt", "notes\n"), ("notes.md", "notes\n")],
        token: "`prologue:`",
        absent: NOT_PROLOGUE,
        recoverable: false,
        fix: ("doc.md", "---\ntitle: doc\nprologue: ./notes.md\n---\n# Doc\n"),
    },
    Case { name: "prologue-null", frontmatter: "prologue:\n", body: "# Doc\n", files: &[], token: "`prologue: []`", absent: NOT_PROLOGUE, recoverable: false, fix: ("doc.md", "---\ntitle: doc\nprologue: []\n---\n# Doc\n") },
    Case { name: "epilogue-null", frontmatter: "epilogue:\n", body: "# Doc\n", files: &[], token: "`epilogue: []`", absent: NOT_EPILOGUE, recoverable: false, fix: ("doc.md", "---\ntitle: doc\nepilogue: []\n---\n# Doc\n") },
    Case { name: "body-empty", frontmatter: "", body: "", files: &[], token: "after the frontmatter", absent: &["`::file`", "`::code`", "prompt"], recoverable: false, fix: ("doc.md", "---\ntitle: doc\n---\nText.\n") },
];

/// How the run is made.
#[derive(Clone, Copy, Debug)]
enum Route {
    Json,
    Human,
    Lifecycle,
    Recovered,
}

const LIFECYCLE: &str = "composed:\n  - stdout: done\n";

fn write(fixture: &CliProcessFixture, case: &Case, route: Route) {
    let event = if matches!(route, Route::Lifecycle) { LIFECYCLE } else { "" };
    fixture.write_file("cwd/doc.md", &format!("---\ntitle: doc\n{}{event}---\n{}", case.frontmatter, case.body));
    for (name, text) in case.files {
        fixture.write_file(format!("cwd/{name}"), text);
    }
}

/// The run's status and its report: the JSON envelope, or the human stderr.
fn run(fixture: &CliProcessFixture, route: Route) -> (Option<i32>, String) {
    let mut command = fixture.command();
    command.arg("compose");
    if !matches!(route, Route::Human) {
        command.args(["--output", "json"]);
    }
    if matches!(route, Route::Recovered) {
        command.args(["--allow", "missing-transclusions"]);
    }
    let output = command.arg(fixture.cwd().join("doc.md")).output().unwrap();
    let text = if matches!(route, Route::Human) { &output.stderr } else { &output.stdout };
    (output.status.code(), String::from_utf8_lossy(text).into_owned())
}

/// The case's actionable rows: every error or warning naming the case's
/// token in its hint.
fn rows(report: &Value) -> Vec<&Value> {
    report["diagnostics"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|row| matches!(row["severity"].as_str(), Some("error" | "warn")))
        .collect()
}

/// The row's fix: its `detail.hint`, or the message of a template that
/// states the remedy itself and so declares no `hint`.
fn fix_text(row: &Value) -> Option<&str> {
    row["detail"]["hint"].as_str().or_else(|| row["message"].as_str())
}

/// Runs every route of the case named `name`, returning the cells run.
fn check(name: &str) -> usize {
    let case = CASES.iter().find(|case| case.name == name).expect("a case");
    let mut cells = 0;
    {
        for route in [Route::Json, Route::Human, Route::Lifecycle, Route::Recovered] {
            if matches!(route, Route::Recovered) && !case.recoverable {
                continue;
            }
            cells += 1;
            let cell = format!("{} {route:?}", case.name);
            let fixture = CliProcessFixture::named(&format!("remedy-{}", case.name));
            write(&fixture, case, route);
            let (status, output) = run(&fixture, route);
            if matches!(route, Route::Recovered) {
                assert_eq!(status, Some(0), "{cell}: the allowance recovers the miss: {output}");
            }
            let code = if matches!(route, Route::Human) {
                assert!(output.contains("■ ") || output.starts_with('⤫'), "{cell}: {output}");
                let plain = output.replace('\n', " ").split_whitespace().collect::<Vec<_>>().join(" ");
                assert!(plain.contains(case.token), "{cell}: {output}");
                None
            } else {
                let report: Value = serde_json::from_str(&output).unwrap_or_else(|error| panic!("{cell}: {error}: {output}"));
                let rows = rows(&report);
                assert!(!rows.is_empty(), "{cell}: {report:#}");
                for row in &rows {
                    let hint = fix_text(row).unwrap_or_else(|| panic!("{cell}: a row without its fix: {row:#}"));
                    assert!(!hint.is_empty(), "{cell}");
                }
                let row = rows
                    .iter()
                    .find(|row| fix_text(row).is_some_and(|hint| hint.contains(case.token)))
                    .unwrap_or_else(|| panic!("{cell}: no fix names {}: {report:#}", case.token));
                let hint = fix_text(row).unwrap();
                for other in case.absent {
                    assert!(!hint.contains(other), "{cell}: names {other}: {hint}");
                }
                Some(row["code"].as_str().unwrap().to_string())
            };

            // One edit clears the finding.
            let (fix, text) = case.fix;
            let text = if fix == "doc.md" && matches!(route, Route::Lifecycle) {
                text.replacen("title: doc\n", &format!("title: doc\n{LIFECYCLE}"), 1)
            } else {
                text.to_string()
            };
            fixture.write_file(format!("cwd/{fix}"), &text);
            let (status, output) = run(&fixture, route);
            assert_eq!(status, Some(0), "{cell}: the fix composes: {output}");
            if let Some(code) = code {
                let report: Value = serde_json::from_str(&output).unwrap();
                assert!(rows(&report).iter().all(|row| row["code"] != code.as_str()), "{cell}: {report:#}");
            } else {
                assert!(!output.contains(case.token) || !output.contains("hint:"), "{cell}: {output}");
            }
        }
    }
    cells
}

/// One test per case, so the cases run in parallel.
macro_rules! cases {
    ($($test:ident => $name:literal),* $(,)?) => {
        $(#[test] fn $test() { assert!(check($name) >= 3, "every route ran"); })*

        #[test]
        fn every_case_has_its_test() {
            let tested = [$($name),*];
            assert!(CASES.iter().all(|case| tested.contains(&case.name)), "a case with no test");
        }
    };
}

cases!(
    file_missing => "file-missing",
    code_missing => "code-missing",
    prologue_missing => "prologue-missing",
    epilogue_missing => "epilogue-missing",
    file_unsupported => "file-unsupported",
    prologue_unsupported => "prologue-unsupported",
    prologue_null => "prologue-null",
    epilogue_null => "epilogue-null",
    body_empty => "body-empty",
);
