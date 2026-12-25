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
        A decoded message over the configured payload limit or fixed property limit is recorded as lost. For QoS 1, the connection closes without acknowledging that delivery; for QoS 0, collection continues. A packet too large to decode also closes the connection and records uncertain loss.
        Review correction, 2026-12-25: this entry described the original implementation's acknowledgement of oversized QoS 1 deliveries as current behavior. The first review's repair replaced that behavior to follow the spec. Verified by reading `Queue::offer` and the supervisor's rejection path and running `just test` in `mqtt/`: `ingestion::an_oversize_qos_1_message_ends_the_connection_unacknowledged` and `ingestion::an_oversize_qos_0_message_is_a_loss_of_its_topic_alone` passed for both protocol versions and MQTT 5 property overflow. Oversized retained replays can cause repeated reconnects; the remedies are documented in `mqtt/docs/collection.md`.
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
    - |-
        Three error codes were added: `mqtt.daemon.busy` (too many requests at once), `mqtt.endpoint.owned` (another service uses this runtime directory), and `mqtt.path.unsafe` (a directory or socket is not private, with a `problem` value that says why).
        The spec lists no code for these cases, and repository rules forbid a catch-all.
        Alternative: reuse `mqtt.daemon.unavailable` and `mqtt.storage.busy`, at the cost of a user being unable to tell a busy service from a stopped one, or which directory is taken.
        To change it: edit the catalog in `mqtt/lib/src/error.rs`, the frozen list in `mqtt/lib/tests/l1/results.rs`, and the table in `mqtt/docs/daemon.md`.
    - |-
        An existing data or runtime directory that other users can open is refused. The service does not tighten its permissions.
        The spec asks for private directories but not what to do with one that is not.
        Alternative: change the permissions automatically, which is more convenient but could silently lock other programs out of a directory the user pointed at by mistake.
        One effect: on WSL2, a directory under `/mnt/c` is refused, because it is normally open to everyone.
        To change it: edit `ensure` in `mqtt/lib/src/private_dir.rs`.
    - |-
        "Alive" means that the service answers an empty message. It does not test the collector or the archive.
        If the collector or the listener stops working entirely, the service exits with an error, so an answer implies that both are running. A part that is stuck, but has not failed, is not noticed.
        Alternative: have each part report in regularly and call the service dead when one stops. That catches a stuck part, but a slow disk could then cause needless restarts.
        To change it: edit `Session::converse` in `mqtt/daemon/src/server.rs`.
    - |-
        The service handles 64 connections at once, and 8 of them are kept for health checks. A request over the limit is refused at once instead of waiting.
        The spec asks for a fixed limit and reserved capacity without giving numbers.
        Alternative: let requests wait in line, which hides short peaks but makes a client unable to tell waiting from hanging.
        To change it: edit `Limits::default` in `mqtt/daemon/src/server.rs` and the numbers in `mqtt/docs/daemon.md`.
    - |-
        Two options were added to `mqttd run`: `--stop-timeout` (20 seconds by default) and `--log-level`. Logs contain only messages from our own code. Messages from the MQTT and database libraries are dropped at every level, because they can contain payloads.
        The plan asks for a shutdown limit and log filters but not how to set them.
        Alternative: put both in the configuration file, or accept a `RUST_LOG` filter, which helps debugging but could print private messages.
        To change it: edit `Command::Run` and `start_logging` in `mqtt/daemon/src/main.rs`.
    - |-
        Write speed and the number of oversized messages appear in the log's one-minute summary, and in the Rust call `Handle::activity`. They are not part of the `status` answer.
        The spec's status type has no field for them.
        Alternative: add them to `status`, so the CLI and MCP tools can show them. That is easiest before Phase 5 starts using the type.
        To change it: add fields to `Status` in `mqtt/lib/src/model.rs` and fill them in the engine's `status`.
    - |-
        The check that a different user account is refused has not been run with a real second account, and no CI job covers it.
        The plan allows skipping it only when a named CI job covers it, so the task "Exercise isolation" is still open. Creating a second account needs administrator rights, which this session does not have. Instead, tests tell the check to expect another user, and confirm that a directory owned by the administrator is refused.
        Recommended: add the check to the container test planned for Phase 7, which can create a second user.
        Alternative: add a separate CI job now, which gives proof earlier but adds a job for a single test.
    - |-
        The tests that compare `mqtt` with the engine run the daemon's real server inside the test, not a separate `mqttd` process as the plan describes.
        Only one process can own the archive, so an engine in the test and a separate `mqttd` cannot share the same history. One package's tests also cannot find another package's program in CI.
        This required making the server a small library inside `mqtt-daemon`. `mqttd` as a separate process is tested in its own package.
        Alternative: start a real `mqttd` and compare with saved answers, which tests the whole program but not against the engine directly.
        To change it: edit `mqtt/cli/tests/common/service.rs`.
    - |-
        Two error codes were added for files that `mqtt` writes: `mqtt.output.exists` and `mqtt.output.failed`.
        The spec lists no code for either, and repository rules forbid a catch-all.
        Alternative: one code with the reason in its detail, at the cost of a script having to look deeper to notice an existing file.
        To change it: edit the catalog in `mqtt/lib/src/error.rs`, the frozen list in `mqtt/lib/tests/l1/results.rs`, `mqtt/cli/schemas/types.yaml`, and `mqtt/docs/cli.md`.
    - |-
        An interrupted data command exits 1 and prints one failure envelope in the selected format with empty stderr. Reads report `mqtt.request.canceled`; a publish or retained clear awaiting a reply reports `mqtt.publish.unknown` and preserves its request ID. An interrupted session change preserves its ID without claiming that no change occurred.
        Review correction, 2026-12-25: this entry still described the original exit 130 and empty stdout after the first review's repair changed them. Verified by reading `main::run` and `Plan::interruption` and running the `interruption::` tests through `just test` in `mqtt/`, including JSON, JSON5, YAML, TOML, mutations, file cleanup, and interruption while reading stdin.
    - |-
        The export receipt reports two sizes, the payloads and the file, and also the coverage. The spec asks for one byte count.
        Alternative: only the file size, which is simpler but cannot be compared with `mqtt stats`.
        To change it: edit `ExportReceipt` in `mqtt/cli/src/export.rs` and `mqtt/cli/schemas/output/export.yaml`.
    - |-
        In CSV exports, a topic that a spreadsheet would run as a formula gets a leading `'`. The `payload_b64` column is not changed, although base64 can start with `+`.
        Changing it would break decoding, and base64 has no characters that could call a function.
        Alternative: protect every column, which makes each reader undo the change first.
        To change it: edit `csv_row` in `mqtt/cli/src/export.rs`.
    - |-
        `mqtt export` always saves the whole time range, newest first. It has no `--limit` and cannot continue an interrupted export.
        The spec does not mention either. The order is the one the service returns.
        Alternative: oldest first, which suits charts better but needs a new query order in the library.
        To change it: edit `mqtt/cli/src/export.rs`, and `mqtt/lib/src/query/` for the order.
    - |-
        A list that is too wide for the terminal is printed as one short list per row instead of a table.
        The spec asks for narrow terminals to work but not how. The shared table component prints an error in that case.
        Alternative: drop columns until the table fits, which stays compact but hides facts.
        To change it: edit `table` in `mqtt/cli/src/output/results.rs`.
    - |-
        The MCP server handles tool calls itself instead of using the macros of the MCP library (rmcp) that the plan names.
        The macros sort the tools by name, repeat a rejected argument value in the error text, and give errors without our codes. The plan allows an equivalent.
        Alternative: use the macros and accept untyped errors for bad arguments, for about 60 fewer lines.
        To change it: `mqtt/mcp/src/server.rs` and `tools.rs`; the tests in `mqtt/mcp/tests/l1/failures.rs` that expect `mqtt.request.invalid` would change.
    - |-
        The argument schemas of the tools are produced by a small module in the `mqtt` library, from the same definitions that decode a request.
        The plan says to derive them and does not say how. The usual crate, schemars, would have added a dependency to the library and would not know our limits, such as "at most 200 items".
        Alternative: schemars with hand-written limits. That is a standard tool, but the limits would exist twice.
        To change it: `mqtt/lib/src/schema.rs` and the `arguments!` macro in `wire.rs`. The checked listing in `mqtt/mcp/tests/l1/snapshots` shows what changes for a host.
    - |-
        The tools do not advertise a schema of their results. The results are the same JSON as `mqtt --output json`, which `mqtt/docs/cli.md` documents.
        Neither the spec nor the plan asks for one. Advertising it would add much text to every session of a model.
        To change it: fill `output_schema` in `mqtt/mcp/src/tools.rs`, from the schemas in `mqtt/cli/schemas/output`.
    - |-
        The short text beside each result never contains a topic or a payload; it gives counts, coverage, and what to do next. The messages are only in the structured part.
        This keeps text written by strangers out of the part a model reads as prose. The cost: a host that passes on only the text shows no messages at all, and `mqtt/docs/mcp.md` says so.
        Alternative: repeat the JSON in the text, as the MCP specification suggests for old hosts. It works everywhere, but doubles the size and mixes the untrusted text in.
        To change it: `result` in `mqtt/mcp/src/results.rs`, and the parity tests that forbid a topic in the summary.
    - |-
        Every tool is marked read-only and also "open world", the MCP hint that a tool deals with outside parties.
        The tools only talk to the local daemon, but what they return was written by whoever can publish to the broker, so some hosts may ask for more confirmation.
        To change it: one annotation in `mqtt/mcp/src/tools.rs`.
    - |-
        The CLI and the MCP server are not run side by side in one test. Each is compared with the same recorded answer for all twelve questions, and the MCP tests also compare with the engine.
        A package's tests cannot find another package's program in CI. One question was also asked of both real programs by hand, with equal results.
        Alternative: one test that builds and runs both programs, which needs its own package or CI step.
        To change it: `mqtt/cli/tests/common/answers.rs` and the recorded file `mqtt/lib/tests/fixtures/two_profiles_answers.json`.
    - |-
        If an MCP host sends the same argument name twice in one call, the last one counts. The daemon's own protocol refuses such a request.
        The MCP library parses the message before our code sees it. The value that counts is still fully checked.
        To change it: read the messages ourselves before the MCP library does, which means owning part of the protocol.
    - |-
        The container was tested with Podman, not with Docker, and never started through Docker Compose.
        The plan expects a Docker host. This machine has none and may not install one, so Podman ran without special rights and with a single user ID. Docker Compose 2.32 checked the syntax of `compose.yaml`, and the tests take the limits (memory, read-only files, no rights) from that file.
        Two things differ from a real installation: the memory-only directories belong to the right user in another way, and files were copied into the image without changing their owner.
        To close this: run `just test-real` and `just release-check` on a host with Docker.
    - |-
        The soak ran for one hour, not overnight.
        The plan asks for a night with a broker outage. The hour had the same shape: nothing connected, and the broker down for a minute. It cannot show slow growth over many hours, or a day of retention.
        To close this: `just soak 480` on a host with a container engine. The task "Measure reliability" stays unchecked until then.
    - |-
        A wrong answer in the library was fixed in this phase, although the phase is about packaging.
        While the disk was full, or the archive could not be written, queries still said that coverage was `complete`, and no gap was listed. The spec forbids that. Now no result is `complete` from the moment storing stops, and gaps are saved as soon as there is room for them.
        There was no real alternative; leaving it would have made the release untrue in its most important promise.
        To look at it: `blind_since` in `mqtt/lib/src/query/mod.rs`, and `halt` in `mqtt/lib/src/engine/ingest.rs`.
    - |-
        The image has no shell and no package manager. It is based on Google's "distroless" image for Debian 13.
        The spec asks for a "compatible minimal runtime". The cost: nobody can open a shell in the container to look around, and the backup command in the guide uses a separate Debian image.
        Alternative: `debian:trixie-slim`, which is easier to inspect, but larger and with far more programs to keep patched.
        To change it: the `base` stage in `mqtt/deploy/Dockerfile`.
    - |-
        Each program in the image is compiled by its own build command.
        One command for all three is faster, but Rust then shares optional features between them, and the two query programs would contain the database and the broker clients. The rule is that they do not.
        To change it: the loop in the `builder` stage of `mqtt/deploy/Dockerfile`.
    - |-
        The example configuration moved from the library's test files to `mqtt/deploy/config.example.toml`, and the tests now read it there.
        The plan asks for the file but not for the move. With one file, the example that people copy is the one that is tested.
    - |-
        The delay from sending to seeing a message was measured with a reader that waits for new messages, about every 100 ms, and not by repeating a history query.
        The spec says "first successful read" and leaves the method open. The waiting query reads the same stored messages and is what an agent would use. A repeated history query would add its own interval to the result.
        To change it: the `live` part of `mqtt/lib/examples/load.rs`.
    - |-
        The container tests do not run in CI.
        The plan calls for an opted-in test host. They need two image builds and several containers, about five minutes. The other tests cover the same behavior without a container, and a small CI test checks the pinned versions and the restrictions in `compose.yaml`.
        Alternative: one nightly Linux job. It would catch a broken Dockerfile, which nothing in CI does today.
        To change it: add a job that calls `just test-real` with `MQTT_CONTAINERS_REQUIRED=1`.
    - |-
        The 1 GiB limit on the volume was checked by looking at the size of the files, not enforced.
        The engine that was available cannot limit the size of a volume. The files reached 28 MB, so the limit was never near.
    - |-
        A control section that is switched off is still checked, but its grants do nothing.
        The spec only says that an enabled section needs a grant. This way a malformed grant shows before control is switched on, and `enabled = false` is a complete off switch. Disabled grants are discarded after structural validation, so their token files are not read.
        Review correction, 2026-12-25: this entry previously said a missing token file stops the service while control is off. A direct run of `mqttd check --config` with `enabled = false`, a structurally valid publish grant, and a nonexistent token file exited 0 and reported a valid configuration. `Document::control` returns an empty grant list when disabled, so `Config::control_tokens` has no files to read.
        To change it: `Config::control_tokens` in `mqtt/lib/src/config.rs`.
    - |-
        One grant holds either topic actions (`publish`, `clear_retained`) or session actions (`connect`, `disconnect`), never both, and a `clear_retained` grant must set `max_qos = 1` and `allow_retain = true`.
        Topic limits mean nothing for a session, and deleting a retained message is a retained publish at QoS 1. Refusing a contradictory grant is safer than ignoring part of it. The cost: a longer file for someone who needs both.
        To change it: `mqtt/lib/src/control/policy.rs`.
    - |-
        The configuration accepts at most 64 grants, and `anonymous` is not allowed as a principal, because denials without a valid token are recorded under that name.
        Neither is in the spec. To change it: `mqtt/lib/src/control/policy.rs`.
    - |-
        A request ID that was used before is refused with `mqtt.request.invalid`, and the IDs of denied requests count as used.
        The alternative was a new error code or returning the earlier receipt. A new code would change the frozen list of codes, and the earlier receipt could belong to someone else.
        To change it: `Violation::RequestIdUsed` in `mqtt/lib/src/error.rs` and `lib/src/engine/control.rs`.
    - |-
        A publish to a profile that is not connected fails at once with `mqtt.broker.unavailable`, and its request ID stays unused.
        Nothing was attempted, so the same ID may be sent again. The alternative, recording it as rejected, would fill the record while a broker is away.
    - |-
        The outcome `rejected` also covers a message that was certainly not sent, for example because it exceeds a limit that the broker announced.
        The spec lists no outcome for this. A separate one would be more exact, but would add a value to the published schema.
    - |-
        At most four changes run at once, for all profiles together, and a fifth fails with `mqtt.daemon.busy`.
        A limit for each profile would keep one slow broker from blocking the others, but needs more code. Each publish waits at most 5 s, so a blocked place is free again soon.
        To change it: `CONTROLS` in `mqtt/lib/src/engine/control.rs`.
    - |-
        Asking for a receipt without a token is an error, and a receipt that the token may not see is reported like one that does not exist.
        The command `mqtt status --request-id` then says on standard error that the request is unknown and still exits with 0, because the question was answered. A script has to read `receipt`, not the exit code.
    - |-
        An MCP server that cannot reach `mqttd` at its start offers only the reading tools and says so on standard error. An unusable token file ends it.
        The alternative was to end in both cases, but then an agent could not read the history after a restart of the service either. The cost: the MCP server has to be restarted to get the changing tools.
        To change it: `granted` in `mqtt/mcp/src/server.rs`.
    - |-
        `mqtt_status` sends the control token only when it is asked for a receipt.
        Everything else in the status is the same for everybody, so the token is not used more often than needed. As a result `capabilities` in a plain status lists only the reading operations.
    - |-
        Configuration errors no longer print their code twice.
        `mqttd check` printed `(mqtt.config.invalid) (mqtt.config.invalid)` since Phase 1, unlike the documentation. The text inside the JSON field `message` lost the code as well; the field `code` is unchanged.
