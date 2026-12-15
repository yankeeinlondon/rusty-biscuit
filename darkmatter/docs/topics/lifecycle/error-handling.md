---
kind: canonical-documentation
---

# Lifecycle Error Handling

This page explains what happens when a [lifecycle](./index.md) run goes
wrong: which event runs next, what the `err` global holds there, how an error
inside a cleanup stack is treated, what Ctrl-C does, and which exit status
`md compose` returns. The first half covers `md compose`; the second half
covers rules that only matter under a host that runs its own work and can
recover from failure, such as Claudine.

The short version for `md compose`:

| What failed | Events that run after it | Document written | Exit |
|---|---|---|---|
| The lifecycle itself is malformed, or the root cannot be read | none | no | 1 |
| An error in `initialize` | `failed`, `finalize` | no | 1 |
| Preflight: a refused shell command | `failed`, `finalize` | no | 1 |
| Preflight: unresolved references (a missing include, a broken link) | `failed`, `finalize` | no | 1 |
| Schema validation refuses the frontmatter | `failed`, `finalize` (after `initialize` has run) | no | 1 |
| An error in `composed` | `finalize` | no | 1 |
| Writing the document (for example a closed stdout pipe) | `finalize` | partly, never repeated | 1 |
| An error in `failed` or `finalize` | see [Errors inside cleanup](#errors-inside-cleanup) | — | 1 |
| Ctrl-C | `cancelled`, `finalize` | no further output | 130 |

## How failures route under `md`

```mermaid
flowchart TD
    I[initialize] -->|error| F[failed]
    I -->|skip| S[end: no document, exit 0]
    I --> P[preflight + composition]
    P -->|shell refused,<br/>missing include, ...| F
    P --> C[composed]
    C -->|error| Z
    C --> W[write the document]
    W -->|write failed| Z
    W --> Z[finalize]
    F --> Z
    Z --> E[exit: 0 on success, 1 on failure]
```

### Before the run starts

`md` opens the root document and parses every stack before any action runs.
An unreadable root, malformed frontmatter, or a malformed stack (`then`
without `when`, `info: { bogus: x }`, `shell` in `initialize`, `skip` in
`composed`, or an action written as a call that does not parse or does not
fit its verb, such as `info('a') + 1`) is reported and nothing runs: no event
fires and no cleanup stack executes, because a stack that failed to parse
cannot be trusted to clean up.

### `initialize` and preflight: `failed`, then `finalize`

An error raised in `initialize` (an explicit `error`, or an expression that
fails to evaluate) ends `initialize`, skips composition, and runs `failed`
then `finalize`. So does any failure while preparing the document: a shell
command the audit refuses, a reference that does not resolve, a lifecycle
command whose template value is missing at preflight, or frontmatter that its
[schema](../../inline/schema-validation.md) refuses.

Schema validation is part of composition, so it runs **after** `initialize`.
A document whose frontmatter fails its schema still runs `initialize` first,
and whatever `initialize` did (a file an `edit` created, for example) stays
done. Put a side effect that must not happen for an invalid document in
`composed`, which never fires after a refusal:

```yaml
$schema:
    count: number(required)
count: many                  # refused: not a number
initialize:
    - info: "runs"           # prints, before validation
composed:
    - info: "never runs"
failed:
    - warn: "{{ err.message }}"  # prints the parameters/invalid-type explanation for count
```

```yaml
initialize:
    - when: "!file_exists('CHANGELOG.md')"
      then:
          - error: "CHANGELOG.md is missing"
failed:
    - warn: "not composed: {{ err.message }}"
finalize:
    - info: "done"
```

Shells are still locked in that `failed` and `finalize`: preflight never
succeeded, so a `shell` action there is refused, and the refusal becomes the
run's error.

Unresolved references exit with status 1, as they do without a lifecycle.
Status 2 means only that the command line itself was wrong, and nothing ran.

When reference validation stops a run, `err` is the reference finding that
stopped it. For example, a missing `::file ./notes.md` gives `failed` the
`transclude/missing-file` entry with `err.detail.reference` set to
`./notes.md`. A combined report can list other findings in document order.
If a function call stopped the original check, `err` describes that call
even when a supplemental reference finding appears first in the report.

```yaml
failed:
        - when: "err.code == 'transclude/missing-file'"
          warn: "Supply {{ err.detail.reference }} before composing."
```

### `composed` and the document write: `finalize` without `failed`

`failed` means "composition or preflight failed". Once `composed` fires, both
have succeeded, so `md` never runs `failed` after it. An error in the
`composed` stack, or a failure writing the document, runs `finalize` and
exits 1.

```yaml
composed:
    - error: "refusing to publish"   # no document is written
failed:
    - info: "never runs here"
finalize:
    - warn: "{{ err.message }}"          # prints: refusing to publish
```

An error in `composed` happens before the write, so no document is written.
A failed write may leave part of the document on stdout; it is neither rolled
back nor repeated.

### Errors inside cleanup

`failed` and `finalize` are cleanup. An error raised inside one **replaces**
the run's selected error, and cleanup never starts over:

- an error in `failed` ends `failed`; `finalize` runs next and reads the new
  error; `failed` does not run again;
- an error in `finalize` ends `finalize`; nothing else runs; the run exits 1
  with that error.

```yaml
failed:
    - error: "cleanup broke"
finalize:
    - info: "{{ err.message }}"     # prints: cleanup broke
```

### When an `edit` fails

An [`edit`](./index.md#editing-a-file-edit) action opens a file in the
user's editor, so it can fail for reasons no other action has: there may be
no suitable editor, no terminal to lend it, or the editor may exit with an
error. A failed `edit` is an error in its event like any other, routed by the
rules above: in `initialize` it runs `failed` and `finalize`.

These are **execution failures**. `no_error: true` suppresses them, and the
stack continues with the next action:

| Failure | Example |
|---|---|
| No editor matches | every set variable (`$EDITOR`, `$VISUAL`) names a program that is missing or cannot wait for the file to close; with `gui` set, no editor of that kind is configured or installed |
| The host cannot run the chosen editor | a terminal editor under a data output (`--output json`), with stdin or stdout redirected, with the document read from stdin, in a parallel group member, or while another editor holds the terminal; a GUI editor with no display session |
| The file reference or filesystem refuses the target | a malformed reference, a URL, a path outside the [mutation root](./index.md#where-file-actions-write), a directory at the path, a parent directory that cannot be created |
| The name is taken under `create_new: true` | a file, directory, or symlink already holds the name |
| The editor cannot be started | the resolved program fails to launch |
| The terminal cannot be lent to a terminal editor, or given back | Linux and macOS: `prepare the terminal` failed before the editor started, or `restore the terminal` failed after an edit that otherwise succeeded |
| The editor exits with a nonzero status | the user quits Vim with `:cq` |
| The target is gone after the editor exits | the file was deleted, replaced by a directory, or moved outside the mutation root |

Three kinds of problem are **never suppressed**, even with `no_error`:

- **A malformed action** (`edit: []`, `edit: null`, `gui: 1`, an unknown
  field) is a parse error reported before anything runs.
- **A path that is not a non-blank name at run time**, such as
  `edit: "{{ files }}"` where `files` is a list or `null`, is an evaluation
  error. A number or boolean result is not: it names the file spelled by its
  text.
- **Cancellation.** An `edit` that was open when the run was cancelled, or
  that is reached after cancellation, ends the stack; see
  [Cancellation](#cancellation).

```yaml
initialize:
    - edit: { file: notes.md, no_error: true }   # optional: a refusal or :cq does not stop the stack
    - edit: { file: plan.md }                    # required: any failure stops here
    - info: "both files are ready"
```

A refusal made before the file would be created (no matching editor, an
ineligible host, a refused reference) leaves no new file or directory. A
failure after that point keeps whatever exists: the created file, and any
bytes the editor saved.

The entry's title names the action's property, and the message names the
target and the reason:

```text
Error: Lifecycle Action Failed: initialize[0].else[0].edit (lifecycle/failed)
The `edit` action could not edit `/work/specs/new-widget/spec.md`: the name is already taken, and `create_new` requires a new file. Choose another name, or remove `create_new` to open the existing file.
```

The event is `lifecycle/failed` with `err.detail.reason` `edit_failed`, and
`err.detail.target` carries the complete target path. When the editor or a
refused write failed, that classified failure is the immediate `err.cause`.
When `edit` refused before anything ran, `err.detail.edit_failure` says why,
and `err.detail.editor` names the editor when the refusal concerns one:

| `edit_failure` | Meaning |
| --- | --- |
| `occupied` | `create_new` is set and the name is already taken |
| `not_regular_file` | the target is a directory or another non-file entry |
| `url_refused`, `no_local_target` | the reference is a URL, or has no local path |
| `structured_output` | a terminal editor cannot run under a data output such as `--output json` |
| `parallel_group_member` | a terminal editor cannot run inside a parallel group member |
| `stdin_reserved`, `stdin_not_terminal`, `stdout_not_terminal`, `stderr_not_terminal`, `not_foreground` | a terminal editor needs this stream to be an interactive terminal |
| `no_display_session` | a GUI editor has no display to open on |
| `surface_busy` | another editor already holds the terminal |

```yaml
failure:
    - when: "err.code == 'lifecycle/failed' && err.detail.edit_failure == 'occupied'"
      info: "{{ err.detail.target }} already exists; leaving it alone"
```

The terminal log entry and the JSON diagnostic prepare their message from the
same occurrence that `failed` and `finalize` read. Pass `md compose
--timestamps doc.md` to show that occurrence's local time in the terminal
header. The JSON diagnostic and `err.at` keep its UTC time.

### Errors in actions written as calls

An action written as a call, such as `- set_frontmatter(spec, 'status',
'ready')`, can fail at three different moments. When it fails decides who
sees the error:

| When | Codes | Who sees it |
|---|---|---|
| The stacks are parsed and checked, before any action runs | `expression/malformed`, `lifecycle/invalid-value/call-shape`, `lifecycle/invalid-value/set-destination`, `lifecycle/unknown`, and the `expression/arguments/*` codes when the argument is proven wrong | The report alone. The document is refused; none of its handlers run |
| Commands are approved, after `initialize` | `lifecycle/not-allowed/shell-call` | `failed` and `finalize`, like any refused command |
| The action runs | The same codes the mapping spelling of that action would raise, such as `system/file/not-allowed` | The usual route for an error in that event |

**Before any action runs.** A malformed call is a defect of the document, so
it is reported by whatever reads the document first: `md compose`, `md schema
validate`, or the editor (DMLS). Each names the code, the property (such as
`composed[0]`), and quotes the call with the line marked. For example,
`- set(key, true)` reports `lifecycle/invalid-value/set-destination` at that
item, and `- info('a') + 1` reports `lifecycle/invalid-value/call-shape`.
A handler in the same document never runs for these, so match them only in
a handler that can receive another document's failure, such as a Claudine
`prep` caller (see
[Claudine's Composition Lifecycle](claudine/docs/topics/flow-control/lifecycle.md#errors-in-a-call)):

```yaml
failure:   # Claudine's name for the failure outcome
    - when: "err.code == 'lifecycle/invalid-value/call-shape'"
      warn: "{{ err.detail.property }} is not one action call."
    - when: "err.code == 'lifecycle/invalid-value/set-destination'"
      warn: "{{ err.detail.property }} must name its property as a quoted string."
```

**While commands are approved.** A `shell` call whose command reads a value
that does not exist yet is refused while `md` approves commands, which
happens after `initialize`. That is a preflight failure, so `failed` and
`finalize` run and read it. `err.detail.name` is the value the command read:

```yaml
composed:
    - when: "message"
      then:
          - shell('git commit -m ' + message)   # message is missing when commands are approved
failed:
    - when: "err.code == 'lifecycle/not-allowed/shell-call'"
      warn: "{{ err.detail.property }} reads {{ err.detail.name }}; write it as a shell: mapping."
```

The fix is the mapping `shell: "git commit -m {{ message }}"`, which is
approved by its shape and reads `message` when it runs (see
[`shell` calls](./index.md#shell-calls)).

**When the action runs.** Once a call passes those checks, it runs as the
equivalent mapping does, and its failures are classified the same way. Only
the property differs: the call's error names its item (`composed[0]`), where
the mapping's names the verb under it (`composed[0].append_line`). A value
that turns out wrong only at run time, such as an argument computed from a
property that is not an object where one is needed, is an evaluation error in
that event. A refused write is the usual file error:

```yaml
log: /tmp/report.log
composed:
    - append_line(log, 'composed ' + title)   # /tmp is outside the working tree
finalize:
    - when: "err.code == 'system/file/not-allowed' && err.detail.reason == 'outside_mutation_root'"
      warn: "{{ err.detail.path }} is outside {{ err.detail.root }}; nothing was appended."
```

The error is raised in `composed`, so under `md` only `finalize` runs after
it (see [`composed` and the document write](#composed-and-the-document-write-finalize-without-failed)).

A file value written into structured data is stored as a reference that
selects the same file when read from the destination. With `spec` bound to
`/work/repo/sub/mod.md` and `index` naming `docs/index.md`, the call below
stores `spec: sub/mod.md`, or `spec: &/sub/mod.md` when `docs/sub/mod.md`
exists and a plain `sub/mod.md` would select that file instead (the full rule
is in [Resolved `file` values in actions](../side-effects.md#resolved-file-values-in-actions)).
When no such reference exists, for example because a folder on the file's
path is literally named like an environment variable
(`{{UNDECLARED_FILE_ROOT}}`), the action fails with
`system/file/unrepresentable-reference` before anything is written. Its
`detail` names the file the action would have written (`destination`), a JSON
Pointer to the value inside the written data (`property`, such as `/spec`),
and the file reference as the author wrote it (`reference`):

```yaml
composed:
    - set_frontmatter(index, 'spec', spec)
finalize:
    - when: "err.code == 'system/file/unrepresentable-reference'"
      warn: "{{ err.detail.reference }} cannot be stored at {{ err.detail.property }} in {{ err.detail.destination }}."
```

## Cancellation

Ctrl-C stops the run wherever it is. No further normal actions run and no
further document output is written. The authored `cancelled` stack runs, then
`finalize`; without a `cancelled` stack, `finalize` runs alone. The exit
status is 130.

```mermaid
flowchart LR
    A[any step:<br/>initialize, preflight,<br/>composed, write] -->|Ctrl-C| Cn{cancelled<br/>authored?}
    Cn -->|yes| K[cancelled] --> Z[finalize]
    Cn -->|no| Z
    Z --> X[exit 130]
    Z -.->|second Ctrl-C| Q[exit at once]
```

- Cleanup errors are still reported, but the exit stays 130.
- Shells unlock only when `composed` is entered. Interrupted before that,
  `cancelled` and `finalize` cannot run a shell either.
- Composition cannot be stopped midway: an interrupt during composition takes
  effect when composition returns, and its result is discarded.
- An interrupt during `finalize` lets that `finalize` finish; it does not run
  twice.
- A second Ctrl-C exits immediately, cutting cleanup short.
- Output already written before the interrupt stays written.
- An open [`edit`](./index.md#cancellation) is stopped: a terminal editor's
  whole process tree is terminated, a GUI editor's waiting client only. Bytes
  it saved and a file it created are kept, and the next action never runs,
  even with `no_error`. While a terminal editor holds the terminal, Ctrl-C
  typed at the keyboard goes to the editor rather than to `md`. See
  [Process trees](../../../../sniff/docs/topics/process-trees.md) for what
  "the whole process tree" covers on each OS.
- If Windows cannot keep a finished GUI editor running, the edit still
  succeeds and a warning says the editor was closed; under `--deny all` that
  warning blocks like any other.

`cancelled` can only clean up. Its one flow verb is `stop`; `skip` and
`error` there are parse errors.

```yaml
cancelled:
    - warn: "interrupted: {{ err.message }}"
finalize:
    - info: "closed"
```

## The `err` global

`err` is the failure the run is handling. It is read as a global, never from
frontmatter.

| Event | `err` |
|---|---|
| `initialize` | unavailable (reason `lifecycle.no-error-before-composition`) |
| `composed` | unavailable (reason `lifecycle.composition-succeeded`) |
| `failed` | the failure |
| `cancelled` | the cancellation cause |
| `finalize` | the selected failure, or `null` when nothing failed |

Reading `err` where it is unavailable is an evaluation error that names the
scope and the reason; it never falls back to a frontmatter property called
`err`. That error is handled like any other error in that event, so in
`initialize` it routes to `failed`. To read a document property named `err`,
write `fm.err`.

```yaml
finalize:
    - when: "err"
      then:
          - warn: "failed: {{ err.message }}"
      else:
          - success: "composed"
```

### Fields

`err` is the finished classified event that the report and human entry also
consume. Its fields have the same meaning under `md` and a host such as Claudine.
Darkmatter names the event `failed`; Claudine uses `failure`.

| Field | Type | Meaning |
| --- | --- | --- |
| `code` | one of the host's active codes | exact slash-separated classification, such as `shell/failed` |
| `type`, `subtype`, `kind` | the code's segments | `kind` is omitted for two-segment codes |
| `title`, `message` | text | prepared title and Markdown explanation, written by the code's template; `message` is prose only and never contains a source excerpt |
| `severity` | `error`, `warn`, `info`, `debug` | how serious it is, independent of whether policy stops the run |
| `app` | `md`, `claudine`, `dmls` | the tool reporting the event |
| `origin` | `author`, `caller`, `provider`, `environment`, `internal` | who can act on it |
| `disposition` | `transient`, `throttled`, `correctable`, `needs_input`, `unrecoverable` | how it can resolve; present whenever `origin` is |
| `at`, `retry_at` | date and time | UTC observation time and optional advised retry bound |
| `location` | `file`, optional `line`, `column`, `section` | where it happened; lines and columns start at 1 |
| `trail`, `related` | lists | always present, even when empty |
| `detail` | depends on `code` | typed facts; `detail.reason`, where present, is a token to compare, never a sentence |
| `cause` | another error, or absent | the immediate underlying error, with the same fields but no cause of its own |

Comparing a field with a value it can never have, such as
`err.severity == 'fatal'`, matches nothing; DMLS marks it as you type.

Unknown optional fields are omitted in data and read as `null` in expressions.
There are no old category, message or boolean convenience aliases. A cause
has its own code and detail; prove it independently of the outer event.

```yaml
failed:
    - when: "err.code == 'interpolate/undefined-untyped'"
      warn: "Check {{ err.detail.name }}: {{ err.message }}"
    - when: "err.type == 'schema'"
      warn: "Review the schema declaration at {{ err.location.file }}"
    - when: "err.code == 'lifecycle/failed' && err.cause.code == 'shell/failed'"
      warn: "Command failed: {{ err.cause.message }}"
```

#### Guard `detail` before you read it

Each code has its own `detail` fields, so Darkmatter knows their types only
after a condition says which code it is. That condition is a **guard**:

```yaml
failed:
    - when: "err.code == 'lifecycle/failed' && err.cause.code == 'shell/failed' && err.cause.detail.exit_code != null"
      then:
          - warn: "The command exited with {{ err.cause.detail.exit_code }}."
```

When a lifecycle `shell` action fails, the run's error is `lifecycle/failed`
and the command's own error is its cause. So this handler guards twice: the
first comparison identifies the error, the second its cause. The last one
skips a command that never reported an exit status, because `exit_code` is
optional.

```mermaid
flowchart LR
    R["read err.detail.x"] --> Q{"guarded by"}
    Q -->|"err.code == 'a/b'"| E["that code's fields,<br/>typed and checked"]
    Q -->|"err.type or err.subtype"| F["only fields every<br/>matching code shares"]
    Q -->|nothing| O["any field,<br/>not checked"]
```

- **Guard each error you read.** `err.code == …` says nothing about
  `err.cause.detail`, and `err.cause.code == …` nothing about `err.detail`.
- **A family guard proves less.** Under `err.type == 'agent'`, a field that
  only some agent errors have, such as `provider_message`, is flagged by
  DMLS. Guard on the exact code to read it.
- **Only `==` proves a code**, for what follows it in an `&&` chain, in a
  ternary's true branch, and in the item's `then:`. `!=`, `||`, and `else:`
  prove nothing. In the `then:`, every condition of the chain holds, so their
  order makes no difference there.
- **A misused field stops the run before it starts.** Under the guard above,
  `{{ keys(err.cause.detail.exit_code) }}` asks for the keys of a whole
  number. `md` and Claudine refuse the document before its first action, and
  DMLS shows the same error. Claudine checks the handlers of every sequence
  and group in the run too, including those in referenced files.
- **Commands cannot read `err`.** A `shell:` command or a `set` value's
  `$( … )` that contains `{{ err.message }}` is refused before the run, and
  DMLS flags it. Commands are approved before any error exists. Use `err` in
  a message action instead.

Two kinds of error are looser or different:

- **A Claudine group leg that was stopped** because another leg failed
  has `err.code == 'composition.cancelled'`. It has no `type`, `title`, or
  `at`, its severity is `warning`, and the error that began it is
  `err.detail.cause`:

  ```yaml
  cancelled:
      - when: "err.code == 'composition.cancelled'"
        then:
            - warn: "{{ err.detail.group }} stopped by {{ err.detail.leg }}: {{ err.detail.cause.message }}"
  ```

- **Another program that embeds Darkmatter** may publish its error codes with
  only the names of their fields, or not at all. Its field names complete, but
  their types are unknown, so reads of them are not checked.

[Error codes in a handler](./host-artifact.md#error-codes-in-a-handler) has the
editor's full rules.

#### Match refused actions

A refused lifecycle action is `lifecycle/not-allowed`, with a `detail.reason`
token such as `before_preflight` for a `shell` reached before shells unlock.
Exact equality does not match its children (`lifecycle/not-allowed/shell`,
`lifecycle/not-allowed/shell-call`, and Claudine's `lifecycle/not-allowed/resume` and
`lifecycle/not-allowed/resume-setting`); test the type and subtype to handle
the family:

```yaml
finalize:
    - when: "err.type == 'lifecycle' && err.subtype == 'not-allowed'"
      warn: "Refused here: {{ err.detail.reason }}"
    - when: "err.code == 'lifecycle/not-allowed' && err.detail.reason == 'before_preflight'"
      warn: "A shell ran before composed; move it to composed or later."
```

Each child has an exact code. A host that runs `failure` handlers for them,
such as Claudine, matches one refusal without matching the other:

```yaml
failure:
    # A resume the refreshed document no longer allows.
    - when: "err.code == 'lifecycle/not-allowed/resume'"
      warn: "Changed since launch: {{ as_csv(map(err.detail.changed, c => c.property)) }}"
    # A shell action in initialize, written there or installed by a proxy overlay.
    - when: "err.code == 'lifecycle/not-allowed/shell'"
      warn: "Move {{ err.detail.property }} from initialize to start."
```

The three ways to match, from narrowest to widest:

| Condition | Matches |
| --- | --- |
| `err.code == 'lifecycle/not-allowed' && err.detail.reason == 'before_preflight'` | one typed reason of one code |
| `err.code == 'lifecycle/not-allowed/shell'` | one code; never its parent or sibling |
| `err.type == 'lifecycle' && err.subtype == 'not-allowed'` | the parent and every child |

A refused resume ends the document's run, so a `retry` beside the `warn`
would not run; in Claudine the sequence or group that runs the document
recovers it with its own `retry`.

Under `md` the resume children are never raised, and a `shell` in `initialize`
is refused while the document is parsed, before any handler can run (see
[Before the run starts](#before-the-run-starts)).

See [user events — Refused lifecycle actions](darkmatter/docs/errors/user-events.md#refused-lifecycle-actions)
for every token and each child's facts.

The other lifecycle codes carry a `detail.reason` token too. An `error`
action's own text is `err.detail.authored_message`, never the reason:

```yaml
finalize:
    - when: "err.code == 'lifecycle/failed' && err.detail.reason == 'authored_error'"
      warn: "Stopped on purpose: {{ err.detail.authored_message }}"
```

See [user events — Lifecycle grammar and action failures](darkmatter/docs/errors/user-events.md#lifecycle-grammar-and-action-failures)
for every token.

`err.message` is the full prepared explanation: the same prose as the JSON
record's `message`. The source excerpt a person sees in the terminal entry
is not part of it, so printing `err.message` never repeats lines of the
document. For a short speech or
notification, supply fixed text or use `err.title`. A delivery channel decides
how much text it displays. See [user events](darkmatter/docs/errors/user-events.md)
for detail schemas, the codes a message template's own checks raise, and
retry timing.

## Host-level rules

The rules below only come into play under a host that does its own work
between `composed` and `finalize` and supports recovery directives (`retry`,
`resume`, `proxy`). They are Darkmatter's engine rules, and every host that
uses the engine gets them. Claudine is the example throughout, so events are
shown with both names where Claudine renames them: `composed` (`start`) and
`failed` (`blocked`). Under `md` none of this is reachable: `md` has no
recovery directives and no work that can fail after `composed` except the
document write.

### Which event a failure selects

The host reports where a failure happened, and the engine picks the event:
before the host's operation started, the failure is a preparation failure and
selects `failed` (`blocked`); afterwards, it selects the host's failure
outcome (`failure`).

| Failure | Event |
|---|---|
| Composition, preflight, or a host check inside the run (a refused shell, launch-schema validation, agent resolution, a missing include) | `failed` (`blocked`) |
| An internal setup failure before the operation started (materialization, parsing a hand-off target) | `failed` (`blocked`) |
| A refused hand-off or a refused recovery before the operation started, even after `composed` (`start`) fired | `failed` (`blocked`) |
| Building the launch, after `composed` (`start`) | `failure` |
| A `resume` refused because the session no longer matches | `failure` |
| The operation fails, or its completion check fails | `failure` |
| A refused hand-off or recovery after the operation started | `failure` |

A host check made before the run starts fires no event when it fails. The
check site chooses this boundary (`CheckStage::BeforeRun` or `InRun`); the
check's name does not decide it. For example, Claudine's initial provider
selection can fail before `initialize`, whereas provider selection reached
inside an active sequence is an in-run preflight failure. Only the latter
routes through `blocked` and `finalize`.

Because of the third row, `failed` (`blocked`) can follow `composed`
(`start`) under such a host. It never does under `md`.

An error raised in a stack, rather than reported by the host, routes this way
under a host with a failure outcome:

| Error raised in | Next events |
|---|---|
| `initialize` | `failure`, `finalize` (under `md`: `failed`, `finalize`) |
| `composed` (`start`) | `failure`, `finalize` (under `md`: `finalize`) |
| `failed` (`blocked`), explicit `error` or evaluation error | `failure`, `finalize` |
| the success outcome, explicit `error` | `failure`, `finalize` |
| the success outcome, evaluation error | `finalize` only; exit 1 |
| `failure` | `finalize` |
| `finalize` | nothing; exit 1 |
| an iteration gate (`loop`) | nothing; exit 1 |

### Terminal downgrade

A run has one terminal slot. An explicit `error` in the success outcome or in
`failed` (`blocked`) moves that slot to the failure outcome, and the
`failure` stack runs. Communications the first stack already sent are not
undone. A host declares which downgrades it allows when it registers its
outcome pair.

### Recovery modes

The engine, not the host, decides from how an event was entered whether a
recovery directive in it counts:

| Mode | When | Recovery directives |
|---|---|---|
| Normal recovery | A terminal event (`failed`, `failure`, `success`) or `finalize` reached normally | Requested from the host, which admits or refuses them against its budgets |
| Catch-only cleanup | `failed`/`failure`/`finalize` reached because an expression failed, a directive was refused, or an explicit `error` was raised | Refused and reported as an error |
| Cancellation cleanup | `cancelled` and `finalize` after cancellation | Refused and reported; the run stays cancelled |

In catch-only cleanup, a later error replaces the earlier one.

`failed` (`blocked`) reached from preflight has nothing to retry or resume
and no document to hand off from, so `retry`, `resume`, and `proxy` there are
refused (a `retry` or `resume` that asks for zero attempts is ignored).

```mermaid
flowchart TD
    T[terminal event or finalize] --> M{how was it entered?}
    M -->|normally| N[normal recovery]
    M -->|after an evaluation error,<br/>a refusal, or an explicit error| K[catch-only cleanup]
    M -->|after cancellation| CC[cancellation cleanup]
    N -->|retry / resume admitted| RE[re-enter at composed / start<br/>no finalize for this attempt]
    N -->|proxy admitted| PX[hand off: the target runs<br/>its own lifecycle]
    N -->|refused| RF[refusal error]
    K -->|directive| RF
    CC -->|directive| RF
    RF --> FO{finalize owed?<br/>a terminal event ran,<br/>finalize has not}
    FO -->|yes| Z[finalize, reading the earlier error]
    FO -->|no| X
    Z --> X[end: the refusal is reported, exit 1]
```

The diagram shows a document. Claudine's sequence and group containers route
some refusals through `failure` first (see the link at the end of this page).

### `finalize` is not an unconditional `finally`

`finalize` closes a lifecycle once per loop iteration. It runs after
success, failure, `break`, and cancellation (after `cancelled`). The
exceptions are exactly `skip`, `proxy`, `retry`, and `resume`:

- `skip` (only in `initialize`) ends the run with no `finalize`.
- An admitted `retry` or `resume` from a terminal event re-enters at once,
  without running the current attempt's `finalize`. The lifecycle continues,
  and `finalize` runs when it ends.
- An admitted `proxy` from a terminal event hands off before the source's
  `finalize`, which never runs; the target runs its own lifecycle.
- A recovery chosen inside `finalize` happens after that `finalize` ran. The
  next attempt runs its own events through its own `finalize`; the old
  attempt never gets a second one.
- An error inside `finalize` never runs `finalize` again.

A refused recovery in a document runs only a `finalize` the run already
owes, and that `finalize` reads the error selected before the refusal; the
refusal is reported afterwards. A recovery
refused before any terminal event ran, such as a `resume` in `start` before
anything launched, ends the run with exit 1 and no `finalize`. A hand-off
target whose own lifecycle fails to parse also ends the run with no further
events.

### Re-entry

- `retry` and `resume` re-read and re-audit the document without a second
  `initialize`.
- In a document, a `retry` or `resume` with a `delay` waits before that
  re-read, never before its own eligibility check: a spent budget, a `resume` with no
  session, or a provider that cannot resume takes its outcome at once. After the
  wait the document is re-read, so an edit made during the wait is used, and
  the next attempt starts at `composed` (`start`). A cancellation during the
  wait starts no attempt and no `composed`; `cancelled` runs once, and
  `finalize` runs unless it already ran. `backoff: exponential` doubles the
  wait for each further `retry` of the document, or each further `resume` of
  one session.
- A `delay` that is not a positive duration (`"2 mins"`, `"0s"`) is
  `lifecycle/invalid-value/duration`: a literal is refused while the document
  is prepared, a computed value when its handler evaluates, and neither starts
  an attempt or spends budget. See
  [user events — Lifecycle grammar and action failures](darkmatter/docs/errors/user-events.md#lifecycle-grammar-and-action-failures).
- A new loop iteration re-enters at `composed` (`start`) using the plan
  already audited.
- An adopted `proxy` starts a fresh lifecycle for the target: a new
  `initialize`, with shells locked again until its `composed` (`start`).

Claudine's sequence and group containers add their own routing for refused
recoveries; see
[Claudine's Composition Lifecycle](claudine/docs/topics/flow-control/lifecycle.md).
The wait rules above are a document's. A Claudine sequence or group
`retry` has its own wait, which a cancellation does not end early; both are
described in Claudine's
[Flow Control Reference](claudine/docs/topics/flow-control/flow-control-reference.md#waiting-before-the-next-attempt).
