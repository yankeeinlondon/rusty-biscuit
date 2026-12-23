# Prompt documents: composition in Claudine

`claudine compose`, `inline-compose`, and `sequence` run a Markdown document
through **Darkmatter's compose pipeline**, the same engine as `md compose`.
They send the result to an agent, then run the document's lifecycle events
around that run. So two grammars are in play:

| Darkmatter supplies (identical to `md compose`) | Claudine adds |
|---|---|
| `{{{ expr }}}` interpolation, `ctx.*`, `env.*`, `fm.*`, and the expression functions | provider and model selection (`agent`, `model`, and the switches) |
| `::file`, `::code`, `::toc-linking`, `::file-links` transclusion | the lifecycle events and actions ([lifecycle.md](lifecycle.md)) |
| `::block when="…"`, `::map`/`::filter` | `loop:` and `sequence:` ([sequences.md](sequences.md)) |
| `::shell`, `::shell-block`, frontmatter `$(cmd)` | the `@` prompt roots, `system-prompt.md`, and `inline-compose` |
| `$schema`, schema triggers, `replace:` | Claudine's trigger schemas, which type its own keys |

For the Darkmatter grammar in depth, load `use-darkmatter` and read its
`authoring.md`. The short version is below.

## The pipeline, in order

1. Resolve the file reference, and read frontmatter without running shell.
2. `initialize` (shell-free; it can `skip` the run). It runs before schema
   validation, so what it does stands even when the schema then refuses the
   document.
3. **Pre-flight.** Walk every transcluded document and every branch, and
   approve every shell command once.
4. **Compose.**
   - Frontmatter: `{{{ }}}`, then `$(…)`, then `{{{ }}}` again, then schema
     validation.
   - Body, in order: `replace:`, `::block`/`::map`/`::filter`, `{{{ }}}`,
     `::shell`, then transclusion (each child goes through the same
     pipeline), cleanup, and heading re-leveling.
5. Choose the provider and model.
6. `start` → launch the agent → check the result → `success` or `failure` →
   `finalize` → loop gate.

**The agent receives the composed body only.** Frontmatter is never sent.
Lifecycle keys stay uncomposed until their event fires, so they can read
`err`, `timing`, and `current`.

## Darkmatter features you'll use most

```markdown
---
target: src
depth: 1
files: "$(git diff --name-only main)"      # frontmatter shell expansion (needs approval)
---
# Review {{ target }}

Repo {{ ctx.repo }}, package {{ ctx.current_package }}, agent {{ env.AGENT }}.
Today is {{ ctx.today }}. Dirty files:

{{ as_unordered_list(ctx.dirty_files) }}

Fallbacks and ternaries: {{ reviewer || "anyone" }}, {{ depth > 1 ? "deep" : "quick" }}

::block when="depth > 1"
Go deep: read every caller.
::end-block

::file ./rules.md exclude="## Bad Ideas"      <!-- transclusion; headings re-leveled to fit -->
::file ./internal.md when="env.AUDIENCE == 'internal'"
::code &src/main.rs

::shell git log --oneline -5
```

- **`ctx.*`** is Darkmatter's runtime context: dates, repository, packages,
  git state, OS, and hardware. `claudine context --values` lists every key
  with its current value, one table per category (Date and Time,
  Repository, File Changes, …). Categories only arrange the report: a
  document still captures just the keys it reads. `current.*` reads every `ctx` key live, at the
  moment of evaluation, plus Claudine's two process-ID members below.
  `env.*` is the environment captured once per
  document.
- **Process IDs.** Claudine adds `current.claudine_pid` (its own process)
  and `current.agent_pid` (the agent it started) to `current`. The body is
  composed before the agent starts, so there, and in a `--dry-run`
  preview, `agent_pid` is always `null` (empty text):
  `agent started: {{{ current.agent_pid != null }}}` composes as
  `agent started: false`. Read the agent's ID from a lifecycle event
  ([lifecycle.md](lifecycle.md)).
- **An undeclared name** renders `""` with a warning. Use `||` when the value
  is optional.
- **`::map` / `::filter`** sources need a type declared in `$schema`, for
  example `items: "{ name: string }[]"`.
- **A `::file` child** sees eligible parent frontmatter. A parent's
  `title`, `max_turns`, `prompt`, `prologue` and lifecycle events stay
  local. Your own keys, `agent` and `model` pass down unless the parent's
  schema marks them `isolated`, and a value the child writes itself wins.
