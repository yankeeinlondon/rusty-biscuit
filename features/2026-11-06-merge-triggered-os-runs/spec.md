---
kind: feature
name: merge-triggered-os-runs
date: 2026-11-06
status: draft-spec
depends-on:
  - 2026-11-13-r2-evidence
  - 2026-11-06-windows-wsl-test-failures
related:
  - 2026-11-18-evidence-pipeline-readiness
  - 2026-11-06-any-host-evidence
next_spec: 2026-11-06-os-failure-reports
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
reviewed_on: 2026-11-12
review_iterations: 0
needs_rulings: false
rulings:
  - id: post-merge-queue
    decided_by: Ken Snyder
    decided_on: 2026-11-12
    decision: >-
      One shared post-merge queue for Windows and WSL2: at most one active and one pending post-merge run, each OS's results still certified on their own. It keeps the area fan-out and the shared WSL2 archive build without a second scheduler.
  - id: no-nightly
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      There is no scheduled nightly run. Every merge into main triggers the
      post-merge run; a manually dispatched re-check of main's current commit
      replaces the nightly as recovery for a lost run (runner failure or
      GitHub outage).
  - id: plan-from-current-evidence
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      The post-merge run first reads the current evidence for main's commit
      and plans only from it; it never waits for another run (the 90-minute
      wait for a pull request's CI is removed). Any OS with no passing
      evidence at the commit's inputs is tested. An OS whose evidence already
      shows a failure is not retested, but the OSes with no evidence are
      still tested so main has a complete picture of which OSes pass and
      which fail. Example: a host submits Windows evidence with its branch,
      the pull request's CI tests Linux and macOS, and after the merge only
      WSL2 runs. Evidence is matched per package by its inputs, so a package
      whose inputs changed on main before the merge is retested. Replaces
      required ruling pr-wait-split.
  - id: certification-authority-scope
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      Per-environment certification (each OS's anchor advances on that
      OS's own result) is built on the R2 path only. The Git-note path
      is not changed; with the nightly removed (ruling no-nightly) it
      certifies nothing until r2's cutover retires it.
  - id: infra-retry-on-queue
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      On the post-merge queue, ci-infra-retry reruns a run lost to a
      runner failure only when that run's commit is still main's latest;
      otherwise the rerun is skipped, and the next post-merge run tests
      whatever the lost run left without evidence (ruling plan-from-
      current-evidence). Pull-request runs keep today's behavior: one
      rerun after a lost runner.
  - id: post-merge-record-home
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      Each post-merge run produces ci-admission and ci-post-merge-record
      as workflow artifacts of its ci.yml run, and the protected
      ingestion job copies them into R2 under
      rb/runs/{run_id}/{attempt}/, where they are never pruned, so any
      reader can learn from R2 which OSes passed and which failed for
      main's commit, including failures that have no test record (for
      example a build failure). 2026-11-06-os-failure-reports owns the
      R2 record format (its ruling run-record-home).
implemented: false
---

# Prove Windows and WSL2 right after merge

## Why

Windows and WSL2 used to wait for a nightly, so a merged defect could sit for
up to a day. They should start their missing work after each update to `main`,
reusing qualifying results from any authorized host. Repeated merges must
neither cancel useful work already running nor leave skipped changes untested.

## Revision of 2026-11-19

Most of this feature was built by Phase 5 of `2026-11-13-r2-evidence` (its
implementation log, "Connect postmerge execution" and "Not done in this
phase"). The audit `2026-11-18-evidence-pipeline-readiness` ("Downstream
specs") narrows this spec to what remains. This revision records which is
which; the original design is kept below only where it still applies, and
each element r2 replaced is marked **superseded** with its r2 equivalent.

**Delivered by r2 Phase 5** (verified in the files named):

- `push` in the Windows and WSL2 `events` of `.github/ci/environments.json`,
  so a merge requests all four environments; pull-request scope is
  unchanged.
- One shared, never-cancelled post-merge queue in `ci.yml`: pushes and the
  nightly share the concurrency group `ci-post-merge` (the nightly schedule
  is removed by ruling `no-nightly`; the manual re-check that replaces it
  joins the same group) with
  `cancel-in-progress: false` (one running, one replaceable pending); pull
  requests still cancel per branch. This implements the ruling
  `post-merge-queue`.
- Admission: the `validation` job's `Admit the tested head` step rereads
  `main`'s tip once the run holds its slot, and every later job tests that
  head.
- Promotion: under the `r2` authority the `promote` job runs before `scope`,
  promotes merged pull-request evidence into `main/`, and recovers earlier
  runs; `scope` reads `evidence-client anchors read`.
- The release route: `evidence-ingest.yml` ingests every completed run,
  certifies anchors for post-merge and nightly runs (post-merge and manual
  re-check runs once the schedule is removed), and calls
  `release-publication.yml`; `release-plz.yml` keeps only its dry run.
- Observation publishing on push: under `notes`, `publish-observations`
  also runs on `push`; under `r2`, ingestion writes hosted evidence.

**Remaining, and the subject of this spec:**

1. Per-environment certification. Today both paths certify from the whole
   run's `ci-gate` (`evidence-ingest.yml` `certify` passes
   `--gate-result` from the `ci-gate` job; `certify-nightly` in `ci.yml`
   needs `ci-gate` success), so a Windows failure blocks the WSL2 anchor
   and the reverse. `certify-nightly` keeps its name for now but runs only
   on the schedule, so it goes away with the schedule (ruling `no-nightly`).
2. Windows and WSL2 not waiting behind the pull-request wait. The
   `validation` job's `reuse_validation.py check --wait-minutes 90` runs for
   every push, under every authority, before planning.
3. The `ci-admission` and `ci-post-merge-record` documents, which
   `2026-11-06-os-failure-reports` consumes (its plan rule 10 extends
   `ci-post-merge-record` to version 2). Neither is produced today.
4. `ci-infra-retry` coverage of post-merge runs (see that section; the
   original "add the new workflow's name" task no longer exists).
5. `ci-seed` wording: `scripts/ci/seed.py` and the `ci-seed` comment block in
   `justfile` still describe "the nightly".
6. Removing the nightly (ruling `no-nightly`): the scheduled trigger of the
   post-merge queue goes away, and a manually dispatched re-check of `main`'s
   current commit becomes the recovery for a lost run (runner failure or
   GitHub outage).

**Changed by ruling `no-nightly` (2026-11-19).** There is no scheduled
nightly run. Every merge into `main` triggers the post-merge run; a manually
dispatched re-check of `main`'s current commit replaces the nightly as
recovery for a lost run. Statements below that the nightly existed or was
used are history; where this spec described the nightly as part of the
design, it now describes the manual re-check.

**Changed by r2's 2026-11-19 rulings.** GitHub Actions is the only writer of
evidence to R2 (`actions-central-writer`). `just ci-seed` proof now arrives
as an `evidence/inbox/{id}` submission, which post-merge planning reads
before ingestion (`planning-reads-inbox`). This spec does not implement
submissions or inbox reads; r2 owns both. It only requires that the
post-merge plan consult them once r2 provides the read.

**Dependencies.** `depends-on` now names `2026-11-13-r2-evidence` instead of
`2026-11-06-any-host-evidence`: this spec's plan (rule 23) never waited on
any-host-evidence, and the queue, promotion, anchors, and ingestion it builds
on are r2's. `2026-11-06-windows-wsl-test-failures` is completed and stays
listed as the repaired execution paths this feature relies on.

## Outcome and boundaries

A push to `main`, including a direct push, immediately requests Windows and
WSL2 validation (delivered). Work starts when the queue is available;
"immediately" does not promise a hosted runner is available. Each run tests
its admitted head and executes only required work that verified evidence
does not already satisfy.

Merge gating is unchanged (`ci-gate` stays a policy-free fold); a failing
post-merge job still fails its own run.

"Linux and macOS are not retested" means qualifying passing work is reused;
required Linux/macOS work without proof still runs under the existing push
policy. WSL2's Linux-built test archive is compilation work, not a Linux test
run.

This feature changes scheduling and run reporting, not evidence
qualification, storage, or platform capabilities. Evidence storage,
promotion, anchors' storage, ingestion, and release are owned by
`2026-11-13-r2-evidence`. Automated fix pull requests belong to
`2026-11-06-os-failure-reports`; release policy to
`2026-10-27-release-process`.

## Scheduling and queued work

Delivered by r2 Phase 5, and kept as requirements so later changes do not
regress them:

- The event table in `.github/ci/environments.json` remains the scheduling
  authority. Ordinary pull requests, the `ci:all-os` label, and
  full-workspace manual dispatch are unchanged.
- Active post-merge work finishes. At most one pending request is kept,
  replaced by a request for the newer head. A replaced request is superseded,
  never passed. Manual cancellation and runner loss leave unfinished work
  outstanding.
- The head is read at admission and every later job tests it; a delayed older
  request never moves the tested head backward. The triggering commit is kept
  separately when it differs.
- The canonical planner runs once per admitted request; every build, test,
  audit, and report consumes that plan.

**Superseded.** The separate `post-merge.yml` workflow (with its own
`post-merge-os` group, `post-merge-gate`, copied `preflight`/`build` jobs,
and a `--lane post-merge` planner flag) is replaced by r2's lane inside
`ci.yml` (group `ci-post-merge`). Nothing in this spec reintroduces a
second workflow.

### Remaining: the post-merge run plans from current evidence, with no wait

Today the `validation` job waits up to 90 minutes for the merged pull
request's run, so every environment, including Windows and WSL2, starts late.
Ruling `plan-from-current-evidence` removes the wait: the run reads the
evidence that exists for main's commit and tests every OS without passing
evidence. A pull request merged before its CI finished (an administrator
bypass) may therefore run Linux or macOS twice; that costs runner time only.

Validation: a contract test on `ci.yml` showing Windows/WSL2 jobs do not
depend on the wait's outcome, plus a synthetic-history test of the planner
showing Linux/macOS cells are reused from a pull-request run that finishes
during the wait. Measured start latency after rollout (time from push to the
first Windows/WSL2 job start) confirms it in practice.

## Carry unfinished coverage forward

A **cell** is one package, environment, and required activity, such as Level 1
tests, keyed by `{package, environment, gate}`. Windows and WSL2 keep separate
coverage boundaries and evidence even though they share a queue.

Selection runs from each environment's verified coverage anchor to the
admitted head, not from the push's immediately preceding commit, so a
replaced request's changes are carried forward. For example, merge A changes
package X, its pending run is replaced, and merge B changes package Y: the
run admitted at B considers both. A change introduced and reverted before
admission need not run on the final tree, but no result may claim the skipped
intermediate tree passed.

The anchor protections stand: no usable anchor means a visible full eligible
fallback, never an empty range or the latest push diff; coverage-policy
changes select new work; failed, canceled, or incompletely published work
cannot advance an anchor; completed cell proof from a partly failing run is
kept; accepted capability gaps stay distinct from passes.

**Superseded.** Anchors read from Actions runs and certification-v2
artifacts (`ci-coverage-v2-…`), with the legacy anchor branch deleted, are
replaced by r2's `anchors/{environment}.json` in R2, advanced with
`If-Match` by `evidence-client anchors certify` in `evidence-ingest.yml`.

### Remaining: per-environment certification

One environment's successful boundary must not depend on the other
finishing successfully. Today certification takes the whole run's `ci-gate`
conclusion, so a Windows failure (or any Linux/macOS failure in the same run)
prevents advancing the WSL2 anchor. Certification instead decides each
environment from that environment's own planned cells and the builds that
produce for it (for `wsl2-ubuntu`, the `ubuntu-latest` archive producer).
This is built on the R2 path only; the Git-note path is unchanged (ruling
`certification-authority-scope`).

Validation: client tests of `anchors certify` with a fixture plan and result
slices where one environment fails and the other passes, asserting only the
passing one advances; a contract test that the `certify` job no longer reads
`ci-gate`.

## Reuse and start latency

A successful pull-request run proves only what it covered. Promotion (r2)
copies a merged pull request's verified evidence into `main/` before
planning, so Linux/macOS reuse does not suppress newly scheduled
Windows/WSL2 cells. An all-OS pull request's Windows/WSL2 proof satisfies a
post-merge cell when ingestion accepted it.

**Superseded.** "No observation publishing from pull requests" no longer
holds: `evidence-ingest.yml` ingests pull-request artifacts into `prs/{N}/`
and promotion reuses them. The "verifier seam" that called Python
(`local_evidence.py verify`, `hosted_observations.py publish`) is replaced by
the Rust `evidence-client` calls r2 wired into `ci.yml`.

**Host submissions.** Proof from `just ci-seed` (and the pre-push hook and
`cross-check`) arrives as `evidence/inbox/{id}` submissions. Post-merge
planning reads open submissions with ingestion's checks, read-only, so a rig
that seeded a cell ahead of the merge leaves nothing to run (r2 ruling
`planning-reads-inbox`; implemented by r2).

WSL2 remains an archive consumer: reuse a compatible retained Linux archive,
otherwise schedule its producer. A passing Linux run is not WSL2 execution
proof, and native WSL2 work does not satisfy an archive-only cell.

## Results and recovery

Failure isolation is already in place: matrices do not fail fast and test
gates pass `--no-fail-fast`. Compilation, archive-production, provisioning,
timeout, cancellation, and publication failures stay distinct from test
failures; a shared archive failure is attributed to its producer and affected
WSL2 cells without fabricated test identities.

There is no nightly (ruling `no-nightly`). A manually dispatched re-check of
`main`'s current commit is the recovery request for a lost run (runner
failure or GitHub outage), on the same queue, planner, and anchors; with no
missing proof it executes no tests.

