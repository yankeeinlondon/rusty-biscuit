# The evidence authority

Evidence moves from Git notes to the bucket in one step, with no period in
which both are authoritative. Every caller that reuses or publishes
evidence (the pre-push hook, rigs, seeding, the planner, and the protected
workflows) is built for both paths and asks one document which to take
before it reuses anything or writes anything.

## What a caller does

```mermaid
flowchart TD
    A[Caller is about to reuse or publish] --> C{Storage configured?}
    C -->|no| N[notes: run the Git-note path]
    C -->|yes| R{Read rb/control/cutover.json}
    R -->|absent| N
    R -->|state notes| N
    R -->|state paused| P[paused: reuse nothing, publish nothing,<br/>keep recorded work locally]
    R -->|unreadable or invalid| P
    R -->|state r2| B[r2: use evidence-client only]
```

| Reading | Authority | Why |
| --- | --- | --- |
| no storage configuration | `notes` | the bucket cannot be authoritative for a caller that cannot reach it |
| document absent | `notes` | the bucket exists but was never activated |
| `state: notes` | `notes` | staged, not activated |
| `state: paused` | `paused` | the operator is draining and importing |
| `state: r2` | `r2` | activated |
| read failed, or the document is invalid | `paused` | an outage must neither reactivate the old path after cutover nor let staged code act before it |

In `paused`, readers schedule every cell they would otherwise reuse, and
producers record into pending bundles without uploading them. Local
execution constraints still apply in every state.

## The document

`rb/control/cutover.json` is a `cutover_state` document, version 1:

```json
{"kind":"cutover_state","reason":"import reconciled","schema_version":1,"state":"r2"}
```

Both members are required; `state` is `notes`, `paused`, or `r2`. Any other
shape, version, duplicate key, or trailing content is invalid and reads as
`paused`. Only the protected operator path writes it (**planned**: the
`operator` commands that pause and activate).

## How to read it

- Rust: `evidence_client::migration::read_authority(store, &keys)`, with
  `None` for an unconfigured caller. It never fails.
- Anything else: `evidence-client operator cutover --output json` (see
  `cli.md`), or `scripts/ci/evidence_client.py authority`, which answers
  `notes` without starting the binary when no storage is configured.
