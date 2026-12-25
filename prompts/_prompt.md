---
description: |-
    A partial, never run directly. Transclude it into a prompt whose agent has to write, review, or debug a Claudine prompt:

        ::file ^prompts/_prompt.md

    Sections can be dropped when the task does not need them, for example `::file ^prompts/_prompt.md set.flow=false set.testing=false`.

    This file is itself composed when it is transcluded. Every example is therefore inside a fenced code block, where nothing is evaluated, and every brace span in running text is written as an interpolation literal.
$prompt:
    lifecycle: boolean(required) -> include the lifecycle events, actions, and flow-control section (_default is `true`_)
    flow: boolean(required) -> include the multi-document section on proxy handoffs, sequences, and loops (_default is `true`_)
    testing: boolean(required) -> include the section on rehearsing a prompt without launching a model (_default is `true`_)
lifecycle: true
flow: true
testing: true
# The defect warnings at the end are gated on the fix `2026-09-20-lifecycle-handoff-gaps`,
# found by its directory name anywhere under `claudine/fixes/`, so moving it between lifecycle
# directories changes nothing here. A warning renders while its finding id is absent from the
# spec's `fixed:` list and the spec's `status` is not `completed`. Fixing a defect means adding
# its id there; nothing in this file needs editing. When the spec cannot be trusted (no match,
# two matches, frontmatter that does not parse, a `status` or `fixed` of the wrong shape), a
# notice says why and every warning renders: an unreadable list never hides a warning.
defects-matches: "{{ find_files('&claudine/fixes/**/2026-09-20-lifecycle-handoff-gaps/spec.md') }}"
defects-read: "{{ length(defects-matches) == 1 ? try_frontmatter(defects-matches[0]) : null }}"
defects-spec: "{{ defects-read.value }}"
defects-fixed: "{{ defects-spec.fixed }}"
defects-status: "{{ defects-spec.status }}"
defects-lookup-notice: "{{ length(defects-matches) == 0 ? 'no `spec.md` was found in a `2026-09-20-lifecycle-handoff-gaps` directory under `claudine/fixes/`' : length(defects-matches) > 1 ? 'more than one specification matched, so none was read: ' + as_csv(defects-matches) : !defects-read.ok ? 'its frontmatter could not be read: ' + defects-read.error : '' }}"
defects-status-notice: "{{ defects-lookup-notice ? '' : !has_key(defects-spec, 'status') ? '`status` is missing' : is_null(defects-status) ? '`status` is null' : !is_string(defects-status) || defects-status == '' ? '`status` is not a non-empty string' : '' }}"
# Counting the recognized ids catches a wrong-typed, unknown, or repeated entry without
# filtering it out: the count falls short of the list's length.
defects-known-ids: "{{ is_array(defects-fixed) ? (contains(defects-fixed, 'F1') ? 1 : 0) + (contains(defects-fixed, 'F2') ? 1 : 0) + (contains(defects-fixed, 'F3') ? 1 : 0) + (contains(defects-fixed, 'F4') ? 1 : 0) + (contains(defects-fixed, 'F5') ? 1 : 0) + (contains(defects-fixed, 'F6') ? 1 : 0) + (contains(defects-fixed, 'F7') ? 1 : 0) + (contains(defects-fixed, 'F8') ? 1 : 0) + (contains(defects-fixed, 'D1') ? 1 : 0) + (contains(defects-fixed, 'D2') ? 1 : 0) : 0 }}"
defects-fixed-notice: "{{ defects-lookup-notice ? '' : !has_key(defects-spec, 'fixed') ? '`fixed` is missing' : is_null(defects-fixed) ? '`fixed` is null' : !is_array(defects-fixed) ? '`fixed` is not a list' : length(defects-fixed) != defects-known-ids ? '`fixed` holds an entry that is not one of the finding ids F1–F8, D1, D2, or holds one twice' : '' }}"
defects-trusted: "{{ !defects-lookup-notice && !defects-status-notice && !defects-fixed-notice }}"
defects-completed: "{{ !defects-lookup-notice && !defects-status-notice && defects-status == 'completed' }}"
---

## How Claudine Prompts Work

A Claudine prompt is a Markdown file. Its **frontmatter** declares inputs, defaults, and what Claudine does around the agent. Its **body** is composed by Darkmatter into the text the agent receives. Deterministic work belongs in the frontmatter and in composition; judgment belongs to the agent. A good prompt gives the agent what it would otherwise spend tool calls discovering, and lets Claudine do everything that does not need a model.

