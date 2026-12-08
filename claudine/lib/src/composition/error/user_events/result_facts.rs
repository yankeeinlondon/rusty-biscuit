//! The typed facts of a wrapper classified `command/*`, `changes/*`, and `output/*`: a `reason`
//! token naming the native variant and the operands its template reads.

use darkmatter::findings::{Diagnostic as Record, DiagnosticSource};
use serde_json::{Value, json};
use simplified_schema::{ValidationEvidence, ValidationProblemCode};

use crate::composition::{AgentFrontmatterFault, CompositionError, CompletionProblem, CompletionProblemKind};

/// The selected template's facts, or `None` when `code` is not this
/// family's or the variant carries no typed facts of its own. A producer that
/// proves the file holding the problem may set `record.source` when the
/// record has none.
pub(super) fn facts(error: &CompositionError, code: &str, record: &mut Record) -> Option<Value> {
    use CompositionError as E;
    if !matches!(code.split('/').next(), Some("command" | "changes" | "output")) { return None; }
    let (facts, file) = match error {
        // Raised only when the document authored `sequence`, so the key
        // names an authored property; the excerpt, when captured, shows it.
        E::InlineComposeSequenceMismatch { source_path } => (json!({"reason": "inline_compose_sequence",
            "command": "inline-compose", "kind": "inline_sequence", "key": "sequence"}), Some(source_path)),
        E::AutocompleteNotInteractive => (json!({"reason": "autocomplete_not_interactive"}), None),
        E::NotMarkdown(reference) => (json!({"reason": "not_markdown", "reference": reference}), None),
        E::InlineAgentFrontmatterRejected { path, rejection } => {
            let mut facts = json!({"reason": "agent_frontmatter_rejected", "agent_edit": rejection.agent_edit});
            if let Some(property) = &rejection.property { facts["property"] = property.clone().into(); }
            let cause = match &rejection.fault {
                AgentFrontmatterFault::MissingClosingFence => "missing_closing_fence",
                AgentFrontmatterFault::MalformedStructure { form } => { facts["form"] = (*form).into(); "malformed_structure" }
                AgentFrontmatterFault::UnlocatedLiteral(failure) => {
                    use darkmatter::markdown::hash::UnlocatedLeafReason as R;
                    facts["failure"] = match failure {
                        R::Missing => "missing", R::NotAScalar => "not_a_scalar",
                        R::NodeProperties => "node_properties", R::UnsupportedShape => "unsupported_shape",
                    }.into();
                    "unlocated_literal"
                }
                AgentFrontmatterFault::LiteralChangesValues => "literal_changes_values",
                AgentFrontmatterFault::DuplicateKey(key) => { facts["key"] = key.clone().into(); "duplicate_key" }
                AgentFrontmatterFault::NotAMapping => "not_a_mapping",
                // The YAML parser's words are the only account of the syntax error.
                AgentFrontmatterFault::InvalidYaml(message) => { facts["parser_message"] = message.clone().into(); "invalid_yaml" }
            };
            facts["cause"] = cause.into();
            (facts, Some(path))
        }
        E::CompletionSchemaFailed { source_path, problems, .. } => (json!({"reason": "completion_schema",
            "problems": problems.iter().map(problem_facts).collect::<Vec<_>>()}), Some(source_path)),
        E::CompletionBodyUnchanged { source_path, reason } => (json!({"reason": format!("body_{}", reason.as_str())}), Some(source_path)),
        _ => return None,
    };
    if let Some(file) = file && record.source.as_ref().is_none_or(|source| source.file.is_none()) {
        record.source = Some(DiagnosticSource::file_only(Some(file.clone())));
    }
    Some(facts)
}

/// One completion problem's typed facts: its kind, the validator's category
/// token, and the operands of the broken rule (for a key problem, the declared
/// key it most likely meant or the schema author's replacement). Where no typed operand states
/// the rule it sends what the validator said: a SimplifiedSchema keyword's
/// refusal as `keyword`, else the validator's own wording, quoted.
fn problem_facts(problem: &CompletionProblem) -> Value {
    let mut facts = json!({"property": problem.property, "kind": problem.kind.as_str(),
        "reason": darkmatter::user_events::document_schema::problem_reason(problem.code)});
    match &problem.evidence {
        Some(ValidationEvidence::MinimumItems(limit)) => facts["minimum_items"] = (*limit).into(),
        Some(ValidationEvidence::MinimumNumber(limit)) => facts["minimum"] = limit.clone(),
        Some(ValidationEvidence::Pattern(pattern)) => facts["pattern"] = pattern.clone().into(),
        Some(ValidationEvidence::NearMissKey { candidate }) => facts["suggestions"] = json!([candidate]),
        _ if problem.kind == CompletionProblemKind::Invalid && !problem.message.is_empty()
            && matches!(problem.code, ValidationProblemCode::TypeMismatch | ValidationProblemCode::ConstraintViolation) => {
            let (field, value) = darkmatter::user_events::document_schema::ValidatorRefusal::from_evidence(problem.evidence.as_ref(), &problem.message).fact();
            facts[field] = value;
        }
        _ => {}
    }
    if let Some(replacement) = &problem.replacement {
        facts["replacement"] = replacement.clone().into();
    }
    facts
}

#[cfg(test)]
mod tests;
