---
kind: feature
name: broker-setup
area: observed-mqtt
created: 2026-12-26
status: draft-spec
depends-on: 2026-12-24-mqtt-package-area
reviewed: false
clarified: false
implemented: false
ready: false
needs-rulings: true
---

# Set up brokers once

Today a new user of `mqtt` must write a TOML file, create a password file, and
keep `mqttd run` open in a terminal. `mqtt connect` then fails for want of a
"control token file", which nothing has explained.

After this feature, the user answers a few questions for each broker once:

```text
❯ mqtt connect --add
Name:           venice
Broker address: 192.168.1.10
Topics:         zigbee2mqtt/#, homeassistant/#
  Connecting to 192.168.1.10 … it asks for a login.
Username:       historian
Password:       ••••••••
  Connected. Both subscriptions were accepted.
Collect in the background, and start again at login? [Y/n]
  Collecting from venice.
```

## 1. Decisions by the author

| # | Decision | Reason |
| --- | --- | --- |
| D1 | A broker is a name, an address, and subscriptions. A login is asked for only when the broker requires one | It is all most users need to know |
| D2 | Passwords are stored in private files, one per broker, not in an OS keychain | `mqttd` reads them unattended, also over SSH and in containers |
| D3 | No `mqtt` command needs a control token | `mqttd` already refuses other users, and the token is an obstacle nobody understands |
| D4 | AI agents are meant to use the MCP server, which gets the user's explicit permission for every dangerous call | The decision belongs to the user at the time of the call |
| D5 | `mqtt` offers to install `mqttd` as a user service | Collection survives a closed terminal and a restart |
| D6 | Configured brokers are chosen with the `ChooseMany` component of `biscuit-tui` | One consistent picker across the monorepo |

## 2. Current behavior that constrains the design

- `mqttd` needs 1 to 16 configured profiles, but no working connection. It starts
  while brokers are offline and keeps trying.
- It reads its configuration, passwords, and grants only when it starts.
- `connect` and `disconnect` change a session of the running service. A restart
  forgets them.
- The front ends must not link the engine (`just deps-check`), so `mqtt` has no
  MQTT client of its own.
- `TextInput` in `biscuit-tui` cannot mask what is typed.
- The standard places are shared by all programs:
  `~/.config/observed-mqtt/config.toml` and `~/.local/share/observed-mqtt/`.

## 3. Commands

| Command | Effect |
| --- | --- |
| `mqtt connect` | In a terminal, a picker of all configured brokers. With none configured, the same as `--add` |
| `mqtt connect --add` | Add a broker, with questions for whatever the options leave open |
| `mqtt connect --profile venice` | Turn one broker on, or retry it now |
| `mqtt disconnect --profile venice` | Turn one broker off |
| `mqtt connect --edit venice` | The questions of `--add`, filled in. The password is never shown; leaving it empty keeps it |
| `mqtt connect --remove venice` | Ask, then remove the broker and its password file. Its history stays |

**The picker** shows each broker's name, address, and state. Checked brokers are
the ones to collect from, and the current choice is checked at the start.
Confirming applies the difference; Escape changes nothing.

**The choice is saved** as `enabled` in the profile (default `true`), so a broker
that was turned off stays off after a restart. The gap reason remains `disabled`.
`mqttd` may run with no enabled broker, and with none configured. It is then idle,
and `mqtt status` says so. This keeps removal of the last broker from breaking
the service.

**Scripts** can do everything without a terminal:

```sh
mqtt connect --add --name venice --address mqtts://venice.example.com \
    --filter 'zigbee2mqtt/#' --username historian --password-file ./pw
```

`--password-stdin` is the alternative. There is no `--password`, because every
program on the machine can read a command line. Without a terminal, a missing
answer or a bare `mqtt connect` is a usage error (exit code 2) that names the
options. Nothing ever waits for input that cannot come.

### `mqtt status` when the service is not running

`not running` is reported as a state, with the next step for the situation:

```text
mqttd is not running, so no messages are being collected.

It needs at least one MQTT broker, and none is set up yet. Add one:

    mqtt connect --add
```

With brokers configured, it lists them and gives the command that starts the
service. Data formats keep the error `mqtt.daemon.unavailable` with the detail
`not_running`. The exit code stays 1.

## 4. Adding a broker

```mermaid
flowchart TD
    A[Name, address, topics] --> B[Try without a login]
    B -->|accepted| S[Save]
    B -->|login required| L[Ask for username and password]
    L --> C{Encrypted?}
    C -->|yes| T[Try with the login]
    C -->|no| W[Warn, and ask before sending it]
    W -->|agreed| T
    T -->|accepted| S
    T -->|refused| L
    B -->|unreachable or bad certificate| P[Say why: correct, save anyway, or stop]
    S --> R[Reload mqttd, or offer to start it]
```

- **Name.** The profile `id` and its existing rule. An invalid or used name is
  refused as it is typed.