Three commands run a prompt:

| Command | What it does |
|---|---|
| `claudine compose <file> [key=value ...]` | composes the body and sends it as the prompt; the source file is not rewritten |
| `claudine inline-compose <file>` | the agent writes the document's own body, driven by a frontmatter `prompt:` |
| `claudine sequence <file>` | runs an ordered list of steps, each its own composition |

This describes Claudine as of **2026-12-08**. When it disagrees with the references or with what you observe, they win, so when a fact here matters to your decision, confirm it. `claudine context` lists every `ctx` property, `claudine context --expressions` lists every function and operator, and `claudine context --side-effects` lists every mutation verb. The references are `claudine/docs/topics/composition.md`, `claudine/docs/topics/flow-control/lifecycle.md`, `claudine/docs/topics/flow-control/`, and `darkmatter/docs/inline/`.

### Composition: what runs before the agent sees anything

- **Interpolation.** {{{ expr }}} is evaluated in the body and in frontmatter values. A frontmatter value that is *exactly one* span keeps the expression's type, so a span holding `true` yields a boolean and not the string. To show brace syntax without evaluating it, wrap it in a third pair of braces.
- **Inline code is scanned; fenced code is not.** Backticks do not protect a brace span. A fenced code block protects everything inside it, including directives.
- **`::file <ref>`** transcludes another file, recursively, as part of the same composition. `set.<key>=<value>` overrides the child's frontmatter and `when="<expr>"` makes the inclusion conditional. A shell command that fails inside the included file fails the composition exactly as it would written inline; any other failure there replaces the file with a "could not transclude" notice and a warning. Prefixes choose where a reference is searched: `./` and `../` are relative to the authoring file, `^` walks package, package area, then repository root, `&` is the repository root, `@` is Claudine's registered roots, and `~/` is home.
- **`::block when="<expr>"` … `::end-block`** keeps or drops a region of the body. Blocks nest.
- **`::shell <command>`** and **`::shell-block`** splice a command's output into the body. The default timeout is 10 seconds and a non-zero exit fails the composition, so give a command that may fail a fallback (`when_error=` on a block, `--when-error` on a single directive). Output is spliced raw; it cannot be wrapped in a fence.
- **Frontmatter `$(command)`** stores trimmed stdout in a property, and the whole value must be the expression. `::timeout:<seconds>` extends the limit. A result suffix reads the outcome instead of the text, and a non-zero exit then stores a value rather than failing: `::ok` is a boolean, `::exit-code` a number, and `::result` an object `{ ok, code, stdout, stderr }`.

```yaml
commits-ahead: "$(git rev-list --count origin/main..HEAD)::timeout:30"
tree-is-clean: "$(git diff --quiet)::ok"
```

**Shell approval happens once, up front.** Before anything runs, Claudine collects every command the document could execute, including those in branches that will never be taken, and asks the caller to approve any that are not whitelisted. Approved bytes are executed bytes. A built-in blacklist cannot be overridden: it covers `git push`, `git branch`, `git checkout`, `git reset`, `git rebase`, `rm`, `mv`, `cp`, `curl`, `ssh`, package installs, and `>` redirection, among others. Work the blacklist forbids has to be done by the agent.

### `ctx`, `current`, and when each is read

- **`ctx`** is evaluated **once, eagerly, for each composition run**, and only for the properties that appear on the page. It is available in the body, in frontmatter, and in lifecycle hooks. It describes the world as the run began.
- **`current`** is the lazy counterpart: `current.<key>` has exactly the shape of `ctx`, and is observed once per lifecycle event, so every read in one event sees the same value and the next event observes afresh. There is no nesting under it, and a path that is not a `ctx` key fails the run. Its use is in lifecycle hooks, which evaluate when their event fires; a body is composed up front, so `current` there is read at composition time.
- Ask which moment your question is about. "Were there staged files when this began?" is `ctx`. "Is anything staged right now?", asked from a hook after the run may have changed things, is `current`. A body that must show the agent the present state uses `::shell`.
- `ctx` is rich, and lists work directly as gates: `ctx.dirty_files` is falsy when empty. Useful groups are git state (`branch`, `dirty_files`, `staged_files`, `untracked_files`, `dirty_source_code_files`, `merge_conflicts`), blast radius (`dirty_packages`, `dirty_package_areas`, and the booleans `current_package_has_dirty_files` and `current_package_area_has_dirty_files`), location (`repo`, `repo_root`, `area`, `area_description`, `current_package`), target (`agent`, `model`), and host and clock (`os`, `now`, `today`, `timestamp`).
- Functions that reach the network, such as `branch_exists_on_remote()` and `pr_list()`, fail the run when the host is not on the network allowlist, which denies everything by default. Do not put one in a gate that must not raise.

