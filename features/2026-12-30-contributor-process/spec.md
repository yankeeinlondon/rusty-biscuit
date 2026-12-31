---
kind: feature
created: 2026-12-30
status: human-in-the-loop
area: ci
owner: Ken Snyder <ken@ken.net>
needs-rulings: true
required-rulings:
    - Decide how to handle forks whose runs GitHub starts without waiting for approval.
reviewed: true
reviewed-by: "codex/gpt-6.3-astra"
reviewed-on: "2026-12-30"
review-iterations: 0
implemented: false
depends-on:
    - 2026-12-30-keyless-hosts
related:
    - 2026-12-30-keyless-hosts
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

# Contributor process: a small, fair gate for outside pull requests

An outside contributor learns the rules before writing code, simple checks reject
work that ignores them, and the scheduler gives the maintainer's continuous
integration (CI) runs priority when deciding whether to start outside work.
A maintainer can still start work while a fork run is in progress.

The repository had 3 stars and no forks on 2026-12-30. To keep the process
small, GitHub issues, pull requests and workflow runs hold all contributor state. The maintainer
is the repository owner or their designated reviewer. The contributor is the
person who opened the pull request.

**Outside** means the pull request comes from a fork. Pull requests from this
repository's own branches, including its bots, are not affected.

**Rollout depends on `2026-12-30-keyless-hosts`.** Enable automatic approvals
only after the [CI workflow](../../.github/workflows/ci.yml) can plan a fork
from the event's target and head commits without a stored test list. Keep
fork execution on fresh GitHub-hosted runners under `pull_request`, with
read-only access, no persisted checkout credentials, secrets, private storage
or credit for earlier results. Never import fork results after merge.
The usual checks on `main` still apply.

## The path of a contribution

```mermaid
flowchart TD
    Idea[Contributor: submits the idea form] --> Want{Maintainer: wanted?}
    Want -->|no| Decline[issue closed with a reason; no strike]
    Want -->|yes| Approved[issue labeled approved]
    Approved --> PR[Contributor: opens a pull request]
    Typo[Contributor: small documentation fix, no issue] --> PR
    PR --> Ban{Banned?}
    Ban -->|yes| Block[Close without another strike]
    Ban -->|no| Small{small documentation fix?}
    Small -->|yes| Slot{Approved issue or free exception slot?}
    Slot -->|yes| Ready
    Slot -->|no| Close
    Small -->|no| Linked{names their own approved issue?}
    Linked -->|no| Close[closed, with a link to the form; no strike]
    Linked -->|yes| Docs{documentation only?}
    Docs -->|yes| Ready
    Docs -->|no| Check{spec and tests present?}
    Check -->|no| Prior{Prior qualifying merge?}
    Prior -->|yes| Missing[Ask for missing work without closing]
    Missing --> Fix
    Prior -->|no| Strike[closed with the reason, and a strike]
    Strike --> Two{second strike before a qualifying merge?}
    Two -->|yes| Banned[banned]
    Check -->|yes| Ready[ready-for-ci: waits for a slot]
    Ready --> CI[tests and lint on Linux and macOS]
    CI -->|fail| Fix[Contributor: fixes and pushes; no strike]
    Fix --> Ban
    CI -->|pass| Considering[considering]
    Considering --> Review[Maintainer: AI review, then a decision]
    Review -->|changes needed| Fix
    Review -->|yes, small documentation fix| Accepted
    Review -->|yes, anything else| All[Queue checks on all four systems]
    All -->|fail| Fix
    All -->|pass| Accepted[accepted for the maintainer to merge]
```

### 1. Propose the idea

- `CONTRIBUTING.md` explains when a spec and tests are required and shows
  an example of each.
