---
spec: sniff/features/2026-12-30-git-merge-tree/spec.md
plan: sniff/features/2026-12-30-git-merge-tree/plan.md
implemented-by: claude/opus
started-phase: 1
source_files_during_phase_1:
    - sniff/lib/src/filesystem/git/comparison/mod.rs
    - sniff/lib/src/filesystem/git/comparison/command.rs
    - sniff/lib/src/filesystem/git/comparison/command_tests.rs
    - sniff/lib/src/filesystem/git/comparison/object_stores.rs
    - sniff/lib/src/filesystem/git/comparison/private.rs
    - sniff/lib/src/filesystem/git/comparison/snapshot.rs
    - sniff/lib/src/filesystem/git/mod.rs
    - sniff/lib/src/process.rs
    - sniff/lib/src/programs/git_program.rs
    - worktree/lib/src/listing.rs
    - worktree/lib/src/remove/lifecycle/tests.rs
    - worktree/lib/src/remove/facts/tests.rs
    - worktree/lib/src/remove/submodules/tests.rs
    - worktree/lib/src/remove/test_support.rs
docs_updated_during_phase_1:
    - sniff/docs/sniff-library-architecture.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
    - .claude/skills/sniff/architecture.md
packages:
    - sniff
    - worktree
    - darkmatter
    - biscuit-terminal
    - sniff-detection-cli
    - git-wt-cli
decisions-for-review:
    - |-
        A `git` file on PATH that cannot be executed is passed over, as a shell does. If no later
        PATH entry has a usable Git, the result is "denied" and never "Git is missing".
        The plan says a denied candidate is an error, which can also be read as: stop at the first
        one, even when a working Git follows it.
        Alternative: stop at once. That is stricter, but a stray non-executable file early on PATH
        would then disable every prediction on a host where `git` works in the shell.
        To change it: return the error inside the loop of `resolve_on` in
        `sniff/lib/src/programs/git_program.rs` and adjust one test.
    - |-
        A repository whose `objects/info/alternates` file (the list of other object stores it
        borrows from) names a directory that does not exist, or has broken quoting, gets no
        comparison; the error names the file and line. The plan asks to reject malformed paths but
        does not mention missing directories.
        Alternative: skip such an entry with a warning, as Git does. `wt list` would then keep its
        counts in a repository with a stale entry, but a comparison could fail later for a missing
        object with a much less clear error.
        To change it: skip the entry in `resolve` in
        `sniff/lib/src/filesystem/git/comparison/object_stores.rs` and move one test case.
    - |-
        Every Git process of a comparison runs in its own terminal session, so nothing it starts
        can read from or prompt on the user's terminal. The spec asks for prompts to be disabled
        but does not say how. This includes merge drivers that `wt list` runs: today such a
        driver could open the terminal.
        Alternative: only a separate process group. A driver that reads the terminal would then be
        stopped by the operating system and hang until the 30 second limit.
        To change it: replace `TreeConfig::session()` in
        `sniff/lib/src/filesystem/git/comparison/command.rs`.
    - |-
        A repository can list further places to find objects in `objects/info/alternates`, and those
        places can list more. If such a second-level entry is a relative path, the comparison is
        refused with a message to write the absolute path. Git and the plan resolve it, but the
        library that reads repositories inside Sniff looks in the wrong directory and would report
        commits as missing.
        Alternative: let Git answer every question for such a repository. It would then work, at
        the cost of extra Git processes and a second way to check commits, for a rare setup.
        To change it: `check_stores_readable` in
        `sniff/lib/src/filesystem/git/comparison/snapshot.rs`.
    - |-
        A commit that is missing from a damaged repository now makes the search for common ancestors
        fail. The plan assumed that the library already does this. It does not: it skips the
        commit, and related branches can look unrelated, which would be shown as a conflict.
        Alternative: accept that wrong answer in damaged repositories and save about 25 lines.
        To change it: `CompleteHistory` in `sniff/lib/src/filesystem/git/comparison/history.rs`.
    - |-
        `predict_conflicts` in documents, and the library function behind it, now return an error
        in three cases that used to give an answer: a merge program configured under a built-in name
        (`merge.union.driver`), a merge setting Git rejects (`merge.renames = maybe`), and a
        submodule that both branches moved to different commits. The last one was reported as a
        conflict before. The plan asks to reject these but does not say that existing documents
        will notice.
        Alternative: keep the old answers until the new predictor replaces this function in the next
        phase. The change would arrive then anyway.
        To change it: `reject_unsafe_configuration` in
        `sniff/lib/src/filesystem/git/merge_conflicts.rs`.
    - |-
        With more than one common ancestor, a submodule is refused as soon as both branches had a
        part in changing it and any two of the commits involved differ. Some of those merges would
        succeed in Git.
        Alternative: work out the combined ancestor first. That is exact but means doing most of the
        merge before deciding whether it may be done.
        To change it: `divergent_submodule` in the same file.
    - |-
        `merge.conflictStyle` is handed to the isolated Git although the plan's list of permitted
        settings leaves it out. It decides the text of a combined ancestor, and so can change whether
        a merge with several common ancestors conflicts.
        Alternative: leave it out. Such a merge could then be judged differently than by the user's
        own `git merge`.
        To change it: remove one line in `write_settings` in
        `sniff/lib/src/filesystem/git/comparison/private.rs`.
    - |-
        Replacement, graft and shallow records are checked more strictly than Git does. A chain of
        more than four replacements, a symbolic replacement, a badly formed line, or a graft that
        names an unknown parent refuses the whole comparison, counts included. Git skips some of
        these silently and then shows another history than the author of the record meant. A graft
        for a commit that is not in the repository stays harmless.
        Alternative: skip bad records as Git does, so that `wt list` keeps its counts.
        To change it: `read_replacements`, `check_shallow` and `check_grafts` in
        `sniff/lib/src/filesystem/git/comparison/snapshot.rs`.
    - |-
        Two kinds of Git installation can give two answers for one rare merge. One branch divides a
        directory between two new ones, and the other branch adds a file to the old directory. Git
        reports a conflict that names no path, so `predict_conflicts` returns an error, as the spec
        asks. On a host without Git 2.38 or newer the merge in memory does not look for renamed
        directories, and returns an empty list, which means clean.
        Alternative: refuse such merges in memory too. That needs its own search for renamed
        directories, or an error for every merge in which one side moves files out of a directory
        and the other adds to it, which is common.
        To change it: `prepare_merge` in `sniff/lib/src/filesystem/git/comparison/attributes.rs`, and
        the test `a_split_directory_conflicts_at_no_path`.
    - |-
        When `wt list` runs without a recent Git, a conflict is predicted only if every attribute
        file (`.gitattributes`) has the same bytes on disk, in the index and in the commit merged into.
        The plan asks for this. Two effects may surprise: a Windows checkout that converts line
        endings shows `?` in every row that needs a merge, and so does a checkout whose attribute file
        was deleted, although Git would read it from the index. Beyond the plan, a run under
        `git -c name=value` and a sparse index are refused as well, because those settings and files
        cannot be read here.
        Alternative: compare after converting line endings and accept a deleted file. That gives more
        answers but repeats rules of Git that an old Git may apply differently.
        To change it: `sniff/lib/src/filesystem/git/comparison/live_fallback.rs`.
    - |-
        Each worktree is compared under its own Git settings, because its checkout is where the merge
        would happen and Git lets a worktree have its own configuration file. The plan can be read as:
        capture the settings once and share them between all worktrees.
        Alternative: share one capture. That saves a few file reads per worktree, but the settings of
        the worktree you run in would then decide the answer for all others.
        To change it: `worktree_detail` in `sniff/lib/src/filesystem/git/remote_refresh.rs`, and the test
        `each_worktree_is_compared_under_its_own_configuration`.
    - |-
        `sniff repo git-status` fails with an error when commits ahead and behind cannot be counted, for
        example because the repository's `shallow` file is damaged. Only a failed conflict prediction
        is shown as unknown while the rest of the report appears. This follows the spec's explicit
        instruction to propagate Sniff's existing history errors when counts fail.
        Alternative: show the report without counts. It would survive a damaged repository, but the
        user would see no reason for the missing numbers.
        To change it: the comparison call in `worktree_detail` in the same file, and the test
        `history_that_cannot_be_counted_fails_the_report`.
    - |-
        With `--worktree OTHER`, the text report shows the ahead and behind counts of the other worktree
        only when they were gathered (with `--refresh`), and leaves them out otherwise. It never shows
        the counts or the conflict warning of the worktree you run in under the other one's heading.
        The plan asks only to leave out the details of the wrong worktree.
        Alternative: gather the other worktree's counts each time, at the cost of one more comparison.
        To change it: the worktree line in `sniff/cli/src/output/filesystem/mod.rs`.
    - |-
        If a Git setting that affects merges changes while `wt list` waits for its background refresh,
        the whole list is gathered again, including the graph. The plan asks only for the comparisons to
        be repeated.
        Alternative: repeat only the comparisons. That is faster in this rare case but adds a second,
        partial way to refresh the list.
        To change it: the reread step in `worktree/lib/src/list.rs`, and the test
        `a_merge_setting_changed_during_the_wait_compares_again`.
    - |-
        `wt list --perf` now calls its last step "prune records" instead of "save caches and records",
        because no comparison is saved any more. The machine-readable name of the step is still `commit`.
        The plan does not mention the label.
        Alternative: keep the old label, which would describe work that no longer happens.
        To change it: the label in `worktree/lib/src/timing.rs`.
    - |-
        Comparison files that earlier versions of `wt` saved stay on disk, unread. The plan asks for this;
        it is listed here because users keep small files that nothing uses.
        Alternative: delete them on the next `wt list`. An older `wt` on the same machine would then lose
        its saved results.
        To change it: add the deletion in `worktree/lib/src/cache.rs`.
    - |-
        Test builds now optimize four more packages that lay out diagrams (`biscuit-visualized` and three
        font libraries). This makes the slowest `wt` graph tests roughly twice as fast on Linux, and is not
        part of the plan; the rule about slow tests led to it.
        Alternative: leave the build settings alone. The tests pass either way but take longer on Windows.
        The cost is a longer first test build and slightly harder debugging of `biscuit-visualized` tests.
        To change it: remove the last group of `[profile.test.package.*]` entries in `Cargo.toml`.
    - |-
        A Git configuration file with a syntax error is now reported with its path and line by every Sniff
        command, not only by comparisons: "/projects/app/.git/config:12: invalid configuration syntax".
        Before, the message was only "Repository configuration could not be loaded". The plan asks that bad
        input is located. The library Sniff reads Git with knows the line but not the file, so Sniff
        looks for the file with the same error after a failure.
        Alternative: report the line alone, which needs less code but leaves the user to guess among
        the repository's, the worktree's, the user's and any included file.
        To change it: `malformed_config_file` in `sniff/lib/src/filesystem/git/open.rs`, and the test
        `malformed_configuration_is_refused_with_its_place`.
    - |-
        Two kinds of bad input are named but not located to a line, although the plan asks for file and
        line. `sniff repo git-status` in a repository with a malformed `shallow` file says "Could not
        decode a line in shallow file", because the list of recent commits reads that file before any
        comparison does. On Linux and macOS, an `objects/info/alternates` entry that names a file instead
        of a directory stops the repository from opening, and the message shows the path that was tried.
        Alternative: check both files before opening the repository. That adds file reads to every
        Sniff command for a rare mistake.
        To change it: `trusted_discover` in `sniff/lib/src/filesystem/git/open.rs`.
