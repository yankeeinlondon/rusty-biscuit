---
name: observed-mqtt
description: Internals of the `observed-mqtt/` package area — the `observed-mqtt` library (config, topics, wire contract, `engine` feature with broker sessions, SQLite archive, queries), `mqttd`, the `mqtt` CLI, `mqtt-mcp`, and the container image in `observed-mqtt/deploy`. Use when changing or testing any of these packages, adding an operation or error code, touching the archive schema, acknowledgements, coverage or gaps, reloading or receipts, upgrading rumqttc, SQLx or rmcp, or running the container tests. To only query a running service, use the `use-mqtt` caller skill.
---

# MQTT history: working on the source

Behavior is documented in `observed-mqtt/docs/`; read the page of the topic before
changing it, and change it in the same commit. This skill only orients.

| Topic | Page | Code |
| --- | --- | --- |
| Configuration | `observed-mqtt/docs/configuration.md` | `observed-mqtt/lib/src/config.rs`, `profile.rs`, `locations.rs` (standard paths) |
| Editing the configuration, stored passwords | `observed-mqtt/docs/configuration.md` | `observed-mqtt/lib/src/config_edit/`, `secrets.rs`, `private_dir.rs` |
| Trying out a broker | module docs | `observed-mqtt/lib/src/probe.rs` (messages), `helper.rs` (finds and runs `mqttd`), `broker/probe.rs` (the attempt), `observed-mqtt/daemon/src/probe.rs` |
| Background service | `observed-mqtt/docs/daemon.md` | `observed-mqtt/daemon/src/service/` (`mod.rs` rules, one file per system), `observed-mqtt/lib/src/service.rs` (report) |
| Sessions, acknowledgements, losses | `observed-mqtt/docs/collection.md` | `observed-mqtt/lib/src/broker/`, `engine/` |
| Archive, coverage, queries | `observed-mqtt/docs/history.md` | `observed-mqtt/lib/src/store/`, `query/`, `migrations/` |
| Service, local connection | `observed-mqtt/docs/daemon.md` | `observed-mqtt/daemon/src/`, `observed-mqtt/lib/src/ipc/`, `client.rs` |
| Changing a broker, receipts | `observed-mqtt/docs/control.md` | `observed-mqtt/lib/src/engine/control.rs`, `control/receipt.rs` |
| Reloading the configuration | `observed-mqtt/docs/daemon.md` | `observed-mqtt/lib/src/engine/reload.rs`, `store/runs.rs`, `observed-mqtt/daemon/src/reload.rs` |
| Command | `observed-mqtt/docs/cli.md` | `observed-mqtt/cli/src/`, schemas in `observed-mqtt/cli/schemas/` |
| Setting up brokers (`mqtt connect`) | `observed-mqtt/docs/setup.md` | `observed-mqtt/cli/src/setup/`: `mod.rs` (what to ask), `trial.rs` (which attempts, and what they permit), `console.rs` (questions), `apply.rs` (saving, reloading) |
| MCP tools | `observed-mqtt/docs/mcp.md` | `observed-mqtt/mcp/src/`, with `approval.rs` (the form) and `input.rs` (reads the host) |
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
- **Record, then change, at most once.** `engine/control.rs` has the writer record the
  request ID, and only then hands a publish to the profile's supervisor, pinned to the
  current connection, or starts a reload. Publishes, session changes, and reloads share
  one ledger, so an ID is unique across all of them. A failed record changes nothing.
  Nothing is ever sent again: an outcome nobody learned is `unknown`.
- **A change outlives its caller.** It runs in its own task, and shutdown waits for
  its outcome. Do not wrap it in the server's query timeout.
- **The local user is the permission.** There are no tokens. `ipc/` admits only
  programs of the same user, and `origin` in a request is only what the caller says.
  The registry gives an operation
  a CLI or MCP name only if that program may offer it: reload has neither.
- **An agent changes nothing alone.** `mqtt-mcp` offers mutations only with
  `--allow-control` in a session that has form elicitation, and checks both again on each
  call. It validates, asks, and only then builds the request for `mqttd`. Everything but a
  form that comes back with exactly `approved: true` is a no, including an answer that
  arrives with the end of the session.
- **A service is touched only if it is recognized.** A definition is ours when rendering
  what it says gives the same bytes (on Windows, which rewrites tasks, the same program,
  arguments, and rights). So a change to `render` makes every installed service foreign:
  after the first release, keep recognizing the old form.
- **`Manager` is the seam of the service.** Rules belong in `Services`, and a `Manager` only
  talks to its system. No test may use `service::native` for a change.
