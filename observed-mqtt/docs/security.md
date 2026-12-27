# Security

`mqttd` stores everything your devices say, and gives it to the programs you run.
This page says who can read it, what the service can do to a broker, and how to
keep both as small as possible.

## Who can read the history

Only programs of the user that runs `mqttd` can. There is no network port and no
password: each side of the [local connection](./daemon.md#who-can-reach-it)
checks which user the other one is.

- Anyone who can become that user, or `root`, can read everything. So can
  anyone who may use Docker on the machine.
- A program that can connect sees **all** profiles. To separate two groups of
  devices, run two services as two different users or in two containers.
- The files in `data_dir`, including `backups/`, and every export hold the
  messages unencrypted. Protect copies like the original.

## What it can do to a broker

Nothing but subscribe, unless you [allow more](./control.md). Being able to
connect to the service is not enough: a change also needs a control token whose
grants allow exactly this action, profile, and topic. Everything else is refused
with `mqtt.control.denied` and recorded.

Do not rely on that alone. Give the service its own login that may only read, or
write only where a grant allows it. On Mosquitto, for example:

```text
user historian
topic read zigbee2mqtt/#
topic read ratgdo/#
```

## Passwords and certificates

- The configuration names a file for each password and never holds one, so you can
  share or commit it. Keep the `secrets` directory out of version control. One that
  [setup made](./configuration.md#where-setup-keeps-passwords) sees to that itself.
- `mqttd check` warns when other users can read a password file.
- To change a password, replace the file and restart the service.
- A control token is as powerful as its grants. Keep its file private, give each
  person or agent its own, and never put a token in a command line, an
  environment variable, or the configuration of an AI host. Programs of the
  same user can read each other's files, so tokens do not separate them.
- A login over an unencrypted connection needs `allow_plaintext = true`,
  which [`plaintext_url`](./configuration.md#logins-without-encryption) limits to one
  address. Certificates are always checked, and no option turns that off.
- Logs and errors never contain a password, a token, a topic, or a payload.

## Text from strangers

Whoever can publish to your broker chooses topics and payloads. The programs treat
both as data: `mqtt` prints control characters as visible text, and CSV exports
protect spreadsheets from formulas. An AI agent that reads them can still be
misled. See [What an agent can do](./mcp.md#what-an-agent-can-do).

## The container

[`compose.yaml`](./deployment.md) runs the image as user 10001, with a read-only
file system, no Linux capabilities, no way to gain rights, no open port, and
limits on memory and processes. Do not mount the Docker socket into it.
