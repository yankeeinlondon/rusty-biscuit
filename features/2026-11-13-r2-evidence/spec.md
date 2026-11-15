---
kind: feature
name: r2-evidence
date: 2026-11-13
status: draft-spec
next_spec: 2026-11-06-rust-evidence-client
related:
  - 2026-10-26-next-gen-pipeline
  - 2026-11-06-merge-triggered-os-runs
  - 2026-10-27-release-process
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
  reviewed_by: string -> the agent and model used in the spec review
  reviewed_on: date -> the date the spec was reviewed
  review_iterations: number -> the number of implementation reviews have taken place in the review/fix cycle
  clarified: boolean -> indicates whether the specification was built -- _in part_ -- with the 'clarify.md' prompt
  implemented: boolean -> indicates whether this spec's plan has been implemented
  implemented_by: string -> the agent who implemented the plan
reviewed: false
implemented: false
needs_rulings: true
rulings:
  - id: publish-means-release
    decided_by: Ken Snyder
    decided_on: 2026-11-13
    decision: >-
      "Publish" in step 7 of the flow means tag and release directly: when
      every OS is proven at the current main commit, the post-merge workflow
      runs the release (tags, GitHub Releases, binary distribution) with no
      intermediate release pull request.
  - id: keep-post-merge-queue
    decided_by: Ken Snyder
    decided_on: 2026-11-13
    decision: >-
      A newer merge does not cancel an active post-merge run. The
      post-merge-queue ruling of 2026-11-06-merge-triggered-os-runs stands
      (one active, one pending, pending replaced by the newest head); only a
      run whose head is still main's tip may publish.
  - id: scheduling-stays-in-merge-triggered-os-runs
    decided_by: Ken Snyder
    decided_on: 2026-11-13
    decision: >-
      This spec owns evidence storage, keys, promotion, expiry, the publish
      check, tokens, cutover, and retirement. The nightly-to-merge scheduling
      move stays specified by 2026-11-06-merge-triggered-os-runs; this spec
      records what that spec must change.
---

# Evidence in R2, computed by hosts and CI

## Why

`2026-10-26-next-gen-pipeline` built a Cloudflare Worker with a D1 database in
front of an R2 bucket. Deployed on the Free plan, it cannot ingest a real
observation collection (114 observations) or finalize a report larger than
256 KiB inside Free's 10 ms per-request CPU budget. The author's intent was
always object storage only. The `r2-only-evidence` ruling in that spec
retires the Worker and D1 and does not upgrade the account.

Nothing is lost by moving computation off Cloudflare. Every machine that
writes evidence already has the repository, Git objects, and the canonical
plan, which is everything needed to validate a record and to compute its
identity. The developer's host is the most powerful machine in the loop.

## Outcome

- One private R2 bucket is the only evidence authority. Git notes under
  `refs/notes/ci-local/<environment>` are no longer read or written.
- The Rust evidence client (`evidence-client`, from
  `2026-11-06-rust-evidence-client`) validates, canonicalizes, writes, reads,
  promotes, and expires evidence. It talks to R2's S3-compatible API
  directly. There is no Worker, no D1, no HTTP API of our own, and no
  Cloudflare compute.
- Evidence is keyed by **what was tested**, not when. Deciding whether a cell
  is proven at a commit is a point lookup.
- Windows and WSL2 run after each merge to `main` (scheduled by
  `2026-11-06-merge-triggered-os-runs`). When every OS is proven at main's
  current commit, the same workflow releases.
- `tools/evidence-store` and its Cloudflare Worker, D1 databases, and
  development buckets are deleted.
- The account stays on Cloudflare's Free plan.

## The flow

```mermaid
flowchart TD
    H[Developer host pushes a PR branch] -->|runs its own OS| HW[Write host evidence<br/>prs/N or branches/B]
    HW --> PR[PR CI: Linux + macOS<br/>minus cells the host proved]
    PR -->|writes| PW[prs/N records]
    PW --> G{ci-gate green<br/>and approved?}
    G -->|no| H
    G -->|merge| M[Post-merge run on main<br/>admitted head = main tip]
    M --> P[Promote PR records whose inputs<br/>match the admitted head into main/]
    P --> W[Windows + WSL2 run cells<br/>with no qualifying main/ record]
    W --> WW[Write main/ records;<br/>supersede older main/ records]
    WW --> C{Head still main tip and every<br/>release-scope cell passes on 4 OSes?}
    C -->|no| X[Report what is missing or failing;<br/>fix forward]
    C -->|yes| R[release-plz release:<br/>tags, GitHub Releases, binaries]
    R --> RC[Pin cited records under releases/]
    S[Test rig: just ci-seed] -.->|Windows/WSL2 ahead of merge| HW
```

