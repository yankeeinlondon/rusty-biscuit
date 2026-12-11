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
source_files_during_phase_2:
    - "darkmatter/dmls/src/inbox.rs"
    - "darkmatter/dmls/src/lib.rs"
    - "darkmatter/dmls/src/router.rs"
    - "darkmatter/dmls/src/router/logging_tests.rs"
    - "darkmatter/dmls/tests/common/mod.rs"
    - "darkmatter/dmls/tests/l1/inbox.rs"
    - "darkmatter/dmls/tests/l1/index_build.rs"
    - "darkmatter/dmls/tests/l1/index_store_live.rs"
    - "darkmatter/dmls/tests/l1/main.rs"
    - "darkmatter/dmls/tests/l1/stdio_subprocess.rs"
    - "darkmatter/dmls/tests/l1/typed_load_data_editor.rs"
docs_updated_during_phase_2:
    - "darkmatter/docs/lsp/architecture.md"
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
    - ".claude/skills/darkmatter/dmls.md"
decisions-for-review:
    - |-
        What happens when the editor closes the connection after asking the
        server to shut down, without sending the final "exit" message.

        Decided: the server still ends with an error status, as it always
        has. The plan said such a disconnect "ends cleanly as today", but
        today it does not end cleanly, and the spec says to preserve shutdown
        behavior.

        Alternative: treat it as a clean exit. That is kinder to an editor
        that closes early, and hides a protocol mistake.

        To change it: one match in `Router::answer_shutdown`, plus a test.
    - |-
        Three existing tests were edited, although the plan expected every
        existing test to pass unchanged.

        Each sends a file-change or open-document message and then at once
        releases a held background job, and assumes the message is handled
        first. Nothing guaranteed that order. The new reader thread makes the
        other order likely enough that two of the three failed in a full run.
        Decided: each now waits for the message to be handled before
        releasing the job. No assertion changed.

        Alternative: make the server handle waiting messages before any
        background result, even when idle. It cannot see a message the reader
        thread has not handed over yet, so the race would shrink and stay.
        The same race exists for a real editor, before and after this change.

        To change it: revert three one-line additions and redesign the
        reader thread.
    - |-
        When the editor's "listing workspace files" progress ends.

        At startup the server lists the workspace's files and shows a
        progress item while it does. Until now, the moment that item
        disappeared, the open documents' diagnostics had already been
        published against the list. The new rule, that publishing waits until
        no message is queued, would end the progress first.

        Decided: keep the old promise. The server publishes once, at that
        moment, before ending the progress, even when messages are queued.

        Alternative: let this publication wait like every other. The code
        loses one line, and the progress can end up to half a second before
        the diagnostics it implied. Delaying the progress end until the next
        publication would also work, and needs the server to remember it.

        To change it: one line in the router's file-list handler, plus the
        fixture's wait for the file list.
    - |-
        How the server decides that a document's diagnostics are out of date.

        The plan said: for each change, summarize what every open document
        takes from other files (its links, headings, included files) before
        and after, and refresh the documents whose summary differs.

        Decided: keep one summary per open document, from the last time its
        diagnostics were computed, and compare the newest state with that.
        Nothing that changes between two refreshes can be missed, and each
        change costs one summary instead of two.

        Alternative: the plan's before-and-after pair. It needs no stored
        state, but every place that changes a file must remember to take the
        "before" summary.

        To change it: `ServerState::request_affected` and the one line in
        `refresh_one_document` that stores the summary.
    - |-
        Two existing tests were edited because they waited for a refresh that
        is no longer sent.

        `trigger_payload_failure_drops_the_trigger_and_warns_on_the_envelope`
        and
        `a_listed_target_edit_reuses_path_work_and_refreshes_its_dependents`
        each opened a second document and expected the first, which that did
        not affect, to be published again with the same empty list.
        Decided: remove those two waits. Every other assertion is unchanged.

        Alternative: none that keeps the goal of this phase; republishing an
        unaffected document is what it removes.
    - |-
        A file a schema reads is treated as changed whenever the editor
        reports it, even if its text is the same.

        Other recorded inputs are compared by content, so a save that changes
        nothing refreshes nothing. For schema files found while diagnostics
        run, only the path is recorded.

        Decided: refresh on every report. Comparing would need a hash taken
        after the read, and a save landing between the two would hide a real
        change.

        Alternative: read and hash in one step, which needs a change to the
        schema library. It saves one refresh per no-op save of a schema file.

        To change it: `OverlayCache::record_schema_reads`.