- **`claudine context --expressions`** lists every function.

## Choosing the provider and model

- **Provider.** `--provider claude` and `--claude` both supply `fm.agent` on
  Markdown. A single installed match is selected automatically. An
  unresolved choice opens a picker on a terminal, with the configured
  favorite as its default. A headless or silent run reports the unresolved
  choice. `--exclude` removes a provider from provider selection.
- **Model.** The order is an explicit caller model, the provider's model
  environment variable, `MODEL`, effective frontmatter, data or schema
  defaults, then native provider configuration. `ctx.model` and the report
  show the selected model. A command-line model (`--model`, or `model=`
  on a Markdown document) applies to every document the run reaches and
  outranks a task's or handoff's `with.model`, even `with: {model: null}`.
  Without one, `with.model` pins the model for that call only; the
  called document passes it on as ordinary state. `with: {model: null}`
  clears the document's and the caller's model for one call, so the
  environment, fallbacks, and provider configuration decide. The child
  receives `MODEL` only when the launch forwards a model. OpenCode
  needs a model when non-interactive.
- **Conflicts.** Supply each selection key once. `--claude agent=goose` and
  `--model sonnet model=opus` are usage errors.

## Claudine's frontmatter keys

| Key | Meaning |
|---|---|
| `agent`, `model` | default provider and model (see above) |
| `prompt` | the prompt for `inline-compose` |
| `sections` | the prompt as a heading → content mapping; schema-checked only, since `inline-compose` can't run it yet |
| `interactive` | run interactively (not allowed in a sequence document) |
| `yolo` | turn on the provider's permission bypass; it passes to called documents and does **not** approve shell |
| `argv` | reserved: the extra bare words from the command line |
| `timeout`, `step_timeout` (+ `_warn` variants) | run limits |
| `loop`, `sequence` | repetition and orchestration |
| `initialize`, `start`, `blocked`, `success`, `failure`, `cancelled`, `finalize` | lifecycle events |
| `hash`, `last_updated` | maintained by `inline-compose` |
| `title`, `description` | shown in dry runs and errors |
| `$schema` | your schema (Darkmatter) |

Claudine's trigger schemas type these keys automatically, even with no
`$schema`.

- An invalid lifecycle stack, `loop`, `agent`, `model`, or timeout **blocks
  the launch**: `blocked` and `finalize` run, and no agent starts.
- A schema problem with an optional key that your own `$schema` declares
  is dropped with a warning. The whole top-level property is dropped
  (`detail.property`); when one member of an object failed, the warning
  names that member and `detail.pointer` holds its JSON Pointer
  (`/settings/keeep`), with `detail.suggestions` or `detail.replacement`
  when the schema offers one.
- Redeclaring a Claudine key in your `$schema` takes it over.
- An inline composition (`prompt`, `sections`, or `kind: inline-compose`,
  and no `sequence`) must set exactly one of `prompt` and `sections`. Both,
  or `kind: inline-compose` with neither, is a schema error. In the editor
  such a document gets diagnostics but no completion or hover from
  Claudine's schemas.

In your own `$schema`, a missing key and `null` are the same value:

```yaml
$schema:
  depth: number(default(2))             # missing or null → 2 (optional defaults are filled too)
  retries: number(required; default(3)) # missing or null → 3; never prompted
  topic: string(required; eager)        # missing → prompted or MissingProperties
  count: number(required)               # missing → left for the agent; `count=null` from a caller → fails the type
```

- **`required` only asks whether the key was written.** A written `null`
  meets it and is then judged by the type.
- **At launch, `compose` and `inline-compose` collect only `required; eager`
  values.** A missing required, non-`eager` value is left to the agent (or a
  lifecycle `set`) and checked when the run completes; so is a `null` the
  document itself writes for one, such as `foo: "{{{ spec ? spec : null }}}"`.
  A value a caller supplies, `null` included, is type-checked at launch.
- **A sequence or group needs its own `required` inputs before it starts**,
  whether its task list is inline or in a referenced file. A body step that
  sends the document's own prompt follows the prompt rule above.

### When a deferred value arrives

The body is composed before `start`, so give a value that `start` sets a
fallback, or declare it `eager` if the prompt needs the real value:

```markdown
---
$schema:
  revision: string(required)
start:
  - set: { revision: ready }
---
Revision: {{ revision || '(pending)' }}
```

