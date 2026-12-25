---
$schema: feature-review.yaml
ready: true
findings: []
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: false
reviewed-by: codex/gpt-6.1-sol
created: "2026-12-25T07:50:18-08:00"
spec: 2026-12-24-mqtt-package-area/spec.md
implemented: false
description: A **feature** review of `2026-12-24-mqtt-package-area/spec.md`
feature: 2026-12-24-mqtt-package-area/review-2.md
previous: 2026-12-24-mqtt-package-area/review-1.md
---

# Review 2

The feature is **production ready under this review's readiness rules**. All four previous findings are verified fixed, including the additional instances listed in the repair ledger. There are no new findings, partial repairs, blocked repairs, or newly discovered siblings.

Fresh Linux verification passed 439 Level-1 tests and 12 Level-2 tests. No test reached five seconds. The Level-2 tests ran the shipped CLI in detached tmux panes and captured the interpreted output without taking window focus. Dependency separation and test-tier coverage checks also passed. Cross-OS and release-environment evidence remain separate from this readiness decision.

## Previous Finding Verification

The required instances below come from the previous review's repair ledger, including its late additions. Each child ID is accounted for in the evidence tables that follow. The previous review has no author rulings and there are no earlier review findings to carry forward. Its `implemented: false` records an incomplete cross-OS validation step, not an unresolved implementation instance; that claim is left unchanged.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1 — Queries that include dollar-prefixed topics can conceal relevant collection gaps | R1-F1.1–R1-F1.20: both search scopes, topic-prefix branches, explicit-filter readers, watches, warnings, unusual concrete topics, and adapters | verified fixed | Public engine regression tests, coverage-validator tests, and inspection of every classification consumer; details below | None |
| R1-F2 — Rejected oversized QoS 1 deliveries are acknowledged instead of ending the session | R1-F2.1–R1-F2.15: both protocols, payload/property limits, both QoS levels, malformed/oversized decoder and WebSocket input, queue/commit failures, acknowledgement ownership, counters, and docs | verified fixed | Scripted-broker tests through the public engine passed; rejected QoS 1 deliveries receive no PUBACK and the affected session ends; details below | None |
| R1-F3 — Interrupted data commands bypass the result envelope | R1-F3.1–R1-F3.14: all execution paths, serializers, mutation IDs, file cleanup, planning, runtime startup, signals, MCP, usage exits, and catalog/docs | verified fixed | Actual CLI process interruption tests passed, including every data serializer; shared path and catalog inspection; details below | None; a Windows console-close event is not independently exercised on this Linux run |
| R1-F4 — Terminal presentation has no real-terminal verification | R1-F4.1–R1-F4.18: every layout family, hostile text, tier wiring, long values, Unicode widths, daemon/MCP diagnostics, and final newline | verified fixed | All 12 actual tmux tests passed; L1 output regressions and layout guards passed; target, recipe, and feature wiring checked; details below | None |

### Coverage and dollar-prefixed topics

The public-engine test `system_topics::a_loss_of_a_system_topic_qualifies_every_answer_that_can_contain_it` establishes a healthy control before introducing one oversized `$SYS/broker/uptime` delivery. It verifies returned topics, coverage, and warning consistency before and after the loss. The implementation qualifies unfiltered results with `coverage_of_prefix("")`, while explicit MQTT filters keep their original matching rules. A prefix such as `$SYS` is conservatively partial because it can also select `$SYSTEM`; this is not a regression.

