---
spec: "/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/features/2026-11-30-log-entries/spec.md"
plan: "darkmatter/features/2026-11-30-log-entries/plan.md"
implemented-by: "codex/gpt-6.1-sol"
started-phase: "1"
source_files_during_phase_1: []
docs_updated_during_phase_1:
  - darkmatter/features/2026-11-30-log-entries/plan.md
docs_created_during_phase_1:
  - darkmatter/features/2026-11-30-log-entries/implementation-log.md
skills_files_updated_during_phase_1: []
packages:
  - darkmatter
  - darkmatter-cli
  - claudine
  - claudine-cli
  - darkmatter-lsp
message-to-agent: |-
  Phase 3 implements user_events::{catalog,template,authoring}. EventOccurrence::new
  admits EventFacts with required action metadata; finished() shares one Arc<UserEvent>
  across clones, prepares the immediate cause first, and keeps original facts and
  producer severity on literal fallback. PreparedCatalog::finish supports explicit
  preparation with an optional independently finished UserEventCause.
  PreparedTemplate::parse is passive; render/render_value use the restricted full-AST
  checker, safe literal insertion into a parsed render tree, and shared shipped facts.
  The catalog has five templates and six active codes, including the weekly cap child
  using agent/plan-capped. Extend ACTIVE_CLASSIFICATIONS after each producer migration.
  Add templates under darkmatter/user-events and run just user-event-catalog --write
  before Cargo if the literal inventory is stale; --check verifies examples and schema.
  Write mode generates the classification partial before a rebuilt check loads it,
  so a stale active code cannot prevent regeneration.
  The real trigger uses an inline $extends and ./user-events/**/event.md. The plan's
  ../ matcher is wrong for existing trigger rules; the review decision explains why.
  DMLS keeps a transient DocumentOverlay.user_event_template identity even for missing
  or malformed frontmatter and suppresses reads/import jobs. Its template diagnostic
  adapter retains legacy dm.* codes with classification/path/failure in protocol data;
  switch that adapter with the public readers in Phase 8. No producer handles have
  been attached yet: Phase 4 should preserve existing diagnostic identity/equality,
  occurrence selection, DiagnosticEntry, and Claudine report_diagnostics APIs.
  Regenerate shipped artifacts with root just shipped-schemas after schema edits.
decisions-for-review:
  - |-
    Preserve Claudine's existing report_diagnostics module instead of renaming it
    to the plan's proposed findings.rs. The shared typed projection and all named
    renderer routes already exist there and have focused acceptance coverage.
    Renaming would make the file match the plan but add churn without changing
    the result. If the reviewer prefers the proposed name, rename the module and
    its imports; no behavior or record design needs redoing.
  - |-
    Use ./user-events/**/event.md for the template trigger, instead of the
    plan's ../user-events/**/event.md. The existing matcher reads local-root
    patterns from the folder containing schemas/, so the planned pattern
    points outside the package area and never selects its templates. Keeping
    the existing matcher gives this feature a working, ordinary trigger.
    Changing all trigger patterns to read from the trigger file's own folder
    would affect existing documents and require a separate migration. If the
    reviewer prefers that alternative, redo this trigger and the existing
    matcher contracts and documentation together.
source_files_during_phase_2:
  - claudine/cli/tests/l1/error_renderer_corpus.rs
  - claudine/lib/generated/shipped.json
  - darkmatter/cli/tests/l1/schema_validate_shipped_artifacts.rs
  - darkmatter/features/2026-11-30-one-error-renderer/corpus/13-inline-undeclared-property/doc.md
  - darkmatter/features/2026-11-30-one-error-renderer/corpus/gallery.py
  - darkmatter/lib/generated/shipped.json
  - darkmatter/lib/src/lib.rs
  - darkmatter/lib/src/markdown/schemas/embedded.rs
  - darkmatter/lib/src/user_events/classification.rs
  - darkmatter/lib/src/user_events/classification_table.rs
  - darkmatter/lib/src/user_events/mod.rs
  - darkmatter/lib/src/user_events/record.rs
  - darkmatter/lib/tests/l1/main.rs
  - darkmatter/lib/tests/l1/user_event_records.rs
  - darkmatter/schemas/partials/classification.yaml
  - darkmatter/schemas/partials/user-event.yaml
docs_updated_during_phase_2:
  - darkmatter/docs/use-skills/use-darkmatter/library.md
  - darkmatter/README.md
  - darkmatter/features/2026-11-30-log-entries/implementation-log.md
  - darkmatter/features/2026-11-30-log-entries/plan.md
  - darkmatter/features/2026-11-30-one-error-renderer/corpus/gallery.md
docs_created_during_phase_2:
  - darkmatter/docs/errors/user-events.md
skills_files_updated_during_phase_2:
  - darkmatter/docs/use-skills/use-darkmatter/library.md
  - .claude/skills/darkmatter/SKILL.md
source_files_during_phase_3:
  - claudine/lib/generated/shipped.json
  - darkmatter/cli/src/commands/schema/validate.rs
  - darkmatter/cli/tests/l1/schema_validate_shipped_artifacts.rs
  - darkmatter/dmls/src/diagnostics/frontmatter.rs
  - darkmatter/dmls/src/overlay/mod.rs
  - darkmatter/dmls/src/overlay/schema.rs
  - darkmatter/dmls/src/providers/dsl.rs
  - darkmatter/dmls/src/providers/frontmatter.rs
  - darkmatter/dmls/src/providers/mod.rs
  - darkmatter/dmls/tests/l1/main.rs
  - darkmatter/dmls/tests/l1/user_event_templates.rs
  - darkmatter/justfile
  - darkmatter/lib/build.rs
  - darkmatter/lib/examples/user_event_catalog.rs
  - darkmatter/lib/generated/shipped.json
  - darkmatter/lib/src/markdown/frontmatter.rs
  - darkmatter/lib/src/markdown/mod.rs
  - darkmatter/lib/src/markdown/schemas/embedded.rs
  - darkmatter/lib/src/markdown/schemas/mod.rs
  - darkmatter/lib/src/user_events/authoring.rs
  - darkmatter/lib/src/user_events/catalog.rs
  - darkmatter/lib/src/user_events/embedded_templates.rs
  - darkmatter/lib/src/user_events/inventory_check.rs
  - darkmatter/lib/src/user_events/mod.rs
  - darkmatter/lib/src/user_events/record.rs
  - darkmatter/lib/src/user_events/template/expressions.rs
  - darkmatter/lib/src/user_events/template/mod.rs
  - darkmatter/lib/src/user_events/template/schema.rs
  - darkmatter/lib/tests/l1/main.rs
  - darkmatter/lib/tests/l1/user_event_authoring.rs
  - darkmatter/lib/tests/l1/user_event_catalog.rs
  - darkmatter/lib/tests/l1/user_event_templates.rs
  - darkmatter/lib/tools/user_event_inventory.py
  - darkmatter/schemas/partials/user-event-template.yaml
  - darkmatter/schemas/user-event-template.trigger.yaml
  - darkmatter/user-events/agent/plan-capped/event.md
  - darkmatter/user-events/condition/undefined-untyped/event.md
  - darkmatter/user-events/internal/bug/event.md
  - darkmatter/user-events/interpolate/not-allowed/event.md
  - darkmatter/user-events/interpolate/undefined-untyped/event.md
  - darkmatter/lib/src/markdown/compose/tests/lookup_parity.rs
  - darkmatter/lib/tests/l1/shipped_schema_corpus.rs
  - darkmatter/dmls/tests/l1/type_scope_ownership_guard.rs
