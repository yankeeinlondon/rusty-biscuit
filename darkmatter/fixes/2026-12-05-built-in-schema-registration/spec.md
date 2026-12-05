---
kind: fix
created: 2026-12-05
status: draft-spec
area: darkmatter
owner: Ken Snyder <ken@ken.net>
needs-rulings: false
reviewed: false
implemented: false
related:
    - 2026-11-22-host-registration-v2
    - 2026-11-22-current-pid
    - 2026-12-05-event-templates-own-their-messages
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
An installed `md` or DMLS gets the built-ins from its compiled sources and prepared
artifact in any repository or outside a checkout.

Give the `err` namespace enough structure for authors to write lifecycle handlers
against it. Its common fields identify and describe the event. Its detail fields
have a contract specific to the event's code, and an immediate cause has its own
code and detail contract.

## Source layout

| Path | Purpose |
| --- | --- |
| `darkmatter/registration/{fm,ctx,current,env,err,timing}.yaml` | One `kind: namespace-schema` file per built-in global, replacing `darkmatter/schemas/darkmatter.yaml` |
| `darkmatter/registration/{darkmatter-config,darkmatter-host,list}.yaml` | Shipped configuration, host manifest, and list document definitions, using their existing document kinds |
| `darkmatter/registration/partials/` | Shipped type libraries, expression and mutation catalogs, and file-backed examples |
| `darkmatter/schemas/user-event-template.trigger.yaml` | Repository-local trigger for authoring `darkmatter/user-events/**/event.md` |

Move the shipped sources with their contents and update their embedded virtual paths
to match the checkout. Keep reusable types in their libraries so callers can still
import them by `Name@darkmatter:<stem>`. The `config` and `host` stems continue to
resolve to their shipped definitions. Content Policy supplies its own editor
schema at `content-policy/schemas/content-policy.yaml`.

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

- Prepare the embedded files with the shared namespace envelope and object-payload
  resolution rules. Resolve their imports from the embedded source inventory and
  keep the authored file and declaration locations for diagnostics and navigation.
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

## Lifecycle error fields

Every fact an author needs to identify an event, choose a response, or carry
it out must be available as a typed field on `err` or `err.cause`. The schema
must declare the value type, possible values for a finite domain, nested
member and list element types, and whether the field can be absent or `null`.
Producers must expose the facts a handler needs in those fields. The event's
`title` and `message` are display strings. Authors can display them and use
the structured fields to make decisions.

The earlier `error.yaml` used `suggest(...)` for unfinished string domains,
including `category` and `variant`. The classified event record now exposes
`code`, `type`, `subtype`, and optional `kind`. For `agent/plan-capped/weekly`,
those values are `agent/plan-capped/weekly`, `agent`, `plan-capped`, and `weekly`.
Two-segment codes omit `kind`. Use these public field names in the schema,
completion, and examples.

`err.cause`, when present, is the immediate underlying error or diagnostic.
A handler can read shared fields such as `err.cause.code`, `err.cause.message`,
and `err.cause.location`. Its exact code determines which detail fields are
available and what types they have. For example, `shell/failed` exposes an
optional integer at `err.cause.detail.exit_code`. The cause stops after one
event. Authors use the same field names and code guards for the cause as for
the outer error.

| Field | Schema contract |
| --- | --- |
| `code` | Enum of codes registered for the selected host. Use the classification inventory for classified events and the host's declaration for a host-specific code. |
| `type`, `subtype`, `kind` | Enum values generated from the registered classification segments. A classified event's code fixes its own segment values. `kind` is present only for a three-segment classification. |
| `disposition` | `transient`, `throttled`, `correctable`, `needs_input`, `unrecoverable` |
| `origin` | `author`, `caller`, `provider`, `environment`, `internal` |
| `severity` | `error`, `warn`, `info`, `debug` |
| `detail` | Closed object for the selected code, with its declared field types, required fields, and nested structure. |
| `cause` | Optional immediate diagnostic, with typed common fields and a closed `detail` schema selected by its own exact `code`. |

Generate classification enums from `Classification` and keep the facet enums in
sync with the serialized values of `EventDisposition`, `EventOrigin`, and
`EventSeverity`. Share these definitions between the outer event and the cause
and preserve each field's runtime presence rules. Every finite domain above is
enforced as an enum or as a literal in a narrowed shape.