source_files_during_phase_2:
    - sniff/lib/src/filesystem/git/comparison/attributes.rs
    - sniff/lib/src/filesystem/git/comparison/attributes_tests.rs
    - sniff/lib/src/filesystem/git/comparison/command.rs
    - sniff/lib/src/filesystem/git/comparison/command_tests.rs
    - sniff/lib/src/filesystem/git/comparison/history.rs
    - sniff/lib/src/filesystem/git/comparison/history_tests.rs
    - sniff/lib/src/filesystem/git/comparison/mod.rs
    - sniff/lib/src/filesystem/git/comparison/private.rs
    - sniff/lib/src/filesystem/git/comparison/private_tests.rs
    - sniff/lib/src/filesystem/git/comparison/session.rs
    - sniff/lib/src/filesystem/git/comparison/settings.rs
    - sniff/lib/src/filesystem/git/comparison/snapshot.rs
    - sniff/lib/src/filesystem/git/comparison/snapshot_tests.rs
    - sniff/lib/src/filesystem/git/comparison/test_support.rs
    - sniff/lib/src/filesystem/git/comparison/version.rs
    - sniff/lib/src/filesystem/git/api.rs
    - sniff/lib/src/filesystem/git/merge_conflicts.rs
    - sniff/lib/src/filesystem/git/remote_refresh.rs
    - sniff/lib/src/programs/git_program.rs
    - sniff/lib/tests/l1/merge_conflict_prediction.rs
docs_updated_during_phase_2:
    - sniff/docs/sniff-library-architecture.md
    - darkmatter/docs/topics/darkmatter-expressions.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
    - .claude/skills/sniff/architecture.md
    - .claude/skills/sniff/remote-and-repository.md
source_files_during_phase_3:
    - sniff/lib/src/filesystem/git/api.rs
    - sniff/lib/src/filesystem/git/comparison/attributes.rs
    - sniff/lib/src/filesystem/git/comparison/command.rs
    - sniff/lib/src/filesystem/git/comparison/command_tests.rs
    - sniff/lib/src/filesystem/git/comparison/history.rs
    - sniff/lib/src/filesystem/git/comparison/isolation_tests.rs
    - sniff/lib/src/filesystem/git/comparison/live_fallback.rs
    - sniff/lib/src/filesystem/git/comparison/mod.rs
    - sniff/lib/src/filesystem/git/comparison/prediction.rs
    - sniff/lib/src/filesystem/git/comparison/tests.rs
    - sniff/lib/src/filesystem/git/merge_conflicts.rs
    - sniff/lib/src/filesystem/git/remote_refresh.rs
    - sniff/lib/src/performance/counters.rs
    - sniff/lib/src/request.rs
    - sniff/lib/tests/l1/merge_conflict_prediction.rs
    - darkmatter/lib/tests/l1/predict_conflicts.rs
    - biscuit-terminal/lib/src/discovery/fonts/mod.rs
    - darkmatter/lib/tests/l1/shipped_schema_corpus.rs
    - sniff/cli/src/args/mod.rs
    - sniff/cli/tests/l1/cli.rs
    - sniff/cli/tests/l1/snapshots.rs
docs_updated_during_phase_3:
    - sniff/docs/sniff-library-architecture.md
    - sniff/docs/cli/repo_git-status.md
    - sniff/docs/dependencies.md
    - sniff/lib/README.md
    - darkmatter/docs/topics/darkmatter-expressions.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
    - .claude/skills/sniff/SKILL.md
    - .claude/skills/sniff/architecture.md
    - .claude/skills/sniff/remote-and-repository.md
    - .claude/skills/os/SKILL.md
    - .claude/skills/os/macos.md
source_files_during_phase_4:
    - Cargo.toml
    - sniff/cli/src/bin/render_git_status_fixture.rs
    - sniff/cli/src/commands/repo.rs
    - sniff/cli/src/output/filesystem/mod.rs
    - sniff/cli/src/output/filesystem/repo.rs
    - sniff/cli/src/output/mod.rs
    - sniff/cli/tests/l1/cli.rs
    - sniff/cli/tests/l1/main.rs
    - sniff/lib/src/filesystem/git/comparison/history.rs
    - sniff/lib/src/filesystem/git/comparison/history_tests.rs
    - sniff/lib/src/filesystem/git/discovery.rs
    - sniff/lib/src/filesystem/git/index_reads_tests.rs
    - sniff/lib/src/filesystem/git/mod.rs
    - sniff/lib/src/filesystem/git/remote_refresh.rs
    - sniff/lib/src/filesystem/git/status_report.rs
    - sniff/lib/src/filesystem/git/status_report_tests.rs
    - sniff/lib/src/filesystem/git/types.rs
    - sniff/lib/src/filesystem/mod.rs
    - sniff/lib/src/request.rs
    - sniff/lib/tests/l1/git_parity.rs
    - worktree/cli/src/commands/git_graph/tests.rs
    - worktree/cli/tests/cache_cold_path.rs
    - worktree/cli/tests/cache_warm_path.rs
    - worktree/cli/tests/list_output.rs
    - worktree/cli/tests/perf_command_sla.rs
    - worktree/cli/tests/perf_graph_stages.rs
    - worktree/cli/tests/perf_pr_request.rs
    - worktree/cli/tests/perf_support/mod.rs
    - worktree/lib/src/cache.rs
    - worktree/lib/src/default_target.rs
    - worktree/lib/src/fork_origin.rs
    - worktree/lib/src/list.rs
    - worktree/lib/src/list/tests/pipeline.rs
    - worktree/lib/src/list/tests/pipeline/timings.rs
    - worktree/lib/src/listing.rs
    - worktree/lib/src/pull_requests.rs
    - worktree/lib/src/remote_head.rs
    - worktree/lib/src/remove/handoff.rs
    - worktree/lib/src/timing.rs
    - worktree/lib/src/worktree.rs
    - sniff/cli/tests/l1/git_status_worktrees.rs
docs_updated_during_phase_4:
    - sniff/docs/cli/repo_git-status.md
    - sniff/docs/sniff-library-architecture.md
    - worktree/README.md
    - worktree/docs/cli/list.md
    - worktree/docs/performance-testing.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
    - .claude/skills/sniff/remote-and-repository.md
    - .claude/skills/worktree/SKILL.md
    - .claude/skills/worktree/create-and-include.md
    - .claude/skills/worktree/git-graph.md
    - .claude/skills/worktree/list.md
