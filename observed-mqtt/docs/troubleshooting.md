# Troubleshooting

Start with the question you have. Each section ends with what to do. The commands
need a running [`mqttd`](./daemon.md); in a container, put
`docker exec mqtt-history` in front of them.

## A device stopped reporting

An empty answer does not prove that the device is quiet. Ask in this order:

```mermaid
flowchart TD
    A["mqtt history --profile venice TOPIC --since 6h"] --> B{Coverage?}
    B -->|complete| C[The device sent nothing.<br/>Check the device]
    B -->|partial| D["mqtt gaps --profile venice --since 6h"]
    B -->|unknown| E["mqtt connections"]
    D --> F[Messages may be missing<br/>in the times shown]
    E --> G[No accepted subscription<br/>covers this topic]
```

`mqtt silent --profile venice 'zigbee2mqtt/#' --since 6h` answers the same
question for many devices at once.

A **retained** message is a copy that the broker keeps and sends to every new
subscriber. It can be weeks old, and arrives again each time `mqttd` reconnects.
`mqtt history` marks it, and it never counts as a sign of life.

## Nothing arrives, but the profile is `ready`

`ready` means that the broker accepted the subscriptions. Some brokers accept
one that the user is not allowed to read, and then deliver nothing. Mosquitto
does this when its permissions come from an `acl_file`.

Compare with another program that uses the same login:

```sh
mosquitto_sub -h venice.example.com -p 8883 -u historian -P "$password" -t 'zigbee2mqtt/#' -v
```

If that is empty too, give the user read access on the broker, such as
`topic read zigbee2mqtt/#`.

## `mqttd health` says `not ready`

`no broker is enabled` means that there is nothing to collect: connect or add a broker.
Otherwise it names each profile and the reason. `mqtt connections` shows the same with every
filter.

| State | Meaning | What to do |
| --- | --- | --- |
| `backoff` | There is no connection | Look up the `problem` in [When a broker cannot be reached](./collection.md#when-a-broker-cannot-be-reached) |
| `degraded` | Connected, but the broker refused a filter or granted a lower QoS | Allow the filter on the broker, or remove it from the configuration and [reload](./daemon.md#apply-an-edited-configuration). The other filters work meanwhile |
| `connecting`, `subscribing` | A normal start | Wait a few seconds |
| `disabled` | Someone disconnected it, or the configuration says `enabled = false` | [`mqtt connect`](./control.md#use-it) |

If a profile keeps returning to `backoff` with the `problem` `oversize`, the
broker sends it a message over a size limit, often a retained one.
[A message that is too large](./collection.md#a-message-that-is-too-large) lists
what you can do.

Two cases over WebSockets look alike and are not:

- The **path** in `url` is wrong. A proxy or broker that checks it answers with
  `websocket_rejected`, and there is no connection.
- The path is right and **every filter is refused**. The connection works, the
  profile is `degraded`, and each filter shows `refused`.

If the profiles are fine, the archive is not. See the next section.

## It stopped storing

| Error | What to do |
| --- | --- |
| `mqtt.storage.low_space` | Less than `storage.min_free_bytes` is free. Free some space, or lower [`retention_days` or `max_payload_bytes`](./history.md#retention) and restart |
| `mqtt.storage.failed` | Look up its `problem` in [Errors](./history.md#errors) |

Storing resumes by itself when the cause is gone. Queries work the whole time.

## A message I published had no effect

`acknowledged` means only that the broker has it. Ask in this order:

1. `mqtt history --profile venice TOPIC --since 5m`: did it come back? This works
   if the profile subscribes to the topic.
2. If not, the broker may have dropped it. An MQTT 3.1.1 broker cannot say so.
   Check that the login may write to this topic.
3. If it did, the device ignored it. Compare the topic and the payload with the
   device's manual; capital letters count.

[When it fails](./control.md#when-it-fails) lists the errors of `mqtt publish`.

## A gap I did not expect

`mqtt gaps` gives the reason. [Was anything listening?](./history.md#was-anything-listening)
explains each one. The two that surprise people most:

- `collector_down`, *uncertain*: the service was killed, or its host slept or
  crashed. In a container, check that `stop_grace_period` is longer than
  `--stop-timeout`, and that it did not run out of memory:
  `docker inspect --format '{{.State.OOMKilled}}' mqtt-history`.
- `overload`: messages came faster than the disk could store them. Subscribe to
  less, or raise `limits.queue_messages`.

An `oversize` gap names the topic of a message that was larger than
`limits.message_bytes` allows.

## `mqtt` cannot reach the service

| Error | What to do |
| --- | --- |
| `mqtt.daemon.unavailable` | `mqttd service status` says whether [the background service](./daemon.md#run-it-in-the-background) runs. Start it, or `mqttd run`, or correct `--runtime-dir` |
| `mqtt.path.unsafe` | You are another user than the service. Run `mqtt` as the same user, and do not open the directory to others |
| `mqtt.daemon.incompatible` | The programs come from different versions. Install one version |

## The background service does not start

`mqttd service start` says why. [The table of
problems](./daemon.md#run-it-in-the-background) says what to do about each one. For
`no_answer`, look at the log that the message names, or see the error directly:

```sh
mqttd service stop
mqttd run
```

## An agent cannot publish

| What you see | What to do |
| --- | --- |
| The agent has no tool for it | Start `mqtt-mcp` with [`--allow-control`](./mcp.md#let-an-agent-ask-for-changes). If it is there already, the host cannot show forms |
| `mqtt.mcp.approval_failed` | Nothing was sent. The `problem` says whether someone declined or nobody was asked |

## A change to the configuration is refused

| Error | What to do |
| --- | --- |
| `mqtt.config.stale_edit` | The file changed while you were editing. Start again from what it says now |
| `mqtt.path.unsafe` | The message names the path and the reason, for example that others can write to a directory above the file. On Windows, look at its access list with `icacls` |

[Changing the file](./configuration.md#change-the-file-from-rust) explains both.

## An edit of the configuration has no effect

`mqttd` uses an edited file only after [`mqttd reload`](./daemon.md#apply-an-edited-configuration).
If that fails, nothing of the edit is in use, and the message says why.

## A broker cannot be added

[When setup fails](./setup.md#when-it-fails) explains each code. Two that surprise people:

| What you see | What to do |
| --- | --- |
| The certificate is not trusted | The broker's certificate comes from an authority of its own. Give its PEM file with `--ca-file`. Setup does not fall back to a connection without encryption |
| `mqtt.setup.probe_failed` | `mqttd` is not beside `mqtt` or in `PATH`, or it is another version |

## `unknown field` for `control`

The table [`[control]`](./configuration.md#a-control-table) does not exist any more.
Remove it.

## The container does not start

`docker logs mqtt-history` says why.

| Message | What to do |
| --- | --- |
| `password_file: cannot be read` | The files in `secrets` must belong to the ID 10001 |
| `/data: can be used by other users` | The volume was created by something else. Use a new, empty one, or give it to 10001 with mode 700 |
| `mqtt.storage.busy` | Another container uses the same volume |
