//! F2/L1: the real Darkmatter producers of `lifecycle/not-allowed` and its
//! `shell` child supply only the facts their producer index claims, and the
//! shipped templates render them without the fallback message.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use darkmatter::findings::Severity;
use darkmatter::lifecycle::executor::{LifecycleRunFailure, ShellRunError};
use darkmatter::lifecycle::{LifecycleErrorInfo, md_host};
use darkmatter::markdown::compose::expression::{EvaluationLookup, evaluate, parse};
use darkmatter::markdown::compose::policy::BlockingPolicy;
use darkmatter::markdown::compose::report_diagnostics::error_diagnostics;
use darkmatter::user_events::catalog::EventOccurrence;
use darkmatter::user_events::producer_contracts::check_occurrence;
use darkmatter::user_events::inspection::matches_selection;
use darkmatter::user_events::{ClassificationPrefix, UserEvent, execution};
use serde_json::{Value, json};

const FALLBACK: &str = "The message for this event could not be prepared.";

/// The finished event, proven to come from the selected template.
fn rendered(occurrence: &EventOccurrence) -> Arc<UserEvent> {
    let event = occurrence.finished();
    assert_ne!(event.title(), event.facts().classification.as_str(), "the title fell back to the bare code");
    assert_ne!(event.message(), FALLBACK, "{:#?}", event.facts());
    event
}

fn parse_refusal(input: Value) -> EventOccurrence {
    let error = md_host::parse_lifecycle(&input, Path::new("doc.md"), None).unwrap_err();
    let records = error_diagnostics(&error);
    records[0].event.occurrence().cloned().unwrap_or_else(|| panic!("{input}: {error} has no occurrence"))
}

#[test]
fn the_lifecycle_parser_supplies_only_its_claimed_facts() {
    let cases = [
        (json!({"composed": ["skip"]}), "lifecycle/not-allowed", "action_placement"),
        (json!({"composed": ["stop", {"info": "never"}]}), "lifecycle/not-allowed", "action_order"),
        (json!({"composed": [{"stop": {"with": {"a": 1}}}]}), "lifecycle/not-allowed", "with_unsupported"),
        (json!({"composed": [{"and": {"values": true}}]}), "lifecycle/not-allowed", "function_key_values_unsupported"),
        (json!({"initialize": [{"shell": "echo hi"}]}), "lifecycle/not-allowed/shell", "initialize_shell"),
    ];
    for (input, code, reason) in cases {
        let occurrence = parse_refusal(input.clone());
        assert_eq!(occurrence.facts().classification.as_str(), code, "{input}");
        let detail = occurrence.facts().detail();
        assert_eq!(detail["reason"], reason, "{input}");
        let observed = check_occurrence("darkmatter.lifecycle_error", &occurrence).unwrap_or_else(|error| panic!("{input}: {error}"));
        assert!(observed.iter().any(|path| path == "property"), "{input}: {observed:?}");
        assert_eq!(occurrence.facts().location.as_ref().unwrap().file, "doc.md");
        let event = rendered(&occurrence);
        assert!(!event.message().contains(&*md_host::parse_lifecycle(&input, Path::new("doc.md"), None).unwrap_err().to_string()),
            "the native message is not quoted: {}", event.message());
    }
}

#[test]
fn an_initialize_shell_names_its_action_event_and_property() {
    let occurrence = parse_refusal(json!({"initialize": [{"shell": "echo hi"}]}));
    let detail = occurrence.facts().detail();
    assert_eq!((detail["action"].as_str(), detail["event"].as_str(), detail["property"].as_str()),
        (Some("shell"), Some("initialize"), Some("initialize[0].shell")));
    let event = rendered(&occurrence);
    assert_eq!(event.title(), "Shell Not Allowed in Initialize: initialize[0].shell");
    assert!(event.message().contains("Initialization is shell-free"), "{}", event.message());
}

fn run_failure(failure: &LifecycleRunFailure) -> EventOccurrence {
    let mut info = LifecycleErrorInfo::from_action_failure_with(&md_host::MdDiagnostics, "action", "native text");
    execution::attach_run_failure(failure, &mut info);
    info.event.occurrence().cloned().expect("a run failure is classified")
}

#[test]
fn runtime_refusals_supply_only_their_claimed_facts() {
    let doc = PathBuf::from("doc.md");
    let cases = [
        (LifecycleRunFailure::BreakWithoutLoop { source_path: doc.clone(), property: "composed[0].break".into() }, "break_outside_loop"),
        (LifecycleRunFailure::PrepUnavailable { source_path: doc.clone(), property: "composed[0].prep".into() }, "prep_unavailable"),
        (LifecycleRunFailure::EditFailed {
            source_path: doc.clone(), property: "composed[0].edit".into(), target: PathBuf::from("target.md"),
            error: Box::new(darkmatter::editor::EditError::Unsupported),
        }, "edit_unsupported"),
        (LifecycleRunFailure::CancellationRecovery { source_path: doc.clone(), action: "retry".into() }, "cancellation_recovery"),
    ];
    for (failure, reason) in cases {
        let occurrence = run_failure(&failure);
        assert_eq!(occurrence.facts().classification.as_str(), "lifecycle/not-allowed", "{failure:?}");
        assert_eq!(occurrence.facts().detail()["reason"], reason);
        assert!(occurrence.facts().detail().get("target").is_none(), "an unsupported edit carries no target");
        check_occurrence("darkmatter.attach_run_failure", &occurrence).unwrap_or_else(|error| panic!("{reason}: {error}"));
        let event = rendered(&occurrence);
        assert!(!event.message().contains("native text"), "{}", event.message());
    }
}

