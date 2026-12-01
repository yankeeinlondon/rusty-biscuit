---
kind: fix
created: 2026-12-01
status: draft-spec
area: simplified-schema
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

# Shrink the shipped schema artifacts

## Problem

The shipped artifacts (`{owner}/lib/generated/shipped.json`) cache prepared
schemas so a process does not resolve and lower the shipped YAML on every
start. They have grown far beyond the information they hold:

| Artifact | Size | `xz` compressed |
| --- | --- | --- |
| `claudine/lib/generated/shipped.json` | 12.2 MB | 30 KB |
| `darkmatter/lib/generated/shipped.json` | 1.7 MB | 46 KB |

A 400:1 compression ratio means the file is almost entirely repetition.
The cost is not only repository weight:

- Both files are compiled into binaries with `include_bytes!`
  (`claudine/lib/src/composition/schema/shipped.rs`,
  `darkmatter/lib/src/markdown/schemas/shipped.rs`), so every `claudine`
  binary carries about 14 MB of JSON and every Darkmatter consumer 1.7 MB.
- Claudine's six trigger payloads are one deferred section, `registered`
  (10.8 MB). The first read of any trigger decodes all six, which works
  against the startup saving the artifact exists for.
- A change to a shared registration type rewrites the same content in up to
  ten places. The `2026-11-26-list-documents` implementation commit was a
  26 MB diff for about 5,000 authored lines, which overwhelmed an automated
  review.

## Where the bytes go

Measured on the artifacts at commit `9a7718c9f`.

### Claudine

| Payload member | Size | Content |
| --- | --- | --- |
| `registered` (6 trigger payloads) | 10.8 MB | each: resolved IR (`definitions` 0.7–1.0 MB, `shape`, `union_arms`) and the lowered `json_schema` (about 0.55 MB, mostly `$defs`) |
| `kind_definitions` (4 YAML kinds) | 2.4 MB | each: about 0.6 MB of JSON Schema |

Three kinds of repetition compound:

1. **No sharing between records.** Every record embeds a private copy of
   every definition it reaches. The group, group-catalog, sequence, and
   task document payloads each carry a byte-identical 1,015,158-byte
   `definitions` table, and every record carries its own, nearly identical
   JSON Schema `$defs`. The wire format has no way to say "the same as
   that one".
2. **Union alternatives are always inlined.** `lifecycle-events.yaml`
   lists `expression@./action.yaml` (136 effect and function verbs, about
   200 KB resolved) as an alternative of `entry` and `initialize-entry`,
   which `item`, `stack`, `initialize-*`, `cancelled-*`, and `loop` reach.
   The resolver keeps a named type inline when it is a union alternative
   (`simplified-schema/lib/src/resolve/recursive.rs`, module docs), so each
   of those definitions holds a 66–68 KB near-copy of `expression` and
   `loop` holds 289 KB. The copies differ slightly in use-site markers, so
   only 3 of the 136 properties are byte-identical to the original.
3. **Default fields on every node.** Every serialized `PropertyAtom` writes
   `"is_array":false,"constraints":[],"array_constraints":[],"description":null`
   whether or not they hold anything.

### Darkmatter

`inline_baseline` (0.6 MB, the `fm` declaration resolved inline),
`named_types` (0.48 MB, one table of 0.32 MB), the catalog's `globals`
(0.22 MB), and `functions` (0.21 MB). Its repetition is mostly the third
kind plus in-record inlining; it has few repeated records.

### What the remedies are worth

Simulated by rewriting the current files (scripts below); the numbers are
estimates for the encoder this fix specifies, not guarantees:

| Encoding | Claudine | Darkmatter |
| --- | --- | --- |
| today (compact) | 12.2 MB | 1.66 MB |
| omit default-valued fields | 9.5 MB | 1.19 MB |
| each subtree of 200 bytes or more stored once | 0.60 MB | 0.66 MB |
| both | 0.56 MB | 0.55 MB |
| both, without the per-trigger JSON Schema | 0.54 MB | — |

## Fix

### 1. Share definitions across an artifact's records

Add a pool to the artifact payload: one entry per distinct prepared
definition, referenced by records instead of embedded in them.

- Pool the two things that repeat between records: resolved IR definition
  bodies (`DefinitionTable` entries) and lowered JSON Schema `$defs`
  entries. A record keeps its own root (`shape`, root `json_schema`
  properties, union arms, defaults, digest) and lists the pool keys it
  uses, in the order it uses them, so authored order is preserved.
