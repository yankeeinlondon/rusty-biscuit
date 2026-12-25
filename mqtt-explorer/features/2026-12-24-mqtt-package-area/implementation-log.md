---
spec: /home/build/wt/rusty-biscuit/feat-mqtt-explorer/mqtt-explorer/features/2026-12-24-mqtt-package-area/spec.md
plan: mqtt-explorer/features/2026-12-24-mqtt-package-area/plan.md
implemented-by: claude/opus
started-phase: "1"
packages:
    - mqtt
    - mqtt-cli
    - mqtt-daemon
    - mqtt-mcp
    - test-toolkit
source_files_during_phase_1:
    - Cargo.toml
    - Cargo.lock
    - justfile
    - tools/test-toolkit/tests/serializer_guard_coverage.rs
    - mqtt/justfile
    - mqtt/cli/Cargo.toml
    - mqtt/cli/src/main.rs
    - mqtt/cli/tests/l1/main.rs
    - mqtt/cli/tests/l1/process.rs
    - mqtt/cli/tests/l1/test_layout.rs
    - mqtt/daemon/Cargo.toml
    - mqtt/daemon/src/main.rs
    - mqtt/daemon/tests/l1/check_command.rs
    - mqtt/daemon/tests/l1/main.rs
    - mqtt/daemon/tests/l1/test_layout.rs
    - mqtt/lib/Cargo.toml
    - mqtt/lib/benches/topic_matching.rs
    - mqtt/lib/src/config.rs
    - mqtt/lib/src/error.rs
    - mqtt/lib/src/lib.rs
    - mqtt/lib/src/model.rs
    - mqtt/lib/src/profile.rs
    - mqtt/lib/src/secret.rs
    - mqtt/lib/src/strict.rs
    - mqtt/lib/src/time.rs
    - mqtt/lib/src/topic.rs
    - mqtt/lib/src/wire.rs
    - mqtt/lib/tests/fixtures/config/example.toml
    - mqtt/lib/tests/fixtures/contract/history_reply.json
    - mqtt/lib/tests/fixtures/two_profiles.json
    - mqtt/lib/tests/l1-engine/main.rs
    - mqtt/lib/tests/l1/broker_url.rs
    - mqtt/lib/tests/l1/config_loading.rs
    - mqtt/lib/tests/l1/fixture_corpus.rs
    - mqtt/lib/tests/l1/main.rs
    - mqtt/lib/tests/l1/request_frames.rs
    - mqtt/lib/tests/l1/results.rs
    - mqtt/lib/tests/l1/test_layout.rs
    - mqtt/lib/tests/l1/time_windows.rs
    - mqtt/lib/tests/l1/topics.rs
    - mqtt/mcp/Cargo.toml
    - mqtt/mcp/src/main.rs
    - mqtt/mcp/tests/l1/main.rs
    - mqtt/mcp/tests/l1/process.rs
    - mqtt/mcp/tests/l1/test_layout.rs
docs_updated_during_phase_1:
    - README.md
    - docs/dependencies.md
    - docs/deployment.yaml
docs_created_during_phase_1:
    - mqtt/README.md
    - mqtt/docs/configuration.md
    - mqtt/docs/dependencies.md
