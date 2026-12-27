# The mqtt command

`mqtt` answers questions about the messages that a running
[`mqttd`](./daemon.md) has collected: what a device reported last night, which
devices went quiet, and whether anything was listening at the time. This page
shows how to find the daemon, what each command answers, how to read a result,
and how to use one in a script.

`mqtt` never contacts a broker or opens the archive itself. These commands only read.
`mqtt connect` also [sets up brokers](./setup.md). With `--profile`, it is one of four
that ask the daemon to change something, together with `publish`, `clear-retained`, and
`disconnect`. They have [a page of their own](./control.md).

## Find the daemon

A daemon is found by its runtime directory. If its
[configuration](./configuration.md) names no `runtime_dir`, both sides use the
same standard place and there is nothing to set. `mqtt` uses the first of these:

1. `--runtime-dir ./run`
2. the `MQTT_RUNTIME_DIR` environment variable
3. the `runtime_dir` of the configuration that `--config ./mqtt.toml` names
4. [the standard place](./configuration.md#where-things-are),
   `~/.local/share/observed-mqtt/run` on Linux and macOS

```sh
export MQTT_RUNTIME_DIR=~/mqtt/run
mqtt connections
```

If nothing answers, the command fails and says so. It never reports a stopped
daemon as an empty history:

```text
mqttd is not running, so no messages are being collected.

These brokers are configured:

    venice

Start collecting in this terminal:

    mqttd run

Or in the background, now and whenever you log in:

    mqttd service install
```

The advice depends on the configuration, which is the standard one or that of `--config`.
The commands name the file if it is not the standard one, so you can copy them. For
example, `mqtt status --config ./test.toml`, with a file whose only broker is off:

```text
mqttd is not running, so no messages are being collected.

These brokers are configured:

    venice (off)

All of them are off. Turn on the ones to collect from:

    mqtt connect --config /home/alex/test.toml

Start collecting in this terminal:

    mqttd run --config /home/alex/test.toml

Or in the background, now and whenever you log in:

    mqttd service install --config /home/alex/test.toml
```

Without a broker, it shows how to [add one](./setup.md). With a mistake in the file, it
names the mistake. The exit code is 1 in every case. A
[data format](#use-it-in-a-script) has the code `mqtt.daemon.unavailable` instead.

## Ask a question

| Question | Command |
| --- | --- |
| Is the daemon ready? | `mqtt status` |
| Which brokers does it collect from? | `mqtt connections` |
| Which topics are there? | `mqtt topics --profile venice --prefix 'zigbee2mqtt/' --depth 2` |
| What is the latest value? | `mqtt latest --profile venice 'ratgdo/#'` |
| Which messages contain a text? | `mqtt search --profile venice offline --scope history --since 6h` |
| What did this device send? | `mqtt history --profile venice zigbee2mqtt/kitchen --since 15m` |
| What is in this one message? | `mqtt message --profile venice 4711` |
| What is arriving now? | `mqtt watch --profile venice 'zigbee2mqtt/+' --count 5 --timeout 15s` |
| How much was sent? | `mqtt stats --profile venice 'zigbee2mqtt/#' --since 24h` |
| Which devices went quiet? | `mqtt silent --profile venice 'zigbee2mqtt/#' --since 6h` |
| When was nobody listening? | `mqtt gaps --profile venice --since 24h` |

`--profile` names one broker, because two brokers can use the same topic.
`mqtt <command> --help` lists every option with its default and limits.

- **Quote filters.** Without quotes, a shell can treat `#` as a comment.
- **A time** is a duration back from now (`90s`, `15m`, `6h`, `7d`) or an RFC 3339
  time with an offset (`2026-12-24T02:15:00Z`). `--until` defaults to now.
- **Watching** returns after `--count` messages or `--timeout`, whichever comes
  first. The result names the `--after-seq` value that continues from there
  without missing a message.

## Read the answer

Results with a time range end with their *coverage*, which tells a quiet device
from a collector that was not listening:

```text
No messages.

Coverage: complete. mqttd was subscribed the whole time.
```

| Coverage | "No messages" means |
| --- | --- |
| complete | The device sent nothing |
| partial | A message may have been missed. `mqtt gaps` shows when |
| unknown | Nothing: the daemon was not subscribed to this topic |

A long result comes in pages. When there is more, the output ends with a cursor.
Repeat the same command with it, even if the page itself was empty:

```sh
mqtt history --profile venice zigbee2mqtt/kitchen --since 15m --cursor v1.…
```

Every page describes the moment of the first one. Only `--limit` may change.

Lists show the start of each payload and mark a cut with `…`. Use `-v` for the
longest preview the daemon sends (4 KiB), or save the whole payload:

```sh
mqtt message --profile venice 4711 --save-to ./photo.jpg
```

When a table is too wide for the terminal, or holds emoji that terminals draw in
different widths, each row is printed as a short list instead. A topic, cursor, or
payload that is longer than a line continues at the edge of the terminal without a
hyphen, so you can copy it as it is.

Anyone who can publish to your broker chooses topics and payloads. Characters in
them that could control your terminal are therefore printed as text, such as
`\u{1b}`. Data formats keep the original value.

## Choose a format

`--output` works with every command that asks the daemon:

| Format | For |
| --- | --- |
| `terminal` (default) | Reading. Without a terminal, styles are left out, as in `plain` |
| `plain`, `markdown`, `markdown-plus`, `html` | Saving or publishing a readable result |
| `json`, `json5`, `yaml`, `toml` | Programs |

`--width` sets the line width of the readable formats: a number of columns, a
percentage such as `80%`, `auto`, `source`, or `unlimited`.

### Use it in a script

A data format prints exactly one value on standard output, whether the command
worked or not, and nothing on standard error:

```json
{
  "version": 2,
  "request_id": "6f0c0a55-3c39-4f3c-9d52-5a3f3a0c7f0e",
  "ok": true,
  "data": {
    "profile": "venice",
    "coverage": "complete",
    "items": []
  }
}
```

A failure has `error` in place of `data`:

```json
{
  "version": 2,
  "request_id": "6f0c0a55-3c39-4f3c-9d52-5a3f3a0c7f0e",
  "ok": false,
  "error": {
    "code": "mqtt.daemon.unavailable",
    "message": "no daemon is running for /home/alex/mqtt/run",
    "detail": { "kind": "not_running", "runtime_dir": "/home/alex/mqtt/run" },
    "retryable": true
  }
}
```

Decide by `code`; the wording of `message` can change. `retryable` says whether
the same command can succeed later. A value that is absent is left out and never
written as `null`. The schemas are in `observed-mqtt/cli/schemas/output/`, one per
command. `connect` has two: `setup.yaml` is for `--add`, `--edit`, and `--remove`.

```sh
result=$(mqtt silent --profile venice 'zigbee2mqtt/#' --since 6h --output json)
jq -r '.data.items[]? | select(.status == "silent") | .topic' <<< "$result"
```

| Exit code | Meaning |
| --- | --- |
| 0 | Success, even when nothing was found |
| 1 | The command failed or was interrupted. `error.code` says why |
| 2 | The command line is wrong. Nothing was asked. The explanation is on standard error, whatever the format |

#### Interrupted commands

A command that you stop, for example with Ctrl-C, still prints its one value. A
script can then tell it from an answer:

```json
{
  "version": 2,
  "request_id": "6f0c0a55-3c39-4f3c-9d52-5a3f3a0c7f0e",
  "ok": false,
  "error": {
    "code": "mqtt.request.canceled",
    "message": "interrupted before there was a result",
    "retryable": false
  }
}
```

Stopping a query changes nothing, so you can simply run it again. A command that
[changes a broker](./control.md) may have done so before it was stopped. Its error
then has a `detail` with the `request_id` to
[look up](./control.md#look-it-up-later), and for `publish` and `clear-retained` the
code is `mqtt.publish.unknown`. Without a `detail`, no change was asked for.

## Export a topic

```sh
mqtt export --profile venice zigbee2mqtt/kitchen --since 1h --to ./kitchen.jsonl
```

This saves every message of one topic in the time range, newest first, with
whole payloads. The extension selects the format: `.jsonl` for one JSON object
per line, or `.csv`.

| Column | Content |
| --- | --- |
| `profile`, `seq`, `topic` | Where the message came from, and its ID |
| `topic_b64` | CSV only: the exact topic as base64 |
| `received_at` | When it arrived, in UTC |
| `qos`, `retained`, `dup` | How the broker delivered it |
| `payload_b64` | The exact payload as base64 |
| `props_json` | MQTT 5 properties as JSON text. Without any, `null` in JSONL and empty in CSV |

- **An existing file is never replaced**, not even one that appears while the
  export runs. The command fails with `mqtt.output.exists`.
- **A file is complete or absent.** Data goes to a hidden `.mqtt-*.partial` file
  beside the target and gets its name at the end. A failure or Ctrl-C removes it.
  After a power failure or a forced kill, delete the leftover yourself.
- **The file is private** on macOS and Linux: only you can read it. On Windows it
  gets the access rules of its directory.
- **Spreadsheets run cells that look like formulas.** In CSV, a topic that starts
  like one gets a leading `'`. `topic_b64` holds the original.
- If retention removes a message before the export reaches it, the command fails
  with `mqtt.cursor.expired` or `mqtt.message.unavailable`. Run it again.

To get a payload back:

```sh
head -n 1 kitchen.jsonl | jq -r .payload_b64 | base64 -d
```

## Errors about files

| Code | What to do |
| --- | --- |
| `mqtt.output.exists` | Choose another name, or remove the file first |
| `mqtt.output.failed` | Look at `problem` in the detail: `no_directory`, `denied`, `full`, or `unusable` |

[Running mqttd](./daemon.md#who-can-reach-it) and
[The history archive](./history.md#errors) explain the other codes, and
[Changing a broker](./control.md#when-it-fails) those of the four commands that
change something.

## Tab completion

Add one line to your shell's startup file, then open a new shell:

| Shell | Line |
| --- | --- |
| Bash | `source <(mqtt completions bash)` |
| Zsh | `source <(mqtt completions zsh)` |
| Fish | `mqtt completions fish \| source` |
| Elvish | `eval (mqtt completions elvish \| slurp)` |
| PowerShell | `mqtt completions powershell \| Out-String \| Invoke-Expression` |

`mqtt --completions <shell>` and `COMPLETE=<shell> mqtt` print the same script.
