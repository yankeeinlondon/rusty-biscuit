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
    assert_no_inner_sentence(error, &occurrence);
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

/// The sentences the producing code wrote for its own `Display`: the error's
/// whole text and the message field each variant embeds in it.
fn inner_sentences(error: &CompositionError) -> Vec<String> {
    use CompositionError as E;
    let mut sentences = vec![error.to_string()];
    match error {
        E::LifecycleInvalid { message, .. } | E::LifecycleStackInvalidShape { message, .. }
        | E::LifecycleActionInvalidLongForm { message, .. } | E::LifecycleActionInvalidShortForm { message, .. }
        | E::LifecycleSetInvalidKey { message, .. } | E::LoopInvalid { message, .. } | E::InvalidAction { message, .. }
        | E::LifecyclePrepFailed { message, .. } | E::LifecycleRequeueEnqueueFailed { message, .. }
        | E::LifecycleActionFailed { message, .. } | E::LifecycleWrongArity { message, .. }
        | E::LifecycleInvalidArgs { message, .. } => sentences.push(message.clone()),
        E::LifecycleProxyTargetBootstrapFailed { reason, .. } | E::LifecycleInitializeFailed { reason, .. } => sentences.push(reason.clone()),
        E::RemovedGrammar { replacement, .. } => sentences.push(replacement.clone()),
        _ => {}
    }
    sentences
}

fn strings<'a>(value: &'a serde_json::Value, found: &mut Vec<&'a str>) {
    match value {
        serde_json::Value::String(text) => found.push(text),
        serde_json::Value::Array(items) => items.iter().for_each(|item| strings(item, found)),
        serde_json::Value::Object(map) => map.values().for_each(|item| strings(item, found)),
        _ => {}
    }
}

/// Neither the prepared message nor any `detail` string repeats a sentence
/// the producing code wrote.
#[track_caller]
fn assert_no_inner_sentence(error: &CompositionError, occurrence: &EventOccurrence) {
    let event = occurrence.finished();
    let mut detail = Vec::new();
    strings(occurrence.facts().detail(), &mut detail);
    for sentence in inner_sentences(error).iter().filter(|sentence| sentence.contains(' ')) {
        assert!(!event.message().contains(sentence.as_str()), "the message repeats `{sentence}`:\n{}", event.message());
        assert!(!detail.iter().any(|text| text.contains(sentence.as_str())), "a detail string carries `{sentence}`: {:#}", occurrence.facts().detail());
    }
}

