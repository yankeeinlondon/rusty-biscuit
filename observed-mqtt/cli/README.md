# mqtt

`mqtt` is the command of [Observed MQTT](../README.md). It asks a running `mqttd` what your devices reported, which ones went quiet, and whether anything was listening.

```sh
mqtt history --profile venice zigbee2mqtt/kitchen --since 15m
mqtt silent --profile venice 'zigbee2mqtt/#' --since 6h
```

Read more: [The mqtt command](../docs/cli.md), [Troubleshooting](../docs/troubleshooting.md).
