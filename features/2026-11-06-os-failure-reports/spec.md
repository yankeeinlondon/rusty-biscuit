---
kind: feature
name: os-failure-reports
date: 2026-11-06
status: human-in-the-loop
depends-on:
  - 2026-11-06-merge-triggered-os-runs
  - 2026-11-13-r2-evidence
related:
  - 2026-11-18-evidence-pipeline-readiness
next_spec: 2026-10-27-release-process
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
  - id: run-record-home
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      Run records (including compilation and infrastructure failures
      that have no cell record) are immutable objects under
      rb/runs/{run_id}/{attempt}/ in R2, copied there by the protected
      ingestion job (evidence-ingest.yml) from the ci-post-merge-record
      and ci-admission artifacts that each post-merge ci.yml run
      produces; only Actions writes them (ruling actions-central-writer
      of 2026-11-13-r2-evidence), they are never pruned, and this spec
      owns their schema.
  - id: reconcile-trigger
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      Reconciliation is triggered by workflow_run on the evidence
      ingestion workflow's completion (evidence-ingest.yml), whatever
      its conclusion, so it reads R2 only after a run's evidence and run
      records are written and never waits on a timer. If ingestion
      failed, the reporter still runs and reports the evidence for that
      run as incomplete. There is no scheduled recovery (ruling no-
      nightly of 2026-11-06-merge-triggered-os-runs); a manually
      dispatched re-check is the recovery path.

  - id: post-handoff-update-surface
    decided_by: Claude (delegated by Ken Snyder)
    decided_on: 2026-11-19
    decision: >-
      After a developer takes ownership, refreshed findings go to one
      dedicated comment that this feature owns and edits in place; the
      pull request body is never rewritten, so a developer's edit cannot
      be overwritten. The comment is written with the workflow's own
      identity; no GitHub App is introduced for it.

  - id: run-record-discovery
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      Index attempts by admitted commit in R2. After writing an
      attempt's immutable run records, protected ingestion writes a
      small create-only reference under the admitted commit, last and
      idempotently. The reporter lists references for the commits within
      the evaluated coverage boundaries and keeps reading older records
      cited by unresolved findings. An interrupted ingestion or
      incomplete enumeration is marked explicitly; a manual replay of a
      source run repairs a missing reference through ingestion.

  - id: delivery-state-location
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      Delivery state lives on a dedicated branch, ci/report-state, one
      versioned JSON document per environment (e.g. windows-
      latest.json). Each update is a signed commit pushed only if the
      branch is still at the commit the reporter read (expected-head
      compare-and-swap, as the Homebrew tap publisher does). A ruleset
      restricts the branch to the reporter's automation. It holds only
      identifiers and bounded summaries; the reporter keeps its read-
      only R2 credential and never gains evidence-operator.
---

# Turn OS failures into a fix pull request

## Why

Windows and WSL2 failures found after merge need to be fixed forward. Today
someone has to read the logs and assemble the work. A recorded failure should
instead produce a to-do list with a branch on which to fix it.

The post-merge prerequisite, `2026-11-06-merge-triggered-os-runs`, moves
Windows and WSL2 recovery from a nightly schedule to a manual CI re-check.
This feature consumes those results on the existing CI workflow. It can be
enabled once R2 is the evidence authority and ingestion stores the admission
and post-merge records. See [how evidence ingestion works](../../docs/cicd/evidence-ingestion.md).

## Revision of 2026-11-19

This spec was finalized on 2026-11-12 against the Cloudflare Worker evidence
store (HTTP API, D1 database, change feed, OIDC roles). `2026-11-13-r2-evidence`
retires that store in its last phase and makes GitHub Actions the only writer
of evidence (ruling `actions-central-writer`); its section "What dependent
specs must change" says of this spec: "The change feed and store snapshots no
longer exist. Trigger reconciliation from post-merge and recovery run
completion; evaluate main's tip by point lookups; use the read-only token."
The audit `2026-11-18-evidence-pipeline-readiness` marks this spec
**re-spec**. Status returns to `draft-spec` and `reviewed` to `false`.

What each retired piece becomes:

| Built on (retired) | Replaced by |
|---|---|
| Change feed `POST /v1/repos/{id}/changes/query`, coalesced refresh requests | `workflow_run` on the evidence ingestion workflow's completion for runs on `main`, plus a manually dispatched re-check (ruling `reconcile-trigger`) |
| Feed checkpoints and `CursorExpired` recovery | None. Every evaluation reads main's tip in full by point lookups; delivery state records the last evaluated head and the record versions it used, so an unchanged input produces no write |
| One complete store snapshot with watermarks; revision recheck before publication | No snapshot. Before publishing, re-read main's tip and the version (ETag) of every record and run record the decision used; a change triggers bounded reevaluation (the rule r2 sets for `2026-11-06-any-host-evidence`) |
| Run records as a new `tools/evidence-store` D1 resource with change events | Ruling `run-record-home`: immutable objects under `rb/runs/{run_id}/{attempt}/`, written by `evidence-ingest.yml`, schema owned here |
| OIDC `reader` role and `SERVICE_CONFIG` `trusted_workflows` entries | The read-only bucket credential in the `EVIDENCE_R2_READ_*` repository secrets |
| A `request-failure-report` job in `post-merge.yml` | Nothing in `ci.yml`. `2026-11-06-merge-triggered-os-runs` no longer creates `post-merge.yml`; the post-merge lane stays in `ci.yml`, and this feature's workflow listens to it |
| `scripts/ci/post_merge_report.py` and its record version 2 | The `ci-post-merge-record` document that `2026-11-06-merge-triggered-os-runs` still owes, extended by this spec only as far as compile findings need (see "Findings and report contents") |
| `tools/evidence-store/api/openapi.yaml` as the contract | `evidence-client`'s library API and the R2 object layout in `2026-11-13-r2-evidence` |

The existing `plan.md` was written for the retired design and must be
replanned; in particular its Wave 1 "prerequisite probe" requires
`.github/workflows/post-merge.yml`, `scripts/ci/post_merge_report.py`, and
`tools/evidence-store/api/openapi.yaml`. The first two will never exist and
the third is deleted by r2's retirement phase, so the probe would halt every
run (see "Preconditions").

Reporting behavior (findings, slow tests, resolution, human ownership, and
duplicate protection) is unchanged.

## Outcome and boundaries

For each of `windows-latest` (native Windows) and `wsl2-ubuntu` (WSL2), keep
at most one open fix pull request against `main`. Open it as a draft when
verified evidence establishes an unresolved failure, a pass/fail conflict,
or a slow test. Show coverage interruptions in run summaries and in any
existing report for that environment. The branch
holds a generated root-level `fixes/{date}-{os}-failures/spec.md`, where
`{date}` is the UTC date the report is first created and `{os}` is `windows`
or `wsl2`. Keep that path throughout the pull request's lifetime and choose a numeric
suffix if it already belongs to other work.

Fixes land on that same branch. Later results refresh the existing pull
request, including when a person has begun working on it. Resolved findings
remain visible so a reviewer can see what the fixes achieved.

This is advisory reporting. It changes neither `ci-gate` nor Linux/macOS merge
requirements, creates no release authorization, and runs no tests. Slow tests
do not become test failures or release blockers. Linux/macOS failure automation
and automatic code fixes are outside this feature. Windows and WSL2 remain
separate even when their messages match.

## Evidence and update trigger

Use `evidence-client` (the shared Rust client and verifier specified by
`2026-11-13-r2-evidence`), with the supplied canonical plan and coverage
requirements. Do not read bucket objects except through the client, interpret
raw workflow logs as test results, or calculate another set of required
packages. A **cell** is one `{package, environment, gate}`; a gate is a
required activity such as compilation or a test tier. Package areas group the
display only.

