---
spec: /home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/fixes/2026-12-05-event-templates-own-their-messages/spec.md
plan: darkmatter/fixes/2026-12-05-event-templates-own-their-messages/plan.md
implemented-by: claude/opus
started-phase: "1"
decisions-for-review:
    - |-
        The `lifecycle/not-allowed` family's detail contract is exactly the plan's common vocabulary (`reason`, `property`, `action`, `event`, `certain`), and the resume child adds `changed`. The refused verb of `with:`/key-value refusals now travels as `action` (it was `verb`), and the file or document a refused `edit`, `proxy`, or `loop` names (`target`, plus Claudine's `command`) is no longer sent for this family: an inherited child must declare and account for every parent field, and none of the children's producers can supply a target, so a parent `target` could only be justified by text that never renders. Alternative: keep `target` on the parent and have each child read it in a dead `::block`, which satisfies the verifier but adds wording that never appears. Reversing means re-adding `target` to the three templates, the producers in `execution.rs`/Claudine, and `producer_contracts.rs`.
    - |-
        `reason` on this family is a closed enum of all seventeen refusal tokens (parent and both children), declared identically in all three templates, because inheritance requires the child's field type to equal the parent's. Alternative: declare `reason` as plain `string`, which loses DMLS completion of the tokens and lets a typo through. Reversing changes only the three declarations.
    - |-
        `err.app` is declared optional (`enum(md, claudine, dmls; generated)`) in `darkmatter/schemas/partials/error.yaml`, while the shared `event_common` partial declares `app` required on every user-event record. The lifecycle `err` value has one fallback (`LifecycleErrorInfo::to_value` serializing a `DiagnosticSnapshot`, e.g. a `composition.cancelled` code) that carries no occurrence and so no `app`. Alternative: thread an app into `DiagnosticSnapshot` and make `err.app` required. Reversing is that one field plus the schema regeneration.
    - |-
        Templates decide which built-ins never format their argument through the function registry (`functions::reveals_only_argument_shape`, canonical-name match through `find_binding`) instead of a name list in `template/expressions.rs`, which the type-scope guard refused. Consequence: aliases (`isEmpty`, `hasKey`) now count as shape-only like their canonical names. Alternative: an explicit guard allowance for the list.
    - |-
        A `dm.check.not_checked` row's `related` message quotes the blocker's `detail.reason` only while the blocker's template is legacy (code under a `LEGACY_DETAIL_USAGE` prefix); for a migrated template, whose `reason` is a token, it quotes the first paragraph of the rendered message (`findings/sink.rs::blocking_reason`). Without this a `not checked: tasks` row explained itself as `misplaced_when`. Alternative: always the rendered message, which changes every legacy row now rather than family by family. The branch disappears with `LEGACY_DETAIL_USAGE` in Phase 6.
    - |-
        Claudine attributes `app: claudine` once where an occurrence is stored (`CapturedOccurrence::new`, `RestoredDiagnostic::{from_captured_snapshot, with_occurrence}`, `prepare.rs` warnings via `attributed_warnings`, `capture_cli_error`, the dry-run JSON envelope in `document_check/outcome.rs`), not per selection: `with_app` returns a new preparation cell, so attributing per read broke the shared-view (`Arc::ptr_eq`) guarantees.
    - |-
        An excerpt placement marks every line of the captured value with `▶`, not only the first line as the spec's sample output shows; the legacy single-line excerpt is suppressed whenever any `::code` placement renders, so one entry never shows the same site twice.
    - |-
        DMLS template-refusal diagnostics carry data `{classification, path, reason, subject}`; when a refusal has no typed `TemplateProblem`, `reason` falls back to the last segment of the classification. An unknown function in a template is refused as `host_call` (it can only resolve through a host catalog, which templates never enter).
    - |-
        `document::attach_with_origin` inserts optional evidence fields only when the selected embedded template declares them (`declares_detail`), so closed migrated templates do not receive facts they never declared; `BlockingPolicy::deny_code` stays an exact-code match, so denying `lifecycle/not-allowed` does not deny its new children.
    - |-
        The Claudine status block keeps human labels for resume changes (`SessionCompatibilityProperty::label()`), while native `Display` and the event detail carry tokens.
    - |-
        Free text that survives in event detail is limited to named quotations: `parser_message` (YAML/JSON/JSON5 parser text), `validator_message` (the `jsonschema` validator's wording when no typed operand exists, plus list `$state`/requirement failures), and `os_error`. Claudine's untyped refusals (`ConfigValidation(String)` and the protect/policy refusals, about 84 prose sites with no other facts) are quoted as `description`, which bends the 'no producer prose' rule. Alternative: type each site (follow-up work) or send a bare token, which left messages like an empty `patterns` list with no explanation. Reversing means typing those sites and dropping `description` from the config templates and the `claudine.claudine_error` contract.
    - |-
        Some inner errors of our own crates are reduced to a coarse token plus location instead of being quoted: config `invalid_glob`, `expansion_failed`, `committed_tree_unreadable` lose their cause; registration `functions_incomplete` loses each function's reason and `catalog_invalid` its detail; Claudine `invalid_setting` loses its message; `TriggerMatch` keeps only `field` (read back from our own message prefix by `SchemaError::trigger_match_field`), not the unknown keys or rejected values. Alternative: give each inner error typed variants and template branches (follow-up). Reversing adds variants and template blocks; nothing else depends on the coarse tokens.
    - |-
        Facts that had to be restored were added as new optional fields on existing error variants rather than new variants: `SchemaError::Convert { cause: Option<ConvertCause> }`, `SchemaError::SchemaDocument { parser_message }`, `MarkdownError::FrontmatterTextEdit { refusal: Option<TextEditRefusal> }`, `MarkdownError::Setter { document }` (with `SetterFailure` boxed to stay under clippy's large-error limit), and Claudine `ConfigProblem { parser_message }`. New variants would have silently changed about ten `matches!` checks across three crates. Reversing removes the fields and their ~100 mechanical construction sites.
    - |-
        Template schemas now compile through a private validator cache (`SimplifiedSchema::with_private_validator_cache`, used by `user_events/template/schema.rs`). With closed declarations on ~150 templates, preparing the catalog in DMLS evicted document validators from the shared 64-entry cache (caught by `validation_timing_log`). Alternative: raise the shared cache size, which only postpones the eviction. Reversing removes one call and the method.
    - |-
        simplified-schema now types a single unknown key's did-you-mean as `ValidationEvidence::NearMissKey` (when it is the only offending key and a rename is admissible), so templates read `suggestions` instead of parsing the hint; Claudine's `document_check/keys.rs` now requires `code == NearMissKey` to keep its behavior. Cost: an object with several wrong keys carries no typed suggestion. Alternative: one evidence entry per key. Reversing reverts both `validate.rs` blocks and the 'no hint' expectations in `dry_run_schema_key_occurrences.rs`.
    - |-
        Native remedies still print under a template that already states the remedy for some codes: the duplicate was removed only at the shell-value and setter producers (`record.hint = None`) and for `md` file-argument setter/glob hints; schema-problem hints (did-you-mean, removed-key replacement, `correct the frontmatter so it satisfies the declared $schema`) and generic notes (`property: x`, `a union type of: …`) still appear after the template text, because the same producer feeds unmigrated families and corpus tests expect `SCHEMA_HINT`. The plan's rule that a classified entry never appends generic notes is therefore not fully enforced yet. Alternative: suppress hints/notes for every classified entry in `document::evidence()` now, which changes every unmigrated family's output. Phase 6 enforcement should remove the remaining duplicates.
    - |-
        For the network-denied schema-slot refusal the producer sends `remedy: per_run_host | setting` (`NetworkRemedy::token()`), and the template words `--allow host=HOST` only for `per_run_host`; Claudine's dry-run config refusals send `real_run: refuses_permission | refuses_file` instead of a prose hint. Alternative: keep the prose remedy in a `hint` field, which the migration rules forbid.
    - |-
        Unmigrated families keep their prose where a Phase 2 producer also feeds them: a slot refusal classified `expression/*` keeps the host sentence as `reason` (`document_schema.rs::admission_detail_reason`), and a list template's expression failure keeps its cause's `reason` instead of the list token. Phase 3 should switch both to tokens when it migrates `expression/*`.
    - |-
        `list/*` and the validation (`parameters/*`) templates keep `data_location.{file,pointer,line,column,byte_offset}` with leaf-level `detail-usage: report` for the coordinates a template may not read, so JSON consumers keep a row's position. Alternative: drop them and rely on `err.location`. Reversing changes the declarations and the `darkmatter.list_error`/`darkmatter.validation_detail` contracts.
    - |-
        The Claudine provider-rejection report (`parameters/invalid-value` `argument_rejected`) names only the option the provider quoted plus `forwarded: true`, not the full list of forwarded switches or whether they followed `--`. Alternative: a typed `forwarded_switches` list. The now-unreachable prose branch in `claudine/cli/src/output/error_report.rs::native_occurrence` (and `tail_summary`) was left in place.
    - |-
        Known residual prose inside a quotation: `setters.rs` appends '(from the setter … at …)' and `schema_validation.rs` appends '(the value came from …)' to the validator's text that becomes `validator_message`. Fixing it needs a typed supplier field carried through `ValidationProblem`; left for a later phase.
    - |-
        `Labeled::into_diagnostic` (registration) no longer writes prose into `reason` for any code and adds entry identity (`reference`, `name`, `property`, `importer`) only when the selected template declares the field; `RegistrationDiagnostic.message` keeps the old prose for compatibility readers. The Claudine/Darkmatter entry-point parity harness reads the failure class from `detail.failure`, falling back to `reference_details.failure` for unmigrated reference families.
    - |-
        Phase 3: about fifty internal parser sentences (directive, collection header, glob, inline-directive parsers) are sent as the quotation `parser_message`, and style validator reasons as `validator_message`, instead of one typed variant per parser failure. These are our own parsers, so this stretches the rule that only external text is quoted. Alternative: typed failure variants per parser (large but mechanical); redoing changes those parsers' error enums, the affected templates, and their producer proofs.
    - |-
        Phase 3: generated hints and notes are dropped per family rather than globally: `document.rs::template_owns_remedy` (data, directive, code-block, heading, style, body) and `template_owns_reference_evidence` (transclude, link, image). Phase 6 is planned to make 'classified entries never append generic notes' universal; if the reviewer prefers that now, both helpers collapse into one rule.
    - |-
        Phase 3: templates that build inline code by concatenating backtick literals inside an expression (`{{ x ? " at `" + x + "`" : "" }}`) show literal backticks in the terminal and `\`` in the JSON `message`, because inserted values are always literal text. This affects 21 templates including Phase 2's config/integration ones (59 sites). Options: rewrite those sentences with `::block` branches (verbose where several optional parts share one sentence), add a template intrinsic that yields an inline-code fragment, or refuse backticks in template string literals during preparation. Left for Phase 6 to settle once; no option is built yet.
    - |-
        Phase 3: for references, `base`/`resolved` and `failure` are justified as lifecycle-only facts, so messages no longer show 'resolved to …'. A link or image that leaves the file tree, found by reference validation, now reads only 'is not a file reference that can resolve', because `ReferenceIssue` keeps only prose for that cause (composition's `::file` path keeps the specific wording). Restoring it needs a typed cause field on `ReferenceIssue` (~22 struct literals).
    - |-
        Phase 3: `transclude/invalid-option`'s `binary` fact is decided in the projector by reading the target's bytes, the same probe the native `TransclusionError::remedy` already made, because `admit_local_target` is documented to read nothing. Alternative: decide it where composition first reads the file and carry it on the variant; that changes the variant and its one construction site.
    - |-
        Phase 3: a remote read refused by an invalid `permissions` configuration quotes Darkmatter's own config error text as `provider_message` (the remote fetch runtime only passes `String` errors). This breaks the rule that native text is never quoted. The fix is to carry a typed config error through the remote fetch runtime and project it as a `config/*` event; not done in this phase.
    - |-
        Phase 3: `expression/not-allowed` gained `literal` (the quoted lifecycle string holding a nested `{{ }}`) and an ICMP refusal branch (`icmp_not_granted`), and Claudine now falls back to the document file as the location for `TaskWhenInvalid`, `LifecycleNestedSpanInLiteral`, and `InlinePromptDirectiveFailed` only. About twenty other Claudine expression variants may have lost their file the same way in sequence preflight; no test showed it, so they were left as they are.
    - |-
        Phase 3: some facts were dropped rather than typed: `data/invalid-type` contract mismatches lose their per-violation kind and the YAML merge-key hint; the heading overflow record loses its count; `collection/*` `reason` is lifecycle-only because each enum has one value; a lifecycle literal argument's `actual_type` is now `boolean` rather than `literal true`. Each is recoverable by adding the typed operand back to its producer and template.
    - |-
        Phase 3: `renderable::output::link_metadata::LinkTitleNotice::Malformed` gained a public `ignored: Vec<String>` field so `link/malformed` can list the ignored title properties without parsing the reason sentence. Only Darkmatter matches on the variant.
    - |-
        Phase 3: the entry-point parity runner (`darkmatter/cli/tests/l1/entry_point_parity.rs`) now re-runs a failed `md compose` cell with `--output json` to read the failure class from `detail.failure`, because classified entries no longer print a `failure:` row. Alternative: have the transclusion templates print the class; that puts a lifecycle-only fact back into the prose.
    - |-
        Phase 3: titles were shortened where they broke parsers or wrapped badly: the argument-family titles dropped the '()' suffix (Claudine's `error_codes` header parser split on it), and `expression/malformed` no longer puts the expression in its title.
message-to-agent: |-
    Phase 3 migrated 59 templates (expression, interpolate, condition, collection, transclude, link, image, data, directive, code-block, heading, style, body). Darkmatter (19,920), Claudine (16,760), and renderable L1 are green on Linux; lint is clean. Carry forward:
    - `LEGACY_DETAIL_USAGE` now holds only Phase 4-5 families. `Placement::new(code, error)` (prose `reason`) survives only for codes of those phases (`command/malformed`, `internal/bug`, …); switch them to `Placement::token` as their families migrate.
    - Generated hints/notes are suppressed per family (`document.rs::template_owns_remedy`, `template_owns_reference_evidence`); Phase 6 should replace both with the universal rule.
    - Backtick literals concatenated inside template expressions render as literal backticks (`\`` in JSON messages) in 21 templates; see decisions-for-review. Prefer `` `{{ x }}` `` outside the expression or a `::block` branch when writing new templates.
    - Claudine's expression producers fall back to the document file as location for only three variants; check sequence-preflight location for any variant you migrate in Phase 4 (`LifecycleEvaluationError`, sequence errors).
    - A Claudine full `just test` takes about 11 minutes; a 10-minute foreground wait cuts it off, so run it in the background and wait on its exit marker.
    - `renderable` is now in `packages` (public `LinkTitleNotice::Malformed::ignored`).
    - `just cross-check` windows and wsl share one machine: run them one after another; macOS (`bolt`) still cannot run `just` from cross-check.
source_files_during_phase_1:
    - "claudine/cli/src/commands/document_check/outcome.rs"
    - "claudine/cli/src/commands/wrap/harness_orch/loop_control.rs"
    - "claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/retry_resume.rs"
    - "claudine/cli/src/commands/wrap/harness_orch/session_key/tests.rs"
    - "claudine/cli/src/output/error_walker.rs"
    - "claudine/cli/tests/l1/compose_initialize_staged_boot.rs"
    - "claudine/cli/tests/l1/dry_run_root_independent.rs"
    - "claudine/cli/tests/l1/dry_run_schema_key_occurrences.rs"
    - "claudine/cli/tests/l1/lifecycle_directive_matrix.rs"
    - "claudine/cli/tests/l1/lifecycle_initialize_zero_attempts.rs"
    - "claudine/cli/tests/l1/lifecycle_traces.rs"
    - "claudine/cli/tests/l1/loop_break.rs"
    - "claudine/cli/tests/l1/sequence_containers.rs"
    - "claudine/cli/tests/l1/sequence_grammar_matrix.rs"
    - "claudine/cli/tests/level2/level2_inline_compose_mismatch_capture.rs"
    - "claudine/cli/tests/level2/level2_lifecycle_control.rs"
    - "claudine/cli/tests/level2/level2_removed_validation_key_capture.rs"
    - "claudine/docs/providers/dispatch-inventory.json"
    - "claudine/lib/generated/globals.lifecycle.json"
    - "claudine/lib/generated/shipped.json"
    - "claudine/lib/src/composition/coordinator/active.rs"
    - "claudine/lib/src/composition/coordinator/mod.rs"
    - "claudine/lib/src/composition/coordinator/tests.rs"
    - "claudine/lib/src/composition/error/mod.rs"
    - "claudine/lib/src/composition/error/render/lifecycle.rs"
    - "claudine/lib/src/composition/error/tests.rs"
    - "claudine/lib/src/composition/error/user_events.rs"
    - "claudine/lib/src/composition/error/user_events/tests.rs"
    - "claudine/lib/src/composition/frontmatter_excerpt.rs"
    - "claudine/lib/src/composition/lifecycle/context.rs"
    - "claudine/lib/src/composition/lifecycle/executor.rs"
    - "claudine/lib/src/composition/lifecycle/mod.rs"
    - "claudine/lib/src/composition/mod.rs"
    - "claudine/lib/src/composition/prepare.rs"
    - "claudine/lib/src/composition/report_diagnostics/failure.rs"
    - "claudine/lib/src/composition/report_diagnostics/tests.rs"
    - "claudine/lib/src/diagnostics/restored.rs"
    - "claudine/lib/src/diagnostics/user_events.rs"
    - "darkmatter/cli/src/commands/compose/lifecycle.rs"
    - "darkmatter/cli/tests/fixtures/findings/notes_json.json"
    - "darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_json.txt"
    - "darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_json.txt"
    - "darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_listing_json.txt"
    - "darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_missing_input_json.txt"
    - "darkmatter/cli/tests/l1/compose_lifecycle.rs"
    - "darkmatter/cli/tests/l1/output_envelope.rs"
    - "darkmatter/cli/tests/l1/schema_validate_shipped_artifacts.rs"
    - "darkmatter/dmls/src/diagnostics/document_events.rs"
    - "darkmatter/dmls/src/diagnostics/frontmatter.rs"
    - "darkmatter/dmls/src/diagnostics/observed.rs"
    - "darkmatter/dmls/src/overlay/analysis.rs"
    - "darkmatter/dmls/src/providers/dsl.rs"
    - "darkmatter/dmls/src/providers/frontmatter.rs"
    - "darkmatter/dmls/src/providers/mod.rs"
    - "darkmatter/dmls/src/workspace/documents.rs"
    - "darkmatter/dmls/tests/fixtures/response_contracts/a3_diagnostics.json"
    - "darkmatter/dmls/tests/fixtures/response_contracts/a3_lifecycle_faults.json"
    - "darkmatter/dmls/tests/fixtures/shared_type_editor/claudine_lifecycle.json"
    - "darkmatter/dmls/tests/l1/document_user_events.rs"
    - "darkmatter/dmls/tests/l1/user_event_occurrences.rs"
    - "darkmatter/dmls/tests/l1/user_event_templates.rs"
    - "darkmatter/lib/examples/user_event_gallery.rs"
    - "darkmatter/lib/generated/shipped.json"
    - "darkmatter/lib/src/findings/presentation/entry.rs"
    - "darkmatter/lib/src/findings/presentation/mod.rs"
    - "darkmatter/lib/src/findings/sink.rs"
    - "darkmatter/lib/src/lifecycle/executor.rs"
    - "darkmatter/lib/src/markdown/compose/expression/binding.rs"
    - "darkmatter/lib/src/markdown/compose/expression/diagnostics.rs"
    - "darkmatter/lib/src/markdown/compose/expression/functions/mod.rs"
    - "darkmatter/lib/src/markdown/compose/expression/mod.rs"
    - "darkmatter/lib/src/markdown/compose/report_diagnostics.rs"
    - "darkmatter/lib/src/markdown/compose/value_origin.rs"
    - "darkmatter/lib/src/user_events/catalog.rs"
    - "darkmatter/lib/src/user_events/classification.rs"
    - "darkmatter/lib/src/user_events/classification_table.rs"
    - "darkmatter/lib/src/user_events/document.rs"
    - "darkmatter/lib/src/user_events/document_schema.rs"
    - "darkmatter/lib/src/user_events/embedded_templates.rs"
    - "darkmatter/lib/src/user_events/execution.rs"
    - "darkmatter/lib/src/user_events/mod.rs"
    - "darkmatter/lib/src/user_events/presentation.rs"
    - "darkmatter/lib/src/user_events/record.rs"
    - "darkmatter/lib/src/user_events/template/expressions.rs"
    - "darkmatter/lib/src/user_events/template/mod.rs"
    - "darkmatter/lib/src/user_events/template/schema.rs"
    - "darkmatter/lib/tests/fixtures/user_event_gallery.md"
    - "darkmatter/lib/tests/l1/diagnostic_excerpts.rs"
    - "darkmatter/lib/tests/l1/execution_user_events.rs"
    - "darkmatter/lib/tests/l1/main.rs"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_compose_warning_json.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_reference_missing_document_json.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_near_miss_key_json.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_removed_key_json.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_slot_network_denied_json.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_unknown_key_json.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_failure_json.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_pending_section_target_json.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_remote_needs_approval_json.snap"
    - "darkmatter/lib/tests/l1/user_event_authoring.rs"
    - "darkmatter/lib/tests/l1/user_event_catalog.rs"
    - "darkmatter/lib/tests/l1/user_event_occurrences.rs"
    - "darkmatter/lib/tests/l1/user_event_presentation.rs"
    - "darkmatter/lib/tests/l1/user_event_records.rs"
    - "darkmatter/lib/tests/l1/user_event_templates.rs"
    - "darkmatter/schemas/partials/classification.yaml"
    - "darkmatter/schemas/partials/error.yaml"
    - "darkmatter/schemas/partials/user-event-template.yaml"
    - "darkmatter/schemas/partials/user-event.yaml"
    - "darkmatter/user-events/lifecycle/not-allowed/event.md"
    - "simplified-schema/lib/src/positions.rs"
    - "simplified-schema/lib/tests/l1/main.rs"
    - "darkmatter/dmls/src/providers/frontmatter/event_template.rs"
    - "darkmatter/lib/src/user_events/producer_contracts.rs"
    - "darkmatter/lib/src/user_events/source.rs"
    - "darkmatter/lib/src/user_events/template/completion.rs"
    - "darkmatter/lib/src/user_events/template/directives.rs"
    - "darkmatter/lib/src/user_events/template/usage.rs"
    - "darkmatter/lib/tests/l1/captured_excerpts.rs"
    - "darkmatter/lib/tests/l1/user_event_lifecycle_refusals.rs"
    - "darkmatter/user-events/lifecycle/not-allowed/resume/event.md"
    - "darkmatter/user-events/lifecycle/not-allowed/shell/event.md"
    - "simplified-schema/lib/tests/l1/exact_ranges.rs"
    - "claudine/cli/tests/l1/snapshots/ (45 insta snapshots: dry_run_check, error_renderer_corpus)"
    - "darkmatter/user-events/**/event.md (all other 153 templates: mechanical `err.` root prefix)"
docs_updated_during_phase_1:
    - "claudine/docs/topics/composition.md"
    - "claudine/docs/topics/error-architecture.md"
    - "claudine/docs/topics/flow-control/flow-control-reference.md"
    - "claudine/docs/topics/flow-control/flow-control.md"
    - "claudine/docs/topics/pre-flight-checks.md"
    - "darkmatter/docs/cli/data-contracts.md"
    - "darkmatter/docs/errors/README.md"
    - "darkmatter/docs/errors/message-standard.md"
    - "darkmatter/docs/errors/user-events.md"
    - "darkmatter/docs/topics/lifecycle/error-handling.md"
    - "darkmatter/docs/topics/lifecycle/index.md"
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
    - ".claude/skills/claudine/SKILL.md"
    - ".claude/skills/darkmatter/errors.md"
    - ".claude/skills/darkmatter/user-events.md"
    - "claudine/docs/use-skills/use-claudine/lifecycle.md"
    - "darkmatter/docs/use-skills/use-darkmatter/authoring.md"
packages:
    - "darkmatter"
    - "darkmatter-cli"
    - "darkmatter-lsp"
    - "claudine"
    - "claudine-cli"
    - "simplified-schema"
    - "renderable"
source_files_during_phase_2:
    - "claudine/cli/src/commands/document_check/choice.rs"
    - "claudine/cli/src/commands/document_check/keys.rs"
    - "claudine/cli/src/commands/document_check/mod.rs"
    - "claudine/cli/src/commands/document_check/tasks.rs"
    - "claudine/cli/src/commands/wrap/launch_plan/tests.rs"
    - "claudine/cli/src/commands/wrap/profile/opencode.rs"
    - "claudine/cli/src/commands/wrap/profile/resolve.rs"
    - "claudine/cli/src/commands/wrap/profile/tests/apply_yolo.rs"
    - "claudine/cli/src/commands/wrap/resume.rs"
    - "claudine/cli/src/output/error_report.rs"
    - "claudine/cli/src/output/error_report/tests.rs"
    - "claudine/cli/src/output/error_walker.rs"
    - "claudine/cli/src/output/error_walker/tests.rs"
    - "claudine/cli/tests/l1/agent_cwd.rs"
    - "claudine/cli/tests/l1/compose_caller_file_provenance.rs"
    - "claudine/cli/tests/l1/compose_named_type_import.rs"
    - "claudine/cli/tests/l1/compose_removed_validation_keys.rs"
    - "claudine/cli/tests/l1/compose_schema_cli.rs"
    - "claudine/cli/tests/l1/dry_run_authored_trails.rs"
    - "claudine/cli/tests/l1/dry_run_body_mode.rs"
    - "claudine/cli/tests/l1/dry_run_body_source.rs"
    - "claudine/cli/tests/l1/dry_run_check.rs"
    - "claudine/cli/tests/l1/dry_run_file_choices.rs"
    - "claudine/cli/tests/l1/dry_run_inline_prompt_declarations.rs"
    - "claudine/cli/tests/l1/dry_run_invocation_prerequisites.rs"
    - "claudine/cli/tests/l1/dry_run_launch_values.rs"
    - "claudine/cli/tests/l1/dry_run_network_approval.rs"
    - "claudine/cli/tests/l1/dry_run_one_row_per_cause.rs"
    - "claudine/cli/tests/l1/dry_run_root_independent.rs"
    - "claudine/cli/tests/l1/dry_run_schema_key_occurrences.rs"
    - "claudine/cli/tests/l1/dry_run_schema_reference_template.rs"
    - "claudine/cli/tests/l1/entry_point_parity.rs"
    - "claudine/cli/tests/l1/guarded_shell_values.rs"
    - "claudine/cli/tests/l1/inline_compose_indented_frontmatter.rs"
    - "claudine/cli/tests/l1/invalid_trigger_warnings.rs"
    - "claudine/cli/tests/l1/level1_compose_autocomplete_failure_pty.rs"
    - "claudine/cli/tests/l1/level1_provided_partial_file_pty.rs"
    - "claudine/cli/tests/l1/level1_review_router_partial_pty.rs"
    - "claudine/cli/tests/l1/literal_glob_hint.rs"
    - "claudine/cli/tests/l1/loop_config_matrix.rs"
    - "claudine/cli/tests/l1/provider_tail_launch.rs"
    - "claudine/cli/tests/l1/section_value_origin.rs"
    - "claudine/cli/tests/l1/sequence_frozen_graph.rs"
    - "claudine/cli/tests/l1/sequence_grammar_matrix.rs"
    - "claudine/cli/tests/l1/sequence_preflight_baselines.rs"
    - "claudine/cli/tests/l1/sequence_schema.rs"
    - "claudine/cli/tests/l1/sequence_shell_templates.rs"
    - "claudine/cli/tests/l1/sequence_sources_cli.rs"
    - "claudine/cli/tests/l1/shell_missing_values.rs"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_file_choice_pending_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_file_choice_pending_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_missing_properties_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_missing_properties_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_optional_dropped_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_optional_dropped_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_selection_key_as_data_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_selection_key_as_data_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run1_reports_every_problem_and_previews_the_composable_task.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_unknown_field_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_unknown_field_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_yaml_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__05-frontmatter-yaml-syntax.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__08-required-input-missing.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__09-schema-type-mismatch.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__11-sequence-with-key-typo-live.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__11-sequence-with-key-typo.snap"
    - "claudine/cli/tests/l1/supplied_value_origin.rs"
    - "claudine/cli/tests/l1/wrap_basics.rs"
    - "claudine/cli/tests/l1/wrap_compose_validation.rs"
    - "claudine/docs/providers/dispatch-inventory.json"
    - "claudine/lib/generated/globals.lifecycle.json"
    - "claudine/lib/src/composition/closure.rs"
    - "claudine/lib/src/composition/closure/tests.rs"
    - "claudine/lib/src/composition/error/tests.rs"
    - "claudine/lib/src/composition/error/user_events.rs"
    - "claudine/lib/src/composition/error/user_events/tests.rs"
    - "claudine/lib/src/composition/prepare/tests.rs"
    - "claudine/lib/src/composition/registration/published.rs"
    - "claudine/lib/src/composition/report_diagnostics/failure.rs"
    - "claudine/lib/src/composition/report_diagnostics/warning.rs"
    - "claudine/lib/src/composition/schema/translate.rs"
    - "claudine/lib/src/config/json_conversion.rs"
    - "claudine/lib/src/config/load.rs"
    - "claudine/lib/src/diagnostics/user_events.rs"
    - "claudine/lib/src/diagnostics/user_events/tests.rs"
    - "darkmatter/cli/src/commands/compose.rs"
    - "darkmatter/cli/src/commands/init.rs"
    - "darkmatter/cli/src/io/mod.rs"
    - "darkmatter/cli/src/io/tests.rs"
    - "darkmatter/cli/tests/fixtures/error_renderer/md-compose-05-frontmatter-yaml-syntax.stderr.txt"
    - "darkmatter/cli/tests/fixtures/error_renderer/md-compose-08-required-input-missing.stderr.txt"
    - "darkmatter/cli/tests/fixtures/error_renderer/md-compose-09-schema-type-mismatch.stderr.txt"
    - "darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_missing_input_json.txt"
    - "darkmatter/cli/tests/l1/clean_frontmatter.rs"
    - "darkmatter/cli/tests/l1/compose_host_scope.rs"
    - "darkmatter/cli/tests/l1/compose_inclusion_failure_findings.rs"
    - "darkmatter/cli/tests/l1/compose_lifecycle_approval.rs"
    - "darkmatter/cli/tests/l1/compose_refs_and_missing.rs"
    - "darkmatter/cli/tests/l1/compose_remedy_matrix.rs"
    - "darkmatter/cli/tests/l1/compose_schema.rs"
    - "darkmatter/cli/tests/l1/compose_setters.rs"
    - "darkmatter/cli/tests/l1/compose_shell.rs"
    - "darkmatter/cli/tests/l1/compose_shell_template.rs"
    - "darkmatter/cli/tests/l1/compose_state_set.rs"
    - "darkmatter/cli/tests/l1/diagnostic_positions.rs"
    - "darkmatter/cli/tests/l1/dynamic_schema_slots.rs"
    - "darkmatter/cli/tests/l1/error_renderer_corpus.rs"
    - "darkmatter/cli/tests/l1/host_registration.rs"
    - "darkmatter/cli/tests/l1/invalid_trigger_warnings.rs"
    - "darkmatter/cli/tests/l1/list_data.rs"
    - "darkmatter/cli/tests/l1/load_data.rs"
    - "darkmatter/cli/tests/l1/output_envelope.rs"
    - "darkmatter/cli/tests/l1/policy_verbs.rs"
    - "darkmatter/cli/tests/l1/property_paths.rs"
    - "darkmatter/cli/tests/l1/render_dispatch.rs"
    - "darkmatter/cli/tests/l1/render_style_acceptance.rs"
    - "darkmatter/cli/tests/l1/render_style_wiring.rs"
    - "darkmatter/cli/tests/l1/schema_key_hints.rs"
    - "darkmatter/cli/tests/l1/schema_recursive.rs"
    - "darkmatter/cli/tests/l1/schema_trigger_rename.rs"
    - "darkmatter/cli/tests/l1/schema_triggers.rs"
    - "darkmatter/cli/tests/l1/schema_validate_baseline_selection.rs"
    - "darkmatter/cli/tests/l1/schema_validate_shipped_artifacts.rs"
    - "darkmatter/dmls/src/diagnostics/frontmatter.rs"
    - "darkmatter/dmls/src/diagnostics/yaml_document.rs"
    - "darkmatter/dmls/src/overlay/mod.rs"
    - "darkmatter/dmls/tests/common/mod.rs"
    - "darkmatter/dmls/tests/fixtures/response_contracts/a3_lifecycle_faults.json"
    - "darkmatter/dmls/tests/fixtures/shared_type_editor/claudine_lifecycle.json"
    - "darkmatter/dmls/tests/l1/document_user_events.rs"
    - "darkmatter/dmls/tests/l1/lifecycle_list_errors.rs"
    - "darkmatter/dmls/tests/l1/registered_error_codes.rs"
    - "darkmatter/dmls/tests/l1/suggest_constraint_phase1.rs"
    - "darkmatter/dmls/tests/l1/user_event_templates.rs"
    - "darkmatter/dmls/tests/l1/yaml_document_catalog_editor.rs"
    - "darkmatter/lib/src/config/init.rs"
    - "darkmatter/lib/src/config/load.rs"
    - "darkmatter/lib/src/config/load/entries.rs"
    - "darkmatter/lib/src/config/load/error.rs"
    - "darkmatter/lib/src/config/load/reference.rs"
    - "darkmatter/lib/src/config/migration.rs"
    - "darkmatter/lib/src/config/network.rs"
    - "darkmatter/lib/src/config/permissions.rs"
    - "darkmatter/lib/src/config/registration.rs"
    - "darkmatter/lib/src/config/registration/bundle.rs"
    - "darkmatter/lib/src/config/registration/manifest.rs"
    - "darkmatter/lib/src/config/registration/namespaces.rs"
    - "darkmatter/lib/src/config/registration/selection.rs"
    - "darkmatter/lib/src/config/schema.rs"
    - "darkmatter/lib/src/findings/presentation/entry.rs"
    - "darkmatter/lib/src/findings/reference.rs"
    - "darkmatter/lib/src/markdown/compose/context/capture/changes.rs"
    - "darkmatter/lib/src/markdown/compose/expression/data/contract.rs"
    - "darkmatter/lib/src/markdown/compose/expression/data/error.rs"
    - "darkmatter/lib/src/markdown/compose/expression/diagnostics.rs"
    - "darkmatter/lib/src/markdown/compose/expression/error.rs"
    - "darkmatter/lib/src/markdown/compose/link_normalization.rs"
    - "darkmatter/lib/src/markdown/compose/remote_fetch.rs"
    - "darkmatter/lib/src/markdown/compose/report_diagnostics.rs"
    - "darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs"
    - "darkmatter/lib/src/markdown/compose/setters.rs"
    - "darkmatter/lib/src/markdown/errors/blocks.rs"
    - "darkmatter/lib/src/markdown/hash/mod.rs"
    - "darkmatter/lib/src/markdown/hash/write.rs"
    - "darkmatter/lib/src/markdown/lists/declaration.rs"
    - "darkmatter/lib/src/markdown/lists/error.rs"
    - "darkmatter/lib/src/markdown/lists/render.rs"
    - "darkmatter/lib/src/markdown/mod.rs"
    - "darkmatter/lib/src/markdown/types.rs"
    - "darkmatter/lib/src/style/layer.rs"
    - "darkmatter/lib/src/user_events/catalog.rs"
    - "darkmatter/lib/src/user_events/document_schema.rs"
    - "darkmatter/lib/src/user_events/execution.rs"
    - "darkmatter/lib/src/user_events/presentation.rs"
    - "darkmatter/lib/src/user_events/producer_contracts.rs"
    - "darkmatter/lib/src/user_events/template/schema.rs"
    - "darkmatter/lib/tests/fixtures/user_event_gallery.md"
    - "darkmatter/lib/tests/l1/document_data_events.rs"
    - "darkmatter/lib/tests/l1/document_schema_events.rs"
    - "darkmatter/lib/tests/l1/document_user_events.rs"
    - "darkmatter/lib/tests/l1/execution_user_events.rs"
    - "darkmatter/lib/tests/l1/inline_document_text.rs"
    - "darkmatter/lib/tests/l1/list_error_catalog.rs"
    - "darkmatter/lib/tests/l1/main.rs"
    - "darkmatter/lib/tests/l1/recursive_schema_types.rs"
    - "darkmatter/lib/tests/l1/schema_aggregate_events.rs"
    - "darkmatter/lib/tests/l1/schema_expression_syntax_checks.rs"
    - "darkmatter/lib/tests/l1/schema_grammar_descriptors.rs"
    - "darkmatter/lib/tests/l1/schemas_alphanumeric_check_cache.rs"
    - "darkmatter/lib/tests/l1/schemas_named_type_merge.rs"
    - "darkmatter/lib/tests/l1/schemas_union_postfix.rs"
    - "darkmatter/lib/tests/l1/shared_acyclic_selection.rs"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_near_miss_key_json.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_near_miss_key_plain.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_removed_key_json.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_removed_key_plain.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_slot_network_denied_json.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_slot_network_denied_plain.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_unknown_key_json.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_unknown_key_plain.snap"
    - "darkmatter/lib/tests/l1/trigger_spelling_guard.rs"
    - "darkmatter/lib/tests/l1/user_event_catalog.rs"
    - "darkmatter/lib/tests/l1/user_event_config_producers.rs"
    - "darkmatter/lib/tests/l1/user_event_parameters_producers.rs"
    - "darkmatter/lib/tests/l1/user_event_schema_producers.rs"
    - "darkmatter/user-events/config/invalid-value/event.md"
    - "darkmatter/user-events/config/malformed-path/event.md"
    - "darkmatter/user-events/config/malformed/event.md"
    - "darkmatter/user-events/config/missing-file/event.md"
    - "darkmatter/user-events/frontmatter/malformed/event.md"
    - "darkmatter/user-events/integration/always-true/event.md"
    - "darkmatter/user-events/integration/ambiguous/event.md"
    - "darkmatter/user-events/integration/conflict/event.md"
    - "darkmatter/user-events/integration/malformed/event.md"
    - "darkmatter/user-events/integration/missing-file/event.md"
    - "darkmatter/user-events/integration/not-approved/event.md"
    - "darkmatter/user-events/list/cycle/event.md"
    - "darkmatter/user-events/list/empty/event.md"
    - "darkmatter/user-events/list/invalid-type/event.md"
    - "darkmatter/user-events/list/invalid-value/event.md"
    - "darkmatter/user-events/list/malformed/event.md"
    - "darkmatter/user-events/list/missing/event.md"
    - "darkmatter/user-events/list/not-allowed/event.md"
    - "darkmatter/user-events/list/runaway/event.md"
    - "darkmatter/user-events/list/unknown/event.md"
    - "darkmatter/user-events/parameters/ambiguous/event.md"
    - "darkmatter/user-events/parameters/invalid-type/event.md"
    - "darkmatter/user-events/parameters/invalid-value/event.md"
    - "darkmatter/user-events/parameters/malformed-path/event.md"
    - "darkmatter/user-events/parameters/missing-file/event.md"
    - "darkmatter/user-events/parameters/missing/event.md"
    - "darkmatter/user-events/parameters/removed/event.md"
    - "darkmatter/user-events/parameters/unknown/event.md"
    - "darkmatter/user-events/schema/conflict/event.md"
    - "darkmatter/user-events/schema/cycle/event.md"
    - "darkmatter/user-events/schema/empty/event.md"
    - "darkmatter/user-events/schema/invalid-type/event.md"
    - "darkmatter/user-events/schema/malformed-path/event.md"
    - "darkmatter/user-events/schema/malformed/event.md"
    - "darkmatter/user-events/schema/missing-file/event.md"
    - "darkmatter/user-events/schema/not-allowed/event.md"
    - "darkmatter/user-events/schema/not-approved/event.md"
    - "darkmatter/user-events/schema/not-readable/event.md"
    - "darkmatter/user-events/schema/unknown/event.md"
    - "simplified-schema/lib/src/coercion/engine.rs"
    - "simplified-schema/lib/src/coercion/mod.rs"
    - "simplified-schema/lib/src/envelope.rs"
    - "simplified-schema/lib/src/errors.rs"
    - "simplified-schema/lib/src/lib.rs"
    - "simplified-schema/lib/src/resolve.rs"
    - "simplified-schema/lib/src/resolve/inspect.rs"
    - "simplified-schema/lib/src/resolve/recursive.rs"
    - "simplified-schema/lib/src/resolve/select.rs"
    - "simplified-schema/lib/src/schema/layer.rs"
    - "simplified-schema/lib/src/schema/mod.rs"
    - "simplified-schema/lib/src/simplified/convert.rs"
    - "simplified-schema/lib/src/simplified/source.rs"
    - "simplified-schema/lib/src/simplified/standalone.rs"
    - "simplified-schema/lib/src/triggers/assemble.rs"
    - "simplified-schema/lib/src/triggers/envelope.rs"
    - "simplified-schema/lib/src/validate.rs"
    - "simplified-schema/lib/src/validation.rs"
    - "simplified-schema/lib/src/yaml_documents/load.rs"
    - "simplified-schema/lib/src/yaml_documents/registry.rs"
    - "simplified-schema/lib/tests/l1/isolated_constraint.rs"
    - "simplified-schema/lib/tests/l1/object_composition.rs"
    - "simplified-schema/lib/tests/l1/shared_error_order.rs"
docs_updated_during_phase_2:
    - "claudine/docs/cli/sequence.md"
    - "claudine/docs/topics/composition.md"
    - "claudine/docs/topics/configuration.md"
    - "claudine/docs/topics/flow-control/looping.md"
    - "claudine/docs/topics/flow-control/sequences.md"
    - "claudine/docs/topics/schemas.md"
    - "darkmatter/docs/cli/data-contracts.md"
    - "darkmatter/docs/cli/hash.md"
    - "darkmatter/docs/cli/init.md"
    - "darkmatter/docs/cli/policy.md"
    - "darkmatter/docs/errors/README.md"
    - "darkmatter/docs/errors/composition-problems.md"
    - "darkmatter/docs/errors/file-reference-failures.md"
    - "darkmatter/docs/errors/user-events.md"
    - "darkmatter/docs/topics/configuration.md"
    - "darkmatter/docs/topics/host-registration.md"
    - "darkmatter/docs/topics/list-documents.md"
    - "darkmatter/docs/topics/loading-data.md"
    - "darkmatter/docs/topics/permissions.md"
    - "darkmatter/docs/topics/schemas/definition.md"
    - "darkmatter/docs/topics/schemas/schema-slots.md"
    - "darkmatter/docs/topics/schemas/schema-triggers.md"
    - "simplified-schema/docs/topics/diagnostics.md"
    - "simplified-schema/docs/topics/language/objects-and-named-types.md"
    - "simplified-schema/docs/topics/simplified-schema-struct.md"
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
    - ".claude/skills/claudine/SKILL.md"
    - ".claude/skills/darkmatter/SKILL.md"
    - ".claude/skills/darkmatter/errors.md"
    - ".claude/skills/darkmatter/frontmatter.md"
    - ".claude/skills/darkmatter/schema.md"
    - ".claude/skills/darkmatter/user-events.md"
    - ".claude/skills/simplified-schema/SKILL.md"
    - "claudine/docs/use-skills/use-claudine/config.md"
    - "darkmatter/docs/use-skills/use-darkmatter/authoring.md"
    - "darkmatter/docs/use-skills/use-darkmatter/cli.md"
source_files_during_phase_3:
- claudine/cli/src/commands/document_check/mod.rs
- claudine/cli/src/commands/document_check/preview.rs
- claudine/cli/src/commands/wrap/launch_plan/tests.rs
- claudine/cli/src/output/error_walker/tests.rs
- claudine/cli/tests/l1/compose_cli.rs
- claudine/cli/tests/l1/ctx_per_run.rs
- claudine/cli/tests/l1/current_boundaries.rs
- claudine/cli/tests/l1/current_pid.rs
- claudine/cli/tests/l1/dry_run_authored_trails.rs
- claudine/cli/tests/l1/dry_run_body_sections.rs
- claudine/cli/tests/l1/dry_run_check.rs
- claudine/cli/tests/l1/dry_run_discovery_shapes.rs
- claudine/cli/tests/l1/dry_run_empty_inline_prompt.rs
- claudine/cli/tests/l1/dry_run_missing_inputs.rs
- claudine/cli/tests/l1/dry_run_network_approval.rs
- claudine/cli/tests/l1/dry_run_one_row_per_cause.rs
- claudine/cli/tests/l1/dry_run_recovery_wrappers.rs
- claudine/cli/tests/l1/dry_run_root_independent.rs
- claudine/cli/tests/l1/effective_diagnostic_render.rs
- claudine/cli/tests/l1/error_renderer_corpus.rs
- claudine/cli/tests/l1/inline_prompt_shell_preflight.rs
- claudine/cli/tests/l1/launch_trigger_schemas.rs
- claudine/cli/tests/l1/lifecycle_mixed_span_validation.rs
- claudine/cli/tests/l1/live_recovered_warnings.rs
- claudine/cli/tests/l1/research_sequence_artifacts.rs
- claudine/cli/tests/l1/section_value_origin.rs
- claudine/cli/tests/l1/sequence_errors_cli.rs
- claudine/cli/tests/l1/sequence_grammar_matrix.rs
- claudine/cli/tests/l1/sequence_initialize_include_preflight.rs
- claudine/cli/tests/l1/sequence_live_empty_prompt.rs
- claudine/cli/tests/l1/sequence_preflight_baselines.rs
- claudine/cli/tests/l1/sequence_sources_cli.rs
- claudine/cli/tests/l1/sequence_task_providers.rs
- claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__01-undeclared-property.snap
- claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__02-expression-parse-error.snap
- claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__03-missing-file-transclusion.snap
- claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__04-missing-prologue.snap
- claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__06-unterminated-block.snap
- claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__07-invalid-block-condition.snap
- claudine/cli/tests/l1/task_guards.rs
- claudine/cli/tests/l1/task_input_precedence.rs
- claudine/cli/tests/l1/with_file_provenance.rs
- claudine/cli/tests/l1/wrap_compose_validation.rs
- claudine/cli/tests/level2/level2_invalid_file_reference_capture.rs
- claudine/cli/tests/prompts/shipped_prompt_contract.rs
- claudine/lib/generated/globals.lifecycle.json
- claudine/lib/src/composition/error/empty_prompt.rs
- claudine/lib/src/composition/error/mod.rs
- claudine/lib/src/composition/error/render/provider.rs
- claudine/lib/src/composition/error/tests.rs
- claudine/lib/src/composition/error/user_events.rs
- claudine/lib/src/composition/error/user_events/tests.rs
- claudine/lib/src/composition/sequence/grammar.rs
- claudine/lib/src/composition/sequence/task/tests.rs
- claudine/lib/tests/l1/host_catalog.rs
- darkmatter/cli/src/commands/compose/combined.rs
- darkmatter/cli/src/commands/render.rs
- darkmatter/cli/src/render_style.rs
- darkmatter/cli/tests/fixtures/error_renderer/md-compose-01-undeclared-property.stderr.txt
- darkmatter/cli/tests/fixtures/error_renderer/md-compose-02-expression-parse-error.stderr.txt
- darkmatter/cli/tests/fixtures/error_renderer/md-compose-03-missing-file-transclusion.stderr.txt
- darkmatter/cli/tests/fixtures/error_renderer/md-compose-04-missing-prologue.stderr.txt
- darkmatter/cli/tests/fixtures/error_renderer/md-compose-06-unterminated-block.stderr.txt
- darkmatter/cli/tests/fixtures/error_renderer/md-compose-07-invalid-block-condition.stderr.txt
- darkmatter/cli/tests/fixtures/findings/notes_json.json
- darkmatter/cli/tests/fixtures/findings/notes_plain.txt
- darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_json.txt
- darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_markdown.txt
- darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_plain.txt
- darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_json.txt
- darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_markdown.txt
- darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_plain.txt
- darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_listing_json.txt
- darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_listing_plain.txt
- darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_missing_input_json.txt
- darkmatter/cli/tests/l1/collection_blocks.rs
- darkmatter/cli/tests/l1/compose_after_initialize.rs
- darkmatter/cli/tests/l1/compose_call_warnings.rs
- darkmatter/cli/tests/l1/compose_collection_controls.rs
- darkmatter/cli/tests/l1/compose_combined_report.rs
- darkmatter/cli/tests/l1/compose_data_output.rs
- darkmatter/cli/tests/l1/compose_diagnostic_identity.rs
- darkmatter/cli/tests/l1/compose_expression_failures.rs
- darkmatter/cli/tests/l1/compose_file_interpolate.rs
- darkmatter/cli/tests/l1/compose_file_predicates.rs
- darkmatter/cli/tests/l1/compose_foreign_documents.rs
- darkmatter/cli/tests/l1/compose_host_scope.rs
- darkmatter/cli/tests/l1/compose_inclusion_failure_findings.rs
- darkmatter/cli/tests/l1/compose_interpolation.rs
- darkmatter/cli/tests/l1/compose_member_warnings.rs
- darkmatter/cli/tests/l1/compose_missing_target_recovery.rs
- darkmatter/cli/tests/l1/compose_portable_paths.rs
- darkmatter/cli/tests/l1/compose_refs_and_missing.rs
- darkmatter/cli/tests/l1/compose_report_diagnostics.rs
- darkmatter/cli/tests/l1/compose_schema_enhancements.rs
- darkmatter/cli/tests/l1/compose_state_set.rs
- darkmatter/cli/tests/l1/compose_terminal_detection.rs
- darkmatter/cli/tests/l1/compose_transclusion.rs
- darkmatter/cli/tests/l1/compose_unknown_identifiers.rs
- darkmatter/cli/tests/l1/compose_value_provenance.rs
- darkmatter/cli/tests/l1/config_notices.rs
- darkmatter/cli/tests/l1/entry_point_parity.rs
- darkmatter/cli/tests/l1/error_renderer_corpus.rs
- darkmatter/cli/tests/l1/expression_recovery.rs
- darkmatter/cli/tests/l1/layout_style_frontmatter.rs
- darkmatter/cli/tests/l1/link_titles.rs
- darkmatter/cli/tests/l1/literal_glob_hint.rs
- darkmatter/cli/tests/l1/load_data.rs
- darkmatter/cli/tests/l1/output_envelope.rs
- darkmatter/cli/tests/l1/policy_verbs.rs
- darkmatter/cli/tests/l1/reference_report.rs
- darkmatter/cli/tests/l1/render_basic.rs
- darkmatter/cli/tests/l1/render_dispatch.rs
- darkmatter/cli/tests/l1/render_style_carried_warnings.rs
- darkmatter/cli/tests/l1/schema_recursive.rs
- darkmatter/cli/tests/l1/supplied_section_recovery.rs
- darkmatter/cli/tests/l1/user_event_occurrences.rs
- darkmatter/cli/tests/l1/validate_refs.rs
- darkmatter/cli/tests/level2/level2_errors.rs
- darkmatter/cli/tests/level2/level2_reference_report.rs
- darkmatter/dmls/src/diagnostics/call_check.rs
- darkmatter/dmls/src/diagnostics/document_events.rs
- darkmatter/dmls/src/diagnostics/frontmatter.rs
- darkmatter/dmls/src/diagnostics/nested_span.rs
- darkmatter/dmls/src/overlay/directives.rs
- darkmatter/dmls/src/overlay/error_codes.rs
- darkmatter/dmls/src/overlay/mod.rs
- darkmatter/dmls/src/providers/collections.rs
- darkmatter/dmls/src/providers/diagnostics.rs
- darkmatter/dmls/src/providers/dsl.rs
- darkmatter/dmls/src/providers/wiki.rs
- darkmatter/dmls/tests/fixtures/response_contracts/a3_diagnostics.json
- darkmatter/dmls/tests/fixtures/response_contracts/a3_lifecycle_faults.json
- darkmatter/dmls/tests/l1/claudine_schema_discovery.rs
- darkmatter/dmls/tests/l1/document_user_events.rs
- darkmatter/dmls/tests/l1/lifecycle_event_views.rs
- darkmatter/dmls/tests/l1/lifecycle_list_errors.rs
- darkmatter/dmls/tests/l1/lsp_session.rs
- darkmatter/dmls/tests/l1/registered_error_codes.rs
- darkmatter/dmls/tests/l1/typed_load_data_editor.rs
- darkmatter/dmls/tests/l1/user_event_templates.rs
- darkmatter/lib/src/findings/mod.rs
- darkmatter/lib/src/lifecycle/validate.rs
- darkmatter/lib/src/markdown/cleanup/link_titles.rs
- darkmatter/lib/src/markdown/compose/call_precheck.rs
- darkmatter/lib/src/markdown/compose/collection_blocks/analysis.rs
- darkmatter/lib/src/markdown/compose/collection_blocks/engine.rs
- darkmatter/lib/src/markdown/compose/collection_blocks/error.rs
- darkmatter/lib/src/markdown/compose/context/report.rs
- darkmatter/lib/src/markdown/compose/expression/call_check.rs
- darkmatter/lib/src/markdown/compose/expression/current_member_check.rs
- darkmatter/lib/src/markdown/compose/expression/data/error.rs
- darkmatter/lib/src/markdown/compose/expression/data/load.rs
- darkmatter/lib/src/markdown/compose/expression/data/mod.rs
- darkmatter/lib/src/markdown/compose/expression/data/options.rs
- darkmatter/lib/src/markdown/compose/expression/data/parse.rs
- darkmatter/lib/src/markdown/compose/expression/diagnostics.rs
- darkmatter/lib/src/markdown/compose/expression/error.rs
- darkmatter/lib/src/markdown/compose/expression/member_check.rs
- darkmatter/lib/src/markdown/compose/icmp.rs
- darkmatter/lib/src/markdown/compose/interpolation/evaluator.rs
- darkmatter/lib/src/markdown/compose/interpolation/rewrite.rs
- darkmatter/lib/src/markdown/compose/link_normalization.rs
- darkmatter/lib/src/markdown/compose/link_title_warnings.rs
- darkmatter/lib/src/markdown/compose/report_diagnostics.rs
- darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs
- darkmatter/lib/src/markdown/compose/transclusion/engine.rs
- darkmatter/lib/src/markdown/compose/transclusion/mod.rs
- darkmatter/lib/src/markdown/compose/transclusion/parser.rs
- darkmatter/lib/src/markdown/compose/transclusion/types.rs
- darkmatter/lib/src/markdown/compose/unknown_identifiers.rs
- darkmatter/lib/src/markdown/normalize/mod.rs
- darkmatter/lib/src/markdown/normalize/types.rs
- darkmatter/lib/src/markdown/output/code_block.rs
- darkmatter/lib/src/markdown/reference/validate.rs
- darkmatter/lib/src/markdown/types.rs
- darkmatter/lib/src/style/layer.rs
- darkmatter/lib/src/style/mod.rs
- darkmatter/lib/src/user_events/catalog.rs
- darkmatter/lib/src/user_events/document.rs
- darkmatter/lib/src/user_events/document_reference.rs
- darkmatter/lib/src/user_events/document_schema.rs
- darkmatter/lib/src/user_events/execution.rs
- darkmatter/lib/src/user_events/interpolation.rs
- darkmatter/lib/src/user_events/producer_contracts.rs
- darkmatter/lib/tests/fixtures/user_event_gallery.md
- darkmatter/lib/tests/l1/current_root_migration_guard.rs
- darkmatter/lib/tests/l1/diagnostic_projection.rs
- darkmatter/lib/tests/l1/diagnostic_source_provenance.rs
- darkmatter/lib/tests/l1/document_reference_events.rs
- darkmatter/lib/tests/l1/document_schema_events.rs
- darkmatter/lib/tests/l1/document_user_events.rs
- darkmatter/lib/tests/l1/error_snapshots/deferred_set.rs
- darkmatter/lib/tests/l1/error_snapshots/transclusion.rs
- darkmatter/lib/tests/l1/load_data_execution.rs
- darkmatter/lib/tests/l1/load_data_options.rs
- darkmatter/lib/tests/l1/main.rs
- darkmatter/lib/tests/l1/reference_report.rs
- darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_failure_json.snap
- darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_failure_plain.snap
- darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_pending_section_target_json.snap
- darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_pending_section_target_plain.snap
- darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_remote_needs_approval_json.snap
- darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_remote_needs_approval_plain.snap
- darkmatter/lib/tests/l1/user_event_catalog.rs
- darkmatter/lib/tests/l1/user_event_document_producers.rs
- darkmatter/lib/tests/l1/user_event_expression_producers.rs
- darkmatter/lib/tests/l1/user_event_occurrences.rs
- darkmatter/lib/tests/l1/user_event_parameters_producers.rs
- darkmatter/lib/tests/l1/user_event_presentation.rs
- darkmatter/lib/tests/l1/user_event_reference_producers.rs
- darkmatter/lib/tests/l1/user_event_templates.rs
- darkmatter/user-events/body/empty/event.md
- darkmatter/user-events/code-block/unknown/event.md
- darkmatter/user-events/collection/invalid-type/event.md
- darkmatter/user-events/collection/not-iterable/event.md
- darkmatter/user-events/collection/untyped-source/event.md
- darkmatter/user-events/condition/undefined-untyped/event.md
- darkmatter/user-events/data/ambiguous/event.md
- darkmatter/user-events/data/invalid-option/event.md
- darkmatter/user-events/data/invalid-type/event.md
- darkmatter/user-events/data/malformed/event.md
- darkmatter/user-events/data/not-allowed/event.md
- darkmatter/user-events/data/unsupported/event.md
- darkmatter/user-events/directive/invalid-option/event.md
- darkmatter/user-events/directive/malformed/event.md
- darkmatter/user-events/directive/not-allowed/event.md
- darkmatter/user-events/directive/unclosed/event.md
- darkmatter/user-events/directive/unknown/event.md
- darkmatter/user-events/directive/unopened/event.md
- darkmatter/user-events/expression/arguments/ambiguous/event.md
- darkmatter/user-events/expression/arguments/invalid-type/event.md
- darkmatter/user-events/expression/arguments/invalid-value/event.md
- darkmatter/user-events/expression/arguments/missing/event.md
- darkmatter/user-events/expression/arguments/too-many/event.md
- darkmatter/user-events/expression/invalid-type/event.md
- darkmatter/user-events/expression/malformed/event.md
- darkmatter/user-events/expression/not-allowed/event.md
- darkmatter/user-events/expression/runaway/event.md
- darkmatter/user-events/expression/unknown/event.md
- darkmatter/user-events/heading/conflict/event.md
- darkmatter/user-events/heading/invalid-value/event.md
- darkmatter/user-events/image/empty/event.md
- darkmatter/user-events/image/malformed-url/event.md
- darkmatter/user-events/image/missing-file/event.md
- darkmatter/user-events/image/unsupported/event.md
- darkmatter/user-events/interpolate/not-allowed/event.md
- darkmatter/user-events/interpolate/undefined-untyped/event.md
- darkmatter/user-events/link/deprecated/event.md
- darkmatter/user-events/link/empty/event.md
- darkmatter/user-events/link/malformed-url/event.md
- darkmatter/user-events/link/malformed/event.md
- darkmatter/user-events/link/missing-anchor/event.md
- darkmatter/user-events/link/missing-file/event.md
- darkmatter/user-events/link/not-portable/event.md
- darkmatter/user-events/style/conflict/event.md
- darkmatter/user-events/style/deprecated/event.md
- darkmatter/user-events/style/empty/event.md
- darkmatter/user-events/style/invalid-type/event.md
- darkmatter/user-events/style/invalid-value/event.md
- darkmatter/user-events/style/unknown/event.md
- darkmatter/user-events/transclude/conflict/event.md
- darkmatter/user-events/transclude/cycle/event.md
- darkmatter/user-events/transclude/invalid-option/event.md
- darkmatter/user-events/transclude/malformed-path/event.md
- darkmatter/user-events/transclude/malformed-url/event.md
- darkmatter/user-events/transclude/missing-file/event.md
- darkmatter/user-events/transclude/missing/event.md
- darkmatter/user-events/transclude/not-approved/event.md
- darkmatter/user-events/transclude/not-readable/event.md
- darkmatter/user-events/transclude/not-ready/event.md
- renderable/src/output/link_metadata.rs
docs_updated_during_phase_3:
- darkmatter/docs/cli/data-contracts.md
- darkmatter/docs/cli/graph.md
- darkmatter/docs/cli/policy.md
- darkmatter/docs/cli/validate.md
- darkmatter/docs/errors/composition-problems.md
- darkmatter/docs/errors/file-reference-failures.md
- darkmatter/docs/errors/user-events.md
- darkmatter/docs/inline/preflight-checks.md
- darkmatter/docs/inline/toc-linking.md
- darkmatter/docs/lsp/features.md
- darkmatter/docs/topics/hyperlinking.md
- darkmatter/docs/topics/loading-data.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
- .claude/skills/darkmatter/expressions.md
- .claude/skills/darkmatter/library-surfaces.md
- .claude/skills/darkmatter/user-events.md
---

# Implementation Log for 2026-12-05-event-templates-own-their-messages (6 phases)

## Phase 1

- Started from commit `dde17074b`, branch `feat/fix-sequence`, Linux host (16 cores).
- Baseline (Wave 1): `darkmatter` `just test --no-fail-fast` → 19,765 passed, 0 failed, 10 skipped, no test at or above 5 s (log: `baseline/darkmatter-l1.log`, exit 0). Claudine baseline run started after Darkmatter's finished, before any source edit (log: `baseline/claudine-l1.log`).
- Migration ledger written at `implementation.md` (family checklist, parent refusal tokens, producer index entries).
- Wave 2 interfaces (done by the orchestrator, serially, so parallel workers do not collide):
  - `EventApp {Md, Claudine, Dmls}` on `EventFacts` (serialized `app`, default `md`), `app` in the shared `event_common` partial, `normalize_example` fills an omitted `example.app` with `md` and refuses anything else; `EventOccurrence::with_app` (idempotent, recursive into the cause, new preparation cell, same delivery claim).
  - Templates read facts under one `err` root: `FactsLookup` unwraps `err.`; admission refuses any other root with `expression/unknown`. All 154 shipped templates and the template test fixtures were prefixed mechanically (`detail.` → `err.detail.`); wording unchanged.
  - `TemplateError.problem: Option<TemplateProblem>` (`TemplateReason` snake_case tokens from the plan's refusal table), copied into `CatalogProblem.problem`.
  - `detail-usage` frontmatter key admitted and parsed (absent ≠ `{}`), consumers `lifecycle`/`report`.
  - `user_events::source` (`EventAnchor`, `CapturedSite`, `ExcerptTarget`, `CapturedSources`), `DiagnosticDisplay.captured`/`captured_related`, `EventOccurrence::new_with_source`, `captured_sources`, `source_for`.
  - `PresentationPlan`/`PlanBlock` on `PreparedMessage` (prose-only for now).
  - `user_events::producer_contracts` index with `supported_paths`, `observed_paths`, `check_occurrence`.
  - `LEGACY_DETAIL_USAGE` exact-prefix set naming every unmigrated template (the old `lifecycle/not-allowed` parent stays in it until its Wave 4 rewrite).
  - `Lifecycle::NotAllowed(LifecycleRefusalKind)` with optional children `resume` and `shell`; both codes added to `ACTIVE_CLASSIFICATIONS`.
  - Regenerated: root `just shipped-schemas` (twice, before and after the classification partial changed) and `just user-event-catalog --write` (154 templates, 170 active classifications verified; gallery records now carry `"app": "md"`).
- Claudine baseline: `just test --no-fail-fast` → 16,721 passed, 0 failed, 16 skipped, exit 0, 13 min 30 s. 7 tests at or above 5 s on the unmodified tree (pre-existing, load-sensitive spawn-heavy dry runs): `dry_run_interactive_session::model_presence::inline_task::populated` (5.31 s) and six `dry_run_root_independent::*` cases (5.15–5.62 s). The baseline ran concurrently with nothing else on the host except its own build.
- Wave 3 launched as three parallel workers with disjoint file ownership: template language (`template/*`, function dispatch policy), source anchors (`simplified-schema` positions, `user_events/source.rs`, capture seams), Claudine resume changes (`coordinator/active.rs`, `LifecycleResumeIncompatible`, `loop_control.rs`).
- Claudine resume worker finished: `SessionCompatibilityProperty` (12 facet tokens, `Extra(key)` → `extra:<key>`) and `SessionCompatibilityChange { property, before?, after? }`; `incompatibilities` returns typed changes in the old order; the eight plain settings publish `mask_secrets`-redacted strings (absent model omits its side), `system_prompt`/`mcp_servers`/`overlay`/`extra:*` publish only the token. `LifecycleResumeIncompatible { source_path, changed }`; native `Display` lists tokens; the Claudine status block keeps the old human labels via `label()`. No-launch and failure-then-one-finalize unchanged. Tests: `coordinator/tests.rs` (`all_facets_changed_are_named_in_comparison_order`, `provider_specific_keys_follow_the_earlier_key_then_the_later`, `plain_settings_publish_both_sides`, `published_values_never_carry_a_credential`, …), `session_key/tests.rs::a_published_change_never_carries_a_planted_credential` (through the real `session_compat_key` with planted credentials), `error/tests.rs`, `loop_control/tests/retry_resume.rs`. 34-test slice green, `just lint` clean.
- Template language worker finished: `template/directives.rs` (restricted program: `::block when=`, `::map` over a declared `err.detail` array or `err.related` with `i`, `::code` excerpt placements with `context`), `template/usage.rs` (leaf accounting, `detail-usage` checks against `producer_contracts`, legacy migration findings), `FunctionDispatch::{Standard, PureBuiltins}` on `EvaluationLookup` with `builtin_slot_class`, `template_value(err.location)` intrinsic, coordinate-read refusal, `err.cause.detail` exact-code guard, `render_with_sources`, `migration_findings`. Tests added in `user_event_templates.rs` (13), `user_event_authoring.rs` (1), `user_event_catalog.rs` (1); slice 72/72 green; `just user-event-catalog --check` and `just lint` green.
- Source anchors worker finished (partial by its own report): `PositionMap::exact_range`; `CapturedSite::{frontmatter_property, data_property, body_text, from_excerpt}`, `source::excerpt` → `CapturedExcerpt { link_line, lines }`; captures at Darkmatter schema-problem seams, transcluded children's own values, Darkmatter lifecycle refusals in `md compose` (new `report_diagnostics::WithAuthoredSource` wrapper, wired in `cli/src/commands/compose/lifecycle.rs`), Claudine single-property frontmatter excerpts (lifecycle placement refusal, inline-compose `sequence` mismatch when authored). Still uncaptured: inherited parent values (no excerpt, correctly not the receiving document's text), overlay suppliers (`Supplier::with_captured` ready, no producer proves `written_at` yet), tolerated transclusion warning causes, `captured_related`, remaining body-site `DiagnosticExcerpt` callers. Tests: `simplified-schema` `exact_ranges` (4), `darkmatter` `captured_excerpts` (15) + `diagnostic_excerpts` (7), Claudine `report_diagnostics/tests.rs` (2).
- Orchestrator: Darkmatter producers in `execution.rs` now send typed refusal tokens for the family (`initialize_shell` → `lifecycle/not-allowed/shell`, `action_placement`, `action_order`, `with_unsupported`, `function_key_values_unsupported`, `before_preflight`, `break_outside_loop`, `prep_unavailable`, `edit_unsupported`, `cancellation_recovery`); wrote the parent and both child templates (blocks per reason, `::map err.detail.changed`, `::code {{ err.location }}`); the parent left `LEGACY_DETAIL_USAGE`. `just user-event-catalog --write`: 156 templates, 170 active classifications verified.
- Wave 4/5 workers finished (presentation placements, refusal producers, DMLS authoring, docs and skills); see the migration ledger (`implementation.md`) for the producer and test inventory.
- First full Darkmatter gate after the waves: 19,829 run, 16 failed, none slow. Fixed:
  - classification registry tests (two new children, 184 codes / 222 prefixes);
  - `err` catalog gained `app` (`partials/error.yaml`) and root `just shipped-schemas` regenerated;
  - the template "shape-only" function list moved into the function registry (`functions::reveals_only_argument_shape`) for the type-scope guard;
  - DMLS reads the template root from `PreparedTemplate::expression_root()` for the root-catalog guard;
  - the template file-read source guard scans `template/completion.rs`;
  - CLI fixtures/baselines and DMLS goldens: every diff line was an added `"app": …` (43 lines, diffed before blessing).
- Darkmatter gate: `just test --no-fail-fast` → 19,830 passed, 0 failed, 10 skipped, no test ≥ 5 s (4 min 31 s). `just lint` clean. `simplified-schema` `just test` → 2,804 + 2,327 passed; `just lint` clean.
- First full Claudine gate: 16,731 run, 84 failed. Causes and fixes:
  - real bug: several Claudine-delivered records said `app: md` (dry-run JSON envelope, CLI-captured errors, stored occurrences re-attributed per read, which also broke `Arc::ptr_eq` shared-view tests). Fixed by attributing once where an occurrence is stored (`diagnostics/{user_events,restored}.rs`, `composition/prepare.rs`, `cli/src/output/error_walker.rs`, `cli/src/commands/document_check/outcome.rs`);
  - 45 insta snapshots (`dry_run_check`, `error_renderer_corpus`): only `+ "app": "claudine"` lines;
  - lifecycle refusal assertions moved from native prose to the template wording or the `misplaced_when` / `break_outside_loop` tokens (`sequence_grammar_matrix`, `lifecycle_directive_matrix`, `loop_break`, `dry_run_root_independent`, `dry_run_schema_key_occurrences`);
  - `dispatch-inventory.json` regenerated (a new test-fixture reference site, not dispatch);
  - `branch_admission::a_capped_group_keeps_at_most_cap_branches_alive_and_builds_one_per_leg` failed once under full load and passed 3/3 exact-name reruns: load-sensitive, unchanged.
- Regression found while fixing Claudine: a `dm.check.not_checked` row's related note quoted a migrated blocker's `reason` token (`misplaced_when`). Fixed in `findings/sink.rs::blocking_reason` (see decisions); test `user_event_lifecycle_refusals::a_check_blocked_by_a_refusal_quotes_its_rendered_sentence_not_its_token`.
- Final gates after all fixes: Darkmatter 19,830 passed / 0 failed; Claudine `just test --no-fail-fast` → 16,731 passed, 0 failed, 16 skipped, no test ≥ 5 s (11 min 23 s); `just lint` clean in darkmatter, claudine, simplified-schema; `just check-tier-coverage darkmatter claudine simplified-schema` clean.
- Bracket 3 (dependents): `cargo check --tests` of every workspace dependent of darkmatter/claudine/simplified-schema (`biscuit-icon-cli`, `biscuit-speaks-cli`, `biscuit-terminal-cli`, `messenger`, `messenger-cli`, `claudine-contract`, `claudine-gen`, `playa-cli`, `sniff-detection-cli`, `research`) is clean; none reads user-event records, so no further tests were narrowed in.
- Claudine L2 (tmux, headless), run by name: all 10 pass after updates. The six `level2_lifecycle_resume_refuses_when_refresh_changes_*` assert the `lifecycle/not-allowed/resume` title, each case's changed-setting bullet with before/after values, and the `retry` remedy; the two initialize-shell cases pass. `level2_tmux_mismatch_renders_styled_diagnostic_with_yaml` and `level2_tmux_removed_key_renders_styled_diagnostic_with_yaml` were already failing before this phase (slow-test log at commits `e54812dce`, `8de4372c7`; cause `ea9427d28` removed the full-frontmatter appendix by design); updated to that design (no YAML for the two-property mismatch, matching the L1 PTY test; the single `2 │ pre_checks:` excerpt row for the removed key). Their WezTerm twins were updated the same way but skip on this host.
- Cross-OS (`just cross-check <pkg> --os <os>`; criteria met: terminal output and diagnostics changed, blast radius above three packages):
  - WSL2: simplified-schema 2,804 passed; darkmatter 14,180 passed; claudine 7,939 passed.
  - Native Windows: simplified-schema 2,803 passed; darkmatter 14,115 passed; claudine 7,840 passed. The first darkmatter attempt failed to link with `os error 1455` because I ran the Windows and WSL legs concurrently on the one machine (a documented rig trap); the poisoned `target\x86_64-pc-windows-msvc` of this worktree's clone was removed and the legs rerun one after another.
  - macOS: not tested. Every `macos` leg on `bolt` stops with `just: command not found` after building its archive (documented rig trap: `/opt/homebrew/bin` is off the bash login `PATH`; the fix is on the rig, which this session did not change). No test ran, so `os-failing` is not set; a pull request's CI proves macOS.

### Requirement → test mapping (Phase 1)

| Requirement | Tests |
| --- | --- |
| `err` root only; pure built-ins; effectful/host/coordinate reads refused | `darkmatter::l1 user_event_templates::*` (admission, dispatch, coordinate refusal), `user_event_authoring::*` |
| `::block` / `::map` / `::code` restricted program, inactive branches checked | `user_event_templates::*` (zero/one/many map items, nested/callback maps, inactive branches) |
| leaf usage accounting, `detail-usage` matrix, producer-proved unread facts | `user_event_templates::*`, `user_event_catalog::*`, `user_event_lifecycle_refusals::*` (`check_occurrence` over real producers) |
| `example.app` default and validation; `app` on records | `user_event_templates::*`, `user_event_records::*`, `findings::reported_codes` snapshots, CLI `output_envelope`, `schema_validate_shipped_artifacts` |
| exact source capture and slicing | `simplified-schema::l1 exact_ranges` (4), `darkmatter::l1 captured_excerpts` (15), `diagnostic_excerpts` (7), Claudine `report_diagnostics/tests.rs` (2) |
| retained plan, placed excerpts, no file reads in preparation/presentation, machine output excerpt-free | `user_event_presentation::placed_excerpts::*` (12, incl. source guard), `user_event_occurrences::*` |
| typed resume changes, redaction | Claudine `coordinator/tests.rs`, `session_key/tests.rs::a_published_change_never_carries_a_planted_credential`, `error/tests.rs`, `retry_resume.rs`; L2 `level2_lifecycle_resume_refuses_when_refresh_changes_*` |
| `lifecycle/not-allowed/{shell,resume}` selected with no fallback; parent survives; selection forms distinct | `user_event_lifecycle_refusals::*` (7), Claudine `error/user_events/tests.rs::lifecycle_refusals::*` (4), L2 initialize-shell cases |
| `app` attribution per host (md/claudine/dmls) | `user_event_lifecycle_refusals::a_refusal_md_reports_is_attributed_to_md`, Claudine `user_event_occurrences::direct_inline_and_sequence_prompt_preparation_project_the_shared_classified_facts`, `dry_run_check` snapshots, DMLS response-contract goldens |
| DMLS completion/diagnostics for templates | `darkmatter-lsp::l1 user_event_templates::*`, `user_event_occurrences::*`, `document_user_events::*` |
| not-checked rows explain migrated blockers in prose | `user_event_lifecycle_refusals::a_check_blocked_by_a_refusal_quotes_its_rendered_sentence_not_its_token`, `findings::a_skipped_check_retains_its_classified_blockers_original_reason` |

Skipped or pre-existing: macOS cross-check (rig); WezTerm L2 twins (no WezTerm on this host); the two tmux capture L2 tests were red before this phase (updated, now green).

## Phase 2

- Split: three parallel workers by family (A: `schema`/`list`/`frontmatter`; B: `parameters`; C: `config`/`integration`). Shared files (`catalog.rs` legacy set, `producer_contracts.rs`) are edited only at each worker's own lines/markers; the orchestrator owns `implementation.md`, the gallery, this log, and the phase gates.
- Ken's commit job committed most of this phase's work mid-run as `e39595965` ("fix(darkmatter): let user-event templates own diagnostic messages"); the remainder is uncommitted. Phase 2's file lists in frontmatter are that commit's files plus the working tree, excluding other sessions' spec folders and `prompts/`.

### Wave 6-7: migration (three parallel workers)

- All 39 templates are strict: `parameters/*` (8), `schema/*` (11), `list/*` (9), `frontmatter/malformed`, `config/*` (4), `integration/*` (6). None remain in `LEGACY_DETAIL_USAGE`. Each template has a closed declaration shrunk to its real producers, a token `reason` enum, one `::block` per token with an explanation and remedy, and `::code {{ err.location }}`. Per-family ledgers (removed prose → facts, tokens, producer index entries and proving tests) are in `implementation.md`.
- New proving tests: `darkmatter/lib/tests/l1/user_event_{schema,parameters,config}_producers.rs`, `darkmatter/cli/src/io/tests.rs`, Claudine `document_facts_proofs`, `diagnostics/user_events/tests.rs`, `composition/error/user_events/tests.rs`, `output/error_report/tests.rs`, `dry_run_invocation_prerequisites::network_cell`. Each calls the real producer, `check_occurrence`, and rejects the fallback message.
- Orchestrator fixes after the workers: an `expression/*` slot refusal (unmigrated) kept its host sentence (`admission_detail_reason`); a list template's expression failure keeps its cause's `reason` (it printed `template_expression`); the `parameters/unknown` example now uses a realistic `property` (`/titel`).

### Wave 8: broad regression checkpoint

- Darkmatter `just test --no-fail-fast`, round 1: 19,869 run, 30 failed. Grouped by cause:
    - real losses: the JSON parser's duplicate-key text (`schema/malformed`), the key an unsafe frontmatter edit could not place (`frontmatter/malformed`), the function-type cause (`schema/malformed`), literal-glob hints (`schema/missing-file`, `parameters/missing-file`), the network remedy (`schema/not-approved/rejected`), the missing `$state` key name (`list/invalid-value`), the section-shape remedy (`prologue: []`), the setter's parent name, and the column in a placed excerpt's location link;
    - a DMLS validator-cache eviction (`validation_timing_log`): ~150 closed template schemas evicted the document's validator from the shared 64-entry cache. Fixed by `SimplifiedSchema::with_private_validator_cache()` for template schemas;
    - wording-only assertions and snapshots (`findings::reported_codes`, `compose_lifecycle_approval`, `compose_shell*`, `policy_verbs`, `property_paths`, the excerpt gutter in `schema_recursive`), and the stale gallery.
    All fixed by two parallel fix agents plus the orchestrator. Losses were restored as typed facts (see decisions). Relaxations of position assertions made during migration were reverted once the column returned.
- Claudine `just test --no-fail-fast`, round 1: 16,752 run, 92 failed, all `claudine-cli` L1. Real losses: the YAML parser text in `claudine doctor`'s `config/malformed`, the looping document for `CLAUDINE_MAX_ITERATIONS`, the failure class of the `InvalidReference` parameters producer, plus the shared list/expression regression above. Everything else was wording (removed keys, shell-value refusals, provider-tail rejection, frozen graph, autocomplete, grammar matrix) or regenerated artifacts (`dispatch-inventory.json`, one insta snapshot). The entry-point parity harness now reads `detail.failure`.
- Final Linux gates (no other agent running):
    - `darkmatter` `just test --no-fail-fast`: 19,874 run, 19,874 passed, 10 skipped; none at or above 5 s.
    - `claudine` `just test --no-fail-fast`: 16,754 run, 16,754 passed, 16 skipped; none slow.
    - `simplified-schema` `just test --no-fail-fast`: 2,804 + 2,327 run, all passed.
    - `just lint` is clean in `darkmatter`, `claudine` and `simplified-schema`; `just check-tier-coverage darkmatter` shows 0 stranded.
    - Doc edits made after the gates were checked by the tests that read docs: 72 Darkmatter tests (`docs_style_examples`, `current_root_*`, `trigger_spelling_guard`, `render_tree_roundtrip`, `schema_triggers`) and 146 Claudine tests (`loop_startup_source`, `research_sequence_artifacts`, `dispatch_inventory`).
- Artifacts: `just shipped-schemas` from the root (twice: after migration and after the fix round; only `claudine/lib/generated/globals.lifecycle.json` changed), and `just user-event-catalog --write` (156 templates, 170 active classifications; gallery regenerated).
- Docs and skills were updated by two documentation passes; the caller skills were republished (`just publish-skills` in `darkmatter/` and `claudine/`). The stale terminal examples in `darkmatter/docs/errors/file-reference-failures.md` were replaced with real `md` output.
- Slow test (Linux): `darkmatter-lsp::l1 current_member_diagnostics::sequence_task_guard_known`. Phase 1 baseline: 4.58 s in the package run. Now: 4.77–4.79 s in the package runs, 5.06 s in one package run, and 5.08 s alone. Attempt 1 split the `keys(...)` call check into its own test; one LSP session costs ~4.5 s by itself, so the split gained nothing and was reverted. Attempt 2 compared against the baseline: the cost is DMLS session startup and first analysis, not this phase's templates. Pre-existing and borderline; reported, not fixed.
- Requirement-to-test mapping: each migrated template is covered by catalog verification (`user_event_catalog::`, `user_event_templates::`, examples render without fallback), by real-producer proofs (`check_occurrence` plus no fallback) per producer index entry, and by existing CLI/DMLS assertions updated to the template wording. Restored facts each have a named proof (`user_event_schema_producers::{a_refused_hash_edit_names_the_key_it_could_not_place, a_json_schema_that_does_not_parse_quotes_the_json_parser, a_function_type_in_a_value_position_names_its_cause, a_schema_reference_that_looks_like_a_glob_says_it_is_read_literally}`, Claudine `a_yaml_syntax_problem_quotes_the_parser`, `parameter_facts_proofs::an_unresolvable_prompt_argument_sends_its_resolver_class`). The Input Robustness Matrix does not apply: no new configuration reader was added. The YAML `detail-usage`/`example.app` readers are unchanged since Phase 1.

### Cross-OS check

Applies because diagnostic and snapshot text containing paths changed, and the blast radius spans more than three packages. Run with `just cross-check <pkg> --os <os>`, Windows first, then WSL (one machine). macOS (bolt) cannot run `just`, so it was not checked.

| Package | Windows (build-win) | WSL2 (build-wsl) |
| --- | --- | --- |
| simplified-schema | 2,803 passed | 2,804 passed |
| darkmatter | 14,155 passed | 14,220 passed |
| darkmatter-cli | 3,160 passed | 3,179 passed |
| darkmatter-lsp | 2,449 passed | 2,452 passed |
| claudine | 7,860 passed | 7,959 passed |
| claudine-cli | 7,318 passed | 8,474 passed (second run) |

- The first WSL `claudine-cli` run failed to compile with "No space left on device" on the rig (8.5 GiB free); no tests ran. `just sweep build-wsl` reclaimed 42.4 GiB of incremental caches and the rerun passed. This was an environment problem, not a test failure, so `os-failing` is not set.

## Phase 3

- Started 2026-12-06. Scope: 59 templates (16 expression-side, 43 document-side). The working tree still holds Phase 2's uncommitted remainder, so `git status` is not this phase's change set alone; this phase's files are tracked by the workers' reports.
- Split across three parallel workers by family, with one owner per function region of the shared `document_events.rs`: expressions (`expression`, `interpolate`, `condition`, `collection`: 16), references (`transclude`, `link`, `image`: 21), documents (`data`, `directive`, `code-block`, `heading`, `style`, `body`: 22). Each worker added its producer index entries below its own marker in `producer_contracts.rs` and removed its own prefixes from `LEGACY_DETAIL_USAGE`.
- Migration workers (parallel, about 2 h): all 59 templates are strict, out of `LEGACY_DETAIL_USAGE`, and have producer index entries proven by real-producer tests: `darkmatter::l1 user_event_{expression,reference,document}_producers` (16 + 9 + 11 tests), DMLS `document_user_events`/`registered_error_codes`/`user_event_templates`, Claudine `expression_facts_proofs` and `document_facts`, and CLI unit tests for style input, inline rules, and the empty body. Ledger rows are in `implementation.md` (three Phase 3 sections plus the fix round).
- Phase 2 carry-overs done: `document_schema.rs::admission_detail_reason` and the list `TemplateExpression` branch now send tokens.
- Artifacts: `just user-event-catalog --write` (156 templates, 170 active classifications, gallery regenerated) and root `just shipped-schemas` (only `claudine/lib/generated/globals.lifecycle.json` changed). `just user-event-catalog --check` and `just shipped-schemas --check` pass.

### Gates and fix rounds

- First full Darkmatter run: 68 failures, each a test owned by another worker's family (old prose, notes, or detail fields). First Claudine run: cut off at test 12,602/16,760 by a 10-minute foreground wait, with about 60 failures of the same kind. Three fix workers split them by test file. Real fixes they found:
    - ICMP refusal fell back to the literal "could not be prepared" message (prose reason, undeclared fields).
    - Lifecycle `when` call warnings had lost the function name and arguments.
    - A selected task's `when` named an effective path the author never wrote.
    - `transclude/invalid-option` had lost the section key and binary-file remedy.
    - A malformed CSS import fell back to the literal message.
    - The entry-point parity runner read the failure class from a display row that no longer exists.
    - An invalid `style.markdown` rule no longer named the rule.
    - Inline-prompt collection and toc failures no longer named the prompt file.
- Second Claudine run: 13 failures (nested-span wording in `wrap_compose_validation`, the supplier field in `task_input_precedence`, the cycle chain, an `ast_parse` reason). A fourth worker fixed them. It added `literal` to `expression/not-allowed`, because acceptance tests require the quoted string to be named, and a location fallback for `LifecycleNestedSpanInLiteral`.
- I added the missing real-producer proof of `binary`/`construct` (`user_event_reference_producers::composition_reference_failures_send_a_token_and_their_operands`) and fixed "1 arguments" plurals in three argument templates.
- Final Linux gates, all on the final source:
    - `darkmatter`: `just test --no-fail-fast` 19,920 passed; `just lint` clean.
    - `claudine`: 16,760 passed; lint clean.
    - `renderable`: 733 passed; lint clean.
- Bracket 3 was run, not skipped. The seam changed: diagnostic text and detail shapes that Claudine reads, and a public field on `renderable::LinkTitleNotice::Malformed`. Only Darkmatter matches on that variant.

### Slow tests (Linux)

- `darkmatter-lsp::l1 current_member_diagnostics::{sequence_task_guard_known, default_darkmatter_has_no_pid_member_and_placeholders_stay_clean}` reached 5.44 s and 5.07 s in the last package run, while the host load average was 11-15. Earlier package run: 4.63 s and 4.35 s. Alone: 4.36 s and 4.09 s. Their one cause is DMLS session startup, already investigated in Phase 2 (two attempts; the split gained nothing). This phase did not touch the module. Reported, not retried.

### Cross-OS check

Applies: diagnostic and snapshot text with paths changed, and the blast radius is more than three packages. Ran `just cross-check <pkg> --os <os>`, Windows then WSL (one machine). macOS (`bolt`) cannot run `just` from cross-check.

| Package | Windows (build-win) | WSL2 (build-wsl) |
| --- | --- | --- |
| renderable | 733 passed | 733 passed |
| darkmatter | 14,191 passed (after the fix below) | 14,256 passed |
| darkmatter-cli | 3,162 passed | 3,181 passed |
| darkmatter-lsp | 2,457 passed | 2,460 passed |
| claudine | 7,866 passed | 7,965 passed |
| claudine-cli | 7,318 passed | 8,474 passed |

- Windows failed `error_snapshots::markdown_error::shared_error_payloads_fit_the_result_size_budget`. `DataError::Malformed` gained `kind: Box<MalformedKind>` this phase; Windows paths are wider, so the error passed the 136-byte budget there. Fix: `location` is now `Box<DataSourceLocation>`; construction sites and readers were updated. The rerun passed 14,191 on Windows and 14,256 on WSL. The darkmatter-cli, darkmatter-lsp, and claudine-cli cross-OS runs predate this layout-only change; it passed the full Linux suite.
- The first batch printed no summary for `claudine` on either OS, because my log filter sorted and truncated the output. Both were rerun with full logs and passed (table above).
- Every slow-test line on Windows and WSL reported none at or above 5 s.

### Requirement-to-test mapping

- Each migrated template:
    - catalog verification (`user_event_catalog::`, `user_event_templates::`; examples render without the fallback);
    - a real-producer proof per producer index entry (`check_occurrence`, no fallback, native `Display` not quoted);
    - existing CLI, DMLS, and Claudine assertions updated to the template wording, with refusal-before-launch, exit status, location, ordering, and count assertions kept.
- The undefined-function `md`/`claudine` guidance difference: `user_event_expression_producers` and the `expression/unknown` gallery entries.
- The Input Robustness Matrix does not apply: no new configuration reader was added.
