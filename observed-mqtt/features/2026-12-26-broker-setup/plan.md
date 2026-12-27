---
kind: plan
area: observed-mqtt
created: 2026-12-26
status: planned
phase: 6
total-phases: 5
agent: codex/gpt-6.2-sol
yolo: true
source_files_during_phase_1:
    - Cargo.lock
    - biscuit-tui/lib/Cargo.toml
    - biscuit-tui/lib/src/components/mod.rs
    - biscuit-tui/lib/src/components/text_input.rs
    - biscuit-tui/lib/src/core/standalone/loop_driver.rs
    - biscuit-tui/lib/src/core/standalone/mod.rs
    - biscuit-tui/lib/src/prelude.rs
    - biscuit-tui/lib/tests/public_api_names.rs
    - observed-mqtt/cli/schemas/types.yaml
    - observed-mqtt/daemon/src/main.rs
    - observed-mqtt/daemon/tests/l1/check_command.rs
    - observed-mqtt/lib/Cargo.toml
    - observed-mqtt/lib/src/broker/mod.rs
    - observed-mqtt/lib/src/config.rs
    - observed-mqtt/lib/src/config_edit/document.rs
    - observed-mqtt/lib/src/config_edit/mod.rs
    - observed-mqtt/lib/src/config_edit/source.rs
    - observed-mqtt/lib/src/error.rs
    - observed-mqtt/lib/src/helper.rs
    - observed-mqtt/lib/src/ipc/unix.rs
    - observed-mqtt/lib/src/lib.rs
    - observed-mqtt/lib/src/private_dir.rs
    - observed-mqtt/lib/src/probe.rs
    - observed-mqtt/lib/src/profile.rs
    - observed-mqtt/lib/src/query/connections.rs
    - observed-mqtt/lib/src/secret.rs
    - observed-mqtt/lib/src/secrets.rs
    - observed-mqtt/lib/src/tls.rs
    - observed-mqtt/lib/tests/bin/fake_helper/main.rs
    - observed-mqtt/lib/tests/common/private_temp.rs
    - observed-mqtt/lib/tests/l1-engine/common.rs
    - observed-mqtt/lib/tests/l1-engine/lifecycle.rs
    - observed-mqtt/lib/tests/l1-engine/transports.rs
    - observed-mqtt/lib/tests/l1/config_editing.rs
    - observed-mqtt/lib/tests/l1/config_loading.rs
    - observed-mqtt/lib/tests/l1/main.rs
    - observed-mqtt/lib/tests/l1/probe_exchange.rs
    - observed-mqtt/lib/tests/l1/probe_messages.rs
    - observed-mqtt/lib/tests/l1/results.rs
docs_updated_during_phase_1:
    - biscuit-tui/docs/components/text_input.md
    - docs/dependencies.md
    - observed-mqtt/docs/configuration.md
    - observed-mqtt/docs/dependencies.md
    - observed-mqtt/docs/security.md
    - observed-mqtt/docs/troubleshooting.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
    - .claude/skills/biscuit-tui/SKILL.md
    - .claude/skills/observed-mqtt/SKILL.md
    - .claude/skills/os/macos.md
    - .claude/skills/os/windows.md
packages:
    - biscuit-tui
    - observed-mqtt
    - observed-mqtt-cli
    - observed-mqtt-daemon
    - observed-mqtt-mcp
source_files_during_phase_2:
    - Cargo.lock
    - observed-mqtt/cli/schemas/output/clear-retained.yaml
    - observed-mqtt/cli/schemas/output/connect.yaml
    - observed-mqtt/cli/schemas/output/connections.yaml
    - observed-mqtt/cli/schemas/output/disconnect.yaml
    - observed-mqtt/cli/schemas/output/export.yaml
    - observed-mqtt/cli/schemas/output/gaps.yaml
    - observed-mqtt/cli/schemas/output/history.yaml
    - observed-mqtt/cli/schemas/output/latest.yaml
    - observed-mqtt/cli/schemas/output/message.yaml
    - observed-mqtt/cli/schemas/output/publish.yaml
    - observed-mqtt/cli/schemas/output/search.yaml
    - observed-mqtt/cli/schemas/output/silent.yaml
    - observed-mqtt/cli/schemas/output/stats.yaml
    - observed-mqtt/cli/schemas/output/status.yaml
    - observed-mqtt/cli/schemas/output/topics.yaml
    - observed-mqtt/cli/schemas/output/watch.yaml
    - observed-mqtt/cli/schemas/types.yaml
    - observed-mqtt/cli/src/args.rs
    - observed-mqtt/cli/src/execute.rs
    - observed-mqtt/cli/src/main.rs
    - observed-mqtt/cli/src/output/mod.rs
    - observed-mqtt/cli/src/output/results.rs
    - observed-mqtt/cli/src/output/snapshots/mqtt__output__tests__status_on_a_narrow_terminal.snap
    - observed-mqtt/cli/src/output/snapshots/mqtt__output__tests__status_on_a_wide_terminal.snap
    - observed-mqtt/cli/src/output/tests.rs
    - observed-mqtt/cli/tests/common/fake.rs
    - observed-mqtt/cli/tests/common/service.rs
    - observed-mqtt/cli/tests/l1/control.rs
    - observed-mqtt/cli/tests/l1/failures.rs
    - observed-mqtt/cli/tests/l1/interruption.rs
    - observed-mqtt/cli/tests/l1/main.rs
    - observed-mqtt/cli/tests/l1/parity.rs
    - observed-mqtt/cli/tests/l1/process.rs
    - observed-mqtt/cli/tests/l1/schemas.rs
    - observed-mqtt/cli/tests/level2/level2_hostile_text.rs
    - observed-mqtt/cli/tests/level2/level2_layouts.rs
    - observed-mqtt/daemon/src/health.rs
    - observed-mqtt/daemon/src/lifecycle.rs
    - observed-mqtt/daemon/src/main.rs
    - observed-mqtt/daemon/src/reload.rs
    - observed-mqtt/daemon/src/server.rs
    - observed-mqtt/daemon/src/server/tests.rs
    - observed-mqtt/daemon/tests/l1/check_command.rs
    - observed-mqtt/daemon/tests/l1/main.rs
    - observed-mqtt/daemon/tests/l1/process.rs
    - observed-mqtt/daemon/tests/l1/reloading.rs
    - observed-mqtt/daemon/tests/l1/running.rs
    - observed-mqtt/daemon/tests/real/control.rs
    - observed-mqtt/daemon/tests/real/rig.rs
    - observed-mqtt/deploy/config.example.toml
    - observed-mqtt/lib/Cargo.toml
    - observed-mqtt/lib/migrations/0001_history.sql
    - observed-mqtt/lib/src/broker/mod.rs
    - observed-mqtt/lib/src/client.rs
    - observed-mqtt/lib/src/config.rs
    - observed-mqtt/lib/src/config_edit/mod.rs
    - observed-mqtt/lib/src/control/authorize.rs
    - observed-mqtt/lib/src/control/mod.rs
    - observed-mqtt/lib/src/control/policy.rs
    - observed-mqtt/lib/src/control/receipt.rs
    - observed-mqtt/lib/src/engine/control.rs
    - observed-mqtt/lib/src/engine/ingest.rs
    - observed-mqtt/lib/src/engine/mod.rs
    - observed-mqtt/lib/src/engine/reload.rs
    - observed-mqtt/lib/src/engine/supervisor.rs
    - observed-mqtt/lib/src/engine/watch.rs
    - observed-mqtt/lib/src/error.rs
    - observed-mqtt/lib/src/lib.rs
    - observed-mqtt/lib/src/model.rs
    - observed-mqtt/lib/src/query/mod.rs
    - observed-mqtt/lib/src/secret.rs
    - observed-mqtt/lib/src/store/migrations.rs
    - observed-mqtt/lib/src/store/mod.rs
    - observed-mqtt/lib/src/store/runs.rs
    - observed-mqtt/lib/src/tls.rs
    - observed-mqtt/lib/src/wire.rs
    - observed-mqtt/lib/tests/fixtures/contract/history_reply.json
    - observed-mqtt/lib/tests/fixtures/two_profiles_answers.json
    - observed-mqtt/lib/tests/l1-engine/archive.rs
    - observed-mqtt/lib/tests/l1-engine/control.rs
    - observed-mqtt/lib/tests/l1-engine/main.rs
    - observed-mqtt/lib/tests/l1-engine/reloading.rs
    - observed-mqtt/lib/tests/l1-engine/retention.rs
    - observed-mqtt/lib/tests/l1-engine/rig.rs
    - observed-mqtt/lib/tests/l1/config_loading.rs
    - observed-mqtt/lib/tests/l1/local_connection.rs
    - observed-mqtt/lib/tests/l1/request_frames.rs
    - observed-mqtt/lib/tests/l1/results.rs
    - observed-mqtt/mcp/src/main.rs
    - observed-mqtt/mcp/src/results.rs
    - observed-mqtt/mcp/src/server.rs
    - observed-mqtt/mcp/src/tools.rs
    - observed-mqtt/mcp/tests/l1/control.rs
    - observed-mqtt/mcp/tests/l1/failures.rs
    - observed-mqtt/mcp/tests/l1/main.rs
    - observed-mqtt/mcp/tests/l1/parity.rs
    - observed-mqtt/mcp/tests/l1/process.rs
    - observed-mqtt/mcp/tests/l1/protocol.rs
    - observed-mqtt/mcp/tests/l1/separation.rs
    - observed-mqtt/mcp/tests/l1/session.rs
    - observed-mqtt/mcp/tests/l1/snapshots/l1__control__the_changing_tools_are_described_as_what_they_are.snap
    - observed-mqtt/mcp/tests/l1/snapshots/l1__tools__the_tools_are_the_read_operations_and_need_no_daemon.snap
    - observed-mqtt/mcp/tests/l1/tools.rs