message-to-agent: |-
    All eight phases are built. Three earlier tasks stay unticked, because each needs a host that this one is not:
    - "Exercise isolation" (Phase 4): the test `real_another_user_can_neither_ask_nor_pose_as_the_service` skips where the container engine has only one user ID. Any normal Docker host runs it.
    - "Measure reliability": the overnight soak. On a host with Docker or Podman: `just soak 480` in `mqtt/`.
    - "Release collector": Docker itself and arm64. Run `just test-real` and `just release-check` on an amd64 Docker host and on an arm64 one, then correct "Not tried yet" in `mqtt/docs/deployment.md`.
    - macOS is UNTESTED for all eight phases: SSH to the build host fails with "Host key verification failed". Once its key is trusted, run `just cross-check <package> --os macos` for `mqtt`, `mqtt-cli`, `mqtt-daemon`, and `mqtt-mcp`.

    For the review: start with `mqtt/lib/src/control/authorize.rs` (who may do what), `mqtt/lib/src/engine/control.rs` (record, then send), and `obey` and `publish` in `mqtt/lib/src/engine/supervisor.rs`. After a change to the service, rebuild the image and repeat `just release-check`: the published numbers name one image digest.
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
source_files_during_phase_4:
    - Cargo.lock
    - mqtt/daemon/Cargo.toml
    - mqtt/daemon/src/config.rs
    - mqtt/daemon/src/health.rs
    - mqtt/daemon/src/lifecycle.rs
    - mqtt/daemon/src/main.rs
    - mqtt/daemon/src/server.rs
    - mqtt/daemon/src/server/tests.rs
    - mqtt/daemon/tests/l1/main.rs
    - mqtt/daemon/tests/l1/process.rs
    - mqtt/daemon/tests/l1/running.rs
    - mqtt/lib/Cargo.toml
    - mqtt/lib/src/client.rs
    - mqtt/lib/src/config.rs
    - mqtt/lib/src/engine/ingest.rs
    - mqtt/lib/src/engine/mod.rs
    - mqtt/lib/src/engine/watch.rs
    - mqtt/lib/src/error.rs
    - mqtt/lib/src/ipc/codec.rs
    - mqtt/lib/src/ipc/mod.rs
    - mqtt/lib/src/ipc/unix.rs
    - mqtt/lib/src/ipc/windows.rs
    - mqtt/lib/src/lib.rs
    - mqtt/lib/src/private_dir.rs
    - mqtt/lib/src/query/mod.rs
    - mqtt/lib/src/wire.rs
    - mqtt/lib/tests/common/broker.rs
    - mqtt/lib/tests/l1-engine/broker.rs
    - mqtt/lib/tests/l1-engine/lifecycle.rs
    - mqtt/lib/tests/l1-engine/main.rs
    - mqtt/lib/tests/l1/local_connection.rs
    - mqtt/lib/tests/l1/main.rs
    - mqtt/lib/tests/l1/results.rs