#[test]
fn a_shell_before_preflight_stays_on_the_parent_and_names_the_md_event() {
    let error = ShellRunError::BeforePreflight;
    let info = LifecycleErrorInfo::from_error_or_action_with(&md_host::MdDiagnostics, "shell", &error);
    let occurrence = execution::error_attachment(&error).occurrence().cloned()
        .or_else(|| info.event.occurrence().cloned()).expect("the refusal is classified");
    assert_eq!(occurrence.facts().classification.as_str(), "lifecycle/not-allowed");
    assert_eq!(occurrence.facts().detail()["reason"], "before_preflight");
    check_occurrence("darkmatter.shell_run", &occurrence).unwrap();
    let event = rendered(&occurrence);
    assert!(event.message().contains("`composed`"), "md names its own unlocking event: {}", event.message());
}

/// Resolves `err.<path>` against a finished event's public value.
struct ErrLookup(Value);

impl EvaluationLookup for ErrLookup {
    fn get(&self, path: &str) -> Option<Value> {
        let mut segments = path.split('.');
        if segments.next() != Some("err") { return None; }
        segments.try_fold(&self.0, |value, segment| value.get(segment)).cloned()
    }
}

fn holds(condition: &str, occurrence: &EventOccurrence) -> bool {
    let lookup = ErrLookup(serde_json::to_value(occurrence.finished().as_ref()).unwrap());
    evaluate(&parse(condition).unwrap(), &lookup).unwrap() == json!(true)
}

#[test]
fn exact_code_prefix_and_type_subtype_selection_are_distinct() {
    let parent = parse_refusal(json!({"composed": ["skip"]}));
    let shell = parse_refusal(json!({"initialize": [{"shell": "echo hi"}]}));

    let exact = "err.code == 'lifecycle/not-allowed'";
    assert!(holds(exact, &parent));
    assert!(!holds(exact, &shell), "exact equality never matches a child");

    let family = "err.type == 'lifecycle' && err.subtype == 'not-allowed'";
    assert!(holds(family, &parent));
    assert!(holds(family, &shell));
    assert!(holds("err.code == 'lifecycle/not-allowed/shell'", &shell));

    let prefix: ClassificationPrefix = "lifecycle/not-allowed".parse().unwrap();
    for code in ["lifecycle/not-allowed", "lifecycle/not-allowed/shell", "lifecycle/not-allowed/resume"] {
        assert!(prefix.matches(code.parse().unwrap()), "{code}");
        assert!(matches_selection(code, "type", "lifecycle") && matches_selection(code, "subtype", "not-allowed"), "{code}");
    }
    assert!(!matches_selection("lifecycle/not-allowed/shell", "code", "lifecycle/not-allowed"));
    // A named `--deny` is an exact selector, so the parent stays raisable on
    // its own and denying it does not silently capture a child.
    let policy = BlockingPolicy::default().deny_code("lifecycle/not-allowed");
    assert!(policy.blocks_classified(None, Some("lifecycle/not-allowed"), Severity::Error));
    assert!(!policy.blocks_classified(None, Some("lifecycle/not-allowed/shell"), Severity::Error));
    assert!(!prefix.matches("lifecycle/failed".parse().unwrap()));
}

#[test]
fn a_refusal_md_reports_is_attributed_to_md() {
    let occurrence = parse_refusal(json!({"initialize": [{"shell": "echo hi"}]}));
    assert_eq!(serde_json::to_value(occurrence.finished().as_ref()).unwrap()["app"], "md");
}

/// A "not checked" record blocked by a migrated refusal explains it with the
/// template's sentence, never the `reason` token a lifecycle handler matches.
#[test]
fn a_check_blocked_by_a_refusal_quotes_its_rendered_sentence_not_its_token() {
    use darkmatter::findings::{DiagnosticSource, FindingSink, NOT_CHECKED_CODE, Subject};
    let input = json!({"composed": ["skip"]});
    let error = md_host::parse_lifecycle(&input, Path::new("doc.md"), None).unwrap_err();
    let refusal = error_diagnostics(&error).remove(0).with_source(DiagnosticSource::at(Some("doc.md".into()), 3, 1));
    let expected = rendered(refusal.event.occurrence().unwrap()).message().split("\n\n").next().unwrap().split_whitespace()
        .collect::<Vec<_>>().join(" ");
    let mut sink = FindingSink::new();
    let task = sink.register_subject(Subject::construct("task", "metadata", "sequence[0]", None));
    let blocker = sink.push(task, refusal);
    sink.not_checked(task, "tasks", "the lifecycle is refused", Some(blocker));
    let report = sink.finish();
    let skipped = report.diagnostics().into_iter().find(|finding| finding.code == NOT_CHECKED_CODE).unwrap();
    assert_eq!(skipped.related[0].message, expected);
    assert_ne!(skipped.related[0].message, "action_placement");
    assert!(expected.contains("`skip`"), "{expected}");
}
