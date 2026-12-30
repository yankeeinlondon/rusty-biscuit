---
kind: feature
created: 2026-12-30
status: draft-spec
area: sniff
owner: Ken Snyder <ken@ken.net>
reviewed: false
clarified: false
implemented: false
ready: false
review-iterations: 0
packages:
    - sniff
    - sniff-detection-cli
    - worktree
    - git-wt-cli
    - darkmatter
$schema:
    status: |-
        enum(
            draft-spec,
            finalized-spec,
            planned,
            implemented,
            review-findings,
            human-in-the-loop,
            completed,
            on-hold,
            abandoned
        )
    reviewed: boolean
    clarified: boolean
    implemented: boolean
    ready: boolean
    review-iterations: number(integer)
---

# Predict Merge Conflicts with `git merge-tree`

Move branch comparison and conflict prediction out of `worktree` and into
`sniff`, and have `worktree` call it. `sniff` answers "would this branch
conflict?" with Git's own merge, for itself, `wt`, and Darkmatter alike. The
current in-process `gix` merge remains only for hosts without a Git that can do
it.

## Today

Two packages answer the same question in different ways:

| | `sniff` | `worktree` |
| --- | --- | --- |
| Method | in-process `gix` merge | runs `git merge-tree --write-tree` |
| Used by | `has_conflicts` in `sniff repo git-status --json`; Darkmatter's `predict_conflicts()` | the comparison columns of `wt list` |
| Result | list of conflicting paths, or an error | clean, conflicts, or unknown |
| Custom merge driver | refuses with an error | Git runs it |
| Cached | no | yes, by commit pair |

The `gix` merge can be very slow. Before merging, it compares the content of
every deleted file with every added file to find renames. Measured on
2026-12-30 with Git 2.55.0, on a branch 58 commits ahead of and 304 behind
`main`, where `main` had added 7,488 files and deleted 50:

| Operation | Time |
| --- | --- |
| `gix` merge, rename detection on | 12 s |
| `gix` merge, rename detection skipped (current behavior when no rename can matter) | 0.12 s |
| `git merge-tree --write-tree` | 0.06 s |
| `git diff -M -l0`, a full rename search over the same changes | 0.75 s |

`sniff` already skips rename detection when no rename can affect the result.
That is all or nothing: a single file that one side deleted and the other edited
brings the full search back. Git searches only for the renames that matter, so
it does not have this case.

## Decisions

### D1. Git is the primary method

`sniff` predicts by running `git merge-tree --write-tree` once for each pair of
commits. It resolves branch names to commit IDs first and passes the IDs, so a
branch that moves during the call cannot change what is compared.

The two sides keep their current order: the current branch is "ours" and the
incoming branch is "theirs".

No merge is run when one side contains the other. That result is always clean.

### D2. `gix` is the fallback for a missing or old Git

`merge-tree --write-tree` arrived in Git **2.38.0**, so 2.38 itself qualifies.
`sniff` does not run `git --version` first, which would cost a second process
on every host. It learns from the attempt:

| What happened | Meaning | Result |
| --- | --- | --- |
| exit 0 | merge completes | clean |
| exit 1 with a tree ID on stdout | merge completes with conflicts | conflicts |
| Git could not be started because it is not installed | no Git | fall back to `gix` |
| exit 129 (Git's usage error) | Git older than 2.38 | fall back to `gix` |
| anything else, including exit 1 with empty stdout | Git could not answer | see below |

Exit 1 alone does not prove a conflict: Git 2.55 also returns it, with no
output, for an ID that is not a commit.

A failure in the last row does **not** fall back. It normally means a damaged
repository, where a second method would fail too or give an answer Git
disagrees with. The one exception is two branches with no common ancestor,
which Git reports with exit 128, the same code as a damaged repository. `sniff`
checks for a common ancestor to tell them apart.

The fallback keeps the existing `gix` code, including its rename shortcut. It
can still take seconds in the case described above; Q1 asks what listings should
do then.

### D3. `sniff` owns the comparison and `worktree` calls it

`sniff` gains an operation that compares two commits and returns:

- commits ahead and behind
- the merge outcome: clean, conflicts, or unknown

`worktree` deletes its own version: the `merge-tree` and ahead/behind calls in
`compare_live`, the exit-code handling in `merges_cleanly`, and its
`Comparison` and `MergeState` types, which `sniff`'s replace. It keeps what is
specific to `wt list`: choosing which branches to compare (default branch and
fork parent), running the comparisons in parallel, and drawing the table.
`wt list` output changes only where "Behavior changes" below says so.

Unrelated histories are `conflicts`, because `git merge` refuses them. This is
what `wt list` shows today.

`merge_conflicts_with_branch_at` keeps its signature, its preconditions, and its
result: sorted, deduplicated, repository-relative paths. It moves to the same
method, reading the paths from `--name-only --no-messages -z`. When Git cannot
answer, it stays an error and never becomes an empty list. Unrelated histories
also stay an error here, since there are no paths to return.

One detail needs translating. When a file on one side collides with a directory
on the other, Git moves the file aside and names it after the side it came
from. Given commit IDs, it produces `node~b558f6f6…`. Callers are promised
`node~HEAD` and `node~MERGE_HEAD`, so `sniff` maps the ID back to those labels.

### D4. A prediction never changes the repository

This promise exists today and is kept:

- **Objects.** `merge-tree --write-tree` writes the merged result into the
  repository. `sniff` sends those writes to a temporary directory
  (`GIT_OBJECT_DIRECTORY`), reads the real objects through
  `GIT_ALTERNATE_OBJECT_DIRECTORIES`, and deletes the directory afterward. A
  trial with this setup left the repository's object count unchanged. This
  also stops `wt list` from leaving stray objects behind, as it does now.
- **Network.** In a partial clone, Git downloads missing objects on demand.
  `sniff` sets `GIT_NO_LAZY_FETCH=1`, so a missing object gives "unknown"
  instead of a download. Git versions that predate the variable ignore it; the
  implementation must find out which those are and document the gap.

Git runs through `sniff::programs::git_program::command()`, so the Windows
installation handling applies, and through the bounded process helpers.

### D5. Custom merge drivers

A repository can name an external program to merge certain files (a *merge
driver*). `git merge-tree` runs that program. Two callers want opposite things:

- **`predict_conflicts()` must not run it.** Evaluating a Markdown document must
  not start programs chosen by repository configuration. `sniff` already has a
  check that finds a driver, filter, or `merge.renormalize` setting that applies
  to the merged files. It runs **before** Git is started and returns the same
  error as today.
- **`wt list` runs it today,** and gets the answer a real `git merge` would give.

The comparison API therefore takes this choice from its caller, with no default.
`wt list` keeps running drivers. `sniff repo git-status --json` refuses them, as
now, but reports "unknown" for that worktree instead of failing the whole
command.

The `gix` fallback can never run a driver, so there the result is "unknown".

### D6. The comparison cache is removed

`wt list` stores each comparison on disk by its pair of commit IDs. That cache
is deleted, and `sniff` does not gain one. Measured on this repository with six
worktrees, three runs each:

| `wt list` | Branch comparisons | Working-tree status, running at the same time |
| --- | --- | --- |
| empty cache | 75–129 ms | 117–138 ms |
| full cache | about 1 ms | 121–159 ms |

The comparisons finish in about the time `git status` needs anyway, so the cache
rarely changes how long the user waits. Without it there is no file format to
version and no way for a wrong answer to outlive the run that produced it.

- **Within one run, results are still shared in memory.** `wt list` can compare
  the same branches twice, once before and once after it fetches. A pair whose
  commits did not change is not compared again.
- **The caption's commit count goes with it.** When the default branch is behind
  `origin`, the cache also holds the number of commits on `origin`'s own line.
  That is one `git rev-list`, about 4 ms here, and is now run each time.
- **Only the comparison cache goes.** The stored pull requests, fork records,
  and remote-head records are separate files and stay, along with the shared
  helpers in `cache.rs` that write them.
- **Existing cache files are left alone.** They are small, and nothing reads
  them.

The cost falls on listings with many worktrees, which start more processes each
time, and on fallback hosts (see Q1).

### D7. JSON can say "not checked"

By default `sniff repo git-status --json` examines only the current worktree.
For the others it reports `0` and `false`, which read as real answers: a
worktree hundreds of commits behind shows `"behind": 0`. Every field that was
not examined becomes `null`:

| Field | `null` means |
| --- | --- |
| `has_conflicts` | not checked, or Git could not tell |
| `ahead`, `behind`, `merged` | not compared with the base branch |
| `dirty`, `changed_files` | working tree not examined |

`0` and `false` then always mean "checked". For example, a worktree that was not
examined:

```json
"feat/pager": {
  "branch": "feat/pager",
  "ahead": null,
  "behind": null,
  "merged": null,
  "has_conflicts": null,
  "dirty": null,
  "changed_files": null
}
```

In Rust these fields of `WorktreeInfo` become `Option`. There are no outside
users, so there is no compatibility period.

### D8. The text report mentions conflicts when there are any

`sniff repo git-status` runs the prediction for the current worktree and adds a
line to its Worktrees section only when there is something to say:

| Outcome | Line |
| --- | --- |
| conflicts | `merging with main would conflict` |
| unknown | `could not tell whether merging with main would conflict` |
| clean, or nothing to merge | none |

```txt
- Current Worktree:
  - you are in the feat-mqtt-explorer worktree located at ~/wt/rusty-biscuit/feat-mqtt-explorer
  - this worktree is on the feat/mqtt-explorer branch and is 58 ahead, 304 behind of main
  - merging with main would conflict
```

There is no flag. The prediction runs at the same time as the working-tree
status walk, and is skipped where the line could not appear: with `--compact`,
which omits the section, and in the main worktree. This replaces the current
rule that only `--json` predicts.

## Behavior changes

| Command | Before | After |
| --- | --- | --- |
| `sniff repo git-status --json` | can take 12 s or more | one Git process per detailed worktree |
| same, with a custom merge driver | the command fails | that worktree has `"has_conflicts": null` |
| same, worktrees not examined | `0` and `false` | `null` |
| `sniff repo git-status` (text) | never mentions conflicts | a line when merging would conflict, or Git could not tell |
| `wt list` with Git older than 2.38 | `?` | an answer from the fallback, except as decided in Q1 |
| `wt list` | leaves a few objects in the repository | leaves none |
| `wt list`, branches unchanged since the last run | reads saved comparisons | compares again |
| `predict_conflicts()` | in-process merge | Git, with the same results and errors |

## Out of scope

- Improving rename detection in `gix` itself.
- Moving `worktree`'s other Git calls (worktree management, refs, status,
  fast-forward) into `sniff`.
