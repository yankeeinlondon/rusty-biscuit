# MQTT History

A background service that subscribes to one or more existing MQTT brokers and
keeps a local history, so you can find out what a device reported overnight
and whether anything was listening at the time.

**Under construction.** Today you can run the background service, `mqttd`, and
query it with the `mqtt` command or from Rust. The MCP tools are **planned**.

| Package | Provides | Purpose |
| --- | --- | --- |
| `mqtt` (`lib/`) | Rust library | Configuration, topic matching, results, errors, the request contract, and a client for a running `mqttd`. The `engine` feature adds collection and the history archive. |
| `mqtt-daemon` (`daemon/`) | `mqttd` | The collector. It owns the history. |
| `mqtt-cli` (`cli/`) | `mqtt` | Queries for people and scripts. |
| `mqtt-mcp` (`mcp/`) | `mqtt-mcp` | The same queries for an AI agent, over stdio. |

## Install

```sh
cd mqtt
just install
```

## Try it

Write a [configuration](./docs/configuration.md), then check it. Nothing is
created and no broker is contacted:

```sh
mqttd check --config ./config.toml
```

Collect from the configured brokers until you press Ctrl-C:

```sh
mqttd run --config ./config.toml
```

From another terminal, ask whether every broker is being collected. Name the
`runtime_dir` of your configuration:

```sh
mqttd health --runtime-dir ./run
```

Then ask what a device reported, and which devices went quiet:

```sh
export MQTT_RUNTIME_DIR=./run
mqtt history --profile venice zigbee2mqtt/kitchen --since 15m
mqtt silent --profile venice 'zigbee2mqtt/#' --since 6h
```

Use the topic rules from Rust:

```rust
use mqtt::topic::{TopicFilter, TopicName};

let filter: TopicFilter = "zigbee2mqtt/+".parse()?;
assert!(filter.matches(&TopicName::new("zigbee2mqtt/kitchen")?));
```

## Documentation

- [Configuration](./docs/configuration.md): every key, its limits, and how
  errors are reported
- [Running mqttd](./docs/daemon.md): starting, stopping, health checks, logs, and
  querying the service from Rust
- [The mqtt command](./docs/cli.md): every question it answers, output formats,
  scripts, and exports
- [Collecting from brokers](./docs/collection.md): embedding the collector,
  telling whether it works, what is lost when something fails, and waiting for messages
- [The history archive](./docs/history.md): storing and reading messages, telling
  silence from an outage, and retention
- [Dependencies](./docs/dependencies.md): what each package links and why