docs_updated_during_phase_2:
    - docs/dependencies.md
    - observed-mqtt/README.md
    - observed-mqtt/docs/cli.md
    - observed-mqtt/docs/collection.md
    - observed-mqtt/docs/configuration.md
    - observed-mqtt/docs/control.md
    - observed-mqtt/docs/daemon.md
    - observed-mqtt/docs/dependencies.md
    - observed-mqtt/docs/deployment.md
    - observed-mqtt/docs/history.md
    - observed-mqtt/docs/mcp.md
    - observed-mqtt/docs/security.md
    - observed-mqtt/docs/troubleshooting.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
    - .claude/skills/observed-mqtt/SKILL.md
    - .claude/skills/os/macos.md
    - observed-mqtt/docs/use-skills/use-mqtt/SKILL.md
    - observed-mqtt/docs/use-skills/use-mqtt/control.md
source_files_during_phase_3:
    - Cargo.lock
    - observed-mqtt/cli/schemas/types.yaml
    - observed-mqtt/daemon/Cargo.toml
    - observed-mqtt/daemon/src/bin/mqttd-service.rs
    - observed-mqtt/daemon/src/command.rs
    - observed-mqtt/daemon/src/config.rs
    - observed-mqtt/daemon/src/health.rs
    - observed-mqtt/daemon/src/lib.rs
    - observed-mqtt/daemon/src/lifecycle.rs
    - observed-mqtt/daemon/src/main.rs
    - observed-mqtt/daemon/src/probe.rs
    - observed-mqtt/daemon/src/reload.rs
    - observed-mqtt/daemon/src/service/command.rs
    - observed-mqtt/daemon/src/service/launchd.rs
    - observed-mqtt/daemon/src/service/mod.rs
    - observed-mqtt/daemon/src/service/scheduler.rs
    - observed-mqtt/daemon/src/service/systemd.rs
    - observed-mqtt/daemon/src/service/task.rs
    - observed-mqtt/daemon/tests/l1/main.rs
    - observed-mqtt/daemon/tests/l1/probing.rs
    - observed-mqtt/daemon/tests/l1/reloading.rs
    - observed-mqtt/daemon/tests/l1/running.rs
    - observed-mqtt/daemon/tests/l1/service.rs
    - observed-mqtt/daemon/tests/l1/service_commands.rs
    - observed-mqtt/daemon/tests/l1/service_definitions.rs
    - observed-mqtt/lib/Cargo.toml
    - observed-mqtt/lib/src/broker/mod.rs
    - observed-mqtt/lib/src/broker/probe.rs
    - observed-mqtt/lib/src/broker/session.rs
    - observed-mqtt/lib/src/broker/v4.rs
    - observed-mqtt/lib/src/broker/v5.rs
    - observed-mqtt/lib/src/config.rs
    - observed-mqtt/lib/src/config_edit/mod.rs
    - observed-mqtt/lib/src/engine/mod.rs
    - observed-mqtt/lib/src/engine/reload.rs
    - observed-mqtt/lib/src/error.rs
    - observed-mqtt/lib/src/helper.rs
    - observed-mqtt/lib/src/ipc/mod.rs
    - observed-mqtt/lib/src/ipc/windows.rs
    - observed-mqtt/lib/src/lib.rs
    - observed-mqtt/lib/src/locations.rs
    - observed-mqtt/lib/src/model.rs
    - observed-mqtt/lib/src/private_dir.rs
    - observed-mqtt/lib/src/service.rs
    - observed-mqtt/lib/src/strict.rs
    - observed-mqtt/lib/tests/bin/fake_helper/main.rs
    - observed-mqtt/lib/tests/common/broker.rs
    - observed-mqtt/lib/tests/l1-engine/main.rs
    - observed-mqtt/lib/tests/l1-engine/probing.rs
    - observed-mqtt/lib/tests/l1-engine/reloading.rs
    - observed-mqtt/lib/tests/l1/probe_exchange.rs
    - observed-mqtt/lib/tests/l1/results.rs
    - observed-mqtt/mcp/Cargo.toml
    - observed-mqtt/mcp/src/approval.rs
    - observed-mqtt/mcp/src/input.rs
    - observed-mqtt/mcp/src/main.rs
    - observed-mqtt/mcp/src/results.rs
    - observed-mqtt/mcp/src/server.rs
    - observed-mqtt/mcp/src/snapshots/mqtt_mcp__approval__tests__each_question_names_the_whole_target_and_the_effect.snap
    - observed-mqtt/mcp/src/tools.rs
    - observed-mqtt/mcp/tests/l1/control.rs
    - observed-mqtt/mcp/tests/l1/main.rs
    - observed-mqtt/mcp/tests/l1/process.rs
    - observed-mqtt/mcp/tests/l1/protocol.rs
    - observed-mqtt/mcp/tests/l1/separation.rs
    - observed-mqtt/mcp/tests/l1/session.rs
    - observed-mqtt/mcp/tests/l1/snapshots/l1__control__the_changing_tools_are_described_as_what_they_are.snap
docs_updated_during_phase_3:
    - docs/dependencies.md
    - observed-mqtt/README.md
    - observed-mqtt/docs/control.md
    - observed-mqtt/docs/daemon.md
    - observed-mqtt/docs/dependencies.md
    - observed-mqtt/docs/mcp.md
    - observed-mqtt/docs/security.md
    - observed-mqtt/docs/testing.md
    - observed-mqtt/docs/troubleshooting.md
    - observed-mqtt/mcp/README.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
    - .claude/skills/observed-mqtt/SKILL.md
    - observed-mqtt/docs/use-skills/use-mqtt/SKILL.md
source_files_during_phase_4:
    - Cargo.lock
    - observed-mqtt/cli/Cargo.toml
    - observed-mqtt/cli/schemas/output/setup.yaml
    - observed-mqtt/cli/schemas/types.yaml
    - observed-mqtt/cli/src/args.rs
    - observed-mqtt/cli/src/execute.rs
    - observed-mqtt/cli/src/main.rs
    - observed-mqtt/cli/src/output/mod.rs
    - observed-mqtt/cli/src/output/not_running.rs
    - observed-mqtt/cli/src/output/results.rs
    - observed-mqtt/cli/src/output/shell.rs
    - observed-mqtt/cli/src/setup/address.rs
    - observed-mqtt/cli/src/setup/apply.rs
    - observed-mqtt/cli/src/setup/console.rs
    - observed-mqtt/cli/src/setup/mod.rs
    - observed-mqtt/cli/src/setup/trial.rs
    - observed-mqtt/cli/tests/bin/fake_mqttd/main.rs
    - observed-mqtt/cli/tests/common/fake.rs
    - observed-mqtt/cli/tests/common/site.rs
    - observed-mqtt/cli/tests/l1/failures.rs
    - observed-mqtt/cli/tests/l1/interruption.rs
    - observed-mqtt/cli/tests/l1/main.rs
    - observed-mqtt/cli/tests/l1/schemas.rs
    - observed-mqtt/cli/tests/l1/setup.rs
    - observed-mqtt/cli/tests/level2/level2_setup.rs
    - observed-mqtt/cli/tests/level2/main.rs
    - observed-mqtt/cli/tests/level2/pane.rs
    - observed-mqtt/justfile
    - observed-mqtt/lib/src/broker/probe.rs
    - observed-mqtt/lib/src/config_edit/mod.rs
    - observed-mqtt/lib/src/error.rs
    - observed-mqtt/lib/src/lib.rs
    - observed-mqtt/lib/src/model.rs
    - observed-mqtt/lib/tests/l1-engine/probing.rs
    - observed-mqtt/lib/tests/l1/config_editing.rs
    - observed-mqtt/lib/tests/l1/results.rs
