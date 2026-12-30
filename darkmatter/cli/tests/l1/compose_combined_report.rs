//! `md compose`'s combined report after a reference stop, through the binary.
//!
//! A broken reference stops the run. The checks that do not depend on it
//! (the call check, the schema verdict, the prospective empty body) still
//! run passively, and when one of them adds a finding the run prints one
//! report for the document instead of the reference report alone. When they
//! add nothing, the run prints what it always printed. The `notes.md` fixture
//! under `tests/fixtures/findings/` is the spec's case; its expected outputs
//! are beside it, with the fixture workspace written `<WS>`.

use crate::common;

use common::CliProcessFixture;
use std::path::{Path, PathBuf};

/// One `md` run: exit status and both streams, the workspace written `<WS>`.
#[derive(Debug)]
struct Run {
    status: Option<i32>,
    stdout: String,
    stderr: String,
}

/// Runs `md compose` with `args` on a plain 80-column terminal, with
/// `document` written as `cwd/<name>` and passed after `args`. Stderr is no
/// terminal here, so its reports are never wrapped.
/// The child the findings fixtures include from a block whose condition is
/// false. It includes a file that does not exist, so the approval walk, which
/// reads every child whatever the condition around its inclusion, stops on
/// it, while composition and the reference check leave it out.
const CHANGES: &str = include_str!("../fixtures/findings/changes.md");

fn compose(test: &str, name: &str, document: &str, args: &[&str]) -> Run {
    let fixture = CliProcessFixture::named(test);
    fixture.write_file("cwd/changes.md", CHANGES);
    // A Windows checkout may carry CRLF; the JSON baseline's spans count LF.
    let path = fixture.write_file(format!("cwd/{name}"), &document.replace("\r\n", "\n"));
    let output = fixture
        .command_builder()
        .plain_terminal(80, 40)
        .build()
        .arg("compose")
        .args(args)
        .arg(&path)
        .output()
        .unwrap();
    observed(&fixture, &output)
}

fn observed(fixture: &CliProcessFixture, output: &std::process::Output) -> Run {
    Run {
        status: output.status.code(),
        stdout: normalize(&String::from_utf8_lossy(&output.stdout), fixture.workspace_path()),
        stderr: normalize(&String::from_utf8_lossy(&output.stderr), fixture.workspace_path()),
    }
}

/// `text` with every spelling of the fixture workspace written `<WS>` and
/// Windows separators inside it written `/`; line endings normalized.
fn normalize(text: &str, workspace: &Path) -> String {
    let mut roots = vec![workspace.to_path_buf()];
    if let Ok(canonical) = biscuit_file::canonicalize_simplified(workspace) { roots.push(canonical); }
    let spellings = spellings_of(&roots);
    if let Ok(mut value) = serde_json::from_str::<serde_json::Value>(text)
        && value["diagnostics"].is_array()
    {
        normalize_json_paths(&mut value, &spellings);
        return format!("{}\n", serde_json::to_string_pretty(&value).unwrap());
    }
    normalize_path_text(text, &spellings)
        .replace("\\\\", "/").replace("\\\"", "\u{0}").replace('\\', "/").replace('\u{0}', "\\\"")
}

/// Every spelling of `roots`, longest first: one root can contain another
/// (macOS's `/var/...` inside `/private/var/...`), and replacing the shorter
/// first would leave `/private<WS>`.
fn spellings_of(roots: &[PathBuf]) -> Vec<String> {
    let mut spellings: Vec<String> = roots.iter().flat_map(|root| {
        let native = root.display().to_string();
        [native.replace('\\', "\\\\"), native, biscuit_file::to_forward_slash_string(root)]
    }).collect();
    spellings.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    spellings.dedup();
    spellings
}

fn normalize_json_paths(value: &mut serde_json::Value, spellings: &[String]) {
    match value {
        serde_json::Value::String(text) => *text = normalize_path_text(text, spellings),
        serde_json::Value::Array(values) => values.iter_mut().for_each(|value| normalize_json_paths(value, spellings)),
        serde_json::Value::Object(values) => values.values_mut().for_each(|value| normalize_json_paths(value, spellings)),
        _ => {}
    }
}

fn normalize_path_text(text: &str, spellings: &[String]) -> String {
    let mut normalized = text.replace("\r\n", "\n");
    for spelling in spellings { normalized = normalized.replace(spelling, "<WS>"); }
    // JSON messages contain Markdown escapes; only the fixture's path separators change.
    normalized.replace("<WS>\\cwd\\", "<WS>/cwd/")
        .replace("<WS>\\cwd/", "<WS>/cwd/")
        .replace("<WS>/cwd\\", "<WS>/cwd/")
}

#[test]
fn snapshot_normalizes_mixed_fixture_separators_without_changing_message_escapes() {
    let workspace = [r"C:\workspace".to_owned()];
    let text = r"C:\workspace\cwd/notes.md; C:\workspace/cwd\notes.md; leave \`draft\` quoted";
    assert_eq!(normalize_path_text(text, &workspace), r"<WS>/cwd/notes.md; <WS>/cwd/notes.md; leave \`draft\` quoted");
}

#[test]
fn a_canonical_root_that_contains_the_workspace_normalizes_without_its_prefix() {
    let workspace = std::env::temp_dir().join("dm-alias-probe").join("ws");
    let canonical = Path::new("/private").join(workspace.strip_prefix("/").unwrap_or(&workspace));
    let child = |root: &Path| root.join("cwd").join("notes.md").display().to_string();
    let text = format!("{} {}", child(&workspace), child(&canonical));
    for roots in [[workspace.clone(), canonical.clone()], [canonical.clone(), workspace.clone()]] {
        let normalized = normalize_path_text(&text, &spellings_of(&roots));
        assert!(!normalized.contains("/private"), "{normalized}");
        assert_eq!(normalized.matches("<WS>").count(), 2, "{normalized}");
    }
}

/// `notes.md` with `draft` set to `value`.
fn notes_with(value: &str) -> String {
    include_str!("../fixtures/findings/notes.md").replace("draft: false", &format!("draft: {value}"))
}

#[test]
fn notes_md_reports_the_missing_file_and_the_empty_body_together() {
    let run = compose("combined-notes-plain", "notes.md", include_str!("../fixtures/findings/notes.md"), &[]);
    assert_eq!(run.status, Some(1), "{}", run.stderr);
    assert_eq!(run.stdout, "");
    assert_eq!(run.stderr, include_str!("../fixtures/findings/notes_plain.txt").replace("\r\n", "\n"));
}

#[test]
fn notes_md_json_carries_both_findings_in_one_envelope() {
    let run = compose(
        "combined-notes-json",
        "notes.md",
        include_str!("../fixtures/findings/notes.md"),
        &["--output", "json"],
    );
    assert_eq!(run.status, Some(1), "{}", run.stdout);
    assert_eq!(run.stderr, "");
    let mut actual: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    for record in actual["diagnostics"].as_array_mut().unwrap() {
        chrono::DateTime::parse_from_rfc3339(record["at"].as_str().expect("an occurrence time")).unwrap();
        record["at"] = "2026-11-30T00:00:00Z".into();
    }
    let expected: serde_json::Value = serde_json::from_str(include_str!("../fixtures/findings/notes_json.json")).unwrap();
    assert_eq!(actual, expected, "actual report:\n{}", serde_json::to_string_pretty(&actual).unwrap());
}

/// A true condition includes the broken inclusion, so nothing but the
/// reference is wrong: the run prints the reference report it always printed.
#[test]
fn a_true_condition_prints_the_reference_report_alone() {
    let run = compose("combined-notes-true", "notes.md", &notes_with("true"), &[]);
    assert_eq!(run.status, Some(1), "{}", run.stderr);
    assert_eq!(run.stdout, "");
    assert_eq!(
        run.stderr,
        "\n\
Broken references in notes.md

changes.md (transcluded at notes.md)

  ■ Error: Missing File for Transclusion: ./missing.md (transclude/missing-file)
  ┃
  ┃ No file exists at `./missing.md`, which `::file` names. Create the file, or correct the reference.
  ┃
  ┃ changes.md
  ┃
  ┃ ▶ ::file ./missing.md
  ┃   ^^^^^^^^^^^^^^^^^^^

Checked 2 references across 2 documents: 1 ok, 1 broken
"
    );
}

