# Claudine Timeouts

This is the canonical reference for the two timeout rules Claudine enforces
when wrapping a provider CLI (`claudine claude` / `codex` / `opencode` / ...
and the composition pipelines `compose`, `inline-compose`, `sequence`).
Other docs link here rather than duplicating definitions.

## Overview

Claudine enforces **exactly two timeouts**, both evaluated by a single
timeout ticker in the wrapper process:

| Name | What it measures | Built-in default |
|---|---|---|
| `timeout` | Wall-clock budget from child spawn | none (opt-in) |
| `step_timeout` | Stream-silence budget since the last activity — or since child spawn, while there has been none | `30m` |

Both rules feed the same termination path: the ticker sends a
termination request into the wait loop, which sends `SIGTERM` to the child
process group, waits a 10-second grace period, then escalates to
`SIGKILL`. The synthesized `session_end` JSONL event records the breach as
`error_kind: "timeout"` or `"step_timeout"`. There is no third "subagent"
or "stream-idle" rule; any silence kill is a `step_timeout`, and
stuck-subagent detail is surfaced in the rendered error block, not in a
separate exit reason.

The two-rule design replaces the previous matrix of
`CLAUDINE_SUBAGENT_*` and `CLAUDINE_STREAM_IDLE_*` knobs with one
vocabulary that flows uniformly through CLI flags, markdown frontmatter,
and env-var defaults.

## `timeout` (wall-clock)

`timeout` is a hard ceiling on how long the wrapped child may run, measured
from the moment Claudine spawns it.

- **Formula.** The ticker fires when `now - started_at >= timeout`.
- **Resets.** Nothing resets it. Tool calls, subagent activity, and
  reasoning chunks all leave the wall-clock alone; the ceiling is absolute.
- **Default.** None. The rule is opt-in: if neither CLI, frontmatter, nor
  env supplies a value, no wall-clock kill ever fires.
- **Exit reason on breach.** `timeout`.

**Worked example.**

```
12:00:00  child spawned                   started_at = 12:00:00
12:00:30  --timeout 5m supplied           ceiling    = 12:05:00
12:04:59  any activity                    ceiling unchanged
12:05:00  ticker observes breach          SIGTERM sent
12:05:10  grace period elapsed            SIGKILL sent
12:05:10  session_end recorded            error_kind = "timeout"
```

## `step_timeout` (stream-silence)

`step_timeout` is a silence deadline on the parent-stream channel. As long
as the child keeps emitting structured events at a healthy cadence, the
silence clock keeps resetting and the ticker stays asleep.

- **Formula.** The ticker fires when `now - silence_reference >= step_timeout`
  and the in-flight gate does not suppress. The **silence reference** is
  the most recent of three instants: the child's monotonic `started_at`
  (the spawn instant), the structured-event clock `last_event_at`, and
  the raw-byte clock `last_byte_at`. A provider whose structured events
  lag behind real progress therefore refreshes silence whenever bytes
  flow.
