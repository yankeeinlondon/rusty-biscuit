//! F2/L1: the real Darkmatter producers of `lifecycle/*` (other than `lifecycle/not-allowed*`) and `loop/*` send a typed
//! `reason` token and only the facts their producer index claims, and the
//! shipped templates render them without the fallback message.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use darkmatter::findings::{Diagnostic, Severity};
use darkmatter::lifecycle::error::{LifecycleError, LifecycleExprError, RemovedRule, ShapeFault, ShapeRule};
use darkmatter::lifecycle::executor::LifecycleRunFailure;
use darkmatter::lifecycle::{LifecycleErrorInfo, LifecycleEvaluationReason, md_host};
use darkmatter::markdown::compose::report_diagnostics::error_diagnostics;
use darkmatter::user_events::catalog::EventOccurrence;
use darkmatter::user_events::producer_contracts::check_occurrence;
use darkmatter::user_events::{UserEvent, execution};
use serde_json::{Value, json};

const FALLBACK: &str = "The message for this event could not be prepared.";

/// The finished event, proven to come from the selected template.
fn rendered(occurrence: &EventOccurrence) -> Arc<UserEvent> {
    let event = occurrence.finished();
    assert_ne!(event.title(), event.facts().classification.as_str(), "the title fell back to the bare code");
    assert_ne!(event.message(), FALLBACK, "{:#?}", event.facts());
    event
}

/// `occurrence`, checked against `producer`'s claim, with its code and
/// token; the rendered message never quotes `native`.
fn proven(producer: &str, occurrence: &EventOccurrence, code: &str, reason: &str, native: &str) -> (Vec<String>, Arc<UserEvent>) {
    assert_eq!(occurrence.facts().classification.as_str(), code, "{native}");
    let detail = occurrence.facts().detail();
    assert_eq!(detail["reason"], reason, "{native}: {detail:#?}");
    let paths = check_occurrence(producer, occurrence).unwrap_or_else(|mismatch| panic!("{native}: {mismatch}"));
    let event = rendered(occurrence);
    assert!(native.is_empty() || !event.message().contains(native), "the native message is quoted: {}", event.message());
    (paths, event)
}

/// Project `error` through the lifecycle grammar producer.
fn grammar(error: &LifecycleError) -> EventOccurrence {
    let mut record = Diagnostic::projected("dm.lifecycle.failure", Severity::Error, error.to_string(), None);
    execution::lifecycle_error(&mut record, error);
    record.event.occurrence().cloned().unwrap_or_else(|| panic!("{error} has no occurrence"))
}

fn parse_failure(input: Value) -> (EventOccurrence, String) {
    let error = md_host::parse_lifecycle(&input, Path::new("doc.md"), None).unwrap_err();
    let records = error_diagnostics(&error);
    let occurrence = records[0].event.occurrence().cloned().unwrap_or_else(|| panic!("{input}: {error} has no occurrence"));
    (occurrence, error.to_string())
}

#[test]
fn the_lifecycle_parser_sends_a_token_for_each_grammar_verdict() {
    let cases = [
        (json!({"composed": [{"stop": true, "error": "no"}]}), "lifecycle/conflict", "multiple_flow_controls"),
        (json!({"composed": {"stack": []}}), "lifecycle/removed", "removed_grammar"),
        (json!({"composed": [{"set": 3}]}), "lifecycle/invalid-type", "set_not_mapping"),
    ];
    for (input, code, reason) in cases {
        let (occurrence, native) = parse_failure(input.clone());
        let (paths, _) = proven("darkmatter.lifecycle_grammar", &occurrence, code, reason, &native);
        assert!(paths.iter().any(|path| path == "property"), "{input}: {paths:?}");
        assert_eq!(occurrence.facts().location.as_ref().unwrap().file, "doc.md", "{input}");
    }
}

