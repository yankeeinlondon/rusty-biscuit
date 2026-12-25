---
kind: fix
created: 2026-12-25
status: draft-spec
area: schematic
reviewed: false
review-iterations: 0
clarified: false
implemented: false
depends-on: []
next-spec: 2026-12-25-secrets-and-sessions
packages:
    - schematic-definitions
    - schematic-schema
    - biscuit-speaks
related:
    - 2026-12-25-secrets-and-sessions
    - 2026-12-25-reusable-parameters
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

# Fix ElevenLabs voice paging and speech stream completion

A second voices request can fetch the first page again. A valid socket
completion can be discarded or decoded as a chunk with no fields. Fix these
two silent failures before migrating the usage and error signatures.

## ElevenLabs

`ListVoices` must send `next_page_token` to `GET /v2/voices`. Keep
`page_token` as the Rust alias for the initial wire correction in
`schematic/definitions/src/elevenlabs/endpoints/voices.rs`. Test the existing
one-shot setter before adopting the query inputs. Then declare a resumable
collection in `schematic/definitions/src/elevenlabs/mod.rs`. Page `voices[*]`
from the response's `next_page_token` with `has_more`, default size 10 and
maximum 100. Expose `total_count` as information only.

1. Return a first page with `has_more=true` and opaque token `a+/=`. Assert
   that page two carries one `next_page_token=a%2B%2F%3D`, no `page_token`
   and the original size.
2. Change `total_count` and return `has_more=false` with a leftover token.
   Assert no third request. A missing continuation must never restart page
   one. Check that size 101 fails before sending.
3. Adoption removes the old setters. Test one request with
   `.after(token).page_size(10).fetch_page()` and traversal with `.pages()`.
   Migrate the manual loop in
   `biscuit-speaks/lib/src/providers/cloud/elevenlabs.rs` in the same change.
   Preserve its aggregate voice list, first reported total and error handling.
   Keep history's cursor and shared voices' page numbers independent.

Deprecate `GetUsageStats` and require integer `start_unix` and `end_unix`
in milliseconds. Verify both values on the legacy request. Describe the
call-site migration. Treat self-serve usage by product and enterprise
workspace analytics as separate replacement contracts.

Expose `output_format` on supported speech routes using the spellings of
`OutputFormat` in `types/common.rs`, e.g. `mp3_44100_128`. Preserve buffered
bytes, streaming bytes and newline-delimited timestamp frames. Introduce a
typed 422 on a streaming route separately and prove that a rejection before
the first audio byte produces an HTTP error without opening an audio stream.
Check downstream `CallError<NoDeclaredError>` conversions.

## ElevenLabsTTS

Accept snake_case and existing camelCase responses in
`schematic/definitions/src/elevenlabs/types/websocket.rs`. Include
`context_id`, `is_final`, `normalized_alignment` and the nested
`char_start_times_ms` and `char_durations_ms` fields. Keep serialization
decisions independent of inbound aliases.

| Mock frame or sequence | Expected outcome |
| --- | --- |
| `{"is_final":true}` and `{"isFinal":true}` | Both deliver single-context completion. |
| `{"context_id":"c","is_final":true}` | Only context `c` finishes. Keep the camelCase equivalent working. |
| Alignment with character timing arrays | Preserve the times and normalized alignment in either spelling. |
| `{}` or an unrelated object | No successful empty audio chunk. Require audio, completion, alignment or a recognized error. |
| Initialize A, initialize B with settings, interleave audio, close A, continue B | The second initialization is repeatable. Closing a context leaves the socket usable until socket close. |

Preserve socket open and close messages. Extend multi-context handshake
inputs for verified language, alignment and inactivity options. Keep
correlation off since one input may produce many chunks.

## Acceptance

Capture the opening JSON and HTTP upgrade separately for **each** channel.
The single-context definition binds `xi-api-key` in the opening message.
The multi-context definition has no such binding. The examples in the review
use `xi_api_key`. Verify each channel before changing credential placement
or spelling. Check redaction independently from delivery.

Update `schematic/definitions/tests/pagination_coverage/others.rs`, totals,
`ws_conformance.rs` and `schematic/schema/tests/ws_runtime.rs`. Run
`just generate` in `schematic/`, inspect Rust, OpenAPI, Postman and AsyncAPI,
then run `just migration-check`, `just test`, `just test-schema` and the
Biscuit Speaks provider tests. Preserve existing camelCase fixtures.

## Review source

See `schematic/reviews/2026-12-24-schematic-improvements/review.md`,
“Speech”.