docs_updated_during_phase_3:
  - darkmatter/README.md
  - darkmatter/docs/errors/user-events.md
  - darkmatter/features/2026-11-30-log-entries/plan.md
  - darkmatter/features/2026-11-30-log-entries/implementation-log.md
  - darkmatter/docs/use-skills/use-darkmatter/library.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
  - .claude/skills/darkmatter/SKILL.md
  - darkmatter/docs/use-skills/use-darkmatter/library.md
  - .claude/skills/darkmatter/testing.md
---

# Implementation Log for 2026-11-30-log-entries (8 phases)

## Phase 1

### Starting state and scope

The requested baseline already exists in this checkout from 2026-11-30-one-error-renderer, including its follow-up fixes. The plan's statement that the three renderers still use different layouts is stale. This phase verifies that implementation, repairs any uncovered defects, and records completion here without duplicating or renaming working code. Existing uncommitted changes in the renderer work, its reviews, and unrelated deleted files are preserved. Only Phase 1 tasks will be checked; Phases 2–8 remain pending in this plan.

### Requirement-to-test map (before implementation changes)

- Rectangle marker, original header, plain/color profiles, marker/bar equality, inherited layout, literal structured body: existing `components::status_block::tests` in biscuit-terminal. F1/L1 at the public terminal component boundary.
- Authored line capture and placement/merge invariants: existing `diagnostic_excerpts` in Darkmatter's declared L1 binary. Covers body/frontmatter expressions, malformed YAML including Unicode columns, CRLF/BOM, schema failure, supplied values, inserted references, line-only warnings, equality/serialization neutrality, and location changes. F1/L1 through public composition/reference APIs and the finding sink.
- Shared frame, literal messages and controls, source links, evidence order, narrow widths, tabs, wide characters, file-only/stale positions: existing `diagnostic_entry` and `findings::presentation::entry::tests`. F1/L1 through DiagnosticEntry/TerminalRenderable. Terminal strings and render-tree styles are the boundary; no terminal interaction or browser behavior is changed.
- Normal CLI delivery: existing `error_renderer_corpus::md_compose_01_*` through `md_compose_09_*` use the original corpus inputs and fixed-width snapshots; paired JSON tests compare record values, order, streams, and exit status. Existing `output_envelope`, `reference_report`, composition inclusion, combined check, and lifecycle tests prove the other routes. F2/L1 at the real shipped md binary boundary, hermetic temporary workspaces. Exact focused commands and outcomes will be recorded below.
- No parser, schema, configuration loader, persisted value, or template behavior is added by this baseline verification. The input robustness matrix and persistence round trips do not apply. Existing loader error fixtures still run as delivery controls.

### Progress

- Read the darkmatter, biscuit-terminal, rust-testing, just, and sniff skills. Verified the consolidated L1 targets declare diagnostic_entry, diagnostic_excerpts, and error_renderer_corpus, and that the local L1 recipe enables the CLI fixture feature. The lint recipe runs Clippy and the Zed compile check; it does not run cargo fmt.

- Wave 1 rectangle marker verified: `cd biscuit-terminal && just test` passed 4,030 tests, 53 existing tier exclusions and two existing ignores, no tests at or above 5 seconds (3.134 seconds execution; 5 seconds including build). Existing StatusBlock tests exercise the opt-in path and original default header. Marked the rectangle task complete immediately. Output: `/tmp/log-entries-phase1-terminal-test.log`.

- Wave 1 excerpts and Wave 2 frame verified: `cd darkmatter && just test-slice 'test(/^diagnostic_excerpts::/) | test(/^diagnostic_entry::/) | test(/^findings::presentation::entry::tests::/)'` passed 30/30, longest 0.036 seconds. Marked both tasks complete. Existing implementation uses `presentation/entry.rs` and `with_rectangle_marker()` rather than the plan's proposed filenames/spelling; these are working public APIs already documented by the preceding feature. No rename is needed. Output: `/tmp/log-entries-phase1-excerpts.log`.

- Wave 3 delivery verified: 103/103 focused tests passed, longest 1.084 seconds. This includes all first-nine corpus human snapshots and paired JSON checks, top-level input failures, render errors and warnings, standalone reference commands, combined checks, supplied-value attribution, and the early failure/failed/finalize ordering control. Marked Darkmatter delivery complete. Output: `/tmp/log-entries-phase1-delivery.log`.
- Exact delivery command: `cd darkmatter && just test-slice 'test(/^error_renderer_corpus::/) | test(/^reference_report::/) | test(/^compose_inclusion_failure_findings::/) | test(=compose_combined_report::notes_md_reports_the_missing_file_and_the_empty_body_together) | test(=compose_combined_report::a_broken_inclusion_and_a_failing_expression_report_the_unchecked_body) | test(=compose_combined_report::the_lifecycle_route_reports_the_combined_findings_after_initialize) | test(=compose_lifecycle_refusals::a_document_failure_is_one_entry_before_the_failed_and_finalize_output) | test(=output_envelope::a_document_error_from_render_is_one_entry_at_its_line) | test(=output_envelope::a_style_warning_goes_to_stderr_in_a_formatted_output) | test(=output_envelope::conforms_render_denied_warning) | test(=output_envelope::conforms_render_legacy_title_warning) | test(=output_envelope::the_plain_recipe_keeps_its_bytes)'`.
- No new targeted tests or source changes were necessary: the existing coverage proves every Phase 1 requirement. Plan/log source and package inventories therefore remain empty and do not claim ownership of earlier uncommitted source edits. Current docs and the darkmatter skill already describe the implementation; no skill update or publication is necessary.

### Phase-wide verification

- `cd darkmatter && just test`: 19,366 passed, 10 existing skips, no test at or above 5 seconds; execution 95.310 seconds, 1 minute 38 seconds including build. Output: `/tmp/log-entries-phase1-darkmatter-test.log`.
- `cd darkmatter && just lint`: passed Clippy for darkmatter, darkmatter-cli, darkmatter-lsp, and zed-dmls-cli, plus the Zed wasm32-wasip2 check. No formatter was run. Output: `/tmp/log-entries-phase1-darkmatter-lint.log`.
- The required scope command `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py` failed with `xargs: unmatched double quote` on a pre-existing filename. Its partial output selected packages, so it could not justify skipping gates. A NUL-safe porcelain inventory passed the same paths directly to the same calculator and succeeded: `packages: [claudine-cli, darkmatter, darkmatter-cli, test-toolkit]`, `change_class: package`. These include the earlier uncommitted work, not additional source edits by this phase. Both required Darkmatter gates and the plan's biscuit-terminal test gate ran; none was skipped.
- Downstream scope: no source symbols changed in this phase. As an additional baseline compatibility check, verify the existing Claudine report mapping and CLI corpus rather than running every downstream package. Sniff's package dependency inventory identifies Claudine as the shared finding/excerpt consumer. Darkmatter's own CLI/DMLS consumers were included in its full-area gate.
- No cross-OS run is necessary for a phase changing only these two Markdown records. Existing portable-path, CRLF, BOM, Unicode, and supplied-source tests passed on Linux. No interactive terminal/browser window or external provider was launched for this verification.

- `just check-tier-coverage darkmatter biscuit-terminal` from the repository root passed: zero stranded tests. Output: `/tmp/log-entries-phase1-tier-coverage.log`.
- `cd claudine && just test-slice 'test(/^composition::report_diagnostics::tests::/) | test(/^error_renderer_corpus::/)'`: 37/37 passed, longest 2.366 seconds. This checks the shared report projection, retained evidence, real/dry-run corpus parity, and all twelve original corpus mistakes through the packaged fake provider. No external provider was used. Output: `/tmp/log-entries-phase1-claudine-consumers.log`.
- `git diff --check` passed for the entire current working diff. No source files were created or changed by this phase. No failing, timed-out, or slow test occurred in any executed check. No test was added, renamed, ignored, or moved to another tier.

