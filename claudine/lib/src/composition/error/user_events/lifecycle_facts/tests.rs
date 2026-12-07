//! F2/L1: Claudine's `lifecycle/*` (other than `lifecycle/not-allowed*`) and
//! `loop/*` wrappers send a typed `reason` token and only the facts the
//! `claudine.lifecycle_facts` claim lists, and the shipped templates render
//! them without the fallback or the native message.

use std::path::PathBuf;

use darkmatter::user_events::catalog::EventOccurrence;
use darkmatter::user_events::producer_contracts::check_occurrence;
use serde_json::json;

use crate::composition::lifecycle::context::{LifecycleErrorInfo, LifecycleErrorInfoExt};
use crate::composition::report_diagnostics::{ReportContext, failure_diagnostics};
use crate::composition::{CompositionError, LoopOwner};

const FALLBACK: &str = "The message for this event could not be prepared.";

/// The occurrence a report and a lifecycle handler both receive, proven
/// against the producer index and rendered from its template.
fn proven(error: &CompositionError, code: &str, reason: &str) -> EventOccurrence {
    let (occurrence, record) = delivered(error, code, reason);
    let event = occurrence.finished();
    assert!(!event.message().contains(&error.to_string()), "the native message is quoted: {}", event.message());
    assert_eq!(LifecycleErrorInfo::from_composition_error(error).to_value()["detail"], serde_json::to_value(&record).unwrap()["detail"]);
    occurrence
}

/// The report's occurrence, proven and rendered, without [`proven`]'s
/// native-message and lifecycle checks.
fn delivered(error: &CompositionError, code: &str, reason: &str) -> (EventOccurrence, darkmatter::findings::Diagnostic) {
    let record = failure_diagnostics(error, &ReportContext::default()).remove(0);
    let occurrence = record.event.occurrence().cloned().unwrap_or_else(|| panic!("{error:?} has no occurrence"));
    assert_eq!(occurrence.facts().classification.as_str(), code, "{error:?}");
    assert_eq!(occurrence.facts().detail()["reason"], reason, "{error:?}: {:#}", occurrence.facts().detail());
    check_occurrence("claudine.lifecycle_facts", &occurrence).unwrap_or_else(|mismatch| panic!("{error:?}: {mismatch}"));
    let event = occurrence.finished();
    assert_ne!(event.title(), code, "the title fell back to the bare code: {:#?}", event.facts());
    assert_ne!(event.message(), FALLBACK, "{error:?}: {:#?}", event.facts());
    (occurrence, record)
}

fn message(occurrence: &EventOccurrence) -> String {
    occurrence.finished().message().to_string()
}

