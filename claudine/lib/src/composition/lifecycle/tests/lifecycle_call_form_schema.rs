//! Claudine's registered schema admits an action written as a call at every
//! stack root (each event, a loop's `gate`) and list item, and no other
//! place: a `then`/`else` body (`branch-stack`) still takes a list or a
//! dictionary. Every admitted string is handed to the lifecycle parser's own
//! scalar admission, so a malformed call is one located problem.
//!
//! Each shared stack validator then walks the input matrix through Claudine
//! profile preparation: a bad shape fails preparation at its property, so
//! no stack runs; an omitted or `null` ordinary event has no actions.

use super::*;
use crate::composition::{PrepareOptions, PreparedComposition, ResolvedCompositionSource, prepare_direct_with_schema};
use darkmatter::markdown::Markdown;
use darkmatter::markdown::schemas::{DarkmatterSchemas, ValidationReport};

/// The document `fm` selects Claudine's catalog with (`agent`), then `fm`.
fn document(fm: &str) -> String {
    format!("---\nagent: claude\n{fm}\n---\nBody.\n")
}

/// `fm` validated against Claudine's registration and the triggers it
/// selects, as preparation validates a document.
fn validate(fm: &str) -> ValidationReport {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("doc.md");
    let text = document(fm);
    std::fs::write(&path, &text).unwrap();
    let schemas = crate::composition::schema::bundle::with_claudine_registration(DarkmatterSchemas::new(
        crate::test_support::context_for(&path),
    ))
    .with_trigger_discovery()
    .expect("Claudine's triggers load");
    let markdown = Markdown::from(text).with_source(darkmatter::markdown::compose::ComposeSource::File(path));
    schemas.validate(&markdown).expect("the schema prepares")
}

fn problems(report: &ValidationReport) -> Vec<(String, String)> {
    report.problems.iter().map(|problem| (problem.path.clone(), problem.message.clone())).collect()
}

/// Claudine profile preparation of the document holding `fm`.
fn prepare(fm: &str) -> Result<PreparedComposition, CompositionError> {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("doc.md");
    let text = document(fm);
    std::fs::write(&file, &text).unwrap();
    let source = ResolvedCompositionSource {
        original_ref: file.display().to_string(),
        resolved_path: file.clone(),
        original_text: text.clone(),
        markdown: Markdown::from(text),
    };
    prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context_for(&file)))
}

/// The authored property a preparation failure names.
fn refused_property(fm: &str) -> String {
    let error = prepare(fm).err().unwrap_or_else(|| panic!("`{fm}` is refused"));
    match &error {
        CompositionError::LifecycleCall(failure) => failure.property.clone(),
        CompositionError::LifecycleStackInvalidShape { property, .. }
        | CompositionError::LifecycleUnknownVerb { property, .. }
        | CompositionError::LifecycleActionPlacement { property, .. } => property.clone(),
        other => panic!("`{fm}`: unexpected {other:?}"),
    }
}

#[test]
fn lifecycle_call_form_roots_items_and_gates_pass_the_registered_schema_and_preparation() {
    for fm in [
        "initialize: set_frontmatter('./review.md', 'open-rulings', [])",
        "start: info('starting')",
        "start: \"info('starting')\"",
        "start: >-\n  info('starting')",
        "cancelled: info('cancelled')",
        "finalize:\n  - info('done')\n  - stop",
        "success:\n  - when: \"true\"\n    then: [\"info('Ready')\"]\n    else:\n      - warn('not yet')",
        "loop:\n  max: 1\n  until: \"true\"\n  gate: info('again')",
        "loop:\n  max: 1\n  until: \"true\"\n  gate: [\"info('again')\"]",
    ] {
        let report = validate(fm);
        assert!(report.valid, "`{fm}`: {:?}", problems(&report));
        prepare(fm).unwrap_or_else(|error| panic!("`{fm}` prepares: {error:?}"));
    }
}

/// Only roots admit a call: a whole `then`/`else` value is refused by the
/// schema's branch type and by the parser.
#[test]
fn lifecycle_call_form_whole_branch_value_is_refused() {
    for (fm, branch) in [
        ("success:\n  - when: \"true\"\n    then: info('Ready')", "/success/0/then"),
        ("initialize:\n  - when: \"true\"\n    then: [stop]\n    else: info('no')", "/initialize/0/else"),
        ("cancelled:\n  - when: \"true\"\n    then: info('no')", "/cancelled/0/then"),
    ] {
        let report = validate(fm);
        assert!(!report.valid, "`{fm}`");
        assert!(report.problems.iter().all(|problem| problem.path == branch), "`{fm}`: {:?}", problems(&report));
        assert_eq!(refused_property(fm), branch.trim_start_matches('/').replace("/0/", "[0]."), "`{fm}`");
    }
}