docs_updated_during_phase_4:
    - docs/dependencies.md
    - observed-mqtt/README.md
    - observed-mqtt/cli/README.md
    - observed-mqtt/docs/cli.md
    - observed-mqtt/docs/collection.md
    - observed-mqtt/docs/configuration.md
    - observed-mqtt/docs/control.md
    - observed-mqtt/docs/daemon.md
    - observed-mqtt/docs/dependencies.md
    - observed-mqtt/docs/testing.md
    - observed-mqtt/docs/troubleshooting.md
docs_created_during_phase_4:
    - observed-mqtt/docs/setup.md
skills_files_updated_during_phase_4:
    - .claude/skills/observed-mqtt/SKILL.md
    - observed-mqtt/docs/use-skills/use-mqtt/SKILL.md
    - observed-mqtt/docs/use-skills/use-mqtt/setup.md
source_files_during_phase_5:
    - observed-mqtt/cli/tests/l1/setup.rs
    - observed-mqtt/lib/tests/l1/config_editing.rs
docs_updated_during_phase_5:
    - observed-mqtt/daemon/README.md
    - observed-mqtt/docs/cli.md
    - observed-mqtt/docs/deployment.md
    - observed-mqtt/docs/mcp.md
    - observed-mqtt/docs/setup.md
    - observed-mqtt/docs/testing.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
    - .claude/skills/observed-mqtt/SKILL.md
source-code:
    - Cargo.lock
    - biscuit-tui/lib/Cargo.toml
    - biscuit-tui/lib/src/components/mod.rs
    - biscuit-tui/lib/src/components/text_input.rs
    - biscuit-tui/lib/src/core/standalone/loop_driver.rs
    - biscuit-tui/lib/src/core/standalone/mod.rs
    - biscuit-tui/lib/src/prelude.rs
    - biscuit-tui/lib/tests/public_api_names.rs
    - observed-mqtt/cli/Cargo.toml
    - observed-mqtt/cli/schemas/output/clear-retained.yaml
    - observed-mqtt/cli/schemas/output/connect.yaml
    - observed-mqtt/cli/schemas/output/connections.yaml
    - observed-mqtt/cli/schemas/output/disconnect.yaml
    - observed-mqtt/cli/schemas/output/export.yaml
    - observed-mqtt/cli/schemas/output/gaps.yaml
    - observed-mqtt/cli/schemas/output/history.yaml
    - observed-mqtt/cli/schemas/output/latest.yaml
    - observed-mqtt/cli/schemas/output/message.yaml
    - observed-mqtt/cli/schemas/output/publish.yaml
    - observed-mqtt/cli/schemas/output/search.yaml
    - observed-mqtt/cli/schemas/output/setup.yaml
    - observed-mqtt/cli/schemas/output/silent.yaml
    - observed-mqtt/cli/schemas/output/stats.yaml
    - observed-mqtt/cli/schemas/output/status.yaml
    - observed-mqtt/cli/schemas/output/topics.yaml
    - observed-mqtt/cli/schemas/output/watch.yaml
    - observed-mqtt/cli/schemas/types.yaml
    - observed-mqtt/cli/src/args.rs
    - observed-mqtt/cli/src/execute.rs
    - observed-mqtt/cli/src/main.rs
    - observed-mqtt/cli/src/output/mod.rs
    - observed-mqtt/cli/src/output/not_running.rs
    - observed-mqtt/cli/src/output/results.rs
    - observed-mqtt/cli/src/output/shell.rs
    - observed-mqtt/cli/src/output/snapshots/mqtt__output__tests__status_on_a_narrow_terminal.snap
    - observed-mqtt/cli/src/output/snapshots/mqtt__output__tests__status_on_a_wide_terminal.snap
    - observed-mqtt/cli/src/output/tests.rs
    - observed-mqtt/cli/src/setup/address.rs
    - observed-mqtt/cli/src/setup/apply.rs
    - observed-mqtt/cli/src/setup/console.rs
    - observed-mqtt/cli/src/setup/mod.rs
    - observed-mqtt/cli/src/setup/trial.rs
    - observed-mqtt/cli/tests/bin/fake_mqttd/main.rs
    - observed-mqtt/cli/tests/common/fake.rs
    - observed-mqtt/cli/tests/common/service.rs
    - observed-mqtt/cli/tests/common/site.rs
    - observed-mqtt/cli/tests/l1/control.rs
    - observed-mqtt/cli/tests/l1/failures.rs
    - observed-mqtt/cli/tests/l1/interruption.rs
    - observed-mqtt/cli/tests/l1/main.rs
    - observed-mqtt/cli/tests/l1/parity.rs
    - observed-mqtt/cli/tests/l1/process.rs
    - observed-mqtt/cli/tests/l1/schemas.rs
    - observed-mqtt/cli/tests/l1/setup.rs
    - observed-mqtt/cli/tests/level2/level2_hostile_text.rs
    - observed-mqtt/cli/tests/level2/level2_layouts.rs
    - observed-mqtt/cli/tests/level2/level2_setup.rs
    - observed-mqtt/cli/tests/level2/main.rs
    - observed-mqtt/cli/tests/level2/pane.rs
    - observed-mqtt/daemon/Cargo.toml
    - observed-mqtt/daemon/src/bin/mqttd-service.rs
    - observed-mqtt/daemon/src/command.rs
    - observed-mqtt/daemon/src/config.rs
    - observed-mqtt/daemon/src/health.rs
    - observed-mqtt/daemon/src/lib.rs
    - observed-mqtt/daemon/src/lifecycle.rs
    - observed-mqtt/daemon/src/main.rs
    - observed-mqtt/daemon/src/probe.rs
    - observed-mqtt/daemon/src/reload.rs
    - observed-mqtt/daemon/src/server.rs
    - observed-mqtt/daemon/src/server/tests.rs
    - observed-mqtt/daemon/src/service/command.rs
    - observed-mqtt/daemon/src/service/launchd.rs
    - observed-mqtt/daemon/src/service/mod.rs
    - observed-mqtt/daemon/src/service/scheduler.rs
    - observed-mqtt/daemon/src/service/systemd.rs
    - observed-mqtt/daemon/src/service/task.rs
    - observed-mqtt/daemon/tests/l1/check_command.rs
    - observed-mqtt/daemon/tests/l1/main.rs
    - observed-mqtt/daemon/tests/l1/probing.rs
    - observed-mqtt/daemon/tests/l1/process.rs
    - observed-mqtt/daemon/tests/l1/reloading.rs
    - observed-mqtt/daemon/tests/l1/running.rs
    - observed-mqtt/daemon/tests/l1/service.rs
    - observed-mqtt/daemon/tests/l1/service_commands.rs
    - observed-mqtt/daemon/tests/l1/service_definitions.rs
    - observed-mqtt/daemon/tests/real/control.rs
    - observed-mqtt/daemon/tests/real/rig.rs
    - observed-mqtt/deploy/config.example.toml
    - observed-mqtt/justfile
    - observed-mqtt/lib/Cargo.toml
    - observed-mqtt/lib/migrations/0001_history.sql
    - observed-mqtt/lib/src/broker/mod.rs
    - observed-mqtt/lib/src/broker/probe.rs
    - observed-mqtt/lib/src/broker/session.rs
    - observed-mqtt/lib/src/broker/v4.rs
    - observed-mqtt/lib/src/broker/v5.rs
    - observed-mqtt/lib/src/client.rs
    - observed-mqtt/lib/src/config.rs
    - observed-mqtt/lib/src/config_edit/document.rs
    - observed-mqtt/lib/src/config_edit/mod.rs
    - observed-mqtt/lib/src/config_edit/source.rs
    - observed-mqtt/lib/src/control/mod.rs
    - observed-mqtt/lib/src/control/receipt.rs
    - observed-mqtt/lib/src/engine/control.rs
    - observed-mqtt/lib/src/engine/ingest.rs
    - observed-mqtt/lib/src/engine/mod.rs
    - observed-mqtt/lib/src/engine/reload.rs
    - observed-mqtt/lib/src/engine/supervisor.rs
    - observed-mqtt/lib/src/engine/watch.rs
    - observed-mqtt/lib/src/error.rs
    - observed-mqtt/lib/src/helper.rs
    - observed-mqtt/lib/src/ipc/mod.rs
    - observed-mqtt/lib/src/ipc/unix.rs
    - observed-mqtt/lib/src/ipc/windows.rs
    - observed-mqtt/lib/src/lib.rs
    - observed-mqtt/lib/src/locations.rs
    - observed-mqtt/lib/src/model.rs
    - observed-mqtt/lib/src/private_dir.rs
    - observed-mqtt/lib/src/probe.rs
    - observed-mqtt/lib/src/profile.rs
    - observed-mqtt/lib/src/query/connections.rs
    - observed-mqtt/lib/src/query/mod.rs
    - observed-mqtt/lib/src/secret.rs
    - observed-mqtt/lib/src/secrets.rs
    - observed-mqtt/lib/src/service.rs
    - observed-mqtt/lib/src/store/migrations.rs
    - observed-mqtt/lib/src/store/mod.rs
    - observed-mqtt/lib/src/store/runs.rs
    - observed-mqtt/lib/src/strict.rs
    - observed-mqtt/lib/src/tls.rs
    - observed-mqtt/lib/src/wire.rs
    - observed-mqtt/lib/tests/bin/fake_helper/main.rs
    - observed-mqtt/lib/tests/common/broker.rs
    - observed-mqtt/lib/tests/common/private_temp.rs
    - observed-mqtt/lib/tests/fixtures/contract/history_reply.json
    - observed-mqtt/lib/tests/fixtures/two_profiles_answers.json
    - observed-mqtt/lib/tests/l1-engine/archive.rs
    - observed-mqtt/lib/tests/l1-engine/common.rs
    - observed-mqtt/lib/tests/l1-engine/control.rs
    - observed-mqtt/lib/tests/l1-engine/lifecycle.rs
    - observed-mqtt/lib/tests/l1-engine/main.rs
    - observed-mqtt/lib/tests/l1-engine/probing.rs
    - observed-mqtt/lib/tests/l1-engine/reloading.rs
    - observed-mqtt/lib/tests/l1-engine/retention.rs
    - observed-mqtt/lib/tests/l1-engine/rig.rs
    - observed-mqtt/lib/tests/l1-engine/transports.rs
    - observed-mqtt/lib/tests/l1/config_editing.rs
    - observed-mqtt/lib/tests/l1/config_loading.rs
    - observed-mqtt/lib/tests/l1/local_connection.rs
    - observed-mqtt/lib/tests/l1/main.rs
    - observed-mqtt/lib/tests/l1/probe_exchange.rs
    - observed-mqtt/lib/tests/l1/probe_messages.rs
    - observed-mqtt/lib/tests/l1/request_frames.rs
    - observed-mqtt/lib/tests/l1/results.rs
    - observed-mqtt/mcp/Cargo.toml
    - observed-mqtt/mcp/src/approval.rs
    - observed-mqtt/mcp/src/input.rs
    - observed-mqtt/mcp/src/main.rs
    - observed-mqtt/mcp/src/results.rs
    - observed-mqtt/mcp/src/server.rs
    - observed-mqtt/mcp/src/snapshots/mqtt_mcp__approval__tests__each_question_names_the_whole_target_and_the_effect.snap
    - observed-mqtt/mcp/src/tools.rs
    - observed-mqtt/mcp/tests/l1/control.rs
    - observed-mqtt/mcp/tests/l1/failures.rs
    - observed-mqtt/mcp/tests/l1/main.rs
    - observed-mqtt/mcp/tests/l1/parity.rs
    - observed-mqtt/mcp/tests/l1/process.rs
    - observed-mqtt/mcp/tests/l1/protocol.rs
    - observed-mqtt/mcp/tests/l1/separation.rs
    - observed-mqtt/mcp/tests/l1/session.rs
    - observed-mqtt/mcp/tests/l1/snapshots/l1__control__the_changing_tools_are_described_as_what_they_are.snap
    - observed-mqtt/mcp/tests/l1/snapshots/l1__tools__the_tools_are_the_read_operations_and_need_no_daemon.snap
    - observed-mqtt/mcp/tests/l1/tools.rs
