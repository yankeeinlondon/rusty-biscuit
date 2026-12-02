"""Install, remove, and inspect the scheduled Unix Cargo sweep.

`linux-cargo-sweep.sh` and `macos-cargo-sweep.sh` call this for `install`,
`uninstall`, and `status`; `sweep-report.py --status` calls `inspect` and
`describe` to show the registration beside the manual preview.

A registration always names the repository's primary checkout, both as the
runner's location and as the working directory, and carries no root list: the
scheduled run discovers the live worktrees each time, so it survives removal of
the worktree that installed it and picks up worktrees added later. Linux and
WSL2 use a systemd user timer, or cron where no user manager is usable; macOS
uses a launchd agent. Each scheduler gets its own path encoding, and a failed
replacement restores the previous registration.

Usage: sweep-schedule.py <linux|macos> <install|uninstall|status>

Design: fixes/2026-11-01-fix-broken-sweep/spec.md (see "Bind the schedule to a
durable checkout"). Python 3.9 and the standard library only.
"""
# sweep-schedule-contract: 1

from collections import namedtuple
from dataclasses import dataclass, field
from datetime import datetime
import importlib.util
import json
import math
import os
import plistlib
import re
import shlex
import subprocess
import sys
import tempfile
import xml.parsers.expat
from typing import Dict, List, Optional

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import sweep_scope  # noqa: E402

UNIT = "rusty-biscuit-sweep"
CRON_MARKER = "# rusty-biscuit-sweep (managed by scripts/linux-cargo-sweep.sh)"
# The markerless line the old generator left behind when a reinstall stripped
# its marker: `0 4 * * * <root>/scripts/linux-cargo-sweep.sh run <same-root>`.
# The old generator wrote the command unquoted: the absolute runner path and
# `run`, then the roots, with no other shell syntax.
LEGACY_COMMAND = re.compile(r"(/[^;&|<>`$]*)/scripts/linux-cargo-sweep\.sh run ([^;&|<>`$]+)")
LEGACY_CRON = re.compile(r"0 4 \* \* \* " + LEGACY_COMMAND.pattern)
LABEL = "com.ken.rusty-biscuit-sweep"
RUNNERS = {"linux": "linux-cargo-sweep.sh", "macos": "macos-cargo-sweep.sh"}
KNOBS = ("SWEEP_TIME_DAYS", "SWEEP_MAX_SIZE", "SWEEP_HARD_MAX_SIZE", "SWEEP_MIN_FREE_GIB",
         "SWEEP_INCREMENTAL_MAX_GIB", "SWEEP_ORPHAN_DAYS", "SWEEP_ORPHAN_DIRS")
LAUNCHD_CALENDAR = "Sunday and Wednesday at 04:00"


class ScheduleError(Exception):
    pass


@dataclass
class Registration:
    """One scheduler's managed sweep job, as the scheduler itself reports it.

    `argv` and `directory` are read from the live registration when it is
    loaded and from its file otherwise; `argv` is None when it could not be
    read and empty when the registration holds no command. A systemd service
    can run several commands in turn: `commands` then holds every one in
    order and `argv` is the first, which starts the job. `roots` are
    explicit roots a legacy registration froze in. `unreadable` holds the
    error when the scheduler itself could not be read, so whether it holds a
    sweep job is unknown.

    `last_result` is the scheduler's own observation of its last run, or that
    run's logged outcome when the log provably belongs to it; cron keeps no
    result, so there it is the log's. `last_logged` is the log's newest outcome
    when it could not be tied to that run: history, never the last result.
    `history` names each history source (the log, the user journal) that
    exists but could not be read, with its location and the OS reason, or
    why the log's location is unknown; it is shown beside the scheduler's
    result and never changes it. `log` is the absolute path of the file the
    job itself writes, resolved from the registration and the environment its
    scheduler passes the job, and anchored at the directory the job opens it
    from, never at the shell running status; None when that cannot be told,
    because the registration's environment, or the scheduler's for a setting
    the registration leaves to it, could not be read, or because the path is
    relative and the job's directory is unknown.
    """

    provider: str
    loaded: bool
    source: str
    argv: Optional[List[str]] = None
    directory: Optional[str] = None
    environment: Optional[Dict[str, str]] = None
    next_run: Optional[str] = None
    last_result: Optional[str] = None
    last_logged: Optional[str] = None
    problems: List[str] = field(default_factory=list)
    unreadable: Optional[str] = None
    history: List[str] = field(default_factory=list)
    commands: Optional[List[List[str]]] = None
    log: Optional[str] = None

    @property
    def invocation(self):
        """Every command the job runs, in order; None when it could not be read.

        Whether a registration is the one written or restored is decided on
        this whole list, never on `argv` alone.
        """
        if self.commands is not None:
            return self.commands
        return None if self.argv is None else ([self.argv] if self.argv else [])

    @property
    def runner(self):
        if not self.argv:
            return None
        interpreted = os.path.basename(self.argv[0]) in ("bash", "sh") and len(self.argv) > 1
        return self.argv[1] if interpreted else self.argv[0]

    @property
    def roots(self):
        argv = self.argv or []
        rest = argv[argv.index(self.runner) + 1:] if self.runner in argv else []
        return rest[1:] if rest[:1] == ["run"] else []

    @property
    def blockers(self):
        """Paths that keep the job from starting, each checked on its own."""
        found = []
        runner = self.runner
        # A bare interpreter name is searched for at start, in the scheduler's environment.
        interpreter = self.argv[0] if self.argv and runner != self.argv[0] else None
        if interpreter and os.path.isabs(interpreter) and not os.path.isfile(interpreter):
            found.append(f"interpreter missing: {interpreter}")
        if self.argv == []:
            found.append("no command is registered")
        elif runner is None:
            found.append("the registered command could not be read")
        elif not os.path.isfile(runner):
            found.append(f"runner missing: {runner}")
        elif runner == self.argv[0] and not os.access(runner, os.X_OK):
            found.append(f"runner not executable: {runner}")
        if self.directory and not os.path.isdir(self.directory):
            found.append(f"working directory missing: {self.directory}")
        return found


# Tool boundary. Tests replace this in-process.

def run(argv, stdin=None):
    try:
        done = subprocess.run(argv, input=stdin or "", capture_output=True, text=True)
    except OSError as error:
        return 127, "", str(error)
    return done.returncode, done.stdout, done.stderr


def _failed(what, code, out, err):
    return ScheduleError(f"{what} failed: {(err or out).strip() or f'exit status {code}'}")


def _must(argv, what, stdin=None):
    code, out, err = run(argv, stdin)
    if code != 0:
        raise _failed(what, code, out, err)
    return out


# Settings carried by every registration.

def policy_environment(settings):
    """The seven SWEEP_* policy knobs as normalized strings, in a fixed order."""
    values = (settings.time_days, settings.max_size, settings.hard_max_size, settings.min_free_gib,
              settings.incremental_max_gib, settings.orphan_days, ":".join(settings.orphan_dirs))
    return dict(zip(KNOBS, (str(value) for value in values)))


def registered_environment(settings, env, directory):
    """The policy knobs and SWEEP_LOG to register for a job that runs in `directory`.

    A relative SWEEP_LOG is stored under `directory`, so the registration,
    its read-back, and every status reader name one file wherever they run.
    """
    values = policy_environment(settings)
    if env.get("SWEEP_LOG"):
        values["SWEEP_LOG"] = os.path.join(directory, env["SWEEP_LOG"])
    return values


# Every variable `registered_environment` can write; the rest of a
# scheduler's environment is provider metadata no comparison reads.
POLICY_KEYS = (*KNOBS, "SWEEP_LOG")


def policy_differences(expected, found, wanted="requested", got="registered"):
    """Each POLICY_KEYS setting two environments disagree on, as `NAME <wanted> X, <got> Y`.

    A setting one side lacks reads as `not set`: the runner would inherit it
    from the scheduler's environment. `found` None is an environment that
    could not be read, which differs from any expected one.
    """
    if found is None:
        return [f"the {got} settings could not be read"]
    return [f"{key} {wanted} {expected.get(key, 'not set')}, {got} {found.get(key, 'not set')}"
            for key in POLICY_KEYS if expected.get(key) != found.get(key)]


