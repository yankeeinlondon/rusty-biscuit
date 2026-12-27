# mqtt

`mqtt` is the command of [Observed MQTT](../README.md). It sets up the brokers to collect from, and asks a running `mqttd` what your devices reported, which ones went quiet, and whether anything was listening.

```sh
mqtt connect --add
mqtt history --profile venice zigbee2mqtt/kitchen --since 15m
mqtt silent --profile venice 'zigbee2mqtt/#' --since 6h
```

Read more: [Setting up brokers](../docs/setup.md), [The mqtt command](../docs/cli.md), [Troubleshooting](../docs/troubleshooting.md).
