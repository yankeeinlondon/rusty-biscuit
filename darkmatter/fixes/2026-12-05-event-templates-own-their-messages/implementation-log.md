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
message-to-agent: |-
    Phase 2 starts from a green tree (Darkmatter, Claudine, simplified-schema L1; Windows and WSL cross-checks). Carry forward:
    - Uncaptured source seams remain: inherited parent values, overlay suppliers (`Supplier::with_captured` exists, no producer proves `written_at`), tolerated transclusion warning causes, `captured_related`, and remaining body-site `DiagnosticExcerpt` callers. A family whose template adds `::code {{ err.related[N] }}` or relies on an overlay site needs its seam first.
    - Remove each migrated family's prefix from `LEGACY_DETAIL_USAGE` (`user_events/catalog.rs`) in the same change; `findings/sink.rs::blocking_reason` and `template/usage.rs` both read that set.
    - `LogEntry` filters empty plan paragraphs; DMLS does not publish `migration_findings` yet; hover under an `err.` path in a template has no dedicated test.
    - `just cross-check --os windows` and `--os wsl` share one machine: run them one after another. The macOS rig (`bolt`) cannot run `just` from cross-check until its bash login PATH is fixed.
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
