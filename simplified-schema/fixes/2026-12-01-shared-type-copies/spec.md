---
kind: fix
created: 2026-12-01
status: draft-spec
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
reviewed: false
implemented: false
---

# Stop copying shared named types the resolver could reference

## Problem

When the Simplified Schema resolver prepares a schema, it replaces each
named-type reference either with a **reference** to one stored copy of the
type (`TypeExpr::Ref`) or with a **full copy** of the type's body. Copies
are correct but expensive. Two of the resolver's copying rules produce
large copies of Claudine's lifecycle types that a reference could
represent. After `2026-12-01-shipped-artifact-size` stores each whole
definition once, they still account for about half of Claudine's
artifact:

| Copied type | Where the copies appear | Size of the copies after that fix |
| --- | --- | --- |
| `loop` from `lifecycle-events.yaml` | the roots of the `composition` and `inline-composition` triggers: three typed copies and three JSON Schema copies | about 1.04 MB |
| `bundle`, `initialize-bundle`, `cancelled-bundle` from `action.yaml` | two copies each, inside `item`/`stack` and their `initialize-` and `cancelled-` variants, in both the typed and JSON Schema definitions | about 0.45 MB, of which half is redundant |

Removing both kinds of copy would take Claudine's artifact from an
estimated 2.4 MB to about 1.1 MB. The estimates come from the artifacts at
commit `9a7718c9f` with the planned compact field encoding applied.

The copies cost memory in every process that prepares these schemas,
whether it reads the shipped artifact or prepares from text. They also
make a change to one lifecycle verb rewrite the same text in several
places of the generated artifact.

## Cause

### Copies made by union flattening

`claudine/registration/lifecycle-events.yaml` builds the lifecycle action
types from unions:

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

`entry` is a union, so when `item` and `stack` list it, its alternatives
are flattened into theirs. Every consumer then sees one list of
alternatives. Flattening is intended and stays.

The resolver stores a type once only when it is "shared": referenced from
two or more **authored** places
([graph.rs](simplified-schema/lib/src/resolve/graph.rs), module docs).
`communicate`, `flow`, `shell`, and `expression` qualify, because
`entry` and `initialize-entry` both name them, so they flatten into
`item` and `stack` as references. `bundle` is named only in `entry`, so it
is not shared, and each flattening writes out its 150-verb body again: once
in `item` and once in `stack`. The same happens to `initialize-bundle` and
`cancelled-bundle`.

The sharing rule counts where a reference is written, but union
flattening repeats what a written reference expands to. A type written
once can therefore be expanded in several places.

### Copies at a postfixed union reference

`claudine/registration/shared.yaml` declares the root property:

```yaml
loop: "loop(isolated)@./lifecycle-events.yaml -> run the prompt repeatedly; beside `sequence:`, the sequence's loop"
```

`loop` is a union (`loop-bundle | loop-single`) and is already stored as a
shared definition: other definitions in the same table refer to it.
This use adds a marker (`isolated`) and a description. The resolver
writes it as an inline union of `loop`'s full arms (`TypeExpr::Union`)
instead of a reference that carries the marker and description. The
composition trigger's root then holds a 172 KB typed copy and a
176 KB JSON Schema copy of `loop`. The inline-composition trigger repeats
both in each of its two root union arms.

The rule that refuses a reference here has not been pinned down. The
resolver's checks
([recursive.rs](simplified-schema/lib/src/resolve/recursive.rs),
`can_reference` and `use_is_representable`) appear to allow `isolated` on a
union-typed use. The postfixed-union path that produces `TypeExpr::Union`
may make the copy before those checks are consulted, or one of the
checks may refuse it for a reason that the module documentation does not
give. Establishing which one is the first step of this fix.

## Fix

Prepared schemas stay **observably identical**: every document validates
with the same result and the same diagnostics at the same locations, and
editor completion and hover offer the same items, descriptions, and order.
Only the internal representation changes: copies become references.

