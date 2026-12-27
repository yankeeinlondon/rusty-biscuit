---
kind: plan
area: mqtt
created: 2026-12-24
status: planned
phase: 9
total-phases: 8
agent: codex/gpt-6
yolo: false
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

# Implementation plan for the MQTT package area

## Summary and Definition of Done

Deliver [the specification](./spec.md) in eight ordered phases. Phase 1 establishes four packages. By Phase 3 a real broker can feed the archive with no GUI. Phase 6 provides both user interfaces. Phase 7 is the first deployable read-only release. Phase 8 adds controlled writes and closes v1. Start every phase from the preceding passing checkpoint. Within a phase, tasks in the same wave may proceed concurrently. Record deviations, test commands, platforms, failures and recovery in `implementation.md` beside this file. Keep this specification as a snapshot.

The full v1 release is complete when one clean Linux deployment observes two independent brokers unattended, returns matching CLI and MCP results after an overnight interruption, reports diagnostics for data it may have missed, and enforces the defined control policy. Confirm the remaining platform, resource, storage and documentation checks below. A working CLI alone does not establish continuous capture.

| Phase               | Output                      | Engineer-days | Depends on                      |
| ------------------- | --------------------------- | ------------: | ------------------------------- |
| 1                   | Workspace and contract      |         1–1.5 | Existing Rusty Biscuit checkout |
| 2                   | Archive and query engine    |           2–3 | 1                               |
| 3                   | Collection and recovery     |           2–3 | 2                               |
| 4                   | Daemon and private IPC      |           2–3 | 3                               |
| 5                   | Operator CLI                |           1–2 | 4                               |
| 6                   | MCP stdio adapter           |           1–2 | 4–5                             |
| 7                   | Container and release proof |           2–3 | 6                               |
| 8                   | Authorized broker control   |           3–5 | 7                               |
| **Through Phase 7** | **Read-only release**       |   **11–17.5** |                                 |
| **Through Phase 8** | **Full v1**                 |   **14–22.5** |                                 |

These are effort estimates for one experienced Rust engineer with access to existing CI and test hosts. They include the new four-platform surface, diagnostics, tests and documentation. Calendar time also depends on build queues and the unattended soak. A separate HTTP service, remote identity system, persistent MQTT sessions, a desktop bridge, QoS 2, schema inference, topic diff and broker comparison are outside this estimate.

## Phase 1 — Establish the package and freeze the contract

### Necessary Rules

- Add `mqtt/lib`, `mqtt/cli`, `mqtt/daemon` and `mqtt/mcp` to the root `Cargo.toml`. Use edition 2024, AGPL-3.0-only, 0.1.0, explicit binary names and `publish = false` for the first release. Follow `queue/lib/Cargo.toml`, `queue/cli/Cargo.toml` and `claudine/rendezvous/daemon/Cargo.toml`. No second workspace. The existing `homelab/lib/src/mqtt.rs` and `schematic/docs/apis/homelab/mqtt.md` were empty at inspection. Leave them alone.
- Keep the engine behind a library feature. `mqtt/lib/src/client.rs` and `wire.rs` own transport types and request validation. `mqtt/daemon/src/server.rs` owns acceptance and process policy. The private Unix socket and Windows named pipe follow the platform patterns in `claudine/rendezvous/core/src/local_endpoint.rs` and `claudine/rendezvous/daemon/src/local_transport/`. Never import that daemon's session subsystem.
- Use versioned Rust DTOs throughout. The library implements MQTT filtering, redaction and typed errors once. Both adapters consume the same results. `renderable::CommandOutput` and `biscuit_terminal::output::write_output` require one CLI presentation wrapper per result family. Use the CLI's `--output` selector and `--width` helpers. See `renderable/docs/command-output.md` and `biscuit-terminal/docs/output.md`.
- Keep the first transport local and the first grant set empty. `mqtt-mcp` serves stdio via rmcp and asks the running daemon for capabilities. It does not inherit desktop selection or approval state. Startup profiles remain automatic and independent of agent rights.
- Treat `schema.sql` and `example.toml` as draft inputs to implementation, with acceptance defined by the spec. Use fixed migrations in the shipped library, fixtures under the owning package and no runtime dependency on this dated feature directory.

