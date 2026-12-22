---
kind: plan
total-phases: 8
created: 2026-12-04
status: planned
phase: 9
agent: claude/sonnet
yolo: 'true'
source_files_during_phase_1:
    - darkmatter/dmls/src/config/mod.rs
    - darkmatter/dmls/src/diagnostics/publisher.rs
    - darkmatter/dmls/src/diagnostics/scheduler.rs
    - darkmatter/dmls/src/overlay/mod.rs
    - darkmatter/dmls/src/providers/mod.rs
    - darkmatter/dmls/src/request_timing.rs
    - darkmatter/dmls/src/router.rs
    - darkmatter/dmls/src/router/logging_tests.rs
    - darkmatter/dmls/src/work_counters.rs
    - darkmatter/dmls/tests/fixtures/formatting/dmls.toml
    - darkmatter/dmls/tests/fixtures/formatting/settings.json
    - darkmatter/dmls/tests/l1/editor_work_counts.rs
    - darkmatter/dmls/tests/l1/lsp_session.rs
    - darkmatter/dmls/tests/l1/main.rs
    - darkmatter/dmls/tests/l1/retired_debounce_setting.rs
    - darkmatter/dmls/tests/l1/workspace_formatting_settings.rs
docs_updated_during_phase_1:
    - darkmatter/dmls/README.md
    - darkmatter/dmls/docs/diagnostics.md
    - darkmatter/dmls/docs/features.md
    - darkmatter/docs/lsp/configuration.md
    - darkmatter/docs/lsp/indexing.md
    - darkmatter/docs/use-skills/use-dmls/configuration.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
    - .claude/skills/darkmatter/dmls.md
packages:
    - darkmatter-lsp
    - sniff
    - simplified-schema
    - biscuit-file
source_files_during_phase_2:
    - darkmatter/dmls/src/inbox.rs
    - darkmatter/dmls/src/lib.rs
    - darkmatter/dmls/src/router.rs
    - darkmatter/dmls/src/router/logging_tests.rs
    - darkmatter/dmls/tests/common/mod.rs
    - darkmatter/dmls/tests/l1/inbox.rs
    - darkmatter/dmls/tests/l1/index_build.rs
    - darkmatter/dmls/tests/l1/index_store_live.rs
    - darkmatter/dmls/tests/l1/main.rs
    - darkmatter/dmls/tests/l1/stdio_subprocess.rs
    - darkmatter/dmls/tests/l1/typed_load_data_editor.rs
docs_updated_during_phase_2:
    - darkmatter/docs/lsp/architecture.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
    - .claude/skills/darkmatter/dmls.md
source_files_during_phase_3:
    - darkmatter/dmls/src/diagnostics/scheduler.rs
    - darkmatter/dmls/src/inbox.rs
    - darkmatter/dmls/src/request_timing.rs
    - darkmatter/dmls/src/router.rs
    - darkmatter/dmls/src/router/logging_tests.rs
    - darkmatter/dmls/src/router/pending_refresh.rs
    - darkmatter/dmls/src/work_counters.rs
    - darkmatter/dmls/tests/common/mod.rs
    - darkmatter/dmls/tests/l1/coalescing.rs
    - darkmatter/dmls/tests/l1/inbox.rs
    - darkmatter/dmls/tests/l1/index_build.rs
    - darkmatter/dmls/tests/l1/index_store_live.rs
    - darkmatter/dmls/tests/l1/main.rs
    - darkmatter/dmls/tests/l1/registry_preparation.rs
    - darkmatter/dmls/tests/l1/schema_slots_editor.rs
    - darkmatter/dmls/tests/l1/searched_candidates.rs
    - darkmatter/dmls/tests/l1/startup_preparation.rs
    - darkmatter/dmls/tests/l1/stdio_subprocess.rs
    - darkmatter/dmls/tests/l1/typed_list_editor.rs
    - darkmatter/dmls/tests/l1/typed_load_data_editor.rs
    - darkmatter/dmls/tests/l1/undeclared_member.rs
    - darkmatter/dmls/tests/l1/validation_timing_log.rs
    - darkmatter/dmls/tests/l1/workspace_file_list.rs
docs_updated_during_phase_3:
    - darkmatter/docs/lsp/architecture.md
    - darkmatter/docs/lsp/indexing.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
    - .claude/skills/darkmatter/dmls.md
source_files_during_phase_4:
    - darkmatter/dmls/src/graph/facts.rs
    - darkmatter/dmls/src/graph/invalidate.rs
    - darkmatter/dmls/src/graph/mod.rs
    - darkmatter/dmls/src/overlay/hosts.rs
    - darkmatter/dmls/src/overlay/mod.rs
    - darkmatter/dmls/src/overlay/registry.rs
    - darkmatter/dmls/src/overlay/yaml_contract.rs
    - darkmatter/dmls/src/router.rs
    - darkmatter/dmls/src/router/pending_refresh.rs
    - darkmatter/dmls/src/router/logging_tests.rs
    - darkmatter/dmls/src/slot_jobs.rs
    - darkmatter/dmls/tests/common/mod.rs
    - darkmatter/dmls/tests/l1/affected_refresh.rs
    - darkmatter/dmls/tests/l1/claudine_schema_discovery.rs
    - darkmatter/dmls/tests/l1/lsp_session.rs
    - darkmatter/dmls/tests/l1/main.rs
    - darkmatter/dmls/tests/l1/workspace_file_list.rs
docs_updated_during_phase_4:
    - darkmatter/docs/lsp/architecture.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
    - .claude/skills/darkmatter/dmls.md
source_files_during_phase_5:
    - darkmatter/dmls/src/overlay/mod.rs
    - darkmatter/dmls/src/overlay/registry.rs
    - darkmatter/dmls/src/overlay/yaml_contract.rs
    - darkmatter/dmls/src/router.rs
    - darkmatter/dmls/src/router/analysis_memo.rs
    - darkmatter/dmls/src/router/logging_tests.rs
    - darkmatter/dmls/src/validation_timing.rs
    - darkmatter/dmls/tests/l1/analysis_reuse.rs
    - darkmatter/dmls/tests/l1/editor_work_counts.rs
    - darkmatter/dmls/tests/l1/main.rs
    - darkmatter/dmls/tests/l1/recursive_schema_editor.rs
    - darkmatter/dmls/tests/l1/validation_timing_log.rs
docs_updated_during_phase_5:
    - darkmatter/docs/lsp/architecture.md
    - darkmatter/docs/lsp/indexing.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
    - .claude/skills/darkmatter/dmls.md
source_files_during_phase_6:
    - biscuit-file/lib/src/file_reference/mod.rs
    - biscuit-file/lib/tests/l1/detailed_resolution.rs
    - darkmatter/dmls/src/context.rs
    - darkmatter/dmls/src/overlay/mod.rs
    - darkmatter/dmls/src/overlay/yaml_contract.rs
    - darkmatter/dmls/src/router.rs
    - darkmatter/dmls/src/workspace/watch.rs
    - darkmatter/dmls/tests/l1/generation_reads.rs
    - darkmatter/dmls/tests/l1/referenced_targets.rs
    - darkmatter/dmls/tests/l1/repository_contexts.rs
    - darkmatter/dmls/tests/l1/workspace_file_list.rs
    - simplified-schema/lib/src/resolve.rs
    - simplified-schema/lib/src/resolve/buffers.rs
    - simplified-schema/lib/src/resolve/searched_tests.rs
    - simplified-schema/lib/src/resolve/select.rs
    - sniff/lib/src/filesystem/repo/detection.rs
    - sniff/lib/src/filesystem/repo/mod.rs
    - sniff/lib/src/filesystem/repo/nested.rs
    - sniff/lib/src/filesystem/repo/polyglot.rs
    - sniff/lib/src/filesystem/repo/discovery_inputs.rs
docs_updated_during_phase_6:
    - biscuit-file/docs/topics/file-references.md
    - darkmatter/docs/lsp/architecture.md
    - darkmatter/docs/lsp/configuration.md
    - darkmatter/docs/lsp/features.md
    - darkmatter/docs/lsp/indexing.md
    - simplified-schema/docs/topics/selecting-schema-files.md
    - sniff/docs/sniff-library-architecture.md
docs_created_during_phase_6: []
skills_files_updated_during_phase_6:
    - .claude/skills/biscuit-file/references/file-references.md
    - .claude/skills/darkmatter/dmls.md
    - .claude/skills/sniff/remote-and-repository.md