skills_files_updated_during_phase_1: []
decisions-for-review:
    - |-
        Two error codes were added to the list in the spec: `mqtt.request.invalid` for a request that is malformed or has a bad argument, and `mqtt.topic.invalid` for a bad topic name or prefix.
        The spec lists no code for either, and repository rules forbid a catch-all.
        Alternative: reuse `mqtt.filter.invalid` for topics and have one fewer code, at the cost of telling a user their "filter" is wrong when they gave a topic.
        To change it: edit the catalog in `mqtt/lib/src/error.rs`, the frozen list in `tests/l1/results.rs`, and the affected rows in `tests/l1/request_frames.rs`.
    - |-
        Names the spec leaves open were chosen and are now the contract: coverage is `complete`, `partial`, or `unknown`; there are ten gap reasons, such as `collector_down` and `transport_outage`; every mutation returns one `ControlReceipt` type; and `connections` returns a page, not a plain list.
        The spec's API sketch shows a separate `PublishReceipt` and a plain list, but its text asks for paged connections and one receipt lookup by ID.
        Alternative: a receipt type per action, which is more specific but makes the lookup result a union.
        To change it: edit `mqtt/lib/src/model.rs` before the archive and front ends start using these names.
    - |-
        Paths in the configuration file are plain paths, joined to the file's directory. The repository's `FileReference` type is not used, so `~/data` means a directory named `~` and `@/data` is not repository-relative.
        The spec only asks for paths relative to the file.
        Alternative: `FileReference` adds those spellings, but brings a Git library into every client and lets a daemon's paths depend on the repository it was started in.
        To change it: replace `Document::path` in `mqtt/lib/src/config.rs`.
    - |-
        `mqttd check` stops at the first problem in a configuration.
        The spec asks for a located error but not how many.
        Alternative: collect every problem, which saves repeated runs on a badly broken file but turns the single `ConfigError` into a list and can report follow-on errors.
        To change it: collect errors in `mqtt/lib/src/config.rs` and change the return type of `Config::load`.
    - |-
        A subscription the broker refused, or never answered, only counts as a gap for that subscription. If another accepted subscription covers the same topics, those topics still have complete coverage.
        The spec says to count loss "conservatively", including loss that affects one of several overlapping filters, which could also mean the refusal should make both incomplete. Real losses (overload, storage failure, oversized or malformed messages) do count against every overlapping filter.
        Alternative: treat a refusal like a loss. That is more cautious, but one permanently refused `#` would make every answer partial forever.
        To change it: edit `mqtt/lib/src/query/coverage.rs`, its two unit tests, and `mqtt/docs/history.md`.
    - |-
        A time window in which nothing was ever collected reports coverage `unknown`, even when a recorded gap overlaps it. `partial` means that part of the window was collected.
        The spec names the states but does not say which one applies here.
        Alternative: report `partial` whenever a gap is on record, which would hide the difference between "some data" and "none".
        To change it: edit `mqtt/lib/src/query/coverage.rs` and `mqtt/docs/history.md`.
    - |-
        Public names were added: the warning `mqtt.coverage.pruned` (history was deleted inside the window you asked about), the gap reason `clock_changed`, and a `problem` value on storage errors (busy, full, newer schema, and so on).
        The spec asks for typed errors but does not list these.
        Alternative: reuse `mqtt.coverage.gap` for deleted history, at the cost of a user being unable to tell an outage from normal expiry.
        To change it: edit `mqtt/lib/src/error.rs` and `mqtt/lib/src/model.rs` before the front ends depend on the names.
    - |-
        The database tables differ from the draft beside the spec. Added: a connection number on messages and profiles, a marker for payloads that are valid UTF-8, the last live message for each topic, and the newest expired time for each profile. The indexes were changed to match the queries, and the file can shrink after deletions.
        The plan says to use the draft. The spec requires the connection number, and the other columns avoid scanning payloads or guessing at expired history.
        Alternative: keep the draft and calculate these values on each query, which is slower on large archives.
        To change it: edit `mqtt/lib/migrations/0001_history.sql` freely until the first release; after that a second migration is needed.
    - |-
        Opening the archive also records a new collection run and repairs the records left by a crash.
        The plan describes storage and runs as separate modules but not when recovery happens.
        Alternative: a separate "start" call, which would let a tool open the archive for writing without starting a run, but a caller could forget it and show false coverage.
        To change it: split `Store::open` in `mqtt/lib/src/store/mod.rs`.
    - |-
        Before a schema upgrade, a copy of the database is saved in the `backups` directory inside the data directory. The copies are never deleted automatically, and they do not count toward the storage budget.
        Alternative: keep only the newest copy, which saves disk space but could discard the only good one after repeated failed upgrades.
        To change it: edit `mqtt/lib/src/store/migrations.rs`. No upgrade exists yet, so no copies are made today.
    - |-
        If more than 30 seconds pass between the 10-second heartbeats, the host is treated as having been asleep and the missing time is recorded as a gap.
        The spec asks for suspension to be detected but gives no threshold.
        Alternative: a longer threshold gives fewer false gaps on an overloaded host, but short sleeps go unnoticed.
        To change it: edit the limit in `mqtt/lib/src/store/runs.rs`.
    - |-
        Some query behavior was chosen where the spec is silent. A page can be empty and still have a next page, because each page examines at most 2,000 topics or messages. `topics` shows one level below the prefix unless a depth is given, and its branch totals cover the current page only. Statistics add up from page to page, so the last page holds the full totals. `silent` judges topics as of the end of the window.
        Alternative: scan until every page is full, which is simpler for callers but lets a rare match hold a query until its time limit.
        To change it: edit the matching file in `mqtt/lib/src/query/` and `mqtt/docs/history.md`.
    - |-
        A message that is over the configured size limit is recorded as lost under its own topic and then acknowledged, and the connection stays open.
        The spec says to withhold the acknowledgement and close the connection for oversized messages.
        Closing would not save the message. An oversized retained message is sent again on every connection, so the profile would reconnect forever and lose everything else. A packet too large to read at all (about 4 MiB) still closes the connection.
        Alternative: follow the spec literally, which makes the problem louder but can stop collection for that broker.
        To change it: return a refusal for oversized messages in `Queue::offer` in `mqtt/lib/src/engine/ingest.rs`, and update `mqtt/docs/collection.md`.
    - |-
        One error code was added, `mqtt.broker.unavailable`, with a `problem` value such as `refused`, `certificate_untrusted`, or `websocket_rejected`. `mqtt.broker.rejected` is kept for refusals where the broker gave a reason number.
        The spec lists only `mqtt.broker.rejected`.
        Alternative: use `mqtt.broker.rejected` for everything, at the cost of saying "rejected" when the broker is merely offline.
        To change it: edit the catalog in `mqtt/lib/src/error.rs` and the frozen list in `mqtt/lib/tests/l1/results.rs`.
    - |-
        MQTT 5 brokers are told that the collector accepts packets up to about 4 MiB, even when `limits.message_bytes` is smaller.
        An MQTT 5 broker silently skips a message above the size it was told, so telling it the smaller limit would lose messages without any record.
        Alternative: announce the configured limit, which saves network traffic but hides the loss.
        To change it: edit `set_incoming_packet_size_limit` in `mqtt/lib/src/broker/v5.rs`.
    - |-
        Over WebSockets, a server can make the collector hold up to 64 MiB of one WebSocket message in memory. The MQTT client library does not let us set this limit.
        The spec asks for network packets to be bounded. The bound exists, but it is larger than on the other transports.
        Alternative: replace the library's WebSocket handling with our own, which is more code to maintain.
        To change it: give the clients a custom socket in `mqtt/lib/src/broker/v4.rs` and `v5.rs`. The limit is described in `mqtt/docs/collection.md`.
    - |-
        When the archive cannot be written, every profile disconnects until writing works again. Messages already accepted stay in memory and are stored afterwards.
        The spec says to stop accepting new traffic but not whether to stay connected.
        Alternative: stay connected and drop messages, which reconnects faster but may acknowledge nothing for a long time.
        To change it: edit the halt handling in `mqtt/lib/src/engine/ingest.rs` and `gate_moved` in `mqtt/lib/src/engine/supervisor.rs`.
    - |-
        The test that pauses storage holds the database lock before the insert, not between the insert and the commit as the plan describes. A second test makes the transaction fail after the insert. Together they show that nothing is acknowledged or announced before a commit.
        SQLite offers no way to stop between those two steps from outside.
        Alternative: add a test-only pause inside the store, which would put test code in the shipped library.
        To change it: add the hook to `Store::append` in `mqtt/lib/src/store/writer.rs`.
    - |-
        TLS uses the `ring` cryptography library instead of `aws-lc-rs`, the MQTT clients' default.
        On native Windows, TLS tests crashed the whole process under load, which matches a known `aws-lc-rs` fault. The collector could have crashed the same way.
        The cost is that `ring` does not support certificates or keys on the P-521 curve, which are rare.
        Alternative: keep `aws-lc-rs` and build it with `AWS_LC_SYS_NO_JITTER_ENTROPY=1`, which every build of the program would have to remember.
        To change it: edit the client features in `mqtt/lib/Cargo.toml` and the provider in `mqtt/lib/src/broker/mod.rs`.