source_files_during_phase_3:
    - "darkmatter/dmls/src/diagnostics/scheduler.rs"
    - "darkmatter/dmls/src/inbox.rs"
    - "darkmatter/dmls/src/request_timing.rs"
    - "darkmatter/dmls/src/router.rs"
    - "darkmatter/dmls/src/router/logging_tests.rs"
    - "darkmatter/dmls/src/router/pending_refresh.rs"
    - "darkmatter/dmls/src/work_counters.rs"
    - "darkmatter/dmls/tests/common/mod.rs"
    - "darkmatter/dmls/tests/l1/coalescing.rs"
    - "darkmatter/dmls/tests/l1/inbox.rs"
    - "darkmatter/dmls/tests/l1/index_build.rs"
    - "darkmatter/dmls/tests/l1/index_store_live.rs"
    - "darkmatter/dmls/tests/l1/main.rs"
    - "darkmatter/dmls/tests/l1/registry_preparation.rs"
    - "darkmatter/dmls/tests/l1/schema_slots_editor.rs"
    - "darkmatter/dmls/tests/l1/searched_candidates.rs"
    - "darkmatter/dmls/tests/l1/startup_preparation.rs"
    - "darkmatter/dmls/tests/l1/stdio_subprocess.rs"
    - "darkmatter/dmls/tests/l1/typed_list_editor.rs"
    - "darkmatter/dmls/tests/l1/typed_load_data_editor.rs"
    - "darkmatter/dmls/tests/l1/undeclared_member.rs"
    - "darkmatter/dmls/tests/l1/validation_timing_log.rs"
    - "darkmatter/dmls/tests/l1/workspace_file_list.rs"
docs_updated_during_phase_3:
    - "darkmatter/docs/lsp/architecture.md"
    - "darkmatter/docs/lsp/indexing.md"
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
    - ".claude/skills/darkmatter/dmls.md"
source_files_during_phase_4:
    - "darkmatter/dmls/src/graph/facts.rs"
    - "darkmatter/dmls/src/graph/invalidate.rs"
    - "darkmatter/dmls/src/graph/mod.rs"
    - "darkmatter/dmls/src/overlay/hosts.rs"
    - "darkmatter/dmls/src/overlay/mod.rs"
    - "darkmatter/dmls/src/overlay/registry.rs"
    - "darkmatter/dmls/src/overlay/yaml_contract.rs"
    - "darkmatter/dmls/src/router.rs"
    - "darkmatter/dmls/src/router/pending_refresh.rs"
    - "darkmatter/dmls/src/router/logging_tests.rs"
    - "darkmatter/dmls/src/slot_jobs.rs"
    - "darkmatter/dmls/tests/common/mod.rs"
    - "darkmatter/dmls/tests/l1/affected_refresh.rs"
    - "darkmatter/dmls/tests/l1/claudine_schema_discovery.rs"
    - "darkmatter/dmls/tests/l1/lsp_session.rs"
    - "darkmatter/dmls/tests/l1/main.rs"
    - "darkmatter/dmls/tests/l1/workspace_file_list.rs"
docs_updated_during_phase_4:
    - "darkmatter/docs/lsp/architecture.md"
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
    - ".claude/skills/darkmatter/dmls.md"
