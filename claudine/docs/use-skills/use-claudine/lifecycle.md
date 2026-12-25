# Lifecycle events

A prompt document's frontmatter can react to its own run. The grammar and
engine are Darkmatter's. Claudine hosts them with its own event names:
Darkmatter's `composed`/`failed` are called `start`/`blocked` here, and
writing `composed:` or `failed:` is an error. Claudine also adds `success`,
`failure`, and `loop`.

```text
initialize → pre-flight → start → agent runs → result check → success | failure → finalize → loop gate
                 └─ pre-flight fails → blocked → finalize          Ctrl-C → cancelled → finalize
```

| Event | Fires | Shell? |
|---|---|---|
| `initialize` | once per document, before pre-flight and schema validation (its effects stand even if the schema then refuses the document); not repeated on retry or resume | **never** (rejected even in a branch that can't run) |
| `start` | pre-flight passed, just before launch | yes |
| `success` | the agent finished and the result check passed (inline-compose: the body changed; the schema validates) | yes |
| `failure` | the agent failed or the result check failed | yes |
| `blocked` | preparation failed before launch; no recovery possible | only if reached after `start` |
| `cancelled` | Ctrl-C, or a sibling failed in a `fail_fast` group (cleanup only; `stop` is its only directive) | yes, after `start` |
| `finalize` | once per run, after the outcome event; not after `skip`, `proxy`, or an attempt that retry abandons | yes, after `start` |

## Writing an event

**A list runs in the order written:**

```yaml
start:
  - say: "Starting the build"
  - effect: small-group-cheer
  - shell: "git fetch --quiet"
  - when: "fm.target == 'production'"
    then:
      - error: "refusing to run against production"
    else:
      - set_frontmatter: ["state.md", "status", "running"]
```

**A dictionary runs in a fixed order, whatever order you type:**
1. `set`;
2. communication (`stdout`, `stderr`, `info`, `warn`, `success`,
   `message`, `notify`, `effect`, `say`);
3. `shell`;
4. other verbs, alphabetically;
5. the directive, last.

```yaml
failure:
  notify: "Review failed: {{ err.message }}"
  effect: cartoon-cry
```

- **Values.** In a mapping every value is text. Use `{{{ … }}}` to
  interpolate. For literal braces, use a triple-brace literal (three braces
  on each side):

  ```yaml
  note: "{{{ name }}}"   # the text {{ name }}, never evaluated
  ```

  Only `when`, `while`, `until`, and a call's arguments (below) are
  evaluated as expressions.
- **Conditionals.** `when`/`then`/`else` nest up to five levels. There's no
  `elif`, and `then: []` is an error.
- **Directives.** The first directive that runs ends the whole event (`prep`
  is the exception: it returns). An unconditional directive must be the
  last item in its list.
- **Errors.** `no_error: true` on an action ignores that action's failure.
  It doesn't cover expression errors. Flags (`no_error`, and `edit`'s
  `create_new` and `gui`) take a boolean or Boolean-like text such as
  `"yes"`, never a number or a template; `null` is the same as leaving the
  flag out. `no_error` is refused beside `then`/`else` and on `set`.

### Actions written as calls

An action can also be one call, in the notation
`claudine context --side-effects` prints:

```yaml
spec: ./review.md
initialize:
  - set_frontmatter(spec, 'open-rulings', [])        # writes a real empty array
  - "merge_frontmatter(spec, {status: 'ready'})"      # `: ` inside: quote the whole YAML value
start:
  - say('Reviewing ' + fm.title)
  - set('count', count + 1)                          # each set call is its own write
  - shell('echo ' + ctx.current_package_area)        # bytes fixed at pre-flight
  - proxy('./next.md')                               # `with` needs the long form
finalize: info('done')                               # one call can be a whole event
```

- **Arguments are expressions**, evaluated once when the action runs, typed
  (`[]` is an array, `{…}` an object), and never interpolated:
  `say('$(whoami)')` says that text. Quote string arguments:
  `say(All done)` is `expression/malformed`; write `say('All done')`.