message-to-agent: |-
    Phase 3 is complete on Linux, native Windows, and WSL2. macOS is UNTESTED for Phases 1, 2, and 3: `ssh bolt` fails with "Host key verification failed" on this machine. Once a person has trusted that host, run `just cross-check` with `--os macos` for the four mqtt packages. TLS, sockets, and file locking are new since the start, so it matters.

    For Phase 4:
    - `mqtt::engine::Engine` is the whole collector: `Engine::start(config)`, `handle()`, `shutdown(deadline)`. `mqtt/lib/examples/collect.rs` shows a complete program. `mqtt/docs/collection.md` explains the behavior.
    - `Handle` has one async method per read operation (twelve). Each returns an `Answer` with `data` and `warnings`, which fits the reply frame. Dropping the future of a call cancels it, including `watch`, so tie it to the client's connection.
    - `Engine::start` already checks the credential and certificate files, takes the archive lock, repairs the last run, and returns before any broker answers. The daemon must take its own endpoint lock and check its directories first.
    - `shutdown` returns a report. Exit nonzero when `clean` is false. After it starts, every handle answers `mqtt.daemon.unavailable`.
    - Readiness is `status.ready`. Liveness needs a check that does not query the archive.
    - The MQTT clients log whole packets, payloads included, to the `log` crate under the target `rumqttc` when a packet is invalid. The daemon's log filter must silence that target. The engine itself logs only profile names, codes, and counts, through `tracing`.
    - The library no longer needs a process-wide rustls provider. It uses one if installed, and `ring` otherwise. Do not switch it back to `aws-lc-rs`: that provider aborted the process on native Windows under CPU load (see `mqtt/docs/dependencies.md`). Before adding a daemon dependency, check that it does not install `aws-lc-rs` as the process-wide provider.
    - The data and runtime directories are compared by spelling only, so the daemon must also catch symlinks and case-insensitive aliases of one directory. The store makes new directories private but does not reject an existing one with loose permissions. `mqttd check` already exists.
    - For tests, reuse `mqtt/lib/tests/l1-engine/broker.rs` (a scripted broker for both versions and all four transports) and `rig.rs` (an engine with short timeouts). Move them to a shared place if the daemon needs them.
    - On native Windows a connection to a closed local port takes about two seconds to fail. Do not write tests that wait for several such failures.

    For later phases:
    - Phase 5: `mqtt-cli` depends only on clap so far. Add the library, renderable, and biscuit-terminal when they are used. An empty page can still have a next page, so follow the cursor and not the row count.
    - Phase 6: request types do not derive JSON Schema yet. Add it behind an optional library feature.
    - Phase 7: `mqtt/docs/history.md` and `mqtt/docs/collection.md` explain coverage, silence, retention, and connection problems for users; build the skill from them.
    - Phase 8: `control.enabled = true` and `[[control.grants]]` are refused with `ControlUnavailable`. Replace `Document::control` in `mqtt/lib/src/config.rs` with the policy parser and update `mqtt/docs/configuration.md`. The `control_log` table exists and is unused. `Handle::status` always returns no receipt.