- A trusted workflow on the default branch listens for completion of
  **Evidence ingestion**, including failure and cancellation. The outer
  event identifies the ingestion workflow run. Its branch and commit describe
  that workflow, so they cannot identify which CI run supplied the evidence.
  Ingestion publishes a small source receipt for both success and failure
  when it can. The reporter reads it from that exact ingestion attempt and
  cross-checks the original CI run ID, attempt, repository, workflow, and
  event using GitHub's Actions API. Reconcile verified post-merge and manual
  CI re-check runs on `main`. If the receipt is missing or unverified, report
  that the ingestion attempt could not be attributed and leave existing
  findings intact. See [GitHub's workflow completion event](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#workflow_run).
- An automatic notification wakes reconciliation for the current tip of
  `main`. An operator can dispatch a reporting replay of that tip without
  running tests, or preview a pinned ancestor without publishing. When
  ingestion itself is incomplete, retry it first if its source artifacts
  remain available. The prerequisite's manual CI re-check is the recovery
  when required proof is missing and the source run cannot supply it. Host
  submissions count once ingested into applicable evidence on `main`.
- Pin the evaluated head. Use the stored, verified canonical plan for that
  admitted head and the coverage boundary it records. A notification from an
  older run may reveal evidence about an ancestor but cannot supply a plan
  for the newer tip. If the tip has no trustworthy plan, record incomplete
  coverage and defer conclusions about the tip. Include previously open
  findings and verified build failures that apply within the coverage
  boundary even if a newer scoped plan selects no work for their package.
  If multiple runs admitted the tip, inspect the verified plans cited by
  applicable attempts. Combine their findings and evidence through the
  shared verifier without treating any run's omissions as proof.
  Where the plan relies on inherited coverage, use the recorded
  certification and shared verifier to check it. An empty plan alone
  establishes no pass.
- For required cells and retained findings, read the input-specific
  `main/` records through the evidence client, including qualifying
  exact-tree evidence and inherited proof where the canonical plan allows
  them. Use the shared resolver for ordering and conflicts. A failed test
  needs a verified failing observation with the affected test identity.
  If the verifier can confirm a cell failed but its evidence does not
  identify the test, show the cell failure and its source run. Keep the
  test identity unknown. Mark any decision that depends on missing or
  invalid bytes unverified. If the
  shared API exposes only pass credit or a blocker reason, extend it to expose
  the verified observations behind the decision. See
  [evidence qualification](../../evidence-client/docs/qualification.md)
  and [the release check's point reads](../../evidence-client/docs/release.md).
- Only attempts reachable from the evaluated head and applicable to its
  coverage can establish current findings. A result from an unmerged fix
  branch provides context until it belongs to `main`'s verified evidence.
  Unselected work, canceled runs, superseded requests, missing reports, and
  accepted capability gaps leave coverage unproven.
- Record the evaluated head, coverage boundary, verifier policy, and read set
  in delivery state. Before writing, recheck the current tip, authorization
  to publish, and versions of every mutable input consulted, including
  expected records that were absent. Recheck the run-record discovery result
  as well. A changed input triggers bounded reevaluation. R2 provides no
  transaction across these reads, so later changes are handled by the next
  reconciliation. Skip an unchanged publication only when its previous
  delivery completed.
- Bucket outages, incomplete reads, and missing reports leave prior findings
  intact and mark the update incomplete. Retain validated failure metadata
  when diagnostic bytes are unavailable. Continue reporting independently
  verified findings and show which conclusions still lack evidence.
  Bound retries and timeouts and report errors separately from the CI verdict.

Finding history and the record of what was published are delivery state.
They grant no evidence reuse or coverage credit.

## Findings and report contents

The generated `kind: fix` spec explains the affected environment, summarizes active work,
and separates active, resolved, no-longer-applicable, and unverified findings.
It includes a section for human implementation notes outside generated content.
Every finding carries enough context to locate its actual evidence:

| Field | Content |
|---|---|
| Identity | Package, environment, gate, and finding kind; for tests, binary identifier and exact test name; for compilation, the failed build/target identity. |
| Status | Failing, conflicting evidence, slow, resolved, no longer applicable, or unverified, with the reason. |
| Diagnostic | Bounded failure summary from stored structured results or the verified report they cite; link to the source attempt and retained report. |
| First observed | Earliest known matching attempt, with commit and observation ID or run reference. Flag gaps in the available history. |
| Latest evidence | Attempt, tested commit, coverage, and verifier decision that supports the displayed status. |
| Duration | For slow tests, measured seconds, threshold seconds, outcome, and threshold configuration revision. |

**Reader's note:** “first observed” replaces “first failed at.” A run can skip
several merged commits, and retention can remove old attempts. Neither the
first stored failure nor a timestamp proves which commit introduced a defect.
Where several earliest failures are unordered, retain their identities rather
than inventing one introducing commit.

Use stable finding keys from the identity fields, not message text or package
area. Failure and slowness can coexist on the same test; show both without
repeating the diagnostic. A changed diagnostic updates the same finding. A
recurrence reopens its retained entry and records the new episode's evidence.

Each retained finding records the bucket key of the record or run record it
came from, so a later evaluation can reread that evidence by point lookup even
after the cell's inputs (and so its key) have changed. No listing of `main/`
is needed.

Compilation failures must be reportable without inventing a test name or test
count. Infrastructure interruptions and missing coverage appear separately as
unverified work, with a stored reason and a run/job link where available; they
must not be labeled test defects. These failures can occur before any cell record is written. Use a durable
**run record** so they can still be reported after GitHub artifacts expire.

The author decided that the protected ingestion job stores the
`ci-admission` and `ci-post-merge-record` artifacts under
`rb/runs/{run_id}/{attempt}/` (see `run-record-home` in frontmatter).
Use fixed filenames for the two documents. The ingestion client validates
their schema versions and matches the run, attempt, event, and admitted head
against GitHub's run facts and the canonical plan where available. The admitted
head can differ from the triggering commit because a queued run admits the
current tip when it starts. Missing or invalid documents leave the attempt
incomplete. When both documents are necessary for a conclusion, require both
and check that they agree. A canceled request with no admitted head remains a
request-level event.

The prerequisite owns the admission and initial producer contracts. This spec
owns the run-record storage contract and the version 2 extension to
`ci-post-merge-record`. When a run produced a resolved plan, ingestion
stores the validated plan through the evidence client's existing
content-addressed plan store and the run record references it by digest.
Do this even for failed runs that cannot advance a coverage certification.
A run that failed before planning carries the reason and no plan reference.
Record every planned build with its result and identify it by package, actual producer environment, target, profile,
and stage. Record which planned cells depend on the build. A Linux archive
failure appears in the WSL2 report only when it blocked a WSL2 cell; cite the
actual Linux producer and list the affected cells under one build finding.
Infrastructure and publication interruptions stay visible as unverified work.
See [CI schema version rules](../../docs/cicd/schema-versions.md).

The protected ingestion job writes each validated document with
`If-None-Match: *`. An identical duplicate succeeds and different bytes at
the same key fail visibly. Only ingestion writes this prefix. Retention
preserves it, and the evidence budget includes the cost of storing and reading
it. A supported older schema can establish only what its fields prove. An
unknown schema version leaves the attempt unverified. Saving verified artifacts and finding
them after a missed notification are separate requirements. The latter
requires the ruling in [Open questions](#open-questions).

Render all evidence-supplied text as inert text, including test names and
diagnostics. Strip terminal control sequences, escape Markdown table
delimiters and markup, and disable accidental mentions. Limit
each excerpt to 20 lines and 4 KiB, marking truncation and linking to the full
report. Do not publish credentials or presigned bucket URLs; cite the bucket
key and blob digest, and link the source run. Fetch reports only through the client's
validated locations and never execute text taken from a diagnostic.

## Slow-test policy

Use an absolute threshold: duration greater than or equal to
`[profile.default] slow-timeout.period` in the evaluated commit's
`.config/nextest.toml` (currently 5 seconds). This matches the existing
[slow-test log](../../docs/testing-strategy.md#slow-test-log), even when a CI
profile or per-test override uses a longer timeout. History may be displayed
for context but does not decide whether a test is slow. Compare durations only
within the same environment and matching coverage; native Windows and WSL2
measurements are never interchangeable.

Reuse parsing and threshold behavior from the repo-deps package's
[`scripts/slow-tests.rs`](../../scripts/slow-tests.rs) where practical. Its
local append-only log is not this report's evidence source: it retains only
slow observations and cannot prove that a test later became fast. Read the
verified full test report instead. Extract shared logic only as needed, keeping
the existing commands' behavior unchanged.

A completed, non-skipped test with a valid finite duration can produce a slow
finding, even when that test failed. Missing, negative, or invalid timing means
unknown duration, not zero. Slow findings clear only when a later qualifying
observation covers the same test and measures it below the current threshold.
If two qualifying measurements are unordered and only one meets the threshold,
show both and keep the finding open. When the threshold changes, report the
new threshold and the reason for any reclassification. Without suitable timing
evidence, keep the finding unverified. A removed test is no longer applicable once the
canonical coverage and test listing establish its removal.

## Resolution and history

Retain resolved entries rather than replace the report with only the newest
run's failures. Keep the first-observed metadata, resolution reason, and
resolving observation IDs so retention of old report bytes does not erase the
review history. Do not copy full logs into Git.

Failure resolution follows the shared verifier: strict descendant commits
and valid explicit retry links can supersede attempts; timestamps and upload
order cannot. Unordered pass/fail attempts remain a visible conflict. A passing
cell only resolves test findings when its coverage includes the affected test.
Changed inputs without a qualifying result leave the old finding awaiting
verification. A build finding resolves when a qualifying later attempt
succeeds at the corresponding producer, target, profile, and stage, or
verified compatible archive reuse proves that build's output. A test pass
or another target's build alone supplies no such proof. Record demonstrated
removal as no longer applicable when the canonical coverage and test listing
show that the test or build was removed. Absence from a scoped plan alone
leaves the finding awaiting verification.

Say “no active findings in the evaluated scope” only when that scope was read
completely. Say the environment is green only when canonical required coverage
is fully proven and no active findings remain. Accepted gaps, conflicts,
missing coverage, and unavailable evidence remain visible and prevent that
claim. This reporting definition does not decide whether an accepted gap permits
a release; that decision belongs to `2026-10-27-release-process`.

When everything is resolved, update the pull request to say so. Never merge it,
close it, mark it ready, or move its spec to `_completed` automatically. A person
reviews and closes the loop. After a merge, new failures create a new report
branch from `main`; the merged report remains historical.

## Protect human work and avoid duplicate pull requests

Use the App's verified identity, the base branch, and a stable report branch
and episode marker to find existing pull requests. Changing a title or
description must not cause a duplicate. Use the report date and spec path
reserved at the first publication attempt, including any suffix needed to
avoid a collision.

Use one publication lane per environment across automatic and manual requests.
The workflow may replace a pending notification only if the next evaluation
can recover all intervening records. Send manual publication through the same
workflow and lane. Local replay is read-only. Before writing a branch commit,
use GitHub's signed commit operation with the expected branch head, which
rejects the write if another commit arrived. Verify the signature and App
identity. Automation
commits may change only the generated spec, and a human commit or edit to
generated content ends automatic branch updates. Treat a pull request
marked ready for review the same way. The ongoing update surface requires
the ruling in [Open questions](#open-questions). The repository uses signed
expected-head commits in its [Homebrew tap publisher](../../scripts/distribution/tap.py).

Persist delivery state for each environment where it stays writable after a
developer takes over the fix branch and durable after workflow artifacts
expire: one JSON document per environment on the dedicated
`ci/report-state` branch, updated by signed expected-head commits (ruling
`delivery-state-location`). Its versioned document holds
the episode, reserved path and branch, pull request number when known,
last published finding history, and any pending delivery. Store evidence
references and bounded summaries there. Keep diagnostic bytes in their
existing evidence locations.

Save the publication intent before the first write and mark it complete
only after verifying the requested result. On replay, look up the reserved
branch and pull request before retrying a write whose outcome is unknown.
If state is unavailable, recover from the signed report branch, associated
pull request history, and R2 where those sources establish the existing
episode. When discovery is ambiguous, report the problem and avoid creating
a second episode. Identical evidence and a completed delivery produce no new
commit or comment. A regenerated spec can be downloaded from the reporting
run; label the link with its expiration and provide a read-only preview
command to regenerate it later.

A closed, unmerged pull request suppresses automatic replacement. Persist
that decision, show continuing findings in run summaries, and require an
explicit resume naming the closed pull request before starting a new episode.
Check the live pull request state before resuming or publishing. A merge
ends the episode and permits a new report for a later regression. If signing,
permissions, or branch protection refuses a write, keep the pending intent
and the rendered report available for retry, and report which step failed.

## Workflow permissions and implementation boundaries

Run the writer from trusted default-branch code with the read-only bucket
credential (`EVIDENCE_R2_READ_*`) and only the GitHub permissions needed to read
runs and write the report branch and pull request. Do not give it the
`evidence-operator` environment, the bucket writer credential, or any Cloudflare
operator or retention token; it writes nothing to R2 (run records are written
by ingestion). Never execute fix-branch or fork code with its write
credentials. Use the dedicated GitHub App as the service author for automation commits, with GitHub-verified signatures.
Developers sign their own work under the ordinary repository policy. Give
the App token only to the publication job, after the read-only decision
is built and checked. Keep emitted text out of shell commands, workflow
expressions, and executable document features.

Implement report decisions in Rust using the shared evidence client. Use
in-process Git reads, `sniff` for discovery, `biscuit-hash` for any new hashing,
and `biscuit-terminal` for human terminal output. Workflow glue remains thin.
Report publication must be outside the blocking merge gate and must not hide
failed producers. Report-only diffs select no tests unless a declared test input
reads them; genuine code fixes follow the existing canonical scope and evidence
reuse rules. No extra all-OS workflow is introduced to generate a report.

Update `docs/topics/ci-cd.md`, evidence/report operation pages, and the relevant
skills when implementation lands. Document how to replay, resume a suppressed
report, recover a failed write, and apply a regenerated spec after human work
begins.

## Preconditions

At the start of each phase, check that its required capabilities below
are available. Report any missing prerequisite by name. Local fixture tests
can run before live credentials or deployment are available.

| Precondition | Provided by | Needed for |
|---|---|---|
| A dedicated GitHub App for this feature, installed on the repository with Contents and Pull requests write only; repository variable `OS_FAILURE_REPORTS_APP_ID`, secret `OS_FAILURE_REPORTS_APP_PRIVATE_KEY`, variable `OS_FAILURE_REPORTS_BOT_LOGIN` | the author creates the App and sets all three | automated branch and pull request publication with verified App commits |
| Repository secrets `EVIDENCE_R2_READ_*` (read-only bucket credential) | `2026-11-13-r2-evidence` (author task under ruling `operator-work-in-actions`) | every evaluation, including preview |
| R2 is the evidence authority: `python3 scripts/ci/evidence_client.py authority` prints `r2`, and `evidence-ingest.yml` is ingesting post-merge and recovery runs | `2026-11-13-r2-evidence` cutover | live evaluation and publication. Under `notes` or `paused`, report the authority and stop before using R2 or writing to GitHub. |
| `ci-post-merge-record` produced by the post-merge lane in `ci.yml` | `2026-11-06-merge-triggered-os-runs` | compile and infrastructure findings |
| Validated run records and source receipts written by ingestion | this spec, applying the author's run-record ruling | compile findings that survive artifact expiry and attribution of failed ingestion |
| The author has chosen how to discover run records and where to deliver updates after handoff | [Open questions](#open-questions) | the corresponding discovery and publication phases |
| The reporting workflow on `main` | an author merge | GitHub requires the workflow file on the default branch for both triggers. Run live preview and publication with trusted default-branch code. |
| Repository variable `OS_FAILURE_REPORTS_ENABLED` = `true` | the author, after one successful preview | all publication and resume requests. Preview remains read-only. |

Local implementation and fixture verification can be completed before merge.
The author runs the live preview after the workflow reaches `main` and the
read credential is available.

## Phases and acceptance

### Phase 1: Evidence-to-report decisions

Implement deterministic reconciliation on frozen canonical plans, frozen R2
cell records, run records, and test reports. Verify test failures, build
failures, slow successes,
retry conflicts, late uploads, partial reads, removed tests, threshold changes,
and evidence unavailable after retention. Include a Linux archive failure
that blocks WSL2, an older run admitted after a newer trigger, a lost
notification followed by a later run, a failed ingestion with no source
receipt, and a scoped pass that leaves unrelated findings open. Use fixtures for these
checks. The live preview below covers the new read path without a separate
performance spike.

### Phase 2: Publication and human ownership

Exercise a fake GitHub service and temporary repository: duplicate notifications,
concurrent writers, unchanged refreshes, interrupted push/create operations,
human commits and edits during publication, ready pull requests, state loss
and reconstruction, suppression after closure, merge followed by recurrence,
and rejected signing or permissions. Verify that human code and
notes survive, unrelated pull request text stays intact, and diagnostics cannot
inject markup or commands. No live pull request or extra CI run is needed for
these checks.

### Phase 3: Enable and document

After the read-side preconditions hold, preview one pinned `main` head
against live R2. Display the report and the evidence used in the workflow
summary without modifying any Git branch or pull request. Confirm the live
read path and report output. Once the write-side preconditions hold, the
author sets `OS_FAILURE_REPORTS_ENABLED` to allow publication.

Acceptance requires at most one open report per target environment, all active findings
accounted for by cited evidence, retained resolution history, safe continuation
after human work begins, recovery without duplicate writes, and no changes to
test scheduling, merge policy, or release policy.

## Open questions

The draft's two original questions are answered above: slowness uses the
absolute threshold the slow-test log already applies (see "Slow-test policy"),
and resolved findings are kept and marked rather than replaced (see
"Resolution and history"), so the pull request shows what the fixes on its
branch achieved.

The 2026-11-19 revision raised two that needed the author's ruling, both
now decided:

### Where do run records live? (resolved by ruling `run-record-home`)

Compilation and infrastructure failures have no cell record. The design
planned an immutable run-record resource in the Worker store, which r2
retires. The question decides who writes the record, which spec owns its
schema, and whether `evidence-ingest.yml` (owned by r2) gains a step owned by
this spec. **Decided (2026-11-19):** immutable objects under
`rb/runs/{run_id}/{attempt}/`, copied by the protected ingestion job from the
`ci-post-merge-record` and `ci-admission` artifacts, never pruned, schema
owned by this spec.

### What wakes reconciliation? (resolved by ruling `reconcile-trigger`)

Completion of the evidence ingestion workflow, whatever its conclusion; a
manual re-check is the recovery path.

### How should the reporter find run records after a missed notification? (resolved by ruling `run-record-discovery`: option 1)

The author's ruling sets where each attempt is stored. A later notification
names only its own attempt. A compile failure may have no cell record, and
a retry of an older CI run can arrive after a newer one. A numeric run-ID
checkpoint can skip that retry. Choose how a normal refresh or manual replay
discovers all relevant attempts within the evaluated coverage boundary.

1. **Index attempts by admitted commit in R2.** After writing the immutable
   run records, ingestion writes a small create-only reference under that
   admitted commit. The reporter uses the evaluated tip and canonical
   per-environment coverage boundaries to find the relevant commit prefixes,
   and keeps reading any older records cited by unresolved findings.
   **Pros** — A later refresh can recover missed notifications and late
   attempts. Records remain discoverable after GitHub artifacts expire.
   **Cons** — Adds bucket writes and listings, and requires recovery if
   ingestion stops between writing the record and its reference. A very old
   coverage boundary can require more reads.
2. **Discover attempts from GitHub's CI run history.** Page through CI runs and
   attempts for the relevant range, then use their identities to read the
   existing R2 keys. **Pros** — Keeps the bucket layout from the original
   ruling and can identify a run whose ingestion never wrote anything.
   **Cons** — GitHub's history is ordered by workflow runs and triggering
   commits, while applicability depends on the admitted commit. Deleted runs
   can leave durable records with no discovery path.

**Recommendation** — Index by admitted commit. It gives the durable evidence
a durable discovery path and keeps automatic reads within the applicable
coverage history. Write the reference last, retry idempotently, and mark
an interrupted ingestion or incomplete enumeration explicitly. A manual
replay should be able to target a source run to repair a missing reference
through ingestion. The standing rule that only protected ingestion writes
these records still applies.

### Where should refreshed findings go after a developer takes ownership?

The earlier draft used a marked section in the pull request description.
GitHub's documented description update replaces the body and has no expected
body version. A developer's edit between the read and write can be lost even
if the reporter rereads immediately before writing. See
[GitHub's pull request update API](https://docs.github.com/en/rest/pulls/pulls#update-a-pull-request).

1. **Maintain one App-owned comment on the pull request.** The description
   created with the pull request tells readers where to find live results.
   The comment contains active and resolved findings and links to a
   regenerated spec. **Pros** — The developer can edit the description
   and branch freely. The reporter can refresh one visible place without
   posting a new comment for every result. **Cons** — The latest findings
   live in the conversation, which may be less prominent than the description.
2. **Put refreshes in reporting workflow summaries.** The description links
   to the reporting workflow when created. **Pros** — Refreshes require no
   pull request write and create no discussion notifications. **Cons** —
   Reviewers must find the right run and environment. Summaries and generated
   report downloads expire with their runs.

**Recommendation** — Use a single App-owned comment for updates as soon as
the pull request opens. This also avoids racing a transition to ready for
review, since later refreshes need no branch write. Keep the initial
generated spec on the branch and make the live comment and regenerated spec
the places to see and apply subsequent findings.
