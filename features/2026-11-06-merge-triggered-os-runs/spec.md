---
kind: feature
name: merge-triggered-os-runs
date: 2026-11-06
status: human-in-the-loop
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
reviewed: true
reviewed_by: "codex/gpt-6.2-sol"
reviewed_on: "2026-11-19"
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
  - id: nightly-removal-order
    decided_by: Claude (delegated by Ken Snyder)
    decided_on: 2026-11-19
    decision: >-
      Already decided by ruling no-nightly: the scheduled trigger is
      removed with this spec's change, not kept until R2 is active; a
      manually dispatched re-check of main's tip is the recovery for a
      lost run.
  - id: missing-artifact-record
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      When a CI attempt uploads no artifacts (superseded in the queue,
      runner lost, cancelled, outage), protected ingestion writes a
      minimal no-artifacts record under rb/runs/{run_id}/{attempt}/ from
      GitHub's run facts: run and attempt, conclusion, which jobs
      started, and a reason (superseded, runner-lost, cancelled,
      unknown). It never counts as passing evidence; the next post-merge
      run still retests every OS without a pass. os-failure-reports
      defines the record's format alongside the other run records.
  - id: recheck-dispatch-mode
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      ci.yml's manual dispatch gains a mode input: recheck (the default)
      admits main's tip through the post-merge planner and reuses
      qualifying evidence, running only what is missing or failed; full
      keeps today's full-workspace, all-environment run with no reuse.
      No separate re-check workflow.
  - id: start-latency-target
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      No start-latency target. Each post-merge run measures and records
      the time from the triggering push to its first Windows/WSL2 job
      start in its run record; nothing checks it. A target may be set
      later from measured data.
  - id: stale-retry-recovery
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      Amends infra-retry-on-queue: on the post-merge queue a lost-runner
      retry runs only when its admitted head is still main's tip. A
      stale retry is not run and dispatches nothing; the next admission
      (a later push or a manual re-check) carries the unproved coverage
      forward. Confirm from GitHub's documentation whether a rerun
      attempt joins the concurrency group before the plan relies on it.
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

Every push to `main`, including a direct push, requests validation on all
four environments. Work starts when the shared queue releases its slot and
runners are available. Each run pins the commit it will test and uses the
canonical plan to decide what work is still needed.

`ci-gate` remains the required pull-request check and continues to fold the
blocking jobs' results. Post-merge failures are fixed forward. The protected
release job still checks its own all-environment evidence. Advancing an
environment's coverage anchor, the last commit that environment proved, does
not authorize a release.

This feature owns post-merge scheduling, per-environment certification, and
the workflow artifacts that describe the run. The R2 evidence feature owns
evidence qualification, promotion, storage, and release authorization. The
OS failure reports feature owns the durable run-record schema, its ingestion
extension, and automated follow-up pull requests.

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

### Plan from the evidence available when scope resolves

Remove the pull-request validation wait and its event-wide scope shortcut
from the post-merge path. Use promotion and recovery to collect qualifying
completed evidence, then consult R2 and open host submissions with the
existing verifier. A pull-request run or ingestion still in progress never
holds the queue. Evidence arriving after scope resolves may lead to
duplicate work on this run. Later runs can reuse it.

Apply the decision per package, environment, and required activity (a
**cell**). A conclusive, qualifying failure for the same inputs stays
visible and suppresses repeat execution of that cell on the scoped
post-merge path. Its environment cannot certify, and unrelated cells
without evidence still run, including in that environment. This is an
intentional change to scheduling. The plan represents a retained failure
as an explicit nonpass with its evidence reference, never as a reused pass
or governed gap. The area audit reports it as a failure even when there
is no producer job for that cell. `ci-gate` still folds the job results.
The verifier's definitions of passing,
failing, and conflicting evidence stay in force. A same-input failure
remains actionable until changed inputs or an explicitly linked retry
resolve it under the existing evidence rules. Full-workspace manual
dispatch (`mode: full`) retains its ordinary execution behavior; the
default `mode: recheck` is the manual re-check below (ruling
`recheck-dispatch-mode`).

| Evidence at the admitted inputs | Scoped post-merge action |
| --- | --- |
| Qualifying pass or valid inherited coverage | Reuse it with its evidence or anchor reference. |
| Conclusive qualifying failure | Report it with its reference and leave the cell uncertified. |
| Conflict between results | Preserve the conflict and follow the existing execution and retry rules. A fresh pass clears the conflict only if the verifier accepts the resolution. |
| Missing, stale, or unreadable evidence | Execute the required work. Report verifier errors and any fallback. |
| Capability gap accepted by current policy | Preserve the accepted gap and its approval and expiry. |

