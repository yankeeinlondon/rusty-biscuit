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
  - biscuit-terminal
  - claudine
  - claudine-cli
  - darkmatter
  - darkmatter-cli
  - darkmatter-lsp
message-to-agent: |-
  Phase 5 adds user_events::presentation::LogEntry::new(&EventOccurrence,
  Option<&Path>), TerminalRenderable/BrowserRenderable/TreeRenderable/Serialize,
  plain()/markdown(), with_timestamps(bool), and with_time_offset(FixedOffset).
  Phase 4 attachments still share one finished Arc and preserve producer
  severity, typed evidence, and legacy wire/err contracts until Phase 8.
  Serialization delegates to the shared finished UserEvent; rendering reuses
  DiagnosticEntry::evidence_nodes and never composes the body or rereads sources.
  Debug uses a neutral Gray500 marker/bar; other event severities use their
  existing StatusState colors. StatusBlock now has header_nodes,
  header_timestamp, and render_tree_for_width. Defaults stay compatible.
  CLI timestamp plumbing is private behind test-fixtures MD_TEST_TIMESTAMPS=1;
  the public --timestamps flag and ordinary LogEntry output await Phase 8.
  DMLS ClientProfile captures hover_format and offers user_event_hover(entry,
  range), tested for Markdown/plain preferences; router adoption awaits Phase 8.
  The user_event_gallery example generates gallery.md with fixed time, offset,
  and width. Its err view is explicitly a preview, not the current legacy err.
  Keep all pre-existing Phase 4 edits: they were already unstaged when this
  phase began; this phase did not stage or commit anything.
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
  - |-
    Expose the prepared editor prediction in diagnostic data.user_event now,
    while retaining the existing code, message, range, hover, and code-action
    payload. The plan delays the public code switch but needs the prepared
    editor result tested end to end. Keeping the new record entirely private
    would avoid this additive protocol field but require an editor-only test
    capture interface. Choosing that alternative means removing this data
    field and rewriting the protocol acceptance tests; producer facts and
    runtime/lifecycle preparation would remain unchanged.
  - |-
    Check missing roots in directive predicates in the editor, alongside its
    existing member and function-call checks. The phase asks for classified
    condition predictions; leaving the old gap would report an evaluated
    missing condition only at runtime. This adds warnings to frozen examples
    whose conditions read undeclared CLAUDE, AGENTS, or similar names. Keeping
    the previous selection would avoid those additional advisories but leave
    that editor prediction unavailable. To reverse this choice, remove the
    directive-root finding loop and its protocol test, and restore the added
    mapping-corpus baseline rows; the existing lifecycle condition projection
    and runtime occurrence sharing would still work.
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
source_files_during_phase_4:
  - claudine/cli/src/commands/compose/mod.rs
  - claudine/cli/src/commands/wrap/sequence/jit.rs
  - claudine/cli/tests/l1/main.rs
  - claudine/cli/tests/l1/user_event_occurrences.rs
  - claudine/lib/src/composition/lifecycle/context/tests.rs
  - claudine/lib/src/composition/lifecycle/executor/tests/binding_contract.rs
  - claudine/lib/src/composition/lifecycle/executor/tests/conditions_control.rs
  - claudine/lib/src/composition/lifecycle/executor/tests/event_time_interpolation.rs
  - claudine/lib/src/composition/lifecycle/executor/tests/recovery.rs
  - claudine/lib/src/composition/report_diagnostics/warning.rs
  - claudine/lib/src/diagnostics/snapshot/tests.rs
  - darkmatter/cli/src/output/mod.rs
  - darkmatter/cli/tests/l1/main.rs
  - darkmatter/cli/tests/l1/user_event_occurrences.rs
  - darkmatter/dmls/src/diagnostics/call_check.rs
  - darkmatter/dmls/src/diagnostics/frontmatter.rs
  - darkmatter/dmls/src/diagnostics/mod.rs
  - darkmatter/dmls/src/diagnostics/user_events.rs
  - darkmatter/dmls/src/overlay/analysis.rs
  - darkmatter/dmls/src/overlay/mod.rs
  - darkmatter/dmls/src/providers/collections.rs
  - darkmatter/dmls/src/providers/dsl.rs
  - darkmatter/dmls/tests/fixtures/mapping_only_corpus/baseline.json
  - darkmatter/dmls/tests/fixtures/response_contracts/a3_lifecycle_faults.json
  - darkmatter/dmls/tests/l1/expression_call_diagnostics.rs
  - darkmatter/dmls/tests/l1/file_interpolate_option.rs
  - darkmatter/dmls/tests/l1/frontmatter_response_contracts.rs
  - darkmatter/dmls/tests/l1/lsp_session.rs
  - darkmatter/dmls/tests/l1/main.rs
  - darkmatter/dmls/tests/l1/mapping_only_corpus.rs
  - darkmatter/dmls/tests/l1/undeclared_member.rs
  - darkmatter/dmls/tests/l1/user_event_occurrences.rs
  - darkmatter/lib/src/findings/sink.rs
  - darkmatter/lib/src/lifecycle/context.rs
  - darkmatter/lib/src/lifecycle/preflight/tests.rs
  - darkmatter/lib/src/markdown/compose/call_precheck.rs
  - darkmatter/lib/src/markdown/compose/collection_blocks/analysis.rs
  - darkmatter/lib/src/markdown/compose/context/report.rs
  - darkmatter/lib/src/markdown/compose/expression/diagnostics.rs
  - darkmatter/lib/src/markdown/compose/expression/member_check.rs
  - darkmatter/lib/src/markdown/compose/interpolation/rewrite.rs
  - darkmatter/lib/src/markdown/compose/member_sites.rs
  - darkmatter/lib/src/markdown/compose/pipeline/mod.rs
  - darkmatter/lib/src/markdown/compose/report_diagnostics.rs
  - darkmatter/lib/src/markdown/compose/unknown_identifiers.rs
  - darkmatter/lib/src/user_events/catalog.rs
  - darkmatter/lib/src/user_events/interpolation.rs
  - darkmatter/lib/src/user_events/mod.rs
  - darkmatter/lib/tests/l1/diagnostic_projection.rs
  - darkmatter/lib/tests/l1/main.rs
  - darkmatter/lib/tests/l1/report_diagnostics.rs
  - darkmatter/lib/tests/l1/shared_diagnostics.rs
  - darkmatter/lib/tests/l1/user_event_occurrences.rs
  - darkmatter/lib/tests/l1/user_event_templates.rs
  - darkmatter/user-events/condition/undefined-untyped/event.md
  - darkmatter/user-events/interpolate/undefined-untyped/event.md