/// A block whose condition is false never reads the file it names, so a
/// missing file there stops nothing: the run composes the empty body and
/// warns about it, with no transclusion finding.
#[test]
fn a_false_condition_never_reads_the_missing_file_it_guards() {
    let document = include_str!("../fixtures/findings/notes.md").replace("./changes.md", "./missing.md");
    let run = compose("combined-notes-guarded", "notes.md", &document, &[]);
    assert_eq!(run.status, Some(0), "{}", run.stderr);
    assert_eq!(run.stdout, "\n");
    assert!(!run.stderr.contains("(transclude/missing-file)"), "{}", run.stderr);
    assert_eq!(run.stderr.matches("The body is empty").count(), 1, "{}", run.stderr);
    assert_eq!(common::shown_sites(&run.stderr, "notes.md", &document), [(5, 1)], "{}", run.stderr);
    assert!(!run.stderr.contains("Checked"), "{}", run.stderr);
}

/// An expression that fails when it is evaluated is reported once the
/// references are fixed, but it leaves the body without a verdict, so the
/// empty-body check is reported not run beside the broken references.
#[test]
fn a_later_expression_failure_leaves_the_empty_body_unchecked() {
    let document = "[one](./missing-one.md)\n[two](./missing-two.md)\n\n{{ 1 / 0 }}\n";
    let run = compose("combined-expression", "doc.md", document, &[]);
    assert_eq!(run.status, Some(1), "{}", run.stderr);
    assert_eq!(
        rows(&run.stderr),
        [
            "  ■ Error: Missing File for Link: ./missing-one.md (link/missing-file) No file exists at the hyperlink destination `./missing-one.md`. Create the file, or correct the link.",
            "  ■ Error: Missing File for Link: ./missing-two.md (link/missing-file) No file exists at the hyperlink destination `./missing-two.md`. Create the file, or correct the link.",
            "  ℹ not checked: empty body (the document did not compose: Invalid Argument Value: division (expression/arguments/invalid-value))",
        ],
        "{}",
        run.stderr
    );
    assert!(run.stderr.ends_with("Checked doc.md: 2 errors, 0 warnings, 1 check not run\n"), "{}", run.stderr);
}

/// A broken inclusion beside `{{ 3 / 0 }}`, with content before both.
const BROKEN_AND_FAILING: &str = "---\ntitle: x\n---\nhello\n\n{{ 3 / 0 }}\n\n::file ./missing.md\n";

/// The row the expression failure leaves for the empty-body check.
const UNCHECKED_BY_DIVISION: &str =
    "not checked: empty body (the document did not compose: Invalid Argument Value: division (expression/arguments/invalid-value))";

/// The headline of each finding in a combined report: an entry's header
/// with the first line of its message, and each not-checked row.
fn rows(stderr: &str) -> Vec<String> {
    let lines: Vec<&str> = stderr.lines().collect();
    lines
        .iter()
        .enumerate()
        .filter_map(|(index, line)| {
            if let Some(header) = line.strip_prefix("  ■ ") {
                let message = lines.get(index + 2).and_then(|next| next.strip_prefix("  ┃ ")).unwrap_or_default();
                Some(format!("  ■ {header} {message}"))
            } else {
                line.starts_with("  ℹ ").then(|| line.to_string())
            }
        })
        .collect()
}

/// The `code` of every record in a JSON envelope.
fn codes(stdout: &str) -> Vec<String> {
    let report: serde_json::Value = serde_json::from_str(stdout).unwrap();
    report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|record| record["code"].as_str().unwrap().to_string())
        .collect()
}

/// The `message` of the record with `code` in a JSON envelope.
fn message_of(stdout: &str, code: &str) -> String {
    let report: serde_json::Value = serde_json::from_str(stdout).unwrap();
    report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|record| record["code"] == code)
        .and_then(|record| record["message"].as_str())
        .unwrap_or_else(|| panic!("no {code} in {report:#}"))
        .to_string()
}

#[test]
fn a_broken_inclusion_and_a_failing_expression_report_the_unchecked_body() {
    let plain = compose("combined-division-plain", "doc.md", BROKEN_AND_FAILING, &[]);
    assert_eq!(plain.status, Some(1), "{}", plain.stderr);
    assert_eq!(plain.stdout, "");
    assert_eq!(
        rows(&plain.stderr),
        ["  ■ Error: Missing File for Transclusion: ./missing.md (transclude/missing-file) No file exists at `./missing.md`, which `::file` names. Create the file, or correct the reference.", &format!("  ℹ {UNCHECKED_BY_DIVISION}")],
        "{}",
        plain.stderr
    );
    assert!(plain.stderr.ends_with("Checked doc.md: 1 error, 0 warnings, 1 check not run\n"), "{}", plain.stderr);

    let json = compose("combined-division-json", "doc.md", BROKEN_AND_FAILING, &["--output", "json"]);
    assert_eq!(json.status, Some(1), "{}", json.stdout);
    assert_eq!(json.stderr, "");
    assert_eq!(codes(&json.stdout), ["transclude/missing-file", "dm.check.not_checked"], "{}", json.stdout);
    assert_eq!(message_of(&json.stdout, "dm.check.not_checked"), UNCHECKED_BY_DIVISION);
}

/// The lifecycle route keeps the same verdict, after `initialize` ran.
#[test]
fn the_lifecycle_route_reports_the_unchecked_body_after_initialize() {
    let document = BROKEN_AND_FAILING.replace("title: x\n", "title: x\ninitialize:\n  - info: \"event:initialize\"\n");
    let plain = compose("combined-division-lifecycle-plain", "doc.md", &document, &[]);
    assert_eq!(plain.status, Some(1), "{}", plain.stderr);
    assert_eq!(plain.stdout, "");
    let initialize = plain.stderr.find("event:initialize").expect("initialize ran");
    let report = plain.stderr.find("Checked doc.md: 1 error, 0 warnings, 1 check not run").expect("the combined report");
    assert!(initialize < report, "{}", plain.stderr);
    assert_eq!(
        rows(&plain.stderr),
        ["  ■ Error: Missing File for Transclusion: ./missing.md (transclude/missing-file) No file exists at `./missing.md`, which `::file` names. Create the file, or correct the reference.", &format!("  ℹ {UNCHECKED_BY_DIVISION}")],
        "{}",
        plain.stderr
    );

    let json = compose("combined-division-lifecycle-json", "doc.md", &document, &["--output", "json"]);
    assert_eq!(json.status, Some(1), "{}", json.stdout);
    assert_eq!(json.stderr, "");
    assert_eq!(codes(&json.stdout), ["transclude/missing-file", "dm.check.not_checked"], "{}", json.stdout);
    assert_eq!(message_of(&json.stdout, "dm.check.not_checked"), UNCHECKED_BY_DIVISION);
    let report: serde_json::Value = serde_json::from_str(&json.stdout).unwrap();
    assert!(report["lifecycle_output"].to_string().contains("event:initialize"), "{report:#}");
}

/// Fixing the expression leaves the broken inclusion alone: the run prints
/// the reference report it always printed, with no unchecked row.
#[test]
fn fixing_the_expression_leaves_the_reference_report_alone() {
    let document = BROKEN_AND_FAILING.replace("{{ 3 / 0 }}", "{{ 3 / 1 }}");
    let plain = compose("combined-division-fixed-plain", "doc.md", &document, &[]);
    assert_eq!(plain.status, Some(1), "{}", plain.stderr);
    assert_eq!(plain.stdout, "");
    assert_eq!(
        plain.stderr,
        "\n\
Broken references in doc.md

doc.md

  ■ Error: Missing File for Transclusion: ./missing.md (transclude/missing-file)
  ┃
  ┃ No file exists at `./missing.md`, which `::file` names. Create the file, or correct the reference.
  ┃
  ┃ doc.md
  ┃
  ┃   {{ 3 / 1 }}
  ┃
  ┃ ▶ ::file ./missing.md
  ┃   ^^^^^^^^^^^^^^^^^^^

Checked 1 reference across 1 document: 0 ok, 1 broken
"
    );

    let json = compose("combined-division-fixed-json", "doc.md", &document, &["--output", "json"]);
    assert_eq!(json.status, Some(1), "{}", json.stdout);
    assert_eq!(json.stderr, "");
    assert_eq!(codes(&json.stdout), ["transclude/missing-file"], "{}", json.stdout);
}

