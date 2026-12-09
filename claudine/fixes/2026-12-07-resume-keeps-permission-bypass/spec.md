---
kind: fix
created: 2026-12-07
status: finalized-spec
area: claudine
owner: Ken Snyder <ken@ken.net>
packages:
    - claudine
    - claudine-cli
    - darkmatter
    - darkmatter-lsp
needs-rulings: false
reviewed: true
reviewed-by: codex/gpt-6.2-sol
reviewed-on: 2026-12-07
review-iterations: 2
implemented: true
implemented-by: claude/opus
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
open-rulings: []
ready: true
human-review: false
---

# A resumed session keeps its permission bypass

## Why this matters

A long agent run can stop while useful work is still in progress. In the run
that prompted this fix, Claude's API returned `529 Overloaded` 31 minutes and
$7.24 into a repair, and the run exited.

When the provider has opened a session, `resume` can continue it with the
context the agent has already gathered. Unattended recovery needs the same
permissions and a chance for the provider to recover before the next request.
The shipped prompts currently use a delayed `retry`, which starts a new
session and requires the agent to gather context again. A sequence also needs
the task's failure classification to decide whether rerunning work is safe.

## Defect 1: a resumed attempt loses the permission bypass

In the reported Claude run, Claudine applied the permission bypass requested
by `--yolo` or `yolo: true` when it opened the session. The `resume` launch
lost that bypass. The provider refused the agent's write, and the turn ended
without creating the file.

### Reproduction

[The resume reproduction](./reproduction/resume.md) asks the agent to choose
a number, wait, and then write the number to a file. A 30-second `timeout`
interrupts the wait, and the `failure` event resumes the session. Copy the
`reproduction` folder into a scratch directory with no existing `out.txt`.
Run the following command from that scratch directory.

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

The `claudine-cli` package assembles the resumed process's arguments from the
provider's resume command, the arguments the caller forwarded to the provider,
and selected flags from the refreshed launch plan. That selection carries
output, transport, and Pi trust settings. It drops the permission flags that
the fresh launch plan supplied for Claude and Codex. The compatibility check
already compares the effective permission mode. It can therefore approve the
resume even though the resumed process receives different permissions. The
comment describing which flags are copied should reflect the resulting
contract. [Resume argument assembly](claudine/cli/src/commands/wrap/resume.rs),
[session compatibility check](claudine/cli/src/commands/wrap/harness_orch/session_key.rs).

The transcript confirms the Claude case. Codex shares this argument assembly
path, so check its actual resume launch and verify its behavior with a real
session as well.

### Why exit `0` makes it worse

