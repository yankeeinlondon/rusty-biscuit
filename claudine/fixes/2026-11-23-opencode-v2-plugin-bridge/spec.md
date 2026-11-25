---
status: proposed
created: 2026-11-23
area: claudine
packages:
    - claudine
rulings:
    - the generated bridge targets OpenCode V2 only; no dual V1/V2 export
    - the bridge is SDK-free at runtime (plain-object default export) unless a
      live load proves the plain object rejected
    - the absolute claudine binary path stays baked in, with sync detection that
      rewrites a foreign-host path
$schema:
    status: |-
        enum(
            draft-spec,
            finalized-spec,
            planned,
            implemented,
            review-findings,
            human-in-the-loop,
            completed,
            on-hold,
            abandoned
        ) -> an indicator of progress for this specification
    reviewed: boolean -> indicates whether the specification file has been reviewed by another agent from the one which created the spec
    reviewed_by: string -> the agent and model used in the spec review
    reviewed_on: date -> the date the spec was reviewed
    review_iterations: number -> the number of implementation reviews have taken place in the review/fix cycle
    clarified: boolean -> indicates whether the specification was built -- _in part_ -- with the 'clarify.md' prompt
    implemented: boolean -> indicates whether this spec's plan has been implemented
    implemented_by: string -> the agent who implemented the plan
reviewed: true
reviewed_by: "codex/gpt-6.2-sol"
reviewed_on: "2026-11-23"
review_iterations: 0
needs_rulings: true
required_rulings:
    - Whether the OpenCode V2 bridge should only deliver events or also enforce Claudine tool and permission decisions
---

# Restore the Generated OpenCode Bridge on V2

## Problem

On 2026-11-23, the OpenCode 2.3.2 background service (`serve --service`)
found `~/.config/opencode/plugin/claudine-bridge.ts` but reported
`PluginModule.LoadError` on load and reload. The loader expected the default
export to be an object with an ID and a setup or effect function. The
[bridge template](../../lib/src/config/opencode.rs) in the `claudine` library
exports a V1 async factory. OpenCode cannot activate it, so the service
repeats the warning and the generated plugin delivers no lifecycle events.
The separate stdout and stderr readers used by the Claudine wrapper still
have their own event sources. See [the OpenCode 2.3.2 loader][loader].

The same generated file pointed to `/home/ken/.cargo/bin/claudine` on a host
where Claudine was installed at `/Users/ken/.cargo/bin/claudine`. The current
bridge discards execution errors, so fixing the export alone would still
leave this installation silent. Sync compares only the set of Claudine event
names, so it can skip both a stale template and a foreign executable path.

## Goals

1. Running `claudine sync` installs a bridge that OpenCode V2 can discover and
   activate. Each supported event selected in Claudine's config invokes
   `claudine handle` with a payload the OpenCode adapter can read.
2. Sync repairs an older bridge and a copied bridge whose executable path
   belongs to another host, even when their reported event sets match the plan.
3. Claudine reports which events it can deliver and documents what those
   events mean on V2, including the distinction between an event arriving
   and an OpenCode operation being blocked.

## Decisions

### Load the bridge as a local V2 plugin

Target OpenCode V2 using 2.3.2 as the reference release. Keep the existing
Claudine-managed `plugin/claudine-bridge.ts` path. The 2.3.2 discovery code
reads both `plugin/` and `plugins/`, including standalone TypeScript files.
Keeping the existing path lets the normal atomic write replace the V1 file
in place and avoids loading two copies. Preserve the current creation of
minimal `opencode.json` when needed and leave existing OpenCode configuration
and other plugins alone. A host still using V1 should use a Claudine release
that generates a V1 bridge. See [OpenCode 2.3.2 plugin discovery][discovery].

Export a plain object with `id: "claudine-bridge"` and `setup(ctx)`. The
tagged V2 loader validates those fields directly and the SDK's
`Plugin.define` returns the same object it receives. The generated file
uses only built-in process APIs at runtime. Verify the real load in an
isolated OpenCode service. If it fails, identify whether discovery, module
loading, or setup failed before attributing the failure to the export. If a
supported release demonstrably requires the SDK, bring that evidence to the
author before adding dependency management. A shared config directory can
contain dependencies used by other plugins, including the V1 SDK. See
[the OpenCode 2.3.2 loader][loader] and [the SDK definition helper][define].

### Map each event to the operation that produces it