For example, if macOS and Linux have passing pull-request evidence,
a Windows rig has submitted passing evidence, and WSL2 is unproved,
only the missing WSL2 cells execute. If a Windows package has a verified
failure and a different Windows package is unproved, report the first
and run the second. Evidence for older inputs does not govern either
package if its inputs changed before merge.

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
changes select new work. Reopen a cell the anchor would otherwise cover
when current evidence shows a failure or conflict, then follow the table
above. Incomplete coverage cannot advance the affected anchor. Completed
cell proof from a partly failing run remains eligible for reuse.

**Superseded.** Anchors read from Actions runs and certification-v2
artifacts (`ci-coverage-v2-…`), with the legacy anchor branch deleted, are
replaced by r2's `anchors/{environment}.json` in R2, advanced with
`If-Match` by `evidence-client anchors certify` in `evidence-ingest.yml`.

### Certify each environment independently

Protected R2 ingestion decides from the admitted commit's resolved plan,
validated result slices, required build results, and durably available
evidence. Every required cell in an environment must be covered by verified
inheritance, a qualifying pass, or a gap explicitly allowed by coverage
policy. Keep accepted gaps distinct from passes and preserve the existing
whole-cell coverage checks for narrowed tests. An empty execution list can
certify only if the plan accounts for that environment's coverage.

Missing or invalid admission, plan, results, or evidence block the
environments that depend on them. A failed shared archive blocks its
consumers, including WSL2, even if Linux's own cells passed. A failure in
Windows alone does not block independently proven WSL2 coverage.
Certification retains the existing conditional write and ancestry checks
and does not use the whole run's `ci-gate` conclusion as proof. A canceled
attempt cannot advance an anchor. Ingestion can still retain completed
cell proof for later use.

A passing inbox submission may suppress execution at planning time. Before
it supports certification, it must be ingested into R2 and verified there.
If it is still pending, report which evidence is unavailable and leave
that environment's anchor in place. A later push or scoped re-check can
certify once the evidence is durable.

## Evidence and archive reuse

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
`planning-reads-inbox`; supplied by the R2 evidence feature).

WSL2 remains an archive consumer: reuse a compatible retained Linux archive,
otherwise schedule its producer. A passing Linux run is not WSL2 execution
proof, and native WSL2 work does not satisfy an archive-only cell.

## Results and recovery

A manual re-check of `main` (manual dispatch with `mode: recheck`, the
default) replaces the nightly for recovering a lost
trigger, interrupted run, or missed publication. It admits the current tip,
uses the same planner and anchors as a push, and reaches the existing
release check. A plan with only qualifying coverage, known failures, or
accepted gaps executes no tests. Known
failures remain visible and block the affected anchor. A later push carries
unproved coverage forward even when nobody requests a manual re-check.

### Admission and run records

`ci.yml` produces two version 1 artifacts for admitted attempts. Upload
`ci-admission` as soon as the commit is pinned, before promotion and scope
can fail. Include the repository, workflow, run ID and attempt, event and
mode, triggering commit, admitted commit, and admission time. The resolved
plan and result record carry the environment anchors and selection reasons,
which become available during planning.

A final reporting job outside the merge gate attempts to upload
`ci-post-merge-record` after successful and failed jobs. Record the
admitted commit, plan identity when available, each scheduled environment's
anchor and coverage outcome, individual cell outcomes and references, and
planned builds and their affected consumers. For each planned build, keep
its package, build key, actual producer, target, profile, stage, and
result when available. Explain which anchor or
reused evidence covers a zero-work plan. Bind both artifacts to the
attempt, including when a rerun keeps outputs from earlier successful jobs.
Keep failed, conflicting, unproved, unavailable, and accepted-gap
results distinguishable. Use structured failure classes for test failure,
build failure, shared producer failure, work that did not execute, and
incomplete publication. Preserve job links where available. A compiler or runner failure has no test identity.

Report observed request states using GitHub Actions facts, with the
triggering commit, run ID and attempt, and admitted commit when known.
Classify a request as superseded only when the available evidence
establishes replacement. A canceled request with no jobs can also be a
manual cancellation. Report it as canceled with the reason unknown when
the cause cannot be established. An observed request is not a coverage
claim for its triggering commit. A request that never starts cannot upload
artifacts. The open question below addresses durable reporting when
expected artifacts are missing.

Protected default-branch ingestion is the only writer under
`rb/runs/{run_id}/{attempt}/`. Validate the source repository, workflow,
mode, run, and attempt, and check the admitted commit against the plan
when present and verified `main` history. A matching duplicate succeeds
and different bytes at the same key fail visibly. The producer records
what CI observed. Protected ingestion records the actual certification and
publication outcomes once known, without rewriting the CI artifacts.
Preserve durable records after GitHub artifacts expire. The OS failure
reports feature defines the R2 format and implements the ingestion
extension. Coordinate its version 2 build identities and planned-build
results against these artifacts before enabling the consumer. Register
each format and its readers in [`docs/cicd/schema-versions.md`](../../docs/cicd/schema-versions.md).