/// The `rule` each real refusal sends and the message its template writes,
/// proven distinct: two causes with different repairs never share either.
#[track_caller]
fn distinct(cases: Vec<(&str, CompositionError)>, code: &str, reason: &str) -> Vec<String> {
    let mut seen = std::collections::BTreeMap::new();
    let mut messages = Vec::new();
    for (rule, error) in cases {
        let occurrence = proven(&error, code, reason);
        assert_eq!(occurrence.facts().detail()["rule"], rule, "{error}: {:#}", occurrence.facts().detail());
        let text = message(&occurrence);
        if let Some(other) = seen.insert(text.clone(), rule) { panic!("`{rule}` and `{other}` share the message:\n{text}"); }
        messages.push(text);
    }
    messages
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
        (CompositionError::LifecycleInvalid { fault: darkmatter::lifecycle::error::ShapeFault::of(darkmatter::lifecycle::error::ShapeRule::LoopType), property: "success".into(), message: "unknown field `speek`".into(), source_file: doc.clone(),
            unknown_field: Some("speek".into()), expected_fields: vec!["say".into(), "info".into()] }, "lifecycle/unknown", "unknown_field"),
        (CompositionError::LifecycleInvalid { fault: darkmatter::lifecycle::error::ShapeFault::of(darkmatter::lifecycle::error::ShapeRule::LoopType), property: "initialize".into(), message: "shell expansion is forbidden in bootstrap frontmatter".into(),
            source_file: doc.clone(), unknown_field: None, expected_fields: Vec::new() }, "lifecycle/invalid-type", "invalid_property"),
        (CompositionError::LifecycleUnknownEffect("success[0].effect".into(), "boing".into()), "lifecycle/unknown", "unknown_effect"),
        (CompositionError::LifecycleUnknownVerb { source_path: doc.clone(), property: "start[0].seet".into(), verb: "seet".into(),
            rewrite: "; did you mean `set`?".into() }, "lifecycle/unknown", "unknown_verb"),
        (CompositionError::LifecycleStackInvalidShape { fault: darkmatter::lifecycle::error::ShapeFault::of(darkmatter::lifecycle::error::ShapeRule::ItemType), source_path: doc.clone(), property: "start[0].then".into(),
            message: "an empty explicit branch".into() }, "lifecycle/invalid-type", "stack_invalid_shape"),
        (CompositionError::LifecycleActionInvalidShortForm { source_path: doc.clone(), property: "start[0]".into(), raw: String::new(),
            message: "action cannot be empty".into() }, "lifecycle/invalid-type", "empty_action"),
        (CompositionError::LifecycleActionInvalidLongForm { fault: darkmatter::lifecycle::error::ShapeFault::of(darkmatter::lifecycle::error::ShapeRule::InvalidValue), source_path: doc.clone(), property: "start[0].shell".into(),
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
        (CompositionError::RemovedGrammar { spelling: Box::new(crate::composition::RemovedSpelling::LoopFailFast), source_path: doc.clone(), path: "loop.fail_fast".into(), removed: "fail_fast".into(),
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
        (CompositionError::LoopInvalid { fault: crate::composition::Fault::of(crate::composition::LoopRule::ConditionMissing), source_path: doc.clone(), property: "loop".into(), message: "`loop` must define either `while` or `until`".into() },
            "lifecycle/invalid-value", "loop_invalid"),
        (CompositionError::LoopRateLimitPolicyNotAccepted { source_path: doc.clone(), property: "tasks[2].loop.on_rate_limit".into(),
            owner: LoopOwner::Group }, "lifecycle/invalid-value", "rate_limit_policy_not_accepted"),
        (CompositionError::InvalidAction { fault: crate::composition::Fault::of(crate::composition::LoopActionRule::ReservedProperty), iteration: 2, action_index: 1, total_actions: 3, message: "`count` is reserved".into() },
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
            message: "the target reported a failure".into(), exit_code: Some(3), snapshot: None, event: Default::default() }, "prep_failed"),
        (CompositionError::LifecycleProxyTargetBootstrapFailed { stage: crate::composition::ProxyBootstrapStage::BootstrapRead, target_path: PathBuf::from("next.md"), source_path: doc.clone(),
            property: "failure[0].proxy".into(), reason: "the staged boot produced no prompt".into() }, "proxy_bootstrap_failed"),
        (CompositionError::LifecycleInitializeFailed { source_path: doc.clone(), reason: "lifecycle initialize failed: boom".into() },
            "initialize_failed"),
        (CompositionError::LifecycleRequeueEnqueueFailed { source_path: doc.clone(), delay: "5m".into(), reason: None,
            message: "the scheduler is unavailable".into() }, "requeue_failed"),
        (CompositionError::LifecycleLoopGateFailed { source_path: doc.clone(), iteration: 3, reason: None }, "loop_gate_failed"),
    ];
    for (error, reason) in cases { proven(&error, "lifecycle/failed", reason); }

    let gate = proven(&CompositionError::LifecycleLoopGateFailed { source_path: doc.clone(), iteration: 3,
        reason: Some("the final state is wrong".into()) }, "lifecycle/failed", "loop_gate_failed");
    assert_eq!(gate.facts().detail()["authored_message"], "the final state is wrong");
    assert!(message(&gate).contains("after pass 3"), "{}", message(&gate));
    assert!(message(&gate).contains("the final state is wrong"), "{}", message(&gate));

    let mut info = LifecycleErrorInfo::from_action_failure("materialize", "the overlay could not be written");
    info.event = Default::default();
    let failed = CompositionError::LifecycleActionFailed { message: "the overlay could not be written".into(), info: Box::new(info), cause: None };
    // A handler receives the wrapper's `info`, which here carries no
    // occurrence, so only the report's record is compared.
    let (occurrence, _) = delivered(&failed, "lifecycle/failed", "action_failed");
    assert_eq!(occurrence.facts().detail(), &json!({"reason": "action_failed", "action": "materialize", "certain": true}));
    assert!(!message(&occurrence).contains("the overlay could not be written"), "{}", message(&occurrence));

    let stages = [(crate::composition::ProxyBootstrapStage::BootstrapRead, "first read"),
        (crate::composition::ProxyBootstrapStage::StabilizedReread, "reread of that document after its `initialize` event")];
    for (stage, words) in stages {
        let error = CompositionError::LifecycleProxyTargetBootstrapFailed { stage, target_path: PathBuf::from("next.md"),
            source_path: doc.clone(), property: "failure[0].proxy".into(), reason: stage.reason().into() };
        let occurrence = proven(&error, "lifecycle/failed", "proxy_bootstrap_failed");
        assert_eq!(occurrence.facts().detail()["stage"], stage.token());
        assert!(message(&occurrence).contains(words), "{}", message(&occurrence));
    }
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
    assert_eq!(occurrence.facts().detail(), &json!({"reason": "action_failed", "action": "materialize"}));
    assert!(!occurrence.finished().message().contains("the overlay could not be written"), "{}", occurrence.finished().message());

    let reserved = LifecycleErrorInfo::from_action_fault("set", "`seq` is reserved and cannot be written by `set`",
        darkmatter::lifecycle::error::ActionFault::ReservedKey { name: "seq".into() });
    let occurrence = reserved.event.occurrence().cloned().unwrap();
    check_occurrence("claudine.lifecycle_action_failure", &occurrence).unwrap();
    assert_eq!(occurrence.facts().detail(),
        &json!({"reason": "action_failed", "action": "set", "action_failure": "reserved_key", "name": "seq"}));
    assert!(occurrence.finished().message().contains("`set` cannot write `seq`"), "{}", occurrence.finished().message());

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

fn lifecycle(frontmatter: serde_json::Value) -> CompositionError {
    crate::composition::lifecycle::parse_lifecycle_config(&frontmatter, std::path::Path::new("doc.md")).expect_err("the lifecycle is refused")
}

fn loop_block(block: serde_json::Value) -> CompositionError {
    let location = crate::composition::LoopLocation::document_root(std::path::Path::new("loop.md"));
    crate::composition::looping::parse_loop_block(&block, LoopOwner::Document, &location).map(|_| ()).expect_err("the loop is refused")
}

/// R1-F2.7: each shape the lifecycle parser refuses reaches the event as the
/// rule it breaks, and the template gives each rule its own repair.
#[test]
fn a_refused_lifecycle_shape_sends_the_rule_it_breaks() {
    let messages = distinct(vec![
        ("stack_type", lifecycle(json!({"start": 7}))),
        ("item_type", lifecycle(json!({"start": [7]}))),
        ("branch_empty", lifecycle(json!({"start": [{"when": "ready", "then": []}]}))),
        ("else_without_then", lifecycle(json!({"start": [{"when": "ready", "info": "x", "else": [{"info": "y"}]}]}))),
        ("when_type", lifecycle(json!({"start": [{"when": 3, "then": [{"info": "x"}]}]}))),
    ], "lifecycle/invalid-type", "stack_invalid_shape");
    assert!(messages[0].contains("a number is written"), "{}", messages[0]);
    assert!(messages[2].contains("`then` is written with no action in it"), "{}", messages[2]);

    let long_form = distinct(vec![
        ("unknown_parameter", lifecycle(json!({"start": [{"info": {"text": "hi", "colour": "red"}}]}))),
    ], "lifecycle/invalid-type", "action_invalid_long_form");
    assert!(long_form[0].contains("- `colour`"), "{}", long_form[0]);
}

/// R1-F2.8: every loop rule is a token with its operands, and no two rules
/// share a message.
#[test]
fn a_refused_loop_sends_the_rule_it_breaks() {
    let messages = distinct(vec![
        ("loop_condition_missing", loop_block(json!({"max": 3}))),
        ("loop_condition_conflict", loop_block(json!({"while": "a", "until": "b"}))),
        ("loop_condition_empty", loop_block(json!({"until": " "}))),
        ("loop_condition_type", loop_block(json!({"until": 4}))),
        ("loop_action_aliases", loop_block(json!({"until": "done", "action": "increment(n)", "actions": []}))),
        ("loop_actions_type", loop_block(json!({"until": "done", "actions": 4}))),
        ("loop_action_type", loop_block(json!({"until": "done", "actions": [4]}))),
        ("loop_action_empty", loop_block(json!({"until": "done", "action": ""}))),
        ("loop_action_syntax", loop_block(json!({"until": "done", "action": "increment n"}))),
        ("loop_action_unknown_op", loop_block(json!({"until": "done", "action": "double(n)"}))),
        ("loop_action_arity", loop_block(json!({"until": "done", "action": "set(n)"}))),
        ("loop_action_missing_field", loop_block(json!({"until": "done", "action": {"op": "set", "prop": "n"}}))),
        ("loop_action_field_type", loop_block(json!({"until": "done", "action": {"op": 3, "prop": "n"}}))),
        ("loop_action_field_empty", loop_block(json!({"until": "done", "action": {"op": "increment", "prop": " "}}))),
        ("loop_max_type", loop_block(json!({"until": "done", "max": "many"}))),
        ("loop_max_zero", loop_block(json!({"until": "done", "max": 0}))),
        ("loop_rate_limit_type", loop_block(json!({"until": "done", "on_rate_limit": 3}))),
        ("loop_rate_limit_value", loop_block(json!({"until": "done", "on_rate_limit": "wait"}))),
        ("loop_unknown_key", loop_block(json!({"until": "done", "untill": "x"}))),
    ], "lifecycle/invalid-value", "loop_invalid");
    assert!(messages[10].contains("`set` was given 1 argument, and it takes 2.") && messages[10].contains("`set(property, value)`"), "{}", messages[10]);
    assert!(messages[18].contains("Did you mean `until`?") && messages[18].contains("- `max`"), "{}", messages[18]);

    let arity = proven(&loop_block(json!({"until": "done", "action": "set(n)"})), "lifecycle/invalid-value", "loop_invalid");
    assert_eq!(arity.facts().detail(), &json!({"reason": "loop_invalid", "property": "loop.action", "rule": "loop_action_arity",
        "subject": "set", "count": 1, "expected_count": 2, "certain": true}));
}

/// R1-F2.10: a removed spelling sends which one it is; only a name that
/// replaces a retired one travels as `replacement`.
#[test]
fn a_removed_spelling_sends_its_rule_and_never_the_replacement_sentence() {
    let doc = std::path::Path::new("doc.md");
    let task = |key: &str, value: serde_json::Value| {
        let map = json!({"name": "t", "shell": "true", key: value});
        crate::composition::sequence::removed::refuse_removed(crate::composition::sequence::removed::RemovedOwner::Task,
            map.as_object().unwrap(), doc, "sequence[0]").expect_err("the key is removed")
    };
    let messages = distinct(vec![
        ("stack", lifecycle(json!({"start": {"stack": [{"info": "x"}]}}))),
        ("say_first", lifecycle(json!({"start": {"say_first": true, "info": "x"}}))),
        ("loop_fail_fast", loop_block(json!({"until": "done", "fail_fast": true}))),
        ("renamed", crate::composition::lifecycle::bindings::removed_loop_grammar(doc, "render".into(), ("_loop_count", "count"))),
        ("sequence_key", task("setup", json!([{"info": "x"}]))),
        ("sequence_key", task("teardown", json!([{"info": "x"}]))),
        ("sequence_key", task("execution", json!("parallel"))),
        ("sequence_key", task("execution", json!("serial"))),
        ("sequence_key", task("fail_fast", json!(true))),
    ], "lifecycle/removed", "removed_grammar");
    assert!(messages[3].contains("Read `loop.count` instead."), "{}", messages[3]);
    assert!(messages[7].contains("sequence: [{name: first, shell: command}]"), "{}", messages[7]);
    assert!(!messages[6].contains("sequence: [{name: first"), "{}", messages[6]);

    let renamed = proven(&crate::composition::lifecycle::bindings::removed_loop_grammar(doc, "render".into(), ("_loop_count", "count")),
        "lifecycle/removed", "removed_grammar");
    assert_eq!(renamed.facts().detail()["replacement"], "loop.count", "a name, not `use …`");
}
