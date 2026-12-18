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
        codes: &["lifecycle/not-allowed", "lifecycle/not-allowed/shell", "lifecycle/invalid-value/duration"],
        supplies: &["reason", "property", "action", "event", "certain", "duration_fault", "unit"],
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
        codes: &["lifecycle/not-allowed", "lifecycle/not-allowed/shell", "lifecycle/not-allowed/resume",
            "lifecycle/not-allowed/resume-setting", "lifecycle/invalid-value/duration"],
        supplies: &["reason", "property", "action", "event", "certain",
            "changed[].property", "changed[].before", "changed[].after", "provider", "settings", "duration_fault", "unit"],
    },
    // Each `lifecycle/invalid-value/*` template repeats every fact of its
    // parent; the family's producers between them send the parent's facts.
    ProducerContract {
        id: "lifecycle.invalid_value_family",
        owner: "darkmatter/lib/src/user_events/execution.rs::{lifecycle_error,attach_run_failure}, darkmatter/lib/src/lifecycle/error.rs::facts, and claudine/lib/src/composition/error/user_events.rs::attach_user_event",
        codes: &["lifecycle/invalid-value", "lifecycle/invalid-value/call-shape", "lifecycle/invalid-value/duration",
            "lifecycle/invalid-value/set-destination"],
        supplies: &["reason", "property", "name", "expression", "event", "target", "action", "owner", "iteration",
            "action_index", "total_actions", "rule", "actual_type", "value_rule", "value", "found", "subject", "count",
            "expected_count", "suggestion", "allowed", "certain", "duration_fault", "unit"],
    },
    // phase-2:schema-list-frontmatter (entries for schema/*, list/*, frontmatter/* go below this line)
    ProducerContract {
        id: "darkmatter.schema_error",
        owner: "darkmatter/lib/src/user_events/document_schema.rs::{schema_error,schema_error_records,trigger_finding,slot_record,slot_resolution_record}",
        codes: &["schema/conflict", "schema/cycle", "schema/empty", "schema/invalid-type", "schema/malformed",
            "schema/malformed-path", "schema/missing-file", "schema/not-allowed", "schema/not-approved",
            "schema/not-approved/non-interactive", "schema/not-approved/rejected", "schema/not-readable", "schema/unknown"],
        supplies: &["reason", "property", "name", "reference", "file", "expression", "expected_type", "actual_type",
            "schema_path", "field", "rule", "keys", "allowed", "missing_key", "count", "children", "failure", "glob_error", "others", "additive",
            "constraint", "chain", "limit", "suggestion", "value", "cause", "parser_message",
            "grammar", "construct", "inner", "type_name", "option", "other", "expected", "found", "position",
            "catalog", "callable", "callable_other", "category", "namespace_file",
            "validator_message", "os_error", "remedy", "literal_glob", "grants_needed", "grants_needed[].kind", "grants_needed[].target",
            "grants_needed[].scope", "triggers[].file", "triggers[].name", "certain",
            "refusals[].validator_message", "refusals[].keyword.rule", "refusals[].keyword.allowed", "refusals[].keyword.expected", "refusals[].keyword.found", "refusals[].keyword.name", "refusals[].keyword.arm", "refusals[].keyword.actual_type", "refusals[].keyword.grammar", "refusals[].keyword.construct", "refusals[].keyword.inner", "refusals[].keyword.type_name", "refusals[].keyword.option", "refusals[].keyword.other", "refusals[].keyword.count", "refusals[].keyword.limit", "refusals[].keyword.position", "keyword.rule", "keyword.allowed", "keyword.expected", "keyword.found", "keyword.name", "keyword.arm", "keyword.actual_type", "keyword.grammar", "keyword.construct", "keyword.inner", "keyword.type_name", "keyword.option", "keyword.other", "keyword.count", "keyword.limit", "keyword.position"],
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
            "grammar", "construct", "inner", "type_name", "option", "other", "expected", "found", "count", "actual_type",
            "validator_message", "refusals[].validator_message", "refusals[].keyword.rule", "refusals[].keyword.allowed", "refusals[].keyword.expected", "refusals[].keyword.found", "refusals[].keyword.name", "refusals[].keyword.arm", "refusals[].keyword.actual_type", "refusals[].keyword.grammar", "refusals[].keyword.construct", "refusals[].keyword.inner", "refusals[].keyword.type_name", "refusals[].keyword.option", "refusals[].keyword.other", "refusals[].keyword.count", "refusals[].keyword.limit", "refusals[].keyword.position", "keyword.rule", "keyword.allowed", "keyword.expected", "keyword.found", "keyword.name", "keyword.arm", "keyword.actual_type", "keyword.grammar", "keyword.construct", "keyword.inner", "keyword.type_name", "keyword.option", "keyword.other", "keyword.count", "keyword.limit", "keyword.position", "os_error", "literal_glob", "triggers[].file", "triggers[].name", "data_location.file",
            "data_location.pointer", "data_location.line", "data_location.column", "data_location.byte_offset", "certain"],
    },
    ProducerContract {
        id: "darkmatter.document_events",
        owner: "darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs::{markdown_placement,expression_placement,file_placement}",
        codes: &["frontmatter/malformed", "schema/malformed-path", "schema/missing-file", "schema/not-readable",
            "schema/not-approved", "schema/not-approved/non-interactive", "schema/not-approved/rejected"],
        supplies: &["reason", "parser_message", "rule", "number", "value", "indent", "cause", "key", "remedy", "reference", "name", "property", "grants_needed",
            "grants_needed[].kind", "grants_needed[].target", "grants_needed[].scope", "certain"],
    },
    ProducerContract {
        id: "dmls.schema_documents",
        owner: "darkmatter/dmls/src/diagnostics/{frontmatter.rs::{user_event_template_diagnostics,diagnostics_under,schema_advisory_diagnostics,suggestion_warning},yaml_document.rs::{load_diagnostic,catalog_diagnostic}}",
        codes: &["frontmatter/malformed", "schema/conflict", "schema/invalid-type", "schema/malformed", "schema/not-allowed",
            "schema/unknown"],
        supplies: &["reason", "parser_message", "rule", "number", "alias", "property", "name", "file", "certain"],
    },
    ProducerContract {
        id: "darkmatter.validation_detail.namespace_category",
        owner: "darkmatter/lib/src/user_events/document_schema.rs::{validation_detail,validation_summaries}",
        codes: &["schema/conflict", "schema/malformed", "schema/unknown"],
        supplies: &["reason", "property", "name", "category", "namespace_file", "certain"],
    },
    ProducerContract {
        id: "darkmatter.validation_detail.schema",
        owner: "darkmatter/lib/src/user_events/document_schema.rs::{validation_detail,validation_summaries}",
        codes: &["schema/malformed"],
        supplies: &[
            "reason", "property", "via", "setter_argument", "schema_path", "certain", "validation_problems[].code",
            "validation_problems[].reason", "validation_problems[].property", "validation_problems[].via",
            "validation_problems[].origin", "validation_problems[].schema_path",
            "validation_problems[].location.file", "validation_problems[].location.line",
            "validation_problems[].location.column", "validation_problems[].location.section",
            "validation_problems[].arm_index", "validation_problems[].description",
            "validation_problems[].validator_message", "validation_problems[].keyword.rule", "validation_problems[].keyword.allowed", "validation_problems[].keyword.expected", "validation_problems[].keyword.found", "validation_problems[].keyword.name", "validation_problems[].keyword.arm", "validation_problems[].keyword.actual_type", "validation_problems[].keyword.grammar", "validation_problems[].keyword.construct", "validation_problems[].keyword.inner", "validation_problems[].keyword.type_name", "validation_problems[].keyword.option", "validation_problems[].keyword.other", "validation_problems[].keyword.count", "validation_problems[].keyword.limit", "validation_problems[].keyword.position", "validation_problems[].replacement",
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
        codes: &["schema/conflict", "schema/malformed", "schema/unknown"],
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
        supplies: &["reason", "property", "via", "setter_argument", "supplier_action", "supplier_key", "supplier_event", "schema_path", "suggestions", "minimum_items", "minimum", "pattern",
            "missing_key", "offending_properties", "replacement", "validator_message", "reference", "failure", "certain",
            "keyword.rule", "keyword.allowed", "keyword.expected", "keyword.found", "keyword.name", "keyword.arm", "keyword.actual_type", "keyword.grammar", "keyword.construct", "keyword.inner", "keyword.type_name", "keyword.option", "keyword.other", "keyword.count", "keyword.limit", "keyword.position",
            "resolution.base_dir", "schema_default.path", "schema_default.schema_location", "schema_default.schema_file",
            "data_location.file", "data_location.pointer", "data_location.line", "data_location.column",
            "data_location.byte_offset", "validation_problems[].code", "validation_problems[].reason", "validation_problems[].property",
            "validation_problems[].via", "validation_problems[].origin", "validation_problems[].schema_path",
            "validation_problems[].location.file", "validation_problems[].location.line",
            "validation_problems[].location.column", "validation_problems[].location.section",
            "validation_problems[].arm_index", "validation_problems[].description",
            "validation_problems[].validator_message", "validation_problems[].keyword.rule", "validation_problems[].keyword.allowed", "validation_problems[].keyword.expected", "validation_problems[].keyword.found", "validation_problems[].keyword.name", "validation_problems[].keyword.arm", "validation_problems[].keyword.actual_type", "validation_problems[].keyword.grammar", "validation_problems[].keyword.construct", "validation_problems[].keyword.inner", "validation_problems[].keyword.type_name", "validation_problems[].keyword.option", "validation_problems[].keyword.other", "validation_problems[].keyword.count", "validation_problems[].keyword.limit", "validation_problems[].keyword.position", "validation_problems[].replacement",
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
        supplies: &["reason", "property", "value", "via", "expected_type", "actual_type", "consequence", "validator_message", "length",
            "file", "parent", "suggestions", "certain",
            "keyword.rule", "keyword.allowed", "keyword.expected", "keyword.found", "keyword.name", "keyword.arm", "keyword.actual_type", "keyword.grammar", "keyword.construct", "keyword.inner", "keyword.type_name", "keyword.option", "keyword.other", "keyword.count", "keyword.limit", "keyword.position"],
    },
    ProducerContract {
        id: "darkmatter.execution",
        owner: "darkmatter/lib/src/user_events/execution.rs::{attach_error,effect_error,shell_error}",
        codes: &["parameters/invalid-type", "parameters/invalid-value", "parameters/malformed-path", "parameters/missing"],
        supplies: &["reason", "property", "actual_type", "expected_type", "operation", "reference", "name", "command",
            "via", "hash_failure", "hash_field", "hash_kind", "hash_value", "expected_count", "count", "parser_message", "certain"],
    },
    ProducerContract {
        id: "darkmatter.missing_document",
        owner: "darkmatter/lib/src/findings/reference.rs::missing_document_admitted",
        codes: &["parameters/missing-file"],
        supplies: &["reason", "reference", "property", "failure", "literal_glob", "certain"],
    },
    ProducerContract {
        id: "darkmatter.document_argument",
        owner: "darkmatter/cli/src/io/mod.rs::DocumentArgumentError::diagnostic",
        codes: &["parameters/missing-file", "parameters/malformed-path"],
        supplies: &["reason", "reference", "failure", "resolver", "variable", "via", "setter", "literal_glob", "certain"],
    },
    ProducerContract {
        id: "darkmatter_cli.frontmatter_edit_refusal",
        owner: "darkmatter/cli/src/commands/frontmatter.rs::set_checked",
        codes: &["parameters/missing", "parameters/invalid-type", "parameters/invalid-value", "parameters/unknown",
            "parameters/removed", "parameters/malformed-path", "parameters/missing-file"],
        supplies: &["edit_path"],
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
            "exit_code", "native_line", "option", "suggestions", "variable", "line_shown", "forwarded"],
    },
    ProducerContract {
        id: "claudine.report_diagnostics",
        owner: "claudine/lib/src/composition/report_diagnostics/{failure.rs::missing_property_diagnostic,warning.rs::dropped_optional_diagnostic}",
        codes: &["parameters/missing", "parameters/invalid-type", "parameters/invalid-value", "parameters/unknown",
            "parameters/removed", "parameters/malformed-path", "parameters/missing-file"],
        supplies: &["reason", "property", "expected_type", "description", "consequence", "stage", "via", "reference", "failure",
            "validator_message", "pointer", "keyword.rule", "keyword.allowed", "keyword.expected", "keyword.found", "keyword.name", "keyword.arm", "keyword.actual_type", "keyword.grammar", "keyword.construct", "keyword.inner", "keyword.type_name", "keyword.option", "keyword.other", "keyword.count", "keyword.limit", "keyword.position", "suggestions", "offending_properties", "replacement", "certain"],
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
        supplies: &["reason", "revision", "property", "target", "reference", "name", "value", "expanded", "failure", "shape_failure", "grammar", "character", "placeholder_type",
            "glob_error", "git_error", "link_failure", "link", "validator_message", "keyword.rule", "keyword.allowed", "keyword.expected", "keyword.found", "keyword.name", "keyword.arm", "keyword.actual_type", "keyword.grammar", "keyword.construct", "keyword.inner", "keyword.type_name", "keyword.option", "keyword.other", "keyword.count", "keyword.limit", "keyword.position", "parser_message", "rule", "number", "next", "certain"],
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
            "parser_message", "validator_message", "keyword.rule", "keyword.allowed", "keyword.expected", "keyword.found", "keyword.name", "keyword.arm", "keyword.actual_type", "keyword.grammar", "keyword.construct", "keyword.inner", "keyword.type_name", "keyword.option", "keyword.other", "keyword.count", "keyword.limit", "keyword.position", "bundle", "field", "version", "expected_digest", "actual_digest",
            "link", "kinds", "rows_property", "namespace", "member_name", "owned_key", "root", "host", "recorded", "functions[].name",
            "functions[].cause", "functions[].pointer", "cause", "failure",
            "grammar", "construct", "inner", "type_name", "option", "grammar_other", "grammar_name", "expected", "found",
            "limit", "position", "count", "actual_type", "catalog", "callable", "callable_other",
            "manifests", "function", "declared_name", "hosts", "absent", "certain"],
    },
    ProducerContract {
        id: "claudine.claudine_error",
        owner: "claudine/lib/src/diagnostics/user_events.rs::from_claudine_error",
        codes: &["config/invalid-value", "config/malformed", "config/malformed-path", "config/missing-file"],
        supplies: &["reason", "file", "parser_message", "policy_source", "provider", "value", "from", "to", "name",
            "other", "candidates", "providers", "rule", "path", "path_fault", "position"],
    },
    ProducerContract {
        id: "claudine.retired_guardrails",
        owner: "claudine/lib/src/composition/guardrails.rs::retired_guardrails_warning",
        codes: &["config/invalid-value"],
        supplies: &["reason", "consequence", "certain"],
    },
    ProducerContract {
        id: "claudine.config_problem",
        owner: "claudine/lib/src/diagnostics/user_events.rs::from_config_problem",
        codes: &["config/invalid-value", "config/malformed"],
        supplies: &["reason", "property", "name", "parser_message", "rule", "actual_type", "value", "minimum", "minimum_items",
            "pattern", "missing_key", "replacement", "validator_message", "keyword.rule", "keyword.allowed", "keyword.expected", "keyword.found", "keyword.name", "keyword.arm", "keyword.actual_type", "keyword.grammar", "keyword.construct", "keyword.inner", "keyword.type_name", "keyword.option", "keyword.other", "keyword.count", "keyword.limit", "keyword.position", "other", "entry_kind", "os_error", "path"],
    },
    ProducerContract {
        id: "claudine.document_check_config",
        owner: "claudine/cli/src/commands/document_check/mod.rs::report_configuration",
        codes: &["config/invalid-value", "config/malformed", "config/malformed-path", "config/missing-file"],
        supplies: &["reason", "revision", "property", "target", "reference", "name", "value", "expanded",
            "validator_message", "keyword.rule", "keyword.allowed", "keyword.expected", "keyword.found", "keyword.name", "keyword.arm", "keyword.actual_type", "keyword.grammar", "keyword.construct", "keyword.inner", "keyword.type_name", "keyword.option", "keyword.other", "keyword.count", "keyword.limit", "keyword.position", "parser_message", "next", "real_run", "certain"],
    },
    ProducerContract {
        id: "claudine.composition_error_config",
        owner: "claudine/lib/src/composition/error/user_events.rs::attach_user_event",
        codes: &["config/invalid-value"],
        supplies: &["reason", "name", "value", "certain"],
    },
    // phase-3:expressions (entries for expression/*, interpolate/*, condition/*, collection/* go below this line)
    ProducerContract {
        id: "darkmatter.expression_events",
        owner: "darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs::{expression,call,collection,defer_expression,defer_call,defer_unknown_context_variable,attach_warning}",
        codes: EXPRESSION_CODES,
        supplies: EXPRESSION_FACTS,
    },
    ProducerContract {
        id: "darkmatter.expression_lifecycle",
        owner: "darkmatter/lib/src/user_events/execution.rs::{lifecycle_error,error_diagnostics}",
        codes: &["expression/malformed", "expression/not-allowed", "expression/arguments/invalid-value"],
        supplies: &["reason", "property", "name", "literal", "expression", "suggestion", "syntax", "expected", "found", "action", "rule",
            "subject", "parameters", "value", "actual_type", "count", "minimum", "maximum", "accepted", "certain"],
    },
    ProducerContract {
        id: "darkmatter.icmp_refusal",
        owner: "darkmatter/lib/src/markdown/compose/icmp.rs::IcmpAuthority::run",
        codes: &["expression/not-allowed"],
        supplies: &["reason", "name", "reference", "permission", "consequence", "certain"],
    },
    ProducerContract {
        id: "darkmatter.expression_glob",
        owner: "darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs::glob_placement",
        codes: &["expression/arguments/invalid-value", "expression/not-allowed"],
        supplies: &["reason", "name", "reference", "parser_message", "base_dir", "value", "certain"],
    },
    ProducerContract {
        id: "darkmatter.slot_admission",
        owner: "darkmatter/lib/src/user_events/document_schema.rs::slot_record",
        codes: &["expression/malformed", "expression/not-allowed"],
        supplies: &["reason", "expression", "certain"],
    },
    ProducerContract {
        id: "darkmatter.list_template_expression",
        owner: "darkmatter/lib/src/user_events/document_schema.rs::list_error",
        codes: EXPRESSION_CODES,
        supplies: LIST_EXPRESSION_FACTS,
    },
    ProducerContract {
        id: "darkmatter.undefined_value",
        owner: "darkmatter/lib/src/user_events/interpolation.rs::UndefinedValue::occurrence",
        codes: &["interpolate/undefined-untyped", "condition/undefined-untyped"],
        supplies: &["name", "suggestion", "member", "declared_type", "site", "consequence", "certain"],
    },
    ProducerContract {
        id: "darkmatter.constant_false_condition",
        owner: "darkmatter/lib/src/markdown/compose/conditions.rs::ConditionSite::evaluate_gate",
        codes: &["condition/always-false"],
        supplies: &["directive", "certain"],
    },
    ProducerContract {
        id: "darkmatter.collection_recovered",
        owner: "darkmatter/lib/src/markdown/compose/call_precheck.rs::advisory_warnings",
        codes: &["collection/untyped-source"],
        supplies: &["reason", "reference", "directive", "certain"],
    },
    ProducerContract {
        id: "dmls.expression_events",
        owner: "darkmatter/dmls/src/{providers/dsl.rs,providers/collections.rs,diagnostics/frontmatter.rs,diagnostics/nested_span.rs,diagnostics/call_check.rs,diagnostics/document_events.rs}",
        codes: EXPRESSION_CODES,
        supplies: DMLS_EXPRESSION_FACTS,
    },
    ProducerContract {
        id: "dmls.undefined_value",
        owner: "darkmatter/dmls/src/diagnostics/user_events.rs::attach",
        codes: &["interpolate/undefined-untyped", "condition/undefined-untyped"],
        supplies: &["name", "suggestion", "member", "declared_type", "site", "certain"],
    },
    ProducerContract {
        id: "claudine.expression_facts",
        owner: "claudine/lib/src/composition/error/user_events.rs::expression_facts",
        codes: &["expression/malformed", "expression/not-allowed", "expression/invalid-type", "expression/arguments/invalid-value"],
        supplies: &["reason", "property", "name", "literal", "expression", "suggestion", "syntax", "expected", "found", "action",
            "rule", "subject", "parameters", "value", "count", "minimum", "maximum", "accepted", "event", "command", "task",
            "actual_type", "certain"],
    },
    // phase-3:references (entries for transclude/*, link/*, image/* go below this line)
    ProducerContract {
        id: "darkmatter.document_reference",
        owner: "darkmatter/lib/src/user_events/document_reference.rs::{attach,facts}",
        codes: &["transclude/missing-file", "transclude/malformed-path", "transclude/malformed-url", "transclude/missing",
            "transclude/not-readable", "transclude/not-approved/non-interactive", "link/missing-file", "link/malformed",
            "link/malformed-url", "link/missing-anchor", "link/empty", "image/missing-file", "image/malformed-url", "image/empty",
            "image/unsupported"],
        supplies: &["reason", "reference", "construct", "failure", "literal_glob", "parser_message", "anchor", "supplier", "supplier_action", "supplier_key", "supplier_event", "setter_argument", "base",
            "resolved", "searched", "suggestions", "certain"],
    },
    ProducerContract {
        id: "darkmatter.document_events.references",
        owner: "darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs::{file_placement,transclusion_placement,toc_placement,file_links_placement,reference_placement,glob_placement,reference_failure_placement,markdown_placement,expression_placement}",
        codes: &["transclude/malformed-path", "transclude/malformed-url", "transclude/missing-file", "transclude/not-ready",
            "transclude/not-readable", "transclude/invalid-option", "transclude/cycle", "transclude/conflict", "transclude/not-approved",
            "transclude/not-approved/non-interactive", "transclude/not-approved/rejected"],
        supplies: &["reason", "reference", "construct", "name", "directive", "option", "value", "file", "binary", "property", "failure",
            "targets", "chain", "variable", "scheme", "os_error", "parser_message", "provider_message", "remote_failure", "host", "permission", "literal_glob",
            "supplier", "supplier_action", "supplier_key", "supplier_event", "setter_argument", "base", "resolved", "searched", "suggestions", "expression", "via", "certain"],
    },
    ProducerContract {
        id: "darkmatter.link_title",
        owner: "darkmatter/lib/src/markdown/compose/context/report.rs::ComposeWarning::from_link_title",
        codes: &["link/malformed", "link/deprecated"],
        supplies: &["reason", "reference", "ignored", "certain"],
    },
    ProducerContract {
        id: "darkmatter.execution.references",
        owner: "darkmatter/lib/src/user_events/execution.rs::{attach_error,effect_error}",
        codes: &["link/malformed", "transclude/missing-file", "transclude/not-approved/rejected"],
        supplies: &["reason", "reference", "file", "directive", "host", "operation", "certain"],
    },
    ProducerContract {
        id: "darkmatter.link_normalization.links",
        owner: "darkmatter/lib/src/markdown/compose/link_normalization.rs::{preserved_destination_warning,normalization_failure_warning}",
        codes: &["link/not-portable", "link/malformed"],
        supplies: &["reason", "reference", "consequence", "certain"],
    },
    ProducerContract {
        id: "darkmatter.list_template_references",
        owner: "darkmatter/lib/src/user_events/document_schema.rs::list_error",
        codes: &["transclude/missing-file", "transclude/not-readable", "transclude/malformed-path", "transclude/malformed-url",
            "transclude/not-ready", "transclude/not-approved/non-interactive"],
        supplies: &["reason", "reference", "name", "failure", "os_error", "provider_message", "remote_failure", "parser_message", "host", "permission",
            "scheme", "variable", "literal_glob", "base", "resolved", "searched", "suggestions", "expression", "via", "property",
            "list.key", "list.row", "list.id", "certain"],
    },
    ProducerContract {
        id: "dmls.dsl_transclusions",
        owner: "darkmatter/dmls/src/providers/dsl.rs::transclusion_diagnostics",
        codes: &["transclude/missing", "transclude/missing-file", "transclude/malformed-path", "transclude/not-ready",
            "transclude/not-readable", "transclude/not-approved/non-interactive", "transclude/cycle"],
        supplies: &["reason", "name", "directive", "reference", "targets", "failure", "literal_glob", "chain", "certain"],
    },
    ProducerContract {
        id: "dmls.wiki_links",
        owner: "darkmatter/dmls/src/providers/wiki.rs::{push_resolution_diagnostic,push_info_diagnostic,push_portability_diagnostic}",
        codes: &["link/missing-file", "link/malformed", "link/missing-anchor", "link/empty"],
        supplies: &["reason", "reference", "construct", "anchor", "certain"],
    },
    ProducerContract {
        id: "dmls.link_diagnostics",
        owner: "darkmatter/dmls/src/providers/diagnostics.rs::link_diagnostics",
        codes: &["link/missing-file", "link/malformed", "link/malformed-url", "link/missing-anchor"],
        supplies: &["reason", "reference", "failure", "literal_glob", "certain"],
    },
    // phase-3:documents (entries for data/*, directive/*, code-block/*, heading/*, style/*, body/* go below this line)
    ProducerContract {
        id: "darkmatter.document_events.data",
        owner: "darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs::{data_placement,data_problem_placement,data_facts}",
        codes: &["data/ambiguous", "data/invalid-option", "data/invalid-type", "data/malformed", "data/not-allowed", "data/unsupported"],
        supplies: &["reason", "contract", "name", "object_arm", "list_arm", "element", "arm", "type_name", "file", "extension",
            "format", "parser_error", "names", "fields", "line", "columns[].column", "columns[].name", "columns[].collides_with",
            "columns[].key", "expected_type", "actual_type", "violation", "constraint", "option", "value", "item", "expression", "via", "supplier", "supplier_action", "supplier_key", "supplier_event", "setter_argument", "property", "data_location.file",
            "data_location.pointer", "data_location.line", "data_location.column", "data_location.byte_offset", "certain"],
    },
    ProducerContract {
        id: "darkmatter.document_events.directives",
        owner: "darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs::{markdown_placement,collection_placement,transclusion_placement,toc_placement,file_links_placement,reference_placement,glob_refusal_placement}",
        codes: &["directive/unclosed", "directive/unopened", "directive/malformed", "directive/invalid-option", "directive/not-allowed"],
        supplies: &["reason", "directive", "opening", "failure", "other_option", "expected", "found", "syntax", "parser_message", "text",
            "option", "value", "reference", "actual_type", "expected_type", "base_dir", "certain"],
    },
    ProducerContract {
        id: "darkmatter.execution.directives",
        owner: "darkmatter/lib/src/user_events/execution.rs::error_diagnostics",
        codes: &["directive/unclosed", "directive/invalid-option"],
        supplies: &["reason", "directive", "opening", "option", "reference", "parser_message", "certain"],
    },
    ProducerContract {
        id: "darkmatter.document_events.headings",
        owner: "darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs::{transclusion_placement,defer_heading_overflow,attach_warning}",
        codes: &["heading/invalid-value"],
        supplies: &["reason", "name", "would_become", "certain"],
    },
    ProducerContract {
        id: "darkmatter.normalization_records",
        owner: "darkmatter/lib/src/user_events/document_schema.rs::normalization_records",
        codes: &["heading/conflict", "heading/invalid-value"],
        supplies: &["reason", "name", "position", "level", "root_level", "previous_level", "count", "target", "would_become", "certain"],
    },
    ProducerContract {
        id: "darkmatter.document_events.styles",
        owner: "darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs::{style_warning,style_problem,style_kind_placement,markdown_placement}",
        codes: &["style/conflict", "style/deprecated", "style/empty", "style/invalid-type", "style/invalid-value", "style/unknown"],
        supplies: &["reason", "property", "via", "argument", "suggestions", "actual_type", "expected_type", "value",
            "rule", "allowed", "parser_message", "first", "second", "name", "key", "certain"],
    },
    ProducerContract {
        id: "darkmatter_cli.style_inputs",
        owner: "darkmatter/cli/src/render_style.rs::{setter_layer,unsupported,located_failure}",
        codes: &["style/invalid-type", "style/invalid-value"],
        supplies: &["reason", "property", "value", "via", "parser_message", "reference", "file", "name", "actual_type", "certain"],
    },
    ProducerContract {
        id: "darkmatter_cli.inline_rule",
        owner: "darkmatter/cli/src/commands/render.rs::inline_rule_record",
        codes: &["style/deprecated"],
        supplies: &["reason", "property", "via", "suggestions", "certain"],
    },
    ProducerContract {
        id: "darkmatter_cli.empty_body",
        owner: "darkmatter/cli/src/commands/compose/combined.rs::empty_body_finding",
        codes: &["body/empty"],
        supplies: &["reason", "blocks[].line", "blocks[].authored_column", "blocks[].condition", "certain"],
    },
    ProducerContract {
        id: "dmls.directives",
        owner: "darkmatter/dmls/src/providers/{dsl.rs::{unknown_directive_diagnostics,malformed_option_diagnostics,block_pairing_diagnostics,disclosure_diagnostics,fence_language_diagnostics},collections.rs::diagnostics}",
        codes: &["directive/unknown", "directive/invalid-option", "directive/unopened", "directive/unclosed", "directive/malformed",
            "code-block/unknown"],
        supplies: &["reason", "name", "option", "value", "directive", "opening", "failure", "other_option", "expected", "found", "syntax",
            "suggestions", "certain"],
    },
    ProducerContract {
        id: "dmls.template_directives",
        owner: "darkmatter/dmls/src/diagnostics/frontmatter.rs::user_event_template_diagnostics",
        codes: &["directive/unknown", "directive/invalid-option", "directive/unopened", "directive/unclosed", "directive/not-allowed"],
        supplies: &["reason", "property", "name", "certain"],
    },
    ProducerContract {
        id: "dmls.heading_slugs",
        owner: "darkmatter/dmls/src/providers/diagnostics.rs::duplicate_heading_diagnostics",
        codes: &["heading/conflict"],
        supplies: &["reason", "name", "slug", "certain"],
    },
    ProducerContract {
        id: "dmls.style_keys",
        owner: "darkmatter/dmls/src/diagnostics/frontmatter.rs::style_diagnostics",
        codes: &["style/unknown", "style/deprecated"],
        supplies: &["reason", "property", "via", "suggestions", "certain"],
    },
    ProducerContract {
        id: "claudine.composition_error_documents",
        owner: "claudine/lib/src/composition/error/user_events.rs::attach_user_event",
        codes: &["body/empty", "directive/malformed"],
        supplies: &["reason", "blocks[].line", "blocks[].authored_column", "blocks[].condition", "input", "overrides", "property",
            "directive", "failure", "option", "other_option", "expected", "found", "syntax", "text", "certain"],
    },
    ProducerContract {
        id: "claudine_cli.document_check_body",
        owner: "claudine/cli/src/commands/document_check/preview.rs::push_empty_body",
        codes: &["body/empty"],
        supplies: &["reason", "blocks[].line", "blocks[].authored_column", "blocks[].condition", "input", "certain"],
    },
    // phase-4:lifecycle (entries for lifecycle/* other than not-allowed, and loop/* go below this line)
    ProducerContract {
        id: "darkmatter.lifecycle_grammar",
        owner: "darkmatter/lib/src/user_events/execution.rs::lifecycle_error",
        codes: &["lifecycle/conflict", "lifecycle/unknown", "lifecycle/invalid-type", "lifecycle/invalid-value", "lifecycle/removed"],
        supplies: &["reason", "property", "name", "action", "suggestion", "expected", "actual_type", "expression",
            "replacement", "rule", "subject", "parameters", "count", "maximum", "accepted", "certain"],
    },
    ProducerContract {
        id: "darkmatter.lifecycle_call",
        owner: "darkmatter/lib/src/lifecycle/error.rs::facts",
        codes: &["expression/malformed", "expression/arguments/missing", "expression/arguments/too-many",
            "expression/arguments/invalid-type", "lifecycle/invalid-value/call-shape", "lifecycle/invalid-value/set-destination",
            "lifecycle/not-allowed/shell-call"],
        supplies: &["reason", "property", "event", "action", "expression", "via", "syntax", "expected", "found", "failure", "binding",
            "protected", "field", "entry_type", "value", "name", "argument_count", "minimum", "maximum", "signatures",
            "mapping_options", "arguments[].signature", "arguments[].parameter", "arguments[].position", "arguments[].expected_type",
            "arguments[].actual_type", "certain"],
    },
    // A call action's outer verb that the passive check proves wrong: the
    // binding verdict of any rejected call, plus the lifecycle call's facts.
    ProducerContract {
        id: "darkmatter.lifecycle_call_check",
        owner: "darkmatter/lib/src/lifecycle/validate.rs::classify_outer_verb_rejection",
        codes: &["expression/arguments/ambiguous", "expression/arguments/invalid-type", "expression/arguments/missing",
            "expression/arguments/too-many"],
        supplies: &["reason", "name", "property", "event", "mapping_options", "signatures", "exact", "argument_count", "minimum", "maximum",
            "arguments[].signature", "arguments[].parameter", "arguments[].position", "arguments[].expected_type",
            "arguments[].actual_type", "arguments[].problem", "certain"],
    },
    ProducerContract {
        id: "darkmatter.lifecycle_expression",
        owner: "darkmatter/lib/src/user_events/execution.rs::attach_error",
        codes: &["lifecycle/invalid-value"],
        supplies: &["reason", "value_rule", "value", "name", "found", "certain"],
    },
    ProducerContract {
        id: "darkmatter.lifecycle_run_failure",
        owner: "darkmatter/lib/src/user_events/execution.rs::attach_run_failure",
        codes: &["lifecycle/unknown", "lifecycle/invalid-value", "lifecycle/failed"],
        supplies: &["reason", "property", "event", "name", "action", "target", "exit_code", "edit_failure", "editor", "certain"],
    },
    ProducerContract {
        id: "darkmatter.lifecycle_action_failure",
        owner: "darkmatter/lib/src/lifecycle/context.rs::{from_action_failure_with,from_action_fault_with,from_explicit_error_with}",
        codes: &["lifecycle/failed"],
        supplies: &["reason", "action", "action_failure", "command", "reference", "actual_type", "name", "os_error", "failure",
            "reference_failure", "variable", "scheme", "declaration", "event", "authored_message", "certain"],
    },
    ProducerContract {
        id: "dmls.lifecycle_host_events",
        owner: "darkmatter/dmls/src/diagnostics/frontmatter.rs::host_diagnostics",
        codes: &["lifecycle/unknown"],
        supplies: &["reason", "event", "host", "certain"],
    },
    ProducerContract {
        id: "claudine.lifecycle_facts",
        owner: "claudine/lib/src/composition/error/user_events/lifecycle_facts.rs::facts",
        codes: &["lifecycle/conflict", "lifecycle/unknown", "lifecycle/invalid-type", "lifecycle/invalid-value", "lifecycle/removed",
            "lifecycle/failed", "loop/never-ends"],
        supplies: &["reason", "property", "name", "action", "suggestion", "expected", "actual_type", "replacement",
            "rule", "subject", "parameters", "value", "count", "minimum", "maximum", "accepted", "expression", "expected_count",
            "allowed", "stage", "target", "exit_code", "edit_failure", "editor", "owner", "iteration", "action_index", "total_actions",
            "authored_message", "limit", "certain"],
    },
    ProducerContract {
        id: "claudine.lifecycle_action_failure",
        owner: "claudine/lib/src/composition/lifecycle/context.rs::{action_occurrence,from_explicit_error}",
        codes: &["lifecycle/failed"],
        supplies: &["reason", "action", "action_failure", "name", "declaration", "os_error", "event", "authored_message"],
    },
    // phase-4:sequence (entries for sequence/* go below this line)
    ProducerContract {
        id: "claudine.sequence_facts",
        owner: "claudine/lib/src/composition/error/user_events/sequence_facts.rs::facts",
        codes: &["sequence/conflict", "sequence/invalid-type", "sequence/missing", "sequence/missing-file", "sequence/not-allowed"],
        supplies: &["reason", "property", "step", "executables", "group", "target", "tasks", "chain", "limit", "catalog",
            "suggestions", "executable", "reference", "class", "actual_type", "offset", "failed_at", "item", "operator", "field",
            "expression", "rule", "subject", "other", "task", "value", "document", "event", "failure", "literal_glob", "resolved", "key",
            "option", "inline", "allowed", "suggestion", "expected_count", "argument_count", "format", "source",
            "row", "name", "certain", "resolution.kind", "resolution.effective_kind", "resolution.base_dir",
            "resolution.repository_root", "resolution.resolved", "resolution.candidates[].path",
            "resolution.candidates[].provenance", "resolution.candidates[].disposition"],
    },
    ProducerContract {
        id: "claudine_cli.document_check_sequence",
        owner: "claudine/cli/src/commands/document_check/tasks.rs::{multiple_executables,no_executable}",
        codes: &["sequence/conflict", "sequence/missing"],
        supplies: &["reason", "executables", "document", "yaml_source", "certain"],
    },
    ProducerContract {
        id: "darkmatter.missing_document.sequence",
        owner: "darkmatter/lib/src/findings/reference.rs::missing_document_admitted",
        codes: &["sequence/missing-file"],
        supplies: &["reason", "reference", "property", "failure", "literal_glob", "base", "resolved", "searched", "suggestions",
            "certain"],
    },
    ProducerContract {
        id: "dmls.sequence_states",
        owner: "darkmatter/dmls/src/overlay/sequence_states.rs::{no_action,States::keys,observe_dispatch}",
        codes: &["sequence/missing", "sequence/not-allowed"],
        supplies: &["reason", "document", "source", "property", "row", "name", "certain"],
    },
    // phase-4:results (entries for command/*, changes/*, output/* go below this line)
    ProducerContract {
        id: "darkmatter.execution.results",
        owner: "darkmatter/lib/src/user_events/execution.rs::{effect_error,post_failure,attach_error}",
        codes: &["command/malformed-url", "output/invalid-value"],
        supplies: &["reason", "operation", "parser_message", "scheme", "url", "label", "renderer_message", "feature", "target",
            "certain"],
    },
    ProducerContract {
        id: "darkmatter.document_events.setters",
        owner: "darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs::markdown_placement",
        codes: &["command/malformed"],
        supplies: &["reason", "key", "property", "value", "via", "file", "certain"],
    },
    ProducerContract {
        id: "darkmatter_cli.frontmatter_arguments",
        owner: "darkmatter/cli/src/commands/frontmatter.rs::{frontmatter_argument_failure,path_edit_failure,edit_in_place}",
        codes: &["command/invalid-value", "output/empty"],
        supplies: &["reason", "property", "properties", "actual_type", "count", "certain"],
    },
    ProducerContract {
        id: "darkmatter_cli.command_inputs",
        owner: "darkmatter/cli/src/{commands/render.rs::no_input,commands/schema/triggers.rs::triggers_value,render_style.rs::refusal}",
        codes: &["command/invalid-value"],
        supplies: &["reason", "reference", "command", "parser_message", "certain"],
    },
    ProducerContract {
        id: "claudine.result_facts",
        owner: "claudine/lib/src/composition/error/user_events/result_facts.rs::facts",
        codes: &["command/invalid-value", "command/invalid-type", "output/invalid-value", "output/empty", "output/unchanged"],
        supplies: &["reason", "command", "kind", "key", "reference", "cause", "property", "form", "failure", "agent_edit",
            "parser_message", "problems[].property", "problems[].kind", "problems[].reason", "problems[].minimum",
            "problems[].minimum_items", "problems[].pattern", "problems[].suggestions", "problems[].replacement", "problems[].validator_message", "problems[].keyword.rule", "problems[].keyword.allowed", "problems[].keyword.expected", "problems[].keyword.found", "problems[].keyword.name", "problems[].keyword.arm", "problems[].keyword.actual_type", "problems[].keyword.grammar", "problems[].keyword.construct", "problems[].keyword.inner", "problems[].keyword.type_name", "problems[].keyword.option", "problems[].keyword.other", "problems[].keyword.count", "problems[].keyword.limit", "problems[].keyword.position", "certain"],
    },
    ProducerContract {
        id: "claudine.claudine_error.commands",
        owner: "claudine/lib/src/diagnostics/user_events.rs::from_claudine_error",
        codes: &["command/malformed-url", "command/invalid-value"],
        supplies: &["reason", "parser_message", "provider", "rule"],
    },
    ProducerContract {
        id: "claudine.runtime_results",
        owner: "claudine/lib/src/diagnostics/user_events.rs::from_runtime_kind",
        codes: &["output/missing", "output/empty", "output/unchanged", "output/invalid-value", "changes/missing", "changes/unexpected"],
        supplies: &["reason", "provider", "model", "session_id", "exit_code", "provider_message"],
    },
    ProducerContract {
        id: "darkmatter.required_property",
        owner: "darkmatter/lib/src/user_events/prompt_completion.rs::RequiredPropertyDetail::finding",
        codes: &["output/required-property"],
        supplies: &["property", "problem", "certainty"],
    },
    ProducerContract {
        id: "claudine_cli.cli_arguments",
        owner: "claudine/cli/src/{output/error_walker.rs::{selected_occurrence,ownership_detail},commands/compose/{mod.rs::DurationFlagError,setters.rs::CallerSetterError}}",
        codes: &["command/invalid-value", "command/invalid-type", "command/malformed"],
        supplies: &["reason", "command", "option", "position", "value", "parser_message", "property", "provider", "failure",
            "readings[].provider", "readings[].accepts", "readings[].takes_word", "provider_command", "count", "minimum", "expected_type", "actual_type",
            "duration_fault", "unit"],
    },
    ProducerContract {
        id: "claudine_cli.wrapper_arguments",
        owner: "claudine/cli/src/commands/{wrap/flags.rs::WrapperArgumentError,wrap/system_prompt.rs::SystemPromptDeliveryError,compose/setters.rs::project_caller_flags}",
        codes: &["command/invalid-value"],
        supplies: &["reason", "option", "provider", "value", "count", "maximum", "property", "certain"],
    },
    ProducerContract {
        id: "claudine_cli.document_check_arguments",
        owner: "claudine/cli/src/commands/document_check/mod.rs::{invalid_arguments,run}",
        codes: &["command/invalid-value", "command/invalid-type", "command/malformed"],
        supplies: &["reason", "option", "expected_type", "actual_type", "parser_message", "property", "provider", "failure",
            "readings[].provider", "readings[].accepts", "readings[].takes_word", "provider_command", "count", "minimum", "certain"],
    },
    // phase-5:darkmatter-runtime (Darkmatter lib, CLI, and DMLS producers of shell/*, system/*, internal/*, session/interrupted go below this line)
    ProducerContract {
        id: "darkmatter.execution.shell",
        owner: "darkmatter/lib/src/{user_events/execution.rs::{attach_error,shell_error,shell_exit,template_target_facts,lifecycle_error},markdown/compose/context/report.rs::ComposeWarning::with_recovery}",
        codes: &["shell/failed", "shell/malformed", "shell/not-approved/rejected", "shell/not-approved/non-interactive", "shell/timed-out"],
        supplies: &["reason", "command", "property", "via", "exit_code", "stderr", "os_error", "timeout_ms", "recovery", "syntax", "quote", "accepted", "target", "stream", "operator", "option", "count", "value", "change", "count_before", "count_after", "action", "before", "after", "branch", "resolved", "suggestion", "pair", "pairing", "closer", "opening", "found", "suffix_failure", "suffix", "other_suffix", "grammar", "target_failure", "program", "path", "extension", "name", "dependency", "suggested_rules", "suggested_rules[].rules", "save_target", "exclusion.file", "exclusion.revision", "exclusion.entry", "certain"],
    },
    ProducerContract {
        id: "darkmatter.execution.shell_allowlist",
        owner: "darkmatter/lib/src/user_events/execution.rs::config_problem",
        codes: &["shell/allowlist/malformed"],
        supplies: &["reason", "revision", "property", "target", "value", "name", "failure", "shape_failure", "grammar", "character", "placeholder_type", "validator_message", "certain"],
    },
    ProducerContract {
        id: "darkmatter.execution.system",
        owner: "darkmatter/lib/src/user_events/execution.rs::{attach_error,attach_file_io,effect_error,post_failure,request_failure,editor_facts,shell_error,config_problem,attach_warning}",
        codes: &["system/file/not-allowed", "system/file/not-readable", "system/file/not-writable", "system/file/unrepresentable-reference", "system/network/error-response", "system/network/failed", "system/network/slow", "system/network/unreachable", "system/program/launch-failed", "session/interrupted"],
        supplies: &["reason", "operation", "path", "root", "destination", "stream", "io_kind", "os_error", "git_error", "directive", "url", "status_code", "redirect_location", "header", "revision", "property", "target", "reference", "step", "variable", "command", "editor", "requested", "exit_code", "certain"],
    },
    ProducerContract {
        id: "darkmatter.cancellation",
        owner: "darkmatter/lib/src/lifecycle/cancellation.rs::CancellationCause::error_with",
        codes: &["session/interrupted"],
        supplies: &["reason"],
    },
    ProducerContract {
        id: "darkmatter.internal",
        owner: "darkmatter/lib/src/user_events/{execution.rs::{attach_error,effect_error,shell_error,config_problem,attach_warning},document_schema.rs::{schema_error_records,list_error,normalization_records,slot_resolution_record}}, darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs::Placement::invariant",
        codes: &["internal/bug"],
        supplies: &["invariant", "operation", "name", "expression", "command", "property", "group", "certain"],
    },
    ProducerContract {
        id: "darkmatter.document_reference.system",
        owner: "darkmatter/lib/src/user_events/document_reference.rs::attach, darkmatter/lib/src/markdown/reference/validate.rs::remote_facts",
        codes: &["system/file/not-readable", "system/network/error-response", "system/network/failed", "system/network/slow", "system/network/unreachable", "internal/bug"],
        supplies: &["reason", "reference", "construct", "failure", "via", "url", "status_code", "timeout_ms", "operation", "invariant", "certain"],
    },
    ProducerContract {
        id: "darkmatter.validation_detail.system",
        owner: "darkmatter/lib/src/user_events/document_schema.rs::{validation_detail,validation_summaries}",
        codes: &["system/file/not-readable"],
        supplies: &["reason", "property", "via", "schema_path", "reference", "failure", "certain", "validation_problems[].code", "validation_problems[].reason", "validation_problems[].property", "validation_problems[].via", "validation_problems[].origin", "validation_problems[].schema_path", "validation_problems[].location.file", "validation_problems[].location.line", "validation_problems[].location.column", "validation_problems[].location.section", "validation_problems[].arm_index", "validation_problems[].description", "validation_problems[].validator_message", "validation_problems[].keyword.rule", "validation_problems[].keyword.allowed", "validation_problems[].keyword.expected", "validation_problems[].keyword.found", "validation_problems[].keyword.name", "validation_problems[].keyword.arm", "validation_problems[].keyword.actual_type", "validation_problems[].keyword.grammar", "validation_problems[].keyword.construct", "validation_problems[].keyword.inner", "validation_problems[].keyword.type_name", "validation_problems[].keyword.option", "validation_problems[].keyword.other", "validation_problems[].keyword.count", "validation_problems[].keyword.limit", "validation_problems[].keyword.position", "validation_problems[].replacement", "validation_problems[].offending_properties", "validation_problems[].suggestions", "validation_problems[].reference", "validation_problems[].failure", "validation_problems[].minimum_items", "validation_problems[].minimum", "validation_problems[].pattern", "validation_problems[].missing_key", "validation_problems[].union_type_mismatch", "validation_problems[].union_rules[].arm", "validation_problems[].union_rules[].kind", "validation_problems[].union_rules[].expected_type", "validation_problems[].union_rules[].minimum", "validation_problems[].union_rules[].pattern", "validation_problems[].schema_default.path", "validation_problems[].schema_default.schema_location", "validation_problems[].schema_default.schema_file"],
    },
    ProducerContract {
        id: "darkmatter.registration.system",
        owner: "darkmatter/lib/src/config/registration.rs::{Refusal::classified,Labeled::into_diagnostic}",
        codes: &["system/file/not-readable"],
        supplies: &["reason", "os_error", "reference", "name", "property", "certain"],
    },
    ProducerContract {
        id: "darkmatter.link_normalization.system",
        owner: "darkmatter/lib/src/markdown/compose/link_normalization.rs::normalization_failure_warning",
        codes: &["system/file/not-readable"],
        supplies: &["reason", "reference", "operation", "path", "io_kind", "os_error", "certain"],
    },
    ProducerContract {
        id: "darkmatter.grant_not_saved",
        owner: "darkmatter/lib/src/{config/permissions/persist.rs::NotSaved::event_detail,markdown/schemas/slots/grants/gate.rs::save_file_approval,markdown/compose/shell_expansion/types.rs::save_user_rule}",
        codes: &["system/file/not-writable"],
        supplies: &["reason", "operation", "save_failure", "path", "certain"],
    },
    ProducerContract {
        id: "darkmatter_cli.system_inputs",
        owner: "darkmatter/cli/src/{render_style.rs::load_style_file,commands/schema/detect.rs::detect_value,commands/init.rs::failure,io/mod.rs::{DocumentInputFailure::diagnostics,DocumentArgumentError::diagnostic}}",
        codes: &["system/file/not-readable", "system/file/not-writable", "internal/bug"],
        supplies: &["reason", "operation", "path", "stream", "io_kind", "os_error", "reference", "failure", "via", "write_failure", "invariant", "certain"],
    },
    ProducerContract {
        id: "dmls.system_links",
        owner: "darkmatter/dmls/src/providers/diagnostics.rs::link_diagnostics",
        codes: &["system/file/not-readable"],
        supplies: &["reason", "reference", "failure", "certain"],
    },
    ProducerContract {
        id: "dmls.shell_directives",
        owner: "darkmatter/dmls/src/providers/dsl.rs::{shell_diagnostics,blocked_shell_diagnostic}",
        codes: &["shell/malformed", "shell/not-approved/rejected"],
        supplies: &["reason", "suffix_failure", "suffix", "other_suffix", "command", "certain"],
    },
    // phase-5:claudine-agent-session (Claudine producers of agent/* and session/* other than session/interrupted go below this line)
    ProducerContract {
        id: "claudine.signals",
        owner: "claudine/lib/src/diagnostics/user_events.rs::from_signal",
        codes: &["agent/plan-capped", "agent/plan-capped/5-hour", "agent/plan-capped/weekly", "agent/rate-limited", "agent/out-of-credit",
            "agent/not-authorized", "agent/not-authorized/logged-out", "agent/malformed", "agent/unsupported", "agent/unknown",
            "session/incomplete", "session/timed-out/silence", "session/timed-out/wall-clock", "session/runaway/exit-pattern",
            "session/runaway/repeating", "session/runaway/too-much-output"],
        supplies: &["reason", "provider", "provider_message", "taint", "scope", "reset_at", "limit_ms", "status_code", "retry_after_ms", "url",
            "auth_kind", "expired", "pattern", "cycle_len", "repeats", "lines", "bytes", "count", "version", "supported", "limit",
            "prompt"],
    },
    ProducerContract {
        id: "claudine.runtime_kinds",
        owner: "claudine/lib/src/diagnostics/user_events.rs::from_runtime_kind",
        codes: &["agent/rate-limited", "agent/plan-capped", "agent/out-of-credit", "agent/not-authorized", "agent/not-authorized/forbidden",
            "agent/not-authorized/invalid-key", "agent/not-authorized/missing-key", "agent/not-authorized/logged-out", "agent/malformed",
            "agent/launch-failed", "agent/exited", "agent/not-installed", "agent/missing", "session/context/low", "session/incomplete",
            "session/timed-out/silence", "session/timed-out/wall-clock", "session/runaway/exit-pattern", "session/runaway/repeating",
            "session/runaway/too-much-output"],
        supplies: &["reason", "provider", "model", "session_id", "exit_code", "provider_message", "line_shown", "operation", "count",
            "property", "env_vars", "executable", "url", "status_code", "reset_at", "retry_after_ms", "limit", "incomplete_count",
            "auth_kind", "expired", "scope", "limit_ms", "pattern", "cycle_len", "repeats", "lines", "bytes"],
    },
    ProducerContract {
        id: "claudine.snapshots",
        owner: "claudine/lib/src/diagnostics/user_events.rs::from_snapshot",
        codes: &["agent/plan-capped", "agent/plan-capped/5-hour", "agent/plan-capped/weekly", "agent/rate-limited", "agent/out-of-credit",
            "agent/not-authorized", "agent/not-authorized/forbidden", "agent/missing", "agent/not-installed", "agent/launch-failed",
            "agent/unsupported", "agent/exited", "agent/malformed", "session/context/low", "session/incomplete",
            "session/timed-out/silence", "session/timed-out/wall-clock", "session/runaway/exit-pattern", "session/runaway/repeating",
            "session/runaway/too-much-output"],
        supplies: &["reason", "provider", "model", "session_id", "exit_code", "line_shown", "operation", "count", "property", "env_vars",
            "executable", "url", "status_code", "reset_at", "retry_after_ms", "limit", "incomplete_count", "auth_kind", "expired",
            "scope", "limit_ms", "pattern", "cycle_len", "repeats", "lines", "bytes", "version"],
    },
    ProducerContract {
        id: "claudine.claudine_error.agents",
        owner: "claudine/lib/src/diagnostics/user_events.rs::from_claudine_error",
        codes: &["agent/not-installed", "agent/malformed", "agent/unsupported", "agent/launch-failed"],
        supplies: &["reason", "provider", "activation", "selector", "operation", "os_error", "failure", "field", "expected_type", "event"],
    },
    ProducerContract {
        id: "claudine.agent_facts",
        owner: "claudine/lib/src/composition/error/user_events/agent_facts.rs::facts",
        codes: &["agent/exited", "agent/launch-failed", "agent/rate-limited", "agent/missing", "agent/unknown", "agent/not-installed",
            "agent/unsupported", "session/conflict", "session/runaway"],
        supplies: &["reason", "task", "target", "exit_code", "iteration", "exit_reason", "provider", "model", "reset_at",
            "provider_message", "property", "env_vars", "provider_origin.file", "provider_origin.key", "provider_origin.line", "provider_origin.column", "provider_origin.supplier", "mode",
            "favorite_agent", "frontmatter_agent_present", "installed", "value", "providers", "unrecognized", "option", "failure",
            "argument", "setter", "provider_command", "minimum", "count", "interactive_source", "interactive_origin.file",
            "interactive_origin.key", "interactive_origin.line", "interactive_origin.column", "interactive_origin.supplier",
            "timeout_origin.file", "timeout_origin.key", "timeout_origin.line", "timeout_origin.column", "timeout_origin.supplier", "command", "trip", "observed", "limit", "certain"],
    },
    ProducerContract {
        id: "claudine.agent_advisory",
        owner: "claudine/lib/src/composition/report_diagnostics/warning.rs::agent_advisory_diagnostic",
        codes: &["agent/missing"],
        supplies: &["reason", "property", "certain"],
    },
    ProducerContract {
        id: "claudine_cli.document_check_selection",
        owner: "claudine/cli/src/commands/document_check/selection.rs::{installed,push_unresolved}",
        codes: &["agent/unknown", "agent/not-installed", "agent/missing"],
        supplies: &["reason", "value", "suggestion", "provider", "executable", "providers", "unrecognized", "installed", "document",
            "step_agent", "inputs_file", "real_run", "consulted[].source", "consulted[].state", "consulted[].value", "consulted[].why", "consulted[].binary", "consulted[].see", "certain"],
    },
    ProducerContract {
        id: "claudine_cli.wrapper_binary",
        owner: "claudine/cli/src/commands/wrap/mod.rs::binary_missing_error",
        codes: &["agent/not-installed"],
        supplies: &["reason", "provider", "executable", "url"],
    },
    // phase-5:claudine-runtime (Claudine producers of shell/*, system/*, internal/*, session/interrupted go below this line)
    ProducerContract {
        id: "claudine.signals.runtime",
        owner: "claudine/lib/src/diagnostics/user_events.rs::from_signal",
        codes: &["system/network/error-response", "system/network/failed", "system/file/not-readable", "system/file/not-writable",
            "session/interrupted"],
        supplies: &["reason", "provider", "provider_message", "status_code", "attempts", "operation", "path"],
    },
    ProducerContract {
        id: "claudine.runtime_kinds.runtime",
        owner: "claudine/lib/src/diagnostics/user_events.rs::from_runtime_kind",
        codes: &["session/interrupted", "system/network/failed"],
        supplies: &["reason", "provider", "provider_message", "line_shown", "exit_code", "operation", "path", "signal", "url", "status_code", "attempts"],
    },
    ProducerContract {
        id: "claudine.snapshots.runtime",
        owner: "claudine/lib/src/diagnostics/user_events.rs::from_snapshot",
        codes: &["system/file/not-allowed", "system/file/not-readable", "system/file/not-writable", "session/interrupted"],
        supplies: &["reason", "provider", "exit_code", "operation", "path", "signal"],
    },
    ProducerContract {
        id: "claudine.claudine_error.runtime",
        owner: "claudine/lib/src/diagnostics/user_events.rs::{from_claudine_error,selected}",
        codes: &["system/network/slow", "system/network/error-response", "system/network/unreachable", "system/network/failed",
            "system/file/not-allowed", "system/file/not-readable", "system/file/not-writable", "internal/bug"],
        supplies: &["reason", "operation", "status_code", "url", "io_kind", "os_error", "database_error", "git_error", "write_failure", "path", "reference", "via",
            "failure", "invariant", "rule", "root"],
    },
    ProducerContract {
        id: "claudine.harness_error",
        owner: "claudine/lib/src/diagnostics/user_events.rs::from_harness_error",
        codes: &["shell/failed", "shell/timed-out", "shell/not-approved/non-interactive", "shell/not-approved/rejected",
            "system/file/not-readable"],
        supplies: &["reason", "command", "os_error", "timeout_ms", "reference", "failure"],
    },
    ProducerContract {
        id: "claudine.set_shell_value",
        owner: "claudine/lib/src/composition/error/user_events.rs::attach_user_event",
        codes: &["shell/malformed"],
        supplies: &["reason", "property", "command", "syntax", "quote", "accepted", "target", "stream", "operator", "option", "count", "value",
            "branch", "suffix_failure", "suffix", "other_suffix", "certain"],
    },
    ProducerContract {
        id: "claudine.runtime_wrapper_facts",
        owner: "claudine/lib/src/composition/error/user_events/system_facts.rs::facts",
        codes: &["shell/failed", "shell/timed-out", "shell/not-approved/rejected", "shell/not-approved/non-interactive",
            "system/file/not-readable", "system/file/not-writable", "system/file/not-allowed", "session/interrupted", "internal/bug"],
        supplies: &["reason", "command", "property", "approved", "resolved", "changed", "stderr", "os_error", "exit_code", "timeout_ms", "operation",
            "path", "io_kind", "git_error", "reference", "failure", "invariant", "name", "certain"],
    },
    // An open-window missing approval the launch boundary marks as raised
    // under a provider bypass request; it carries the refusal's own facts.
    ProducerContract {
        id: "claudine.provider_bypass_refusal",
        owner: "claudine/lib/src/composition/error/user_events.rs::CompositionError::with_provider_bypass_requested",
        codes: &["shell/not-approved/non-interactive"],
        supplies: &["provider_bypass_requested", "reason", "command", "property", "via", "certain", "suggested_rules",
            "suggested_rules[].rules", "save_target", "exclusion.file", "exclusion.revision", "exclusion.entry"],
    },
    ProducerContract {
        id: "claudine.report_diagnostics.runtime",
        owner: "claudine/lib/src/composition/report_diagnostics/warning.rs::dropped_optional_diagnostic",
        codes: &["system/file/not-readable"],
        supplies: &["reason", "property", "consequence", "stage", "via", "reference", "failure", "pointer", "certain"],
    },
    ProducerContract {
        id: "claudine_cli.runtime_inputs",
        owner: "claudine/cli/src/{commands/wrap/system_prompt.rs::SystemPromptDeliveryError::occurrence,commands/document_check/mod.rs::run_unprepared,main.rs::render_top_level_error}",
        codes: &["system/file/not-allowed", "system/file/not-readable", "system/file/not-writable", "internal/bug"],
        supplies: &["reason", "path", "operation", "io_kind", "os_error", "invariant", "certain"],
    },
    // blast-radius (entries for blast-radius/* go below this line)
    ProducerContract {
        id: "darkmatter.blast_radius_entries",
        owner: "darkmatter/lib/src/blast_radius/findings.rs::entry_diagnostic",
        codes: &["blast-radius/malformed-entry", "blast-radius/missing-symbol", "blast-radius/ambiguous-symbol",
            "blast-radius/missing-path", "blast-radius/outdated-entry", "blast-radius/uncheckable-entry"],
        supplies: &["entry", "path", "reason", "side", "candidates[].qualified_name", "candidates[].kind", "candidates[].path",
            "candidates[].span.line", "candidates[].span.column", "candidates[].span.end_line", "candidates[].span.end_column"],
    },
    ProducerContract {
        id: "darkmatter.blast_radius_errors",
        owner: "darkmatter/lib/src/blast_radius/findings.rs::error_diagnostic",
        codes: &["blast-radius/no-checkout", "blast-radius/invalid-base", "blast-radius/git-observation-failed",
            "blast-radius/invalid-document-root"],
        supplies: &["path", "requested", "reason", "root"],
    },
    ProducerContract {
        id: "darkmatter.blast_radius_symbol_errors",
        owner: "darkmatter/lib/src/blast_radius/findings.rs::symbol_error_diagnostic",
        codes: &["blast-radius/invalid-symbol-query", "blast-radius/symbol-index-unavailable"],
        supplies: &["query", "reason"],
    },
    // A failed call of `blast_radius()` or a symbol function, projected at
    // the expression that made it.
    ProducerContract {
        id: "darkmatter.blast_radius_calls",
        owner: "darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs::expression_placement",
        codes: &["blast-radius/no-checkout", "blast-radius/invalid-base", "blast-radius/git-observation-failed",
            "blast-radius/invalid-document-root", "blast-radius/invalid-symbol-query", "blast-radius/symbol-index-unavailable"],
        supplies: &["path", "requested", "reason", "root", "query", "property", "expression", "via", "certain"],
    },
    ProducerContract {
        id: "darkmatter.blast_radius_listing",
        owner: "darkmatter/lib/src/blast_radius/findings.rs::listing_invalid_diagnostic",
        codes: &["blast-radius/listing-invalid"],
        supplies: &["launch_directory", "reason", "location"],
    },
];

