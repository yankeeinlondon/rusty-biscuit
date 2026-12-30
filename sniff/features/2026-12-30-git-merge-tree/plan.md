---
total-phases: 5
created: 2026-12-30
status: planned
phase: 6
agent: codex/gpt-6.3-astra
yolo: true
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

# Shared committed-branch comparisons

## Summary and Definition of Done

Sniff will compare captured branch tips and predict conflicts for status reports, Darkmatter expressions
and `wt list`. Ordinary counts stay in Rust. Divergent pairs get one Git merge attempt with temporary
object storage. Restricted callers use committed attributes in a private repository. Only `wt` opts into
live drivers. Missing and old Git retain the in-memory merge with a stricter work bound for listings.

Completion requires all of the following.

- Counts describe the captured graph, even under history edits. Trivial comparisons launch no merge.
  Failed predictions preserve valid counts. Explicit requests return sorted paths, a proven clean empty
  list, or a structured error.
- Sniff reports all six nullable fields and the correct current-checkout text across the selector and
  refresh matrix. Darkmatter keeps its public expression contract.
- One listing shares simultaneous and repeated work, including failures, without touching old comparison
  files. Work counts and existing applicable performance bounds pass.
- Adversarial fixtures prove command isolation, no lazy fetch, source preservation and cleanup.
  Functional evidence covers Linux, macOS, native Windows and WSL2. Documentation, migration notes and
  the implementation log match the tested behavior.

Execute waves in numeric order. Tasks in the same wave can run concurrently in non-interactive sessions.
Join each wave before starting the next. Paths below are repository-relative, with Sniff Git module
filenames relative to `sniff/lib/src/filesystem/git/`.

## Phase 1 — Define the comparison boundary

### Necessary Rules

1. **Public interface.** Add `comparison/mod.rs` and re-export through `git/mod.rs`. Move
   `Comparison { ahead: usize, behind: usize, is_clean: Option<bool> }`,
   `MergeState::{Clean, Conflicts, Unknown}`, derives and `merge_state()` from
   `worktree/lib/src/listing.rs` intact and re-export there. Add
   `MergeDirection::{IntoBranch, IntoTarget}`, `MergePolicy::{CommittedOnly, LiveDrivers}`,
   `Prediction::{Disabled, Requested}` and opaque thread-safe `ComparisonContext`. Expose
   `ComparisonContext::capture(repo: &GitRepo, policy: MergePolicy) -> Result<Self>` and
   `compare(&self, branch: &str, target: &str, direction: MergeDirection, prediction: Prediction) -> Result<Comparison>`
   using full hex IDs. Use an internal constructor from the existing gix handle for Sniff. Worktree
   already passes hex strings from `RefTips`. Its renderer consumes the existing enum. Disabled returns
   `is_clean: None` even for containment, so status reads the field directly, never the convenience
   method's ahead-zero override.
2. **Direction and identity.** Count branch-only commits as ahead and target-only as behind. Sniff uses
   linked tip as branch and destination, base as target. Worktree uses listed branch into chosen target
   and fork parent, local default into remote tracking default for the caption. Darkmatter merges the
   exact named local branch into current. These orders follow the spec's caller table and
   `get_worktrees_from_snapshot`. Correct the reversed `types.rs::WorktreeInfo` comment. Keep
   `discovery.rs::resolve_base_branch` on main checkout HEAD then main/master. Resolve the captured name
   through `RefSnapshot::local_branch_tip` for both base and linked tips. An observed missing name stays
   missing. Only a snapshot without local coverage uses direct lookup. Include locals in an existing
   worktree request's ref walk and retain detached proxy IDs. Never reread a tip after capture.
3. **Format boundary.** Use `open.rs` trusted handles and gix 0.90's ref iterator, including packed refs.
   Support SHA-1 files repositories. Reject SHA-256 and reftable explicitly at comparison capture, before
   equality, including builds with unified Cargo features. The manifest requests only sha1 and the
   current files reader cannot certify a reftable snapshot. The spec accepts explicit unavailability.
   Read format extensions from common config before trusting an empty ref view. Fail discovery errors
   through existing Git errors. Add no dependency. `tempfile` and `which` are production dependencies.