### Existing skipped coverage

Darkmatter's ten existing ignored tests are listed below. Biscuit-terminal's 55 skips consist of two existing ignores and 53 tests excluded by the ordinary L1 tier filter. None is claimed as executed evidence. Narrow slices also leave unrelated tests unselected by their explicit filters. Full L2/browser gates are outside this phase's deterministic L1 checkpoint; no real-terminal capture or browser observation is claimed.

- `darkmatter/dmls/src/diagnostics/frontmatter.rs::a_malformed_alias_target_is_parsed_once_and_reported_by_the_rejecting_alias`
- `darkmatter/dmls/tests/l1/lsp_session.rs::a_dash_separated_key_behind_an_unprovable_alias_offers_no_fix`
- `darkmatter/dmls/tests/l1/lsp_session.rs::aliases_are_analyzed_in_the_definition_the_yaml_parser_resolved`
- `darkmatter/dmls/tests/l1/lsp_session.rs::an_aliased_dash_separated_key_fix_avoids_the_defining_scalars_quote`
- `darkmatter/dmls/tests/l1/lsp_session.rs::tagged_anchored_and_aliased_expression_values_are_diagnosed_once_where_authored`
- `darkmatter/dmls/tests/l1/lsp_session.rs::undeclared_properties_in_block_and_multi_line_expression_values_warn_at_their_own_ranges`
- `darkmatter/lib/src/layout/page/tests.rs::f35_6_rhythm_raw_samples`
- `darkmatter/lib/src/markdown/compose/shell_expansion/alias.rs::resolve_alias_ll`
- `darkmatter/lib/src/markdown/render_tree/build_context.rs::f35_7_link_policy_raw_samples`
- `darkmatter/lib/src/markdown/render_tree/code_renderer.rs::f23_code_surface_raw_samples`

<details>
<summary>Biscuit-terminal skip inventory</summary>

- `biscuit-terminal::components::prose::parity::browser_background_color_span` — existing browser tier exclusion.
- `biscuit-terminal::components::prose::parity::browser_bold_is_semantic_strong` — existing browser tier exclusion.
- `biscuit-terminal::components::prose::parity::browser_code_block_body_is_escaped` — existing browser tier exclusion.
- `biscuit-terminal::components::prose::parity::browser_code_span_is_code_element` — existing browser tier exclusion.
- `biscuit-terminal::components::prose::parity::browser_foreground_color_span` — existing browser tier exclusion.
- `biscuit-terminal::components::prose::parity::browser_href_is_attribute_escaped` — existing browser tier exclusion.
- `biscuit-terminal::components::prose::parity::browser_inverse_uses_invert_filter` — existing browser tier exclusion.
- `biscuit-terminal::components::prose::parity::browser_paragraphs_and_code_blocks_are_siblings` — existing browser tier exclusion.
- `biscuit-terminal::components::prose::parity::browser_user_text_is_html_escaped` — existing browser tier exclusion.
- `biscuit-terminal::discovery::fonts::window_size::tests::test_window_size_pixels_does_not_panic` — existing ignore.
- `biscuit-terminal::render_tree::browser_adapter::tests::invalid_tree_render_html_returns_error` — existing browser tier exclusion.
- `biscuit-terminal::render_tree::browser_adapter::tests::invalid_tree_yields_fallback_fragment` — existing browser tier exclusion.
- `biscuit-terminal::render_tree::browser_adapter::tests::lossy_strictness_suppresses_diagnostics` — existing browser tier exclusion.
- `biscuit-terminal::render_tree::browser_adapter::tests::render_html_page_produces_full_page` — existing browser tier exclusion.
- `biscuit-terminal::render_tree::browser_adapter::tests::render_html_returns_result_with_diagnostics` — existing browser tier exclusion.
- `biscuit-terminal::render_tree::browser_adapter::tests::renders_valid_component_to_html` — existing browser tier exclusion.
- `biscuit-terminal::render_tree::browser_adapter::tests::strict_is_clamped_to_warn` — existing browser tier exclusion.
- `biscuit-terminal::render_tree::browser_adapter::tests::unsupported_content_degrades_with_warn_diagnostics` — existing browser tier exclusion.
- `biscuit-terminal::render_tree::browser_adapter::tests::with_strictness_constructor_works` — existing browser tier exclusion.
- `biscuit-terminal::l1::layout_matrix::layout_matrix_snapshots` — existing ignore.
- `biscuit-terminal::l1::progress_parity::browser_escapes_label_text` — existing browser tier exclusion.
- `biscuit-terminal::l1::progress_parity::browser_renderable_emits_semantic_progress` — existing browser tier exclusion.
- `biscuit-terminal::l1::progress_parity::browser_renders_at_zero_and_full` — existing browser tier exclusion.
- `biscuit-terminal::l1::progress_parity::browser_renders_semantic_progress_bar` — existing browser tier exclusion.
- `biscuit-terminal::l1::section_parity::browser_emits_section_element_with_heading_tag` — existing browser tier exclusion.
- `biscuit-terminal::l1::section_parity::browser_empty_section_omits_body_paragraph` — existing browser tier exclusion.
- `biscuit-terminal::l1::section_parity::browser_heading_tag_tracks_level` — existing browser tier exclusion.
- `biscuit-terminal::l1::status_block_parity::browser_preserves_hint_class_and_italic_inside_body_block_quote` — existing browser tier exclusion.
- `biscuit-terminal::l1::text_block_parity::browser_bg_color_lowers_to_css_background_color` — existing browser tier exclusion.
- `biscuit-terminal::l1::text_block_parity::browser_blink_lowers_to_text_decoration_blink` — existing browser tier exclusion.
- `biscuit-terminal::l1::text_block_parity::browser_bold_preserves_bold_semantics` — existing browser tier exclusion.
- `biscuit-terminal::l1::text_block_parity::browser_curly_underline_uses_wavy_decoration_style` — existing browser tier exclusion.
- `biscuit-terminal::l1::text_block_parity::browser_dim_lowers_to_opacity` — existing browser tier exclusion.
- `biscuit-terminal::l1::text_block_parity::browser_emits_paragraph_for_plain_text` — existing browser tier exclusion.
- `biscuit-terminal::l1::text_block_parity::browser_empty_text_block_emits_empty_paragraph` — existing browser tier exclusion.
- `biscuit-terminal::l1::text_block_parity::browser_escapes_html_sensitive_content` — existing browser tier exclusion.
- `biscuit-terminal::l1::text_block_parity::browser_fg_color_lowers_to_css_color` — existing browser tier exclusion.
- `biscuit-terminal::l1::text_block_parity::browser_italic_preserves_italic_semantics` — existing browser tier exclusion.
- `biscuit-terminal::l1::text_block_parity::browser_no_style_emits_plain_paragraph` — existing browser tier exclusion.
- `biscuit-terminal::l1::text_block_parity::browser_strikethrough_preserves_strike_semantics` — existing browser tier exclusion.
- `biscuit-terminal::l1::text_block_parity::browser_style_plus_layout_share_one_style_attribute` — existing browser tier exclusion.
- `biscuit-terminal::l1::text_block_parity::browser_underline_lowers_to_text_decoration` — existing browser tier exclusion.
- `biscuit-terminal::l1::todo_parity::browser_cancelled_wraps_description_in_strike_element` — existing browser tier exclusion.
- `biscuit-terminal::l1::todo_parity::browser_completed_checkbox_is_checked` — existing browser tier exclusion.
- `biscuit-terminal::l1::todo_parity::browser_emits_disabled_checkbox_for_every_state` — existing browser tier exclusion.
- `biscuit-terminal::l1::todo_parity::browser_emits_ul_with_one_li_per_todo` — existing browser tier exclusion.
- `biscuit-terminal::l1::todo_parity::browser_escapes_html_in_description` — existing browser tier exclusion.
- `biscuit-terminal::l1::todo_parity::browser_li_carries_state_class` — existing browser tier exclusion.
- `biscuit-terminal::l1::todo_parity::browser_non_completed_checkbox_is_not_checked` — existing browser tier exclusion.
- `biscuit-terminal::l1::two_column_parity::browser_render_keeps_both_columns_in_flex_container` — existing browser tier exclusion.
- `biscuit-terminal::l1::two_column_parity::browser_renderable_emits_columns_flex_container` — existing browser tier exclusion.
- `biscuit-terminal::l1::two_column_parity::browser_renderable_lowers_custom_gap_to_ch_css` — existing browser tier exclusion.
- `biscuit-terminal::l1::two_column_parity::browser_renderable_lowers_fixed_left_width_to_ch_css` — existing browser tier exclusion.
- `biscuit-terminal::l1::two_column_parity::browser_renderable_lowers_percent_left_width_to_percent_css` — existing browser tier exclusion.
- `biscuit-terminal::l1::two_column_parity::browser_unsupported_image_column_under_warn_does_not_panic` — existing browser tier exclusion.