- An issue form repeats the rules, asks what the person wants to change and why, and
  has a required checkbox to agree. Use the [form schema](https://docs.github.com/en/communities/using-templates-to-encourage-useful-issues-and-pull-requests/syntax-for-githubs-form-schema)
  to require a description and the checkbox. The maintainer verifies agreement
  before approval even for issues submitted outside the form.
- The maintainer reads the idea and either adds the label `approved` or closes the issue
  with a reason (author, 2026-12-30). Declining an idea is never a strike.
- **Each idea needs its own approved issue.**
  Include the exact line `Issue: #123` in the pull request template and explain
  how to replace 123. Accept exactly one such standalone reference in the
  description. Resolve it in this repository, reject pull requests masquerading
  as issues, and require an open issue with the current `approved` label.
  The issue and pull request must have the same author. Compare numeric
  GitHub account IDs throughout so a rename changes nothing.
  The maintainer checks that the implementation matches the approved idea.

### 2. Check the pull request

Check bans first, then the small fix exception, then the issue. Close an
ineligible request with a reason and a link to the form, without a strike.
Explain how to correct and reopen it. A qualifying prior merge changes only
the response to missing specs or tests.

**Documentation only** means every changed path ends in `.md` and none is
under `.github/` or `.claude/`, where Markdown instructs tools (author,
2026-12-30). Check both names of a rename, deleted paths and new paths.
Require ordinary text files. A binary, symlink or mode change cannot qualify.
Documentation needs neither a spec nor tests. Larger documentation changes
still need an approved issue.

For other changes require both of the following.

- Add or edit an active `YYYY-MM-DD-name/spec.md` directly under the root
  or a package area's `features/` or `fixes/`. Exclude archived and
  unscheduled work. Read the file at the submitted commit. Strip an initial
  YAML frontmatter block delimited by lines of `---`, trim surrounding
  whitespace and count at least 200 Unicode characters. An unterminated
  header, deletion or rename alone does not count.
- Add or edit a test case. Count changed lines inside a Rust test function
  (including inline tests and attributed async tests), or a test case in a
  repository companion suite such as a Python `test_*` function. Inspect
  the changed source as text with trusted parsers. A production edit in a
  file containing unrelated tests, a deleted test, a fixture alone or a
  path containing “test” is insufficient. Refer unfamiliar test formats
  and ambiguous edits to the maintainer before assigning a strike.

These are presence checks. Show a worked example in `CONTRIBUTING.md`
that describes the old behavior, the desired outcome and a regression test
whose assertion distinguishes them. Link the [testing guide](../../docs/testing-strategy.md).
The reviewer judges relevance and whether the suite actually runs the test.

#### Strikes and corrections

Before a first qualifying merge, close a deficient request, comment once
listing every missing part and apply `strike`. Count distinct pull request
numbers with that label for this account across open and closed requests.
Reopening or redelivering an event cannot add another strike for the same
request. After a qualifying merge, leave the request open, explain the
missing work and withhold CI without a strike.

On the second strike before a qualifying merge, apply `banned` to the
second request's approved issue. A ban on **any** issue by this account,
even a closed issue, blocks all its fork requests, including small fixes.
Recheck other open requests immediately. This is a repository policy, not
a GitHub account suspension. To correct an error the maintainer removes
the mistaken strike and any resulting ban, then rechecks affected requests.
Do not recreate a removed ban just by recounting old events.

A qualifying merge is a merged fork request other than a small documentation
fix. Record the small fix classification on the pull request at acceptance
and preserve it at merge. For earlier merges with uncertain classification,
ask the maintainer to confirm before penalizing anyone.

#### Small documentation fixes

A small documentation fix needs no approved issue (author, 2026-12-30).
It edits only existing documentation in place and changes at most 50 lines
in total. Count additions plus deletions, so replacing one line costs two.
Apply this classification even with an issue when determining merge history
and whether to run on four systems.

Allow only one open exception per contributor. An existing eligible request
without an approved issue keeps its place. For simultaneous arrivals, take
the lower pull request number. Close later unlinked requests without a
strike. A valid issue removes the need for that slot. Recheck limits on
every push. A request that grows beyond them follows the ordinary issue
and content checks.

#### Keeping the checks safe and current

Use a trusted `pull_request_target` workflow for metadata only, following
[the existing health check](../../.github/workflows/pr-health.yml). Keep
all target branches in scope. Compare repository IDs before acting. A
missing head repository needs investigation. Give the checker read access
to contents and only the issue and pull request writes it needs. Never
check out or execute fork content, install its dependencies, load its caches
or artifacts, or interpolate its text into scripts. Apply the same isolation
to privileged scheduling and completion handlers.

- Read all pages of files and account history. Compare the file count with
  the pull request total. GitHub [limits the list to 3,000 files](https://docs.github.com/en/rest/pulls/pulls#list-pull-requests-files).
  Fetch bounded file contents at exact commits when patches are missing.
  Incomplete data, conflicting revisions or API failures hold the request
  for retry or manual inspection without a strike, closure or approval.
- Reconcile on opening, reopening, editing, pushing, closing and changes to
  relevant issue or policy labels. Serialize decisions for the same account.
  Reconcile from live state on scheduled passes too, so missed events and
  interrupted writes recover. Update an existing explanation on retries.
- Bind each decision to the request number, head repository and commit,
  target branch and event base commit. Record these and the run ID, attempt
  and stage in a bot-authored tracking comment. Never trust copied comments
  or labels alone. Before writing, approving or accepting, reread the current
  request and issue. Ignore stale events. On a new head or retarget, clear
  `ready-for-ci`, `considering`, `ci:all-os`, `accepted` and the provisional
  small fix classification. Reevaluate edited descriptions and revoked
  approvals before allowing further progress. Keep historical strikes.
- A passing check adds `ready-for-ci`. Remove it on admission or loss of
  eligibility. Closing ends scheduling. If no matching run exists, explain
  whether the contributor needs to resolve a conflict or reopen the request.
  A changed target branch requires a fresh matching event.

### 3. Run CI in off hours

Set [fork workflow approval](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/enabling-features-for-your-repository/managing-github-actions-settings-for-a-repository)
to **Require approval for all external contributors**. See Open Questions
for forks GitHub exempts. Treat metadata checks separately from builds.
The maintainer may manually start an eligible run at any time.

1. Schedule a workflow on `main` with a single concurrency group that never
   cancels the active scheduler. At execution time read the clock in
   `America/Los_Angeles`. Off hours run from midnight to 6 a.m. (author,
   2026-12-30). Admit work only from midnight up to but excluding 4 a.m.
   Recent successful runs took 1 to 1¾ hours. The buffer cannot guarantee
   completion by 6 a.m. Never stop a running job just because the window ends.
2. Select the oldest eligible waiting stage by time ready, breaking ties by
   request number. Immediately before release, check the time again and
   defer if any internal CI is queued or active, or any admitted fork run
   is pending or active. Exclude the scheduler itself and requests still
   awaiting approval. Release at most one per pass. Record a pending
   admission before the API call and reconcile uncertain outcomes with
   GitHub before admitting another. Apply the same rules to both stages.
3. Approve only the matching `pull_request` run of the repository's
   `ci.yml`. Verify the workflow identity, event, fork, branch, commits
   and request association from GitHub. Never select by display name or
   commit alone. If the association is ambiguous or the change modifies
   workflow definitions or local actions, hold for maintainer inspection
   before execution. Never automatically approve additional workflows.
4. Verify the built-in token can [approve a waiting run](https://docs.github.com/en/rest/actions/workflow-runs#approve-a-workflow-run-for-a-fork-pull-request)
   during rollout. Otherwise use a repository-limited GitHub App installation
   token. Both require Actions write permission, which also allows operations
   beyond approval. Confine it to trusted jobs. On failure leave the request
   waiting and notify the maintainer. Document manual recovery for missed
   schedules and [approvals that expire after 30 days](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/approve-runs-from-forks).

The `ci-planner` package alone selects affected packages and checks. Use
the ordinary Linux and macOS plan, including applicable lint. A valid empty
selection is allowed. Require an actual successful `ci-gate` for the expected
attempt. Keep it as the single required merge check. A trusted completion
handler on `main` verifies GitHub's run and job records against the recorded
stage. Ignore unrelated or superseded completions. A failed, canceled,
skipped or expired gate never advances the request or earns a strike.
Report the run link and the next action. A fresh push restarts screening.
Keep the [infrastructure retry](../../.github/workflows/ci-infra-retry.yml)
exclusion for forks. A maintainer can queue a fresh attempt for a transient
failure. A first-stage pass adds `considering`.

### 4. Review and acceptance

The maintainer gives the diff and approved idea to a local AI reviewer as
untrusted text. Run it in a sandbox with no tools, credentials or network
except the model connection. Never build or run the change there. Ask whether
the spec is clear, tests cover the behavior and a fix repairs an actual bug.
For documentation, check accuracy and scope. The report is advice only.
The maintainer may request changes, close with a reason or approve this head.

- For a small documentation fix, record the maintainer's approval and add
  `accepted` after the first-stage pass.
- Otherwise the maintainer adds `ci:all-os` while `considering`. Queue the
  second stage for the reviewed head once. At admission [rerun the entire
  original workflow](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/re-run-workflows-and-jobs),
  including planning. For fork runs, have planning read the current reviewed
  head and stage from trusted GitHub metadata. Request all environments only
  for the matching authorized attempt with the label still present. Fail
  on a mismatch. Preserve the existing event-label behavior for internal
  requests. Removing the label withdraws the second-stage approval.
- Use the same affected scope across Linux, macOS, native Windows and WSL2
  with the [environment table](../../.github/ci/environments.json). Verify
  the attempt planned all applicable environments and its gate passed before
  adding `accepted`. Never infer coverage from a label or the earlier pass.
  Clear acceptance on invalidation or a failed later attempt. The maintainer
  checks the current head, acceptance and required check before merging.
  No label automatically merges a request.

**Reader's note.** Today CI reads labels from the original event. A rerun
alone would repeat the two-system plan. Reading the reviewed stage at
planning time avoids creating runs for unrelated labels that could cancel
real work in the same concurrency group. A complete rerun repeats Linux
and macOS work because fork results cannot supply prior credit. This is
an intentional pre-merge exception for reviewed contributions. It does
not request every package or change post-merge policy.

## Open Questions

### How should forks that GitHub starts immediately be handled?

GitHub checks account membership and the triggering actor. Its external
contributor setting cannot promise a hold for every fork, including one
owned by a repository member. The draft defines outside work by repository
alone. This affects both fairness and the promised hours.

- **Recommended — keep screening all forks and limit scheduling guarantees
  to runs GitHub holds.** Record already-started matching runs and count
  them as active. Require the same screening and review before acceptance.
  This preserves ordinary CI and avoids another execution system for a
  small project. The cost is that exempt runs can consume daytime capacity
  or begin before screening.
- **Require every fork to wait.** Introduce an independent approval step
  before any fork build, and prove that the submitted workflow cannot
  bypass it. This gives uniform scheduling if enforceable, but needs a
  trusted execution design beyond the repository setting and may delay
  member work. Keep automatic rollout disabled until that design is proven.

## Done when

- Publish the form, pull request template, labels, `CONTRIBUTING.md` and a
  maintainer guide under `docs/cicd/` covering setup, corrections, manual
  approvals, expiry and disabling automatic release while retaining holds.
- Exercise policy decisions with local fixtures. Cover a foreign, closed,
  unapproved or mismatched issue, a valid issue, a ban on an older issue,
  duplicate events, corrections and the different outcomes before and after
  a qualifying merge. Two distinct strikes after only a typo merge still ban.
- Verify 50 versus 51 changed lines, concurrent unlinked requests, new files,
  renames across protected directories, deletions, tool instructions and a
  small edit that grows. Approved documentation needs no spec or test.
  Check 199 versus 200 characters after frontmatter, inline test edits,
  unrelated code edits, missing patches and incomplete pagination.
- Simulate both Pacific time offsets, the 4 a.m. cutoff, delayed schedules,
  busy internal runs, one-at-a-time release, conflicting events, stale
  approvals, retries and out-of-order completions. No old pass may accept
  new code. An unrelated label never starts or supersedes CI.
- Extend the [test-toolkit workflow contracts](../../tools/test-toolkit/tests/ci_workflow_contracts.rs)
  to verify privileged jobs never execute fork inputs, fork CI cannot write
  evidence, the all-system attempt replans, and same-repository requests,
  stacked targets and the required check retain their existing behavior.
- Before enabling unattended release, exercise one real contribution from
  a second external GitHub account. Verify screening while CI waits, exact
  run association, approval, first pass, maintainer review, the four-system
  rerun without a push, and acceptance. Confirm the rerun uses the intended
  plan and reports the required check on the same request. If GitHub cannot
  support a step, leave automatic release off and document the blocker.

## Not part of this feature

- Trust shared between projects, or automatic scoring of contributors.
- Accepting an outside contributor's local test results.
- Automating the AI review.
