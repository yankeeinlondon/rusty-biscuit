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
message-to-agent: |-
    Phase 3 is done. What Phase 4 needs:

    1. Handlers no longer publish. They call `ServerState::request_refresh`
       (one document) or `request_refresh_all`, which fill
       `ServerState::pending` (`src/router/pending_refresh.rs`).
       `Router::flush_if_due`, last in each loop turn, calls
       `Router::flush_refresh`. The private `refresh_diagnostics` and
       `refresh_all_diagnostics` run inside a flush only.
    2. Every call site that refreshed everything still does
       (`request_refresh_all`). Phase 4 narrows those: they are `didOpen`,
       `didClose`, `didSave`, `apply_watched_changes`, and `apply_change`,
       plus the shared-input causes R25 keeps.
    3. `didChange` only stores text and marks the document edited.
       `ServerState::commit_edits` then runs `note_schema_buffer` and
       `index_buffer` for each edited document. That is the point to take
       R19's before and after snapshots for edits. It is reached from
       `dispatch`, from `commit_edits_between_messages` (background results,
       timers, responses), and from `flush_refresh`, which takes the pending
       set BEFORE it commits. Once `apply_change` stops requesting a full
       refresh, two things must hold: the edited document is requested when
       it is marked (otherwise the pending set is empty and nothing flushes),
       and documents found affected by a commit inside `flush_refresh` must
       join that same flush. Commit first, then take.
    4. `PendingRefresh::closed` drops a closing document's entry. While every
       close also requests a full refresh, no test can see it; Phase 4 makes
       it matter.
    5. The file-list handler flushes directly, so `FileListInstalled` still
       follows publication. `SlotPrepared` and `RegistryPrepared` no longer
       do: after them, use `barrier()`.
    6. Tests: `barrier()` publishes; a request's response proves nothing about
       publication. `barrier()` discards the startup events before its own.

    Still open for Phase 5: the hover assertions in
    `tests/l1/editor_work_counts.rs` describe today's lack of reuse and must
    become 0.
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