def _representable(value, scheduler):
    if any(ord(character) < 32 or ord(character) == 127 for character in value):
        raise ScheduleError(f"{value!r} contains a control character, which {scheduler} cannot represent")
    if value != value.strip():
        raise ScheduleError(f"{value!r} starts or ends with whitespace, which {scheduler} cannot represent")
    return value


def _home():
    return os.environ.get("HOME") or os.path.expanduser("~")


@dataclass
class UnreadableEnvironment:
    """A scheduler environment that could not be read; `reason` names where and why."""

    reason: str


def linux_log_path(environment, scheduler=None):
    """(path, None) for the log a registered Linux job appends to, as the job spells it, or (None, why it is unknown).

    Resolved as the runner's `${SWEEP_LOG:-${XDG_STATE_HOME:-$HOME/.local/state}/...}`
    resolves it inside the job, one name at a time: the registered
    `environment`'s value when it sets the name, even to empty, else the one
    the `scheduler` passes every job (systemd's user manager's environment;
    for cron, the crontab's settings above the entry, from `cron_settings`;
    None is no settings). An empty value falls through to the next
    name, and a HOME set nowhere is this account's home. A scheduler
    environment that is an `UnreadableEnvironment` leaves the log unknown as
    soon as a name the registration does not set is needed. The shell running
    status is never consulted: its SWEEP_LOG or XDG_STATE_HOME describes a
    manual run, not the job. A relative result is relative to the job's
    directory, which `linux_job_log` supplies.
    """
    if environment is None:
        return None, "the registered environment could not be read"

    def setting(name):
        if name in environment:
            return environment[name]
        if isinstance(scheduler, UnreadableEnvironment):
            raise LookupError(scheduler.reason)
        return (scheduler or {}).get(name, "")

    try:
        log = setting("SWEEP_LOG")
        if log:
            return log, None
        state = setting("XDG_STATE_HOME") or os.path.join(setting("HOME") or _home(), ".local", "state")
    except LookupError as unknown:
        return None, str(unknown)
    return os.path.join(state, "rusty-biscuit-sweep.log"), None


def anchored_log(path, base, unknown_base):
    """(absolute path, None) for a log path a job opens from directory `base`, or (None, why that is unknown).

    Schedulers and the runners keep a relative log path as written and open it
    from the job's own directory, so it names a file only together with that
    directory; the directory status runs in plays no part. `base` None is a
    directory that cannot be told, for the reason `unknown_base`. An absolute
    path is returned unchanged.
    """
    if os.path.isabs(path):
        return path, None
    if base is None or not os.path.isabs(base):
        return None, f"{path} is relative and {unknown_base}"
    return os.path.join(base, path), None


def linux_job_log(entry, scheduler=None):
    """(absolute path, None) of the log the registered Linux job `entry` appends to, or (None, why it is unknown).

    `scheduler` is as for `linux_log_path`. `linux-cargo-sweep.sh run`
    without roots changes to its own checkout, the physical parent of its
    `scripts` directory, before it opens the log; with explicit roots (a
    legacy registration) it stays in the registered working directory.
    """
    log, unknown = linux_log_path(entry.environment, scheduler)
    if log is None or os.path.isabs(log):
        return log, unknown
    runner = entry.runner
    if entry.roots:
        return anchored_log(log, entry.directory, "the job runs with explicit roots from its working directory, "
                                                  "which the registration does not name as an absolute path")
    if runner and os.path.isabs(runner):
        return os.path.join(os.path.dirname(os.path.realpath(os.path.dirname(runner))), log), None
    return anchored_log(log, None, "the registered runner, whose checkout the job runs in, is unknown")


def registered_log_run(entry, scheduler=None):
    """Resolve `entry.log` and return the newest run logged there, as `last_logged_run` does.

    `scheduler` is as for `linux_log_path`. A log whose location cannot be
    told is left None and named in the entry's history with the reason,
    rather than guessed.
    """
    entry.log, unknown = linux_job_log(entry, scheduler)
    if entry.log is None:
        entry.history.append(f"the log path is unknown: {unknown}")
        return None
    return last_logged_run(entry.log, entry.history)


def history_tails(registrations, count=5):
    """The last `count` lines of each registered log, headed by the registrations that write it.

    A log that is absent, not a regular file, or unreadable has no tail; the
    status above already names one that exists but cannot be read.
    """
    sources = {}
    for entry in registrations:
        if entry.log:
            sources.setdefault(entry.log, {})[PROVIDER_LABELS[entry.provider]] = None
    lines = []
    for path, labels in sources.items():
        recent = _read_lines(path) if os.path.isfile(path) else None
        if recent is not None:
            lines += [f"--- last run: {', '.join(labels)} log {path} ---", *recent[-count:]]
    return lines


# Logged outcomes. A build deferral exits 0, so a scheduler's exit status
# cannot tell it from cleanup; the outcome line sweep-report.py printed can.

DEFERRED = "Sweep deferred because build processes are active."
UNASSESSED = ("These parts were left unassessed:", "Sweep finished, but these parts were left unassessed:")


def classify_run(lines):
    """(result, implied exit status) from one run's output, or (None, None) without an outcome line."""
    for line in lines:
        failed = re.match(r"Sweep failed during (.+?) on ", line)
        if failed:
            return f"failed during {failed.group(1)}", 1
    if "sweep: cargo-sweep could not be installed" in lines:
        return "failed: cargo-sweep could not be installed", 1
    deferred = DEFERRED in lines
    if any(line in UNASSESSED for line in lines):
        return ("incomplete: deferred, and parts were left unassessed" if deferred
                else "incomplete: parts were left unassessed"), 1
    if deferred:
        return "deferred: build processes were active", 0
    if "Sweep complete." in lines:
        return "complete", 0
    return None, None


def _read_lines(path, unreadable=None):
    """The log's lines, or None when it is absent or cannot be read.

    A log that exists but cannot be read is appended to `unreadable` with its
    path and the OS reason; an absent log is simply no history.
    """
    try:
        with open(path, encoding="utf-8", errors="replace") as log:
            return log.read().splitlines()
    except FileNotFoundError:
        return None
    except OSError as error:
        if unreadable is not None:
            unreadable.append(f"could not read {path}: {error.strerror or error}")
        return None


LoggedRun = namedtuple("LoggedRun", "result status started newest")


def last_logged_run(path, unreadable=None):
    """The newest run the runner finished logging as a LoggedRun, or None.

    The Linux and macOS runners bracket each run with `=== <start> ===` and
    `=== exit N ===`; `result` carries the start in parentheses, and a block
    whose outcome line disagrees with its exit status is described by the
    exit status alone. `newest` is False when a later run has started but not
    finished. A log that cannot be read is reported through `unreadable`, as
    `_read_lines` does.
    """
    lines = _read_lines(path, unreadable)
    if lines is None:
        return None
    started, block, last = None, [], None
    for line in lines:
        end = re.fullmatch(r"=== exit (\d+) ===", line)
        if end:
            status = int(end.group(1))
            result, implied = classify_run(block)
            if implied != status:
                result = "success" if status == 0 else f"failed with exit status {status}"
            last = LoggedRun(result + (f" ({started})" if started else ""), status, started, True)
            started, block = None, []
        elif re.fullmatch(r"=== (\S+) ===", line):
            started, block = line[4:-4], []
        else:
            block.append(line)
    return last._replace(newest=False) if last and started else last


def legacy_launchd_run(path):
    """The newest outcome in a launch agent log written before the runner bracketed its runs, or None.

    Such a log cannot tie a run to launchd's last exit, so this is history only.
    A run is the text from its `Sweeping N checkout(s):` heading on.
    """
    lines = _read_lines(path)
    if lines is None:
        return None
    starts = [index for index, line in enumerate(lines) if re.fullmatch(r"Sweeping \d+ checkout\(s\):", line)]
    return classify_run(lines[starts[-1]:] if starts else [])[0]


def reconcile(scheduler, logged, belongs):
    """(last result, last logged) from the scheduler's own result and the log's newest run.

    The logged outcome replaces the scheduler's only when `belongs` says the
    logged run is the scheduler's last one; otherwise each keeps its own label.
    """
    if logged is not None and belongs:
        return logged.result, None
    return scheduler, logged.result if logged else None


