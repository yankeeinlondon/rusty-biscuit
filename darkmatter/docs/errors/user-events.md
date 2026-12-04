# Classified user-event records

Library consumers can use `darkmatter::user_events` to describe a problem
with a typed classification and serialize its facts independently of its
presentation. These APIs coexist with the current diagnostic records. The
CLI, lifecycle `err` values, and DMLS still expose their existing codes and
fields; switching those consumers is **planned**.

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
the serialized record.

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
at runtime. `user_events::catalog::EventOccurrence::new(facts)` captures one
occurrence, and `finished()` returns a shared `Arc<UserEvent>`. Cloning the
occurrence preserves its memoized result, observation time, and facts. A
preparation failure uses the classification as its title and a literal fallback
message while keeping the producer's severity and original result.

The catalog selects the longest registered template prefix. For example,
`agent/plan-capped/weekly` currently selects the `agent/plan-capped` template.
Active coverage is explicit; registration alone does not require a template for
an unmigrated producer. Undefined document-property and closed-object member
reads now attach occurrences in composition, Claudine, and DMLS. Migration of
other diagnostic families remains **planned**.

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
that occurrence too; its existing `err.*` fields keep their legacy contract.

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
It retains the legacy code, message, range, hover, and fixes. Directive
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
A plain profile disables terminal formatting. An unlimited width adds no
right-side fill. Supplied values stay literal, even when they contain Markdown,
HTML, or expression syntax. A supplied value without a proven authored position
shows its file when known and has no invented line, caret, or excerpt.

Call `.with_timestamps(true)` to show the event's occurrence time in the header
using the local timezone. `.with_time_offset(offset)` pins the display offset
for a reproducible rendering. A timestamp that does not fit beside the header
wraps onto another line. The serialized event always retains the original UTC
`at`; the display setting changes no facts. The public `md --timestamps` flag
is **planned** for the coordinated switch. Until then, ordinary CLI output keeps
its existing presentation.

DMLS prepares Markdown or plain event hovers according to the client's first
supported `textDocument.hover.contentFormat` preference. Missing advertisement
keeps its existing Markdown default. The prepared adapter leaves diagnostic
ranges, related positions, severity, and data intact; using it in the hover
router is **planned** for the public switch.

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
The example embeds its catalog, uses a fixed clock, timezone offset, and width,
and prints terminal, HTML, JSON, and a preview of the classified `err` record.
Existing lifecycle expressions continue using their legacy fields until the
public switch.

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
fields. DMLS keeps legacy diagnostic codes while carrying the new `classification`,
field `path`, and failure reason in diagnostic data. It offers facts-only
completion in both the title and body and schedules no property observations or
schema imports from the detail declaration. Existing lifecycle `err` completion
keeps its legacy contract.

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