</details>

### Completion and handoff

Phase 1 is implementation complete and ready for review: all four Phase 1 GFM tasks are checked; later phases remain unchecked. The existing implementation already satisfies this phase, so only the plan and this log were written. The spec remains its original design snapshot. There were no new design decisions requiring review and no new architecture or workflow changes requiring a skill edit. The handoff frontmatter explains the existing implementation names and warns Phase 2 to inspect the already-present Claudine baseline before adding code.

Closing verification after saving the metadata repeated the required affected-scope command (the same known filename failure) and its NUL-safe equivalent (the same package set and `change_class: package`). The exact `diagnostic_entry::an_entry_frames_the_record_with_its_location_excerpt_and_hint` slice passed. The initial `just slow-tests fresh` reported the closing log edit as newer than the full-area run; this is report staleness, not a slow or failing test. Inspection confirmed `test-slice` intentionally sets `BISCUIT_SLOW_TESTS=off`.

The final timing refresh therefore uses `cd darkmatter && BISCUIT_TEST_NARROW='test(=diagnostic_entry::an_entry_frames_the_record_with_its_location_excerpt_and_hint)' just test`, followed by root `just slow-tests fresh`. This keeps the canonical build and records the exact test against the final documentation state; it does not replace the full-area evidence above. No implementation changed after those gates. Closing output files: `/tmp/log-entries-phase1-closing-test.log`, `/tmp/log-entries-phase1-closing-recorded-test.log`, and `/tmp/log-entries-phase1-slow-fresh.log`. No files were staged or committed, and cargo fmt was never run.

## Phase 2

### Scope and requirement-to-test map

The checkout started clean. Preserve the existing `DiagnosticEntry` and
`StatusBlock::with_rectangle_marker()` APIs. The live report and lifecycle
contract remains unchanged until Phase 8.

Before implementation, the behavior map is:

- Claudine shared typed projection: existing `error_renderer_corpus`,
  `effective_diagnostic_render`, `live_recovered_warnings`, and
  `lifecycle_wrapper_identity` acceptance modules prove report order,
  once-only preflight output, successful provider launch, inline-compose,
  source attribution, and unchanged lifecycle selectors (F2/L1, shipped CLI
  with an isolated fake provider). Add focused projector tests for any gaps.
- Classification: dedicated public API tests cover every draft leaf, all
  eight raisable parents, grouping-only prefixes, whole-segment matching,
  nine list additions, invalid spellings, derived fields, and exact compiled
  schema parity (F1/L1; F2/L1 when the shipped schema resolver consumes it).
- Event records: dedicated public serialization tests cover typed detail,
  optional omissions, severity override/fallback, UTC fractional times,
  one-level causes, all trail nouns and zero-based labels. Shipped-schema
  validation observes the same record as a consumer (F2/L1).
- Gallery: run all twelve frozen corpus inputs through real and dry routes,
  JSON probes, and inline-compose with an isolated fake provider. Existing
  acceptance tests assert verdicts and dispatch; the generator records exact
  statuses and plain 80-column output with normalized temporary paths.

No configuration loader is introduced by the record/registry work; the input
robustness matrix does not apply to these serializers or renderers. Existing
schema admission is exercised through its public shipped-artifact consumer.

### Claudine projection checkpoint

Wave 4's projection is already implemented in
`composition::report_diagnostics::{failure,warning}`, with all named callers
using the common renderer. Preserve those public APIs instead of introducing
an equivalent `findings.rs`. Caller attribution, filters, preflight/footer
choices, collected `CheckFailed` reports, and typed lifecycle selection remain
at their existing boundaries.

The canonical Claudine slice
`just test-slice 'test(/^composition::report_diagnostics::tests::/) | test(/^output::error_walker::tests::/) | test(/^effective_diagnostic_render::/)'`
passed 47/47 tests, with no slow tests (maximum 1.454 seconds). These prove
shared typed causes, multi-problem order, supplied/authored sources,
native/quoted values, once-only entries, and failure/finalize ordering.
Marked the projection task complete immediately after this checkpoint.

### Registry and record implementation

The single declarative registry contains 30 types, 178 raisable codes, and
216 prefixes: the draft's 161 leaves plus eight raisable parents and nine
list leaves. All eight optional-kind parent enums are represented directly.
`Classification::as_schema()` generates three lexically ordered enum types;
the literal shipped partial matches it byte for byte. The four tests under
`user_events::classification::tests` passed (0.014–0.020 seconds), covering
the independent draft and stand-in inventories, exact parse/serde rejection,
all prefix/code combinations, list additions, and schema admission.

`EventFacts` captures typed serialized detail and producer severity/time.
Finished records derive their segments, resolve override/default/fallback
severity, omit unavailable optional fields, require paired action metadata,
and serialize one-level causes. Evidence retains the five trail nouns,
property paths, original numeric iteration indexes or mapping keys, and
one-based positions. Retry timestamps use the later valid reset or delay;
invalid/negative/overflowing inputs are omitted. No dependency was added.
The record module introduces no file/config deserializer. Its intentional
`.ok()` discards an unusable absolute reset only, as specified and tested.

The separate Claudine document-check/preflight slice passed 25/25 tests,
with a maximum of 2.691 seconds and no slow tests. Command:
`just test-slice 'test(/^commands::document_check::tests::/) | test(/^sequence_preflight_baselines::/)'`.

Added `error_renderer_corpus::inline_warning_keeps_the_entry_launch_and_preview_contract`
for the original `nmae` warning written in an inline prompt. Added
`schema_validate_shipped_artifacts::classified_event_records_validate_through_the_shipped_partial`
for the actual shipped named-type imports, valid records, scalar detail
rejection, grouping-only code rejection, repeated passive validation, and
located human output. These are F2/L1 shipped CLI tests. Their verification
results follow below.

### Registry and record checkpoint

