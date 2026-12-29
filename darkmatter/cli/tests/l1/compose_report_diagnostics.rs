//! What `md compose --output json` says about each problem family:
//! nested reference details, proven authored locations, omitted unavailable
//! positions, and a reference check that could not run.

use crate::common;

use common::CliProcessFixture;
use serde_json::{Value, json};
use std::path::Path;

const ROOT: &str = include_str!("../../../lib/tests/fixtures/composition_errors/root.md");
const CHILD: &str = include_str!("../../../lib/tests/fixtures/composition_errors/child.md");

/// A warning only the root's passive call check finds.
const WARNS: &str = "$schema:\n  label: string\nlabel: \"7\"\n";

fn report(fixture: &CliProcessFixture, document: &Path) -> (Option<i32>, Value) {
    let output = fixture.command().args(["compose", "--output", "json"]).arg(document).output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.is_empty(), "the report holds everything: {stderr}");
    (output.status.code(), serde_json::from_slice(&output.stdout).expect("one JSON report"))
}

fn codes(report: &Value) -> Vec<&str> {
    report["diagnostics"].as_array().unwrap().iter().map(|diagnostic| diagnostic["code"].as_str().unwrap()).collect()
}

/// The record about `reference`.
fn about<'r>(report: &'r Value, reference: &str) -> &'r Value {
    let diagnostics = report["diagnostics"].as_array().unwrap();
    diagnostics.iter().find(|diagnostic| diagnostic["detail"]["reference"] == reference).unwrap_or_else(|| panic!("{reference}: {report:#}"))
}

fn file_of(value: &Value) -> &Path {
    Path::new(value.as_str().unwrap_or_else(|| panic!("a file: {value}")))
}

fn authored_text<'t>(text: &'t str, diagnostic: &Value) -> &'t str {
    let line = diagnostic["location"]["line"].as_u64().unwrap() as usize;
    let column = diagnostic["location"]["column"].as_u64().unwrap() as usize;
    let authored = text.lines().nth(line - 1).unwrap();
    let start = authored.char_indices().nth(column - 1).unwrap().0;
    &authored[start..]
}

/// `text` under `ending`, whatever line ending the checkout gave the fixture.
fn with_ending(text: &str, ending: &str) -> String {
    text.replace("\r\n", "\n").replace('\n', ending)
}

#[test]
fn reference_diagnostics_are_authored_under_either_line_ending() {
    for (name, ending) in [("lf", "\n"), ("crlf", "\r\n")] {
        let fixture = CliProcessFixture::named("report_reference_positions");
        let (root_text, child_text) = (with_ending(ROOT, ending), with_ending(CHILD, ending));
        let root = fixture.write_file("cwd/root.md", &root_text);
        fixture.write_file("cwd/child.md", &child_text);

        let (status, report) = report(&fixture, &root);

        assert_eq!(status, Some(1), "{name}");
        assert_eq!(report["outcome"], "failure", "{name}");

        let typed = about(&report, "./missing-one.md");
        assert_eq!(typed["code"], "link/missing-file", "{name}");
        assert!(file_of(&typed["location"]["file"]).ends_with("root.md"), "{name}: {typed:#}");
        assert_eq!(typed["location"]["line"], 9, "{name}");
        assert_eq!(typed["location"]["column"], 5, "{name}");
        assert_eq!(typed["location"]["section"], "intro-root", "{name}");
        assert!(typed["location"].get("inserted").is_none(), "{name}");
        assert_eq!(typed["detail"]["reason"], "missing_local_target", "{name}");
        assert_eq!(typed["detail"]["construct"], "hyperlink", "{name}");
        assert_eq!(typed["detail"]["failure"], "no-match", "{name}");
        assert_eq!(typed["trail"], json!([]), "{name}");
        assert!(authored_text(&root_text, typed).starts_with("[missing one]"), "{name}: {typed:#}");

        let inserted = about(&report, "./missing-ins.md");
        assert!(file_of(&inserted["location"]["file"]).ends_with("child.md"), "{name}: {inserted:#}");
        assert_eq!(inserted["location"]["line"], 9, "{name}");
        assert_eq!(inserted["location"]["column"], 7, "{name}");
        assert!(inserted["location"].get("inserted").is_none(), "{name}");
        assert_eq!(authored_text(&child_text, inserted), "{{ inserted }}", "{name}");
        let [step] = inserted["trail"].as_array().unwrap().as_slice() else {
            panic!("{name}: one step: {inserted:#}");
        };
        assert!(file_of(&step["file"]).ends_with("root.md"), "{name}: {step:#}");
        assert_eq!(step["line"], 26, "{name}");
    }
}

