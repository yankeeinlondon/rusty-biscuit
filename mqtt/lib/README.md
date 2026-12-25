# mqtt

`mqtt` is the Rust library of [MQTT History](../README.md). Broker profiles, topic matching, typed results and errors, and a client for a running `mqttd`. With the `engine` feature it also collects from brokers and owns the history archive.

```rust
use mqtt::topic::{TopicFilter, TopicName};

let filter: TopicFilter = "zigbee2mqtt/+".parse()?;
assert!(filter.matches(&TopicName::new("zigbee2mqtt/kitchen")?));
```

Read more: [Query it from Rust](../docs/daemon.md#query-it-from-rust), [Collecting from brokers](../docs/collection.md), [The history archive](../docs/history.md).
