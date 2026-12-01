---
kind: fix
created: 2026-12-01
status: human-in-the-loop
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
reviewed: true
reviewed-by: "codex/gpt-6.2-sol"
reviewed-on: "2026-12-01"
review-iterations: 0
needs-rulings: true
required-rulings:
    - Choose the 2.5 MB Claudine target or keep the 1.2 MB target and broaden the encoding.
implemented: false
---

# Shrink the shipped schema artifacts

## Problem

A shipped schema artifact is checked-in JSON containing prepared schemas.
The owning crate embeds it in the binary so the process can reuse those
schemas on first use. Most of the bytes in Claudine's artifact are
repeated. That repetition also makes changes hard to review. The
implementation of `2026-11-26-list-documents` produced a 26 MB diff for
about 5,000 authored lines.

| Artifact | Checked-in size | Compressed with `xz` for comparison |
| --- | ---: | ---: |
| `claudine/lib/generated/shipped.json` | 12,201,717 bytes | 31 KB |
| `darkmatter/lib/generated/shipped.json` | 1,657,540 bytes | 46 KB |

A Claudine process uses both artifacts as well as Simplified Schema's
7 KB artifact. Claudine's first read of a registered trigger decodes the
entire `registered` section, which contains all six trigger payloads.
This fix reduces the amount of JSON stored and parsed while preserving
the prepared schemas and their deferred loading.

## Where the bytes go

The table and estimates use the checked-in artifacts at commit
`9a7718c9f`. MB and KB use decimal units.

- **Claudine.** The six trigger payloads in `registered` account for
  9.95 MB, and the four YAML kind definitions account for another
  2.24 MB. They contain many of the same prepared named types and
  lowered JSON Schema definitions. Four triggers carry the same set of
  resolved named types in different allocation orders.
- **Darkmatter.** The largest sections are the fully expanded baseline
  (0.61 MB), named-type tables (0.48 MB), global catalog (0.22 MB), and
  expression-function catalog (0.21 MB). These contain few duplicate
  whole definitions across records.
- **Within records.** Both artifacts repeat false flags, empty
  constraint lists, and absent descriptions on individual type
  declarations. Some authored union alternatives also expand into near
  copies of large named types. The Simplified Schema resolver
  [keeps those uses inline](simplified-schema/lib/src/resolve/recursive.rs)
  where a reference would lose information the union needs, such as
  presence markers on an alternative.

## What the proposed encoding saves