#[test]
fn grammar_wrappers_send_their_tokens_and_operands() {
    let doc = PathBuf::from("doc.md");
    let cases = [
        (CompositionError::LifecycleSayConflict("success[0]".into()), "lifecycle/conflict", "say_conflict"),
        (CompositionError::LifecycleMultipleLifecycleActions { source_path: doc.clone(), property: "start[0]".into() },
            "lifecycle/conflict", "multiple_flow_controls"),
        (CompositionError::LifecycleInvalid { property: "success".into(), message: "unknown field `speek`".into(), source_file: doc.clone(),
            unknown_field: Some("speek".into()), expected_fields: vec!["say".into(), "info".into()] }, "lifecycle/unknown", "unknown_field"),
        (CompositionError::LifecycleInvalid { property: "initialize".into(), message: "shell expansion is forbidden in bootstrap frontmatter".into(),
            source_file: doc.clone(), unknown_field: None, expected_fields: Vec::new() }, "lifecycle/invalid-type", "invalid_property"),
        (CompositionError::LifecycleUnknownEffect("success[0].effect".into(), "boing".into()), "lifecycle/unknown", "unknown_effect"),
        (CompositionError::LifecycleUnknownVerb { source_path: doc.clone(), property: "start[0].seet".into(), verb: "seet".into(),
            rewrite: "; did you mean `set`?".into() }, "lifecycle/unknown", "unknown_verb"),
        (CompositionError::LifecycleStackInvalidShape { source_path: doc.clone(), property: "start[0].then".into(),
            message: "an empty explicit branch".into() }, "lifecycle/invalid-type", "stack_invalid_shape"),
        (CompositionError::LifecycleActionInvalidShortForm { source_path: doc.clone(), property: "start[0]".into(), raw: String::new(),
            message: "action cannot be empty".into() }, "lifecycle/invalid-type", "empty_action"),
        (CompositionError::LifecycleActionInvalidLongForm { source_path: doc.clone(), property: "start[0].shell".into(),
            action: "shell".into(), message: "unknown parameter `cmd`".into(), source: None }, "lifecycle/invalid-type", "action_invalid_long_form"),
        (CompositionError::LifecycleObjectDataThroughInterpolationPositional { source_path: doc.clone(), property: "start[0].info".into(),
            verb: "info".into() }, "lifecycle/invalid-type", "object_data_positional"),
        (CompositionError::LifecycleObjectDataThroughInterpolationParameter { source_path: doc.clone(), property: "start[0].notify".into(),
            verb: "notify".into(), param: "text".into() }, "lifecycle/invalid-type", "object_data_parameter"),
        (CompositionError::LifecycleSetNotMapping { source_path: doc.clone(), property: "start[0]".into(), path: "set".into(),
            actual: "number".into() }, "lifecycle/invalid-type", "set_not_mapping"),
        (CompositionError::LifecycleWithNotMapping { source_path: doc.clone(), property: "failure[0].retry".into(), path: "with".into(),
            actual: "string".into() }, "lifecycle/invalid-type", "with_not_mapping"),
        (CompositionError::LifecycleSetInvalidKey { source_path: doc.clone(), property: "start[0]".into(), path: "set".into(),
            key: String::new(), message: "destination keys must not be empty".into() }, "lifecycle/invalid-value", "set_empty_key"),
        (CompositionError::LifecycleSetInvalidKey { source_path: doc.clone(), property: "start[0]".into(), path: "set".into(),
            key: "{{ name }}".into(), message: "destination keys must be literal".into() }, "lifecycle/invalid-value", "set_dynamic_key"),
        (CompositionError::RemovedGrammar { source_path: doc.clone(), path: "loop.fail_fast".into(), removed: "fail_fast".into(),
            replacement: "a loop has no `fail_fast`".into(), site: None }, "lifecycle/removed", "removed_grammar"),
        (CompositionError::LifecycleSetPositionalRemoved { source_path: doc.clone(), property: "start[0]".into(), path: "set".into() },
            "lifecycle/removed", "set_positional_removed"),
        (CompositionError::LifecycleShortFormRemoved { source_path: doc.clone(), property: "start[0]".into(), raw: "info(\"hi\")".into(),
            rewrite: "- info: \"hi\"".into() }, "lifecycle/removed", "short_form_removed"),
        (CompositionError::LifecycleRenamedEvent { source_path: doc.clone(), authored: "composed".into(), replacement: "start".into() },
            "lifecycle/removed", "renamed_event"),
    ];
    for (error, code, reason) in cases {
        proven(&error, code, reason);
    }

    let unknown = proven(&CompositionError::LifecycleUnknownVerb { source_path: doc.clone(), property: "start[0].seet".into(),
        verb: "seet".into(), rewrite: String::new() }, "lifecycle/unknown", "unknown_verb");
    assert_eq!(unknown.facts().detail()["suggestion"], "set");
    assert!(message(&unknown).contains("Did you mean `set`?"), "{}", message(&unknown));
    assert_eq!(unknown.facts().location.as_ref().unwrap().file, "doc.md");

    let set = proven(&CompositionError::LifecycleSetNotMapping { source_path: doc, property: "start[0]".into(), path: "set".into(),
        actual: "number".into() }, "lifecycle/invalid-type", "set_not_mapping");
    assert_eq!(set.facts().detail()["property"], "start[0].set");
}

#[test]
fn loop_wrappers_send_their_operands_and_budget() {
    let doc = PathBuf::from("loop.md");
    let cases = [
        (CompositionError::LifecycleCancellationRecovery { source_path: doc.clone(), action: "retry".into() },
            "lifecycle/invalid-value", "cancellation_recovery"),
        (CompositionError::LoopInvalid { source_path: doc.clone(), property: "loop".into(), message: "`loop` must define either `while` or `until`".into() },
            "lifecycle/invalid-value", "loop_invalid"),
        (CompositionError::LoopRateLimitPolicyNotAccepted { source_path: doc.clone(), property: "tasks[2].loop.on_rate_limit".into(),
            owner: LoopOwner::Group }, "lifecycle/invalid-value", "rate_limit_policy_not_accepted"),
        (CompositionError::InvalidAction { iteration: 2, action_index: 1, total_actions: 3, message: "`count` is reserved".into() },
            "lifecycle/invalid-value", "invalid_loop_action"),
    ];
    for (error, code, reason) in cases {
        proven(&error, code, reason);
    }

    let exceeded = proven(&CompositionError::LoopLimitExceeded { cap: 5, prompt_path: doc.clone(), iteration: 5 },
        "loop/never-ends", "loop_limit_exceeded");
    assert_eq!((exceeded.facts().detail()["limit"].clone(), exceeded.facts().detail()["iteration"].clone()), (json!(5), json!(5)));
    assert_eq!(exceeded.finished().title(), "Loop Reached Its Iteration Limit: 5");
    assert_eq!(exceeded.facts().location.as_ref().unwrap().file, "loop.md");

    let owner = proven(&CompositionError::LoopRateLimitPolicyNotAccepted { source_path: doc, property: "loop.on_rate_limit".into(),
        owner: LoopOwner::Sequence }, "lifecycle/invalid-value", "rate_limit_policy_not_accepted");
    assert!(message(&owner).contains("on a sequence loop"), "{}", message(&owner));
}

