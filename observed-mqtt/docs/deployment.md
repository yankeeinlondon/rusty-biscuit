# Running mqttd in a container

A container keeps collecting while nobody is logged in. This page shows how to
set one up, use it from a terminal or an AI agent, back it up, move to a new
version, and go back.

The image holds the three programs `mqttd`, `mqtt`, and `mqtt-mcp`, and nothing
else. It has no shell. It is not published, so you build it from this
repository. The commands use Docker with the Compose plugin and run in
`observed-mqtt/deploy`.

## Set it up

1. Write the configuration. The example has two brokers:

   ```sh
   cd observed-mqtt/deploy
   cp config.example.toml config.toml
   ```

   Keep `data_dir = "/data"` and `runtime_dir = "/run/mqtt"`, which are places
   inside the container. [Configuration](./configuration.md) explains the rest.

2. At each broker, create a login that **may only read**, and only the topics to collect.
   Whoever can run a command in the container can also publish with this login, so the
   broker is the only place that can prevent it. On Mosquitto:

   ```text
   user historian
   topic read zigbee2mqtt/#
   ```

3. Store each password in its own file, under the name that `password_file` ends
   with, and create the directory for exports:

   ```sh
   mkdir -p secrets exports
   read -rs password && printf '%s' "$password" > secrets/venice
   read -rs password && printf '%s' "$password" > secrets/london
   ```

4. Give the files to the container's user. It has the ID 10001 and is not `root`:

   ```sh
   sudo chown -R 10001:10001 secrets exports
   sudo chmod 700 secrets
   sudo chmod 644 config.toml
   ```

5. Check the configuration, then start collecting:

   ```sh
   docker compose build
   docker compose run --rm mqtt-history check --config /etc/mqtt/config.toml
   docker compose up -d
   docker exec mqtt-history mqttd health
   ```

The last command says `ready` when every broker has accepted every subscription.
If it does not, see [Troubleshooting](./troubleshooting.md).

| Place in the container | What it is |
| --- | --- |
| `/data` | The history, in a Docker volume. It outlives the container |
| `/etc/mqtt/config.toml` | Your configuration, read-only |
| `/run/secrets` | Your passwords and certificates, read-only |
| `/run/mqtt` | The socket that `mqtt` and `mqtt-mcp` use. In memory |
| `/exports` | The only other place where `mqtt export` can write |

Keep `/data` on a disk of the machine itself. SQLite's journal does not work
reliably on a network file system.

The container opens no port, cannot change its own files, and has no special
rights. It gets 512 MiB of memory.

## Ask it something

```sh
docker exec mqtt-history mqtt connections
docker exec mqtt-history mqtt history --profile venice zigbee2mqtt/kitchen --since 15m
docker exec mqtt-history mqtt export --profile venice zigbee2mqtt/kitchen --to /exports/kitchen.jsonl
```

There is no need for `--runtime-dir`, because the image sets `MQTT_RUNTIME_DIR`.
Without a terminal the output has no color; add `-t` to `docker exec` to get it.

These commands need no password, and neither does [`mqtt publish`](./control.md). With the
read-only login from the setup above, the broker refuses or drops what it sends.

