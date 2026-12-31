---
spec: "2026-12-30-git-merge-tree/spec.md"
created: "2026-12-30T16:45:31-08:00"
written-by: "claude/opus"
---

# Summary: predict merge conflicts with `git merge-tree`

## What was built

- **`sniff repo git-status`** now warns when merging the current worktree with
  its base branch would conflict, or says that it could not tell. In JSON, a
  worktree fact that was not checked is `null` instead of `0` or `false`.
- **`wt list`** shows the same columns, but compares branches afresh on every
  run. It no longer saves comparisons to disk or writes merge objects into the
  repository.
- **`predict_conflicts()`** in Darkmatter documents returns the same kind of
  path list. Git now does the merge, in a temporary repository where the
  project's hooks, merge drivers and filters cannot run.

All three use one comparison engine in the `sniff` library. Each diverged pair
of branches gets one `git merge-tree` attempt. The older in-memory merge
(`gix`) remains for hosts where Git is missing or older than 2.38. For scale,
the spec measured 12 s for the old merge and 0.06 s for Git on one
long-diverged branch.

**Packages changed:** `sniff`, `sniff-detection-cli`, `worktree` and
`git-wt-cli`. `darkmatter` changed in tests and docs only; its new behavior
comes from `sniff`. `biscuit-terminal` got a small macOS speedup.

**Not committed yet:** the repair made after review 1 is still in the working
tree, on top of `e58b2157e`.

## Departures from the spec

Unless noted, each is recorded under `decisions-for-review` in the
implementation log, and review 1 accepted it.

| What the spec says | What was built | Why |
| --- | --- | --- |
| Only a clean merge may return an empty path list | Without a recent Git, one rare merge returns an empty list although Git reports a conflict: one branch divides a directory in two and the other adds a file to it | The in-memory merge does not detect renamed directories. Refusing these merges would also refuse common ones |
| Resolve relative object-store paths beside the store that lists them | A relative path in a *second-level* `objects/info/alternates` file makes the comparison fail, asking for an absolute path | `gix` looks in the wrong directory and would report commits as missing |
| Stand-in Git programs cover the result table | Git's answers are scripted inside the test process. Real processes cover start failures, timeouts and a killed Git (log, Phase 3) | Exact bytes are easier to control |
| Functional tests run on all four systems | The implementation ran on all four. The repair ran on Linux, macOS and WSL2 but only compiled on Windows (review 1, "Repair") | The Windows host had just under the required 50 GiB free |

SHA-256 repositories and the `reftable` ref format are refused with an error.
The spec allows that, but they are not supported.

One addition was outside the spec: test builds now optimize four diagram and
font packages, to speed up slow `git-wt-cli` graph tests.

## The review/fix cycle

| Review | Reviewer | Findings | Repair |
| --- | --- | --- | --- |
| 1 | codex/gpt-6.1-sol | 1 high: from the main checkout, `sniff repo git-status --worktree feature` said "you are in the main worktree" and gave the *feature* checkout's path | Fixed. The repair looked for the same mistake elsewhere and also corrected branch and tracking counts, the behind state, remotes, configuration, detached checkouts and vanished worktrees |
| 2 | codex/gpt-6.1-sol | None | Not needed. It checked all 22 cases listed by the repair |

It took two reviews to reach production ready. The author did not have to rule
on anything. The merge prediction itself drew no findings.

## Lessons learned

### 1. A known defect was written down instead of fixed

**What happened.** The Phase 4 agent saw the wrong "main worktree" label and
logged it as "seen and left alone", because it was there before the feature. It
was the only review finding. It cost a review, a repair of 1 h 6 min and a
second review.

**What worked.** The reviewer treated the defect's age as irrelevant, and the
repair fixed it.

**Prevention.** `CLAUDE.md` Rule 5 already says to fix a defect you find.
`prompts/_implement/implement-plan.md` does not repeat it, and asks only for a
report of "every skipped or pre-existing failure". Add there: a defect found in
a command or function this phase changes is fixed in the phase. If it cannot be
fixed, it goes in `decisions-for-review` with the reason, not only in the log's
narrative.

