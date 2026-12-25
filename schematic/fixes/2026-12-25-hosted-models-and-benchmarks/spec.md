---
kind: fix
created: 2026-12-25
status: draft-spec
area: schematic
reviewed: false
review-iterations: 0
clarified: false
implemented: false
depends-on:
    - 2026-12-25-contract-loss-reporting
    - 2026-12-25-request-and-response-alternatives
next-spec: 2026-12-25-reusable-parameters
packages:
    - schematic-definitions
    - schematic-schema
    - schematic-define
    - schematic-gen
related:
    - 2026-12-25-contract-loss-reporting
    - 2026-12-25-request-and-response-alternatives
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

# Recover hosted model and benchmark contracts

The catalog can request streams that its client then buffers, ask the Hub for
a file at a metadata URL, and reject valid benchmark records with null scores.
Ship each provider independently. Use one streaming operation and one exact
HTTP failure to establish the migration pattern before widening either.

## OpenAI

The pinned `schematic/specs/openai/openapi.yaml` has 288 outbound operations.
The 23 excluded Assistants and Threads operations and seven merged beta pairs
explain the 258 routes. Preserve those choices, the beta inputs, 57 pagers and
their effective bounds. The 16 incoming webhook operations are candidates for
event models and examples only, outside the outbound count.

Change the importer or `schematic/definitions/src/openai_pagination.rs`.
The overlay currently keeps one success and clears all declared errors.
Replace its blanket assertions with per-operation expectations.

1. **Streaming pilot.** Restore JSON and server-sent events (SSE) on
   `CreateResponse`. Decode `BetaResponseStreamEvent` incrementally. Test a
   JSON reply, multiple events, a terminal event and stream closure. Keep
   `GetResponse`'s added SSE shape and `GetConversationItem`'s restored
   `ConversationItem` union.
2. **Error pilot.** Restore only `DeleteEval`'s JSON 404 initially. Verify
   typed failure, successful deletion and an undeclared status through the
   ordinary HTTP error path. Review the other imported error tables by status
   before changing additional `CallError<NoDeclaredError>` signatures.
3. **Remaining alternatives.** Migrate `CreateSpeech`, `CreateTranscription`,
   `CreateImageEdit`, `CreateImage` and `CreateChatCompletion` individually.
   Test buffered and streamed content on each. Test chat's `[DONE]` separately
   from Responses termination. Chat needs a generated success name distinct
   from the existing `CreateChatCompletionResponse` model. Image edits need
   both JSON references and multipart uploads on one route. These two parts
   depend on the corresponding capabilities of
   `2026-12-25-request-and-response-alternatives`.

Inventory lost alternatives and unchecked composition warnings by operation
at every import. Promote recurring inline objects to usable models before
narrowing the API-wide opt-in. Use `2026-12-25-contract-loss-reporting` when
available. Show explicit bearer configuration in examples. Setting
`OPENAI_API_KEY` alone must leave the client anonymous.

## Anthropic

In `schematic/definitions/src/anthropic/`, make `first_id` and `last_id`
nullable on `ListModels`. Page `data[*]` as `ModelInfo`. Forward requests
send `after_id` from `last_id`, backward requests send `before_id` from
`first_id`. Test each direction independently and stop on `has_more=false`
even for an empty page with two null IDs. Adopt `limit` with default 20 and
maximum 1000. Reject 1001 before sending.

Constrain request temperature to 0–1 inclusive through Schemars. Keep the
version header, JSON, SSE and `message_stop`. Capture `request-id` and add
a shared JSON error set including 429 and 529. Distinguish an HTTP error
before streaming from an error event after the first chunk. Describe coverage
as Messages, token counting and model lookup. A later Message Batches workflow
should exercise submission, status and streamed JSON Lines results.

## HuggingFaceHub

The definition in `schematic/definitions/src/huggingface/mod.rs` joins
browser and download routes to an `/api` base. The draft favors a host-root
base and explicit `/api` metadata paths. Document removing the trailing
`/api` from overrides and test a proxy prefix. If existing overrides must
stay unchanged, isolate downloads in a sibling client before migration.

- Fetch a model README at `/org/name/resolve/main/README.md`. Reuse that
  operation for the model card. Verify dataset prefixes separately. Test
  nested file paths and a slash-containing revision encoded as one segment.
  No redirected storage request may carry the Hub token.
- Replace model, dataset and Space `/blob/` lookups with the SDK's paths-info
  request. Pin the method, path, submitted paths and response shape. Decode
  each tree as tagged file and directory entries with `path`, `oid` and
  optional LFS details. Preserve `rfilename` on repository sibling records.
- Expose search and author inputs on supported catalogs. Follow verified
  `Link` continuations on catalogs, trees and commits. Replace the speculative
  commit page rule in the coverage tests. For discussions start `p` at zero
  and stop at the returned count. Test two requests and no third request
  for each strategy. Leave unverified user routes unpaged.

## ArtificialAnalysisData

Add the free `/api/v2/language/models/free` contract alongside the six
`/api/v2/data/…` operations. A v1 retirement notice cannot settle the latter's
availability. Require route-specific evidence before removal. Keep paid access
a separate decision and retain attribution and `x-api-key`.

Decode tier, index version, pagination and data. Accept null scores and absent
paid or retired metrics, including pricing and medians. Expose `performance_v3`.
Use one-based `page` over `data[*]` with `pagination.has_more` where verified.
Test two pages, a null score and a missing paid field. Extend verified free
media rankings to speech recognition, music and video with and without audio.
Use Data's own error model, epoch reset headers via `RateLimit` and `Retry-After`.

## ArtificialAnalysisCritPt

Keep `EvaluateCritPt` as the single grading operation. Use string-keyed maps
for `generation_config` and `batch_metadata` and serialize empty metadata as
`{}`. Reverse the omission test in `schematic/schema/tests/artificial_analysis_client.rs`.
Require at least one submission through Schemars. The guide and reference
differ on batch completeness, so defer any fixed size until verified.

Register `RateLimitError` for exact 429. Test JSON `retryAfter`, header
`Retry-After` and a distinct 403 approval failure. Keep the human-readable
reset separate from Data's epoch rule. Document approval, attribution, the
default ten daily requests and caller-selected timeouts. Never automatically
replay a grading POST after an ambiguous timeout.

## Acceptance

Use `definition_type!` for new nominal models and simplify routine manual
registrations only as those models change. Pin minimal provider-shaped mock
exchanges for each migration, including the negative and terminal cases above.
Update `schematic/definitions/tests/pagination_coverage/others.rs` and totals,
`api_policy.rs` and affected consumer tests. In `schematic/` run
`just import-openai` then `just generate`. Compare the import, overlay, Rust,
OpenAPI and Postman, including both Artificial Analysis clients. A second run
must reproduce the same output. Run `just migration-check`, `just test` and
`just test-schema`.

## Review source

See `schematic/reviews/2026-12-24-schematic-improvements/review.md`,
“Hosted models and benchmarks”.
