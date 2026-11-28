---
kind: feature
name: claudine-pr-publication
area: claudine
date: 2026-11-27
status: draft-spec
related:
  - 2026-11-01-rust-pre-push
  - 2026-11-06-rust-ci-planner
  - 2026-11-13-r2-evidence
---

# Publish Pull Requests with Claudine

Use Claudine to publish Rusty Biscuit pull requests. A developer runs
`just pr` after preparing the feature branch. Claudine validates the
outgoing commit locally, pushes it over a fresh connection, and returns the
pull request URL.

Today, Git opens the SSH transport before the pre-push hook starts. Local
gates can take 30–90 minutes. In a recorded run, validation passed after
roughly 45 minutes, but the SSH transport had dropped and the remote branch
never moved. The standalone validation path already runs the gates without
holding that connection open. The PR workflow should use that separation
every time.
[Recorded SSH failure](../../../.claude/skills/rust-devops/ci-cd.md#intentional-bypass-modes)

## Ownership

- The repository-root `prompts/pr.md` is the orchestrator. Rewrite the
  existing prompt around the new flow. It owns the stage order, the
  decisions to retry or stop, and whether to open or reuse a PR. Reuse
  existing prompt fragments where they fit.
- `just pr` forwards arguments to `claudine compose prompts/pr.md`. Both
  entry points follow the same workflow.
- The CI planner, evidence client, and hook own scope, evidence
  qualification, execution constraints, and the push verdict. They expose
  results the prompt can act on without inferring policy from console text.
  Claudine uses its existing agent execution path for operations such as
  `git push` that are blocked in lifecycle shell actions.

## Workflow

1. **Resolve the proposal.** Resolve the destination repository, source
   branch, target branch, and exact committed head. Validation starts from
   a clean checkout. If the caller authorizes commit or merge work, finish
   it before resolving the head. When the destination or target is
   ambiguous, get the caller's decision before publishing anything.
2. **Validate without a branch push in progress.** Run the strict local
   gates for the resolved update through the existing hook and planner
   path. Adapt the standalone path used by bare `just ci-local` where
   needed so it validates the proposal's actual destination and target.
   Reuse qualifying evidence, run the remaining local gates, and publish
   eligible new evidence through the existing publisher. A required gate
   failure or an interrupted validation stops the workflow before the
   branch push.
3. **Push in verification-only mode.** Open a fresh connection and pass
   the local validation result to the installed pre-push hook. The hook
   checks Git's actual ref update against current requirements and returns
   promptly. If more validation is required, it blocks the transfer and
   reports the reason. The prompt can revalidate after the push process
   exits. A push that may have reached the server is reconciled against the
   remote branch SHA before any retry.
4. **Confirm the branch, then publish the PR.** Read the remote ref
   directly and require it to point at the validated commit. Find an open
   PR for the same source repository, branch, and target. A successful push
   updates the commits of an existing PR, so return its URL and apply any
   metadata edits the caller explicitly requested. For a new PR, recheck
   the target and revalidate if its current requirements are uncovered,
   then open the PR and return its URL. If creation has an ambiguous
   outcome, look for the same PR before attempting creation again.

```mermaid
flowchart TD
    Resolve[Resolve branch, base, and commit] --> Validate[Run strict local validation]
    Validate -->|Pass, transfer needed| Push[Push with verification-only hook]
    Validate -->|Pass, already pushed| Confirm
    Validate -->|Failure or interruption| Stop[Report the blocker]
    Push -->|Validation stale or incomplete| Validate
    Push -->|Success or uncertain transfer| Confirm[Read the remote branch SHA]
    Confirm -->|Validated commit is present| Target[Check the target before creating a PR]
    Target -->|More validation needed| Validate
    Target -->|Existing PR or coverage still applies| PR[Open or reuse the pull request]
    Confirm -->|Retryable failure and ref unchanged| Push
    Confirm -->|Conflicting update| Stop
```

## Verification-only push contract

- Require a local validation result for the exact outgoing committed head
  and intended destination ref. Check it against the requirements for the
  actual update, including the intended target for a new PR and any other
  PR contexts that the push already triggers. If the remote inputs changed
  during validation, proceed only if the result still covers all currently
  required local checks. An update that sends a different commit requires
  validation of that commit.
- Require coverage of every mandatory local gate, including applicable
  companion suites, and enforce current execution constraints. Reuse the
  existing planner and coverage rules to make this decision. The local
  result may combine qualifying prior evidence with gates completed during
  prevalidation.
- Perform no builds, lint, or tests inside the verification-only hook.
  Reject an absent, stale, or incomplete result without falling back to
  strict gate execution. Verify that the intended hook is installed and
  executable before starting the branch push. The existing launcher uses
  Cargo to start `ci-push`. Prepare the verifier before opening the
  connection and ensure the hook uses the verifier for this checkout.
- Keep the local push verdict independent of evidence publication. If
  publication fails after the local gates pass, retain the local result and
  report the publication failure. Hosted CI uses the evidence it can verify
  and schedules any uncovered cells.
- Use the existing Git hook for the transfer and leave ordinary
  `git push` behavior as it is today.

## Recovery and reporting

The prompt distinguishes a stale validation result, a failed local gate, a
transport failure, a rejected ref update, and a PR API failure. A stale
result can trigger another validation pass outside the push. A transport
failure can trigger a fresh push with the same local result after the remote
ref is checked. Bound automatic retries and stop on persistent failures or
conflicting remote updates. Every retry uses the verified push path.

If the branch is already at the validated SHA, continue to PR lookup without
transferring it again. If the branch landed and PR creation failed, report
the remote branch and SHA so a rerun can resume at PR publication while the
validation is still applicable. Report the PR URL on success and the
specific blocked stage and reason on failure.

## Acceptance criteria

- Both entry points publish a PR from the same clean feature branch with
  the same validation behavior.
- A fixture holds validation open and shows that the branch push transport
  starts only after validation succeeds. With missing or stale validation,
  the hook blocks promptly and invokes no gate.
- A local gate failure blocks the branch push. An evidence publication
  failure after a local pass is visible and still permits a verified push.
- A different outgoing commit needs its own validation. A changed target
  or remote ref requires a fresh coverage decision before proceeding.
- A lost push response and a lost PR creation response both reconcile
  against the remote. Re-running after either response is lost avoids
  redundant validation where the result still applies and avoids duplicate
  PRs.

The hook mode spelling, local result format, and retry limits are design
choices for the implementation plan. The plan should reuse the existing
capture and evidence machinery where it satisfies this contract.
