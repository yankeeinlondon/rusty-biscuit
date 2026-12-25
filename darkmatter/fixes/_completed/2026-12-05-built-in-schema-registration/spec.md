---
kind: fix
created: 2026-12-05
status: finalized-spec
area: darkmatter
owner: Ken Snyder <ken@ken.net>
needs-rulings: false
reviewed: true
reviewed-by: codex/gpt-6.1-sol
reviewed-on: 2026-12-05
review-iterations: 2
implemented: true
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
depends-on:
    - 2026-12-05-event-templates-own-their-messages
related:
    - 2026-11-22-host-registration-v2
    - 2026-11-22-current-pid
    - 2026-12-05-event-templates-own-their-messages
ready: true
human-review: false
open-rulings: []
implemented-by: claude/opus
---

# Register Darkmatter's built-in schemas and type lifecycle errors

Darkmatter ships its global catalog and schema libraries from `darkmatter/schemas/`.
That directory is also a package-area schema root, where contributors put schemas
discovered for documents in this checkout. Claudine already separates its shipped
inputs in `claudine/registration/` from its repository-local schemas. It also
declares each expression global in a `kind: namespace-schema` file. Darkmatter's
built-in globals still use one `kind: schema` catalog.

Apply both conventions to Darkmatter. A contributor editing the built-in `ctx`
namespace opens `darkmatter/registration/ctx.yaml`. A contributor adding a
schema trigger for Darkmatter's repository documents puts it in `darkmatter/schemas/`.
An installed `md` or DMLS, the Markdown language server, gets the built-ins from
its compiled sources and generated, prepared schema artifact in any repository
or outside a checkout. A namespace groups expression values under a name such
as `ctx`; a host is a program, such as Claudine, that supplies its own document
and lifecycle behavior through Darkmatter.

Give the `err` namespace enough structure for authors to write lifecycle handlers
against it. Its common fields identify and describe the event. Its detail fields
have a contract specific to the event's code, and an immediate cause has its own
code and detail contract.

This change has two independently reviewable parts: relocating the shipped
sources, and completing the lifecycle error contracts. The source relocation
preserves document validation, defaults, namespace availability, and schema
discovery precedence. Error typing deliberately becomes more precise; it does
not rename codes, alter failure routing, or change the stored diagnostic format.
Both parts start only after `2026-12-05-event-templates-own-their-messages` is
implemented (ruling 2). That fix edits the shipped event partials this one
moves, and rewrites the template `detail` declarations this one types.

## Source layout

| Path | Purpose |
| --- | --- |
| `darkmatter/registration/{fm,ctx,current,env,err,timing}.yaml` | One `kind: namespace-schema` file per built-in global, replacing `darkmatter/schemas/darkmatter.yaml` |
| `darkmatter/registration/{darkmatter-config,darkmatter-host,list}.yaml` | Shipped configuration, host manifest, and list document definitions, using their existing document kinds |
| `darkmatter/registration/partials/` | Shipped type libraries, expression and mutation catalogs, and file-backed examples |
| `darkmatter/schemas/user-event-template.trigger.yaml` | Repository-local trigger for authoring `darkmatter/user-events/**/event.md` |

Move the shipped sources and update their embedded virtual paths
to match the checkout. Keep reusable types in their libraries so callers can still
import them by `Name@darkmatter:<stem>`. The `config` and `host` stems continue to
resolve to their shipped definitions. Content Policy supplies its own editor
schema at `content-policy/schemas/content-policy.yaml`.

The inventory includes callable catalogs and their file-backed examples even
where they are compiled separately from the general schema table. Preserve
those separate roles: moving `list.yaml` does not make it a named-type import
source, and namespace files do not become document `$schema` targets or named-type
libraries. Remove the old aggregate `darkmatter.yaml`; do not keep a discovered
copy or compatibility trigger in `schemas/`. Existing explicit references to
moved checkout files must be updated. The public `@darkmatter:` stems keep
working without a checkout and never fall back to disk or network.