source_files_during_phase_5:
    - sniff/lib/Cargo.toml
    - sniff/lib/src/filesystem/git/api.rs
    - sniff/lib/src/filesystem/git/merge_conflicts.rs
    - sniff/lib/src/filesystem/git/open.rs
    - sniff/lib/tests/l1/comparison_inputs.rs
    - sniff/lib/tests/l1/main.rs
    - sniff/cli/tests/l1/cli.rs
    - sniff/cli/tests/l1/git_status_worktrees.rs
    - worktree/lib/src/remove/lifecycle/tests.rs
docs_updated_during_phase_5:
    - sniff/docs/cli/repo_git-status.md
    - sniff/docs/sniff-library-architecture.md
    - sniff/docs/dependencies.md
    - sniff/lib/README.md
    - sniff/cli/README.md
    - worktree/docs/cli/list.md
    - worktree/docs/performance-testing.md
    - darkmatter/docs/topics/darkmatter-expressions.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - claudine/docs/topics/flow-control/lifecycle.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
    - .claude/skills/sniff/SKILL.md
    - .claude/skills/sniff/performance.md
    - .claude/skills/worktree/testing.md
source-code:
    - sniff/lib/src/filesystem/git/comparison/mod.rs
    - sniff/lib/src/filesystem/git/comparison/command.rs
    - sniff/lib/src/filesystem/git/comparison/command_tests.rs
    - sniff/lib/src/filesystem/git/comparison/object_stores.rs
    - sniff/lib/src/filesystem/git/comparison/private.rs
    - sniff/lib/src/filesystem/git/comparison/snapshot.rs
    - sniff/lib/src/filesystem/git/mod.rs
    - sniff/lib/src/process.rs
    - sniff/lib/src/programs/git_program.rs
    - worktree/lib/src/listing.rs
    - worktree/lib/src/remove/lifecycle/tests.rs
    - worktree/lib/src/remove/facts/tests.rs
    - worktree/lib/src/remove/submodules/tests.rs
    - worktree/lib/src/remove/test_support.rs
    - sniff/lib/src/filesystem/git/comparison/attributes.rs
    - sniff/lib/src/filesystem/git/comparison/attributes_tests.rs
    - sniff/lib/src/filesystem/git/comparison/history.rs
    - sniff/lib/src/filesystem/git/comparison/history_tests.rs
    - sniff/lib/src/filesystem/git/comparison/private_tests.rs
    - sniff/lib/src/filesystem/git/comparison/session.rs
    - sniff/lib/src/filesystem/git/comparison/settings.rs
    - sniff/lib/src/filesystem/git/comparison/snapshot_tests.rs
    - sniff/lib/src/filesystem/git/comparison/test_support.rs
    - sniff/lib/src/filesystem/git/comparison/version.rs
    - sniff/lib/src/filesystem/git/api.rs
    - sniff/lib/src/filesystem/git/merge_conflicts.rs
    - sniff/lib/src/filesystem/git/remote_refresh.rs
    - sniff/lib/tests/l1/merge_conflict_prediction.rs
    - sniff/lib/src/filesystem/git/comparison/isolation_tests.rs
    - sniff/lib/src/filesystem/git/comparison/live_fallback.rs
    - sniff/lib/src/filesystem/git/comparison/prediction.rs
    - sniff/lib/src/filesystem/git/comparison/tests.rs
    - sniff/lib/src/performance/counters.rs
    - sniff/lib/src/request.rs
    - darkmatter/lib/tests/l1/predict_conflicts.rs
    - biscuit-terminal/lib/src/discovery/fonts/mod.rs
    - darkmatter/lib/tests/l1/shipped_schema_corpus.rs
    - sniff/cli/src/args/mod.rs
    - sniff/cli/tests/l1/cli.rs
    - sniff/cli/tests/l1/snapshots.rs
    - Cargo.toml
    - sniff/cli/src/bin/render_git_status_fixture.rs
    - sniff/cli/src/commands/repo.rs
    - sniff/cli/src/output/filesystem/mod.rs
    - sniff/cli/src/output/filesystem/repo.rs
    - sniff/cli/src/output/mod.rs
    - sniff/cli/tests/l1/main.rs
    - sniff/lib/src/filesystem/git/discovery.rs
    - sniff/lib/src/filesystem/git/index_reads_tests.rs
    - sniff/lib/src/filesystem/git/status_report.rs
    - sniff/lib/src/filesystem/git/status_report_tests.rs
    - sniff/lib/src/filesystem/git/types.rs
    - sniff/lib/src/filesystem/mod.rs
    - sniff/lib/tests/l1/git_parity.rs
    - worktree/cli/src/commands/git_graph/tests.rs
    - worktree/cli/tests/cache_cold_path.rs
    - worktree/cli/tests/cache_warm_path.rs
    - worktree/cli/tests/list_output.rs
    - worktree/cli/tests/perf_command_sla.rs
    - worktree/cli/tests/perf_graph_stages.rs
    - worktree/cli/tests/perf_pr_request.rs
    - worktree/cli/tests/perf_support/mod.rs
    - worktree/lib/src/cache.rs
    - worktree/lib/src/default_target.rs
    - worktree/lib/src/fork_origin.rs
    - worktree/lib/src/list.rs
    - worktree/lib/src/list/tests/pipeline.rs
    - worktree/lib/src/list/tests/pipeline/timings.rs
    - worktree/lib/src/pull_requests.rs
    - worktree/lib/src/remote_head.rs
    - worktree/lib/src/remove/handoff.rs
    - worktree/lib/src/timing.rs
    - worktree/lib/src/worktree.rs
    - sniff/cli/tests/l1/git_status_worktrees.rs
    - sniff/lib/Cargo.toml
    - sniff/lib/src/filesystem/git/open.rs
    - sniff/lib/tests/l1/comparison_inputs.rs
    - sniff/lib/tests/l1/main.rs
documentation:
    - sniff/docs/sniff-library-architecture.md
    - darkmatter/docs/topics/darkmatter-expressions.md
    - sniff/docs/cli/repo_git-status.md
    - sniff/docs/dependencies.md
    - sniff/lib/README.md
    - worktree/README.md
    - worktree/docs/cli/list.md
    - worktree/docs/performance-testing.md
    - sniff/cli/README.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - claudine/docs/topics/flow-control/lifecycle.md
completed-phase: 5
implemented: true
---

# Implementation Log for 2026-12-30-git-merge-tree (5 phases)

## Phase 1

Base commit `3d0b47956`, host Linux, Git 2.55.0.

### What was built

- **Result types.** `Comparison`, `MergeState` and `merge_state()` moved from
  `worktree/lib/src/listing.rs` to `sniff::filesystem::git`, with their unit test. `worktree`
  re-exports them from the old path, so the `wt` renderer is unchanged. New: `MergeDirection`,
  `MergePolicy`, `Prediction` and the opaque, thread-safe `ComparisonContext` with
  `with_spawn_observer`. `capture` and `compare` are not declared yet: their bodies are Phase 2 and
  3 work, and a public function that cannot answer would be worse than none.
- **Choosing Git.** `git_program::resolve_outside` takes the first executable on an absolute `PATH`
  entry, refuses one inside the compared repository (also through symlinks), and applies the
  Windows launcher mapping. Missing, denied and untrusted are separate results.
- **Running Git.** `process::run_command_observed` reports each started child once, before its tree
  is attached, and reaps the child if the callback panics. `comparison/command.rs` runs Git in the
  private repository, with an environment built from nothing, or in the live checkout with
  repository redirects removed. Both write objects only to temporary storage and disable prompts
  and lazy fetches. The limit is 30 s per command.
- **Object stores.** `comparison/object_stores.rs` resolves nested alternates beside their owner,
  lists each store once, and quotes the list for Git.

The spec's supplied evidence, recorded as the plan asks: Git 2.37.0 returned usage exit 129 for
the exact `merge-tree --write-tree --name-only --no-messages -z` invocation with two valid commit
IDs. It was not measured again here.

### Requirement to test

Names are relative to `sniff`'s `filesystem::git::comparison`, `programs::git_program::tests` and
`process::tests`.