### Dependency decisions

| Target          | Initial selection                                                                                                                                                                    | Reason and check                                                                                                                                                                      |
| --------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Library, engine | `mqtt5 = { package = "rumqttc-next", version = "=0.35.0", features = ["websocket"] }` and `mqtt311 = { package = "rumqttc-v4-next", version = "=0.35.0", features = ["websocket"] }` | Independent protocol clients with colliding library names. Keep aliases private. Exercise manual ACKs and tracked notices for both.                                                   |
| Library, engine | `sqlx = { version = "=0.8.0", default-features = false, features = ["runtime-tokio","sqlite","migrate","macros"] }`                                                                  | Matches `research/lib` and the existing single `libsqlite3-sys 0.28.0` shared with `rusqlite 0.31.0`. Use bound runtime queries plus embedded migrations. No build-time database URL. |
| MCP             | `rmcp = { version = "=3.17.0", default-features = false, features = ["server","macros","transport-io","schemars"] }`                                                                 | Keep the older indirect 0.13.0 used by the AI stack private to its consumers. Avoid shared SDK types. Add the matching client feature only to the test harness.                       |
| Shared types    | serde, serde_json, thiserror, uuid, chrono, bytes, base64, tokio, tokio-util                                                                                                         | Follow workspace-compatible versions. Use Tokio cancellation, timeouts and per-profile permits. Reserve JSON Schema derives for boundary DTOs.                                        |
| Adapters        | clap 4 derive, clap_complete, color-eyre, renderable, biscuit-terminal, tracing, tracing-subscriber                                                                                  | Local path dependencies for the two output crates. Keep UI dependencies out of the daemon. No GUI, system keyring, shell or external database required.                               |

**Dependency evidence.** An isolated macOS arm64 Cargo check using Rust 1.98.1, the MQTT aliases above, SQLx, bundled rusqlite, both rmcp versions and `AckMode::Manual` passed at planning time. It exercised type resolution for SQLite options and rmcp stdio. A matching probe applied the candidate SQLx migration twice to an in-memory SQLite 3.45.0 database and verified a single migration entry. Separate on-disk SQLite 3.54.1 fixture checks covered profile isolation, repeated and empty deliveries, rollback, pruning, reopening and foreign key integrity. These checks used sample SQL operations. The application, full workspace graph, broker integration and Linux image remain untested. Preserve the workspace lockfile and review its delta. Check that only one native SQLite link target is present and exercise TLS with the actual unified features. Configure one compatible rustls provider explicitly during daemon initialization when multiple providers are compiled. Library code must not unconditionally replace host-global state.