def started_within(window, logged):
    """Whether a logged run started inside a scheduler's (start, end) epoch window for its last run.

    The log's start is whole seconds, so the window opens at its start's second.
    """
    if window is None or logged is None or not logged.started:
        return False
    try:
        started = datetime.fromisoformat(logged.started).timestamp()
    except ValueError:
        return False
    return math.floor(window[0]) <= started <= window[1]


def settled(result):
    """Whether a last result needs no attention: cleanup completed, or the scheduler alone reports success."""
    return result is None or result.split(" ")[0] in ("success", "complete")


# systemd

def unit_dir():
    # XDG_DATA_HOME rather than XDG_CONFIG_HOME: on this family of hosts
    # `~/.config` is a CIFS mount, and units parked there vanish from systemd's
    # view whenever the share is down at boot. `~/.local/share` is local disk
    # and an equally valid user-unit search path.
    data = os.environ.get("XDG_DATA_HOME") or os.path.join(_home(), ".local", "share")
    return os.path.join(data, "systemd", "user")


def unit_paths():
    directory = unit_dir()
    return {
        "service": os.path.join(directory, f"{UNIT}.service"),
        "timer": os.path.join(directory, f"{UNIT}.timer"),
        "link": os.path.join(directory, "timers.target.wants", f"{UNIT}.timer"),
    }


def _systemd_quoted(value):
    return '"' + value.replace("\\", "\\\\").replace('"', '\\"').replace("%", "%%") + '"'


def systemd_units(directory, runner, environment):
    for value in (directory, runner, *environment.values()):
        _representable(value, "systemd")
    lines = ["[Unit]", "Description=Prune rusty-biscuit Cargo target directories", "", "[Service]",
             "Type=oneshot", f"WorkingDirectory={directory.replace('%', '%%')}"]
    lines += [f"Environment={_systemd_quoted(f'{key}={value}')}" for key, value in environment.items()]
    # `:` turns off `$` expansion; quoting and `%%` keep spaces and percent signs.
    lines.append(f"ExecStart=:/bin/bash {_systemd_quoted(runner)} run")
    service = "\n".join(lines) + "\n"
    timer = ("[Unit]\nDescription=Daily rusty-biscuit Cargo sweep\n\n[Timer]\nOnCalendar=*-*-* 04:00:00\n"
             "RandomizedDelaySec=30m\nPersistent=true\n\n[Install]\nWantedBy=timers.target\n")
    return service, timer


def parse_unit(text):
    """The commands, directory, and environment of a service file, unexpanded.

    As in systemd, ExecStart lines accumulate in order and an empty one clears
    those before it. The commands are None when the file has no ExecStart.
    """
    commands, directory, environment = None, None, {}
    for line in text.splitlines():
        key, _, value = line.partition("=")
        value = value.strip().replace("%%", "%")
        if key == "ExecStart":
            words = shlex.split(value.lstrip("@-:+!"))
            commands = (commands or []) + [words] if words else []
        elif key == "WorkingDirectory":
            directory = value.lstrip("-")
        elif key == "Environment":
            for word in shlex.split(value):
                name, _, setting = word.partition("=")
                environment[name] = setting
    return commands, directory, environment


def systemd_manager():
    """Whether a systemd user manager answers; False when none is running.

    Raises when a manager is running but does not answer: a timer it has
    loaded may still be active, so whether it holds a sweep job is unknown.
    """
    code, out, err = run(["systemctl", "--user", "show-environment"])
    if code == 0:
        return True
    if user_manager_endpoint():
        raise ScheduleError("the systemd user manager is running but does not answer: "
                            + ((err or out).strip() or f"exit status {code}"))
    return False


def manager_environment():
    """The environment the systemd user manager passes every service, or an `UnreadableEnvironment`.

    Read from the manager's structured `Environment` property: the text
    `show-environment` prints shell-escapes values with spaces.
    """
    try:
        return _environment_entries(_bus_property("Environment", "as", path="/org/freedesktop/systemd1",
                                                  interface="org.freedesktop.systemd1.Manager"))
    except ValueError as error:
        return UnreadableEnvironment(f"could not read the systemd user manager's environment: {error}")


def user_manager_endpoint():
    runtime = os.environ.get("XDG_RUNTIME_DIR") or f"/run/user/{os.getuid()}"
    return os.path.exists(os.path.join(runtime, "systemd", "private"))


def _show(unit, *properties):
    out = _must(["systemctl", "--user", "show", unit, "-p", ",".join(properties)], "reading the timer state")
    return dict(line.partition("=")[::2] for line in out.splitlines())


def _bus_path(unit):
    return "/org/freedesktop/systemd1/unit/" + "".join(
        character if character.isalnum() else f"_{ord(character):02x}" for character in unit)


def _bus_property(name, signature, array=True, path=None, interface="org.freedesktop.systemd1.Service"):
    """The `data` of a busctl JSON reply whose `type` starts with `signature`.

    Reads the sweep service's property unless `path` and `interface` name another object.
    """
    code, out, err = run(["busctl", "--user", "--json=short", "get-property", "org.freedesktop.systemd1",
                          path or _bus_path(f"{UNIT}.service"), interface, name])
    if code != 0:
        raise ValueError(err.strip() or f"busctl exit status {code}")
    document = json.loads(out, object_pairs_hook=sweep_scope._unique_object)
    if not isinstance(document, dict) or "data" not in document:
        raise ValueError(f"{name}: the reply has no data member")
    kind = document.get("type")
    if not isinstance(kind, str) or not kind.startswith(signature):
        raise ValueError(f"{name}.type: expected {signature}..., got {kind!r}")
    if array and not isinstance(document["data"], list):
        raise ValueError(f"{name}.data: not an array")
    return document["data"]


def _bus_commands():
    """Each ExecStart command's argv, in order; [] when the unit has no ExecStart.

    A malformed command anywhere makes the whole list unknown rather than
    passing unseen.
    """
    data = _bus_property("ExecStart", "a(sasb")
    for index, entry in enumerate(data):
        if not isinstance(entry, list) or len(entry) < 3:
            raise ValueError(f"ExecStart.data[{index}]: not an (sasb...) entry")
        if not isinstance(entry[0], str) or not entry[0]:
            raise ValueError(f"ExecStart.data[{index}].path: not a nonempty string")
        argv = entry[1]
        if not isinstance(argv, list) or not argv or not all(isinstance(word, str) for word in argv):
            raise ValueError(f"ExecStart.data[{index}].argv: not a nonempty string array")
    return [entry[1] for entry in data]


def _bus_window():
    """(start, exit) of the service's last main process in epoch seconds, or None when either is unknown."""
    try:
        times = [_bus_property(name, "t", array=False) for name in ("ExecMainStartTimestamp", "ExecMainExitTimestamp")]
    except ValueError:
        return None
    if not all(isinstance(value, int) and not isinstance(value, bool) and value > 0 for value in times):
        return None
    return times[0] / 1e6, times[1] / 1e6


def _environment_entries(data):
    """An `as` Environment property's NAME=value entries as a dict; raises on any other entry."""
    for index, entry in enumerate(data):
        if not isinstance(entry, str) or "=" not in entry:
            raise ValueError(f"Environment.data[{index}]: not a NAME=value string")
    return dict(entry.partition("=")[::2] for entry in data)


def _bus_environment():
    return _environment_entries(_bus_property("Environment", "as"))


