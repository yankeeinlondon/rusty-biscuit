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
    - 2026-12-25-socket-and-stream-behavior
next-spec: 2026-12-25-devices
packages:
    - schematic-definitions
    - schematic-schema
    - model-citizen
related:
    - 2026-12-25-socket-and-stream-behavior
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

# Separate native and compatibility contracts for local inference

Three clients share concepts like models and embeddings but speak different
protocols. A native LM Studio model list currently fails to decode, and a
valid Ollama embeddings result can fail because it lacks a completion count.
Correct those workflows before adding operations.

## LmStudio

Use `schematic/definitions/src/lmstudio/` for the six native v1 operations.
Pin the provider examples identified in the review and exercise each sequence
through generated calls.

| Workflow | Request and response contract | Regression check |
| --- | --- | --- |
| Chat | Accept `input` as text or a typed array, `max_output_tokens` and `previous_response_id`. Constrain temperature to 0–1 inclusive in the request model. | Test both input forms, reject out-of-range values locally and omit obsolete `messages` and `max_tokens`. Decode JSON and SSE, retaining the `chat.end` aggregate. |
| List → load → unload | Read `models[*].key` from `GET /api/v1/models`. Place load settings at the top level. Unload by the returned `instance_id`. | Use distinct model and instance values so that passing the key to unload fails. |
| Download → status | Accept quantization and decode the job ID and byte counters. Poll `GET /api/v1/models/download/status/{job_id}` with a string path and no body. | Assert the encoded job ID, progress and completion. An already-downloaded result requires no poll. |

`model-citizen/lib/src/scanner/lmstudio.rs` fetches `/v1/models` and reads
`data[*].id`. Preserve that compatibility response for the scanner, for
example by giving native models distinct names. Verify metadata enrichment
still works. Avoid accepting both envelopes indiscriminately on a native call.

Keep bearer delivery explicit. Correct the module's `LM_API_TOKEN` advice
to agree with `schematic/docs/generation/generated-clients.md`. With only
that variable set, assert no Authorization header. With an explicit token,
assert exactly one bearer header. Environment fallback would change where
secrets are sent and needs a separate decision.

## OllamaOpenAI

Give embeddings a usage type that decodes
`{"prompt_tokens":2,"total_tokens":2}`. Keep chat and completion accounting
intact. Pin that exact object inside a valid `/v1/embeddings` reply.

After the fix, support batch embeddings, content parts, tool declarations
and tool-call deltas. A tool-only SSE chunk must survive without text.
Verify that `[DONE]` closes the stream without yielding another item. Model
single-model retrieval and Responses against their own versioned examples
before reusing any chat types.

## OllamaNative

- Migrate `CreateModel` from `name`, `modelfile` and `path` to `model` with
  `from` or `files` and typed customization options. Show both migration
  examples. Pin both sources and test progress as newline-delimited JSON
  (NDJSON) and the single JSON result with streaming disabled.
- Add `/api/embed` with scalar and batch inputs, dimensions, truncation and
  a matrix reply. Verify row count and order for two inputs. Keep the
  singular `/api/embeddings` migration and deprecation separate. Add version
  lookup.
- Extend chat with tools, calls, thinking and structured schema output. Keep
  final chunk statistics. Distinguish an HTTP failure, a terminal NDJSON
  error followed by close and a premature close with no terminal record.
  Only the first uses a declared HTTP error table. Coordinate generic stream
  termination support with `2026-12-25-socket-and-stream-behavior`.

## Acceptance

Check methods, body fields, headers and decoding against local mocks in
`schematic/schema/tests/`, including `streaming_providers.rs`. From
`schematic/` run `just generate-one lmstudio`, `just generate-one ollama-native`
and `just generate-one ollama-openai`. Either Ollama key must preserve both
clients, `NativeRequest` and `OaiRequest`, and reproduce the same shared Rust,
OpenAPI and Postman artifacts. Run `just migration-check`, `just test`,
`just test-schema` and Model Citizen's scanner tests. Document renamed fields,
the status call's new argument and both streaming termination rules.

## Review source

See `schematic/reviews/2026-12-24-schematic-improvements/review.md`,
“Local inference”.
