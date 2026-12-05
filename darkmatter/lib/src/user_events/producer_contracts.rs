//! Which detail paths each real producer of a code supplies.
//!
//! The template stays the only detail schema: this index holds no types or
//! message text. Usage checking reads it to decide whether a `detail-usage`
//! entry names a fact some active producer actually sends. Each entry is
//! proven by a test in the owning crate that drives the real producer through
//! [`observed_paths`] and [`check_occurrence`]; a catalog example never proves
//! producer support. Claudine depends on Darkmatter, so its producers are
//! listed here by ID and proven by Claudine's own tests.

use serde_json::Value;

use super::catalog::EventOccurrence;

/// One producer's supply claim for the codes it raises.
#[derive(Debug, Clone, Copy)]
pub struct ProducerContract {
    /// Stable identifier used by the proving tests.
    pub id: &'static str,
    /// The source that owns the producer, for a reader of this index.
    pub owner: &'static str,
    /// Exact active codes this producer raises.
    pub codes: &'static [&'static str],
    /// Declaration leaf paths relative to `detail`, with `[]` for a
    /// collection element (`changed[].property`).
    pub supplies: &'static [&'static str],
}

/// Every indexed producer. A code absent from this index has no proven
/// supply, so `detail-usage` cannot justify its unread facts.
pub const PRODUCER_CONTRACTS: &[ProducerContract] = &[
    ProducerContract {
        id: "darkmatter.lifecycle_error",
        owner: "darkmatter/lib/src/user_events/execution.rs::lifecycle_error",
        codes: &["lifecycle/not-allowed", "lifecycle/not-allowed/shell"],
        supplies: &["reason", "property", "action", "event", "certain"],
    },
    ProducerContract {
        id: "darkmatter.attach_run_failure",
        owner: "darkmatter/lib/src/user_events/execution.rs::attach_run_failure",
        codes: &["lifecycle/not-allowed"],
        supplies: &["reason", "property", "action", "certain"],
    },
    ProducerContract {
        id: "darkmatter.shell_run",
        owner: "darkmatter/lib/src/user_events/execution.rs::error_diagnostics",
        codes: &["lifecycle/not-allowed"],
        supplies: &["reason", "action", "certain"],
    },
    ProducerContract {
        id: "claudine.composition_error",
        owner: "claudine/lib/src/composition/error/user_events.rs::attach_user_event",
        codes: &["lifecycle/not-allowed", "lifecycle/not-allowed/shell", "lifecycle/not-allowed/resume"],
        supplies: &["reason", "property", "action", "event", "certain",
            "changed[].property", "changed[].before", "changed[].after"],
    },
    // phase-2:schema-list-frontmatter (entries for schema/*, list/*, frontmatter/* go below this line)
    ProducerContract {
        id: "darkmatter.schema_error",
        owner: "darkmatter/lib/src/user_events/document_schema.rs::{schema_error,schema_error_records,trigger_finding,slot_record,slot_resolution_record}",
        codes: &["schema/conflict", "schema/cycle", "schema/empty", "schema/invalid-type", "schema/malformed",
            "schema/malformed-path", "schema/missing-file", "schema/not-allowed", "schema/not-approved",
            "schema/not-approved/non-interactive", "schema/not-approved/rejected", "schema/not-readable", "schema/unknown"],
        supplies: &["reason", "property", "name", "reference", "file", "expression", "expected_type", "actual_type",
            "schema_path", "field", "constraint", "chain", "limit", "suggestion", "value", "cause", "parser_message",
            "validator_message", "os_error", "grants_needed", "grants_needed[].kind", "grants_needed[].target",
            "grants_needed[].scope", "triggers[].file", "triggers[].name", "certain"],
    },
    ProducerContract {
        id: "darkmatter.list_error",
        owner: "darkmatter/lib/src/user_events/document_schema.rs::list_error",
        codes: &["list/cycle", "list/empty", "list/invalid-type", "list/invalid-value", "list/malformed", "list/missing",
            "list/not-allowed", "list/runaway", "list/unknown", "schema/conflict", "schema/cycle", "schema/invalid-type",
            "schema/malformed", "schema/malformed-path", "schema/missing-file", "schema/not-allowed", "schema/not-readable",
            "schema/unknown"],
        supplies: &["reason", "property", "file", "key", "row", "id", "document", "trail", "limit", "position", "name",
            "reference", "expression", "schema_path", "chain", "suggestion", "value", "cause", "parser_message",
            "validator_message", "os_error", "triggers[].file", "triggers[].name", "data_location.file",
            "data_location.pointer", "data_location.line", "data_location.column", "data_location.byte_offset", "certain"],
    },
    ProducerContract {
        id: "darkmatter.document_events",
        owner: "darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs::{markdown_placement,expression_placement,file_placement}",
        codes: &["frontmatter/malformed", "schema/malformed-path", "schema/missing-file", "schema/not-readable",
            "schema/not-approved", "schema/not-approved/non-interactive", "schema/not-approved/rejected"],
        supplies: &["reason", "parser_message", "value", "indent", "reference", "name", "property", "grants_needed",
            "grants_needed[].kind", "grants_needed[].target", "grants_needed[].scope", "certain"],
    },
    ProducerContract {
        id: "dmls.schema_documents",
        owner: "darkmatter/dmls/src/diagnostics/{frontmatter.rs::{user_event_template_diagnostics,diagnostics_under,schema_advisory_diagnostics,suggestion_warning},yaml_document.rs::{load_diagnostic,catalog_diagnostic}}",
        codes: &["frontmatter/malformed", "schema/conflict", "schema/invalid-type", "schema/malformed", "schema/not-allowed",
            "schema/unknown"],
        supplies: &["reason", "parser_message", "property", "name", "file", "certain"],
    },
    ProducerContract {
        id: "darkmatter.validation_detail.schema",
        owner: "darkmatter/lib/src/user_events/document_schema.rs::{validation_detail,validation_summaries}",
        codes: &["schema/malformed"],
        supplies: &[
            "reason", "property", "via", "schema_path", "certain", "validation_problems[].code",
            "validation_problems[].reason", "validation_problems[].property", "validation_problems[].via",
            "validation_problems[].origin", "validation_problems[].schema_path",
            "validation_problems[].location.file", "validation_problems[].location.line",
            "validation_problems[].location.column", "validation_problems[].location.section",
            "validation_problems[].arm_index", "validation_problems[].description",
            "validation_problems[].validator_message", "validation_problems[].replacement",
            "validation_problems[].offending_properties", "validation_problems[].suggestions",
            "validation_problems[].reference", "validation_problems[].failure",
            "validation_problems[].minimum_items", "validation_problems[].minimum", "validation_problems[].pattern",
            "validation_problems[].missing_key", "validation_problems[].union_type_mismatch",
            "validation_problems[].union_rules[].arm", "validation_problems[].union_rules[].kind",
            "validation_problems[].union_rules[].expected_type", "validation_problems[].union_rules[].minimum",
            "validation_problems[].union_rules[].pattern", "validation_problems[].schema_default.path",
            "validation_problems[].schema_default.schema_location",
            "validation_problems[].schema_default.schema_file"
        ],
    },
    ProducerContract {
        id: "darkmatter.registration_schema",
        owner: "darkmatter/lib/src/config/registration.rs::Labeled::into_diagnostic",
        codes: &["schema/malformed"],
        supplies: &["reference", "name", "property", "importer"],
    },
    ProducerContract {
        id: "darkmatter_cli.baseline_schema",
        owner: "darkmatter/cli/src/commands/compose.rs::compose_baseline",
        codes: &["schema/malformed", "schema/not-readable"],
        supplies: &["reason", "parser_message", "os_error", "certain"],
    },
    ProducerContract {
        id: "claudine.document_facts",
        owner: "claudine/lib/src/composition/error/user_events.rs::document_facts",
        codes: &["frontmatter/malformed", "schema/malformed", "schema/malformed-path", "schema/missing-file",
            "schema/not-readable", "schema/invalid-type", "schema/not-approved"],
        supplies: &["reason", "parser_message", "key", "property", "os_error", "reference", "event",
            "resolution.kind", "resolution.effective_kind", "resolution.base_dir", "resolution.repository_root",
            "resolution.candidates", "resolution.candidates[].path", "resolution.candidates[].provenance", "resolution.candidates[].disposition",
            "resolution.resolved", "certain"],
    },
    // phase-2:parameters (entries for parameters/* go below this line)
    ProducerContract {
        id: "darkmatter.validation_detail",
        owner: "darkmatter/lib/src/user_events/document_schema.rs::{validation_detail,validation_summaries}",
        codes: &["parameters/missing", "parameters/invalid-type", "parameters/invalid-value", "parameters/unknown",
            "parameters/removed", "parameters/malformed-path", "parameters/missing-file"],
        supplies: &["reason", "property", "via", "schema_path", "suggestions", "minimum_items", "minimum", "pattern",
            "missing_key", "offending_properties", "replacement", "validator_message", "reference", "failure", "certain",
            "resolution.base_dir", "schema_default.path", "schema_default.schema_location", "schema_default.schema_file",
            "validation_problems[].code", "validation_problems[].reason", "validation_problems[].property",
            "validation_problems[].via", "validation_problems[].origin", "validation_problems[].schema_path",
            "validation_problems[].location.file", "validation_problems[].location.line",
            "validation_problems[].location.column", "validation_problems[].location.section",
            "validation_problems[].arm_index", "validation_problems[].description",
            "validation_problems[].validator_message", "validation_problems[].replacement",
            "validation_problems[].offending_properties", "validation_problems[].suggestions",
            "validation_problems[].reference", "validation_problems[].failure",
            "validation_problems[].minimum_items", "validation_problems[].minimum", "validation_problems[].pattern",
            "validation_problems[].missing_key", "validation_problems[].union_type_mismatch",
            "validation_problems[].union_rules[].arm", "validation_problems[].union_rules[].kind",
            "validation_problems[].union_rules[].expected_type", "validation_problems[].union_rules[].minimum",
            "validation_problems[].union_rules[].pattern", "validation_problems[].schema_default.path",
            "validation_problems[].schema_default.schema_location", "validation_problems[].schema_default.schema_file"],
    },
    ProducerContract {
        id: "darkmatter.document_events.parameters",
        owner: "darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs::{markdown_placement,transclusion_placement,reference_placement,attach_warning,style_problem}",
        codes: &["parameters/ambiguous", "parameters/invalid-type", "parameters/invalid-value", "parameters/missing",
            "parameters/unknown", "parameters/removed", "parameters/malformed-path"],
        supplies: &["reason", "property", "value", "via", "expected_type", "actual_type", "consequence", "validator_message",
            "certain"],
    },
    ProducerContract {
        id: "darkmatter.execution",
        owner: "darkmatter/lib/src/user_events/execution.rs::{attach_error,effect_error,shell_error}",
        codes: &["parameters/invalid-type", "parameters/invalid-value", "parameters/malformed-path", "parameters/missing"],
        supplies: &["reason", "property", "actual_type", "expected_type", "operation", "reference", "name", "command",
            "via", "certain"],
    },
    ProducerContract {
        id: "darkmatter.missing_document",
        owner: "darkmatter/lib/src/findings/reference.rs::missing_document_admitted",
        codes: &["parameters/missing-file"],
        supplies: &["reason", "reference", "property", "failure", "certain"],
    },
    ProducerContract {
        id: "darkmatter.document_argument",
        owner: "darkmatter/cli/src/io/mod.rs::DocumentArgumentError::diagnostic",
        codes: &["parameters/missing-file", "parameters/malformed-path"],
        supplies: &["reason", "reference", "failure", "via", "certain"],
    },
    ProducerContract {
        id: "claudine.parameter_facts",
        owner: "claudine/lib/src/composition/error/user_events.rs::parameter_facts",
        codes: &["parameters/ambiguous", "parameters/invalid-type", "parameters/invalid-value", "parameters/malformed-path",
            "parameters/missing", "parameters/missing-file", "parameters/removed"],
        supplies: &["reason", "property", "value", "expected_type", "actual_type", "description", "reference", "suggestions",
            "limit", "failure", "event", "certain", "resolution.kind", "resolution.effective_kind", "resolution.base_dir",
            "resolution.repository_root", "resolution.resolved", "resolution.candidates[].path",
            "resolution.candidates[].provenance", "resolution.candidates[].disposition"],
    },
    ProducerContract {
        id: "claudine.diagnostics",
        owner: "claudine/lib/src/diagnostics/user_events.rs::{selected,from_claudine_error,from_harness_error,from_snapshot,from_runtime_kind}",
        codes: &["parameters/invalid-type", "parameters/invalid-value", "parameters/malformed-path", "parameters/missing",
            "parameters/missing-file"],
        supplies: &["reason", "property", "value", "expected_type", "reference", "via", "failure", "file", "provider",
            "exit_code", "native_line", "option", "suggestions"],
    },
    ProducerContract {
        id: "claudine.report_diagnostics",
        owner: "claudine/lib/src/composition/report_diagnostics/{failure.rs::missing_property_diagnostic,warning.rs::dropped_optional_diagnostic}",
        codes: &["parameters/missing", "parameters/invalid-type", "parameters/invalid-value", "parameters/unknown",
            "parameters/removed", "parameters/malformed-path", "parameters/missing-file"],
        supplies: &["reason", "property", "expected_type", "description", "consequence", "via", "reference", "failure",
            "validator_message", "suggestions", "offending_properties", "replacement", "certain"],
    },
    ProducerContract {
        id: "claudine.cli_arguments",
        owner: "claudine/cli/src/output/error_walker.rs::selected_occurrence",
        codes: &["parameters/removed", "parameters/missing"],
        supplies: &["reason", "option", "property", "via"],
    },
    ProducerContract {
        id: "claudine.document_check",
        owner: "claudine/cli/src/commands/document_check/{choice.rs::pending_choice,tasks.rs}",
        codes: &["parameters/ambiguous", "parameters/invalid-value"],
        supplies: &["reason", "reference", "property", "suggestions", "via", "value", "placement", "file", "certain"],
    },
    // phase-2:config-integration (entries for config/*, integration/* go below this line)
    ProducerContract {
        id: "darkmatter.config_problem",
        owner: "darkmatter/lib/src/user_events/execution.rs::config_problem",
        codes: &["config/invalid-value", "config/malformed", "config/malformed-path", "config/missing-file"],
        supplies: &["reason", "revision", "property", "target", "reference", "name", "value", "expanded",
            "validator_message", "parser_message", "next", "certain"],
    },
    ProducerContract {
        id: "darkmatter.init_failure",
        owner: "darkmatter/cli/src/commands/init.rs::failure",
        codes: &["config/invalid-value"],
        supplies: &["reason", "certain"],
    },
    ProducerContract {
        id: "darkmatter.link_normalization",
        owner: "darkmatter/lib/src/markdown/compose/link_normalization.rs::{normalization_failure_warning,portable_variable_warnings}",
        codes: &["config/invalid-value"],
        supplies: &["reason", "reference", "name", "consequence", "certain"],
    },
    ProducerContract {
        id: "darkmatter.registration",
        owner: "darkmatter/lib/src/config/registration.rs::{Refusal::classified,Labeled::into_diagnostic}",
        codes: &["integration/always-true", "integration/ambiguous", "integration/conflict", "integration/malformed",
            "integration/missing-file"],
        supplies: &["reason", "reference", "name", "property", "importer", "value", "other", "companion", "os_error",
            "parser_message", "validator_message", "bundle", "field", "version", "expected_digest", "actual_digest",
            "link", "kinds", "rows_property", "namespace", "member_name", "root", "host", "recorded", "functions",
            "manifests", "function", "declared_name", "hosts", "absent", "certain"],
    },
    ProducerContract {
        id: "claudine.claudine_error",
        owner: "claudine/lib/src/diagnostics/user_events.rs::from_claudine_error",
        codes: &["config/invalid-value", "config/malformed", "config/malformed-path", "config/missing-file"],
        supplies: &["reason", "file", "parser_message", "policy_source", "provider", "value", "from", "to", "name",
            "other", "candidates", "providers", "description"],
    },
    ProducerContract {
        id: "claudine.config_problem",
        owner: "claudine/lib/src/diagnostics/user_events.rs::from_config_problem",
        codes: &["config/invalid-value", "config/malformed"],
        supplies: &["reason", "property", "name"],
    },
    ProducerContract {
        id: "claudine.document_check_config",
        owner: "claudine/cli/src/commands/document_check/mod.rs::report_configuration",
        codes: &["config/invalid-value", "config/malformed", "config/malformed-path", "config/missing-file"],
        supplies: &["reason", "revision", "property", "target", "reference", "name", "value", "expanded",
            "validator_message", "parser_message", "next", "real_run", "certain"],
    },
    ProducerContract {
        id: "claudine.composition_error_config",
        owner: "claudine/lib/src/composition/error/user_events.rs::attach_user_event",
        codes: &["config/invalid-value"],
        supplies: &["reason", "name", "value", "certain"],
    },
];