docs_updated_during_phase_4:
    - docs/dependencies.md
    - mqtt/README.md
    - mqtt/docs/collection.md
    - mqtt/docs/configuration.md
    - mqtt/docs/dependencies.md
    - mqtt/docs/history.md
docs_created_during_phase_4:
    - mqtt/docs/daemon.md
skills_files_updated_during_phase_4:
    - .claude/skills/os/windows.md
source_files_during_phase_5:
    - Cargo.lock
    - mqtt/cli/Cargo.toml
    - mqtt/cli/schemas/output/connections.yaml
    - mqtt/cli/schemas/output/export.yaml
    - mqtt/cli/schemas/output/gaps.yaml
    - mqtt/cli/schemas/output/history.yaml
    - mqtt/cli/schemas/output/latest.yaml
    - mqtt/cli/schemas/output/message.yaml
    - mqtt/cli/schemas/output/search.yaml
    - mqtt/cli/schemas/output/silent.yaml
    - mqtt/cli/schemas/output/stats.yaml
    - mqtt/cli/schemas/output/status.yaml
    - mqtt/cli/schemas/output/topics.yaml
    - mqtt/cli/schemas/output/watch.yaml
    - mqtt/cli/schemas/types.yaml
    - mqtt/cli/src/args.rs
    - mqtt/cli/src/execute.rs
    - mqtt/cli/src/export.rs
    - mqtt/cli/src/main.rs
    - mqtt/cli/src/output/mod.rs
    - mqtt/cli/src/output/results.rs
    - mqtt/cli/src/output/snapshots/mqtt__output__tests__connections_on_a_narrow_terminal.snap
    - mqtt/cli/src/output/snapshots/mqtt__output__tests__connections_on_a_wide_terminal.snap
    - mqtt/cli/src/output/snapshots/mqtt__output__tests__gaps_on_a_narrow_terminal.snap
    - mqtt/cli/src/output/snapshots/mqtt__output__tests__gaps_on_a_wide_terminal.snap
    - mqtt/cli/src/output/snapshots/mqtt__output__tests__history_on_a_narrow_terminal.snap
    - mqtt/cli/src/output/snapshots/mqtt__output__tests__history_on_a_wide_terminal.snap
    - mqtt/cli/src/output/snapshots/mqtt__output__tests__payload_on_a_narrow_terminal.snap
    - mqtt/cli/src/output/snapshots/mqtt__output__tests__payload_on_a_wide_terminal.snap
    - mqtt/cli/src/output/snapshots/mqtt__output__tests__silent_on_a_narrow_terminal.snap
    - mqtt/cli/src/output/snapshots/mqtt__output__tests__silent_on_a_wide_terminal.snap
    - mqtt/cli/src/output/snapshots/mqtt__output__tests__status_on_a_narrow_terminal.snap
    - mqtt/cli/src/output/snapshots/mqtt__output__tests__status_on_a_wide_terminal.snap
    - mqtt/cli/src/output/snapshots/mqtt__output__tests__topics_on_a_narrow_terminal.snap
    - mqtt/cli/src/output/snapshots/mqtt__output__tests__topics_on_a_wide_terminal.snap
    - mqtt/cli/src/output/tests.rs
    - mqtt/cli/src/output/text.rs
    - mqtt/cli/tests/common/command.rs
    - mqtt/cli/tests/common/fake.rs
    - mqtt/cli/tests/common/service.rs
    - mqtt/cli/tests/l1/exports.rs
    - mqtt/cli/tests/l1/failures.rs
    - mqtt/cli/tests/l1/main.rs
    - mqtt/cli/tests/l1/parity.rs
    - mqtt/cli/tests/l1/process.rs
    - mqtt/cli/tests/l1/schemas.rs
    - mqtt/daemon/Cargo.toml
    - mqtt/daemon/src/lib.rs
    - mqtt/daemon/src/lifecycle.rs
    - mqtt/daemon/src/main.rs
    - mqtt/justfile
    - mqtt/lib/src/error.rs
    - mqtt/lib/src/lib.rs
    - mqtt/lib/src/wire.rs
    - mqtt/lib/tests/l1/results.rs
docs_updated_during_phase_5:
    - docs/dependencies.md
    - mqtt/README.md
    - mqtt/docs/daemon.md
    - mqtt/docs/dependencies.md
    - mqtt/docs/history.md
docs_created_during_phase_5:
    - mqtt/docs/cli.md
skills_files_updated_during_phase_5: []
source_files_during_phase_6:
    - Cargo.lock
    - mqtt/cli/tests/common/answers.rs
    - mqtt/cli/tests/common/fake.rs
    - mqtt/cli/tests/common/service.rs
    - mqtt/cli/tests/l1/main.rs
    - mqtt/cli/tests/l1/parity.rs
    - mqtt/lib/src/broker/v4.rs
    - mqtt/lib/src/broker/v5.rs
    - mqtt/lib/src/lib.rs
    - mqtt/lib/src/schema.rs
    - mqtt/lib/src/wire.rs
    - mqtt/lib/tests/common/broker.rs
    - mqtt/lib/tests/fixtures/two_profiles_answers.json
    - mqtt/lib/tests/l1-engine/ingestion.rs
    - mqtt/mcp/Cargo.toml
    - mqtt/mcp/src/main.rs
    - mqtt/mcp/src/results.rs
    - mqtt/mcp/src/server.rs
    - mqtt/mcp/src/tools.rs
    - mqtt/mcp/tests/l1/documentation.rs
    - mqtt/mcp/tests/l1/failures.rs
    - mqtt/mcp/tests/l1/main.rs
    - mqtt/mcp/tests/l1/parity.rs
    - mqtt/mcp/tests/l1/process.rs
    - mqtt/mcp/tests/l1/protocol.rs
    - mqtt/mcp/tests/l1/separation.rs
    - mqtt/mcp/tests/l1/session.rs
    - mqtt/mcp/tests/l1/snapshots/l1__tools__the_tools_are_the_read_operations_and_need_no_daemon.snap
    - mqtt/mcp/tests/l1/tools.rs
docs_updated_during_phase_6:
    - docs/dependencies.md
    - mqtt/README.md
    - mqtt/docs/daemon.md
    - mqtt/docs/dependencies.md
docs_created_during_phase_6:
    - mqtt/docs/mcp.md
skills_files_updated_during_phase_6: []
source_files_during_phase_7:
    - .config/nextest.toml
    - Cargo.lock
    - mqtt/daemon/Cargo.toml
    - mqtt/daemon/tests/l1/deployment.rs
    - mqtt/daemon/tests/l1/main.rs
    - mqtt/daemon/tests/real/load.rs
    - mqtt/daemon/tests/real/main.rs
    - mqtt/daemon/tests/real/operation.rs
    - mqtt/daemon/tests/real/rig.rs
    - mqtt/daemon/tests/real/trouble.rs
    - mqtt/deploy/.gitignore
    - mqtt/deploy/Dockerfile
    - mqtt/deploy/Dockerfile.dockerignore
    - mqtt/deploy/compose.yaml
    - mqtt/deploy/config.example.toml
    - mqtt/justfile
    - mqtt/lib/Cargo.toml
    - mqtt/lib/benches/storage.rs
    - mqtt/lib/examples/load.rs
    - mqtt/lib/src/engine/ingest.rs
    - mqtt/lib/src/query/coverage.rs
    - mqtt/lib/src/query/mod.rs
    - mqtt/lib/tests/l1-engine/ingestion.rs
    - mqtt/lib/tests/l1/config_loading.rs
docs_updated_during_phase_7:
    - CLAUDE.md
    - README.md
    - docs/dependencies.md
    - mqtt/README.md
    - mqtt/docs/daemon.md
    - mqtt/docs/dependencies.md
    - mqtt/docs/history.md
    - mqtt/docs/mcp.md
docs_created_during_phase_7:
    - mqtt/cli/README.md
    - mqtt/daemon/README.md
    - mqtt/docs/deployment.md
    - mqtt/docs/security.md
    - mqtt/docs/testing.md
    - mqtt/docs/troubleshooting.md
    - mqtt/lib/README.md
    - mqtt/mcp/README.md
skills_files_updated_during_phase_7:
    - .claude/skills/mqtt/SKILL.md
    - mqtt/docs/use-skills/use-mqtt/SKILL.md
    - mqtt/docs/use-skills/use-mqtt/commands.md
    - mqtt/docs/use-skills/use-mqtt/service.md
