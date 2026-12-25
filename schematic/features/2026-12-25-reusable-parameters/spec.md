---
kind: feature
created: 2026-12-25
status: draft-spec
area: schematic
reviewed: false
review-iterations: 0
clarified: false
implemented: false
depends-on:
    - 2026-12-25-repository-hosts
    - 2026-12-25-speech
next-spec: 2026-12-25-socket-and-stream-behavior
packages:
    - schematic-define
    - schematic-gen
    - schematic-definitions
    - schematic-schema
related:
    - 2026-12-25-repository-hosts
    - 2026-12-25-speech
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
        )
    reviewed: boolean
    reviewed-by: string
    reviewed-on: date
    review-iterations: number(integer)
    clarified: boolean
    implemented: boolean
    implemented-by: string
---

# Reuse query choices and derive paging documentation

Authors currently repeat enum spellings and copy page-size descriptions
between operations. A GitHub Boolean also has special semantics because
sending either value requests recursion. Give each case an explicit authoring
rule while keeping current wire names, Rust aliases and existing call patterns
for definitions that opt out.

## Shared scalar choices

Allow several REST query parameters to refer to one named scalar enum.
Use ElevenLabs `OutputFormat` from
`schematic/definitions/src/elevenlabs/types/common.rs` as the first example.
A value selected once by a caller must work on two supported speech calls.
Both must send `output_format=mp3_44100_128` for the corresponding variant.
Keep exact serialized spellings, including names specified with Serde.
Do not infer them from the Rust variant identifier.

Resolve the nominal type through the definition context. Validate that its
schema is a usable scalar choice with unambiguous values. Reject missing
registrations, incompatible types and conflicting names during validation.
Keep existing per-request inline enums and array encoding intact. Test that
a plain Rust alias such as `git_ref` continues to send wire `ref`.

## Presence-only flags

Today an optional Boolean sends false when set to false. Preserve that
behavior by default. Offer an explicit presence-only mode for optional
query flags. The draft recommends a no-argument enable method for new flags
to avoid representing a misleading false. For existing GitHub callers
retain the Boolean setter and reject explicit false before I/O with omission
guidance. The direct `constant(true)` fix can ship first.

| Input | GitHub recursive request | Ordinary Boolean control |
| --- | --- | --- |
| Omitted | No key | No key |
| Enabled | Exactly one `recursive=true` | Send true |
| Explicit false | Reject locally on the retained setter | Send false |

Reject a presence-only declaration on a required input or non-Boolean
parameter. Document how to request a shallow tree and ensure examples leave
the flag unset by default. Gitea's ordinary Boolean remains unchanged.

## Derive values from the resolved strategy

Generate size documentation from the effective `PageSize` after inheritance
and overrides. Preserve the author's description of purpose. Eliminate
duplicated numeric claims on the migrated parameters. Distinguish the
server default, the default sent by the client and the maximum. Never insert
a server default into an otherwise omitted query.

| Operation family | Wire size key | Expected documentation |
| --- | --- | --- |
| GitHub lists | `per_page` | Server default 30, maximum 100 |
| Bitbucket lists | `pagelen` | Server default 10, maximum 100 |
| Gitea tree | `per_page` | Use the tree override without borrowing the normal `limit` key. |
| ElevenLabs voices | `page_size` | Server default 10, maximum 100 |

Preserve ordinary setters on unmanaged parameters. For adopted inputs
retain one-request access through `.page_size(n).fetch_page()` and traversal
through the existing controls. Keep bounds validation and resumable cursor
requirements unchanged.

## Acceptance

Test definition serialization, generated Rust request and call types,
OpenAPI and Postman. Include a shared enum value, independent Rust alias,
ordinary false, invalid flag declaration, inherited strategy and override.
In a fixture, change one default and check every generated description
without changing a setter or emitted request. Validate requests against a
mock and retain existing compile-fail pager cases.

Update `schematic/docs/definition-builders.md`, `schematic/docs/pagination.md`
and `schematic/docs/generation/request-side.md`. Run `just generate`,
`just migration-check`, `just test` and `just test-schema` from `schematic/`.
Run affected Sniff and Biscuit Speaks provider tests. Avoid a general
schema-expression language or automatic changes to unrelated parameters.

## Review source

See `schematic/reviews/2026-12-24-schematic-improvements/review.md`,
“Proposed features, in priority order” item 4 (“Make repeated parameters easier to maintain”).
