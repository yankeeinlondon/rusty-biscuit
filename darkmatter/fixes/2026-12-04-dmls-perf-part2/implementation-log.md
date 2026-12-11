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
    - "sniff"
    - "simplified-schema"
    - "biscuit-file"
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
    - |-
        Two small additions to the file and schema libraries, which the plan
        did not expect.

        A document can name its schema as "%service.schema.yaml", meaning
        "search the folders for it". When a nearer match was created, the
        editor kept using the old one. The plan expected existing records of
        tried locations to notice this, but such a search tries no location by
        name, so nothing was recorded. The old habit of throwing away every
        cache on any file change had hidden it.

        Decided: the libraries now report which folders a search covered, and
        the server refreshes a document when a schema-like file (YAML, JSON, or
        one with the same name as a file already read) changes below one.

        Alternative: keep rebuilding everything when any YAML file is created.
        No library change, but it gives back part of this phase's speedup.

        To change it: `search_roots` in both libraries and `found_by_search`
        in the server's `overlay/mod.rs`.
    - |-
        Seven assertions in existing tests were edited because they expected
        work this phase removes.

        Six waited for diagnostics to be published again after a change that
        alters none of them: a file reported with the same bytes, an unrelated
        YAML file, and a linked file's summary. One counted two rebuilds after
        a package manifest change, where the folder above the repository no
        longer rebuilds.
        Decided: the unchanged-file and unrelated-file tests now assert that
        nothing is published, the summary tests only drop the wait (they still
        check the new hover), and the count is one.

        Alternative: none that keeps the goal of this phase.
    - |-
        Hover text that waits for a host's names keeps its inputs in memory.

        A host, such as Claudine, now has its hover wording prepared after
        the diagnostics. When that wording is ready, each open document that
        was read earlier has its own hover text worked out again, once, from
        the file texts it was first read from.

        Decided: keep those texts until that happens, and do the work at the document's next request, on the
        server's main thread. Nothing is read from disk, so hover can never
        describe different files than the diagnostics did.

        Alternative: do it on the background thread. The first hover would
        never pay for it, but it would need a second kind of background
        result per document, with its own "has the document changed since"
        check.

        To change it: `CachedSchema::present` and `YamlContracts::present`.
    - |-
        The plan asked for one of the new tests to show a change in a document
        that has no frontmatter. No such change is possible.

        A registered host has to recognize a document by a frontmatter key,
        so a document without frontmatter never belongs to one, and its hover
        never shows a host's types.

        Decided: the test shows that such a document's hover stays the same
        and that it is not published again, and the server does no extra
        bookkeeping for it.

        Alternative: the plan's bookkeeping, which nothing could ever use.

        To change it: the `unframed_host` function, if a host may one day
        recognize a document by its path alone.
    - |-
        A host's hover wording is not prepared until the server has finished
        starting up.

        Startup prepares schemas in two steps, with a short gap between
        them. The wording job could slip into that gap and delay the second
        step, although it is meant to run last.

        Decided: the job is not queued until startup is done.

        Alternative: make the queue reserve a place for the second step.
        Hover wording could then start a little earlier in a workspace with
        very many files, for more bookkeeping.

        To change it: one condition in `Router::queue_presentations`.
    - |-
        Many tests no longer prepare a host's hover wording.

        About 100 tests took over 5 seconds on Windows or WSL, half of it
        spent on that wording, which they do not check.

        Decided: a test-only switch on the server skips it, for tests that
        compare only diagnostics, completion names, or error-code text.
        Tests that read a host's hover text still prepare it.

        Alternative: prepare it in every test, and accept slower tests.

        To change it: replace `start_unpresented` with
        `start_with_snapshot` in five test files.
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
source_files_during_phase_6:
    - "biscuit-file/lib/src/file_reference/mod.rs"
    - "biscuit-file/lib/tests/l1/detailed_resolution.rs"
    - "darkmatter/dmls/src/context.rs"
    - "darkmatter/dmls/src/overlay/mod.rs"
    - "darkmatter/dmls/src/overlay/yaml_contract.rs"
    - "darkmatter/dmls/src/router.rs"
    - "darkmatter/dmls/src/workspace/watch.rs"
    - "darkmatter/dmls/tests/l1/generation_reads.rs"
    - "darkmatter/dmls/tests/l1/referenced_targets.rs"
    - "darkmatter/dmls/tests/l1/repository_contexts.rs"
    - "darkmatter/dmls/tests/l1/workspace_file_list.rs"
    - "simplified-schema/lib/src/resolve.rs"
    - "simplified-schema/lib/src/resolve/buffers.rs"
    - "simplified-schema/lib/src/resolve/searched_tests.rs"
    - "simplified-schema/lib/src/resolve/select.rs"
    - "sniff/lib/src/filesystem/repo/detection.rs"
    - "sniff/lib/src/filesystem/repo/mod.rs"
    - "sniff/lib/src/filesystem/repo/nested.rs"
    - "sniff/lib/src/filesystem/repo/polyglot.rs"
    - "sniff/lib/src/filesystem/repo/discovery_inputs.rs"