source_files_during_phase_2:
    - Cargo.lock
    - mqtt/justfile
    - mqtt/lib/Cargo.toml
    - mqtt/lib/build.rs
    - mqtt/lib/benches/storage.rs
    - mqtt/lib/migrations/0001_history.sql
    - mqtt/lib/src/error.rs
    - mqtt/lib/src/lib.rs
    - mqtt/lib/src/model.rs
    - mqtt/lib/src/topic.rs
    - mqtt/lib/src/wire.rs
    - mqtt/lib/src/query/coverage.rs
    - mqtt/lib/src/query/cursor.rs
    - mqtt/lib/src/query/history.rs
    - mqtt/lib/src/query/mod.rs
    - mqtt/lib/src/query/search.rs
    - mqtt/lib/src/query/silent.rs
    - mqtt/lib/src/query/stats.rs
    - mqtt/lib/src/query/topics.rs
    - mqtt/lib/src/store/migrations.rs
    - mqtt/lib/src/store/mod.rs
    - mqtt/lib/src/store/retention.rs
    - mqtt/lib/src/store/runs.rs
    - mqtt/lib/src/store/writer.rs
    - mqtt/lib/tests/common/corpus.rs
    - mqtt/lib/tests/l1-engine/archive.rs
    - mqtt/lib/tests/l1-engine/collection.rs
    - mqtt/lib/tests/l1-engine/common.rs
    - mqtt/lib/tests/l1-engine/linked_libraries.rs
    - mqtt/lib/tests/l1-engine/main.rs
    - mqtt/lib/tests/l1-engine/paging.rs
    - mqtt/lib/tests/l1-engine/queries.rs
    - mqtt/lib/tests/l1-engine/retention.rs
    - mqtt/lib/tests/l1/fixture_corpus.rs
    - mqtt/lib/tests/l1/main.rs
    - mqtt/lib/tests/l1/results.rs
    - mqtt/lib/tests/l1/topics.rs
docs_updated_during_phase_2:
    - docs/dependencies.md
    - mqtt/README.md
    - mqtt/docs/dependencies.md
docs_created_during_phase_2:
    - mqtt/docs/history.md
