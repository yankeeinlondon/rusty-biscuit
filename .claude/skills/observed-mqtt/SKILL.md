---
name: observed-mqtt
description: Internals of the `observed-mqtt/` package area — the `observed-mqtt` library (config, topics, wire contract, `engine` feature with broker sessions, SQLite archive, queries), `mqttd`, the `mqtt` CLI, `mqtt-mcp`, and the container image in `observed-mqtt/deploy`. Use when changing or testing any of these packages, adding an operation or error code, touching the archive schema, acknowledgements, coverage or gaps, control grants or receipts, upgrading rumqttc, SQLx or rmcp, or running the container tests. To only query a running service, use the `use-mqtt` caller skill.
---

# MQTT history: working on the source

Behavior is documented in `observed-mqtt/docs/`; read the page of the topic before
changing it, and change it in the same commit. This skill only orients.

| Topic | Page | Code |
| --- | --- | --- |
| Configuration | `observed-mqtt/docs/configuration.md` | `observed-mqtt/lib/src/config.rs`, `profile.rs`, `locations.rs` (standard paths) |
| Editing the configuration, stored passwords | `observed-mqtt/docs/configuration.md` | `observed-mqtt/lib/src/config_edit/`, `secrets.rs`, `private_dir.rs` |
| Trying out a broker | module docs | `observed-mqtt/lib/src/probe.rs` (messages), `helper.rs` (finds and runs `mqttd`) |
| Sessions, acknowledgements, losses | `observed-mqtt/docs/collection.md` | `observed-mqtt/lib/src/broker/`, `engine/` |
| Archive, coverage, queries | `observed-mqtt/docs/history.md` | `observed-mqtt/lib/src/store/`, `query/`, `migrations/` |
| Service, local connection | `observed-mqtt/docs/daemon.md` | `observed-mqtt/daemon/src/`, `observed-mqtt/lib/src/ipc/`, `client.rs` |
| Changing a broker | `observed-mqtt/docs/control.md` | `observed-mqtt/lib/src/control/`, `engine/control.rs` |
| Command | `observed-mqtt/docs/cli.md` | `observed-mqtt/cli/src/`, schemas in `observed-mqtt/cli/schemas/` |
| MCP tools | `observed-mqtt/docs/mcp.md` | `observed-mqtt/mcp/src/` |
| Container | `observed-mqtt/docs/deployment.md` | `observed-mqtt/deploy/` |
| Links and pins | `observed-mqtt/docs/dependencies.md` | each `Cargo.toml` |

## Invariants

- **One writer.** Only the `Store` writes to the database, and only `mqttd` opens
  one. The bundled SQLite has a WAL bug that needs a second writer to appear.
- **Commit, then announce, then acknowledge.** A PUBACK or a watch result before
  the commit is data loss. Acknowledgements keep the order of arrival and never
  cross a reconnect.
- **A loss is always a gap.** Every path that drops a message records one. An
  empty result never implies silence on its own.
- **One contract.** `wire.rs` defines each operation once. The engine's `Handle`,
  `Client`, CLI, and MCP server return the same envelope, and parity tests compare
  them with `observed-mqtt/lib/tests/fixtures/two_profiles_answers.json`.
- **No topic, payload, or secret in a log or error.** The MQTT clients write packets
  to the `log` crate, so `mqttd` must not collect it.
- **Front ends do not link the engine.** `just deps-check`, part of `just lint`,
  fails otherwise. The image builds each program on its own for the same reason.
- **Record, then change, at most once.** `engine/control.rs` authorizes against one
  grant, has the writer record the request ID, and only then hands the change to
  the profile's supervisor, pinned to the current connection. A failed record sends
  nothing. Nothing is ever sent again: an outcome nobody learned is `unknown`.
- **A change outlives its caller.** It runs in its own task, and shutdown waits for
  its outcome. Do not wrap it in the server's query timeout.
- **Front ends decide nothing about permission.** `mqtt-mcp` hides the tools a token
  does not allow, but the engine checks every request. A receipt that the caller may
  not see is reported exactly like one that does not exist.

- **One writer of the configuration, too.** Change it only through `config_edit`, which
  locks `<target>.lock`, compares with what was read, and replaces the file in one step.
  Reading for a decision that must hold uses `LockedConfig::read`.
- **An old password outlives its replacement.** `Obsolete::discard` runs only after the
  new settings are confirmed in use. It deletes nothing but generated names that no
  profile refers to, compared by file identity.
- **No password in an argument, a variable, or a `Debug` text.** `Password` and `Redacted`
  clear their memory. `ProbeRequest::decode` avoids the shared JSON reader because that
  one leaves copies behind.
- **A failed helper is not a failed broker.** `mqtt.setup.probe_failed` never justifies
  saving settings that were not tried.

## Adding an operation or an error

- Operation: `wire.rs` (arguments and registry), `Handle` and `Client`, the CLI
  command with its output schema, the MCP tool, the recorded answers, and the pages
  above.
- Error code: the catalog in `observed-mqtt/lib/src/error.rs`, the frozen list in
  `observed-mqtt/lib/tests/l1/results.rs`, `observed-mqtt/cli/schemas/types.yaml`, and the table in
  the page that explains it.
- Archive change: the first release fixes `0001_history.sql`. After that, add a
  migration.

## Tests

`just test` in `observed-mqtt/` needs nothing else. The library's `l1-engine` binary
exists only with `--features engine`. The tests of the front ends compile shared
files from `observed-mqtt/lib/tests/common` and `observed-mqtt/cli/tests/common`, so a change there
needs all four packages.

Tests that edit a configuration use `private_temp()` from `observed-mqtt/lib/tests/common`,
because the shared temporary directory of a Windows machine may be open to other
accounts, and the editor then refuses it. `observed-mqtt-fake-helper` stands in for `mqttd`;
its `mode` file chooses how it misbehaves.

`just test-l2` runs the CLI in tmux panes (`observed-mqtt/cli/tests/level2`). Change a layout
in `observed-mqtt/cli/src/output/results.rs`, and its test there needs a look. Two traps:

- With styles on, the shared renderer hyphenates long words and cuts wide code rows
  without a mark. Plain snapshots do not show the second. `keep_whole` in
  `output/text.rs` prevents both.
- tmux passes a new pane size to the program with a delay, so `Pane::run` waits for it.

The container tests need an engine: `just test-real`, `just release-check`, and
`just soak`, explained in `observed-mqtt/docs/testing.md`. CI does not run them. Facts that
cost time:

- rumqttc fails the notice of a publish when its connection ends, and does not send
  it on the next one, only because each connection gets a new client.
- Mosquitto's `acl_file` accepts every subscription and then withholds messages.
  Only its dynamic-security plugin refuses one, and it ignores the WebSocket path.
- Podman does not know the `uid=` option of a tmpfs, and Buildah does not apply
  `!**/name` exceptions of an ignore file below an excluded directory.
- An unprivileged engine with one user ID cannot run the second-user test.
