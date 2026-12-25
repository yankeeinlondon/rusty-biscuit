---
kind: feature
created: 2026-12-25
status: draft-spec
area: schematic
reviewed: false
review-iterations: 0
clarified: false
implemented: false
depends-on: []
next-spec: 2026-12-25-request-and-response-alternatives
packages:
    - schematic-define
    - schematic-gen
    - schematic-definitions
related:
    - 2026-12-25-hosted-models-and-benchmarks
    - 2026-12-25-local-inference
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

# Report contract loss from import through generation

Regenerating an unchanged client can reproduce the same omission forever.
The OpenAI overlay deliberately collapses imported responses, while the
LM Studio definition advertises a credential source that its effective
mapping disables. Let a maintainer see which fact changed, where it changed
and whether the difference is intentional.

## Comparison boundaries

Extend the existing import and validation paths in
`schematic/gen/src/import_pipeline.rs`, `validation.rs` and `diagnostics.rs`.
Compare facts at the source operation, imported definition, effective
definition after overlays, and each requested Rust, OpenAPI or Postman
output that can represent the fact. Read the final output or its emitted
representation so a dropped field during export is observable.

Use the registry API and endpoint ID for attribution. Retain source method,
normalized path and operation identity through exclusions and merges. Keep
sibling clients distinct even when their OpenAPI routes merge. A handwritten
API starts at its definition. A run without a supplied source can check
later stages only and must indicate the missing comparison.

| Fact | Example finding | Negative control |
| --- | --- | --- |
| Request media | `CreateImageEdit` loses multipart during import. | JSON and multipart survive on one method/path. |
| Success selection | `CreateResponse` loses `text/event-stream` in the overlay. | `GetResponse` gains SSE, which is an addition. |
| Declared error | `DeleteEval` loses JSON 404 in the overlay. | An operation with no source table is unchanged. |
| Pagination | A collection with identified cursor metadata explicitly disables continuation. | A root array with no paging evidence creates no inferred warning. |
| Credential fallback | `LM_API_TOKEN` is advertised but the effective mapping supplies no bearer variable. | Explicit-only auth with no advertised fallback is consistent. |

Compare success status, media, framing and shape, and error status and body
kind. Preserve evidence for documented union restorations. Use structured
environment declarations and effective mappings. Prose-only claims need
an explicit test or documentation review. Never inspect live credential
values. Group existing unchecked-composition warnings by operation without
changing the underlying validation policy.

## Output and exceptions

Reuse `ValidationDiagnostic` attribution and severity. Include a stable
category, stage, missing fact and a specific remedy in both human and
machine-readable output. For example, a maintainer should be able to find
`OpenAI / DeleteEval / overlay / missing HTTP 404 JSON` without diffing
the generated client. Sort results deterministically and distinguish an
unsupported output capability from an accidental omission.

Allow a documented exception for a specific operation, stage and fact.
Keep the reason visible in the report. An exception for 404 cannot hide a
newly lost 429 or another endpoint. Identify stale exceptions after recovery.
Treat the pinned Assistants and Threads exclusions and beta merges as
deliberate transformations. No catalog-wide suppression.

The draft recommends warning on newly detected loss during adoption,
preserving existing hard validation errors. A future blocking policy requires
a separate decision. The comparison never repairs definitions, enables
authentication or changes generated types.

## Acceptance

- Test each row with a minimal source or definition and a single deliberate
  loss. Include one output-only mutation, one documented exception, one stale
  exception and a no-loss round trip. Verify stage attribution in serialized
  diagnostics.
- Reconcile the reviewed OpenAI baseline of six imported SSE alternatives
  and 14 endpoint error tables with the overlay, including any migrations
  already made. Verify the 288 → 258 outbound route accounting and preserve
  57 pagers. Restoring `CreateResponse` or `DeleteEval` must remove only the
  corresponding loss. Repeated runs on identical inputs give the same report.
- Explain source availability, exception scope and severity in
  `schematic/docs/generation/validation.md`. Exercise `just import-openai`,
  `just generate`, `just migration-check`, `just test` and `just test-schema`
  from `schematic/`. Reporting alone must leave generated artifacts unchanged.

## Review source

See `schematic/reviews/2026-12-24-schematic-improvements/review.md`,
“Proposed features, in priority order” item 2 (“Report contract loss”).