| Behavior | Test |
| --- | --- |
| State shown for ahead/behind/clean combinations | `tests::merge_state_reads_ahead_first` (moved) |
| First absolute entry wins; relative and empty skipped | `the_first_absolute_path_entry_with_git_wins` |
| Missing versus denied | `git_is_missing_only_when_no_absolute_entry_holds_it`, `a_git_that_cannot_be_executed_is_denied_rather_than_missing` (Unix) |
| No Git from the compared repository | `a_git_inside_the_compared_repository_is_refused`, `a_symlink_into_or_out_of_the_compared_repository_is_refused` (Unix) |
| Windows launcher mapping | `the_launcher_on_path_resolves_to_the_binary_behind_it` (Windows), `an_isolated_child_gets_the_installation_directories_only` |
| Start counted once, also on timeout; never for no start | `the_spawn_observer_runs_once_per_started_child`, `command::tests::only_a_failed_lookup_means_git_is_missing` |
| Panicking callback leaves no child | `a_panicking_spawn_observer_leaves_no_child` (Unix) |
| Verbose streams, timeout, signal, lingering descendant, storage removed | `command::tests::{both_streams_of_a_verbose_child_are_returned, a_child_past_its_deadline_is_stopped_and_counted, a_signaled_child_has_no_exit_code, a_lingering_descendant_is_stopped_before_the_storage_is_dropped}` |
| Environment of both policies | `command::tests::{an_isolated_child_inherits_nothing, a_live_child_keeps_the_callers_settings_but_no_repository_redirect, an_isolated_git_reads_no_outside_configuration}` |
| Real merge: source objects unchanged, driver runs only when live | `command::tests::a_real_merge_writes_only_to_private_storage_and_runs_drivers_only_when_live` |
| Context wiring | `command::tests::a_context_runs_git_through_its_own_runner` |
| Alternates file: absent, empty, nested, circular, duplicate, comment, quoted, malformed, trailing text, missing or non-directory target | `object_stores::tests::*` (6 tests) |

The alternates reader is the only file format reader added. It is not reachable from a public
function yet, so its tests call it directly; the public-path audit is planned for Phase 5.

### Verification on Linux

- Bracket 1: `claudine blast-radius select-tests --base head` selected 200 of 1116 reached tests;
  all 200 passed. Its absent selectors are the ignored stand-in children.
- Bracket 2: `sniff` area 4031 passed; `worktree` area 1500 passed after the last edit. No slow tests.
- Bracket 3: skipped beyond `git-wt-cli`. `hug blast-radius` found no changed signatures, only
  additions in `sniff` and the two moved types in `worktree`, which stay available at their old
  path. `git-wt-cli` is their only consumer and is part of the `worktree` area run.
- `just lint` passed in both areas, as did `cargo clippy -p sniff --all-targets -- -D warnings` and
  the same for `worktree`. No tests are stranded outside a tier in either area.

### Other operating systems

Needed in this phase because it changes process spawning, path handling and `cfg` code.

| OS | `sniff` | `worktree` |
| --- | --- | --- |
| macOS | 3037 passed | 887 passed |
| WSL2 | 3013 passed | 889 passed |
| Windows | 2918 passed | 861 passed |

Nothing failed and nothing was slow in these runs. The first Windows and WSL2 runs stopped on disk space before any test ran. On WSL2,
`just sweep build-wsl` removed 18.4 GiB of incremental caches from this checkout's own clone. The
largest directory there, `ergonomic-phase7`, holds commits that exist on no remote and was left
alone. Windows was about 1 GiB short of the 50 GiB preflight limit with nothing to reclaim, so
those runs used `BISCUIT_BUILD_MIN_FREE_GIB=40`.

### Slow tests

None remain. Seven `worktree` tests, unrelated to this feature, exceeded 5 s in a package run on one
OS each. All were under 5 s alone. Every case and assertion was kept. Each group took one attempt:

- **Loops over fixtures** became one test per case, so the cases run on separate cores.
- **Submodule fixtures** now call the builtin `git submodule--helper` and not the `git submodule`
  shell script, whose own processes are expensive on Windows.

| Test | OS | Alone before | Package run before | Package run after |
| --- | --- | --- | --- | --- |
| `a_crash_at_every_step_is_finished_by_the_next_run` | macOS | 1.8 s | 7.8 s | at most 0.37 s per case |
| `a_crash_at_every_step_of_a_missing_checkout_is_finished_by_the_next_run` | macOS | 1.0 s | 6.4 s | at most 0.32 s per case |
| `a_crash_at_every_step_of_an_own_link_is_finished_by_the_next_run` | macOS | 0.8 s | 5.9 s | at most 0.25 s per case |
| `a_crash_part_way_through_deleting_a_built_checkout_is_finished_by_the_next_run` | macOS | 0.6 s | 6.4 s | 0.74 s |
| `an_unsavable_approval_of_any_target_changes_nothing` | Windows | 3.6 s | 5.9 s | at most 1.3 s per case |
| `a_submodule_with_work_only_there_warns_and_a_clean_one_does_not` | Windows | 3.5 s | 6.3 s | 3.6 s |
| `a_nested_submodule_is_reported_with_its_full_path` | Windows | 4.5 s | 7.3 s | 3.7 s |

The fourth test was not changed, so part of the macOS gain comes from lower host load.

## Phase 2

Base commit `7e3cf7096`, host Linux, Git 2.55.0.

### What was built

All of it is in `sniff/lib/src/filesystem/git/comparison/` unless noted.

- **Capture.** `ComparisonContext::capture` reads configuration, object stores, replacements,
  grafts, the shallow boundary and signs of a partial clone once. `same_inputs` compares two
  captures. Unsupported formats, malformed records and environment overrides are errors that name
  the place. An invalid merge setting is kept and only fails a prediction.
- **Private repository.** It receives the captured history, a configuration file written from parsed
  settings only, and the destination commit's `.gitattributes` files under checked paths. For live
  Git with active replacements it acts as a stand-in for the Git directory.
- **Graph queries.** Counts, best common ancestors and `first_parent_rows`. Ordinary history is read
  in process. With replacements, grafts or a shallow boundary, Git answers everything.
- **Merge inputs.** Drivers, filters, renormalization and divergent submodules are rejected for the
  paths that take part in the merge, in both kinds of history.
- **Fallback merge.** `merge_conflicts.rs` is split into preparing and running. It takes the known
  common ancestors and says beforehand whether it needs the expensive rename search. It now also
  knows Git's built-in `binary` attribute.

### Departures from the plan

- gix's merge-base search passes over missing commits, contrary to rule 5. `merge_bases` wraps the
  object source so that a missing commit is an error.
- gix resolves nested relative alternates beside the first store. Rule 9 resolves them beside their
  owner. Capture refuses the repositories where the two differ.
- `merge.conflictStyle` is passed on, although rule 12 does not list it.
- `GIT_REFERENCE_BACKEND` is refused in addition to the variables of rule 4.
- The Git version is checked once per context and its clones, not once per listing: a context
  captured anew after a fetch checks again.

### Requirement to test

Names are relative to `sniff`'s `filesystem::git::comparison`. `attributes::tests` cases exist twice,
under `ordinary` and `altered`, for the two kinds of history.

| Behavior | Test |
| --- | --- |
| Packed and chained replacements, chain limit, cycles, missing or mistyped targets, disabled | `snapshot::tests::{replacements_are_captured_as_direct_pairs, a_chain_is_followed_as_far_as_git_does, a_replacement_that_cannot_be_followed_is_named}` |
| Linked worktree configuration, includes | `snapshot::tests::{a_linked_worktree_has_its_own_configuration_and_shares_the_rest, an_included_file_counts_as_configuration}` |
| Alternates across owners, refused where gix cannot follow | `snapshot::tests::alternates_are_readable_or_refuse_the_capture` |
| SHA-256, reftable, environment overrides | `snapshot::tests::{other_storage_formats_are_refused, environment_overrides_are_refused_by_name}` |
| Shallow and graft files: absent, empty, CRLF, duplicate, malformed with line | `snapshot::tests::{shallow_files_are_kept_as_they_are_or_refused_with_the_line, graft_files_are_kept_as_they_are_or_refused_with_the_line}` |
| Partial clone signs; every version floor and its predecessor; unknown version | `snapshot::tests::every_sign_of_a_partial_clone_is_recognized`, `version::tests`, `command::tests::a_git_of_unknown_version_may_not_run_in_a_partial_clone`, `history::tests::live_git_in_a_partial_clone_is_checked_first` |
| Invalid setting leaves counts available | `snapshot::tests::an_invalid_merge_setting_is_kept_for_the_prediction`, `attributes::tests::*::renormalization_is_rejected_and_an_invalid_setting_named` |
| Equality of inputs | `snapshot::tests::any_changed_input_makes_another_capture`; public: `merge_conflict_prediction::comparison_inputs_are_captured_and_compared` |
| Nested attribute files, unsafe, Windows and colliding names | `private::tests::*`, `attributes::tests::*::committed_attributes_decide_at_every_depth` |
| Settings as Git reads them back | `private::tests::git_reads_the_written_settings`, `settings::tests::*` |
| Counts and ancestors equal to Git's: linked, packed, chained, tree and blob replacement, graft, shallow | `history::tests::*` |
| No Git process for an ordinary count; no answer from a damaged history | `history::tests::{ordinary_history_is_counted_without_git, a_missing_commit_is_an_error_and_not_an_answer}`, `merge_conflicts::tests::a_missing_shared_commit_does_not_make_histories_unrelated` |
| Exactly two counts, full IDs | `history::tests::{only_exactly_two_counts_are_accepted, incomplete_ids_and_lines_are_refused}` |
| Applicable drivers and filters rejected on a clean merge and never run | `attributes::tests::rejected::*`; public: `merge_conflict_prediction::unsafe_merge_configuration_is_rejected_*` |
| Hooks, file system monitor, unrelated drivers and filters never run | `attributes::tests::*::settings_that_reach_no_participating_path_are_inert` |
| Staged, unstaged, `info` and global attributes ignored | `attributes::tests::*::attributes_outside_the_destination_commit_do_not_count` |
| Submodule added, moved by one side, moved apart, several ancestors | `attributes::tests::*::only_divergent_submodule_updates_need_their_history`, `attributes::tests::submodules_are_checked_against_every_base` |
| Live policy runs the checkout's driver | `attributes::tests::*::a_live_merge_runs_the_drivers_of_its_checkout` |
| Fallback: built-in drivers, rename search both ways, several ancestors, unrepresentable settings | `merge_conflicts::tests::*` (in `filesystem::git`) |

