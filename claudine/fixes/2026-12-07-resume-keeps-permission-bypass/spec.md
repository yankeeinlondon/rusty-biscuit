---
kind: fix
created: 2026-12-07
status: draft-spec
area: claudine
owner: Ken Snyder <ken@ken.net>
packages:
    - claudine
    - claudine-cli
needs-rulings: false
reviewed: false
review-iterations: 0
implemented: false
related:
    - 2026-12-05-event-templates-own-their-messages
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

# A resumed session keeps its permission bypass

## Why this matters

A long agent run sometimes stops on a provider failure that has nothing to do
with the work. The case that prompted this fix: 31 minutes and $7.24 into a
repair, Claude's API answered `529 Overloaded` and the run exited.

The right recovery is `resume`: continue the same session, with everything
the agent had read and done, once the provider answers again. Today that
recovery cannot be used for unattended work, for the three reasons below.
The shipped prompts use a delayed `retry` instead, which starts a fresh
session and pays for the lost context again.

## Defect 1: a resumed attempt loses the permission bypass

A document run with `--yolo` or `yolo: true` launches its provider with the
provider's permission bypass. When a lifecycle `resume` continues that
session, the bypass is gone. The agent is refused the first tool that needs
permission, cannot ask anyone, and ends its turn.

### Reproduction

`./reproduction/resume.md` asks the agent to choose a number, wait, and then
write the number to a file. A 30-second `timeout` interrupts the wait, and the
`failure` event resumes the session.

```sh
cd reproduction && claudine compose resume.md --yolo
```

This launches a real Claude session on a small model. Observed on the
`claudine` binary installed on 2026-12-05:

```text
- Claude session ID 75f9b3f2-48c · claude-haiku-5-5
My number is 48213.
⤫ wall-clock budget exceeded after 30s
ℹ resuming the same session after timeout.wall_clock
⚠ lifecycle resume: resuming session (attempt 2)
- Claude session ID 75f9b3f2-48c · claude-haiku-5-5
🔧 → Write(out.txt)
ℹ claude/system/permission_denied · Claude requested permissions to write to
  …/out.txt, but you haven't granted it yet.
```

The session is the same and the agent remembers its number, so the resume
itself works. The write is refused, `out.txt` is never created, and the run
exits `0`. The same document with the wait removed, and so no resume, writes
the file.

### Cause

`assemble_resume_args` in `claudine/cli/src/commands/wrap/resume.rs` builds
the resumed launch from the provider's resume entrypoint (for Claude,
`claude -r <session> --print`), the caller's forwarded provider arguments,
and an allowlist of flags copied from the first launch. The allowlist holds
output and transport flags only (`--json`, `--verbose`, `--output-format`,
`--format`, `--output-last-message`, `--log-level`, `--mode`, `--print-logs`,
`--approve`, `--no-approve`). The function's comment says it carries "the
transport and safety flags Claudine injected", but no permission flag is on
the list: neither Claude's `--dangerously-skip-permissions` nor Codex's
`--dangerously-bypass-approvals-and-sandbox`.

Only the Claude case was run. Codex goes through the same function, so the
same loss is expected there and must be confirmed.

### Why exit `0` makes it worse

The resumed agent ends its turn normally after the refusal, so the document's
`success` event fires. In a sequence the next task then runs as if the work
were done. In the review/fix cycle, that would be a review of code the
repair never changed.

## Defect 2: `resume` cannot wait before it continues

`retry` accepts `delay` and `backoff`. `resume` accepts only `message` and
`max_attempts`. A resume fired by an overloaded provider therefore continues
at once, into the same overload.

```yaml
failure:
    - when: "err.disposition == 'transient'"
      then:
          - resume:
                message: "The provider failed temporarily. Continue where you left off."
                max_attempts: 3
                delay: "2m"            # not accepted today
                backoff: exponential   # not accepted today
```

## Defect 3: a sequence cannot tell why its task failed

When a `compose:` or `prompt:` task fails, the task's own document sees the
real failure, and the sequence that holds the task sees only that the prompt
exited.

### Reproduction

```sh
cd reproduction && claudine sequence sequence.yaml --yolo
```

This also launches a real Claude session. Observed on the 2026-12-05 binary:

```text
ℹ task failure: code=timeout.wall_clock disposition=transient
ℹ sequence failure: code=composition.failed disposition=correctable cause=
```

On current source the sequence's code is `agent/exited`
(`SequenceTaskPromptFailed`), which carries the task, the document, and the
exit code, and still no cause.

### Consequence

