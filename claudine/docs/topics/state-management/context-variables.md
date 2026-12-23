---
kind: canonical-documentation
---

# Context Variables

Context variables let a Markdown prompt use facts about the machine and project
where it runs: today's date, the repository name, the current package, or the
operating system. **Darkmatter gathers these facts; Claudine makes them available
when composing a document.**

Each variable starts with `ctx.`. Put it inside `{{ … }}` to insert its value
into the composed text:

```markdown
Today is {{ ctx.today }}.
Repository: {{ ctx.repo || "no repository detected" }}.
```

The braces are replaced with the expression's result. In the second line,
`||` supplies fallback text when the repository name is missing or empty.
See the [Expression Engine](expression-engine.md) guide for the expression
syntax and other ways to use values.

## Find a variable and inspect its value

Start with the list of available variables:

```sh
claudine context
```

The report has three columns: **Property**, **Type**, and **Description**. It
explains the available variables without gathering live machine or project
information.

To see their values in your current environment, run:

```sh
claudine context --values
```

This keeps the Property and Type columns and replaces Description with
**Value**. It gathers one snapshot and uses it throughout the report. A variable
with an unavailable value remains visible as `null`.

Both reports print one heading and one table per category, in this order.
Within a category, variables appear in the order they are declared, and a
category with no variables is left out.

| Category | Examples |
|---|---|
| Invocation | `ctx.cwd` |
| Document | `ctx.self`, `ctx.id`, `ctx.last_updated` |
| Date and Time | `ctx.today`, `ctx.now`, `ctx.timezone` |
| Repository | `ctx.repo`, `ctx.branch`, `ctx.recent_commits`, `ctx.current_package`, `ctx.area` |
| File Changes | `ctx.dirty_files`, `ctx.staged_files`, `ctx.merge_conflicts` |
| Languages | `ctx.programming_language`, `ctx.package_manager` |
| Documents | `ctx.docs_readme`, `ctx.docs_skill` |
| Operating System | `ctx.os`, `ctx.os_distro`, `ctx.os_version` |
| Hardware | `ctx.cpu_cores`, `ctx.gpu`, `ctx.memory_total` |
| Network | `ctx.tailnet`, `ctx.gateway` |
| Agent | `ctx.agent`, `ctx.model` |

The command is the complete reference; this table is a starting point.

Categories only arrange the report; they do not decide what is captured.
Composition still gathers just what a document reads: `ctx.branch` and
`ctx.recent_commits` share the Repository heading, but a document that reads
only `ctx.branch` does not collect commit history.

## Understand the types and missing values

The **Type** column describes the kind of value a variable provides:

| Type label | Meaning |
|---|---|
| `string` | Text, such as a repository name. |
| `boolean` | `true` or `false`. |
| `number(integer)` | A whole number, such as a CPU core count. |
| `date`, `datetime`, `time` | A date, a date and time, or a time value. |
| `string[]` | An array of text values, such as package names. |
| `object` or `object[]` | Structured properties, or an array of structured objects. |

A variable can be unavailable even though its Type column says `string` or
`number(integer)`. Whether a value is required is recorded separately in the
schema; optional values may be `null`. Some variables use an empty string or
empty array when there is nothing to report.

Provide a fallback when an absent value would make the prompt confusing:

```markdown
Package: {{ ctx.current_package || "no package selected" }}
GPU: {{ ctx.gpu || "no GPU detected" }}
```