### Verification on Linux

- Focused: the comparison, fallback and public prediction tests, 117 passed.
- Bracket 1: `claudine blast-radius select-tests --base head` selected 200 of 848 reached tests in
  three filters (84, 80 and 36). All passed.
- Bracket 2: `sniff` area, 4115 passed, 43 skipped. In `darkmatter` only a document changed, so its 16
  tests that read that document ran and passed.
- Bracket 3: the public interface only gained methods, but `predict_conflicts` in `darkmatter`
  behaves differently in the rejected cases. Its tests and the neighboring function-catalog and
  no-side-effects tests ran: 146 passed. `worktree` was not run, because no function it calls
  changed; it does not use the new context yet.
- `just lint` in `sniff` and `cargo clippy --all-targets -- -D warnings` for `sniff` (with and without
  `remote`) and `sniff-detection-cli` passed. No tests are stranded outside a tier.

### Other operating systems

Needed because path handling, file access and process starts changed.

| OS | `sniff` | `darkmatter`, `predict_conflicts` tests |
| --- | --- | --- |
| macOS | 3120 passed | 12 passed |
| WSL2 | 3097 passed | 12 passed |
| Windows | 3001 passed | 11 passed |

No fix round was needed.

### Slow tests

None. The slowest new test takes 2.9 s on Windows. One new test that looped over seven Git-heavy
cases was split into one test per case before it ran there.

## Phase 3

Base commit `7e3cf7096`, with the uncommitted work of phase 2 on top. Host Linux.

### What was built

In `sniff/lib/src/filesystem/git/comparison/` unless noted.

- **Prediction** (`prediction.rs`). `ComparisonContext::compare` returns the counts and, when asked,
  whether the merge is clean. `conflict_paths` returns only the paths. Equal, contained and
  fast-forward pairs, and disabled predictions, start no merge. A diverged pair starts exactly one
  `git merge-tree`, whose answer is read strictly as bytes; anything unexpected is "unknown", or an
  error when paths were asked for.
- **Fallback.** Only a missing Git, or one that rejects the command as a usage error (exit 129),
  leads to the merge in memory. A listing gives "unknown" where that merge needs a rename search or
  has several bases. An explicit request for paths completes it.
- **Live attributes without Git** (`live_fallback.rs`). Refused unless the attribute files on disk,
  in the index and in the destination commit agree and no driver or filter is configured.
- **Existing functions.** `merge_conflicts_between` in `merge_conflicts.rs` is now a wrapper over the
  same prediction, so `predict_conflicts` in documents uses it too.
- **Counters.** `git.merge_tree_attempts` and `git.gix_merges`.

### Departures from the plan

- Result rows are tested with exact bytes returned inside the process (`GitRunner::with_script`),
  not with scripted programs. Start failures, the deadline and a killed Git use real processes.
- `merge_conflicts_between` captures its own context at each call. Sharing one is phase 4's work, and
  until then a failed prediction still fails the whole worktree report.
- Beyond the plan, live prediction without Git also refuses settings passed as `git -c` and a sparse
  index.

### Fixed along the way

Found by the runs on other systems, none caused by the prediction code.

- `sniff --help` printed `sniff.exe` in its usage line on Windows. `bin_name` is now set.
- `dirty_package_families_name_packages_from_ordinary_file_changes` failed on Windows because the
  fixture inherited `core.autocrlf` and the `sniff` child did not. The fixture now sets it.
- `biscuit-terminal`'s `font_size()` ran `defaults read` for every `Terminal` built on macOS under
  iTerm2, so once for each rendered document. It is now asked once per process, as `font_name()`
  already was.

### Requirement to test

`prediction_tests` and `isolation_tests` are in `filesystem::git::comparison`.

| Behavior | Test |
| --- | --- |
| Every answer of Git: malformed, truncated, wrong width, paths on success, exit 1 without a commit, 128 | `prediction_tests::{every_complete_answer_is_read_as_bytes, every_other_answer_is_unknown_and_an_error_for_paths}` |
| Denied start, deadline, killed Git, storage removed | `prediction_tests::{a_git_that_cannot_be_started_is_not_a_missing_git, a_git_past_its_deadline_is_stopped_and_its_storage_deleted, a_killed_git_gives_no_answer}` |
| No merge for equal, contained, fast-forward or disabled; one attempt otherwise | `prediction_tests::{equal_commits_need_no_merge, a_contained_branch_needs_no_merge, a_fast_forward_needs_no_merge, a_disabled_prediction_of_a_diverged_pair_only_counts}` |
| Direction, destination attributes | `prediction_tests::{the_direction_decides_the_merge_but_not_the_counts, the_destinations_attributes_apply}` |
| Whitespace, real ID suffixes, refs moved after capture | `prediction_tests::names_survive_as_they_are_and_moved_branches_do_not_matter` |
| Edit against delete with many additions, several bases, missing Git and exit 129 | `prediction_tests::{git_alone_answers_where_gix_would_search_for_renames, without_git_only_an_explicit_request_searches_for_renames, without_git_a_merge_of_several_bases_is_left_out_of_listings, without_git_a_plain_merge_is_answered_in_memory}` |
| Corrupt, shallow, altered, unrelated history | `prediction_tests::{a_damaged_repository_is_neither_clean_nor_conflicting, a_shallow_boundary_proves_nothing, altered_history_has_no_answer_without_git, unrelated_histories_conflict_and_have_no_paths}` |
| Repository, index, checkout and objects unchanged; drivers act only in live mode | `isolation_tests::{a_main_checkout_is_left_as_it_was, a_linked_checkout_and_its_repository_are_left_as_they_were, existing_merge_results_are_neither_added_to_nor_rewritten, a_driver_acts_only_in_a_live_comparison}` |
| Never fetches | `isolation_tests::{a_restricted_comparison_never_fetches, a_live_comparison_never_fetches, a_git_that_would_fetch_is_not_used_in_a_partial_clone}` |
| Every existing public case with and without Git; conflict that names no path | `merge_conflict_prediction::*` and `merge_conflict_prediction::without_git::*`, `a_split_directory_conflicts_at_no_path` |
| Documents: pathless conflict, missing object, command under a built-in driver name, rename search without Git | `predict_conflicts::{a_conflict_without_a_path_is_an_error, a_missing_object_is_an_error, a_command_configured_under_a_builtin_driver_name_is_an_error, a_rename_search_is_completed_without_git}` in `darkmatter` |

### Verification on Linux

- Bracket 1: the prediction, isolation, runner and public prediction tests, 90 passed, after one
  wrong expectation was corrected. `claudine blast-radius select-tests --base head` selected 200 of
  939 reached tests; its `darkmatter` part (4 tests) ran, its `sniff` part is covered by bracket 2.
- Bracket 2, packages in full: `sniff` area 4172 passed, 44 skipped; `biscuit-terminal` area 4072
  passed, 55 skipped; `darkmatter` area 22085 passed, 10 skipped. After that `darkmatter` run one
  test body changed (`a_rename_search_is_completed_without_git`); its module and the Git expression
  functions ran again, 18 passed.
- Bracket 3: `darkmatter`, the user of `predict_conflicts`, is covered above. `worktree` was not run:
  a text search shows that it calls none of the changed functions. The dependents of
  `biscuit-terminal` were not run separately, because only a private detail changed; `sniff` and
  `darkmatter` are two of them and ran.
- `just lint` in the three areas and `cargo clippy --all-targets -- -D warnings` for the changed
  packages passed, for `sniff` also with `remote`. No tests are stranded outside a tier.

### Other operating systems

Needed because process starts, file access and path handling changed. Every number is a full package
run without failures in its last round.

| Package | macOS | Windows | WSL2 |
| --- | --- | --- | --- |
| `sniff` | 3177 passed | 3057 passed | 3154 passed |
| `sniff-detection-cli` | 1017 passed | 1009 passed | 1018 passed |
| `darkmatter` | 15768 passed | 15677 passed | 15767 passed |
| `biscuit-terminal` | 3696 passed | 3650 passed | 3690 passed |

- Windows took one fix round: 3 failures (a file name ending in a space, which Git for Windows
  refuses, and the first two items of "Fixed along the way").
- The last edits after these runs were checked in part. The shorter
  `a_rename_search_is_completed_without_git` ran with its module on macOS (16 passed) and Windows
  (15 passed), not on WSL2. `sniff` was not repeated on WSL2 after its test's file name changed.