A sequence's `failure` event cannot recover from a temporary provider failure
without also retrying every other kind of failure, including the ones a
document raises on purpose with `error`. The recovery has to be repeated in
each prompt document instead of written once on the sequence that runs them.
That is why `prompts/_implement/implement-plan.md`,
`prompts/_implement/implement-suggestions.md`,
`prompts/_reviews/feature-review.md`, `prompts/_fix/handler.md`, and
`prompts/_implement/summarize.md` each carry the same `failure` item, and
`prompts/fix.yaml` and `prompts/implement.yaml` carry none.

## The fix

### 1. A resumed attempt launches with the settings of the attempt it continues

- The permission bypass is carried into the resumed launch for every provider
  that has one and supports resume.
- Carry it from the launch plan of the refreshed document, not by adding flag
  names to the allowlist, so that the resumed launch and a fresh launch of
  the same document cannot disagree. `resume` already refuses to continue
  when a launch setting changed between attempts
  (`lifecycle/not-allowed/resume`); confirm that `yolo` is one of the
  settings it compares, and add it if it is not.
- Audit every other setting the first launch receives and decide, for each
  provider, whether a resumed session keeps it by itself or must be given it
  again: the model, the settings file, the system prompt, the MCP
  configuration, and the allowed and disallowed tool lists. Record the result
  per provider in the implementation log and in the docs. A setting that is
  lost and cannot be given again is a refusal with a registered code, never a
  silent difference.
- Correct the comment on `assemble_resume_args` to say what the function
  carries.

### 2. `resume` accepts `delay` and `backoff`

- Same names, value syntax, defaults, and meaning as on `retry`: `delay` is a
  duration such as `"30s"`, `backoff` is `fixed` or `exponential`.
- The wait happens before the session is continued, and Ctrl-C during the
  wait cancels the run as it does for `retry`.
- The DMLS completion and validation of `resume` parameters include them.

### 3. A failed task tells its sequence why

- The failure a sequence receives for a failed `compose:` or `prompt:` task
  carries the task document's own failure as `err.cause`, with its code,
  disposition, and detail.
- The sequence's own code stays `agent/exited`, so existing handlers keep
  matching.
- This is enough to write the recovery once:

    ```yaml
    failure:
        - when: "err.code == 'agent/exited' && err.cause.disposition == 'transient'"
          then:
              - retry: { max_attempts: 3, delay: "2m", backoff: exponential }
    ```

- When the task's document handled the failure itself and still failed (its
  retries ran out), the cause is the last failure it saw.

### Boundaries

- `retry` is unchanged.
- No new way to resume a container: a sequence or group still has no session.
- The five prompts keep their `retry` until this is implemented. Changing
  them to `resume`, and moving the recovery onto the two sequences, is done by
  the author after the first real recovery succeeds, not by this fix.
- How the errors named here are worded and coded is owned by
  `2026-12-05-event-templates-own-their-messages`. Start from a binary built
  after it and confirm each observation above before changing code.

### Documentation

- `claudine/docs/topics/flow-control/flow-control.md`: the `resume` parameter
  table gains `delay` and `backoff`, with an example for a temporary provider
  failure.
- `claudine/docs/topics/flow-control/flow-control-reference.md`: "What
  survives a retry or resume" states which launch settings a resumed session
  keeps, per provider.
- `claudine/docs/topics/flow-control/sequences.md`: the section on a failed
  task shows `err.cause` and the handler above.
- The `use-claudine` caller skill, where it describes `resume` and sequence
  failures, then `just publish-skills`.

## Acceptance criteria

1. `claudine compose resume.md --yolo` in `./reproduction/` ends with
   `out.txt` holding the number the agent stated in its first attempt.
2. A test for each provider that supports resume and has a permission bypass
   asserts that the resumed launch's arguments or environment carry the
   bypass when the first launch did, and do not when it did not. These tests
   launch no provider.
3. One L2 or L3 test per provider used by the shipped prompts (Claude and
   Codex) runs a resumed session that must use a tool needing permission, and
   asserts the tool ran. It is gated like the existing provider tests.
4. The implementation log lists, per provider, each launch setting and
   whether a resumed session keeps it, with the test that shows it.
5. `resume` with `delay: "2s"` waits before continuing, `backoff:
   exponential` doubles the wait on the second resume, and an invalid
   `delay` is refused before the provider launches with the code `retry`
   uses for the same mistake.
6. `claudine sequence sequence.yaml --yolo` in `./reproduction/` prints a
   sequence failure whose `err.cause.disposition` is `transient` and whose
   `err.cause.code` is the task's own code.
7. A library test shows that a task failing on an `error` action its document
   raised gives its sequence a cause that is not `transient`, so the handler
   in "A failed task tells its sequence why" does not retry it.
8. The three `docs/` pages and the caller skill are updated, and
   `just test` and `just lint` pass in `claudine/`.
