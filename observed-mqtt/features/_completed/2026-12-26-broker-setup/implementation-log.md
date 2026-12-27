---
kind: log
spec: observed-mqtt/features/2026-12-26-broker-setup/spec.md
plan: observed-mqtt/features/2026-12-26-broker-setup/plan.md
implemented-by: claude/opus
started-phase: 1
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
decisions-for-review:
    - |-
        **A group that belongs to one user does not count as "other users".** The plan says to
        refuse files and directories that other users can write to. On many Linux systems every
        new file can be written by a group that has the same number as the user and only that
        user as a member. The editor accepts such a group.

        - Alternative: refuse any group access. Simpler and stricter, but setup would then fail on
          an ordinary Debian or Ubuntu account until the user changes the permissions.
        - Risk: if an administrator added another person to that group, that person can change the
          configuration. The password directory is not affected; it admits the owner alone.
        - To undo: one function in `private_dir.rs` and one paragraph of `configuration.md`.
    - |-
        **An unsafe location is refused, with no way to override it.** Following the plan, an edit
        stops when another account could rename a directory above the configuration. This happened
        in practice: on the Windows test machine a sandbox tool lets its own accounts change the
        temporary directory, so a configuration there cannot be edited.

        - Alternative: warn and continue. Friendlier, but a password could then be written to a
          place that another account controls.
        - To undo: the check of the parent directories in `private_dir.rs`, and its tests.
    - |-
        **Setup refuses to add a password when `secrets/.gitignore` exists without a `*` line.** The
        plan says to create that file before the first password, and not what to do when someone
        changed it. The error names the file and the missing line.

        - Alternative: add the line silently, which changes a file that the user edited on purpose.
        - Alternative: ignore it, which risks committing passwords.
        - To undo: one check in `secrets.rs`, one error reason, and one test.
    - |-
        **A masked text field returns an empty string from its ordinary `value()` method.** The plan
        asks for a separate function that returns the secret, which exists. For the ordinary
        method the choice was open.

        - Alternative: return the secret there too. Forms would need no change, but any code that
          prints or stores the value of a field would leak it, and the copy is never cleared from
          memory.
        - To undo: one line and one test, but callers could by then rely on it.
    - |-
        **`mqttd check` judges a password file only by its own permissions.** It warns when the
        permissions let other users read the file, even if a private directory above it makes that
        impossible. The result is a warning too many now and then, never one too few. The exit
        code stays 0.

        - Alternative: evaluate every parent directory. More exact, but much more code, and still
          not certain on network drives.
        - To undo: `others_can_read` in `private_dir.rs`.
    - |-
        **Paths are compared after the operating system resolved them, without the type that the
        plan names.** The plan asks for `PathIdentity::to_path_buf`, which does not exist. The
        resolved paths already have one spelling per place, so the extra type would add nothing.
        The next phase derives an identifier from these paths, so it is affected.

        - Alternative: add the missing method to `biscuit-file`. A change to another package for no
          difference in behavior.
        - To undo: the two accessors `EditSnapshot::target()` and `base()`.
    - |-
        **Switching a broker off or on edits the configuration file, so it is refused where that file
        is read-only.** This includes the container, which gets its configuration that way. There,
        edit the file on the host and run `mqttd reload`. The documentation shows both.

        - Alternative: keep a second, temporary "disconnected" state in memory, as before. It would
          work in the container, but would be forgotten at the next start and could contradict the file.
        - To undo: a separate flag per broker in the collector, and rules for which one wins.
    - |-
        **A disabled broker has its own state, `disabled`.** The previous `stopped` now appears only
        while the service shuts down.

        - Alternative: keep reporting `stopped`. No new value for scripts, but health checks could not
          tell "switched off on purpose" from "shutting down".
        - To undo: one value in the connection states, the output schema, and the pages about them.
    - |-
        **`mqttd reload` exits with 1 when the edit needs a restart.** The library reports the same
        case as an ordinary answer that says `restart_required`, as the plan asks. The lists in that
        answer describe what differs, not what was done; nothing is applied.

        - Alternative: exit with 0 and print a hint. A script would then believe that its edit is in use.
        - To undo: a few lines in the command.
    - |-
        **A session that cannot be ended within 15 seconds stops the service.** The plan says that a
        change must not be left half done, but gives no limit. The service manager then starts it
        again, and it reads the file anew. The loss is recorded as a gap.

        - Alternative: wait without a limit. One stuck broker would block every later change.
        - To undo: one constant, and the test that covers a failed change.
    - |-
        **A watch of a changed or removed broker always ends with an error, even if the new settings
        cover the same topics.** The caller starts it again and can continue without missing a message.

        - Alternative: move the watch to the new connection. More convenient, but it would hide the gap.
        - To undo: the step that ends the watches of a replaced session.
    - |-
        **Every request must say which program sent it (`cli`, `mcp`, or `library`), and receipts show
        it.** A request without it is refused. It is a note for people, not a permission.

        - Alternative: make it optional and record "unknown". More lenient, but a mistake would stay hidden.
        - To undo: one default in the request format.
    - |-
        **The output already recommends `mqtt connect --edit NAME`, a command that arrives in a later
        phase.** The plan asks for the advice now. The documentation marks the command as planned and
        says what to do until then.

        - Alternative: leave the advice out until the command exists. If this phase is ever released
          alone, do that.
        - To undo: two sentences in `results.rs`, and two recorded outputs.
    - |-
        **Changes no longer compete with queries for a place in the service.** Up to four changes run
        at a time, whatever the number of queries. Before, a busy service could refuse to disconnect a
        broker.

        - Alternative: one common limit. Simpler to explain, but queries could then block changes.
        - To undo: one line in `server.rs`.
    - |-
        **On Windows, the background service talks to the task scheduler directly.** The plan expected
        the command `schtasks.exe`, started without a window. That command prints in the user's language
        and damages some characters in paths, so its answers cannot be relied on.

        - Consequence: there is no such command to hide, so that part of the plan does not apply.
        - Alternative: the command, with its output guessed at. Less code that only Windows can check.
        - To undo: one file, `scheduler.rs`.
    - |-
        **Windows gets a second program, `mqttd-service`.** Windows opens a black window for `mqttd` at
        every login. The second program is the same service without a window. It is installed on every
        system, and on the others it only says that it is not needed.

        - Alternative: hide the window through a script. That often flashes a window all the same, and
          some companies block scripts.
        - To undo: remove the program and let the task start `mqttd`.
    - |-
        **On macOS and Windows, the service logs only problems.** Nothing there limits how large the file
        grows, and `mqttd` writes a line every minute. Linux keeps the full log, because its journal
        limits itself. On Windows, a log above 1 MiB starts over at the next start.

        - Alternative: log everything and delete old logs ourselves. More to build and to test.
        - To undo: one word per system.
    - |-
        **A service that somebody edited is no longer ours.** `mqttd` compares what is installed with
        exactly what it would write. If they differ, it changes nothing and says so, even for
        `uninstall`. On Windows, only the program, its arguments, and its rights are compared, because
        Windows rewrites the rest. On Linux, separate additions made with `systemctl edit` are allowed.

        - Alternative: look only for our mark in the file. Friendlier, but `uninstall` could then delete
          somebody's own work.
        - Consequence: after the first release, a changed template must still recognize the old one.
        - To undo: the `recognize` function of each system.
    - |-
        **On Linux, `mqttd` cannot be installed as a service from some folders.** The system refuses a
        program whose path has a quote, a backslash, `*`, `?`, or `[`. The command says so before it
        changes anything. The configuration file may have such a path.

        - Alternative: start `mqttd` through a shell. That would work, but hides the program from the system.
        - To undo: one check in `systemd.rs`.
    - |-
        **A start that fails leaves the service installed.** If `mqttd` does not answer within 10 seconds,
        the command fails, but the service stays, so that you can repair the cause and start it again.
        The spec does not say which. If a *new version* cannot be registered, the old one is started again.

        - Alternative: remove it again. Cleaner, but you would lose the place where its log is explained.
        - To undo: one call in `mod.rs`.
    - |-
        **Without permission to change things, the AI server does not know the four changing tools.** A
        call is answered like that of any unknown tool. With `--allow-control` in a program that cannot
        show a question, the call gets an error that explains this. The spec asks for a check in both
        cases, but not for these answers.

        - Alternative: explain it in both cases. Then an agent learns of tools that it cannot have.
        - To undo: one function in `tools.rs`.
    - |-
        **An answer that cannot be matched to a question ends the session.** While you are being asked to
        approve a change, the server cannot tell what a damaged line from the host was meant to say. It
        stops, and nothing is sent. Closing the connection right after a yes also counts as a no.

        - Alternative: ignore the line and wait for the two minutes to pass.
        - To undo: `input.rs`.
    - |-
        **The question shows at most 256 bytes of a message.** The spec asks for a limited preview and
        names no number. The size and a clear note always say when something is missing. The topic is
        never cut.

        - Alternative: more, at the risk that the topic scrolls out of view.
        - To undo: one number in `approval.rs`.
    - |-
        **No test checks a broker name that does not exist.** One of our test machines is in a network
        that answers every name, so the test reached a real broker there and tried a made-up login.

        - Consequence: what `mqttd` says about an unknown name is not tested.
        - Alternative: a replaceable name lookup only for tests.
        - To undo: one test in `probing.rs`.
    - |-
        **`mqtt --config FILE` also decides which service every other command asks.** Without `--runtime-dir` and
        `MQTT_RUNTIME_DIR`, the `runtime_dir` of that file is used. The spec asks for the option only for setup and
        for the advice about a stopped service.

        - Alternative: only `connect` and `status` know the option. Then `mqtt history --config FILE` is an error or asks another service.
        - To undo: `client` in `execute.rs`.
    - |-
        **A stopped service has its own plain message for people.** It starts with "mqttd is not running" and
        no longer shows the code `mqtt.daemon.unavailable`. Data formats keep the code.

        - Alternative: show both. The example in the spec has no code.
        - To undo: `explain` in `output/mod.rs`.
    - |-
        **Setup separates a broker that said no from one that could not be reached.** The first is
        `mqtt.setup.broker_rejected`, the second the existing `mqtt.broker.unavailable`. A saved change that is not known
        to be in use is `mqtt.setup.apply_failed`, or `mqtt.daemon.restart_required` if a restart is needed.

        - Alternative: one code for all of setup, which a script could not act on.
        - To undo: the codes in `error.rs`, both schema files, and the table in `docs/setup.md`.
    - |-
        **A script that gives a login is refused if only an unencrypted connection works.** It does not save the
        broker without the login, even if the broker would accept that.

        - Alternative: save it without the login. The script would then collect as somebody else than it asked for.
        - To undo: `accept` in `cli/src/setup/mod.rs`.
    - |-
        **Esc means success in the list of brokers and cancellation everywhere else.** In the list there is nothing to
        lose, so the exit code is 0. In a question about a broker it is 1, with `mqtt.request.canceled`. Refusing to remove a
        broker is also 0.

        - Alternative: 1 everywhere, so that leaving the list looks like an error.
        - To undo: `choose` and `remove` in `cli/src/setup/mod.rs`.
    - |-
        **Questions appear only with the normal terminal output.** With `--output plain`, `html`, or a data format,
        every answer has to be an option, even in a terminal.

        - Alternative: ask with every readable format, which mixes the questions into a saved result.
        - To undo: `is_interactive` in `cli/src/setup/mod.rs`.
    - |-
        **The tests of the command need a feature, `test-mqttd`.** It builds the real `mqttd` with a pretended service
        manager. `just test` and CI turn it on. A plain `cargo nextest run -p observed-mqtt-cli` runs only the unit tests.

        - Alternative: build it always. Then `mqtt` would depend on the collector, which `just deps-check` forbids.
        - To undo: `cli/Cargo.toml` and the `justfile`.
    - |-
        **After saving for a stopped service, setup asks once more whether one runs.** If a service started in that moment, it
        is told to use the change. The plan asks for one check.

        - Alternative: only the first check. A service that read the old file would go on with it unnoticed.
        - To undo: a few lines in `save` in `cli/src/setup/apply.rs`.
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