documentation:
    - biscuit-tui/docs/components/text_input.md
    - docs/dependencies.md
    - observed-mqtt/README.md
    - observed-mqtt/cli/README.md
    - observed-mqtt/daemon/README.md
    - observed-mqtt/docs/cli.md
    - observed-mqtt/docs/collection.md
    - observed-mqtt/docs/configuration.md
    - observed-mqtt/docs/control.md
    - observed-mqtt/docs/daemon.md
    - observed-mqtt/docs/dependencies.md
    - observed-mqtt/docs/deployment.md
    - observed-mqtt/docs/history.md
    - observed-mqtt/docs/mcp.md
    - observed-mqtt/docs/security.md
    - observed-mqtt/docs/setup.md
    - observed-mqtt/docs/testing.md
    - observed-mqtt/docs/troubleshooting.md
    - observed-mqtt/mcp/README.md
completed-phase: 5
implemented: true
---

# Broker setup implementation plan

## Summary and Definition of Done

A user can add the first broker with `mqtt connect --add`, validate subscriptions against the broker, save credentials privately, and start collection as a user service. Setup can subsequently edit, remove, and select brokers in one saved change. Scripts have the same configuration capabilities with explicit inputs and structured results. A running collector applies each valid snapshot without interrupting unaffected brokers, and archive identity follows the configured name.

Local IPC v2 relies on existing same-user checks and the broker's permissions. An opted-in MCP host must obtain a fresh affirmative form response for each mutation. Completion requires evidence for all A1–A16 in [the specification](./spec.md), passing affected-area verification, current docs and caller skills, and a review record containing any remaining real-manager acceptance evidence as described in Phase 5. Each phase finishes with a coherent build or test boundary. Waves allow independent tasks to run concurrently. Run tasks outside a wave in listed order, and finish the preceding wave before starting dependent work. Keep the session tree non-interactive and serialize edits to the workspace lockfile and shared integration fixtures through the phase owner. In Wave 2 the broker trial owns the shared broker fixture and broker adapter changes. The service and approval tasks use their own fixtures. The phase owner integrates daemon command routing after the wave.

## Phase 1 — Configuration and credential foundations

### Necessary Rules