/// A file-resolution failure has no prose row in the reference report, so the
/// class is kept here; a reason with no class omits the field.
#[test]
fn only_a_file_resolution_failure_reports_a_class() {
    let fixture = CliProcessFixture::named("report_reference_failure_class");
    let document = fixture.write_file("cwd/doc.md", "# Doc\n\n[missing](./nope.md)\n\n[bad](http://[)\n");

    let (_, report) = report(&fixture, &document);

    assert_eq!(about(&report, "./nope.md")["detail"]["failure"], "no-match");
    let malformed = about(&report, "http://[");
    assert_eq!(malformed["detail"]["reason"], "invalid_url", "{malformed:#}");
    assert_eq!(malformed["detail"]["parser_message"], "invalid IPv6 address", "{malformed:#}");
    assert!(malformed["detail"].get("failure").is_none(), "{malformed:#}");
}

/// Above the first heading a problem has no section, and the key is omitted.
#[test]
fn a_problem_above_the_first_heading_omits_its_section() {
    let fixture = CliProcessFixture::named("report_no_section");
    let document = fixture.write_file("cwd/doc.md", "[missing](./nope.md)\n\n# Later\n");

    let (_, report) = report(&fixture, &document);

    let source = about(&report, "./nope.md")["location"].as_object().unwrap();
    assert!(!source.contains_key("section"), "{source:#?}");
}

#[test]
fn a_prologue_problem_is_reported_at_its_value() {
    let fixture = CliProcessFixture::named("report_prologue");
    let document = fixture.write_file("cwd/doc.md", "---\nprologue: ./nope.md\n---\n# Doc\n");

    let (status, report) = report(&fixture, &document);

    assert_eq!(status, Some(1));
    let found = about(&report, "./nope.md");
    assert_eq!((&found["location"]["line"], &found["location"]["column"]), (&json!(2), &json!(11)), "{found:#}");
    assert_eq!(found["detail"]["construct"], "prologue:");
}

/// Each family's failure proves its source position and the absence of
/// reference-specific fields.
fn assert_family_report(
    name: &str, content: &str, code: &str, file: Option<&str>, line: Option<u32>, column: Option<u32>,
) {
    let fixture = CliProcessFixture::named("report_families");
    fixture.write_file("cwd/cycle.md", "::file ./cycle.md\n");
    fixture.write_file("cwd/x.md", "# X\n");
    fixture.write_file("cwd/shape.yaml", "$schema:\n  count: number(required)\n");
    fixture.write_file("cwd/nested-shape.yaml", "$schema:\n  cfg:\n    size: number\n    name: string(required)\n");
    let document = fixture.write_file(format!("cwd/{name}"), content);

    let (status, report) = report(&fixture, &document);

    assert_eq!(status, Some(1), "{name}: {report:#}");
    assert_eq!(report["outcome"], "failure", "{name}");
    let [diagnostic] = report["diagnostics"].as_array().unwrap().as_slice() else {
        panic!("{name}: one record: {report:#}");
    };
    assert_eq!(diagnostic["code"], code, "{name}: {diagnostic:#}");
    match file {
        Some(file) => {
            assert_eq!(file_of(&diagnostic["location"]["file"]).file_name().unwrap(), file, "{name}: {diagnostic:#}");
            assert_eq!(diagnostic["location"]["line"], json!(line), "{name}: {diagnostic:#}");
            assert_eq!(diagnostic["location"]["column"], json!(column), "{name}: {diagnostic:#}");
            assert!(diagnostic["location"].get("inserted").is_none(), "{name}");
        }
        None => assert_eq!(diagnostic["location"], Value::Null, "{name}: {diagnostic:#}"),
    }
    for key in ["reason", "construct", "reference", "failure", "included_via"] {
        assert!(diagnostic.get(key).is_none(), "{name}: {key}: {diagnostic:#}");
    }
}

