# Changing a broker

To add, edit, or remove a broker, see [Setting up brokers](./setup.md).

`mqttd` collects by itself and changes nothing. You can also have it publish a
message, delete a retained one, or stop and start collecting from a broker. This
page shows how, how to limit it, and how to find out what became of a request.

A message can switch on a heater or open a door, so look twice at the topic.

Some words used on this page:

- A **retained message** is a copy that the broker keeps for one topic and sends
  to every new subscriber.
- **QoS** 0 sends a message once, and nobody confirms it. With QoS 1 the broker
  answers that it has the message.

## Who may do it

Every program that your own user runs, on the same machine, without a further
password. `mqttd` refuses every other user. For example, a script of yours can
publish to `venice` as soon as `mqttd` is connected to it.

What such a program can reach is decided by the **broker**. If you never want to
publish, give the login of the profile no right to write. Otherwise allow only the
topics that you need. On Mosquitto:

```text
user historian
topic read zigbee2mqtt/#
topic readwrite testing/#
```

With these rules `testing/lamp` can be written, and nothing else.

An AI agent that uses [the MCP server](./mcp.md) can only read, unless you start the
server with `--allow-control`. Then [you approve each
change](./mcp.md#let-an-agent-ask-for-changes) before it is sent.

## Use it

| Task | Command |
| --- | --- |
| Send a message | `mqtt publish --profile venice testing/lamp --payload on` |
| Send the bytes of a file | `mqtt publish --profile venice testing/lamp --payload-file ./on.bin` |
| Let the broker keep it | `mqtt publish --profile venice testing/lamp --payload on --retain --confirm-topic testing/lamp` |
| Delete the kept message | `mqtt clear-retained --profile venice testing/lamp --confirm-topic testing/lamp` |
| Stop collecting from a broker | `mqtt disconnect --profile venice` |
| Start again, or try at once | `mqtt connect --profile venice` |

Every program on the machine can see a command line. For a payload that is private,
use `--payload-file` or `--stdin` instead of `--payload`. A payload has at most
64 KiB.

- **Retained messages need the topic twice**, because they stay until someone
  replaces or deletes them. `clear-retained` deletes one, never a whole branch, and
  leaves the history in `mqttd` as it is.
- **`disconnect` lasts**, also across a restart, until you run `connect`. Both write
  [`enabled`](./configuration.md#profiles) to the configuration file. Other brokers
  are not interrupted. The time without a connection becomes a gap with the reason
  `disabled`.
- **The file must be the one in use.** If you edited it and did not
  [reload](./daemon.md#apply-an-edited-configuration) it, `connect` and `disconnect`
  are refused, so that they do not put a half-finished edit into effect. They are
  also refused when the file cannot be written, as in
  [the container](./deployment.md#change-the-configuration).
- **Nothing waits for a connection.** While the profile is not connected, a
  publish fails and is not sent later.

## What became of it

Each command prints a *receipt*. Its `outcome` says how far the message is known to
have got:

```mermaid
flowchart LR
    M[mqtt] --> D[mqttd] -->|sent| B[Broker] -->|not shown by any outcome| V[Device]
    B -->|acknowledged| D
```

| `outcome` | Meaning |
| --- | --- |
| `sent` | QoS 0: it was written to the connection. Nothing confirms that it arrived |
| `acknowledged` | QoS 1: the broker has it |
| `acknowledged_no_subscribers` | The broker has it, and says that nobody is subscribed. Only MQTT 5 brokers can say this |
| `session_requested` | The profile will connect. `mqtt connections` shows when it is ready |
| `disconnected` | The connection is closed, and the profile stays off |
| `pending` | `mqttd` is still working on it |
| `rejected` | Refused by the broker, or the configuration could not be changed. Nothing changed |
| `unknown` | It may or may not have happened |

**No outcome shows that a device did something.** Look at what the device reports:

```sh
mqtt history --profile venice testing/lamp/state --since 1m
```

### When it fails

| Code | Meaning | What to do |
| --- | --- | --- |
| `mqtt.broker.unavailable` | The profile is not connected. Nothing was sent | Try again when `mqtt connections` says `ready` |
| `mqtt.broker.rejected` | The broker refused it, or announced a limit that it exceeds. `reason_code` is its number, such as 135 for *not authorized* | Give the login the right to write |
| `mqtt.config.stale_edit` | The configuration file was edited and not reloaded | Run `mqttd reload`, then repeat the command |
| `mqtt.path.unsafe` | The configuration file cannot be written, or others can change it | See [Change the file](./configuration.md#change-the-file-from-rust) |
| `mqtt.daemon.incompatible` | `mqtt` and `mqttd` come from different versions. Nothing was sent | Install the same version of both |
| `mqtt.publish.unknown` | The message may have been sent, but the answer was lost or you stopped the command | Look at the device or the receipt first. Do not simply repeat it |
| `mqtt.request.canceled` | You stopped the command. With a `request_id` in the detail, the profile may have been connected or disconnected all the same. Without one, nothing was sent | Look at `mqtt connections` or the receipt first |
| `mqtt.daemon.busy` | Four changes are already under way | Try again in a moment |
| `mqtt.storage.busy`, `mqtt.storage.low_space`, `mqtt.storage.failed` | The request could not be recorded, so nothing was sent | See [Troubleshooting](./troubleshooting.md#it-stopped-storing) |

An MQTT 3.1.1 broker cannot say that it refused a message. It acknowledges the
message and drops it, so test a new permission with a subscriber of your own.

### Look it up later

Every request has an ID, which the command prints even when no answer came:

```sh
mqtt status --request-id 6f0c0a55-3c39-4f3c-9d52-5a3f3a0c7f0e
```

The answer holds the receipt. `kind` is `profile` for the commands on this page and
`reload` for [`mqttd reload`](./daemon.md#apply-an-edited-configuration). `origin` is
what the program that asked says it is: `cli`, `mcp`, or `library`.

`mqttd` never sends anything twice. It records a request before it acts, refuses
an ID that it has seen before, and never tries again on its own. If it stops while
a request is `pending`, the outcome becomes `unknown` at the next start.

The record holds the program, the time, the profile, topic, QoS, and outcome, and
never the payload. Records expire with
[`storage.retention_days`](./configuration.md#storage-and-limits).

## From Rust

Send any request through [`Client`](./daemon.md#query-it-from-rust):

```rust
use observed_mqtt::model::ControlReceipt;
use observed_mqtt::wire::{Operation, Request, RequestFrame};

let arguments = serde_json::json!({ "profile": "venice", "topic": "testing/lamp", "payload": "on" });
let request = Request::from_arguments(Operation::Publish, arguments)?;
let reply = client.request::<ControlReceipt>(&RequestFrame::new(request)).await;
println!("{}: {:?}", reply.request_id, reply.outcome);
```

`reply.request_id` is there whatever happens. A program that embeds the collector
calls `handle.control` instead.
