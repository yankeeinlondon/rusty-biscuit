---
kind: fix
created: 2026-12-30
status: human-in-the-loop
area: ci-planner
owner: Ken Snyder <ken@ken.net>
needs-rulings: true
required-rulings:
    - Decide when an administrator may publish an unpushed commit through the public inbox.
reviewed: true
reviewed-by: "codex/gpt-6.3-astra"
reviewed-on: "2026-12-30"
review-iterations: 0
implemented: false
related:
    - 2026-12-26-test-once
    - 2026-11-13-r2-evidence
    - 2026-12-30-contributor-process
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
    reviewed-by: string -> the agent and model used in the spec review
    reviewed-on: date -> the date the spec was reviewed
    review-iterations: number -> the number of implementation reviews have taken place in the review/fix cycle
    clarified: boolean -> indicates whether the specification was built -- _in part_ -- with the 'clarify.md' prompt
    implemented: boolean -> indicates whether this spec's plan has been implemented
    implemented-by: string -> the agent who implemented the plan
---

# Keyless hosts

**Only GitHub Actions holds Cloudflare R2 credentials.** A developer can push
without a bucket key. Missing test results may cost another test run. They
never block a push or excuse a required test.

## What went wrong

Under `2026-12-26-test-once`, the pushing machine stores a list of tests for
each commit in a private Cloudflare R2 bucket. On 2026-12-30 a machine without
the writer key could not push even a branch that would start no continuous
integration (CI) run. The [push review](../../scripts/ci-push/review.rs)
also depends on the GitHub CLI (`gh`) to find open pull requests.

A fork cannot supply that stored list. [CI startup](../../scripts/ci/start-list.sh)
expects it before testing, and the [evidence-client library](../../evidence-client/lib/src/open_work.rs)
expects it again after merge. Today an operator must repair the omission with
`just store-list`.

## Who chooses the tests

The `ci-planner` package remains the only source of test scope. A **list** is
its selection across all environments, before credit for prior results. A
**run plan** says which entries this attempt must execute. Each entry names
a package, environment and test tier or check. Keep the existing environment
[table](../../.github/ci/environments.json), release checks, execution constraints
and required `ci-gate` check. Only an explicit `mode: full` requests every package.

```mermaid
flowchart TD
    PR[Pull request head and target] --> Select[Plan affected checks without secrets]
    Select --> Credit{Eligible proof and readable history?}
    Credit -->|Yes| Less[Run remaining selected checks]
    Credit -->|No| All[Run all selected checks]
    Less --> Gate[ci-gate]
    All --> Gate
    Main[Merge, direct push or recheck] --> Find[Find outstanding landings]
    Find --> Prepare[Compute missing lists without secrets]
    Prepare --> Store[Protected job validates and stores lists]
    Store --> Ready{All required lists readable?}
    Ready -->|Yes| Open[Update progress and run outstanding checks]
    Ready -->|No| Stop[Stop and report the affected commit]
```

### Pull requests

1. Use the event's head and target commit IDs, fetch enough history to find
   their merge base, and check out the head. Plan the changes from that common
   ancestor to the head, including both sides of renames and deleted paths.
   Use the existing [change processing](../../scripts/ci/diff_scope.py) and
   planner generation rules. Never substitute GitHub's synthetic merge commit,
   a moving branch tip or a host's stored selection. A missing base or failed
   selection fails the check. An explicitly empty selection is valid.
2. Start the pull request portion of that list (normally Linux and macOS),
   preserving `ci:all-os`. For a same-repository request with credit enabled,
   verify results against this plan and apply only qualifying matches. On
   verification or application failure, use the original uncredited plan.
   Derive scheduling and reporting from the same final plan for this attempt.
3. Forks plan and test without secrets, inbox credit, bucket access or imports.
   Keep the ordinary `pull_request` event and read-only permissions. Skip
   credential-dependent setup even if the repository has evidence enabled.
   A fork's green check can satisfy the gate but cannot close work on `main`.

