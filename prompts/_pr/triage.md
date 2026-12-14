---
name: Triage Local Test Failures
description: |-
    An interactive session reached from `_pr/diagnose.md` when local testing blocked a push and the caller asked to be consulted (`on-failure=ask`). Presents the diagnosis, answers questions about it, and asks whether to fix it; a "yes" proxies to `_pr/fix.md`.
$schema:
    base: string(required; eager) -> the branch the pull request targets
    report: file(required; eager) -> the report file shared by every stage of the PR flow
    committed: boolean -> whether `commit.md` already ran in this invocation (a proxy chain can visit it only once)
interactive: true
committed: false
branch: "{{ frontmatter(report, 'branch') }}"
start:
    stderr: "Local testing blocked the push; the agent will walk you through what failed and ask whether to fix it."
success:
    - when: "frontmatter(report, 'fix-requested') == true && frontmatter(report, 'issue')"
      then:
          - message: "🔧  handing the local test failures on `{{branch}}` to the fix stage"
          - say: "Handing the local test failures to the fix stage."
          - proxy:
                target: ./fix.md
                with:
                    base: "{{ base }}"
                    report: "{{ report }}"
                    committed: "{{ committed }}"
    - info: "the PR for `{{branch}}` is paused; the local test failures were left unfixed (details in {{report}})"
    - message: "⏸️  the PR for `{{branch}}` is paused; local test failures were left unfixed (details in `{{report}}`)"
    - say: "The pull request is paused. The local test failures were not fixed."
    - stop
failure:
    message: "❌  triage of the local test failures on `{{branch}}` failed ({{ctx.agent}}/{{ctx.model}}: {{err.message}})"
    say: "Triage of the local test failures failed."
---

# Triage Local Test Failures

## Context

- A push of the `{{branch}}` branch of **{{ctx.repo}}** was blocked because local testing on **{{ctx.os}}** failed.
- An earlier agent diagnosed the failures and recorded the results in the report file. You are now in an **interactive** session with the caller.

::file ./_report.md

## Task

1. Read `{{report}}` in full, frontmatter and body.
2. Present the diagnosis to the caller. Assume they have not seen the logs. For each distinct problem:
    - **what failed**: the gate and the tests it accounts for
    - **why it failed**: the root cause, in plain language
    - **where it came from**: this branch (and which commit), uncommitted changes, a problem already present on `{{base}}`, or the environment, together with the evidence and the confidence
    - **where the repair belongs**: its `fix-branch`. Be explicit when that is not `{{branch}}`: a problem already present on `{{base}}` is repaired on its own branch, and the fix stage will not make that repair here
3. Answer the caller's questions. If they point out something the diagnosis missed or got wrong, investigate it and correct the report (`failures`, `summary`, `issue`, and the body) before continuing.
4. Ask the caller directly whether they want these failures **fixed**. They may choose all of the problems, some, or none.
5. Record the answer in the report frontmatter:
    - `fix-requested: true` when they want any problem fixed; then rewrite `issue` so it covers **only** the problems they chose, adding any constraints or preferences they expressed. It must stay self-contained, since the fixing agent will not see this conversation.
    - `fix-requested: false` otherwise.
6. Tell the caller what happens next, then end the session:
    - on a "yes", the fix stage starts automatically once this session exits. It repairs and stages the changes, the commit prompt commits them, and the caller then runs the PR prompt again to push; that second run reuses the evidence this run already produced
    - on a "no", the PR flow stops and the branch stays unpushed

Do not fix anything in this session, and never bypass the pre-push hook.