skills_files_updated_during_phase_2: []
source_files_during_phase_3:
    - Cargo.lock
    - mqtt/lib/Cargo.toml
    - mqtt/lib/examples/collect.rs
    - mqtt/lib/src/broker/mod.rs
    - mqtt/lib/src/broker/session.rs
    - mqtt/lib/src/broker/v4.rs
    - mqtt/lib/src/broker/v5.rs
    - mqtt/lib/src/config.rs
    - mqtt/lib/src/engine/ingest.rs
    - mqtt/lib/src/engine/mod.rs
    - mqtt/lib/src/engine/supervisor.rs
    - mqtt/lib/src/engine/watch.rs
    - mqtt/lib/src/error.rs
    - mqtt/lib/src/lib.rs
    - mqtt/lib/src/query/connections.rs
    - mqtt/lib/src/query/mod.rs
    - mqtt/lib/src/query/tail.rs
    - mqtt/lib/src/store/mod.rs
    - mqtt/lib/src/store/runs.rs
    - mqtt/lib/tests/l1-engine/broker.rs
    - mqtt/lib/tests/l1-engine/collection.rs
    - mqtt/lib/tests/l1-engine/ingestion.rs
    - mqtt/lib/tests/l1-engine/lifecycle.rs
    - mqtt/lib/tests/l1-engine/main.rs
    - mqtt/lib/tests/l1-engine/rig.rs
    - mqtt/lib/tests/l1-engine/subscriptions.rs
    - mqtt/lib/tests/l1-engine/transports.rs
    - mqtt/lib/tests/l1-engine/watching.rs
    - mqtt/lib/tests/l1/results.rs
docs_updated_during_phase_3:
    - docs/dependencies.md
    - mqtt/README.md
    - mqtt/docs/configuration.md
    - mqtt/docs/dependencies.md
    - mqtt/docs/history.md
docs_created_during_phase_3:
    - mqtt/docs/collection.md
skills_files_updated_during_phase_3:
    - .claude/skills/os/windows.md
---

# Implementation Log for 2026-12-24-mqtt-package-area (8 phases)

## Phase 1

**Result:** complete on Linux, native Windows, and WSL2. macOS could not be tested (see "Not verified").

### What was built

- Four workspace packages under `mqtt/`, with an area justfile, entries in the root workspace, area list, README, dependency record, and deployment list. None of `mqtt/` existed before. `homelab/lib/src/mqtt.rs` and `schematic/docs/apis/homelab/mqtt.md` were left alone.
- The library contract: profiles and broker URLs, topic names, filters, matching and coverage, time bounds, result types, the error catalog, the sixteen operation names, and versioned request and reply frames.
- `Config::load` and `Config::check_files`. A refusal names the key, line, column, and rule, and never the value.
- `mqttd check`, brought forward from Phase 4 so that the loader is proven through a shipped binary. `mqtt` only identifies itself, and `mqtt-mcp` refuses to start a session.

### Departures and findings

- `control.enabled = true` is refused until Phase 8 builds the policy. Accepting a policy that nothing enforces would be misleading.
- A `username` alone over `mqtt` or `ws` counts as sending credentials and needs `allow_plaintext = true`.
- serde quotes rejected values in its messages, which would leak passwords and payloads. Messages are therefore reduced to a typed rule before they reach an error.
- Broker URLs are parsed by hand because the `url` crate drops explicit default ports and rewrites paths.
- UI and logging dependencies from the plan's table are added when first used, not now.
- The plan names its log `implementation.md`; this file is that log.

### Dependency record

- 18 third-party packages were added to the lockfile and no existing version moved. All are under MIT, Apache-2.0, or a choice that includes one of them, which `about.toml` accepts.
- `libsqlite3-sys` 0.28.0 is the only version, shared by `rusqlite` 0.31 and `sqlx` 0.8.0. The linked SQLite reports 3.45.0.
- The default library build, `mqtt-cli`, and `mqtt-mcp` link neither SQLx nor an MQTT client. The daemon links no terminal, GUI, or MCP crate. `just deps-check` now enforces this in lint.
- rustls is compiled with only the `aws-lc-rs` provider in `mqtt-daemon`. TLS connections were not exercised.
- `rust-toolchain.toml` is unchanged.

### Requirement to test