1. **Keep one configuration loader.** Add `Profile.enabled: bool` and `Profile.allow_plaintext: bool`. Treat omitted flags as true and false respectively. Require `version = 1` and a present `profiles` collection with 0–16 entries. Preserve 1–128 distinct subscriptions and existing validation for paths, IDs, URLs, storage, limits, login and TLS pairs. `Config::load`, an internal bytes entry point that takes the selected path, and `Config::check_files` share the same decoding and credential checks. Move supplied TLS material validation out of `broker::tls_config` into an engine-free config module using the same rustls ring provider. Validate CA certificates, PEM chains and client key pairing before save or reload. Leave system trust loading in broker preparation. `config.rs` already has `Document::decode`, `count`, `profiles`, `login`, and span-based diagnostics. Remove the control input in Phase 2 through `RawConfig`'s existing unknown-field handling. Absent files are represented separately from valid empty files only inside the setup editor. A daemon started with no file still reports a configuration error.
2. **Use the selected path's lexical parent as the reference base.** Resolve command-line file inputs against the launch directory and TOML references against the selected file's directory, including symlinked configurations. Use `biscuit_file::PathIdentity` for normalized comparisons and `canonicalize_simplified` for resolved filesystem targets. Use the file-reference skill's launch-based local resolution for string file references, with plain OS-path semantics for existing typed native `PathBuf` inputs. Do not introduce URL, glob, or repository discovery semantics into config paths. `Config::parse` already uses the absolute selected path's parent. Daemon identity compares resolved config target and resolved selected parent, with the selected spelling kept for startup and diagnostics. Use the OS-canonical target and base, normalized through `PathIdentity`, as stable identity inputs. The editor rechecks its original symlink chain at save. The daemon also rejects a reload when its own startup-selected target resolves to a different target/base. A target path is deliberately stable across atomic replacement. File identity and bytes are a separate edit concurrency check. Encode the already normalized identity with `PathIdentity::to_path_buf`.
3. **One shared editor and lock.** Add `observed-mqtt/lib/src/config_edit.rs` outside `engine`, with `EditSnapshot::open`, `EditSnapshot::commit` and a locked-read entry point for reload. Capture link and target identity, selected base and bounded original bytes. Use a persistent sidecar named by appending `.lock` to the target filename and the standard file lock used by `ipc/mod.rs`. Verify ownership, regular type, and link/reparse status before using the lock. Recheck link chain, target identity and bytes under lock, including absence, then validate and replace while holding it. Resolve aliases to the same lock and reject multi-linked write targets, which could otherwise have different locks. Windows uses volume and file ID from the handle and Unix uses device and inode. For creation, create missing parents with owner-private permissions and recheck expected absence. An existing read-only file, unsafe owner or unwritable destination yields a typed failure and the host-edit hint for mounted configs. Use std rename on Unix and same-volume `MoveFileExW` with replace-existing and write-through on Windows, preserving the staged file's DACL. For a new file use a no-clobber install (same-directory hard link on Unix and move without replace on Windows). Flush before replacement and sync the parent on Unix after the commit, reporting any post-commit failure as saved. A changed target, stale content or concurrent creation returns `mqtt.config.stale_edit`.
4. **Private files follow the selected reference base.** Create `secrets/.gitignore` containing `*\n` before any managed password. Create `mqtt-<32 lowercase UUID hex digits>` exclusively and store only `./secrets/mqtt-…` in TOML. Create private temp configuration files beside the resolved target. Extend `private_dir.rs`'s Unix ownership/mode checks and Windows `Descriptor::only` and handle-based access checks for the private-file cases. Use mode 0700/0600 or protected owner-only access at creation. Reject managed-store links, reparse points, unsafe writable ancestors and wrong owners. Resolve OS-maintained path aliases before walking trusted ancestors, so macOS standard temporary locations continue to work. Use descriptor-relative no-follow opens and exclusive creation on Unix. On Windows open with reparse-point inspection, deny write/delete sharing during sensitive handle checks, and verify the opened handle’s type, native identity and ACL before use. Tighten the managed-store checks without changing the separate IPC/archive directory policy. Cleanup considers only generated names in that verified store, compares resolved targets and native file identity against all remaining references (including aliases), and keeps the edit lock during the final reference check and deletion. Preserve user-supplied sources and defer cleanup after failed, restart-required, or unconfirmed application. `mqttd check` reports count-only orphan and externally readable credential warnings, and continues to accept read-only mounted credentials.
5. **Keep raw passwords only in redacting, zeroizing storage.** Extend `secret::Redacted` with zeroization and extract one password validator from `Login::read_password`. Keep original bounded file/stdin bytes for copying, and decode once for the connection, stripping one LF or CRLF. The CLI's masked input is transferred as owned zeroizing text and follows the same validation. Carry login without a password as true username-only authentication via the pinned clients' `set_username` APIs in `broker/v4.rs` and `v5.rs`. Setup-owned JSON, staging and renderer buffers must be covered as well. The guarantees end at third-party and OS buffers as stated in the spec.
6. **Separate live state from history.** Remove `profiles.origin`, its comparison in `store/runs.rs`, `mqtt.profile.origin_changed` and the archive tests that expected refusal. Keep profile rows, generation counters and foreign keys, and use the name for re-added and relocated brokers. Edit `0001_history.sql` directly. The finalized spec identifies the archive as unreleased, and this checkout has no MQTT release tag. An initial startup or live transition opens one disabled gap for disabled/removed names and a startup gap for new or replaced enabled sessions. Close existing superseded open gaps at the transition boundary. History and gaps use archived IDs while live connections and watches use the configured registry. Older config without `enabled` keeps collecting.
7. **Use one v2 local registry and one mutation ledger.** In `wire.rs`, replace the universal CLI/MCP names with explicit optional exposure and an execution class (query, mutation) per operation. Add local-library operations `config_identity` and `reload`, with only reload exposed as a daemon CLI command. Leave `ConfigIdentityQuery {}` and `ReloadQuery {}` pathless. Reload compares against an expected identity supplied as an opaque daemon-issued binding in the v2 frame's reload-only metadata; derive the binding from a length-delimited pair of normalized canonical native paths with `biscuit_hash::blake3_hash_bytes`. Send only the digest in the reload request. Keep the binding stable across a restart at the same target and base. For `mqttd reload` acquire it by querying the addressed daemon, so a manual runtime move can be addressed at its old endpoint. Recheck binding before snapshot application and make hand-edited runtime changes restart-only. `RequestFrame::new` defaults to `library`; CLI/MCP send their explicit `RequestOrigin`. Reject v1 before strict v2 field decoding, recover a valid request ID in the refusal, and surface `mqtt.daemon.incompatible` in both directions before a mutating request is sent to an old daemon. Add a read-only v2 identity/version preflight before IPC mutations, and preserve a daemon's valid typed refusal instead of converting it to an unknown publish. Existing `Client::live` uses an empty transport frame, so liveness alone cannot establish compatibility.
8. **Remove token authority with its callers.** Delete `Config::control_tokens`, `control/{authorize,policy}.rs`, `ControlToken`, principals, token-only violations/warnings/errors, and `CapabilitySet` reporting. Move any useful mutation/action or outgoing target types to the surviving control/wire modules. Replace `RequestFrame::with_token`, `Handle::status_as`, `engine/control.rs::Handle::control`, daemon `Session::dispatch`, CLI `Plan::AskAs`/`Caller::send`, and MCP `Server::granted`/`send` together. Preserve broker policy failures, validation, bounded mutation concurrency and at-most-once behavior. Use the same ledger primary key for all mutations, role-free receipt lookup, typed operation and origin, nullable profile for reload, and no payload or credentials. Preserve existing profile receipt outcomes and return a distinct reload receipt shape through `Status.receipt` as an explicitly tagged enum using `kind = \"profile\" | \"reload\"`. Store compact typed reload details and outcome in the ledger for lookup. Pending on restart becomes unknown, with no replay. Remove grant-only denial variants and keep operational refusal outcomes.
9. **Apply one serialized transition.** Introduce `engine/reload.rs` to own the applied snapshot and coordinate reload/session changes. `Shared.profiles` becomes a name-keyed registry of `Arc<ProfileState>`; `Queue`, `Writer` and `Supervisor` use session-owned lane keys that are never reused before retirement and a writer drain barrier. Carry the profile ID and generation through queued work, losses and completions so lane reuse cannot misattribute work. Keep dynamic queues bounded by the existing configured global budgets and release retired lanes. Maintain session tasks under engine shutdown ownership. Compare validated credential and TLS contents held in redacting ownership, using the exact snapshot used to construct `Target`, not a second read. Compare config by name, with subscription order normalized by filter and profile order/comment ignored for application. Use current configured order for list presentation when applying a changed snapshot. Keep original source bytes and resolved credential revision of the last applied snapshot for persistent single-profile changes. A successful semantically unchanged reload also refreshes that baseline, so a comment-only edit can be acknowledged before a persistent session request. Check both under the lock before any write, including on an already enabled/disabled request. Accepted duplicate-state connect nudges only a waiting session. Use the existing database generation allocator, no resetting on replacement. `engine/mod.rs::start_with` currently fixes queue lanes and supervisor count at startup, and `ingest.rs::Writer` is already the sole mutating archive owner.
10. **Make application and collection status separate.** Return sorted added/changed/removed/unchanged name lists and a sorted restart-setting list in `ReloadResult`, with application `applied` or `restart_required`. Setup returns `SetupResult { affected, file_changed, application }` inside the normal envelope, using the four snake_case values in the spec. Preserve those fields and the reload ID in typed saved-edit failure detail. No-op or cancelled picker returns an empty affected list and `file_changed = false`, with observed `applied` or `stopped` and no reload. Readiness adds `idle` and `profiles_ready`, requires one enabled profile and every enabled profile ready plus writable storage, and shows disabled without counting it as an unhealthy connection. A persistent session change returns the existing receipt command shape, with `session_requested` after enable/retry and `disconnected` after retirement. `model.rs::Status` and `Handle::status` currently mix capability and readiness and use vacuously true `all`; `daemon/src/health.rs::check` already consumes status.
11. **Freeze the CLI actions and prompt rules.** Add global `--config FILE` for setup and stopped-status advice, and choose actions in `cli/src/args.rs` with one exclusive group. Keep `disconnect --profile` and `connect --profile` as v2 daemon mutations and preserve their existing endpoint precedence. Put setup in `cli/src/setup/`, independent of the ordinary request execution in `execute.rs`. A picker with no profiles enters add only in terminal mode. Data output, non-TTY stdin or stdout, and `--password-stdin` disable all prompts and service installation. Classify incomplete inputs as exit 2 with empty stdout, and use the existing single envelope and no stderr for operations in data modes. Use `--ca-file` and `--protocol` for add/edit, with no interactive client-cert fields. Require `--yes` for scripted removal and reject it on other actions, and require a setting-bearing flag for scripted edit. Preserve omitted fields and QoS by exact filter equality. A same-username edit with no password source keeps the old reference, and a changed username with no password source clears it. A blank interactive edit password keeps the old password for the same user and means username-only for a new user. On `--no-login` and on address change clear old plaintext consent before evaluating new consent. Require explicit consent before an authenticated plain trial or offline save. Persist the canonical URL as `plaintext_url` beside `allow_plaintext = true` for setup-managed consent. Validate the pair in `Document::login` and clear it together. A hand-maintained stanza with an explicit legacy `allow_plaintext = true` and no binding continues to be accepted as manual consent. Adding a binding makes a changed URL without refreshed consent invalid, including during reload. A changed address on a different broker gets a new-name advisory. Default the first blank filter entry to `#`, use a blank subsequent entry to finish, and preserve literal spaces/commas. Display the same-user publish warning before the first save, as a human note or structured warning. Use `ChooseManyState::with_initial_selection` with profile IDs and show name, address and sanitized live state. `output/not_running.rs::explain` already formats differentiated advice and gains the selected file and enabled states.
12. **Version the helper independently.** Add a hidden `mqttd probe --version` capability handshake returning the fixed probe protocol version 1, and `mqttd probe` for one request. Share request/reply types and codecs in engine-free `observed_mqtt::probe`; put the broker trial in `broker/probe.rs` behind `engine`. Resolve one absolute executable per setup flow via a shared helper locator, sibling first then the first regular executable found in absolute PATH entries outside the launch directory, ignoring empty/relative entries. A selected helper that fails compatibility ends setup. Launch it directly with bounded, piped stdin/stdout, suppressed stderr and no additional secret environment. Reuse a verified executable selection for the service handoff, and check local IPC v2 independently. Use EOF-delimited single JSON values bounded to 1 MiB in each direction. Decode the password-bearing request directly into strict typed structs with `deny_unknown_fields` and `strict::present`, including nested fields, and check deserializer EOF. Avoid a generic JSON value containing the password. Enforce a 10-second deadline including spawn exchange/DNS/subscriptions, and explicit kill and reap on timeout/cancellation. Give the child network operation nine seconds from request receipt to leave time to deliver a typed timeout within the ten-second parent deadline. A real broker timeout is a typed trial reply emitted before the parent deadline. No reply, malformed output, or wrong version is `mqtt.setup.probe_failed` and never eligible for offline save.
13. **Make the transport fallback depend on recorded stage.** The pinned MQTT v4/v5 event loops expose `set_socket_connector`, but their `ConnectFailure` stage is private. Prepare a single probe transport with Tokio and the same `Target` TLS config, verified SNI and collector WS URI/subprotocol rules. Feed that already established stream once through the clients' TCP socket-connector override, with `rumqttc-core-next`'s matching `WsAdapter` for WS and WSS. Reuse their MQTT CONNECT/SUBSCRIBE and grant decoders, set clean session/clean start with expiry zero, and end on the first outcome without polling into reconnect. Capture a definitive connect refusal at the TCP call, classify rustls `InvalidMessage::InvalidContentType` as definite non-TLS only when the initial response contains a syntactically valid HTTP/1.0 or HTTP/1.1 status line, and keep other TLS errors terminal for downgrade. Protocol fallback after a pre-CONNACK close requires a successfully established transport and a sent CONNECT. A specific unsupported-version CONNACK also qualifies. Timeout never selects a weaker transport or alternate protocol. With automatic addresses, try TLS/8883 or the explicit port first, then only the allowed anonymous plain/1883 or explicit-port trial. Bare IPv6 is parsed as an IP and bracketed for URL construction. Explicit URLs and TLS-file candidates never downgrade. When a bare address has a saved/supplied login, use it on TLS, but clear credentials for the first plain fallback trial and require consent before adding them back. Preserve username-only flags, collector trust and packet limits. Generate stable client IDs with the first eight lowercase hex characters of a UUID v4, checking uniqueness against configured IDs and regenerating on collision. Use `observed-mqtt-trial-<32 lowercase UUID hex digits>` for each attempt and also exclude the candidate and configured IDs.
14. **Fix retry and override outcomes.** Offer a corrected login for v4 bad credentials/not authorized, v5 0x86/0x87, and anonymous subscription rejection. Declining login after subscription rejection can proceed to explicit save-anyway. Declining after a refused CONNECT cannot save it. A valid CONNACK plus rejected filters allows save-anyway with the proved URL/protocol. DNS/connection failure or timeout without CONNACK requires a full explicit URL and a known explicit or retained protocol. Never override invalid settings, helper failure, unverified certificates, a rejected login, or a non-authentication MQTT CONNECT rejection. After an operational failure interactive add/edit may correct inputs; non-interactive ends with exit 1 unless the explicit permitted override applies. Match SUBACK entries and packet ID/cardinality to input filters, return only ordered grants/reason codes, and show affected filter text only in escaped interactive review. Accepted subscriptions convey acceptance only. Ready is determined by the daemon.
15. **Choose native per-user manager APIs once.** Add `daemon/src/service/` with one transport-neutral `ServiceState` (unavailable, absent, stopped, running), mockable manager invocation and bounded startup. Use `observed-mqtt.service` in the systemd user config directory (`systemctl --user`), `com.rusty-biscuit.observed-mqtt` in `~/Library/LaunchAgents` with `launchctl` in `gui/<uid>`, and a per-user SID-scoped Windows Task Scheduler definition via registered XML and `schtasks.exe` with interactive-token principal, least privilege, hidden task, no execution time limit, and a single instance. Give Windows a sibling `mqttd-service.exe` with the GUI subsystem that calls the daemon’s shared run entry point, so the task action never opens a console. Build the sibling through the existing daemon Cargo package and its all-bin install recipe. On other hosts the companion entry reports that the task launcher is Windows-only. Have the Windows definition use its absolute path and expose the managed-run marker in local identity results only. Check Linux user bus availability, covering WSL2 without systemd, using the real manager response. Set the systemd unit’s `Restart=on-failure` and login target, and the launch agent’s `RunAtLoad`. `sniff::services` offers discovery, no registration API. Use fixed platform executables resolved through trusted system paths, argv or structured XML/plist, and no shell interpolation. Use a portable managed marker and validate registered executable, config, principal and arguments before start/stop/remove. Record absolute selected config/executable and resolved default data/runtime directories in the definition. Pass those default paths via hidden `mqttd run --default-data-dir` and `--default-runtime-dir` arguments, using a shared startup location value threaded through config load/reload. Explicit TOML directories retain precedence. This preserves XDG/application data defaults on every manager without changing process-global environment. Use the selected config parent as the launch directory. Preserve login startup on stop (systemd stop, launchd bootout without disable, a graceful stop event for the Scheduler task), and roll back only registration created by the current attempt when registration itself fails. Retain an installed definition after a startup failure for recovery. On Windows, use a private per-runtime named stop event with the existing SID security descriptor and a lifecycle wait that enters ordinary daemon shutdown. The service asks only the registered daemon to stop after checking identity, its managed-run marker, and that the task is running, then waits for task exit. Check the selected endpoint for any daemon before starting, verify v2 identity and liveness within 10 seconds, and treat an offline broker as live. Offer install/start only after first interactive add to an empty config and only when inspection supports that action. A declined/unavailable offer is a successful saved/stopped result with runnable advice. An accepted offer that fails startup exits 1 with saved details. Never alter lingering.
16. **Require MCP form support on the negotiated protocol.** Keep rmcp 3.17.0 and enable `elicitation`. Preserve reading across supported versions. `rmcp::service::server::Peer::elicit_with_timeout` rejects server-to-client requests on protocol 2026-07-28 and later. Treat those sessions as lacking this kind of form support, even when the peer advertises form capability. Use the negotiated version plus `supported_elicitation_modes()` in list and call. Keep initialization instructions generic. Send `ElicitRequestParams::FormElicitationParams` through `Peer::create_elicitation_with_timeout` with a two-minute deadline and one required boolean property. An accept action with exactly `{ "approved": true }` is the sole affirmative case. Escape all display fields, keep the full target, and show at most 256 decoded payload bytes (UTF-8 text cut at a character boundary or base64 for binary), total decoded bytes and an explicit truncation indicator. Validate each stdio JSON-RPC line for duplicate object keys before rmcp consumes it, using the shared strict JSON visitor through a library validation entry point. Reject malformed lines with no tool dispatch and treat a malformed form response as denial, closing the session when correlation is unavailable. Bind the immutable validated request and generated daemon request ID to the in-flight MCP call ID, then check cancellation and stdin hangup before sending. Map denial, closure, timeout, malformed answers and unsupported direct mutations to `mqtt.mcp.approval_failed` with typed reasons. Dispatch the approved mutation exactly once without applying the preapproval cancellation window to daemon work. `mcp/src/server.rs::Input` already detects hangup and `Request::validate` already checks payload and retained topic confirmation.
17. **Use typed, sanitized failure details.** Reserve `mqtt.config.stale_edit`, `mqtt.daemon.config_mismatch`, `mqtt.setup.probe_failed`, `mqtt.setup.broker_rejected`, `mqtt.setup.apply_failed`, `mqtt.daemon.restart_required`, `mqtt.service.failed` and `mqtt.mcp.approval_failed` for their named boundaries. Reuse existing invalid-config, path, incompatibility, busy, storage and watch errors where the same contract applies. Diagnostic detail holds bounded reason/stage enums, field and location, safe profile IDs, counts, request ID and saved state as applicable. Emit no payload, password, topic, certificate data, raw child output, or manager log text in errors. Keep established intentional topic output, receipts, and approval forms out of logging. Update `error.rs`, frozen `lib/tests/l1/results.rs`, API/CLI schemas and relevant docs in the same phase as each change.
18. **Use acceptance tests without a planning spike.** The parser, client hooks, archive schema and rmcp API resolve the design choices. The spec fixes trial, service startup and approval deadlines and asks for no comparative benchmark. Use scripted loopback connections and an isolated real-manager smoke procedure for the required runtime evidence. No broader performance measurement is in scope.

