---
blast_radius:
  - sniff/cli/src/args/repo.rs
  - sniff/cli/src/commands/repo.rs
  - sniff/cli/src/output/filesystem/mod.rs
  - sniff/lib/src/filesystem/git/status_report.rs
  - sniff/lib/src/filesystem/git/commit_links.rs
  - sniff/lib/src/filesystem/mod.rs
---

# The `sniff repo git-status` Subcommand

Shows a compact git status for the current repository: recent commit history, working tree changes (staged, unstaged, untracked), worktree summaries, and repository meta (branches, remotes, git config).

## Usage

```
sniff repo git-status [OPTIONS]
sniff [--json] [--plain] [-v] repo git-status [--history <N>] [--refresh-remotes] [--compact] [-p <PKG>] [--package-area <AREA>] [--branch [<BRANCH>] | --worktree <WORKTREE>]
```

## Flags and Options

| Flag | Short | Default | Description |
|------|-------|---------|-------------|
| `--history <N>` | | `10` | Number of recent commits to display |
| `--refresh-remotes` | | off | Fetch remotes to check if branches are out of sync (enables `--deep` detection) |
| `--compact` | | off | Render only the top Status section |
| `--package <PKG>` | `-p` | | Scope the git view to a specific package (exact match on `Package.name`) |
| `--package-area <AREA>` | `-a` | | Scope the git view to a specific package area (prefix match on `Package.package_area`) |
| `--branch [<BRANCH>]` | | | Show another branch's commits; bare, or naming the current branch, changes nothing |
| `--worktree <WORKTREE>` | | | Show a linked worktree's commits and working-tree changes (branch name or directory basename); cannot be combined with `--branch` |
| `--json` | | off | Emit JSON instead of styled text (global flag) |
| `--plain` | | off | Strip all ANSI escape codes from text output (global flag) |
| `--verbose` / `-v` | `-v` | 0 | Increase output verbosity; repeatable (`-vv`) |

### `--history <N>`

Controls how many recent commits appear in the Status section. Commits are displayed oldest-first within the list so the most recent commit is at the bottom. Defaults to `10`.

### `--refresh-remotes`

Enables deep detection: fetches remote refs to populate tracking data. Without this flag, ahead/behind counts for remotes come from locally-cached ref data only. When enabled, `RemoteInfo.branches` and `RemoteInfo.default_branch` are also populated, and the `is_behind` field on `RepoStatus` is computed.

### `--compact`

Limits text output to the **Status** section. The **Worktrees** and **Meta** sections are omitted. JSON output is unchanged.

### `-p` / `--package <PKG>` and `--package-area <AREA>`

Scopes all git output to a single package, a package area, or the intersection of the two:

- `--package <PKG>` matches `Package.name` exactly (case-insensitive). On failure, the error lists valid package names.
- `--package-area <AREA>` matches `Package.package_area` as a case-insensitive **prefix** (so `--package-area homelab` matches both `homelab` and `homelab/server`). On failure, the error lists valid package areas.
- When **both** are passed, the resolved package must live within the resolved area. If they do not overlap, the command fails with an error like `error: Package 'sniff-lib' is in area 'sniff', not 'homelab'`. When they do overlap, the narrower (package) prefix is used.

When scoped, recent commits are filtered to paths under the resolved directory, and file changes are filtered to that path prefix. Staged, unstaged, and untracked counts are recomputed after filtering.

A **root package** (a manifest at the repository root that is also a package, such as a Cargo workspace listing `"."` as a member) has no directory prefix, so `-p <root-package>` keeps the whole repository's history and file changes, nested packages included. The root package belongs to the top-level area `""`, which no `--package-area` value names, so combining it with `--package-area` is always an error:

```sh
sniff repo git-status -p root-app                 # every commit and change in the repository
sniff repo git-status -p root-app -a area         # error: Package 'root-app' is in area '', not 'area'
```

> Breaking change vs. previous releases: passing a **package-area name** (e.g., `homelab`) to `--package` is now an error. Use `--package-area homelab` instead.

### `--branch` and `--worktree`

Selectors apply in a fixed order, and a later one replaces what an earlier one chose:

1. `-p` / `--package-area` select the path history and narrow the working-tree changes.
2. `--branch <BRANCH>`, when it names a branch other than the current one, replaces the history with that branch's (a local branch, a remote-tracking name such as `origin/main`, or a commit SHA) and clears the working-tree changes, which belong to the checked-out branch.
3. `--worktree <WORKTREE>` replaces the history and working-tree changes with the linked worktree's own, and the rest of the report follows: see [Reporting on another worktree](#reporting-on-another-worktree).

```
sniff repo git-status -p sniff-lib --branch release   # release's history; the package scope is validated but replaced
sniff repo git-status -a sniff --worktree login-fix   # the login-fix worktree's history and changes
```

Every selector is still validated, and its errors are still reported, when a later one replaces its result. An unknown worktree fails with `Worktree not found: <name> (available: …)`.

## Default Output

The output is divided into three labeled sections: **Status**, **Worktrees**, and **Meta**. Each section header is double-underlined (`<uu>`), degrading to a straight underline on terminals without double-underline support, and separated from adjacent content by exactly one blank row.

### Status Section

Lists up to `--history` recent commits followed by any working tree changes. Items are rendered as a `UnorderedList`.

#### Commit Lines

Each commit renders as a one-liner using `format_commit_line`. The SHA (first 7 characters) is shown as a bold OSC8 hyperlink to the commit's page when a locally recorded remote-tracking ref contains the commit and the preferred containing remote has a known browser URL. Other commits show the SHA in dim italics. A terminal without hyperlink support, or piped output, shows the same text without the link.

#### Commit Links

Links are resolved while the report is collected, not while it is drawn:

1. The command reads status, history, and refs once.
2. It applies `-p`, `--package-area`, `--branch`, and `--worktree`, in that order, to decide the final commit list.
3. It links only the commits the report will show (the first `--history` entries), walking the history of every locally recorded remote-tracking branch once, from the same refs. Nothing is fetched unless `--refresh-remotes` was given, in which case the links use the refreshed refs.
4. The renderer looks each displayed commit up by its full ID and reads no repository.

Linking is skipped for `--plain`, which would strip the hyperlinks anyway, and for `--history 0`, which shows no commits. With `--perf`, the work appears as the `filesystem.git.commit_links` stage, beside `filesystem.git.initial` (status, history, and refs) and `filesystem.git.selection` (the selectors).

Conventional commit format (`type(scope): description`) is parsed and displayed with the type and scope styled separately from the description.

At `verbose > 0`, the author name is appended to each commit line.

#### File Change Lines

Status lines are listed in this order: recent commits, staged files, unstaged files, untracked files, then conflicted files.

- **Conflicted** — rendered in red at the bottom of the list: `conflicted: [dir/]<filename>`
- **Staged** — rendered in lime: `staged(<action>): [dir/]<filename>` with diff stats for modified files
- **Unstaged** — rendered in yellow: `unstaged(<action>): [dir/]<filename>` with diff stats
- **Untracked** — rendered in dim grey: `untracked: [dir/]<filename>`

Each displayed file path is rendered as an OSC8 hyperlink targeting the file's absolute path. In `--plain` mode, the hyperlink markup is stripped and the same visible text remains.

Diff stats appear as `<N added, M removed>` and are omitted for created or deleted files.

When there are no changes at all, the section shows `No changes` in dim text.

### Worktrees Section

Always rendered, even when the repository has no linked worktrees (Case B then reports a zero count). The layout depends on the **physical location** of the running process — whether it is inside the main worktree or a linked worktree — not on the spelling of the current branch. This keeps the output correct for detached HEAD, repositories whose primary branch is `master`, and any non-main branch checked out in the main worktree.

Worktree paths render as blue OSC8 hyperlinks (href = absolute path) with a **relative label** computed from the current worktree directory (e.g. `..`, `../project`, or `.`). The current worktree is named by its **directory basename**, which can differ from its branch (e.g. a `login-fix` worktree on branch `feature/login`).

#### Case A — Running inside a linked worktree