- The WSL2 disk was full. I deleted only build output that my own runs had written there. The CLI's
  tests all passed, but the recipe ended with an error, because a reporting tool could not be
  compiled afterwards. `darkmatter` was built and run directly in the clone, with its build output in
  `/tmp`, and so not from an archive as CI does it.

### Slow tests

None of this phase's own tests is slow. All tests below passed.

**Fixed.**

| Tests | OS | Before | After |
| --- | --- | --- | --- |
| `darkmatter` `serialized_code_neighbors` (32 tests) | macOS | 11 s | 0.5 s, by caching `font_size()` |
| `darkmatter` `shipped_schema_corpus::loadable_shipped_schemas_resolve_and_lower` | Windows | 7.9 s | 3.4 s at most, split into three tests |
| `darkmatter` `predict_conflicts::a_rename_search_is_completed_without_git`, new in this phase | Windows | 5.9 s under load, 3.0 s alone | 1.1 s alone |

**Slow only under load.** In the last full `darkmatter` runs, 9 more tests took 5.0 to 6.9 s on Windows
and 13 took 5.7 to 7.6 s on WSL2. Run without the rest of the suite, the slowest took 4.6 s on Windows
and 1.9 s on WSL2.

**Still slow after two attempts.** 73 tests in the `darkmatter` area on Linux, 72 of them in
`darkmatter-lsp`. This phase changed nothing in that package. Three of the 19 run separately were
still above 5 s (5.5 to 5.8 s). The cause seen in a profile is shared: each test process prepares
Claudine's whole schema bundle.

1. Leaving out the search for contested defaults when all come from one file
   (`simplified-schema/lib/src/resolve/default_origins.rs`): no gain, reverted.
2. Limiting glibc to one memory arena, because the growth of a second one took 1 s of system time:
   5.1 s became 4.75 s. Too little for a setting that would apply to every test, so not adopted.

Times are from the full run.

| Module | Tests |
| --- | --- |
| `darkmatter-cli::l1` `claudine_schema_bundle` | `md_compose_keeps_a_claudine_prompt_with_a_blast_radius_entry_claudine_s` 7.1 s |
| `darkmatter-lsp` `providers` | `frontmatter::sequence_tests::diagnostics_then_point_requests_reuse_one_snapshot` 7.0 s |
| `darkmatter-lsp::l1` `affected_refresh` | `a_sequence_finding_is_cleared_from_its_source_by_the_owners_edit` 10.0 s, `a_sequence_finding_is_cleared_from_its_source_by_the_owners_close` 7.0 s |
| `darkmatter-lsp::l1` `claudine_editor_parity` | `depth4_start_then_branch_hovers_generated_verbs_and_parameters` 9.0 s, `depth4_start_else_branch_hovers_generated_verbs_and_parameters` 8.8 s, `the_registered_loop_hovers_inline_and_completes_its_keys` 8.6 s, `claudine_variadic_calls_run_no_actions_under_editor_requests` 7.9 s, `claudine_nonnullable_null_runs_no_actions_under_editor_requests` 7.8 s, `claudine_depth4_acting_stacks_run_no_actions_under_editor_requests` 7.8 s, `claudine_generated_verb_calls_run_no_actions_under_editor_requests` 7.7 s |
| `darkmatter-lsp::l1` `claudine_schema_discovery` | `a_registered_root_union_keeps_its_editor_declarations` 13.3 s, `trigger_payload_properties_hover_without_a_schema` 12.7 s, `an_authored_redeclaration_wins_over_the_trigger_per_property` 11.3 s, `renamed_events_hover_with_the_claudine_name` 8.9 s, `markdown_states_template_computed_name_observation` 8.8 s, `yolo_hovers_as_a_provider_request_separate_from_shell_approval` 8.6 s, `markdown_states_observes_all_authored_actions_without_evaluating_templates` 8.1 s, `the_effective_schema_in_the_repository_is_the_registered_bundle` 7.6 s, `markdown_states_template_shell_marker_observation` 7.5 s, `markdown_states_template_expression_marker_observation` 7.5 s, `markdown_states_observes_a_list_and_retires_stale_findings_after_an_unsaved_change` 7.5 s, `markdown_states_whole_list_observation` 7.3 s, `markdown_states_name_observation` 7.3 s, `markdown_states_template_observation` 7.2 s, `markdown_states_offset_observation` 7.0 s, `markdown_states_map_observation` 6.8 s, `required_property::required_property_keeps_an_arm_a_start_write_can_select` 5.5 s, `required_property::required_property_union_and_reference_shapes_locate_the_declaration` 5.5 s, `sequence_documents_use_the_state_trigger_or_the_yaml_kind` 5.4 s |
| `darkmatter-lsp::l1` `claudine_schema_key_parity` | `referenced_markdown_task_and_yaml_use_the_same_closed_role` 6.6 s, `a_task_containers_schema_does_not_declare_task_file_keys` 6.0 s, `a_group_schema_cannot_declare_closed_group_keys` 5.8 s, `utf8_crlf_publishes_the_runtime_findings` 5.5 s, `utf8_lf_publishes_the_runtime_findings` 5.2 s, `a_catalog_root_keeps_its_open_data` 5.0 s |
| `darkmatter-lsp::l1` `claudine_task_guards` | `task_guards_nested_lifecycle` 12.0 s, `task_guards_group` 11.4 s, `task_guards_check_pid_arguments` 11.0 s, `task_guards_leave_data_when_untyped` 10.1 s, `task_guards_root_literal` 9.7 s, `a_misplaced_group_when_stays_unknown` 9.7 s, `task_guards_malformed_yaml_expression_has_one_diagnostic` 9.6 s, `task_guards_root_block` 9.5 s, `task_guards_root_folded` 9.4 s, `task_guards_root_flow` 9.0 s, `markdown_lifecycle_guards_check_pid_arguments` 8.9 s, `task_guards_inline_sequence` 8.8 s, `task_guards_markdown_root_lifecycle` 7.7 s, `task_guards_local_kind_keeps_registered_globals_out` 6.9 s |
| `darkmatter-lsp::l1` `current_member_diagnostics` | `sequence_task_guard_known` 5.5 s |
| `darkmatter-lsp::l1` `edit_action_editor` | `claudine_malformed_operands_are_diagnosed_where_written_in_both_branches` 8.1 s, `claudine_completion_offers_edit_in_initialize_and_start_and_hover_describes_it` 7.7 s, `claudine_motivating_workflow_raises_no_schema_diagnostic` 7.6 s |
| `darkmatter-lsp::l1` `lifecycle_host_profile` | `resume_pacing::a_malformed_resume_delay_is_flagged_at_its_delay_key` 10.3 s, `resume_pacing::resume_completes_delay_backoff_and_backoff_values` 10.1 s |
| `darkmatter-lsp::l1` `registered_error_codes` | `container_events::reads::catalog_document` 11.7 s, `container_events::reads::task_file` 10.9 s, `container_events::reads::inline_group` 9.7 s, `container_events::reads::catalog_file` 9.4 s, `container_events::reads::inline_sequence` 9.1 s, `container_events::reads::group_file` 9.0 s, `cold_sessions::a_typed_failure_handler_prepares_no_event_template` 8.1 s, `recovery_codes::the_outer_detail_and_the_cause_detail_narrow_independently` 6.5 s, `lifecycle_call_form::lifecycle_call_form_refusals_are_classified_in_markdown_and_yaml_stacks` 6.5 s, `container_events::judged::inline_group` 6.1 s, `container_events::a_key_named_like_an_event_is_no_stack` 6.0 s, `lifecycle_call_form::lifecycle_call_form_codes_detail_and_verbs_complete_and_validate` 5.9 s, `container_events::judged::task_file` 5.7 s, `container_events::judged::catalog_file` 5.2 s, `constant_false_guard::constant_false_guard_handler_is_accepted_and_misspellings_are_flagged_in_both_hosts` 5.2 s, `container_events::judged::inline_sequence` 5.1 s, `container_events::judged::group_file` 5.0 s |

## Phase 4

Base commit `23bba61b4`. Host Linux, Git 2.55.0.

### What was built

- **Status facts** (`sniff/lib/src/filesystem/git/remote_refresh.rs`, `status_report.rs`, `types.rs`).
  Every comparison and status field of `WorktreeInfo` is optional, so "not examined" and "could not
  tell" are `null` and never look like zero or "no conflict". `WorktreePrediction` on the request
  decides which worktrees get a conflict prediction. Counts, ancestry and prediction come from one
  `ComparisonContext::compare`; a failed prediction no longer fails the report.
- **Overlap.** Worktrees are gathered beside the top-level status, and each worktree's comparison beside
  its status scan.
- **Text and JSON** (`sniff/cli/src/output/filesystem/mod.rs`, `commands/repo.rs`). The current worktree's
  line gets a warning for a predicted conflict and says so when Git could not tell.