| Behavior | Test |
| --- | --- |
| The sample configuration loads with its documented values | `config_loading::the_example_loads_with_the_documented_values` |
| Field shapes (wrong type, range, overflow) | `config_loading::a_number_must_be_an_integer_within_its_range` |
| Each key is wired to its validator | `config_loading::{every_bounded_number…, each_text_key…, a_required_key…, an_unknown_key…}` |
| Conflicting values | `config_loading::{a_budget…, credentials_need…, tls_files_need…}` |
| Document shapes: duplicate, syntax, encoding, size | `config_loading::{a_malformed_document…, an_unusable_file…}` |
| Loading creates nothing | every `config_loading` case, through `Workspace::load` |
| Checking creates nothing and needs no broker | `mqtt-daemon` `check_command::a_valid_configuration…` |
| No secret in errors or `Debug` | `config_loading::no_error_or_debug…`, `request_frames::neither_debug…` |
| Topic matching and coverage | `topics::*`, including an exhaustive check of `covers` against `matches` |
| Broker origin is canonical and stable | `broker_url::*` |
| Operation names, null, duplicate keys, versions, size | `request_frames::*` |
| Reply envelope, error codes, previews, IDs, capabilities | `results::*` |
| Two-broker corpus keeps its cases | `fixture_corpus::the_corpus_holds…` |
| Manual acknowledgement in both clients; linked SQLite | `l1-engine` |

The matrices run in-process against real files (F1/F2). `mqttd` is spawned for one valid file and three refusals. All are L1.

### Tests run

- **Bracket 1:** skipped. `claudine blast-radius` is not in the installed version, and all four packages are new, so their full suites are the blast radius.
- **Bracket 2:** `just test --no-fail-fast` in `mqtt/`: 67 passed (55, 3, 6, 3), none slow. `just lint`, `just doctest`, `just check-canonical mqtt`, `just check-tier-coverage mqtt`, and the plan's `--locked` checks passed. The bench target runs in test mode; no timings were taken.
- **Changed-input tests**, chosen by `affected_scope.py`: `repo-deps` 921 passed and 1 skipped; `sniff` 2, `darkmatter` 1, and `simplified-schema` 1 passed. In `test-toolkit`, 111 of 112 passed; `serializer_guard_covers_every_yaml_backend_package` failed because the new packages were not registered. They were added, and that test binary then passed.
- **Bracket 3:** skipped. No package outside `mqtt/` depends on these.
- **Cross-OS check:** needed because the phase adds path and file handling. Full suites of all four packages ran on native Windows and WSL2: 67 passed on each, none slow.
- `cargo fmt --check` from the plan was not run, following the rule against formatting in this work.

### Not verified

- **macOS:** no test ran. SSH to the rig stopped with "Host key verification failed". Accepting an unverified key was not appropriate in an unattended session.

## Phase 2

The library can now store MQTT messages in a local SQLite archive and answer every read-only query in the contract. No broker connection exists yet; that is Phase 3.

- **Archive.** One writer owns the data directory through a lock file. Messages, topic summaries, and byte counts commit in one transaction. A changed, newer, or foreign schema is refused without touching the file, and an upgrade saves a copy first.
- **Queries.** History, export, latest, topics, search, statistics, silence, gaps, single messages, and storage status. Each page answers from the snapshot taken by the first page, and a cursor works only for the query that produced it.
- **Retention.** Messages expire by age and then by the global byte budget, at most 500 rows per transaction. Topic summaries fall back to the previous message when the newest one expires.
- **Coverage.** Each granted subscription is stored as an interval. A topic is called silent only when a subscription covered it for the whole window and nothing was lost.

### Requirements and the tests that prove them

Tests are in `mqtt/lib/tests/l1-engine/` unless a source file is named.

