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

from dataclasses import dataclass, field
import importlib.util
import json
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
LEGACY_CRON = re.compile(r"0 4 \* \* \* (.+)/scripts/linux-cargo-sweep\.sh run (.+)")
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
    read and empty when the registration holds no command. `roots` are
    explicit roots a legacy registration froze in.
    """

    provider: str
    loaded: bool
    source: str
    argv: Optional[List[str]] = None
    directory: Optional[str] = None
    environment: Optional[Dict[str, str]] = None
    next_run: Optional[str] = None
    last_result: Optional[str] = None
    problems: List[str] = field(default_factory=list)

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


def _must(argv, what, stdin=None):
    code, out, err = run(argv, stdin)
    if code != 0:
        raise ScheduleError(f"{what} failed: {(err or out).strip() or f'exit status {code}'}")
    return out


# Settings carried by every registration.

def policy_environment(settings):
    """The seven SWEEP_* policy knobs as normalized strings, in a fixed order."""
    values = (settings.time_days, settings.max_size, settings.hard_max_size, settings.min_free_gib,
              settings.incremental_max_gib, settings.orphan_days, ":".join(settings.orphan_dirs))
    return dict(zip(KNOBS, (str(value) for value in values)))


def registered_environment(settings, env):
    values = policy_environment(settings)
    if env.get("SWEEP_LOG"):
        values["SWEEP_LOG"] = env["SWEEP_LOG"]
    return values


def _representable(value, scheduler):
    if any(ord(character) < 32 or ord(character) == 127 for character in value):
        raise ScheduleError(f"{value!r} contains a control character, which {scheduler} cannot represent")
    if value != value.strip():
        raise ScheduleError(f"{value!r} starts or ends with whitespace, which {scheduler} cannot represent")
    return value


def _home():
    return os.environ.get("HOME") or os.path.expanduser("~")


def linux_log_path(environment=None):
    explicit = (environment or {}).get("SWEEP_LOG") or os.environ.get("SWEEP_LOG")
    state = os.environ.get("XDG_STATE_HOME") or os.path.join(_home(), ".local", "state")
    return explicit or os.path.join(state, "rusty-biscuit-sweep.log")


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
    """The command, directory, and environment of a service file, unexpanded."""
    argv, directory, environment = None, None, {}
    for line in text.splitlines():
        key, _, value = line.partition("=")
        value = value.strip().replace("%%", "%")
        if key == "ExecStart":
            argv = shlex.split(value.lstrip("@-:+!"))
        elif key == "WorkingDirectory":
            directory = value.lstrip("-")
        elif key == "Environment":
            for word in shlex.split(value):
                name, _, setting = word.partition("=")
                environment[name] = setting
    return argv, directory, environment


def systemd_usable():
    return run(["systemctl", "--user", "show-environment"])[0] == 0


def user_manager_endpoint():
    runtime = os.environ.get("XDG_RUNTIME_DIR") or f"/run/user/{os.getuid()}"
    return os.path.exists(os.path.join(runtime, "systemd", "private"))


def _show(unit, *properties):
    code, out, _ = run(["systemctl", "--user", "show", unit, "-p", ",".join(properties)])
    values = {}
    if code == 0:
        for line in out.splitlines():
            key, _, value = line.partition("=")
            values[key] = value
    return values


def _bus_path(unit):
    return "/org/freedesktop/systemd1/unit/" + "".join(
        character if character.isalnum() else f"_{ord(character):02x}" for character in unit)


def _bus_property(name, signature):
    """The `data` of a busctl JSON reply whose `type` starts with `signature`."""
    code, out, err = run(["busctl", "--user", "--json=short", "get-property", "org.freedesktop.systemd1",
                          _bus_path(f"{UNIT}.service"), "org.freedesktop.systemd1.Service", name])
    if code != 0:
        raise ValueError(err.strip() or f"busctl exit status {code}")
    document = json.loads(out, object_pairs_hook=sweep_scope._unique_object)
    if not isinstance(document, dict) or "data" not in document:
        raise ValueError(f"{name}: the reply has no data member")
    kind = document.get("type")
    if not isinstance(kind, str) or not kind.startswith(signature):
        raise ValueError(f"{name}.type: expected {signature}..., got {kind!r}")
    if not isinstance(document["data"], list):
        raise ValueError(f"{name}.data: not an array")
    return document["data"]


def _bus_argv():
    """The first ExecStart command's argv; [] when the unit has no ExecStart."""
    data = _bus_property("ExecStart", "a(sasb")
    if not data:
        return []
    entry = data[0]
    if not isinstance(entry, list) or len(entry) < 3:
        raise ValueError("ExecStart.data[0]: not an (sasb...) entry")
    if not isinstance(entry[0], str) or not entry[0]:
        raise ValueError("ExecStart.data[0].path: not a nonempty string")
    argv = entry[1]
    if not isinstance(argv, list) or not argv or not all(isinstance(word, str) for word in argv):
        raise ValueError("ExecStart.data[0].argv: not a nonempty string array")
    return argv