/// Every code an expression, call, or collection producer can raise.
const EXPRESSION_CODES: &[&str] = &["expression/malformed", "expression/unknown", "expression/not-allowed", "expression/invalid-type",
    "expression/runaway", "expression/arguments/ambiguous", "expression/arguments/invalid-type", "expression/arguments/invalid-value",
    "expression/arguments/missing", "expression/arguments/too-many", "collection/untyped-source", "collection/not-iterable",
    "collection/invalid-type"];

/// The facts Darkmatter's expression placements send, across their codes.
const EXPRESSION_FACTS: &[&str] = &["reason", "fault", "parameter", "position", "allowed", "conflicts_with", "identifier_form", "duration_fault", "unit", "defect", "analysis_incomplete", "stage", "probe", "target", "path", "repository", "branch", "host_error", "parser_message", "git_error", "provider_error", "supplier", "supplier_action", "supplier_key", "supplier_event", "setter_argument", "syntax", "expected", "found", "binding", "protected", "field", "entry_type", "declared", "role", "failure", "value", "name", "suggestion", "root", "expected_type",
    "actual_type", "description", "signatures", "arguments[].signature", "arguments[].parameter", "arguments[].position",
    "arguments[].expected_type", "arguments[].actual_type", "arguments[].problem", "argument_count", "minimum", "maximum", "exact",
    "limit", "used", "requested", "limit_kind", "group", "os_error", "scope", "expression", "via", "directive", "reference", "property",
    "certain"];

