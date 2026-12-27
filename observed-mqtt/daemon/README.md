# mqttd

`mqttd` is the background service of [Observed MQTT](../README.md). It collects from your brokers without a desktop or an open terminal, and is the only program that writes the history.

```sh
mqttd check
mqttd run
mqttd health
mqttd reload            # use an edited configuration
mqttd service install   # run in the background, also after the next login
```

Read more: [Running mqttd](../docs/daemon.md), [Configuration](../docs/configuration.md), [Running it in a container](../docs/deployment.md).
