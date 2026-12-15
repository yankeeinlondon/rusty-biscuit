# Sequences and groups

Run `claudine sequence review.md` to apply one Markdown prompt to each state.

```markdown
---
sequence:
  - { name: api, path: src/api }
  - { name: cli, path: src/cli }
---
Review the {{ seq.name }} changes under {{ seq.path }}.
```

To share the rows, put them under `list:` in `roster.yaml` with
`kind: list` and use `sequence: ./roster.yaml` in the Markdown.

Use `claudine sequence workflow.yaml` for executable tasks. This workflow
runs the Markdown sequence above, then runs a group concurrently.

```yaml
kind: sequence
agent: claude
sequence:
  - name: review
    prompt: ./review.md
  - name: checks
    group:
      name: checks
      fail_fast: false
      max_parallel: 2
      tasks:
        - { name: lint, shell: just lint }
        - { name: tests, shell: just test }
  - name: mark-done
    side_effect: { set_frontmatter: ["status.md", "state", "done"] }
finalize:
  - info: "Workflow settled"
```

Claudine approves the workflow's shell commands before its first task
starts. A command with a placeholder in any task after the first is approved
by its typed shape, and each placeholder takes its type from the `$schema` of
the sequence document the command is written in, however deeply it is nested
in inline lists or groups there:

```yaml
# nested.yaml, named by another document as `sequence: ./nested.yaml`
kind: sequence
$schema:
    input: file(required)
sequence:
    - name: inline
      sequence:
          - name: inner
            shell: "echo inner {{ input }}"
```

```yaml
# ~/.darkmatter.yaml
permissions:
    shell-commands:
        - template echo inner {{ file }}
```

A `template echo inner {{{ string }}}` rule covers it too. Commands in a
`kind: task` file, a group file, or a catalog group are typed by no document:
their placeholders are `string`. A file an earlier task edits is refused at
its turn (`shell/failed`, `err.detail.reason == 'approval_closed'`) when the
edit adds a command, or changes a command's text or shape. The full rule and
its table are in `claudine/docs/topics/pre-flight-checks.md`, under "Which
document types a placeholder".

A lifecycle `shell(…)` call has no shape. Its command is resolved once at the
sequence's pre-flight, in any task position, needs those bytes approved, and
runs them at the task's turn even if an earlier step changed a value it read.
A call reading `seq`, `loop`, `group`, or a value derived from them is refused
before the first task (`lifecycle/not-allowed/shell-call`); write
`shell: "echo {{{ seq.index }}}"` instead.

