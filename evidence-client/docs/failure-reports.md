# OS failure reports

Pull requests run CI on Linux and macOS only. Native Windows
(`windows-latest`) and WSL2 (`wsl2-ubuntu`) run after a merge, on `main`,
and their failures are fixed forward. A **failure report** collects what
verified evidence says about one of those two environments at one `main`
commit: the tests and builds that fail, the tests that are slow, and the work
whose outcome nobody knows. Each environment gets its own report; the two are
never merged.

This page covers the read-only preview, how it reaches each finding, which
rules keep the report honest, and how the reporter workflow delivers a report
as a draft pull request with a live comment (see [Delivery](#delivery)). The
operator's runbook (rollout, replay, resume, recovering a stopped delivery,
and applying a regenerated spec) is
[Windows and WSL2 failure reports](../../docs/cicd/os-failure-reports.md).

## Preview a report

```sh
evidence-client failure-report preview --out target/failure-report
```

That evaluates the current tip of `main` for both environments and writes:

```text
target/failure-report/
├── windows-latest/
│   ├── spec.md       # the fix spec a report branch would start from
│   ├── comment.md    # the pull request comment it would post
│   └── summary.md    # this environment's workflow-run summary
├── wsl2-ubuntu/
│   └── …             # the same three files
└── summary.md        # the whole run's summary, with its run events
```

and prints a short account of each environment (`--output json` prints the
same as one JSON document). The command only reads: it writes nothing to the
evidence bucket, to Git, or to GitHub. Its options:

| Option | Default | Meaning |
| --- | --- | --- |
| `--head SHA` | a fresh pin of `main` | the commit to evaluate, 40 lowercase hex characters |
| `--environment ENV` | both | `windows-latest` or `wsl2-ubuntu`, or the slugs `windows` and `wsl2` |
| `--repo PATH` | the repository containing the current directory | where the commits and `.config/nextest.toml` are read |
| `--out DIR` | (required) | where the files are written |

"A fresh pin of `main`" reads `refs/remotes/origin/main`, or
`refs/heads/main` when there is no remote-tracking ref, and the output names
the ref it read. Fetch first to evaluate what GitHub has.

The command refuses, before reading any evidence and without writing a file:

- an invalid `--head` or `--environment` (exit 2, naming the flag);
- an evidence authority other than `r2` (exit 7): under `notes` or `paused`
  the bucket is not the record, so there is nothing to report from. The
  message gives the authority, where it was read, and why;
- a host with no store credential (exit 2), naming the `EVIDENCE_R2_*` and
  `EVIDENCE_R2_READ_*` variables and the host configuration file. A
  read-only credential is enough.

In Rust the same evaluation is
`EvidenceClient::evaluate_failure_report(&FailureReportRequest)`, and
`failure_reports::render::preview_files` turns each `EnvironmentReport` into
the files above.

## How a report is built

```mermaid
flowchart LR
    pin["pinned main head"] --> discover
    subgraph discover["1. Discovery"]
        attempts["run attempts admitted at the head"] --> plans["validated plans"]
        plans --> walk["commits back to each coverage boundary"]
    end
    discover --> evidence
    subgraph evidence["2. Evidence"]
        cells["cell evidence: JUnit reports, listings"]
        builds["build rows of each run record"]
        threshold[".config/nextest.toml slow threshold"]
    end
    evidence --> findings["3. Findings, statuses, verdict"]
    findings --> render["4. Render: spec, comment, summaries"]
```

1. **Discovery.** Every run attempt that ingestion admitted at the head is
   read from the bucket. Each finished attempt with a plan contributes that
   plan; overlapping plans are all applied, so no plan can hide a cell
   another one requires. An attempt that ended before planning proves no
   coverage, and one that is unfinished or does not verify makes the report
   incomplete; each becomes a **run event** naming the run and attempt.
   For an incremental coverage anchor, discovery walks the commits from the
   head back to the anchor's boundary (at most 512) and lists the attempts
   of every one of them, so a failure that an earlier push introduced is
   still found when a later run, or a later notification, is the one that
   triggers the report. Evidence an earlier report's open findings cite is
   reread by key even when it lies before the boundary (see
   [retained evidence](#retained-evidence)).
2. **Evidence.** For each required cell, the retained observations are read
   with their JUnit reports and, for a whole-tier pass, the expected listing
   of every test the tier holds. The run records add each planned build's
   classified outcome. The slow threshold is read from
   `.config/nextest.toml` at the head itself.
3. **Findings.** Each finding has a stable identity (below), a status, and
   citations: the run, attempt, job, commit, observation, and bucket key of
   its first and latest evidence.
4. **Render.** The report becomes inert Markdown (see
   [render safety](#render-safety)).

A round reads everything and then lists each prefix again. If a listing
changed in between (an ingestion finished meanwhile), the round runs once
more; if it changes again, the report is marked incomplete rather than
reporting a moving target. Each round has a five-minute deadline; a round
past it keeps every previously reported finding unchanged and makes the
report incomplete.

### Incomplete evaluations

An evaluation that could not read everything (an unfinished ingestion, an
unreadable plan or record, a listing that kept changing, a round past its
deadline, a head without a trustworthy plan) still reports what it could
verify. Each environment's report then:

- has the verdict `incomplete`, so it never claims to be `green` or clear;
- lists every interruption as unverified work, naming the run and attempt
  where one is known, so a published report shows what was not read, not only
  the run summary;
- keeps each earlier finding it could not re-check as `unverified`
  ("awaiting verification: …"), never as resolved;
- keeps the active findings it verified from what it did read.

For example, if attempt 2 of run 901 stops before its records are written
while attempt 1 shows `tests::other` failing, the Windows report says
coverage was not read completely, lists `run 901 attempt 2` as unverified
work, and still lists `tests::other` as failing.

When the head has no trustworthy plan, or the round ran out of time, nothing
is concluded about the head: the earlier findings are shown exactly as they
were, and none of them counts as a newly established finding (see
[what a delivery writes](#what-a-delivery-writes)).

## Findings

A finding's identity never includes message text, so a changed diagnostic
updates the same finding instead of opening another.

| Kind | Identity | Raised when |
| --- | --- | --- |
| test failure | cell, test binary, test name | a cell's report names the failed test |
| slow test | cell, test binary, test name | a completed test took at least the threshold |
| cell failure | cell | a cell failed and its report is missing or unreadable, so the test is unknown |
| build failure | producer, package, target, profile, stage | a planned build failed to compile |

A cell is `package / environment / gate`, for example
`alpha / windows-latest / L1`. A build is attributed to the environment
whose cells it fed: the WSL2 cells run the Linux build's archive, so a Linux
compile failure that blocked a WSL2 cell is a WSL2 finding, listing only the
WSL2 cells, with producer `ubuntu-latest`. It never appears in the Windows
report.

A test can be both failing and slow; it then has two findings, and only the
failure carries the diagnostic.

### Statuses

| Status | Active | Meaning |
| --- | --- | --- |
| `failing` | yes | the newest surviving evidence that covers it failed |
| `conflicting` | yes | passing and failing evidence for the same inputs with no order between them |
| `slow` | yes | a verified measurement at or above the threshold, not superseded by a faster one |
| `resolved` | no | a later qualifying observation that covers it passed |
| `no-longer-applicable` | no | canonical coverage shows the test or build is gone |
| `unverified` | no | the evidence needed to decide is missing, expired, or not comparable |

"Later" means ordered: a retry that names the attempt it retries, a later
attempt of the same run, or evidence at a descendant commit. Without an
order, a pass does not hide a failure; the two are `conflicting`.

What can resolve what:

- A **whole-tier** pass resolves any failure in its cell. A **narrowed**
  pass resolves only the tests its filter names: exactly
  (`test(=tests::broken)`, or a union of such terms), or through the plan's
  selectors (one test, a test and its generated cases, or a whole test
  binary). Any other filter resolves nothing. Every other finding in
  the cell stays open, and a narrowed pass never proves the cell.
- A test the cell's whole-tier expected listing no longer names is
  `no-longer-applicable`, whether its finding was failing or slow. So is a
  build whose cell is no longer required. A test that a narrowed pass's
  filter leaves out is not removed, and a slow test the listing still names
  stays `unverified` until a new measurement decides it.
- A later successful build of the same producer, package, target, and
  profile resolves a build failure. "Later" is ordered after every attempt
  the finding cites, so a success that nothing orders after the original
  failure resolves nothing.
- A changed threshold reclassifies a slow test, and the finding says so
  (`the threshold changed from 5 s to 10 s`). The earlier threshold comes
  from the stored finding history, which keeps every finding's measurement
  (measured seconds, outcome, and the threshold's seconds,
  `.config/nextest.toml` blob, and commit), so the explanation survives
  after the earlier report and its evidence are gone. A finding that was
  never timed is stored without a measurement; none is invented.

A finding from an earlier report whose evidence has since expired is not
forgotten: it becomes `unverified` ("awaiting verification: …") and keeps its
first-observed history.

Losing a report never turns an unordered pass into a resolution. An earlier
failing or slow test finding cites the observations it came from. When one of
those observations' reports can no longer be read (the attachment expired, or
the observation itself no longer qualifies), a pass or a measurement below the
threshold clears the finding only if it is ordered after that observation: an
explicit retry of it, or evidence at a descendant of its commit. Otherwise
the finding stays `unverified`, naming the observation and why it could not
be reread, and keeps its original citations and measurement. For example, if
run 900 at C3 failed `tests::broken` on Windows and its JUnit report has since
expired:

- a pass at C3 that names no retry leaves the finding `unverified` ("the
  report of observation … is not retained, and no current observation that
  passes the test is ordered after it"); the failed cell beside it stays
  `conflicting`;
- a pass at C3 that retries that observation, or a pass at a later commit,
  resolves it.

With both reports still readable, the same unordered pass makes the test
`conflicting` (or keeps a slow test `slow`), as described above. The same
rule holds a failed-cell finding (one whose test is unknown): when an
observation it cites no longer qualifies, a passing whole-tier observation
resolves it only if it retries that observation or ran at a descendant of its
commit. A finding from an older history that cites no observation is resolved
by any qualifying pass.

### Retained evidence

Each finding in the stored history records where its evidence is kept, so the
next evaluation can read it again with one lookup by key, without listing
anything. There are two kinds of source:

| Source | Used by | Reread through |
| --- | --- | --- |
| `cell-index`: a `main/` cell index key | test and cell findings | the cell's evidence, even after its inputs (and so its key) changed |
| `run-record`: `rb/runs/<run>/<attempt>/post-merge-record.json` and the commit the attempt was admitted at | build findings | the attempt's admitted-commit index entry, verified exactly as discovery verifies an attempt |

While a build finding is open, every run record it cites that discovery did
not find inside the current boundary is reread. The attempt must still
verify, its commit must be an ancestor of the evaluated head, and its record
must carry this build's compile failure for this environment. A reread
record is history, never current evidence. For example, if run 900 at C1
failed to compile `alpha` for WSL2 and the next plan's boundary is C2:

- with a successful Linux build of `alpha` at C3, the finding is `resolved`;
- with no build of it inside the boundary, the finding stays `unverified`
  ("its original run record (run 900 attempt 1) was reread and still
  reports the compile failure…"), keeps its first-observed history, and
  shows the compiler diagnostic recovered from the record. It is not
  `failing`: only a failure inside the boundary establishes that;
- if the record can no longer be read (retention removed it, it no longer
  verifies, or it does not carry that failure), the finding stays
  `unverified` with that reason, the run is listed as unverified work, and
  that environment's report is `incomplete`.

The index entry of each reread attempt joins the evaluation's read set, so
publication refuses if it changed after the evaluation read it.

The history keeps at most 256 impacted cells and 32 resolving IDs per
finding; any beyond that are counted, and the report says how many were not
retained. A build finding with uncounted cells is never proven
`no-longer-applicable`: a cell the history no longer names might still be
required, so it stays `unverified`.

### Unverified work is not a defect

An interrupted build, a cancelled job, a cell that never ran, or inherited
coverage that cannot be verified is **unverified work**: an item with its run
and job citation, listed apart from findings. It never counts as a failure,
and it never counts as a pass.

### Verdicts

Each environment gets one verdict:

| Verdict | When |
| --- | --- |
| `active` | at least one finding is active |
| `incomplete` | the evidence was not read completely; active findings verified in what was read are still listed |
| `scope-clear` | read completely and nothing active, but required coverage is not fully proven |
| `green` | every required cell is proven, no gap, no unverified work or finding, and a known threshold |

`scope-clear` is deliberately not `green`: an empty scope proves nothing, an
accepted capability gap is counted but never passes, and inherited coverage
counts only when its certification is stored durably in the bucket. A
coverage pointer that moved without one is unverified work.

## Input rules

Every input either reads whole or is refused with its location; nothing is
read leniently into a smaller, more comfortable answer.

**Nextest JUnit reports.** A report must be exactly one complete
`<testsuites>` root of uniquely named `<testsuite>` (binary) and
`<testcase>` (test) elements. Truncated or malformed XML, a DTD, trailing
content, a duplicate suite or case, or an element where Nextest never writes
one refuses the report with its byte offset and element path, for example
`JUnit report at byte 71 (testsuites/testsuite[alpha::alpha]): …`. A refused report identifies
no test, so its cell's failure becomes a cell failure. The one lenient field
is a case's `time`: a missing or unusable value means the timing is unknown,
and the outcome still counts. A `<failure>` or `<error>` fails a case and
`<skipped>` skips it; Nextest's retry records change nothing, so a test that
passed on a retry is passed. Setup-script suites (`@setup-script:…`) are
validated and then ignored.

**The slow threshold.** The threshold is the period of
`[profile.default] slow-timeout` in `.config/nextest.toml` at the evaluated
head, given as a string (`slow-timeout = "5s"`) or as a table with a string
`period`. Every profile and per-test override is measured against it. A test
at exactly the period is slow. A missing file, invalid TOML, a duplicate key,
or an unreadable duration leaves the slow side **unverified**, located as
`.config/nextest.toml: profile.default.slow-timeout` or
`.config/nextest.toml: byte N`; it is never treated as zero, and failures are
still reported.

**Run records.** Each attempt's admission, record, and plan are verified
against the digests stored with the attempt. An attempt whose members do not
verify is a run event, and nothing in it is concluded.

## Render safety

Evidence text comes from test output and must not act on the page it lands
on:

- inline text (test names, reasons) is single-line and inert: Markdown and
  HTML punctuation is escaped, workflow expressions and template
  interpolation cannot survive, no line can start a directive, and GitHub
  creates no mention, issue reference, or autolink from it;
- diagnostic excerpts are stripped of terminal control sequences, have
  recognized credentials and the workflow's secret values redacted, are
  capped at 20 lines and 4 KiB, and are placed in a fenced block;
- links are built only from validated identifiers (the repository, run,
  attempt, job and artifact IDs, 40-hex commits); a URL inside evidence text
  is never a link, and bucket keys and digests appear as code;
- the pull request comment is capped at 60 KiB, and rendering the same
  report always yields the same bytes.

## Delivery

The reporter workflow (`.github/workflows/os-failure-reports.yml`) turns an
evaluation into one live report per environment on GitHub:

- a **draft pull request** from a report branch, whose single commit adds the
  generated fix spec, the snapshot of the findings when the report opened;
- one **report comment** on that pull request, rewritten after each
  evaluation, which is the current status.

Everything the workflow writes is decided by the client; the workflow only
runs three commands in order. This section explains what each run writes,
how a report changes hands to a developer, and how to stop and restart
reports.

### When the workflow runs

| Trigger | What it evaluates | Publishes |
| --- | --- | --- |
| `Evidence ingestion` completes (any conclusion) | current `main`, both environments | yes, if the ingestion read a `push` or `recheck` run of `ci.yml` on `main` |
| dispatch, `mode: preview` | current `main`, or the `head` input (`main` or an ancestor of it) | never |
| dispatch, `mode: reconcile` | current `main`, `environment` (default both) | yes |
| dispatch, `mode: resume`, `closed_pr: N`, one `environment` | current `main`, that environment | yes, releasing the suppression `N` caused (below) |

An ingestion is **attributed** by its own `ci-ingestion-source-<attempt>`
artifact: the source run must be `ci.yml` on `main`, with an event of `push`
or `workflow_dispatch` and a proved mode of `push` or `recheck`. A pull
request's, a fork's, a scheduled, a full-mode, or an unattributed run is
evaluated and summarized but never published, so nothing already delivered
changes. A dispatch is accepted only on `refs/heads/main`, with exactly the
inputs above: `head` only for a preview, `closed_pr` (a positive decimal) only
and always for a resume, and a resume names one environment.

All invocations share one concurrency group and wait for each other, so the
two environments and every pending resume take turns on the same state.

```mermaid
flowchart LR
    E[evaluate<br/>read-only] -->|proposal.json| C[check-publication<br/>read-only]
    C -->|exit 0| T[mint the App token]
    T --> P[publish<br/>one delivery per environment]
    C -->|exit 3: disabled| G[green, nothing written]
    C -->|exit 1: refused| R[red, nothing written]
```

### The three commands

**`failure-report evaluate --event-file FILE --repo PATH --out DIR`** checks
the event (above), pins `main` from the checkout, reads each environment's
delivery state for its retained findings, evaluates, and writes the same
files as `preview` into `DIR`. For a run that may publish it also writes
`proposal.json` (`ci_failure_report_proposal` version 1: the rendered spec
and comment, the finding history, and every evidence version the evaluation
read) and `proposal.sha256`, the proposal's canonical digest. When the
ingestion is not attributed or the state cannot be read, no proposal is
written and `summary.md` starts with the reason.

**`failure-report check-publication --proposal FILE`** reads, and writes
nothing. It refuses (exit 1) unless:

- `FILE` is canonical and its digest is the one in `proposal.sha256` beside
  it, so an edited artifact is never published;
- the proposal is for this repository and was evaluated by this exact run
  and attempt (its artifact is `os-failure-report-<attempt>`), and this
  run's event and mode are the proposal's;
- `main` is still the evaluated head. A proposal is never published over a
  newer `main`; the next evaluation publishes instead;
- every bucket object and listing the evaluation read is unchanged;
- a resume's pull request is still closed without a merge, and each
  environment's delivery state reads and is trusted.

`OS_FAILURE_REPORTS_ENABLED` must be `true`. Otherwise the command exits 3,
and the workflow ends green as a read-only evaluation, except for a resume,
which is refused (exit 1) so the request is not silently dropped.

**`failure-report publish --proposal FILE`** makes the same checks, then
delivers each environment in the proposal. Before every write it checks again
that publication is enabled, the authority is still `r2`, `main` has not
moved, the evidence is unchanged, and a resumed pull request is still closed.
A failed check stops that environment with its pending step kept; the other
environment is still delivered. The output lists one outcome per
environment: `delivered`, `unchanged` (nothing to write), `summary-only`
(nothing to publish, or suppressed), or `stopped` with the step and reason.

### What a delivery writes

Each environment's progress is recorded in a state document on the
`ci/report-state` branch (`windows-latest.json` or `wsl2-ubuntu.json`,
`ci_failure_report_state` version 1). Every change to it is a signed commit
by the reporting App that changes that one file, made only if the branch head
is still the one last read (a compare-and-swap). Before each outward write the
state records the intended step, and after GitHub shows the result the state
records the step as verified:

```mermaid
stateDiagram-v2
    [*] --> reserved: state CAS reserves the episode
    reserved --> spec_verified: report branch at main, signed spec commit
    spec_verified --> draft_verified: App opens the draft
    draft_verified --> comment_verified: workflow token posts the comment
    comment_verified --> complete: state records the delivered report
    complete --> comment_verified: a later evaluation changes the report
```

A report's **episode** is named by the UTC date of its first publication
attempt: branch `ci/os-failures/windows/2026-11-23` with spec
`fixes/2026-11-23-windows-failures/spec.md` (`wsl2` for WSL2). If that name
was used before, the first free suffix from 2 is added to both
(`ci/os-failures/windows/2026-11-23-2`, `fixes/2026-11-23-windows-failures-2/spec.md`).

Who writes what:

| Write | Credential | Identity checked on readback |
| --- | --- | --- |
| state commits, report branch, spec commit | the App's installation token (`OS_FAILURE_REPORTS_APP_TOKEN`) | GitHub-verified signature, author `OS_FAILURE_REPORTS_BOT_LOGIN`, expected parent, one changed path |
| draft pull request | the App's token | author is the App, head is the report branch in this repository, base `main` |
| report comment (create, then edit) | the workflow token (`GITHUB_TOKEN`) | author `github-actions[bot]` (user ID 41898282) and the environment's marker |

A new episode opens only when the evaluation established active findings
from a verified plan's evidence, whether or not other coverage is missing; the
report then says which coverage it could not read. Incomplete coverage alone,
or findings only carried forward by an evaluation that read no plan, is a
summary, never a pull request. Once a draft exists, every later evaluation
updates only the comment, including an incomplete one (the comment then shows
the interruption and the findings still verified) and one that shows every
finding resolved. Completeness never decides whether a report publishes;
the checks before every write (an unchanged `main` and unchanged evidence)
do. When a report's content is unchanged (links to the preview
artifact aside), a run writes nothing. If a response is lost, the next round
looks up the exact branch, pull request, and marked comment before writing
again, so a retry never opens a second report.

Comments are the one write GitHub cannot guard with a compare-and-swap, so
the workflow's single concurrency group is what keeps two publishers from
posting at the same moment. If a report pull request ever holds two marked
comments by the workflow identity, delivery for that environment stops and
writes nothing until a person deletes the extra comment.

### Handing a report to a developer

Automation never marks a report ready, merges, closes, reopens, or pushes to
it, and never edits its title, body, or branch after the draft is opened. Any
of these hands the report off:

- marking the pull request ready for review;
- editing its description;
- pushing a commit to the report branch.

After a handoff the comment still updates, and developer commits and notes
are never touched. Merging the pull request ends the episode; a later
regression opens a new one.

### Stopping and resuming reports

Closing a report pull request without merging it **suppresses** its
environment: no new report opens for it, and the findings appear only in run
summaries. To allow one new report, dispatch the workflow with `mode:
resume`, the environment, and `closed_pr` set to the closed pull request. A
resume without actionable findings is kept until findings return.

To stop all publication, set the repository variable
`OS_FAILURE_REPORTS_ENABLED` to anything but `true`; every run is then a
read-only evaluation, and a resume is refused.

### When the state document is lost

The state document is the only copy of an environment's finding history and
of the evidence keys an evaluation rereads to keep old findings in the
report. If `ci/report-state` is deleted, or no longer holds the environment's
document, delivery rebuilds what other sources can prove and stops where they
cannot.

It finds earlier reports from the **pull requests into `main`**, not from the
report branches, because a closed or merged report's branch may have been
deleted. Every pull request whose head is one of the environment's report
branches must be the App's, from a branch in this repository, and the only
pull request of that branch; every surviving report branch must have one.
Anything else stops delivery and writes nothing. The latest report decides:

| Latest report | What delivery does |
| --- | --- |
| none, and no report branch | starts as a first delivery |
| merged | records the ended episode; a regression opens a new report |
| closed without merging | restores the suppression; only a resume naming it opens a new report |
| open, with no report comment yet | rebuilds the episode and posts the comment |
| open, with a report comment | **stops** and writes nothing (see below) |

The open report's comment shows history that only the lost document held.
The evaluation that produced the current proposal could not reread that
history's evidence, so refreshing the comment would replace the history with
the newest findings. Instead each run stops with a reason naming the pull
request. Choose one:

- **Restore the branch** (keeps the history). Find the head the branch had
  when it was deleted, then recreate it there. Every commit on it is still
  App-signed, so it is trusted again:

  ```sh
  gh api "repos/{owner}/{repo}/activity?ref=refs/heads/ci/report-state&activity_type=branch_deletion" --jq '.[0].before'
  gh api repos/{owner}/{repo}/git/refs -f ref=refs/heads/ci/report-state -f sha=<that commit>
  ```

- **Start over** (drops the history). Close the report pull request; the
  next run records the closure as a suppression. Then
  [resume](#stopping-and-resuming-reports) naming it. The new report's
  history starts from the evaluation's current evidence; the closed report
  and its comment keep the old one.

A pending resume is kept only in the state document. If the document is lost
before findings return, the environment stays suppressed; dispatch the resume
again.

### Environment

| Variable | Read by | Meaning |
| --- | --- | --- |
| `GITHUB_REPOSITORY`, `GITHUB_EVENT_NAME`, `GITHUB_EVENT_PATH`, `GITHUB_RUN_ID`, `GITHUB_RUN_ATTEMPT`, `GITHUB_API_URL` | all three | set by GitHub Actions; the API must be `https://` |
| `GITHUB_TOKEN` | all three (`evaluate`: not for a preview) | the workflow token: every GitHub read, and the report comment |
| `OS_FAILURE_REPORTS_BOT_LOGIN` | all three (`evaluate`: not for a preview) | the App's bot login, for example `os-failure-reports[bot]` |
| `OS_FAILURE_REPORTS_ENABLED` | `check-publication`, `publish` | publication happens only when `true` |
| `OS_FAILURE_REPORTS_APP_TOKEN` | `publish` | the App's installation token |
| `EVIDENCE_R2_READ_*` | all three | the read-only store credential |

A missing variable is named and nothing is read or written (exit 2).