### 2. The report mixed facts about two checkouts, and the tests missed it

**What happened.** With `--worktree`, the `sniff` library replaced the path,
branch, history and file changes with those of the selected worktree. Counts,
remotes and configuration still came from the checkout where the command was
run. The visible label was one symptom of that. The CLI tests selected another
worktree in text output only from a linked worktree, never from the main
checkout. They checked that the launch worktree's warning was absent, but not
that the sentence was true.

**What worked.** The repair listed every field of the report and decided whether
it describes the selected or the launch checkout. It tested them with fixtures
whose branches have different counts, so a borrowed value shows. The rule is
now in the Rust docs of `GitInfo` (`sniff`) and in the status guide.

**Prevention.**

- **Plans** (`prompts/plan.md`): when an option changes what a report is about,
  require a table of every output field and its source, and tests that cross
  each launch place with each selection. This plan listed both, but did not say
  to combine them.
- **Tests** (`rust-testing` skill, `test-design.md`): give each candidate source
  a different value, and assert the whole sentence, not only missing words.

### 3. The plan trusted library behavior that did not hold

**What happened.** The plan relied on `gix` to report a missing commit as an
error. In fact `gix` skips it, so related branches could look unrelated and be
shown as a conflict. `gix` also resolves nested object-store paths differently
from Git.

**What worked.** The Phase 2 agent compared answers with real Git on damaged and
unusual repositories. It added a check for missing commits and refused the
object-store case.

**Prevention.** In `prompts/plan.md`, require a claim about a dependency's
*failure* behavior to cite a run that showed it, or to become a test in the
first phase that uses it. The `sniff` skill (`architecture.md`) already records
both `gix` facts.

### 4. Tests depended on the host's Git settings and disk space

**What happened.** Three new `sniff` tests failed on macOS and WSL2 because the
fixture took its first branch name from the host's `init.defaultBranch`. An
earlier Windows failure came from the host's line-ending setting. Full disks
stopped runs in most phases and are why the repair has no Windows test run.

**What worked.** The fixtures now set both values themselves. Old build output
was deleted, or the free-space limit lowered for a run.

**Prevention.** The `os` skill covers the line-ending setting but not
`init.defaultBranch`. Add to `rust-testing`'s `fixtures.md` that a Git fixture
names its first branch and sets `core.autocrlf`. For disk space, have the
implementation prompt check free space on the build hosts before the first
cross-system run.

## Follow-up work

1. **Run the repair's tests on Windows.** Free space on the native Windows host,
   then run `just cross-check` for `sniff` and `sniff-detection-cli`. Both
   compiled there; no test ran. The nightly CI would also cover this after merge.
2. **Document the divided-directory case for Darkmatter authors.** Sniff's
   library architecture page describes it. The `predict_conflicts` section of
   `darkmatter/docs/topics/darkmatter-expressions.md` does not say that an old
   or missing Git can return `[]` for such a merge.
3. **Slow tests, unrelated to this feature's behavior.** The Phase 3 full run on
   Linux had 73 `darkmatter` area tests over 5 s, 72 of them in `darkmatter-lsp`,
   because each test process prepares Claudine's whole schema bundle. Sharing or
   caching that bundle is the likely fix; two smaller attempts did not help
   enough. Two `git-wt-cli` graph layout tests
   (`gathered_graph_lays_out_sparse_lanes_at_56` and `_at_120`) still take 5 to
   7 s on Windows.
4. **Optional: better error locations.** `sniff repo git-status` does not give
   the line of a malformed `shallow` file. On Linux and macOS it also gives no
   line for an `objects/info/alternates` entry that names a file. Both fail with
   a clear error, and checking earlier would add file reads to every Sniff
   command.
5. **Optional: SHA-256 and `reftable` support.** Schedule it when such a
   repository needs to be compared. It needs readers that `sniff`'s current
   `gix` setup does not provide.