| Required instance | Verification evidence and result |
| --- | --- |
| R1-F1.1 — Latest search | Public-engine regression: returned system record becomes partial after the loss, with a coverage warning. |
| R1-F1.2 — History search | Same regression with history scope and a fixed start time; partial after the loss. |
| R1-F1.3 — Topics without prefix | Same regression: both ordinary and system records remain visible; the page becomes partial. |
| R1-F1.4 — Prefix `$SYS` | Same regression and `a_prefix_is_covered_by_a_filter_for_all_of_it`: conservatively partial before and after the loss. |
| R1-F1.5 — Prefix `$SYS/` | Same regression: complete before loss, partial afterward. The deeper `$SYS/bro` prefix is also checked. |
| R1-F1.6 — Explicit `$SYS/#` latest | Same regression: partial after the loss. |
| R1-F1.7 — Leading-wildcard latest | Same regression: `#` excludes system records and stays complete; the ordinary-topic control also stays complete. |
| R1-F1.8 — Exact history | Same regression: system-topic history becomes partial; ordinary-topic history stays complete. |
| R1-F1.9 — Export and receipt | Same regression checks the public export page; CLI export passes the page coverage into its receipt. CLI export and parity tests passed. |
| R1-F1.10 — Statistics | Same regression: explicit system-filter statistics become partial. |
| R1-F1.11 — Silence | Same regression: system-filter page becomes partial. `silent.rs` independently qualifies each candidate using its exact topic before assigning a silence category. |
| R1-F1.12 — Gaps | Same regression: the topic-specific loss is returned and the page is partial. |
| R1-F1.13 — Watch admission and completion | Inspected `engine/watch.rs` and `query/tail.rs`: admission uses the requested filter and completion qualifies that same filter. Existing watch tests passed. |
| R1-F1.14 — Message, status, connections | Inspected result types and dispatch: these return individual records/service state without claiming observation coverage. |
| R1-F1.15 — Prefix with no valid MQTT filter | Coverage-validator test checks `$share/`, `$share/group/`, and the oversized derived filter; none falls back to a falsely complete `#` result. |
| R1-F1.16 — Refused, lost, or removed system subscription | `everything_includes_the_system_topics_that_were_to_be_collected` checks refusal, subscribing state, transport loss, and intervals ending before or within the window. |
| R1-F1.17 — Healthy controls | Same validator and public-engine tests: healthy `#` and healthy `#` plus `$SYS/#` are complete; a narrower ordinary subscription is partial for an unfiltered query. |
| R1-F1.18 — Pruning and loss recording | Inspected profile-level prune bounds and `qualify`: temporal pruning adds its warning independently of MQTT matching. A loss with no representable filter applies profile-wide. Existing retention and cursor tests passed. |
| R1-F1.19 — Concrete topic invalid as subscription filter | `a_loss_whose_topic_is_no_filter_counts_against_the_whole_profile` passed: `$share/x` produces a readable profile-wide oversize gap with one known loss. |
| R1-F1.20 — IPC, CLI, MCP, docs | Dispatch and adapters preserve the typed answer and warnings; CLI/MCP parity tests passed. `mqtt/docs/history.md` documents conservative unfiltered and prefix coverage. |

### Rejected delivery accounting

The three decoded-overflow cases are MQTT 3.1.1 payload overflow, MQTT 5 payload overflow, and MQTT 5 property overflow. Each has a valid boundary-sized message as a control. The public-engine tests observe broker-side packets, reconnects, stored bytes, recorded gaps, and the oversize counter. Reading the queue and writer confirms that only an accepted `Content::Message` can own an acknowledgement.

