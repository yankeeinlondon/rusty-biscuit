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

By itself, nothing but subscribe. But **every program of your own user** can ask it to
[publish or to disconnect a broker](./control.md), without a further password. `mqttd`
records each such request before it acts. It cannot tell your programs apart: the
recorded `origin` is only what a program says of itself.

The broker's own rules are what limits this. Give the service its own login that may
only read, or write only below the topics you chose. On Mosquitto, for example:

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
- To change a password, replace the file and run
  [`mqttd reload`](./daemon.md#apply-an-edited-configuration).
- A login over an unencrypted connection needs `allow_plaintext = true`,
  which [`plaintext_url`](./configuration.md#logins-without-encryption) limits to one
  address. Certificates are always checked, and no option turns that off.
- Logs and errors never contain a password, a topic, or a payload.

## Text from strangers

Whoever can publish to your broker chooses topics and payloads. The programs treat
both as data: `mqtt` prints control characters as visible text, and CSV exports
protect spreadsheets from formulas. An AI agent that reads them can still be
misled. The [MCP tools](./mcp.md#what-an-agent-can-do) only read, unless you start
`mqtt-mcp` with `--allow-control`. Then the host shows you [a
form](./mcp.md#let-an-agent-ask-for-changes) for each change, with the text of the agent in
quotes and control characters made visible. This keeps an agent from acting unnoticed, but
it is not a lock: a host can approve by itself, and an agent that may
also run commands as your user can run `mqtt publish` like any other program.

## The background service

[`mqttd service`](./daemon.md#run-it-in-the-background) runs `mqttd` as your own user and
without more rights. What it registers with the system holds paths and never a password.
It changes or removes only a service that it recognizes as its own work.

## The container

[`compose.yaml`](./deployment.md) runs the image as user 10001, with a read-only
file system, no Linux capabilities, no way to gain rights, no open port, and
limits on memory and processes. Do not mount the Docker socket into it.
