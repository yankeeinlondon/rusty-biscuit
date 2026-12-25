# MQTT History

A background service that subscribes to one or more existing MQTT brokers and
keeps a local history, so you can find out what a device reported overnight
and whether anything was listening at the time.

**Under construction.** Today you can validate a configuration with
`mqttd check` and build on the library's types. Collection, the query commands,
and the MCP tools are **planned**.

| Package | Provides | Purpose |
| --- | --- | --- |
| `mqtt` (`lib/`) | Rust library | Configuration, topic matching, results, errors, and the request contract. The `engine` feature adds collection and storage. |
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

Use the topic rules from Rust:

```rust
use mqtt::topic::{TopicFilter, TopicName};

let filter: TopicFilter = "zigbee2mqtt/+".parse()?;
assert!(filter.matches(&TopicName::new("zigbee2mqtt/kitchen")?));
```

## Documentation

- [Configuration](./docs/configuration.md): every key, its limits, and how
  errors are reported
- [Dependencies](./docs/dependencies.md): what each package links and why
