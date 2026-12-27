# Testing the MQTT packages

This page is for people who change these packages. It says which tests exist and
how to run the ones that need a container engine.

| Command, in `observed-mqtt/` | What it runs | Needs |
| --- | --- | --- |
| `just test` | Everything that needs only this machine, against scripted brokers | nothing |
| `just test-l2` | `mqtt` in real terminals, against a scripted daemon | [tmux](https://github.com/tmux/tmux) |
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

tmux runs in the background: no window opens. Where it is not installed, such as on
Windows, the tests are skipped and say so.

## The tests of the background service

No automated test installs a service, because that would change the machine of whoever
runs it. Three kinds of tests in `observed-mqtt/daemon/tests/l1` stand in for it, and need only
`just test`:

| File | What is real | What is not |
| --- | --- | --- |
| `service.rs` | The rules of `mqttd service`, and `mqttd` itself, which is started and stopped | The service manager |
| `service_commands.rs` | The commands that systemd and launchd get | `systemctl` and `launchctl`, which are scripts |
| `service_definitions.rs` | The unit, property list, and task, for all three systems on every system | Nothing is registered |

On Windows, the task scheduler also reads a task and gives it back, without registering it.
After a change to `observed-mqtt/daemon/src/service`, try `mqttd service install`, `status`,
`stop`, `start`, and `uninstall` by hand on the system that you changed.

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
