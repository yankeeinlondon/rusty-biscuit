//! F2/L1: the real Claudine producers of `command/*` and `output/*` send a
//! typed `reason` token and only the facts their producer index claims, and
//! the shipped templates render them without the fallback message.

use std::path::PathBuf;

use darkmatter::user_events::catalog::EventOccurrence;
use darkmatter::user_events::producer_contracts::check_occurrence;
use simplified_schema::{ValidationEvidence, ValidationProblemCode};

use crate::composition::closure::AgentFrontmatterRejection;
use crate::composition::report_diagnostics::{ReportContext, failure_diagnostics};
use crate::composition::{AgentFrontmatterFault, BodyRejection, CompletionProblem, CompletionProblemKind, CompositionError};

const FALLBACK: &str = "The message for this event could not be prepared.";

/// The wrapper's occurrence, proven against `claudine.result_facts`, with
/// its finished message.
fn proven(error: &CompositionError, code: &str, reason: &str) -> (EventOccurrence, String) {
    let record = failure_diagnostics(error, &ReportContext::default()).remove(0);
    let occurrence = record.event.occurrence().cloned().expect("a typed event accompanies the record");
    assert_eq!(occurrence.facts().classification.as_str(), code, "{error:?}");
    assert_eq!(occurrence.facts().detail()["reason"], reason, "{error:?}: {:#?}", occurrence.facts().detail());
    check_occurrence("claudine.result_facts", &occurrence).unwrap_or_else(|mismatch| panic!("{error:?}: {mismatch}"));
    let event = occurrence.finished();
    assert_ne!(event.title(), code, "the title fell back to the bare code");
    assert_ne!(event.message(), FALLBACK, "{:#?}", event.facts());
    assert!(!event.message().contains(&error.to_string()), "the native message is quoted: {}", event.message());
    let message = event.message().to_string();
    (occurrence, message)
}

fn document() -> PathBuf { PathBuf::from("/work/run.md") }

#[test]
fn an_inline_compose_of_a_sequence_names_the_command_and_key() {
    let (occurrence, message) = proven(&CompositionError::InlineComposeSequenceMismatch { source_path: document() },
        "command/invalid-value", "inline_compose_sequence");
    let detail = occurrence.facts().detail();
    assert_eq!((detail["command"].as_str(), detail["kind"].as_str(), detail["key"].as_str()),
        (Some("inline-compose"), Some("inline_sequence"), Some("sequence")));
    assert_eq!(occurrence.facts().location.as_ref().map(|location| location.file.as_str()), Some("/work/run.md"));
    assert!(message.contains("`claudine inline-compose` cannot run this document: its `sequence` key"), "{message}");
}

#[test]
fn command_refusals_send_their_tokens() {
    proven(&CompositionError::AutocompleteNotInteractive, "command/invalid-value", "autocomplete_not_interactive");
    let (occurrence, message) = proven(&CompositionError::NotMarkdown("notes.txt".into()), "command/invalid-type", "not_markdown");
    assert_eq!(occurrence.facts().detail()["reference"], "notes.txt");
    assert!(message.contains("`notes.txt` is not a Markdown document"), "{message}");
}

#[test]
fn a_rejected_agent_frontmatter_edit_sends_each_typed_fault() {
    use darkmatter::markdown::hash::UnlocatedLeafReason;
    let cases = [
        (AgentFrontmatterFault::MissingClosingFence, "missing_closing_fence", "no closing `---` line"),
        (AgentFrontmatterFault::MalformedStructure { form: "flow_mapping" }, "malformed_structure", "starts a flow mapping"),
        (AgentFrontmatterFault::UnlocatedLiteral(UnlocatedLeafReason::NodeProperties), "unlocated_literal", "anchor, alias, tag, or merge"),
        (AgentFrontmatterFault::LiteralChangesValues, "literal_changes_values", "would change other values"),
        (AgentFrontmatterFault::DuplicateKey("title".into()), "duplicate_key", "`title` appears more than once"),
        (AgentFrontmatterFault::NotAMapping, "not_a_mapping", "not a mapping"),
        (AgentFrontmatterFault::InvalidYaml("did not find expected key".into()), "invalid_yaml", "did not find expected key"),
    ];
    for (fault, cause, expected) in cases {
        let error = CompositionError::InlineAgentFrontmatterRejected {
            path: document(),
            rejection: Box::new(AgentFrontmatterRejection {
                line: Some(3), property: Some("title".into()), reason: "native reason".into(), fault, agent_edit: false,
            }),
        };
        let (occurrence, message) = proven(&error, "output/invalid-value", "agent_frontmatter_rejected");
        assert_eq!(occurrence.facts().detail()["cause"], cause);
        assert!(message.contains(expected), "{cause}: {message}");
        assert!(!message.contains("native reason"), "{message}");
        assert!(!message.contains("The agent wrote the line"), "{message}");
    }
}