# Implementation Log for 2026-12-26-broker-setup (5 phases)

## Phase 1

Started from commit `22abb4c86`. The working tree already held unrelated edits
to `Cargo.lock`, `docs/kache-strategy.md`, and `scripts/*sweep*`; this phase
leaves them alone.

### Configuration editor

- `config_edit` (three files), `secrets.rs` and `tls.rs` are new; `config.rs`, `secret.rs`, and
  `private_dir.rs` were extended. `Config::load`, a save, and `mqttd check` use one decoder and
  one check of the credential files.
- `plaintext_url` records the address for which a login without encryption was accepted. It is
  optional for files written by hand.
- Faults are injected at three points inside `commit_with`: after the checks, after the new file
  is written under another name, and after the replacement.

### Masked input

- `BISCUIT_TUI_TRACE_KEYS` would have written every typed key to a log. Components now say whether
  they are sensitive, and the runner leaves their keys out.

### Trial contract

- `probe.rs` holds the messages, `helper.rs` finds and supervises the program. `mqttd probe` itself
  belongs to Phase 3. The tests use a small stand-in program, `observed-mqtt-fake-helper`, which
  is always built with the library's binaries and never installed.

### Defects found on the way

| Found by | Defect | Resolution |
| --- | --- | --- |
| New editor test | A file deleted during an edit was reported as unusable, not as stale | Compared before the permission checks |
| New editor test | The first broker added to `profiles = []` went below `[storage]` | Inserted where the list was |
| Probe matrix | serde_json appends a line and column to its messages, which hid the rule that was broken | Removed before classifying |
| Windows | The program that creates the lock file kept others from opening it, so they failed instead of waiting | Opened for sharing |
| Zero-profile test | `mqtt connections` failed with a cursor error without any profile (existed before) | Returns an empty page |
| macOS | `a_peer_that_is_not_the_expected_user_is_disconnected` asked who the peer of a closed connection was, which macOS cannot answer (existed before) | The test keeps the connection open |