4. **Snapshot.** Capture common directory, selected git directory, worktree root, object stores,
   effective worktree config including includes, format, sorted direct replacement pairs, shallow and
   graft bytes with presence, and promisor state before counts. Respect `core.useReplaceRefs=false`.
   Reject inherited `GIT_REPLACE_REF_BASE`, `GIT_NO_REPLACE_OBJECTS`, `GIT_SHALLOW_FILE`,
   `GIT_GRAFT_FILE` and source object directory overrides as unsupported inputs. Reject malformed active
   mappings, cycles and missing targets. Preserve chains and non-commit replacements. Use immutable
   values per comparison, no retry. This follows “Capture the history once” and the existing
   `status_report.rs::effective_replacements` comparison, whose object-store view alone cannot establish
   that every ref was readable.
5. **One graph.** Validate commit types, then shortcut identical IDs. Ordinary counts use
   `remote_refresh.rs::ahead_behind` and its two hidden-tip walks. Paths-only use `merge_bases_many`
   directly. gix 0.90's `repository/revision.rs` distinguishes successful empty bases from traversal
   errors. Remove `participating_changes`'s error-swallowing default. Active replacements, grafts and
   shallow boundaries use Git throughout, including paths-only requests. Use
   `rev-list --left-right --count target...branch --` (behind first), `merge-base --all ours theirs`, and
   replacement-aware tree and blob reads. Use the same execution context for the entire pair. No gix
   fallback on an altered graph. Propagate count errors, map them to unavailable in worktree. Keep
   unrelated tracking and branch inventory walks unchanged per scope.
6. **Order and failures.** Return counts alone for disabled prediction. A zero ahead or behind count or a
   base equal to a tip proves clean. Skip attributes, configuration rejection and both engines. On
   divergence reuse every base for participation. Successful empty bases in complete history (Git exit 1
   with empty stdout on valid commits) prove unrelated, hence conflicts for listings and an error for
   paths. Empty bases with shallow boundaries, failed walks and corrupt objects give no such proof. After
   counts, every inconclusive prediction returns `is_clean: None`. Paths propagate the concrete error.
   The spec's result table rules out inferring conflicts from exit 128.
7. **Execution.** Extend `programs/git_program.rs::command` with a comparison-specific absolute resolver
   sharing the Windows launcher mapping. Trust the caller's first executable on absolute PATH entries
   outside the checkout and Git metadata after canonicalization. Skip relative entries and implicit
   current-directory lookup. Accept native git.exe on Windows. A denied or untrusted candidate is an
   error. Keep the resolved program fixed. Use a sanitized working directory outside any checkout for the
   version command. Use `process.rs::run_command_in_tree` with a dedicated 30-second per-command timeout
   matching REMOTE_REFRESH, null stdin, byte drains and tree cleanup. Add a successful-spawn callback
   before attachment alongside PROC_SPAWNS, preserving existing wrappers. Expose
   `ComparisonContext::with_spawn_observer(self, observer: fn(&[&str])) -> Self` for worktree's
   `git::calls::started` and test `recorder::record`. Count once even on later failure.
   `ProcessError::Spawn` also covers attachment failures, so classify absence at executable resolution
   only. No parent environment edits.
8. **Git isolation.** Follow “Keep prediction local” using one TempDir per active pair. Build a
   template-free private Git layout directly with private refs, HEAD, index location, empty hooks
   directory, work tree and objects. Install only validated data settings and history, with direct refs
   under refs/replace. For explicit paths use private HEAD and MERGE_HEAD files containing the captured
   IDs. For comparisons use destination and incoming IDs directly. Clear restricted environment, restore
   only trusted installation paths, Windows SystemRoot and MSYSTEM, private HOME, XDG, temp and Git
   paths. Disable system/global config, hooks, tracing, external attributes and prompts. Use
   GIT_ATTR_NOSYSTEM=1 and an empty private core.attributesFile. Never inherit source common dir, index,
   info/attributes, promisor settings, URLs or executable config. No checkout, GIT_ATTR_SOURCE or
   filters. The spec documents crashes on Git 2.41–2.42.