mod other_families_report_their_positions_and_no_reference_details {
    use super::assert_family_report;

    macro_rules! family_tests {
        ($($name:ident: ($($field:expr),+),)*) => {
            $(
                #[test]
                fn $name() {
                    assert_family_report($($field),+);
                }
            )*
        };
    }

    family_tests! {
        schema_type: ("schema.md", "---\ncount: hello\n$schema:\n  count: number(required)\n---\nbody\n", "parameters/invalid-type", Some("schema.md"), Some(2), Some(8)),
        // A missing value has no token: its declaration is its site, and a
        // declaration this file does not hold leaves the file alone.
        schema_missing_declared_here: ("missing.md", "---\nother: 1\n$schema:\n  count: number(required)\n---\nbody\n", "parameters/missing", Some("missing.md"), Some(4), None),
        schema_missing_declared_elsewhere: ("undeclared.md", "---\nother: 1\n$schema: ./shape.yaml\n---\nbody\n", "parameters/missing", Some("undeclared.md"), None, None),
        schema_missing_below_an_authored_mapping: ("nested.md", "---\n$schema: ./nested-shape.yaml\nother: 1\ncfg:\n  size: 1\n---\nbody\n", "parameters/missing", Some("nested.md"), Some(4), None),
        schema_prepare: ("prepare.md", "---\n$schema:\n  count: definitely_unknown_type\n---\nbody\n", "schema/unknown", Some("prepare.md"), None, None),
        expression: ("expression.md", "# Doc\n\n{{ 1 / 0 }}\n", "expression/arguments/invalid-value", Some("expression.md"), Some(3), Some(1)),
        file_condition: ("condition.md", "---\nmulti: \"a\\n\\nb\"\n---\n{{ multi }}\n\n::file ./x.md when=\"current.nosuch\"\n", "expression/unknown", Some("condition.md"), Some(6), Some(1)),
        block_condition: ("block.md", "---\nmulti: \"a\\n\\nb\"\n---\n{{ multi }}\n\n::block when=\"current.nosuch\"\nhi\n::end-block\n", "expression/unknown", Some("block.md"), Some(6), Some(1)),
        transclusion_cycle: ("transclusion.md", "::file ./cycle.md\n", "transclude/cycle", Some("cycle.md"), None, None),
        body_shell: ("shell.md", "::shell not-a-real-command --flag\n", "shell/not-approved/non-interactive", Some("shell.md"), Some(1), Some(1)),
        frontmatter_shell: ("frontmatter_shell.md", "---\nx: \"$(echo hello)\"\n---\nbody\n", "shell/not-approved/non-interactive", Some("frontmatter_shell.md"), Some(2), None),
        lifecycle_shell: ("lifecycle_shell.md", "---\ncomposed:\n  - shell: \"false\"\n---\nbody\n", "shell/not-approved/non-interactive", Some("lifecycle_shell.md"), None, None),
        // Names nothing a document wrote: a lifecycle `error:` is a message.
        lifecycle_message: ("lifecycle.md", "---\ncomposed:\n  - error: boom\n---\nbody\n", "lifecycle/failed", None, None, None),
    }
}

