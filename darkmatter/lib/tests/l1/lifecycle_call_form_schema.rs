//! The `md` baseline admits an action written as a call wherever the
//! lifecycle parser does — the whole value of a stack root and a list item at
//! any depth — and hands every such string to the parser's own scalar
//! admission, so a string match never stands for an accepted call. A
//! `then`/`else` body still admits no call.
//!
//! Each case is judged through the public validation path (a document
//! validated against the shipped baseline), beside md's own parser verdict
//! where the two must agree.

use std::path::PathBuf;

use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::ComposeSource;
use darkmatter::markdown::schemas::{DarkmatterSchemas, ValidationReport};

use crate::request_support::context_at;

struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
    baseline: DarkmatterSchemas,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("temp dir");
        let root = biscuit_file::canonicalize_simplified(dir.path()).expect("canonical temp dir");
        let baseline = DarkmatterSchemas::new(context_at(&root))
            .with_darkmatter_baseline_json_schema()
            .expect("the shipped baseline attaches");
        Self { _dir: dir, root, baseline }
    }

    fn validate(&self, frontmatter: &str) -> ValidationReport {
        let path = self.root.join("doc.md");
        std::fs::write(&path, format!("---\n{frontmatter}\n---\nBody\n")).expect("write document");
        let markdown = Markdown::try_from(path.as_path())
            .expect("the document loads")
            .with_source(ComposeSource::File(path));
        self.baseline.validate(&markdown).expect("the schema prepares")
    }
}

fn problems(report: &ValidationReport) -> Vec<(String, String)> {
    report.problems.iter().map(|problem| (problem.path.clone(), problem.message.clone())).collect()
}

/// md's parser verdict on `frontmatter`.
fn md_parses(frontmatter: &str) -> Result<(), String> {
    let value: serde_json::Value = serde_yaml_ng::from_str(frontmatter).expect("YAML frontmatter");
    darkmatter::lifecycle::md_host::parse_lifecycle(&value, std::path::Path::new("doc.md"), None)
        .map(|_| ())
        .map_err(|error| error.to_string())
}

/// The one problem `report` holds, at `path`.
#[track_caller]
fn one_problem_at<'r>(report: &'r ValidationReport, path: &str) -> &'r simplified_schema::ValidationProblem {
    assert_eq!(report.problems.len(), 1, "at {path}: {:?}", problems(report));
    let problem = &report.problems[0];
    assert_eq!(problem.path, path, "{:?}", problems(report));
    problem
}

#[test]
fn lifecycle_call_form_roots_and_items_are_admitted_in_every_spelling() {
    let fixture = Fixture::new();
    for frontmatter in [
        // The spec's motivating initializer and its one-call root.
        "spec: ./review.md\ninitialize:\n  - set_frontmatter(spec, 'open-rulings', [])\nfinalize: info('done')",
        "initialize: set_frontmatter('./review.md', 'open-rulings', [])",
        "finalize: \"info('done')\"",
        "finalize: 'info(''done'')'",
        "finalize: >-\n  info('done')",
        "finalize: |-\n  info('done')",
        "composed:\n  - when: \"true\"\n    then: [\"info('Ready')\"]\n    else:\n      - warn('not yet')",
        "failed: [{ info: hi }, \"warn('careful')\", stop]",
        // md ignores another host's verb, in either form.
        "finalize: say('hi')",
        "finalize: [\"retry(3)\"]",
    ] {
        let report = fixture.validate(frontmatter);
        assert!(report.valid, "`{frontmatter}`: {:?}", problems(&report));
        assert_eq!(md_parses(frontmatter), Ok(()), "md parses `{frontmatter}`");
    }
}

