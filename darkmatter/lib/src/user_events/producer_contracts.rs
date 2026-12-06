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
            "validator_message", "os_error", "remedy", "literal_glob", "grants_needed", "grants_needed[].kind", "grants_needed[].target",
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
            "validator_message", "os_error", "literal_glob", "triggers[].file", "triggers[].name", "data_location.file",
            "data_location.pointer", "data_location.line", "data_location.column", "data_location.byte_offset", "certain"],
    },
    ProducerContract {
        id: "darkmatter.document_events",
        owner: "darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs::{markdown_placement,expression_placement,file_placement}",
        codes: &["frontmatter/malformed", "schema/malformed-path", "schema/missing-file", "schema/not-readable",
            "schema/not-approved", "schema/not-approved/non-interactive", "schema/not-approved/rejected"],
        supplies: &["reason", "parser_message", "value", "indent", "cause", "key", "remedy", "reference", "name", "property", "grants_needed",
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
            "data_location.file", "data_location.pointer", "data_location.line", "data_location.column",
            "data_location.byte_offset", "validation_problems[].code", "validation_problems[].reason", "validation_problems[].property",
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
        supplies: &["reason", "property", "value", "via", "expected_type", "actual_type", "consequence", "validator_message", "length",
            "file", "parent", "suggestions", "certain"],
    },
    ProducerContract {
        id: "darkmatter.execution",
        owner: "darkmatter/lib/src/user_events/execution.rs::{attach_error,effect_error,shell_error}",
        codes: &["parameters/invalid-type", "parameters/invalid-value", "parameters/malformed-path", "parameters/missing"],
        supplies: &["reason", "property", "actual_type", "expected_type", "operation", "reference", "name", "command",
            "via", "validator_message", "certain"],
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
        supplies: &["reason", "reference", "failure", "via", "setter", "literal_glob", "certain"],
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
        supplies: &["reason", "property", "name", "parser_message"],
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
        supplies: &["reason", "property", "name", "literal", "expression", "suggestion", "parser_message", "action", "description", "certain"],
    },
    ProducerContract {
        id: "darkmatter.icmp_refusal",
        owner: "darkmatter/lib/src/markdown/compose/icmp.rs::IcmpAuthority::run",
        codes: &["expression/not-allowed"],
        supplies: &["reason", "name", "reference", "permission", "consequence"],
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
        supplies: &["reason", "property", "name", "literal", "expression", "suggestion", "parser_message", "action", "description", "event",
            "command", "task", "actual_type", "certain"],
    },
    // phase-3:references (entries for transclude/*, link/*, image/* go below this line)
    ProducerContract {
        id: "darkmatter.document_reference",
        owner: "darkmatter/lib/src/user_events/document_reference.rs::{attach,facts}",
        codes: &["transclude/missing-file", "transclude/malformed-path", "transclude/malformed-url", "transclude/missing",
            "transclude/not-readable", "transclude/not-approved/non-interactive", "link/missing-file", "link/malformed",
            "link/malformed-url", "link/missing-anchor", "link/empty", "image/missing-file", "image/malformed-url", "image/empty",
            "image/unsupported"],
        supplies: &["reason", "reference", "construct", "failure", "literal_glob", "parser_message", "anchor", "supplier", "base",
            "resolved", "searched", "suggestions", "certain"],
    },
    ProducerContract {
        id: "darkmatter.document_events.references",
        owner: "darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs::{file_placement,transclusion_placement,toc_placement,file_links_placement,reference_placement,glob_placement,reference_failure_placement,markdown_placement,expression_placement}",
        codes: &["transclude/malformed-path", "transclude/malformed-url", "transclude/missing-file", "transclude/not-ready",
            "transclude/not-readable", "transclude/invalid-option", "transclude/cycle", "transclude/conflict", "transclude/not-approved",
            "transclude/not-approved/non-interactive", "transclude/not-approved/rejected"],
        supplies: &["reason", "reference", "construct", "name", "directive", "option", "value", "file", "binary", "property", "failure",
            "targets", "chain", "variable", "scheme", "os_error", "parser_message", "provider_message", "host", "permission", "literal_glob",
            "supplier", "base", "resolved", "searched", "suggestions", "expression", "via", "certain"],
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
        supplies: &["reason", "reference", "name", "failure", "os_error", "provider_message", "parser_message", "host", "permission",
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
            "columns[].key", "expected_type", "actual_type", "option", "value", "item", "expression", "via", "property", "data_location.file",
            "data_location.pointer", "data_location.line", "data_location.column", "data_location.byte_offset", "certain"],
    },
    ProducerContract {
        id: "darkmatter.document_events.directives",
        owner: "darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs::{markdown_placement,collection_placement,transclusion_placement,toc_placement,file_links_placement,reference_placement,directive_glob_placement}",
        codes: &["directive/unclosed", "directive/unopened", "directive/malformed", "directive/invalid-option", "directive/not-allowed"],
        supplies: &["reason", "directive", "opening", "parser_message", "text", "option", "value", "reference", "actual_type",
            "expected_type", "base_dir", "certain"],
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
            "validator_message", "parser_message", "first", "second", "name", "key", "certain"],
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
        supplies: &["reason", "name", "option", "value", "directive", "opening", "parser_message", "suggestions", "certain"],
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
            "parser_message", "certain"],
    },
    ProducerContract {
        id: "claudine_cli.document_check_body",
        owner: "claudine/cli/src/commands/document_check/preview.rs::push_empty_body",
        codes: &["body/empty"],
        supplies: &["reason", "blocks[].line", "blocks[].authored_column", "blocks[].condition", "input", "certain"],
    },
];

