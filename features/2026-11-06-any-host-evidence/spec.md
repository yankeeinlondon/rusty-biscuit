---
kind: feature
name: any-host-evidence
date: 2026-11-06
status: draft-spec
depends-on:
  - 2026-11-13-r2-evidence
related:
  - 2026-11-18-evidence-pipeline-readiness
next_spec: 2026-11-06-merge-triggered-os-runs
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
reviewed_on: 2026-11-08
review_iterations: 0
implemented: false
needs_rulings: true
required_rulings:
  - id: merge-evidence-policy-direct-release
    question: >-
      The merge-evidence-policy ruling ends "all-OS evidence on a main commit
      opens the release pull request", which contradicts ruling
      publish-means-release of 2026-11-13-r2-evidence (direct release, no
      release pull request). Restate it for direct release?
    recommendation: >-
      Yes. Recommended wording: "Keep the current merge policy. Linux and
      macOS decide whether a pull request may merge; Windows and WSL2
      evidence visible on a pull request is reported, never blocking. Windows
      and WSL2 are proven after merge and failures are fixed forward. When
      every OS is proven at main's current commit, the post-merge workflow
      releases directly (ruling publish-means-release of
      2026-11-13-r2-evidence); there is no release pull request."
  - id: new-proof-format-home
    question: >-
      This spec adds required execution, checkout (before/after), activity and
      coverage proof to passing observations. The earlier plan put them in a
      new observation collection version 4 and resolved plan 8; r2 keeps
      collection 3 and resolved plan 7 and carries additional proof (for
      example command_observation) as typed members of its cell_record
      envelope. Where does the new proof live?
    recommendation: >-
      As a separately versioned typed member of the cell_record envelope
      (bumping cell_record per docs/cicd/schema-versions.md), bound to the
      original observation ID; no collection 4, original v3 bytes and IDs
      unchanged. Resolved plan stays 7 unless the per-environment execution
      contract or the standalone guard rows cannot be expressed in it, in
      which case the plan names the bump and every mirror it touches.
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
---

# Evidence counts wherever it was produced

## Revision of 2026-11-19

This spec was written against `2026-11-06-rust-evidence-client` and a
Worker-backed store. That spec is abandoned: `2026-11-13-r2-evidence`
absorbed it, replaced the Worker with direct R2 access, and on 2026-11-19
changed how evidence reaches R2 (its rulings `actions-central-writer`,
`submission-trust-by-merge-rights`, `planning-reads-inbox`,
`availability-not-host-roles`, `operator-work-in-actions`,
`secrets-before-merge`, `retirement-token`). The audit in
`2026-11-18-evidence-pipeline-readiness` found that r2 also delivered part of
this spec's scope. This revision re-bases the spec on r2; the existing plan
was written before it and must be replanned.

What changed, and where:

- **Prerequisite.** `depends-on` is now `2026-11-13-r2-evidence`. *Scope and
  prerequisite boundary* lists what r2 already delivers and what remains here.
- **No host writes.** GitHub Actions is the only writer of evidence. Hosts,
  test rigs, `ci-seed`, and `cross-check` push an `evidence/inbox/{id}`
  submission branch; protected ingestion verifies and writes it. Restated in
  *Outcome* (diagram), *Qualification contract* item 4 and the publication
  paragraph after it, and *Existing commands and rollout*.
- **Producer authorization.** "Authenticated store roles" is replaced by r2's
  model: ingestion verifies each submission (the pushing actor may merge into
  the default branch, resolved live from GitHub), and every reader validates
  on read. *Qualification contract* item 4.
- **Freshness.** The "fresh store snapshot" and "evidence revision" rules are
  replaced by r2's final version check (index ETags rechecked before a
  decision is applied). *Failures, retries, and concurrent runs* and
  *Pull-request reporting and merge policy*.
- **Formats.** The earlier plan's observation collection 4 and resolved plan
  8 are superseded by r2's `cell_record` envelope (collection 3 and resolved
  plan 7 unchanged). Where the new proof lives needs a ruling
  (`new-proof-format-home`). *Existing commands and rollout*.
- **Rig eligibility.** Reconciled with r2: no producer kind earns or loses
  eligibility; `main/` placement is decided by ingestion from the verified
  commit, not by producer kind. *Scope and prerequisite boundary*.