### Input robustness matrix

Every invalid shape returns a located, sanitized typed error through the applicable public boundary, with no edit, launch, mutation, receipt or publish caused by the invalid input. For malformed stdout after the helper has launched, the outcome is a probe protocol error with no save or application. Locations are a path plus line/column for TOML syntax and a protocol field/index or parser position for JSON. Add tests in the phase that introduces the validator. Start each validator/loader with a passing real-format fixture, mutate one field at a time, cover the applicable shapes from the task, and give every additional field sharing a validator a passing control and one failing wiring case.

- **TOML** uses `Config::load` and the same candidate validator for writes. Use `lib/tests/l1/config_loading.rs` and the deployed example as controls. Cover the version, directories, storage/limits, profile and subscription arrays, profile flags, IDs, URL/protocol, login and TLS fields with the existing bounded integer, path, string, enum, boolean, collection and nested-table validators. Omitting directories, storage/limits and their optional fields uses existing defaults. Omitting `enabled` enables, omitting `allow_plaintext` denies, omitting `plaintext_url` permits the documented legacy manual consent, and omitting login/TLS file fields leaves the corresponding option absent subject to existing paired-field requirements. `profiles = []` is explicitly valid, while missing `profiles` and empty subscriptions fail. An empty storage/limits table applies defaults. Test duplicate keys, trailing garbage, legal array-of-tables and comments, TOML empty arrays, and rejection of JSON-style null syntax at the loader, since TOML has no null. Cover `[control]` as an unknown key. Route the control and two changed shapes through `mqttd check` (malformed TOML and wrong `enabled` type), checking location and no side effects.
- **Strict JSON** shares `strict::parse` for v2 local frames, probe replies and MCP line validation. The secret-bearing typed probe request uses the direct serde JSON path specified in Rule 12, with one separate loader control for duplicate fields, trailing bytes and invalid syntax. Test duplicate keys (including nested), trailing/invalid content, and rejection of comments/trailing commas once through a public decoder. Use a valid frame and probe exchange as controls. Cover present/absent on origin and reload binding, required version/ID/operation/arguments, probe transport/protocol/client ID/filter list, TLS paths/login/password, response stage and reason, and ordered grants. Frame origin absence means library for an in-code constructor only; encoded v2 frames require origin. Probe optional login, password and TLS path fields may be absent; explicit null is invalid. An empty arguments object is valid for identity and reload and an empty grant list is valid only for a reply without a SUBACK. Validate list element shape, cardinality and empty/nonempty rules together with positions. Exercise a v1 frame, unknown fields and mismatched probe cardinality through the relevant public exchange. Spawn one helper control and failures for malformed request and reply, asserting no broker trial for the invalid request and no save for the invalid reply.
- **Manager definition reads** use the native platform's inspection format. Test one real-format captured fixture per system through the public service-state/management result. For Linux parse `systemctl show` properties and validate the owned unit from the registered fragment; for macOS read managed plist via `plist` and use the qualified `launchctl print` result for state; for Windows decode `schtasks /Query /XML` as UTF-16 XML using `roxmltree` and derive running state from the Task Scheduler API's numeric task state. Required definition fields are marker, executable, config and args, plus principal or domain as applicable. Treat the explicit native absent and unavailable results as states. Cover mixed/wholly invalid argument lists, duplicate required properties/elements, invalid trailing content, native quoting/escaping, and foreign definitions. XML/plist readers must reject repeated load-bearing keys or elements and extra root content. Required saved default directory arguments are nonempty and absolute. Use injectable native command runners for the matrix, plus one process control and invalid registration fixture for CLI wiring.
- **MCP approval data** uses rmcp's JSON-RPC transport and the single boolean form validator. Test through tool results and observed IPC calls. Missing/null/wrong/false approval, malformed content and unknown fields deny. An exact approved object in an accepted form permits one dispatch. Cover malformed JSON-RPC transport behavior once at the process boundary, and assert no dispatch as the host closes. Test lack of feature negotiation separately from shape handling.

