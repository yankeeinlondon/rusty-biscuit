# MQTT Dependencies

What each of the four packages links, why, and the rules an upgrade must keep.

## Who links what

| Package | Links |
| --- | --- |
| `observed-mqtt`, default features | Types and validation: serde, serde_json, serde_path_to_error, toml, chrono, uuid, base64, thiserror, rustls (checks certificate and key files). Changing the configuration: toml_edit (keeps comments and order), zeroize (clears passwords from memory), `biscuit-file` (one spelling for each path), and on Unix `rustix` (reaches files through a directory that was checked). The client of a running `mqttd`: tokio (its `process` feature runs `mqttd` to try out a broker), `sniff` (who this user is, and whether two paths are one directory), `biscuit-hash` (names the Windows pipe, and ties a cursor to its query), dirs (the standard places of the configuration and directories), and on Windows `windows` (access lists) |
| `observed-mqtt`, `engine` feature | The above, two MQTT clients, async-tungstenite (names their WebSocket errors), rustls-native-certs (the system's certificate authorities), rumqttc-core-next and tokio-rustls (open the connection that a trial of a broker watches), SQLx with bundled SQLite, tracing, futures-util, and fs4 (free disk space) |
| `observed-mqtt-daemon` | `observed-mqtt` with `engine`, clap, tokio, tracing, tracing-subscriber (writes the log), serde, serde_json, uuid, zeroize (clears the password of a trial). The background service: plist (the macOS launch agent), roxmltree (reads the Windows task), `sniff` (who this user is), and on Windows `windows` (the task scheduler) |
| `observed-mqtt-cli` | `observed-mqtt` without `engine`, clap and clap_complete, tokio, uuid. The questions of `mqtt connect`: `biscuit-tui`, crossterm (gives the terminal back after a signal), `biscuit-file` (whether two paths are one directory). Printing: biscuit-terminal, renderable, serde, serde_json, unicode-width. Exports: tempfile (a private file that gets its name only when it is complete), base64 |
| `observed-mqtt-mcp` | `observed-mqtt` without `engine`, clap, rmcp (the protocol, server side only, with its `elicitation` feature for the forms), base64 (shows a payload that is not text), tokio, tokio-util (ends waiting calls when the host goes away), serde, serde_json, uuid, tracing, tracing-subscriber (writes the log to standard error) |

`just deps-check`, which `just lint` runs, enforces the split: a front end must
not link the engine, and the daemon must not link a terminal, GUI, or MCP
crate.

The rule is about what a program links, not its tests. The tests of `observed-mqtt-cli`
and `observed-mqtt-mcp` compare their answers with those of a real collector, so they use
the `engine` feature and the library half of `observed-mqtt-daemon`, which is its server.
Those of `observed-mqtt-mcp` also use the client half of rmcp, and `jsonschema`, which
checks each tool's argument schema.

The default build of `observed-mqtt` links rustls to check files, not to connect. Only the
`engine` feature adds something that opens a TLS connection.

`observed-mqtt/lib` also builds a small program, `observed-mqtt-fake-helper`. It stands in for
`mqttd` in the library's tests and is never installed.

`observed-mqtt/cli` builds `observed-mqtt-fake-mqttd` for its own tests, and only with the
feature `test-mqttd`. That feature makes the package depend on `observed-mqtt-daemon`, so never
turn it on for a program that you ship.

`observed-mqtt/daemon` builds a second one, `mqttd-service`, which `just install` puts beside
`mqttd`. The Windows task scheduler starts it, because it would open a console window for
`mqttd`. On other systems it only says that it is not needed.

## Two MQTT clients

`rumqttc-next` speaks MQTT 5 and `rumqttc-v4-next` speaks MQTT 3.1.1. Both name
their library `rumqttc`, so `observed-mqtt/lib/Cargo.toml` renames them `mqtt5` and
`mqtt311`. The names are private: no public type of `observed-mqtt` mentions either.
Both are used in manual acknowledgement mode, so that a message can be stored
before the broker is told it arrived. A test pins that mode for each.

Their TLS support uses rustls, which takes its cryptography from a separate
crate called a provider. The clients default to `aws-lc-rs`; this package turns
that off and selects `ring`. On native Windows, `aws-lc-rs` can abort the whole
process the first time it needs random bytes while the CPU is saturated, and a
collector must not disappear that way. The cost is that `ring` cannot verify a
broker certificate, or use a client key, on the P-521 curve.

When a build compiles both providers, rustls cannot pick one by itself and
panics. The library therefore builds each TLS configuration with an explicit
provider: the process-wide one if the host program installed it, and `ring`
otherwise. It never installs one, because that is the host program's choice.

An upgrade of the clients must keep these in step:

- `rumqttc-core-next` must be the exact version that both clients use, because a
  connection opened with its types is handed to them.
- `async-tungstenite` must be the version the clients use, or a refused
  WebSocket is no longer recognized. A test covers this.
- The clients write whole packets, payloads included, to the `log` crate under
  the target `rumqttc` when a packet is invalid. A program that prints logs must
  silence that target. `mqttd` prints only targets that begin with `observed_mqtt`, and
  leaves out the `tracing-log` feature of tracing-subscriber, which would collect
  the `log` crate's messages.

## One SQLite

Cargo allows one package in a build to link the native `sqlite3` library. SQLx
`0.8.0` uses `libsqlite3-sys` 0.28, as does the `rusqlite` 0.31 that other
areas of this repository use. Its version is therefore pinned, and a newer SQLx
means upgrading `rusqlite` in the same change:

```sh
cargo tree --locked -i libsqlite3-sys   # must show exactly one version
```

Two known issues were reviewed on 2026-12-24:

- [RUSTSEC-2024-0363](https://rustsec.org/advisories/RUSTSEC-2024-0363.html)
  affects SQLx before 0.8.1. It concerns oversized values in the PostgreSQL
  protocol, and the advisory reports no known SQLite exploit. This package
  enables only the SQLite driver and bounds every request.
- The bundled SQLite is 3.45.0, which predates the fix for the
  [WAL-reset bug](https://sqlite.org/wal.html). The bug needs two connections
  writing or checkpointing at once. The archive must therefore have exactly one
  writing connection, which also runs every checkpoint, and no other process
  may write to it. A test pins the version so that an upgrade revisits this.

## Two rmcp versions

`observed-mqtt-mcp` uses `rmcp` 3.17 while the AI packages get 0.13 through `rig-core`.
They coexist because no rmcp type crosses a package boundary. The argument
schemas of the tools come from `observed-mqtt` as plain JSON for the same reason.

## What the container image contains

`observed-mqtt/deploy/Dockerfile` builds from `Cargo.lock` with the compiler version in
`rust-toolchain.toml`. Every base image is named by its digest, so a build next
year starts from the same files. A test fails when the compiler versions differ
or a digest is missing.

| In the image | From | Why |
| --- | --- | --- |
| `mqttd`, `mqtt`, `mqtt-mcp` | this repository | each built by its own `cargo build`, so that the front ends do not get the engine |
| glibc and the C runtime | `gcr.io/distroless/cc-debian13` | the programs link them; SQLite is compiled into `mqttd` |
| Certificate authorities | the same image | to verify brokers |
| `/usr/share/licenses` | this repository and every crate in the build | AGPL-3.0 and the notices that the crates' licenses require |

The programs are licensed under AGPL-3.0-only. Anyone you give the image to, or
let use a modified version over a network, is entitled to the source of that
version.

The container tests use Eclipse Mosquitto as the broker, also named by its
digest. It is not part of the image. The tests of `observed-mqtt-daemon` read
`compose.yaml` and `rust-toolchain.toml` with `serde_yaml_ng` and `toml`.