source_files_during_phase_7:
    - darkmatter/dmls/src/overlay/analysis.rs
    - darkmatter/dmls/src/overlay/event_views.rs
    - darkmatter/dmls/src/overlay/hosts.rs
    - darkmatter/dmls/src/overlay/mod.rs
    - darkmatter/dmls/src/overlay/schema.rs
    - darkmatter/dmls/src/overlay/yaml_contract.rs
    - darkmatter/dmls/src/overlay/yaml_document.rs
    - darkmatter/dmls/src/registry_jobs.rs
    - darkmatter/dmls/src/router.rs
    - darkmatter/dmls/src/router/analysis_memo.rs
    - darkmatter/dmls/src/work_counters.rs
    - darkmatter/dmls/tests/common/mod.rs
    - darkmatter/dmls/tests/l1/host_presentations.rs
    - darkmatter/dmls/tests/l1/main.rs
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/dmls/tests/l1/registered_yaml_kinds.rs
docs_updated_during_phase_7:
    - darkmatter/docs/lsp/architecture.md
    - darkmatter/docs/lsp/indexing.md
docs_created_during_phase_7: []
skills_files_updated_during_phase_7:
    - .claude/skills/darkmatter/dmls.md
source_files_during_phase_8:
    - darkmatter/dmls/src/registry_jobs.rs
    - darkmatter/dmls/src/router.rs
    - darkmatter/dmls/tests/common/mod.rs
    - darkmatter/dmls/tests/l1/claudine_editor_parity.rs
    - darkmatter/dmls/tests/l1/claudine_schema_discovery.rs
    - darkmatter/dmls/tests/l1/claudine_schema_key_parity.rs
    - darkmatter/dmls/tests/l1/current_member_diagnostics.rs
    - darkmatter/dmls/tests/l1/host_presentations.rs
    - darkmatter/dmls/tests/l1/main.rs
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/dmls/tests/l1/work_amount.rs
docs_updated_during_phase_8:
    - darkmatter/dmls/README.md
    - darkmatter/dmls/docs/diagnostics.md
    - darkmatter/dmls/docs/file-references.md
    - darkmatter/dmls/docs/hover.md
    - darkmatter/docs/lsp/architecture.md
    - darkmatter/docs/lsp/indexing.md
    - darkmatter/docs/topics/schemas/dmls-schema-support.md
    - darkmatter/docs/use-skills/use-dmls/SKILL.md
    - darkmatter/docs/use-skills/use-dmls/features.md
    - darkmatter/docs/use-skills/use-dmls/schemas.md
docs_created_during_phase_8: []
skills_files_updated_during_phase_8:
    - .claude/skills/darkmatter/dmls.md
    - .claude/skills/darkmatter/testing.md
source-code:
    - biscuit-file/lib/src/file_reference/mod.rs
    - biscuit-file/lib/tests/l1/detailed_resolution.rs
    - darkmatter/dmls/src/config/mod.rs
    - darkmatter/dmls/src/context.rs
    - darkmatter/dmls/src/diagnostics/publisher.rs
    - darkmatter/dmls/src/diagnostics/scheduler.rs
    - darkmatter/dmls/src/graph/facts.rs
    - darkmatter/dmls/src/graph/invalidate.rs
    - darkmatter/dmls/src/graph/mod.rs
    - darkmatter/dmls/src/inbox.rs
    - darkmatter/dmls/src/lib.rs
    - darkmatter/dmls/src/overlay/analysis.rs
    - darkmatter/dmls/src/overlay/event_views.rs
    - darkmatter/dmls/src/overlay/hosts.rs
    - darkmatter/dmls/src/overlay/mod.rs
    - darkmatter/dmls/src/overlay/registry.rs
    - darkmatter/dmls/src/overlay/schema.rs
    - darkmatter/dmls/src/overlay/yaml_contract.rs
    - darkmatter/dmls/src/overlay/yaml_document.rs
    - darkmatter/dmls/src/providers/mod.rs
    - darkmatter/dmls/src/registry_jobs.rs
    - darkmatter/dmls/src/request_timing.rs
    - darkmatter/dmls/src/router.rs
    - darkmatter/dmls/src/router/analysis_memo.rs
    - darkmatter/dmls/src/router/logging_tests.rs
    - darkmatter/dmls/src/router/pending_refresh.rs
    - darkmatter/dmls/src/slot_jobs.rs
    - darkmatter/dmls/src/validation_timing.rs
    - darkmatter/dmls/src/work_counters.rs
    - darkmatter/dmls/src/workspace/watch.rs
    - darkmatter/dmls/tests/common/mod.rs
    - darkmatter/dmls/tests/fixtures/formatting/dmls.toml
    - darkmatter/dmls/tests/fixtures/formatting/settings.json
    - darkmatter/dmls/tests/l1/affected_refresh.rs
    - darkmatter/dmls/tests/l1/analysis_reuse.rs
    - darkmatter/dmls/tests/l1/claudine_editor_parity.rs
    - darkmatter/dmls/tests/l1/claudine_schema_discovery.rs
    - darkmatter/dmls/tests/l1/claudine_schema_key_parity.rs
    - darkmatter/dmls/tests/l1/coalescing.rs
    - darkmatter/dmls/tests/l1/current_member_diagnostics.rs
    - darkmatter/dmls/tests/l1/editor_work_counts.rs
    - darkmatter/dmls/tests/l1/generation_reads.rs
    - darkmatter/dmls/tests/l1/host_presentations.rs
    - darkmatter/dmls/tests/l1/inbox.rs
    - darkmatter/dmls/tests/l1/index_build.rs
    - darkmatter/dmls/tests/l1/index_store_live.rs
    - darkmatter/dmls/tests/l1/lsp_session.rs
    - darkmatter/dmls/tests/l1/main.rs
    - darkmatter/dmls/tests/l1/recursive_schema_editor.rs
    - darkmatter/dmls/tests/l1/referenced_targets.rs
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/dmls/tests/l1/registered_yaml_kinds.rs
    - darkmatter/dmls/tests/l1/registry_preparation.rs
    - darkmatter/dmls/tests/l1/repository_contexts.rs
    - darkmatter/dmls/tests/l1/retired_debounce_setting.rs
    - darkmatter/dmls/tests/l1/schema_slots_editor.rs
    - darkmatter/dmls/tests/l1/searched_candidates.rs
    - darkmatter/dmls/tests/l1/startup_preparation.rs
    - darkmatter/dmls/tests/l1/stdio_subprocess.rs
    - darkmatter/dmls/tests/l1/typed_list_editor.rs
    - darkmatter/dmls/tests/l1/typed_load_data_editor.rs
    - darkmatter/dmls/tests/l1/undeclared_member.rs
    - darkmatter/dmls/tests/l1/validation_timing_log.rs
    - darkmatter/dmls/tests/l1/work_amount.rs
    - darkmatter/dmls/tests/l1/workspace_file_list.rs
    - darkmatter/dmls/tests/l1/workspace_formatting_settings.rs
    - simplified-schema/lib/src/resolve.rs
    - simplified-schema/lib/src/resolve/buffers.rs
    - simplified-schema/lib/src/resolve/searched_tests.rs
    - simplified-schema/lib/src/resolve/select.rs
    - sniff/lib/src/filesystem/repo/detection.rs
    - sniff/lib/src/filesystem/repo/discovery_inputs.rs
    - sniff/lib/src/filesystem/repo/mod.rs
    - sniff/lib/src/filesystem/repo/nested.rs
    - sniff/lib/src/filesystem/repo/polyglot.rs
documentation:
    - biscuit-file/docs/topics/file-references.md
    - darkmatter/dmls/README.md
    - darkmatter/dmls/docs/diagnostics.md
    - darkmatter/dmls/docs/features.md
    - darkmatter/dmls/docs/file-references.md
    - darkmatter/dmls/docs/hover.md
    - darkmatter/docs/lsp/architecture.md
    - darkmatter/docs/lsp/configuration.md
    - darkmatter/docs/lsp/features.md
    - darkmatter/docs/lsp/indexing.md
    - darkmatter/docs/topics/schemas/dmls-schema-support.md
    - darkmatter/docs/use-skills/use-dmls/SKILL.md
    - darkmatter/docs/use-skills/use-dmls/configuration.md
    - darkmatter/docs/use-skills/use-dmls/features.md
    - darkmatter/docs/use-skills/use-dmls/schemas.md
    - simplified-schema/docs/topics/selecting-schema-files.md
    - sniff/docs/sniff-library-architecture.md
completed-phase: 8
implemented: true
---

# DMLS performance, part 2: implementation plan

Implements [the specification](./spec.md).

## Summary and Definition of Done

### The work

DMLS repeats editor work today. This plan makes each piece happen once.