| Required instance | Verification evidence and result |
| --- | --- |
| R1-F2.1 — MQTT 3.1.1, oversized QoS 1 payload | `an_oversize_qos_1_message_ends_the_connection_unacknowledged`: no rejected PUBACK, session ends, fresh session accepts valid data. |
| R1-F2.2 — MQTT 5, oversized QoS 1 payload | Same test and assertions on MQTT 5. |
| R1-F2.3 — MQTT 5, oversized QoS 1 properties | Same test with property overflow and a small payload. |
| R1-F2.4 — MQTT 3.1.1, oversized QoS 0 payload | `an_oversize_qos_0_message_is_a_loss_of_its_topic_alone`: counted loss, valid follow-up stored, no reconnect. |
| R1-F2.5 — MQTT 5, oversized QoS 0 payload | Same test on MQTT 5. |
| R1-F2.6 — MQTT 5, oversized QoS 0 properties | Same test with property overflow. |
| R1-F2.7 — Decoder packet limit | `a_packet_that_cannot_be_read_ends_the_connection_and_is_recorded`: both protocols end the session and record uncertain loss. |
| R1-F2.8 — Malformed MQTT packet/topic | Same test checks truncated topic and wildcard topic on both protocols. |
| R1-F2.9 — Queue, transaction, acknowledgement capacity | `a_qos_1_message_without_room_closes_only_its_own_connection`, `a_failed_commit_is_a_recorded_loss_without_an_acknowledgement`, and `too_many_waiting_acknowledgements_close_the_connection` passed. |
| R1-F2.10 — Batch acknowledgement ownership | Inspected `Content`, `Queue::offer`, `Writer::take`, `store_batch`, and `give_up`: oversize content has no acknowledgement, and a failed message batch clears its acknowledgement list. |
| R1-F2.11 — Activity counter | The decoded-overflow tests assert exactly one oversize event, including QoS 1. |
| R1-F2.12 — Error wording | `ConnectionProblem::Oversize` describes a message over a size limit, covering both configured and fixed limits. |
| R1-F2.13 — WebSocket size refusal | `a_websocket_frame_that_cannot_be_read_is_a_recorded_loss`: both protocols classify the oversized frame as uncertain oversize loss. |
| R1-F2.14 — Operational documentation | Collection, configuration, and troubleshooting pages explain size limits, refusal, and repeated retained-replay reconnects, with remedies. |
| R1-F2.15 — Malformed WebSocket frame | The same WebSocket test uses a reserved opcode on both protocols and verifies an uncertain malformed loss. |

### Interruption and result envelopes

The CLI creates its correlation ID before planning, registers signal handlers before a blocking payload read, and sends all operational completion paths through `Printer`. `Plan::interruption` distinguishes reads, session changes, and broker writes. Four serializer tests use the same waiting-query input and decode the resulting stdout value, checking the schema, unchanged request ID, exit 1, and empty stderr. The distinct execution paths are then tested once each with JSON.

| Required instance | Verification evidence and result |
| --- | --- |
| R1-F3.1 — Watch | `interruption::a_watch_ends_with_one_value` passed. |
| R1-F3.2 — Ordinary query, all data formats | `a_query_ends_with_one_{json,json5,yaml,toml}_value` all passed. |
| R1-F3.3 — Export | `an_export_leaves_no_file` interrupts a pending later page after a temporary file exists; one cancellation result and no leftover file. |
| R1-F3.4 — Save | `a_save_leaves_no_file` verifies the cancellation result and cleanup. |
| R1-F3.5 — Publish | `a_publish_has_an_unknown_outcome` verifies `mqtt.publish.unknown` with the sent ID in error detail. |
| R1-F3.6 — Other controls | `a_session_change_may_have_been_made`, `a_clear_has_an_unknown_outcome`, and `a_person_is_told_how_to_look_up_a_change` verify IDs and truthful outcome/advice. |
| R1-F3.7 — Receipt lookup | `looking_up_a_receipt_changes_nothing` verifies ordinary cancellation without mutation detail. |
| R1-F3.8 — Normal completion | Existing schema, failure, and parity tests passed through the same printer. |
| R1-F3.9 — Planning blocked on payload input | `a_payload_that_is_still_being_read_was_not_sent` synchronizes on consumption of stdin before signaling. A FIFO payload file uses the same blocking planning task and pre-request interruption branch; no separate FIFO guarantee is claimed. |
| R1-F3.10 — Runtime startup failure | `a_program_that_cannot_start_says_so_in_the_chosen_format` induces failure with an open-file limit and verifies the JSON failure envelope. |
| R1-F3.11 — Stop signals | Linux INT tests and `every_way_to_ask_it_to_stop_is_the_same` for TERM/HUP passed. Source inspection confirms Windows Ctrl-C, Ctrl-Break, and close use the same result path; Windows event execution was not repeated here. |
| R1-F3.12 — Usage/help/completions | Inspected early exits before a request exists; existing command tests passed. These remain clap/completion output, rather than operational result envelopes. |
| R1-F3.13 — MCP cancellation/lost replies | Inspected `mqtt-mcp` dispatch and client ID handling; MCP cancellation, EOF, and lost-answer tests passed. Broker changes continue their durable audit independently of the caller. |
| R1-F3.14 — Catalog, schemas, docs, help | Frozen error catalog and output schemas passed. CLI help, CLI/control docs, and the caller skill describe exit 1, cancellation, and receipt lookup without the withdrawn exit-130 contract. |

