---
kind: feature
name: r2-evidence
date: 2026-11-13
status: draft-spec
next_spec: 2026-11-06-any-host-evidence
related:
  - 2026-10-26-next-gen-pipeline
  - 2026-11-06-merge-triggered-os-runs
  - 2026-10-27-release-process
  - 2026-11-18-evidence-pipeline-readiness
  - 2026-11-18-frontmatter-env-include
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
reviewed_by: codex/gpt-6.1-sol
reviewed_on: 2026-11-15
review_iterations: 0
implemented: false
needs_rulings: false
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
  - id: cleanup-coordination
    decided_by: Ken Snyder
    decided_on: 2026-11-15
    decision: >-
      Immutable record revisions behind a conditionally replaced per-cell
      index, with a fail-safe blob sweep. Every append writes a new revision
      object and then replaces the cell's index with If-Match; cleanup deletes
      only revisions no index names, so no append can be lost. A blob is
      deleted only when it was unreferenced on two sweeps at least 24 hours
      apart; writers re-upload missing blobs from their pending bundles. A
      residual race leaves a record citing a missing blob, which readers treat
      as unproved: the cell reruns and failures stay visible. No maintenance
      generations and no publisher pause.
  - id: pr-protected-ingestion
    decided_by: Ken Snyder
    decided_on: 2026-11-15
    decision: >-
      No pull-request job holds an R2 write credential. PR jobs upload their
      observations and reports as workflow artifacts, as today; a protected
      workflow_run job running default-branch code verifies the originating
      run, repository, head, and artifact digests and writes them to
      prs/{number}/, never executing candidate code. PR planning jobs may hold
      an Object Read only token for reuse. Developer hosts and test rigs keep
      individually revocable per-host read-write tokens as trusted writers.
  - id: release-authorization-boundary
    decided_by: Ken Snyder
    decided_on: 2026-11-15
    decision: >-
      "Still main's tip" means main's tip at the final verified check. The
      publish job re-reads the tip and every evidence version it relies on
      immediately before the first release write, records that authorization
      with the pinned evidence, and releases exactly that head. Once a tag
      exists the authorized publication is finished or recovered even if main
      has advanced. Before each package's tag, its previous release tag must be
      an ancestor of the head. Merges are never blocked for publication.
  - id: actions-central-writer
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      GitHub Actions is the only writer of evidence to R2, because it holds
      the secrets in one place. Developer hosts and test rigs hold no bucket
      write credential: the pre-push hook, ci-seed, and cross-check record
      their cells as a submission pushed to the repository, and a protected
      ingestion job running default-branch code verifies and writes it. Git is
      the queue: an unsubmitted or uningested submission waits in the
      repository, so local pending-upload replay is not needed for writes.
      Supersedes the last sentence of pr-protected-ingestion ("Developer hosts
      and test rigs keep individually revocable per-host read-write tokens as
      trusted writers"); the rest of that ruling stands.
  - id: submission-trust-by-merge-rights
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      A submission is a short-lived branch evidence/inbox/{id}. Its submitter
      is the GitHub-authenticated actor GitHub's repository activity records
      for that push. Ingestion accepts it only if that actor may merge into
      the default branch, resolved from GitHub at ingest time (repository
      permission combined with the active rulesets on the default branch and
      their bypass actors), never from a static list and never from a commit
      signature. Granting or removing merge rights changes who is trusted
      with no change to this repository. Ingestion is never push-triggered,
      and every push-triggered workflow ignores evidence/inbox/**.
  - id: planning-reads-inbox
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      PR planning, post-merge planning, and local reuse read open inbox
      submissions as well as R2, applying ingestion's checks read-only, so a
      cell a host just proved is reused before it is ingested. A submission
      that fails those checks is not reused.
  - id: availability-not-host-roles
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      No tool, recipe, or plan step branches on which host it runs on: there
      is no operator host, host list, or rig/developer distinction. Each step
      checks what is available (a credential is present and holds the
      permissions the step needs) and acts on that, or fails naming what is
      missing. A host may read R2 when a read-only credential is available;
      without one it reuses only inbox submissions and runs the rest.
  - id: operator-work-in-actions
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      Recurring operator work (usage monitoring, the live conditional-write
      check, notes import, retention, and retirement) runs as manually
      dispatched workflows in protected environments that hold the needed
      Cloudflare token; a host with that capability may run the same command
      locally. Creating the bucket tokens and setting them as GitHub secrets
      is a one-time author task; no GitHub App is used to write secrets. The
      Cloudflare management token is account-owned and holds Workers R2
      Storage Edit, Account API Tokens Read and Write, and Account Analytics
      Read, so a capability check can read its own policies.
  - id: secrets-before-merge
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      The plan orders work so the bucket exists and its GitHub secrets are set
      before the implementation branch merges to main, the bootstrap release
      runs after that merge, and the client pin lands in a second merge. An
      empty storage variable (GitHub's value for a secret a run cannot see) is
      treated as unconfigured rather than as invalid configuration; a job that
      requires a secret fails loudly when it is absent.
  - id: retirement-token
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      Retirement uses its own short-lived, account-owned Cloudflare token in
      CLOUDFLARE_RETIREMENT_API_TOKEN, created by the author immediately
      before and revoked immediately after, and read only by the retirement
      command; the management token never carries delete rights. Every
      deletion is pinned to an exact name and identifier from a recorded
      inventory, with an explicit must-survive list. Tokens the API cannot see
      (user-owned) are revoked by the author.

  - id: release-pr-approval
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      When every release-scope cell passes on all four environments at main's
      current commit, the post-merge workflow opens a draft Release PR (version
      bumps, changelog, and release notes for the packages that changed).
      Nothing is published until the author accepts it; accepting starts
      publication with no further testing, because the commit it creates
      reuses the evidence of the commit the Release PR was built from. Edits
      to the Release PR's generated release content (versions, changelog,
      release notes) need no retest; an edit to any other source code or
      configuration file requires the normal test cycle. When another commit
      merges into main, any open draft Release PR is closed, and a new one
      opens only when the newer commit passes on all four environments.
      Supersedes publish-means-release, which was recorded without the
      author's decision; the author has always required this approval step.

  - id: release-pr-edit-scope
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      Clarifies release-pr-approval. Version changes of this repository's own
      packages (the Release PR's version bumps) never trigger retesting. A
      change to an external third-party dependency's version does require
      retesting, like any other source or configuration change.
  - id: legacy-audit-reader
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      Before reuse_validation.py is deleted, this spec ports
      legacy_audits_passed (coverage-audit job discovery for the legacy-
      wsl2-ancestor anchor fallback) to Rust beside count_audits in
      evidence-client anchors/certify.rs, or records that anchor setup
      no longer needs that fallback and removes it deliberately (ruling
      audit-job-discovery-owner of 2026-11-06-python-retirement).
  - id: release-scope-definition
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      A draft Release PR includes every package enabled in release-
      plz.toml whose files changed since its last {package}-v* tag, plus
      any enabled package that depends on one of those when release-plz
      requires it to be bumped too. This is release-plz's default
      selection; no custom logic.
  - id: tag-at-accepted-commit
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      Tags and GitHub Releases point at the accepted commit A (the
      commit created by accepting the draft Release PR), because only A
      carries the released version numbers. A is credited with the
      evidence proven at H, the commit the Release PR was built from,
      once release-guard confirms A differs from H only in generated
      release content; the release manifest records both.
  - id: release-pr-edited-beyond-release-content
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      release-guard runs as a check on the draft Release PR; any edit
      beyond generated release content (code, configuration, or a third-
      party dependency version) fails that check, and publication
      refuses the accepted commit even if it is merged. To change code,
      the author merges an ordinary pull request, which closes the open
      Release PR (ruling release-pr-approval); a fresh draft Release PR
      opens when the new commit passes on all four environments. There
      is no second testing path for Release PRs.

  - id: single-operator-environment
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      One GitHub environment, evidence-operator (deployment branches: main
      only), holds every protected evidence credential: the bucket writer
      keys (EVIDENCE_R2_*), the operator Cloudflare token
      (rusty-biscuit-operator, Workers R2 Storage Write only), the metrics
      token, and CLOUDFLARE_ACCOUNT_ID. There is no separate evidence-writer
      or evidence-monitoring environment. The admin token
      (rusty-biscuit-admin, which can create tokens) is never stored in
      GitHub. The read-only EVIDENCE_R2_READ_* keys stay repository secrets
      because pull-request jobs, which cannot enter a main-only environment,
      read them.---

# Evidence in R2, computed by hosts and CI

## Why

`2026-10-26-next-gen-pipeline` built a Cloudflare Worker with a D1 database in
front of an R2 bucket. Deployed on the Free plan, it cannot ingest a real
observation collection (114 observations) or finalize a report larger than
256 KiB inside Free's 10 ms per-request CPU budget. The author's intent was
always object storage only. The `r2-only-evidence` ruling in that spec
retires the Worker and D1 and does not upgrade the account.

Contract validation moves to the hosts and CI with the computation; it must
not be lost with the service. Every machine that writes evidence already has
the repository, Git objects, and the canonical plan, which is everything
needed to validate a record and to compute its identity. The developer's host is the most powerful machine in the loop.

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
  current commit, the same workflow opens a draft Release PR; nothing is
  published until the author accepts it (ruling `release-pr-approval`).
- `tools/evidence-store` and its Cloudflare Worker, D1 databases, and
  development buckets are deleted.
- The account stays on Cloudflare's Free plan.

## Revision of 2026-11-19

Phase 6 of this spec's plan stalled on preconditions nobody had named
(credentials stripped from the agent's environment, a Cloudflare token without
the permissions provisioning needs, no GitHub environments or secrets, and
workflows that only run from `main`). Reviewing that, the author changed how
evidence reaches R2. The rulings dated 2026-11-19 record the decisions; this
section says what they change in the body below. Where the body still
describes hosts writing to R2, these rulings win.

- **One writer.** GitHub Actions writes all evidence (ruling
  `actions-central-writer`). Hosts and rigs submit; they hold no bucket write
  credential. Every write rule below still applies, now to the ingestion job.
- **Submissions.** The pre-push hook, `ci-seed`, and `cross-check` push a
  short-lived branch `evidence/inbox/{id}` with the cells they proved.
  Ingestion verifies it (submitter may merge into the default branch, head
  and tree exist, digests match, cell keys consistent) and writes it, then
  deletes the branch (ruling `submission-trust-by-merge-rights`). The
  client-side prefix rules for `main/`, `anchors/`, and `releases/` become
  checks the ingestion job enforces.
- **Reuse before ingestion.** Planning reads open inbox submissions with the
  same checks, so nothing waits for ingestion (ruling `planning-reads-inbox`).
- **Credentials by availability.** No step branches on host identity; each
  checks what credentials are present and sufficient (ruling
  `availability-not-host-roles`). A host needs at most a read-only bucket
  credential; the per-host token issuance and host files of *Tokens and
  trust* shrink to that.
- **Operator work in Actions.** Usage monitoring, the live conditional-write
  check, notes import, retention, and retirement run as dispatched workflows;
  creating bucket tokens and setting GitHub secrets is a one-time author task
  (ruling `operator-work-in-actions`).
- **Order.** Secrets before the branch merges; bootstrap after; the pin in a
  second merge; an empty secret reads as unconfigured (ruling
  `secrets-before-merge`).
- **Retirement** uses its own short-lived token and inventory-pinned
  deletions (ruling `retirement-token`; see *Retiring the evidence store*).
- **Downstream.** `2026-11-06-rust-evidence-client` is absorbed by this spec
  and abandoned; this spec's `next_spec` is now
  `2026-11-06-any-host-evidence`.
- **Release needs the author's approval.** Ruling `release-pr-approval`
  supersedes `publish-means-release`, which was recorded without the author's
  decision; the author has always required an approval step. When every
  release-scope cell passes on all four environments at main's current
  commit, the post-merge workflow opens a **draft Release PR** (version bumps,
  changelog, and release notes for the packages that changed). Nothing is
  published until the author accepts it; accepting starts publication with
  no further testing, because the commit it creates reuses the evidence of
  the commit the Release PR was built from. Edits to the Release PR's
  generated release content need no retest; an edit to any other source code
  or configuration file requires the normal test cycle. A newer merge into
  main closes any open draft Release PR, and a new one opens when the newer
  commit passes on all four. Restated in *Outcome*, *The flow* (diagram and
  step 7), *Concurrency and merge races*, *The publish check*, the
  dependent-spec table, *Delivery outline*, *Acceptance*, and *Decisions for
  review* items 8 and 12. `2026-10-27-release-process` owns the Release PR's
  content and the `release-guard` check that it changes only generated
  release content (its ruling `restore-draft-release-pr`).
- **No nightly.** `2026-11-06-merge-triggered-os-runs` removed the scheduled
  nightly (its ruling `no-nightly`): every merge triggers the post-merge run,
  and a manually dispatched re-check of main's current commit replaces the
  nightly as recovery for a lost run. The publish check runs in that re-check
  instead of a nightly recovery run.

## The flow

```mermaid
flowchart TD
    H[Developer host pushes a PR branch] -->|runs its own OS| HW[Push submission<br/>evidence/inbox/id]
    HW --> PR[PR CI: Linux + macOS<br/>minus cells the host proved]
    HW -->|submission| I
    PR -->|artifacts| I[Protected ingestion job<br/>default-branch code]
    I -->|writes| PW[prs/N records]
    PW --> G{ci-gate green<br/>and approved?}
    G -->|no| H
    G -->|merge| M[Post-merge run on main<br/>admitted head = main tip]
    M --> P[Promote PR records whose inputs<br/>match the admitted head into main/]
    P --> W[Windows + WSL2 run cells<br/>with no qualifying main/ record]
    W --> WW[Write main/ records;<br/>classify retention separately]
    WW --> C{Head still main tip and every<br/>release-scope cell passes on 4 OSes?}
    C -->|no| X[Report what is missing or failing;<br/>fix forward]
    C -->|yes| RP[Open draft Release PR:<br/>versions, changelog, release notes]
    RP -->|newer merge to main| CL[Close the draft Release PR]
    RP -->|author accepts| A[Accepted commit reuses<br/>the evidence RP was built from]
    A -->|before publishing| RC[Pin verified record snapshots under releases/]
    R[release-plz release:<br/>tags, GitHub Releases, binaries]
    RC --> R
    S[Test rig: just ci-seed] -.->|Windows/WSL2 ahead of merge| HW
```

1. **Host.** The pre-push hook runs the host's own OS cells and submits them
   (an `evidence/inbox/{id}` branch pushed with the change); ingestion writes
   them to the change's prefix. The host does as much as it can; it is the
   fastest machine involved.
2. **Pull request.** CI runs Linux and macOS. A cell the host already proved
   at the same inputs is reused, so a macOS host leaves CI only Linux to run.
3. **All evidence is written to R2, by Actions.** Hosts and rigs submit
   through the repository; PR CI jobs upload artifacts; a protected ingestion
   job verifies both and writes them (rulings `pr-protected-ingestion`,
   `actions-central-writer`).
4. **Redundant records expire** after the retention verifier establishes
   supersession and the 14-day grace period completes. A closed PR's prefix
   becomes eligible for cleanup subject to promotion and failure retention.
5. **Merge** starts the post-merge run for Windows and WSL2, scoped to the
   affected packages and admitted through the post-merge queue.
6. **Windows and WSL2** write main records; protected maintenance handles
   eligible superseded records.
   A test rig (`just ci-seed`) may already have submitted them, leaving
   nothing to run.
7. **Publish check.** If the run's head is still main's tip and every cell in
   the release scope passes on all four environments, the workflow opens a
   draft Release PR (ruling `release-pr-approval`). Nothing is published
   until the author accepts it. Accepting starts publication with no further
   testing: the commit it creates reuses the evidence of the commit the
   Release PR was built from. A newer merge into main closes the draft
   Release PR; a new one opens when the newer commit passes on all four.

Windows and WSL2 failures still never gate a merge (`ci-gate` is unchanged).
They block the Release PR and are fixed forward.

## Identity: what a record proves

A **cell** stays `{package, environment, gate}`. A record adds the **inputs**
the cell was tested against:

| Key part | Value | Source |
|---|---|---|
| `package` | Cargo package name, never an area | plan |
| `environment` | `ubuntu-latest`, `macos-latest`, `windows-latest`, `wsl2-ubuntu` | collection context |
| `gate` | `lint`, `check`, `L1`, `L2`, `browser` | plan |
| `inputs` | the cell's existing `gate_input_identity` | evidence contract (`docs/cicd/evidence.md`) |

The [`gate_input_identity`](../../scripts/ci/local_evidence.py) function in
`repo-deps` computes the input identity carried by receipt cells. It hashes
committed Git entries for the package and its declared dependencies, plus the
gate's shared inputs and Just recipes, and the verifier already recomputes it before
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

**Lookup is candidate discovery, not a new reuse policy.** Recompute the
identity at both the original observation head and the requested head using
the requested plan's input closure. Missing Git objects or an unknown closure
make equivalence unproved. A stored digest is never accepted as that comparison.
Use `biscuit-hash` for all new hashing, including branch and filter digests;
preserve the existing canonical bytes and algorithms. SHA-256 support belongs
in `biscuit-hash`, as already planned by the Rust evidence client.

Narrowed evidence still records its actual producing environment. To preserve
its any-host exception, readers try the same narrowed key under every known
environment and attribute acceptance to the planned cell. This is a bounded
set of point reads, not a bucket scan. It cannot satisfy an ordinary full-tier
cell or establish ordinary four-environment release coverage.

The key alone authorizes nothing. Features, backends, build identity,
completion, and proof stay compatibility conditions inside the record, and the
reader checks them, as today.

## Object layout

One bucket, `rusty-biscuit-evidence`, private, Standard storage class.
Every key starts with a repository segment so a second repository could share
the bucket without colliding.

```text
rb/
  main/{package}/{environment}/{gate}/{inputs}.json          cell index: names the current revision
  revisions/{scope}/{package}/{environment}/{gate}/{inputs}/{revision}.json
                                                             immutable cell record revisions
  main/{package}/{environment}/{gate}/latest.json            pointer to main's current record
  prs/{number}/{package}/{environment}/{gate}/{inputs}.json  cell record for an open PR
  branches/{branch-digest}/{package}/…/{inputs}.json         host writes before a PR exists
  superseded/{yyyy-mm-dd}/…                                 sealed, prune-eligible snapshots only
  releases/{tag}.json                                        immutable prepared release manifest
  release-results/{tag}.json                                recoverable publication result
  releases/{tag}/…/{inputs}.json                             records a release cites
  promotions/{head}.json                                    completed promotion boundary
  anchors/{environment}.json                                 post-merge coverage boundary
  legacy/{environment}/{tree}.json                           imported version-1 receipts
  blobs/sha256/{digest}                                      reports, expected-test listings,
                                                             completion records (immutable)
```

- **Cell record** (new document, `cell_record` version 1): the cell key, its
  inputs, and observation groups preserving their original version-3
  collection context (environment, head, tree) and producer fields. Original
  observation bytes and IDs do not change. Preserve retry predecessors in
  the same collection group, including those needed only to validate history.
  Equal inputs do not make two original collections one collection: a retry
  must still name a predecessor in its original collection. Commit ancestry
  continues to order observations from different heads.
- **Attachment manifest**, inside the wrapper: maps each original report or
  proof reference to its SHA-256 blob key, byte length, and observation ID.
  Do not rewrite immutable `reports`, `proof`, or host paths to R2 URLs; that
  would change observation IDs. Verify downloaded bytes against the original
  digest, not just a digest claimed by the wrapper. No credentials appear in
  records. A blob-backed availability resolver replaces original host/artifact
  retrieval after cutover. Missing report bytes disqualify a pass; they do not
  erase a failure. Legacy imports with unavailable bytes remain inspectable.
- **Size and versions.** The 256 KiB bound on an original collection remains.
  A cell record combining collections is a separately versioned envelope, not
  a v3 collection, and cannot be assumed to stay a few KiB. Reads and merges
  enforce documented resource limits without dropping unresolved observations
  or retry predecessors. A full record produces a visible storage error and
  leaves the cell unproved; it never silently replaces its history.
  **A record revision is limited to 256 KiB of canonical bytes**, the same
  bound as a v3 collection. Measured 2026-11-15 over the 193 local note
  collections: observations average 1.5 KiB (largest 3.5 KiB), and no cell
  had more than 7 attempts in one collection. A retained record (latest pass,
  unresolved failures, their retry predecessors) is typically 10–20 KiB; the
  limit holds at least 73 maximum-size observations. Writers check the limit
  before uploading and readers refuse larger revisions. Compaction (dropping observations retention has
  released) is an ordinary append: it writes a new revision and replaces the
  index conditionally.
- **Blobs** are content-addressed, so a report is uploaded once and shared by
  the PR record, the promoted main record, and any release copy. Promotion
  copies record metadata but never duplicates report/proof blobs.
- **`latest.json`** names the record that is current for main and the head
  being certified. Original producer heads stay in observation context;
  promotion must not pretend tests ran at the merge head. The pointer is an
  optimization for maintenance, not the retention authority: it cannot express
  a retained pass and several unresolved failures at different input keys.

## Write rules

Every write goes through `evidence-client`, which validates the record against
the evidence contract (shape, canonical identity, retry graph, counts, proof)
before sending it. R2 evaluates conditional headers on `PutObject`
atomically, which gives three kinds of write. An ETag is an opaque storage
version used for conditional replacement, not a content digest. Keep its exact
quoted value. See Cloudflare's [conditional-operation contract](https://developers.cloudflare.com/r2/api/s3/conditional-operations/),
checked 2026-11-15:

| Write | R2 condition | On `412 Precondition Failed` |
|---|---|---|
| Blob | `If-None-Match: *` | Already present; verify the digest of the existing object once, then succeed |
| Record revision (new or appended) | `If-None-Match: *` on a new revision key | Revision keys are unique; a collision is a client bug |
| Cell index, first write | `If-None-Match: *` | Someone indexed the same cell and inputs first; fall through to append |
| Cell index, append (retry, second producer, conflicting outcome) | `If-Match: <etag>` | Re-read the index and its revision, re-merge, write a new revision, retry (bounded) |

A record's content never changes after it is written. An append reads the
index and the revision it names, merges, writes the result as a new revision,
then replaces the index conditionally. A writer that built on an outdated
revision loses the index race and starts again, so no append is lost and
cleanup may delete any revision no index names (ruling
`cleanup-coordination`).

Order is always blobs first, revision second, index third, pointer last. After
the index write, the writer checks that every blob it cited still exists and
re-uploads any missing one from its pending bundle.

Create an absent pointer or anchor with `If-None-Match: *`; replace an existing
one with its ETag. Bound retries for contention and transient network errors;
exhaustion is a visible unavailable result. Persist the original bundle and
bytes locally before uploading, as the evidence client's pending-upload
contract requires. An ambiguous response is reconciled by rereading and
merging the same immutable IDs; a single negative read does not establish
that an in-flight request cannot commit. Only a genuine object-not-found is
missing evidence; authorization failures, invalid JSON, unsupported versions,
and transport errors are reported separately. An outage leaves required work
scheduled, and local execution bans still apply. Failure to upload never
becomes a reusable pass or deletes local proof.

**Appending.** A second observation for the same cell and inputs is merged
into the record, not written beside it. An identical observation (same ID and
bytes) is a no-op. A different observation under an existing ID is a
conflict and the write fails visibly. Within a record, the existing
resolution rules decide the outcome: valid retry links and ancestry, never
timestamps or write order. A pass and an unlinked failure at the same inputs
remain a conflict, so the cell executes again. A rerun captures its valid
retry predecessor before execution; appending a pass after the fact does not
invent a retry link or repair an unordered conflict.

**Fork pull requests** receive no R2 token (GitHub withholds secrets), so
they neither read nor write evidence and run their full plan, as today.

## Pull-request isolation and promotion

PR evidence lives under `prs/{number}/` and is invisible to main's readers.
A PR's CI reads candidates from `main/`, `prs/{number}/`, and
`branches/{branch-digest}/`, then resolves their eligible observations together.
The lookup order is not first-pass-wins: a failure in the PR's own prefix
must not be hidden by a passing main record. Deduplicate identical observations
and preserve source contexts before resolving ancestry and retries. The hook writes to `prs/{number}/` when the
branch already has a pull request, and otherwise to
`branches/{branch-digest}/` (a digest of the canonical head repository identity and full branch ref,
so fork names and same-named branches cannot collide), because the first push
happens before the PR exists. Record the source repository, ref, head and tree
in the bundle; derive eligible branch candidates from verified PR metadata,
not a caller-supplied branch name. Encode all remaining variable key segments,
including release tags, with one unambiguous documented encoding.

Branch prefixes are the chosen default; they avoid requiring PR creation
before a first push. They do not make R2 uploads offline-safe. Offline hosts
retain pending bundles and replay them later.

**Promotion** happens in the post-merge run, before Windows and WSL2 plan:

1. For the admitted head *H*, list the pull requests merged since the
   last successfully completed promotion boundary (GitHub API, with all
   pages; usually one, more when pending work was replaced). Admission alone
   never advances that boundary. A crashed run must be retried from its last
   completed boundary, independently of environment coverage anchors.
2. For each affected cell, compute its inputs at *H*.
3. Look up that key in each merged PR's prefix (and its branch prefix). Copy
   the record into `main/` with the conditional-write rules above (a `GET`
   then a conditional `PUT`, which also handles merging an existing record).
   Cloudflare now supports destination conditions on `CopyObject`
   (`cf-copy-destination-if-match` / `-if-none-match`, in beta, and not
   atomic with the source conditions); the client
   still uses read/validate/merge/write because a conditional copy alone cannot
   merge observations. This corrects an outdated API limitation in the draft.
4. Records whose inputs no longer match *H* are not promoted: main moved on
   and they prove nothing about it. Retention still preserves unresolved history.
5. Write `promotions/{H}.json` only after every lookup/merge has completed,
   recording the previous boundary, admitted head, covered PRs, and source
   record versions. A missing candidate is unproved and stays scheduled; an
   API or storage error leaves promotion incomplete and prevents cleanup.

Promotion is an intentional extension of candidate discovery: the current
verifier walks reachable commits, while a squash or rebase can make the original
PR head unreachable from main. Preserve the original head and tree, verify the
PR actually merged into the admitted history, and compare committed inputs at
both heads before admitting its observations. Keep original ancestry/retry
resolution between candidates; promotion is not a synthetic passing observation.
Freeze these added promotion cases separately from unchanged Python/Rust parity
cases. For fork PRs without stored evidence, missing Linux/macOS evidence must
be scheduled by the canonical post-merge plan or release remains blocked; a
Windows/WSL2-only run cannot manufacture those passes.

## Supersession and expiry

The retention ruling `storage-budget-and-retention` in
`2026-10-26-next-gen-pipeline` still governs: keep the latest qualifying pass
per cell, every unresolved failure or conflict, and everything a release
cites; prune the rest 14 days after it is superseded.

**Reader's note — pointer movement is not supersession.** A newer head can
change inputs without resolving an older failure. Conversely, inputs can later
revert to an earlier value. Moving the pointer and deleting its old record
would lose both unresolved failures and useful passing evidence. Retention is
therefore computed using the verifier's observation and retry relationships,
not pointer age, commit recency alone, or object modification time.

- Keep the latest qualifying pass, all unresolved failures/conflicts and their
  validation dependencies, and every release-cited snapshot. A retained
  failure may stop blocking current coverage when inputs differ; that is not
  permission to erase its audit history.
- Advance `latest.json` conditionally only from an ancestor certification
  head to an equal or descendant certification head. Missing ancestry objects
  prevent advancement. Equal-head updates never overwrite another writer's
  observations. A delayed older write stays stored; it is not automatically
  prune-eligible. Repeated input keys are handled as an append, not as moving
  an object onto itself.
- Only snapshots proven superseded and no longer writable may enter
  `superseded/{date}/`. Start the 14-day grace period at that determination,
  not the date the original test ran. No automatic lifecycle expiry applies
  to `main/`, unresolved evidence, release pins, or mutable records.
- A closed PR is eligible for cleanup, not immediately deleted by its close
  event. Merged PRs wait for a durable promotion acknowledgment covering them;
  canceled or failed post-merge runs leave evidence intact for recovery.
  Closed-unmerged PRs retain unresolved failures and required audit history
  before their disposable data is removed. Late producer uploads must finish
  or be prevented from publishing before deletion. The post-merge/recovery maintenance path
  retries missed cleanup; no workflow waits indefinitely for another run.
- Remove the draft's unconditional 45-day `prs/` and `branches/` lifecycle
  rules: object age cannot distinguish an abandoned pass from an unresolved
  failure or an open PR awaiting promotion. Branch-only evidence uses the same
  classification before cleanup.
- R2 lifecycle expiry may delete **sealed, prune-eligible** grace copies after
  14 days; it typically completes within 24 hours of expiry, rather than at an
  exact deadline ([Cloudflare lifecycle behavior](https://developers.cloudflare.com/r2/buckets/object-lifecycles/)).
- Blob collection (ruling `cleanup-coordination`) deletes a blob only when no
  indexed revision, release snapshot, promotion boundary, or `legacy/` record
  referenced it on two complete sweeps at least 24 hours apart. Each sweep
  records its unreferenced set; the second sweep deletes only blobs still in
  it. Fail closed on partial listings or unreadable records; every scan
  consumes all listing pages. The residual race (a writer cites an old blob
  between the second sweep's listing and its delete) is accepted because it
  fails safe: the writer's post-write check re-uploads the blob, and if that
  check is lost to a crash, readers treat the missing bytes as unproved. The
  cell reruns; a failure's metadata stays visible. It never yields a false
  pass. Reports are rarely byte-identical across runs (they carry timestamps
  and durations), so the race is rare as well as harmless.
- Revision collection deletes a revision only when no cell index names it and
  the retention classification above has released it.
  Routine coverage lookup still uses point reads; maintenance, migration, and
  prefix cleanup legitimately list objects.
- Retained evidence is never evicted to stay under a limit. Reaching a limit
  raises an alert for an operator decision (see Budget).

## Concurrency and merge races

| Situation | What happens |
|---|---|
| Host and PR CI write the same cell and inputs | First write creates; the second appends with `If-Match` |
| Two open PRs touch the same package | Separate prefixes; no interaction until merge |
| Two merges land close together | The post-merge queue keeps one active run and one pending run for the newest head (ruling `keep-post-merge-queue`). The pending run promotes from every PR merged since the last completed promotion boundary |
| An older post-merge run finishes after a newer merge | Its records are written; pointer advancement refuses to move backward; it opens no Release PR because its head is no longer main's tip |
| A merge lands while a draft Release PR is open | The draft Release PR is closed; a new one opens only when the newer head passes on all four environments |
| A rig and CI write the same Windows cell | Same as host and CI: create or append |
| A writer loses its response | Retrying the same blobs and record is idempotent |
| Two writers race on `latest.json` | `If-Match` lets one win; the loser re-reads and re-decides by ancestry |

## Coverage anchors

`2026-11-06-merge-triggered-os-runs` carries coverage forward per environment
from a verified anchor commit. The anchor moves from Git notes and workflow
artifacts to `anchors/{environment}.json`, advanced with `If-Match` only to a
descendant head and only when that environment's planned coverage at the head
completed. Preserve the existing coverage-certification document, cited plan
and evidence identities, and anchor verifier; a JSON head pointer alone is
not a certification. Missing/invalid anchors use the canonical planner's
existing recovery selection and never mean an empty change range. A canceled,
partial or failing run cannot advance an anchor. Selection still comes from the canonical planner. Within the
selection, a cell executes only when no qualifying record exists at its
inputs.

## The publish check

Runs as the last job of the post-merge workflow, after Windows and WSL2
finish, and on `workflow_dispatch` (for example after `just ci-seed` writes
evidence the run did not see). The manually dispatched re-check of main's
current commit, which replaces the nightly as recovery for a lost run
(ruling `no-nightly` in `2026-11-06-merge-triggered-os-runs`), runs it as
well; there is no scheduled nightly.

Steps 1 to 4 decide readiness at head *H*. Step 5 opens a draft Release PR
and ends the job: nothing is published until the author accepts it (ruling
`release-pr-approval`). Steps 6 to 10 run only after acceptance.

1. **Release scope.** Packages that would be released from head *H*: those
   enabled in `release-plz.toml` with changes since their last
   `{package}-v{version}` tag, and enabled dependents release-plz requires to
   bump (ruling `release-scope-definition`), plus the consumers the planner reports as
   affected by them (ruling `release-evidence-scope` in
   `2026-10-27-release-process`). An empty scope ends the job: there is
   nothing to release. Reconcile incomplete prepared publications and tags
   missing their GitHub Release first; an existing tag must not hide unfinished
   publication from this scope calculation.
2. **Required cells.** The canonical planner's required cells for those
   packages on all four environments, resolved for release readiness rather
   than filtered through a PR or push event. Linux-only lint stays Linux-only.
   This does not add an all-OS PR matrix or change `ci-gate`. Preserve compile
   seams for unchanged consumers inside their owning check cell; do not invent
   result cells for consumers the planner reports but does not schedule.
   Zero required cells in an environment cannot establish four-environment
   release readiness; report that absence explicitly.
3. **Lookup.** Compute each cell's inputs at *H* and `GET` its main record.
   No listing and no history query.
4. **Verify on read.** Re-run the same contract validation the writer ran,
   recompute the inputs, check the referenced blobs exist and match their
   digests, and resolve the record's observations. Only a qualifying pass
   counts. An accepted capability gap does not count for release (ruling
   `release-gaps`). An unreadable record or bucket outage means "not ready",
   never ready.
5. **Open the draft Release PR.** If *H* is still main's tip and every
   required cell qualifies, open a draft Release PR built from *H*: version
   bumps, changelog, and release notes for the packages that changed.
   `2026-10-27-release-process` owns that content (its ruling
   `restore-draft-release-pr`). When another commit merges into main, any open
   draft Release PR is closed; a new one opens only when the newer commit
   passes on all four environments. Opening the Release PR publishes nothing.
6. **Accept.** The author accepts the Release PR, which creates the accepted
   commit *A*. Acceptance starts publication with no further testing: *A*
   reuses the evidence of *H*, the commit the Release PR was built from,
   provided `release-guard` (owned by `2026-10-27-release-process`) shows
   that *A* differs from *H* only in generated release content (versions,
   changelog, release notes). Editing that content in the Release PR needs no
   retest, and version changes of this repository's own packages never
   trigger retesting. An edit to any other source code or configuration
   file, including a third-party dependency's version, requires the normal
   test cycle (ruling `release-pr-edit-scope`); such an edit fails
   `release-guard`'s check on the Release PR and publication refuses it; the
   change goes through an ordinary pull request instead (ruling
   `release-pr-edited-beyond-release-content`). Tags point at *A* (ruling
   `tag-at-accepted-commit`).
7. **Pin before side effects.** Write immutable snapshots of the exact
   verified record bytes under `releases/{tag}/` and a manifest binding *H*,
   the accepted commit *A* and the guard verdict that credits it, the
   canonical plan and verifier policy, observation IDs, record/blob
   digests, and required cells. Never pin a later mutable record version by
   accident. Compare source ETags again before authorization; a changed record
   invalidates the decision and triggers bounded reevaluation. Failed pinning
   blocks release. A prepared manifest remains retained even if publishing
   crashes; it is not itself a claim that a release exists.
8. **Authorize.** Immediately before the first external release write,
   re-read `main` and the versions of every record the decision used; stop
   unless *A* is still the tip and nothing changed. Record this authorization
   in the prepared manifest. This is the release boundary (ruling
   `release-authorization-boundary`): main may advance afterwards without
   invalidating the release, because the tags point at *A*, which is credited
   with the evidence proven at *H*.
   Before each package's tag, require its previous `{package}-v*` tag to be
   an ancestor of *A*. Publication, dispatch and recovery share one release
   concurrency group; merges are never blocked.
9. **Release and recover.** Use the existing pinned release-plz setup and
   release App token to create tags and GitHub Releases at the accepted *A*;
   crates.io publication remains disabled. The App token matters because
   releases created with the ordinary workflow token do not trigger the
   downstream distribution workflow. Preserve the existing per-package
   inventory and recovery rules: an existing tag at another commit or
   conflicting release refuses publication; an existing tag at *A* with its
   Release missing is recovered without moving the tag. Resume partial
   multi-package publication idempotently using its prepared manifests.
   `distribute-binaries.yml` handles published Releases subject to its existing
   package/channel approvals and rollout ledger; four-OS evidence does not
   grant distribution approval or add Windows distribution targets.
10. **Record publication.** Append a separate publication result linking each
   immutable prepared manifest to the actual tag/Release. A crash after a
   GitHub write is reconciled from GitHub's inventory on rerun; do not overwrite
   the prepared evidence or treat a tag's presence as proof of completion.

The job always writes a readiness summary (passed, failed, conflicting,
missing, gap, unavailable per package and environment) to the run summary,
whether or not it opens a Release PR.

**Where versions come from.** The draft Release PR carries the version
bumps, changelog, and release notes, generated from *H* when every OS proves
it (ruling `release-pr-approval`); `2026-10-27-release-process` specifies
that content. It is the only way versions change for a release (ruling
`single-release-mechanism` in `2026-10-27-release-process`); there is no
local release command. The author's edits to the Release PR need no extra
tests when the parsed-diff guard shows it only changed
release content and its prerequisite version-pinned test repairs have landed
(ruling `release-edit-reuse`). Until then ordinary evidence rules apply; this
storage change does not create a manifest or lockfile exemption.

## Tokens and trust

Holding a bucket write token grants authority to alter or delete evidence
throughout that bucket, including release pins. Contract and digest checks
catch malformed or inconsistent records; they cannot prove that tests actually
ran or detect a well-formed fabricated pass from a credential holder. This
is an explicit trust boundary, not a protection supplied by validation.
Long-lived R2 object credentials can be scoped to the bucket. R2 also
supports [temporary credentials restricted by path and operation](https://developers.cloudflare.com/r2/api/s3/temporary-credentials/),
issued by a trusted holder of the parent credential; this needs no Worker.
The draft's claim that R2 cannot enforce prefix isolation was therefore too
broad. PR jobs receive no write credential at all (ruling
`pr-protected-ingestion`), which carries today's boundary over unchanged: the
only CI job that can write Git-note evidence runs default-branch code.

| Holder | Token | Where it lives |
|---|---|---|
| GitHub Actions protected writers (ingestion, post-merge, publish, maintenance; default-branch code only) | Object Read & Write, this bucket | repository secret `EVIDENCE_R2_*`, exposed only to those jobs |
| Same-repository PR planning jobs | Object Read only | repository secret `EVIDENCE_R2_READ_*`; a leak exposes only this repository's test reports |
| Any host, by availability (revised 2026-11-19; hosts no longer write) | Object Read only, optional | owner-restricted file under `~/.rusty-biscuit/evidence-client/`; never the repository or shell history. Without it a host reuses only inbox submissions |
| Submitters (any host pushing `evidence/inbox/*`) | none: GitHub push credentials | trusted if the GitHub actor may merge into the default branch (ruling `submission-trust-by-merge-rights`) |
| Read-only consumers (failure reports, readiness inspection) | Object Read only | repository secret |
| Operator (bucket, lifecycle rules, token rotation) | account-owned management token (R2 Storage Edit, Account API Tokens Read/Write, Account Analytics Read) | the author; any host by availability, or a protected environment for dispatched operator workflows |
| Retirement (once) | short-lived account-owned token in `CLOUDFLARE_RETIREMENT_API_TOKEN` | the author, created and revoked around the retirement run (ruling `retirement-token`) |

- Each host token is individually revocable; revoking one does not rewrite
  past evidence.
- This design uses bucket credentials rather than the retired Worker's OIDC
  authorization. No replacement identity-verification service is introduced.
- Fork PRs get no secrets, and `pull_request_target` is not used for evidence.
  Same-repository PR code can read the read-only token but never a write
  credential.
- **Protected ingestion.** A `workflow_run` job triggered by PR CI completion
  runs default-branch code, downloads that run's evidence artifacts, and
  checks the originating run ID and attempt, repository, PR number, head and
  tree, and every artifact digest against the observations before writing to
  `prs/{number}/`. It never checks out or executes the PR's code. A failed or
  missed ingestion leaves the artifacts for the recovery path, like today's
  `publish-observations` job; until ingested, the cells are simply unproved.
  Fork artifacts are not ingested automatically.
- Hosts protect credential files using native access controls (owner-only file
  mode on Unix and an owner-restricted ACL on Windows), or the OS credential
  store. Never pass credentials through CLI arguments or print them in logs.
- Only protected workflows write `main/`, `anchors/`, and `releases/`; a rig
  submission may become `main/` observations only when pinned to a verified
  commit reachable from `origin/main`. Since 2026-11-19 ingestion enforces
  this, not the client; read validation checks consistency, not honesty. Destructive maintenance
  and release publication are restricted to the designated protected workflow;
  rigs upload observations only and do not advance anchors or release pins.

## Budget (Cloudflare Free)

Rechecked 2026-11-15 against [Cloudflare R2 pricing](https://developers.cloudflare.com/r2/pricing/): the free tier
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

These figures fit the current allowance, not a permanent capacity guarantee.
Release pins accumulate indefinitely; include their actual growth, retained
conflicts, and the chosen safe cleanup protocol in the inventory before
cutover. The Class B estimate must include report/proof GETs, not just record
lookups; cache verified blobs by digest within one evaluation to avoid repeat
transfers. No new performance spike is needed: the inventory and these cost
figures answer the capacity question at the current scale.

Per-run operation counters are diagnostics, not account-wide monthly usage.
Read aggregate storage and operation usage from Cloudflare's account/bucket
metrics (including any other buckets consuming the free allowance), and alert
at 70% with an explicitly unavailable state if metrics cannot be read. Keep
metrics credentials in a protected operator/monitoring context, separate from
object credentials. A failing monitoring job is reported but is not added to
`ci-gate`. Nothing upgrades the account automatically or treats the Free plan
as a hard spending cap.

## Cutover from Git notes

R2 replaces Git notes in one step. There is no period with two authorities.

1. Create the production bucket, lifecycle rules, and tokens.
2. Stage all readers/producers and the pinned client binary on every
   environment first. Pause note publishers (hook, rigs, CI), retain pending
   bundles, and drain in-flight publication. Record the final note refs in a
   migration journal. During the pause, readers schedule work conservatively;
   incomplete imports are never an authority for reuse.
3. Import from the notes, with the client, each cell's latest qualifying pass
   at main's tip and every unresolved failure or conflict, as main records
   with their original observation IDs and bytes. Upload the report bytes
   that are still retrievable; a record whose reports have expired is
   imported for its failure history but cannot qualify as a pass. Import
   version-1 receipts as exact-tree `legacy/` records with their original
   head/tree/environment context and unchanged payload. Readers probe that
   exact-tree legacy key when no modern pass qualifies, but resolve modern
   failures first: legacy passes must not hide them. Legacy evidence remains
   pass-only, whole-environment and never input-equivalent or narrowed.
   Open PRs are not imported; their CI reruns what it needs.
4. Compare the Rust verifier's decisions against the Python verifier on the
   same pinned plans and available bytes. Separate intended changes (durable
   blob availability and verified squash/rebase promotion) from unchanged
   qualification parity. Reconcile IDs, counts, rejected/unavailable imports,
   pending bundles and unresolved blockers in the durable migration journal.
   Certify retention (ruling `cleanup-coordination`) and verify the capacity
   inventory before enabling any production producer.
5. Switch every reader and writer to R2 together; stop writing and reading
   per-environment notes. Leave the note refs in place as history; do not
   delete them. `refs/notes/ci-local/scope` stays until
   `2026-11-06-rust-ci-planner` moves it. Replay retained bundles and certify
   coverage anchors; a historical GitHub artifact can supply anchor proof only
   after the existing verifier validates it. Never initialize an anchor from
   the latest successful workflow conclusion alone.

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
  Revised 2026-11-19 (ruling `retirement-token`), from a read-only inventory
  that day:
    - `evidence-store-restore-test` was never provisioned; record it as not
      found.
    - Rate-limit namespaces are Worker configuration with no delete API; they
      go with the Worker.
    - The bucket is emptied before it is deleted.
    - D1 database `rusty-biscuit`, named by no configuration here, must
      survive, as must the production bucket; a prefix match would catch it,
      so deletions match exact names and identifiers only.
    - The repository variable `EVIDENCE_STORE_ENDPOINT` is removed; the
      private repository `evidence-store-acceptance` needs the author's
      decision (deleting it needs a scope the agent's token lacks).
- Replace `docs/cicd/evidence-store.md` with an R2 evidence page; update
  `docs/cicd/evidence.md`, `docs/dependencies.md`,
  `.claude/skills/rust-devops/ci-cd.md`, and `scripts/ci/test_evidence_index.py`.

## What dependent specs must change

Frontmatter already points at this spec; bodies change after it is approved.

| Spec | Must change |
|---|---|
| `2026-11-06-rust-evidence-client` | Replace the Worker API transport with direct R2 (S3 API) access using the write rules here; drop service snapshots, watermarks, history cursors, the change feed, and the API's legacy-receipt endpoint in favor of point lookups and `legacy/` objects (retain pagination for maintenance listings); drop OIDC and service-side verifier roles for bucket tokens; move contract validation, canonicalization, and retention ("retention certify") into the client; candidate discovery becomes key lookup rather than a walk of up to 500 annotated ancestors, while resolution within a record keeps ancestry and retry links; the retention-before-producers prerequisite requires a tested, certified client cleanup protocol and inventory before cutover, not just pointer advancement. Its depends-on moves from `2026-10-26-next-gen-pipeline` to this spec. |
| `2026-11-06-any-host-evidence` | Producer authorization becomes "holds a bucket token" plus validation on read, not authenticated store roles. "Durably retrievable reports" means blobs in R2. Its fresh-snapshot rule becomes checking the versions of every record used or checked, across all eligible prefixes, before publishing a decision; this is not a transactional bucket snapshot, so document its concurrency boundary. The PR flow (host proves its OS, CI runs the rest) is this spec's flow. |
| `2026-11-06-merge-triggered-os-runs` | Keep the queue (ruling `keep-post-merge-queue`). Add promotion as the first post-merge step. Anchors move to `anchors/{environment}.json`. There is no scheduled nightly (its ruling `no-nightly`); a manually dispatched re-check of main's current commit is the recovery for a lost run and also runs the publish check. Pending-run replacement must promote from every PR since the last completed promotion boundary; admission is not acknowledgment. Cover missing Linux/macOS evidence after fork merges through the canonical plan without changing PR event scope. |
| `2026-10-27-release-process` | Largest change. The evidence-triggered draft Release PR stays: the publish check opens it when every OS passes at main's current commit, and the author accepts it to publish without a retest (ruling `release-pr-approval`, which supersedes `publish-means-release`). That spec owns the Release PR's content and the `release-guard` check that it changes only generated release content; the Release PR is the only way versions change (there is no local release command). The change-feed trigger and `retention certify --release-pins` become the publish check and `releases/{tag}` pins. Its "nightly remains authoritative" prerequisite is obsolete. `just release-ready` reuses the publish check's read path. |
| `2026-11-06-os-failure-reports` | The change feed and store snapshots no longer exist. Trigger reconciliation from post-merge and recovery run completion; evaluate main's tip by point lookups; use the read-only token. |
| `2026-11-06-rust-ci-planner` | Its plan-record extension to the Worker API cannot exist. Store immutable plans as content-addressed objects (`plans/sha256/{digest}`) through the client, or keep them as workflow artifacts; decide in that spec. Nightly-selection wording becomes post-merge selection. |
| `2026-10-22-spec-dependency-gate` | "Exercised on native Windows by the nightly" becomes "by the post-merge run". |
| `2026-10-06-archive-guard-full-tree` | Its nightly-policy discrepancy note describes the old schedule; restate in terms of the post-merge run when that fix is next touched. |

`2026-10-26-change-detection` and `2026-11-06-python-retirement` need no
change: neither depends on the HTTP API or the nightly.

Revised 2026-11-19: the audit recorded in
`2026-11-18-evidence-pipeline-readiness` supersedes this table.
`2026-11-06-rust-evidence-client` is abandoned (this spec absorbed it); the
others are revised against this spec, including small refreshes of
`2026-11-06-python-retirement` and `2026-10-26-change-detection`.

## Delivery outline

The plan will order this work in phases; this is the expected shape.

1. **Bucket and contract.** Production bucket, lifecycle rules, tokens;
   `cell_record` v1 in `schemas/ci-evidence.yaml` and
   `docs/cicd/schema-versions.md`.
2. **Client storage layer** (inside `2026-11-06-rust-evidence-client`):
   conditional writes, append, promotion, supersession, blob sweep, publish
   check read path, all tested against a local S3-compatible fake.
3. **Workflows.** Promotion and PR-close cleanup jobs; publish check job;
   the draft Release PR job, its close-on-newer-merge rule, and publication on
   acceptance (with `2026-10-27-release-process`).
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
- The publish check requires qualifying passes on all four environments for
  release scope before it opens a draft Release PR, pins the exact verified
  snapshots before any release write (tag or GitHub Release), and authorizes
  only at main's tip at the final verified check
  (`release-authorization-boundary`). A gap, failure,
  conflict, missing record, outage, or failed pin blocks it with a reason.
- Nothing is published before the author accepts the draft Release PR; a
  newer merge into main closes an open draft Release PR; an accepted Release
  PR whose edits `release-guard` shows are only generated release content
  publishes without executing any cell (ruling `release-pr-approval`).
- No production code reads or writes per-environment notes; no Cloudflare
  Worker or D1 resource remains; the account is on the Free plan.
- Focused client tests use the `rust-testing` skill, nextest, and a local
  S3 fake; ordinary tests need no live credentials. Cover prefix-wide conflict
  resolution, original retry contexts, any-host narrowed lookup, squash/rebase
  promotion, failed promotion recovery, input reversion, unavailable failure
  reports, anchor refusal, and partial release recovery. Inject crashes and
  interleave writes with cleanup to prove the `cleanup-coordination` protocol
  (no lost append; a raced blob yields an unproved cell, never a pass);
  elapsed sleeps do not prove ordering. Cover protected ingestion refusing
  artifacts whose run, head, or digests do not match.
- One focused live check against a disposable prefix in the production bucket
  proves create-only and stale-ETag rejection using the actual client. It is
  an opt-in `real_` test under `just test-real`, not an L1/L2 test or a new CI
  matrix. It deletes only its own disposable data and never exercises real
  release publication. This checks API semantics, not performance.

## Decisions for review

Made while writing this spec, beyond the handoff's approved design. Each is
a recommendation; the author may overturn any.

1. **Inputs component is `gate_input_identity`**; cells without a declared
   input closure and narrowed cells are keyed by exact tree.
2. **Content-addressed blobs** shared across PR, main, and release records,
   so promotion does not duplicate report bytes.
3. **A new `cell_record` document** wraps unchanged version-3 observations
   and their collection context, rather than storing per-commit collections.
4. **`latest.json` pointer per main cell** as a maintenance hint; verifier
   classification determines supersession and protected history.
5. **Only sealed, superseded snapshots enter `superseded/`** for the 14-day
   grace period. Pointer movement does not establish eligibility.
6. **Pre-PR host evidence goes to `branches/{branch-digest}/`**, read
   alongside `prs/{number}/`, because the hook runs before a PR exists.
7. **PR closure requests cleanup**, reconciled by protected maintenance after
   durable promotion and retention checks. No blanket age expiry applies to
   mutable PR or branch evidence.
8. **Versions come from the draft Release PR** (ruling `release-pr-approval`,
   which supersedes the direct release of `publish-means-release`): it
   carries version, changelog, and release-note edits, and a release the
   author starts by hand still arrives as a release-prep PR.
9. **Release scope** (ruling `release-scope-definition`) is
   the release-enabled packages changed since their last tag, plus enabled
   dependents release-plz requires to bump (release-plz's default).
10. **Version-1 receipts survive as `legacy/{environment}/{tree}.json`**,
    preserving exact-tree reuse (matching the evidence client plan's choice).
11. **A new bucket** (`rusty-biscuit-evidence`) rather than reusing
    `evidence-store-development`, which is deleted with the Worker.
12. **Publish check also runs on dispatch, including the manual re-check of
    main's current commit** that replaced the nightly recovery run (ruling
    `no-nightly` in `2026-11-06-merge-triggered-os-runs`), so a rig finishing
    after the post-merge run does not leave a Release PR waiting for the next
    merge.
13. **Alerting at 70%** of aggregate free allowances, read from account usage;
    per-run client counters remain diagnostic.
14. **Release evidence is pinned before publishing**, with a separate recoverable
    publication result, so a GitHub write never precedes its audit record.
15. **Branch-prefix publication is resolved as the default**; PR creation is not
    required by a pre-push hook. Offline publication uses pending bundles.

## Open Questions

All three were ruled on 2026-11-15; the rulings are in the frontmatter and
the sections they changed.

### How will cleanup coordinate with concurrent evidence writers?

**Ruled 2026-11-15 (`cleanup-coordination`): immutable record revisions behind
a conditionally replaced index, with a fail-safe blob sweep.** See Write rules
and Supersession and expiry. Rejected: maintenance generations (fully closes
the blob race, but every host must follow a coordination protocol to prevent
an outcome that already fails safe), pausing publishers (an offline or crashed
host stalls cleanup), and keeping everything (contradicts the retention ruling
and exceeds the free tier within months).

### May same-repository PR jobs hold bucket-wide write credentials?

**Ruled 2026-11-15 (`pr-protected-ingestion`): no.** PR jobs upload
artifacts; a protected default-branch job verifies and writes them; PR
planning reads with a read-only token. See Tokens and trust. Rejected: giving
PR jobs the bucket token (one compromised job could forge or erase every
record, including release pins) and short-lived prefix-scoped credentials
(R2-enforced, but adds credential issuing and a staging layout and still needs
the same provenance check).

### What does “still main's tip” guarantee during publication?

**Ruled 2026-11-15 (`release-authorization-boundary`): main's tip at the final
verified check.** See step 8 of the publish check. Rejected: blocking merges
during publication (literal guarantee, but needs an enforced lock across every
merge path and can strand merges if the job crashes) and stopping on every
detected advance (never closes the window and leaves half-published batches).