| Requirement | Proof |
| --- | --- |
| Create, reopen, checksum mismatch, newer schema | `store/migrations.rs`: `an_empty_file_is_created_once_and_then_left_alone`, `an_altered_newer_or_foreign_schema_is_refused_unchanged` |
| Failed migration rolls back | `store/migrations.rs`: `a_failed_upgrade_rolls_back_and_leaves_a_usable_backup` |
| Exclusive owner, connection settings | `an_archive_has_one_owner_at_a_time`, `the_database_uses_a_write_ahead_log_and_can_shrink` |
| Failure at each step stores and counts nothing | `a_failure_at_any_step_stores_nothing_and_counts_nothing` |
| Results equal an in-memory oracle | `history_equals_the_oracle_at_every_page_size`, `topic_views_equal_the_oracle_for_every_filter`, `statistics_equal_the_oracle_and_ignore_other_profiles` |
| Wildcard characters are literal in searches and prefixes | `search_finds_literal_text_in_topics_and_payload_starts`; `query/mod.rs`: `a_topic_range_holds_exactly_its_prefix` |
| Snapshot under concurrent inserts, stale cursors | `later_pages_answer_from_the_first_pages_snapshot`, `a_cursor_expires_when_a_prune_reaches_its_results` |
| Expected indexes | `query/mod.rs`: `queries_seek_and_never_sort` |
| Deleting the latest row, budget, full cleanup | `expiring_the_latest_row_falls_back_to_the_one_before_it`, `the_budget_is_global_and_removes_the_fewest_oldest_messages`, `a_large_expiry_runs_in_bounded_steps_and_can_empty_the_archive` |
| Profile isolation | `profiles_do_not_mix` |
| Idle, refused, and lost subscriptions | `an_idle_subscription_is_complete_and_an_unanswered_one_is_not`, `a_refused_or_lowered_filter_is_a_gap_until_it_is_granted`, `an_overload_records_how_many_messages_were_lost` |
| Crash recovery without double counting | `a_committed_batch_survives_a_crash_and_an_uncommitted_one_does_not`, `a_clean_stop_leaves_an_exact_gap_and_a_crash_an_uncertain_one` |
| Writer refusal, low disk space | `a_locked_database_is_busy_and_the_batch_can_be_repeated`, `low_space_refuses_messages_but_not_reads_or_records` |
| No message data in errors | `a_storage_error_repeats_no_data_and_no_path` |
| Mixed live and retained traffic (checkpoint) | `the_corpus_separates_silence_from_an_outage_and_survives_a_restart` |

### Tests added

New integration tests are in `archive.rs`, `collection.rs`, `paging.rs`, `queries.rs`, and `retention.rs`. `linked_libraries.rs` holds checks moved out of `main.rs`. Unit tests sit beside the store and query code. An existing exhaustive test in `tests/l1/topics.rs` was extended to check filter overlap against real matching. The storage bench is `mqtt/lib/benches/storage.rs`.

### Problems found and fixed

- Startup and subscribing states that began and ended in the same instant were counted as interruptions. Coverage now ignores zero-length states but keeps zero-length loss events.
- Two test inputs did not trigger the case they were written for, and one index expectation was too specific. All three were corrected.

### Gates

| Check | Result |
| --- | --- |
| Slice of the changed code | 86 of 86 passed |
| `just test` in `mqtt` (all four packages) | 134 of 134 passed, none skipped, none slow |
| `just lint`, `just doctest`, tier coverage | passed |
| `test-toolkit` L1 (selected by CI scope) | 591 passed, 4 skipped, none slow |
| `sniff` tests that read `Cargo.lock` (selected by CI scope) | 17 of 17 passed in the two modules |
| Storage bench | 100-message commit 25.8 ms; 50-row history 0.96 ms; 50-topic latest 0.91 ms |

- `claudine` has no `blast-radius` command here, so the slice was chosen by hand from the changed modules.
- The dependents, `mqtt-daemon` and `mqtt-mcp`, ran in full. No existing exported signature changed.
- `cargo fmt --check` from the plan was not run, following the rule against formatting in this work.
- The 4 `test-toolkit` skips were not investigated; this phase did not change that package.

### Operating systems

| OS | `mqtt` | `mqtt-daemon` | `mqtt-mcp` |
| --- | --- | --- | --- |
| Linux | passed | passed | passed |
| Native Windows | 121 of 121 | 6 of 6 | 3 of 3 |
| WSL2 | 122 of 122 | 6 of 6 | 3 of 3 |
| macOS | not run | not run | not run |

`mqtt-cli` ran on Linux only, because it does not depend on the library yet.

**macOS is unverified.** SSH to the rig stopped with "Host key verification failed" before any test started. The key was not accepted, because nobody could vouch for it in an unattended session.

## Phase 3

Built the broker adapters, bounded ingestion, durable watch, and the public engine. No commit was made.

### Requirements and their tests

All tests are in `mqtt/lib/tests/l1-engine/` and drive the public engine against a scripted loopback broker, unless noted.

