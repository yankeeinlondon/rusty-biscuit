---
$schema: feature-review.yaml
ready: false
findings:
    - id: R1-F1
      priority: high
      description: Queries that include dollar-prefixed topics can conceal relevant collection gaps
      result: fixed
    - id: R1-F2
      priority: high
      description: Rejected oversized QoS 1 deliveries are acknowledged instead of ending the session
      result: fixed
    - id: R1-F3
      priority: high
      description: Interrupted data commands bypass the result envelope
      result: fixed
    - id: R1-F4
      priority: high
      description: Terminal presentation has no real-terminal verification
      result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: false
reviewed-by: codex/gpt-6.1-sol
created: 2026-12-25T06:49:37-08:00
spec: 2026-12-24-mqtt-package-area/spec.md
implemented: false
description: A **feature** review of `2026-12-24-mqtt-package-area/spec.md`
feature: 2026-12-24-mqtt-package-area/review-1.md
next: 2026-12-24-mqtt-package-area/review-2.md
implemented-by: claude/opus
repaired-on: "2026-12-25T06:57:57-08:00"
---

# Review 1

The feature is **not production ready**. Four findings need repair. None waits on an author decision. This is the first implementation review; there are no previous findings to carry forward.

The four-package separation, durable archive, shared query contract, control authorization, and process tests are implemented. The most consequential defect is a false claim of complete observation when querying broker status topics after a recorded loss. The Linux Level-1 suite passed 404 tests with no test at or above five seconds. That result does not establish real-terminal rendering behavior.

## Findings

### R1-F1 — Queries that include dollar-prefixed topics can conceal relevant collection gaps

**Authority: spec, section 5, Coverage:** “Any overlapping relevant gap makes coverage partial,” and Topic interpretation explicitly requires the special leading `$` rule. Section 6 requires search over topics and payloads without excluding broker status topics. A realistic broker status topic such as `$SYS/broker/uptime` is returned with an old value and `coverage: complete` after a recorded loss on that exact topic.

**Defect class:** the scope used to qualify a result is narrower than the scope of records the query returns.

In the `mqtt` package, [search](mqtt/lib/src/query/search.rs) uses `TopicFilter::new("#")` to qualify both search modes, while its scans can return `$` topics. MQTT `#` deliberately excludes those topics. [Topic coverage selection](mqtt/lib/src/query/topics.rs) also falls back to `#` for an omitted prefix or a prefix such as `$SYS` with no slash. The shared matcher correctly excludes `$` topics from `#`; changing that matcher would break subscriptions, watches, and exact filter queries.

**Reproduction through shipped programs:** start `mqttd` with one MQTT 3.1.1 profile, accepted subscriptions `#` and `$SYS/#`, and `limits.message_bytes = 8`. Deliver QoS 1 records `$SYS/broker/uptime = old`, `home/a = ok`, then `$SYS/broker/uptime = 123456789`. Wait for each PUBACK, which makes the recorded loss available before querying. Use the first system record’s returned `received_at` as `--since` for temporal calls. This uses the same scripted TCP broker boundary as the existing ingestion tests; the actual daemon and CLI were run, with private temporary directories. The oversized observation creates a topic-specific `oversize` gap. The finding is independent of whether that rejected delivery is acknowledged: a recorded topic-specific loss must affect queries that include that topic.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F1.1 | `Reader::search`, latest scope | `search --profile venice '$SYS'` | Old system record; complete; no warning | Partial with coverage warning |
| R1-F1.2 | `Reader::search`, history scope | Same query, `--scope history --since <first receive time>` | System record; complete; no warning | Partial with coverage warning |
| R1-F1.3 | `Reader::topics`, omitted prefix | `topics --profile venice` | Both topics; complete; no warning | Partial with coverage warning |
| R1-F1.4 | `Reader::topics`, prefix before first slash | `topics --profile venice --prefix '$SYS'` | System topic; complete; no warning | Partial with coverage warning |
| R1-F1.5 | `Reader::topics`, prefix ending in slash | `--prefix '$SYS/'` | Partial with warning | Clean |
| R1-F1.6 | `Reader::latest`, explicit system filter | `latest --profile venice '$SYS/#'` | Partial with warning | Clean |
| R1-F1.7 | `Reader::latest`, leading wildcard | `latest --profile venice '#'` | Only `home/a`; complete | Clean: this filter excludes the affected topic |
| R1-F1.8 | `Reader::history` | Exact system topic and the temporal window above | Partial with warning | Clean |
| R1-F1.9 | `Reader::export` and CLI export receipt | Same topic/window, new JSONL destination | Partial with warning | Clean |
| R1-F1.10 | `Reader::stats` | `$SYS/#` and the same window | Partial with warning | Clean |
| R1-F1.11 | `Reader::silent` | `$SYS/#` and the same window | Partial with warning; live topic omitted | Clean |
| R1-F1.12 | `Reader::gaps` | Same window | Includes the oversize gap; partial with warning | Clean |
| R1-F1.13 | Watch admission and `Tail::finish` | Explicit system filter | Clean by invariant: admission checks the requested filter and completion qualifies that same filter | Preserve this scope |
| R1-F1.14 | Message detail, status, connections | Individual record or service state | Clean by contract: these do not issue an observation-coverage classification | No new classification required |

The sweep follows the selected scope through `Observed::coverage`, warning generation, and the public CLI envelope. Both search modes and both topic-prefix branches are affected; this is not only a search display problem. The shared library result also reaches IPC and MCP.

**Recommended repair:** qualify unfiltered queries against a conservative scope that includes their `$` records; handle prefixes that cannot be expressed by one MQTT filter conservatively. Keep `#` semantics intact. A conservative profile-wide qualifier is preferable to inventing new MQTT filter syntax. Add public-reader regressions using ordinary `$SYS` records and a topic-specific gap, including a healthy control and both search scopes. Preserve accurate explicit-filter results.