message-to-agent: |-
    Phase 5 is done. What Phase 6 needs:

    1. `ServerState::state_changed()` retires every kept analysis. Every
       notification, background result, timer, and `executeCommand` already
       calls it in dispatch, so dropping a context or scanning discovery
       inputs inside one of those needs nothing more. A new kind of timer or
       message must call it, after committing edits.
    2. A context rebuilt without any message is covered too: the context
       generation is part of what a kept analysis is checked against.
    3. Expected work after a barrier: a body edit is one overlay build and one
       provider diagnostics run, and a request after it is none. A watched
       Markdown update still advances the state counter, so the first request
       after it builds the overlay again even when nothing is published.
       Count overlay builds before sending such a request.
    4. Still true from Phase 4: watched changes in the test workspaces drop
       contexts and so refresh everything. Until that is narrowed, no test can
       tell whether `changes_existence` works in `apply_watched_changes`.

    For Phase 7: add the presentation revision to `InstalledStamp`
    (`overlay/mod.rs`). The memo drops an entry's diagnostics whenever it
    replaces the overlay, so reusing diagnostics across a presentation change
    also needs `AnalysisMemo::keep_overlay` to carry them over.
    `InstalledStamp` must stay `Copy`.
source_files_during_phase_5:
    - "darkmatter/dmls/src/overlay/mod.rs"
    - "darkmatter/dmls/src/overlay/registry.rs"
    - "darkmatter/dmls/src/overlay/yaml_contract.rs"
    - "darkmatter/dmls/src/router.rs"
    - "darkmatter/dmls/src/router/analysis_memo.rs"
    - "darkmatter/dmls/src/router/logging_tests.rs"
    - "darkmatter/dmls/src/validation_timing.rs"
    - "darkmatter/dmls/tests/l1/analysis_reuse.rs"
    - "darkmatter/dmls/tests/l1/editor_work_counts.rs"
    - "darkmatter/dmls/tests/l1/main.rs"
    - "darkmatter/dmls/tests/l1/recursive_schema_editor.rs"
    - "darkmatter/dmls/tests/l1/validation_timing_log.rs"
docs_updated_during_phase_5:
    - "darkmatter/docs/lsp/architecture.md"
    - "darkmatter/docs/lsp/indexing.md"
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
    - ".claude/skills/darkmatter/dmls.md"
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

## Phase 2

Started 2026-12-10 from commit `98e6676b6`, on a clean worktree.

### What changed

- **Inbox (R9, R10).** New `dmls/src/inbox.rs`. The `dmls-inbox` thread feeds
  a channel of 32 and the router drains it into a queue of 32. `Inbox` holds
  both and joins the thread when dropped, so every return and unwind from
  `Router::run` stops it.
- **Router loop.** One message per turn, then one ready background result and
  any due timer, so neither side starves the other.
- **Shutdown (R11).** The wait for `exit` still runs `lsp-server`'s own
  `handle_shutdown`, on a connection whose receiver is the inbox. Its 30 s
  limit and its errors are therefore unchanged.
- **Cancellation (R12).** `proceed` handles every admitted `$/cancelRequest`
  naming its request as an ordinary notification, so each still logs its
  completion event. `CancelLedger` keeps one entry per request, so cancelling
  twice leaves nothing for a later request with the same id.
- **Test messages (R17, R18).** As planned, plus `StartupEvent::InboxHeld`,
  sent when dispatch reaches a hold. `InboxAdmitted` alone does not prove it:
  the first draft of one test passed with the code under test disabled,
  because dispatch was still busy with earlier messages.
- **Docs.** "Reading messages ahead" in `docs/lsp/architecture.md`, and the
  `darkmatter` skill's `dmls.md`.

### Requirement to test

