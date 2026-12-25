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
    - 2026-12-25-socket-and-stream-behavior
packages:
    - schematic-definitions
    - schematic-schema
    - homelab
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

# Validate device commands and wait for Samsung approval

Eversolo represents state changes as GET requests. Samsung can accept a
socket upgrade while approval is pending on the TV. In both cases transport
success alone tells a caller too little about the outcome. Preserve the
device protocols and test the observable behavior through Homelab.

## SamsungSmartTvRemote

First protect the token on both socket channels. Generated connection
parameters currently derive `Debug` over values marked `.secret()`. Use the
generator fix in `2026-12-25-secrets-and-sessions` and cover the handwritten
`SamsungRemoteConnectData` separately. A sentinel must reach the intended
handshake query and survive inbound decoding. It must be absent from normal
and pretty debug output, including the enclosing event.

`homelab/lib/src/samsung_tv.rs` promises to wait for approval but sends keys
as soon as the transport connects. Enforce the following sequence for initial
connections and reconnects, including requests with a saved token.

| Received by the client | Observable behavior |
| --- | --- |
| Socket upgrade or unrelated event | Send no key. Continue waiting within the setup deadline. |
| `ms.channel.connect` | Make the connection usable and send the requested key once. |
| `ms.channel.unauthorized`, `ms.error`, timeout or close before approval | Report the failure and send no key. |
| New connection after loss of an approved one | Wait for fresh approval. Never replay a previous key. |

Use a bounded readiness callback as described in
`2026-12-25-socket-and-stream-behavior`. Avoid inventing a challenge or
request ID. Test delayed approval and denial on a mock socket by inspecting
outbound traffic before and after the event.

Capture an `ed.installedApp.get` reply before declaring its selector and
list envelope. Reuse `SamsungInstalledApp`. Decode the inner JSON of Art Mode
events and surface malformed data, denial and error cases. Preserve fallback
handling for unknown events. A query helper must receive and return its
matching data before closing. Show the migration for callers of send-only
helpers that currently return `()`.

## SamsungSmartTv

Declare nonempty string `path_param` inputs for `app_id` on launch by ID,
status, close and install, and `app_name` on launch by name. Reject empty
values before I/O, including default-constructed requests. Accept dotted
package IDs and encode `My App` as `My%20App` exactly once.

Preserve optional device fields and the empty-success behavior for commands.
Retain Homelab fixtures for 200 with and without a body, 204 and text 404.
Verify error media across firmware before typing 404 or changing the
`CallError<NoDeclaredError>` conversion. Describe install as a request that
can prompt the viewer. Installed-app discovery stays on the remote socket.

## Eversolo

Keep the 24 GETs and their exact spellings, including `changVUDisplay`.
Mark the 16 state-changing operations with
`RetryGuidance::new([], false, 1, Backoff::None)?`. Check a toggle such as
`MusicPlayOrPause` and a read such as `MusicGetState` independently. Guidance
is descriptive. A timeout must not trigger an automatic second toggle.

Use required `ParamDef` inputs. Accept integer 0 or 1 for `isMute` and
nonnegative volume and seek milliseconds. Test both mute values, 2, zero
and negative levels and offsets. Leave device-specific maxima and available
tags to device state. Mark `RemoteInputText.text` secret and prove it is
redacted from diagnostics while reaching the intended request.

Offer a checked helper on `StatusResponse` that treats `status == 200` as
success and preserves other status values as application failures. Test two
HTTP 200 replies with different payload statuses and retain access to the
raw response. Verify alternate discovery paths on firmware before adding any.

## Acceptance

Exercise `homelab/lib/src/eversolo.rs` and the Samsung wrapper. Update
`schematic/definitions/tests/ws_conformance.rs`, generated-client validation
and socket fixtures. Run `just generate` from `schematic/`, inspect Rust,
OpenAPI, Postman and AsyncAPI, then run `just migration-check`, `just test`,
`just test-schema` and the affected Homelab tests. Record the firmware
version for captured behavior and remove credentials from fixtures.

## Review source

See `schematic/reviews/2026-12-24-schematic-improvements/review.md`,
“Devices”.
