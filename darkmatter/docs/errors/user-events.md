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

## Preserve evidence and retry timing

Use `EventLocation` for a proven file and optional one-based line and column;
positions use `NonZeroUsize`. Caller-supplied values without an authored
position should not borrow the displaced document's line. `EventTrailFrame`
keeps outer-to-inner `included`, `iteration`, `task`, `group`, and `sequence`
frames. Iterations retain their original zero-based index or mapping key and
collection; host frames retain their property path. `EventRelated` pairs a
location with a note. Excerpts, byte spans, and internal identity stay outside
the serialized record. When available, `detail.hint` carries the concrete remedy
and `detail.notes` carries additional evidence. List events also retain the
validator's actionable description in `detail.explanation`, separately from
its machine-readable `detail.reason`. Reference events retain their
typed target and search candidates in `detail.reference_details`; these fields
remain available in machine reports as well as human entries.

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
`StatusBlock`. Terminal and HTML rendering share that tree; links, lists, and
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
facts, and a Markdown message body. The example must raise a code that selects
that exact template. Derived classification fields, default severity, and absent
trail and related lists are filled for the example; explicit null is invalid
unless a detail declaration admits it. A cause example uses its own classification
to select the embedded detail declaration and severity default. Nested causes
are refused.

```markdown
---
title: "Undefined Variable: {{ detail.name }}"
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
    detail: {name: nmae}
---
While substituting values, Darkmatter found the undefined name `{{ detail.name }}`.
```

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

Expressions may read declared facts and constant indexes and use pure operators,
including ternary and short-circuit operators. Calls, mutation, dynamic indexes,
unknown fields, environment or context roots, active directives, executable
fences, and substitutions in structural Markdown positions are refused even in
an unchosen branch. Plain fenced code and triple-brace escapes stay literal.
Substituted strings become literal text in the parsed Markdown tree; control
characters are removed and value newlines become spaces. Guard an optional field
with a conditional, for example:

```markdown
{{ detail.suggestion ? "Try " + detail.suggestion : "Check the spelling." }}
```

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

### Supporting context added by a host

A host can add a published supporting note to a captured diagnostic with
`Diagnostic::with_note`. The resulting entry keeps its original observation
time, classification, cause and terminal delivery identity, and includes the
new context in `detail.notes`. `with_display_note` adds presentation evidence
for human entries only. Neither operation re-reads the source document.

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
`code`, JSON Pointer `property`, and `reason`. Read `schema_path` and fields
such as `minimum` when the validator established a constraint. `location`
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