`just shipped-schemas` from the repository root succeeded, updating only
`darkmatter/lib/generated/shipped.json` and `claudine/lib/generated/shipped.json`.
`cd darkmatter && just test-slice 'test(/^user_event_records::/)'` passed 9/9
with no slow tests (maximum 0.095 seconds). Marked the registry-and-record
task complete immediately. The exact added tests are:

- `typed_facts_derive_segments_and_omit_unavailable_fields`
- `template_severity_override_and_fallback_keep_observed_time`
- `actionable_facts_require_metadata_as_a_pair`
- `detail_is_an_object_and_title_is_plain_single_line_text`
- `immediate_cause_uses_own_classification_and_cannot_publish_a_nested_cause`
- `evidence_preserves_host_nouns_property_and_original_iteration_position`
- `retry_uses_later_usable_bound_and_rejects_negative_or_overflowing_delay`
- `observation_and_retry_times_share_utc_precision_normalization`
- `shipped_fact_and_finished_schemas_accept_public_records_and_reject_wrong_shape`

The new inline-compose acceptance test passed in 3.165 seconds. The gallery
completed all 13 cases, then its path scrubber was extended for nested quote
bars and ordinary wrapped footer lines. Direct normalization checks cover
unwrapped paths, quote-gutter wraps, and plain continuation wraps.

### Full verification and scope

The required scope command was run from the repository root after metadata
was saved:
`git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py`.
It reported `change_class: package` and packages `claudine`, `claudine-cli`,
`darkmatter`, `darkmatter-cli`, and `test-toolkit`; gates were not skipped.
The new CLI schema test initially failed because its assertion expected
`event.detail`; the existing human formatter prints `event/detail`. Corrected
that assertion and reran only that exact test: passed in 0.229 seconds.

The refreshed gallery has all 12 original cases plus the inline warning,
57 routes, exact statuses, valid data probes, and no temporary paths. Its
normalizer now handles Prose-escaped and JSON-escaped path spellings too.
The apparent `color` flags on successful real routes are existing routine
provider output; acceptance tests separately verify the diagnostic entries
are plain.

`cd darkmatter && just test` completed: 19,380 passed, 10 skipped by the
canonical tier/feature contract, no failures. One existing DMLS test,
`current_member_diagnostics::sequence_task_guard`, took 5.131 seconds;
post-run load was 29.89 / 12.09 / 8.07 on the 16-core host. Since this is below
the loaded-host 10-second limit, its mandatory isolated remeasurement follows.
The full suite has not been rerun speculatively.

The isolated remeasurement command
`just test-slice 'test(=current_member_diagnostics::sequence_task_guard)'`
passed in 3.943 seconds, clearing the 5.131-second loaded-run observation
under the documented allowance. No timing waiver or test exclusion was added.

Pre-existing Darkmatter skips (none added by this phase): three opt-in
measurement harnesses (`f23_code_surface_raw_samples`,
`f35_7_link_policy_raw_samples`, `f35_6_rhythm_raw_samples`), login-shell
`resolve_alias_ll`, and six outstanding alias-projection tests:
`a_malformed_alias_target_is_parsed_once_and_reported_by_the_rejecting_alias`,
`undeclared_properties_in_block_and_multi_line_expression_values_warn_at_their_own_ranges`,
`tagged_anchored_and_aliased_expression_values_are_diagnosed_once_where_authored`,
`an_aliased_dash_separated_key_fix_avoids_the_defining_scalars_quote`,
`a_dash_separated_key_behind_an_unprovable_alias_offers_no_fix`, and
`aliases_are_analyzed_in_the_definition_the_yaml_parser_resolved`.

Darkmatter's required `just lint` passed for library, CLI, DMLS, and Zed CLI,
including the Zed `wasm32-wasip2` compile check. No formatter was invoked.
All added tests are unprefixed L1 tests in existing declared targets; the
record module is explicitly declared by `lib/tests/l1/main.rs` and its CLI
schema proof is in the already-declared shipped-artifact module.

### Gallery checkpoint and Claudine gate

`cd claudine && just test` passed all 16,599 tests (16 pre-existing ignores),
with zero tests at or above five seconds, in 13 minutes 44 seconds including
build. The new inline warning passed in 2.437 seconds within the full suite;
the shipped-schema CLI test passed in 0.278 seconds within Darkmatter's full
suite. All twelve original corpus cases, the inline warning, preflight
once-only output, launch behavior, and unchanged legacy lifecycle fields are
covered. Marked the baseline-gallery task complete immediately after this
checkpoint. The generated slice-0 `corpus/gallery.md` is the Phase 5 comparison
baseline; it records 13 cases and 57 actual invocations.

Claudine's 16 existing ignored performance/measurement tests are:
- `x2_spike_alternative_walks` (claudine/cli/src/completion/schema_completion/tests/x2_spike.rs)
- `perf_compose_empty_partial_meets_target` (claudine/cli/tests/l1/completion_perf.rs)
- `perf_compose_long_prefix_meets_target` (claudine/cli/tests/l1/completion_perf.rs)
- `perf_inline_compose_empty_partial_meets_target` (claudine/cli/tests/l1/completion_perf.rs)
- `perf_enter_compose_partial_meets_target` (claudine/cli/tests/l1/completion_perf.rs)
- `perf_enter_compose_partial_meets_target` (claudine/cli/tests/l1/completion_perf.rs)
- `compose_emits_first_stderr_byte_within_budget` (claudine/cli/tests/l1/compose_ttff_perf.rs)
- `bench_system_prompt_resolution_cold_and_warm` (claudine/cli/tests/l1/system_prompt_perf_bench.rs)
- `bench_resolve_and_prepare_step_by_step` (claudine/cli/tests/l1/system_prompt_perf_bench.rs)
- `bench_request_topology_probe_and_reuse` (claudine/cli/tests/l1/system_prompt_perf_bench.rs)
- `bench_raw_darkmatter_compose_passes` (claudine/cli/tests/l1/system_prompt_perf_bench.rs)
- `pipeline_spike_c1_group_leg_state` (claudine/lib/src/composition/sequence/task/tests/pipeline_spike.rs)
- `pipeline_spike_c3_container_snapshots` (claudine/lib/src/composition/sequence/task/tests/pipeline_spike.rs)
- `pipeline_spike_a4_group_step` (claudine/lib/src/composition/sequence/task/tests/pipeline_spike.rs)
- `pipeline_spike_c6_prewarm_batch` (claudine/lib/src/pipeline_spike/tests.rs)
- `pipeline_spike_c7_literal_hint_prediction` (claudine/lib/src/pipeline_spike/tests.rs)

Claudine's `just lint` passed the 15 transport-guard tests, lifecycle-doc
contract check, and Clippy for catalog types, library, contract adapter, CLI,
and generator. The caller-facing `use-darkmatter/library.md` now transcludes
the canonical user-event API page with interpolation disabled; publishing is
part of the final validation below.

For downstream scope, the new `user_events` APIs have no production callers
outside Darkmatter yet (confirmed with a repository search). Large downstream
`biscuit-terminal-cli`, `research`, and `sniff-detection-cli` suites use unchanged
rendering/highlighting APIs, so they have no tests of the added symbols to run.
Claudine, its contract, its generator, DMLS, and Zed are covered by the area
gates above. Messenger research does consume the shipped schema registry, so
its research validation/corpus tests are selected below. Small direct CLI
consumers are counted and tested serially, package by package.

`just check-tier-coverage darkmatter claudine` passed: both areas listed,
zero stranded tests. It only listed tests; it opened no terminal or browser.