/// A guarded action is still a verb key beside `when`, never a call written
/// as a key, and the removed `action:` wrapper stays refused.
#[test]
fn lifecycle_call_form_action_beside_when_needs_a_mapping() {
    for fm in [
        "start:\n  - when: \"true\"\n    info('x'): null",
        "start:\n  - { action: info, when: \"true\" }",
        "start:\n  - { action: \"info('x')\" }",
    ] {
        assert!(!validate(fm).valid, "the schema refuses `{fm}`");
        assert!(prepare(fm).is_err(), "preparation refuses `{fm}`");
    }
    let mapped = "start:\n  - { when: \"true\", info: x }";
    assert!(validate(mapped).valid);
    prepare(mapped).expect("a guarded mapping prepares");
}

/// A string the call arm admits is judged by the parser: one problem at the
/// scalar, in Claudine's closed profile an unknown verb included.
#[test]
fn lifecycle_call_form_a_refused_scalar_is_one_schema_problem() {
    for (fm, path, words) in [
        ("start: \"info('a'\"", "/start", "is not a valid expression"),
        ("start: bogus('x')", "/start", "unknown lifecycle action `bogus`"),
        ("start: [foo]", "/start/0", "unknown lifecycle action `foo`"),
        ("start: [\"info(1, 2)\"]", "/start/0", "too many"),
        ("cancelled: retry()", "/cancelled", "not valid in the `cancelled` event"),
        ("initialize: shell('ls')", "/initialize", "not valid in the `initialize` event"),
        ("loop:\n  max: 1\n  until: \"true\"\n  gate: \"info(\"", "/loop/gate", "is not a valid expression"),
    ] {
        let report = validate(fm);
        assert_eq!(problems(&report).len(), 1, "`{fm}`: {:?}", problems(&report));
        assert_eq!(report.problems[0].path, path, "`{fm}`");
        assert!(report.problems[0].message.contains(words), "`{fm}`: {}", report.problems[0].message);
    }
}

/// One shared stack validator per root type: `stack` (an ordinary event),
/// `initialize-stack`, `cancelled-stack`, and `stack` again as a loop's
/// `gate`, each walked through the matrix by one edit to its control.
#[test]
fn lifecycle_call_form_stack_validators_walk_the_input_matrix() {
    let gate = |value: &str| format!("loop:\n  max: 1\n  until: \"true\"\n  gate: {value}");
    type Field<'a> = (&'a str, LifecycleSignal, &'a dyn Fn(&str) -> String);
    let fields: [Field; 4] = [
        ("start", LifecycleSignal::Start, &|value| format!("start: {value}")),
        ("initialize", LifecycleSignal::Initialize, &|value| format!("initialize: {value}")),
        ("cancelled", LifecycleSignal::Cancelled, &|value| format!("cancelled: {value}")),
        ("loop.gate", LifecycleSignal::Loop, &gate),
    ];
    for (property, signal, field) in fields {
        let control = prepare(&field("info('done')")).unwrap_or_else(|error| panic!("{property}: {error:?}"));
        assert_eq!(control.lifecycle.stack(signal).len(), 1, "{property}");
        for (value, at) in [
            ("5", property.to_string()),
            ("[\"info('a')\", 5]", format!("{property}[1]")),
            ("[5, \"info(\"]", format!("{property}[0]")),
            ("''", property.to_string()),
        ] {
            assert_eq!(refused_property(&field(value)), at, "{property}: {value}");
        }
        let empty = prepare(&field("[]")).unwrap_or_else(|error| panic!("{property}: []: {error:?}"));
        assert!(empty.lifecycle.stack(signal).is_empty(), "{property}");
    }
    // An omitted or `null` ordinary event, or an empty dictionary, has no
    // actions.
    for fm in ["title: x", "start: null", "start: {}", "initialize: null"] {
        let prepared = prepare(fm).unwrap_or_else(|error| panic!("`{fm}`: {error:?}"));
        assert!(LifecycleSignal::ALL.iter().all(|signal| prepared.lifecycle.stack(*signal).is_empty()), "`{fm}`");
    }
    // `cancelled: []` opts in; `null` is no stack.
    assert!(prepare("cancelled: []").unwrap().lifecycle.cancelled_declared);
    assert_eq!(refused_property("cancelled: null"), "cancelled");
    // `gate: []` is an explicit empty gate; `null` and `{}` are refused.
    for value in ["null", "{}"] {
        assert_eq!(refused_property(&gate(value)), "loop.gate", "gate: {value}");
    }
    // An explicit branch needs a nonempty list or dictionary.
    for body in ["[]", "{}", "null"] {
        let fm = format!("success:\n  - when: \"true\"\n    then: {body}");
        assert_eq!(refused_property(&fm), "success[0].then", "then: {body}");
    }
    // The other fields that share `stack`: a control and one invalid shape.
    for event in ["blocked", "success", "failure", "finalize"] {
        prepare(&format!("{event}: info('done')")).unwrap_or_else(|error| panic!("{event}: {error:?}"));
        assert_eq!(refused_property(&format!("{event}: \"info(\"")), event);
    }
}
