# What an event carries

Every event has a classification (`agent/plan-capped/weekly`) and context:
who must act, where it happened, how the run got there, and the facts
particular to it. This page shows what that context is **today**, written down
as a schema for the first time, and proposes one shape for it.

## Today: three records, none with a schema

The same failure is described by three different records, depending on who
reads it.

| Field | Darkmatter `Diagnostic` (what `md --output json` prints) | `DiagnosticSnapshot` (what `err.*` is built from) | `err.*` (what a handler reads) |
|---|---|---|---|
| code | `code` | `code` | `code`, and again as `variant` |
| severity | `severity` | `severity` | `severity` |
| message | `message` | `message` | `msg` |
| category | — | `category` | `category`, and again as `kind` |
| disposition | — | `disposition` | `disposition`, plus `is_transient`, `is_throttled`, `is_correctable` |
| origin | — | `origin` | `origin` |
| facts particular to the error | `expected_type`, `actual_type`, `reference_details`, `data_location`, `grants_needed`, `schema_default` | `detail`: untyped JSON | `detail`, with `reset_at` and `retry_after_ms` copied out of it |
| where | `source`: file, line, column, section | — | — |
| how the run got there | `trail`: included files, iterations, tasks | — | — |
| other places | `related` | — | — |
| advice | `hint`, `notes` | — | — |
| the error that caused it | — | `cause`, one level | `cause` |
| when | — | — | — |

Sources: `darkmatter/lib/src/markdown/compose/expression/diagnostics.rs`,
`darkmatter/lib/src/lifecycle/envelope.rs`,
`darkmatter/lib/src/lifecycle/context.rs` (`LifecycleErrorInfo::to_value`).

What the table shows:

- **A handler cannot tell where an error happened.** `err.*` has no file, no
  line, and no trail, so `when:` cannot distinguish a failure in step `build`
  from one in step `plan`, or a missing file in `intro.md` from one in
  `outro.md`. The information exists in the `Diagnostic`; it is dropped on
  the way to `err.*`.
- **`md` output has no disposition or origin**, so a script reading
  `md --output json` cannot tell "fix your document" from "try again later".
- **`detail` is untyped.** Claudine's catalog lists detail *names* per code,
  enough for DMLS to flag a misspelled name such as `err.detail.pathh`, but no
  types, so nothing knows whether a field is a path, a number, or a list. And
  the names drift: a file is `source_path` (15 codes), `path` (6), `doc` (3),
  `source` (2), or `target` (2).
- **Everything is said twice.** `variant` and `code`, `kind` and `category`,
  the three `is_*` booleans and `disposition`, `reset_at` inside and outside
  `detail`. The duplicates are compatibility aliases; there are no outside
  users to keep them for.
- **Nothing says when.** The log entry design shows a timestamp on every
  entry.

## Proposal: one shape, three readers

One record per event. The **same shape** is what a handler reads as `err.*`,
what a template is composed with, and what JSON output prints, so the three can
no longer disagree. Its property names are snake_case, because `err` is a
namespace like `ctx`.

The schema is [`./user-event.yaml`](./user-event.yaml), type `user_event`. Its `code` is typed by the
generated classification list, [`./classification.yaml`](./classification.yaml)
(the stand-in for `Classification::as_schema()`), so a code that is not in the
tree is rejected by name. `md schema validate` accepts a sample
`agent/plan-capped/weekly` event and a bare `agent/plan-capped`, and rejects
`agent/plan-capped/daily`, `severity: fatal`, and a trail frame of `step`.

### Each property, and why

| Property | Replaces | Why it is in the envelope |
|---|---|---|
| `code`, `type`, `subtype`, `kind` | `code`, `variant`, `category`, `kind` | the classification; handlers match any level. `kind` is freed by dropping today's alias |
| `severity` | `severity` | `error`, `warn`, `info` or `debug`. The log entry's color comes from it; a handler's response is a separate `Handler` entry, not a severity |
| `title`, `message` | `msg`, `hint`, `notes` | both come from the template; the advice that `hint` and `notes` carry today is part of the message |
| `origin` | `origin` | who must act, unchanged: author, caller, provider, environment, internal |
| `disposition` | `disposition`, `is_*` | unchanged values; the booleans are `disposition == '…'` |
| `retry_at` | `reset_at`, `retry_after_ms` | the one timing fact a generic handler needs (a `wait` action), so it is not buried in `detail` |
| `at` | — | the entry's timestamp |
| `location` | `Diagnostic.source`, `span` | where; absent when there is no file, as for an agent's plan cap. The byte span stays internal, for the excerpt |
| `trail` | `Diagnostic.trail` | how the run got there: which file included which, which iteration, which sequence task. Lets `when: "err.trail[0].label == 'build'"` work |
| `related` | `Diagnostic.related` | "first declared here", "the other definition" |
| `cause` | `cause` | the event that led to this one, as an event of the same shape |
| `detail` | `detail`, `expected_type`, `actual_type`, `reference_details`, `data_location`, `grants_needed`, `schema_default` | everything particular to one classification, typed by its template |

### `detail` is typed by the template

Each template's `$schema` declares its `detail`. A template for
`parameters/invalid-type`:

```yaml
detail:
    name: string(required) -> the property as the author wrote it
    expected_type: string(required)
    actual_type: string(required)
    via: enum(frontmatter, with, setter, parent; required) -> how the value arrived
```

The template's body reads the event in the same shape a handler does
(`detail.name`, `location.file`), so a handler author and a template author
learn one structure.

**Detail names need the same closed vocabulary as subtypes.** A file is always
`file`, a property name always `name`, the agent always `agent`, an expected
type always `expected_type`. Otherwise `source_path`, `path`, `doc`, `source`,
and `target` come back.

## What this does not settle

- **Whether `trail` frames need more kinds** than included file, iteration,
  and sequence task: for example, a lifecycle handler that was running when the
  error happened.
- **Handler-only context** (the `with:` metadata in the event-handling draft)
  belongs to the handler entry, not to the error it handles.
