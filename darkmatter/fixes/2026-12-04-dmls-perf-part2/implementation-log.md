---
spec: "/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/fixes/2026-12-04-dmls-perf-part2/spec.md"
plan: "darkmatter/fixes/2026-12-04-dmls-perf-part2/plan.md"
implemented-by: "claude/opus"
started-phase: "1"
source_files_during_phase_1:
    - "darkmatter/dmls/src/config/mod.rs"
    - "darkmatter/dmls/src/diagnostics/publisher.rs"
    - "darkmatter/dmls/src/diagnostics/scheduler.rs"
    - "darkmatter/dmls/src/overlay/mod.rs"
    - "darkmatter/dmls/src/providers/mod.rs"
    - "darkmatter/dmls/src/request_timing.rs"
    - "darkmatter/dmls/src/router.rs"
    - "darkmatter/dmls/src/router/logging_tests.rs"
    - "darkmatter/dmls/src/work_counters.rs"
    - "darkmatter/dmls/tests/fixtures/formatting/dmls.toml"
    - "darkmatter/dmls/tests/fixtures/formatting/settings.json"
    - "darkmatter/dmls/tests/l1/editor_work_counts.rs"
    - "darkmatter/dmls/tests/l1/lsp_session.rs"
    - "darkmatter/dmls/tests/l1/main.rs"
    - "darkmatter/dmls/tests/l1/retired_debounce_setting.rs"
    - "darkmatter/dmls/tests/l1/workspace_formatting_settings.rs"
docs_updated_during_phase_1:
    - "darkmatter/dmls/README.md"
    - "darkmatter/dmls/docs/diagnostics.md"
    - "darkmatter/dmls/docs/features.md"
    - "darkmatter/docs/lsp/configuration.md"
    - "darkmatter/docs/lsp/indexing.md"
    - "darkmatter/docs/use-skills/use-dmls/configuration.md"
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
    - ".claude/skills/darkmatter/dmls.md"
packages:
    - "darkmatter-lsp"
message-to-agent: |-
    Phase 1 is done. Three things later phases need to know:

    1. `tests/l1/editor_work_counts.rs` asserts the work one edit and one
       hover cause with a single open document. The edit's counts (1 overlay
       build, 1 provider run, 1 batch, 1 publish) should hold throughout. The
       hover assertions (overlay builds above 0, exactly 1 provider run)
       describe today's lack of reuse, so Phase 5 must change them to 0.
    2. `refresh_batches` is recorded in `ServerState::refresh_diagnostics` and
       `refresh_all_diagnostics`; `refresh_in_batch` is the uncounted inner
       call, and `publish_transitions(&refresh)` is
       `publish_trigger_transitions` with the caller choosing which one it
       uses. Phase 3 moves the count into the flush and can fold these
       helpers back together.
    3. `index_ms` is timed inside `index_buffer`, `note_schema_buffer`, and
       `close_buffer`, against `ServerState::timings`. Whatever message calls
       them carries the figure, so Phase 3 only needs its own `timings` (and
       the "diagnostics batch" event) around an idle or 500 ms flush.
       `logging_tests::an_edit_logs_its_indexing_time_and_a_request_does_not`
       sends a hover right after an edit: once `commit_edits` runs at that
       hover, the hover's line will carry `index_ms` and the edit's will not,
       so that test must change with R8's second half.

    The worktree also holds uncommitted review changes of
    `2026-12-04-dmls-hot-paths`; leave them alone.
---

# Implementation Log for 2026-12-04-dmls-perf-part2 (8 phases)

## Phase 1

Started 2026-12-10 from commit `333e6b773`, on a worktree that already held
uncommitted review changes of `2026-12-04-dmls-hot-paths` (left untouched).

### What changed

- **Debounce removed (R5, R6).** `DiagnosticsConfig`, `DmlsConfig::diagnostics`,
  and the scheduler's `debounce` are gone. A leftover `diagnostics` section of
  any shape is an unknown section, which the loaders already ignore. Tests
  that used it to prove layering use `schema.slow_validation_ms`.
- **Four work counters (R7, R7a)** in `dmls::work_counters::WorkCounts`.
  `publishes` is recorded just before the send, so a test that has received a
  publish has also seen it counted. A refresh that runs inside
  `refresh_all_diagnostics` (including the trigger and registration refreshes
  that end it) belongs to that batch and is not counted again.
- **`index_ms` (R8, message path).** Timed inside `index_buffer`,
  `note_schema_buffer`, and `close_buffer`. R8 names only the first two;
  `close_buffer` is included because a close re-indexes the disk copy and
  would otherwise report only part of its indexing.
- **Docs.** The pages the plan lists, plus the caller skill's source
  (published in Phase 8) and the counters' entry in
  `.claude/skills/darkmatter/dmls.md`.

### Requirement to test

| Behavior | Test |
| --- | --- |
| Leftover key ignored, control applies: 11 TOML shapes and the control | `retired_debounce_setting::a_leftover_file_section_is_ignored_in_every_shape` |
| Same for 12 editor shapes and the control, wrapped and bare | `retired_debounce_setting::a_leftover_editor_section_is_ignored_in_every_shape` |
| Duplicate key and trailing content still reject the file | `retired_debounce_setting::a_malformed_file_holding_the_leftover_key_is_still_an_error` |
| Invalid supported setting beside the key still errors, both layers | `retired_debounce_setting::an_invalid_setting_beside_the_leftover_key_is_still_an_error` |
| An invalid overlay keeps the file layer | `config::tests::test_config_state_invalid_overlay_keeps_file_layer` (canary changed) |
| Each counter counts its own work | `work_counters::tests::each_helper_counts_its_own_work` (a different count per new field) |
| Counters are recorded where a session does the work | `editor_work_counts::an_edit_and_a_hover_each_count_the_work_they_cause` |
| `didChange` carries `index_ms`, a request does not | `router::logging_tests::an_edit_logs_its_indexing_time_and_a_request_does_not` |
| A message that indexed nothing omits `index_ms` | `request_timing::tests::above_the_threshold_is_one_warn_slow_request_with_every_field` (extended) |

All run in-process at L1 (F1 for configuration, an in-memory LSP session for
the counters and the log).

### Verification (Linux)

- **Brackets 1 and 2.** A 48-test slice, then `just test --no-fail-fast` from
  `darkmatter/`: 20380 run, 20380 passed, 10 skipped, no slow test (the run
  recorded 0 at or above 5 s).
- **`just lint`** from `darkmatter/`: passed.
- **Bracket 3.** Empty: an exported type was removed, but no other workspace
  manifest names `darkmatter-lsp`.
- **Cross-OS.** Not needed this phase (no OS-specific code, path handling,
  file access, or process spawning changed); left to the final phase.
- `git grep debounce_ms` outside specs and reviews finds only
  `tests/l1/retired_debounce_setting.rs`.
