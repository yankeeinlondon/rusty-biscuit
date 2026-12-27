# Setting up brokers

`mqtt connect` adds, changes, and removes the brokers that `mqttd` collects from,
without a text editor. It tries every new setting at the broker before it saves
anything. This page shows the questions it asks, how a script answers them in advance,
and what each failure means.

You need `mqtt` and `mqttd` in the same directory, which `just install` takes care of,
or `mqttd` in your `PATH`.

## Add your first broker

```text
$ mqtt connect --add
Name: venice
Broker address: venice.example.com
Topic filter: zigbee2mqtt/#
Connecting to mqtts://venice.example.com:8883 …
The broker asks for a login.
Username: historian
Password: ••••••••
Connecting to mqtts://venice.example.com:8883 …
Connected. The subscription was accepted.
Any program running as you can publish if this broker login allows it.
Saved venice.
Collect in the background, and start again at login? [Y/n] yes
Service started. Collecting from venice.
```

| Question | What to answer |
| --- | --- |
| Name | Your name for the broker. Its history is stored under it, so give a different broker a different name |
| Broker address | A host (`venice.example.com`), a host and port (`10.0.0.2:1884`), or a whole [URL](./configuration.md#broker-urls) |
| Topic filter, Another filter | [What to collect](./configuration.md#subscriptions). Press Enter alone when done. Without any filter it is `#` |
| Username, Password | Asked only if the broker refuses someone without a login. Leave the password empty if the user has none |

Spaces count in a filter, a username, a password, and a file name, also at the ends, so
`a, b/+` is one filter. Around a name or an address they are ignored.

Esc and Ctrl-C leave at any time. Until you see `Saved`, that changes nothing.

At the end, `mqtt` offers to run `mqttd` [in the
background](./daemon.md#run-it-in-the-background). It does so only for the first broker,
and only if nothing collects yet. If you decline, or your system has no such services, it
shows the command that starts `mqttd` yourself.

## Change what you have

| Task | Command |
| --- | --- |
| Choose which brokers to collect from | `mqtt connect` |
| Change a broker, with its settings as suggestions | `mqtt connect --edit venice` |
| Change only its filters | `mqtt connect --edit venice --filter 'zigbee2mqtt/#' --filter 'ratgdo/#'` |
| Remove a broker | `mqtt connect --remove venice` |
| Have a broker that is off, or failing, connect now | `mqtt connect --profile venice`. See [Changing a broker](./control.md) |

- **`--filter` replaces the whole list.** Every other setting that you do not name stays.
- **Turning a broker off** keeps its settings and history, also across a restart. In the
  list, Space switches a broker, Enter saves, and Esc leaves everything as it was.
- **Removing a broker** also deletes the password that setup stored for it. Its history
  stays until it [expires](./history.md).
- **A new address** keeps the history under the old name. That is right for a broker that
  moved. For another broker, use `--add`.

A running `mqttd` uses the change at once. It reconnects only the brokers that you
changed.

## How a broker is tried

`mqtt` has `mqttd` connect once and subscribe. The trial uses a client ID of its own, so it
does not disturb a running collector, and it stores nothing.

```mermaid
flowchart TD
    A[Connect with encryption] -->|refused, or certainly not TLS| B[Connect without encryption]
    A -->|the certificate fails| X[Stop. Never without encryption]
    A --> C{Login wanted?}
    B --> C
    C -->|yes| D[Ask for it, and try again]
    C -->|no| E{Every filter accepted?}
    D --> E
    E -->|yes| S[Save]
    E -->|no| F[Save anyway? No by default]
```

- **Encryption comes first.** If you give a host without `mqtt://` or `mqtts://`, port
  8883 is tried with encryption, and 1883 without it only when nobody listens there or
  the broker answers with something else than TLS. A URL is tried as it is.
- **A login never travels without encryption unless you agree.** The question names the
  risk, and the answer counts for this one address.
  With a new address it is asked again, even if the login stays the same.
- **MQTT 5 is tried before 3.1.1**, unless you give `--protocol`.
- **An unknown certificate** can be one that you made yourself. Name the file of its
  authority when asked, or with `--ca-file`.

Some outcomes can be saved all the same, because they may be different tomorrow:

| The broker | Can it be saved? |
| --- | --- |
| accepts everything | Yes |
| refuses some filters | On request |
| cannot be reached | On request, with a whole URL and `--protocol`, since nothing could be found out |
| refuses the login, or wants one and got none | No |
| has a certificate that is not trusted | No |

"On request" is the question `Save it anyway?`, or `--save-anyway` in a script.

## Use it in a script

Give every answer as an option. Nothing is asked when standard input or output is not a
terminal, with `--password-stdin`, or with an `--output` other than `terminal`.

```sh
mqtt connect --add --name venice --address mqtts://venice.example.com:8883 \
    --filter 'zigbee2mqtt/#' --username historian --password-file ./password \
    --output json
```

```json
{
  "version": 2,
  "request_id": "6f0c0a55-3c39-4f3c-9d52-5a3f3a0c7f0e",
  "ok": true,
  "data": { "affected": ["venice"], "file_changed": true, "application": "applied" },
  "warnings": ["mqtt.setup.can_publish"]
}
```

| `application` | Meaning |
| --- | --- |
| `applied` | `mqttd` uses the settings. `mqtt connections` shows whether the broker is ready |
| `stopped` | They are saved, and no `mqttd` is running |
| `restart_required`, `failed` | Only in an error. They are saved, and not known to be in use |

When there was nothing to change, `file_changed` is `false` and `affected` is empty.
The warning comes once, with the first broker, because [every program of
yours](./control.md#who-may-do-it) can then use its login.

- **There is no option for the password itself**, because other programs can see a command
  line. Use `--password-file`, or `--password-stdin`:

  ```sh
  pass show mqtt/venice | mqtt connect --edit venice --password-stdin
  ```

  Either way it is copied into [a private file](./configuration.md#where-setup-keeps-passwords).
- **A username without a password** is sent alone, for a broker that wants only a name.
  `--edit` with another `--username` therefore never uses the old password:

  ```sh
  mqtt connect --edit venice --username guest
  ```

- **Without encryption**, a login needs `--allow-plaintext`, also if it is only a name. It
  counts for the address that is saved with it, so an edit that moves the broker needs the
  option again:

  ```sh
  mqtt connect --edit venice --address mqtt://10.0.0.9:1883 --allow-plaintext
  ```

- **`--no-login`** removes a login. `--remove` needs `--yes`.
- **A missing option** ends the command with exit code 2 before anything is tried.

## Another configuration

`--config` selects the file for every command, and with it the `mqttd` that uses it:

```sh
mqtt connect --add --config ~/test/mqtt.toml
mqtt connections --config ~/test/mqtt.toml
```

For `connect`, a `--runtime-dir` or `MQTT_RUNTIME_DIR` that belongs to another
configuration is an error, so that you never edit one file and reload another service.

## When it fails

Except in the last three rows, nothing was saved.

| Code | Meaning | What to do |
| --- | --- | --- |
| `mqtt.setup.broker_rejected` | The broker refused the connection, the login, or a filter. The detail has its `reason_code`, or the `position` of each refused filter | Correct the login, or its rights at the broker |
| `mqtt.broker.unavailable` | There was no usable connection. `problem` in the detail says why | See [When a broker cannot be reached](./collection.md#when-a-broker-cannot-be-reached) |
| `mqtt.setup.probe_failed` | `mqttd` is missing, or of another version. This says nothing about the broker | Install both programs together |
| `mqtt.config.invalid` | The configuration has a mistake, or the change would make one | Correct the key that the message names |
| `mqtt.config.stale_edit` | Someone else changed the file in the meantime | Repeat the command |
| `mqtt.daemon.config_mismatch` | The running `mqttd` uses another file, or the runtime directory that you named is not the one of this file | Name the right file with `--config` |
| `mqtt.path.unsafe` | Others could change the file | See [Change the file](./configuration.md#change-the-file-from-rust) |
| `mqtt.request.canceled` | You left | |
| `mqtt.setup.apply_failed` | **Saved**, but `mqttd` did not confirm that it uses the change. `cause` in the detail is the reason | Look at `mqtt connections`. If it is not in use, run `mqttd reload` |
| `mqtt.daemon.restart_required` | **Saved**, but the file also has other edits, which `restart` lists | Restart `mqttd` |
| `mqtt.service.failed` as `cause` | **Saved**, but the background service did not start | See [the service](./daemon.md#run-it-in-the-background) |

The error of a saved change has the `request_id` of the reload when there was one:

```sh
mqtt status --request-id 6f0c0a55-3c39-4f3c-9d52-5a3f3a0c7f0e
```

An old password that `mqttd` may still be using is not deleted. `mqttd check` counts such
files.
