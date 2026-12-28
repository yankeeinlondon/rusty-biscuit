# Release readiness and authorization

This page covers how a release is cleared to publish. It explains how the
client decides that a version has passing evidence everywhere it must, how
it pins that evidence before any tag exists, how a crashed or half-finished
release is recovered, and the JSON documents and exit codes that a
publication executor (the program that creates tags and GitHub Releases)
reads. Read it before you call the release API, write an executor, or read
`rb/releases/` or `rb/release-results/` from another module.

Some background terms:

- A **cell** is one `{package, environment, gate}` unit of planned work,
  for example `alpha / macos-latest / L1`. The four **environments** are
  `ubuntu-latest`, `macos-latest`, `windows-latest`, and `wsl2-ubuntu`.
- A **resolved plan** is the planner's list of cells. Release readiness reads
  the **canonical all-environment plan**: the plan for every environment, not
  the subset one pull request ran.
- A **candidate** is one package version to publish: package `alpha`,
  version `1.0.0`, tag `alpha-v1.0.0`, and the tag of its previous release, if
  it had one.
- **Main evidence** is the evidence under the bucket's `main/` scope; see
  [Promotion](promotion.md) for how it gets there and
  [Qualification](qualification.md) for how one cell's evidence is decided.
- A **batch** is every candidate of one request. One batch shares one head
  commit and one manifest.

The release App first prepares a draft at the proven main commit **H**.
The named readiness plan selects the candidate packages' cells on every
environment. The accepted PR creates **A**. For a reviewed release,
`release authorize --accepted-plan accepted-plan.json` consumes the
planner's conforming H-to-A comparison, verifies the immutable proposal,
and rechecks the guard. Readiness still runs at H. The tag and Release use A.

## What you can do

| Task | Library | CLI |
|---|---|---|
| Decide readiness (read-only) | `EvidenceClient::release_ready` | `evidence-client release ready` |
| Pin evidence and authorize | `EvidenceClient::authorize_release` | `evidence-client release authorize` |
| Record what the forge shows of a tag | `EvidenceClient::record_publication` | `evidence-client release record-result` |
| Recover: record every prepared batch's tags and classify each batch | `EvidenceClient::reconcile_publication` | `evidence-client release reconcile` |
| Prove a published tag for binary distribution (read-only) | `EvidenceClient::distribution_proof` | `evidence-client release distribution-proof` |
| Decide whether a pull request or `main` commit is the release App's recorded draft (read-only) | `release::comparison::compare` | `evidence-client release comparison` |
| Record or read a draft's immutable provenance | `ReleaseProposal::put` / `ReleaseProposal::get` | `evidence-client release proposal-put` / `proposal-get` |
| Authorize, publish, and record in order | `EvidenceClient::publish_release` with a `ReleaseExecutor` | (the Python executor) |
| Store a resolved plan by digest | `storage::plans::put_plan` | `evidence-client plan put <file>` |
| List what a manifest keeps alive | `release::manifest_citations` | |

```rust
let request = ReleaseRequest::from_documents(
    RepositoryContext::rusty_biscuit(),
    &request_bytes, "release-request.json",
    plan_bytes, "plan.json",
)?;
let report = client.release_ready(&request).await?;       // reads only
let prepared = client.authorize_release(&request).await?;  // pins, then authorizes
if prepared.is_authorized() {
    // create tags and Releases at prepared.head, then:
    client.record_publication("alpha-v1.0.0").await?;
}
```

The `just release-ready <request> <plan>` recipe in this area runs the
readiness command against this checkout.

## The flow

Nothing outside the bucket is written until the evidence is pinned and the
authorization is verified. The executor creates tags only after
`authorize` returns `authorized`.

```mermaid
sequenceDiagram
    participant X as Executor
    participant C as evidence-client
    participant S as R2 bucket
    participant G as GitHub
    X->>C: release authorize (request, plan)
    C->>G: main's tip, tags, Releases
    C->>S: GET each required cell's main record
    Note over C: readiness: every cell passes?
    C->>S: HEAD every consulted record (unchanged?)
    C->>S: create plan, record snapshots, pin pages
    C->>G: main's tip again
    C->>S: HEAD every consulted record again
    C->>S: create releases/<tag>.json for every tag
    C-->>X: release_authorization (authorized)
    X->>G: create tag and Release
    X->>C: release record-result --tag
    C->>G: tag target, Release
    C->>S: append release-results/<tag>.json
```

