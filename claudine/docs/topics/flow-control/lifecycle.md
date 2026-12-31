---
kind: canonical-documentation
---

# Composition Lifecycle

A Claudine composition document can react to the key moments of its own run:
print a status line before the agent starts, speak when it finishes, run a
check, retry on failure, or hand the work to another prompt. You declare these
reactions in the document's frontmatter, one **lifecycle event** at a time.
Each event holds an ordered list of **actions**, and the list runs top to
bottom when the event fires.

```yaml
---
prompt: "Write the release notes to @output/RELEASE.md"
start:
  - info: "starting the release notes"
success:
  - effect: "confirmation"
  - say: "release notes written"
failure:
  - when: "err.disposition == 'transient'"
    then:
      - warn: "transient failure; trying once more"
      - retry: 1
    else:
      - notify: "release notes failed: {{ err.message }}"
---
```

This page covers every event, how to write its actions, and what each action
can read. [Flow Control](flow-control.md) explains the directives (`retry`,
`proxy`, …) in depth.

A Markdown sequence can handle a computed row refusal with the registered
error code and its typed property detail. In this example `initialize` supplies
a row whose `shell` key is refused during preflight. The `blocked` handler
reports `shell` and no row action starts.

```markdown
---
sequence: '{{ rows }}'
initialize:
    - set: { rows: [{ name: review, shell: null }] }
blocked:
    - when: "err.code == 'sequence/not-allowed'"
      then:
          - warn: "Move {{ err.detail.property }} to a YAML task."
---
Review {{ seq.name }}.
```

Save the Markdown as `review.md` to catch the same refusal in a YAML caller.
The child computes its rows when called. The caller handles the child's
preflight refusal in its `failure` event.

```yaml
kind: sequence
sequence:
    - name: review
      sequence: ./review.md
failure:
    - when: "err.code == 'sequence/not-allowed'"
      then:
          - warn: "The review row cannot declare {{ err.detail.property }}."
```