/// A lifecycle call the parser refuses reaches the public record under the
/// code of what is wrong with it, with the call's typed facts: the action's
/// property and event, and `mapping_options` only for a verb whose mapping
/// form takes options a call cannot pass.
#[test]
fn the_lifecycle_parser_classifies_each_call_refusal() {
    let cases = [
        (json!({"composed": ["info(\"hi\""]}), "expression/malformed", "parse"),
        (json!({"composed": ["info('a') + 1"]}), "lifecycle/invalid-value/call-shape", "call_shape"),
        (json!({"composed": ["info()"]}), "expression/arguments/missing", "arity"),
        (json!({"composed": ["error('a', 'b')"]}), "expression/arguments/too-many", "arity"),
        (json!({"composed": ["shell('echo', 1)"]}), "expression/arguments/too-many", "arity"),
        (json!({"composed": ["shell(5)"]}), "expression/arguments/invalid-type", "type"),
        (json!({"composed": ["set(key, 1)"]}), "lifecycle/invalid-value/set-destination", "set_destination"),
    ];
    for (input, code, reason) in cases {
        let (occurrence, native) = parse_failure(input.clone());
        let (paths, event) = proven("darkmatter.lifecycle_call", &occurrence, code, reason, &native);
        assert!(paths.iter().any(|path| path == "property"), "{input}: {paths:?}");
        let detail = occurrence.facts().detail();
        assert_eq!((detail["property"].as_str(), detail["event"].as_str()), (Some("composed[0]"), Some("composed")), "{input}");
        assert_eq!(occurrence.facts().location.as_ref().unwrap().file, "doc.md", "{input}");
        assert!(event.message().contains("`composed`"), "{input}: the message names the event: {}", event.message());
        let shell = input["composed"][0].as_str().unwrap().starts_with("shell('echo'");
        assert_eq!(detail.get("mapping_options").is_some(), shell, "{input}: {detail:#}");
    }
    let (occurrence, _) = parse_failure(json!({"composed": ["shell('echo', 1)"]}));
    let event = rendered(&occurrence);
    assert_eq!(occurrence.facts().detail()["mapping_options"], json!(["on_error"]));
    assert!(event.message().contains("- `on_error`") && event.message().contains("`- shell: { on_error: … }`"), "{}", event.message());
    let (occurrence, _) = parse_failure(json!({"composed": ["set(key, 1)"]}));
    assert_eq!(occurrence.facts().detail()["action"], "set");
}

/// An ordinary expression call with too many arguments keeps its record:
/// no lifecycle `event` and no `mapping_options`, and the mapping advice
/// does not render.
#[test]
fn an_ordinary_too_many_call_omits_the_lifecycle_call_facts() {
    use darkmatter::markdown::compose::expression::ExpressionError;
    use darkmatter::markdown::compose::expression::call_binding::{CallBindingError, CandidateFailure, SignatureProblem};
    let too_many = CallBindingError::Arity { function: "lower".into(), supplied: 2, candidates: vec![CandidateFailure {
        signature: "lower(text: string): string".into(), problem: SignatureProblem::Arity { min: 1, max: Some(1), supplied: 2 } }] };
    let records = error_diagnostics(&ExpressionError::Call(Box::new(too_many)));
    let occurrence = records.iter().find_map(|record| record.event.occurrence().cloned()).expect("the call is classified");
    assert_eq!(occurrence.facts().classification.as_str(), "expression/arguments/too-many");
    let detail = occurrence.facts().detail();
    assert!(detail.get("mapping_options").is_none() && detail.get("event").is_none(), "{detail:#}");
    let event = rendered(&occurrence);
    assert!(!event.message().contains("mapping form") && !event.message().contains("lifecycle action"), "{}", event.message());
}

/// A `shell` call whose command reads a late value is classified as
/// `lifecycle/not-allowed/shell-call` with the refused read as its cause,
/// which carries no cause of its own.
#[test]
fn a_late_bound_shell_call_keeps_the_refused_read_as_its_cause() {
    use darkmatter::lifecycle::error::{LifecycleCallFailure, LifecycleCallFailureKind};
    use darkmatter::markdown::compose::expression::binding::{ScopeId, UnavailabilityReason, UnavailableBinding};
    let read = UnavailableBinding {
        root: "seq".into(), path: "seq.index".into(), scope: ScopeId::new("start"),
        reason: UnavailabilityReason::new("execution_dependent"), span: None,
    };
    let failure = LifecycleCallFailure {
        source_path: PathBuf::from("doc.md"), property: "start[0]".into(), event: "start".into(),
        authored: "shell('echo ' + seq.index)".into(), span: Some(15..24),
        kind: LifecycleCallFailureKind::LateBoundShell { read: Box::new(read) },
    };
    let occurrence = grammar(&LifecycleError::Call(Box::new(failure)));
    let (paths, event) = proven("darkmatter.lifecycle_call", &occurrence, "lifecycle/not-allowed/shell-call", "late_bound_shell_call", "");
    assert_eq!(paths.len(), 6, "{paths:?}");
    let detail = occurrence.facts().detail();
    assert_eq!((detail["action"].as_str(), detail["event"].as_str(), detail["name"].as_str()), (Some("shell"), Some("start"), Some("seq.index")));
    let cause = occurrence.cause().expect("the refused read is the cause");
    assert_eq!(cause.facts().classification.as_str(), "expression/not-allowed");
    assert_eq!(cause.facts().detail()["reason"], "unavailable_global");
    assert!(cause.cause().is_none(), "the cause has no cause of its own");
    assert!(event.message().contains("`seq.index`") && event.message().contains("- shell:"), "{}", event.message());
}