Before closing the matrix, search the changed validators for load-bearing `#[serde(default)]`, bare optional JSON fields that collapse null and absence, `filter_map` with `as_str`, `unwrap_or_default()`, and `.ok()` on parses. Verify each use against the stated outcomes. For a review finding on a matrix cell, document the other outcomes on both its validator and shape axes.

### Wave 1

- [x] Configuration Editor
  - Implement Rules 1–5 in the library and daemon check path. Keep the existing authority wiring buildable while adding the editor and flags. Implement TOML-preserving changes using `toml_edit::DocumentMut` from the workspace's 0.25 line. Initialize only on missing-file add, replace `profiles = []` with an array of tables on add and vice versa on final removal. Preserve unrelated tables, comments, and key order.
  - Test checked candidate bytes and referenced files before replacement, no-clobber create, native ownership/DACL, external file preservation, aliases, unsafe/stale/read-only inputs, injected before/after commit faults, two competing edits, orphan counts and same-byte copies with LF/CRLF. Maintain setup-specific helper APIs outside the engine feature. Delay deletion until the caller provides its application result.

- [x] Masked Input
  - Add a boolean `TextInputState::with_masked(bool)` builder and an owned, redacting `run_masked_text_input` entry point in `biscuit-tui/lib/src/components/text_input.rs`, reusing the standalone terminal lifecycle. Use an editable zeroizing buffer for masked mode because the existing `tui_input::Input` buffer and the `StandaloneState::value` string clone do not guarantee scrubbing. Render bullets directly, derive cursor offset from the mask width, and keep normal rendering unchanged. Read no initial password into the widget. Disable paste/clipboard export, value history, value-bearing accessibility text, and Debug serialization for masked values.
  - Exercise Unicode editing, cursor movement, submission and cancellation, and scan rendered frames and debug representations for the marker secret. Run the biscuit-tui focused slice and its existing terminal harness headless.

- [x] Trial Contract
  - Build the shared strict probe types/codec, helper resolver and supervised process exchange from Rule 12 in `observed-mqtt/lib/src/probe.rs` and `helper.rs`. Include protocol handshake and structured replies with cardinality validation. Implement this task against a stubbed helper, with no dependency on the real broker adapter.
  - Prove scanner rejection of launch-directory/PATH aliases and wrong helpers, timeout/kill/reap, bounded malformed replies, complete redaction and absence of marker values in argv or environment. Guard against a child filling stdout before reading stdin by supervising both pipes concurrently. Return no broker-offline outcome for helper failures.

### Phase 1 checkpoint

- [x] Foundation Check
  - Run focused `just test-slice` for config, probe and masked-input tests in their areas. Confirm front-end dependency separation, lockfile integration, and runnable public APIs for the next phases. Register new tests in each area's existing consolidated nextest binary.

## Phase 2 — Local contract and dynamic collection

- [x] Local Protocol
  - Land v2, the explicit registry, typed identity/reload shapes and origin across library, daemon, CLI and MCP per Rules 7–8 and 17. Replace token-first handling with same-user IPC and preserve exact retained-topic confirmation, payload bounds and publish deadlines. For the phase's intermediate builds keep MCP reads only until the form implementation lands. Remove token fixtures and rewrite only the shared expectations whose contract changed. Use `daemon/src/server.rs::Session` to route admin requests outside query timeouts and use a bounded, owned mutation task after acceptance. Check mixed versions and administrative exclusions.
  - Update `model.rs`, SQL and `control/receipt.rs` together. Record reload/session/publish intent through `ingest.rs::Writer::audit` before mutation, and record outcome before returning completion. Handle duplicate IDs across all kinds. Remove origin-change enforcement from startup and archive reads. Keep real/container tests building without old tokens and ensure empty config can open an archive and answer status.

- [x] Dynamic Sessions
  - Implement `engine/reload.rs`, dynamic registry and queue lifecycle per Rules 6 and 9. Plan replacements from a complete prepared snapshot before retirement. Route identity/version/expected snapshot checks through the daemon's startup-selected path. Acquire the edit lock for coherent config and referenced file reads, then serialize transition execution in the engine. For a single-profile change, hold the edit lock across stale check and commit, read the committed candidate for the shared transition, and release before waiting on the network. The application coordinator owns every applying operation through completion.
  - Gate retirement to stop new admissions, drain accepted ingestion and pending publish results on the old generation, drop/record undeliverable work, and wake affected watches immediately on coverage loss with `mqtt.watch.uncovered`. Commit profile registrations, coverage closures and transition gaps together via the writer, then publish the new live registry and start replacements. Keep unchanged profiles' sessions/feeds/queues. Use existing storage failure signaling to stop the daemon upon any transition write failure. Preserve historical lookup after removal and startup across re-add/change of address.
  - Wire `mqttd reload --runtime-dir` and typed administration methods on `Client` and `Handle`. Update `mqttd health`, status and connections per Rule 10, including auth-edit advice and idle semantics. Expose total ready count separately from liveness.

- [x] Transition Verification
  - Extend `lib/tests/l1-engine/{lifecycle,watching,control,archive,ingestion}.rs` and daemon process tests for A7, A12–A14 and the v2 parts of A16. Count connections for two brokers, rotate credentials and trust files at the same paths, check stale/unapplied and read-only config, repeat a reload, and verify restart-only changes apply none. Drive retirement while a watch, publish and ingestion batch are pending. Assert receipt lookup, gap boundaries, duplicates, unknown recovery, no generation crossing and clean shutdown.
  - Run `just test` and `just deps-check` in observed-mqtt. A daemon with an explicit empty config is live and idle, and the unchanged CLI history calls still pass parity.