/// Warnings reach the envelope with the document's name, a policy stop
/// reports the same records, and an inclusion's target failure names the
/// document and line of the directive that wrote the target.
#[test]
fn warnings_and_a_typeless_failure_name_the_document() {
    let fixture = CliProcessFixture::named("report_document_fallback");
    let content = "---\na: 1\n---\n\n{{ nosuch }}\n\n::block when=\"ctx.toady.x == 1\"\nhi\n::end-block\n";
    let document = fixture.write_file("cwd/warns.md", content);

    let (status, warned) = report(&fixture, &document);

    assert_eq!(status, Some(0), "{warned:#}");
    let sources = |report: &Value| -> Vec<(Option<u64>, Option<u64>)> {
        report["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .map(|diagnostic| {
                assert_eq!(file_of(&diagnostic["location"]["file"]).file_name().unwrap(), "warns.md", "{diagnostic:#}");
                (diagnostic["location"]["line"].as_u64(), diagnostic["location"]["column"].as_u64())
            })
            .collect()
    };
    // The interpolation and the false block both contribute to emptiness.
    assert_eq!(sources(&warned), [(Some(7), Some(1)), (Some(5), None), (None, None)], "{warned:#}");
    let empty = &warned["diagnostics"][2];
    assert_eq!(empty["code"], "body/empty", "{warned:#}");
    assert_eq!(empty["detail"]["reason"], "empty_rendered", "{empty:#}");

    let output = fixture
        .command()
        .args(["compose", "--output", "json", "--deny", "all"])
        .arg(&document)
        .output()
        .unwrap();
    let blocked: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(1), "{blocked:#}");
    assert_eq!(sources(&blocked), [(Some(7), Some(1))], "the stop is before the undeclared read is judged: {blocked:#}");

    // The typed target failure names the directive that wrote the target.
    fixture.write_file("cwd/picture.png", "x");
    let (status, failed) = report(&fixture, &fixture.write_file("cwd/includes.md", "::file ./picture.png\n"));
    assert_eq!(status, Some(1), "{failed:#}");
    let [record] = failed["diagnostics"].as_array().unwrap().as_slice() else {
        panic!("one record: {failed:#}");
    };
    assert_eq!(record["code"], "transclude/invalid-option", "{record:#}");
    assert_eq!(file_of(&record["location"]["file"]).file_name().unwrap(), "includes.md", "{record:#}");
    assert_eq!((&record["location"]["line"], &record["location"]["column"]), (&1.into(), &1.into()), "{record:#}");
}

/// A `::toc-linking` or `::file-links` failure names the document holding
/// the directive: a transcluded child's names the child, not the composed
/// root, whether it fails the run or the child's `::file` tolerates it, and
/// the root's names the root; each names the directive's authored line.
#[test]
fn a_toc_or_file_links_failure_names_the_document_holding_it() {
    let fixture = CliProcessFixture::named("report_toc_file_links_document");
    fixture.write_file("cwd/x.md", "# X\n");
    fixture.write_file("cwd/shape.yaml", "$schema:\n  count: number(required)\n");
    fixture.write_file("cwd/nested-shape.yaml", "$schema:\n  cfg:\n    size: number\n    name: string(required)\n");
    // A child's `::file-links` parse failure is tolerated by the root's `::file`.
    for (case, directive, (status, severity)) in [
        ("toc", "::toc-linking ./x.md level=h9", (1, "error")),
        ("file-links", "::file-links --bogus", (0, "warn")),
    ] {
        fixture.write_file(format!("cwd/{case}-child.md"), &format!("# Child\n\nText.\n\n{directive}\n"));
        for (name, content, owner, (status, severity)) in [
            (format!("{case}-root.md"), format!("# Root\n\n::file ./{case}-child.md\n"), format!("{case}-child.md"), (status, severity)),
            (format!("{case}-own.md"), format!("# Root\n\nText.\n\n{directive}\n"), format!("{case}-own.md"), (1, "error")),
        ] {
            let (code, report) = report(&fixture, &fixture.write_file(format!("cwd/{name}"), &content));
            assert_eq!(code, Some(status), "{name}: {report:#}");
            let [record] = report["diagnostics"].as_array().unwrap().as_slice() else {
                panic!("{name}: one record: {report:#}");
            };
            assert_eq!(record["severity"], severity, "{name}: {record:#}");
            assert_eq!(file_of(&record["location"]["file"]).file_name().unwrap(), owner.as_str(), "{name}: {record:#}");
            // The directive's line in its own file (R11-F2; this asserted a
            // null line while the parser's line counted the current body).
            assert_eq!(record["location"]["line"], 5, "{name}: {record:#}");
        }
    }
}