- Conflicts already present in the working tree (`merge_conflicts_at`).

## Acceptance criteria

1. The existing conflict tests in
   `sniff/lib/tests/l1/merge_conflict_prediction.rs` pass against **both**
   methods, including read-only, direction, rename, and criss-cross cases.
   Where the two methods legitimately differ, the test says so and why.
2. A repository where one side edits a file the other deleted, among many added
   files, is predicted without running the `gix` merge. The test counts work
   done, not elapsed time.
3. Stand-in `git` programs cover each row of the D2 table: missing, exit 129,
   exit 128, and exit 1 with empty output. Only the first two reach `gix`.
4. A real Git older than 2.38 is confirmed once by hand to exit 129 for these
   arguments, and the result is recorded in the implementation log.
5. A configured merge driver that writes a marker file never runs for
   `predict_conflicts()` or `sniff repo git-status`, and does run for `wt list`.
6. A prediction leaves refs, index, working tree, and object files unchanged,
   and leaves no temporary directory behind, including after a failure.
7. `worktree` contains no merge prediction or ahead/behind code of its own for
   the listing. One `wt list` run compares each pair of commits at most once,
   even when it fetches partway through, and reads and writes no comparison
   cache file. The tests and benchmarks of the cold and warm cache are removed
   or rewritten to match, and `just test-perf` still meets its limits.
8. JSON reports `null` for every field of a worktree that was not examined, and
   `0` or `false` only for one that was. The text report shows the D8 line for
   each outcome in its table, and runs no prediction with `--compact` or in the
   main worktree.
9. Everything passes on macOS, Linux, native Windows, and WSL2. The object
   directory setup is checked on Windows, where the variable's separator is `;`.
10. Updated in the same change: `sniff/docs/sniff-library-architecture.md`,
   `sniff/docs/cli/repo_git-status.md`, `sniff/docs/dependencies.md` (which says
   all production Git access is `gix`), `worktree/docs/cli/list.md`, `worktree/docs/performance-testing.md`, Darkmatter's
   `predict_conflicts` documentation, and the `sniff` and `worktree` skills.

## Open question

### Q1. What should `wt list` do when the fallback would be slow?

On a host without Git 2.38, the `gix` fallback is quick unless a rename could
matter, for example when one side edited a file the other deleted. Then it
searches every rename, which took 12 s in the case measured above. With no
cache, `wt list` would pay that on every run, for each such branch.

- **Option A (recommended): show `?` for that branch.** The listing stays fast,
  and `?` already means "could not tell". The same applies to
  `sniff repo git-status`, which reports `null` in JSON and the "could not
  tell" line in text. `predict_conflicts()`
  still does the full search, because its caller asked for that one answer.
  Cost: these hosts sometimes get no answer until Git is upgraded.
- **Option B: always do the full search.** Every branch gets an answer. Cost:
  some listings take many seconds, every time.