source_files_during_phase_8:
    - Cargo.lock
    - mqtt/cli/schemas/output/clear-retained.yaml
    - mqtt/cli/schemas/output/connect.yaml
    - mqtt/cli/schemas/output/disconnect.yaml
    - mqtt/cli/schemas/output/publish.yaml
    - mqtt/cli/schemas/output/status.yaml
    - mqtt/cli/schemas/types.yaml
    - mqtt/cli/src/args.rs
    - mqtt/cli/src/execute.rs
    - mqtt/cli/src/main.rs
    - mqtt/cli/src/output/mod.rs
    - mqtt/cli/src/output/results.rs
    - mqtt/cli/tests/common/fake.rs
    - mqtt/cli/tests/common/service.rs
    - mqtt/cli/tests/l1/control.rs
    - mqtt/cli/tests/l1/exports.rs
    - mqtt/cli/tests/l1/main.rs
    - mqtt/cli/tests/l1/process.rs
    - mqtt/cli/tests/l1/schemas.rs
    - mqtt/daemon/src/server.rs
    - mqtt/daemon/src/server/tests.rs
    - mqtt/daemon/tests/l1/check_command.rs
    - mqtt/daemon/tests/l1/running.rs
    - mqtt/daemon/tests/real/control.rs
    - mqtt/daemon/tests/real/main.rs
    - mqtt/daemon/tests/real/rig.rs
    - mqtt/deploy/config.example.toml
    - mqtt/lib/Cargo.toml
    - mqtt/lib/src/broker/mod.rs
    - mqtt/lib/src/broker/session.rs
    - mqtt/lib/src/broker/v4.rs
    - mqtt/lib/src/broker/v5.rs
    - mqtt/lib/src/client.rs
    - mqtt/lib/src/config.rs
    - mqtt/lib/src/control/authorize.rs
    - mqtt/lib/src/control/mod.rs
    - mqtt/lib/src/control/policy.rs
    - mqtt/lib/src/control/receipt.rs
    - mqtt/lib/src/engine/control.rs
    - mqtt/lib/src/engine/ingest.rs
    - mqtt/lib/src/engine/mod.rs
    - mqtt/lib/src/engine/supervisor.rs
    - mqtt/lib/src/error.rs
    - mqtt/lib/src/lib.rs
    - mqtt/lib/src/model.rs
    - mqtt/lib/src/query/mod.rs
    - mqtt/lib/src/secret.rs
    - mqtt/lib/src/store/mod.rs
    - mqtt/lib/src/store/runs.rs
    - mqtt/lib/src/wire.rs
    - mqtt/lib/tests/common/broker.rs
    - mqtt/lib/tests/l1-engine/control.rs
    - mqtt/lib/tests/l1-engine/main.rs
    - mqtt/lib/tests/l1/config_loading.rs
    - mqtt/mcp/src/main.rs
    - mqtt/mcp/src/results.rs
    - mqtt/mcp/src/server.rs
    - mqtt/mcp/src/tools.rs
    - mqtt/mcp/tests/l1/control.rs
    - mqtt/mcp/tests/l1/main.rs
    - mqtt/mcp/tests/l1/process.rs
    - mqtt/mcp/tests/l1/session.rs
    - mqtt/mcp/tests/l1/snapshots/l1__control__the_changing_tools_are_described_as_what_they_are.snap
    - mqtt/mcp/tests/l1/snapshots/l1__tools__the_tools_are_the_read_operations_and_need_no_daemon.snap
    - mqtt/mcp/tests/l1/tools.rs
docs_updated_during_phase_8:
    - docs/dependencies.md
    - mqtt/README.md
    - mqtt/docs/cli.md
    - mqtt/docs/collection.md
    - mqtt/docs/configuration.md
    - mqtt/docs/daemon.md
    - mqtt/docs/dependencies.md
    - mqtt/docs/deployment.md
    - mqtt/docs/history.md
    - mqtt/docs/mcp.md
    - mqtt/docs/security.md
    - mqtt/docs/troubleshooting.md
docs_created_during_phase_8:
    - mqtt/docs/control.md
skills_files_updated_during_phase_8:
    - .claude/skills/mqtt/SKILL.md
    - mqtt/docs/use-skills/use-mqtt/SKILL.md
    - mqtt/docs/use-skills/use-mqtt/control.md
source-code:
    - .config/nextest.toml
    - Cargo.lock
    - Cargo.toml
    - justfile
    - mqtt/cli/Cargo.toml
    - mqtt/cli/schemas/output/clear-retained.yaml
    - mqtt/cli/schemas/output/connect.yaml
    - mqtt/cli/schemas/output/connections.yaml
    - mqtt/cli/schemas/output/disconnect.yaml
    - mqtt/cli/schemas/output/export.yaml
    - mqtt/cli/schemas/output/gaps.yaml
    - mqtt/cli/schemas/output/history.yaml
    - mqtt/cli/schemas/output/latest.yaml
    - mqtt/cli/schemas/output/message.yaml
    - mqtt/cli/schemas/output/publish.yaml
    - mqtt/cli/schemas/output/search.yaml
    - mqtt/cli/schemas/output/silent.yaml
    - mqtt/cli/schemas/output/stats.yaml
    - mqtt/cli/schemas/output/status.yaml
    - mqtt/cli/schemas/output/topics.yaml
    - mqtt/cli/schemas/output/watch.yaml
    - mqtt/cli/schemas/types.yaml
    - mqtt/cli/src/args.rs
    - mqtt/cli/src/execute.rs
    - mqtt/cli/src/export.rs
    - mqtt/cli/src/main.rs
    - mqtt/cli/src/output/mod.rs
    - mqtt/cli/src/output/results.rs
    - mqtt/cli/src/output/snapshots/mqtt__output__tests__connections_on_a_narrow_terminal.snap
    - mqtt/cli/src/output/snapshots/mqtt__output__tests__connections_on_a_wide_terminal.snap
    - mqtt/cli/src/output/snapshots/mqtt__output__tests__gaps_on_a_narrow_terminal.snap
    - mqtt/cli/src/output/snapshots/mqtt__output__tests__gaps_on_a_wide_terminal.snap
    - mqtt/cli/src/output/snapshots/mqtt__output__tests__history_on_a_narrow_terminal.snap
    - mqtt/cli/src/output/snapshots/mqtt__output__tests__history_on_a_wide_terminal.snap
    - mqtt/cli/src/output/snapshots/mqtt__output__tests__payload_on_a_narrow_terminal.snap
    - mqtt/cli/src/output/snapshots/mqtt__output__tests__payload_on_a_wide_terminal.snap
    - mqtt/cli/src/output/snapshots/mqtt__output__tests__silent_on_a_narrow_terminal.snap
    - mqtt/cli/src/output/snapshots/mqtt__output__tests__silent_on_a_wide_terminal.snap
    - mqtt/cli/src/output/snapshots/mqtt__output__tests__status_on_a_narrow_terminal.snap
    - mqtt/cli/src/output/snapshots/mqtt__output__tests__status_on_a_wide_terminal.snap
    - mqtt/cli/src/output/snapshots/mqtt__output__tests__topics_on_a_narrow_terminal.snap
    - mqtt/cli/src/output/snapshots/mqtt__output__tests__topics_on_a_wide_terminal.snap
    - mqtt/cli/src/output/tests.rs
    - mqtt/cli/src/output/text.rs
    - mqtt/cli/tests/common/answers.rs
    - mqtt/cli/tests/common/command.rs
    - mqtt/cli/tests/common/fake.rs
    - mqtt/cli/tests/common/service.rs
    - mqtt/cli/tests/l1/control.rs
    - mqtt/cli/tests/l1/exports.rs
    - mqtt/cli/tests/l1/failures.rs
    - mqtt/cli/tests/l1/main.rs
    - mqtt/cli/tests/l1/parity.rs
    - mqtt/cli/tests/l1/process.rs
    - mqtt/cli/tests/l1/schemas.rs
    - mqtt/cli/tests/l1/test_layout.rs
    - mqtt/daemon/Cargo.toml
    - mqtt/daemon/src/config.rs
    - mqtt/daemon/src/health.rs
    - mqtt/daemon/src/lib.rs
    - mqtt/daemon/src/lifecycle.rs
    - mqtt/daemon/src/main.rs
    - mqtt/daemon/src/server.rs
    - mqtt/daemon/src/server/tests.rs
    - mqtt/daemon/tests/l1/check_command.rs
    - mqtt/daemon/tests/l1/deployment.rs
    - mqtt/daemon/tests/l1/main.rs
    - mqtt/daemon/tests/l1/process.rs
    - mqtt/daemon/tests/l1/running.rs
    - mqtt/daemon/tests/l1/test_layout.rs
    - mqtt/daemon/tests/real/control.rs
    - mqtt/daemon/tests/real/load.rs
    - mqtt/daemon/tests/real/main.rs
    - mqtt/daemon/tests/real/operation.rs
    - mqtt/daemon/tests/real/rig.rs
    - mqtt/daemon/tests/real/trouble.rs
    - mqtt/deploy/.gitignore
    - mqtt/deploy/Dockerfile
    - mqtt/deploy/Dockerfile.dockerignore
    - mqtt/deploy/compose.yaml
    - mqtt/deploy/config.example.toml
    - mqtt/justfile
    - mqtt/lib/Cargo.toml
    - mqtt/lib/benches/storage.rs
    - mqtt/lib/benches/topic_matching.rs
    - mqtt/lib/build.rs
    - mqtt/lib/examples/collect.rs
    - mqtt/lib/examples/load.rs
    - mqtt/lib/migrations/0001_history.sql
    - mqtt/lib/src/broker/mod.rs
    - mqtt/lib/src/broker/session.rs
    - mqtt/lib/src/broker/v4.rs
    - mqtt/lib/src/broker/v5.rs
    - mqtt/lib/src/client.rs
    - mqtt/lib/src/config.rs
    - mqtt/lib/src/control/authorize.rs
    - mqtt/lib/src/control/mod.rs
    - mqtt/lib/src/control/policy.rs
    - mqtt/lib/src/control/receipt.rs
    - mqtt/lib/src/engine/control.rs
    - mqtt/lib/src/engine/ingest.rs
    - mqtt/lib/src/engine/mod.rs
    - mqtt/lib/src/engine/supervisor.rs
    - mqtt/lib/src/engine/watch.rs
    - mqtt/lib/src/error.rs
    - mqtt/lib/src/ipc/codec.rs
    - mqtt/lib/src/ipc/mod.rs
    - mqtt/lib/src/ipc/unix.rs
    - mqtt/lib/src/ipc/windows.rs
    - mqtt/lib/src/lib.rs
    - mqtt/lib/src/model.rs
    - mqtt/lib/src/private_dir.rs
    - mqtt/lib/src/profile.rs
    - mqtt/lib/src/query/connections.rs
    - mqtt/lib/src/query/coverage.rs
    - mqtt/lib/src/query/cursor.rs
    - mqtt/lib/src/query/history.rs
    - mqtt/lib/src/query/mod.rs
    - mqtt/lib/src/query/search.rs
    - mqtt/lib/src/query/silent.rs
    - mqtt/lib/src/query/stats.rs
    - mqtt/lib/src/query/tail.rs
    - mqtt/lib/src/query/topics.rs
    - mqtt/lib/src/schema.rs
    - mqtt/lib/src/secret.rs
    - mqtt/lib/src/store/migrations.rs
    - mqtt/lib/src/store/mod.rs
    - mqtt/lib/src/store/retention.rs
    - mqtt/lib/src/store/runs.rs
    - mqtt/lib/src/store/writer.rs
    - mqtt/lib/src/strict.rs
    - mqtt/lib/src/time.rs
    - mqtt/lib/src/topic.rs
    - mqtt/lib/src/wire.rs
    - mqtt/lib/tests/common/broker.rs
    - mqtt/lib/tests/common/corpus.rs
    - mqtt/lib/tests/fixtures/contract/history_reply.json
    - mqtt/lib/tests/fixtures/two_profiles.json
    - mqtt/lib/tests/fixtures/two_profiles_answers.json
    - mqtt/lib/tests/l1-engine/archive.rs
    - mqtt/lib/tests/l1-engine/collection.rs
    - mqtt/lib/tests/l1-engine/common.rs
    - mqtt/lib/tests/l1-engine/control.rs
    - mqtt/lib/tests/l1-engine/ingestion.rs
    - mqtt/lib/tests/l1-engine/lifecycle.rs
    - mqtt/lib/tests/l1-engine/linked_libraries.rs
    - mqtt/lib/tests/l1-engine/main.rs
    - mqtt/lib/tests/l1-engine/paging.rs
    - mqtt/lib/tests/l1-engine/queries.rs
    - mqtt/lib/tests/l1-engine/retention.rs
    - mqtt/lib/tests/l1-engine/rig.rs
    - mqtt/lib/tests/l1-engine/subscriptions.rs
    - mqtt/lib/tests/l1-engine/transports.rs
    - mqtt/lib/tests/l1-engine/watching.rs
    - mqtt/lib/tests/l1/broker_url.rs
    - mqtt/lib/tests/l1/config_loading.rs
    - mqtt/lib/tests/l1/fixture_corpus.rs
    - mqtt/lib/tests/l1/local_connection.rs
    - mqtt/lib/tests/l1/main.rs
    - mqtt/lib/tests/l1/request_frames.rs
    - mqtt/lib/tests/l1/results.rs
    - mqtt/lib/tests/l1/test_layout.rs
    - mqtt/lib/tests/l1/time_windows.rs
    - mqtt/lib/tests/l1/topics.rs
    - mqtt/mcp/Cargo.toml
    - mqtt/mcp/src/main.rs
    - mqtt/mcp/src/results.rs
    - mqtt/mcp/src/server.rs
    - mqtt/mcp/src/tools.rs
    - mqtt/mcp/tests/l1/control.rs
    - mqtt/mcp/tests/l1/documentation.rs
    - mqtt/mcp/tests/l1/failures.rs
    - mqtt/mcp/tests/l1/main.rs
    - mqtt/mcp/tests/l1/parity.rs
    - mqtt/mcp/tests/l1/process.rs
    - mqtt/mcp/tests/l1/protocol.rs
    - mqtt/mcp/tests/l1/separation.rs
    - mqtt/mcp/tests/l1/session.rs
    - mqtt/mcp/tests/l1/snapshots/l1__control__the_changing_tools_are_described_as_what_they_are.snap
    - mqtt/mcp/tests/l1/snapshots/l1__tools__the_tools_are_the_read_operations_and_need_no_daemon.snap
    - mqtt/mcp/tests/l1/test_layout.rs
    - mqtt/mcp/tests/l1/tools.rs
    - tools/test-toolkit/tests/serializer_guard_coverage.rs