### R1-F2 — Rejected oversized QoS 1 deliveries are acknowledged instead of ending the session

**Authority: spec, section 4, Message handling, item 2:** “For QoS 1, withhold ACK, close the affected connection and report possible loss. Apply the same failure accounting to oversize or malformed packets.” The implementation deliberately does the opposite for decoded deliveries above the configured payload or property ceiling.

**Defect class:** a rejected delivery takes the successful acknowledgement path.

In the `mqtt` package, [Queue::offer and Writer::store_batch](mqtt/lib/src/engine/ingest.rs) retain the acknowledgement for `Content::Oversize`, record a gap, and then send the PUBACK. The broker is told to consider that delivery complete even though its bytes were discarded. This is visible on both MQTT versions and also affects the independent MQTT 5 metadata limit.

**Reproduction:** run the actual `mqttd` with a scripted TCP broker, a granted `#` subscription, and `message_bytes = 8`. Send packet ID 1 with a nine-byte payload, followed by a valid packet ID 2 with `ok`. For the metadata case, send a one-byte payload and a valid MQTT 5 user property whose value is 32,768 bytes; its serialized properties exceed 32 KiB. Read the broker-side frames and query `mqtt gaps --profile venice --output json`. Each rejected QoS 1 delivery received PUBACK 1, then valid delivery 2 received PUBACK 2 on the same connection. Each loss was recorded as `oversize`.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F2.1 | MQTT 3.1.1 payload admission | QoS 1, nine-byte payload with eight-byte limit | PUBACK 1 and 2; session continues | No PUBACK 1; close session; record loss |
| R1-F2.2 | MQTT 5 payload admission | Same payload and QoS | PUBACK 1 and 2; session continues | Same refusal behavior |
| R1-F2.3 | MQTT 5 property admission | QoS 1, serialized properties above 32 KiB | PUBACK 1 and 2; session continues | Same refusal behavior |
| R1-F2.4 | MQTT 3.1.1 payload admission | Same oversize payload, QoS 0 | Only valid follow-up ID 2 acknowledged; oversize gap recorded | Clean: no acknowledgement for the dropped QoS 0 observation |
| R1-F2.5 | MQTT 5 payload admission | Same oversize payload, QoS 0 | Same as previous row | Clean |
| R1-F2.6 | MQTT 5 property admission | Same property overflow, QoS 0 | Same as previous row | Clean |
| R1-F2.7 | Both protocol decoders | Packet announces 100 MiB before content is buffered | Existing `a_packet_that_cannot_be_read_ends_the_connection_and_is_recorded` passes for both versions | Clean: close and record uncertain loss |
| R1-F2.8 | Both malformed-packet paths | Truncated topic or wildcard in a concrete topic | Same existing test passes for both versions | Clean: close and record uncertain loss |
| R1-F2.9 | Queue capacity and failed commit | QoS 1 queue refusal or failed transaction | Existing overload and failed-commit tests pass; no successful ACK for the rejected delivery | Clean |

The last three rows were executed in the full L1 run; the first six were checked against the shipped daemon. MQTT 3.1.1 has no property-bearing sibling. The sweep includes admission, the writer’s acknowledgement list, and the supervisor’s decision to keep or end the session.

**Recommended repair:** return a typed rejection reason from admission so the supervisor can distinguish oversize from overload, withhold that delivery’s ACK, and close the affected session while recording the right gap. Preserve QoS 0 accounting and commit-before-ACK for accepted messages. Update the existing test that currently requires the incorrect PUBACK, both protocol regressions, and the corresponding collection documentation.

The log’s concern about a large retained replay causing repeated reconnects is reasonable, but it does not authorize changing the decided loss contract. Following the explicit rule is a safe recommendation within the spec; no human ruling is needed.

### R1-F3 — Interrupted data commands bypass the result envelope

**Authority: spec, section 6, Command-line rendering:** “Data mode emits exactly one stdout value and empty stderr even on operational failure,” with execution failure exit code 1. Section 7 also requires mutation adapters to return the request UUID when the reply is lost. Interrupting a waiting machine-readable command instead exits 130 with no stdout value; a publish additionally emits prose on stderr.

**Defect class:** cancellation bypasses the common command-result and error serializer.

In the `mqtt-cli` package, the signal branch in [main](mqtt/cli/src/main.rs) returns directly without using [Printer](mqtt/cli/src/output/mod.rs). A script expecting one JSON, JSON5, YAML, or TOML result cannot decode the cancellation or obtain a mutation receipt ID from the result.

**Reproduction:** bind a private local socket owned by the current user, launch the shipped CLI with a valid command, read its complete request, leave the reply pending, and send SIGINT to that CLI process. Run the same case for each of the four data formats. No keyboard injection is needed: the behavior under test is receipt of an OS signal. All 20 combinations below were run on Linux.

| Child ID | Site | Shape tested | Observed result in every data format | Expected result |
| --- | --- | --- | --- | --- |
| R1-F3.1 | `Plan::Ask`, bounded watch | Valid watch awaiting reply | Exit 130; empty stdout and stderr | One typed failure envelope; empty stderr; exit 1 |
| R1-F3.2 | `Plan::Ask`, ordinary query | Valid history awaiting reply | Same | Same |
| R1-F3.3 | `Plan::Export` | Export waiting on a page | Same; partial file removed | Same envelope behavior; keep cleanup |
| R1-F3.4 | `Plan::Save` | Message save waiting on detail | Same; partial file removed | Same envelope behavior; keep cleanup |
| R1-F3.5 | `Plan::AskAs`, mutation | Publish with valid token file awaiting reply | Exit 130; empty stdout; 177 bytes of advice on stderr including UUID | One failure envelope carrying the UUID and an appropriately uncertain publish outcome; empty stderr |
| R1-F3.6 | Other authenticated controls | Connect, disconnect, retained clear | Same branch by invariant: `is_change` selects all control operations | Preserve ID and avoid claiming the action was undone |
| R1-F3.7 | Authenticated receipt query | Status lookup awaiting reply | Same signal branch by invariant; `is_change` is false | Typed observation cancellation result |
| R1-F3.8 | Normal execution and ordinary daemon error | Existing success/error data-format and schema cases | L1 controls pass: one value and empty stderr | Clean |