/// A missing required property is the schema verdict's own finding; the
/// empty body it stops is reported not run.
#[test]
fn a_missing_required_property_beside_a_broken_reference_reports_both() {
    let document = "---\n$schema:\n  count: number(required)\n---\nhello\n::file ./missing.md\n";
    let plain = compose("combined-required-plain", "schema.md", document, &[]);
    assert_eq!(plain.status, Some(1), "{}", plain.stderr);
    let rows = rows(&plain.stderr);
    assert_eq!(rows.len(), 3, "{}", plain.stderr);
    assert_eq!(rows[0], "  ■ Error: Missing File for Transclusion: ./missing.md (transclude/missing-file) No file exists at `./missing.md`, which `::file` names. Create the file, or correct the reference.", "{}", plain.stderr);
    assert!(rows[1].starts_with("  ■ Error: ") && rows[1].contains("(parameters/missing)") && rows[1].contains("count"), "{}", plain.stderr);
    assert_eq!(rows[2], "  ℹ not checked: empty body (the frontmatter does not satisfy its schema)", "{}", plain.stderr);

    let json = compose("combined-required-json", "schema.md", document, &["--output", "json"]);
    assert_eq!(json.status, Some(1), "{}", json.stdout);
    assert_eq!(json.stderr, "");
    let codes = codes(&json.stdout);
    assert_eq!(codes.len(), 3, "{}", json.stdout);
    assert_eq!(codes[0], "transclude/missing-file", "{}", json.stdout);
    assert_eq!(codes[1], "parameters/missing", "{}", json.stdout);
    assert_eq!(codes[2], "dm.check.not_checked", "{}", json.stdout);
}

/// A condition that reads a command's output is not known until the document
/// runs, so the reference check leaves the inclusion it guards to
/// composition: the missing file it names is not reported ahead of the run,
/// which here stops at its unapproved command instead.
#[test]
fn a_deferred_condition_leaves_its_inclusion_to_composition() {
    let document = notes_with("$(echo false)").replace("./changes.md", "./missing.md");
    let run = compose("combined-notes-deferred", "notes.md", &document, &[]);
    assert_eq!(run.status, Some(1), "{}", run.stderr);
    assert!(run.stderr.contains("(shell/not-approved/non-interactive)"), "{}", run.stderr);
    assert!(!run.stderr.contains("transclude/missing-file"), "{}", run.stderr);
    assert!(!run.stderr.contains("missing.md"), "{}", run.stderr);
    assert!(!run.stderr.contains("Checked notes.md"), "{}", run.stderr);
}

/// The missing-transclusion recovery still lets the document compose; the
/// composed body is then empty, which `md` reports as a warning.
#[test]
fn the_missing_transclusion_recovery_still_composes() {
    let run = compose(
        "combined-notes-recovered",
        "notes.md",
        include_str!("../fixtures/findings/notes.md"),
        &["--allow", "missing-transclusions"],
    );
    assert_eq!(run.status, Some(0), "{}", run.stderr);
    assert_eq!(run.stdout, "\n");
    assert_eq!(run.stderr.matches("The body is empty").count(), 1, "{}", run.stderr);
    assert_eq!(common::shown_sites(&run.stderr, "notes.md", include_str!("../fixtures/findings/notes.md")), [(5, 1)], "{}", run.stderr);
    assert_eq!(run.stderr.matches(EMPTY_BODY_FIX).count(), 1, "{}", run.stderr);
    assert!(!run.stderr.contains("(transclude/missing-file)"), "{}", run.stderr);
    assert!(!run.stderr.contains("Checked"), "{}", run.stderr);
}

const EMPTY_BODY: &str = "---\ndraft: false\n---\n::block when=\"draft\"\nhidden\n::end-block\n";
const ENABLED_BLOCK: &str = "::block when=\"true\"\n{{ blank }}\n::end-block\n";
const INITIALIZE: &str = "initialize:\n  - info: initialized\n";
const EMPTY_BODY_FIX: &str = "Supply values that make a condition true, or add text outside the conditional blocks.";
const RENDERED_BODY_FIX: &str = "Add text to the body, `prologue:`, or `epilogue:`";

macro_rules! empty_body_cases {
    ($check:ident; $($name:ident($($arg:literal),+)),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                $check($($arg),+);
            }
        )+
    };
}

empty_body_cases!(
    successful_empty_body_warning;
    ordinary_human_output_locates_the_empty_body_and_shows_the_edit(false, false, false),
    lifecycle_human_output_locates_the_empty_body_and_shows_the_edit(true, false, false),
    lifecycle_human_output_keeps_the_warning_after_allowed_recovery(true, true, false),
    ordinary_visible_body_clears_the_warning(false, false, true),
    lifecycle_visible_body_clears_the_warning(true, false, true),
);

fn successful_empty_body_warning(lifecycle: bool, allow_missing: bool, visible: bool) {
    let mut document = EMPTY_BODY.to_string();
    if lifecycle {
        document.insert_str(4, INITIALIZE);
    }
    if allow_missing {
        document = document.replace("hidden", "::file ./missing.md");
    }
    if visible {
        document = document.replace("draft: false", "draft: true").replace("hidden", "Release notes.");
    }
    let args: &[&str] = if allow_missing { &["--allow", "missing-transclusions"] } else { &[] };
    let run = compose("human-empty-body", "notes.md", &document, args);
    let hint = EMPTY_BODY_FIX;
    assert_eq!(run.status, Some(0), "{}", run.stderr);
    if visible {
        assert_eq!(run.stdout.trim_end(), "Release notes.", "{}", run.stderr);
        assert!(!run.stderr.contains("The body is empty"), "{}", run.stderr);
        assert!(!run.stderr.contains(hint), "{}", run.stderr);
        assert_eq!(run.stderr.contains("initialized"), lifecycle, "{}", run.stderr);
    } else {
        assert_eq!(run.stdout, "\n", "{}", run.stderr);
        assert_eq!(run.stderr.matches("The body is empty").count(), 1, "{}", run.stderr);
        let site = if lifecycle { (6, 1) } else { (4, 1) };
        assert_eq!(common::shown_sites(&run.stderr, "notes.md", &document), [site], "{}", run.stderr);
        assert_eq!(run.stderr.matches(hint).count(), 1, "{}", run.stderr);
        assert!(!run.stderr.contains("(transclude/missing-file)"), "{}", run.stderr);
        assert!(!run.stderr.contains("Checked notes.md"), "{}", run.stderr);
        if lifecycle {
            let initialize = run.stderr.find("initialized").unwrap();
            let warning = run.stderr.find("The body is empty").unwrap();
            assert!(initialize < warning, "{}", run.stderr);
        }
    }
}

empty_body_cases!(
    mixed_empty_body_keeps_only_the_established_cause;
    ordinary_mixed_empty_body(false, false, false),
    ordinary_json_mixed_empty_body(false, false, true),
    lifecycle_mixed_empty_body(true, false, false),
    lifecycle_json_mixed_empty_body(true, false, true),
    prospective_mixed_empty_body(false, true, false),
    prospective_json_mixed_empty_body(false, true, true),
    lifecycle_prospective_mixed_empty_body(true, true, false),
    lifecycle_prospective_json_mixed_empty_body(true, true, true),
);

fn mixed_empty_body_keeps_only_the_established_cause(lifecycle: bool, broken: bool, json: bool) {
    let init = if lifecycle { INITIALIZE } else { "" };
    let hidden = if broken { "::file ./changes.md" } else { "Not rendered." };
    let document = format!(
        "---\ndraft: false\nblank: ''\n{init}---\n::block when=\"draft\"\n{hidden}\n::end-block\n{ENABLED_BLOCK}"
    );
    let args: &[&str] = if json { &["--output", "json"] } else { &[] };
    let run = compose("mixed-empty-body", "notes.md", &document, args);
    assert_eq!(run.status, Some(if broken { 1 } else { 0 }), "{}", run.stderr);
    let message = if broken { "The body would be empty" } else { "The body is empty" };
    let message = format!("{message}, so there is nothing to render or send.");
    if json {
        let report: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
        assert_eq!(report["outcome"], if broken { "failure" } else { "success" }, "{report}");
        let records = report["diagnostics"].as_array().unwrap();
        assert_eq!(records.len(), if broken { 2 } else { 1 }, "{records:#?}");
        let empty = records.iter().find(|row| row["code"] == "body/empty").unwrap();
        assert_eq!(empty["severity"], "warn", "{empty}");
        assert_eq!(empty["detail"]["reason"], "empty_rendered", "{empty}");
        assert!(empty["message"].as_str().unwrap().starts_with(&message), "{empty}");
        assert_eq!(empty["location"]["file"], "<WS>/cwd/notes.md", "{empty}");
        assert!(empty["location"]["line"].is_null() && empty["location"]["column"].is_null(), "{empty}");
        assert!(empty["message"].as_str().unwrap().contains(RENDERED_BODY_FIX), "{empty}");
        if broken {
            let reference = records.iter().find(|row| row["severity"] == "error").unwrap();
            assert_eq!(reference["detail"]["reference"], "./missing.md", "{reference}");
            assert_eq!(reference["location"]["file"], "<WS>/cwd/changes.md", "{reference}");
            assert_eq!(reference["location"]["line"], 1, "{reference}");
            assert_eq!(reference["trail"][0]["line"], if lifecycle { 8 } else { 6 }, "{reference}");
        }
    } else {
        assert!(run.stdout.trim().is_empty(), "{}", run.stdout);
        assert!(run.stderr.contains(&message), "{}", run.stderr);
        assert!(!run.stderr.contains("every block"), "{}", run.stderr);
        assert_eq!(run.stderr.matches("■ Warning: Empty Document Body (body/empty)").count(), 1, "{}", run.stderr);
        assert_eq!(run.stderr.matches(RENDERED_BODY_FIX).count(), 1, "{}", run.stderr);
        if broken {
            assert!(run.stderr.contains("./missing.md"), "{}", run.stderr);
        }
    }
}