- **Release.** Release is direct from the publish check (r2's
  `publish-means-release`), not a release pull request. The diagram and prose
  in *Which activities can reuse host evidence?* and *Open Questions* are
  corrected; the `merge-evidence-policy` ruling text is left as the author
  recorded it, and a restatement is requested
  (`merge-evidence-policy-direct-release`).
- **Preconditions.** A new section, *Preconditions that are not code*, names
  what this work needs beyond code so the plan can sequence it as operator
  and merge steps.

## Why

Tests run on developer machines, remote build hosts, and hosted CI. A result
should count when it proves the required work, regardless of which of those
places produced it. Today remote Windows and WSL2 recording is restricted to
clean, unfiltered archive runs through the cross-check recorder. Other local
paths already produce reusable evidence; this change makes qualification
consistent rather than assuming all host evidence is currently rejected.

## Outcome

A complete, passing run from a clean committed tree can satisfy a matching
**cell**: one Cargo package, environment, and gate. A gate is a required activity
such as lint, compilation checking, or a test tier. Reuse lasts while the cell's
inputs and coverage requirements match and no unresolved qualifying failure
blocks it. The host's name and the command used to start the run are provenance,
not eligibility rules.

```mermaid
flowchart TD
    Run[Any host runs planned work] --> Submit[Submit immutable attempt and proof<br/>evidence/inbox/id, or CI artifacts]
    Submit --> Ingest[Protected ingestion verifies<br/>and writes to R2]
    Submit -.->|read before ingestion| Verify
    Ingest --> Verify{Inputs, environment, coverage<br/>and proof match?}
    Verify -->|no| Missing[Required work remains unproved]
    Verify -->|yes| Resolve{Resolve passes and failures}
    Resolve -->|passing evidence survives| Reuse[Reuse without rerunning]
    Resolve -->|failure or conflict survives| Required[Required cell still needs a passing retry]
```

A commit identifies where an attempt ran; it is not the sole reuse key. Git
history still matters for reachability, coverage boundaries, and ordering
failures. A merge or documentation change avoids reruns only when verified
inputs remain equivalent. Version, manifest, or lockfile changes are not
blanket exemptions: the verifier must account for any build effects.

## Scope and prerequisite boundary

Build on the Rust evidence client and the R2 evidence store delivered by
`2026-11-13-r2-evidence` (the prerequisite). That prerequisite preserves
current qualification rules; this specification intentionally broadens
producer eligibility. Use its submission and ingestion path, validation on
read, final version check, blob-backed reports, retry, and outage contracts
rather than adding another acceptance path.

**Already delivered by the prerequisite** (not work of this spec; described
here so the rest of the spec can rely on it):

- The pull-request flow in which the developer's host proves its own OS and
  PR CI runs the remaining Linux/macOS cells, with PR evidence under
  `prs/{number}/` and pre-PR evidence under `branches/{branch-digest}/`,
  promoted into `main/` after merge.
- Narrowed test-input lookup that probes the same filter/tree key under all
  four environments and never credits a full-tier cell (r2 plan rule 10).
- Durably retrievable reports: report, listing, and completion bytes are
  content-addressed blobs in R2, verified against the original digests.
- Lint/check proof recorded as a typed `command_observation` member of the
  cell record (r2 plan rule 27). Release readiness may consume it; ordinary
  scheduling does not yet reuse it (see *Which activities can reuse host
  evidence?*).
- Submissions: hosts push `evidence/inbox/{id}` branches, planning reads open
  submissions before they are ingested, and only protected Actions jobs write
  R2.

**Rig eligibility, reconciled with the prerequisite.** This spec removes
eligibility based on the `rig` producer kind. The prerequisite's ruling
`availability-not-host-roles` already removes any rig/developer distinction,
and its *Tokens and trust* rule that a submission becomes `main/` observations
only when pinned to a verified commit reachable from `origin/main` is enforced
by ingestion. Read together: the condition attaches to the destination
prefix, not the producer. Any accepted submission whose verified commit is
reachable from `origin/main` (for example a `ci-seed` run pinned to
`origin/main`) may become `main/` observations; any other submission lands
under its PR or branch prefix. `rig` remains provenance only. Neither path
advances anchors or release pins; only protected code does.