### Departures from the plan

- `PathIdentity::to_path_buf` does not exist; the resolved paths are used directly.
- Rule 3 names a hard link for creating a new file on Unix. The editor uses `renameat2` or its
  equivalent without replacement, and a hard link only where that is not supported.

### Verification

| Scope | Result |
| --- | --- |
| `just test` in `observed-mqtt/`, Linux | 502 passed, 12 skipped (the container tests need an engine) |
| `just test-l2` in `observed-mqtt/` | 12 passed |
| `just test`, `just test-l2` in `biscuit-tui/` | 1025 and 19 passed |
| `just lint` in both areas, with `deps-check` | clean |
| Doc tests of `observed-mqtt` | 3 passed |
| `just check-tier-coverage observed-mqtt biscuit-tui` | nothing stranded. The run over all areas did not finish in 250 s and was not repeated |
| `cargo check --all-targets` of `claudine-cli` and `biscuit-icon-cli`, which use `biscuit-tui` | clean |
| Windows, `just cross-check` | 288 + 36 + 106 + 49 + 616 + 394 passed after three rounds for `observed-mqtt` |
| WSL2, `just cross-check` | 302 + 38 + 113 + 49 + 612 + 413 passed after two rounds |
| macOS, tests run directly in the synced clone | 1545 passed after two rounds |