empty_body_cases!(
    section_empty_body_offers_an_applicable_edit;
    ordinary_blank_prologue(false, "prologue", "success"),
    lifecycle_blank_epilogue(true, "epilogue", "success"),
    ordinary_denied_blank_epilogue(false, "epilogue", "denied"),
    lifecycle_denied_blank_prologue(true, "prologue", "denied"),
    ordinary_prospective_blank_prologue(false, "prologue", "prospective"),
    lifecycle_prospective_blank_epilogue(true, "epilogue", "prospective"),
);

fn section_empty_body_offers_an_applicable_edit(lifecycle: bool, key: &str, outcome: &str) {
    let fixture = CliProcessFixture::named("blank-section-body");
    fixture.write_file("cwd/section.md", "---\nblank: ''\n---\n{{ blank }}\n");
    fixture.write_file("cwd/changes.md", CHANGES);
    let init = if lifecycle { INITIALIZE } else { "" };
    let body = if outcome == "prospective" {
        "::block when=\"false\"\n::file ./changes.md\n::end-block\n"
    } else {
        ""
    };
    let source = format!("---\n{init}{key}: ./section.md\n---\n{body}");
    let path = fixture.write_file("cwd/notes.md", &source);
    let compose = |format: &[&str]| {
        let mut command = fixture.command_builder().plain_terminal(80, 40).build();
        command.arg("compose").args(format);
        if outcome == "denied" {
            command.args(["--deny", "body/empty"]);
        }
        observed(&fixture, &command.arg(&path).output().unwrap())
    };
    let expected_status = i32::from(outcome != "success");
    let lead = if outcome == "prospective" { "The body would be empty" } else { "The body is empty" };
    let message = format!("{lead}, so there is nothing to render or send.");
    let plain = compose(&[]);
    assert_eq!(plain.status, Some(expected_status), "{plain:?}");
    assert_eq!(plain.stdout, if outcome == "success" { "\n" } else { "" }, "{plain:?}");
    let stderr = common::unwrapped(&plain.stderr);
    assert_eq!(stderr.matches(&message).count(), 1, "{stderr}");
    assert_eq!(stderr.matches(RENDERED_BODY_FIX).count(), 1, "{stderr}");
    assert!(stderr.contains("notes.md"), "{stderr}");
    assert!(!stderr.contains("every block"), "{stderr}");
    if lifecycle {
        assert!(stderr.find("initialized").unwrap() < stderr.find(&message).unwrap(), "{stderr}");
    }

    let json = compose(&["--output", "json"]);
    assert_eq!(json.status, Some(expected_status), "{json:?}");
    assert!(json.stderr.is_empty(), "{json:?}");
    let report: serde_json::Value = serde_json::from_str(&json.stdout).unwrap();
    let records = report["diagnostics"].as_array().unwrap();
    assert_eq!(records.len(), 1 + usize::from(outcome == "prospective"), "{report:#}");
    let warning = records.iter().find(|row| row["code"] == "body/empty").unwrap();
    assert_eq!(warning["detail"]["reason"], "empty_rendered", "{warning}");
    assert!(warning["message"].as_str().unwrap().starts_with(&message), "{warning}");
    assert!(warning["message"].as_str().unwrap().contains(RENDERED_BODY_FIX), "{warning}");
    assert_eq!(warning["severity"], "warn", "{warning}");
    assert_eq!(warning["location"]["file"], "<WS>/cwd/notes.md", "{warning}");
    assert!(warning["location"]["line"].is_null() && warning["location"]["column"].is_null(), "{warning}");
    if outcome == "prospective" {
        let reference = records.iter().find(|row| row["code"] == "transclude/missing-file").unwrap();
        assert_eq!(reference["detail"]["reference"], "./missing.md", "{reference}");
    }
    if outcome == "success" {
        assert_eq!(report["document"], "", "{report:#}");
        fixture.write_file("cwd/notes.md", &format!("---\n{init}---\n"));
        let absent = compose(&["--output", "json"]);
        let report: serde_json::Value = serde_json::from_str(&absent.stdout).unwrap();
        let [warning] = report["diagnostics"].as_array().unwrap().as_slice() else { panic!("{report:#}") };
        assert_eq!(warning["detail"]["reason"], "authored_empty", "{warning}");
        assert!(warning["message"].as_str().unwrap().contains("Nothing is written after the frontmatter"), "{warning}");
    } else {
        assert!(report["document"].is_null(), "{report:#}");
    }
}

#[test]
fn the_first_excluded_block_uses_its_authored_column() {
    let document = EMPTY_BODY.replace("::block", "  ::block");
    let run = compose("indented-empty-body", "indented.md", &document, &["--output", "json"]);
    assert_eq!(run.status, Some(0), "{}", run.stderr);
    let report: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    let [warning] = report["diagnostics"].as_array().unwrap().as_slice() else { panic!("{report}") };
    assert_eq!(warning["location"]["line"], 4, "{warning}");
    assert_eq!(warning["location"]["column"], 3, "{warning}");
    assert!(warning["message"].as_str().unwrap().contains("Every block was left out"), "{warning}");
}

empty_body_cases!(
    prospective_emptiness_distinguishes_false_and_unread_inclusions;
    a_false_inclusion_can_prove_prospective_emptiness("./present.md", "false", true),
    a_visible_inclusion_rules_out_prospective_emptiness("./present.md", "true", false),
    an_unread_inclusion_leaves_prospective_emptiness_unproven("./also-missing.md", "true", false),
);

fn prospective_emptiness_distinguishes_false_and_unread_inclusions(target: &str, gate: &str, empty: bool) {
    let fixture = CliProcessFixture::named("prospective-inclusion-gate");
    fixture.write_file("cwd/present.md", "Visible text.\n");
    fixture.write_file("cwd/changes.md", CHANGES);
    let path = fixture.write_file("cwd/notes.md", &format!(
        "---\ndraft: false\n---\n::block when=\"draft\"\n::file ./changes.md\n::end-block\n\n::file {target} when=\"{gate}\"\n"
    ));
    let output = fixture.command_builder().plain_terminal(80, 40).build()
        .args(["compose", "--output", "json"]).arg(path).output().unwrap();
    let run = observed(&fixture, &output);
    assert_eq!(run.status, Some(1), "{}", run.stdout);
    let report: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    let records = report["diagnostics"].as_array().unwrap();
    let expected_reference = if target == "./also-missing.md" { target } else { "./missing.md" };
    let missing = records.iter().find(|row| row["detail"]["reference"] == expected_reference)
        .unwrap_or_else(|| panic!("{records:#?}"));
    assert_eq!(missing["severity"], "error", "{missing}");
    let warning = records.iter().find(|row| row["code"] == "body/empty");
    if empty {
        let warning = warning.unwrap();
        assert_eq!(warning["detail"]["reason"], "empty_rendered", "{warning}");
        assert_eq!(warning["detail"]["certain"], false, "{warning}");
        assert!(warning["location"]["line"].is_null(), "{warning}");
    } else {
        assert!(warning.is_none(), "{records:#?}");
    }
}

empty_body_cases!(
    prospective_section_emptiness;
    a_deferred_prologue_leaves_emptiness_unchecked("prologue", true),
    a_deferred_epilogue_leaves_emptiness_unchecked("epilogue", true),
    a_visible_prologue_proves_the_body_nonempty("prologue", false),
    a_visible_epilogue_proves_the_body_nonempty("epilogue", false),
);

fn prospective_section_emptiness(key: &str, deferred: bool) {
    let fixture = CliProcessFixture::named("prospective-section");
    fixture.write_file("cwd/section.md", "Visible text.\n");
    fixture.write_file("cwd/changes.md", CHANGES);
    let command = "$(printf %s ./section.md)";
    let target = if deferred { format!("'{command}'") } else { "./section.md".to_string() };
    let path = fixture.write_file("cwd/notes.md", &format!(
        "---\ndraft: false\n{key}: {target}\n---\n::block when=\"draft\"\n::file ./changes.md\n::end-block\n"
    ));
    let output = fixture.command_builder().plain_terminal(80, 40).build()
        .args(["compose", "--output", "json"]).arg(path).output().unwrap();
    let run = observed(&fixture, &output);
    assert_eq!(run.status, Some(1), "{}", run.stdout);
    let report: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    let records = report["diagnostics"].as_array().unwrap();
    let references: Vec<_> = records.iter().filter(|row| row["code"] == "transclude/missing-file").collect();
    assert_eq!(references.len(), 1, "{records:#?}");
    assert_eq!(references[0]["detail"]["reference"], "./missing.md", "{records:#?}");
    assert!(!records.iter().any(|row| row["code"] == "body/empty"), "{records:#?}");
    assert_eq!(records.iter().any(|row| {
        row["code"] == "dm.check.not_checked"
            && row["message"].as_str().is_some_and(|message| message.contains("empty body"))
    }), deferred, "{records:#?}");
}

