---
kind: feature
created: 2026-11-30
status: human-in-the-loop
area: darkmatter
needs-rulings: true
required-rulings:
    - When to switch lifecycle handlers and machine reports to the new event record
reviewed: true
reviewed-by: codex/gpt-6.2-sol
reviewed-on: 2026-11-30
review-iterations: 0
related:
    - 2026-11-30-one-error-renderer
    - 2026-11-22-better-errors-and-dry-run
    - 2026-07-10-logging-refactor
    - 2026-12-01-event-handling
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
    reviewed-by: string -> the agent and model used in the spec review
    reviewed-on: date -> the date the spec was reviewed
    review-iterations: number -> the number of implementation reviews have taken place in the review/fix cycle
    clarified: boolean -> indicates whether the specification was built -- _in part_ -- with the 'clarify.md' prompt
    implemented: boolean -> indicates whether this spec's plan has been implemented
    implemented-by: string -> the agent who implemented the plan
---

# Log entries: how Darkmatter and Claudine talk to an author

The feature gives Darkmatter and Claudine one classification and one message
for each user event. It follows the dry-run and error-reporting work in
`2026-11-22-better-errors-and-dry-run` and lands in small, independently
reviewable [slices](#slices).

## Why

- **Codes are hard to connect to the document.** An author who writes
  `Hello {{ nmae }}` sees `dm.expression.undeclared_property`. The new code,
  `interpolate/undefined-untyped`, names the operation and the problem the
  author can fix.
- **Visible labels are hard to use in conditions.** Claudine can print
  `warning: [interpolation] line 5: …`. The display label `interpolation`
  has no matching value an author can use in `when:`.
- **Messages and display styles are maintained in several places.** Claudine
  assembles its messages in Rust and separately rewrites some for a dry run.
  A message may need several paragraphs, a list of likely causes, or a code
  block to show a fix.
- **Every kind of output looks different.** The twelve example mistakes in
  `2026-11-30-one-error-renderer` show how wording and layout vary by command.
- **Error details depend on where the message is read.** A machine report
  may give a failure's file and line while the lifecycle's `err` value for
  the same failure lacks both. See [`./event-context.md`](./event-context.md).

## Terms

Three different things are called "event" in this repository. This spec is
about the third:

| Term | What it is | Where it lives |
|---|---|---|
| **lifecycle event** | a point in a run where an author's actions fire, such as `initialize`, `failed` in Darkmatter, or `failure` in Claudine | `darkmatter/lib/src/lifecycle/` |
| **agent hook event** | an event an agent CLI fires through its hooks | `claudine/lib/src/events/` |
| **user event** | a classified error, warning, informational event, or debug event that Darkmatter or Claudine reports to the author | this spec and templates in `darkmatter/user-events/` |

A **log entry** is one item in the output an author reads. A user event is
shown as one log entry; so are the agent's tool calls, thinking, and the
entry a handler writes when it responds to a user event. A user event can have
an informational level, such as a classified deprecation notice. Routine
command results, lifecycle action output, and internal state records keep the
contracts of the commands that emit them.

## The picture

![reference](./reference.png)

Every log entry has the same anatomy:

| Part | What it holds | Example |
|---|---|---|
| Marker | a colored rectangle, with a bar of the same color running down the body; the color comes from the entry's log level | orange for a warning |
| Title | a short name for what happened | **Undefined Variable** |
| Classification | a user event's classification, in parentheses | `(interpolate/undefined-untyped)` |
| Timestamp | when it happened, right-aligned (see [Timestamps](#timestamps)) | `9:34am` |
| Body | Markdown: paragraphs, lists, links, code blocks | "While interpolating variables into…" |

Who owns which part:

![event sections](./event-sections.png)

The code draws the marker, the title line (title, classification, and
timestamp), and the bar beside the body. A user event's template supplies the
**title** text and the **message**, which the code places in the body.

(Both images predate the classification tree in this spec, so they show the
earlier names `interpolate/undefined-value` and `provider/plan-cap`.)

**No icons.** The marker is a colored rectangle, never an icon or emoji:

1. icons look cheap, and they render differently on every terminal and font;
2. an icon is rarely centered in its cell, so the bar running down the body
   does not line up with it and the entry stops reading as one block. A
   rectangle lines up across terminal fonts.

The log entry component builds on biscuit-terminal's
[`StatusBlock`](biscuit-terminal/lib/src/components/status_block.rs), which
supplies the shared framed layout and already renders Claudine's system
prompt.

### Log levels

Every log entry has a log level, which sets its color and label. The working
name for the enum is `LogLevel`:

| Log level | Comes from |
|---|---|
| `Error`, `Warn`, `Info`, `Debug` | a user event, by its `severity` |
| `Handler` | the entry a handler writes when it responds to a user event; it shows the classification of the event it handled |
| `HumanInTheLoop` | a question to the author, possibly while handling a user event (later) |
| `ToolCall`, `McpCall`, `Thinking`, `HookEvent`, `FinalOutput` | the agent's session stream |

This spec builds the user-event levels and the entry component they share.
The agent-stream levels and `HumanInTheLoop` are listed so the component is
designed for them; they are built by later specs. The final name of
`LogLevel`, and how it relates to biscuit-terminal's `StatusState` (the enum
`StatusBlock` uses today: `Error`, `Warning`, `Info`, `Success`, `Active`,
`NotStarted`, `ToolUse`, `Subagent`), is settled by the slice that builds the
component.

## Design

### 1. Classification

Every user event has a classification written in the author's vocabulary,
`type/subtype[/kind]`:

- **type** names what the author was doing or what was involved: supplying
  values (`parameters`), transcluding a file (`transclude`), the agent
  (`agent`).
- **subtype** names either the problem (`agent/plan-capped`) or a part of
  the construct (`shell/allowlist`).
- **kind**, when present, narrows a problem (`agent/plan-capped/weekly`) or
  names what went wrong with that part (`shell/allowlist/malformed`). In both
  forms the record carries the literal second and third segments.

Darkmatter and Claudine share one registry of unique classifications without
package prefixes.

The [proposed tree](./mappings/alt-mapping.yaml) contains 29 types and 161
leaves. Its header lists the classification vocabulary.

1. A path has at most three segments, in kebab-case. The first segment is a
   registered type. The remaining segments use the tree's closed vocabularies.
2. Every leaf can be raised. A problem subtype can also be raised if the
   registry explicitly allows the less specific report. A provider that omits
   the cap window can raise `agent/plan-capped`. Types and grouping subtypes
   such as `shell/allowlist` are matchable prefixes and cannot be raised.
3. Where something happened, such as the specific directive or the way a
   value was supplied, belongs in event detail. Who must act can inform the
   classification when the author needs a different remedy.
4. After the type, the path uses a mistake word, a mistake word followed by
   a narrower case, or a grouping word followed by a mistake word. Adding a
   word requires an update to its vocabulary.
5. A segment never repeats its parent, or a thing that belongs in detail.
6. The same code covers an established problem and one a passive check can
   only predict. Use `detail.certain: false` for the prediction and declare
   that field in its schema. Record an observed recovery such as
   `detail.consequence: dropped` on the occurrence.

**Handlers match whole path segments at any level.** A handler registered for
`agent/plan-capped` can match the event with an unspecified window and both
named windows. The weekly handler matches only `agent/plan-capped/weekly`.
The `handle:` registry accepts all registered prefixes. The `err.code` field
always carries a raisable code and normal string equality stays exact. For
example, use `err.type == 'agent' && err.subtype == 'plan-capped'` in a
`when:` expression that should include all windows. Handler selection order
belongs to `2026-12-01-event-handling`. Template selection uses the deepest
registered segment match.

The drafting inventory covered 221 existing codes across both packages. It
mapped 207 to user events and identified 14 routine notices, command results,
or internal states that keep their current contracts. The supporting material
covers the [inventory](./classification.md), the
[classification alternatives](./mappings/comparison.md), and the
[code-by-code mapping and catch-all codes to split](./mappings/d-author-tree.md).
The mapping used draft 2 names. The proposed tree records the draft 3 renames.

**The list is a Rust enum, and the schema is generated from it.** The first
slice turns the tree into a nested enum:

```rust
pub enum Classification {
    Interpolate(Interpolate),
    Agent(Agent),
    // …
}
pub enum Agent { PlanCapped(Option<PlanWindow>), RateLimited /* … */ }
pub enum PlanWindow { FiveHour, Weekly }
```

Darkmatter's proposed `Classification::as_schema()` writes a SimplifiedSchema
type library. The committed artifact gives `md` and the Darkmatter Markdown
language server (DMLS) the same lists for raised `code` values, `type` values,
and matchable prefixes. A check fails when the committed file differs from
the generated output. The editor and commands offer codes that are available
on their current public surface. The drafting stand-in
[`./classification.yaml`](./classification.yaml), generated from the
proposed tree, has the three lists: 169 raisable codes in `code`, 29 types in
`type`, and 206 matchable nodes in `prefix`. Grouping nodes such as
`shell/allowlist` appear only in `prefix`.

### 2. The user-event record

A lifecycle handler reads the finished event as `err.*`, and a machine
report serializes that same record. The message template receives the facts
from the record and produces `title` and `message`. It cannot read either of
its own outputs. The drafting schema [`./user-event.yaml`](./user-event.yaml)
and field inventory [`./event-context.md`](./event-context.md) describe the
starting shape. The first slice aligns the schema with the field rules below.

| Property | What it holds |
|---|---|
| `code` | the classification, typed by the generated `code` enum |
| `type`, `subtype`, `kind` | derived from `code`, with `kind` absent for a two-segment code |
| `severity` | `error`, `warn`, `info`, or `debug` |
| `title`, `message` | composed from the template |
| `origin` | who can address the problem (`author`, `caller`, `provider`, `environment`, `internal`) |
| `disposition` | how the problem can resolve (`transient`, `throttled`, `correctable`, `needs_input`, `unrecoverable`) |
| `retry_at` | when the producer advises trying again, if it has a usable time |
| `at` | when the occurrence was first reported, as a UTC timestamp |
| `location` | proven file and optional one-based line, column, and section |
| `trail` | how the run reached the event, outermost first, including inclusions, iterations, and tasks |
| `related` | other places that matter, each with a note |
| `cause` | one immediate underlying classified event, when available |
| `detail` | the facts particular to this classification, typed by its template |

An author can check whether an outer sequence task named `build` failed with
`when: "err.trail[0].frame == 'task' && err.trail[0].label == 'build'"`.
`trail` and `related` are always lists, including when empty. Unavailable
optional fields are omitted in data output. A cause has the event's fields
and omits its own `cause`, preserving the existing one-level lifecycle view.
Use the cause's own classification to check or complete `err.cause.detail`.
Reuse the timestamp if the same occurrence reaches several readers. For a
retry delay supplied as a duration, compute a timestamp at observation time.
When a provider supplies both a valid absolute reset and a delay, honor
the later bound. Leave `retry_at` absent when neither is usable. The retry
action retains responsibility for its wait policy and safety margin.

Field names in `err` are snake_case, as in `ctx`. Use a shared vocabulary for
detail fields, such as `name` for a property. When a problem involves two
distinct files, name their roles in `detail` or `related`. Preserve who
supplied a value. For a caller-supplied value, report the supplier without
pointing at displaced text in the document. Keep the source evidence needed
for excerpts, editor ranges, references, and approvals. Each migration names
where readers can find previously published evidence. Classified problems
retain origin and disposition. Informational and debug events that call for
no action can omit both.

**Severity and whether the run stops are independent.** A template supplies
the default severity. A producer can supply a different severity when the
existing rules assign one to that occurrence. For example, `--deny all` can
make `interpolate/undefined-untyped` stop composition with exit status 1 while
the event severity stays `warn`. The warning text must work on both paths.
A handler's response uses the `Handler` log level.

Changing public codes and field names is intentional. Migrate the repository's
documents, scripts, and tools before removing the old spellings. The timing
of the public switch is the author decision in [Open Questions](#open-questions).

```mermaid
flowchart LR
    A[Typed problem] --> B[Classify and capture facts]
    B --> C[Prepare title and message]
    C --> D[Finished user event]
    D --> E[Lifecycle handler]
    D --> F[Machine report]
    D --> G[Log entry]
```

### 3. Every user event's text is a Markdown template

Templates live in `darkmatter/user-events/`, one folder per segment of the
classification, each holding `event.md`.

```text
darkmatter/user-events/
  interpolate/
    undefined-untyped/
      event.md
  agent/
    plan-capped/
      event.md          ← default for all windows
      weekly/
        event.md        ← weekly wording
```

Darkmatter embeds and exposes the shared catalog, including Claudine's
templates. Claudine supplies typed facts from its own errors through the
library. Each producing package checks its own facts against the catalog.

**Resolution by the longest matching prefix.** An event raised as
`agent/plan-capped/weekly` uses the weekly template when one exists and the
parent template otherwise. A template can live at a grouping prefix. Its
detail schema applies to every event that selects it. A child with its own
template may add facts and must preserve the types and presence guarantees of
inherited fields. A handler registered at a prefix can safely access fields
common to all matching codes. The editor offers child-specific fields once
the author's condition proves the exact code.

```markdown
---
title: "Undefined Variable: {{ detail.name }}"
severity: warn
$schema:
    detail:
        $constraints: { closed: true }
        name: string(required) -> the variable as the author wrote it
        suggestion: string -> a declared name close to this one
example:
    code: interpolate/undefined-untyped
    origin: author
    disposition: correctable
    at: "2026-11-30T09:34:00Z"
    location:
        file: doc.md
        line: 5
    detail:
        name: nmae
        suggestion: name
---

While substituting values into the document, Darkmatter found a variable
with no value at run time and no type in the document's `$schema`.

- Check the spelling{{ detail.suggestion ? " or try " + detail.suggestion : "" }}.
- If the variable is optional, declare it in the document's `$schema` so
  Darkmatter knows an empty value is allowed.
```

- **`title`** is required, with nonempty text after interpolation. The entry
  displays it on one line.
- **`severity`** supplies the default for events that select this template.
- **`$schema`** declares a closed `detail` object. Project that declaration onto
  the shared event-facts schema, whose other fields stay fixed. Use that schema
  for producer validation, template expressions, and `err.detail` validation
  and completion. The producer supplies `origin` and `disposition` when
  applicable, since those can vary between occurrences that share a template.
- **`example`** supplies input facts, including a raisable code that selects
  this template. The verifier fills the derived fields, default severity, and
  empty lists as the producer would. The gallery uses those examples and
  shows at least one child event using its parent's template.
- **The body** is Markdown made from those facts. Reject unknown fields and
  handle optional facts being absent. The example keeps the location in the
  record so the common renderer can build the link for each target.

**Template evaluation.** Use Darkmatter's expression parser and interpolator
in a restricted mode with the event facts and pure, deterministic operations.
Reject directives, state mutation, host functions, and operations that read
files, environment, time, or the network, including in unchosen branches.
Interpolate strings as literal text, so a name containing Markdown,
expression syntax, or terminal control characters can be displayed safely.
The renderer creates source links from structured location evidence. Message
preparation leaves the command's read set and document execution alone.

**Authoring support.** Apply the template frontmatter contract with a
`kind: schema-trigger` whose `$path` matches `darkmatter/user-events/**/event.md`.
Validate the shape of the template's `$schema` on the Markdown file. Apply its
`detail` rules to event facts, including `example.detail`. DMLS checks
expressions against the same facts it completes. Editor and ordinary schema
validation parse and check without evaluating templates. The explicit
catalog verifier runs the examples in the restricted mode.

**Compiled in.** Embed the template inventory and reject invalid inventory
paths during compilation. Rebuild after edits to the inventory or its files.
Run semantic checks in the packages' existing required validation after
Darkmatter compiles. This lets the verifier use the production parser and
evaluator without making Darkmatter's build depend on itself.

> **Reader's note.** The draft called for evaluating every example while
> compiling Darkmatter. Moving that step to required validation avoids a
> second implementation of template evaluation. Published binaries still
> embed the same templates that validation checked.

- Every declaration and example passes the applicable schema.
- Every active classification resolves to a template. Every template path names
  a registered node. The draft inventory may document planned classifications.
- Every example renders, including its title. Check a representative missing
  optional field as well as the populated case.
- Every migrated producer supplies the required facts and preserves the
  existing occurrence identity, location, and cause selection.
- The committed classification schema matches the generated schema.

Prepare the embedded catalog once and evaluate only for occurrences a reader
needs. Reuse the finished message across readers of that occurrence. When
composition fails, use the classification as the title and a short literal
fallback message. Preserve the original facts, severity, and run outcome.
Render any structured detail through the normal escaping and disclosure rules.
The fallback must work independently of template evaluation and must never
dispatch another lifecycle failure.

### 4. One log entry component

Darkmatter and Claudine use the same renderer for each classified event.

- **Terminal.** Use `StatusBlock` for the frame and pass Darkmatter's parsed
  Markdown body through the shared render tree. Extend the component with
  structured body content if needed so lists, links, code blocks, and source
  excerpts keep their layout. Use the destination stream's terminal profile
  for width, color, and link support. A plain entry shows the severity as
  text and the location as `file:line:column` when those parts are known.
- **Machine reports.** Keep one value on stdout and the command's documented
  envelope for JSON, JSON5, YAML, and TOML. At the public switch, the event
  record occupies the diagnostic's slot inside that envelope. Routine notices
  that were already in the envelope keep their documented shape. The new
  event severity spells `warning` as `warn`. Data output stays free of
  terminal formatting and `md` writes nothing to stderr after a parsed
  invocation. See the [Darkmatter data contracts](darkmatter/docs/cli/data-contracts.md).
- **Browser and editor.** The browser lowers the same body to HTML. DMLS
  sends Markdown or plain text according to the editor's hover capabilities.
  Preserve diagnostic ranges, related positions, and protocol severity. A
  passive editor diagnostic may present an uncertain finding based on what
  it knows about the document, with no evaluation of the document's code.

`md compose` prints two entries for two reported problems, in the report's
existing order. In Markdown output, both entries go to stderr so stdout holds
the composed document. Claudine's interactive terminal interleaves entries
with agent activity. Its dry run uses the same classification and message for
a problem with the same facts, while continuing to distinguish a possible
problem from a proven one. Keep existing run outcomes, exit statuses,
failure selection, and failure and cleanup order when a producer migrates.

Each migration accounts for diagnostic codes used by `--allow`, `--deny`,
help text, DMLS filters, scripts, fixtures, and registered host metadata.
Replace code selectors on the chosen public switch schedule, preserving how
they allow, deny, or block a check. Keep the documented recovery identifiers
such as `missing-hyperlinks`. When an old code splits, map its consumers to
the replacement codes that cover the original condition. Document how to
migrate reports and expressions, with a handling example for each affected
lifecycle. This Darkmatter example handles an undefined variable when the
run's policy has made it a failure.

```yaml
failed:
    - when: "err.code == 'interpolate/undefined-untyped'"
      then:
          - info: "Check the spelling of {{ err.detail.name }}."
```

The editor completes and checks active code selectors and the detail fields
they establish, such as `name` in this example.

#### Timestamps

Machine reports and handlers always have the UTC occurrence time in `at`.
Claudine shows local time in the header for long-running sessions. In `md`,
`--timestamps` asks for the same header time on human-readable log output.
The timestamp can wrap onto its own line on a narrow terminal so a long
title or code stays readable. The gallery uses the example's fixed time.

### 5. What a message says

A log entry gives the author the following information in order.

1. **What happened**, in terms of what the author was doing ("while
   interpolating variables into…").
2. **Where**, using the file and line when established. The component links
   the location when supported and includes an excerpt when it has proven
   authored text. For a provider cap, the entry can go straight to the cause.
3. **Why it might have happened.** Causes that are established are stated;
   causes that are only possible are offered as possibilities, never as fact.
4. **How to fix it**, or how to make the entry go away when the behavior was
   intended.

Several paragraphs are allowed, and expected for anything an author is likely
to meet for the first time.

## Decisions

Recorded while this spec was drafted, so a reviewer can see what was chosen
over what:

| Question | Decision | Rejected |
|---|---|---|
| Classification shape | the author's tree, draft 3: by construct, with a closed vocabulary of mistakes | problem-first and stage-first mappings (`./mappings/comparison.md`) |
| A problem subtype whose kind is unknown | raise the subtype itself when registered for that case | an `other` kind under every subtype |
| `map` and `filter` | merged into `collection`, the directive is detail | two types with identical leaves |
| A name with no value | `undefined-untyped` requires both no value and no declared type | `undefined-value` |
| `internal/bug` | `bug` is a mistake word, so the naming rule has no exceptions | exempting the `internal` type |
| Severity in the template path or in the template | in the template; folders follow the classification | `events/warn/…` and `events/error/…`, which need two copies of one message |
| What a user event carries | `severity`: error, warn, info, debug | a `handler` severity, or the log level itself on the event |
| Title | reserved `title` in each template | title-casing the last classification segment |
| Icons | none; a colored rectangle | an icon per level |
| Templates compiled in or read at run time | compiled in | shipped beside the binary |
| Timestamps | Claudine always; `md` when asked | always |
| Folder name | `darkmatter/user-events/` | `events/`, which would be a third meaning of "event" |
| The draft event schema (`event.md`) | replaced by `./user-event.yaml` | |

## Relationship to other specs

- **`2026-11-30-one-error-renderer`** is slice 0, implemented before slice 1.
  It gives document problems one projection and one renderer that draws each
  as a log entry in this spec's frame (rectangle marker, title line, body),
  with today's codes and words. The later slices change what an entry says
  behind that renderer, so each snapshot changes frame once. Its twelve
  example mistakes are the comparison set for the message and rendering
  slices.
- **`2026-12-01-event-handling`** designs the handlers that respond to user
  events. It depends on this spec's classification (handlers match at any
  level) and record (`err.*`), and its examples should use this tree's names.
- **`2026-07-10-logging-refactor`** owns the Rendezvous envelope, wire format,
  and replicated storage. A later storage change can carry a user event as a
  payload in that envelope and specify versioning and existing record reads.
  This feature supplies the user-event shape that the storage change can use.
- **`2026-11-22-better-errors-and-dry-run`** built the dry run and the shared
  finding record that the projection uses.

## Slices

Each slice is its own spec, created when the previous one closes. Each one
shows its effect in the gallery. The public switch follows the ruling below.

0. **One renderer** (`2026-11-30-one-error-renderer`). Every document problem
   in `md` and Claudine is drawn as a log entry, from one projection, with
   today's codes and words.

1. **Classification, record, and templates, proved on one type.** The
   `Classification` enum and `as_schema()`, the `user_event` schema, the
   template schema and trigger, embedded catalog, and semantic checks.
   Prove `interpolate` with both packages' producers and exercise the same
   finished warning in the report and lifecycle projections.
2. **The log entry component.** Marker, title line, classification, and
   timestamp, in terminal, JSON, and HTML; `md` and Claudine user events use
   it. Settles the `LogLevel` name and its relationship to `StatusState`.
3. **Migrate the remaining types**, a type or a small group per spec. Each
   splits the catch-all codes that reach its types, using
   [`./mappings/d-author-tree.md`](./mappings/d-author-tree.md) as the starting
   inventory. Retire old codes and migrate their callers on the public
   switch schedule.
4. **Handler and agent-stream entries** in Claudine's run output.

The first two slices verify a successful run that warns, the same warning
made blocking by `--deny all`, and a message-template failure that preserves
the underlying result. Compare terminal output without color, browser output,
machine output, and what the lifecycle can read. Include a supplied value
without an authored line and a case with an authored excerpt. Each migration
then verifies the relevant code selection, detail fields, output schema, and
editor behavior for the codes it touches.

## Open Questions

### When should lifecycle handlers and machine reports switch to the new record?

The migration spans multiple slices. Today a handler can read `err.msg`
for any failure, and a script can read `diagnostics[].source` when a diagnostic
has a location. The new fields are `err.message` and `diagnostics[].location`.
The cutover determines which fields a reader can rely on while only some
classifications have moved.

1. **Switch the public contract together after the internal migration
   (recommended).** During migration, prove the new records in the gallery
   and tests. Keep the current public fields and selectors on the existing
   contract until the new records are ready. Update the affected commands,
   lifecycle expressions, output schemas, and editor support together.
   - **Pros.** A generic lifecycle action or script can move to the new field
     names once. Each command uses one shape for classified events at a time.
   - **Cons.** The first migrated codes reach public handlers and report
     readers later. The old projections remain in use until the switch.
2. **Switch a classification when its migration lands.** After the first
   migration, a report can contain `interpolate/undefined-untyped` with
   `location` alongside `dm.reference.failure` with `source`. During the
   transition a generic handler reads `err.message ? err.message : err.msg`.
   Document both shapes in machine schemas and carry the corresponding
   completion, validation, and selector rules until the last migration.
   - **Pros.** The first classifications reach handlers and report readers
     early, and each slice retires its affected old codes.
   - **Cons.** Generic handlers and report readers have to understand both
     shapes, even within one run. Shared field readers change during the
     transition and again after it ends.

The coordinated switch is recommended because generic handlers and report
readers often process failures spanning several classifications. It still
lets each slice prove its new behavior independently.

## Non-goals

- Templates that users override or add at run time.
- Translation into other languages.
- Changing which problems are detected, or their usual severity, except where
  a migration slice records the change explicitly.
- How entries are stored or replicated (`2026-07-10-logging-refactor`).
- How handlers are declared and run (`2026-12-01-event-handling`).

## Scope boundary for review

A review of this spec judges the design: the classification rules, the record,
the template contract, and the rendering. The exact leaves of the tree are
expected to move during migration slices; a missing or misnamed leaf is a
finding only when the rules cannot place a known code. A review of any slice
reports defects in that slice's stated scope; wording of templates not
migrated by the slice, types belonging to later slices, and new checks are not
findings.
