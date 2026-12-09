# Traces and Logging

Claudine produces structured JSONL logs for every wrapped session and dispatched event. These logs live under `~/.claudine/logs/` with one file per calendar day (`YYYY-MM-DD.jsonl`).

## Wrapper Environment Variables

When Claudine operates as a wrapper (`claudine <provider>`), it injects several environment variables into the provider process before spawn:

| Variable | Description |
|----------|-------------|
| `AGENT` | Provider name (e.g., `codex`, `claude`) |
| `YOLO` | `true` or `false` — whether the launch requested the provider's permission bypass (`--yolo`/`-y`, `CLAUDINE_YOLO`, or a composition document's effective `yolo: true`) |
| `INTERACTIVE` | `true` or `false` — whether the session is interactive |
| `AGENT_PARAMS` | JSON array of provider-specific argv tokens |
| `CLAUDINE_SESSION_ID` | UUID for the current wrapped session |
| `CLAUDINE_PID` | Claudine's own process ID at wrapper startup |
| `PACKAGE_AREA` | Monorepo package area, when resolvable |
| `PACKAGE` | Monorepo package name, when resolvable |

### `CLAUDINE_PID`

`CLAUDINE_PID` is Claudine's own process ID. It is set in the provider environment **before** spawn so the provider and downstream consumers (logs, reports) can correlate back to the wrapper process.

### The provider's process ID (`agent_pid`)

There is no `AGENT_PID` environment variable: Claudine never injects one into the provider environment and never reads one. The provider's process ID is the immediate child PID returned by `std::process::Command::spawn()`, known only to Claudine **after** a successful spawn, and it is recorded as the `agent_pid` field of the log records described below.

A composition document reads the same two IDs through expressions, not the environment: `current.claudine_pid` and `current.agent_pid`. Those are read from the running Claudine process and the current attempt's provider, never from `CLAUDINE_PID` or `AGENT_PID`; see [Context Variables — Process IDs in `current`](state-management/context-variables.md#process-ids-in-current).

## PID Fields in JSONL Logs

Wrapped session lifecycle records carry two PID-related fields:

- **`env.claudine_pid`** — present on wrapper-emitted records. Derived from `CLAUDINE_PID` or the wrapper's own process ID.
- **`agent_pid`** — present only after a successful provider spawn. Omitted from raw JSONL when no child PID is available.

Report and query outputs expose a stable nullable `agent_pid` field, where `null` means no provider child PID was available for that row.

## Steering Audit Records

Every steering request — a manual `claudine steer` send or an automatic
repetition warning — is recorded in its own daily file,
`~/.claudine/logs/steering/YYYY-MM-DD.jsonl` (local date). The subdirectory
keeps these records out of `claudine logs` ingestion, which reads only the
files directly under `~/.claudine/logs/`. Files are append-only and are kept
until you delete them; there is no automatic retention.

The owning execution's steering controller writes these records for every
request it receives, including ones it refuses before delivery (busy, stale,
duplicate). A requester routing through the local daemon writes none. See
[Steering Routing](steering-routing.md). A send that
[`claudine steer`](../cli/steer.md) refuses before routing it (an unknown or
unavailable target, an interruption without consent, or a cancelled prompt)
reaches no owner, so it leaves no audit record; the command's own output is
the only report.

> **Planned:** automatic repetition warnings, the second producer of
> requests. `claudine steer` is implemented.

### What a record holds

Each line is one JSON object with `"record": "steering"`, a `schema` version,
a UTC `timestamp`, the `request_id`, and a `kind`:

| `kind` | Written when | Fields |
| --- | --- | --- |
| `request` | before delivery | `target`, `execution` (managed targets), `origin`, `opportunity` (automatic), `operation`, `provider`, `conversation`, `generation`, `profile`, `mechanism`, `consent`, `may_interrupt`, `message`, `message_bytes` |
| `result` | after delivery returns | `mechanism`, `outcome`, `receipt`, `interruption` (`cancellation` and `replacement` separately), `error`, `provider_echo` |
| `late_result` | an outcome arrives later | same fields as `result`, correlated by `request_id` |

```json
{"record":"steering","schema":1,"timestamp":"2026-09-28T17:02:11Z","request_id":"…002a","kind":"request","target":"managed:…0007","origin":"manual","operation":"interrupt_then_submit","message":"Use password=**** and GITHUB_TOKEN=****","message_bytes":58,"may_interrupt":true}
{"record":"steering","schema":1,"timestamp":"2026-09-28T17:02:12Z","request_id":"…002a","kind":"result","outcome":"partial_interruption","receipt":"unknown","interruption":{"cancellation":"established","replacement":"unknown"},"error":"replacement rejected: '****' is not a command"}
```

(Abbreviated: real records contain full IDs and every field, with `null` for
values that do not apply.)

`message` is the **full** message with recognized secrets replaced by `****`
(see [Secret Recognition](secret-recognition.md)); `message_bytes` is the size
of the original. Email addresses and paths are kept. `error` and
`provider_echo` pass through the same message-aware redaction, so an error
that repeats a secret from the message is masked too. The original text never
reaches a record, a trace, or a rendered error: it exists only in memory for
delivery to the agent.

### Auditing never changes delivery

```mermaid
sequenceDiagram
    participant Caller
    participant Audit as steering::audit
    participant Log as steering/YYYY-MM-DD.jsonl
    participant Agent as delivery path
    Caller->>Audit: audited_send(request)
    Audit->>Log: request record (masked)
    Note over Audit,Log: a write failure is noted and ignored
    Audit->>Agent: original message, exactly once
    Agent-->>Audit: result, error, echo
    Audit->>Log: result record (masked)
    Audit-->>Caller: delivery result, redacted error and echo, audit failures
    Agent-->>Caller: later outcome
    Caller->>Audit: late.record(outcome)
    Audit->>Log: late_result record (same request_id)
```

If a record cannot be written — no home directory, a read-only disk, a file
where the directory should be — Claudine emits a warning that names only the
failure kind, returns the delivery result unchanged, and does not retry,
resend, interrupt, or stop the agent. A late outcome is only ever appended as
a `late_result`; it is never a new send, and a late outcome for a different
request is refused rather than recorded under this one.