The agent reads `Revision: (pending)`; the completion check sees
`revision: ready`. What counts before that check: caller setters, `with:`,
a `start` `set` or frontmatter write to the document, and, for
`inline-compose` only, the agent's own edit. A `set` in a non-looping
document's `initialize` does not count, and neither does anything in
`success`, `finalize`, or `blocked`.

Before `start`, each attempt checks whether every required, non-eager value
can still arrive. It runs nothing to find out:

| Finding | `compose` | `inline-compose` |
|---|---|---|
| may be missing or invalid | warning, runs | warning, runs; none if the authored `prompt` names the property as a whole word (`release-id` does not name `id`) |
| certainly missing, no route out (`skip`, `proxy`, …) and no `retry`/`resume`/`proxy` left in `failure` or `finalize` | refused before `start`: `blocked`, then `finalize` | warning, runs |

```yaml
blocked:
  - when: "err.code == 'output/required-property'"   # detail: property, problem (missing|invalid), certainty (certain|possible)
    then:
      - warn: "Pass {{ err.detail.property }}=<value>."
failure:
  - when: "err.code == 'output/invalid-value'"       # the completion check failed after launch
    then:
      - set_frontmatter: ["./doc.md", "revision", "fixed"]
      - retry: 1
```

`blocked` cannot `retry` or `proxy`. A `prep` target runs its own check and
its own `blocked`; the caller's `failure` sees the same `err.code`.

## Overrides from the command line

```bash
claudine compose @review.md target=lib depth=2 'tags=["a","b"]'
claudine compose @review.md --set '{target: "lib"}' depth=3     # setters beat --set
```

Values are parsed as JSON5 and fall back to a string. A relative file value
resolves from the launch folder. Once the schema selects the file, the
document reads its Git-style path from the launch checkout's root (run from
`sub/`, `spec=mod.md` reads `sub/mod.md`; a file outside the checkout reads
as an absolute path), so `contains(ctx.dirty_files, spec)` works. File
operations (`absolute(spec)`, `file_exists(spec)`, `::file {{{ spec }}}`,
lifecycle file actions, `proxy`/`prep` targets) open the selected file, even
when a same-named file sits beside the document. Shell placeholders receive
the text, so a command that may run outside the repository root passes
`{{{ absolute(spec) }}}`, and a sibling path is built as
`{{{ dirname(absolute(spec)) + '/plan.md' }}}`. Setters reach transcluded children, as in
`md compose`. If `prompt_for_missing` is `true` in config, Claudine asks for
missing values it collects at launch on a terminal.

## What a called document receives

A sequence task, a `proxy`, and a `prep` each call another document. The
called document starts with its own frontmatter, and its caller passes its
state down. From highest to lowest:

1. **Command-line setters** (`key=value`, `--set`, and `--claude`/`--model`
   on a Markdown document) apply to every document the run reaches,
   `prep` targets included.
2. **The call's `with:`.** Each entry replaces the whole top-level key,
   for that target only. `with: {key: null}` clears both the document's
   and the caller's value, so only a fallback can fill the key.
3. **The called document's own frontmatter.**
4. **The caller's live state** at the call: what it wrote or inherited,
   the `with:` it was called with, and its runtime `set` writes.

A key still unset takes a fallback, nearest first: the task's own
`default-values`, the caller's, those the caller received, the called
document's own, then schema defaults. A `null` fallback entry supplies
nothing. On any document, `default-values` is absent or a mapping: a whole
`null`, list, or scalar is refused as `sequence/invalid-type` (reason
`default_values_not_mapping`), and a key sequences reserve (`seq`,
`group`, `loop`, `template`, …) as `sequence/not-allowed`, before the
document launches. Where the document's schema check runs first, a list
or scalar is refused instead as `parameters/invalid-type` (reason
`type_mismatch`) at `/default-values`, as when you compose the prompt
directly; a `null` is always `sequence/invalid-type`. A handler for a
malformed declaration should match either code.

- **The caller decides isolation.** A key any schema of the caller marks
  `isolated` is not passed, nor is its fallback. Claudine isolates
  `timeout`, `mode`, lifecycle events, and the other run controls; `agent`,
  `model`, and `yolo` pass. A `with:` entry or a setter can still supply an
  isolated key. The called document's own `isolated` marker blocks the
  key only on the calls it makes.
- **Mappings merge.** At each depth the called document's keys come first.
  A scalar or list it writes replaces the caller's; a `null` it writes
  takes the caller's.
- **Passed values are data.** A `{{{ … }}}` or `$( … )` inside a passed
  value stays literal.