Fallbacks apply to all falsy values, including zero and `false`, not just
`null`. See [Truthiness](expression-engine.md#truthiness) before using a fallback
for a number or boolean.

Arrays remain arrays inside expressions, even though the values report displays
their elements separated by commas. You can use indexing and collection
functions on them.

## Binding time: eager `ctx`, lazy `current`

`current` has every key `ctx` has, and for those shared keys the two differ
only in *when* each key is evaluated. Under Claudine, `current` also has two
process-ID members, so it is a superset of `ctx`; `ctx` itself is never
extended. See [Process IDs in `current`](#process-ids-in-current).

| Surface | Binding |
|---------|---------|
| `ctx.<key>` | Eager — evaluated once for each composition run and shared by that run |
| `current.<key>` | Lazy — the same key as `ctx.<key>`, observed once per lifecycle event (in a document body, once per expression). This holds for every key the two share |
| `current.claudine_pid`, `current.agent_pid` | Lazy — Claudine's own members, with no `ctx` counterpart; see [Process IDs in `current`](#process-ids-in-current) |
| `env.<key>` | Eager — the map the document captured when it started; it does not change during that document's lifecycle |

**`ctx` is evaluated once for each composition run.** A composition run is one document being composed and executed: a document invoked directly or adopted through `proxy`, each sequence step (a concurrent group shares one capture until a sibling re-enters), each loop iteration, and each retry or resume attempt. Transclusion does not start a run: a document and every file it includes share one `ctx`. `current` is observed once per lifecycle event.

A later run therefore sees what an earlier run changed: a `proxy` target, a
later sequence step, a later loop iteration, and a retried attempt each observe
the branch and the staged, dirty, and untracked files as they are when that
run starts, however many runs asked for them before. Only Git working state is
observed per run; the launch directory, the repository and its packages, and
host facts are observed once per invocation. The environment is captured once
per document (the launched document, each sequence step and group leg, each
`proxy` target) and shared by every run of that document; see
[Composition — One Environment per Document](../composition.md#one-environment-per-document).
See
[Composition — Launch-Anchored Prepared Context](../composition.md#launch-anchored-prepared-context)
for the parallel-group, `initialize`, and include rules.

For a shared key the spelling is a direct mirror: write `current.branch` for
the live value of `ctx.branch`. `current` does not contain a `ctx` or `env` member; a nested path
under it names no member and fails as an unknown path. `current_env` is not a
root: it is an ordinary frontmatter property, so `{{ current_env.HOME }}` reads
the document's `current_env` value, and `env.HOME` is the captured
environment.

**Fixed versus refreshable.** Lazy does not mean everything can change.
Repository metadata and topology (`repo`, `repo_root`, `packages`, `area`, and
the rest of the repository keys) are fixed by the request's repository
observation, captured once when the request is created, so `current.repo`
always reads what `ctx.repo` does. Only mutable Git and filesystem facts
refresh from one event to the next: `branch`, recent history (`recent_commits`),
and `dirty_files` and the other working-tree keys.
The invocation directory and the root document's identity (`cwd`, `self`,
`hash`, `id`, `sid`) are request-owned and never refresh either.

**Variable and function pairs.** Expression functions are evaluated lazily, at
call time. When a context variable and a function share a name they share one
output format: the variable is the eager snapshot and the function is the lazy,
parameterized form. `ctx.recent_commits` holds the last 10 commits captured at
the start of the run; `recent_commits(count)` walks the newest `count` commits
when the call is reached. Each is described in its own catalog, and each
description names the other, so `claudine context` shows the variable and
`claudine context --expressions` shows the function.

Under Claudine, `current` is a Darkmatter reserved root served by the
invocation's refresh capability: a key that capability does not
hold renders `null` with a `PartialRuntimeCapture` diagnostic rather than
probing the host. Their primary use is inside lifecycle events, where state may
have changed since launch — see
[Lifecycle — Binding Time: Early vs Late](../flow-control/lifecycle.md#binding-time-early-vs-late)
and
[Composition — Launch-Anchored Prepared Context](../composition.md#launch-anchored-prepared-context).

## Process IDs in `current`

Claudine adds two members to `current` so a lifecycle event can record or
announce which processes ran the work: the Claudine process itself, and the
agent (provider) process it started. For example, this `finalize` logs both
IDs, but only when an agent actually started:

```yaml
---
finalize:
  - when: "current.agent_pid != null"
    then:
      - append_line: ["runs.log", "claudine {{ current.claudine_pid }} ran agent {{ current.agent_pid }}"]
---
```

| Member | Type | Holds |
|---|---|---|
| `current.claudine_pid` | number, never `null` | The process ID of the Claudine process running the workflow. |
| `current.agent_pid` | number or `null` | The process ID of the provider process **this attempt** started; `null` until it has started, and wherever no provider runs. |

These are not context variables: `ctx` has no PID keys, `claudine context`
does not list them, and `current` has no `ctx` or `env` member to nest
them under. They exist only where Claudine runs the document; Darkmatter's own
`md` command, and any other host, has no `claudine_pid` or `agent_pid`
member. Claudine declares them in its
[registration](../schemas.md#what-claudine-adds-to-expression-checking).

**`claudine_pid` comes from the running process, never the environment.**
A `CLAUDINE_PID` or `AGENT_PID` variable set before launch supplies neither
member. Claudine still sets `CLAUDINE_PID` in the provider's environment, as
it always has (see
[CLI Switches in Wrapped Execution](../wrapped-execution-switches.md#pid-distinction));
an expression reads `current.claudine_pid`, not `env.CLAUDINE_PID`.

**`agent_pid` belongs to one attempt.** An attempt is one launch of the
provider for one document. Its value is `null` until that attempt's provider
starts, then the started process's ID through the attempt's terminal events
(`success`, `failure`, `cancelled`, `finalize`) and the owning document's
loop gate and loop condition. A `failure` caused by an error after the
provider started still reads it. The event's name alone does not say whether
a provider started, so test the value. It is `null`:

- in the composed body and frontmatter, which are composed before launch, and
  in a `--dry-run` preview (see
  [Composition — Dry Run](../composition.md#dry-run));
- in `initialize`, `start`, and `blocked`, which fires only before any
  provider launched, and the `finalize` after it;
- in a `failure` or `cancelled` reached after `start` when no provider
  started, and the `finalize` after it: the spawn failed, or the run was
  cancelled before it;
- after a [controlled launch](../signal-handling.md#controlled-launches-pi-rpc-codex-app-server)
  that never became ready is replaced by its fallback and the fallback cannot
  start. That run ends in `failure` and `finalize`, not `blocked`, because the
  first provider did start; until then the value is the first provider's ID,
  and a fallback that starts publishes its own;
- in a system prompt, which is composed before launch too, and in the
  provider memory file a direct wrapper runs as its harness document (for
  example, `.goosehints` under `claudine goose "…"`), whose frontmatter can
  still read `current.claudine_pid`:

  ```yaml
  ---
  timeout: "{{ current.claudine_pid > 0 ? '60s' : '5m' }}"
  ---
  ```
- in a sequence's or group's own events and loop, which own no provider;
- in a sequence task's `when:` guard and its values (`with:`, a group's
  `variables:`, a `timeout:`), which are read before the task starts
  anything, and in a task's prompt document while it is composed;
- in a sequence task that runs no provider.

For example, a task can hand the wrapper's ID to its prompt; the prompt
reads it as an ordinary value:

```yaml
sequence:
  - name: report
    prompt: ./report.md
    with:
      wrapper: "{{ current.claudine_pid }}"
```

**Each attempt starts empty.** A `retry`, a `resume`, a `proxy` target, a
`prep` target, and every loop pass after the first are new attempts: each
reads `null` until it starts its own provider, and none sees an earlier
attempt's or a caller's process. When a `prep` target returns, the caller's
later actions read the caller's own value again. Legs of a group running at
the same time each read their own provider.

| Moment | `current.agent_pid` |
|---|---|
| attempt 1 `start` | `null` |
| attempt 1 `failure` (its provider was 4101) | `4101` |
| attempt 2, after `retry`: `start` | `null` |
| attempt 2 `success` (its provider was 4188) | `4188` |

**It is a record, not a handle.** After the provider exits, `agent_pid` still
names the process that ran. That process may be gone, and the operating
system may have given the ID to another process, so do not treat the value as
proof that anything is still running.

**Guard or fall back before using `agent_pid` as a number.**
`current.claudine_pid` is never `null`, so `min(current.claudine_pid, 5)`
type-checks as it is. `current.agent_pid` may be `null` (rendered as empty
text), so give it a fallback such as `current.agent_pid || 0`, or skip the
actions with `when: "current.agent_pid != null"`. A `when:` guard decides
whether actions run but does not narrow the type of a `current` member, so a
function call inside the guarded branch still needs the fallback:

```yaml
success:
  - when: "current.agent_pid != null"
    then:
      - info: "agent {{ current.agent_pid }} done; larger PID: {{ max(current.agent_pid || 0, current.claudine_pid) }}"
```

Bare `current` is an object listing every member, the built-in keys and these
two, each as a `null` placeholder; it observes nothing. A member read that the
running host cannot answer renders `null` with a `PartialRuntimeCapture`
warning; reading `agent_pid` never launches anything.

Read a member with the dotted path, `current.claudine_pid` or
`(current.claudine_pid)`. A bracket or member step on bare `current`, such as
`current['claudine_pid']` or `(current).claudine_pid`, selects from that
listing and reads its `null` placeholder. The checker types it `null` too, so
`min(current['claudine_pid'], 5)` is refused before launch and
`when: "current['claudine_pid'] != null"` is always false.

**A misspelled member stops the run with its own code.** A dotted read of a
member `current` does not have, such as `current.claudine_pidd`, fails
instead of rendering empty. Its `err.code` is
`expression/unknown`, with the full path in
`err.detail.name` and `err.detail.what: member` (`--dry-run` reports such a read in a body or frontmatter
as `expression/unknown`, the code the editor shows as you
type). The code and path are the same wherever the read is: a task's
`when:`, `with:`, `timeout:`, or a group's `variables`; a lifecycle guard
or action; a `prep` call's `with:` or the document it runs (its body, a
`::block`/`::file`/`::code` condition, a `::map`/`::filter` callback); a
loop's `while`, `until`, templated `max`, or `action`. A sequence's
`failure` handler can tell it apart from any other failure, for example one
raised by a task's `when:` guard:

```yaml
failure:
  - when: "err.code == 'expression/unknown'"
    then:
      - append_line: [run.log, "misspelled {{ err.detail.name }}"]
sequence:
  - name: report
    when: "current.claudine_pidd > 0"
    prompt: report.md
```

A document handles it the same way. Here the misspelled read is in a
`start` guard, so `failure` runs and the log line reads
`misspelled current.claudine_pidd`:

```yaml
---
start:
  - when: "current.claudine_pidd > 0"
    then:
      - info: "wrapper is running"
failure:
  - when: "err.code == 'expression/unknown'"
    then:
      - append_line: [run.log, "misspelled {{ err.detail.name }}"]
---
```

Which handler runs follows the usual routing: a failure during setup
(`initialize`, `start`, a task, a `prep` call) reaches `failure` (or
`blocked` when a sequence's preparation refuses before it starts), and then
`finalize`. A failing `success` action reaches only `finalize`, whose `err`
carries the same code and path. A loop inside a sequence (an inline
sequence's or a group's) fails like a task, so the enclosing `failure`
runs. The loop of a document or of a sequence document itself is different:
a `while`, `until`, or `action` that fails after a pass ends the loop
without running that pass's events again, and a templated `max` fails
before any event; the error the run reports still has this code.

Shell commands cannot
read `current` at all, the PIDs included, because their bytes are approved
before any event runs; a `when:` guard that reads them needs no shell
approval (see
[Lifecycle — The `shell` exception](../flow-control/lifecycle.md#the-shell-exception)).
Which events see which value, with a diagram, is in
[Lifecycle — Process IDs in events](../flow-control/lifecycle.md#process-ids-in-events).

## Use project information in a prompt

The repository context comes from where the workflow was launched. A prompt
stored outside that repository can still read its name through `ctx.repo`.
Reading the repository name does not require also referencing a Git variable
such as `ctx.branch`.

`ctx.area` identifies the current package or package area within a monorepo—a
repository containing multiple packages. It is empty at the repository root
and outside a monorepo. For display, use:

```markdown
Scope: {{ ctx.area || "whole project" }}
```

Context variables also work in conditions. This block includes its instructions
only when the current repository is a monorepo:

```markdown
::block when="ctx.is_monorepo"
Check which package this task affects before editing.
::end-block
```

These values describe the captured environment; they are not a continuously
refreshing view. Composition can gather only the groups referenced by the
document, while `claudine context --values` gathers the report's full snapshot.

## If a variable name is misspelled

Claudine checks context references during composition preparation. A typo such
as `{{ ctx.toady }}` can produce a warning suggesting `ctx.today`. The diagnostic
is non-fatal and is suppressed by `--silent`; it does not change how missing
values resolve during expression evaluation.

## Implementation reference

The remaining sections are for contributors adding or maintaining variables.

### Where descriptions and values come from

The context catalog is derived from Darkmatter's built-in `ctx` namespace
(`darkmatter/registration/ctx.yaml`), typed by its
[context-variables partial](darkmatter/registration/partials/context-variables.yaml).
It supplies each variable's name, type, description, required/generated flags,
any default, and its report category: the one `category(...)` written on the
variable in the partial. The `categories:` list in `ctx.yaml` names the
headings and their order, and Darkmatter refuses a built-in `ctx` whose list
is missing or whose member has no listed category, or more than one.

`context_variable_descriptors()` exposes those records in declaration order,
and `context_variable_groups()` groups them by category in list order. The
first access reads the prepared global catalog and caches the result; it does
not capture runtime context or read a schema file from disk. Descriptors implement the shared
`Described` trait for exact lookup, suggestions, and error descriptions.

Actual values are collected by the
[capture modules](../../../../darkmatter/lib/src/markdown/compose/context/capture/)
and stored in `ComposeContext` as named JSON values. The
[CLI context command](../../../cli/src/commands/context/mod.rs) combines these
values with descriptors for the live report.

The compose cache deliberately excludes volatile `memory_used` and
`memory_avail` values from its context hash. See
[cache hashing](../../../../darkmatter/lib/src/markdown/compose/cache/hashing.rs).

### How to add a context variable

1. Declare it in the shared `context` type of
   `darkmatter/registration/partials/context-variables.yaml` with an accurate
   type, description, and applicable flags or default.
2. Give it one `category(...)` from the `categories:` list in
   `darkmatter/registration/ctx.yaml`, after its other markers, for example
   `"string[](generated; required; category(File Changes)) -> …"`. Add a
   heading to that list, in display order, when no existing one fits.
3. Populate its runtime value in the appropriate capture module, including
   handling unavailable data and capture-group selection.
4. Regenerate the shipped artifacts with `just shipped-schemas` from the
   repository root, then run the relevant catalog and capture tests.

The schema name and captured key must match exactly. The CLI reads the catalog,
so its report needs no separate variable entry.

### What the tests check

| Test | What it checks |
|---|---|
| `projected_descriptors_match_base_schema` | Descriptor metadata matches the schema. |
| `categories_follow_the_prepared_annotations` | Each variable's category is its one listed `category(...)`, and the groups hold every variable once, in list and then declaration order. |
| `every_descriptor_has_a_captured_runtime_key` | Catalog names and captured keys match in both directions. |
| `capture_shape_matches_projected_type` | Captured values have the expected general JSON shapes, allowing `null` for optional variables. |
| `values_report_captures_context_exactly_once` | The live report reuses a single capture. |

Context descriptors currently have no example records. These checks validate
metadata and captured shapes; they do not prove every description correct or
every possible machine configuration covered. See [Drift Control](drift.md)
for the broader guarantees and limitations.
