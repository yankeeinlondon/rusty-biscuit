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
next-spec: 2026-12-25-unfolded-circle
packages:
    - schematic-definitions
    - schematic-schema
    - schematic-define
    - schematic-gen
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

# Correct EMQX session, publish and paging behavior

Target the EMQX 5.8.6 dashboard, publish and clients contracts linked in the
review. `EmqxBasic` exposes 36 operations. `EmqxBearer` shares those through
`build_common_endpoints` and adds login and logout. Make shared corrections
once in `schematic/definitions/src/emqx/` and prove them under both policies.

## Session boundaries

Fix login first. A stale `EMQX_TOKEN` must never be sent to establish a new
session. Migrate the required logout body separately and show the changed call.

| Operation | Expected exchange with `EMQX_TOKEN` set | Export |
| --- | --- | --- |
| `Login` | `POST /api/v5/login` sends username and password in JSON. Mark it `.public()`. No Authorization header, even with a configured client credential. | OpenAPI `security: []` and Postman `noauth` |
| `Logout` | `POST /api/v5/logout` sends bearer and `{"username":"operator"}` together. Decode empty 204. | Bearer only, including the merged OpenAPI operation |
| `ListClients` | The Basic client sends the API key and secret as Basic. The bearer client sends its token. | Both choices on the shared operation |

Test policy resolution with `schematic/definitions/tests/api_policy.rs`.
Neither session method belongs on the Basic client. Inspect merging before
changing export code. Fix the merge only if the per-operation choices are lost.

Extend login decoding with role, version and typed license edition. Give
session 401 replies their own `code` and `message` model. Verify the separate
`code` and `reason` contract before using `types/common.rs`'s `ErrorResponse`
elsewhere. Keep dashboard accounts distinct from MQTT authenticator users.

## Publish requests and results

Replace `PublishBatchBody { messages }` with a root `Vec<PublishBody>` for
`PublishBulk`. `Publish` still sends one object. Group MQTT properties under
`properties`. Constrain QoS through Schemars on the registered item so both
operations reject 3 locally, including a bad second item. Accept 0, 1 and 2.

Declare JSON successes selected by exact 200 and 202 statuses in
`endpoints/messaging_endpoints.rs`. A mixed 202 bulk response is a successful
HTTP exchange. Preserve the input order, matched IDs and unmatched reasons.
Never infer delivery of every message from the status. Show callers how to
replace an empty result with a match on the new result and inspect each item.

Test one ordinary publish and a mixed batch under each policy. Add typed 400
and 503 failures in a separate migration, with an undeclared status as a
control. Check the decoded result and the status retained by `.full()`.

## Collections and subscriptions

Page `ListClients` over `data[*]` using `page`, `limit` and `meta.hasnext`.
Return two pages without `meta.count`, preserve the limit and credential,
and stop on false. Verify each of `ListAlarms`, `ListSubscriptions`,
`ListTopics`, `ListRetained`, `ListRules` and `ListBanned` with a versioned
example before adopting any strategy. Resolve whether `ListAuthUsers`
returns a root array or an envelope. Record unresolved cases as unpaged
with the missing evidence in the coverage tests.

Return the documented subscription data on individual operations and add
batch subscribe and unsubscribe only with matching request and response
fixtures. Keep deployment-specific differences explicit.

## Acceptance

Update both rows and totals in `schematic/definitions/tests/pagination_coverage/`.
Run `just generate-one emqx-basic` and `just generate-one emqx-bearer` from
`schematic/`. Either key must reproduce both clients and the same shared
OpenAPI and Postman surfaces. Check generated calls against a local broker
mock and run `just migration-check`, `just test` and `just test-schema`.

## Review source

See `schematic/reviews/2026-12-24-schematic-improvements/review.md`,
“Broker management”.
