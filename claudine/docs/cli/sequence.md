---
kind: canonical-documentation
blast_radius:
  - claudine/cli/src/commands/sequence.rs
  - claudine/cli/src/commands/compose/mod.rs
  - claudine/cli/src/commands/compose/setters.rs
  - claudine/cli/src/commands/wrap/sequence/
  - claudine/cli/src/commands/wrap/selection_ui.rs
  - claudine/lib/src/composition/sequence/
  - claudine/cli/src/commands/document_check/
---
# Claudine's `sequence` command

`claudine sequence` runs the action of a Markdown document once for each
state row. A YAML or JSON-family sequence dispatches its tasks in order,
including prompt documents, commands, and groups. Data files can hold a
root `sequence:` mapping entry or a bare array of rows. For JSONL and NDJSON,
each non-empty line supplies one row. Later steps can read earlier outputs.

Use this page for invocation and flags. The
[Sequences guide](claudine/docs/topics/flow-control/sequences.md) covers
state sources, YAML calls, and `seq.outputs`.

## Usage

```bash
claudine sequence [flags] <file> [key=value ...]
```

Pass exactly **one file reference**. Any number of `key=value` setters can go
before or after it:

```bash
claudine sequence @research.md topic="async traits" retries=3
claudine sequence topic="async traits" @research.md
```

A command with setters but no file fails with `command/invalid-value` and
asks for a file reference. For example, `claudine sequence topic=rust` has
a setter and needs a document argument.

### Setters

- A token is a setter when the part before the first `=` starts with an ASCII
  letter or `_` and contains only letters, digits, `_`, or `-`. Anything else,
  such as `foo.bar=baz` or `./x=1`, is treated as the file reference.
- The value is parsed as JSON5, and falls back to a plain string when it
  doesn't parse: `retries=3` is a number, `tags=[a,b]` is a string, and
  `tags='["a","b"]'` is an array.
- `--set '{"key": "value"}'` sets several values at once. An inline setter
  wins over `--set` for the same key.