def journal_outcome(unreadable=None):
    """(result, (start, end) epoch window) of the last run the user journal recorded, or (None, None).

    A failed start logs the process's EXIT_STATUS (with `status=203/EXEC` in
    its message) before the failed job; a successful one logs only the job's
    `done` result. The manager's `Result` does not survive this case. The
    window runs from that run's `Starting` job entry to its outcome entry, and
    is None when the journal no longer holds the start. A journal that cannot
    be read is reported through `unreadable` and yields (None, None).
    """
    code, out, err = run(["journalctl", "--user", "-u", f"{UNIT}.service", "-o", "json", "-n", "200",
                          "--no-pager"])
    if code != 0:
        if unreadable is not None:
            unreadable.append(f"could not read the user journal: {(err or out).strip() or f'exit status {code}'}")
        return None, None
    outcome, window, starting = None, None, None
    for line in out.splitlines():
        if not line.strip():
            continue
        try:
            entry = json.loads(line, object_pairs_hook=sweep_scope._unique_object)
        except ValueError:
            continue
        if not isinstance(entry, dict):
            continue
        stamp = entry.get("__REALTIME_TIMESTAMP")
        at = int(stamp) / 1e6 if isinstance(stamp, str) and stamp.isdigit() else None
        status = entry.get("EXIT_STATUS")
        if entry.get("JOB_TYPE") == "start" and "JOB_RESULT" not in entry:
            starting = at
            continue
        if isinstance(status, str) and status not in ("", "0"):
            detail = re.search(r"status=(\S+)", str(entry.get("MESSAGE", "")))
            outcome = f"failed with exit status {detail.group(1) if detail else status}"
        elif entry.get("JOB_TYPE") == "start" and entry.get("JOB_RESULT") == "done":
            outcome = "success"
        else:
            continue
        window = (starting, at) if starting is not None and at is not None else None
    return outcome, window


def inspect_systemd():
    paths = unit_paths()
    try:
        timer = _show(f"{UNIT}.timer", "LoadState", "NextElapseUSecRealtime", "LastTriggerUSec")
    except ScheduleError as error:
        try:
            manager = systemd_manager()
        except ScheduleError as unknown:
            return Registration("systemd", False, f"{UNIT}.timer", unreadable=str(unknown))
        if manager:
            return Registration("systemd", False, f"{UNIT}.timer", unreadable=str(error))
        # Without a user manager there is no loaded timer, only unit files.
        timer = None
    if timer and timer.get("LoadState") == "loaded":
        try:
            service = _show(f"{UNIT}.service", "WorkingDirectory", "Result", "ExecMainExitTimestamp",
                            "ExecMainStatus", "FragmentPath")
        except ScheduleError as error:
            service = {}
            problems = [str(error)]
        else:
            problems = []
        found = Registration("systemd", True, service.get("FragmentPath") or paths["service"],
                             directory=service.get("WorkingDirectory") or None,
                             next_run=timer.get("NextElapseUSecRealtime") or None, problems=problems)
        try:
            found.commands = _bus_commands()
            found.argv = found.commands[0] if found.commands else []
            found.environment = _bus_environment()
        except ValueError as error:
            found.problems.append(f"could not read the loaded command: {error}")
        if service.get("ExecMainExitTimestamp"):
            result, status = service.get("Result", ""), service.get("ExecMainStatus", "?")
            scheduler = "success" if result == "success" else f"{result} (exit status {status})"
            window = _bus_window()
        else:
            scheduler, window = journal_outcome(found.history)
        # A block belongs to the last run only when it started while that run's
        # process did; a failed start, a signal, or a timeout leaves an older block.
        logged = registered_log_run(found, manager_environment())
        found.last_result, found.last_logged = reconcile(scheduler, logged, started_within(window, logged))
        return found
    if not os.path.exists(paths["service"]):
        return None
    found = Registration("systemd", False, paths["service"])
    try:
        with open(paths["service"], encoding="utf-8") as unit:
            found.commands, found.directory, found.environment = parse_unit(unit.read())
        if found.commands is not None:
            found.argv = found.commands[0] if found.commands else []
    except (OSError, ValueError) as error:
        found.problems.append(f"could not read {paths['service']}: {error}")
    # Nothing runs it now. A manager that answered would start it with its own
    # environment; without one there is none to inherit, so the unit and the
    # runner's defaults name its log.
    found.log, unknown = linux_job_log(found, {} if timer is None else manager_environment())
    if found.log is None and found.environment is not None:
        found.history.append(f"the log path is unknown: {unknown}")
    return found


# cron

def _no_crontab(code, err):
    return code == 1 and "no crontab for" in err


def read_crontab():
    """The crontab text, "" when the user has none, or None when cron is unavailable.

    Any other failure raises: an unreadable crontab may still hold a sweep job.
    """
    code, out, err = run(["crontab", "-l"])
    if code == 127:
        return None
    if code == 0:
        return out
    if _no_crontab(code, err):
        return ""
    raise _failed("reading the crontab", code, out, err)


def _remove_crontab():
    code, out, err = run(["crontab", "-r"])
    if code != 0 and not _no_crontab(code, err):
        raise _failed("removing the crontab", code, out, err)


def is_sweep_cron_command(line):
    """Whether a cron line runs the Linux runner in a shape a generator wrote.

    Current: `cd <dir> && env [NAME=value ...] /bin/bash <dir>/scripts/linux-cargo-sweep.sh run`.
    Legacy, unquoted: `<dir>/scripts/linux-cargo-sweep.sh run <root> [<root> ...]`. A line
    beside the marker is managed only in one of these shapes, so a stray marker
    never claims an unrelated job.
    """
    fields = line.split(None, 5)
    if len(fields) < 6 or fields[0].startswith("#"):
        return False
    if LEGACY_COMMAND.fullmatch(fields[5]):
        return True
    try:
        words = shlex.split(fields[5].replace("\\%", "%"))
    except ValueError:
        return False
    if words[:1] != ["cd"] or words[2:4] != ["&&", "env"]:
        return False
    directory, rest = words[1], words[4:]
    while rest and re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*=.*", rest[0], re.S):
        rest = rest[1:]
    return rest == ["/bin/bash", os.path.join(directory, "scripts", RUNNERS["linux"]), "run"]


def managed_cron_lines(lines):
    """Indexes of every marker and of each sweep command a marker or the legacy shape identifies."""
    owned = []
    for index, line in enumerate(lines):
        if line == CRON_MARKER:
            owned.append(index)
            if index + 1 < len(lines) and is_sweep_cron_command(lines[index + 1]):
                owned.append(index + 1)
        else:
            legacy = LEGACY_CRON.fullmatch(line)
            if legacy and legacy.group(1) == legacy.group(2):
                owned.append(index)
    return sorted(set(owned))


def cron_entry(directory, runner, environment):
    for value in (directory, runner, *environment.values()):
        _representable(value, "cron")
    words = ["cd", shlex.quote(directory), "&&", "env",
             *(shlex.quote(f"{key}={value}") for key, value in environment.items()),
             "/bin/bash", shlex.quote(runner), "run"]
    # cron turns an unescaped `%` into a newline.
    return "0 4 * * * " + " ".join(words).replace("%", "\\%")


def parse_cron_command(line):
    """The command, directory, and environment of a cron line, never evaluated."""
    fields = line.split(None, 5)
    if len(fields) < 6:
        raise ValueError("the entry has no command")
    words = shlex.split(fields[5].replace("\\%", "%"))
    directory, environment = None, {}
    if words[:1] == ["cd"] and words[2:3] == ["&&"]:
        directory, words = words[1], words[3:]
    if words[:1] == ["env"]:
        words = words[1:]
        while words and re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*=.*", words[0], re.S):
            name, _, value = words.pop(0).partition("=")
            environment[name] = value
    return words, directory, environment


# A crontab line `name = value`; cron(8) reads it as a setting, not a command,
# when its first token is followed (after optional blanks) by `=`.
CRON_SETTING = re.compile(r"""[ \t]*(?:"([^"=]+)"|'([^'=]+)'|([^\s=]+))[ \t]*=[ \t]*(.*)""", re.S)
CRON_QUOTED = re.compile(r"""(?:"([^"]*)"|'([^']*)')[ \t]*""", re.S)


def cron_settings(lines, index):
    """The environment settings cron passes the command at row `index`.

    As cron reads a crontab: a blank line or one whose first non-blank
    character is `#` is ignored; a `name = value` line sets `name` for every
    command below it, a later setting overriding an earlier one. The value is
    trimmed, and a value opening with a quote is the text up to the matching
    quote, which only blanks may follow; nothing is expanded. cron itself
    supplies HOME, so a HOME absent here is the account's.
    """
    settings = {}
    for line in lines[:index]:
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        setting = CRON_SETTING.fullmatch(line)
        if not setting:
            continue
        double, single, bare, value = setting.groups()
        if value[:1] in ("'", '"'):
            quoted = CRON_QUOTED.fullmatch(value)
            if not quoted:
                continue
            value = quoted.group(1) if quoted.group(1) is not None else quoted.group(2)
        else:
            value = value.rstrip(" \t")
        settings[double or single or bare] = value
    return settings


