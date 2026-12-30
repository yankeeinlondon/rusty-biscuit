---
kind: feature
created: 2026-12-30
status: finalized-spec
area: sniff
owner: Ken Snyder <ken@ken.net>
reviewed: true
reviewed-by: codex/gpt-6.3-astra
reviewed-on: "2026-12-30"
needs-rulings: false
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
        ) -> an indicator of progress for this specification
    reviewed: boolean -> indicates whether the specification file has been reviewed by another agent from the one which created the spec
    reviewed-by: string -> the agent and model used in the spec review
    reviewed-on: date -> the date the spec was reviewed
    review-iterations: number -> the number of implementation reviews have taken place in the review/fix cycle
    clarified: boolean -> indicates whether the specification was built -- _in part_ -- with the 'clarify.md' prompt
    implemented: boolean -> indicates whether this spec's plan has been implemented
    implemented-by: string -> the agent who implemented the plan
---

# Predict Merge Conflicts with `git merge-tree`

Make Sniff responsible for predicting whether two committed branches can
merge. Use Git for divergent branches when available. Keep the existing
in-process Rust implementation (`gix`) for missing or older Git installations.
This lets Sniff, Darkmatter, and `wt list` share the expensive work while
preserving which branch each caller wants to merge into.

## Today

Two packages currently predict conflicts in different ways.

| | `sniff` | `worktree` |
| --- | --- | --- |
| Method | in-process `gix` merge | runs `git merge-tree --write-tree` |
| Used by | The conflict flag in `sniff repo git-status --json` and Darkmatter’s [predict_conflicts](darkmatter/lib/src/markdown/compose/expression/functions/git.rs) expression | the comparison columns of `wt list` |
| Result | list of conflicting paths, or an error | clean, conflicts, or unknown |
| Custom merge driver | refuses with an error | Git runs it |
| Cached | no | yes, by commit pair |

The `gix` merge can be very slow. Before merging, it compares the content of
every deleted file with every added file to find renames. Measured on
2026-12-30 with Git 2.55.0, on a branch 58 commits ahead of and 304 behind
`main`, where `main` had added 7,488 files and deleted 50.

| Operation | Time |
| --- | --- |
| `gix` merge, rename detection on | 12 s |
| `gix` merge, rename detection skipped (current behavior when no rename can matter) | 0.12 s |
| `git merge-tree --write-tree` | 0.06 s |
| `git diff -M -l0`, a full rename search over the same changes | 0.75 s |

`sniff` already skips rename detection when no rename can affect the result.
A single file that one side deleted and the other edited
brings the full search back. Git can narrow the search to relevant renames.

## Decisions

### Capture the commits and preserve merge direction

Sniff resolves both tips once from the caller's repository and existing ref
snapshot where available. All counts, checks, and merges use those same full
commit IDs, even if a branch moves during the request. The destination is
“ours” and the incoming commit is “theirs”. Order matters for attributes,
driver arguments, and the names Git assigns to displaced files.

| Caller | Destination | Incoming |
| --- | --- | --- |
| Sniff worktree status | Linked worktree tip | Its base branch |
| `wt list` row | Chosen target or fork parent | Listed branch |
| `wt list` caption | Local tracking ref for the remote default branch | Local default branch |
| Darkmatter expression | Caller’s current local branch | Named local branch |

**Reader’s note.** The comment on Sniff’s [WorktreeInfo](sniff/lib/src/filesystem/git/types.rs)
describes the reverse of the [actual call](sniff/lib/src/filesystem/git/remote_refresh.rs).
Correct the comment and preserve the call. Keep Sniff’s [base selection](sniff/lib/src/filesystem/git/discovery.rs)
from the main checkout’s branch, with its existing `main` and `master` fallbacks.

### Share the comparison in Sniff

Move the result types [Comparison and MergeState](worktree/lib/src/listing.rs)
from the `worktree` package into Sniff’s [Git module](sniff/lib/src/filesystem/git/mod.rs).
Re-export them from their old location so the table renderer keeps the same
interface. The library accepts the repository, branch and target IDs, merge
direction, and an explicit policy for external programs. Keep counts independent
of direction. Ahead counts commits only the branch can reach, behind counts
commits only the target can reach, and merged means ahead is zero.