- **Files resolve beside their supplier.** An inherited `./spec.md`
  resolves from the file that wrote it, however many calls it crosses; a
  `set` value from the document that wrote it; a `with:` value from the
  file that holds the call; a setter from the launch folder.
- **A selected file passes as that file.** An inherited file, or a
  whole-value copy such as `with: {spec: "{{{ spec }}}"}`, keeps the file
  the caller selected through `proxy`, `prep`, sequence tasks, retries,
  resumes, and loop passes. An explicit `with:` value brings its own file
  and outranks the called document's default. Writing the same text as a
  plain string (`set: {spec: "sub/mod.md"}`) drops the binding, and the
  text is looked up again from the document that wrote it.
- **`with:` lasts one hop.** When the target calls on without a `with:`
  of its own, the value passes as ordinary state, and the next document's
  own value wins over it.
- **A value the caller only took from `default-values`** is passed as a
  fallback, never as state.

```yaml
# router.md: target.md reads `topic` as auth and runs on Codex with
# gpt-6.2-sol, unless it writes its own agent, model, or topic
agent: codex
model: gpt-6.2-sol
topic: auth
initialize:
    - proxy: ./target.md
```

To make a value outrank what the target writes, pass it in `with:`. The
full rule, with a precedence diagram, is "What a called document receives"
in `claudine/docs/topics/flow-control/flow-control-reference.md`.

`yolo` follows the same rule, under `--yolo` and `CLAUDINE_YOLO`, which
outrank everything. To keep one called document supervised under a
`yolo: true` caller, have it author `yolo: false`, or pass
`with: { yolo: false }` at the call:

```yaml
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

A caller whose `yolo` should go no further declares `yolo: boolean(isolated)`
in its own `$schema`.

## The system prompt

- `--asp FILE` appends to the provider's system prompt, and `--rsp FILE`
  replaces it. They can't be combined, and either one skips discovery.
- **Discovery** starts from the launch folder: the package root, the package
  area root, the repository root, then `~/.claudine/system-prompt.md`. The
  first `system-prompt.md` found wins. It is composed like any document, and
  its frontmatter `mode: append|replace` decides how it's applied. An empty
  composed body turns the system prompt off.
- **Non-interactive runs** also append `.claudine/non-interactive.md` (repo,
  then home, then a built-in default).
- **Delivery** depends on the provider: a file flag for Claude,
  `developer_instructions` for Codex (64 KB cap). Kilo and Antigravity aren't
  supported and get a warning.

## Shell approval

Use a static reference for a `prologue:` or `epilogue:` target that would
otherwise depend on frontmatter command output. Pre-flight needs the target
to check the included section's commands.


- **What needs approval:** every `::shell`, `::shell-block`, frontmatter
  `$(…)`, and lifecycle `shell:`. Pre-flight asks for them all at once,
  before the run starts, including commands in branches that won't run.
- **Choices:** exact command, typed shape
  (`template git log origin/{{{ string }}}..HEAD`), whole program, once, or
  deny.
- **Where approvals are saved:** `permissions.shell-commands` in your user
  configuration: `~/.darkmatter.yaml`, or the file its `permissions` points
  to (typically `~/.claudine/config.yaml`). A repository's own rules count
  when its committed and working-copy configuration both allow the command.
- **Without a terminal** on stdin and stderr, nothing is asked: an
  unapproved command fails the run with `shell/not-approved/non-interactive`
  (`err.detail.reason` is `approval_required`). Save the rules first for an
  unattended run. The built-in blacklist refuses dangerous commands (`rm`,
  `dd`, `chmod`, …) whatever is approved.
- **A placeholder that evaluates to `null`** fails pre-flight. A command
  never runs with a missing value.

**YOLO approves no shell command.** `--yolo`, `-y`, `CLAUDINE_YOLO=true`, and
`yolo: true` only request the provider's own permission bypass:

| Setting | Provider permission bypass | Claudine shell approval |
| --- | --- | --- |
| `--yolo` or `-y` | yes, for the invocation's launches | no |
| `CLAUDINE_YOLO=true` | yes, for the invocation's launches | no |
| `yolo: true` | yes, for that document and the documents it calls | no |

When a document's own preflight refuses a missing approval just before a
launch that asked for YOLO, `err.detail.provider_bypass_requested` is `true`
and the message adds that YOLO covers only the provider's tool permissions.
A refusal made before the launch settings are known, such as a sequence's
audit of its whole task graph, carries neither, even under YOLO, so the
field's absence does not mean YOLO was off. Handle the refusal by code and
reason, which works either way: in `blocked` for the document's own command,
or in the caller's `failure` when a called document's command was refused.

```yaml
failure:
    - when: "err.code == 'shell/not-approved/non-interactive' && err.detail.reason == 'approval_required'"
      warn: "Review shell approval for {{ err.detail.command }} before running again."