/// Each refusal reaches the public record as its rule token and operands;
/// two causes under one `reason` send different facts and read differently,
/// and no sentence the parser wrote for `Display` travels with them.
#[test]
fn the_lifecycle_parser_sends_the_broken_rule_and_its_operands() {
    let cases = [
        (json!({"composed": 42}), "darkmatter.lifecycle_grammar", "lifecycle/invalid-type", "stack_invalid_shape",
            json!({"rule": "stack_type", "actual_type": "number"}), "a number is written"),
        (json!({"composed": [42]}), "darkmatter.lifecycle_grammar", "lifecycle/invalid-type", "stack_invalid_shape",
            json!({"rule": "item_type", "actual_type": "number"}), "A list item must be a verb name or a dictionary"),
        (json!({"composed": [{"then": [{"info": "a"}]}]}), "darkmatter.lifecycle_grammar", "lifecycle/invalid-type", "stack_invalid_shape",
            json!({"rule": "branch_without_when", "subject": "then"}), "has no `when`"),
        (json!({"composed": [{"when": "true", "then": []}]}), "darkmatter.lifecycle_grammar", "lifecycle/invalid-type", "stack_invalid_shape",
            json!({"rule": "branch_empty", "subject": "then"}), "with no action in it"),
        (json!({"composed": [{"info": {"text": "a", "bogus": "b"}}]}), "darkmatter.lifecycle_grammar", "lifecycle/invalid-type",
            "action_invalid_long_form", json!({"rule": "unknown_parameter", "parameters": ["bogus"], "action": "info"}), "- `bogus`"),
        (json!({"composed": [{"info": {}}]}), "darkmatter.lifecycle_grammar", "lifecycle/invalid-type", "action_invalid_long_form",
            json!({"rule": "missing_parameter", "parameters": ["text"], "action": "info"}), "- `text`"),
        (json!({"composed": {"action": "info"}}), "darkmatter.lifecycle_grammar", "lifecycle/removed", "removed_grammar",
            json!({"rule": "action_verb", "action": "info", "name": "action"}), "Write the verb as the key, as `- info: …`"),
        (json!({"composed": {"say_first": "hi"}}), "darkmatter.lifecycle_grammar", "lifecycle/removed", "removed_grammar",
            json!({"rule": "say_first", "name": "say_first"}), "Use `say`"),
        (json!({"composed": [{"info": ["a", "b"]}]}), "darkmatter.expression_lifecycle", "expression/arguments/invalid-value", "wrong_arity",
            json!({"rule": "arity", "count": 2, "action": "info"}), "was given 2 arguments"),
    ];
    let mut messages = std::collections::BTreeSet::new();
    for (input, producer, code, reason, facts, wording) in cases {
        let error = md_host::parse_lifecycle(&input, Path::new("doc.md"), None).unwrap_err();
        let records = error_diagnostics(&error);
        let occurrence = records[0].event.occurrence().cloned().unwrap_or_else(|| panic!("{input}: {error} has no occurrence"));
        let (_, event) = proven(producer, &occurrence, code, reason, &error.to_string());
        let detail = occurrence.facts().detail();
        for (name, fact) in facts.as_object().unwrap() { assert_eq!(&detail[name], fact, "{input}: {name} in {detail:#}"); }
        assert!(detail.get("description").is_none() && detail.get("parser_message").is_none(), "{input}: {detail:#}");
        assert!(event.message().contains(wording), "{input}: {}", event.message());
        crate::user_event_sentences::assert_no_inner_sentence(&error, &occurrence, &[inner_message(&error)]);
        assert!(messages.insert(event.message().to_string()), "{input}: two causes share one message");
    }
}

