//! The single-source registry of locked diagnostic codes.
//!
//! This is the ratified code catalog from
//! `claudine/features/_completed/2026-06-28-real-errors/error-catalog.md` §3,
//! encoded as data: every dotted `code`, its
//! [`Category`]/[`Disposition`]/[`Origin`] facets, an optional severity
//! override, and the field names its `detail` payload carries. It is the contract that `claudine errors` introspects and
//! that a `Diagnostic` implementation must agree with.
//!
//! Evolution is **additive-only**: adding a new [`CodeSpec`] or a new
//! `detail` field name is non-breaking; renaming or removing one breaks any
//! author `when:` clause matching it (error-catalog §2.8 / §7.8).

use super::facets::{Category, Disposition, Origin, Severity};

/// One row of the locked code catalog.
#[derive(Debug, Clone, Copy)]
pub struct CodeSpec {
    /// The stable dotted code, always prefixed by its category slug
    /// (`cap.plan_limit`). This is the public API contract.
    pub code: &'static str,
    /// Coarse domain. Always equals the prefix of `code`.
    pub category: Category,
    /// Generic-strategy facet. Stable per code (the `code → disposition`
    /// invariant handlers rely on — error-catalog §7.5).
    pub disposition: Disposition,
    /// Who remediates.
    pub origin: Origin,
    /// Whether a check of the passive dry-run report (`claudine … --dry-run`)
    /// reports this code. Each such code has a fixture pair (a finding and a
    /// control) and plain and JSON report snapshots, which the CLI's
    /// `dry_run_check::codes` guard requires of every `true` entry. A code
    /// the report only projects from an error that stopped a check (most of
    /// the catalog, and the `internal.bug` fallback no authored input
    /// reaches) is `false`.
    pub dry_run_report: bool,
    /// Severity override; `None` derives from
    /// [`Disposition::default_severity`].
    pub severity_override: Option<Severity>,
    /// Field names this code's `detail` payload carries, projected to
    /// `err.detail.<field>`. The shared field vocabulary (error-catalog §2.5)
    /// keeps the same concept under the same name across codes.
    pub detail: &'static [&'static str],
}

impl CodeSpec {
    /// The effective operator-facing severity (override, else disposition default).
    pub fn severity(&self) -> Severity {
        self.severity_override
            .unwrap_or_else(|| self.disposition.default_severity())
    }
}

mod codes;

pub use codes::CODES;

/// Look up the [`CodeSpec`] for a dotted code, if it is in the locked catalog.
pub fn code_spec(code: &str) -> Option<&'static CodeSpec> {
    CODES.iter().find(|spec| spec.code == code)
}

/// Detail types for Markdown state diagnostics in the format 4 host bundle.
pub(crate) fn markdown_state_errors() -> std::collections::BTreeMap<
    String, std::collections::BTreeMap<String, darkmatter::config::registration::SequenceDetailField>,
