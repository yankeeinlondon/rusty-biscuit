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