#[test]
fn a_completion_schema_failure_lists_typed_problems_in_order() {
    let problem = |property: &str, kind, code, evidence, message: &str| CompletionProblem {
        property: property.into(), message: message.into(), kind, code, evidence, replacement: None,
    };
    let error = CompositionError::CompletionSchemaFailed {
        source_path: document(),
        problems: vec![
            problem("researched_by", CompletionProblemKind::Missing, ValidationProblemCode::MissingRequired, None, "\"researched_by\" is a required property"),
            problem("price", CompletionProblemKind::Invalid, ValidationProblemCode::ConstraintViolation,
                Some(ValidationEvidence::MinimumNumber(serde_json::json!(0))), "-1 is less than the minimum of 0"),
            problem("summary", CompletionProblemKind::Invalid, ValidationProblemCode::TypeMismatch, None, "5 is not of type \"string\""),
        ],
        status: crate::composition::SchemaStatusReport {
            source_path: document(), required: Vec::new(), optional: Vec::new(), has_invalid_optional: false, raw_json_schema: true,
        },
    };
    let (occurrence, message) = proven(&error, "output/invalid-value", "completion_schema");
    assert_eq!(occurrence.facts().detail()["problems"], serde_json::json!([
        {"property": "researched_by", "kind": "missing", "reason": "missing_required"},
        {"property": "price", "kind": "invalid", "reason": "constraint_violation", "minimum": 0},
        {"property": "summary", "kind": "invalid", "reason": "type_mismatch", "validator_message": "5 is not of type \"string\""},
    ]));
    let order = ["`researched_by` is required but missing", "`price` breaks a rule of its declaration; the least value allowed is 0",
        "`summary` has the wrong type; the validator reported: 5 is not of type \"string\""]
        .map(|line| message.find(line).unwrap_or_else(|| panic!("{line}: {message}")));
    assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "{message}");
    assert!(!message.contains("required property"), "{message}");
}

/// A key problem names the key, not the object that holds it, and carries the
/// declared key it most likely meant or the schema author's replacement.
#[test]
fn a_completion_key_problem_names_the_key_with_its_advice() {
    let problem = |property: &str, code, evidence, replacement: Option<&str>| CompletionProblem {
        property: property.into(), message: "native words".into(), kind: CompletionProblemKind::Invalid, code, evidence,
        replacement: replacement.map(str::to_string),
    };
    let error = CompositionError::CompletionSchemaFailed {
        source_path: document(),
        problems: vec![
            problem("settings.keeep", ValidationProblemCode::UnknownKey, Some(ValidationEvidence::NearMissKey { candidate: "keep".into() }), None),
            problem("settings.legacy", ValidationProblemCode::RemovedKey, None, Some("use keep instead")),
        ],
        status: crate::composition::SchemaStatusReport {
            source_path: document(), required: Vec::new(), optional: Vec::new(), has_invalid_optional: false, raw_json_schema: true,
        },
    };
    let (occurrence, message) = proven(&error, "output/invalid-value", "completion_schema");
    assert_eq!(occurrence.facts().detail()["problems"], serde_json::json!([
        {"property": "settings.keeep", "kind": "invalid", "reason": "unknown_key", "suggestions": ["keep"]},
        {"property": "settings.legacy", "kind": "invalid", "reason": "removed_key", "replacement": "use keep instead"},
    ]));
    assert!(message.contains("`settings.keeep` is not declared by the schema; did you mean keep?"), "{message}");
    assert!(message.contains("`settings.legacy` has been removed from the schema; the schema says to use instead: use keep instead"), "{message}");
    assert!(!message.contains("`settings` ") && !message.contains("native words"), "{message}");
}

#[test]
fn an_empty_body_and_an_unchanged_body_are_separate_outcomes() {
    let body = |reason| CompositionError::CompletionBodyUnchanged { source_path: document(), reason };
    let (_, empty) = proven(&body(BodyRejection::Empty), "output/empty", "body_empty");
    assert!(empty.contains("left the body of `/work/run.md` empty"), "{empty}");
    let (_, unchanged) = proven(&body(BodyRejection::Unchanged), "output/unchanged", "body_unchanged");
    assert!(unchanged.contains("did not change the body of `/work/run.md`"), "{unchanged}");
}
