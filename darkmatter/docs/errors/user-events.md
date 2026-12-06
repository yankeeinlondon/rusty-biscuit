# Classified user-event records

Library consumers can use `darkmatter::user_events` to describe a problem
with a typed classification and serialize its facts independently of its
presentation. The CLI, lifecycle `err` values, and DMLS expose this classified record.
Routine notices keep their existing command-specific shape.

## Select a classification

A classification names the construct and problem, with an optional narrower
kind. Exact parsing accepts only raisable codes. For example,
`agent/plan-capped` is raisable without a known window, while
`agent/plan-capped/weekly` identifies the window. A grouping node such as
`expression/arguments` can match descendants but cannot be raised itself.

```rust
use darkmatter::user_events::{Classification, ClassificationPrefix};

let code: Classification = "agent/plan-capped/weekly".parse()?;
let prefix: ClassificationPrefix = "agent/plan-capped".parse()?;
assert!(prefix.matches(code));
assert_eq!(code.type_segment(), "agent");
assert_eq!(code.subtype(), "plan-capped");
assert_eq!(code.kind(), Some("weekly"));
```

Prefix matching compares complete slash-separated segments. Parsing is exact:
leading or trailing slashes, different case, whitespace, and unknown nodes
are errors. `Classification::all()`, `Classification::types()`, and
`ClassificationPrefix::all()` return bytewise sorted inventories. Registration
does not imply that a command already produces the code.

`Classification::as_schema()` generates the committed classification partial
used by the shipped schema resolver. Its three named types, `code`, `type`,
and `prefix`, describe raisable codes, first segments, and matchable nodes.

## Capture and finish a record

Capture an observation time and the producer's known severity with the typed
detail object. Keep that observation when the same occurrence reaches several
consumers. A finished event adds the prepared title and Markdown message.

```rust
use chrono::Utc;
use darkmatter::user_events::{
    EventDisposition, EventFacts, EventOrigin, EventSeverity, UserEvent,
};
use serde::Serialize;

#[derive(Serialize)]
struct Undefined { name: String }

let mut facts = EventFacts::new(
    "interpolate/undefined-untyped".parse()?,
    Undefined { name: "nmae".into() },
    EventSeverity::Warn,
    Utc::now(),
)?;
facts.origin = Some(EventOrigin::Author);
facts.disposition = Some(EventDisposition::Correctable);
let event = UserEvent::new(facts, None, "Unknown property", "`nmae` is undefined.")?;
let data = serde_json::to_value(event)?;
```

Detail must serialize to an object. The embedded catalog validates template-specific
detail and prepares messages through `EventOccurrence`; callers can also supply
finished text directly with `UserEvent::new`.
Titles must be nonempty single-line text without control characters.

A producer's explicit severity override wins over a template default. Without
either, the record retains the producer's severity. Passing `None` as the
template severity preserves that fallback when preparation fails. Whether a
policy stops execution is independent of severity: a warning remains `warn`
even when a caller makes it blocking.

Errors and warnings require both `origin` and `disposition`. Info and debug
may omit both for routine messages; supplying only one is invalid. Optional
values are omitted from serialized records, while `trail`, `related`, and
`detail` are always present. `code`, `type`, `subtype`, and optional `kind`
are derived from the classification so they cannot drift apart.

Every record, its cause, and the lifecycle `err` value also carry `app`, the
tool reporting the event: `md`, `claudine`, or `dmls`. `EventFacts::new`
starts at `md`; Claudine attributes every event it delivers to `claudine`,
including one a Darkmatter check produced, and its cause with it; the
language server attributes the events it publishes to `dmls`. The tool
that reports the event decides `app`, not the host a document is written for:
`md compose` on a Claudine prompt still reports `md`. A template or handler
reads it as `err.app`, for example to name the right command in a remedy.

## Preserve evidence and retry timing

Use `EventLocation` for a proven file and optional one-based line and column;
positions use `NonZeroUsize`. Caller-supplied values without an authored
position should not borrow the displaced document's line. `EventTrailFrame`
keeps outer-to-inner `included`, `iteration`, `task`, `group`, and `sequence`
frames. Iterations retain their original zero-based index or mapping key and
collection; host frames retain their property path. `EventRelated` pairs a
location with a note. Excerpts, byte spans, and internal identity stay outside
the serialized record. Reference events retain their typed target and search
candidates in `detail.reference_details`; these fields remain available in
machine reports as well as human entries. `parameters/missing-file` and
`parameters/malformed-path` have no `reference_details`: the reference as
written is `detail.reference` and the failure class is `detail.failure`.

`detail` holds facts, never sentences. A producer supplies a name, a count, a
type, or a reason token such as `action_placement`; the code's template turns
them into the explanation and the remedy. Text quoted
from outside, such as an operating-system error or a provider's message, is a
fact too, under a name that says what it is. Templates whose family has not
been rewritten yet still receive producer-written `hint`, `notes`,
`explanation`, or prose `reason` fields; those fields are being removed family
by family, so do not add new ones or build handlers on them.

