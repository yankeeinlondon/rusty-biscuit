# Evidence ingestion and post-merge CI

Use **Continuous integration → Run workflow** on `main` to recover a lost
run. The default `recheck` mode recovers retained evidence and executes what
remains unproved on Linux, Windows, and WSL2. macOS is not planned after a
merge: a developer's Mac proves it for the pull request. Choose `full` to execute
the full gated workspace at the selected revision.

## Follow a merge through CI

A push to `main` and a main re-check are **scoped requests**: each tests
`main` as it is when the run starts, and owes whatever coverage each
environment still lacks at that commit. This is what one attempt of a
scoped request does, from the queue to each environment's anchor (`N` is
the attempt number):

```mermaid
flowchart TD
    Push[Push to main] --> Queue
    Recheck[Re-check dispatch on main] --> Queue
    Queue["ci-post-merge queue"] --> Admit["Admit CI request:<br/>pin main's tip in ci-admission-N"]
    Admit --> Snapshot
    subgraph Snapshot["Evidence snapshot"]
        Recover["Recover recent runs' artifacts"] --> Inbox["Ingest landed inbox submissions"]
        Inbox --> Promote["Promote merged pull requests' evidence"]
        Promote --> Anchors["Read each environment's anchor"]
        Anchors --> Verify["Verifier: reusable passes,<br/>known failures, inherited-cell probe"]
    end
    Snapshot --> Plan["One resolved plan:<br/>ci-resolved-plan-N"]
    Plan --> Fan["Fan-out: builds and area cells"]
    Fan --> Gate["ci-gate: the merge decision only"]
    Fan --> Slices["Area slices: ci-results-AREA-N<br/>with coverage-proof.json"]
    Slices --> Record["post-merge-record, advisory:<br/>ci-post-merge-record-N"]
    Slices --> Ingest["evidence-ingest: ingest the attempt"]
    Ingest --> Certify["certify: validate the attempt,<br/>then judge each environment alone"]
    Certify --> Linux[("ubuntu-latest anchor")]
    Certify --> Mac[("macos-latest anchor")]
    Certify --> Win[("windows-latest anchor")]
    Certify --> Wsl[("wsl2-ubuntu anchor")]
    Certify -- "scoped_request=true" --> Release["release-publication.yml"]
```

- **Queue and admission.** Both requests join the `ci-post-merge`
  concurrency group. An active run finishes. GitHub may replace a waiting
  run, so the first job, **Admit CI request**, reads the latest main commit
  when the run starts and uploads it as `admission.json` in
  `ci-admission-<attempt>` before any evidence is read. Every later step
  tests that **admitted head**, which can be newer than the commit that
  triggered the run. A retry reuses attempt 1's admission and runs only
  while that head is still main's tip. An explicit full dispatch has its
  own group, writes no admission, and certifies nothing.
- **Evidence snapshot.** On the R2 path, the `promote` job first recovers
  the newest completed runs' artifacts that ingestion has not recorded,
  through the same validator `evidence-ingest.yml` uses, so the proof of a
  replaced or interrupted request is reused rather than run again. It then
  ingests landed inbox submissions and promotes merged pull requests'
  evidence into `main/` at the admitted head. The planner reads each
  environment's durable coverage anchor and selects the changes since that
  anchor. A missing or unusable anchor selects the full gated scope for
  that environment. The verifier then says which selected cells already
  have a qualifying pass, and whether newer evidence reopens a cell the
  anchor would otherwise lend.
- **Plan.** One resolved plan per attempt, uploaded as
  `ci-resolved-plan-<attempt>`, is what every later job reads. When a
  verified failure has no passing retry, the plan (version 10 or 11) keeps
  its failure in the area's audit with state `known-failure` and omits the
  corresponding producer. An unordered conflict or unavailable proof
  remains scheduled.
- **Fan-out and slices.** Builds and area cells run as the plan says. Each
  area's audit uploads its **slice**, `ci-results-<area>-<attempt>`: the
  result document, a `coverage-proof.json` saying which of the area's cells
  it proved, and a `binding.json` naming the run, attempt, admitted head,
  and exact plan bytes it belongs to. The slice is written before the
  area's verdict, so a failing area still says which cells passed.