## Phase 3 — Broker validation, user services, and MCP approval

### Wave 2

- [x] Broker Trial
  - Implement Rule 13 in broker adapters and `daemon/src/probe.rs` with a hidden command. Share runtime TLS/WS/credential rules and packet decoders. Prepare runtime targets from checked credential bytes without rereading them. Keep the trial free of Store, engine supervisor, logging, automatic reconnect and publishes. Use the stage-aware connector for all four URL schemes and ordered SUBACK grants. Add the correct `set_username` path to both runtime and trial, and pin the matching `rumqttc-core-next` feature and Tokio/WS features needed privately by the engine.
  - Extend `lib/tests/common/broker.rs` and daemon L1 tests for both MQTT versions, username-only flags, CONNECT auth/version refusals, close before CONNACK, per-slot denial, silence, expired trial session and no downgrade on failed TLS verification. Include IP literals, WS paths, malformed reply, deadline, and cancellation. Keep protocol policy tests that orchestrate multiple trials for Phase 4.

- [x] User Services
  - Implement Rule 15 in `daemon/src/service/`, with a typed helper submode for the CLI and human output for `mqttd service install|uninstall|start|stop|status`. Use `--config FILE` on install, discover the registered target for other actions, and return structured service status to setup. Validate file identity and liveness against the configured endpoint. Serialize cooperating service actions with a per-user owner-only lock.
  - Test definitions with paths containing spaces, Unicode and manager metacharacters, unavailable WSL managers, repeat actions, stopped status, foreign definitions, target mismatch, already-running foreground daemon, failed registration/start, and per-platform logs guidance. Use fake commands and isolated home/config/data on all automated tests. macOS uses quoted plist arguments via the `plist` crate and Windows uses the existing Windows bindings (enable Task Scheduler support), XML with faithful Windows argument quoting, and `CREATE_NO_WINDOW` on manager subprocesses.

- [x] MCP Approval
  - Implement Rule 16 in `mcp/src/{main,server,tools,results}.rs` and new `approval.rs`. Remove token startup lookup. Opt in only through `--allow-control`. Run the phase's pre-send validation and form guard before constructing the daemon client request. Keep administrative operations out of MCP, including direct calls with hidden names, and preserve read parity.
  - Extend `mcp/tests/l1/{control,tools,protocol,separation}.rs` for A9, A15, A16. Run an actual rmcp client with and without legacy form support, URL-only capability, and a new-protocol session. Cover denial, cancellation, hangup, malformed/negative answers, concurrent forms, paused-clock two-minute expiry, binary/truncated previews, retained labels, exact untruncated target and one approved request. Inspect fake daemon requests and receipts to prove absence on failure.

### Phase 3 checkpoint

- [x] Backend Check
  - Integrate the two independent `mqttd` subcommands in `daemon/src/main.rs` through the phase owner and update the lockfile once. Run focused daemon, engine and MCP tests, then run `just test` across observed-mqtt. Confirm `mqttd probe` can run without configuration/archive and `mqtt-mcp` runs without the engine.

## Phase 4 — CLI setup and workflow acceptance

- [x] Setup Flow
  - Implement Rule 11 parsing and setup paths using `biscuit-tui` and the terminal renderables used by `cli/src/output`. Route JSON/YAML and other data formats through the existing printer/envelope machinery. Use `cli/schemas/` for a distinct setup output schema while retaining the existing single-profile receipt schema. Provide matching help and generated completions.
  - Resolve setup endpoint from selected config, or normal location defaults for missing config. Compare explicit and environment runtime overrides individually with the selected effective directory before allowing a write. Query local identity before opening the editor transaction. Proceed offline only on typed `NotRunning`. Use the preflight identity binding again on reload and report any race as saved-but-unapplied. A stopped daemon after an online save has an unconfirmed application and retains the old secret. A service that returns with the same identity can accept idempotent reload.
  - Implement Rules 12–14 as a deterministic trial flow. Validate name, limit, URL, filters, protocol/CA/login arguments and retained settings before starting the helper. Use explicit early exits for usage errors, rejected credentials and certificate errors. Keep prompts editable after recoverable interactive failures, default save-anyway and plaintext confirmation to no, and require the source and target checks before writing. Once committed, display the saved state and request ID even on cancellation or lost reply. Only a pre-save cancellation discards stages.
  - Wire first-add service offers through `mqttd`'s typed service interface. With no installation/manager, show applicable foreground instructions. Installed but stopped shows a start offer. Keep status and query readiness separate from local startup. `mqtt status` uses selected config for the typed not-running state and command, including safe platform-specific shell argument quoting, invalid-config guidance, and a suggestion to enable a profile when all are disabled.

- [x] Workflow Tests
  - Extend `cli/tests/l1/{process,failures,control,interruption,schemas,parity}.rs` with scripted add/edit/remove, probe and save failure classification, data-mode cleanliness, no-op selection, config/runtime mismatch, refusal/timeout matrices, and credential scans for A2–A6 and A11. Do not rely on line or timing sleeps to distinguish silence from refusal. Test online and stopped save results, restart-required exit 1, and the request ID after a lost reply.
  - Add a headless `cli/tests/level2/level2_setup.rs` for A1 and A8 using the existing tmux pane fixture, a scripted broker, simulated service manager and real temporary mqttd/archive. Start from no file, fill the prompts, assert masked output, reply to the offer, deliver a broker message and read it with `mqtt history`. Toggle all profiles off and back on across a daemon restart, exercise Escape and unchanged selection, and check no focus is taken or real user services touched. Register the new module in the consolidated L2 binary.
  - Run `just test`, `just test-l2` and `just lint` in observed-mqtt and biscuit-tui. Check the new result/error schema with the existing CLI schema tests, and exercise the removed control flags in CLI, MCP and deployed example.

## Phase 5 — Documentation and final evidence

### Wave 3

- [x] Documentation Update
  - Bring the observed-mqtt package READMEs and `docs/{configuration,collection,history,control,security,daemon,cli,mcp,deployment,testing,dependencies}.md` up to date. Add the setup, reload and MCP approval flows as Mermaid where they clarify state changes. Add explicit examples for selected-file and stopped-status advice, consent scope, username-only auth, unsupported form transports, and the broker-side limit on local user and shell-agent permissions. Keep spec decisions intact. Record any implementation departures with evidence in the implementation log and the resulting behavior in the current topic docs.
  - Update deploy examples, Compose/real-test usage and the root dependency list. Remove obsolete grant-only deployment guidance and make the subscriber-only recommendation clear. Update `.claude/skills/{observed-mqtt,biscuit-tui}/SKILL.md`, biscuit-tui component docs and observed-mqtt's `docs/use-skills/use-mqtt/`. Publish the caller skill with `just publish-skills` from observed-mqtt and check the published commands and absence of token syntax. Refresh the fixtures and snapshots when documentation samples compile or are asserted by tests.

- [x] Platform Evidence
  - Use the repo OS skill and configured Linux, macOS, Windows and WSL routes for matching evidence. Use `just cross-check <package> --os windows` and `--os wsl` for the affected packages. Use the macOS host's own package-area recipes on the exact source, with the configured host route since cross-check has no macOS recipe. Keep archived fixture and executable resolution through `biscuit_test_harness::manifest_dir!()` and `bin_exe!()`. Run generated service-definition and private file/unsafe-parent tests on matched OSes. Exercise both WSL2 manager responses with simulated fixtures and capture native fallback where the rig has no user manager.
  - Supply the A10 real-manager acceptance procedure for disposable user accounts after implementation. On Linux and WSL2 with systemd, macOS, and native Windows, direct the procedure at a temporary config (`version = 1` and `profiles = []`). Run `mqttd service status` (absent), `mqttd service install --config FILE` (running), repeat install (same definition and live PID), `mqttd service stop` (stopped, login startup retained), `mqttd service start` (running), then `mqttd service uninstall` (absent, config and data still present). On unmanaged WSL2, verify `mqttd service status` reports unavailable and gives `mqttd run --config FILE`. The non-interactive phases use isolated definition and simulated-manager evidence because the spec forbids tests that alter the user’s services. List the manual acceptance evidence for post-implementation review.

### Phase 5 checkpoint

- [x] Final Verification
  - Rerun any affected recipe after changes to shared fixtures or shipped text, reuse matching passing evidence, and perform `git diff --check`. Run the existing container verification via `just test-real` on a disposable configured engine and distinguish a skipped container suite from a pass. Include the A1–A16 coverage map with test names/results and platform/manager evidence, plus the actual decisions visible to the user (prompts, status, service fallback and MCP approval wording) for review after the phase. Leave the feature in its active directory.