| Behavior | Test |
| --- | --- |
| Read-ahead bounded at both stages, order kept | `inbox::tests::read_ahead_is_bounded_and_keeps_message_order` |
| Stop joins the pump, sending or receiving | `inbox::tests::stopping_joins_a_pump_{blocked_on_its_send,waiting_for_a_message}` |
| Disconnect follows earlier messages; pump ends after `exit` | `inbox::tests::{a_disconnect_follows_the_messages_before_it, the_pump_ends_after_forwarding_exit}` |
| Only the request's own cancellations are taken (number and string ids, malformed) | `inbox::tests::taking_cancellations_removes_only_those_of_the_request` |
| Cancelled before dispatch: no overlay build, no provider run, one answer | `inbox::a_request_cancelled_before_dispatch_does_no_work` |
| Cancelled before its prerequisite: no index build | `inbox::a_request_cancelled_before_dispatch_starts_no_index_build` |
| Cancelled before a parked request resumes, honored once | `inbox::a_cancellation_read_before_a_parked_request_resumes_is_honored_once`, `router::tests::test_cancel_ledger_keeps_one_entry_per_request` |
| Background results and timers run between queued messages | `inbox::a_ready_result_is_handled_between_queued_messages`, `typed_load_data_editor::an_expiry_is_handled_while_messages_wait` |
| Shutdown answers parked requests with `exit` already read | `inbox::shutdown_answers_parked_requests_when_its_exit_is_already_read` |
| Shutdown, exit, and disconnect over stdio behind a burst | five new tests in `stdio_subprocess` |
| A barrier waits for its own token | `inbox::a_barrier_is_not_ended_by_an_earlier_acknowledgment` |
| The shipped binary ignores the test messages | `router::logging_tests::test_fixture_messages_are_unknown_notifications_without_an_observer` |

The cancellation, between-messages, and queued-`exit` tests were each seen to
fail with the matching code disabled. No test drives a host-registration
reload timer behind a busy inbox: the reload also starts before every
message, so such a test could not tell the two apart.

The stdio tests run the built binary (F2); the rest are in-memory sessions or
unit tests. The input robustness matrix does not apply: nothing here reads a
file format or configuration.

### Verification (Linux)

- **Bracket 1.** The router's dependents are most of the package, so this was
  an 86-test slice of the inbox, router, stdio, registry, and startup tests:
  all passed.
- **Bracket 2.** `just test --no-fail-fast` from `darkmatter/`. First run:
  20400 run, 2 failed (`index_build::a_file_rename_during_a_build_cannot_leave_a_stale_snapshot`
  and `index_store_live::a_change_during_a_build_round_is_reread_before_ready`),
  both the ordering assumption described under `decisions-for-review`. An
  audit of every gate release after a send found one more test with it. After
  the fix, two full runs: 20400 run, 20400 passed, no slow test in either.
- **`just lint`** from `darkmatter/` passed; `just check-tier-coverage
  darkmatter` found nothing stranded.
- **Bracket 3.** Skipped: no package depends on `darkmatter-lsp`.
- **Other OSes.** Left to the final phase: no OS-specific code, path handling,
  file access, or process spawning changed in the server.

## Phase 3

This phase only touches `darkmatter-lsp`, so `packages` is unchanged.

### What changed

- **Commit point.** `didChange` replaces the document's text and marks it.
  `ServerState::commit_edits` indexes the marked documents' newest text before
  anything but another `didChange` or a `$/cancelRequest` is dispatched, and
  before background results, timers that do work, responses, and flushes.
- **One pending set** (`router/pending_refresh.rs`). Every cause of a refresh
  adds to it. `Router::flush_if_due` publishes when the inbox is empty or the
  oldest cause has waited 500 ms. A close still publishes at once, and the
  startup file list flushes directly (see `decisions-for-review`). Shutdown,
  `exit`, and disconnect leave the loop without a flush.
- **Panic boundary.** A flush is outside any message's handler, so it and each
  edit's indexing catch their own panics.
- **`refresh_batches`** is counted once per flush.
- **Logging.** Each flush emits `diagnostics batch` with `documents`,
  `elapsed_ms`, and the stage times, at `warn` from 500 ms. Publishing used to
  be inside the notification's time, so without the `warn` a slow refresh
  would have stopped being reported. An edit's `index_ms` is on whatever
  indexed it.
