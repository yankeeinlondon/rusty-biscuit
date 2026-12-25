---
kind: fix
name: implementation-commit-and-completion
created: 2026-12-25
status: draft-spec
area: claudine
packages:
    - claudine
    - claudine-cli
needs-rulings: false
reviewed: false
review-iterations: 0
implemented: false
ready: false
---

# Commit each implementation phase and keep the spec through review

## What happened

During 2026-12-24-mqtt-package-area on build-ubu, the agent finished
Phase 8 of 8. The plan recorded `completed-phase: 8`, advanced its resume
counter to 9, and both the plan and spec recorded `implemented: true`.
The terminal then showed these warnings in order.

```text
⚠ phase 8 of the plan made no file changes!
⚠ The specification '' doesn't exist; can't complete this prompt!
```

Git still showed all 65 source paths and 16 documentation and skill paths
listed for Phase 8 as changed. HEAD recorded the Phase 7 close. An empty
`prompts/spec` appeared and Neovim waited for input. Closing it returned
control to a workflow that had already selected `skip`. The actual
`spec.md` existed and still had `review-iterations: 0` and `ready: false`.

These failures need independent regression coverage. A successful agent
exit proves neither that Git recorded the work nor that review started.

## 1. Decide whether to commit from the success event

In `prompts/_implement/implement-plan.md`, the success actions use
`ctx.dirty_files` to select a commit branch, list paths and report no
changes. Each loop iteration captures `ctx` at composition time. A phase
that starts clean and writes files therefore skips its commit. The next
phase can see those pending files at startup and commit both phases together.

Use `current.dirty_files` consistently for both commit guards, the count,
the path lists and the no-change guard. Claudine observes this value once
per lifecycle event. All decisions in that success event must agree even
after staging or committing changes. Keep the existing distinction between
an automatically generated message and a supplied `commit-message`.

Preserve the resume counter and existing staging policy. The list describes
the working tree at observation time. It cannot establish which files the
agent authored. A run that only advances the plan can still have a change
to commit. Describe an empty observation as “No pending changes to commit.”

## 2. Keep the specification available and fail clearly when it is missing

The warning comes from the initialization guard in `prompts/complete.yaml`.
Its `edit: spec` names a literal file relative to the prompt. The following
`skip` explains why closing the editor ended that path. The warning shows
an empty value at the guard. It does **not** establish where that value
became empty. The guard runs at initialization, so first establish which
invocation or nested sequence entered it after the last phase.

Reproduce the calling path with a reviewed spec and its sibling plan.
Trace the incoming setter, any parent inputs, and the value visible at
initialization and on entry to review. Distinguish an omitted input from
a supplied path that was lost or resolved against the wrong directory.
Record the reproducer and first failing boundary in the implementation log.
Fix the caller or binding at that boundary. Preserve normal state precedence
and path resolution. Do not assume every implementation command invokes
`complete.yaml` or teach Claudine to search for a nearby spec globally.

- With a valid input, use the same spec for implementation and review.
  When a plan-based entry point already resolves its sibling spec, pass
  that resolved path through any handoff that requires it.
- For an absent or empty required input, stop with a nonzero result and
  identify the missing `spec` input. Show how to supply `spec=<path>`.
  For a nonexistent file, include the attempted path. Reuse existing
  required-file validation where it covers the failure.
- Remove the editor action and successful skip from the missing-file path.
  An invalid input must never create a file, wait for an editor, claim
  completion or start review. Preserve the separate unreviewed-spec gate.
- With an implemented plan and spec awaiting review, resuming the sequence
  must reach review without running another implementation phase.

## Acceptance checks

Use a temporary Git repository, a deterministic provider stub, a commit
recorder and an editor stub that records any launch. Exercise actual
lifecycle execution so the tests observe changes made after composition.

| Scenario | Required observation |
| --- | --- |
| Two consecutive phases each start clean and write a distinct file | Each phase commits once before the next step. Inspect both commit trees. The final working tree is clean. |
| Repeat with a supplied commit message | The supplied message is used. Neither run prints a false no-change warning. |
| A phase starts dirty and the stub restores a clean tree before success | With the resume counter already at its target value and no other changes, neither commit branch runs. |
| A valid spec is passed from a launch directory outside the prompts directory | An explicit relative path and its absolute equivalent reach the same spec. The final phase commits and review starts once. |
| Resume with both implementation flags true and readiness false | Review starts once with the same spec. No phase runs again. |
| Required spec omitted, empty, or pointing at a missing file | Each case fails clearly. No editor invocation, stray file, review or completion message occurs. |

Keep live prompt checks in the opt-in prompt suite. For any Claudine
runtime regression, use a minimal frozen fixture under
`claudine/cli/tests/fixtures/frozen_prompts/`. The existing
`sequence-state-schema` fixture covers a related input path in dry runs.
Verify the failing runtime boundary before expanding engine coverage.

## Scope

Leave MQTT source, existing plans, completed work and Git history alone.
Keep the documented snapshot semantics of `ctx` and literal semantics of
`edit`. This fix does not redesign commit recovery after a Git failure
or change which specs require review.