### Real-terminal presentation

These checks are Level 2: a real tmux pane interprets styles and wrapping, and the test captures its screen. They do not exercise an OS keyboard encoder, which this command-oriented feature does not require. The existing in-process and process tests remain the appropriate evidence for machine formats and signals.

| Required instance | Verification evidence and result |
| --- | --- |
| R1-F4.1 — History/latest/search | `level2_messages_are_a_table_or_records_with_every_value_whole` checks narrow records and a wide table. Latest has additional pane tests; search shares `Present` for `Page<Message>`. |
| R1-F4.2 — Watch | `level2_a_watch_says_why_it_ended_and_how_to_go_on` checks both widths, styles, stop explanation, and exact resume argument. |
| R1-F4.3 — Message | `level2_a_payload_is_shown_whole` checks multiline text, binary base64, properties, and long values at both widths. |
| R1-F4.4 — Topics | `level2_topics_come_with_their_branches` checks narrow/wide topic and branch layouts. |
| R1-F4.5 — Silence | `level2_silence_and_gaps_keep_their_reasons` checks silence categories and long exact topic values. |
| R1-F4.6 — Gaps | Same test checks interruption reason, duration, and unknown loss count in both layouts. |
| R1-F4.7 — Connections | `level2_the_state_of_the_service_is_readable` checks degraded state, refused filter, error, and long topic. |
| R1-F4.8 — Status/statistics | Same test checks readiness, uptime, storage totals, message/duplicate counts, coverage, and timestamps. |
| R1-F4.9 — Receipts | `level2_receipts_name_what_was_done_and_where` checks publish outcome/UUID and export/save destinations at both widths. |
| R1-F4.10 — Hostile broker text | Both `level2_hostile_text_cannot_control_a_{wide,narrow}_terminal` tests passed: topics, payloads, properties, errors, and JSON cannot erase earlier markers, change pane title, or insert the tested active control sequences. |
| R1-F4.11 — Data and pipe fallback | Existing L1 serializer, schema, pipe-fallback, and hostile-text tests passed. |
| R1-F4.12 — Failure advice | `level2_a_failure_says_what_to_do` checks exact stderr advice in both widths. |
| R1-F4.13 — Test selection | Declared `level2` target includes both layout modules; `terminal-tests` is enabled by the live `test-l2` recipe and CI test metadata. `just check-tier-coverage mqtt` reports zero stranded tests. Testing docs and repository skill describe the suite. |
| R1-F4.14 — Truncated code/payload/cursor | Pane tests check long payloads and exact continuation cursors; L1 `values_longer_than_a_row_stay_whole` also passed. Inspected `keep_whole` conversion of over-width code rows. |
| R1-F4.15 — Inserted hyphens | Same exact-value assertions cover topic, timestamp, payload, command, UUID, and path wrapping. `keep_whole` marks words/inline code to prevent renderer hyphenation. |
| R1-F4.16 — Unicode table widths | `level2_wide_characters_keep_the_borders_of_a_table_aligned` and `level2_joined_emoji_are_not_put_in_a_table` passed; ambiguous-width text falls back to records. |
| R1-F4.17 — Daemon/MCP text | Inspected diagnostics and fixed connection-error messages: neither presents broker text as styled terminal content. Existing redaction/process tests passed. |
| R1-F4.18 — Final newline | The L1 empty-result regression passed; `Printer::print` adds a final newline when necessary. Pane end-marker assertions also require results to finish before the next marker. |

## Unblocked Findings

None.

## Blocked Findings

None. No author decision is needed before repair or after this review.

## Spec Review and Verification Levels

Read the specification, implementation plan, previous review and repair ledger, implementation record, MQTT repository skill, and Rust testing skill. Reviewed the repaired code and its callers, the query/storage/control paths, CLI export and rendering, MCP/daemon dispatch, deployment definition, and the corresponding tests and topic documentation. Accepted choices from the first review remain accepted; this review does not enlarge the contract.