For each of the first five rows, the columns checked were JSON, JSON5, YAML, and TOML. Export and save left zero `.mqtt-*` files. Thus the cleanup behavior is already correct; the repair should preserve it. Existing interruption tests explicitly assert exit 130 and empty stdout and therefore currently lock in the contract violation.

**Recommended repair:** route signal termination through the same selected-format printer, with a specific typed cancellation error for reads/file operations and truthful unknown outcomes for broker writes that might have reached the daemon. Keep the original request ID. Add signal-based L1 coverage for the shared paths and all data serializers, without repeating every command or requiring a terminal window.

### R1-F4 — Terminal presentation has no real-terminal verification

**Authority: spec, section 6, Command-line rendering:** the CLI must honor resolved width, render terminal output, escape untrusted controls, and work with plain fallback on pipes. The review’s verification rules require Level 2 for actual terminal wrapping, glyphs, and styling. The strongest evidence present for these requirements is Level 1.

**Defect class:** tests inspect generated text without exercising the terminal that interprets it.

The `mqtt-cli` package’s [presentation tests](mqtt/cli/src/output/tests.rs) call `render_output` directly with manufactured 40- and 120-column profiles. The command tests capture pipes, including when `--output terminal` is selected. Neither enters a terminal emulator or captures its rendered pane. The area’s [test-l2 recipe](mqtt/justfile) is a “not applicable” stub. `just check-tier-coverage mqtt` passes because there are no Level-2 tests to strand; it does not prove these presentation requirements.

| Child ID | Presentation site | Shape inspected | Strongest evidence present | Required evidence |
| --- | --- | --- | --- | --- |
| R1-F4.1 | Shared message pages: history, latest, search | Narrow/wide table or row-list fallback, coverage and truncation | L1 snapshots and piped CLI tests | L2 pane capture of shared rendering path |
| R1-F4.2 | Watch batch | Messages, stop reason, continuation instruction | L1 process/contract checks | L2 capture of the distinct watch text |
| R1-F4.3 | Message detail | Multiline and binary preview, properties | L1 payload snapshots | L2 capture |
| R1-F4.4 | Topic tree | Branch summaries and topic table | L1 narrow/wide snapshots | L2 capture |
| R1-F4.5 | Silence results | Silence categories and coverage text | L1 narrow/wide snapshots | L2 capture |
| R1-F4.6 | Gap results | Long interruption rows and uncertainty | L1 narrow/wide snapshots | L2 capture |
| R1-F4.7 | Connection results | Filters, degraded state, table fallback | L1 narrow/wide snapshots | L2 capture |
| R1-F4.8 | Status and statistics | Service summaries and totals | L1 status snapshots and process/schema checks | L2 capture of their distinct layouts |
| R1-F4.9 | Control, export, and save receipts | Long topic/destination and outcome | L1 process/data checks | L2 capture of receipt layouts |
| R1-F4.10 | Shared hostile-text handling | Escape/control sequences and markup in topic/payload | L1 string assertions, including styled rendering | L2 proof that display content cannot clear or replace the pane |
| R1-F4.11 | Machine formats and pipe fallback | Parsed values and redirected text | L1 process tests | Clean: L1 is appropriate for these contracts |

**Recommended repair:** add a declared Level-2 target and a live area recipe using the repository’s terminal harness. Capture representative shared layouts at narrow and wide widths with styled output, long/Unicode text, and hostile broker text. Exercise the distinct result text without creating a full command-by-width-by-backend matrix. Preserve the L1 snapshots and data tests. Run through `just test-l2` without taking window focus. There are no key-event or modifier requirements here, so Level 3 is unnecessary.

## Implementation decisions (informational)

Two sub-agents independently read the implementation log and spec in parallel before this comparison. Both found no general permission to waive explicit decided behavior, no separate “Decided during implementation” heading, and no unresolved author-only decision. The API is a responsibilities sketch, the error list leaves room for specific additions, and the plan permits equivalents to rmcp macros. Those allow ordinary implementation choices; they do not waive the acknowledgement rule.

The following inventory records the discretionary choices without asking the author to reaffirm them. Choices requiring repair are identified by their finding. All other choices are reasonable to keep or cheap to change within this feature.

