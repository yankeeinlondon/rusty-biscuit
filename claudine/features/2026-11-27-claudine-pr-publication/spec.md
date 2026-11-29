---
kind: feature
name: claudine-pr-publication
area: claudine
date: 2026-11-27
status: finalized-spec
related:
  - 2026-11-01-rust-pre-push
  - 2026-11-06-rust-ci-planner
  - 2026-11-13-r2-evidence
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
reviewed_on: "2026-11-28"
review_iterations: 0
needs_rulings: false
---

# Publish Pull Requests with Claudine

A developer runs `just pr` after preparing a Rusty Biscuit feature branch.
Claudine validates the committed changes locally, pushes the validated commit
over a fresh connection, and returns the URL of a new or existing pull request.

Git opens the SSH connection before running its pre-push hook. In a recorded
run, local validation passed after roughly 45 minutes, by which time the
connection had dropped. The remote branch never moved. The repository already
has a standalone route that runs the local checks before Git opens the branch
push connection. This feature makes that order the default for both pull
request entry points.
[Recorded SSH failure](../../../.claude/skills/rust-devops/ci-cd.md#intentional-bypass-modes)

## Scope and ownership

- `just pr` forwards arguments to `claudine compose prompts/pr.md`. Both
  entry points select strict standalone validation and a verification-only
  push explicitly, so they behave the same under the caller's hook defaults.
  The new push mode applies only to the command that transfers the branch.
  Ordinary `git push` and bare `just ci-local` keep their current behavior.
- [The pull request prompt](../../../prompts/pr.md) owns the stage order,
  retry decisions, and whether to open or reuse a pull request. Keep the
  existing prompt inputs and authorized commit and repair routes. Use
  Claudine's existing agent execution path for branch and GitHub operations.
  The prompt consumes structured verdicts from the repository tools. The
  agent's summary and captured logs are for explaining those verdicts.
- The repository's pre-push tool, CI planner, and evidence client own
  scope, verification of prior results, execution restrictions, and the
  push verdict. Standalone validation and the hook share those decisions.
  Prepare the verifier from the active checkout before opening the push
  connection. Run it through the installed Git hook.
  [Current hook launcher](../../../.githooks/pre-push)
- The workflow publishes one branch in the same GitHub repository as its
  target. Fork-to-upstream pull requests require separate support for
  resolving both repositories and applying the right validation policies.

## Workflow

1. **Resolve the destination.** Use `origin` and `main` by default. Resolve
   any caller-selected remote or target explicitly and use the GitHub
   repository at the effective push destination in all GitHub calls and
   remote ref reads. Refuse an ambiguous configuration, such as a remote
   that pushes to multiple URLs. If the caller's choice is missing, ask in
   an interactive run or report the missing input in an unattended run.
2. **Record the proposal from a clean feature branch.** Finish any
   authorized commit or merge work before recording the local source
   branch, remote destination branch, target branch, and exact commit to
   publish. Use the existing dirty-worktree decision and route signed
   commits through the commit prompt.
   When the checkout is on the target branch, create a proposal branch only
   with caller authorization and keep the target's local history intact.
   Refuse a detached checkout or any proposal that would update its target
   or `main`. Read the destination branch's previous tip and the target tip
   directly from the remote. Distinguish an absent destination branch from
   a failed lookup. Compare the proposed commit against the actual target
   tip to determine whether there are commits to propose.
3. **Validate before pushing.** Reuse the strict hook's committed-tree
   review and isolated execution. Give it the resolved proposal explicitly.
   Bare `just ci-local` constructs an update from `origin` and its tracking
   ref, and `just ci-local --base` is a feedback-only run. The publication
   path needs a strict entry point that accepts the recorded destination and
   target. Apply qualifying prior results and run the remaining mandatory
   local checks. A failure or interruption stops before branch transfer.
   Publish eligible results through the existing evidence publisher before
   opening the branch push connection.
   [Standalone validation and its limits](../../../just/ci-local.just)
4. **Push and confirm.** Recheck the worktree and local source branch. If
   the source moved or the worktree became dirty, stop with the proposal
   recorded. If the remote branch already points at the validated commit,
   continue without a push. Otherwise send one explicit branch update
   for that commit using normal fast-forward rules and the verification-only
   hook. Options or Git configuration that could add refs, push submodules,
   mirror branches, or force an update must be disabled for this command or
   cause an early refusal. After the push, read the exact remote branch
   directly and require the validated commit. If the push response was lost,
   use that same check to determine whether the update landed.
   [Git push configuration and options](https://git-scm.com/docs/git-push)
5. **Confirm or open the pull request.** Find an open pull request in the
   selected repository with the recorded source repository, source branch,
   and target branch. A match for the branch name alone can be a fork or a
   request into a different target. Refresh the target and coverage before
   creating or editing a request. If new checks are required, run them
   outside any push and return here once coverage is complete. Reuse an
   exact open match whose head is the validated commit, and apply only the
   metadata edits the caller requested. If there is no match, create the
   request with the recorded repository and branch names. Verify the open
   request's identity and head commit before reporting success.

> **Reader's note.** GitHub creates a pull request from branch names. The
> creation call has no field for requiring an expected head commit. Read
> the branch and target again just before creation and confirm the pull
> request's head and target afterward. If either moved during the call,
> report the URL and observed revisions, then reassess coverage if the head
> still matches or stop on a conflicting head. Leave the request and branch
> in place for the caller. The workflow can detect this race and withhold
> success, even though it cannot prevent a request from opening during it.
> [GitHub's create pull request parameters](https://docs.github.com/en/rest/pulls/pulls#create-a-pull-request)

```mermaid
flowchart TD
    Resolve[Resolve the repository, branches, and commit] --> Validate[Run strict local validation]
    Validate -->|Pass and branch update needed| Push[Push with verification-only hook]
    Validate -->|Pass and branch already at commit| Confirm[Confirm remote branch commit]
    Validate -->|Failure or interruption| Stop[Report the blocked stage]
    Push -->|Stale validation| Validate
    Push -->|Push exits| Confirm
    Confirm -->|Validated commit is present| Check[Refresh pull request and target]
    Confirm -->|Transient failure and previous tip confirmed| Push
    Confirm -->|Conflict or unresolved outcome| Stop
    Check -->|More validation needed| Validate
    Check -->|Coverage current| PR[Open or reuse the pull request]
    PR -->|Creation outcome uncertain| Check
    PR -->|Identity and coverage confirmed| Done[Return the pull request URL]
```

## Validation and evidence

- Plan the intended pull request against the current tip of its target,
  including when another open pull request already uses this source branch.
  Also plan each open pull request that will receive the branch update.
  Combine duplicate target contexts. Use the pull request event and the
  actual target ref and tip in each plan. The provisional `main` context
  used for ordinary pushes stands in only when no intended target is known.
  [Current trigger review](../../../scripts/ci-push/review.rs)
- The existing hook checks execution restrictions for every context, then
  runs the local gates for the first context. This workflow requires
  coverage of the mandatory local checks for every applicable context so a
  second pull request cannot pick up an untested change. Reuse exact overlap
  when the existing verification rules establish equivalent gate inputs and
  requirements, including test filters and companion checks. Run distinct
  work against its own plan. Any published selection or validation evidence
  stays bound to the real context it describes.
  [Current gate execution](../../../scripts/ci-push/mod.rs)
- Keep the existing definition of a mandatory local check, including
  blocking maintenance checks and planned companions when the gate policy
  requires them. Ordinary companions that run only to qualify hosted CI
  evidence keep their advisory treatment. Report an advisory failure or
  missing tool and leave the affected hosted check unproved. Keep current
  host, test-tier, lint, and execution-restriction rules.
  [Local gate and companion policy](../../../just/ci-local.just)
- Separate the local verdict from evidence publication. A publication
  failure after a complete local pass is visible and does not block this
  transfer. Hosted CI uses the results it can verify and runs uncovered
  checks. Continue to honor the current evidence authority and activation.
  A passing record handed directly from standalone validation to this
  invocation's hook represents the checks just completed, including when
  publication is unavailable. Reuse in a later invocation remains subject
  to the active reuse policy. If the tool cannot establish that strict
  validation completed against the committed tree, stop before transfer.
  [Evidence authority and activation](../../../docs/cicd/evidence-ingestion.md)

## Verification-only push contract

- The pre-push tool writes the machine-readable local result atomically
  after strict validation completes. Give the prompt an opaque reference to
  that result. A prompt report, gate exit line, or CI plan by itself cannot
  authorize a push. Bind the result to the repository and worktree,
  validator version, source and destination refs, commit and tree, host and
  effective build inputs, and the context and gate results used to grant
  coverage. Keep it in private local storage. Missing, incomplete,
  interrupted, mismatched, or unreadable records fail validation. Concurrent
  runs must each retain their own results.
- Before transfer, resolve the hook Git will actually run, honoring
  `core.hooksPath`, and confirm that it dispatches to the prepared verifier
  for this checkout. The current launcher starts the verifier through
  Cargo. Verification-only mode must start the prepared executable directly
  so Cargo cannot build it or wait for a Cargo lock while Git holds the
  connection. A missing or incompatible hook or verifier stops the workflow
  with a setup diagnostic.
  [Worktree-aware dispatcher](../../../.githooks/pre-push-dispatcher)
- Match Git's actual update to the proposal, including the remote URL,
  destination branch, full new commit, and advertised previous tip. An
  additional update, unexpected destination tip, or different commit
  blocks the transfer. If Git reports an empty update because another
  process already sent the validated commit, proceed only through direct
  remote confirmation and a fresh coverage check.
- Refresh relevant remote facts, requirements, and execution restrictions
  before granting the transfer. When requirements changed, allow the
  update only if the verifier can establish complete current coverage.
  Bound the hook's read and verification time. If a required read or
  coverage check cannot finish, block the transfer and return a reason the
  standalone stage can address. The hook does no builds, lint, tests, or
  evidence publication and has no fallback to another push mode.

## Recovery and reporting

Use the existing per-run report for state and logs. Record the proposal,
reviewed target tips, validation reference, current stage and structured
outcome, whether the branch landed, and any confirmed pull request URL.
Update all readers of the shared report together. The diagnosis stage
reads the validation log for a local gate failure, including when it
happens before any push. Preserve `on_failure=ask|fix|stop`. An unattended
run that would ask stops with the diagnosis. The existing repair path can
stage or commit an authorized fix and then asks the caller to rerun the
workflow for the new commit. Automatic retries use a bounded mechanism
within the active stage or a sequence because a Claudine proxy chain cannot
revisit a prior document.
[Shared report](../../../prompts/_pr/_report.md) · [Claudine proxy rules](../../docs/topics/flow-control/flow-control-reference.md#the-target-becomes-the-active-document)

- A stale validation result can trigger another standalone validation pass
  once the push process exits. A rejected update, conflicting remote tip, or
  permission failure stops with the specific cause. Never bypass the hook
  or force the branch update.
- A retryable transport failure can trigger a fresh verified push only when
  a direct read confirms that the remote branch is still at the expected
  previous tip, or is still absent for a new branch. If the branch holds
  the validated commit, continue to pull request lookup. When the remote
  cannot be read, report the push as unconfirmed.
- After an ambiguous create response, look up the exact open pull request.
  Retry creation only after a successful lookup finds no match and the
  branch and coverage are current. An unavailable lookup or multiple
  matches ends with a diagnostic. Keep automatic retries finite and report
  the last observed state when the budget is exhausted.
- After an ambiguous metadata edit, read the current values on the verified
  pull request before retrying. Apply any remaining requested edit to that
  same request.
- If the branch landed and pull request publication failed, report the
  repository, remote branch, commit, and pending action. A rerun checks the
  live branch first, skips the transfer if it already matches, and reuses
  validation that still qualifies. Report the URL on success and distinguish
  publication from the status of hosted CI.

## Acceptance criteria

- Both entry points use the same strict flow even with permissive hook
  defaults. Cover a clean feature branch, an explicitly authorized commit
  path, and an unattended dirty checkout that has no authorization to
  commit.
- Use a synchronized fixture to prove the branch transport starts only
  after standalone validation succeeds. The configured hook runs for the
  transfer and invokes no Cargo process, gate, or evidence publisher.
  Missing, stale, or incompatible validation or hook setup blocks safely.
- Cover a new pull request targeting a branch other than `main` when the
  source branch already has a request into another target. Each applicable
  context gets its required local coverage, while reusable overlap runs
  once. A remote configuration that reads and pushes to different
  destinations cannot make verification read the wrong repository.
- A required gate failure or interruption blocks the transfer. An advisory
  companion failure leaves the affected hosted check unproved. Evidence
  publication failure is visible and still permits a verified push after a
  complete local pass.
- A different outgoing commit or unexpected extra ref update is refused.
  A moved target or new pull request context triggers a new coverage
  decision. Cover both a change that existing results satisfy and one that
  requires new checks. A competing source-branch update stops the transfer.
  A branch or target change during request creation is reported with the
  observed result.
- Simulate lost push and create responses, an unavailable reconciliation
  read, and a rerun after the branch has landed. Confirm that the workflow
  returns the existing URL when appropriate, keeps one matching request,
  skips a transfer when the branch already matches, and reuses qualifying
  validation.
- Extend the existing opt-in prompt rehearsal with a stub provider, local
  Git remote, and simulated GitHub calls. Keep hook and planner fixtures
  independent of the live prompts. Use the recorded SSH failure and the
  transport-order fixture as the performance evidence.
  [Existing prompt rehearsal](../../cli/tests/prompts/pr_flow_rehearsal.rs)

The implementation plan will choose the command spelling, result format, and
retry budget. Reuse the hook's existing capture and evidence machinery where
it satisfies these contracts.
