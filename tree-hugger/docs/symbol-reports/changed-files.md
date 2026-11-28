# Changed Files and Changed Declarations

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

`--changed` takes the same bases but selects **declarations**, not files:
only those that were added or modified against the base. The two flags
cannot be combined. See [Changed declarations](#changed-declarations).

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
no commit yet, a missing tracking ref or `origin/HEAD`, an `origin/HEAD`
that points straight at a commit instead of at a branch (as
`git update-ref` writes it), unrelated histories,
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

## Changed declarations

`--changed` compares each changed source with its committed version at the
base and lists only the current declarations that were **added** or
**modified**. One edited method lists that method, not every declaration in
its file:

```text
$ hug --plain functions --changed
  - public method scale(self, by: f64) -> Point [in type Point] src/lib.rs:12:5
```

```bash
hug functions --changed                       # functions added or edited since HEAD
hug symbols --changed=upstream --json         # with change metadata, this branch's work
hug symbols --changed --scope local           # changed locals too
hug classes --changed --count                 # changed containers and members
```

```mermaid
flowchart TD
    G[Pin repository and base commit] --> E[Git failure: stderr, exit 1, empty stdout]
    G --> P[Eligible changed paths: same file, language and exclusion rules]
    P --> R[Read each on-disk file once; read its committed blob]
    R --> M[Match declarations by kind, qualified name and impl trait]
    M --> C[Added and modified declarations]
    R --> X[A side that cannot be read or parsed cleanly: file error, exit 1]
    C --> S[Apply declaration selectors and render, from the same bytes]
```

### What counts as a change

A declaration in the base is paired with the current one of the same kind
and qualified name (and, for a Rust `impl` member, the same written trait).
When several share that key (`#[cfg(unix)]`/`#[cfg(windows)]` twins, C++
overloads), identical declarations pair first, so inserting a twin reports
one addition. A paired declaration is modified when its header, its body or
its attached documentation changed:

| Class | The edit |
| --- | --- |
| `signature` | parameters, return type, generics, modifiers, visibility, declared relations, a field's type or a variant's payload |
| `body` | the declaration's own implementation |
| `docs` | the attached documentation (doc comments, Rust `#[doc]`) |

Whitespace, line breaks and ordinary comments are not changes, unless they
change the syntax (Python indentation, a JavaScript line break that ends a
statement). String and other literal contents are compared exactly.

- **Containers** compare only their own code. Editing, adding, removing or
  reordering a method leaves its class, struct or `impl` unchanged; changing
  the container's header (for example `class Service(Base)`) changes it.
- **Nested declarations** are compared too when the command lists them:
  `hug functions --changed` reports an edited nested function, and its
  enclosing function is reported as well because its body changed.
- **Removed declarations** have no current declaration and are not listed.
- **Renamed files.** A deleted file whose exact bytes reappear at one new
  path is a move and changes no declaration, even when a file filter names
  only one of its paths: `hug functions --changed --file src/new.rs` after
  `git mv src/old.rs src/new.rs` lists nothing. An edited move is a removal
  and an addition, so every declaration of the new file is listed as added.
  `--changed-files` selects whole files, so it lists every declaration of
  the new path. A moved file with a syntax error is unanalyzable on both
  sides, exactly as an edited one is: each path is reported as an error and
  the command exits `1`.
- **Line endings.** When Git converts line endings for a path
  (`core.autocrlf`, the `text` and `eol` attributes), the on-disk bytes are
  converted the same way before comparing, so a CRLF checkout of an LF
  commit is unchanged, and an unedited file moved in such a checkout is
  still a move. Reported spans stay in the on-disk bytes. No other
  Git filter (for example a `filter=` driver) runs.
- **A staged edit undone on disk** is not a change: the on-disk bytes are
  compared.

### Output

Every report mode lists the same selection: listings, tables, outlines,
`--count`, `--stats` and the exports. An unchanged parent of a changed
member is shown as an `[in …]` context line and is not counted. In an
outline it heads the member. In `classes` it heads the member's section and
its field lists are left out:

```text
geometry.ts (TypeScript)
  [in class Shape]
    Instance Methods (1)
      - public area(scale: number): Area [in class Shape] [18:3]
```

`--json` adds a `changes_by_id` map to each file entry, and `--jsonl` adds a
`change` object to each line. The record itself is unchanged:

```json
"changes_by_id": {
  "8f3c…": {
    "kind": "modified",
    "classes": ["body"],
    "base": {"path": "src/lib.rs", "id": "8f3c…", "span": {"start": {"line": 12, "column": 5}, "...": "..."}},
    "current": {"path": "src/lib.rs", "id": "8f3c…", "span": {"...": "..."}}
  }
}
```

`kind` is `added` or `modified`; `classes` lists `signature`, `body` and
`docs` in that order (empty for an addition); `base` is `null` for an
addition. The two IDs can differ when the declaration moved to another
file. A context-only container has no entry. `--json-full` promises complete
indexes, so it rejects `--changed` (exit `2`); use `--changed-files` with it.

### Sources that cannot be compared

A changed source that cannot be read, is not UTF-8, or does not parse
cleanly on either side (a syntax error that Tree-sitter recovered from) is a
file error: the report lists the other files, names the failing file on
stderr and in `--json`'s `errors` (kind `current_unanalyzable` or
`base_unanalyzable`), and exits `1`. Recovery could hide declarations and
invent removals, so no change is reported for that file. Ordinary
declaration and lint commands keep their usual recovery.

## Errors and limits

`--changed-files` and `--changed` cannot be combined with `--prelude` (exit `2`), because prelude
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
