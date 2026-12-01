---
kind: fix
created: 2026-12-01
status: human-in-the-loop
area: simplified-schema
related:
    - 2026-12-01-shipped-artifact-size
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
reviewed: true
reviewed-by: "codex/gpt-6.2-sol"
reviewed-on: "2026-12-01"
review-iterations: 0
needs-rulings: true
required-rulings:
    - Choose how newly shared definitions work when a receiving JSON Schema union arm declares its own `$id`.
implemented: false
---

# Stop copying shared named types the resolver could reference

## Problem

When Simplified Schema prepares a schema, it can copy a named type into
the place that uses it or store its body in a definition table and point
to it. Claudine's built-in schemas contain large copies that could use a
reference. In the 2,418,904-byte Claudine artifact produced by
`2026-12-01-shipped-artifact-size`, removing the redundant copies below
would save roughly half the file's size.

| Copied type | Where the copies appear | Approximate size before this fix |
| --- | --- | --- |
| `loop` from `lifecycle-events.yaml` | the `loop` property of `composition` (one typed and one JSON Schema copy) and the `loop` property in each of the two `inline-composition` arms (two of each) | 1.05 MB |
| `bundle`, `initialize-bundle`, `cancelled-bundle` from `action.yaml` | two copies each, inside `item`/`stack` and their `initialize-` and `cancelled-` variants, in both the typed and JSON Schema definitions | about 0.45 MB, of which half is redundant |

The copies also make the prepared schema larger, whether it comes from
the artifact or is assembled from source. A change to one lifecycle verb
rewrites that verb in several places in the generated artifact.

## Cause