empty_body_cases!(
    empty_body_json_keeps_the_finding;
    ordinary_empty_body_json_keeps_the_finding(false, false),
    lifecycle_empty_body_json_keeps_the_finding(true, false),
    ordinary_denied_empty_body_json_keeps_the_finding(false, true),
    lifecycle_denied_empty_body_json_keeps_the_finding(true, true),
);

fn empty_body_json_keeps_the_finding(lifecycle: bool, denied: bool) {
    let mut document = EMPTY_BODY.to_string();
    if lifecycle {
        document.insert_str(4, INITIALIZE);
    }
    let mut args = vec!["--output", "json"];
    if denied {
        args.extend(["--deny", "body/empty"]);
    }
    let run = compose("combined-empty-json", "empty.md", &document, &args);
    assert_eq!(run.status, Some(if denied { 1 } else { 0 }), "{}", run.stdout);
    let report: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    assert_eq!(report["outcome"], if denied { "failure" } else { "success" }, "{report:#}");
    if denied {
        assert!(report["document"].is_null(), "{report:#}");
    } else {
        assert_eq!(report["document"], "", "{report:#}");
    }
    let lifecycle_output = report["lifecycle_output"].as_array().unwrap();
    assert_eq!(lifecycle_output.len(), usize::from(lifecycle), "{report:#}");
    if lifecycle {
        assert_eq!(lifecycle_output[0]["text"], "initialized", "{report:#}");
    }
    let [record] = report["diagnostics"].as_array().unwrap().as_slice() else { panic!("{report:#}") };
    assert_eq!(record["code"], "body/empty", "{record:#}");
    assert_eq!(record["severity"], "warn", "{record:#}");
    assert_eq!(record["location"]["file"], "<WS>/cwd/empty.md", "{record:#}");
    assert_eq!(record["location"]["line"], if lifecycle { 6 } else { 4 }, "{record:#}");
    assert_eq!(record["location"]["column"], 1, "{record:#}");
    assert!(record["message"].as_str().unwrap().contains(EMPTY_BODY_FIX), "{record:#}");
    assert_eq!(run.stderr, "");
}

empty_body_cases!(
    empty_body_denial_keeps_the_finding;
    ordinary_empty_body_denial_keeps_the_finding(false, false),
    lifecycle_empty_body_denial_keeps_the_finding(true, false),
    ordinary_visible_body_succeeds_under_empty_body_denial(false, true),
    lifecycle_visible_body_succeeds_under_empty_body_denial(true, true),
);

fn empty_body_denial_keeps_the_finding(lifecycle: bool, visible: bool) {
    let mut document = EMPTY_BODY.to_string();
    if lifecycle {
        document.insert_str(4, INITIALIZE);
    }
    if visible {
        document = document.replace("draft: false", "draft: true");
    }
    let run = compose("combined-empty-denied", "empty.md", &document, &["--deny", "body/empty"]);
    if visible {
        assert_eq!(run.status, Some(0), "{}", run.stderr);
        assert_eq!(run.stdout.trim_end(), "hidden", "{}", run.stderr);
        assert!(!run.stderr.contains("The body is empty"), "{}", run.stderr);
        assert_eq!(run.stderr.contains("initialized"), lifecycle, "{}", run.stderr);
        return;
    }
    assert_eq!(run.status, Some(1), "{}", run.stderr);
    assert_eq!(run.stdout, "");
    let stderr = common::unwrapped(&run.stderr);
    assert_eq!(stderr.matches("The body is empty").count(), 1, "{stderr}");
    // The denied warning keeps its grade; the status says the run failed.
    assert_eq!(stderr.matches("■ Warning: Empty Document Body (body/empty)").count(), 1, "{stderr}");
    assert!(!stderr.contains("■ Error"), "{stderr}");
    let line = if lifecycle { 6 } else { 4 };
    assert_eq!(common::shown_sites(&run.stderr, "empty.md", &document), [(line, 1)], "{stderr}");
    assert_eq!(stderr.matches(EMPTY_BODY_FIX).count(), 1, "{stderr}");
    if lifecycle {
        assert!(stderr.find("initialized").unwrap() < stderr.find("■ Warning").unwrap(), "{stderr}");
    }
}

/// A call the check proves wrong stops the reference check itself; the
/// check is repeated without it, so both findings are reported, and the
/// checks the refusal stops are reported not run.
#[test]
fn a_call_refusal_beside_a_broken_reference_reports_both() {
    let document = "---\ntitle: x\n---\n{{ upper(1, 2, 3) }}\n\n::file ./missing.md\n";
    let run = compose("combined-call", "call.md", document, &[]);
    assert_eq!(run.status, Some(1), "{}", run.stderr);
    assert_eq!(
        rows(&run.stderr),
        [
            "  ■ Error: Missing File for Transclusion: ./missing.md (transclude/missing-file) No file exists at `./missing.md`, which `::file` names. Create the file, or correct the reference.",
            "  ■ Error: Too Many Function Arguments: upper (expression/arguments/too-many) `upper` was called with 3 arguments, more than any of its signatures takes. Remove the extra arguments.",
            "  ℹ not checked: schema, empty body (a call the check proves wrong stops the document first)",
        ],
        "{}",
        run.stderr
    );
    // The binder's facts: the signature and the bound it proves.
    assert!(run.stderr.contains("- `upper(x: string | null): string | null`"), "{}", run.stderr);
    assert!(run.stderr.contains("The most arguments any signature takes is 1."), "{}", run.stderr);
    assert!(run.stderr.ends_with("Checked call.md: 2 errors, 0 warnings, 2 checks not run\n"), "{}", run.stderr);
}

#[test]
fn a_schema_problem_beside_a_broken_reference_reports_both() {
    let document = "---\n$schema:\n  count: number(required)\ncount: \"abc\"\n---\nhello\n::file ./missing.md\n";
    let run = compose("combined-schema", "schema.md", document, &["--output", "json"]);
    assert_eq!(run.status, Some(1), "{}", run.stdout);
    let report: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    let codes: Vec<&str> =
        report["diagnostics"].as_array().unwrap().iter().map(|record| record["code"].as_str().unwrap()).collect();
    assert_eq!(
        codes,
        ["transclude/missing-file", "parameters/invalid-type", "dm.check.not_checked"],
        "{report:#}"
    );
}

/// The combined report grades a schema problem as `md compose` itself does:
/// it never drops a value, so an optional property's invalid value is an
/// error there, as a required one's is, and the same document with its
/// reference repaired is refused by the real run. One test per row.
macro_rules! schema_severity_parity {
    ($($name:ident: $schema:literal, $code:literal;)*) => {$(
        #[test]
        fn $name() {
            let frontmatter = concat!("---\n$schema:\n  topic: ", $schema, "\ntopic: missing\n---\nhello {{ topic }}\n");
            let broken = format!("{frontmatter}::file ./missing.md\n");
            let run = compose(concat!("combined-", stringify!($name)), "schema.md", &broken, &["--output", "json"]);
            assert_eq!(run.status, Some(1), "{}", run.stdout);
            let report: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
            let rows: Vec<(&str, &str)> = report["diagnostics"]
                .as_array()
                .unwrap()
                .iter()
                .map(|record| (record["code"].as_str().unwrap(), record["severity"].as_str().unwrap()))
                .collect();
            assert!(rows.contains(&($code, "error")), "{report:#}");
            let real = compose(concat!("real-", stringify!($name)), "schema.md", frontmatter, &[]);
            assert_eq!(real.status, Some(1), "{}", real.stderr);
            assert!(real.stderr.lines().any(|line| line.trim_start().starts_with("■ Error: ") && line.contains(concat!("(", $code, ")"))), "{}", real.stderr);
        }
    )*};
}

schema_severity_parity! {
    an_invalid_optional_value_is_an_error_as_md_compose_refuses_it: "enum(a)", "parameters/invalid-value";
    an_invalid_required_value_is_an_error_as_md_compose_refuses_it: "enum(a; required)", "parameters/invalid-value";
}