### Remaining: `ci-infra-retry`

`ci-infra-retry.yml` reruns failed jobs once when every failure was a lost
runner. It listens to "Continuous integration", so post-merge runs are already
covered; no new workflow name is needed (**superseded**: the plan's edit for
`post-merge.yml`). What remains is its interaction with the queue: a rerun
attempt of an older run re-enters the `ci-post-merge` group and may replace a
pending request for a newer head, and it retests the old admitted head
(resolved by ruling `infra-retry-on-queue`: rerun only when the run's commit is still `main`'s latest). Ingestion already serializes a run's
attempts (`evidence-ingest-{run id}`).

### Keep seeding Windows and WSL2

`just ci-seed` stays Level 1 only, uses a pinned `main` checkout, and submits
evidence through the host inbox. Give it an explicit Windows and WSL2
selection through the canonical planner when removing `schedule` from the
environment table. Preserve its existing cell selection and profile.
Update the recipe and instructions so seeding no longer depends on the
retired nightly event.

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

Use the rust-testing skill, canonical Just recipes, nextest where applicable,
focused workflow and planner contract suites, and `actionlint`. Use
synthetic histories and fixture evidence for these cases.

- A completed pull request provides qualifying package evidence. A pending
  one never delays planning. Changed inputs invalidate earlier results.
  A conclusive failure suppresses execution of only that cell, and other
  unproved cells run even within the same environment. An inherited cell
  with current blocking evidence cannot count as passed.
- Three rapid pushes leave active work running and a replaceable pending
  request. The remaining request admits the current tip and accounts for
  the skipped changes from verified anchors. A before-start cancellation
  with an unknown cause stays distinct from proven replacement.
- With mixed Windows and WSL2 results, only an environment with complete
  durable coverage advances. Cover a shared archive failure, pending inbox
  evidence, missing results or publication, a canceled attempt, and a fully
  covered zero-work plan.
- Artifacts match their documented versions and attempt identities.
  Confirm attribution for test failure, compile failure, shared producer
  failure, skipped execution, and incomplete publication. Include a retry
  that reuses outputs from an earlier attempt.
- `ci-seed` descriptions no longer name the nightly as its only consumer.
- `ci.yml` has no schedule trigger; a manually dispatched re-check of
  `main`'s current commit joins the post-merge queue and, with no missing
  proof, executes no tests (ruling `no-nightly`; a workflow contract test).
- A lost-runner retry is requested once for a current admitted commit.
  Exercise a mismatched trigger SHA, a stale admitted commit, and a push
  between the retry request and queue entry.

After merge, use the first ordinary scoped run with missing Windows or WSL2
work to confirm that planning is independent of the pull-request run. Note
the push, admission, and first eligible job start times so queue delay and
runner availability are visible. Confirm independent anchor advancement when a run with
mixed environment results occurs.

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

### Should a lost-runner rerun displace a newer pending request? (resolved by ruling `stale-retry-recovery`)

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

### Is there a start-latency target? (resolved: measured only)

Ruling `start-latency-target`: no target. Each post-merge run records the
time from its triggering push to its first Windows/WSL2 job start in its
run record, and nothing checks it.

### What should R2 retain when CI cannot upload its artifacts?

A replaced request never receives a runner. An attempt can also lose its
runner before admission or final reporting. The approved storage contract
copies CI artifacts into R2, so these cases cannot always produce the two
expected documents. GitHub can report that a request was canceled or an
attempt failed, but it may not know which commit was admitted or why an
unstarted request was canceled.

| Option | Benefits | Costs |
| --- | --- | --- |
| Store only artifact-backed attempts. Later runs may mention earlier cancellations they observed. | Preserves the existing copy contract and needs no additional record type. | Leaves a gap when no artifacts arrive and no later run observes the request. R2 readers cannot distinguish that gap from an ingestion problem. |
| Let protected ingestion write a separate, immutable record of missing artifacts using verified GitHub run and job facts. | Gives operators a durable, attempt-specific explanation when CI could not report. It can link any artifact that arrived and preserve unknown fields. | Extends the approved storage contract. The OS failure reports feature must define and validate the additional record and keep it distinct from coverage evidence. |

**Recommendation.** Use the separate missing-artifact record under the
attempt's existing R2 prefix. Leave the admitted commit, cancellation
cause, and affected cells unknown unless a verified source supplies them.
This keeps runner loss or cancellation visible after GitHub artifacts
expire and preserves the distinction between observed run state and test
proof.

**Decided** (ruling `missing-artifact-record`): the separate record,
marked as carrying no artifacts and never counted as passing evidence.
