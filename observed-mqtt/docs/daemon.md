# Running mqttd

`mqttd` is the background service that collects from your brokers. It runs
without a desktop or an open terminal, and it is the only program that writes the
history. This page shows how to start and stop it, how to tell whether it works, how to
apply an edited configuration, and how a Rust program can query it.

To query it from a terminal or a script, use [the `mqtt` command](./cli.md). To
let an AI agent query it, use [the MCP server](./mcp.md). To run it unattended, have
[your system start it](#run-it-in-the-background) or use [the container](./deployment.md).

## Start it

Write a [configuration](./configuration.md), then:

```sh
mqttd run
```

This reads the configuration in [the standard
place](./configuration.md#where-things-are). For another file, add
`--config ./config.toml`.

It stays in the foreground, so a service manager can watch it. Nobody has to be
connected to it, and a broker that is offline does not stop it: it keeps trying,
and collects from the others.

| Option | Default | Meaning |
| --- | --- | --- |
| `--stop-timeout` | `20s` | How long a stop may take, from `1s` to `1h` |
| `--log-level` | `info` | `off`, `error`, `warn`, `info`, or `debug` |

Starting happens in this order. A problem ends the program with exit code 1
before the next step begins:

```mermaid
flowchart TD
    A[Read the configuration and credential files] --> B[Create or check both directories]
    B --> C[Take the runtime directory and listen for clients]
    C --> D[Take the archive, upgrade it, repair the last run]
    D --> E[Connect to the brokers]
```

## Run it in the background

Your operating system can start `mqttd` whenever you log in, and start it again after a
crash:

```sh
mqttd service install
```

```text
mqttd: the service is running
  configuration: /home/alex/.config/observed-mqtt/config.toml
  It starts when you log in, and ends when you log out. …
```

This takes the configuration in [the standard place](./configuration.md#where-things-are);
add `--config FILE` for another one. It needs no administrator rights, and it is for your
own user only.

| Command | What it does |
| --- | --- |
| `mqttd service install` | Starts `mqttd` now and at every login |
| `mqttd service status` | Says whether it is installed and running, for which configuration, and where its log is |
| `mqttd service stop` | Stops it until your next login |
| `mqttd service start` | Starts it again |
| `mqttd service uninstall` | Stops it, and no longer starts it at login. Keeps your configuration, passwords, and history |

You can repeat every command. For example, `stop` succeeds when nothing is running.

```mermaid
stateDiagram-v2
    [*] --> Running: install
    Running --> Stopped: stop
    Stopped --> Running: start, or your next login
    Running --> [*]: uninstall
    Stopped --> [*]: uninstall
```

What does the work depends on the system:

| System | Managed by | When it runs | Its log |
| --- | --- | --- | --- |
| Linux, WSL2 with systemd | A systemd user unit | From login to logout. If your account may *linger*, from the start of the system: `loginctl enable-linger` allows that | `journalctl --user --unit observed-mqtt.service` |
| macOS | A launch agent | From login to logout | `~/Library/Logs/observed-mqtt.log`, problems only |
| Windows | A scheduled task without a window | From login to logout | `%LOCALAPPDATA%\observed-mqtt\service.log`, problems only |
| Anything else, such as a container or WSL2 without systemd | Nothing | `mqttd service` says so. Use `mqttd run` | Standard error |

- **`install` waits up to 10 seconds** until `mqttd` answers. A broker that is offline is
  no failure; `mqttd health` tells you about brokers.
- **Install again after moving `mqttd`.** The service holds the whole path of the program
  and of the configuration.
- **One service per user.** To use another configuration file, uninstall first. An edited
  file only needs [`mqttd reload`](#apply-an-edited-configuration).
- **Do not edit what `install` wrote.** `mqttd` then no longer recognizes the service as
  its own, and leaves it alone. On Linux, `systemctl --user edit observed-mqtt.service`
  adds settings beside it instead.

When a command fails with `mqtt.service.failed`, its detail has one of these `problem`s:

| `problem` | What to do |
| --- | --- |
| `unavailable` | This system manages no services for you. Run `mqttd run` yourself |
| `already_running` | An `mqttd` that you started yourself uses this configuration's `runtime_dir`. Stop it first |
| `no_answer` | Read the log. The service stays installed, so repair the cause and run `mqttd service start` |
| `still_running` | It did not stop in time. Read the log, then try again |
| `other_config` | The service is installed for another file. `mqttd service status` names it |
| `foreign` | A service with this name was edited, or `mqttd` did not make it. Remove it with the tools of your system if you do not need it |
| `not_installed` | Run `mqttd service install` |
| `invalid_path` | The path of the program or the configuration has a character that the system cannot use for a service. On Linux, the program's path may not contain quotes, a backslash, `*`, `?`, or `[` |
| `refused` | The system's service manager reported a failure. The message names the command |
| `program_missing` | Install `mqttd` again. On Windows, `mqttd-service.exe` belongs beside it |
| `busy` | Another program is changing the service. Try again |
| `helper_failed` | Only from Rust: the `mqttd` that was asked gave no usable answer |

## Is it working?

```sh
mqttd health
```

If your configuration names a `runtime_dir`, give the same directory with
`--runtime-dir` or in the `MQTT_RUNTIME_DIR` environment variable. Otherwise the
command looks in [the standard place](./configuration.md#where-things-are).

There are two different questions:

| Question | Command | Exit code 0 means |
| --- | --- | --- |
| Is it **ready**? | `mqttd health` | At least one broker is enabled, every enabled one accepted every subscription, and the archive can be written |
| Is it **alive**? | `mqttd health --live` | The program answers |

Any other result is exit code 1. Restart the service when it is not alive. When
it is alive but not ready, a restart rarely helps; the output says what is wrong:

```text
mqttd: not ready
  venice is backoff: nothing is listening at the broker's address (mqtt.broker.unavailable)
```

[Collecting from brokers](./collection.md#is-it-working) explains each state.

A profile with `enabled = false` does not count. When no profile is enabled, `mqttd`
is *idle*: alive, able to answer questions about the history, and not ready.

```text
mqttd: not ready
  no broker is enabled
```

## Apply an edited configuration

`mqttd` reads its configuration when it starts. After you edit the file, for example
to add a broker, or replace a password or certificate file, tell it:

```sh
mqttd reload
```

```text
mqttd: the configuration is in effect
  added: london
  unchanged: venice
```

Only the brokers that changed are disconnected. Here `venice` keeps its connection
and loses nothing. The command uses the file that the running `mqttd` was started
with, so it takes no `--config`. Like `mqttd health`, it needs `--runtime-dir` if your
configuration names one.

```mermaid
flowchart TD
    A[mqttd reload] --> B[Read the file and every password and certificate]
    B -->|a problem| C[Refused: nothing changes]
    B --> D{Storage, limits, or a<br/>directory changed?}
    D -->|yes| E[Restart required: nothing changes]
    D -->|no| F[End the sessions of changed and removed brokers]
    F --> G[Record the gaps, then connect with the new settings]
```

It applies the whole file or nothing:

| Result | Exit code | What to do |
| --- | --- | --- |
| The configuration is in effect | 0 | Run `mqttd health` to see whether the brokers accept it. A reload does not wait for them |
| `mqtt.config.invalid` | 1 | Correct the key that the message names. `mqttd` goes on with the previous settings |
| `mqtt.daemon.restart_required` | 1 | You changed `data_dir`, `runtime_dir`, `[storage]`, or `[limits]`. Stop and start `mqttd`, or undo that edit |
| `mqtt.daemon.config_mismatch` | 1 | The path that `mqttd` was started with leads to another file now, for example because a symlink was changed. Restart `mqttd`. From [`mqtt connect`](./setup.md#another-configuration) it can also mean that you named another file or directory than the running service uses |

For a changed or removed broker, `mqttd` first stores what it had already received and
waits for the answers to messages it published. Nothing is ever sent again on the new
connection. The time in between is a [gap](./history.md#was-anything-listening), and a
[watch](./collection.md#wait-for-new-messages) of that broker ends with
`mqtt.watch.uncovered`. The history of a removed broker stays readable until it
expires.

Reloading twice does no harm: the second time, every broker is unchanged.

## Stop it

For the background service, run `mqttd service stop`. Otherwise
send `SIGTERM`, or press Ctrl-C. `mqttd` then refuses new requests, stores the
messages it already accepted, disconnects, and exits.

| Exit code | Meaning |
| --- | --- |
| 0 | Everything accepted was stored |
| 1 | It could not start, a part of it failed, or `--stop-timeout` ran out before everything was stored |
| 2 | The command line itself was wrong |

Give the service manager more time than `--stop-timeout`, or it will kill the
program first. On Windows, closing the console window, logging off, or shutting
down leaves only a few seconds, whatever the option says.

After a crash or a forced kill, start it again. The next run records the time in
between as a gap whose exact start is uncertain. See
[Was anything listening?](./history.md#was-anything-listening).

## Read the log

The log goes to standard error, or for the background service to
[a place that depends on the system](#run-it-in-the-background). It holds profile names, error codes, and counts,
and never a topic, a payload, or a credential. Once a minute there is a summary:

| Field | Meaning |
| --- | --- |
| `ready`, `profiles_ready` | Whether everything is ready, and how many profiles are |
| `queued_messages`, `queued_bytes` | Received but not yet stored |
| `stored`, `oversize` | Messages stored, and dropped for their size, since the start |
| `commit_ms` | How long the latest write to disk took |
| `open_gaps` | Losses that are still going on |

## Who can reach it

`mqttd` opens no network port. Programs on the same machine reach it through a
Unix socket (`mqtt.sock` in the runtime directory) or, on Windows, a named pipe.
Only the user who runs it can connect, and each side checks who the other is.

Both `data_dir` and `runtime_dir` must be private to that user. `mqttd` creates
them that way. It refuses an existing directory that others can use, and does not
change it for you:

```text
mqttd: /srv/mqtt/run: can be used by other users; give access to its owner only (mqtt.path.unsafe)
```

| Code | Meaning | What to do |
| --- | --- | --- |
| `mqtt.path.unsafe` | A directory is a symlink, belongs to someone else, or is open to others; or the socket's path is too long | On macOS and Linux, `chmod 700` the directory. Choose a shorter `runtime_dir` if the path is too long (the limit is about 100 bytes) |
| `mqtt.endpoint.owned` | Another `mqttd` uses this `runtime_dir` | Stop it, or choose another `runtime_dir` |
| `mqtt.storage.busy` | Another `mqttd` uses this `data_dir` | Stop it. Two services can never share a history |
| `mqtt.daemon.unavailable` | Nothing answers | Start `mqttd`, or correct `--runtime-dir` |
| `mqtt.daemon.busy` | It is serving as many requests as it allows | Try again in a moment |
| `mqtt.daemon.incompatible` | The two programs come from different versions. A change is not sent | Install matching versions |

On WSL2, keep both directories in the Linux file system. A directory under
`/mnt/c` is normally open to every user and is refused.

## Query it from Rust

`Client` needs only the default features of the `observed-mqtt` crate. It has the same
methods as the engine's handle and gives the same answers:

```rust
use observed_mqtt::{Client, ErrorCode, ipc::Endpoint};

let client = Client::new(Endpoint::new("./run".as_ref())?);
let query = serde_json::from_str(r#"{ "profile": "venice", "topic": "home/door" }"#)?;
match client.history(&query).await {
    Ok(answer) => println!("{} messages", answer.data.items.len()),
    Err(error) if error.code() == ErrorCode::DaemonUnavailable => println!("not running"),
    Err(error) => return Err(error.into()),
}
```

The client never starts a service and holds no connection between calls, so it
keeps working when `mqttd` restarts. Drop the future of a call to cancel it.

`mqttd` runs up to 56 queries at once and keeps room for 8 more connections, so
that `mqttd health` is answered even when it is busy. A query has 10 seconds, and
a `watch` has the time it asked for plus 5.

Up to four changes, such as [publishing](./control.md) or a reload, can be under way
besides the queries. Once begun, a change is finished and recorded even if the client
goes away.

To reload from Rust, first ask which configuration the service uses. The reload is
refused if another `mqttd` has taken its place meanwhile:

```rust
use observed_mqtt::wire::ConfigIdentityQuery;

let identity = client.config_identity(&ConfigIdentityQuery {}).await?.data;
let reply = client.reload(identity.binding).await;
println!("{}: {:?}", reply.request_id, reply.outcome?.application);
```

`application` is `applied` or `restart_required`. A program that embeds the collector
calls `handle.reload` instead.

To manage the background service from Rust, have the installed `mqttd` do it. The answer
says whether the service is `Unavailable`, `Absent`, `Stopped`, or `Running`:

```rust
use observed_mqtt::helper::Helper;
use observed_mqtt::service::ServiceAction;

let mqttd = Helper::find().await?;
let report = mqttd.service(ServiceAction::Status, None).await?;
println!("{:?} {:?}", report.state, report.config);
```