docs_updated_during_phase_4:
  - claudine/docs/topics/error-architecture.md
  - darkmatter/README.md
  - darkmatter/docs/errors/user-events.md
  - darkmatter/docs/use-skills/use-darkmatter/library.md
  - darkmatter/features/2026-11-30-log-entries/implementation-log.md
  - darkmatter/features/2026-11-30-log-entries/plan.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
  - .claude/skills/darkmatter/SKILL.md
  - darkmatter/docs/use-skills/use-darkmatter/library.md

source_files_during_phase_5:
  - biscuit-terminal/lib/src/components/status_block.rs
  - biscuit-terminal/lib/tests/l1/status_block_parity.rs
  - darkmatter/cli/src/commands/compose.rs
  - darkmatter/cli/src/output/mod.rs
  - darkmatter/cli/src/output/report.rs
  - darkmatter/cli/tests/l1/context_construction_guard.rs
  - darkmatter/cli/tests/l1/main.rs
  - darkmatter/cli/tests/l1/user_event_timestamps.rs
  - darkmatter/dmls/src/capabilities.rs
  - darkmatter/dmls/src/providers/code_actions.rs
  - darkmatter/dmls/src/providers/dsl.rs
  - darkmatter/dmls/src/providers/semantic_tokens.rs
  - darkmatter/lib/examples/user_event_gallery.rs
  - darkmatter/lib/src/findings/presentation/entry.rs
  - darkmatter/lib/src/user_events/mod.rs
  - darkmatter/lib/src/user_events/presentation.rs
  - darkmatter/lib/tests/l1/main.rs
  - darkmatter/lib/tests/l1/user_event_gallery.rs
  - darkmatter/lib/tests/l1/user_event_presentation.rs
docs_updated_during_phase_5:
  - biscuit-terminal/docs/components/status.md
  - darkmatter/README.md
  - darkmatter/docs/errors/user-events.md
  - darkmatter/docs/use-skills/use-darkmatter/library.md
  - darkmatter/features/2026-11-30-log-entries/implementation-log.md
  - darkmatter/features/2026-11-30-log-entries/plan.md
docs_created_during_phase_5:
  - darkmatter/features/2026-11-30-log-entries/gallery.md
skills_files_updated_during_phase_5:
  - .claude/skills/biscuit-terminal/components.md
  - .claude/skills/darkmatter/SKILL.md
  - darkmatter/docs/use-skills/use-darkmatter/library.md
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


