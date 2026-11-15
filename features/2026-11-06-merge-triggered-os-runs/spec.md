---
kind: feature
name: merge-triggered-os-runs
date: 2026-11-06
status: finalized-spec
depends-on:
  - 2026-11-06-any-host-evidence
  - 2026-11-06-windows-wsl-test-failures
related:
  - 2026-11-13-r2-evidence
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
implemented: false
---

# Prove Windows and WSL2 right after merge

## Why

Windows and WSL2 currently wait for a nightly, so a merged defect can sit for up
to a day. Start their missing work after each update to `main`, while reusing
qualifying results from any authorized host. Repeated merges must neither
cancel useful work already running nor leave skipped changes untested.

## Outcome and boundaries

A push to `main`, including a direct push, immediately requests Windows and
WSL2 validation. Work starts when its queue is available; “immediately” does
not promise that a hosted runner is immediately available. Each run uses a
pinned commit and executes only required work that verified evidence does not
already satisfy.

Merge gating is unchanged (`ci-gate` stays a policy-free fold); a failing
post-merge job still fails its own run.

“Linux and macOS are not retested” means qualifying passing work is reused;
required Linux/macOS work without proof still runs under the existing push
policy. WSL2's Linux-built test archive is compilation work, not a Linux test
run.

This feature depends on `2026-11-06-any-host-evidence` for the shared verifier,
authoritative evidence store, durable reports, retry ordering, and outage
behavior. It also depends on the repaired execution paths from
`2026-11-06-windows-wsl-test-failures`. It changes scheduling, not evidence
qualification or platform capabilities. Automated fix pull requests belong to
`2026-11-06-os-failure-reports`; release readiness and release triggers belong
to `2026-10-27-release-process`.

## Scheduling and queued work

The following rules apply to whichever queue arrangement the author selects
under Open Questions.

- Add `push` to the Windows and WSL2 `events` in
  `.github/ci/environments.json`. Keep ordinary pull requests unchanged,
  preserve the explicit `ci:all-os` option, and preserve full-workspace manual
  dispatch. The event table remains the scheduling authority.
- Let active post-merge work finish. Keep at most one pending request per
  queue, replacing pending work with a request for the current `main` head.
  A replaced request is superseded, never passed. Manual cancellation and
  runner loss leave unfinished work outstanding.
- Remove the current workflow-level cancellation behavior from the
  post-merge execution path. Changing a nested job's concurrency alone is
  insufficient when its parent workflow can still be canceled by a merge.
  Pull-request updates may continue canceling obsolete pull-request runs.
- Acquire the execution slot before final planning and evidence resolution.
  Pin the current `main` head at admission and record it as the tested head;
  never switch the checkout while tests execute. A delayed older request must
  not move the tested head backward. Preserve the originating event commit
  separately when it differs from the admitted head.
- Use the canonical planner once per admitted execution request. Every build,
  test, audit, and report consumes that resolved plan. A dispatcher may manage
  requests, but must not independently select packages or tests.
- Recheck qualifying evidence at admission so an earlier run or a developer's
  completed run can satisfy pending work. Preserve the prerequisite's
  snapshot and publication checks for concurrent evidence updates.