- **`wt list`** (`worktree/lib/src/listing.rs`, `worktree.rs`, `list.rs`, `cache.rs`). The saved
  comparison file is gone. `ListingComparisons` answers each pair once per listing, in memory. Counts
  run in process, and one `git merge-tree` runs per diverged pair.
- **Ancestry.** `ComparisonContext::is_ancestor`, for the caption of `wt list`.

### Departures from the plan

- Comparison inputs are captured per detailed worktree, not once for all.
- A merge setting that changes during the wait of `wt list` causes a full second gather.
- A strictly behind caption starts one real `git rev-list --first-parent`. Only ordinary counts are free
  of Git processes.

### Fixed along the way

- Branch names were read as markup in the worktree line and under Meta, Local branches, of
  `sniff repo git-status`. They are now escaped.

Seen and left alone: from the main checkout, `--worktree X` prints "you are in the main worktree
located at" with the path of X. It did so before.

### Requirement to test

`status` is `filesystem::git::status_report::tests`, `refresh` is
`filesystem::git::remote_refresh::tests`, `cli` is `sniff-detection-cli::l1 git_status_worktrees`,
`listing` and `worktree` are the test modules of those files in the `worktree` library.

| Behavior | Test |
| --- | --- |
| Which worktrees are predicted, with counters | `status::only_the_requested_worktrees_are_predicted`, `status::a_history_selector_does_not_narrow_the_prediction` |
| Unknown prediction keeps the counts; unrelated history | `status::{a_failed_prediction_keeps_the_counts, unrelated_history_conflicts_and_is_not_merged}` |
| Nulls, real zeros and false | `status::{facts_that_were_not_examined_are_null_and_zeros_are_answers, concrete_worktree_facts_are_read_as_present}` |
| Failed count fails the report | `status::history_that_cannot_be_counted_fails_the_report` |
| Settings of each worktree | `status::each_worktree_is_compared_under_its_own_configuration` |
| Selector order, source of tips, overlap and its counters | `refresh::{a_selector_prefers_branches_and_then_the_first_name, observed_refs_are_the_only_source_of_tips, overlapped_work_runs_at_once_and_is_counted}` |
| Wording, escaping, sibling heading | `sniff-detection-cli` renderer tests `each_prediction_outcome_has_its_own_wording`, `unavailable_counts_are_left_out`, `a_base_name_is_never_read_as_markup`, `a_selected_sibling_never_borrows_the_launch_worktrees_facts` |
| Launch directory, output forms, selectors, filters, absent tip, other reports unchanged | `cli::*` (21 tests) |
| Styled terminal output | `level2_git_status_headers_and_links_render_styled_in_tmux` |
| One computation per pair, independent pairs overlap | `listing::{threads_asking_for_one_pair_share_one_computation, independent_pairs_are_compared_side_by_side}` |
| Changed tips or settings rerun, unchanged ones survive | `listing::{recaptured_inputs_keep_or_drop_every_answer, a_later_gather_compares_only_what_moved}`, `worktree::{a_later_listing_sees_an_advanced_branch_tip, a_later_listing_sees_an_advanced_default_tip}`, `list::tests::pipeline::a_merge_setting_changed_during_the_wait_compares_again` |
| Failure is unknown and shared by one listing only | `listing::{a_merge_git_cannot_try_is_unknown_for_that_listing_only, unreadable_inputs_make_comparisons_unavailable}` |
| Old comparison file unread and unchanged, none created | `listing::a_comparison_file_from_an_earlier_version_is_left_alone` |
| Configured merge driver runs | `listing::the_configured_merge_driver_decides_the_answer_of_every_listing` |
| Git processes against logical questions | `worktree::every_listing_counts_in_process_and_merges_only_the_diverged_branch`, `listing::a_behind_caption_with_forks_starts_git_only_for_its_line_and_merges` |
| Ancestry | `comparison::history::tests::ancestry_is_asked_in_the_captured_history`, `listing::ancestry_is_answered_or_denied` |

### Verification on Linux

- **Bracket 1** (tests chosen by blast radius: 1169 reached, 200 selected, the other 969 covered by
  bracket 2): 200 passed.
- **Bracket 2**, whole areas: `sniff` 4205 passed, 44 skipped; `worktree` 1499 passed, 13 skipped.
  `just lint` in both, and `cargo clippy --all-targets -- -D warnings` for `sniff`,
  `sniff-detection-cli`, `worktree` and `git-wt-cli`: clean.
- **Bracket 3**: all 26 dependent packages compile with all targets. `darkmatter`
  `predict_conflicts`: 15 passed. No other dependent uses the changed types.
- L2: 1 passed.
- `just check-tier-coverage`: 36 areas listed, no test stranded.
- After these runs the slow tests were worked on (see "Slow tests"). Repeated since then: the changed
  module of `sniff` (14 passed), all of `worktree` (1499 passed) and of `biscuit-visualized` (1168
  passed), `just lint` in `worktree`, and clippy for `sniff` and `git-wt-cli`. The other packages whose
  tests use the four crates that are now optimized were not run again.

`cd worktree && just test-perf`: 13 passed, no limit changed.

| Measurement | Result | Limit |
| --- | --- | --- |
| First gather | 19.9 ms | 300 ms |
| Repeated gather | 19.0 ms | 120 ms |
| Whole `wt list` | 74.7 ms | 1 s |

### Other operating systems

Full suites through `just cross-check`. No fix round was needed on any system.

| Package | macOS | Windows | WSL2 |
| --- | --- | --- | --- |
| `sniff` | 3186 passed | 3066 passed | 3163 passed |
| `sniff-detection-cli` | 1041 passed | 1033 passed | 1042 passed |
| `worktree` | 886 passed | 860 passed | 888 passed |
| `git-wt-cli` | 611 passed | 566 passed | 611 passed |

- `git-wt-cli` ran again in full on all three after the slow-test work; the table shows that run. The
  shortened `sniff` test ran with its module on all three (14 passed each).
- The first WSL2 runs of the last three packages failed before any test, because the disk was full.
  I deleted build output only in this worktree's own clone there (`debug/incremental` and leftover
  upload files), as the `os` skill describes. The disk is still 98 % full, mostly from other clones.

### Slow tests

On Linux and macOS no test took 5 s. All tests below passed.

**Fixed.** `comparison::history::tests::ancestry_is_asked_in_the_captured_history`, new in this phase:
5.8 s on Windows, now 0.9 s. It asked Git about 81 pairs of commits; seven cover every relation.

**Faster, still slow.** The graph layout tests of `git-wt-cli`, which this phase had not touched. Two
attempts, both kept:

1. `assert_laid_out` measures each candidate diagram once, not once per plan.
2. The test profile also optimizes `biscuit-visualized`, `font-types`, `harfrust` and `rustybuzz`.

| Test in `commands::git_graph::tests` | Windows, full run | Windows, alone | WSL2, full run | WSL2, alone |
| --- | --- | --- | --- | --- |
| `gathered_graph_lays_out_sparse_lanes_at_56` | 13.9 → 7.6 s | 6.5 → 5.3 s | 11.5 → 10.4 s | 5.0 → 3.9 s |
| `gathered_graph_lays_out_sparse_lanes_at_120` | 11.6 → 6.2 s | 5.5 → 4.5 s | 8.8 → 6.0 s | 4.0 → 3.2 s |
| `the_observed_graph_keeps_recent_commits_on_every_lane_at_200x60` | 10.7 → 6.6 s | 4.6 → 3.9 s | 8.6 → 8.5 s | 4.0 → 3.3 s |

On Linux the first went from 1.34 s to 0.60 s.

**Slow only under load, not worked on.** In the last full Windows run 33 more `git-wt-cli` tests took
5.0 to 8.2 s: `remove` (17), `list_prs` (11), `list_flags` (3) and `powershell_wrapper_exec` (2). Six of the `remove` tests run without the rest of the suite took 2.1 to 3.1 s.
Each starts many Git and `wt` processes.

## Phase 5

Base commit `23bba61b4` plus the uncommitted work of phase 4. Host Linux, Git 2.55.0.

### Input audit

`sniff/lib/tests/l1/comparison_inputs.rs` (14 tests) asks the public API (`ComparisonContext::capture`
and `compare`, and `merge_conflicts_with_branch_at`) about real repositories, with one edit per case and
the unedited answer asserted first. Refused cases also assert that no process was started.