docs_updated_during_phase_6:
    - "biscuit-file/docs/topics/file-references.md"
    - "darkmatter/docs/lsp/architecture.md"
    - "darkmatter/docs/lsp/configuration.md"
    - "darkmatter/docs/lsp/features.md"
    - "darkmatter/docs/lsp/indexing.md"
    - "simplified-schema/docs/topics/selecting-schema-files.md"
    - "sniff/docs/sniff-library-architecture.md"
docs_created_during_phase_6: []
skills_files_updated_during_phase_6:
    - ".claude/skills/biscuit-file/references/file-references.md"
    - ".claude/skills/darkmatter/dmls.md"
    - ".claude/skills/sniff/remote-and-repository.md"
source_files_during_phase_7:
    - "darkmatter/dmls/src/overlay/analysis.rs"
    - "darkmatter/dmls/src/overlay/event_views.rs"
    - "darkmatter/dmls/src/overlay/hosts.rs"
    - "darkmatter/dmls/src/overlay/mod.rs"
    - "darkmatter/dmls/src/overlay/schema.rs"
    - "darkmatter/dmls/src/overlay/yaml_contract.rs"
    - "darkmatter/dmls/src/overlay/yaml_document.rs"
    - "darkmatter/dmls/src/registry_jobs.rs"
    - "darkmatter/dmls/src/router.rs"
    - "darkmatter/dmls/src/router/analysis_memo.rs"
    - "darkmatter/dmls/src/work_counters.rs"
    - "darkmatter/dmls/tests/common/mod.rs"
    - "darkmatter/dmls/tests/l1/host_presentations.rs"
    - "darkmatter/dmls/tests/l1/main.rs"
    - "darkmatter/dmls/tests/l1/registered_error_codes.rs"
    - "darkmatter/dmls/tests/l1/registered_yaml_kinds.rs"
docs_updated_during_phase_7:
    - "darkmatter/docs/lsp/architecture.md"
    - "darkmatter/docs/lsp/indexing.md"
docs_created_during_phase_7: []
skills_files_updated_during_phase_7:
    - ".claude/skills/darkmatter/dmls.md"
source_files_during_phase_8:
    - "darkmatter/dmls/src/registry_jobs.rs"
    - "darkmatter/dmls/src/router.rs"
    - "darkmatter/dmls/tests/common/mod.rs"
    - "darkmatter/dmls/tests/l1/claudine_editor_parity.rs"
    - "darkmatter/dmls/tests/l1/claudine_schema_discovery.rs"
    - "darkmatter/dmls/tests/l1/claudine_schema_key_parity.rs"
    - "darkmatter/dmls/tests/l1/current_member_diagnostics.rs"
    - "darkmatter/dmls/tests/l1/host_presentations.rs"
    - "darkmatter/dmls/tests/l1/main.rs"
    - "darkmatter/dmls/tests/l1/registered_error_codes.rs"
    - "darkmatter/dmls/tests/l1/work_amount.rs"
docs_updated_during_phase_8:
    - "darkmatter/dmls/README.md"
    - "darkmatter/dmls/docs/diagnostics.md"
    - "darkmatter/dmls/docs/file-references.md"
    - "darkmatter/dmls/docs/hover.md"
    - "darkmatter/docs/lsp/architecture.md"
    - "darkmatter/docs/lsp/indexing.md"
    - "darkmatter/docs/topics/schemas/dmls-schema-support.md"
    - "darkmatter/docs/use-skills/use-dmls/SKILL.md"
    - "darkmatter/docs/use-skills/use-dmls/features.md"
    - "darkmatter/docs/use-skills/use-dmls/schemas.md"
docs_created_during_phase_8: []
skills_files_updated_during_phase_8:
    - ".claude/skills/darkmatter/dmls.md"
    - ".claude/skills/darkmatter/testing.md"
