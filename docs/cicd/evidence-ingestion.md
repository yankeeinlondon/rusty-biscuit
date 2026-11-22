# Evidence ingestion and post-merge CI

Use **Continuous integration → Run workflow** on `main` to recover a lost
run. The default `recheck` mode recovers retained evidence and executes what
remains unproved on Linux, macOS, Windows, and WSL2. Choose `full` to execute
the full gated workspace at the selected revision.

## Follow a merge through CI

```mermaid
flowchart LR
    Host[Host submits to Git inbox] --> PR[PR plans eligible cells]
    PR --> Ingest[Protected ingestion]
    Ingest --> Promote[Promote durable evidence at admitted main]
    Merge[Merge or main recheck] --> Promote
    Promote --> Scope[Plan from per-environment anchors]
    Scope --> Work[Execute missing proof]
    Work --> Finish[Ingest the completed run]
    Finish --> Certify[Certify each environment]
    Finish --> Release[Check release readiness]
```

A push to `main` or a main re-check joins the `ci-post-merge` concurrency
group. An active run finishes. GitHub may replace a waiting run, so CI
reads the latest main commit when the run starts. Promotion and the final
plan use that admitted commit. An explicit full dispatch has its own group.

On the R2 path, preplanning reads the inbox before promotion. A re-check
also recovers evidence from recent completed CI runs through the hosted
validator. The planner reads each environment's durable coverage anchor
and selects the changes since that anchor. A missing or unusable anchor
selects the full gated scope for that environment. When a verified failure
has no passing retry, the plan (version 8 or 9) keeps its failure in the
area's audit with state `known-failure` and omits the corresponding producer. An
unordered conflict or unavailable proof remains scheduled.

The notes path keeps the exact push-run requirement for bootstrap. A notes
re-check can recover hosted artifacts from previous main runs and publish
a coverage certification of its own. Historical scheduled runs remain
readable. A pre-certification audit can explain what was scheduled under
that run's committed policy. It grants no covered cells.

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
Moved or unproved inbox refs remain available for retry. The separate
acknowledgment job rereads each immutable receipt and deletes only the
verified ref at its exact commit. It uses the protected deletion credential
for that operation. The report includes older pending submissions and their
byte totals. See [public inbox operation](../../evidence-client/docs/inbox.md).

Certification reads the exact completed hosted attempt and validates its
plan at the admitted commit. Each environment needs its own completed work
and qualifying durable evidence. A failed cell elsewhere can leave this
environment's coverage intact. A cancelled run or missing gate certifies
nothing.

## Recover publication or retention

The release workflow runs after protected ingestion even if certification
fails. It checks readiness, verifies an accepted Release PR, or resumes
an already authorized publication as needed. For publication recovery,
dispatch **Release publication** on `main` with the full `expected-main`
commit. See [releasing a version](../releases.md).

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