- **Barrier** commits and flushes before it acknowledges.

### Fixture migration

The run after Wave 1 (`just test --no-fail-fast`, 20,400 tests) failed 4:

| Test | Cause | Resolution |
| --- | --- | --- |
| `logging_tests::an_edit_logs_its_indexing_time_and_a_request_does_not` | asserts the old place of `index_ms` | replaced by two tests |
| `workspace_file_list::path_diagnostics_wait_for_the_file_list` | a response taken as proof of publication | `barrier()` |
| `inbox::a_ready_result_is_handled_between_queued_messages` | the second document's preparation is now queued by the flush | `barrier()` in the helper |
| `typed_load_data_editor::an_expiry_is_handled_while_messages_wait` | the replacement job is queued by the flush, not the timer | a third hold and a 500 ms advance show the expiry was handled at the first hold's end |

The spec expected ten; `flush_server` ending in a barrier covered the rest.
Reading every remaining wait found others that passed by luck, now on
`barrier()`: in `schema_slots_editor`, `typed_list_editor`,
`typed_load_data_editor`, `undeclared_member`, `registry_preparation`,
`searched_candidates`, `startup_preparation`, and the `settle` helpers of
`index_build` and `index_store_live` (whose parse counts a late refresh would
have changed). `registry_jobs_until_idle` now sends barriers, because a job's
publication can queue another job.

### Requirement to test

| Requirement | Test |
| --- | --- |
| R13 a request reads the edit before it | `coalescing::requests_between_edits_read_the_edit_before_them_and_only_the_last_is_published` |
| R13 a background result reads it | `coalescing::a_background_result_behind_an_edit_sees_it` |
| R13 a parked request resumes on current text | `coalescing::a_parked_request_resumes_against_the_current_text` |
| R14, R15 a burst coalesces | `coalescing::twenty_queued_changes_publish_the_last_version_in_at_most_two_batches` |
| R14 close and reopen | `coalescing::closing_drops_the_pending_publication_and_reopening_starts_again` |
| R15 500 ms limit, both sides | `coalescing::a_refresh_that_waited_500_ms_publishes_before_the_next_message`, `coalescing::a_burst_shorter_than_500_ms_publishes_once` |
| R15 an expiry between messages | `typed_load_data_editor::an_expiry_is_handled_while_messages_wait` |
| R16 shutdown | `coalescing::shutdown_drops_the_pending_publication`, `stdio_subprocess::nothing_is_published_after_the_shutdown_response` |
| R17, R18 barrier | `coalescing::a_barrier_publishes_whatever_is_queued_behind_it`, `coalescing::an_earlier_barriers_token_does_not_stand_for_a_later_edits_publication` |
| R18a cold sessions, one preparation | `registered_error_codes::cold_sessions`, `user_event_occurrences` (unchanged, passing) |
| R8 | `logging_tests::an_edits_indexing_is_logged_by_the_batch_that_publishes_it`, `…_by_the_request_that_needed_it` |

Two commit points and the 500 ms limit were removed in turn to check the tests:
removing the request commit, the background-result commit, or the limit fails
exactly the test above. The first two tests passed under that check as first
written, because a hover reads only the text; they now read the index.

Not tested by name: `exit` without `shutdown` and a disconnect drop the set by
the same return from the loop as `shutdown`. The existing stdio tests cover
that they end the process.

### Verification (Linux)

| Bracket | Run | Result |
| --- | --- | --- |
| 1 | `just test-slice` over the changed and new test modules | pass; the timing-sensitive ones (114 tests) six times over |
| 2 | `just test --no-fail-fast` in `darkmatter/` | 20,412 passed, 10 skipped, none slow |
| 2 | `just lint` in `darkmatter/` | pass |
| 2 | `just check-tier-coverage darkmatter` | none stranded |
| 3 | skipped | no package depends on `darkmatter-lsp` |