### Inputs: `$schema`

```yaml
$schema:
    base: string(required) -> the branch the pull request targets
    on-failure: enum(ask, fix, stop) -> what to do when the push is blocked
    report: file(required) -> the report file shared by every stage
on-failure: ask
```

- A default is an ordinary frontmatter key with the property's name. The caller overrides it with `key=value`, and the caller always wins: a command-line setter reaches every document the run touches and beats a default, a `with:` value, and anything a document authored. A value inherited from a calling document does **not** beat a default; see "What a called document receives" below.
- **A required property with no value makes Claudine ask the caller**, using a widget that fits the type: a picker for an `enum`, a switch for a `boolean`. This is the way to put a question to the caller without an agent: leave the property unset on purpose. Without a terminal the run stops with a typed error naming the property, and an unattended caller supplies it as `key=value`.
- An optional input that was not supplied reads as `null`, so `when: "review"` is simply false and a plain ternary such as {{{ review ? 'yes' : 'no' }}} needs no guard. Use a fallback only to choose a default value: {{{ title || 'Untitled' }}}.

::block when="lifecycle"
### Lifecycle: what Claudine does around the agent

```text
initialize → (schema verdict, shell approval) → start → agent → success | failure → finalize → loop
                                                 blocked fires instead when the run stops before the agent launches
```

Each event is a frontmatter key holding an ordered list of actions, run top to bottom. A `when` item guards a `then` list, with an optional `else` list; guards nest up to five levels. The former `stack:` wrapper and `action:` aggregator are removed grammar.

```yaml
success:
    - when: "frontmatter(report, 'status') == 'passed'"
      then:
          - success: "pushed {{ frontmatter(report, 'branch') }}"
          - proxy:
                target: ./open.md
                with:
                    report: "{{ report }}"
    - error: "the agent did not record an outcome in {{ report }}"
```

An event with no guard or ordering needs may be one dictionary (`success: { message: "done", say: "done" }`). Its verbs run in a fixed order whatever order they are written in: `set`, then `stdout`, `stderr`, `info`, `warn`, `success`, `message`, `notify`, `effect`, `say`, then `shell`, then other verbs, then one flow-control directive. A `when` item may carry sibling verbs instead of `then`, in the same fixed order. Audio plays in list order, so put `effect` before `say` to hear it first.

- **Where a notification goes.** `info`, `warn`, `success`, and `stderr` print to the terminal. `message` goes to the configured messaging route and prints **nothing** locally. `say` and `effect` are audio. An outcome the caller must see in the terminal needs one of the first group.
- **Values are literal text.** Only `when`, `while`, and `until` are expressions. Everywhere else a brace span opts in, and it is resolved when the event fires, so a hook reports the state at that moment. A brace span inside a quoted string *inside* an expression is rejected; build the string with `+`.
- **Two action forms.** Short form is `verb: value`, or `verb: [a, b, c]` for several arguments. Long form is `verb: { <named parameters> }`, and is required for `with:` and an action's own `no_error:`. A flow-control directive must be the last item in its list, and the first one that fires ends the whole event. Place `say` and `effect` in the order you want them to run; `say_first` is removed grammar.
- **`err`** exists only in `blocked`, `failure`, and `finalize`. Match on `err.code`, `err.type`, `err.disposition == 'transient'`, or `err.disposition == 'throttled'`, never on message text. `err.message` is safe to speak or post.

Flow control:

| Action | What it does | What to know |
|---|---|---|
| `skip` | opts the whole document out: no agent, no `finalize` | valid in `initialize` only; the clean way to not run |
| `stop` | ends this event | **does not prevent the agent launching**; a gate that must prevent a launch uses `skip`, or `error` |
| `error: "reason"` | fails the event | from `initialize` or `start` it stops the run before the agent launches |
| `proxy` | hands the run to another document, which enters at its own `initialize` | one-way; see the next section |
| `retry: N` | re-runs with a fresh agent session | `start` fires again, `initialize` does not |
| `resume: "message"` | continues the same agent session with a follow-up | needs a provider that can resume a session |
| `defer` | not implemented | |