| Area | Decisions and review disposition |
| --- | --- |
| Error contract | Added specific invalid-request, invalid-topic, unavailable-broker, busy-daemon, owned-endpoint, unsafe-path, existing-output, and output-failure codes. Added the pruned-coverage warning, clock-change gap reason, and typed storage problems. These improve actionable errors and fit the requirement for specific codes. |
| Result types | Chose `complete`/`partial`/`unknown`, the gap vocabulary, a common `ControlReceipt`, and paginated connections. The latter two fit the API sketch and the prose contract. |
| Configuration | Used ordinary config-file-relative paths without `FileReference` expansion; `~` and `@` remain literal. Kept the first located error rather than collecting errors. Treated username-only authentication as credentials requiring plaintext consent. Parsed URLs manually to preserve explicit ports and supplied paths. Reduced serde failures to typed rules to avoid leaking values. These do not introduce extra path syntax or error aggregation obligations. |
| Coverage | A refused or unanswered subscription does not invalidate another subscription that covers the requested topics; actual overlapping losses do. No observed portion means `unknown`, rather than `partial`. These choices preserve useful independent-filter diagnosis. The dollar-topic scope defect is R1-F1. |
| Storage | Extended the draft schema with persistent connection generations, UTF-8 markers, last-live pointers, prune boundaries, indexes, and shrinking. `Store::open` begins a run and performs recovery. Pre-upgrade backups remain indefinitely in the data directory’s separate backups subtree and outside the payload budget. These support the decided queries and recovery. |
| Lifecycle | Chose more than 30 seconds between heartbeats as suspension; disconnected profiles while storage is halted and retained accepted work in memory. Chose an empty-frame liveness exchange while the daemon monitors collector/listener termination; it does not independently detect a component that remains alive but stalls. Rejected insecure directories instead of tightening them, including permissive WSL mounts. These are documented operational choices. |
| Queue and protocol limits | Advertised the hard approximately 4 MiB MQTT 5 decoder ceiling instead of the lower configured payload limit so the broker does not silently suppress larger deliveries. Accepted the dependency’s finite 64 MiB WebSocket-message bound. Decoded oversize QoS 1 acknowledgements depart from the spec and need R1-F2. |
| Query presentation | Defaulted topic depth to one, kept branch totals page-local and statistics cumulative, and judged silence at the window end. Empty pages may continue after the scan budget. Several of these are already dictated by spec prose rather than new departures. |
| Dependencies and logging | Added dependencies when used; selected `ring` after recorded Windows crashes with the other TLS provider, with the documented P-521 limitation. Added daemon stop-timeout and log-level options, restricted logs to project targets, and exposed write speed/oversize counts in logs and `Handle::activity` rather than status. No cryptographic analysis was needed for this review. |
| IPC capacity | Selected 64 active streams, a 56-query semaphore that leaves room for health calls, and immediate refusal when query capacity is exhausted. The outer stream semaphore waits before accepting more streams. This distinguishes query admission from connection admission. |
| Commit testing | Used a pre-insert database lock plus a post-insert transaction failure instead of an internal pause immediately before commit. The public results prove the relevant commit-before-announcement/ACK boundary without adding a production pause hook. |
| CLI architecture | Tested the real daemon server inside the CLI test process through a small daemon library; the daemon binary also has separate process tests. Compared CLI and MCP with the same frozen answers rather than launching both in one test; one actual-program comparison was recorded. This preserves the shared-contract evidence. |
| File output | Exported complete selected ranges newest first, with no resumable interrupted export or separate CLI limit. Added payload-byte count, file-byte count, and coverage to receipts. Protected spreadsheet-triggering topic display cells while preserving exact topic/base64 data. Retained no-clobber completion and cancellation cleanup. These fit the specified export contract. |
| CLI rendering and interruption | Fell back from wide tables to per-row lists. This is a reasonable layout choice, with missing L2 evidence in R1-F4. Chose exit 130 and empty stdout on interruption; the machine-mode consequences need R1-F3. |
| MCP implementation | Implemented `ServerHandler` directly; generated argument schemas from shared request definitions instead of schemars; omitted advertised result schemas. Kept broker text only in structured content and summaries limited to counts/coverage/guidance. Marked reads read-only and open-world, with changing operations appropriately annotated. These are permitted implementation choices with documented host compatibility costs. |
| MCP decoding | Accepted rmcp’s last-key-wins tool arguments because the library has already parsed them; the surviving values are validated again and daemon frames reject duplicates. The spec’s strict duplicate-frame requirement applies to the local wire protocol; this review does not require a replacement MCP transport. |
| Container choices | Used a shell-free Debian 13 distroless runtime and separate builds per executable to avoid engine-feature unification. Moved the tested example to `mqtt/deploy/`. Used Podman for recorded runs; Compose syntax and static restrictions were checked separately. No new Docker-only functionality is assumed. |
| Measurement and scheduling | Measured send-to-first-read latency with a waiting query rather than polling history. Kept expensive container tests opt-in rather than adding a CI cell. Observed volume size instead of imposing a 1 GiB volume cap. Used a one-hour rather than overnight soak. Their evidence limits are recorded below. |
| Control grants | Checked the structure of disabled grants, then discarded them; disabled token files are not read. Required separate session/topic grants and retained QoS 1 permission for clear-retained. Capped grants at 64 and reserved `anonymous` for unauthenticated audits. These are bounded validation choices. |
| Control outcomes | Rejected reused IDs, including denied IDs, with `mqtt.request.invalid`; an offline publish leaves its ID unused because nothing was attempted. Used `rejected` for definite non-sends caused by broker limits. Limited changes to four globally without a per-profile limit. These preserve at-most-once handling and bound work. |
| Receipt access | Required authentication and an applicable current grant; hid inaccessible receipts like nonexistent ones. A successful missing-receipt query exits 0, and human-readable output explains the absence. This is a useful answered-query convention. |
| MCP control startup | Started with reads when capabilities cannot be obtained, requiring restart to offer controls later; unusable token files terminate startup. Sent the token on status calls only for receipt lookups after discovery. This avoids unnecessary credential use. |
| Maintenance during implementation | Brought `mqttd check` forward, added a dedicated control documentation page, fixed storage-failure coverage during packaging, removed duplicate configuration-error code text, and used `implementation-log.md` rather than `implementation.md`. These are implementation ordering, defect repair, and naming choices. |

No item passes the test for interrupting the author. Where an explicit rule needs repair, the finding recommends a compliant option rather than reserving a decision for a human.

### Deferred and limited verification

These are evidence limits, not additional hidden findings. Cross-OS evidence is outside this review’s readiness decision. The spec’s ten-minute acceptance workload has recorded final-image evidence; this review does not turn a longer operational soak into a stronger functional guarantee.

