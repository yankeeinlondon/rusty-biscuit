# Windows and WSL2 failure reports

Pull requests in this repository run CI on Linux and macOS only. Native
Windows (`windows-latest`) and WSL2 (`wsl2-ubuntu`) are tested after a merge,
on `main`, and their failures are fixed forward. The **OS failure reporter**
turns what those runs prove into a to-do list: for each environment with
failing or slow tests, or failed builds, it opens one **draft pull request**
whose branch holds a generated fix spec, and keeps one **report comment** on
that pull request up to date as later runs land.

The reporter is advisory. It runs no tests, never gates a merge (`ci-gate`
does not depend on it), and never authorizes a release.

This page is the operator's runbook: how the reporter fits after evidence
ingestion, who owns which branch and comment, the commands for previewing,
replaying, and resuming, how to recover a failed write, what a report costs,
and how to roll the reporter out. The detailed rules (how findings and
verdicts are decided, the delivery protocol, and every command's flags and
exit codes) live in the evidence client's
[failure reports](../../evidence-client/docs/failure-reports.md) and
[CLI](../../evidence-client/docs/cli.md#failure-report-preview) pages.

## What you can do

| Task | Where |
| --- | --- |
| See what a report would say, without writing anything | [Preview a report](#preview-a-report) |
| Refresh the reports of current `main` now | [Reconcile `main`](#reconcile-main) |
| Restore a run record that ingestion did not store | [Replay one ingestion](#replay-one-ingestion) |
| Allow a new report after closing one | [Resume after closing a report](#resume-after-closing-a-report) |
| Fix the failures on a report branch | [Work on a report](#work-on-a-report) |
| Bring a stale spec up to date after you started editing | [Apply a regenerated spec](#apply-a-regenerated-spec) |
| Understand a red reporter run | [Recover a stopped delivery](#recover-a-stopped-delivery) |
| Turn the reporter on, or off | [Roll out the reporter](#roll-out-the-reporter), [Stop publishing](#stop-publishing) |

## From ingestion to a pull request

Three workflows take part. `ci.yml` tests `main` after each merge (or on a
manual re-check). `evidence-ingest.yml` copies that run's results into the
evidence bucket, the R2 object store that holds every verified test result.
`os-failure-reports.yml` then reads the bucket and publishes the reports.

```mermaid
flowchart TD
    CI["ci.yml on main<br/>(push or recheck)"] -->|completed| Ingest
    subgraph Ingestion["evidence-ingest.yml (protected)"]
        Ingest["ingest: cell evidence and<br/>run records into R2"] --> Certify["certify: coverage anchors"]
        Certify --> Receipt["receipt: source.json<br/>(which CI attempt was read)"]
    end
    Ingest --> Bucket[("evidence bucket<br/>main/ cells, rb/runs/ records")]
    Receipt -->|"completed, any conclusion"| Evaluate
    subgraph Reporter["os-failure-reports.yml"]
        Evaluate["evaluate (read-only):<br/>proposal.json, previews, summary"] --> Check["check-publication (read-only)"]
        Check -->|"may publish"| Token["mint the App token"]
        Token --> Publish["publish: one delivery<br/>per environment"]
    end
    Bucket -.->|"read-only credential"| Evaluate
    Publish --> State["ci/report-state<br/>(delivery state, App commits)"]
    Publish --> PR["draft pull request<br/>ci/os-failures/{os}/{date}"]
    Publish --> Comment["one report comment"]
```

1. **CI runs.** A push to `main`, or a manual re-check, runs `ci.yml`, which
   writes an admission (which `main` commit it tested) and a post-merge
   record (what each build and cell did) as artifacts.
2. **Ingestion stores them.** `evidence-ingest.yml` imports the cell results
   and keeps a durable copy of the admission, record, and plan under
   `rb/runs/`, so a compile failure stays reportable after GitHub deletes
   the run's artifacts. Its last job publishes a **source receipt** naming
   the CI run and attempt it read, even when ingestion itself failed. See
   [evidence ingestion](evidence-ingestion.md#keep-a-durable-run-record).
3. **The reporter wakes.** Every completed ingestion, whatever its
   conclusion, starts `os-failure-reports.yml` on the default branch. It
   evaluates the current `main` tip for both environments, using the source
   receipt only to decide whether the run may publish.
4. **The reporter publishes.** If the evaluation found something actionable
   and publication is enabled, it opens or refreshes the environment's draft
   pull request and comment, recording each step on the `ci/report-state`
   branch.

A report always describes `main`'s tip, not the commit that triggered the
run: a later run may supply evidence about an earlier commit, but it cannot
supply the plan for a newer one.

### What a report proves, and what it does not

A report claims only what verified evidence supports:

- **A failure needs a verified failing result.** A failed test is named only
  when the stored test report names it. A cell (one package, environment,
  and test tier) that failed without a readable report becomes a cell
  failure with an unknown test, never a guessed one.
- **Partial proof stays partial.** A cancelled job, an interrupted build, a
  cell that never ran, or an accepted capability gap is listed as
  **unverified work**. It is never a failure and never a pass.
- **Inherited coverage is checked, not assumed.** A scoped run may test only
  what changed and inherit the rest from an earlier certified commit (its
  coverage anchor). The reporter counts inherited coverage only when the
  bucket holds the certification that granted it; otherwise the inherited
  cells are unverified work.
- **Each environment has one verdict.** `active` (something to fix),
  `incomplete` (some evidence could not be read; what was verified is still
  listed, with the interruption as unverified work),
  `scope-clear` (read completely, nothing active, but not every required
  cell is proven), or `green` (every required cell proven, nothing active or
  unverified). An empty or narrow plan alone never makes an environment
  green.
- **History is kept.** Findings from earlier evaluations stay in the report
  as `resolved`, `no-longer-applicable`, or `unverified` instead of
  disappearing, so a reviewer can see what the fixes on the branch achieved.

Windows and WSL2 are always reported separately, even when their messages
match. A Linux build failure appears in the WSL2 report when it blocked a
WSL2 cell, because WSL2 runs the Linux build's test archive.

## Who owns what

The reporter writes through two GitHub identities. The **report App** is a
dedicated GitHub App with Contents and Pull requests write; its commits carry
GitHub-verified signatures. The **workflow token** is the `GITHUB_TOKEN`
GitHub gives each workflow run.

| Thing | Created by | Afterwards owned by | Automation may later |
| --- | --- | --- | --- |
| `ci/report-state` branch (`windows-latest.json`, `wsl2-ubuntu.json`) | the App | the App alone | commit to it, one signed compare-and-swap commit per state change |
| report branch `ci/os-failures/{os}/{date}` | the App, at `main` | whoever works on the fix | nothing after its one spec commit |
| spec `fixes/{date}-{os}-failures/spec.md` | the App's single commit | the developer | nothing |
| draft pull request (title, body, draft state) | the App | the developer | nothing |
| the report comment (marked `<!-- os-failure-report:v1:{environment} -->`) | the workflow token | the reporter | rewrite it after each evaluation |

`{os}` is `windows` or `wsl2`, and `{date}` is the UTC date of the first
publication attempt. If that name was already used, a suffix from `-2`
upward is added to both the branch and the spec directory.

Automation never marks a report ready for review, merges, closes, reopens,
or pushes to it after the first commit. A developer **takes over** a report
by pushing a commit to its branch, editing its description, or marking it
ready. After that the comment still refreshes; nothing else is touched.

## Preview a report

A preview evaluates one `main` commit and writes the files a report would
publish, without writing to the bucket, Git, or GitHub.

**Locally**, with a read-only bucket credential (`EVIDENCE_R2_READ_*`) and a
fetched checkout:

```sh
git fetch origin main
evidence-client failure-report preview --out target/failure-report
# or one environment at one commit:
evidence-client failure-report preview --head <40-hex sha> --environment wsl2 --out target/failure-report
```

It writes `spec.md`, `comment.md`, and `summary.md` for each environment
under `target/failure-report/<environment>/`, prints a short account, and
ends with what it read from the bucket, for example:

```text
Evidence bucket: 31 object reads (48213 bytes), 6 version checks, and 9 listing pages; nothing was written to it.
```

**In CI**, which uses the workflow's own credentials and shows the result in
the run summary:

```sh
gh workflow run os-failure-reports.yml --ref main -f mode=preview -f head=<40-hex sha>
```

`head` must be `main` or an ancestor of it, and may be omitted to preview
the current tip. A preview never reaches the publish job. Its files are in
the run's `os-failure-report-<attempt>` artifact for 30 days.

## Reconcile `main`

Each ingestion already wakes the reporter. To refresh both reports now (for
example after enabling publication, or after fixing a stopped delivery):

```sh
gh workflow run os-failure-reports.yml --ref main -f mode=reconcile
# or one environment:
gh workflow run os-failure-reports.yml --ref main -f mode=reconcile -f environment=wsl2-ubuntu
```

Reconciling runs no tests; it re-reads what the bucket already holds. When
proof is missing because the source CI run never produced it, run a CI
re-check instead (`gh workflow run ci.yml --ref main -f mode=recheck`), and
its ingestion wakes the reporter.

## Replay one ingestion

When a run summary says an ingestion attempt "could not be attributed", or a
report lists an unfinished run record, the ingestion of that CI attempt did
not finish storing its records. While the source run's artifacts still exist
(90 days), replay its ingestion; this repairs the records without running CI
again:

```sh
gh workflow run evidence-ingest.yml --ref main \
  -f expected-main="$(git rev-parse origin/main)" \
  -f source_run_id=<ci run id> -f source_attempt=<attempt>
```

`expected-main` must be the full current `main` commit (fetch first). The
replay fills only missing members, writes the run's index reference last,
and publishes a new source receipt, whose completion wakes the reporter. See
[replay one attempt](evidence-ingestion.md#keep-a-durable-run-record).

## Resume after closing a report

Closing a report pull request without merging it **suppresses** that
environment: no new report opens, and its findings appear only in run
summaries. To allow one new report, name the closed pull request:

```sh
gh workflow run os-failure-reports.yml --ref main -f mode=resume -f environment=windows-latest -f closed_pr=<number>
```

The resume is checked against the live pull request (it must be closed
without a merge) and saved. If there is nothing actionable right now, it is
kept until findings return. A resume is refused, and the run fails, while
publication is disabled, so the request is never silently dropped.

Merging a report pull request needs no resume: it ends the episode, and a
later regression opens a new report from `main`.

## Work on a report

1. Check out the report branch named in the pull request
   (`git fetch origin && git switch ci/os-failures/windows/2026-11-23`).
2. Read the spec at `fixes/{date}-{os}-failures/spec.md`, and the report
   comment for the current status. Each finding cites the run, attempt,
   commit, and bucket key of its evidence.
3. Write your own notes under **Human implementation notes** at the end of
   the spec, after the `generated-end` marker.
4. Push fixes to the branch. Your first push takes the report over; the
   comment keeps updating as later `main` runs land.

A pull request touching only the report spec schedules no CI tests: a
change under `fixes/` is documentation. Your code fixes follow the ordinary
CI scope and evidence-reuse rules.

## Apply a regenerated spec

The spec on the branch is written once, when the report opens; afterwards
the live status is in the comment. To bring the spec up to date:

1. Get a regenerated spec, either from the latest reporter run
   (`gh run download <run id> -n os-failure-report-<attempt>`, file
   `<environment>/spec.md`; the comment links that artifact and its 30-day
   expiry) or locally with the preview command the comment prints.
2. In the branch's spec, replace everything from the line
   `<!-- os-failure-report:v1:generated-begin:{environment} -->` through
   `<!-- os-failure-report:v1:generated-end:{environment} -->` with the same
   block from the regenerated file. Keep the frontmatter and everything
   after the end marker, including **Human implementation notes**.
3. Commit and push it as your own change.

## Recover a stopped delivery

`publish` prints one outcome per environment, and one environment's failure
never stops the other:

| Outcome | Meaning |
| --- | --- |
| `delivered` | the report was opened or refreshed |
| `unchanged` | nothing changed since the last completed delivery; nothing was written |
| `summary-only` | nothing to publish (no open report and no actionable finding, or the environment is suppressed); the run summary shows the findings. An open report is still refreshed when coverage is incomplete |
| `stopped` | a step failed; the step and reason are printed, and the pending step is kept |

The reporter records each step on `ci/report-state` before and after it
writes, so a stopped delivery resumes where it left off on the next run, and
a lost response is looked up before anything is written again. A retry never
opens a second report. After fixing the cause, [reconcile](#reconcile-main).

| What the run says | Likely cause | What to do |
| --- | --- | --- |
| stopped at `create the state branch`, `update the state document`, `create the report branch`, or `commit the generated spec` | the App lacks Contents write, a ruleset refuses the App, or its commit signature did not verify | fix the App installation or the ruleset bypass, then reconcile |
| stopped at `open the draft pull request` | the App lacks Pull requests write | fix the App installation, then reconcile |
| stopped at `post the report comment` or `update the report comment` | the workflow's `pull-requests: write` was refused | check the workflow permissions on `main`, then reconcile |
| "inputs or the state branch kept moving for 2 rounds" | `main`, the bucket, or the state branch changed during publication | nothing; the next ingestion or a reconcile publishes |
| two marked comments by the workflow identity | two publishers ran at once (see [known limits](#known-limits)) | delete the extra comment, then reconcile |
| a commit on `ci/report-state` "is not an App-signed update" | something other than the App wrote to the state branch | revert that commit (or restore the branch to its last App commit), then reconcile |
| the ingestion "is not attributed to a push or recheck of main" | the waking ingestion read a pull request, fork, full-mode, or unknown run, or has no source receipt | nothing for an unrelated run; otherwise [replay the ingestion](#replay-one-ingestion) |
| publication is disabled; read-only evaluation | `OS_FAILURE_REPORTS_ENABLED` is not `true` | set it when you intend to publish |
| the evidence authority is `notes` or `paused` | the bucket is not the evidence record | nothing is read or written until the authority is `r2` |

If the state document is lost, the reporter rebuilds what the App's pull
requests into `main` prove, even when their report branches were deleted: a
merged report permits a new one, and a closed report stays suppressed until a
resume names it. When that is ambiguous it stops and reports why rather than
opening a second report.

| What the run says | Likely cause | What to do |
| --- | --- | --- |
| "the `<environment>.json` state document is missing, and comment … on the open report #N shows finding history that only the lost document holds" | `ci/report-state` was deleted or reset while a report was open | restore the branch at its last commit to keep the history, or close #N and [resume](#resume-after-closing-a-report) to start a new report; see [when the state document is lost](../../evidence-client/docs/failure-reports.md#when-the-state-document-is-lost) |
| "the … state document is missing and … no new episode is opened" | a report branch has no pull request, or a pull request on a report branch is not the App's | resolve the named branch or pull request, then reconcile |

## Stop publishing

Set the repository variable `OS_FAILURE_REPORTS_ENABLED` to anything other
than `true` (or delete it). Every run is then a read-only evaluation that
ends green with a notice; previews still work, and resumes are refused.

## Retention and cost

| What | Where | Kept |
| --- | --- | --- |
| run records and their admitted-commit index | `rb/runs/` in the bucket | forever; retention never deletes them |
| cell evidence and test reports | `main/` and `rb/blobs/` in the bucket | per the bucket's retention policy; a finding whose evidence expired becomes `unverified` and keeps its history |
| report files, `proposal.json`, and summary | the reporter run's `os-failure-report-<attempt>` artifact | 30 days; regenerate later with a preview |
| delivery state | `ci/report-state` in Git | forever; a few KiB per environment |
| report branches and pull requests | GitHub | until a person deletes them |

The reporter writes nothing to the bucket: it holds only the read-only
credential, and reads through a store that refuses any write. Its cost is
reads. Each evaluation lists the admitted-commit index of every commit
between `main` and each environment's coverage boundary (at most 512
commits), lists them again to confirm nothing moved, and reads the records,
plans, and test reports it needs. `check-publication`, and `publish` before
each write, re-check every listing and object version. Listings are R2
Class A operations and reads Class B; both are counted against Cloudflare's
free allowances. The `Evidence bucket:` line at the end of each run summary
gives that run's exact counts, and `evidence-client operator usage` reports
the account's monthly totals ([operations](../../evidence-client/docs/operations.md#check-usage)).

## Supported versions

- **Post-merge records:** version 2 and version 1. A version-1 record has
  no classified build outcomes, so it can prove an interrupted build at
  most, never a compile failure.
- **Reporter documents:** `ci_failure_report_state` and
  `ci_failure_report_proposal`, version 1. A state document of another
  version, or one not written by the App, is not trusted, and that run
  publishes nothing.
- **The pinned client:** the workflow runs the client named by
  `.github/ci/evidence-client-pin.json`. It evaluates only when the pinned
  client's `evidence-client compatibility` lists
  `ci_failure_report_proposal` version 1, and publishes only when it lists
  `ci_failure_report_state` version 1. Under an older pin the run ends
  green with a notice that nothing was evaluated or published.

The version rules are in [schema versions](schema-versions.md#failure-report-documents).

## Roll out the reporter

These steps happen once, in order, after the feature's implementation is
reviewed and merged. Each depends on the one before; a missing prerequisite
shows up as the named diagnostic in the reporter's run summary, and nothing
is written.

1. **Verify the producers and the authority.** Post-merge runs of `ci.yml`
   upload `ci-admission-<attempt>` and `ci-post-merge-record-<attempt>`,
   `evidence-ingest.yml` stores run records (its run-record receipt is
   `complete`), and `python3 scripts/ci/evidence_client.py authority`
   prints `r2`. *Diagnostic otherwise:* "the evidence authority is
   `notes`/`paused`; no report was read or written", or run events naming
   attempts without run records.
2. **Install the report App and protect the state branch.** Create a
   GitHub App with Contents and Pull requests write only, install it on this
   repository, and set the repository variable
   `OS_FAILURE_REPORTS_APP_ID`, the secret
   `OS_FAILURE_REPORTS_APP_PRIVATE_KEY`, and the variable
   `OS_FAILURE_REPORTS_BOT_LOGIN` (the App's bot login, for example
   `os-failure-reports[bot]`). Add a ruleset on `ci/report-state` that
   blocks deletion and force-pushes, requires signed commits, restricts
   updates, and lets only the App bypass. The App creates the branch itself
   on its first publication. *Diagnostic otherwise:* a missing variable is
   named (exit 2), or a delivery stops at `create the state branch`.
3. **Ship the client and workflow on `main`.** Publish an evidence-client
   release that advertises both reporter documents, pin it
   ([pin a newly published release](../../evidence-client/docs/installation.md#pin-a-newly-published-release)),
   and merge `os-failure-reports.yml`. GitHub runs `workflow_run` and
   `workflow_dispatch` workflows only from the default branch. *Diagnostic
   otherwise:* "the pinned evidence-client does not advertise
   ci_failure_report_proposal".
4. **Preview one pinned head against live R2.** Run
   `gh workflow run os-failure-reports.yml --ref main -f mode=preview -f head=<sha>`
   for a recent `main` commit with post-merge evidence. In the run summary,
   confirm that the run events and plans name real run records, that each
   environment's verdict and findings are readable, and that the
   `Evidence bucket:` line reports reads and no write. The preview writes no
   branch, pull request, or comment.
5. **Enable publication.** Set the repository variable
   `OS_FAILURE_REPORTS_ENABLED` to `true`, then
   [reconcile](#reconcile-main) once to publish the current state.

## Known limits

- **One publisher at a time.** GitHub offers no compare-and-swap for
  comments, so two publishers running at once could each post a marked
  comment. The workflow's single concurrency group (`os-failure-reports`,
  never cancelled) serializes every run, both environments, and every
  resume. If two marked comments ever appear, delivery for that environment
  stops until one is deleted.
- **The workflow is the only writer.** A local preview is always read-only;
  publication needs the App token, which only the workflow's publish job
  receives, after the read-only checks pass.
- **No report for pull requests.** Pull-request, fork, scheduled, and
  full-mode CI runs are evaluated and summarized but never published.
