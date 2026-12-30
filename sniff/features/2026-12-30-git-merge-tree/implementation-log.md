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
message-to-agent: |-
    Phase 3 finished `ComparisonContext::compare` and the paths-only `conflict_paths` (crate-private)
    in `sniff/lib/src/filesystem/git/comparison/prediction.rs`.
    - `merge_conflicts_between` is now a wrapper over `conflict_paths` that captures its own context.
      `remote_refresh.rs::get_worktrees_from_snapshot` still calls it once per worktree, beside its own
      `ahead_behind` and `is_ancestor`, and a failed prediction still fails the whole command there.
      Replace all three with one `compare(.., MergeDirection::IntoBranch, ..)` on a shared context:
      `is_clean: None` is then "unknown", with valid counts.
    - `compare` returns an error only when the counts fail. `None` covers every failed prediction and a
      merge without Git that would need a rename search. The reason is logged at debug level only.
    - Missing yet: `ComparisonContext::is_ancestor`, which phase 4 needs for the `wt` caption.
    - `ComparisonContext::same_inputs` resolves Git if that has not happened yet.
    - Counters: `git.merge_tree_attempts` (Git was asked, whatever came of it) and `git.gix_merges`.
      Neither moves for contained, equal or disabled comparisons.
    - Tests in the crate can replace chosen Git commands: `GitRunner::with_script` returns exact bytes
      without a process; `None` from the script lets the real Git run. See `comparison/tests.rs`.
      A case without Git in an integration test re-enters its own test in a child with an empty `PATH`
      (`without_git` in `sniff/lib/tests/l1/merge_conflict_prediction.rs`).
    - Under `LiveDrivers` without Git, attribute files on disk, in the index and in the destination
      commit must have equal bytes. A checkout converted to CRLF therefore gives unknown.
    - `sniff/docs/cli/repo_git-status.md` still says that conflicts are reported in JSON only and that
      other worktrees report `false`. That is true until phase 4 changes it.
    - Build hosts: Windows has less free space than the 50 GiB preflight limit, so run
      `BISCUIT_BUILD_MIN_FREE_GIB=40 just cross-check ... --os windows`.
    - The WSL2 host has about 4 GiB free, too little for a `darkmatter` cross-check there. Free space
      first, or build in its `/tmp` as the log of phase 3 describes.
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
