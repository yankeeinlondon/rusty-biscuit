# Collecting From Brokers

The collector connects to every broker in your configuration, subscribes to the
topics you listed, and stores each message it receives. This page shows how to
run it from Rust, how to tell whether it is working, what happens when something
fails, and how to wait for new messages.

The service, [`mqttd`](./daemon.md), runs the collector for you. You can also embed
it in a Rust program with the `engine` feature of the `observed-mqtt` crate, as shown here.
Everything after the first section applies to both.

Some words used on this page:

- A **broker** is the server that devices send their messages to.
- A **profile** is one broker in your configuration, with its own login,
  subscriptions, and history.
- **QoS** (quality of service) is how hard MQTT tries to deliver a message. With
  QoS 0 it is sent once and may be lost. With QoS 1 the broker keeps it until the
  receiver acknowledges it.

## Run a collector

Write a [configuration](./configuration.md), then try the example program. It
prints connection changes until you press Ctrl-C:

```sh
cargo run -p observed-mqtt --features engine --example collect -- ./mqtt.toml
```

In your own program:

```rust
use std::time::{Duration, Instant};
use observed_mqtt::engine::Engine;

let config = observed_mqtt::Config::load("./mqtt.toml".as_ref())?;
let engine = Engine::start(config).await?;

let handle = engine.handle();                 // cheap to clone and share
// ... query through `handle` ...

let report = engine.shutdown(Instant::now() + Duration::from_secs(20)).await?;
assert!(report.clean);
```

`Engine::start` fails only for problems on your side: a file that cannot be
read, a bad certificate, or an archive that another process owns. A broker that
is offline is not an error. The engine keeps trying, and the other profiles are
not affected.

Always call `shutdown`. It stops accepting messages, stores the ones already
accepted, acknowledges them, disconnects, and records a clean stop. If the
deadline passes first, `clean` is `false` and `unsaved` counts the messages that
may be missing. Dropping the engine instead is treated like a crash.

## Is it working?

`handle.status` answers for the whole collector, and `handle.connections` for
each profile. `status.ready` is `true` only when every profile is `ready` and the
archive can be written.

A network connection alone proves nothing, because a broker can accept you and
still refuse every subscription. A profile is `ready` only when the broker has
accepted **all** of its filters at the QoS you asked for:

```mermaid
stateDiagram-v2
    [*] --> starting
    starting --> connecting
    connecting --> subscribing: broker accepts the login
    subscribing --> ready: every filter accepted
    subscribing --> degraded: a filter refused, or given a lower QoS
    degraded --> ready: a retry is accepted
    connecting --> backoff: failed
    ready --> backoff: connection lost
    degraded --> backoff: connection lost
    backoff --> connecting: after a delay
    ready --> stopping: shutdown, or a changed configuration
    stopping --> stopped: shutdown
    stopping --> disabled: switched off
    disabled --> starting: switched on
```

A `degraded` profile still collects what was accepted. Here the broker refused
`#` and accepted `zigbee2mqtt/#`:

```json
{
    "profile": "venice",
    "transport": "mqtts",
    "protocol": "3.1.1",
    "state": "degraded",
    "filters": [
        { "filter": "#", "requested_qos": 1, "grant": { "outcome": "refused", "reason_code": 128 } },
        { "filter": "zigbee2mqtt/#", "requested_qos": 1, "grant": { "outcome": "granted", "qos": 1 } }
    ],
    "reconnects": 0,
    "generation": "12",
    "last_error": {
        "code": "mqtt.broker.rejected",
        "message": "the broker refused or ended the session",
        "retryable": false,
        "detail": { "kind": "broker", "profile": "venice", "reason_code": 128 }
    }
}
```