To connect an AI agent, see [MCP history for AI agents](./mcp.md#connect-a-host).

### From another machine

The service has no network interface. Run the command over SSH instead:

```sh
ssh collector docker exec mqtt-history mqtt status
```

Whoever may use Docker on a machine controls that machine. For an agent, create a
separate SSH key that can run one command only, in `~/.ssh/authorized_keys` on
the collector:

```text
restrict,command="docker exec -i mqtt-history mqtt-mcp --runtime-dir /run/mqtt" ssh-ed25519 AAAA… agent
```

## Change the configuration

The container sees `config.toml` and `secrets` read-only. `mqtt disconnect` and
`mqtt connect`, which write the file, are therefore refused there. Edit it on the
host, and have the service apply it:

```sh
docker exec mqtt-history mqttd check --config /etc/mqtt/config.toml
docker exec mqtt-history mqttd reload
```

To switch a broker off, set `enabled = false` in its profile. The history and the
other brokers are not affected.

Compose mounts this one file, and not its directory. Many editors save by replacing
the file, and the container then still sees the old one: `reload` reports that every
broker is `unchanged`. Restart the container in that case, or write into the existing
file:

```sh
cp config.new.toml config.toml
```

## Is it healthy?

Docker's health check asks whether the program answers, and not whether the
brokers do. A broker that is offline therefore does not make the container
unhealthy, because a restart would not help. Watch readiness yourself:

```sh
docker exec mqtt-history mqttd health || echo "not collecting everything"
```

`docker compose stop` gives the service 30 seconds to store what it has
received. Keep `stop_grace_period` in `compose.yaml` longer than
[`--stop-timeout`](./daemon.md#stop-it), or the stop becomes a kill.

## Back up and restore

Stop the service, copy the whole volume, and start it again. Never copy
`history.sqlite` from a running service: recent messages are in other files.

```sh
docker compose stop
docker run --rm -v mqtt-history_history:/from:ro -v mqtt-backup:/to \
    debian:trixie-slim cp -a /from/. /to/
docker compose start
```

The time in between is recorded as a gap. The copy contains every message, so
protect it like the original.

To restore, copy the other way **into a new, empty volume**. Then name it under
`volumes` in `compose.yaml` and start the service:

```yaml
volumes:
  history:
    external: true
    name: mqtt-restored
```

Compare the topic counts and the last IDs with what you expect before you delete
anything:

```sh
docker exec mqtt-history mqtt topics --profile venice --output json
```

## Move to a new version, and back

**If the old version only read:** publishing used to need a `[control]` table with tokens,
and a service without one could not publish. This is no longer so. Before you upgrade, take
the right to write away from the login at the broker, unless you want to publish. Then
remove the table and the token files, because the new version
[refuses them](./configuration.md#a-control-table).

An older version cannot read a history that a newer one has upgraded, so make a
backup first.

```mermaid
flowchart LR
    A[Stop] --> B[Copy the volume] --> C[Start the new image<br/>on the copy]
    C --> D{Counts and<br/>readiness right?}
    D -->|yes| E[Keep the copy]
    D -->|no| F[Start the old image<br/>on the original]
```

1. Keep the image you have: `docker tag mqtt-history:local mqtt-history:previous`.
2. Back up as above, and point `compose.yaml` at the copy.
3. Build and start the new image, and compare counts and last IDs.
4. To go back, name the original volume and `mqtt-history:previous` in
   `compose.yaml` and start again. Messages collected on the copy stay there.

Never run two services on the same volume or with the same `client_id`. The
second one refuses the volume, and a broker disconnects the older client.

## What was measured

On 2026-12-24 and 2026-12-25, in a container with 512 MiB of memory and no extra processors
reserved, on a shared machine (AMD, amd64). The broker was Mosquitto 2.1.4 in
its own container. Each message had 256 bytes and was sent with QoS 1 to one of
100 topics.

| | 100 messages/s for 10 minutes | 10 messages/s for one hour, broker down for one minute |
| --- | --- | --- |
| Sent | 60,000 | 36,000 |
| Stored | 60,000 | 34,864 |
| Stored twice | 0 | 0 |
| Missing and not covered by a gap | 0 | 0 |
| Peak memory of the container | 18 MiB | 14 MiB |
| Size of the history files at the end | 27 MB | 15 MB |

In the second run nothing was connected to the service while it collected. The
1,136 missing messages were sent while the broker was down or not yet
subscribed to again, and lie inside the gaps that `mqtt gaps` lists. One minute
without a broker became a gap of 114 seconds, because the service waits longer
between attempts [the longer a broker is away](./collection.md#when-a-broker-cannot-be-reached).

The time from sending a message until a query returned it, in the first run, with
a reader that asked every 100 ms:

| Half of the messages | 95% | 99% | Slowest |
| --- | --- | --- | --- |
| 76 ms | 135 ms | 156 ms | 209 ms |

The container answered `mqttd health --live` about 0.2 s after `run`, and stopped
within 0.1 s. A stop with much unsaved data takes longer.

The numbers of the first run belong to the image
`sha256:0c7805dbefc5255257e1c1942f06a5ed302ebc2ca1aaefcbff5c91ed63ce9c28`. Your own
build has another digest, because an image records when it was made. Measure your
own with [`just release-check` and `just soak`](./testing.md).

All of these numbers are from builds before `mqttd reload` and `mqtt connect --add`
existed. The one-hour run and the times for starting and stopping are from the older of
the two builds.

**Not tried yet:** Docker itself (the container ran in Podman 6.2, and Docker
Compose has only checked `compose.yaml`), arm64, a second user inside the
container, and a run of more than one hour.