| Loader or validator | Shapes covered | Test |
| --- | --- | --- |
| Configuration file | include before, after and absent, last value wins, quoted, continued, CRLF, no final newline | `configuration_syntax_is_read_as_git_does` |
| Configuration file, malformed | stray token, no key, open section, open quote, included file: file and line | `malformed_configuration_is_refused_with_its_place` |
| Per-worktree configuration | override and control | `a_worktree_has_the_last_word_on_a_setting` |
| Boolean | no value, empty, spellings, number, `null`, junk | `a_boolean_has_gits_spellings` |
| Nonnegative integer | no value, empty, 0, unit, `i32::MAX`, overflow, negative, `null`, two values | `a_limit_is_a_nonnegative_integer` |
| Enum | no value, each mode, `null`, unknown | `directory_renames_have_three_modes` |
| Remaining keys | one effect and one rejected value each | `rename_detection_is_decided_by_both_sections`, `settings_that_leave_this_merge_alone_are_still_checked`, `settings_that_decide_the_history_refuse_the_comparison` |
| Driver and filter commands | command, empty, no value; selected and not selected | `a_configured_program_blocks_only_the_paths_that_select_it` |
| `shallow` | empty, duplicate, CRLF, no final newline; short ID, trailing junk, blank line, long ID, `null` | `a_shallow_file_is_a_list_of_commits` |
| `info/grafts` | empty, comments, CRLF, new parent, new root; duplicate, short ID, junk, missing parent, `null` | `a_graft_file_gives_commits_other_parents` |
| Replacement refs | packed, loose over packed, CRLF; empty, short ID, symbolic, missing, other type, circular, bad name, bad packed record | `a_replacement_ref_holds_one_object_id` |
| `info/alternates` | comments, quoted, duplicate, relative, empty; missing directory, open quote, junk after quote, a file | `an_alternates_file_is_a_list_of_directories` |

The command line has one control and one malformed case per loader, plus an invalid merge setting that
leaves `has_conflicts` `null` beside valid counts (6 new tests in
`sniff/cli/tests/l1/git_status_worktrees.rs`).

**Defects found and fixed** (each test failed first):

- A configuration file with a syntax error was reported without its file or line. It now reads
  `<file>:<line>: invalid configuration syntax`.
- `merge_conflicts_with_branch_at` blamed the branch when a replacement of its commit was missing. The
  inputs are now captured before any commit is read, so the error names the replacement.

**Not located to a line**: a malformed `shallow` file in `sniff repo git-status`, and, on Linux and macOS
only, an alternate that is a file (Windows gives file and line). Both are in `decisions-for-review`.

**Search for swallowed errors** (`serde(default)`, `filter_map`, `unwrap_or_default`, `.ok()`) in the
changed readers. No finding needed a fix:

| Place | What happens to the error |
| --- | --- |
| `settings.rs`, boolean and limit | becomes `InvalidSetting`, which names key and value |
| `snapshot.rs`, replacement names | becomes a malformed-record error |
| `snapshot.rs`, stores gix resolves | a store left out makes the capture fail |
| `history.rs`, Git's counts and IDs | becomes an error |
| `version.rs` | an unreadable version counts as unsupported |
| `object_stores.rs` | formatting and end of input only |
| `worktree/lib/src/listing.rs` | the comparison becomes unavailable (`?`), as designed |

No changed type uses `serde(default)`.

### Documentation

- New: decision flows for the command and the library, a `jq` example with `== false`, the three
  independent `null` groups, the merge direction, partial clones, and a migration table for the removed
  cache functions.
- Corrected: `worktree/docs/cli/list.md` still described the comparison cache and said Git before 2.38
  gives `?`. `sniff/docs/dependencies.md` and `sniff/lib/Cargo.toml` said that all Git access is in-process.
- The Darkmatter caller skill describes `predict_conflicts` and was published.
- The failure example in the Claudine lifecycle page showed the old configuration message; it now shows the
  file and line.

### Record for the final review

Review correction, 2026-12-30: the failed-count entry in `decisions-for-review` previously said the
spec left failed counts unspecified. The spec's "Share the comparison in Sniff" section explicitly
says to propagate Sniff's existing history errors. The implementation follows that instruction;
`filesystem::git::status_report::tests::history_that_cannot_be_counted_fails_the_report` passed in
the review's Linux `just test-slice` run. The entry above now describes that requirement correctly.

- **Git 2.37.0**, supplied by the spec and not measured here: `git merge-tree` with the exact arguments and
  two valid commit IDs ends with usage exit 129. That is one of the two results that allow the merge in memory.
- **First Git that honors `GIT_NO_LAZY_FETCH` in a merge**, from the upstream sources: 2.46.0, and the
  patch releases 2.39.4, 2.40.2, 2.41.1, 2.42.2, 2.43.4, 2.44.1 and 2.45.1.
- **Unsupported formats**: SHA-256 objects and reftable refs are refused by name, never guessed.
- The spec was left as decided, apart from its status fields.

Text in a linked worktree whose branch changed the same line as `main` (`sniff --plain repo git-status`):

```txt
- Current Worktree:
  - you are in the login worktree located at /tmp/tmp.CjUxacqE6w/login
  - this worktree is on the feat/login branch and is 1 ahead, 1 behind of main
  - merging with main would conflict
```

The same worktree in `sniff --json repo git-status`, read with `jq .worktrees`:

```json
{
  "feat/login": {
    "ahead": 1,
    "base_branch": "main",
    "behind": 1,
    "branch": "feat/login",
    "changed_files": 0,
    "dirty": false,
    "filepath": "/tmp/tmp.CjUxacqE6w/login",
    "has_conflicts": true,
    "is_current": true,
    "merged": false,
    "sha": "54276da5e6100d29c463f1d33e2b45d588dadc22"
  }
}
```

### Verification

Linux, on the final sources unless noted:

| Command | Result |
| --- | --- |
| `cd sniff && just test --no-fail-fast` | 4,228 passed, none at 5 s or more |
| `cd worktree && just test --no-fail-fast` | 1,503 passed, none at 5 s or more |
| `just lint` in `sniff` and `worktree` | passed |
| clippy, `--all-targets -D warnings`: `sniff`, `sniff-detection-cli`, `worktree`, `git-wt-cli` | passed |
| `cargo check -p sniff --no-default-features`; clippy of `sniff` with `--features remote` | passed, before the last test-only edits |
| Darkmatter `predict_conflicts` slice; tests that read the edited documents | 16 and 63 passed |
| `level2_git_status_headers_and_links_render_styled_in_tmux` | passed |
| `just check-tier-coverage` | passed |
| `cd worktree && just test-perf` | 13 passed: first gather 20.0 ms (limit 300), repeated 19.2 ms (limit 120), full `wt list` 46.0 ms (limit 1 s) |

**Test scope**: the blast-radius selection stops at 200 tests and left out 1,546 more, so the full suites of
the changed packages ran instead. No exported signature changed in this phase; of the dependents, only the
Darkmatter slices were run. The Claudine edit is one documentation example; the tests that read that page
(`loop_gate_ambient`) passed (9).

Other systems, through `just cross-check`. The runs carry uncommitted changes, so CI cannot reuse them.

| Package | macOS | Windows | WSL2 |
| --- | --- | --- | --- |
| `sniff` | 3,200 passed | 3,080 passed | 3,177 passed |
| `sniff-detection-cli` | 1,050 passed | 1,042 passed | 1,048 passed |
| `worktree` | 890 passed | 864 passed | 888 passed |
| `git-wt-cli` | 611 passed | 566 passed | 611 passed |
| `biscuit-terminal` | 3,696 passed | 3,650 passed | 3,690 passed |
| `darkmatter`, `predict_conflicts` and `shipped_schema_corpus` only | 46 passed | 45 passed | 46 passed |

On WSL2 the full suites ran before the last test-only edits; the edited test modules were run again and passed.

**Fix rounds**: Windows needed one. Four new tests failed there: one expected the less exact alternates
message, and three ran without Git on `PATH`. macOS and WSL2 needed none.

**Disk space**: runs that stopped for lack of space before any test started were repeated. Old build outputs
were deleted from this worktree's own clones on the WSL2 and Windows hosts. The last Windows runs used
`BISCUIT_BUILD_MIN_FREE_GIB=30` instead of the default 50, with 38 GiB free.

**Slow tests**:

| Test | System | Before | After |
| --- | --- | --- | --- |
| `cli::files_verbose_link_destinations_match_native_absolute_paths`, split into four by root shape (one attempt) | macOS | 6.0 s alone, 5.5 s in the package | 2.7 s each |
| `remove::lifecycle::tests::a_target_without_a_checkout_names_no_late_change`, split into five (one attempt) | macOS, Windows | 9.2 s, 6.2 s in the package | under 5 s |
| `commands::git_graph::tests::gathered_graph_lays_out_sparse_lanes_at_56` | Windows | 7.0 s in the package | 6.1 s with 10 others; still slow |
| `commands::git_graph::tests::gathered_graph_lays_out_sparse_lanes_at_120` | Windows | 5.8 s in the package | 5.3 s with 10 others; still slow |

The two graph tests were not changed: phase 4 used both attempts on that group. `sparse_lanes_at_56` also took
5.1 s in the WSL2 package run and 4.4 s with nine others. `the_observed_graph_keeps_recent_commits_on_every_lane_at_200x60`
took 5.8 s in the Windows package run and 3.7 s in the small run. Other tests passed 5 s only in the first
macOS runs, when that host was busy, or in some full Windows runs of `worktree`; the last full runs of `sniff`,
`sniff-detection-cli` and `worktree` on macOS and Windows had none.