| Work deferred or limited | Recorded reason and remaining limit |
| --- | --- |
| Overnight soak | One hour was run with an outage; `just soak 480` remains available. The plan’s reliability task remains unchecked. This does not establish overnight growth or day-scale retention. |
| Real second-user isolation | Existing container test skipped with the single-user engine. L1 peer-identity and directory-permission cases ran; no named CI job supplies the real second-user run. The plan’s isolation task remains unchecked; do not describe it as executed. |
| Docker and Compose startup | Podman ran the image and Compose syntax was checked. The actual Compose startup and Docker-engine differences remain unverified. |
| arm64 container execution | Image availability was checked; no application-container execution was recorded on arm64. |
| macOS | The implementation record reports SSH host-key verification failure. This review did not attempt remote runs or change host trust. |
| Real MCP host application | Tests use rmcp’s client, including actual server processes; no desktop/agent host application was connected. |
| Completion loading | Bash and Zsh were loaded; Fish, Elvish, and PowerShell registration text was checked without loading those shells. |
| Future archive-format upgrade | There is one shipped schema. Synthetic migration/rollback/backup tests exist, and restoration into another volume was exercised; no real second release exists to upgrade from. |
| Sustained full disk in a container | The container recovered too quickly; deterministic L1 storage-failure tests exercise the sustained state. Export write failure was also represented with a file-size limit rather than filling a disk. |
| 1 GiB acceptance volume cap | Not enforced by the available engine; recorded files were about 28 MB. Keep this distinction in measurement claims. |
| Storage recovery/query timing boundary | Code reads the blind-coverage flag on both sides of the snapshot; the log records no deterministic regression for the exact recovery instant. |
| Container execution in CI | Deliberately opt-in, due to two image builds and several containers; CI contains static deployment checks. |
| Final-image soak | The final image repeated the ten-minute workload, not the one-hour soak. The earlier soak’s digest is separately recorded. |
| Formatting and unrelated packages | No formatting command was run. No external package depends on the new packages; the implementation separately recorded tests selected by repository-file reads. These workflow choices require no author approval. |

## Verification and test rigor

This review ran `just test --no-fail-fast` in `mqtt/`: **404 passed**, with 12 real-tier tests excluded from L1 and **zero L1 tests at or above 5 s**. The run took about seven seconds including the incremental build. `just check-tier-coverage mqtt` reported zero stranded tests. All four packages declare consolidated test binaries; the library engine target requires `engine`, which its CI metadata and area recipe enable. No test was added or renamed by this review.

Direct shipped-program probes covered six payload/property admission cases, 20 interruption/data-format combinations, the coverage-query sweep in R1-F1, and disabled-grant token-file checking. Probes used private temporary archives and sockets and terminated their child processes. No terminal window was opened or focused. Source inspection covered query snapshots, retention, watch resumption, control authorization/receipts, ingestion, IPC dispatch, adapters, and deployment/test definitions. No formatting or commit command was run.

| Requirement | Strongest verification inspected | Assessment |
| --- | --- | --- |
| R1: independently buildable packages and headless daemon | L1 dependency/process tests; recorded container runs | Appropriate for build and process boundaries |
| R2: distinct profiles across restart | L1 archive/engine tests, daemon process restart, frozen parity corpus | Appropriate; the system-topic coverage defect is separately R1-F1 |
| R3: broker/subscription states and retained replay | L1 scripted wire peers for both protocols, TLS/WS cases; recorded real Mosquitto failures | Appropriate protocol evidence |
| R4: commit-before-ACK, bounded loss, durable bytes | L1 on-disk transaction/failure/queue tests; real-daemon probes | Explicit oversize rejection contract fails in R1-F2 |
| R5: shared ordered query/envelope/cursor contract | L1 public reader/client, schema/format, IPC and rmcp process tests | Coverage and cancellation failures are R1-F1 and R1-F3 |
| R6: diagnosis, export, rendering | L1 query/oracle/export byte comparisons and presentation snapshots | Query coverage fails in R1-F1; real-terminal evidence missing in R1-F4 |
| R7: default denial, grants, durable intent and precise outcomes | L1 authorization, broker-wire and disconnect/restart tests; recorded real control tests | Appropriate for network/control behavior; no keyboard-specific UX exists |
| R8: private transport and deployment | L1 native transport/permission cases; recorded container runs and static checks | Keep second-user, Docker, architecture, and OS evidence limits explicit |
| Signals and interrupted file cleanup | L1 OS signals sent to actual child processes | Appropriate level; output behavior fails in R1-F3 |
| Terminal glyphs, styling, wrapping and hostile text | L1 renderer strings and captured pipes | Insufficient level; R1-F4 requires L2 |

### Input robustness matrix

The operator configuration has one TOML loader, `Config::load`, exercised through real files. The default outcome is a located, typed, redacted error before collection or directory creation. Exceptions are defined defaults for omitted storage/limit tables and optional values, absent control meaning disabled, and optional credentials/TLS fields. TOML has no null literal: `null` is invalid document syntax, not an absent optional field.

| Validator/loader family | Coverage inspected through public results |
| --- | --- |
| Bounded integers | Missing/default controls; negative, zero, overflow, excessive maximum, string/float/bool/array whole-field types; each storage/limit field wired to its own bounds |
| Required identifiers, paths, URLs, protocol and subscriptions | Missing and empty controls, wrong types, duplicate IDs/client IDs/filters, invalid names/URLs/filter/QoS, mixed and all-invalid subscription arrays; public `ConfigError` field/location |
| Control grant collections and fields | Absent enabled grants, empty and malformed grant list, wrong whole type and elements, missing required fields, action duplicates/conflicts, prefix/QoS/retain constraints, per-field invalid wiring |
| Password/token/certificate reads | Missing/nonregular/empty/oversized files; password UTF-8 and exact newline stripping; token form, principal conflicts and redaction; certificate accessibility |
| TOML document loading | Valid shipped-example control, duplicate key, trailing content, invalid syntax including null, invalid UTF-8 and file-size ceiling |
| Local JSON frame/argument decoding | Shared strict parser refuses duplicate keys and trailing content; shared `present` deserializer distinguishes absence from null; operation controls and invalid argument wiring run through `RequestFrame::decode` |
| CLI loader wiring | Daemon check-command tests verify located errors and that validation creates no collection state; direct disabled-grant probe confirms token files are skipped when disabled |

