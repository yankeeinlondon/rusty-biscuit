---
kind: canonical-documentation
---

# Flow Control Reference

The detailed rules behind the lifecycle flow-control directives. Read [Flow Control](flow-control.md) first. This page assumes you know what each directive is for and only records the edge cases, error names, and guarantees.

## What each event can do at runtime

Placement is checked once, at parse time: `skip` is accepted only in `initialize`, and `cancelled` accepts only `stop` from the directive set (`LifecycleControlAction::is_valid_for`). At runtime, every event hands its directive to the same event-agnostic dispatch path (`decide_control` followed by `dispatch_terminal_control`). What varies is whether the run is in a state where the directive can do anything:

| Event | `retry` | `resume` | `proxy` |
|-------|---------|----------|---------|
| `initialize` | `LifecycleSetupPhaseRecoveryUnsupported` | `ResumeWithoutSession` | Full handoff |
| `start`, `success`, `failure`, `finalize` | Full | Full, given a live session | Full handoff |
| `blocked` | `LifecycleSetupPhaseRecoveryUnsupported` | `ResumeWithoutSession` | `LifecycleSetupPhaseRecoveryUnsupported` |
| `loop` (the iteration gate) | `LifecycleSetupPhaseRecoveryUnsupported` | `LifecycleSetupPhaseRecoveryUnsupported` | `LifecycleSetupPhaseRecoveryUnsupported` |

