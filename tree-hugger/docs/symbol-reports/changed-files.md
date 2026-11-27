# Changed Files

Part of [Symbol Reports](../symbol-reports.md).

`--changed-files` narrows `functions`, `types`, `symbols` or `classes` to the
files Git reports as changed, and lists those files' **current on-disk
declarations**. It answers "what does the code I am about to commit
declare?" without scanning the whole package:

```text
$ echo 'pub fn load() -> Point { … }' >> src/lib.rs
$ hug --plain functions --changed-files
  - public method norm(self) -> f64 [in type Point] src/lib.rs:6:5
  - public method scale(self, by: f64) -> Point [in type Point] src/lib.rs:7:5
  - public function load() -> Point src/lib.rs:9:1
```

A changed file is reported whole: every declaration in it is listed, not only
the lines that changed.

```bash
hug functions --changed-files                # staged, unstaged, and nonignored untracked files
hug functions --changed-files=upstream       # everything this branch changed since it forked
hug symbols --changed-files=main             # also include differences from the local main tip
hug symbols --changed-files --file 'src/**'  # intersect with the normal file selection
hug --json-full symbols --changed-files      # complete indexes for selected changed files
hug functions --changed-files --count        # 0 when no eligible changed files remain
```

`--changed` takes the same bases and, for now, selects exactly the same
files. **Planned:** `--changed` will select only the declarations that were
added or modified against the base, while `--changed-files` keeps the
whole-file selection described here. The two flags cannot be combined.

```mermaid
flowchart TD
    G[Resolve repository and base commit] --> C[Union: base vs HEAD, staged, unstaged, nonignored untracked]
    G --> E[Git failure: stderr and exit 1]
    C --> I[Intersect with ordinary file selection]
    S[Package scope, file selectors, language and exclusions] --> I
    I --> A[Analyze current on-disk contents and reuse cache]
    A --> F[Apply declaration selectors and render]
    I --> Z[No eligible files: empty report and exit 0]
```

## Choosing the base

The base is the commit your work is compared against. Write it after `=`:
`--changed-files main` (without `=`) leaves `main` as a positional filter.

| Flag | Compares against | Use it for |
| --- | --- | --- |
| `--changed-files` or `--changed-files=head` | `HEAD` | uncommitted changes only |
| `--changed-files=upstream` | the merge base of `HEAD` and the branch's upstream | a branch's work before you push it |
| `--changed-files=default` | the merge base of `HEAD` and `origin/HEAD`'s target | a branch's work against the remote's default branch |
| `--changed-files=<ref>` | that local branch, tag or commit, compared directly | anything else |

- **Merge base.** `upstream` and `default` compare against the commit where
  your branch forked, so commits that landed on the other branch afterwards
  do not select files. A branch, tag or commit you name yourself is compared
  tip to tip instead: changes on a divergent `main` select files too.
- **Nothing is fetched.** `upstream` uses the branch's configured tracking
  ref (`git branch --set-upstream-to`), which may be a local branch.
  `default` uses the local ref `origin/HEAD`, which can lag behind the
  remote; `git remote set-head origin --auto` refreshes it.
- **Keywords are lowercase.** `HEAD` in capitals is an ordinary Git ref. A
  branch literally named `upstream` is selected as
  `--changed-files=refs/heads/upstream`.

When `upstream` or `default` cannot choose one commit, the run exits `1`
and says what to do instead:

```text
$ hug functions --changed-files=upstream
error: --changed-files=upstream failed: branch 'feature' has no configured upstream in /repo; use --changed-files=default for the remote's default branch, or --changed-files=<ref>
```

The other causes are a detached `HEAD` (for `upstream`), a repository with
no commit yet, a missing tracking ref or `origin/HEAD`, unrelated histories,
a shallow clone too short to find the fork point, and a criss-cross history
with more than one best fork point. Each suggests an explicit
`--changed-files=<ref>`. Empty values (`--changed-files=`) and repeated flags
are argument errors.

## How it combines with other selectors

The changed set intersects the ordinary scan. Running inside a package
keeps that package's scan scope; positional file selectors and `--file`
remain alternatives, then `--changed-files` narrows their combined result.
`--exclude-files` still wins, and name and declaration selectors apply
later. Existing language, ignore, and fixture rules remain in effect.
An explicitly selected changed file outside the package can survive if it
belongs to the same repository. Ignored untracked files never survive,
even when explicitly named; tracked ignored files can use normal explicit
overrides. Linked worktrees use their own checkout and index. Submodule
contents and independent nested repositories are not scanned recursively
for changes.

## What counts as a changed file

A file is reported once even if it is both staged and unstaged. Staging an
edit and undoing it on disk still selects the file, but reports the restored
content. Deleted paths are skipped unless recreated on disk; renames select
eligible destinations. Source is never read from a historical commit or the
index. Selection happens before source analysis and per-file cache lookups;
the flag and reference do not change cache keys.

Git-reported file-type replacements count too: replacing `leaf.rs` with a
symlink to another source in the same checkout still selects it with
`--file leaf.rs`. Default directory scans retain their symlink exclusion.

Changed aliases (symlinks) must stay in the active checkout: targets in
another checkout, nested repository, or submodule are excluded, even with an
explicit alias or target selector. Directory and file aliases cannot cross
those boundaries and return eligibility to an outer source file, including
targets such as `inner/../clean.rs` when `inner` is a nested repository.
Ordinary directory parents remain valid: `ordinary/../clean.rs` can select
`clean.rs` when `ordinary` belongs to the active checkout.

A `..` right after a directory alias follows the operating system, so the
alias is judged by the file that actually opens. Every directory named on the
way is still checked, so a name in another checkout is excluded either way.

| Target of `alias.rs` (`bridge` → `inner/subdir`) | Unix opens | Windows opens |
| --- | --- | --- |
| `bridge/../../clean.rs` | `clean.rs` (`..` climbs out of `inner/subdir`) | the file beside the checkout |
| `bridge/../clean.rs` | `inner/clean.rs` | `clean.rs` (`..` cancels the name `bridge`) |

Windows also removes the `..` from an absolute link target when the link is
created, so such a link no longer names the directories it was written
through.

## Empty results

A valid request with no eligible files exits `0`: text listings, tables,
and declaration outlines show `(no symbols)` with no declaration records;
`classes` terminal/plain outlines emit no text. JSON Lines emits no lines.
`--count` prints `0` followed by a newline. Stats have zero totals and doc
coverage `n/a` (`ratio: null` in JSON); JSON has empty `files` (or `indexes`
for `--json-full`) and `errors: []`. Without `--changed-files`, a scan with no
source files keeps its normal error behavior.

## Errors and limits

`--changed-files` cannot be combined with `--prelude` (exit `2`), because prelude
exports can refer to declarations in other files. The flag is unavailable
on `imports`, `lint`, `god-files`, and `completions`. Missing or bare
repositories, unresolved or non-commit references, a base keyword that
cannot choose one commit, corrupt Git data, and index conflicts anywhere in
the repository exit `1` before printing a report. A truncated index is one such failure: stderr names the repository
and index-read cause, stdout stays empty, and no source analysis or
symbol-cache lookup runs. An absent index or a valid empty index is allowed.

An unborn repository (no first commit) accepts bare `--changed-files` and
`--changed-files=head`; `--changed-files=HEAD` must resolve and therefore
fails there, as do `upstream` and `default`. A valid explicit
base on unborn `HEAD` compares against the empty current commit tree.

Per-file failures after selection retain the normal partial report and exit
status. Concurrent edits are not an atomic snapshot.