### 1. Share what union flattening would repeat

Select a definition for sharing when it would be expanded at two or more
places, including places that arise when a union containing it is
flattened into another union. Keep the existing conditions on what can be
shared, such as structured values only, no cyclic type, and the
`is_shareable` checks. The result is that `bundle`,
`initialize-bundle`, and `cancelled-bundle` are stored once per table
and flatten into `item` and `stack` as references, as `expression`
already does.

The change is in how sharing candidates are counted. It does not change
how a union is flattened, which arms appear, or their order.

### 2. Reference a stored union at a postfixed use

When a use of a stored union-typed definition adds only what a reference
can carry, emit a reference whose atom holds the use's markers and
description. That covers property markers such as `required` and
`isolated`, and a description. Ordinary property uses already work this
way. The `loop` root property then lowers to a reference to the stored
`loop` instead of a copy of both arms.

A use that adds something only a copy can express stays a copy, as today,
for example a constraint that changes how an arm validates. The first task
is to find the rule that currently refuses the `loop` case. If that rule
protects behavior a reference cannot reproduce, stop and record a ruling
instead of weakening it.

### 3. Lower the references to equivalent JSON Schema

A use of a stored definition that carries its own description or allows
`null` because it is optional lowers to a `$ref` with the use's own
keywords beside it, such as an `anyOf` with `null` or a `description`.
JSON Schema 2020-12 allows keywords beside `$ref`. The generated schema
must validate exactly the same documents as the copy did.

### Revisions

Increment Simplified Schema's `PREPARATION_REVISION` and those of the
owners whose payloads change, then regenerate with `just shipped-schemas`.
Increment `resolve::MERGE_ALGORITHM_REVISION` or
`phase::PROJECTION_REVISION` only if the change alters what they produce.
The [revision table](simplified-schema/docs/topics/shipped-artifacts.md#when-to-bump-the-preparation-revision)
says when each applies.

## Out of scope

- Darkmatter's `inline_baseline`. It is the `fm` declaration resolved
  inline on purpose for consumers that need it in that form. Record its
  size after this fix, but do not change its form here.
- Reducing the authored repetition in `action.yaml` and
  `lifecycle-events.yaml`. `bundle`, `loop-bundle`, and their variants
  each list about 150 verbs by hand. That is source content, not a
  resolver copy, and it is stored once.
- Any change to how a union is flattened, which arms it has, or their order.

## Verification

- **Equivalence.** For every shipped trigger and YAML kind in all three
  owners, compare prepared results before and after with the resolver
  copies expanded back in. They must match, including property and arm
  order, markers, descriptions, defaults and their provenance, and origins.
  Validate the existing composition, sequence, task, and group fixtures
  against both forms. Each document must produce the same result and the
  same diagnostics, at the same locations.
- **Targeted cases.** Each needs a test that fails before the change:
  - A type written once inside a union that is flattened into two other
    unions is stored once and referenced in both.
  - A postfixed use of a stored union, `U(isolated) -> text`, becomes a
    reference that keeps the marker and description.
  - A use that needs a copy still produces one.
- **Editor.** DMLS completion and hover over a `loop:` value, a lifecycle
  stack item, and a bundle key offer the same items and descriptions
  as before, using a headless language-server fixture.
- **Size.** Record the regenerated byte sizes of the three artifacts. The
  Claudine artifact is expected to be about 1.1 MB, and must not exceed
  1,500,000 bytes.
- **Freshness.** Every owner's `shipped_artifact_is_fresh` passes.

## Documentation

- Update the resolver's module docs in
  `simplified-schema/lib/src/resolve/graph.rs` and
  `simplified-schema/lib/src/resolve/recursive.rs` to cover the new sharing
  rule and the postfixed-union reference.
- Update the topic page that describes named types and shared definitions
  in `simplified-schema/docs/` and the `simplified-schema` repo skill,
  where they state when a named type is copied or referenced.