## Phase 4

### Behavior-to-test map (before implementation)

- Runtime root and member observations: F1/L1 public composition tests in `user_event_occurrences` use `Hello {{ nmae }}`, conditions, closed-object member reads, caller-supplied expressions, and authored positions. Assert classified detail, producer warning severity, and original legacy diagnostics.
- Policy stops and distinct later failures: F1/L1 tests compare `blocked_diagnostics`, warning/error projections, and shared finished records; CLI lifecycle acceptance exercises the real host adapter (F2/L1).
- Preparation failure: inject a prepared catalog on one occurrence through a test-only seam; assert one shared literal fallback with unchanged original facts, severity, and delivery.
- Claudine routes: F2/L1 direct and inline preparation plus real compose, inline-compose, and sequence CLI invocations use the fake provider; assert provider launch, equal established facts, and unchanged dry-run/silent selection.
- Passive editor: F2/L1 in-memory LSP tests cover root/member findings, predicate sites, native/quoted frontmatter expressions, absent/supplied roots and code actions; assert `certain: false`, no observed consequence, and legacy diagnostic compatibility.
- Embedded templates: catalog verifier and normal composition exercise shipped template declarations; existing passive completion tests protect the facts-only scope. No configuration loader is introduced, so the configuration input-shape matrix does not apply.

The implementation keeps existing warning/finding identity and public legacy envelopes. New prepared occurrences are internal attachments until the Phase 8 public contract switch.

### Editor occurrence complete

The focused editor slice passed 73/73 tests in 0.855 seconds (33 seconds including build), with no slow tests. It includes shipped-template completion, the new event protocol tests, member/property adapters, and the existing dash-key code actions. Legacy codes, ranges, hover, and fix payloads remain live; diagnostic data additionally exposes `user_event` for the prepared passive prediction. All editor predictions set `certain: false` and omit consequences. The member checker now supplies the proven base type directly instead of inferring it from message text.

### Runtime occurrence complete

The anchored `user_event_occurrences` slice passed 21 selected runtime, CLI, and editor tests; the slowest took 0.179 seconds. Tests cover `Hello {{ nmae }}` allowed and denied, shared machine/lifecycle records, a supplied expression without an authored line, a proven member column, repeated reads, and a reached member warning before a distinct failure. Injected catalog evaluation errors now run through ordinary composition under a scoped instrumentation hook; both successful and denied runs retain one literal fallback and their original outcome. The CLI tests exercise `ComposeHost::fail`, one warning delivery, legacy JSON warning grade, and initialize/composed/failed/finalize order.

Root observations prove the absent read produced null. A member ordinal is recorded before its base evaluates, so member events omit an unobserved consequence. The existing selection of earlier warnings is preserved: the distinct-failure test uses an immediately published member warning, rather than expanding root reconciliation onto failure paths.

Initial slice compilation exposed missing initializers after adding the attachment and a private editor import; those were corrected before the passing runs. No test failure or timing exemption was hidden.

### Shared occurrence and Claudine proof complete

The core tests add a downstream `FindingSink` merge check (0.070 seconds) and a public `md_host::drive` test under injected template evaluation failure (0.053 seconds). The driver proves success order initialize → prepare → composed → write → finalize and denial order initialize → prepare → failed → finalize, with one warning occurrence, shared failed/finalize record, and no late replies.

Claudine's final anchored slice passed 52/52 tests with no slow tests. It covers all eleven new direct/inline/sequence acceptance cases, twenty existing report projections, and twenty-one sequence preparation tests. The fake provider launches on all successful warning routes; dry-run routes retain their warning exits without dispatch, and silent mode suppresses delivery. A genuine regression was found: live sequence preparation discarded ordinary warnings. Its new test failed twice, then passed alone after routing warnings through the shared helper (1.158 seconds); the final slice's slowest new test was 1.395 seconds. Speculative validation probes remain silent and execution delivers the warning once.

All Phase 4 implementation tasks are complete. The catalog verifier passed for five templates and six active classifications. Full Darkmatter and lint/tier gates follow after the focused work; no agents or child commands remain running.

### Phase gates: resolved guard failure

The single full Darkmatter gate completed 17,557 tests before fail-fast stopped it: 17,556 passed, one template-authoring guard failed, and no test took five seconds. The guard also failed alone (0.012 seconds). Its setup replaced the previous template title literally; the new member-aware title meant that replacement did nothing, so its positive control could not prove suppression. Updated the test to replace the existing title declaration. The fixed test passed alone (0.086 seconds). No production behavior was changed for this failure.