### Remaining: admission and post-merge records

For each observed `main` update, report the admitted head and whether its
request is pending, running, finished, or superseded, and report each cell's
proof as passed, failed, conflicting, unproved, unavailable, or accepted gap,
with references to reused proof. "Superseded" grants no pass to the earlier
commit. A zero-work plan says which evidence or unchanged coverage it relied
on. `2026-11-06-os-failure-reports` consumes these records.

Two documents carry this, produced by `ci.yml` on post-merge-queue runs only:

- `ci-admission` (version 1): the run, attempt, event, triggering commit,
  admitted head, `main`'s tip at admission, each environment's anchor, mode,
  and reason, and the `main` updates the run covers.
- `ci-post-merge-record` (version 1): the run identity and admitted head, the
  state of each observed request, each environment's anchor and certification
  outcome, each cell's proof and source (executed or reused) with a
  reference, and failures classed as `test-failed`, `build-failed`,
  `producer-failed`, `not-executed`, or `publication-incomplete`.

The field-level shapes in this spec's existing plan (rule 9) are a starting
point; `2026-11-06-os-failure-reports` extends the record to version 2 and is
the consumer the shapes must satisfy. Both formats are recorded in
`docs/cicd/schema-versions.md`. They are `ci.yml` artifacts, copied into R2 under `rb/runs/{run_id}/{attempt}/` by
ingestion (ruling `post-merge-record-home`).