| User-facing requirement | Verification level and evidence | Assessment |
| --- | --- | --- |
| Four components; front ends exclude collection/storage dependencies | L1 build/test targets plus fresh `just deps-check` for all four packages | Satisfied |
| Isolated profiles and history surviving restart | L1 public-engine oracle, collection, lifecycle, and daemon-process tests; CLI/MCP parity fixtures | Satisfied |
| Subscription grants, refusal, readiness, reconnects | L1 scripted broker on both MQTT versions, transport/subscription tests, daemon health/process tests | Satisfied |
| Durable bounded ingestion, commit before announcement/PUBACK, explicit losses | L1 broker packet observations, transaction/space/queue faults, recovery, and rejection tests | Satisfied |
| Query order, snapshots, cursor scope/expiry, budgets, previews/ranges, silence and gaps | L1 public-reader oracle, paging, retention, coverage, and watch tests | Satisfied |
| Same library/IPC/CLI/MCP records and failures | L1 frozen answers, real local server, actual front-end process tests, parsed schemas | Satisfied |
| Lossless exports, empty/binary/large payloads, cancellation and no-clobber completion | L1 actual CLI tests with decoded CSV/JSONL, range retrieval, expiry, file conflicts, write failure, and interruption | Satisfied |
| Human-readable layouts, styles, resolved width, Unicode, hostile text | L2 actual tmux captures plus L1 rendering and data controls | Satisfied at the required level |
| Exit codes, exactly one machine-readable operational result, completion discovery | L1 actual CLI process tests; signals are injected as OS signals, not manufactured keyboard bytes | Satisfied; no keyboard-event feature needs Level 3 |
| Independent MCP stdio lifetime and static read tools without daemon | L1 rmcp session and server-process tests, cancellation/EOF, protocol/error tests | Satisfied |
| Opt-in controls, single-grant limits, durable IDs, truthful wire outcomes, inaccessible receipts | L1 authorization and public-engine tests plus CLI/MCP process tests; both MQTT versions and disconnect/restart faults | Satisfied |
| Private endpoint/archive and deployment | L1 ownership, peer, stale-endpoint, daemon-process and static deployment checks; previously recorded real container tests and ten-minute load | No new defect; execution limits below remain explicit |

### Input robustness matrix

Invalid operator configuration defaults to a located typed error before state creation or connection. Invalid local request arguments default to a typed error naming the field before dispatch. Exceptions are deliberate defaults for omitted optional fields and explicitly allowed empty payloads. TOML has no null value; a spelling such as `null` is invalid document syntax. JSON optional arguments use the shared `present` deserializer, so explicit null is rejected separately from omission.

The fresh L1 run executed the existing matrix through public `Config::load` and `RequestFrame::decode`, and the daemon/MCP wiring tests. The shipped configuration is the positive control. No new loader or field validator was added by the repair.

| Shared validator or loader | Shapes checked and public evidence |
| --- | --- |
| Required fields and string validators | Missing, empty, wrong-type, and valid values; config field/location errors, request field/violation errors, and minimal valid request round trips. |
| Bounded integers | Absent optional defaults, valid boundaries, out-of-range/negative values, wrong scalar/array types, and integer overflow; per-field range wiring. JSON null rejection is checked through the shared optional decoder. |
| Profiles and subscription collections | Missing/empty collections, wrong whole type, one invalid element in a mixed list, all-invalid elements, duplicates, and valid controls; subscriptions are not silently filtered. |
| Control grants/actions | Absent/empty enabled grants, malformed collection/element types, missing required fields, action conflicts, prefix/QoS/retain constraints, valid defaults, and disabled grants. |
| Secret/certificate files | Missing, empty, nonregular, oversized and invalid-content cases; password newline handling, token conflicts/redaction, and file accessibility. Disabled control skips token resolution. |
| TOML document loader | Duplicate keys, trailing/invalid content, invalid UTF-8, unsupported null syntax, and file-size ceiling; positive shipped-example control. Daemon `check` tests verify located output and no collection state. |
| Strict JSON loader | Duplicate keys at depth, trailing/invalid content, version/operation/ID checks, field null/type/absence distinctions, and a valid control for every operation. CLI/server and MCP tests verify wiring. |