- **Resets.** Every parent-stream **activity event** advances
  `last_event_at`; every non-empty chunk of stdout/stderr bytes from the
  wrapped child advances `last_byte_at`. See
  [Activity vocabulary](#activity-vocabulary) below for the exact
  taxonomy.
- **Bounded from spawn.** There is no startup grace. Until real output
  exists the reference *is* the spawn instant, so a child that starts
  successfully and then emits nothing is killed on budget like any other
  silence. Non-whitespace bytes arriving before the first semantic event
  do move the deadline; whitespace-only output does not. See
  [Startup stalls](#startup-stalls).
- **In-flight gate.** When the structured stream reports in-flight tool
  calls (`in_flight`) or active subagents (`in_flight_subagents`), the
  rule is suppressed *unless* the in-flight item itself is stuck. See
  [Stuck-aware suppression](#stuck-aware-suppression).
- **Default.** `30m`. The default is intentionally large so that legitimate
  long-running tool calls (deep research, large test suites) finish without
  spurious kills. Overriding with a smaller value is the right choice when
  a session legitimately should not go silent for that long.
- **Exit reason on breach.** `step_timeout`.

### Activity vocabulary

Two independent activity clocks feed the silence reference, and the
child's spawn instant backs them both. The ticker uses the most recent of
the three on every evaluation.

#### Structured-event clock (`last_event_at`)

A parent-stream event refreshes `last_event_at` if and only if it lands as
one of the following [`SemanticEvent`](../../lib/src/stream/semantic.rs)
variants (the `SemanticEvent::is_activity()` predicate):

| Variant | Typical source |
|---|---|
| `OutputText` | Assistant text / `text` / `text_delta` / `assistant_text` |
| `Reasoning` | Provider reasoning chunks |
| `ToolCall` | A tool start (where the provider emits one) |
| `ToolResult` | A tool completion |
| `SubagentStart` | A subagent dispatch (where the provider emits one) |
| `SubagentStop` | A subagent completion |
| `FileChange` | A workspace edit notification |
| `PlanUpdate` | A todo/plan revision |
| `Info` | Step boundaries, tool progress markers, generic info lines |
| `Warning` | Provider-emitted warnings or malformed-line surfaces |
| `Error` | Terminal or non-terminal stream errors |
| `ProviderExtension` | Any unrecognised event the parser preserves verbatim |

The following variants are **envelopes** and do not reset the silence
clock: `SessionStart`, `TurnStart`, `TurnComplete`, `PermissionRequest`.

#### Raw-byte clock (`last_byte_at`)

Every non-empty chunk of stdout (and stderr for providers that emit
structured events on stderr) read from the wrapped child refreshes
`last_byte_at` **before** the bytes are handed to the semantic parser.
This is a provider-agnostic activity signal that protects against false
silence kills on providers whose structured stream is sparse enough that
`last_event_at` can lag behind real progress (notably OpenCode — see
[Provider-specific stream variants](#provider-specific-stream-variants)).

Bytes that contain no non-whitespace characters are ignored so a child
that flushes blank lines cannot look infinitely active. The heartbeat
fires at the byte-stream layer, so partially buffered output (provider
mid-flush) also refreshes the clock. A child that is truly stuck
producing zero bytes still allows `step_timeout` to fire normally; the
byte heartbeat does not mask genuine hangs.

One kind of line is excluded: on a launch driven by a control session
(Pi's `--mode rpc`, Codex's `app-server`), a reply to a command Claudine
itself sent — the readiness check, the task, a steering message, a
settlement check — is
control traffic, not agent progress, so it does not refresh
`last_byte_at`. Sending a steering message therefore never postpones a
silence kill.

### Stuck-aware suppression

The in-flight gate is **not** an absolute suppression. The ticker
classifies each in-flight tool or subagent as *active* or *stuck*:

- **Active.** `now - last_progress_at < step_timeout`. The tool/subagent
  has produced a recent progress event (or was started recently) and is
  presumed healthy.
- **Stuck.** `now - last_progress_at >= step_timeout`. The tool/subagent
  has not produced any progress within the silence budget.

Suppression rules:

1. If at least one in-flight item exists and **all** in-flight items are
   active, the silence rule is suppressed.
2. If any in-flight item is stuck, the silence rule is allowed to fire
   and the breach message enumerates the stuck items.
3. If no in-flight items exist, the silence rule is evaluated normally
   against `last_event_at` (this is the path most provider runs follow).

This suppression depends on the provider populating `in_flight` /
`in_flight_subagents`. See
[Provider-specific stream variants](#provider-specific-stream-variants)
for cases where a provider's stream does not feed this state and the
gate is effectively bypassed.

**Worked example (Claude-style provider with rich start/stop events).**

```txt
12:00:00  child spawned                                         last_event_at = 12:00:00
12:00:01  ToolCall: Task (rust-developer)                       last_event_at = 12:00:01
                                                                in_flight_subagents={B}
12:00:02  SubagentStart id=B                                    last_event_at = 12:00:02
                                                                B.last_progress_at = 12:00:02
12:00:03  ...stream goes silent while subagent works...
12:30:03  step_timeout budget met (30m)                         in_flight_subagents non-empty
                                                                B.last_progress_at age = 30m
                                                                B classified STUCK
                                                                step_timeout fires with stuck list
```

If the subagent had emitted any progress event during that window
(e.g., a `task_progress` Info line), `B.last_progress_at` would have
advanced and the gate would have continued to suppress.

### Startup stalls

Because the reference falls back to the spawn instant, the window between
a successful spawn and the child's first real output is **inside**
`step_timeout`, not outside it. This is the same rule, not a third one:
there is no startup duration, no additional configuration key, and no new
termination reason. A startup breach is `ProcessTermination::TimedOut`
with `error_kind: "step_timeout"` and follows the same
[termination path](#termination-path) as any other silence kill.

The in-flight gate cannot mask it either. That gate suppresses only while
a tool or subagent is in flight, and before the first tool or task start
nothing is — so it has nothing to suppress against while the child is
still silent.

The diagnostic distinguishes the two silences the one rule now covers:
a child that has produced nothing at all since it launched, versus a
child that produced output and then went quiet. `step_timeout_warn` reads
the same reference and draws the same distinction, so the warning can
never promise a deadline the kill rule would not enforce.

#### OpenCode plugin resolution and `@latest`

The reference incident (2026-08-30/31) is the operational shape this
bounds. OpenCode resolves its configured plugins and fetches the
models.dev catalog *before* it creates a session or emits any stream
event. A plugin declared as `<name>@latest` puts an npm registry lookup
on that startup path, so an unreachable or slow registry leaves the
process alive and completely silent. Three runs stalled for 30 minutes
each with nothing but OpenCode's own configuration-file loads recorded;
only the document's opt-in wall-clock `timeout` ended them.

Two things are different now. `step_timeout` bounds this class of stall
on its own, so a wall-clock `timeout` is no longer the only backstop. And
the durable operator fix is to **pin exact plugin versions** in the
OpenCode configuration rather than tracking `@latest`, which takes the
registry lookup off the startup path entirely.

Claudine does **not** mutate a user's OpenCode configuration. Bounding a
run is Claudine's job; rewriting the provider's own configuration file is
an operator action, and doing it silently on the user's behalf would be a
side effect they never asked for.

## Configuration sources and precedence

The same value can be supplied at four layers. Resolution is **strict
top-down**: the first source that supplies a value wins.

| Priority | Source | Example |
|---|---|---|
| 1 (highest) | CLI flag | `--timeout 2h` / `--step-timeout 45s` |
| 2 | Markdown frontmatter | `timeout: 2h` / `step_timeout: 45s` |
| 3 | Env-var default | `CLAUDINE_TIMEOUT=2h` / `CLAUDINE_STEP_TIMEOUT=45s` |
| 4 (lowest) | Built-in default | `timeout=None`, `step_timeout=30m` |

All values use the existing duration grammar (`30s`, `5m`, `2h`).
Setting an env var (or CLI flag, or frontmatter) to `0s` **disables** the
rule for this run.

**Worked example: same prompt, different layers.**

```sh
# 1. Frontmatter only — kill after 30s of silence.
$ cat prompt.md
---
prompt: ...
step_timeout: 30s
---

$ claudine compose prompt.md

# 2. Env override — without changing prompt.md, raise to 5m.
$ CLAUDINE_STEP_TIMEOUT=5m claudine compose prompt.md
# Frontmatter `step_timeout: 30s` still wins. Env only fills in when
# frontmatter is absent.

# 3. CLI override — wins over both.
$ CLAUDINE_STEP_TIMEOUT=5m claudine compose --step-timeout 10s prompt.md
# Effective step_timeout = 10s.

# 4. Disable — env value of 0s disables the rule when no higher source sets it.
$ CLAUDINE_STEP_TIMEOUT=0s claudine compose prompt-without-frontmatter.md
# Effective step_timeout = None. No silence kill ever fires.
```

## Configuration knobs

### User-facing timeouts

| Env var | Default | Purpose |
|---|---|---|
| `CLAUDINE_TIMEOUT` | none | Wall-clock budget when neither CLI nor frontmatter supplies one. Duration string (`30s`, `5m`, `2h`). |
| `CLAUDINE_STEP_TIMEOUT` | `30m` | Stream-silence budget when neither CLI nor frontmatter supplies one. Duration string. |

`CLAUDINE_TIMEOUT` and `CLAUDINE_STEP_TIMEOUT` are the **only two**
user-facing timeout env vars. They map 1-for-1 to the `timeout` and
`step_timeout` frontmatter properties (with environment-style
capitalisation). There is no third user-facing knob in this namespace.

Both values use the same `parse_timeout` grammar as frontmatter, so
`30s`, `5m`, `2h`, and `0s` all parse the same way.

### Internal cadence

The ticker evaluates both rules at a 5-second cadence. After a breach,
the wait loop sends SIGTERM and then waits 10 seconds before escalating
to SIGKILL. These internals are intentionally not part of the
user-facing surface; they are constants from the user's perspective and
must not be promoted to a third public timeout concept.

### Idle-flush cadence

A **second, separate ticker** runs `flush_if_idle`: it releases assistant
prose still sitting in the block buffer during a silence, and emits the
awaiting-subagent diagnostic described under
[Subagent diagnostics](#subagent-diagnostics-in-error-reports). Its cadence
and its silence window are one value, defaulting to `30s`.

| Env var | Default | Purpose |
|---|---|---|
| `CLAUDINE_IDLE_FLUSH_INTERVAL` | `30s` | How often the idle-flush ticker runs, **and** how long a held block must sit before a tick releases it. Duration string. |

This is a **render cadence, not a timeout rule.** It terminates nothing and
produces no `error_kind`; `timeout` and `step_timeout` remain the only two
rules Claudine enforces. Lowering it surfaces held prose sooner at the cost
of more wake-ups; raising it batches prose into fewer, larger flushes.

Cadence and window are deliberately a single knob rather than two, because
the window means *"held for at least one full tick"* — a window longer than
the cadence only spends ticks that cannot flush, and a shorter one buys no
granularity, since nothing between ticks can observe it.

Parsing follows the same `parse_timeout` grammar as the two timeouts and the
same fall-back posture as `CLAUDINE_WATCHDOG_INTERVAL`: the value is read
once when the ticker spawns, and an absent, malformed, or non-positive value
(including `0s`) takes the built-in `30s`. There is **no** `0s` disable
sentinel here — a zero cadence would be a spin loop, not a disabled rule.

The override exists because the flush is only observable end-to-end from a
real terminal. `level2_prompt_idle_flush_keeps_the_task_bar_in_tmux` drives
the real binary in a tmux pane, where an environment variable is the only
seam that reaches the ticker.

## Defaults and rationale

- **Why `timeout` has no built-in default.** The wall-clock ceiling is a
  policy decision specific to the workload (interactive shell, batch CI
  job, overnight refactor). Choosing one as a default would either cut
  off legitimate long-runs or feel arbitrary; opt-in is safer.
- **Why `step_timeout` defaults to `30m`.** A modern agent commonly runs
  long single tool calls (deep research, large file edits, test suites
  that take many minutes). The point of `step_timeout` is to catch *true*
  silence — the provider is no longer producing any stream events at all,
  not the absence of assistant text in particular. The in-flight gate
  ensures that long-running subagents (which produce parent-stream silence
  by design) are never killed by this rule; the wall-clock `timeout` is
  the correct tool for bounding total session duration.

## Frontmatter syntax

Both timeouts may be set in markdown frontmatter using the same names and
grammar as the CLI flags and env vars.

```yaml
---
timeout: 2h           # opt-in wall-clock ceiling
step_timeout: 30m     # silence ceiling (matches the built-in default)
---
```

In `sequence` documents, the same fields apply to each composition step.

### Warning variants

Two companion frontmatter-only fields raise non-fatal warnings *before*
the corresponding hard threshold fires:

- **`timeout_warn`** — wall-clock warning. Fires once when
  `now - started_at >= timeout_warn`.
- **`step_timeout_warn`** — stream-silence warning. Fires once per stall
  episode when the age of the
  [silence reference](#step_timeout-stream-silence) reaches
  `step_timeout_warn`. It reads the same reference as the kill rule, so
  it also warns during a startup stall and words that case as *no output
  at all since launch* rather than as an interruption of output that was
  already flowing. Activity ends the episode: once the reference advances
  past the recorded warning, the next stall is eligible to warn again.

Each `*_warn` value must be strictly less than its corresponding hard
threshold when both are present; `timeout_warn >= timeout` and
`step_timeout_warn >= step_timeout` are rejected at parse time. A `*_warn`
set without its corresponding hard threshold is legal — Claudine prints
the "no hard threshold" message variant and never terminates the run on
that warning alone.

```yaml
---
timeout: 2h
timeout_warn: 1h            # warn at 1h, kill at 2h
step_timeout: 30m
step_timeout_warn: 10m      # warn at 10m of silence, kill at 30m
---
```

See the [Composition](composition.md#timing-surface) Timing Surface
section for the exact wording of the warning lines.

### What is refused before launch

The four fields are judged on the values the run launches with: after
`{{ … }}` interpolation, schema defaults, a task's `with:` values, and
`key=value` setters. So `duration: 5m` with `timeout: "{{ duration }}"` is
the same `timeout: 5m` as a literal. Before the provider starts, a run
refuses:

| Value | Example | Error code |
| --- | --- | --- |
| not text, or empty | `timeout: 5`, `timeout: ""`, `timeout: "{{ 1 + 1 }}"` | `parameters/invalid-type`, `parameters/invalid-value`, `parameters/malformed-path`, `parameters/missing`, `parameters/missing-file`, `parameters/removed`, `parameters/unknown`, `system/file/not-readable` |
| not a duration, `null`, or zero | `timeout: banana`, `timeout:`, `timeout: 0s` | the typed cause classification |
| a step timeout above the timeout | `timeout: 5m` with `step_timeout: 6m` | the typed cause classification |
| a warning not below its timeout | `timeout: 5m` with `timeout_warn: 5m` | the typed cause classification |

Zero is invalid only in frontmatter: `CLAUDINE_TIMEOUT=0s` turns the rule off,
and an environment value that does not parse is ignored.

`--dry-run` reports each known refusal at its field. For example,
`interactive: true` with `timeout: 25s` and `step_timeout_warn: banana`
reports the interactive conflict at `timeout` and the malformed duration
at `step_timeout_warn`. Each relationship is checked when both durations
are known and valid. A value that depends on a launch-time result, such as
a field the document's own `initialize` rewrites, is reported as `not checked`.

## Termination path

When either rule fires, the ticker sends a termination request
into the same channel that the wait loop already monitors for early
termination signals (rate limits, completed-but-hung detection). The wait
loop then runs the standard escalation:

1. **SIGTERM** to the child process group.
2. **Grace period** (10 s).
3. **SIGKILL** to the child process group if it has not exited.

This reuses the existing `wait_with_signal_and_early_termination` plumbing
in `claudine/cli/src/commands/wrap/exec.rs`, so user-driven SIGINT
handling, rate-limit termination, and timeout-initiated termination all
share one path. User SIGINT (Ctrl+C) continues to surface as the existing
`exit_code: 130` flow — it is not a timeout event.

After termination, `apply_early_termination_to_summary` rewrites the
synthesised `session_end` JSONL event with the corresponding
`error_kind`:

| Reason | `error_kind` in summary |
|---|---|
| Wall-clock breach | `timeout` |
| Stream-silence breach | `step_timeout` |

Durations in these messages always carry a unit: `59s`, `2m`, `59m59s`,
`1h0m`. A bare number never appears.

A double-fire guard ensures only the **first** breach wins, even if both
rules would expire on the same tick.

## Waiting for the stream readers after the agent exits

A structured run reads the agent's stdout and stderr on two reader threads.
The stdout reader parses each line and renders assistant text; the rendered
frames are queued for the terminal rather than written by the reader (see
[A terminal that stops accepting output](#a-terminal-that-stops-accepting-output)).
When the agent exits, Claudine stops its process group and then
waits for both readers to finish, because the run's summary (result, cost,
`error_kind`) comes from the stdout parser.

This wait is an **internal cleanup budget**, not a third timeout rule. The two
rules above (`timeout`, `step_timeout`) bound the agent while it runs; the
bounds here apply only after it has exited, cannot be configured, and never
turn a run's outcome into a timeout by themselves. Everything after the exit
shares one clock:

```mermaid
sequenceDiagram
    participant W as wrapper (main thread)
    participant R as stream readers
    participant O as output worker
    W->>W: agent exits; stop its process group
    Note over W: shared clock starts here
    W->>R: join stdout and stderr readers (5 s / 120 s bounds)
    R-->>W: parser summary, or a timeout / panic outcome
    W->>O: queue warnings, trailer, summary
    W->>O: drain until the shared clock runs out
    W->>W: freeze the summary, publish one session_end
```

That wait has two bounds, chosen by what the reader is doing:

| Reader state | Bound | Why |
|---|---|---|
| Blocked reading its pipe for at least 250 ms, before EOF | 5 s | Another process can inherit the pipe and hold it open forever. More waiting would not help. |
| Handling a line it already read, or past EOF | 120 s | The reader is making progress. Usually it is writing a large final message to a terminal that is slow to accept it. |

```mermaid
stateDiagram-v2
    [*] --> Waiting: pull next line
    Waiting --> Processing: line read
    Processing --> Waiting: pull next line
    Waiting --> EOF: pipe closed
    Waiting --> TimedOut: 5 s after exit, blocked 250 ms
    Processing --> TimedOut: 120 s after exit
    EOF --> TimedOut: 120 s after exit
    EOF --> Joined: final render done
```

Both bounds count from the same instant, just after the process-group
teardown. A reader that finishes a slow line and then blocks on a pipe that
is still open times out 250 ms later if 5 s have already passed. The 250 ms
settle exists because a reader moving between two buffered lines is briefly
in a read too, and must not be mistaken for one blocked on a held pipe.

The bounds are constants, not configuration. The 120 s bound allows more
cleanup time than the old 5 s join while keeping the wait finite. Historical
event timestamps show delayed processing but do not measure the exact
post-exit stall duration. The join alone does not keep a blocked terminal
from hanging the wrapper, though: the
trailer and warnings that follow it are written too, and that is what the
output worker below bounds.

### Outcomes

| Outcome | Summary | Shown on stderr |
|---|---|---|
| Reader finished | The parser's real summary | Nothing |
| Reader panicked | `error_kind: parse_failure`, message `Stream parser thread panicked: <panic message>` | The run's error |
| Timed out after parsing every line (stuck in its final render) | The parser's real summary; the agent's exit code is kept | A warning that the output may be incomplete |
| Timed out with lines still unparsed | Preserve any established provider failure; otherwise native exit 0 selects `error_kind: claudine_completion_delayed` | A subordinate warning naming the observed pipe wait or unfinished cleanup |

A reader timeout never makes a run succeed or hides why it failed. For a
reader that stalled while still holding its parser, what the provider had
already reported decides the outcome:

| The run | Reported |
|---|---|
| Exit 0 and a completed result | Success, exit 0, with a warning that output may be incomplete |
| Exit 0, result says it failed | The provider's error, exit 0 kept, plus the warning |
| Exit 0 and no result yet | `claudine_completion_delayed`; no result is invented |
| Nonzero exit or interrupted | The exit code is kept; with no result read, `exit_failure` (or `interrupted` for exit 130). A published answer and session are retained |
| Provider timeout, rate limit, or other early termination | That cause; it is applied after the reader is settled |

A reader that really panicked stays `parse_failure`, unless the provider timed the run out first.

A stderr reader that panics or times out shows a warning and contributes no
captured stderr. It does not change the summary.

The captured and inherited spawn paths use the same two bounds, the same
shared clock, and the same wording. Their warning is queued for stderr on the
output worker described below, so it shows with tracing off and is never
written by the thread that settles the run. Their readers are tracked the same
way:

- **Captured:** the capture buffer is shared with the reader thread, so a
  reader that panicked or was abandoned still yields what it had collected.
  The result is marked incomplete. The captured response and any stderr the
  failure report will not show are queued too, and the attempt waits for them
  at most 120 s before its lifecycle continues. A `compose` attempt reports
  both on its outcome's `output_status`: `partial_capture` with the reader's
  warning, and `delivery_incomplete` when the terminal had not taken the
  response by the end of that wait or refused part of it with a write error.
- **Inherited:** forwarded lines are queued on the output worker, so a
  terminal that stops accepting them cannot hold the forwarder or the
  wrapper. A forwarder still reading at the cutoff (a descendant holding the
  pipe) has its later lines refused. Output the terminal did not take,
  including a line it refused with a write error, is a
  warning, never a provider failure: the child's exit code and termination
  stand. A `compose` attempt carries the warning on its outcome's
  `output_status` as `delivery_incomplete`, beside the provider's own exit
  code and failure classification. An interactive run with both streams
  inherited forwards nothing, so none of this applies to it.

For example, if the agent exits 0 while the terminal takes 30 s to accept
its last screen of Markdown, the reader is handling output rather than
waiting on its pipe, so the 120 s bound applies. The run finishes with the agent's own result and exit code.

### A terminal that stops accepting output

A terminal that stops reading blocks a write in the kernel, and nothing can
interrupt that write from outside. If the stdout reader made it from inside
the stream parser's callback, the parser would stall holding the only copy of
the run's result, and every later write (warnings, trailer, summary) would
queue behind the same lock.

So no thread that parses or settles a run writes to the terminal. Every
terminal write is a whole frame queued on one **output worker** thread, and
queueing never blocks:

```mermaid
flowchart LR
    R[readers: rendered stdout, provider stderr, forwarded lines] -- frames --> Q[(bounded queue)]
    M[main thread: warnings, captured response, trailer, summary] -- frames --> Q
    Q --> W[output worker] --> T[terminal]
    M -- drain until the shared clock --> W
```

- **Order and bytes are unchanged** for a terminal that keeps up.
- **The wait is bounded.** After the readers are joined, the wrapper waits for
  the worker until the same 120 s clock the readers were joined against, and
  again after the trailer. If the worker is still writing when the clock
  runs out, delivery is *disabled*: the worker is abandoned, queued frames are
  discarded, and later frames are refused immediately. Nothing starts a
  second writer, and the process exits without flushing a stdout the stuck
  thread may hold.
- **A write error is lost output.** A terminal that refuses a frame with an
  error, such as a closed pipe, returns at once rather than stalling, so the
  queue empties and the wait ends normally. The worker counts each refused
  frame in `failed_writes` and keeps writing later frames, since a closed
  stdout says nothing about stderr. Every consumer treats that count like
  any other loss: an inherited run gets the forwarding warning, a captured
  attempt reports `delivery_incomplete`, and a structured run reports it on
  its attempt and its `session_end` record. The agent's exit code, result,
  and verdict are unchanged. For example, a successful `claudine compose`
  whose stdout is a pipe nobody reads any more still exits 0, and its record
  has `output_incomplete.failed_writes` of at least 1.
- **The loss is recorded, not shown.** A terminal that stopped listening
  cannot show a warning about it, so a structured run writes its one
  `session_end` record only after the final answer and the trailer are queued
  and the final wait has ended. A stall that starts on the trailer is
  therefore on the record. When the run lost output or a reader did not
  finish, the record carries an `output_incomplete` object, omitted
  otherwise:

  ```json
  "output_incomplete": {
    "dropped_frames": 0,
    "rejected_frames": 0,
    "failed_writes": 0,
    "stalled": true,
    "reader_warnings": [
      "Claudine stopped waiting for the agent's output 120s after the agent exited: it was still being processed, most likely because the terminal was not accepting output. The run's result is kept; its output may be incomplete"
    ]
  }
  ```

  `reader_warnings` holds each reader warning in full (a timeout's cause, a
  stderr reader's panic message) and is empty when every reader finished.
  The record is written before lifecycle completion, and the lifecycle's own
  actions keep their own deadlines.
- **One worker serves the process.** A `compose` loop runs many iterations in
  one process. A terminal found stalled in one iteration stays disabled for
  the rest.
- **Diagnostics are frames too.** Once a wrapped run has created the
  process's output worker, every line Claudine writes on its own behalf is
  queued on that worker instead of written by the thread that produced it:
  Claudine's status, warning, and error lines, the budget warnings, the
  Ctrl+C notices, the `--perf` report, `--debug` and `RUST_LOG` tracing, the
  report of a panic, and the library's lifecycle-action, report, and
  messaging lines. A terminal that stopped reading therefore stalls only the
  worker, from the very first frame, not only after a drain has noticed. For
  example, a reader that panics while the worker is stuck still unwinds at
  once, and the run reports `parse_failure` with the panic message instead of
  a reader timeout. Frames keep the order they were queued in, so a terminal
  that keeps up shows the same bytes in the same order. Commands that are not
  wrapped runs, and anything a wrapped command writes before its first run,
  write directly as before.
- **Direct writers go quiet after a stall.** An abandoned worker is stuck
  inside a write that still holds the process's stdout or stderr lock. When
  delivery is disabled the worker also closes a process-wide terminal gate,
  and a diagnostic that would otherwise be written directly is skipped and
  counted in `rejected_frames`.
- **Memory is bounded.** The queue holds at most 4096 frames and 8 MiB. Beyond
  that, whole presentation frames are dropped and counted. Provider bytes,
  semantic events, and the result are never queued here, so they are never
  dropped.
- **A reader past its cutoff is silent.** Once the wrapper settles the
  summary, a reader still running has its output and lifecycle events
  discarded, so it cannot write into the next iteration or emit events for a
  finished run. This covers both readers of a structured run (the provider's
  stderr passthrough included) and both forwarders of an inherited run.
  Structured runs wait for both stdout and stderr under the shared reader
  deadline before freezing publication. For example, an OpenCode model error
  written to stderr still reaches the caller when stdout reaches EOF first.
- **A stalled reader still leaves its result.** Parsing a line and acting
  on it are two steps. The reader first lets the provider's parser handle the
  whole line, holding back the events it produces. Once the provider has
  reported a result or a terminal error, the reader then publishes the
  parser's own finalized summary: the answer, session id, usage, and the
  provider's verdict, such as Claude's unfinished sub-agents. Only after that
  does it render the held events, log them, and run their lifecycle hooks.
  A reader that stalls anywhere, including in a hook or logging callback for
  the completion event itself, has therefore already left the complete
  outcome. If the reader is still holding its parser at the cutoff (for
  example, a hook is still running, or a tool the agent started keeps the
  output pipe open after the result), the run reports that summary as normal
  finalization would:

  ```mermaid
  sequenceDiagram
      participant R as Reader
      participant P as Provider parser
      participant S as Sink (render, log, hooks)
      participant W as Wrapper
      R->>P: feed the result line
      P-->>R: events, held back
      R->>W: publish the parser's summary
      R->>S: deliver the held events
      Note over S: a hook blocks here
      W->>W: cutoff: report the published summary
  ```

  | At the cutoff the reader had… | Child exit | Run reports |
  | --- | --- | --- |
  | parsed the result line | 0 | the full summary, success or the provider's failure |
  | parsed a line reporting a failure | nonzero | the provider's failure, with the real exit code |
  | not parsed a result, but a stderr bridge reported a terminal error | any | that provider error |
  | published nothing | 0 | `claudine_completion_delayed` |
  | published nothing | nonzero | `exit_failure` (or `interrupted` for exit 130) |

  For example, a Claude run whose `result` line reads as success while a
  sub-agent was stopped reports `incomplete_subagents` with the answer, even
  when the `turn_complete` hook never returns. Rows with a published result show
  the incomplete-output warning beside the result. A child that exits nonzero
  after a successful-looking result is never reported as a success. No result
  is built from lines the parser never handled, and a run is never reported
  as successful without the parser's summary.

Rendering a large final message was also slowed by font detection: each
Markdown block rebuilt the detected terminal options, and on iTerm2 each build
ran a `defaults read` subprocess. The detected font is now cached for the
process.

### What the stall looked like

When the agent has exited but its output stream is still being drained, the
wrapper's reader thread can stall inside the terminal write itself: it
renders each stream line and writes the rendered frame to the terminal from
inside the stream parser's callback, holding the parser while it does so. A
terminal that stops accepting output (observed locally by applying XOFF flow
control to a WezTerm pane on macOS) blocks the reader in the kernel write, with
the result line still unread. Before the output worker existed, the bounded
reader join (120 s for a reader caught processing) capped that wait, but the
main thread then wrote warnings, the trailer, and the summary through the same
output lock the abandoned reader held, so a permanently blocked terminal could
still hang the wrapper after the join. Separately, rendering a large final
message was slowed because each Markdown block rebuilt the detected terminal
options, and font detection could spawn a subprocess per block on the reader
thread. The blocked operation in the original incident remains unestablished:
XOFF was a controlled stand-in, one macOS host was measured, and no WezTerm
defect is claimed. Linux and Windows terminals were not sampled.

An answer appearing before an error did not mean the provider had failed.
The old join returned the same fallback for a reader timeout and a real panic.
That fallback marked the run as an error with "Stream parser thread panicked",
even when the child exited 0. The harness then returned 1 to the caller, so a
shell chain could stop after displaying the answer. A Codex answer could also
be recovered from its last-message file without clearing that false failure.
Reader timeouts now have their own classification, and a parsed successful
result survives delayed output delivery; a visible answer alone does not
replace the provider's completion verdict.

The original eleven recorded panic-message incidents include nine Claude runs
and two Codex runs. In the October 6 Claude incident, the provider's native
transcript recorded its final answer at 08:21:29.979 UTC and completed its
stop hook at 08:21:30.172. Claudine logged the false failure at
08:22:26.640994, that same answer at 08:22:26.641015, and the result at
08:22:26.641202. The answer therefore existed about 56.7 s before Claudine
logged it. Semantic logging followed rendering callbacks, so those timestamps
establish delayed processing without identifying the blocked operation.

A computation-only replay using six incident answers in reconstructed Claude
assistant/result envelopes measured 0.046–0.095 ms for JSON decoding, provider
parsing, and summary construction, and 1.24–3.18 ms for Markdown rendering
into a string. These are warmed means from an unoptimized development build
on one macOS host using the current implementation. The replay excluded
terminal writes, hooks, logging, actual signal matching, and accumulated
session state, and did not deliberately saturate the CPU. It therefore does
not establish the historical cause, but does not support ordinary final-answer
JSON decoding alone as an explanation for a delay of tens of seconds.

### Completion observations and retained prefixes

Structured stdout runs retain separate 256 KiB prefixes of the identified
answer and exact raw stdout bytes before parsing or callbacks. These diagnostic
prefixes do not limit normal parser answers. An empty identified answer is
`""`; an unidentified answer is null. Clipped or partial answers are incomplete.
Valid UTF-8 raw bytes serialize as a string; invalid UTF-8 uses
`{ "encoding": "base64", "data": "…" }` with standard padded base64.
Raw truncation reports omitted observed bytes, never unread pipe data.

The retained fields describe independent facts:

| Field | Unavailable | Available but incomplete | Complete |
|---|---|---|---|
| `response_text` / `response_complete` | Both null until an answer is identified | Original answer prefix with `false`, including clipped UTF-8 text | Identified answer with `true`; an empty answer is `""` |
| `raw_output` / `raw_output_complete` | Both null before bytes or EOF are observed | Exact byte prefix with `false`; invalid UTF-8 is base64 | EOF observed and no bytes omitted |
| `raw_output_truncated` | `false` | `true` only when observed bytes exceed the inline limit | `false` |
| `raw_output_path` | Null when capture is disabled or unavailable | Existing opt-in capture file; its presence does not prove completeness | Capture envelopes still omit original delimiters |

A Codex last-message file can identify answer text, but cannot establish a
provider verdict. An answer may therefore be complete while the transaction
remains unconfirmed. A complete raw stream also does not imply success: the
provider's verdict and native exit determine the outcome.

At reader cutoff, retained data and operation observations freeze. Late reader
activity cannot change that snapshot or submit events to a finished run.
Reader and settlement operations use coherent atomic tag/time pairs with
monotonic microsecond offsets. The output worker records active delivery
separately from queued frames and counters; a queued frame cannot replace the
operation of a blocked write. A delivery started before the current run is
marked explicitly. The shared cleanup clock and its budget are unchanged.

Opt-in `CLAUDINE_RAW_STREAM_DIR` capture files retain their envelope format
and persist until their owner deletes them. An existing path can be retained
without acquiring the reader's buffered writer. Because the envelope omits
original delimiters, even a successful flush does not prove byte-complete raw
coverage. Frozen flags stay conservative if a detached reader later writes.

Reader warnings report waiting for pipe data or unfinished cleanup. They do
not infer which process holds a pipe or why processing has stalled. Populated
lifecycle diagnostics remain planned below; the frozen observations are
currently carried by the execution result. They are not yet persisted as a
populated diagnostic in the session record or exposed through `err.detail`.
Stdout settlement now selects
`claudine_completion_delayed` only for native exit 0 without a published
verdict or stronger failure. `stream_reader_timeout` remains a subordinate
reader identity, never the primary stdout summary error.

The direct structured wrapper returns caller exit 1 when the settled summary
is failed but the provider exited 0. Native exit evidence remains 0 in the
summary and session record. Confirmed success with unfinished presentation
still returns 0, so a shell chain such as `claudine claude review && echo next`
continues only after a successful outcome. Populated diagnostic transport
remains planned.

### Planned: delayed Claudine completion

**Partially implemented:** settlement reports internal kind
`claudine_completion_delayed` when the cleanup deadline expires without a
confirmed provider completion verdict and native exit is 0. The typed
`ClaudineCompletionDelayed` diagnostic remains planned, with diagnostic code
`timeout.claudine_completion_delayed`. For example, an agent can exit 0 and
leave nonempty answer text while its completion record remains unprocessed;
that condition will carry the available answer instead of claiming a panic.

A parsed successful completion plus native exit 0 returns success when only
presentation is unfinished. A genuine provider failure, nonzero exit,
interruption, or actual reader panic retains its primary outcome. Answer
prose mentioning an error does not itself establish failure.

The planned diagnostic will expose available answer text and retained raw
provider output separately, with completeness/truncation flags, the native
exit code, cleanup timing, and the last observed Claudine operation. Raw output
may be JSONL; unread bytes cannot be presented as a complete response. Whether
to include CPU information in the diagnostic contract remains undecided; no
CPU utilization is sampled. CPU information cannot select the deadline or
establish the cause. The existing 120 s processing budget is unchanged.

Authors will handle this condition through the existing failure/finalize
diagnostic interface. Printing a retained answer will not convert an
unconfirmed transaction into success. An unhandled failure stops a sequence;
a group with `fail_fast: false` can handle an optional leg failure. Existing
loop continuation and lifecycle recovery rules still apply. See the [planned lifecycle example](flow-control/lifecycle.md#planned-delayed-completion-diagnostic).
This planned behavior does not change terminal delivery after abandonment.

## Timeouts inside containers

A task timeout is a failure, not cancellation. The task's `failure` handler gets
first chance to recover; an unhandled failure reaches its enclosing sequence or
group after child cleanup. An atomic group (`fail_fast: true`, the default)
stops admitting legs, cancels running legs that declare `cancelled`, and waits
for the rest before firing its own `failure` and `finalize`. A tolerant group
(`fail_fast: false`) handles leg failures, including timeouts, and lets other
legs finish. Its terminal events can inspect `group.failed` and
`group.legs.<name>.err`.

```yaml
group:
  name: optional-check
  fail_fast: false
  tasks:
    - name: check
      shell: just check
      timeout: 45s
  finalize:
    - warn: "Failed checks: {{ as_csv(group.failed) }}"
```

Ctrl-C instead interrupts all running primitives, settles descendants, and
runs `cancelled` then `finalize`; exit status remains 130. A timeout in cleanup
is a secondary cleanup error and cannot turn cancellation into recovery.
Atomic results isolate in-memory state only: timed-out commands may already
have edited shared files or performed external work. See
[Sequences — Cancellation](flow-control/sequences.md#cancellation).

## Subagent diagnostics in error reports

When `step_timeout` fires, the ticker snapshots any active subagents
from shared tracker state (populated by `SubagentStart` /
`SubagentStop` events on the structured stream) and includes them in the
rendered error block on stderr. The block is a colored `BlockQuote`
labelled `Step Timeout` (rendered through `SemanticEvent::Error` with
`SemanticErrorKind::AgentNative` so it shares the same red border as
other agent-native errors), enumerating each outstanding subagent's id,
name, and elapsed time since its last progress event.

In addition, the `flush_if_idle` ticker (30s by default — see
[Idle-flush cadence](#idle-flush-cadence); it already exists
to flush dangling assistant prose during long silences) emits at most
**one** diagnostic line per active subagent per silence window:

```
 ⏳ Awaiting subagent: <name-or-id> (<elapsed-since-start>)
```

These lines route through the same `SectionTracker` and Tool Use & Events
section as tool-call rendering so the spacing matches the rest of the
live stderr surface. The diagnostic emission is gated on `step_timeout`
being enabled — disabling the silence rule
(`CLAUDINE_STEP_TIMEOUT=0s`) also suppresses the awaiting-subagent
diagnostic.

## Disabling

Both rules are individually disablable by supplying `0s` at any layer of
the precedence chain:

```sh
# Disable the silence rule for this run only.
claudine compose --step-timeout 0s prompt.md

# Disable the wall-clock rule globally for the current shell.
export CLAUDINE_TIMEOUT=0s
```

Frontmatter can also disable a rule explicitly:

```yaml
---
timeout: 0s          # disable wall-clock kill
step_timeout: 0s     # disable silence kill
---
```

Omitting a field falls through to the next layer (frontmatter → env →
built-in default), so simply leaving `timeout` out of frontmatter does
**not** disable it — that just means "use whatever lower-priority source
is configured."

## Content guards (runaway-output)

The two timeout rules above are *time*-driven: they catch a child that has
gone **silent**. They cannot catch the opposite failure — a child that
floods the stream with degenerate output and never stops. A
non-interactive run that enters a tight token-level repetition loop keeps
the byte heartbeat alive (bytes are flowing), so `step_timeout` never
fires, and `timeout` is opt-in. The **content guards** are the
*volume*-driven backstop for exactly this class.

Three guards scan the typed semantic stream — `OutputText` and
`Reasoning` text only, **never** tool-call / tool-result payloads — as it
flows:

| Guard | `error_kind` | Trips when | Built-in default | Kill-switch |
|---|---|---|---|---|
| Exit expression | `exit_expression` | A completed line matches a user-authored literal/regex pattern in scope | none declared (off) | omit / empty list |
| Runaway repetition | `runaway_repetition` | A group-cycle of length `L ≤ 16` repeats `≥ 30` full times | on (30 cycles) | `guard_settings.repetition.enabled: false` |
| Runaway volume | `runaway_volume` | A turn exceeds `50_000` lines **or** `32 MiB` | on | `guard_settings.volume.enabled: false` |

The repetition guard counts the smallest repeating group, so single-line
spam is just the `L = 1` case. Volume is counted **per turn** on the
streaming path (reset on `TurnComplete`) and **per run** on the
capture path; the capture path gets *only* the volume cap plus Ctrl+C,
not exit-expression or repetition detection.

Halfway to the repetition stop (15 of 30 by default, rounded up), the
streaming path also raises a **nonterminal early warning**, which
[automatic steering](automatic-steering.md) turns into a message to the
agent or a one-line notice. The warning never moves the stop: a run that
keeps repeating is still stopped at exactly the configured count, and a
chunk that crosses both counts only stops.

### Aborted, not timed out

All three guards converge on the same SIGTERM → SIGKILL plumbing the
timeouts use (see [Termination path](#termination-path)), but they
synthesize a distinct termination:
[`ProcessTermination::Aborted`](../../lib/src/harness/model.rs), **not**
`TimedOut`. This is deliberate — `Aborted` maps to
`FailureEvent::AgentFailure` (fail-fast), so a guard trip **never** takes
a `failure`-stack `Retry` path that would re-run the provider and
reproduce the runaway. It is also never `Interrupted` (which would
suppress failure handling like a user cancel). The honest per-guard
`error_kind` is carried through the synthesized `session_end` summary, so
a lifecycle `failure`/`finalize` stack can branch on the `err` global
(`runaway_repetition` versus a generic `agent_failure`).

| Termination | `error_kind` | Failure event | Recovery path |
|---|---|---|---|
| `TimedOut` | `timeout` / `step_timeout` | `Timeout` | `failure` stack `Retry`/`Resume` |
| `Aborted` | `exit_expression` / `runaway_repetition` / `runaway_volume` / `repeated_stream_error` / `stalled_generation` / `input_required` | `AgentFailure` | none (fail-fast) |

`input_required` is not a content guard, but it ends the run the same way: a
managed provider is waiting for human input that no one can give and that has
no documented safe answer (for example, a Pi extension UI request whose method
Pi does not document, or a Codex app-server request Claudine cannot read).
Claudine never invents an answer, so the run is failed rather than left
waiting; a retry would reach the same request. See
[Managed Pi RPC execution](pi-rpc.md#unattended-requests) and
[Managed Codex app-server execution](codex-app-server.md#unattended-requests).

`repeated_stream_error` is an OpenCode-specific stderr backstop: consecutive
`message="stream error"` records crossing `MAX_CONSECUTIVE_STREAM_ERRORS` (5)
with no step advance abort the run, bounding OpenCode's unbounded backoff
retries when the provider fails every attempt. It is fail-fast (`Aborted`),
never a `failure`-stack `Retry` that would reproduce the failure loop.

`stalled_generation` is the OpenCode **live-but-dead** backstop — see
[OpenCode stalled-generation backstop](#opencode-stalled-generation-backstop)
below. It is likewise fail-fast (`Aborted`), never a `failure`-stack `Retry`.

### Configuration surface

`exit_expressions` is declared per layer (user config, repo
`.claudine` config, and document frontmatter) and accepts either a bare
array or an explicit `{ mode, rules }` object. Each entry takes a single
`pattern:` or a `patterns:` array, an optional `kind: literal | regex`
(default `literal`, to avoid metacharacter surprises like the regex
`STOP.` matching `STOPS`), an optional `ignore_case` (literal-only), and
an optional `scope` (`{agent}` or `{agent}/{model}`; absent = global).
Scopes are **additive** — a run is checked against the union of every
matching entry. Invalid regex, an unknown agent in a `scope`, and an
empty `patterns` are rejected at config-load, never mid-stream.

```yaml
---
exit_expressions:
    - pattern: "I have completed the task"     # literal, global
    - patterns: ["FATAL", "unrecoverable"]
      kind: regex
      scope: opencode/kimi-for-coding/k2p7     # only this agent+model
guard_settings:
    repetition:
        enabled: true
        max_repeats: 30        # full cycles before trip
        max_cycle_length: 16   # largest group L the detector recognizes
    volume:
        enabled: true
        max_lines: 50000       # per-turn line cap
        max_bytes: 33554432    # per-turn byte cap (32 MiB)
---
```

The repetition/volume scalar settings use last-writer precedence
(frontmatter > repo > user > built-in), like `timeout` / `step_timeout`.
Only the list-typed `exit_expressions` carries a per-layer combine mode
(repo defaults to `override`, frontmatter to `merge`).

A document's `exit_expressions` and `guard_settings` are judged before the
provider starts, on the values the run launches with (after `{{ … }}`
interpolation, `with:` values, and setters), in two steps:

| Value | Example | Error code |
| --- | --- | --- |
| a shape the schema refuses | `exit_expressions: 5`, `exit_expressions: [{ pattern: done }, 5]`, `guard_settings: { volume: { max_lines: -1 } }` | `parameters/invalid-type`, `parameters/invalid-value`, `parameters/malformed-path`, `parameters/missing`, `parameters/missing-file`, `parameters/removed`, `parameters/unknown`, `system/file/not-readable` |
| a rule the guards cannot use | `patterns: []`, `scope: bogus`, `pattern: "("` with `kind: regex` | `config/invalid-value` |

`--dry-run` reports both, located at the field (the rule, for a schema
problem inside the list). A value the document's own `initialize` rewrites
is `not checked`.

The same rules in a configuration file refuse every run that launches a
provider (`config/invalid-value`). The user file's rules are judged even when the
repository's replace them: with `patterns: []` in `~/.claudine/config.yaml`
and a valid list in the repository's `.claudine/config.yaml`, the run still
refuses. `--dry-run` reports each such file once, as a configuration error
of the invocation.

### False-positive posture

The thresholds are deliberately conservative — a *wrongful* kill of an
honest run is the worst outcome, far worse than letting a real runaway
stream a few thousand extra lines before the cap. Repetition uses
**exact** line equality (no fuzzy matching) and requires 30 full cycles;
the volume cap sits at 50k lines / 32 MiB. Do not tune these down
without a real false-positive incident. The wall-clock `timeout` remains
opt-in and unchanged; the volume cap is the always-on content backstop
that bounds the unbounded capture buffer even when no timeout is set.

## OpenCode stalled-generation backstop

This is **not** a third general timeout rule — `timeout` and `step_timeout`
remain the only two (see [Overview](#overview)). The stalled-generation
backstop is an **OpenCode-scoped** guard for a failure shape neither timeout
catches: a *live-but-dead* run where the provider keeps retrying a dropped
generation. OpenCode re-emits a `service=llm ... stream` (`llm_call_start`)
record on every retry, and those retries keep the byte heartbeat alive, so
`step_timeout` never fires — yet no assistant text, reasoning, tool call, or
step advance is ever produced. The run is "alive" on the wire but
producing nothing.

The guard keys on a **retry-churn fingerprint** and trips only when **both**
conditions hold on the same `llm_call_start`:

1. **Retry churn.** The count of streamed `LlmCall` (`is_stream == true`)
   records since the last progress event is
   `>= MAX_GENERATIONS_WITHOUT_PROGRESS` (a constant, `4`).
2. **Progress silence.** `now - last_progress_at >= stall_timeout`
   (built-in default `10m`).

Either condition alone never fires. The count condition is what makes the
guard safe against a single legitimately-slow generation: one slow first
call past the silence budget does not trip, because the retry count has not
accumulated. The two conditions are also **anti-correlated** with healthy
output — a run streaming assistant text or advancing steps resets the count,
so it cannot reach the churn threshold. A long tool producing **no**
`llm_call_start` records at all never trips this guard, even past
`stall_timeout`.

Progress events that reset the count and advance `last_progress_at` come from
**both** producers, which share one progress cell. On the stderr bridge: a
genuine `StepLoop` advance, `StepExit`, and subagent lifecycle (`SubagentStart`
/ `SubagentStop`). On the stdout NDJSON stream (a separate reader thread): every
progress-class semantic event — `OutputText`, `Reasoning`, `ToolCall`,
`ToolResult`, `SubagentStart`, `SubagentStop`, `FileChange`, `PlanUpdate` — via
a stdout progress observer wired to the same cell. This matters because the
stderr bridge never sees stdout events; without the stdout-side reset a run that
made real stdout progress could still trip on a later `llm_call_start`.
Liveness-only events do **not** reset on either producer: another
`llm_call_start`, a deduped/repeated `StepLoop` for the same `(session_id,
step)`, `http_response`, `permission_evaluated`, `service=bus` lines, raw bytes,
and the stdout `Info`/`Warning`/`Error`/session-turn-envelope events.

On trip the guard emits a terminal `SemanticEvent::Error`
(`SemanticErrorKind::AgentNative`, label **"Stalled Generation"**) and routes
to `ProcessTermination::Aborted` with `error_kind = "stalled_generation"`. It
is **fail-fast** — never `TimedOut`, so it never takes a `handle_timeout:` /
`failure`-stack `Retry` path that would re-launch the provider and reproduce
the stall. The synthesized `session_end` summary carries `generation_count`
and `stall_duration_ms` plus available OpenCode metadata (session id, step,
agent, provider id, model id, mode); it never stores prompt text or tool
payloads.

### Configuration

| Layer | Surface | Notes |
|---|---|---|
| CLI flag | `--stall-timeout <DURATION>` | wrapper and compose; highest priority |
| Env default | `CLAUDINE_OPENCODE_STALL_TIMEOUT` | duration string |
| Built-in | `10m` | `Duration::from_secs(10 * 60)` |

Precedence is CLI > env > built-in, and the same duration grammar as the two
general timeouts applies. `0s` from the CLI or environment **disables** the
guard for that run. The OpenCode-specific guard is intentionally not exposed
in Markdown frontmatter. There is no `stall_timeout_warn` companion.

## Provider-specific stream variants

Claudine's `step_timeout` rule and its in-flight gate both depend on the
wrapped provider emitting structured events at a useful cadence. Provider
streams differ substantially in event richness, and those differences
shape how the silence rule behaves in practice.

The table below summarises which event surfaces each provider's parser
populates today (entries marked **(parsed)** route into the activity
clock and the in-flight gate; entries marked **(silent)** mean the
provider never emits the event so the corresponding code path stays
inert).

| Provider | Tool start (`tool_start` → `ToolCall`) | Tool finish (`tool_end` / `tool_use` → `ToolResult`) | Subagent start (`task_started` → `SubagentStart`) | Subagent finish (`task_completed` → `SubagentStop`) | Text deltas (`OutputText`) | Reasoning chunks (`Reasoning`) |
|---|---|---|---|---|---|---|
| Claude Code | parsed | parsed | parsed | parsed | parsed | parsed |
| Codex | parsed | parsed | parsed | parsed | parsed | parsed |
| Gemini | parsed | parsed | (n/a — Gemini does not expose subagents) | (n/a) | parsed | parsed |
| Goose | parsed | parsed | (n/a) | (n/a) | parsed | parsed |
| Kimi Code | parsed | parsed | (n/a) | (n/a) | parsed | parsed |
| OpenCode | **silent** | parsed | **stderr-promoted** | **stderr-promoted** | parsed | parsed |
| Qwen Code | parsed | parsed | (n/a) | (n/a) | parsed | parsed |

The OpenCode row is the structurally important one and is detailed
below. "stderr-promoted" entries mean the event is not on stdout NDJSON
but is reconstructed from OpenCode's structured stderr stream — see
[OpenCode Event Sources](../../../.claude/skills/claudine/opencode-event-sources.md)
for the full signal-to-event mapping.

### OpenCode

OpenCode's CLI streams its `tool_use` and `task_completed` events
**only after the tool or subagent has reached `completed` / `error`**.
There is no paired request-side event on the wire; per the parser docs,
"OpenCode emits `tool_use` only after the tool has reached `completed`
/ `error`. OpenCode does not emit a paired request-side event, so we
emit only a `ToolResult` (no synthesized `ToolCall`)." The
`task_started` event variant is recognised in the parser but is not
emitted in practice by current OpenCode releases.

The functional consequence: during OpenCode runs,
`LiveMetricsState.in_flight` and `in_flight_subagents` are **never
populated from stdout NDJSON**. The in-flight gate from
[Stuck-aware suppression](#stuck-aware-suppression) is a no-op for the
stdout source on OpenCode. **Four** complementary mechanisms compensate
so legitimate work is not misclassified as a hang and the silence-rule
diagnostic still has signal to report. Mechanisms 1–3 keep the silence
clock honest; mechanism 4 reconstructs lifecycle visibility from a
second source:

1. **Raw-byte heartbeat.** The byte-stream clock `last_byte_at` (see
   [Raw-byte clock](#raw-byte-clock-last_byte_at)) refreshes whenever
   the wrapped child writes any non-whitespace bytes, including
   partially-buffered output that has not yet parsed into a structured
   `SemanticEvent`. This is the provider-agnostic protection that
   covers OpenCode-style sparse streams.
2. **Per-step `provider_status` grace.** The silence rule is
   suppressed **while an OpenCode step is in flight** — from
   `step_start` until the matching `step_finish` — *and* at least one
   of the two activity clocks is still inside the budget, because
   mid-step silence is expected on this provider but a mid-step
   *blackout* is not. When both clocks are stale for the full budget
   the breach fires even with a step open. The grace resets for every
   new step, so multi-step flows that dispatch subagents mid-stream
   are protected throughout the entire session, not just during the
   first step. There is **no companion cold-start grace**: OpenCode's
   startup is bounded by the shared silence reference like every other
   provider's (see [Startup stalls](#startup-stalls)). The wall-clock
   `timeout` rule is **not** suppressed; it remains the unconditional
   backstop. The guard fires only for OpenCode; richer-stream providers
   do not need it.
3. **Synthesized subagent lifecycle (legacy path, removed).** Earlier
   releases synthesized `SubagentStart` → `SubagentStop` from the
   `task` `tool_use` payload at completion time. That path was removed
   in favor of the stderr-promoted lifecycle below; it is documented here only
   to clarify why the NDJSON parser no longer emits subagent events
   for `task` completions.
4. **Stderr-promoted activity and lifecycle.** Claudine opts the
   OpenCode wrapper into the structured stderr stream
   (`--print-logs --log-level INFO`) and classifies INFO log records
   through [`OpenCodeLogBridge`](../../lib/src/stream/logs/opencode/bridge/mod.rs).
   Boot, `service=session` (parent + child), `service=llm` LLM calls,
   `service=session.prompt` step loops and exits, `service=permission`
   evaluations, and `service=default` HTTP responses are promoted to
   `SemanticEvent` variants. Every promoted event is in
   `SemanticEvent::is_activity()` so the structured-event clock
   (`last_event_at`) advances throughout long NDJSON silences, and
   subagent lifecycle is reconstructed by emitting `SubagentStart`
   when a `parentID`-bearing session is created and `SubagentStop`
   when its `service=session.prompt ... exiting loop` closure
   arrives. `service=bus` lines are filtered before classification —
   they refresh the byte heartbeat only. See
   [OpenCode Event Sources](../../../.claude/skills/claudine/opencode-event-sources.md)
   for the full mapping table and dedup rules.

This matters most for two flow shapes:

1. **A long-running tool (e.g. a `bash` command running a test suite)
   inside a single OpenCode turn.** OpenCode does not stream a
   `tool_start` for the bash invocation, so claudine cannot register
   the tool as in-flight. The byte heartbeat refreshes whenever the
   bash tool produces output; the silence clock fires only if the
   tool itself goes truly quiet for `step_timeout`.
2. **A `task`-tool fan-out followed by a long synthesis turn.** Once
   the parallel `task_completed` events stop arriving, the parent
   model may spend significant wall-clock time composing its closing
   response. The byte heartbeat refreshes whenever the model streams
   any reasoning or text bytes — even before they parse into a
   `SemanticEvent` — so post-fan-out synthesis turns are no longer
   misclassified as silence.

Recommendations for OpenCode workloads:

- Set `step_timeout` more generously than for Claude/Codex on
  comparable workloads. A rule of thumb is 2–3× the value you would
  use for a richer-stream provider performing the same task.
- Prefer the wall-clock `timeout` rule over a tight `step_timeout` for
  bounding total session duration; the wall-clock rule is independent
  of stream richness.
- For tool-heavy commit/synthesis flows, `step_timeout: 30m` (the
  built-in default) is usually appropriate even when shorter values
  would be safe on Claude or Codex.

## Worked example: the OpenCode hang class

The reference incident that motivated the unified `step_timeout` was an
OpenCode session that issued multiple parallel `task` subagents,
observed each `task_completed` event, and then went completely silent
during the closing synthesis. The wrapped process never exited and
Claudine had no diagnostic surface to terminate the session.

With the unified `step_timeout`, OpenCode's actual stream surface, the
byte heartbeat, and the per-step `provider_status` grace:

```
12:00:00  claudine compose ... (step_timeout = 30m)
12:00:01  step_start observed                       step_in_flight = true
                                                     silence rule suppressed
12:00:02  parent text: "Launching N subagents..."   last_event_at = 12:00:02
                                                     last_byte_at  = 12:00:02
                                                     in_flight_subagents = {}  (no task_started)
12:14:32  N × task_completed observed               last_event_at = 12:14:32
                                                     last_byte_at  = 12:14:32
                                                     subagent_done_count = N
12:14:33  step_finish observed                      step_in_flight = false
                                                     silence rule re-enabled
12:14:34  parent text: "All N succeeded..."         last_event_at = 12:14:34
                                                     last_byte_at  = 12:14:34
12:14:35  ...closing synthesis streams reasoning bytes (no parsed event)...
                                                     last_byte_at  advances on each chunk
                                                     last_event_at remains stale
                                                     silence = now - silence_reference < 30m
                                                     → no kill

# A genuinely stuck child (zero bytes for 30m) would fire normally:
13:14:35  no bytes, no events for 30m              step_timeout fires
13:14:35  SIGTERM → SIGKILL (10s grace)            session_end → error_kind: "step_timeout"
```

Note the contrast with the Claude-style worked example earlier: the
breach message for OpenCode includes the count of subagents observed
in the current step and the elapsed time since the last completion,
so a timeout during a long subagent fan-out is no longer misreported
as "no outstanding subagents". The byte heartbeat distinguishes
between *the model is silently composing* (bytes still flowing) and
*the wrapped process is genuinely stuck* (no bytes at all).

To kill the same hang faster during incident triage, drop the silence
budget for the next run:

```sh
CLAUDINE_STEP_TIMEOUT=2m claudine compose ...
```

## Loop iteration failures: honest classification

When `claudine compose --loop` runs across multiple iterations and the
**inner provider exits non-zero**, the top-level error reports the
*actual* cause — `step_timeout`, `wall-clock timeout`, signal, or a
plain provider exit — pulled from the iteration's session_end JSONL
row (`extra.exit_reason`). The phrase `invalid loop definition` is
reserved for malformed `loop:` frontmatter and **never** appears for
runtime failures.

```text
Error: loop iteration 2 of prompts/review.md: step_timeout (exit code 1)
       ↳ no stream activity for 30m 0s; terminating due to step_timeout
```

Practically: if a long `cargo test` (or any tool) inside an iteration
trips the silence watchdog, the resulting error names the silence rule
that fired — not the loop frontmatter. Loop-config validation errors
still surface as `LoopInvalid` as before.

## Loop iteration rate-limit handling

When a completed iteration emits a provider rate-limit trailer
(`summary.rate_limit.is_throttled = true`), the loop engine consults
the **`on_rate_limit` policy** between iterations:

| Policy     | Behavior                                                                                                                  |
|------------|---------------------------------------------------------------------------------------------------------------------------|
| `pause`    | Default. Sleep until `reset_at` + 5s safety margin, then run the next iteration. If `reset_at` is missing or already past, falls back to `abort` to avoid an unbounded sleep. The pause is interruptible by Ctrl+C. |
| `abort`    | Halt the loop with a structured `LoopRateLimited` error. Exits with code `75` (`EX_TEMPFAIL` from `sysexits.h`) so shell wrappers can distinguish a transient rate-limit halt from a generic non-zero exit. |
| `continue` | Run the next iteration immediately, ignoring the trailer. Reserved for soft per-request limits that won't recur; not recommended as a default. |

Set the policy at the document level via `loop.on_rate_limit:` in
frontmatter, or override per run with `--on-rate-limit <pause|abort|continue>`.
CLI > frontmatter > default precedence applies, identical to
`--max-iterations` and `--step-timeout`.

The `pause` safety margin defaults to `5s` but can be overridden with the
`CLAUDINE_PAUSE_RESET_MARGIN` environment variable (duration string, e.g.
`10s`, `0.5s`); invalid values fall back to the built-in default.

```yaml
---
loop:
    until: "phase > total_phases"
    action: increment(phase)
    on_rate_limit: pause   # default; values: pause | abort | continue
---
```

The check runs against every completed iteration regardless of exit
code — including successful ones — because providers commonly attach
rate-limit trailers after a successful completion summary. On the very
last iteration the policy is skipped (the loop is about to exit
anyway, so pausing or aborting would be a false positive).