documentation:
    - .claude/skills/mqtt/SKILL.md
    - .claude/skills/os/windows.md
    - CLAUDE.md
    - README.md
    - docs/dependencies.md
    - docs/deployment.yaml
    - mqtt/README.md
    - mqtt/cli/README.md
    - mqtt/daemon/README.md
    - mqtt/docs/cli.md
    - mqtt/docs/collection.md
    - mqtt/docs/configuration.md
    - mqtt/docs/control.md
    - mqtt/docs/daemon.md
    - mqtt/docs/dependencies.md
    - mqtt/docs/deployment.md
    - mqtt/docs/history.md
    - mqtt/docs/mcp.md
    - mqtt/docs/security.md
    - mqtt/docs/testing.md
    - mqtt/docs/troubleshooting.md
    - mqtt/docs/use-skills/use-mqtt/SKILL.md
    - mqtt/docs/use-skills/use-mqtt/commands.md
    - mqtt/docs/use-skills/use-mqtt/control.md
    - mqtt/docs/use-skills/use-mqtt/service.md
    - mqtt/lib/README.md
    - mqtt/mcp/README.md
completed-phase: 8
implemented: true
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

## Phase 4

Built the service `mqttd run`, `mqttd health`, the private local connection, and the Rust client for it. No commit was made. Three of the four plan tasks are complete. "Exercise isolation" is open; see "Not verified".

### Requirements and their tests

`running` is `mqtt/daemon/tests/l1/running.rs` and starts the real binary. `server` is `mqtt/daemon/src/server/tests.rs`. `local` is `mqtt/lib/tests/l1/local_connection.rs`. `lifecycle` is `mqtt/lib/tests/l1-engine/lifecycle.rs`.