To finish the unexecuted language-server and extension coverage, run `BISCUIT_TEST_NARROW='package(darkmatter-lsp) | package(zed-dmls-cli)' just test` on the same canonical build. The already passing library and CLI suites are reused. Ten existing ignored tests remain excluded by the canonical suite: four opt-in measurement/host-alias tests and six alias/block-scalar projection tests. No new test is ignored or assigned to an inactive tier.

The remaining editor gate exposed an equality assertion comparing independently observed diagnostics, including their new timestamps. It failed again alone (about 0.1 seconds); all other diagnostic fields were equal. The open-child parity test now checks that an observation timestamp exists and compares every remaining field, retaining its authored-fact, range, semantic-token, and hover assertions. This does not alter production equality or suppress an event discrepancy. The additive editor protocol field is recorded for review below.

The editor response golden now includes the additive `data.user_event` payload, normalizing only observation times. Repeated publications against one frontmatter analysis snapshot now reuse one occurrence through the existing snapshot store; the fault-response contract asserts identical repeated publication.

The mapping-only corpus guard first differed only on additive event metadata, now covered by its dedicated protocol golden and occurrence tests. Its historical schema-descent comparison retains all legacy fields while excluding that additive payload. The guard then exposed the intended new passive root checks in directive predicates (`CLAUDE`/`AGENTS` in the frozen `_docs.md` input): existing member/call checks already covered these predicates, and Phase 4 now classifies the root findings there as well. Re-bless this historical baseline with its explicit recipe flag and verify the resulting diff, then rerun without the flag. The blessing path deliberately fails after writing the baseline.

### Exact added acceptance tests

All are compiled by the existing declared L1 targets. The boundary is real public composition/reporting for the library tests, the actual binary plus fake provider for Claudine, and the in-memory LSP protocol for the editor (F2/L1). No terminal, browser, network provider, or persistent configuration resource is required. The existing template validator still owns malformed fact-shape validation; this phase adds typed producer evidence rather than a new loader.

`darkmatter/lib/tests/l1/user_event_occurrences.rs`:

- `user_event_occurrences::authored_typo_succeeds_with_one_shared_warning_and_optional_suggestion_absent`
- `user_event_occurrences::deny_all_keeps_the_stopping_warning_occurrence_and_producer_severity`
- `user_event_occurrences::a_reached_condition_is_classified_by_its_authored_site`
- `user_event_occurrences::member_evidence_and_proved_column_survive_the_report_projection`
- `user_event_occurrences::handled_and_declared_absences_have_no_occurrence`
- `user_event_occurrences::repeated_reads_keep_warning_identity_and_legacy_record_equality`
- `user_event_occurrences::a_finding_merge_takes_the_first_available_occurrence_even_when_upgrading_its_source`
- `user_event_occurrences::a_supplied_expression_has_no_invented_authored_line`
- `user_event_occurrences::an_earlier_classified_warning_is_not_replaced_by_a_distinct_failure`
- `user_event_occurrences::a_prepared_template_evaluation_failure_keeps_one_literal_stopping_occurrence`
- `user_event_occurrences::a_prepared_template_evaluation_failure_does_not_stop_a_successful_compose`
- `user_event_occurrences::a_literal_fallback_preserves_the_lifecycle_driver_delivery_order_and_outcome`

`darkmatter/cli/tests/l1/user_event_occurrences.rs`:

- `user_event_occurrences::a_warning_allows_composed_but_a_policy_stop_runs_failed_and_finalize_once`
- `user_event_occurrences::a_policy_stop_retains_the_legacy_json_envelope_and_warning_grade`

`darkmatter/dmls/tests/l1/user_event_occurrences.rs`:

- `user_event_occurrences::authored_typo_keeps_legacy_range_and_prepares_passive_shipped_message`
- `user_event_occurrences::source_column_counts_characters_instead_of_protocol_utf8_bytes`
- `user_event_occurrences::directive_predicate_uses_condition_classification_without_claiming_recovery`
- `user_event_occurrences::lifecycle_predicate_uses_condition_classification`
- `user_event_occurrences::member_finding_keeps_typed_subject_and_member`
- `user_event_occurrences::declarations_and_absence_handling_produce_no_classified_warning`
- `user_event_occurrences::malformed_expression_is_not_misreported_as_an_undefined_value`
- `user_event_occurrences::native_expression_value_keeps_passive_facts`
- `user_event_occurrences::quoted_expression_value_keeps_passive_facts`

`claudine/cli/tests/l1/user_event_occurrences.rs`:

- `user_event_occurrences::compose_dispatches_once_after_the_undeclared_warning`
- `user_event_occurrences::inline_compose_dispatches_once_then_preserves_the_unchanged_body_verdict`
- `user_event_occurrences::sequence_prompt_dispatches_once_after_the_undeclared_warning`
- `user_event_occurrences::sequence_body_warning_is_delivered_once_after_validation_probes`
- `user_event_occurrences::compose_preview_retains_warning_exit_and_never_dispatches`
- `user_event_occurrences::inline_preview_retains_warning_exit_and_never_dispatches`
- `user_event_occurrences::sequence_preview_retains_warning_exit_and_never_dispatches`
- `user_event_occurrences::direct_inline_and_sequence_prompt_preparation_project_the_shared_classified_facts`
- `user_event_occurrences::silent_routes_still_dispatch_and_do_not_deliver_the_warning::case_1_compose`
- `user_event_occurrences::silent_routes_still_dispatch_and_do_not_deliver_the_warning::case_2_inline`
- `user_event_occurrences::silent_routes_still_dispatch_and_do_not_deliver_the_warning::case_3_sequence`

### Darkmatter L1 gate complete

Passing evidence covers 19,455 unique enabled tests across the canonical area's build: 13,936 library, 3,097 CLI, 2,395 language-server, and 27 extension-CLI tests. The final language-server/extension completion run passed all 2,422 selected tests in 32.953 seconds, with none at or above five seconds. The mapping corpus passed without its blessing flag after reviewing the added directive-predicate warnings. All failures described above were reproduced alone and corrected; there is no outstanding Linux test failure or slow-test exemption.

The ten pre-existing ignored tests excluded by the canonical run are:

- `markdown::compose::shell_expansion::alias::tests::resolve_alias_ll` (requires a user's login-shell alias).
- `markdown::render_tree::build_context::tests::f35_7_link_policy_raw_samples`, `markdown::render_tree::code_renderer::tests::f23_code_surface_raw_samples`, and `layout::page::tests::f35_6_rhythm_raw_samples` (opt-in measurements).
- `diagnostics::frontmatter::tests::a_malformed_alias_target_is_parsed_once_and_reported_by_the_rejecting_alias` (existing alias projection gap).
- The existing `lsp_session` alias/block-scalar tests: `undeclared_properties_in_block_and_multi_line_expression_values_warn_at_their_own_ranges`, `tagged_anchored_and_aliased_expression_values_are_diagnosed_once_where_authored`, `an_aliased_dash_separated_key_fix_avoids_the_defining_scalars_quote`, `a_dash_separated_key_behind_an_unprovable_alias_offers_no_fix`, and `aliases_are_analyzed_in_the_definition_the_yaml_parser_resolved`.

No Windows-specific code or path-comparison algorithm changed; local evidence is Linux. Cross-OS CI remains responsible for the ordinary platform coverage.

### Dependent packages and lint evidence

`just lint` passed in Darkmatter, including the Zed `wasm32-wasip2` compile check. `just check-tier-coverage darkmatter` reported zero stranded tests. The root `just test biscuit-icon-cli` attempt failed before execution because its single-package feature specification was not forwarded correctly by the existing workspace recipe. No runner code was changed; canonical area `just test-slice` recipes supplied the same package feature contracts instead. Downstream slices ran serially:

| Area and exact filter | Result | Longest test |
| --- | --- | --- |
| biscuit-icon: `package(biscuit-icon-cli)` | 99 passed | 0.109 s |
| biscuit-speaks: `package(biscuit-speaks-cli)` | 105 passed, one real-tier Kokoro test excluded by L1 | 0.386 s |
| messenger: `package(messenger-cli)` | 133 passed | 0.643 s |
| playa: `package(playa-cli)` | 25 passed | 0.257 s |
| claudine: `package(claudine-contract) | test(/^composition::lifecycle::context::tests::/) | test(/^diagnostics::snapshot::tests::/)` | 114 passed | 0.054 s |

Dependency discovery used `sniff repo package-dependencies darkmatter claudine --json`. Source searches found no tests using the changed occurrence, warning/diagnostic projection, member-finding, or lifecycle-error symbols in the larger unchanged consumers (biscuit-terminal-cli, messenger library, research, sniff-detection-cli, and claudine-gen), so no unrelated suite was selected there. Darkmatter's CLI and language server are covered by its area gate; Claudine's actual consuming preparation, dispatch, dry-run, and lifecycle paths are covered by the 52-test acceptance slice plus the 114-test downstream slice. The fuzz harness is an opt-in fuzz target, not an L1 test package.

### Final source-evidence regression

A final review found that the new member excerpt used a character column as a byte caret. Added `user_event_occurrences::member_excerpt_uses_a_byte_caret_with_a_character_column` with the exact authored line `😀 {{ server.nmae }}`. It failed alone: the caret was byte 12 instead of byte 15, while the proven character column remained 13. The producer now translates the character column through the authored line's character boundaries before attaching evidence. This is a source-evidence correction, with no change to warning selection, classification, or run outcome. Rerun this exact regression, then the occurrence module, and re-lint the changed library.

The Unicode source-caret regression passed after the fix (0.074 seconds). The final occurrence slice passed all 24 selected library, CLI, and editor tests in 0.281 seconds, with no slow test. Combined with the area evidence above, enabled Darkmatter L1 coverage is now 19,456 unique tests, including the added Unicode case. The full Claudine lint recipe and tier audit also passed; its lint recipe runs the existing lifecycle-document facet test guard in addition to Clippy.

The fake inline provider deliberately leaves the document body unchanged. Its existing inline-compose verdict is exit 1 after a single provider launch; the acceptance test preserves that verdict while proving the undefined-value warning still permits dispatch. Compose and sequence warning controls exit 0, and all three dry-run warning controls exit 1 without dispatch.

### Closing checks

The final library lint passed after the Unicode fix. Caller-skill publication passed with the newly built repository `md`: `use-darkmatter` and `use-dmls` were installed, and the published library text retains the literal `Hello {{ nmae }}` example and new occurrence APIs. The repo Darkmatter skill was updated for typed producer attachments and per-snapshot editor occurrence reuse.

The requested scope-calculator command (`git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py`) returned `change_class: package` and packages `claudine`, `claudine-cli`, `darkmatter`, `darkmatter-cli`, `darkmatter-lsp`, and `test-toolkit`. No required area gate was skipped. The extra test-toolkit selection is its lint-only archive-path guard reading changed suite inputs, so run that guard as the final companion check.

The final archive-path companion guard passed both tests (0.781 seconds total; longest 0.373 seconds). `git diff --check` is clean. All source and documentation inventories are recorded in both this log and the plan; the requested keys and handoff were read back through `md get` after editing. The plan has all four Phase 4 tasks checked. No files were staged or committed, and `cargo fmt` was never run.

Phase 4 implementation is complete and ready for Phase 5. No required work, active agent, or subprocess remains pending. Review decisions retain the earlier phases' entries and add the editor protocol exposure and directive-predicate root-check choices. All final enabled tests and lint/companion checks passed; the pre-existing excluded tests and the resolved guard failures are documented above.

## Phase 5

### Scope and verification map

The worktree began with Phase 4 changes already present and unstaged. Preserve
those changes; the file lists for this phase describe only Phase 5 edits. No
formatting, staging, or commits are part of this run. The public classification,
handler, and CLI flag switch remains in Phase 8.

Before implementation, the requirements map to these checks:

- Structured frame: F1/L1 public StatusBlock rendering tests for structured
  headers and bodies, visible-column timestamps at narrow and unlimited widths,
  plain severity, each implemented status color, links, lists, and code. Existing
  default-header tests guard compatibility.
- Timestamp transport: F1/L1 `output::tests::timestamps_follow_the_resolved_environment_and_leave_deliverable_options_unchanged`;
  F2/L1 spawned CLI `user_event_timestamps` tests prove the normal shipped
  undefined-variable template changes only human diagnostics, with unchanged
  Markdown stdout and a parsed data failure with empty stderr.
- Shared presentation: F2/L1 `user_event_presentation` tests cross the actual
  embedded catalog, render tree, terminal, HTML, data, and evidence boundaries.
  Cases cover warning and denied warning severity, fallback, inert supplied
  values, authored excerpts versus supplied sources, rich body structure, fixed
  time offset, and plain/Markdown editor views.
- Gallery: the compiled example uses a fixed occurrence time, offset and width
  and the production catalog/presentation APIs; inspect generated HTML and
  reproduce the artifact. Editor capability tests will verify Markdown/plain
  preference while retaining diagnostic ranges, related locations and severity.

This phase changes renderers and output plumbing, not a configuration loader;
the input robustness matrix does not apply. Final gates run serially after all
implementation agents finish: terminal scope, Darkmatter full L1 and lint, tier
coverage, then targeted direct-consumer tests.

### Implementation progress

The frame and presentation APIs are implemented. `StatusBlock` accepts
structured header nodes and a display timestamp without changing legacy header
defaults. `LogEntry` shares the captured finished event and reuses the existing
evidence builder; data serialization delegates to `UserEvent`. CLI timestamp
transport remains behind the private test-fixture input until the public switch.

DMLS now captures the advertised first supported hover format and exposes
`ClientProfile::user_event_hover` for the prepared view. Two protocol-object
tests cover Markdown-first and plain-first clients, keeping the range and
original diagnostic severity, related location, and event data intact. The
router keeps its legacy hover path as Phase 5 explicitly requires cutover later.
The existing explicit ClientProfile test fixtures were extended with the new
format field.

The deterministic gallery consumes every embedded example plus authored and
supplied sources, the same warning in successful and denied runs, a weekly
classification selecting its parent template, and a real catalog refusal. Its
fallback case intentionally omits required template detail. The gallery prints
the classified handler record as a preview; it does not claim current legacy
`err.*` has already switched. The focused production-compose tests independently
prove the successful and denied outcomes.

Timestamp plumbing is checked off. The scoped command
`just test-slice 'test(/^output::tests::/) | test(/^user_event_timestamps::/) | test(=context_construction_guard::production_source_builds_contexts_only_through_the_builder)'`
passed all 14 tests, none slow. The two CLI regressions use the shipped template
and normal binary invocation. Earlier compile attempts observed unfinished
parallel APIs; no test failures remained after those edits were complete.

The `user_event_presentation` slice passed all six tests (maximum 0.073 s).
The tests are `compose_and_denied_warning_keep_the_same_record_and_authored_evidence`,
`supplied_file_without_authored_position_never_invents_an_excerpt`,
`fixed_offset_uses_the_occurrence_time_only_in_human_headers`,
`admitted_rich_body_keeps_literal_values_and_html_structure`,
`failed_template_keeps_literal_fallback_and_original_severity`, and
`every_event_level_has_an_explicit_plain_label`.
The authored-root test initially expected a column the producer does not prove;
it now checks the established line without inventing a column. A color assertion
was corrected to use this repository's Gray500 palette. Each failed assertion
was rerun alone before the complete slice passed. Neither was load-sensitive.

Entry and gallery are checked off. The additional slice
`just test-slice 'test(/^user_event_gallery::/) | test(/^capabilities::tests::user_event_hover/)'`
passed five tests (maximum 0.093 s): the two gallery tests and three capability
tests (`user_event_hover_respects_markdown_client_preference`,
`user_event_hover_respects_plain_client_preference`, and
`user_event_hover_format_keeps_the_default_without_an_offer`).
The 718-line gallery was generated from the compiled example and matches its
output byte for byte. HTML structure is checked through the actual in-process
fragment renderer, including header/body classes, lists, code, and literal
values. LogEntry trims trailing whitespace using the existing legacy entry's
line treatment.

Structured status frame is checked off. Its 127-test slice passed without slow
tests. After a final fix preserving links in `.header(...).header_timestamp(...)`,
the two exact regressions passed at 0.008 s each. NO_COLOR is explicitly tested
against a truecolor environment with force-color overrides removed, then through
the resolved plain profile; header, severity, body and link contain no escapes.
Legacy frame defaults and margins stay covered by the parity suite.

### Final verification

All implementation agents finished before full gates. Direct changes are in
`biscuit-terminal`, `darkmatter`, `darkmatter-cli`, and `darkmatter-lsp`; the
Darkmatter recipe also covers `zed-dmls-cli`. Consumers of the changed frame
are Darkmatter, the terminal CLI, Claudine, and Simplified Schema's terminal
error adapter. Run those consumers serially, narrowing large dependent suites
to their error/frame paths. Other terminal dependents do not call StatusBlock,
and the new LogEntry API has no other production consumer yet.

- `cd biscuit-terminal && just test`: 4,036 passed, 55 intentionally excluded
  non-L1 tests, no slow tests. `just lint` passed for library and CLI.
- `cd darkmatter && just test`: 19,470 passed, 10 intentionally excluded tests;
  the canonical recorder reports none at or above 5.0 s. Test execution took
  103.747 s (106 s including build). No failures or load-sensitive tests.
- Gallery inspection found that its example-to-facts adapter omitted declared
  sample locations. The generator now retains those positions and a new
  `gallery_catalog_examples_preserve_their_facts_with_a_fixed_clock` guard
  compares every admitted example field, allowing only the fixed observation
  time to differ. Regenerate and rerun this small slice after the full gate;
  production rendering and composition code did not change.

- `cd darkmatter && just lint` passed for Darkmatter, CLI, DMLS, Zed CLI,
  and the Zed WASM extension. No formatter was run.
- `sniff repo package-dependencies darkmatter biscuit-terminal --json` confirmed
  the dependent-package inventory. Source searches narrowed actual changed-symbol
  consumers to the areas above. Use the shared canonical `_test` recipe with
  the area's existing `work-counters,terminal` feature contract for Simplified
  Schema: its area's `test-minimal` recipe ignores filters, while the root's
  single-package feature string is split as package names by `_test_local_all`.
  Reading those recipes establishes the limitation; do not run an unrelated
  full minimal-feature suite or edit the test infrastructure in this phase.

- Final source/artifact slice:
  `just test-slice 'test(/^user_event_gallery::/) | test(/^user_event_presentation::/) | test(/^capabilities::tests::user_event_hover/)'`
  passed all 12 tests (maximum 0.113 s), including the example-facts guard.
- `just check-tier-coverage darkmatter biscuit-terminal`: zero stranded tests.
- `cd darkmatter && just publish-skills`: published `use-darkmatter` and
  `use-dmls` using this worktree's newly built md. The installed library skill
  receives the new canonical presentation section by transclusion.
- The compiled gallery was also run from a new unrelated launch directory:
  byte-identical stdout, empty stderr, and no runtime template directory.
- `git diff --check` passed; generated gallery has no trailing whitespace.

- Claudine dependent check:
  `cd claudine && just test-slice 'test(/^error_renderer_corpus::/) | test(/^render::event_renderer::tests::/) | test(/^sequence_error_blocks::/)'`
  passed all 29 tests, maximum 2.425 s. This includes all twelve original
  corpus cases, ordinary warning output, sequence error frames, and renderer
  multiline handling. Other Claudine tests were outside the changed-symbol
  scope; no full Claudine suite was run.

- Simplified Schema dependent check:
  `BISCUIT_TEST_NARROW='test(/^errors::tests::/)' just _test simplified-schema --features work-counters,terminal`
  passed 22 tests, none at or above 5 s. The initial attempt forwarding `-E`
  through the shared recipe hit its existing shell quoting problem before
  compilation or test execution; passing the same filter through its supported
  environment input resolved it. No test or lint failures remain.

The required gates were run, not skipped. Existing L1 recipe exclusions were
retained (55 terminal tests and 10 Darkmatter tests outside the selected run);
there were no new skips, ignored tests, test retries, raised limits, or slow
tests. Dependent checks deliberately excluded unrelated tests. L2/browser
execution was not needed: this phase's output assertions use the real render
folds and hermetic CLI processes, and the required HTML inspection is in-process.
No terminal or browser window was opened or given focus. No OS-specific code
or path-resolution behavior changed; local evidence is Linux.

All three Phase 5 checklist items are complete. The source/document/skill lists
and cumulative package list were written to both frontmatter blocks and read
back with `md get`; the log handoff replaces the previous message in place.
Earlier review decisions remain intact, and this phase needed no additional
design ruling. No spec-frontmatter properties were requested.

Implementation is complete and ready for review. All commands and agents have
finished. Changes remain in the session worktree, unstaged and uncommitted.

Exact additional test names for review (all L1, compiled by existing declared
unit/L1 targets; presentation's instrumentation feature is enabled in the
package test metadata):

- `status_block_parity::structured_header_preserves_links_and_literal_text`
- `status_block_parity::structured_body_keeps_list_code_and_excerpt`
- `status_block_parity::timestamp_reserves_marker_and_visible_columns`
- `status_block_parity::structured_level_colors_and_plain_profile`
- `status_block_parity::timestamp_preserves_prose_header_links`
- `status_block_parity::no_color_disables_structured_frame_styles_after_profile_resolution`
- `output::tests::timestamps_follow_the_resolved_environment_and_leave_deliverable_options_unchanged`
- `user_event_timestamps::timestamp_opt_in_changes_only_human_entries`
- `user_event_timestamps::timestamps_leave_a_parsed_data_failure_on_stdout_only`
- `user_event_gallery::gallery_matches_the_compiled_example`
- `user_event_gallery::gallery_entries_share_the_frame_and_keep_source_and_policy_evidence`
- `user_event_gallery::gallery_catalog_examples_preserve_their_facts_with_a_fixed_clock`
- `capabilities::tests::user_event_hover_respects_markdown_client_preference`
- `capabilities::tests::user_event_hover_respects_plain_client_preference`
- `capabilities::tests::user_event_hover_format_keeps_the_default_without_an_offer`

The six exact `user_event_presentation` test names and their requirement mapping
are listed above in this Phase 5 section.
