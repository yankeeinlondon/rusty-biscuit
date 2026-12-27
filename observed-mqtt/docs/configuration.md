# Configuring mqttd

`mqttd` reads one TOML file. It says where to keep history, which brokers to
connect to, and which topics to subscribe to. This page shows a small working
file, how to check it, and then every key.

Once the file is ready, see [Running mqttd](./daemon.md).

## A minimal configuration

```toml
version = 1

[[profiles]]
id = "venice"
url = "mqtts://venice.example.com:8883"
protocol = "3.1.1"
client_id = "rb-venice-history"
username = "historian"
password_file = "./secrets/venice"
subscriptions = [
    { filter = "zigbee2mqtt/#", qos = 1 },
]
```

Each `[[profiles]]` entry is one broker. Repeat it to collect from several: one
`mqttd` serves them all.

## Where things are

Save the file in the standard place, and neither `mqttd` nor the programs that
query it need any options:

| What | Linux and macOS | Windows |
| --- | --- | --- |
| Configuration | `~/.config/observed-mqtt/config.toml` | `%APPDATA%\observed-mqtt\config.toml` |
| History (`data_dir`) | `~/.local/share/observed-mqtt/data` | `%LOCALAPPDATA%\observed-mqtt\data` |
| Where programs find the service (`runtime_dir`) | `~/.local/share/observed-mqtt/run` | `%LOCALAPPDATA%\observed-mqtt\run` |

`mqttd` creates the last two. On Linux and macOS, `XDG_CONFIG_HOME` replaces
`~/.config`, and `XDG_DATA_HOME` replaces `~/.local/share`. Set them for every
program or for none, or the programs will look in different places.

To use another file, give `--config`. To move a directory, name it in the file.
You need that to run a second `mqttd`, for example to test a new version: it
needs a `data_dir` and a `runtime_dir` of its own.

## Check it

```sh
mqttd check
```

The command reads the file and every password, certificate, key, and control token
file it names. It creates nothing and contacts no broker.

| Exit code | Meaning |
| --- | --- |
| 0 | The configuration is usable |
| 1 | A key or file was refused; the reason is on standard error |
| 2 | The command line itself was wrong |

A refusal gives the file, line, column, key, and rule, and stops at the first
problem:

```text
mqttd: ./config.toml:13:39: profiles[0].subscriptions[0].qos: must be between 0 and 1 (mqtt.config.invalid)
```

The rejected value is never printed, because it could be a password. For the
same reason, a problem with a credential file names the key
(`profiles[0].password_file`) and not the file's path.

These are refused everywhere: a key that is not listed below, a key given
twice, a value of the wrong type, and a file larger than 1 MiB.

## Top-level keys