/// Leaf paths every indexed producer of exactly `code` may supply.
pub fn supported_paths(code: &str) -> impl Iterator<Item = &'static str> + '_ {
    PRODUCER_CONTRACTS.iter().filter(move |contract| contract.codes.contains(&code))
        .flat_map(|contract| contract.supplies.iter().copied())
}

/// Leaf paths present in `detail`, objects descended and arrays as `[]`.
pub fn observed_paths(detail: &Value) -> Vec<String> {
    fn walk(value: &Value, path: String, out: &mut Vec<String>) {
        match value {
            Value::Object(map) if !map.is_empty() => for (key, child) in map {
                walk(child, if path.is_empty() { key.clone() } else { format!("{path}.{key}") }, out);
            },
            Value::Array(items) if items.iter().any(|item| item.is_object()) => for item in items {
                walk(item, format!("{path}[]"), out);
            },
            _ => if !path.is_empty() && !out.contains(&path) { out.push(path) },
        }
    }
    let mut out = Vec::new();
    walk(detail, String::new(), &mut out);
    out
}

/// Why a captured occurrence falls outside its producer's claim.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ContractMismatch {
    /// The producer ID is not indexed.
    #[error("producer `{0}` is not indexed")]
    UnknownProducer(String),
    /// The occurrence's code is not one this producer claims.
    #[error("producer `{producer}` does not claim `{code}`")]
    UnclaimedCode {
        #[allow(missing_docs)]
        producer: String,
        #[allow(missing_docs)]
        code: String,
    },
    /// The occurrence carries a detail path the producer does not claim.
    #[error("producer `{producer}` supplied unclaimed detail `{path}`")]
    UnclaimedPath {
        #[allow(missing_docs)]
        producer: String,
        #[allow(missing_docs)]
        path: String,
    },
}

/// Validate a real producer's occurrence against its claim and return the
/// observed leaf paths, so a test can also assert which claims it proved.
pub fn check_occurrence(producer: &str, occurrence: &EventOccurrence) -> Result<Vec<String>, ContractMismatch> {
    let contract = PRODUCER_CONTRACTS.iter().find(|contract| contract.id == producer)
        .ok_or_else(|| ContractMismatch::UnknownProducer(producer.into()))?;
    let code = occurrence.facts().classification.as_str();
    if !contract.codes.contains(&code) {
        return Err(ContractMismatch::UnclaimedCode { producer: producer.into(), code: code.into() });
    }
    let observed = observed_paths(occurrence.facts().detail());
    if let Some(path) = observed.iter().find(|path| !contract.supplies.contains(&path.as_str())) {
        return Err(ContractMismatch::UnclaimedPath { producer: producer.into(), path: path.clone() });
    }
    Ok(observed)
}
