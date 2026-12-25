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
    - 2026-12-25-contract-loss-reporting
next-spec: 2026-12-25-hosted-models-and-benchmarks
packages:
    - schematic-define
    - schematic-gen
    - schematic-runtime
    - schematic-definitions
    - schematic-schema
related:
    - 2026-12-25-repository-hosts
    - 2026-12-25-hosted-models-and-benchmarks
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

# Support multiple representations on one REST operation

One HTTP method and normalized path must still identify one endpoint.
Three independent limitations prevent faithful generated clients today.
Deliver and test each capability separately. Existing definitions that
select none of them retain their current signatures and wire behavior.

## Name a success enum independently

`Success::variant` names a case. The enclosing enum is always
`{Id}Response` in `schematic/gen/src/codegen/responses.rs`. OpenAI already
has a model named `CreateChatCompletionResponse`, so restoring its event
stream currently collides with that model.

Allow an optional endpoint-level name for a multi-shape success enum.
For example, an author could choose `CreateChatCompletionResult` and match
its JSON and stream cases. Preserve the operation ID, model, method, request,
declared error and existing variant names. Use the chosen name in generated
types, dispatch, return signatures, re-exports, examples and collision checks.

Reject invalid Rust identifiers, collisions across the module group and
an override on a single shape. Compile a generated chat call against both
content types, including its `[DONE]` terminator. Unnamed enums retain the
old default and collision diagnostic.

## Choose the request representation

`CreateImageEdit` in `schematic/specs/openai/openapi.yaml` offers both
`application/json` references and `multipart/form-data` uploads. Preserve
each supported media entry, its schema, required fields and encoding through
import, definition assembly, serialization and export.

The draft favors one typed body choice with one variant per encoding. The
caller supplies exactly one variant for this required body. Derive the
content type and multipart boundary from that choice. Validate only its
fields before sending. Reject duplicate media entries, contradictory headers
and a missing required body. Preserve existing single-body APIs and the ban
on GET bodies.

Send a reference and a file containing non-UTF-8 bytes to the same mock
`POST /images/edits`. Inspect JSON or multipart parts, filename, bytes and
boundary. Require one OpenAPI operation with both content entries and usable
Postman examples for each encoding. Report any unrepresentable alternative
explicitly. Do not silently retain only the first entry.

## Choose a response decoder

Bitbucket `GetSource` serves raw JSON files and paged directory listings
with identical media types. A JSON file containing `{}` can decode into an
empty listing. Expose explicit file and directory choices on that operation
while preserving automatic selection and `send_raw` for existing callers.

| Caller choice | Same successful `application/json` response | Paging |
| --- | --- | --- |
| File | Return the exact bytes even when they form a valid directory. | No pager. |
| Directory | Decode the declared listing and expose decoding failures to the caller. | Page `values[*]` using the directory continuation only. |
| Existing automatic selection | Preserve status, media, JSON discrimination and fallback rules. Document the JSON ambiguity. | Preserve the existing multi-shape restriction. |

Scope the choice to declared successful representations. A 404 must still
use the normal error path. Never guess from a suffix, retry a failed decode
as another variant or issue a probe. The selected directory view must
preserve the caller's credential and origin checks across pages.

## Acceptance

Round-trip the new optional facts through stored definitions. Test old
inputs without them. Keep `schematic/gen/src/validation.rs`'s route
uniqueness checks, including two definitions differing only by content type.
Compile positive fixtures for all three cases and negative cases for invalid
names, ambiguous bodies and paging a file. Test a two-page directory and a
JSON file at the same URL pattern.

Update `schematic/docs/responses-and-errors.md`, `schematic/docs/pagination.md`
and the generation and import guides. From `schematic/` run
`just import-openai`, `just generate`, `just migration-check`, `just test`
and `just test-schema`. Inspect Rust, OpenAPI and Postman and run Sniff's
Bitbucket tests. Public builder names and migration shims remain draft choices.

## Review source

See `schematic/reviews/2026-12-24-schematic-improvements/review.md`,
“Proposed features, in priority order” item 3 (“Support multiple encodings without duplicate routes”).