The cross-OS check is left to the final phase: no OS-specific code, path
handling, file access, or process spawning changed. The input robustness
matrix does not apply: nothing that reads a file format or configuration
changed.

## Phase 4

This phase only touches `darkmatter-lsp`, so `packages` is unchanged.

### What changed

- **Graph facts** (`graph/facts.rs`). One number per document for everything
  its diagnostics take from other documents: link and heading targets, wiki
  resolution, portability twins, the contents of included files, cycles.
- **Owners.** Schema inputs, YAML contracts, and slots now report which
  documents read a changed file (`InputOwners`), and whether a trigger
  registry went stale, which still refreshes everything.
- **Affected set** (`ServerState::request_affected`). Open, edit, close, save,
  and watched content changes refresh the documents whose recorded inputs or
  graph facts moved. Anything that can make a file appear or disappear, and
  every shared cause, still refreshes all.
- **Flush order.** `flush_refresh` commits edits, then takes the pending set.

### Departures from the plan

- The facts are compared with those each document's diagnostics were computed
  from, not with a snapshot taken before the change (see
  `decisions-for-review`).
- A probed location a watcher reports counts as stale without comparing it:
  the recorded presence is taken after preparation, so a file created
  meanwhile would look unchanged.
- The files providers read are recorded by path only.

### Bug found and fixed

A link to a missing heading of a *closed* file stayed broken after the heading
was added on disk. The parse of that file was stale, and only resolved links
named the files to parse again. `target_paths` now names those of unresolved
fragment and wiki-heading links too. It was there before this phase.

### Limits

- Contexts still drop on every watched change in the test workspaces, which
  refreshes all, so the watched-creation tests do not isolate
  `changes_existence`. `holds_on_disk`, which it calls, has a unit test.

### Validation

| Requirement | Test |
| --- | --- |
| Facts per input: heading, wiki candidate, target, transitive include, cycle, unaffected sibling, identical snapshots | `graph::facts::tests` (10) |
| Open, edit, and close publish that document alone | `affected_refresh::opening_editing_and_closing_a_document_publishes_it_alone`, `closing_an_unedited_buffer_publishes_none_of_its_referrers` |
| Broken and restored heading | `a_heading_edited_away_and_back_...`, `a_reported_edit_of_a_closed_file_...` |
| Second wiki candidate, opened or reported | `a_second_wiki_candidate_opened_...`, `a_reported_second_wiki_candidate_...` |
| Transitive inclusion and cycle | `an_edit_publishes_every_document_that_includes_it_...` |
| Schema edit then close | `an_unsaved_schema_edit_and_its_close_...` |
| Slot reads a buffer; read changes mid-job | `an_unsaved_buffer_a_schema_slot_reads_...`, `a_slot_result_whose_read_changed_...` |
| Sequence finding cleared by edit and by close | `a_sequence_finding_is_cleared_...` (2) |
| Refresh-all cases | `a_saved_trigger_...`, `an_unsaved_kind_definition_...`, `a_reported_missing_link_target_...` |
| Probed, unchanged, failed, and unrelated inputs | `overlay::tests` (6 new), `slot_jobs::tests` |

| Run | Result |
| --- | --- |
| `just test --no-fail-fast` in `darkmatter/` (Linux) | 20,445 passed, 10 skipped, none slow |
| `just lint`, `just check-tier-coverage` | pass |
| `just cross-check darkmatter-lsp --os macos` | 2,561 passed |
| `just cross-check darkmatter-lsp --os windows` | 2,556 passed, second run |
| `just cross-check darkmatter-lsp --os wsl` | 2,560 passed, second run |

Bracket 3 was skipped: no package depends on `darkmatter-lsp`.

The macOS run came before the last edits, which touch only test code (below,
and two Clippy fixes).

Two first runs failed:

