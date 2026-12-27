# Testing the MQTT packages

This page is for people who change these packages. It says which tests exist and
how to run the ones that need a container engine.

| Command, in `observed-mqtt/` | What it runs | Needs |
| --- | --- | --- |
| `just test` | Everything that needs only this machine, against scripted brokers | nothing |
| `just test-l2` | `mqtt` in real terminals, against a scripted daemon and a scripted broker | [tmux](https://github.com/tmux/tmux) |
| `just test-l3` | `mqtt connect` with real key presses, on a display that nobody sees | Linux, [Xvfb](https://www.x.org/releases/current/doc/man/man1/Xvfb.1.xhtml), and [kitty](https://sw.kovidgoyal.net/kitty/) |
| `just test-real` | The container image with real Mosquitto brokers, about two minutes after the build | Docker or Podman |
| `just release-check` | 60,000 messages at 100 per second, with the time until each one can be queried | the same, about 11 minutes |
| `just soak 480` | 480 minutes of collecting with nothing else connected and a one-minute broker outage | the same |

## The terminal tests

`just test` compares the text that `mqtt` prints. It cannot show what a terminal
makes of it: where a row really ends, whether the borders of a table line up, or
whether a hostile topic clears the screen. The tests in `observed-mqtt/cli/tests/level2`
therefore run the program in a tmux pane of a given width and read the screen.

There is one test per layout and not per command. Add one when a result gets a new
layout, not when a command is added. A test reads a result with `Pane::run`, and
checks a value that people copy, such as a topic or a cursor, with
`Screen::assert_exact`.

`level2_setup.rs` types the answers to `mqtt connect` and waits for each question by its
name, because keys that arrive before a question are dropped.

tmux runs in the background: no window opens. Where it is not installed, such as on
Windows, the tests are skipped and say so.

### Real key presses

The tests in tmux send the bytes that a key is supposed to produce. Which bytes a
terminal really sends depends on the terminal, and on the keyboard protocol that `mqtt`
asks it for: with the wrong one, Shift+H arrives as `h`. `just test-l3` ("level 3") covers
that. It presses Space, Enter, Esc, Down, Ctrl-C, and a capital letter the way a
keyboard does, and lets kitty turn them into bytes.

Each test starts Xvfb, an X server without a screen, and opens kitty there. No window
opens on your desktop, and no key reaches it, so you can keep working. On Debian and
Ubuntu, `sudo apt install xvfb kitty` installs both. Without them, and on macOS and
Windows, which have no such invisible display, nothing is tested. CI does not run these
tests, so run them after a change to the questions of `mqtt connect` or to the
components of `biscuit-tui` that ask them.

A new test goes into `observed-mqtt/cli/tests/level3`, with a name that starts with
`level3_`. Press the key that you test through `XvfbKitty`, and then wait for what the
screen has to show:

```rust
kitty.press_key(Key::Space).unwrap();
picker_shows(&mut dialogue, ["▶ ☐ venice", "☑ paris"]);
```

`observed-mqtt/cli/tests/l1/focus.rs` fails when any test of this area uses a part of the
test harness that raises a window or presses keys on the desktop.

## The tests of the background service

No automated test installs a service, because that would change the machine of whoever
runs it. Three kinds of tests in `observed-mqtt/daemon/tests/l1` stand in for it, and need only
`just test`:

| File | What is real | What is not |
| --- | --- | --- |
| `service.rs` | The rules of `mqttd service`, and `mqttd` itself, which is started and stopped | The service manager |
| `service_commands.rs` | The commands that systemd and launchd get | `systemctl` and `launchctl`, which are scripts |
| `service_definitions.rs` | The unit, property list, and task, for all three systems on every system | Nothing is registered |

The tests of `mqtt connect` need an `mqttd` beside `mqtt`. They link both into a directory
of their own, with `observed-mqtt-fake-mqttd` as `mqttd`. That is the real program, except that
its service manager is a file in the same directory. The feature `test-mqttd` of
`observed-mqtt-cli` builds it, which `just test` turns on.

On Windows, the task scheduler also reads a task and gives it back, without registering it.
After a change to `observed-mqtt/daemon/src/service`, also [try it by
hand](#try-the-background-service-by-hand).

## Try the background service by hand

The automated tests never show that systemd, launchd, or the Windows task scheduler accepts
what `mqttd` registers. Check that on each system that your change affects, and on all of
them before a release.

**This installs a service for the user who runs it.** Use an account that you can throw
away, and never one whose `mqttd` collects something you need.

1. Install the programs with `just install`, and write a configuration without a broker.
   Nothing is then contacted:

   ```sh
   mkdir -p ~/mqtt-try && cd ~/mqtt-try
   printf 'version = 1\nprofiles = []\n' > config.toml
   ```

   In PowerShell:

   ```powershell
   mkdir ~/mqtt-try; cd ~/mqtt-try
   Set-Content -Encoding ascii config.toml "version = 1`nprofiles = []"
   ```

2. Run these in order, and `mqttd service status` after each one:

   | Command | What has to be true afterwards |
   | --- | --- |
   | `mqttd service status` | Not installed |
   | `mqttd service install --config ./config.toml` | Running, for this file. `mqttd health --live` succeeds |
   | The same again | Still running, with the same process ID and an unchanged definition |
   | `mqttd service stop` | Installed and not running. The system would still start it at the next login |
   | `mqttd service start` | Running |
   | Log out and in again | Running. On Windows, no window appeared |
   | `mqttd service uninstall` | Not installed. `config.toml` and the history are still there |

3. To see the process ID and the definition, ask the system:

   | System | Command |
   | --- | --- |
   | Linux, WSL2 with systemd | `systemctl --user show observed-mqtt.service -p MainPID,UnitFileState` and `systemctl --user cat observed-mqtt.service` |
   | macOS | `launchctl print gui/$(id -u)/com.rusty-biscuit.observed-mqtt` |
   | Windows | `Get-Process mqttd-service` and `Get-ScheduledTask observed-mqtt-* \| Export-ScheduledTask` |

On a system without a service manager, such as WSL2 without systemd, only this matters:
`mqttd service status` says that there is none and names `mqttd run`, and
`mqttd service install --config ./config.toml` fails with the `problem` `unavailable` and
changes nothing.

## The container tests

They are in `observed-mqtt/daemon/tests/real`. Each test creates its own brokers, logins,
volumes, and network, and removes them at the end. The network has only a loopback
interface, so nothing outside can be reached and no port is opened. The limits
come from `observed-mqtt/deploy/compose.yaml`, so the tests check what is shipped.

Without a container engine they are skipped, and say so. Set
`MQTT_CONTAINERS_REQUIRED=1` to make that a failure.

| Variable | Meaning |
| --- | --- |
| `MQTT_CONTAINER_ENGINE` | The program to use, `docker` unless set |
| `MQTT_CONTAINER_BUILD_ARGS` | More options for `build` |
| `MQTT_CONTAINER_RUN_ARGS` | More options for `run`, for the containers of the service's user |
| `MQTT_BROKER_IMAGE` | Another broker image than the pinned Mosquitto |

CI does not run them.

## How losses are checked

`observed-mqtt/lib/examples/load.rs` publishes numbered messages with QoS 1 and remembers
when the broker accepted each one. Afterwards it reads the whole archive back. A
number that is missing must fall into a gap that `mqttd` reported, with one
second of tolerance, because the service notices a lost connection slightly
after the broker is gone. Any other missing number is an *unreported* loss and
fails the test.

For the delay, the same process reads with `watch` while it publishes and takes
the time from sending a message to first seeing it in an answer.