```

For an unattended run, save the rules ahead of time:

```yaml
# ~/.darkmatter.yaml, or the file its `permissions` points to
permissions:
    shell-commands:
        - exact git --version
```

The full rules are in `claudine/docs/topics/pre-flight-checks.md`, under
"YOLO and unattended runs".

## `inline-compose`: documents that write their own body

```markdown
---
prompt: |-
  Summarize the open issues in {{ ctx.repo }} as a table.
---
```

```bash
claudine inline-compose --claude @notes/status.md
```

1. **Compose and launch.** The `prompt` value is composed (all of
   Darkmatter applies), wrapped with the document's path and the guidance
   in `.claudine/inline-compose.md`, and sent to the agent. The agent runs
   with the narrowest write permission (for example, Claude's
   `acceptEdits`). An explicit read-only mode refuses the run.
2. **The agent edits the file itself.** Its reply is only a summary.
3. **Claudine checks the result.** The body must be non-empty and actually
   changed. Claudine then re-levels it, restores `prompt`, stamps `hash`
   and `last_updated` (today's date), and writes the file atomically.
4. **Rollback.** A provider failure, Ctrl-C, broken YAML, or an unchanged
   body restores the original file.

A document containing both a non-null document-level `prompt` and `sequence`
defines an **inline sequence**. Run it with `claudine sequence`, not `compose`
or `inline-compose`. Each body step composes the document's `prompt` with its
own `seq` context and updates the document. Later steps re-read the live file,
so earlier body and frontmatter edits are available to them. A step-level
`prompt`, by contrast, is a reference to a separate prompt document. The
rows may be inline or a shared `kind: list` file (`sequence: ./roster.yaml`);
both render through Darkmatter's list renderer (see
[sequences.md](sequences.md#reading-rows-from-a-kind-list-file)).

## Previewing

```bash
claudine compose @review.md target=lib --dry-run > composed.md   # composed prompt on stdout; report on stderr
claudine compose @review.md --dry-run --json                     # one JSON report: file, outcome, diagnostics, summary, models
```

Nothing runs: no agent, lifecycle event, `$(…)` expansion, `::shell`, or
question, and nothing is written. What needs a command stays as written,
marked `[not evaluated in a dry run]`. The provider is chosen as a real run
chooses it, so name one (`--claude`, `agent:`) for a clean report. Exit `2`
for errors, `1` for warnings alone, and `0` for a clean or informational report.

A missing required, non-`eager` property is reported as
`output/required-property` at its `$schema` declaration: an error (exit `2`)
when a `compose` run would refuse it, a warning (exit `1`) otherwise. A
`set` in the document's `initialize` (without `loop:`) does not clear it.

Each failed inclusion gets its own entry in the report. If a prompt includes the
same child twice and that child has a missing inclusion, both occurrences
appear.

For `inline-compose`, fix a non-string `prompt:` in frontmatter. If the
property is absent, add it or supply a string with a caller setter such as
`prompt='Review this draft.'`. If composition yields an empty inline prompt,
write text in the value that supplied it. For an empty chained composition,
add text to the Markdown body, `prologue:`, or `epilogue:`.


## Document diagnostics

A real run and a dry run show the same entry when they know the same document
problem. For example, an unfinished expression is
`■ Error: Malformed Expression (expression/malformed)` with its message
(what is wrong and how to fix it; there is no separate `hint:` line) and its
authored location. Where the message shows the authored lines of the
problem, they follow the location, each line of the site flagged `▶`, with
no line numbers. A setter or task input never borrows an excerpt from the
document value it replaced. A warning can let a real run launch the provider
while a dry run returns its warning status.

A terminal report code describes the reported fact; a lifecycle handler reads
the original typed failure. Continue to match the registered typed code:

```yaml
failure:
  - when: "err.code == 'agent/missing'"
    then:
      - info: "Choose a model before retrying this task."
```

Document failures caught before cleanup are printed once before the
`failure` and `finalize` output. Provider runtime failures and approval
prompts retain their own output. Use `--dry-run --json` to read the report's
codes and locations as data instead of parsing terminal text.