#[test]
fn failure_wrappers_name_the_step_and_keep_authored_text_apart() {
    let doc = PathBuf::from("doc.md");
    let cases = [
        (CompositionError::LifecyclePrepFailed { source_path: doc.clone(), property: "initialize[0].prep".into(), target: "setup.md".into(),
            message: "the target reported a failure".into(), snapshot: None, event: Default::default() }, "prep_failed"),
        (CompositionError::LifecycleProxyTargetBootstrapFailed { target_path: PathBuf::from("next.md"), source_path: doc.clone(),
            property: "failure[0].proxy".into(), reason: "the staged boot produced no prompt".into() }, "proxy_bootstrap_failed"),
        (CompositionError::LifecycleInitializeFailed { source_path: doc.clone(), reason: "lifecycle initialize failed: boom".into() },
            "initialize_failed"),
        (CompositionError::LifecycleRequeueEnqueueFailed { source_path: doc.clone(), delay: "5m".into(), reason: None,
            message: "the scheduler is unavailable".into() }, "requeue_failed"),
        (CompositionError::LifecycleLoopGateFailed { source_path: doc.clone(), iteration: 3, reason: None }, "loop_gate_failed"),
    ];
    for (error, reason) in cases {
        proven(&error, "lifecycle/failed", reason);
    }

    let gate = proven(&CompositionError::LifecycleLoopGateFailed { source_path: doc.clone(), iteration: 3,
        reason: Some("the final state is wrong".into()) }, "lifecycle/failed", "loop_gate_failed");
    assert_eq!(gate.facts().detail()["authored_message"], "the final state is wrong");
    assert!(message(&gate).contains("after pass 3"), "{}", message(&gate));
    assert!(message(&gate).contains("the final state is wrong"), "{}", message(&gate));

    let mut info = LifecycleErrorInfo::from_action_failure("materialize", "the overlay could not be written");
    info.event = Default::default();
    let failed = CompositionError::LifecycleActionFailed { message: "the overlay could not be written".into(), info: Box::new(info), cause: None };
    // This wrapper's `Display` is the runtime's account itself, which the
    // template quotes as `description`; a handler receives the wrapper's
    // `info`, which here carries no occurrence.
    let (failed, _) = delivered(&failed, "lifecycle/failed", "action_failed");
    assert_eq!(failed.facts().detail()["action"], "materialize");
}

#[test]
fn a_failed_edit_keeps_the_editor_failure_as_its_cause() {
    let error = CompositionError::LifecycleEditFailed {
        source_path: PathBuf::from("doc.md"), property: "start[0].edit".into(), target: PathBuf::from("notes/target.md"),
        error: Box::new(darkmatter::editor::EditError::Io {
            operation: "create", path: PathBuf::from("notes/target.md"),
            source: std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied"),
        }),
    };
    let occurrence = proven(&error, "lifecycle/failed", "edit_failed");
    assert_eq!(occurrence.facts().detail()["target"], "notes/target.md");
    let event = occurrence.finished();
    let cause = event.cause.as_ref().expect("the editor failure is the immediate cause");
    assert_eq!(cause.facts().classification.as_str(), "system/file/not-writable");
    assert!(occurrence.facts().detail().get("description").is_none(), "the cause carries the failure");
}

#[test]
fn action_failures_and_authored_errors_publish_their_own_words() {
    let failure = LifecycleErrorInfo::from_action_failure("materialize", "the overlay could not be written");
    let occurrence = failure.event.occurrence().cloned().unwrap();
    assert_eq!(occurrence.facts().classification.as_str(), "lifecycle/failed");
    assert_eq!(occurrence.facts().detail()["reason"], "action_failed");
    check_occurrence("claudine.lifecycle_action_failure", &occurrence).unwrap();
    assert_ne!(occurrence.finished().message(), FALLBACK);

    let authored = LifecycleErrorInfo::from_explicit_error(None, Some("the release notes are missing"), "unused");
    assert_eq!(authored.msg, "the release notes are missing");
    let occurrence = authored.event.occurrence().cloned().unwrap();
    assert_eq!(occurrence.facts().detail()["reason"], "authored_error");
    assert_eq!(occurrence.facts().detail()["authored_message"], "the release notes are missing");
    assert_eq!(occurrence.facts().app, darkmatter::user_events::EventApp::Claudine);
    check_occurrence("claudine.lifecycle_action_failure", &occurrence).unwrap();
    assert!(occurrence.finished().message().contains("the release notes are missing"));

    let reasonless = LifecycleErrorInfo::from_explicit_error(Some("start"), None, "lifecycle start error");
    assert_eq!(reasonless.msg, "lifecycle start error", "the host's wording stays the legacy message");
    let occurrence = reasonless.event.occurrence().cloned().unwrap();
    assert!(occurrence.facts().detail().get("authored_message").is_none(), "a reasonless error authored no text");
    assert_eq!(occurrence.facts().detail()["event"], "start");
    check_occurrence("claudine.lifecycle_action_failure", &occurrence).unwrap();
    assert!(occurrence.finished().message().contains("The document's start event raised an `error`"), "{}", occurrence.finished().message());
    assert!(!occurrence.finished().message().contains("lifecycle start error"), "{}", occurrence.finished().message());
}