- **Address.** A host name, an IP address, `host:port`, or a full broker URL. For
  an address without a scheme, try TLS on 8883 and then plain TCP on 1883. An
  explicit port tries TLS first on that port. A full URL is used exactly as
  written.
- **A certificate that fails verification is never a reason to fall back** to an
  unencrypted connection. Show the reason and offer a `ca_file`. There is no
  option to skip verification.
- **Topics.** One or more filters, checked by the existing `TopicFilter`. QoS
  defaults to 1. See ruling R2 for the default filter.
- **Protocol.** Try MQTT 5, then 3.1.1 when the broker refuses the version or
  hangs up. Save what worked.
- **Client ID.** Generated as `observed-mqtt-<name>-<8 random characters>` and
  saved. The trial uses a different one, so that it cannot disconnect a running
  session.
- **"Login required"** is the broker's answer: return codes 4 and 5 in MQTT 3.1.1,
  and 0x86 and 0x87 in MQTT 5. A subscription refused to an anonymous client also
  leads to the question, since many brokers accept the connection and refuse the
  topics. A subscription refused *with* a login is reported by filter, and the
  user may save anyway.
- **Unreachable** brokers can be saved, because `mqttd` keeps trying. If it later
  finds that a login is needed, `mqtt status` and `mqtt connections` name
  `mqtt connect --edit <name>`.
- Each attempt ends within 10 seconds. Ctrl-C at any point saves nothing.

### Who makes the trial connection

`mqttd probe`, a new hidden subcommand, reads one JSON request from standard input,
tries once, writes one typed JSON result, and exits. It writes no file and logs no
credential. `mqtt` looks for `mqttd` beside itself and then on `PATH`.

This keeps the engine out of `mqtt` and works before a service exists. The
alternative, a request to the running service, would need another path for the
first broker.

## 5. Storing the configuration and passwords

```text
~/.config/observed-mqtt/
├── config.toml          names, addresses, subscriptions; no password
└── secrets/             mode 0700
    ├── .gitignore       contains *
    └── venice           mode 0600, the password
```

### Threat model

| Threat | Protection |
| --- | --- |
| Another user of the machine reads a password | Owner-only directory and files, checked before every write; an owner-only access list on Windows |
| The configuration is shared or committed | It holds only `password_file = "./secrets/venice"`; `.gitignore` covers the directory |
| A password appears in a process list, shell history, log, error, or crash message | No option takes it as text. It is passed through standard input, held in a redacting type, and cleared from memory after use |
| A password crosses the network unencrypted | TLS is tried first. Sending it in the clear needs a "yes" that defaults to "no", saved as `allow_plaintext = true` |
| An impostor imitates the broker | Certificates are always verified |
| **Not covered:** another program of the same user, `root`, or a backup of the home directory | The files are not encrypted. The setup says where the password is stored, and `docs/security.md` recommends a broker login that can only read |

### Writing

- **Secret first, configuration second.** If the second write fails, the new
  secret is removed. Changing a password writes a new file and renames it over
  the old one.
- Files are created private from the start, not restricted afterward. A symlink,
  a foreign owner, or a directory open to others is refused.
- `config.toml` is edited in place with `toml_edit`: comments, order, and unknown
  formatting survive. The new text must pass `Config` validation before it
  atomically replaces the old. A lock file serializes writers, and an edit is
  refused if the file changed since it was read.
- A symlinked `config.toml`, common with dotfile managers, is written through to
  its target. A read-only file, as in the container, is an error that says to edit
  the configuration on the host.
- `mqtt` changes the file in the standard place. `--config FILE` selects another.
- `mqttd check` warns about an existing password file that others can read. It
  does not refuse it, because container platforms often mount secrets that way.

## 6. Applying changes without a restart

A new operation, `reload`, makes `mqttd` read its own configuration file again. The
request carries no path and no content, so no password crosses the local
connection.

- Compare by profile. Unchanged profiles keep their connection; others are started,
  stopped, or replaced. Stopping one opens a gap as `disconnect` does now.
- An invalid file changes nothing, and the error is returned to the caller.
- A changed `data_dir`, `runtime_dir`, `storage`, or `limits` is not applied. The
  result says that a restart is needed.
- `connect` and `disconnect` edit `enabled` and then reload. `connect` also retries
  a waiting session at once.

## 7. The background service

`mqttd service install | uninstall | start | stop | status` manages a service of
the current user. `mqtt connect` offers it after the first broker is saved and
calls the same code through `mqttd`. It never asks for administrator rights.

| System | Mechanism | Starts |
| --- | --- | --- |
| Linux, WSL2 with systemd | systemd user unit, `Restart=on-failure` | At login. At boot if lingering is enabled; `install` says so and offers `loginctl enable-linger` |
| macOS | launchd user agent | At login |
| Windows | Scheduled task of the user, without a window | At login |
| No service manager, such as WSL2 without systemd | None | The message gives `mqttd run` |

- The definition holds the absolute path of `mqttd` and, if not standard, the path
  of the configuration. It holds no secret.