/// [`EXPRESSION_FACTS`] plus the list place a failed list template adds.
const LIST_EXPRESSION_FACTS: &[&str] = &["reason", "fault", "parameter", "position", "allowed", "conflicts_with", "identifier_form", "duration_fault", "unit", "defect", "analysis_incomplete", "stage", "probe", "target", "path", "repository", "branch", "host_error", "parser_message", "git_error", "provider_error", "supplier", "supplier_action", "supplier_key", "supplier_event", "setter_argument", "syntax", "expected", "found", "binding", "protected", "field", "entry_type", "declared", "role", "failure", "value", "name", "suggestion", "root", "expected_type",
    "actual_type", "description", "signatures", "arguments[].signature", "arguments[].parameter", "arguments[].position",
    "arguments[].expected_type", "arguments[].actual_type", "arguments[].problem", "argument_count", "minimum", "maximum", "exact",
    "limit", "used", "requested", "limit_kind", "group", "os_error", "scope", "expression", "via", "directive", "reference", "certain",
    "property", "list.key", "list.row", "list.id"];

/// [`EXPRESSION_FACTS`] plus the editor-only facts DMLS sends.
const DMLS_EXPRESSION_FACTS: &[&str] = &["reason", "syntax", "expected", "found", "binding", "protected", "field", "entry_type", "declared", "role", "failure", "value", "name", "suggestion", "root", "expected_type",
    "actual_type", "description", "signatures", "arguments[].signature", "arguments[].parameter", "arguments[].position",
    "arguments[].expected_type", "arguments[].actual_type", "arguments[].problem", "argument_count", "minimum", "maximum", "exact",
    "limit", "used", "requested", "limit_kind", "group", "os_error", "scope", "expression", "via", "directive", "reference", "certain",
    "property", "host_registered", "member"];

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
    /// The occurrence's record, or that record as an immediate cause, breaks
    /// the contract its code selects.
    #[error("producer `{producer}` raised an invalid `{code}` record: {problem}")]
    InvalidRecord {
        #[allow(missing_docs)]
        producer: String,
        #[allow(missing_docs)]
        code: String,
        #[allow(missing_docs)]
        problem: String,
    },
}