The requested smell search found `Option` fields in TOML (which cannot represent null), intentional `present` deserializers for optional JSON arguments, and numeric conversions whose failure becomes an explicit range error. No configuration collection is silently emptied by filtering bad elements. The already accepted MCP limitation remains: rmcp supplies parsed argument objects, so duplicate keys at that outer transport boundary are outside the strict local JSON loader's evidence.

### Fresh commands and results

| Command | Result |
| --- | --- |
| `just test` in `mqtt/` | 439 passed: library 247, CLI 110, daemon 33, MCP 49. Twelve L2 tests excluded from this tier. Nextest run `12a048ed-2b95-44e6-9bcd-ea55b68aa82a`; no test at or above five seconds. |
| `just test-l2` in `mqtt/` | All 12 tmux tests passed; 110 L1 tests excluded. Nextest run `ff7afdf9-d53a-4c73-b9dc-083c21d43b8b`; longest test 0.558 s. |
| `just check-tier-coverage mqtt` | Zero stranded tests. |
| `just deps-check` in `mqtt/` | All four dependency graphs satisfy separation rules. |

No Rust source or tests were changed by this review, and no formatting command was run. The review changes only this report, the previous review's `next` link, and corrections to the implementation log. The spec and the previous review's implementation claims remain untouched.

### Reported slow tests

None in either fresh Linux test run. The repair records one speed-repair attempt per earlier group; those attempts close the prior timing concern without requiring another measurement cycle:

| Earlier reported group | Recorded before and after; evidence limits |
| --- | --- |
| `queries::history_equals_the_oracle_at_every_page_size` | Windows 8.5 s and WSL2 13.6 s before; split per-topic tests at most 1.6 s on WSL2 afterward. One bulk insert replaced repeated statements and a guard checks every topic has a test. Isolated before/after timings are not recorded. |
| `paging::statistics_accumulate…`, `running_out_of_time…`, `a_long_scan…` | Repair records Windows 5.1/5.6 s and WSL2 5.4 s before, without a complete per-test mapping; after 2.9/0.5/1.9 s using the same bulk insertion improvement. Isolated measurements are not recorded. |
| Five CLI `control::`/`interruption::` tests | Windows package run 5.2–5.6 s before, with one isolated result of 1.9 s; at most 1.5 s after supplying the schema context instead of rediscovering the repository. The ledger does not name all five or give each isolated measurement. |

The first review also reported older Windows schema-test and WSL2 query measurements. The repaired groups above and this fresh Linux run supersede those measurements for current local readiness; missing historical detail is an evidence limit, not a reopened finding.

### Remaining execution limits

Cross-OS tests and container release measurements were not rerun during this review. The repair reports passing Windows and WSL2 runs and an unexecuted macOS run. No new claim is made about remote-host availability. The implementation record's final-image ten-minute workload reports 60,000 sent/stored messages with no duplicates or gaps and p95 latency of 135 ms; that is previously recorded evidence, not a measurement from this review.

The first review's accepted limits remain: no overnight/final-image long soak, no actual second-user container test, no application-container execution on arm64, no Docker/Compose startup run, no real MCP desktop-host session, and no enforced 1 GiB test-volume cap. Existing tests cover the relevant deterministic behavior, and these limits are not silently promoted into completed release checks. The plan's unchecked tasks remain unchecked.

## Implementation Record Corrections

Corrected two entries in `implementation-log.md` in place and added dated 2026-12-25 notes. They still described the original behavior after its repair: acknowledging decoded oversized QoS 1 messages and exiting 130 without a data result on interruption. Source inspection and the freshly executed public-engine/process regressions establish the current behavior: reject and disconnect without PUBACK for oversized QoS 1, and print a selected-format failure envelope with exit 1 on interruption. These are record corrections, not findings or requests for human review.

## Recurrence

None. No earlier defect remains, regressed, or has a newly found sibling in this review. The repair's extra instances were checked as part of their original findings rather than reported again under new IDs.