/// The sentence a grammar variant wrote for its own `Display`.
fn inner_message(error: &LifecycleError) -> &str {
    match error {
        LifecycleError::LifecycleInvalid { message, .. } | LifecycleError::LifecycleStackInvalidShape { message, .. }
        | LifecycleError::LifecycleActionInvalidLongForm { message, .. } | LifecycleError::LifecycleWrongArity { message, .. }
        | LifecycleError::LifecycleInvalidArgs { message, .. } => message,
        LifecycleError::RemovedGrammar { replacement, .. } => replacement,
        _ => "",
    }
}

#[test]
fn every_lifecycle_grammar_variant_supplies_only_its_claimed_facts() {
    let doc = PathBuf::from("doc.md");
    let cases = [
        (LifecycleError::LifecycleInvalid { property: "success".into(), message: "unknown field `speek`".into(), source_file: doc.clone().into(),
            unknown_field: Some("speek".into()), expected_fields: vec!["say".into(), "info".into()], fault: ShapeFault::of(ShapeRule::LoopType) }, "lifecycle/unknown", "unknown_field"),
        (LifecycleError::LifecycleInvalid { property: "loop".into(), message: "`loop` must be an object, got string".into(),
            source_file: doc.clone().into(), unknown_field: None, expected_fields: Vec::new(), fault: ShapeFault::of(ShapeRule::LoopType).actual_type("string") }, "lifecycle/invalid-value", "invalid_property"),
        (LifecycleError::LifecycleSayConflict("success[0]".into()), "lifecycle/conflict", "say_conflict"),
        (LifecycleError::LifecycleUnknownEffect("success[0].effect".into(), "boing".into()), "lifecycle/unknown", "unknown_effect"),
        (LifecycleError::LifecycleUnknownVerb { source_path: doc.clone().into(), property: "start[0].seet".into(), verb: "seet".into(),
            rewrite: "; did you mean `set`?".into() }, "lifecycle/unknown", "unknown_verb"),
        (LifecycleError::RemovedGrammar { source_path: doc.clone().into(), path: "start.stack".into(), removed: "stack".into(),
            replacement: "write the event as an ordered list of actions".into(), rule: RemovedRule::Stack, action: None }, "lifecycle/removed", "removed_grammar"),
        (LifecycleError::LifecycleStackInvalidShape { source_path: doc.clone().into(), property: "start[0].then".into(),
            message: "an empty explicit branch".into(), fault: ShapeFault::of(ShapeRule::BranchEmpty).name("then") }, "lifecycle/invalid-type", "stack_invalid_shape"),
        (LifecycleError::LifecycleActionInvalidShortForm { source_path: doc.clone().into(), property: "start[0]".into(), raw: String::new(),
            message: "action cannot be empty".into() }, "lifecycle/invalid-value", "empty_action"),
        (LifecycleError::LifecycleActionInvalidLongForm { source_path: doc.clone().into(), property: "start[0].shell".into(),
            action: "shell".into(), message: "unknown parameter `cmd`".into(), fault: ShapeFault::of(ShapeRule::UnknownParameter).names(["cmd"]), source: None }, "lifecycle/invalid-type", "action_invalid_long_form"),
        (LifecycleError::LifecycleObjectDataThroughInterpolationPositional { source_path: doc.clone().into(), property: "start[0].info".into(),
            verb: "info".into() }, "lifecycle/invalid-type", "object_data_positional"),
        (LifecycleError::LifecycleObjectDataThroughInterpolationParameter { source_path: doc.clone().into(), property: "start[0].notify".into(),
            verb: "notify".into(), param: "text".into() }, "lifecycle/invalid-type", "object_data_parameter"),
        (LifecycleError::LifecycleSetPositionalRemoved { source_path: doc.clone().into(), property: "start[0]".into(), path: "set".into() },
            "lifecycle/removed", "set_positional_removed"),
        (LifecycleError::LifecycleSetNotMapping { source_path: doc.clone().into(), property: "start[0]".into(), path: "set".into(),
            actual: "number".into() }, "lifecycle/invalid-type", "set_not_mapping"),
        (LifecycleError::LifecycleSetInvalidKey { source_path: doc.clone().into(), property: "start[0]".into(), path: "set".into(),
            key: String::new(), message: "destination keys must not be empty".into() }, "lifecycle/invalid-value", "set_empty_key"),
        (LifecycleError::LifecycleSetInvalidKey { source_path: doc.clone().into(), property: "start[0]".into(), path: "set".into(),
            key: "{{ name }}".into(), message: "destination keys must be literal".into() }, "lifecycle/invalid-value", "set_dynamic_key"),
        (LifecycleError::LifecycleWithNotMapping { source_path: doc.clone().into(), property: "failure[0].retry".into(), path: "with".into(),
            actual: "string".into() }, "lifecycle/invalid-type", "with_not_mapping"),
        (LifecycleError::LifecycleWithWholeMapping { source_path: doc.clone().into(), property: "failure[0].retry".into(), path: "with".into(),
            raw: "{{ payload }}".into() }, "lifecycle/invalid-value", "with_whole_mapping"),
        (LifecycleError::LifecycleWithDynamicKey { source_path: doc.clone().into(), property: "failure[0].retry".into(), path: "with".into(),
            key: "{{ name }}".into() }, "lifecycle/invalid-value", "with_dynamic_key"),
        (LifecycleError::LifecycleRenamedEvent { source_path: doc.clone().into(), authored: "composed".into(), replacement: "start".into() },
            "lifecycle/removed", "renamed_event"),
        (LifecycleError::LifecycleMultipleLifecycleActions { source_path: doc.clone().into(), property: "start[0]".into() },
            "lifecycle/conflict", "multiple_flow_controls"),
    ];
    for (error, code, reason) in cases {
        let occurrence = grammar(&error);
        proven("darkmatter.lifecycle_grammar", &occurrence, code, reason, &error.to_string());
    }
}

