# Changing a broker

`mqttd` only listens, unless you allow more. This page shows how to let a person,
a script, or an AI agent publish a message, delete a retained one, or disconnect
a broker, how to limit what each of them can do, and how to find out what became
of a request.

A message can switch on a heater or open a door. Allow only what you need, below
topics that you chose for it.

Some words used on this page:

- A **retained message** is a copy that the broker keeps for one topic and sends
  to every new subscriber.
- **QoS** 0 sends a message once, and nobody confirms it. With QoS 1 the broker
  answers that it has the message.
- A **control token** is a random secret in a file. Whoever has the file can do
  what its *grants* allow.

## Allow it

1. Create a token, and let only the user that runs `mqttd` read it:

   ```sh
   (umask 077; openssl rand -hex 32 > ./secrets/lab-control)
   ```

2. Say in the [configuration](./configuration.md) what its owner may do:

   ```toml
   [control]
   enabled = true

   [[control.grants]]
   principal = "lab-cli"
   token_file = "./secrets/lab-control"
   profile = "venice"
   actions = ["publish"]
   topic_prefix = "testing/"
   max_qos = 1
   ```

3. Let the broker accept it, too. Give the login of this profile the right to
   write, and nothing beyond the same topics. On Mosquitto:

   ```text
   user historian
   topic read zigbee2mqtt/#
   topic readwrite testing/#
   ```

4. Check the file with `mqttd check`, and restart `mqttd`.
   It reads grants and tokens only when it starts.

This grant allows `testing/lamp` at QoS 0 or 1. It does not allow a retained
message, `home/lamp`, or another profile.

### Grants

| Key | Required | Rule |
| --- | --- | --- |
| `principal` | yes | Your name for whoever holds the token, for the records. Written like a profile `id`, and not `anonymous` |
| `token_file` | yes | A file with 64 lowercase hexadecimal digits. One line ending after them is allowed |
| `profile` | yes | The `id` of one profile in this file |
| `actions` | yes | Either `publish` and `clear_retained`, or `connect` and `disconnect` |
| `topic_prefix` | for topics | Where topics must start. It ends in `/` and has no wildcard, and something must follow it |
| `max_qos` | no | `0` or `1`. Default `0`. `clear_retained` needs `1` |
| `allow_retain` | no | Whether messages may be retained. Default `false`. `clear_retained` needs `true` |

The last three belong to `publish` and `clear_retained` only.

- **One grant must allow the whole request.** Two never add up: with QoS 1 in one
  grant and retained messages in another, nobody can send a retained message at
  QoS 1.
- **Capital letters and slashes count.** `testing/` covers neither `Testing/lamp`
  nor `testing`.
- **One token per principal.** Two principals cannot share a token. One principal
  can have up to 64 grants with the same token.
- A disabled section is still checked, so that switching it on brings no surprise.

## Use it

| Task | Command | Action it needs |
| --- | --- | --- |
| Send a message | `mqtt publish --profile venice testing/lamp --payload on` | `publish` |
| Send the bytes of a file | `mqtt publish --profile venice testing/lamp --payload-file ./on.bin` | `publish` |
| Let the broker keep it | `mqtt publish --profile venice testing/lamp --payload on --retain --confirm-topic testing/lamp` | `publish`, with `allow_retain` |
| Delete the kept message | `mqtt clear-retained --profile venice testing/lamp --confirm-topic testing/lamp` | `clear_retained` |
| Stop collecting from a broker | `mqtt disconnect --profile venice` | `disconnect` |
| Start again, or try at once | `mqtt connect --profile venice` | `connect` |

Every command also needs `--control-token-file ./secrets/lab-control`. Only a file
works: a token in a command line could be seen by every program on the machine.
The same is true for `--payload`, so use `--payload-file` or `--stdin` for a
payload that is private. A payload has at most 64 KiB.

- **Retained messages need the topic twice**, because they stay until someone
  replaces or deletes them. `clear-retained` deletes one, never a whole branch, and
  leaves the history in `mqttd` as it is.