The locked SQLx version predates [RUSTSEC-2024-0363](https://rustsec.org/advisories/RUSTSEC-2024-0363.html). The advisory singles out PostgreSQL and reports no apparent SQLite exploit. Keep the driver SQLite-only and requests bounded. A coordinated SQLx and rusqlite upgrade crosses package areas. Do not silently upgrade all consumers. The bundled SQLite 3.45.0 predates the [WAL-reset fix](https://sqlite.org/wal.html). Enforce a single writer and checkpointer and read-only reader handles. Verify `sqlite_version()` at runtime, record advisory review and require a fixed SQLite build for deployments allowing external writers or checkpoint processes. V1 forbids that deployment mode.

### Wave A

- [x] **Register packages**
    - Create the four manifests and minimal targets. Reserve the executable names `mqtt`, `mqttd` and `mqtt-mcp`. Verify `sniff repo package-areas` and `sniff repo packages` discover exactly the intended area and members. Record preexisting files and avoid unrelated branch edits.
    - Create `mqtt/justfile` using area imports and shared recipes. Include `build`, `sanity`, `test`, `lint`, `doctest`, `install` and the repository's explicit non-applicable tiers. Install all three executables. Set benchmark metadata per package. Benchmark matching and storage in the library. Record thin-adapter exemptions with reasons.
- [x] **Define contracts**
    - Add `lib/src/{profile,topic,model,error,wire}.rs` under `mqtt/`. Implement validated names and filters, connection and sequence IDs, payload views, gap types, request IDs, result envelopes, capability sets and a typed error catalog. Freeze the operation names from spec section 6. Use `serde(deny_unknown_fields)` and explicit enums on input.
    - Write test fixtures with two profiles, one repeated topic, two different payloads, a retained-only device, a live sensor, a denied wildcard and an offline interval. Preserve wire bytes and timestamps. Keep credentials synthetic.
- [x] **Validate configuration**
    - Parse the [sample](./example.toml) into the public configuration type and normalize explicit endpoints and file references. Define redacted `Debug` and error paths. Keep config preflight independent of opening SQLx or a broker.
    - Test one successful baseline per loader. Mutate one field at a time through absent, null where representable, empty, malformed, wrong numeric type, overflow, duplicate, unknown, invalid array element and conflicting values. Assert located error and zero side effects. Test the common validator once and wiring at each boundary.

### Wave B

- [x] **Verify graph**
    - Run the package checks below and `cargo tree -i libsqlite3-sys`. Inspect `cargo tree -p mqtt-daemon -e features` and `cargo tree -p mqtt-mcp`. Reject accidental GUI linkage or a second SQLite linkage requirement. Confirm the client-only build omits SQLx and the broker adapters.
    - Check the resolved manifests against the monorepo distribution and license configuration. Keep the root Rust toolchain pin unchanged.

**Checkpoint R1.** Four targets compile independently, the example parses, the dependency record is attached and failing config cannot create files or open sockets.

## Phase 2 — Persist and query observations

### Wave A

- [x] **Create archive**
    - Put the [migration draft](./schema.sql) in `mqtt/lib/migrations/0001_history.sql`. Embed via `sqlx::migrate!` with a migration change trigger in `build.rs`. Create `store/{mod,writer,migrations}.rs`. Enforce exclusive ownership and all connection pragmas. Verify an empty create, repeat open, migration checksum mismatch, failed migration rollback and future-schema refusal.
    - Use one transaction for message insert, topic upsert and byte accounting. Store MQTT properties as bounded JSON and raw payload as BLOB. Verify dependent pointers at commit. Roll back failure at each step. A receipt is issued only after commit.
- [x] **Build queries**
    - Add `query/{history,topics,search,stats,coverage,cursor}.rs`. Bind arguments with SQLx. Use literal prefix bounds, byte-order pagination, a common matcher, scope validation and high-water snapshots. Test SQL wildcard characters, empty levels, Unicode, leading dollar names, exact vs nested matches and multiple consecutive slashes.
    - Verify newest-first history and snapshot latest under concurrent insertions, equal and backward timestamps, zero-length bytes and repeated packets. Compare whole results against an in-memory oracle. Assert expected indexes with `EXPLAIN QUERY PLAN` on representative data.

### Wave B

- [x] **Manage retention**
    - Build `store/{retention,runs}.rs`. Implement chunked age and byte pruning with deferred pointer constraints, last-live recalculation, global byte accounting, per-profile prune bounds and epoch invalidation. Avoid long WAL readers. Test deleting the latest row when a previous timestamp lies ahead, profile isolation, full cleanup and reopen.
    - Persist `filter_coverage` rows on individual SUBACK grants and close them at disconnect or recovery. Track connection downtime, coverage start, subscription refusal and uncertain crashes. Use a fake clock. Include active filters with no messages. Suppress false silent-device claims on every overlapping gap.
- [x] **Exercise recovery**
    - Use a temporary on-disk database for WAL and crash cases. Inject a writer refusal and a low-space signal without filling a real disk. Prove commit atomicity, reader isolation, no double counting after reopen and no secrets in errors. Test stale cursors before and after pruning.

**Checkpoint R2, R4, R6.** A deterministic fixture reopens byte-for-byte. A mixed live and retained stream reports the correct silence status. A failed transaction advances no cached or durable counters.

## Phase 3 — Connect brokers and collect continuously

### Wave A

- [x] **Implement adapters**
    - Add `broker/{v4,v5,session}.rs`. Convert protocol events into the shared metadata model. Drive event loops continuously and correlate SUBACK and PUBACK outcomes with the original session generation. Use the nonblocking manual ACK pattern. Resolve v5 aliases and clear mappings on session reset.
    - Set transport-specific options for TCP, verified TLS, WS and WSS. Preserve the configured path. Bound network packets and error text. Keep failing profiles independent. Test correct CA, wrong CA and hostname mismatch without disabling verification.
- [x] **Bound ingestion**
    - Add `engine/{supervisor,ingest,watch}.rs`. Allocate byte and entry permits per profile and globally. Rotate active queues fairly. Batch on count, bytes and time. Keep storage waits out of network poll loops. Hold QoS 1 ACKs until commit. Reject stale generation ACKs. Surface every drop.
    - Implement register-before-snapshot watch with durable catch-up, timeout, deadline, cancellation and lag handling. The event feed carries committed IDs only. Prove that no new SUBSCRIBE is issued for a watch.

### Wave B

- [x] **Integrate engine**
    - Exercise the public engine with a scripted loopback broker. Force unavailable-first startup, broken transport, refused `#`, successful `zigbee2mqtt/#`, lower QoS, partial SUBACK, duplicated retained replays and duplicate client-ID disconnects. Check only the affected profile degrades.
    - Pause the writer between insert and commit. Assert the broker sees no early PUBACK and a watch sees no provisional row. Resume and verify both. Crash after commit before ACK, then replay. Preserve the second delivery and the DUP flag. Test QoS 0 pressure and QoS 1 disconnect policy.

**Checkpoint R2–R4.** A library example collects from two profiles without CLI, MCP or display. A subscriber with a transport connection and zero accepted subscriptions never reports ready.

## Phase 4 — Serve the headless daemon

### Wave A

- [x] **Own lifecycle**
    - Add `daemon/src/{main,config,lifecycle,health}.rs`. Implement `check`, `run` and `health`. Order startup as preflight, directory validation, data and endpoint locks, schema checks, recovery, listener and profile workers. Refuse competing owners before launching workers. Open health reporting even while every broker is offline.
    - Implement signal handling, shutdown budget, logging filters and heartbeat. Track queued bytes, commit latency, last error, accepted filters and oversize counts without logging topics or payloads by default. Stop accepting new work before draining and closing. Return nonzero on unresolved fatal errors.
- [x] **Secure transport**
    - Add `lib/src/ipc/{unix,windows,codec}.rs` and `daemon/src/server.rs`. Derive the same endpoint on each side. Enforce private directory and peer checks before exchanging frames. Handle stale sockets under the ownership lock. Use bounded length decoding, read deadlines, operation timeouts and a fixed inlet semaphore.
    - Implement the local client over one stream per request. Match IDs, reject duplicate keys at every depth and map connection, protocol and version failures to stable codes. Keep an internal liveness probe independent of an expensive SQL query. Reserve capacity for health and cancellation.

### Wave B

- [x] **Wire operations**
    - Dispatch all twelve read operations through the shared handle. Return capabilities with all mutations disabled. Reject mutation frames before touching a broker. Scope task cancellation to the stream. Test a slow reader, stalled handshake, malformed input, watch saturation, peer EOF and server shutdown during a call.
    - Start a subprocess against a test broker and private filesystem. Prove multiple independent clients observe a continuously increasing sequence after the original client exits. Test a clean SIGTERM and a forced kill against the same data directory. Verify clean vs uncertain gaps on restart.
- [ ] **Exercise isolation**
    - Test concurrent starts with identical data but different endpoints and vice versa. Test insecure directories, symlink substitution, foreign peers, overlong socket paths, stale locks and connection attempts over a remote Windows pipe. Exercise the native transport on each supported runner. Skip privileged cross-user checks only with a named independent CI job covering them.

**Checkpoint R1, R3, R4, R8.** A daemon can run alone, retain history through restart, distinguish liveness from readiness, reject another owner and accept authenticated local peers on each platform.

## Phase 5 — Deliver the operator CLI

### Wave A

- [x] **Parse commands**
    - Add `cli/src/{main,args,execute}.rs`. Implement all read subcommands in spec section 6, global endpoint precedence and shell completions. Parse timestamps, filter arguments, explicit profile IDs, nonzero bounds and cursor conflicts with the library validators. No automatic daemon start, configuration edits or direct database fallback.
    - Return a usage error before calling IPC for bad arguments. Exercise each example in the spec, command help and completion in process tests. Include missing daemon, old daemon, empty result, timeout and partial success.
- [x] **Render results**
    - Build `cli/src/output/` wrappers and checked schemas in `cli/schemas/output/`. Reuse established terminal width and pipe detection. Include coverage and truncation in human output. Sanitize ANSI, markup and embedded links. Keep raw fields intact in data mode. Test hostile topic names and arbitrary bytes.
    - Snapshot narrow and wide terminals, redirected output and machine results. Parse all supported data formats on both success and error. Assert one stdout object, no progress leakage, correct exit codes and envelope parity.
- [x] **Stream exports**
    - Add `cli/src/export.rs`. Follow cursors through empty pages, reconstruct chunks by ID and offset, check original lengths, and stream JSONL and CSV into private temporary files. Cap resident buffers independently of total export size. Keep all filesystem I/O local to the caller.
    - Simulate interrupted writes, cursor expiry, cancellation, pre-existing targets, races, symlinks, full volume and hostile CSV cells. Verify no target overwrite and round-trip binary, Unicode, empty and multi-chunk payloads.

### Wave B

- [x] **Prove parity**
    - Run `mqtt` against the Phase 4 subprocess with the two-profile fixture. Compare results to the embedded handle using fixed clocks and snapshots. Normalize request IDs and measured time only. Repeat the same corpus over the local client and keep it for Phase 6.

**Checkpoint R5–R6.** A terminal user can distinguish an offline collector from a quiet device, resume paged history and export a full payload with verified byte parity.

## Phase 6 — Expose MCP over stdio

### Wave A

- [x] **Define tools**
    - Implement `mcp/src/{main,server,tools,results}.rs` using rmcp `ServerHandler`, `ToolRouter`, `#[tool_router]` and `#[tool_handler]` or their pinned equivalents. Derive strict JSON schemas from the boundary types. Lock the tool names, descriptions, annotations, required profile arguments and bounded defaults against the registry.
    - Serve via `ServiceExt` and `rmcp::transport::stdio()`. Await service termination. Send traces to stderr only. Handle daemon unavailability without hanging initialization. Defer reads to the local client. Mark returned topics, properties and bytes as user data. Do not interpret them as tool or file requests.
- [x] **Build harness**
    - Launch the actual executable under an rmcp client with piped stdin and stdout. Exercise initialization, discovery, schema validation, malformed JSON-RPC, unknown tool, domain error, watch timeout, cancellation, daemon restart and EOF. Fail on any non-protocol stdout.
    - Feed the same requests as Phase 5. Validate structured content, text summary bounds and typed errors. Exercise missing profile, forbidden path arguments, payload injection attempts, expired cursors and empty history.

### Wave B

- [x] **Verify separation**
    - Keep a test publisher running. Terminate MCP mid-watch, verify permits are released, then open a new MCP session and query the intervening history. Compare results with CLI JSON for all twelve tools, using the paged form of export before CLI file assembly. Assert zero new broker subscriptions.
    - Publish a sample generic MCP host configuration using an executable and argument vector. Include native and `docker exec -i` examples. No shell interpolation, bearer credentials, TTY or required GUI context.

**Checkpoint R5–R7.** An agent can investigate live and historical data. All four control tools are absent and a forged control request cannot change broker state.

## Phase 7 — Package and prove read-only operation

### Wave A

- [x] **Build image**
    - Add `mqtt/deploy/{Dockerfile,compose.yaml,config.example.toml}`. Build from the workspace root using the lockfile, pinned toolchain and release binaries. Copy only executables, required runtime libraries, CA roots and licensing material. Run as a fixed unprivileged UID, with exec-form entrypoint, a writable private runtime directory, local persistent storage, read-only config and secrets and no exposed ports. Set `MQTT_RUNTIME_DIR=/run/mqtt` for exec clients.
    - Pin test broker and builder images. Implement `just test-real` with an isolated project name, generated test credentials, private network and disposable local volumes. Prove startup with no display, CLI and MCP access without a TTY, sustained capture after client EOF, SIGTERM grace, restart on the same data volume and a clean restore into a second volume.
- [ ] **Measure reliability**
    - Add an independent counter publisher and reader harness for spec section 8. Use QoS 1, wait for granted subscriptions before the timed run, record per-counter monotonic send and first visible times in one process, and report missing and duplicated IDs separately. Use bounded batched reads so sampling does not dominate latency. Report the read interval. Verify 60,000 unique deliveries, resource caps and the p95 target.
    - Run a second campaign with forced broker restart, abrupt process exit, ACL refusal, subscription denial, slow reader, stalled disk, clock reversal, pruning, queue saturation and repeated MCP exits. Include an overnight soak with no front ends attached and a scheduled broker outage. Report exact gap boundaries and uncertainty alongside counts. Test a wrong WebSocket path and a correct `/mqtt` path with no accepted subscriptions separately.
- [x] **Document operation**
    - Write `mqtt/README.md`, package READMEs and canonical `mqtt/docs/` pages for configuration, CLI and MCP contracts, deployment, security, recovery, retention, troubleshooting and dependencies. Link from root package inventory, `CLAUDE.md` and `docs/dependencies.md`. Explain the two MQTT aliases, native linkage and licensing. Register the area in explicit discovery lists only where discovery tests require it.
    - Write an internal development skill under `.claude/skills/mqtt/SKILL.md` and a separate operator skill at `mqtt/docs/use-skills/use-mqtt/SKILL.md`. Use the repository's area `just publish-skills` workflow for the use skill. Include examples of investigating missing reports, differentiating retained from live traffic and reporting incomplete coverage. Keep changes scoped to the new area and necessary indexes.

### Wave B

- [ ] **Release collector**
    - Run the scoped checks below and CI coverage for Linux, macOS, native Windows and WSL2. Verify both Linux architectures with a real container run for each. Exercise planned read-only upgrade and rollback on a disposable copy. Record results and unresolved risks in the implementation log.
    - Freeze the read contract with checked fixtures. Tag the tested image by digest in the deployment notes. Only claim platforms actually verified. Document that broker writes remain unavailable until Phase 8.

**Checkpoint R1–R8, read-only scope.** A fresh installation supports two brokers, agent restarts, gap analysis and disaster recovery with every write denied. Report actual measurements against each release target.

## Phase 8 — Add explicit broker control

### Wave A

- [x] **Enforce grants**
    - Add `lib/src/control/{policy,authorize,receipt}.rs`. Parse grants, load mounted tokens and authorize a complete action against one grant. Match the authenticated principal and profile, validate byte limits and retained confirmation, and restrict session actions independently. A disabled, stale, malformed or insufficient grant fails closed. No runtime subscriptions, endpoint changes or profile creation.
    - Test shadowed prefixes, wildcards, empty suffixes, repeated slashes, case and Unicode differences, action mixing, cross-profile requests, malformed base64, duplicate grants, forged principal names and retained deletes via empty ordinary publish. Assert the broker receives nothing on every denial.
- [x] **Track outcomes**
    - Implement durable intents and receipts through the sole SQLx writer. Reject reused request IDs before enqueueing. Add the principal-bound receipt lookup to `status` and test unknown IDs, expiry and cross-principal denial. Track the original connection generation through admission, local send and broker acknowledgement. Never place a failed control send into a reconnect queue. Keep a pending operation alive to finish its audit after the caller disconnects.
    - Simulate failure before intent, after intent, after send and after PUBACK. Confirm no automatic replay, accurate unknown outcomes, recorded rejection, and no disclosure of tokens, payloads or credential paths. Exercise the observable distinction between wire completion and device action.
- [x] **Expose controls**
    - Extend clap and rmcp using the shared request types. Make CLI control credentials file-only. At MCP startup intersect the requested mode and daemon capability set. Omit unauthorized tools and independently enforce permissions for every call. Refresh discovery on restart. Require exact topic confirmation for retained writes. Add command examples using synthetic test topics only.
    - Update schemas and skills. Include exact profile, topic, QoS, retain and payload explanation before any agent action. Advise checking the receipt or device state before any manual follow-up to an ambiguous command.

### Wave B

- [x] **Verify controls**
    - Run a disposable broker with distinct subscriber-only and narrowly authorized identities. Test CLI and MCP both with and without token access. Subscribe the fixture observer before a command. Verify at most one application send per request ID within audit retention and observed bytes for authorized sends. Check retained deletion on a fresh subscription and continued availability of the old local history.
    - Exercise `disconnect` across backoff, reconnect with `connect`, broker refusal and grant removal on restart. Re-run Phase 7 with the original disabled policy and confirm no new access or read regressions. Rehearse a controls-only rollback by restoring the disabled config, revoking broker write ACLs and restarting.

**Checkpoint R7 and full v1.** Every mutation requires a verified grant. No ambiguous send is retried. Archive failure prevents control. The original read-only deployment still works unchanged.

## Verification and handoff

### Scoped commands

Run from the repository root once Phase 1 has registered all targets. Add `--locked` after intentionally resolving the first dependency delta. Keep the area justfile's `test` wired to `just _test_all "mqtt mqtt-cli mqtt-daemon mqtt-mcp"`. Ensure engine-only tests run with that feature explicitly enabled in the library test job.

```sh
sniff repo package-areas
sniff repo packages
cargo check --locked -p mqtt --no-default-features
cargo check --locked -p mqtt --features engine --all-targets
cargo check --locked -p mqtt-cli -p mqtt-daemon -p mqtt-mcp --all-targets
cargo tree --locked -i libsqlite3-sys
cargo tree --locked -p mqtt-daemon -e features
cargo tree --locked -p mqtt-mcp -e normal
cargo fmt -p mqtt -p mqtt-cli -p mqtt-daemon -p mqtt-mcp -- --check
git diff --check
cd mqtt
just build
just sanity
just lint
just doctest
just test
# Only on an opted-in disposable container test host
just test-real
```

Use focused unit tests with fake time and deterministic loopback fixtures. Consolidate integration tests into each package's `tests/l1/main.rs` with modules. Keep real Docker, long-running load tests and external resources outside the default fast suite. Verify PR jobs for Linux and macOS and nightly or `ci:all-os` jobs for Windows and WSL2. Inspect the current CI matrix when adding paths. Avoid introducing new whole-workspace checks for area changes.

| Requirement | Regression evidence to retain                                                                                 |
| ----------- | ------------------------------------------------------------------------------------------------------------- |
| R1          | Feature graph, linked libraries, four package builds, headless process smoke test                             |
| R2          | Same-topic isolation before and after reopen, profile origin mismatch refusal                                 |
| R3          | SUBACK matrix, refused filter with accepted sibling, retained-only feed, WebSocket path diagnostics           |
| R4          | Forced crash before and after commit, withheld PUBACK, queue pressure, byte counters, backup restore          |
| R5          | Shared fixture snapshots across handle, IPC, CLI and MCP including data errors and cursor invalidation        |
| R6          | Coverage oracle for silence, bounded live watch, latest snapshot, paged search, exported byte equality        |
| R7          | Deny-by-default suite, token and retained-control negative cases, wire trace and redacted receipt after crash |
| R8          | Platform transport results, image digests, startup and stop timings, overnight and load reports               |

**Rollback.** Stop the new owner before starting another one. For a configuration issue restore the last known-good config and unchanged archive. For an incompatible schema restore the matching pre-upgrade backup into a new directory and use the previous binary. Preserve the failed archive for investigation. Compare counts, last durable IDs and gaps. Report any observations after the backup boundary that are absent on rollback. Never run two active collectors with the same broker client ID.