/// `md render` delivers the same fallback for a record about its document.
#[test]
fn a_render_style_warning_names_the_document() {
    let fixture = CliProcessFixture::named("report_render_style");
    let document = fixture.write_file("cwd/styled.md", "---\nstyle:\n  bogus_key: 1\n---\n# T\n");

    let output = fixture.command().args(["render", "--output", "json"]).arg(&document).output().unwrap();

    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    let [record] = value["diagnostics"].as_array().unwrap().as_slice() else {
        panic!("one record: {value:#}");
    };
    assert_eq!(record["code"], "style/unknown", "{record:#}");
    assert_eq!(file_of(&record["location"]["file"]).file_name().unwrap(), "styled.md", "{record:#}");
    // The authored key: `bogus_key` on the document's third line.
    assert_eq!(record["location"]["line"], 3, "{record:#}");
    assert_eq!(record["location"]["column"], 3, "{record:#}");
}

/// An event location requires a proven file; stdin never acquires a placeholder.
#[test]
fn stdin_names_no_file() {
    let fixture = CliProcessFixture::named("report_stdin");
    for content in [
        "---\ncount: hello\n$schema:\n  count: number(required)\n---\nbody\n",
        "---\n$schema:\n  count: definitely_unknown_type\n---\nbody\n",
    ] {
        let output = fixture.command().args(["compose", "--output", "json", "-"]).write_stdin(content).output().unwrap();
        let value: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert!(value["diagnostics"][0].get("location").is_none(), "{value:#}");
        assert!(value["diagnostics"][0]["detail"].is_object(), "{value:#}");
    }
}

/// A title an expression wrote is reported at that expression.
#[test]
fn a_link_title_warning_marks_a_title_a_stage_wrote() {
    let fixture = CliProcessFixture::named("report_link_title_inserted");
    let document = fixture.write_file(
        "cwd/doc.md",
        "---\ntip: \"class=x\"\n---\n\n[written](./doc.md \"{{ tip }}\")\n\n[typed](./doc.md \"class=y\")\n",
    );
    let (status, report) = report(&fixture, &document);
    assert_eq!(status, Some(0), "{report:#}");
    let sources: Vec<_> = report["diagnostics"].as_array().unwrap().iter().map(|diagnostic| &diagnostic["location"]).collect();
    let [typed, written] = sources.as_slice() else { panic!("two warnings: {report:#}") };
    assert_eq!((&written["line"], &written["column"]), (&json!(5), &json!(21)), "{report:#}");
    assert_eq!((&typed["line"], &typed["column"]), (&json!(7), &json!(1)), "{report:#}");
    assert!(written.get("inserted").is_none() && typed.get("inserted").is_none(), "{report:#}");
}

/// The two ways a run reaches the reference check.
const PATHS: [(&str, &str); 2] = [("direct", ""), ("lifecycle", "composed:\n  - stdout: done\n")];

/// A repository gives a relative reference a tree to leave.
fn in_a_repository(fixture: &CliProcessFixture) {
    fixture.write_file("cwd/.git/HEAD", "ref: refs/heads/main\n");
    fixture.write_file("cwd/.git/config", "[core]\nrepositoryformatversion = 0\nbare = false\n");
    std::fs::create_dir_all(fixture.cwd().join(".git/objects")).unwrap();
    std::fs::create_dir_all(fixture.cwd().join(".git/refs/heads")).unwrap();
}