The numbers per OS are in the order `observed-mqtt`, `-daemon`, `-cli`, `-mcp`, `biscuit-tui`,
`biscuit-tui-cli`. No test took five seconds or longer.

The last change to `ipc/unix.rs` (test only) ran on Linux and macOS, not again on WSL2. The change
to `private_dir.rs` for Windows is inside `cfg(windows)`.

`just cross-check --os macos` lost its connection twice without noticing, so the tests ran over a
connection with keep-alives. The WSL machine ran out of disk space; clearing the incremental build
cache of this worktree's own clone (13 GB) was enough.

## Phase 2

Programs of the same user now change brokers without tokens, and a running service
applies an edited configuration without a restart.

### Local contract

- Request format 2. A request names the program that sent it. Another version is
  recognized before anything else in the request is judged, and its ID is kept in the
  answer. Every change is preceded by a question on a separate connection, so a service
  of another version never receives one.
- The registry gives each operation a class and optional CLI and MCP names.
  `config_identity` and `reload` have neither name.
- `control/policy.rs`, `control/authorize.rs`, the `[control]` table, the token options,
  and the `subtle` dependency are gone. A file with `[control]` is refused.
- One ledger holds publishes, session changes, and reloads. `Status.receipt` says which
  kind it is.
- The archive no longer stores a profile's address, so a changed address keeps the
  history. `mqtt.profile.origin_changed` and `mqtt.control.denied` are gone;
  `mqtt.daemon.config_mismatch` and `mqtt.daemon.restart_required` are new.
- `mqtt-mcp` only reads until the approval form exists.

### Reload

- `engine/reload.rs` reads the file and all credentials under the edit lock, compares
  them with what is in use, and only then ends the affected sessions. One transaction
  closes their coverage and records the gaps. New sessions start after it.
- `mqttd reload`, `Client::reload`, and `Handle::reload`. `connect` and `disconnect` edit
  `enabled` and use the same path.
- `mqttd health`, `mqtt status`, and `mqtt connections` know `idle`, `profiles_ready`, and
  `disabled`. After a refused login they recommend `mqtt connect --edit`.

### Requirement to test

| Requirement | Test |
| --- | --- |
| A7: a change to one broker leaves another alone | `l1-engine reloading::a_change_to_one_broker_leaves_the_connection_of_another_alone`, daemon `reloading::an_edited_file_is_put_into_effect_without_a_restart` |
| A12: empty, disabled, removed, re-added, moved | `reloading::a_service_with_nothing_to_do_is_idle_and_gets_to_work_by_a_reload`, `a_removed_profile_keeps_its_history_and_continues_it_when_it_returns`, `a_disconnected_profile_stays_so_after_a_restart`, `archive::a_profile_that_moves_to_another_address_keeps_its_history`, daemon `a_daemon_without_brokers_is_alive_and_idle` |
| A13: an unusable or restart-only edit changes nothing | `reloading::an_unusable_file_and_a_reload_meant_for_another_service_change_nothing`, `a_setting_that_needs_a_restart_holds_every_change_back`, `a_path_that_leads_elsewhere_now_is_not_followed` |
| A14: nothing crosses a replaced connection | `reloading::a_replaced_session_finishes_what_it_accepted_and_nothing_crosses_over`, `a_message_nobody_acknowledges_does_not_hold_a_replacement_up` |
| A16: old tokens and versions | `request_frames::another_contract_version_is_reported_before_its_unknown_fields`, `local_connection::a_change_is_not_sent_to_a_daemon_of_another_version`, daemon `server::tests::a_request_of_another_version_changes_nothing`, `config_loading::a_control_table_is_an_unknown_field_whatever_it_holds`, CLI and MCP `process` |
| Credentials replaced at the same path | `reloading::a_password_or_certificate_replaced_at_its_path_is_a_change` |
| Read-only and stale configuration | `reloading::a_configuration_that_cannot_be_written_is_reloaded_but_not_edited`, `a_reload_without_a_change_touches_nothing_and_adopts_the_file` |
| Duplicate IDs, unknown after a restart, shutdown | `control::a_request_id_can_cause_only_one_change_of_any_kind`, `reloading::a_change_that_cannot_be_recorded_ends_the_engine`, `a_stop_waits_for_a_reload_under_way` |
| Agents cannot change a broker | MCP `separation::an_agent_changes_nothing_but_can_look_up_a_change`, `protocol::a_forged_control_call_is_an_unknown_tool` |

### Departures from the plan

- The recommendation of `mqtt connect --edit` precedes the command. The page marks it as planned.
- The container tests no longer disconnect through `mqtt`: the container's configuration is
  read-only. They edit it on the host and run `mqttd reload`.

### Verification

