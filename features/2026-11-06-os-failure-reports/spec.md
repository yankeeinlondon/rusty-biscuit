---
kind: feature
name: os-failure-reports
date: 2026-11-06
status: draft-spec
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
reviewed: false
reviewed_by: codex/gpt-6.1-sol
reviewed_on: 2026-11-12
review_iterations: 0
implemented: false
needs_rulings: true
required_rulings:
  - id: run-record-home
    question: >-
      Compilation and infrastructure failures have no cell record, so they
      need a durable home; the Worker run-record resource this spec planned
      is retired by 2026-11-13-r2-evidence. Where do these run records live,
      who writes them, and which spec owns their schema?
    recommendation: >-
      Objects in the evidence bucket under a new prefix
      rb/runs/{run_id}/{attempt}/ (one record per environment), written only
      by the protected ingestion job (evidence-ingest.yml) from the
      post-merge or recovery run's ci-post-merge-record artifact, per ruling
      actions-central-writer; created with If-None-Match, immutable, never
      pruned. This spec owns the run-record schema and the ingestion
      extension that writes it.
  - id: reconcile-trigger
    question: >-
      Evidence for a ci.yml run becomes durable only when evidence-ingest.yml
      finishes ingesting it, after ci.yml has completed. Should reconciliation
      be triggered by workflow_run on ci.yml completion (and wait, bounded,
      for that run's ingestion) or by workflow_run on the Evidence ingestion
      workflow's completion?
    recommendation: >-
      Trigger on ci.yml completion for push, schedule, and workflow_dispatch
      runs on main, as 2026-11-13-r2-evidence directs, and have the job wait
      up to 30 minutes for that run's evidence-ingest run to conclude before
      reading; if it does not, mark the update incomplete and leave it to
      the scheduled recovery. Run records written by ingestion make the wait
      necessary either way.
---

# Turn OS failures into a fix pull request

## Why

Windows and WSL2 failures found after merge need to be fixed forward. Today
someone has to read the logs and assemble the work. A recorded failure should
instead produce a to-do list with a branch on which to fix it.

**Reader's note:** today Windows and WSL2 run nightly. The prerequisite
`2026-11-06-merge-triggered-os-runs` intentionally moves their work to after
each merge and includes compilation failures in the record. This feature
consumes those results; it does not change scheduling. Evidence lives in the
R2 bucket specified by `2026-11-13-r2-evidence` and is read through its
`evidence-client`. This feature must not be enabled until that bucket is CI's
evidence authority (`python3 scripts/ci/evidence_client.py authority` prints
`r2`).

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
| Change feed `POST /v1/repos/{id}/changes/query`, coalesced refresh requests | `workflow_run` on `ci.yml` completion for post-merge (`push`), recovery (`schedule`), and `workflow_dispatch` runs on `main`, plus a scheduled recovery evaluation; ruling `reconcile-trigger` is pending |
| Feed checkpoints and `CursorExpired` recovery | None. Every evaluation reads main's tip in full by point lookups; delivery state records the last evaluated head and the record versions it used, so an unchanged input produces no write |
| One complete store snapshot with watermarks; revision recheck before publication | No snapshot. Before publishing, re-read main's tip and the version (ETag) of every record and run record the decision used; a change triggers bounded reevaluation (the rule r2 sets for `2026-11-06-any-host-evidence`) |
| Run records as a new `tools/evidence-store` D1 resource with change events | **Pending ruling `run-record-home`.** Recommended: immutable objects under `rb/runs/{run_id}/{attempt}/`, written by `evidence-ingest.yml`, schema owned here |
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
at most one open draft fix pull request against `main`. Create it when a
verified report contains an unresolved failure or a slow test. The branch
holds a generated root-level `fixes/{date}-{os}-failures/spec.md`, where
`{date}` is the UTC date the report is first created and `{os}` is `windows`
or `wsl2`. Keep that path throughout the pull request's lifetime. If the path
already belongs to other work, choose a numeric suffix rather than overwrite it.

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

- Refresh after results for a `main` commit have been durably written to R2,
  including successful runs with slow tests, failing runs, and partial runs
  with some completed cells. "Durably written" means ingested: the protected
  ingestion job (`evidence-ingest.yml`) has written the run's records, and
  run records where ruling `run-record-home` places them. Host submissions
  (`just ci-seed`, the pre-push hook) count once ingested, through the same
  verifier; an open, uningested `evidence/inbox/{id}` branch does not
  establish a finding or a resolution. *(Assumption: reports read only
  ingested R2 evidence, unlike planning, which also reads the inbox under
  ruling `planning-reads-inbox`.)*
- **Trigger** (pending ruling `reconcile-trigger`). A trusted default-branch
  workflow runs on `workflow_run` completion of `ci.yml` (workflow name
  "Continuous integration") when the completed run's event is `push`,
  `schedule`, or `workflow_dispatch` and its head branch is `main`; pull
  request runs are ignored. The completion is a wake-up hint, not the input:
  the job waits, bounded, for that run's ingestion, then evaluates main's
  current tip, not the head of the run that woke it. A scheduled recovery
  invocation of the same workflow evaluates main's tip periodically, which
  catches lost triggers, late ingestion, and ingested host submissions,
  without scheduling tests. An explicit unattended replay command runs the
  same reconciliation for a pinned `main` head.
- **No feed, no checkpoint, no snapshot.** Evaluate a pinned `main` head by
  point lookups: for each required cell on the target environment, compute
  its inputs at the head and read its `main/` record (the same read path as
  r2's publish check), plus the run records that apply (see "Findings and
  report contents"). Record the head, the version of every record and run
  record used, the verifier policy, and the coverage boundary in the report.
  Before publication, re-read main's tip and those versions; a changed head or
  version requires bounded reevaluation. The delivery state keeps the last
  evaluated head and a digest of the record versions it used; when both are
  unchanged and no update is `incomplete`, the environment is skipped.
- Only attempts reachable from the evaluated `main` head and applicable under
  the shared verifier's rules establish current findings. A failure on an
  unmerged fix branch can be shown as work-in-progress context, but cannot
  establish that `main` recovered or regressed.
- Reconcile cells across runs. An unselected package, skipped job, superseded
  queued run, missing report, or accepted capability gap does not mean pass.
  A scoped successful run cannot clear findings for work it did not prove.
- Bucket outages, incomplete reads, and unavailable reports leave prior
  findings intact and mark the update incomplete. Preserve failure metadata
  even if diagnostic bytes are unavailable. Never turn an empty or failed
  query into “nothing left to fix.” Retry with bounded network timeouts and
  record an actionable reporting error independently of the test verdict.

The last-evaluated head and finding history are delivery state, not another
evidence store or reuse authority. Losing them requires reconstruction from
R2 and the existing pull request, never a test rerun just for reporting.

## Findings and report contents

The generated spec explains the affected environment, summarizes active work,
and separates active, resolved, no-longer-applicable, and unverified findings.
It includes a section for human implementation notes outside generated content.
Every finding carries enough context to locate its actual evidence:

| Field | Content |
|---|---|
| Identity | Package, environment, gate, and finding kind; for tests, binary identifier and exact test name; for compilation, the failed build/target identity. |
| Status | Failing, conflicting evidence, slow, resolved, no longer applicable, or unverified, with the reason. |
| Diagnostic | Bounded failure summary from stored structured results or the verified report they cite; link to the source attempt and retained report. |
| First observed | Earliest retained failing attempt in this finding's history, with commit and observation ID; explicitly unknown if history is incomplete. |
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
must not be labeled test defects. Neither has a cell record, and GitHub
artifacts expire after 90 days, so they need a durable **run record**.

**Pending ruling `run-record-home`.** Recommended, and assumed by the rest of
this spec until ruled:

- The source is the `ci-post-merge-record` document that
  `2026-11-06-merge-triggered-os-runs` still owes for post-merge and recovery
  runs in `ci.yml`. This spec extends it only as compile findings need: each
  compilation or archive-production failure names its build identity
  (package, producer, target, profile, stage), and every planned build is
  listed with its result so a later success can resolve a compile finding.
  Version the change through `docs/cicd/schema-versions.md`.
- The protected ingestion job (`evidence-ingest.yml`, default-branch code)
  validates that document with the run's other artifacts and writes it once
  per environment as an immutable object under `rb/runs/{run_id}/{attempt}/`
  (`If-None-Match: *`; an equal duplicate succeeds, a different one fails
  visibly). No other job and no host writes this prefix (ruling
  `actions-central-writer`). Run records are small and are never pruned;
  their storage and operation cost belongs in r2's budget inventory.
- This spec owns the run-record schema and the ingestion extension. A run
  record is read by point lookup when the triggering run names it; the
  scheduled recovery may list `rb/runs/` past the last run it read, the only
  listing this feature performs.

If the post-merge record cannot represent a needed failure, extend that
producer/result contract before enabling this consumer.

Render diagnostics as inert text. Strip terminal control sequences, escape
Markdown table delimiters and markup, and disable accidental mentions. Limit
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
A threshold change can reclassify a retained measurement; explain that reason
instead of claiming the code became faster. Without suitable timing evidence,
keep the finding unverified. A removed test is no longer applicable once the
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
Changed inputs without proving a fix leave the old finding awaiting verification;
a demonstrated removal is recorded as no longer applicable, not passed.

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

Use one stable automation marker per repository/environment in the pull request
body and a stable branch per report episode. Discover by marker and base,
not title. Keep a single writer per environment across automatic and manual
replays. Updates must be idempotent: identical evidence and report content
produce no new commit or comment.

Before a person changes the branch, automation may update only its generated
spec sections through signed, fast-forward commits. It must never force-push,
rebase, reset, edit code, or remove human text. Before writing, verify the branch
head still matches the one read; a race requires rereading and reconciling.
Generated section markers are an ownership boundary: edits inside them also
count as human work and must not be overwritten.

Once a human adds a commit or edits generated content, stop automatic branch
commits. Continue refreshing one marked section of the pull request body,
including active/resolved findings and a link to a downloadable regenerated
spec. Preserve all other body text. This keeps evidence current without changing
the branch a developer is editing. The developer can apply the regenerated
sections explicitly; human implementation notes remain intact. A pull request
marked ready for review receives the same body-only treatment and is never
returned to draft automatically.

A manually closed, unmerged pull request suppresses automatic replacement for
that report episode. Record that suppression in durable reporting state and
show continuing failures in the run summary; an explicit resume command starts
a new episode. This prevents automation from reopening work a person declined.
A merged pull request does not suppress later findings.

If a branch push succeeds but pull request creation fails, recover the same
branch by marker on replay. If authentication, signing, permissions, or branch
protection refuses a write, report the blocked publication and preserve the
rendered report for retry; never bypass repository policy or create a duplicate.

## Workflow permissions and implementation boundaries

Run the writer from trusted default-branch code with the read-only bucket
credential (`EVIDENCE_R2_READ_*`) and only the GitHub permissions needed to read
runs and write the report branch and pull request. Do not give it the
`evidence-writer` environment, the bucket writer credential, or any Cloudflare
operator or retention token; it writes nothing to R2 (run records are written
by ingestion). Never execute fix-branch or fork code with its write
credentials. Keep commit authorship and signing consistent with repository
policy, and verify signatures before reporting successful publication. Provision
the authorized signing identity and unattended GitHub write credentials before
enabling automatic writes; do not assume the default workflow token can perform
every required operation. Treat emitted report text as data throughout.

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

These are not code; the plan must check each one as a capability check at the
start of the phase that needs it (plan rule 3 of
`2026-11-18-evidence-pipeline-readiness`) and stop, naming what is missing,
rather than discover it mid-phase.

| Precondition | Provided by | Needed for |
|---|---|---|
| A dedicated GitHub App for this feature, installed on the repository with Contents and Pull requests write only; repository variable `OS_FAILURE_REPORTS_APP_ID`, secret `OS_FAILURE_REPORTS_APP_PRIVATE_KEY`, variable `OS_FAILURE_REPORTS_BOT_LOGIN` | the author creates the App and sets all three | any branch or pull-request write; App-signed commits (the default workflow token cannot sign or trigger downstream workflows) |
| Repository secrets `EVIDENCE_R2_READ_*` (read-only bucket credential) | `2026-11-13-r2-evidence` (author task under ruling `operator-work-in-actions`) | every evaluation, including preview |
| R2 is the evidence authority: `python3 scripts/ci/evidence_client.py authority` prints `r2`, and `evidence-ingest.yml` is ingesting post-merge and recovery runs | `2026-11-13-r2-evidence` cutover | any meaningful evaluation; under `notes` or `paused` the workflow reports "authority not R2" and writes nothing |
| `ci-post-merge-record` produced by the post-merge lane in `ci.yml` | `2026-11-06-merge-triggered-os-runs` | compile and infrastructure findings |
| Run records written to the bucket by ingestion | this spec, once ruling `run-record-home` is made | compile findings that survive artifact expiry |
| The workflow file on `main` | an author merge | `workflow_run` and `schedule` fire only from the default branch's copy, and `workflow_dispatch` (including preview) can only run a workflow present on `main`; nothing can be exercised live from a feature branch |
| Repository variable `OS_FAILURE_REPORTS_ENABLED` = `true` | the author, after one successful preview | any automatic write; the implementation never sets it |

The definition-of-done preview (Phase 3) needs live R2 authority, the read
secrets, and the workflow merged to `main`; it cannot be met by an agent on a
branch. An implementation phase verified only locally ends at "implementation
complete, ready for review" with the live preview listed as an author step.

**Probe hazard.** The current `plan.md`'s Wave 1 prerequisite probe checks for
`.github/workflows/post-merge.yml` and `scripts/ci/post_merge_report.py`,
which will never exist, and `tools/evidence-store/api/openapi.yaml`, which r2
deletes. As written it stops Waves 2 and later on every run. The replan must
replace it with checks for things that will exist: the `evidence-client`
library items this feature calls, the post-merge lane in `ci.yml`, the
`ci-post-merge-record` schema, and, for operator phases only, the
preconditions above.

## Phases and acceptance

### Phase 1: Evidence-to-report decisions

Implement deterministic reconciliation on frozen canonical plans, frozen R2
cell records and run records, and report fixtures. Verify failures, compilation failures, slow successes,
retry conflicts, late uploads, partial reads, removed tests, threshold changes,
and evidence unavailable after retention. A scoped pass must not clear unrelated
findings or claim the whole environment passed.

### Phase 2: Publication and human ownership

Exercise a fake GitHub service and temporary repository: duplicate notifications,
concurrent writers, unchanged refreshes, interrupted push/create operations,
human commits and edits, ready pull requests, closed suppression, merge followed
by recurrence, and rejected signing/permissions. Verify that human code and
notes survive, unrelated pull request text stays intact, and diagnostics cannot
inject markup or commands. No live pull request or extra CI run is needed for
these checks.

### Phase 3: Enable and document

Enable only after every precondition above holds. Use an explicit preview
against one pinned `main` head, reading live R2 with the read-only credential,
to show the report without writing to GitHub; then the author sets
`OS_FAILURE_REPORTS_ENABLED` to enable reconciliation and recovery. This feature requires no performance spike or additional
benchmark matrix.

Acceptance requires one open report per target environment, all active findings
accounted for by cited evidence, retained resolution history, safe continuation
after human work begins, recovery without duplicate writes, and no changes to
test scheduling, merge policy, or release policy.

## Open questions

The draft's two original questions are answered above: slowness uses the
absolute threshold the slow-test log already applies (see "Slow-test policy"),
and resolved findings are kept and marked rather than replaced (see
"Resolution and history"), so the pull request shows what the fixes on its
branch achieved.

The 2026-11-19 revision raises two that need the author's ruling (listed in
`required_rulings`):

### Where do run records live? (`run-record-home`)

Compilation and infrastructure failures have no cell record. The design
planned an immutable run-record resource in the Worker store, which r2
retires. The question decides who writes the record, which spec owns its
schema, and whether `evidence-ingest.yml` (owned by r2) gains a step owned by
this spec. **Recommendation:** immutable objects under
`rb/runs/{run_id}/{attempt}/`, written only by the protected ingestion job
from the `ci-post-merge-record` artifact, schema owned by this spec. The body
above is written to that recommendation and marked pending.

### What wakes reconciliation? (`reconcile-trigger`)

r2 says to trigger from post-merge and recovery run completion, but records
become durable only after `evidence-ingest.yml` finishes, which itself starts
on `ci.yml` completion. A trigger on `ci.yml` alone races ingestion.
**Recommendation:** keep `workflow_run` on `ci.yml` (`push`, `schedule`,
`workflow_dispatch` on `main`) and wait, bounded at 30 minutes, for that run's
ingestion; otherwise mark the update incomplete for the scheduled recovery.
The alternative, `workflow_run` on the ingestion workflow, avoids the wait
but couples this feature to that workflow's name and chain depth.
