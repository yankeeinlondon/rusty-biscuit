---
spec: "/home/build/wt/rusty-biscuit/feat-symbol-blast-radius/tree-hugger/features/2026-11-26-blast-radius/spec.md"
plan: "tree-hugger/features/2026-11-26-blast-radius/plan.md"
implemented_by: "claude/opus"
started_phase: "1"
source_files_during_phase_1:
  - sniff/lib/src/error.rs
  - sniff/lib/src/filesystem/mod.rs
  - sniff/lib/src/filesystem/git/mod.rs
  - sniff/lib/src/filesystem/git/types.rs
  - sniff/lib/src/filesystem/git/status.rs
  - sniff/lib/src/filesystem/git/changed_paths.rs
  - sniff/lib/src/filesystem/git/git_path.rs
  - sniff/lib/src/filesystem/git/committed_tree.rs
  - sniff/lib/src/filesystem/git/changed_paths_tests.rs
  - sniff/lib/src/filesystem/git/index_reads_tests.rs
  - sniff/lib/src/filesystem/git/observe_changed_paths_tests.rs
  - sniff/lib/tests/l1/committed_tree.rs
  - tree-hugger/cli/src/main.rs
  - tree-hugger/cli/src/changed.rs
  - tree-hugger/cli/tests/changed/main.rs
  - tree-hugger/cli/tests/changed/bases.rs
  - tree-hugger/cli/tests/changed/cache.rs
  - tree-hugger/cli/tests/changed/empty.rs
  - tree-hugger/cli/tests/changed/failure.rs
  - tree-hugger/cli/tests/changed/index_corruption.rs
  - tree-hugger/cli/tests/changed/ownership.rs
  - tree-hugger/cli/tests/changed/parser.rs
  - tree-hugger/cli/tests/changed/paths.rs
  - tree-hugger/cli/tests/changed/selection.rs
  - tree-hugger/cli/tests/changed/type_changes.rs
  - tree-hugger/cli/tests/symbols/grouping_reports.rs
docs_updated_during_phase_1:
  - sniff/docs/sniff-library-architecture.md
  - sniff/docs/dependencies.md
  - sniff/lib/README.md
  - tree-hugger/docs/cli.md
  - tree-hugger/docs/symbol-reports.md
  - tree-hugger/docs/symbol-reports/changed-files.md
  - tree-hugger/docs/symbol-reports/package-stats.md
  - tree-hugger/docs/cache-design/entry-format.md
  - tree-hugger/docs/testing.md
  - tree-hugger/README.md
  - tree-hugger/cli/README.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
  - .claude/skills/sniff/SKILL.md
  - .claude/skills/sniff/architecture.md
  - .claude/skills/tree-hugger/SKILL.md
  - .claude/skills/tree-hugger/cli-architecture.md
  - .claude/skills/os/windows-paths.md
packages:
  - sniff
  - tree-hugger-cli
message_to_agent: |-
  Phase 1 landed the Sniff base API that later phases build on. `GitRepo::observe_changed_paths(base)`
  (sniff/lib/src/filesystem/git/changed_paths.rs) returns `ChangedPaths { base: ResolvedChangedBase,
  paths: Vec<GitPath> }` and runs its status walk with filter drivers disabled. Use it for symbol mode.
  Open the base with `committed_tree_at(commit_id)`; a `None` commit_id is the empty tree, so there is
  nothing to read. `changed_paths` is the file-only projection with `git status` filter behavior, and
  `hug`'s `--changed`/`--changed-files` still use it through `cli/src/changed.rs::resolve`.
  `CommittedTreeSnapshot::{read_git_path, entries_under}` read byte-native paths and list metadata
  without loading blobs. `GitPath::to_native_path` keeps Git's `/` on Windows on purpose
  (`working_state` ids depend on it). The EOL reader (plan rule 5) is still Phase 3 work. The CLI's
  `ChangedRequest { flag: ChangedFlag, base }` already tells the two flags apart, which Phase 3
  needs when `--changed` becomes declaration-level. Use `failure()`'s per-flag hints as the pattern.