#[test]
fn lifecycle_call_form_whole_branch_call_keeps_the_schemas_refusal() {
    let fixture = Fixture::new();
    for frontmatter in [
        "composed:\n  - when: \"true\"\n    then: info('Ready')",
        "composed:\n  - when: \"true\"\n    then: [stop]\n    else: info('no')",
    ] {
        let report = fixture.validate(frontmatter);
        assert!(!report.valid, "`{frontmatter}` is refused");
        let branch = if frontmatter.contains("else:") { "else" } else { "then" };
        assert!(
            report.problems.iter().all(|problem| problem.path == format!("/composed/0/{branch}")),
            "`{frontmatter}`: {:?}",
            problems(&report)
        );
        assert!(md_parses(frontmatter).is_err(), "md refuses `{frontmatter}`");
    }
}

/// The removed `action:` wrapper stays refused by md's parser, with a call
/// as its value too; an action guarded beside `when` is still written as a
/// mapping. md's baseline leaves both to the parser: its open key admits an
/// unknown key such as `action` or `info('x')`, as md ignores one, so the
/// schema's refusal of either is Claudine's, tested there.
#[test]
fn lifecycle_call_form_action_wrapper_stays_removed_and_a_guarded_action_is_a_mapping() {
    let fixture = Fixture::new();
    for frontmatter in [
        "composed:\n  - { action: info, when: \"true\" }",
        "composed:\n  - { action: \"info('x')\" }",
    ] {
        assert!(md_parses(frontmatter).is_err(), "md refuses `{frontmatter}`");
    }
    let mapped = "composed:\n  - { when: \"true\", info: x }";
    assert!(fixture.validate(mapped).valid);
    assert_eq!(md_parses(mapped), Ok(()));
}

/// A malformed call at a root is one problem, at the scalar, in the
/// parser's words and located on the scalar's line.
#[test]
fn lifecycle_call_form_malformed_root_is_one_located_problem() {
    let fixture = Fixture::new();
    let report = fixture.validate("title: x\nfinalize: \"info('done'\"");
    let problem = one_problem_at(&report, "/finalize");
    assert!(problem.message.contains("is not a valid expression"), "{}", problem.message);
    assert!(!problem.message.contains("()"), "no empty source path: {}", problem.message);
    assert_eq!(problem.line, Some(3), "the frontmatter's second key: {problem:?}");
    assert!(md_parses("finalize: \"info('done'\"").is_err());
}

/// The parser's admission judges every string a stack slot holds: shape,
/// verb (one the slot's types do not offer, such as a shell in
/// `initialize`), operand count and literal types, and the passive call
/// check, at roots, items, and nested branch items.
#[test]
fn lifecycle_call_form_refused_scalars_get_the_parsers_finding() {
    let fixture = Fixture::new();
    for (frontmatter, path, words) in [
        ("finalize: \"info('a') && info('b')\"", "/finalize", "is not a single call"),
        ("finalize: [\"info('a', 'b')\"]", "/finalize/0", "too many"),
        ("finalize: [\"info()\"]", "/finalize/0", "too few"),
        ("finalize: \"set(key, 1)\"", "/finalize", "`set` destination"),
        ("initialize: \"shell('ls')\"", "/initialize", "not valid in the `initialize` event"),
        ("composed: \"merge_frontmatter('./x.md', 5)\"", "/composed", "merge_frontmatter"),
        ("composed: \"info(keys(5))\"", "/composed", "keys"),
        ("composed:\n  - when: \"true\"\n    then: [\"info('a'\"]", "/composed/0/then/0", "is not a valid expression"),
        ("finalize: \"\"", "/finalize", "is not a valid expression"),
        ("finalize: [\"\"]", "/finalize/0", "cannot be empty"),
    ] {
        let report = fixture.validate(frontmatter);
        assert_eq!(report.problems.len(), 1, "`{frontmatter}`: {:?}", problems(&report));
        let problem = one_problem_at(&report, path);
        assert!(problem.message.contains(words), "`{frontmatter}`: {}", problem.message);
    }
}

