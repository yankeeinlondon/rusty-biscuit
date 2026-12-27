# Configuring mqttd

You do not have to write this file yourself: [`mqtt connect --add`](./setup.md) asks for
what it needs, tries the broker, and keeps your comments when it changes the file later.

`mqttd` reads one TOML file. It says where to keep history, which brokers to
connect to, and which topics to subscribe to. This page shows a small working
file, how to check it, and then every key.

Once the file is ready, see [Running mqttd](./daemon.md). A running `mqttd` uses an
edited file after [`mqttd reload`](./daemon.md#apply-an-edited-configuration).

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

The command reads the file and every password, certificate, and key file it
names. A certificate file must hold valid PEM, and a client key must belong
to its certificate. The command creates nothing and contacts no broker.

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

A usable configuration can still deserve attention. These warnings go to standard
error and leave the exit code at 0:

```text
mqttd: warning: 1 password file can be read by other users
mqttd: warning: 2 password files in the secrets directory are not used by this configuration
```

For the first, take away the access of others, for example with `chmod 600`. It is
normal for a password that a container mounts read-only. The second counts files that
[setup made](#where-setup-keeps-passwords) and no profile names any more. You can
delete them.

These are refused everywhere: a key that is not listed below, a key given
twice, a value of the wrong type, and a file larger than 1 MiB.

## Top-level keys

| Key | Required | Rule |
| --- | --- | --- |
| `version` | yes | `1` |
| `data_dir` | no | Where history is stored. Default: [the standard place](#where-things-are). [Private to your user](./daemon.md#who-can-reach-it) |
| `runtime_dir` | no | Where local programs find the service. Default: [the standard place](#where-things-are). If you change it, tell those programs with `--runtime-dir` or `MQTT_RUNTIME_DIR`, or `mqtt` with `--config`; `mqttd run` does not read that variable. Private like `data_dir`, and a different directory |

A relative path anywhere in the file resolves beside the configuration file,
not in the directory you run the command from. With `/etc/mqtt/config.toml`,
`./data` is `/etc/mqtt/data`.

## Profiles

The `id` is the name of the broker's history. When a broker moves to another address,
change `url` and keep the `id`: the history goes on, with a gap for the time in
between. It also goes on when you remove a profile and add the same `id` again later.
Give a different broker a different `id`, or the two histories mix.

A file has 0 to 16 profiles. To have none, for example before you add the first
broker, write `profiles = []`. A file that does not mention `profiles` at all is
refused, because that is more likely a mistake.

| Key | Required | Rule |
| --- | --- | --- |
| `id` | yes | Your name for the broker. 1 to 32 characters: a lowercase letter, then lowercase letters, digits, `_`, or `-`. Unique |
| `enabled` | no | `false` keeps the profile and its history without connecting to the broker. Default `true`. [`mqtt disconnect` and `mqtt connect`](./control.md#use-it) change it |
| `url` | yes | See [Broker URLs](#broker-urls) |
| `protocol` | yes | `"3.1.1"` or `"5"`, in quotes |
| `client_id` | yes | The MQTT client ID, 1 to 128 bytes. Unique, and not used by any other program on that broker: a broker disconnects the older of two clients that share an ID |
| `username` | no | Not empty |
| `password_file` | no | A file holding the password. Requires `username` |
| `allow_plaintext` | no | `true` permits a `username` over `mqtt` or `ws`, which sends it unencrypted. Default `false` |
| `plaintext_url` | no | The address that `allow_plaintext` is meant for. See [Logins without encryption](#logins-without-encryption) |
| `ca_file` | no | A PEM bundle to trust instead of the system's certificate authorities. TLS only |
| `cert_file`, `key_file` | no | A client certificate and its key, in PEM. Give both or neither. TLS only |
| `subscriptions` | yes | 1 to 128 entries, each with a `filter` and a `qos` |

A password file holds up to 16 KiB of UTF-8. One line ending at its very end is
dropped, so `echo secret > file` works; other spaces and blank lines count as
part of the password.

### Logins without encryption

Over `mqtt` or `ws`, anyone on the network can read the login. `allow_plaintext = true`
says that you accept that. To accept it for one address only, name the address too:

```toml
url = "mqtt://10.0.0.2:1883"
username = "historian"
allow_plaintext = true
plaintext_url = "mqtt://10.0.0.2:1883"
```

If someone later changes `url` and forgets this line, the file is refused, and the
password does not travel to the new address. `plaintext_url` needs
`allow_plaintext = true` and must name the same address as `url`. Changes made through
the [Rust editor](#change-the-file-from-rust) always write it.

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

### Where setup keeps passwords

You can keep a password file anywhere. [`mqtt connect`](./setup.md) makes one
in `secrets`, beside the configuration, and names it in the file:

```text
~/.config/observed-mqtt/
├── config.toml
├── config.toml.lock
└── secrets/
    ├── .gitignore
    └── mqtt-3f0c…e1
```

- Only your user can read `secrets`. If others can, or if it is a symlink, nothing is
  written there.
- Its `.gitignore` contains `*`, so the passwords are never committed. Keep that line:
  without it, no password is added.
- Each new password gets a new file. The old file goes away once nothing uses it. Only
  files with such a generated name are ever deleted, never a file of yours.
- `config.toml.lock` lets two programs take turns. It is empty and stays there.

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

## A `[control]` table

There is none. A file that has one is refused with `unknown field`. Older versions
used it for tokens that allowed a program to publish. Remove it and the token files:
[every program of your own user](./control.md#who-may-do-it) may ask for a change
now, and the broker decides what the login may write.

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

## Change the file from Rust

`observed_mqtt::config_edit` adds, edits, switches, and removes profiles. It keeps
your comments, the order, and everything that a change does not mention:

```rust
use observed_mqtt::config_edit::{Change, EditSnapshot};

let snapshot = EditSnapshot::open("config.toml".as_ref())?;
let saved = snapshot.commit(&[
    Change::SetEnabled("venice".parse()?, false),
    Change::Remove("london".parse()?),
])?;
```

All changes of one `commit` are saved together, or none is. The new file replaces the
old one in a single step, so no reader ever sees half of it.

```mermaid
flowchart TD
    A[EditSnapshot::open<br/>remembers the file] --> B[commit: wait for the lock]
    B --> C{Is the file still<br/>as remembered?}
    C -->|no| D[mqtt.config.stale_edit<br/>nothing was saved]
    C -->|yes| E[Check the result like mqttd check]
    E -->|refused| F[mqtt.config.invalid<br/>nothing was saved]
    E -->|usable| G[Write new password files]
    G --> H[Replace the configuration]
    H --> I[Obsolete::discard, when nothing<br/>uses the old settings]
```

What a change does to the login of a profile:

| Change | Login afterwards |
| --- | --- |
| A new `url` | Kept, but the permission to send it without encryption is withdrawn |
| `LoginEdit::Set` with the same user and no password | Keeps the password |
| `LoginEdit::Set` with another user and no password | Sends the name alone |
| `LoginEdit::Clear` | None |

A saved change returns `Saved`. Two of its fields need care:

- `obsolete` holds the password files that the change replaced. Call `discard()` only
  when no running program uses the old settings. If you drop it, the files stay, and
  `mqttd check` counts them.
- `durable` is false when the system did not confirm that the change survives a power
  failure. It is saved nevertheless.

| Code | Meaning | What to do |
| --- | --- | --- |
| `mqtt.config.stale_edit` | Someone changed the file after you read it, even if only a comment | Open it again and repeat the change |
| `mqtt.config.invalid` | The file, or what the change would make of it, is refused | Correct the named key |
| `mqtt.profile.unknown` | No profile has this `id` | Take one from the file |
| `mqtt.path.unsafe` | The file cannot be replaced safely. The message says why | See below |

`mqtt.path.unsafe` appears when the file or a directory above it can be changed by
other users, when the file is read-only, when it has a second hard link, or when
another program holds the lock for more than five seconds. The group that many Linux
systems create for each user, with the user's own number, does not count as other users.
A symlink is fine: it stays,
and the file it names is changed. Relative paths in the file, and `secrets`, still
belong beside the symlink. In a container, a mounted configuration is read-only, so
edit it on the host.