/// A hyperlink leaving the repository is a resolution error, which the check
/// reports as that link's located `invalid-reference` failure; it refuses
/// the run with status 1 (composition never resolves a hyperlink, so nothing
/// else would), and the warning the check's preparation found first is still
/// delivered.
#[test]
fn an_unresolvable_link_refuses_the_run_and_keeps_the_earlier_warning() {
    for (path, lifecycle) in PATHS {
        let fixture = CliProcessFixture::named("report_check_failure");
        in_a_repository(&fixture);
        let escape = "../".repeat(40);
        let document = fixture.write_file(
            "cwd/doc.md",
            &format!("---\n{WARNS}{lifecycle}---\n{{{{ min(label, 5) }}}}\n\n[out]({escape}outside.md)\n"),
        );

        let (status, report) = report(&fixture, &document);

        assert_eq!(status, Some(1), "{path}: {report:#}");
        assert_eq!(report["outcome"], "failure", "{path}: {report:#}");
        assert_eq!(report["document"], Value::Null, "{path}");
        assert_eq!(codes(&report), ["expression/arguments/invalid-type", "link/malformed"], "the earlier warning survives; {path}: {report:#}");
        assert_eq!(report["diagnostics"][1]["detail"]["failure"], "invalid-reference", "{path}: {report:#}");
        let line = 8 + lifecycle.lines().count();
        assert_eq!(report["diagnostics"][1]["location"]["line"], line, "{path}: {report:#}");

        let output = fixture.command().arg("compose").arg(&document).output().unwrap();
        let stderr = common::unwrapped(&String::from_utf8_lossy(&output.stderr));
        assert_eq!(output.status.code(), Some(1), "{path}: {stderr}");
        assert!(output.stdout.is_empty(), "{path}: no document");
        assert!(stderr.contains("(link/malformed)"), "{path}: {stderr}");
        assert!(stderr.contains(&format!("destination `{escape}outside.md` is not a file reference that can resolve")), "{path}: {stderr}");
        let sites = common::shown_sites(&String::from_utf8_lossy(&output.stderr), "doc.md", &std::fs::read_to_string(&document).unwrap());
        assert!(sites.contains(&(line, 1)), "{path}: {sites:?}: {stderr}");
    }
}

/// Any refused check delivers its preparation's warnings, composition never
/// running to report them: a missing link target keeps the earlier warning
/// too.
#[test]
fn a_refused_check_keeps_the_earlier_warning() {
    for (path, lifecycle) in PATHS {
        let fixture = CliProcessFixture::named("report_check_refused_warning");
        let document = fixture.write_file(
            "cwd/doc.md",
            &format!("---\n{WARNS}{lifecycle}---\n{{{{ min(label, 5) }}}}\n\n[out](./gone.md)\n"),
        );

        let (status, report) = report(&fixture, &document);

        assert_eq!(status, Some(1), "{path}: {report:#}");
        assert_eq!(codes(&report), ["expression/arguments/invalid-type", "link/missing-file"], "{path}: {report:#}");
    }
}

/// The graph build itself fails on a transcluded child's invalid reference.
#[test]
fn an_invalid_transclusion_in_a_child_fails_the_check_with_its_class() {
    for (path, lifecycle) in PATHS {
        let fixture = CliProcessFixture::named("report_check_invalid_reference");
        in_a_repository(&fixture);
        let escape = "../".repeat(40);
        fixture.write_file("cwd/child.md", &format!("# Child\n\n::file {escape}outside.md\n"));
        let document = fixture.write_file("cwd/doc.md", &format!("---\ntitle: doc\n{lifecycle}---\n::file ./child.md\n"));

        let (status, report) = report(&fixture, &document);

        assert_eq!(status, Some(1), "{path}: {report:#}");
        assert_eq!(report["outcome"], "failure", "{path}: {report:#}");
        assert_eq!(codes(&report), ["transclude/malformed-path"], "{path}: {report:#}");
        assert_eq!(report["diagnostics"][0]["detail"]["failure"], "invalid-reference", "{path}: {report:#}");
    }
}

/// A child failing its own preparation keeps its typed record, located in the
/// child, beside the root's earlier warning.
#[test]
fn a_failed_preparation_keeps_its_typed_diagnostic() {
    for (path, lifecycle) in PATHS {
        let fixture = CliProcessFixture::named("report_check_preparation");
        fixture.write_file("cwd/child.md", "---\n$schema:\n  count: number(required)\n---\n# Child\n");
        let document = fixture.write_file(
            "cwd/doc.md",
            &format!("---\n{WARNS}{lifecycle}---\n{{{{ min(label, 5) }}}}\n\n::file ./child.md\n"),
        );

        let (status, report) = report(&fixture, &document);

        assert_eq!(status, Some(1), "{path}: {report:#}");
        assert_eq!(codes(&report), ["expression/arguments/invalid-type", "parameters/missing"], "{path}: {report:#}");
        assert!(file_of(&report["diagnostics"][1]["location"]["file"]).ends_with("child.md"), "{path}: {report:#}");
    }
}