/// Every code an expression, call, or collection producer can raise.
const EXPRESSION_CODES: &[&str] = &["expression/malformed", "expression/unknown", "expression/not-allowed", "expression/invalid-type",
    "expression/runaway", "expression/arguments/ambiguous", "expression/arguments/invalid-type", "expression/arguments/invalid-value",
    "expression/arguments/missing", "expression/arguments/too-many", "collection/untyped-source", "collection/not-iterable",
    "collection/invalid-type"];

/// The facts Darkmatter's expression placements send, across their codes.
const EXPRESSION_FACTS: &[&str] = &["reason", "parser_message", "failure", "value", "name", "suggestion", "root", "expected_type",
    "actual_type", "description", "signatures", "arguments[].signature", "arguments[].parameter", "arguments[].position",
    "arguments[].expected_type", "arguments[].actual_type", "arguments[].problem", "argument_count", "minimum", "maximum", "exact",
    "limit", "used", "requested", "limit_kind", "group", "os_error", "scope", "expression", "via", "directive", "reference", "property",
    "certain"];

/// [`EXPRESSION_FACTS`] plus the list place a failed list template adds.
const LIST_EXPRESSION_FACTS: &[&str] = &["reason", "parser_message", "failure", "value", "name", "suggestion", "root", "expected_type",
    "actual_type", "description", "signatures", "arguments[].signature", "arguments[].parameter", "arguments[].position",
    "arguments[].expected_type", "arguments[].actual_type", "arguments[].problem", "argument_count", "minimum", "maximum", "exact",
    "limit", "used", "requested", "limit_kind", "group", "os_error", "scope", "expression", "via", "directive", "reference", "certain",
    "property", "list.key", "list.row", "list.id"];

/// [`EXPRESSION_FACTS`] plus the editor-only facts DMLS sends.
const DMLS_EXPRESSION_FACTS: &[&str] = &["reason", "parser_message", "failure", "value", "name", "suggestion", "root", "expected_type",
    "actual_type", "description", "signatures", "arguments[].signature", "arguments[].parameter", "arguments[].position",
    "arguments[].expected_type", "arguments[].actual_type", "arguments[].problem", "argument_count", "minimum", "maximum", "exact",
    "limit", "used", "requested", "limit_kind", "group", "os_error", "scope", "expression", "via", "directive", "reference", "certain",
    "property", "host_registered"];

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