source-code:
    - "biscuit-file/lib/src/file_reference/mod.rs"
    - "biscuit-file/lib/tests/l1/detailed_resolution.rs"
    - "darkmatter/dmls/src/config/mod.rs"
    - "darkmatter/dmls/src/context.rs"
    - "darkmatter/dmls/src/diagnostics/publisher.rs"
    - "darkmatter/dmls/src/diagnostics/scheduler.rs"
    - "darkmatter/dmls/src/graph/facts.rs"
    - "darkmatter/dmls/src/graph/invalidate.rs"
    - "darkmatter/dmls/src/graph/mod.rs"
    - "darkmatter/dmls/src/inbox.rs"
    - "darkmatter/dmls/src/lib.rs"
    - "darkmatter/dmls/src/overlay/analysis.rs"
    - "darkmatter/dmls/src/overlay/event_views.rs"
    - "darkmatter/dmls/src/overlay/hosts.rs"
    - "darkmatter/dmls/src/overlay/mod.rs"
    - "darkmatter/dmls/src/overlay/registry.rs"
    - "darkmatter/dmls/src/overlay/schema.rs"
    - "darkmatter/dmls/src/overlay/yaml_contract.rs"
    - "darkmatter/dmls/src/overlay/yaml_document.rs"
    - "darkmatter/dmls/src/providers/mod.rs"
    - "darkmatter/dmls/src/registry_jobs.rs"
    - "darkmatter/dmls/src/request_timing.rs"
    - "darkmatter/dmls/src/router.rs"
    - "darkmatter/dmls/src/router/analysis_memo.rs"
    - "darkmatter/dmls/src/router/logging_tests.rs"
    - "darkmatter/dmls/src/router/pending_refresh.rs"
    - "darkmatter/dmls/src/slot_jobs.rs"
    - "darkmatter/dmls/src/validation_timing.rs"
    - "darkmatter/dmls/src/work_counters.rs"
    - "darkmatter/dmls/src/workspace/watch.rs"
    - "darkmatter/dmls/tests/common/mod.rs"
    - "darkmatter/dmls/tests/fixtures/formatting/dmls.toml"
    - "darkmatter/dmls/tests/fixtures/formatting/settings.json"
    - "darkmatter/dmls/tests/l1/affected_refresh.rs"
    - "darkmatter/dmls/tests/l1/analysis_reuse.rs"
    - "darkmatter/dmls/tests/l1/claudine_editor_parity.rs"
    - "darkmatter/dmls/tests/l1/claudine_schema_discovery.rs"
    - "darkmatter/dmls/tests/l1/claudine_schema_key_parity.rs"
    - "darkmatter/dmls/tests/l1/coalescing.rs"
    - "darkmatter/dmls/tests/l1/current_member_diagnostics.rs"
    - "darkmatter/dmls/tests/l1/editor_work_counts.rs"
    - "darkmatter/dmls/tests/l1/generation_reads.rs"
    - "darkmatter/dmls/tests/l1/host_presentations.rs"
    - "darkmatter/dmls/tests/l1/inbox.rs"
    - "darkmatter/dmls/tests/l1/index_build.rs"
    - "darkmatter/dmls/tests/l1/index_store_live.rs"
    - "darkmatter/dmls/tests/l1/lsp_session.rs"
    - "darkmatter/dmls/tests/l1/main.rs"
    - "darkmatter/dmls/tests/l1/recursive_schema_editor.rs"
    - "darkmatter/dmls/tests/l1/referenced_targets.rs"
    - "darkmatter/dmls/tests/l1/registered_error_codes.rs"
    - "darkmatter/dmls/tests/l1/registered_yaml_kinds.rs"
    - "darkmatter/dmls/tests/l1/registry_preparation.rs"
    - "darkmatter/dmls/tests/l1/repository_contexts.rs"
    - "darkmatter/dmls/tests/l1/retired_debounce_setting.rs"
    - "darkmatter/dmls/tests/l1/schema_slots_editor.rs"
    - "darkmatter/dmls/tests/l1/searched_candidates.rs"
    - "darkmatter/dmls/tests/l1/startup_preparation.rs"
    - "darkmatter/dmls/tests/l1/stdio_subprocess.rs"
    - "darkmatter/dmls/tests/l1/typed_list_editor.rs"
    - "darkmatter/dmls/tests/l1/typed_load_data_editor.rs"
    - "darkmatter/dmls/tests/l1/undeclared_member.rs"
    - "darkmatter/dmls/tests/l1/validation_timing_log.rs"
    - "darkmatter/dmls/tests/l1/work_amount.rs"
    - "darkmatter/dmls/tests/l1/workspace_file_list.rs"
    - "darkmatter/dmls/tests/l1/workspace_formatting_settings.rs"
    - "simplified-schema/lib/src/resolve.rs"
    - "simplified-schema/lib/src/resolve/buffers.rs"
    - "simplified-schema/lib/src/resolve/searched_tests.rs"
    - "simplified-schema/lib/src/resolve/select.rs"
    - "sniff/lib/src/filesystem/repo/detection.rs"
    - "sniff/lib/src/filesystem/repo/discovery_inputs.rs"
    - "sniff/lib/src/filesystem/repo/mod.rs"
    - "sniff/lib/src/filesystem/repo/nested.rs"
    - "sniff/lib/src/filesystem/repo/polyglot.rs"