### After a merge or direct push

Keep the serialized [post-merge process](../../docs/cicd/evidence-ingestion.md).
A push and a manual `recheck` both use the head admitted when the run starts.
A newer run can cover several changes whose earlier runs never started.

1. Share the [open work history walk](../../evidence-client/lib/src/open_work.rs)
   with list preparation. Start at the oldest point through which a required
   environment has finished. Enumerate every landing up to the admitted head,
   including direct commits, merges, squash merges and grouped rebases. Preserve
   history bounds and each environment's separate progress. Missing starting
   points require operator setup.
2. For each missing list, plan the actual change on `main` from immediately
   before that landing through its final commit. Include conflict resolutions.
   For a direct push with several commits, cover each commit in order. Use the
   historical tree and compatible planner and suite registry. Keep the pull
   request number and source head separately for checking prior results.
3. Store new lists by landed commit in a distinct, create-only namespace.
   Use it consistently for discovery, progress updates and reads. Backfill
   outstanding landings at cutover. Leave earlier records intact. Accept an
   identical concurrent write after readback. Stop on conflicting bytes,
   invalid data or an unavailable read. Only confirmed absence permits creation.
4. Finish preparation **before both** `open-work advance` and `open-work read`.
   Recover eligible hosted and inbox results before advancing progress.
   Require successful preparation in the [CI workflow](../../.github/workflows/ci.yml)
   even though scheduling currently treats promotion as ordering only. If
   preparation fails, identify the affected commit, start no scoped tests and
   advance no progress past missing work. A recheck resumes from durable state.
5. Keep the existing rules for combining overlapping lists, removed packages
   and qualifying results against landed inputs. Never promote fork results.
   Run all remaining Linux, Windows and WSL2 entries, including unfinished work from
   earlier changes. No macOS work is added after merge.

**Reader's note.** Today a merged pull request's list is found by its original
head. A squash or conflict resolution can produce a different tree, and one
head can target several branches. Separating landed lists prevents an earlier
host publication from deciding what the merged tree owes. The one-time cost
is replanning outstanding changes. Completed history stays closed.

### Separate planning from credentials

Use separate jobs on fresh runners. A step boundary alone leaves files,
environment changes and background processes from earlier steps in place.
Discover missing work with read-only access. Run the planner and Cargo without
bucket credentials, persisted checkout credentials or write permissions.
Keep secret-bearing verification and publication in isolated jobs using
trusted, pinned tools. Never execute code, configuration or caches supplied
by the tested tree in those jobs.

Only the default branch's protected `evidence-operator` environment may write
to R2. Treat plans as data. Check the producing workflow, run, attempt,
admitted head, expected set of landings, bases, heads, trees, schema, size
and artifact integrity before writing. Reject missing, extra or mismatched
lists. Keep the planner responsible for scope. Update the workflow job and
permission contracts alongside the new dependencies.

## Local pushes

In the default `auto` mode, classify every outgoing branch update before
planning. Ignore deletions, tags and inbox transport refs. An internal inbox
push must terminate without starting another upload or test run.

| Destination update | Default behavior |
| --- | --- |
| Canonical `main` | Always review and test, even without `gh`. |
| Head of an open pull request | Review each applicable target and run the required local checks. |
| No matching run | Skip tests, constraints and evidence setup. |
| Pull request lookup unavailable | Warn and skip unknown pull request contexts. Keep every known trigger. |

For mixed pushes, a skipped update cannot exempt another update. Preserve
remote and local branch identities, simultaneous base changes and the use of
each outgoing commit's clean tree. A planning failure, unmet constraint,
interruption or failed required check blocks a strict push. Evidence lookup,
capture or delivery failures warn separately. Never report a test that did
not complete as passing.

