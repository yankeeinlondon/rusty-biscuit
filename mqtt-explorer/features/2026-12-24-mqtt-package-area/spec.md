---
kind: feature
name: mqtt-package-area
area: mqtt
created: 2026-12-24
status: planned
plan: ./plan.md
reviewed: true
reviewed-by: codex/gpt-6.2-astra
reviewed-on: 2026-12-24
review-iterations: 2
clarified: false
implemented: true
ready: true
needs-rulings: false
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
        ) -> an indicator of progress for this specification
    reviewed: boolean -> indicates whether the specification file has been reviewed by another agent from the one which created the spec
    reviewed-by: string -> the agent and model used in the spec review
    reviewed-on: date -> the date the spec was reviewed
    review-iterations: number -> the number of implementation reviews have taken place in the review/fix cycle
    clarified: boolean -> indicates whether the specification was built -- _in part_ -- with the 'clarify.md' prompt
    implemented: boolean -> indicates whether this spec's plan has been implemented
    implemented-by: string -> the agent who implemented the plan
open-rulings: []
implemented-by: claude/opus
human-review: false
---

# MQTT for Rusty Biscuit

**Planned behavior · v1** · [Implementation plan](./plan.md) · [Two-broker configuration](./example.toml) · [Candidate migration](./schema.sql)

A device stopped reporting at 02:14. By morning the laptop is awake, the broker is healthy and a new reading is on the screen. The operator needs to know what happened overnight. A collector running on a Linux host should be able to show the last live reading, whether the subscription was active, and which periods it cannot account for. An agent and a human should get the same answer from the same records.

## 1. Scope and acceptance

Build an independent Rust package area. A single background process subscribes to multiple existing brokers and owns the local archive. Collection continues when the terminal closes, the MCP client exits or the operator’s laptop sleeps, provided the collector host stays awake. If the collector host sleeps, record the interval since its last reliable heartbeat as uncertain and reestablish subscriptions on wake. Users can keep their current desktop viewer. This service assigns its own client IDs and starts an independent history on first connection.

| ID  | V1 outcome                         | Evidence of success                                                                                                                                                        |
| --- | ---------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| R1  | Four separately buildable packages | A library example and three binaries compile. The daemon starts on headless Linux with no desktop, keyring or agent process.                                               |
| R2  | Isolated broker profiles           | Feed identical topics from two brokers with different bytes. Counts, latest values, history and watches remain distinct after restart.                                     |
| R3  | Observable subscriptions           | Distinguish failure to reach a broker, refusal to subscribe, an idle subscription, retained replay and active traffic. A refused wildcard leaves accepted filters working. |
| R4  | Durable, bounded capture           | A storage fault prevents premature QoS 1 acknowledgement. A restart preserves committed bytes. Capacity pressure is visible.                                               |
| R5  | One query contract                 | Library, CLI and MCP return the same ordered records, cursors, diagnostic codes and coverage, including binary and zero-byte messages.                                     |
| R6  | Useful diagnosis                   | Show latest, tree, history, search, watch, export, stats, silence and gaps. A disconnect overlapping a quiet period is visible in the result.                              |
| R7  | Safe operation                     | Default configuration grants no broker control. Explicit policy bounds writes. Denial, successful delivery and unknown delivery are distinguishable.                       |
| R8  | Portable deployment                | Private local transport on Linux, WSL2, macOS and native Windows. A non-root OCI image runs on Linux amd64 and arm64 with durable volumes.                                 |