- Keep stored identity keyed by `{package, environment, gate}`. Package areas
  group the display only.
- Remove special eligibility based solely on the `rig` producer kind, a remote
  worktree location, or invocation through `cross-check`.
- Retain clean committed inputs, complete execution, verifiable reports,
  required backends, feature selection, and environment compatibility.
- Keep event scheduling in the canonical resolved plan. Reading Windows or
  WSL2 evidence on a pull request does not schedule either environment there.
  New merge-triggered runs belong to `2026-11-06-merge-triggered-os-runs`.
- Merge policy is unchanged (ruled below). Release readiness remains
  owned by `2026-10-27-release-process`; this feature supplies evidence, not
  release authorization.

## Qualification contract

The verifier recomputes input equivalence from repository objects and the
canonical plan. Identity includes the package's declared build closure,
gate-specific global inputs and recipe closure, plus the coverage contract:
features, target kinds, toolchain/build compatibility, selected tests, required
companions, and backends. A stored digest alone proves none of these. Unknown
inputs or missing Git objects mean no reuse, with a reason.

An eligible producer must establish:

1. The tested checkout matches the recorded committed tree before execution
   and remains unchanged through completion. Reject relevant untracked or
   ignored input contamination; generated build outputs are not source changes.
   Keep before/after checks and report validation, not just a caller's `clean`
   flag. A changing checkout yields a retained diagnostic attempt, not reuse.
2. The actual execution environment matches the plan's environment contract.
   Use `sniff` for discovery. Native Windows, WSL2, Linux, and macOS remain
   distinct. Cross-compilation is compile proof only; an x86_64 requirement is
   not automatically satisfied by an arm64 run on the same OS.
3. The expected-test listing and reports prove the entire selected activity,
   with existing ignored-test and approved-skip rules. Missing tests, interrupted
   runs, and capability gaps never become passes. Terminal and browser tests
   must keep windows from gaining focus.
4. Reports and completion proof are digest-checked and durably retrievable by
   other readers as R2 blobs (or, before ingestion, as the bytes carried in
   an open inbox submission). A path present only on the producing machine
   cannot qualify elsewhere. Producer authorization comes from the
   prerequisite's ingestion checks, never from an environment label in
   submitted JSON: a host submission is accepted only when the GitHub actor
   that pushed it may merge into the default branch, resolved live from
   GitHub, and a CI submission only from its verified originating run. Every
   reader then validates what it reads (shape, identity, retry graph, digests)
   and applies the same checks read-only to uningested submissions. Validation
   proves consistency, not that tests ran; that trust rests on the merge-rights
   check.

Before starting, the shared runner prints the planned cells, execution mode,
and any known reason the run cannot earn reuse. It revalidates after running;
preflight is not a promise that a later upload or completion check will succeed.
Dirty-tree smoke runs remain useful and may run with a clear warning. Hosts
do not write R2; they submit. A submission that fails to push retains the
attempt and proof locally for an explicit retry and does not report success;
a pushed but uningested submission waits in the repository (Git is the
queue) and is reported as submitted, not as stored.

A manually filtered run cannot satisfy a whole-tier cell. Preserve the existing
exception for a plan's narrowed test-input cell: matching filter, exact tree,
and the current cross-host allowance. Do not broaden that exception into
cross-OS credit for ordinary tests.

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

A deliberate retry names the failure it retries and must prove the same cell
under matching inputs and coverage. Existing retry validation and cycle checks
remain in force. If a conflict has several independent surviving failures, do
not silently discard any when one retry link clears only one predecessor.
Before applying a reuse decision, recheck the version of everything it
consulted, as the prerequisite requires (r2 plan rule 10): the ETag, or
absence, of every cell index read across all eligible prefixes (`main/`,
`prs/{number}/`, `branches/{branch-digest}/`), and, as inferred from ruling
`planning-reads-inbox`, the open inbox submissions read. A change triggers a
bounded reevaluation. This is a final version check, not a transactional
bucket snapshot or a lock: a write that lands after the recheck is not seen by
that decision. The boundary is safe because records are append-only and
failures are retained, so the next evaluation sees the later write; a decision
never deletes or hides it. Preserve diagnostics for failures even when a
valid retry supersedes them.

