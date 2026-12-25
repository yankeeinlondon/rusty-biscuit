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
next-spec: 2026-12-25-broker-management
packages:
    - schematic-runtime
    - schematic-define
    - schematic-gen
    - schematic-definitions
    - schematic-schema
related:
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

# Redact WebSocket credentials and support scoped REST sessions

A Samsung token marked `.secret()` is visible in generated debug output.
A Core REST login returns a cookie that callers cannot reuse through either
response metadata API. Preserve the metadata redaction guarantee. Deliver
socket formatting independently of the new, opt-in session behavior.

## WebSocket formatting

Carry secret annotations through `schematic/gen/src/ws_codegen/plan.rs`
into `generate_connection_param_struct` in `client.rs`. Generate safe
`Debug` for structs with secret query parameters. Preserve optionality,
`Clone`, existing `Default` availability, public field types and encoding.
Keep ordinary fields useful for diagnostics. Do not depend on names like
`token` to detect secrets.

Handwritten payloads require explicit protection. Cover Samsung's
`SamsungRemoteConnectData` and the Dock's `DockWsAuthMessage`. Check the
ElevenLabs `TtsInitMessage` key and Core and Integration auth `msg_data`
where credentials can appear inside raw JSON. Redact the sensitive field
as a whole if its internal structure is unknown. Preserve the serialized
payload and legitimate programmatic access.

Use a distinct sentinel for each credential. Test normal and alternate
`Debug` on both Samsung parameter structs, nested event and auth wrappers,
a required secret with an unrelated field name and an absent optional
secret. Capture the mock handshake and payload separately. Verify the
sentinel appears at the intended destination and never in the formatted
objects, connection diagnostics or captured logs.

## Opt-in REST session

Use `UnfoldedCircleCoreRest` as the first consumer. The draft proposes a
client-scoped session for one declared cookie, one login operation and one
logout operation. Default clients retain today's behavior. Sharing a transport
must never share a session across clients. Avoid a general browser cookie jar.

| Event | Session effect |
| --- | --- |
| Successful public login at the configured origin | Inspect eligible `Set-Cookie` headers before metadata redaction. Store only the named `id` cookie, retaining applicable expiry, path and secure restrictions. |
| Failed login, foreign redirect or unrelated response | Never install a cookie from that response. |
| Authorized protected call | Supply the cookie only when its policy permits that credential and origin, path and lifetime match. |
| Anonymous or public call, or different origin | Send no session cookie. Check each redirect hop independently. |
| Successful logout, explicit clearing or expiry | Remove the stored value. The next request cannot use it. |

Preserve per-call overrides and existing credential conflict checks. The
proposed order is explicit call credential, explicit client credential,
eligible session, environment, then the existing no-credential rule. Test
conflicting Basic and cookie credentials and a cookie-only logout. Document
how to use session mode without an incompatible client credential. Confirm
precedence and failed-logout handling before finalizing the public API.

## Acceptance and limits

Replay login → protected read → logout → read with a mock origin, an
independent client on the same transport and a second origin. Include a
replaced cookie, an expired cookie, an unrelated cookie and a failed login.
Capture the outbound cookie only on authorized requests. Confirm that
`.full()` and `send_raw` still redact `Cookie` and `Set-Cookie`, including
on errors. Keep body bytes intact. This feature offers no blanket scrubbing
of arbitrary provider response bodies.

Check `schematic/runtime/src/raw.rs`, `redact.rs` and credential resolution,
`schematic/definitions/tests/api_policy.rs` and `ws_conformance.rs`.
Document opt-in, lifetime, origin rules and debug limits in
`schematic/docs/runtime/` and `schematic/docs/websocket-definitions.md`.
Run `just generate`, `just migration-check`, `just test` and `just test-schema`
in `schematic/`. Compare the generated surfaces and run the affected
Homelab tests. A redaction-only change must leave wire behavior intact.

## Review source

See `schematic/reviews/2026-12-24-schematic-improvements/review.md`,
“Proposed features, in priority order” item 1 (“Protect secrets and sessions”).
