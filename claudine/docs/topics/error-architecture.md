# Error Architecture

Claudine reports a typed problem through one classified user event. The same
finished record supplies a machine diagnostic, a lifecycle `err` value, and a
human log entry. Its observation time, severity, location, cause and message
are reused across these readers.

```mermaid
flowchart LR
    T[Typed producer] --> O[Capture occurrence]
    O --> C[Prepare embedded template]
    C --> R[Report record]
    C --> E[Lifecycle err]
    C --> L[Terminal or HTML entry]
```

The message is written by the code's Markdown template in
`darkmatter/user-events/`, never by Claudine's Rust: a producer sends typed
facts and the template turns them into the title, the explanation, and the
remedy. The report record and lifecycle `err.message` hold that prose alone.
Only the terminal or HTML entry adds the source excerpt a template places,
cut from text captured when the problem was found. The shared contract has
the full flow:
[From capture to each reader](darkmatter/docs/errors/user-events.md#from-capture-to-each-reader).

## Public records and internal snapshots

Public codes have slash-separated segments: `agent/plan-capped/weekly` has
`type: agent`, `subtype: plan-capped` and `kind: weekly`. A two-segment code
omits `kind`. `severity` is `error`, `warn`, `info` or `debug`. The run's
verdict is independent: making a warning blocking leaves its severity `warn`.

The public shape is Darkmatter's `user_events::UserEvent`. It has `title`,
Markdown `message`, UTC `at`, optional `origin`, `disposition`, `retry_at`,
`location` and one immediate `cause`; `trail`, `related` and object `detail`
are always present. Unknown optional values are omitted. The cause has its
own classification and detail and cannot contain another cause.

Every event Claudine delivers has `app: claudine`, including one a Darkmatter
check produced and its cause. Attribution happens wherever Claudine captures,
selects, or delivers an occurrence (`diagnostics::user_events::attributed`,
which calls Darkmatter's `EventOccurrence::with_app`), and keeps the event's
observation time, facts, and single terminal delivery. A message template
reads `err.app` to name Claudine's own commands; a handler can read it too.

Each classification declares the fields that handlers can read in `err.detail`.
For example, `agent/unsupported` can report the redacted forwarded `argument`,
and `session/conflict` declares `interactive_origin` and `timeout_origin`.
Each origin has either a `supplier` string or the document's `file`, `key`,
`line`, and `column`.

An `agent/*`, `session/*`, `shell/*`, or `system/*` event carries typed facts
only, and its template writes the whole message from them.
`err.detail.reason` is a snake_case token
that says which condition was met (`model_required`, `single_not_installed`,
`provider_tail_mismatch`, `step_silence`, `spawn_failed`, `file_load`, …), so a
handler can tell two causes
of one code apart without reading the message. An `internal/bug` event has no
`reason`: `err.detail.invariant` names the check that failed. The only free
text is a quotation from outside Claudine under a name that says whose words
they are: `provider_message` (the provider), `os_error` (the operating
system), `stderr` (a command), `parser_message`, `git_error`, and `prompt` (a
question the provider asked a person). Claudine's producers mask secrets in
every quotation they send:

```yaml
failure:
  - when: "err.code == 'agent/missing' && err.detail.reason == 'model_required'"
    then:
      - warn: "{{ err.detail.provider }} needs a model; set one of {{ err.detail.env_vars }}"
  - when: "err.code == 'agent/exited' && err.detail.provider_message"
    then:
      - warn: "the provider said: {{ err.detail.provider_message }}"
```
 See the
[user-event catalog](darkmatter/docs/errors/user-events.md) for more examples.

A refused setting in a Claudine configuration file is `config/invalid-value`
with `reason: invalid_setting` whatever is wrong with it, so the record also
names the rule that was broken in `err.detail.rule`, with the operands of
that rule as facts of their own:

| `err.detail.rule` | Facts that describe it |
| --- | --- |
| `type_mismatch`, `kind_check`, `invalid_file_reference` | `actual_type`, and `value` as the file wrote it (masked, at most 80 characters); `validator_message` quotes the validator, or `keyword` holds the typed rule when a SimplifiedSchema keyword refused the value |
| `no_form_matches` | `actual_type` and `value`: the value fits none of the forms the setting accepts |
| `constraint_violation` | `value`, and the limit that was broken: `minimum`, `minimum_items`, or `pattern`; `validator_message` (or the typed `keyword`) when the limit is none of those |
| `missing_required` | `missing_key` |
| `removed_key`, `unknown_key`, `near_miss_key` | `replacement`, when the schema names one |
| `exclusive_settings` | `name` and `other`, the two settings that cannot both be set |
| `requires_one_of` | `name` and `other`, of which one is required |
| `flat_entry` | `entry_kind` |
| `unreadable` | `os_error` |
| `conversion_interrupted`, `backup_conflict`, `not_convertible`, `write_failed`, `readback_mismatch`, `cleanup_failed` | `path`, when the failure is about another file |
| `schema_unprepared` | none; Claudine's own schema failed to load |

```yaml
failure:
  - when: "err.code == 'config/invalid-value' && err.detail.rule == 'constraint_violation' && err.detail.minimum"
    then:
      - warn: "{{ err.detail.property }} is {{ err.detail.value }}; it must be at least {{ err.detail.minimum }}"
  - when: "err.code == 'config/invalid-value' && err.detail.rule == 'exclusive_settings'"
    then:
      - warn: "set {{ err.detail.name }} or {{ err.detail.other }}, not both"
```

A hook payload Claudine could not translate is `agent/malformed` with
`reason: adapter`; `err.detail.failure` says why (`missing_field`,
`invalid_field_type`, `unknown_event`, `response_not_supported`,
`unclassified`) and `field`, `expected_type`, or `event` names what it was
about.

### Where the facts of a runtime event come from

Claudine learns of a runtime failure in five ways. Each one has a producer
that names the failure with a token and sends only the facts the selected
template declares. None of them sends a sentence: a provider's message, a
snapshot's rendered text, and Claudine's own error text never become
`detail.reason`.

| Producer | What it reads | `detail.reason` | Facts it sends |
| --- | --- | --- | --- |
| `diagnostics::user_events::from_signal` | a provider signal, captured once in `ObservedSignal` | the signal's kind, such as `usage_capped`, `rate_limited`, `step_timeout`, or `permission_denied_read` | `provider` and the signal's typed fields (`status_code`, `reset_at`, `retry_after_ms`, `limit_ms`, `cycle_len`, `repeats`, `lines`, `bytes`, …); the signal's message as `provider_message` |
| `diagnostics::user_events::from_runtime_kind` | the error-kind label of a run summary or a failed lifecycle action | the label in lowercase, such as `step_silence`, `agent_failure`, or `capacity_limit` | the members of the summary that the template declares, each with its declared type, and `provider_message`; a `reason` sentence in the summary is dropped. A summary labeled `provider_overloaded` goes to `from_signal` instead, as an overload signal with HTTP status 529 |
| `diagnostics::user_events::from_snapshot` | a persisted `DiagnosticSnapshot`, after the live error is gone | the persisted code with `.` written as `_`, such as `cap_plan_limit`, `io_read_failed`, or `provider_exited` | the members of the snapshot's detail that the template declares; a persisted `limit_kind` of `weekly` or `5-hour` becomes `limit_ms` and selects the matching `agent/plan-capped` child |
| `diagnostics::user_events::from_claudine_error` and `from_harness_error` | a typed `ClaudineError` or `HarnessError` | a token naming the variant, such as `provider_overlay_failed`, `config_write`, or `command_not_found` | the variant's operands (`path`, `command`, `timeout_ms`, …) and the operating system's message as `os_error` |
| `CompositionError::attach_classified` | a typed `CompositionError` wrapper | a token naming the variant, such as `loop_rate_limited`, `sequence_task_prompt_failed`, or `approval_changed` | the variant's operands, from the `agent_facts` and `system_facts` modules under `composition/error/user_events/` |

The `agent/*`, `session/*`, and `system/*` templates are closed: a fact one of
them does not declare, or a value of the wrong type, would cost the event its
message. `diagnostics/user_events/runtime_facts.rs` therefore filters every
loosely typed bag (a run summary's detail or a snapshot's) before capture.
`owns(code)` says whether a code belongs to those three families, and
`admitted(code)` lists the facts its template declares; anything else in the
bag is dropped. `admitted` is a list kept by hand, one arm per template: it
is not read from the template. A fact added to one of these templates reaches
a run summary's or a snapshot's event only after its name and type are added
to that template's arm, and the tests beside it
(`tests::agent_session_proofs`, `tests::runtime_proofs`) drive every code
with a full bag to keep the two in step.

For example, a run summary with the kind `rate_limit`, the provider's text
`"429 Too Many Requests"`, and a five-second retry delay produces:

```json
{
  "code": "agent/rate-limited",
  "detail": {
    "reason": "rate_limit",
    "provider": "claude",
    "provider_message": "429 Too Many Requests",
    "retry_after_ms": 5000
  }
}
```

A snapshot is restored only when its code and detail still prove a specific
verdict. For example, a persisted `io.read_failed` is restored as
`system/file/not-readable` only when its detail records `operation: read`;
otherwise the native record is reported as it was saved.

An error that no producer classified is reported as `internal/bug` with
`invariant: unclassified_error` and `operation: command`. The error's own text
follows as a second entry that carries no classification, because that text
is not a fact and nothing else says what went wrong.

`DiagnosticSnapshot` remains the internal persistence and existing wire
boundary. Its legacy fields do not define public handler aliases. Typed
`Diagnostic` implementations and effective-diagnostic selection remain useful
for selecting a failure; they do not classify text. Document wrappers reuse
the typed Darkmatter occurrence, and provider signals are captured once in
`ObservedSignal` and retained through final reporting.

A lifecycle failure with only a rate-limit label retains `warn` severity
even when the run stops. When the provider supplied a captured occurrence,
the handler reads the severity of that occurrence.

## Handle an exact event or a family

Use an exact code for one case. Ordinary string equality never matches a
child code implicitly:

```yaml
failure:
  - when: "err.code == 'agent/plan-capped/weekly'"
    warn: "The weekly window is exhausted. Retry after {{ err.retry_at }}."
  - when: "err.type == 'agent' && err.subtype == 'plan-capped'"
    warn: "An account usage window is exhausted."
```

Narrow a cause independently of the outer event:

```yaml
failure:
  - when: "err.code == 'lifecycle/failed' && err.cause.code == 'shell/failed'"
    warn: "The lifecycle command failed: {{ err.cause.message }}"
```

Darkmatter calls the equivalent event `failed`; Claudine calls it `failure`.
Both expose the same record fields. Use explicit disposition equality for
retry policy, such as `err.disposition == 'transient' || err.disposition ==
'throttled'`. The producer's `retry_at` is a UTC bound; the retry directive
still decides how long it may safely wait.

## Refused lifecycle actions

A lifecycle action Claudine cannot run where it was written is refused under
`lifecycle/not-allowed`. Three refusals have their own child codes because
their remedies differ:

- **`lifecycle/not-allowed/resume`**: a `resume` would continue a live
  session after the refreshed document changed what the session was launched
  with. The remedy is `retry`, which starts a new session.
- **`lifecycle/not-allowed/resume-setting`**: nothing changed, but the
  provider's resume command cannot carry one of the session's launch
  settings (OpenCode with a replaced system prompt). `err.detail.provider`
  names the provider and `err.detail.settings` the setting names, never their
  values. The remedy is again `retry`.
- **`lifecycle/not-allowed/shell`**: a `shell` action reaches `initialize`,
  written there or installed by a `proxy` overlay. The remedy is to move it to
  `start` or later; no approval can allow it. When an overlay installed it,
  the location names the document that wrote the overlay.

Every other refusal stays on the parent, with a `detail.reason` token such as
`no_live_session`, `defer_unsupported`, or `misplaced_when` (the full list is
in [the shared event contract](darkmatter/docs/errors/user-events.md#refused-lifecycle-actions)).
Classification follows the typed error, never its text: `classification`
selects the shell child for a `LifecycleActionPlacement` whose action is
`shell` at `initialize`, the resume child for
`CompositionError::LifecycleResumeIncompatible`, and the resume-setting child
for `CompositionError::LifecycleResumeSettingUnsupported`.

```yaml
failure:
  - when: "err.type == 'lifecycle' && err.subtype == 'not-allowed'"
    warn: "An action was refused where it was written: {{ err.detail.reason }}"
  - when: "err.code == 'lifecycle/not-allowed/resume'"
    warn: "Launch settings changed: {{ err.detail.changed[0].property }}"
  - when: "err.code == 'lifecycle/not-allowed/resume-setting'"
    warn: "{{ err.detail.provider }} cannot resume with: {{ err.detail.settings[0] }}"
  - when: "err.code == 'lifecycle/not-allowed/shell'"
    warn: "Move the shell action from initialize to start."
```

`err.code == 'lifecycle/not-allowed'` matches only the parent; the type and
subtype test matches all four. A resume refusal ends the document's run, so
a `retry` in the same document's `failure` does not run; the sequence or
group that runs the document can `retry` it (see
[Composition — Recovering from a refused resume](composition.md#recovering-from-a-refused-resume)).

### What a resume refusal publishes

`LifecycleResumeIncompatible { source_path, changed }` carries the typed
result of `SessionCompatibilityKey::incompatibilities`, which compares the
key that opened the live session (`before`) with the refreshed plan's key
(`after`). `err.detail.changed` lists one item per changed setting in the
comparison's order: `property` is a token, and `before` and `after` appear
only for values that are safe to show.

| `property` | Values published |
| --- | --- |
| `provider`, `model`, `binary`, `resume_protocol`, `workspace_cwd`, `permission_mode`, `interactivity`, `structured_output` | `before` and `after`, masked by `secrets::mask_secrets`; a side with no model is omitted |
| `system_prompt`, `mcp_servers`, `overlay`, `extra:<key>` | none: their encodings hold prompt digests, server arguments, or environment patches, so only the token is published |

```json
"detail": {
  "reason": "resume_incompatible",
  "changed": [
    { "property": "model", "before": "claude-sonnet", "after": "claude-opus" },
    { "property": "system_prompt" }
  ]
}
```

The message template owns the human labels ("the model", "the system
prompt"); the native `Display` lists the tokens, and Claudine's status block
keeps its labels through `SessionCompatibilityProperty::label`. The refusal
still happens after `start` and before any second launch, then runs `failure`
and exactly one `finalize`.

## Preserve typed evidence at the producer

`composition::report_diagnostics` projects document checks in their existing
order. It preserves supplier origin, schema pointers, original references,
approvals and data locations in typed detail or display evidence. A wrapper
must carry its typed cause rather than reconstruct it from prose. A supplied
value without an authored position never borrows the displaced value's line.

### Where a refusal is located

This section covers the `location` of a refusal and the lines an entry shows for
it, so you can predict where a report will point and read `err.location` in a
handler. An entry prints only the file's name and the marked lines; the `line` and
`column` described here are in `err.location` and in a data output. A location is `file`, then `line`, then `column`,
and each part is present only when the program proved it from text it had
already read. A real run and `--dry-run` name the same file and line for the
same refusal.

**A value that is wrong is located at the value.** `location` holds the position
of the value's first character. The entry marks its line with `▶` and highlights
the value (`^^^` without color):

```text
┃ seq.yaml
┃
┃       until: "true"
┃ ▶     max: 0
┃            ^
┃     sequence:
```

**A mapping refused for a key it does not write is located at the property
that holds it**, since the missing key has no text of its own and the
mapping's first key is not at fault. A `loop:` with no `until` or `while`, and
a `group:` with no `tasks`, are placed at the `loop` or `group` key:

```yaml
sequence:
  - name: inner
    loop:        # ← the refusal's location: line 5, column 5
      max: 2     #   not here: `max` is fine
    sequence: [ … ]
```

**A missing declared input is located at its declaration.** When the document
that needs the value declares it under an inline `$schema`, the location is
that `$schema.<name>` line in that document. A real run names the line; the
dry run, which indexes every key of the files it reads, adds the key's
column. When the declaration lives in another file (`$schema: ./shape.yaml`,
a trigger), the location is the document alone:

```yaml
---
$schema:
  topic: string(required; eager)   # ← line 3, the location when `topic` has no value
---
```

**A column is never invented.** A location that proves only a line has no
column, and the entry marks the whole line; only a refusal whose character was
found in the text has both. A value supplied from outside the document (a `key=value` setter, a
task's `with:`, a lifecycle `set`) is not written in it, so its refusal names
the file alone and shows none of the document's lines, which hold the value it
replaced.

A site is the whole property: when its value spans several lines (a mapping,
a list, a block scalar, a sequence task), every one of them is marked. A key
the schema does not declare, or has removed, is located at that key, at the
root or inside an object:

```text
┃ doc.md
┃
┃           keep: string
┃   settings:
┃ ▶     keeep: x
┃       ^^^^^^^^
┃   other: neighbor
┃   ---
```

A file a parser could not read (a YAML or JSON sequence source) shows the
line the parser stopped at, in that file, in a real run and a dry run alike.

```mermaid
flowchart TD
    A[Refusal] --> B{Value written in the document?}
    B -- no, supplied --> F[file alone]
    B -- yes --> C{Which text is at fault?}
    C -- a value --> V[line and column of the value, which is marked]
    C -- a key the schema refuses --> U[the key's own line, never the object that holds it]
    C -- a key the mapping lacks --> K[line and column of the holding property]
    C -- an input with no value --> D{Declared inline in this document?}
    D -- yes --> S[line of the $schema declaration]
    D -- no --> F
```

A sequence `loop:` refusal stops a real run before its preflight report is
built, so the run places it itself, from the document text it already read
(`CompositionError::locate_loop_refusal`). The same holds for every other
refusal that stops a real run before that report, so a real run and a dry run
show the same lines:

| Refusal in a real run | Placed by | Shown at |
| --- | --- | --- |
| a sequence root or task the admission refuses (an unknown source operator, a reserved `with` key, a misplaced `when`, a lifecycle value of the wrong shape, a `kind: list` run as a sequence, a Markdown row with its own action, `interactive: true` on the root) | `locate_sequence_refusal` | the position the admission proved, else the key or value in the root's text |
| a read of a retired name | `locate_removed_read`, and the lifecycle binding that renders a task's document | the read in the body, or the frontmatter property that holds it |
| a frontmatter command the shell policy refuses, that a run without a terminal cannot ask approval for, or that the user declines (in the invoked document, a sequence's root body step, or a sequence task's prompt document) | `locate_refused_command`; for a task's prompt document, `PreflightGraph::locate_refused_prompt_command` | the property that wrote the command |
| the `$( … )` command of a sequence root's `sequence:` that cannot be approved or is declined | the sequence command's shell runner, through `locate_sequence_refusal` | the value of `sequence` |
| a `timeout`, `step_timeout`, `timeout_warn`, or `step_timeout_warn` the launch cannot use (`claudine compose` and `inline-compose`, a proxy target, a sequence task's prompt document) | `harness::locate_timeout_refusal` | the value of the refused key, in the document that wrote it (the proxy target, never the router) |
| a sequence task's own `timeout:` that is not a duration | `CompositionError::locate_task_timeout`, from the file text the run's graph captured | the value of the task's `timeout` |

A value a setter, a task's `with:`, or a `proxy.with:` supplied is in no
document, so none of these shows a line for it. Nothing reads the file again
to draw an entry. The first launch that refuses a duration holds the composed
frontmatter and not the document's text, so it reads the document once more to
locate the value; a proxy target's launch uses the text of the read it just
composed. Either keeps the site only when that text writes the very string it
refused: a duration an expression or a lifecycle action produced shows no
line, and neither does a task `timeout:` written as an expression. A wrapper
that knows only the file (a sequence task's launch failure) keeps the located
position, so a `failure` handler reads `err.location.line` and
`err.location.column` for it:

```yaml
# seq.yaml
sequence:
  - name: one
    prompt: ./step.md   # step.md writes `timeout: nope` on line 3
failure:
  - say: "fix {{ err.location.file }} line {{ err.location.line }}"
```

An eager file refusal retains its validator problem through interactive
preparation, so a missing supplied file remains `parameters/missing-file`.
Dropped optional values keep their source, stage and dropped consequence.
`detail.property` is the top-level property the run discarded; a problem with
one member of that value keeps the member's JSON Pointer in `detail.pointer`
with the validator's operands for it (`offending_properties`, `suggestions`,
`replacement`), so the message names the member, not the whole value.
Completion failures show the authored schema statuses and every typed problem,
including properties without an authored schema row. A Markdown row refusal
exposes its action in `detail.property`, its known `detail.row` and `detail.name`,
and the consuming document and contributing source. A list's contributing file
is `detail.file`; `detail.document` names the document that reads it.

Lifecycle warning and container entries add the known event or container scope
as display evidence, preserving the occurrence's original facts and time. A
sequence step emits its captured failure when no document entry already reports
it. Terminal delivery claims are shared, so final reporting does not print the
same occurrence again.

Caller option failures have no authored document location. A removed wrapper
composition option is `parameters/removed`; an invalid `--timeout`,
`--step-timeout` or `--stall-timeout` value is `command/invalid-value`, with
`detail.option` and `detail.value`. These entries have `origin: caller`.
A duration written in document frontmatter instead remains
`parameters/invalid-value` with its authoring evidence.

Human delivery uses `user_events::presentation::LogEntry` with timestamps on
Claudine entries. Existing dry-run, preview, silent and lifecycle stream routes
remain in force. Raw provider output, tool calls and final session prose stay
on their existing routes. A template that cannot be prepared for an
occurrence uses a literal fallback ("The message for this event could not be
prepared.", under the code as its title) with the original facts, severity,
time, cause, and verdict; it never dispatches another failure.

## A producer sends facts, never sentences

This section covers what a Claudine error may put in an event's `detail`,
and how to add a refusal that follows the rule.

The code that detects a problem knows *what* is wrong: which rule was broken
and by which value. It does not write the explanation. It sends a token for
the rule and the values the rule is about, and the event's template (a
Markdown file under `darkmatter/user-events/`) writes the sentence and the
remedy. A document author can then tell two causes apart with
`when: "err.detail.rule == '…'"` instead of matching message text.

```mermaid
flowchart LR
    A[check fails] --> B["error variant<br/>rule token + operands<br/>(native text for Display only)"]
    B --> C["event detail<br/>reason, rule, operands"]
    C --> D["template<br/>one sentence and remedy per rule"]
```

For example, a group with an empty task list is refused like this:

```rust
CompositionError::SequenceGroupInvalid {
    fault: Fault::of(SequenceRule::GroupTasksEmpty),
    problem: "`tasks` must declare at least one task".into(), // Display only
    // …
}
```

The event carries `{"reason": "group_invalid", "rule": "group_tasks_empty",
"group": "checks"}`, and the `sequence/invalid-type` template prints "The
group declares no tasks. Give its `tasks:` at least one task."

| Kind of refusal | Carrier | Rule enum |
| --- | --- | --- |
| lifecycle shape and action arguments | `ShapeFault` (from Darkmatter) | `ShapeRule` |
| `loop:` settings and loop actions | `Fault<LoopRule>`, `Fault<LoopActionRule>` | `composition/error/fault.rs` |
| sequence, group, and task grammar | `Fault<SequenceRule>` | `composition/error/fault.rs` |
| removed spellings | `RemovedSpelling` | `composition/error/fault.rs` |
| configuration, policy, and linking checks | `error::Refusal` | `error::Check` |

Rules for a new refusal:

1. Add a token to the rule enum that fits, and set the operands the sentence
   needs (`subject`, `value`, `actual_type`, `item`, …). Never send a
   sentence, a hint, or a label you composed.
2. Declare the token in the template's `rule: enum(...)`, and add one
   `::block when="err.detail.rule == '…'"` that states the problem and what
   to do about it.
3. Text may travel as a string only when someone else wrote it: a provider
   (`provider_message`), the operating system (`os_error`), a third-party
   parser (`parser_message`), or the document author (`authored_message`).
   When that source gave no words, send a token (a tainted session with no
   provider message sends `taint`), never a placeholder sentence.
4. Run `just user-event-catalog --write` in `darkmatter/`; it rejects a
   declared fact no template reads.

A failed lifecycle action follows the same rule. The event names the
`action`, and the cause travels one of three ways, never as the failing
code's own sentence:

| What failed | What the handler reads |
| --- | --- |
| The cause is already a classified event (a failed `shell` command, a `prep` target that could not be read, a failed `edit`) | that event, as `err` itself or as `err.cause` |
| A side effect was given a file reference it cannot use | `action_failure: file_reference`, with `reference`, `failure` (the resolver's class), and `reference_failure` (the rule, such as `relative_tree_escape`) |
| `set` named a property the program owns, or one that would replace a declaration | `action_failure: reserved_key` or `declaration_key`, with `name` (and `declaration`) |
| A sequence or group failed with no event of its own | `action_failure: child_failed` (a child failed) or `cleanup_failed` (its closing events failed) |
| An operating-system call failed and nothing narrower classifies it (the provider could not be spawned, for example) | `action_failure: operating_system`, with `os_error` quoting the operating system |

```yaml
failure:
    - when: "err.detail.action_failure == 'file_reference'"
      warn: "{{ err.detail.action }} cannot use {{ err.detail.reference }} ({{ err.detail.reference_failure }})"
    - when: "err.detail.action_failure == 'reserved_key'"
      warn: "choose another name than {{ err.detail.name }}"
```

A refused `set` value written as `$( … )` is a `shell/malformed` event, with
the shell rule it breaks in `syntax` (and `suffix_failure`, `suffix`, and
`other_suffix` for a suffix), not a lifecycle shape error.

To type a new cause, add an `ActionFault` variant in Darkmatter
(`darkmatter/lib/src/lifecycle/error.rs`), raise it with
`LifecycleErrorInfo::from_action_fault` (or return an `ActionFaultError` from
a host seam that hands back an erased error), and word it in the
`lifecycle/failed` template.

## Migrate a consumer

Read `err.message` instead of `err.msg`, `err.location` instead of a legacy
source object, and the explicit `err.disposition` instead of the removed
boolean conveniences. `err.type`, `err.subtype` and optional `err.kind` are
classification segments. There is no `category` or `variant` alias. Details
come from the selected embedded template and can be optional; do not assume
an all-null object containing every declared property.

Use the exact replacements in `darkmatter::user_events::migration::CROSSWALK`.
A split selector must expand to every replacement. For example, an undefined
property selector covers both `interpolate/undefined-untyped` and
`condition/undefined-untyped`. Routine notices keep their existing contracts.

See [the shared event contract](darkmatter/docs/errors/user-events.md) for
fields, templates, editor narrowing and the catalog verifier. The following
sections describe the internal selection and persistence machinery.

## Rules for a typed wrapper

1. **Retain the typed cause.** Concrete typed error, `#[from]`, a `#[source]`
   field, or `wrap_err` — the last only where the concrete source stays in the
   chain and no structured context is needed. Never `format!("…{e}")`.
2. **Never box a registered diagnostic you need to reach.** A `#[source]` field
   typed `Box<E>` publishes **`Box<E>`** to the chain: `downcast_ref::<E>()`
   returns `None`, and `Box`'s own `source()` delegates to `E::source()`, so the
   walk **skips `E` at every depth**. Box the *context* instead, as
   `CompositionError::InvalidFileReference` does — boxing the context costs
   nothing; boxing the source costs discoverability. The same trap applies to a
   `Box<E>` reaching `Report::from`/`.into()`: unbox at the boundary
   (`Report::from(*error)`). The recursive `Captured` wrapper is an explicit
   exception: it retains its boxed error and records, delegates its diagnostic
   identity, and exposes the original variant through `presented()`.
3. **An internal snapshot projects a catalog-shaped `detail` object.** Seed
   from `null_detail_for(code)` so every declared key is a *present* key, then
   overwrite what you can populate. An unavailable optional is `null`; a
   top-level `null` detail is a defect. Public user events instead omit
   unavailable optional fields, as described above.
4. **Never invent a field you cannot source.** A field the current resolver
   cannot supply is `null` — not parsed out of `Display`, not back-derived from a
   neighbouring facet. See the `failure` field below for the worked example.
5. **One code per authoring mistake, not per surface.** `InvalidFileReference`
   owns `parameters/malformed-path`, `parameters/missing-file`, `system/file/not-readable` for proxying, expressions, schemas,
   and transclusion alike; `event` and `property` in structured detail tell the
   surfaces apart. That is what keeps one `when:` clause matching as new surfaces
   adopt it.
6. **`code → disposition` is 1:1 and stable.** If two failures would need
   different dispositions, they are different codes — not one code with a
   discriminant. (A `Category` is *not* disposition-uniform; only a code is.)
7. **A wrapper that only adds where its cause failed speaks with its
   cause's identity.** These wrappers hold their typed cause, or a snapshot
   of it when the cause crossed an erased `Report` boundary:

   | Wrapper | Adds | Holds |
   |---------|------|-------|
   | `SequenceTaskPromptLaunch` | the `prompt:` task whose preparation or lifecycle failed | original occurrence and snapshot |
   | `LoopIterationFailed` | the failed pass, exit code and provider kind | original occurrence and optional snapshot |
   | `LifecyclePrepFailed` | the `prep` call whose target failed | original occurrence and snapshot |
   | `PreFlightShellAuditFailed` | the pre-flight shell audit | `HarnessError` |
   | `SequenceTaskTimeoutInvalid` | the task whose `timeout:` is not a duration | `HarnessError` |
   | `LoopEvaluationFailed` | the `loop:` key and pass that failed | `CompositionError` |
   | `SequenceShellFailed` | the `$( … )` task list whose command approval refused | `CompositionError` (`ShellCommandDenied` or `ShellApprovalUnavailable`) |

   A retained occurrence keeps the cause's classification, original message,
   observation time, disposition, origin and immediate cause. Wrapper context
   goes in `trail` and supporting display evidence: for example, a failed
   `prep @helper.md` adds a task frame naming that call and its authored
   property. `when: "err.code == 'agent/missing'"` therefore handles a task or
   `prep` target with no model exactly as it handles direct `compose`.
   Supporting `related` locations, such as the child's `agent` setting,
   survive that enclosing placement; newly proven supporting sites append
   without duplication.
   Inspect `err.trail` for the enclosing call instead of matching wrapper
   prose in `err.message`. A held cause is not added again as `err.cause`.
   When there is no original occurrence, the wrapper projects its own typed
   failure or its retained native snapshot.

   When a retry or proxy target fails during launch preparation, its lifecycle
   handler and terminal entry read the same event. For example,
   `agent/not-installed` identifies the provider and missing executable
   and includes the provider's installation guidance.

   Terminal reporting claims delivery once across those views. A loop adds
   its known iteration and exit evidence before the first failure entry is
   delivered; forwarding the same event at the outer boundary does not print
   it twice. An unrecovered lifecycle `error()` retains its authored event
   even when it turns a completed provider pass into a failed iteration.
8. **An unsuccessful exit is the one wrapper that keeps its own identity.**
   A prompt task whose document ran and then exited unsuccessfully has no
   typed error to speak for it: the document's run ended with an exit code,
   not a propagated error. The task's verdict is therefore its own event,
   `agent/exited` (`SequenceTaskPromptFailed`, `detail.reason:
   sequence_task_prompt_failed`), with `task`, `target`, and `exit_code` in
   `detail`. When the document classified the failure that decided that exit,
   that occurrence is the verdict's `err.cause`, carried from the document's
   run as `failed_exit_cause`:

   | The task's document ended with | The container's `err` |
   |---|---|
   | a classified failure after its own recovery (a timeout, `provider_overloaded`, an authorization error) | `agent/exited`, with that failure as `err.cause`: its code, disposition, typed detail, and other event fields |
   | a non-zero exit and nothing classified, or only `agent/exited` itself | `agent/exited`, no `err.cause` |
   | success, a recovery that worked, or cancellation | no `agent/exited` |
   | a preparation or launch error, a resume refusal, or an authored `error` | that error's own code, with the task in `err.trail` (rule 7); never wrapped in `agent/exited` |

   The cause is the event that decided the final outcome, after the
   document's own `retry`, `resume`, and `proxy`: a timeout retried into an
   authorization failure gives the authorization failure as the cause. It
   holds one level and is the same occurrence the document's own handlers
   saw, so forwarding it does not print it again. Keeping typed errors out
   of the wrapper is deliberate: a handler that already matches
   `err.code == 'agent/missing'` or `'lifecycle/failed'` on a task keeps
   working. A handler for exit failures narrows on the cause:

   ```yaml
   failure:
     - when: "err.code == 'agent/exited' && err.cause && err.cause.disposition == 'transient'"
       then:
         - retry: { max_attempts: 3, delay: "2m", backoff: exponential }
   ```

   See [Sequences — Why a prompt task failed](flow-control/sequences.md#why-a-prompt-task-failed-errcause)
   for what that `retry` replays.

### Reasons a new code is (and is not) justified

`shell/not-approved/non-interactive`, `shell/not-approved/rejected` is the worked example both ways. The approval family
— a user declining, a blacklist hit, a missing handler, `--dry-run` — earns one
code because every reason resolves the same way (change the document or the
approval configuration), which keeps the disposition stable while
declared facts identify the reason. For example, a wrapper that refuses a
blacklisted command reports `err.detail.reason == 'blacklisted'`.

`CompositionError::PreFlightFailed` stays on `internal/bug`, naming its check
as `invariant: preflight_failure_untyped`,
because it is **prose** covering unrelated failures. Giving it the approval code
would mean parsing its own `Display` to discover which failure it is — the exact
defect this architecture removes. The fix for a prose error that deserves a code
is to *type it*, not to code the prose.

## Catalog additions

The editor reads the shared Darkmatter user-event catalog for code completions
and guarded detail fields. It completes codes in `when: "err.code == '…'"`,
flags unknown codes, and checks `err.detail.<field>` under a guard that proves
the code. To add a detail field:

1. Send the fact from the producer, as a typed value, never a sentence.
2. Declare it in the template's `$schema.detail`, and either read it in the
   title or body or list it under `detail-usage` with its reader
   (`lifecycle` or `report`). An unread, unlisted declaration fails the
   catalog check.
3. Add its path to the producer's entry in Darkmatter's
   `user_events::producer_contracts` and extend the test that proves the
   entry by driving the real producer.
4. For an `agent/*`, `session/*`, or `system/*` template, add the name and
   type to that template's arm of `runtime_facts.rs::admitted`.
5. Run `just user-event-catalog --write` from `darkmatter/` to regenerate
   the inventory and the gallery, then `just shipped-schemas` from the
   repository root to refresh the indexed field names in the lifecycle
   artifact (`claudine/lib/generated/globals.lifecycle.json`).

Run `just user-event-catalog --check` from
`darkmatter/` to verify declarations and examples. See
[Host Lifecycle Artifacts → Error codes in a handler](darkmatter/docs/topics/lifecycle/host-artifact.md#error-codes-in-a-handler).

`composition.cancelled` describes a running group leg stopped by a sibling's
failure. Its detail contains `group`, `leg`, and the original structured failure
under `cause`. It is unrecoverable within that run and has warning severity;
the originating failure remains the group's primary error. Ctrl-C retains
`session/interrupted`. Cancellation cleanup exposes this cause through `err`,
and cleanup failures do not replace it.

`err.detail.cause` is a complete error: an ordinary one, or another
`composition.cancelled` when groups nest. Guard on its code to read its detail:

```yaml
cancelled:
    - when: "err.code == 'composition.cancelled' && err.detail.cause.code == 'shell/failed'"
      then:
          - warn: "{{ err.detail.leg }} failed: exit {{ err.detail.cause.detail.exit_code }}"
```

Public file-reference wrappers use `detail.reference` for the authored value
and, when available, `detail.resolution.candidates` for the ordered paths and
their provenance and disposition. The native compatibility snapshots keep
their existing resolver fields:

| Field | Supplied today | Notes |
|-------|----------------|-------|
| `reference` | ✅ | the raw, unresolved reference |
| `kind` | ✅ | reference-kind slug: `not_found`, `malformed`, `found_elsewhere`, `remote_not_enabled`, `remote_denied` (a remote host the fetch policy does not allow), `remote_needs_approval` (a remote host `permissions.network: ask` would have to approve) |
| `base_dir` | ✅ | **compatibility projection** — see below |
| `suggestions` | ✅ | the same did-you-mean list the human block shows |
| `fallback_dir` | ✅ | **compatibility projection** — see below |
| `source_path` | wrapper only | the document the reference was authored in |
| `property` | wrapper only | the authored property path |
| `event` | wrapper only | the lifecycle event that was running |
| `repository_root` | probe only | the resolver's plan root, projected when a probe ran; `null` otherwise |
| `candidates` | probe only | the ordered, provenance-carrying probe record, projected when a probe ran; `null` otherwise |
| `failure` | harness path | typed failure classification — `invalid_syntax`, `missing_context`, `no_match`, `permission_io`, `unsupported_remote` |
| `effective_kind` | probe only | filesystem anchoring after interpolation; equals `kind` unless interpolation reclassifies a local reference |

**`base_dir` and `fallback_dir` are compatibility projections.** They are the two
anchors the pre-`candidates` payload exposed, retained so an existing `when:`
clause keeps matching. `candidates` supersedes them.

**Two resolver paths today.** The shared `biscuit-file`/harness resolver reaches
`parameters/malformed-path`, `parameters/missing-file`, `system/file/not-readable` through two arms.
`HarnessError::PathResolutionFailed` ran a probe and retained its plan, so
`failure`, `kind`, `effective_kind`, `repository_root`, and the ordered
`candidates` all project from the typed probe record. An I/O form of
`HarnessError::FileReferenceUnresolvable` retains and projects that same plan;
its pre-probe forms (e.g. a syntactically-invalid reference) project only
`failure`, `reference`, and `source_path`. The lower-layer path through
`FileReferenceDiagnostic` (the markdown-interpolation arm) supplies the original
five fields. When its argument came from schema-projected caller data, it also
projects the caller's `source_path`, `property`, `repository_root`, and selected
candidate; otherwise the six additions remain `null`, exactly the case the
additive catalog was designed to tolerate.

**`failure` is not `kind`.** They are different vocabularies, which is why both
are declared. The historical reason `failure` was reserved as `null` is that
Darkmatter's `FileRefFailure::classify` folds filesystem I/O, permission denial,
and missing context into `NotFound`, so mapping `NotFound → no_match` would
assert "no candidate matched" for a permission error that never probed a
candidate. The shared resolver replaces that lossy classifier with a typed
`PathResolutionFailure` on the probe arm (and a typed `FileReferenceError` →
slug mapping on the no-probe arm), so `failure` now projects from typed data —
never back-derived from `kind` or parsed out of `Display`.

## The lossy-boundary audit

The guards live in `cli/tests/l1/error_guards.rs`, backed by a `syn` reader over
`lib/src`, `cli/src`, and `contract/src`. They run under `just test` and
`just lint-transport`.

| Guard | Fails when |
|-------|-----------|
| `no_unallowlisted_typed_error_collapses` | a typed error is flattened to prose — formatted report, `to_string()` `map_err`, prose `reason`/`message` field, pre-return `format!`, log-then-return-another, or a `DiagnosticSnapshot` facet re-erased into a report/prose field |
| `registry_lists_every_diagnostic_impl` | an `impl Diagnostic` is missing from `as_diagnostic`, or vice versa |
| `no_registered_diagnostic_is_reachable_only_through_a_box` | a registered diagnostic sits behind a `Box` in a `#[source]`/`#[from]` field or a `Result<_, Box<T>>` return |
| `detail_projections_write_only_declared_keys` | a `detail` projection writes a key its codes do not declare |
| `from_code_projects_a_catalog_shaped_detail_for_every_registered_code` | a registered code projects a top-level `null` detail |
| `every_diagnostic_in_the_corpus_projects_its_catalog_key_set` | a constructed diagnostic's detail keys ≠ its catalog key set |
| `sequence_scope::every_sequence_variant_carries_its_site` | a `CompositionError` variant named `Sequence…` has neither a `site` field nor both `source_path` and `property` |
| `sequence_scope::no_message_hard_codes_a_construct_noun` | an `#[error]` text or a `render/` block spells a construct noun such as "external sequence file" instead of taking it from `ExecutableField::noun` |
| `sequence_scope::only_listed_variants_reach_the_catch_all_block` | a variant no renderer names, so it falls through to the generic "composition failed" block of `render/provider.rs` |
| `sequence_scope::every_routed_sequence_variant_has_its_own_arm` | a variant the renderer routes to `render/sequence.rs` has no arm of its own there, or an arm names a variant that no longer exists |

Three more guards live beside the tests of what they guard:

| Guard | Where | Fails when |
|-------|-------|-----------|
| boundary mapping | `cli/tests/l1/sequence_preflight_baselines.rs` (`boundaries::*`) | a preflight boundary (sequence resolution, prompt load, transclusion, graph, provider, inputs) loses the typed cause, its `err.*` facets, or its `finalize` routing once the report wraps it; each boundary is one explicit case, and a guard keeps the list of boundaries complete |
| catalog snapshots | `cli/tests/l1/dry_run_check.rs` (`codes::*`) | a code the registry marks `dry_run_report: true` (`lib/src/diagnostics/registry.rs`) has no fixture, no control, or no plain and JSON report snapshot, or a fixture or code snapshot names no such code |
| wrapper identity | `lib/src/composition/error/tests.rs` (`check_failed::*`) | a `CheckFailed` differs from its cause in any `err.*` field or snapshot |

### Why a scan and not a grep

The predecessor was a grep keyed on `map_err(|e| …)`. It could not tell an error
binding from an identifier, so it had to choose between missing real defects and
drowning in false ones — 13 of its inventory hits were not lossy at all. The scan
knows two things a grep cannot:

- **Provenance** — a binding is inspected only when the syntax tree proves it is
  an error (a `map_err`/`or_else`/`unwrap_or_else` closure parameter, or an
  `Err(e)` pattern).
- **Retention** — `Foo { message: e.to_string(), source: e }` stringifies `e`
  *and* keeps it. The chain is intact, so it is not a defect. A grep sees only
  the `to_string()`.

### Adding an exception

The sequence scope guards read `error_guards/sequence-scope-allow.toml`: one
entry per variant and guard, tagged `outside-scope`. Only variants outside the
sequence error standard may be listed (today, other variants that still reach
the generic block); an entry naming a `Sequence…` variant or a `render/` file
is refused, because every sequence error has its site and its own block. An
unlisted variant and an entry matching no variant both fail.

The refusals a launch makes before it spawns the provider
(`InlineInteractiveUnsupported`, `InteractiveTimeoutConflict`,
`ProviderTailMismatch`, `ModelRequired`) are not listed either: each renders
through `render/launch.rs` with a heading of its own, a row naming who
supplied the setting (`SettingOrigin`: the document key at its line and
column, or the caller), and `CompositionError::launch_remedy` as its hint.
A new refusal on that path joins the launch renderer. The two examples below
show this native library renderer's output. CLI entries and dry-run rows use
the prepared classification, such as `agent/unsupported` for the Claude
argument and `agent/missing` for the OpenCode model; its template words the
same remedy from the refusal's typed facts.

```text
⤫ CompositionError: provider argument does not fit Claude
┃
┃ provider argument `-c` takes no further value for Claude (…)
┃
┃ argument: `-c x=y` supplied by the command line, before `--`
┃
┃ pass the provider arguments after `--` to forward them as written
```

A sequence task (or a root step composing the document's body) that meets
one of these refusals keeps its step-failure line, and the same block
follows it, with two more rows: the task and its place under the root, and
the prompt document whose keys the origin rows locate
(`CompositionError::launch_block_in_task`). In this native renderer:

```text
⤫ step 1/1 failed: task `child.md` could not run prompt `/w/child.md`: No model specified! …
⤫ CompositionError: OpenCode needs a model
┃ …
┃ provider: from `agent` at /w/child.md:2:1
┃
┃ in: task child (sequence[0])
┃ prompt: /w/child.md
┃
┃ pass `-m <model>`, set `OPENCODE_MODEL`, or add `model:` to the prompt's
┃ frontmatter
```

Both D8 allowlists (`error_guards/transport-allow.toml`,
`error_guards/boxed-diagnostic-allow.toml`) key an entry to an **enclosing
symbol** — not a source line, which would match by text across files — and
require a `tag` and a written `reason`. `tag = "retained"` is permanent (no typed
source exists, or the boundary is downstream of the final render); any other tag
is a burn-down bucket a follow-up spec closes. A stale entry fails its own guard,
so the lists cannot rot.

An unregistered `Diagnostic` is deliberately **not** allowlistable. It is never
an acceptable exception — it is the motivating incident.

### What the guards cannot see

Worth knowing before trusting them. D-13's live defect passed *every* static
guard: the registry did list the type, no typed value was collapsed, and the
headless suite exercised a different route. The error entered a `Report` as a
`Box`, and only a real terminal driving the second proxy route end-to-end found
it. That is the argument for the L2 render captures
(`cli/tests/level2/level2_typed_error_render_capture.rs`) existing at all.


## Custom lifecycle delivery

Library hosts can override `LifecycleEmitter::emit_user_event` to deliver a
captured occurrence through their own output route. The default writes a timed
`LogEntry` to stderr. An actual terminal emitter claims delivery on the shared
occurrence, so a failure propagated after early reporting does not print twice.
Passive formatting, JSON serialization, and editor rendering do not claim it.
Authored lifecycle errors retain their selected occurrence through the command's
return boundary, including initialize and finalize failures.

Provider-owned stderr remains on its existing stream through the plain-output
and redaction rules. Claudine does not rewrite a provider API-error line into a
second error block before reporting the captured classified occurrence.