/// Standard input has no reference check, so nothing changes for it.
#[test]
fn standard_input_is_unchanged() {
    let fixture = CliProcessFixture::named("combined-stdin");
    let output = fixture
        .command_builder()
        .plain_terminal(80, 40)
        .build()
        .arg("compose")
        .write_stdin(include_str!("../fixtures/findings/notes.md"))
        .output()
        .unwrap();
    let run = observed(&fixture, &output);
    assert_eq!(run.status, Some(1), "{}", run.stderr);
    assert!(run.stderr.lines().any(|line| line.trim_start().starts_with("■ Error: ") && line.contains("(transclude/not-ready)")), "{}", run.stderr);
    assert!(!run.stderr.contains("Checked"), "{}", run.stderr);
}

/// A lifecycle run checks references after `initialize`, and reports the
/// combined findings there, before its `failed` stack runs.
#[test]
fn the_lifecycle_route_reports_the_combined_findings_after_initialize() {
    let document = notes_with("false").replace(
        "draft: false\n",
        "draft: false\ninitialize:\n  - info: \"event:initialize\"\nfailed:\n  - info: \"event:failed\"\n",
    );
    let run = compose("combined-lifecycle", "notes.md", &document, &[]);
    assert_eq!(run.status, Some(1), "{}", run.stderr);
    let initialize = run.stderr.find("event:initialize").expect("initialize ran");
    let report = run.stderr.find("Checked notes.md: 1 error, 1 warning").expect("the combined report");
    let failed = run.stderr.find("event:failed").expect("failed ran");
    assert!(initialize < report && report < failed, "{}", run.stderr);
    assert!(run.stderr.contains("■ Warning: Empty Document Body (body/empty)\n  ┃\n  ┃ The body would be empty"), "{}", run.stderr);
    assert_eq!(common::shown_sites(&run.stderr, "notes.md", &document), [(9, 1)], "{}", run.stderr);
    assert_eq!(run.stderr.matches(EMPTY_BODY_FIX).count(), 1, "{}", run.stderr);
}

/// `initialize` can create the file the body includes: the check that runs
/// after it finds the reference resolved.
#[test]
fn initialize_can_create_an_included_file() {
    let document = "---\ninitialize:\n  - ensure_file: [\"included.md\", \"from initialize\"]\n---\n::file ./included.md\n";
    let run = compose("combined-lifecycle-creates", "doc.md", document, &[]);
    assert_eq!(run.status, Some(0), "{}", run.stderr);
    assert!(run.stdout.contains("from initialize"), "{}", run.stdout);
}

/// A hyperlink warning, a missing inclusion in a block a false condition
/// leaves out, and a failing expression: the condition-blind walk stops at
/// the inclusion the reference check left out with its block.
const EXCLUDED_AND_WARNED: &str =
    "---\ntitle: x\n---\nIntro [x]().\n\n::block when=\"false\"\n::file ./changes.md\n::end-block\n\n{{ 3 / 0 }}\n";

/// The rows of the report a reference stop prints with the hyperlink
/// warning, the missing inclusion, and the unchecked body.
const WARNED_ROWS: [&str; 3] =
    ["  ■ Warning: Empty Link: [x]() (link/empty) The hyperlink names no target. Write the file, heading, or URL it should open, or remove the link.", "  ■ Error: Missing File for Transclusion: ./missing.md (transclude/missing-file) No file exists at `./missing.md`, which `::file` names. Create the file, or correct the reference.", "  ℹ not checked: empty body (the document did not compose: Invalid Argument Value: division (expression/arguments/invalid-value))"];

/// The walk's inclusion stop keeps the reference check's warnings, as a
/// refused check's report keeps them; a data output holds each once.
#[test]
fn an_inclusion_stop_keeps_the_reference_warnings() {
    let plain = compose("combined-excluded-warned-plain", "doc.md", EXCLUDED_AND_WARNED, &[]);
    assert_eq!(plain.status, Some(1), "{}", plain.stderr);
    assert_eq!(rows(&plain.stderr), WARNED_ROWS, "{}", plain.stderr);
    assert!(plain.stderr.ends_with("Checked doc.md: 1 error, 1 warning, 1 check not run\n"), "{}", plain.stderr);

    let json = compose("combined-excluded-warned-json", "doc.md", EXCLUDED_AND_WARNED, &["--output", "json"]);
    assert_eq!(json.status, Some(1), "{}", json.stdout);
    assert_eq!(
        codes(&json.stdout),
        ["link/empty", "transclude/missing-file", "dm.check.not_checked"],
        "{}",
        json.stdout
    );
}

/// The lifecycle route's inclusion stop keeps them too.
#[test]
fn the_lifecycle_routes_inclusion_stop_keeps_the_reference_warnings() {
    let document = EXCLUDED_AND_WARNED.replace("title: x\n", "title: x\ninitialize:\n  - info: \"event:initialize\"\n");
    let plain = compose("combined-excluded-warned-lifecycle-plain", "doc.md", &document, &[]);
    assert_eq!(plain.status, Some(1), "{}", plain.stderr);
    assert_eq!(rows(&plain.stderr), WARNED_ROWS, "{}", plain.stderr);

    let json = compose("combined-excluded-warned-lifecycle-json", "doc.md", &document, &["--output", "json"]);
    assert_eq!(json.status, Some(1), "{}", json.stdout);
    assert_eq!(
        codes(&json.stdout),
        ["link/empty", "transclude/missing-file", "dm.check.not_checked"],
        "{}",
        json.stdout
    );
}

/// The control: the same inclusion outside the block is a refused reference
/// check, whose report already kept the warning.
#[test]
fn a_refused_check_keeps_the_reference_warnings() {
    let document = EXCLUDED_AND_WARNED.replace("::block when=\"false\"\n", "").replace("::end-block\n", "");
    let plain = compose("combined-refused-warned-plain", "doc.md", &document, &[]);
    assert_eq!(plain.status, Some(1), "{}", plain.stderr);
    assert_eq!(rows(&plain.stderr), WARNED_ROWS, "{}", plain.stderr);
}

empty_body_cases!(
    pending_section_target_reports;
    pending_section_ordinary_refuses_before_approval(false, false, "prologue"),
    pending_section_lifecycle_refuses_before_approval(true, false, "epilogue"),
    pending_section_shell_listing_refuses_before_approval(false, true, "epilogue"),
);

fn pending_section_target_reports(lifecycle: bool, shell: bool, key: &str) {
    let fixture = CliProcessFixture::named("pending-section-target");
    fixture.write_file("cwd/section.md", "Section text.\n");
    let init = if lifecycle { INITIALIZE } else { "" };
    let path = fixture.write_file("cwd/notes.md", &format!(
        "---\n{init}{key}: '$(echo ./section.md)'\n---\nVisible.\n"
    ));
    let mut command = fixture.command_builder().plain_terminal(80, 40).build();
    command.arg("compose");
    if shell {
        command.arg("--shell");
    }
    let output = command.arg(path).output().unwrap();
    let run = observed(&fixture, &output);
    assert_eq!(run.status, Some(1), "{run:?}");
    assert_eq!(run.stderr.matches("static file reference").count(), 1, "{run:?}");
    assert!(run.stderr.contains("before approval"), "{run:?}");
    assert!(!run.stderr.contains("File not found"), "{run:?}");
    assert!(!run.stdout.contains("Visible."), "{run:?}");
    if lifecycle {
        assert!(run.stderr.contains("initialized"), "{run:?}");
    }
}

#[test]
fn pending_section_does_not_change_standalone_reference_validation() {
    let fixture = CliProcessFixture::named("standalone-pending-section");
    let path = fixture.write_file("cwd/notes.md", "---\nprologue: '$(echo ./section.md)'\n---\nVisible.\n");
    let output = fixture.command_builder().plain_terminal(80, 40).build()
        .args(["validate", "refs", "--output", "json"]).arg(path).output().unwrap();
    let run = observed(&fixture, &output);
    assert_eq!(run.status, Some(1), "{run:?}");
    let report: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    assert_eq!(report["valid"], false, "{report:#?}");
    assert_eq!(report["issues"][0]["reference"], "$(echo ./section.md)", "{report:#?}");
    assert_eq!(report["diagnostics"][0]["code"], "transclude/missing-file", "{report:#?}");
    assert!(report.get("document").is_none(), "{report:#?}");
}

empty_body_cases!(
    pending_section_body_target_controls;
    pending_section_body_quoted_file_uses_approval_dependency("file", false),
    pending_section_body_quoted_code_uses_approval_dependency("code", true),
);