def inspect_cron():
    try:
        text = read_crontab()
    except ScheduleError as error:
        return [Registration("cron", False, "crontab", unreadable=str(error))]
    if not text:
        return []
    lines = text.split("\n")
    found = []
    for index in managed_cron_lines(lines):
        if lines[index] == CRON_MARKER:
            continue
        entry = Registration("cron", True, "crontab", next_run="daily at 04:00")
        try:
            entry.argv, entry.directory, entry.environment = parse_cron_command(lines[index])
        except ValueError as error:
            entry.problems.append(f"could not read the cron entry: {error}")
        # cron keeps no result of its own, so the log's newest finished run is the only record.
        # The crontab's settings above the entry reach the job beneath its inline `env`.
        logged = registered_log_run(entry, cron_settings(lines, index))
        entry.last_result = logged.result if logged else None
        found.append(entry)
    return found


# launchd

def plist_path():
    return os.path.join(_home(), "Library", "LaunchAgents", f"{LABEL}.plist")


def launchd_log_path(environment):
    """The launch agent's StandardOutPath: the registered `environment`'s SWEEP_LOG, else the default."""
    return environment.get("SWEEP_LOG") or os.path.join(_home(), "Library", "Logs", "rusty-biscuit-sweep.log")


def launchd_domains():
    uid = os.getuid()
    return [f"gui/{uid}", f"user/{uid}"]


class _UniqueDict(dict):
    def __setitem__(self, key, value):
        if key in self:
            raise ValueError(f"duplicate key {key!r}")
        super().__setitem__(key, value)


def read_plist(data):
    try:
        document = plistlib.loads(data, dict_type=_UniqueDict)
    except xml.parsers.expat.ExpatError as error:
        # Malformed or trailing XML; not a ValueError, so callers would miss it.
        raise ValueError(f"the property list is not well-formed: {error}") from None
    if not isinstance(document, dict):
        raise ValueError("the property list is not a dictionary")
    if "ProgramArguments" not in document:
        raise ValueError("ProgramArguments is missing")
    argv = document["ProgramArguments"]
    # An empty array is a job with no command, which `blockers` names.
    if not isinstance(argv, list) or not all(isinstance(word, str) for word in argv):
        raise ValueError("ProgramArguments is not a string array")
    directory = document.get("WorkingDirectory")
    environment = document.get("EnvironmentVariables", {})
    if directory is not None and not isinstance(directory, str):
        raise ValueError("WorkingDirectory is not a string")
    if not isinstance(environment, dict) or not all(isinstance(value, str) for value in environment.values()):
        raise ValueError("EnvironmentVariables is not a dictionary of strings")
    return argv, directory, dict(environment)


def launchd_job(domain):
    """The `launchctl print` text of the job loaded in `domain`, or None when it holds none.

    launchctl exits 113 when the domain has no such job and 112 when the
    domain itself does not exist (a `gui` domain without a desktop login).
    Any other failure, such as a denied query, raises: the job may be loaded.
    """
    code, out, err = run(["launchctl", "print", f"{domain}/{LABEL}"])
    if code == 0:
        return out
    if code in (112, 113):
        return None
    raise _failed(f"reading the launch agent in {domain}", code, out, err)


def loaded_launchd():
    """(domain, `launchctl print` text) of each domain holding the job, in `launchd_domains` order.

    Every domain is read, so a job loaded in both is seen; raises when a
    domain is unreadable.
    """
    loaded = []
    for domain in launchd_domains():
        text = launchd_job(domain)
        if text is not None:
            loaded.append((domain, text))
    return loaded


def parse_launchctl(text):
    """Arguments, directory, environment, last exit code, stdout path, and source plist from `launchctl print`."""
    argv, directory, environment, last, stdout, source = None, None, None, None, None, None
    stack = []
    for raw in text.splitlines():
        line = raw.strip()
        if line == "}":
            stack = stack[:-1]
            continue
        inside = stack[-1] if len(stack) == 2 else None
        if inside == "arguments":
            argv.append(line)
        elif inside == "environment":
            name, _, value = line.partition(" => ")
            environment[name] = value
        elif line.endswith("{"):
            key = line[:-1].rstrip().rstrip("=").rstrip()
            stack.append(key if len(stack) == 1 else None)
            if stack == [stack[0], "arguments"]:
                argv = []
            elif stack == [stack[0], "environment"]:
                environment = {}
        elif len(stack) == 1:
            key, _, value = line.partition(" = ")
            if key == "working directory":
                directory = value
            elif key == "last exit code":
                last = value
            elif key == "stdout path":
                stdout = value
            elif key == "path":
                source = value
    return argv, directory, environment, last, stdout, source


def launchd_source(domain, text):
    """(plist path, its bytes) that reload the job `domain` holds, read from `launchctl print` `text`.

    launchd keeps a job's definition from when it was loaded, so the file it
    came from is a usable source only while it still holds the loaded command,
    directory, and POLICY_KEYS settings. Raises naming why the loaded
    definition cannot be reloaded.
    """
    argv, directory, environment, _, _, path = parse_launchctl(text)
    prefix = f"the job loaded in {domain} cannot be reloaded from its property list"
    if not path:
        raise ScheduleError(f"{prefix}: launchd reports none")
    try:
        data = _read_bytes(path)
        if data is None:
            raise ScheduleError(f"{prefix}: {path} no longer exists")
        saved = read_plist(data)
    except (OSError, ValueError, plistlib.InvalidFileException) as error:
        raise ScheduleError(f"{prefix}: {path}: {error}") from None
    if saved[:2] != (argv, directory):
        raise ScheduleError(f"{prefix}: it runs {argv} in {directory}, but {path} now holds {saved[0]} in {saved[1]}")
    # launchctl prints no environment block for a job loaded without one.
    differences = policy_differences(environment or {}, saved[2], "loaded", "file")
    if differences:
        raise ScheduleError(f"{prefix}: {path} now holds other settings: {'; '.join(differences)}")
    return path, data


def inspect_launchd():
    try:
        loaded = loaded_launchd()
    except ScheduleError as error:
        return Registration("launchd", False, LABEL, unreadable=str(error))
    if loaded:
        domain, text = loaded[0]
        argv, directory, environment, last, stdout, _ = parse_launchctl(text)
        found = Registration("launchd", True, f"{domain}/{LABEL}", argv=argv, directory=directory,
                             environment=environment, next_run=LAUNCHD_CALENDAR)
        ran = bool(last) and last != "(never exited)"
        code = re.match(r"-?\d+", last) if ran else None
        scheduler = ("success" if last == "0" else f"failed with exit status {last}") if ran else None
        # The loaded job's StandardOutPath, never the shell's SWEEP_LOG:
        # without one launchd discards the output. launchd reports a relative
        # one as written and opens it from the job's working directory.
        if stdout:
            found.log, unknown = anchored_log(stdout, directory, "the loaded job has no working directory")
        if found.log:
            logged = last_logged_run(found.log, found.history)
        else:
            logged = None
            found.history.append(f"the log path is unknown: {unknown}" if stdout else
                                 "the loaded job has no stdout path, so launchd keeps no log of its runs")
        # The runner brackets every invocation it starts, a failure before
        # worktree discovery included, so a newest block that finished as
        # launchd says the last run did is that run's. launchd keeps no run time.
        belongs = bool(code and logged and logged.newest and logged.status == int(code.group()))
        found.last_result, found.last_logged = reconcile(scheduler, logged, belongs)
        if logged is None and not found.history:
            found.last_logged = legacy_launchd_run(found.log)
        if argv is None:
            found.problems.append("launchctl did not report the job's arguments")
        reloadable = True
        for each, each_text in loaded:
            try:
                launchd_source(each, each_text)
            except ScheduleError as error:
                reloadable = False
                found.problems.append(f"{error}; reinstalling is refused until `just uninstall-sweep` removes it")
        for duplicate, duplicate_text in loaded[1:]:
            copy_argv, copy_directory = parse_launchctl(duplicate_text)[:2]
            copy = Registration("launchd", True, duplicate, argv=copy_argv, directory=copy_directory)
            found.problems.append(f"a second copy of the job is loaded in {duplicate}: runner "
                                  f"{copy.runner or 'unknown'}, directory {copy.directory or 'not set'}"
                                  + ("; reinstall to keep one" if reloadable else ""))
        return found
    path = plist_path()
    if not os.path.exists(path):
        return None
    found = Registration("launchd", False, path, next_run=LAUNCHD_CALENDAR)
    try:
        with open(path, "rb") as source:
            found.argv, found.directory, found.environment = read_plist(source.read())
    except (OSError, ValueError, plistlib.InvalidFileException) as error:
        found.problems.append(f"could not read {path}: {error}")
    return found


