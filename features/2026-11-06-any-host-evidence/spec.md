---
kind: feature
name: any-host-evidence
date: 2026-11-06
status: human-in-the-loop
depends-on:
  - 2026-11-13-r2-evidence
related:
  - 2026-11-18-evidence-pipeline-readiness
next_spec: 2026-10-06-archive-guard-full-tree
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
  - id: merge-evidence-policy
    decided_by: Ken Snyder
    decided_on: 2026-11-08
    decision: >-
      Keep the current merge policy. Linux and macOS decide whether a pull
      request may merge; Windows and WSL2 evidence visible on a pull request is
      reported, never blocking. Windows and WSL2 are proven after merge, failures
      are fixed forward, and all-OS evidence on a main commit opens the release
      pull request.
  - id: accepted-gap-readiness
    decided_by: Ken Snyder
    decided_on: 2026-11-08
    decision: >-
      In this feature an accepted capability gap is reported as a gap and never
      as a pass. Whether a gap satisfies all-OS release readiness is decided by
      2026-10-27-release-process.
  - id: evidence-outage-readiness
    decided_by: Ken Snyder
    decided_on: 2026-11-08
    decision: >-
      No new blocking check is added, so a store outage cannot block a merge.
      Unavailable evidence is reported as unavailable and the required Linux
      and macOS work executes.

  - id: merge-evidence-policy-release-pr
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      Restates merge-evidence-policy. Keep the current merge policy. Linux and
      macOS decide whether a pull request may merge; Windows and WSL2 evidence
      visible on a pull request is reported, never blocking. Windows and WSL2
      are proven after merge and failures are fixed forward. When every OS is
      proven at main's current commit, the post-merge workflow opens a draft
      Release PR, and publication starts only when the author accepts it
      (ruling release-pr-approval of 2026-11-13-r2-evidence).

  - id: new-proof-format-home
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      The new checkout, execution, activity, and coverage proof is stored as a
      separately versioned section of r2's cell_record wrapper, tied to the
      original observation ID. Observation version 3 records, their bytes,
      and their IDs are unchanged; there is no observation version 4.

  - id: ci-all-os-blocking
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      Keep today's behavior: when a pull request carries the ci:all-os
      label, its Windows and WSL2 jobs feed ci-gate and a failure blocks
      that pull request. This is the one documented exception to merge-
      evidence-policy; unlabeled pull requests merge on Linux and macOS
      alone.

  - id: resolved-plan-version
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      The resolved plan moves from version 7 to version 8. A version 8
      plan always carries the pre-reuse reporting requirements and the
      selected fresh-output guards, including empty selections; a reader
      that receives version 7 treats those facts as unknown and runs the
      guards. Readers and mirrors change together under the CI schema-
      version rules. This is separate from new-proof-format-home, which
      concerns the cell record, not the plan.
---

# Evidence counts wherever it was produced

## Revision of 2026-11-19

This draft now builds on `2026-11-13-r2-evidence`, which absorbed the
earlier Rust-client specification and replaced its Worker service with
direct R2 storage. Hosts submit evidence through Git, and protected GitHub
Actions jobs verify submissions and write them to R2. The readiness audit
in `2026-11-18-evidence-pipeline-readiness` identified work already owned by
that prerequisite and prerequisites still needed for cutover. The existing
implementation plan predates this revision and must be replanned.

