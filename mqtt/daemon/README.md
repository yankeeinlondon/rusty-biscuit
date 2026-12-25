# mqttd

`mqttd` is the background service of [MQTT History](../README.md). It collects from your brokers without a desktop or an open terminal, and is the only program that writes the history.

```sh
mqttd check --config ./config.toml
mqttd run --config ./config.toml
mqttd health --runtime-dir ./run
```

Read more: [Running mqttd](../docs/daemon.md), [Configuration](../docs/configuration.md), [Running it in a container](../docs/deployment.md).