fn pending_section_body_target_controls(directive: &str, lifecycle: bool) {
    let fixture = CliProcessFixture::named("pending-body-target");
    let init = if lifecycle { INITIALIZE } else { "" };
    let path = fixture.write_file("cwd/notes.md", &format!(
        "---\n{init}path: '$(echo ./section.md)'\n---\nVisible.\n\n::{directive} \"{{{{ path }}}}\"\n"
    ));
    let output = fixture.command_builder().plain_terminal(80, 40).build()
        .args(["compose", "--output", "json"]).arg(path).output().unwrap();
    let run = observed(&fixture, &output);
    assert_eq!(run.status, Some(1), "{run:?}");
    let report: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    let errors: Vec<_> = report["diagnostics"].as_array().unwrap()
        .iter().filter(|row| row["severity"] == "error").collect();
    let [error] = errors.as_slice() else { panic!("{report:#?}") };
    assert_eq!(error["code"], "shell/malformed", "{report:#?}");
    assert_eq!((error["detail"]["reason"].as_str(), error["detail"]["name"].as_str()), (Some("dynamic_command_shape"), Some("path")), "{report:#?}");
    assert!(error["message"].as_str().unwrap().contains("depends on the frontmatter key `path`"), "{report:#?}");
}

const MISSING_INCLUSION: &str = "transclude/missing-file";
const REPEATED_MAP: &str = "items: [clip, clip-long, clip]\n$schema:\n  items: string[]\n";
const MAP_BODY: &str = "::map items \"i => i\"\n::file ./{{ i }}.md\n::end-map\n";

fn compose_fixture(fixture: &CliProcessFixture, text: &str, args: &[&str]) -> Run {
    let path = fixture.write_file("cwd/doc.md", text);
    let output = fixture.command_builder().plain_terminal(80, 40).build()
        .arg("compose").args(args).arg(path).output().unwrap();
    observed(fixture, &output)
}

fn included_misses(report: &serde_json::Value) -> Vec<&serde_json::Value> {
    report["diagnostics"].as_array().unwrap().iter()
        .filter(|row| row["code"] == MISSING_INCLUSION).collect()
}

empty_body_cases!(
    recovered_target_reports_once;
    ordinary_recovered_file(false, "", "::file ./part.md", "./part.md"),
    ordinary_recovered_code(false, "", "::code ./part.rs", "./part.rs"),
    ordinary_recovered_prologue(false, "prologue: ./part.md\n", "", "./part.md"),
    ordinary_recovered_epilogue(false, "epilogue: ./part.md\n", "", "./part.md"),
    lifecycle_recovered_file(true, "", "::file ./part.md", "./part.md"),
    lifecycle_recovered_code(true, "", "::code ./part.rs", "./part.rs"),
    lifecycle_recovered_prologue(true, "prologue: ./part.md\n", "", "./part.md"),
    lifecycle_recovered_epilogue(true, "epilogue: ./part.md\n", "", "./part.md"),
);

fn recovered_target_reports_once(lifecycle: bool, fields: &str, directive: &str, target: &str) {
    let fixture = CliProcessFixture::named("recovered-target-once");
    let init = if lifecycle { INITIALIZE } else { "" };
    let document = format!("---\n{init}{fields}---\nVisible text.\n\n{directive}\n");
    let allowance = ["--allow", "missing-transclusions"];
    let plain = compose_fixture(&fixture, &document, &allowance);
    assert_eq!(plain.status, Some(0), "{plain:?}");
    assert!(plain.stdout.contains("Visible text."), "{plain:?}");
    assert_eq!(plain.stderr.lines().filter(|line| line.trim_start().starts_with("■ Error: ") && line.contains("(transclude/missing-file)")).count(), 1, "the target is reported once: {plain:?}");
    assert!(plain.stderr.contains(target), "{plain:?}");
    assert!(plain.stderr.contains("Create the file, or correct the reference."), "{plain:?}");
    assert!(plain.stderr.contains("1 broken"), "{plain:?}");
    if lifecycle {
        assert!(plain.stderr.find("initialized").unwrap() < plain.stderr.find(target).unwrap(), "{plain:?}");
    }
    let data_args = [allowance[0], allowance[1], "--output", "json"];
    let json = compose_fixture(&fixture, &document, &data_args);
    assert_eq!(json.status, Some(0), "{json:?}");
    let report: serde_json::Value = serde_json::from_str(&json.stdout).unwrap();
    let rows = included_misses(&report);
    let [row] = rows.as_slice() else { panic!("{report:#?}") };
    assert_eq!(row["detail"]["reference"], target);
    assert_eq!(row["severity"], "error");
    assert_eq!(row["detail"]["failure"], "no-match");
    assert_eq!(row["location"]["file"], "<WS>/cwd/doc.md");
    let line = if fields.is_empty() { 5 } else { 2 } + usize::from(lifecycle) * 2;
    assert_eq!(row["location"]["line"], line, "{row}");
    let column = if fields.is_empty() { 1 } else { fields.find("./").unwrap() + 1 };
    assert_eq!(row["location"]["column"], column, "{row}");
    assert!(row["message"].as_str().is_some_and(|message| message.contains(target) && message.contains("Create the file")), "{row}");
    assert_eq!(report["summary"]["broken"], 1);
    assert!(report["document"].as_str().unwrap().contains("Visible text."));

    fixture.write_file(format!("cwd/{}", &target[2..]), "Present.\n");
    let fixed = compose_fixture(&fixture, &document, &data_args);
    assert_eq!(fixed.status, Some(0), "{fixed:?}");
    let fixed: serde_json::Value = serde_json::from_str(&fixed.stdout).unwrap();
    assert!(included_misses(&fixed).is_empty(), "{fixed}");
    assert_eq!(fixed["summary"]["broken"], 0, "{fixed}");
    assert!(fixed["document"].as_str().unwrap().contains("Present."), "{fixed}");
}

empty_body_cases!(
    recovered_references_survive_a_later_stop;
    ordinary_recovered_before_empty_denial(false, "empty"),
    lifecycle_recovered_before_empty_denial(true, "empty"),
    ordinary_recovered_before_child_warning_denial(false, "child"),
    lifecycle_recovered_before_child_warning_denial(true, "child"),
    ordinary_recovered_before_approval_refusal(false, "approval"),
    lifecycle_recovered_before_approval_refusal(true, "approval"),
);

fn recovered_references_survive_a_later_stop(lifecycle: bool, stop: &str) {
    let fixture = CliProcessFixture::named("recovered-before-stop");
    fixture.write_file("cwd/child.md", "{{ 1 / 0 }}\n");
    let init = if lifecycle { INITIALIZE } else { "" };
    let (fields, body, code, reason, deny) = match stop {
        "empty" => ("", "::file ./gone.md\n", "body/empty", "The body is empty", true),
        "child" => ("", "Visible.\n\n::file ./gone.md\n\n::file ./child.md\n", "expression/arguments/invalid-value", "divides by zero", true),
        "approval" => ("prologue: '$(echo ./section.md)'\n", "Visible.\n\n::file ./gone.md\n", "transclude/not-ready", "before approval", false),
        _ => unreachable!(),
    };
    let document = format!("---\n{init}{fields}---\n{body}");
    let mut args = vec!["--allow", "missing-transclusions"];
    if deny {
        args.extend(["--deny", code]);
    }
    let plain = compose_fixture(&fixture, &document, &args);
    assert_eq!(plain.status, Some(1), "{plain:?}");
    assert!(plain.stdout.is_empty(), "{plain:?}");
    assert_eq!(plain.stderr.matches(&format!("({MISSING_INCLUSION})")).count(), 1, "the miss is reported once: {plain:?}");
    assert!(plain.stderr.contains(reason), "{plain:?}");

    args.extend(["--output", "json"]);
    let json = compose_fixture(&fixture, &document, &args);
    assert_eq!(json.status, Some(1), "{json:?}");
    let report: serde_json::Value = serde_json::from_str(&json.stdout).unwrap();
    assert!(report["document"].is_null(), "{report}");
    let row = included_misses(&report);
    let [row] = row.as_slice() else { panic!("{report:#?}") };
    assert_eq!(row["detail"]["reference"], "./gone.md");
    assert_eq!(row["severity"], "error");
    assert_eq!(report["diagnostics"].as_array().unwrap().iter().filter(|row| row["code"] == code).count(), 1, "{report}");
}

empty_body_cases!(
    repeated_recoveries_keep_their_occurrences;
    ordinary_repeated_included_children(false, "children"),
    lifecycle_repeated_included_children(true, "children"),
    repeated_same_line_child_sections(false, "sections"),
    repeated_same_line_section_targets(false, "targets"),
    independent_root_targets(false, "root"),
    repeated_recoveries_in_one_collection(false, "map"),
);