| Requirement | Tests |
| --- | --- |
| Nothing is created from a bad configuration | `running`: `an_unusable_configuration_stops_the_start_before_anything_is_created` |
| Competing owners are refused before contacting a broker | `running`: `a_second_daemon_for_the_same_archive_is_refused`, `a_second_daemon_for_the_same_endpoint_is_refused`; `local`: `an_endpoint_has_one_owner_at_a_time` |
| Health works while brokers are offline; alive differs from ready | `running`: `a_daemon_whose_broker_is_offline_is_alive_but_not_ready` |
| Exit code 1 when a stop loses messages or a part fails | `running`: `a_stop_that_cannot_save_everything_fails`; `lifecycle`: `an_engine_that_loses_its_writer_says_so` (the engine's signal; the exit code after it has no process test) |
| Counts without topics or payloads in the log | `running`: `logs_count_messages_and_never_show_them`; `lifecycle`: `activity_counts_what_was_stored_and_what_was_too_large` |
| History grows across clients, a clean stop, and a forced kill; clean and uncertain gaps | `running`: `history_grows_across_clients_a_clean_stop_and_a_crash` |
| All 12 reads equal the engine's answer | `server`: `every_observation_gives_a_client_the_answer_of_the_engine`, `an_engine_error_reaches_the_client_unchanged` |
| Mutations never reach a broker | `server`: `every_mutation_is_denied_before_it_reaches_a_broker` |
| Malformed input, duplicate keys, wrong version, oversized frame | `server`: `a_malformed_request_is_refused_with_its_reason` |
| Stalled handshake; slow reader | `server`: `a_client_that_sends_nothing_useful_is_hung_up_on`, `a_client_that_does_not_take_its_answer_is_hung_up_on` |
| Watch saturation, reserved health capacity, cancellation when a client leaves | `server`: `health_is_answered_while_every_query_place_is_taken`, `a_client_that_hangs_up_frees_its_watch` |
| Stop during a call | `server`: `a_stop_answers_open_calls_and_removes_the_endpoint` |
| Client: ID matching, broken or missing replies, time limit | `local`: `a_reply_that_breaks_the_contract_is_refused`, `a_daemon_that_hangs_up_or_floods_is_reported`, `a_daemon_that_never_answers_is_given_up_on` |
| Insecure directories, symlinks, stale sockets, overlong paths, one directory under two names | `local`: the `unix` module (8 tests), the `windows` module, `a_runtime_directory_must_be_a_real_directory`, `a_directory_that_differs_only_in_case_is_recognized_where_it_is_the_same`; `running`: `a_data_directory_that_others_can_read_is_refused` |
| Foreign peer | `ipc::unix`: `a_peer_that_is_not_the_expected_user_is_disconnected` (simulated, see "Not verified") |
| Windows pipe: owner, exclusive name, remote client | `ipc::windows` (3 tests) |

### Checks

| Check | Result |
| --- | --- |
| Bracket 1: `claudine blast-radius select-tests --base head`, then the selected tests | 127 selected, all passed (110 + 17) |
| Bracket 2: `just test --no-fail-fast` in `mqtt/` (all four packages) | 218 passed, 0 skipped, none at or above 5 s |
| Bracket 3: dependents | only `mqtt-daemon` and `mqtt-mcp` depend on `mqtt`; both are in bracket 2 |
| `serializer_guard_coverage` in test-toolkit, which lists these manifests | 1 passed |
| `just lint`, including `deps-check` | pass |
| `just doctest` | 2 passed |
| `just check-tier-coverage mqtt` | nothing stranded |

The installed `claudine` has no `blast-radius` command, so it was built from this worktree. Four of the paths it reached have no runnable test, and 110 could not be placed in a test target; all are in `mqtt/`, which bracket 2 runs in full.

`mqttd` was also run by hand with an offline broker: `health`, `health --live`, a second start, a stop by SIGTERM, and a start with a directory open to others gave the output quoted in `mqtt/docs/daemon.md`.

### Operating systems

| OS | Result |
| --- | --- |
| Native Windows | pass after two fix rounds: `mqtt` 182, `mqtt-daemon` 23, `mqtt-cli` 3, `mqtt-mcp` 3 |
| WSL2 | pass: `mqtt` 188, `mqtt-daemon` 24, `mqtt-cli` 3, `mqtt-mcp` 3 |
| macOS | **not tested**: SSH to the host fails with "Host key verification failed" (tried for `mqtt` and `mqtt-daemon`) |

### Problems found and fixed

- On Windows, a client that connected just as the listener was dropped was never hung up on, and the pipe's name stayed taken. The async runtime started a new read on the dropped pipe. The listener now disconnects the waiting pipe when dropped. Test: `ipc::windows::tests::a_client_that_was_not_accepted_is_hung_up_on`.
- The stop test waited for the endpoint to vanish before stopping the engine. On Windows a pipe's name lasts until the last connection closes, so the wait used up the time for open calls. The test now stops the engine at once, as the service does.

Both facts are in the `os` skill.

### Not verified

- macOS, as above.
- A real second user account. It needs administrator rights, or the `newuidmap` tool, and this machine offers neither to the session. No CI job covers it, which the plan requires for skipping it.

### Departures from the spec and plan

See the Phase 4 entries in `decisions-for-review`. The scripted broker moved from `mqtt/lib/tests/l1-engine/broker.rs` to `mqtt/lib/tests/common/broker.rs`, unchanged, so that the daemon's tests can use it.

## Phase 5

The `mqtt` command is complete: twelve read commands, nine output formats, exports, shell completions, and `docs/cli.md`.

### Requirements and tests

Test names are in `mqtt/cli/tests/l1/` unless noted.

| Requirement | Tests |
| --- | --- |
| Bad arguments are refused before anything is asked | `process::an_unusable_argument_is_named_before_anything_is_asked`, `process::names_filters_and_bounds_follow_the_rules_of_the_library`, `process::a_width_from_the_environment_is_checked_when_it_is_used` |
| Each example in the spec works | `process::every_documented_example_is_a_valid_command`, and `parity::*` for the answers |
| Help and completion | `process::help_describes_each_command_on_standard_output`, `process::completions_print_the_script_a_shell_asks_for`, `process::tab_completes_commands_and_fixed_values` |
| Endpoint precedence | `failures::the_flag_outranks_the_environment`, `failures::without_a_setting_the_users_own_data_directory_is_used` (Linux) |
| Missing daemon, old daemon, timeout, empty result, partial result | `failures::a_missing_daemon_is_a_failure_and_not_a_quiet_device`, `failures::an_old_daemon_is_told_apart_from_a_missing_one`, `failures::an_error_of_the_daemon_is_passed_on_with_the_requests_id`, `failures::finding_nothing_is_a_success_that_says_whether_anyone_was_listening`, `failures::an_empty_page_with_more_to_come_is_not_the_end` |
| Narrow, wide, and redirected output | 14 snapshots in `mqtt/cli/src/output/snapshots/` (40 and 120 columns); process tests cover redirected output |
| Hostile text | `failures::hostile_text_is_inert_in_every_format_and_intact_in_data`, `output::tests::a_topic_and_a_payload_cannot_control_a_styled_terminal` |
| Data formats agree on success and error | `output::tests::every_data_format_holds_the_same_value` |
| Every output has a schema that knows every error | `schemas::*` |
| Exports keep every byte | `exports::jsonl_keeps_every_byte_of_every_payload`, `exports::csv_keeps_every_byte_and_starts_no_formula`, `exports::properties_travel_as_one_column`, `exports::a_saved_payload_is_the_original_bytes` |
| A failed export leaves nothing | `exports::*_leaves_no_file` (cursor expiry, message expiry, four kinds of wrong range, no room, interruption) |
| An existing target is never touched | `exports::an_existing_file_is_never_touched`, `exports::a_file_that_appears_meanwhile_is_never_touched`, `exports::a_symlink_is_not_written_through` |
| The same answer from the engine, the local client, and `mqtt` | one test per command in `parity`, with `every_read_command_is_compared` as the guard |

### Test runs on Linux

| Run | Result |
| --- | --- |
| Changed code (`claudine blast-radius select-tests --base head`) | 198 selected, 198 passed (131 + 67). Two later edits to test code were covered by the full run |
| Whole area (`just test --no-fail-fast`) | 298 passed |
| Dependents | none outside `mqtt/`: only the four MQTT packages use the changed library, and the area run covers them |
| `just lint` with `deps-check` | pass |
| `just doctest` | 2 passed |
| `just check-tier-coverage mqtt` | nothing stranded. A run over the whole workspace filled the disk and stopped listing tests at `tree-hugger`, `unchained-ai`, and `worktree`, so those three are unchecked. The build files it created were deleted |

`select-tests` listed 152 entries it could not place, for example tests that exist only on Windows and tests generated by macros. The area run and the runs on Windows and WSL2 cover them.

### Operating systems

| OS | Result |
| --- | --- |
| Native Windows | pass: `mqtt-cli` 77, `mqtt` 183, `mqtt-daemon` 23, `mqtt-mcp` 3 |
| WSL2 | pass: `mqtt-cli` 81, `mqtt` 190, `mqtt-daemon` 24, `mqtt-mcp` 3 |
| macOS | **not tested**: SSH to the host fails with "Host key verification failed" |

After the first run on Windows and WSL2, only code of `mqtt-cli` changed, so only that package ran again.

### Slow tests

On Linux no test reaches 5 seconds. On native Windows the first run had 23 slow tests of `mqtt-cli`; the slowest, `parity::gaps`, took 19 s in the package run. Each test started `mqtt` and loaded a schema up to four times. Two changes fixed it: data formats are now compared in one unit test, and schemas load once per test. No test reaches 5 seconds there now. `parity::latest` takes 1.5 s alone.

On WSL2 three older tests of `mqtt` took 5 to 8 s in the package run and were left alone, since this phase did not change them: `paging::statistics_accumulate_across_pages`, `paging::a_long_scan_returns_empty_pages_that_still_advance`, and `queries::history_equals_the_oracle_at_every_page_size`.

### Problems found and fixed

- A payload without spaces, such as JSON, was too wide for the table, and the whole table was replaced by an error message even at 120 columns. A payload now gets the room the other columns leave. When a table still does not fit, each row is printed as a list.
- TOML, JSON, and JSON5 output left the control characters U+007F to U+009F raw, which some terminals obey. They are now escaped and decode to the same value.
- `mqtt --completions bash status` ignored `status`. It is now a usage error.

### Not verified

- macOS, as above.
- A disk that is really full. The test uses a file size limit, which fails a write halfway in the same way.
- The completion lines for Fish, Elvish, and PowerShell. The scripts are checked for their registration command, and only Bash and Zsh loaded them.

### Departures from the spec and plan

See the Phase 5 entries in `decisions-for-review`.

## Phase 6

`mqtt-mcp` gives an AI agent the twelve read operations of `mqttd` over stdio. It holds no archive, broker, or control code: each tool call becomes one request on the local connection, and the structured content is the same envelope that `mqtt --output json` prints.

### Requirements and tests

Tests are in `mqtt/mcp/tests/l1` unless another path is given. Apart from two simple process checks and the unit-style schema checks, they drive the built program over pipes, and the harness fails on any output line that is not a protocol message.

| Requirement | Tests |
| --- | --- |
| Tool names, descriptions, annotations, required arguments, defaults, and limits are fixed; control tools are absent | `tools::the_tools_are_the_read_operations_and_need_no_daemon` (with a snapshot), `tools::a_host_learns_how_to_use_the_tools` |
| Strict schemas that agree with what the daemon accepts | `tools::every_recorded_question_fits_its_schema`, `tools::the_schema_and_the_decoder_agree` |
| Broken messages, unknown tools, cancellation, end of input | all of `protocol` |
| A missing, old, or restarted daemon does not hang a session | `failures::a_daemon_may_come_and_go_during_a_session`, `failures::an_old_daemon_is_told_apart_from_a_missing_one` |
| Missing profile, path arguments, and other bad arguments are typed errors | `failures::unusable_arguments_are_typed_errors_and_reach_no_daemon`, `failures::a_refused_value_is_repeated_nowhere`, `failures::nothing_is_added_to_the_arguments` |
| Domain errors, expired and foreign cursors | `failures::an_error_of_the_daemon_keeps_its_type`, `parity::pages_join_without_loss_and_a_cursor_belongs_to_its_query`, `parity::an_unknown_profile_and_a_missing_message_are_the_engines_errors` |
| Empty history, hostile payloads, bounded summaries | `failures::finding_nothing_is_a_success_that_says_whether_anyone_was_listening`, `failures::hostile_text_stays_in_the_data`, `failures::a_long_error_is_cut_in_the_summary_only` |
| Watch timeout, and resuming without a loss | `parity::a_watch_that_reaches_its_deadline_is_a_success_that_can_be_resumed` |
| Same answers as the CLI for all twelve tools | one `parity` test per tool, `parity::every_tool_is_compared`, and `parity` in `mqtt/cli/tests/l1`, against the same recorded answers |
| Collection is independent of sessions, watch places are released, no new subscriptions | `separation::collection_continues_when_a_session_is_killed_while_it_waits`, `separation::closing_the_input_gives_the_places_of_all_watches_back` |
| A forged control request changes nothing at the broker | `separation::a_forged_control_request_changes_nothing`, `protocol::a_forged_control_call_is_an_unknown_tool` |
| Published host configuration is a plain argument vector | `documentation::every_documented_host_configuration_is_a_plain_argument_vector` |

### Test runs on Linux

| Check | Result |
| --- | --- |
| `just test --no-fail-fast` in `mqtt/`: all L1 tests of the four packages | 339 passed, 0 failed, 0 skipped |
| `claudine blast-radius select-tests --base head` | selected 69 tests, all in `mqtt/`; covered by the run above |
| `just lint`, including `deps-check` | passed |
| `just doctest` | passed |
| `just check-tier-coverage mqtt` | no stranded tests |
| Packages outside `mqtt/` | none depends on these packages, so none was run |
| Real `mqttd`, `mqtt`, and `mqtt-mcp` together, asked for the gaps of one profile | same answer from both programs |

The first full run had one failure: a shared test file was in the library's test directory, where no library test compiled it. It moved to `mqtt/cli/tests/common`, and the full run was repeated.

### Operating systems

Tested on Linux only. The shipped code of this phase has no platform-specific part and changes no path, file, or process handling, so the check on the other systems is left to the final phase. The new tests do start processes and close pipes, which is where Windows is most likely to differ.

### Slow tests

None took 5 s. The slowest new test takes 1.5 s, because one second is the shortest time a watch can be given.

### Problems found and fixed

- A broker that reset the connection was reported as "the broker did not follow the MQTT protocol" and recorded as a `malformed` gap. It is now a connection failure. The defect was in the library, in `mqtt/lib/src/broker/{v4,v5}.rs`; `ingestion::a_connection_that_is_reset_is_an_outage_and_not_a_broken_packet` failed before the fix.
- The MCP library lets running calls continue for five seconds after the host goes away, which would keep watch places taken. A watch now ends at once.

### Not verified

- No real MCP host application was connected; the tests use the client of the MCP library.
- The `docker exec -i` example was checked for its form only, since there is no image before Phase 7.

### Departures from the spec and plan

- The server implements the MCP library's `ServerHandler` directly instead of using its `ToolRouter` and tool macros.
- The CLI and the MCP server are compared through shared recorded answers, not by running both in one test.

## Phase 7

A container image of the three programs, a guide for running it, container tests against real Mosquitto brokers, and the load measurement of the spec. **Three tasks are not finished**, because this host has no Docker, no arm64, one user ID, and no access to a Mac: the overnight soak, the second architecture with macOS, and the check with a second user. They stay unchecked in the plan.

The host is an unprivileged container itself. The container tests ran with a static Podman 6.2.1 without special rights, kept outside the repository, and Mosquitto 2.1.4.

### Requirements and tests

Container tests are in `mqtt/daemon/tests/real`, tests in CI in `mqtt/daemon/tests/l1` (`deployment`) and `mqtt/lib/tests/l1-engine`.

| Requirement | Evidence |
| --- | --- |
| Pinned images, same compiler as the workspace | `deployment::the_image_builds_with_the_toolchain_of_the_workspace_and_pinned_images` |
| Not root, read-only, no rights, no ports, longer stop time than the service's own | `deployment::the_container_is_confined_and_stops_cleanly`; Compose 2.32.4 accepts the file |
| The shipped example works | `deployment::the_example_configuration_passes_the_check` |
| Passwords in the checkout reach neither git nor a build | `deployment::what_an_installation_keeps_in_the_checkout_enters_neither_git_nor_a_build`; also a planted file, absent from the build stage |
| Starts without a display; two brokers; CLI and MCP without a terminal | `real_a_fresh_installation_serves_two_brokers_to_people_and_agents` |
| SIGTERM, restart on the same volume, restore into a second volume | `real_history_survives_a_stop_a_crash_and_a_restore` |
| Collection continues after a client's input ends; repeated MCP exits | `real_abandoned_agent_sessions_leave_nothing_behind` |
| 60,000 messages, limits, p95 below 1 s | `real_a_steady_load_is_complete_and_quickly_visible` with 60,000 messages |
| Broker restart, abrupt exit: every missing message lies in a gap | `real_an_outage_of_the_broker_is_accounted_for_message_by_message`, `real_a_crash_of_the_service_is_accounted_for_message_by_message` |
| Refused login, refused subscription, silent ACL | `real_each_broker_problem_has_its_own_explanation` |
| Correct WebSocket path with every filter refused | `real_each_broker_problem_has_its_own_explanation` |
| Wrong WebSocket path | the 404 case in `transports` (L1). Mosquitto ignores the path, so a real broker cannot show it |
| Full disk | `real_a_full_disk_stops_storing_and_not_answering`, `ingestion::a_full_disk_halts_collection_until_there_is_room`, `ingestion::an_archive_that_refuses_every_write_does_not_vouch_for_the_present` |
| Queue saturation, slow or stalled writes | `collection::an_overload_records_how_many_messages_were_lost`, `ingestion::too_many_waiting_acknowledgements_close_the_connection`, `ingestion::a_failed_commit_is_a_recorded_loss_without_an_acknowledgement` (L1, not repeated in a container) |
| Clock reversal, pruning, slow reader | `collection::a_late_heartbeat_means_the_host_slept_and_an_earlier_one_that_the_clock_moved`, `collection::a_clock_that_went_back_across_a_restart_is_uncertain`, `watching::catching_up_past_expired_messages_reports_the_gap_first`, `watching::watches_are_limited_and_free_their_place_when_dropped` (L1, not repeated in a container) |
| Read contract frozen | the error-code, schema, tool-list, and recorded-answer tests of Phases 1 to 6, all unchanged and passing |
| Another user can neither ask nor pose as the service | `real_another_user_can_neither_ask_nor_pose_as_the_service`: **skipped here** |

### Measurements

amd64 (AMD), 512 MiB limit, image `sha256:83e33d3edc41897ceb38c08f2a77299c47ad413d9bf86a553d0c796a44a54815`, 100 topics, 256-byte payloads, QoS 1. The other container tests, lint, and the soak overlapped with the 10-minute run. The soak began on the build before (`sha256:7797b716…`), which lacks only the second read of the coverage flag described below. That build also passed the 10-minute load: 60,000 stored, p95 134 ms.

| | Load | Soak, 60 min |
| --- | --- | --- |
| Rate | 100/s (99.997 achieved) | 10/s |
| Sent / stored / duplicates | 60,000 / 60,000 / 0 | 36,000 / 34,864 / 0 |
| Missing, all inside gaps | 0 | 1,136 |
| Send to query p50 / p95 / p99 / max | 79 / 137 / 155 / 212 ms | not measured |
| Interval between reads, mean / max | 100 / 217 ms | no reader |
| Peak memory | 20,252 KiB | 14 MiB |
| History files | 0.18 to 28.1 MB | 15 MB at the end |

Soak gaps: `transport_outage` 2026-12-25T07:19:10.345446Z to 2026-12-25T07:21:03.942746Z, `subscribing` 2026-12-25T07:21:03.942746Z to 2026-12-25T07:21:03.950789Z. Start to first answer 194 to 213 ms, clean stop 66 to 75 ms, with no broker reachable: eight of ten runs. The other two were discarded because the clock of the host was set during them. Short runs of 1,200 messages, four of each on the final image: a broker stopped for 3 s cost 590 to 672 messages (the random delay before reconnecting adds to it), a service killed for 3 s cost 329 to 332. None was unreported.

### Test runs on Linux

| Check | Result |
| --- | --- |
| `just test --no-fail-fast` in `mqtt/` | 344 passed, 0 failed; the 9 container tests are not part of it |
| `just lint`, with `deps-check` | failed once, passed after the fix below and on the final code |
| `just doctest`, `just check-tier-coverage mqtt`, `git diff --check` | passed |
| Container tests | 8 passed, 1 skipped (second user). The crash and the outage test each failed once on the final image; both were defects of the tests, fixed below, and then passed 4 of 4 times |
| Tests elsewhere that read a changed file, as `affected_scope.py` selects them (`darkmatter`, `repo-deps`, `sniff`, `test-toolkit`), and the archive guard | 8 and 2 passed |
| `claudine blast-radius select-tests --base head` | selected 173 tests, all in `mqtt/`, covered by the full run |
| `just test-real` without a container engine | skips and says so; with `MQTT_CONTAINERS_REQUIRED=1` it fails |
| Dependents outside `mqtt/` | none: no package outside the area depends on these |

### Operating systems

| System | Result |
| --- | --- |
| Windows, `just cross-check` | mqtt 185, mqtt-cli 77, mqtt-daemon 27, mqtt-mcp 43: all passed |
| WSL2, `just cross-check` | mqtt 192, mqtt-cli 81, mqtt-daemon 28 (9 container tests skipped), mqtt-mcp 43: all passed |
| macOS | **not tested**: "Host key verification failed" |
| Container on arm64 | **not tested**. All three pinned base images exist for arm64 |

Both ran twice, the second time on the final shipped code. Only `load.rs`, a load program that neither system runs, and a Unix-only container test changed after that.

### Slow tests

No L1 test took 5 s. Container tests take 14 to 25 s each, mostly starting containers.

### Problems found and fixed

- While the archive could not be written, results still said `complete` and `gaps` was empty. Both L1 tests named under "Full disk" failed before the fix. A second, narrow case was found by reading the fix: a query that began just before storing resumed could combine the old records with the new state. The flag is now read before and after; no test covers that moment, because it cannot be hit reliably.
- The guide keeps passwords beside `compose.yaml`, and neither git nor the build ignored them. The restricted owner would also have broken a later `docker compose build`.
- The `load` example did not declare that it needs the `engine` feature, so `just lint` failed.
- The load program read the archive as soon as the broker had accepted the last message, which `mqttd` stores up to 0.2 s later, so a crash test reported the last two messages as lost. It now waits 2 s. The outage test expected more than half of the messages to be stored, which a long random reconnection delay can prevent; it now expects a quarter.
- Two caller-skill files transcluded a section by its anchor, which Darkmatter does not support. They now exclude the other sections.

### Not verified

- The three unfinished tasks above, and starting the service through Docker Compose.
- An upgrade that changes the archive format: there is only one format so far. Restoring a copy into a second volume was tested.
- The sustained full disk in a container: it recovered too quickly there, so only the L1 tests prove that state.
- The 1 GiB volume limit was compared with the file size and not enforced.

### Departures from the spec and plan

- Podman instead of Docker; one hour instead of a night; the example configuration moved from the test fixtures.
- The plan calls this file `implementation.md`; it is `implementation-log.md`, as in earlier phases.

## Phase 8

Started 2026-12-25. The packages are `mqtt`, `mqtt-daemon`, `mqtt-cli`, and `mqtt-mcp`.

### Behavior to test map

Written before the code. The tests are named by file; the names of single tests follow when they exist.

| Behavior that changes | Where it is proved |
| --- | --- |
| `[control]` accepts grants, and refuses a malformed one at its key and line | `lib/tests/l1/config_loading.rs` |
| A token file must hold one token, which belongs to one principal | `lib/tests/l1/config_loading.rs`, `daemon/tests/l1/check_command.rs` |
| One grant has to allow the whole action, and nothing is combined | `lib/src/control/authorize.rs` (unit) |
| A denied request sends the broker nothing and leaves an audit record without topic text of strangers | `lib/tests/l1-engine/control.rs` |
| The intent is on disk before the broker hears anything; without it, nothing is sent | `lib/tests/l1-engine/control.rs` |
| A request ID works once | `lib/tests/l1-engine/control.rs` |
| Each outcome: sent, acknowledged, no subscribers, rejected, unknown | `lib/tests/l1-engine/control.rs`, both MQTT versions |
| A publish is never sent on a later connection | `lib/tests/l1-engine/control.rs` |
| Losing the caller, a stop, and a crash each leave a truthful receipt | `lib/tests/l1-engine/control.rs`, `daemon/src/server/tests.rs` |
| `disconnect` holds a profile offline until `connect` or a restart | `lib/tests/l1-engine/control.rs` |
| A receipt is shown only to its principal | `lib/tests/l1-engine/control.rs` |
| The commands and their usage errors | `cli/tests/l1/control.rs` |
| The tools appear only with a granted token, and are checked on every call | `mcp/tests/l1/control.rs` |
| The same with the shipped image and a real broker | `daemon/tests/real/control.rs` |
| Without a policy, everything is as before | the tests of phases 1 to 7 |

A profile can now be published to, cleared, disconnected, and connected again, through `mqtt`, `mqtt-mcp`, and a Rust handle, wherever a grant in the configuration allows it. Without a grant nothing changes: the service is as read-only as before.

### Requirements and tests

`control::` means `mqtt/lib/tests/l1-engine/control.rs` unless another place is named.

| Requirement | Evidence |
| --- | --- |
| Grants are parsed strictly | `config_loading::{grants_load_as_they_are_written, a_malformed_grant_is_refused_at_its_key, a_malformed_list_of_grants_is_refused, control_is_off_unless_it_is_turned_on}` |
| Tokens: exact form, one per principal, never shared, never shown | `config_loading::{a_token_file_holds_one_token_and_nothing_else, a_token_belongs_to_exactly_one_principal}`, `check_command::a_control_token_is_checked_and_never_shown` (daemon), `process::an_unusable_control_token_ends_it_without_naming_the_file` (MCP) |
| One grant allows the whole action; case, slashes, Unicode, shadowed prefixes | unit tests in `lib/src/control/authorize.rs`: `grants_do_not_add_up`, `a_topic_must_continue_the_exact_prefix`, `a_prefix_is_not_normalized`, `a_broader_prefix_neither_hides_nor_widens_a_narrower_one`, `deleting_a_retained_message_is_a_permission_of_its_own` |
| Identity comes from the token alone | `authorize::a_principal_is_known_by_its_token_alone` |
| The broker gets nothing on any denial, and the denial is recorded | `control::{a_denied_request_sends_nothing_and_is_recorded, a_policy_that_is_off_denies_everyone_even_with_grants}` |
| No record, no change | `control::nothing_is_sent_when_the_request_cannot_be_recorded` |
| One request ID, at most one message | `control::a_request_id_can_cause_only_one_message` |
| Truthful outcomes | `control::{a_message_reaches_the_broker_as_it_was_given_and_leaves_a_receipt, a_message_is_acknowledged_only_when_the_broker_says_so, a_message_that_the_broker_refuses_is_a_typed_failure, a_message_beyond_the_brokers_announced_limits_is_not_sent}` |
| Failure after sending, no answer, crash, stop | `control::{a_message_whose_fate_is_unclear_is_reported_so_and_never_sent_again, a_broker_that_never_answers_leaves_the_outcome_unknown, a_restart_ends_what_was_pending_as_unknown_and_sends_nothing, a_stop_waits_for_the_answer_and_records_it}` |
| Nothing is kept for a later connection | `control::a_message_for_an_offline_profile_is_refused_and_not_kept_for_later` |
| The record is finished after the caller left | `control::a_caller_that_leaves_does_not_stop_the_record`, `server::tests::a_client_that_hangs_up_does_not_stop_its_change` |
| Receipts belong to their principal | `control::a_receipt_is_shown_only_to_whoever_may_still_do_the_same` |
| Old records expire, open ones stay | `retention::old_records_expire_but_open_ones_and_the_last_stop_remain` |
| No token, payload, or path in the record or the log | `control::the_record_holds_neither_token_nor_payload_nor_the_path_of_a_token`, `running::logs_say_that_something_was_changed_and_not_what` (daemon) |
| Sessions, also between attempts | `control::{a_disconnected_profile_stays_so_until_it_is_connected_again, a_change_of_session_ends_the_wait_between_attempts, a_disconnect_while_connecting_abandons_the_attempt}` |
| Overload | `control::too_many_changes_at_once_are_turned_away` |
| Commands | 11 tests in `cli/tests/l1/control.rs` |
| Tools offered only with a token, and checked on every call | 5 tests in `mcp/tests/l1/control.rs` |
| Shipped image and real broker: authorized bytes once, seen by an earlier subscriber; retained deletion on a new subscription; old history kept | `real_a_granted_change_reaches_the_broker_exactly_once`, MQTT 3.1.1 and 5 |
| Refusal by the broker; an MQTT 3.1.1 broker stays silent | `real_a_refusal_of_the_broker_is_reported_as_far_as_it_says_so` |
| Disconnect, connect, and taking control away: grants off, broker rights revoked, restart | `real_a_disconnected_profile_stays_so_and_control_can_be_taken_away` |
| The read-only deployment is unchanged | the container tests of Phase 7 with control off, and all earlier tests |

### Test runs on Linux

| Check | Result |
| --- | --- |
| `claudine blast-radius select-tests --base head` | selected 200 of 280 (its limit); both filters passed, 115 and 85. The full run covers the rest |
| `just test --no-fail-fast` in `mqtt/`, final code | 404 passed, 0 failed; the 12 container tests are not part of it |
| `just lint` with `deps-check`, `just doctest`, `git diff --check`, final code | passed |
| `just check-tier-coverage mqtt` | passed |
| Container tests, final image | 11 passed, 1 skipped (second user, needs another engine) |
| Tests elsewhere that read a changed file, as `affected_scope.py` selects them (`darkmatter`, `sniff`, `test-toolkit`) | 6 passed |
| Dependents outside `mqtt/` | none |

The Rust example and the grant in `docs/control.md` were compiled and loaded once by hand. No test repeats that.

### Operating systems

| System | Result |
| --- | --- |
| Windows, `just cross-check` | mqtt 219, mqtt-cli 92, mqtt-daemon 32, mqtt-mcp 49: all passed, from the first round on |
| WSL2, `just cross-check` | mqtt 226, mqtt-cli 96, mqtt-daemon 33 (12 container tests skipped), mqtt-mcp 49: all passed, from the first round on |
| macOS | **not tested**, for any phase: "Host key verification failed" |

`mqtt` and `mqtt-cli` ran a second time on both, after the last fix below and after the slow tests were split. Only documentation and the log changed after these runs.

### Slow tests

The first Windows round showed three new CLI tests above 5 s, the worst at 18.3 s. Each check against an output schema builds that schema, which takes about 2.5 s there in a debug build. The tests now check one schema each: at most 3.1 s on Windows, 0.6 s on Linux.

Two older tests, unchanged in this phase, take longer than 5 s on WSL2 only: `queries::history_equals_the_oracle_at_every_page_size` (7.2 s) and `paging::a_long_scan_returns_empty_pages_that_still_advance` (5.4 s).

The new container tests take 15 to 36 s, mostly starting containers.

### Measurements

The 10-minute load ran again on the final image, `sha256:0c7805dbefc5255257e1c1942f06a5ed302ebc2ca1aaefcbff5c91ed63ce9c28`, with control off: 60,000 sent and stored, no duplicate, no gap. Delay p50 / p95 / p99 / max: 76 / 135 / 156 / 209 ms. Peak memory 18,580 KiB, history files 27.4 MB. Tests and lint ran on the same host meanwhile. The one-hour run was not repeated.

### Problems found and fixed

- Configuration errors printed their code twice, since Phase 1. `check_command::an_invalid_value_is_reported_at_its_location` now counts it.
- The disk of the host was full. Only `target/debug/incremental` of this worktree was deleted, 28 GB of compiler cache that is rebuilt when needed. `target/tier-coverage` (60 GB) is still there.

### Departures from the spec and plan

- One limit for all changes at once, and none for each profile. The other choices are in `decisions-for-review`.
- `mqtt/docs/control.md` is a page that the plan does not name.
