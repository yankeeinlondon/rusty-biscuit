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
message-to-agent: |-
    Phase 1 left these parts in `sniff/lib/src/filesystem/git/comparison/`; nothing calls them yet.
    - `mod.rs`: `ComparisonContext` is public but has no public constructor. `capture`,
      `same_inputs` and `first_parent_rows` are Phase 2 and `compare` is Phase 3; build contexts
      through `ComparisonContext::from_snapshot`. Remove the module's `#![allow(dead_code)]` once
      real callers exist.
    - `snapshot.rs`: only the struct and its contract. `object_stores` must come from
      `object_stores::resolve`, which already handles nesting, cycles, quoting and located errors.
    - `private.rs`: `PrivateRepository::create(ours, theirs)` makes the empty layout with HEAD and
      MERGE_HEAD. Still to add: the private config file (data settings and object format), replace
      refs, shallow, grafts and .gitattributes. The runner already sets core.hooksPath and
      core.attributesFile through GIT_CONFIG_COUNT, which outranks the config file. If more
      settings go that way, raise the count.
    - `command.rs`: run every Git child with `GitRunner::run(&Workspace, &args)`. An exit status or
      signal is a normal result (`status.code()` is None for a signal). Only
      `GitRunError::is_missing()` permits the fallback without Git. A live `Workspace` strips
      GIT_REPLACE_REF_BASE, GIT_SHALLOW_FILE and similar variables, so capture must check for them
      itself and reject them. The Git version probe of rule 11 is not written.
    - Rule 16 needs the resolved executable for snapshot equality. `ResolvedGit` has the path as a
      private field; an unused accessor would have failed lint, so add it when needed.
    - Tests: `command_tests.rs` uses this test binary as a stand-in Git through
      `Program::Injected`. Its stdout begins with libtest's "running 1 test" banner, so it cannot
      supply exact merge output; Phase 3's byte fixtures need another seam, such as an injected
      `CapturedOutput`. `Source::new()` is a small conflicting repository built with fast-import.
    - Build hosts: Windows has about 48 GiB free, below the 50 GiB preflight limit, and WSL is
      about 94% full. `BISCUIT_BUILD_MIN_FREE_GIB=40 just cross-check ... --os windows` works. On
      WSL, `just sweep build-wsl` frees this checkout's incremental caches.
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
