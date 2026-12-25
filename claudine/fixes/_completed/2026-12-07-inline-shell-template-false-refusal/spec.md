---
kind: fix
created: 2026-12-07
status: finalized-spec
area: claudine
owner: Ken Snyder <ken@ken.net>
packages:
    - claudine
    - claudine-cli
needs-rulings: false
reviewed: true
reviewed-by: codex/gpt-6.2-sol
reviewed-on: 2026-12-06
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
ready: true
human-review: false
---

# An unchanged inline shell template is refused as new

## The defect

A sequence refuses to run a shell command that was approved before the run
started, and reports that the command "first appeared after sequence approval
closed". Nothing in the source changed between approval and the refusal.

Claudine approves shell commands before the first task. When a nested
sequence starts, Claudine rereads its source and checks any commands it finds
against the approvals already granted. This prevents a file edited during
the run from introducing an unapproved command. [Claudine pre-flight checks](claudine/docs/topics/pre-flight-checks.md#sequence-execution)

In the reproduction, a later task references a sequence file containing an
inline `sequence:` list. A shell command in that list reads a property that
the referenced file declares as `file`. Claudine refuses the unchanged
command. Moving the referenced sequence to the first position avoids the
refusal under `--yolo`. Skipping the earlier task leaves the refusal in place.

### Reproduction

The files are in `./reproduction/`. Save the root sequence as `root.yaml`.

```yaml
kind: sequence
$schema:
    input: file(required) -> any existing file
sequence:
    - name: first
      shell: "echo first"
    - name: nested
      sequence: ./nested.yaml
```

Save the referenced sequence as `nested.yaml`.

```yaml
kind: sequence
$schema:
    input: file(required) -> any existing file
sequence:
    - name: inline
      sequence:
          - name: inner
            shell: "echo inner {{ input }}"
```

Run it from that directory:

```sh
claudine sequence root.yaml input=input.md --yolo
```

The December 5 build runs the first task and fails the second (exit `1`).

```text
⤫ step 2/2 failed: shell command echo inner {{ input }} in step 2 (nested) →
  step 1 (inline) could not be prepared: nested source introduced a template
  after sequence approval closed
```

The Linux worktree binary also exits `1` after running `first`. It reports
`shell/failed` and says that the inner command first appeared after
sequence approval closed. After the fix, both tasks run, the output contains
`first` and `inner <absolute path of input.md>`, and the exit code is `0`.

With `--dry-run --json`, the worktree binary reports `success`, with zero
errors or warnings and two informational findings that the commands were
never run. A dry run checks the starting inputs and source and leaves live
shell execution and later source edits to the real run.

### What changes the outcome

Each row changes one thing in the reproduction. All were run with the
`claudine` binary installed on 2026-12-05.

| Change | Result |
| --- | --- |
| none | refused |
| `input` given as an absolute path | refused |
| the `first` task also interpolates `input` | refused |
| `nested.yaml` is referenced through one more sequence file | refused |
| the `first` task is removed | runs |
| the `first` task is moved after `nested` | runs |
| `input` is declared `string(required)` | runs |
| `inner` is a direct task of `nested.yaml`, not in an inline list | runs |
| the inline list is in `root.yaml` itself | runs |
| the inner command has no placeholder | runs |

The original investigation also tried adding a loop, a guard, a `set`
action, and an isolated property without changing the observed outcome.
The inline review confirmed these additional cases with the Linux worktree
binary.

| Change | Result |
| --- | --- |
| skip the first task with `when: "false"` | refused |
| make the first task a `side_effect` that sets an unrelated value | refused |
| move the inner command to the inline sequence's `success:` event and leave its task list empty | refused |
| put the inner command in an inline `group:` in the referenced file instead | runs |
| declare `input` as `file` only in the root and `string` in the referenced file | runs |
| declare `input` as `string` in the root and `file` in the referenced file | refused |
| replace `--yolo` with an exact rule for `echo first` and a broad `string` template rule for the inner command | approves before the run, then refuses the inner command |
| use a typed `file` template rule for the inner command with the same exact rule | refuses in pre-flight before the first task |

### How it was found

The failure first appeared in a test copy of `prompts/implement.yaml`,
`prompts/fix.yaml`, and `prompts/_fix/cycle.yaml`. Each `compose:` task was
replaced by a shell command that interpolated `spec`. The shell command in
the inline `rulings` sequence failed. The shipped version uses a
`compose:` task there and runs without this shell approval check.

## Why the two checks disagree

A template approval records the command's structure and the type of each
placeholder. In the Claudine library, [`owner_schema`](claudine/lib/src/composition/sequence/preflight/mod.rs#L3812)
supplies declarations for those placeholders. It only returns a schema when
the document that owns the command is also the file where the current scan
started. The upfront scan starts at `root.yaml`, so it records the inner
command with the fallback type `string`. The outer container's reread also
starts at `root.yaml`. When the inline container itself starts, its reread
starts at `nested.yaml`, where the same placeholder is typed as `file`.
The debugger confirmed that the initial scan and outer reread took the
fallback path and the inline container's reread loaded the schema.

The Claudine library's [`verify_nested_graph`](claudine/lib/src/composition/sequence/task/sequence.rs#L638)
checks that the authored text was seen and that the recorded approval covers
the reread candidate. The unchanged text passes the first check. The later
task can use only a shape approval, and a shape recorded with `string` is a
different entry in the run's approval set from the shape with `file`. A
saved `string` rule can cover either shape when approval is granted, but the
run records the specific shape it approved. First-position tasks with known
inputs can also be approved for their resolved command text, which explains
why moving the reference to the first position can make this example run.
[Sequence shell approval rules](claudine/docs/topics/pre-flight-checks.md#sequence-execution)

## Design

- Use the same schema lookup for shell commands in initial discovery,
  dry-run analysis, and reread. Type a command using the schema of the
  sequence document that owns it, including commands in its inline lists
  and lifecycle events. Use that scope for any guard that narrows the
  placeholder's type. Follow the owner's schema references from their
  established resolution context. An inline container's `$schema` still
  checks admission, and shell typing uses the surrounding document's
  schema. A referenced list that supplies rows as data follows the existing
  list rules. Moving an inline list to a referenced file with the same
  governing schema and inputs preserves its approval behavior.
- Keep the existing caller-to-child value rules. A child starts with its
  own frontmatter and receives the parent's state subject to schema
  isolation. File values keep their existing origin and preparation rules.
  Resolve the template's values at the existing execution boundary and
  apply the same shape validation and filled-command checks.
- Keep the authored-text and approval checks on the reread. Reuse parsed
  declarations within the existing freshness rules, and consult the current
  declaration when the document or a schema it depends on changes. Preserve
  the frozen list and order of tasks. At this check, refuse a template first
  seen on reread, or a command with no recorded approval for an eligible
  execution mode, before dispatching the container's `start` event or
  children. An edit that adds a task using an existing approval still
  cannot add work to the frozen list.
- Preserve the static distinction between first and later positions even if
  tasks are skipped or retried. Keep exact approvals tied to the resolved
  text they covered, and keep template approvals tied to the specific
  shapes recorded before the run. Keep the built-in blacklist and
  exclusions, including under `--yolo`. Keep the existing registered
  `shell/failed` with `err.detail.reason == 'approval_closed'` for genuinely
  unapproved commands found by the reread. Keep the existing message
  template and the dry run's passive behavior.

> **Reader's note.** The draft proposed correcting the comparison after
> investigating a possible change in the file path. The reproduced behavior
> points to inconsistent schema lookup. Correcting the lookup gives the
> approval and the reread the same input without weakening what counts as
> approval. An existing broad `string` rule still covers the command at
> pre-flight and now records the declared `file` shape. A typed `file` rule
> can now cover the command directly. Keep saved rules as written.

Either of these rules approves the inner command after the fix.

```text
template echo inner {{ string }}
template echo inner {{ file }}
```

Use the existing parsing and schema reuse within a scan or invocation where
freshness permits. This correction requires no performance spike. Avoid
introducing a schema read or parse per shell site.

### Documentation

Update the sequence approval section of the [Claudine pre-flight guide](claudine/docs/topics/pre-flight-checks.md#sequence-execution)
with an inline example in a referenced sequence and the corresponding typed
rule. Describe the schema used by the placeholder and the continued support
for a broad rule. Update code comments and the Claudine repo skill where they
describe schema lookup. Leave the public error contract and shipped sequence
prompts as they are.

## Acceptance criteria

1. `claudine sequence root.yaml input=input.md --yolo`, run in
   `./reproduction/`, exits `0` and prints `first` and
   `inner <absolute path of input.md>`.
2. An in-process Claudine library regression compares the initial and reread
   candidates for the same source. Assert the declared `file` type and the
   same authorized shape at both points. Cover the skipped predecessor,
   the inline lifecycle shell, and the group control at this boundary.
   Check that an inline list and the equivalent referenced list with the
   same governing schema have the same approval behavior.
3. A cross-platform CLI regression runs the two-file sequence with
   Claudine CLI's [`CliProcessFixture`](claudine/cli/tests/common/mod.rs),
   which gives the subprocess an isolated workspace. Replace `echo`
   with the fixture's native argument recorder. Assert exit `0`
   and that the recorder received the first invocation followed by the
   inner invocation with the resolved file path as one argument. Cover a
   saved `file` rule without `--yolo`. At the cheapest test boundary,
   also prove that a broad `string` rule covers the same command and an
   exact-only rule for its current text cannot cover the later task.
   Use the worktree build to confirm the representative regressions fail
   before the correction and pass after it.
4. In a library regression, let the first task finish after editing the
   referenced source. Prove that a newly authored template is refused,
   and that unchanged authored text with a schema edit that produces an
   unapproved shape is also refused. In each case, assert
   `err.code == 'shell/failed'`, `err.detail.reason == 'approval_closed'`,
   and that the inner command never reaches the runner. Keep the existing
   refusal tests for new commands, templates, and prompt targets, and the
   tests that keep task order and membership frozen.
5. The dry run remains successful and executes no commands for the valid
   example. Verify that its shell analysis uses the same declared type as
   the live pre-flight check.
6. Record the confirmed cause and the before-and-after evidence in the
   implementation log. Run `just test` and `just lint` in `claudine/`.