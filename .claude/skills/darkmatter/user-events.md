# User-event implementation

Start here when changing an event producer, template, projection, or selector.
The public record, authoring examples, and lifecycle usage are in the
[user-event guide](darkmatter/docs/errors/user-events.md).

## Registry and templates

- `user_events::{Classification, ClassificationPrefix}` use the declarative
  registry in `classification_table.rs`. `Classification::as_schema()`
  generates `darkmatter/schemas/partials/classification.yaml`. The companion
  `user-event.yaml` defines `EventFacts`, `UserEvent`, and `UserEventCause`
  shapes for schema consumers. An occurrence keeps its UTC observation time
  and at most one immediate classified cause.
- `user_events::{catalog, template, authoring}` embed, prepare, and check the
  templates. Runtime preparation caches the longest matching template and its
  ancestors, including the template needed to validate a known cause. The
  five-hour plan cap inherits the parent template and the weekly cap has an
  override. Explicit full-catalog consumers prepare all declarations once.
  The verifier checks the entire inventory, examples, and inheritance.
- Run `just user-event-catalog --check` from `darkmatter/` to verify the
  catalog. The `--write` mode also regenerates the embedded inventory, the
  classification partial, and the gallery golden. After changing the
  partial, run the root `just shipped-schemas` to regenerate the artifact
  chain. A stale artifact falls back to preparing source at startup, breaking
  cold-start work bounds. See [testing.md](./testing.md).

## Template language and verifier

Templates write the message; producers send facts only (no prose
`reason`/`hint`/`notes`/`explanation`). Public rules and examples are in the
guide's "Author and verify a template"; internals:

- **One root, `err`.** `template/expressions.rs` admits reads only under `err`
  (and `i` inside a map); `FactsLookup` unwraps `err.` at evaluation. There is
  no `detail.*` alias. `line`/`column` reads, and printing a whole
  coordinate-bearing object (`WHOLE_COORDINATE_OBJECTS`), are
  `TemplateReason::CoordinateRead`. `err.cause.detail.*` is typed only inside
  a `::block` whose condition proves the cause's exact code
  (`proven_cause`).
- **Pure built-ins only.** Template evaluation sets
  `FunctionDispatch::PureBuiltins` on its `EvaluationLookup`; admission uses
  `functions::builtin_slot_class` and refuses host (`HostCall`) and
  non-`Pure` (`EffectfulCall`) calls in every branch. `template_value` is an
  intrinsic, not a function: admitted only as `template_value(err.location)`
  and lowered to a string literal of `CapturedSite::value_text` (or `""`)
  before evaluation (`render_with_sources`).
- **Body program.** `template/directives.rs::compile` builds
  `Node::{Fragment, Block, Map, Excerpt}`; unknown `::word` lines, other
  directives, nested maps, and map callbacks/options are refused, every
  branch admitted before anything is evaluated. Rendering yields a
  `PreparedMessage` whose prose is the machine `message` and whose
  `PresentationPlan` (`PlanBlock::Excerpt { target, context }` between prose
  blocks) is retained on the `UserEvent` (`UserEvent::plan`, never
  serialized). A fallback event has no plan.
- **Refusals are typed.** `TemplateError.problem` carries a
  `TemplateReason` token copied into `CatalogProblem.problem`; codes reuse
  `expression/*`, `directive/*`, `schema/*`. Add a reason variant rather
  than a new message-only refusal.
- **Declaration accounting.** `template/usage.rs::account` walks declared
  leaves (`changed[].property` style) against recorded reads and the
  `detail-usage` map (`UsageConsumer::{Lifecycle, Report}`). A usage path
  must be declared, unread, and in `producer_contracts::supported_paths` for
  a code this template selects (`selected_codes`: a deeper shipped template
  takes its codes away).
- **Producer index.** `user_events::producer_contracts::PRODUCER_CONTRACTS`
  lists producer IDs, codes, and supplied leaf paths, no types or text. Each
  entry is proven by a test in the owning crate that drives the real producer
  through `observed_paths`/`check_occurrence`
  (`lib/tests/l1/user_event_lifecycle_refusals.rs`; Claudine's
  `composition::error::execution_user_events::lifecycle_refusals`). A
  catalog example never proves supply. Update the entry and its test when a
  producer's detail changes.
- **Temporary legacy set.** `catalog::LEGACY_DETAIL_USAGE` names every
  unmigrated template; for those, unread declarations are returned as
  migration findings instead of failing. A template leaves the set in the
  change that migrates it; never add one back.
- **`app`.** `EventFacts.app: EventApp {Md, Claudine, Dmls}` defaults to `md`
  and serializes in records, causes, and lifecycle `err`.
  `EventOccurrence::with_app` is idempotent, recurses into the cause, and
  keeps time and the delivery claim while starting a new preparation cell.
  An example's omitted `app` is filled with `md`.