9. **Object storage.** Both policies set absolute temporary GIT_OBJECT_DIRECTORY and
   GIT_ALTERNATE_OBJECT_DIRECTORIES from native absolute source stores. Resolve nested info/alternates
   relative to each owner, deduplicate and break cycles. Use Git C-style double quoting of individual
   elements, escaping quotes and backslashes, with colon on Unix and semicolon on Windows. Keep drive
   colons intact. Preserve Unix bytes. Reject malformed paths. The spec permits source loose-object and
   pack mtime refresh only. Reap and drain before dropping temporary storage, including early returns,
   unwind and timeout.
10. **Live policy.** Worktree alone uses the selected live repository, cwd, config and driver
    environment. Pin repository paths and IDs, strip inherited repository redirects, disable optional
    locks, prompts and lazy fetch. Preserve live attribute and driver semantics, including their
    independent side effects. Use captured private copies of graft and shallow inputs for active history
    commands. For active replacements use a temporary Git administrative directory overlay with the
    captured direct refs and HEAD, live worktree and read-only index input, captured effective live
    config, source info/attributes and temporary objects. Run Git in the live checkout. Keep the overlay
    private to that pair. Never install refs in the source. Guard every live command including
    first-parent and fallback target ancestry. A failed guard yields unavailable. Explicit remote refresh
    stays separate. These constraints follow the live exception in the spec.