`cd darkmatter && just publish-skills` passed, publishing `use-darkmatter` and
`use-dmls`. Read back the installed library skill: its transcluded API examples
and explicit planned-cutover wording are intact.

The first downstream root command, with
`BISCUIT_TEST_LIST_FILE=/tmp/log-entries-phase2-biscuit-icon-cli-tests.txt just test biscuit-icon-cli`,
failed before compiling or running anything: the existing root helper splits
a single package-plus-feature specification into separate package arguments
and Nextest reports a missing `--package` value. Used the existing package-area
`just test-slice 'package(=...)'` recipes instead. They retain each area's
normal build and enforce the 200-test bound, with only the selected dependent
package executing. No unrelated runner source was changed.

### Downstream results and completion

Serial downstream checks all passed without slow tests. Exact canonical
commands, each from the named area:

- `biscuit-icon/`: `just test-slice 'package(=biscuit-icon-cli)'` — Summary [   0.309s] 99 tests run: 99 passed, 0 skipped
- `biscuit-speaks/`: `just test-slice 'package(=biscuit-speaks-cli)'` — Summary [   0.440s] 105 tests run: 105 passed, 1 skipped
- `playa/`: `just test-slice 'package(=playa-cli)'` — Summary [   0.257s] 25 tests run: 25 passed, 0 skipped
- `messenger/`: `just test-slice 'package(=messenger-cli)'` — Summary [   0.884s] 133 tests run: 133 passed, 0 skipped
- `messenger/`: `just test-slice 'package(=messenger) & (binary(research_validation) | binary(research_corpus))'` — Summary [   1.586s] 65 tests run: 65 passed, 0 skipped

The speech CLI's one excluded test is the existing real-resource
`real_cli_speaks_with_kokoro_provider`, outside L1. No new skip or feature gate
was introduced. All direct-area gates, focused registry/frame/record and
projection checks, gallery invocations, and applicable downstream checks are
complete. The only failed test assertion during implementation was the CLI
path spelling expectation, corrected and verified alone before the broad gate.
The root helper's pre-existing argument failure was bypassed with canonical
area slices; no failing test remains. The one loaded-host DMLS timing was
cleared by the required isolated run. No cross-OS check was triggered: the
implementation adds portable enums, records, schema data, and serialization,
and changes no OS-specific path, process, or console behavior.

Both documents' requested Phase 2 metadata and the handoff are set and read
back with `md get`. The source inventory includes new/changed schemas,
generated artifacts, tests, and the gallery fixture/generator. The specification
requires no frontmatter edit for this phase and remains unchanged. All Phase 2
GFM tasks are checked; later phases remain open. No formatting, staging, or
commit operation was performed. Implementation complete, ready for the next
phase and the final review cycle.

## Phase 3

The working tree retains Phase 2 changes; this phase preserves them. Scope is embedded templates,
restricted preparation/evaluation, passive authoring support, and required catalog
verification. Public report and lifecycle contracts remain unchanged.

Requirement-to-test mapping established before implementation:

- Inventory paths, stale/missing assets, duplicate keys, active coverage, longest
  prefix selection, inheritance, examples, fallback, and shared occurrence memo:
  `user_event_catalog` L1 tests (F1 filesystem/compiler-boundary fixtures and
  production embedded sources).
- Closed declarations and examples, scalar/mapping/list presence and invalid
  shapes, strict YAML loader, full-AST refusal including dead branches, optional
  reads, literal insertion, triple-brace escapes, and cross-target lowering:
  `user_event_templates` L1 public preparation/render tests (F1; production
  parser, evaluator, Markdown and render-tree consumers).
- Trigger selection, template declaration kept as data, no eager reads, and
  located invalid declaration/detail: library public schema validation plus
  CLI validation using the shipped trigger and interpolation template (L1/F2).
- DMLS opened document and in-memory edits: normal overlay diagnostics and
  facts-only completion using the same shipped template (L1/F2 protocol).

All new tests must sit in declared consolidated targets and unmarked L1 modules.
Each slice verifies only its anchored test modules; final area gates run serially
after slice work finishes. No formatting or commits are part of this phase.

The authoring route uses the matched trigger identity before considering a
document schema. It retains `$schema` in the envelope value, suppresses ordinary
document schema resolution and slot-read discovery, and uses the shared passive
parser for located failures. Unknown inventory prefixes remain on this passive
route, so a misspelled directory cannot accidentally activate a schema import.
DMLS also suppresses property-observation jobs and reference probes for these
documents; diagnostics retain legacy protocol codes with typed classification
and field detail in their data.

The first focused builds exposed integration compile errors (inventory include
paths, internal frontmatter visibility, JSON map conversion, and schema API
types). These were corrected before claiming any test passes. Catalog/evaluator
slices are serialized by the canonical slice lock.

Catalog embedding completed: `just test-slice 'test(/^user_event_catalog::/)'`
passed 24 tests (maximum 0.072 seconds, no slow tests). This covers the build
checker, compiled inventory, examples/coverage, parent selection, inheritance,
shared occurrence memoization, original-facts fallback, effective severity, and
independently finished cause facts in the parent message.

The first root authoring slice failed three tests because the trigger's root
`$schema` scalar was interpreted as a file reference. The trigger now uses an
inline object with `$extends` to import the envelope's named type. This preserves
the single shared declaration and lets ordinary trigger discovery resolve it.
The exact failing library test is being rerun before the wider authoring slice.

The corrected trigger matcher passed the exact library regression (0.038 seconds).
The path now follows existing package-area trigger semantics. A deliberate
unknown classification directory is also tested to ensure its declaration stays
passive instead of being treated as an ordinary schema.

Input robustness audit: these loaders use explicit mapping lookups, not serde
defaults or optional deserialization, to preserve absent versus null. No new
`serde(default)` or `unwrap_or_default()` handles an authored fact. Timestamp
parse `.ok()` is immediately tested and rejects invalid input; schema query
`.ok()` conservatively refuses an unknown read. `filter_map` is used only for
control-character sanitization and locating inert markers, not discarding
malformed configuration elements.

The final catalog slice passed 29 tests (maximum 0.053 seconds), and the
standalone `just user-event-catalog --check` verified five templates and six
active classifications. Its extra cause-example regressions were first observed
failing and then passed individually before the full slice. Catalog admission
checks cause detail against the cause's selected template and uses that
template's severity default.

Ordinary documents take a filename/layout fast path before template-trigger
matching, so the added authoring route does not repeatedly evaluate registries
for unrelated documents. DMLS retains template identity independently of schema
readiness, including missing or malformed frontmatter.

Caller skills were republished with `just publish-skills` after updating the
canonical user-event topic page; both use-darkmatter and use-dmls published.

DMLS verification passed 59 scoped L1 tests (maximum 0.326 seconds, no slow
tests): `just test-slice 'package(darkmatter-lsp) &
(test(/^user_event_templates::/) | test(/^overlay::tests::/) |
test(/^overlay::schema::tests::/))'`. The new tests are
`shipped_template_in_memory_edit_checks_detail_and_completes_facts_only`,
`template_dead_branch_call_is_forbidden_without_evaluation`, the protocol
missing/malformed-frontmatter recovery test, and
`overlay::tests::user_event_template_never_schedules_property_reads_or_schema_imports`.
The two original protocol failures passed individually before the wider slice.

Restricted templates completed: `just test-slice 'package(darkmatter) &
test(/^user_event_templates::/)'` passed all 13 tests, 0.016–0.087 seconds each,
with no slow tests. The named regressions cover the public preparation and
rendering boundaries, including malicious names through Markdown, terminal,
and browser lowering; literal dotted keys; typed numeric indexes; recursive
union/tuple declaration checks; explicitly nullable detail versus absent
optional facts; source-map title positions; and UTC timestamp normalization.