A profile with `enabled = false` is `disabled`. [`mqtt disconnect`](./control.md#use-it)
sets that and `mqtt connect` takes it back. It does not count when the collector is
asked whether it is ready. If no profile is enabled, the collector is *idle*, which is
not ready either:

```json
{ "ready": false, "idle": true, "profiles_ready": 0 }
```

If the broker refuses the login, `mqtt status` and `mqtt connections` name the
command that changes it, `mqtt connect --edit NAME`. **Planned:** `mqtt` does not have
`--edit` yet. Until it does, edit the
[configuration](./configuration.md#profiles) and run
[`mqttd reload`](./daemon.md#apply-an-edited-configuration).

`generation` counts the profile's connections. Every stored message carries the
generation it arrived on.

## When a broker cannot be reached

The delay between attempts doubles from 1 second up to 60, and starts over after
a connection has worked for 30 seconds. `last_error` keeps the reason for the
latest failure, even while a new attempt is under way:

| Code | Meaning |
| --- | --- |
| `mqtt.broker.unavailable` | There is no working connection. `problem` in the detail says why |
| `mqtt.broker.rejected` | The broker answered with a refusal. `reason_code` is the number it gave |

| `problem` | What to check |
| --- | --- |
| `unreachable`, `refused`, `timeout` | The host, the port, a firewall, or whether the broker is running |
| `closed` | The broker hung up. Two clients with the same `client_id` do this to each other |
| `certificate_untrusted` | Set `ca_file` to the authority that issued the broker's certificate |
| `certificate_name` | The certificate is for another host name. Use that name in `url` |
| `tls` | Any other TLS problem, such as an expired certificate |
| `websocket_rejected` | The path in `url`, or the proxy in front of the broker. `http_status` may say more |
| `protocol` | The broker sent something that is not valid MQTT |
| `subscribe_timeout` | The broker did not answer a subscription within 10 seconds |
| `oversize`, `overload`, `storage`, `suspended` | See [What is stored, and what is lost](#what-is-stored-and-what-is-lost) |

Certificates are always verified, and no option turns that off. The broker's own
words are never repeated in an error, because they can contain private data.

A refused filter is asked for again once a minute. A filter granted at a lower
QoS is kept as it is.

## What is stored, and what is lost

A QoS 1 message is acknowledged only after it is safely on disk:

```mermaid
sequenceDiagram
    participant B as Broker
    participant C as Connection
    participant Q as Queue
    participant A as Archive
    B->>C: message (QoS 1)
    C->>Q: wait in memory
    Q->>A: store a batch
    A-->>Q: committed
    Q->>C: acknowledge
    C->>B: PUBACK
```

If the collector crashes between the last two steps, the broker may send the
message again. You then see it twice, the second time with `dup: true`. Copies
are never merged, because equal messages can also be real repeats.

The collector starts each connection as a new MQTT session. The broker therefore
does not hold messages for it while it is away.

Everything that could not be stored is recorded as a *gap*, so that a missing
message is never mistaken for a quiet device. See
[Was anything listening?](./history.md#was-anything-listening) for how to read
gaps.

| Situation | What happens | Gap `reason` |
| --- | --- | --- |
| QoS 0 messages arrive faster than the disk can store them | The extra messages are dropped and counted | `overload` |
| The same with QoS 1 | The connection is closed without acknowledging, then opened again | `overload` |
| A QoS 0 message with a payload over `limits.message_bytes`, or with more than 32 KiB of properties | The message is dropped and counted under its exact topic. The connection continues | `oversize` |
| The same with QoS 1 | The loss is recorded under its exact topic. The connection is closed without acknowledging, then opened again | `oversize`, then `transport_outage` |
| A packet of more than about 4 MiB | The connection is closed before the packet is read | `oversize` |
| A packet that is not valid MQTT | The connection is closed | `malformed` |
| The disk is full, or the archive cannot be written | All connections close until the archive works again. Messages already accepted are kept and stored later if possible | `storage_failure` |
| The host was asleep | Every connection is renewed | `collector_down` |

Waiting messages are limited per profile (`limits.queue_messages` and
`limits.queue_bytes`) and to 128 MiB for all profiles together. Batches take turns
between profiles, so one busy broker cannot hold back the others.

Over WebSockets, a server can make the collector hold up to 64 MiB of one
WebSocket message in memory before the limits above apply. The WebSocket library
sets that number. Connect only to servers you trust.

### A message that is too large

An acknowledgement tells the broker that a message is safe. `mqttd` therefore
never acknowledges a QoS 1 message that it had to reject, and the only way to
refuse one is to close the connection. `last_error` then has the `problem`
`oversize`, and `mqtt gaps` names the topic.

If that message is *retained*, the broker sends it again on every new
connection. The profile then keeps reconnecting, after a while about once a
minute, and collects almost nothing in between. To stop that, do one of these:

- raise `limits.message_bytes`, up to 4 MiB, if you want to keep such messages
- delete the retained message, for example with
  [`mqtt clear-retained`](./control.md#use-it) while the profile is connected, or
  with another program
- subscribe to narrower filters that leave the topic out
- subscribe with `qos = 0`: such a message is then dropped and counted, and the
  connection continues

The 32 KiB for properties cannot be changed.

## Wait for new messages

`watch` returns when enough matching messages have been stored, or when its time
is up:

```rust
let query = serde_json::from_str(
    r#"{ "profile": "venice", "filter": "zigbee2mqtt/+", "count": 5, "timeout": "15s" }"#,
)?;
let batch = handle.watch(&query).await?.data;
```

| Argument | Default | Limits |
| --- | --- | --- |
| `count` | 5 | 1–100 |
| `timeout` | 15 s | 1–30 s |
| `after_seq` | only new messages | Start after this message ID |

`stop` says why it returned: `count`, `deadline`, `page_limit` (the next message
would not fit in one result), or `gap` (some of the messages you asked for have
expired). To continue without missing anything, pass `resume_seq` as the next
call's `after_seq`.

A watch never subscribes to anything. One of the profile's accepted filters must
already cover the one you ask for, or the answer is `mqtt.watch.uncovered`. For
example, `zigbee2mqtt/#` covers `zigbee2mqtt/+`, but not the other way around.

At most 16 watches run at once, and 8 per profile. One more gives
`mqtt.limit.exceeded`. To cancel a watch, drop its future.

## TLS providers

The TLS library, rustls, needs a cryptography provider. The engine uses the one
your program installed for the whole process, and `ring` if there is none.
It never installs one itself.