Validation: unit tests over synthetic Actions API fixtures for the request
state classifier (including a replaced pending run that ends `cancelled` with
no jobs), and a fixture run producing each failure class.

### Remaining: `ci-infra-retry`

`ci-infra-retry.yml` reruns failed jobs once when every failure was a lost
runner. It listens to "Continuous integration", so post-merge runs are already
covered; no new workflow name is needed (**superseded**: the plan's edit for
`post-merge.yml`). What remains is its interaction with the queue: a rerun
attempt of an older run re-enters the `ci-post-merge` group and may replace a
pending request for a newer head, and it retests the old admitted head
(resolved by ruling `infra-retry-on-queue`: rerun only when the run's commit is still `main`'s latest). Ingestion already serializes a run's
attempts (`evidence-ingest-{run id}`).

### Remaining: `ci-seed` wording

`just ci-seed` keeps its Level 1 limit and its `--all --event schedule`
planning. Its descriptions in `scripts/ci/seed.py` and the `justfile` change
from "the nightly" to post-merge runs and the manual re-check, and say its proof
reaches CI as an inbox submission.

## Release and consumers

**Superseded.** "Keep `release-plz.yml` unchanged" no longer applies: r2
reduced `release-plz.yml` to a dry run and routes releases through
`release-publication.yml`, called by ingestion. This spec makes no release
change. Required check names are unchanged; `ci-gate` remains the only
required context.