## Capture the producer's verdict

- Carry `catalog::EventAttachment` through `ComposeWarning`, `Diagnostic`,
  and lifecycle adapters. Their `user_event()` readers reuse the finished
  `Arc<UserEvent>`. Evidence-only refinements preserve the shared preparation
  cell. `EventOccurrence::with_severity` preserves time, cause, and evidence
  at an explicit recovery boundary. A policy stop keeps the original grade.
- `interpolation::{UndefinedValue, ValueSite}` retain what the producer has
  proved. A runtime root can prove a null result. Reaching a member selector
  proves no returned value, so omit the consequence. Take the declared type
  from `MemberFinding::declared_type`. Lenient interpolation defers typed
  facts in its existing attachment until authored warning placement is known
  and keeps the original observation time.
- `user_events::execution` projects typed lifecycle, shell, configuration, and
  registration verdicts. In Claudine, wrappers carry the original occurrence
  beside the native snapshot. The snapshot-only restore path uses retained
  typed facts. An observed provider verdict keeps its grade and takes
  precedence over a label-only fallback. Routine notices retain their
  producer-owned identity and existing wire shape.
- Use the most specific verdict the producer proves. Generic evidence can
  support `system/network/failed`, `command/malformed-url`, or
  `system/file/not-allowed`. Use a proven stream, operation, or underlying
  typed failure when one is available. Never derive a classification from
  rendered error prose or from the selector migration table.

## Preserve placement and provenance

- `user_events::{document, document_schema, document_reference}` project
  typed document verdicts after placement. `Supplier::with_site(SupplySite)`
  records the operation and `Supplier::with_origin(EventOrigin)` records
  the actor. The caller's command-line setter and the author's lifecycle
  setter both use the setter site. `ProblemOrigins` carries the winning
  supplier through parameter projection. A supplied value without proven
  coordinates gets no line from the displaced value. Use `pin_location` to
  retain a checker-proven site through wrapping.
- Schema-typed values use parameter events and schema declarations use
  schema events. Validation problems retain their report order. When multiple
  problems survive, the first selects the handler's classification and
  `detail.validation_problems` retains the typed facts and independently
  known locations of every retained problem. List events
  retain row, pointer, reason, and explanation. Heading findings keep
  validation order.
- Reference views reuse the issue's captured candidate evidence and its
  immediate typed target-load cause where available. Preserve any candidates
  already captured by validation. The shared `add_terminal_file_suggestions`
  helper can add display evidence for an eligible local runtime read miss.
  Machine reports and passive checks skip that terminal-only search.
  [errors.md](./errors.md) covers excerpts, display metadata, and rendering.
- Anchored sources: `user_events::source` (`EventAnchor::{Property, Text}`,
  `CapturedSite`, `CapturedSources`, `ExcerptTarget`). A producer that holds
  the authored text captures it with `EventOccurrence::new_with_source`; the
  sources are frozen there, so later evidence can add excerpt context
  (`DiagnosticDisplay.captured`/`captured_related`) but never changes what
  `template_value` quotes. `source_for(target)` returns a site only while it
  proves the occurrence's current location; a moved finding drops it. Share
  the `Arc<str>` source across occurrences of one document; never read a
  file to build a site.

## Deliver the same occurrence

- `user_events::presentation::LogEntry` uses the shared render tree for
  terminal and browser output and supplies the plain and Markdown editor
  views. It reuses the `DiagnosticEntry` evidence builder and a fixed-offset
  test seam for timestamps. `--timestamps` enables observation-time headers
  on human `md` output. Claudine enables them for its user-event entries.
- On `md compose`, keep the selected blocking occurrence for `failed` or
  `finalize` even when a combined report displays supplemental findings first.
  Hand the same capture to lifecycle, data output, and terminal rendering.
  Suppress duplicate delivery with `EventAttachment::shares_capture_with` so
  that a separate cleanup occurrence still renders if its reason repeats.
- `user_events::migration::CROSSWALK` expands exact legacy selectors.
  Each CLI command offers only the active codes it supports. Named recoveries
  retain their own policy identity, and an exact active denial matches the
  reported classification.
- DMLS attaches passive findings with `detail.certain: false` and keeps the
  finished record in `data.user_event`. Snapshot-scoped occurrences keep
  repeated publication stable. Published classification changes preserve
  the original ranges, protocol severity, and action payloads.
  `ClientProfile::user_event_hover` selects the negotiated view of that
  occurrence. Host artifacts publish active codes and detail names. DMLS
  narrows prepared detail types using independent proofs for `err` and its
  cause. See [dmls.md](./dmls.md) for guard narrowing and code-action identity.