Reuse Sniff’s [ahead_behind](sniff/lib/src/filesystem/git/remote_refresh.rs)
history walks for ordinary repositories, including when Git is missing.
Those walks already honor replacement refs, but not a grafts file
(`info/grafts`), which `git` still reads. Preserve Git’s history semantics for
`wt` in a repository that has one, using the existing
`git rev-list --left-right --count target...branch` there. The first number is
behind. Never mix counts and a prediction
from different histories. If the counts fail, preserve the unavailable
comparison in `wt` and propagate Sniff’s existing history errors. A failed
prediction alone keeps valid counts and yields unknown.

When either count is zero, a requested prediction is clean. For a paths-only
request, check ancestry without counting the entire history. Skip driver
checks and both merge engines for equal tips, fast-forwards, and already
contained branches. Preserve the cheap counts-only route when prediction
is disabled. Never start a speculative merge alongside the counts.

The `worktree` package keeps [target selection, parallel scheduling and caption logic](worktree/lib/src/worktree.rs),
including the special first-parent count. Replace its duplicate comparison
and merge code with calls to Sniff. The CLI only renders the resulting state. Keep the existing `?` for
an unknown merge with valid counts.

### Decide when Git can answer

Try [Git’s two-commit merge](https://github.com/git/git/blob/v2.38.0/Documentation/git-merge-tree.txt)
once per eligible divergent pair. Git 2.38.0 supports the required options.
Avoid a routine version check. Use `git merge-tree --write-tree --name-only --no-messages -z`
with the destination first. Read stdout as bytes. Require a complete,
NUL-terminated hexadecimal tree ID of the repository’s object format.
Parse remaining NUL-terminated names without splitting on whitespace or
interpreting quoting. Never parse localized diagnostics as results.

| Observation | Comparison | Explicit path request |
| --- | --- | --- |
| Exit 0 with valid tree and no paths | Clean | Empty list |
| Exit 1 with valid tree and paths | Conflicts | Return the paths |
| Exit 1 with valid tree but no paths | Conflicts | Error because no paths describe the conflict |
| Git executable missing or usage exit 129 for the fixed invocation | Use bounded fallback below | Use full fallback below |
| Proven unrelated histories | Conflicts, as Git refuses the merge | Error |
| Other failure, including missing or malformed tree, truncated output, timeout, permission failure or signal | Unknown | Error |

[Git’s output rules](https://git-scm.com/docs/git-merge-tree#_mistakes_to_avoid)
allow conflicts without individual file entries. Only a clean result may
produce an empty list. Exit 1 alone also occurs for a non-commit. Exit 128
alone cannot distinguish unrelated histories from corruption. Use a successful
local ancestry check that proves no common ancestor in complete history.
A failed walk or a shallow boundary that prevents proof is inconclusive.
Reuse known ancestry results, including all common bases for recursive merges.

For missing Git or exit 129, reuse Sniff’s [committed-tree merge](sniff/lib/src/filesystem/git/merge_conflicts.rs)
and its test for whether renames can affect the result. Listings return
unknown before starting a potentially expensive rename search, including
when multiple merge bases make that search necessary. The explicit path
request still performs the full search. Neither fallback runs external
programs. Unsupported configuration gives unknown or a path-request error.
No other Git failure triggers a second merge.

### Preserve the public path result

Sniff’s [merge_conflicts_with_branch_at](sniff/lib/src/filesystem/git/api.rs)
keeps its signature. Require a repository, attached current branch with a
commit, and exact local incoming branch, optionally prefixed once with
`refs/heads/`. Preserve rejection of tags, remote refs, IDs and revision
expressions. Keep the existing path conversion, portable sort and deduplication.
Darkmatter’s [predict_conflicts](darkmatter/lib/src/markdown/compose/expression/functions/git.rs)
keeps its caller directory, null handling, empty-name validation and structured
Git failure with branch, repository and Git error detail.

Use private `HEAD` and `MERGE_HEAD` files containing the captured IDs in the
temporary repository described below. Pass those names to Git for path
requests. A file displaced by a directory then appears as `node~HEAD` or
`node~MERGE_HEAD`. A real filename ending in `~<commit-id>` must survive
unchanged. Rewriting arbitrary suffixes would corrupt that result.

### Keep prediction local and isolate writes

**Reader’s note.** Sniff and Darkmatter currently promise no subprocess and
no on-disk merge objects. Switching to Git intentionally permits the Git
executable and temporary storage. Retain the guarantees that only committed
content affects the prediction and that evaluating Markdown cannot launch
commands selected by repository configuration. Redirecting object writes
alone does not enforce those guarantees.

- For Sniff status and Darkmatter, run Git in a private temporary Git directory
  with no checkout. Give it the source object format, private refs and index,
  and read-only access to the common object store and its alternates. Supply
  attributes from the captured destination tree even on older Git. Verify
  built-in attribute behavior such as `merge=union`. A bare directory alone
  does not establish which attributes Git reads, and loading the destination
  into the private index does not either. `GIT_ATTR_SOURCE` works from Git 2.41.
  For Git 2.38 to 2.40, a private work tree holding only the destination’s
  `.gitattributes` files gives the same result.
- Carry the source’s history overrides into the private directory: replacement
  refs (`refs/replace/`), the `shallow` file, and any grafts file. Without them
  Git sees a different history. In trials with a replaced commit and with a
  shallow clone, the source repository refused the merge as unrelated while a
  private directory without these files reported it clean.
- Reuse Sniff’s [configuration check](sniff/lib/src/filesystem/git/merge_conflicts.rs)
  before launching Git. Restrict it to participating paths, including changes
  against every merge base. Preserve the existing error for applicable drivers,
  filters and renormalization. A clean built-in merge cannot justify bypassing
  this check. Configure the isolated process only with supported data settings
  needed for equivalent merge behavior. Exclude ambient configuration,
  hooks, command overrides and live index or worktree attributes. If the
  captured semantics cannot be reproduced safely, return unknown or an error.
- `wt list` explicitly permits the configured merge drivers as it does today.
  Run in its repository context with captured IDs and temporary object storage.
  This exception is specific to `wt`. Git’s own writes are isolated, but an
  external program can write files or access the network independently.
  Never promise isolation of arbitrary driver side effects.
- Send synthesized objects to a unique temporary `GIT_OBJECT_DIRECTORY`.
  Set `GIT_ALTERNATE_OBJECT_DIRECTORIES` on the child with absolute native paths
  and Git’s list quoting rules, including separators inside names. Resolve
  linked checkouts through their common object directory. Never modify the
  parent environment. Remove private files after reaping the process tree
  on success, failure, cancellation and timeout.
- Disable prompts and lazy fetching for every comparison subprocess. Set
  `GIT_NO_LAZY_FETCH=1`, which Git documents from 2.45. Older versions may
  ignore it. For partial clones, ensure the child has no configured
  source for downloading missing objects, or require positive support for
  disabling lazy fetch before using the live repository. If neither is safe,
  return unavailable without starting that command. Missing required objects
  never trigger a download. Explicit refresh operations remain separate.
- Start Git through Sniff’s [command builder](sniff/lib/src/programs/git_program.rs)
  for Windows installation handling and its [bounded process helpers](sniff/lib/src/process.rs).
  Drain both streams, enforce the existing resource limits, and keep child
  output out of the caller’s stdout and stderr.

### The comparison cache is removed

`wt list` stores each comparison on disk by its pair of commit IDs. Remove that persistence from the listing. The table shows three runs per
condition on this repository with six worktrees.

| `wt list` | Branch comparisons | Working-tree status, running at the same time |
| --- | --- | --- |
| empty cache | 75–129 ms | 117–138 ms |
| full cache | about 1 ms | 121–159 ms |

The comparisons finish in about the time `git status` needs anyway, so the cache
rarely changes how long the user waits. Without it there is no file format to
version and no way for a wrong answer to outlive the run that produced it.

- **Within one run, results are still shared in memory.** `wt list` can compare
  the same branches twice, once before and once after it fetches. A pair whose
  commits did not change is not compared again. Share one in-flight result
  per ordered pair in the same repository and policy across the caption,
  target and parent, including unknown or failed results. Concurrent requests
  for different pairs must still run in parallel. A changed tip gets a new
  comparison. Discard the map at the end of the listing.
- **The caption's commit count goes with it.** When the default branch is behind
  `origin`, the cache also holds the number of commits on `origin`'s own line.
  That is one `git rev-list`, about 4 ms here, and is now run each time.
- **Only the comparison cache goes.** The stored pull requests, fork records,
  and remote-head records are separate files and stay, along with the shared
  helpers in the `worktree` package’s [cache module](worktree/lib/src/cache.rs)
  that write them. Retain its first-parent count type. Document removal
  of public disk-cache helpers and direct callers to the shared comparison.
- **Existing cache files are left alone.** They are small, and nothing reads
  them.

The cost falls on listings with many worktrees, which start more processes each
time.

### JSON can say "not checked"

Sniff’s [WorktreeInfo](sniff/lib/src/filesystem/git/types.rs) describes a
linked checkout. Change these six Rust fields to `Option` and always serialize
their keys. An unchecked value becomes `null`. Zero and false remain real
answers. Preserve identity fields even for entries with no detail.

| Fields | When a value is available |
| --- | --- |
| `ahead`, `behind`, `merged` | Both tips resolved and the comparison succeeded |
| `has_conflicts` | Prediction requested and answered, including a proven clean shortcut |
| `dirty`, `changed_files` | The linked checkout’s status was examined |

For example, the following excerpt shows a checkout listed by name only.

```json
{
  "feat/pager": {
    "branch": "feat/pager",
    "filepath": "/projects/pager",
    "sha": "0123456789abcdef0123456789abcdef01234567",
    "base_branch": "main",
    "is_current": false,
    "ahead": null,
    "behind": null,
    "merged": null,
    "has_conflicts": null,
    "dirty": null,
    "changed_files": null
  }
}
```

This intentionally breaks Rust struct literals and consumers that require
non-null values. Apply it wherever this type is serialized. Existing concrete
values still deserialize as present. Document that a script must test
`has_conflicts == false` explicitly before treating a merge as clean.
Keep the separate aggregate and `sniff repo worktrees` projections unchanged.

### Choose which worktrees to check

Use Sniff’s [status preparation](sniff/lib/src/filesystem/git/status_report.rs)
to distinguish disabled, current-only and all-detailed prediction requests.
Keep existing [request defaults](sniff/lib/src/request.rs) for library callers
and serialized plans. Other status and repository errors retain their current
handling. A prediction failure alone does not fail a listing.

| Report | Requested predictions |
| --- | --- |
| JSON, including `--compact` | Current linked checkout only by default, none from the main checkout |
| JSON with `--refresh-remotes` | Every detailed linked checkout, even from the main checkout |
| Text, including `--plain` and refreshed text | Only the current linked checkout when its details are shown |
| Compact text or text from the main checkout | None |

“Current” means the physical checkout where detection began. A package filter
narrows history and changes only. A different `--branch` replaces history and clears
working-tree changes while keeping the physical checkout as the merge destination. Neither narrows a committed merge.
Keep the JSON worktree map independent of `--worktree`, which replaces the
top-level history and working-tree status after detection. In text, suppress
the prediction when that selector names a different checkout so a result
cannot be attributed to the selected branch. Resolve both branch and
directory-name selectors against existing metadata without a second scan.

### The text report mentions conflicts when there are any

`sniff repo git-status` runs the prediction for the current worktree and adds a
line to its Worktrees section for conflicts and unknown results. These examples
use a base named `main`.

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

Add no flag. Overlap eligible prediction with the existing status walk,
propagating the request’s performance collector to workers. Reuse captured
results in the [Sniff CLI renderer](sniff/cli/src/output/filesystem/mod.rs).
Use the existing biscuit-terminal prose list on stdout and escape the actual
base name. Omit unavailable counts instead of displaying zero. With an
unresolved tip, omit the merge line too. Reserve “could not tell” for a
requested comparison of resolved tips. Keep JSON stdout a single value.

## Behavior changes

| Command | Before | After |
| --- | --- | --- |
| `sniff repo git-status --json` | can take 12 s or more | at most one merge-tree attempt per eligible divergent worktree |
| same, with an applicable custom merge driver | the command fails | that worktree has `"has_conflicts": null` |
| same, worktrees not examined | `0` and `false` | `null` |
| `sniff repo git-status` (text) | never mentions conflicts | a line when merging would conflict, or Git could not tell |
| `wt list` with Git older than 2.38 | `?` | an answer from the fallback, or `?` when that needs a full rename search |
| `wt list` | Git writes merge objects into the repository | Git writes merge objects only to temporary storage |
| `wt list`, branches unchanged since the last run | reads saved comparisons | compares again |
| `predict_conflicts()` | in-process merge | isolated Git process with the existing path and error contract |

## Out of scope

- Improving rename detection in `gix` itself.
- Moving `worktree`'s other Git calls (worktree management, refs, status,
  fast-forward) into `sniff`.
- Conflicts already present in the working tree (Sniff’s [merge_conflicts_at](sniff/lib/src/filesystem/git/api.rs)).

## Acceptance criteria

1. The existing conflict tests in
   `sniff/lib/tests/l1/merge_conflict_prediction.rs` pass against **both**
   methods, including read-only, direction, rename, and criss-cross cases.
   Where the two methods legitimately differ, the test says so and why.
2. A repository where one side edits a file the other deleted, among many added
   files, is predicted without running the `gix` merge. The test counts work
   done, not elapsed time.
3. Stand-in Git programs cover the result table, including malformed output,
   conflicts without paths, permission errors and timeouts. Only missing Git
   and usage exit 129 reach the fallback. Force each engine deterministically.
   Verify the rename-heavy fallback skips the listing merge but returns paths
   for Darkmatter. Distinguish unrelated, shallow and corrupt histories. With
   a replacement ref, a grafts file or a shallow boundary, the private directory
   must give the same outcome as Git run in the source repository.
4. Confirm once with Git older than 2.38 that the fixed invocation exits 129.
   Record the result in the implementation log. Exercise both directions,
   filenames with whitespace, literal ID suffixes and moving branch tips.
5. Use marker files to prove applicable drivers run only for `wt list` and
   filters and hooks cannot run through restricted prediction. Cover staged
   and unstaged attribute overrides, committed built-in drivers, unrelated
   configuration and clean shortcuts. Check Darkmatter’s structured errors.
6. Verify unchanged source refs, index, checkout and object files for clean,
   conflicted and failed probes, including linked checkouts. Check temporary
   cleanup after timeout and use a local partial-clone fixture to prove no
   attempted fetch. Test external driver effects separately.
7. Exercise simultaneous duplicate pairs and changed tips across a fetch.
   Verify no comparison cache reads or writes and preserve unrelated stores.
   Keep subprocess accounting visible across the library boundary. Replace
   cache-hit assertions and the warm-faster-than-cold requirement with checks
   for actual work, including no merge for contained tips. Keep existing
   applicable time limits in `worktree`’s `just test-perf`, including network
   and full-command cases. The measurements above suffice for the cache decision.
8. Test the report matrix, including a selected sibling, a base other than `main`,
   absent tips, disabled prediction, and one unknown among successful rows.
   Check all six nullable fields, actual zeros and false values, valid JSON,
   the three text outcomes and absence of work for suppressed predictions.
9. Run functional tests on macOS, Linux, native Windows and WSL2. Cover
   Windows drive letters and semicolon-separated object stores.
10. Update Sniff’s [library architecture](sniff/docs/sniff-library-architecture.md),
    [status guide](sniff/docs/cli/repo_git-status.md), [dependency notes](sniff/docs/dependencies.md),
    Rust docs, fixtures and affected schemas. Update the `worktree` package’s
    [listing guide](worktree/docs/cli/list.md) and [performance guide](worktree/docs/performance-testing.md),
    Darkmatter’s [expression reference](darkmatter/docs/topics/darkmatter-expressions.md),
    affected README overviews and repository skills. Remove stale promises
    of exclusively in-process prediction and explain the nullable fields,
    temporary storage, executable trust and driver policies.