Keep [explicit hook modes](../../scripts/ci-push/mode.rs) and area overrides.
`strict` runs local checks even without a known trigger, using the provisional
comparison with remote `main` when needed. `warn` tolerates ordinary test
failures, and `scope-only` (including deprecated `off`) reviews constraints
without running tests. Explicit review still requires a usable comparison.
Local lists serve only the local run. Without authoritative proof, run the
checks again. The hook never reads or writes R2.

## Delivering local results

A **bundle** is a saved run's results. The **inbox** consists of public
`evidence/inbox/<id>` branches in this repository. Git transports bundles
with the submitter's ordinary login. Protected ingestion verifies them,
stores eligible results in R2 and acknowledges them before cleanup.

- Apply the same rules to the hook, `just cross-check`, `just ci-seed` and
  manual retries. Only administrator results may count (author, 2026-12-30).
  Before sending, verify the canonical destination, current administrator
  permission and publication eligibility described under Open Questions.
  Never redirect a fork's or another remote's payload to this repository.
  Unknown permission means no send. The reader independently verifies the
  actual GitHub creation actor, branch restrictions and lifetime.
- Keep the [inbox validation and attribution rules](../../evidence-client/docs/inbox.md).
  Publish only projected reports and validated attachments. Keep raw output,
  private paths and host details local. Refuse unsafe payloads. A legacy bundle
  requiring private bytes needs a fresh run. Never publish a host selection.
- Preserve separate results from different machines. Match package, system,
  tier, inputs, coverage and source history. Honor later failures and retry
  chains. Use only verified local predecessors when available, never invent
  a link to a prior failure. Leave unresolved conflicts for hosted execution.
- Save eligible completed results, including failures, under
  `$BISCUIT_CI_EVIDENCE_DIR/pending-upload/rb/<bundle id>/` before transport.
  Report staging failure explicitly. A failed check still blocks a strict
  push. An interrupted run proves no pass.

### Retry without a bucket key

On the next eligible push, retry waiting bundles oldest first before sending
new results. Use bounded, noninteractive Git operations. Leave unfinished
work queued and report the bundle ID for
`evidence-client inbox submit --bundle <id>`. Never drain the queue on an
unrelated push. Recheck eligibility for each original source and destination.

| Saved state and remote observation | Action |
| --- | --- |
| Never sent or definitely rejected, ref absent | Attempt create-only publication. |
| Matching manifest and tree already present | Record `submitted` and stop automatic retries. |
| Different content at the ref | Report a conflict and never overwrite it. |
| Prior creation or uncertain send, ref now absent | Keep local bytes, stop automatic retries and request protected reconciliation. |
| Remote unreadable | Leave queued without claiming success. |

Provide a protected manual recovery action keyed by submission ID. It checks
the last closed lifetime's durable receipt and reports the outcome and creation
activity ID without exposing the bucket credential. Bind any retry authorization
to that exact lifetime and recheck it before recreating a ref.
Report `stored` only for verified ingestion. A confirmed refusal permits
resubmission if the cause is resolved. If the outcome cannot be proven, rerun the tests
to produce fresh evidence. Manual submission observes the same limits. Keep
saved bundles until explicitly removed.

**Reader's note.** An absent ref may already have been ingested and deleted.
Blind replay would reopen a closed submission. A missing acknowledgment can
therefore cost a new run even when the original bytes survive.

## When evidence is unavailable

Keep the [canonical authority and activation rules](../../evidence-client/docs/cutover.md).
Read the switch from the canonical repository's `main`. Only a local transport
outage may use the existing validated cache. Hosted jobs require a live read.

| Condition | Pull request | Scoped push or recheck on `main` |
| --- | --- | --- |
| Evidence enabled, ordering readable | Credit verified bucket and open inbox results. | Prepare lists and run what remains open. |
| Bucket unavailable | Execute the selected checks without credit. | Fail if lists or outstanding work cannot be established. Retry after recovery. |
| Paused, unreadable authority or refused activation | Plan and execute without credit or publication. | Stop before advancing progress or starting scoped tests. |
| Inbox unavailable | Use only results the verifier can still establish. | Leave unverified work open and preserve pending refs. |