## Preconditions outside code

These steps cannot be done or observed by an agent on a branch; a plan must
sequence them as operator or merge steps (readiness plan rules 2, 3, and 5).

- **Queue and admission behavior is observable only on `main`.** The push
  trigger, the manual re-check, the `ci-post-merge` group, and admission run only for
  `main`; their live behavior (start latency, replaced pending runs) is
  checked after the branch merges.
- **`workflow_run` workflows run from the default branch.** Changes to
  `evidence-ingest.yml` (certification) and `ci-infra-retry.yml` take effect
  only after merge.
- **Anchor writes need the `evidence-operator` environment** and its writer
  secrets, and run only when the evidence authority reads `r2`. Until r2's
  activation (its Phase 7), the r2 certification path does not run in CI and
  can be verified only by client and contract tests.
- **Inbox reuse needs r2's submission and inbox-read implementation**
  (rulings `actions-central-writer`, `planning-reads-inbox`).

## Implementation and documentation

Keep changes to the Python planner minimal until `2026-11-06-rust-ci-planner`
replaces it; the successor must preserve these scheduling rules. Add no
Python evidence-qualification logic.

When implementation lands, update `docs/topics/ci-cd.md`, the relevant pages
under `docs/cicd/` (including `evidence-ingestion.md` for certification),
`.github/ci/README.md`, `CLAUDE.md` (its sentence that a push merged before
its pull request's CI finished waits for that run, and its description of
the nightly schedule as recovery, which becomes the manual re-check), and the rust-devops and os
skills where cadence or recovery descriptions change. Do not reuse nightly
duration figures as measurements of scoped post-merge runs.