documentation:
    - "biscuit-file/docs/topics/file-references.md"
    - "darkmatter/dmls/README.md"
    - "darkmatter/dmls/docs/diagnostics.md"
    - "darkmatter/dmls/docs/features.md"
    - "darkmatter/dmls/docs/file-references.md"
    - "darkmatter/dmls/docs/hover.md"
    - "darkmatter/docs/lsp/architecture.md"
    - "darkmatter/docs/lsp/configuration.md"
    - "darkmatter/docs/lsp/features.md"
    - "darkmatter/docs/lsp/indexing.md"
    - "darkmatter/docs/topics/schemas/dmls-schema-support.md"
    - "darkmatter/docs/use-skills/use-dmls/SKILL.md"
    - "darkmatter/docs/use-skills/use-dmls/configuration.md"
    - "darkmatter/docs/use-skills/use-dmls/features.md"
    - "darkmatter/docs/use-skills/use-dmls/schemas.md"
    - "simplified-schema/docs/topics/selecting-schema-files.md"
    - "sniff/docs/sniff-library-architecture.md"
completed-phase: 8
implemented: true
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

## Phase 6

Adds `sniff`, `simplified-schema`, and `biscuit-file` to `packages`.

### What changed

- **Sniff discovery inputs** (`discovery_inputs.rs`): the names, globs, path
  test, and walk for the files that decide a repository's packages.
- **Context drop.** Only Git metadata and discovery inputs drop contexts, and
  a drop refreshes everything. Ordinary files drop nothing.
- **Outside repositories.** A repository root no workspace folder holds gets
  its own watch, or a comparison on each save when the client cannot watch it
  or rejects the watch.
- **Search folders.** A recursive (`%`) schema reference now records the
  folders it searched, from `biscuit-file` through `simplified-schema` to the
  caches in DMLS.

### Departures from the plan

- **`%` references needed library changes.** R22 expected recorded probes to
  catch a closer match. A recursive search records none, so `search_roots`
  was added. See `decisions-for-review`.
- **A created or deleted file outside the list re-resolves the graph** when
  nothing dropped. An image or data file a document links to was refreshed
  only by the old broad drop.

### Resolved limit

At this phase, a trigger registry whose payload used a `%` reference could
retain its previous selection when a nearer candidate appeared. The first
review established that even a reported candidate could leave it stale.
The subsequent repair records search folders and invalidates affected
registries, including preparations in flight.

**Correction, 2026-12-11:** the previous statement described this as a
current limitation confined to unwatched folders. That description is no
longer true and understated the original defect. Review 2 ran the
`generation_reads::trigger` file, folder, ancestor-folder, and deleted-folder
regressions and the registry's in-flight invalidation test; all passed.

### Tests

| Requirement | Test |
| --- | --- |
| R30, R31 | `repo::discovery_inputs::tests` (5) |
| R32 drop rule | `context::tests` (5) |
| R32 ordinary changes keep contexts | `repository_contexts::watched_ordinary_changes_keep_every_context` |
| R32 unrelated change does nothing | `an_unrelated_watched_change_does_no_work_for_an_open_document` |
| R32 `.git/HEAD`, `.git` | `a_watched_git_head_change_...`, `a_watched_git_entry_change_...` (new; only `.git/config` was covered) |
| R32 unlisted link target | `a_created_then_deleted_unlisted_file_refreshes_the_document_linking_it` |
| pnpm by watch and rescan | `a_watched_pnpm_...`, `a_rescanned_pnpm_membership_change_moves_the_package_scope` |
| R33 `go.work` by watch (asserts the registration) and rescan | `a_watched_go_work_above_...`, `a_rescanned_go_work_above_...` |
| R33 rejected watch, no relative patterns, unreported first scan | `a_client_that_rejects_...`, `a_client_without_relative_patterns_...` |
| R33, R34 registration and scan | `workspace::watch::tests` |
| Closer match created (Markdown, YAML) | `generation_reads::a_reported_closer_match_...` (2) |
| Winning match deleted (Markdown, YAML) | `generation_reads::a_deleted_winning_match_...` (2) |
| Search folders | `detailed_resolution::{probed_paths_omits_recursive_search_roots, search_roots_is_empty_...}`, `searched_tests::a_recursive_reference_records_the_folders_it_searched` |

That a listed `pnpm-workspace.yaml` still updates disk facts has no test of
its own. No parser or configuration reader changed.

### Runs

| Run | Result |
| --- | --- |
| `just test --no-fail-fast` in `sniff/` (Linux) | 3,980 passed, 38 skipped |
| Same in `biscuit-file/` | 1,352 and 6 passed |
| Same in `simplified-schema/` | 2,811 passed |
| Same in `darkmatter/` | 20,467 passed, 5 failed, 10 skipped |
| `just lint` in all four | pass |
| `just check-tier-coverage` for `darkmatter` and `sniff` | pass |

The five failures were the tests edited above. After the edits, a slice of
their two modules passed (64 tests); the full suite was not repeated, because
only those two test files changed after it.

Bracket 1 was run as named slices of the new and edited tests. Bracket 2 is
the four area suites. Bracket 3 was skipped: `hug blast-radius` shows only
additions to exported items in the three libraries.

### Cross-OS

`just cross-check`, whole L1 suites, first attempt, no failures:

| Package | Windows | WSL2 | macOS |
| --- | --- | --- | --- |
| `sniff` | 2,871 | 2,963 | 2,987 |
| `biscuit-file` | 1,273 | 1,282 | 1,282 |
| `simplified-schema` | 2,810 | 2,811 | 2,811 |
| `darkmatter-lsp` | 2,582 | 2,587 | 2,588 |

Counts are tests passed.

**Slow tests.** On WSL2 only, 47 `darkmatter-lsp` tests took 5 s or more, up
to 10.7 s: `claudine_editor_parity` (21), `current_member_diagnostics`
(10), `registered_error_codes` (10), `edit_action_editor` (3),
`lifecycle_host_profile::resume_pacing` (2), and
`providers::frontmatter::sequence_tests` (1). None was added or edited here.
The run overlapped the Windows checks; that this was the cause was not tested.
No test was slow on Linux, macOS, or Windows.

## Phase 7

Deferred host presentation: the wording hover and completion use for a
registered host's types is prepared after diagnostics, in the registry
worker's lowest-priority lane, and its arrival changes those views alone.

**Departures from the plan.**

- R38 says each cache records the presentation revision. Each cache instead
  holds an "awaited" record: the installed host version and the retained
  inputs. The global revision is only in `InstalledStamp`, as R28 asks. A
  cache whose host has not changed cannot be woken by another host's
  revision.
- The projection moved from `SchemaBundle` to `DocumentOverlay`. Replacing
  the bundle would have replaced the analysis, and with it the occurrences
  reused findings look up (R29a).
- `Internal::PresentationPrepared` does not advance `state_epoch` (R27 says
  every internal event does). It could not give zero diagnostic runs
  otherwise.
- The frontmatter-less cache records nothing: a registration whose trigger
  would match a document without a key is refused
  (`integration/always-true`), so no host view reaches that cache.
- A job held at the gate cannot be overtaken by a reload, because one worker
  runs both. "Supersede" is therefore tested in two parts: the session test
  publishes a release while the first job is held, and a unit test refuses a
  job whose version was replaced.

**Requirements and their tests** (`tests/l1/host_presentations.rs` unless
named):

| Requirement | Test |
| --- | --- |
| R35, R36, R38: ordinary view first, then the projection, with no publish, diagnostic run, overlay build, contract preparation, schema read, or host load; Markdown, frontmatter-less, and whole-YAML | `an_installed_presentation_changes_hover_and_completion_alone` |
| R29a: a kept warning still explains itself | the same test's `warning` view |
| R37: newer release wins | `a_newer_release_replaces_the_presentation_of_the_last`; `overlay::hosts::tests::a_presentation_is_installed_for_the_registrations_it_presents_alone` |
| R37: a failure is settled | `overlay::hosts::tests::a_failed_presentation_is_settled_and_changes_no_revision` |
| R35: unchanged reload | `an_unchanged_reload_prepares_no_second_presentation` |
| R36: priority, one per configuration, shutdown | `a_documents_job_runs_before_a_queued_presentation`; `registry_jobs::tests::{a_presentation_runs_after_every_other_job_whatever_was_queued_first, a_newer_presentation_replaces_the_one_queued_for_its_configuration_alone, presentations_are_counted_apart_and_shutdown_drops_them}` |
| R18a | `registered_error_codes::cold_sessions` (both tests), `user_event_occurrences::authored_typo_keeps_legacy_range_and_prepares_passive_shipped_message` unchanged |
| R39 | every test above; `initialize` and `wait_for_registry_jobs` wait for presentations |

Not tested: the wording a whole YAML document keeps when preparing it a
second time fails.

**Checks.** Bracket 1: `just test-slice` over the new modules, repeated 5
times without a failure. Bracket 2: `just test --no-fail-fast` from
`darkmatter/`, 20,481 passed, 10 skipped (all pre-existing); `just lint` and
`just check-tier-coverage darkmatter` pass. Bracket 3: nothing depends on
`darkmatter-lsp`, so none. No test took 5 s or more. Other operating systems
were left to the final phase: no OS-specific code, path handling, or process
spawning changed.

## Phase 8

**Requirement to test.** All are L1 in `darkmatter/dmls/tests/l1/` unless
named otherwise.