# Inspection and its description

def inspect(platform):
    """Every managed registration on this host; more than one means a legacy duplicate."""
    if platform == "macos":
        found = [inspect_launchd()]
    else:
        found = [inspect_systemd(), *inspect_cron()]
    return [entry for entry in found if entry is not None]


PROVIDER_LABELS = {"systemd": "Systemd timer", "cron": "Cron entry", "launchd": "Launch agent"}


def describe(registrations, manual):
    """[(headline, warn, [detail, ...])] for each registration.

    `manual` holds the manual invocation's policy knobs, which the registered
    values are compared with; a knob the registration does not set is
    inherited from the scheduler's environment and shown as unknown.
    """
    if not registrations:
        return [("Not installed", True, ["Run `just install-sweep` to install it."])]
    described = []
    for entry in registrations:
        if entry.unreadable:
            described.append((f"{PROVIDER_LABELS[entry.provider]} unknown: {entry.unreadable}", True,
                              ["Whether it holds a sweep schedule is unknown until it can be read."]))
            continue
        state = "loaded" if entry.loaded else "installed but not loaded"
        parts = [f"{PROVIDER_LABELS[entry.provider]} {state}"]
        if entry.next_run:
            parts.append(f"Next {entry.next_run}")
        parts.append(f"Last result: {entry.last_result or 'none recorded'}")
        blockers = entry.blockers
        details = [f"Cannot start: {blocker}" for blocker in blockers]
        details += entry.problems
        if entry.last_logged:
            details.append(f"Last logged: {entry.last_logged}")
        # History is optional: an unreadable log or journal is named here and
        # never changes the scheduler's result or the warning it owns.
        details += [f"History unavailable: {reason}" for reason in entry.history]
        details.append(f"Runner     {entry.runner or ('none' if entry.argv == [] else 'unknown')}")
        details += [f"Then runs  {shlex.join(command)}" for command in (entry.invocation or [])[1:]]
        details.append(f"Directory  {entry.directory or 'not set'}")
        if entry.log:
            details.append(f"Log        {entry.log}")
        if entry.roots:
            details.append(f"Roots      {' '.join(entry.roots)} (registered explicitly; "
                           f"the manual preview covers every worktree)")
        details += _settings_details(entry.environment, manual)
        warn = bool(blockers or entry.problems or not entry.loaded or not settled(entry.last_result))
        described.append((" | ".join(parts), warn, details))
    return described


def _settings_details(environment, manual):
    if environment is None:
        return ["Settings   unknown (the registration could not be read)"]
    differing = [f"{key}={environment[key]} (manual {manual[key]})"
                 for key in KNOBS if key in environment and key in manual and environment[key] != manual[key]]
    unknown = [key for key in KNOBS if key not in environment]
    details = [f"Settings   {item}" for item in differing]
    if unknown:
        details.append(f"Settings   {', '.join(unknown)} inherited from the scheduler: unknown")
    extra = [f"{key}={value}" for key, value in environment.items()
             if key not in KNOBS and (key.startswith(("CARGO", "RUST", "SWEEP_")))]
    if extra:
        details.append(f"Also sets  {' '.join(extra)}")
    if not details:
        details.append("Settings   same as the manual preview")
    return details


# Installation

def primary_checkout(platform):
    """The primary checkout's directory and runner, refusing an older one."""
    anchor = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    checkout = sweep_scope.check_primary_anchor(anchor, RUNNERS[platform])
    return checkout.resolved, os.path.join(checkout.resolved, "scripts", RUNNERS[platform])


def _read_bytes(path):
    try:
        with open(path, "rb") as source:
            return source.read()
    except FileNotFoundError:
        return None


def _write_atomically(path, data):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    descriptor, temporary = tempfile.mkstemp(dir=os.path.dirname(path), prefix=".sweep-")
    try:
        with os.fdopen(descriptor, "wb") as output:
            output.write(data)
        os.replace(temporary, path)
    except BaseException:
        if os.path.exists(temporary):
            os.unlink(temporary)
        raise


def _restore(path, data):
    if data is None:
        if os.path.lexists(path):
            os.unlink(path)
    else:
        _write_atomically(path, data)


def _timer_active():
    code, out, err = run(["systemctl", "--user", "is-active", f"{UNIT}.timer"])
    state = out.strip()
    if code != 0 and not state:
        raise _failed("reading the timer state", code, out, err)
    return state == "active"


def _cron_entries(text):
    """([argv], directory, environment) of each managed cron command in `text`; None for one that cannot be parsed."""
    lines = text.split("\n") if text else []
    entries = []
    for index in managed_cron_lines(lines):
        if lines[index] != CRON_MARKER:
            try:
                argv, directory, environment = parse_cron_command(lines[index])
                entries.append(([argv], directory, environment))
            except ValueError:
                entries.append(None)
    return entries


def _shown(commands):
    """A command list for a message: a lone command as its argv, several as the list."""
    return commands[0] if commands and len(commands) == 1 else commands


def _restored_differences(before, after):
    """Why a job read back after a rollback is not the one read before the change; empty when it is.

    `before` and `after` are (commands, directory, environment) or None, with
    every command the job runs in order; an environment of None was not
    readable, so only the commands are compared.
    """
    if before is None or after is None:
        return [] if before == after else ["it could not be read back"]
    differences = []
    if after[:2] != before[:2]:
        differences.append(f"it runs {_shown(after[0])} in {after[1]}, not {_shown(before[0])} in {before[1]}")
    if before[2] is not None:
        settings = policy_differences(before[2], after[2], "previously", "restored")
        if settings:
            differences.append(f"it runs with other settings: {'; '.join(settings)}")
    return differences


class LinuxSnapshot:
    """Unit files, the wants link, the crontab, and the timer's live state.

    The loaded timer's command and settings are kept too: the unit files may
    have been edited since the manager loaded them, so a rollback reads the
    restored timer back and names any difference rather than assuming the
    files reproduce it.
    """

    def __init__(self):
        self.paths = unit_paths()
        self.files = {name: _read_bytes(self.paths[name]) for name in ("service", "timer")}
        link = self.paths["link"]
        self.link = os.readlink(link) if os.path.islink(link) else None
        self.crontab = read_crontab()
        self.crontab_changed = False
        try:
            self.manager = systemd_manager()
        except ScheduleError as error:
            raise ScheduleError(f"{error}, so its sweep timer cannot be confirmed stopped") from None
        self.active = self.manager and _timer_active()
        self.loaded = self._loaded() if self.manager else None

    @staticmethod
    def _loaded():
        found = inspect_systemd()
        if found is None or found.unreadable or not found.loaded:
            return None
        return found.invocation, found.directory, found.environment

    def restore(self):
        failures = []
        for name, data in self.files.items():
            try:
                _restore(self.paths[name], data)
            except OSError as error:
                failures.append(f"{self.paths[name]}: {error}")
        try:
            if os.path.lexists(self.paths["link"]):
                os.unlink(self.paths["link"])
            if self.link is not None:
                os.symlink(self.link, self.paths["link"])
        except OSError as error:
            failures.append(f"{self.paths['link']}: {error}")
        if self.crontab_changed and self.crontab is not None:
            try:
                if self.crontab:
                    _must(["crontab", "-"], "writing the crontab", self.crontab)
                else:
                    _remove_crontab()
                before, after = _cron_entries(self.crontab), _cron_entries(read_crontab())
            except ScheduleError as error:
                failures.append(f"the previous crontab: {error}")
            else:
                if len(after) != len(before):
                    failures.append(f"the previous crontab: it holds {len(after)} sweep entries, not {len(before)}")
                else:
                    failures += [f"the previous cron entry: {difference}" for was, now in zip(before, after)
                                 for difference in _restored_differences(was, now)]
        if self.manager:
            if run(["systemctl", "--user", "daemon-reload"])[0] != 0:
                failures.append("the unit files the systemd user manager has loaded")
            run(["systemctl", "--user", "start" if self.active else "stop", f"{UNIT}.timer"])
            # Stopping an unloaded unit fails although nothing runs, so the
            # outcome is read back rather than taken from the exit status.
            try:
                if _timer_active() != self.active:
                    failures.append(f"the active state of {UNIT}.timer")
            except ScheduleError as error:
                failures.append(f"the active state of {UNIT}.timer: {error}")
            if self.loaded is not None:
                found = inspect_systemd()
                if found is not None and found.unreadable:
                    failures.append(f"the previous {UNIT}.timer: {found.unreadable}")
                else:
                    now = (found.invocation, found.directory, found.environment) if found and found.loaded else None
                    failures += [f"the previous {UNIT}.timer: {difference}"
                                 for difference in _restored_differences(self.loaded, now)]
        return failures


