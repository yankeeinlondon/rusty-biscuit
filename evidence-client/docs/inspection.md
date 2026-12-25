# Inspecting local evidence

`evidence-client inspect` (what `just ci-evidence` shows) answers "what has
this host recorded, and what has not reached the bucket yet?". It only
reads: the local evidence directory, and Git to name each commit.

```sh
evidence-client inspect              # a table
evidence-client inspect --limit 5    # the five most recent runs
evidence-client inspect --json       # the document below
```

## Where it looks

The evidence directory is `BISCUIT_CI_EVIDENCE_DIR` with surrounding
whitespace removed, or `~/.rusty-biscuit/ci-evidence` when that is empty,
exactly as the pre-push hook resolves it. Inside it:

```text
<root>/
  <head sha>/<environment>/manifest.jsonl    one retained run per commit and environment
  pending-upload/rb/<bundle id>/              recorded but not yet acknowledged by the store
```

`--repo` (default `.`) is the clone whose history names the commits. When
it cannot be opened, every commit is listed as unknown.

## Runs

Each `<head sha>/` directory is one run. Its environments are the
subdirectories holding a `manifest.jsonl`, in name order. Each manifest line
that is a JSON object is one cell; a torn or invalid line is skipped.

| Field | Counted as |
| --- | --- |
| `cells` | manifest lines that are objects |
| `failed` | lines whose `exit_code` is present and not 0 (`0`, `0.0`, and `false` are 0) |
| `missing_reports` | lines whose `report_present` is exactly `false` |
| `duration_s` | the sum of each line's `duration_s` as an integer; a value that is not a number counts as 0 |

A run's `result` is `empty` (no environment has a manifest), `fail` (a cell
failed), `partial` (nothing failed but a report is missing), or `pass`. A
failure outranks a missing report.

Runs are listed most recently recorded first: a run's `recorded` time is its
newest manifest's modification time, or the directory's own when it has
none.

For a commit this clone has, the run carries its `subject` (the message's
first paragraph), `commit_date` (strict ISO 8601, `Z` for UTC), and
`branch`: the nearest local or remote-tracking branch, relative when the
commit is behind the tip (`feat/listing~1`, `main~3^2~1`), with a leading
`origin/` removed. A commit the clone lacks, or one no branch reaches, is
still listed with `null` for what Git cannot say.

## Pending uploads

Each bundle under `pending-upload/rb/` is a recording the store has not
fully acknowledged (see `recording.md`): its scope, source ref, head and
tree, and each target cell with its input key and whether the store
acknowledged it. Nothing is created when the directory is absent, and the
`pending-upload` directory is never listed as a run.

## The `--json` document

`--json` prints the document `scripts/ci/evidence_index.py --json` printed,
with the same members in the same order and two-space indentation, plus
`pending`:

```json
{
  "root": "/home/me/.rusty-biscuit/ci-evidence",
  "runs": [
    {
      "sha": "ebd83fe873213ae2dcd4b95b4056d568299a63fb",
      "path": "/home/me/.rusty-biscuit/ci-evidence/ebd83fe873213ae2dcd4b95b4056d568299a63fb",
      "environments": [
        {"environment": "macos-latest", "cells": 2, "failed": 0, "missing_reports": 0, "duration_s": 60, "recorded": 1767225600.0}
      ],
      "recorded": 1767225600.0,
      "branch": "feat/listing",
      "subject": "second commit",
      "commit_date": "2026-01-01T00:00:00Z",
      "cells": 2,
      "failed": 0,
      "duration_s": 60,
      "result": "pass"
    }
  ],
  "pending": [
    {"bundle": "<sha256>", "path": "…", "scope": "main", "ref": "refs/heads/main", "head": "<sha>", "tree": "<sha>",
     "targets": [{"package": "sniff", "environment": "macos-latest", "gate": "L1", "inputs": "tree-<sha>", "acknowledged": false}]}
  ]
}
```

(Nested objects are shown on one line here for brevity; the command
indents every level.) When a pending bundle cannot be read, `pending` is
empty and `pending_error` says why; the runs are still listed.

Without `--json`, the same listing is a table in the `--output` target
(`terminal`, `plain`, `json`, …), with times in UTC.

## From Rust

```rust
use evidence_client::inspection;

let root = inspection::evidence_root(|name| std::env::var(name).ok(), std::env::home_dir().as_deref()).unwrap();
let git = evidence_client::git_inputs::GixObjects::open(std::path::Path::new(".")).ok();
let runs = inspection::collect(&root, git.as_ref().map(|git| git as &dyn inspection::CommitHistory));
let pending = inspection::pending(&root, &evidence_client::RepositoryContext::rusty_biscuit());
println!("{}", inspection::indented_text(&inspection::listing_json(&root, &runs, &pending)));
```

## Where it differs from `evidence_index.py`

- `pending-upload/` is not listed as a run, and `pending` is new.
- Only directory names that are full lowercase commit IDs are looked up in
  Git.
- A manifest line with a duplicate key is skipped; one whose `duration_s`
  is not a number counts 0 instead of stopping the listing. A manifest that
  cannot be read, or is over 64 MiB, counts no cells instead of stopping it.
- The human table shows times in UTC rather than the host's zone, and
  leaves wrapping to the output target.