The required smell search found optional TOML fields, where null cannot occur, and the intentional `#[serde(default, deserialize_with = "present")]` pattern on optional JSON arguments. The checked numeric `.ok()` conversion feeds an explicit range error; it is not a silent fallback. No configuration collection filters invalid elements into an empty list. MCP’s already-parsed duplicate-key limitation is disclosed in the decision inventory. The load example’s JSON plan is a controlled test-harness input, not another operator configuration format; this review does not expand it into a new public configuration contract.

No input-shape finding is being withheld from the frontmatter inventory.

### Reported slow tests

None was slow in this Linux review run. The implementation record reports the following older WSL2 measurements; they do not block this review under the stated readiness rules:

- `queries::history_equals_the_oracle_at_every_page_size`: 7.2 s in the later WSL2 package run. An isolated measurement and repair attempt are not recorded.
- `paging::a_long_scan_returns_empty_pages_that_still_advance`: 5.4 s in the later WSL2 package run. An isolated measurement and repair attempt are not recorded.
- `paging::statistics_accumulate_across_pages`: included in an earlier WSL2 report of three tests taking 5–8 s; its individual time and isolated measurement are not recorded. It is not separately timed in the later report.

The record also reports three new CLI schema tests above five seconds on Windows, worst 18.3 s. The recorded repair split checks so each test builds one schema; subsequent maximum was 3.1 s on Windows and 0.6 s on Linux. Individual pre-split names and isolated timings are not recorded. Container tests taking 15–36 s are real-tier tests, not slow L1 tests. No additional speed change or repeated suite was needed during this review.

## Implementation record correction

Corrected the disabled-control entry in `implementation-log.md` in place, with a dated 2026-12-25 note. It incorrectly said a missing token file prevents startup while control is disabled. A direct shipped `mqttd check` using a structurally valid disabled grant and a nonexistent token file exited 0 and reported a valid configuration. The parser discards disabled grants before token resolution. This is a record correction, not a finding or a human-review item. The spec and its frontmatter were left unchanged.

## Repair