| Spec | Passing tests |
| --- | --- |
| Counter table, 4 rows | `work_amount::{one_body_edit_analyzes_and_publishes_the_edited_document_alone, five_requests_after_an_edit_analyze_nothing_more, twenty_staged_edits_refresh_at_most_twice_and_publish_the_last, a_watched_change_to_an_unrelated_document_costs_nothing}` (new) |
| 1, edits refresh what they reach | `affected_refresh::opening_editing_and_closing_a_document_publishes_it_alone`, `::an_edit_publishes_every_document_that_includes_it_and_the_cycle_it_opens_and_clears` |
| 2, updates and clears | the rest of `affected_refresh`; `repository_contexts::an_unrelated_watched_change_does_no_work_for_an_open_document` |
| 3, coalescing and 500 ms | `coalescing::{twenty_queued_changes_publish_the_last_version_in_at_most_two_batches, a_refresh_that_waited_500_ms_publishes_before_the_next_message, a_burst_shorter_than_500_ms_publishes_once, a_parked_request_resumes_against_the_current_text}` |
| 4, cancellation and shutdown | `inbox::{a_request_cancelled_before_dispatch_does_no_work, a_request_cancelled_before_dispatch_starts_no_index_build}`; `stdio_subprocess::{shutdown_and_exit_queued_behind_a_burst_end_the_process_cleanly, nothing_is_published_after_the_shutdown_response}` |
| 5, analysis reuse | `analysis_reuse::*` (8 tests) |
| 6, contexts and closer schemas | `repository_contexts::{watched_ordinary_changes_keep_every_context, a_watched_pnpm_membership_change_moves_the_package_scope, a_watched_go_work_above_the_workspace_moves_the_package_scope}`; `generation_reads::a_reported_closer_match_*` (2) and `::a_deleted_winning_match_*` (2), all with a stable context count |
| 7, presentation after diagnostics | `host_presentations::*` (5 tests, one new) |
| 8, retired setting | `retired_debounce_setting::*` (4); `debounce_ms` occurs outside specs only in that test |

**Departure from the spec.** A file appearing or disappearing refreshes every
open document (plan rule R25), since nothing records which documents asked
whether a file exists.

**A defect found by the gate and fixed.** The first full run failed
`host_presentations::an_installed_presentation_changes_hover_and_completion_alone`
(one job stuck for 10 s; 0.2 s and passing alone). It was not load: a
presentation queued during startup could take the worker between startup's
two phases, so the second phase waited behind it. Running 64 copies at once
reproduced it at once. `Router::queue_presentations` now queues none until
startup is done. `startup_finishes_before_a_presentation_is_queued` fails
without the fix; 1,600 loaded runs of four tests then passed.

**Docs.** Corrected pages that still described a context dropped by any saved
file (`dmls/docs/file-references.md`, `diagnostics.md`,
`docs/lsp/architecture.md`), publishing per change (`diagnostics.md`), and
unsaved `$schema` edits that apply only after a save, which
`affected_refresh::an_unsaved_schema_edit_and_its_close_publish_the_document_the_schema_judges`
disproves (`dmls-schema-support.md`, `indexing.md`, the caller skill). No
OS-specific fact was learned, so the `os` skill is unchanged.

**Found in this phase, subsequently repaired.** Ordinary composition writes
links between a skill's own files in repository coordinates. The repaired
`just publish-skills` rebases those destinations to the installed skill,
including fragments and files in subfolders.

**Correction, 2026-12-11:** the previous statement that publication leaves
these links broken no longer describes the implementation. Review 2 freshly
published the Darkmatter and Claudine skills to a temporary directory
outside the checkout. The public `md validate refs` command accepted all
three entry pages (10, 6, and 8 links), and a separate check found all 43
neighboring-file destinations present. The relocation regression also
passed through `just test-slice`.

**Gates on Linux.** `darkmatter/`: `just test --no-fail-fast` 20,486 passed,
10 skipped, none slow; `just test-l2` passed; `just lint` and
`just check-tier-coverage darkmatter` passed. `sniff/` (3,980),
`simplified-schema/` (2,811 and 2,333), and `biscuit-file/` (1,352 and 6)
passed `just test` and `just lint`. L2 and those three areas ran before the
last test-speed change, which touches only `dmls`.

- Bracket 1: the `host_presentations` and `work_amount` slices.
- Bracket 2: the areas above, in full.
- Bracket 3: skipped. `hug blast-radius` in `darkmatter/dmls` reports no
  exported signature change, and the one later addition is a field of
  `StartupHooks`, whose crate nothing depends on.

**Cross-OS.** Needed: the plan changed path handling and file watching. Each
package's whole L1 suite ran; no failures anywhere. `darkmatter-lsp` ran
twice, the second time on the final code.

| Package | macOS | Windows | WSL2 |
| --- | --- | --- | --- |
| darkmatter-lsp | 2,602 | 2,596 | 2,601 |
| sniff | 2,987 | 2,871 | 2,963 |
| simplified-schema | 2,811 | 2,810 | 2,811 |
| biscuit-file | 1,282 | 1,273 | 1,282 |

**Slow tests.** None on Linux or macOS. In the first run 162 were slow on
WSL2 and 126 on Windows, nearly all for one cause: each loads the real
Claudine host, and the server then prepared its hover wording, about as much
work again. Attempt 1 skipped that wording in tests of diagnostics and error
codes (`LspFixture::start_unpresented`); attempt 2 extended it to the
diagnostics and completion-label tests of `claudine_schema_discovery`. On
Linux, alone, such a test went from about 1.8 s to 1.0 s. 63 (WSL2) and 40
(Windows) are still slow. Times are from the package run on the rig, before →
after; none was measured alone there.