These families are rewritten: `lifecycle/not-allowed`, `parameters/*`,
`schema/*`, `list/*`, `frontmatter/malformed`, `config/*`, and
`integration/*`. On them `detail.reason` is always a snake_case token that
names what went wrong, the template's `detail` declaration lists every token
it accepts, and the only free text is outside text quoted under
`parser_message`, `validator_message`, or `os_error` (and, on a few Claudine
configuration refusals that have no typed cause yet, `description`). A
handler matches the token:

```yaml
failure:
    - when: "err.code == 'parameters/unknown' && err.detail.reason == 'near_miss_key'"
      warn: "Did you mean {{ err.detail.suggestions[0] }}?"
    - when: "err.code == 'frontmatter/malformed' && err.detail.reason == 'yaml_syntax'"
      warn: "The YAML parser reported: {{ err.detail.parser_message }}"
    - when: "err.code == 'integration/missing-file' && err.detail.reason == 'manifest_missing'"
      warn: "Host registration {{ err.detail.reference }} names no manifest file."
```

The expression families follow the same rule: `expression/*` (including
`expression/arguments/*`), `interpolate/not-allowed`,
`interpolate/undefined-untyped`, `condition/undefined-untyped`, and
`collection/*`. Except on the two `undefined-untyped` codes, which describe
one kind of read and carry no reason, `detail.reason`
names the kind of failure (`unknown_function`, `arity`, `parse`,
`context_not_captured`, `untyped_source`, …) and the operands are typed:

| Fact | Meaning |
| --- | --- |
| `name` | the function, operator, variable, or path as written |
| `suggestion` | the nearest known name, present only when one is close |
| `signatures` | every signature of the called function |
| `argument_count`, `minimum`, `maximum` | arguments supplied and the accepted bounds; `maximum` is absent when a signature takes any number |
| `arguments[]` | per argument: `parameter`, 1-based `position`, `expected_type`, `actual_type` |
| `expression`, `property`, `via`, `list` | where the expression was written; `list` holds the list `key`, `row`, and `id` of a list template |
| `limit`, `used`, `requested`, `limit_kind` | the counters of an exhausted collection allowance |

The only free text is quoted under `parser_message` (the expression parser),
`os_error`, or `description` (a function's or callback rule's own wording
when it has no typed cause). An unknown function shows different remedies
per app: under `md` it explains that host-added functions exist only when that
host composes the document; under `claudine` it points to reinstalling the
host registration.

```yaml
failure:
    - when: "err.code == 'expression/unknown' && err.detail.reason == 'unknown_function'"
      warn: "{{ err.detail.name }} is not a function{{ err.detail.suggestion ? '; try ' + err.detail.suggestion : '' }}"
    - when: "err.code == 'expression/arguments/missing'"
      warn: "{{ err.detail.name }} needs at least {{ err.detail.minimum }} arguments"
```