The review estimated the impact by rewriting the checked-in JSON in
memory. The simulation preserved member order and used placeholders
the same width as the proposed references. These are byte-size estimates
for the encoding below. Runtime cost requires the single comparison in
[Verification](#verification).

| Encoding | Claudine | Darkmatter |
| --- | ---: | ---: |
| Current | 12.20 MB | 1.66 MB |
| Omit default fields on property atoms | 9.75 MB | 1.21 MB |
| Share whole definitions in Claudine | 3.17 MB | 1.66 MB |
| Both | 2.42 MB | 1.21 MB |

> **Reader's note.** The draft's 0.56 MB estimate came from sharing arbitrary
> JSON subtrees, including fragments inside definitions and roots. The
> proposed whole-definition pool leaves those fragments inline. Applying
> the same pool to Darkmatter's current records slightly increased its
> estimated size, so Darkmatter gets compact fields through the shared
> type representation and keeps its current section layout.

## Proposed fix

### Share whole definitions in Claudine

Add two deferred sections to Claudine's artifact. A pool stores each
repeated definition once and lets each record list the definitions it
needs in the original order.

| Pool | Records that use it | Entry represented by a reference |
| --- | --- | --- |
| `typed_definitions` | Registered trigger payloads | The pair of the named type's portable identity and its complete resolved definition, including origin and generated JSON Schema key |
| `json_schema_definitions` | Registered trigger payloads and YAML kind definitions | The pair of the emitted `$defs` key and its lowered JSON Schema body |

Keep root shapes, union arms, defaults and their source locations,
validator-cache digests, and the rest of each JSON Schema with its
record. Replace a root's `$defs` object with an ordered reference list
in the same field. Restore it in that position before use, preserving
the difference between an absent `$defs` field and an empty object.
Keep definition names and all existing `$ref` strings. Rebuild the
ordered typed definition table and its lookup by JSON Schema key, with
the existing checks for duplicate portable identities and JSON Schema
keys. Keep the prepared
values and lookup interfaces used by trigger and kind consumers.

The pool key is sixteen lowercase hex digits from the hash of the
entry's compact, order-preserving JSON bytes, using
[biscuit-hash's byte hash](biscuit-hash/lib/src/xx.rs). The hashed pair
includes the definition's identity and full content. Compare exact bytes
before reusing a key during generation. A hash collision between distinct
entries fails generation before any artifact is replaced. Object order
is observable in the prepared schemas, so the existing key-sorting
validator-cache hash continues to serve its own purpose. Generate the
pools in first-use order, following the existing section and record order.
Each pool belongs to Claudine and refers only to entries in its own
artifact. A reference is stable when an unrelated definition is added or
moved.

#### When a section is read

Follow the existing
[deferred section contract](simplified-schema/docs/topics/shipped-artifacts.md#deferred-sections).
Loading still checks the header, layout, and expected section names.
On first access to a record that has pool references, decode the
corresponding pool and verify each entry's key against its encoded bytes
once. Cache the decoded pool or its refusal. Build the existing prepared
types directly from the pooled definitions. The kind section needs only
the JSON Schema pool. The global catalog needs neither pool. Pool
sections contain definitions and require no other section to decode.

A missing reference or a repeated definition identity after reconstruction
refuses the referring section as `UnusableRecord`, with a pointer to the
reference. Invalid JSON or a repeated JSON key in a pool is
`MalformedArtifact`. A valid pool entry whose bytes fail to match its
key is `UnusableRecord`, with a pointer to the entry. A refused pool
causes each section that needs it to fall back when read. Carry the pool's
diagnostic through that refusal so a generation check can identify the
bad entry. Sections with no dependency on the failed pool continue to
serve. A missing required pool *section* is a payload member-list failure
and refuses the artifact at load time, as with any other required section.

The generator and the freshness checks must inspect both pools and
rebuild every dependent record before accepting a candidate. At run time,
the owner uses the existing preparation from compiled text when the
requested section is refused.

### Omit four default fields on the wire

A [`PropertyAtom`](simplified-schema/lib/src/simplified/types.rs) in
Simplified Schema describes one type declaration or one alternative of
a union. Its shared JSON representation may omit these four fields.
Reading an omitted field restores the value in the table.

| Field | Value restored on read |
| --- | --- |
| `is_array` | `false` |
| `constraints` | Empty list |
| `array_constraints` | Empty list |
| `description` | No description |

This deliberately changes the existing test contract for an omitted atom
description. Accept both an omitted description and explicit `null` as
no description. Write the compact form when serializing any of the four
defaults. Preserve explicit non-default values, require the type
expression, and keep unknown-field rejection. Keep required presence
checks on other optional fields, including catalog descriptions, origins,
and the registered trigger's payload, shape, and union arms. This keeps
the exception local to the four high-volume fields and leaves JSON Schema
keywords such as `default` untouched.

### Version and regeneration

- Increment Simplified Schema's shared shipped-artifact format version to
  2. A version 1 artifact is refused with `UnsupportedWireVersion`, and
  its consumer uses the existing preparation from compiled text. This
  applies only to `lib/generated/shipped.json`, including the copy shipped
  by Simplified Schema itself.
- Increment Darkmatter's and Claudine's preparation revisions because
  their payloads change. Simplified Schema's own envelope payload contains
  lowered JSON Schema and uses none of the compact fields or pools, so its
  preparation revision stays current. The shared format change still
  requires regenerating all three artifacts.
- Use the root `just shipped-schemas` recipe to regenerate in dependency
  order and validate every candidate before replacing files. Keep the
  existing dependency fingerprints, one compact line per payload
  member, and platform-independent bytes. Keep the published registration
  format and Claudine's separate lifecycle artifact format out of the
  version change.
- If implementation introduces a new file that affects the generated
  bytes, add that file to the affected owners' existing freshness-test
  source inputs using the [test-input rules](docs/cicd/test-inputs.md).

## Out of scope

- Changing how the resolver handles union alternatives. That changes
  the prepared schema seen by every consumer and needs its own design.
- Dropping the lowered JSON Schema from each trigger payload. It is the
  schema the validator will use and would otherwise have to be rebuilt in
  each process.
- Splitting `registered` into one section per trigger. This fix preserves
  the existing section boundary and reduces the work done inside it.

## Verification

- Record the regenerated sizes in bytes. The recommended caps are
  2,500,000 bytes for Claudine and 1,250,000 bytes for Darkmatter. The
  Claudine cap depends on the ruling below.
- Pass all three owners' existing `shipped_artifact_is_fresh` tests.
  Use those checks under the repository's normal OS coverage as the
  byte-for-byte proof against the same checked-in files. Cover Linux,
  macOS, native Windows, and WSL2 without adding a separate CI matrix.
- Extend the existing prepared-versus-served comparisons to exercise
  Claudine's trigger and kind lookups through the deferred reader. Check
  definition and nested property order, recursive references, root
  union arms, default provenance, and stored validator digests. Include
  entries with identical content in different key orders and entries
  with the same identity but different bodies, so a round trip catches
  incorrect sharing. Exercise compact atoms with omitted defaults and
  with explicit non-default values.
- Exercise missing references, a mismatched pool key, malformed pool
  JSON, and a version 1 artifact. Use the existing `work-counters`
  feature and normal consumer entry points to prove that refused data
  falls back to preparation from text and unaffected sections still
  serve. In particular, a bad typed-definition pool leaves the kind and
  globals sections available, while a bad JSON Schema pool affects
  triggers and kinds that need it. Verify that an accepted lookup does
  no runtime preparation.
- On one host, time one first read of Claudine's full `registered`
  section before and one after, using the same release build profile
  with the artifact header already accepted and its sections unread.
  Include pool decoding, fingerprint checks, and reconstruction in the
  new timing. The goal is to keep this read at least as fast as it is
  today. Record both figures in the implementation log and address any
  slowdown found in the new path before completing the fix. Keep this
  as an implementation check outside CI.

## Documentation

- Update the [shipped-artifact guide](simplified-schema/docs/topics/shipped-artifacts.md)
  with format version 2, compact fields, achieved sizes, and pool refusal
  behavior.
- Update [Claudine's built-in schema guide](claudine/docs/topics/schemas.md#how-the-built-in-copy-is-prepared)
  and the Simplified Schema, Darkmatter, and Claudine repository skills
  where they describe the artifact layout.

## Open Questions

### What size should Claudine's artifact reach in this fix?

The proposed encoding takes Claudine from 12.20 MB to an estimated
2.42 MB while preserving the existing prepared values. The original
1.2 MB goal requires changing how the large inline fragments are stored.

- **Set the cap at 2.5 MB (recommended).** For example, the six trigger
  records still hold their own roots and share the whole definitions
  they reach. This saves about 80% of the checked-in and embedded JSON
  and keeps the format close to the prepared data. It leaves about
  1.2 MB above the original cap, mostly in roots and repeated fragments
  inside definitions.
- **Keep the 1.2 MB cap and broaden the encoding.** For example, let a
  record refer to repeated fragments inside its root shape and definition
  bodies. The original arbitrary-subtree simulation estimated 0.56 MB,
  so the size headroom is plausible. This adds a representation and
  reconstruction step inside schema values. The expanded result still
  needs to preserve order, and rebuilding those values on first use
  could cost much of the decode time the fix aims to save. Choose that
  representation and its fallback rules before implementation.