#[test]
fn grammar_facts_name_the_authored_operands() {
    let doc = PathBuf::from("doc.md");
    let detail = |error: LifecycleError| grammar(&error).facts().detail().clone();

    let unknown = detail(LifecycleError::LifecycleUnknownVerb { source_path: doc.clone().into(), property: "start[0].seet".into(),
        verb: "seet".into(), rewrite: String::new() });
    assert_eq!((unknown["action"].as_str(), unknown["suggestion"].as_str()), (Some("seet"), Some("set")));

    let field = detail(LifecycleError::LifecycleInvalid { property: "success".into(), message: String::new(), source_file: doc.clone().into(),
        unknown_field: Some("speek".into()), expected_fields: vec!["say".into()], fault: ShapeFault::of(ShapeRule::LoopType) });
    assert_eq!((field["name"].clone(), field["expected"].clone()), (json!("speek"), json!(["say"])));

    let set = detail(LifecycleError::LifecycleSetNotMapping { source_path: doc.clone().into(), property: "start[0]".into(), path: "set".into(),
        actual: "number".into() });
    assert_eq!((set["property"].as_str(), set["actual_type"].as_str()), (Some("start[0].set"), Some("number")));

    let renamed = grammar(&LifecycleError::LifecycleRenamedEvent { source_path: doc.clone().into(), authored: "composed".into(),
        replacement: "start".into() });
    let event = rendered(&renamed);
    assert_eq!(event.title(), "Removed Lifecycle Syntax: composed");
    assert!(event.message().contains("`start:`"), "{}", event.message());

    let object = rendered(&grammar(&LifecycleError::LifecycleObjectDataThroughInterpolationPositional { source_path: doc.into(),
        property: "start[0].info".into(), verb: "info".into() }));
    assert!(object.message().contains("`{{ … }}`"), "the escape stays literal: {}", object.message());
}