- `install` is repeatable, and refuses to replace a definition it did not write.
- A service that does not answer within 10 seconds is reported with the last lines
  of its log.
- Declining prints `mqttd run` and `mqttd service install`. The question is not
  asked again for later brokers.

## 8. Permission to change things

**Removed:** the `[control]` section, grants, control tokens,
`--control-token-file`, principals, and the errors that only they can cause. There
are no users to migrate. A configuration that still has `[control]` fails as an
unknown key.

**Kept:** recording each change before it is made, at most one attempt, receipts,
and `--confirm-topic` for retained messages. A receipt records `cli`, `mcp`, or
`library` as its origin. That is what the caller claims, and is not proof.

**The MCP server** still offers only reading unless its host starts it with
`--allow-control`. Then:

- Every `publish`, `clear_retained`, `connect`, and `disconnect` call asks the user
  through MCP elicitation, inside `mqtt-mcp`, before anything reaches `mqttd`.
- The question shows the broker, topic, QoS, whether the message is retained, and
  the payload with control characters made visible. A payload that is cut in the
  question says so and gives its size.
- Only an explicit approval proceeds. Declining, closing, an error, or 2 minutes
  without an answer denies the call, and nothing is sent. No answer is remembered
  for the next call.
- If the host does not support elicitation, these tools are not offered. A tool
  annotation alone is not permission, because a host may ignore it.
- Adding, editing, and removing brokers are not MCP tools.

**What this does not guarantee.** `mqttd` cannot tell `mqtt-mcp` from `mqtt`, since
both run as the same user. An agent that may run shell commands can run
`mqtt publish`, and a host could answer the question by itself. D3 accepts this.
The dependable limit is a broker login that may only read, or may write only to
chosen topics. The documentation must say so plainly.

## 9. Work by package

| Package | Change |
| --- | --- |
| `biscuit-tui` | A masked mode for `TextInput`: no value in the display, `Debug`, or accessibility text |
| `observed-mqtt` | Configuration editing, private secret files, `enabled`, `reload`, dynamic profiles in the engine, probe; removal of control tokens |
| `observed-mqtt-daemon` | `probe`, `service`, `reload` |
| `observed-mqtt-cli` | The `connect` flow, picker, and status text; `biscuit-tui` as a dependency |
| `observed-mqtt-mcp` | Elicitation, with rmcp's `elicitation` feature |

Update `docs/` (configuration, control, security, daemon, cli, mcp, dependencies),
the README, and the `use-mqtt` and `observed-mqtt` skills with the code.

## 10. Acceptance

| # | Outcome | Evidence |
| --- | --- | --- |
| A1 | From no configuration to stored messages with `mqtt connect --add` alone | L2 test with a scripted broker |
| A2 | A login is asked for exactly when the broker requires one, in both protocol versions | L1 against scripted brokers, including one that refuses only subscriptions |
| A3 | No password in arguments, environment, output, logs, `Debug`, or `config.toml` | L1 that searches all of them for a marker password |
| A4 | A failed certificate check never leads to an unencrypted attempt | L1 that records every connection |
| A5 | Password files are private when created on Linux, macOS, and Windows, and unsafe directories are refused | L1 on each system |
| A6 | Adding a broker keeps the comments of `config.toml`; a failed or interrupted write leaves the old file and no stray secret | L1 with injected failures |
| A7 | Changing one broker does not interrupt another | L1 that counts connections across a reload |
| A8 | The picker's choice survives a restart | L1 and L2 |
| A9 | Without approval, no MCP call changes anything: declined, closed, timed out, or unsupported | L1 for each case |
| A10 | The service definition is correct and `install` is repeatable | L1 on the generated definition per system; a manual run on each, since tests must not alter the user's services |

## 11. Out of scope

OS keychains, client certificates in the questions (they remain available in the
file), brokers found automatically on the network, system-wide services, and
managing a containerized `mqttd` from the host.

## 12. Open rulings

### R1. Remove control grants completely?

D3 removes tokens from `mqtt`, and D4 replaces them in MCP with a question to the
user. Nothing would use grants anymore, but they can also restrict topics, such
as "publish only below `testing/`".

1. **Remove them (recommended, and assumed above).** One rule to explain. Topic
   limits belong in the broker, which can enforce them. Cost: working, tested code
   is deleted.
2. Keep `topic_prefix` limits per broker, without tokens: `publish = ["testing/"]`.
   Guards against mistakes. Cost: one more setting, which any program of the user
   can change.

### R2. Which topics are suggested?

The user must subscribe to something, and may not know the topics yet.

1. **Suggest `#`, everything (recommended).** The answer is one keypress and
   `mqtt topics` then shows what exists. `#` excludes `$SYS` topics. Cost: a busy
   broker fills the history faster; the 30-day and 10 GiB limits still apply.
2. Require an answer. History holds only what was chosen. Cost: a newcomer is
   stopped at a question they cannot answer.