def _bus_environment():
    data = _bus_property("Environment", "as")
    for index, entry in enumerate(data):
        if not isinstance(entry, str) or "=" not in entry:
            raise ValueError(f"Environment.data[{index}]: not a NAME=value string")
    return dict(entry.partition("=")[::2] for entry in data)


def journal_outcome():
    """The last run outcome the user journal recorded, or None.

    A failed start logs the process's EXIT_STATUS (with `status=203/EXEC` in
    its message) before the failed job; a successful one logs only the job's
    `done` result. The manager's `Result` does not survive this case.
    """
    code, out, _ = run(["journalctl", "--user", "-u", f"{UNIT}.service", "-o", "json", "-n", "200",
                        "--no-pager"])
    if code != 0:
        return None
    outcome = None
    for line in out.splitlines():
        if not line.strip():
            continue
        try:
            entry = json.loads(line, object_pairs_hook=sweep_scope._unique_object)
        except ValueError:
            continue
        if not isinstance(entry, dict):
            continue
        status = entry.get("EXIT_STATUS")
        if isinstance(status, str) and status not in ("", "0"):
            detail = re.search(r"status=(\S+)", str(entry.get("MESSAGE", "")))
            outcome = f"failed with exit status {detail.group(1) if detail else status}"
        elif entry.get("JOB_TYPE") == "start" and entry.get("JOB_RESULT") == "done":
            outcome = "success"
    return outcome


def inspect_systemd():
    paths = unit_paths()
    timer = _show(f"{UNIT}.timer", "LoadState", "NextElapseUSecRealtime", "LastTriggerUSec")
    if timer.get("LoadState") == "loaded":
        service = _show(f"{UNIT}.service", "WorkingDirectory", "Result", "ExecMainExitTimestamp",
                        "ExecMainStatus", "FragmentPath")
        found = Registration("systemd", True, service.get("FragmentPath") or paths["service"],
                             directory=service.get("WorkingDirectory") or None,
                             next_run=timer.get("NextElapseUSecRealtime") or None)
        try:
            found.argv = _bus_argv()
            found.environment = _bus_environment()
        except ValueError as error:
            found.problems.append(f"could not read the loaded command: {error}")
        if service.get("ExecMainExitTimestamp"):
            result = service.get("Result", "")
            found.last_result = "success" if result == "success" else (
                f"{result} (exit status {service.get('ExecMainStatus', '?')})")
        else:
            found.last_result = journal_outcome()
        return found
    if not os.path.exists(paths["service"]):
        return None
    found = Registration("systemd", False, paths["service"])
    try:
        with open(paths["service"], encoding="utf-8") as unit:
            found.argv, found.directory, found.environment = parse_unit(unit.read())
    except (OSError, ValueError) as error:
        found.problems.append(f"could not read {paths['service']}: {error}")
    return found


# cron

def read_crontab():
    """The crontab text, "" when the user has none, or None when cron is unavailable."""
    code, out, err = run(["crontab", "-l"])
    if code == 127:
        return None
    return out if code == 0 else ""


def managed_cron_lines(lines):
    owned = []
    for index, line in enumerate(lines):
        if line == CRON_MARKER:
            owned.append(index)
            following = lines[index + 1] if index + 1 < len(lines) else ""
            if following and not following.startswith("#"):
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


def log_outcome(path):
    """The last result the Linux runner logged, or None."""
    try:
        with open(path, encoding="utf-8", errors="replace") as log:
            lines = log.read().splitlines()
    except OSError:
        return None
    started, outcome = None, None
    for line in lines:
        begin = re.fullmatch(r"=== (\S+) ===", line)
        end = re.fullmatch(r"=== exit (\d+) ===", line)
        if end:
            outcome = "success" if end.group(1) == "0" else f"failed with exit status {end.group(1)}"
            outcome += f" ({started})" if started else ""
        elif begin:
            started = begin.group(1)
    return outcome