See [Markdown sequence checks](sequences.md#run-one-markdown-action-for-each-state)
for when Claudine can refuse an authored key before entering the lifecycle.

## Claudine Is a Lifecycle Host

The lifecycle grammar (events, action lists, `when`/`then`/`else`, bundles)
and the engine that fires events and routes failures belong to
[Darkmatter](darkmatter/docs/topics/lifecycle/index.md). Darkmatter
defines five document events: `initialize`, `composed`, `failed`, `cancelled`,
and `finalize`. A program that runs documents is a **host**: it registers its
own events and may rename two of Darkmatter's. Claudine:

- registers `success` and `failure`, the paired terminal outcomes of the agent
  run, which fire after composition;
- registers `loop`, the iteration gate that runs after `finalize`;
- renames `composed` to `start` and `failed` to `blocked`.

`initialize`, `cancelled`, and `finalize` are guarantees Darkmatter makes to
every host, so no host can rename them. Each event has exactly one name in a
host, with no aliases: in a Claudine document, a `composed:` or `failed:` key
is a parse error that names `start` or `blocked` instead (see
[Validation](#validation)). The reverse also holds: run with `md compose`, a
document's `start:`, `success:`, or `loop:` key is ordinary frontmatter data.

```yaml
# review.md, run with `claudine compose`
start:                    # Darkmatter's `composed`
  - say: "starting the review"
blocked:                  # Darkmatter's `failed`
  - warn: "review could not start: {{ err.message }}"
```

What you write in a Claudine document is unchanged by this split. Claudine's
failure routing has a few rules the plain Darkmatter model does not; they are
listed in [How Failures Route](#how-failures-route).

## Lifecycle Properties

Seven frontmatter properties are lifecycle events. An eighth, `loop`, is the
loop's configuration, and can carry lifecycle actions of its own (see
[Loop Gate Concerns](#loop-gate-concerns)).

| Property | Darkmatter event | Document | Sequence or group container |
|----------|------------------|----------|-----------------------------|
| `initialize` | `initialize` | After shell-free frontmatter bootstrap, before body discovery, shell preflight, and schema validation | When reached, before preparation; the root sequence initializes before static preflight. Shell-free. |
| `start` | `composed`, renamed | Pre-flight checks passed; immediately before provider invocation | Preparation passed; immediately before children start. |
| `success` | Claudine's own | The provider completed and the completion verdict passed | Children settled with a successful container outcome. |
| `blocked` | `failed`, renamed | Preparation failed before the provider spawned (see [the failure-stage table](#which-event-a-failure-selects)) | Container preparation failed before children started. |
| `failure` | Claudine's own | Provider or completion verdict failed | An unhandled child failure reached this container. |
| `cancelled` | `cancelled` | Cleanup after sibling-failure cancellation or Ctrl-C | Descendants settled after cancellation, before owner cleanup. |
| `finalize` | `finalize` | Once after the terminal event, unless skipped or transferred by recovery | Once after the final attempt; successful results publish afterward. |
| `loop` | Claudine's own | Loop configuration and lifecycle gate after `finalize` | A group's or sequence's loop gate runs after each pass's `finalize`, as a document's does. |

`cancelled` accepts communications (`say`/`speak`, `effect`, `message`,
`notify`, `stdout`, `stderr`, `info`, `warn`, `success`), expression side
effects, `set`, `shell`, and `stop`, including conditional branches. It rejects
`skip`, `error`, `retry`, `resume`, `proxy`, `prep`, `break`, and `defer`,
even in unreachable
branches: cancellation cleanup cannot recover or redirect the run. Its `err`
binding describes the structured cancellation cause. Declaring `cancelled: []`
or `cancelled: {}` opts a running leg into sibling-failure cancellation even
without cleanup actions; omitting the event does not. Ctrl-C interrupts every
running primitive. Cleanup waits for descendants, then runs `cancelled` and
`finalize` before restoring the enclosing scope. Shells remain disabled when
the primitive has not reached `start`.

Cancellation bypasses `failure` recovery. In any looping primitive, it also
skips the loop gate and mutations and prevents another pass, even with a true
continuation condition. A recovery directive in the following
`finalize` raises a typed cancellation-recovery error and starts no new work.
Cleanup errors are secondary diagnostics: cancellation remains terminal and
Ctrl-C still exits `130`. A timeout during ordinary execution remains a failure;
a timeout in cleanup is a cleanup error. See
[Sequences — Cancellation](sequences.md#cancellation) for examples and exit values.

Sequence task `setup:` and `teardown:` are removed grammar. Use a preceding
sequence task for setup and a group `finalize:` handler for shared cleanup.
Container lifecycle handlers execute on inline `sequence:` containers and
referenced sequence documents. See [Sequences](sequences.md).

Live staged preparation runs initialization before reading body dependencies.
An `ensure_file` action can create a file that the stabilized body then includes;
existing contents are preserved. Every adopted proxy target follows the same
ordering, and an abandoned source body is never discovered. **Initialization
is shell-free:** shell actions are rejected even in a branch that can never
run, and bootstrap frontmatter `$(...)` expansion is forbidden. `-y`,
permissions, cached approvals, and interactive approval cannot grant an
exception. Move shell work to `start` or a later event. After initialization,
the fresh body and remaining lifecycle commands receive a full, condition-blind
audit before launch.

Early `blocked`, `failure`, and `finalize` handlers also cannot execute shell
commands, including handlers reached through another catch's evaluation error.
Non-shell catches retain their ordinary routing; `no_error` cannot suppress a
shell prohibition. The runtime keeps lifecycle shells disabled until `start`,
which follows successful preflight, and resets that boundary on proxy adoption.

A bootstrap-gate failure precedes target lifecycle ownership. Once installed,
the target's lifecycle handles failures; a missing include after initialization
routes through `blocked`/`finalize` exactly once and prevents launch. Retry and
resume reread and audit without initializing again; later loop iterations
compose the document the loop kept at startup and audit their own commands
against its approvals (see
[Looping — What each pass reads](looping.md#what-each-pass-reads)). Dry runs fire no lifecycle events or
dynamic proxy handoffs. Sequence static preflight still requires all includes
to exist before the sequence starts, even when a task's initialization or an
earlier task would create them. See
[Composition — Documents That Declare `initialize`](../composition.md#documents-that-declare-initialize).

### The completion verdict decides which terminal event fires

A **completion verdict** sits between the last producing actor and the terminal
event, for `compose` and `inline-compose` alike:

```
initialize → launch validation → start → provider → inline closure → verdict → success | failure → finalize
```

The verdict asks two questions — did the body change meaningfully (inline only),
and does the document satisfy the schema that was resolved at launch (its
`$schema` plus Claudine's [trigger schemas](../schemas.md))? A
failed verdict fires `failure` with a typed `err`
(`output/empty`, `output/unchanged` or `output/invalid-value`, the latter
carrying `err.detail.properties[]`), so `success` cannot have fired first. It
then enters ordinary `failure` recovery: `retry`, `resume`, and `proxy` recover
it exactly as they recover a provider failure, and the process exits non-zero
only when none of them does. It runs once per composition — once per sequence
step and once per loop iteration.

**The verdict routes the flow; it does not police the hooks.** What a `success`,
`failure`, or `finalize` event may do is unchanged: it may still write to the
active document, including its frontmatter. If it does so after the inline
closure's stamp, keeping that stamp coherent is the author's responsibility, as
it always was. See
[Composition — Completion Verdict](../composition.md#completion-verdict).

## How Failures Route

Darkmatter's [lifecycle error handling](../../../../darkmatter/docs/topics/lifecycle/error-handling.md)
describes the general model: which event a failure fires, what an event may do
about it, and when `finalize` runs. Claudine follows that model with the
additions below. They describe a document; containers have their own rules in
[Sequence and group containers](#sequence-and-group-containers).

```mermaid
flowchart TD
    I["initialize"] --> P{"preflight passes?"}
    P -- "no" --> B["blocked"]
    P -- "yes" --> S["start"]
    S -- "proxy refused before launch" --> B
    S --> L["launch, provider, completion verdict"]
    L -- "passes" --> OK["success"]
    L -- "fails" --> F["failure"]
    OK -- "explicit error" --> F
    B -- "explicit error" --> F
    OK --> Z["finalize"]
    B --> Z
    F --> Z
    F -- "accepted retry or resume:<br/>no finalize, no second initialize" --> P
```

### Which event a failure selects

Claudine reports where a failure happened and whether the provider launched;
the engine picks the event. These routes apply after the document's lifecycle
has started. Initial provider resolution and other checks performed before
that point can fail with no lifecycle event, including no `initialize` or
`finalize`. A check reached inside an active run is different: a preparation
failure fires `blocked` while no provider has launched. Every other failure
fires `failure`.

| What failed | Event |
|---|---|
| Composition, preflight, or an in-run Claudine check: a denied shell audit, the launch schema verdict, agent resolution, an include missing after `initialize` | `blocked` |
| Internal setup before the provider launched, such as materializing the document or parsing a proxy target's lifecycle | `blocked` |
| A refused proxy handoff (a cycle, a target that does not resolve, no owning coordinator) before the provider launched, **even when `start` already fired** | `blocked` |
| Launch construction, the part of an attempt before the provider is spawned, after `start`, including a spawn that fails | `failure` |
| A `resume` refused after the attempt re-entered at `start`: the session is incompatible, or the provider cannot carry one of its launch settings | `failure` |
| The provider fails, or the completion verdict fails | `failure` |
| A refused handoff after the provider launched | `failure` |

The third row means `blocked` can follow `start`. Under `md compose`, the
`failed` event never follows `composed`.

```yaml
start:
  - proxy: "./missing.md"   # the target does not resolve
blocked:
  - warn: "{{ err.code }}"  # parameters/malformed-path
```

This runs `initialize`, `start`, `blocked`, then `finalize`, and exits `1`
without launching a provider. Because `start` unlocked shells, that `blocked`
and `finalize` may run `shell` actions; a `blocked` reached from preflight
cannot.

### `blocked` cannot recover

A document's `blocked` has no attempt to re-enter and, before launch, no
session to continue. `retry` and `proxy` there are refused with
`LifecycleSetupPhaseRecoveryUnsupported`, and `resume` with
`ResumeWithoutSession`. The refusal does not fire `failure`: `finalize` runs
with the original error as `err`, and the refusal then becomes the error the
run reports. A `retry` or `resume` that asks for zero attempts is ignored.

### Normal recovery and catch-only cleanup

The engine runs `failure` and `finalize` in one of two modes,
chosen by how the event was reached, never by what the event contains:

- **Normal recovery.** `success`, `failure`, or `finalize` reached in the
  ordinary way may end in `retry`, `resume`, or `proxy`, and Claudine carries
  the recovery out (`blocked` refuses it, as above).
- **Catch-only cleanup.** When an earlier event could not finish (a guard or a
  `{{ … }}` span failed to evaluate, an action failed in `initialize`,
  `start`, or `blocked`, an explicit `error` fired in one of those, or a
  recovery was refused), the following `failure` and `finalize` run as cleanup.
  Their actions run, but a recovery directive they end in is not dispatched.

If a cleanup event itself fails to evaluate, its error replaces the earlier
one: the next cleanup event reads it as `err`, and the run reports it.

### An explicit `error` downgrades `success` and `blocked`

`success` and `failure` are a pair, and `error` in `success` or `blocked` moves
the run's terminal outcome to `failure`, so the `failure` stack runs next.
Communications the first stack already emitted are not undone.

- From `success`, `failure` runs with normal recovery, so it (or `finalize`)
  can still `retry`, `resume`, or `proxy`. The
  [verify-then-retry example](#verify-an-artifact-on-success-then-retry-once-from-finalize)
  relies on this.
- From `blocked`, `failure` and `finalize` run as catch-only cleanup.

### A failed action is always reported

An action can fail after its values evaluated: a write refused because its
target is outside the mutation root, a message that could not be sent, an
editor that could not run. Where it fails decides what happens to the run,
but Claudine always tells you which action failed and why; you do not need a
`failure` stack that prints `err.message`.

| Where the action failed | The run | What is reported |
|---|---|---|
| `initialize`, `start` | fails; `failure` and `finalize` run as cleanup | the run's error |
| `blocked` | already failing for the error that selected `blocked`, which the run reports; `failure` and `finalize` run as cleanup | a warning naming the event |
| `success`, `failure`, `cancelled`, `finalize`, the `loop:` gate | outcome unchanged | a warning naming the event |

```yaml
finalize:
  - ensure_file: /etc/notes.md   # outside the project
```

This run still exits `0`, and prints:

```text
■ Warning: File Operation Is Not Allowed: /etc/notes.md (system/file/not-allowed)
┃
┃ `/etc/notes.md` is outside the folder this run may change (`/work/project`),
┃ so nothing was written. Name a file inside that folder.
```

The report names the whole target and root, however long the paths
are, and `err.message` carries the same complete text (see [`err.message`](#errmsg)).

`no_error: true` on the action silences both the failure and its report.
Containers fail on a failed action in any event; see
[Sequence and group containers](#sequence-and-group-containers).

### `finalize` is not an unconditional `finally`

`finalize` closes a document's lifecycle once per loop iteration. It runs
after success, failure, `blocked`, `break`, and cancellation (after
`cancelled`). Exactly four directives prevent it:

- `skip` (in `initialize`) ends the run with no `finalize`.
- `proxy` hands off before the source's `finalize`, which never runs; the
  target runs its own lifecycle.
- An accepted `retry` re-enters at once without the current attempt's
  `finalize`; `finalize` runs once when the lifecycle ends.
- An accepted `resume` does the same.

Two more rules keep `finalize` from repeating:

- A recovery chosen inside `finalize` happens after that `finalize` ran. The
  old attempt never gets a second `finalize`; the new attempt has its own.
- An error inside `finalize` fails the run without running `finalize` again.

## Writing an Event

An event's value is either a **list** of items or a single **dictionary** of
verbs. For events other than `cancelled`, omitting the event, writing `null`,
`[]`, or `{}` all mean "do nothing"; so does a dictionary holding only
`no_error: null`, because a `null` flag is no flag. For `cancelled`,
omission does not opt into sibling cancellation, an empty list or dictionary
opts in without actions, and null is invalid.

**A list** runs its items in the order written. Each item is one verb, a
dictionary of several verbs (a *bundle*), a guarded `when` item, or one
action written as a [call](#actions-written-as-calls):

```yaml
success:
  - message: "build complete"
  - shell: "git status --short"
  - info('checked ' + fm.title)   # a call: its argument is an expression
  - stop
```

**One call** can also be the whole event when the event does one thing:
`finalize: info('review closed')`.

**A dictionary** is a compact spelling for a short, unguarded event. It runs
in the fixed [canonical order](#dictionary-bundles-and-canonical-order), not
the order you typed:

```yaml
start:
  message: "starting"
  say: "here we go"
  shell: "git fetch"
```

This runs `message`, then `say`, then `shell`. A root dictionary never carries
`when`, `then`, or `else`; a guarded action needs the list form.

The same grammar is accepted everywhere Claudine reads lifecycle actions: the
seven events and a `loop:` block's lifecycle concerns. Inline sequence
containers also execute lifecycle handlers.

### Guarded items: `when`, `then`, `else`

A `when` item runs its actions only when its condition is true. Put the
actions under `then`, and the actions for a false condition under `else`:

```yaml
start:
  - when: "ctx.branch == 'main'"
    then:
      - warn: "running on main"
    else:
      - info: "running on {{ ctx.branch }}"
  - info: "all checks done"   # runs in both cases
```

For a guard with no `else`, the actions may sit beside `when` instead of under
`then`. That item is a bundle, so it runs in canonical order:

```yaml
success:
  - when: "ctx.notify_team"
    message: "done: {{ fm.title }}"
    shell: "post-summary.sh"
```

The rules:

- `then` and `else` belong to the `when` item; there is no stand-alone
  `- else:` item, and `then` or `else` without `when` is an error.
- `else` requires `then`. A `when` item has either `then` (optionally with
  `else`) or sibling verbs, never both.
- A `then` or `else` body accepts a list or a dictionary of verbs, as an
  event does, but not a single call: write `then: ["info('ready')"]`, never
  `then: info('ready')`. An explicitly written body must contain at least one
  action; `then: []`, `then: {}`, and `then: null` are errors.
- An action written beside `when` is a mapping (`info: ready`); a call is
  never a key, so put a call under `then`.
- An item holding only `when` (or only `when` and `no_error`) is an error.

All of these shape errors are `LifecycleStackInvalidShape`, naming the authored
path, for example `failure[0].else`.

### Nesting

A `then` or `else` body can hold further `when` items. There is no `elif`;
an else-if chain is a `when` inside `else`:

```yaml
failure:
  - when: "err.code == 'agent/rate-limited'"
    then:
      - retry: 3
    else:
      - when: "(err.type == 'agent' && (err.subtype == 'rate-limited' || err.subtype == 'plan-capped' || err.subtype == 'out-of-credit'))"
        then:
          - proxy:
              target: "@prompts/feature-codex.md"   # authors agent: codex
              with: { model: null }                 # keep this document's model off Codex
        else:
          - warn: "unrecoverable: {{ err.message }}"
```

A `when` in the event's own list is level one, and each `when` inside a body
adds one level; sibling items share a level. Conditionals nest at most **five**
levels. A sixth is `LifecycleStackInvalidShape`, naming the sixth `when`, for
example `failure[0].then[0].then[0].then[0].then[0].then[0].when`. The editor
schema does not check the depth; the parser does, before anything runs.

### How an event runs

```mermaid
flowchart TD
    A["event fires"] --> B["next item in the list"]
    B --> C{"what is the item?"}
    C -- "an action" --> D["run it"]
    C -- "a when item" --> E{"evaluate the guard once"}
    E -- "true" --> F["run the then body, by these same rules"]
    E -- "false" --> G["run the else body, if there is one"]
    E -- "the expression fails" --> X["the event fails; else is never chosen"]
    D --> H{"was it a flow-control directive other than prep?"}
    F --> H
    G --> H
    H -- "yes" --> Z["the whole event ends: nothing after it runs, in this list or any enclosing one"]
    H -- "no" --> I{"another item?"}
    I -- "yes" --> B
    I -- "no" --> J["event complete"]
```

- Items run strictly in order. A `set` is visible to every action and guard
  after it.
- A guard is evaluated **exactly once**, against the live state at that point,
  using Darkmatter's truthiness rules. A guard over an absent property is
  false.
- Only the selected body runs. The other body's operands are never evaluated
  and produce no effects.
- A guard that fails to evaluate (an unknown function, a late-binding global
  read where it is unavailable) is never treated as false. The event fails and
  follows the usual failure routing.
- The first flow-control directive that fires **ends the whole event**,
  wherever it sits: at the root, inside `then`, or inside a nested `else`.
  `prep` is the exception: after its target returns, the next item runs.
- An action failure in `initialize` or `start` that nothing tolerates fails
  the run with the action's own message, for example
  `lifecycle start failed: <message>` (or `lifecycle initialize failed: <message>`).
- An event is complete when its synchronous work has finished, its messages
  are registered for delivery, and its audio has been published.

### Both branches are validated before anything runs

Claudine parses and validates every branch before the event can fire, whether
or not that branch will be selected:

- the shape of every item and body, and verb placement (`skip` only in
  `initialize`);
- expression syntax of every `when` and every `{{ … }}` span, including each
  span inside mixed text such as `"status {{ fm.title }}"`. Spans are parsed,
  never evaluated: `"status {{ fm. }}"` is refused in a branch that is never
  selected. An unknown function in an ordinary action operand
  (`"{{ no_such_fn(1) }}"`) is not called in an unselected branch and fails if
  that branch runs. Shell approval performs additional passive checks on its
  expressions, including unknown function names;
- the late-binding globals each expression reads (`err`, `group`, …);
- nested spans inside quoted literals
  ([`LifecycleNestedSpanInLiteral`](#lifecyclenestedspaninliteral));
- literal `effect` names against the sound-effect catalog;
- shell approval: `shell` commands in **both** branches are resolved and
  approved at pre-flight, so the approved bytes are the executed bytes. A
  command whose placeholder its guard proves present, but which is missing at
  pre-flight, is approved by its shape instead (see
  [What a guard proves](#what-a-guard-proves-to-the-actions-it-selects)).

`initialize` refuses a `shell` action, and a `set` value written as a
whole-value `$( … )`, even in a branch that can never be selected
(`LifecycleActionPlacement`).

Preparation also checks calls to known functions against the effective schema,
under the enclosing guards. A call that can never bind, such as `min(flag, 5)`
when `flag` is declared `boolean(required)`, rejects the document even inside
`when: "false"`. This check reads declarations; it does not evaluate the
function or select a branch. A value-dependent failure that cannot be proved
from those declarations remains an event-time error. See
[Call Check](../../../../darkmatter/docs/inline/call-check.md).

### What a guard proves to the actions it selects

A guard is evaluated only when its item is reached, but pre-flight still uses
it: a value the guard proves present may be missing when commands are
approved. The `then:` body, and actions written beside `when:`, get what the
guard proves when true. The `else:` body gets what it proves when false.
Nested items combine their guards.

```yaml
success:
  - when: "ctx.dirty_files && commit_message"
    then:
      - shell: git commit -m "{{commit_message}}"
    else:
      - shell: just commit
```

With no `commit_message`, pre-flight passes once the shape
`git commit -m {{ string }}` is approved (a `template` rule in
`permissions.shell-commands` or the
approval prompt). When `success` runs:

- a false guard selects `else:`; `commit_message` is never read and
  `git commit` never starts;
- a true guard reads `commit_message` as the command starts and passes it as
  one argument, whatever spaces or `;` it holds;
- a `commit_message` that is `null` by then (an earlier `set` cleared it)
  fails that action with `MissingValue`, and no part of the command launches.
  `no_error` does not suppress it. Effects of earlier actions stand.

Without the guard, the same missing `commit_message` fails pre-flight before
anything runs. A guard excuses only the values it proves present: `when: msg`
does not excuse a missing `other` in the same command, a read of `msg`
outside the guarded body, or a value under the `else:` side. Which guard forms
prove presence (`x`, `!is_null(x)`, `is_string(x)`, `file_exists(x)`, `x != null`,
`a && x`; not `!x`, `x || y`, `x != ''`, or `x == null`) is listed in Darkmatter's
[What a Guard Proves](../../../../darkmatter/docs/topics/darkmatter-expressions.md#what-a-guard-proves).
Pre-flight reads `file_exists(x)` without touching the filesystem: it proves
only that `x` is a present string, because today's `file_exists` accepts
nothing else, never that the file exists when the command runs.

**What ends a guard's proof.** A `set` of a key ends
what guards proved about that key for every later action in the event,
including after the item that held the `set`. Writing `fm.msg` ends a proof
about `msg` and the reverse, and writing `obj` ends one about `obj.field`. A
`set` inside an inner branch ends the proof after its outer item too, since
the branch may have run. A destination that is not a constant path, and any
Darkmatter side effect (such as `set_frontmatter`), ends every proof about
document properties. A proof never
carries over to another event, a later loop pass, a retry, a resume, or a
proxy target: each one checks its guards again.

The check that the value is present and of the approved type is always made
again when the command runs. A guard is evidence for pre-flight, not a
promise about the live value.

### Dictionary bundles and canonical order

A bundle is a dictionary of verbs: a whole event or body written as a
dictionary, or a list item with several verb keys. A bundle cannot choose its
order. It always expands, when the document is parsed, into this order:

1. `set`
2. communication: `stdout`, `stderr`, `info`, `warn`, `success`, `message`,
   `notify`, `effect`, `say`/`speak`
3. `shell`
4. every other verb (`edit`, side effects, and expression functions), in
   ascending ASCII order of the verb name
5. the one flow-control directive, last

```yaml
failure:
  - say: "deploy failed"
    warn: "deploy failed: {{ err.code }}"
    retry: 1
```

This runs `warn`, then `say`, then `retry`. A bundle:

- holds each verb at most once; `say` and `speak` are the same verb and cannot
  share a dictionary (`LifecycleSayConflict`);
- holds at most one directive (`LifecycleMultipleLifecycleActions`);
- uses short form when it holds several verbs. Long form is allowed only in a
  dictionary holding one verb; use a list when several actions need named
  parameters.

Use a list whenever the order matters to you.

### Flow-control placement

A directive ends the whole event, so an action written after an unconditional
directive could never run. Within any one list (the event's list, a `then`
body, or an `else` body) an item that always fires a directive must be the
**last** item; otherwise parsing fails with `LifecycleActionOrder`, naming the
directive. `prep` is the exception: it returns to the next item, so anything
may follow it.

```yaml
start:
  - prep: "@prompts/_git/stage-all.md"   # returns
  - info: "staged"                       # legal after prep
  - break                                # an ending directive: last
```

A `when` item never counts as unconditional, even when both of its bodies end
in a directive, so an item after it is legal:

```yaml
failure:
  - when: "err.disposition == 'throttled'"
    then:
      - info: "throttled; retrying"
      - retry: 3
    else:
      - warn: "not a throttle: {{ err.message }}"
  - message: "failure handled"   # legal: the when item is conditional
```

### Removed spellings

Earlier versions of Claudine used a different lifecycle grammar. Every old
spelling now fails with `RemovedGrammar`, which names the authored path, the
removed spelling, and what to write instead. It is reported before the
provider launches, in `compose`, `inline-compose`, and `sequence`, and before
any other shape error in the same item.

| Removed | Write instead |
|---------|---------------|
| `stack:` under an event | write the event itself as the list |
| `- action:` item aggregator, or `action:` beside `when` | list the verbs directly; put guarded actions under `then:` or beside `when` |
| `{ action: shell, command: … }` discriminator map | `shell: { command: … }` |
| `say_first` | `say`, placed where you want it in the list |
| `message:` or `sound:` inside a communication long form | `text`, as in `say: { text: … }` |
| `route:` inside a communication long form | remove it; messaging routes come from Claudine's configuration |
| `_loop_count`, `_loop_is_first`, `_loop_is_last`, `_loop_last_output`, `_loop_last_exit_code` | `loop.count`, `loop.is_first`, `loop.is_last`, `loop.last_output`, `loop.last_exit_code` |

`action:` and `actions:` at the root of a `loop:` block are not removed: they
are the loop's iteration mutations (see [Looping](looping.md#actions)).
`resume`'s `message` parameter and the `message` verb are also unaffected.

## Binding Time: Early vs Late

Every lifecycle action interpolates **when its event fires**, not during the
initial compose. This is what lets a lifecycle message report the state at the
moment it runs, including the late-binding roots (`err`, `timing`, `current`)
that do not exist at compose time. So `- message: "❌️  {{err.code}}"` in
`failure` renders the real error's code.

The variables a lifecycle `{{ … }}` span can read fall into two groups:

- **Early-binding** (resolvable before the run): `fm.*` (frontmatter), `ctx.*`, `env.*`, and read-side functions (`parent_dir`, `dirname`, `frontmatter`, `file_exists`, …). `env.*` reads the environment the document captured when it started; every event, loop iteration, `retry`, `resume`, and `finalize` of that document reads the same map, and a `proxy` target captures its own (see [Composition — One Environment per Document](../composition.md#one-environment-per-document)).
- **Late-binding** (only exists at event-time): `err` (in `blocked`/`failure`/`cancelled`/optional-error `finalize`), `timing`, `group` (inside a sequence group), `loop` (inside a loop), `current`.

`seq`, `err`, `timing`, `group`, and `loop` are Claudine's lifecycle globals. Which of
them an event can read is fixed per event, and
both the prepare-time check and event-time evaluation consult that one
declaration:

| Where the expression runs | `err` | `timing` | `seq` | `group` | `loop` |
| --- | --- | --- | --- | --- | --- |
| `initialize`, `start`, `success`, `loop` | unavailable | available | current sequence, or standalone outputs | inside a group only | inside a loop only |
| `blocked`, `failure` | the failure | available | current sequence, or standalone outputs | inside a group only | inside a loop only |
| `cancelled` | the cancellation cause | available | current sequence, or standalone outputs | inside a group only | inside a loop only |
| `finalize` | the failure, or `null` | available | current sequence, or standalone outputs | inside a group only | inside a loop only |
| a sequence's own events (implemented) | follows the event above | available | own outputs/run ID; null child position | enclosing group only | enclosing loop only |
| a group's own events (implemented) | follows the event above | available | enclosing sequence | own variables and event-timed results | enclosing loop only |
| a lifecycle shell command at approval | unavailable | unavailable | unavailable | unavailable | the iteration's values inside a loop |
| a sequence task's commands at sequence-wide approval | unavailable | unavailable | unavailable | unavailable | unavailable |

`seq` is available in every lifecycle event, including `cancelled` and
container events. Standalone documents see only `seq.outputs`; a sequence
child sees its row, neighbors, outputs, and run ID. During shell approval its
runtime value is unavailable, so sequence commands reading it use typed
templates. `seq`, `group`, and `loop` replace whole roots at lexical boundaries
and cannot be assigned by `set` or persisted into a document. Explicit
`fm.seq`, `fm.group`, and `fm.loop` always read frontmatter. See
[Sequences](sequences.md#the-seq-runtime-root) for the field and rename tables.

Reading an unavailable global is an error that names the global and the
reason (`claudine.event-has-no-error`, `claudine.outside-group`,
`claudine.outside-loop`, `claudine.preflight-unavailable`). It never falls back
to a document property of the same name; write `fm.err`, `fm.group`, or
`fm.loop` to read one of those.

Three consequences are worth calling out. In `finalize`, `err` is always
readable: it is an explicit `null` when the run
did not fail, so `when: "err"` is simply false. At sequence-wide approval no
group has been entered yet, so `group` is unavailable there even for a command
that will run inside a group; a group member reads `group` at event time
instead. Sequence shell approval treats `seq`, `group`, and `loop` reads as
late placeholders approved by template shape and filled at the task’s turn. And a lifecycle event that
reads `loop` in a document that is not looping fails with
`claudine.outside-loop` when that event fires, not before launch, because the
document cannot know at preparation time whether it will run inside a loop.

A lifecycle action's interpolation resolves against the union of the early- and late-binding surfaces, at event-time. Frontmatter references (`{{ fm.phase }}`, `{{ artifact.path }}`) read the **current** effective document state at the moment the event fires — not a copy captured at the initial compose — so a `set_frontmatter` side effect that changes the document's own `phase` is visible to a later action or event of the same attempt. A value meant for the next loop iteration belongs in `set` or `loop.action`: a later ordinary iteration composes the document the loop kept at startup, so a disk write to that document is seen by the next run, a `retry` or `resume`, or a new sequence task, not by the next iteration (see [Looping — What each pass reads](looping.md#what-each-pass-reads)).

Spans follow ordinary Darkmatter rules: `{{ … }}` is evaluated, and `{{{ … }}}` is an escape that renders the literal text `{{ … }}` without evaluating it. The backslash escapes `\{{ … }}` and `\{\{ … }}` are not evaluated either, but interpolation keeps them exactly as written, backslash included; the backslash disappears only on a channel that renders inline Markdown, such as `stderr`. Use `{{{ … }}}` when the braces must arrive without a backslash wherever the value goes (a `set:` value, a file, a shell command). The document body and ordinary (non-lifecycle) frontmatter keys still interpolate at compose-time and are unchanged.

## When Lifecycle Properties Interpolate

Lifecycle strings keep their authored `{{{ … }}}` spans through the prepare stage — Darkmatter defers the seven lifecycle keys from compose-time resolution (DM1, `ComposeOptions::with_exclude_keys`) — and Claudine re-interpolates each action string through Darkmatter (DM2, `SubtreeCompose`; the same composition engine, no second interpolator) just-in-time, immediately before it is used:

- **Action values** (`say`, `message`, `notify`, `stderr`, `info`, side-effect args, …) resolve at the instant the action runs, against the live document state plus the in-scope late-binding globals. Resolution is **just-in-time**, not a single snapshot: a `set_frontmatter` run by one action is visible to the next action in the same event.
- **Resolution fails closed on real expression failures.** A malformed expression, an unknown function, or a late-binding global used outside its legal event (for example bare `group` outside a group) fails the event with a typed error *before that action is dispatched*. A bare name that is none of those is a document property: when nothing supplies it, it is `null` and renders empty. A `when:` over an absent property is falsy, so its `else` body (if any) runs; a fallback (`plan || 'none'`) chooses a default value and is never needed to make an expression legal.
- **An evaluation error halts the run on every phase.** This fail-closed raise is an *expression-layer* error (a crashed `when:` guard or interpolation), distinct from a side-effect dispatch failure (below). It is carried as the typed `CompositionError::LifecycleEvaluationError` and surfaced to stderr as a styled error **at the point of error — before the catch events (`failure`/`finalize`) fire — and exactly once**, so the original crash is visible ahead of any catch-event output rather than buried beneath it. The run exits non-zero. On terminal-phase events (`success`/`failure`/`finalize`/`loop`) it does **not** retroactively fire `failure` (the provider already ran) but does fire `finalize` once with the error exposed as the `err` global, so an author can catch it. If a catch event *itself* raises a new evaluation error, that later crash is the surfaced (and exit-determining) one. A raise inside `finalize` itself surfaces and halts without re-entering `finalize`. A `when:` that evaluates cleanly to `false` is *not* a raise — it just selects `else`, or nothing.

### The `shell` exception

`shell` commands (short form `shell: "…"` and long-form `command:`) are the single early-binding exception, and so are the commands inside a `set` value written as a whole-value `$( … )` (see [Reading a Command's Result](#reading-a-commands-result)). They are approved during pre-flight, so they are resolved **then**, against early-binding surfaces only (`fm.*`, `ctx.*`, `env.*`, document properties, read-side functions, and inside a loop the iteration's `loop` values). A command approved as its bytes is byte-identical to the executed command, including sequence task commands, which run the bytes sequence approval fixed. Sequence approval resolves those under the launch environment; a task whose own captured environment would change the text is refused before it runs (see [Sequences — Phase 1](sequences.md#phase-1--static-preflight)). A `shell` action's child process starts from the document's environment, so `$X` in the command reads the value `{{ env.X }}` resolved. A read of `err`, `timing`, or `current` inside a shell command is rejected at prepare time, even in a branch that would never run: these values cannot be approved before their event. `group` outside a group is also refused. Within a sequence group, `group.*` is instead a late value approved only by a typed template and checked at execution; `fm.group` still reads the document's own property. A command approved by its shape instead keeps its placeholders and reads them when it runs; see [Shell actions approved by their shape](#shell-actions-approved-by-their-shape). A `shell(…)` call is resolved at pre-flight too, but it has no shape: it always runs the bytes approved then, and a read it cannot resolve then is refused before launch (see [`set` and `shell` calls](#set-and-shell-calls)).

A lifecycle `set` is written as a mapping, `set: {property: value}`, or as a
call with one quoted property name, `set('ready', true)` (see
[`set` and `shell` calls](#set-and-shell-calls)). The loop's `action:` has a
`set(prop, value)` operation of its own grammar (see
[Looping](looping.md#actions)). Mapping-based lifecycle `set` evaluates every value against one pre-write snapshot. Its
destination keys are declared bindings: an absent destination reads as null,
while an existing value is retained for evaluation. A whole-value expression
preserves null; null embedded in text renders empty. Any other absent property
reads as `null` too. In a loop, initialization and its catch handlers
use the full bootstrap frontmatter, and initialization writes persist in the
runtime state for subsequent iterations.
The mapping keeps its authored key order whether it was written in YAML
frontmatter or in a YAML, JSON, or JSON5 task or group document. Order never
changes what a mapping evaluates to, but the first invalid key or failing value
in that order is the one diagnosed, and a `set` side effect's prior-value
result serializes in it.

## Communication Actions

These verbs report progress. Each takes one text value.

| Verb | Description |
|------|-------------|
| `say` / `speak` | Text to speak via TTS. `speak` is an alias of `say`. |
| `effect` | Sound effect to play (kebab-case name; see [Sound Effects](#sound-effects)). |
| `message` | Message dispatched via the configured messaging route (Discord, Slack, Signal, WhatsApp, or webhooks). |
| `notify` | Local desktop notification title. Zero-config; does not require a messaging route. |
| `stdout` | Plain prose line written to **stdout**. **No status glyph.** Note: stdout is otherwise reserved for pipeable command output, so this interleaves with the composed/provider output on the same stream — use deliberately. |
| `stderr` | Plain prose line written to stderr. **No status glyph** — inline styling and links are honored, but no status decoration. |
| `info` | Status line rendered with an info style. |
| `warn` | Status line rendered with a warning style. |
| `success` | Status line rendered with a success style. |

The `stdout`, `stderr`, `info`, `warn`, and `success` channels keep the lines of their text: each newline, whether written in the YAML (a `|` block) or carried by an interpolated value such as a captured output, starts a new line. For example, `info: 'captured=[{{ last(seq.outputs) }}]'` after a step printed `line one` and `  line two` shows:

```text
ℹ captured=[line one
  line two]
```

Most lifecycle output is written to stderr, messaging routes, or desktop notifications. The `stdout` channel is the lone exception: it writes to stdout, which is otherwise reserved for pipeable command output, so reach for it only when you specifically want lifecycle text on stdout.

### Audio runs in list order

`say`/`speak` and `effect` are **published** to Playa's durable per-user audio
queue in the order they appear, and the action returns as soon as the job is
queued; it never waits for synthesis or playback. Playa plays queued jobs one
at a time, in publication order. So the list order is the playback order:

```yaml
success:
  - effect: "confirmation"     # heard first
  - say: "the build is green"  # heard second
  - message: "build complete"
```

Put `say` before `effect` to speak first. In a [bundle](#dictionary-bundles-and-canonical-order)
the canonical order applies, and it places `effect` before `say`.

Audio already published keeps playing across a flow-control transition: when
`retry`, `resume`, or `proxy` fires, the queued audio plays out and the next
attempt's audio queues behind it. There is no way to cancel it.

### Speech is prepared ahead of time (pre-warm)

Claudine can prepare lifecycle speech before its event fires. When the text
of a `success` message is already known while the agent is starting, a
background worker can synthesize it into the audio cache during the run. This
is called **pre-warm**. If preparation finishes and the event resolves the same
text and playback settings, `say` reuses that audio instead of synthesizing it
again. Audible speech can still wait behind other jobs in the Playa queue.

```yaml
success:
  - effect: "chime"
  - say: "{{ fm.title }} is done"      # known now: pre-warmed
failure:
  - say: "failed: {{ err.message }}"       # needs err: synthesized when failure fires
```

Pre-warm is an optimization only. It never changes what is spoken, the order
audio plays in, the run's outcome, or its exit code, and an event never waits
for it. If the event fires before its phrase is ready, `say` takes its ordinary
uncached path, exactly as it would without pre-warm.

#### Which phrases are pre-warmed

Pre-warm walks the parsed lifecycle actions, never arbitrary frontmatter. It
collects every `say`/`speak` in `start`, `blocked`, `success`, `failure`,
`finalize`, `cancelled`, and the `loop:` block (loose verbs or `gate:`). It
looks inside dictionary bundles, named arguments
(`say: { text: … }`), and both the `then` and `else` bodies of every `when`,
at any depth. It does not evaluate a `when` guard: the guard decides whether a
phrase plays, not what it says. Phrases in `initialize` are skipped, since
`initialize` fires moments after preparation and a warm cache gains nothing
there. Hook-event `speak` actions are not part of this walk.

A collected phrase is pre-warmed only when it is **ready early**, which is
stricter than the general [early-binding](#binding-time-early-vs-late) rule:

| The phrase | Pre-warmed? | Example |
| --- | --- | --- |
| literal text | yes | `say: "all done"` |
| reads only frontmatter (`fm.x`, `fm['x']`, or a bare document property) | yes | `say: "{{ title }} is done"` |
| reads `ctx` or `env` | yes, from the values the document captured | `say: "done on {{ ctx.branch }}"` |
| combines those with operators, indexing, `\|\|` fallbacks, or `? :` | yes | `say: "{{ fm.name \|\| 'the job' }} finished"` |
| reads `err`, `timing`, `current`, `seq`, `loop`, or `group` (or any global added later) | no | `say: "took {{ timing.total_ms }} ms"` |
| contains **any** function call, even in a branch that would not run | no | `say: "done at {{ date(ctx.today, 'long') }}"` |
| contains a shell expansion (`$( … )` or a backtick) | no | ``say: "on $(hostname)"`` |
| resolves to empty or whitespace-only text | no | `say: "{{ fm.missing }}"` |

`fm.err` reads a document property, so it can be pre-warmed even though `err`
cannot. Function calls are excluded wholesale because some read-only functions
probe a shell, the filesystem, or the network, and pre-warm never runs
anything on speculation. A phrase that is skipped still plays normally: it is
synthesized when its event fires. A phrase whose speculative resolution fails
is skipped silently and reports nothing; the event resolves it again and
reports its own errors as usual.

The resolved text is produced by the same interpolation `say` uses at event
time. Text an expression returns is data: braces or `$( … )` inside a
frontmatter value are spoken as written, never evaluated a second time.

#### When it runs

One worker belongs to the whole command: a `compose`, `inline-compose`,
`sequence`, or provider-wrapper invocation. It starts on the first phrase
submitted, works through phrases one at a time, and is cancelled when the
command finishes or is interrupted. Shutdown discards queued work and cancels
the active preparation instead of draining the queue. It allows up to 250 ms
for cancellation cleanup to acknowledge completion, without waiting for the
phrase to finish synthesizing. Anything already cached stays cached for the
next run. A `prep` call runs its target as a separate invocation with its own
worker; the calling invocation retains its existing worker.

```mermaid
flowchart LR
    B["bootstrap read<br/>(before initialize)"] --> S[submit early phrases]
    R["stabilized reread<br/>(after initialize)"] --> S
    P["sequence preflight<br/>(before step one)"] --> S
    E["retry, resume, loop iteration,<br/>proxy target"] --> S
    S --> Q{already queued?}
    Q -- yes --> X[skip]
    Q -- no --> W[background worker]
    W --> C[(TTS audio cache)]
    C -. cache hit .-> V["say fires at its event"]
```

Phrases are submitted at each point where Claudine reads a document:

- the **bootstrap** read, before `initialize` fires;
- the **stabilized reread** after initialization, and every later
  preparation that produces a new document state: each loop iteration (from
  its own preparation of the document the loop kept), a `retry` or `resume`,
  and a `proxy` target (after its `with:` overlay is applied, so the target's
  phrases use the overlaid values; the caller never collects them);
- in a sequence, **preflight**, which submits the early phrases of every
  prompt document the sequence reaches before step one launches. This also
  includes the root sequence and nested sequence/group lifecycle stacks. The
  walk uses the existing graph: it does not compose a body, resolve a new
  reference, or fetch remote content. Each prompt is submitted again when it
  is actually prepared; a container is reconsidered from its own bootstrap
  and start-time state, once its captured context is available.

Submission never waits for synthesis, so none of these delays `initialize`,
preflight, or the provider launch.

Each distinct pair of resolved text and playback TTS configuration is prepared
at most once per command, across every task, iteration, retry, and handoff. A
phrase whose text changes (for example because `initialize` rewrote the
document with `set_frontmatter`) is a new pair and is prepared again; an
unchanged phrase is not. A failed preparation is not retried by pre-warm; the
event still synthesizes the phrase normally. Failures never print anything:
the first one in a command is logged as a single tracing warning that omits
the phrase text.

#### Sequence values are left for their step

Inside a sequence, values that a step receives from the sequence are treated as
late: the lexical `seq`, `group`, and `loop` roots, keys set by the
caller with `--set`, and keys supplied through a task's `with`. Ordinary
inherited values and a called document's own values are available in its
scope. For example, a child can prepare speech that reads an inherited `topic`
before launch, while an isolated caller value such as `title` never crosses
the call. A phrase reading a lexical
root, or reading a late property by bare name, `fm.key`, or `fm['key']`, is not
pre-warmed; nor is a phrase
whose computed index (`fm[name]`) or whole-`fm` read could reach one. During
preflight, Claudine also leaves late any frontmatter value that still holds
`{{`, `$(`, or a backtick (resolving it would mean evaluating it) and any read
of `ctx` or `env`, because the step has not captured its own yet. Those
phrases are reconsidered when their document is prepared. For example,
`say: "{{ env.NAME }}"` is skipped by preflight and prepared from the prompt's
captured `NAME` when the prompt is prepared. Lexical runtime roots,
`--set` keys, and runtime writes stay late there too.

#### Configuration and when it is off

Document lifecycle phrases use the `tts` setting in
`~/.claudine/config.yaml`, including prompt documents reached by a sequence.
Under `tts: { provider: kokoro, voice: af_heart }`, a
prompt's `say: done` is prepared with Kokoro and `af_heart`.

The on/off switch always comes from the user's `tts` setting, whichever phrase
is submitted first. Pre-warm is on unless that setting is an object with
`"prewarm": false`; see
[Configuring Actions → Text-to-speech settings](../configuring-actions.md#text-to-speech-settings-tts).
The switch is decided once per command, when the first phrase is submitted.

Pre-warm also does nothing under `--dry-run` or when `PLAYA_DRY_RUN` is `1`,
`true`, `TRUE`, or `yes`. These checks come before any phrase is resolved.

#### Limits

- A phrase that reads a late root (`err`, `timing`, `current`, `seq`, `loop`,
  `group`) is never pre-warmed.
- A lifecycle `set` (in `initialize` or any later event) changes the run's
  state, not the document Claudine re-reads. A phrase that reads a key `set`
  writes is pre-warmed with the text it had before the `set`, and at event time
  it misses the cache and synthesizes the correct text. You hear the right
  words, a little later. A document rewritten with `set_frontmatter` is warmed
  with its new text only where Claudine prepares it from disk again: after
  `initialize`, at a `retry` or `resume`, or at the next run or sequence task.
  A later loop iteration warms from the document the loop kept at startup.
- Phrases for events that never fire are synthesized anyway. With a cloud
  provider that can mean a billed request for each unfired phrase, and any
  provider spends CPU or network time on them.
- An event that fires while its phrase is still being prepared does not wait
  for or cancel the preparation, so the phrase may be synthesized twice.
- `proxy … with:` cannot switch the TTS provider or voice; neither is
  frontmatter.
- Providers that write no audio file (eSpeak, SAPI), or whose default voice
  cannot be resolved safely ahead of time, gain nothing; preparing for them
  succeeds without doing any work.
- Preparation does not choose a fallback provider on failure; event-time
  playback keeps its normal fallback behavior. See
  [TTS caching](../../../../biscuit-speaks/docs/tts-caching.md#preparing-speech)
  for the library contract.
- The audio cache has no eviction or expiry.

### Messages and notifications are delivered before exit

A `message` or `notify` returns at once and delivers in the background, but it
is not abandoned. Every send is tracked, and every ordinary exit of the
`claudine` CLI waits for pending deliveries first, at most 10 seconds in total.
A send still running at that limit is reported in one warning on stderr, and
whether it arrived is unknown. The exit code does not change. So a `message`
sent from `success` or `finalize` arrives, or is reported, before the process
ends. See [Messaging → Delivery tracking](../messaging.md#delivery-tracking).

## Action Forms

Every action is a verb and its arguments, written in **short form**, **long
form**, or as a **call**:

```yaml
spec: ./review.md
initialize:
  - set_frontmatter(spec, 'open-rulings', [])            # call
  - set_frontmatter: ["{{ spec }}", "status", "draft"]   # short form
  - info:                                                # long form
      text: "Updated {{ spec }}"
```

The short and long forms follow one evaluation rule:

> **Every value in a short- or long-form action is literal text. Use `{{ … }}` to inject a variable or expression, and `{{{ … }}}` to write the literal text `{{ … }}`. Besides a call's arguments, the only expression-evaluated keys in the entire lifecycle surface are the boolean predicates `when`, `until`, and `while`.**

A call's arguments are expressions instead, evaluated once to typed values
and never interpolated (see
[Actions written as calls](#actions-written-as-calls)).

**Short form** — `verb: value`. The value carries the verb's required
argument(s):

```yaml
success:
  - success: "review {{ fm.iteration }} is production ready"
  - message: "✅ review #{{ fm.iteration }} completed"
  - effect: "small-group-cheer"
```

- **Scalar value → one argument.** Scalars may be strings, numbers, or booleans (`message: "review {{ fm.iteration }} passed"`, `retry: 3`, `proxy: "other-prompt.md"`).
- **Array value → positional arguments**, zipped against the verb's canonical signature:
  ```yaml
  start:
    - set_frontmatter: ["state.md", "status", "production ready"]
    - append_line: ["log.md", "review {{ fm.iteration }} started"]
  ```
- **Null value, empty array, or bare verb name → zero arguments.** All three spellings are equivalent for no-arg (and all-optional-arg) verbs:
  ```yaml
  success:
    - when: "env.CI == 'true'"
      then:
        - stop:        # null value
    - when: "env.QUIET == 'true'"
      then:
        - stop: []     # empty array
    - stop             # bare verb name
  ```

**Long form** — `verb: { <parameters> }`. Use it for an optional named
parameter (`on_error`, `max_attempts`, `delay`, `backoff`, `with`,
`no_error`, …) or for self-documenting parameter names:

```yaml
success:
  - shell:
      command: "git push origin HEAD"
      on_error: "push failed"
      no_error: true
  - message: { text: "Deployed {{ fm.version }}" }
```

- A mapping under a verb is always its long form, except under `set`, whose
  mapping is the data to write.
- Long form is allowed for a verb that is alone in its dictionary: a list
  item, a whole event, or a body. A bundle of several verbs uses short form.
- An unknown parameter is an error (`LifecycleActionInvalidLongForm`), never
  silently dropped. Key/value parameter values follow the same literal-default
  rule as short-form values.
- A side effect or expression function with several signatures is checked
  against each signature on its own, never against a blend of them. A
  short-form array must have a length one signature takes, and a long form
  must name exactly the parameters of one signature, its required ones
  included; that signature orders the arguments. `link` takes `(file)` or
  `(target, desc)`:

  ```yaml
  success:
    - link: { file: "notes.md" }                   # (file)
    - link: { target: "notes.md", desc: "Notes" }  # (target, desc)
    - link: { target: "notes.md" }                 # error: missing desc
  ```

  A function with a variable argument list (`and`, `or`) has no long form.

| Verb | Short-form value | Long-form parameters |
|------|------------------|----------------------|
| `say` / `speak`, `effect`, `message`, `notify`, `stdout`, `stderr`, `info`, `warn`, `success` | the text (an `effect` name for `effect`) | `text` |
| `shell` | the command | `command` (required), `on_error` (a warning printed when the command fails; not an ignore switch) |
| `set` | a mapping of properties to values | none: `set` has no long form |
| `edit` | the file to open, or a one-item array holding it | `file` (required), `create_new`, `gui` (see [Edit Actions](#edit-actions)) |
| side effects (`set_frontmatter`, `append_line`, `http_post`, …) | an array zipped to the signature | the catalog's parameter names |
| expression functions (`file_exists`, …) | a scalar, or an array zipped to the signature | the catalog's parameter names |
| flow-control directives | see [Flow Control](flow-control.md#the-directives) | see [Flow Control](flow-control.md#the-directives) |

`no_error` is accepted by every long form except `set`'s (see
[`no_error`](#no_error)). `say`/`speak` take no `voice` or `provider`: TTS
configuration lives in `~/.claudine/config.yaml`.

#### Typed argument values

In the short and long forms, a value whose trimmed content is exactly one `{{ expr }}` span resolves to the expression's **typed** value, matching Darkmatter's whole-value frontmatter rule — so `set_frontmatter: ["s.md", "ready", "{{ true }}"]` writes boolean `true`, `"{{ 3 }}"` writes number `3`, and `"3"` writes the string `"3"`. A bare token is always literal text, never a variable: `set_frontmatter: ["s.md", "status", "done"]` writes the literal string `done`.

#### Braces inside a quoted literal are inert

A lifecycle value is evaluated **once**. Action operands, `proxy`/`retry` `with` values, and the `when`/`while`/`until` predicates all take Darkmatter's whole-value path, which does not rescan its result. A `{{ … }}` written *inside a quoted string literal* within such an expression is therefore plain text, not a nested interpolation. Because it could never resolve, preparation refuses it ([`LifecycleNestedSpanInLiteral`](#lifecyclenestedspaninliteral)). Build the string with `+` instead:

```yaml
success:
  - say: |-
      {{ ctx.area ? "Review in " + ctx.area + " completed" : "Review completed" }}
```

Darkmatter's document body and mixed frontmatter strings are single-pass too: the same construction there emits the braces as literal text. Preparation refuses it only on the lifecycle surfaces. To emit literal braces, use `{{{ … }}}`.

#### Object-valued arguments

Some side-effect verbs take an object argument (`merge_frontmatter`, `append_jsonl`, `http_post`). Direct nested YAML maps are **not** accepted as argument values. Write the action as a call with an object literal (`- "merge_frontmatter('state.md', {owner: 'ken'})"`), or place the object in frontmatter or context and pass it through a whole-value `{{ … }}` span:

```yaml
payload:
  owner: ken
  status: ready
success:
  - merge_frontmatter: ["state.md", "{{ payload }}"]
  # long-form equivalent:
  - merge_frontmatter:
      file: "state.md"
      obj: "{{ payload }}"
```

A literal nested map used as an argument value (`merge_frontmatter: { file: "state.md", obj: { owner: ken } }`) is a typed object-data-through-interpolation error. The one mapping-valued parameter is `with`, on `proxy`, `retry`, and `prep`.

### Actions written as calls

A call writes an action the way `claudine context --side-effects` prints its
signature: the verb, then its arguments in parentheses.

```yaml
spec: ./review.md
initialize:
  - set_frontmatter(spec, 'open-rulings', [])
```

`spec` reads the document's `spec` property, `'open-rulings'` is a string, and
`[]` is an empty array, so `review.md` gets `open-rulings: []`. The arguments
are ordinary Darkmatter expressions, parsed like a `when:` condition. The
host-neutral rules, with a diagram of how a call is parsed, approved, and run,
are in Darkmatter's
[Writing an action as a call](darkmatter/docs/topics/lifecycle/index.md#writing-an-action-as-a-call);
this section covers what you need for Claudine documents.

#### Where a call can stand

A call is one YAML string holding exactly one call. Write it as a list item
anywhere a list item is accepted, including inside a `then:` or `else:` list,
or as the whole value of a stack root: an event, a `loop:` block's `gate:`,
and a sequence's or group's own events.

```yaml
finalize: info('review closed')     # a whole event
loop:
  max: 3
  until: "fm.done"
  gate: info('again')               # a whole gate
success:
  - when: "fm.ready"
    then: ["say('Ready')"]          # a call as an item of a branch list
```

A call is refused as a whole `then:` or `else:` body (write it as a list item),
beside `when:` in the same item (a call is never a key), and as an operator
expression around a call (`info('a') + 1`). At a root every string is read as
a call, so `finalize: stop` is refused: write `finalize: stop()` or
`finalize: [stop]`. A bare verb name as a list item (`- stop`) is still the
zero-argument short form.

A sequence's `side_effect:` task is not a stack: it keeps its one-verb
mapping (`side_effect: { set_frontmatter: ["state.md", "status", "done"] }`)
and refuses a call. See [Sequences](sequences.md#steps-and-tasks).

#### Quoting and typed values

Quote the whole YAML value when it contains `: ` or ` #`, and use double
quotes outside so the expression's single quotes stay as they are. A block
scalar holds a long call:

```yaml
start:
  - say('All done')                                        # the argument is quoted for the expression
  - "merge_frontmatter(spec, {status: 'ready', labels: ['review']})"
  - |-
    info('Review: ' + spec)
```

An old spelling that relied on implicit text, such as `say(All done)`, is now
a malformed expression (`expression/malformed`): quote the argument.

- **Each argument is evaluated once, when the action runs,** against the live
  state, so an earlier action's write is visible, and it reads the event's
  globals as a mapping does (`err` in `failure`).
- **The value keeps its type:** `[]` is an array, `{status: 'ready'}` an
  object, `true` a boolean.
- **An argument is never interpolated.** `say('$(whoami)')` speaks that text
  and runs nothing. A `{{ … }}` inside a string literal is refused while the
  document is prepared
  ([`LifecycleNestedSpanInLiteral`](#lifecyclenestedspaninliteral)); build
  the text with `+`.
- **A bare name reads a property.** `edit(fqn)` opens the file `fqn` names;
  `edit: fqn` opens a file called `fqn`.
- A function inside an argument is an ordinary expression function; an action
  verb or a side effect cannot run there.

Preparation checks every call in both branches of every conditional, against
the document's declared types, and runs nothing: `merge_frontmatter(spec, 5)`
is refused even under `when: "false"`, while `info(err.code)` in `failure`
is left to the event. `--dry-run`, the launch schema verdict, and the editor
make the same checks. Claudine refuses a call to an unknown verb
(`lifecycle/unknown`); `md compose` skips one with a warning.

#### Positional arguments only

A call passes the arguments the verb's short form takes. Options that exist
only as named parameters stay in the long form:

| Call | Long-form-only options |
|---|---|
| `say(text)`, `speak(text)`, `effect(name)`, `message(text)`, `notify(text)`, `stdout(text)`, `stderr(text)`, `info(text)`, `warn(text)`, `success(text)` | none |
| `set('name', value)` | none |
| side effects and expression functions, such as `append_line(file, line)` | none |
| `stop()`, `skip()`, `error(reason)` | none |
| `shell(command)` | `on_error` |
| `edit(file)` | `create_new`, `gui` |
| `proxy(target)`, `prep(target)` | `with` |
| `retry(max_attempts)` | `delay`, `backoff`, `with` |
| `resume(message)` | `max_attempts`, `delay`, `backoff` |
| `break(reason)` | `code` |
| every verb but `set` | `no_error` |

```yaml
failure:
  - when: "err.code == 'agent/rate-limited'"
    then:
      - proxy('./review-codex.md')           # no inputs to pass
  - proxy:                                   # `with` needs the long form
      target: ./review-codex.md
      with: { model: null }
```

An extra argument fails with `expression/arguments/too-many`; for a verb with
long-form-only options, `err.detail.mapping_options` lists them (`proxy('./a.md',
{spec: 1})` lists `with`), and the message points to the long form.

#### `set` and `shell` calls

`set('ready', true)` is the same single write as `set: { ready: true }`. Its
first argument must be the property name as a quoted string; `set(key, true)`
is refused before launch (`lifecycle/invalid-value/set-destination`). Each
`set` call is a separate write, so a second call reads what the first wrote,
while one mapping computes every value from the state before it writes:

```yaml
count: 1
start:
  - set('count', count + 1)    # count is 2
  - set('double', count * 2)   # reads 2: double is 4
```

```yaml
count: 1
start:
  - set:                       # both values read count 1
      count: "{{ count + 1 }}"     # count is 2
      double: "{{ count * 2 }}"    # double is 2
```

A string a `set` call produces is stored as text: `set('note', '$(whoami)')`
stores `$(whoami)`, never runs it, and is allowed in `initialize`. To store a
command's output, use the mapping's whole-value `$( … )` (see
[Reading a Command's Result](#reading-a-commands-result)).

A `shell` call's command is resolved **once**, at pre-flight, from the values
available then, and runs exactly those bytes even if a later `set` changes a
value it read. It needs an approval of those bytes (an `exact` or `prefix`
rule, or the exact, prefix, or once choice). A `template` rule or the
"command shape" choice never covers it, because a string built with `+` has
no argument boundaries to check. A read that has no value at approval is
refused before anything runs with `lifecycle/not-allowed/shell-call`, in every
branch: a sequence value such as `seq.index`, `err`, `timing`, `current`, or a
value missing then that an enclosing `when:` proves present. For a value known
only when the action runs, use the mapping, which is approved by its shape and
filled when it runs:

```yaml
start:
  - shell('echo ' + ctx.current_package_area)   # approved and run as its bytes
  - shell: "echo {{ seq.index }}"               # approved by shape, filled when it runs
```

A value missing at approval with no guard is refused like a missing mapping
placeholder, unless the expression handles the absence (`x || 'none'`). A
command that is not a string is `expression/arguments/invalid-type`. A
`shell` call in `initialize` is refused like any shell. In a sequence, the
bytes are fixed at the sequence's pre-flight for every task, not only the
first (see [Sequences — Phase 1](sequences.md#phase-1--static-preflight)).

#### Errors in a call

A call that does not parse, is not one call, names an unknown verb, has the
wrong number of arguments, a literal argument of the wrong type, or a computed
`set` name is refused while the document is prepared, before any event fires,
so the document's own handlers never see it. `compose`, `inline-compose`,
`sequence`, and `--dry-run` all report it with its code, its property (such
as `start[0]`), and the call quoted with the offending argument marked. The
codes are listed in the [Validation](#validation) table.

A document that `prep` runs is prepared when the `prep` is reached, and a
failure with a code of its own reaches the caller's handler with that code
(see [Flow Control — `prep`](flow-control.md#prep)). That is where a handler
can match these codes:

```yaml
start:
  - prep('./setup.md')    # setup.md writes `- set(key, true)` in its own stack
failure:
  - when: "err.code == 'lifecycle/invalid-value/set-destination'"
    warn: "{{ err.detail.property }} in the prep target must name its property as a quoted string."
  - when: "err.code == 'lifecycle/invalid-value/call-shape'"
    warn: "{{ err.detail.property }} in the prep target is not one action call."
  - when: "err.code == 'lifecycle/not-allowed/shell-call'"
    warn: "{{ err.detail.property }} reads {{ err.detail.name }}; write it as a shell: mapping."
```

A call that passes preparation runs as its mapping does, and its run-time
failures carry the same codes and detail, routed like any error in that
event. A handler matches them exactly as it matches the mapping's:

```yaml
log: /tmp/review.log
start:
  - append_line(log, 'started ' + fm.title)   # /tmp is outside the working tree
failure:
  - when: "err.code == 'system/file/not-allowed' && err.detail.reason == 'outside_mutation_root'"
    warn: "{{ err.detail.path }} is outside {{ err.detail.root }}; nothing was logged."
```

### Flow Control Actions

Nine directives change what the run does next instead of producing a side effect: `stop`, `skip`, `error`, `retry`, `resume`, `proxy`, `defer`, `break`, and `prep`. Only `defer` is **planned**: it parses, and fails with `LifecycleDeferNotImplemented` when it fires. `break` ends the nearest enclosing loop, and `prep` runs another document or sequence to completion and then returns to the next item. The first directive that fires ends the whole event, except `prep`, which returns; an unconditional directive other than `prep` must be the last item in its list (see [Flow-control placement](#flow-control-placement)). `skip` is valid only in `initialize`; `cancelled` permits only `stop` from this directive set.

See [Flow Control](flow-control.md) for what each directive does and when to use it, and the [Flow Control Reference](flow-control-reference.md) for runtime limits, retry and resume re-entry, and `proxy` handoffs, including the `with:` overlays on `proxy`, `retry`, and `prep`.

### Shell Actions

The `shell` action runs an approved shell command from `start` or a later event. It is forbidden in `initialize` and cannot run in early catch handlers before preflight reaches `start`. Commands for permitted events are collected during preflight alongside body `::shell` directives and post-initialization frontmatter expressions. Approval never overrides the initialization prohibition.

```yaml
start:
  - shell:
      command: "npm run typecheck"
      on_error: "typecheck failed"
```

A non-zero exit code is an action error unless `no_error: true` is set. A
`shell` action returns nothing; to branch on a command, read its result with
`set`.

A `shell` command uses Claudine's own terminal, so it can be interactive:
`shell: just commit` may launch another `claudine compose` that prompts or
drives an agent's TUI.

```yaml
start:
  - shell: "just commit"   # may prompt, open an editor, or run a nested agent
  - say: "Committed"       # skipped if you pressed Ctrl-C during `just commit`
```

On macOS and Linux, while Claudine is the terminal's foreground job, the
command is handed the terminal's foreground for as long as it runs, and
Claudine takes it back, with your terminal settings, before the next action.
While the command runs:

- **It can read the keyboard**, through the stdin it inherits from Claudine
  or by opening the terminal directly, as `ssh` and `gpg` do for a
  passphrase.
- **A Ctrl-C you type reaches the command, not Claudine.** A command that
  ignores Ctrl-C keeps the terminal until it exits; to stop Claudine anyway,
  signal Claudine itself (`kill -INT <claudine pid>`), which cancels the run
  as described in [Signal handling](../signal-handling.md).
- **A command that ends because of that Ctrl-C cancels the run.** A command
  killed by `SIGINT`, or a shell that exits 130 because its child was, counts
  as your interrupt: its background processes are stopped, the terminal is
  restored, the run is marked interrupted, and the action's result is 130.
  The next `start` or `loop` action does not run, even after
  `no_error: true`, and the `cancelled` and `finalize` events run as usual.

When Claudine is not the terminal's foreground job (it runs in the
background with `&`, under CI, or with no terminal at all) nothing is handed
over. A command ended by `SIGINT` is then an ordinary signal exit, and exit
130 an ordinary non-zero exit code.

Two more rules follow from a terminal having a single foreground:

- **One terminal command at a time.** If a lifecycle command starts while
  another one in the same Claudine process holds the terminal, the second
  fails before it starts, with an I/O error "another terminal foreground
  handoff is active in this process".
- **The terminal must come back.** If Claudine cannot restore the terminal
  after a command that exited 0, the action fails. After any other result the
  restoration failure is logged and the command's own result stands.

Every lifecycle shell command, like every sequence shell task, owns its process
tree: when the command finishes, background processes it left running are
stopped, and when cancellation stops a running command, the command and
everything it started end together (after a 250 ms grace period on macOS and
Linux). See [Process trees](../../../../sniff/docs/topics/process-trees.md) for
what that covers on each OS, and its
[terminal handoff section](../../../../sniff/docs/topics/process-trees.md#handing-the-terminal-to-an-interactive-child)
for how the foreground is lent and restored. On Windows nothing is handed
over: the command shares Claudine's console.

#### Shell actions approved by their shape

A `shell` command, or a `set` value's `$( … )` command, with a placeholder can
be approved two ways (see
[Pre-Flight Checks — Phase 2](../pre-flight-checks.md#phase-2-lifecycle-shell-commands)),
and the approval decides how it runs:

- **Approved as its bytes** (an `exact` or `prefix` rule, or the exact,
  prefix, or once choice): pre-flight's resolved bytes run through the system
  shell, and a later change to a value does not change them.
- **Approved by its shape** (a `template` rule, the "command shape"
  choice, or allow-once for a template-only site): the command runs as a template. Each placeholder is read when the
  action executes and passed as exactly one argument.

```yaml
---
note: draft
start:
  - set: { note: "ready to ship; tag it" }
  - shell: "record-note {{ note }}"
---
```

With `template record-note {{ string }}` approved, `record-note` receives one
argument, `ready to ship; tag it`: the value the earlier `set` wrote, with its
space and `;` passed as data. A template-mode command:

- **reads the state current when it runs**, including what an earlier action
  in the same event wrote, and available `loop` or sequence `group` values.
  Shell commands reading `err`, `timing`, or `current` remain refused during
  preparation. A `set` value's command reads the snapshot taken before that
  `set` writes anything, as every value of the `set` does. `ctx.*` and `env.*`
  read the snapshot captured when the document was prepared.
- **checks each value against its declared type** (constraints included)
  before anything starts. `null` is missing; an array or object, a string
  holding a NUL character, or a value the declaration refuses is rejected.
- **meets the built-in blacklist and the `!` entries again** once every
  argument is filled: a `template git {{ string }}` approval cannot run `git
  reset`, and a `!exact` entry in `permissions.shell-commands` stops the fill
  it names (it needs an approval of its own).
- **starts its program directly**, never through a shell, from the same working
  directory and environment as a byte-approved command, with its output on the
  terminal. A program an interpreter would re-parse the arguments for (a
  `.cmd`/`.bat` file on Windows, a script without `#!` on Unix) is refused. Only
  the curated redirections (`> /dev/null`, `2> /dev/null`, `2>&1`, `>&2`) and
  `&&`/`||` chains are available; a refused segment anywhere in the chain keeps
  every segment from starting.

A missing or rejected value, a blacklisted or excluded fill, and a refused program are
input errors, not command failures: the event halts with
`LifecycleShellTemplateRefused`, whatever `no_error` says, and the message names
the placeholder, its declared type, and the authored command, never the value.
A command that starts and exits non-zero is still an ordinary action error,
which `no_error` can suppress. `initialize` and the early catch handlers stay
shell-free under every approval.

Runtime template validation errors omit the refused value; earlier document
schema validation may display it in its separate diagnostics.

### Reading a Command's Result

A `set` value written as a whole-value `$( … )` runs the command when the
action executes and stores what it produced. The frontmatter
[result suffixes](../../../../darkmatter/docs/inline/fm-shell-expansion.md#reading-a-commands-result)
apply: no suffix stores the trimmed stdout (a non-zero exit fails the action),
`::ok` a boolean, `::exit-code` a number, and `::result` an object
`{ ok, code, stdout, stderr }` a later `when:` can read with dotted access.

```yaml
start:
  - set:
      sha: "$(git rev-parse --short HEAD)"
      diff: "$(git diff --quiet)::result"
  - when: "!diff.ok"
    then:
      - info: "Uncommitted changes at {{ sha }}: exit {{ diff.code }}"
```

Two lifetimes apply to such a value, and they are separate:

```mermaid
flowchart LR
    A["pre-flight<br/>resolve {{ … }} from early-binding values"] --> B["approve the bare command<br/>(no suffix)"]
    B --> C{"event fires,<br/>action reached?"}
    C -- no --> D["nothing runs"]
    C -- yes --> E["run the approved bytes<br/>in a fresh result cache"]
    E --> F{"every value<br/>succeeded?"}
    F -- yes --> G["write every destination"]
    F -- no --> H["write none"]
```

- **The command bytes are fixed at pre-flight.** Arguments resolve once from
  early-binding values, pre-flight approves exactly those bytes, and the action
  runs them. A later `set` of a value the command interpolated does not change
  what runs. A value approved by its shape is the exception: it reads its
  placeholders when it executes (see
  [Shell actions approved by their shape](#shell-actions-approved-by-their-shape)).
- **The result is produced each time the action executes.** Each executed
  `set` gets its own result cache: two values naming the same command share one
  run, but a command read in `start` and again in `success` runs twice, because
  the agent may have changed the answer.
- **It runs only when the action runs**: when its branch is selected, never at
  pre-flight, never under `--dry-run`, and never in a branch that was not
  selected.
- **Every value reads the pre-write state**, and no destination is written
  unless every value succeeds. Expression values evaluate first, so a failing
  expression runs no command. A command that already ran is **not undone** when
  a later value fails: its external effects stand.
- **Only an exit status becomes a value.** A missing, blacklisted, denied, or
  timed-out command fails the action (Claudine has no allowed-timeout mode), a
  command ended by a signal fails it, and a user interruption keeps its
  cancellation outcome: `no_error: true` cannot turn it into `ok: false`.
- **Only a top-level, whole-value `$( … )` runs.** `"sha $(cmd)"`, and a
  `$( … )` inside a nested object or list, are stored as text.
- Like a `shell` action, it runs from `start` or a later event, in Claudine's
  working directory. It is refused in `initialize`, in every branch including
  one that can never be selected, and cannot run in an early catch handler
  before pre-flight reaches `start`. A `set` in `start` is legal in a document
  that also has `initialize`. A sequence `side_effect:` task's `set` cannot
  run a command and refuses a whole-value `$( … )`.

A `capture:` option on the `shell` action is not available; `set` is the one
way a lifecycle step reads a command's result.

### Side-Effect Actions

Any Darkmatter side-effect verb can be invoked by name:

```yaml
start:
  - set_frontmatter: ["state.md", "status", "in-progress"]
success:
  - set_frontmatter: ["state.md", "status", "done"]
```

Long-form side-effect actions accept named parameters that are reordered into the verb's positional signature:

```yaml
success:
  - http_post:
      url: "https://example.com/hook"
      body: "{{ payload }}"
```

#### Where file actions write

Every file action — the frontmatter writers, `ensure_file`, `ensure_dir`,
`append_line`, `append_jsonl`, and [`edit`](#edit-actions) — follows one rule
in every Claudine route: `compose`, `inline-compose`, the provider wrappers,
`sequence`, groups, tasks, loops, and `prep`/`proxy` documents.

- **One boundary for the whole run.** Writes must stay inside the working
  tree you launched Claudine in: the top level of the Git repository (or
  linked worktree) containing the launch directory, or that directory
  outside a repository. It is captured when the command starts and stays the
  same across sequence steps, group members, loop iterations, retries, and
  resumed attempts. A provider's working directory never changes it.
- **A repository Claudine cannot read stops the run.** "Outside a
  repository" means Claudine looked and found none. When it finds a
  repository at the launch directory but cannot read it (for example a
  `.git/config` that Git refuses to parse), it cannot know the boundary, so
  `compose`, `inline-compose`, and `sequence` stop before any lifecycle
  action runs, exit non-zero, and name the launch directory and the cause:

  ```text
  lifecycle actions cannot run: repository discovery at the launch directory
  /work/app/package failed: Git error during discover:
  /work/app/.git/config:12: invalid configuration syntax
  ```

  Repair the repository, or launch from a directory outside it, and run the
  command again. A provider wrapper run that composes no document
  (`claudine claude "fix the bug"`) is not affected.
- **Relative paths start at the authoring document.** A path is read like
  any [file reference](../file-referencing.md) from the file that wrote the
  action: an existing file is the one a read would find (for `notes.md`, the
  document's folder, then the repository root), and a missing one is created
  where that read looks first, beside the document. A referenced sequence
  file, group file, group catalog, or `kind: task` file is its own authoring
  document, so the relative targets of its events, loop gate, and tasks
  resolve beside that file; an inline group or task uses the document that
  contains it.
- **The target is checked before anything happens.** A target outside the
  boundary is refused before a parent directory is created, a file is
  loaded, or an editor starts. The check follows symlinks, so a link inside
  the project that leads elsewhere is refused.

A sequence kept in a shared library therefore cannot write beside itself
when you run it from your project; give it an absolute path inside your
project instead:

```yaml
# ~/shared/release.md (a sequence), run from ~/proj
initialize:
  - ensure_file: ["{{ ctx.cwd }}/release-notes.md", "# Notes"]   # writes ~/proj/release-notes.md
  - append_line: ["log.md", "started"]                            # refused: ~/shared is outside ~/proj
```

Earlier releases created a missing relative target at the launch workspace
root, except in a sequence file's own root `initialize`, which wrote beside
the sequence file. Both now follow the rule above: a missing bare name is
created beside the authoring document, so name a project-root file with an
absolute path such as `{{ ctx.cwd }}/notes.md`. The full selection rules,
with examples, are in Darkmatter's
[Where file actions write](../../../../darkmatter/docs/topics/lifecycle/index.md#where-file-actions-write).

The boundary limits lifecycle file actions only; it does not sandbox an
approved `shell` command, the provider, or the editor.

### Expression-Function Actions

Any Darkmatter read-only expression function can be invoked for its result. The result is logged in the lifecycle/status style.

```yaml
start:
  - file_exists: "@docs/plan.md"
```

### Edit Actions

`edit` opens a file in your editor and waits until you close it; then the
next action runs. Use it when a person has to write or review a file in the
middle of a run: drafting a new spec before an agent picks it up, or filling
in notes after a review. The action is Darkmatter's, shared with `md compose`;
[Darkmatter Lifecycle](../../../../darkmatter/docs/topics/lifecycle/index.md)
is the full reference for how the editor is chosen and which hosts may run
it. This section covers how to write it and what is different in Claudine.

Two forms open the same file:

```yaml
start:
  - edit: "{{ fqn }}"         # short form; edit: ["{{ fqn }}"] is the same
  - edit:                     # long form
      file: "{{ fqn }}"
      create_new: true
      gui: false
      no_error: true
```

| Parameter | Value | Meaning |
|---|---|---|
| `file` | a non-blank file name (required) | the file to open; a missing file is created empty, with any missing parent directories |
| `create_new` | `true` or `false` (default `false`) | with `true`, the action must create the file: if anything already has that name (a file, directory, or symlink), the action fails before an editor opens and leaves that entry untouched |
| `gui` | `true` or `false` (omitted: either) | `true` requires a graphical editor that opens its own window, `false` a terminal editor; omitted, the usual editor is used |
| `no_error` | `true` or `false` (default `false`) | the ordinary [`no_error`](#no_error) |

`create_new` and `gui` are literal flags, read like
[`no_error`](#no_error): a YAML boolean or Boolean-like text (`gui: "yes"`)
is accepted, `null` is the same as leaving the flag out, and a number or
`gui: "{{ fm.gui }}"` is an error, never evaluated. A number or boolean
target names a file by its text, so `edit: 5` opens a file named `5`. A
bare `edit`, `edit: null`, and `edit: []` name no file and are errors.
The value is literal text like every action value: `edit: fqn` opens a file
named `fqn`; write `edit: "{{ fqn }}"` to open the path the `fqn` property
holds. A template result converts like a written target: with `issue: 42`,
`edit: "{{ issue }}"` opens a file named `42`, while a `null` or list result
fails when the action runs and no editor opens.

#### Creating a spec from `initialize`

The workflow `edit` was built for computes a path, refuses to overwrite a spec
that already exists, and otherwise opens the new file and ends the run before
any agent starts:

```yaml
---
fqn: "{{ ctx.cwd }}/specs/new-parser/spec.md"
initialize:
  - when: file_exists(fqn)
    then:
      - warn: "The spec already exists: {{ fqn }}"
      - skip
    else:
      - edit:
          file: "{{ fqn }}"
          create_new: true
      - info: "The spec is ready at {{ fqn }}"
      - skip
---
```

- The path is absolute, built from the launch directory `ctx.cwd`, so the
  existence check and the edit name the same file even when this prompt lives
  in a prompt library somewhere else.
- `file_exists` only chooses the friendly warning. Another process could
  create the file between the check and the edit; `create_new: true` is what
  guarantees an existing spec is never opened as if it were new.
- `skip` ends the document without launching a provider. `edit` itself never
  stops an event, skips a document, composes the file, or starts an agent.

#### Where `edit` may appear

`edit` is an `expression` action (see
[Lifecycle events and action types](../schemas.md#lifecycle-events-and-action-types)),
so it is accepted in every event, `initialize` included, in `then`/`else`
bodies, in `loop:` verb keys, and in the events of sequence containers and
group legs. The `initialize` ban on `shell` does not apply, because `edit`
starts the editor directly rather than through a shell, and it needs no
shell-command approval. Three places accept it but cannot run it:

- in `cancelled`, or anywhere after the run has been cancelled, the action
  fails without opening an editor;
- a sequence `side_effect:` task refuses it (`` `edit` opens an editor and is
  not a task side effect ``), before anything is created;
- `--dry-run` fires no lifecycle events, so it never opens an editor or
  creates a file. Neither does schema validation or the editor's language
  server.

#### How the action runs

```mermaid
flowchart TD
    A["edit reached"] --> B{"run already cancelled?"}
    B -- yes --> X["fail: no editor opens"]
    B -- no --> C["choose the editor<br/>($EDITOR, $VISUAL, then known editors; gui filters)"]
    C --> D{"can this host run<br/>that kind of editor?"}
    D -- no --> X2["fail: nothing created"]
    D -- yes --> E["create the file if missing<br/>(create_new: must create it)"]
    E --> F["open the editor and wait"]
    F --> G{"editor exit 0 and<br/>the file still a regular file?"}
    G -- yes --> H["next action"]
    G -- no --> X3["fail: saved bytes are kept"]
```

- **The target.** The target is chosen as for every file action (see
  [Where file actions write](#where-file-actions-write)). A file that already
  exists is opened as it is; a missing relative path is created beside the
  authoring document, and every target must stay inside the working tree
  Claudine was launched in, so an absolute path elsewhere is refused.
  Prefixed references such as `@` and `&` work as they do for other file
  actions; a URL is refused without fetching anything.
- **Your bytes are kept exactly.** The action never trims, composes, or
  rewrites the saved file, and never rolls it back or deletes a file it
  created, even when the action or the run fails afterward. A later
  `file_exists` or file read in the same run sees what you saved.
- **Quitting with an error stops the stack.** A nonzero exit (Vim's `:cq`,
  for example) fails the action, so it is how you abort the rest of the
  event. With `no_error: true` that gesture is lost; use it only for an
  optional edit.

#### Which editor, and where it can run

The editor comes from `$EDITOR`, then `$VISUAL`, then a list of known editors,
the same choice the wrapper's `--edit` makes. Only an editor that can wait for
the file to close is chosen; a graphical editor is started with its wait flag
(`code --wait`). Whether the chosen editor runs in the terminal or in its own
window decides what Claudine must provide:

| | Terminal editor (`vim`, `nvim`, `nano`, …) | Graphical editor (`code`, `zed`, `subl`, …) |
|---|---|---|
| Needs | stdin and stdout to be a terminal | a desktop session (on Linux and WSL2, `DISPLAY` or `WAYLAND_DISPLAY`) |
| Document events and inline `sequence:` container events | allowed | allowed |
| A group leg (every group runs its tasks concurrently) | refused: the legs share one terminal | allowed |

An editor that runs either way (Emacs) or a command Claudine does not
recognize, such as a wrapper script, counts as a terminal editor and never
satisfies an explicit `gui`. With `gui` set, a mismatched `$EDITOR` is passed
over for `$VISUAL` and then the known editors; if nothing matches, the error
lists every editor it checked and why. When a group leg must edit a file, set `gui: true` so the choice fails clearly
instead of depending on `$EDITOR`:

```yaml
sequence:
  - name: drafts
    group:
      name: drafts
      tasks:
        - name: api
          sequence:
            - name: api-review
              prompt: review-api.md
          start:
            - edit: { file: "api/notes.md", gui: true }
```

Every refusal happens before the file or its directory is created.

#### Cancellation while the editor is open

Two things cancel a run while an `edit` waits: an interrupt (Ctrl-C, or
`SIGINT` sent to Claudine), and, in a group with `fail_fast` (the default), a
sibling leg's failure. Cancellation stops only the editor process the action
started, with everything it spawned (on macOS and Linux with `SIGTERM`, then
`SIGKILL` two seconds later; on Windows at once). An editor that was already
running before the action is never touched:

- **A terminal editor** is stopped completely, and Claudine takes back the
  terminal. While a terminal editor is open on macOS and Linux it owns the
  terminal, so a Ctrl-C you type reaches the editor, not Claudine.
- **A graphical editor** is only partly stopped: Claudine ends the waiting
  client (`code --wait`), but the editor window may stay open and you can
  still save the file after the run has ended. Set `gui: false` when a
  cancellation must close the editing session.

What you saved before the cancellation is kept, and an unsaved terminal
buffer may leave a recovery file (Vim's `.swp`). The next action never runs,
even with `no_error: true`, and the run reports as cancelled (an interrupt
exits `130` after `cancelled` and `finalize` run).

No timeout covers an open editor. A document's `timeout:` and `--timeout`
bound only the provider session, and a sequence task's `timeout:` only its
shell commands, so an `edit` waits as long as you keep the file open.

#### When `edit` fails

A failure stops the event like any action failure unless `no_error: true`
tolerates it. It reads
`` `initialize[0].edit` could not edit the file: <reason> ``, and its error
code is `lifecycle/failed`. The reasons are: no editor
matches (including one that cannot wait), the host cannot run the chosen
editor, the target is refused or already exists under `create_new: true`, the
editor fails to start or exits nonzero, or the file was deleted or replaced
by a directory while it was open. `no_error` never suppresses a malformed
`edit` value or a cancellation.

#### `edit` is not `--edit`, `stop`, or `skip`

- **Wrapper `--edit`** (`claudine codex --edit`) opens a temporary buffer
  whose contents become the prompt. `edit` opens a named file you keep and
  never sends its contents anywhere.
- **`stop`** ends the event. `edit` returns to the next action; follow it
  with `stop` if the event should end there.
- **`skip`**, valid only in `initialize`, ends the document without launching
  a provider. Pair `edit` with `skip`, as in the workflow above, when editing
  the file is the whole point of the run.

### `no_error`

When `no_error` is `true`, a side-effect **dispatch** failure (a channel, TTS,
or shell action whose values evaluated fine but whose effect failed) is logged
and does not stop the event or change the composition outcome. It defaults to
`false`. It takes a YAML boolean or Boolean-like text (`"yes"`, `"no"`,
`"true"`); a number or a `{{ … }}` template is an error, because the flag is
never evaluated. `no_error: null` is the same as leaving the flag out.

Only a flag you wrote counts. The schema stage fills the default
`no_error: false` into every action it completes, but the parser ignores a
flag it filled, so a filled flag is never a second placement and never gives
`set` one.

It has exactly two homes:

```yaml
start:
  # 1. a parameter of a long-form action
  - shell: { command: "git status --short", no_error: true }
  # 2. a sibling of the verbs in a bundle; it applies to each of them
  - message: "status checked"
    shell: "post-summary.sh"
    no_error: true
```

It is rejected:

- beside `then`/`else` on a `when` item, `false` included (put it on the
  actions in the body); `null` there is no flag and is accepted;
- beside a lone `set`, even as `null`, and as a long-form parameter of `set`:
  a `set` failure always stops the event. In a bundle that also holds `set`,
  the sibling flag applies to the other verbs, never to the `set`;
- when one action carries it both inside its long form and as a bundle
  sibling, even if the two values agree.

The editor and the launch check report each of these as a schema problem at
the flag, before anything runs, with the same message the parser gives (see
[Schemas → Placement rules](../schemas.md#placement-rules-are-judged-as-the-parser-judges-them)).

`no_error` never suppresses an expression-layer error: a crashed `when:`, a
`{{ … }}` that raised, a `with` overlay that failed to evaluate, or a shell
prohibition always halts. On a `prep` it tolerates a failed call
(`LifecyclePrepFailed`) like a failed `shell` action; it never suppresses a
`break` fired outside any loop (`LifecycleBreakWithoutLoop`).

## Lifecycle Context

Lifecycle expressions have access to late-binding roots in addition to frontmatter, `ctx.*`, `env.*`, and `fm.*`:

| Root | Available in | Fields |
|------|--------------|--------|
| `err` | `blocked`, `failure`, `finalize`, `cancelled` | faceted fields below (`code`, `category`, `disposition`, `origin`, `detail.*`, plus promoted conveniences) |
| `timing` | every event | `document_ms`, `total_ms`, `step_ms` (all optional) |
| `loop` | inside a loop: the loop gate and the events of an iteration | `count`, `is_first`, `is_last`, `last_output`, `last_exit_code`; see [Looping — Loop values](looping.md#loop-values) |
| `current` | every event | `current.<key>` for every `ctx.<key>`, observed once per event: every read in one event's actions agrees; plus `claudine_pid` and `agent_pid` (see [Process IDs in events](#process-ids-in-events)) |

`err`, `timing`, and `loop` are Claudine globals. `current` is a Darkmatter
**reserved root**: Claudine supplies the invocation's refresh
capability, and a key that capability does not hold renders `null` with a
`PartialRuntimeCapture` diagnostic rather than probing the host. Lazy is
bounded by the request: Repository metadata and topology (`repo`, `repo_root`, `packages`, `area`, and the rest of the repository keys) are fixed by the request's repository observation, so `current.repo` always reads what `ctx.repo` does; only mutable Git and filesystem facts (`branch`, `recent_commits`, `dirty_files`) refresh from one event to the next. A gate that asks about now — "is anything staged yet?" — reads `current`; `ctx` holds what this composition run observed when it started. See
[Context Variables — Binding time](../state-management/context-variables.md#binding-time-eager-ctx-lazy-current).

`err` is only meaningful in events that can carry an error. Using bare `err` (or `err.*`) in `initialize`, `start`, `success`, or `loop` is rejected at parse time, in every branch.

### Process IDs in events

`current.claudine_pid` is the Claudine process's ID in every event.
`current.agent_pid` is the ID of the provider process the current attempt
started, so it is `null` until the provider has started and in any event of
an attempt where it never did. The event's name does not tell you which: a
`failure` can follow `start` because the provider could not be spawned, and
then it reads `null`. Guard on the value itself when an action only makes
sense after a launch:

```yaml
---
finalize:
  - when: "current.agent_pid != null"
    then:
      - say: "agent finished"
      - append_line: ["runs.log", "claudine {{ current.claudine_pid }}, agent {{ current.agent_pid }}"]
    else:
      - append_line: ["runs.log", "claudine {{ current.claudine_pid }}, no agent started"]
---
```

| Where the expression runs | `current.agent_pid` |
|---|---|
| `initialize`, `start` | `null`: the provider has not started |
| `blocked`, and a `finalize` after it | `null`: `blocked` fires only before any provider launched |
| `failure` or `cancelled`, and the `finalize` after it, when no provider started (the spawn failed, or the run was cancelled first) | `null` |
| `success`, `failure`, `cancelled`, `finalize` after the provider started | the provider's process ID, even after it exited or failed |
| a [controlled launch](../signal-handling.md#controlled-launches-pi-rpc-codex-app-server) whose provider never became ready | with no fallback, the process ID of the provider that never became ready; once its fallback starts, the fallback's ID; if the fallback cannot start, `null`, and the run still ends in `failure`, not `blocked`, because a provider did start |
| the document's `loop:` gate and `while`/`until` condition | the process ID of the pass that just finished, or `null` if it started none |
| a sequence's or group's own events and loop | `null`: a container starts no provider |
| a new attempt: `retry`, `resume`, a `proxy` or `prep` target, the next loop pass | `null` again until that attempt starts its own provider |

```mermaid
flowchart TD
    I["initialize<br/>agent_pid = null"] --> P{"preflight passes?"}
    P -->|no| B["blocked, then finalize<br/>agent_pid = null"]
    P -->|yes| S["start<br/>agent_pid = null"]
    S --> L{"provider spawned?"}
    L -->|no| X["failure, then finalize<br/>agent_pid = null"]
    L -->|yes| R["provider runs<br/>agent_pid = its process ID"]
    R -. "controlled launch not ready:<br/>fallback replaces it" .-> FB{"fallback spawned?"}
    FB -->|yes| R
    FB -->|no| X
    R --> T["success / failure / cancelled<br/>agent_pid = its process ID"]
    T --> F["finalize<br/>agent_pid = its process ID"]
    F --> G["loop gate and condition<br/>agent_pid = this pass's process ID"]
    X -. "retry / resume" .-> N["new attempt<br/>agent_pid = null"]
    T -. "retry / resume / proxy" .-> N
    G -. "next pass" .-> N
    N --> S
```

A new attempt re-enters at `start` (a `proxy` target first runs its own
`initialize`), and it never sees the process an earlier attempt or its caller
started. After a `prep` target returns, the caller reads its own value again,
and legs of a group running at the same time each read their own provider.
The value is a record of which process ran, not a sign that it is still
running. [Context Variables — Process IDs in `current`](../state-management/context-variables.md#process-ids-in-current)
covers the types, the fallback for arithmetic, and where the members do not
exist.

### `err` Fields

A failure handler reads the same classified occurrence that the command
reports and renders. Match its structured fields rather than its message.
See [Error Architecture](../error-architecture.md) for selection and transport.

| Field | Value |
| --- | --- |
| `err.code` | exact raisable code, such as `agent/plan-capped/weekly` |
| `err.type`, `err.subtype`, `err.kind` | classification segments; `kind` is absent for a two-segment code |
| `err.severity` | `error`, `warn`, `info` or `debug`, independent of the run verdict |
| `err.title`, `err.message` | prepared title and Markdown explanation |
| `err.at`, `err.retry_at` | UTC observation time and optional advised retry bound |
| `err.origin`, `err.disposition` | who can act and how the problem can resolve |
| `err.location` | proven file and optional one-based line, column and section |
| `err.trail`, `err.related` | always-present lists of run context and other relevant locations |
| `err.detail` | object checked against the selected template's closed detail declaration |
| `err.cause` | optional immediate classified cause with its own fields and no nested cause |

Unavailable optional values are omitted in data and read as `null` in an
expression. They are not fabricated from another occurrence. Narrow a detail
object by proving its code, or prove `type` and optionally `subtype`/`kind`
to access fields common to all reachable events. Narrow a cause separately.

```yaml
failure:
  - when: "err.code == 'agent/plan-capped/weekly'"
    warn: "Weekly limit: {{ err.message }}"
  - when: "err.type == 'agent' && err.subtype == 'plan-capped'"
    warn: "Account limit; retry no earlier than {{ err.retry_at }}"
  - when: "err.code == 'lifecycle/failed' && err.cause.code == 'shell/failed'"
    warn: "The command failed: {{ err.cause.message }}"
```

Use `err.disposition == 'transient'` or `err.disposition == 'throttled'`
for retry decisions. Match all provider timeouts with
`err.type == 'session' && err.subtype == 'timed-out'`; exact codes distinguish
`session/timed-out/wall-clock` and `session/timed-out/step-silence`.

#### Messages and compatibility

`err.message` is the prepared Markdown explanation, shared with machine
reports and human entries. Speech and notification channels decide how much
they display. For a short announcement, supply fixed text or `err.title`.
Never branch on message text.

The old `msg`, `category`, `variant`, boolean conveniences, `reset_at` and
`retry_after_ms` top-level fields are removed. `kind` now means the third
classification segment. Use `retry_at` for a usable absolute retry bound.
Internal diagnostic snapshots keep their persistence contract.

### `fm.err` Escape Hatch

A frontmatter property literally named `err` is reached through the `fm` namespace. In every event a bare `err` is the lifecycle global — the failure, `null`, or unavailable — so `fm.err` is the only way to read the property. The same holds for `timing` and `fm.timing`, `group` and `fm.group`, `loop` and `fm.loop` (the loop's configuration), and the fixed roots `ctx`, `env`, and `current` (`fm.ctx`, `fm.env`, `fm.current`). `doc` is not reserved: a property named `doc` is read as bare `doc`.

```yaml
err: "user-configured reason"
start:
  - stderr: "{{ fm.err }}"
```

## Loop Gate Concerns

The `loop` property carries both iteration controls (`while`/`until`, `action`/`actions`, `max`, and, on a document, `on_rate_limit`) and lifecycle concerns. The lifecycle concerns fire on every gate pass, the point at which the loop condition is checked, including the final pass that exits the loop.

A `loop:` block spells its lifecycle concerns in one of two ways, never both:

- **Loose verb keys** beside the iteration controls. They are read as one
  [dictionary bundle](#dictionary-bundles-and-canonical-order): canonical
  order, each verb at most once, one directive last, no `when`. A single loose
  verb may take its long form (`ensure_file: { file: review.txt }`), as a
  verb alone in any dictionary may.

  ```yaml
  loop:
    until: "loop.count >= 2"
    action: increment(counter)
    info: "gate after iteration {{ loop.count }}"
  ```

  This prints `gate after iteration 1` and then `gate after iteration 2`, and the loop stops after the second iteration.

- **`gate:`**, the loop's list. It accepts everything an event accepts, and is
  where a loop puts concerns that need an order or a guard.

  ```yaml
  loop:
    while: "fm.iteration < fm.max_iterations"
    action: increment(iteration)
    gate:
      - effect: "click"
      - when: "loop.is_first"
        then:
          - info: "first pass done"
      - info: "finished iteration {{ loop.count }}"
  ```

Mixing loose verb keys with `gate:` in one `loop:` block, and `when` at the
loop root, are both `LifecycleStackInvalidShape`; a guard belongs in `gate:`.
Unlike an event, `gate:` is never `null` or `{}`: both are
`LifecycleStackInvalidShape`, and `gate: []` is the explicit empty gate.
`action`/`actions` at the loop root are the iteration mutations, not lifecycle
grammar.

Loop execution runs `initialize` once at the start, then re-enters each iteration at `start` without re-running `initialize` or schema validation. Each later iteration composes the document kept at startup and checks the commands its own values produce against the approvals already given. `success`, `failure`, and `finalize` fire once per iteration. At the gate the lifecycle concerns run first, then the condition is evaluated, and the per-iteration mutations are applied only when the loop continues.

The condition is checked at the **end** of each iteration, against the state that iteration ran with. A loop therefore always runs at least once, and a counter counts one further than it reads: `while: "n < 2"` counting from `0` runs three times. To run zero times, `skip` from `initialize`. See [Looping — Iteration semantics](looping.md#iteration-semantics) for the full counting table.

The `loop:` block's lifecycle concerns read ordinary frontmatter and the `loop` values. Inside the gate these describe the iteration that just finished, the same values the `while`/`until` condition reads, so on the pass that ends the loop `loop.count` is the number of iterations that ran. `retry`, `resume`, and `proxy` in the gate fail with `LifecycleSetupPhaseRecoveryUnsupported`. A `break` in the gate ends the loop without evaluating the condition or applying the action, and a `prep` in the gate runs its target and returns to the next gate item; see [Looping — Breaking out of a loop](looping.md#breaking-out-of-a-loop).

## Examples

### Minimal: terminal status only

```yaml
---
start:
  - stderr: "Starting code review..."
success:
  - stderr: "Code review complete"
---
```

### TTS with sound effect

```yaml
---
start:
  - effect: "confirmation"
  - say: "Starting the deployment pipeline"
success:
  - effect: "crowd-applause"
  - say: "Deployment finished successfully"
failure:
  - say: "Deployment failed"
  - effect: "sad-trombone"
---
```

### Initialize and finalize

```yaml
---
initialize:
  - stderr: "Setting up workspace"
start:
  - stderr: "Running agent"
success:
  - stderr: "Agent finished"
finalize:
  - stderr: "Cleaning up"
---
```

### Branching on `err`

```yaml
---
failure:
  - when: "err.origin == 'author' || err.origin == 'caller'"
    then:
      - notify: "Composition failed"
    else:
      - notify: "The agent failed"
  - say: "Something went wrong"
---
```

### Interpolated actions

Action values interpolate `{{ … }}` spans; context values are read through `ctx.*` (a bare `agent` or `branch` is a document property, not context):

```yaml
---
start:
  - info: "running {{ ctx.agent }}"
  - shell: "git fetch origin {{ ctx.branch }}"
---
```

### `no_error` shell action

```yaml
---
start:
  - shell:
      command: "which optional-tool"
      no_error: true
  - info: "continuing"
---
```

### Loop lifecycle concerns

```yaml
---
iteration: 1
max_iterations: 3
loop:
  while: "iteration < max_iterations"
  actions:
    - increment(iteration)
  gate:
    - stderr: "loop gate"
    - info: "finished iteration {{loop.count}} of {{max_iterations}}"
---
```

This runs three times and reports `finished iteration 1 of 3`, then `2 of 3`, then `3 of 3`. The gate follows each iteration and asks its question of the iteration that just ran, so `<` is right here: with `<=` the gate after the third iteration would still say "continue" and a fourth would run. The message reads `loop.count`, which inside the `loop:` block is the count of the iteration that just finished (see [Loop Gate Concerns](#loop-gate-concerns)).

### Recover from a usage cap by switching providers

When a provider hits a usage cap or rate limit, the failure surfaces in the `failure` event with an agent classification such as `agent/rate-limited`, `agent/plan-capped`, `agent/plan-capped/5-hour`, `agent/plan-capped/weekly`, or `agent/out-of-credit`. Claudine classifies each provider's report, so the guard can match a shared code. There is no in-place "switch provider" action; instead `proxy` hands the same task off to a sibling prompt that pins a different agent.

```yaml
---
agent: claude
model: opus
prompt: "Implement the feature described in @spec.md"
failure:
  - when: "(err.type == 'agent' && (err.subtype == 'rate-limited' || err.subtype == 'plan-capped' || err.subtype == 'out-of-credit'))"
    then:
      - warn: "Claude usage cap reached — handing off to Codex"
      - proxy:
          target: "@prompts/feature-codex.md"
          with: { model: null }
---
```

`@prompts/feature-codex.md` is the same task with `agent: codex` in its frontmatter and no `model:`; `proxy` starts it fresh at its own `initialize`. The target inherits whatever it leaves unset from this document, and its own `agent: codex` beats the inherited `agent: claude`. The model is a separate key, though: without the `with:`, the target would inherit `model: opus` and launch Codex with a Claude model. `with: { model: null }` clears the model for this handoff, so Codex falls back to the environment (`CODEX_MODEL`, `MODEL`) or its configured default. A target that authors its own `model:` needs no `with:` at all. An invocation model setter (`model=…` on the command line) still applies to both providers. See [Flow Control Reference — Provider and model](flow-control-reference.md#provider-and-model). Matching `(err.type == 'agent' && (err.subtype == 'rate-limited' || err.subtype == 'plan-capped' || err.subtype == 'out-of-credit'))` catches every cap — rate limit, plan/usage quota, and billing stop. To react only to the *waitable* caps (rate limit and plan/usage quota, which auto-lift) and not a hard billing stop, match `err.disposition == 'throttled'` instead; to target one code, use `err.code == 'agent/rate-limited'`.

### Hand a router's state to its target

A `proxy` or `prep` target starts with its own frontmatter and inherits the source's current values wherever it leaves a key unset. The source does not have to name them. Given `router/route.md`:

```yaml
---
agent: claude
topic: auth
inputs:
  spec: ./spec.md          # an ordinary string here
initialize:
  - set: { stage: review }
  - prep: "../tasks/check.md"
  - proxy: "../tasks/review.md"
---
```

and `tasks/review.md`:

```yaml
---
$schema:
  inputs:
    spec: file(required)
    notes: file
inputs:
  notes: ./notes.md
---
Review {{ topic }} at {{ stage }}: {{ inputs.spec }} with {{ inputs.notes }}.
```

- **Inheritance.** `review.md` runs on Claude and reads `topic` as `auth`. It also reads `stage` as `review`: a `set` made earlier in the same event is part of the router's live state when the directive fires. `prep` hands `check.md` the same values; when it returns, the router continues with its own state, and nothing `check.md` wrote with `set` comes back.
- **One mapping, two suppliers.** `review.md` authors `inputs.notes` and inherits `inputs.spec`, so its `inputs` holds both leaves. Each file leaf resolves beside the document that supplied it: `inputs.spec` is `router/spec.md`, because the router wrote it, and `inputs.notes` is `tasks/notes.md`. It does not matter that the router typed `spec` as a plain string; the value keeps its supplier. A value the router had itself inherited would resolve beside the document that first wrote it.
- **Retained state.** The inherited values are captured once, when the `proxy` fires, and `review.md` keeps them for every read it makes: its first read, the reread after its own `initialize`, and every retry, resume, and loop iteration. Nothing is written to either file.
- **Retry.** If `review.md` retries with `retry: { with: { hint: … } }`, the hint applies to that attempt alone and is not part of what `review.md` passes on.
- **Chained handoff.** If `review.md` hands on to a third document without a `with:`, that document inherits `topic`, `stage`, and `inputs` in turn, beneath its own frontmatter. A value the router passed in `with:` would arrive there as an ordinary inherited value, not an explicit one.

To keep a value with the router, mark it `isolated` in the router's `$schema`; to make a value beat the target's own, name it in `with:`. See [Flow Control Reference — What a called document receives](flow-control-reference.md#what-a-called-document-receives).

### Catch a `prep` target that cannot launch

A `prep` target chooses its provider like any document: its own `agent` and `model`, else the caller's, else the fallbacks and environment. When that still leaves no usable provider or model, the call fails with the target's own code, `agent/missing`, and the caller's `failure` event can match it. `err.detail.reason` says which part was missing: `no_agent` or `model_required`.

```yaml
---
agent: claude
start:
  - prep: "@prompts/_tools/summarize.md"   # authors agent: opencode, which needs a model
failure:
  - when: "err.code == 'agent/missing' && err.detail.reason == 'model_required'"
    then:
      - warn: "{{ err.detail.provider }} needs a model; set one of {{ err.detail.env_vars }}"
  - when: "err.code == 'agent/missing'"
    then:
      - warn: "the summary helper has no provider to run on"
---
Summarize the change.
```

The caller has no `model:` to pass down, so unless the environment names one (`OPENCODE_MODEL`, `MODEL`), the OpenCode target has none and fails before it launches. Inspect `err.trail` to see the `prep` call that wrapped it; see [Flow Control — `prep`](flow-control.md#prep).

### Verify an artifact on success, then retry once from `finalize`

`success` can double-check that the agent actually produced what it claimed. Raising `error` there converts the outcome to failure and routes through the `failure` event **before** `finalize`. Because `finalize` is the optional-error terminal event, it carries that `err` and can recover from it — so the verification lives in `success` and the single retry lives in `finalize`.

```yaml
---
prompt: "Generate the release notes and write them to @output/RELEASE.md"
success:
  # The agentic loop returned cleanly — confirm the file really exists.
  - when: "!file_exists('@output/RELEASE.md')"
    error: "agent reported success but @output/RELEASE.md was never written"
finalize:
  # `finalize` carries `err` after the success-side downgrade. Retry the
  # whole run exactly once; the retried attempt re-enters at `start`.
  - when: "err"
    then:
      - warn: "release notes missing; retrying once"
      - retry: 1
---
```

On the retried attempt the agent runs again and `success` re-verifies the file. With `retry: 1` the budget allows exactly one extra attempt; if the file is still missing after it, `finalize` carries `err` once more, the retry budget is spent, and the run ends in failure. The `warn` sits before `retry` in the same body because the directive ends the event.

To tell the retried attempt why it is running, pass a value with `retry`'s `with` overlay. It is visible to that one attempt only, as a frontmatter property, and is never written to disk:

```yaml
---
prompt: "Generate the release notes and write them to @output/RELEASE.md. {{ reason }}"
reason: ""
finalize:
  - when: "err"
    then:
      - retry:
          max_attempts: 1
          with:
            reason: "The previous attempt failed: {{ err.message }}"
---
```

See [Flow Control Reference — Passing values with `with:`](flow-control-reference.md#passing-values-with-with).

### Verify a phase on disk before advancing

A provider can exit with status 0 without finishing its work. When a loop
should advance only on finished work, have the agent write a result into a
file, and check that result in `success` before you advance anything.
`success` runs after the provider exits, so an `error` there sends the pass to
`failure` instead, and the loop stops.

```yaml
---
log: notes/log.md
start:
  # A result left by an earlier pass must not count for this one.
  - when: "frontmatter(log, 'phase-result')"
    then:
      - delete_frontmatter: ["{{log}}", "phase-result"]
success:
  - set: { recorded: "{{ frontmatter(log, 'phase-result') || null }}" }
  - when: "!recorded || recorded.phase != phase"
    then:
      - error: "phase {{phase}} ended without recording its result in {{log}}"
  - when: "recorded.status != 'complete'"
    then:
      - error: "phase {{phase}} is {{recorded.status}}: {{recorded.reason}}"
  - set_frontmatter: ["{{plan}}", "phase", "{{phase + 1}}"]
loop:
  until: "phase >= total-phases"
  action: "increment(phase)"
---
```

For Goose, Claudine sends large headless prompts through Goose's standard
input to keep the launch within Windows' command-line limit.
[Goose task guide](https://goose-docs.ai/docs/guides/running-tasks/#with-stdin)

### Resume after a timeout

Both the wall-clock `timeout` and the step-silence `step_timeout` surface in the `failure` event under the locked `timeout.*` codes — `session/timed-out/wall-clock` and `session/timed-out/silence`. `resume` continues the **same** agent session — context intact — with a follow-up message, which is usually better than `retry` for a timeout (retry re-runs the invocation from scratch).

```yaml
---
prompt: "Refactor @src/engine.rs and make the test suite pass"
timeout: 20m
step_timeout: 5m
failure:
  - when: "err.type == 'session' && err.subtype == 'timed-out'"
    resume: "You were stopped by a timeout. Continue from where you left off and finish the task."
---
```

`err.type == 'session' && err.subtype == 'timed-out'` matches both kinds; to distinguish them, match `err.code == 'session/timed-out/wall-clock'` or `err.code == 'session/timed-out/silence'`.

`failure` is the natural home for this recovery, but it is not the only legal one: `resume` is valid in every event except `cancelled`, and needs only a live provider session (pre-launch it surfaces `ResumeWithoutSession`). A `success` event can resume the agent just as well when the run finished cleanly but left something undone. `resume` defaults to a single attempt (`max_attempts: 1`), and its short-form value binds to the required `message` parameter.

## Sound Effects

The `effect` verb accepts a kebab-case name from the built-in catalog. Names are matched after stripping hyphens and lowercasing. A literal name is checked when the document is parsed (`LifecycleUnknownEffect`); a name built with `{{ … }}` is checked when the action runs.

- see [sound effects](../sound-effects.md) for an enumeration of sound effects

## State Machine

Claudine drives Darkmatter's `LifecycleRunGuard` (`darkmatter::lifecycle::run_guard`) to enforce correct state transitions and guarantee terminal signals are emitted. The signals below use Claudine's event names.

### Signal States

| Signal | Terminal Status | stderr Style |
|--------|----------------|--------------|
| `Initialize` | Non-terminal | Info |
| `Start` | Non-terminal | Info |
| `Success` | Terminal | Success |
| `Blocked` | Terminal | Error |
| `Failure` | Terminal | Error |
| `Finalize` | Non-terminal | Info |
| `Loop` | Non-terminal | Info |

### Drop Safety-Net

If `start` is emitted but no terminal signal (`success`, `blocked`, `failure`) is emitted before the guard drops, a terminal signal is automatically fired:

| `start` emitted? | Provider launched? | Drop emits |
|------------------|-------------------|------------|
| No | — | Nothing |
| Yes | No | `Blocked` |
| Yes | Yes | `Failure` |

This ensures compositions that panic or exit unexpectedly still report a terminal lifecycle signal. The safety net has no evaluation context, so it emits only the event's root-level, unguarded `stderr`, `message`, `notify`, `say`/`speak`, and `effect` actions whose text holds no `{{ … }}` span, in list order (a root dictionary's canonical order). Guarded items, templated text, `shell`, and every other verb are skipped rather than emitted unevaluated.

### Explicit Control

Code using the guard can:

- Call `emit_initialize_once()` to emit `initialize` (idempotent; fires exactly once across a loop run)
- Call `emit_start_once()` to emit `start` (idempotent)
- Call `mark_provider_launched()` after the provider child spawns
- Call `emit_terminal(signal)` to emit a terminal signal and suppress the drop safety-net
- Call `emit_blocked_or_failure()` to emit `Blocked` (pre-launch) or `Failure` (post-launch)
- Call `emit_finalize_once()` to emit `finalize` once after a terminal signal
- Call `reset_for_next_iteration()` to reset per-iteration state for the next loop iteration
- Call `admit_recovery_cancellation()` when the run is cancelled while a `retry` or `resume` waits: it lets `cancelled` take the already-taken terminal slot once in that iteration, while `start` keeps shells unlocked and a `finalize` that already ran stays closed
- Call `defuse()` to suppress the drop safety-net without emitting anything

## Validation

Claudine validates lifecycle frontmatter when the document is prepared, before
any event fires. Every error names the authored path of the offending node,
for example `failure[0].else[1].shell.command`. Claudine's
[schemas](../schemas.md) catch many of the same mistakes earlier, in the editor
and in the launch verdict. They type every stack at every conditional depth
but set no depth limit, and some rules are the parser's alone (see
[What only the parser checks](../schemas.md#what-only-the-parser-checks));
the parser below is the authority. The most common errors:

| Error | Cause |
|-------|-------|
| `RemovedGrammar` | An [old spelling](#removed-spellings), such as `stack:`, `- action:`, `say_first`, or a `_loop_*` read |
| `LifecycleStackInvalidShape` | A malformed event, item, or body: wrong type, empty explicit `then`/`else`, orphan `then`/`else`, a sixth nesting level, a misplaced `no_error`, long form in a several-verb bundle, `when` in a root dictionary or at the `loop:` root, loose loop verbs beside `gate:` |
| `LifecycleUnknownVerb` | A key that is not a verb (`- sya: "hi"`), or a call to one (`- sya('hi')`); suggests a spelling when one is close |
| `LifecycleCall` | An [action written as a call](#actions-written-as-calls) that does not parse (`expression/malformed`), is not one call (`lifecycle/invalid-value/call-shape`), has missing, extra, or mistyped arguments (`expression/arguments/missing`, `too-many`, `invalid-type`), or names a `set` property it computes (`lifecycle/invalid-value/set-destination`); at pre-flight, a `shell` call that reads a value it cannot have yet (`lifecycle/not-allowed/shell-call`) |
| `LifecycleActionInvalidLongForm` | An unknown or ill-typed long-form parameter (`shell: { command: "x", cwd: "/tmp" }`), or an operand whose `{{ … }}` span does not parse, whole value or inside mixed text (`info: "status {{ fm. }}"` names `start[0].info.text`) |
| `LifecycleActionOrder` | An action follows an unconditional directive in the same list |
| `LifecycleMultipleLifecycleActions` | Two directives in one bundle |
| `LifecycleSayConflict` | `say` and `speak` in one dictionary |
| `LifecycleUnknownEffect` | A literal `effect` name not in the compiled catalog |
| `LifecycleActionPlacement` | `skip` outside `initialize`, a shell in `initialize`, or a forbidden flow directive in `cancelled` (any branch) |
| `LifecycleRenamedEvent` | A `composed:` or `failed:` key: Darkmatter's names for the events Claudine calls `start` and `blocked`. The error names the key to write instead |
| `LifecycleWithUnsupported` | `with` on a verb other than `proxy`, `retry`, and `prep` |
| `LifecycleNestedSpanInLiteral`, `LifecycleErrNotAvailable` | Described below |

```yaml
start:
  - say: "Starting"
    speak: "Also starting"   # ERROR: LifecycleSayConflict
```

### `LifecycleNestedSpanInLiteral`

A single-pass lifecycle value nests a `{{ … }}` span inside a quoted string literal (see [Braces inside a quoted literal are inert](#braces-inside-a-quoted-literal-are-inert)). `validate_no_nested_spans_in_literals` checks every communication value, `loop.while`/`loop.until`, every `when` predicate in every branch, and every whole-value action operand and `proxy`/`retry` `with` value. The walk follows `LifecycleSignal` order and reports the first defect. It runs in shared preparation right after the lifecycle parses, so direct and inline compose, `--dry-run`, a proxy target, a `retry`/`resume` re-entry, and a loop seed are all refused before any provider starts. A loop's lifecycle is fixed when its seed is prepared, so lifecycle edits made during the loop never run. `sequence` also pre-scans every statically resolved `prompt:` document right after building its preflight graph, before shell approval, so a defect in a later step stops the run before step one starts. A step reference that preflight cannot resolve is checked when that step prepares.

The error names the property, the offending literal, and the nested span. It also prints a mechanical `+` rewrite (Darkmatter's `lint_expression` suggestion, shown without its `{{ }}` wrapper or YAML quoting) and points to `{{{ … }}}` for intentional braces. The rewrite is omitted when it cannot be proven equivalent, for example when the nested span does not itself parse.

Before (the 2026-09-13 incident):

```yaml
success:
  - say: |-
      {{
      ctx.area
          ? "The review of the draft specification file in {{ctx.area}} has completed"
          : "The review of the draft specification file in the {{ctx.repo_name}} repo has completed"
      }}
```

After:

```yaml
success:
  - say: |-
      {{
      ctx.area
          ? "The review of the draft specification file in " + ctx.area + " has completed"
          : "The review of the draft specification file in the " + ctx.repo + " repo has completed"
      }}
```

A text value such as `message: "review {{ fm.iteration }} passed"` is not affected. That string is not an expression literal; Claudine interpolates it as template text.

### Template text in a value is data, not an error

Some values only hold template syntax at event time: a frontmatter value a `set_frontmatter` stored, a file an agent wrote, or the output of a `{{{ … }}}` escape. The authored text of a lifecycle action is scanned **once**; whatever its spans insert is data and is delivered exactly as written. It is never refused and never expanded a second time.

```yaml
# log.md, written by the agent:  message_to_agent: "see {{ title }}"
success:
  - info: "agent says: {{ frontmatter('log.md', 'message_to_agent') }}"
# prints: agent says: see {{ title }}
```

The same holds for a `set:` value, a `proxy`/`retry` `with:` value, a side-effect argument, and a shell command: a pre-flight-resolved command runs its approved bytes as they stand. The one exception is a `with:` value for a lifecycle key (see [Passing values with `with:`](flow-control-reference.md#passing-values-with-with)).

What is still checked is the syntax **you** wrote. Every `{{ … }}` span in an authored lifecycle string is evaluated when its action runs, and a malformed expression or an unknown function fails the event before that action dispatches, whether the span is the whole value or sits inside other text. An absent document property is not a failure: it is `null`. The check never looks inside what a span returned, so an agent's words cannot trip it:

| Value | Result |
|-------|--------|
| `info: "{{ spec_fil }}"` (absent property) | prints an empty line |
| `info: "done: {{ spec_fil }}"` (absent property in text) | prints `done: ` |
| `info: "{{ 1 + }}"` (malformed) | fails before dispatch |
| `info: "{{ note }}"` where `note` is `see {{ title }}` | prints `see {{ title }}` |

Ordinary frontmatter and the body, which compose before the run, keep Darkmatter's rules: an unresolved whole value is an error, while an unresolved span in mixed text leaves the span in place with a warning. See [Whole-Value Frontmatter Expansion Is Executable State](../composition.md#whole-value-frontmatter-expansion-is-executable-state).

#### Frontmatter an action writes is data

`set_frontmatter`, `merge_frontmatter`, `append_frontmatter`, and `prepend_frontmatter` write the **result** of evaluating their value, so what lands in the file is data. A string that contains `{{` or `$(` is stored as a literal token and reads back on the next run as the same text, never as a template:

```yaml
success:
  - set_frontmatter: ["state.md", "last_note", "{{ frontmatter('log.md', 'message_to_agent') }}"]
```

This also means these effects cannot write a template into a file. An authored `{{{ title }}}` writes the text `{{ title }}` as data, and the next run shows those braces instead of the title. To give a file a template, author it in that file. The token format, and how to edit one by hand, are described in [Values an Agent Writes](../frontmatter-properties.md#values-an-agent-writes); [Side Effects](../state-management/side-effects.md) covers the verbs.

### `LifecycleErrNotAvailable`

`err` is read in an event that never carries an error (`initialize`, `start`, `success`, `loop`). Darkmatter's passive validation checks every `{{ … }}` span in every action and every `when:` expression against the event's declared globals — every branch, without evaluating anything — and the document fails preparation before any event runs. The typed Darkmatter error is the diagnostic's source. `timing` and `current` are readable in every event; `fm.err` reads the document.

```yaml
start:
  - stderr: "{{ err.code }}"  # ERROR: err not available in start
```

## Non-Object Frontmatter

If the frontmatter is not an object (e.g., a bare string or list), lifecycle parsing returns an empty configuration: no event has any action.

## Integration Notes

- **TTS**: Uses the global TTS configuration from `~/.claudine/config.yaml` (voice, rate, provider). If no TTS settings are configured, uses system defaults.
- **Messaging**: Requires a configured messaging route. See [Configuring Actions](../configuring-actions.md).
- **Desktop notifications**: Zero-config. Emitted via `notify` independently of messaging routes. Failures are non-fatal.
- **stderr/info/warn**: Rendered as styled status badges using the terminal's capability detection (circular theme with color-coded state).
- **Audio handoff**: `say`/`speak` and `effect` durably reserve/publish to
  Playa's private per-user spool, in list order, and return without waiting
  for synthesis or playback. The global scheduler plays lifecycle, hook,
  `so-you-say`, and Playa jobs in strict sequence without overlap, and the
  queued jobs outlive the `claudine` process that published them.
- **Audio delivery**: Native-first where the participating executable enables
  Playa's native backend, with capability-ranked host fallback. Delivery is
  best-effort after handoff and at-most-once after playback starts. A handoff
  failure emits one warning and does not fall back to blocking playback.
- **stdout**: The lone lifecycle channel that writes to stdout (all others target stderr, messaging, or desktop notifications). Because stdout is otherwise reserved for pipeable command output, lifecycle `stdout` text interleaves with the composed/provider output on that stream — opt in deliberately when a pipeline (`claudine compose <file> | other-tool`) should see the text.

## Related Topics

- [Composition](../composition.md) — the composition pipeline and loop behavior
- [Configuring Actions](../configuring-actions.md) — messaging routes and action configuration
- [Non-Interactive Sessions](../non-interactive-sessions.md) — stderr rendering and terminal output


## Sequence and group containers

Sequences and groups use the same event order as documents: initialize,
preparation, start, a terminal event, then finalize. The root sequence
initializes before static preflight. Nested sources are reread before start for
their events and group `variables`; the children preflight discovered run
unchanged ([Sequences](sequences.md#phase-2--just-in-time-composition)).
Preparation errors run blocked and finalize with shell execution disabled.
A body-only sequence step composes its source body without running the source
lifecycle again.

A container's events read the same frontmatter its children do. A referenced
sequence document's events read that document's own properties, under the
invocation's `--set` values and runtime writes, exactly as when it runs
directly, with the state its caller passed down filling the keys it leaves
unset; inline containers and groups read the frontmatter of the document
that authored them ([Sequences](sequences.md#what-a-referenced-sequence-reads)).

```mermaid
stateDiagram-v2
    [*] --> initialize
    initialize --> skipped: skip
    initialize --> preparation
    preparation --> blocked: fails
    preparation --> start: passes
    start --> children
    children --> success: successful outcome
    children --> failure: unhandled failure
    children --> cancelled: descendants settle after cancellation
    failure --> preparation: accepted retry; no finalize
    success --> finalize
    blocked --> finalize
    failure --> finalize: no recovery
    cancelled --> finalize
    finalize --> [*]: publish only on success
    skipped --> [*]: no finalize
```

A failed action in any of a container's events fails the container (its
`loop:` gate excepted: there it warns and the loop continues, as for a
document). The failure is reported once: a nested container's by the step
that ran it, the root sequence's own as `sequence failed: …`. When a
`failure` or `finalize` action fails after a child already failed, both
failures are reported, and the child's is not repeated.

```text
⤫ step 1/1 failed

■ Error: File Operation Is Not Allowed: /work/other/a.md (system/file/not-allowed)
┃
┃ `/work/other/a.md` is outside the folder this run may change
┃ (`/work/project`), so nothing was written. Name a file inside that folder.

■ Error: File Operation Is Not Allowed: /work/other/b.md (system/file/not-allowed)
┃
┃ `/work/other/b.md` is outside the folder this run may change
┃ (`/work/project`), so nothing was written. Name a file inside that folder.
```

A `proxy` transfers the container's place to a target without any remaining
source events. A `retry` in `finalize` does not re-enter that finalization;
it starts a new attempt. Recovery is prohibited after cancellation.


Container retry starts another attempt without repeating initialize or running
the abandoned attempt's finalize. Without `loop:`, it clears child results and
retains runtime writes. With `loop:`, it restores outputs and runtime writes to
the current pass's entry, preserving earlier passes. Evaluated `retry.with`
values apply afterward in both cases. A container has no provider session, so
resume raises the no-session error. Proxy transfers its place to the target
without finalizing the source. Results publish after finalize succeeds. See
[Sequences](sequences.md#container-lifecycle-and-recovery) for examples, result
shapes, and failure propagation.