Use one common event envelope and resolve each classified occurrence's detail
from the prepared event catalog. The closed `$schema.detail` object of the
selected event template is the contract for that code. Use the same contract
for validating event facts and for the schema presented to a handler or editor.
This gives the event and its cause the semantics of a union discriminated by
`code`. Every built-in code must have a usable field schema, including nested
objects, list element types, and which fields may be absent. A field name
alone, an open `object` for known members, or an unconstrained leaf does not
satisfy the contract for a fact the handler needs.
An empty contract represents a code with no detail members. A missing contract
for an active built-in code fails artifact preparation. Claudine's built-in
`composition.cancelled` code defines `group` and `leg` as strings and `cause`
as the original error record under `detail`, as emitted by the cancellation
handler. Published external registrations may provide field names alone or omit
the inventory. An external registration with incomplete metadata can still supply
the common record fields. When a handler asks for a detail field with no declared
type, DMLS reports that typed checking is unavailable for that field. A field
name alone provides insufficient evidence to complete its children or validate
its use as a typed value.

DMLS already tracks classification guards. Use those proofs for enum completion
and validation and for resolving detail members, including nested members and
their types. An exact code selects its own detail contract. A family guard
exposes the compatible fields shared by all matching codes. Apply outer and
cause guards independently. In this example the third conjunct checks an
optional integer field declared by `shell/failed`.

```yaml
failed:
    - when: "err.code == 'lifecycle/failed' && err.cause.code == 'shell/failed' && err.cause.detail.exit_code != null"
      then:
          - warn: "The command exited with {{ err.cause.detail.exit_code }}."
```

The `err` namespace should point to these shared declarations when it moves to
`darkmatter/registration/err.yaml`. The event-template fix named in `related`
covers which facts each event needs and how its message uses them. This fix
uses those declarations as the source of handler-visible detail types.

## Repository integration

Update compile-time includes, embedded import and alias tables, artifact identities,
catalog and user-event generators, fixtures, and the permission checker's default
schema path in `.github/ci/permission-inputs.json`. Regenerate the artifacts with
`just shipped-schemas` from the repository root, then run `just shipped-schemas --check`
in each affected area. The base revision's
permission checker may report the config comparison as unknown for the move itself
because it reads the old path at both revisions. Verify equal resolved permission
defaults before and after the move. The resulting checker input points at the new
path for later comparisons.

Update the Darkmatter schema and host registration guides, affected Claudine
references, and repo and caller skills that show the old layout. Explain the
`registration/` and `schemas/` roles consistently and show the namespace example.
Update the lifecycle error-handling docs and caller skills with a guarded
detail read and a cause example.
Update active references to moved files, including generated documentation. Existing
specifications and implementation logs record the layout at the time they were written.

## Acceptance criteria

- Every built-in source formerly shipped from `darkmatter/schemas/` is represented
  in `darkmatter/registration/`. Only the six namespace files supply declarations
  for Darkmatter's globals. A scan of the package-area schema root finds the
  repository-local trigger and excludes the registration inventory.
- The six namespace files pass `md schema validate` and DMLS's namespace checks.
  Built-in catalog checks catch a missing, duplicate, unexpected, or invalid root.
  Checking an installed host still refuses a host declaration of a built-in root
  and admits Claudine's valid `current` extension.
- Before-and-after comparisons prove equivalent `fm` validation and defaults,
  global availability, and resolved permission defaults. Cover arbitrary `env`
  keys, `ctx` and base `current` parity, and the combined Claudine `current`
  members. The refined error types reflect the serialized lifecycle record.
- Schema validation and DMLS accept registered classification and facet values
  and reject unknown values. Check a two-segment code with `kind` absent and a
  three-segment code with its exact `kind`. An event record with a segment from
  another code fails validation. A registered code's detail contract rejects an
  undeclared field and a mistyped declared field.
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
  registration supplies a name but leaves its type unavailable.
- The prepared artifact and embedded fallback yield equivalent results without a
  checkout. Shipped `@darkmatter:` references, the built-in `kind: list` contract,
  and the repository event-template trigger work through their normal entry points.
- Verify editor navigation to moved built-in declarations and Claudine's extension
  with the checkout present. Run the affected Darkmatter, DMLS, and Claudine suites
  using the repository's normal test recipes and retain the usual platform coverage.