1. **Host.** The pre-push hook runs the host's own OS cells and writes them
   to the change's prefix. The host does as much as it can; it is the fastest
   machine involved.
2. **Pull request.** CI runs Linux and macOS. A cell the host already proved
   at the same inputs is reused, so a macOS host leaves CI only Linux to run.
3. **All evidence is written to R2** as each cell finishes, by whichever
   machine produced it.
4. **Redundant records expire**: a newer main record for a cell supersedes the
   old one, and a change's whole prefix is removed when its pull request
   closes.
5. **Merge** starts the post-merge run for Windows and WSL2, scoped to the
   affected packages and admitted through the post-merge queue.
6. **Windows and WSL2** write main records and expire the ones they supersede.
   A test rig (`just ci-seed`) may already have written them, leaving nothing
   to run.
7. **Publish check.** If the run's head is still main's tip and every cell in
   the release scope passes on all four environments, the workflow releases.

Windows and WSL2 failures still never gate a merge (`ci-gate` is unchanged).
They block releasing and are fixed forward.

## Identity: what a record proves

A **cell** stays `{package, environment, gate}`. A record adds the **inputs**
the cell was tested against:

| Key part | Value | Source |
|---|---|---|
| `package` | Cargo package name, never an area | plan |
| `environment` | `ubuntu-latest`, `macos-latest`, `windows-latest`, `wsl2-ubuntu` | collection context |
| `gate` | `lint`, `check`, `L1`, `L2`, `browser` | plan |
| `inputs` | the cell's existing `gate_input_identity` | evidence contract (`docs/cicd/evidence.md`) |

`gate_input_identity` already exists in every receipt cell. It hashes the
`git ls-tree` entries of the package's declared input closure plus the Just
recipes the gate executes, and the verifier already recomputes it before
reusing a result from another commit. No new identity is invented. Two
commits with unchanged inputs produce the same key, which is why PR evidence
carries to the merge commit and why a docs-only merge needs no new test.

Two cases do not have a content identity today and keep their exact-tree
meaning:

- **No declared input closure.** The current code falls back to a constant
  `package/gate` identity, which would collide across commits. Such a cell is
  keyed `tree-{tree}` and reuses only on the exact tree.
- **Narrowed test-input cells** (an L1 `test_filter`): keyed under
  `narrowed/{filter-digest}/tree-{tree}`, matching today's rule (same filter,
  exact tree, any host; see `docs/cicd/test-inputs.md`).

The key alone authorizes nothing. Features, backends, build identity,
completion, and proof stay compatibility conditions inside the record, and the
reader checks them, as today.

## Object layout

One bucket, `rusty-biscuit-evidence`, private, Standard storage class.
Every key starts with a repository segment so a second repository could share
the bucket without colliding.

```text
rb/
  main/{package}/{environment}/{gate}/{inputs}.json          cell record (authoritative for main)
  main/{package}/{environment}/{gate}/latest.json            pointer to main's current record
  prs/{number}/{package}/{environment}/{gate}/{inputs}.json  cell record for an open PR
  branches/{branch-digest}/{package}/…/{inputs}.json         host writes before a PR exists
  superseded/{yyyy-mm-dd}/main/…/{inputs}.json               14-day grace copies
  releases/{tag}.json                                        release manifest
  releases/{tag}/…/{inputs}.json                             records a release cites
  anchors/{environment}.json                                 post-merge coverage boundary
  legacy/{environment}/{tree}.json                           imported version-1 receipts
  blobs/sha256/{digest}                                      reports, expected-test listings,
                                                             completion records (immutable)
```