- A setter for a property the document types `file` is resolved from the
  directory you run the command in, and its value reads as the file's path
  from the repository root. Run from `sub/`, `spec=mod.md` reads as
  `sub/mod.md` in every step, and each task that receives `spec` opens that
  file, even when a file of the same name sits beside the task's document
  (rows a root `sequence:` reference names are the
  [known exception](../topics/flow-control/sequences.md#what-a-referenced-sequence-reads)).
  Shell commands receive that text, so a command that runs outside the
  repository root should use `{{ absolute(spec) }}`. See
  [Composition — Spelling and identity](../topics/composition.md#spelling-and-identity).
- Setters sit above the document's frontmatter and below runtime mutations.
  The read-only `seq` root carries the current row, neighbors, outputs, and
  run ID separately from frontmatter. See
  [Phase 2 — Just-in-time composition](../topics/flow-control/sequences.md#phase-2--just-in-time-composition)
  for the full order.

## The sequence file

Save a Markdown document with a prompt and a `sequence:` of state rows.

```markdown
---
agent: claude
sequence:
    - name: research
      topic: parsing
    - name: review
      topic: validation
---
Work on {{ seq.topic }}.
```

Use `sequence: ./roster.yaml` to read the rendered rows of a Darkmatter
`kind: list` file. An explicit selection such as
`./roster.yaml -> list` reads the rows as written. A reference to a whole
`kind: sequence` file or an unkinded `sequence:` wrapper keeps that file's
executable tasks.

Save a `.yaml` or `.yml` workflow when steps need different actions. The
following YAML sequence calls the Markdown file above as `./review.md`,
then runs a shell command.

```yaml
kind: sequence
sequence:
    - name: review
      sequence: ./review.md
    - name: check
      shell: just check
```

The Markdown child starts from its own frontmatter and inherits the caller's
values for every key it leaves unset, except keys the caller's schemas mark
`isolated`. Only the caller's schemas decide that; see the
[precedence diagram](../topics/flow-control/flow-control-reference.md#precedence).
An executable `prompt: ./review.md` can call it too. Whole list files
are refused at executable targets with `sequence/not-allowed`.
See [Sequences](../topics/flow-control/sequences.md) for source and task
options.

### A file with no `sequence`

A file without a `sequence` key is not a sequence, whatever else it holds.
`claudine sequence` refuses it after its `initialize` event and before any
task, with the code `sequence/missing` and `err.detail.reason`
`sequence_undefined`; `--dry-run` reports the same error and checks no
tasks. An empty list (`sequence: []`) is a sequence
with no steps and runs nothing successfully. An empty Markdown sequence
still needs an authored body, document-level `prompt:`, `prologue:`, or
`epilogue:`. To run a prompt document on its own, use `claudine compose`.

The refusal happens before `start`, so a `blocked` handler sees it:

```yaml
---
blocked:
    - when: "err.code == 'sequence/missing' && err.detail.reason == 'sequence_undefined'"
      say: "That file is a prompt, not a sequence."
---
```

### Inputs and step types

A sequence file's `$schema` describes the file itself, in YAML as in
Markdown: its required properties are inputs you supply as setters. `$state`
types each step, and `template:` fills every step:

```yaml
# colors.yaml
kind: sequence
$schema:
    reviewer: string(required) -> who signs off
$state:
    color: string(required)
template:
    desc: "{{ color }} for {{ reviewer }}"
sequence:
    - { name: blue, color: blue, shell: "echo {{ seq.desc }}" }
```

```sh
claudine sequence colors.yaml reviewer=ada
claudine sequence reviewer=ada colors.yaml   # the same run
```

Without `reviewer`, a terminal asks for it once, together with every other
missing input of the sequence's documents and steps; anything else fails
with one report listing them all and starts no step. A setter may not name
`$state` or `template`. See
[Sequences → Sequence documents](../topics/flow-control/sequences.md#sequence-documents-schema-state-and-template)
and [Requiring caller input](../topics/flow-control/sequences.md#requiring-caller-input).

## Choosing providers

Each prompt task or Markdown body step needs an agent. Claudine checks the
reachable tasks before starting the sequence. A sequence that only runs
shell commands and side effects needs no agent.

```mermaid
flowchart TD
    A["Read provider flag and setters"] --> B{Root source}
    B -->|Markdown| M["Flag defines root agent"]
    B -->|YAML or data| Y["Flag replaces default-values.agent"]
    M --> C["Fold caller inputs for each reachable prompt"]
    Y --> C
    C --> D{Agent after folding inputs?}
    D -->|Known| E["Check provider availability"]
    D -->|Depends on launch-time state| F["Resolve at task launch"]
    D -->|Missing| T{Terminal available and silent off?}
    T -->|Yes| R["Review and select a provider"]
    T -->|No| N["Report unresolved agent before any task starts"]
```

A task’s `with.agent` takes precedence over the prompt’s authored `agent`,
which takes precedence over the `agent` inherited from the sequence. A
caller's `agent=` setter outranks all three. A cleared or missing value can
use `default-values.agent`. See [task inputs](claudine/docs/topics/flow-control/sequences.md#task-inputs-with).

A task that relies on its own or an ancestor’s `initialize`, or an earlier
sequential `set: { agent: ... }`, reports
`agent/missing` with `detail.certain: false`. Claudine resolves the agent at
the task’s turn. A deferred file target without upstream agent evidence reports
the same uncertain warning. See
[Supplied selection inputs](#supplying-agent-and-model-from-the-command-line)
for how flags and setters affect this walk.

```yaml
# No document `agent`: every task names its own, so the run just starts.
sequence:
    - name: implement
      prompt: "@prompts/implement.md"
      with: { agent: codex }          # runs on Codex
    - name: review
      prompt: "@prompts/review.md"    # declares agent: opencode, so it runs on OpenCode
    - name: stage
      shell: git add .                # launches no provider, needs none
```

Each task falls into one of three classes:

| Class | When | What happens |
| :--- | :--- | :--- |
| **predicted** | its `agent` is known now | checked now; an unusable one fails the run, naming the task, the property, and the enclosing containers |
| **decided at launch** | its `agent` reads `seq.outputs`, `loop.*`, `group.*`, `current.*`, a key a lifecycle `set` writes (even one with no value before that write), or a `$( … )` | evaluated when the task is prepared; an unusable value fails that task before it spawns, after earlier tasks ran |
| **missing a provider** | no `agent` of its own: absent, or `null` in whichever layer decides it (a caller's `agent=[]` too) | an interactive terminal reviews the missing choice; a headless or `--silent` run fails |

Use `with: {agent: null}` to clear the defined agent for one call: the
prompt's own `agent` and the inherited one are both masked. Claudine then
checks that call's `default-values.agent` and any inherited fallback.
The same holds for a `sequence:` call: its `null` masks the called
document's own `agent` for every task inside it. An `agent` the sender
marks `isolated` in its `$schema` is withheld the same way. Inside a root
that runs a whole referenced file (`sequence: ./rows.yaml`) the root's
`agent` and `model` are inherited like any sender's, so a mask there is
never undone by reading the root's own frontmatter.
An empty string `""` is an invalid provider name, not an empty hint. A caller
setter `agent=null` clears the agent in every document the run reaches: it
outranks a task's `with: {agent: …}` and masks each document's own and
inherited `agent`, so only a declared fallback (`default-values.agent`) can
select a provider, and without one the task is missing a provider.
`agent=[]` is a value that names no provider, so every document reaches the
missing-provider gate.

`agent: []` in a task's prompt frontmatter or its `with:` is not an empty
hint: the [launch schema](../topics/schemas.md#when-the-schemas-apply) requires
an agent list to have at least one entry, so the run fails before any task
launches, naming where the list was written (`tasks[1].with.agent`, or
`agent` in the prompt file). A body step of a referenced sequence file whose
`agent` is `[]` fails the same way, naming that file, unless a caller's
`agent=` replaces it. A root sequence document's `agent: []` fails its own
schema check before any task launches. `model: []` is valid and means no model.

An empty `model` (`''`, `[]`, or `['']`) in a task's prompt still replaces
the model the task would inherit from the sequence: it names no model, so
the `MODEL` environment, the provider's configured model, or its default
decides, in the dry run's prediction and at launch alike. Only `model: null`
or no `model` takes the enclosing sequence's model.

A caller setter is the task's `agent` above any lifecycle `set`: with
`agent=null` or `agent=[]`, an `initialize` that writes `agent` (the root's
or the task document's own) cannot supply a provider, so the task is
missing a provider, and the dry run reports that rather than an agent
decided at launch.

A task naming a provider that isn't installed fails before any task
launches, even when its `when:` is false:

```text
task later (sequence[1])
  ■ Error: Agent Is Not Installed: goose (agent/not-installed)
  ┃ The `goose` provider is not installed: `goose` is not on `PATH`. Install
  ┃ it, or choose an installed provider.
  ┃
  ┃ The run fails before any task starts.
```

A hint that reads the provider it selects (`agent: "{{ env.AGENT }}"`, or
`env.MODEL` for `model`) is rejected the same way, unless something above it
decides that key. That includes a read through another value: with
`who: "{{ ctx.agent }}"` in the sequence, a task's
`with: { agent: "{{ who }}" }` is rejected before any task starts. Provider and model are decided separately:

| Hint | Made irrelevant by |
| :--- | :--- |
| `agent: "{{ env.AGENT }}"` (or `ctx.agent`) | `--claude`, `--provider claude`, or a caller's `agent=` |
| `model: "{{ env.MODEL }}"` (or `ctx.model`) | `--model`, a `MODEL` or provider-specific model variable (`CLAUDE_MODEL` for Claude), or a caller's `model=` |

So `claudine sequence seq.yaml --claude` runs a task whose prompt says
`agent: "{{ env.AGENT }}"` on Claude, and the prompt reads `claude` there.
A provider flag does not excuse a circular `model`.

An `agent` or `model` whose expression is simply wrong is rejected too,
under any flag, because the task's prompt still evaluates it when it
composes; so is an `agent: []`. Wherever it is written, a typo is not a
later value, so `with: { agent: "{{ no_such_function() }}" }` on the second
task stops the run before the first launches, naming `tasks[1].with.agent`.
A document hint reading a `with` entry that fails is located at that entry. Prediction runs no shell,
lifecycle event, or `prep` target, composes no prompt body, and refreshes no
model catalog.

A hint written as a plain value, with no `{{ … }}` and no `$( … )`, is
taken as written: `agent: codex` in any layer is predicted without
evaluating anything. Only a hint that reads another value is evaluated, and
only against what is known before the run: the prompt document's
frontmatter over the caller’s live values, under the task’s evaluated `with:`. A
plain value is still decided at launch when a lifecycle `set` writes that
key (unless the task's `with:` or a caller setter supplies it, since either
outranks the write), and a hint that reads a plain-text key a lifecycle `set` writes is
decided at launch too, whatever that key holds now. Provider and model
dependencies are checked independently.

```yaml
# prompts/review.md
pick: codex
agent: "{{ pick }}"   # decided at launch if any lifecycle `set` writes `pick`
model: big            # predicted as written
```

A hint is followed through every value it reads, in the place that value
is evaluated, however many derived values lie between it and the write. A
task's `with:` values read the enclosing sequence's properties, so here
the reader's `agent` is decided at launch: `choice` reads `mid`, which reads
`pick`, which the writer's `success` sets.

```yaml
# seq.yaml
pick: claude
mid: "{{ pick }}"
choice: "{{ mid }}"
sequence:
  - { name: writer, prompt: writes.md }   # success: [{ set: { pick: goose } }]
  - { name: reader, prompt: plain.md, with: { agent: "{{ choice }}" } }
```

A prompt that authors its own `choice` uses it when predicting
`agent: "{{ choice }}"`, because a document's own value beats the one it
inherits. A prompt hint that reads a `with:`
key (`agent: "{{ who }}"`
with `with: { who: "{{ choice }}" }`) follows that key into the sequence's
properties, where `with:` is evaluated.

A graph of only `shell:` and `side_effect:` tasks needs no
provider at all.

A top-level body step composes the invocation document and reads its
`agent`, even when that document references an entire task list in another
file. A called Markdown sequence uses the call’s folded values and
fallbacks for each body step. Each group leg resolves its own agent.

**The model** follows the [six selection tiers](../topics/composition.md#model-resolution).
For example, `default-values: {model: claude-opus-4-8}` supplies a
fallback to prompt tasks, and `with: {agent: codex, model: gpt-5}` pins
the model for one call. The environment is captured for each document.
A later task can see a file-backed environment change without changing
an earlier task's selection.

**What a step reports is what launched.** The step's status line names the
provider that spawned, and lists every attempt when a `retry` or `proxy`
switched provider:

```text
✓ step 1/2 succeeded (via Codex)
✓ step 2/2 succeeded (via Codex; attempts: Claude → Codex)
```

Execution statuses name a provider only for tasks that launched one.
A dry run separately reports its predicted provider and model.
In the prompt, `{{ env.AGENT }}` names the selected provider and
`{{ ctx.model }}` shows the selected model or `default`. Claudine
sets the child's `MODEL` when a model is forwarded. That holds for a task decided at launch too: its
document's frontmatter is evaluated first, the provider is chosen from it,
and only then does the body render. It holds when an earlier task rewrote the
prompt document to name another provider: the task launches on the fresh
`agent`, and its prompt says so.

```yaml
sequence:
  - name: pick
    shell: echo goose
  - name: run
    prompt: report.md              # body: "You are {{ env.AGENT }}."
    with: { agent: "{{ seq.outputs[0] }}" }
# Goose launches, with AGENT=goose, and reads "You are goose."
```

An `agent` or `model` that comes from a `$( … )` in the prompt's
frontmatter agrees too. The command runs once; its answer chooses the
provider and model after the frontmatter resolves and before the body
renders, and a retry of the task rereads the document under that choice.
A task's `with:` value that only looks like a command, such as
`model: "$(echo x)"`, is data: nothing runs it, and the body and the child
both receive it as written.

```markdown
---
agent: '$(echo goose)'
---
You are {{ env.AGENT }}.
```

The task above launches Goose, with `AGENT=goose`, and its prompt reads
"You are goose." A frontmatter value that itself reads `env.AGENT` resolves
before that command runs, so it sees the identity the rest of the
frontmatter names without the command's answer.

### The review screen

With `--silent`, an unresolved selection fails preflight. Otherwise the
screen opens only on a terminal, and only when some task is missing a
provider (or names a list with more than one installed provider). It shows
one row per provider-launching task, labeled with its root step's position
and its name:

| Task | Row |
| :--- | :--- |
| missing a provider | editable: a provider picker and a model picker |
| names its own provider | read-only, showing it |
| decided at launch | read-only, showing `decided at launch` |
| `shell`, `side_effect` | no row |

```yaml
sequence:
    - name: implement
      prompt: "@prompts/implement.md"   # row "1 implement", editable
    - name: stage
      shell: git add .                  # no row
    - name: review
      prompt: "@prompts/review.md"      # declares agent: codex: row "3 review" shows Codex, read-only
```

Before the screen opens, Claudine explains the first task left without a
provider when its own `agent` needs it: an unknown name, or a list with no
installed provider, is shown with the document that wrote it. That is the
task's own value after every call and setter is applied, never the root
document's `agent` when a call cleared it (`with: { agent: null }`).

A choice is stored for that one task, so two tasks with the same name in
different containers never share it. It is a fallback, not an `agent`: if
the task's document names an `agent` when it launches (a `proxy` target,
say), that wins.

- `Ctrl+S` accepts every row and starts the run.
- `Esc` or Ctrl+C leaves the screen, starts no task, and exits `130`.
- Shell commands are approved before the screen opens, and `--dry-run` never
  opens it; it reports each task the screen would ask about instead.

## Failures and exit codes

An unhandled failing step stops the run. The old `--fail-fast` flag and a
sequence document's `fail_fast:` key are rejected with a replacement hint.
Use `failure:` lifecycle handling for recovery; `fail_fast` belongs only to
group objects. Claudine no longer injects `CLAUDINE_FAIL_FAST` into a step.

The exit code is `0` when every executed step succeeded, `1` after an
unhandled failure, and `130` after Ctrl+C, including cancellation on the
provider review screen. A looping root sequence that ends through `break`
exits with that `break`'s `code` (default `0`); see
[Looping — Breaking out of a loop](../topics/flow-control/looping.md#breaking-out-of-a-loop). A preflight failure starts no step.

A run that stops at preflight (a missing `prompt:` or `sequence:` file, an
invalid group, a task without a usable provider, a missing input) prints the
same report a [dry run](#dry-run) prints, with every error and warning it can
prove at that point, instead of a single error block. The last line names
the error the run returned, unless an entry already says it:

```text
Sequence preflight found 2 errors and 0 warnings; no task ran

task one (sequence[0])
  ■ Error (parameters/missing)
  ┃ `topic` (string) is required and has no value; a non-interactive run fails
  ┃ here
  ┃
  ┃ needs.md
  ┃
  ┃ hint: add `topic` to the task's `with:`, or pass `topic=<value>` after the
  ┃ file

task two (sequence[1])
  ■ Error (sequence/missing-file)
  ┃ The `prompt:` reference `./missing.md` names no document. Create the
  ┃ document before a real run, or correct the reference.
  ┃
  ┃ prompt: ./missing.md
  ┃ resolved to missing.md (relative to seq.yaml)
  ┃ failure: no-match
  ┃
  ┃ seq.yaml:7:13

The run stopped at: prompt file `./missing.md` could not be resolved: file not found
```

The exit status is still `1`, and the root's `blocked`, `failure`, and
`finalize` handlers see that returned error in `err.*`, not the report's
first entry. Here the run met task two's missing file while loading the task
graph, before it collected inputs, so `err.*` describes the missing file.
See [Pre-Flight Checks — When preflight stops a sequence](../topics/pre-flight-checks.md#when-preflight-stops-a-sequence).

When preflight passes, warnings that no earlier stage showed (a step's own
`agent:` or `model:`, a misspelled step key) are printed once, under
`Sequence preflight found 0 errors and 1 warning; the sequence runs`, before
the first task starts. `--silent` leaves them out.

Pass `--dry-run` to check the full plan without starting it. Its status
distinguishes a clean or informational result (0), warnings (1), and
errors or invalid arguments (2). The JSON report uses these codes
for common authoring problems:

| Code | What to check |
| --- | --- |
| `command/invalid-value` | Supply each selection key through either a flag or a setter. |
| `sequence/invalid-type` | Choose a task executable that accepts the target's class. |
| `sequence/not-allowed` | Use a plain file reference for `compose:`, `inline-compose:`, or `prompt:`. |
| `sequence/not-allowed` | Check which options the executable accepts. |
| `sequence/invalid-type`, `sequence/not-allowed` | Use a mapping of fallback inputs and omit reserved sequence keys. |
| `parameters/invalid-type` at `/sequence/N/default-values` | Write the task's `default-values` as a mapping; a list or scalar is also reported as `sequence/invalid-type`. |
| `agent/missing` with `detail.certain: false` | Check the eligible agent assignment or provide an agent upstream before the deferred target runs. |
| `config.provider_default_unreadable` | Inspect the reported native config candidate. Claudine can still look in lower-priority sources. |

## Interactive sessions

A sequence document may not set `interactive: true`. A run is serial
automation, and a document-level default would be ambiguous across steps, so
`interactive: true` is a hard error. `interactive: false`, `null`, or no key
at all is fine. No flag overrides the key: `--interactive` and
`--no-interactive` are refused alike while it is there, in a dry run too.

Remove the key first. Then choose the session mode for one run with
`--interactive` (`-i`) or `--no-interactive`, or for one task with
`interactive` in its prompt document or its `with:`:

```sh
claudine sequence plan.md -i     # after removing `interactive: true` from plan.md
```

`--timeout` and `--step-timeout` cannot be combined with `-i`: clap refuses
the pair at parse time with exit `2`, in a dry run too.

A `prompt:` task's own document, its `with: interactive`, and an
`interactive=` setter decide its session as they do for `compose`, so a
task whose document says `interactive: true` runs interactively. Such a
session is refused before its provider starts when it composes inline on a
provider that cannot capture the final assistant message
(`agent/unsupported`), or when a timeout was asked
for (`session/conflict`); the dry run reports both
as errors under the task. Both read the task's prepared document, so an
`interactive` or a timeout given by a `$schema` default or a `{{ … }}`
expression counts as a literal one does. A task's own `initialize` editing
its document on disk does not change the values that launch already loaded. See
[Composition → The `--interactive` flags](../topics/composition.md#the---interactive-and---no-interactive-flags).

## Environment of each step

A step that launches a provider sets these variables for its session:

| Variable | Value |
|---|---|
| `AGENT` | the provider that launched, such as `codex` |
| `MODEL` | the model forwarded on the provider command line, when present |
| `YOLO` | `true` when the launch requested the provider's permission bypass: `--yolo`, `CLAUDINE_YOLO=true`, or the task document's effective `yolo: true` (its own, the task's `with:`, or the sequence's, passed down) |
| `OPERATION` | the composition task's [operation](claudine/docs/topics/flow-control/sequences.md#operations), including a group default when applicable, or `--operation` |

### Supplying agent and model from the command line

For a Markdown sequence, `--claude` and `--model sonnet` are invocation
setters: they apply to every document the run reaches, and outrank a task's
`with.agent` or `with.model`, even `with: {model: null}`. For a YAML, JSON,
JSON5, JSONL or NDJSON sequence, they update the matching root
`default-values` entries instead, so they stay fallbacks: a document's own
value or a task's `with:` beats them, and a later `proxy` or `prep` target
receives them as fallbacks too. For example, given a data sequence with one
task that names Goose and one without an agent,
`claudine sequence jobs.yaml --claude` runs the first on Goose and the
second on Claude. `claudine sequence jobs.yaml agent=claude` is an
invocation setter on any sequence, so both tasks run on Claude, including a
task whose `with.agent` names another provider. To give individual tasks
different models, leave the model off the command line (or use a data
sequence's `--model` fallback) and set it on the owning document or the
task's `with:`.

Supply each key once. `--claude agent=goose` and
`--model sonnet --set '{"model":null}'` both report `command/invalid-value` and exit 2.

## Dry run

`--dry-run` checks the sequence and previews what composes, without running
anything: no provider, shell command, lifecycle event, prompt for input, or
write. It reports every problem in one pass instead of stopping at the
first. Exit `0` means clean or informational findings only, exit `1`
means warnings only, and exit `2` means errors or invalid CLI usage.

Read the hint for the task named in the report. A provider or model
written as step data can move under `with:` on the prompt task that needs
it. For `task: ./review.yaml`, add the input beside `prompt:` inside
`review.yaml`. For a body step, set it in the document whose body runs.
Keep the value's YAML quoting when you move it. On a shell or side-effect
step, remove unused provider or model data. On a group or sequence, put
the setting on the child prompt task that uses it.
When a list's `template:` supplies the step data, the warning names that
template key under the task that received it.

Spelling advice uses the same rules in the CLI and the editor. For
example, `wth: { topic: review }` on a `prompt:` task can be renamed to
`with:`. A `shell:` step has no prompt inputs, so the report offers no
such rename. A closed group leg still reports an unknown key.

A sequence is checked in two stages. The dry run is the first: it sees
everything it can without an effect, so you can fix the document before
anything runs. The real run is the second: its preflight runs the same
checks with the values it has collected, and either stops before the first
task, with the same report, or warns once and runs.

```mermaid
flowchart TD
    A["claudine sequence plan.yaml --dry-run"] --> B[Passive check of every task<br/>report on stderr, previews on stdout]
    B --> C{highest severity?}
    C -- error --> D[exit 2: fix the document]
    D --> A
    C -- warning --> W[exit 1: review the warnings]
    C -- info or clean --> E[exit 0]
    E --> F["claudine sequence plan.yaml"]
    F --> G[Preflight: the same checks,<br/>with collected inputs and providers]
    G -- a problem stops the run --> H["report, then 'The run stopped at: …'<br/>no task runs, exit 1"]
    G -- passes --> I[new warnings, once] --> J[task 1, task 2, …]
```

Run the following sequence where `_find.md` exists, its provider is unset,
and Goose is the only installed provider.

```yaml
# renderers/_fleet.yaml
kind: sequence
sequence:
    - name: find
      description: Find the Mermaid renderers and provide basic research
      agent: opencode
      model: gemini/neon
      prompt: ./_find.md
      with:
          output: "./overview.md"
    - name: metadata
      description: extract metadata
```

a dry run, with stderr redirected, reports every problem of both tasks:

```text
Dry run of renderers/_fleet.yaml (no commands run)

task find (sequence[0])
  ■ Warning (parameters/invalid-value)
  ┃ `agent: opencode` is step data (read as `seq.agent`), not the task's
  ┃ provider
  ┃
  ┃ renderers/_fleet.yaml:5:7
  ┃
  ┃ hint: to choose the provider, set `agent:` in the task's `with:` or provide
  ┃ a fallback in `default-values:`

  ■ Warning (parameters/invalid-value)
  ┃ `model: gemini/neon` is step data (read as `seq.model`), not the task's
  ┃ model
  ┃
  ┃ renderers/_fleet.yaml:6:7
  ┃
  ┃ hint: to choose the model, set `model:` in the task's `with:` or provide a
  ┃ fallback in `default-values:`

  ■ Error: Agent Selection Is Missing (agent/missing)
  ┃ Nothing selects a provider here.
  ┃
  ┃ The step's own `agent:` is not read by the prompt it runs.
  ┃
  ┃ Set `agent:` to an installed provider in the task's `with:`, or run with
  ┃ `--provider <provider>`.
  ┃
  ┃ The places read for a provider, in order:
  ┃
  ┃ - agent= setter: not given
  ┃ - with.agent: not set
  ┃ - _find.md frontmatter agent: not set
  ┃ - enclosing frontmatter agent: not set
  ┃
  ┃ A non-interactive run fails here.

  ℹ not checked: model requirement (no provider)

task metadata (sequence[1])
  ■ Error (sequence/missing)
  ┃ This task declares no executable, so it would compose the body of
  ┃ `renderers/_fleet.yaml`, and a YAML file has no body. Add an executable
  ┃ that names a document: `compose:`, `inline-compose:`, or `prompt:`.
  ┃
  ┃ renderers/_fleet.yaml:10:7

  ℹ not checked: provider, inputs (no executable)

Dry run found 2 errors and 2 warnings; 3 checks not run. Previewed 1 of 2 tasks.
```

The exit status is `2`, and `find`'s composed prompt follows on stdout. Add
`prompt: ./_frontmatter.md` to `metadata` before that file exists, and the
`find` entries are unchanged while `metadata` reports the missing file:

```text
task metadata (sequence[1])
  ■ Error (sequence/missing-file)
  ┃ The `prompt:` reference `./_frontmatter.md` names no document. Create the
  ┃ document before a real run, or correct the reference.
  ┃
  ┃ prompt: ./_frontmatter.md
  ┃ resolved to renderers/_frontmatter.md (relative to renderers/_fleet.yaml)
  ┃ failure: no-match
  ┃
  ┃ renderers/_fleet.yaml:12:15

  ℹ not checked: provider, inputs (the prompt file could not be read)
```

Real sequence preflight reports use these same entries, with task headings,
grouped skipped checks, and a stopping footer when no entry states the failure
that stopped the run. A document failure during a task also uses an entry.
The lifecycle handler still receives the original typed failure in `err.*`;
its code can differ from the report code. Provider runtime errors and approval
prompts keep their existing presentation. See
[Error architecture](../topics/error-architecture.md#findings-one-record-for-a-report).

Each finding is an entry headed by its severity and code
(`■ Error (…)`, `■ Warning (…)`, `■ Info (…)`), the same entry `md`
prints. Beside the `┃` bar come a message that names what failed and why,
any evidence (the reference as written, `resolved to …`, `failure: <class>`,
the sources a provider was looked for in), the place it was written when that
is known, and a `hint:` with the next step, last. When the exact authored
position is known, the location is followed by that source line, marked,
between its neighboring lines, with a caret under the column; a value
supplied from elsewhere, such as a task's `with:` or a `key=value` setter,
shows its location alone. A real run reports a refusal at the same location
as the dry run; see
[Where a refusal is located](../topics/error-architecture.md#where-a-refusal-is-located).
Entries under a
heading are separated by one blank line, and on a terminal the severity is
colored (red error, orange warning, blue info). A check that could not run
is a one-line `ℹ not checked` row after the entries that says what blocked
it, instead of silence.

A missing prompt leaves the provider and input checks unchecked, including
when `task: ./review.yaml` reads `prompt: ./review.md` from the task file.
The rows link to the missing prompt. If `review.yaml` itself is missing, the
report marks the task unchecked because its executable is unknown. A group
or sequence whose list cannot be read gets one unchecked row for its children.
The report still checks siblings it can reach. A missing or unparseable
invocation document leaves the whole task walk unchecked.

The invocation document's `prompt:` must be a string when present, even if
every task names another executable. For example, replace `prompt: null`
with `prompt: Review this draft.` to supply an inline prompt. If the
invocation has a usable Markdown body, you can remove the invalid property
to compose that body. You can also remove it when all tasks supply their own
executables. A referenced prompt document can compose its body when its own
`prompt:` is absent or `null`.
If a local optional schema rejects a string for its content, such as an
`enum` that excludes it, the run warns and proceeds as if the property were
absent.

What the check does:

- No command runs, whatever the YOLO setting: `$( … )` values, `::shell` lines, and
  `shell:` and `side_effect:` tasks are skipped and reported as not checked,
  no approval is asked for, and no cache is read or written. No lifecycle
  event, `prep` target, or loop pass runs. A command the built-in blacklist
  refuses (a `shell:` task, a `::shell` line, or a lifecycle `shell` action)
  is still an error entry (`shell/not-approved/non-interactive`, `shell/not-approved/rejected`), because the real run
  refuses it before any task.
- A remote read (`load_data`, a read-side function, `::file`, `::code`, a
  `prologue`, or a `$schema` slot given an `http`/`https` URL) follows
  `permissions.network`, as the real run would:

  | `network` | What the dry run does |
  | --- | --- |
  | `allow` | fetches it, without storing it |
  | `ask` | sends no request; the read is one `ℹ not checked` row, and what depends on it stays as written in the preview, marked `[not evaluated in a dry run]` |
  | `deny` | sends no request; the real run's refusal is an error entry |

  ```text
  doc.md
    ℹ not checked: interpolation (fetching `https://example.com/data.json`
      needs network approval (`permissions.network: ask`), which a dry run
      does not ask for)
  ```

  A sequence source (`sequence: "{{ load_data(…) }}"`) reads local files
  only, under every setting, so a URL there is a finding and is never
  fetched.
- Each file and URL is read once per dry run. The check looks at a prompt
  several times (its inputs, its inclusions, its preview, and a second
  preview past a missing inclusion), and a sequence may run the same prompt
  in several tasks; all of them use the one read, so every finding judges the
  same bytes. The same holds for the files a prompt reads (a `::file` or
  `::code` target, a `prologue`/`epilogue`, its `$schema` file) and for a
  referenced sequence, task, group, or catalog file. For example, two tasks running `./ask.md`, whose body calls
  `load_data('https://example.com/data.json')`, read `ask.md` once and send
  one request, and each task still gets its own findings. A URL that one
  setting allowed is never served to a read whose `network` setting refuses
  it: that read gets its own refusal. A prompt's schema is likewise prepared
  once and reused by every check and task that uses it, while each task's
  values are still judged by that schema on their own; a schema with
  `{{ … }}` slots is prepared again for each use.
- A sequence document whose own values its `$schema` refuses (the root's
  `count: abc` under `count: number(required)`, or a referenced
  `sequence: ./child.md` whose frontmatter does) is the error the real run
  stops at, located at the value, under the root or the task that references
  the document. Its tasks' providers are still checked; their inputs and
  previews read the refused values, so they are `not checked`.
  With two or more remaining problems, the JSON event's
  `detail.validation_problems` gives each one's code, property pointer,
  `reason` token (`type_mismatch`, `constraint_violation`,
  `missing_required`, …), and available constraint and location. For example, `count: abc` and
  `limit: 0` under a schema that requires a numeric count and sets a minimum
  limit of 1 appear together in validator order. The event's primary code
  still comes from the first reported problem.
- Each task is checked for a step-level `agent:`/`model:` (step data, not the
  provider), a missing executable over a body-less document, a missing
  `prompt:` file (with the resolved path and up to three nearby files), the
  provider, a model the provider requires, and provider switches before `--`
  the provider cannot take (`agent/unsupported`).
- The provider is chosen by the same rules a real run uses, and the finding
  lists each source it read, in order, up to the one that decided:

  ```text
  task find (sequence[0])
    ■ Error: Agent Selection Is Missing (agent/missing)
    ┃ Nothing selects a provider here.
    ┃
    ┃ The step's own `agent:` is not read by the prompt it runs.
    ┃
    ┃ Set `agent:` to an installed provider in the task's `with:`, or run with
    ┃ `--provider <provider>`.
    ┃
    ┃ The places read for a provider, in order:
    ┃
    ┃ - agent= setter: not given
    ┃ - with.agent: not set
    ┃ - _find.md frontmatter agent: not set
    ┃ - enclosing frontmatter agent: not set
    ┃
    ┃ A non-interactive run fails here.
  ```

  A body step of a called Markdown sequence document lists its call's
  `with:` value as `with.agent`; only a `key=value` setter on the command
  line is listed as `agent= setter`.

  On a terminal the same finding is a warning, because a real run opens the
  provider review screen and asks. An unknown provider name, or a provider
  whose program is not on `PATH`, is an error either way.

  A task whose `agent` is [decided at launch](#choosing-providers) is not
  judged on the value it holds before the run. Its provider and the model
  requirement are reported as not checked, with the reason, because a real
  run reads them only when the task starts. Here an earlier task's
  `success` writes `pick: goose`, and the reader's `agent` reads `pick`,
  directly or through other values (`choice: "{{ mid }}"`,
  `mid: "{{ pick }}"`):

  ```text
  task reader (sequence[1])
    ℹ not checked: provider, model requirement (known only at launch: the
      task's `agent` reads a value a lifecycle `set` may write before it runs)
  ```

  When the earlier task writes some other key, the reader's `agent` is
  known before the run and is checked: `pick: nosuch` is then an unknown
  provider, in a dry run and a real run alike. A `model` decided at launch
  under a provider that is known leaves only the model requirement
  unchecked.
- A prompt's own checks read the same launch-time values the same way. A
  value the run writes before the task composes is not judged on what it
  holds now: a key any lifecycle `set` in the sequence may write (an
  earlier task's `success`, the root's `initialize`), a `with:` value
  derived from such a key, a later step's `seq.outputs`, `seq.run_id`, and
  a loop pass's `loop.*`. Here `writer.md` writes `topic: a` on success,
  and `reader.md` holds `topic: missing`, wholly guarded by
  `::block when="topic == 'a'"`:

  ```text
  task reader (sequence[1])
    ℹ not checked: `::block` condition (reads `topic`, which the run writes
      before this point, so it is known only at launch)
  ```

  The preview keeps the block as written, marked `[not evaluated in a dry
  run]`, instead of calling the prompt empty, and a schema problem with
  `topic` is `not checked: schema check` instead of an error. A `::map` or
  `::filter` whose source, callback, `when=`, `filter=`, `while=`,
  `until=`, or `sort=` reads such a value (or calls an effectful function
  such as `has_alias`) is kept whole the same way, its opening line marked,
  and reported once:

  ```text
  task reader (sequence[1])
    ℹ not checked: `::map`/`::filter` collection (reads `seq.outputs`, which
      the run writes before this point, so it is known only at launch)
  ```

  The same collection over values known before the run is composed, and an
  error on them (a sort key that is a boolean) is still reported. When the
  writer sets some other key, `topic` is known before the run and the empty
  prompt (or the schema error) is the proven error a real run also stops
  at. The step's position (`seq.index`, `seq.name`, `seq.previous`, …), the
  first step's empty `seq.outputs`, and literal values stay checked, and an
  inclusion (`::file ./{{ topic }}.md`) is still resolved with the value it
  holds before the run, because a real run's preflight requires the file
  before any task runs. Two more passes read the values as they are before
  any task: shell approval discovery composes each `prompt:` task's
  frontmatter with no `seq` bound, so `ready: "{{ length(seq.outputs) > 0 ?
  'yes' : 'no' }}"` fails there (`length` of `null`), as does
  `step: "{{ seq.index + 1 }}"`, since the step's position is not bound
  there either, and the pre-run probe
  of a root body step composes the root's body with no outputs and nothing
  a task writes, so a body wholly guarded by `length(seq.outputs) > 0` is
  empty there. The dry run reports each as the error the real run stops at,
  and still leaves the later value unchecked.
- The pre-run probe composes the invocation document for every root step,
  even one that names its own `prompt:` (an empty body is accepted there).
  A missing `::file`, `::code`, `::toc-linking`, `prologue:`, or
  `epilogue:` target in the document's body or inline `prompt`, a
  `{{ 10 / divisor }}` with `divisor: 0`, or an unterminated `::block` is
  therefore an error entry under the document, as it stops the real run
  before any task. A target the root's `initialize` creates is
  `not checked`. Every root step's position is probed, even past one that
  refuses, which is where the real run stops: a step composing the
  document's body is probed by its own preview, and every other step's
  position under the document, each entry naming the step it was met at, so
  a `{{ seq.index == 2 ? 10 / divisor : 1 }}` is still an error when step 2
  names an executable and step 1 composes the body. A missing `::file`
  beside the division is reported too: the composition leaves the missing
  file out. When the document's own values fail their checks, its
  composition is `not checked`, while its inclusions, and each task
  prompt's, are still checked. A failure only the launch environment
  decides (a value reading `env.AGENT`) is judged by each position's probe
  instead, under that step's provider, as the real run judges it.
- Each pass composes with the launch environment its real stage has. Once
  a task's provider is chosen, `env.AGENT`, `env.MODEL`, `ctx.agent`, and
  `ctx.model` name it, and `env.YOLO` is the bypass the launch would
  request (`true` under `--yolo` or `CLAUDINE_YOLO=true`, else the
  document's effective `yolo`, read from frontmatter alone, or `not checked`
  when that cannot be read before launch), for the pre-run probe of
  each root step (under that step's provider), for a root body step and a
  `prompt:` task at their turn, and for a task's input check. A body wholly
  guarded by `::block when="env.AGENT == 'goose'"` is previewed for a Goose
  task and is an empty prompt for any other, as in the real run. A
  provider decided at launch (`with: { agent: "{{ choice }}" }` after a
  `set` of `choice`) leaves what reads it `not checked`:

  ```text
  task child (sequence[0])
    ℹ not checked: `::block` condition (reads `env.AGENT`, which the run
      writes before this point, so it is known only at launch)
  ```

  The passes made before any provider is chosen bind none: the inclusion
  walk, and shell approval discovery of a `prompt:` task's document. A
  referenced document's `prompt: "{{ env.AGENT == 'goose' ? 'Read.' :
  10 / 0 }}"` therefore fails there for every provider, in both runs. A
  looping `prompt:` document also reads its task's `operation` as
  `env.OPERATION`; one a group supplies is `not checked`.
- Approval discovery also refuses a document's shape, whatever its values:
  `::file ./{{ topic }}.md` beside its own `topic: "{{ has_alias('zz') }}"`
  names a file the walk cannot know, so a `prompt:` task or a root body
  step built that way is an error entry (`shell/failed`, `shell/malformed`, `shell/not-approved/non-interactive`, `shell/not-approved/rejected`, `shell/timed-out`, "dynamic
  command shape") in the dry run and stops the real run; a division by
  zero beside it is still reported. The same probe in
  the task's `with:` is data the walk reads, so that inclusion is only
  `not checked`.
- A schema problem is graded by the route that meets it. An optional
  property whose value fails its schema is dropped with a warning where the
  real command drops it (`compose`, `inline-compose`, the sequence
  document's own values, and a root step composing its body), so the dry run
  reports the same warning as a `parameters/invalid-type`, `parameters/invalid-value`, `parameters/malformed-path`, `parameters/missing`, `parameters/missing-file`, `parameters/removed`, `parameters/unknown`, `system/file/not-readable` entry and
  previews without the value. Here `topic: missing` sits beside
  `$schema: { topic: enum(a) }`:

  ```text
  doc.md
    ■ Warning: Invalid Value for Parameter: topic (parameters/invalid-value)
    ┃ `topic` breaks a rule its declaration sets. Change the value so it meets
    ┃ the rule.
    ┃
    ┃ The validator reported: `"missing" is not one of "a"`
    ┃
    ┃ The run discarded this optional value and goes on without it.
    ┃
    ┃ It was discarded when the launch checked the document against its schema.
    ┃
    ┃ The value comes from the document's frontmatter.
    ┃
    ┃ doc.md:3:8
    ┃ ▶ topic: missing
    ┃          ^
  ```

  The warning's `detail.property` is always the top-level property the run
  discards. When the problem is one member of an optional object, the title
  and message name that member and `detail.pointer` holds its JSON Pointer:
  with `settings: {keeep: x}` under a schema that declares only `keep`, the
  entry is `Unknown Parameter: /settings/keeep`, suggests `keep`
  (`detail.suggestions`), and says the optional `settings` value was
  discarded. See
  [When one member of an optional object fails](../topics/composition.md#when-one-member-of-an-optional-object-fails).

  A sequence `prompt:` task's document, and a body step of a nested or
  referenced sequence, are composed by the task's pre-launch check, which
  refuses the value, so there it is the schema's error, as the task fails in
  a real run. A required property's invalid value, or a missing one that is
  due at launch, is an error on every route; a missing required, non-eager
  property of a prompt is graded by its completion check instead.
- The whole tree is read the way a real run's preflight reads it: every root
  task, group leg, nested or referenced sequence, `task:` file, and selected
  catalog entry. A problem is reported under the task or leg it belongs to,
  and the check goes on with that task's siblings, so one bad leg does not
  hide the others. A task inside a group or sequence is labeled by the tasks
  around it, and a file referenced twice is checked at each reference:

  ```text
  task first → inner (sequence[0])
    ■ Error (sequence/missing-file)
    ┃ The `prompt:` reference `./gone.md` names no document. Create the
    ┃ document before a real run, or correct the reference.
    ┃
    ┃ prompt: ./gone.md
    ┃ resolved to gone.md (relative to child.yaml)
    ┃ failure: no-match
    ┃
    ┃ child.yaml:4:13
    ┃ …

  task again → inner (sequence[0])
    ■ Error (sequence/missing-file)
    ┃ The `prompt:` reference `./gone.md` names no document. Create the
    ┃ …
  ```

  This holds for every list whose rows can be told apart, wherever it comes
  from: an inline list, a referenced sequence document, a referenced data
  file (with or without `-> offset` and an operator), or a
  `sequence: "{{ … }}"` value. A bad row, such as one naming both `shell:`
  and `prompt:`, is reported at its own position, and the rows before and
  after it are still checked and previewed. A row from a referenced
  sequence document or data file is located in that file, at the row's line
  and column (`rows.yaml:3:3`); a row computed by an expression is
  located only by the file that holds the expression.

  An invalid list value still leaves its document available for inspection.
  With `sequence: null` and `start: 5`, the report locates both the
  invalid list and the malformed lifecycle stack. A separate malformed
  `failure:` stack has its own finding. The task walk is unchecked and
  links to the list refusal. A bare `sequence:` is located
  at its key. The same independent authoring checks run when a
  `sequence:` reference opens a document with a malformed list.

  For example, a loaded sequence with `sequence: null`, `mode: true`, and
  `::file ./gone.md` reports the invalid list, the invalid mode, and the
  missing inclusion. Creating `gone.md` clears just the inclusion finding.
  The inclusion check follows the captured file-read policy even if the
  list is missing or needs a command to produce it.

  A file that does not parse at all has no rows to tell apart, so its whole
  list is reported as one problem, at the line and column where the parser
  stopped: a YAML or Markdown frontmatter syntax error or repeated key, a
  JSON or JSON5 trailing token or repeated key, or the JSON Lines record
  that is malformed or repeats a key (counted in the file, blank lines
  included). Line numbers are the file's own, so a Markdown file's count
  includes its opening `---`. When the parser reports no position, the
  finding names the file alone:

  ```text
  task l (sequence[3])
    ■ Error (lifecycle/failed)
    ┃ sequence `…/bad.jsonl` has a record that is not valid JSON: line 2:
    ┃ EOF while parsing a value at line 1 column 8
    ┃
    ┃ bad.jsonl:2:8
    ┃
    ┃ hint: Fix line 2 of `…/bad.jsonl`: each line holds one JSON value.
  ```

  A list built by `$( … )` is reported as not checked, since only running its
  command can produce it. A command the built-in blacklist refuses is an
  error at the root (`shell/not-approved/non-interactive`, `shell/not-approved/rejected`), as the real run refuses
  it before any task starts; the command is never run.

  The same holds for every expression that decides the tasks: a
  `sequence: "{{ … }}"` list, a `::template(…)` operator, and a `template:`
  value, at the root or on a nested sequence. One that calls a function a dry
  run does not call (`has_alias`, `ping`, `pr`, …) is not evaluated, and what
  it decides is reported as not checked instead of being guessed. A pure
  function such as `file_exists` is evaluated as usual:

  ```yaml
  sequence: "{{ has_alias('ll') ? [{name: 'ask', prompt: './ask.md'}] : [] }}"
  ```

  ```text
  seq.yaml
    ℹ not checked: tasks (`has_alias()` starts the login shell, which a dry run
      does not do)
  ```
- Every task, group, catalog, and sequence file the check reads, YAML or
  Markdown, is judged against its kind's definition, so a removed or
  misspelled key is reported in any of them. Each file is judged once, and
  each finding is reported under the task that uses the key, at the key's
  line: a file two tasks reference reports its finding under both, and an
  entry of a group catalog that no step selects reports nothing. The
  sequence parser refuses the same key in a real run; the dry run shows that
  refusal once, as the schema's finding. Here `child.yaml` holds a step with
  `wth:` beside its `prompt:`, and the root runs it twice:

  ```text
  task a → s (sequence[0])
    ■ Warning (parameters/unknown)
    ┃ key `wth` is not a declared field, so it is kept as data
    ┃
    ┃ child.yaml:5:5
    ┃
    ┃ hint: did you mean `with`?

  task b → s (sequence[0])
    ■ Warning (parameters/unknown)
    ┃ key `wth` is not a declared field, so it is kept as data
    ┃
    ┃ child.yaml:5:5
    ┃
    ┃ hint: did you mean `with`?
  ```

  In `--json` output every finding of a task, including its `not checked`
  rows, carries the task's `trail`, so the two occurrences stay apart.
- Each missing required input is one `parameters/missing` finding
  under its task: a warning when an interactive run could ask for every
  missing value (`prompt_for_missing` is on, both stdin and stderr are
  terminals, and every missing value has a type the input prompt can
  collect), otherwise an error, since a run that cannot ask fails there.
  A value that comes from a skipped command still counts as given. A
  prompt, whether `compose` or `inline-compose`, is judged as its launch
  judges it: a `required` value that is not `eager` is not a missing input,
  since something before its completion check may supply it. Its completion
  is graded instead, as an `output/required-property` finding (see the next
  item). A sequence document's own `required` inputs are all missing inputs.
  For a task file reference, the hint names the file where the prompt
  task accepts `with:`. A body step can take a caller setter or a
  schema default.

  A missing input never hides anything else. The check is never prompted
  for it; what reads it stays in the preview as written, marked
  `[missing input]`, and every check that does not read it still runs, so
  a broken `::file` beside it is reported too and the rest of the prompt is
  previewed:

  ```yaml
  ---
  $schema:
    topic: string(required; eager)
  ---
  Static intro.

  Topic is {{ topic }}.

  ::file ./gone.md
  ```

  ```text
  doc.md
    ■ Error (transclude/missing-file)
    ┃ file not found in `::file`
    ┃
    ┃ ::file ./gone.md
    ┃ resolved to gone.md
    ┃ failure: no-match
    ┃
    ┃ doc.md:9:1
    ┃ 9 │ ::file ./gone.md
    ┃   │ ^
    ┃
    ┃ hint: create gone.md, or correct the `::file` reference

    ■ Error (parameters/missing)
    ┃ `topic` (string) is required and has no value; a non-interactive run fails
    ┃ here
    ┃
    ┃ doc.md
    ┃
    ┃ hint: pass `topic=<value>` after the file, or give it a default
  ```

  ```text
  Static intro.

  Topic is {{ topic }} [missing input].
  ```

  Passing `topic=docs` removes only the input's finding, and creating
  `gone.md` only the inclusion's; the inclusion a dry run cannot read is
  left out of the preview. A file the root's `initialize` creates
  (`ensure_file: [gen/notes.md, "…"]`, or `["{{ target }}", "…"]` with
  `target: gen/notes.md`) is not missing: every read of it that does not
  exist yet (an inclusion, a `prompt:`/`task:`/`group:`/`sequence:` file, a
  `$schema`, `load_data`, `file_exists`, `find_files`) is one
  `ℹ not checked` row, known only at launch, and what depends on it is
  not checked either. A file that exists already and whose contents it
  changes (`append_line`, `append_jsonl`, or a frontmatter verb such as
  `set_frontmatter`) still exists, but what reads its content waits for
  launch the same way. A prompt's own `initialize` and an earlier task
  create their files too late for the pre-flight's reads, though a later
  task's own checks (its `with:` values, inputs, and preview) read an
  earlier task's writes the same way, as well as those of the root's
  `start`, of an enclosing group's or nested sequence's `initialize` and
  `start`, and of every event of an earlier group or nested sequence; see
  [Files the root's `initialize` creates](../topics/flow-control/sequences.md#files-the-roots-initialize-creates). A task whose sequence is missing an input reads
  the answer the real run would collect: the input is reported once, by the
  sequence, and the task's preview marks what reads it, including a
  `with:` value derived from it, while the task's other checks still run.
  This works the same for `compose` and `inline-compose`.
- A required, non-eager property each prompt needs at completion is
  checked as a real run checks it before `start`, and reported as one
  `output/required-property` finding under its task, located at the
  property's declaration in `$schema` (for a referenced schema file, at the
  document's `$schema` with the file's declaration as a related location).
  `detail` carries `property`, `problem` (`missing` or `invalid`), and
  `certainty` (`certain` or `possible`):

  | Finding | Reported as |
  | --- | --- |
  | a `compose` prompt (a `prompt:` task or a body step) certain to miss the property, which a real run refuses | error |
  | any other finding, including every finding of an `inline-compose` prompt that does not name the property in its `prompt` | warning |
  | a property an earlier task or an enclosing event writes first | ``ℹ not checked: completion of `…` ``, no change to the exit status |

  A `set` in a non-looping prompt's own `initialize` does not supply the
  property, so it is still the error a real run refuses with. A nested body
  step is graded with its document's events masked, since they run around
  the sequence and not around the step. See
  [Sequences → Container inputs and prompt inputs](../topics/flow-control/sequences.md#container-inputs-and-prompt-inputs).
- A file the real command would ask you to choose is a pending choice, a
  `parameters/ambiguous` warning that lists the files it found;
  no chooser opens. Two routes ask: a bare file name such as `plan.md`,
  which the real command looks up in your prompt folders, and a value such
  as `spec=review` that names no file for a `file(eager; match(…))` input of
  `compose` or `inline-compose`. The dry run runs the same search the
  chooser runs before it shows anything:

  ```text
  doc.md
    ■ Warning (parameters/ambiguous)
    ┃ `spec=review` names no file, so an interactive run asks which file to use;
    ┃ 1 file matches
    ┃
    ┃ specs/review.md
    ┃
    ┃ doc.md
    ┃
    ┃ hint: pass the file's path, such as `spec=specs/review.md`, to run without
    ┃ the choice
  ```

  The input stays absent in the preview (`[missing input]`). Where the real
  command would not ask, the finding is its refusal, an error:

  | Situation | Finding |
  | --- | --- |
  | stdin or stderr is not a terminal | error: the missing file, with the picker's refusal; for an input, the schema's `no existing file matched` refusal |
  | `--silent`, or `prompt_for_missing: false` | an input is the schema's refusal; a bare file name still asks, as the real picker does |
  | a reference with a path (`./plan.md`, `docs/plan.md`, `@plan.md`) | error: the missing file; only a bare name is looked up |
  | the search finds nothing | error: the missing file, with `no files matched` |
  | a `sequence` root's input, or a task's input | error: a sequence never asks which file to use |

- Each prompt is prepared exactly as the real command prepares it, including
  `inline-compose`'s check that it could edit the file, but without any
  effect. Whatever needs an effect is left as written in the preview, marked
  `[not evaluated in a dry run]`, and reported as its own not-checked row,
  while everything that does not depend on it is composed as usual:

  ```text
  doc.md
    ℹ not checked: frontmatter value (needs the output of `git branch
      --show-current`, which a dry run does not run)
    ℹ not checked: `::block` condition, interpolation (reads `branch`, which is
      not known until the document runs)
  ```

  ```text
  # Release
  On {{ branch }} [not evaluated in a dry run].
  ::block when="branch == 'main'" [not evaluated in a dry run]
  ...
  ```

  This covers a `$( … )` value and anything that reads it, a body `::shell`
  line or `::shell-block`, a `::block` whose condition reads such a value, a
  function that would start the login shell, send network packets, or query
  a provider's API (`has_alias`, `ping`, `pr`, …), and a `$schema` slot whose
  read would need approval. A `prompt:` task's `with:` values known at launch
  are passed to its prompt as its turn would pass them. A prompt that composes
  to nothing is an error that says why: no body, only whitespace, or each
  `::block` left out by a false condition, with its line.
  A root step without an executable can get its entire prompt from the
  document's `prologue:` or `epilogue:`, including in a YAML invocation.
  If the section file will be created by `initialize` or needs network
  approval, the dry run reports the section as unchecked.
  For a nested body step, a prior lifecycle write can also add or replace
  a section on the prompt document. For example,
  `initialize: [{set_frontmatter: [./nested.md, prologue, ./intro.md]}]`
  in `nested.md` leaves the prologue unchecked at that step. A broken
  `::file` in the unchanged body still has its own finding.
  An append to the prompt's Markdown body can complete syntax at its
  old end, so the dry run leaves that body unchecked and still checks
  independently available sections.
  A `merge_frontmatter` whose keys come from a value known only at
  launch leaves that task's inputs and preview unchecked. An early
  preflight read still uses the values available before the merge.
- A loop cap that fails the sequence grammar and the same built-in schema
  rule appears once at its `loop.max` value. For example, `max: 0` produces
  one cap finding. A separate authored constraint or invalid property
  can still produce its own finding.
- The invocation document and explicit `prompt:` tasks have an inclusion
  check before any task starts. It checks `::file`, `::code`, `prologue:`,
  `epilogue:`, and their inclusions through their guards, as composition
  reaches them: an inclusion that a false `when=` leaves out (its own, or an
  enclosing `::block`, `::map`, or `::filter`) is not checked, and one whose
  guard needs a value known only at launch is `not checked`. A nested
  body step reads its document at its own turn, so its inclusion check
  accounts for writes that can reach that step. A preview that fails can
  still report an independently broken inclusion:

  ```markdown
  Intro.

  ::file ./missing.md

  Value {{ 3 / 0 }}
  ```

  ```text
  doc.md
    ■ Error (transclude/missing-file)
    ┃ file not found in `::file`
    ┃
    ┃ ::file ./missing.md
    ┃ resolved to missing.md
    ┃ failure: no-match
    ┃
    ┃ doc.md:3:1
    ┃ 3 │ ::file ./missing.md
    ┃   │ ^
    ┃
    ┃ hint: create missing.md, or correct the `::file` reference

    ■ Error (expression/arguments/invalid-value)
    ┃ interpolation of `3 / 0` failed: division(): Division by zero
    ┃
    ┃ doc.md:5:7
    ┃ 5 │ Value {{ 3 / 0 }}
    ┃   │       ^
    ┃
    ┃ hint: review the expression and the values it references
  ```

  Repairing either removes only its own entry; a preview that stops at the
  broken inclusion itself is not reported a second time, nor is the
  approval check's refusal of a `::toc-linking` none of whose alternatives
  exists (the walk reports it at its first alternative), and neither is a
  failure that both the input check and the preview meet (an
  `inline-compose` `prompt:` is read as a frontmatter value first): it is
  one entry, at the line where it is written. A retired `{{ outputs }}`
  read in the invocation document is likewise one finding, even when several
  steps check that document. If the read appears on two lines, both lines are
  reported. A nested document used by two tasks keeps a finding for each
  occurrence. When a malformed `start:` value and another invalid setting
  fail schema validation together, the report keeps the lifecycle finding for
  `start:` and the schema finding for the other setting. A `null` task
  beside `mode: true` works the same way. The task has its own finding, and
  the owner schema finding points to `mode`. Fixing the task clears just
  its finding.

  Whether a broken inclusion is tolerated is decided by the document that
  writes it, as in a real run: a document that writes `ignore_invalid: true`
  itself, or a run with `IGNORE_INVALID` set, tolerates its broken
  inclusions, so this check reports none of them and one the preview
  reaches is the warning the real run would print. `ignore_invalid` is
  isolated, so a parent's value never reaches the documents it includes:

  ```markdown
  ---
  ignore_invalid: true
  ---
  ::file ./child.md
  ```

  If `child.md` writes nothing (or `ignore_invalid: false`), its broken
  `::file` is an error; if it writes `ignore_invalid: true`, the entry is
  the real run's warning:

  ```text
  doc.md
    ■ Error (transclude/missing-file)
    ┃ file not found in `::file`
    ┃ …
  ```

  ```text
  doc.md
    ■ Warning (transclude/missing-file)
    ┃ file not found in `::file`
    ┃
    ┃ ::file ./missing.md
    ┃ resolved to missing.md
    ┃ failure: no-match
    ┃
    ┃ child.md:6:1
    ┃
    ┃ included from doc.md:4
    ┃
    ┃ hint: create missing.md, or correct the `::file` reference
  ```

  The warning stays when another inclusion is broken too. If `doc.md`
  first includes a `./first.md` that does not exist, that inclusion is an
  error and the preview is composed again with it left out, so the child's
  warning is still reported beside it: one error and one warning. Creating
  `first.md` leaves the warning alone, and creating the child's file too
  makes the check clean.

  An inclusion whose target reads a value the check does not have (a
  missing input, a `$( … )` value, the result of a function it does not
  call) names no file yet. It is left in the preview as written, with one
  mark, and reported as not checked, never as a parse failure or a missing
  file:

  ```markdown
  ::file ./{{ topic }}.md
  ```

  ```text
  doc.md
    ■ Error (parameters/missing)
    ┃ `topic` (string) is required and has no value; a non-interactive run fails
    ┃ here
    ┃ …

    ℹ not checked: transclusion (reads `topic`, which has no value)
  ```

  ```text
  ::file ./{{ topic }}.md [missing input]
  ```

  Passing `topic=docs` makes it an ordinary inclusion, checked like any
  other.
- What the whole run shares is reported once, under the root document,
  never again under each task that depends on it:

  | Shared prerequisite | Reported as |
  |---|---|
  | `~/.claudine/config.yaml` (or the repository's) does not load | one error at the problem; the check goes on with the defaults |
  | `~/.darkmatter.yaml` does not load (broken YAML, a duplicate key, a second document) | one `config/invalid-value` error at the problem; each task's inputs and preview are `not checked (the configuration does not load)` |
  | a `permissions` setting is invalid (`network: aswk`, `network: ""`, `network: [allow]`, a bad `file-read` or `shell-commands` entry) | one error at the value, even when the prompt reads nothing remote; a remote read the setting refuses is still its own error, with the configuration problem as its related location, and no request is sent |
  | a schema trigger in a schema root fails to load | one the typed cause classification warning naming the trigger file |
  | `.claudine/inline-compose.md` still holds retired instructions | one warning at that file, however many inline prompts read it |
  | the launch directory's `.git` names no repository | one error, since a real run refuses to start |
  | the launch directory cannot be read | one `system/file/not-readable` error, still in the dry run's report |
  | a `--timeout`, `--step-timeout`, or `--stall-timeout` value is not a duration (`--step-timeout abc`) | one the typed cause classification error naming the flag, since a real run refuses it before it reads the document |

  An absent or `null` setting is never an error: it takes its default. A
  `permissions` block in `~/.claudine/config.yaml` that `~/.darkmatter.yaml`
  points to is reported once, by Claudine's own configuration check.

  For example, with `network: aswk` in `~/.darkmatter.yaml`, a dry run of a
  local prompt exits 2 with one entry, although a real run of that prompt
  succeeds (it reads nothing remote):

  ```text
  doc.md
    ■ Error (config/invalid-value)
    ┃ The value at `/permissions/network` does not match the configuration
    ┃ schema. The validator reported: `"aswk" is not one of "allow", "ask" or
    ┃ "deny"`.
    ┃
    ┃ This is a dry run: a real run refuses every read and command that needs
    ┃ the permission.
    ┃
    ┃ ~/.darkmatter.yaml:2:12
  ```

  In `--json`, that entry's `detail.reason` is `schema_violation`,
  `detail.property` is `/permissions/network`, and `detail.real_run` is
  `refuses_permission` (`refuses_file` when a real run refuses the whole
  configuration before it starts). A real run reports the same code and
  reason without `real_run`.
- No configuration, cache, or other file is created, and nothing is
  migrated.

The report goes to stderr and each composed preview to stdout, so
`claudine sequence plan.md --dry-run > previews.md` keeps only the previews.
With `--json`, stdout holds one JSON report and nothing else, and stderr is
empty:

```json
{
  "file": "/work/renderers/_fleet.yaml",
  "outcome": "failure",
  "diagnostics": [{ "code": "agent/missing", "severity": "error", "...": "..." }],
  "summary": { "errors": 1, "warnings": 0, "info": 1 },
  "models": []
}
```

The `models` array lists the task name, provider, model, and selection source
for each predicted selection.
`outcome` is `failure` when any finding is an error or a warning, else
`success`; `file` is `null` when the root document could not be resolved. Each entry of
`diagnostics` is the record Darkmatter's `md --output json` uses (see
[Darkmatter's data contracts](darkmatter/docs/cli/data-contracts.md)), so a
script tells findings apart by `code`, never by message text. Every failure
the check meets, even a root document that cannot be read or an invalid
configuration, is a finding in this one report.

For a selected list such as `./steps.yaml -> rows::map(candidate, prompt)`,
a missing prompt points to the `candidate` value that supplied the path,
and its trail ends at `rows[0].candidate` for the first row. The task heading
names `rows[0]`. For a standalone task, the trail keeps the outer `task:`
reference and then names the field in the task file.
When a default supplies the reference, the trail names `template.prompt`.
A computed list gives the list declaration as context when its generated
rows have no authored position.
When `map(incoming, sequence)` moves an inline list into the plan, a child
key warning such as `wth` points to the key under `incoming`. A row-name
expression like `template(sequence[0].name)` still permits that suggestion.
If the expression reads `sequence[0].wth` or `sequence[0].with`, changing
the spelling could change the expression's result, so the check suppresses
the suggestion.
Block and inline YAML use the coordinates of the authored token when available.
A direct `kind: sequence` YAML file with `prompt: 42` reports one task error.
Fixing the prompt clears that error even if the document has a separate
invalid field.

| Situation | Exit | Output |
|---|---|---|
| No finding, or only `info` findings | `0` | report and previews (or one JSON report) |
| Any `error` finding | `2` | the full report and previews (or one JSON report) |
| Warnings without errors | `1` | the full report and previews (or one JSON report) |
| A refused command line (`--json` without `--dry-run`, `--dry-run-shell`, a provider switch before the file) | `2` | the usage message on stderr; no report and no JSON |

A refused argument at parse time prints a usage message. A flag and setter
conflict found after reading the file appears in the dry-run report.

`--dry-run-shell` was removed. It is a usage error, with or without
`--dry-run`:

```text
error: `--dry-run-shell` was removed. Dry runs skip commands.
  hint: use `--dry-run` to check and preview, or run the command without it
```

## Flags

Flags shared with `compose`:

| Group | Flags |
|---|---|
| Provider | `--claude`, `--codex`, `--gemini`, `--goose`, `--kimi`, `--opencode`, `--qwen`, `--provider <NAME>`, `--exclude <PROVIDER>`, `-m`/`--model <MODEL>`. A provider flag conflicts with an `agent` setter and a model flag conflicts with a `model` setter. |
| Session | `-y`/`--yolo` (the provider's permission bypass, also set by `CLAUDINE_YOLO`), `-i`/`--interactive`, `--no-interactive`, `--sandbox`, `--include <ENV_NAME>` |
| Timeouts | `-t`/`--timeout <DURATION>`, `--step-timeout <DURATION>`, `--stall-timeout <DURATION>` |
| Loops | `--max-iterations <N>` (caps every loop's iterations, overriding `loop.max`; `CLAUDINE_MAX_ITERATIONS` applies when the flag is absent), `--on-rate-limit pause\|abort\|continue` (overrides `loop.on_rate_limit` in a looping prompt document) |
| Resources | `--mcp`, `--use <ID,…>`, `--strict`, `--repo` |
| System prompt | `--append-system-prompt`/`--asp <FILE>`, `--replace-system-prompt`/`--rsp <FILE>` |
| Output | `-q`/`--quiet`, `--silent`, `--perf` (`-o`/`--output` is refused; see [What Claudine Writes](../topics/output.md)) |
| Values | `--set <JSON>`, `--operation`/`--op <OP>` |
| Rehearsal | `--dry-run` (exit 0 clean or info-only, 1 warnings only, 2 errors), `--json` (with `--dry-run`) |

`-y` is `--yolo`, not "answer yes". It requests each provider's own
permission bypass for every task that launches one, and approves no shell
command: `shell:` tasks and the commands in task documents still need saved
rules, or answers on a terminal, before the first task (see
[Pre-Flight — YOLO and unattended runs](claudine/docs/topics/pre-flight-checks.md#yolo-and-unattended-runs)).
It does not skip the provider review screen. To request the bypass from the
file instead, author `yolo: true` in the sequence; its tasks inherit it (see
[Sequences — Provider permission bypass](claudine/docs/topics/flow-control/sequences.md#provider-permission-bypass-yolo)).

## Performance report

`--perf` prints one combined report after the sequence summary:

- **CLI Overhead**: startup timings captured when the sequence starts.
- **Composition Report**: merged across every step that composed a document.
- **Agent Execution**: total launches and time, with first-response latency
  averaged across steps. The note line gives both the average and the
  minimum latency.

An interrupted run, or one stopped by a step failure, still prints the report,
with a `partial sequence metrics` note. `--perf` overrides `--quiet` and
`--silent`.