| # | Change | Main files |
| - | ------ | ---------- |
| 1 | Remove the ineffective `diagnostics.debounce_ms` setting; add work counters and an `index_ms` log stage | `darkmatter/dmls/src/{config/mod.rs, diagnostics/scheduler.rs, work_counters.rs, request_timing.rs}` |
| 2 | Read ahead from the transport through a bounded inbox; see cancellations early; own shutdown and exit | new `darkmatter/dmls/src/inbox.rs`, `router.rs`, `tests/common/mod.rs` |
| 3 | Coalesce edits and publish at idle, or after 500 ms; add a correlated test barrier | `router.rs`, `lib.rs`, `tests/common/mod.rs` |
| 4 | Refresh only the open documents a change can affect; invalidate schema caches by reported path | `router.rs`, new `graph/facts.rs`, `overlay/{mod.rs, yaml_contract.rs, registry.rs}`, `slot_jobs.rs` |
| 5 | Reuse the overlay and provider diagnostics per open instance | new `darkmatter/dmls/src/router/analysis_memo.rs`, `router.rs`, `overlay/mod.rs` |
| 6 | Drop repository contexts only for discovery inputs, with Sniff owning that set | new `sniff/lib/src/filesystem/repo/discovery_inputs.rs`, `dmls/src/{context.rs, workspace/watch.rs, router.rs}` |
| 7 | Prepare a host's editor presentation as a second, lowest-priority worker job | `overlay/{hosts.rs, mod.rs, yaml_contract.rs, yaml_document.rs}`, `registry_jobs.rs` |
| 8 | Prove the amount of work with counters; update docs and skills; run the full suites | tests, `docs/`, skills |

### Definition of done

- Every row of the spec's counter table passes as a Level 1 test after a
  matching barrier:
    - one body edit with an unrelated document open gives one overlay build, one
      publish for the edited document, no context build, and no unrelated schema
      assembly;
    - five ordinary requests in that state give no further overlay builds or
      provider diagnostics runs;
    - 20 changes staged before dispatch give at most two refresh batches, with
      the final version published;
    - an unrelated watched Markdown update gives no context builds, overlay
      builds, or publishes.
- Spec requirements 1–8 each have at least one passing test named in the phase
  that implements it.
- Both closer-match tests in `tests/l1/generation_reads.rs` pass with a stable
  context generation, and so does the new removal-of-winner case.
- `diagnostics.debounce_ms` appears in no supported configuration type, example,
  fixture meant as supported, or documentation page, and old settings that carry
  it still load.
- `just test` and `just lint` pass from `darkmatter/` and from `sniff/`;
  `just test-l2` passes from `darkmatter/` for the DMLS targets it runs.
- The editor guide, the provider diagnostics reference, DMLS docs, Sniff docs,
  the `darkmatter`, `sniff`, and `use-dmls` skills describe the new behavior, and
  `just publish-skills` has run from `darkmatter/`.
- The spec's timing estimates are **not** acceptance criteria. No wall-clock
  check is added.

### Dependency order

```mermaid
flowchart LR
    P1[1 Foundations] --> P2[2 Inbox]
    P2 --> P3[3 Coalescing]
    P3 --> P4[4 Affected refresh]
    P4 --> P5[5 Analysis reuse]
    P4 --> P6[6 Discovery inputs]
    P5 --> P7[7 Host presentation]
    P6 --> P7
    P7 --> P8[8 Verification and docs]
```

Phases run in number order. Phase 6 depends on Phase 4 but not on Phase 5.

### Refresh record

This plan was written on 2026-12-04. Two fixes are implemented before it, in
this order: `2026-12-05-event-templates-own-their-messages`, then
`2026-12-04-dmls-hot-paths`.

- **2026-12-06, for event-templates.** Refreshed while that fix was in its
  Phase 4, against a tree holding its Phases 1–3. Of the DMLS files this plan
  edits, that fix had changed only `overlay/mod.rs`, `overlay/analysis.rs`,
  `workspace/documents.rs`, and `tests/common/mod.rs`, each by a small
  addition; the router, inbox, slot, registry, context, watch, and
  configuration code this plan's rules cite was untouched. Changes made:
    - R3 states the implementation order instead of a possible overlap.
    - R18 notes the `assert_claimed` helper that fix added to
      `tests/common/mod.rs`.
    - R22 says why an event-template document records no read.
    - New R29a keeps a classified diagnostic's captured evidence with the
      snapshot that produced it when analysis is reused, with a test in
      Phase 5.
    - Phase 3 "Migrate fixtures" collects the failing tests again, since that
      fix added DMLS tests after the spec counted ten.
- **After `2026-12-04-dmls-hot-paths`.** Done; see "Refreshed on 2026-12-10
  after dmls-hot-paths" below. Phase 1 can start.

### Refreshed on 2026-12-08 after event-templates closed

`2026-12-05-event-templates-own-their-messages` is finished.
`2026-12-04-dmls-hot-paths` is still not implemented, so the pending entry
above stands and this refresh predicts nothing about it. Every file, symbol,
test, and recipe this plan cites was checked in the tree of 2026-12-08. Since
the 2026-12-06 refresh, the router, configuration, scheduler, inbox-related,
slot, registry-queue, context, watch, host, and fixture code, and all of
Sniff, are unchanged. What the refresh changed:

| Change in the tree | Effect on this plan |
| --- | --- |
| A finding with an authored line now retains the text of the snapshot it was cut from: `DocumentEvents::source` holds the `Arc<str>`, and `DocumentContext::excerpt_at` anchors the excerpt to it | R29a says so. The rule and its Phase 5 test are unchanged; a reused finding's excerpt cannot follow a later text |
| `tests/l1/located_diagnostic_guard.rs` scans `dmls/src` for every construction of `DiagnosticSource` with a line, `EventLocation`, and `WarningLocation`, and fails on one its entry table does not list | R29a tells the implementer to construct none and to update the entry table if a listed item moves. Phase 3 "Migrate fixtures" notes that it is a source scan, not a session test |
| `tests/l1/registered_error_codes.rs` has existed since 2026-11-30; `2026-12-04-dmls-hot-paths` extends it and does not create it | Phase 3 "Migrate fixtures" says so |
| `StartupHooks` and `StartupEvent` are defined in `router.rs`; `lib.rs` only re-exports them (true since before this plan was written) | The Phase 2 "Test messages" and Phase 7 "Presentation lane" tasks name `router.rs` |
| `darkmatter/docs/lsp/indexing.md` repeats the "debounced diagnostics publishing" wording of the `request_timing.rs` module doc, and the Phase 1 list did not name it (also true before this plan was written) | Phase 1 "Remove debounce" lists it |
| The worktree no longer holds several hundred uncommitted files | R1 states the rule without the count |

Checked and left as written: nothing in this plan names the embedded detail
accessor. It is `user_events::catalog::embedded_detail`, which exists today,
and `2026-12-04-dmls-hot-paths` changes its return type; this plan adds no
reader of it. Commit `d8db9f810` (shared default plans for inline schemas)
touches only `darkmatter/lib/src/markdown/schemas/` and no cache, key, or
counter this plan uses.

### Refreshed on 2026-12-10 after dmls-hot-paths

`2026-12-04-dmls-hot-paths` is implemented, so the pending entry of the two
refreshes above is closed. Every file, symbol, and test this plan cites was
checked in that tree. The router, inbox-related, slot, registry-queue,
context, watch, host, configuration, fixture, and Sniff code has not changed
since 2026-12-08. What the refresh changed:

| Finding | Effect on this plan |
| --- | --- |
| `KnownCodes` holds one process-wide, immutable table per built-in host. A host whose registration declares sequence-state errors, and every external host, still gets a table built each time its `HostView` is selected | New R28a: no table enters the stamp, every cached view may hold one, and R38 projects a retained view instead of selecting it again |
| That fix added `registered_error_codes::cold_sessions`. Today the whole host presentation runs before its first diagnostics, so its zero counts cover it. Once R35 defers the job, the test could shut down first, R36 would clear the lane, and the counts would prove nothing | New R18a; R39 now extends `flush_server`; Phase 3 "Migrate fixtures" and Phase 7 "Presentation tests" name the tests |
| `LspFixture::flush_server_with` drains the observer channel and discards what it reads, and `StartupEvent` is `Copy` (both true before this plan was written) | R18a says which events a drain may discard; R17's "Test messages" task says the `String` method ends `Copy` |
| The library gained `Work::{UserEventDetailPreparation, UserEventFullPreparation, UserEventFactsPreparation, HtmlReferenceParse}`; `dmls::work_counters::WorkCounts` gained nothing, and `each_helper_counts_its_own_work` still lists its 17 fields | No collision. New R7a separates the two counter sets and places `host_presentations` |
| `with_def_at_path` lends a definition to one caller, `frontmatter_authoring`, which keeps only owned facts | None: no step here reads or caches a leaf definition |
| Detail schemas are not shared between templates (that fix's census found 6 repeats in 158), and the HTML scan is one pulldown-cmark pass | None, beyond R3 saying so. Neither changes what this plan counts or caches |
| `has_workspace_marker` lists `yarn.lock`, which R31 excludes (true before this plan was written) | The Phase 6 "Sniff inputs" test excepts it. R30 and R31 are unchanged |
| `just publish-skills` rebuilds `target/debug/md` without the test features, which breaks CLI tests running beside it | Phase 8 runs "Final validation" after "Publish skills" |
| That fix added text to `.claude/skills/darkmatter/dmls.md` and `darkmatter/docs/lsp/indexing.md` | The Phase 8 documentation tasks name it |

No finding conflicts with an author ruling.

## Phase 1: Foundations

### Necessary Rules

Every rule below is settled. Locate code by symbol name; line numbers move.

#### Working rules

- **R1. Preserve the worktree.** `feat/fix-sequence` can hold uncommitted
  files from other sessions, including DMLS sources this plan edits. Never
  revert, restore, stash, or checkout them. Never commit. Never run
  `cargo fmt`. Never create a branch or worktree. Evidence: repo `CLAUDE.md`.
- **R2. Commands.** Iterate with `just test-slice '<filterset>'` from
  `darkmatter/`; finish each phase with `just test` and `just lint` there. Sniff
  work uses `just test` and `just lint` from `sniff/`. Never `cargo test`.
- **R3. Part 1 comes first.** `2026-12-04-dmls-hot-paths` is implemented. In
  DMLS it changed `overlay/error_codes.rs`, `overlay/schema.rs`,
  `tests/l1/registered_error_codes.rs`, and `tests/l1/user_event_occurrences.rs`;
  in the Darkmatter library, the work counters, the embedded detail cache, and
  the HTML reference scan. It did not build schema sharing between templates.
  Build on that code; do not restore what it replaced. This plan adds only its
  own counters and none for the embedded user-event catalog, which the spec
  assigns to part 1 and `registered_error_codes::cold_sessions` already
  counts. The refresh record above lists what that fix changed in this plan.
- **R4. All platforms.** Compare watcher, buffer, and recorded paths through
  `SourceBuffers::key` (already used by `SlotSnapshots::invalidate_paths` and
  `YamlContracts::invalidate_paths`) and the router's existing path identity
  helpers. Never compare URI strings or raw spellings. Tests build paths with
  `Path::join`, never `/` literals.

#### Configuration and observability

- **R5. Delete the setting.** Remove `DiagnosticsConfig`, `DmlsConfig::diagnostics`,
  `DiagnosticsScheduler`'s `debounce` field and `debounce()` accessor, and the
  debounce wording in the `scheduler.rs` and `request_timing.rs` module docs.
  `DiagnosticsConfig` has no other field, and the config structs use
  `#[serde(default)]` without `deny_unknown_fields`, so a leftover `[diagnostics]`
  table of any shape is ignored. `HostRegistrations`' settle window
  (`REGISTRATION_SETTLE`) is untouched. No `.dmls.toml` JSON schema file exists in
  the repository (`git grep` at planning time).
- **R6. Test canary.** Tests that used `debounce_ms` to prove layering
  (`config/mod.rs` tests, `router.rs` `semantic_tokens_refresh_needed` test,
  `tests/l1/workspace_formatting_settings.rs`, `tests/l1/lsp_session.rs`,
  `tests/fixtures/formatting/{dmls.toml,settings.json}`) switch to
  `schema.slow_validation_ms` (default 200, same numeric type).
- **R7. Four new counters** in `dmls::work_counters::WorkCounts`:
  `overlay_builds` (recorded in the one `OverlayState` build entry point that
  `with_document_over` reaches, `for_document_timed`), `provider_diagnostic_runs`
  (recorded inside the provider registry's `diagnostics` call, so refresh, hover,
  and code action all count), `refresh_batches` (one per pending-refresh flush;
  before Phase 3, one per `refresh_all_diagnostics` and per
  `refresh_diagnostics` call made outside it), and `publishes` (recorded in
  `diagnostics/publisher.rs`, the one `publishDiagnostics` sender).
  `since`, `plus`, `work_counts`, and the `each_helper_counts_its_own_work` test
  list every new field.
- **R7a. Two counter sets.** `dmls::work_counters::WorkCounts` (`work_counts()`)
  counts DMLS work; `darkmatter::work_counters::Work` (`snapshot()`) counts
  library work, including the `UserEvent*` kinds and `HtmlReferenceParse`. Add
  this plan's counters to the first only. `host_presentations` (R39) is a free
  function in the same file, like `host_loads`, and not a `WorkCounts` field,
  so R7's four fields are the only additions to `since`, `plus`,
  `work_counts`, and `each_helper_counts_its_own_work`.
- **R8. `index_ms`.** Add `Stage::IndexBuild` to `request_timing.rs` (`Stage::ALL`
  grows to five) logged as `index_ms`. It times `index_buffer` plus
  `note_schema_buffer` in the message path that runs them. From Phase 3, indexing
  done while dispatching a message is recorded on that message; indexing done by
  an idle or 500 ms flush is logged on a separate batch completion event with
  `message = "diagnostics batch"`, `index_ms`, and `documents`. One edit's
  indexing is timed once.

#### Inbox and ordering

- **R9. Inbox shape.** New `src/inbox.rs`: a pump thread `dmls-inbox` receives
  from a clone of `Connection::receiver` and sends into a bounded crossbeam
  channel. The router drains it with `try_recv` into its own
  `admitted: VecDeque<Message>` only while `admitted.len() < INBOX_CAPACITY`.
  `INBOX_CAPACITY = 32`, one constant. Total read-ahead is therefore at most 65
  messages, after which the transport blocks as it does today. Evidence:
  `lsp-server` 0.8.0 `stdio.rs` uses `bounded::<Message>(0)`.
- **R10. Pump lifetime.** The pump `select!`s on a stop channel around both its
  receive and its send, so it can always be joined. It exits after forwarding an
  `exit` notification (the stdio reader stops there too), when the transport
  disconnects (dropping its sender so the router sees disconnect), or on stop.
  `Router` owns the handle and stops and joins it on every exit from `run`.
  `run_server`'s initialize handshake keeps reading `connection.receiver`
  directly; the pump starts inside `Router::run`, and nothing in the router reads
  `connection.receiver` after that.
- **R11. Router owns shutdown.** Replace `Connection::handle_shutdown`, which
  reads the transport directly and would miss an already admitted `exit`. Keep
  its behavior: after the existing `abandon_index_build` and
  `abandon_registry_waiters` answers, send the null shutdown result, then wait up
  to 30 s on the inbox for the next message; `exit` or disconnect ends cleanly as
  today, any other message is the same protocol error `handle_shutdown` returns.
  An `exit` without `shutdown` still yields `ExitWithoutShutdown`.
- **R12. Cancellation.** Before dispatching a request, and before resuming a
  parked one (`proceed` and `answer_request`), the router fills `admitted` and
  looks for `$/cancelRequest` notifications naming that request id. It removes
  them (consumed once), records them in `CancelLedger`, and answers
  `RequestCanceled` through the existing path, before any prerequisite (index
  build, registry need) or provider. A cancel for a request not yet reached stays
  in the queue and is processed in order. Seeing a later `didChange` never cancels
  or alters a request.

#### Coalescing and publication

- **R13. Commit point.** `didChange` only applies full text to `documents`,
  records the URI as unindexed, and marks a refresh pending.
  `commit_edits()` runs `note_schema_buffer` and `index_buffer` for each
  unindexed URI with its newest text. It runs before dispatching anything except
  `textDocument/didChange` and `$/cancelRequest`: every request, every other
  notification, every response, every `Internal` event, every timer, and every
  flush. `shutdown` and `exit` are the exceptions: they discard pending work.
- **R14. One pending set.** All refresh causes add to one
  `PendingRefresh { all: bool, documents: ordered set, since: Option<Instant> }`.
  No handler publishes open-buffer diagnostics directly except a close
  (closed-file diagnostics publish immediately, and the closed instance leaves
  the set).
- **R15. Flush rule.** After handling each message or event, and before taking the
  next one, the router fills `admitted` and flushes when the set is non-empty and
  either `admitted` is empty or `now - since >= MAX_PENDING_REFRESH_WAIT`.
  `MAX_PENDING_REFRESH_WAIT = 500 ms`, one constant, measured on
  `ServerState::clock`. A flush runs `commit_edits`, refreshes the set through the
  existing `refresh_diagnostics` queue (or `refresh_all_diagnostics` when `all`),
  runs `publish_trigger_transitions`, then `after_message` (slot jobs and watch
  sync). Documents parked on a registry stay with the existing
  `PendingRegistries` refresh.
- **R16. Shutdown suppresses publication.** Processing `shutdown`, `exit`, or
  disconnect drops the pending set without publishing.
- **R17. Test messages.** The router honors two notifications only when
  `StartupHooks::observer` is set; otherwise they are unknown notifications.
  `dmls/test/barrier {token}`: commits, flushes the pending set regardless of
  queued messages, runs `after_message`, then sends
  `StartupEvent::Barrier(token)`. `dmls/test/hold {}`: only when
  `StartupHooks::inbox_gate` is set, dispatch blocks on one gate message. While
  that gate is set the pump sends `StartupEvent::InboxAdmitted { method }` per
  forwarded message. Neither notification advances the state counter, and hold
  does not commit edits.
- **R18. Fixture waits.** `LspFixture::barrier()` sends a fresh token and waits for
  that exact token, buffering publications. `round_trip` stays unchanged.
  `flush_server` and `flush_server_with` keep their registry waits and end with
  `barrier()`. Tests that hold a worker gate keep their present wait boundaries.
  Any helper that used a request response as proof that a change had published
  (`latest*` and `settle*` helpers in `tests/l1/`) uses `barrier()` instead.
  Parse-count tests use `barrier()`, never `workspace/symbol`.
  `tests/common/mod.rs` also holds `assert_claimed`, which checks a published
  event against its producer's contract; leave it as it is.
- **R18a. Waits must leave the cold-open proof intact.**
  `registered_error_codes::cold_sessions` proves that opening, editing,
  completing, closing, and reopening a document with no published event
  prepares no user-event template: `UserEventFullPreparation` and
  `UserEventFactsPreparation` are zero for the whole process, and after the
  first completion `UserEventDetailPreparation` adds nothing.
    - Both tests keep those assertions and keep taking their first `snapshot()`
      before any fixture exists. Their `published` helper calls
      `flush_server`, so it reaches R18's barrier with no change. It must stay
      a barrier wait: between a close and the reopened version's publish, the
      newest buffered diagnostics are the close's.
    - From Phase 7, `a_typed_failure_handler_prepares_no_event_template` also
      waits for the presentation job before `shutdown`, then asserts
      `host_presentations() > 0` beside the zero counts. Without that control
      a cleared or unstarted job passes unseen.
      `a_clean_markdown_document_prepares_no_event_template` registers no
      host, so it queues no presentation and asserts
      `host_presentations() == 0`.
    - `user_event_occurrences::authored_typo_keeps_legacy_range_and_prepares_passive_shipped_message`
      asserts exactly one full preparation. Coalescing and reuse must leave it
      at one.
    - `flush_server_with`'s drain of the observer channel keeps only job
      counts and discards every other event. A drain may discard a stale
      `Barrier`, but a test must not wait for a `PresentationPrepared` after a
      flush that may have consumed it: wait on the outstanding count (R39).

#### Affected documents

- **R19. One computation.** `didOpen`, committed edits, `didClose`, and watched
  changes all go through `affected_documents(batch)`, which snapshots graph facts
  for every open document before the batch, applies it, and returns the
  deduplicated union of R20–R25.
- **R20. The edited or opened document**, including untitled buffers.
- **R21. Graph facts.** New `graph/facts.rs`: a per-document `u64` computed from
  the graph snapshot alone (no filesystem), hashed with `biscuit-hash`, covering:
  for each link, the edge target (path and whether the fragment heading exists);
  for each wiki link, its stored `WikiResolution` with candidate paths and target
  heading slugs; `portability_twins` paths; for each `UsesFile` and `Transcludes`
  edge, the target path; the `(path, source hash)` of every document in the
  outgoing transclusion closure; and the `transclusion_cycle` member paths.
  Never hash `DocumentId` or `NodeId` values. A document whose facts differ
  between the two snapshots is affected. This covers broken and restored anchors,
  new wiki ambiguity, transitive includers, and appearing or disappearing cycles,
  which `dependents_of` misses (`graph/invalidate.rs`).
- **R22. Recorded reads.** `OverlayState::invalidate_inputs(changes)` covers the
  Markdown schema cache (`CachedSchema.deps/probes/searched`), the standalone
  cache (`CachedStandalone.deps/probes`), `YamlContracts` entries, and a new
  per-document set of schema reads observed by wrapping the provider diagnostics
  call in `simplified_schema::resolve::observed::collect`. It returns the owning
  documents. For a **disk report** of path `P`: a recorded dependency at `P` is
  stale when its content hash differs; otherwise an entry with a probe or search
  at `P` or below it is stale unconditionally. For a **buffer change**, keep the
  presence and hash comparison against the open buffers. A failed `YamlContracts`
  entry stays stale on any path (`affected`'s existing conservative rule). A
  stale schema or standalone entry is removed and a per-URI input epoch is mixed
  into its cache key, so every cache keyed on that key renews too. An open
  user-event template (`user-events/**/event.md`) adds no recorded read: its
  findings come from `PreparedTemplate::parse` over its own buffer and from
  data compiled into the server, so only R20 and a stale trigger registry
  (R25) refresh it.
- **R22 evidence (the memo the spike did not find).** `OverlayState::schema_for`
  stamps each `searched` location's presence **after** assembly
  (`yaml_document::present` over `observed.searched`). A closer file created
  during preparation is stamped present, so every later check matches and the
  farther file is kept until the context generation changes. This is exactly
  what `a_reported_closer_match_*` creates. Removing the entry on a report that
  names a probed location fixes it without a context rebuild.
- **R23. Slots.** `SlotSnapshots::invalidate_paths` and `recheck_stats` return the
  owning document paths instead of `bool`. A result installed as `Installed` or
  `Outdated` refreshes its owner only; `expire_observations` refreshes the owners
  of expired observations. In-flight reads are covered by `install_checked`'s
  `Outdated`. Grants and permission checks are unchanged.
- **R24. Sequence recipients.** Keep the `refresh_diagnostics` follow-up queue. A
  close adds every target recorded in `sequence_sources` for the closing URI to
  the affected set before clearing the record.
- **R25. Refresh all** (`PendingRefresh::all`) for exactly these:
    - a configuration change or reload, an ignore-file or `.dmls.toml` change;
    - startup file-list install and `finish_startup`;
    - `rescan_workspace` and the client-without-watches save fallback
      (`invalidate_unwatched_inputs`, `recheck_dependencies`);
    - a repository context drop;
    - a trigger registry or host registration marked stale by the change
      (`triggers.set_buffer` / `triggers.invalidate_paths` return whether any
      scope went stale), and a host reload timer;
    - grant and refresh `executeCommand`s;
    - an **existence change**: a watched `Created` for a path the index does not
      already hold as present, a watched `Deleted` for a path that no longer
      exists, or a `didOpen`/`didClose` of a `file:` URI with no file on disk.
      Existence probes made by file-valued properties and directive targets are
      not recorded, so a creation or deletion cannot be narrowed from recorded
      facts. A content change never takes this branch.
- **R26. Disk events keep their current input rules**: disk facts and disk-only
  inputs update from disk; open buffers still win for ordinary references, schema
  sources, and slot reads. Unsaved Markdown trigger and host files do not replace
  saved registry inputs; unsaved YAML kind definitions can stale the kind
  registry. Registry and registration warnings and their clears keep going through
  `publish_registration_files`. The live graph rebuild is unchanged.

#### Analysis reuse

- **R27. State counter.** `ServerState` gains `state_epoch: Cell<u64>`, advanced
  by `commit_edits` when it commits anything, and before handling any
  notification other than `didChange`, `$/cancelRequest`, and the two test
  messages, any `Internal` event, any timer, and `workspace/executeCommand`. A
  `didChange` takes effect through `commit_edits`. Other requests and refresh
  flushes never advance it.
- **R28. Entry and hit rule.** One entry per open instance holds the
  `Arc<DocumentOverlay>` and the provider diagnostics. The overlay is reused when
  the epoch and `OverlayState::installed_stamp()` match. `installed_stamp` reads
  counters only (trigger registry installs, `hosts_generation()`, YAML contract
  installs, the document's slot view generation, and from Phase 7 the host
  presentation revision) and never re-reads a source. Provider diagnostics are
  reused when the epoch and the stamp **excluding** the presentation revision
  match and the graph snapshot is the same `Arc` (`Arc::ptr_eq`). Capture the
  stamp before building. Clear the entry on close.
- **R28a. Error-code tables need no stamp.** An overlay reaches a
  `KnownCodes` table through `HostView` and `LifecycleHost`. The `md` and
  `claudine` tables are process-wide `Arc`s that are never rebuilt. A host
  whose registration declares sequence-state `errors`, and every external
  host that publishes codes, gets its own immutable table each time `HostView::of` runs; its
  inputs are the registration's manifest and members, whose change already
  advances `hosts_generation()` (`VerifiedSnapshot::revision` hashes the
  sequence states too). So `installed_stamp` reads nothing about tables. Both
  R28's entry and R38's views may hold either kind for as long as they live.
  R38 applies `HostView::with_presentation` to a clone of the retained
  ordinary view; it never calls `select`, `for_yaml_kind`, or `of` again,
  which would repeat host selection and rebuild the second kind of table.
- **R29. What is not memoized.** Publication still applies cross-file sequence
  findings, `listing_gates`, `registration_file_diagnostics`, and the version to
  a copy of the provider findings. `hover` and `code_action` read provider
  findings from the entry instead of calling the registry again (the regression
  from commit `cd2c20d6d`). A parked request runs its cancellation, readiness, and
  lookup checks on resume. A hit records no `overlay_build_ms` or
  `schema_assembly_ms`. Accepted trade-off (author ruling): without reliable
  watches an unreported external edit stays unseen until the next invalidating
  message.

- **R29a. Event evidence stays with its snapshot.** A classified diagnostic
  carries an `EventOccurrence` captured once for the snapshot that produced
  it: `FrontmatterAnalysis::user_event` stores it in the overlay's analysis,
  and `DocumentEvents::capture` stores it on the `OpenDocument` when the
  document has no frontmatter overlay. Hover finds the occurrence, and through
  it the source excerpt, with `DocumentContext::occurrence_for`. An entry is
  therefore valid only for the `OpenDocument` and overlay it was built over.
  R13's commit point already ensures this, because a `didChange` replaces the
  `OpenDocument` and nothing reads the entry before `commit_edits` advances
  the epoch; keep it true if a later change adds another reader. A hit
  captures no new occurrence, keeps the observation time and prepared
  message, and reads no file. Reused findings must never be shown with an
  excerpt cut from a later text. The tree already guarantees that for the
  excerpt itself: a finding cut from an open document keeps the `Arc<str>` of
  its snapshot (`DocumentEvents::source`, `DocumentContext::excerpt_at`), so
  an entry keeps its snapshot's text alive until the entry is replaced or
  cleared. The memo copies findings and constructs no `DiagnosticSource`,
  `EventLocation`, or `WarningLocation`; if a change moves one of the items
  listed in `tests/l1/located_diagnostic_guard.rs`, update its entry table in
  the same change. Evidence: `overlay/analysis.rs`,
  `workspace/documents.rs`, `providers/mod.rs`,
  `diagnostics/user_events.rs`, and `tests/l1/user_event_occurrences.rs`.

#### Discovery inputs

- **R30. Sniff owns the set.** New `discovery_inputs.rs`, re-exported from
  `sniff::filesystem::repo`:
    - `DISCOVERY_INPUT_FILE_NAMES`: `Cargo.toml`, `package.json`,
      `pyproject.toml`, `go.mod`, `pnpm-workspace.yaml`, `go.work`,
      `settings.gradle`, `settings.gradle.kts`, `pom.xml`, `rush.json`, `nx.json`,
      `project.json`, `turbo.json`, `lerna.json`, `WORKSPACE`, `WORKSPACE.bazel`,
      `MODULE.bazel`, `BUILD`, `BUILD.bazel`, `pants.toml`, `BUILD.pants`,
      `.buckconfig`, `BUCK`, `TARGETS`, `.gitignore`, `.ignore`;
    - `DISCOVERY_INPUT_SUFFIXES`: `.sln`, `.slnx`;
    - `is_discovery_input(repo_root, path) -> bool`: name or suffix matches, the
      path is under `repo_root`, and no directory between them satisfies
      `should_skip_directory_name`;
    - `discovery_input_globs() -> Vec<String>`: `**/<name>` and `**/*<suffix>`;
    - `discovery_inputs(repo_root) -> Vec<PathBuf>`: a walk with the same ignore
      and skip rules as `polyglot::walk_dirs`.
- **R31. Evidence for the set.** DMLS contexts take their catalog from the `Repo`
  capture, which calls `detect_repo_structure`
  (`compose/context/capture/snapshot.rs`). Its dispatch
  (`detect_repo_inner_with_shared_request_and_ownership`) runs the root
  detectors, `NESTED_MARKERS`, and the Bazel, Pants, and Buck2 walks. Lockfiles
  are excluded: they pick a JavaScript package manager's label and do not change
  package roots or membership. `requirements.txt`, `setup.py`, and
  `composer.json` are excluded: only root-package synthesis reads them.
  `PACKAGE_MANIFEST_FILE_NAMES` keeps its meaning for manifest enumeration.
- **R32. Context drop.** `RepositoryContexts::invalidate` ignores ordinary paths.
  For a path with a `.git` component (and a `.git` file at a repository
  boundary) it keeps today's scope rule (`owning_directory`). For a discovery
  input it drops every entry whose repository root satisfies
  `is_discovery_input`, because each such catalog was built from that file. It
  returns whether anything was dropped; a drop means refresh all, and discovery
  inputs keep invalidating trigger registries as manifests do today. A
  discovery input that is also a listed YAML or Markdown document (for example
  `pnpm-workspace.yaml`) still updates disk facts and keeps its editor behavior.
  An unrelated `.gitignore` or config change keeps its existing relist too.
- **R33. Coverage follows the context.** `watch_registration` uses
  `sniff::…::discovery_input_globs()` plus `**/.git/config`. For each cached
  context whose repository root is not inside a workspace root, a new
  registration `dmls-repository-discovery-watchers` watches that root with one
  `RelativePattern` `**/{name,…,*.sln,*.slnx}`; it is synced in `after_message`
  like the slot watches and needs `relativePatternSupport`. `scan_manifests` /
  `changed_manifests` become `scan_discovery_inputs` /
  `changed_discovery_inputs`, built from `discovery_inputs` over workspace roots
  and context repository roots. Server-rescan mode uses them as today. A
  client-watched session without relative pattern support runs the same
  comparison for outside repository roots on `didSave`. A repository root first
  seen after the last scan is added to the baseline when seen, not reported as
  changed.
- **R34. Naming.** DMLS `watch::DISCOVERY_INPUT_NAMES` (ignore files and the
  config file) is renamed `FILE_LIST_INPUT_NAMES`; `is_context_input` and
  `context_input_globs` are replaced by `is_git_metadata` plus the Sniff calls.

#### Host presentation

- **R35. Split the preparation.** `HostPreparation::run` installs the verified
  hosts with `presentation: Pending`. `InstalledHosts::presentation` becomes
  `Pending | Ready(Arc<RegisteredHosts>) | Failed`. Every install path queues a
  presentation because `after_message` asks the overlay for installed,
  non-empty, `Pending` scopes. An install that keeps the version
  (`same_effect`) keeps the existing presentation state.
- **R36. Third lane.** `RegistryQueue` gains a lowest-priority presentation lane,
  one pending job per `HostsKey`, newest wins. Priority: documents, startup,
  workspace, presentation. No request or diagnostic ever waits for it. It is not
  counted in `RegistryJobsOutstanding`.
- **R37. Install.** A result installs only if the scope's installed `version`
  equals the job's. It bumps a global presentation revision and does not change
  `version`, `hosts_generation()`, or any validation key. An error or panic in the
  projection stores `Failed`, keeps the ordinary view, and is not retried for that
  version.
- **R38. Cached fallbacks.** `CachedSchema`, YAML contract entries, the
  `unframed_hosts` cache, and YAML-kind host views record the presentation
  revision they were built with and keep the retained read texts and selections
  they were assembled from. A read that finds an older revision recomputes only
  the projected view (`HostView`, `bundle.presentation`, contract presentation)
  under those retained reads; it never reruns validation assembly, contract
  preparation, provider diagnostics, or a bundle load.
- **R39. Test seams.** `StartupHooks::presentation_gate`; events
  `PresentationPreparing`, `PresentationPrepared { installed }`, and
  `PresentationJobsOutstanding(usize)`; counter `host_presentations`.
  `LspFixture::wait_for_registry_jobs` also waits for zero presentation jobs
  unless the fixture holds the presentation gate, so existing projected-hover
  tests keep their meaning. `next_event` and `drain_registry_job_counts` note
  both counts, and `flush_server_with` loops until both are zero: today its
  exit test reads the registry count alone and would return with a
  presentation queued. `after_message` sends the count before R17's `Barrier`,
  so a fixture that has seen the barrier has seen the job. R18a says which
  tests depend on this.

### Wave 1

- [x] Remove debounce
    - Apply R5 and R6.
    - Update `darkmatter/dmls/README.md`, `dmls/docs/diagnostics.md` (both
      debounce passages), `dmls/docs/features.md`,
      `darkmatter/docs/lsp/configuration.md` (`[diagnostics]`), and
      `darkmatter/docs/lsp/indexing.md` (the "debounced diagnostics
      publishing" wording that mirrors `request_timing.rs`); check
      `docs/use-skills/use-dmls/configuration.md` and
      `.claude/skills/darkmatter/dmls.md` with `git grep -n debounce`.
    - Add the tests in the Input Robustness Matrix below.
- [x] Work counters
    - Apply R7. Pre-requisite: none. Risk: `refresh_batches` has a temporary
      meaning until Phase 3; Phase 3 moves its record site into the flush.
- [x] Index stage
    - Apply the Phase 1 half of R8 (message path).
    - Extend `router/logging_tests.rs`: a `didChange` line carries `index_ms`; a
      request line does not.

### Input Robustness Matrix

The change retires a key read by two loaders: the `.dmls.toml` file loader
(`config/mod.rs` `load_file`) and the editor-settings overlay (initialization
options and `didChangeConfiguration`, merged in `recompute`). Test in process
through the public configuration-state API; one existing session test already
proves the wiring.

**Default outcome for every cell:** the retired content is ignored, no
configuration notice is raised, and the control setting
`schema.slow_validation_ms = 450` in the same input takes effect.

Field shapes (one retired field, run through both loaders; shapes a loader cannot
express are omitted):

| Shape | TOML file | Editor settings |
| ----- | --------- | --------------- |
| key absent | default | default |
| `debounce_ms = 150` | default | default |
| wrong type (string, boolean, negative, array, table) | default | default |
| explicit null | not expressible | default |
| `diagnostics` empty table or object | default | default |
| `diagnostics` itself a string, number, or array | default | default |
| `diagnostics` null | not expressible | default |

Document shapes (once, TOML file loader):

| Shape | Outcome |
| ----- | ------- |
| `debounce_ms` written twice | **exception:** TOML parse error, reported as any duplicate key is today |
| invalid trailing content | **exception:** the existing configuration error |

Control rows: `schema.slow_validation_ms = "x"` beside the retired key still
reports the existing configuration error in the file layer and in the editor
layer, and `test_config_state_invalid_overlay_keeps_file_layer` keeps proving
that an invalid overlay keeps the file layer.

### Validation checkpoint

- `git grep -n 'debounce_ms'` shows only the retired-key tests and their
  fixtures.
- `just test` and `just lint` from `darkmatter/`.

## Phase 2: Read-ahead inbox

Transport behavior changes here; publication timing does not.

### Wave 1

- [x] Inbox module
    - Implement R9 and R10 with in-module tests over `Connection::memory()`:
      capacity bound (a producer blocks), order preserved, stop joins while the
      send is blocked, disconnect propagates, and the pump ends after `exit`.
    - Complexity: `Connection::memory()` is unbounded, so assert the bound through
      the inbox channel and `admitted` length, not the transport.

### Wave 2

- [x] Router loop
    - Depends on Inbox module.
    - Replace the `connection.receiver` arm in `Router::run` with the inbox
      receiver plus `admitted`; process `admitted` first, and keep servicing
      internal events, slot expiry, and host reload timers so a busy queue cannot
      starve them (check them between messages with `try_recv` and due-time
      tests).
    - Implement R11 and stop and join on every return path, including errors and
      caught panics.
- [x] Visible cancellation
    - Depends on Router loop. Implement R12.
- [x] Test messages
    - Depends on Router loop. Implement R17 in `router.rs` (`StartupHooks`
      and `StartupEvent`, which `lib.rs` re-exports) and R18's `barrier()` plus a
      `LspFixture::start_with_inbox_gate` constructor with `release_inbox_hold`
      and `wait_for_admitted(method)`. Until Phase 3 the barrier only runs
      `after_message` and acknowledges.
    - `StartupEvent` derives `Copy`, which `InboxAdmitted`'s `String` method
      ends. Drop the derive and adjust the fixture's `startup_events_until`,
      which relies on it.

### Wave 3

- [x] Inbox tests
    - Cancel before dispatch: hold, send hover, send its cancel, wait for both
      admissions, release; expect one `RequestCanceled`, no overlay build, no
      provider run, and a following request with a new id succeeds.
    - Cancel before prerequisites: same with a request that would park on the
      index build; the index gate is never needed.
    - A cancel visible before a parked request resumes is honored once.
    - `tests/l1/stdio_subprocess.rs` / `standalone_stdio.rs`: shutdown then exit;
      exit queued behind a burst; closing stdin mid-burst; each process ends with
      the expected status and no hang.
    - Shutdown with parked requests still answers them as today.

### Validation checkpoint

- `just test` and `just lint`. Every pre-existing test passes unchanged.

## Phase 3: Coalescing and publication

### Wave 1

- [x] Commit point
    - Implement R13 in `dispatch_notification`/`apply_change` and the loop.
    - Risk: a handler that reads the index with unindexed text gives positions
      that do not match. Route every entry (`handle`, `handle_internal`, timer
      branches, response handling, `proceed`) through `commit_edits`.
    - Finish R8: batch completion event.
- [x] Pending refresh
    - Implement R14–R16 and move the `refresh_batches` record into the flush.
    - Every present `refresh_all_diagnostics` call site sets `all` for now; Phase 4
      narrows them. `didClose` publishes closed diagnostics immediately.
    - Complete the barrier's flush step (R17).

### Wave 2

- [x] Migrate fixtures
    - Depends on Wave 1. Apply R18. The spec records ten tests failing under
      coalescing (in `yaml_document_session`, `schema_slots_editor`, and
      `workspace_file_list` among others). That count predates the DMLS tests
      added by event-templates (in `user_event_templates`,
      `document_user_events`, `user_event_occurrences`, and
      `schema_key_diagnostics`), the two in
      `registered_error_codes::cold_sessions` (R18a), and the ones
      `claudine_schema_discovery` and `lifecycle_host_profile` have gained.
      `located_diagnostic_guard` is a source scan and sends no messages, so
      it needs no migration. Collect the actual list with one
      `just test --no-fail-fast` run after Wave 1 and treat ten as a minimum.
      Each failing test moves its publication proof to
      `barrier()` or a direct publication or worker-event wait. Do not add sleeps
      and do not weaken assertions.
- [x] Ordering tests
    - New `tests/l1/coalescing.rs`, registered in `tests/l1/main.rs`:
        - `change(v2), hover, change(v3)` held together: hover answers for v2 text;
          publication shows v3.
        - 20 staged changes: `refresh_batches` delta at most 2; last publish has
          version 20's number.
        - A request parked on a registry gate whose document changes before it
          resumes answers against the current text.
        - A stale barrier token never satisfies a later barrier.
        - Close then reopen of one URI with a refresh pending: no publish for the
          old instance after the close's closed-file publish.
        - Maximum wait on `ManualClock` (use `spawn_with_clock` with the inbox
          gate): queue `hold, change v2, change v3, hold, change v4`; release the
          first, advance 500 ms while the second hold blocks, release: v3
          publishes before v4 is processed, then v4 publishes at idle. A burst
          released without advancing the clock publishes exactly once.
    - Stdio: shutdown with a refresh pending publishes nothing after the shutdown
      response.

### Validation checkpoint

- `just test` and `just lint`.

## Phase 4: Affected-document refresh

### Wave 1

Independent of one another.

- [x] Graph facts
    - Implement R21 in `graph/facts.rs` with unit tests per input: heading broken
      and restored, second wiki candidate, target retargeted, transitive include
      content change, cycle appearing and clearing, sibling include unaffected,
      identical snapshots equal.
    - Risk: closure walks must be cycle-safe.
- [x] Input invalidation
    - Implement R22 in `overlay/mod.rs`, `overlay/yaml_contract.rs`, and the
      standalone cache; add the per-URI input epoch to `schema_for` and
      `standalone_named_types` keys; replace `invalidate_trigger_inputs`' contract
      step so it returns owners and registry staleness
      (`overlay/registry.rs`: `set_buffer` and `invalidate_paths` return `bool`).
    - Unit tests: disk report of a probed location stamped present is stale;
      unchanged read file is not; failed contract stays conservative; unrelated
      path returns no owners.
- [x] Slot owners
    - Implement R23 in `slot_jobs.rs`, updating its tests.

### Wave 2

- [x] Affected set
    - Depends on Wave 1. Implement R19, R20, R24, R25, and R26 in the router.
    - Apply per site:

      | Site | Refresh |
      | ---- | ------- |
      | `didOpen`, committed edit, `didClose` | affected set; R25 if registry stale or no file on disk |
      | watched changes (`apply_watched_changes`) | affected set per coalesced batch; R25 for config, ignore, existence, context drop, registry stale |
      | `didSave`, client-watched YAML | affected set for the path; R25 if registry stale |
      | `didSave`, rescan or save fallback | all |
      | `SlotPrepared`, slot expiry | owners |
      | `finish_registry_job` | its pending documents, as today |
      | configuration, startup, host reload, commands | all |

    - Capture facts and records **before** anything clears them (`overlay.forget`,
      `close_buffer`, `slots().forget`).
    - `invalidate_contexts` still receives every path until Phase 6, and a drop
      sets `all`. So in this phase a watched change under a repository can still
      refresh all; the unrelated-watched-update assertion lands in Phase 6.

### Wave 3

- [x] Refresh tests
    - New `tests/l1/affected_refresh.rs`.
    - Narrowed cases, each with an unrelated open control document that must
      receive no publish: broken then restored heading; a second wiki candidate
      opened as a buffer over an existing file; transitive inclusion and a cycle
      that clears; unsaved schema edit then close; slot read of an unsaved Markdown
      buffer (`schema_slots_editor::unsaved_buffers::markdown` must pass); sequence
      finding cleared by its owner's edit and by its close; an in-flight slot
      result whose read changed refreshes its owner only.
    - Refresh-all cases (R25), asserting the dependent document's new findings
      with no control assertion: saved Markdown trigger; unsaved YAML kind
      definition; a watched creation of a second wiki candidate; a watched
      creation of a missing link target.
    - One body edit with an unrelated document open: one overlay build, one
      publish. Pre-requisite: settled registry and frozen inputs.

### Validation checkpoint

- `just test` and `just lint`.

## Phase 5: Analysis reuse

### Wave 1

- [x] Install stamp
    - Add `OverlayState::installed_stamp` and the install counters (R28), with a
      unit test that each install kind changes it and a lookup does not.
- [x] State counter
    - Implement R27 at the single dispatch choke points from Phase 3.

### Wave 2

- [x] Analysis memo
    - Depends on Wave 1. New `router/analysis_memo.rs`; route `with_document_over`,
      `refresh_one_document`, `hover`, and `code_action` through it (R28, R29).
    - Complexity: closures that borrow the overlay take it from the `Arc`;
      request-only overlay variants that differ from the refresh build (different
      graph snapshot after `prepare_target`) must key on the graph for diagnostics
      only.
    - Risk: `registration_file_diagnostics` and listing gates mutate the published
      list; clone before applying them so the memo stays provider-only.

### Wave 3

- [x] Reuse tests
    - Five requests (hover, completion, semantic tokens, document symbols, code
      action) after a barrier: zero `overlay_builds` and
      `provider_diagnostic_runs`.
    - A request that parses a referenced target: diagnostics recompute, overlay
      reused.
    - Registry worker installed but its completion not yet processed (registry
      gate and observer): the next request does not serve the old entry.
    - Close and reopen gives a fresh entry; `executeCommand` invalidates.
    - Evidence follows the snapshot (R29a): hover twice on a classified
      diagnostic whose template places an excerpt, after a barrier. Both
      answers show the same excerpt and observation time, with zero
      `overlay_builds` and `provider_diagnostic_runs`. Then hold
      `change, hover` together with an edit that alters the excerpted line:
      the hover shows the new text. The existing
      `tests/l1/user_event_occurrences.rs` cases pass unchanged.
    - Update `router/logging_tests.rs`: build the fresh-analysis line by holding
      `change, hover` together (hover carries `index_ms`, `overlay_build_ms`,
      `schema_assembly_ms`); a later hover carries neither overlay nor schema
      stage.
    - Update
      `recursive_schema_editor::completion_and_hover_open_only_the_definitions_on_the_cursor_path`:
      count each request after an edit that invalidates the entry, and assert a
      repeat opens nothing.

### Validation checkpoint

- `just test` and `just lint`.

## Phase 6: Discovery-input contexts

### Wave 1

- [x] Sniff inputs
    - Implement R30 and R31. Move `has_workspace_marker`'s list to a module
      constant.
    - Test that every name in `PACKAGE_MANIFEST_FILE_NAMES`, `NESTED_MARKERS`, the
      workspace-marker list, and the Bazel, Pants, and Buck2 lists is in
      `DISCOVERY_INPUT_FILE_NAMES`, except the marker list's `yarn.lock`,
      which R31 excludes (name that one exception in the test); test skip-directory and outside-root cases and
      that `discovery_inputs` agrees with `is_discovery_input`.
    - Update `sniff/docs/` and the `sniff` skill with the new API.

### Wave 2

- [x] Context drop
    - Depends on Sniff inputs. Implement R32 and R34 in `context.rs` and
      `apply_watched_changes`; `invalidate_contexts` relinks only when something
      dropped.
    - Risk: contexts outside any repository keep only the `.git` rule.
- [x] Watches and rescan
    - Depends on Sniff inputs. Implement R33 in `workspace/watch.rs` and the
      router, including the watch-response bookkeeping used by
      `consume_watch_response` (a rejection of the new registration switches to
      the save-time comparison).

### Wave 3

- [x] Context tests
    - Watched ordinary Markdown and schema updates leave `context_build_count`
      unchanged; the unrelated watched Markdown update gives no context builds,
      overlay builds, or publishes.
    - `pnpm-workspace.yaml` fixture and `go.work` fixture: changing membership
      changes `^` resolution or package context, once through a watch event and
      once through server rescan; the `go.work` case opens a Go module
      subdirectory as the workspace and asserts the outside-root registration.
    - `.git/HEAD` and `.git` file changes still rebuild (existing
      `repository_contexts` tests).
    - Both `generation_reads` closer-match tests pass; add Markdown and YAML cases
      that delete the winning closer file and fall back, each asserting a stable
      context generation and matching hover, definition, and link facts.

### Validation checkpoint

- `just test` and `just lint` from `darkmatter/` and from `sniff/`.

## Phase 7: Deferred host presentation

### Wave 1

- [x] Split preparation
    - Implement R35 and R37 in `overlay/hosts.rs`, adding `host_presentations`.
- [x] Presentation lane
    - Implement R36 and R39 in `registry_jobs.rs`, `router.rs` (the hooks
      and events `lib.rs` re-exports), and the registry worker. `Drop`/`shut_down` clear the lane. Add queue-priority unit tests.

### Wave 2

- [x] Cached views
    - Depends on Wave 1. Implement R38 in `overlay/mod.rs`, `yaml_contract.rs`,
      `yaml_document.rs`, and the host view selectors; add the presentation
      revision to the overlay half of R28's stamp only.
    - Risk: a projection assembled from fresh disk reads could describe different
      bytes than diagnostics judged; use the retained reads only.
- [x] Fixture waits
    - Depends on Presentation lane. Add `start_with_presentation_gate` and R39's
      wait.

### Wave 3

- [x] Presentation tests
    - In `tests/l1/` beside the registered-host tests, for a Markdown schema
      document, a frontmatter-less document, and a whole-YAML kind: with the gate
      held, first diagnostics publish and hover shows the ordinary view; release;
      hover and completion show the projection with zero further publishes,
      `provider_diagnostic_runs`, or host loads.
    - Supersede a held job with a newer registered release; release both; only the
      newer projection shows.
    - A request needing a registry preempts a queued presentation job.
    - Reload with an unchanged effect prepares no second presentation.
    - Extend `registered_error_codes::cold_sessions` as R18a says: the
      presentation job has run, and no user-event template was prepared.

### Validation checkpoint

- `just test` and `just lint`.

## Phase 8: Verification and documentation

### Wave 1

- [x] Counter table
    - New `tests/l1/work_amount.rs` holding the four rows of the spec's table as
      four tests over frozen inputs and a settled registry, each asserting after a
      matching barrier. These stay even where earlier phases cover pieces.
- [x] Editor docs
    - Update `darkmatter/docs/lsp/` (publication timing and the 500 ms limit,
      cancellation, which documents refresh, analysis reuse and its unwatched-edit
      trade-off, discovery inputs, host presentation arriving after diagnostics),
      `darkmatter/dmls/docs/diagnostics.md`, and other `dmls/docs/` pages that
      describe refresh-all or context drops. In `docs/lsp/indexing.md`, leave
      the section "How a document's references are found" as it is; it
      describes parsing, which this plan does not change. Write for a newcomer, use a Mermaid
      diagram for the message-to-publish flow, and name no fix or feature.
- [x] Skill updates
    - Update `.claude/skills/darkmatter/dmls.md` (inbox, commit point, pending
      refresh, affected rule, memo keys, presentation lane, test barrier).
      Correct the text already there that these phases make wrong: the
      `flush_server` and `round_trip` description under "L1 sessions", the
      "presentation view" passage (`InstalledHosts::presentation` is no longer
      built with the load), and the `registered_error_codes::cold_sessions`
      sentence (add R18a's presentation wait). Keep the passages on the shared
      `KnownCodes` tables and `with_def_at_path`, which stay true. Update
      `.claude/skills/darkmatter/testing.md` for the fixture methods, and
      `docs/use-skills/use-dmls/` (configuration and behavior).
    - Add to the `os` skill any OS-specific fact learned while implementing.

### Wave 2

- [x] Publish skills
    - Depends on Skill updates. Run `just publish-skills` from `darkmatter/` and check the
      published text.
- [x] Final validation
    - Depends on Publish skills, and never overlaps it: publishing rebuilds
      `target/debug/md` without the test features, and CLI tests running at
      that moment fail.
    - Run `just test`, `just test-l2`, and `just lint` from `darkmatter/`, and
      `just test` and `just lint` from `sniff/`. L2 runs must not take window
      focus.
    - Walk requirements 1–8 and the Definition of Done, naming the passing test for
      each in the implementation log (`./implementation-log.md`), and record there
      every departure from the spec: existence changes refresh all open documents
      (R25).
    - A timing sample with `measure/latency-driver.py` is not part of acceptance
      and is not run by this plan.