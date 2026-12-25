# MQTT Dependencies

What each of the four packages links, why, and the rules an upgrade must keep.

## Who links what

| Package | Links |
| --- | --- |
| `mqtt`, default features | Types and validation only: serde, serde_json, serde_path_to_error, toml, chrono, uuid, base64, thiserror |
| `mqtt`, `engine` feature | The above, two MQTT clients, and SQLx with bundled SQLite |
| `mqtt-daemon` | `mqtt` with `engine`, clap |
| `mqtt-cli` | clap |
| `mqtt-mcp` | `mqtt` without `engine`, clap, rmcp |

`just deps-check`, which `just lint` runs, enforces the split: a front end must
not link the engine, and the daemon must not link a terminal, GUI, or MCP
crate.

## Two MQTT clients

`rumqttc-next` speaks MQTT 5 and `rumqttc-v4-next` speaks MQTT 3.1.1. Both name
their library `rumqttc`, so `mqtt/lib/Cargo.toml` renames them `mqtt5` and
`mqtt311`. The names are private: no public type of `mqtt` mentions either.
Both are used in manual acknowledgement mode, so that a message can be stored
before the broker is told it arrived. A test pins that mode for each.

Their default TLS feature selects rustls with `aws-lc-rs`. When a build also
compiles rustls's `ring` provider, rustls cannot pick one by itself, so the
**daemon** must install a provider at startup. The library must not: a
process-wide provider is the host program's choice.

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

`mqtt-mcp` uses `rmcp` 3.17 while the AI packages get 0.13 through `rig-core`.
They coexist because no rmcp type crosses a package boundary.
