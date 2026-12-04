# Error Architecture

How a typed error reaches a lifecycle `when:` clause and how a document
problem becomes a terminal report. Both preserve the cause, while each uses
the code appropriate to its surface.

The **taxonomy** (the facet enums and the locked code catalog) lives in code:
the facets in `claudine::diagnostics` and every registered code, with its
detail keys, in `claudine/lib/src/diagnostics/registry.rs`.
This document is the **transport**: the seams, the selection rule, and what an
author of a new error must do. For the `err.*` surface those facets reach, see
[lifecycle.md](flow-control/lifecycle.md#err-fields).

## The one-sentence version

A failure is a chain of typed errors. `select_effective_diagnostic` chooses
the typed identity used by `err.*`, diagnostic snapshots, and legacy blocks.
Document-command terminal reports separately project that failure into shared
finding records; a report can use a more specific Darkmatter code without
changing the code a lifecycle handler matches.

## Two traits, one chain

| Trait | Where | Answers |
|-------|-------|---------|
| `BlockError` | biscuit-terminal | "how does a *human* read this?" — the rendered `StatusBlock` |
| `Diagnostic` | `claudine::diagnostics` | "how does a *program* react to this?" — `category`, `code`, `disposition`, `origin`, `detail`, `severity` |

`Diagnostic` is a **supertrait** of `BlockError`, so an implementor is both. That
is deliberate: the same struct that supplies the "Did you mean `…`?" hint in a
block supplies `err.detail.suggestions` to a handler. If a field is worth showing
a human, it is worth exposing to a handler — one struct, both jobs.

### Where diagnostic identity lives

Claudine owns the facets; lower layers do not have any.
Every Darkmatter, biscuit-file, or `std::io` error that crosses into Claudine is
retained as a `#[source]` by a Claudine diagnostic wrapper. The cost is that
every ingress must be wrapped; what it buys is a dependency direction that does
not require a cross-area contract in biscuit-terminal.

## The discovery seam

Stable Rust cannot upcast an arbitrary `&dyn Error` to `&dyn Diagnostic`, so
`claudine::diagnostics::as_diagnostic` is a **hand-authored downcast allowlist**
over concrete types (`CompositionError`, `ClaudineError`, `HarnessError`, and
`RestoredDiagnostic` today).
It is `pub` because `claudine-cli` is a separate crate, and it is the CLI's *only*
Claudine allowlist.

Nothing in the language makes that list exhaustive. What does is
`registry_lists_every_diagnostic_impl` (`cli/tests/l1/error_guards.rs`), which parses
every production `impl Diagnostic for …` out of the sources and fails in both
directions — an unregistered impl, or a downcast to a type no impl defines. A
missing arm here *is* the incident this architecture was built to fix: a
`Diagnostic` the walker cannot see renders as a bare `Error:` line.

## Effective-diagnostic selection

`select_effective_diagnostic` walks the chain **outer to inner**:

1. The first `Semantic` diagnostic **wins and stops**.
2. If the chain holds only `Transparent` wrappers (and lower-layer `BlockError`
   causes), the **deepest** candidate wins.
3. Nothing renderable → `None`, and the caller falls back to unstructured output.

### The role contract

`DiagnosticRole` is **data**, never inferred from an enum name or `Display` text:

- **`Semantic`** — this boundary deliberately classifies the operation and owns
  its facets. The default, because owning the classification is the norm and
  delegating is the deliberate act.
- **`Transparent`** — the wrapper delegates **both** facets *and* rendering to its
  cause, so it has no identity of its own. Selection continues through it.

The distinction that trips people: owning the identity does not mean rendering
*locally*. `CompositionError::ShellExpansionFailed` builds its `status_block`
from its cause's block while owning `composition.shell_expansion` — it is
`Semantic`. A wrapper carrying a typed Darkmatter cause is **always** `Semantic`
under Option A, because a Darkmatter cause supplies no facets, so delegating to
it would leave the failure unclassified.

> **Hazard.** A `Semantic` wrapper over a rich Darkmatter cause **must** delegate
> `status_block` to that cause. It wins selection now, and a `status_block` that
> falls through to the flat catch-all replaces Darkmatter's path/line/excerpt
> block with one line of `Display` text. The L2 capture suites are the detectors.

### `diagnostic_source` vs `Error::source`

The two transparent wrappers hold `inner: Box<CompositionError>` with **no
`#[source]`** — promoting it would make `color_eyre`'s cause-chain fallback print
the same `Display` text twice. So `Error::source()` returns `None` and the walk
would stop *at* the wrapper. `Diagnostic::diagnostic_source()` defaults to
`Error::source` and those two override it. Use it when a wrapper's meaningful
cause is not a `thiserror` source.

### Traversal guards

The walk terminates on **repeated error-object identity** and at
`MAX_SELECTION_DEPTH` (64 — far above any real chain; the deepest today is ~6).
Both guards **keep the best candidate already selected**: a malformed third-party
`source()` still reports the best cause seen before the chain went wrong. Identity
is the whole wide pointer (address *and* vtable), because a `#[from]` payload can
share its parent's address and treating that as a revisit would truncate a healthy
chain.

## Findings: one record for a report

An error is one failure that stops something. A **finding** is one coded
record that can describe a failure, warning, or informational result. The
`--dry-run` check and sequence preflight collect many findings; real
`compose`, `inline-compose`, and `sequence` runs show the same records for
their document failures and warnings. Claudine does not
have its own type for findings. It pushes Darkmatter's
`darkmatter::findings::Diagnostic` into a `FindingSink`, grouped under a
subject (the root document, or a task by its place in the graph), and
renders the finished `FindingReport`. The same record reaches
`md --output json`, DMLS, and Claudine's `--json` envelope; its fields are
documented in [Darkmatter's data contracts](darkmatter/docs/cli/data-contracts.md).

Undefined-property and member warnings additionally retain Darkmatter's shared
classified occurrence. Library callers read it with `ComposeWarning::user_event()`
or the projected record's `user_event()`; repeated projections share the same
observation time and prepared message. A denied warning remains severity `warn`
in this view, including when carried into the lifecycle failure adapter. The
existing JSON envelope and lifecycle `err.*` fields retain their legacy codes.

Document validation also retains the typed source of a supplied value.
`LayeredOverrides::apply_to` passes `Supplier` metadata into Darkmatter:
command-line and runtime setters use `SupplySite::Setter`, while task,
proxy, and retry `with:` values use `SupplySite::With`. A schema event reports
this as `detail.via` and keeps a supplier's proven location. `Supplier::with_origin`
separately retains `caller` for command-line setters and `author` for runtime
setters and authored `with:` inputs; it does not borrow
the line of the value the override replaced. The legacy report and lifecycle
selection remain unchanged. See [classified document records](darkmatter/docs/errors/user-events.md)
for schema, reference, list, and data evidence.

Execution diagnostics also carry a classified occurrence alongside the legacy
snapshot. `CompositionError::user_event_occurrence()` preserves the selected
document finding; `diagnostics::user_events` projects typed provider and harness
failures. A dropped optional input keeps its validation problem and reports
`consequence: dropped`, with warning severity even when policy stops the run.
Compatibility detail that a wrapper retains is available as structured
`detail.context`; common authored fields such as `property` and `file` remain
directly accessible.

`ObservedSignal::user_event()` returns the event captured when the provider
signal arrived. Clones and the final failure use the same occurrence. A short
throttle is `agent/rate-limited`, an account window is `agent/plan-capped`
(optionally `5-hour` or `weekly`), and typed billing exhaustion is
`agent/out-of-credit`. Generic network and permission failures retain unknown
causes or operations rather than guessing from error prose. These projections
leave public diagnostic codes, report fields, stream routes, and lifecycle
execution unchanged until the coordinated public switch.

A live sequence task delivers ordinary composition warnings once, after its
actual preparation and before provider dispatch. For example, a task body
`Hello {{ nmae }}` reports the missing property and still launches its provider.
The earlier validation probe does not deliver a duplicate warning. `--silent`
suppresses these warnings on compose, inline-compose, and sequence routes;
dry-run checks retain their existing warning verdict and do not launch providers.

Who supplies a finding's code follows who owns the fact:

| Fact | Code namespace | Examples |
|------|----------------|----------|
| true of a document whatever agent runs it | `dm.*`, from Darkmatter's catalog | `dm.reference.missing_document`, `dm.schema.removed_key`, `dm.compose.empty_body`, `dm.check.not_checked` |
| needs the task tree, a provider, or the lifecycle | `composition.*`, from Claudine's registry | `composition.provider_unresolved`, `composition.selection_key_as_data`, `composition.no_executable`, `composition.model_required`, `composition.inline_interactive_unsupported`, `composition.interactive_timeout_conflict`, `composition.provider_tail_mismatch`, `composition.shell_approval`, `composition.missing_properties` |
| an error no projector classifies | `internal.bug` | a defect in Claudine, never in the document |

A finding's code is a **report code**, not an `err.code`. A lifecycle
`when:` clause never sees findings; it sees the one typed error the run
returns, described next. Each finding follows the
[message standard](darkmatter/docs/errors/message-standard.md): what failed in
the author's terms, where, the cause that actually applies, and a hint.
Context such as the task travels as a trail frame
(`{ "kind": "host", "host": "task", "label": "find", "property": "sequence[0].agent" }`),
never as text glued onto the message.

### Shared projection and terminal delivery

`claudine::composition::report_diagnostics` owns the reusable mapping.
`failure_diagnostics` follows presentation wrappers and reuses Darkmatter's
specific records when its typed cause explains the failure. The warning
helpers map composition warnings, invalid triggers, and optional values the
schema rejected and the run dropped. The caller supplies retained source
positions, supplied-value origin, and task context through `ReportContext`;
it still chooses which checks run, which records to keep, and their order.
Mapping does not select lifecycle errors or perform source reads.
When preparation has a loaded source, it captures excerpts through
`CompositionError::enrich_supplied_frontmatter_from_source` so each retained
line keeps its document identity and primary property location. A parent
cannot relabel a child's excerpt. If an outer wrapper holds the parent's
text while the typed failure names the child, the mapper leaves that
parent excerpt out. Terminal delivery preserves the legacy
nearby-file suggestions by listing the failed reference's siblings; these
suggestions are display evidence and do not alter the published data records.

The CLI draws each record with Darkmatter's `DiagnosticEntry`, using stderr's
width, color, and hyperlink capabilities. The rectangle and bar share the
record's severity color. Plain output keeps the same layout. An excerpt is
one authored source line retained when its location was proved, plus a caret
only when its column is known. Supplied values and transformed positions do
not borrow an excerpt from the document. Excerpts are display metadata, kept
out of JSON, finding identity, and deduplication.

For example, a wrapped expression failure can produce this terminal entry:

```text
■ Error (dm.expression.parse_failure)
┃ interpolation of `upper(name` failed: parse error: Expected ')', found
┃ '<EOF>' at position 10
┃
┃ doc.md:5:7
┃ 5 │ Hello {{ upper(name }}.
┃   │       ^
┃
┃ hint: review the expression and the values it references
```

The report code does not introduce a new lifecycle selector. A handler for a
missing model continues to match the existing typed code, for example:

```yaml
failure:
  - when: "err.code == 'composition.model_required'"
    then:
      - info: "Choose a model before retrying this task."
```

A document failure caught before `failure` or `finalize` is rendered there,
then marked as already emitted; the outer renderer suppresses the duplicate
while the original typed cause remains available to handlers and snapshots.
Previously emitted warnings retain their order and appear once. A dry run's
human report remains on stderr and its previews on stdout; `--dry-run --json`
keeps its existing envelope on stdout and empty stderr.

Usage errors, application configuration, provider runtime failures, provider
model requirements, interactive-session restrictions, approval prompts,
progress, and lifecycle-authored output retain their existing rendering. An unreadable prompt is a document failure, even without a source
position; a provider runtime failure does not become one merely by naming a
prompt. Standalone provider wrappers keep their legacy blocks.

## A preflight report around a typed error

When a real `claudine sequence` run stops before its first task, the error it
returns is the one the run has always returned at that point: the first
failure in preflight order. On top of that, the run reports every other
problem it can prove at the same point, so you can fix them all in one edit.
`CompositionError::CheckFailed { report, cause }` carries both:

- `cause` is the typed error, chosen exactly as before. Every `err.*` field a
  lifecycle `when:` clause or a persisted record reads (`code`, `category`,
  `disposition`, `origin`, `detail`, `msg`, `severity`, `variant`, and the
  one-level `err.cause`) comes from the diagnostic the selector would pick for
  `cause` alone. The wrapper adds no code, and `diagnostic_source` continues
  *below* that diagnostic, so it never appears a second time as its own
  `err.cause`.
- `report` is a `darkmatter::findings::FindingReport`: the passive check of
  `--dry-run`, taken in the state the run stopped in (the caller's values plus
  every runtime write, the root's `initialize` included), with only its errors
  and warnings kept.

The wrapper is `Semantic`, so it wins selection, and its identity is its
cause's. The CLI prints the report once at its delivery boundary, in place
of the cause's error block, and names the failure that
stopped the run on the last line, unless an entry already states it (the
cause's own message, alone or after a wrapper's `…: ` prefix). Any other
surface renders the cause's block.

```text
Sequence preflight found 2 errors and 0 warnings; no task ran

task one (sequence[0])
  ■ Error (composition.missing_properties)
  ┃ `topic` (string) is required and has no value; a non-interactive run fails
  ┃ here
  ┃
  ┃ needs.md
  ┃
  ┃ hint: add `topic` to the task's `with:`, or pass `topic=<value>` after the
  ┃ file

task two (sequence[1])
  ■ Error (dm.reference.missing_document)
  ┃ the prompt file does not exist
  ┃
  ┃ prompt: ./missing.md
  ┃ resolved to missing.md (relative to seq.yaml)
  ┃ failure: no-match
  ┃
  ┃ seq.yaml:7:13
  ┃
  ┃ hint: create missing.md before a real run, or correct the `prompt:`
  ┃ reference

The run stopped at: <the message of the error the run returned>
```

The first entry need not be the failure: here a dry run groups task one's
missing input first, but a real run meets task two's missing file in graph
loading, before it collects inputs, and `err.code` is the file's.

A run whose passive check finds nothing, or whose error is not a typed
`CompositionError`, returns its error unwrapped. The ordinary delivery path
then shows document findings as entries and other failures in their existing
format.

## Sequence errors: authored sites and typed causes

Every `CompositionError::Sequence…` variant says where the author wrote the
problem. It carries a `site: Box<SequenceSite>` (`lib/src/composition/error/site.rs`),
unless it already has `source_path` and `property` fields:

| Field | Holds | Example |
|-------|-------|---------|
| `file` | the file that wrote the construct | `prompts/seq.md` |
| `property` | the authored property path, zero-based as written | `sequence[1].prompt` |
| `task` | the task's `name`, else its generated label | `review` |

A part nobody knows stays `None` and is not rendered; a site never guesses a
file or a line. A layer deep in loading often raises the error before it knows
its file, so it raises an unlocated site and the first caller that knows the
location fills it in with `CompositionError::locate_sequence`. The innermost
location wins: a caller never overwrites what a lower layer proved.

The library retains each variant's `BlockError` implementation in
`render/sequence.rs` for legacy callers and typed diagnostic selection. The
three document commands project it into report records instead. A real
sequence stopped at preflight shows those records under their task headings;
a failure later in a task uses the same entry renderer.

- **What** names the construct the author wrote (`prompt file`, `task file`,
  `sequence file`), taken from `ExecutableField::noun`, never "external
  sequence file".
- **Why** is the cause the code established. Loading a referenced file has
  three variants, so a message never lists causes it has not proven:
  `SequenceReferenceResolution` (the reference matched no file; an unresolved
  reference also lists the candidates it tried), `SequenceSourceRead` (the file
  exists but could not be read), and `SequenceSourceParse` (it was read but
  did not parse, with the stage that failed: frontmatter, YAML, YAML
  conversion, JSON5, a repeated key, or a JSON line).
- **Fix** is one hint for that cause; an unknown task field gets the near
  miss (`Did you mean when? Rename whem.`) or, near nothing, the field list.
- Prose counts steps from one ("step 2", "sequence item 5 is null"); the
  property path keeps the zero-based index the file uses.

The facets do not change with the wording: these variants keep the code,
category, disposition, and origin they had, so an author who matches
`err.code` sees the same failure (`cli/tests/l1/sequence_error_blocks.rs`
pins each legacy block, its JSON projection, and its identity). A report
record carries the same hint and the site's file as its source.

## The snapshot boundary

Concrete Rust error values never cross a process, wire, or persistence boundary.
At the last in-process boundary the selected diagnostic projects **once** into a
`DiagnosticSnapshot`, and every downstream consumer reads that shape.

Two rules make it survive version skew in both directions:

- **Facets are owned strings**, not the closed in-process enums. A newer producer
  may know a code an older consumer's enum cannot name; the older consumer must
  still read, store, and forward it. Re-narrowing to an enum is the *consumer's*
  choice, made where an unknown value can be handled — never a deserialization
  failure.
- **`detail` is an opaque value.** The catalog evolves additively, so a field
  added after a consumer shipped round-trips through it untouched.

`message` (and `cause.message`) is the diagnostic's complete text, normalized
to one escape-free line and never shortened; a channel with a size limit fits
it at delivery.

`cause` is a **one-level** projection: `DiagnosticCause` carries no cause of its
own, so `cause.cause` is unrepresentable in v1 rather than merely undocumented.
Widening to recursion later is additive if it is ever ratified.

`schema_version` moves only for a **non-additive** change (a removed or re-typed
field). A new facet value, detail key, or code is additive by construction,
because both sides already tolerate values they do not know.

### Who owns what

The snapshot is plain data, so Darkmatter owns it: `DiagnosticSnapshot`,
`DiagnosticCause`, and the `err`/`timing` values built on them
(`LifecycleErrorInfo`, `LifecycleTiming`) live in `darkmatter::lifecycle` and
are re-exported at their Claudine paths. Everything that reads Claudine's
catalog stays in Claudine as extension traits, so call sites keep their syntax
once the trait is imported:

```rust
use claudine::composition::{CompositionError, LifecycleErrorInfo, LifecycleErrorInfoExt};
use claudine::diagnostics::{DiagnosticSnapshot, DiagnosticSnapshotExt};

let err = CompositionError::FileNotFound("missing.md".to_string());
let snapshot = DiagnosticSnapshot::from_diagnostic(&err);
let info = LifecycleErrorInfo::from_composition_error(&err);
assert_eq!(info.snapshot.as_deref(), Some(&snapshot));
```

Darkmatter's own constructors take the catalog as a `DiagnosticCatalog`
service; Claudine passes `ClaudineDiagnostics`, whose selection is
`select_effective_diagnostic`. The frontmatter excerpt rides on the snapshot as
an opaque, never-serialized `SourceExcerpt`, which Claudine's
`FrontmatterExcerpt` renders.

### Projecting from an erased boundary

A boundary that holds a `color_eyre::eyre::Report` rather than a concrete type is
**not** a boundary that lost its provenance. `Report` cannot be a `#[source]`
(it does not implement `std::error::Error`), but it *boxes* its source rather
than discarding it, so the typed diagnostic is still reachable by downcast.

`DiagnosticSnapshot::select(report.as_ref())` (with `DiagnosticSnapshotExt`
in scope) is the seam: it runs the same
`select_effective_diagnostic` walk the CLI renders through and returns the
projection, or `None` when the chain genuinely only ever held prose. A record at
such a boundary stores that projection **beside** its existing prose field —
never instead of it, because the prose is often load-bearing (`SequenceStepResult.error`
is compared against the `interrupted by SIGINT` sentinel to select exit code 130).

Storing the snapshot as data, rather than attaching a restored diagnostic as a
`#[source]`, is deliberate: a source field would change what
`next_registered_cause` finds and therefore make `err.cause.*` appear where it
was previously absent — an authored-matching-surface change §D10 reserves for a
versioned migration. It would also publish a `Box<RegisteredDiagnostic>` to the
chain, which the boxed-diagnostic guard exists to reject.

### Coming back the other way

Some snapshots are taken *early* and acted on much later. `CompositionPrepContext`
projects the launch-detection failure at prep time because the prep record is
`Clone` and a concrete error is not; `--repo` decides whether that failure is
fatal several stages further on. At that point the snapshot has to become an
error again, and lifting `snapshot.message` into an `eyre!` string is a **second
erasure** — at the one boundary that still held the code, category, disposition,
origin, detail, and cause.

`RestoredDiagnostic` is what such a boundary returns instead. Its facets are read
from the catalog row for the snapshot's `code`, so the failure re-enters
`select_effective_diagnostic` and renders a `StatusBlock` with the identity it
was projected with. Restoration is a fixed point: projecting a `RestoredDiagnostic`
yields the snapshot it was built from, cause included.

Two rules go with it:

- **Framing goes on `with_context`, not into the message.** "`--repo` requires
  startup repo detection" is context the snapshot cannot know; it prefixes the
  human message and leaves every facet untouched. Framing that deserves its own
  classification deserves its own typed error, not a restored one.
- **An unknown code degrades, it does not fail.** `Diagnostic::code` returns
  `&'static str`, so a code this build's catalog cannot name falls back to
  `internal.bug` while `detail` and `message` carry through. In-process
  restoration cannot reach that path; it exists so the seam is total.

### Evolving the machine surface

Every field added to the snapshot and to `err.*` is **intentionally additive**,
and that is the whole compatibility strategy:

- **Adding** a code, a detail key, a facet value, or a snapshot field is
  non-breaking. An older consumer round-trips what it does not recognize; an
  existing `when:` clause keeps matching.
- **Removing or renaming** one is breaking — it silently kills author `when:`
  clauses that match it — and is **out of scope** for any change that is not
  explicitly a versioned migration. `base_dir` and `fallback_dir` are retained
  as compatibility projections for exactly this reason, even though `candidates`
  supersedes them.

A field that exists but is not yet knowable is `null`, not absent. That is what
lets a producer declare the full shape before a resolver can fill it, which is
how `composition.invalid_file_reference` reserves its file-resolution fields
today.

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
   (`Report::from(*error)`).
3. **A registered code always projects a catalog-shaped `detail` object.** Seed
   from `null_detail_for(code)` so every declared key is a *present* key, then
   overwrite what you can populate. An unavailable optional is `null`; a
   top-level `null` detail is a defect.
4. **Never invent a field you cannot source.** A field the current resolver
   cannot supply is `null` — not parsed out of `Display`, not back-derived from a
   neighbouring facet. See the `failure` field below for the worked example.
5. **One code per authoring mistake, not per surface.** `InvalidFileReference`
   owns `composition.invalid_file_reference` for proxying, expressions, schemas,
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
   | `SequenceTaskPromptLaunch` | the `prompt:` task that could not launch | snapshot |
   | `LoopIterationFailed` | the loop pass whose pre-spawn wiring failed | snapshot |
   | `LifecyclePrepFailed` | the `prep` call whose target failed | snapshot |
   | `PreFlightShellAuditFailed` | the pre-flight shell audit | `HarnessError` |
   | `SequenceTaskTimeoutInvalid` | the task whose `timeout:` is not a duration | `HarnessError` |
   | `LoopEvaluationFailed` | the `loop:` key and pass that failed | `CompositionError` |
   | `SequenceShellFailed` | the `$( … )` task list whose command approval refused | `CompositionError` (`ShellCommandDenied` or `ShellApprovalUnavailable`) |

   When the cause's code is registered and is not `composition.failed`, the
   wrapper's `code`, `detail`, category, disposition, and origin are the
   cause's, and only its message adds the location, so
   `when: "err.code == 'composition.model_required'"` matches a task with no
   model, or a `prep` target with none, exactly as it matches `compose`. A
   held cause is not reported again as the wrapper's own `err.cause`. With no
   cause, or one whose code is unregistered or the catch-all, the wrapper
   stays `composition.failed`. `carried_identity` in
   `claudine/lib/src/composition/error/render/mod.rs` is the one place that
   lists them.

### Reasons a new code is (and is not) justified

`composition.shell_approval` is the worked example both ways. The approval family
— a user declining, a blacklist hit, a missing handler, `--dry-run` — earns one
code because every reason resolves the same way (change the document or the
approval configuration), which keeps the disposition stable while
`err.detail.reason` discriminates.

`CompositionError::PreFlightFailed` keeps the `composition.failed` catch-all,
because it is **prose** covering unrelated failures. Giving it the approval code
would mean parsing its own `Display` to discover which failure it is — the exact
defect this architecture removes. The fix for a prose error that deserves a code
is to *type it*, not to code the prose.

## Catalog additions

Every row of the code catalog (`claudine/lib/src/diagnostics/registry/codes.rs`)
is also published to the editor: the lifecycle artifact's `errors` lists each
code with its `detail` field names, so DMLS completes the code in
`when: "err.code == '…'"`, flags a code that is not in the catalog, and checks
`err.detail.<field>` under a guard that proves the code. Adding a code or a
detail field therefore changes the artifact: run `just shipped-schemas` from
the repository root, or `host_catalog.rs`'s freshness test fails. See
[Host Lifecycle Artifacts → Error codes in a handler](darkmatter/docs/topics/lifecycle/host-artifact.md#error-codes-in-a-handler).

`composition.cancelled` describes a running group leg stopped by a sibling's
failure. Its detail contains `group`, `leg`, and the original structured failure
under `cause`. It is unrecoverable within that run and has warning severity;
the originating failure remains the group's primary error. Ctrl-C retains
`provider.interrupted`. Cancellation cleanup exposes this cause through `err`,
and cleanup failures do not replace it.

The `composition.invalid_file_reference` payload was extended additively. The
original five fields keep their names, order, and values:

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
`composition.invalid_file_reference` through two arms.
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
column, or the caller), and `CompositionError::launch_remedy` as its hint,
the same hint the dry run's row carries. A new refusal on that path joins
that renderer rather than the allowlist:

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
(`CompositionError::launch_block_in_task`):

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