Simplified Schema selects an acyclic structured type for sharing when two
or more distinct references in the source reach it. The count is based on the
references as written. If three properties use `team` and `team` refers
to `contact` once, discovery counts one use of `contact`.
[Simplified Schema's named-type discovery](simplified-schema/lib/src/resolve/graph.rs)

Two features can expand one written place more than once. A type behind
such a place is copied every time, even though nothing about the use
requires a copy.

### Union flattening

Claudine's lifecycle types include these declarations.
[Lifecycle type definitions](claudine/registration/lifecycle-events.yaml)

```yaml
stack:
    - item[]
    - entry
item:
    - entry
    - conditional
    - bare-verb
entry:
    - communicate@./action.yaml
    - flow@./action.yaml
    - shell@./action.yaml
    - expression@./action.yaml
    - bundle@./action.yaml
```

`entry` is a union, so its alternatives join the single list of
alternatives in both `item` and `stack`. When the schema also reaches
`initialize-entry`, `expression` counts as shared because both declarations
refer to it. `bundle` appears only in `entry`, so both flattened lists get
their own copy of its roughly 150-verb body. `initialize-bundle` and
`cancelled-bundle` are copied the same way.

### Object composition into several arms

Claudine's common properties declare `loop` once.
[Common property definitions](claudine/registration/shared.yaml)

```yaml
loop: "loop(isolated)@./lifecycle-events.yaml -> run the prompt repeatedly; beside `sequence:`, the sequence's loop"
```

`inline-composition.yaml`'s root is a union of two arms, and each starts
with `$extends: common-attributes@./shared.yaml`. The one written `loop:`
is therefore expanded into both arms, and `loop` is copied twice, in both
typed and JSON Schema form. `composition.yaml` extends the same mapping
once, so it holds one copy.

The single copy in `composition` duplicates a type that other schemas in
the artifact already store as a definition. Sequence, group, and task
preparations that reach both references in `sequence.yaml` store `loop`
in their definition tables. The artifact pools whole definitions. It can
share those entries, but it cannot share the body copied into a property.

Both `loop` alternatives are objects without top-level property markers.
The use can keep its `isolated` marker and description alongside the
reference. Simplified Schema already supports this combination for shared
types. [Simplified Schema's checks for retaining a reference](simplified-schema/lib/src/resolve/recursive.rs)

## Fix

Preserve the outcome of preparing, converting, and validating a document.
Preserve its diagnostic codes, structured details, source locations, and
order, and the editor's completion and hover content and order. Exported
JSON Schema and the prepared types inspected by library callers can now
contain more references. The [diagnostic location rules](#3-keep-diagnostics-and-defaults-tied-to-their-source)
explain what that changes for pointers into generated JSON Schema.

### 1. Store every structured named type once

Select every acyclic structured named type reached from a value in the
schema, even from a single use. Remove the authored-use count from
discovery. Keep the walks that distinguish value reachability from
callable signatures and that detect cycles. Leave unused declarations and
types reached only through `function(...)` out of the definition table.
Keep the current recursion rules and the 32-level limit on non-repeating
import chains.

Keep the existing definition and per-use eligibility checks. When a
reference cannot express the inlined meaning, copy that use, including
through aliases when necessary. For example, `Entry(uncounted-keys(note))`
must still merge the exclusion with an inherited `max-keys(1)` in one
place. Emit a definition only if a surviving reference needs it. Keep
definition identity by source and name, deterministic key allocation and
collision handling, and the existing definition scope for each resolution.
The artifact's existing pool can share identical entries across resolutions.

Preserve how `$extends` and spreads select and order properties, including
the declaring namespace of each winning property. A named union used as
an alternative of another union still contributes its individual
alternatives in order. An eligible object such as `bundle` can be one of
those alternatives by reference.

### 2. Lower references with the same meaning as the copy

Use the existing JSON Schema lowering for references. A required use
keeps its presence rule in the parent and rejects `null` unless the type
admits it. An optional, non-nullable use wraps the reference in `anyOf`
with a `null` alternative. Put use-specific annotations such as the
description and `x-darkmatter-isolated` on the property schema. For
example, the optional `loop(isolated) -> Run the prompt repeatedly` use
has this property schema when the allocated definition key is `loop`.

```json
{
  "anyOf": [{ "type": "null" }, { "$ref": "#/$defs/loop" }],
  "description": "Run the prompt repeatedly",
  "x-darkmatter-isolated": true
}
```

The `loop` alternatives are in `$defs`. Consumers that choose an
alternative, coerce a value, or describe it in the editor must see the
same ordered alternatives through the reference and optional wrapper. Keep
launch and completion presence rules, file matching and suggestions in
root unions, and the existing whole-property precedence of layered
schemas. The scope of a reference when a raw JSON Schema arm declares an
`$id` needs the [author's ruling](#open-questions).

### 3. Keep diagnostics and defaults tied to their source

Keep the user document's paths, line and column positions, and the source
file and declaration that supplied an imported default or caused a schema
preparation error. A default declared in a shared body applies separately
at each document path that uses it. If two paths use the same invalid
default, Darkmatter must still identify both affected properties in its
repair guidance. Two applied defaults can now share a schema pointer and
origin, so grouping guidance by declaration must still retain each affected
document path. The language server must keep the same ranges and hints.
[Darkmatter's repair guidance for schema defaults](darkmatter/lib/src/markdown/errors/blocks.rs)

> Reader's note. The former draft asked for identical diagnostic
> locations without distinguishing the author's document from the generated
> JSON Schema. The pointers in a problem's `schema_path` and a default's
> `pointer` describe the generated schema for that run. They can change
> when a keyword moves into `$defs`. Preserve their meaning and the
> authored locations. Diagnostic messages may show the new pointer when
> they quote a generated location.
> [Simplified Schema's diagnostic location contract](simplified-schema/docs/topics/diagnostics.md#where-a-value-problem-points)

### Revisions

Compare the generated payloads for Simplified Schema, Darkmatter, and
Claudine. Bump `PREPARATION_REVISION` for each owner whose payload changes,
including Simplified Schema if its own envelope payload changes. Regenerate
in dependency order with `just shipped-schemas` from the repository root
so dependent artifact headers carry the new fingerprints.

Regenerate the stored validator digests from the new JSON Schema. Changed
inputs get new digests through the existing hashing rules. Bump the merge
or projection revision only if the corresponding operation changes its
output for the same inputs, and then update its pinned identities. This
fix uses the existing artifact wire format.
[Shipped artifact revision rules](simplified-schema/docs/topics/shipped-artifacts.md#when-to-bump-the-preparation-revision)

## Out of scope

- Darkmatter's `inline_baseline` is the `fm` declaration resolved for
  consumers that need a schema without a definition table. Keep its
  explicit inline preparation and record the section's size after this fix.
- Reducing the authored repetition in `action.yaml` and
  `lifecycle-events.yaml`. `bundle`, `loop-bundle`, and their variants
  each declare about 150 verbs as part of the type's own body.
- Authored Simplified Schema syntax and YAML export, which writes named
  references as authored.

## Verification

- **Shipped corpus.** Capture the prepared corpus before the change.
  Compare it with the regenerated result for all shipped triggers, YAML
  kinds and envelope definitions, global catalogs, and Darkmatter's
  runtime baseline. Follow only the acyclic definitions introduced by this
  change to compare effective properties, ordered alternatives, bounds,
  annotations, defaults, and declaration origins. Leave recursive
  references intact. Check also that loading the new artifacts and
  preparing from source yield the same new representation and digests.
- **Validation and layering.** Use the existing composition,
  inline-composition, sequence, task, and group fixtures to compare valid
  and invalid documents under strict and soft validation and the applicable
  launch and completion phases. Compare converted values, applied defaults,
  chosen alternatives, diagnostic codes and details, and authored locations.
  Compare generated pointers by what they identify. Cover a nested default
  from a shared body used at two document paths, markers across a property
  override, and same-name definitions from different schema files. Add the
  scoped-layering case selected under [Open Questions](#open-questions).
- **Resolver regressions.** Add cases for a type used once, an object used
  through a named union flattened into two unions, and a composed property
  used in two root arms that keeps its `isolated` marker and description.
  Exercise the copied key-exclusion case alongside an ordinary reference,
  the unchanged depth guard, and a type named only in a callable signature.
  Check required and optional uses of a newly shared union, including
  omission, a written `null`, and alternative-specific diagnostics.
- **Editor.** Use the Darkmatter language server's existing headless
  fixture to check `loop:`, a lifecycle stack item, and a bundle key.
  Compare completion labels, details and order, hover content, and ranges
  for an invalid nested value. Assert that the fixture reaches newly
  shared definitions so it exercises the changed path.
  [Darkmatter language server shared-type fixtures](darkmatter/dmls/tests/l1/recursive_schema_editor.rs)
- **Size.** Record the regenerated byte sizes of all three artifacts and
  the byte size of Darkmatter's `inline_baseline` section. In Claudine's
  serialized artifact, verify that the `composition` trigger and both
  `inline-composition` arms use pooled `loop` definitions in the typed and
  JSON Schema forms, and that the targeted `bundle` bodies are referenced
  from both flattened unions. Claudine's artifact must be at most
  1,300,000 bytes. The estimate is about 1.13 MB.
- **Freshness.** Pass each owner's `shipped_artifact_is_fresh` test under
  the repository's existing OS coverage. Include any new cross-package
  preparation source in the affected owners' existing freshness test
  inputs. [Repository test-input rules](docs/cicd/test-inputs.md)

## Documentation

- Update Simplified Schema's resolver docs and repo skill where they
  describe which types are shared and how the inline baseline opts out.
- Update the [named-type guide](simplified-schema/docs/topics/language/objects-and-named-types.md#shared-named-types)
  and [union guide](simplified-schema/docs/topics/language/unions.md#named-union-references)
  with a single-use example, the eligibility rules, optional references,
  and the difference between ordered alternatives and the emitted `$ref`.
  Remove the obsolete counting rule. Link to the guide from the README
  overview and document the chosen behavior for `$id`-scoped layers.
- Update the [shipped-artifact guide](simplified-schema/docs/topics/shipped-artifacts.md)
  with the measured sizes.

## Decisions

### Which types are selected for sharing

The December 1 ruling selects every reachable structured named type for
sharing. A structured type is an object, a dictionary, a tuple, or a list
or union containing a structured type. Aliases follow the type they name.
Each use refers to the stored type when the existing checks allow it.
Cyclic types keep their existing handling.

This should remove the redundant copies in the table, including
`composition`'s single `loop` copy, which the pool can share with other
triggers. The 1.13 MB estimate is about 53% smaller than the pooled
artifact measured above. Counting after union flattening and `$extends`
would still leave `composition`'s roughly 350 KB copy and was estimated
to leave a 1.48 MB artifact.

The change also reaches small schemas that can gain a `$defs` key and a
reference without saving a copy. A schema that previously needed only
one expansion may now take the resolver's existing two passes. Treat the
artifact byte limit as the performance target for this fix.

## Open Questions

### How should a newly shared definition cross into a union arm with its own `$id`?

Consider a lower layer with one use of the named type `Contact`.

```yaml
$schema:
    contact: Contact@this
types:
    Contact: '{ name: string(required) }'
```

A raw JSON Schema above it has an `anyOf` arm with
`"$id": "urn:example:contact-form"` and no `contact` property. Today that
arm can inherit the inline `contact` schema. After this fix the lower
layer can contain `"$ref": "#/$defs/Contact"`. Inside that arm this pointer
looks for the arm's own definition table. Simplified Schema's
layering function adds lower-layer properties to a receiving schema. It
currently refuses a lower layer with `$defs` in this situation to prevent
a reference from binding to the wrong type.
[`merge_baseline` in Simplified Schema](simplified-schema/lib/src/resolve.rs)

1. **Recommended. Inline the inherited bodies at that merge boundary.**
   Resolve the reachable acyclic bodies against the lower schema's own
   definitions before adding a property to the identified arm. For example,
   the arm inherits the `contact` object and its optional `null` alternative
   as it does today. Limit expansion to the properties the arm inherits.
   Keep the existing typed refusal when a needed reference cannot be
   resolved safely, including cyclic definitions and scope-changing
   keywords. Ordinary merges keep sharing at the root.
   - **Pros.** The example stays valid even for callers that pass only
     exported JSON Schema to the merge. Validation, defaults, and the editor
     can keep using the existing schema-reading rules for this arm.
   - **Cons.** The merge must preserve both the referenced body's keywords
     and any siblings of `$ref`. It needs a bounded expansion and tests
     for nested references and scoped refusals. The identified arm may
     hold several copies, and the merge revision must advance.
2. **Keep the references and put their definitions in the arm.** If the
   arm already defines `Contact`, the inherited `contact` property can
   point to a new arm-local `#/$defs/Contact-2`.
   - **Pros.** Several inherited properties in the same arm can use one
     stored body. Callers can pass exported JSON Schema to the merge.
   - **Cons.** This extends support for arm-local definitions across the
     merge, validation, default preparation, and editor lookup. In
     particular, the current validator can replace an arm's definitions
     with the root's when it checks that arm on its own. Readers must agree
     on scope before this design can preserve diagnostics and defaults.
     [Simplified Schema's per-arm validation](simplified-schema/lib/src/validate.rs)
3. **Keep the existing refusal for all such merges.** The same example
   returns `UnsupportedMergeReference`. A caller can write the contact
   property inline or remove the arm's `$id` if it is unnecessary.
   - **Pros.** Keeps the merge implementation and its scope rule intact.
   - **Cons.** A previously accepted schema can fail after regeneration
     even when the author changes no schema text. That is a compatibility
     change and would need an explicit exception to the equivalence goal,
     documentation, and a regression test for the existing typed error.

Prefer inlining at the boundary because it preserves the author's named
type and arm identity while keeping the special handling in the merge.
The extra copies are limited to properties inherited by an arm with its
own reference scope.