- **Windows:** `an_edits_indexing_is_logged_by_the_batch_that_publishes_it`, a
  race in a Phase 3 test. Its clock advances on every read, and startup's
  registry worker reads it too. The test now waits for startup to end, as its
  neighbor did.
- **WSL2:** eight tests hit the fixture's 10 s startup limit. The Windows and
  WSL2 checks ran at the same time, and 162 tests there took over 5 s. All
  pass when the WSL2 check runs alone, where none is slow. Nothing was
  changed for it. Run those two checks one after the other.

## Phase 5

This phase only touches `darkmatter-lsp`, so `packages` is unchanged.

### What changed

- **Analysis memo** (`router/analysis_memo.rs`). One entry per open document
  holds its overlay and the provider diagnostics. All requests and refreshes
  go through it.
- **State counter** (`ServerState::state_changed`). Advanced at the dispatch
  points R27 lists. A test message and a plain request never advance it.
- **Install stamp** (`OverlayState::installed_stamp`). Counts what background
  workers have installed, so a result the dispatch thread has not heard of
  yet still retires the old analysis.
- **Recorded reads.** They are now recorded wherever the providers run, so a
  refresh that reuses a request's diagnostics keeps them. Graph facts are
  stored by refreshes only.

### Departures from the plan

- **The slot part of the stamp is read after the build**, the rest before it.
  Building an overlay can itself ask the slot worker for a job, which changes
  that part; read before, the next request would always build again. Slot
  state changes only on the dispatch thread, so nothing is missed.
- **The kept graph is a weak reference** where R28 says the same `Arc`. It
  identifies the graph as well, and frees a replaced one's contents.
- **The context generation is also checked**, for a folder that appears
  without any message.
- **The slow-validation log needed work.** It only counted what a refresh
  ran. A request that analyzed first would have hidden a slow schema, so its
  timings are now kept and logged by the refresh that publishes them.

### Tests

Each new behavior's test was also run with that behavior removed, and failed,
where the table says so.

| Behavior | Test | Fails without it |
| --- | --- | --- |
| Five requests do no work | `analysis_reuse::requests_on_a_published_document_analyze_nothing` | not tried |
| Parsing a target reruns diagnostics only | `a_request_that_reads_a_referenced_document_...` | yes |
| Installed but unreported registry | `a_registry_installed_but_not_yet_reported_...` | yes |
| A refresh publishes a request's analysis | `a_refresh_publishes_the_analysis_of_the_request_before_it` | yes |
| Close and reopen | `a_reopened_document_is_analyzed_again` | not tried |
| `executeCommand` | `a_command_makes_the_document_analyzed_again` | yes |
| Waiting on a slot job | `requests_reuse_an_analysis_that_waits_for_a_schema_slot` | yes |
| Evidence follows the snapshot (R29a) | `a_reused_finding_keeps_the_excerpt_...` | not tried |
| Stamp per install kind | `overlay::tests::each_kind_of_install_changes_the_stamp_...` | not tried |
| Slow-validation log | `validation_timing_log::a_validation_a_request_ran_...` | yes |
| Updated | `editor_work_counts`, `router::logging_tests` (2), `recursive_schema_editor` (1) | |

The unreported-registry test counts an overlay build caused by *another*
scope's install. The document's own scope cannot be caught in that state: its
worker reports as soon as it installs. The stamp counts every scope, so the
test still exercises it.

No parser or configuration reader changed, so the input robustness matrix
does not apply.

| Run | Result |
| --- | --- |
| `just test --no-fail-fast` in `darkmatter/` (Linux) | 20,455 passed, 10 skipped, none slow |
| `just lint`, `just check-tier-coverage darkmatter` | pass |

Bracket 1 was run as named slices of the new and edited tests, without
`hug blast-radius`. Bracket 3 was skipped: no package depends on
`darkmatter-lsp`. No cross-OS check was run: nothing here is OS-specific or
changes paths, file access, or processes. That is left to the final phase.