**Reader's note:** the earlier suggestion to drop retry links is removed.
Concurrent hosts have no trustworthy universal run order. Keeping explicit
retry relationships prevents an unrelated flaky pass from hiding a failure,
without a new spike or a new failure-resolution algorithm.

## Which activities can reuse host evidence?

Eligibility depends on equivalent work, not the gate's name. Extend producer
proof where needed before marking a currently non-reusable activity reusable.

| Activity | Decision and required proof |
|---|---|
| L1 and L2 tests | Reuse complete matching test coverage, including required terminal backends and existing skip rules. |
| Browser tests | Reuse only with the planned browser/runtime and complete reports; a host without the required browser cannot claim coverage. |
| Lint | Allow reuse on the planned environment. The prerequisite already records lint proof as a `command_observation` (invocation, result, status and completion references; no synthetic test counts) and keeps scheduled lint executing. This spec lets scheduling reuse that proof, adding to it only what it does not already bind among the exact command, tools, and relevant configuration. |
| Compile checking | Allow reuse only for the target kinds and build settings actually checked. Preserve the restricted existing L1-to-check substitution; never assume every L1 compiles examples or benches. |
| Checks that compile unchanged reverse dependencies | Keep non-reusable in this change. Their full consumer input closure is not yet the package cell's reuse identity; crediting package-only proof would miss consumer changes. |
| Companion suites | They are required work attached to a cell, not a separate passing badge. Reuse only when all planned companions have completion proof and matching inputs, tools, and environment. |

A cell with any required activity that lacks adequate proof still executes.
Inspect work outside cells, including Schematic's generated-output build guard:
reuse must not silently remove a required guard. Either bind its verified proof
and input closure to the reused work or retain its existing execution path.
Do not add a second scheduler or an unconditional full-workspace run to cover it.

These decisions intentionally broaden lint/check reuse; they do not promise
that every release can skip all execution. Release is direct from the
prerequisite's publish check (its ruling `publish-means-release`), not a
release pull request; the publish check and release workflow must still
distinguish reusable test work from validation and publication steps that
still need to run.

## Pull-request reporting and merge policy

Report available evidence for all four environments without expanding the
event's execution plan. Evaluate deferred environments against canonical
coverage requirements produced by the planner, not a reporter's independent
package selection. Show passed, failed, conflicting, unproved, and accepted
capability gap separately. Unavailable store data is unavailable, never a pass
or proof that no failure exists. Report the evaluated head, the record
versions (index ETags) and inbox submissions consulted, and covered scope so a partial package result cannot read as a fully proven OS.

Merge policy is unchanged (see the ruling under Open Questions): `ci-gate`
remains the policy-free fold of blocking job results, required Linux/macOS
cells still execute when unproved, and Windows/WSL2 evidence on a pull request
is advisory whether it is passing, failing, conflicting, or absent. Display a
known deferred failure prominently; it does not block the merge. This feature
adds no blocking readiness check.

## Existing commands and rollout

Keep `just cross-check` as the convenience command for executing a package on
a configured remote OS. It submits an inbox submission checked by the same
ingestion and verifier as a local run; its name earns no special trust. Continue accepting useful smoke runs while
explaining why they cannot earn reuse.