- **Where.** A list item (also inside `then:`/`else:` lists) or a whole
  stack root: an event, a loop `gate:`, a sequence's or group's events.
  Never a whole `then:`/`else:` value, never beside `when:`, never a
  sequence `side_effect:` task (it keeps `side_effect: { verb: … }`). At a
  root write `stop()`, not `stop`.
- **Positional only.** `no_error`, `shell`'s `on_error`, `edit`'s
  `create_new`/`gui`, `proxy`/`prep`'s `with`, `retry`'s `delay`/`backoff`/`with`,
  `resume`'s `max_attempts`/`delay`/`backoff`, and `break`'s `code` need the
  long form. An extra argument is `expression/arguments/too-many` with
  `err.detail.mapping_options` naming them.
- **`set('name', value)`** needs a quoted name (`set(key, 1)` is
  `lifecycle/invalid-value/set-destination`). Two `set` calls see each
  other's writes; one `set:` mapping computes all its values from the state
  before it.
- **`shell(…)`** is resolved once at pre-flight and runs those bytes; only a
  byte approval (`exact`, `prefix`, or approving the command) covers it, never
  a `template` rule. A value with none at approval (`seq.index`, `err`, or one
  only a `when:` proves present) is refused before launch with
  `lifecycle/not-allowed/shell-call`; write `shell: "echo {{{ seq.index }}}"`,
  approved by shape.
- **Checked before launch, both branches.** Malformed calls, a non-call
  expression (`lifecycle/invalid-value/call-shape`), an unknown verb
  (`lifecycle/unknown`), wrong arguments, and a computed `set` name stop the
  document before any event; its own handlers never see them, but a `prep`
  caller's `failure` does, under the target's code. A call that passes runs
  like its mapping and fails with the same codes.

Full rules: `claudine/docs/topics/flow-control/lifecycle.md#actions-written-as-calls`.

## Actions

**Communication.** Each takes one text value; the long form is
`{text: …}`.

| Verb | Does |
|---|---|
| `say` / `speak` | text-to-speech; queued in list order, so put `effect` first to hear it first |
| `effect` | play a sound from the built-in library |
| `message` | send through your configured chat route (Discord, Slack, …) |
| `notify` | desktop notification |
| `stdout` | the only action that writes to stdout |
| `stderr`, `info`, `warn`, `success` | lines on stderr: `stderr` is plain, the others are styled status lines |

**Side effects:**

| Verb | Does |
|---|---|
| `shell: "cmd"` or `{command, on_error, no_error}` | run a command; a non-zero exit is a failure |
| `set: {key: value}` | change runtime state (in memory only). `set: {sha: "$(git rev-parse HEAD)"}` captures a command's output |
| `set_frontmatter`, `merge_frontmatter`, `delete_frontmatter`, `increment_frontmatter`, `decrement_frontmatter`, `append_frontmatter`, `prepend_frontmatter` | edit a file's frontmatter: `set_frontmatter: ["s.md", "status", "done"]` |
| `ensure_file`, `ensure_dir`, `append_line`, `append_jsonl`, `http_post` | file and HTTP effects (a short-form array of arguments) |
| `edit: path` or `{file, create_new, gui}` | open the file in your editor and wait for it to close, then continue; a missing file is created (`create_new: true` refuses an existing one), `gui` picks a graphical or terminal editor; a number target such as `edit: 5` names the file `5` |

`claudine context --side-effects` lists every verb and its arguments
(`edit` is a lifecycle action, not a catalog verb, so it is not listed).

File actions (`edit`, the frontmatter writers, `ensure_file`, `ensure_dir`,
`append_line`, `append_jsonl`) write only inside the working tree Claudine
was launched in (the repository or worktree top level, or the launch
directory outside a repository), fixed for the whole run. A repository at
the launch directory that cannot be read (a corrupt `.git/config`) stops
`compose`, `inline-compose`, and `sequence` with an error before any
lifecycle action runs. A relative path
resolves like a read from the document that wrote the action: an existing
file is the one a read finds, a missing one is created beside that document
(a referenced sequence or group file is its own document). A shared prompt
outside your project therefore writes into it through an absolute path such
as `{{{ ctx.cwd }}}/notes.md`, never beside itself; a target outside the
boundary, through a symlink too, is refused before anything is created.

