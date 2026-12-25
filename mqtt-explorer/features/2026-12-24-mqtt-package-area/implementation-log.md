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
message-to-agent: |-
    Phase 1 is complete on Linux, native Windows, and WSL2. macOS is UNTESTED: `ssh bolt` fails with "Host key verification failed" on this machine, and nobody here could vouch for the key. Phase 1 added path and file handling, so run `just cross-check` for the four mqtt packages with `--os macos` once a person has trusted that host.

    For Phase 2:
    - Add a storage bench beside `mqtt/lib/benches/topic_matching.rs`.
    - Put tests that need SQLx in `mqtt/lib/tests/l1-engine/` and the rest in `mqtt/lib/tests/l1/`. Files must be declared with `mod`; a layout test enforces it.
    - `mqtt/lib/tests/fixtures/two_profiles.json` is the shared corpus (same topic on two brokers, binary and empty payloads, a retained-only device, a refused `#`, an outage).
    - `schema.sql` lacks the connection generation the spec requires on messages. `model::Message::generation` and `ConnectionGeneration` are ready for it.
    - `Seq` accepts 0 as a resume point. No stored message may have ID 0.

    For later phases:
    - Phase 4: the data and runtime directories are compared by spelling only, so the daemon must also catch symlinks and case-insensitive aliases of one directory. `mqttd check` already exists. The daemon must install a rustls provider itself.
    - Phase 5: `mqtt-cli` depends only on clap so far. Add the library, renderable, and biscuit-terminal when they are used.
    - Phase 6: request types do not derive JSON Schema yet. Add it behind an optional library feature.
    - Phase 8: `control.enabled = true` and `[[control.grants]]` are refused with `ControlUnavailable`. Replace `Document::control` in `mqtt/lib/src/config.rs` with the policy parser and update `mqtt/docs/configuration.md`.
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