> **started at:** 2026-12-25T06:57:57-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F1 | **Queries that include dollar-prefixed topics can conceal relevant collection gaps.** Class: an answer's coverage is computed for a narrower set of topics than the answer can contain | fixed | Coverage now follows the topics that an answer can contain (`Observed::coverage_of_prefix`, `coverage_of_everything`). Decision: `$SYS` without a slash also stands for `$SYSTEM`, so it is never `complete`; `$SYS/` can be |
| R1-F1.1 | Search, latest scope: partial after a loss on a returned `$` topic | fixed | `system_topics::a_loss_of_a_system_topic_qualifies_every_answer_that_can_contain_it` failed on the old code for this case and passes |
| R1-F1.2 | Search, history scope: same | fixed | Same test; failed on the old code |
| R1-F1.3 | Topics without a prefix: same | fixed | Same test; failed on the old code |
| R1-F1.4 | Topics with prefix `$SYS` (no slash): same | fixed | Same test; failed on the old code |
| R1-F1.5 | Topics with prefix `$SYS/`: scope matches rows | clean | Same test: partial before and after the change |
| R1-F1.6 | `latest '$SYS/#'`: scope matches rows | clean | Same test |
| R1-F1.7 | `latest '#'`: excludes `$` topics, so stays complete | clean | Same test: stays complete |
| R1-F1.8 | History of a `$` topic: scope matches rows | clean | Same test |
| R1-F1.9 | Export and its receipt: scope matches rows | clean | Same test |
| R1-F1.10 | Stats: scope matches rows | clean | Same test |
| R1-F1.11 | Silent: scope matches rows, per topic and per page | clean | Same test for the page; per topic, `silent.rs` asks about the exact topic |
| R1-F1.12 | Gaps: profile-wide | clean | Same test |
| R1-F1.13 | Watch admission and `Tail::finish`: requested filter | clean | By reading: `engine/watch.rs` admits and `Tail::finish` qualifies the same requested filter |
| R1-F1.14 | Message detail, status, connections: claim no coverage | clean | By reading: these never compute a coverage |
| R1-F1.15 | Topics with a prefix that has no valid filter (`$share/`, `$queue/`, an overlong level): falls back to `#`, must never be called complete | fixed | Unit test `a_prefix_is_covered_by_a_filter_for_all_of_it` |
| R1-F1.16 | Unfiltered query where `$SYS/#` is refused, interrupted, or no longer subscribed, although `#` is healthy: partial | fixed | Unit test `everything_includes_the_system_topics_that_were_to_be_collected` |
| R1-F1.17 | Healthy controls: `#` alone, and `#` with `$SYS/#`, stay complete for unfiltered queries; `home/#` alone stays partial | clean | Same unit test, and `system_topics::a_loss_of_a_system_topic_qualifies_every_answer_that_can_contain_it` |
| R1-F1.18 | Pruning warnings (`history_pruned`) and the gap recorder: right scope for `$` topics | clean | By reading: pruning is profile-wide, and a profile-wide gap applies to every scope |
| R1-F1.19 | Oversize gap of a topic that is no valid filter (`$share/x`): its record must stay readable | fixed | Reproduced as "the archive is damaged"; `system_topics::a_loss_whose_topic_is_no_filter_counts_against_the_whole_profile` |
| R1-F1.20 | IPC, CLI, and MCP pass the corrected classification on; `docs/history.md` states the rule | fixed | `mqtt/docs/history.md` states the rule; the front ends pass the envelope on, held by the parity tests |
| R1-F2 | **Rejected oversized QoS 1 deliveries are acknowledged instead of ending the session.** Class: a delivery that is not stored takes the successful acknowledgement path | fixed | An oversize QoS 1 delivery is recorded as a loss, gets no PUBACK, and ends the session. The replaced test asserted the opposite; the new one was not run against the old code |
| R1-F2.1 | MQTT 3.1.1 payload over the limit, QoS 1: no PUBACK, session closed, loss recorded | fixed | `ingestion::an_oversize_qos_1_message_ends_the_connection_unacknowledged` |
| R1-F2.2 | MQTT 5 payload over the limit, QoS 1: same | fixed | Same test |
| R1-F2.3 | MQTT 5 properties over 32 KiB, QoS 1: same | fixed | Same test |
| R1-F2.4 | MQTT 3.1.1 payload, QoS 0: dropped and counted, session continues | clean | `ingestion::an_oversize_qos_0_message_is_a_loss_of_its_topic_alone` |
| R1-F2.5 | MQTT 5 payload, QoS 0: same | clean | Same test |
| R1-F2.6 | MQTT 5 properties, QoS 0: same | clean | Same test |
| R1-F2.7 | Packet too large for the decoder, both versions | clean | `ingestion::a_packet_that_cannot_be_read_ends_the_connection_and_is_recorded` |
| R1-F2.8 | Malformed packet, both versions | clean | Same test |
| R1-F2.9 | Full queue, failed commit, and a full acknowledgement queue | clean | `ingestion::a_qos_1_message_without_room…`, `a_failed_commit…`, `too_many_waiting_acknowledgements…` |
| R1-F2.10 | `Batch.acks` and `give_up` keep acknowledgements of messages that were never stored: must become impossible | fixed | Impossible by type: only `Content::Message` can hold an acknowledgement |
| R1-F2.11 | Oversize counter in `Handle::activity` still counts the QoS 1 case | fixed | `ingestion::an_oversize_qos_1_message_ends_the_connection_unacknowledged` asserts a count of 1 |
| R1-F2.12 | `last_error` text of `oversize` is also true for a configured limit | fixed | Text is now "the broker sent a message over a size limit" |
| R1-F2.13 | WebSocket message over the decoder's bound: recorded only as an outage, must also be an `oversize` loss | fixed | `ingestion::a_websocket_frame_that_cannot_be_read_is_a_recorded_loss`, both versions |
| R1-F2.14 | Docs: `collection.md`, `configuration.md`, `troubleshooting.md`, with the reconnect cadence and the remedies | fixed | All three pages; `collection.md` has a section on messages that are too large |
| R1-F3 | **Interrupted data commands bypass the result envelope.** Class: a way to end the command that does not go through the common result serializer | fixed | Every ending goes through the common result printer. Decisions: exit 1 in every format, because spec section 6 allows only 0, 1, and 2; one code `mqtt.request.canceled`, not retryable; an interrupted publish is always `mqtt.publish.unknown`, even before it connected. Tests below are in `interruption::` |
| R1-F3.1 | Watch interrupted, each data format: one failure envelope, empty stderr, exit 1 | fixed | `a_watch_ends_with_one_value` |
| R1-F3.2 | Ordinary query interrupted: same | fixed | `a_query_ends_with_one_{json,json5,yaml,toml}_value` |
| R1-F3.3 | Export interrupted: same, partial file removed | fixed | `an_export_leaves_no_file` |
| R1-F3.4 | Message save interrupted: same, partial file removed | fixed | `a_save_leaves_no_file` |
| R1-F3.5 | Publish interrupted: envelope with the sent ID and an unknown outcome | fixed | `a_publish_has_an_unknown_outcome` |
| R1-F3.6 | Connect, disconnect, clear-retained interrupted: ID kept, no claim that nothing changed | fixed | `a_session_change_may_have_been_made`, `a_clear_has_an_unknown_outcome`, `a_person_is_told_how_to_look_up_a_change` |
| R1-F3.7 | Authenticated receipt lookup interrupted: typed cancellation | fixed | `looking_up_a_receipt_changes_nothing` |
| R1-F3.8 | Normal results and daemon errors | clean | Existing CLI and parity tests pass unchanged |
| R1-F3.9 | Interrupted while `--stdin` or a FIFO payload is still being read: process is killed without output | fixed | `a_payload_that_is_still_being_read_was_not_sent` (stdin). A FIFO takes the same path and has no test of its own |
| R1-F3.10 | The async runtime cannot start: prose on stderr, no envelope | fixed | `a_program_that_cannot_start_says_so_in_the_chosen_format` |
| R1-F3.11 | SIGTERM and SIGHUP; Ctrl-Break and close on Windows | fixed | `every_way_to_ask_it_to_stop_is_the_same` (TERM, HUP); Ctrl-Break by the shared tests on Windows. Closing a Windows console is not tested |
| R1-F3.12 | Usage errors, `--help`, and completions | clean | By reading: they end before a request exists; existing tests pass |
| R1-F3.13 | `mqtt-mcp`: cancelled calls and lost replies | clean | By reading `mcp/src/server.rs`; `control::a_lost_answer…` |
| R1-F3.14 | New code registered in the catalog, the frozen list, `types.yaml`, docs, and help text; exit 130 withdrawn | fixed | `error_codes_are_frozen`, `schemas::*`; docs, help text, and caller skill |
| R1-F4 | **Terminal presentation has no real-terminal verification.** Class: tests inspect generated text without the terminal that interprets it | fixed | A live Level-2 suite runs the shipped command in tmux panes. It exposed .14 to .16, repaired in `mqtt-cli` and not in the shared library, whose cut is documented behavior. Tests below are `level2_layouts::level2_…` |
| R1-F4.1 | History, latest, search: table and record list in a pane | fixed | `messages_are_a_table_or_records_with_every_value_whole`; search returns the same page type and shares the layout |
| R1-F4.2 | Watch batch in a pane | fixed | `a_watch_says_why_it_ended_and_how_to_go_on` |
| R1-F4.3 | Message detail in a pane: multiline, binary, properties | fixed | `a_payload_is_shown_whole` |
| R1-F4.4 | Topic tree in a pane | fixed | `topics_come_with_their_branches` |
| R1-F4.5 | Silence results in a pane | fixed | `silence_and_gaps_keep_their_reasons` |
| R1-F4.6 | Gap results in a pane | fixed | Same test |
| R1-F4.7 | Connections in a pane | fixed | `the_state_of_the_service_is_readable` |
| R1-F4.8 | Status and statistics in a pane | fixed | Same test |
| R1-F4.9 | Control, export, and save receipts in a pane | fixed | `receipts_name_what_was_done_and_where` |
| R1-F4.10 | Hostile topic and payload cannot clear or replace the pane | fixed | `level2_hostile_text::level2_hostile_text_cannot_control_a_{wide,narrow}_terminal` |
| R1-F4.11 | Data formats and pipes | clean | Existing Level-1 tests; no terminal is involved |
| R1-F4.12 | Failure with advice on stderr in a pane | fixed | `a_failure_says_what_to_do` |
| R1-F4.13 | Declared Level-2 target, live `just test-l2`, CI metadata, lint of the target, docs and skill | fixed | `just test-l2` runs 12 tests; `just check-tier-coverage mqtt` finds 0 stranded; lint, CI metadata, docs, and skill updated |
| R1-F4.14 | A styled terminal cuts code rows at the width without a mark, so a page cursor and a payload lose their ends (found by reading; needs a reproduction) | fixed | Reproduced in a pane; now `keep_whole`, also held by Level-1 `values_longer_than_a_row_stay_whole` |
| R1-F4.15 | Wrapping adds a hyphen inside topics, payloads, paths, and commands that is not in the data | fixed | Reproduced in a pane; same tests |
| R1-F4.16 | Wide and combining characters keep table borders aligned | fixed | `level2_layouts::level2_wide_characters_keep_the_borders…`, `level2_joined_emoji_are_not_put_in_a_table`. Text of ambiguous width uses the record layout |
| R1-F4.17 | Terminal text of `mqttd` and `mqtt-mcp` | clean | By reading: both write unstyled text, and `last_error` holds only fixed text and codes |
| R1-F2.15 | `Found late:` an invalid WebSocket frame was recorded only as an outage; it is a `malformed` loss | fixed | `ingestion::a_websocket_frame_that_cannot_be_read_is_a_recorded_loss` |
| R1-F4.18 | `Found late:` a result ended without a newline, so the shell prompt continued its last row | fixed | `failures::finding_nothing_is_a_success_that_says_whether_anyone_was_listening`, which fails without the fix |