- **`disconnect` lasts** until `connect` or a restart of `mqttd`. Meanwhile
  [`mqttd health`](./daemon.md#is-it-working) says that it is not ready, and the
  time becomes a gap with the reason `disabled`.
- **Nothing waits for a connection.** While the profile is not connected, a
  publish fails and is not sent later.

An AI agent gets the same through tools. See
[Let an agent change something](./mcp.md#let-an-agent-change-something).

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
| `disconnected` | The connection is closed |
| `pending` | `mqttd` is still working on it |
| `rejected`, `denied` | Refused by the broker, or by the grants. Nothing changed |
| `unknown` | It may or may not have happened |

**No outcome shows that a device did something.** Look at what the device reports:

```sh
mqtt history --profile venice testing/lamp/state --since 1m
```

### When it fails

| Code | Meaning | What to do |
| --- | --- | --- |
| `mqtt.control.denied` | No grant of this token allows it, or control is off | Change the configuration, if it should be allowed |
| `mqtt.broker.unavailable` | The profile is not connected. Nothing was sent | Try again when `mqtt connections` says `ready` |
| `mqtt.broker.rejected` | The broker refused it, or announced a limit that it exceeds. `reason_code` is its number, such as 135 for *not authorized* | Give the login the right to write |
| `mqtt.publish.unknown` | The message may have been sent, but the answer was lost or you stopped the command | Look at the device or the receipt first. Do not simply repeat it |
| `mqtt.request.canceled` | You stopped the command. With a `request_id` in the detail, the profile may have been connected or disconnected all the same. Without one, nothing was sent | Look at `mqtt connections` or the receipt first |
| `mqtt.daemon.busy` | Four changes are already under way | Try again in a moment |
| `mqtt.storage.busy`, `mqtt.storage.low_space`, `mqtt.storage.failed` | The request could not be recorded, so nothing was sent | See [Troubleshooting](./troubleshooting.md#it-stopped-storing) |

An MQTT 3.1.1 broker cannot say that it refused a message. It acknowledges the
message and drops it, so test a new grant with a subscriber of your own.

### Look it up later

Every request has an ID, which the command prints even when no answer came:

```sh
mqtt status --request-id 6f0c0a55-3c39-4f3c-9d52-5a3f3a0c7f0e \
    --control-token-file ./secrets/lab-control
```

Only the token that made the request finds its receipt, and only while a grant
still covers it. For anyone else it looks as if the request never existed.

`mqttd` never sends anything twice. It records a request before it acts, refuses
an ID that it has seen before, and never tries again on its own. If it stops while
a request is `pending`, the outcome becomes `unknown` at the next start.

The record holds who asked, when, the profile, topic, QoS, and outcome, and never
the payload or the token. Denied requests are recorded as well. Records expire with
[`storage.retention_days`](./configuration.md#storage-and-limits).

## Take it away again

1. Remove the grant, or set `enabled = false` to end all control.
2. Remove the right to write from the broker's login.
3. Restart `mqttd`, and any AI host that uses `mqtt-mcp`.

Collecting and the history are not affected.

To replace a token, write a new one to the file and restart `mqttd`. Receipts stay
with the principal, so the new token finds the old ones.

## From Rust

Send any request with a token through [`Client`](./daemon.md#query-it-from-rust):

```rust
use observed_mqtt::model::ControlReceipt;
use observed_mqtt::wire::{Operation, Request, RequestFrame};

let token = observed_mqtt::control::policy::read_token("./secrets/lab-control".as_ref())?;
let arguments = serde_json::json!({ "profile": "venice", "topic": "testing/lamp", "payload": "on" });
let request = Request::from_arguments(Operation::Publish, arguments)?;
let reply = client.request::<ControlReceipt>(&RequestFrame::new(request).with_token(token)).await;
println!("{}: {:?}", reply.request_id, reply.outcome);
```

`reply.request_id` is there whatever happens. A program that embeds the collector
calls `handle.control` instead.