- `just test` in `observed-mqtt`: 507 passed, none at or above 5 s. `just test-l2`: 12 passed.
- `just lint` with `just deps-check`: clean. `just check-tier-coverage observed-mqtt`: no
  stranded test. The same check for the whole workspace was stopped after ten minutes of
  compiling other packages.
- Bracket 1, `claudine blast-radius select-tests --base head`: 358 tests reached, 200
  selected in two slices (116 and 84), all passed. The 158 beyond the limit are covered by
  the full run.
- Bracket 2: the full run above. Bracket 3: not needed, because no package outside
  `observed-mqtt` depends on these four.
- The engine tests of control, reload, and watches passed 12 times in a row.
- Not run: the container tests (`just test-real`). They compile; this machine has no
  container engine.

| System | Tests passed |
| --- | --- |
| Linux | 507 |
| macOS | 506 |
| Windows | 482 |
| WSL2 | 507 |

`just cross-check --os macos` hung before it had copied anything. The same commit was sent
by hand and tested in the clone there; `os/macos.md` describes how.

One combined run of the CLI and MCP tests took 6 to 8 s per test while 28 MCP tests failed
on an outdated expectation. The cause of the delay was not found. It did not return in any
later run, where the same tests took under 1 s.

## Phase 3

`mqttd` can try out one broker for another program, run in the background for its user, and
`mqtt-mcp` can pass on changes that the user approves in the MCP host.

### Trying out a broker

- `engine::probe` (`lib/src/broker/probe.rs`) opens the connection itself, stage by stage, and hands
  it to the same MQTT clients, TLS settings, and packet decoders that collecting uses. It has no
  store, supervisor, retry, or log. The hidden command `mqttd probe` carries it.
- The command line of `mqttd` moved from `main.rs` to `command.rs`, so that a second program and
  tests can use it.

### Background service

- `daemon/src/service/mod.rs` has the rules, and one file per system talks to systemd, launchd, or
  the Windows task scheduler. All three definitions are made and read back on every system.
- A service manager does not set the user's `XDG_…` variables. The definition therefore passes the
  default directories in hidden options of `mqttd run`. A directory in the TOML still wins.
- `StopSignal` (`lib/src/ipc/windows.rs`) asks a Windows daemon without a console to stop.
- `Helper::service` in the library does the same as `mqttd service`, for setup.

### Approval through MCP

- `--allow-control` offers the four changing tools in a session that can show forms. Each call is
  validated, shown to the user, and sent once after an explicit yes.

### Defects found on the way

- systemd refuses some characters in the path of a program even when they are escaped. Found with
  `systemd-analyze verify`, and now refused before anything is written.
- Two test files had imports that only Unix uses, which Windows reported as warnings.
- A trial test looked up `broker.invalid`. On the WSL2 machine that name resolved, and the test
  reached a real broker with its made-up login. The lookup was removed.

### Requirement to test

| Requirement | Tests |
| --- | --- |
| Rule 13: stages, both MQTT versions, denials, silence, no downgrade, deadline, cancellation | `lib/tests/l1-engine/probing.rs`, `daemon/tests/l1/probing.rs` |
| `mqttd probe` needs no configuration or archive | `probing::it_answers_the_real_caller_without_a_configuration` |
| Rule 15: install, start, stop, uninstall, status, and repeating each | `service::every_action_can_be_repeated` |
| Spaces, Unicode, and characters with a meaning for the manager | `service_definitions::every_format_gives_back_what_was_put_in`, `systemd_expands_nothing_in_a_path`, `a_task_quotes_arguments_as_windows_programs_expect`; `scheduler::tests::windows_understands_the_task_and_gives_it_back` (Windows). The configuration of every `service::` test has such a path, which on Windows goes through the real argument string |
| No service manager, as in WSL2 without systemd | `service::without_a_manager_it_says_what_to_run`, `service::the_command_answers_people_and_programs`, `service_commands::without_a_manager_the_service_is_unavailable` |
| Foreign or edited definitions | `service::a_foreign_service_is_left_alone`, `service_commands::units_from_elsewhere_are_foreign`, `service_definitions::an_edited_definition_is_not_ours` |
| Another configuration | `service::an_installed_service_is_not_given_to_another_configuration` |
| A daemon that runs already | `service::there_is_never_a_second_daemon` |
| Failed registration, start, and stop, with the place of the log | `service_commands::a_registration_that_fails_leaves_what_was_there`, `service::installing_again_follows_a_moved_directory`, `a_daemon_that_does_not_answer_stays_installed_for_a_repair`, `a_daemon_that_does_not_stop_is_reported` |
| One change at a time | `service::only_one_program_changes_the_service_at_a_time` |
| The interface for setup | `probe_exchange::the_same_program_manages_the_service`, `a_program_that_cannot_manage_the_service_is_no_answer` |
| Rule 16, A9, A15, A16: hidden tools, form support, denial, hangup, malformed answers, expiry, previews, one request | `mcp/tests/l1/{control,protocol,separation,process}.rs`, unit tests in `mcp/src/{approval,input,server}.rs` |
| `mqtt-mcp` runs without the engine | `just deps-check` |

### Departures from the plan