def _without_managed_cron(text):
    lines = text.split("\n")
    owned = set(managed_cron_lines(lines))
    return "\n".join(line for index, line in enumerate(lines) if index not in owned)


def _write_crontab(snapshot, text):
    if snapshot is not None:
        snapshot.crontab_changed = True
    if text.strip():
        _must(["crontab", "-"], "writing the crontab", text if text.endswith("\n") else text + "\n")
    else:
        _remove_crontab()


def _retire_cron(snapshot, text):
    """Remove the managed cron lines and confirm the crontab no longer holds them."""
    _write_crontab(snapshot, _without_managed_cron(text))
    remaining = read_crontab()
    if remaining and managed_cron_lines(remaining.split("\n")):
        raise ScheduleError("the crontab still holds the sweep entry after its removal")


def _remove_units(paths):
    for name in ("link", "timer", "service"):
        if os.path.lexists(paths[name]):
            os.unlink(paths[name])


def _verify(found, directory, argv, environment):
    """Raise unless the scheduler reports only the command install wrote, its directory, and its policy settings.

    `environment` is the registered environment; the settings compared are the
    ones the scheduler will start the job with (systemd's effective D-Bus
    environment, drop-ins included; launchd's loaded job; the parsed cron line).
    """
    if found is None:
        raise ScheduleError("the scheduler does not report the new registration")
    if found.unreadable:
        raise ScheduleError(found.unreadable)
    # Named first: launchd also reports a loaded policy its file does not hold as a problem.
    differences = policy_differences(environment, found.environment) if found.environment is not None else []
    if differences:
        raise ScheduleError(f"the new registration runs with other settings: {'; '.join(differences)}")
    # A read-back the inspection could not fully validate is not the registration that was written.
    if found.problems:
        raise ScheduleError(f"the new registration does not read back cleanly: {'; '.join(found.problems)}")
    # Every command counts: one a drop-in adds would run with the sweep.
    if found.invocation != [argv] or found.directory != directory:
        raise ScheduleError(f"the scheduler reports {_shown(found.invocation)} in {found.directory}, "
                            f"expected {argv} in {directory}")
    if found.environment is None:
        raise ScheduleError(f"the new registration runs with other settings: {policy_differences(environment, None)[0]}")


def install_linux(directory, runner, environment):
    try:
        # An unreadable crontab, timer state, or user manager stops the install before any change.
        snapshot = LinuxSnapshot()
    except ScheduleError as error:
        _fail(error, [], "linux")
    argv = ["/bin/bash", runner, "run"]
    try:
        if snapshot.manager:
            service, timer = systemd_units(directory, runner, environment)
            # Retire a cron schedule first so the two never both run.
            if snapshot.crontab and managed_cron_lines(snapshot.crontab.split("\n")):
                _retire_cron(snapshot, snapshot.crontab)
            _write_atomically(snapshot.paths["service"], service.encode())
            _write_atomically(snapshot.paths["timer"], timer.encode())
            # `systemctl --user enable` insists on writing its .wants link under
            # XDG_CONFIG_HOME, which fails on a CIFS `~/.config` (no symlink
            # support). systemd honors .wants in every directory on the user
            # unit search path, so linking it here reaches the same state.
            os.makedirs(os.path.dirname(snapshot.paths["link"]), exist_ok=True)
            if os.path.lexists(snapshot.paths["link"]):
                os.unlink(snapshot.paths["link"])
            os.symlink(snapshot.paths["timer"], snapshot.paths["link"])
            _must(["systemctl", "--user", "daemon-reload"], "reloading the systemd user manager")
            _must(["systemctl", "--user", "start", f"{UNIT}.timer"], "starting the timer")
            installed = inspect_systemd()
            _verify(installed, directory, argv, environment)
            print(f"Installed systemd user timer '{UNIT}.timer' (daily, catches up missed runs).")
            _report_linger()
        else:
            entry = cron_entry(directory, runner, environment)
            if snapshot.crontab is None:
                raise ScheduleError("neither a systemd user manager nor crontab is available")
            if any(snapshot.files.values()) or snapshot.link:
                # No user manager is running (the snapshot refused one that does
                # not answer), so these files have no loaded timer behind them.
                _remove_units(snapshot.paths)
            text = _without_managed_cron(snapshot.crontab).rstrip("\n")
            _write_crontab(snapshot, (text + "\n" if text else "") + f"{CRON_MARKER}\n{entry}\n")
            cron = inspect_cron()
            if len(cron) != 1:
                raise ScheduleError(f"the crontab holds {len(cron)} managed sweep entries, expected 1")
            installed = cron[0]
            _verify(installed, directory, argv, environment)
            print("Installed cron entry (daily 04:00). No systemd user instance, so missed runs are skipped.")
    except (ScheduleError, OSError) as error:
        _fail(error, snapshot.restore(), "linux")
    print(f"Runner: {runner}\nDirectory: {directory}\nLog: {installed.log or 'unknown'}")


def _report_linger():
    # Minimal hosts may lack a polkit agent. Linger is optional for
    # installation, but required to schedule runs while logged out.
    user = os.environ.get("USER") or subprocess.run(["id", "-un"], capture_output=True, text=True).stdout.strip()
    code, out, _ = run(["loginctl", "show-user", user, "--property=Linger", "--value"])
    if (code == 0 and out.strip() == "yes") or run(["loginctl", "--no-ask-password", "enable-linger", user])[0] == 0:
        print("Scheduled sweeps can run even after you sign out.")
    else:
        print("Scheduled sweeps may stop after you sign out. To keep them running, ask an administrator to run:\n"
              f"  sudo loginctl enable-linger {user}", file=sys.stderr)


def _fail(error, restore_failures, platform, operation="install"):
    print(f"sweep: schedule {operation} failed: {error}", file=sys.stderr)
    for failure in restore_failures:
        print(f"sweep: rollback could not restore {failure}", file=sys.stderr)
    surviving = inspect(platform)
    if surviving:
        for headline, _, details in describe(surviving, {}):
            print(f"Registered now: {headline}", file=sys.stderr)
            for detail in details:
                if not detail.startswith("Settings") and not detail.startswith("Also"):
                    print(f"  {detail}", file=sys.stderr)
    else:
        print("No sweep schedule is registered now.", file=sys.stderr)
    raise SystemExit(1)