- **Record, ingestion, and certification.** The advisory run record
  ([read the run record](#read-the-run-record)) writes what the attempt
  observed. When the run completes, `evidence-ingest.yml` ingests its
  evidence and then [certifies each environment](#certify-each-environment)
  on its own, so one environment's anchor can move while another's stays.
- **Shared selection.** A push run whose activation writes also uploads its
  pristine selection, the plan before any evidence was applied, as
  `ci-pristine-selection-<attempt>`. `hosted ingest` verifies it against the
  run and publishes it as a shared selection, and the ingestion summary
  lists it under **Shared selections**. A re-check uploads none, and a pull
  request's upload is refused
  ([who publishes selections](../../ci-planner/docs/operations.md#which-callers-look-up-and-publish)).

Under `notes` or `paused` nothing is certified: every environment is
planned in full (`policy-uncertified`) and no anchor moves. The notes path
still verifies Git-note evidence per cell and reuses it. Historical
scheduled runs remain readable: ingestion and recovery still accept an
archived `schedule` run, and an ingestion dispatch records its audit-only
context with `evidence-client anchors historical`. That context explains
what the run scheduled under its committed policy and grants no covered
cells.

## Recover retained inputs

The repository's committed evidence authority selects `notes`, `paused`,
or `r2`. A protected workflow reads it at canonical main using the pinned
client when installed and trusted committed source before the pin. An
unavailable authority pauses reuse and publishing.

`evidence-ingest.yml` runs when **Continuous integration** completes,
including failed runs from this repository. A fork's artifacts stay with
its run. The protected job fetches candidate commits as Git objects and
executes the default branch's code. It verifies the run, attempt, repository,
scope, head, tree, plan, and artifact digests before writing. Expired
artifacts leave missing proof. The ingestion report and durable attempt
audit retain partial outcomes, including a build that failed before it
could upload a report.

A run whose activation decision withheld evidence writes is refused whole.
Its scope job uploads a `ci-evidence-writes-refused` artifact whenever its
`evidence_writes` output is not `true`, which covers a `refused` decision and
an activation step that failed. The run's producers still upload status and
completion records for their areas' coverage audits, and ingestion would
otherwise read those as lint and check results, so `hosted ingest` refuses
any run that lists the marker (exit 1, the same as a fork's run), and a
re-check's recovery skips it the same way:

```text
run 4211: its activation decision withheld evidence writes (ci-evidence-writes-refused), so none of its artifacts is evidence
```

The `promote` job applies its own decision the same way: recovery, inbox
ingestion, and promotion run only when it permits writes.

Inbox ingestion stores each verified submission by where its tested commit
is, whoever produced it. A commit `main` already reaches is stored under
`main/`, even when the submission names a feature branch, so a host attempt
on a commit that has since landed needs no merged pull request. An unmerged
head is stored under its source branch's scope and reaches `main` later
through promotion, which checks the merge and the inputs, including after
a squash or rebase merge. A submission that has landed nowhere stays in the
inbox. The full rules are in
[which scope a submission lands in](../../evidence-client/docs/inbox.md#which-scope-a-submission-lands-in).

Use **Evidence ingestion → Run workflow** on `main` with `expected-main`
set to the full current main commit to recover inputs without scheduling
test cells. This drains the inbox and retries recent hosted artifacts.
Also set `source_run_id` and `source_attempt` to import exactly one
attempt, run records included
([replay one attempt](#keep-a-durable-run-record)).
Moved or unproved inbox refs remain available for retry. The separate
acknowledgment job rereads each immutable receipt and deletes only the
verified ref at its exact commit. It uses the protected deletion credential
for that operation. The report includes older pending submissions and their
byte totals. See [public inbox operation](../../evidence-client/docs/inbox.md).

## Certify each environment

Certification decides whether an environment's **coverage anchor** (its
last certified commit, described in
[coverage anchors](../../evidence-client/docs/anchors.md)) may move to the
admitted head. It reads what one exact attempt observed and the durable
evidence in the bucket, never the run's green or red conclusion. The
`certify` job of `evidence-ingest.yml` runs it under `r2`, for a completed
`ci.yml` run on `main` whose event is `push` or `workflow_dispatch`, even
after a failed or partial ingestion, so an environment whose proof is
already durable can still advance:

```sh
evidence-client anchors certify --run-id 900 --attempt 2 --repo . --out certifications
```

### Is the attempt a scoped request?

First the client validates the attempt as a whole. It must be completed and
not cancelled, a same-repository `ci.yml` run on `main`, and carry an
admission bound to this exact attempt with mode `push` or `recheck`. The
mode comes from the admission, because a `workflow_run` payload carries no
dispatch inputs. Its plan must test the admitted head, which must lie on
main's history with the plan's tree. If any of these fails, nothing is
evaluated or written, the command exits 1, and the job shows a notice and
stays green. `ci-gate`'s result is never read: a passing gate proves no
coverage, and a failing one does not stop an environment that has its
proof.

### What each environment needs

Every environment the `push` event schedules is then judged on its own.
Its plan row (`coverage_anchors`, exactly one per environment) lists the
whole-cell requirements current policy sets (`required_cells`). Each one
needs exactly one of these:

| Classification | What proves it |
|---|---|
| inherited | The row lends it from the anchor, the environment's current anchor is still the one the plan was built on (both recorded digests, run, and head match), that certification covers it under the same contract, and the row's `inherited_probe` finds no durable failure or conflict that supersedes it |
| executed | The area slice's `coverage-proof.json` says `proven`, the slice has no global findings, the producer's status is a bound success, and every build the cell consumed is a bound success with the digest the producer used. A cell evidence may stand in for also needs a durable qualified pass |
| reused | A durable qualified pass on `main` at the admitted head |
| accepted gap | The area slice says `accepted-gap`: a governed, unexpired gap under current policy. It lets the environment advance and covers no cell |

Anything else blocks the environment for this attempt, for example:

- a `known-failure` cell, or a cell whose producer or build failed;
- a narrowed cell (one carrying a `test_filter`), whose `proven-narrowed`
  result never satisfies a whole-cell requirement;
- a missing slice, which blocks every cell it would prove;
- a failed shared Linux archive, which blocks only the cells that consume
  it (WSL2's tests, for example), not the Linux cells beside them;
- evidence still waiting in the inbox: certification reads the bucket
  only, so the anchor stays until ingestion stores that evidence and a
  later request certifies it.

An anchor that has moved since the plan was written, a plan row with no
`inherited_probe`, or a source with no recorded digests blocks the
inherited cells, and so the environment. The next scoped request plans
from the newer anchor.

**Zero work is not missing work.** A plan that executes nothing because
every requirement is inherited or reused certifies like any other, and an
environment that requires no cell certifies at once. What blocks is a
requirement with no classification, never an empty execution list.

### Read the outcome

The command writes `certifications/outcome.json` and one certification
directory per environment it could build one for, and appends
`scoped_request=true|false` to `GITHUB_OUTPUT`. The job keeps the
directory as the `coverage-audit-<attempt>` artifact of the ingestion run:

```json
{"kind":"anchor_certification_outcome","schema_version":1,"run_id":900,"attempt":2,
 "admitted_head":"004f…","scoped_request":true,"reasons":[],
 "environments":[
  {"environment":"windows-latest","outcome":"created","reasons":[],
   "covered_cells":[{"package":"alpha","gate":"L1"}],"blocked_cells":[],"certification":"ci-coverage-v1-windows-latest-004f…"},
  {"environment":"wsl2-ubuntu","outcome":"blocked",
   "reasons":["beta/L1: ci-results-beta: no listed artifact is bound to this attempt: ci-results-beta-2 is not listed"],
   "covered_cells":[],"blocked_cells":[{"package":"beta","gate":"L1"}],"certification":"ci-coverage-v1-wsl2-ubuntu-004f…"}]}
```

| Outcome | Meaning | Anchor |
|---|---|---|
| `created` | Every requirement was met and the environment had no anchor | written at the admitted head |
| `advanced` | Every requirement was met and the old anchor is an ancestor (or did not load) | moved to the admitted head |
| `unchanged` | The anchor already certifies the admitted head, for example on a second run of the same attempt | untouched |
| `refused` | The certification was complete, but the advance refused it: the anchor is at a newer or diverged commit, Git cannot order the two, or a covered cell's evidence no longer qualifies | untouched |
| `blocked` | A requirement is unmet; `reasons` and `blocked_cells` name each one | untouched |
| `error` | Evaluation or the anchor write failed | may be untouched; the next scoped request tries again |

On `created`, `advanced`, or `unchanged`, `reasons` is normally empty. A
line there names a certification-history copy the advance could not store
(different bytes already at its key, or the store did not answer). The
outcome and the anchor are unaffected, but a later plan that inherits from
that certification may not be able to verify it.

The exit status is 0 when every environment was evaluated, refusals and
blocks included, so an ordinary failing push does not turn ingestion red.
It is 1 for an attempt that is not a validated scoped request, 7 when
GitHub, Git, or storage could not answer or an environment's anchor write
failed, and 2 for a usage error. The full command reference is
[`anchors certify`](../../evidence-client/docs/cli.md#anchors-and-reuse).

### Why one environment cannot hold back another

- **Independent writes.** Each environment's anchor is its own object,
  replaced only by a conditional write (`If-Match` on the version read, or
  create-only when there is none). A write that loses a race re-reads and
  decides again by ancestry. Every environment is attempted even after
  another is blocked, refused, or fails to write, and every outcome is
  reported.
- **Immutable inputs.** Plans are stored by content digest, and an anchor
  names the exact certification and plan bytes it was decided against, so
  a later request can tell whether the anchor it planned from has moved.

### Which attempt produced each artifact

A re-run attempt sees every artifact the run ever uploaded. To tell a
retained job's output from a stale one:

- **Attempt-bound names.** The admission, plan, scope, area slices, and run
  record carry the attempt in their physical name
  (`ci-resolved-plan-<attempt>`, `ci-results-<area>-<attempt>`, and so on).
  Their member files keep their logical names.
- **Bindings.** Each slice, producer status (`status-*`), and build status
  (`build-status-*`) carries a `binding.json` naming its run, source
  attempt, admitted head, plan digest, producer job, and each member's
  SHA-256.
- **Exact-attempt job facts.** An earlier attempt's artifact counts only
  when GitHub's job listing for the attempt being certified shows its
  producer job was retained from that attempt. A job that ran again never
  falls back to its older upload.
- **Producer outputs keep one name.** Observations, JUnit reports,
  completion records, statuses, and command proofs are uploaded under the
  same name by every attempt that runs their producer. Ingestion reads, for
  the attempt it imports, the upload its content binds to that attempt: the
  envelope's producer attempt, the digests the observation recorded, the
  status binding, or the attempt a record or proof names. Each attempt's
  evidence is ingested for that attempt, so an earlier failure and a later
  passing rerun are both kept (see
  [`hosted.md`](../../evidence-client/docs/hosted.md#an-artifact-name-a-rerun-uploads-again)).
  Producer statuses carry their `binding.json` on every event, so a pull
  request's rerun of failed jobs is read the same way.
- **A later attempt outranks an earlier one.** Qualification orders two
  results of one cell from the same workflow run and commit by their
  verified attempt numbers: attempt 2's pass supersedes attempt 1's
  failure, and attempt 2's failure supersedes attempt 1's pass. The earlier
  result stays stored. Results of different runs stay unordered (see
  [the resolver](../../evidence-client/docs/qualification.md#the-resolver)).
- **Ambiguity is unavailable.** Two candidate artifacts that both validate,
  or one that cannot be bound, leave the cell's evidence unavailable for
  this attempt.

### Older documents

- **Certification stays at version 1.** The plan's newer anchor fields
  (`inherited_probe` and the source digests) are left out of the
  certification's `anchors_used`, so stored anchors and frozen fixtures
  keep their bytes. The certification's `plan_identity` still binds the
  whole plan.
- **Older plans.** A plan written before those fields existed still loads,
  but its inherited cells cannot be verified, so its environments block
  until a newer plan supplies them.
- **Archived schedule runs** are still ingested and recovered. They no
  longer certify.
- **The fixture form.** `anchors certify --plan FILE --gate-result RESULT`
  certifies a plan file against the current run's environment for the
  frozen parity tests. No workflow calls it.

## Read the run record

The run record says what one attempt observed. It is not a certification:
it predicts no durable write, and an environment it reports `proven` may
still be blocked by certification (a reusable cell's pass may not be
durable yet, for example). Use it to see what failed and where.

The `ci.yml` job **Record post-merge observations (advisory)** runs for
every admitted scoped attempt after everything else, even when earlier jobs
failed. It holds read scopes only, is outside `ci-gate`, and uploads
`post-merge-record.json` (kind `ci_post_merge_record`, version 1) as
`ci-post-merge-record-<attempt>`. It reads the slices and build statuses
from `record-inputs/artifacts/<artifact-name>/`, which the shared pattern
download fills for one artifact as for many
([download artifacts by pattern](../topics/ci-cd.md#download-artifacts-by-pattern)).
A missing slice or build status still
produces a record that says which cells it leaves `unavailable`, and a
missing plan produces one with a `plan_unavailable_reason`. An attempt with
no admission writes none.

Each cell has a disposition and, when it has one, a provenance:

| Disposition | Meaning |
|---|---|
| `proven` | Passed in this attempt (a narrowed cell's narrowed pass included), reused from qualifying evidence, or inherited from the anchor |
| `failed` | Failed in this attempt, or a `known-failure` from earlier evidence |
| `conflict` | Passing and failing evidence that nothing orders |
| `unproved` | Its slice does not prove it: nothing reported for it, only excused skips or an empty selection, or a blocking finding |
| `unavailable` | Its slice or build status was missing or invalid |
| `accepted-gap` | A governed gap; nothing ran |

Provenance is `executed`, `reused`, or `inherited`. A failed or unproved
cell that executed also has a failure class:

| Failure class | When |
|---|---|
| `test-failure` | A test or lint failed; `failed_tests` lists real test identities only |
| `build-failure` | A build in the cell's own environment failed, or the cell's check or archive step did |
| `shared-producer-failure` | A build on another environment failed, such as the Linux archive WSL2 consumes |
| `not-executed` | The job never started, was skipped, or was cancelled |
| `incomplete-publication` | The job ran but its result never reached the slice |

The record also lists each build's producer, stage, and result, and, on a
push, the seconds from the request to the first native Windows or WSL2 job
start (the Linux job that builds WSL2's archive does not count). Example
records are in
[`scripts/ci/fixtures/run-records/replay/`](../../scripts/ci/fixtures/run-records/replay/README.md).

**Who owns what.** CI owns the immutable, attempt-bound artifacts
`ci-admission-<attempt>` and `ci-post-merge-record-<attempt>`, kept for 90
days, and records only facts it observed. Protected ingestion keeps the
durable copy: it stores the validated documents, with the plan the record
cites, under `rb/runs/{run_id}/{attempt}/`
([keep a durable run record](#keep-a-durable-run-record)).

## Keep a durable run record

GitHub deletes a run's artifacts after 90 days, and a compile failure or a
cancelled job may leave no cell evidence at all. So that such an attempt
can still be reported later, `evidence-ingest.yml` copies each scoped
`main` attempt's admission, run record, and plan into the evidence bucket,
and publishes a small **source receipt** saying which CI attempt it read
and how its own jobs ended.

```mermaid
flowchart LR
    CI["ci.yml attempt N<br/>(push or re-check on main)"] -->|completed| Ingest
    subgraph Ingestion["evidence-ingest.yml"]
        Ingest["ingest (evidence-operator):<br/>hosted ingest --source-receipt-out"] --> Certify["certify"]
        Ingest -->|"ci-run-record-receipt-K<br/>(kept even on failure)"| Receipt
        Certify --> Receipt["receipt (read scopes only):<br/>hosted source-receipt"]
    end
    Ingest -->|"rb/runs/RUN/N/ and<br/>rb/runs/by-head/HEAD/"| Bucket[("evidence bucket")]
    Receipt -->|"ci-ingestion-source-K<br/>source.json"| Reporter["OS failure reporter"]
```

(`K` is the ingestion run's own attempt.)

**What `ingest` stores.** For a `push` or `workflow_dispatch` run of
`ci.yml` on `main`, the ingestion step adds `--source-receipt-out` to the
exact-attempt `hosted ingest` call. After the usual evidence import, the
client verifies the attempt's admission, reads its
`ci-post-merge-record-<k>` through the same exact-attempt rule as every
other artifact, and writes, create-only and in this order: a start marker
under the admitted commit, the admission, the record, the cited plan (even
for a failed run), a manifest, and last a reference. An attempt that
admitted nothing writes nothing. The layout and its checks are in
[storage](../../evidence-client/docs/storage.md#run-records). Pull-request
runs and `--recent` recovery never store run records.

The flag is passed only when the pinned client's `evidence-client
compatibility` lists `ci_run_record_receipt`. Under an older pin the
step ingests the run as before and prints a `run records not stored`
notice.

**The run-record receipt.** The client writes
`run-record-receipt/receipt.json` (`ci_run_record_receipt`) whatever
happened, and the job keeps it as the artifact
`ci-run-record-receipt-<ingestion attempt>` even when ingestion failed.
Its state is `complete`, `incomplete` (each missing member says why),
`not-admitted`, or `refused`. A bucket write that fails fails the job.

**The source receipt.** The `receipt` job runs after `authority`,
`ingest`, and `certify`, whatever they concluded, for the same
same-repository `main` runs (and for a manual replay, below). It holds
`actions: read` and `contents: read` only, no secret, and no
`evidence-operator` environment. It downloads this run's run-record
receipt if there is one and runs `evidence-client hosted source-receipt`,
which reads GitHub's facts of the exact source attempt and its admission
and publishes `source.json` as `ci-ingestion-source-<ingestion attempt>`:
the ingestion and source run identities, the actual event, the scoped mode
proved by the admission (or `unknown`), the admitted head, the `ingest`
and `certify` results, and the receipt's digest and state. Every event
value reaches the step through `env:` and is validated before it becomes
an argument. See
[hosted.md](../../evidence-client/docs/hosted.md#the-ingestion-source-receipt-hosted-source-receipt).

**Replay one attempt.** To repair a missing or incomplete run record
without running CI again, dispatch **Evidence ingestion** on `main` with
`expected-main` (the full current main commit), `source_run_id`, and
`source_attempt`. Ingestion imports exactly that attempt with
`--source-receipt-out` instead of the recent-runs recovery; the stored
members are left as they are, missing ones are filled, and the reference is
written once the set is complete. The `receipt` job publishes a source
receipt for the replay as well.

**What reads them.** The OS failure reporter (`os-failure-reports.yml`)
starts on every completed ingestion, reads the source receipt to decide
whether the run may publish, and reads the run records to report compile
and infrastructure failures that left no cell evidence. It holds only the
read-only bucket credential. See
[Windows and WSL2 failure reports](os-failure-reports.md).

## The one release job

`evidence-ingest.yml` calls `release-publication.yml` after certification.
A CI run reaches it only when certification validated the attempt as a
scoped request (`scoped_request=true`), whatever coverage that attempt
earned. Ingestion's own manual recovery, a dispatch of **Evidence
ingestion** whose ingestion succeeded, also reaches it. An unadmitted,
invalid, cancelled, or full-dispatch attempt never does.

Release is independent of the anchors. It does not wait for an environment
to advance, and an advanced anchor does not authorize a release: the
release job reads the evidence itself and applies its own all-environment
authorization. At an ordinary tip it maintains the draft Release PR; at an
accepted Release PR it verifies the merge and publishes; and it resumes an
already authorized publication whatever the tip
([how publication is authorized](../releases.md#how-publication-is-authorized)).

A manual dispatch, of either workflow, passes its `expected-main` commit to
the release job, which refuses to run unless that is still `main`'s tip. A
call from a CI run passes none, and the job releases from the tip it checks
out.

## Recover publication or retention

For publication recovery, dispatch **Release publication** on `main` with
the full `expected-main` commit. See [releasing a version](../releases.md).

A shared selection that was not published costs the next pull request one
calculation and nothing else, so it never needs urgent recovery. A
selection-only inbox submission that failed to publish stays in the inbox
and is retried by the next drain. A push run's selection is published again
when that run's ingestion is replayed (**Evidence ingestion** with
`source_run_id` and `source_attempt`) while its artifact has not expired. A
`conflicted` outcome is not a failure to retry; see
[conflicts](../../ci-planner/docs/operations.md#conflicts-find-and-repair).

Dispatch **Evidence maintenance** with the same main binding to certify
every closed pull request and run one retention sweep. Each dispatch lists
all closed pull requests, however long ago they closed, so one that an
earlier dispatch missed or refused is certified on the next. The sweep
records its durable receipt. Use **Evidence monitoring** to inspect account
usage. These workflows receive their respective credentials through the protected
`evidence-operator` environment. See
[retention](../../evidence-client/docs/retention.md) and
[operations](../../evidence-client/docs/operations.md).

### How acknowledgment follows ingestion

```mermaid
flowchart LR
    Ref[Host publishes a create-only ref] --> Check[Verify plan, commit and proof]
    Check --> Write[Write evidence and immutable receipt]
    Check --> Refuse[Refuse and retain ref]
    Write --> Reread[Acknowledgment job checks receipt and exact ref tip]
    Reread --> Delete[Delete matching ref with its lease]
    Reread --> Retain[Keep a moved or unavailable ref]
```

For a dry run on a development host, start with `just ci-local --plan`.
Eligible inbox submissions can qualify before protected ingestion writes
them into R2. If proof expired or is unreachable, the cell is scheduled.
Under `r2` the preview also follows the
[activation decision](evidence.md#evidence-authority-and-expiry), as the
pre-push hook does: a `refused` or unreadable decision previews no reuse.
For the production transition and rollback, use the
[cutover guide](../../evidence-client/docs/cutover.md).