- No `schtasks.exe`, and so no `CREATE_NO_WINDOW` on it: see the decisions.
- The subcommands are in `daemon/src/command.rs`, not in `main.rs`.
- Unknown broker names are tested: engine control rejects an unknown profile without consuming its request ID, and setup rejects editing or removing an unknown broker.

  **Correction, 2026-12-27 (review 2):** The earlier statement that this outcome had no test is stale. Verified by reading `a_change_to_an_unknown_profile_is_refused_and_uses_no_id_up` in `lib/tests/l1-engine/control.rs` and `a_broker_is_removed_and_an_unknown_one_is_an_error` in `cli/tests/l1/setup.rs`, then running the current `just test --no-fail-fast` in `observed-mqtt` (642 passed). This correction describes the current implementation; it does not change the specification.

### Verification

| Check | Result |
| --- | --- |
| Bracket 1, while working | Slices of the changed modules passed. For the whole phase `blast-radius select-tests` reaches 344 tests, more than a slice holds, so bracket 2 covers them. `BISCUIT_SLICE_MAX_TESTS` was raised to 300 once, for a slice that turned out to have 108 tests and did not need it |
| Bracket 2, `just test --no-fail-fast` | 581 passed, 0 failed, 12 skipped (the terminal tests, which `just test-l2` runs) |
| Bracket 3 | The library's dependents are the other three packages, which bracket 2 includes |
| `just lint`, with `just deps-check` | Passed |
| `just check-tier-coverage observed-mqtt` | Passed, nothing stranded |
| Tests of 5 seconds or more | None. The slowest took 3.3 s |

| System | `observed-mqtt` | `-daemon` | `-cli` | `-mcp` |
| --- | --- | --- | --- | --- |
| Windows | 312 passed | 66 passed | 107 passed | 63 passed |
| WSL2 | 327 passed | 77 passed | 114 passed | 63 passed |
| macOS | 327 passed | 76 passed | 113 passed | 63 passed |

Before these results, runs failed for reasons outside the code: the WSL2 machine ran out of disk
space, and the macOS machine hung before it checked out the code. One failure was real, the lookup
of `broker.invalid`, and took one round to fix.

Not done:

- No service was installed with a real service manager, because tests must not change the services
  of whoever runs them. This is left for the acceptance by hand in Phase 5.
- `just test-l2` and the container tests were not run. No terminal layout changed, and this machine
  has no container engine.

## Phase 4

`mqtt connect` sets up brokers: `--add`, `--edit`, `--remove`, and a list to turn them on and off. It
tries a broker before saving it, asks for what is missing, has a running `mqttd` use the change, and
offers the background service after the first broker.

### Setup

- `cli/src/setup/trial.rs` decides which attempts a broker gets. Only a refused connection or bytes that
  are not TLS lead to an attempt without encryption.
- `cli/src/setup/apply.rs` checks which service would be affected before the first question, and again
  before saving. What is saved is remembered outside the work that a signal stops, so an
  interruption can still say so and name the request ID.
- `EditSnapshot::check` in the library validates a change before the broker is tried.
- `cli/schemas/output/setup.yaml` is the schema of the new results. `connect.yaml` still describes
  `connect --profile`.
- `mqtt --config` selects the configuration for setup, for advice, and for finding the service.

### Found on the way

- Brokers that know only MQTT 3.1.1 refuse MQTT 5 with an answer in the old format. `mqttd probe` called
  that damaged data, so the older version was never tried. It now understands the answer.
- When the terminal was closed during a question, `mqtt` went on forever with a busy processor: printing
  to the closed terminal panicked, and the program then waited for the question. It prints without
  panicking now. `level2_a_closed_terminal_ends_the_command` fails with the old code.
- The questions had too few rows, so the reason why an answer was refused did not appear.
- On Windows, a test home needs `AppData/Local` and `AppData/Roaming`, or the standard directories
  cannot be found.

### Requirements and tests

`setup` is `cli/tests/l1/setup.rs`, and `level2` is `cli/tests/level2/level2_setup.rs`.

| Requirement | Tests |
| --- | --- |
| A1: from nothing to a stored message | `level2_the_first_broker_is_set_up_and_collected_from` |
| A2: refusals ask for a login, silence does not | `setup`: `an_mqtt_3_refusal_…`, `an_mqtt_5_refusal_…`, `an_mqtt_3_silence_…`, `an_mqtt_5_silence_…`, `refused_subscriptions_are_named_by_position_…`; `level2_silence_leads_to_the_address_…`, `level2_a_login_can_be_corrected_…` |
| A3: no password anywhere | `setup::a_script_adds_a_broker_that_was_tried_and_the_password_stays_private`, `a_password_in_an_address`, `a_password_file_that_is_a_password` |
| A4: no weaker connection after a failed certificate | `setup::a_failed_certificate_check_never_leads_to_an_unencrypted_attempt`, `trial::tests`, `level2_an_unknown_certificate_asks_for_its_authority` |
| A5, A6: private files, comments, failures | Phase 1's `config_editing`; here `setup::a_change_by_someone_else_is_not_overwritten`, `a_password_whose_replacement_is_not_confirmed_is_kept` |
| A7: other brokers are not interrupted | `setup::a_running_daemon_uses_a_new_broker_without_disturbing_the_others` |
| A8: the list survives a restart | `level2_what_is_picked_survives_a_restart` |
| A11: incomplete scripts, helper failure, cancellation | `setup`: the `unusable!` rows, `without_a_helper_…`, `an_interruption_…` |
| Mismatched directory or service | `setup::each_named_runtime_directory_…`, `a_daemon_with_another_configuration_…` |
| Lost reply, restart required | `setup::a_lost_reply_…`, `a_change_that_needs_a_restart_…` |
| Advice for a stopped service, quoting | `output::not_running::tests`, `output::shell::tests` |