The repository-local trigger keeps its existing matcher and imports its payload
by `$extends: user_event_template@darkmatter:user-event-template`. This lets the
same trigger use the embedded payload in `md schema validate` and DMLS while the
trigger itself is found by ordinary package-area schema discovery. The normal
schema roots and their precedence follow the existing
[schema discovery rules](darkmatter/docs/topics/schemas/definition.md#schema-roots).

## Namespace declarations and loading

Use the existing [namespace schema format](simplified-schema/docs/topics/language/schema-documents.md#kind-namespace-schema).
For example, `darkmatter/registration/current.yaml` declares the built-in root
with the shared context type.

```yaml
kind: namespace-schema
namespace: current
description: The context, materialized when an event first reads it.
$schema:
    $extends: context@./partials/context-variables.yaml
```

Both `ctx` and `current` use that shared type. `fm`, `err`, and `timing` use
their corresponding types in `partials/`. The `env` declaration must retain
open-object behavior for arbitrary keys and provide no fixed member list.
Carry forward global descriptions, property types, constraints, and defaults.

Declare `env` with `$schema: {}`: an open object with no named members.
Do not write `$schema: object`, which the namespace format refuses, or close
the empty mapping. Adjust Darkmatter's open-object catalog requirement to admit
this shape while retaining the nonempty-object requirement for the other five
roots. Arbitrary `env` keys remain permitted without fabricated completion
candidates or a new restriction on their value types.

- Prepare the embedded files with the shared namespace envelope and object-payload
  resolution rules. Resolve their imports from the embedded source inventory and
  keep the authored file and declaration locations for diagnostics and navigation.
  Use the same passive preparation as whole-YAML validation; only the catalog's
  ownership checks differ between built-ins and host declarations. Check every
  local `types` declaration, including unused ones, as host registration does.
- Assemble the six declarations in the existing catalog order. The built-in
  catalog checks for missing, duplicate, and unexpected names and requires
  `current` and `ctx` to have equal base shapes. Built-in declarations use the
  ordinary declaration mode. A malformed compiled source is reported during
  artifact generation with its file and, when available, its declaration position.
- Keep the distinction between a built-in declaration and a host extension at
  catalog admission. Host registrations still refuse Darkmatter's reserved global
  names, except that `namespace: current` with `extend: true` can add new members.
  Claudine's `current.yaml` exercises that rule. Namespace files continue to be
  catalog inputs. Ordinary document `$schema` targets and named-type imports use
  their existing rules.
- Use the namespace sources for both artifact generation and fallback preparation.
  Derive the runtime Markdown baseline and its definition-free library view from
  the resolved `fm` namespace. Keep the prepared artifact as the normal read path.
  Validation of caller-supplied baseline files continues through the existing
  custom baseline API. Internal fixtures that exercise the older catalog reader
  can supply their own catalog text.
- Update DMLS source links and editor locations to follow the moved declarations.
  In a matching checkout, navigation to a member inherited from a type library
  should reach that member in the moved library. Host-added `current` members
  should still lead to the host's declaration.

The built-in inventory stays part of Darkmatter's binary. A user's `register`
entries remain the way to install separate host bundles, including Claudine's.

**Reader's note:** `registration/` names the shipped source directory, not a
new installed host. Do not require an `md` manifest, a user configuration entry,
or a scan of that directory to load built-ins. Share namespace parsing and
resolution with host registration without relaxing its reserved-name checks.
The standalone aggregate-catalog reader remains available to its existing
library callers; removing Darkmatter's aggregate source is not removal of that
API. Keep custom baseline preparation independent of the built-in inventory.

## Lifecycle error fields

### Public records and code selection

Every fact an author needs to identify an event, choose a response, or carry
it out must be available as a typed field on `err` or `err.cause`. The schema
must declare the value type, possible values for a finite domain, nested
member and list element types, and whether the field can be absent or `null`.
Producers must expose the facts a handler needs in those fields. The event's
`title` and `message` are display strings. Authors can display them and use
the structured fields to make decisions.

The current `error.yaml` already declares classification codes and facet enums,
but leaves `subtype` and `kind` as strings and `detail` as an open object.
The classified event record exposes
`code`, `type`, `subtype`, and optional `kind`. For `agent/plan-capped/weekly`,
those values are `agent/plan-capped/weekly`, `agent`, `plan-capped`, and `weekly`.
Two-segment codes omit `kind`. Use these public field names in the schema,
completion, and examples. Historical `category` and `variant` fields are not
public aliases to restore.

`err.cause`, when present, is the immediate underlying error or diagnostic.
A handler can read shared fields such as `err.cause.code`, `err.cause.message`,
and `err.cause.location`. Its exact code determines which detail fields are
available and what types they have. For example, `shell/failed` exposes an
optional integer at `err.cause.detail.exit_code`. The cause stops after one
event. Authors use the same field names and code guards for the cause as for
the outer error.

The following table describes classified events. Historical cancellation
records and external hosts follow the compatibility rules below.

| Field | Schema contract |
| --- | --- |
| `code` | Enum of codes reachable on the selected host's declared surface. Preserve the open fallback when an external host publishes no code inventory. |
| `type`, `subtype`, `kind` | For classified records, enum values generated from the reachable registered classifications. The code fixes its own segment values. `kind` is present only for a three-segment classification. Do not derive segments from an arbitrary external code. |
| `disposition` | `transient`, `throttled`, `correctable`, `needs_input`, `unrecoverable` |
| `origin` | `author`, `caller`, `provider`, `environment`, `internal` |
| `severity` | `error`, `warn`, `info`, `debug` |
| `app` | `md`, `claudine`, `dmls`: the tool reporting the event, added by the event-templates fix |
| `detail` | Closed object for the selected code, with its declared field types, required fields, and nested structure. |
| `cause` | Optional immediate diagnostic, with typed common fields and a closed `detail` schema selected by its own exact `code`. |

Generate classification segments from Darkmatter's
[Classification](darkmatter/lib/src/user_events/classification.rs), which
defines the registered classification tree, then select codes using the host's
active inventory. Do not offer every planned classification as a raisable code.
For Darkmatter and Claudine codes, take active membership from the existing
active-classification list and the producer index that the event-templates fix
adds (stable producer IDs, their active exact codes, and supplied detail paths);
do not keep a second list of active codes.
Keep facet enums in sync with the serialized values of Darkmatter's
[EventDisposition, EventOrigin, and EventSeverity](darkmatter/lib/src/user_events/record.rs),
which describe recovery, responsibility, and seriousness. Share these definitions
between outer event and cause. Every finite domain above is enforced as an enum
or a literal in a narrowed shape, while each producer retains its permitted
severity override.

For a finished classified record, `code`, `type`, `subtype`, `severity`, `app`,
`at`, `title`, `message`, `trail`, `related`, and `detail` are required, and
`app` is also required on an immediate cause. Empty trail
and related lists remain present. `origin` and `disposition` occur together;
both are required for errors and warnings and optional as a pair for info and
debug events. `kind`, `retry_at`, `location`, and `cause` follow the serializer's
presence rules. Omitted optional common fields are not serialized as `null`.
Keep the existing typed location and trail variants, including positive
one-based source positions and string-or-integer iteration labels. The
captured anchors and source excerpts that the event-templates fix adds are
display data, not record fields; `err` exposes no type for them.

Code membership alone does not prove a payload valid. The selected contract
also checks classification segments, required members, facet pairing, nested
types, and explicit nulls. Use strict validation of captured facts, with no
automatic value conversion, defaults, file reads, or expression evaluation. SimplifiedSchema's
`required` means presence, and an optional declaration ordinarily accepts a
missing or null value. Preserve the event validator's additional null checks:
an omitted optional fact is allowed, but an explicit null requires an explicit
nullable declaration. Do not change SimplifiedSchema's general null semantics
to implement an event-only rule.

### One detail contract per selected event

Use one common event envelope and resolve each classified occurrence's detail
from the prepared event catalog. The closed `$schema.detail` object of the
selected event template is the contract for that code. Use the same contract
for validating event facts and for the schema presented to a handler or editor.
This gives the event and its cause the semantics of a union discriminated by
`code`. Every built-in code must have a usable field schema, including nested
objects, list element types, and which fields may be absent. A field name
alone, an open `object` for known members, or an unconstrained leaf does not
satisfy the contract for a fact the handler needs.
A field that deliberately carries arbitrary caller data may retain that data
contract; known recovery facts must not be hidden inside it.
An empty closed contract represents a code with no detail members. A missing
contract for an active built-in code fails artifact preparation.

Select contracts using the catalog's existing longest-prefix template rule.
Exact `err.code` equality stays exact: a parent code in an equality test is
not a prefix selector. A child using an inherited template uses that complete
template's detail contract. Verify every reachable active code, including those
without their own template file. A more specific template must preserve its
parent's field types, constraints, and presence rules. The event-templates
fix's two children of `lifecycle/not-allowed` (`/resume`, whose
`detail.changed` is a list of objects, and `/shell`) are the worked example:
each child has its own contract, `err.code == 'lifecycle/not-allowed'` does not
select them, and the parent stays raisable with its own contract.

The event-templates fix decides which facts each template declares; this fix
makes their types precise. Today many templates declare `exit_code: number`
although the producer supplies an integer. Tighten such declarations on the
migrated templates, where the producer's value type proves the narrower type,
and keep the template's own verifier and the handler contract reading the same
declaration.

### Host-specific and historical records

**Reader's note:** a host's code need not be a shared classification.
Claudine's existing `composition.cancelled` is routine cancellation context,
not a slash-separated classified event. It retains the public record currently
emitted by Darkmatter's
[LifecycleErrorInfo::to_value](darkmatter/lib/src/lifecycle/context.rs),
which supplies lifecycle expressions with their error value. Give that record
an explicit separate contract; do not invent `type`, `subtype`, `kind`, `at`,
or `title` values to force it into the classified envelope. Its code guard is
exact and does not establish a classification-family guard.

Its closed `detail` declares required `group` and `leg` strings and a required
`cause` containing the initiating public error record, as emitted by Darkmatter's
[CancellationCause::error_with](darkmatter/lib/src/lifecycle/cancellation.rs).
That method captures sibling failure context for cleanup handlers. Resolve
`detail.cause` against the same host's public error contracts, including its
own permitted immediate cause. Do not relocate it to `err.cause`, truncate the
captured initiating record, or expose internal snapshot fields. The one-level
limit on a classified event's `cause` still holds; it does not erase this
separately declared cancellation payload. The contract must also represent
nested cancellation context that the current producer can emit, using shared
type references rather than repeatedly expanding the record.

Published external registrations may provide field names alone or omit the
inventory. Preserve that compatibility and the existing host artifact format;
this fix does not require third-party hosts to publish full schemas. A known
field without a type may be shown by name, with hover help explaining that
typed checking is unavailable. Do not infer its children, treat it as an empty
closed object, invent classification segments, or report a type mismatch solely
because metadata is absent. Keep known-code validation when an inventory is
present and the existing open behavior when it is absent. Malformed metadata
continues to be refused by the registration reader.

The stricter authoring and live-event contracts do not replace the tolerant
saved diagnostic readers. Darkmatter's
[DiagnosticSnapshot](darkmatter/lib/src/lifecycle/envelope.rs) retains
string metadata and unknown detail fields so older readers can preserve newer
saved records. Apply selected-code checks at the live producer and authoring
boundaries, without narrowing this stored format or bumping its version for
the source relocation.

### Guarded editor and runtime checking

DMLS already tracks classification guards. Use those proofs for enum completion
and validation and for resolving detail members, including nested members and
their types. An exact code selects its own detail contract. A family guard
exposes the compatible fields shared by all matching codes. Apply outer and
cause guards independently. Preserve full nested definitions, union arms,
constraints, and nullability when comparing compatibility; a shared label such
as `object` or `number` is not enough to prove two declarations equivalent.
Different member shapes must not leak into one another's completions or call
checks. Reuse the shared passive expression type checker for DMLS and for
composition's preflight checks, which run before lifecycle actions; both must
reach the same verdict for the same handler. Today they do not: Darkmatter's
[lifecycle_call_checks](darkmatter/lib/src/lifecycle/validate.rs), behind
`reject_incompatible_calls` and so behind `md compose` and Claudine's
preparation, passes no event catalog, while DMLS passes its host's through
`lifecycle_call_checks_with_event_types`. Carry the selected host's prepared
contracts into the runtime check. Templates read `err.*` under the same
guarded narrowing (event-templates ruling 3), so they share this index too.
An unguarded read must not assume one code's detail contract, and an absent
cause must not become a fabricated record. An exact cause-code guard can prove
its presence for the guarded branch. Retain the existing conservative rules
for true conjunctions, then branches, and enclosing guards; this fix does not
add proofs from inequality or an else branch.

In this example the third conjunct checks an
optional integer field declared by `shell/failed`.

```yaml
failed:
    - when: "err.code == 'lifecycle/failed' && err.cause.code == 'shell/failed' && err.cause.detail.exit_code != null"
      then:
          - warn: "The command exited with {{ err.cause.detail.exit_code }}."
```

The `err` namespace should point to these shared declarations when it moves to
`darkmatter/registration/err.yaml`. The event-template fix named in `related`
covers which facts each event needs and how its message uses them; ruling 1
records its declaration-ownership decision. Bind handler types to the migrated
declarations it leaves, including facts kept for handlers through
`detail-usage` but not printed. Do not maintain a second hand-written list of
event detail types in DMLS.

## Preparation and reuse

The namespace format still requires one object mapping. Keep `err.yaml` as
the declaration of shared error members; do not introduce a root union or a
new namespace grammar to encode every event. A shared passive code-to-contract
index supplies the selected detail and correlated fields for live validation
and guarded expression checking. It also holds the separate historical
cancellation contract. Darkmatter's
[EventTypeCatalog](darkmatter/lib/src/user_events/inspection.rs), currently
used to look up event members for passive analysis, is the existing integration
point to extend. The host's reachable-code inventory controls selection for
both outer records and causes.

Keep preparation acyclic. The shared record types and classification inventory
must prepare without calling the finished event catalog or loading globals.
Event detail contracts prepare from the supplied declarations and shared types.
The global namespace catalog and the event-contract index can then be used
together by the selected host. Do not make resolving `error.yaml` initialize
the full event catalog while event templates resolve `user-event.yaml` through
the same shipped registry.

```mermaid
flowchart TD
    S[Embedded shared record and classification types] --> N[Six namespace declarations]
    S --> E[Passive event contract preparation]
    T[Event declarations] --> E
    N --> G[Built-in global catalog]
    G --> H[Selected host validation and expression checking]
    E --> H
```

Generation must prepare from compiled source text with the existing uncached
generation mode, even when the checked-in artifact is stale or malformed.
Use `darkmatter:globals` as the built-in catalog's logical artifact identity;
it is an inventory identity, not a file reference. Record the six actual
namespace paths as source identities instead of attributing them all to the
deleted aggregate file. Keep custom catalog identities and APIs unchanged.
Retain each declaration's source file and position so artifact reads and
fallback preparation produce the same editor links and diagnostics.

Increment the preparation revision for changed record semantics and update
the existing source inventory for every declaration consumed by preparation,
including event declarations if their prepared types are stored. Regenerate
dependent Claudine artifacts as part of the existing dependency chain. Reject
an artifact with stale identities or dependencies through the existing refusal
and embedded fallback mechanism; do not accept mixed old and new sections.

Prepare and share contracts once at the existing catalog or host-profile
lifetime. Select by code and inspect nested types lazily; do not build a full
copy of every event and cause combination per document, guard, or completion.
Passive checks never materialize `current`, read environment values, evaluate
templates, or perform host discovery. Preserve existing work-counter checks
for reuse. No performance spike or additional host measurements are required
for this source move and shared-type lookup change.

## Repository integration

Update compile-time includes, embedded import and alias tables, artifact identities,
catalog and user-event generators, fixtures, and the permission checker's default
schema path in `.github/ci/permission-inputs.json`. Regenerate the artifacts with
`just shipped-schemas` from the repository root, then run `just shipped-schemas --check`
in `simplified-schema/`, `darkmatter/`, and `claudine/`. The root recipe accepts
no `--check` argument. Run Darkmatter's `just user-event-catalog --check` after
event contract changes; regenerate its inventory and gallery through the existing
`--write` route when their inputs changed. The base revision's
permission checker may report the config comparison as unknown for the move itself
because it reads the old path at both revisions. Verify equal resolved permission
defaults before and after the move. The resulting checker input points at the new
path for later comparisons. Make that comparison with the committed bytes and
their respective source layouts; a newly valid input file alone is not evidence
that the trusted base checker resolved the moved candidate schema. An unknown
comparison for this move must remain visible in its report.

Update the Darkmatter schema and host registration guides, affected Claudine
references, and repo and caller skills that show the old layout. Explain the
`registration/` and `schemas/` roles consistently and show the namespace example.
Update the lifecycle error-handling docs and caller skills with a guarded
detail read and a cause example.
Update active references to moved files, including generated documentation. Existing
specifications and implementation logs record the layout at the time they were written.
Update the area's overview where it shows the layout. Publish affected caller skills with each
area's `just publish-skills` and inspect examples for accidental interpolation.

## Rulings

Decided by the author on 2026-12-05.

1. **Handler-facing facts are declared in the selected template.** This is
   the same decision as ruling 4 of `2026-12-05-event-templates-own-their-messages`,
   recorded here so this spec stands alone. Each template keeps one closed
   `$schema.detail`, which is the contract for runtime validation, editor
   completion, handlers, and machine reports alike. A declared field that the
   title and body do not print must appear in the template's `detail-usage`
   map naming its consumer, for example `detail-usage: {certain: lifecycle}`.
   A handler still reads `err.detail.certain` while the message only names
   the missing property. Separate event and display schemas were rejected as
   two declarations to keep in step; requiring every fact to be printed was
   rejected because it clutters messages or removes facts handlers rely on.
2. **This fix starts after event-templates is implemented.** Both parts, the
   source move and the error types, wait for
   `2026-12-05-event-templates-own-their-messages` (`depends-on`). That fix
   edits the event partials this one moves and rewrites the `detail`
   declarations this one types. Moving the files first was rejected because it
   would conflict with in-flight edits in the same branch and split this fix
   into two separate efforts. Tightening types first was rejected because the
   declarations are about to be replaced.

## Acceptance criteria

- Every built-in source formerly shipped from `darkmatter/schemas/` is represented
  in `darkmatter/registration/`. Only the six namespace files supply declarations
  for Darkmatter's globals. A scan of the package-area schema root finds the
  repository-local trigger and excludes the registration inventory.
- The six namespace files pass `md schema validate` and DMLS's namespace checks.
  Built-in catalog checks catch a missing, duplicate, unexpected, or invalid root.
  Checking an installed host still refuses a host declaration of a built-in root
  and admits Claudine's valid `current` extension. Cover the empty open `env`
  mapping and rejection of an empty object for a root requiring named members.
  An unused invalid local type is refused through the shared preparation path.
- Before-and-after comparisons prove equivalent `fm` validation and defaults,
  global availability, and resolved permission defaults. Cover arbitrary `env`
  keys, `ctx` and base `current` parity, and the combined Claudine `current`
  members. The refined error types reflect the serialized lifecycle record.
- Schema validation and DMLS accept registered classification and facet values
  and reject unknown values on a closed built-in surface. Check a two-segment
  code with `kind` absent and a three-segment code with its exact `kind`. An event record with a segment from
  another code fails validation. A registered code's detail contract rejects an
  undeclared field and a mistyped declared field. Check required and omitted
  fields, explicit null versus an omitted optional fact, nested objects and
  list elements, facet pairing, and a permitted severity override. An inactive
  planned code is not offered as an active code merely because it is classified.
  Inherited contracts use the longest-prefix template while guard equality
  remains exact, shown with `lifecycle/not-allowed` and its two children.
  `app` accepts only `md`, `claudine`, and `dmls`, on the event and its cause.
  `shell/failed` rejects `exit_code: 1.5`.
- For each built-in code, verify that its documented handling decisions and
  actions can be written using the typed fields the producer supplies. Check
  that the corresponding event and immediate-cause records validate against
  those declarations. A fact available only in display prose, or exposed
  without its value type, fails this check.
- In DMLS, prove that guards complete and check nested detail members according
  to the right event. Under the example guard, hovering on `exit_code` reports
  an integer and passing it to a function that requires an object produces a type
  diagnostic. Test the same outer code with different causes and make sure an
  outer guard alone cannot select the cause's detail. Case coverage includes an
  event without a cause, a host-specific code, and a detail field whose external
  registration supplies a name but leaves its type unavailable. Include two
  codes with equally named object fields but different nested members, and a
  family guard over them; no sibling-only member becomes proven. Composition
  preflight and DMLS agree on the handler's type errors.
- Claudine's `composition.cancelled` record and its initiating record under
  `detail.cause` pass their declared contracts through the real cancellation
  path, including a nested cancellation. No fabricated classification fields
  or extra public snapshot fields appear. Existing saved-diagnostic round-trip
  tests still preserve unknown facets and detail fields. External registrations
  with names-only or absent metadata keep their existing behavior without a
  manifest or lifecycle-artifact format change.
- The prepared artifact and embedded fallback yield equivalent results without a
  checkout. Shipped `@darkmatter:` references, the built-in `kind: list` contract,
  and the repository event-template trigger work through their normal entry points.
  Generation succeeds from current compiled sources when the old artifact is
  stale or malformed; old identities are refused at runtime. Existing reuse
  checks prove that repeated handler checks do not reprepare all event contracts.
- Verify editor navigation to moved built-in declarations and Claudine's extension
  with the checkout present, including namespace imports and `current`'s shared
  base members. Outside a matching checkout, use embedded provenance without
  linking to an unrelated same-named file. Located failures name the authored
  declaration rather than the deleted aggregate source.
- Run the affected areas' `just test` and `just lint` recipes, including passive
  shipped-source corpus checks, real `md` invocations, and DMLS protocol requests.
  Use the shared test toolkit and preserve normal macOS, Linux, native Windows,
  and WSL2 coverage. These parser and protocol checks belong in the normal unit
  and integration suite without opening or focusing a terminal or browser window;
  no new UI test tier or CI matrix is needed for this fix.