decisions_for_review:
  - |-
    The base metadata field `merge_base` is a yes/no flag saying whether `commit_id` is a merge base
    (the `upstream` and `default` forms) rather than a commit ID of its own. The plan lists the field
    names but not their types. In merge-base mode the commit used is the merge base, so a second ID
    would only repeat `commit_id`. The alternative (an optional merge-base ID beside the selected
    ref's tip ID) would tell a reader which tip was used, at the cost of a second commit field. Changing
    it means editing `ResolvedChangedBase` in Sniff and the few tests that read it; nothing in `hug`
    reads it yet.
  - |-
    On Windows, `GitPath::to_native_path` rejects any name shaped like an 8.3 short name (one to six
    characters, `~`, digits, an optional extension of up to three characters, for example `GIT~1` or
    `PROGRA~1`), not only Git's own `.git` aliases. The plan asked to reject NT forms "that could alias
    another entry", and any such name can alias a long name when short names are enabled. The
    trade-off is that a rare legitimate file named like `notes~1.md` is reported as an
    unrepresentable path on Windows. The narrower choice (reject only `git~N`) would need a one-line
    change in `is_short_name_form` and its test table.
  - |-
    `observe_changed_paths` (the new API that later symbol comparison will use) runs its status walk
    with content filters removed, while `changed_paths` (file-only selection, used by today's
    `--changed`/`--changed-files`) keeps `git status` behavior. The plan describes a shared private
    implementation with an explicit policy but does not say which public method carries which policy.
    The alternative is exposing the policy as a parameter on one public method. If reviewers prefer
    that, both methods collapse into one call with an option; callers in `hug` change by one argument.
  - |-
    A non-symbolic `refs/remotes/origin/HEAD` (pointing straight at a commit) is accepted for
    `default`, with `selected_ref` set to `refs/remotes/origin/HEAD`. The spec speaks of the symbolic
    ref and its target. Rejecting the direct form would be stricter but would fail on repositories
    where tooling wrote the ref directly. Rejecting it would be a small change in `default_branch_ref`.
  - |-
    In a shallow repository, a merge-base search that finds exactly one base is trusted, while any
    walk error or a count other than one is reported as incomplete history. The plan says a walk that
    reaches a shallow boundary "without a unique reliable result" is incomplete. gix does not report
    whether the walk reached the boundary, so the implementation cannot tell a unique base found
    inside the boundary from one found next to it. The stricter alternative (refuse every merge-base
    form in a shallow repository) would block common CI checkouts.
  - |-
    Base resolution now runs before the status walk. When a repository has both index conflicts and a
    base that cannot be resolved, the base error is reported instead of the conflict error (previously
    the conflict error came first). This avoids a status walk that cannot be used. Restoring the old
    order means moving the status walk above `resolve_base` in `GitRepo::observe`.
---

# Implementation Log for 2026-11-26-blast-radius (6 phases)

## Phase 1

- Started Phase 1 (base resolution): Wave 1 "Pin Git bases" in Sniff, then "Add file selector" in `hug`.

### Pin Git bases (Sniff)

- `ChangedBase` gained `Head`, `Upstream`, `DefaultBranch`, `from_token` (only lowercase
  `head`/`upstream`/`default` are keywords) and `label()` (`head` for an omitted base).
- New `sniff/lib/src/filesystem/git/changed_paths.rs`: `GitRepo::observe_changed_paths(base) ->
  ChangedPaths { base: ResolvedChangedBase { requested, selected_ref, commit_id, merge_base }, paths:
  Vec<GitPath> }`. One `head_id_opt`, one base resolution, one status walk pinned with gix
  `Platform::head_tree` to that HEAD's tree (empty-tree id when unborn), and the optional tip diff
  against the same HEAD. `changed_paths` moved here as the file-only projection
  (`GitPath::to_native_path`), so `working_state` keeps its existing contract.
- Status policy: a private `StatusFilters::{Configured, Disabled}`. `observe_changed_paths` clones the
  repo and removes every `filter` section from `config_snapshot_mut` before its walk; `changed_paths`
  and `working_state` keep the configured pipeline. The configuration on disk is never written.
- Upstream: `branch.<name>.remote = .` → `branch_remote_ref_name`; otherwise
  `branch_remote_tracking_ref_name` (fetch direction). Default: symbolic `refs/remotes/origin/HEAD` and
  its existing target. Merge base: `merge_bases_many(HEAD, &[tip])`, exactly one result required.
  New typed errors `NoUpstream`, `BaseNeedsBranch`, `MissingBaseRef`, `NoMergeBase`,
  `IncompleteHistory` (shallow), `MultipleMergeBases`.
- New `git_path.rs`: `GitPath` (byte-native, validated components, `as_bytes`, `escaped`, checked
  `to_native_path`). Windows rules (`windows_component_problem`) compile under
  `cfg(any(not(unix), test))` so Linux tests exercise them; the projection also compares
  `biscuit_file::PathIdentity` components with the Git components.
- `CommittedTreeSnapshot::{read_git_path, entries_under}` plus `CommittedTreeEntry` and
  `CommittedEntryKind`; `read_file` now shares the byte-component reader.
- `status.rs`: `status_platform`/`status_iter`/`classify_status_paths` take an optional pinned head tree;
  `collect_path_status_at` is the pinned variant (the unpinned `collect_path_status` is now test-only).

Requirement-to-test mapping (Sniff, all L1 in-process at the public API, F2 real Git repos via git2):

| Requirement | Tests |
| --- | --- |
| keyword parsing, label | `observe::only_the_three_lowercase_keywords_are_keywords` |
| head/omitted pin HEAD, projection equality | `observe::head_forms_pin_head_and_report_it` |
| unborn: empty base; uppercase `HEAD` fails | `observe::head_forms_on_an_unborn_head_are_the_empty_tree`, `index_reads::linked_indexes_…` |
| explicit tag/annotated tag/branch/full and short SHA/expression, `refs/heads/head`, `selected_ref` | `observe::explicit_refs_report_the_ref_they_resolve_through` |
| local upstream, divergence uses merge base | `observe::local_upstream_uses_the_merge_base_not_the_tip` |
| remote upstream via fetch refspec mapping | `observe::remote_upstream_maps_merge_through_the_fetch_refspec` |
| missing upstream / missing tracking ref / detached | `observe::upstream_failures_are_typed_and_distinct` |
| unborn for both merge-base forms | `observe::merge_base_forms_need_a_head_commit` |
| default: missing, dangling, resolved, detached OK | `observe::default_uses_origin_head_target_and_its_merge_base` |
| unrelated histories | `observe::unrelated_histories_have_no_merge_base` |
| criss-cross | `observe::criss_cross_history_reports_every_best_merge_base` |
| shallow (negative and positive control) | `observe::shallow_history_without_a_reachable_base_is_incomplete`, `observe::shallow_history_with_a_reachable_unique_base_resolves` |
| one status walk, zero blob loads, zero diffs, every base form | `observe::every_base_form_is_one_status_walk_and_no_blob_reads` |
| conflicts anywhere, every form | `observe::conflicts_anywhere_fail_every_base_form` |
| corrupt/absent/empty index | `index_reads::*` (observe added to `assert_readers_reject`, the controls and the linked-index matrix) |
| linked worktree own HEAD/branch/index | `observe::a_linked_worktree_observes_its_own_head_branch_and_index` |
| filter sentinel (status alone) with control | `observe::the_observation_status_walk_runs_no_filter_driver` (unix) |
| byte-exact paths | `observe::non_utf8_paths_stay_byte_exact_in_the_observation`, `git_path::tests::*` |
| Windows component rules | `git_path::tests::windows_component_rules` (runs everywhere), `windows_projection_rejects_unrepresentable_components` (Windows only) |
| `read_git_path`/`entries_under` | `l1 committed_tree::entries_under_*`, `read_git_path_reads_names_read_file_cannot_spell`; `observe::observed_paths_read_back_from_the_pinned_base_tree` |

Sniff gates: `just lint` clean; `just test` 3836 passed, 33 skipped, none at or above 5 s.

### Add file selector (`hug`)

- `cli/src/main.rs::ChangedArgs` now carries `--changed[=BASE]` and `--changed-files[=BASE]`, both
  `require_equals`, non-empty-value parsers that name their own flag, `conflicts_with` each other and
  `--prelude`. Help documents the `head`/`upstream`/`default`/ref base forms.
- `cli/src/changed.rs::ChangedRequest` became `{ flag: ChangedFlag, base: Option<String> }`; the base
  maps through `ChangedBase::from_token`, a bare flag stays `Omitted`. Every message (parser,
  ownership, Git failure) uses the flag the user wrote. `failure()` appends `{flag}=default` for
  `NoUpstream` and `{flag}=<ref>` for the other merge-base errors. Both flags still route to
  `changed::resolve` and select files with the existing scan/ownership rules (`changed_paths`, the
  configured-filter projection).
- Tests: every existing changed-file CLI assertion in `cli/tests/changed/` and
  `cli/tests/symbols/grouping_reports.rs` moved to `--changed-files`. Old-spelling coverage:
  `parser::the_original_flag_still_selects_files` (bare, `=head`, `=main`, `=HEAD` equal to the new
  spelling), `parser::both_flags_conflict_with_prelude`, `parser::the_two_flags_conflict`,
  `parser::an_empty_value_is_an_argument_error_for_either_flag`, the help test, and
  `only_the_declaration_commands_accept_the_flag`. New `changed/bases.rs` (F3, the real `hug` binary in
  scratch Git repos): `upstream`/`default` select only the branch's own work for both flags, `head` on
  unborn is the empty base while `HEAD` fails, and keyword failures exit 1 with the suggested
  `{flag}=default` / `{flag}=<ref>` and empty stdout. Unit tests in `changed.rs` cover display, base
  mapping for both flags, flag-named ownership errors and the hint table.
- Docs: `tree-hugger/docs/cli.md`, `docs/symbol-reports/changed-files.md` (base table, merge-base and
  failure guidance, `--changed` marked **planned** to become declaration-level), and the
  `--changed-files` spelling in `docs/symbol-reports.md`, `docs/testing.md`,
  `docs/cache-design/entry-format.md`, `docs/symbol-reports/package-stats.md`, `README.md`,
  `cli/README.md`. Skills: `.claude/skills/tree-hugger/{SKILL,cli-architecture}.md`.

Input robustness (Git config row, Phase 1 fields `branch.<name>.remote`/`merge`, fetch refspecs,
`origin/HEAD`): default outcome is a located typed error before any status walk. Exceptions tested in
`observe::upstream_configuration_shapes_have_distinct_outcomes` (control; absent merge and a remote
without fetch refspecs → `NoUpstream`; empty merge value → `SniffError::Git` "upstream") and
`default_uses_origin_head_target_and_its_merge_base` (absent, dangling, valid). The EOL cells of this
row belong to the Phase 3 EOL reader. The corrupt-index absent/empty/malformed distinctions are
preserved and extended to `observe_changed_paths` in `index_reads`. Smell audit over the new code: no
`#[serde(default)]`, `unwrap_or_default`, `filter_map(..as_str())` or `.ok()` on a load-bearing read;
`named_ref` only skips the ref-name lookup for tokens that are not valid ref names, and its lookup
errors propagate.

Gates: tree-hugger `just lint` clean; `just test` 5843 passed, none at or above 5 s. Dependents:
darkmatter's committed-tree and config tests (100, `-E 'test(/config_load|config_permission|config_fields|config_migration|committed/)'`)
pass; tree-hugger-cli is the only consumer of `changed_paths`/`ChangedBase`, and a repository-wide search
found no exhaustive match on `SniffError` or `ChangedBase` outside sniff and tree-hugger.

### Cross-OS check (Windows)

The Windows branch of `GitPath::to_native_path` never compiles on Linux, so both touched packages ran
`just cross-check <package> --os windows`.

- Attempt 1, `sniff`: 2736/2737 passed. `changed_paths_tests::non_ascii_and_spaced_paths_survive`
  failed because the Windows projection joined components with `\` where the old lossy projection kept
  Git's `/`. That also mattered beyond the test: `working_state` hashes the projected path so its id is
  equal across OSes. Fix: the Windows projection validates each component and keeps Git's spelling
  (`/`). `git_path::tests::native_projection_keeps_every_component_in_git_spelling` now asserts the
  string on every OS. Recorded the trap in `.claude/skills/os/windows-paths.md` (item 16).
- Attempt 2, `sniff`: 2737 passed, 28 skipped. `tree-hugger-cli`: 2732 passed, 31 skipped.
- After the fix on Linux: sniff targeted run (37 tests: `git_path`, `non_ascii_and_spaced`,
  `observe::`, `working_state`) passed and `just lint` is clean. The change touched only a
  `cfg(not(unix))` function and one test, so the earlier full Linux `just test` still covers the Unix
  path. `os_failing` is not set.

Phase 1 complete: both plan tasks are checked off, gates are green, and no test is slow.