- **Cell record** (new document, `cell_record` version 1): the cell key, its
  inputs, and the cell's observations, each carried byte-for-byte as an
  existing version-3 observation together with its collection context
  (environment, head, tree, producer). Observation IDs, retry links, and
  canonical bytes do not change. Report and proof references point at blobs
  by SHA-256 digest. A record stays small (a few KiB).
- **Blobs** are content-addressed, so a report is uploaded once and shared by
  the PR record, the promoted main record, and any release copy. Promotion
  never copies bytes.
- **`latest.json`** names the record that is current for main and the head
  that produced it. Readers do not need it (they look up by inputs); writers
  use it to find what a new main record supersedes without listing.

## Write rules

Every write goes through `evidence-client`, which validates the record against
the evidence contract (shape, canonical identity, retry graph, counts, proof)
before sending it. R2 evaluates conditional headers on `PutObject`
atomically, which gives three kinds of write:

| Write | R2 condition | On `412 Precondition Failed` |
|---|---|---|
| Blob | `If-None-Match: *` | Already present; verify the digest of the existing object once, then succeed |
| New cell record | `If-None-Match: *` | Someone wrote the same cell and inputs first; fall through to append |
| Append to a record (retry, second producer, conflicting outcome) | `If-Match: <etag>` | Re-read, re-merge, retry (bounded) |

Order is always blobs first, record second, pointer last, so a record never
references missing bytes and a pointer never names a missing record.

**Appending.** A second observation for the same cell and inputs is merged
into the record, not written beside it. An identical observation (same ID and
bytes) is a no-op. A different observation under an existing ID is a
conflict and the write fails visibly. Within a record, the existing
resolution rules decide the outcome: valid retry links and ancestry, never
timestamps or write order. A pass and an unlinked failure at the same inputs
remain a conflict, so the cell executes again.

**Fork pull requests** receive no R2 token (GitHub withholds secrets), so
they neither read nor write evidence and run their full plan, as today.

## Pull-request isolation and promotion

PR evidence lives under `prs/{number}/` and is invisible to main's readers.
A PR's CI reads, in order, `main/`, then `prs/{number}/`, then
`branches/{branch-digest}/`. The hook writes to `prs/{number}/` when the
branch already has a pull request, and otherwise to
`branches/{branch-digest}/` (the digest of the branch name, so names never
appear raw in keys), because the first push happens before the PR exists.

**Promotion** happens in the post-merge run, before Windows and WSL2 plan:

1. For the admitted head *H*, list the pull requests merged since the
   previous admitted head (GitHub API; usually one, more when the queue
   replaced a pending run).