## Readiness

Readiness answers one question: does every required cell of every candidate
package have passing main evidence at the head? It uses only what it is
given (the request, the plan bytes, and the store); it reads nothing from
GitHub. It lists `main/`'s indexes to find each cell's record
([how](qualification.md#how-evaluation-finds-evidence)), and every record is
verified on read.

Each cell gets one state; the worst state of a package's cells on an
environment is that row's state.

| State | Meaning |
|---|---|
| `pass` | The current main record holds a passing observation at the head's inputs. |
| `missing` | No qualifying evidence: nothing recorded, a legacy receipt, or a lint or check that was never proven. |
| `gap` | The plan marks the cell a capability gap. A gap never counts. |
| `fail` | The evidence shows a failure. |
| `conflict` | The record holds both a pass and a failure. |
| `unavailable` | The store could not answer, or a record could not be read again. |

The verdict is `ready` only when every cell passes and every candidate
package has at least one required cell on each of the four environments.
The rules, each proven in `lib/tests/l1/release.rs`:

- **An empty request is a no-op.** No candidates gives `nothing-to-release`
  and reads nothing.
- **An environment with no required cells is not ready.** A candidate with
  no plan cell on, say, `wsl2-ubuntu` gets a row with
  `no_required_cells: true`; the release did not prove that environment.
- **Each planned lint needs its own proof.** Linux, macOS, and Windows each
  have a `lint` cell, and one system's lint never stands for another's. A lint passes only through its command proof (status and
  completion artifacts) at the exact head.
- **A dependent's compile proof stays inside its check cell.** A `check`
  cell that compiles unchanged consumers passes only with a command proof of
  exactly those dependents at the exact head; readiness adds no cells for
  the consumers.
- **Narrowed evidence never stands in for a full cell.** A full cell looks up
  only its full input key.
- **A legacy receipt never counts.** It has no record to pin.
- **An outage is not ready.** Readiness completes with every cell
  `unavailable` and an `unavailable` reason.

If a consulted record changes while readiness reads it, readiness starts
again, at most three rounds, and then reports the outage.

## Authorization

`authorize` turns a ready request into a prepared release, or explains why
not. Its outcome is one of:

| Outcome | Meaning | Writes |
|---|---|---|
| `authorized` | Publication may proceed at `head`. | Plan, pins, manifests (or none, on a recheck) |
| `nothing-to-release` | The request has no candidates. | None |
| `not-ready` | Readiness is not `ready`. | None |
| `main-advanced` | Main's tip is not the head. | None, or pins only (no manifest) |
| `stale-prepared-release` | A prepared release exists, no tag yet, and main moved on. | None |
| `refused` | The forge disagrees with the request or a manifest. | None |

An `authorized` outcome carries a `basis`:

| Basis | When |
|---|---|
| `fresh` | No manifest existed; this call pinned and created it. |
| `rechecked` | The manifest exists, no tag exists, main's tip is still the head, and every consulted record is unchanged. |
| `reevaluated` | As `rechecked`, but a consulted record changed and readiness at the same head still passed. The manifest is not edited. |
| `recovery` | At least one batch tag exists at the head. Main's tip is not consulted. |

A fresh authorization runs these steps, in order, and stops at the first
that fails:

1. Refuse when any candidate's tag or Release already exists
   (`unauthorized-tag`), or main's tip is not the head (`main-advanced`).
2. Check each candidate's previous tag exists and is an ancestor of the
   head.
3. Run readiness; `not-ready` stops here, with nothing written.
4. HEAD every consulted record; a change starts a new round.
5. Store the plan under its digest, copy each cited record's exact bytes to
   `releases/<lead tag>/<package>/<environment>/<gate>/<inputs>/<sha256>.json`
   (`<sha256>` is the digest of those bytes), and write the pin pages. A failed write stops the call with an error; no
   manifest exists, so no executor may proceed.
6. Read main's tip and HEAD every consulted record again. A moved tip is
   `main-advanced` (the pins stay); a changed record starts a new round,
   which pins the record's new bytes under their own digest beside the old
   snapshot, which stays.
7. Create the initial manifest for every batch tag. A reviewed release
   stores an immutable attempt and conditionally selects it under the
   lead tag before returning authorization.
8. Check the plan the manifest cites is still stored, and put it back if a
   retention sweep deleted it as unreferenced in the meantime
   ([retention.md](retention.md#deleting-safely-while-writers-run)), before
   reporting the authorization.

After three rounds of changing records the call fails `Unavailable`.

Snapshots, verdicts, and attempts are create-only. The lead tag's
selector can move to a new attempt before any tag exists. Each attempt
retains the exact plan, guarded comparison, record revision keys, and
independent byte digests.

### Recovery

A release can stop between any two steps: the runner dies, the network
drops, or one tag of a batch is created and the next is not. Rerunning
`authorize` with the same request recovers it:

- **Some tags exist.** The basis is `recovery`. The manifest's head is used,
  whatever main's tip is now. A tag at the head with its Release is
  `complete`; a tag at the head without its Release is `recover`; a missing
  tag is `new`. The executor publishes `new` and `recover` candidates only.
- **No tag exists and main moved.** The outcome is
  `stale-prepared-release`, every candidate is `stale`, and nothing is
  written. The version is never reassigned to a later head; release a new
  version instead.
- **A manifest is missing at one tag** (the crash hit step 7). The identical
  bytes are created there.

A tag at another commit (`tag-conflict`), a draft Release
(`draft-release`), or a Release whose tag is missing
(`release-without-tag`) is `refused` with that candidate in `conflict`.

### Publication results

`record_publication(tag)` reads what GitHub shows of an authorized tag and
appends one entry to `release-results/<tag>.json`:

- no tag yet: `not-published`, nothing written;
- tag at the head, no Release: `tagged`;
- tag at the head with its Release: `published`;
- anything else: `conflict`, nothing written.

A rerun that sees the same state as the last entry writes nothing. A
concurrent writer's entry is kept: the append is a conditional write
retried up to five times.

## The client's own first release

The client cannot authorize the release that ships it, so
`evidence-client-cli-v0.1.0` is the one release published without it. A
one-time manual workflow, `evidence-client-bootstrap.yml`, publishes that
tag alone while Git notes are still the evidence authority: it checks the
client's cells in the canonical release plan with the Git-note verifier
(`local_evidence.py verify --cells`), stores a `client_bootstrap_certificate`
before the tag exists, and then tags and releases the client with the same
per-package release-plz step that `release_path.py publish` uses. It never
runs `evidence-client`, writes nothing to the bucket, and refuses once any
`evidence-client-cli` tag exists.

No `release_manifest` or `publication_result` exists for that tag, so
`release distribution-proof --tag evidence-client-cli-v0.1.0` reports
`absent`; binary distribution proves that one tag from the bootstrap
certificate instead. Every later client release is authorized like any other
package. The workflow is removed at cutover. The step-by-step procedure is in
[Bootstrapping the evidence client](../../docs/distribution.md#bootstrapping-the-evidence-client).

## Release comparison

CI must tell a Release PR (the release App's draft, possibly edited by the
author) from an ordinary change, and must prove that the draft it is
looking at is the one the App opened at the proven base H. `release
comparison` answers that from three sources only: the live pull request and
`main` as GitHub reports them now, the draft's immutable `release-proposal`
record in the bucket, and the commits in a local Git repository. A branch
name, pull request body, label, or event payload proves nothing. The command
only reads; it never writes to the bucket, Git refs, or GitHub.

```sh
# a pull request event: the event head and the pull request number
evidence-client release comparison --event pull_request --head <sha> --pr 123 --repo . --output json
# a push to main: the admitted commit; its pull request comes from GitHub
evidence-client release comparison --event push --head <sha> --repo . --output json
```

It reads `RELEASE_APP_BOT_LOGIN` (the App's bot login, including its
`[bot]` suffix), GitHub at `GITHUB_API_URL` with `GITHUB_TOKEN` or
`GH_TOKEN`, and the store configuration (`EVIDENCE_R2_READ_*` is enough).

### The answer

Stdout holds exactly one JSON document, and the exit status is 0 for every
outcome. Exit 2 (empty stdout) is reserved for arguments the command cannot
run with: `--head` that is not 40 lowercase hex digits, `--event
pull_request` without `--pr`, `--event push` with `--pr`, or a `--repo`
that is not a Git repository.

```json
{"schema_version": 1, "head": "<sha>", "outcome": "verified", "reason": "verified", "pr": 123,
 "base": "<H>", "base_tree": "<H's tree>", "head_tree": "<head's tree>", "packages": ["alpha", "beta"]}
```

The document has no other keys, and absent fields are omitted (never
`null`). `head` is always the `--head` given. `verified` carries every field
above; `packages` is the record's sorted package names. An `unavailable`
answer about an identified pull request keeps `pr`, and `ordinary` has
neither `pr` nor the comparison fields:

```json
{"schema_version": 1, "head": "<sha>", "outcome": "unavailable", "reason": "stale-base", "pr": 123}
{"schema_version": 1, "head": "<sha>", "outcome": "ordinary", "reason": "ordinary-change"}
```

| `outcome` | `reason` | Meaning |
|---|---|---|
| `ordinary` | `ordinary-change` | no pull request involved is authored by the App |
| `verified` | `verified` | the App's recorded draft, with current base and matching topology |
| `unavailable` | `record-missing` | an App pull request with no proposal record |
| `unavailable` | `record-invalid` | the record does not validate, or names another repository or pull request |
| `unavailable` | `association-mismatch` | the App pull request, its record, and the event do not belong together |
| `unavailable` | `stale-base` | the draft no longer sits on the recorded base, or the commit is not on `main` above it |
| `unavailable` | `tree-mismatch` | what landed is not what the pull request proposed |
| `unavailable` | `comparison-unavailable` | the answer is unknown: GitHub, the store, or Git could not answer, or `RELEASE_APP_BOT_LOGIN` is unset |

Every `unavailable` answer also prints a one-line `warning:` on stderr
saying why.

### Who counts as the App

A pull request is the App's only when its author has the configured login,
the numeric account ID GitHub reports for that login (`GET /users/<login>`),
and account type `Bot`. A matching login with another ID, or a user account
with the bot's login, is an ordinary change.

Once a pull request is the App's, it is a release attempt, and it never
falls back to `ordinary`. An App pull request based on a branch other than
`main`, or whose base or head repository is not this repository, is
`association-mismatch`; a retargeted base cannot escape the checks.

### Pull request events

```mermaid
flowchart TD
    A["GET /pulls/n"] --> B{"App-authored?"}
    B -->|no| O["ordinary"]
    B -->|yes| C{"base main, canonical repos,<br/>open, live head = --head?"}
    C -->|no| M["association-mismatch"]
    C -->|yes| R["read rb/release-proposals/n.json<br/>(retry after 2, 4, 8 s while missing)"]
    R -->|missing| RM["record-missing"]
    R -->|malformed or foreign| RI["record-invalid"]
    R --> D{"record's bot ID, branch,<br/>and H's tree match?"}
    D -->|no| M
    D -->|yes| E{"head descends from H,<br/>main's tip = H, PR base = H?"}
    E -->|no| SB["stale-base"]
    E -->|yes| V["verified"]
```

The App opens its draft before it writes the record, so the first read of a
missing record is retried three times, after 2, 4, and 8 seconds. A draft
whose record write failed stays `record-missing` after the retries. A storage
error is never read as a missing record and is not retried.

Example: the author force-pushes the draft and CI runs for the old head.
The live head differs from `--head`, so the answer is
`association-mismatch`. When `main` moves past H, every draft based on H
answers `stale-base` and the App recalculates.

### Push events

For a push to `main`, the admitted commit A is `--head`. The command asks
GitHub which pull requests contain A (`GET /commits/<A>/pulls`, every
page), keeps the ones the App authored, and reads each one live. With none
the push is `ordinary`. Otherwise exactly one of them must be merged with
merge commit A (`association-mismatch` otherwise), and the record checks
above apply, without retries. Then:

- A must be on current `main`'s first-parent chain, with H strictly below
  it on that chain (`stale-base` otherwise). A later commit never inherits
  the answer: only the run for A itself can verify, because GitHub's merge
  commit for the pull request is A.
- The tree of the pull request's final head must equal A's tree
  (`tree-mismatch` otherwise).
- The whole landed range H..A must match the pull request
  (`tree-mismatch` otherwise), in one of three shapes:

| How it landed | A's parents | Requirement |
|---|---|---|
| merge commit | H, then the pull request head | none beyond the trees above |
| squash, or a one-commit draft | H | none beyond the trees above |
| linear rebase | the previous rebased commit | the first-parent commits after H up to A and the pull request's commits after H have the same count, each has exactly one parent, and their trees are equal pair by pair |

Checking every commit of the range means an unrelated change cannot ride
in between H and A as if it were part of the release edit.

When the pull request's head is not in the repository's objects (a push
checkout holds only `main`), the command runs `git fetch --no-tags origin
refs/pull/<n>/head` in `--repo` with prompts disabled. If it is still
absent, the answer is `comparison-unavailable`.

## Object layout

| Key | Content | Written |
|---|---|---|
| `rb/plans/sha256/<sha256>` | the resolved plan bytes | create-only |
| `rb/releases/<lead tag>/<package>/<environment>/<gate>/<inputs>/<sha256>.json` | a record snapshot: the exact cell record bytes a pass rests on, named by their SHA-256 | create-only |
| `rb/releases/<lead tag>/pins/<sha256>.json` | a `pin` page | create-only |
| `rb/maintenance/pages/<sha256>.json` | an inventory page of consulted versions | create-only |
| `rb/releases/<tag>.json` | the batch's `release_manifest`, identical at every tag | create-only |
| `rb/release-proposals/<pr>.json` | the App draft's immutable provenance | create-only |
| `rb/release-guards/<sha256>.json` | the exact guard verdict | create-only |
| `rb/release-attempts/<lead tag>/<sha256>.json` | a reviewed release authorization attempt | create-only |
| `rb/release-attempts/<lead tag>/selected.json` | the selected attempt for every tag in the batch | conditional write |
| `rb/release-results/<tag>.json` | a `publication_result` | conditional append |

The **lead tag** is the batch's first tag in sort order. Snapshots and pin
pages live only under it, so a recovery finds them from any tag's manifest.
Tags are encoded as key segments: `.` becomes `%2E`.

## Documents

Every document is canonical JSON with `kind` and `schema_version` (all
version 1). Readers refuse unknown fields, duplicate keys, and `null` where a
field is optional (an optional field is omitted, never `null`). The field
rules are in [Input validation](input-validation.md#release-documents).

### `release_request` (input)

```json
{
  "kind": "release_request", "schema_version": 1,
  "repository_id": 1131837348,
  "head": "<40-hex commit>",
  "candidates": [
    {"package": "alpha", "version": "1.0.0", "tag": "alpha-v1.0.0", "previous_tag": "alpha-v0.9.0"}
  ]
}
```

- `candidates` is sorted by package, one per package, and may be empty.
- `tag` must be `<package>-v<version>`. `previous_tag` is omitted for a
  first release; otherwise it is an earlier `<package>-v*` tag.

### `release_readiness` (output of `release ready`)

```json
{
  "kind": "release_readiness", "schema_version": 1,
  "repository_id": 1131837348,
  "verdict": "ready",
  "head": "<commit>", "tree": "<tree>",
  "plan": {"sha256": "<hex>", "bytes": 1234},
  "policy_digest": "<hex>",
  "rounds": 1,
  "candidates": [{"package": "alpha", "version": "1.0.0", "tag": "alpha-v1.0.0"}],
  "environments": [
    {"package": "alpha", "environment": "macos-latest", "state": "pass", "cells": 1, "no_required_cells": false}
  ],
  "cells": [
    {"package": "alpha", "environment": "macos-latest", "gate": "L1", "state": "pass", "reasons": [],
     "evidence": {"observation": "<hex>", "index": "rb/main/...", "index_etag": "\"...\"",
                  "record": {"sha256": "<hex>", "bytes": 2048}, "blobs": [{"sha256": "<hex>", "bytes": 24}]}}
  ],
  "consulted": [{"key": "rb/main/...", "etag": "\"...\""}],
  "unavailable": "why, only on an outage"
}
```

`verdict` is `ready`, `not-ready`, or `nothing-to-release`. `tree` is absent
for an empty request; `etag` is absent for a consulted key that did not
exist. Each reason starts with a code and a colon, for example
`capability-gap: ...`, `legacy-receipt: ...`, or `record-unavailable: ...`.

### `release_authorization` (output of `release authorize`)

This is the document the executor acts on.

```json
{
  "kind": "release_authorization", "schema_version": 1,
  "repository_id": 1131837348,
  "outcome": "authorized",
  "basis": "fresh",
  "head": "<commit every tag must point at>",
  "main_tip": "<commit>",
  "manifest": {"sha256": "<hex>", "bytes": 900},
  "candidates": [
    {"package": "alpha", "version": "1.0.0", "tag": "alpha-v1.0.0",
     "previous_tag": "alpha-v0.9.0", "previous_target": "<commit>", "state": "new"}
  ],
  "reasons": []
}
```

- `outcome` is one of the six outcomes above; `basis` is present exactly when
  it is `authorized`, and then `manifest` is required.
- `reasons` is empty exactly when the outcome is `authorized` or
  `nothing-to-release`. Each starts with a code: `not-ready`,
  `main-advanced`, `stale-prepared-release`, `unauthorized-tag`,
  `batch-mismatch`, `tag-conflict`, `draft-release`, `release-without-tag`,
  `previous-tag-missing`, or `previous-tag-not-ancestor`.
- `state` is `new`, `recover`, `complete`, `prepared` (not ready, still
  untagged), `stale`, or `conflict`. Publish only `new` and `recover`, at
  `head`, and in the listed order.
- `main_tip` is absent when it was not read (an empty request, or a
  recovery).

### `release_manifest` (stored at `rb/releases/<tag>.json`)

```json
{
  "kind": "release_manifest", "schema_version": 1,
  "repository_id": 1131837348,
  "head": "<commit>", "tree": "<tree>",
  "batch": [{"package": "alpha", "version": "1.0.0", "tag": "alpha-v1.0.0",
             "previous_tag": "alpha-v0.9.0", "previous_target": "<commit>"}],
  "lead_tag": "alpha-v1.0.0",
  "plan": {"sha256": "<hex>", "bytes": 1234},
  "policy_digest": "<hex>",
  "required_cells": 4,
  "pins": [{"sha256": "<hex>", "bytes": 700, "entries": 4}],
  "consulted": [{"sha256": "<hex>", "bytes": 300, "entries": 4}],
  "authorization": {"main_head": "<commit>", "time": 1800000000, "rounds": 1}
}
```

- `batch` is sorted by tag, one per package; `lead_tag` is its first tag.
- `previous_target` is present exactly when `previous_tag` is.
- `required_cells` equals the sum of the pin pages' `entries`, and
  `authorization.main_head` equals `head`.

A reviewed release (one authorized with `--accepted-plan`) writes version 2,
which adds one field. Its `head` is the accepted commit A, and `approval`
names what was compared with it:

```json
"approval": {"pr": 123, "base": "<H>", "base_tree": "<H's tree>",
             "guard": {"sha256": "<hex>", "bytes": 1400}}
```

`base` is the tested commit H whose evidence the pins hold, and `guard`
names the exact guard verdict stored at `rb/release-guards/<sha256>.json`.
On recovery the executor runs the guard again from `approval.base` to the
manifest's head and refuses when it no longer conforms. A manifest without
`approval` is version 1, and readers accept both.

### `pin` (a pin page)

```json
{
  "kind": "pin", "schema_version": 1,
  "pins": [
    {"cell": {"package": "alpha", "environment": "macos-latest", "gate": "L1"},
     "observation": "<hex>",
     "index": "rb/main/alpha/macos-latest/L1/<inputs>.json", "index_etag": "\"...\"",
     "snapshot": "rb/releases/alpha-v1%2E0%2E0/alpha/macos-latest/L1/<inputs>/<sha256>.json",
     "record": {"sha256": "<hex>", "bytes": 2048},
     "blobs": [{"sha256": "<hex>", "bytes": 24}]}
  ]
}
```

Pins are sorted by cell and a page is never empty. A manifest names each
page by digest, length, and entry count, and a reader verifies all three.

### `publication_result` (stored at `rb/release-results/<tag>.json`)

```json
{
  "kind": "publication_result", "schema_version": 1,
  "repository_id": 1131837348,
  "tag": "alpha-v1.0.0", "head": "<commit>",
  "manifest": {"sha256": "<hex>", "bytes": 900},
  "entries": [
    {"state": "tagged", "tag_target": "<commit>", "time": 1800000000},
    {"state": "published", "tag_target": "<commit>", "release_id": 900, "time": 1800000060}
  ]
}
```

Entries are in time order, `tag_target` always equals `head`, and
`release_id` is present exactly when the state is `published`.

### `publication_record` (output of `release record-result`)

```json
{
  "kind": "publication_record", "schema_version": 1,
  "tag": "alpha-v1.0.0",
  "state": "published",
  "appended": true,
  "reasons": [],
  "result": { "kind": "publication_result", "...": "..." }
}
```

`state` is `not-published`, `tagged`, `published`, or `conflict`; `result`
is absent when nothing is recorded.

### `release_reconciliation` (output of `release reconcile`)

The nightly and dispatch recovery runs ask, for the request's candidates,
which prepared batches still need publication. Every tag of each batch is
recorded as `release record-result` would record it; nothing is tagged.

```json
{
  "kind": "release_reconciliation", "schema_version": 1, "repository_id": 1131837348,
  "consistent": false,
  "main_tip": "<sha>",
  "batches": [
    {"lead_tag": "alpha-v1.0.0", "head": "<sha>", "manifest": {"sha256": "<hex>", "bytes": 2048},
     "state": "partial",
     "tags": [
       {"tag": "alpha-v1.0.0", "state": "published", "appended": false, "reasons": []},
       {"tag": "beta-v1.1.0", "state": "not-published", "appended": false, "reasons": []}
     ]}
  ],
  "unprepared": ["gamma-v0.3.0"]
}
```

| Batch `state` | Meaning | What runs next |
|---|---|---|
| `complete` | every tag and Release exists at the authorized head | nothing |
| `partial` | some tag exists, not all Releases do | `release_path.py publish`, which recovers the batch at its authorized head whatever main's tip is |
| `prepared` | no tag yet, and the authorized head is still main's tip | `release_path.py publish` |
| `stale-prepared-release` | no tag, and main moved on | nothing can: the version is retained and never reassigned; release a new version |
| `conflict` | a tag elsewhere, a draft, or a Release without its tag | an operator |

`unprepared` lists candidates no manifest names: they were never
authorized. `consistent` is true only when every batch is `complete` and
nothing is unprepared.

### `distribution_proof` (output of `release distribution-proof`)

`scripts/ci/distribution.py` reads this before it builds or uploads a
published release's binaries. It is read-only.

```json
{
  "kind": "distribution_proof", "schema_version": 1, "repository_id": 1131837348,
  "tag": "alpha-v1.0.0",
  "state": "proven",
  "proof": {"kind": "r2-authorization", "tag": "alpha-v1.0.0", "head": "<sha>",
            "manifest": {"sha256": "<hex>", "bytes": 2048}, "release_id": 77},
  "reasons": []
}
```

| `state` | Meaning |
|---|---|
| `proven` | the tag's immutable manifest exists and validates, its authorized head is the commit the tag peels to, and a published Release exists; `proof` is set |
| `absent` | no prepared manifest names the tag (`no-manifest`): no R2 authorization exists |
| `unpublished` | the manifest exists, and the tag (`tag-missing`) or its Release (`release-missing`) does not |
| `conflict` | the tag points elsewhere, the Release is a draft, or a Release has no tag |

`proof` is `null` unless the state is `proven`. A stored manifest that does
not validate is an error (exit 7), never `absent`.

### `release-proposal` (stored at `rb/release-proposals/<pr>.json`)

The release App writes this once, when it opens a draft, with the writer
credential (`release proposal-put`). It records where the draft came from;
proposed versions are left out so the author can still edit them. If the
write fails, the draft has no record: every comparison of it answers
`record-missing`, so it can never be published. A rerun of the release job
at the same H closes it and opens a recorded replacement; a later main tip
closes it as stale (see
[How the draft is kept current](../../docs/releases.md#how-the-draft-is-kept-current)).

```json
{
  "kind": "release-proposal", "schema_version": 1,
  "repository_id": 1131837348, "repository": "yankeeinlondon/rusty-biscuit",
  "pr": 123, "base": "<H>", "base_tree": "<H's tree>", "initial_head": "<first draft commit>",
  "branch": "release-plz-<H>-<run_id>-<run_attempt>", "bot_id": 4242,
  "packages": ["alpha", "beta"]
}
```

- `branch` is the bare branch name (no `refs/heads/`). It is
  `release-plz-` followed by the full 40-digit `base`, then the workflow run
  ID and run attempt, each a positive integer without a leading zero:
  `release-plz-<H>-1234-1` is valid; `release-plz-<H>-01-1`,
  `release-plz-<H>-1`, or a branch naming another commit is not.
- `packages` is non-empty, sorted, and distinct; `initial_head` differs from
  `base`.
- The record is create-only. Writing it again with identical bytes succeeds
  (so a lost response can be retried); any other bytes are an integrity
  conflict and the stored record is kept.
- A record that does not validate, or that names another repository or pull
  request than its key, is refused on read, never treated as absent.

### `plan put` output

```json
{"sha256": "<hex>", "bytes": 1234, "key": "rb/plans/sha256/<hex>"}
```

## The CLI

Every command takes `--output` (default `terminal`; `json` for a script)
and `--width`. Human output goes to stdout; with a data target stdout holds
exactly one JSON value and stderr stays empty.

```sh
evidence-client release ready --request request.json --plan plan.json [--repo .]
evidence-client release authorize --request request.json --plan plan.json --accepted-plan accepted-plan.json [--repo .]
evidence-client release record-result --tag alpha-v1.0.0 [--repo .]
evidence-client release reconcile --request request.json --plan plan.json [--repo .]
evidence-client release distribution-proof --tag alpha-v1.0.0 [--repo .]
evidence-client release prepared --tag alpha-v1.0.0 [--repo .]
evidence-client release proposal-get --pr 123
evidence-client release proposal-put proposal.json
evidence-client release comparison --event pull_request|push --head <sha> [--pr 123] [--repo .]
evidence-client plan put plan.json
```

The store configuration comes from `EVIDENCE_R2_*` (writer), or
`EVIDENCE_R2_READ_*` (reader, enough for `release ready`), or the host file;
see [Recording](recording.md). `authorize`, `record-result`, `reconcile`,
and `distribution-proof` read GitHub at `GITHUB_API_URL` (default
`https://api.github.com`) with `GITHUB_TOKEN` or `GH_TOKEN`; a token with
write access is needed to see draft Releases. `reconcile` writes
publication results, so it refuses the read-only credential with exit 2.

The `authorize` and `proposal-put` routes require the writer credential
and live canonical main authority. Readiness and the proposal, prepared
manifest, and distribution readers are read-only, and so is `comparison`,
which exits 0 for every outcome and 2 only for invalid arguments (see
[Release comparison](#release-comparison)).

| Exit | `release ready` | `release authorize` | `release record-result` | `release reconcile` | `release distribution-proof` | `plan put` |
|---|---|---|---|---|---|---|
| 0 | completed, ready or not | `authorized` or `nothing-to-release` | `tagged` or `published` | `consistent` | `proven` | stored |
| 1 | | any other outcome | `not-published` or `conflict` | a batch or candidate needs publication or an operator | `absent`, `unpublished`, or `conflict` | |
| 2 | invalid input or arguments | same | same | same, or a read-only credential | same, or no storage configured | same |
| 6 | a document of another version | same | same | same | same | same |
| 7 | outage (the document is still printed) | store or GitHub unavailable, or an integrity conflict | same | same | same, or a stored manifest that does not validate | same |

On exit 2 stdout is empty and the message is on stderr. On exit 6 or 7 with
a data target, stdout holds `{"error": {"exit_code": N, "message": "..."}}`.

## Retention

A manifest keeps alive its plan, its pin pages, its consulted pages, every
snapshot its pins name, and every blob those pins and snapshots cite.
`release::manifest_citations` reads the pin pages and returns that set; it
returns `Err(reason)` when a pin page is absent or does not verify, so a
caller keeps everything instead of guessing. A retention sweep reads every
manifest this way and cancels deletion while one does not validate; see
[Retention](retention.md#release-and-promotion-documents).

## Limitations

- `publish_release` stops the batch at the first executor error. Rerunning
  it is the recovery.