The author settled where new proof belongs on November 19. The versioned
proof goes inside the stored cell record and points to the original
observation ID. Observation collection version 3 stays intact. Whether the
resolved plan also needs a new version is not yet ruled (see
[Open Questions](#open-questions)).

The author also confirmed the release approval step. Once every required
release cell has passing proof for the current main commit, the post-merge
workflow opens a draft Release PR. Publication follows the author's acceptance.
A newer merge closes the old draft. The release rules require a real pass
for each required cell, including any cell with an accepted capability gap.

## Why

Tests run on developer machines, remote build hosts, and hosted CI. A result
should count when it proves the required work, regardless of which of those
places produced it. Today remote Windows and WSL2 recording is restricted to
clean, unfiltered archive runs through the cross-check recorder. Other local
paths already produce reusable evidence; this change makes qualification
consistent rather than assuming all host evidence is currently rejected.

## Outcome

Under R2 authority, a complete, passing run from clean committed inputs can
satisfy a matching **cell**, identified by its Cargo package, environment,
and gate. A gate is a required activity
such as lint, compilation checking, or a test tier. Reuse lasts while the cell's
inputs and coverage requirements match and no unresolved qualifying failure
blocks it. Host names and entry commands identify where the result came from.
Qualification compares the work performed and the environment that performed it.

```mermaid
flowchart TD
    Run[Any host runs planned work] --> Submit[Submit immutable attempt and proof<br/>evidence/inbox/id, or CI artifacts]
    Submit --> Ingest[Protected ingestion verifies<br/>and writes to R2]
    Submit -.->|open host submissions only| Verify
    Ingest --> Verify{Inputs, environment, coverage<br/>and proof match?}
    Verify -->|no| Missing[Required work remains unproved]
    Verify -->|yes| Resolve{Resolve passes and failures}
    Resolve -->|passing evidence survives| Reuse[Reuse without rerunning]
    Resolve -->|failure or conflict survives| Required[Required cell still needs a passing retry]
```

A commit identifies where an attempt ran. Git history establishes
reachability, coverage boundaries, and the order of failures. A merge or
documentation change avoids reruns only when verified
inputs remain equivalent. Version, manifest, and lockfile changes go through the normal input checks.
The release workflow's approved handling of generated Release PR edits
remains a separate release rule.

## Scope and prerequisite boundary

Build on the Rust evidence client and the R2 evidence store delivered by
`2026-11-13-r2-evidence` (the prerequisite). That prerequisite preserves
current qualification rules; this specification intentionally broadens
producer eligibility. Use its submission and ingestion path, validation on
read, final version check, blob-backed reports, retry, and outage contracts
rather than adding another acceptance path.

**Owned by the prerequisite and required here once cutover is complete**

- The pull-request flow in which the developer's host proves its own OS and
  PR CI runs the remaining Linux/macOS cells, with PR evidence under
  `prs/{number}/` and pre-PR evidence under `branches/{branch-digest}/`,
  promoted into `main/` after merge.
- Narrowed test-input lookup that probes the same filter/tree key under all
  four environments and never credits a full-tier cell (the prerequisite's evidence lookup and freshness contract).
- Durably retrievable reports: report, listing, and completion bytes are
  content-addressed blobs in R2, verified against the original digests.
- Lint/check proof recorded as a typed `command_observation` member of the
  cell record. Release readiness may consume it. Ordinary
  scheduling does not yet reuse it (see *Which activities can reuse host
  evidence?*).
- Submissions: hosts push `evidence/inbox/{id}` branches, planning reads open
  submissions before they are ingested, and only protected Actions jobs write
  R2.

**Host eligibility and storage scope.** The prerequisite assigns a submission
to its storage scope using the verified commit and repository context.
Any eligible submission tied to a verified commit reachable from
`origin/main` may be stored under `main/`. Other submissions use their
verified PR or branch scope. The producer label, including `rig`, is provenance.
PR readers combine eligible main, PR, and source-branch candidates. Main
readers use main-scope candidates, including eligible inbox submissions,
and evidence the prerequisite promotes from merged PRs. Promotion must
verify that the PR merged and that inputs still match, including for squash
and rebase merges. Only protected workflows advance coverage anchors and
release pins.

- Keep stored identity keyed by `{package, environment, gate}`. Package areas
  group the display only.
- Remove special eligibility based solely on the `rig` producer kind, a remote
  worktree location, or invocation through `cross-check`.
- Retain clean committed inputs, complete execution, verifiable reports,
  required backends, feature selection, and environment compatibility.
- Keep event scheduling in the canonical resolved plan. Looking up deferred
  Windows or WSL2 evidence creates no execution work. Changes to what runs
  after merge belong to `2026-11-06-merge-triggered-os-runs`.
- Keep the ordinary pull-request merge policy. See [Open Questions](#open-questions)
  for explicitly requested all-OS runs. The release process decides whether
  the evidence this feature supplies is enough to authorize publication.

## Qualification contract

The verifier compares the recorded and requested commits using Git objects
and the canonical plan. It checks the package and its build dependencies,
the configuration and recipes the gate uses, and the required coverage.
Coverage includes features, target kinds, compatible tools and build
settings, selected tests, required companion checks, and test backends.
When the package's input set cannot be established, keep the prerequisite's
exact-tree fallback. Missing Git objects or unverifiable requirements
leave the cell unproved and produce a reason.

An eligible producer must establish:

1. The tested checkout matches the recorded committed tree before execution
   and remains unchanged through completion. Reject relevant untracked or
   ignored input contamination; generated build outputs are not source changes.
   Reuse the runner's isolated checkout where available. When recording from
   a shared checkout, protect committed inputs for the duration or run from
   a separate snapshot of them. Before/after checks alone can miss a file
   that changes and is restored mid-run. Record both checks and validate
   the reports. If the runner detects a change or cannot establish input
   isolation, retain the attempt for inspection.
2. The actual execution environment matches the plan's environment contract.
   Use `sniff` for discovery. Native Windows, WSL2, Linux, and macOS remain
   distinct. Cross-compilation is compile proof only; an x86_64 requirement is
   not automatically satisfied by an arm64 run on the same OS.
3. For tests, the expected listing, completion record, and reports prove the
   full selection under existing ignored-test and approved-skip rules. For a
   command such as lint, use the planned invocation and verified command
   completion. Missing work, interruptions, and capability gaps leave the
   cell unproved. Terminal and browser tests must keep windows from gaining
   focus.
4. Reports and completion proof are digest-checked and durably retrievable by
   other readers as R2 blobs (or, before ingestion, as the bytes carried in
   an open inbox submission). A path present only on the producing machine
   cannot qualify elsewhere. Ingestion checks the GitHub actor who pushed
   the host submission against the prerequisite's live merge-rights policy.
   CI evidence must come from its verified originating run. Every
   reader then validates what it reads (shape, identity, retry graph, digests)
   and applies ingestion's authorization and proof checks read-only to open
   submissions. Validation checks the submitted records for consistency.
   Trust that work actually ran comes from the authorized GitHub submitter
   or the verified originating CI run. Keep the prerequisite's restrictions
   on fork artifacts and secrets.

Before starting, the shared runner prints the planned cells, execution mode,
and any known reason the run cannot earn reuse. It revalidates after running;
preflight is not a promise that a later upload or completion check will succeed.
Dirty-tree smoke runs remain useful and may run with a clear warning. Hosts
do not write R2; they submit. A submission that fails to push retains the
attempt and proof locally for an explicit retry and does not report success;
a pushed but uningested submission waits in the repository (Git is the
queue) and is reported as submitted, not as stored.

A manually filtered run cannot satisfy a whole-tier cell. The planner can
require only the tests that read a changed input file. For that case, preserve
the existing allowance for a matching filter on the exact tree from any
supported environment. Ordinary test tiers require proof in their planned
environment. Preserve the existing local execution constraints after applying
evidence. When proof is missing for a cell with an explicit execution ban,
surface the constraint through the existing hook policy.

## Execution mode is part of what was proved

**Reader's note:** removing an arbitrary archive requirement and removing
archive portability coverage are different changes. An archive run executes
prebuilt binaries away from the builder's paths. A native build can pass while
hiding a broken compile-time fixture path, so the modes are not interchangeable.

Native builds qualify for cells whose execution contract permits native work,
including native Windows cells. For an archive-only contract, such as today's
WSL2 environment, retain verified archive execution, relocation safeguards,
and builder/runtime compatibility. A native WSL2 result can be retained for
inspection but cannot replace that cell's archive proof. Archive execution
proves behavior on the consumer, not compilation there.

The verifier compares the execution requirement carried by the plan rather
than hardcoding a list of special producer names. Changing WSL2 to permit native
execution would require a separate explicit coverage decision and mitigation
for lost archive-path coverage. No exploratory or performance spike is needed
to establish this already documented distinction.

## Failures, retries, and concurrent runs

Keep immutable passing and failing attempts. Preserve the prerequisite's
ordering: strict descendant commits and valid explicit retry links establish
supersession; timestamps, upload order, and a query for the latest pass do not.
Same-commit attempts without retry links and attempts on divergent histories
remain unordered. A surviving failure or mixed pass/fail conflict prevents
reuse; a later upload of an old pass cannot clear it.

A deliberate retry records its predecessor before starting. The retry must
prove the same cell with matching inputs and coverage, under the
prerequisite's original-context and cycle checks. For test observations,
matching cell keys alone cannot link separate original collections. When
several independent failures survive, a retry clears only the predecessors
the existing rules allow it to supersede. A failure that meets the existing
relevance checks stays visible even when its report bytes or the new
passing-proof section are unavailable.

Before applying reuse, recheck every consulted R2 index version (ETag) or
recorded absence across the eligible storage scopes. Recheck the complete
set of eligible open inbox refs at their commit IDs, including additions,
removals, and moves. A submission can disappear after ingestion makes its
record visible in R2. Read the inbox set before reading indexes and check
the inbox set before the final index check so that handoff cannot silently
hide a visible failure. Collect candidates from both sources, deduplicate
the same observation while preserving its verified context, and resolve
the combined set. This also applies when lookup probes other environments
for a narrowed test-input cell.

If a source changes, retry evaluation within the prerequisite's bound.
If a required source remains unreadable or versions keep changing, report
the affected coverage as unavailable and leave required work scheduled.
Apply the same version check to advisory reporting and label it with the
head it evaluated. A write after the last check can affect the next
evaluation. Readers never delete or supersede an attempt as a side effect of
reuse.

**Reader's note:** the earlier suggestion to drop retry links is removed.
Concurrent hosts have no trustworthy universal run order. Keeping explicit
retry relationships prevents an unrelated flaky pass from hiding a failure,
without a new spike or a new failure-resolution algorithm.

## Which activities can reuse host evidence?

A host can substitute for scheduled work when its proof covers the same
requirements. Extend producer proof before enabling reuse for an activity.

| Activity | Decision and required proof |
|---|---|
| L1 and L2 tests | Reuse complete matching test coverage, including required terminal backends and existing skip rules. |
| Browser tests | Reuse only with the planned browser/runtime and complete reports; a host without the required browser cannot claim coverage. |
| Lint | Allow reuse on the planned environment. The prerequisite already records lint proof as a `command_observation` (invocation, result, status and completion references; no synthetic test counts) and keeps scheduled lint executing. This spec lets scheduling reuse that proof, adding to it only what it does not already bind among the exact command, tools, and relevant configuration. |
| Compile checking | Allow reuse only for the target kinds and build settings actually checked. Preserve the existing substitution for a passing whole-tier, own-environment native L1 where the planner already allows it. Direct command proof must cover the requested targets. Neither archive execution nor a narrowed L1 qualifies for substitution. |
| Checks that compile unchanged reverse dependencies | Keep non-reusable in this change. Their full consumer input closure is not yet the package cell's reuse identity; crediting package-only proof would miss consumer changes. |
| Companion suites | They are required work attached to a cell, not a separate passing badge. Reuse only when all planned companions have completion proof and matching inputs, tools, and environment. |

A cell with any required activity that lacks proof still executes. Keep
`archive-path-guard` companion cells executable, including lint cells that
only exist to run that companion. Ordinary test reports cannot prove that
the archive-path scan covered the plan's selected files.

Keep Schematic's fresh-output check whenever the original plan would build
`schematic-gen` on an archive producer. The check builds generated clients
with Cargo and is excluded from the archive test listing. The planner records
this work before pruning reused builds, once per selected producer. Preserve
the current fetch, recipe, report upload, and failure propagation, even when
all associated tests reuse. If that producer also builds an archive, run the
check only once and preserve its existing order before the build. An empty
guard selection schedules no guard work.

Lint and direct compile-check reuse intentionally change which scheduled
cells run. The event still determines where each gate is required.
Release readiness can continue to use the prerequisite's exact-head
command proof for dependent compilation with the exact dependent list.
Publication and release approval remain governed by the prerequisite and
`2026-10-27-release-process`.

## Pull-request reporting and merge policy

The planner resolves coverage requirements for the selected change before it
removes reusable work. The report reads those requirements from the same plan,
including Windows and WSL2 requirements deferred on an ordinary pull request.
The advisory portion produces no execution jobs, builds, anchor updates, or
changes to local execution constraints. The event and existing overrides,
including `ci:all-os` and manual dispatch, still select execution. The
post-merge planner still reopens a cell when a matching unresolved failure
invalidates coverage it would otherwise inherit.

Use the existing advisory CI reporting path. For each environment show how
many required cells were evaluated and distinguish passed, failed,
conflicting, unproved, unavailable, and accepted capability gap. An environment
with no required work reads **No cells required**. Report the evaluated head,
consulted index versions and inbox commit IDs, and the coverage scope. Report
evidence availability separately from outcomes so that an outage remains
visible alongside known failures. A changed PR head invalidates the old report
for the new head.

On an ordinary pull request, the existing Linux/macOS jobs determine the merge
gate and execute required work when reusable proof is unavailable. Deferred
Windows and WSL2 results are advisory, including known failures. Keep the
advisory report outside `ci-gate`, which continues to fold blocking job
results without reading evidence. The label that explicitly runs all four
environments raises a separate merge-policy question below.

## Existing commands and rollout

Keep `just cross-check` as the convenience command for remote execution.
Preserve existing defaults and provide an explicit native or archive choice
where supported so a Windows native run can earn credit without using an
unrelated build flag. The shared recorder handles reusable runs from
`ci-local`, the pre-push hook, `cross-check`, `ci-seed`, and hosted CI.
Ordinary package test recipes retain their existing behavior. A command's
name earns no special trust. Continue accepting useful smoke runs while
explaining why they cannot earn reuse.

Keep `just ci-seed` resumable and pinned to a clean `origin/main` checkout.
It reads R2 when it has a read-only credential and reads open submissions
under the prerequisite's checks. Without the credential, report that the
result covers only the inbox and run the rest of the supported work. Keep
the L1 execution limit. List required gates it cannot execute and return
a nonzero status when they remain unproved.

Use one qualification implementation. Store new checkout, execution,
activity, and coverage proof as a separately versioned section of the R2
cell record, keyed to original observation IDs, including the IDs of any
command observations it supplements. Preserve original collections and
command observations. Bind the section to the original cell, head, tree,
and producing context. Attach reports by original reference and verified
digest. The same observation and proof can arrive through both Git and R2.
Conflicting proof for one ID is an integrity error and earns no credit.
Promotion and compaction carry proof with its retained observation and
keep retry predecessors and their required evidence. Retain the
prerequisite's size limits and failure-preserving behavior when a write
exceeds a limit.

**Reader's note.** The stored proof and the resolved plan answer different
questions. The proof belongs to the recorded attempt, so observation
collection 3 stays intact. The plan tells CI what must run. The planner
must supply the pre-reuse reporting requirements and the selected
fresh-output guards, including empty selections. An older plan omits those
facts and could hide required guard execution. The resolved plan therefore moves
from version 7 to 8 (ruling `resolved-plan-version`); update its readers and
mirrors together, following the
[CI schema rules](../../docs/cicd/schema-versions.md#rules-for-changing-a-version).
Keep environment table version 3 by deriving native or archive requirements
from its existing capabilities and build contracts.

Stage readers before writing the new proof section. Where strict readers
reject the changed wrapper, version the cell record and have the updated
reader support both generations. Do not let an older writer strip proof
from a newer revision. Until protected writers and pinned readers can
handle the new format, keep existing recording and scheduling behavior.
An older record may earn credit only when its existing fields and retained
proof establish the same requirements. Unsupported or unavailable proof
leaves the work scheduled and does not authorize release. During
`notes`, keep the existing notes path. During `paused`, retain evidence
and execute the needed work under the prerequisite's pause contract.

Update `docs/cicd/evidence.md`, relevant CI topic pages, command help, the
rust-devops and os skills, and applicable repository instruction files
(`AGENTS.md` and `CLAUDE.md`) when implementation changes their stated rules.
Record departures from this snapshot in the implementation log. This review
changes only the specification; current policy documentation changes with code.

## Preconditions outside the code

This work needs the following before, or alongside, its code. Each is an
operator or merge step, not an agent code task, and the plan sequences it as
such (plan rules of `2026-11-18-evidence-pipeline-readiness`: separate code,
operator and merge phases; preconditions are capability checks, never host
checks; a step that needs `main` names the merge it waits for).

| Precondition | Why and when |
|---|---|
| R2 cutover | Before enabling the behavior, verify that `python3 scripts/ci/evidence_client.py authority` prints `r2` and that protected ingestion on `main` handles inbox submissions. The R2 prerequisite owns both. |
| Read access where supported | Same-repository PR planning uses the prerequisite's read-only bucket credential. Hosts without it use verified inbox evidence under the prerequisite's limited-read contract. A fork PR with no usable evidence still executes its required work. |
| Client release and pin | Merge backward-compatible reader support before requiring the new formats. Release the client through the existing draft Release PR and author approval path. Update its verified pin and compatible callers before enabling new proof writes or requiring the new plan. Keep the old contract usable through that release so the new binary can ship without depending on itself. |
| Windows and WSL2 execution | Verify that the existing validation paths can supply native Windows and relocated WSL2 archive proof. Reuse qualifying coverage and run only missing work. Report a missing capability or result as incomplete validation. |

## Verification and acceptance

Use the repository's rust-testing skill and test toolkit, nextest, and canonical
Just recipes. Favor frozen plan/attempt fixtures and a fake store over live
credentials or extra CI environments.

Acceptance requires:

- The same complete proof qualifies from local, remote, and hosted producers
  when environment and execution requirements match. Wrong architecture,
  native Windows versus WSL2, incompatible builds, dirty/changing inputs,
  filtered subsets, and missing proof are rejected with specific reasons.
- Native Windows execution qualifies without an arbitrary archive restriction;
  a native WSL2 run does not satisfy an archive-only cell. Archive consumers
  retain relocation checks and do not claim native compilation.
- Input changes, features, required companions/backends, target kinds, narrowed
  exact-tree filters, legacy data, and unavailable reports are covered by
  decision tests. A docs-only or merge commit reuses only equivalent inputs.
- Newer failures, valid retries, same-commit unordered attempts, and
  divergent histories resolve independently of clock order. Cover an inbox
  failure published during a read, removed after ingestion, and present in
  both sources. Test a legacy failure with missing proof, duplicate or
  conflicting proof for one observation, and freshness retries exhausting.
- Lint/check reuse requires verified command completion. A test run that
  reuses every eligible cell still preserves dependent compilation,
  archive-path scans, and required Schematic guards. Check an empty guard
  selection and a run with an archive build to prove the guard runs once
  when selected. Verify old and new readers and the staged rollout.
- Pull requests show deferred evidence without scheduling deferred work.
  Reporting has focused tests for missing, failing, conflicting, and
  unavailable deferred evidence, and a source change with no required
  work in one environment. Advisory reporting has no effect on merge
  outcomes. Verify that approved gaps stay distinct from passes.
- Shared producer/verifier behavior works on macOS, Linux, native Windows,
  and WSL2, reusing qualifying evidence. This is portability verification,
  not a new all-OS CI workflow or benchmark program. The documented
  archive relocation requirement and the existing storage bounds settle
  the scope here. No performance spike is required.

## Open Questions

### What evidence should block a merge?

**Ruled 2026-11-08: Linux and macOS decide merges; Windows and WSL2 are proven
after merge and fixed forward.** This is the current policy, and this feature
does not change it.

```mermaid
flowchart TD
    PR[Pull request] --> LM{Linux and macOS proven?<br/>evidence from any host, or CI}
    LM -->|no| Fix[Fix on the pull request]
    LM -->|yes| Merge[Merge to main]
    Merge --> WW[Windows and WSL2 run for<br/>whatever has no evidence yet]
    WW --> All{All four OSes pass?}
    All -->|yes| RPR[Publish check opens<br/>a draft Release PR]
    RPR -->|author accepts| Rel[Publication starts<br/>no further tests]
    RPR -->|newer merge into main| Closed[Release PR closed]
    All -->|no| OSPR[Fix pull request for the failing OS]
    OSPR --> Host[Fix on that OS; its local run<br/>submits evidence]
    Host --> PR
```

- Any host may submit evidence for its own OS. A Windows or WSL2 host that
  validated its OS locally supplies evidence that the post-merge run reuses
  instead of testing again.
- Windows and WSL2 evidence visible on a pull request, including a known
  failure, is reported and does not block the merge.
- **Accepted capability gaps** are reported as gaps, never as passes. Whether a
  gap satisfies all-OS release readiness belongs to `2026-10-27-release-process`.
- **Store outage:** no blocking readiness check is added, so an outage cannot
  block a merge. Unavailable evidence is reported as unavailable, and the
  required Linux and macOS work executes.

The post-merge runs belong to `2026-11-06-merge-triggered-os-runs`, the
per-OS fix pull request to `2026-11-06-os-failure-reports`, the publish check
and the draft Release PR it opens to `2026-11-13-r2-evidence`, and the
Release PR's content to `2026-10-27-release-process`.

The diagram above shows the draft Release PR the author accepts to publish,
per the prerequisite's ruling `release-pr-approval` and this spec's ruling
`merge-evidence-policy-release-pr`, which restates `merge-evidence-policy`
with that ending (restated 2026-11-19). An earlier draft of this section
showed direct release under `publish-means-release` and asked for a
restatement (`merge-evidence-policy-direct-release`); the restated ruling
resolves it.

Rejected alternatives: blocking a merge on a known Windows/WSL2 failure (a
Windows-only flake would hold up unrelated merges that the post-merge cycle
already handles) and requiring one fully proven OS (weakens the Linux/macOS
requirement).

### Should an explicit all-OS pull request block on Windows or WSL2?

The author confirmed Linux and macOS as the merge requirement and said
Windows and WSL2 evidence shown on a pull request is advisory. That settles
ordinary pull requests, where those OSes are deferred. A pull request
labeled `ci:all-os` explicitly runs both additional environments. The current
workflow sends the resulting package jobs and their coverage audits through
the same required merge check. This review needs a ruling on those executed
results. Advisory reporting has no effect on the merge either way.

| Option | Pros | Cons |
|---|---|---|
| Keep the current behavior for `ci:all-os`. An execution failure on either explicitly requested OS can block that pull request. | Preserves what the label does today and lets an author require all four environments when reviewing a change. The ordinary merge path and post-merge recovery stay the same. | A Windows or WSL2 failure can block merges while the label is active. The Linux/macOS-only rule needs to state this exception. |
| Make Windows and WSL2 advisory even when the label runs them. | Applies a Linux/macOS-only merge rule to every pull request, while still collecting early Windows and WSL2 results. | Changes the label's effect and requires workflow changes so failures in those jobs and audits stay visible while remaining outside the required merge check. |

**Recommendation.** Keep the current behavior for `ci:all-os` and document
the exception. Applying the label is an explicit choice to run additional
checks, and preserving their existing effect keeps this evidence feature
from changing merge enforcement. Ordinary pull requests continue to merge
based on Linux and macOS.

### Does the resolved plan need a new version? (needs ruling)

Ruling `new-proof-format-home` settled where the new proof is stored; it did
not settle the resolved plan. The plan must now carry the pre-reuse reporting
requirements and the selected fresh-output guards (including empty
selections), and a reader of plan 7 would not see them. For example, a plan
that prunes every reused Schematic test but omits the guard row could let the
fresh-output check silently stop running.

| Option | Pros | Cons |
|---|---|---|
| Bump the resolved plan to version 8 and update its readers and mirrors together. | Old readers refuse a plan they cannot fully honor; guard execution cannot vanish silently. | One more coordinated schema change in the rollout. |
| Keep plan 7 and express the new facts in fields existing readers ignore. | No schema bump. | An older reader can drop guard rows without noticing. |

**Recommendation.** Bump to version 8, as the earlier recommendation
anticipated when guard rows cannot be expressed in plan 7.