[GitHub's concurrency controls](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/control-workflow-concurrency)
can retain one active and one pending request without canceling active work.
They do not by themselves ensure that the retained request tests the current
Git head or includes changes from replaced requests. Those are planner and
admission responsibilities, not assumptions about queue arrival order.

## Carry unfinished coverage forward

A **cell** is one package, environment, and required activity, such as Level 1
tests. Store and reuse results by `{package, environment, gate}`; package areas
only group the display. Windows and WSL2 retain separate coverage boundaries
and evidence even if they share a queue.

For each environment, extend the existing nightly coverage-anchor mechanism
so post-merge and recovery runs can both supply and consume coverage. An
anchor identifies an ancestor commit and the coverage that was actually
proved there. Select changes from that environment's verified anchor to the
admitted head, not just from the push event's immediately preceding commit.
Use the shared verifier to reuse equivalent cells within that selection.

For example, merge A changes package X, its pending run is replaced, and merge
B changes package Y. The run admitted at B must consider both X and Y. If X
already has qualifying proof, reuse it; otherwise execute it. A change that
was introduced and reverted before admission need not run on the final tree,
but no result may claim the skipped intermediate tree passed.

Preserve the existing anchor protections:

- No qualifying ancestor or unavailable history means a visible full eligible
  coverage fallback for that environment, followed by normal per-cell reuse.
  Never silently fall back to the latest push diff.
- Coverage-policy changes select newly required work even without source
  changes. New qualifying failures or unresolved pass/fail conflicts reopen
  inherited cells according to the shared verifier.
- Failed, canceled, or incompletely published work cannot advance a successful
  coverage boundary. Retain individually completed cell proof from a partly
  failing run so it need not execute again.
- Accepted capability gaps remain distinct from passes. Preserve their owner,
  expiry, and existing governance; scheduling does not provision new backends
  or settle whether gaps permit release.

Do not make one environment's successful boundary depend on the other
finishing successfully. Generalize the current schedule-only certification,
observation publication, and recovery paths for merge-triggered runs. Evidence
from an old successful nightly is usable only under the shared verifier's
compatibility rules, not merely because the workflow was green.

## Reuse and start latency

A successful pull-request run proves only the environments and work it actually
covered. Keep the existing proven-event mechanism so reusing Linux/macOS does
not suppress newly scheduled Windows/WSL2 cells. All-OS pull-request proof or
host proof can satisfy those cells when the verifier accepts it.

Today the scope job waits for the prior pull-request validation job, which may
wait up to 90 minutes. Do not put missing Windows/WSL2 work behind that wait.
Resolve those environments independently of the Linux/macOS wait while keeping
one canonical plan for each execution request. Keep the wait where it prevents
duplicate Linux/macOS execution.

WSL2 remains an archive consumer. Reuse a compatible retained Linux archive
when available, otherwise schedule its build producer. The plan distinguishes
producer-only Linux work from Linux validation cells. A passing Linux run is
not WSL2 execution proof, and native WSL2 work does not satisfy an archive-only
cell. Preserve existing relocation and build-compatibility checks.

## Results and recovery

Record every attempt's commit, environment, selected cells, execution mode,
run/attempt identity, and durable diagnostic references through the prerequisite's
store contract. Do not introduce a second result store or failure-ordering rule.

- Run test gates with `--no-fail-fast` where supported, and disable matrix
  fail-fast so an unrelated package or environment can finish. Keep existing
  timeouts; this does not promise every test runs after a crash or build failure.
- Record compilation failures, archive-production failures, provisioning errors,
  timeouts, cancellations, and incomplete publication separately from test
  failures. Attribute a shared archive failure to its producer and affected
  consumers; do not fabricate failed WSL2 test identities.
- Preserve successful and failed completed cells even when another cell fails.
  If no test process ran, retain the attempt diagnostics without inventing
  completion proof. Retry links and surviving failures follow the shared
  verifier, never upload time or a search for the latest passing run.
- Publication failure remains visible and retains proof for upload retry.
  Recovery imports durably retained attempts before deciding what needs
  execution. An unavailable store cannot prove a pass or that no failure exists.

Keep the nightly as a recovery request for the current `main` head. It uses the
same queues, planner, verifier, and coverage boundaries as post-merge work;
with no missing proof it schedules no test execution. It catches lost triggers,
interrupted work, and failed publication even if no further merge arrives.
Keep `just ci-seed` as an optional way to supply missing proof, with its existing
Level 1 limit; rename its nightly-only descriptions to describe post-merge and
recovery use. Do not build a separate recovery scheduler.

For each observed `main` update, report the admitted head and whether its
request is pending, running, finished, or superseded. Report cell proof
separately as passed, failed, conflicting, unproved, unavailable, or accepted
gap, with references to reused proof. “Unchanged” requires verified equivalent
inputs. “Superseded” only means a later head took over the work; it grants no
pass to the earlier commit. A zero-work plan explains the evidence or unchanged
coverage it relied on. Downstream reporting consumes these records; opening
fix or release pull requests is outside this feature.

## Implementation and documentation

This is more than an event-table edit: update cancellation, admission, scope
selection, coverage certification, and durable publication together. Keep
changes to the current Python planner minimal until
`2026-11-06-rust-ci-planner` replaces it, as decided 2026-11-07. The successor
must preserve these scheduling rules. Use the prerequisite's Rust evidence
client rather than adding Python evidence-qualification logic.

Inventory consumers of CI completion, including the existing release workflow
that listens for a successful push run. Splitting execution must not let an
empty coordinator masquerade as Windows/WSL2 proof, change required check names,
or create duplicate release proposals. Keep current release policy until its
own successor lands; do not add all-OS release authorization here.

When implementation lands, update `docs/topics/ci-cd.md`, relevant pages under
`docs/cicd/`, `.github/ci/README.md`, `CLAUDE.md` (its event table), and the
rust-devops and os skills where cadence or recovery descriptions change.
Document required format changes and reader compatibility in
`docs/cicd/schema-versions.md`. Event-list edits alone need no schema bump.

Do not reuse nightly duration figures as measurements of scoped post-merge
runs. Mark historical figures with their original scope and refresh estimates
from actual executing cells after rollout.

## Verification and acceptance

Implementation uses the rust-testing skill, test toolkit, canonical Just
recipes, nextest where applicable, focused workflow/planner contract suites,
and `actionlint`. Prefer synthetic histories and fake evidence over hosted
full-workspace runs.

**Load spike, resolved by design.** The draft asked whether about 1.7 merges
per merge day against runs of 3 hours or more would starve `main` or deepen
the queue. Under the rules above neither can happen: active work is never
canceled, queue depth is bounded at one pending request per queue, and
cumulative coverage carries replaced work forward. What remains is latency,
which is measured from real runs after rollout rather than modeled.

Acceptance requires:

- A merge or direct push requests both OSes; prior Linux/macOS proof suppresses
  only matching work. Missing Windows/WSL2 work is not delayed by the
  pull-request validation wait. Ordinary pull-request scope is unchanged.
- Three rapid updates leave active work running and bounded pending work;
  admission selects the current head. Replaced work is included through the
  per-environment coverage boundary. Test a delayed older request as well.
- A failed or canceled run, distinct OS anchors, no usable anchor, reverted
  changes, coverage-policy changes, and a failure reopening inherited work
  all produce the correct canonical cells without duplicate selection logic.
- A second environment's failure does not prevent storing the first one's
  success. Compilation, producer, provisioning, and test failures remain
  distinguishable; unrelated work continues and absent tests never count as
  completed. Publication recovery preserves both passes and failures.
- A recovery request and a merge request cannot execute duplicate concurrent
  work for the same queue. A fully proved head executes no tests; a lost run
  is recovered at the nightly even without a new merge.
- WSL2 requests only its missing archive/build work and execution; the producer
  claims no WSL2 test coverage. Existing gaps remain gaps.
- Workflow cancellation, required check identities, and release-workflow
  completion handling match the selected queue arrangement. Update their
  focused contracts in the same implementation.

## Open Questions

### Must Windows and WSL2 progress through independent queues?

**Ruled 2026-11-12 (`post-merge-queue`):** One shared post-merge queue for Windows and WSL2: at most one active and one pending post-merge run, each OS's results still certified on their own. It keeps the area fan-out and the shared WSL2 archive build without a second scheduler.

The draft says one run per OS at a time. Today's workflow fans out by package
area behind a shared scope/build stage, so per-OS queues mean restructuring the
execution boundary; an OS-wide lock on individual cells would replace pending
package work and lose coverage.

1. **One shared post-merge queue (recommended).** Admit one pinned head and one
   plan, run both OSes' cells in parallel, then admit the latest pending head.
   Keeps the shared archive build and area audits; the faster OS waits for the
   slower one before the next head. Each OS's results are still certified
   independently.
2. **Independent Windows and WSL2 queues.** One execution request and canonical
   plan per environment, including its producers. Either OS advances alone, at
   the cost of splitting shared stages and area audits and coordinating archive
   reuse and completion consumers.