11. **Partial clones.** Set GIT_TERMINAL_PROMPT=0 and GIT_NO_LAZY_FETCH=1 on every child, disable askpass
    and credential interaction. Only live promisor contexts probe the resolved Git version, once per
    listing via a shared lazy cell keyed by absolute executable. Initialize inside the first guarded
    query after observer installation. Recognize extensions.partialClone, remote promisor flags,
    partialCloneFilter and promisor packs. Allow stable releases starting at 2.46.0 plus patched lines
    2.39.4, 2.40.2, 2.41.1, 2.42.2, 2.43.4, 2.44.1 and 2.45.1 within their respective minors. Parse
    numeric release triples with Git for Windows and Apple vendor suffixes. Reject prereleases, unknown
    versions and older builds before any live object query. Tagged upstream `fetch_objects` checks the
    switch in [2.39.4](https://github.com/git/git/blob/v2.39.4/promisor-remote.c) and
    [2.45.1](https://github.com/git/git/blob/v2.45.1/promisor-remote.c), absent in
    [2.39.3](https://github.com/git/git/blob/v2.39.3/promisor-remote.c) and
    [2.45.0](https://github.com/git/git/blob/v2.45.0/promisor-remote.c). The intervening patch pairs have
    the same boundary. Do not gate ordinary Git on version.
12. **Participation and config.** For restricted prediction retain
    `merge_conflicts.rs::{committed_attribute_stack,collect_tree_changes,SideChanges::renames_can_meet,reject_unsafe_configuration}`.
    Union both sides' changes against every base without similarity scoring. For altered graphs use
    private `ls-tree -rz --full-tree`, `cat-file blob`,
    `diff-tree -r --raw -z --no-renames --no-ext-diff --no-textconv` and
    `check-attr -z merge filter -- <paths>` in bounded argument batches over the same committed
    attributes. Check effective driver names including text, binary and union, selected filters'
    process/clean/smudge and renormalization on participating paths. Preserve
    UnsupportedMergeConfiguration with setting and path. Keep unrelated definitions inert. Validate and
    emit only built-in merge.default, merge.renames and merge.renameLimit over diff.renames and
    diff.renameLimit, merge.directoryRenames and core.ignoreCase. Preserve absent Git defaults. Reject
    non-default merge strategy options outside the supported set and gitlinks needing local ancestry
    (both changed to distinct non-base gitlinks). The current builtin-name exemption misses configured
    union drivers.
13. **Engine contract.** Run `merge-tree --write-tree --name-only --no-messages -z` with two operands
    once. Require exact-format hex tree ID and nonempty path records all terminated by NUL. Exit 0 needs
    no paths. Exit 1 requires a valid tree and means conflicts, with zero names an explicit path error.
    Never parse diagnostics. Missing Git and usage 129 alone permit ordinary-graph fallback. All other
    failures yield unknown or a path error. Keep the memory-only plumbing merge and committed attribute
    stack. Bound listings by skipping fallback merges with interacting renames or multiple bases.
    Explicit paths run the full fallback. Never execute configured programs in fallback, including under
    LiveDrivers. For live fallback reject active filters, drivers, renormalization, nonempty
    info/global/system attributes, an unreadable index, and staged or working-tree attribute differences
    from the destination. Compare the union of attribute paths in the destination, index and
    participating path ancestors by raw blob bytes without running filters. Keep existing lossy_path,
    portable sort and dedup for both engines. Use Git labels directly, never rewrite suffixes. This
    implements the spec's two result columns and the directional tests.
14. **Status policy.** Replace `GitStatusOptions::include_worktree_conflicts` with
    `worktree_prediction: WorktreePrediction` (Disabled default, Current, AllDetailed). Leave serialized
    `GitRequest` and builder defaults intact. Generic requests map skip to Disabled and otherwise
    AllDetailed. Focused JSON always uses AllDetailed since full details already distinguish current from
    deep. Noncompact text uses Current, compact text Disabled. Current includes a physical selection
    guard. Reuse one metadata selector before scheduling and in `status_report::select_worktree`, exact
    branch before directory basename, lexicographic branch tie-break. Suppress Current on mismatches.
    Top-level selection still runs last. This replaces the nondeterministic HashMap find and preserves
    the spec's JSON independence.
15. **Availability.** In `types.rs::WorktreeInfo` use `Option<usize>` for ahead, behind, changed_files
    and `Option<bool>` for merged, dirty, has_conflicts. Serialize all keys. Map successful counts
    together with merged = ahead == 0, checked status together and prediction via negated is_clean.
    Preserve identity and stale-registration rules. Carry `current_prediction_requested: bool` in
    PreparedGitStatus for eligible resolved tips, outside GitInfo JSON. `render_git_section` currently
    fabricates zero counts without an entry. Render only available facts. Repository search found no
    standalone schema declaring has_conflicts. The serde type, fixtures and guide are the schema
    surfaces. Separate aggregate and worktrees_value stay unchanged.
16. **Listing lifetime.** In `worktree/lib/src/listing.rs` add `ListingComparisons` with a
    mutex-protected map to `Arc<OnceLock<Option<Comparison>>>`. Bind repository and policy for the
    listing. Key ordered branch/target IDs, direction and an equality-checked immutable snapshot
    including config, graph, stores, executable and policy. Capture anew at the existing
    post-fetch/fast-forward reread. Changed inputs force regather even with equal RefTips. Hold the map
    lock only for entry lookup. Share errors and unknowns. Run first-parent once per strictly behind
    caption gather, with no persistence. `list.rs::gather` currently compares ref maps alone. Preserve
    its concurrent status/history scheduling, accepted snapshot and pruning.
17. **Test and accounting seams.** Keep production process selection free of test environment switches.
    Use a private command factory injected into the context for scripted exits and deterministic spawn
    errors. Run the existing external API suite with child-scoped PATH. Record logical counts through
    worktree/lib/src/questions.rs::ask once inside each initialized pair and real Git starts through the
    spawn observer. The questions module explicitly distinguishes reads from processes. Retain
    git_from_output for remove/repair.rs and git_command_in_allow_no_match for graph/topology.rs.
18. **No spike.** The spec measures 12 s versus 60 ms for divergent merges and overlapping
    comparison/status costs of 75–129 and 117–138 ms. Remove persistence without another benchmark study.
    The tagged fetch guard resolves version support. The missing-blob fixture is a regression test.
    Record the spec's Git 2.37.0 usage exit 129 for two valid IDs as supplied evidence in
    `./implementation-log.md`. Do not add routine version probes, a compatibility release build matrix or
    CI jobs.

### Wave 1

- [x] **Move result types**
  - Establish the enums, context data and exports in rule 1. Preserve the worktree listing re-exports and
    move the merge-state unit cases with the types. Document policy, orientation and disabled semantics.
  - Define the snapshot struct fields and private repository constructor contract for Wave 2 here. Have
    this task own comparison/mod.rs declarations throughout Wave 1. Check both libraries compile and the
    worktree renderer still imports the same types.
- [x] **Bound Git execution**
  - Implement rules 7–9 in git_program.rs and process.rs with a comparison runner in
    `comparison/command.rs`. Keep module registration with the types task. Provide a crate-private
    injectable program and deadline for tests. Preserve the original helper for other callers.
  - Check a native stand-in for missing, denied, signal, verbose stdout/stderr, lingering descendants and
    timeout. Verify callback counts and cleanup. Keep collector propagation via
    `performance::current_collector` and `pooled_worker`.

## Phase 2 — Capture and isolate inputs

### Wave 2

- [x] **Capture repository inputs**
  - Implement `comparison/snapshot.rs` and context construction per rules 3–5 and 11. Use
    `GitRepo::with_gix` and a sync handle with thread-local views. Expose
    `same_inputs(&self, other: &Self) -> bool` for listing reuse. Capture invalid prediction-only
    settings as deferred errors so counts and shortcuts remain available.
  - Check packed and chained replacements, disabled and cyclic replacements, linked per-worktree config,
    alternate owners, missing refs, format rejection and every version floor plus its predecessor.
- [x] **Build private repository**
  - In `comparison/private.rs` implement rules 8–10 from snapshot values. Materialize only regular
    destination .gitattributes blobs at original nested paths. Use the captured tree index for ordinary
    objects and Git object reads for altered graphs. Read no live checkout files for restricted
    prediction.
  - Reject absolute paths, dot components, Windows prefixes, streams, reserved names, metadata aliases,
    symlink traversal and case/normalization collisions. Create directories and files exclusively,
    reusing only identically spelled owned directories. Fail on missing blobs and unrepresentable names.
    Test nested overrides, unsafe paths, quoted alternates and Windows drives.
- [x] **Factor fallback merge**
  - Split preparation and execution in merge_conflicts.rs. Pass known bases into participation and reuse
    its rename result. Preserve `with_object_memory`, labels, index stages and the existing private entry
    point until the shared path route lands. Inspect unresolved conflicts before returning an empty path
    list.
  - Add tests for config scope, built-in overrides, both rename bounds, multiple bases and
    unrepresentable settings. Keep the existing overlap tests green.

### Wave 3

- [x] **Implement graph queries**
  - In `comparison/history.rs` make ahead_behind crate-visible within Git, implement rule 5 and
    distinguish no base from read errors. Parse exactly two unsigned counts and full-width base IDs. Add
    guarded `ComparisonContext::first_parent_rows(&self, from: &str, to: &str) -> Result<Vec<usize>>`
    returning parent counts from validated `rev-list --first-parent --parents from..to --` lines.
    Worktree retains the LineSteps fold.
  - Compare with Git on linked, packed, chained, tree/blob replacement, graft and shallow fixtures
    including a parent reachable from the opposite side. Prove no ordinary count subprocess and no
    history substitution on failure.
- [x] **Validate merge inputs**
  - Implement rule 12 in `comparison/attributes.rs` against the shared capture and private repository.
    Keep the driver check independent of the child config allowlist. Preserve Git's unconfigured
    attribute semantics. Check nested attributes against staged, unstaged, source info and global
    overrides.
  - Prove clean built-in results cannot bypass an applicable driver. Use markers for hooks, filters, a
    driver named union and unrelated config. Test gitlink add, unilateral change and divergent updates.

## Phase 3 — Deliver the shared predictor

### Wave 4

- [x] **Route comparison requests**
  - Wire `ComparisonContext::compare` and internal paths-only prediction in comparison/mod.rs. Implement
    rules 5–6 and 13, including bounded fallback after exit 129. Add `git.merge_tree_attempts` and
    `git.gix_merges` at the invocation sites in `sniff/lib/src/performance/counters.rs`. Keep generic
    process counters.
  - Route `merge_conflicts_between` through paths-only prediction for api.rs, index_reads_tests.rs and
    remote_refresh.rs tests. Keep
    `merge_conflicts_with_branch_at(path: &Path, incoming_branch: &str) -> Result<Vec<PathBuf>>`,
    attached local HEAD checks, one optional prefix and exact ref validation. Leave merge_conflicts_at
    untouched.
  - Check divergent clean, conflict and missing-path outcomes and prove no counts for paths-only, no
    speculative merge, and no merge on equal, contained, fast-forward or disabled requests.

### Wave 5

- [x] **Exercise both engines**
  - Parameterize `sniff/lib/tests/l1/merge_conflict_prediction.rs` over real Git and forced missing Git.
    Use std::process::Command on the test binary with --exact and an engine marker to run each test body
    once per engine. Give the fallback child an empty absolute PATH directory and supply a separate
    absolute Git oracle path to canonical_git_conflict_paths. Keep parent environment unchanged. Exercise
    usage 129 through the injected runner too. Keep every existing oracle, structural, rename,
    criss-cross, read-only and precondition case. Assert Git pathless conflicts as errors separately from
    gix index paths.
  - Cover reversed directions, whitespace, real ID suffixes, moved refs after capture, corrupt commits
    and the edit/delete plus many additions fixture. Assert one Git attempt and zero gix merges there,
    zero listing merges on expensive fallback and full paths on explicit fallback.
- [x] **Prove process isolation**
  - Add `comparison/tests.rs` runner cases for every result row, malformed hex and width, missing final
    NUL, empty records, success with paths, non-commit exit 1, 128, permission, signal, timeout and
    cleanup on cancellation. Use byte fixtures and assert public comparison/path results.
  - Snapshot source refs, index, checkout and object filenames and bytes before and after clean, conflict
    and failed runs in main and linked checkouts. Preseed loose and packed results, ignoring mtimes. Use
    a local filtered clone with missing required content and a recording upload-pack wrapper. Require
    zero fetch attempts in restricted and live modes, including guarded-out versions. Separate driver
    marker effects from Git writes.
- [x] **Verify expression contract**
  - Extend `darkmatter/lib/tests/l1/predict_conflicts.rs` through the evaluator for pathless conflict,
    missing objects, configured union and rename-heavy fallback. Preserve `predict_conflicts_fn` in
    `darkmatter/lib/src/markdown/compose/expression/functions/git.rs`, alias, volatility, launch anchor,
    null, blank-name validation, Git error branch, repository and detail. Keep catalog tests unchanged.

## Phase 4 — Integrate both listings

### Wave 6

- [x] **Prepare status facts**
  - Implement rules 2, 14 and 15 across request.rs, filesystem/mod.rs::FilesystemGitMode::Status,
    status_report.rs, types.rs, discovery.rs and remote_refresh.rs. Thread focused policy and selector
    through `GitRepo::detect_with_ref_snapshot` into `get_worktrees_from_snapshot`. Use a single
    local-tip lookup per observed name. Remove the extra is_ancestor walk and migrate its
    unrelated/corrupt tests to comparison results.
  - Build eligible metadata once, omitting stale paths before matching. Overlap worktree gathering with
    the top-level status block in detect_with_ref_snapshot using a scoped worker with a sync repository
    clone and collector. Within each detailed Rayon row overlap requested comparison with
    get_repo_status_counts on separate thread-local handles. Join before selection, preserve error
    precedence and avoid extra opens or status scans. Keep generic request and GitRepo::worktrees
    behavior. Export WorktreePrediction alongside GitStatusOptions in git/mod.rs and filesystem/mod.rs.
    Update Sniff CLI struct literals and direct renderer count accesses to compile with Option in this
    wave. Wave 7 adds the new lines and flag mapping.
  - In finish_status capture physical eligibility before select mutates git.repo_root and current_branch.
    A requested current row with successful counts and no prediction answer is unknown. Missing counts
    suppress the line. Preserve history-only branch selection, package scope, refreshed details and
    best-effort selected checkout reads.
  - Update status_report_tests.rs, remote_refresh.rs tests, request defaults and serde round trips.
    Verify six explicit nulls for identity-only, independent status on unresolved tips, real zeros/false,
    disabled, mixed success and unknown. Assert collector counters for suppressed and active rows and use
    a barrier to prove overlap.
- [x] **Replace listing cache**
  - Implement rule 16 in listing.rs, worktree.rs and list.rs. Replace load_comparison_cache with
    `WorktreeList::comparisons_for_run(&self) -> ListingComparisons`. Capture via GitRepo::discover on
    self.repo. Pass &ListingComparisons through fill_worktree_statuses, gather_local, gather_ref_facts,
    compare_tree, gather and regather. Refresh the context at reread, retaining entries for equal inputs
    and clearing them for changed inputs. Capture failure makes comparisons unavailable. Drop the final
    cache argument to commit.
  - Remove compare_cached, cache_key, line_steps_cached, compare_live, merges_cleanly and duplicate
    ahead_behind. Use one context call per OnceLock initializer. Record the logical rev-list count
    through questions::ask there, wire the successful-spawn observer to calls and recorder, and preserve
    TaskHandle and joined. Keep choose_default_target and caption reuse. Route its no-caption ancestry
    fallback through guarded
    `ComparisonContext::is_ancestor(&self, ancestor: &str, descendant: &str) -> Result<bool>` using
    merge-base --is-ancestor and existing failure-as-false behavior. Fold first_parent_rows into
    LineSteps (rows, rows with more than one parent).
  - Remove cache_file and comparison directory creation in parse_worktree_state_in. Delete
    CACHE_FORMAT_VERSION, CacheKey, CacheValue, Cache, CacheFile, CacheRecord and cache_path from
    cache.rs. Keep LineSteps, main_worktree_path, repo_cache_file, locks and atomic writes. Replace
    comparison-path references in fork_origin.rs, pull_requests.rs, remote_head.rs and remove/handoff.rs
    tests with repo_cache_file(root, "json"). Preserve unrelated store creation and pruning.
  - Rewrite listing.rs, worktree.rs, cache.rs and list/tests/pipeline.rs tests. Assert duplicate
    concurrent caption/parent/target requests compute once, independent pairs overlap, failed and unknown
    results are shared, changed tips or inputs rerun, unchanged pairs survive regather, and another
    listing recomputes. Seed a contradictory old cache, assert live answers and unchanged bytes, and
    check absence stays absent. Test the real configured driver with a marker. Preserve the CLI's
    existing question mark and all count columns.

### Wave 7

- [x] **Render status results**
  - In sniff/cli/src/commands/repo.rs::handle_repo_git_status map flags by rule 14. Pass prepared
    eligibility through output/mod.rs::render_repo_git_status to
    output/filesystem/mod.rs::render_git_section. Use false for generic render_text and fixture callers.
    Update all WorktreeInfo literals there and in src/bin/render_git_status_fixture.rs. Keep
    output/repo_json.rs::git_status_value as the single GitInfo projection.
  - Keep the current branch bullet without its count clause for unavailable counts. Omit physical
    comparison details under a sibling heading. Use Prose::escape_text on the real base in counts and the
    existing nested Prose list. Add exactly `merging with BASE would conflict` for true and
    `could not tell whether merging with BASE would conflict` for eligible unknown. Clean, unresolved and
    suppressed rows add nothing. No new flag or Git reads. Main content goes to stdout, diagnostics to
    stderr.
  - Replace `git_status_predicts_worktree_conflicts_only_for_json` in sniff/cli/tests/l1/cli.rs. Cover
    main and linked launches, compact JSON, refreshed JSON, text, plain, refreshed text, compact text,
    self and sibling by both selectors, branch and package filters, markup-sensitive non-main base,
    absent tips and all outcomes. Parse stdout as one JSON value. Check aggregate and repo worktrees
    projections unchanged. Build the test-fixtures binary and check its output.
- [x] **Protect performance limits**
  - In
    worktree/cli/tests/{cache_cold_path,cache_warm_path,perf_pr_request,perf_command_sla,perf_graph_stages}.rs
    and perf_support/mod.rs remove comparison-cache setup, warm-faster assertions and comparison-file
    assumptions. Retain cold-start 300 ms, repeated 120 ms, network, PR, graph and full-command bounds
    and sampling. Keep untracked cache warmup and unrelated store isolation.
  - Count actual starts under timing scopes versus logical questions. Assert zero ordinary count
    children, zero contained merges, one eligible divergent attempt per distinct pair on each run, and
    correct first-parent work. Run `cd worktree && just test-perf` serially after both Wave 7 tasks
    finish their builds. Diagnose failures through stage spans and fix regressions without relaxing
    limits.

## Phase 5 — Validate and document

### Wave 8

- [x] **Audit input handling**
  - Exercise metadata readers in-process via ComparisonContext::capture, compare and the public branch
    path result. Use a real Git fixture control per loader with one edit per case. Invalid inputs default
    to a located Git error identifying file and line, key or ref, no dependent command and no published
    prediction. Prediction-only errors preserve counts with unknown. Check CLI wiring with one control
    and one malformed input per loader, asserting locations for propagated errors and null for suppressed
    prediction failures.
  - Use gix's config parser and Git precedence. Test include and worktree override, duplicate scalar last
    value, quoted and continued values, invalid syntax and trailing junk. Exercise each shared boolean,
    nonnegative integer, enum, driver-name and object-ID validator once for missing, empty, malformed and
    valid values. Missing uses Git defaults, explicit zero limits survive, valueless booleans mean true
    and empty booleans false. Git config is textual, so literal null is text. Accept Git booleans and
    copy detection spellings, directoryRenames true/false/conflict, and nonnegative limits through
    i32::MAX with Git unit suffixes. Normalize copies to rename detection for the merge. Reject overflow
    and unknown modes. Driver and filter command presence blocks applicable paths even for empty values.
    Give each consuming key one positive and one invalid or blocking wiring case.
  - For shallow, graft, replacement and alternate inputs test absence and empty files,
    malformed/truncated records, mixed and wholly invalid lists, trailing junk, duplicate IDs, CRLF and
    final lines without newline. Absence and empty files supply no entries. Preserve presence in the
    snapshot. Accept duplicate identical boundaries and stores once, comments and parentless grafts per
    Git syntax. Reject duplicate graft definitions, wrong-width IDs, bad parents, malformed quotes and
    broken chains. Use effective loose-over-packed ref precedence. Prove no partial result from a bad
    element.
  - Search changed readers for serde(default), Option masking distinctions, filter_map with as_str,
    unwrap_or_default and .ok() swallowing errors. Record row and column coverage for every finding. Keep
    binary merge output validation in the runner suite.
- [x] **Publish behavior changes**
  - Update sniff/docs/{sniff-library-architecture,cli/repo_git-status,dependencies}.md,
    sniff/lib/README.md, sniff/cli/README.md, manifest comments and Rust docs on api, requests, status,
    WorktreeInfo and merge helpers. Show explicit `has_conflicts == false`, independent null groups,
    direction, a report matrix and a Mermaid decision flow.
  - Update worktree/README.md, worktree/docs/{cli/list,performance-testing}.md with live risks, unknown
    states, unchanged stores, ignored old files and migration from removed helpers to ComparisonContext.
    Update darkmatter/docs/topics/darkmatter-expressions.md around predict_conflicts, preserving catalog
    text. Explain Git trust, private storage, timestamp exception, partial clones and fallback bounds.
    Keep README changes at overview depth.
  - Correct .claude/skills/sniff/{SKILL,remote-and-repository,performance}.md and
    .claude/skills/worktree/{SKILL,list,testing,create-and-include}.md. Add the execution boundary in
    darkmatter/docs/use-skills/use-darkmatter/authoring.md and run `cd darkmatter && just publish-skills`.
    Sniff and worktree have no caller skill trees. Search live docs and code for stale no-subprocess,
    false-on-skip and persistent comparison promises. Leave historical specs intact.

### Wave 9

- [x] **Verify release evidence**
  - Run `just test` and `just lint` in sniff and worktree,
    `cd darkmatter && just test-slice 'test(predict_conflicts)'`,
    `cargo check -p sniff --no-default-features` and
    `cargo clippy -p sniff -p sniff-detection-cli --all-targets -- -D warnings`. Run
    `cd sniff && just test-l2 level2_git_status_headers_and_links_render_styled_in_tmux` for the
    test-fixtures renderer. Use the area test-slice recipes for focused repairs. Verify actual test
    counts.
  - Use local Linux and root `just cross-check PACKAGE --os OS` for sniff, sniff-detection-cli, worktree,
    git-wt-cli and darkmatter on macos, windows and wsl with plain nextest name filters for comparison,
    merge_conflict, git_status, worktree, listing, list:: and predict_conflicts in their owning packages.
    Rely on the packages’ declared remote and test-fixtures features. Pass no Cargo feature flags because
    scripts/cross-check.sh switches out of archive mode with those flags. Follow the OS skill's archive
    mode for WSL2 and configured BatchMode hosts. Verify nonzero matching suites, Windows quoting,
    process ownership, cleanup and real Git path tests. Record genuine infrastructure failures as missing
    evidence, never a pass.
  - Run git diff --check. In ./implementation-log.md record commands, platforms, versions, counts,
    performance results, upstream guard floors, the supplied 2.37.0 observation, unsupported formats and
    any departures. Include sample plain text and parsed JSON for final review. Leave the feature active.