| Requirement | Tests |
| --- | --- |
| Both MQTT versions over TCP, TLS, WS, WSS | `transports`: `both_versions_collect_over_*` (4), `an_ipv6_address_is_reachable` |
| Correct CA, wrong CA, and hostname mismatch | `transports`: `an_untrusted_certificate_and_a_wrong_name_are_refused_and_told_apart`, `an_unusable_certificate_file_stops_the_start` |
| MQTT 5 metadata and alias reset | `transports`: `version_5_metadata_survives_unchanged`, `a_topic_alias_lasts_for_one_connection` |
| Unavailable first, silent broker, refusal without broker text | `transports`: `a_broker_that_is_offline_at_first_is_collected_once_it_answers`, `a_silent_broker_is_given_up_on`, `a_refusal_is_reported_by_its_code_and_never_by_the_brokers_words` |
| Refused `#` with accepted `zigbee2mqtt/#`, lower QoS, partial SUBACK | `subscriptions`: `a_refused_filter_degrades_the_profile_while_accepted_ones_collect`, `a_lower_grant_is_kept_but_is_not_full_service`, `only_the_refused_filters_are_asked_for_again`, `an_unanswered_subscription_ends_in_a_new_connection` |
| Checkpoint: zero accepted subscriptions is never ready | `subscriptions`: `a_connection_without_an_accepted_subscription_is_never_ready` |
| Only the affected profile degrades; duplicate client ID | `subscriptions`: `trouble_with_one_broker_leaves_the_other_profile_untouched`, `being_replaced_by_the_same_client_id_reconnects_with_growing_delays` |
| No PUBACK or watch row before commit | `ingestion`: `a_message_is_acknowledged_and_announced_only_after_its_commit`, `a_failed_commit_is_a_recorded_loss_without_an_acknowledgement` |
| Crash after commit, replay with DUP; retained replays | `ingestion`: `a_redelivery_after_a_crash_is_a_second_record_marked_as_duplicate`, `retained_messages_replayed_on_every_connection_are_all_kept` |
| QoS 0 pressure, QoS 1 disconnect, ACK bound, fairness | `ingestion`: `qos_0_messages_over_the_limit_are_dropped_and_counted`, `a_qos_1_message_without_room_closes_only_its_own_connection`, `too_many_waiting_acknowledgements_close_the_connection`, `a_batch_takes_turns_between_profiles` |
| Packet bounds and full disk | `ingestion`: `an_oversize_message_is_a_loss_of_its_topic_alone`, `a_packet_that_cannot_be_read_ends_the_connection_and_is_recorded`, `a_full_disk_halts_collection_until_there_is_room` |
| Watch: no SUBSCRIBE, deadline, catch-up, gaps, limits, cancellation | `watching` (6 tests) |
| Shutdown, suspend, one engine per archive | `lifecycle` (5 tests) |
| Writes wait for a locked database | `collection`: `every_write_waits_for_a_locked_database` |

The reconnect delay has a unit test in `engine/supervisor.rs`. The query-plan test in `query/mod.rs` now covers the watch query.

The checkpoint example, `mqtt/lib/examples/collect.rs`, was run by hand against two throwaway brokers, one per MQTT version. Both profiles became ready, all 10 messages were acknowledged, and it exited 0. This run was before the TLS provider change below; the example is compiled by the lint and used no TLS.

### Checks

| Check | Result |
| --- | --- |
| `just test --no-fail-fast` (Linux) | 177 passed, 0 skipped, none at or above 5 s |
| `just lint`, including `deps-check` | pass |
| `just doctest` | 2 passed |
| `just check-tier-coverage mqtt` | nothing stranded |
| Dependents (`mqtt-daemon`, `mqtt-mcp`) | in the area run, pass |

`claudine blast-radius` does not exist in the installed version, so the whole area suite was run instead of a selection.

### Operating systems

| OS | Result |
| --- | --- |
| Native Windows | pass: `mqtt` 164 of 164 in three consecutive runs after the fix; `mqtt-daemon` 6, `mqtt-mcp` 3. `mqtt-cli` passed before the fix and does not depend on the library |
| WSL2 | pass: `mqtt` 165, `mqtt-daemon` 6, `mqtt-mcp` 3. `mqtt-cli` as above |
| macOS | **not tested**: SSH to the rig fails with "Host key verification failed" |

One Windows fix round was needed. Before it, one or two TLS tests per full run aborted the process with `0xc0000409`, and passed when run alone. That matches the `aws-lc` fault described in the `os` skill, though no stack was captured here. The collector itself would have been exposed, so the MQTT clients now use `ring`, and `aws-lc` is no longer in the library's dependency graph. No test is ignored on Windows.

### Departures from the spec and plan

See the Phase 3 entries in `decisions-for-review`: oversized messages, the added error code, the advertised packet size, the WebSocket bound, disconnecting while storage is unavailable, where the writer is paused, and the TLS provider.