Keep `just ci-seed` as a resumable way to prepare post-merge Windows/WSL2
evidence from a clean, pinned `origin/main` checkout. It reads R2 when a
read-only credential is available, and open inbox submissions in any case
(the prerequisite's ruling `availability-not-host-roles`), runs only missing
supported cells, and submits what it proves. Preserve its current L1 execution limit and report other
required gates as unsupported with a nonzero exit; do not label them covered.
It remains useful until the scheduling successor explicitly changes it.

Inventory all producers and consumers, then change qualification in one shared
library. Older observations gain credit only if their existing fields and
retained proof establish every new requirement; never synthesize missing proof
or silently reinterpret legacy receipts. Add versioned execution/proof fields
where required and document compatibility and all reader updates in
`docs/cicd/schema-versions.md`. The prerequisite's `cell_record` envelope
supersedes the earlier plan's observation collection 4 and resolved plan 8:
collection 3 and resolved plan 7 stay as they are, and original observation
bytes and IDs never change. Where the new proof lives is open (required
ruling `new-proof-format-home`). Do not bump unrelated formats. Mixed-version
readers must refuse unsupported proof rather than guess.

Update `docs/cicd/evidence.md`, relevant CI topic pages, command help, the
rust-devops and os skills, and applicable repository instruction files
(`AGENTS.md` and `CLAUDE.md`) when implementation changes their stated rules.
Record departures from this snapshot in the implementation log. This review
changes only the specification; current policy documentation changes with code.

## Preconditions that are not code

This work needs the following before, or alongside, its code. Each is an
operator or merge step, not an agent code task, and the plan sequences it as
such (plan rules of `2026-11-18-evidence-pipeline-readiness`: separate code,
operator and merge phases; preconditions are capability checks, never host
checks; a step that needs `main` names the merge it waits for).

| Precondition | Why it is needed | Kind of step |
|---|---|---|
| Evidence authority is `r2` (`python3 scripts/ci/evidence_client.py authority` prints `r2`), with ingestion of inbox submissions running on `main` | Every behavior here reads and is written through the prerequisite's R2 store and ingestion; under `notes` or `paused` nothing qualifies | Prerequisite cutover, owned by `2026-11-13-r2-evidence`; this plan checks it |
| A read-only bucket credential for PR planning (`EVIDENCE_R2_READ_*`) and, optionally, on hosts | PR planning reads deferred-environment evidence for reporting; a host without one reuses only inbox submissions | One-time author task (prerequisite ruling `operator-work-in-actions`); this plan checks availability |
| A new `evidence-client` release and an updated client pin | Hooks, `ci-seed`, `cross-check`, and CI run the pinned client, so changed qualification reaches them only through a release. The code must merge to `main` first; under `publish-means-release` the release happens when the post-merge run proves every OS at main's tip; the pin then lands in a second merge (pattern of prerequisite ruling `secrets-before-merge`) | Merge, then release path, then a second merge |
| Reachable native Windows and WSL2 hosts | Portability acceptance requires evidence from both; the earlier planning found no declared Windows/WSL2 host. Missing hosts are reported as incomplete validation, never as a pass | Operator: capability check naming the missing host |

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
- Newer failures, valid retries, same-commit unordered attempts, divergent
  histories, concurrent ingestion, and delayed or uningested submissions
  preserve failure
  visibility and deterministic decisions independent of clock order.
- Lint/check reuse requires real completion proof. Dependent compilation and
  work outside cells cannot disappear because another activity was reused.
- Pull requests show deferred evidence without scheduling deferred work.
  Reporting has focused tests for missing, failing, conflicting, and
  unavailable deferred evidence, none of which changes the merge outcome.
  Accepted gaps are never labeled as passes.
- Shared producer/verifier behavior works on macOS, Linux, native Windows,
  and WSL2, reusing qualifying evidence. This is portability verification,
  not a new all-OS CI workflow or benchmark program.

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
    All -->|yes| Rel[Publish check releases directly<br/>no further tests]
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
to `2026-11-13-r2-evidence`, and the release it triggers to
`2026-10-27-release-process`.

The diagram above shows direct release, per the prerequisite's ruling
`publish-means-release`. The `merge-evidence-policy` ruling still ends "opens
the release pull request"; its text is the author's record and is not edited
here. Required ruling `merge-evidence-policy-direct-release` asks the author
to restate it.

Rejected alternatives: blocking a merge on a known Windows/WSL2 failure (a
Windows-only flake would hold up unrelated merges that the post-merge cycle
already handles) and requiring one fully proven OS (weakens the Linux/macOS
requirement).

### Where does the new proof live? (needs ruling)

The earlier plan added observation collection 4 and resolved plan 8 for the
required execution, checkout, activity, and coverage proof. The prerequisite
keeps collection 3 and resolved plan 7 and carries extra proof, such as
`command_observation`, as typed members of its `cell_record` envelope.
Required ruling `new-proof-format-home` asks which home this spec uses; the
recommendation is a versioned `cell_record` member bound to the original
observation ID, with a resolved-plan bump only if the execution contract or
standalone guard rows cannot be expressed in plan 7. This decision shapes the
contracts phase of the replan.
