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
    - 2026-12-25-secrets-and-sessions
next-spec: 2026-12-25-contract-loss-reporting
packages:
    - schematic-definitions
    - schematic-schema
    - homelab
    - unfolded-integration-helper
related:
    - 2026-12-25-secrets-and-sessions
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

# Align Unfolded Circle sessions and socket routes with the pinned protocols

The four contracts under `schematic/specs/unfolded-circle/` are the baseline
for `schematic/definitions/src/unfolded_circle/`. Correct the Core connection
address and login policy first. Record firmware differences by version.
The 11 existing Core REST routes match the pinned paths. Completing all 314
operations is outside scope.

## UnfoldedCircleCoreWs

`UCR-core-asyncapi.yaml` describes one physical `/ws` connection. Replace the
four generated Core channels with one. Retain integration, profile and event
group names in documentation or forwarding helpers. Map existing callers to
`CoreWs` and remove tests that require four network addresses. One mock
upgrade must carry integration traffic, `get_profiles` → `profiles`,
subscriptions and `entity_change` events. Retain generic fallbacks.
No Core client may dial `/intg`, `/profiles`, `/events` or `/ws/ws`.

The authentication request needs an `id`. Direct setup sends must supply it.
Generated correlated sends must put exactly one effective ID on the wire.
Preserve `req_id` and `code` on the typed result. The setup callback must
check the echoed ID and distinguish 200 from 401 even though both messages
have the same name. Test rejection and mismatched IDs before readiness.

## UnfoldedCircleCoreRest

`UCR-core-openapi.yaml` defines the following session sequence under `/api`.

1. Public `POST /pub/login` sends the JSON credentials without inherited
   Authorization or cookie. Decode `ApiResponseMessage` using wire `code`
   and `message`. A successful response can set cookie `id`.
2. Protected requests accept Basic or the session cookie. Exercise Basic
   explicitly. Existing environment names alone do not enable a policy.
   Decide environment delivery separately and verify firmware support
   before withdrawing existing bearer access.
3. `POST /pub/logout` overrides the policy to cookie only. Assert the
   outgoing `id` and empty 200 response. Clear the session and prove the
   next protected call cannot reuse that cookie.

Use `2026-12-25-secrets-and-sessions` for opt-in cookie reuse. Test automatic
reuse separately from explicit cookie credentials. Keep `Set-Cookie`
redacted in `.full()` and `send_raw`. Reuse the corrected response envelope
for matching declared errors only after testing their status and body.

Migrate `QueryLogsText` from text to a media-selected text or JSON
`SystemLogEntry[]` result. Test both with the same `GET /system/logs`.
Expose optional `p` (0–8), `limit` (0–10000), comma-separated `s` and
`boot_ids`, `from`, `to` and `q`. Test both bounds and invalid values.
The pinned prose gives conflicting defaults for an omitted header. Capture
negotiation before choosing a request header or claiming a default.

Expose restore `merge`. Accept resource types of length 1–32, including
`BtDeviceProfile`. Declare remaining path parameters on those operations
and avoid a closed enum. Prioritize public health/version, resource lists
and backup snapshots for further coverage.

## UnfoldedCircleDockWs

Use `UCD2-asyncapi.yaml` to add a send-only application ping. Assert the
complete frame `{"type":"dock","msg":"ping"}` without a command or ID.
The generic response can receive pong. Neither frame should create or
resolve a pending request. Preserve uncorrelated post-connect authentication,
test a 401 rejection and redact the token in `DockWsAuthMessage` debug output.

Keep the optional challenge feature bitmask, including unknown bits. Add
typed system info, IR send and port mode over the flattened envelope. Verify
the wire fields stay at the root. Retain a send-only path for commands that
reboot or suppress acknowledgments.

## UnfoldedCircleIntegrationWs

Keep the Integration driver's real `/intg` endpoint and both roles.
`UCR-integration-asyncapi.yaml` lists these additional exchanges.

| Driver sends `kind=req` | Remote returns `kind=resp` |
| --- | --- |
| `get_version` | `version` |
| `get_supported_entity_types` | `supported_entity_types` |
| `get_configured_entities` | `configured_entities` |
| `get_localization_cfg` | `localization_cfg` |
| `get_runtime_info` | `runtime_info` |

Dispatch by `kind` and `msg` in each direction. Test simultaneous driver
and remote requests interleaved with bidirectional events. A driver request
must never reach the client response fallback. Use explicit send and dispatch
until host correlation is available in `2026-12-25-socket-and-stream-behavior`.
Keep the existing remote-initiated response matching working.

Model `get_device_state` as send-only followed by a state event. Add driver
metadata and typed setup and entity commands, migrating conversions in
`homelab/unfolded-integration-helper/src/envelope.rs`. Verify actual connect
and disconnect payloads before making `msg_data` optional across events.

## Acceptance

Pin mock REST exchanges and socket transcripts for the success and failure
cases above. Update `schematic/definitions/tests/api_policy.rs` and
`ws_conformance.rs`. Run `just generate` in `schematic/` and inspect Rust,
OpenAPI, Postman and AsyncAPI. Verify one Core channel and a separate
Integration channel. Run `just migration-check`, `just test`,
`just test-schema` and affected Homelab and integration-helper tests.

## Review source

See `schematic/reviews/2026-12-24-schematic-improvements/review.md`,
“Unfolded Circle”.