The resumed agent ended its turn normally after the refusal, so the document's
`success` event fired. In a sequence the next task can then run before the
expected work is done. Keep the existing run verdict rules. When a document
requires a file or other observable result, it can check for that result in
`success` and raise `error` if it is missing. The permission regression test
must verify the write itself. [Checking required results in `success`](claudine/docs/topics/flow-control/flow-control.md#error).

## Defect 2: `resume` cannot wait before it continues

`retry` accepts `delay` and `backoff`. `resume` has no matching pacing
parameters. If an overloaded provider already opened a session, a recovery
handler can resume it immediately but cannot ask Claudine to wait first.

## Defect 3: a sequence cannot tell why its task failed

When a prompt document's provider attempt fails and returns an exit status,
the document can see a classified failure such as a timeout. Its enclosing
sequence sees only that the task exited unsuccessfully. Errors the document
raises and returns as typed errors already reach the sequence with their own
classification.

### Reproduction

[The sequence reproduction](./reproduction/sequence.yaml) runs a prompt that
times out. Each `failure` handler logs the classification it receives.

```sh
cd reproduction && claudine sequence sequence.yaml --yolo
```

This also launches a real Claude session. Observed on the 2026-12-05 binary:

```text
ℹ task failure: code=timeout.wall_clock disposition=transient
ℹ sequence failure: code=composition.failed disposition=correctable cause=
```

In the source under review, the timeout is `session/timed-out/wall-clock`.
The sequence receives `agent/exited` with the task, document, and exit code,
but the timeout occurrence is lost at that boundary.

### Consequence

A sequence's `failure` handler cannot distinguish a temporary exit from other
exits reported under the same code. Task-local recovery can already make that
distinction, which is why `prompts/_implement/implement-plan.md`,
`prompts/_implement/implement-suggestions.md`,
`prompts/_reviews/feature-review.md`, `prompts/_fix/handler.md`, and
`prompts/_implement/summarize.md` each carry the same `failure` item, and
`prompts/fix.yaml` and `prompts/implement.yaml` carry no corresponding
container recovery. Task-local `resume` also preserves the task's session,
which matters when earlier steps have already made changes.

## The fix

### 1. A resumed launch preserves the session's permission mode

Use the refreshed document's resolved launch plan for both the compatibility
check and the resumed launch. Preserve the permission mode the provider
actually received when the session opened, including any applicable write
grant. `--yolo` and `yolo: true` request a mode. The provider and launch mode
determine whether the request produces a bypass and how it is delivered.
Reuse that decision for each resume command, including settings delivered
through the environment. An ordinary launch must resume with ordinary
permissions. An unchanged request that the provider could never honor must
follow the same provider behavior on resume as on the first launch.

Keep the existing compatibility check against the session opener. For
example, if an edit to `yolo:` changes the effective mode, report
`lifecycle/not-allowed/resume` with `permission_mode` in `err.detail.changed`
before a second provider process starts. Use the same failure and cleanup
path as other launch-setting mismatches.

Have each provider specify which settings its session retains and which its
resume command needs again. Audit the settings Claudine supplies for providers
that support resume, including model, provider settings, system prompt,
external tool servers configured through MCP, tool restrictions, trust, and
output and transport settings. Keep the provider's resume command and the
follow-up message in their existing roles. Preserve the caller's forwarded
arguments once, in their authored order, with the existing checks for that
provider's resume command. Keep the captured document environment and
invocation inputs, such as the composed system prompt. Rereading the document
continues to pick up edits to its lifecycle. The implementation log records
the evidence for each applicable setting, including where the provider
itself retains the value.

If a provider is known to lose a required launch setting and its resume
command cannot carry an equivalent, refuse before spawn. Register
`lifecycle/not-allowed/resume-setting` with `err.detail.provider` and a list
of affected setting names in `err.detail.settings`. Keep values out of the
diagnostic and point the author to `retry` for a fresh session. A changed
setting still uses `lifecycle/not-allowed/resume`.

> **Reader note.** Copying the entire fresh command could resend a system
> prompt the session already retains or pass an option the resume command
> rejects. Provider-specific delivery preserves the effective settings while
> keeping the existing rules for forwarded arguments and session refresh.

### 2. `resume` accepts `delay` and `backoff`

- Add optional `delay` and `backoff` to the long form in Darkmatter's shared
  lifecycle grammar. Omitted `delay` means no wait. The default `fixed`
  backoff waits the same duration each time. `exponential` doubles it for
  each successive resume of that session, so `delay: "2s"` gives waits of
  2, 4, and 8 seconds. Use the existing duration syntax and backoff
  arithmetic. Keep the short-form message and the existing attempt budget.
- Validate a literal delay during document preparation and a computed delay
  when its handler evaluates. A present delay must be a positive duration
  that fits the runtime's duration type. Register
  `lifecycle/invalid-value/duration` for malformed or out-of-range duration
  strings, with the authored property path and event in `err.detail`. The
  existing parameter checks handle wrong types and unknown `backoff` values.
  An invalid value starts no resume and spends no resume attempt.
- Apply the same validation to the `delay` of `retry`, with the same code and
  detail. An invalid value starts no retry and spends no retry attempt. One
  parameter has one rule on both directives.
- Check resume eligibility before waiting. An exhausted budget, an absent
  session, or an unsupported provider takes its existing outcome immediately.
  Wait before rereading the document and starting the next attempt. Use the
  invocation's cancellation path for Ctrl-C and for cancellation from a
  parent container. Cancellation during the wait prevents the next `start`
  and provider launch. Run cancellation cleanup without repeating a
  `finalize` that already fired.
- Verify that a recognized Claude overload with a session ID reaches
  `failure` as `transient`, even if the CLI exits zero. Carry the existing
  `system/network` classification and `provider_overloaded` reason through
  if the launch path drops them. An overload without a session ID can use
  `retry` to open a fresh session.
- The Darkmatter language server (DMLS) offers both options and the legal
  backoff values, flags invalid literals at the authored parameter, and
  recognizes the registered refusal codes and their declared detail fields.

> **Reader note.** `retry` currently treats a malformed duration string as
> no wait, so `delay: "2 mins"` retries at once. A typo in unattended recovery
> then sends another request into the same provider outage immediately. Both
> directives reject it. This changes `retry`: a document with a malformed
> `retry` delay now fails preparation. No prompt under `prompts/` has one;
> each `delay` there is `"2m"`.

For a document recovering an already opened session, this handler waits 2
minutes on the first overload, then 4 and 8 minutes if the overload recurs.

```yaml
failure:
    - when: >-
          err.type == 'system' && err.subtype == 'network'
          && err.detail.reason == 'provider_overloaded'
      then:
          - resume:
                message: "The provider was overloaded. Continue where you left off."
                max_attempts: 3
                delay: "2m"
                backoff: exponential
```

### 3. A failed task tells its sequence why

- For a task that actually runs a prompt document and reports an unsuccessful
  exit, preserve the existing outer `agent/exited` event with its task,
  document, and exit code. If the document recorded a classified failure,
  attach that occurrence as the immediate `err.cause`. Carry it with the
  task outcome for direct and inline prompt documents, including a `prompt:`
  alias and the final document after a `proxy` handoff.
- Use the event that determined the final failed outcome after document-local
  recovery. For example, if a retry after a timeout ends with an authorization
  error, the sequence sees the authorization error as the cause. Keep its
  code, disposition, typed detail, and other available event fields. The
  public `err.cause` holds one level. A plain exit with no classified cause
  leaves it absent, and a successful recovery or cancellation produces no
  failed-exit wrapper. Use the same occurrence in lifecycle handlers and
  reports so the child error is not printed again when forwarded.
- Errors already propagated with a typed identity keep that identity at
  `err.code`, with task context in `err.trail`. This includes preparation
  and launch errors and an authored lifecycle `error`. Wrapping those in
  `agent/exited` would break handlers that already match their code.
  [Claudine's error propagation contract](claudine/docs/topics/error-architecture.md).

A sequence can retry its current attempt for a temporary provider exit if
the earlier tasks are safe to run again. A retry may repeat work by tasks
that already succeeded, and disk writes and external effects survive the
restart. Keep `resume` in the prompt document when recovery should continue
only that task's session. [Sequence retry behavior](claudine/docs/topics/flow-control/sequences.md#container-lifecycle-and-recovery).

```yaml
failure:
    - when: "err.code == 'agent/exited' && err.cause && err.cause.disposition == 'transient'"
      then:
          - retry: { max_attempts: 3, delay: "2m", backoff: exponential }
```

### Boundaries

- Apart from rejecting an invalid `delay`, `retry` behaves as it does today,
  and container restart scope is unchanged. A sequence or group can retry
  its own attempt. A provider session belongs to the prompt document that
  opened it.
- Leave the shipped prompts and sequences as written for this fix. After
  verifying real recovery, the author can move individual prompts to
  `resume` and decide which sequences are safe to retry as a whole.
- Use the registered codes and message templates in
  `2026-12-05-event-templates-own-their-messages` as the implementation
  baseline. Confirm the current failure paths against a binary built from
  that baseline. The historical transcripts show the symptoms and use the
  codes the older binary printed.

### Documentation

- Add `delay`, `backoff`, and the temporary failure example to
  [Flow Control](claudine/docs/topics/flow-control/flow-control.md), and state
  under both `retry` and `resume` that an invalid `delay` is refused. Describe
  the wait and cancellation order in the
  [Flow Control Reference](claudine/docs/topics/flow-control/flow-control-reference.md).
- Update the [composition re-entry contract](claudine/docs/topics/composition.md)
  with the verified provider behavior and link to it from the resume
  reference. Include an example of handling a resume refusal with `retry`.
- Show the guarded cause-based handler and replay behavior in
  [Sequences](claudine/docs/topics/flow-control/sequences.md). Update
  [Error Architecture](claudine/docs/topics/error-architecture.md) to explain
  the exit-status wrapper and which errors keep their outer identity.
- Register the new error templates in Darkmatter's catalog and document
  their detail in [User Events](darkmatter/docs/errors/user-events.md).
  Update the shared [lifecycle recovery rules](darkmatter/docs/topics/lifecycle/error-handling.md)
  where they describe re-entry timing.
- Link the public behavior from the Claudine README. Update the repo skill
  where it describes the changed launch and error contracts and the
  `use-claudine` caller skill where it describes resume and sequence
  failures. Run `just publish-skills` in `claudine/`.

## Acceptance criteria

1. Provider-free launch tests exercise the final arguments or environment
   for each resumable provider that supports a bypass. Cover the effective
   bypass, ordinary permissions, both sources of the bypass request, and
   mode-specific support where applicable. A changed effective permission
   mode still refuses with `permission_mode` in `err.detail.changed`. A
   provider that cannot carry a required setting reports the registered
   refusal, with no resumed launch. Existing forwarded argument behavior
   remains covered.
2. One opt-in live check per provider, Claude and Codex, through Claudine's
   `just test-real` tier verifies that the same session can perform a write
   requiring permission after `resume`. Use an isolated workspace. The
   Claude check can use the reproduction's assertion that `out.txt` contains
   the number stated before the timeout. Assert the result on disk and session
   continuity. Record the provider versions and results in the implementation
   log alongside the evidence for the launch-setting audit. The routine suite
   uses provider-free fixtures.
3. Deterministic tests verify the no-wait default, a fixed delay, exponential
   waits of 2, 4, and 8 seconds, and no wait or launch after the budget is
   exhausted. A malformed literal fails preparation and a malformed computed
   delay fails the recovery, both with `lifecycle/invalid-value/duration`.
   The same two cases are covered for `retry`, which starts no new attempt
   and keeps its budget.
   Exercise cancellation during the wait without real multi-second sleeps.
   Check that it starts no new attempt and cleanup runs once.
4. A provider-free Claude overload fixture with a known session ID exercises
   the recovery path and observes a scheduled delay and the same session ID on
   the next launch. This verifies the motivating failure independently of
   whether a real provider is overloaded during the live check.
5. A provider-free sequence run exercises the timeout reproduction and sees
   `err.code == 'agent/exited'`,
   `err.cause.code == 'session/timed-out/wall-clock'`, and
   `err.cause.disposition == 'transient'`. Cover the final failed outcome
   after local recovery or handoff, an exit with no cause, a recovered success,
   and cancellation. An authored `error` keeps its own classification and
   does not trigger the example retry. Verify that the document failure is
   not printed twice.
6. Language-server tests cover completion and validation of the new resume
   options, the new codes and detail, and narrowing a cause independently
   of the outer failure. Update the docs and skills above and run `just test`
   and `just lint` in the `claudine` and `darkmatter` package areas.