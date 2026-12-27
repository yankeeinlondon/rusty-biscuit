# Observed MQTT

A background service that subscribes to one or more existing MQTT brokers and
keeps a local history, so you can find out what a device reported overnight
and whether anything was listening at the time.

You run the service, `mqttd`, directly or in a container, and query it with the
`mqtt` command, from an AI agent, or from Rust. By itself it only listens. You can
also [publish through it](./docs/control.md).

| Package | Provides | Purpose |
| --- | --- | --- |
| `observed-mqtt` (`lib/`) | Rust library | Configuration, topic matching, results, errors, the request contract, and a client for a running `mqttd`. The `engine` feature adds collection and the history archive. |
| `observed-mqtt-daemon` (`daemon/`) | `mqttd` | The collector. It owns the history. |
| `observed-mqtt-cli` (`cli/`) | `mqtt` | Broker setup, and queries for people and scripts. |
| `observed-mqtt-mcp` (`mcp/`) | `mqtt-mcp` | The same queries for an AI agent, over stdio. |

## Install

```sh
cd observed-mqtt
just install
```

## Try it

[Add your first broker](./docs/setup.md). This asks for its address and what to
collect, tries it, and offers to collect in the background from now on:

```sh
mqtt connect --add
```

If you declined the offer, collect in this terminal until you press Ctrl-C:

```sh
mqttd run
```

The settings are in [one file](./docs/configuration.md), which you can also write
yourself.

From another terminal, ask whether every broker is being collected:

```sh
mqttd health
```

Then ask what a device reported, and which devices went quiet:

```sh
mqtt history --profile venice zigbee2mqtt/kitchen --since 15m
mqtt silent --profile venice 'zigbee2mqtt/#' --since 6h
```

To let an AI agent ask the same questions, give its host the command
`mqtt-mcp`; see [MCP tools](./docs/mcp.md). It only reads, unless you let it ask you to
approve changes.

To keep collecting while nobody is logged in, run it
[in a container](./docs/deployment.md).

Use the topic rules from Rust:

```rust
use observed_mqtt::topic::{TopicFilter, TopicName};

let filter: TopicFilter = "zigbee2mqtt/+".parse()?;
assert!(filter.matches(&TopicName::new("zigbee2mqtt/kitchen")?));
```

## Documentation

- [Setting up brokers](./docs/setup.md): adding, changing, and removing brokers with
  `mqtt connect`, by hand or in a script
- [Configuration](./docs/configuration.md): every key, its limits, and how
  errors are reported
- [Running mqttd](./docs/daemon.md): starting, stopping, the background service, health
  checks, applying an edited configuration, logs, and querying the service from Rust
- [Running it in a container](./docs/deployment.md): setup, backup and restore,
  new versions, and measured performance
- [The mqtt command](./docs/cli.md): every question it answers, output formats,
  scripts, and exports
- [MCP tools](./docs/mcp.md): connecting an AI agent, the tools it gets, and why
  what they return must not be trusted
- [Changing a broker](./docs/control.md): publishing, deleting a retained
  message, or disconnecting, and finding out what became of it
- [Collecting from brokers](./docs/collection.md): embedding the collector,
  telling whether it works, what is lost when something fails, and waiting for messages
- [The history archive](./docs/history.md): storing and reading messages, telling
  silence from an outage, and retention
- [Troubleshooting](./docs/troubleshooting.md): a device that stopped reporting, a
  service that is not ready, unexpected gaps
- [Security](./docs/security.md): who can read the history, and what the service
  can do to a broker
- [Testing](./docs/testing.md): the test commands, for people who change the
  packages
- [Dependencies](./docs/dependencies.md): what each package links and why