**Reader's note.** An inbox pass alone cannot rule out a newer failure in
R2. This corrects the draft's outage exception. A pause also withholds local
sends and retries. Keep bundles locally. Preserve the hosted write-refusal
marker so replay cannot turn a refused run into accepted evidence.

A later import failure leaves the test verdict intact. Keep the exact
`ci-resolved-plan-<attempt>` artifact for 90 days alongside the results and
all other required import inputs. The separate scheduling projection can
retain its short lifetime. A subsequent eligible `main` run checks the
20 most recent runs. Use [manual ingestion](../../.github/workflows/evidence-ingest.yml)
for an older eligible run by ID. Check the original attempt and plan binding.
Expired, deleted, incomplete or refused artifacts provide no credit. Retention
does not guarantee recovery.

## Remove host access

- Remove both host configuration paths in the
  [evidence-client package](../../evidence-client/lib/src/config.rs), including
  `writer.env` and the read-only `config.json`. Local commands ignore both
  families of `EVIDENCE_R2_*` variables. Keep explicit reader and writer
  configuration for isolated hosted operations only. Cover inspection,
  verification, retry lookup and rig helpers as well as publication.
- Route `publish-receipt` and `publish-bundle` through local staging and the
  inbox. Remove host `plan publish`, the [store-list recipe](../../just/ci-local.just)
  and its script. Move `open-work start-at` to protected manual dispatch.
  Validate the environment and commit on canonical `main`, record the operator
  and preserve monotonic progress. Never initialize progress automatically
  to recover from a missing list.
- Replace the direct bucket read in [just ci-seed](../../scripts/ci/open-entries.sh)
  with the existing resolved plan artifact from a trusted scoped `main` run
  for the exact clean checkout. Verify repository, workflow, event, attempt,
  head, tree and plan before preview or execution. Reject unrelated, full,
  expired or missing plans with guidance to run a recheck. Show the snapshot
  time because work may have closed since planning. Keep `--plan` read-only
  and the native Windows and x86_64 Linux eligibility rules. Report test
  success, queued delivery and confirmed storage separately.

## Rollout

1. Have an administrator restrict creation, updates and deletion of inbox
   branches, audit bypass permissions and configure `EVIDENCE_INBOX_ACK_TOKEN`
   only for protected cleanup. On 2026-12-30 the observed ruleset covered only
   the default branch and cleanup lacked this token. Prove one real, already
   public submission through verification, durable readback and deletion
   conditional on the exact commit. Missing cleanup permission must leave the
   branch intact.
2. Deploy compatible pinned tools, longer artifact retention and hosted
   planning first. Prove a pull request with no stored list and a recheck
   covering outstanding work before switching producers. Keep old list data
   readable for recovery. Publish the updated contracts with the change.
   The rule that a push matching no run needs no evidence can ship here. It does
   not use the inbox or wait for the open question.
3. Resolve early publication policy before enabling automatic submission.
   Switch the hook, rig and seed command together. Report outdated tools and
   queued bundles. Do not bulk-publish old local data.
4. Remove host credential support. Replace every distributed writer or reader
   key in GitHub, verify protected access and revoke the old keys. Document
   removal of stale local files and exported variables without printing secrets.
5. If delivery breaks, suspend inbox sends and run selected checks without
   local credit. Keep hosted planning available. If list preparation breaks,
   stop scoped post-merge runs, repair and recheck. Never restore host keys
   or mark unfinished work complete.

## Open Questions

### May the hook publish source before Git accepts the branch push?