A YAML task can also call the Markdown sequence using
`sequence: ./review.md`. The child starts with its authored frontmatter and
inherits every caller value the caller's schema does not isolate; a value
the child writes itself wins. Use `prompt:` with a sibling `with:` to supply
an explicit value, including one marked `isolated`
([composition.md](composition.md#what-a-called-document-receives)).

`yolo` passes down the same way. A sequence's `yolo: true` requests the
provider's permission bypass for every task document that does not author
`yolo`, through nested sequences too; a task document that authors
`yolo: false`, or a task called `with: { yolo: false }`, stays supervised.
`--yolo` and `CLAUDINE_YOLO=true` outrank both for the whole run. No form of
YOLO approves a shell command. An unattended sequence needs its commands'
rules saved before the first task, and a command first found after that
(a target a task resolves at its turn) runs only if the recorded approvals
cover it; otherwise it is refused (`shell/failed`,
`err.detail.reason == 'approval_closed'`) before its target's `initialize`
runs, even on a terminal.

## Tasks

A task can name one executable.

| Key | Runs |
|---|---|
| `compose: <file-ref>` | a compose document (no `prompt` or `sequence` in its frontmatter), composed whole |
| `inline-compose: <file-ref>` | an inline-compose document (`prompt` and no `sequence`), run inline |
| `prompt: <file-ref>` | a prompt document or a Markdown or data sequence, with its own lifecycle |
| `shell: "cmd"` or `["cmd1", "cmd2"]` | shell commands (default `timeout:` 30s each) |
| `side_effect: { verb: … }` | one lifecycle side-effect verb, as a mapping (a call such as `set_frontmatter(…)` is refused here) |
| `sequence: [...]` or `<file-ref>` | a nested sequence; it may have its own `loop:` and lifecycle events |
| `group: {...}` or a file, or `name@catalog.yaml` | tasks that run concurrently |
| `task: <file-ref>` | a `kind: task` file |
| *(none)* | compose the invocation document for a top-level step or the enclosing sequence document for a nested step |

Markdown state rows use the document's body, document-level `prompt:`,
`prologue:`, or `epilogue:`. An empty sequence still needs an authored
action. A row or template containing a key such as `shell:` or `prompt:`
is refused with `sequence/not-allowed`, including a null-valued
key. Claudine checks authored inline rows before lifecycle entry and
checks computed rows during preflight after `initialize`.

Other task keys (each executable accepts only its own, and any other is
`sequence/not-allowed`; see the options table in
`claudine/docs/topics/flow-control/sequences.md`):
- `name`;
- `when` (false means the task is skipped, not failed);
- `with`, `default-values` (on `compose`, `inline-compose`, `prompt`, and
  `sequence`; a `with` value outranks the target's own and the caller's,
  and only a command-line setter beats it; the target's authored values
  outrank the caller's live values, which pass unless the caller's schema
  isolates them; defaults apply below all of these, the task's own first.
  See [composition.md](composition.md#what-a-called-document-receives));
- `$schema`, `$state`, `template` (inline nested sequences only; see below);
- `timeout` (`shell` only);
- `operation`, `flow` (on `compose:`, `inline-compose:`, and `prompt:` when
  it targets a compose or inline-compose document).

A `compose:` or `inline-compose:` target must be that class of document,
or the task is `sequence/invalid-type`. A `compose:`,
`inline-compose:`, or `prompt:` target is a plain file reference: a `->` or
`::` suffix is `sequence/not-allowed`.

A relative path in a task (`prompt: ./draft.md`, `task:`, `sequence:`,
`group:`, and a `with:` value the prompt types as a file) resolves from the
folder of the file that wrote the task, never the launch folder. A shared
`sub/child.yaml` finds its own neighbors whether it runs directly, is named
by a root (`sequence: sub/child.yaml`), or is nested as a task.

A file a schema already selected (a setter, or a document value typed
`file`) reads as its path from the repository root and passes to a task as
that file: `with: {spec: "{{{ spec }}}"}` or plain inheritance opens the
same file even when a same-named file sits beside the task's prompt, in an
inline list and the same list moved into its own file alike. Known limits:
the rows of a document a root `sequence:` names read its values as text
without that binding, and
pre-flight approval of a referenced document's lifecycle shell commands
resolves `{{{ absolute(spec) }}}` without it.

A task can use an expression such as `sequence: "{{{ fm.next }}}"` for its
target. A path known only at the task’s turn is reported as unchecked in a
dry run. Direct data roots support YAML, JSON, JSON5, JSONL, and NDJSON.

## Document inputs, step types, and templates

A sequence document has three declaration keys, the same in YAML and
Markdown, run directly or referenced:

| Key | Describes |
|---|---|
| `$schema` | the document: its properties and the caller's inputs (setters) |
| `$state` | every step's state in this document's inline list |
| `template:` | values merged into every step (a string is an expression) |

```yaml
kind: sequence
$schema:
    spec: file(required;eager) -> the spec to complete   # a caller input
$state:
    color: string(required)                              # every step needs it
template:
    desc: "{{ color }} for {{ spec }}"                   # step fields shadow document values
sequence:
    - { name: blue, color: blue }
```

- `claudine sequence colors.yaml spec=work/spec.md` supplies the input
  (before or after the file). Without it, a terminal asks once for every
  missing input of the root and each referenced sequence document; anything
  else fails with one report and starts no step. A required `$state` field
  never asks. A value the root's `initialize` writes (`- set: { spec: … }`)
  counts as supplied for the root and every document it references; a dry
  run fires no `initialize`, so preview such a file with the setter.
- `$schema` used to type the steps in a YAML sequence. That is now
  `$state`; no warning flags an old file, so rename the key.
- Each sequence owns its declarations; nothing is inherited. A parent's
  `$state` judges a nested container step's own fields, never its children.
  An inline nested `sequence:` task may declare its own `$state` and
  `template:`, plus a `$schema` that checks the child inputs at its turn
  (after earlier tasks' `set` writes, after its `when:`, before its
  `initialize`). An `isolated` property in that schema keeps the value
  from passing to the tasks the container calls. The check reads the current file,
  so an earlier task's edit to the declaration applies. A failed check is
  that task's failure and asks for no input.
- `$state`/`template:` belong beside an inline list. Beside a file reference
  or a dynamic source, or on a prompt/shell task, they are an error. No
  setter, `with:`, or `set` may write them.
- A root template reads the document's prepared values, including schema
  defaults and derived or converted values. An inline child's template reads
  its folded inputs, including inherited prepared values and explicit `with:`.
- Template defaults fill in the order written: a later default reads an
  earlier one (`file: "{{{ slug }}}.md"` after `slug`), a default reading its
  own key or a later one reads it unset, and a step's explicit `null` is
  kept. A key the caller's schema marks `isolated` reaches a child template
  only through explicit `with:`. A template may not run `$( … )` or
  call a function with an effect.
- Claudine refuses a bad step (null, wrong type, missing name, a reserved or
  removed key) with its own error before any template runs. After that the
  list renderer's codes apply: `list/empty`, `list/invalid-type`, `list/missing` (blank name),
  `expression/arguments/invalid-value`, `expression/invalid-type`, `expression/malformed`, `expression/unknown`, `list/not-allowed`,
  `list/malformed`, `schema/cycle`, `schema/malformed`, `schema/missing-file`, `schema/unknown` (a `$state` that does not resolve), and
  `list/invalid-type`, `list/invalid-value` (a finished step `$state` refuses).
- Templates are filled once, when the task graph is built. Writes from the
  root's `initialize` are seen, later writes and on-disk edits are not.
- For a child sequence call, `template:` reads the folded child inputs from
  its authored values, the caller values the caller's schema does not
  isolate, and explicit `with:`. A root `sequence: child.yaml` roster uses its own
  authored values under invocation setters, and inherits the root's
  `initialize` writes only for keys it leaves unset. To
  parameterize a root roster, write the value in `initialize`
  (`- set: { research_prompt: … }`) or supply a setter for a dry run.
- A referenced sequence document's events and steps read its prepared
  values, including schema defaults and conversions, supplied inputs, and
  runtime writes. Its `$schema` judges them each time it runs: a nested task,
  group leg, or `kind: task` file when the container starts (after its own
  `initialize`; again each loop pass and retry), a root
  `sequence: child.yaml` at each root step. An earlier `set` that breaks the
  contract fails the document, naming the property and the file, before any
  of its rows run.
- A step's `when:`, pre-flight `shell` binding, and run state use its owner's
  effective inputs. Nested, group-leg, task-file, and container-`proxy` calls
  use the child scope and its inherited values. A directly run document's
  `initialize` reads its prepared inputs and each `start` prepares them
  again with the writes so far. Pre-flight binds `shell: "echo {{{ who }}}"`
  under `who: string(default(ada))` as `echo ada`.
- An empty `sequence: []` still validates its `$schema` and `$state`.
- A dry run judges inputs, `$schema`, and `$state`; an inline container's
  `$schema` is judged only at its turn in a real run. A value the run
  writes before a task composes (a key any lifecycle `set` may write, a
  `with:` value derived from one, a later step's `seq.outputs`,
  `seq.run_id`, `loop.*`, `group.*` inside a group) is reported `not checked` wherever a prompt reads
  it: a `::block` on it previews as conditional, and its schema check is not
  run. `seq.index` and the other position fields stay checked. Static
  `::file` targets in the root and explicit prompts must exist at preflight.
- The one exception is a file the root's `initialize` writes with
  `ensure_file`, `append_line`, `append_jsonl`, or a frontmatter verb such
  as `set_frontmatter` (a literal target, or a
  `{{{ … }}}` one resolved from the root's values): it exists before anything
  reads it, so a dry run reports each read of it that does not exist yet
  (`::file`/`::code`, `prologue`/`epilogue`, a `prompt:`, `task:`,
  `group:`, catalog, or `sequence:` file, `$schema`, `load_data`,
  `file_exists`, `find_files`) `not checked`, known only at launch, and
  what depends on it too. A change to a file that exists (an append or a
  frontmatter rewrite) leaves what reads its content unchecked the same way; its existence stays proven. A
  prompt's own `initialize` or an earlier task creates its file too late
  for an inclusion the sequence resolves before it starts: both runs refuse
  the missing file. A later task's own checks (its `with:` values, inputs,
  and preview) do read an earlier task's `side_effect:` writes, so what
  reads that file there is `not checked`.

### Reading rows from a `kind: list` file

`sequence: ./roster.yaml` reads a YAML file declaring `kind: list` through
Darkmatter's list renderer: each rendered row (string shorthand, `template:`
defaults, `$state`, and `$schema` applied) becomes a step. The list's
templates read the referencing document's prepared values, except the keys
its schema isolates. The list is data: it brings no lifecycle events and no
`sequence:` of its own (a stray one is `list/invalid-type`, `list/missing`, `list/unknown`).

- Moving states from an inline list into a `kind: list` file gives the
  same steps with the same prepared inputs. An explicit relative path
  (`./`, `../`) written in a moved row resolves from the list file's
  folder; an inherited value keeps its supplier's. To avoid pinning a row's
  path to the list file, write an implicit relative path or a `^`/`&` one.
- A whole `kind: sequence` file (or an unkinded file with a root
  `sequence:`) is not a list: `sequence: ./steps.yaml` reads it as a
  sequence document with its own values, `$schema`, and executable rows.
  Its events and `loop:` run only when a task calls it
  (`- { name: steps, sequence: ./steps.yaml }`); named by the invoked
  document's own top-level `sequence:`, it supplies only rows, which run
  under the invoked document's events and `loop:`.
- An offset or operator (`./roster.yaml -> list`, `::map(…)`) reads the file
  as plain data. This also applies to a selection from a `sequence:` wrapper.
- A YAML root can select executable rows, including nested sequences and
  groups. In `sequence: ./data/steps.yaml -> items`, a row's
  `sequence: ./child.yaml` resolves next to `data/steps.yaml`, the file
  that holds the row, never next to the referring root. Claudine rereads
  the row's declarations from the data file at execution. An expression
  that supplies executable rows keeps its evaluated rows for the invocation.
- `load_data('./roster.yaml')` returns a `kind: list` file's rendered rows.
  Under Claudine, `load_data` of a `kind: sequence` file always returns
  rendered rows (Claudine's compiled registration). In `md` and DMLS it
  returns rendered rows only once Claudine's format 4 registration is installed (format 3:
  the mapping as written). Rows keep `prompt`, `with`, … as values and get
  no run state; a `$state` requiring `sequence_id`, `run_id`, `previous`,
  `next`, or `outputs` fails the read (`list/invalid-type`, `list/invalid-value`,
  `err.detail.reason == 'execution_only'`).
- Upgrade order: install the new `md` and `dmls` first, then run
  `claudine registrations publish` (Claudine's `just install` runs it). A
  format 4 registration under an older `md`/DMLS is refused whole
  (`unsupported host registration format version 4`), so they lose
  Claudine's schemas until upgraded. `claudine setup` and `doctor --fix`
  keep the installed format; a fresh home gets format 3.
- A failure keeps its classification, such as `list/invalid-type`,
  `list/invalid-value`, or `list/not-allowed`. The list is rendered before any task
  starts, so the root's `blocked` handler (never `failure`) matches
  `(err.code == 'list/invalid-type' || err.code == 'list/invalid-value')`. A dry run reports every bad row at
  its row.
- `claudine sequence ./roster.yaml` reports
  `sequence/not-allowed`. A YAML task targeting the whole list
  reports the same code. See `darkmatter/docs/topics/list-documents.md`
  and `darkmatter/docs/topics/loading-data.md` for rendering rules.

## Results

- **`seq.outputs`** holds the completed results. A prompt or shell task
  adds a string, a nested sequence adds an array, and a group adds a
  dictionary keyed by leg name. Skipped tasks add nothing.
  `last(seq.outputs)` is the previous result.
- **The current row** is described by `seq.name`, `seq.index`, `seq.count`,
  `seq.is_first`, `seq.is_last`, `seq.previous`, `seq.next`, and
  `seq.run_id`.
- **Nested sequences** keep their own `seq`. Results publish when the
  container finishes.

## Groups

- **Isolation.** Every leg starts from a snapshot of the state taken when
  the group starts. Their in-memory writes are merged in declaration order.
  File and shell effects are shared and never undone.
- **`fail_fast`** (default `true`). One unhandled leg failure stops new legs
  from starting and cancels running legs that declare `cancelled:` (even
  `cancelled: []`). The group then publishes nothing. With
  `fail_fast: false`, failed legs' results are kept and the run continues.
- **Inside the group's own events,** `group.legs`, `group.succeeded`,
  `group.failed`, and `group.cancelled` are available.
- `execution:` is removed: groups are always concurrent. Use a nested
  `sequence:` when steps must run one after another.

## Failure, recovery, and exit codes

- A sequence or group's own `required` inputs are due before its first
  task. A prompt task's document, or a body step, needs only its
  `required; eager` inputs at launch; a plain `required` one can come from
  `with:`, an earlier task's write, or the prompt's `start`, and is checked
  at that task's completion (see
  [composition.md](composition.md#when-a-deferred-value-arrives)). When a
  prompt is certain to miss one and nothing earlier (a task, a `when:`, an
  enclosing event or recovery) could change that, the run is refused before
  any task through the **root's** `blocked` with
  `err.code == 'output/required-property'`. A Markdown prompt that a
  literal, unguarded `prep` or `proxy` calls from the root's `start`, a
  nested sequence's `initialize`/`start`, or a prompt's own
  `initialize`/`start` counts the same way, with the call's `with:` keys
  and the caller's values counted as supplied; so does a target such a
  target calls the same way (a cycle stops the chain), and `--dry-run`
  reports each as an `output/required-property` row at the target's
  declaration (only a possible warning when an earlier guarded `stop` or
  other control may leave before the call). Otherwise the task's own check
  refuses it at its turn: its document's `blocked`, then the container's
  `failure` with the same code. A parallel leg's write never counts for a
  sibling leg.
- A sequence stops at the first unhandled task failure. The container's
  `failure` handler can `retry` or `proxy` it. `resume` isn't valid on a
  container.
- A prompt task whose document ran and exited unsuccessfully reaches the
  container as `agent/exited` (`detail.task`, `detail.target`,
  `detail.exit_code`). When the document classified why, after its own
  recovery, that event is `err.cause` (one level: `code`, `disposition`,
  `detail`); a plain exit has no cause, and a recovered or cancelled task
  is not a failure. Errors before or during launch, resume refusals, and
  an authored `error` keep their own `err.code`, with the task on
  `err.trail`. Retry only temporary causes:

  ```yaml
  failure:
    - when: "err.code == 'agent/exited' && err.cause && err.cause.disposition == 'transient'"
      then:
        - retry: { max_attempts: 3, delay: "2m", backoff: exponential }
  ```

  A container `retry` reruns from the first task: earlier tasks that
  succeeded run again, and their file writes and external effects stay.
  To continue only the failing task's session, put `resume` with a
  `delay` in that prompt document instead.
  The container sleeps through its `delay`: Ctrl-C during it takes effect
  when the wait ends (exit 130, no rerun), while a prompt document's own
  wait ends at once.
- Sequences, groups, and documents all loop the same way, with `loop:` (see
  [lifecycle.md](lifecycle.md#loop-repeat-a-document)).
- Exit codes:
  - `0`: success;
  - `1`: unhandled failure;
  - the `break` code, for a looping root sequence that ends with `break`;
  - `130`: Ctrl-C, on every OS. `cancelled` and then `finalize` run once,
    and cleanup goes from children to parents.

## Choosing providers per task

A sequence has no single provider. For each prompt task, the provider comes
from the highest of these that sets one:
1. an `agent=` setter (or `--claude` on a Markdown sequence);
2. the task's `with.agent`;
3. the target document's `agent`;
4. the caller's live `agent`, including a runtime write;
5. `default-values.agent`: the task's, then the sequences' nearest
   first, then the target's own;
6. a review screen, on a terminal only.

`--claude` and `--model sonnet` define root values on Markdown sequences
and set root fallbacks on data sequences. Setters define root values in both
formats. Choose one form for each key.

Use `with: {agent: null}` to clear a defined agent and use a fallback (a
setter still wins). A target that must run on its own provider writes
`agent:`; the caller's `agent` only fills the gap.
Omit `default-values` or use `default-values: {}` when there are no fallbacks.
Keep `seq`, `group`, `loop`, and generated or declaration keys out of `with`.
When the graph knows an agent is missing or invalid, it refuses the run
before the first task in headless or `--silent` mode. If selection
relies on an earlier conditional agent write or a path that resolves
only at launch, the dry run can report `parameters/invalid-value`
or `parameters/invalid-type`.

## Previewing

```bash
claudine sequence workflow.yaml --dry-run          # report on stderr, each composed prompt on stdout
claudine sequence workflow.yaml --dry-run --json   # one JSON report on stdout
```

A dry run runs nothing: no provider, `shell:`/`side_effect:` task, `$(…)`
expansion, lifecycle event, loop pass, or question. It reads the whole tree
and reports every problem under its task (`agent/missing`,
`sequence/missing`, a missing `prompt:` file, a missing input, a
file with no `sequence` key (`sequence/missing`, which a real run
refuses too), provider switches before `--` the chosen provider cannot take
(`agent/unsupported`), a command the built-in blacklist
refuses (`shell/not-approved/non-interactive`, `shell/not-approved/rejected`), …),
then exits `2` for errors, `1` for warnings alone, or `0` for a clean or informational report. On a terminal a
choice the run would ask about is a warning; without one it is an error.
When the task list is unavailable, the dry run reports the walk as unchecked
and still checks known root inclusions and independent settings such as `mode`.
A missing prompt blocks the provider and input checks for its task, including
when the prompt is declared in a referenced `kind: task` file.
Use a finding's source and trail to identify the field to edit. For
`./steps.yaml -> rows::map(candidate, prompt)`, a missing prompt points to
the `candidate` field that supplied the reference, under the task that used it.
When an inline prompt composes to nothing, edit the `prompt:` property or
the task's `with.prompt` value, according to the report.
A nested body step checks its prompt at the step's turn. A prior lifecycle
write that may add a section leaves that section unchecked. Static
inclusions checked before tasks start still need their files at preflight.
Nested body steps normally use the source's Markdown body and sections.
If an admitted `prompt:` task also registers that document for inline
composition, the shared document's body steps use inline composition too.
An optional `$schema` value that fails its schema is graded as the run
treats it: the sequence's own values and a root body step drop it with a
warning (`parameters/invalid-type`, `parameters/invalid-value`, `parameters/malformed-path`, `parameters/missing`, `parameters/missing-file`, `parameters/removed`, `parameters/unknown`, `system/file/not-readable`), while a `prompt:` task's document
refuses it (the schema's error).
Each prompt task and body step gets its completion check too: a
`compose` prompt certain to miss a required, non-`eager` property is an
`output/required-property` error, any other finding a warning, and a
property an earlier task or enclosing event writes is
``ℹ not checked: completion of `…` `` (exit unchanged). A nested body step
is checked with its document's events masked.
A previewed prompt reads `env.YOLO` as the bypass its launch would request:
`true` under `--yolo` or `CLAUDINE_YOLO`, else the document's effective
`yolo`, read without running anything, or `not checked` when that value
cannot be known before launch.
The JSON `models` array reports each predicted task name, provider,
model and selection source. A refused command line (`--json` without
`--dry-run`, `--dry-run-shell`) exits `2` with a usage message and no
report. In `--json`, match findings by `code`, never by message text.

A real run checks the same things at preflight. If one stops it before the
first task, it prints the same report under `Sequence preflight found …; no
task ran`, ends with `The run stopped at: …` (unless an entry already says
it), and exits `1`; lifecycle `err.*` describes that returned error, not the
report's first entry. If preflight passes, new warnings (a step's own
`agent:`/`model:`, a near-miss key) print once before task one.

In the human report each finding is an entry, the same one `md` prints: a
`■ Error: <Title> (<code>)` (or `Warning`, `Info`) header, then the message,
which says what is wrong and how to fix it, its evidence, and the location,
beside a `┃` bar. A check that
could not run is a one-line `ℹ not checked` row after the entries.

Follow the message's fix at the named task. A `task:` reference can supply prompt
inputs inside the referenced file beside its `prompt:`. Set a body step's
provider or model on the document whose body runs. Spelling advice suggests
a same-object rename only when the task accepts the corrected key and the
source operator can still use the row. For a referenced list, edit the key
at the reported source location. If `::map(incoming, sequence)` supplied a
child step, its key is under `incoming` in the data file.
Task, group, and group catalog references use the same key rules in YAML and
Markdown frontmatter. A sequence report includes the catalog entry it selects.

Real sequence preflight failures keep the dry run's task headings, coded
entries, grouped `not checked` lines, and a stopping footer when no entry
already states the failure that stopped the run. The handler still receives
the original typed `err.*`, including its cause. A document problem during a
task uses the same entry renderer; provider failures retain their own output.
For example, a missing required input is a
`■ Error: Missing Parameter: topic (parameters/missing)` entry under its task, while
`--dry-run --json` keeps that record in the `diagnostics` array.

## Removed spellings

| Removed | Use instead |
|---|---|
| `kind: sequence` + `list:` | `sequence:` to run the steps, or `kind: list` for a data list (refused at `list:` with `list/invalid-type`, `list/missing`, `list/unknown`, reason `wrong_rows_key`) |
| `execution:` on a task or group (`serial` or `parallel`) | omit it; a nested `sequence:` for ordered work |
| sequence `fail_fast:`, `--fail-fast` | `fail_fast` on a group object, or lifecycle handlers |
| task `fail_fast:` | `fail_fast` on a `group:` object |
| task `setup:` | a preceding `side_effect:` or `shell:` task |
| task `teardown:` | a group's `finalize:` (a group of one for a single task) |
| `state`, `outputs`, `step`, `total_steps` | `seq.*` |
| `interactive: true` in a sequence document | remove it (no flag overrides it), then `-i`/`--no-interactive` per run or `interactive` per task |
| `--dry-run-shell` | run the sequence; a dry run runs no command |

These are declared `removed(…)` in Claudine's schemas, so the editor, `md
schema validate`, a dry run, and a run all refuse them, `null` included, with
the replacement above. A near miss for a key the task accepts, such as
`wth:` on a prompt step, is a warning. The step still runs.

A runnable nesting example is in
`claudine/docs/examples/sequence-containers.yaml`.