The CLI authoring regression passed alone (0.278 seconds) after the shared
trigger fixes. The final five-test library/CLI authoring slice follows before
marking that integration complete.

Authoring integration completed: the final five-test library/CLI slice passed
(0.015–0.279 seconds, no slow tests). All slice agents have finished and all
commands they started were consumed before the phase gates.

Final validation scope: directly changed packages are darkmatter, darkmatter-cli,
and darkmatter-lsp, with generated shipped data in claudine. Sniff's package
dependency inventory identified the reverse dependencies. Targeted downstream
checks will exercise Claudine's document/embedded/trigger/shipped-schema consumers,
its CLI error-renderer corpus, and Messenger's research schema consumers. Other
reverse dependencies use unchanged render/composition APIs and have no callers of
the new template APIs or template authoring route. No workspace-wide test run is
needed. The new Cargo inventory traversal carries filesystem portability risk,
so the new user-event library tests will also run through the Windows cross-check
recipe after local gates.

Required verifier completed: root `just shipped-schemas` successfully regenerated
Darkmatter and Claudine shipped artifacts. Two successive
`just user-event-catalog --write` runs followed by `--check` verified all five
templates and six active codes; repeated inventory/classification read/write/read
was byte-stable. The writer skips an already-current classification file to
avoid needless recompilation.

The affected-scope command
`git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py`
returned `change_class: package` and packages `[claudine, claudine-cli, darkmatter,
darkmatter-cli, darkmatter-lsp, test-toolkit]` (the tree includes preserved Phase 2
changes). Required local test/lint gates are running; none is skipped.

The first full gate stopped at the lookup inventory guard: the new restricted
`FactsLookup` was not yet classified by its source inventory. Its exact rerun
confirmed the failure (no timing issue). The inventory will name the restricted
lookup and point at the public parser/evaluator tests that prove ambient roots
are refused. No slow tests were recorded among the 3,979 tests run before stop.

Final review also found a shared-authoring gap: catalog admission validated a
cause's class-specific detail, but standalone passive preparation checked only
the fixed cause fields. Before changing this behavior, added
`passive_authoring_uses_the_cause_templates_detail_contract` (L1/F2, shipped
parent and cause templates) to require the same located detail rejection in the
ordinary authoring API. Its control also checks the cause's own severity default.

The added cause-detail authoring regression failed before the fix: numeric
`example.cause.detail.reason: 123` was accepted. It now passes alone (0.039
seconds). Standalone parsing/declaration preparation checks cause detail against
the embedded cause declaration without preparing its examples or performing I/O;
custom catalog admission keeps its own selected-template check. Unknown/missing
field positions fall back to their nearest proven YAML ancestor.

The source guard now explicitly inventories FactsLookup as a restricted
event-facts lookup, covered through public template tests rather than the ordinary
context-namespace probes. No production ambient namespace was added.

The second full gate stopped at the shipped-source inventory's expected table,
which also needed the newly registered user-event-template partial. Its exact
rerun confirmed the same failure. Updated that expectation in the existing
embedded-source test; no schema behavior or generated bytes changed. The 5,723
tests run before this stop had no slow tests. The lookup guard passed alone
after its inventory update (0.135 seconds).

The shipped-source inventory exact regression passed after its update (0.012
seconds). The first lint pass found four collapsible conditionals in the new
evaluator/schema code and the internal loader re-export placed after a test
module. These were fixed manually; no formatter ran. Lint is being rerun before
the final full suite.

`just lint` now passes for darkmatter, darkmatter-cli, darkmatter-lsp,
zed-dmls-cli, and the Zed WASM compile check. A test's error assertion was
changed to a let-else after Clippy rejected err().expect(); the internal
re-export was moved before the test module. All fixes were manual, without
formatting. The final full L1 rerun follows these source changes.

The next full gate reached 13,130 tests and found two corpus classification
failures: the new trigger was being treated as an ordinary standalone schema.
Both failures reproduced alone. It is now explicitly `Class::Trigger` in the
existing corpus, which tests its passive trigger envelope and inline payload
rather than trying to reference it as a schema. This adds coverage through the
correct loader; it does not exclude the artifact. Repo testing skill guidance
now records all three inventory updates for future migrations.

The full suite then reached 19,153 tests with no slow tests and found DMLS's
type-scope ownership inventory still counting one scope constructor at
`with_site_scope`. The exact test reproduced the failure. The new second
constructor deliberately serves only the prepared event-facts declaration,
with no document/host bindings or directives; the inventory now states that
boundary and its synthetic guard self-test includes both reviewed branches.
The public facts-only completion tests already prove this restricted scope.
Both corpus regressions passed alone after their classification update
(0.199 and 1.210 seconds).

### Exact targeted tests added

The behavior mapping at the start of this section names the boundaries and
fidelity. These are the concrete test names, all selected by live L1 targets.

user_event_catalog:

- `embedded_examples_and_active_classifications_are_verified`
- `classification_schema_matches_the_committed_artifact`
- `weekly_gallery_child_uses_the_parent_template`
- `deepest_template_wins_and_unknown_prefixes_do_not_match`
- `catalog_rejects_duplicate_and_unregistered_paths`
- `coverage_check_rejects_an_active_code_without_a_template`
- `child_preserves_inherited_detail_types_and_presence`
- `occurrence_clones_share_the_finished_message_and_observation`
- `missing_optional_fact_renders_without_inventing_a_value`
- `preparation_failure_preserves_original_facts_and_severity`
- `untemplated_classification_uses_an_independent_literal_fallback`
- `immediate_cause_uses_its_own_template_and_has_no_nested_cause`
- `build_checker_accepts_matching_assets_and_watches_nested_directories`
- `build_checker_rejects_deleted_asset`
- `build_checker_rejects_new_asset_missing_from_inventory`
- `build_checker_rejects_duplicate_unregistered_and_out_of_tree_entries`
- `build_checker_rejects_unregistered_and_invalid_case_asset_paths`
- `build_checker_refuses_symlink_assets_and_directories`
- `generated_inventory_is_reproducible_from_the_embedded_sources`
- `example_must_select_its_own_deepest_template`
- `child_can_add_facts_while_preserving_the_parent_contract`
- `producer_override_preserves_warning_text_and_severity`
- `parent_message_can_read_the_independently_finished_cause_facts`
- `template_expressions_see_the_finished_severity`
- `cause_example_uses_its_own_detail_schema`
- `cause_example_uses_its_own_default_severity`
- `passive_preparation_defers_pure_evaluation_failure_to_the_verifier`
- `cause_example_without_its_own_template_is_a_located_refusal`
- `explicit_preparation_checks_the_supplied_cause_detail`

user_event_templates:

- `shipped_template_prepares_without_evaluation_and_renders_optional_facts`
- `forbidden_operations_are_rejected_in_every_branch_and_operand`
- `structural_substitutions_and_active_markdown_are_refused`
- `frontmatter_scalar_and_mapping_shapes_are_not_defaulted`
- `declaration_refuses_imports_slots_defaults_and_missing_closure`
- `facts_lists_nulls_closed_detail_and_derived_fields_are_checked`
- `yaml_duplicate_trailing_and_unclosed_documents_are_rejected`
- `malicious_values_are_literal_in_markdown_terminal_and_html`
- `shared_nested_reads_and_child_inheritance_preserve_field_contracts`
- `nested_optional_nulls_and_action_pair_are_checked`
- `empty_closed_detail_and_quoted_yaml_are_valid`
- `title_result_and_expression_syntax_fail_only_on_their_own_boundary`
- `example_cause_uses_own_classification_and_rejects_nested_cause_and_unknown_fields`
- `passive_authoring_uses_the_cause_templates_detail_contract`