> **inventory complete:** 69 rows

### Outcome

**Blocked**, after 52 minutes. All four findings are repaired. The required macOS check could not run, so `implemented` stays `false`.

- Findings: 4 total = 4 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. No finding or child ID is open.
- Next action: accept the host key of `bolt` on this host, since SSH refuses it with "Host key verification failed", then run `just cross-check <package> --os macos` for the four packages.

The cross-OS check was needed because the work changes terminal output, text that tests compare, and signal code for each OS.

| Where | Command | Result |
| --- | --- | --- |
| Linux | `just lint`, `just doctest` in `mqtt/` | pass |
| Linux | `just test` in `mqtt/` | 439 passed, 0 failed, 0 slow |
| Linux | `just test-l2` in `mqtt/` | 12 passed, 0 failed, 0 slow |
| Linux | `just check-tier-coverage mqtt` | 0 stranded |
| Windows | `just cross-check` of each package | `mqtt` 240, `mqtt-cli` 103, `mqtt-daemon` 32, `mqtt-mcp` 49 passed; 0 failed, 0 slow |
| WSL2 | `just cross-check` of each package | `mqtt` 247, `mqtt-cli` 110, `mqtt-daemon` 33, `mqtt-mcp` 49 passed; 0 failed, 0 slow |
| macOS | `just cross-check` of each package | no test ran |

The Level-2 tests ran on Linux only. After the last runs of `mqtt-daemon` and `mqtt-mcp` on Windows and WSL2, only test files of `mqtt` and `mqtt-cli` changed, none of which those two packages compile.

**Repaired outside the findings**

- `transports::a_silent_broker_is_given_up_on` failed once on WSL2: under load, its 50 ms limit ended before the client had sent anything. The limit is now 500 ms.
- An import in `mqtt-cli` that is unused outside Linux caused a warning on Windows.

**Slow tests:** none is left. Each group took one attempt.

| Tests | Before | After | Change |
| --- | --- | --- | --- |
| `queries::history_equals_the_oracle_at_every_page_size` | 8.5 s Windows, 13.6 s WSL2 | at most 1.6 s for each new test on WSL2 | One test per topic, and one insert for all messages instead of two statements per message |
| `paging::statistics_accumulate…`, `running_out_of_time…`, `a_long_scan…` | 5.1 s and 5.6 s Windows, 5.4 s WSL2 | 2.9 s, 0.5 s, 1.9 s | The same insert |
| Five `mqtt-cli` tests in `control::` and `interruption::` | 5.2 to 5.6 s Windows in the package run (one of them alone: 1.9 s) | at most 1.5 s | Loading an output schema searched the whole repository for packages; the tests now give it a context |