/// A lifecycle value rule sends its token and operands; a caller's free-form
/// account sends neither a rule nor its sentence.
#[test]
fn a_lifecycle_value_failure_sends_its_rule_and_never_its_native_message() {
    use darkmatter::lifecycle::error::LifecycleValueRule;
    let occurrence = |error: &LifecycleExprError| {
        let mut records = [Diagnostic::projected("dm.lifecycle.failure", Severity::Error, error.to_string(), None)];
        execution::attach_error(error, &mut records);
        records[0].event.occurrence().cloned().expect("an expression failure is classified")
    };
    let number = LifecycleExprError::rule("expected a number, got \"x\"", LifecycleValueRule::NotANumber { value: "\"x\"".into() });
    let template = LifecycleExprError::rule(
        "the value holds `{{ a }}`, but `start` becomes the target's lifecycle configuration",
        LifecycleValueRule::TemplateInConfiguration { key: "start".into(), found: "{{ a }}".into() },
    );
    let prose = LifecycleExprError::prose("`retry` count must be a whole number");
    let mut messages = Vec::new();
    for (error, rule) in [(&number, Some("not_a_number")), (&template, Some("template_in_configuration")), (&prose, None)] {
        let found = occurrence(error);
        let (paths, event) = proven("darkmatter.lifecycle_expression", &found, "lifecycle/invalid-value", "lifecycle_expression", "");
        assert!(!paths.iter().any(|path| path == "description"), "{paths:?}");
        assert_eq!(found.facts().detail().get("value_rule").and_then(serde_json::Value::as_str), rule, "{:#}", found.facts().detail());
        crate::user_event_sentences::assert_no_inner_sentence(error, &found, &[]);
        messages.push(event.message().to_string());
    }
    assert!(messages[0].contains("which is not a number"), "{}", messages[0]);
    assert!(messages[1].contains("where template syntax would run as an instruction"), "{}", messages[1]);
    assert!(messages[0] != messages[1] && messages[1] != messages[2]);
}

/// An action failure with no classified error sends its cause as a token
/// with operands; one whose cause nothing names sends the action alone.
#[test]
fn an_action_failure_sends_its_fault_and_never_its_native_message() {
    use darkmatter::lifecycle::error::ActionFault;
    let unapproved = "`start[0].shell` runs `deploy {env}`, which pre-flight never approved";
    let unmatched = "recursive file reference `**/notes.md` matched no file";
    let cases = [
        (unapproved, Some(ActionFault::CommandNotApproved { command: "deploy {env}".into() }), Some("command_not_approved"), ("command", "deploy {env}")),
        (unmatched, Some(ActionFault::RecursiveUnmatched { reference: "**/notes.md".into() }), Some("recursive_unmatched"), ("reference", "**/notes.md")),
        ("some native account", None, None, ("action", "shell")),
    ];
    let mut messages = Vec::new();
    for (native, fault, token, (field, value)) in cases {
        let info = match fault {
            Some(fault) => LifecycleErrorInfo::from_action_fault_with(&md_host::MdDiagnostics, "shell", native, fault),
            None => LifecycleErrorInfo::from_action_failure_with(&md_host::MdDiagnostics, "shell", native),
        };
        assert_eq!(info.msg, native, "the native message stays for display");
        let found = info.event.occurrence().cloned().expect("an action failure is classified");
        let (paths, event) = proven("darkmatter.lifecycle_action_failure", &found, "lifecycle/failed", "action_failed", native);
        assert!(!paths.iter().any(|path| path == "description"), "{paths:?}");
        let detail = found.facts().detail();
        assert_eq!(detail.get("action_failure").and_then(Value::as_str), token, "{detail:#}");
        assert_eq!(detail[field], value, "{detail:#}");
        crate::user_event_sentences::assert_no_inner_sentence(&std::io::Error::other(native), &found, &[]);
        messages.push(event.message().to_string());
    }
    assert!(messages[0].contains("runs `deploy {env}`, which the pre-flight check approved neither as written nor by its shape"), "{}", messages[0]);
    assert!(messages[1].contains("the recursive reference matched no file"), "{}", messages[1]);
    assert!(messages[2].contains("The `shell` lifecycle action could not complete."), "{}", messages[2]);
}

fn run_failure(failure: &LifecycleRunFailure) -> EventOccurrence {
    let mut info = LifecycleErrorInfo::from_action_failure_with(&md_host::MdDiagnostics, "action", "native text");
    execution::attach_run_failure(failure, &mut info);
    info.event.occurrence().cloned().expect("a run failure is classified")
}