user_event_authoring:

- `matched_template_keeps_declarations_passive_and_reports_detail_location`
- `ordinary_document_does_not_activate_template_route`
- `event_template_trigger_refuses_null_wrong_type_and_empty_path_matchers`
- `unregistered_template_path_still_blocks_document_schema_reads`

DMLS user_event_templates:

- `shipped_template_in_memory_edit_checks_detail_and_completes_facts_only`
- `template_dead_branch_call_is_forbidden_without_evaluation`
- `template_missing_and_malformed_frontmatter_keep_passive_authoring_identity`

Additional new tests:

- CLI `schema_validate_shipped_artifacts::event_template_authoring_uses_the_shipped_passive_contract`.
- DMLS `overlay::tests::user_event_template_never_schedules_property_reads_or_schema_imports`.

Existing lookup, embedded-source, shipped-schema corpus, and DMLS type-scope
guards were updated to classify the new surfaces and verified individually.
No new test is ignored or assigned to an unavailable tier.

### Pre-existing skips

The canonical L1 run reports ten pre-existing ignored tests. They remain
unchanged; none was added to bypass a failure in this phase:

- `undeclared_properties_in_block_and_multi_line_expression_values_warn_at_their_own_ranges` — pending alias/block-scalar projection.
- `tagged_anchored_and_aliased_expression_values_are_diagnosed_once_where_authored` — same pending projection.
- `an_aliased_dash_separated_key_fix_avoids_the_defining_scalars_quote` — same pending projection.
- `a_dash_separated_key_behind_an_unprovable_alias_offers_no_fix` — same pending projection.
- `aliases_are_analyzed_in_the_definition_the_yaml_parser_resolved` — same pending projection.
- `a_malformed_alias_target_is_parsed_once_and_reported_by_the_rejecting_alias` — pending alias analysis.
- `f35_7_link_policy_raw_samples` — opt-in measurement harness.
- `f23_code_surface_raw_samples` — opt-in measurement harness.
- `f35_6_rhythm_raw_samples` — opt-in measurement harness.
- `resolve_alias_ll` — requires the user's login-shell alias.

Canonical L1 also leaves terminal/browser/real-resource tiers and marked slow
tests to their existing recipes. This phase adds only L1 tests and does not
change that tier selection.

The full canonical `just test` gate passed 19,432 tests, with ten pre-existing
ignored tests and zero tests at or above five seconds (101.956 seconds test
execution; about 1m45s including build). No failing or slow test remains in that
run.

One final build-verifier contract check adds an assertion that invalid asset-path
errors name `just user-event-catalog --write`, as required by the plan. Inventory
difference errors already named it; tree traversal errors did not. This targeted
error-help regression is checked before and after the small annotation fix.

The invalid-path help regression failed before the annotation fix and passed
afterward (0.014 seconds). Every traversal refusal now carries the inventory
repair recipe. Source implementation is frozen; final current-tree lint, full
L1, tier coverage, and catalog checks run serially before dependent packages.
The full suite is repeated here because of this last build-verifier output
change and the final guard-test metadata updates.

### Final current-tree gates

After the final verifier/help and guard updates, the serial gate driver passed:

- `just lint` in darkmatter (all four packages plus the Zed WASM check).
- `just test` in darkmatter: 19,432 passed, ten pre-existing ignored tests, zero
  tests at or above five seconds; 100.628 seconds test execution.
- Root `just check-tier-coverage darkmatter`: zero stranded tests.
- `just user-event-catalog --check`: five embedded templates, six active codes.

The next checks run serially by dependent package; no slice agent remains active.

The broad dependent Claudine schema filters selected 589, then 520 expanded
macro tests and were refused before executing tests. The limit was not raised.
The slice is now narrowed to exact embedded export/control, trigger-selection,
and shipped-artifact freshness/fallback tests that exercise the changed boundary.

Dependent verification passed serially so far:

- Claudine library: 13 exact embedded-export, trigger-selection, and shipped
  artifact freshness/fallback tests, maximum 2.056 seconds.
- Claudine CLI: `just test-slice 'package(claudine-cli) &
  test(/^error_renderer_corpus::/)'` passed 18 tests, maximum 2.448 seconds.

Neither slice had a slow test. Messenger research schema consumers follow.

Dependent verification is complete: Messenger's `research_validation` and
`research_corpus` binaries passed 65 tests (maximum 0.690 seconds); its research
CLI validation/invalid-input slice passed five tests (maximum 0.337 seconds).
Together with Claudine's 13 library and 18 CLI tests, all selected consumers
passed serially with no slow tests. No unrelated dependent suites were run.

A final maintenance-boundary regression checks recovery from a stale active
classification entry: temporarily replace `interpolate/undefined-untyped` with
`interpolate/stale-untyped` in the committed classification partial, invoke the
normal write recipe, and restore the file in a finally block. No other build or
test runs while the real artifact is temporarily edited. This specifically
checks regeneration order, which ordinary valid-catalog tests cannot prove.

The stale-schema recovery smoke failed before the fix: semantic verification
ran before writing the schema and left the stale active code untouched. Write
mode now only regenerates the authoritative classification partial; the normal
write recipe rebuilds and runs check mode afterward, so the fresh partial is
compiled into semantic validation. The same fault injection now repairs the
schema, verifies five templates/six active codes, and a second write is
byte-stable. The original file bytes were restored in all smoke-test paths.
This is a maintenance-tool ordering fix; runtime event behavior is unchanged.
Current-tree lint and full L1 run once more after the example/recipe changes.

After the maintenance regeneration fix, final `just lint` passed again and
final `just test` passed all 19,432 selected L1 tests (96.450 seconds execution),
with ten pre-existing ignored tests and zero tests at or above five seconds.
The new write ordering was also tested through the actual compiled maintenance
command with a stale active code, not a mock generator.

Windows portability verification is running through
`just cross-check darkmatter --os windows user_event_catalog:: user_event_templates:: user_event_authoring::`.
This targets the new library behavior and Cargo inventory filesystem boundary;
it does not request terminal/browser resources or focus any window.

### Completion

Phase 3 implementation is complete. All four Phase 3 plan tasks are checked;
the plan/log source, documentation, skill, and cumulative package metadata are
set, and the Phase 4 handoff replaces the previous message. The source manifest
lists all 43 implementation files touched in this phase. Existing Phase 2
working-tree changes were preserved.

Windows archive verification passed all 46 selected user-event tests, maximum
0.228 seconds, with no slow tests. Cross-check exited 0. The helper did not
publish a HEAD observation because its patched snapshot tree differs from HEAD;
this is targeted working-tree evidence, not a full-package receipt. No Windows
fix attempt or os-failing marker was needed. No native macOS or WSL2 run was
requested for these shared, portable paths.

Final evidence: Linux L1 19,432 passed, ten pre-existing ignored tests listed
above, no slow tests; area lint and tier coverage passed; embedded catalog
verified; 101 selected downstream tests passed; stale-schema regeneration and
repeated read/write/read passed. No unresolved test or lint failure remains.
No formatter ran, and no source change was staged or committed on the session
branch. Caller skills were published from their canonical sources.

This closing log is itself read by the feature-document corpus. After this
last write, run the two exact feature-corpus cases and `just slow-tests fresh`
so the final source-input check includes this closing record. The final response
reports those results without changing the corpus input again.
