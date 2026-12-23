//! A lifecycle `shell` call runs only the bytes approval resolved for it, so
//! only an exact approval of those bytes admits it: a mapping's shape that
//! resolves to the same text never accounts for the call, in a closed or an
//! open approval.

use super::*;
use darkmatter::markdown::compose::shell_expansion::template::{ShellPreApprovals, TemplateShape};

/// A mapping `shell` and a `shell` call resolving to the same text,
/// `echo docs`, stamped as preparation stamps them.
fn mapping_and_call() -> (LifecycleConfig, TemplateShape) {
    let frontmatter = serde_json::json!({
        "area": "docs",
        "start": [{ "shell": "echo {{ area }}" }],
        "success": ["shell('echo ' + area)"],
    });
    let source = Path::new("<test>");
    let mut lifecycle = crate::composition::lifecycle::parse_lifecycle_config(&frontmatter, source).unwrap();
    resolve_lifecycle_shell_commands(
        &mut lifecycle,
        &frontmatter,
        &ComposeContext::capture_minimal(),
        source,
        crate::test_support::process_context(),
        None,
        crate::composition::lifecycle::bindings::EnclosingLoop::Outside,
        None,
    )
    .expect("both commands resolve at approval");
    let audit = collect_lifecycle_shell_audit(&lifecycle, &LifecycleSignal::ALL, source);
    assert_eq!(audit.exact_calls, [("echo docs".to_string(), "success[0]".to_string())]);
    let [candidate] = audit.candidates.as_slice() else { panic!("the mapping is one site: {audit:?}") };
    assert_eq!(candidate.resolved.as_deref(), Some(&["echo docs".to_string()][..]), "the same text");
    (lifecycle, candidate.shape().expect("the mapping has a shape"))
}

#[test]
fn lifecycle_call_form_closed_approvals_need_the_call_bytes_not_the_mapping_shape() {
    let (lifecycle, shape) = mapping_and_call();
    let mut approvals = ShellPreApprovals::new();
    approvals.insert_template(shape);
    let closed = |approvals: &ShellPreApprovals| ShellApprovalOptions {
        closed_approvals: Some(approvals.clone()),
        ..Default::default()
    };

    let error = resolve_lifecycle_shell_approvals(&lifecycle, Path::new("<test>"), &LifecycleSignal::ALL, &closed(&approvals))
        .expect_err("the shape does not account for the call");
    let CompositionError::SequenceShellResolution { command, message, approval_closed, .. } = &error else {
        panic!("expected a closed-approval refusal, got {error:?}");
    };
    assert_eq!(command, "echo docs");
    assert!(*approval_closed);
    assert_eq!(message, "introduced an unapproved command after sequence approval closed");

    approvals.insert_exact("echo docs");
    resolve_lifecycle_shell_approvals(&lifecycle, Path::new("<test>"), &LifecycleSignal::ALL, &closed(&approvals))
        .expect("the call's exact bytes are approved");
}

#[test]
fn lifecycle_call_form_open_approval_decides_the_call_bytes_exactly() {
    let (lifecycle, shape) = mapping_and_call();
    let template_rule = format!("template {}", shape.canonical_text());

    // The template rule approves the mapping by its shape; the call's bytes
    // are still decided on their own, and nothing approves them.
    let dir = tempfile::TempDir::new().unwrap();
    let error = resolve_lifecycle_shell_approvals(
        &lifecycle,
        Path::new("<test>"),
        &LifecycleSignal::ALL,
        &template_options_with(&dir, &[template_rule.as_str()], None),
    )
    .expect_err("the call's bytes need an exact decision");
    let CompositionError::ShellApprovalUnavailable { command, failure: ShellApprovalFailure::NoHandler, .. } = &error else {
        panic!("expected a refusal naming the call's bytes, got {error:?}");
    };
    assert_eq!(command, "echo docs");

    let dir = tempfile::TempDir::new().unwrap();
    let result = resolve_lifecycle_shell_approvals(
        &lifecycle,
        Path::new("<test>"),
        &LifecycleSignal::ALL,
        &template_options_with(&dir, &[template_rule.as_str(), "exact echo docs"], None),
    )
    .expect("an exact rule approves the call");
    assert!(result.approved_commands.contains_exact("echo docs"));
}