The existing `plan.md` was written for the superseded design (a separate
workflow, certification v2 artifacts, `record-observations`, a Python
verifier seam, `release-plz.yml` unchanged) and must be replanned against
this revision.

## Verification and acceptance

Implementation uses the rust-testing skill, canonical Just recipes, nextest
where applicable, focused workflow and planner contract suites, and
`actionlint`. Prefer synthetic histories and fake evidence over hosted
full-workspace runs.

Acceptance (remaining scope only):

- Missing Windows/WSL2 work is not delayed by the pull-request validation
  wait; Linux/macOS work proven by the merged pull request is still reused,
  not repeated. Ordinary pull-request scope is unchanged.
- A run in which one environment fails still advances the other
  environment's anchor; a failing producer blocks only the environments it
  produces for.
- Every post-merge-queue run produces `ci-admission` and
  `ci-post-merge-record` that validate against their documented versions;
  three rapid updates yield records showing one finished, one superseded,
  and the admitted head; each failure class is distinguishable.
- `ci-infra-retry` behavior on the post-merge queue matches the ruling
  `infra-retry-on-queue`, with a test.
- `ci-seed` descriptions no longer name the nightly as its only consumer.
- `ci.yml` has no schedule trigger; a manually dispatched re-check of
  `main`'s current commit joins the post-merge queue and, with no missing
  proof, executes no tests (ruling `no-nightly`; a workflow contract test).
- After merge (operator step): one observed push shows Windows/WSL2 jobs
  starting before the pull-request wait ends, and one observed run shows
  anchors advanced per environment.

## Open Questions

### Must Windows and WSL2 progress through independent queues?

**Ruled 2026-11-12 (`post-merge-queue`):** One shared post-merge queue for Windows and WSL2: at most one active and one pending post-merge run, each OS's results still certified on their own. It keeps the area fan-out and the shared WSL2 archive build without a second scheduler.

Implemented by r2 Phase 5 in `ci.yml` (`ci-post-merge`). "Certified on their
own" is not yet true; see per-environment certification.

### How does Windows/WSL2 work leave the pull-request wait? (resolved)

Resolved by ruling `plan-from-current-evidence`: there is no wait. Planning
reads current evidence and runs whatever is unproven.

### Does per-environment certification change the Git-note path? (resolved: R2 only)

The `notes` path certifies only on schedule from the whole-run gate
(`certify-nightly`). That job keeps its name until it goes away with the
schedule (ruling `no-nightly`); after that the `notes` path certifies no
run. Changing it extends code that r2's cutover retires. Recommended: r2
path only.

### Should a lost-runner rerun displace a newer pending request? (resolved)

A rerun retests an old head and, by joining the queue, can replace the newer
pending request, delaying the newer head until the next merge or a manual
re-check.
Recommended: on the post-merge queue, rerun only when the admitted head is
still `main`'s tip; otherwise rely on carry-forward at the next admission.
Whether GitHub places a rerun attempt in the concurrency group should be
confirmed from GitHub's documentation before the plan relies on it.

### Where are the run records stored? (resolved: artifacts, copied into R2)

As `ci.yml` workflow artifacts (recommended), with any R2 copy left to
`2026-11-06-os-failure-reports` through ingestion, or written to R2 by this
spec. The second would need an ingestion change and a new key layout in r2.

### Not yet asked

- Success metric for start latency: is there a target (for example, the first
  Windows/WSL2 job starts within N minutes of a push when the queue is idle),
  or is it only measured and reported?