Use the tagged event inventory and hook types when implementing this table.
The table describes the recommended observation-only scope pending the
[author's policy decision](#should-the-bridge-enforce-claudine-decisions).

| Claudine event | OpenCode V2 source | What it observes |
| --- | --- | --- |
| `session_start` | `session.created` | Creation of a session. Resuming an existing session does not create it again. |
| `session_end` | `session.deleted` | Session deletion, which is the existing mapping. Closing a client can leave the session available to resume. |
| `turn_complete` | `session.execution.succeeded` | Successful completion of a session execution, including its tool-driven model steps. |
| `turn_error` | `session.execution.failed` | Terminal execution failure. Per-step failures and retries do not each constitute a turn failure. |
| `after_model` | `session.step.ended` | A finished assistant step with its own cost and token usage. Forward this event alone for that step. |
| `human_in_the_loop` | `permission.asked` | OpenCode has posted a pending permission prompt. Preserve this notification even when permission evaluation is also selected. |
| `permission_request` | `ctx.permission.hook("evaluate", …)` | A permission check whose current effect is `ask`. Evaluations that already allow execution should never make Claudine report that the agent is waiting. |
| `before_prompt` | `ctx.session.hook("prompt", …)` | User prompt admission. Read `event.prompt.text` when present. |
| `before_model` | `ctx.session.hook("context", …)` | An agent-loop model request, including continuation after a tool. Auxiliary requests, such as title generation, use separate hooks. |
| `before_compact` | `ctx.session.hook("compaction", …)` | Preparation for a checkpoint summary, before the model request. |
| `before_tool` | `ctx.tool.hook("execute.before", …)` | A tool is about to run. |
| `after_tool` / `tool_error` | `ctx.tool.hook("execute.after", …)` | One hook routes `completed` to `after_tool` and `error` to `tool_error`. Cancellation without a completion callback does not synthesize either event. |
| `notification` | `tui.toast.show` | A toast actually published by OpenCode on the server event stream. Read its `data.message`. |

**Reader note.** V2 retains several familiar event names. Use the meaning of
the event to pick a source. Session deletion is distinct from turn completion,
and a turn can contain several finished assistant steps. The finished step
already carries usage, so the V1 filter for completed assistant message
updates has no role in the new subscription. The tag's session schemas,
server event inventory, and tool hook types define these boundaries.
[Session events][session-events] · [Server event inventory][manifest] ·
[Tool hooks][tool-hooks] · [Permission hook][permission-hook]

Verify that each selected source actually delivers on the reference release.
If a published event type has no corresponding delivery path, document the
gap and omit it from native registration. Keep subagent start and stop out
of this bridge migration. The wrapper's stream-derived subagent events have
their own lifecycle and continue to be handled there. See
[OpenCode's V1 migration guide][migration] and [V2 server plugin guide][server].

Update the [OpenCode provider facts](../../docs/providers/facts/opencode.yaml),
then regenerate the catalog with `cargo run -p claudine-gen -- generate`.
The [generated mapping table](../../lib/src/provider/opencode/data.rs) in the
`claudine` library drives support and registration reporting. Update its
native names and registration flags together with the bridge and adapt the
catalog's expected-output tests. Keep legacy JSON parse aliases used by
existing callers in the OpenCode adapter, or in the shared catalog where
they remain appropriate. Acceptance of an older payload by `claudine handle`
is independent of support for installing a V1 plugin.

### Register and stop forwarding as one plugin activation

Use one subscription filtered to the selected server event types and any
events needed to associate a finished model step with its model. Those
supporting events never invoke Claudine on their own. Skip creating the
subscription for a hooks-only plan because V2 treats an empty type list as
an unfiltered subscription. Register a native hook only when the plan needs it.
The two tool outcomes share one registration and each outcome checks its own
selection. Return cleanup from setup to abort the subscription. OpenCode
disposes hook registrations when the plugin unloads. A setup failure must
leave no subscription running. Handle stream errors without an unhandled
promise rejection. Exercise a reload to verify that each event is delivered
once, including when a service has more than one active project. See
[plugin subscription and hook lifecycle][server] and
[OpenCode 2.3.2 subscription filtering][host].

Launch Claudine directly with an argument array and send JSON on stdin.
Use an asynchronous child process so an event handler does not block the
OpenCode server's JavaScript thread. Process events from the subscription
in order and await hook delivery where the event must be seen before the
operation proceeds. Bound each invocation using Claudine's existing
handler deadline as the reference. Report execution failures with a
rate-limited diagnostic identifying the bridge and the executable, without
logging event payloads. On unload, stop accepting events and cancel any
in-flight invocation the bridge owns.

### Preserve the handler's event and project context

The `claudine-cli` package's [`handle` command](../../cli/src/commands/handle.rs)
uses the event argument as a log label and dispatches from the JSON on stdin.
Use a unique `event_type` for each canonical Claudine event in the V2 bridge
payload. Teach the `claudine` library's
[OpenCode adapter](../../lib/src/hook_adapters/opencode.rs) to recognize
these values for the V2 bridge and preserve native names for diagnostics and
notification metadata. This also disambiguates success and error payloads
from the same OpenCode hook.

- Public events place the event body under `data`. Project session identity
  from `data.sessionID`, and project the cost and tokens from
  `session.step.ended` into the adapter's existing usage fields. The step's
  start record carries the model reference. When `after_model` is selected,
  use that record to retain one current model reference per session and
  match it by assistant message ID. Clear it on step completion or failure,
  execution termination, session deletion, or plugin unload. A completion
  without a matching start still carries usage and omits model identity.
  Decode a structured execution error into a useful error message.
- Resolve the event's owning directory from its location or session context.
  Use the hook's location when OpenCode establishes that the hook belongs to
  that location. Use the same directory for the payload's `cwd` and the
  child's working directory, so repository overrides are resolved in the
  project that produced the event. A service can handle several projects.
  If a session event cannot be attributed to its project, skip it with a
  diagnostic instead of dispatching under an unrelated project's config.
  Sessionless notices can use the location that OpenCode delivered them to.
- For tool hooks, preserve `tool`, `session_id`, `call_id`, and `args` from
  `event.tool`, `event.sessionID`, `event.id`, and `event.input`. On
  success use `result.output` when present and `result.content` otherwise.
  Carry `result.metadata` when present and supply a title only when the
  source provides one. V2's result has no top-level title. On failure use
  `event.error.message` and omit success-only fields. See
  [the OpenCode 2.3.2 tool types][tool-types].

### Repair generated files on sync

Read registration metadata from a delimited, machine-readable section of the
generated file. Record the bridge format version, the exact serialized
executable path, and the canonical event set. Keep event selection keyed by
canonical event name so that multiple outcomes can use one native hook.
Scope the old literal parser to the V1 event map when reporting legacy
registrations. Only the V2 metadata proves that a file is current.

For a nonempty supported plan, compare the set of desired events, format
version, and decoded executable path with the existing file. Rewrite through
the existing atomic registration path if any differs, or if the metadata is
missing or malformed. Serialize the path as a JSON string literal and use
that same executable for the invocation. Test spaces, Unicode, and Windows
backslashes and drive prefixes. Resolve the executable once per registration
attempt. If the existing lookup yields only the bare `claudine` fallback,
report that sync could not resolve a local executable and leave the current
file in place. The long-lived service may have a different search path from
the shell running sync.

When the supported set is empty, remove any Claudine bridge at the managed
path, even if its metadata is stale or unreadable as a registration record.
Repeated sync with no bridge or with a current unchanged bridge is a no-op.
Dry run must report a pending repair or removal using the same comparison
as a normal sync, without writing the file. Document that the generated file
belongs to the host where it was produced.

### Update the user documentation

Update the Claudine README overview and the
[unified events guide](../../docs/topics/unified-events.md), including its
support and blocking tables, and the
[wrapper guide](../../docs/topics/building-an-agent-wrapper.md). Explain how
to run `claudine sync`, confirm activation, and repair a copied bridge.
Explain which operations the bridge observes or can block once the author
decides the policy below. Update the Claudine repo skill and any caller skill
that covers the changed behavior. Publish changed caller skills with
`just publish-skills`.

## Open Questions

### Should the bridge enforce Claudine decisions?

The `claudine` library's [OpenCode adapter](../../lib/src/hook_adapters/opencode.rs)
advertises blocking for `before_tool` and `permission_request`. The old
generated plugin discarded stdout and ignored child failures, so it never
applied those responses. Returning to a working bridge makes the choice
visible again. In particular, the observation-only permission hook reports
a proposed `ask`. OpenCode can still settle that check without posting a
prompt, so the dashboard must use `human_in_the_loop` for an actual
permission wait and clear that wait on its existing turn boundaries. The
`claudine-cli` package's [`handle` command](../../cli/src/commands/handle.rs)
currently treats both event kinds as evidence of a wait. Keep this correction
specific to the new OpenCode payloads so other providers retain their existing
status behavior. Tell users to enable `human_in_the_loop` for actual prompt
notifications. Dashboard updates still require a Claudine wrapper session
identity. A native OpenCode session ID alone cannot identify that wrapper
session in a shared service. See
[OpenCode 2.3.2 permission evaluation][permission-core].

- **Restore event delivery only (recommended).** Pros include preserving the
  behavior of the shipped bridge and leaving OpenCode in charge of tools and
  permissions. Make V2 payloads observational in Claudine's dispatch and
  capability reporting, and explain that a configured denial cannot stop
  OpenCode through this bridge. The cost is that users who rely on the
  documented blocking capability need an OpenCode-native policy for now.
- **Enforce denials in this fix.** The benefit is that Claudine's reported
  blocking capability would match what users can rely on. The cost is a new
  enforcement contract in a service process. It requires verified V2 tool
  rejection and permission behavior, response and timeout handling, and
  explicit decisions about failures and how existing OpenCode policy
  interacts with Claudine's decisions. A Claudine allow must never broaden a
  native restriction.

Recommend restoring event delivery only. It fixes the reported outage while
preserving the effective authority of OpenCode's policy. Update the
observation and blocking descriptions in the same change so users can tell
what the bridge guarantees.

## Verification and acceptance

1. Test sync using temporary configuration and controlled executable paths.
   Cover a fresh registration, an unchanged V2 bridge, a V1 bridge with the
   same event set and path, a V2 bridge with a foreign path, malformed
   metadata, unresolved executable, deselected events, and an empty supported
   plan. Check registration reporting, dry-run parity, and preservation of
   user-owned OpenCode files. Check Windows-style path serialization on
   every test host.
2. Exercise the generated bridge's subscription filters and hook callbacks
   with representative V2 inputs. Assert which launcher calls are made
   for independently selected tool success and error, missing optional fields,
   and a handler failure. Use the real `handle --provider opencode` dispatch
   path with isolated fixtures to verify event classification, project
   selection, usage, and status behavior. Source text containing a payload
   key is insufficient evidence that OpenCode supplies it or Claudine reads it.
3. On one host, run an isolated OpenCode 2.3.2 service with a temporary
   config and a disposable working directory, using the generated artifact
   in the managed path. Check activation and reload, delivery of a session
   event and a harmless tool event, and a single delivery across reload and
   project instances. Check the version-specific event sources in the tagged
   code, and exercise any mapping whose production delivery remains uncertain.
   Record the release and what actually ran. Keep this a local compatibility
   check outside CI and use headless commands so no window gains focus.
4. Run `just test` and `just lint` in the Claudine area. Include the catalog
   drift check and update the event support expectations. Keep the wrapper's
   stdout and stderr regression tests passing. The live check establishes
   integration with the tested OpenCode release and host.

## Non-Goals

- Supporting V1 in the new bridge or fixing third-party V1 plugins.
- Porting the Kilo Code bridge or refreshing the fleet-wide research snapshot.
- Redesigning how Claudine reads OpenCode wrapper stdout and stderr or changing
  how unrelated providers register hooks.

[loader]: https://github.com/anomalyco/opencode/blob/v2.3.2/packages/core/src/plugin/module.ts
[discovery]: https://github.com/anomalyco/opencode/blob/v2.3.2/packages/core/src/plugin/source-directory.ts
[define]: https://github.com/anomalyco/opencode/blob/v2.3.2/packages/plugin/src/promise/plugin.ts
[session-events]: https://github.com/anomalyco/opencode/blob/v2.3.2/packages/schema/src/session-event.ts
[manifest]: https://github.com/anomalyco/opencode/blob/v2.3.2/packages/schema/src/event-manifest.ts
[tool-hooks]: https://github.com/anomalyco/opencode/blob/v2.3.2/packages/plugin/src/promise/tool.ts
[tool-types]: https://github.com/anomalyco/opencode/blob/v2.3.2/packages/schema/src/tool.ts
[permission-hook]: https://github.com/anomalyco/opencode/blob/v2.3.2/packages/plugin/src/promise/permission.ts
[permission-core]: https://github.com/anomalyco/opencode/blob/v2.3.2/packages/core/src/permission.ts
[host]: https://github.com/anomalyco/opencode/blob/v2.3.2/packages/core/src/plugin/host.ts
[migration]: https://opencode.ai/docs/build/plugins/migrate-v1
[server]: https://opencode.ai/docs/build/plugins/server
