---
kind: feature
name: os-failure-reports
date: 2026-11-06
status: finalized-spec
depends-on:
  - 2026-11-06-merge-triggered-os-runs
related:
  - 2026-11-13-r2-evidence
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
reviewed_by: codex/gpt-6.1-sol
reviewed_on: 2026-11-12
review_iterations: 0
implemented: false
needs_rulings: false
---

# Turn OS failures into a fix pull request

## Why

Windows and WSL2 failures found after merge need to be fixed forward. Today
someone has to read the logs and assemble the work. A recorded failure should
instead produce a to-do list with a branch on which to fix it.

**Reader's note:** today Windows and WSL2 run nightly. The prerequisite
`2026-11-06-merge-triggered-os-runs` intentionally moves their work to after
each merge and includes compilation failures in the record. This feature
consumes those results; it does not change scheduling. The shared Rust evidence
client and authoritative store arrive through that prerequisite's dependency
chain. The currently deployed store is not yet CI's authority, so this feature
must not be enabled against today's manually populated development service.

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

Use the prerequisite's shared Rust client and verifier, with the supplied
canonical plan and coverage requirements. Do not query the store's database
directly, interpret raw workflow logs as test results, or calculate another
set of required packages. A **cell** is one `{package, environment, gate}`;
a gate is a required activity such as compilation or a test tier. Package
areas group the display only.

- Refresh after results for a `main` commit have been durably published,
  including successful runs with slow tests, failing runs, and partial runs
  with some completed cells. Results supplied by an authorized host count
  through the same verifier; workflow completion alone is not the trigger.
- Use the evidence client's change feed to request refreshes, coalescing them
  per environment. A trusted default-branch workflow consumes those requests;
  an explicit unattended replay command runs the same reconciliation for a
  pinned `main` head. A periodic recovery invocation catches missed requests
  without scheduling tests. Persist a feed checkpoint only after its report
  updates succeed; an expired checkpoint requires a fresh snapshot.
- Evaluate a pinned current `main` head against one complete store snapshot,
  including every page, retry predecessor, and report-location update through
  its watermarks. Record the head, evidence revision, verifier policy, and
  coverage boundary in the report. Validate these again before publication;
  changed inputs or a changed evidence revision require reevaluation.
- Only attempts reachable from the evaluated `main` head and applicable under
  the shared verifier's rules establish current findings. A failure on an
  unmerged fix branch can be shown as work-in-progress context, but cannot
  establish that `main` recovered or regressed.
- Reconcile cells across runs. An unselected package, skipped job, superseded
  queued run, missing report, or accepted capability gap does not mean pass.
  A scoped successful run cannot clear findings for work it did not prove.
- Store outages, incomplete reads, and unavailable reports leave prior
  findings intact and mark the update incomplete. Preserve failure metadata
  even if diagnostic bytes are unavailable. Never turn an empty or failed
  query into “nothing left to fix.” Retry with bounded network timeouts and
  record an actionable reporting error independently of the test verdict.

The reporting checkpoint and finding history are delivery state, not another
evidence store or reuse authority. Losing them requires reconstruction from
the store and existing pull request, never a test rerun just for reporting.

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

Compilation failures must be reportable without inventing a test name or test
count. Consume the structured compilation result delivered by the prerequisite.
Infrastructure interruptions and missing coverage appear separately as
unverified work, with a stored reason and a run/job link where available; they
must not be labeled test defects. If the prerequisite cannot represent a needed
failure, extend that producer/result contract before enabling this consumer,
versioning affected formats through `docs/cicd/schema-versions.md`.

Render diagnostics as inert text. Strip terminal control sequences, escape
Markdown table delimiters and markup, and disable accidental mentions. Limit
each excerpt to 20 lines and 4 KiB, marking truncation and linking to the full
report. Do not publish credentials or private store download URLs; link through
an authenticated evidence locator. Fetch reports only through the client's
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

Run the writer from trusted default-branch code with a read-only evidence-store
identity and only the GitHub permissions needed to read runs and write the
report branch and pull request. Do not grant it store producer, operator, or
retention permissions. Never execute fix-branch or fork code with its write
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

## Phases and acceptance

### Phase 1: Evidence-to-report decisions

Implement deterministic reconciliation on frozen canonical plans, snapshots,
and report fixtures. Verify failures, compilation failures, slow successes,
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

Enable only after the prerequisite supplies authoritative results and required
publication credentials exist. Use an explicit preview against one pinned
snapshot to show the report without writing to GitHub, then enable reconciliation
and recovery. This feature requires no performance spike or additional
benchmark matrix.

Acceptance requires one open report per target environment, all active findings
accounted for by cited evidence, retained resolution history, safe continuation
after human work begins, recovery without duplicate writes, and no changes to
test scheduling, merge policy, or release policy.

## Open questions

None. The draft's two questions are answered above: slowness uses the absolute
threshold the slow-test log already applies (see "Slow-test policy"), and
resolved findings are kept and marked rather than replaced (see "Resolution and
history"), so the pull request shows what the fixes on its branch achieved.