#[test]
fn runtime_failures_supply_only_their_claimed_facts() {
    let doc = PathBuf::from("doc.md");
    let cases = [
        (LifecycleRunFailure::UnknownEffect { event: "success".into(), name: "boing".into() }, "lifecycle/unknown", "unknown_effect"),
        (LifecycleRunFailure::EvaluationFailed { source_path: doc.clone(), event: "start".into(), surface: "when".into(),
            message: "the guard could not be read".into(), property: Some("start[0].when".into()),
            reason: LifecycleEvaluationReason::Expression, cause: None }, "lifecycle/invalid-value", "evaluation_failed"),
        (LifecycleRunFailure::WithEvaluationFailed { source_path: doc.clone(), property: "failure[0].retry".into(), path: "with.a".into(),
            target: "next.md".into(), message: "the value could not be read".into(), cause: None }, "lifecycle/invalid-value", "with_evaluation_failed"),
        (LifecycleRunFailure::PrepFailed { source_path: doc.clone(), property: "start[0].prep".into(), target: "setup.md".into(),
            message: "the target reported a failure".into(), exit_code: Some(3), snapshot: None, event: Default::default() }, "lifecycle/failed", "prep_failed"),
    ];
    for (failure, code, reason) in cases {
        let occurrence = run_failure(&failure);
        proven("darkmatter.lifecycle_run_failure", &occurrence, code, reason, "native text");
    }
}

#[test]
fn a_failed_edit_names_its_target_and_keeps_the_typed_cause() {
    let failure = LifecycleRunFailure::EditFailed {
        source_path: PathBuf::from("doc.md"), property: "start[0].edit".into(), target: PathBuf::from("notes/target.md"),
        error: Box::new(darkmatter::editor::EditError::Io {
            operation: "create", path: PathBuf::from("notes/target.md"),
            source: std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied"),
        }),
    };
    let occurrence = run_failure(&failure);
    let (_, event) = proven("darkmatter.lifecycle_run_failure", &occurrence, "lifecycle/failed", "edit_failed", "native text");
    let detail = occurrence.facts().detail();
    assert_eq!((detail["target"].as_str(), detail["property"].as_str()), (Some("notes/target.md"), Some("start[0].edit")));
    assert!(detail.get("description").is_none(), "the cause carries the failure: {detail:#?}");
    let cause = event.cause.as_ref().expect("the edit's typed failure is the immediate cause");
    assert_eq!(cause.facts().classification.as_str(), "system/file/not-writable");
    assert_eq!(cause.facts().detail()["reason"], "edit_io");
    assert!(event.message().contains("The file could not be written. The operating system reported: "), "{}", event.message());
    assert_eq!(event.message().matches("denied").count(), 1, "the cause is quoted once: {}", event.message());
}

#[test]
fn action_failures_and_authored_errors_keep_their_own_words_apart() {
    let failure = LifecycleErrorInfo::from_action_failure_with(&md_host::MdDiagnostics, "write", "the report could not be written");
    let occurrence = failure.event.occurrence().cloned().unwrap();
    proven("darkmatter.lifecycle_action_failure", &occurrence, "lifecycle/failed", "action_failed", "");
    assert_eq!(occurrence.facts().detail()["action"], "write");

    let authored = LifecycleErrorInfo::from_explicit_error_with(&md_host::MdDiagnostics, Some("composed"), Some("the release notes are missing"), || "unused".into());
    assert_eq!(authored.msg, "the release notes are missing");
    let occurrence = authored.event.occurrence().cloned().unwrap();
    let (_, event) = proven("darkmatter.lifecycle_action_failure", &occurrence, "lifecycle/failed", "authored_error", "");
    assert_eq!(occurrence.facts().detail()["authored_message"], "the release notes are missing");
    assert_eq!(occurrence.facts().detail()["event"], "composed");
    assert!(event.message().contains("the release notes are missing"), "{}", event.message());
    assert!(event.message().contains("The document's composed event raised an `error`"), "{}", event.message());

    let reasonless = LifecycleErrorInfo::from_explicit_error_with(&md_host::MdDiagnostics, None, None, || "lifecycle initialize error".into());
    assert_eq!(reasonless.msg, "lifecycle initialize error", "the host's wording stays the legacy message");
    let occurrence = reasonless.event.occurrence().cloned().unwrap();
    let (_, event) = proven("darkmatter.lifecycle_action_failure", &occurrence, "lifecycle/failed", "authored_error", "lifecycle initialize error");
    assert!(occurrence.facts().detail().get("authored_message").is_none(), "a reasonless error authored no text");
    assert!(occurrence.facts().detail().get("event").is_none(), "no single event owns the stack");
    assert_eq!(event.title(), "Lifecycle Error Raised");
}