- **A trial runs what collecting runs.** It shares TLS, credentials, and packet decoding
  with the sessions, and has no store, retry, or log.
- **A reload is all or nothing, and leaves the others alone.** Everything is read and
  checked before the first session ends. After that there is no way back: a failure
  stops the engine. The database transaction that closes coverage and records the gaps
  comes before the new sessions are published. Profiles are looked up by name, and a
  queue's number is never used again. Unchanged means the same settings **and** the
  same credential contents.
- **`connect` and `disconnect` edit the configuration.** They are refused when the file
  differs from the bytes in effect, so an edit nobody applied is never put into effect
  by accident. Whoever reloads must refresh those bytes, also when nothing changed.
- **A mutation asks for the version first.** `Client::request` sends `config_identity`
  on a connection of its own before every change, so a daemon of another version
  gets no change. A scripted daemon in a test must answer it.
- **One writer of the configuration, too.** Change it only through `config_edit`, which
  locks `<target>.lock`, compares with what was read, and replaces the file in one step.
  Reading for a decision that must hold uses `LockedConfig::read`.
- **An old password outlives its replacement.** `Obsolete::discard` runs only after the
  new settings are confirmed in use. It deletes nothing but generated names that no
  profile refers to, compared by file identity.
- **No password in an argument, a variable, or a `Debug` text.** `Password` and `Redacted`
  clear their memory. `ProbeRequest::decode` avoids the shared JSON reader because that
  one leaves copies behind.
- **Only proof leads to a weaker connection.** `trial.rs` tries without encryption only
  after a refused connection or bytes that are not TLS. A timeout, a closed connection, or
  a failed certificate never does, because someone in between can cause them.
- **After the commit, every ending says "saved".** `Site::saved` survives the dropped future
  of an interrupted setup. An error without the `setup` detail means that nothing was saved.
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

The tests of `mqtt connect` (`observed-mqtt/cli/tests/l1/setup.rs`, `level2_setup.rs`) use `Site`,
which links `mqtt` and `observed-mqtt-fake-mqttd` into one directory. The fake is the real
`mqttd` with a simulated service manager, behind the feature `test-mqttd`.

`just test-l2` runs the CLI in tmux panes (`observed-mqtt/cli/tests/level2`). Change a layout
in `observed-mqtt/cli/src/output/results.rs`, and its test there needs a look. Two traps:

- With styles on, the shared renderer hyphenates long words and cuts wide code rows
  without a mark. Plain snapshots do not show the second. `keep_whole` in
  `output/text.rs` prevents both.
- A prompt needs a row for its error message: a margin, the input, the error, and the keys.
  With fewer rows, the error silently does not appear.
- Keys typed before a prompt appears are dropped, so a test waits for each label.
- tmux passes a new pane size to the program with a delay, so `Pane::run` waits for it.

`just test-l3` presses real keys in `mqtt connect` (`observed-mqtt/cli/tests/level3`) on a
private X display with Xvfb and kitty. It takes no focus, so an agent may run it; elsewhere
it skips, and CI never runs it. Run it after a change to `setup/console.rs` or to the
`biscuit-tui` components it uses. `tests/l1/focus.rs` forbids every harness API that
touches the user's desktop. `Dialogue` in `observed-mqtt/cli/tests/common/dialogue.rs` drives the
questions in both terminals. In a user namespace, such as an unprivileged container, `/` and
`/tmp` may belong to nobody, and `mqtt` then refuses the configuration with
`mqtt.path.unsafe`.

No test registers a service with a real systemd, launchd, or task scheduler. After a change to
`daemon/src/service`, someone does that by hand, in an account to throw away:
`observed-mqtt/docs/testing.md`, "Try the background service by hand". An agent never runs
`mqttd service install`; `mqttd service status` only looks. Without `XDG_RUNTIME_DIR` and
`DBUS_SESSION_BUS_ADDRESS`, it shows on any Linux host what a system without a manager gets.

Traps of the background service:

- systemd refuses a program path with quotes, a backslash, or `*?[`, even escaped.
  `systemd-analyze --user verify FILE` shows it without installing anything.
- A Windows daemon without a console cannot get Ctrl-Break. `StopSignal` in `ipc/windows.rs`
  is a named event instead.
- A service manager sets none of the user's `XDG_…` variables. The definition passes the
  default directories in hidden options, and a directory in the TOML still wins.

A test must not look up a name that should not exist. Some networks answer every name, and
the test then talks to somebody's broker.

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