def inspect_cron():
    text = read_crontab()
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
        entry.last_result = log_outcome(linux_log_path(entry.environment))
        found.append(entry)
    return found


# launchd

def plist_path():
    return os.path.join(_home(), "Library", "LaunchAgents", f"{LABEL}.plist")


def launchd_log_path():
    return os.environ.get("SWEEP_LOG") or os.path.join(_home(), "Library", "Logs", "rusty-biscuit-sweep.log")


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


def loaded_launchd():
    """(domain, `launchctl print` text) of the loaded job, or None."""
    for domain in launchd_domains():
        code, out, _ = run(["launchctl", "print", f"{domain}/{LABEL}"])
        if code == 0:
            return domain, out
    return None


def parse_launchctl(text):
    """Arguments, directory, environment, and last exit code from `launchctl print`."""
    argv, directory, environment, last = None, None, None, None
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
    return argv, directory, environment, last


def inspect_launchd():
    loaded = loaded_launchd()
    if loaded:
        domain, text = loaded
        argv, directory, environment, last = parse_launchctl(text)
        found = Registration("launchd", True, f"{domain}/{LABEL}", argv=argv, directory=directory,
                             environment=environment, next_run=LAUNCHD_CALENDAR)
        if last and last != "(never exited)":
            found.last_result = "success" if last == "0" else f"failed with exit status {last}"
        if argv is None:
            found.problems.append("launchctl did not report the job's arguments")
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
        state = "loaded" if entry.loaded else "installed but not loaded"
        parts = [f"{PROVIDER_LABELS[entry.provider]} {state}"]
        if entry.next_run:
            parts.append(f"Next {entry.next_run}")
        parts.append(f"Last result: {entry.last_result or 'none recorded'}")
        blockers = entry.blockers
        details = [f"Cannot start: {blocker}" for blocker in blockers]
        details += entry.problems
        details.append(f"Runner     {entry.runner or ('none' if entry.argv == [] else 'unknown')}")
        details.append(f"Directory  {entry.directory or 'not set'}")
        if entry.roots:
            details.append(f"Roots      {' '.join(entry.roots)} (registered explicitly; "
                           f"the manual preview covers every worktree)")
        details += _settings_details(entry.environment, manual)
        warn = bool(blockers or entry.problems or not entry.loaded
                    or (entry.last_result or "success") != "success")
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


class LinuxSnapshot:
    """Unit files, the wants link, the crontab, and the timer's live state."""

    def __init__(self):
        self.paths = unit_paths()
        self.files = {name: _read_bytes(self.paths[name]) for name in ("service", "timer")}
        link = self.paths["link"]
        self.link = os.readlink(link) if os.path.islink(link) else None
        self.crontab = read_crontab()
        self.crontab_changed = False
        self.manager = systemd_usable()
        self.active = self.manager and run(["systemctl", "--user", "is-active", f"{UNIT}.timer"])[1].strip() == "active"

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
            argv = ["crontab", "-"] if self.crontab else ["crontab", "-r"]
            if run(argv, self.crontab)[0] != 0:
                failures.append("the previous crontab could not be restored")
        if self.manager:
            run(["systemctl", "--user", "daemon-reload"])
            run(["systemctl", "--user", "start" if self.active else "stop", f"{UNIT}.timer"])
        return failures


def _without_managed_cron(text):
    lines = text.split("\n")
    owned = set(managed_cron_lines(lines))
    return "\n".join(line for index, line in enumerate(lines) if index not in owned)


def _write_crontab(snapshot, text):
    snapshot.crontab_changed = True
    if text.strip():
        _must(["crontab", "-"], "writing the crontab", text if text.endswith("\n") else text + "\n")
    else:
        run(["crontab", "-r"])


def _remove_units(paths):
    for name in ("link", "timer", "service"):
        if os.path.lexists(paths[name]):
            os.unlink(paths[name])


def _verify(found, directory, argv):
    if found is None:
        raise ScheduleError("the scheduler does not report the new registration")
    if found.argv != argv or found.directory != directory:
        raise ScheduleError(f"the scheduler reports {found.argv} in {found.directory}, expected {argv} in {directory}")