/// The shared stack validators (`md-stack`, `md-initialize-stack`) each
/// walk the input matrix from one control fixture; md types `cancelled` with
/// `md-stack` and has no `loop:`.
#[test]
fn lifecycle_call_form_stack_validators_walk_the_input_matrix() {
    let fixture = Fixture::new();
    for event in ["finalize", "initialize"] {
        let control = format!("{event}: info('done')");
        assert!(fixture.validate(&control).valid, "control `{control}`");
        // Bad whole-field type: no string arm coerces a number.
        let report = fixture.validate(&format!("{event}: 5"));
        assert!(!report.valid && report.problems.iter().all(|problem| problem.path == format!("/{event}")), "{:?}", problems(&report));
        // A mixed list: only the bad item.
        let report = fixture.validate(&format!("{event}: [\"info('a')\", \"info('b'\"]"));
        one_problem_at(&report, &format!("/{event}/1"));
        // An all-invalid list: every item, once each.
        let report = fixture.validate(&format!("{event}: [\"info('a'\", \"info(\"]"));
        let paths: Vec<_> = report.problems.iter().map(|problem| problem.path.as_str()).collect();
        assert_eq!(paths, [format!("/{event}/0"), format!("/{event}/1")], "{:?}", problems(&report));
        // An empty string is no call.
        one_problem_at(&fixture.validate(&format!("{event}: ''")), &format!("/{event}"));
        // Omission, explicit null, and the empty containers mean no actions.
        for empty in ["title: x".to_string(), format!("{event}: null"), format!("{event}: []"), format!("{event}: {{}}")] {
            let report = fixture.validate(&empty);
            assert!(report.valid, "`{empty}`: {:?}", problems(&report));
            assert_eq!(md_parses(&empty), Ok(()), "`{empty}`");
        }
    }
    // `md-stack`'s other fields: a control and one invalid shape each.
    for event in ["composed", "failed", "cancelled"] {
        assert!(fixture.validate(&format!("{event}: info('done')")).valid, "{event}");
        one_problem_at(&fixture.validate(&format!("{event}: \"info(\"")), &format!("/{event}"));
    }
    // `cancelled: []` opts in; `null` is no stack, which md's parser refuses.
    assert_eq!(md_parses("cancelled: []"), Ok(()));
    assert!(md_parses("cancelled: null").is_err());
}

/// A classified record's `(classification, line, column)`.
type Classified = (String, Option<usize>, Option<usize>);

/// Composes `frontmatter` under the shipped baseline, as a library caller
/// does, and returns the document text and each classified failure record.
fn composed_failure(frontmatter: &str) -> (String, Vec<Classified>) {
    use darkmatter::markdown::compose::{ComposeContext, ComposeOptions};
    use darkmatter::markdown::compose::report_diagnostics::error_diagnostics;

    let dir = tempfile::tempdir().expect("temp dir");
    let root = biscuit_file::canonicalize_simplified(dir.path()).expect("canonical temp dir");
    std::fs::write(root.join("x.md"), "---\nvalue: 1\n---\n").expect("write target");
    let text = format!("---\n{frontmatter}\n---\nBody\n");
    let path = root.join("doc.md");
    std::fs::write(&path, &text).expect("write document");
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(&root, ""))
        .with_source_file(path.clone())
        .with_darkmatter_baseline_schema();
    let failure = Markdown::try_from(path.as_path())
        .expect("the document loads")
        .compose_with_warnings(&crate::request_support::request_at(&root, options))
        .expect_err("the document is refused");
    let records = error_diagnostics(&failure.error)
        .iter()
        .filter_map(|record| {
            let occurrence = record.event.occurrence()?;
            let source = record.source.as_ref();
            Some((
                occurrence.facts().classification.as_str().to_string(),
                source.and_then(|source| source.line),
                source.and_then(|source| source.column),
            ))
        })
        .collect();
    (text, records)
}

/// The one-based line and column of the last `operand` in `text`.
fn position_of(text: &str, operand: &str) -> (usize, usize) {
    let before = &text[..text.rfind(operand).expect("operand is authored")];
    (before.matches('\n').count() + 1, before.rsplit('\n').next().unwrap_or_default().chars().count() + 1)
}