/// Validate a real producer's occurrence against its claim and against the
/// contract its code selects, as an error and as an immediate cause. Returns
/// the observed leaf paths, so a test can also assert which claims it proved.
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
    if let Some(problem) = super::contracts::occurrence_problem(occurrence) {
        return Err(ContractMismatch::InvalidRecord { producer: producer.into(), code: code.into(), problem });
    }
    Ok(observed)
}

/// [`check_occurrence`] for a record read back from a command's JSON output,
/// which has only its `code` and `detail` left to judge. `producers` are the
/// claims the record combines; each must claim its code.
pub fn check_record(producers: &[&str], record: &Value) -> Result<Vec<String>, ContractMismatch> {
    let code = record["code"].as_str().unwrap_or_default();
    let producer = producers.join(" + ");
    let mut supplied = Vec::new();
    for id in producers {
        let contract = PRODUCER_CONTRACTS.iter().find(|contract| contract.id == *id)
            .ok_or_else(|| ContractMismatch::UnknownProducer((*id).into()))?;
        if !contract.codes.contains(&code) {
            return Err(ContractMismatch::UnclaimedCode { producer: (*id).into(), code: code.into() });
        }
        supplied.extend_from_slice(contract.supplies);
    }
    let observed = observed_paths(&record["detail"]);
    if let Some(path) = observed.iter().find(|path| !supplied.contains(&path.as_str())) {
        return Err(ContractMismatch::UnclaimedPath { producer, path: path.clone() });
    }
    if let Some(problem) = super::contracts::code_detail_problem(code, &record["detail"]) {
        return Err(ContractMismatch::InvalidRecord { producer, code: code.into(), problem });
    }
    Ok(observed)
}