def install_linux(directory, runner, environment):
    snapshot = LinuxSnapshot()
    argv = ["/bin/bash", runner, "run"]
    try:
        if snapshot.manager:
            service, timer = systemd_units(directory, runner, environment)
            # Retire a cron schedule first so the two never both run.
            if snapshot.crontab and managed_cron_lines(snapshot.crontab.split("\n")):
                _write_crontab(snapshot, _without_managed_cron(snapshot.crontab))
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
            _verify(inspect_systemd(), directory, argv)
            print(f"Installed systemd user timer '{UNIT}.timer' (daily, catches up missed runs).")
            _report_linger()
        else:
            entry = cron_entry(directory, runner, environment)
            if snapshot.crontab is None:
                raise ScheduleError("neither a systemd user manager nor crontab is available")
            if any(snapshot.files.values()) or snapshot.link:
                if user_manager_endpoint():
                    raise ScheduleError(
                        "a systemd user manager is running but does not answer, so the installed "
                        f"timer in {unit_dir()} cannot be confirmed stopped")
                _remove_units(snapshot.paths)
            text = _without_managed_cron(snapshot.crontab).rstrip("\n")
            _write_crontab(snapshot, (text + "\n" if text else "") + f"{CRON_MARKER}\n{entry}\n")
            cron = inspect_cron()
            if len(cron) != 1:
                raise ScheduleError(f"the crontab holds {len(cron)} managed sweep entries, expected 1")
            _verify(cron[0], directory, argv)
            print("Installed cron entry (daily 04:00). No systemd user instance, so missed runs are skipped.")
    except (ScheduleError, OSError) as error:
        _fail(error, snapshot.restore(), "linux")
    print(f"Runner: {runner}\nDirectory: {directory}\nLog: {linux_log_path(environment)}")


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


def _fail(error, restore_failures, platform):
    print(f"sweep: schedule install failed: {error}", file=sys.stderr)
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
    path, log = plist_path(), launchd_log_path()
    domain = "gui/" + str(os.getuid()) if run(["launchctl", "print", f"gui/{os.getuid()}"])[0] == 0 \
        else f"user/{os.getuid()}"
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
    prior, prior_loaded = _read_bytes(path), loaded_launchd()
    try:
        if prior_loaded:
            _must(["launchctl", "bootout", f"{prior_loaded[0]}/{LABEL}"], "unloading the previous job")
        os.replace(staged, path)
        _must(["launchctl", "bootstrap", domain, path], "loading the job")
        _verify(inspect_launchd(), directory, argv)
    except (ScheduleError, OSError) as error:
        failures = []
        if os.path.exists(staged):
            os.unlink(staged)
        run(["launchctl", "bootout", f"{domain}/{LABEL}"])
        try:
            _restore(path, prior)
        except OSError as restore_error:
            failures.append(f"{path}: {restore_error}")
        if prior_loaded and run(["launchctl", "bootstrap", prior_loaded[0], path])[0] != 0:
            failures.append(f"the previous job in {prior_loaded[0]}")
        _fail(error, failures, "macos")
    print(f"Installed the macOS sweep schedule for {LAUNCHD_CALENDAR}.")
    print(f"Runner: {runner}\nDirectory: {directory}\nLog: {log}")


def uninstall(platform):
    removed = []
    if platform == "macos":
        for domain in launchd_domains():
            if run(["launchctl", "bootout", f"{domain}/{LABEL}"])[0] == 0:
                removed.append(f"launch agent in {domain}")
        if os.path.exists(plist_path()):
            os.unlink(plist_path())
            removed.append(plist_path())
    else:
        paths = unit_paths()
        manager = systemd_usable()
        if manager and _show(f"{UNIT}.timer", "LoadState").get("LoadState") == "loaded":
            _must(["systemctl", "--user", "stop", f"{UNIT}.timer"], "stopping the timer")
            removed.append(f"systemd user timer '{UNIT}.timer'")
        if any(os.path.lexists(paths[name]) for name in paths):
            _remove_units(paths)
            removed.append(unit_dir())
            if manager:
                _must(["systemctl", "--user", "daemon-reload"], "reloading the systemd user manager")
            elif user_manager_endpoint():
                print("sweep: the systemd user manager did not answer; a loaded timer stops at its next reload.",
                      file=sys.stderr)
        text = read_crontab()
        if text and managed_cron_lines(text.split("\n")):
            remaining = _without_managed_cron(text)
            if remaining.strip():
                _must(["crontab", "-"], "writing the crontab", remaining)
            else:
                run(["crontab", "-r"])
            removed.append("cron entry")
    for item in removed:
        print(f"Removed {item}.")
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
        for headline, _, details in describe(inspect(platform), policy_environment(settings)):
            print(headline)
            for detail in details:
                print(f"  {detail}")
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
        environment = registered_environment(settings, os.environ)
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
