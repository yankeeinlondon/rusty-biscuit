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
    - 2026-12-25-unfolded-circle
next-spec: 2026-12-25-local-inference
packages:
    - schematic-define
    - schematic-gen
    - schematic-runtime
    - schematic-definitions
    - schematic-schema
related:
    - 2026-12-25-local-inference
    - 2026-12-25-speech
    - 2026-12-25-devices
    - 2026-12-25-unfolded-circle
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

# Separate socket connections, readiness and message dispatch

A documented message group need not be a network address. A successful
upgrade may still require user approval. Either peer may initiate a request,
and many streams have no request/reply pairing. Keep those decisions
independent. Use the cases below to justify each addition to the definition
grammar and generated code.

## Logical groups on one connection

Let authors attach group labels to messages on an existing endpoint.
Expose them in generated documentation and AsyncAPI without creating extra
dialable paths, client instances, duplicated message definitions or separate
correlation state. A missing label preserves current behavior.

Use `UnfoldedCircleCoreWs` as the fixture. One `/ws` upgrade carries
integration requests, profile replies and events. The Core documentation
labels must never become paths. The separate `UnfoldedCircleIntegrationWs`
service still accepts `/intg`. The immediate Core correction can ship with
ordinary documentation before this feature.

## Readiness without a challenge

Allow a definition to opt into a readiness callback without `AuthFlowHints`.
Reuse the bounded setup stage and preserve the mandatory callback for actual
challenge flows. An opted-in endpoint must never report `Ready` while
approval is outstanding. Leave endpoints without either behavior unchanged.

1. Complete the upgrade and any opening write. Run the callback within the
   existing `handshake_timeout`.
2. For `SamsungSmartTvRemote`, wait for `ms.channel.connect`. Treat explicit
   denial as terminal and report timeout through the existing handshake
   failure path. Define how unrelated frames observed during setup reach
   consumers and test that they are delivered once.
3. Allow application traffic only after success. Run the check on each
   reconnect. Do not replay commands lost on a previous connection.

Test delayed approval, saved-token approval, denial, timeout and reconnect.
Assert no early key on the wire. Recheck Core and Dock challenge setup and
plain connections. Samsung requires neither a challenge nor a correlation ID.

## Requests initiated by a host

Extend `.responds_with` validation to server requests with a client reply
on a host-capable endpoint. Preserve client-relative direction, ID field
hints and typed response selection. Reject an absent reply, wrong direction,
missing hints or a link without an ID-bearing exchange. Leave send-only
messages and ordinary dispatch available.

A generated Integration host must be able to send `get_version` and await
`version` on one accepted connection while serving a remote request. Test
the same numeric ID used in opposite directions and on a second connection.
Match the expected response selector, ID type and value within that connection
and direction. An unrelated event cannot consume a pending request.
Timeout, cancellation, send failure and disconnect release capacity. No
pending request survives into a replacement session. Keep `get_device_state`
send-only with an independent state event.

## Conditional extensions for event streams

Validate these two proposals independently. Neither is a prerequisite for
the three socket capabilities above.

- **ElevenLabsTTS selectors.** Prototype top-level Boolean equality and
  field presence beside string equality. Distinguish `true` from `"true"`
  and a missing field from one present with null. Preserve the most-specific
  match, reject ambiguous overlaps and retain the fallback rule. Test an
  audio frame, a final frame, a combined frame and an unrelated object.
  Prefer provider-level decoding if aliases and typed validation fully
  resolve the case. No correlation for chunks.
- **OllamaNative terminal errors.** Prototype an explicit alternative end
  condition on an already successful NDJSON response. A decoded provider
  error line is delivered once as a typed item and ends the stream. Closing
  after it produces no extra `EndedEarly`. Closing without either that item
  or `done: true` still does. Keep final statistics, ordinary malformed-frame
  handling, SSE sentinels and declared HTTP failures unchanged. Never infer
  this policy from an arbitrary field named `error`.

## Acceptance

Use `schematic/define/src/websocket/` and `schematic/gen/src/ws_codegen/`
for the socket contracts. Keep HTTP stream changes in the existing response
model and `schematic/runtime/src/stream.rs`. Round-trip old and extended
definitions and verify supported AsyncAPI import/export. Document any
losses. Run mock tests for both roles, including the existing
`schematic/schema/tests/ws_correlation.rs`, `ws_handshake.rs`,
`ws_session.rs` and `streaming_providers.rs` suites.

Update `schematic/docs/websocket-definitions.md` and the affected runtime
codec guidance. From `schematic/` run `just generate`, `just migration-check`,
`just test` and `just test-schema`. Check `ws_conformance.rs`, generated
artifacts and the affected Homelab and integration-helper tests.

## Review source

See `schematic/reviews/2026-12-24-schematic-improvements/review.md`,
“Proposed features, in priority order” item 5 (“Separate socket transport from protocol behavior”).