### Checks

| Check | Result |
| --- | --- |
| Bracket 1, `claudine blast-radius select-tests --base head` | 115 and 40 tests selected, all passed. It could not place 173 more, which bracket 2 ran |
| Bracket 2, observed-mqtt `just test --no-fail-fast` | 639 passed, 0 failed, 12 skipped (the container tests) |
| observed-mqtt `just test-l2` | 19 passed |
| observed-mqtt `just lint` with `deps-check`, `just doctest` | Passed |
| biscuit-tui `just test`, `just test-l2`, `just lint` | 1025 passed, 19 passed, passed. Nothing changed there in this phase |
| Bracket 3 | The library's dependents are the other three packages, which bracket 2 includes |
| `just check-tier-coverage observed-mqtt` | Passed, nothing stranded. The run over the whole repository was stopped, because it took more than ten minutes |
| Tests of 5 seconds or more | None now. The test of an absent broker took more than 5 s on Windows, where a refusal takes 2 s, and was split |

| System | `observed-mqtt` | `observed-mqtt-cli` |
| --- | --- | --- |
| Windows | 315 passed | 162 passed |
| WSL2 | 330 passed | 169 passed |
| macOS | 330 passed | 168 passed |

Windows needed one round of fixes, for the test home. The first macOS run hung before it checked out
the code. `observed-mqtt-daemon` and `observed-mqtt-mcp` did not change and ran on Linux only.

Not done:

- The terminal tests ran on Linux only. The checks on the other systems leave them out.
- No service was installed with a real service manager, and no container test was run: this machine has
  no container engine.

## Phase 5

Documentation and final evidence. No product code changed. Phase 4 was not committed when this phase
began, so the working tree holds both. The lists in the frontmatter name only what this phase touched.

### Documentation

| Page | What was added or corrected |
| --- | --- |
| `docs/deployment.md` | A read-only login at the broker is a setup step. A warning for deployments that could not publish before and now can. The notes on the measurements no longer speak of control being "off" |
| `docs/setup.md` | Examples for a username without a password, and for consent that does not move with the address |
| `docs/cli.md` | What a stopped service looks like with `--config` and every broker off |
| `docs/mcp.md` | The error in a host without forms, and that a host with URL elicitation only has none either |
| `docs/testing.md` | "Try the background service by hand": the procedure for A10 |
| `daemon/README.md` | `reload` and `service install` in the examples |
| Repository skill `observed-mqtt` | Who tries the service by hand, and how to see the answer for a system without a manager |

The other pages, both `dependencies.md`, the `biscuit-tui` skill and page, `compose.yaml`, and
`config.example.toml` were read and needed nothing. The caller skill was published. The installed copy
has the new examples and no word of tokens or `[control]`. `md validate refs` accepts the six pages
that were checked.

### Tests added

Two rules that the documentation now promises, and one part of A5, had no test at this level. All passed
without a change to the product.

| Behavior | Test | Where the boundary is |
| --- | --- | --- |
| Another username never sends the old password, and its file goes away | More steps in `setup::an_edited_password_is_kept_for_the_same_user_and_replaced_on_request` | The program against a scripted broker |
| Consent to an unencrypted login does not move with the broker | `setup::consent_to_an_unencrypted_login_does_not_move_with_the_broker` | The same. The new address gets no connection |
| On Windows, everything that setup creates admits this user only | `config_editing::windows::everything_that_is_created_admits_this_user_only` | Access lists as `icacls` saves them |
| On Windows, a shared `secrets` directory or a junction in its place is refused | `config_editing::windows::a_password_directory_that_others_can_use_is_refused`, `…::a_junction_in_place_of_the_password_directory_is_refused` | The file system |

### Evidence for the acceptance criteria

`cli`, `daemon`, and `mcp` stand for the `l1` test program of that package, `lib` for `l1`, `engine` for
`l1-engine`.