2. For each affected cell, compute its inputs at *H*.
3. Look up that key in each merged PR's prefix (and its branch prefix). Copy
   the record into `main/` with the conditional-write rules above (a `GET`
   then a conditional `PUT`; R2's `CopyObject` has no destination condition).
4. Records whose inputs no longer match *H* are not promoted: main moved on
   and they prove nothing about it.

Because keys are inputs, squash, merge, and rebase merges all promote the
same way.

## Supersession and expiry

The retention ruling `storage-budget-and-retention` in
`2026-10-26-next-gen-pipeline` still governs: keep the latest qualifying pass
per cell, every unresolved failure or conflict, and everything a release
cites; prune the rest 14 days after it is superseded.

```mermaid
stateDiagram-v2
    [*] --> Current: written or promoted to main/, latest.json points here
    Current --> Current: retry or another producer appends (If-Match)
    Current --> Grace: a newer main record for the cell advances latest.json
    Grace --> [*]: lifecycle rule deletes after 14 days
    Current --> Pinned: a release cites it
    Grace --> Pinned: a release cites it
    Pinned --> [*]: never (manual decision only)
```

- **Advancing a pointer.** After writing a main record, the writer reads
  `latest.json`. It replaces it (`If-Match`) only when the pointer's head is
  an ancestor of, or equal to, the new record's head. It then copies the old
  record to `superseded/{today}/…` and deletes the original. A delayed write
  from an older head never moves the pointer backward; its record goes
  straight to `superseded/`.
- **Failures are retained by construction.** A failing record at main's
  current inputs is the pointer's target until a valid retry passes at the
  same inputs or a newer head changes the inputs. Nothing deletes it earlier.
- **Lifecycle rules** (prefix plus age; R2 removes objects typically within
  24 hours of expiry):

  | Prefix | Expire after | Why |
  |---|---|---|
  | `rb/superseded/` | 14 days | the retention grace period |
  | `rb/prs/` | 45 days | backstop for a missed close cleanup |
  | `rb/branches/` | 45 days | branches that never became a PR |

  R2 lifecycle rules match by object age, not by PR state, so "removed after a
  PR closes" is an explicit step: a `pull_request: closed` job deletes
  `prs/{number}/` and the branch prefix after merge promotion has run (for a
  merged PR) or immediately (for a closed one). The age rule only catches
  misses. A PR open longer than 45 days loses its older evidence and reruns
  it; nothing incorrect is accepted.
- **Blob collection.** A blob is deleted when no record under `main/`,
  `prs/`, `branches/`, `superseded/`, `releases/`, or `legacy/` references it
  and it is older than one day (so an in-flight writer's blob, written before
  its record, is never collected). The post-merge run performs this sweep at
  most once a day by listing the record prefixes and blobs. Listing is the
  only listing the design needs.
- Retained evidence is never evicted to stay under a limit. Reaching a limit
  raises an alert for an operator decision (see Budget).

## Concurrency and merge races

| Situation | What happens |
|---|---|
| Host and PR CI write the same cell and inputs | First write creates; the second appends with `If-Match` |
| Two open PRs touch the same package | Separate prefixes; no interaction until merge |
| Two merges land close together | The post-merge queue keeps one active run and one pending run for the newest head (ruling `keep-post-merge-queue`). The pending run promotes from every PR merged since the last admitted head |
| An older post-merge run finishes after a newer merge | Its records are written; pointer advancement refuses to move backward; it does not publish because its head is no longer main's tip |
| A rig and CI write the same Windows cell | Same as host and CI: create or append |
| A writer loses its response | Retrying the same blobs and record is idempotent |
| Two writers race on `latest.json` | `If-Match` lets one win; the loser re-reads and re-decides by ancestry |

## Coverage anchors

`2026-11-06-merge-triggered-os-runs` carries coverage forward per environment
from a verified anchor commit. The anchor moves from Git notes and workflow
artifacts to `anchors/{environment}.json`, advanced with `If-Match` only to a
descendant head and only when that environment's planned coverage at the head
completed. Selection still comes from the canonical planner. Within the
selection, a cell executes only when no qualifying record exists at its
inputs.

## The publish check

Runs as the last job of the post-merge workflow, after Windows and WSL2
finish, and on `workflow_dispatch` (for example after `just ci-seed` writes
evidence the run did not see). The nightly recovery run in
`2026-11-06-merge-triggered-os-runs` runs it as well.

1. **Release scope.** Packages whose manifest version at head *H* has no
   `{package}-v{version}` tag, plus the consumers the planner reports as
   affected by them (ruling `release-evidence-scope` in
   `2026-10-27-release-process`). An empty scope ends the job: there is
   nothing to release.
2. **Required cells.** The canonical planner's required cells for those
   packages on all four environments. Linux-only lint stays Linux-only.
3. **Lookup.** Compute each cell's inputs at *H* and `GET` its main record.
   No listing and no history query.
4. **Verify on read.** Re-run the same contract validation the writer ran,
   recompute the inputs, check the referenced blobs exist and match their
   digests, and resolve the record's observations. Only a qualifying pass
   counts. An accepted capability gap does not count for release (ruling
   `release-gaps`). An unreadable record or bucket outage means "not ready",
   never ready.
5. **Still current.** Re-read `main` and stop unless *H* is still its tip.
6. **Release.** Run `release-plz release` at *H*: tags and GitHub Releases;
   `distribute-binaries.yml` attaches binaries on `release: published` as
   today.
7. **Pin.** Write `releases/{tag}.json` listing every cited record and copy
   those records under `releases/{tag}/`, so retention keeps them.

The job always writes a readiness summary (passed, failed, conflicting,
missing, gap, unavailable per package and environment) to the run summary,
whether or not it releases.

**Where versions come from.** With no release pull request, release-plz's
proposal job no longer bumps versions or writes changelogs. Version and
changelog edits arrive in an ordinary pull request (the local release
preparation in `2026-10-27-release-process` produces it), which is reviewed
and merged like any other change. The publish check then releases whatever
untagged versions main carries once every OS proves them. That release-prep
pull request needs no extra tests when the parsed-diff guard shows it only
changed release files (ruling `release-edit-reuse`).

## Tokens and trust

The trust model equals today's Git notes: anyone holding a write token can
write evidence, and every reader validates what it reads. R2 API tokens are
scoped to one bucket, not to prefixes.

| Holder | Token | Where it lives |
|---|---|---|
| GitHub Actions (same-repository PRs, `main`, dispatch) | Object Read & Write, this bucket | repository secret `EVIDENCE_R2_*`, exposed only to the jobs that read or write evidence |
| Each developer host and test rig | Object Read & Write, this bucket, one token per host | the host's OS keychain or a `0600` file under `~/.rusty-biscuit/`; never the repository or shell history |
| Read-only consumers (failure reports, readiness inspection) | Object Read only | repository secret |
| Operator (bucket, lifecycle rules, token rotation) | Cloudflare dashboard / API | the author |

- Each host token is individually revocable; revoking one does not rewrite
  past evidence.
- No OIDC: verifying a GitHub identity needs compute on Cloudflare.
- Untrusted code never sees a token: fork PRs get no secrets, and
  `pull_request_target` is not used for evidence.
- The client writes `main/`, `anchors/`, and `releases/` only from the
  post-merge workflow or a rig pinned to a commit reachable from
  `origin/main`. This is a client rule, not an R2 permission; validation on
  read is the guard against a misbehaving writer.

## Budget (Cloudflare Free)

Confirmed 2026-11-13 from Cloudflare's R2 pricing page: the free tier
includes 10 GB-month of Standard storage, 1 million Class A and 10 million
Class B operations per month, and free egress. `PutObject`, `CopyObject`, and
`ListObjects` are Class A; `GetObject` and `HeadObject` are Class B;
`DeleteObject` is free. The free tier does not cover Infrequent Access
storage, so the bucket stays Standard. The page does not say how lifecycle
deletions are billed; they are counted below as Class A to be safe.

Volumes come from the 2026-11-11 inventory in `2026-10-26-next-gen-pipeline`
(2,974 observations; 63 per day on average, 387 on the busiest day; 211
observed cells).

| Resource | Estimate | Free allowance | Share |
|---|---|---|---|
| Storage under retention | 3.4 GB (latest pass and unresolved failure per cell, twice for PR copies, plus 14 days of superseded bytes, at p95 sizes) | 10 GB-month | 34% |
| Class A: evidence writes | about 1,900 observations/month × (3 blobs + record + pointer + promotion + supersession copy ≈ 8) ≈ 15 k | | |
| Class A: blob sweep listings | ≤ 1 sweep/day × about 30 list pages ≈ 1 k | | |
| Class A: lifecycle expirations (assumed billable) | ≤ objects written ≈ 4 k | | |
| Class A total | about 20 k/month | 1 M/month | 2% |
| Class B: lookups and verify-on-read | about 1,000 required cells × 2 reads × 300 runs ≈ 600 k | 10 M/month | 6% |

The bucket never needs a paid plan at these volumes. The client tracks its
own monthly operation counts per run, and the post-merge workflow raises an
alert (a failing, non-gating job) at 70% of any allowance. Nothing upgrades
the account automatically.

## Cutover from Git notes

R2 replaces Git notes in one step. There is no period with two authorities.

1. Create the production bucket, lifecycle rules, and tokens.
2. Pause note publishers (hook, rigs, CI).
3. Import from the notes, with the client, each cell's latest qualifying pass
   at main's tip and every unresolved failure or conflict, as main records
   with their original observation IDs and bytes. Upload the report bytes
   that are still retrievable; a record whose reports have expired is
   imported for its failure history but cannot qualify as a pass. Import
   version-1 receipts as exact-tree `legacy/` records (see decisions below).
   Open PRs are not imported; their CI reruns what it needs.
4. Compare the Rust verifier's decisions against the Python verifier on the
   same pinned plans (parity, per `2026-11-06-rust-evidence-client`).
5. Switch every reader and writer to R2 together; stop writing and reading
   per-environment notes. Leave the note refs in place as history; do not
   delete them. `refs/notes/ci-local/scope` stays until
   `2026-11-06-rust-ci-planner` moves it.

Rollback is an explicit change: export R2 records written after cutover back
to notes before restoring the old readers, or failures recorded only in R2
would disappear.

## Retiring the evidence store

Done as the last phase of this spec's plan, after the client is cut over and
only with the author's go-ahead at that time.

- Delete `tools/evidence-store/` (Worker, migrations, HTTP API and OpenAPI
  contract, Free CPU checker, operator CLIs, tests and fixtures), its
  `pnpm-workspace.yaml` entry and `pnpm-lock.yaml` section, root `justfile`
  recipes, `.gitattributes` entries, and `.github/workflows/evidence-store-demo.yml`.
- Port before deleting: contract validation, the canonical JSON and identity
  rules (with their frozen parity fixtures), the version-2 receipt adapter,
  and retention decisions move into `evidence-client`.
- Delete Cloudflare resources: the `evidence-store-development` and
  `evidence-store-restore-test` Workers and D1 databases, their rate-limit
  namespaces, their R2 buckets, and the scoped tokens used only by them.
- Replace `docs/cicd/evidence-store.md` with an R2 evidence page; update
  `docs/cicd/evidence.md`, `docs/dependencies.md`,
  `.claude/skills/rust-devops/ci-cd.md`, and `scripts/ci/test_evidence_index.py`.

## What dependent specs must change

Frontmatter already points at this spec; bodies change after it is approved.

| Spec | Must change |
|---|---|
| `2026-11-06-rust-evidence-client` | Replace the Worker API transport with direct R2 (S3 API) access using the write rules here; drop snapshots, watermarks, cursors, pagination, the change feed, and the API's legacy-receipt endpoint in favor of point lookups and `legacy/` objects; drop OIDC and service-side verifier roles for bucket tokens; move contract validation, canonicalization, and retention ("retention certify") into the client; candidate discovery becomes key lookup rather than a walk of up to 500 annotated ancestors, while resolution within a record keeps ancestry and retry links; the ruling `evidence-store-retention-before-producers` is satisfied by this spec's supersession rules rather than a deployed retention verifier. Its depends-on moves from `2026-10-26-next-gen-pipeline` to this spec. |
| `2026-11-06-any-host-evidence` | Producer authorization becomes "holds a bucket token" plus validation on read, not authenticated store roles. "Durably retrievable reports" means blobs in R2. Its re-evaluate-against-a-fresh-snapshot rule becomes re-reading the record (ETag) before publishing a decision. The PR flow (host proves its OS, CI runs the rest) is this spec's flow. |
| `2026-11-06-merge-triggered-os-runs` | Keep the queue (ruling `keep-post-merge-queue`). Add promotion as the first post-merge step. Anchors move to `anchors/{environment}.json`. The nightly stays only as recovery and also runs the publish check. Pending-run replacement must promote from every PR merged since the previous admitted head. |
| `2026-10-27-release-process` | Largest change. The evidence-triggered draft release pull request is replaced by direct release from the publish check (ruling `publish-means-release`); the `release-plz-pr` job is retired; version and changelog edits come from an ordinary release-prep pull request. The change-feed trigger and `retention certify --release-pins` become the publish check and `releases/{tag}` pins. Its "nightly remains authoritative" prerequisite is obsolete. `just release-ready` reuses the publish check's read path. |
| `2026-11-06-os-failure-reports` | The change feed and store snapshots no longer exist. Trigger reconciliation from post-merge and recovery run completion; evaluate main's tip by point lookups; use the read-only token. |
| `2026-11-06-rust-ci-planner` | Its plan-record extension to the Worker API cannot exist. Store immutable plans as content-addressed objects (`plans/sha256/{digest}`) through the client, or keep them as workflow artifacts; decide in that spec. Nightly-selection wording becomes post-merge selection. |
| `2026-10-22-spec-dependency-gate` | "Exercised on native Windows by the nightly" becomes "by the post-merge run". |
| `2026-10-06-archive-guard-full-tree` | Its nightly-policy discrepancy note describes the old schedule; restate in terms of the post-merge run when that fix is next touched. |

`2026-10-26-change-detection` and `2026-11-06-python-retirement` need no
change: neither depends on the HTTP API or the nightly.

## Delivery outline

The plan will order this work in phases; this is the expected shape.

1. **Bucket and contract.** Production bucket, lifecycle rules, tokens;
   `cell_record` v1 in `schemas/ci-evidence.yaml` and
   `docs/cicd/schema-versions.md`.
2. **Client storage layer** (inside `2026-11-06-rust-evidence-client`):
   conditional writes, append, promotion, supersession, blob sweep, publish
   check read path, all tested against a local S3-compatible fake.
3. **Workflows.** Promotion and PR-close cleanup jobs; publish check job;
   release-plz-pr retirement (with `2026-10-27-release-process`).
4. **Cutover** from notes, as above.
5. **Retirement** of `tools/evidence-store` and its Cloudflare resources.
6. **Docs and repository rules**: `docs/cicd/`, `CLAUDE.md` CI sections,
   rust-devops and os skills.

## Acceptance

- A host push writes host-OS records; PR CI skips exactly those cells.
- A merge promotes matching PR records; Windows and WSL2 run only cells
  without qualifying main records; a rig-seeded cell is not rerun.
- Duplicate writes are no-ops; conflicting writes fail visibly; concurrent
  appends converge; a delayed older head never moves `latest.json` backward.
- Superseded records disappear after the grace period; unresolved failures
  and release-cited records do not; unreferenced blobs are swept, referenced
  ones are not.
- The publish check releases only at main's tip with qualifying passes on all
  four environments for the release scope; a gap, failure, conflict, missing
  record, or outage blocks it with a reason.
- No production code reads or writes per-environment notes; no Cloudflare
  Worker or D1 resource remains; the account is on the Free plan.
- Tests use the `rust-testing` skill, nextest, and a local S3 fake; ordinary
  tests need no live credentials. One focused live check against the
  production bucket proves the conditional-write semantics.

## Decisions for review

Made while writing this spec, beyond the handoff's approved design. Each is
a recommendation; the author may overturn any.

1. **Inputs component is `gate_input_identity`**; cells without a declared
   input closure and narrowed cells are keyed by exact tree.
2. **Content-addressed blobs** shared across PR, main, and release records,
   so promotion copies only small records.
3. **A new `cell_record` document** wraps unchanged version-3 observations
   and their collection context, rather than storing per-commit collections.
4. **`latest.json` pointer per main cell** so supersession needs no listing.
5. **Supersession moves records to `superseded/`** with a 14-day lifecycle
   rule, implementing the retention grace period, instead of deleting
   immediately as the handoff wrote.
6. **Pre-PR host evidence goes to `branches/{branch-digest}/`**, read
   alongside `prs/{number}/`, because the hook runs before a PR exists.
7. **PR cleanup is an explicit `pull_request: closed` job** with a 45-day
   lifecycle backstop, because R2 lifecycle rules cannot see PR state.
8. **Direct release needs versions from ordinary PRs**: `release-plz-pr` is
   retired and the release-prep PR carries version and changelog edits.
9. **Release scope** is untagged manifest versions at the head plus affected
   consumers.
10. **Version-1 receipts survive as `legacy/{environment}/{tree}.json`**,
    preserving exact-tree reuse (matching the evidence client plan's choice).
11. **A new bucket** (`rusty-biscuit-evidence`) rather than reusing
    `evidence-store-development`, which is deleted with the Worker.
12. **Publish check also runs on dispatch and in the nightly recovery run**,
    so a rig finishing after the post-merge run does not leave a release
    waiting for the next merge.
13. **Alerting at 70%** of any free allowance, computed by the client.

## Open Questions

### Should a host write evidence before the PR exists, or wait for it?

Decision 6 above recommends writing to a branch prefix. The alternative is
for the hook to create or find the pull request first (it can call `gh`),
which removes the branch prefix but makes every push depend on GitHub's API
and on a PR existing. Recommend the branch prefix: pushes stay offline-safe
and the cost is one extra point lookup per cell in PR CI.