The document families follow it too: `data/*`, `directive/*`,
`code-block/unknown`, `heading/*`, `style/*`, and `body/empty`. Their
`detail.reason` names the variant (`header_names`, `unterminated_block`,
`skipped_level`, `deprecated_key`, `excluded_blocks`, …) and the operands are
typed: the directive, option, and value as written, heading levels, the style
key and its replacement, or the conditions that left every block out. The
only free text is a parser's or validator's own words, quoted under
`parser_error`, `parser_message`, or `validator_message`. The tokens of
`data/*` are listed in [Loading Data](../topics/loading-data.md#handling-a-data-failure),
those of `style/*` in [Style input errors](../cli/data-contracts.md#style-input-errors),
and those of `body/empty` in
[Finding codes for checks that keep going](../cli/data-contracts.md#finding-codes-for-checks-that-keep-going).

```yaml
failure:
    - when: "err.code == 'directive/unclosed' && err.detail.reason == 'unterminated_block'"
      warn: "Close {{ err.detail.opening }} with ::end-block."
    - when: "err.code == 'body/empty' && err.detail.reason == 'excluded_blocks'"
      warn: "Every block was left out; {{ err.detail.blocks[0].condition }} was false."
```

`UserEventCause::from(event)` retains the immediate cause's own classification,
facts, and finished text. Its shape cannot contain another cause. Set
`UserEvent::cause` to that value when an underlying classified failure is known.

Observation and retry times are `DateTime<Utc>` and serialize as RFC 3339 UTC
with a `Z` suffix and fractional precision when needed. The helper
`calculate_retry_at(at, reset, delay_ms)` takes the later usable bound from an
absolute reset string and a nonnegative delay relative to observation. It
ignores malformed resets and negative or overflowing delays; with neither
usable input it returns `None`. Execution policy still controls wait limits
and safety margins.

The shipped named-type partials are available through the ordinary schema
resolver as `code@darkmatter:classification`,
`event_facts@darkmatter:user-event`, `user_event_cause@darkmatter:user-event`,
and `user_event@darkmatter:user-event`.


## Prepare an embedded message

Templates ship with Darkmatter; they are not loaded from the working directory
at runtime. A short CLI invocation prepares only its selected templates and
ancestors, cached for reuse. Authoring tools and the required catalog verifier
prepare and check the full inventory. `user_events::catalog::EventOccurrence::new(facts)` captures one
occurrence, and `finished()` returns a shared `Arc<UserEvent>`. Cloning the
occurrence preserves its memoized result, observation time, and facts. A
preparation failure uses the classification as its title and a literal fallback
message while keeping the producer's severity and original result.

The catalog selects the longest registered template prefix. For example,
`agent/plan-capped/5-hour` selects the `agent/plan-capped` template, while
`agent/plan-capped/weekly` selects its weekly override. Both templates preserve
the same inherited detail types and optional fields.
Active coverage is explicit; registration alone does not require a template for
an unmigrated producer. Undefined document-property and closed-object member
reads attach occurrences in composition, Claudine, and DMLS. Document checks
also attach typed occurrences for parameters, frontmatter, schema definitions,
expressions, directives, transclusions, collections, data, references, headings,
styles, lists, and code-block languages. Execution and provider verdicts also
carry typed occurrences shared by reports, handlers and display.

```mermaid
flowchart LR
    F[Captured facts] --> C[Longest template prefix]
    C --> V[Validate facts and prepare message]
    V --> E[Shared finished event]
    V -->|Preparation fails| B[Literal fallback with original facts]
    B --> E
```

## Read an undefined-value occurrence

After composition, `ComposeWarning::user_event()` and the projected
`Diagnostic::user_event()` return the same `Arc<UserEvent>`. A blocking policy
uses the original warning occurrence, so `--deny all` changes the run outcome
while the event keeps severity `warn`. The lifecycle failure adapter retains
that occurrence too; its `err.*` value is the same finished event.

For `Hello {{ nmae }}`, the event has code
`interpolate/undefined-untyped`, title `Undefined Variable: nmae`, and detail:

```json
{"name":"nmae","site":"interpolation","certain":true,"consequence":"null"}
```

The runtime does not invent a spelling suggestion. A reached condition such
as `::block when="nmae"` uses `condition/undefined-untyped` and
`site: condition`. Its absent read is known to be `null`; the event does not
claim that every expression containing that read evaluates false.

A known-object read such as `server.nmae` records `name: server`,
`member: nmae`, and the proven base's `declared_type`. Its title identifies
the missing member. Reaching a member selector is recorded before its base
finishes evaluating, so this finding omits `consequence` rather than claiming
a returned value it has not observed. Optional or absence-handled reads keep
the existing warning selection rules.

DMLS attaches the same classified shape under diagnostic `data.user_event`.
The published diagnostic uses the event's code. Read
`data.user_event.message` for its prepared Markdown. Protocol ranges,
messages, and fixes keep the editor diagnostic's own representation. Directive
predicates are checked for missing roots as well as missing members and
invalid calls. Repeated publications of one frontmatter analysis snapshot
reuse the same occurrence and observation time. Passive predictions use `certain: false`, omit a recovery consequence, and keep any
spelling suggestion the analyzer proved.

An occurrence retains its original observation time and display evidence
across report clones. Read that evidence through
`warning.event.occurrence().map(|event| event.evidence())`; it includes the
source excerpt the producer already held and never rereads the file.
Evidence, preparation metadata, warning identity, and deduplication keys
remain outside the event's serialized record. Supplied values with no
provable authored position carry no borrowed line or column.

## Read document diagnostic occurrences

Call `Diagnostic::user_event()` on a composition, schema, list, or reference
report to inspect the classified view alongside the existing diagnostic.
Classification follows the checker that established the problem. For example:

| Authored input or verdict | Classification | Preserved facts |
| --- | --- | --- |
| `port: nope` against a number declaration | `parameters/invalid-type` | property pointer and schema declaration |
| A malformed schema declaration | `schema/malformed` | declaration property and source |
| `[Guide](./gone.md)` | `link/missing-file` | exact reference and checked candidates |
| A valid link that can only keep its absolute destination | `link/not-portable` | unchanged destination and portability limitation |
| `![Logo](./gone.png)` | `image/missing-file` | exact image target |
| `::file ./gone.md` | `transclude/missing-file` | inclusion location and supplier |
| `::file ./child.md mystery=true` | `directive/invalid-option` | directive and ignored option |
| `::file {{ optional_target }}` with a null target | `transclude/missing` | skipped directive and target expression |
| `::file-links ./none-*.md` with no matches in permissive mode | `transclude/missing` | skipped directive and search pattern |
| A list row without its required name | `list/missing` | row, key, and list property pointer |
| Multiple H1 headings | `heading/conflict` | heading and source line |

An unknown directive option normally leaves the directive in effect. To stop
on that warning, run `md compose page.md --deny directive/invalid-option`.
The `failed` handler can check the classification and read the ignored option.

```yaml
failed:
    - when: "err.code == 'directive/invalid-option'"
      then:
          - info: "Check the option {{ err.detail.option }}."
```

One validation problem produces one event, in the validator's existing order.
`detail.via` retains a proven `frontmatter`, `with`, `setter`, `parent`, `state`,
or `default` source; an inserted schema default is `schema-default`. Hosts mark a named `Supplier` with `SupplySite` where they
choose the winning value; an unspecified caller stays `caller`.
`Supplier::with_origin` independently records who supplied it: a command-line
setter has origin `caller`, while an authored lifecycle setter has origin
`author`, even though both use `via: setter`. A supplier's
proven position locates the event without borrowing the displaced value's line.
Schema defaults retain `detail.schema_default` with the property, schema
pointer, and schema file when known. A loaded data problem keeps its data
pointer and position in `detail.data_location`, separately from the authored
call location. A refused schema read retains `detail.grants_needed`; capturing
an event neither grants the read nor runs the slot again. A slot result with
the wrong shape uses `schema/invalid-type`; a slot expression that fails uses
its typed `expression/*` classification.

Reference projections reuse the issue's captured occurrence across clones and
legacy/rich report views. `detail.reference_details` carries the existing
base, resolved or searched candidate paths, and spelling suggestions. No
candidate is selected automatically. A failed fragment-target load keeps its
typed immediate cause, such as `frontmatter/malformed`, instead of trying to
recover a classification from its displayed error text. Context-availability
and disabled remote-check notices keep their existing routine contract.

The producer decides whether a warning raises an event. Partial context
captures, skipped out-of-tree symlinks, and volatile shell-cache notices retain
their existing warning records. They can still be selected by `--deny all`
where the command checks those warnings.

DMLS attaches document events as `data.user_event` while preserving each
published diagnostic's protocol severity, source range, related positions,
and code-action payload. The published code comes from the finished event.
Read `data.user_event.message` for the prepared Markdown. Hover uses that
prepared message when showing the classified diagnostic. Passive checks
set `detail.certain: false`. An
observed worker result retains the certainty of the check that ran. Reusing
one analysis snapshot reuses its captured occurrences. A host retaining a more
precise checker-proven source can call `EventOccurrence::pin_location()` before
adding its wrapper evidence; subsequent legacy placement keeps that source. None of these adapters
composes a message body as a document or repeats a source read.

## Read execution and provider occurrences

Execution projections use the typed failure and the operation that established
it. A shell denial is `shell/not-approved/rejected`; a command without an
available approver is `shell/not-approved/non-interactive`. A lifecycle action
that fails can retain the command's `shell/failed` occurrence as its immediate
cause. Capturing either event does not run another action or change cleanup.

Claudine's `CompositionError::user_event_occurrence()` reuses the selected
finding of a collected check and the Darkmatter occurrence of a document
wrapper. Each discarded optional input retains its original validation problem,
with `severity: warn` and `detail.consequence: dropped`. A predicted preflight
problem carries `detail.certain: false` independently of severity.

Provider signals are captured at observation in `ObservedSignal` and shared
with live and final reporting. `agent/rate-limited` means a short request
throttle; `agent/plan-capped`, optionally narrowed to `5-hour` or `weekly`,
means an account usage window. Only a typed billing-exhaustion signal produces
`agent/out-of-credit`. A nonzero provider exit without a narrower signal uses
`agent/exited`. A known reset and delay produce the later usable `retry_at`;
invalid timing inputs do not invent a retry time.

Live Claudine task, prep, and loop wrappers carry the original observation.
A native diagnostic snapshot can restore an event when it retains a specific
verdict, such as a plan cap with a weekly window. A broad saved filesystem
error without a known operation preserves its native record. A restored event
uses the restoration time and can retain its immediate typed cause.

Generic I/O retains the limits of the evidence: `system/network/failed` does
not claim a timeout, HTTP response, or failed connection, and
`system/file/not-allowed` does not claim an unproved read or write operation.
An established operation uses `system/file/not-readable` or
`system/file/not-writable`. Unavailable provider identities remain omitted.

For example, `set_frontmatter` on a missing file reports a read failure with
`detail.operation: read`, `detail.failure: NotFound`, and the file path.
`append_line` on a directory reports a write failure. If an editor cannot
create a file, its lifecycle failure carries the write error in `err.cause`.
If a schema read cannot be approved because its prompt fails, the
`schema/not-approved` event has a cause with `detail.stream` set to `stdin`
for an answer read or `stderr` for a prompt write. Its cause identifies the
stream without assigning the failure to a file.

`user_events::migration::CROSSWALK` lists exact selector expansions from the
legacy inventories. For example, the retired undeclared-property selector expands
to both `interpolate/undefined-untyped` and `condition/undefined-untyped`.
Routine notices and command results keep their existing contracts. The CLI,
handler selectors, editor and public reports all use the classified contract.

## Handle a remote check failure

A received HTTP response differs from a timeout or a refused connection. For
example, a document can handle a missing remote page by its status code:

```yaml
failed:
    - when: "err.code == 'system/network/error-response' && err.detail.status_code == 404"
      then:
          - warn: "Check the published URL: {{ err.detail.reference }}"
    - when: "err.code == 'system/network/slow'"
      then:
          - warn: "The check exceeded {{ err.detail.timeout_ms }} ms; retry when the service responds."
```

Claudine uses `failure` for the same event record. A connection refusal uses
`system/network/unreachable`; other transport failures use
`system/network/failed`. Timeout and connection events have transient disposition.
A retry handler still decides whether retrying is appropriate and honors
`err.retry_at` when the source supplied it.

An `http_post` failure identifies `post` in `detail.operation`. A rejected
HTTP response retains its status and URL. An unsupported scheme such as
`ftp` produces `command/malformed-url` with `detail.scheme: ftp`.

## Render an entry for each reader

`user_events::presentation::LogEntry` presents a captured occurrence without
reading its source again. The title, classification, severity, Markdown body,
proven location, related positions, notes, and excerpt use one structured
`StatusBlock`. When the template places an excerpt with `::code`, the entry
shows it at that point in the body, cut from source captured at observation,
and drops the older one-line excerpt for that entry; the machine `message`
never contains it. Terminal and HTML rendering share that tree; links, lists, and
code blocks retain their structure. Plain output includes the severity as text,
and the rectangle marker and body bar use the severity color where supported.

```rust
use darkmatter::user_events::presentation::LogEntry;
use biscuit_terminal::components::renderable::TerminalRenderable;
use renderable::browser::BrowserRenderable;

let entry = LogEntry::new(&occurrence, Some(launch_directory));
let terminal_text = entry.render(&destination_terminal);
let html = entry.render_html_fragment().render();
let editor_markdown = entry.markdown();
let editor_plain_text = entry.plain();
let data = serde_json::to_value(&entry)?;
```

Choose the terminal profile and width for the stream receiving the entry.
A host that reports a failure immediately and later propagates it can call
`occurrence.claim_terminal_delivery()` at emission. Its first call returns true;
clones and placement refinements share that claim. Rendering and serialization
do not claim delivery, and a new occurrence remains independently deliverable.

A plain profile disables terminal formatting. An unlimited width adds no
right-side fill. Supplied values stay literal, even when they contain Markdown,
HTML, or expression syntax. A supplied value without a proven authored position
shows its file when known and has no invented line, caret, or excerpt.

Call `.with_timestamps(true)` to show the event's occurrence time in the header
using the local timezone. `.with_time_offset(offset)` pins the display offset
for a reproducible rendering. A timestamp that does not fit beside the header
wraps onto another line. The serialized event always retains the original UTC
`at`; the display setting changes no facts. Use `md --timestamps` for human entries; Claudine enables header times
for its user entries. Markdown and data stdout remain unchanged.

DMLS prepares Markdown or plain event hovers according to the client's first
supported `textDocument.hover.contentFormat` preference. Missing advertisement
uses plain text for event hovers. The router retains occurrences with the
published document version and range, replaces them on refresh and clears
them on close. It chooses the narrowest matching range, then publication
order. Without a current event it uses the existing hover provider. Protocol
ranges, related positions, severity and code-action data remain intact.

```mermaid
flowchart LR
    P[Typed producer and captured evidence] --> E[Shared finished event]
    E --> D[Machine record]
    E --> L[Lifecycle projection]
    E --> V[LogEntry render tree]
    V --> T[Terminal]
    V --> H[HTML]
    V --> M[Markdown or plain editor view]
```

Generate a deterministic comparison with
`cargo run -p darkmatter --example user_event_gallery` from the repository root.
`just user-event-catalog --write` also refreshes the package's stable gallery
golden; its L1 test compares every rendered projection against that artifact.
The example embeds its catalog, uses a fixed clock, timezone offset, and width,
and prints terminal, HTML, JSON, and the same classified `err` record exposed to lifecycle handlers.

## Author and verify a template

Create `darkmatter/user-events/<classification-prefix>/event.md`. A template
contains a title, default severity, a closed inline detail declaration, example
facts, and a Markdown message body. The title and body write every word of the
message: what happened, in the author's terms, and a remedy specific to this
code. The producer supplies only facts. The title names the thing involved
whenever the event knows it ("Removed Parameter: pre_checks").

The example must raise a code that selects that exact template. Derived
classification fields, default severity, `app: md`, and absent trail and
related lists are filled for the example; set `app` to show a host-specific
wording. Explicit null is invalid unless a detail declaration admits it. A
cause example uses its own classification to select the embedded detail
declaration and severity default. Nested causes are refused.

```markdown
---
title: "Undefined Variable: {{ err.detail.name }}"
severity: warn
$schema:
    detail:
        $constraints: {closed: true}
        name: string(required)
        suggestion: string
example:
    code: interpolate/undefined-untyped
    origin: author
    disposition: correctable
    at: "2026-11-30T09:34:00Z"
    detail: {name: nmae, suggestion: name}
---
While substituting values, Darkmatter found the undefined name `{{ err.detail.name }}`.
```

### Read facts through `err`

A template reads the record exactly as a lifecycle handler does, so an
expression copied from a template works in a `when:` condition:

| Read | Gives |
| --- | --- |
| `err.detail.name` | a declared detail fact |
| `err.code`, `err.type`, `err.subtype`, `err.kind` | the classification |
| `err.app` | the reporting tool: `md`, `claudine`, or `dmls` |
| `err.location.file`, `err.related[0].note` | members of the record |
| `err.cause.code` | the immediate cause's classification |

There is no other root: `detail.name`, `ctx`, `env`, and frontmatter names are
refused with `expression/unknown`. A line or column is never read, and neither
is a whole object that prints one (`err.location`, `err.related`); place the
site with `::code` instead. A cause's own detail is readable only under a
condition that proves its exact code, such as
`::block when="err.cause.code == 'shell/failed'"`.

### Write the body

The body is Markdown with `{{ … }}` substitutions and three directives. Each
one is checked in every branch before any condition is evaluated, so a
refused construct fails even where it could never run.

**Conditional text.** `::block when="…"` keeps a paragraph or list item only
when its condition holds. Use it to choose wording from a reason token or to
give a host-specific hint:

```markdown
::block when="err.detail.reason == 'break_outside_loop'"
`break` stops a `loop`, but this document is not running inside one.
::end-block

::block when="err.app == 'claudine'"
- Run `claudine errors` to list every code.
::end-block
```

**A line per item.** `::map` repeats its body for each item of a declared
`err.detail` list or of `err.related`, in captured order, with the item bound
to `i`. An empty list renders nothing. It takes only its source: a callback,
options, and a `::map` inside another `::map` are refused. A `::block` may sit
inside the map:

```markdown
::map err.detail.changed
- `{{ i.property }}` changed from `{{ i.before }}` to `{{ i.after }}`.
::end-map
```

**The source excerpt.** `::code {{ err.location }}` places the authored site
as a code block at that point of the message. The target is exactly
`err.location`, `err.related[N]` with a literal index, or
`err.cause.location`. The only option is `context=N`, the number of lines
shown above and below the site (default `2`):

```markdown
The `{{ err.detail.name }}` key was removed. Use the `initialize` or `start`
lifecycle event instead.

::code {{ err.location }} context=1
```

The excerpt is cut from the source captured when the problem was found, so
rendering never opens a file. It has no line numbers; every line of the site
is marked, and the location link above it is the only place a line number
appears. When the event's location (or a related location in the same site)
has a column, the link names it too, as `file:line:column` (for example
`task.md:3:7`); otherwise it is `file:line`. Context stays inside the authored region: a frontmatter site shows
the `---` fences, a body site never shows frontmatter, and blank lines at the
edges are dropped. When nothing was captured for the target (a value supplied
from outside the document, a missing cause or related index), the placement
renders nothing and the entry keeps its normal location. A placed excerpt
replaces the older one-line excerpt for that entry. See
[Excerpts an event message places](./README.md#excerpts-an-event-message-places)
for the rendered result.

**The value as written.** `template_value(err.location)` is the authored,
unevaluated text of the anchored frontmatter value, for quoting in a
sentence. An expression the author wrote stays as written. It is empty when
no source was captured, so guard it:

```markdown
::block when="template_value(err.location)"
You wrote `{{ template_value(err.location) }}`.
::end-block
```

Expressions may call pure built-in functions and use pure operators,
including ternary and short-circuit operators, and constant indexes. Host
functions and any function that reads a file, the network, the environment,
or the clock are refused, as are mutation, dynamic indexes, other
directives, executable fences, HTML, and substitutions in structural
Markdown positions. Plain fenced code and triple-brace escapes stay literal.
Substituted strings and captured source become literal text, never parsed
again as expressions or directives; control characters are removed and value
newlines become spaces. Guard an optional field with a conditional:

```markdown
{{ err.detail.suggestion ? "Try " + err.detail.suggestion : "Check the spelling." }}
```

A refusal carries a registered code and a typed reason token in its
diagnostic data, so tools tell refusals apart without reading the message:

| Refused | Code | Reason |
| --- | --- | --- |
| a root other than `err`, an undeclared field, a computed index | `expression/unknown` | `unknown_root`, `undeclared_member` |
| a line or column read, a host or effectful call | `expression/not-allowed` | `coordinate_read`, `host_call`, `effectful_call` |
| a bad `::code` target, a bad `::map` source, an unknown, duplicate, or invalid option | `directive/invalid-option` | `invalid_target`, `invalid_source`, `unknown_option`, `duplicate_option`, `invalid_context`, `missing_condition` |
| any other directive, a nested `::map`, a `::map` callback | `directive/not-allowed` | `forbidden_directive`, `nested_map`, `map_callback` |

### Account for every declared fact

`$schema.detail` declares only facts this code's producers actually send.
Each declared field, including each member of a list of objects
(`changed[].property`), must either be read by the title or body (reads in
both branches of a condition and `i.*` reads inside a `::map` count) or be
named in `detail-usage` with the reader that needs it: `lifecycle` for a
handler's `err.detail`, `report` for the machine record.

```yaml
detail-usage:
    certain: lifecycle
```

A `detail-usage` entry is refused when it names an undeclared field
(`schema/unknown`, `unknown_usage_path`), a field the template already reads
(`read_usage_entry`), an unknown reader (`unknown_consumer`), or a field no
real producer of the code supplies (`unproven_usage_entry`). The last check
reads the producer index in `user_events::producer_contracts`, where each
entry is proven by a test that drives the real producer. An unread
declaration without an entry is `schema/not-allowed` with `unread_detail`.
Templates whose family has not been migrated yet only report unread
declarations for now; every other refusal already fails.

### Check a template

The `user-event-template` schema trigger applies the authoring envelope and
keeps `$schema` as declaration data. Its `./user-events/**/event.md` matcher
is relative to the package area containing `schemas/`, following ordinary
trigger path rules. `md schema validate` and DMLS use the same
passive preparation as `PreparedTemplate::parse(prefix, text)`. These checks
parse expressions and validate facts without evaluating expressions or running
document actions. Editor completion exposes event facts and the declared detail
fields. DMLS uses active classifications and retains field `path` and
failure reasons in diagnostic data. It offers facts-only completion in the
title and body without observations or imports from the detail declaration.
Lifecycle completion uses the classification and prepared template schemas.
Exact codes expose their detail fields; type-only conditions expose the
intersection across reachable events, narrowed further by subtype and kind.
The outer event and its cause are proved independently. External hosts
continue to use their declared code metadata when no embedded schema exists.

Run these commands from the `darkmatter` directory:

```sh
just user-event-catalog --write
just user-event-catalog --check
md schema validate user-events/interpolate/undefined-untyped/event.md
```

The write recipe regenerates the literal Rust inventory before compilation,
runs schema-writing mode, then rebuilds and checks semantic declarations and
examples against the fresh classification schema. This order lets it repair a
stale schema even when that schema rejects an active example. The check recipe verifies the compiled inventory and committed schema.
The build script rejects invalid or stale paths, including a newly added file
missing from the inventory. After editing shipped schema partials, run
`just shipped-schemas` from the repository root. Required L1 tests run catalog
semantic checks without a separate CI job.

## Use the record in a lifecycle

Darkmatter calls its failure event `failed`, while Claudine calls it `failure`.
Both receive the same finished fields used by machine diagnostics:

```yaml
failed:
    - when: "err.code == 'interpolate/undefined-untyped'"
      warn: "Check the variable {{ err.detail.name }}: {{ err.message }}"
```

Use a partial classification condition to include a raisable parent and all
its child codes. Ordinary code equality remains exact:

```yaml
failure:
    - when: "err.type == 'agent' && err.subtype == 'plan-capped'"
      warn: "Account limit; retry no earlier than {{ err.retry_at }}"
    - when: "err.code == 'lifecycle/failed' && err.cause.code == 'shell/failed'"
      warn: "Command failed: {{ err.cause.message }}"
```

Read `message`, `location` and explicit `disposition` values instead of the
removed message, category and predicate convenience aliases. `kind` now names
the third classification segment. A cause is optional and cannot nest again.

### Refused lifecycle actions

A lifecycle action written where it cannot run is refused under the
`lifecycle/not-allowed` family. Two refusals have their own codes because
their remedies differ from the rest:

| Code | Raised when | Facts in `err.detail` |
| --- | --- | --- |
| `lifecycle/not-allowed/resume` | a Claudine `resume` would continue a live session after the refreshed document changed what that session was launched with | `changed`: one `{property, before, after}` item per changed launch setting, in comparison order; `before` and `after` appear only when the value is safe to show |
| `lifecycle/not-allowed/shell` | a `shell` action reaches `initialize`, written there or installed by a `proxy` overlay | `property`, `action` (`shell`), `event` (`initialize`) |
| `lifecycle/not-allowed` | any other refused action | `reason`, a token naming the refusal, and when known `property`, `action`, `event` |

`detail.reason` is a token on all three: `resume_incompatible` and
`initialize_shell` for the children, and for the parent one of
`action_placement`, `action_order`, `with_unsupported`,
`function_key_values_unsupported`, `before_preflight`, `break_outside_loop`,
`prep_unavailable`, `edit_unsupported`, `cancellation_recovery`,
`no_live_session`, `setup_recovery_unsupported`, `defer_unsupported`,
`proxy_without_coordinator`, `misplaced_when`, or `loop_write_refused`.
`detail.certain` says whether the refusal is proven rather than inferred.

The `changed[].property` tokens are `provider`, `model`, `binary`,
`resume_protocol`, `workspace_cwd`, `permission_mode`, `interactivity`,
`structured_output`, `system_prompt`, `mcp_servers`, `overlay`, and
`extra:<key>` for a provider-specific setting. The values of the system
prompt, the MCP servers, the overlay, and provider-specific settings are
never published; the other values are published with credentials masked.

Exact equality matches one code only, so `err.code == 'lifecycle/not-allowed'`
does not match either child. Test the type and subtype to handle the whole
family. Each `when` item is checked on its own, so a resume refusal below
runs both the family item and its exact item:

```yaml
failure:
    - when: "err.type == 'lifecycle' && err.subtype == 'not-allowed'"
      warn: "An action was refused where it was written: {{ err.detail.reason }}"
    - when: "err.code == 'lifecycle/not-allowed/resume'"
      warn: "The refreshed launch settings need a new session; use retry."
    - when: "err.code == 'lifecycle/not-allowed/shell'"
      warn: "Move the shell action from initialize to start."
```

Under `md` the event is `failed`. `md` never raises the resume child, and it
refuses a shell in `initialize` while parsing the document, before any
handler can run. A classification prefix (`ClassificationPrefix`) on
`lifecycle/not-allowed` still matches both children.

### Supporting context added by a host

A host can add a published supporting note to a captured diagnostic with
`Diagnostic::with_note`. The resulting entry keeps its original observation
time, classification, cause and terminal delivery identity, and includes the
new context in `detail.notes` when the code's template declares `notes`; the
rewritten families above declare none, so their events carry no notes.
`with_display_note` adds presentation evidence
for human entries only. Neither operation re-reads the source document. A
note is evidence, such as a neutral label or quoted outside text; an
explanation or a remedy belongs in the code's template, never in a note.

Enclosing placement retains the producer's supporting `related` locations
and appends newly proven sites without duplication. For example, a failed
`prep` target keeps the child's `agent` setting location while its task
frame identifies the parent's call. Repeated placement preserves the same
finished entry when nothing changes.

When a list declaration fails because of a referenced schema, its event uses
the typed schema cause's reason and preserves the reference in both
`detail.reference` and the finished message. A reason such as `unresolved`
alone cannot tell an author which schema needs correction.

A host that has additional typed facts for fields admitted by the selected
message template can use `EventOccurrence::with_detail_fields`. It preserves
observation, immediate cause, evidence and the shared delivery claim, and
prepares the changed view once on its first read. Enclosing calls usually
belong in `trail` and display evidence instead: adding an undeclared detail
field makes template validation fail. A collected parameter verdict uses
`document_schema::validation_problems` to keep every remaining problem while
the first typed problem selects the classification and primary property.

Claudine's launch failures declare separate `interactive_origin`,
`timeout_origin`, and `provider_origin` fields where applicable. An origin
either identifies the authored key with `file`, `key`, `line`, and `column`,
or names a caller or environment `supplier`. For an invalid forwarded option,
`detail.argument` contains its redacted spelling and `detail.failure` gives
the mismatch kind. A native provider failure can retain its redacted
`detail.native_line` even when presentation already showed that line. A
completion failure lists its property findings as `detail.problems` with a
typed `property`, `message`, and `kind` per item.

When an unresolved reference retains the resolver's probe, `detail.resolution`
records the authored and effective reference kinds, the available directory
anchors, and the ordered candidate paths with their provenance and outcome.

When two or more validation problems contribute to a verdict,
`detail.validation_problems` lists them in validator order after the host
removes duplicates already reported elsewhere. Each item gives its own
`code`, JSON Pointer `property`, and a `reason` token naming the kind of
problem: `missing_required`, `type_mismatch`, `constraint_violation`,
`kind_check`, `unknown_key`, `near_miss_key`, `removed_key`,
`invalid_file_reference`, or `default_preparation_failed`. Read `schema_path`
and fields such as `minimum`, `pattern`, `missing_key`, `suggestions`, or
`replacement` when the validator established them; where no typed field
fits, `validator_message` quotes the validator's own wording. An item has no
`hint` or `message`: the template writes one sentence per item from these
facts. `location`
points to the item's own source. When established, `via` identifies the
supply operation and `origin` identifies who supplied the value. A
caller-supplied value has no authored line in the document. Where the report
prints one row per problem, the first row carries the ordered list and is
the same occurrence the failure handler receives.

For a report that lists a type mismatch in `count` and then a minimum
violation in `limit`, this Claudine handler reads the secondary problem.

```yaml
failure:
        - when: "err.code == 'parameters/invalid-type' && err.detail.validation_problems != null && err.detail.validation_problems[1].property == '/limit' && err.detail.validation_problems[1].minimum == 1"
          warn: "Set limit to 1 or greater."
```
