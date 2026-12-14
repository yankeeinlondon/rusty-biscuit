---
name: Uncommitted Changes
description: |-
    Reached from `pr.md` by proxy when the working tree has uncommitted changes. It launches no agent. It deliberately leaves the required `uncommitted` property unset, so Claudine asks the caller for it; an unattended caller passes `uncommitted=commit` or `uncommitted=abort` to `pr.md` instead.

    `commit` stages the changes and hands off to `commit.md`, overlaying its `success` event so the flow continues to `_pr/push.md` once the commits exist. `abort` ends the flow.
$schema:
    uncommitted: enum(commit, abort; required; eager) -> The working tree has uncommitted changes. `commit` stages them and runs the commit prompt before anything is pushed; `abort` stops the PR flow so you can deal with them yourself
    base: string(required; eager) -> the branch the pull request targets
    report: string(required; eager) -> the report file shared by every stage of the PR flow
    branch: string -> the name for the proposed branch when the push stage has to create one
    title: string -> an optional pull request title
    about: string -> optional context from the caller about what this work is
    on-failure: enum(ask, fix, stop) -> what happens after a blocked push is diagnosed
on-failure: ask
start:
    - when: "uncommitted == 'abort'"
      then:
          - set_frontmatter: ["{{ report }}", "status", "error"]
          - set_frontmatter: ["{{ report }}", "summary", "The PR flow stopped because the working tree had uncommitted changes and the caller chose not to commit them."]
          - message: "⏸️  the PR for `{{ctx.branch}}` is paused; the working tree has uncommitted changes and you chose to deal with them yourself"
          - error: "stopped at the caller's request: the working tree has uncommitted changes"
    - info: "staging {{ length(ctx.dirty_files) }} uncommitted file(s) and handing them to the commit prompt"
    - shell: "git add ."
    - proxy:
          target: ../commit.md
          with:
              message: "{{ about || 'These are the uncommitted changes that were in the working tree when a pull request was requested.' }}"
              success:
                  - message: "🗳️  the uncommitted changes on `{{ctx.branch}}` are committed; continuing to the push stage"
                  - proxy:
                        target: "{{ ctx.repo_root + '/prompts/_pr/push.md' }}"
                        with:
                            # This proxy fires from `commit.md`, whose pinned commit
                            # agent, model, and provider bypass (`yolo: true`) would
                            # otherwise pass to the push stage and on to its
                            # interactive triage. Cleared, the push stage chooses its
                            # provider and permission mode as it does when `pr.md`
                            # reaches it directly.
                            agent: null
                            model: null
                            yolo: null
                            base: "{{ base }}"
                            branch: "{{ branch || '' }}"
                            title: "{{ title || '' }}"
                            about: "{{ about || '' }}"
                            on-failure: "{{ on-failure }}"
                            report: "{{ report }}"
                            committed: "{{ true }}"
blocked:
    message: "⏸️  the PR flow for `{{ctx.branch}}` stopped at its uncommitted changes: {{err.message}}"
failure:
    message: "❌  handling the uncommitted changes on `{{ctx.branch}}` failed: {{err.message}}"
    say: "Handling the uncommitted changes failed."
---

# Uncommitted Changes

This document decides what happens to uncommitted changes from its `start` event and is never meant to reach an agent.

If you are an agent reading this, neither handoff fired. Do not stage, commit, or push anything. Report that `prompts/_pr/dirty.md` reached its body, and stop.