Rules that shape a design:

- **`initialize` is shell-free**, and a document that declares `initialize` may not use a frontmatter `$(…)` at all. Approval cannot lift either rule. Put shell work in `start` or later, or drop `initialize` and gate from `start`.
- **A lifecycle `shell` action cannot hand back its output or exit status.** A non-zero exit fails the item unless `no_error: true`. To branch on a command's result from `start` or later, assign it with `set` and a whole-value `$(…)`, which takes the same suffixes as the frontmatter form (`set: { clean: "$(git diff --quiet)::ok" }`), then gate the next item on it. The command is approved up front like every other.
- **Verify in `success`; do not trust the agent's exit.** Have the agent record its outcome in a file, read it with `frontmatter(file, 'key')`, and end the event's list with an unconditional `error` so that a missing outcome is a failure.
- **Nudge before giving up.** When the outcome is missing, `resume` the session once and ask for it. Runtime state does not survive re-entry, so record that the nudge happened with `set_frontmatter` on a file.
- **A bounded retry counts on disk.** `retry: N` has no exhaustion event. Use `increment_frontmatter` in `start`, which fires on every attempt, and gate a "gave up" branch on the count.
::end-block
::block when="flow"
### More than one document

- **Share state through a file, not through prose.** Give the flow one report file with a documented frontmatter contract. Each stage writes its outcome there and each lifecycle event reads it. Create it fresh for each run; a reused file carries the previous run's answers.
- **A router needs no agent.** A document can do all its routing in `initialize` or `start` and never launch. Give it a short body that tells an agent that reaches it to do nothing and report the fault.
- **What a called document receives.** A `proxy` or `prep` target, a sequence task, and a called sequence all follow one rule: the child starts with its own frontmatter, and the caller's live state when the call fires fills only the keys the child leaves unset. From highest to lowest precedence:
    1. command-line setters (`key=value`, `--set`, and provider or model flags such as `--codex` and `-m`), which reach every document in the run;
    2. the call's `with:`;
    3. the child's own frontmatter;
    4. the caller's live state: what it authored, what it inherited, a `with:` it was itself given, and its runtime `set` writes.

    A key still unset falls to `default-values` (the call's, then the caller's, nearest first, then the child's) and then to the schema default. A value the caller took only from `default-values` stays a fallback in the child. The full rule, with examples, is "What a called document receives" in `claudine/docs/topics/flow-control/flow-control-reference.md`.

```yaml
# router.md: the review router's pattern
agent: codex
model: gpt-6.2-sol
yolo: true
topic: auth
initialize:
    - proxy: ./review.md     # review.md authors none of these keys
```

`review.md` runs on Codex with `gpt-6.2-sol` and reads `topic` as `auth`, but runs **without** the permission bypass. Had it authored `model: gpt-6.1-sol`, it would keep that model and still inherit `agent: codex`.

- **`with:` is explicit for one call.** It replaces the target's own value at that top-level key, but only for the immediate target: when that target calls onward, the value is ordinary inherited state, which the next document's own frontmatter beats. Name it again in that hop's `with:` to force it further. `with:` values keep their types, are resolved at the source when the event fires, and are never written to disk. A `with:` can set any top-level key, including a lifecycle block, which is how a reusable prompt such as `commit.md` can be given a continuation it does not know about.
- **Isolation is the caller's decision.** A key that any schema of the *sending* document marks `isolated` does not pass from it; the child's own marker only stops what the child sends on. Claudine's shared schema isolates the run controls (`yolo`, `interactive`, `timeout`, `step_timeout`, `mode`, `verbosity`), `title`, `description`, every lifecycle event, and `default-values` itself; `agent` and `model` pass. **A router's `yolo: true` therefore never grants a target the bypass**: the target authors `yolo: true`, or the router passes `with: { yolo: true }` for that call.
- **`null` in `with:` clears a key.** The target's own value and the caller's are both masked, so a fallback or the provider's default decides. Use it on a provider failover: a Claude router with `model: opus` that hands off to a target authoring only `agent: codex` would launch Codex with `opus`, so the target authors a Codex model or the router passes `with: { model: null }`.
- **A command-line model outranks `with.model`**, including `with: { model: null }`. To run different models on different tasks, leave the model off the command line and put it on the document or the task.
- **A proxy chain visits a document once.** Returning to an earlier document is rejected as a cycle, and a chain is limited to 16 hops. A flow that must repeat a stage cannot do it with `proxy`; that is what a sequence is for.
- **A sequence** is an ordered list of steps, each composed at its turn: `prompt:`, `shell:`, `side_effect:`, a nested `sequence:`, or a group.
    - Every command across all steps is approved before step 1 starts.
    - Missing required inputs are collected in one pass up front, so an input that only some paths need must be optional.
    - A step becomes conditional when its prompt calls `skip` from `initialize` after reading the shared report.
    - The same document may appear in more than one step.
    - A step's document may declare `interactive: true` and runs interactively. Only the sequence document itself may not.
    - A step's document may `proxy`; the target runs within the same step, and the step completes once.
    - `seq.run_id` names the run and is the right seed for a per-run file name. Use `seq.name`, `seq.index`, `seq.count`, `seq.previous`, `seq.next`, and `seq.outputs` for position and committed results; these bindings are separate from authored frontmatter.
    - A nested `sequence:` runs its children in order. A group runs named legs concurrently and exposes their outcomes through `group.legs`; a leg may itself be a sequence or group. Groups have no `execution:` selector.
    - Containers own `initialize`, `start`, `success`, `failure`, `cancelled`, and `finalize` events. Successful containers run `initialize` → `start` → children → `success` → `finalize`; failed children enter the container's `failure` recovery before `finalize`.
    - Sequences stop on an unhandled child failure. A group alone may declare `fail_fast: false` to retain partial results and continue. Put preparation and cleanup in container events or adjacent tasks; task `setup:` and `teardown:` are removed.
    - A running group leg opts into sibling-failure cancellation by declaring `cancelled: []` (an empty stack still opts in). Cancellation settles descendants, runs `cancelled` then `finalize`, and never enters failure recovery. Ctrl+C cancels every running leg.
    - Group isolation covers in-memory state, not files. Failed atomic groups withhold mutations and results; filesystem writes remain real effects. `--dry-run` is passive: it runs no shell task, lifecycle shell, or provider.
- **A loop** (`loop: { while | until, action, max }`) repeats one document. Each iteration is a full composition cycle, and `initialize` fires only on the first. **The condition is checked at the end of an iteration**, against the state that iteration ran with, and the `action` is applied only when the loop continues. A loop therefore always runs at least once, and `while: "n < 2"` counting from `0` runs three times (`n` is `0`, `1`, then `2`). For zero iterations, `skip` from `initialize`. The ambient values are `loop.count`, `loop.is_first`, `loop.is_last`, `loop.last_output`, and `loop.last_exit_code`; the `loop:` configuration itself reads as `fm.loop`. A `proxy` from any event of an iteration ends the loop and hands off.
- **In this repository every git commit goes through `prompts/commit.md`.** A stage that produces changes stages them and hands off; it never runs `git commit`.
::end-block

### Writing the body

- **Give facts, not chores.** Anything the agent would certainly look up (the branch, the commits being proposed, which packages changed, whether `main` is behind its remote) belongs in the prompt, gathered by `ctx` or a shell block. Tell the agent the facts are current so it does not re-derive them.
- **One stage, one job.** A stage that pushes should not also diagnose. A small body wastes less context on paths that are not taken, and each stage can pin the `agent:` and `model:` its job deserves. A stage that pins neither runs on whatever its caller holds, so a stage reached after a pinned one (`commit.md`, say) inherits that pinned identity unless the call clears it with `with: { agent: null, model: null }`.
- **Name the deliverable and its format.** When a lifecycle action reads a value, the body must tell the agent exactly which file, property, and values to write.
- **Say what is out of bounds.** A stage that must not commit, push, or repair has to be told so, along with which stage does.
- Claudine already appends a system prompt telling a non-interactive agent that nobody can answer it. Do not repeat that; add only what is specific to the task, such as where to record what it cannot ask.

::block when="!defects-completed"

### Defects to design around

Each item below is an open defect, specified in the fix `2026-09-20-lifecycle-handoff-gaps`. The list is read from that specification's `status` and `fixed:` list when this prompt is composed, so an item that appears here has not been fixed. Do not copy a workaround out of `prompts/_pr/` for a defect that is not listed.

::block when="!defects-trusted"
**The defect list could not be read, so every known defect is listed below, including any that may already be fixed.** Confirm a defect against the specification before designing around it.

::block when="defects-lookup-notice"
- The specification lookup failed: {{ defects-lookup-notice }}.
::end-block
::block when="defects-status-notice"
- The specification's {{ defects-status-notice }}.
::end-block
::block when="defects-fixed-notice"
- The specification's {{ defects-fixed-notice }}.
::end-block

::end-block

::block when="!defects-trusted || !contains(defects-fixed, 'F1')"
- **`ctx` git state is reused across composition runs.** A proxy target, a later sequence step, a later loop iteration, and a retried attempt all see the first run's working tree. A hook that needs the present state reads `current`, and a body uses `::shell`.
::end-block

::block when="!defects-trusted || !contains(defects-fixed, 'F2')"
- **A `proxy` fired from inside a looping document is recorded but not performed.** Use `retry` for bounded repetition when the document also has to hand off.
::end-block

::block when="!defects-trusted || !contains(defects-fixed, 'F3')"
- **A shell command in a transcluded partial is not pre-approved when it interpolates a value that arrived through `proxy … with:`.** Keep such commands inline in the target.
::end-block

::block when="!defects-trusted || !contains(defects-fixed, 'F4')"
- **An `error` in a `success` stack fires `failure` and `finalize`, but the process exits `0` and prints no error.** Put a `warn` beside it, and do not depend on the exit code.
::end-block

::block when="!defects-trusted || !contains(defects-fixed, 'F5')"
- **A `ctx` property mentioned only in a transcluded file renders empty.** Claudine evaluates the properties found on the root page and does not look through `::file`. A partial that reads `ctx` works only when the prompt including it mentions the same property, so have a partial take what it needs through `set.<key>=` instead.
::end-block

::block when="!defects-trusted || !contains(defects-fixed, 'F6')"
- **Some loop references describe a condition checked before each iteration.** It is checked after each iteration, against the state that iteration ran with, so a loop always runs at least once and `while: "n < 2"` counting from `0` runs three times. Count iterations by that rule, not by a page that says a loop can run zero times.
::end-block

::block when="!defects-trusted || !contains(defects-fixed, 'F7')"
- **A `proxy` inside a sequence `prompt:` task is refused** with a "no owning coordinator" error. A sequence step cannot hand off; make the target its own step.
::end-block

::block when="!defects-trusted || !contains(defects-fixed, 'F8')"
- **The `loop:` block's own `info`, `warn`, `message`, and `gate:` list cannot read the `loop.*` values**, and referencing one there fails the run. Report loop progress from `start` or `success`, which can.
::end-block

::block when="!defects-trusted || !contains(defects-fixed, 'D1')"
- **Interpolation literals are converted only in a file that also contains a real span.** A file whose every brace span is a literal reaches the agent with its triple braces intact. Give such a file one real span.
::end-block

::block when="!defects-trusted || !contains(defects-fixed, 'D2')"
- **Claudine's run header can show a `description` wrongly.** Underscores are read as emphasis even inside inline code, so `_pr/open.md` can appear as `pr/open.md`, and a stray `</i>` can appear. A diagnostic that quotes a name with a leading underscore loses it the same way. The source is right: read names from the file, and do not rename files or variables to suit the header.
::end-block

::end-block
::block when="testing"

### Rehearsing a prompt without a model

- **`--dry-run`** composes and prints the body. It fires **no lifecycle events** and follows no `proxy`, so it proves the body and the expressions and nothing about the flow. It runs no `::shell`, `$(…)`, or provider; their output is marked `[not evaluated in a dry run]`.
- **Stub the provider** to exercise the real flow. Put an executable named after the provider first on `PATH`; a provider is only a program that reads a prompt, prints text, and exits. Have it recognize each stage by the body's first heading and edit the report the way a real agent would. Run it in a scratch repository whose `origin` is a local bare repository, with `HOME` pointed at an empty directory so that no messaging route or voice is configured, and with `PLAYA_DRY_RUN=1` and `CLAUDINE_RENDEZVOUS_REPORT=false`. Every route can then be driven to completion in seconds, and nothing is pushed.
- **To stop before the agent launches**, which is how a lifecycle-only probe is written, end the `start` event with an `error`.
- **`just test-prompts shipped_prompt_contract::`**, run from `claudine/`, checks every file under `prompts/`: schemas parse, expressions parse, and no lifecycle value nests a brace span inside a string literal. Run it after any change to a prompt.
- Claudine's banner for each stage says whether it launched `Interactive`, which a stub run does show. A stub cannot show that an interactive session behaved, or that `resume` works, because it has no session. Those need the L2 tmux harness (see the `rust-testing` and `biscuit-test-harness` skills).
::end-block
