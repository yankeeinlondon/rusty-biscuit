---
kind: canonical-documentation
---

# Sequences in Claudine

A **sequence** runs an ordered list of *steps*. Each step runs one unit of
work, and later steps can see what earlier steps produced.

Use a sequence when work must happen in order, and a group when independent
tasks can run concurrently. Either can contain the other. Each container has
its own lifecycle and returns one value to its parent: an array for a sequence,
or a dictionary keyed by leg name for a group. Read the active container through
`seq` or `group`; ordinary document properties remain under `fm`.

![sequence overview](sequence-overview.png)

```sh
claudine sequence <file> [key=value ...]
```

## Run one Markdown action for each state

Put the prompt in a Markdown document and give each row a name. Other row
fields are available through `seq`.

```markdown
---
sequence:
    - name: draft
      audience: maintainers
    - name: publish
      audience: users
---
Prepare the {{ seq.name }} notes for {{ seq.audience }}.
```

A non-null document-level `prompt:` uses inline composition. A body,
`prologue:`, or `epilogue:` supplies the compose prompt when `prompt:` is
absent or null. An empty list still requires a prompt source. The code
`sequence/missing` points to the `sequence:`
declaration when the source is missing. With an inline list, expression,
shell source, or explicit data selection, Claudine can check for a declared
prompt before `initialize`. For a whole-file reference, it checks when
preflight reads and classifies the file. A whole `kind: sequence` file
or an unkinded file with a top-level `sequence:` keeps its executable tasks
and can run without a Markdown prompt.

Keep executable fields such as `shell:` and `prompt:` in YAML tasks.
Claudine reports `sequence/not-allowed` on every offending
Markdown row or template key it can observe, including a key set to null.
A YAML task can call the Markdown document with either `prompt: ./review.md`
or `sequence: ./review.md`. The child runs its own container lifecycle and
returns the array of row outputs. For example, save the Markdown above
as `review.md` and call it from this YAML workflow.

```yaml
kind: sequence
sequence:
    - name: review
      prompt: ./review.md
    - name: check
      shell: just check
```