| # | Evidence |
| --- | --- |
| A1 | L2 `level2_the_first_broker_is_set_up_and_collected_from` |
| A2 | cli `setup::an_mqtt_3_refusal_asks_for_a_login`, `an_mqtt_5_…`, both `…_silence_asks_for_nothing`, `refused_subscriptions_are_named_…`; L2 `level2_silence_leads_to_the_address_…` |
| A3 | cli `setup::a_script_adds_a_broker_that_was_tried_and_the_password_stays_private`; lib `config_editing::no_password_reaches_…`, `probe_exchange::the_password_travels_only_through_standard_input` |
| A4 | cli `setup::a_failed_certificate_check_never_leads_to_an_unencrypted_attempt`; engine `probing::a_failed_certificate_check_is_final` |
| A5 | lib `config_editing::unix::everything_that_is_created_…`, `a_place_where_others_can_write_…`, `a_link_in_place_of_…`, and the new `config_editing::windows` |
| A6 | lib `config_editing::adding_a_broker_leaves_every_other_byte_as_it_was`, `an_edit_never_overwrites_one_it_did_not_see`, `writers_under_the_lock_take_turns_…`; cli `setup::an_interruption_…` (both) |
| A7 | engine `reloading::a_change_to_one_broker_leaves_the_connection_of_another_alone` |
| A8 | L2 `level2_what_is_picked_survives_a_restart`; engine `reloading::a_disconnected_profile_stays_so_after_a_restart` |
| A9 | mcp `control::every_answer_but_yes_leaves_the_daemon_uncontacted`, `a_host_that_cannot_show_a_form_only_reads`, `a_host_that_leaves_has_not_approved` |
| A10 | daemon `service_definitions`, `service_commands`, `service::every_action_can_be_repeated`. **The manual run is open, see below** |
| A11 | cli `setup` (the table of unusable commands), `setup::without_a_helper_nothing_is_saved_…`, `schemas::setup`; lib `probe_exchange::a_program_that_hangs_…` |
| A12 | engine `reloading::a_removed_profile_keeps_its_history_…`, `a_service_with_nothing_to_do_is_idle_…`; daemon `reloading::a_daemon_without_brokers_is_alive_and_idle` |
| A13 | engine `reloading::an_unusable_file_and_a_reload_meant_for_another_service_change_nothing`, `a_setting_that_needs_a_restart_…`, `a_password_or_certificate_replaced_at_its_path_…`, `a_configuration_that_cannot_be_written_…` |
| A14 | engine `reloading::a_replaced_session_finishes_what_it_accepted_and_nothing_crosses_over`, `control::a_request_id_can_cause_only_one_change_of_any_kind` |
| A15 | mcp `control::forms_that_are_open_together_are_told_apart`, `an_ambiguous_answer_…`, `an_approved_publish_reaches_the_broker_once_…`, and the snapshot of the form in `approval.rs` |
| A16 | lib `local_connection::a_change_is_not_sent_to_a_daemon_of_another_version`, `request_frames::another_contract_version_…`; daemon `check_command::a_control_table_is_reported_as_unknown` |

### Checks

| Check | Result |
| --- | --- |
| Bracket 1 | The two CLI tests alone with `just test-slice`, passed. The Windows tests run only on Windows |
| Bracket 2, observed-mqtt `just test --no-fail-fast` | 640 passed, 0 failed, 12 skipped (the container tests) |
| Tests that read changed documents | `affected_scope.py` names `observed-mqtt-mcp` (63 passed) and `darkmatter`, whose test of publishing skills passed |
| Bracket 3 | Skipped. No exported symbol, output, or expected value changed |
| `just test-l2`, `just lint` with `deps-check`, `just doctest`, `just check-tier-coverage observed-mqtt` | 19 passed, passed, passed, nothing stranded |
| Tests of 5 seconds or more | None on any system |

The other systems were tested because the plan changes paths, file access, processes, terminal output, and
code for single systems. All packages of the plan ran there:

| System | `observed-mqtt` | `-cli` | `-daemon` | `-mcp` | `biscuit-tui` |
| --- | --- | --- | --- | --- | --- |
| Windows | 318 passed | 163 passed | 66 passed | 63 passed | 616 passed |
| WSL2 | 330 passed | 170 passed | 77 passed | 63 passed | 612 passed |
| macOS | 638 passed for the four together | | | | 1025 passed with its command |

- **macOS** ran the areas' own `just test`, in the clone of `just cross-check` on the same files. The recipe
  itself hung twice on a dead connection, which the `os` skill describes.
- **WSL2** ran out of disk in the first round. The library never started, and the CLI passed its tests but
  could not store its report. Deleting this branch's own 8.7 GB of incremental build files there was
  enough. 109 GB belong to another clone, `ergonomic-phase7`, which was left alone. Its owner may want to look.
- The terminal tests ran on Linux only.

### For the review: the service with a real manager (A10)

Nobody has done this yet. The specification forbids tests that change a user's services, so it needs a
person and an account to throw away. The steps are in `docs/testing.md`, "Try the background service by
hand".

| System | Result |
| --- | --- |
| Linux with systemd | open |
| WSL2 with systemd | open |
| macOS | open |
| Windows. Also check that the task is still recognized after Windows rewrote it | open |
| Without a manager | Seen on Linux and on WSL2, with the real `systemctl` and no access to the user's manager: `mqttd service status` says that there is none and names `mqttd run`. A WSL2 without systemd was not available |

`mqttd service status`, which only looks, says "not installed" on Linux and WSL2 with their real managers.

Also open: the container tests (`just test-real`), because no container engine is installed here. They
compile. `docs/deployment.md` says that its measurements are from before this feature.