| Test | WSL2 (s) | Windows (s) |
| --- | --- | --- |
| `affected_refresh::a_sequence_finding_is_cleared_from_its_source_by_the_owners_close` | 7.0 → 6.4 | 9.5 → 7.1 |
| `affected_refresh::a_sequence_finding_is_cleared_from_its_source_by_the_owners_edit` | 9.6 → 5.8 | under 5 |
| `claudine_editor_parity::claudine_depth4_acting_stacks_run_no_actions_under_editor_requests` | 8.6 → 9.2 | 5.3 → 7.5 |
| `claudine_editor_parity::claudine_generated_verb_calls_run_no_actions_under_editor_requests` | 8.3 → 9.9 | 9.1 → 7.4 |
| `claudine_editor_parity::claudine_nonnullable_null_runs_no_actions_under_editor_requests` | 10.8 → 9.7 | 5.3 → 6.3 |
| `claudine_editor_parity::claudine_variadic_calls_run_no_actions_under_editor_requests` | 10.9 → 7.3 | 7.7 → 5.8 |
| `claudine_editor_parity::depth4_initialize_branches_offer_generated_verbs_but_not_shell` | 8.3 → 5.8 | under 5 |
| `claudine_editor_parity::depth4_start_else_branch_hovers_generated_verbs_and_parameters` | 6.4 → 5.5 | 5.0 → 6.8 |
| `claudine_editor_parity::depth4_start_then_branch_hovers_generated_verbs_and_parameters` | 8.3 → 6.3 | 5.3 → 6.2 |
| `claudine_editor_parity::the_cli_rejected_handwritten_action_malformed_template_is_rejected_at_each_template` | 7.9 → 5.0 | under 5 |
| `claudine_editor_parity::the_registered_loop_hovers_inline_and_completes_its_keys` | 8.5 → 10.5 | 5.1 → 5.8 |
| `claudine_schema_discovery::a_non_boolean_yolo_is_reported_at_yolo` | 10.2 → 5.0 | under 5 |
| `claudine_schema_discovery::a_registered_root_union_keeps_its_editor_declarations` | 10.7 → 8.5 | 7.0 → 7.8 |
| `claudine_schema_discovery::an_authored_redeclaration_wins_over_the_trigger_per_property` | 9.7 → 8.1 | 6.7 → 5.7 |
| `claudine_schema_discovery::markdown_states_completes_declared_template_and_observed_state_fields` | 8.0 → 6.1 | 7.4 → 6.4 |
| `claudine_schema_discovery::markdown_states_map_observation` | 8.4 → 7.3 | 6.7 → 6.4 |
| `claudine_schema_discovery::markdown_states_name_observation` | 7.0 → 7.4 | 4.8 → 5.3 |
| `claudine_schema_discovery::markdown_states_observes_a_list_and_retires_stale_findings_after_an_unsaved_change` | 10.1 → 7.6 | 5.0 → 5.3 |
| `claudine_schema_discovery::markdown_states_observes_all_authored_actions_without_evaluating_templates` | 6.8 → 7.9 | 4.7 → 5.4 |
| `claudine_schema_discovery::markdown_states_offset_observation` | 7.1 → 9.1 | under 5 |
| `claudine_schema_discovery::markdown_states_template_computed_name_observation` | 6.6 → 6.8 | 4.0 → 5.9 |
| `claudine_schema_discovery::markdown_states_template_empty_suffix_is_unavailable` | 8.7 → 5.2 | under 5 |
| `claudine_schema_discovery::markdown_states_template_expression_marker_missing_action` | 9.2 → 5.0 | under 5 |
| `claudine_schema_discovery::markdown_states_template_expression_marker_observation` | 7.9 → 9.4 | 6.9 → 6.9 |
| `claudine_schema_discovery::markdown_states_template_observation` | 7.7 → 8.4 | under 5 |
| `claudine_schema_discovery::markdown_states_template_shell_marker_observation` | 8.4 → 8.8 | 6.6 → 5.5 |
| `claudine_schema_discovery::markdown_states_whole_list_observation` | 7.1 → 6.8 | 6.5 → 5.7 |
| `claudine_schema_discovery::md_and_claudine_type_their_own_event_names` | 11.0 → 5.0 | under 5 |
| `claudine_schema_discovery::removed_sequence_keys_are_reported_at_their_paths` | 11.4 → 5.1 | under 5 |
| `claudine_schema_discovery::renamed_events_hover_with_the_claudine_name` | 7.4 → 7.2 | 7.4 → 6.4 |
| `claudine_schema_discovery::sequence_documents_use_the_state_trigger_or_the_yaml_kind` | 7.3 → 5.7 | under 5 |
| `claudine_schema_discovery::the_effective_schema_in_the_repository_is_the_registered_bundle` | 7.0 → 7.2 | under 5 |
| `claudine_schema_discovery::trigger_payload_keys_complete_without_a_schema` | 7.4 → 5.3 | under 5 |
| `claudine_schema_discovery::trigger_payload_properties_hover_without_a_schema` | 6.5 → 8.8 | under 5 |
| `claudine_schema_discovery::yolo_hovers_as_a_provider_request_separate_from_shell_approval` | 9.3 → 10.0 | 7.3 → 6.9 |
| `claudine_schema_key_parity::a_group_schema_cannot_declare_closed_group_keys` | 8.0 → 6.6 | under 5 |
| `claudine_schema_key_parity::a_task_containers_schema_does_not_declare_task_file_keys` | 11.7 → 6.1 | 5.5 → 5.8 |
| `claudine_schema_key_parity::referenced_markdown_group_and_yaml_publish_group_and_leg_keys` | 5.8 → 6.7 | under 5 |
| `claudine_schema_key_parity::referenced_markdown_task_and_yaml_use_the_same_closed_role` | 6.2 → 5.6 | under 5 |
| `claudine_schema_key_parity::utf16_crlf_publishes_the_runtime_findings` | 7.7 → 7.4 | under 5 |
| `claudine_task_guards::task_guards_check_pid_arguments_and_group_when_stays_unknown` | 11.7 → 8.9 | 7.0 → 6.2 |
| `claudine_task_guards::task_guards_group` | 6.9 → 11.4 | under 5 |
| `claudine_task_guards::task_guards_inline_sequence` | 7.5 → 7.0 | 5.9 → 8.7 |
| `claudine_task_guards::task_guards_leave_data_when_untyped` | 6.9 → 9.3 | 6.1 → 5.5 |
| `claudine_task_guards::task_guards_local_kind_keeps_registered_globals_out` | 5.6 → 7.3 | 5.5 → 6.0 |
| `claudine_task_guards::task_guards_malformed_yaml_expression_has_one_diagnostic` | 7.0 → 9.1 | under 5 |
| `claudine_task_guards::task_guards_markdown_root_lifecycle` | 9.3 → 6.8 | under 5 |
| `claudine_task_guards::task_guards_nested_lifecycle` | 6.6 → 8.9 | 4.5 → 8.4 |
| `claudine_task_guards::task_guards_root_block` | 11.0 → 7.5 | under 5 |
| `claudine_task_guards::task_guards_root_flow` | 6.4 → 9.8 | 3.9 → 7.5 |
| `claudine_task_guards::task_guards_root_folded` | 10.5 → 8.0 | under 5 |
| `claudine_task_guards::task_guards_root_literal` | 6.2 → 8.5 | under 5 |
| `current_member_diagnostics::default_darkmatter_has_no_pid_member_and_placeholders_stay_clean` | 8.9 → 5.7 | under 5 |
| `current_member_diagnostics::filter_callback` | 8.9 → 5.3 | under 5 |
| `current_member_diagnostics::sequence_task_guard_known` | 10.1 → 5.6 | 8.6 → 5.5 |
| `current_member_diagnostics::sequence_task_guard_unknown` | under 5 | 6.7 → 5.5 |
| `edit_action_editor::claudine_completion_offers_edit_in_initialize_and_start_and_hover_describes_it` | 6.9 → 8.7 | 5.8 → 7.8 |
| `edit_action_editor::claudine_malformed_operands_are_diagnosed_where_written_in_both_branches` | 8.2 → 8.5 | 7.8 → 6.9 |
| `edit_action_editor::claudine_motivating_workflow_raises_no_schema_diagnostic` | 6.5 → 6.6 | under 5 |
| `entry_point_parity::dmls_entry_points_agree_on_every_reference_part_00` | under 5 | 5.9 → 6.9 |
| `entry_point_parity::dmls_entry_points_agree_on_every_reference_part_01` | under 5 | 6.6 → 6.2 |
| `entry_point_parity::dmls_entry_points_agree_on_every_reference_part_02` | under 5 | 7.4 → 6.2 |
| `entry_point_parity::dmls_entry_points_agree_on_every_reference_part_03` | under 5 | 6.2 → 6.2 |
| `entry_point_parity::dmls_entry_points_agree_on_every_reference_part_04` | under 5 | 7.9 → 6.0 |
| `lifecycle_host_profile::resume_pacing::a_malformed_resume_delay_is_flagged_at_its_delay_key` | 9.4 → 8.8 | 6.2 → 7.6 |
| `lifecycle_host_profile::resume_pacing::resume_completes_delay_backoff_and_backoff_values` | 9.8 → 8.1 | 6.1 → 6.4 |
| `registered_error_codes::cold_sessions::a_typed_failure_handler_prepares_no_event_template` | 8.5 → 6.8 | 5.5 → 5.3 |
| `registered_error_codes::recovery_codes::the_outer_detail_and_the_cause_detail_narrow_independently` | 10.7 → 6.8 | under 5 |
| `user_event_occurrences::native_expression_value_keeps_passive_facts` | 5.9 → 5.1 | under 5 |