`edit` never picks an editor that cannot wait. A terminal editor needs a real terminal, so it fails
without one and in a parallel group member, which may run only a GUI
editor. No timeout closes an open editor; Ctrl-C or a failing sibling
does.

A `shell` command runs on Claudine's terminal, so it may prompt
(`start: [shell: "just commit"]`). On macOS and Linux, while Claudine is the
terminal's foreground job, the command holds the terminal until it exits:

- it reads the keyboard, and a Ctrl-C you type goes to it, not to Claudine;
- if it ends from that Ctrl-C (killed by `SIGINT`, or a shell exiting 130),
  the run is cancelled: the next `start` or `loop` action does not run, even
  with `no_error`, and `cancelled` and `finalize` run;
- a command that ignores Ctrl-C keeps the terminal; `kill -INT <claudine pid>`
  cancels the run from outside;
- only one command may hold the terminal at a time in one Claudine process;
  a second fails before it starts.

Without the foreground (a background job, CI, no terminal) nothing is handed
over and 130 is an ordinary exit code. Either way, background processes a
command leaves running are stopped when it finishes.

**Flow control:**

| Directive | Does |
|---|---|
| `stop` | end this event and keep the outcome |
| `skip` | `initialize` only: don't run the document at all (no `finalize`) |
| `error: "reason"` | fail the run; in `success`, this turns the outcome into failure |
| `retry: N` or `{max_attempts, delay, backoff: fixed\|exponential, with: {…}}` | start a fresh session (default 1 extra attempt); on a document, `with` overrides values for that attempt only (setters still win, and it is not passed to a `proxy` or `prep` target); on a sequence or group it writes the container's state |
| `resume: "msg"` or `{message, max_attempts, delay, backoff: fixed\|exponential}` | continue the **same** session with a follow-up message, under the launch settings it opened with (a `--yolo` bypass stays a bypass). Example: "you didn't set `ready` in the frontmatter" |
| `proxy: target` or `{target, with}` | hand the run off to another document; its `finalize` is skipped; at most 16 hops |
| `prep: target` or `{target, with, no_error}` | run another document or sequence to completion, then continue with the next action; you get its file changes, not its variables |
| `break: "reason"` or `{reason, code}` | end the nearest loop; `code` is the exit status when it ends the top-level loop |
| `defer` | **planned**: parsed, but fails as not implemented |

`blocked` and the loop gate refuse `retry` and `proxy`, and `resume` needs a
live session.

**Waiting before the next attempt.** `delay` is a positive number and a unit:
`s`/`sec`/`seconds`, `m`/`min`/`minutes`, or `h`/`hr`/`hours`, so `"30s"`,
`"2m"`, and `"2 min"` work. Omit it to continue at once.
`backoff: exponential` doubles the wait each time: for `retry`, per retry of the
document; for `resume`, per resume of one session (`delay: "2s"` waits 2,
4, then 8 seconds), and a `retry` resets that to the base `delay`. Anything
else, such as `"2 mins"` or `"0s"`, is `lifecycle/invalid-value/duration`
(`detail.property`, `detail.event`): a literal stops the document before it
launches (`--dry-run` reports it), a `{{{ … }}}` value fails when its handler
runs, and neither starts an attempt or spends budget. In a prompt
document the order is: check the budget and the session (no wait when it
cannot run), wait, re-read the document, run `start`, launch. Ctrl-C during
that wait ends it and starts nothing new: `cancelled` runs once, `finalize`
runs unless it already ran, and the command exits 130. A sequence or group
`retry` sleeps through its `delay`: Ctrl-C takes effect only when the wait
ends, then starts no attempt and exits 130.