`stop` works in every event. `error` is rejected in `cancelled`. Recovery in the `finalize` after cancellation raises a typed cancellation-recovery error and launches no work. `defer` fails with `LifecycleDeferNotImplemented` in every event until its scheduler exists. `break` and `prep` run in every event except `cancelled`, and in the loop gate; see [`break` and `prep` in detail](#break-and-prep-in-detail).

The unsupported cells have no re-entry point to return to, so they raise a typed error instead of quietly doing nothing. Put those recoveries on `start`, `success`, `failure`, or `finalize`. A refused recovery in a document's `blocked` does not fire `failure`: `finalize` runs with the original error, and the refusal becomes the run's reported error. `blocked` refuses recovery whether it came from pre-flight or from a proxy handoff refused after `start`; see [Lifecycle — How Failures Route](lifecycle.md#how-failures-route).

A `proxy` from `initialize` is a real handoff, not a reduced pre-launch path. The coordinator that tracks the active document sits above both the document loop and the provider harness, so the target is prepared exactly as a directly invoked document would be.

The `loop:` iteration condition (`while`/`until`) is a separate mechanism. It does not go through directive dispatch.

## What a called document receives

Whenever one document runs another, the document making the call (the **sender**) passes its state to the document it calls (the **child**). That covers a sequence task (`prompt:`, `compose:`, `inline-compose:`, `sequence:`), a `proxy`, and a `prep`. One rule decides every value, whatever the kind of call. A sequence list moved out of a document into its own file receives exactly what it received inline.

The sender of a lifecycle call is the scope whose event makes it, wherever that event runs:

- a document's events send the document; its loop gate sends the pass that just ran, as that pass was prepared;
- a nested sequence's events, loop gate, and children send the nested sequence: its own document's values over the inputs it was called with;
- a group has no document, so its events, loop gate, and legs send the scope that declared the group.

For example, when `root.yaml` writes `brief: ./spec.md` and calls `sub/child.yaml`, a `prep: ./leaf.md` in `child.yaml`'s `success` (or in a group inside it) hands `leaf.md` the root's `brief`, which still names the root's `spec.md`, and `topic=null` on the command line still clears `leaf.md`'s own `topic`.

The rule in one sentence: the child starts with its own frontmatter, fills its gaps from the sender's live state, and only the command line or the call itself can override what the child wrote.

### Precedence

For each top-level key, the first layer that defines it wins. A key that the defined layers leave unset falls through to the fallbacks, in their own order:

```mermaid
flowchart TD
    subgraph defined["Defined values: the first layer that sets a key wins"]
        I["1. Invocation setters<br/>key=value, --set, and provider or model flags that become setters"] --> W["2. Explicit inputs for this call<br/>the directive's or task's with:"]
        W --> C["3. The child's own frontmatter"]
        C --> P["4. The sender's live state at the call<br/>authored, inherited, retained with:, runtime set writes,<br/>less every key the sender isolates"]
    end
    P -->|key still unset| F
    subgraph fallbacks["Fallbacks: used only for a key still unset"]
        F["5. The call's own default-values"] --> S["6. The sender's own default-values"]
        S --> R["7. Fallbacks the sender received, nearest first"]
        R --> L["8. The child's own default-values"]
        L --> D["9. The child's schema defaults"]
    end
```

| Layer | What it is | Example |
| --- | --- | --- |
| Invocation setters | Values typed on the command line. They apply to every document the run reaches, `prep` targets included. Each resolves a relative file from the launch directory. | `claudine compose router.md topic=cli` |
| Explicit inputs | The `with:` of the `proxy`, `prep`, or sequence task that makes this call. A `with:` entry replaces the whole value at its top-level key. | `with: { topic: search }` |
| The child's frontmatter | What the child authored. | `topic: billing` in `target.md` |
| The sender's live state | Everything the sender holds when the call fires: what it authored, what it inherited, a `with:` it was itself given, and what it wrote with `set`. | `topic: auth` in `router.md` |
| Fallbacks | `default-values` declarations, nearest first, then schema defaults. A `null` entry in a declaration supplies nothing; a declaration that is not a mapping, or names a reserved key, refuses the document before it launches. | `default-values: { topic: general }` |

A schema still judges the child under its own rules, so an inherited value can satisfy a `required` property or fail a type check there.

### Inherited, overridden, explicit, cleared

Save this as `router.md`:

```markdown
---
agent: codex
model: gpt-6.2-sol
topic: auth
initialize:
    - proxy: "./target.md"
---
```

and this as `target.md` beside it:

```markdown
Review {{ topic }}.
```

`claudine compose ./router.md` runs `target.md` on Codex with `gpt-6.2-sol`, and the prompt reads `Review auth.` The target authored nothing, so it inherited all three values. The router's `initialize` did not follow, because lifecycle events are isolated (see [Isolation is the sender's decision](#isolation-is-the-senders-decision)). Change one thing at a time and `target.md` reads:

| `target.md` authors | The `proxy` passes | Command adds | `topic` in the target |
| --- | --- | --- | --- |
| nothing | nothing | nothing | `auth`, inherited from the router |
| `topic: billing` | nothing | nothing | `billing`: the child's own value beats the sender's |
| `topic: billing` | `with: { topic: search }` | nothing | `search`: an explicit input beats the child |
| `topic: billing` | `with: { topic: search }` | `topic=cli` | `cli`: an invocation setter beats everything |
| `topic: billing` | `with: { topic: null }` | nothing | `null`, unless a fallback fills it |
| `topic: billing` | `with: { topic: search }` | `topic=null` | `null`, unless a fallback fills it: a `null` setter clears for every document |

The last two rows are the **clear** operation. A `null` in `with:`, or a `null` setter, masks both the child's authored value and the sender's inherited one, and the key reads as `null` in the child. The ordinary fallbacks still apply, so a `default-values.topic` or a schema default can fill it. The sender's `auth` never comes back.

An omitted `with:` and `with: {}` mean the same thing: no explicit inputs, so the child keeps its own values and inherits where it leaves a gap. To make the router's values beat the target's own, name them in `with:`:

```yaml
initialize:
    - prep:
          target: "./get-ready.md"
          with:
              agent: "{{ agent }}"
              model: "{{ model }}"
```

A `null` invocation setter, such as `topic=null`, is the clear operation for the whole run. It outranks `with:` like any setter, so in every document the run reaches it masks the call's `with:` value, the document's own value, and the sender's, and the document's fallbacks (`default-values`, then a schema default) can still fill the key. In the example above, `claudine compose ./router.md topic=null` gives `target.md` its own `default-values.topic` if it declares one, and `null` otherwise.

### Mappings merge, lists and scalars replace

Where the child and the sender both hold a mapping at the same key, the two merge key by key at every depth. The child's value wins each leaf it sets, its keys keep their authored order, and keys only the sender holds are appended in the sender's order. A scalar or a list in the child replaces the sender's value whole, and a list is never concatenated. A child-authored `null` yields to the sender's value, inside a mapping too.

```yaml
# The sender holds:
inputs:
    spec: ./spec.md
    owner: ada
tags: [a, b]

# The child authors:
inputs:
    notes: ./notes.md
    owner: null
tags: [c]

# The child reads:
inputs:
    notes: ./notes.md   # the child's leaf, in its authored position
    owner: ada          # the child's null yields to the sender
    spec: ./spec.md     # the sender's extra leaf, appended
tags: [c]               # a list replaces the sender's whole list
```

An explicit `with:` entry does not merge: `with: { inputs: { spec: ./other.md } }` replaces the child's whole `inputs` mapping.

### Isolation is the sender's decision

Some keys control how one document runs, not what it says: its lifecycle events, its `$schema`, its `timeout`. A schema marks such keys `isolated`, and a sender never passes an isolated key to the document it calls. A key is isolated when **any** schema governing the sender marks it:

- Darkmatter's baseline, which isolates its processing controls such as `$schema`, `prologue`, `ignore_invalid`, and the `initialize` and `finalize` events;
- Claudine's registered schemas, which isolate the run controls (`timeout`, `mode`, `verbosity`, …), `title`, the remaining lifecycle events, and `default-values` itself. `yolo` is not among them: like `agent` and `model`, it passes down;
- the registered `kind: sequence` contract, for a YAML sequence file (for example `tags`);
- the sender's own `$schema`.

[Schemas — Keys a child never inherits](../schemas.md#keys-a-child-never-inherits-isolated) lists every registered key.

```yaml
# router.md frontmatter
$schema:
    audience: string(isolated)
audience: maintainers
topic: auth
initialize:
    - proxy: "./target.md"
```

`target.md` reads `topic` as `auth` and `audience` as unset.

- **Only the sender's schemas count.** The child's own schema has no say in what it receives. If `target.md` declares `$schema: { topic: string(isolated) }` and leaves `topic` unset, it still reads `auth`; its marker stops `topic` at its own outbound calls. To keep a value from crossing a call, mark it isolated in the sender.
- **Isolation filters inherited state and inherited fallbacks.** An isolated key reaches the child neither as live state nor as a `default-values` entry.
- **An explicit value still gets through.** A `with:` entry or an invocation setter can supply an isolated key: a router that wants its target to run under a different time limit writes `with: { timeout: 10m }`. Invocation-level options, such as `--yolo` and the command-line approval policy, keep their own scope.
- **`yolo` follows the ordinary rule.** A router's `yolo: true` reaches a target that leaves `yolo` unset (or authors `null`); a target that authors `yolo: false` keeps it, and `with: { yolo: false }` turns it off for that call. A router whose value should go no further declares `yolo: boolean(isolated)` in its own `$schema`. YOLO requests the provider's permission bypass only and approves no shell command (see [Pre-Flight — YOLO and unattended runs](../pre-flight-checks.md#yolo-and-unattended-runs)).

Sequence bindings are not frontmatter at all. `seq`, `group`, and `loop`, and a step's generated fields, live in the sequence plan and its execution scope, so they never travel as document state. Nothing is filtered by its spelling: an ordinary property named `index` passes like any other unless the sender isolates it. See [Sequences — Task inputs](sequences.md#task-inputs-with) for the keys a task's `with:` may not name.

### Fallbacks keep fallback priority

Fallbacks travel beside the live state and are used only for a key that every defined layer leaves unset. The nearest candidate wins:

1. the call's own `default-values` (a sequence task can declare one);
2. the sender's own `default-values`;
3. the fallbacks the sender itself received, nearest first;
4. the child's own `default-values`;
5. the child's schema defaults.

A value the sender took **only** from a fallback stays a fallback when it passes on, so it cannot outrank a nearer fallback. The same value authored or written with `set` is live state, which outranks every fallback:

```yaml
# jobs.yaml
kind: sequence
agent: claude
default-values: { model: same-model }
sequence:
    - name: one
      prompt: plain.md
      default-values: { model: call-model }
```

`plain.md` runs with `call-model`: the sequence only took `same-model` from its fallback, and the task's own fallback is nearer. Write `model: same-model` in `jobs.yaml` instead and `plain.md` runs with `same-model`.

The child's own `default-values` become the nearest declaration for the documents it calls in turn. An inline container's own `default-values` outrank the declaration of the document around it.

### Inherited values are resolved data

A child receives the sender's values as already-evaluated data. It never evaluates a `{{ … }}` span or runs a `$( … )` command it finds in an inherited or fallback value, so text an agent wrote, such as `see {{ title }}`, reaches the child as that text. The exception is a lifecycle event supplied explicitly in `with:`, which the target parses as its own event (see [Evaluation](#evaluation)).

An inherited value keeps the file context of whoever supplied it, through any number of calls, so a relative file it names resolves beside its supplier, not beside the child. [Relative files resolve from the file that wrote them](#relative-files-resolve-from-the-file-that-wrote-them) has the details, and [Lifecycle — Hand a router's state to its target](lifecycle.md#hand-a-routers-state-to-its-target) has a worked example.

A file a schema has already selected travels as a binding: the child reads its repository-relative spelling and every file operation in the child (`absolute(spec)`, `::file {{ spec }}`, a lifecycle file action, a further `proxy` or `prep`) opens the file the sender selected. Run from `/work/repo`, `claudine compose docs/router.md spec=sub/mod.md` binds `spec` to `/work/repo/sub/mod.md`, and a `proxy` or `prep` from `docs/router.md` hands that file on even when `docs/sub/mod.md` also exists:

| In the child | Reads |
| --- | --- |
| `{{ spec }}` | `sub/mod.md` |
| `{{ absolute(spec) }}`, `::file {{ spec }}` | `/work/repo/sub/mod.md` |
| `with: { spec: "{{ spec }}" }` passed further on | the same binding |
| `set: { spec: "sub/mod.md" }`, the same text written as a plain string | a new value, found by ordinary lookup from the document that wrote it |

An explicit input replaces the binding with its own: a `with:` value resolves from the document whose `with:` names it and outranks a default the child declares for the property, while a default the child does use resolves from the child. An `isolated` property never travels as a binding unless it is supplied explicitly. [Composition — Spelling and identity](../composition.md#spelling-and-identity) has the full rules.

### Chains

A value passes down a chain of calls as long as no sender isolates it and no document on the way writes its own:

```mermaid
flowchart LR
    A["a.md<br/>topic: auth"] -->|proxy| B["b.md<br/>(no topic)"]
    B -->|proxy| C["c.md<br/>(no topic)"]
    C --> R["c.md reads topic: auth"]
```

- If `b.md` authors `topic: billing`, that is what it sends, and `c.md` reads `billing`.
- If `a.md` or `b.md` isolates `topic`, the value stops at that sender's call.
- If `b.md` writes `topic` with `set` before it calls, `c.md` reads the new value, and a relative file in it resolves beside `b.md`, the writer.
- A `with:` is explicit only for the document it names. When `a.md` proxies to `b.md` with `with: { agent: codex }`, `b.md` runs on Codex whatever it authors. When `b.md` then calls `c.md` without a `with:`, `codex` reaches `c.md` as ordinary inherited state, so a `c.md` that authors `agent: claude` runs on Claude. Only an invocation setter or a new `with:` at `b.md`'s call raises the value again.

### What a call captures

The child receives a snapshot of the sender's live state taken when the directive or task fires, including `set` writes made earlier in the same event.

- **`proxy`** starts the target as a fresh execution, with its own attempts, session, prompt, lifecycle stacks, and loop.
- **`prep`** runs the target to completion, and the caller continues with its own state. The target's runtime writes stay with the target.
- **Sequence tasks** take the snapshot at the task's turn, so a runtime write by an earlier step reaches later steps, and a later child still keeps its own authored value for the same key.

The captured inputs are applied to every read the child makes: its first read, the reread after its `initialize`, and every retry, resume, and loop iteration. Passing inputs writes neither document to disk. Target lookup, cycle detection, the hop limit, and permission checks are unchanged, and the target resolves its own permissions and execution context.

### Provider and model

`agent` and `model` follow the same precedence, so a target that authors `agent: codex` runs on Codex even when its router authors `agent: claude`. The router's `model` passes independently of its agent: a Claude router with `model: opus` hands `opus` to a Codex target that leaves `model` unset. A failover target should author a model for its own provider, or the router passes `with: { model: null }` so the target's model falls to the environment and the provider's default. An invocation model setter applies to both providers and outranks a `with.model`, including `with: { model: null }`. The environment and provider-default tiers keep their positions; see [Composition — Model Resolution](../composition.md#model-resolution).

A `--model` or provider flag on a YAML, JSON, or JSON-family sequence (`claudine sequence ./jobs.yaml --codex -m gpt-6.2-sol`) is the exception that stays a fallback: it updates that sequence's `default-values`, and a later target does not turn it back into an invocation setter. A `model=…` setter on the same command is an invocation setter.

A passive `--dry-run` follows no handoff, so it cannot show a target's own choice; see [`--dry-run`](#--dry-run).

## `retry` and `resume` in detail

### Containers

Sequences and groups have no live provider session, so `resume` raises the no-session error. `retry` reruns the container from the beginning after every old child settles, without repeating `initialize` or finalizing the abandoned attempt. For a container without a loop, child results and outcome records reset while runtime mutations survive. For a looping container, only the current pass restarts: its runtime mutations and output slice return to their state at pass entry, preserving completed passes. The retry overlay is applied after that restoration, and the loop count does not advance; see [Retry inside a looping container](looping.md#retry-inside-a-looping-container). A container's `retry.with` values enter its runtime state, rather than the document-only one-attempt overlay described below. Nothing rolls back disk edits or other external effects. `proxy` hands the container's position to a target and skips the source's remaining events, including `finalize`.

An unhandled child failure propagates to the nearest container's `failure` event after child cleanup. A sequence stops unless recovery succeeds. A group with `fail_fast: false` handles leg failures; its own preparation/event errors and Ctrl-C still fail or cancel it. With default `fail_fast: true`, it stops admission, cancels opted-in running legs, waits for the rest, and fails atomically for in-memory results/mutations. See [Sequences](sequences.md#parallel-groups).

### Budgets

`max_attempts` counts attempts *beyond* the one that just ran. The budget is fixed the first time a given directive fires, so re-running the prompt cannot reset it. Once the budget is spent the directive behaves like `stop`: the event ends and the run keeps the outcome it had.

With `backoff: exponential`, the first retry waits `delay`, and each later retry waits twice as long as the one before. `resume` counts the same way per session: its first resume of a session waits `delay`, and each further resume of that session waits twice as long. A `retry` opens a new session, so the next `resume` waits the base `delay` again; the resume budget is not refilled. `delay` uses the same duration syntax as `timeout` (`"30s"`, `"5m"`, `"2 min"`), and must be positive. A malformed, zero, or out-of-range value is `lifecycle/invalid-value/duration`, with the authored path in `err.detail.property` (for example `failure[0].resume.delay`) and the event in `err.detail.event`. A literal value fails document preparation; a computed one fails when its handler evaluates. Neither starts an attempt or spends budget.

### Waiting before the next attempt

This section covers a `retry` or `resume` handled by a **prompt document**. A `retry` with a `delay` in a sequence or group lifecycle keeps its own, simpler wait, described at the end of this section.

In a prompt document, a `retry` or `resume` with a `delay` waits between the event that asked for it and the next attempt. The order is fixed:

1. **Check eligibility.** A spent budget, a `resume` with no session, or a provider that cannot resume takes its usual outcome at once, without waiting.
2. **Wait** for the delay, if there is one.
3. **Re-read the document** from disk, so an edit made during the wait is used.
4. **Run `start`** and launch the next attempt. For a `resume`, the session-compatibility check runs here, after `start` and before the agent is spawned (see [When `resume` refuses](#when-resume-refuses)).

```mermaid
flowchart TD
    E[prompt document: failure, success, or finalize<br/>fires retry/resume] --> C{eligible?}
    C -->|no: budget spent, no session,<br/>provider cannot resume| O[usual outcome, no wait]
    C -->|yes| W[wait for delay]
    W -->|Ctrl-C or parent cancels| K[cancelled once, then finalize<br/>unless it already ran]
    W --> R[re-read the document]
    R --> S[start, then the next attempt]
```

**Cancellation during the wait.** In a prompt document, Ctrl-C, or a cancellation from an enclosing group (a sibling leg failed under `fail_fast: true`), ends the wait. No new attempt and no `start` follow. `cancelled` runs once, then `finalize` unless it already ran: a wait entered from `failure` runs `cancelled` and then `finalize`; a wait entered from `finalize` runs only `cancelled`. After Ctrl-C the command exits `130`; a leg its group cancelled settles as cancelled and the group decides the outcome.

**A sequence or group `retry`.** A container's `retry` waits its `delay` before restarting the attempt from its first task, and that wait cannot be interrupted: Ctrl-C during it takes effect only when the wait ends, and the command then exits `130` without starting the attempt. Keep a container's `delay` short, or put a long wait in the prompt document with `resume` or `retry`, where Ctrl-C ends it at once.

### Where a retry re-enters

`retry` picks its re-entry point from whether the agent had launched, not from which event fired it:

- **Agent not launched yet:** pre-flight runs again.
- **Agent launched:** the agent is invoked again, and the run re-enters at `start`.

### What survives a retry or resume

Both directives replace only the **provider attempt**. The active document stays the same. On re-entry:

- The document is re-read from disk and fully validated again.
- The inputs captured when the document was called (its `proxy` `with:` overlay and the state its sender passed down), the proxy history, and the remaining attempt budgets are kept. A file those inputs or a caller setter bound keeps the file it selected, so the next attempt opens the same file.
- A `retry` that carries its own `with:` layers it over that fresh read, for that one attempt only (see [Retry overlays](#retry-overlays)). A `resume` never carries one.
- The document's environment is kept: `env.*`, env-expanded file references, and shell commands read the map the document captured when it started, not a new one.
- `initialize` does **not** fire again. It fires once per active document, not once per attempt.
- Launch settings are recomputed from the freshly read document. A `model:` edited between attempts takes effect on the next attempt. An `agent:` naming only unknown providers refuses the attempt before it launches; a document with no `agent:` keeps the planned provider.

### When `resume` refuses

Before continuing a session, `resume` compares a session-compatibility key across the refresh. If a relevant setting changed, it refuses with `lifecycle/not-allowed/resume` (`CompositionError::LifecycleResumeIncompatible { changed }`), lists each changed setting in `err.detail.changed`, and recommends `retry`. If nothing changed but the provider's resume command cannot carry one of the session's launch settings, it refuses with `lifecycle/not-allowed/resume-setting` (`err.detail.provider`, and the setting names in `err.detail.settings`, never their values). The refusal happens after `start` has fired and before the agent is spawned again. It then follows the normal failure path: `failure` fires, then exactly one `finalize`, and both see the refusal as `err`. `success` does not fire, and the refusal ends the document's run: a `retry` or `resume` in that `failure` or `finalize` does not run. Recover in the sequence or group that runs the document. The full list of compared settings, what each provider keeps on resume, and a recovery example are in [Composition — Retry and resume re-entry](../composition.md#retry-and-resume-re-entry).

## `proxy` in detail

### The target becomes the active document

A run has exactly one **active document**. `proxy` replaces it. The target enters at its own `initialize` and owns everything after that: the remaining events, the completion step, and the output.

A clean handoff fires no further events for the source document. A `proxy` from `success` or `failure` skips that attempt's `finalize`, and a `proxy` from `finalize` does not re-enter `finalize`.

The target is a new document, so it captures its own environment after it is resolved and before its `initialize` runs; its `env.*`, file references, model selection, and shell commands read that map, while the source keeps reading its own. The target is resolved in the source's file context, so a `{{VAR}}` in the `proxy` path reads the source's map. See [Composition — One Environment per Document](../composition.md#one-environment-per-document).

The target is bootstrapped by the same preparation service that prepares a directly invoked document. `claudine compose target.md` and a `proxy` to `target.md` therefore go through the same `initialize`, schema validation, shell discovery and approval, and diagnostics. See [Composition — Document Handoffs and the Equivalence Contract](../composition.md#document-handoffs-and-the-equivalence-contract) for what the target recalculates for itself.

Proxy chains are limited to 16 hops per run (`MAX_PROXY_HOPS`). Cycle detection and the hop limit key on resolved document paths.

### How a proxy target is found

Targets resolve through the shared `biscuit-file::FileReference` contract, relative to the document that wrote the `proxy`:

| Form | Where it looks |
|------|----------------|
| `other.md` | Next to the authoring document, then the repository root |
| `./other.md`, `../other.md` | Relative to the authoring document only |
| `@other.md` | The local tree first (Claudine's convention roots, then the package, package-area, and repository or launch-directory roots), then home locations (`~/.claudine/prompts`, home, `~/.claudine`) |
| `&other.md` | The repository root only |
| `^other.md` | Package, then package-area, then repository roots |
| `~/other.md` | Your home directory only |

The target must exist. A missing target fails with a typed `Unresolvable file reference` error. The target is one file, never a glob: a missing `docs/*.md` names a file called `*.md`, and its error says so. When a target writes its own `proxy`, relative lookups start from the target.

### Passing values with `with:`

`with:` is a transient overlay of top-level frontmatter properties for the document a transition reads next. On a call, its entries are the **explicit inputs** of [What a called document receives](#what-a-called-document-receives): they outrank the target's own frontmatter and the state the source passes down, and only invocation setters outrank them. Three directives accept it:

- on `proxy` it parameterizes the **target** of the handoff;
- on `retry` it parameterizes the **fresh re-read of the same document** for the retried attempt (see [Retry overlays](#retry-overlays));
- on `prep` it parameterizes the **called target**, with `proxy`'s shape, typing, and evaluation rules. The target also inherits the caller's live state beneath its own frontmatter, and the invocation's setters still apply to it (see [`prep`](#prep)).

`resume` takes no `with:`. It continues the existing provider session, while
still rereading and validating the active document before sending its follow-up
message. Use `set` for invocation-local values that must survive that refresh.
A sequence's prompt task takes a `with:` with the same shape, typing, and file
rules ([Task inputs](sequences.md#task-inputs-with)).

```yaml
success:
  - proxy:
      target: "@prompts/next.md"
      with:
        attempt: "{{ iteration }}"
        ready: "{{ true }}"
        label: "phase-{{ iteration }}"
        files: "{{ changed_files }}"
        metadata:
          source: router
          area: "{{ ctx.area }}"
```

The rules below hold for all three directives unless a section says otherwise.

#### Shape rules

`with:` is accepted only in the long form. `with: {}` means the same as leaving it out. Each of these is a typed frontmatter error that points at the source:

| Mistake | Error |
|---------|-------|
| `with:` is not a mapping | `LifecycleWithNotMapping` |
| A key contains `{{ … }}` | `LifecycleWithDynamicKey` |
| The whole mapping is one span, such as `with: "{{ payload }}"` | `LifecycleWithWholeMapping` (out of scope for v1) |
| `with:` appears on a directive other than `proxy`, `retry`, or `prep`, `resume` included | `LifecycleWithUnsupported` |
| `with:` written beside a short-form directive in the same item (`- proxy: "x"` plus a sibling `with:`) | `LifecycleUnknownVerb`, because a sibling key is read as a verb; use the long form |

#### Value types

Keys are static strings that name target properties. They are never interpolated. Values follow the same typing rule as every other lifecycle parameter, applied recursively through arrays and objects:

- A string containing text and spans (`"phase-{{ iteration }}"`) becomes a string.
- A string that is **exactly one** span keeps the expression's type. `"{{ true }}"` becomes boolean `true`, not the string `"true"`.
- YAML numbers, booleans, arrays, objects, and nulls keep their authored types.

Nested mappings are data here. This is the only place in the lifecycle surface where a nested mapping is a legal parameter value.

#### Relative files resolve from the file that wrote them

A relative file value in `with:` resolves from the document whose lifecycle holds the directive, wherever the target lives:

```yaml
# prompts/router.md
success:
  - proxy:
      target: "@prompts/review/next.md"
      with:
        plan: ./plans/today.md   # prompts/plans/today.md, not prompts/review/plans/today.md
```

- **Only file values move.** A value is resolved only when the target's schema types it as `file`; any other string stays the string you wrote. When the schema allows both a file and a string (`[file, string]`), the value stays as written.
- **The schema decides how.** An eager `file` must exist, from the authoring document's directory, before the target runs. A lazy `file` that does not exist binds to the path it would have there. A remote URL stays a URL.
- **Forwarding keeps identity.** `{{ plan }}` that copies a value the router's own schema already resolved passes the file it selected on: the target reads the same repository-relative text, `prompts/plans/today.md` in the example above, and opens the same file, even if a file with that name sits beside the target. Text built from it, such as `{{ dirname(plan) + '/next.md' }}`, is new text that resolves from the router; build it from `absolute(plan)` to keep pointing at the same folder. A relative string a document passes on without having resolved it (its schema typed it as a string) resolves from that document, the one whose `with:` names it.
- **`retry` resolves from the same document**, since the document retrying is the one that wrote it. **`prep`** resolves from the calling document.
- **Caller values keep their own origin.** A `key=value` or `--set` value still resolves from the directory the command was launched in, and still outranks `with:`.
- **Inherited values keep their supplier.** A value the target inherits from its source, rather than receiving in `with:`, resolves beside the file that supplied it, through any number of calls. A value the source wrote with `set` resolves beside the source, the writer. Where the target and its source both contribute leaves to one mapping, each leaf resolves beside its own supplier: a source in `router/` passing `inputs.spec: ./spec.md` and a target in `tasks/` authoring `inputs.notes: ./notes.md` read `router/spec.md` and `tasks/notes.md`. The same holds when a sequence passes its state on: a root, a referenced or nested sequence, and a group leg each keep every leaf's supplier. A value a document writes itself, in its frontmatter, with `set`, or with a loop `action`, resolves beside that document even when its text equals the value it received: a root and a child sequence that both write `brief: ./spec.md` hand the child's `spec.md` to the prompt the child calls. A missing inherited file is reported naming that supplier.
- **Sequence rows follow the file they are written in.** A row in a list file, or selected with `-> items`, resolves its explicit `./` and `../` paths beside that file, wherever the referencing document lives. An implicit relative path (`child.yaml`) or a repository-rooted one (`&`, `^`) is not pinned to that folder. See [Sequences — Data selections are not documents](sequences.md#data-selections-are-not-documents).

This is a change: a `proxy.with` path used to resolve as if the target had written it (and a `prep.with` path from the launch directory). A `with:` that relied on that must be rewritten relative to the document that holds it.

#### Evaluation

The whole mapping is evaluated **once, in the source document**, when the directive fires. Evaluation uses Darkmatter subtree composition against the source's live frontmatter plus the globals the event declares (`seq`, `err`, `timing`, `group`, `loop`; see [Lifecycle](lifecycle.md#binding-time-early-vs-late)) and the `current` root. An absent property is `null`; a genuine evaluation error leaves no overlay at all. A `set_frontmatter` earlier in the same event is visible. The target receives resolved data, never a template: the overlay reaches the target's composition as a data layer, so a `{{ … }}` or `$( … )` inside a resolved value (for example, text an agent wrote) is kept as text and is never evaluated in the target, on its first read or on a `retry`/`resume`.

A `with:` value for a lifecycle key (`initialize`, `start`, `success`, `blocked`, `failure`, `cancelled`, `finalize`, `loop`) is the exception. The target re-parses it as its own event or loop and evaluates those strings at event time, so a resolved value that still holds a `{{ … }}` span there fails with `LifecycleWithEvaluationFailed` instead of becoming an instruction.

Evaluation is atomic. The target and the whole mapping resolve before anything changes. If any value fails (a malformed expression, an unknown function, or an out-of-scope variable such as `group` outside a group), no overlay is installed, no transition happens, and the run follows the normal failure path for the event that fired: a `proxy` never touches its target and the source stays active; a `retry` starts no attempt and spends none of its budget. `no_error` does not suppress this, because it is an expression error rather than a side-effect failure. The error, `LifecycleWithEvaluationFailed`, names the event, the directive, the document the overlay was for (the `proxy` target, or the current document for `retry`), and the deepest path inside `with:` that it can identify, for example `` `failure[0].then[0].retry.with.reason` could not be resolved for the `retry` to `<current document>` ``. It never prints a resolved value, which could be a secret.

#### Precedence and lifetime

This section describes the `with:` of a `proxy` or `prep`; [Retry overlays](#retry-overlays) covers how a `retry` overlay differs. The full order, with the fallbacks and examples, is in [What a called document receives](#precedence).

The overlay is merged into every read of the target's frontmatter, both the bootstrap read before `initialize` and the fresh read after it, before composition and schema validation, and composition receives the same values as data. From highest to lowest precedence:

1. Caller overrides (`key=value` / `--set`).
2. The immediate directive's `with:`.
3. The target's own frontmatter.
4. The source's live state, less the keys the source isolates.

The original caller always wins. A routing document cannot overwrite a value the caller set explicitly.

A `with:` entry replaces the whole value at its top-level key. A scalar or array replaces the target's value, and an object replaces the target's object at that key instead of merging with it. `null` clears the key: the target's own value and the source's are both masked, and only a fallback can fill it. A caller override can restore a key that the overlay cleared. The source's state underneath merges differently, mapping by mapping (see [Mappings merge](#mappings-merge-lists-and-scalars-replace)).

The overlay is explicit for the immediate target only:

- It survives that target's retries, resumes, and loop iterations.
- Every event and the body composition of that target can see it.
- It is never written to disk. Neither document's bytes nor its `hash:` change.
- When the target calls onward, the overlay's values are part of the target's live state, so they reach the next document as ordinary inherited values, beneath that document's own frontmatter.

To give a value explicit priority again at the next hop, name it in that hop's `with:`:

```yaml
success:
  - proxy:
      target: "@prompts/final.md"
      with:
        spec: "{{ spec }}"      # outranks a `spec` that final.md authors
```

An overlay does not give a document a distinct identity for cycle detection.

#### Retry overlays

A `retry` overlay is evaluated exactly like a `proxy` overlay, but it applies to **one transition** of the same document:

```yaml
failure:
  - when: "err.disposition == 'transient'"
    then:
      - retry:
          max_attempts: 3
          with:
            reason: "{{ err.message }}"
```

- **One transition.** The overlay applies to the retried attempt's fresh read of the document, and to nothing after it. Both reads that attempt makes see it: the shell pre-flight read and the read the provider runs against. The prompt can read it as `fm.reason`.
- **Layered over a retained `proxy` overlay.** On a document that a `proxy` handed to, the retained `proxy` overlay still applies, and the `retry` overlay is merged key by key on top of it, so the `retry` value wins a shared key. Caller overrides (`--set`) still win over both.
- **Never carried forward.** A later `retry` without `with:`, a `resume`, and a `proxy` adoption never see it. A later `retry` with its own `with:` replaces it.
- **Never passed on.** A retry value is not the document's live state, so a document the retried attempt calls with `proxy` or `prep` receives the document's retained values, not the retry value. Name the value in that call's `with:` to pass it.
- **Data, not templates, and never on disk.** Values reach the fresh read as resolved data, are never evaluated again as templates, and are never written to the file.
- **A failure spends nothing.** If any value fails to evaluate, the `retry` takes no transition and spends none of its attempt budget; `no_error` cannot hide the failure. An overlay that the document's `$schema` rejects fails that attempt's refresh, as any invalid frontmatter would.

Attempt budgets, `delay`, `backoff`, and re-entry are unchanged: an overlay cannot reset a budget or skip the refresh validation.

These rules are for a prompt document. On a sequence or group, `retry.with` instead writes the container's runtime state for the retried attempt (see [Containers](#containers)), so the container's children inherit those values like any other `set` write.

#### `with:` compared with `set_frontmatter`

| | `proxy` / `retry` `with:` | `set_frontmatter` / `merge_frontmatter` |
|---|---|---|
| Persistence | In memory, for one target activation (`proxy`) or one attempt (`retry`) | Written to the file on disk |
| Scope | The immediate proxy target, or the retried document | Whichever file the action names |
| Lifetime | Explicit for the immediate target, then ordinary inherited state at the next hop (`proxy`); gone after one attempt (`retry`) | Until something rewrites it |
| Visible to | That target's composition, events, schema, and body | Any later reader of the file |
| A `{{ … }}` or `$( … )` in a resolved value | Data in the target; never evaluated | Stored as a literal token; read back as the same text |

Use `with:` to parameterize the document you are handing to. Use `set_frontmatter` when the value must outlive the run. Neither can hand a template to another document: both deliver resolved values as data (see [Frontmatter an action writes is data](lifecycle.md#frontmatter-an-action-writes-is-data)).

#### Trust model

For ordinary parameters, declare them in the target's `$schema` so the contract is visible and validated:

```yaml
# prompts/next.md
$schema:
  attempt: 'number(required)'
  label: string
```

`with:` can still set **any** top-level key, including control keys such as `agent`, `model`, `loop`, `$schema`, `timeout`, MCP settings, or a lifecycle event block. This capability is intended for trusted prompts. It does not escalate authority, because a document that can `proxy` could already choose those behaviors itself. It is still executable configuration, not inert data, so treat a `with:` that sets control keys as you would treat handing someone your config file.

These guarantees hold regardless:

- The target re-parses and re-validates every structural value the overlay installs. A malformed control key fails as the target's own parse error, before launch.
- An overlay that breaks the target's schema fails before any agent launches.
- An overlay cannot enable shell commands during initialization. Shell commands in later events are discovered and approved by the target's own pre-flight, so the approved bytes are the executed bytes.
- Status output may say that a handoff carries an overlay, and tracing may record property names and counts. Neither prints overlay values.

## `break` and `prep` in detail

### `break`

| Rule | Detail |
|------|--------|
| Which loop | The nearest enclosing one: the document's own `loop:`, or a looping group or sequence around it. An outer loop is never ended by an inner loop's `break`. |
| No loop | A typed run-time error of the firing event, `LifecycleBreakWithoutLoop` ("… fired outside any loop"). `no_error` does not suppress it. |
| `code` | An integer `0`–`255`, default `0`. When the broken loop is the root invocation's (`claudine compose` of a looping document, or a looping root sequence), the process exits with it. An inner loop's `code` appears only in the summary line, and the run continues. |
| `reason` | Optional text; may interpolate `{{ … }}`. The summary prints `loop broken: <reason> (code N)`, or `loop broken (code N)` without one. Loops that end by their condition or by `max` print no such line. |
| Precedence | Any failure beats a pending `break`: an unhandled sibling failure, a failing `finalize`, or a `break` fired from `failure`. A leg failure handled by `fail_fast: false` does not. Ctrl-C overrides it (exit `130`). A `retry` discards it. |
| Concurrent group | The group carries the first breaking leg in declaration order, after every leg settles. |

### `prep`

| Rule | Detail |
|------|--------|
| Return | Exit `0` returns, including a target whose `initialize` skipped or whose own root loop ended by `break` with code `0`. Any other status fails the call. |
| Failure | An action failure of the caller's current event, `LifecyclePrepFailed` ("`prep` of `<target>` failed: <cause>"). It takes the event's ordinary error route; `no_error: true` on the `prep` tolerates it. `err.code` and `err.detail` are the target failure's own when it has a code (`agent/missing`, …), else the typed cause classification. In `failure` or `finalize` the event is not re-entered and the original error stays primary. |
| Cycles | Calls and `proxy` handoffs share one cycle domain and the 16-hop limit (`MAX_PROXY_HOPS`) over the active chain: `LifecyclePrepCycle` ("would re-enter an active call or exceed the hop limit"). A returned call is released, so calling the same helper again is legal. Concurrent legs keep separate chains. |
| Inputs | The target starts with its own frontmatter and inherits the caller's live state beneath it, by [What a called document receives](#what-a-called-document-receives). The invocation's setters apply to it, and the call's `with:` outranks its own values. A file the caller already selected reaches it as the same file (see [Inherited values are resolved data](#inherited-values-are-resolved-data)). The caller's `loop`, `seq`, and `group` roots do not reach it. |
| Output | Reported under the target. Nothing is appended to the caller's `seq.outputs`, and the target's frontmatter, loop frames, and `set` writes never merge back. |
| Resolution | Relative to the document that authored the directive, by the [`proxy` rules](#how-a-proxy-target-is-found). |

## `--dry-run`

`--dry-run` fires no lifecycle events: it is a passive check that never builds a lifecycle runtime, so no event runs, no dynamic `proxy` is followed, and no `prep` target runs. It runs no command either: `$( … )` expansions, `::shell` lines, and `shell:`/`side_effect:` tasks are withheld and reported as not checked. Turning a dry run into a lifecycle simulation is an explicit non-goal. Because no handoff is followed, a routing document's preview names the provider and model the router holds, not those a target that authors its own would launch with. See [Composition — Dry Run](../composition.md#dry-run) and [Sequences — Dry run](sequences.md#dry-run).