/// A call operand of the wrong type in a composed document's own events is
/// reported under the registered expression code at the operand, as `md
/// compose` reports it for its root, not as the schema's `parameters/*`
/// problem: composition's schema stage is the only judge of a library
/// caller's document and of a transcluded child.
#[test]
fn lifecycle_call_form_a_composed_documents_mistyped_operand_keeps_its_expression_code() {
    for (call, operand) in [
        ("merge_frontmatter('./x.md', 5)", "5)"),
        ("warn(keys(true))", "true)"),
        ("keys(true)", "true)"),
    ] {
        let (text, records) = composed_failure(&format!("composed:\n  - {call}"));
        let (line, column) = position_of(&text, operand);
        assert_eq!(
            records,
            [("expression/arguments/invalid-type".to_string(), Some(line), Some(column))],
            "{call}"
        );
    }
}

/// The control: a mapping-form action of the wrong type has no call for the
/// check to reject, so the schema's verdict stands.
#[test]
fn lifecycle_call_form_a_mapping_forms_wrong_type_keeps_its_schema_code() {
    let (_, records) = composed_failure("composed:\n  - info: [1, 2]");
    assert!(
        !records.is_empty() && records.iter().all(|(code, ..)| code.starts_with("parameters/")),
        "{records:?}"
    );
}

/// `frontmatter`'s validation report and the lifecycle's classification of
/// each call scalar it refused, with the document text.
fn validated_refusals(
    fixture: &Fixture,
    frontmatter: &str,
) -> (String, ValidationReport, Vec<darkmatter::markdown::schemas::LifecycleCallRefusal>) {
    let report = fixture.validate(frontmatter);
    let path = fixture.root.join("doc.md");
    let text = std::fs::read_to_string(&path).expect("read document");
    let markdown = Markdown::try_from(path.as_path()).expect("the document loads").with_source(ComposeSource::File(path));
    let refusals = fixture.baseline.lifecycle_call_refusals(&markdown, &report);
    (text, report, refusals)
}

/// A validation surface (`md schema validate`) gets the lifecycle's own
/// record for a call scalar the schema refused: the registered expression
/// code at the offending operand, as `md compose` reports it, for an outer
/// operand, a nested call's operand, a pure call's, and an operand count.
/// The record replaces exactly the schema's problem on that scalar.
#[test]
fn lifecycle_call_form_validation_classifies_a_refused_call_at_its_operand() {
    let fixture = Fixture::new();
    for (call, code, operand) in [
        ("merge_frontmatter('./x.md', 5)", "expression/arguments/invalid-type", Some("5)")),
        ("warn(keys(true))", "expression/arguments/invalid-type", Some("true)")),
        ("keys(true)", "expression/arguments/invalid-type", Some("true)")),
        ("merge_frontmatter('./x.md')", "expression/arguments/missing", None),
    ] {
        let (text, report, refusals) = validated_refusals(&fixture, &format!("composed:\n  - {call}"));
        let [refusal] = refusals.as_slice() else { panic!("`{call}` is classified once: {:?}", problems(&report)) };
        let record = refusal.diagnostic();
        let classified = record.event.occurrence().map(|event| event.facts().classification.as_str().to_string());
        assert_eq!(classified.as_deref(), Some(code), "{call}");
        assert_eq!(refusal.pointer().as_pointer_string(), "/composed/0", "{call}");
        assert_eq!(report.problems.iter().filter(|problem| refusal.replaces(problem)).count(), 1, "{call}");
        let source = record.source.as_ref().expect("the record is located");
        let at = (source.line, source.column);
        match operand {
            Some(operand) => {
                let (line, column) = position_of(&text, operand);
                assert_eq!(at, (Some(line), Some(column)), "{call}");
            }
            None => assert_eq!(at.0, Some(3), "{call}: the call's line"),
        }
    }
}

/// The control: a mapping-form action of the wrong type has no call scalar,
/// so its schema problem stands unclassified.
#[test]
fn lifecycle_call_form_validation_leaves_a_mapping_forms_problem_alone() {
    let fixture = Fixture::new();
    let (_, report, refusals) = validated_refusals(&fixture, "composed:\n  - info: [1, 2]");
    assert!(!report.valid);
    assert!(refusals.is_empty(), "{refusals:?}");
}