**What a `proxy` or `prep` target receives.** The source's live state as it
stands when the directive fires, including its `set` writes; omitting
`with:` is the same as `with: {}`. The target's own frontmatter wins over
that state, a `with:` entry wins over the target's, and a command-line
setter wins over everything
([composition.md](composition.md#what-a-called-document-receives)). The
values are handed in memory: neither file changes, and a `prep` target's
own writes stay with it. A file the source already selected reaches the
target as that file: run from `/work/repo` as `spec=sub/mod.md`, a target in
`docs/` reads `{{{ spec }}}` as `sub/mod.md`, and `{{{ absolute(spec) }}}`
and `::file {{{ spec }}}` there open `/work/repo/sub/mod.md` even when
`docs/sub/mod.md` exists. A target's `agent` wins over the source's, but
the source's `model` still fills a target that writes none, so a failover
target on another provider should write its own `model`, or the router
clears it:

```yaml
failure:
  - when: "err.code == 'agent/rate-limited'"
    then:
      - proxy:
          target: ./review-codex.md   # writes `agent: codex`
          with: { model: null }       # don't hand Claude's model to Codex
```

A run-control key such as `timeout` is isolated, so it reaches the target
only when the target writes it or the router names it in `with:`. `yolo` is
not isolated: a router's `yolo: true` reaches a target that does not write
its own, and it requests the provider's bypass only, never shell approval.

## What an event can read

| Name | Where | Holds |
|---|---|---|
| `err` | `blocked`, `failure`, `cancelled`, `finalize` (`null` on success) | `code` (e.g. `agent/rate-limited`, `session/timed-out/wall-clock`), `message`, `type`, `subtype`, optional `kind`, `app` (always `claudine` here), `disposition`, optional `retry_at`, `location`, `trail`, `related`, typed `detail.*`, and optional `cause.*` |
| `timing` | every event | `document_ms`, `total_ms`, `step_ms` |
| `current` | every event | live `ctx` values, plus `claudine_pid` and `agent_pid` (below) |
| `seq` | every event | sequence position and `seq.outputs` |
| `loop` | inside a loop | `count` (from 1), `is_first`, `is_last`, `last_output`, `last_exit_code` |
| `group` | inside a group | `legs`, `succeeded`, `failed`, `cancelled` |

Plus everything a document can read: frontmatter, `fm.*`, `ctx.*`, and
`env.*`. Reading `err` in `initialize`, `start`, or `success` is rejected
when the document is parsed. Shell commands, including a `set` value's
`$( … )`, can't read `err`, `timing`, or `current`.

### Process IDs: `current.claudine_pid` and `current.agent_pid`

- `current.claudine_pid`: the Claudine process running the workflow, in
  every event; never `null`, and never taken from `CLAUDINE_PID` in the
  environment.
- `current.agent_pid`: the agent (provider) process **this attempt**
  started. `null` in `initialize`, `start`, `blocked` (which fires only
  before launch), a sequence's or group's own events, and the composed body
  or a `--dry-run` preview. After the agent starts it is set through
  `success`, `failure`, `cancelled`, `finalize`, and the loop gate and
  condition, even after the agent exited (it records which process ran; it
  may be gone, and its ID reused).
- The event name does not say whether an agent started: a `failure` (and
  its `finalize`) after a spawn that failed reads `null`. So does one after
  a controlled launch (Pi RPC, Codex app-server) that never became ready and
  whose fallback could not start; that run ends in `failure`, not
  `blocked`. A fallback that starts publishes its own ID. Test
  `current.agent_pid != null`, not the event.
- Every new attempt (`retry`, `resume`, a `proxy` or `prep` target, the next
  loop pass) starts at `null` and never sees an earlier attempt's agent.
- Only Claudine has these members: not `md`, not `ctx`, not
  `claudine context`. There is no `AGENT_PID` variable.

Guard with `when:`, and give `agent_pid` a fallback wherever a number is
required: a guard does not narrow its type.

```yaml
finalize:
  - when: "current.agent_pid != null"
    then:
      - append_line: ["runs.log", "claudine {{ current.claudine_pid }} ran agent {{ current.agent_pid }}"]
      - info: "larger PID: {{ max(current.agent_pid || 0, current.claudine_pid) }}"
loop:
  until: "current.agent_pid != null && loop.count >= 2"
```

`claudine errors` lists every `err.code`.

`err.message` is the prepared Markdown explanation shared with reports: the
explanation and the fix as prose, without the source lines a terminal entry
may show under its location. It
is never shortened, so it can be long. To announce a failure briefly, write a
fixed message or use `err.code`; to decide what to do, match on `err.code`,
never on the message text. A notification center or remote service may show
only part of a long message.

```yaml
failure:
  - say: "The run failed. Check the terminal for the full explanation."
  - notify: "Run failed: {{ err.code }}"
```

### A recovery pattern

```yaml
failure:
  - when: "err.disposition == 'throttled'"
    then: [ {warn: "rate limited; retrying"}, {retry: {max_attempts: 2, delay: "60s", backoff: exponential}} ]
  - when: "err.code == 'output/invalid-value' && err.detail.reason == 'completion_schema'"
    then: [ {resume: "You did not set `ready` in the frontmatter; set it now."} ]
  - notify: "{{ fm.title }} failed: {{ err.message }}"
```

A Claude overload reaches `failure` as `system/network/error-response` with
`detail.reason: provider_overloaded` and `disposition: transient`, even when
the Claude CLI exits 0. With a session, wait and continue it (2, then 4, then
8 minutes); without one, `resume` fails with `no_live_session`, so use
`retry`, which opens a fresh session:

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

The completion schema reports `output/invalid-value` with
`detail.reason: completion_schema` and one `detail.problems[]` item per
property (`property`, `kind` of `missing` or `invalid`, and a `reason`
token). An undeclared or removed key is named by its dotted path
(`settings.keeep`), with `suggestions` or `replacement` when the schema
offers one. `claudine errors` lists active codes and their
detail declarations.

`err.detail` holds typed facts, never sentences. Where a code has
`err.detail.reason`, it is a snake_case token that says which case applies,
so compare it; do not print it as an explanation. No code has
`err.detail.hint` or `err.detail.notes`. Words quoted from outside Claudine
have a name that says whose they are, such as `err.detail.provider_message`,
`err.detail.os_error`, or `err.detail.stderr`:

```yaml
failure:
  - when: "err.code == 'agent/missing' && err.detail.reason == 'model_required'"
    warn: "{{ err.detail.provider }} needs a model."
  - when: "err.code == 'agent/exited' && err.detail.provider_message"
    warn: "The provider said: {{ err.detail.provider_message }}"
```

A guard on `err.code` gives that code's detail fields their types, and a call
that misuses one is refused before the document's first action (before any
task of a sequence, including handlers in referenced sequence and group
files). A failed
`shell` action is the cause of a `lifecycle/failed` error, so guard both:

```yaml
failure:
  - when: "err.code == 'lifecycle/failed' && err.cause.code == 'shell/failed' && err.cause.detail.exit_code != null"
    warn: "The command exited with {{ err.cause.detail.exit_code }}."
```

### Refused actions: `lifecycle/not-allowed`

An action written where it cannot run fails with `lifecycle/not-allowed` and
a `detail.reason` token (`no_live_session`, `action_placement`,
`misplaced_when`, …). Four refusals have their own child codes:

- `lifecycle/not-allowed/resume`: the refresh before a `resume` changed a
  launch setting (agent, model, permission mode, interactivity, MCP servers,
  …), so the session cannot continue. `err.detail.changed` lists
  `{property, before, after}` per change; values of the system prompt, MCP
  servers, overlay, and provider-specific settings are never shown.
- `lifecycle/not-allowed/resume-setting`: nothing changed, but the provider
  cannot carry a setting on resume (OpenCode with a replaced system prompt,
  `--rsp`). `err.detail.provider`, and `err.detail.settings` lists setting
  names such as `system_prompt`, never values.
- `lifecycle/not-allowed/shell`: a `shell` action reached `initialize`,
  directly or through a `proxy`'s `with:`. Move it to `start`.
- `lifecycle/not-allowed/shell-call`: a `shell(…)` call reads a value that has
  none when commands are approved (`err.detail.name`, such as `seq.index`).
  Refused before launch; use a `shell:` mapping.

`err.code == 'lifecycle/not-allowed'` matches the parent only. Each `when`
item is checked on its own, so a resume refusal here runs the first two
items:

```yaml
failure:
  - when: "err.type == 'lifecycle' && err.subtype == 'not-allowed'"
    warn: "Refused: {{ err.detail.reason }}"
  - when: "err.code == 'lifecycle/not-allowed/resume'"
    warn: "Changed since launch: {{ err.detail.changed[0].property }}"
  - when: "err.code == 'lifecycle/not-allowed/shell'"
    warn: "Move {{ err.detail.property }} from initialize to start."
  - when: "err.code == 'lifecycle/not-allowed' && err.detail.reason == 'no_live_session'"
    warn: "There is no session to resume; use retry."
```

The first item matches the family, the next two match one child code each,
and the last matches one typed reason of the parent.

A resume refusal ends the document's run: its `failure` and `finalize` read
it, but a `retry` there does not run. Recover in the sequence that runs the
document, where the refusal keeps its code (the task is on `err.trail`) and
a container `retry` reruns the task with a fresh session (and reruns earlier
tasks too):

```yaml
kind: sequence
sequence:
  - name: review
    prompt: ./review.md   # resumes its session in `failure`
failure:
  - when: "err.code == 'lifecycle/not-allowed/resume' || err.code == 'lifecycle/not-allowed/resume-setting'"
    retry: 1
```

## `loop:`: repeat a document

```yaml
phase: 1
loop:
  until: "phase >= 6"        # or while:; checked AFTER each pass, so the first pass always runs
  action: "increment(phase)" # or actions: [...]; ops: increment, decrement, set(p,v), append, prepend, merge
  max: 10                    # default 100; "{{ cap }}" allowed
  on_rate_limit: pause       # pause | abort | continue (documents only)
  gate:                      # lifecycle actions after each pass's finalize
    - info: "pass {{ loop.count }} done"
```

- **The cap.** If the condition still asks for another pass at `max`, the
  loop fails (`LoopLimitExceeded`) instead of succeeding. Cap precedence:
  `--max-iterations`, then `CLAUDINE_MAX_ITERATIONS`, then `loop.max`, then
  100.
- **When the action runs.** It changes state only when another pass is
  coming.
- **Running zero times** needs `skip` in `initialize`, or a task `when:`.
- **What a later pass reads.** The loop keeps the document its first pass
  was judged from (after `initialize`, when it declares one) and composes
  every later pass from it, with new `loop.*` values, `set` writes, and a
  fresh working-tree `ctx`. An edit to the document's own file during the
  run reaches only the next run, a `retry` or `resume` (which read the file
  for that attempt; the next ordinary pass returns to the kept document), or
  a new sequence task. Carry values with `set` or `action`, and read
  agent-updated state explicitly, such as
  `until: "frontmatter('progress.md', 'done') == true"` (this works on the
  document's own file too); a bare property of the document reads the kept
  copy and never sees the agent's edit. Under `inline-compose`
  the file is also the deliverable: each pass compares the agent's result
  with the file as that pass found it, so a pass that leaves it unchanged
  fails with *document not updated* and keeps the earlier pass's edit.
  Examples: `claudine/docs/topics/flow-control/looping.md#what-each-pass-reads`.

## Old spellings you may meet

| Removed | Use instead |
|---|---|
| `composed:` / `failed:` | `start:` / `blocked:` |
| `stack:` wrapper, `- action:` items, `{action: shell, command}` | list the verbs directly; `shell: {command}` |
| `say_first`, `message:`/`sound:` in long forms, `route:` | list order; `text:`; messaging config |
| `_loop_*`, `loop.max_iterations`, `loop.fail_fast` | `loop.*`, `max`, a `failure` handler |

Classified `err` values are the same finished records the run reports. Read
`err.message`, `err.location` and explicit `err.disposition`; optional
`err.retry_at` is a UTC bound. Use `err.type == 'session' && err.subtype ==
 'timed-out'` to include the parent and both timeout kinds. Narrow
`err.cause` independently of the outer event. User-entry headers include
local occurrence time, while machine records retain UTC `at`.

## Verify a phase before advancing

A provider can exit 0 without finishing. To advance a loop only on finished
work, have the agent write a result into a file, read it in `success` with
`frontmatter(...)`, and issue an explicit `error` when it is missing, for
another pass, or not complete. Clear the previous result in `start` so it
cannot count for the next pass. See
[Verify a phase on disk before advancing](https://github.com/yankeeinlondon/rusty-biscuit/blob/main/claudine/docs/topics/flow-control/lifecycle.md#verify-a-phase-on-disk-before-advancing).
