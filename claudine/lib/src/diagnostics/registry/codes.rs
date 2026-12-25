//! The locked code catalog's rows, kept apart from the lookup so the
//! table can grow without crowding the registry's contract.

use super::CodeSpec;
use crate::diagnostics::facets::{Category, Disposition, Origin, Severity};

/// The locked code catalog (error-catalog §3), grouped by category.
pub const CODES: &[CodeSpec] = &[
    // --- auth — identity / authorization ---
    CodeSpec {
        code: "auth.invalid",
        category: Category::Auth,
        disposition: Disposition::Correctable,
        origin: Origin::Provider,
        dry_run_report: false,
        severity_override: None,
        detail: &["provider", "reason"],
    },
    CodeSpec {
        code: "auth.permission",
        category: Category::Auth,
        disposition: Disposition::Correctable,
        origin: Origin::Provider,
        dry_run_report: false,
        severity_override: None,
        detail: &["provider", "action"],
    },
    // --- cap — usage / account limits ---
    CodeSpec {
        code: "cap.rate_limit",
        category: Category::Cap,
        disposition: Disposition::Throttled,
        origin: Origin::Provider,
        dry_run_report: false,
        severity_override: None,
        detail: &["provider", "reset_at", "retry_after_ms", "scope"],
    },
    CodeSpec {
        code: "cap.plan_limit",
        category: Category::Cap,
        disposition: Disposition::Throttled,
        origin: Origin::Provider,
        dry_run_report: false,
        severity_override: None,
        detail: &[
            "provider",
            "reset_at",
            "retry_after_ms",
            "limit_kind",
            "scope",
        ],
    },
    CodeSpec {
        code: "cap.billing",
        category: Category::Cap,
        disposition: Disposition::Correctable,
        origin: Origin::Provider,
        dry_run_report: false,
        severity_override: None,
        detail: &["provider", "reason"],
    },
    // --- timeout ---
    CodeSpec {
        code: "timeout.step_silence",
        category: Category::Timeout,
        disposition: Disposition::Transient,
        origin: Origin::Provider,
        dry_run_report: false,
        severity_override: None,
        detail: &["elapsed_ms", "limit_ms"],
    },
    CodeSpec {
        code: "timeout.wall_clock",
        category: Category::Timeout,
        disposition: Disposition::Transient,
        origin: Origin::Provider,
        dry_run_report: false,
        severity_override: None,
        detail: &["elapsed_ms", "limit_ms"],
    },
    // --- provider — the agent run (platform + behavior) ---
    CodeSpec {
        code: "provider.unavailable",
        category: Category::Provider,
        disposition: Disposition::Correctable,
        origin: Origin::Environment,
        dry_run_report: false,
        severity_override: None,
        detail: &["provider", "path"],
    },
    CodeSpec {
        code: "provider.launch_failed",
        category: Category::Provider,
        disposition: Disposition::Correctable,
        origin: Origin::Environment,
        dry_run_report: false,
        severity_override: None,
        detail: &["provider"],
    },
    CodeSpec {
        code: "provider.exited",
        category: Category::Provider,
        disposition: Disposition::Transient,
        origin: Origin::Provider,
        dry_run_report: false,
        severity_override: None,
        detail: &["provider", "exit_code", "signal"],
    },
    CodeSpec {
        code: "provider.interrupted",
        category: Category::Provider,
        disposition: Disposition::Unrecoverable,
        origin: Origin::Caller,
        dry_run_report: false,
        severity_override: None,
        detail: &["signal"],
    },
    CodeSpec {
        code: "provider.stream_error",
        category: Category::Provider,
        disposition: Disposition::Transient,
        origin: Origin::Provider,
        dry_run_report: false,
        severity_override: None,
        detail: &["provider", "raw"],
    },
    CodeSpec {
        code: "provider.context_pressure",
        category: Category::Provider,
        disposition: Disposition::Correctable,
        origin: Origin::Provider,
        // Override to warning: context pressure is a heads-up, not a hard
        // failure (error-catalog §3).
        dry_run_report: false,
        severity_override: Some(Severity::Warning),
        detail: &["provider"],
    },
    CodeSpec {
        code: "provider.incomplete_subagents",
        category: Category::Provider,
        // Fail-fast by ratified contract: the provider abandoned sub-agent work
        // and then exited cleanly, so nothing generic resolves it. `transient`
        // would invite a retry handler to loop a run that will abandon the same
        // work again, and `correctable` would promise an action the author or
        // operator does not have. Only an explicit `failure` stack recovers it.
        disposition: Disposition::Unrecoverable,
        // The agent run abandoned its own work — not the author's document, not
        // the host, not a Claudine bug.
        origin: Origin::Provider,
        dry_run_report: false,
        severity_override: None,
        // The synthesized-label path knows the code but no per-instance values,
        // so both project `null` today; the complete per-task list lives in
        // `session_end.extra.subagent_outcomes` regardless.
        detail: &["provider", "incomplete_count"],
    },
    CodeSpec {
        code: "provider.overlay_unsupported",
        category: Category::Provider,
        // Nothing generic resolves it: the provider has no verified mechanism
        // for the requested reason, so a retry would refuse identically. Only
        // dropping the mode (`--repo`, `--mcp`) changes the outcome, and that
        // is the caller's decision, not a handler's.
        disposition: Disposition::Unrecoverable,
        origin: Origin::Caller,
        dry_run_report: false,
        severity_override: None,
        // `selector` is a variable *name*. Its value is never projected —
        // shadow-home spec Invariant 8.
        detail: &["provider", "reason", "selector", "next_action"],
    },
    CodeSpec {
        code: "provider.overlay_failed",
        category: Category::Provider,
        disposition: Disposition::Correctable,
        origin: Origin::Environment,
        dry_run_report: false,
        severity_override: None,
        detail: &["provider", "reason", "stage", "message"],
    },
    // --- composition — author's prompt document (Darkmatter) ---
    CodeSpec {
        code: "composition.invalid_file_reference",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: false,
        severity_override: None,
        // One identity for the same authoring mistake across proxying,
        // expressions, schemas, and transclusion — so the payload has to carry
        // enough context to tell those surfaces apart (`source_path`,
        // `property`, `event`) without a surface-specific code.
        //
        // `base_dir` and `fallback_dir` are **compatibility projections**: the
        // two anchors the pre-`candidates` payload exposed, retained so an
        // existing `when:` clause keeps matching. `candidates` supersedes them
        // with the ordered, provenance-carrying record sequence.
        //
        // `failure` is the stable snake_case failure classification —
        // `invalid_syntax`, `missing_context`, `no_match`, `permission_io`, or
        // `unsupported_remote`. It is distinct from `kind`, which names the
        // authored reference kind; `effective_kind` names the anchoring after
        // interpolation. The `CompositionError` wrapper supplies
        // `source_path`/`property`/`event`; the shared `biscuit-file`/harness
        // resolver supplies `failure` on both arms and additionally projects
        // `kind`/`effective_kind`/`repository_root`/`candidates` when a probe
        // ran. The pre-probe form of `FileReferenceUnresolvable` and the legacy
        // `FileReferenceDiagnostic` path leave those fields (and `failure` on
        // the legacy path) as `null`. Values come from typed data, never
        // back-derived from `Display` (spec §D3).
        detail: &[
            "reference",
            "kind",
            "base_dir",
            "suggestions",
            "fallback_dir",
            "source_path",
            "property",
            "event",
            "repository_root",
            "candidates",
            "failure",
            "effective_kind",
        ],
    },
    CodeSpec {
        code: "composition.unknown_function",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: false,
        severity_override: None,
        detail: &["name", "suggestions"],
    },
    CodeSpec {
        code: "composition.unknown_current_member",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: false,
        severity_override: None,
        detail: &["path"],
    },
    CodeSpec {
        code: "composition.expression_invalid",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: false,
        severity_override: None,
        detail: &["expression", "message"],
    },
    CodeSpec {
        code: "composition.schema_load",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: false,
        severity_override: None,
        detail: &["source_path", "message"],
    },
    CodeSpec {
        code: "composition.schema_slot_failed",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: false,
        severity_override: None,
        detail: &["source_path", "slot_code", "message"],
    },
    CodeSpec {
        code: "composition.schema_parse",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: false,
        severity_override: None,
        detail: &["source_path", "property", "message"],
    },
    CodeSpec {
        code: "composition.schema_validation",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: false,
        severity_override: None,
        detail: &["source_path", "problems", "pointer_paths"],
    },
    CodeSpec {
        code: "composition.missing_properties",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: true,
        severity_override: None,
        detail: &["missing", "pointer_paths"],
    },
    CodeSpec {
        code: "composition.frontmatter_parse",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: false,
        severity_override: None,
        detail: &["source_path"],
    },
    CodeSpec {
        code: "composition.lifecycle_invalid",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: false,
        severity_override: None,
        detail: &["property", "message"],
    },
    CodeSpec {
        code: "composition.shell_expansion",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: false,
        severity_override: None,
        detail: &["command"],
    },
    CodeSpec {
        code: "composition.shell_approval",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        // The dry run reports the built-in blacklist's refusals, which no
        // answer changes; the other reasons need an approval it never asks.
        dry_run_report: true,
        severity_override: None,
        // A shell command the author wrote could not be approved. Every reason
        // — the user declined, the catalog blacklists it, no handler was
        // available, `--dry-run` cannot prompt — resolves the same way: change
        // the document or the approval configuration. That shared remediation
        // is what keeps one code's `disposition` stable while `reason`
        // discriminates (error-catalog §7.5).
        detail: &["command", "source_path", "line", "property", "reason"],
    },
    CodeSpec {
        code: "composition.body_unchanged",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        // The agent was asked to write the document and did not, so the run's
        // producer is what has to change — not the author's document.
        origin: Origin::Provider,
        dry_run_report: false,
        severity_override: None,
        detail: &["source_path", "reason"],
    },
    CodeSpec {
        code: "composition.required_property",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        // The document leaves a required property to a later actor that,
        // on every path the attempt can take, never supplies it.
        origin: Origin::Author,
        dry_run_report: false,
        severity_override: None,
        detail: &["source_path", "property", "problem", "certainty"],
    },
    CodeSpec {
        code: "composition.completion_schema",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: false,
        severity_override: None,
        // `properties` is the ordered per-property failure list — one object
        // per problem carrying `property`, `message`, and `kind` — so a
        // `failure.stack` can branch on which property was not satisfied
        // without parsing the rendered status block.
        detail: &["source_path", "properties"],
    },
    CodeSpec {
        code: "composition.cancelled",
        category: Category::Composition,
        disposition: Disposition::Unrecoverable,
        origin: Origin::Author,
        dry_run_report: false,
        severity_override: Some(Severity::Warning),
        detail: &["group", "leg", "cause"],
    },
    CodeSpec {
        // A lifecycle `edit` could not open its file: no usable editor, no
        // terminal or display to lend it, a refused or unusable target, or
        // the editor itself failed. `reason` is the typed cause's text.
        code: "composition.lifecycle_edit_failed",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Environment,
        dry_run_report: false,
        severity_override: None,
        detail: &["source_path", "property", "target", "reason"],
    },
    // Reported by the passive dry-run check (`claudine … --dry-run`); a real
    // run reports the same conditions under the error that stops it.
    // A step-level `agent:`/`model:` a task reads as data.
    CodeSpec {
        code: "composition.selection_key_as_data",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: true,
        severity_override: None,
        detail: &[],
    },
    // A task with no executable over a document with no body.
    CodeSpec {
        code: "composition.no_executable",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: true,
        severity_override: None,
        detail: &[],
    },
    // A task naming more than one executable.
    CodeSpec {
        code: "composition.multiple_executables",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: true,
        severity_override: None,
        detail: &[],
    },
    // A `sequence` source that is neither a list nor a string.
    CodeSpec {
        code: "composition.sequence_shape",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: true,
        severity_override: None,
        detail: &["actual_type"],
    },
    // An explicit `compose:`/`inline-compose:` task names a document of
    // another class, or a file that is not Markdown. `class` is the target's
    // class (`compose`, `inline-compose`, `compose-sequence`,
    // `inline-sequence`, `data-sequence`), `null` for an unsupported format.
    CodeSpec {
        code: "composition.operation_mismatch",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: true,
        severity_override: None,
        detail: &["source_path", "property", "executable", "target", "class"],
    },
    CodeSpec {
        code: "composition.agent_conditional_set",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: true,
        severity_override: Some(Severity::Warning),
        detail: &["property", "source_path"],
    },
    CodeSpec {
        code: "composition.agent_unverifiable_target",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: true,
        severity_override: Some(Severity::Warning),
        detail: &["property", "source_path"],
    },
    // A task option its executable and authored form do not take (`with:`
    // on a `task:` reference, `timeout:` on `compose:`, any option on a step
    // that runs the document body); `executable` is `null` for that step.
    CodeSpec {
        code: "composition.task_option_invalid",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: true,
        severity_override: None,
        detail: &["source_path", "property", "option", "executable"],
    },
    // A sequence document's or task's `default-values:` is not a mapping, or names a reserved
    // sequence key (`key`).
    CodeSpec {
        code: "composition.default_values_invalid",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: true,
        severity_override: None,
        detail: &["source_path", "property", "key"],
    },
    // A task's `with:` names a reserved sequence key.
    CodeSpec {
        code: "composition.task_with_reserved",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: true,
        severity_override: None,
        detail: &["source_path", "property", "key"],
    },
    // A `compose:`/`inline-compose:`/`prompt:` target that is not a plain
    // file reference: an `-> offset` or `::operator` suffix, a whole
    // `$( … )` expansion, or a value that is not a non-empty string.
    CodeSpec {
        code: "composition.task_target_invalid",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: true,
        severity_override: None,
        detail: &["source_path", "property", "executable", "authored"],
    },
    // The file run as a sequence declares no `sequence` list.
    CodeSpec {
        code: "composition.sequence_undefined",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: true,
        severity_override: None,
        detail: &[],
    },
    CodeSpec {
        code: "composition.markdown_row_action",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: true,
        severity_override: None,
        detail: &["document", "source", "property", "row", "name"],
    },
    CodeSpec {
        code: "composition.markdown_sequence_without_action",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: true,
        severity_override: None,
        detail: &["document", "property"],
    },
    CodeSpec {
        code: "composition.list_not_runnable",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: true,
        severity_override: None,
        detail: &["source", "document", "property"],
    },
    // No source of the selection chain chose a provider.
    CodeSpec {
        code: "composition.provider_unresolved",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: true,
        severity_override: None,
        detail: &[],
    },
    // A provider name no provider answers to.
    CodeSpec {
        code: "composition.provider_unknown",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: true,
        severity_override: None,
        detail: &[],
    },
    // A chosen provider whose binary is not on `PATH`.
    CodeSpec {
        code: "composition.provider_not_installed",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Environment,
        dry_run_report: true,
        severity_override: None,
        detail: &[],
    },
    // A provider that needs a model for this launch, with none found.
    CodeSpec {
        code: "composition.model_required",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: true,
        severity_override: None,
        detail: &["provider"],
    },
    // A provider argument after the composition file that the resolved
    // provider's researched switch types refuse.
    CodeSpec {
        code: "composition.provider_tail_mismatch",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: true,
        severity_override: None,
        detail: &["provider", "switch", "reason"],
    },
    // An `inline-compose` session resolved to interactive mode on a provider
    // that cannot capture the final assistant message the body is written
    // from.
    CodeSpec {
        code: "composition.inline_interactive_unsupported",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: true,
        severity_override: None,
        detail: &["provider", "source"],
    },
    // A session resolved to interactive mode with a wall-clock or
    // step-silence timeout from a flag, the frontmatter, or the environment.
    CodeSpec {
        code: "composition.interactive_timeout_conflict",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: true,
        severity_override: None,
        detail: &["source", "flag"],
    },
    // Command-line positionals that do not parse.
    CodeSpec {
        code: "composition.invalid_arguments",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Caller,
        dry_run_report: true,
        severity_override: None,
        detail: &[],
    },
    // A bare-name document or a supplied `file` input that names no file
    // but matches files a real run on this terminal would ask the caller to
    // choose from.
    CodeSpec {
        code: "composition.file_choice_pending",
        category: Category::Composition,
        disposition: Disposition::NeedsInput,
        origin: Origin::Caller,
        dry_run_report: true,
        severity_override: Some(Severity::Warning),
        detail: &[],
    },
    // An optional schema property whose value fails its schema, which the
    // real run drops with a warning and runs without.
    CodeSpec {
        code: "composition.optional_dropped",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: true,
        severity_override: Some(Severity::Warning),
        detail: &[],
    },
    // The passive check observes the inline-compose command's mode guard.
    CodeSpec {
        code: "composition.inline_sequence_mismatch",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Caller,
        dry_run_report: true,
        severity_override: None,
        detail: &["source_path"],
    },
    CodeSpec {
        code: "composition.failed",
        category: Category::Composition,
        disposition: Disposition::Correctable,
        origin: Origin::Author,
        dry_run_report: false,
        severity_override: None,
        detail: &["source_path"],
    },
    // --- document — agent's output postconditions ---
    CodeSpec {
        code: "document.missing_frontmatter",
        category: Category::Document,
        disposition: Disposition::Correctable,
        origin: Origin::Provider,
        dry_run_report: false,
        severity_override: None,
        detail: &["doc", "property"],
    },
    CodeSpec {
        code: "document.invalid_frontmatter",
        category: Category::Document,
        disposition: Disposition::Correctable,
        origin: Origin::Provider,
        dry_run_report: false,
        severity_override: None,
        detail: &["doc", "property", "problems"],
    },
    CodeSpec {
        code: "document.empty",
        category: Category::Document,
        disposition: Disposition::Correctable,
        origin: Origin::Provider,
        dry_run_report: false,
        severity_override: None,
        detail: &["doc"],
    },
    // --- vcs — git-state postconditions ---
    CodeSpec {
        code: "vcs.unexpected_dirty_files",
        category: Category::Vcs,
        disposition: Disposition::Correctable,
        origin: Origin::Provider,
        dry_run_report: false,
        severity_override: None,
        detail: &["scope", "files"],
    },
    CodeSpec {
        code: "vcs.unexpected_commits",
        category: Category::Vcs,
        disposition: Disposition::Correctable,
        origin: Origin::Provider,
        dry_run_report: false,
        severity_override: None,
        detail: &["commits"],
    },
    CodeSpec {
        code: "vcs.missing_dirty_files",
        category: Category::Vcs,
        disposition: Disposition::Correctable,
        origin: Origin::Provider,
        dry_run_report: false,
        severity_override: None,
        detail: &["scope"],
    },
    // --- io — filesystem / network plumbing ---
    CodeSpec {
        code: "io.read_failed",
        category: Category::Io,
        disposition: Disposition::Correctable,
        origin: Origin::Environment,
        dry_run_report: false,
        severity_override: None,
        detail: &["path"],
    },
    CodeSpec {
        code: "io.write_failed",
        category: Category::Io,
        disposition: Disposition::Correctable,
        origin: Origin::Environment,
        dry_run_report: false,
        severity_override: None,
        detail: &["path"],
    },
    CodeSpec {
        code: "io.permission_denied",
        category: Category::Io,
        disposition: Disposition::Correctable,
        origin: Origin::Environment,
        dry_run_report: false,
        severity_override: None,
        detail: &["path"],
    },
    CodeSpec {
        code: "io.network",
        category: Category::Io,
        disposition: Disposition::Transient,
        origin: Origin::Environment,
        dry_run_report: false,
        severity_override: None,
        detail: &["url", "message"],
    },
    // --- config — Claudine / user configuration ---
    CodeSpec {
        code: "config.invalid",
        category: Category::Config,
        disposition: Disposition::Correctable,
        origin: Origin::Caller,
        dry_run_report: false,
        severity_override: None,
        detail: &["field", "message"],
    },
    CodeSpec {
        code: "config.mcp_invalid",
        category: Category::Config,
        disposition: Disposition::Correctable,
        origin: Origin::Caller,
        dry_run_report: false,
        severity_override: None,
        detail: &["server", "message"],
    },
    // A provider's own configuration file or inline configuration variable
    // that the default-model lookup could not read; the lookup moves on to
    // the next candidate, so this is informational.
    CodeSpec {
        code: "config.provider_default_unreadable",
        category: Category::Config,
        disposition: Disposition::Correctable,
        origin: Origin::Environment,
        dry_run_report: true,
        severity_override: Some(Severity::Info),
        detail: &["provider", "path", "kind", "reason"],
    },
    // --- usage — Rust API misuse ---
    CodeSpec {
        code: "usage.invalid_argument",
        category: Category::Usage,
        disposition: Disposition::Correctable,
        origin: Origin::Caller,
        dry_run_report: false,
        severity_override: None,
        detail: &["argument", "expected"],
    },
    CodeSpec {
        code: "usage.unsupported",
        category: Category::Usage,
        disposition: Disposition::Correctable,
        origin: Origin::Caller,
        dry_run_report: false,
        severity_override: None,
        detail: &["operation", "provider"],
    },
    // --- runaway — content-guard trips (always unrecoverable) ---
    CodeSpec {
        code: "runaway.volume",
        category: Category::Runaway,
        disposition: Disposition::Unrecoverable,
        origin: Origin::Provider,
        dry_run_report: false,
        severity_override: None,
        detail: &["measure", "cap"],
    },
    CodeSpec {
        code: "runaway.repetition",
        category: Category::Runaway,
        disposition: Disposition::Unrecoverable,
        origin: Origin::Provider,
        dry_run_report: false,
        severity_override: None,
        detail: &["cycles"],
    },
    CodeSpec {
        code: "runaway.exit_expression",
        category: Category::Runaway,
        disposition: Disposition::Unrecoverable,
        origin: Origin::Provider,
        dry_run_report: false,
        severity_override: None,
        detail: &["expression"],
    },
    // --- internal — our bugs ---
    CodeSpec {
        code: "internal.bug",
        category: Category::Internal,
        disposition: Disposition::Unrecoverable,
        origin: Origin::Internal,
        dry_run_report: false,
        severity_override: None,
        detail: &["message"],
    },
    CodeSpec {
        code: "internal.serialization",
        category: Category::Internal,
        disposition: Disposition::Unrecoverable,
        origin: Origin::Internal,
        dry_run_report: false,
        severity_override: None,
        detail: &["message"],
    },
];