- Key an entry by its definition identity plus a digest of its canonical
  JSON (`biscuit-hash` canonical JSON hashing). Two records share an entry
  only when both the identity and the content match, so a definition whose
  body depends on the record that reached it is never wrongly shared.
- Pool semantically, by these record types, not by a generic JSON
  transform. A structural transform would have to be expanded back into a
  12 MB value before typed decoding, which keeps the decode cost this fix
  is meant to remove.
- The pool is a deferred section like any other. A record whose pool entry
  is missing or fails to decode is `UnusableRecord` for that record's
  section, and that item is prepared from text as today. A damaged pool
  refuses the sections that read it, and no others.
- The pool lives in each owner's own artifact. An artifact never refers to
  a lower owner's pool: the dependency header already covers the lower
  artifact's bytes, but cross-artifact references would make one owner's
  record layout depend on another's.
- Decoding may share an entry between records (for example behind an
  `Arc`) or clone it; either is acceptable if the decode time of a fully
  read artifact does not regress.

### 2. Omit default-valued fields on the wire

Leave out fields whose value is the type's default (`false`, empty list,
`null`) on the record types the artifacts serialize, and restore them on
decode (`#[serde(default, skip_serializing_if = …)]`). Keep
`deny_unknown_fields`.

The `wire_support::present` deserializer deliberately makes some `Option`
fields required on the wire. Before eliding one, establish why it must be
present. Keep it if absence and `null` must stay distinguishable, and record
the reason at the field.

### 3. Format and revisions

- Increment `shipped::WIRE_VERSION` to 2. A reader accepts only version 2.
  An artifact at version 1 is refused with `UnsupportedWireVersion` and
  prepared from text, which is the existing behavior.
- Increment the `PREPARATION_REVISION` of all three owners. Regenerate with
  `just shipped-schemas`.
- Output remains byte-deterministic on every OS: pool order is first-reached
  order across records in payload order, never hash order.

## Out of scope

- **Referencing union alternatives instead of inlining them** (the second
  kind of repetition). This is the one change that would take both artifacts
  past what the pool gives, and the main remaining lever for Darkmatter. It
  changes resolver output that every IR consumer reads, and the resolver
  inlines these on purpose: union flattening carries each alternative's
  presence markers and descriptions. It needs its own spec.
- **Dropping the per-trigger JSON Schema.** After pooling it saves about
  20 KB and would make every process lower the schema again.
- **Splitting `registered` into one section per trigger.** This would reduce
  what the first trigger read decodes, but it is a load-time change, not a
  size change.

## Success criteria

- `claudine/lib/generated/shipped.json` is at most 1.2 MB (a tenfold
  reduction). The estimate above is about 0.6 MB.
- `darkmatter/lib/generated/shipped.json` is smaller by at least the
  default-field saving (about 1.2 MB or less). Record the achieved size.
- Every owner's `shipped_artifact_is_fresh` passes, and the artifacts are
  byte-identical when generated on Linux, macOS, and Windows.
- What a consumer sees is unchanged: every prepared item served from the
  new artifact equals the item prepared from text. Extend the existing
  served-versus-prepared comparisons to cover every pooled record type.
- Damage tests: a missing pool entry, a pool entry whose content does not
  match its key, and a corrupted pool section each refuse only the sections
  that read the pool, and those items are prepared from text, proven with
  the `work-counters` feature.
- A full decode of Claudine's `registered` section is no slower than today.
  Measure it before and after, and record both figures in the
  implementation log.

## Documentation

- `simplified-schema/docs/topics/shipped-artifacts.md`: the pool, wire
  version 2, default-field omission, how a pool refusal propagates, and the
  current sizes (the page says Darkmatter's payload is "about 1.8 MB").
- `claudine/docs/topics/schemas.md` ("How the built-in copy is prepared")
  where it describes the artifact's contents.
- The `simplified-schema`, `darkmatter`, and `claudine` repo skills where
  they describe the artifact layout.

## Measurement scripts

The estimates were produced by three throwaway scripts: one that finds the
largest repeated subtrees, one that simulates storing each repeated subtree
once, and one that simulates omitting default-valued fields. They are not
part of this fix; the implementation measures the real encoder's output.