def install_macos(directory, runner, environment):
    path, log = plist_path(), launchd_log_path(environment)
    domain = "gui/" + str(os.getuid()) if run(["launchctl", "print", f"gui/{os.getuid()}"])[0] == 0 \
        else f"user/{os.getuid()}"
    try:
        # A job whose state cannot be read is neither replaced nor joined by a second one.
        prior_loaded = loaded_launchd()
    except ScheduleError as error:
        _fail(error, [], "macos")
    # Each previous job is reloaded from the file it was loaded from, so one
    # that file no longer reproduces is left in place rather than removed.
    prior_sources = []
    for prior_domain, text in prior_loaded:
        try:
            source, saved = launchd_source(prior_domain, text)
        except ScheduleError as error:
            _fail(f"{error}, so a failed replacement could not restore it; remove it with "
                  "`just uninstall-sweep`, then install again", [], "macos")
        argv_before, directory_before, environment_before = parse_launchctl(text)[:3]
        prior_sources.append((prior_domain, source, saved, argv_before, directory_before, environment_before or {}))
    argv = ["/bin/bash", runner, "run"]
    data = plistlib.dumps({
        "Label": LABEL,
        "ProgramArguments": argv,
        "WorkingDirectory": directory,
        "EnvironmentVariables": environment,
        "StartCalendarInterval": [{"Weekday": day, "Hour": 4, "Minute": 0} for day in (0, 3)],
        "StandardOutPath": log,
        "StandardErrorPath": log,
    })
    os.makedirs(os.path.dirname(path), exist_ok=True)
    os.makedirs(os.path.dirname(log), exist_ok=True)
    descriptor, staged = tempfile.mkstemp(dir=os.path.dirname(path), prefix=f".{LABEL}.")
    with os.fdopen(descriptor, "wb") as output:
        output.write(data)
    try:
        _must(["plutil", "-lint", staged], "checking the property list")
    except ScheduleError as error:
        os.unlink(staged)
        _fail(error, [], "macos")
    prior = _read_bytes(path)
    try:
        # Every loaded copy is retired so the replacement is the only schedule.
        for prior_domain, _ in prior_loaded:
            _must(["launchctl", "bootout", f"{prior_domain}/{LABEL}"], f"unloading the previous job in {prior_domain}")
        os.replace(staged, path)
        _must(["launchctl", "bootstrap", domain, path], "loading the job")
        _verify(inspect_launchd(), directory, argv, environment)
    except (ScheduleError, OSError) as error:
        failures = []
        if os.path.exists(staged):
            os.unlink(staged)
        run(["launchctl", "bootout", f"{domain}/{LABEL}"])
        try:
            _restore(path, prior)
        except OSError as restore_error:
            failures.append(f"{path}: {restore_error}")
        for prior_domain, source, saved, argv_before, directory_before, environment_before in prior_sources:
            try:
                text = launchd_job(prior_domain)
                if text is None:
                    # Every source that `launchd_source` accepted held these bytes, so
                    # domains sharing a file never write different contents to it.
                    if _read_bytes(source) != saved:
                        _restore(source, saved)
                    run(["launchctl", "bootstrap", prior_domain, source])
                    text = launchd_job(prior_domain)
            except (ScheduleError, OSError) as restore_error:
                failures.append(f"the previous job in {prior_domain}: {restore_error}")
                continue
            if text is None:
                failures.append(f"the previous job in {prior_domain}")
                continue
            argv_now, directory_now, environment_now = parse_launchctl(text)[:3]
            if (argv_now, directory_now) != (argv_before, directory_before):
                failures.append(f"the previous job in {prior_domain}: it runs {argv_now} in {directory_now}, "
                                f"not {argv_before} in {directory_before}")
            differences = policy_differences(environment_before, environment_now or {}, "previously", "restored")
            if differences:
                failures.append(f"the previous job in {prior_domain}: it runs with other settings: "
                                f"{'; '.join(differences)}")
        _fail(error, failures, "macos")
    print(f"Installed the macOS sweep schedule for {LAUNCHD_CALENDAR}.")
    print(f"Runner: {runner}\nDirectory: {directory}\nLog: {log}")


def _uninstall_systemd(removed):
    paths = unit_paths()
    try:
        manager = systemd_manager()
    except ScheduleError as error:
        raise ScheduleError(f"{error}, so its sweep timer cannot be confirmed removed") from None
    if manager and _show(f"{UNIT}.timer", "LoadState").get("LoadState") == "loaded":
        _must(["systemctl", "--user", "stop", f"{UNIT}.timer"], "stopping the timer")
        removed.append(f"systemd user timer '{UNIT}.timer'")
    if any(os.path.lexists(paths[name]) for name in paths):
        _remove_units(paths)
        removed.append(unit_dir())
        if manager:
            _must(["systemctl", "--user", "daemon-reload"], "reloading the systemd user manager")


def _uninstall_launchd(removed):
    # Every domain is read before any change, so an unreadable one leaves the job and its plist in place.
    loaded = [domain for domain in launchd_domains() if launchd_job(domain) is not None]
    for domain in loaded:
        # bootout can report failure for a job it did unload, so the domain is read back instead.
        code, out, err = run(["launchctl", "bootout", f"{domain}/{LABEL}"])
        if launchd_job(domain) is not None:
            detail = (err or out).strip() or f"exit status {code}"
            raise ScheduleError(f"the launch agent in {domain} is still loaded after bootout: {detail}")
        removed.append(f"launch agent in {domain}")
    if os.path.exists(plist_path()):
        os.unlink(plist_path())
        removed.append(plist_path())


def _uninstall_cron(removed):
    text = read_crontab()
    lines = text.split("\n") if text else []
    owned = managed_cron_lines(lines)
    if owned:
        _retire_cron(None, text)
        entries = any(lines[index] != CRON_MARKER for index in owned)
        removed.append("cron entry" if entries else "orphaned cron marker")


def uninstall(platform):
    """Remove every managed registration, then fail naming any that is still registered.

    The Linux providers are removed independently, so a failure in one still
    removes the other. A provider whose state cannot be read is left unchanged
    and fails the uninstall.
    """
    removed, errors = [], []
    steps = (_uninstall_launchd,) if platform == "macos" else (_uninstall_systemd, _uninstall_cron)
    for step in steps:
        try:
            step(removed)
        except (ScheduleError, OSError) as error:
            errors.append(str(error))
    for item in removed:
        print(f"Removed {item}.")
    if errors or inspect(platform):
        _fail("; ".join(errors) or "a sweep schedule is still registered", [], platform, "uninstall")
    if not removed:
        print("No sweep schedule was registered.")


def load_report():
    spec = importlib.util.spec_from_file_location(
        "sweep_report", os.path.join(os.path.dirname(os.path.abspath(__file__)), "sweep-report.py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def main(argv=None):
    argv = sys.argv[1:] if argv is None else argv
    if len(argv) != 2 or argv[0] not in RUNNERS or argv[1] not in ("install", "uninstall", "status"):
        print("usage: sweep-schedule.py <linux|macos> <install|uninstall|status>", file=sys.stderr)
        return 2
    platform, operation = argv
    report = load_report()
    try:
        settings = report.load_settings(os.environ)
    except report.UsageError as error:
        print(f"sweep: {error}", file=sys.stderr)
        return 2
    if operation == "status":
        registrations = inspect(platform)
        for headline, _, details in describe(registrations, policy_environment(settings)):
            print(headline)
            for detail in details:
                print(f"  {detail}")
        # Linux status ends with each registered log's tail, as its wrapper always did; macOS status never had one.
        for line in history_tails(registrations) if platform == "linux" else []:
            print(line)
        return 0
    if operation == "uninstall":
        try:
            uninstall(platform)
        except (ScheduleError, OSError) as error:
            print(f"sweep: schedule uninstall failed: {error}", file=sys.stderr)
            return 1
        return 0
    try:
        directory, runner = primary_checkout(platform)
        environment = registered_environment(settings, os.environ, directory)
        # Refuse an unrepresentable path before any scheduler state changes.
        for value in (directory, runner, *environment.values()):
            _representable(value, "the scheduler")
    except sweep_scope.ScopeError as error:
        print(f"sweep: {error.location}: {error.detail}", file=sys.stderr)
        return 1
    except ScheduleError as error:
        print(f"sweep: cannot register the schedule: {error}", file=sys.stderr)
        return 1
    (install_macos if platform == "macos" else install_linux)(directory, runner, environment)
    return 0


if __name__ == "__main__":
    sys.exit(main())