| Key | Required | Rule |
| --- | --- | --- |
| `version` | yes | `1` |
| `data_dir` | no | Where history is stored. Default: [the standard place](#where-things-are). [Private to your user](./daemon.md#who-can-reach-it) |
| `runtime_dir` | no | Where local programs find the service. Default: [the standard place](#where-things-are). If you change it, tell those programs with `--runtime-dir` or `MQTT_RUNTIME_DIR`; `mqttd run` does not read that variable. Private like `data_dir`, and a different directory |

A relative path anywhere in the file resolves beside the configuration file,
not in the directory you run the command from. With `/etc/mqtt/config.toml`,
`./data` is `/etc/mqtt/data`.

## Profiles

You need 1 to 16 profiles.

| Key | Required | Rule |
| --- | --- | --- |
| `id` | yes | Your name for the broker. 1 to 32 characters: a lowercase letter, then lowercase letters, digits, `_`, or `-`. Unique |
| `url` | yes | See [Broker URLs](#broker-urls) |
| `protocol` | yes | `"3.1.1"` or `"5"`, in quotes |
| `client_id` | yes | The MQTT client ID, 1 to 128 bytes. Unique, and not used by any other program on that broker: a broker disconnects the older of two clients that share an ID |
| `username` | no | Not empty |
| `password_file` | no | A file holding the password. Requires `username` |
| `allow_plaintext` | no | `true` permits a `username` over `mqtt` or `ws`, which sends it unencrypted. Default `false` |
| `ca_file` | no | A PEM bundle to trust instead of the system's certificate authorities. TLS only |
| `cert_file`, `key_file` | no | A client certificate and its key, in PEM. Give both or neither. TLS only |
| `subscriptions` | yes | 1 to 128 entries, each with a `filter` and a `qos` |

A password file holds up to 16 KiB of UTF-8. One line ending at its very end is
dropped, so `echo secret > file` works; other spaces and blank lines count as
part of the password.

### Broker URLs

A URL needs a scheme, a host, and an explicit port.

| Scheme | Transport | Path |
| --- | --- | --- |
| `mqtt` | TCP | none, or `/` |
| `mqtts` | TCP with TLS | none, or `/` |
| `ws` | WebSocket | kept exactly as written; `/mqtt` when omitted |
| `wss` | WebSocket with TLS | kept exactly as written; `/mqtt` when omitted |

For example, `wss://london.example.com:8084` connects to
`wss://london.example.com:8084/mqtt`. Credentials, a query (`?`), or a fragment
(`#`) in the URL are refused.

### Subscriptions

A filter selects topics by level, where `/` separates levels:

| Filter | Matches | Does not match |
| --- | --- | --- |
| `home/kitchen` | `home/kitchen` | `home/Kitchen` |
| `home/+` | `home/kitchen` | `home`, `home/kitchen/light` |
| `home/#` | `home`, `home/kitchen/light` | `homely` |
| `#` | every topic that does not start with `$` | `$SYS/broker` |

`+` must fill a whole level and `#` must be the whole last level. Shared and
exclusive subscriptions (`$share/…`, `$exclusive/…`) are not supported. `qos`
is `0` or `1`. The same filter may appear only once in a profile.

## Storage and limits

Both tables and all their keys are optional.

```toml
[storage]
retention_days = 30

[limits]
message_bytes = 1048576
```

| Key | Default | Range | Meaning |
| --- | --- | --- | --- |
| `storage.retention_days` | 30 | 1–3650 | How long messages are kept |
| `storage.max_payload_bytes` | 10737418240 (10 GiB) | 1 MiB–1 TiB | Payload bytes kept across all profiles. The database file is larger |
| `storage.min_free_bytes` | 536870912 (512 MiB) | 1 MiB–1 TiB | Free disk space below which storing stops |
| `storage.batch_messages` | 100 | 1–500 | Most messages written at once |
| `storage.batch_ms` | 50 | 1–1000 | Longest wait before a write, in milliseconds |
| `limits.message_bytes` | 1048576 (1 MiB) | 1 byte–4 MiB | Largest payload accepted. A larger one is recorded as lost, and with QoS 1 it also [ends the connection](./collection.md#a-message-that-is-too-large) |
| `limits.queue_messages` | 2048 | 1–8192 | Messages waiting to be stored, per profile |
| `limits.queue_bytes` | 33554432 (32 MiB) | 1–128 MiB | Bytes waiting to be stored, per profile |

`storage.max_payload_bytes` must be at least `limits.message_bytes`.
`limits.queue_bytes` must hold one largest message: `limits.message_bytes` plus
65,535 bytes of topic and 32 KiB of properties.

## Broker control

Without this section, or with `enabled = false`, nobody can publish or change a
connection:

```toml
[control]
enabled = false
```

With `enabled = true` you need 1 to 64 `[[control.grants]]`, each of which allows
one token holder some actions for one profile.
[Changing a broker](./control.md#allow-it) has an example and every key.

## Handle errors in Rust

`Config::load` returns a `ConfigError` with the same facts as typed values:

```rust
use observed_mqtt::{Config, Violation};

match Config::load("config.toml".as_ref()) {
    Ok(config) => println!("{} profiles", config.profiles.len()),
    Err(error) if *error.violation() == Violation::NotFound => println!("no configuration yet"),
    Err(error) => eprintln!("{error}"),
}
```

`Config::load` opens only the configuration. Call `config.check_files()` to
read the credential files too, as `mqttd check` does.
