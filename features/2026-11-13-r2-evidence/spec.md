---
kind: feature
name: r2-evidence
date: 2026-11-13
status: human-in-the-loop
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
reviewed: true
reviewed_by: "codex/gpt-6.2-sol"
reviewed_on: "2026-11-19"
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
      read them.

  - id: inbox-report-transport
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      Host submissions wait for ingestion on public evidence/inbox/{id}
      branches, and planners may reuse them from there. The repository
      is public, so a submission may contain only test reports and proof
      files, under a size limit, and never environment dumps or anything
      a credential could leak into; the submission tool enforces this
      before pushing. No private staging area is built.

  - id: submitter-eligibility
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      A repository ruleset on refs/heads/evidence/inbox/** restricts
      creating, updating, and deleting those branches to the Repository
      admin role, the same role that bypasses main's merge rules (today
      only yankeeinlondon). GitHub enforces it at push time, so an inbox
      branch's existence proves an eligible pusher; readers additionally
      confirm through the repository activity API that the pusher still
      holds that role. Adding a merge-eligible person means granting the
      role; the inbox follows. Refines submission-trust-by-merge-rights.

  - id: authority-signal
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      The evidence authority (notes, paused, or r2) is a small file
      committed on main, for example .github/ci/evidence-authority.json,
      changed only by an ordinary merged pull request. Every caller
      reads it from main's latest commit, never from the tree under
      test, so a pull request cannot switch it for itself. An unreadable
      or invalid value means paused; an offline host uses its last-known
      value from main, or paused if it has none. The control document no
      longer lives in the bucket.

  - id: revision-key-and-sweep
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      Amends cleanup-coordination. Each record revision is stored under
      a unique per-attempt key (a one-time identifier, not a digest of
      its content), so identical content never shares a key. Revision
      sweep deletes a revision only after no index has named it for at
      least 24 hours across two sweeps, the same grace rule as blobs.
      Everything else in cleanup-coordination stands. The bucket holds
      no evidence yet, so no migration is needed.
os_failing: windows
---

# Evidence in R2, computed by hosts and CI

## Why

`2026-10-26-next-gen-pipeline` built a Cloudflare Worker with a D1 database in
front of an R2 bucket. Deployed on the Free plan, it cannot ingest a real
observation collection (114 observations) or finalize a report larger than
256 KiB inside Free's 10 ms per-request CPU budget. The author's intent was
always object storage only. The `r2-only-evidence` ruling in that spec
retires the Worker and D1 and does not upgrade the account.

The Rust client preserves contract validation when the Worker is retired.
Hosts and CI compute results. Protected GitHub Actions jobs validate what
producers submit and decide what becomes durable evidence.

## Outcome

- One private R2 bucket is the durable evidence store after cutover. Open
  Git inbox submissions can supply verified candidates for planning while
  ingestion is pending. Per-environment Git notes stop serving evidence.
- The Rust evidence client (`evidence-client`) validates submissions and
  reads evidence over R2's S3-compatible API. Protected GitHub Actions jobs
  use the client to write, promote, and expire evidence. The Worker and D1
  service retire.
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
    Host[Host tests its own environment] --> Inbox[Push results and proof to Git inbox]
    Inbox --> Plan[PR CI reads eligible inbox and bucket evidence]
    Inbox --> Ingest[Protected ingestion validates submissions and artifacts]
    Plan --> CI[Run remaining PR cells]
    CI --> Gate{Merge checks pass and PR is approved?}
    CI -->|Artifacts| Ingest
    Gate -->|Merge| Post[Admit main tip and promote eligible PR evidence]
    Ingest -->|Records| Post
    Inbox -->|Eligible candidates| Post
    Post --> Missing[Run missing cells across the four environments]
    Missing -->|Artifacts| Main[Protected ingestion records main evidence]
    Main --> Ready{Every release-scope cell passes at main tip?}
    Ready -->|Yes| Draft[Open draft Release PR]
    Draft -->|Unrelated merge| Close[Close stale Release PR]
    Draft -->|Author accepts| Guard[Verify accepted commit and pin evidence]
    Guard --> Publish[Publish tags and GitHub Releases]
```

1. **Host.** The pre-push hook submits cells it ran through
   `evidence/inbox/{id}`. `just ci-seed` and `cross-check` submit through the
   same route. The host needs ordinary Git push access.
2. **Pull request.** The canonical plan schedules Linux and macOS by default
   and preserves the existing all-environment opt-in. It can reuse eligible
   inbox evidence before ingestion completes. Fork PRs run their full
   scheduled plan.
3. **Ingestion.** The protected workflow validates hosted artifacts and inbox
   submissions and writes the resulting records to R2. The merge gate
   continues to take its verdict from the blocking jobs in CI. Ingestion can
   finish independently of that verdict.
4. **Post-merge.** The existing queue admits main's current tip. Promote
   eligible PR evidence and check the inbox before planning. The canonical
   plan considers all four environments. It reuses qualifying passes, carries
   forward qualifying failures for fix-forward reporting, and runs missing
   work. This covers missing Linux or macOS proof after a fork merge. Native
   Windows and WSL2 failures still do not gate merges.
5. **Release.** Once ingestion has recorded main's results, readiness checks
   the release scope on all four environments and opens a draft Release PR
   when it qualifies. Author acceptance starts publication for the accepted
   commit, with the release guard and the pinned evidence described below.

The scheduling change belongs to 2026-11-06-merge-triggered-os-runs. Its manual
re-check of main's current commit replaces the scheduled nightly and shares
the post-merge queue. It also reconciles missed ingestion before running the
publish check. Keep the current recovery route until the dispatch can recover
missed promotion and ingestion without an intervening merge.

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
carries to the merge commit and why a documentation-only merge can reuse tests when the changed files
fall outside the recorded inputs.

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
  prs/{number}/{package}/{environment}/{gate}/{inputs}.json  cell index for a PR
  branches/{branch-digest}/{package}/…/{inputs}.json          cell index for branch-scoped evidence
  superseded/{yyyy-mm-dd}/…                                 sealed, prune-eligible snapshots only
  releases/{tag}.json                                       finds the release batch
  releases/batches/{id}.json                                selects the authorized attempt
  release-results/{tag}.json                                recoverable publication result
  releases/{tag}/…                                         immutable attempts and cited snapshots
  promotions/{head}.json                                    completed promotion boundary
  runs/{run_id}/{attempt}/                                  retained CI admission and outcome records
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
  estimate excludes wrapper and attachment metadata. Enforce the limit on
  the complete canonical record before upload and on read. Compaction writes
  a new revision containing the retained observations and replaces the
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
| Record revision (new or appended) | `If-None-Match: *` at a fresh revision key | For a retry of the same write, verify the existing canonical bytes. A mismatch is a storage integrity error |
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
re-uploads any missing one from the input artifact or inbox bundle.

Create an absent pointer or anchor with `If-None-Match: *`; replace an existing
one with its ETag. Bound retries for contention and transient network errors;
exhaustion is a visible unavailable result. Leave the source artifact or
inbox ref available until ingestion verifies the durable write. Reconcile
an ambiguous response by rereading and merging the same immutable IDs.
An object-not-found result means missing evidence. Report authorization
failures, invalid JSON, unsupported versions, and transport errors
separately. An outage leaves required work scheduled, subject to local
execution constraints.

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

PR evidence lives under `prs/{number}/`. An open PR can read eligible
candidates from `main/`, its own PR and branch prefixes, and its matching
inbox submissions. Main can read its own evidence and candidates for PRs
verified to have merged into the admitted history. Deduplicate identical
observations and resolve all eligible sources together, so a passing main
record cannot hide a relevant PR failure. Derive the eligible source
repository, full branch ref and PR number from GitHub and verify ancestry
and inputs. Keep the branch prefix for evidence received before a PR exists.
Use the client's existing unambiguous encoding for variable key segments.

### Submitting and acknowledging inbox evidence

Push a create-only `evidence/inbox/{id}` ref and keep that ref immutable.
Derive the ID from the canonical submission manifest using `biscuit-hash`.
The manifest names the repository, tested ref, original head and tree,
environment, cells and attachment digests. Keep the tested commits reachable
from the submission while it is open, including a commit being pushed for the
first time. Publish the submission before the ordinary branch push when the
pre-push hook is the producer, so planning can see it as soon as CI starts.
If Git is unreachable or rejects the submission, preserve the local evidence
and report the failed submission. Once Git accepts the ref it serves as the
retry queue. A failed ordinary branch push leaves staged evidence eligible
only once GitHub verifies a matching branch or merged context. Exclude inbox
refs from normal fetches and from every push-triggered workflow.

Protected ingestion validates the exact ref and commit against GitHub's
repository activity, resolves submitter eligibility, then validates the
payload and scope. Hosted CI completion and a protected manual dispatch both
drain the inbox; a manual re-check can recover submissions when no CI run
completes. A ref outside every eligible scope stays queued while the scope
can still be established. Summaries identify pending, refused and unavailable
submissions and the reason for each. Read Git objects as data and apply
the existing collection and proof-member limits before unpacking. A
legitimate bundle that exceeds a limit reports which proof could not be
staged. Protected maintenance may remove a permanently refused ref after
recording its exact ref, commit, and refusal reason. Keep submissions whose
status could change when GitHub returns missing data. Report old pending
refs and their byte totals.

After every cell and attachment is durably recorded and verified, remove
only the acknowledged ref at the revision that was ingested. A partial write
or failed ref deletion is safe to retry with the same IDs. Read the applicable
inbox before R2 so a concurrent successful ingest followed by ref deletion
cannot cause an observer to miss both copies. When an inbox ref vanishes
between listing and reading, repeat the eligible lookup with bounded retries.
A local host without a bucket reader can lose reuse when a submission is
acknowledged. It runs the affected cells and reports that bucket reads were
unavailable. Release and anchor certification require durable bucket records.

### Promotion before post-merge planning

The protected promotion step runs before the canonical post-merge plan
selects work:

1. For the admitted head *H*, list the pull requests merged since the
   last successfully completed promotion boundary (GitHub API, with all
   pages; usually one, more when pending work was replaced). Admission alone
   never advances that boundary. A crashed run must be retried from its last
   completed boundary, independently of environment coverage anchors.
2. For each affected cell, compute its inputs at *H*.
3. Look up that key in each merged PR's prefix, its branch prefix, and
   eligible inbox submissions. Validate and merge the observations into
   `main/` using the conditional-write rules. A raw object copy cannot merge
   observations when two producers have proved the same inputs.
4. Records whose inputs no longer match *H* are not promoted: main moved on
   and they prove nothing about it. Retention still preserves unresolved history.
5. Write `promotions/{H}.json` only after every lookup/merge has completed,
   recording the previous boundary, admitted head, covered PRs, and source
   record versions. A missing candidate is unproved and stays scheduled; an
   API or storage error leaves promotion incomplete and prevents cleanup.
   Ingestion of evidence that arrives after this acknowledgment reconciles it
   against the verified merge and main history. Acknowledgment covers only
   the source versions actually consulted, so late records remain eligible
   for review before cleanup.

Promotion is an intentional extension of candidate discovery: the current
verifier walks reachable commits, while a squash or rebase can make the original
PR head unreachable from main. Preserve the original head and tree, verify the
PR actually merged into the admitted history, and compare committed inputs at
both heads before admitting its observations. Keep original ancestry/retry
resolution between candidates; promotion is not a synthetic passing observation.
Freeze these added promotion cases separately from unchanged Python/Rust parity
cases. Where a fork has no eligible evidence, the canonical post-merge plan
schedules missing Linux and macOS work with the other missing cells.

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
  before their disposable data is removed. Compact through the normal
  conditional index write and leave a stable index, even if empty, so a late
  producer can append safely. Classify the next revision on the next run.
  Reconcile missed cleanup through protected maintenance.
- Remove the draft's unconditional 45-day `prs/` and `branches/` lifecycle
  rules: object age cannot distinguish an abandoned pass from an unresolved
  failure or an open PR awaiting promotion. Branch-only evidence uses the same
  classification before cleanup.
- R2 lifecycle expiry may delete **sealed, prune-eligible** grace copies after
  14 days; it typically completes within 24 hours of expiry, rather than at an
  exact deadline ([Cloudflare lifecycle behavior](https://developers.cloudflare.com/r2/buckets/object-lifecycles/)).
- Blob collection (ruling `cleanup-coordination`) deletes a blob only when no
  indexed revision, release snapshot, promotion boundary, `legacy/` record,
  or sealed snapshot still in its grace period referenced it on two complete
  sweeps at least 24 hours apart. Each sweep
  records its unreferenced set; the second sweep deletes only blobs still in
  it. Fail closed on partial listings or unreadable records; every scan
  consumes all listing pages. The residual race (a writer cites an old blob
  between the second sweep's listing and its delete) is accepted because it
  fails safe: the writer's post-write check can repair the blob. A delete
  can still land after that check or after the writer crashes. Readers
  treat the missing bytes as unproved, schedule the missing proof and
  preserve failure metadata.
- Revision collection deletes a revision only when no cell index names it and
  the retention classification above has released it.
  Routine coverage lookup still uses point reads; maintenance, migration, and
  prefix cleanup legitimately list objects.
- Retained evidence is never evicted to stay under a limit. Reaching a limit
  raises an alert for an operator decision (see Budget).

## Concurrency and merge races

| Situation | What happens |
|---|---|
| A host submission and a PR artifact cover the same cell and inputs | The ingester creates or conditionally appends, preserving both observations |
| Two open PRs touch the same package | Separate prefixes; no interaction until merge |
| Two merges land close together | The post-merge queue keeps one active run and one pending run for the newest head (ruling `keep-post-merge-queue`). The pending run promotes from every PR merged since the last completed promotion boundary |
| An older post-merge run finishes after a newer merge | Its records are written; pointer advancement refuses to move backward; it opens no Release PR because its head is no longer main's tip |
| A merge lands while a draft Release PR is open | The draft Release PR is closed; a new one opens only when the newer head passes on all four environments |
| A seed submission and CI cover the same Windows cell | The ingester deduplicates identical IDs and resolves distinct observations together |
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
existing recovery selection and never mean an empty change range. Certify each environment from its own completed coverage. A canceled
run or incomplete coverage cannot certify that environment. A failure in
another environment does not erase its qualifying coverage. Use the
canonical plan. An inbox match can avoid execution, but certification waits
for the durable record.
Retain run admission and outcome records under `runs/{run_id}/{attempt}/`
as required by 2026-11-06-merge-triggered-os-runs, including a build failure
with no cell report. Their format belongs to 2026-11-06-os-failure-reports.

## The publish check

The protected ingestion workflow calls the existing
`release-publication.yml` after recording the post-merge run's evidence,
regardless of the certification outcome. A manual re-check of main follows
the same route. A protected release dispatch uses the same readiness and
recovery path after delayed ingestion. `just release-ready` shares the
read-only readiness check.

Steps 1 to 4 decide readiness at head *H*. Step 5 opens a draft Release PR
and ends the job: nothing is published until the author accepts it (ruling
`release-pr-approval`). Steps 6 to 10 run only after acceptance.

1. **Release scope.** Release-plz selects release-enabled packages changed
   since their last package tag and any enabled dependents it needs to bump.
   Those packages are the publication candidates. The canonical planner also
   considers their affected consumers for evidence, as specified in
   2026-10-27-release-process. Reconcile incomplete publications first,
   including tags missing a GitHub Release, even if there is no new candidate.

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
   2026-10-27-release-process owns that content. Repeated checks at the same
   *H* keep the same proposal and preserve the author's edits. When an
   unrelated commit merges into main, close the stale proposal by its
   verified identity. A new proposal opens once the newer head qualifies.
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
   digests, and required cells. Verify the proposal's repository, PR and
   accepted merge against GitHub. Recompute the guard verdict over the
   committed comparison and verify the pins before authorization.
   A changed index or a newly present record requires bounded reevaluation.
   Failed pinning blocks release.
8. **Authorize.** Immediately before the first external release write, re-read
   every consulted index or missing key and recheck that *A* is main's tip.
   Once the checks succeed, create the immutable prepared authorization
   manifest before any GitHub write. The checks define the release boundary.
   They are point reads and do not lock main or provide a bucket transaction.
   On restart with no tag written, repeat the checks before starting
   publication. If evidence changed and *A* still qualifies, prepare a new
   immutable authorization attempt. Under the existing release concurrency
   group, the batch can select the new attempt only after GitHub confirms
   that none of its tags or Releases exists. Use one conditional selector
   for the batch and confirm every tag resolves to it before publication.
   Retain prior attempts for audit. Once a matching authorized tag exists,
   keep the selected attempt fixed and recover the batch at *A* even if
   main advanced. Before each tag, recheck that its previous tag is an
   ancestor of *A*. Keep existing manifests readable and update the
   distribution verifier with the new format. This is the release boundary
   (ruling `release-authorization-boundary`); merges are never blocked.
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
   selected immutable manifest to the actual tag and Release. On restart,
   reconcile both with GitHub's inventory before marking the package
   complete. Distribution verifies the manifest selected for that tag and
   its recorded result.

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

A bucket writer can alter or delete evidence throughout the bucket,
including release pins. Shape and digest checks establish consistency.
Trust in a well-formed result rests on the permission of its producer.

| Holder | Credential and location |
|---|---|
| Protected default-branch evidence jobs | Bucket-scoped Object Read & Write keys (`EVIDENCE_R2_*`) in the main-only `evidence-operator` environment |
| PR planning and other readers | Bucket-scoped Object Read keys (`EVIDENCE_R2_READ_*`) as repository secrets. Same-repository PR code can read reports and other stored evidence. Fork jobs receive no secrets |
| Local readers | Optional Object Read credential in the OS credential store or an owner-restricted file under `~/.rusty-biscuit/evidence-client/` |
| Local submitters | Existing GitHub push credentials for the inbox ref. Eligibility is derived from the authenticated actor and GitHub policy |
| Protected operator jobs | R2 storage operator and separate metrics credentials in `evidence-operator`, exposed only to steps that need them |
| Author setup | Account-owned admin token for provisioning and managing tokens. The author keeps it outside GitHub and sets bucket secrets once |
| Retirement | Short-lived `CLOUDFLARE_RETIREMENT_API_TOKEN`, available only to the protected retirement job and revoked immediately afterward |

Use the same capability checks on every host. A protected job that lacks a
required secret or permission fails with the name of that capability. Empty
secret values are unconfigured. Keep credential values out of arguments,
reports, and logs. Rotate submitter access through GitHub. Revocation applies
to future eligibility and leaves already ingested evidence unchanged.

A protected `workflow_run` job validates CI artifacts against the originating
run ID and attempt, repository, PR number where applicable, tested head and
tree, plan, and attachment digests. It processes failed runs too, since a
failure is evidence. It reads candidate code as data and never executes it.
Fork artifacts stay outside this ingestion path. A missed or failed
ingestion leaves artifacts available for protected recovery within their
GitHub retention window. Report expired inputs and schedule missing proof.

Inbox attribution matches both the ref and commit in the GitHub activity
that created the immutable submission ref. Use the authenticated actor's
GitHub account ID. Ambiguous creation, unverified attribution, unsupported
actor type, and unavailable authorization data leave the candidate unproved.
Resolve current merge eligibility as ruling `submission-trust-by-merge-rights`
specifies (repository permission combined with the active default-branch
rulesets and their bypass actors); Open Questions asks how that applies to a
submission with no pull request and to readers that cannot see bypass actors. Planning
and ingestion share the verifier. A reader without access to the required
facts leaves those candidates unproved and reports why. Keep a protected
audit record of attribution and policy used for ingested evidence.
[Repository activity API](https://docs.github.com/en/rest/repos/repos#list-repository-activities).
[Branch rules and rulesets API](https://docs.github.com/en/rest/repos/rules).

Only protected workflows write `main/`, `anchors/`, and `releases/`.
Direct main admission requires the submission's tested head to be main's
tip or a verified ancestor. Promotion from a merged PR uses the separate
input-equivalence rule. Host submissions provide cell evidence. Anchor
certification and release authorization require their own protected decisions.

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

These figures are the baseline from the note inventory. Release pins and post-merge run records accumulate indefinitely. Before
cutover, include their projected growth, retained conflicts, orphan revisions,
grace copies, and the actual cleanup schedule in the inventory. Class A
counts include conditional-write retries and all physical writes. Class B
counts include index, revision, report, and proof reads. Cache verified blobs
by digest within one evaluation. Track Git inbox bytes and GitHub API calls
separately from R2 charges. Ref deletion makes inbox objects eligible for
Git garbage collection. The existing measurements answer the capacity
question at current scale, so this design calls for no performance spike.

Per-run operation counters are diagnostics, not account-wide monthly usage.
Read aggregate storage and operation usage from Cloudflare's account/bucket
metrics (including any other buckets consuming the free allowance), and alert
at 70% with an explicitly unavailable state if metrics cannot be read. Keep
metrics credentials in a protected operator/monitoring context, separate from
object credentials. A failing monitoring job is reported but is not added to
`ci-gate`. Nothing upgrades the account automatically or treats the Free plan
as a hard spending cap.

Monitoring, retention, import, and the conditional-write check run through
protected operator dispatches. If the second retention sweep is delayed,
unreferenced data stays in storage and counts against the budget.

## Cutover from Git notes

Cutover has three states. During `notes`, the existing Git-note path
remains authoritative. During `paused`, readers schedule conservatively and
publishers retain source evidence. During `r2`, readers use the bucket and
eligible inbox candidates. Open Questions asks how callers without bucket
credentials read this state. Unavailable state must never reactivate notes
after cutover.

1. Provision the production bucket and protected environment and set the
   GitHub secrets before merging the implementation. Run the existing
   notes-authority bootstrap release after that merge, then merge the
   generated client pin separately. Stage compatible readers and writers,
   including the no-bucket-credential path, before pausing.
2. Pause note publishers, retain submissions and hosted artifacts, drain
   in-flight publication, and record the final note refs in the migration
   journal. Freeze the proof inputs for import.
3. Import each cell's latest qualifying pass and unresolved failures or
   conflicts from main history with original observation IDs and bytes.
   A missing report cannot prove a pass, but its failure metadata remains.
   Import version-1 receipts as whole-environment, pass-only, exact-tree
   `legacy/` objects. Resolve modern failures before looking at legacy
   candidates, so a legacy pass cannot hide one. Open PR note evidence
   stays in the old store. Open PRs can run missing cells or use an eligible
   inbox submission once R2 is active.
4. Compare Rust and Python decisions on the same pinned plans and proof
   bytes. Reconcile counts, IDs, unavailable proof and retained history in
   the migration journal. Exercise conditional writes with the client,
   certify retention, and verify the capacity inventory before activation.
5. Activate R2 after the protected workflows, pin and revised client land.
   Stop per-environment note reads and writes and retain the refs for
   history. The independent scope ref `refs/notes/ci-local/scope` stays
   until the Rust planner changes it. Drain retained sources and certify
   coverage anchors using verified plans, artifacts, and observations.
   Keep the legacy WSL2 anchor fallback until the Rust verifier can perform
   its existing audit-job discovery or the implementation records why the
   fallback is no longer needed. Do that before deleting the Python reader.

Rollback is explicit. Pause publication and export and reconcile post-cutover
R2 evidence into notes before restoring the old path, so failures and
conflicts recorded after cutover remain visible.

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

## Related designs and delivery

The audit in 2026-11-18-evidence-pipeline-readiness records the dependent
specs and their ownership. This spec absorbs the abandoned Rust client
specification. The any-host evidence spec owns producer and reuse behavior
outside the bucket contract. The merge-triggered OS runs spec owns event
scope and recovery. The release-process spec owns release content and the
guard that checks edits. The OS failure reports spec owns the format of
the retained run records. The Rust planner remains the sole producer of
resolved plans.

1. **Compatibility.** Stage the Rust reader and protected writer, including
   inbox verification, conditional storage writes, promotion, and retention.
   Record new and changed contracts in the CI schema changelog with their
   validators and compatibility fixtures.
2. **Provisioning and bootstrap.** Set up the bucket, lifecycle, and secrets
   before merging. Then run the one-time client release and land its pin in
   a separate merge.
3. **Workflow switch.** Connect ingestion, promotion, readiness, and
   author-approved publication to the existing workflow boundaries.
   Coordinate activation with the scheduling and release-guard work.
4. **Cutover and retirement.** Reconcile notes and retained evidence,
   certify retention, establish working recovery, then activate the new
   path. Retire the old service only after the author's go-ahead.
5. **Documentation.** Update the current evidence, ingestion and release
   guides and workflow instructions when the behavior lands.

## Acceptance

- A host push submits its own environment's cells. PR planning reuses
  eligible results before ingestion and after the inbox ref is acknowledged.
  A failed or partial ingestion can be retried without rerunning the tests.
- A merge promotes matching PR evidence. Post-merge planning covers all
  four environments, including missing Linux and macOS evidence after a
  fork merge. It reuses a qualifying seeded pass and reports known failures.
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
- Credential-free and credentialed callers agree on cutover state. An
  unavailable control read never reactivates notes. R2 evidence remains
  verifiable after the legacy publisher retires. No production code reads or
  writes per-environment notes.
- The retired service's exact resources are removed. The production bucket
  and unrelated D1 database survive, and the account stays on the Free plan.
- Focused client tests use the `rust-testing` skill, nextest, and a local
  S3 fake; ordinary tests need no live credentials. Cover prefix-wide conflict
  resolution, original retry contexts, any-host narrowed lookup, squash/rebase
  promotion, failed promotion recovery, input reversion, unavailable failure
  reports, anchor refusal, and partial release recovery. Inject crashes and
  interleave writes with cleanup to prove the `cleanup-coordination` protocol
  (no lost append; a raced blob yields an unproved cell, never a pass);
  elapsed sleeps do not prove ordering. Check an index commit racing with
  revision cleanup, repeat compaction that reproduces earlier bytes, and
  a restart before and after the first authorized tag. Cover ingestion
  refusal for mismatched run, ref, head or digests, a changed or ambiguous
  inbox ref, and missing authorization facts.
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

The first two questions need author decisions. The remaining questions
preserve the decisions already recorded in frontmatter.

### Which GitHub permissions qualify a submitter to provide evidence?

The author tied inbox trust to live merge rights on the default branch.
An inbox submission has no PR whose mergeability GitHub can evaluate.
GitHub separately reports repository access and active branch rules, and
some callers may be unable to read the rulesets' bypass actors. Status checks
and reviews are conditions on a change. They can apply even when the actor
has permission to merge it. Treating all write access as merge permission,
or requiring every writer to bypass required checks, would change who
can supply evidence. [GitHub's branch rules and rulesets API](https://docs.github.com/en/rest/repos/rules).
[GitHub's pull request mergeability API](https://docs.github.com/en/rest/pulls/pulls#get-a-pull-request).

1. **Eligibility to merge a compliant PR.** Require repository permission
   to merge and evaluate the active rules that restrict which actors can
   merge a compliant PR. Require a matching bypass where an actor-specific
   restriction demands one. **Pros.** Trust follows GitHub's merge authority
   and preserves ordinary review and check requirements. **Cons.** Requires
   policy visibility and careful handling of inherited rules, custom roles,
   and unknown rule types. Readers with insufficient access cannot reuse
   those inbox candidates.
2. **Eligibility through a bypass.** Require a matching bypass for every
   applicable branch ruleset, including those that require checks or review.
   **Pros.** Evidence writers are limited to actors already trusted with
   exceptions to branch policy. **Cons.** Otherwise authorized maintainers
   lose inbox reuse. Administrators may feel pressure to grant stronger
   GitHub permissions just to speed up CI.

**Recommendation.** Use eligibility to merge a compliant PR. It matches
the author's intent that changes in ordinary merge rights change evidence
trust. Use the same rule for planning and ingestion, with unavailable
permissions reported explicitly. Verify the permission and policy facts
with the actual read-only identities before activation. If they cannot
see those facts, those readers must wait for protected ingestion or run the
cells.

### How does a caller without a bucket credential discover the active evidence authority?

**Decided (ruling `authority-signal`):** a file committed on `main`, read
from `main`'s latest commit by every caller. The analysis below is kept as
the record.

The current [cutover guide](../../evidence-client/docs/cutover.md) puts the
control document in the private bucket. Unconfigured callers currently
select Git notes. The new design lets a host use inbox evidence without a
bucket key. A host that keeps selecting notes after activation could reuse
stale results or continue writing to the retired store. One control source
must govern all callers, and an unavailable read must pause evidence reuse
and publication.

1. **Move the control document to a dedicated protected Git ref.**
   Require readers to fetch its current value from the repository.
   Restrict changes to the protected operator path and exclude the ref from
   normal push workflows. **Pros.** Git-only hosts can read the same
   state as CI. A single update remains the cutover boundary. **Cons.**
   Changes the established control location and requires staging all
   readers and ref protection before the switch.
2. **Keep the bucket control document and require a reader credential.**
   Put a read-only key on every caller that must decide the cutover state.
   **Pros.** Preserves the existing command and control document.
   **Cons.** Removes the Git-only host path and gives every participating
   host access to stored reports merely to read the migration state.

**Recommendation.** Use the protected Git ref as the sole control source
once every reader and writer understands it. Confirm the ref is
write-restricted before publishing its initial state. This preserves
optional bucket credentials without creating two control records that can
disagree. Keep the three states and the conservative behavior on an
unavailable or invalid read.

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