The [inbox format](../../evidence-client/docs/inbox.md#what-a-submission-contains)
makes the tested commit the parent of a public commit. Even a perfectly
filtered report exposes that source and its history. A later rejected,
canceled or dry-run push could therefore publish code the branch never
received. This applies to retries and rig submissions too.

| Choice | Benefit | Cost |
| --- | --- | --- |
| **Require explicit administrator consent for early publication of the specific commit and destination.** Otherwise wait for verified public reachability. | Preserves immediate reuse for intentional submissions and protects unpublished work by default. | Needs a noninteractive opt-in and a later retry for ordinary pushes. |
| Always wait until the canonical source branch contains the commit. | Simple rule that prevents early disclosure. | The first CI run may repeat local work. Git's pre-push hook cannot confirm later acceptance, so delivery needs a subsequent eligible push or manual submission. |
| Automatically publish eligible administrator commits after local checks pass. | Gives the first run the best chance of reusing local results. | A rejected push can still disclose source. Deleting the inbox branch cannot undo that exposure. |

**Reviewer's recommendation.** Require explicit consent for early publication.
Bind it to the exact commit and destination so it cannot silently authorize
future work. Without consent, verify reachability again before every send and
keep unpublished commits local. Never infer consent from administrator status.

**Spec author's recommendation.** Publish automatically from the hook, and wait for
reachability everywhere else. Running `git push` to this public repository already
states the intent to publish that commit there, so the added exposure is a push that
is then rejected or canceled. Asking for consent, or waiting, makes the first CI run
repeat what the machine just passed, which is the cost this evidence exists to
avoid. `just cross-check`, `just ci-seed` and retries involve no such push, so they
send only commits the canonical repository already contains. Git also runs the hook
for `git push --dry-run` and does not tell it so. The hook must detect a dry run, or
fall back to waiting when it cannot rule one out.

## Acceptance checks

- Exercise the hook on Linux, macOS, native Windows and WSL2 with no keys.
  Include stale credential files and variables and assert no host credential
  reads or R2 requests. Test no-trigger pushes, missing `gh`, mixed updates,
  all explicit modes, constraints, failed tests and nested inbox transport.
- Prove the chosen publication policy for a rejected source push, retries,
  non-administrators and wrong destinations. A definite send rejection queues
  the bundle. The next eligible push delivers it. An ambiguous disappearance
  never recreates the ref. Check private data rejection and independent
  results for one commit from two systems.
- With readable ordering, credit an administrator's matching inbox pass before
  ingestion. Repeat the check for changed inputs, another system, a newer
  failure and an unavailable bucket. None may receive that pass.
- A real fork pull request without a list or secrets runs exactly the selected
  Linux and macOS work and can pass `ci-gate`. After merge, schedule outstanding
  Linux, Windows and WSL2 work without manual repair or fork credit.
- Cover multiple queued landings, direct pushes, squash and rebase merges,
  conflict resolutions, a paused switch, failed storage and a partial rerun.
  Verify no skipped work, overwritten lists or false progress. Confirm that
  an empty plan differs from failed planning.
- Workflow contract checks enforce job isolation, reject substituted artifacts
  and keep all writer credentials away from planning and Cargo. Verify seed
  preview and execution against matching and mismatched snapshots.
- Replay an eligible failed import at least four days later with its original
  plan. Verify refusal markers and missing artifacts still prevent credit.

## Contracts and documentation to update with the code

This intentionally replaces the pushing-machine list rule in
`2026-12-26-test-once` and the repository CI invariants. A missing list triggers
hosted preparation. An unresolved list still blocks scoped post-merge work.
Pull requests can now run during a pause. Retain package-level identity,
environment-specific credit and the rule that qualifying proof avoids
duplicate execution wherever it can be verified.

Update [repository instructions](../../CLAUDE.md), the [CI overview](../../docs/topics/ci-cd.md),
[evidence](../../docs/cicd/evidence.md), [ingestion](../../docs/cicd/evidence-ingestion.md),
[planner operations](../../ci-planner/docs/operations.md), [workflow reference](../../.github/ci/README.md)
and [CI skill](../../.claude/skills/rust-devops/ci-cd.md). Update the
[evidence-client documentation](../../evidence-client/README.md) for inbox,
open work, recording, storage, cutover, operations and CLI commands. Remove
obsolete host setup and recovery advice from diagnostics and recipes.
