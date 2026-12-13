//! A lifecycle `shell` call through document preparation: its operand
//! resolves once, at approval, to the exact bytes the action runs, and a read
//! with no value then, an operand that is not a string, or a missing value
//! refuses the document before any event runs.

use super::*;
use darkmatter::lifecycle::preflight::collect_lifecycle_shell_audit;

use crate::composition::lifecycle::LifecycleSignal;

/// `stacks` prepared as a document's own frontmatter beside `area: docs`.
fn prepared(stacks: &[(&str, serde_json::Value)]) -> Result<PreparedComposition, CompositionError> {
    let dir = TempDir::new().unwrap();
    let mut frontmatter = vec![("area", json!("docs"))];
    frontmatter.extend(stacks.iter().cloned());
    let source = make_source(&dir, &frontmatter, "Do the work.");
    prepare_direct(&source, PrepareOptions::new(crate::test_support::context_at(dir.path())))
}

fn refused_call(error: CompositionError) -> darkmatter::lifecycle::error::LifecycleCallFailure {
    match error {
        CompositionError::LifecycleCall(failure) => *failure,
        other => panic!("expected a refused lifecycle call, got {other:?}"),
    }
}

#[test]
fn lifecycle_call_form_an_approval_time_shell_call_is_collected_as_exact_bytes() {
    let prepared = prepared(&[("success", json!(["shell('echo ' + area)"]))]).expect("the call resolves");

    assert_eq!(
        first_shell_command(&prepared.lifecycle, LifecycleSignal::Success),
        darkmatter::markdown::compose::expression::Expr::StringLiteral("echo docs".to_string())
    );
    let audit = collect_lifecycle_shell_audit(&prepared.lifecycle, &LifecycleSignal::ALL, Path::new("test.md"));
    assert_eq!(audit.exact_calls, [("echo docs".to_string(), "success[0]".to_string())]);
    assert!(audit.commands.is_empty() && audit.candidates.is_empty(), "a call is never a shape: {audit:?}");
}

#[test]
fn lifecycle_call_form_a_late_read_refuses_a_shell_call_even_in_an_unselected_branch() {
    for (event, stack, property) in [
        ("failure", json!(["shell('echo ' + err.message)"]), "failure[0]"),
        ("success", json!([{ "when": "false", "then": ["shell('echo ' + err.message)"] }]), "success[0].then[0]"),
    ] {
        let failure = refused_call(prepared(&[(event, stack.clone())]).expect_err("a late read"));

        assert_eq!(failure.code(), "lifecycle/not-allowed/shell-call", "{stack}");
        assert_eq!(failure.property, property, "{stack}");
        assert_eq!(failure.facts()["name"], "err.message", "{stack}");
    }
}

#[test]
fn lifecycle_call_form_a_shell_call_whose_operand_is_an_object_is_refused() {
    let failure = refused_call(
        prepared(&[("opts", json!({ "a": 1 })), ("success", json!(["shell(opts)"]))]).expect_err("not a string"),
    );

    assert_eq!(failure.code(), "expression/arguments/invalid-type");
    assert_eq!(failure.property, "success[0]");
    assert_eq!(failure.facts()["arguments"][0]["actual_type"], "object");
}

#[test]
fn lifecycle_call_form_a_shell_call_reading_an_absent_value_is_refused() {
    let error = prepared(&[("success", json!(["shell('echo ' + absent)"]))]).expect_err("a missing value");

    let CompositionError::LifecycleShellResolution { property, .. } = &error else {
        panic!("expected a shell resolution refusal, got {error:?}");
    };
    assert_eq!(property, "success[0]");
    assert!(error.to_string().contains("reads `absent`, which is missing"), "{error}");
}

#[test]
fn lifecycle_call_form_initialize_refuses_a_shell_call() {
    let error = prepared(&[("initialize", json!(["shell('echo ' + area)"]))]).expect_err("initialize is shell-free");

    let CompositionError::LifecycleActionPlacement { property, action, event, .. } = &error else {
        panic!("expected the initialize action ban, got {error:?}");
    };
    assert_eq!((property.as_str(), action.as_str(), event.as_str()), ("initialize[0]", "shell", "initialize"));
}