- **`main:`** the main worktree for this repo is located at `<path>`
- **`Current Worktree:`**
  - `you are in the <worktree-name> worktree located at <path>`
  - `this worktree is on the <branch> branch and is <ahead/behind-base>`
  - `merging with <base> would conflict`, or `could not tell whether merging with <base> would conflict`; nothing for a clean merge (see [Merge conflicts](#merge-conflicts))
- **`Other Worktrees:`** `there are <N> other active worktrees in this repo`

`<base>` is the branch checked out in the main worktree (`main` in most repositories). Detached HEAD is labeled `detached HEAD`. When the counts are unknown, for example because the main worktree is on a branch without commits, the sentence ends after the branch name and there is no merge line. All other worktrees are summarized by count only — no per-worktree ahead/behind or merge status is computed in the default mode.

#### Case B — Running inside the main worktree

- **`Current Worktree:`**
  - `you are in the main worktree located at <path>`
- **`Other Worktrees:`** `there are <N> other active worktrees in this repo`

#### Reporting on another worktree

`--worktree` lets you read another worktree's report without changing directory. From the main worktree, or from any linked one:

```
$ sniff --plain repo git-status --worktree login --refresh-remotes
...
- Selected Worktree:
  - the login worktree is located at ~/projects/app-worktrees/login
  - this worktree is on the feat/login branch and is 3 ahead, 1 behind of main
- Other Worktrees:
  - there are 2 other active worktrees in this repo
```

- The heading is `Selected Worktree:`, because you are not in it. Selecting the worktree you are in gives the usual `Current Worktree:` lines.
- The `ahead`/`behind` counts need `--refresh-remotes`; without it the sentence ends after the branch name.
- There is no merge line (see [Merge conflicts](#merge-conflicts)).
- `Other Worktrees:` counts every linked worktree except the selected one.
- The `main:` line appears only when you run the command inside a linked worktree, and its path is relative to where you are.
- The **Meta** section is the selected worktree's too: its branch is the current one, and its remote tracking counts and Git configuration are shown.

A worktree with a detached `HEAD` has no branch to select it by, so use its directory name. The report's title then says `on detached HEAD`.

#### Full-detail mode

When `--refresh-remotes` is used (or when the library request sets `full_worktree_details: true`), every linked worktree receives full detail: ahead/behind counts, merge status, and uncommitted-file counts (and, in JSON, a merge prediction). In the default mode, only the current worktree is fully characterized; all others are counted but not probed, keeping latency under 500 ms on standard repositories.

#### Merge conflicts

The report can tell you whether merging the base branch into a worktree would
conflict, before you try it. Sniff merges the two committed tips in temporary
storage; your checkout, index, and refs are untouched, and uncommitted changes
do not count. Without Git 2.38 or newer this can take seconds when the branches
have diverged a long way.

Which worktrees are checked depends on the output you ask for:

| Command | Checked worktrees |
|---------|-------------------|
| `sniff repo git-status` | the one you are in |
| `sniff repo git-status --compact` | none, since the Worktrees section is not shown |
| `sniff --json repo git-status` | the one you are in |
| `sniff --json repo git-status --refresh-remotes` | every linked worktree |

The main worktree is never checked: it holds the base branch itself. Text shown
for another worktree (`--worktree <other>`) has no merge line.

For example, in a worktree on `feat/login` that changed the same lines as
`main`:

```
- Current Worktree:
  - you are in the login worktree located at .
  - this worktree is on the feat/login branch and is 3 ahead, 1 behind of main
  - merging with main would conflict
```

In JSON the answer is the worktree's `has_conflicts`:

| Value | Meaning |
|-------|---------|
| `true` | the merge would conflict, or the branches share no history |
| `false` | the merge would be clean, or there is nothing to merge |
| `null` | not checked, or Sniff could not tell |

A script must therefore compare with `false`. Treating "not `true`" as clean
would also accept a worktree that was never checked:

```sh
# Lists the worktrees that are proven to merge cleanly.
sniff --json repo git-status --refresh-remotes |
  jq -r '.worktrees[] | select(.has_conflicts == false) | .branch'
```

Sniff cannot tell when the answer depends on something it will not run or
interpret, such as a merge driver configured for a changed file or the
`merge.renormalize` setting. The rest of the report is still complete.

This is how one worktree gets its answer:

```mermaid
flowchart TD
    A{"Does this command<br/>check the worktree?"} -->|no| N["null: not checked"]
    A -->|yes| B{"Do both branches<br/>have a commit?"}
    B -->|no| N2["null, and no counts either"]
    B -->|yes| C{"Does one branch<br/>contain the other?"}
    C -->|yes| F["false: nothing to merge"]
    C -->|no| D{"Do they share history?"}
    D -->|no| T["true: Git refuses to merge them"]
    D -->|yes| E{"Could a setting or program<br/>that Sniff does not run<br/>change the result?"}
    E -->|yes| U["null: could not tell"]
    E -->|no| G["Git merges the two commits<br/>in temporary storage"]
    G -->|no conflict| F2["false"]
    G -->|conflict| T2["true"]
    G -->|Git failed| U
```

The base branch is always merged *into* the worktree, as `git merge main` run
there would do. A merge in the other direction usually conflicts in the same
places, but it can differ: the attributes that apply are those committed on the
branch you merge into.

A damaged repository file fails the whole report instead, and the error on
stderr names the file. The files are Git's configuration, `shallow`,
`info/grafts`, `objects/info/alternates`, and the replacements that
`git replace` creates. For example, a stray `]` on line 12:

```txt
Git error during discover: /projects/app/.git/config:12: invalid configuration syntax
```

### Meta Section

Shows repository metadata as a nested `UnorderedList`.

#### Local / Branches

- **Default (non-verbose):** A single line showing the current branch in blue, followed by up to 3 other branch names in parentheses. If there are more than 4 branches total, a `+N more` suffix is appended.
- **Verbose (`-v`):** A nested `Branches:` list where the current branch is shown with its short hash and `(current)` label (bold blue), and each other branch shows its short hash and ahead/behind counts relative to the current branch. Ahead/behind arrows use Nerd Font glyphs when the terminal supports them.

#### Remotes

One line per configured remote showing its name, the current branch's ahead/behind tracking status (from `git.tracking`), optional default branch (only when `--refresh-remotes` was used), and a hyperlinked `owner/repo` path to the remote's browser URL.

At `verbose > 0`, remote branches (excluding the default branch) are shown as a nested dim list under each remote.

#### Config

Shows git user identity (`user.name` and `user.email`) when configured. At `verbose > 0`, expands to include:

- **Crypto:** GPG use-agent, program, credential helper, signing key, commit signing, tag signing
- **Pager:** configured pager; when `delta`, also shows syntax theme, light mode, and side-by-side mode

## Verbose Mode

`-v` (verbosity 1) expands:
- Commit lines to include the author name
- Local branches to a nested per-branch list with hashes and ahead/behind counts
- Remote sections to show remote branch lists
- Config section to include crypto and pager details

`-vv` (verbosity 2) is accepted but does not add additional output beyond `-v` for this subcommand.

## JSON Output (`--json`)

```
sniff --json repo git-status [--history <N>] [--refresh-remotes] [-p <PKG>] [--package-area <AREA>]
```

Returns the `GitInfo` object directly at the top level (not nested under `filesystem.git`). This mirrors what `git-status` shows in text mode and keeps JSON consumers focused on git data instead of unrelated repository structure:

```json
{
  "repo_root": "/absolute/path/to/repo",
  "org": "owner",
  "repo": "repo-name",
  "current_branch": "main",
  "branches": [
    {
      "name": "main",
      "short_hash": "a1b2c3d4",
      "ahead": 0,
      "behind": 0
    }
  ],
  "in_worktree": false,
  "base_repo_root": null,
  "recent": [
    {
      "sha": "a1b2c3d4e5f6...",
      "message": "feat(cli): add new flag",
      "author": "Ken Snyder",
      "timestamp": "2026-03-24T12:00:00Z",
      "refs": [
        {
          "name": "main",
          "kind": "LocalBranch",
          "is_head": true
        }
      ]
    }
  ],
  "status": {
    "is_dirty": true,
    "staged_count": 1,
    "unstaged_count": 2,
    "untracked_count": 0,
    "dirty": [
      {
        "filepath": "src/main.rs",
        "absolute_filepath": "/path/to/repo/src/main.rs",
        "diff": "--- a/src/main.rs\n+++ b/src/main.rs\n...",
        "last_local_commit": "a1b2c3d4...",
        "origin_commit": "a1b2c3d4..."
      }
    ],
    "untracked": [],
    "is_behind": false
  },
  "remotes": [
    {
      "name": "origin",
      "url": "https://github.com/owner/repo.git",
      "provider": "GitHub",
      "branches": null,
      "default_branch": null
    }
  ],
  "worktrees": {
    "feat/my-feature": {
      "branch": "feat/my-feature",
      "filepath": "/path/to/worktrees/feat-my-feature",
      "sha": "b2c3d4e5f6a1...",
      "dirty": false,
      "ahead": 3,
      "behind": 0,
      "base_branch": "main",
      "has_conflicts": false,
      "merged": false,
      "changed_files": 0,
      "is_current": false
    }
  },
  "config": {
    "user_name": "Ken Snyder",
    "user_email": "ken@example.com"
  },
  "tracking": [
    {
      "remote": "origin",
      "ahead": 2,
      "behind": 0
    }
  ],
  "file_changes": [
    {
      "path": "src/main.rs",
      "status": "Staged",
      "action": "Modified",
      "lines_added": 5,
      "lines_removed": 2
    }
  ]
}
```

Key notes on the JSON schema:

- `is_behind` — omitted unless `--refresh-remotes` was used; serializes as `false` when not behind any remote, or as an array of remote names when behind one or more
- `remotes[].branches` — omitted unless `--refresh-remotes` was used
- `remotes[].default_branch` — omitted unless `--refresh-remotes` was used
- `recent[].remotes` — omitted unless `--refresh-remotes` was used
- `worktrees` — keyed by branch name; empty object `{}` when no linked worktrees exist. In the default (non-`--refresh-remotes`) mode, only the **current** worktree is fully characterized: every other worktree reports `ahead`, `behind`, `merged`, `dirty`, `changed_files`, and `has_conflicts` as `null` because those probes are skipped for performance. The keys are always present, and a `0` or `false` is always a real answer. They become `null` in three independent groups: `ahead`/`behind`/`merged` when either branch has no commit, `dirty`/`changed_files` when the checkout was not examined, and `has_conflicts` as described under [Merge conflicts](#merge-conflicts). A worktree can thus have counts without a prediction. Use `--refresh-remotes` (full detail) to compute them for all worktrees. `is_current` marks the worktree the process is running from (absent — and thus `false` for all entries — when run from the main worktree).
- `base_repo_root` — only present when `in_worktree` is `true`
- `current_worktree` — the directory name of the linked worktree you are in; omitted in the main worktree
- With `--worktree`, everything describes the selected worktree except the facts about where you are: `in_worktree`, `base_repo_root`, `current_worktree`, and `worktrees[].is_current`. From the main worktree, `--worktree login` thus gives `login`'s `repo_root` with `"in_worktree": false`. `current_branch` is `null` when the selected worktree is detached.
- `file_changes[].status` — one of `"Staged"`, `"Modified"`, `"Both"`, `"Untracked"`
- `file_changes[].action` — one of `"Created"`, `"Modified"`, `"Deleted"`

When `-p`/`--package` and/or `--package-area` are used, `recent` commits, `file_changes`, `status.dirty`, `status.untracked`, and the derived counts are all filtered to the resolved path prefix before serialization. `--branch` and `--worktree` apply to JSON exactly as they do to text.

JSON carries no commit links and does no link work, so it stays fast: `recent[]` has no URL or containment field. A script that needs links or remote containment for recent commits uses `sniff repo recent-commits --json`. Stdout is always one JSON value; with `--perf`, the performance report is embedded in it as `performance`, and a human-readable copy goes to stderr.

## Plain Output (`--plain`)

Adding `--plain` strips all ANSI escape codes (colors, bold, OSC8 hyperlinks) from text output. Useful for piping or logging. Because the hyperlinks would be stripped, `--plain` also skips the commit-link lookup.