The child starts with its authored frontmatter and inherits the caller's
values for every key it leaves unset. Properties the caller's schemas declare
`isolated` stay at the call edge; the child's own schema does not filter what
it receives. Explicit task inputs under `with:` and invocation setters can
supply an isolated property. The full order is in the
[precedence diagram](flow-control-reference.md#precedence).

Use `claudine sequence ./review.md --dry-run --json` to check the
sequence without launching it. Each forbidden key gets its own diagnostic
at the original row. A refused row has no prompt preview, and the report
can still preview a readable sibling. Markdown state rows that depend on
`initialize` writes or on a shell command stay deferred. If a Markdown
document calls a whole executable workflow, supply its inputs as setters
to preview its tasks. For example, if the caller sets `research_prompt`
in `initialize`, run `claudine sequence ./fleet.md --dry-run research_prompt=./research.md`.
An authored inline row or
template action is refused before lifecycle entry. A forbidden key first
found while evaluating a sequence expression is reported in preflight,
after `initialize` and before any row runs. A local list finding names
both the source key and the Markdown reference that uses it.

## Container grammar

A task can declare a nested `sequence:` list or a file reference using the
same `-> offset` and `::operator` suffixes as a sequence source. Use it
as the task's only [executable field](#steps-and-tasks).

```yaml
sequence:
    - name: validate
      sequence:
          - name: check
            shell: just check
      failure:
          - warn: Validation failed
```

Nested containers execute recursively. An empty nested list returns an empty
array and still runs its container lifecycle. Only an inline list can carry container lifecycle events
on its task; a reference carries those events in its referenced document.
The same holds for the container declarations `$schema`, `$state`, and
`template:`: an inline list's task may declare them, and a referenced
document declares its own (see
[Each sequence owns its own declarations](#each-sequence-owns-its-own-declarations)).

### Container handlers are checked first

A handler that misuses an error's fields is found before any task runs, both in
a dry run and in a real one. It makes no difference whether the handler is
written inline or in a referenced sequence, group, or task file:

```yaml
# live.yaml, called by a task's `sequence: ./live.yaml`
kind: sequence
failure:
    - when: "err.code == 'shell/failed' && err.detail.exit_code != null"
      then:
          - warn: "{{ keys(err.detail.exit_code) }}"   # refused: a number has no keys
sequence:
    - name: check
      shell: just check
```

The error names the line in `live.yaml`. See
[Guard `detail` before you read it](darkmatter/docs/topics/lifecycle/error-handling.md#guard-detail-before-you-read-it)
for how to write the guard.

A container's `loop:` goes in one of three places: on a group object beside
`tasks:`, at a sequence document's root beside `sequence:`, or on an inline
nested sequence's task entry beside `sequence: [ … ]`. The block uses the
[loop grammar](./looping.md#frontmatter-shape) and is checked when the
sequence is resolved (a group file's when preflight loads it). The container
then repeats by the same rules as a document: `initialize` once, `start`, its
children, its terminal event, and `finalize` each pass, then the loop gate;
see [Composition Looping](./looping.md#iteration-semantics) for the pass order,
results, and retries inside a looping container.

```yaml
sequence:
    - name: retry-build
      loop: { until: "built", max: 3 }   # inline nested sequence: repeats its steps
      sequence:
          - name: build
            shell: just build
    - name: lint
      shell: just lint
      loop: { until: "clean" }           # error: a shell task takes no `loop:`
```

### What a referenced sequence reads

A child starts with the state it authors. Its caller supplies its live
frontmatter beneath that, the call's `with:` values above it, and scoped
defaults for whatever is still unset. The same
[precedence](flow-control-reference.md#precedence) applies to an inline
child, a `sequence:` file call, or a `prompt:` call into a sequence. The child
passes its resulting state on to its own tasks.

Start with a nested sequence:

```yaml
# plan.yaml
kind: sequence
rank: 2
sequence:
    - name: inspect
      sequence:
          - name: show
            shell: "echo {{ rank }}"
```

To move the list out, keep the call's name and change its executable to
`sequence: ./inspect.yaml`. Put the same list in the new file:

```yaml
# inspect.yaml
kind: sequence
sequence:
    - name: show
      shell: "echo {{ rank }}"
```

Both calls print `2`. If `inspect.yaml` authors `rank: 1`, the child keeps
its own value and prints `1`; to force `2`, write `with: {rank: 2}` beside
the file call. If the child instead declares
`$schema: {rank: number(isolated)}` and leaves `rank` unset, it still reads
the caller's `2`: only a sender's schema withholds a value, and the child's
marker stops `rank` from reaching the child's own tasks. To keep `rank` in
`plan.yaml`, mark it isolated in `plan.yaml`'s schema.
The same inputs are visible in the child's lifecycle events, loop controls,
and steps. A call-site override stays inside the child. A runtime `set`
writes back to the invocation, so the enclosing sequence sees it afterward,
and later steps inherit the new value unless they author their own.

An informal list referenced from a Markdown root supplies state rows to
that Markdown document's action. For example, `sequence: ./names.yaml`
with `[{name: Anne}]` renders `{{ seq.name }}` as `Anne` in the owning
Markdown body. A whole `kind: sequence` file, or an unkinded mapping
with `sequence:`, has its own executable sequence scope. Its templates
read its effective frontmatter. A research fleet can supply a template
input such as `research_prompt` through its root `initialize`; to
preview without firing the hook, pass `research_prompt=…` as a setter.

A referenced document is prepared, and judged by its own `$schema`, each time
it runs, not only when the sequence launches. Its events and steps read its
**prepared** values: a schema default fills a property the document leaves
unset, and a value is converted to the type the schema declares. A directly
run document's own events read its prepared values the same way: its
`initialize` reads them under the caller's values (a required input may still
be missing then, and `initialize` may supply it), and each `start` prepares
them again with every value written or collected since, so a derived
property an `initialize` write feeds reads the new value from `start` on.
Pre-flight binds a `shell` command to the same prepared values, so
`shell: "echo {{ who }}"` under `$schema: { who: string(default(ada)) }` is
approved, and runs, as `echo ada` on every route. The schema
then judges the effective inputs as they stand at that moment, so a value an
earlier task wrote is checked too. Given `sub/check.yaml`:

```yaml
kind: sequence
$schema:
    rank: number(required)
rank: 1
sequence:
    - name: observe
      shell: echo observed
```

a root that runs `- { name: change, side_effect: { set: { rank: bad } } }`
and then references `sub/check.yaml` fails naming `/rank` and
`sub/check.yaml`, and `observe` never runs, exactly as running the child
directly with the same write does. When the check runs depends on how the
document is reached:

| Reached as | Judged |
| --- | --- |
| A nested task, a group leg, or a `kind: task` file | When the container starts: after its own `initialize`, so that event can still supply or correct a value; again at each loop pass and retry |
| A root `sequence: child.yaml` | At each root step, as a directly run document is |

A refusal fails the referenced document before any of its rows run. A started
container still runs its `failure` and `finalize` events, and the enclosing
sequence handles the failed task as it handles any other. A document with no
rows is judged all the same. No check runs between the rows of one pass: a
value a row writes is judged at the next entry. This is a different thing
from an inline container's `$schema`, which is only a check and never
converts or defaults a value (see
[Sequence documents](#sequence-documents-schema-state-and-template)).

A relative file value is resolved from the folder of the file that wrote it.
If `nested/child.yaml` declares `spec: file(required;eager)` and writes
`spec: work/spec.md`, Claudine looks for `nested/work/spec.md`, wherever the
root that references it lives. A setter such as `spec=notes/spec.md` is
resolved from the directory the caller supplied it in.

Once a schema has selected the file, the value is bound to it. The child
reads the file's path from the repository root (`nested/work/spec.md`), and
its file operations, such as `absolute(spec)`, `::file {{ spec }}`, or a
task `with: { spec: "{{ spec }}" }`, open the selected file even when a file
of the same name sits beside the child. An inline `sequence: [ … ]` and the
same list moved into its own file and called as a task receive the binding
the same way. See
[Composition — Spelling and identity](../composition.md#spelling-and-identity)
for an example with a same-named neighbor.

The references its steps make follow the same rule. Given `sub/child.yaml`
beside `sub/draft.md` and `sub/brief.md`:

```yaml
kind: sequence
sequence:
    - name: draft
      prompt: ./draft.md          # sub/draft.md
      with:
          brief: ./brief.md       # sub/brief.md, if draft.md types it as a file
```

`./draft.md` and `./brief.md` resolve in `sub/`, and so do a step's `task:`,
`sequence:`, and `group:` files, whether you run `sub/child.yaml` directly,
name it from a root (`sequence: sub/child.yaml`), or nest it as a task. A
root that names a whole document this way still runs its rows as the root's
own steps, numbered and in the child's order, and those rows read the root's
state wherever the referenced document leaves a key unset, as a nested call
would. What the root's `initialize` wrote is part of that state: the
referenced document's own value outranks it, and a write one of its rows
makes is its own value for the rows after it:

```yaml
# root.yaml
kind: sequence
initialize: [{ set: { rank: 8, colour: red } }]
sequence: ./sub/child.yaml
```

```yaml
# sub/child.yaml
kind: sequence
rank: 1
sequence:
    - { name: show, shell: "echo {{ rank }} {{ colour }}" }   # echo 1 red
    - { name: bump, side_effect: { set: { rank: 5 } } }
    - { name: again, shell: "echo {{ rank }}" }                # echo 5
```

The command a row is approved with, the command it runs, and its `when:`
guard all read these values.

Two known limits apply to a file that has already been selected:

- The rows of a document a root `sequence:` names read that document's
  values, the files it selected and those it inherits from the root
  included, as text without their bindings. A file operation in such a row,
  or a task `with: { spec: "{{ spec }}" }` that copies one, finds the text by
  ordinary lookup, so a same-named file can be chosen instead. A relative
  path the row writes itself, such as `with: { spec: ./spec.md }`, still
  resolves beside the referenced document as usual, and calling the
  document as a task (`- { name: child, sequence: ./sub/child.yaml }`)
  passes the bindings.
- Pre-flight approval of the lifecycle shell commands of a document a task
  references is computed without the bindings. A placeholder that reads a
  passed file through a file operand, such as `{{ absolute(spec) }}`, is
  approved as ordinary lookup from that document resolves it, which can
  differ from the command its event runs when that document has a
  same-named neighbor.

This applies when the reference names a whole sequence document: a Markdown
file with `sequence:`, or a `kind: sequence` YAML, JSON, or JSON5 file,
including one reached through a group leg or an external `task:` file. A
reference with an `-> offset` or `::operator` suffix selects a list of steps
rather than a document, so like an inline list it reads the frontmatter of the
document that authored it. Group files carry no document properties; a group's
own values are its `variables`, read through `group`.

Groups are concurrent: omit `execution:`. Both `execution: parallel` and
`execution: serial` are removed grammar; ordered work uses a nested
`sequence:`. Every group leg requires a unique, nonempty string `name`.
Group `variables:` may not shadow `legs`, `succeeded`, `failed`, or
`cancelled`. Group `fail_fast` is a boolean, defaults to `true`, and rejects
null or quoted boolean strings.

Task `setup:` and `teardown:` are removed. Put `initialize`/`start` and
`finalize` on the prompt document or wrap work in an inline sequence.
A sequence document's `fail_fast:` and `--fail-fast` are removed; failure
handling belongs in lifecycle events. No `CLAUDINE_FAIL_FAST` value is
injected into child sessions. The `cancelled:` lifecycle event accepts an
empty stack as an explicit cancellation opt-in; null is an error.
Container recovery uses `retry` or `proxy`; `resume` requires a live provider
session and is an error on a container. See [Cancellation](#cancellation) for
sibling failure and Ctrl-C cleanup.

## The two meanings of `prompt`

A Markdown document's root `prompt:` supplies inline prompt text, such as
`prompt: "Summarize {{ seq.name }}."`. A YAML task's `prompt:` names a
Markdown file to run, such as `prompt: ./review.md`.

## Steps and tasks

There is one execution model. A **task** is the atomic executable unit; a
**step** is an entry in the `sequence:` list — its state, plus optionally the
task fields.

A task declares **exactly one** executable field:

| Field | Runs |
|---|---|
| `compose: <file-ref>` | The referenced compose document, composed and sent to the agent; any other [document class](#document-classes) is refused |
| `inline-compose: <file-ref>` | The referenced inline-compose document, run inline; any other [document class](#document-classes) is refused |
| `prompt: <file-ref>` | The referenced compose document, inline-compose document, or child sequence, as determined by its [document class](#document-classes) |
| `shell: <string \| string[]>` | One or more shell commands |
| `side_effect: <action>` | One Darkmatter side effect, written as a one-verb lifecycle dictionary in short or long form (`side_effect: { set_frontmatter: ["state.md", "status", "done"] }`). A call such as `side_effect: set_frontmatter('state.md', 'status', 'done')` is refused here; calls belong in lifecycle stacks |
| `group: <group-ref \| inline group>` | A [group](#groups) |
| `sequence: <list \| file-ref>` | An ordered nested container returning an array |
| `task: <file-ref>` | An externalized `kind: task` file |

Declaring two is a typed error naming both fields.

A step with **no** executable composes a prompt from its document. At the top
level that is the invocation document, even when `sequence: ./tasks.yaml`
loads the rows from a separate file. A nested body step uses its enclosing
Markdown sequence document. Authored `prologue:` and `epilogue:` sections can supply
the entire prompt, including for a top-level step in an invoked YAML document.
The list file still owns its rows, schema, and sequence state. A dry run uses
these same prompt and list boundaries. Body steps take caller setters and
document state. Put `with:` on a `prompt:` task to supply that task's inputs.

### Task options by executable

Optional task fields include `name`, `with:`
(frontmatter values for the task's target; see
[Task inputs](#task-inputs-with)), `default-values:` (fallback values for
the target), `timeout:` (per shell command), `operation:`, `flow:`, and
`when:` (any task with an executable; see [Task guards](#task-guards-when)).
Which options a task takes depends on its executable and on how that
executable is written:

| Executable or step form | `name` | `when` | `with` | `default-values` | `operation`, `flow` | `timeout` | `loop`, container events, `$schema`, `$state`, `template` |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `compose: <file-ref>` | yes | yes | yes | yes | yes | no | no |
| `inline-compose: <file-ref>` | yes | yes | yes | yes | yes | no | no |
| `prompt: <file-ref>` targeting a compose or inline-compose document | yes | yes | yes | yes | yes | no | no |
| `prompt: <file-ref>` targeting a child sequence | yes | yes | yes | yes | no | no | no |
| `sequence: <file-ref>` | yes | yes | yes | yes | no | no | no |
| `sequence: [ … ]` (inline list) | yes | yes | yes | yes | no | no | yes |
| `shell: <cmd \| cmd[]>` | yes | yes | no | no | no | yes | no |
| `side_effect: <action>` | yes | yes | no | no | no | no | no |
| `group: <group-ref \| inline group>` | yes | yes | no | no | no | no | no |
| `task: <file-ref>` | yes | yes | no | no | no | no | no |
| no executable (runs the document body) | yes | no | no | no | no | no | no |

A group leg follows the row of its own executable, with the same call
precedence over the group's start snapshot. When `prompt:` resolves to a
sequence, Claudine ignores any `operation` and `flow` defaults from the group.
A `task:` reference is
fixed where it is written: put `with:`, `default-values:`, and the other
options inside the `kind: task` file, beside its executable.

Any other option is refused with `sequence/not-allowed`, located
at the option, before its value is judged. For example, this task file fails
at `sequence[0].with`, not with a complaint that `5` is not a mapping:

```yaml
kind: sequence
sequence:
    - name: build
      task: ./build-task.yaml
      with: 5          # sequence/not-allowed: a `task:` takes `name` and `when`
```

An option is refused by presence, so `with: null` on a `task:` is refused
too. A retired task key (`setup:`, `teardown:`, `execution:`, `fail_fast:`)
keeps its removed-key error, which names its replacement, and container
events and declarations keep their own placement errors.

Write `default-values:` as a mapping on a sequence document, a task that
accepts the option, or a prompt document. Omit it or write
`default-values: {}` to supply no fallbacks. An entry such as
`default-values: {model: null}` supplies no fallback for that key. A null
or other non-mapping declaration produces `sequence/invalid-type` (reason
`default_values_not_mapping`), and a reserved key such as `seq`, `index`,
or `template` produces `sequence/not-allowed`, at the property that wrote
it and before that document or task launches. A prompt task's document is
judged by the sequence's pre-flight, so no task runs. The sequence file's
own schema types a task's `default-values` as a mapping too, so a list or
scalar on a task row is also reported as `parameters/invalid-type`
(reason `type_mismatch`) at `/sequence/0/default-values`; a `null` passes
that schema and is only `sequence/invalid-type`. A handler for a malformed
declaration should match either code. See [Task inputs](#task-inputs-with)
for precedence and examples.

```yaml
kind: sequence
sequence:
    - name: alpha
      prompt: ./research.md
      topic: parsing
    - name: run-tests
      shell: just test
    - name: review
      prompt: "@prompts/review.md"
      topic: parsing
      with:
          topic: "{{ seq.topic }}"
    - name: build-phase
      group: build-group@my-catalog.yaml
```

### Document classes

A `compose:` or `inline-compose:` task runs only the kind of document it
names. Claudine reads the class from the target's file format and its own
authored frontmatter, never from values a caller passes; a key holding
`null` counts as absent.

| Runnable class or list source | How it is recognized | `compose:` | `inline-compose:` | `prompt:` | `sequence:` |
| --- | --- | --- | --- | --- | --- |
| Compose document | Markdown with neither `sequence` nor `prompt` | runs it | refused | composes it | refused |
| Inline-compose document | Markdown with `prompt` and no `sequence` | refused | runs it inline | runs it inline | refused |
| Compose sequence | Markdown with `sequence` and no `prompt` | refused | refused | calls the sequence | calls the sequence |
| Inline sequence | Markdown with `sequence` and `prompt` | refused | refused | calls the sequence | calls the sequence |
| Whole list document | YAML with `kind: list` | `sequence/not-allowed` | `sequence/not-allowed` | `sequence/not-allowed` | `sequence/not-allowed` |
| Data sequence | YAML (`.yaml`, `.yml`, or no extension), JSON, JSON5, JSONL, NDJSON | refused | refused | calls the sequence | calls the sequence |

An unsupported file format is refused. The table describes whole-file calls.
A `sequence:` offset or operator can select data out of a source. A refusal is
`sequence/invalid-type`, located at the executable, in the dry run
and in the real run's pre-flight alike:

```yaml
# review.yaml
kind: sequence
sequence:
    - name: review
      compose: ./notes.md      # notes.md has `prompt:`, so it is an inline-compose document
```

```text
$ claudine sequence review.yaml --dry-run
Dry run of review.yaml (no commands run)

task review (sequence[0])
  ■ Error: Invalid Sequence Value Type (sequence/invalid-type)
  ┃ `compose:` cannot run `./notes.md`: it is a document of the inline-compose
  ┃ class.
  ┃
  ┃ Run it with `inline-compose:`, or with `prompt:` to choose the operation
  ┃ from the document's class.
  ┃
  ┃ review.yaml:5:16
  ┃ ▶       compose: ./notes.md      # notes.md has `prompt:`, so it is an inli…
  ┃                  ^

  ℹ not checked: provider, inputs (the task could not be read)
```

The `--json` report names the finding's code, `sequence/invalid-type`,
its `detail.reason` is `operation_mismatch`, and `detail.class` names the
class it found (`compose`,
`inline-compose`, `compose-sequence`, `inline-sequence`, `data-sequence`, or
`null` for an unsupported format).

Change the key to `inline-compose:` (or `prompt:`, which follows the class).
Only presence decides the class: `prompt: 5` still makes an inline-compose
document, and the value's type is then judged where the document is
prepared. A `sections:` key does not yet select inline-compose.

The target of `compose:`, `inline-compose:`, and `prompt:` is a plain file
reference. `sequence:`'s `-> offset` and `::operator` suffixes are refused
there (`sequence/not-allowed`), and so is a whole `$( … )`
expansion; an `->` or `::` inside quotes or inside `{{ … }}` is ordinary text.

A task target can come from a frontmatter expression. Claudine classifies a
target as soon as it can resolve the path. For example, the second task here
resolves its target after the first task sets it.

```yaml
sequence:
    - name: pick
      side_effect: { set: { next: ./checks.yaml } }
    - name: run
      sequence: "{{ next }}"
```

At its turn the expression must produce a file reference. The resolved
target goes through the same class, cycle, and shell approval checks as a
literal target. Use `sequence:` if the reference selects an offset or uses
an operator. A dry run reports a target it cannot read yet as
`dm.check.not_checked`.

### Task inputs (`with:`)

Use a task’s `with:` to set top-level frontmatter for the document or
sequence it calls. Those values apply to that call.

```yaml
# sequences/review.yaml
kind: sequence
sequence:
    - name: review
      prompt: "@prompts/_reviews/feature-review.md"
      with:
          spec: "{{ spec }}"
          notes: ./notes/review-hints.md   # sequences/notes/review-hints.md
```

- **When it evaluates.** At the task's turn, against the sequence's live
  state (step values, `seq.*`, runtime `set` writes, `ctx.*`, `env.*`); a
  group leg reads the group's start snapshot. A value that is exactly one
  `{{ … }}` keeps the expression's type; text around a span makes a string.
  If an expression needs a task-time value such as `seq.outputs`,
  preflight defers reads of that input until the task can evaluate it.
  The first value that fails stops the task before its document is composed
  (`LifecycleWithEvaluationFailed`, located at the task's `with`).
- **Precedence.** Invocation setters (`key=value`, `--set`) win over the
  task’s `with:`, which wins over the target’s authored values, which win
  over the caller’s live state (its frontmatter, what it inherited, and its
  runtime writes). When those layers leave a property unset, Claudine tries
  the task’s `default-values:`, the caller sequence’s own defaults, the
  defaults it received from its own callers nearest first, the target’s
  document-local defaults, then schema defaults. The
  [precedence diagram](flow-control-reference.md#precedence) shows the
  whole order.
- **Isolation.** Only the caller decides. A key that any schema governing
  the caller marks `isolated` (Darkmatter's baseline, Claudine's registered
  schemas, or the caller's own `$schema`) is withheld from inherited state
  and inherited fallback entries. The target's schema does not filter what
  it receives; its markers apply to the calls it makes. Explicit `with:`
  and invocation setters can still supply an isolated key. `seq`, `group`,
  `loop`, and a step's generated fields belong to the sequence plan and
  never travel as frontmatter; an ordinary property named `index` is passed
  like any other.
- **Relative file inputs keep their authoring directory.** If
  `tasks/pick.yaml` writes `set: {spec: ./spec.md}`, a later document that
  types `spec` as `file` reads `tasks/spec.md`. Defaults and `with:` inputs
  also resolve from the file that supplies them. CLI setters resolve from
  the launch directory. Values typed as ordinary strings stay strings.
- **A selected file passes as that file.** `spec: "{{ spec }}"` copies a
  file the sequence's schema already selected, so the target reads the same
  repository-relative text and opens the same file, even when a file of
  that name sits beside the target. An explicit `with:` value outranks a
  default the target declares for the property; a default the target does
  use resolves from the target. Writing the same text as a plain string
  (`set: {spec: "sub/mod.md"}`) drops the binding, and the value is found
  again by ordinary lookup from the file that wrote it.
- **Where to write it.** Use it beside `compose:`, `inline-compose:`,
  `prompt:`, or `sequence:`. A child sequence’s own defaults take
  precedence over incoming defaults for the tasks it calls. On `shell:`,
  `side_effect:`, `group:`, or `task:` the option is refused. A
  `task: file` reference cannot carry one beside it; put `with:` inside the
  task file beside its executable. The dry-run report names that file when
  it suggests supplying an input there.
- **Shape.** `with:` must be a mapping of static keys: `null`, a list, or a
  scalar is `LifecycleWithNotMapping`, one whole-value
  `with: "{{ payload }}"` is `LifecycleWithWholeMapping`, and a key holding
  `{{ … }}` or `$( … )` is `LifecycleWithDynamicKey`. `with: {}` is the same
  as no `with`.

Preflight refuses reserved keys in `with:`, including generated fields such
as `index`, lexical bindings such as `seq`, and declarations such as
`default-values`. For example, `with: {seq: review}` produces
`sequence/not-allowed` at `with.seq`. When handling the error in
a lifecycle stack that receives it, match the code and use `err.detail.key`
to name the input to rename.

```yaml
failure:
  - when: "err.code == 'sequence/not-allowed' && err.detail.reason == 'with_reserved_key'"
    then:
      - say: "Rename the input {{ err.detail.key }}."
```

For a direct prompt task, the first defined value wins in the order the
[precedence diagram](flow-control-reference.md#precedence) shows: invocation
setters, the task's `with:`, the prompt's own frontmatter, the caller's live
state, then the fallbacks. Models have their own
[selection tiers](../composition.md#model-resolution).

A null entry in the mapping clears the defined value: the prompt's own value
and the caller's are both masked, so lookup starts with the fallback layers.
Here `review` uses `claude` even when the prompt authors an agent of its
own.

```yaml
agent: codex
default-values: { agent: claude }
sequence:
    - name: review
      prompt: ./review.md
      with: { agent: null }
```

`params:` is not a task field. On a step it is ordinary step data, read as
`seq.params` like any other key.

Evaluation installs the mapping as a whole. If one value fails, none of its
other values becomes visible to the child, and no child launches. For example,
the following task fails at `with.notes`; it does not first install `phase`:

```yaml
sequence:
    - name: review
      prompt: review.md
      with:
          phase: 2
          notes: "{{ no_such_function() }}"
```

The child receives the evaluated values as data. Text produced by an expression
is not evaluated again just because it contains `{{ ... }}` or `$( ... )`.
File values retain their authoring origin through retry and proxy transitions;
the target's effective schema decides whether and how to resolve them. See
[Caller File Provenance and Materialization](../composition.md#caller-file-provenance-and-materialization)
for eager files, missing lazy files, remote URLs, and ambiguous file/string
unions.

A `with:` value replaces the document's own, so a finding about it never
points at the line it replaced. If `review.md` writes `prologue: ./intro.md`
and the task passes `with: { prologue: ./clip.md }`, a missing `./clip.md` is
reported, in the dry run and the real run alike, at `review.md` with no line,
and its message ends by naming the supplier: "the value came from the
task's `with.prologue`". A
caller setter (`prologue=./clip.md`) is named the same way, as the
command-line setter. Remove the `with:` entry and the same missing target is
reported at `review.md`'s own `prologue:` value.

Every check made before a task runs reads the value the task will compose
with, by the precedence above: the dry run, and the real run's pre-flight,
which approves the prompt's shell commands. With
`with: { target: ./missing.md, word: draft }` on a task whose prompt holds
`::file {{ target }}`, running
`claudine sequence s.yaml target=./intro.md word=final` never reads
`missing.md`, and pre-flight approves `::shell echo final`.

### Provider permission bypass (`yolo`)

`yolo` passes to tasks like any other value. A sequence that authors
`yolo: true` requests the provider's native permission bypass for every task
document that leaves `yolo` unset, through nested sequences too. Keep one task
supervised by giving its document `yolo: false`, or turn the bypass off at the
call with `with: { yolo: false }`:

```yaml
# pipeline.yaml
kind: sequence
yolo: true
sequence:
    - name: implement
      prompt: ./implement.md      # authors no `yolo`: launches with the bypass
    - name: rulings
      prompt: ./rulings.md        # authors `yolo: false`: stays supervised
    - name: summary
      prompt: ./summary.md        # whatever it authors, this call turns it off
      with: { yolo: false }
```

`--yolo` and `CLAUDINE_YOLO=true` outrank all of these for the whole run. A
task document that authors `yolo: true` keeps it under a `yolo: false`
sequence. The bypass applies only to the provider: the sequence's `shell:`
tasks and every command its documents run still need approval before the
first task (see [Pre-Flight — YOLO and unattended runs](../pre-flight-checks.md#yolo-and-unattended-runs)).

### Task guards (`when:`)

A `when:` beside a task's executable decides, at that task's turn, whether the
task runs at all:

```yaml
sequence:
    - name: stage
      when: "stage == 'all'"          # stage=all on the command line runs it
      shell: git add -A
    - name: review
      when: "length(seq.outputs) > 0"
      prompt: "@prompts/review.md"
```

- **Where it goes.** On every sequence step and group leg that has an
  executable (`compose:`, `inline-compose:`, `prompt:`, `shell:`,
  `side_effect:`, `group:`, `sequence:`, or `task:`), beside that
  executable. A step without an executable, which runs the document body,
  takes no guard (`sequence/not-allowed`: "`when` guards a task
  and goes beside its executable; a step that runs the document body takes no
  guard"). A `when:` at a sequence document's root, or on a group object, is
  also an error (`WhenMisplaced`); put it beside `group:` on the task.
- **What it must be.** A non-empty string that parses as a condition
  expression, the same surface as a lifecycle item's `when`. `null`, a
  boolean, a number, a list, a map, `""`, or an unparsable expression is a
  typed error naming the task's property (`sequence[0].when`). It is a task
  option, never step state. The shipped schema types it `expression` on
  every step and leg, so the editor treats it as it treats a lifecycle
  `when`: completion and hover for what it reads (`current.claudine_pid`
  included), and an empty or unparsable guard, or a call such as
  `keys(current.claudine_pid)`, is flagged while you type. A `when` key under
  `with:` is data the task passes on, not a guard.
- **What it reads.** Live state at the task's turn: the task's frontmatter
  values (document values, caller setters, and runtime `set` writes), `seq`,
  `loop`, and `group`. Truthiness is a lifecycle `when`'s. A guard is
  read-only and runs no shell.
- **False means skipped, not failed.** Nothing is composed or launched, no
  lifecycle event fires, the task's own loop runs zero times, and nothing is
  appended to `seq.outputs`. In a group the leg's outcome is `skipped` with a
  null output. A root step prints `` step N/M skipped (`when` was false) ``;
  a group breakdown shows `skipped`.
- **Inside a loop** the guard is evaluated again on every pass of the
  enclosing loop. A guarded looping container that runs starts its own loop
  from a fresh count.
- **Concurrent legs** read their group's start snapshot: runtime values are
  frozen when the group starts, even for a leg admitted later under
  `max_parallel`. File reads, such as `frontmatter('state.md', 'status')`,
  stay live.
- **An expression error fails the task**, located at the guard
  (`TaskWhenEvaluationFailed`: "task guard `<path>.when` could not be
  evaluated"). It is never read as false. A root step's runtime location reads
  `tasks[N].when`.

A guard never hides a task from [static preflight](#phase-1--static-preflight):
a task whose guard will be false is still validated, and its shell commands are
still approved before step 1.

**What a guard proves to its task.** Pre-flight does use what the guard proves
for the values the sequence itself evaluates for that task: its `shell:`
command and its `with:` values. A value the guard proves present may be
missing before step 1:

```yaml
sequence:
    - name: tag
      when: "release_tag"
      shell: git tag {{ release_tag }}
```

With no `release_tag`, pre-flight passes once the shape
`git tag {{ string }}` is approved. A false guard skips the task without
reading `release_tag`. A true guard reads it when the command starts; a `null`
then fails the task with `MissingValue` and nothing launches. Without the
`when:`, the missing value fails pre-flight. Which guards prove presence, and
how equality treats a missing value, is in Darkmatter's
[What a Guard Proves](../../../../darkmatter/docs/topics/darkmatter-expressions.md#what-a-guard-proves).

- The guard reads the bindings visible when it is evaluated. The task's own
  `with:` values cannot prove their own guard.
- A `prompt:` task's document has its own schema and its own guards; the
  task's `when:` does not narrow its body. A `with:` value written as one
  `{{ … }}` that the guard proves present, but that is missing at pre-flight,
  becomes a late value of that document, checked by the document's own
  barrier.
- **Late values keep their barrier.** An ordinary late value (one reading
  `seq`, `loop`, or `group`) is still checked when its task is reached, before
  any of that task's commands run (`SequenceShellLateValue`). A value the
  guard proves present is not part of that barrier: it is checked by its
  command once the guard has selected the task. That is why a task, or a
  group member, whose guard is false is skipped without failing the barrier,
  while an unguarded late value that is missing still fails it.
- The proof lasts for that task's turn only. Every pass of an enclosing loop,
  and every retry, evaluates the guard and checks the value again.

## Step state

Every step gets a row exposed through `seq`. A bare string is shorthand for `{name: <string>}`:

```yaml
sequence:
    - one
    - two
    - one
```

normalizes to:

```json5
[
    { id: "one",   name: "one", index: 1, count: 3, is_first: true,  is_last: false },
    { id: "two",   name: "two", index: 2, count: 3, is_first: false, is_last: false },
    { id: "one-2", name: "one", index: 3, count: 3, is_first: false, is_last: true  },
]
```

Generated fields — you may read them, never author them:

| Field | Meaning |
|---|---|
| `id` | Unique per step. The dasherized `name`, suffixed `-2`, `-3`, … on collision. |
| `index` | One-based position. |
| `count` | Total steps. |
| `is_first` / `is_last` | Boundary flags. |
| `run_id` | One collision-resistant token per invocation, shared by nested sequences. |

Object steps carry whatever else you want:

```yaml
sequence:
    - name: Bob
      age: 32
    - name: Sally
      age: 36
```

### The `seq` runtime root

Read the active step through `seq`, separately from frontmatter:

| Expression | Value |
|---|---|
| `seq.name`, `seq.age` | Authored fields of the current row |
| `seq.id`, `seq.index`, `seq.count` | Unique ID and one-based position |
| `seq.is_first`, `seq.is_last` | Boundary flags |
| `seq.previous`, `seq.next` | Shallow neighboring rows; `null` at the boundaries |
| `seq.outputs` | Results committed so far |
| `seq.run_id` | Invocation token |

In string text, `The person is {{ seq }}; next is {{ seq.next }}` renders the
rows' names. A whole-value expression still yields the typed row object.
Standalone `compose` and `inline-compose` expose `seq.outputs`; their other
`seq` members are `null`.

These roots are read-only: `set` cannot assign `seq`, `group`, or `loop`.
They are not inserted into frontmatter or saved by inline-compose.
`fm.seq`, `fm.group`, and `fm.loop` always read authored document properties.

The old runtime reads `state`, `previous`, `previous_state`, `next`,
`next_state`, `outputs`, `sequence_id`, `step`, `total_steps`, `is_first`, and
`is_last` raise typed errors naming the corresponding `seq` expression.
For example, replace `{{ state.name }}` with `{{ seq.name }}` and
`{{ last(outputs) }}` with `{{ last(seq.outputs) }}`. A document that declares
its own `previous: null` still reads `previous` as ordinary frontmatter;
property presence, including supplied null values, preserves that behavior.
Explicit `fm.previous`, unrelated members such as `ctx.state`, and quoted
strings never request a retired runtime global.

Each nested sequence or group
replaces its entire same-kind root and restores the enclosing root on exit.
A sequence's own events have null step positions and expose its own outputs
and invocation token. Inner empty outputs never fall back to outer outputs.

```mermaid
flowchart LR
    A[Outer root] --> B[Inner complete root]
    B --> C[Restore outer root]
```

A group's own terminal events and loop gate expose `group.legs`, a map from
leg name to `{name, outcome, output, err}`, and the declaration-ordered
`group.succeeded`, `group.failed`, and `group.cancelled` lists. Outcome is
`succeeded`, `failed`, `cancelled`, or `skipped`; skipped legs appear only in
the map. Failed output can contain partial stdout; an unadmitted leg has
null output and retains its cancellation cause. These result fields are
empty during initialize/start/blocked, and absent inside a leg, where only
`group` variables are visible. Terminal events run after every admitted leg
settles.

### Keys you cannot author as state

Rejected with a typed error naming the offending key:

- executable and task keys — `compose`, `inline-compose`, `prompt`, `shell`,
  `side_effect`, `group`, `sequence`, `task`, `setup`, `teardown`, `with`,
  `default-values`, `when`, `timeout`, `operation`, `flow`. A step key
  named `with` or `when` is always read as the task option, never as step
  data; `params` is not on this list, so it is ordinary step data
- generated state keys — `id`, `is_first`, `is_last`, `index`, `count`, `previous`, `next`, `outputs`, `run_id`
- runtime roots — `seq`, `group`, `loop`
- sequence declarations — `$state`, `template`, and `default-values`, and
  `$schema` on any step
  but an inline container's task; they are a typed placement error (see
  [Where declarations may appear](#where-declarations-may-appear))

## Sources

`sequence:` accepts a static list, a typed expression, a shell expansion, or a
file reference.

### Source grammar

```text
sequence: <file-ref> [-> <offset.path>] [::<operator>(<args>)]
```

- `<file-ref>` keeps its full powers — relative paths, `@` magic, `&`
  repository-root, `^` repository-scoped, `~`, `vault:`, and `{{ }}`
  interpolation. Interpolation resolves **before**
  the suffix is parsed, and resolution is relative to the **authoring
  document's** context: implicit paths check its directory before the repository
  root, while explicit `./`/`../` paths stay pinned to its directory.
- `->` is a dot-notation **offset** into a YAML, JSON, or JSON5 document or
  Markdown frontmatter. JSONL and NDJSON always expose their records as the
  root list and refuse offsets.
- `::` is an **operator** on the resolved list. Exactly one per reference.
- Expression (`{{ … }}`) and shell (`$( … )`) sources produce lists directly and
  take no suffix. A value is an expression source when it is exactly one
  `{{ … }}` expression, which ends where Darkmatter's expression scanner ends
  it: a `}}` inside a quoted string does not close it, so
  `sequence: "{{ load_data(f, \"{a: {b: string}}\") }}"` is an expression,
  not a file reference.
- A stored literal token (`"{{!data:v1:…}}"`, the form Claudine uses to save
  text an agent wrote) is refused with `SequenceInvalid`. It is data, and data
  must not choose which steps run. See
  [Values an Agent Writes](../frontmatter-properties.md#values-an-agent-writes).

The suffix parser respects quoted arguments, so a path containing a space or an
`@`, and an operator argument containing a comma, all survive. A `->` or `::`
inside a complete `{{ … }}` interpolation is part of the reference, even inside
a string with an escaped quote:

```yaml
sequence: '{{ env("a\"}}::b") }}/steps.yaml -> data'   # reference + offset, no operator
```

### Operators

| Operator | Effect | Fails when |
|---|---|---|
| `map(from, to)` | **Renames** `from` to `to` (the original key is removed) | an item lacks `from`, or is a scalar — the error names the item index |
| `name(from)` | **Copies** `from` into `name` (the original is retained) | same as `map` |
| `template(expr)` | Computes `name` per item with a Darkmatter expression; the item's top-level fields shadow globals, each replacing the same-named frontmatter key whole (an item `config: {a: 1}` over frontmatter `config: {b: 2}` makes `config.b`, `fm.config.b`, and `fm['config']['b']` all `null`) | the result is null or empty |

```yaml
sequence: things.yaml -> colors.data                          # names become "1", "2", "3"
sequence: things.yaml -> colors.data::map(color, name)
sequence: things.yaml -> colors.data::name(color)
sequence: things.yaml -> colors.data::template(color + '-is-great')
```

### Data formats

YAML, JSON, JSON5, JSONL, NDJSON, and Markdown frontmatter can supply rows.
JSONL/NDJSON take operators but never an offset:

```yaml
sequence: list.ndjson::map(color, name)
```

An object that repeats a key is an error in every format. YAML reports it
itself; for JSON, JSON5, JSONL, and NDJSON, which would otherwise keep only
the last value, the error names the file, the key, and the object's path
(``duplicate key `name` at `sequence[0]` ``), plus the line for JSONL and
NDJSON. JSON5 comments remain ordinary content, and a valid next JSONL record
is unaffected by an error report about an earlier one.

### List documents (`kind: list`)

A local YAML file whose `kind` is `list` is a **list document**: a list of
rows with an optional `template:`, `$state`, and `$schema`, written once and
read by any document. Darkmatter defines the format and renders it; see
[List documents](darkmatter/docs/topics/list-documents.md) for the file
format and [Loading data](darkmatter/docs/topics/loading-data.md#lists) for
`load_data`. When a Markdown sequence references a list document whole, its
document action runs once per rendered row.

```yaml
# roster.yaml
kind: list
template:
    slug: "{{ name }}-notes"
    file: "{{ slug }}.md"
    about: "{{ topic }}"
list:
    - WezTerm
    - name: Ghostty
      slug: ghost
```

```markdown
---
topic: terminals
sequence: ./roster.yaml
---
Write {{ seq.file }} about {{ seq.about }}.
```

The two steps are `WezTerm` (`slug: WezTerm-notes`, `file: WezTerm-notes.md`)
and `Ghostty` (`slug: ghost`, `file: ghost.md`), and both have
`about: terminals`. A row's `id`, `index`, `count`, `is_first`, `is_last`,
and `sequence_id` are the step's usual [state](#step-state).

The list document uses the referencing sequence’s prepared inputs.

- **Its templates and `$schema` read the referencing document's values**:
  its prepared frontmatter, with `--set` values and `initialize` writes
  included. A key that document's schema marks `isolated` is not passed
  down, so in the example a `title` the document isolates is `null` in the
  list.
- **It is data, never a sequence document.** It brings no lifecycle events,
  no document values, and no `sequence:` of its own. A `sequence:` key in it
  is an unknown root key (`list/invalid-type`, `list/missing`, `list/unknown`), and no Claudine schema
  selects a document that declares `kind: list`, whatever Claudine keys it
  writes.
- **Its `$state` judges the same row `load_data` returns.** No run field
  is added for validation, so a closed `$state` that declares `name`, `id`,
  `index`, `count`, `is_first`, and `is_last` accepts the row on both
  readers, and one that requires `sequence_id` fails on both. The step
  still carries the run's `sequence_id` once it is planned.
- **An offset or operator reads it as plain data.**
  `sequence: ./roster.yaml -> list` reads the `list` rows as written, with
  no template filled, like any other YAML file.
- **Only YAML is a list document.** A Markdown or JSON file that declares
  `kind: list` is read as ordinary data.
- **Direct dispatch is refused.** `claudine sequence ./roster.yaml` reports
  `sequence/not-allowed` at `kind:`. An executable task targeting
  the whole file reports the same code and identifies the calling property.

A list that cannot be rendered fails the run with the underlying classification, such as
`list/invalid-type`. The error names the list file
and the property, such as `list[1].id` for the pointer `/list/1/id`, and
`err.detail` carries the fields Darkmatter documents for that code (see
[List errors](darkmatter/docs/topics/loading-data.md#list-errors)).
A dry run reports every bad row, each at its row, and still checks the rows
that render.

A `{{ … }}` slot in the list's `$state` or `$schema` that reads a file or
URL is decided like a document `$schema` slot. Under `permissions` that
`ask` about the read, `claudine sequence` asks you once for the whole run,
on a terminal that can prompt. A read nobody allowed fails the run with
`schema/not-approved/non-interactive` (or `schema/not-approved/rejected`
when it was refused), and `err.detail.reason` is a slot token:
`slot_approval_required`, `slot_denied`, or `slot_network_denied`. A dry run
never asks; it reports the list as not checked.
The same holds when a `{{ … }}` sequence source or a `::map`/`::template`
operator reads the list with `load_data`
(`sequence: "{{ map(load_data('./roster.yaml'), row => row.name) }}"`):
the read is asked about once for the run, and a read nobody allowed is
the typed cause classification.

A list or sequence-source expression that runs out of the expression
iteration budget fails with Darkmatter's `expression/runaway` or
`expression/runaway`, also when a callback such as `map(…)` met
the limit.

```yaml
blocked:
    - when: "err.code == 'schema/not-approved/non-interactive' && err.detail.reason == 'slot_approval_required'"
      then:
          - say: "The roster's schema needs a file read approved; run it on a terminal."
```

```yaml
blocked:
    - when: "(err.code == 'list/invalid-type' || err.code == 'list/invalid-value')"
      then:
          - say: "The roster needs {{ err.detail.key }}; set it with --set and try again."
```

#### Reading a whole file: list, sequence document, or data

A Markdown sequence can read a whole `kind: list` file as states. YAML
executables that target the whole list report `sequence/not-allowed`
at its `kind:` key and relate the calling property. A reference with an
offset reads the selected data without the file's list declarations.

| The reference | Read as | What runs |
| --- | --- | --- |
| `sequence: ./roster.yaml`, the file declares `kind: list` | a list document | Darkmatter renders the rows under the referencing document's values; each row is a step of the referencing sequence |
| `sequence: ./steps.yaml`, the file declares `kind: sequence`, or has no `kind` and a root `sequence:` | a sequence document | rows that carry executables, read under the file's own prepared values and judged by its `$schema` (see [What a referenced sequence reads](#what-a-referenced-sequence-reads)). Whether the file's events and `loop:` run depends on where the reference sits; see [Events of a referenced sequence document](#events-of-a-referenced-sequence-document) |
| either file with an offset or operator (`./roster.yaml -> list`, `::map(…)`) | data | the rows as written, with the [lenient](#strictness-depends-on-provenance) rules and no template |

Both whole-file routes render their rows with the same renderer, so moving
an inline list into a `kind: list` file gives the same steps: string
shorthand, ordered `template:` defaults, generated fields, then `$state`
(see [How a list is normalized](#how-a-list-is-normalized)). They differ in
whose values the templates read: a list document reads the document that
references it, and a sequence document reads its own.

##### Events of a referenced sequence document

A referenced sequence document always supplies its rows, its values, and
its `$schema`. Its lifecycle events (`initialize`, `start`, `success`,
`failure`, `cancelled`, `finalize`) and its `loop:` run only when a task
calls it. When the invoked document's own `sequence:` names the file, the
file only supplies the rows, and the invoked document's events and `loop:`
are the ones that run.

| Where the reference sits | The file's events and `loop:` |
| --- | --- |
| a task: `sequence: [{ name: steps, sequence: ./steps.yaml }]` | run, as for an inline nested sequence: `initialize` once, then `start`, the rows, and `success` or `failure`, then `finalize`, on each loop pass |
| the invoked document: `sequence: ./steps.yaml` at the top level | do not run; the rows run once under the invoked document's events and `loop:` |

Given this `steps.yaml`:

```yaml
kind: sequence
start: [{ stdout: STEPS-START }]
finalize: [{ stdout: STEPS-FINAL }]
sequence:
    - { name: work, shell: echo work }
```

a root that names it at the top level prints neither line:

```yaml
kind: sequence
start: [{ stdout: ROOT-START }]
sequence: ./steps.yaml
```

To run the file's events too, call it from a task:

```yaml
kind: sequence
start: [{ stdout: ROOT-START }]
sequence:
    - { name: steps, sequence: ./steps.yaml }
```

Pre-flight still checks the events and `loop:` of a file named at the top
level, so a malformed one is refused before any task runs even though it
never runs.

`load_data` reads the same files without running anything:

- `load_data('./roster.yaml')` of a `kind: list` file returns the rendered
  rows.
- `load_data('./steps.yaml')` of a `kind: sequence` file returns the
  rendered rows in any document Claudine composes, from the registration
  compiled into Claudine. In `md` and DMLS it returns the rendered rows
  once Claudine's format 4 registration is installed, and the mapping as
  written under format 3 (see
  [Upgrading an installation to format 4](claudine/docs/cli/registrations.md#upgrading-an-installation-to-format-4)).
  A rendered row keeps its executable and task options (`prompt`, `with`,
  …) as values and gets no run state: `sequence_id`, `run_id`, `previous`,
  `next`, and `outputs` exist only in a run, so a `$state` that requires
  one fails the read with `list/invalid-type`, `list/invalid-value` and `err.detail.reason`
  `execution_only`.

Darkmatter's [List documents](darkmatter/docs/topics/list-documents.md)
page is the full reference for authoring a list, its rendering rules, and
the available error classifications.

### String list formats

A string source is classified in this order: Markdown list markers (ordered or
unordered) → multiple lines → tabs (TSV) → commas (CSV, quote-aware) → spaces →
otherwise a single-item list. Whitespace-only entries are dropped; CSV/TSV
parsing is delimiter-aware, so quoted delimiters and escaped quotes survive.

```yaml
sequence: "{{ ctx.dirty_files }}"    # typed arrays bypass classification entirely
sequence: "$(ls -1 src)"             # the command must be approved at preflight
```

A `$( … )` list's command is approved like every other shell command, after
the root's `initialize` and before any task. When approval refuses it, the
command does not run, no task starts, and the run exits with status 1 after
the root's `blocked` and `finalize` stacks. The error is
`shell/not-approved/non-interactive`, `shell/not-approved/rejected`, the code every approval refusal has, and
`err.detail.reason` says why: `blacklisted` (the built-in blacklist refuses
the command whatever is approved), `denied` (you declined it when asked), or
`no_handler` (it needed approval and nothing could ask, as in a run without
a terminal). `err.detail.property` is `sequence`, and `err.message` names the
source:

```yaml
sequence: "$(ls -1 tasks)"
blocked:
  - when: "(err.code == 'shell/not-approved/non-interactive' || err.code == 'shell/not-approved/rejected') && err.detail.reason == 'no_handler'"
    then:
      - say: "The task list needs approval; run the sequence from a terminal."
```

### Strictness depends on provenance

- **Authored for sequences** — inline lists and formal `kind: sequence`
  documents — stay **strict**. An object must carry a string `name`; a scalar
  must be a string. An omission here is a typo worth catching.
- **Foreign data** — arbitrary data files reached via offset/operator,
  JSONL/NDJSON, `{{ expr }}`, `$( shell )` — is **lenient**. Numbers and
  booleans coerce to string names, and a nameless object receives its one-based
  ordinal (`"1"`, `"2"`, …).

`null` items are a typed error either way.

### Empty lists

Both an authored `sequence: []` and a dynamic source that resolves to no steps
are valid. The container runs its own lifecycle without starting a child and
returns `[]`. A nested empty sequence therefore contributes one empty array
to its parent's results, rather than disappearing like a skipped task.

For example, a clean repository can legitimately make
`sequence: "{{ ctx.dirty_files }}"` empty. The root command reports that it
resolved to zero steps and succeeds unless its own lifecycle fails.

### Sequence documents: `$schema`, `$state`, and `template:`

A sequence document is any document whose `sequence:` property holds its
steps: a Markdown file with `sequence:` in its frontmatter, or a YAML file
(`kind: sequence`, or any YAML file with a root `sequence:` list). Three root
keys describe it, and each has its own scope:

| Key | What it describes | When it is judged |
|---|---|---|
| `$schema` | the **document**: its own properties and the inputs its caller supplies | while the document is prepared, before any step runs |
| `$state` | each **step's state** in this document's inline `sequence:` list | when the list is normalized, after `template:` fills it |
| `template:` | values merged into every step of this document's inline list | when the list is normalized |

All three work the same way in YAML and Markdown, and whether the document is
run directly or referenced from another sequence.

```yaml
kind: sequence
$schema:
    reviewer: string(required) -> who signs off on the colors
$state:
    color: string(required) -> the color being evaluated
    rank: number(required)  -> a 1-5 ranking, 5 being best
    desc: string(required)
template:
    desc: "{{ color }}({{ rank }})"
sequence:
    - name: blue
      color: blue
      rank: 5
```

Here `reviewer` is a caller input: `claudine sequence colors.yaml
reviewer=ada` runs, and without it Claudine asks for it (on a terminal) or
reports it as missing (see [Requiring caller input](#requiring-caller-input)).
Every step must carry `color`, `rank`, and `desc`; a step without one fails
validation, and a required `$state` field never becomes a request for caller
input. The same document as Markdown frontmatter:

```yaml
---
$schema:
    reviewer: string(required)
$state:
    color: string(required)
template:
    desc: "{{ color }} for {{ reviewer }}"
sequence:
    - { name: blue, color: blue }
---
```

> **`$schema` used to type the steps.** Before `$state` existed, a YAML
> sequence document's root `$schema` was applied to each step's state and was
> never checked against the document. It now describes the document in YAML
> exactly as it always did in Markdown. Nothing warns about the change: a file
> that relied on the old reading either fails, because the document lacks the
> step fields its `$schema` requires, or passes by accident. To keep typing
> the steps, rename the key to `$state`.

#### How a list is normalized

A sequence document's inline list is rendered by the same renderer as a
[list document](#list-documents-kind-list), so a list behaves the same
whether it sits in the document or in its own file. Rendering runs in a
fixed order:

1. Claudine checks each authored step before any template runs: a `null` or
   non-object step, a removed key (`fail_fast`), a `name` that is not a
   string, a missing `name` that no `template:` supplies, and a reserved
   state key (`index`, `seq`, …) each fail with Claudine's own error.
2. Scalar shorthand (`- blue`) expands to `{name: blue}`.
3. `template:` fills each step's missing keys **in the order the template
   lists them**. A default reads the step's own fields and every default
   filled before it, so a later default can build on an earlier one.
4. The name is checked (a blank `name` fails with `list/empty`, `list/invalid-type`, `list/missing`),
   and the generated fields (`id`, `index`, `is_first`, …) are added.
5. `$state` validates the finished state last.

```yaml
template:
    slug: "{{ name }}-notes"
    file: "{{ slug }}.md"      # reads the `slug` filled above it
sequence:
    - WezTerm                  # slug: WezTerm-notes, file: WezTerm-notes.md
    - name: Ghostty
      slug: ghost              # file: ghost.md
```

So `desc` is ordinary authored state by the time `id` and `index` are made,
and a `template:` default reaches a scalar step exactly as it reaches an
object one. A default that reads a key the template fills later, or its own
key, reads it as unset; write the defaults in the order they depend on each
other. A step that writes a key as `null` keeps the `null`: a default fills
only a key the step leaves out. Executable keys and task options (`prompt`,
`with`, `when`, …) are not part of the state `$state` judges.

A `$state` that requires `sequence_id` still validates: the run's token is
laid over the state `$state` judges, though a step never authors it. This
holds for an inline list and a sequence document only. A `kind: list` file
is data, so its `$state` is judged without `sequence_id`, exactly as
`load_data` judges it (see [list documents](#reading-a-whole-file-list-sequence-document-or-data)).

A `$state` failure is `list/invalid-type`, `list/invalid-value`. It names the step's one-based row, its
id, the failing property as a JSON pointer, and the file that declares the
list:

```text
row 1 does not satisfy `$state`: "color" is a required property
(/work/root.md at `/sequence/0`)
```

Validation is passive: `$state` reports problems but never changes the
step. A default it declares is not written into the state, and a value is not
converted: a step holding `"3"` where `$state` says `number` passes, as
numeric text does for any schema, and keeps the text `"3"`.

A `template:` value is `any`, not just a string: a **string** is interpolated
and any **other** value (`rank: 5`, a list, a map) is a literal default. A
default never overwrites a value the step already carries. A string template
reads, lowest precedence first:

1. the owning document's **prepared** values: its own properties, after its
   `$schema` has converted them (a `file(eager)` value is the selected file,
   spelled from the repository root and bound to that file)
   and its derived properties have been computed. A document a root
   `sequence:` reference names also holds what it inherits from the root,
   the root's `initialize` writes included, for each key it leaves unset;
2. invocation setters (`--set`, `key=value`);
3. runtime writes the root's `initialize` made, when the owning document is
   the root itself;
4. the step's own fields and the defaults already filled, which shadow all
   of the above.

A key the document's schema marks `isolated` is not passed to its templates,
exactly as it is not passed to a list document it references. A template
runs no shell commands and calls no function with an effect: a string
template that writes `$( … )` fails with `list/not-allowed` before any
step is filled, a call such as `has_alias()` fails the template, and a
template expression that fails is `expression/arguments/invalid-value`, `expression/invalid-type`, `expression/malformed`, `expression/unknown`, naming the
row and the template key.

```yaml
kind: sequence
$schema:
    spec: file(required;eager) -> the specification to complete
plan: "{{ dirname(absolute(spec)) + '/plan.md' }}"
template:
    plan_file: "{{ plan }}"          # the derived value, computed from the converted `spec`
sequence:
    - name: draft
      prompt: ./draft.md
```

A relative file in a `$state` reference (`$state: ./types.yaml`), a named
import (`Step@./types.yaml`), or a template's file read resolves from the
folder of the document that declares it, not from the folder you run
`claudine` in and not from a referring document's folder.

A file you supply for a property the schema types `file(…)` is the
exception: it was resolved from the folder you supplied it in before any
template runs. With `$schema: { data: file(required) }` and
`template: { who: "{{ load_data(data).who }}" }`, running
`claudine sequence lists/flow.yaml data=data.json` reads the `data.json` in
your folder, never one beside `lists/flow.yaml`, and the same holds for a
`kind: list` document the sequence references. When that file is missing,
the error names `data.json` as you wrote it.

`$state` accepts every form `$schema` does: an inline mapping, a file
reference, a named-type import, or a union of these. A malformed or
unloadable declaration is `list/malformed`, `schema/cycle`, `schema/malformed`, `schema/missing-file`, `schema/unknown`, even when the list
is empty:

```text
`$state` does not resolve: could not resolve $schema reference `nope`
(/work/d.yaml at `/$state`)
```

These classifications and their `err.detail` fields also apply to list
documents (see [List documents](#list-documents-kind-list)).

#### Each sequence owns its own declarations

Nothing is inherited. A parent's `$state` and `template:` reach only the
parent's **immediate** steps, and its `$schema` describes only the parent
document:

- a nested container step is one of the parent's steps, so the parent's
  `$state` judges that step's own state (its `name` and any data written on
  it) but never the container's children;
- a referenced sequence document is judged by its own root `$schema` and
  `$state`, and filled by its own `template:`;
- an inline nested `sequence:` task may declare its own `$schema`, `$state`,
  and `template:` beside its list, as it may declare lifecycle events and
  `loop:`.

```yaml
kind: sequence
$schema:
    spec: file(required) -> the spec being completed
sequence:
    - name: rank-colors
      $state:                 # types blue's state, not rank-colors' own
          color: string(required)
          rank: number(required)
      sequence:
          - name: blue
            color: blue
            rank: 5
            prompt: ./rank.md
    - name: ship
      shell: just ship        # not judged by rank-colors' `$state`
```

An inline container's `$state` and `template:` behave like a root's: they
fill and type the container's own children. The template reads the
container's folded inputs, which include the enclosing document's **prepared**
values, setters, and root `initialize` writes subject to schema isolation.
Explicit `with:` values override those inputs. The child's own step fields
override template defaults. This holds
wherever the container sits: directly in a document, as a group leg, in a
`kind: task` file, or inside a whole document another one references, whose
own prepared values it then reads. A value that is absent, or written as
`null`, takes its `$schema` default:

```yaml
kind: sequence
$schema:
    reviewer: string(default(ada))
sequence:
    - name: nested
      $state:
          who: string(required)
      template:
          who: "{{ reviewer }}"   # `ada`, from the default
      sequence:
          - name: work
            shell: "echo {{ seq.who }}"
```

#### An inline container's `$schema` is a check at its turn

An inline container's `$schema` does not declare new caller inputs. It is a
check of the child values visible **when it is reached**, including
explicit `with:` inputs and earlier runtime `set` writes inherited through
the call. An `isolated` property in the declaration does not stop the
container receiving the value; it stops the container passing the value on
to its own children, and an explicit `with:` can still supply it there. An earlier task can supply an ordinary required value:

```yaml
sequence:
    - name: choose
      side_effect: { set: { reviewer: ada } }
    - name: review
      $schema: { reviewer: string(required) }
      initialize: [{ say: "{{ reviewer }} is reviewing" }]
      sequence:
          - name: sign
            prompt: ./sign.md
```

At the container's turn, its `when:` guard is evaluated first; a false guard
skips both the check and the container. Otherwise the check runs before the
container's `initialize`, against the declaration **as its file reads at that
moment**: if an earlier task edited the container's `$schema` on disk, the
edited check decides, not the one the sequence started with. If it fails, the
container never opens: none of its events or children run, and the failure is
the task's, handled by the enclosing container's `failure` stack like any
other failed task. Tasks that already ran keep their effects. An edit that
leaves the declaration malformed fails the same way, with the declaration
error (`invalid sequence declaration …`) instead of a check failure.

```yaml
sequence:
    - name: tighten           # rewrites `rank: number` below to `rank: number(max(0))`
      shell: ./tighten.sh
    - name: review            # refused here, before `initialize`, when `rank` is 1
      $schema: { rank: number }
      initialize: [{ say: "reviewing" }]
      sequence:
          - name: sign
            prompt: ./sign.md
```

Only the container's own declarations are read again at this point. Its
children and their order stay those the sequence planned, and no command
approval is reopened.

```text
step 2/2 failed: sequence container `tasks[1]` (/work/inl.md) failed its
`$schema` check at `reviewer`: "reviewer" is a required property
```

The check judges a copy: a default or conversion it would apply is
discarded, and it never changes the values later tasks read or replaces the
enclosing document's `$schema`. It runs again at each `start` of the
container (the first one, after `initialize` has written; a retry; the next
loop pass) against the declaration as it is on disk then and the values of
that moment. A failure there is a failure of the
started container, so its `blocked` and `failure` events run.

#### Where declarations may appear

`$state` and `template:` declare an **authored inline list**. On a document
whose `sequence:` is a file reference, an expression, or a `$( … )` shell
source, they are a typed placement error; write them inside the referenced
document, beside its list:

```text
`$state` is not accepted here (/work/b.yaml): `$state` declares the
document's own inline `sequence:` list; this document's `sequence:` is not
a list, so put `$state` in the referenced whole document, beside its list
```

On a task, `$schema`, `$state`, and `template:` are accepted only beside an
inline `sequence: [ … ]`, including one in a group leg or a `kind: task`
file. On a `prompt:`, `shell:`, `side_effect:`, `task:`, or body-only step,
on a task whose `sequence:` is a reference, or on a group object, they are a
typed placement error. A root `$schema` is always the document schema, so it
is accepted beside any `sequence:` source.

The declarations are written in the document, never supplied as values.
Naming `$state` or `template` (or a path under them) in a setter, a prompt
task's `with:`, a runtime `set`, or a `template:` key is a typed error; a
`template:` key may not set `$schema` either:

```text
`template` is not accepted here (/work/c.yaml): `template` is a sequence
declaration, and a setter supplies values, not declarations; write
`template` in the document, beside its inline `sequence:` list
```

Declarations are kept out of ordinary composition. A document's `$state`
and `template:`, and an inline container's `$schema`, `$state`, and
`template:`, are never interpolated with the document's frontmatter, so
`template: { desc: "{{ color }}" }` waits for each step to supply `color`.
The root `$schema` stays in composition: it is the document's schema.

#### Empty lists

An empty list still has a document. `sequence: []` loads its `$state` and
`template:` (a malformed one fails), and its `$schema` is judged, so a
missing required input or a wrong-typed value fails before the container's
`start`. A valid empty sequence runs its lifecycle and returns `[]`.

#### Data selections are not documents

A reference with an `-> offset` or `::operator` suffix selects data, not a
document. It reads the frontmatter of the document that authored the
reference, like an inline list, and never activates the selected file's
`$schema`, `$state`, `template:`, or lifecycle. Foreign data keeps the
lenient rules in [Strictness depends on provenance](#strictness-depends-on-provenance).

A YAML sequence root can select executable tasks, and a path written in a
selected row resolves from the folder of the data file that holds the row,
whether the root or a nested task selects it. The same holds for a plain list
file (`sequence: ./data/rows.yaml`) and for rows an operator reshapes:

```yaml
# root.yaml
sequence: ./data/steps.yaml -> items
```

```yaml
# data/steps.yaml
items:
    - name: fan
      sequence: ./child.yaml      # data/child.yaml, never ./child.yaml beside root.yaml
```

The rows still read `root.yaml`'s frontmatter. Only an explicit `./` or `../`
is pinned to the data file's folder: to avoid that, write an implicit relative
path (`child.yaml`), which is searched for in more than one place, or a
repository-rooted one (`&` or `^`, see [Source grammar](#source-grammar)). A selected
row may also contain an inline child sequence, a group, or a `prompt:` call.
When a selected container starts, Claudine rereads its declaration from the
data file and keeps its planned child roster and approvals.
For executable rows produced by an expression, the invocation keeps the
evaluated row values for later execution.

#### From authored file to running steps

```mermaid
flowchart TD
    A[Read the authored document] --> B[Judge declaration shape and placement<br/>root and every inline item]
    B --> C[Root initialize<br/>shell-free]
    C --> D[Prepare each owning document<br/>root and referenced: its schema, its values]
    D --> E{Inputs missing?}
    E -->|terminal| F[Ask once for every owner]
    E -->|no terminal| G[Report every missing input<br/>then blocked, finalize]
    F --> H
    E -->|none| H[Fill templates and validate $state<br/>per owner, immediate steps only]
    H --> I[Build the task graph and approve every command]
    I --> J[Each task at its turn: when: guard]
    J -->|false| K[skipped]
    J -->|true| L[Inline container: $schema check]
    L -->|fails| M[task failure<br/>enclosing failure stack]
    L -->|passes| N[Container initialize, start, frozen children]
```

Two kinds of check appear in this flow:

- **Syntax checks** (step B, and the graph build in step I) judge each
  declaration's shape, placement, and loadability for every container,
  including one behind a false `when:` that will never run. They fail before
  any task starts.
- **Value checks** judge values: the root and referenced documents'
  `$schema` (steps D–E), every owner's `$state` (step H), and an inline
  container's `$schema` at its turn (step L).

What has already happened when a check fails:

- A failure in steps D–I comes after the root's `initialize`, so the root's
  `blocked` and `finalize` stacks run. No `start` runs, no task starts, and no
  provider launches.
- An inline container's check failure (step L) comes after every earlier
  task, whose effects stand. The container's own events do not run.

#### Templates are filled once

Templates are filled when the task graph is built (step H), and the result
is part of the frozen graph described in [Phase 2](#phase-2--just-in-time-composition).
Runtime writes the root's `initialize` made are seen; writes by later tasks
never refill a template, and neither does an edit to the file on disk. A
retry, a loop pass, or a nested container's reread keeps the planned ids and
template-filled state, and a reread never applies a `$state` or `template:`
that was edited on disk after the graph was built to rows already planned.
What a reread does pick up is described there: container events, `variables`,
and the inline `$schema` check, judged at the next entry without reopening
command approval.

The retired `kind: sequence` + `list:` form is **gone**. Rename `list:` to
`sequence:` to run the steps, or set `kind: list` to read the file as a
data list. Every route says so at the `list:` key: `claudine sequence
./roster.yaml` and its `--dry-run` with `list/invalid-type`, `list/missing`, `list/unknown` (reason
`wrong_rows_key`), as `load_data` and `md schema validate` do, and a
`sequence: ./roster.yaml` reference with its own wrong-structure error.

## Execution

Sequence execution is two phases.

### Phase 1 — Static preflight

Claudine checks known task shapes and agent hints before the root
sequence’s `initialize`. It walks the full graph before children start,
including sources made available by `initialize`:

- **Dynamic sources resolve exactly once.** The resulting step list is a
  snapshot; it never re-evaluates mid-run, even if the environment changes.
- **Every referenced document loads transitively** — `kind: group` files,
  `kind: group-catalog` entries, `kind: task` files, nested `sequence:` containers, and every `prompt:`
  document. Reference cycles are rejected with the complete active chain. Reusing a
  sequence later is legal, as is nesting distinct groups from the same catalog.
  Catalog entries appear as `catalog.json#group-name` in cycle diagnostics.
- **Every task's provider is predicted** from the same call inputs used at
  launch. An invocation `agent=` setter wins over everything; then the
  task's explicit `with.agent`, then the target’s own `agent`, then the
  caller’s live agent. A missing or cleared agent can use
  `default-values.agent`. A task that still needs an agent can enter review
  on a terminal. A headless or `--silent` run fails before task one. A task
  naming a provider that is not installed fails here, before any task launches,
  even behind a false `when:`. A hint that reads a later value (`seq.outputs`,
  `loop`, `group`, `current`, a key a lifecycle `set` writes, or a `$( … )`) is
  *decided at launch* and checked when its task is prepared; an expression
  error in a hint that reads none of those (an unknown function, say) fails
  here like an uninstalled provider. A plain value (no `{{ … }}` or
  `$( … )`) is predicted as written, with nothing evaluated. Prediction runs
  nothing and composes nothing. Each step's status line names the provider that
  ran. See [Choosing providers](claudine/docs/cli/sequence.md#choosing-providers).
- **Schemas validate and missing properties aggregate** across all steps, all
  referenced prompt documents, and every owning sequence document (the root
  and each referenced one), with one interactive collection pass. Each owner's
  `template:` is filled and its `$state` checked as the graph is built; see
  [Sequence documents](#sequence-documents-schema-state-and-template).
- **Every shell command is approved before the first step** — `shell:` tasks,
  lifecycle `shell` actions and whole-value `set` `$( … )` values,
  and the `::shell` and `$( … )` commands of every referenced document, across
  every step and group, *including branches that may never run*. YOLO
  (`--yolo`, `CLAUDINE_YOLO`, or `yolo: true`) approves none of them; it
  only asks the providers to skip their own tool permissions. How a command
  with a placeholder is approved depends on its task's position:

  - **The first task** (the first step's task, or every leg of a first-step
    group, or the first child recursively through nested first-step sequences)
    resolves each command now, under the launch environment and the
    caller's values, and offers exact approval plus shape approval for valid
    placeholders. If exact approval is selected, those bytes are what runs.
    If a later pass of an outer loop changes a value such a command reads (a loop action
    or a runtime `set`), the changed command is refused before it runs
    (`SequenceShellApprovalChanged`, naming `changed: <value>`); it is never
    silently replaced by the approved bytes.
  - **Every later task** approves each command with a placeholder only by its
    typed shape (`just clean --out {{ string }}/build`), even when its values
    are known now, because an earlier task may change them. An `exact` rule for
    today's bytes does not cover it. Position is static: skipped predecessors,
    retries, and resume never make a task first.

  A placeholder reading a value an earlier step produces — `seq.outputs`, `loop`,
  or, inside a group, `group` — is a **late value**: it is not read at
  preflight, and its command is approved only by its shape in any task. A step
  value or a prompt task's `with` entry derived from one is late too. A
  document value derived from other document values (`name: ada`,
  `greeting: "hi {{ name }}"`) is read as the document prepares it, so a
  first-task `echo {{ greeting }}` is approved and runs as `echo hi ada`.
  When a derived value could still change before its command runs (it
  reads `env`, a `$( … )` value, `agent` or `model`, or a value a lifecycle
  or side-effect `set` writes), it is late as well. Every other
  value a command reads (template values, caller values, `fm.*`,
  `ctx.*`, `env.*`) is read now, and a `null` fails preflight before step 1. A
  lifecycle global that never exists at approval (`err`, `timing`, `current`,
  or `group` outside a group) is a typed preflight error
  (`SequenceShellLateBinding`), even beside a late value. `fm.group` still
  reads the document.

  When a task is reached, every late value its commands read is read and
  checked before any of them runs. A `null`, an array or
  object, or a value its type refuses fails that task
  (`SequenceShellLateValue`, never showing the value); earlier steps' effects
  stand. A task command approved by shape runs directly with structured
  arguments: late holes use the checked step-entry values; other holes read
  current state when their command runs. Whole chains
  meet the built-in blacklist and the `!` entries of the captured
  `permissions.shell-commands` before any segment starts. Prompt documents and
  their transclusions pass the same late-value check before task execution; each
  execution retains its own checked values. Sequence-wide document validation
  discovers shells without executing them. See
  [Pre-flight Checks — the first task and later tasks](../pre-flight-checks.md#the-first-task-and-later-tasks).
  Redirections preserve their authored order: `2>&1 > /dev/null` keeps stderr
  in the task output for the next step, while `> /dev/null 2>&1` discards both.
  Lifecycle shells use the same order over the parent process's inherited streams.

  Container lifecycle commands join the same condition-blind audit, including
  shell-valued `set` operations. Commands with placeholders in terminal events
  (`success`, `failure`, `cancelled`, `finalize`, and `blocked`) require typed
  templates, even on the first container. For example, `finalize: [{ shell:
  'git check-ref-format --branch {{ value }}' }]` reads `value` when cleanup
  runs (with Git installed). Templates require native executables; shell
  builtins and aliases are not template targets. A group's own
  `group.*` values are late in its events as well as in its legs. Use a scalar
  expression such as `first(group.succeeded)` when passing an outcome to a command.

  Root retries reuse the original approval set and the original task graph.
  If a nested source changes before preparation, every newly discovered command
  must already belong to the invocation's approval set. Unapproved commands,
  templates, and prompt targets fail preparation before children start;
  concurrent descendants never open another approval prompt. A target a task
  resolves only at its turn is held to the same recorded approvals: a command
  they do not cover is refused (`shell/failed`,
  `err.detail.reason == 'approval_closed'`) before the target's `initialize`
  or command runs, even on a terminal and even with `--yolo`.

  A first-task `shell:` or prompt lifecycle command whose values are known
  offers exact approval and, for valid placeholders, shape approval. Saved
  exact rules take priority; shape approval fills each containing argument at dispatch. A first
  task reading a late value still requires a template.

  A lifecycle `shell` action written as a call
  (`- shell('echo ' + ctx.current_package_area)`) has no shape to approve.
  Preflight resolves its command once, in every task position, from the
  values available now, and only an approval of those bytes covers it; a
  `template` rule never does. The task later runs exactly those bytes, even
  when an earlier step changed a value the call read. A call that reads a late
  value (`seq`, `loop`, or `group`, or a value derived from one) or a value
  that never exists at approval (`err`, `timing`, `current`) is refused here,
  before the first task, with `lifecycle/not-allowed/shell-call`. Use the
  mapping form for such a command; it is approved by its shape:

  ```yaml
  start:
    - shell('echo ' + seq.index)      # refused: seq.index has no value at approval
    - shell: "echo {{ seq.index }}"   # approved by shape, filled at the task's turn
  ```

  A document that loops is prepared again for each iteration, so a `shell`
  call in it is resolved and approved again with that iteration's values.

  The group scheduler applies one late-value barrier across the entire group
  before any command runs. Referenced documents
  retain the checked late inputs; ordinary values still read current state at
  command dispatch. Nested sources prepare just before execution. Use
  `seq.outputs` for prior results.

  Each step and group leg later captures its own environment. Before any of
  its stages runs, a task resolves the commands preflight resolved to bytes
  again under that environment. Identical text runs; changed text is refused
  (`SequenceShellApprovalChanged`, naming the command and the variables that
  changed), and nothing in the task runs. Approving `deploy {{ env.TARGET }}`
  as `deploy staging` never authorizes `deploy prod`. See
  [Composition — Approval under a later document's map](../composition.md#approval-under-a-later-documents-map).
- **The document's definitions are read once per walk.** The walk decodes
  the sequence document's frontmatter, including its `sequence:` list, once.
  Each step is checked against that shared state plus its own `seq` row, and
  reads only its own definitions and the values they reach, so checking step
  *k* never re-analyzes the other steps. Results are the same as checking
  each step against a full copy of the document.
- **Git working state is observed once for the whole walk.** Static preflight
  is one discovery run: every referenced document (and every file it includes)
  that names a Git fact such as `ctx.staged_files` reads the same observation.
  Each step then observes Git state again when it runs, as its own composition
  run, so a step still sees what earlier steps changed.
- **Provider and model resolve once per task**, producing one target per
  provider-launching task. This plan reads the launch environment. When a step or group leg starts, it
  captures its own environment, and the model is selected again from it: a
  later step whose environment sets `MODEL=b` launches with `b`, even if the
  launch environment named another model. A predicted provider stands,
  because no environment variable selects it, unless the task's prompt
  document, read fresh at its turn, names a different `agent`. A task
  *decided at launch* resolves its provider at its turn. Either way the
  provider and model are chosen from the document's evaluated frontmatter
  before its body renders, so the body's `env.AGENT`/`env.MODEL` and the
  child's environment name what launches. An `agent` or `model` produced by
  a frontmatter `$( … )` is chosen after that command runs, still before the
  body renders, and each command runs once. A model given with `--model`, or
  confirmed on the review screen, also stands.

A preflight failure aborts the sequence. Preparation
never degrades to best-effort. The run still returns the first failure in
this order, but it prints every other error and warning it can prove at
that point in one report, so one edit can fix them all; see
[Pre-Flight Checks — When preflight stops a sequence](../pre-flight-checks.md#when-preflight-stops-a-sequence).

An include that a prompt's `initialize` would create must already exist at this
boundary. The root sequence's `initialize` runs before this boundary, so a
file it creates is there. A missing include remains a typed preflight failure, with guidance to
create it **before starting the sequence**. An earlier task in the same sequence
cannot create it in time because no task starts before static preflight passes.
Live standalone `compose` and `inline-compose` support initialization-created
includes through [staged preparation](../composition.md#documents-that-declare-initialize).
A `prompt:` task whose document declares `initialize` is reread after that
event, at the task's turn, and the reread is what its launch judges and
delivers: a change that initialization makes to the document itself (for
example, `set_frontmatter` on its own file) or to an existing include reaches
the prompt (see [Documents That Declare `initialize`](../composition.md#documents-that-declare-initialize)).


### Phase 2 — Just-in-time composition

Each step composes **at its turn**, not up front. At every step boundary
Claudine checks the interrupt flag, **captures the step's environment**,
**re-reads the live source file from disk**, re-layers state, composes,
validates, executes, appends the output, and folds in any mutations. The step's
composition, its task, its prompt document, its loop iterations, retries,
handlers, and `finalize` all read that one environment; a group leg captures
its own. See [Composition — One Environment per Document](../composition.md#one-environment-per-document).

State layering, lowest precedence to highest:

1. source document frontmatter (live, from disk)
2. user setters (`--set`, shorthand `key=value`)
3. accumulated runtime mutations (what `set` writes)

Inside a referenced sequence document, layer 1 is that document's frontmatter,
not the source's, with the state its caller passed filling the keys it leaves
unset ([What a referenced sequence reads](#what-a-referenced-sequence-reads)).
The lexical `seq` root travels beside these frontmatter layers.

Layers 1 and 2 are authored, so their `{{ … }}` and `$( … )` spans are
templates. Runtime mutations and lexical roots are produced by the run, so they reach composition as
**data**: a value holding `{{ ctx.repo }}` stays that text, through arrays and
objects too. Evaluated task `with` values and group `variables` are data for
the same reason.

**Live-disk chaining.** Because each step re-reads the source, an
inline-compose sequence's body write-backs — and any frontmatter an agent edits
mid-run — are visible to later steps. Mid-run *external* edits take effect too;
that is both the feature and the hazard.

What is *not* re-derived at a step boundary: the task graph. The children
preflight discovered — every step, group leg, and nested container, with their
names, order, and executables — run as discovered for the whole invocation,
including every retry. A `sequence: $(ls)` that would enumerate differently
mid-run does not change the plan under execution, and neither does an earlier
task that edits a later container's file. Here the `added` step never runs,
even though its command is already approved:

```yaml
# root.yaml
kind: sequence
sequence:
  - name: rewrite
    side_effect: { append_line: [child.yaml, "  - { name: added, shell: echo child }"] }
  - name: nested
    sequence: child.yaml     # child.yaml lists one step: { name: original, shell: echo child }
```

When a nested container prepares, its source is still read again: its own
lifecycle events and a group's `variables` take the current file's values, and
a command, template, or prompt document the reread introduces is refused
because approval has closed. The reread types each command's placeholders the
way the audit did, from the `$schema` of the sequence document the command is
written in, so an unchanged document is never refused; an edit that changes a
declaration, and with it the shape a command was approved by, is (see
[Which document types a placeholder](../pre-flight-checks.md#which-document-types-a-placeholder)).
The file is read at every container start, but
parsed only when its text differs from the last parse in this invocation: many
containers authored in one unchanged file share one parse, and a file an
earlier task rewrote is parsed again, so its new events are always seen.
Referenced files follow the same rule: a group file or catalog, a `kind: task`
file, or a referenced sequence file is parsed once per distinct text in an
invocation, however many steps name it. A hundred steps that each name a
different entry of one hundred-entry catalog (`g7@catalog.yaml`) parse the
catalog once, and each step reads only its own entry.
A group decides at its start whether to prepare again by rereading only its
own files: the document it is authored in, every file it references, and,
when one of its commands has a placeholder, the schema files that type it. A
group whose files are unchanged keeps the node the audit built, even when an
earlier task rewrote some other group's file; only that other group prepares
again at its own start. The schema files count because a declaration can
change while the group's own text does not:

```yaml
# root.yaml
kind: sequence
$schema: ./inputs.schema.yaml    # declares `input: file(required)`
sequence:
  - name: rewrite                # rewrites inputs.schema.yaml to `input: string(required)`
    shell: "just loosen-schema"
  - name: checks
    group:
      tasks:
        - { name: show, shell: "echo {{ input }}" }   # approved as `echo {{ file }}`
```

`checks` is unchanged, but `inputs.schema.yaml` is one of its files, so the
group prepares again at its start, finds `echo {{ string }}`, and is refused
with `shell/failed` (`approval_closed`) before any leg runs.
To let a later step observe a file an earlier
step wrote, read the file when the step runs, through a prompt document or an
expression such as `{{ frontmatter('state.md', 'status') }}`.

**Mid-run failures.** A just-in-time composition failure is a failure of *that
step*: recorded in the summary and routed to the enclosing container
`failure` handler. Without recovery, the sequence stops; document-level
`fail_fast` is rejected.

#### A task that cannot launch

A `prompt:` task whose provider refuses to start fails with the code of that
refusal, not a generic one: an OpenCode task with no model is
`agent/missing`, an interactive task with a `timeout:` is
`session/conflict`. The reported entry still names the task and its place
under the root, and `err.trail` carries the same task frame; `err.code`,
`err.type`, `err.message`, and `err.detail` are the refusal's own, so a
handler can pick out one cause:

```yaml
kind: sequence
sequence:
  - name: child
    prompt: child.md   # child.md sets agent: opencode
failure:
  - when: "err.code == 'agent/missing'"
    then:
      - append_line: [needs-model.txt, "{{ err.detail.provider }} needs a model"]
```

Here the run still stops with exit `1`, and `needs-model.txt` gets the line
`OpenCode needs a model`. The task never launched, so there is nothing to
`retry`; set a model (`--model`, `model:` in `child.md`, or `OPENCODE_MODEL`)
and run again.

## The output array

Every completed child publishes one native result to `seq.outputs`, in execution
order, after its `finalize` succeeds.
The previous task's output is `{{ last(seq.outputs) }}`. A skipped child publishes nothing.
Every group leg remains present by name in a successful group result; skipped
or unadmitted legs map to `null`, and failed legs retain partial output.

- A task with no stdout pushes an empty string, so entries stay aligned with
  executed tasks.
- A nested sequence publishes an array; a group publishes a dictionary keyed
  by leg name in declaration order. These values stay native when nested, for
  example `["first", ["inner"], {"lint": "clean"}]`.
- A container that a [`break`](flow-control.md#break) passes through publishes
  the work it completed, once, after its own cleanup: no placeholder for
  children that never ran, and no synthetic break entry.
- A failed container publishes nothing. A group with `fail_fast: true` also
  withholds all leg mutations on failure. With `fail_fast: false`, leg failures
  are handled and their mutations merge in declaration order. A failing
  `finalize` withholds the result and the staged leg mutations. This isolates
  in-memory state only; file edits and other external effects are not rolled
  back.
- Single-document `compose` / `inline-compose` use the same key, so a prompt
  written with `{{ last(seq.outputs) }}` behaves identically standalone and
  mid-sequence.
- The generated `seq.outputs` member is read-only. An authored root property
  named `outputs` is ordinary frontmatter data.
- Entries are **data**. An entry is stored raw and typed, and reaches
  predicates, functions such as `last(seq.outputs)`, logs, and the next step's
  prompt exactly as the task printed it. If a task prints `{{ ctx.repo }}`,
  the next step's `{{ last(seq.outputs) }}` renders the characters `{{ ctx.repo }}`,
  not the repository name, and a printed `$(cmd)` is never offered for
  approval.

**What an entry contains.** The task's captured, undecorated stdout. Terminal
status rendering, stderr, lifecycle messages, color bars, and provider protocol
records are never included. For a prompt task it is the provider's final
assistant text; for a multi-command shell task, the commands' stdout
concatenated in declaration order; for a side effect, its returned text or an
empty string. One trailing transport newline is removed; other whitespace is
preserved.

**Lifecycle timing.** A sequence container's own `seq.outputs` starts empty and gains
one entry after each successful child finalizes. Its `success` and `finalize`
see those completed children. Its enclosing sequence receives the complete
container array or dictionary only after the container's finalization succeeds.
A failing container publishes nothing, even when its private child accumulator
contains partial results. A successful tolerant group's dictionary retains
failed legs' partial outputs; `group.legs` also exposes their errors.

## Mutating state with `set`

`set` is the state-mutation side effect. It works anywhere the lifecycle action
grammar applies — lifecycle events and `side_effect:` tasks:

```yaml
side_effect:
    set:
        ready: "{{ true }}"
```

- A `side_effect:` task takes only the mapping form `set: {property: value}`.
  A one-entry mapping, a multi-entry mapping, and an empty mapping are all
  valid. A lifecycle event also accepts the call `set('ready', true)`, which
  writes one property whose name is a quoted string (see
  [Lifecycle — `set` and `shell` calls](lifecycle.md#set-and-shell-calls)).
- a whole-value `{{ expr }}` span carries its typed value — the example above
  writes boolean `true`, not the string `"true"`
- all values in one mapping read the same pre-write snapshot, and the complete
  mapping commits atomically; use two consecutive `set` actions (or two `set`
  calls in a lifecycle event) when the second assignment must observe the
  first
- it writes to the **in-memory runtime layer**, never to disk. That is what
  distinguishes it from `set_frontmatter`, which targets a file.
- the value it stores is the evaluation's result, so later steps read it as
  data, not as a template
- top-level keys only; reserved keys are rejected
- outside a sequence it still works, mutating the state visible to later
  lifecycle actions and loop iterations in the same run

Do not confuse the lifecycle call `set('ready', true)`, whose first argument
is a quoted property name and whose second is an expression, with the loop
`action:` operation `set(prop, value)`, which has its own grammar (see
[Looping — Actions](looping.md#actions)).

Mutations are visible to subsequent lifecycle actions, loop iterations, and later steps. `seq`, `seq.previous`, and `seq.next` remain immutable
runtime views; runtime mutation flows through ordinary frontmatter keys.

## Groups

A group bundles one or more tasks under a name, for semantic naming, reuse, and
concurrency. **A group cannot be executed directly** — it runs only as a
sequence task.

### Defining a group

Three places, all behaviorally equivalent once loaded:

**Inline:**

```yaml
sequence:
    - name: build-phase
      group:
          name: ICR
          tasks:
              - name: lint
                shell: just lint
              - name: tests
                shell: just test
```

**A `kind: group` file** — one group per file, normal file-reference grammar:

```yaml
sequence:
    - name: build-phase
      group: my-group-file.yaml
```

**A `kind: group-catalog` file** — a root `groups:` list. One group is
referenced `{name}@{file}`, name first, matching Darkmatter's named-type import
convention. Magic refs compose: `build-group@@catalogs/all.yaml` splits on the
first `@` after the group name.

```yaml
sequence:
    - name: build-phase
      group: build-group@my-catalog.yaml
```

You can write either file as YAML or as Markdown frontmatter. For example,
`group: build-group@my-catalog.md` selects `build-group` from `groups:` in the
frontmatter of `my-catalog.md`. Both forms use the same group and leg fields.
The CLI reports the keys of the selected group and its reached tasks. DMLS
validates all entries when you open the catalog.

### Group fields

| Field | Meaning |
|---|---|
| `name` (required) | Identifies the group |
| `description` | Optional longer prose |
| `variables` | Group-scoped values exposed to tasks on the `group.*` global, discarded when the group completes |
| `tasks` (required, ≥1) | Concurrent legs, each with a unique, nonempty string `name` |
| `max_parallel` | Cap on simultaneous tasks. Integer ≥ 1. |
| `fail_fast` | Boolean, default `true`; stops admission on failure and cancels running legs that declare `cancelled` |
| `operation` / `flow` | Defaults for legs that run a compose or inline-compose document. Options on those legs take precedence. |

A single-task group is legitimate — it is the honest way to get a semantic name
or `variables` scoping around one task.

A group leg may itself declare a group or a sequence task. Each leg receives
a private in-memory runtime branch; siblings share the filesystem.

A leg's branch exists only while the leg runs. Claudine validates every leg
and captures each leg's environment when the group starts, but builds a
leg's branch only when the leg is admitted, copied from the group-start
state, and drops it as soon as the leg's result and writes are collected,
before the next leg takes its slot. Under `max_parallel: 2`, a group of a
hundred legs holds at most two branches at a time; the results and writes
of finished legs are all that accumulate. A retried group builds fresh
branches for its legs from the retry's starting state.

Each of the group's slots (`max_parallel` of them, or one per leg without a
cap) runs this loop. A leg that is never admitted, because `fail_fast`
stopped admission or the run was interrupted, never builds a branch:

```mermaid
flowchart TD
    seed["group starts: take the group-start state once"] --> admit{"a leg not yet admitted,<br/>and admission still open?"}
    admit -- "yes: take the next leg in declaration order" --> build["build the leg's branch<br/>as a copy of the group-start state"]
    build --> run["run the leg against its branch"]
    run --> collect["keep the leg's result and writes"]
    collect --> drop["drop the branch"]
    drop --> admit
    admit -- "no" --> merge["every slot done: fold results and writes<br/>in declaration order"]
```

### What a leg sees

Every leg starts from the state as it was when its group started, and keeps
its own in-memory writes to itself. Files are the one thing legs share.

- **Private, in memory.** A runtime `set`, and a `set_frontmatter` (or another
  frontmatter effect) on the running document, update the leg's own view.
  The leg's later stages and its nested steps read the new value; a sibling
  never does, even one admitted later under `max_parallel`. When the group
  succeeds, the legs' `set` values merge into the sequence in declaration
  order; the legs' views of the document are dropped with the group.
- **Shared, on disk.** A frontmatter effect also writes the file. A sibling's
  `{{ key }}` still reads the group-start value, because legs never reread
  the sequence document. A read of the file itself, such as
  `{{ frontmatter('state.md', 'status') }}`, sees whatever is on disk when it
  runs, in any leg or nested step. The next root step rereads the source and
  sees the write ([Phase 2](#phase-2--just-in-time-composition)).

```mermaid
flowchart LR
    start["group-start state"] --> a["leg writer: start + its own writes"]
    start --> b["leg reader: start only"]
    a -- "set_frontmatter" --> disk[("sequence.md on disk")]
    disk -- "reread" --> next["next root step"]
```

Here the reader runs after the writer, yet prints the old value; the next
step prints the new one:

```yaml
value: initial
success: [{ stdout: "sibling={{ sibling_saw }};next={{ next_saw }}" }]
sequence:
  - name: legs
    group:
      name: legs
      max_parallel: 1
      tasks:
        - name: writer
          side_effect: { set_frontmatter: [sequence.md, value, written] }
        - name: reader
          side_effect: { set: { sibling_saw: "{{ value }}" } }
  - name: after
    side_effect: { set: { next_saw: "{{ value }}" } }
# prints: sibling=initial;next=written
```

A leg's view is not a copy of the document. Every leg reads the one
group-start state, which still holds the authored `sequence:` list, and
holds only the keys it has written itself. Starting a leg costs the same
whether the document declares ten steps or a thousand. The same holds for
any container: starting it, preparing its spoken phrases ahead of time,
resolving a templated `loop.max`, and judging and staging each loop pass all
read the current state in place, so their cost does not grow with how many
other containers the document declares.

Reading runtime state copies only the part that is read. A task's runtime
writes, a container event's frontmatter, and a loop pass's entry point are
read without copying the `seq.outputs` history, and a task's `when:` guard
reads `seq` only when the task has one. A nested sequence sets the enclosing
outputs aside when it starts and hands the same list back when it ends, so
running one inside a long sequence costs the same as running it first.
Anything that reads `seq` (a guard, a templated value, a task's own actions,
a prompt document) copies the outputs it sees when it runs, and a group copies
them once into each leg's private branch when it admits the leg.

A group object's `loop:` repeats the whole group: every pass admits its legs
again, rebuilds `group.legs` and the outcome lists, and exposes the pass's
dictionary as `loop.last_output`. The parent receives only the final pass's
dictionary; see [Composition Looping](./looping.md#results-of-a-looping-primitive).

### Task references and lifecycle events

An external `task:` reference is exclusive with the other executables and is an
immutable expansion of a `kind: task` file. Overrides at the referencing site
are rejected.

Use `task: ./review-task.md` to reference a Markdown file with `kind: task`
and the task's fields in its frontmatter. That mapping has the same closed
schema as a YAML task file. For example, `wth:` beside `prompt:` is an error
with a suggestion to use `with:` at the authored key.
On a task with an inline `sequence:`, an authored `$schema` checks that
container's inputs at its turn. The task file's own keys still follow the
registered task schema.

Task `setup:` and `teardown:` are removed grammar, even when their values are
empty or null. For a prompt task, put `initialize`, `start`, and `finalize` on
the prompt document. For ordered non-prompt work, use an inline `sequence:`;
its lifecycle surrounds its ordered children.

```yaml
sequence:
    - name: review
      prompt: review.md
```

The referenced `review.md` can declare its own lifecycle:

```yaml
---
start:
    - info: Starting review
finalize:
    - info: Review finished
---
Review the current changes.
```

A `side_effect` task resolves file-touching effects relative to the document
that authored the task. An externalized `task:` or `group:` file therefore
resolves relative paths from its own directory, even when referenced from
another repository, while every write must still stay inside the working
tree Claudine was launched in (see
[Where file actions write](./lifecycle.md#where-file-actions-write)). A
shared task file outside your project writes into it through an absolute
path, never beside itself.

### Shell tasks

```yaml
sequence:
    - name: JustOne
      shell: just test
    - name: Multiple
      shell:
          - just test
          - just lint
```

Every command gets a **30s** default timeout, overridable with `timeout:` as a
duration (`45s`, `2m`) — a bare integer is rejected because the unit is part of
the grammar, and `0s` is rejected rather than read as unbounded. A task passes
when every command exits `0`. Stdout is concatenated in declaration order.

Each command owns its process tree, so a timeout, a Ctrl-C, or a failing
sibling also stops the background processes the command started. What that
covers on each OS is described in
[Process trees](../../../../sniff/docs/topics/process-trees.md).

A task command is not interactive: its stdin is empty and its stdout is
captured, so it never takes the terminal, and a Ctrl-C you type reaches
Claudine, which stops the task. A command that must prompt belongs in a
lifecycle `shell:` action instead, which runs on Claudine's terminal and holds
its foreground while it runs (see
[Shell Actions](lifecycle.md#shell-actions)):

```yaml
start:
  - shell: "just commit"
```

Caller values (`key=value`, `--set`) are plain names to `shell:` commands and
to authored step data, in the first task and in later ones, so
`claudine sequence ship.md target=staging` lets a task run
`shell: "just deploy {{ target }}"`. A caller value a command reads that is
missing fails preflight.

### Ordered work

Groups always run concurrently. `execution: serial` and `execution: parallel`
are rejected with replacement guidance. An inline `sequence:` expresses ordered
work; its children run in declaration order.

### Parallel groups

```yaml
group:
    name: fan-out
    max_parallel: 3
    tasks:
        - name: a
          prompt: "@prompts/a.md"
        - name: b
          prompt: "@prompts/b.md"
```

- **Scheduling** — all tasks launch at once unless `max_parallel` is set, in
  which case they admit in **declaration order** as slots free up.
- **Snapshot isolation** — every task receives the same state snapshot and the
  same `seq.outputs` view, taken when the group starts. In-memory mutations
  stay private until settlement. Nested steps read live files when they run, so a sibling's
  file edits can be visible to a later nested step. The steps themselves stay
  as preflight discovered them.
- **State merge** — mutations fold in **task-declaration order**, never
  completion order. Disjoint keys merge cleanly; when two tasks wrote the same
  key the later-declared task wins and Claudine warns on stderr naming the key
  and both tasks.
- **Failure policy** — group `fail_fast` defaults to `true`. An unhandled
  failure stops new admissions and cancels running legs that declare
  `cancelled`. Other running legs complete and retain their actual outcomes.
  The failed group withholds all leg mutations and its result. With
  `fail_fast: false`, it succeeds after leg failures and merges failed-leg
  mutations. Cancelled legs contribute no state. Terminal summaries retain
  partial stdout for failed legs. See [Cancellation](#cancellation).
- **No interactivity** — a late required property becomes a task *failure*
  inside a parallel group, never a TTY prompt: N concurrent tasks cannot share
  one terminal. Serial contexts keep the standard interactive collection.
  For the same reason a lifecycle `edit` in a task's events may open only a
  graphical editor (`code --wait`); a terminal editor such as `vim` fails the
  action before the file is created. Write `edit: { file: …, gui: true }` in
  a leg. See [Lifecycle → Edit Actions](lifecycle.md#edit-actions).
- **Write-back collisions** — preflight reports two parallel legs with
  inline write-back to the same file. The mode comes from the full
  graph's prompt registrations, so two nested body steps can read the
  same Markdown document. If an admitted `prompt:` task registers that
  document for inline write-back, both legs claim the same target.
  For example, if two parallel groups conflict on different files, the
  first group's collision stops a real run even when a later task registers
  its target. If that later task belongs to a group rejected for
  `max_parallel: 0`, it supplies no registration. The real run stops at
  the first remaining collision or graph refusal in preflight order. The
  report shows each established conflicting file once per group. Give the
  parallel legs distinct targets, or put writers that share a target in one
  nested `sequence:`.
  The invocation document also occupies its own target when it uses
  inline composition.
- **Process isolation** — each task runs as an independent child with
  spawn-level environment and working directory. Claudine never mutates process
  environment or CWD on behalf of one task while siblings run. A leg's
  `shell:` commands, its prompt lifecycle `shell` actions, and the
  `::shell` and `$( … )` commands its documents run all start from the
  environment that leg captured, so `echo $X` prints the value that
  `{{ env.X }}` reads in the same leg.
- **Timeouts and guards** apply to each task independently. Ctrl+C fans out to
  all running children; the group is marked interrupted and the sequence exits
  `130`.

### Reading concurrent output

Parallel tasks render with line-interleaved color bars: each task takes a color
from a fixed cycling palette, announces itself with a `▶ <task-name>` header,
prefixes its lines with a colored vertical bar, and closes with a footer
carrying its outcome and duration. Lines interleave in arrival order —
attribution comes from the bar and the label, not from ordering.

Serial work renders in the same geometry with an **invisible** bar, so the
stream does not lurch sideways when execution switches between serial and
parallel.

Degradation is by design: without color, the header and footer still name the
task; without Unicode, `▶` becomes `>`. Task and provider data stay on stdout;
headers, footers, status, and warnings go to stderr. One synchronized sink
writes complete frames, so sibling writers cannot tear an ANSI sequence.

## Fail-fast, exit codes, and dry-run

An unhandled step failure stops the sequence. Document `fail_fast:` and the
`--fail-fast` flag are removed grammar. Claudine does not inject
`CLAUDINE_FAIL_FAST` into child processes. Containers handle recovery through
`retry` or `proxy` in their lifecycle events.

| Code | Meaning |
|---|---|
| `0` | Every executed step succeeded (or a dynamic source resolved to 0 steps) |
| `1` | At least one step failed |
| `code` | A looping root sequence ended through `break`; the process exits with the `break`'s `code` (default `0`). See [Looping — Breaking out of a loop](looping.md#breaking-out-of-a-loop) |
| `130` | Ctrl+C interrupted the sequence, or `Esc`/Ctrl+C left the provider review screen before any step started |

### Handling a refused sequence

When preflight refuses a sequence, the error reaches the root's lifecycle
handlers with one of five codes. Each sets `err.detail.reason` to a token
that says which rule was broken, so a handler can react to one case without
reading the message:

```yaml
failure:
  - when: "err.code == 'sequence/missing-file' && err.detail.reason == 'reference_not_found'"
    say: "Task target {{ err.detail.reference }} does not exist yet."
  - when: "err.code == 'sequence/not-allowed' && err.detail.reason == 'with_reserved_key'"
    say: "Rename the input {{ err.detail.key }} in task {{ err.detail.task }}."
```

| Code | `err.detail.reason` tokens |
|---|---|
| `sequence/conflict` | `exclusive_executable`, `write_back_collision`, `reference_cycle`, `prep_cycle`, `proxy_cycle`, `group_catalog_duplicate` |
| `sequence/invalid-type` | `operation_mismatch`, `source_shape`, `source_not_a_list`, `retired_list_key`, `external_wrong_type`, `step_name_wrong_type`, `default_values_not_mapping`, `offset_not_a_list`, `operator_item_not_object`, `null_item`, `declaration_shape`, `group_invalid`, `task_timeout_invalid`, `side_effect_not_effect`, `sequence_invalid`, `group_catalog_not_object` |
| `sequence/missing` | `empty`, `step_name_missing`, `offset_missing`, `operator_missing_field`, `operator_empty_name`, `sequence_undefined`, `step_not_executable`, `markdown_sequence_without_action`, `group_catalog_missing`, `no_executable` |
| `sequence/missing-file` | `missing_document`, `reference_not_found`, `invalid_file_reference`, `declaration_load` |
| `sequence/not-allowed` | `default_values_reserved_key`, `reserved_template_key`, `task_option_invalid`, `task_target_invalid`, `reserved_state_key`, `unknown_task_field`, `source_offset_without_path`, `source_missing_reference`, `source_operator_form`, `source_unclosed_operator`, `source_extra_operator`, `source_trailing_text`, `unknown_operator`, `operator_arity`, `offset_unsupported`, `declaration_misplaced`, `reference_invalid`, `nested_sequence`, `markdown_row_action`, `markdown_row_option`, `list_not_runnable`, `unsupported_construct`, `with_reserved_key`, `task_unsupported`, `interactive_rejected`, `remote_reference` |

The other `err.detail` fields name what the rule is about, such as the
`step`, `key`, `reference`, or `executables`. Each code's message template
declares the full list.

### Dry run

`--dry-run` checks the whole sequence and previews each prompt that
composes, without running anything. It reads the tree the way a real run's
preflight does, reports every problem in one pass under the task it belongs
to, and composes each prompt task against the state it has before the run.
A value the run writes before a task composes is not read as settled (see
[What a dry run reads as known only at launch](#what-a-dry-run-reads-as-known-only-at-launch)).
The report goes to stderr, the previews
to stdout. The exit status is `0` for a clean or info-only report, `1`
for warnings alone, and `2` for any error or a usage error. `--json`
replaces both streams with one JSON report on stdout, including a
`models` array with each predicted task's provider, model and source.
See [claudine sequence — Dry run](claudine/docs/cli/sequence.md#dry-run) for the
report's layout.

Nothing runs, whatever the YOLO setting:

| Element | In a dry run |
|---|---|
| `shell:` task | Not run. Reported as not checked; its command is not approved. A command the built-in blacklist refuses, exact or templated, is an error entry under the task (`shell/not-approved/non-interactive`, `shell/not-approved/rejected`), as the real run refuses it before any task starts. |
| `side_effect:` task | Not run. Reported as not checked; no file is written and no runtime `set` is applied. |
| `$( … )` value, `::shell` line, `::shell-block` | Not run. Left as written in the preview, marked `[not evaluated in a dry run]`, and reported as not checked, together with anything that reads its value. A `::shell` line or lifecycle `shell` action the built-in blacklist refuses is an error entry (`shell/not-approved/non-interactive`, `shell/not-approved/rejected`); a frontmatter `$( … )` value it refuses is reported as `shell/failed`, `shell/malformed`, `shell/not-approved/non-interactive`, `shell/not-approved/rejected`, `shell/timed-out`. |
| A list built by `$( … )` | Not run, so its tasks are reported as not checked. A command the built-in blacklist refuses is an error entry at the root (`shell/not-approved/non-interactive`, `shell/not-approved/rejected`), as the real run refuses it before any task starts. |
| `loop:` | No pass runs and no gate, condition, or action is evaluated. The pre-run probe of a looping root binds no `loop`, so there `loop.count` reads as `null` and `loop.count + 1` is the error the real run stops at. |
| Task `when:` | Not evaluated; the task is checked as if it runs. |
| Inline container `$schema` | Its syntax is checked; the values it judges at its turn are not, and it is reported as not checked. The root's and referenced documents' `$schema`, every `$state`, and missing inputs are judged as in a live run. |
| A sequence document whose own values or `$schema` fail | One error under the document (or the `sequence:` task that reached it). Its prompt tasks' inputs and previews, and its body steps' previews, are reported as not checked, since a live run stops at that verdict before they run. A failure of the invocation document's own values that only the launch environment decides (`prompt: "{{ env.AGENT == 'goose' ? 'Read.' : 10 / 0 }}"`) is left to the pre-run probe of each root step instead, as a live run leaves that verdict to it. |
| Lifecycle events | None fire. A value an event would `set` is known only at launch: what reads it is not checked (see below). A required input the root's `initialize` writes with a literal `set` is reported as not checked, not missing. A file the root's `initialize` creates is not checked, not missing (see [Files the root's `initialize` creates](#files-the-roots-initialize-creates)). A schema check of a property the root's `initialize` assigns is `not checked` even when the value held before that stack passes. A document the root calls inherits what the root's `initialize` or `start` writes beneath its own values, so where the document, a document between it and the root, the task's `with:`, or a setter gives the property a value, that value is previewed and checked: with `initialize: [{ set: { rank: 8 } }]` (or the same `start` stack) in the root and `rank: 1` in a referenced `child.yaml`, a prompt of `child.yaml` reading `{{ rank }}` previews `1`, and a `child.yaml` row's `with: { label: "r{{ rank }}" }` previews `label` as `r1`. Where none of them does, the read stays not checked. |
| `prep` | Targets do not run. |
| Remote `::file` or `::code` | Fetched when the configured `network` permission allows the host, with nothing cached; a denied host is the same refusal a real run reports. |
| Provider arguments | A provider switch written before `--` that the chosen provider cannot take, such as `-c x=y` for `claude`, are an error entry under the task (`agent/unsupported`), as the real run refuses them before launch. Arguments after `--` are forwarded as written and never checked. |
| Provider | Chosen by the same rules as a real run, and never launched. The finding lists each source it read; see [claudine sequence — Choosing providers](claudine/docs/cli/sequence.md#choosing-providers). |
| Launch environment | `env.AGENT` and `ctx.agent` name the chosen provider. `ctx.model` names the predicted model or displays `default`. The preview supplies `env.MODEL` for a predicted model from Tiers 1–5 and `env.YOLO` for the bypass the launch would request: `true` under `--yolo` or `CLAUDINE_YOLO=true`, else the document's effective `yolo` (its own value, the task's `with:`, or what the sequence passed down), read from frontmatter alone. When that value cannot be read before launch and the invocation did not request the bypass, what reads `env.YOLO` is not checked. These bindings are available in passes whose real stage has a chosen provider: the pre-run probe of each root step (that step's provider), a root body step and a `prompt:` task at their turn, and a task's input check. The inclusion walk and a `prompt:` document's shell approval discovery run before any provider is chosen and bind none. |
| Files | Nothing is written: no configuration, cache, approval record, or `inline-compose` write-back. |

Each prompt task and body step also gets the completion check of
[Container inputs and prompt inputs](#container-inputs-and-prompt-inputs),
graded per task as in a direct dry run (see
[Composition → Dry Run](../composition.md#what-it-checks)): a `compose`
prompt certain to miss a required property is an `output/required-property`
error (exit `2`), any other finding a warning (exit `1`). A property that an
earlier task or an enclosing event writes is not graded: the task gets an
``ℹ not checked: completion of `…` `` row and the exit status is unchanged.
After an earlier step whose writes cannot be listed (a `shell:` task, for
example), a missing property is a `possible` warning, never an error.

```yaml
kind: sequence
sequence:
    - name: publish
      side_effect: { set: { summary: ready } }
    - name: read
      prompt: ./needs.md   # declares summary: string(required)
```

Here `read` reports ``not checked: completion of `summary` `` and the dry
run exits `0`; without `publish`, `read` is an error. A nested body step is
graded with its document's events masked, as it runs.

#### What a dry run reads as known only at launch

Some values a task reads are written by the run before the task composes.
The dry run cannot know them, so a check that reads one is reported as
`not checked` instead of being judged on the value the file holds now:

| Value | Example | Known only at launch |
|---|---|---|
| A key any lifecycle `set` in the sequence may write | an earlier task's `success: [{ set: { topic: a } }]`, the root's `initialize` | yes, for every task's prompt |
| A `with:` value that reads such a key, directly or through the sequence's values | `with: { topic: "{{ choice }}" }` with `choice: "{{ topic }}"` | yes |
| `seq.outputs` | `::block when="length(seq.outputs) > 0"` | yes, except for a first step outside any loop, whose outputs are empty |
| `seq.run_id` | | yes |
| `loop.*` inside a looping container or document | `::block when="loop.count >= 1"` | yes |
| `group.*` inside a group (a leg of an inline group, a group file, or a catalog entry, at any depth below it) | `::block when="group.topic == 'research'"` | yes: the group binds it only when it starts, from `variables` it reads again then. Outside every group the read is the scope error both runs refuse |
| The provider and model of a task decided at launch | `::block when="env.AGENT == 'goose'"` under `with: { agent: "{{ choice }}" }` | yes, for `env.AGENT`, `env.MODEL`, `ctx.agent`, and `ctx.model` |
| A group leg's default `operation`, read by a looping `prompt:` document | `env.OPERATION` | yes; a task's own `operation:` is known |
| The step's position and neighbors | `seq.index`, `seq.name`, `seq.is_last`, `seq.previous` | no: the plan fixes them |
| A literal value | `with: { topic: a }` beside a write of another key | no |

What counts is the value a read selects, not how the expression is
written: `seq.outputs`, `seq['outputs']`, `(seq).outputs`, and
`seq['out' + 'puts']` are all the same launch-time read, and
`seq['index'] == 2` is the same static check as `seq.index == 2`. A
prompt's own `seq:` frontmatter property, read as `fm.seq.outputs` or
`fm['seq'].outputs`, is the document's value and is checked as written.

A read of such a value behaves like any value a dry run leaves as written:

```mermaid
flowchart LR
    W["writer.md: success sets topic"] --> R["reader.md reads topic"]
    R --> B["::block when=topic == 'a'<br/>shown as written, conditional"]
    R --> S["$schema on topic<br/>not checked: schema check"]
    R --> I["{{ topic }}<br/>left as written, marked"]
```

So a prompt wholly guarded by `::block when="topic == 'a'"` previews the
block as written, marked `[not evaluated in a dry run]`, with one
`ℹ not checked: ` row, and is not called empty. When the earlier task
writes an unrelated key instead, `topic` is known and the empty prompt is
the proven error the real run also stops at.

A `with:` value that fails over values the dry run already knows is not one
of these. An unknown function, a call that cannot bind, or an operation its
values refuse fails the task at its turn, so the dry run reports it at the
entry:

```yaml
sequence:
  - name: review
    prompt: ./review.md
    with:
      size: "{{ nosuchfn(1) }}"   # error: `sequence[0].with.size` could not be resolved
```

It reports this even when `size=…` on the command line replaces what the
prompt reads, because the task's turn still evaluates the entry. It reports
nothing when the failure could be cured before the turn: the value reads a
key the run writes, `env`, or `ctx`; it fails reading a file or a remote; or
the task has a `when:` guard.

The rule is the same one that decides a provider at launch: a key counts as
written when any lifecycle stack, side effect, or document the walk reads
may `set` it, whatever its position, so a document's own `success` writing
a key it reads also leaves that read unchecked. Two checks keep the value
as it is before any task, because a real run makes them before any task:
an inclusion's target (`::file ./{{ topic }}.md` must exist when the
sequence starts) and a sequence document's own `$schema`. The root's own
`initialize` runs before even those, so a key it assigns is known only at
launch there too: with `topic: old` and
`initialize: [{ set: { topic: new } }]`, the dry run leaves
`::file ./{{ topic }}.md` `not checked` rather than reporting `./old.md`
missing, while a key only a task writes is still read as it is. A document
the root calls is different: it inherits that write beneath its own values,
so a key it gives a value is read as it holds it (see the Lifecycle events
row above). When the
sequence starts no step has a position yet, so an inclusion target that
reads `seq.index` reads it as unset: `::file ./{{ seq.index == 2 ? 'a' :
'missing' }}.md` is checked as `./missing.md`, as the real run checks it. A group value is
likewise unset then: `::file ./{{ group.topic }}.md` in a group leg is
checked as `./.md` and reported missing, as the real run reports it, even
when the group's `topic` names a file that exists. A standalone
`compose` or `inline-compose` composes the document with its own values,
which its `initialize` `set` writes do not change, so those dry runs judge
them as written. A frontmatter verb that rewrites the document itself is
different: the real command rereads the file after `initialize`, so a key
it writes is known only at launch. Given `ready: false`,
`initialize: [{ set_frontmatter: [doc.md, ready, true] }]`, and a body
wholly guarded by `::block when="ready"`, the dry run leaves the block
`not checked` rather than calling the prompt empty; the same write to
another file keeps the empty-body error. The same holds for a field the
command reads by name from the reread document rather than through an
expression:

- a rewritten `prologue:` or `epilogue:` names no target in the dry run,
  so `prologue: ./missing.md` with
  `initialize: [{ set_frontmatter: [doc.md, prologue, ./intro.md] }]` is a
  `not checked` transclusion, not a missing file; the document's other
  inclusions are still checked;
- a rewritten inline `prompt:` is the run's to know, so an empty
  `prompt: ""` that `initialize` fills is a `not checked` frontmatter
  value, not an empty prompt;
- a rewritten `ignore_invalid:` decides only at launch whether a missing
  inclusion stops the run, so the document's failing inclusions are
  `not checked`;
- a rewritten `interactive:` decides only at launch whether the session is
  interactive, so a provider that needs a model only in a non-interactive
  run (OpenCode) has its model requirement `not checked`, and so do the
  refusals of an interactive session (an inline composition the provider
  cannot capture, a requested timeout), unless `--interactive`,
  `--no-interactive`, or an `interactive=` setter decides the session
  instead.

The document may be named `doc.md` or `./doc.md`, or by a `{{ … }}` target
that could name it. A field the command decides from the document before
its `initialize` runs keeps its old verdict in both runs: a rewritten
`agent` or `model` (provider selection), `$schema` (the pre-launch schema check), or a
sequence's root `sequence:` list is refused on the value the file holds. A
`merge_frontmatter` of a value (`"{{ patch }}"`) names its keys only when
it runs, so the document's inputs and preview are both `not checked`, and
so is every field above; an object literal (`"{{ {ready: true} }}"`) names
them. A sequence's root body step is still
judged on the old value: the real run's pre-run probe composes it first
and stops there. A *file* that `initialize` writes is different too: see
the next section.

#### Files the root's `initialize` creates

A real run runs the root document's `initialize` before it reads anything
else, so a file that event creates exists by the time an inclusion, a task
file, a schema, or a data read needs it, and a file whose contents it
changes (an append or a frontmatter rewrite) already holds the new
contents. The dry run runs no event, so it looks for those writes in the
stack instead: each `ensure_file`, `append_line`, `append_jsonl`, or
frontmatter verb (`set_frontmatter`, …), including one under a `when:`
branch. A verdict that depends
on what such a file holds, or on whether it exists, is reported as
`ℹ not checked`, known only at launch, instead of being judged on the file
as it is now:

```yaml
kind: sequence
agent: claude
initialize:
  - ensure_file: [gen/notes.md, "Notes."]
sequence:
  - name: review
    prompt: review.md        # review.md has `::file gen/notes.md`
```

```text
ℹ not checked: transclusion (reads `gen/notes.md`, which the run creates before this point, so it is known only at launch)
```

| Reader | What is not checked |
|---|---|
| `::file`, `::code`, `prologue:`, `epilogue:` | the inclusion; the preview keeps it as written |
| `prompt:`, `task:`, `group:`, a group catalog, a nested `sequence:` file | the task, and everything below it |
| the root `sequence:` file | the tasks |
| `$schema` | the schema check and the preview it judges |
| `load_data(…)`, `frontmatter(…)`, `try_frontmatter(…)`, `markdown_title(…)`, `markdown_body_empty(…)`, `validate_schema(…)` (the document, its `$schema` file, and the files its named types import) | the interpolation or `::block` condition that reads it |
| `file_exists(…)` | the `::block` condition, for a file that does not exist yet |
| `find_files(…)` | the condition or interpolation, when a file the run creates could join the listing |

What each effect changes decides which verdicts wait:

| Effect | The file does not exist yet | The file exists |
|---|---|---|
| `ensure_file` | its existence and content | nothing: the effect leaves an existing file as it is |
| `append_line`, `append_jsonl` | its existence and content | its content; it still exists, so `file_exists` stays `true` |
| `set_frontmatter`, `merge_frontmatter`, `delete_frontmatter`, `increment_frontmatter`, `decrement_frontmatter`, `append_frontmatter`, `prepend_frontmatter` | nothing: the effect refuses an absent file, so it is still missing | its content; it still exists |

For example, a root that appends a row to an existing, blank
`gen/rows.jsonl` leaves `::block when="length(load_data('gen/rows.jsonl')) > 0"`
unchecked, where an `ensure_file` on the same file keeps the empty-body
error, since the run reads the same blank file. An appended row to an
existing root `sequence: list.yaml` leaves the task list unchecked: the run
reads the rows the append adds.

The rules that decide what counts:

- **Only the root's `initialize` counts before any task runs**: the
  sequence document's, or the document's own for `compose` and
  `inline-compose`. A prompt's own `initialize` and an earlier task run
  after the sequence pre-flight has checked the invocation document's and
  explicit prompt tasks' inclusions, so an inclusion that requires a file
  at that boundary still fails if the file is missing (see
  [Phase 1 — Static preflight](#phase-1--static-preflight)).
- **An earlier task's writes count at a later task's turn.** A
  `side_effect:`, the lifecycle events of an earlier `prompt:` task's
  document, and every event of an earlier group or nested sequence run
  before the tasks after it, so the checks a real run makes only when a
  later task starts (its `with:` values, its inputs, and its preview)
  leave a read of that file `not checked`:

  ```yaml
  sequence:
    - name: writer
      side_effect:
        ensure_file: [gen/facts.md, Generated]
    - name: reader
      prompt: reader.md   # ::block when="file_exists('gen/facts.md')"
  ```

  The reader's block is `not checked` instead of making the prompt empty.
  Each `with:` value is judged on its own: when two tasks, or two keys of
  one task, bind the same `{{ file_exists('gen/facts.md') }}`, every one
  of them is known only at its task's turn. The same holds for a file the
  root's `initialize` writes, where an `agent` such a value selects, and
  the model check that depends on it, are decided at launch too. Provider
  selection itself runs before any task, so an `agent` that reads a file
  only an earlier task writes is judged on the file as it is then, in both
  runs.
  The write must come first in the list: a reader before its writer, a
  writer of another file, and a static `::file gen/facts.md` of a file
  that does not exist when the sequence starts are judged as they are in
  both runs. A writer's destination written with `{{ … }}` is treated as
  every file its literal text allows. A shell command's writes are not
  known, and a group's legs, which run together, see only the legs listed
  before them.
- **Events that fire before a task count at its turn too.** The root's
  `start` runs after the pre-flight and before task one, so every task's
  own checks read its writes, while the pre-flight's reads (a static
  `::file`) do not. A group's or nested sequence's `initialize` and `start`
  run before its children, so every child and leg reads their writes:

  ```yaml
  sequence:
    - name: box
      start: [{ ensure_file: [gen/facts.md, Generated] }]
      sequence:
        - name: reader
          prompt: reader.md   # ::block when="file_exists('gen/facts.md')"
  ```

  A container's other events (`success`, `blocked`, `failure`,
  `cancelled`, `finalize`, its `loop` gate) run after its children, so
  only the tasks after the container read their writes, whichever outcome
  the run takes. The root's `success` and `finalize` run after every task
  and reach none.
  A nested body step reads its prompt at its own turn. If its container's
  `initialize` adds a `prologue:` to the same Markdown file, the dry run
  leaves that section unchecked and can still check known body text.
- **A file is matched by the entry it names**, not by its spelling:
  `./gen/../gen/notes.md`, a path through a symbolic link, or another case
  on a case-insensitive volume all name the same file.
- **A file no effect changes is read as it is.**
- **Anything else is still missing.** A sibling `::file missing.md` beside
  an initialized `::file gen/notes.md` is refused in both runs, while the
  initialized one stays unchecked.
- **A target written with `{{ … }}` is resolved as the run resolves it**,
  from the root's own values and the values passed after the file
  (`target: gen/notes.md` and `ensure_file: ["{{ target }}", "Notes."]` is
  the file `gen/notes.md`). It is resolved only when it reads nothing the
  event alone knows: no function call, no `ctx` or `env`, no value a `set`
  in the stack writes, no value a frontmatter verb in the stack writes into
  the document itself (`set_frontmatter: [doc.md, dest, gen/notes.md]`
  before `ensure_file: ["{{ dest }}", …]`), and no value that is itself a
  `{{ … }}` or `$( … )`.
- **A target the dry run cannot resolve claims no file**, but no file it
  could create is reported missing, and no file it could append to is
  judged on its current bytes. Its literal text bounds where that is:
  `ensure_file: ["gen/{{ lower(name) }}.md"]` leaves a missing
  `gen/anything.md` unchecked and still refuses a missing `other/x.md`; a
  target that starts with `{{ … }}` could be any file in the mutation root.
- **A target outside the mutation root does not count.** The effect refuses
  to write outside the repository (or, outside any repository, the launch
  folder), so the real `initialize` fails there and creates nothing. The
  dry run reads the file as it is, so `ensure_file: ../elsewhere/notes.md`
  beside `::file ../elsewhere/notes.md` is reported missing.

Two more passes of a real run compose a task's prompt before any task
starts, and the dry run makes each with the state the run has then. What
either refuses is an error entry, the failure the real run stops at; the
preview of the later composition still leaves the launch-time value
unchecked, so the exit status `2` never comes from a verdict on it:

| Pass | What it composes | State it reads | Example it refuses |
|---|---|---|---|
| Shell approval discovery | every `prompt:` task's document: its frontmatter values, `::shell` directives, and the inline `prompt` | no `seq`, `loop`, or `group` yet: each reads as `null` | `ready: "{{ length(seq.outputs) > 0 ? 'yes' : 'no' }}"`: `length` of `null` (`expression/arguments/invalid-value`, `expression/invalid-type`, `expression/malformed`, `expression/not-allowed`, `expression/unknown`) |
| The pre-run probe of each root step | the invocation document, for every root step: its body (or its inline `prompt`), `prologue:`, and `epilogue:`; a step that names its own executable accepts an empty body | the step's position, no outputs yet, the root `initialize` writes, and nothing a task writes; no `loop`, so `loop.*` reads as `null` | a body wholly guarded by `::block when="length(seq.outputs) > 0"`, or by a key a prompt task's `success` writes: the empty body (`body/empty`) |

The probe composes the invocation document even when every task names its
own `prompt:`, so what it proves there is an error entry under the document,
located at the directive or the `prologue:`/`epilogue:` value, and the run
stops before any task. A step without an executable can compose a section
as its entire prompt. For example, a sequence with `prologue: ./intro.md`
and a step that only declares `name: review` previews the text of
`intro.md` even when the invocation has no body. A section the root's
`initialize` creates stays unchecked in the dry run.

A Markdown state sequence probes its document action at each row's position.

```markdown
---
first: 0
second: 0
sequence: [one, two]
---

{{ seq.index == 1 ? 10 / first : 1 }}

{{ seq.index == 2 ? 10 / second : 1 }}
```

The dry run reports both divisions, one at state `one` (`sequence[0]`)
and one at state `two` (`sequence[1]`). The live run stops at the first
refusal. Correcting `first` leaves only the second. A missing inclusion
the root's `initialize` creates stays unchecked in the dry run.

When the document's own values fail their checks (an inline
`prompt: "{{ 10 / divisor }}"` with `divisor: 0` is evaluated as a value),
the real run stops at that verdict before it composes, so the dry run
reports the composition at each position as
`ℹ not checked: composition (seq.md failed its own checks)`. Its
inclusions do not depend on that verdict, and a real run's pre-flight walks
them first, so a missing `::file` in the inline `prompt`, or in a task's own
prompt, is still an error entry beside it.

An unavailable task list also leaves the invocation document's known
inclusions available to check. For example, a command-backed list is
unchecked, while a missing `::file` target in the invocation is still an
error when the captured file-read policy permits the check.
A loaded sequence document also keeps its independent schema findings.
For example, `mode: true` has its own finding beside `sequence: null` when
the document supplies the whole list to another sequence.

A document the run reads only for its
tasks (a referenced sequence, a root `sequence: sub.md` source, a group
file, a group catalog) is not composed, so a directive in its body is not
checked.

The approval pass reads every `seq` member as `null`, the step's position
included: `step: "{{ seq.index + 1 }}"` in a prompt's frontmatter stops the
run there, though the same expression in the prompt's body, which the pass
does not evaluate, is composed at the task's turn with its position. The
dry run therefore makes this pass for every prompt that reads `seq`,
`loop`, or `group`, or includes another file (whose reads it cannot see
from the prompt), and for no other. The approval pass does not evaluate
`::block` conditions, so a prompt guarded by `seq.outputs` stays conditional; a probe that reads a key the
root's `initialize` writes leaves it unchecked, since the dry run does not
run `initialize`.

If a prompt file composes to nothing at the task's turn, the live failure
names the file, explains the cause, and suggests an edit. For example, if
`::block when="review"` guards the entire body and `review` is false, the
failure names the condition and its line. Set `review: true` or add text
outside the block to give the task a prompt.

Both passes read a value the dry run cannot know as unknown, as the preview
does: a missing input, a `with:` value known only at the task's turn
(`topic: "{{ has_alias('ll') }}"`), a `$( … )` value, or a file the root's
`initialize` creates. A `::file ./{{ topic }}.md` or `prologue:` that
names its file by such a value is `ℹ not checked`, never a parse failure or
a missing file, and a prompt whose only other content was left out is not
reported empty, since the real run includes whatever that value names.

What the approval pass refuses can also be the document's shape rather
than a value. It approves the exact command or inclusion that will run, so
a `::shell` line, `::file`/`::code` target, or `as_markdown(…)` argument
built from a value it does not evaluate as composition will is refused
whatever that value turns out to be: a shell probe (`has_alias(…)`), a
lazy `current.*` read, a frontmatter `$( … )` value, or a frontmatter
value that reads one. The dry run reports that refusal as the run's error
(`shell/failed`, `shell/malformed`, `shell/not-approved/non-interactive`, `shell/not-approved/rejected`, `shell/timed-out`, titled "Shell Command Shape Is Not Known Before the Run"), for a `prompt:` task, a root
step composing the root's body, and the probe at every other step's
position alike. The refusal is about the shape, not what the composition
evaluates, so a `{{ 10 / divisor }}` beside it is still composed and
reported too:

```markdown
---
topic: "{{ has_alias('zz') }}"
---
::file ./{{ topic }}.md
```

The same value supplied by the caller is different: a task's
`with: { topic: "{{ has_alias('zz') }}" }` reaches the prompt as data,
which the approval pass reads like any other input, so the shape is known
and only the value waits. Both runs accept it, and the dry run leaves the
inclusion `ℹ not checked`.

A dry run never asks, so a choice a real run would ask you for is graded by
whether that real run could ask:

- **A task with no provider** is a warning when stderr is a terminal (the
  real run opens the provider review screen) and an error otherwise. An
  unknown provider name, or one whose program is not on `PATH`, is an error
  either way.
- **A missing required input** is a warning when the real run could collect
  every missing value (`prompt_for_missing` is on, stdin and stderr are both
  terminals, and each value has a type the input prompt can collect), and an
  error otherwise.

Either way the exit status is `2`, so a script running without a terminal
sees the same verdict a person would.

`--dry-run-shell` was removed; it is a usage error with or without
`--dry-run`. To see what a `shell:` task does, run the sequence.

## Requiring caller input

A document declaring `required` schema properties it does not define is asking
the caller for them. That includes the sequence document itself: its root
`$schema` declares the inputs its caller supplies, in YAML as in Markdown.

```yaml
# complete.yaml
kind: sequence
$schema:
    spec: file(required;eager) -> the specification to complete
plan: "{{ dirname(absolute(spec)) + '/plan.md' }}"
sequence:
    - name: planning
      sequence:
          - name: plan
            when: "!file_exists(plan)"
            prompt: ./plan.md
            with: { plan: "{{ plan }}" }
```

`claudine sequence complete.yaml spec=work/spec.md` (or with the setter
before the file; argument order does not matter) resolves `spec` from the
directory you ran it in, converts it, derives `plan` from it, and the
`planning` step reads both. Run from the repository root, `spec` reads
`work/spec.md`. `plan` starts from `absolute(spec)` because text built from
`spec` itself would be new text, looked up again from `complete.yaml`'s
folder rather than beside the selected file.

Well-designed sequences front-load that interaction, and Claudine helps two
ways:

1. Preflight approves **all** shell expansion across the entire sequence before
   the first step starts — including commands in conditional blocks that will
   never run. No exceptions. Once the sequence starts, nothing stops to ask.
2. Missing inputs aggregate across every step, every referenced prompt
   document, and every sequence document that owns steps (the root and each
   referenced sequence, reached directly, through a nested container, or
   through a group leg) into one interactive collection pass. An empty
   sequence's document is judged too. For a sequence document that means
   every `required` input; for a prompt, only its `required; eager` ones (see
   [Container inputs and prompt inputs](#container-inputs-and-prompt-inputs)).

Collection runs after the root's shell-free `initialize`, so a value its
`set` writes counts as supplied. It prepares each document passively: no
lifecycle event, shell command, or provider runs while requirements are
gathered. Without a terminal, Claudine reports every missing input at once
and exits with status 1, after the root's `blocked` and `finalize` stacks:

```text
Missing required schema properties in 2 documents of the sequence.

Document /work/root.md
  - `topic`: string — what is reviewed

Document /work/lists/child.yaml (`sequence[0].sequence`)
  - `reviewer`: string — who signs off
```

A referenced document's entry names the property path that reached it.
A value the root's `initialize` writes counts on every route: the root's own
steps, an empty root, and a document the root or one of its containers
references. Given

```yaml
kind: sequence
$schema:
    who: string(required)
initialize:
    - set: { who: ada }
sequence:
    - name: work
      shell: "echo {{ who }}"
```

`claudine sequence root.yaml` prints `ada`, and nothing is reported missing.
A dry run fires no `initialize`, so under `--dry-run` the same file reports
the input `who` as not checked rather than missing; supply it as a setter
(`who=ada`) to preview with it.

When only the root is missing inputs and it has steps that compose a prompt,
the report lists them under those steps instead (`Step 1: p (/work/f.md)`),
because each such step composes with the root's frontmatter. Two kinds of requirement never ask the caller:
a required `$state` field (a step that lacks it fails validation), and an
inline container's `$schema`, which is checked at the container's turn.

### Container inputs and prompt inputs

A sequence or group container sends no prompt of its own; it reads its
inputs to build its task list and to pass values to its children. So every
`required` input a container declares is due when the container is
prepared, before its first task, whether its list is written inline or in a
file another document references:

```yaml
# review.yaml
kind: sequence
$schema:
    target: string(required)   # due before any task: asked for, or the run is refused
sequence:
    - name: check
      prompt: ./check.md
```

A prompt document, whether a `prompt:` task's target or a Markdown
sequence whose steps send its own body to the provider, follows the prompt
timing instead (see
[Composition → When a required property is due](../composition.md#when-a-required-property-is-due)):
only its `required; eager` inputs are due at launch. A required, non-eager
one can come from the task's `with:`, from an earlier task's write, or from
the prompt's own `start`, and is checked at that step's completion verdict.
A body step runs with the document's lifecycle events masked, since they
run around the whole sequence, so its own `start` cannot supply the value.

Before the first task, the sequence checks every prompt it will run with
the same admission check a direct `compose` makes. When a prompt is certain
to reach its verdict without a required property, and no earlier task,
`when:` guard, enclosing event, or recovery could change that, the run is
refused before any task starts, through the **root's** `blocked` event with
`err.code == 'output/required-property'`:

```yaml
kind: sequence
sequence:
    - name: one
      prompt: ./needs.md   # declares summary: string(required) and sets nothing
blocked:
    - when: "err.code == 'output/required-property'"
      then:
          - warn: "A task needs {{ err.detail.property }}; pass it with `with:` or a setter."
```

Every prompt the run sends counts, wherever its row is written: an explicit
`prompt:` task, a step that sends the root's body, and a body step of a
nested sequence, which composes that sequence's own document under the
values its container hands it, with the document's events masked. Rows
written inline, in a referenced sequence file, or selected out of a file
(`sequence: './child.md -> rows'`) are checked alike. The events of a whole
document a root `sequence:` names never run, but this check still counts
them as an enclosing container's events, so they can only leave a prompt to
its turn. A root that retries is checked again before its retried attempt's
first task, with the values the earlier attempt wrote.

A prompt that an entry event calls counts too. That is a `prep` or `proxy`
written with a literal file name at the top level of the root's `start`, of
a nested sequence's `initialize` or `start`, or of an explicit prompt's own
`initialize` or `start`: it runs whenever that event does. The check judges
the target as the call runs it, under its own events and recovery. Every
key the call's `with:` names, and every key the caller may hand down, counts
as possibly supplied, so only a target that can receive the value from
nowhere is refused:

```yaml
kind: sequence
sequence:
    - name: draft
      prompt: ./draft.md
    - name: review
      sequence:
          - name: check
            prompt: ./check.md
      start:
          - prep: ./setup.md   # declares revision: string(required); nothing passes it
```

Here `draft.md` never launches: the run is refused through the root's
`blocked`, naming `setup.md`. A call is left to its turn instead when it
sits under a `when:`, has `no_error: true`, builds its target with
`{{ … }}`, or calls a sequence. It is also left when it belongs to a group's
events, when the caller's events could recover from its failure (a `retry`,
`proxy`, `skip`, or `break`), or when the caller's `initialize` and `start`
also hold another command, `edit`, or call, or write a file.

A call the run cannot reach is not judged at all. A `stop` earlier in the
same event ends that event, so a call after it never runs, and a `skip`,
`proxy`, `break`, `error`, or `retry` earlier in the caller's `initialize`
or `start` leaves the caller before it. A `stop` written under
`when: "true"` counts as written alone. Under any other `when:` the
earlier action may or may not run, so the call is left to its turn, and
`--dry-run` reports its target's finding only as a possible warning
(exit 1), never as a certain error:

```yaml
start:
    - when: "true"
      then: [stop]
    - prep: ./setup.md   # never runs: `stop` ended `start`
```

A prompt's own `initialize` runs at its turn, before its check, so the
same holds for the prompt itself. A prompt (an explicit `prompt:` task, a
group leg, or a call's target) whose `initialize` always `skip`s or
`proxy`s never reaches its own check and is never refused for it; one whose
`initialize` may do so (under a `when:`) gets only a warning. The root's own
`initialize` works the same way for every prompt of the run: a root that
always skips refuses nothing.

A target that calls on is followed the same way. When `setup.md` itself
starts with `- prep: ./seed.md`, `seed.md` is judged too, as a prompt that
receives whatever reached `setup.md`. A call in the target's own
`initialize` runs before the target's check, and one in its `start` after
it, so a `start` call is certain only when the target's own check passes.
When Claudine cannot prepare the target's own schema, its launch may be
refused before `start`, so a finding of a target its `start` calls is only
possible.
The target's own `failure` recovery can keep a later call's refusal from
standing. A chain that returns to a document already on it
(`setup.md` → `seed.md` → `setup.md`) stops there, and a chain is followed
through at most eight documents.

`claudine sequence … --dry-run` reports the same targets: each finding is an
`output/required-property` row under the task whose events make the call
(the root's, for its `start`), placed at the property's declaration in the
target. A certain refusal is an error (exit 2), a finding for a call the
run may not reach is a warning (exit 1), and a call the check does not
follow gets no row.

An earlier step whose writes Claudine cannot list counts as one that could
supply the value: a `shell:` task, a `shell`, `edit`, `prep`, or `proxy` in
an enclosing container's `initialize` or `start` or in the events of an
earlier task (including an earlier prompt's own events), a rewrite of
the root by its `initialize` whose keys are known only when it runs, and a body step
whose document may run a command (`$( … )`, `::shell`) or read another
file into itself. A prompt after one is never refused before the first task;
it is checked at its turn, against the file as that command left it. The
legs of a group with `max_parallel: 1` run one after another, so an earlier
leg's command counts for a later leg; in a group running legs together it
does not.

Otherwise each prompt is checked again at its turn, with the values it
actually has. A refusal there is the task's: the prompt document's own
`blocked` runs, and the enclosing container's `failure` receives the
failed task with the same `err.code`. One leg of a parallel group never supplies a value to another
leg, since they run at the same time.

Claudine cannot guarantee that runtime mutations satisfy every later step. If
just-in-time validation still finds a required property missing, the normal
behavior applies: interactive collection in a serial TTY context, a typed error
otherwise. Arrange for earlier tasks to `set` what later tasks require.

**Each step that composes a document reaches its own completion verdict.**
A composition that ends with a `required` property missing or a value of
the wrong type fails at that step. An unhandled failure stops the sequence.
The schema describes the composition document and its lifecycle. A
property that is only meant to accumulate across steps must therefore not be
declared `required`. Values supplied transiently — a caller `key=value`, step
state, or a `proxy.with` overlay — count toward the verdict exactly as they
count everywhere else, and are still never written to the source. See
[Composition — Completion Verdict](../composition.md#completion-verdict).

## Operations

Set `operation` on a `compose:` or `inline-compose:` task, or on a
`prompt:` task that targets either kind of composition document. Claudine
exports the value as `OPERATION` for that task and records it in its logs.
The task's value takes precedence over `--operation` on the command line.
The [task options table](#task-options-by-executable) shows which calls
accept `operation` and `flow`.

## Remaining planned behavior

**Planned:** persisted checkpoint/resume; running a `kind: group` file as a
[`prep`](flow-control.md#prep) target; and inventorying `prep` targets in the
front-loaded approval: today a `prep` target is approved as its own invocation
when it runs, under the normal approval policy.
Recursive containers, their lifecycle events and loops, task `when:` guards,
`break` and `prep`, cancellation, and native array/dictionary results are
implemented.


## Container lifecycle and recovery

Try the [executable container example](claudine/docs/examples/sequence-containers.yaml)
for a sequence containing both a nested sequence and a group.

Claudine checks statically reachable task agents before root initialization,
then revisits the plan with the initializer’s writes. Nested containers initialize
when reached and prepare just before their children start. A body-only step
composes the sequence document body without entering another lifecycle.

```mermaid
flowchart TD
    I[initialize] --> P[preparation]
    I -->|skip| X[done without finalize]
    P -->|ready| S[start]
    P -->|error| B[blocked]
    S --> C[children]
    C --> T[success or failure]
    C -->|cancelled; descendants settle| K[cancelled]
    K --> F
    T -->|retry| P
    T -->|proxy| H[target lifecycle]
    T --> F[finalize]
    B --> F
    F --> R{final outcome}
    R -->|success| O[publish native result]
    R -->|failure or cancellation| E[publish nothing]
```

`retry.max_attempts` counts additional attempts. Initialize runs once; a retry
starts another preparation and `start`, without finalizing the abandoned
attempt. For a container without `loop:`, child results and group outcome
summaries reset while runtime writes survive. A looping container instead
restores its outputs and runtime writes to the current pass's entry, preserving
completed passes; see [Retrying a looping container](looping.md#retry-inside-a-looping-container).
In either case, evaluated `retry.with` values apply after that reset and never
modify the source file. Finalize runs once after the last attempt of the pass.

```yaml
failure:
  - retry:
      max_attempts: 1
      with: { attempt_note: second }
```

An unhandled child failure runs cleanup from the innermost primitive outward
and exits with status 1. Logging or `stop` in a failure handler does not recover
it. Timeouts follow this failure path, never cancellation.

```mermaid
flowchart TD
    D[Unhandled child failure after child finalize] --> G{Enclosing group?}
    G -->|fail_fast false| T[Handle leg failure; settle all legs]
    T --> U[Group success; finalize; publish dictionary]
    U --> N[Next sequence step]
    G -->|fail_fast true| A[Stop admission; cancel opted-in legs; settle all]
    A --> F[Group failure handler]
    G -->|No group| S[Sequence failure handler]
    F -->|unrecovered; finalize| S
    S -->|unrecovered; finalize| E[Propagate outward; root exits 1]
```

A dry run fires no lifecycle events, at any depth, and runs no command or
provider. See [Dry run](#dry-run).

### Why a prompt task failed: `err.cause`

When a prompt task's document runs and exits unsuccessfully, the container's
`failure` sees `agent/exited`, with the task in `err.detail.task`, the
document in `err.detail.target`, and the exit code in
`err.detail.exit_code`. If the document classified why it failed, such as a
timeout, an overloaded provider, or an authorization error, that event is
`err.cause`, with its own `code`, `disposition`, and typed `detail`:

| The task's document | The container's `failure` sees |
| --- | --- |
| timed out (`session/timed-out/wall-clock`) and did not recover | `err.code == 'agent/exited'`, `err.cause.code == 'session/timed-out/wall-clock'`, `err.cause.disposition == 'transient'` |
| retried after a timeout, then failed authorization | `agent/exited` with the authorization error as `err.cause`: the cause is the failure that decided the final outcome, after the document's own `retry`, `resume`, and `proxy` |
| exited non-zero with nothing classified | `agent/exited`, no `err.cause` |
| recovered, or was cancelled | no `agent/exited` failure |
| failed before or during launch, or raised an authored `error` | that error's own code (`agent/missing`, `session/conflict`, `lifecycle/failed`, …) with the task on `err.trail`, not `agent/exited` (see [A task that cannot launch](#a-task-that-cannot-launch)) |

This holds for a `compose:` task, its `prompt:` alias, an `inline-compose:`
task, a looping document that stopped on a rate limit, and the final document
after a `proxy` handoff. `err.cause` is one level deep; read the
outer `err.disposition` for the task verdict and `err.cause.disposition` for
the reason. Guard on the cause to retry only temporary failures:

```yaml
kind: sequence
sequence:
  - name: draft
    prompt: ./draft.md
  - name: review
    prompt: ./review.md
failure:
  - when: "err.code == 'agent/exited' && err.cause && err.cause.disposition == 'transient'"
    then:
      - retry: { max_attempts: 3, delay: "2m", backoff: exponential }
```

**A container retry replays earlier tasks.** The retry reruns the attempt from
its first task, so `draft` runs again even though it succeeded. Its disk
writes and any external effects (a pushed branch, a sent message) are not
undone. Retry a whole sequence only when its earlier tasks are safe to run
again. When only the failing task's session should continue, keep the
recovery in that prompt document instead, with `resume` and a `delay` (see
[Flow Control — `resume`](flow-control.md#resume)).

**A container retry's wait cannot be interrupted.** The sequence sleeps
through its `delay` before rerunning the attempt; a Ctrl-C during that sleep
takes effect when it ends, and the command exits `130` without rerunning.
A prompt document's own `retry` or `resume` wait ends at once on Ctrl-C (see
[Flow Control Reference — Waiting before the next attempt](flow-control-reference.md#waiting-before-the-next-attempt)).


## Cancellation

A group with `fail_fast: true` cancels running legs that opt in by declaring
`cancelled:`. An empty stack, `cancelled: []` or `cancelled: {}`, opts in too;
omission does not, and null is invalid. A prompt leg declares the event in its
referenced document. Wrap a shell or side effect in a sequence to give it a
lifecycle and opt it in:

```yaml
sequence:
  - name: checks
    group:
      name: checks
      tasks:
        - name: build
          shell: just build
        - name: review
          sequence:
            - name: review-source
              shell: just review
          cancelled: []
          finalize:
            - info: Review settled
```

If `build` fails while `review` runs, Claudine interrupts the review container
and all its running descendants, including descendants without their own
`cancelled` stack. It waits for those descendants to finish cleanup before
running the container's `cancelled` and then `finalize`. A running leg without
an opt-in runs to completion; its recorded outcome stays succeeded or failed,
but the failed atomic group publishes none of its state. Legs not yet admitted
record `cancelled` with null output and the triggering cause, and fire no events.
The first observed unhandled failure supplies the structured cause, including
the originating group and leg, through `err` in cancellation cleanup.

Ctrl-C interrupts **every** running primitive regardless of opt-in and prevents
later steps from starting. Every entered lifecycle runs its declared
`cancelled` actions followed by `finalize`, with children finishing before
parents begin cleanup. Sibling cleanup can interleave. A primitive that entered
initialize but has not started still gets cleanup, with shells disabled;
a finalized primitive receives no second cleanup. A second Ctrl-C preserves
the force-exit ladder and may cut cleanup short.

```mermaid
flowchart TD
    C[Sibling failure or Ctrl-C] --> A[Stop admission]
    A --> D[Interrupt selected descendants]
    D --> S[Wait for descendant cleanup]
    S --> E[Run owner's cancelled actions]
    E --> F[Run owner's finalize]
    F --> T[Keep cancellation outcome]
```

Cancellation bypasses `failure` recovery. `stop` ends only the cancellation
stack. Recovery in the following `finalize` raises a typed cancellation-recovery
error and launches no replacement work. Cleanup errors remain secondary
diagnostics: they neither change a cancelled leg's outcome nor replace Ctrl-C's
exit status. A normal execution timeout is a failure, never cancellation;
a cleanup-shell timeout is a secondary cleanup error.

The caller sees these Ctrl-C exit values after cleanup:

| Platform | Root `claudine sequence` | Interrupted native provider result |
|---|---|---|
| macOS, Linux, WSL2 | `130` | Normalized to `130` |
| Native Windows | `130` | Normalized to `130`, including native `0xC000013A` |

See [Signal Handling](../signal-handling.md) for the escalation ladder and
platform-specific signal delivery.
