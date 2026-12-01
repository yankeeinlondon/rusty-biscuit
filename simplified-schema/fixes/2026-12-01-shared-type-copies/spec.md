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
are correct but expensive. In Claudine's shipped schemas, large lifecycle
types are copied where a reference would behave the same. After
`2026-12-01-shipped-artifact-size` stores each whole definition once, these
copies still account for about half of Claudine's artifact:

| Copied type | Where the copies appear | Size of the copies after that fix |
| --- | --- | --- |
| `loop` from `lifecycle-events.yaml` | the root of the `composition` trigger (one typed and one JSON Schema copy) and both root arms of `inline-composition` (two of each) | about 1.04 MB |
| `bundle`, `initialize-bundle`, `cancelled-bundle` from `action.yaml` | two copies each, inside `item`/`stack` and their `initialize-` and `cancelled-` variants, in both the typed and JSON Schema definitions | about 0.45 MB, of which half is redundant |

The copies also cost memory in every process that prepares these schemas,
whether it reads the shipped artifact or prepares from text. A change to
one lifecycle verb rewrites the same text in several places in the
generated artifact.

## Cause

The resolver stores a type once only when it is **shared**: a structured
type written in two or more places
([graph.rs](simplified-schema/lib/src/resolve/graph.rs), module docs).
A type written in only one place is copied wherever it is used. The count
is deliberately of *written* places: "two uses of a parent never multiply
the single reference written in the parent's body".

Two features can expand one written place more than once. A type behind
such a place is copied every time, even though nothing about the use
requires a copy.

### Union flattening

`claudine/registration/lifecycle-events.yaml`:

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

`entry` is a union, so it is flattened into `item` and `stack`. Every
consumer then sees one list of alternatives, and that stays. `expression`
is also written in `initialize-entry`, so it is shared and flattens in as a
reference. `bundle` is written only in `entry`, so each flattening writes
out its 150-verb body again: once in `item` and once in `stack`. The same
happens to `initialize-bundle` and `cancelled-bundle`.

### Object composition into several arms

`claudine/registration/shared.yaml` declares, once:

```yaml
loop: "loop(isolated)@./lifecycle-events.yaml -> run the prompt repeatedly; beside `sequence:`, the sequence's loop"
```

`inline-composition.yaml`'s root is a union of two arms, and each starts
with `$extends: common-attributes@./shared.yaml`. The one written `loop:`
is therefore expanded into both arms, and `loop` is copied twice, in both
typed and JSON Schema form. `composition.yaml` extends the same mapping
once, so it holds one copy.

That single copy in `composition` is not a repetition within that schema.
It repeats only across the artifact. The sequence, group, and task
triggers store `loop` as a definition, because `sequence.yaml` writes it in
two places, while `composition` holds its copy in its root, where the
artifact's definition pool cannot reach it.

### What is not the cause

No check refuses these references. Investigating the `loop` copy showed
that, if `loop` were shared, the existing checks would accept a
reference at this use. `is_shareable` accepts `loop` because both arms are
objects with no markers. `use_is_representable` admits `isolated` on a
union-typed use, and the reference atom carries the use's description, as
other shared uses do. The copies come only from which types are selected
for sharing.

## Fix

Prepared schemas stay **observably identical**: every document validates
with the same result and the same diagnostics at the same locations, and
editor completion and hover offer the same items, descriptions, and order.
Only the internal representation changes: copies become references.

### 1. Store every structured named type once

Select every acyclic structured named type a schema reaches for sharing,
however many places write it (see [Decisions](#decisions)). Remove the
written-places count from discovery, and keep the walk that finds cycles
and reachable types. Keep everything that decides
whether a particular use can be a reference: structured values only, no
cyclic type, `is_shareable`, `can_reference`, and `use_is_representable`.
A use those checks refuse is still copied, as today.

Do not change how a union is flattened, how `$extends` composes, which
arms or properties result, or their order.

### 2. Lower the new references to equivalent JSON Schema

A newly referenced use that carries its own description, or allows `null`
because it is optional, lowers to a `$ref` with the use's own keywords
beside it, in the same way existing shared uses already lower. The
generated schema must validate exactly the same documents as the copy did.

### Revisions

Increment Simplified Schema's `PREPARATION_REVISION` and those of the
owners whose payloads change, then regenerate with `just shipped-schemas`.
Increment `resolve::MERGE_ALGORITHM_REVISION` or
`phase::PROJECTION_REVISION` only if the change alters what they produce.
The [revision table](simplified-schema/docs/topics/shipped-artifacts.md#when-to-bump-the-preparation-revision)
says when each applies. Update the pinned values in
`simplified-schema/lib/tests/l1/schema_identities.rs` where they change.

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
  - A structured type written in only one place is stored and referenced.
  - A type written once inside a union that is flattened into two other
    unions is stored once and referenced in both.
  - A property written once in a mapping that two root arms `$extends` is
    stored once and referenced from both arms, keeping its marker and
    description (`U(isolated) -> text`).
  - A use that the existing checks refuse, such as a key exclusion that
    changes the body's key bounds, still produces a copy.
- **Editor.** DMLS completion and hover over a `loop:` value, a lifecycle
  stack item, and a bundle key offer the same items and descriptions
  as before, using a headless language-server fixture.
- **Size.** Record the regenerated byte sizes of the three artifacts.
  Claudine's artifact is expected to be about 1.13 MB and must not exceed
  1,300,000 bytes.
- **Freshness.** Every owner's `shipped_artifact_is_fresh` passes.

## Documentation

- Update the resolver's module docs in
  `simplified-schema/lib/src/resolve/graph.rs` and
  `simplified-schema/lib/src/resolve/recursive.rs` to cover the new sharing
  rule.
- Update the topic page that describes named types and shared definitions
  in `simplified-schema/docs/` and the `simplified-schema` repo skill,
  where they state when a named type is copied or referenced.

## Decisions

### Which types are selected for sharing

Ruled 2026-12-01: store every structured named type once. A structured
type is an object, a dictionary, a tuple, or a list or union of something
structured. Storing it no longer depends on how many places it is written
in. Each use refers to the stored type unless the existing checks
require a copy for that use. Cyclic types keep their existing handling.

This removes every copy in the [Problem](#problem) table, including
`composition`'s single `loop` copy, which the pool in
`2026-12-01-shipped-artifact-size` can then share with the other triggers.
Claudine's artifact is estimated at about 1.13 MB, 11 times smaller than
today. The rule is also simpler. The written-places count, and its
blind spot for union flattening and `$extends`, are removed rather than
extended.

The cost is breadth. Every schema with a structured named type changes
its prepared form: it has more references, fewer copies, and more JSON
Schema `$defs`. Pinned identities and snapshot-style tests change with it,
even though validation results do not. The rejected alternative counted
places after union flattening and `$extends`. It was narrower, but it
kept `composition`'s 350 KB copy, made the counting rule more complex,
and estimated about 1.48 MB.
