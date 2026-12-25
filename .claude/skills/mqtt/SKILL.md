---
name: mqtt
description: Internals of the `mqtt/` package area — the `mqtt` library (config, topics, wire contract, `engine` feature with broker sessions, SQLite archive, queries), `mqttd`, the `mqtt` CLI, `mqtt-mcp`, and the container image in `mqtt/deploy`. Use when changing or testing any of these packages, adding an operation or error code, touching the archive schema, acknowledgements, coverage or gaps, upgrading rumqttc, SQLx or rmcp, or running the container tests. To only query a running service, use the `use-mqtt` caller skill.
---

# MQTT history: working on the source

Behavior is documented in `mqtt/docs/`; read the page of the topic before
changing it, and change it in the same commit. This skill only orients.

| Topic | Page | Code |
| --- | --- | --- |
| Configuration | `mqtt/docs/configuration.md` | `mqtt/lib/src/config.rs`, `profile.rs` |
| Sessions, acknowledgements, losses | `mqtt/docs/collection.md` | `mqtt/lib/src/broker/`, `engine/` |
| Archive, coverage, queries | `mqtt/docs/history.md` | `mqtt/lib/src/store/`, `query/`, `migrations/` |
| Service, local connection | `mqtt/docs/daemon.md` | `mqtt/daemon/src/`, `mqtt/lib/src/ipc/`, `client.rs` |
| Command | `mqtt/docs/cli.md` | `mqtt/cli/src/`, schemas in `mqtt/cli/schemas/` |
| MCP tools | `mqtt/docs/mcp.md` | `mqtt/mcp/src/` |
| Container | `mqtt/docs/deployment.md` | `mqtt/deploy/` |
| Links and pins | `mqtt/docs/dependencies.md` | each `Cargo.toml` |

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
  them with `mqtt/lib/tests/fixtures/two_profiles_answers.json`.
- **No topic, payload, or secret in a log or error.** The MQTT clients write packets
  to the `log` crate, so `mqttd` must not collect it.
- **Front ends do not link the engine.** `just deps-check`, part of `just lint`,
  fails otherwise. The image builds each program on its own for the same reason.
- **Control is off.** `Session::answer` in `mqtt/daemon/src/server.rs` refuses
  every mutation, and `config.rs` refuses a control policy.

## Adding an operation or an error

- Operation: `wire.rs` (arguments and registry), `Handle` and `Client`, the CLI
  command with its output schema, the MCP tool, the recorded answers, and the pages
  above.
- Error code: the catalog in `mqtt/lib/src/error.rs`, the frozen list in
  `mqtt/lib/tests/l1/results.rs`, `mqtt/cli/schemas/types.yaml`, and the table in
  the page that explains it.
- Archive change: the first release fixes `0001_history.sql`. After that, add a
  migration.

## Tests

`just test` in `mqtt/` needs nothing else. The library's `l1-engine` binary
exists only with `--features engine`. The tests of the front ends compile shared
files from `mqtt/lib/tests/common` and `mqtt/cli/tests/common`, so a change there
needs all four packages.

The container tests need an engine: `just test-real`, `just release-check`, and
`just soak`, explained in `mqtt/docs/testing.md`. CI does not run them. Facts that
cost time:

- Mosquitto's `acl_file` accepts every subscription and then withholds messages.
  Only its dynamic-security plugin refuses one, and it ignores the WebSocket path.
- Podman does not know the `uid=` option of a tmpfs, and Buildah does not apply
  `!**/name` exceptions of an ignore file below an excluded directory.
- An unprivileged engine with one user ID cannot run the second-user test.