> {
    use darkmatter::config::registration::{SequenceDetailField, SequenceDetailType};
    [
        ("composition.markdown_row_action", &["row", "name"][..]),
        ("composition.markdown_sequence_without_action", &[]),
        ("composition.list_not_runnable", &["document", "property"]),
    ].into_iter().map(|(code, optional)| {
        let spec = code_spec(code).expect("Markdown state errors are registered");
        let fields = spec.detail.iter().map(|&field| {
            let value_type = if field == "row" { SequenceDetailType::Number } else { SequenceDetailType::String };
            (field.to_owned(), SequenceDetailField { value_type, optional: optional.contains(&field) })
        }).collect();
        (code.to_owned(), fields)
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_code_is_prefixed_by_its_category() {
        for spec in CODES {
            let prefix = format!("{}.", spec.category.as_str());
            assert!(
                spec.code.starts_with(&prefix),
                "code `{}` is not prefixed by its category `{}`",
                spec.code,
                spec.category.as_str()
            );
        }
    }

    #[test]
    fn codes_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for spec in CODES {
            assert!(seen.insert(spec.code), "duplicate code `{}`", spec.code);
        }
    }

    #[test]
    fn every_category_has_at_least_one_code() {
        for &cat in Category::ALL {
            assert!(
                CODES.iter().any(|spec| spec.category == cat),
                "category `{}` has no codes",
                cat.as_str()
            );
        }
    }

    #[test]
    fn lookup_finds_known_codes_and_misses_unknown() {
        assert_eq!(code_spec("cap.plan_limit").unwrap().code, "cap.plan_limit");
        assert!(code_spec("cap.does_not_exist").is_none());
    }

    #[test]
    fn plan_limit_carries_throttle_timing_detail() {
        let spec = code_spec("cap.plan_limit").unwrap();
        assert_eq!(spec.disposition, Disposition::Throttled);
        assert!(spec.detail.contains(&"reset_at"));
        assert!(spec.detail.contains(&"retry_after_ms"));
        assert!(spec.detail.contains(&"limit_kind"));
    }

    #[test]
    fn invalid_file_reference_projects_file_reference_diagnostic_fields() {
        let spec = code_spec("composition.invalid_file_reference").unwrap();
        assert_eq!(spec.origin, Origin::Author);
        for field in ["reference", "kind", "base_dir", "suggestions", "fallback_dir"] {
            assert!(
                spec.detail.contains(&field),
                "missing FileReferenceDiagnostic detail field `{field}`"
            );
        }
    }

    #[test]
    fn invalid_file_reference_carries_the_semantic_wrapper_context_fields() {
        // The wrapper owns this code for every surface (proxy, expression,
        // schema, transclusion), so the payload — not a second code — is what
        // distinguishes them.
        let spec = code_spec("composition.invalid_file_reference").unwrap();
        for field in [
            "source_path",
            "property",
            "event",
            "repository_root",
            "candidates",
            "failure",
            "effective_kind",
        ] {
            assert!(
                spec.detail.contains(&field),
                "missing semantic-wrapper detail field `{field}`"
            );
        }
    }

    #[test]
    fn invalid_file_reference_extension_removed_no_field() {
        // The catalog evolves additively: the pre-extension field set must
        // still be declared, in its original order, ahead of the additions.
        let spec = code_spec("composition.invalid_file_reference").unwrap();
        assert_eq!(
            &spec.detail[..5],
            &["reference", "kind", "base_dir", "suggestions", "fallback_dir"]
        );
    }

    #[test]
    fn every_code_declares_unique_detail_fields() {
        // A duplicated field name would make `null_detail_for`'s key count
        // disagree with the declared list without failing any other test.
        for spec in CODES {
            let mut seen = std::collections::HashSet::new();
            for field in spec.detail {
                assert!(
                    seen.insert(field),
                    "code `{}` declares `{field}` twice",
                    spec.code
                );
            }
        }
    }

    #[test]
    fn runaway_codes_are_unrecoverable() {
        for spec in CODES.iter().filter(|s| s.category == Category::Runaway) {
            assert_eq!(
                spec.disposition,
                Disposition::Unrecoverable,
                "runaway code `{}` must be unrecoverable so a generic retry handler never loops it",
                spec.code
            );
        }
    }

    #[test]
    fn context_pressure_severity_override_is_warning() {
        let spec = code_spec("provider.context_pressure").unwrap();
        assert_eq!(spec.severity(), Severity::Warning);
        // ...even though its disposition would default to error.
        assert_eq!(spec.disposition.default_severity(), Severity::Error);
    }

    #[test]
    fn incomplete_subagents_is_unrecoverable_provider_work() {
        // The ratified fail-fast contract: a run whose sub-agent work was
        // abandoned must never be picked up by a generic retry handler.
        let spec = code_spec("provider.incomplete_subagents").unwrap();
        assert_eq!(spec.category, Category::Provider);
        assert_eq!(spec.disposition, Disposition::Unrecoverable);
        assert_eq!(spec.origin, Origin::Provider);
        assert_eq!(spec.severity(), Severity::Error);
        assert!(spec.detail.contains(&"incomplete_count"));
    }

    #[test]
    fn interrupted_origin_is_caller() {
        // error-catalog §7.7: the human pressed Ctrl-C — the caller.
        assert_eq!(code_spec("provider.interrupted").unwrap().origin, Origin::Caller);
    }

    #[test]
    fn dry_run_report_codes_include_the_reused_model_and_input_findings() {
        let scoped: Vec<&str> = CODES.iter().filter(|spec| spec.dry_run_report).map(|spec| spec.code).collect();
        assert!(scoped.iter().all(|code| code.starts_with("composition.") || *code == "config.provider_default_unreadable"), "{scoped:?}");
        assert!(scoped.contains(&"composition.missing_properties"), "{scoped:?}");
        // A launch-only refusal: the dry run reports a slot by its own code.
        assert!(!code_spec("composition.schema_slot_failed").unwrap().dry_run_report);
        assert!(!code_spec("internal.bug").unwrap().dry_run_report);
        for code in [
            "composition.markdown_row_action",
            "composition.markdown_sequence_without_action",
            "composition.list_not_runnable",
            "composition.task_with_reserved",
            "composition.agent_conditional_set",
            "composition.agent_unverifiable_target",
            "config.provider_default_unreadable",
        ] {
            assert!(scoped.contains(&code), "{scoped:?}");
        }
        assert_eq!(scoped.len(), 29, "{scoped:?}");
    }

    #[test]
    fn catalog_covers_the_ratified_count() {
        // 12 categories; the faithful transcription of §3 landed at 42, plus the
        // additive `composition.schema_parse` (finding #6) → 43, plus the
        // additive `composition.shell_approval` (error-propagation §D-14) → 44,
        // plus the additive `provider.incomplete_subagents`
        // (silent-success-and-startup-stall §4) → 45, plus the completion
        // verdict's `composition.body_unchanged` and
        // `composition.completion_schema` (inline-flow-and-validations §D5) → 47,
        // plus the pre-spawn provider-overlay pair
        // `provider.overlay_unsupported` / `provider.overlay_failed`
        // (shadow-home fix → Fail closed before spawn) → 49, plus structured
        // sibling cancellation (`composition.cancelled`) → 50, plus the
        // lifecycle `edit` action's `composition.lifecycle_edit_failed` → 51,
        // plus the passive dry-run check's nine codes → 60, plus the launch
        // check's `composition.schema_slot_failed` → 61, plus the dry run's
        // pending file choice (`composition.file_choice_pending`) → 62, plus
        // a sequence run of a file with no `sequence`
        // (`composition.sequence_undefined`) → 63, plus the dry run's
        // dropped optional (`composition.optional_dropped`) → 64, plus the
        // interactive-session refusals `composition.inline_interactive_unsupported`
        // and `composition.interactive_timeout_conflict` → 66, plus a
        // forwarded provider argument the resolved provider refuses
        // (`composition.provider_tail_mismatch`) → 67, plus the dry run's
        // inline sequence mismatch (`composition.inline_sequence_mismatch`) → 68,
        // plus the task grammar's `composition.operation_mismatch`,
        // `composition.task_option_invalid`, `composition.default_values_invalid`,
        // and `composition.task_target_invalid` → 72, plus the default-model
        // lookup's informational `config.provider_default_unreadable` → 73,
        // plus a `current` read naming no member
        // (`composition.unknown_current_member`) → 74, plus the three
        // Markdown-sequence and list dispatch refusals → 77, plus the two agent-availability advisories → 79,
        // plus `composition.task_with_reserved` → 80.
        // This pins the count so an accidental drop or duplicate is caught.
        assert_eq!(CODES.len(), 80);
    }
}