/// A refusal's `(pointer, classification, line, column)`.
fn refusal_rows(refusals: &[darkmatter::markdown::schemas::LifecycleCallRefusal]) -> Vec<(String, String, Option<usize>, Option<usize>)> {
    refusals
        .iter()
        .map(|refusal| {
            let record = refusal.diagnostic();
            let source = record.source.as_ref();
            (
                refusal.pointer().as_pointer_string(),
                record.event.occurrence().map(|event| event.facts().classification.as_str().to_string()).unwrap_or_default(),
                source.and_then(|source| source.line),
                source.and_then(|source| source.column),
            )
        })
        .collect()
}

/// The one-based line and column of `operand` on the line holding `call`.
fn operand_in(text: &str, call: &str, operand: &str) -> (Option<usize>, Option<usize>) {
    let (index, line) = text.lines().enumerate().find(|(_, line)| line.contains(call)).expect("call is authored");
    let column = line[..line.rfind(operand).expect("operand is authored")].chars().count() + 1;
    (Some(index + 1), Some(column))
}

/// Every refused call scalar is classified, each under its own registered
/// code at its own operand, across events and within one: no second refused
/// call keeps a `parameters/*` problem at its scalar's start.
#[test]
fn lifecycle_call_form_validation_classifies_every_refused_call() {
    let fixture = Fixture::new();
    let (text, report, refusals) = validated_refusals(
        &fixture,
        "composed:\n  - merge_frontmatter('./x.md', 5)\n  - warn(keys(true))\nfailed:\n  - keys(true)",
    );
    let at = |call, operand| operand_in(&text, call, operand);
    let invalid = "expression/arguments/invalid-type".to_string();
    let expected = [
        ("/composed/0".to_string(), invalid.clone(), at("merge_frontmatter", "5)")),
        ("/composed/1".to_string(), invalid.clone(), at("warn(keys", "true)")),
        ("/failed/0".to_string(), invalid.clone(), at("- keys(true)", "true)")),
    ]
    .map(|(pointer, code, (line, column))| (pointer, code, line, column));
    assert_eq!(refusal_rows(&refusals), expected, "{:?}", problems(&report));
    let left: Vec<_> = report.problems.iter().filter(|problem| !refusals.iter().any(|refusal| refusal.replaces(problem))).collect();
    assert!(left.is_empty(), "every problem is about a refused call: {left:?}");
}

/// The parser stops at the first call it refuses in a stack, so an event
/// whose call has a wrong operand count contributes that call, and another
/// event's mistyped operand is still classified by the call check.
#[test]
fn lifecycle_call_form_validation_classifies_a_parser_refusal_beside_a_checker_refusal() {
    let fixture = Fixture::new();
    let (text, report, refusals) =
        validated_refusals(&fixture, "composed:\n  - merge_frontmatter('./x.md')\nfailed:\n  - keys(true)");
    let rows = refusal_rows(&refusals);
    let (line, column) = operand_in(&text, "- keys(true)", "true)");
    assert_eq!(
        rows.iter().map(|(pointer, code, ..)| (pointer.as_str(), code.as_str())).collect::<Vec<_>>(),
        [("/composed/0", "expression/arguments/missing"), ("/failed/0", "expression/arguments/invalid-type")],
        "{:?}",
        problems(&report)
    );
    assert_eq!(rows[0].2, Some(3), "the missing operand is on the call's line");
    assert_eq!((rows[1].2, rows[1].3), (line, column));
}

/// A library caller's document whose call has too few operands is refused
/// under the parser's registered code at the insertion point, not as the
/// schema's `parameters/*` problem.
#[test]
fn lifecycle_call_form_a_composed_documents_missing_operand_keeps_its_expression_code() {
    let (text, records) = composed_failure("composed:\n  - merge_frontmatter('./x.md')");
    let (line, column) = position_of(&text, ")\n");
    assert_eq!(records, [("expression/arguments/missing".to_string(), Some(line), Some(column))]);
}