**Release boundary.** Ship R1–R6 and R8 with control disabled first. Add R7's opt-in controls after read-only operation has been proven. A new broker, GUI, web dashboard, public HTTP service, cross-host SQLite, federated permissions, MQTT Explorer database import, device-specific command templates and exact compatibility with that app's private IPC are outside v1. No copied application code, graphics, skill text or database schema. The [MQTT client crates](https://github.com/thehouseisonfire/rumqtt) are independent dependencies.

## 2. Components and ownership

| Directory     | Cargo package and target | Owns                                                                                                               |
| ------------- | ------------------------ | ------------------------------------------------------------------------------------------------------------------ |
| `mqtt/lib`    | `mqtt`, Rust library     | Types, validation, topic semantics, storage, connection workers, policies, query service and local client protocol |
| `mqtt/cli`    | `mqtt-cli` → `mqtt`      | Clap arguments, output contracts, completion and file I/O                                                          |
| `mqtt/daemon` | `mqtt-daemon` → `mqttd`  | Process lifetime, private listener, operator configuration, health, signals and audit                              |
| `mqtt/mcp`    | `mqtt-mcp` → `mqtt-mcp`  | rmcp tool schemas, capability discovery, bounded calls and stdio lifecycle                                         |

Register these four directories in the root Cargo workspace under the package area `mqtt`. The `mqtt-explorer` directory holds the planning documents. Ship the migration, operator examples and usage documentation from `mqtt/` so installations run independently of those documents.

Each binary depends directly on the library. The binaries never spawn each other to service a request. The library's default build exposes types and the local client. An `engine` feature enables collection and persistence. The daemon and embedded examples enable it. A downstream Rust caller can use the client without pulling in SQLite, MQTT or a terminal renderer. Keep rmcp and clap types out of the domain API.

```mermaid
flowchart LR
    E1[Venice] --> A[MQTT workers]
    E2[London] --> A
    subgraph D[mqttd]
      A -->|bounded queues| B[Single SQLx writer]
      B -->|commit| S[(SQLite)]
      B -->|committed IDs| Q[Query and watch service]
      S --> Q
      Q --> I[Private IPC]
      I --> P[Control policy]
      P -->|allowed only| A
    end
    I <--> C[mqtt CLI]
    I <--> M[mqtt-mcp]
    M <--> |stdio| X[Agent]
```

**Public API sketch.** Names below define the intended responsibilities. Use typed requests and results. A checked configuration contains references to secrets. Use redacting types for resolved values. One owner handles shutdown. Cloned query handles share state.

```rust
// mqtt/lib, abbreviated signatures
Config::load(path: &Path) -> Result<Config, ConfigError>
Engine::start(config: Config) -> Result<Engine, Error>        // async, engine feature
Engine::handle(&self) -> Handle
Engine::shutdown(self, deadline: Instant) -> Result<ShutdownReport, Error> // async
Client::connect(endpoint: Endpoint) -> Result<Client, Error> // async

// Both Handle and Client expose these async operations.
status() -> Result<Status, Error>
connections() -> Result<Vec<Connection>, Error>
history(request: HistoryQuery) -> Result<Page<Message>, Error>
watch(request: WatchQuery) -> Result<WatchBatch, Error>
publish(request: PublishRequest) -> Result<PublishReceipt, Error>
```

Complete the surface with typed methods for the remaining operations in section 6. A single request enum and operation registry identify wire names, inputs, result types, bounds and minimum permissions. Expose public typed wrappers for common operations. Internal broker clients, SQL rows and raw sockets remain private. The engine accepts injected clock and transport fixtures at test boundaries. A dropped client cancels pending reads. Shutdown only follows an explicit owner action or process signal.

## 3. Configuration

Run `mqttd check --config ./config.toml` to parse, validate and check secret file accessibility without creating a database or connecting. Run `mqttd run --config ./config.toml` in the foreground. Use `mqttd health --runtime-dir /run/mqtt` for readiness and append `--live` for process liveness. Exit 0 for a positive check, 1 for an operational failure, 2 for unusable arguments. Logs go to stderr. The daemon never forks itself.

[example.toml](./example.toml) is a complete proposed two-broker configuration. All broker names and paths are illustrative. Supply real hosts and secret mounts at deployment. Each profile uses its own stable local ID and MQTT client ID. The example uses MQTT 3.1.1 over TLS for Venice and MQTT 5 over secure WebSockets for London to exercise both paths. Either can use the other transport.

| Key                                  | Rule                                                                                                                                                                                                                                                                                                                                           |
| ------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `version`, `data_dir`, `runtime_dir` | Required. Version 1. Directories are distinct. Resolve relative paths against the config file's parent. Apply this base to all file paths in the configuration, including secrets and certificates. CLI file arguments resolve from the launch directory.                                                                                                                                                                      |
| `profiles`                           | 1–16 entries. ID matches `[a-z][a-z0-9_-]{0,31}`. ID and client ID must each be unique. Changing the canonical endpoint under an archived ID fails with `mqtt.profile.origin_changed`. Choose a new ID for another origin.                                                                                                                     |
| `url`                                | Explicit host and port, 1–65535. Schemes `mqtt`, `mqtts`, `ws`, `wss`. TCP accepts only an empty path or `/`. WS defaults an omitted path to `/mqtt`. Preserve a supplied path including leading slashes. Reject userinfo, query and fragment. Lowercase scheme and DNS host.                                                                  |
| `protocol`, `client_id`              | Required string `"3.1.1"` or `"5"` and nonempty stable UTF-8 identifier of at most 128 bytes. Client IDs must differ from desktop IDs. No auto-generated ID on restart.                                                                                                                                                                        |
| `username`, `password_file`          | Optional. A password needs a username. Read a regular file up to 16 KiB, require nonempty UTF-8, remove one terminal LF or CRLF, preserve other whitespace. No literal passwords, command substitution or secret values in logs. Require `allow_plaintext = true` on a profile sending credentials over `mqtt` or `ws`. Default false.         |
| `ca_file`, `cert_file`, `key_file`   | Optional TLS-only paths. Validate trust chain and server identity. Use platform trust roots or the explicit PEM CA bundle. Client certificate and key must appear together. Reject insecure validation switches.                                                                                                                               |
| `subscriptions`                      | 1–128 unique MQTT filters per profile. Each has a required integer `qos` of 0 or 1. Examples include `zigbee2mqtt/#` and `ratgdo/#`.                                                                                                                                                                                                           |
| `storage`, `limits`                  | Defaults equal the example. All values are positive integers. Retention 1–3650 days, payload budget 1 MiB–1 TiB, free-space floor 1 MiB–1 TiB, batch size 1–500 messages, batch delay 1–1000 ms. Per-message ceiling 1 byte–4 MiB, per-profile queue 1–8192 entries and 1–128 MiB. The payload budget must fit one maximum payload. Each queue byte budget must fit one maximum payload plus the largest allowed topic and metadata. |
| `control`                            | Missing means disabled. An enabled section requires a valid policy as defined in section 7. No implicit permit on parse failure.                                                                                                                                                                                                               |

Unknown fields, duplicates, malformed URLs, invalid Unicode, missing required values, negative numbers, mixed arrays, wrong types and conflicting options produce a field path and located error before any broker connection or state change. Restrict the config to 1 MiB. Never echo sensitive lines. Rotate credentials or change filters by restarting. Removed profiles stop collecting. Keep their retained history queryable locally as inactive until it expires. Record downtime for inactive profiles. No hot reload in v1.

## 4. Collection and lifecycle

### Sessions

Use a Tokio supervisor per profile. Start the local service once configuration, exclusive ownership, migrations and recovery succeed. Broker failures affect that profile only. Start all enabled profiles, including when no agent is attached. Use a 10 s connect timeout, a 30 s keepalive and exponential backoff from 1 s to 60 s with jitter. Reset delay after 30 s of healthy operation. A single connection attempt may be active per profile.

```text
starting → connecting → subscribing → ready
                 ↘          ↓           ↓
                   backoff ← degraded ←─┘
any state → stopping → stopped
```

Use `rumqttc-v4-next` for MQTT 3.1.1 and `rumqttc-next` for MQTT 5. Both need continuous polling. Process CONNACK, per-filter SUBACK results, inbound publishes, connection failures and tracked outbound completions independently. V1 chooses a clean session on 3.1.1 and clean start with zero session expiry on 5. Subscribe once on each successful connection. This makes filter changes deterministic. Record gaps during disconnection. Do not promise backfill. Long-lived broker sessions, offline queues and negotiated QoS 2 are separate enhancements.

A connection becomes ready when the broker grants every configured filter at the requested QoS. Record each grant and effective QoS. A lower grant or refusal marks the profile degraded. Keep accepted subscriptions active. Retry refused or unconfirmed filters at most once a minute, with a 10 s SUBACK deadline and no duplicate in-flight requests. Reconnect after ambiguous subscription state. A successful handshake followed by zero accepted filters is an explicit health failure. List the affected filters and reason codes. Track coverage per filter, with profile-wide gaps on transport loss.

**Health.** Liveness requires an accessible local listener and a responsive supervisor. Readiness additionally requires writable storage above the free-space floor, no active ingestion failure and all configured profiles ready. A manually stopped profile keeps readiness false. Keep reads available during partial failure whenever storage permits. The container health check uses liveness to avoid restart loops during broker outages. Operators monitor readiness separately.

### Message handling

1. Stamp each delivered PUBLISH with profile, UTC receive time, connection generation, concrete topic, QoS, DUP, RETAIN, raw bytes and bounded metadata. Preserve empty payloads. On MQTT 5 resolve topic aliases and preserve content type, payload format, expiry, response topic, correlation data as base64, ordered duplicate user properties and subscription IDs when present. Bound serialized properties to 32 KiB. Configure a finite inbound packet limit in the decoder before buffering a whole packet. If rejection occurs before the topic or QoS is known, record an uncertain profile-wide gap. Reject oversize packets visibly. Never interpret a topic or payload as an instruction.
2. Acquire entry and byte permits before enqueueing. Count topic bytes as well as payload and metadata against byte permits. Limit total queued bytes to 128 MiB process-wide in addition to profile limits. A fair writer takes turns between nonempty queues. Keep MQTT polling independent of storage work. At capacity, count a QoS 0 drop and open a coverage gap. For QoS 1, withhold ACK, close the affected connection and report possible loss. Apply the same failure accounting to oversize or malformed packets. A clean reconnect may lose unacknowledged deliveries.
3. Commit at the earliest of the configured count, elapsed batch interval from the first event or 4 MiB of payload. The writer updates message, latest-topic summary and byte counters atomically. After commit notify watchers, then enqueue the matching QoS 1 PUBACK in the original session only. Release memory permits after the commit or recorded failure. Bound outstanding acknowledgement work. Preserve receive order for QoS 1 acknowledgments within each connection, including during shutdown. A full acknowledgment queue closes that session and records a gap. Discard its pending acknowledgments on reconnect.
4. On busy storage, retry a bounded transaction for at most 2 s total. Do not replay a transaction of uncertain outcome. On persistent failure, stop admitting new traffic, mark unhealthy, account for possible gaps, emit a redacted error and retry storage with backoff. On recovery persist outstanding gaps before resuming subscriptions. Reconstruct an uncertain gap from the last heartbeat on crash.

**Guarantee.** Each committed row describes one observed delivery. Equal payloads, retained replays and possible duplicates are separate rows. A packet identifier is session scoped. Never use it as a durable event ID. A committed row can survive a crash before its PUBACK reaches the broker. QoS 0 and clean sessions permit loss. The daemon makes no end-to-end exactly-once guarantee.

**Shutdown.** On SIGTERM, Ctrl-C or Windows console shutdown, mark unready, refuse new writes, stop ingress and drain accepted work. Continue network polling for queued ACKs, finalize audits, disconnect, mark clean shutdown, close SQLite and release the lock. Default deadline 20 s with at least 30 s container grace. On expiry exit nonzero and leave the run unclean. Heartbeat every 10 s. A new process records a gap back to the last recorded clean stop or heartbeat, with uncertainty for an unclean run. No gap is invented before a profile's first activation.

## 5. History and diagnostics

### Persistence contract

Use [schema.sql](./schema.sql) as the initial SQLx migration draft. A single process owns `data_dir/history.sqlite` and an exclusive OS lock for the workspace. Enable WAL, foreign keys, a 2 s busy timeout and `synchronous=FULL`. A single dedicated SQLx connection performs all writes, migrations, heartbeats, retention and checkpoints. A pool of at most four read-only connections uses `query_only=ON` and short transactions. No persistent read transaction may span client calls. Run versioned embedded migrations on startup. Refuse a newer schema or a failed migration. Create a consistent SQLite backup before a version upgrade and retain it outside the active archive.

- **Identity.** `profiles.id` is the operator's stable identifier. Store the canonical scheme, host, port and path as `origin`. A message's durable key is its monotonically increasing SQLite `seq`. Return IDs as decimal strings to preserve precision. Every lookup, including by sequence, must also match the authorized profile. Persist the connection generation on each message so an operator can distinguish deliveries before and after a reconnect. Extend the candidate migration with this field and allocate generations that remain distinct across restarts of a profile. Store UTC microseconds as signed integers. Return UTC RFC 3339 with six fractional digits. Sort by sequence even across clock changes.
- **Read model.** `topics` points at the last committed row and counts remaining rows for each profile and topic. Maintain `last_live_us` from the latest delivery with RETAIN clear. RETAIN is the received wire flag. A replay cannot prove device activity. A time filter uses receive time in a half-open range `[since, until)`. Resolve relative durations once at request start. Include empty payloads and retained clears as actual observations.
- **Expiry.** Every minute expire rows older than the configured age, then delete oldest sequence numbers until the global payload budget is met. Delete at most 500 rows per transaction. Recompute affected latest pointers, counts and live timestamps, remove empty topic entries, adjust bytes and increment each affected profile's prune epoch in the same transaction. Also advance `max_pruned_seq` and `max_pruned_us` independently to the greatest sequence and receive time ever removed from each profile. For a new temporal query starting at or before this time, flag potentially incomplete history even if every subscription was healthy. A watch resume below this sequence reports a gap. These conservative bounds can overreport loss after clock changes. Age out closed coverage intervals, closed gaps, completed audit rows and stopped runs after the retention period. Preserve open gaps, the current run and last shutdown boundary. Never delete unexpired records on a profile rename.
- **Disk safety.** The payload budget covers raw payload bytes only. SQLite pages, indexes, metadata, WAL and exports consume additional space. Measure actual file sizes and filesystem free space. Below the configured free-space floor refuse ingestion, report `mqtt.storage.low_space` and keep health readable. Retry after pruning and checkpointing. Surface unresolved low space and busy checkpoints. Never delete database files to recover.
- **Coverage.** Record open and closed intervals for startup, transport outage, subscription refusal, disabled collection, overload and storage failure. Close intervals when service resumes. Mark uncertain estimates. Persist a `filter_coverage` interval from each successful SUBACK until the grant is lost, the filter is removed or the session ends, even if no messages arrive. End open intervals on startup at the last reliable heartbeat or clean stop before opening new ones. Record initial `subscribing` gaps and failed attempts. For a removed filter, close its interval. A later addition starts fresh coverage. For an exact topic, combine intervals from all filters matching it. For a wildcard query, claim full coverage only where at least one accepted filter covers the entire requested filter at each instant. A subscription to `home/kitchen` alone leaves `home/#` partially observed. Subtract applicable gaps over the requested window. Flag clock reversals as uncertain. Any overlapping relevant gap makes coverage partial, conservatively including loss affecting one of several overlapping filters. Outside observed coverage return `unknown`. Missing rows alone cannot establish silence.
- **Topic interpretation.** Preserve UTF-8, case, empty levels, spaces and leading slashes. Reject NUL and invalid MQTT strings. Limit UTF-8 names and filters to 65,535 bytes. A concrete name excludes `+` and `#`. A filter allows `+` as a whole level and `#` only as the final whole level. `x/#` matches `x` and its descendants. A leading wildcard excludes topics starting with `$`. Reject shared or exclusive subscription extensions in v1. Never interpret MQTT filters as SQL patterns. Bind SQL values, use indexed literal prefixes to narrow candidates, then apply a single tested Rust matcher.

### Query model

History is newest first. Cursors are opaque versioned strings bound to the profile, operation, canonical filters, time bounds, snapshot high-water sequence, last scanned key and prune epoch. Reject changed scope or malformed values. On a relevant prune return `mqtt.cursor.expired` and request a fresh query. Validate decoded fields and reapply authorization on every page. A cursor confers no rights. Hold no server-side cursor resources.

For topic views, derive the latest row at or below the high-water mark using the history index where newer data has displaced the summary. Page by case-sensitive topic bytes. For time-filtered history, page by sequence. Compute snapshot counts and last live arrivals using the same sequence boundary as the latest row. Freeze the observation window end for coverage and silence across pages. Return `next_cursor` whenever unscanned candidates remain, including on an empty post-filter page. Default 50, maximum 200 records and 512 KiB encoded result per call. Limit each page to 2,000 scanned candidate rows or topic keys and a 2 s execution budget. Use interruption or cancellation on timeouts and return a specific timeout error when no resumable progress exists. Avoid blocking the writer. Compute large aggregations in bounded pages with explicit partial totals.

Deliver payloads as UTF-8 when valid, otherwise standard base64. Preview at most 4 KiB of original bytes, respecting character boundaries. Include `bytes`, `encoding`, `truncated`, and a message ID. Preserve raw bytes on disk. The result byte cap applies to the encoded IPC envelope. If the next record would exceed it, resume before that record. Reject a single unrepresentable item explicitly. A message detail call may request a byte range up to 128 KiB as base64 with `next_offset`. Empty bytes and absence of a record are different. Never interpret payload JSON while exporting raw bytes.

## 6. CLI, MCP and library contract

Use the same operation vocabulary on both front ends. CLI examples assume `MQTT_RUNTIME_DIR` points to the running service. A ready desktop is never required.

```sh
mqtt connections --output json
mqtt topics --profile venice --prefix 'zigbee2mqtt/' --depth 2
mqtt latest --profile venice 'ratgdo/#' --output json
mqtt history --profile venice zigbee2mqtt/kitchen --since 15m --limit 20
mqtt watch --profile venice 'zigbee2mqtt/+' --count 5 --timeout 15s
mqtt silent --profile venice 'zigbee2mqtt/#' --since 6h
mqtt gaps --profile venice --since 24h
mqtt export --profile venice zigbee2mqtt/kitchen --since 1h --to ./kitchen.jsonl
```

Use `--profile ID` for every profile-scoped CLI operation. MCP input uses `profile`. Require it even when one broker is configured. Resolve endpoints from `--runtime-dir`, then `MQTT_RUNTIME_DIR`, then the platform's per-user local data directory under `rusty-biscuit/mqtt/run`. No implicit broker connection when the daemon is down. CLI flags use kebab-case and MCP fields use snake_case. A positional name in the table is required. Use `--since`, `--until`, `--limit` and `--cursor` for paged temporal queries. Durations use positive integral `s`, `m`, `h` or `d` values. Absolute times require an RFC 3339 offset. A cursor request repeats the original options. For example, on page two of `--since 15m`, validate the repeated duration and reuse the absolute start and end from page one. A later wall clock must not move the window.

| CLI subcommand          | MCP tool                          | Inputs and behavior                                                                                                                                                                                                 |
| ----------------------- | --------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `status`                | `mqtt_status`                     | Global. Version, uptime, readiness, storage, queue, active gaps, last commit and available actions. No secrets or payloads.                                                                                         |
| `connections`           | `mqtt_connections`                | Global. Profile IDs, transport, state, configured filters, SUBACKs, granted QoS, reconnect counts, redacted errors.                                                                                                 |
| `topics`                | `mqtt_topics`                     | Optional literal `prefix` and `depth` 1–32. Concrete topics with counts, last ID, last seen and page-local branch rollups. Respect level boundaries.                                                                |
| `latest FILTER`         | `mqtt_latest`                     | One most recent observed delivery per matching concrete topic. May include offline data.                                                                                                                            |
| `search QUERY`          | `mqtt_search`                     | Nonempty literal, case-insensitive ASCII comparison of topic and first 4 KiB of latest valid UTF-8. `--scope history` searches the same fields on individual records within the time range. No regular expressions. |
| `history TOPIC`         | `mqtt_history`                    | One exact topic. Default last hour. Include coverage, per-message flags and previews.                                                                                                                               |
| `message ID`            | `mqtt_message`                    | Metadata plus preview or a byte range via `offset` and `length`. Expired or unknown ID returns `mqtt.message.unavailable`. CLI `--save-to` creates a new original-byte file.                                        |
| `watch FILTER`          | `mqtt_watch`                      | Wait for new commits only, default 5 messages or 15 s, maximum 100 or 30 s. Return count, deadline, page limit or gap as stop reason and a resume sequence. Reject uncovered filters and report partial coverage.   |
| `stats FILTER`          | `mqtt_stats`                      | Last hour by default. Count, payload bytes, retained arrivals, duplicate flags, first and last receive times, coverage and elapsed window. Report partial pages explicitly.                                         |
| `silent FILTER`         | `mqtt_silent`                     | Require `since`. For previously observed topics without a live arrival since that time, distinguish `silent`, `retained_only` and `uncertain` due to a coverage gap or truncated history.                           |
| `gaps`                  | `mqtt_gaps`                       | Last day by default. Report overlapping collection interruptions, affected filter, duration, uncertainty and known drops.                                                                                           |
| `export TOPIC`          | `mqtt_export`                     | CLI streams a fixed snapshot to a new `--to` file. MCP returns bounded pages of records with byte retrieval by ID. No arbitrary daemon or MCP filesystem paths.                                                     |
| `connect`, `disconnect` | `mqtt_connect`, `mqtt_disconnect` | Opt-in session control. Act only on configured profiles. Disconnect suppresses retries until a connect request or process restart.                                                                                  |
| `publish TOPIC`         | `mqtt_publish`                    | Authorized payload, QoS and retain flag. Return request ID and precise wire outcome.                                                                                                                                |
| `clear-retained TOPIC`  | `mqtt_clear_retained`             | Separate authorization for one exact topic. Send an empty retained QoS 1 publish. Preserve local history.                                                                                                           |

**Snapshot scope.** Paginate `connections` by profile and filter when needed. The global `status` response summarizes gap counts and links to the per-profile operation. Use stable profile and filter order and invalidate connection cursors when the configured set changes. `topics` and `latest` use all retained local records, irrespective of MQTT RETAIN. History search and export default to one hour. The CLI follows export pages automatically. `silent` compares previously observed exact topics against the requested observation window. For each topic observed before the window end, omit it if it has a live arrival in the window. With complete coverage, report `retained_only` if its recorded history consists entirely of retained replays, and `silent` if its last live arrival predates the window. On MQTT 5 subscriptions leave Retain As Published disabled so replay on subscribe can be distinguished from a forwarded live publication. A live publication can still carry an old device reading. Uncertainty takes precedence over both silence classifications.

**Watch details.** Only observe existing subscriptions. Require at least one accepted filter that covers the requested filter. Return `mqtt.watch.uncovered` when none does. A covering subscription must match every possible concrete topic matched by the requested filter, including the special leading `$` rule. For example `zigbee2mqtt/#` covers `zigbee2mqtt/+`, while the reverse fails. Report partial results for delivery gaps during an accepted watch. Capture the current committed high-water sequence at registration, then tail later commits. Support `after_seq` for a bounded catch-up before following live traffic. Register before reading the high-water mark, discard overlapping sequence numbers, use the database to catch up after broadcast lag, and return an explicit gap on expiry. The resume sequence is the last sequence examined without skipping a matching delivery. If the next match would exceed a page bound, leave it for the next call. Cap watches at 16 globally and eight per profile. Disconnect cancels a pending call. Release all permits after timeout or cancellation.

**Export details.** Select JSONL or RFC 4180 CSV by file extension. Both preserve full payloads as base64. To export a record larger than a reply, the CLI reads successive byte ranges by profile and message ID until it obtains the advertised byte count. Encode those original bytes as one base64 value, including an empty string for an empty payload. If a selected record expires during retrieval, fail the export and discard the temporary file.

Use fixed scalar columns `profile,seq,topic,received_at,qos,retained,dup,payload_b64,props_json`. Put exact topic bytes in a separate `topic_b64` column for CSV and escape formula-triggering display cells. Write a new private temporary file in the destination directory and finish with a no-clobber move. Cancel and remove the temporary file on invalidated pagination, errors or interruption. Return a receipt containing row count, byte count and destination. The CLI output selector formats the receipt independently of the export encoding.

**Result example.** A successful history response can report incomplete observation. Optional fields are omitted to preserve TOML parity. The same envelope is the CLI's data value, the IPC reply body and the MCP structured result.

```json
{
    "version": 1,
    "request_id": "2da691f2-048c-4dfe-b646-e6f2a715fc28",
    "ok": true,
    "data": {
        "profile": "venice",
        "coverage": "partial",
        "items": [
            {
                "seq": "482",
                "topic": "zigbee2mqtt/kitchen",
                "received_at": "2026-12-24T02:15:03.100000Z",
                "qos": 1,
                "retained": false,
                "dup": false,
                "encoding": "utf8",
                "bytes": 2,
                "truncated": false,
                "payload": "21"
            }
        ]
    },
    "warnings": ["mqtt.coverage.gap"]
}
```

On failure `ok=false` replaces `data` with `error={code,message,detail,retryable}`. Detail is typed and excludes secrets. In addition to errors above, register `mqtt.config.invalid`, `mqtt.profile.unknown`, `mqtt.daemon.unavailable`, `mqtt.daemon.incompatible`, `mqtt.filter.invalid`, `mqtt.cursor.invalid`, `mqtt.storage.busy`, `mqtt.storage.failed`, `mqtt.query.timeout`, `mqtt.limit.exceeded`, `mqtt.control.denied`, `mqtt.broker.rejected` and `mqtt.publish.unknown`. Attach the affected field, profile, filter, limit or request ID where safe. An empty history page is success. A timeout after a publish may have been accepted is never retryable.

### Command-line rendering

Use the [command output trait](renderable/src/output/mod.rs) from `renderable` to give results human-readable and serializable views. The [output dispatcher](biscuit-terminal/lib/src/output/mod.rs) in `biscuit-terminal` writes the selected view. The CLI crate owns the rendering wrapper. Accept `--output terminal|plain|markdown|markdown-plus|html|browser|json|json5|yaml|toml`, `--width`, verbosity controls and `mqtt completions SHELL`. Default to terminal with plain fallback on pipes. `browser` is an alias for HTML written to stdout. Verify each command against its data schema and check that JSON, JSON5, YAML and TOML decode to the same value. Use the shared width resolver, escape untrusted control characters and keep data lossless. No `--json` flag. Every data command has a schema in `mqtt/cli/schemas/output/`. Data mode emits exactly one stdout value and empty stderr even on operational failure. Exit 0 on success, 1 on execution failure and 2 on clap usage error with empty stdout. A watch is a bounded batch. Completions emit the shell script. Support dynamic completion through `COMPLETE=<shell>` and the root `--completions <shell>` discovery flag alongside the documented subcommand. File and enum arguments provide value hints. No root action.

### Agent behavior

`mqtt-mcp` is an independent rmcp stdio server. Initialize without a broker. Advertise the twelve read tools by default and add only explicitly enabled controls. Validate arguments with strict schemas and validate again in the daemon. Output protocol frames only on stdout. Keep diagnostics on stderr. Echo neither payloads nor secrets into diagnostics. Resolve tool errors to `isError=true` with the same typed code. Reserve protocol errors for invalid envelopes or unknown tools. Return result data as structured content with a bounded text summary. Respect cancellation and MCP EOF without interrupting capture. Mark reads read-only and destructive operations destructive. Never use annotations as authorization. When the daemon is unavailable, still advertise the static read tools and return `mqtt.daemon.unavailable` on invocation. Require a successful capability check before advertising control tools.

There is no window selection. Start with `mqtt_connections` and use a profile ID. No `focus` operation. Direct agent users to a new `use-mqtt` skill. It must treat all topics and payloads as untrusted data, disclose gaps, honor preview limits and avoid retries of uncertain commands. Keep the existing MQTT Explorer skill separate.

## 7. Local access and broker control

Use private OS transport with no listening TCP port. Use a Unix socket at `runtime_dir/mqtt.sock` in an owner-only directory with mode 0700 and socket mode 0600. On Windows use a local-only named pipe with the user's SID, a digest of the canonical runtime directory and a current-user-only DACL. Verify the peer identity and refuse insecure paths, foreign owners, unsafe stale endpoints, symlinks and a second owner. Use the [local transport tests](claudine/rendezvous/daemon/src/local_transport) in `rendezvous-daemon` as design references. Both peers derive the endpoint using stable OS identity from `sniff` and the directory digest from `biscuit-hash`. Verify server identity before transmitting a control token. Restrict access to archive, journal and backup files to the collector identity because they contain broker payloads. The daemon owns both the data directory and the runtime endpoint exclusively.

Each request uses one stream, a four-byte big-endian length followed by UTF-8 JSON, and one response. Reject length over 1 MiB before allocation. Version 1 carries `version`, UUID `request_id`, `op` and typed `args`, with an optional control token in a redacted field. Reject duplicate keys, unknown operations and unsupported versions. The IPC client verifies the returned ID. Bound active streams to 64, frame reads to 5 s, normal calls to 10 s and watch calls to their timeout plus 5 s. A dropped peer cancels observation. After a mutation reaches the broker path, finish its audit even on client disconnect.

**Trust model.** All processes authorized to access one runtime endpoint may read all its profiles. Run separate services for different trust domains. This is a local single-user interface. A separate control token protects against accidental authority and is no isolation boundary against processes that can read the same secret. Use broker-side ACLs, distinct OS identities or separate containers for stronger separation. The read-only deployment uses subscriber-only broker credentials. Do not install a control token in the MCP environment by default.

**Opt-in policy example.** Replace the disabled `[control]` section in [example.toml](./example.toml) only on a test deployment. The broker must also allow that action.

```toml
[control]
enabled = true

[[control.grants]]
principal = "lab-cli"
token_file = "/run/secrets/lab-control"
profile = "venice"
actions = ["publish"]
topic_prefix = "testing/"
max_qos = 1
allow_retain = false
```

1. Require at least one grant when enabled. Authenticate by matching a high-entropy mounted token (32 random bytes encoded as 64 lowercase hex digits, optionally followed by a newline) with a maintained constant-time comparison library. Allow a principal to use the same token for its grants across profiles. Reject tokens shared between principals and conflicting tokens for one principal. No raw token arguments, logs or storage. CLI uses `--control-token-file PATH`. MCP requires both `--allow-control` and `--control-token-file PATH` at launch. Derive identity from the token, never the supplied agent name. Advertise only granted verbs. Reauthorize every call. Revoke by removing the grant and restarting.
2. Each grant names one principal, one profile and explicit actions. A publish or retained-clear grant needs a nonempty literal prefix ending in `/` with no wildcards. Evaluate every constraint against a single grant. Reject malformed rules, an empty topic suffix and cross-profile attempts. Never union partial permissions. Session grants authorize only connect or disconnect. No runtime broker URL, credentials, subscriptions or policy changes from an agent.
3. The CLI takes exactly one of `--payload TEXT`, `--payload-file PATH` or `--stdin`. MCP accepts one of `payload` or `payload_b64`. Cap decoded bytes at 64 KiB. Default QoS 0 and retain false. Require explicit retained permission for retained writes. Reject zero-byte retained publish through the ordinary publish route. Require a separate `clear-retained` grant, QoS cap 1, retained permission and explicit confirmation of the exact topic. Require `--confirm-topic TOPIC` or `confirm_topic` for both retained writes and deletes. Never delete a whole branch.
4. Bind authorization to the action, topic and profile. Pin each broker write to the current connection generation. Discard queued writes when that session ends. Connect may start an offline profile. Serialize session changes through the profile supervisor. The CLI or MCP adapter generates the mutation’s IPC request UUID before sending and returns it even if the reply is lost. This UUID is the durable receipt ID. Expose `status --request-id UUID` and `mqtt_status` with `request_id` in its arguments to look up a control receipt by ID using the same principal and grant. Distinguish this lookup argument from the enclosing IPC correlation ID. A receipt includes the action, outcome and timestamps without payloads. Withhold receipts from unauthenticated requests. Log the unique request ID and pending outcome durably before intervening. Do not send on failure to persist the intent. Reject repeated IDs during audit retention without another send. Use a new UUID per operation and never resubmit an ambiguous action even after expiry. Store final result and elapsed time, with no payload or credentials. Log denials as metadata, using `NULL` for an unknown profile and an anonymous principal when authentication fails. Mark unresolved actions unknown on restart. Never automatically replay them.
5. For connect return `session_requested` and require status to confirm readiness. For disconnect return `disconnected` after stopping that profile. For publish use tracked notices. QoS 0 reports `sent` only on a wire-send indication. QoS 1 reports `acknowledged` only on successful PUBACK, with a separate indication when MQTT 5 explicitly reports no matching subscribers. MQTT 3.1.1 PUBACK carries no subscriber or authorization outcome. Map broker rejection to a typed failure. On timeout or ambiguous transport loss return `mqtt.publish.unknown` with the request ID. Never imply that a subscriber acted on the message.

## 8. Deployment and release checks

Package all three executables in a non-root, multi-stage Linux image. Use a pinned Rust builder matching `rust-toolchain.toml` and a compatible minimal runtime with CA roots. Use `mqttd run` as PID 1. Mount a persistent local `/data`, an owner-only ephemeral `/run/mqtt`, a read-only config and read-only secrets. Keep exports in a separate client-writable mount. No display server, privileged mode, Docker socket, inbound ports or desktop session. Use a read-only root filesystem and a writable private temporary directory. Support amd64 and arm64.

```sh
# Proposed deployment commands with a container named mqtt-history
docker exec mqtt-history mqtt --runtime-dir /run/mqtt connections --output json
docker exec -i mqtt-history mqtt-mcp --runtime-dir /run/mqtt
```

The MCP host starts the second command as its stdio child, without a TTY. On another host use an operator-provisioned restricted SSH command. Run clients as the endpoint owner. Never give a model direct container administration credentials. Keep the collector active after the child exits. Back up via consistent SQLite snapshots or a clean shutdown with the full data directory. Never copy only a live database file. Roll back with the previous binary and its matching backup in a separate directory, verifying profile counts and last IDs before cutover.

**Acceptance workload.** A release test uses a disposable local broker, 100 distinct topics, 256-byte payloads with a unique counter, 100 messages/s for 10 minutes, a 512 MiB Linux container and a 1 GiB test volume. With no injected faults require 60,000 distinct counters observed, no unreported loss, no OOM and p95 send-to-query latency under 1 s measured from publisher send to first successful read on the same host. Record duplicates separately. Begin counting after the broker confirms the test subscription. Exercise restart, refusal, pressure and disconnect as functional checks with expected gaps. The throughput and latency targets apply to the fault-free run on one Linux host. Report image digest, CPU architecture, broker version, RSS, lag, throughput and volume growth. These are proposed release targets. No measured performance is claimed.

**Boundary checks.** Use deterministic fixtures for these cases:

- Interrupt collection between two readings and query the quiet interval. Both front ends must report uncertainty. A continuously covered topic whose last live arrival predates the interval should report silence.
- Export a binary record larger than the reply limit and an empty record. Decode the export and compare the bytes with the originals. Prune the large record between range reads and verify that the incomplete export leaves no destination file.
- Disconnect a control client after the daemon persists the intent. Look up the original request ID and verify that reconnecting sends no second command.

## 9. Design references

- MQTT packet behavior and filter matching follow the [OASIS 3.1.1](https://docs.oasis-open.org/mqtt/mqtt/v3.1.1/os/mqtt-v3.1.1-os.html) and [5.0](https://docs.oasis-open.org/mqtt/mqtt/v5.0/os/mqtt-v5.0-os.html) standards. See the client's [manual ACK](https://github.com/thehouseisonfire/rumqtt/blob/main/docs/recipes/manual-acks.md) and [reconnection](https://github.com/thehouseisonfire/rumqtt/blob/main/docs/recipes/sessions.md) examples.
- Use the [SQLx SQLite driver notes](https://docs.rs/crate/sqlx-sqlite/0.8.0) and [SQLite WAL guidance](https://sqlite.org/wal.html) when selecting native versions and checkpoint ownership.
- Follow [rmcp's stdio transport](https://docs.rs/rmcp/latest/rmcp/transport/index.html), the MCP [tool contract](https://modelcontextprotocol.io/specification/2025-11-25/server/tools) and [stdio rules](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports). See [Docker exec](https://docs.docker.com/reference/cli/docker/container/exec/) for maintaining stdin.