fn repeated_recoveries_keep_their_occurrences(lifecycle: bool, shape: &str) {
    let fixture = CliProcessFixture::named("recovered-occurrences");
    fixture.write_file("cwd/child.md", "Included.\n\n::file ./clip.md\n");
    let init = if lifecycle { INITIALIZE } else { "" };
    let (fields, body, targets, trails): (&str, &str, &[&str], &[usize]) = match shape {
        "children" => ("", "::file ./child.md\n\n::file ./child.md\n", &["./clip.md", "./clip.md"], &[5, 7]),
        "sections" => ("prologue: [./child.md, ./child.md]\n", "", &["./clip.md", "./clip.md"], &[2, 2]),
        "targets" => ("prologue: [./clip.md, ./clip.md]\n", "", &["./clip.md", "./clip.md"], &[]),
        "root" => ("", "::file ./clip.md\n\n::file ./clip-long.md\n", &["./clip.md", "./clip-long.md"], &[]),
        "map" => (REPEATED_MAP, MAP_BODY, &["./clip.md", "./clip-long.md", "./clip.md"], &[]),
        _ => unreachable!(),
    };
    let document = format!("---\n{init}{fields}---\nVisible.\n\n{body}");
    let args = ["--allow", "missing-transclusions", "--output", "json"];
    let json = compose_fixture(&fixture, &document, &args);
    assert_eq!(json.status, Some(0), "{json:?}");
    let report: serde_json::Value = serde_json::from_str(&json.stdout).unwrap();
    let misses = included_misses(&report);
    let names: Vec<_> = misses.iter().map(|row| row["detail"]["reference"].as_str().unwrap()).collect();
    assert_eq!(names, targets, "{report}");
    assert!(misses.iter().all(|row| row["severity"] == "error" && row["message"].as_str().is_some_and(|message| message.contains("Create the file"))), "{report}");
    assert_eq!(report["summary"]["broken"], targets.len(), "{report}");
    if trails.is_empty() {
        assert!(misses.iter().all(|row| row["location"]["file"] == "<WS>/cwd/doc.md" && row["trail"] == serde_json::json!([])), "{report}");
    } else {
        for (miss, line) in misses.iter().zip(trails) {
            assert_eq!(miss["location"]["file"], "<WS>/cwd/child.md", "{miss}");
            assert_eq!(miss["location"]["line"], 3, "{miss}");
            assert_eq!(miss["trail"][0]["line"], line + usize::from(lifecycle) * 2, "{miss}");
        }
    }
    if shape == "targets" {
        assert_eq!(misses[0]["location"]["column"], 12, "{report}");
        assert_eq!(misses[1]["location"]["column"], 23, "{report}");
    }
    fixture.write_file("cwd/clip.md", "Clipped.\n");
    let fixed = compose_fixture(&fixture, &document, &args);
    assert_eq!(fixed.status, Some(0), "{fixed:?}");
    let fixed: serde_json::Value = serde_json::from_str(&fixed.stdout).unwrap();
    let remaining: Vec<_> = included_misses(&fixed).into_iter().map(|row| row["detail"]["reference"].as_str().unwrap()).collect();
    assert_eq!(remaining, if matches!(shape, "root" | "map") { vec!["./clip-long.md"] } else { vec![] }, "{fixed}");
    if matches!(shape, "root" | "map") {
        fixture.write_file("cwd/clip-long.md", "Long clip.\n");
        let all_present = compose_fixture(&fixture, &document, &args);
        assert_eq!(all_present.status, Some(0), "{all_present:?}");
        let all_present: serde_json::Value = serde_json::from_str(&all_present.stdout).unwrap();
        assert!(included_misses(&all_present).is_empty(), "{all_present}");
    }
}

#[test]
fn a_compose_only_child_failure_survives_a_matched_recovery() {
    let fixture = CliProcessFixture::named("recovered-and-unmatched");
    fixture.write_file("cwd/child.md", "{{ 1 / 0 }}\n");
    let doc = "Visible.\n\n::file ./gone.md\n\n::file ./child.md\n";
    let json = compose_fixture(&fixture, doc, &["--allow", "missing-transclusions", "--output", "json"]);
    assert_eq!(json.status, Some(0), "{json:?}");
    let report: serde_json::Value = serde_json::from_str(&json.stdout).unwrap();
    assert_eq!(included_misses(&report).len(), 1, "{report}");
    let child: Vec<_> = report["diagnostics"].as_array().unwrap().iter()
        .filter(|row| row["code"] == "expression/arguments/invalid-value").collect();
    let [child] = child.as_slice() else { panic!("{report}") };
    assert_eq!(child["severity"], "warn");
    assert_eq!(child["location"]["line"], 5);
}

empty_body_cases!(
    combined_stop_preserves_reference_occurrences;
    combined_stop_preserves_map_targets(false),
    combined_stop_preserves_same_line_children(true),
);

fn combined_stop_preserves_reference_occurrences(children: bool) {
    let fixture = CliProcessFixture::named("combined-repeated-references");
    fixture.write_file("cwd/child.md", "::file ./clip.md\n");
    let (fields, body, targets): (_, _, &[_]) = if children {
        ("prologue: [./child.md, ./child.md]\n", "", &["./clip.md", "./clip.md"])
    } else {
        (REPEATED_MAP, MAP_BODY, &["./clip.md", "./clip-long.md", "./clip.md"])
    };
    let doc = format!("---\n{fields}---\n{{{{ 1 / 0 }}}}\n\n{body}");
    let plain = compose_fixture(&fixture, &doc, &[]);
    assert_eq!(plain.status, Some(1), "{plain:?}");
    assert!(plain.stdout.is_empty(), "{plain:?}");
    assert_eq!(plain.stderr.matches("┃ No file exists at ").count(), targets.len(), "{plain:?}");
    let json = compose_fixture(&fixture, &doc, &["--output", "json"]);
    assert_eq!(json.status, Some(1), "{json:?}");
    let report: serde_json::Value = serde_json::from_str(&json.stdout).unwrap();
    let names: Vec<_> = included_misses(&report).into_iter().map(|row| row["detail"]["reference"].as_str().unwrap()).collect();
    assert_eq!(names, targets, "{report}");
    assert_eq!(report["summary"]["broken"], targets.len(), "{report}");
    assert!(report["diagnostics"].as_array().unwrap().iter().any(|row| row["code"] == "dm.check.not_checked"), "{report}");
}

#[test]
fn unrecovered_and_denied_inclusions_refuse_once_per_occurrence() {
    let fixture = CliProcessFixture::named("recovered-refusal-controls");
    let doc = "Visible.\n\n::file ./gone.md\n\n::file ./gone.md\n";
    for extra in [&[][..], &["--allow", "all", "--deny", MISSING_INCLUSION][..]] {
        let mut args = vec!["--output", "json"];
        args.extend(extra);
        let run = compose_fixture(&fixture, doc, &args);
        assert_eq!(run.status, Some(1), "{run:?}");
        let report: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
        let rows = included_misses(&report);
        assert_eq!(rows.len(), 2, "{report}");
        assert_eq!(rows[0]["location"]["line"], 3);
        assert_eq!(rows[1]["location"]["line"], 5);
        assert!(rows.iter().all(|row| row["severity"] == "error"), "{report}");
        assert_eq!(report["summary"]["broken"], 2);
        assert!(report["document"].is_null(), "{report}");
    }
}

#[test]
fn a_recovered_link_and_image_keep_their_own_grades() {
    let run = compose("recovered-link-image-controls", "doc.md", "[Link](./gone.md)\n\n![Image](./gone.png)\n", &[
        "--output", "json", "--allow", "missing-hyperlinks", "--allow", "missing-image-refs",
    ]);
    assert_eq!(run.status, Some(0), "{run:?}");
    let report: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    let rows = report["diagnostics"].as_array().unwrap();
    let [link, image] = rows.as_slice() else { panic!("{report}") };
    assert_eq!(link["code"], "link/missing-file");
    assert_eq!(image["code"], "image/missing-file");
    assert!(rows.iter().all(|row| row["severity"] == "error"), "{report}");
    assert_eq!(report["summary"]["broken"], 2);
}

#[test]
fn stdin_keeps_its_only_recovered_inclusion_warning() {
    let fixture = CliProcessFixture::named("recovered-stdin-control");
    let target = biscuit_file::to_forward_slash_string(&fixture.cwd().join("gone.md"));
    let body = format!("Visible.\n\n::file \"{target}\"\n");
    let output = fixture.command()
        .args(["compose", "--allow", "missing-transclusions", "--output", "json", "-"])
        .write_stdin(body).output().unwrap();
    let run = observed(&fixture, &output);
    assert_eq!(run.status, Some(0), "{run:?}");
    let report: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    let misses = included_misses(&report);
    let [miss] = misses.as_slice() else { panic!("{report}") };
    assert_eq!(miss["severity"], "warn");
    assert!(report["summary"].is_null());
    assert!(report["document"].as_str().unwrap().contains("Visible."));
}