/// The check is passive: an unapproved body command is refused by the approval
/// walk that follows it, and nothing ever ran it.
#[test]
fn the_check_runs_no_shell_directive() {
    let fixture = CliProcessFixture::named("report_check_passive");
    let marker = fixture.cwd().join("ran");
    let document = fixture.write_file("cwd/doc.md", &format!("::shell touch {}\n", marker.display()));

    let (status, report) = report(&fixture, &document);

    assert_eq!(status, Some(1), "{report:#}");
    assert_eq!(codes(&report), ["shell/not-approved/non-interactive"], "{report:#}");
    assert!(!marker.exists(), "the reference check ran a shell directive");
}

/// A reference the file-reference grammar rejects: the graph build fails with
/// composition's typed target failure, which names the document and the
/// `prologue` value that wrote the target (line 3, column 11), never a null
/// line. The prologue resolves to `{{ title }}.md` (a literal token), as
/// composition resolves it, before the grammar reads it.
const UNPARSEABLE_PROLOGUE: &str = "---\ntitle: x\nprologue: \"{{{ title }}}.md\"\n---\n# Top\n";

fn failure_source(fixture: &CliProcessFixture, args: &[&str], document: &Path) -> Value {
    let output = fixture.command().args(args).arg(document).args(["--output", "json"]).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let payload: Value = serde_json::from_slice(&output.stdout).expect("one JSON payload");
    let diagnostics = payload["diagnostics"].as_array().unwrap();
    assert_eq!(diagnostics.len(), 1, "{payload:#}");
    diagnostics[0]["location"].clone()
}

#[test]
fn validate_refs_names_the_value_of_an_unparseable_prologue() {
    let fixture = CliProcessFixture::named("report_validate_refs_fallback");
    let document = fixture.write_file("doc.md", UNPARSEABLE_PROLOGUE);

    let source = failure_source(&fixture, &["validate", "refs"], &document);

    assert_eq!(file_of(&source["file"]).file_name().unwrap(), "doc.md");
    assert_eq!(source["line"], 3);
    assert_eq!(source["column"], 11);
}

#[test]
fn graph_names_the_value_of_an_unparseable_prologue() {
    let fixture = CliProcessFixture::named("report_graph_fallback");
    let document = fixture.write_file("doc.md", UNPARSEABLE_PROLOGUE);

    let source = failure_source(&fixture, &["graph"], &document);

    assert_eq!(file_of(&source["file"]).file_name().unwrap(), "doc.md");
    assert_eq!(source["line"], 3);
    assert_eq!(source["column"], 11);
}

/// A failure whose typed error holds no file of its own takes the document
/// the command opened (`with_document_fallback` through the sink), with no
/// line: a chain of inclusions deeper than the transclusion limit (16), whose
/// depth error names only the limit.
#[test]
fn reference_commands_name_their_document_on_a_failure_with_no_file() {
    let fixture = CliProcessFixture::named("report_reference_fallback");
    let mut document = fixture.write_file("n18.md", "# End\n");
    for depth in (0..18).rev() {
        document = fixture.write_file(format!("n{depth}.md"), &format!("# N{depth}\n\n::file ./n{}.md\n", depth + 1));
    }

    for args in [&["validate", "refs"][..], &["graph"][..]] {
        let source = failure_source(&fixture, args, &document);

        assert_eq!(file_of(&source["file"]).file_name().unwrap(), "n0.md", "{args:?}: {source:#}");
        assert_eq!(source["line"], Value::Null, "{args:?}: {source:#}");
        assert_eq!(source["column"], Value::Null, "{args:?}: {source:#}");
    }
}
