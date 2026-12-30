"""Preview or apply the Unix Cargo sweep policy over the selected checkouts.

`sweep.sh` launches this engine. Preview and execution select the same
checkouts and targets through `sweep_scope`, visit them in the same order, and
choose the same passes for each physical target:

1. incremental caches over SWEEP_INCREMENTAL_MAX_GIB combined (default 15)
2. artifacts untouched for SWEEP_TIME_DAYS (default 14)
3. artifacts from toolchains that are no longer installed
4. a size cap: SWEEP_HARD_MAX_SIZE (default 200GB) while the target's volume
   has SWEEP_MIN_FREE_GIB (default 100) free, else SWEEP_MAX_SIZE (120GB)

Passes 1-3 finish for every target a checkout owns before any of its caps.
One stale-target pass then removes aged Cargo output directories under
SWEEP_ORPHAN_DIRS that no checkout, configured target, or Git checkout
overlaps.

Usage: sweep-report.py [--dry-run] [ROOT ...]
Internal: --status (preview plus the registered schedule, read through
sweep-schedule.py), --install-tools (execution installs cargo-sweep after the
build check), --wait (manual runs wait for builds and show a grouped report;
scheduled runs defer and keep the detailed history).

Design: fixes/2026-11-01-fix-broken-sweep/spec.md (see "Required behavior").
Python 3.9 and the standard library only: the macOS build host runs 3.9.
"""
# sweep-schedule-contract: 1

from collections import Counter
from dataclasses import dataclass, replace
import errno
import importlib.util
import io
import json
import os
from pathlib import Path
import plistlib
import re
import shutil
import socket
import stat
import subprocess
import sys
import tempfile
import time
from typing import Dict, List, Optional, Tuple

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import sweep_scope  # noqa: E402

GIB = 1024**3
BUILD_PROCESSES = "cargo|rustc|clippy-driver|cargo-nextest"
WAIT_POLL_SECONDS = 2
WAIT_REPORT_SECONDS = 60
INCREMENTAL = "Incremental caches"
INSTALLED = "Artifacts from removed toolchains"
ORPHANS = "Stale external targets"
SHARED_TMP = "/tmp"
CRITERION_NAMES = {
    "--time": "remove_older_than",
    "--installed": "remove_not_built_with",
    "--maxsize": "remove_older_until_fits",
}
U64_MAX = 2**64 - 1
# cargo-sweep 0.8.0 multiplies a bare MB count, and its age pass multiplies
# days into seconds, in u64 without an overflow check: a larger value wraps
# into a small cap or age, so it is refused here although Cargo accepts it.
MAX_BARE_MB = U64_MAX // 1024**2
MAX_DAYS = U64_MAX // 86400
# What Rust's `str::trim` removes, which `human_size` applies before parsing.
RUST_WHITESPACE = "\t\n\x0b\x0c\r \x85\xa0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006" \
    "\u2007\u2008\u2009\u200a\u2028\u2029\u202f\u205f\u3000"
SIZE_UNITS = {"b", "kb", "mb", "gb", "tb", "pb", "eb", "zb", "yb",
              "kib", "mib", "gib", "tib", "pib", "eib", "zib", "yib"}


class UsageError(Exception):
    pass


class Deferred(Exception):
    """A build is running; stop before the next mutation."""


class Unavailable(Exception):
    """cargo-sweep could not be installed; no pass can run."""


class Failed(Exception):
    """A cleanup action failed; nothing further may change on this host."""

    def __init__(self, label, location, detail):
        super().__init__(detail)
        self.label = label
        self.location = location
        self.detail = detail


@dataclass(frozen=True)
class Settings:
    time_days: int
    max_size: str
    hard_max_size: str
    min_free_gib: int
    incremental_max_gib: int
    orphan_days: int
    orphan_dirs: Tuple[str, ...]


def load_settings(env):
    # An empty value means the default, as the shell's `${VAR:-default}` did.
    def text(name, default):
        return env.get(name) or default

    def integer(name, default, limit=None):
        value = text(name, str(default))
        if not re.fullmatch(r"[0-9]+", value):
            raise UsageError(f"{name} must be a non-negative integer, got: {value}")
        if limit is not None and int(value) > limit:
            raise UsageError(f"{name} must be at most {limit}, got: {value}")
        return int(value)

    def size(name, default):
        value = text(name, default)
        try:
            return cargo_size(value)
        except ValueError as error:
            raise UsageError(f"{name} must be a size cargo-sweep accepts, such as 500 (MiB), 1.5GB, "
                             f"or 100MiB, got: {value!r} ({error})") from None

    time_days = integer("SWEEP_TIME_DAYS", 14, MAX_DAYS)
    cache = env.get("XDG_CACHE_HOME") or os.path.join(env.get("HOME") or os.path.expanduser("~"), ".cache")
    return Settings(
        time_days=time_days,
        max_size=size("SWEEP_MAX_SIZE", "120GB"),
        hard_max_size=size("SWEEP_HARD_MAX_SIZE", "200GB"),
        min_free_gib=integer("SWEEP_MIN_FREE_GIB", 100),
        incremental_max_gib=integer("SWEEP_INCREMENTAL_MAX_GIB", 15),
        orphan_days=integer("SWEEP_ORPHAN_DAYS", time_days, MAX_DAYS),
        orphan_dirs=tuple(part for part in text("SWEEP_ORPHAN_DIRS", f"{cache}:{SHARED_TMP}").split(":") if part),
    )


def cargo_size(value):
    """`value` as an argument `cargo sweep --maxsize` reads as the same size.

    Mirrors cargo-sweep 0.8.0: a `human_size` size (an unsigned decimal, then
    a case-insensitive unit such as GB or GiB, optionally spaced or padded)
    or else a bare u64 count of MiB. A padded size comes back trimmed. Raises
    ValueError naming what Cargo would refuse.
    """
    if re.fullmatch(r"\+?[0-9]+", value):
        if int(value) > MAX_BARE_MB:
            raise ValueError(f"a bare MB count above {MAX_BARE_MB} overflows")
        return value
    trimmed = value.strip(RUST_WHITESPACE)
    match = re.fullmatch(r"([0-9.]+)(.*)", trimmed, re.DOTALL)
    if not match:
        raise ValueError("it must start with a number")
    number, unit = match.group(1), match.group(2).strip(RUST_WHITESPACE)
    if not re.fullmatch(r"[0-9]+\.?[0-9]*|\.[0-9]+", number):
        raise ValueError(f"{number!r} is not a number")
    amount = float(number)
    if amount == float("inf") or 0 < amount < sys.float_info.min:
        raise ValueError(f"{number!r} is out of range")
    if not unit:
        raise ValueError("a size without a unit must be a whole number of MB with no spaces")
    if not (unit.isascii() and unit.lower() in SIZE_UNITS):
        raise ValueError(f"{unit!r} is not a unit; use B, KB, MB, GB, TB, KiB, MiB, GiB, or TiB")
    return trimmed


def aged_label(days):
    return f"Artifacts older than {days} days"


def cap_label(size):
    return f"Cargo size cap ({' '.join(re.findall(r'[0-9]+(?:[.][0-9]+)?|[A-Za-z]+', size)) or size})"


# Tool boundaries. Tests replace these in-process.

def schedule_report(settings):
    """The registered schedule, described against the manual `settings`.

    Loaded only for `--status`, so a scheduled run never needs sweep-schedule.py.
    A schedule that cannot be inspected is reported, never fatal to the preview.
    """
    spec = importlib.util.spec_from_file_location(
        "sweep_schedule", os.path.join(os.path.dirname(os.path.abspath(__file__)), "sweep-schedule.py"))
    schedule = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(schedule)
    platform = "macos" if sys.platform == "darwin" else "linux"
    try:
        registrations = schedule.inspect(platform)
    except (OSError, ValueError, schedule.ScheduleError) as error:
        return [(f"Unknown: the schedule could not be inspected: {error}", True, [])]
    return schedule.describe(registrations, schedule.policy_environment(settings))


def building():
    try:
        return subprocess.run(["pgrep", "-x", BUILD_PROCESSES], stdin=subprocess.DEVNULL,
                              stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).returncode == 0
    except OSError:
        return False


def describe_builds():
    """The running build processes and, where /proc tells, the directories Cargo runs in."""
    try:
        listed = subprocess.run(["pgrep", "-l", "-x", BUILD_PROCESSES], stdin=subprocess.DEVNULL,
                                stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True).stdout
    except OSError:
        listed = ""
    processes = [line.split(None, 1) for line in listed.splitlines() if len(line.split(None, 1)) == 2]
    counts = Counter(name for _, name in processes)
    directories = set()
    for pid, name in processes:
        if name.startswith("cargo"):
            try:
                directories.add(os.readlink(f"/proc/{pid}/cwd"))
            except OSError:
                pass
    names = ", ".join(name if count == 1 else f"{name} ({count})" for name, count in sorted(counts.items()))
    return (names or "a build") + (f" in {', '.join(sorted(directories))}" if directories else "")


def wait_for_builds():
    """Block until no build is running, saying what is being waited for.

    Raises OSError when the output is gone. A remote sweep outlives a caller
    that disconnects, and must not start cleaning once nobody is waiting for it.
    """
    if not building():
        return
    print(f"Waiting for build processes to finish: {describe_builds()}. Press Ctrl-C to cancel.", flush=True)
    started = reported = time.monotonic()
    while building():
        time.sleep(WAIT_POLL_SECONDS)
        now = time.monotonic()
        if now - reported >= WAIT_REPORT_SECONDS and building():
            print(f"Still waiting after {int((now - started) // 60)} min: {describe_builds()}.", flush=True)
            reported = now
    print("Build processes finished; sweeping now.", flush=True)


def volume_usage(path):
    """(total, used, available) bytes of the filesystem holding `path`; raises OSError."""
    info = os.statvfs(path)
    block = info.f_frsize
    return info.f_blocks * block, (info.f_blocks - info.f_bfree) * block, info.f_bavail * block


def mount_point(path):
    path = os.path.realpath(path)
    device = os.stat(path).st_dev
    while True:
        parent = os.path.dirname(path)
        if parent == path or os.stat(parent).st_dev != device:
            return path
        path = parent


def apfs_container(path):
    try:
        # diskutil accepts the mount point or its device, not an arbitrary
        # directory within the volume. df resolves a path to that device.
        usage = subprocess.check_output(["/bin/df", "-P", str(path)], stdin=subprocess.DEVNULL,
                                        stderr=subprocess.DEVNULL, text=True)
        device = usage.splitlines()[1].split()[0]
        if not device.startswith("/dev/"):
            return None
        data = subprocess.check_output(["/usr/sbin/diskutil", "info", "-plist", device],
                                       stdin=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        return plistlib.loads(data).get("APFSContainerReference")
    except (OSError, subprocess.CalledProcessError, plistlib.InvalidFileException, ValueError, IndexError):
        return None


def run_cargo_sweep(arguments, cwd, env, echo):
    """Run `cargo sweep`; return (exit code, output lines). Echoed lines reach the log."""
    try:
        child = subprocess.Popen(["cargo", "sweep", *arguments], cwd=cwd, env=env, stdin=subprocess.DEVNULL,
                                 stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace")
    except OSError as error:
        return 127, [f"[ERROR] cannot run cargo sweep: {error}"]
    lines = []
    with child:
        for line in child.stdout:
            line = line.rstrip("\n")
            lines.append(line)
            if echo:
                print(line, flush=True)
    return child.returncode, lines


def remove_paths(paths):
    """`rm -rf` the paths; return (exit code, diagnostics).

    An `rm` that cannot start is reported as exit 127, so the run records the
    failed pass and the passes already applied instead of raising.
    """
    try:
        result = subprocess.run(["rm", "-rf", "--", *paths], env=dict(os.environ, LC_ALL="C"),
                                stdin=subprocess.DEVNULL, capture_output=True, text=True, errors="replace")
    except OSError as error:
        return 127, f"rm: {error}"
    return result.returncode, result.stderr.strip()


def thin_snapshots():
    # APFS local snapshots can pin freed blocks; thinning returns the space.
    if shutil.which("tmutil"):
        subprocess.run(["tmutil", "thinlocalsnapshots", "/", "9999999999"], stdin=subprocess.DEVNULL,
                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def allocated_kib(paths):
    """Allocated KiB of `paths` together, or None when du cannot read them."""
    try:
        result = subprocess.run(["du", "-skc", *paths], stdin=subprocess.DEVNULL, capture_output=True, text=True)
        return int(result.stdout.splitlines()[-1].split()[0]) if result.returncode == 0 else None
    except (OSError, IndexError, ValueError):
        return None


def find_incremental(target):
    """Incremental cache directories under `target`, and whether the search was complete."""
    names = []
    for name in sweep_scope.INCREMENTAL_CACHE_DIRS:
        names += ["-o", "-name", name] if names else ["-name", name]
    try:
        result = subprocess.run(["find", target, "-type", "d", "(", *names, ")", "-prune", "-print0"],
                                stdin=subprocess.DEVNULL, capture_output=True)
    except OSError:
        return [], False
    paths = [os.fsdecode(part) for part in result.stdout.split(b"\0") if part]
    return paths, result.returncode == 0


def fingerprint_dirs(target, onerror=None):
    """Every `.fingerprint` directory below `target`, at any depth.

    This is the search cargo-sweep 0.8 makes (`lookup_all_fingerprint_dirs`):
    the whole tree, symbolic links not followed, so it reaches the profiles of
    another configured target nested under this one (`dest/linked/debug`).
    Unreadable directories are skipped, as cargo-sweep skips them, unless
    `onerror` raises.
    """
    for directory, names, _ in os.walk(target, onerror=onerror):
        if ".fingerprint" in names:
            yield os.path.join(directory, ".fingerprint")


def fingerprint_times(target):
    """(atime_ns, mtime_ns) of every entry in the `.fingerprint` directories cargo-sweep reads under `target`.

    An entry that cannot be listed or stat'ed is left out: cargo-sweep cannot
    open it either, so its time cannot be refreshed.
    """
    times = {}
    for top in fingerprint_dirs(target):
        for directory, names, files in os.walk(top):
            # A directory the walk descends into is recorded on its own turn,
            # after this walk has listed it: listing it can refresh its access
            # time, and putting back a time this snapshot changed is a write
            # the restore would then report as refused.
            unvisited = [name for name in names if os.path.islink(os.path.join(directory, name))]
            for path in (directory, *(os.path.join(directory, name) for name in (*unvisited, *files))):
                try:
                    entry = os.lstat(path)
                except OSError:
                    continue
                times[path] = (entry.st_atime_ns, entry.st_mtime_ns)
    return times


def restore_times(times):
    """Put back access times that changed while the modification time did not.

    Return [(path, error)] for each time that could not be put back; an entry
    that has gone needs none.
    """
    refused = []
    for path, (atime, mtime) in times.items():
        try:
            entry = os.lstat(path)
            # A rewritten fingerprint is a real build's use; keep it.
            if entry.st_mtime_ns == mtime and entry.st_atime_ns != atime:
                os.utime(path, ns=(atime, mtime), follow_symlinks=False)
        except (FileNotFoundError, NotADirectoryError):
            continue
        except OSError as error:
            refused.append((path, error))
    return refused


_LIBC = None


def copy_without_access(source, destination):
    """Copy the file `source` without changing its access time.

    Linux opens it with O_NOATIME, which only its owner (or a process with
    CAP_FOWNER) may do; macOS clones it, which needs the destination on the
    same APFS volume. Raise OSError when neither is possible.
    """
    if hasattr(os, "O_NOATIME"):
        descriptor = os.open(source, os.O_RDONLY | os.O_NOATIME | os.O_NOFOLLOW)
        with os.fdopen(descriptor, "rb") as reader, open(destination, "wb") as writer:
            shutil.copyfileobj(reader, writer)
        return
    if sys.platform == "darwin":
        import ctypes
        global _LIBC
        if _LIBC is None:
            _LIBC = ctypes.CDLL(None, use_errno=True)
        # clonefile(2) with CLONE_NOFOLLOW.
        if _LIBC.clonefile(os.fsencode(source), os.fsencode(destination), 1) != 0:
            code = ctypes.get_errno()
            raise OSError(code, os.strerror(code), source)
        return
    raise OSError(errno.ENOTSUP, "no access-time-preserving read on this platform", source)


# The mirror is cloned, so it must share the target's volume.
_CLONE_MIRROR = not hasattr(os, "O_NOATIME") and sys.platform == "darwin"


def mirror_parent(target):
    """The directory to hold a preview's fingerprint mirror of `target`, or None for the system temporary directory.

    A macOS clone only works within one volume, so when the temporary
    directory is on another device the mirror goes in the highest writable
    directory on the target's own volume, from its mount point down to the
    target's parent; the target itself is never written. Linux copies with
    O_NOATIME, which works across devices.
    """
    if not _CLONE_MIRROR:
        return None
    target = os.path.realpath(target)
    device = os.stat(target).st_dev
    if os.stat(os.path.realpath(tempfile.gettempdir())).st_dev == device:
        return None
    top = mount_point(target)
    ancestors = [os.path.dirname(target)]
    while ancestors[-1] != top and os.path.dirname(ancestors[-1]) != ancestors[-1]:
        ancestors.append(os.path.dirname(ancestors[-1]))
    for candidate in reversed(ancestors):
        if os.access(candidate, os.W_OK | os.X_OK) and os.stat(candidate).st_dev == device:
            return candidate
    return None


def mirror_fingerprints(target, mirror):
    """Copy into `mirror` what cargo-sweep's toolchain pass reads from `target`.

    That pass reads a fingerprint JSON file for every artifact, and a read
    refreshes the access time by which the age pass and the size cap judge
    use, so a preview runs it on this copy instead. Each profile (a directory
    holding `.fingerprint`) keeps its relative path and the names and kinds,
    but not the contents, of the entries the pass may list for removal; only
    the fingerprint JSON files are copied in full. Raise OSError when any part
    cannot be copied, since the estimate would then differ from the run.
    """
    def fail(error):
        raise error

    profiles = [os.path.dirname(top) for top in fingerprint_dirs(target, onerror=fail)]
    for profile in profiles:
        copy = os.path.join(mirror, os.path.relpath(profile, target))
        for part in ("", "build", "deps", "native", ".fingerprint"):
            source = os.path.join(profile, part)
            if part and not os.path.isdir(source):
                continue
            os.makedirs(os.path.join(copy, part), exist_ok=True)
            with os.scandir(source) as listing:
                for entry in listing:
                    destination = os.path.join(copy, part, entry.name)
                    # Kinds as cargo-sweep sees them, following symbolic links.
                    if entry.is_dir():
                        os.makedirs(destination, exist_ok=True)
                    elif entry.is_file():
                        open(destination, "ab").close()
        with os.scandir(os.path.join(profile, ".fingerprint")) as listing:
            units = [entry.path for entry in listing if entry.is_dir()]
        for unit in units:
            with os.scandir(unit) as listing:
                for entry in listing:
                    if entry.name.endswith(".json") and entry.is_file():
                        copy_without_access(entry.path, os.path.join(copy, ".fingerprint",
                                                                     os.path.basename(unit), entry.name))


# Formatting.

def display(size):
    for power, unit in ((3, "GiB"), (2, "MiB"), (1, "KiB")):
        if abs(size) >= 1024**power:
            return f"{size / 1024**power:,.1f} {unit}"
    return f"{size:,.1f} B"


def size_cell(size, width=12, *, estimated=False):
    amount, unit = display(size).split()
    number = ("~" if estimated else "") + amount
    return f"{number:>{width - 4}} {unit:<3}"


def within(path, ancestor):
    path, ancestor = os.path.normpath(path), os.path.normpath(ancestor)
    return path == ancestor or path.startswith(ancestor.rstrip(os.sep) + os.sep)


def cargo_invocation(target, criterion, *, preview):
    """The cargo-sweep arguments, directory, and environment for one pass on one target.

    Never `--recursive`: the manifest directory names the owning project, and
    the child-only CARGO_TARGET_DIR pins it to the approved physical target.
    """
    arguments = (["--dry-run", "--verbose"] if preview else []) + list(criterion)
    arguments.append(os.path.dirname(target.manifest))
    env = {key: value for key, value in os.environ.items() if key not in sweep_scope._GIT_OVERRIDES}
    env.update(CARGO_TARGET_DIR=target.path, RUSTUP_AUTO_INSTALL="0")
    if preview:
        env["CARGO_NET_OFFLINE"] = "true"
    return arguments, target.owner.cwd, env


def read_dry_run(code, lines, target, criterion):
    """(candidate paths, size_to_remove or None, problem or None) from a verbose dry run."""
    header = "[DEBUG] cleaning: "
    suffix = f" with {CRITERION_NAMES[criterion]}"
    candidates, excess, problem, started, finished = set(), None, None, False, False
    for line in lines:
        try:
            if line.startswith(header) and line.endswith(suffix):
                path = json.loads(line[len(header):-len(suffix)])
                if os.path.normpath(path) != target.path:
                    problem = f"cargo-sweep reported {path} instead of the planned target"
                started = True
            elif line.startswith("[DEBUG] Would remove: "):
                path = json.loads(line[len("[DEBUG] Would remove: "):])
                if not within(path, target.path):
                    problem = f"cargo-sweep listed {path} outside the planned target"
                elif started:
                    candidates.add(path)
            elif started and line.startswith("[DEBUG] size_to_remove: "):
                excess = int(line.rsplit(": ", 1)[1])
            elif line.startswith("[ERROR]") or line.startswith("[WARN] Failed to remove:"):
                problem = line
            elif line.startswith("[INFO] Would clean:"):
                finished = True
                if "nothing from" not in line and not candidates:
                    problem = "cargo-sweep reported savings without listing them"
        except (ValueError, TypeError):
            problem = f"unreadable cargo-sweep output: {line}"
    if code != 0:
        problem = problem or f"cargo-sweep exited {code}"
    elif not finished:
        problem = problem or "cargo-sweep left no completion record"
    return candidates, excess, problem


def read_run(code, lines, target):
    """Return the reported artifact bytes (None if unknown) and any cleanup error.

    cargo-sweep 0.8.0 can log a failed removal and still exit zero, so the
    diagnostics and the completion record decide as much as the exit code.
    """
    problem, finished, removed = None, False, None
    for line in lines:
        if line.startswith("[ERROR]") or line.startswith("[WARN] Failed to remove:"):
            problem = problem or line
        elif line.startswith("[INFO] Cleaned "):
            finished = True
            match = re.search(r' from (".*")$', line)
            amount = re.match(r"^\[INFO\] Cleaned (nothing|([0-9]+(?:\.[0-9]+)?) (B|[KMGTPEZY]i?B)) from ", line)
            if amount and amount[1] == "nothing":
                removed = 0
            elif amount:
                unit = amount[3]
                factor = 1024 if "i" in unit else 1000
                removed = round(float(amount[2]) * factor ** "BKMGTPEZY".index(unit[0]))
            try:
                reported = json.loads(match.group(1)) if match else None
            except ValueError:
                reported = None
            if reported is None or os.path.normpath(reported) != target.path:
                problem = problem or f"cargo-sweep reported cleaning {reported or line} instead of the planned target"
    if code != 0:
        problem = problem or f"cargo-sweep exited {code}"
    if not finished:
        problem = problem or "cargo-sweep left no completion record"
    return removed, problem


@dataclass
class Volume:
    label: str
    total: Optional[int]
    used: Optional[int]
    free: Optional[int]


class Allocation:
    """One allocated-size ledger for a whole preview.

    Each directory entry is counted once across targets and passes. A
    multiply linked file frees its blocks only when its last link is selected.
    Entries counted only as a proportional share of a size-cap batch are kept
    in a separate ledger: later passes skip them, but they never complete a
    hard-link count.
    """

    def __init__(self):
        self.volumes: Dict[object, Volume] = {}
        self.devices: Dict[int, object] = {}
        self.selected = set()
        self.estimated = set()
        # Logical bytes of each counted entry by path, so a size cap can find
        # what earlier passes on any target already remove under its target.
        self.removed: Dict[str, int] = {}
        self.links_seen = Counter()
        self.unreadable: List[str] = []
        # APFS containers holding a volume whose capacity could not be read:
        # that volume's cleanup also frees space its container siblings share.
        self.unsized_containers = set()

    def volume(self, path):
        """The capacity pool of `path`; APFS volumes sharing container capacity share one."""
        device = os.stat(path).st_dev
        if device in self.devices:
            return self.devices[device]
        label = mount_point(path)
        try:
            total, used, free = volume_usage(path)
        except OSError:
            total = used = free = None
        pool = device
        if sys.platform == "darwin":
            container = apfs_container(path)
            if container and total is None:
                self.unsized_containers.add(container)
            elif container:
                # Volumes with individual capacity limits keep their own row.
                pool = (container, total)
                label = f"{label} ({container})"
        self.devices[device] = pool
        self.volumes.setdefault(pool, Volume(label, total, used, free))
        return pool

    def _covered(self, path, batch):
        ancestor = path
        while True:
            if ancestor in self.selected or ancestor in self.estimated or ancestor in batch:
                return True
            parent = os.path.dirname(ancestor)
            if parent == ancestor:
                return False
            ancestor = parent

    def scan(self, candidates):
        """Uncounted entries under `candidates`: (roots, entries, complete).

        Each entry is (device, inode, links, logical bytes, allocated bytes, pool, path).
        A subtree an earlier pass already counted is left out even when the
        candidate is its ancestor, so no entry or link is credited twice.
        """
        roots, entries, complete = [], [], True
        batch = set()
        for candidate in sorted({os.path.normpath(path) for path in candidates}, key=len):
            if self._covered(candidate, batch):
                continue
            roots.append(candidate)
            batch.add(candidate)
            pending = [candidate]
            while pending:
                path = pending.pop()
                if path != candidate and (path in self.selected or path in self.estimated):
                    continue
                try:
                    metadata = os.lstat(path)
                    directory = stat.S_ISDIR(metadata.st_mode)
                    if directory:
                        with os.scandir(path) as listing:
                            pending.extend(entry.path for entry in listing)
                    pool = self.devices.get(metadata.st_dev)
                    if pool is None:
                        pool = self.volume(os.path.dirname(path) if stat.S_ISLNK(metadata.st_mode) else path)
                except OSError:
                    complete = False
                    self.unreadable.append(path)
                    continue
                entries.append((metadata.st_dev, metadata.st_ino, 1 if directory else metadata.st_nlink,
                                0 if directory else metadata.st_size, metadata.st_blocks * 512, pool, path))
        return roots, entries, complete

    def commit(self, roots, entries):
        """Count `entries` as removed; return (logical bytes, allocated bytes by pool)."""
        logical, blocks = 0, Counter()
        for device, inode, links, size, allocated, pool, path in entries:
            logical += size
            self.removed[path] = size
            if links > 1:
                self.links_seen[(device, inode)] += 1
                if self.links_seen[(device, inode)] != links:
                    continue
            blocks[pool] += allocated
        self.selected.update(roots)
        return logical, blocks

    def estimate(self, roots, entries, share):
        """Credit `share` of the single-link allocations without confirming them."""
        blocks = Counter()
        for _, _, links, _, allocated, pool, _ in entries:
            if links == 1:
                blocks[pool] += int(allocated * share)
        self.estimated.update(roots)
        return blocks

    def removed_within(self, target):
        """Logical bytes of counted entries physically under `target`, whichever target's pass chose them."""
        return sum(size for path, size in self.removed.items() if within(path, target))


@dataclass
class OrphanCandidate:
    path: str
    resolved: str
    identity: Tuple[int, int]


class OrphanScan:
    """Find stale Cargo output directories that are safe to remove whole.

    A candidate holds a Cargo `CACHEDIR.TAG` at depth 2-3 below a search
    location and nothing at depth 0-3 newer than the age limit. It stays in
    place when it is inside or contains a Git checkout, overlaps a selected or
    registered checkout or an effective configured target in either
    direction, or any of those checks cannot be completed.
    """

    def __init__(self, settings, selection, scope, now=None):
        self.settings = settings
        self.cutoff = (now if now is not None else time.time()) - settings.orphan_days * 86400
        base = selection.roots[0].resolved if selection.roots else os.getcwd()
        self.locations = [os.path.join(base, location) for location in settings.orphan_dirs]
        # (path, reason, uncertain): uncertain entries leave the result incomplete.
        self.left: List[Tuple[str, str, bool]] = []
        self.protected: List[Tuple[str, Optional[Tuple[int, int]]]] = []
        self.unresolved: List[str] = []
        checkouts = [*selection.roots, *selection.protected]
        paths = [path for checkout in checkouts for path in (checkout.resolved, checkout.scope)]
        paths += [target.path for target in scope.targets] + [skip.path for skip in scope.skipped]
        # Explicit roots resolve only their own targets; the other registered
        # checkouts' configured outputs still need protection.
        selected = {root.checkout_identity for root in selection.roots}
        others = [checkout for checkout in selection.protected if checkout.identity not in selected]
        if others:
            extra = sweep_scope.collect_targets(sweep_scope.Selection(
                roots=others, protected=selection.protected, skipped=[], explicit=False))
            paths += [target.path for target in extra.targets] + [skip.path for skip in extra.skipped]
            self.unresolved += [issue.location for issue in extra.issues]
        configured = os.environ.get("CARGO_TARGET_DIR")
        if configured:
            paths += [os.path.join(checkout.cwd, configured) for checkout in checkouts]
        for path in dict.fromkeys(paths):
            try:
                resolved, present = sweep_scope._resolve_existing(path)
                self.protected.append((resolved, sweep_scope._identity(resolved) if present else None))
            except OSError:
                self.unresolved.append(path)

    def candidates(self):
        found, seen_locations, seen = [], set(), set()
        for location in self.locations:
            try:
                resolved = os.fspath(Path(location).resolve(strict=True))
                if not os.path.isdir(resolved):
                    continue
                identity = sweep_scope._identity(resolved)
            except FileNotFoundError:
                continue
            except OSError as error:
                self.left.append((location, f"cannot read the stale-target search location: {error}", True))
                continue
            if identity in seen_locations:
                continue
            seen_locations.add(identity)
            for tag in self._tags(resolved):
                candidate = os.path.dirname(tag)
                try:
                    with open(tag, "rb") as marker:
                        if b"created by cargo" not in marker.read(4096).lower():
                            continue
                    real = os.fspath(Path(candidate).resolve(strict=True))
                    identity = sweep_scope._identity(real)
                except FileNotFoundError:
                    continue
                except OSError as error:
                    self.left.append((candidate, f"cannot confirm it is Cargo output: {error}", True))
                    continue
                if identity not in seen:
                    seen.add(identity)
                    found.append(OrphanCandidate(candidate, real, identity))
        found.sort(key=lambda item: Path(item.resolved).parts)
        eligible = []
        for item in found:
            if any(within(item.resolved, parent.resolved) for parent in eligible):
                continue
            problem, uncertain = self.check(item)
            if problem is None:
                eligible.append(item)
            elif problem:
                self.left.append((item.path, problem, uncertain))
        return eligible

    def _tags(self, location):
        """CACHEDIR.TAG files at depth 2-3, without following symlinks.

        A directory or marker within that depth that cannot be read is kept
        in `left` as uncertain: a stale target behind it cannot be ruled out.
        """
        # /tmp is shared. Never enter another user's scratch directory, even
        # if it is readable or contains a Cargo marker.
        shared = location == os.path.realpath(SHARED_TMP)

        def directories(path):
            try:
                result = []
                with os.scandir(path) as listing:
                    for entry in listing:
                        try:
                            if not entry.is_dir(follow_symlinks=False):
                                continue
                            if shared and entry.stat(follow_symlinks=False).st_uid != os.geteuid():
                                continue
                        except FileNotFoundError:
                            continue
                        result.append(entry.path)
                return sorted(result)
            except FileNotFoundError:
                return []
            except OSError as error:
                self.left.append((path, f"cannot search for stale targets: {error}", True))
                return None

        for first in directories(location) or ():
            children = directories(first)
            if children is None:
                continue
            for directory in (first, *children):
                tag = os.path.join(directory, "CACHEDIR.TAG")
                try:
                    if stat.S_ISREG(os.lstat(tag).st_mode):
                        yield tag
                except (FileNotFoundError, NotADirectoryError):
                    continue
                except OSError as error:
                    self.left.append((directory, f"cannot check for a Cargo marker: {error}", True))

    def check(self, item):
        """(reason, uncertain) for keeping `item`; reason is None when it may be removed.

        An empty reason means the directory is still in use. An uncertain
        reason means a safety check could not be completed.
        """
        if self.unresolved:
            return f"protection for {self.unresolved[0]} could not be resolved", True
        try:
            if sweep_scope._identity(item.resolved) != item.identity:
                return "the directory was replaced during the sweep", True
            if self._fresh(item.resolved):
                return "", False
            for ancestor in (Path(item.resolved), *Path(item.resolved).parents):
                try:
                    os.lstat(ancestor / ".git")
                except (FileNotFoundError, NotADirectoryError):
                    continue
                return f"is inside the Git checkout at {ancestor}", False
            ancestry = self._ancestry(item.resolved)
            for path, identity in self.protected:
                if within(item.resolved, path) or within(path, item.resolved) or (
                        identity is not None and (identity in ancestry or item.identity in self._ancestry(path))):
                    return f"overlaps the protected path {path}", False
            nested = self._nested_checkout(item.resolved)
        except OSError as error:
            return f"cannot confirm it is safe to remove: {error}", True
        if nested:
            return f"contains the Git checkout at {nested}", False
        return None, False

    def _fresh(self, path):
        pending = [(path, 0)]
        while pending:
            current, depth = pending.pop()
            metadata = os.lstat(current)
            if metadata.st_mtime > self.cutoff:
                return True
            if depth < 3 and stat.S_ISDIR(metadata.st_mode):
                with os.scandir(current) as listing:
                    pending.extend((entry.path, depth + 1) for entry in listing)
        return False

    @staticmethod
    def _ancestry(path):
        identities = []
        for candidate in (Path(path), *Path(path).parents):
            try:
                identities.append(sweep_scope._identity(candidate))
            except FileNotFoundError:
                continue
        return identities

    @staticmethod
    def _nested_checkout(path):
        pending = [path]
        while pending:
            with os.scandir(pending.pop()) as listing:
                for entry in listing:
                    if entry.name == ".git":
                        return os.path.dirname(entry.path)
                    if entry.is_dir(follow_symlinks=False):
                        pending.append(entry.path)
        return None


def owned_targets(selection, scope):
    """Present targets grouped by owning root, in selection order."""
    for root in selection.roots:
        yield root, [target for target in scope.targets if target.owner is root and target.present]


class Preview:
    """Estimate every pass without changing anything."""

    def __init__(self, settings, selection, scope):
        self.settings = settings
        self.selection = selection
        self.scope = scope
        self.disk = Allocation()
        self.savings: Dict[str, Counter] = {}
        self.by_target: Dict[str, Counter] = {}
        self.estimated_labels = set()
        self.missing: List[Tuple[str, str]] = []
        # Why a part was not assessed, when `missing`'s label alone does not say.
        self.notes: List[str] = []
        # Scratch directories the preview made but could not remove; they do not affect the estimate.
        self.leftovers: List[str] = []
        self.incomplete_pools = set()
        self.all_incomplete = bool(scope.issues)
        self.orphans: List[Tuple[str, int]] = []
        self.left: List[Tuple[str, str, bool]] = []
        self.lost: Dict[sweep_scope.Identity, sweep_scope.Issue] = {}
        for root in selection.roots:
            self.pool(root.resolved)
        # Each target's pool as discovered, so a target moved or removed during
        # its passes still marks, and caps, the pool its cleanup would free.
        self.target_pools = {target.path: self.pool(target.path)
                             for _, targets in owned_targets(selection, scope) for target in targets}

    def confirm_checkouts(self):
        for root in self.selection.roots:
            if root.identity in self.lost:
                continue
            problem = sweep_scope.revalidate_checkout(root)
            if problem is not None:
                self.lost[root.identity] = problem
                self.missing.append((root.path, problem.detail))
                self.all_incomplete = True

    def pool(self, path):
        try:
            return self.disk.volume(path)
        except OSError:
            # The volume of unassessed cleanup is unknown: any projection may be affected.
            self.all_incomplete = True
            return None

    def uncertain(self, pool):
        """Whether `pool`'s projection may miss cleanup: it reads Incomplete and takes the pressure cap.

        `None` is a pool that could not be identified.
        """
        volume = self.disk.volumes.get(pool)
        return (self.all_incomplete or pool in self.incomplete_pools or volume is None or volume.free is None
                or (isinstance(pool, tuple) and pool[0] in self.disk.unsized_containers))

    def unassessed(self, target, label):
        self.missing.append((target.path, label))
        pool = self.target_pools[target.path]
        if pool is not None:
            self.incomplete_pools.add(pool)

    def record(self, target, label, blocks):
        self.savings.setdefault(label, Counter()).update(blocks)
        self.by_target.setdefault(target.path, Counter()).update(blocks)

    def incremental(self, target):
        self.savings.setdefault(INCREMENTAL, Counter())
        paths, complete = find_incremental(target.path)
        roots, entries, readable = self.disk.scan(paths)
        if not (complete and readable):
            self.unassessed(target, INCREMENTAL)
        if sum(entry[4] for entry in entries) > self.settings.incremental_max_gib * GIB:
            _, blocks = self.disk.commit(roots, entries)
            self.record(target, INCREMENTAL, blocks)

    def cargo(self, target, label, criterion, mirror=None):
        """Estimate one cargo-sweep pass; `mirror` is a copy of the target for it to read instead."""
        self.savings.setdefault(label, Counter())
        arguments, cwd, env = cargo_invocation(target, criterion, preview=True)
        if mirror is not None:
            env["CARGO_TARGET_DIR"] = mirror
        code, lines = run_cargo_sweep(arguments, cwd, env, False)
        read = target if mirror is None else replace(target, path=mirror)
        candidates, excess, problem = read_dry_run(code, lines, read, criterion[0])
        if problem:
            self.unassessed(target, label)
            return
        if mirror is not None:
            candidates = {os.path.join(target.path, os.path.relpath(path, mirror)) for path in candidates}
        roots, entries, readable = self.disk.scan(candidates)
        if not readable:
            self.unassessed(target, label)
        new = sum(entry[3] for entry in entries)
        if criterion[0] == "--maxsize" and excess is not None:
            # Cargo sized the cap against the unchanged tree, so only the
            # overage that earlier passes did not already cover remains. Those
            # passes include another target's, nested inside this one or
            # enclosing it, that chose entries under this target.
            remaining = max(0, excess - self.disk.removed_within(target.path))
            if remaining < new:
                self.estimated_labels.add(label)
                self.record(target, label, self.disk.estimate(roots, entries, remaining / new))
                return
        _, blocks = self.disk.commit(roots, entries)
        self.record(target, label, blocks)

    def toolchain(self, target):
        self.savings.setdefault(INSTALLED, Counter())
        try:
            parent = mirror_parent(target.path)
        except OSError:
            parent = None
        try:
            scratch = tempfile.mkdtemp(prefix=".sweep-preview-", dir=parent)
        except OSError as error:
            where = parent or "the system temporary directory"
            self.notes.append(f"{target.path}: the toolchain estimate's scratch copy of its fingerprints could not "
                              f"be created in {where}: {error}")
            self.unassessed(target, INSTALLED)
            return
        try:
            mirror = os.path.realpath(scratch)
            try:
                mirror_fingerprints(target.path, mirror)
            except OSError:
                self.unassessed(target, INSTALLED)
                return
            self.cargo(target, INSTALLED, ["--installed"], mirror)
        finally:
            try:
                shutil.rmtree(scratch)
            except OSError as error:
                # The estimate, if any, stands: the copy only fed it.
                self.leftovers.append(f"{scratch}: the scratch copy of {target.path}'s fingerprints could not be "
                                      f"removed: {error}")

    def choose_cap(self, target):
        pool = self.target_pools[target.path]
        if self.uncertain(pool):
            if pool is not None:
                self.incomplete_pools.add(pool)
            return self.settings.max_size
        volume = self.disk.volumes[pool]
        projected = volume.free + sum(items[pool] for items in self.savings.values())
        roomy = projected >= self.settings.min_free_gib * GIB
        return self.settings.hard_max_size if roomy else self.settings.max_size

    def stale_targets(self, scan):
        self.savings.setdefault(ORPHANS, Counter())
        if self.scope.issues:
            self.missing.append(("checkout scope", ORPHANS))
            return
        for location in scan.locations:
            if os.path.isdir(location):
                self.pool(location)
        for item in scan.candidates():
            roots, entries, readable = self.disk.scan([item.resolved])
            if not readable:
                self.missing.append((item.path, ORPHANS))
                self.all_incomplete = True
            _, blocks = self.disk.commit(roots, entries)
            self.savings[ORPHANS].update(blocks)
            self.orphans.append((item.path, sum(blocks.values())))
        self.left = scan.left
        for path, _, uncertain in scan.left:
            if uncertain:
                self.missing.append((path, ORPHANS))
                self.all_incomplete = True

    @property
    def complete(self):
        return not (self.all_incomplete or self.missing or self.incomplete_pools or self.disk.unreadable
                    or any(volume.free is None for volume in self.disk.volumes.values()))


def drive(engine, settings, selection, scope):
    """Apply the passes in the one order preview and execution share.

    Every selected checkout is confirmed before and after the passes,
    whether or not it owns a present target: one lost after discovery is
    named and leaves the result incomplete, while the targets it shares
    with a surviving owner are still processed.
    """
    engine.confirm_checkouts()
    for _, targets in owned_targets(selection, scope):
        for target in targets:
            engine.incremental(target)
            # cargo-sweep's toolchain pass reads every fingerprint, even as a
            # dry run, refreshing the access times from which its age and
            # size passes judge use, so age goes first. A preview reads a copy
            # and a run puts the times back, so the cap and the next preview
            # or run still see real use.
            engine.cargo(target, aged_label(settings.time_days), ["--time", str(settings.time_days)])
            engine.toolchain(target)
        for target in targets:
            cap = engine.choose_cap(target)
            engine.cargo(target, cap_label(cap), ["--maxsize", cap])
    engine.stale_targets(OrphanScan(settings, selection, scope))
    engine.confirm_checkouts()


class Run:
    """Apply the passes, logging each one and the observed free-space change."""

    def __init__(self, settings, selection, scope, manual=False):
        self.settings = settings
        self.selection = selection
        self.scope = scope
        self.applied: List[Tuple[str, str, str]] = []
        self.issues: List[sweep_scope.Issue] = list(scope.issues)
        self.dropped = set()
        self.lost = {}
        self.manual = manual
        self.disk = Allocation()
        self.points = {}
        self.removed = Counter()
        self.by_target = Counter()
        self.unknown = set()
        self.orphans = []
        self.left = []
        self.baselines: Dict[int, List] = {}

    def log(self, message):
        if not self.manual:
            print(message, flush=True)

    def guard(self):
        if building():
            raise Deferred()

    def baseline(self, path):
        try:
            if self.manual:
                pool = self.disk.volume(path)
                if pool not in self.points:
                    self.points[pool] = mount_point(path)
                return
            device = os.stat(path).st_dev
            if device in self.baselines:
                return
            point = mount_point(path)
        except OSError as error:
            self.issues.append(sweep_scope.Issue(path, "volume-unreadable", f"cannot locate its volume: {error}"))
            return
        try:
            free = volume_usage(point)[2]
        except OSError:
            free = None
        self.baselines[device] = [point, free]

    def report_volumes(self):
        for point, before in self.baselines.values():
            try:
                after = volume_usage(point)[2]
            except OSError:
                after = None
            if before is None or after is None:
                self.issues.append(sweep_scope.Issue(point, "volume-unreadable", "free space could not be read"))
                print(f"[volume] {point}: free space could not be read; the observed change is unknown")
            else:
                change = after - before
                print(f"[volume] {point}: {display(before)} free before, {display(after)} after "
                      f"(observed change {'+' if change >= 0 else '-'}{display(abs(change))})")

    def confirm(self, checkout):
        """Report `checkout` once if it is no longer what discovery recorded."""
        if checkout.identity in self.lost:
            return
        problem = sweep_scope.revalidate_checkout(checkout)
        if problem is not None:
            self.lost[checkout.identity] = problem
            self.issues.append(problem)
            self.log(f"[checkout] {problem}")

    def confirm_checkouts(self):
        for root in self.selection.roots:
            self.confirm(root)

    def ready(self, target):
        """Revalidate `target` before a destructive pass; a changed target is left alone.

        A lost user other than the owner is reported, but the owner's passes go on.
        """
        if target.path in self.dropped:
            return False
        problem = sweep_scope.revalidate(target)
        if problem is not None:
            self.dropped.add(target.path)
            self.lost[target.owner.identity] = problem
            self.issues.append(problem)
            self.log(f"[skip] {target.path}: {problem.detail}; left in place")
            return False
        for user in target.users[1:]:
            self.confirm(user)
        return True

    def done(self, target, label, size):
        self.applied.append((target.owner.path, target.path, label))
        if size is None:
            self.unknown.update((target.path, label))
        else:
            self.removed[label] += size
            self.by_target[target.path] += size

    def remove_tree(self, paths, label, location, recheck=None):
        diagnostics = ""
        for attempt in (1, 2):
            self.guard()
            if recheck is not None and not recheck():
                return False
            code, diagnostics = remove_paths(paths)
            if code == 0:
                return True
            lines = [line for line in diagnostics.splitlines() if line]
            if not lines or any(not line.endswith(": Directory not empty") for line in lines):
                print(diagnostics, file=sys.stderr, flush=True)
                raise Failed(label, location, f"rm exited {code}")
            self.guard()
            if attempt == 1:
                print("A cleanup directory changed during removal. Retrying once.", file=sys.stderr, flush=True)
        print(diagnostics, file=sys.stderr, flush=True)
        raise Failed(label, location, "the directory kept changing during removal")

    # Incremental caches are capped by size because the --time pass
    # structurally cannot reach them: every build re-touches the incremental
    # directory of each crate it compiles, so these artifacts are perpetually
    # fresh no matter how stale the work behind them is. Removing them costs a
    # single non-incremental rebuild of the workspace crates; dependency
    # artifacts under deps/ are untouched. cargo-sweep does not cover this.
    def incremental(self, target):
        if not self.ready(target):
            return
        removed = 0
        paths, complete = find_incremental(target.path)
        if paths:
            size_kib = allocated_kib(paths)
            if size_kib is None:
                self.issues.append(sweep_scope.Issue(target.path, "incremental-unreadable",
                                                     "cannot measure the incremental caches"))
                return
            cap_kib = self.settings.incremental_max_gib * 1024 * 1024
            if size_kib > cap_kib:
                self.log(f"[incremental] {size_kib / 1048576:.1f} GiB > {cap_kib / 1048576:.1f} GiB combined cap "
                         f"-- removing incremental caches under {target.path}")
                self.baseline(target.path)
                if not self.remove_tree(paths, INCREMENTAL, target.path, lambda: self.ready(target)):
                    return
                removed = size_kib * 1024
        if not complete:
            # The caches found were measured and handled, but any behind an
            # unreadable directory were not, so the pass is not applied.
            detail = "not every directory could be searched for incremental caches"
            self.log(f"[incremental] {target.path}: {detail}")
            self.issues.append(sweep_scope.Issue(target.path, "incremental-unassessed", detail))
            return
        self.done(target, INCREMENTAL, removed)

    def cargo(self, target, label, criterion):
        self.guard()
        if not self.ready(target):
            return
        self.baseline(target.path)
        self.log(f"[{label}] {target.path}")
        arguments, cwd, env = cargo_invocation(target, criterion, preview=False)
        code, lines = run_cargo_sweep(arguments, cwd, env, not self.manual)
        removed, problem = read_run(code, lines, target)
        if self.manual:
            for line in lines:
                if problem or line.startswith("[WARN]"):
                    print(line, file=sys.stderr, flush=True)
        if problem:
            raise Failed(label, target.path, problem)
        self.done(target, label, removed)

    def toolchain(self, target):
        # The pass's reads refresh fingerprint access times; put them back so
        # the cap orders by real use. A cap over times that could not be put
        # back would evict recently used artifacts before the old ones.
        times = fingerprint_times(target.path)
        try:
            self.cargo(target, INSTALLED, ["--installed"])
        finally:
            refused = restore_times(times)
            if refused:
                path, error = refused[0]
                detail = (f"{len(refused)} fingerprint access time{'s' if len(refused) > 1 else ''} refreshed by "
                          f"the toolchain pass could not be put back (first {path}: {error.strerror or error}); "
                          f"the size cap was skipped, and the next age pass will see those artifacts as recently used")
                self.dropped.add(target.path)
                self.issues.append(sweep_scope.Issue(target.path, "fingerprint-times-unrestored", detail))
                self.log(f"[{INSTALLED}] {target.path}: {detail}")

    def choose_cap(self, target):
        # Bound target growth even on roomy volumes; reserve the tighter cap
        # for disk pressure because eviction can discard reusable dependencies.
        floor = self.settings.min_free_gib * GIB
        if target.path in self.dropped:
            return self.settings.max_size
        try:
            free = volume_usage(target.path)[2]
        except OSError:
            self.log(f"[capacity] {target.path}: free space unavailable -- applying maxsize backstop")
            return self.settings.max_size
        if free >= floor:
            self.log(f"[capacity] {display(free)} free >= {display(floor)} floor at {target.path} "
                     f"-- applying unconditional cap")
            return self.settings.hard_max_size
        self.log(f"[capacity] {display(free)} free < {display(floor)} floor at {target.path} "
                 f"-- applying maxsize backstop")
        return self.settings.max_size

    def stale_targets(self, scan):
        if self.scope.issues:
            # An unassessed checkout may configure a target the scan cannot protect.
            self.log("[orphan] stale external targets not assessed because the checkout scope is incomplete")
            return
        if self.manual:
            for location in scan.locations:
                if os.path.isdir(location):
                    self.baseline(location)
        self.removed[ORPHANS] = 0
        for item in scan.candidates():
            size_kib = allocated_kib([item.resolved])
            size = "size unknown" if size_kib is None else f"{size_kib / 1048576:.1f} GiB"
            self.log(f"[orphan] {size} untouched >{self.settings.orphan_days} days "
                     f"-- removing {item.path}")
            self.baseline(item.resolved)

            def recheck(item=item):
                problem, uncertain = scan.check(item)
                if problem is not None:
                    self.left.append((item.path, problem or "it is in use again", uncertain))
                    self.log(f"[orphan] {item.path} left in place: {problem or 'it is in use again'}")
                    if uncertain:
                        self.issues.append(sweep_scope.Issue(item.path, "orphan-unassessed", problem))
                return problem is None

            if self.remove_tree([item.resolved], ORPHANS, item.path, recheck):
                self.applied.append(("", item.path, ORPHANS))
                size = None if size_kib is None else size_kib * 1024
                self.orphans.append((item.path, size))
                if size is None:
                    self.unknown.add(ORPHANS)
                else:
                    self.removed[ORPHANS] += size
        self.left.extend(scan.left)
        for path, reason, uncertain in scan.left:
            self.log(f"[orphan] {path} left in place: {reason}")
            if uncertain:
                self.issues.append(sweep_scope.Issue(path, "orphan-unassessed", reason))

    def print_unassessed(self, heading):
        """List the unassessed parts under `heading`; return whether there were any."""
        if self.issues:
            print(heading)
            for issue in self.issues:
                print(f"  {issue}")
        return bool(self.issues)

    def print_applied(self):
        if not self.applied:
            print("No passes were applied.")
            return
        print("Passes applied:")
        for owner, target, label in self.applied:
            print(f"  {label}: {target}" + (f" (checkout {owner})" if owner else ""))


def describe_checkout(root):
    traits = [root.origin] + [name for name, value in (("locked", root.locked), ("detached", root.detached))
                              if value]
    return f"{root.path} ({', '.join(traits)})"


def print_scope(selection, scope, out=print):
    for skip in selection.skipped:
        out(f"Skipped worktree {skip.path}: {skip.reason}{f' ({skip.detail})' if skip.detail else ''}")
    for skip in scope.skipped:
        out(f"Skipped target {skip.path}: {skip.detail} (used by {', '.join(skip.users)})")
    for issue in scope.issues:
        out(f"Not assessed: {issue}")


class OutputGuard:
    """A stand-in for stdout or stderr that a failed write cannot interrupt.

    The first write error is kept in `failure` and later output is dropped, so
    an output that fills up or closes mid-run loses the report, never the
    remaining cleanup.
    """

    def __init__(self, stream):
        self.stream, self.failure = stream, None

    def write(self, text):
        if self.failure is None:
            try:
                self.stream.write(text)
            except OSError as error:
                self.failure = error
        return len(text)

    def flush(self):
        if self.failure is None:
            try:
                self.stream.flush()
            except OSError as error:
                self.failure = error

    def __getattr__(self, name):
        return getattr(self.stream, name)


def execute_guarded(settings, selection, scope, install_tools, wait=False):
    """`execute` with its output guarded; a lost report turns a successful exit or a pause into 1."""
    saved = sys.stdout, sys.stderr
    sys.stdout, sys.stderr = guards = OutputGuard(saved[0]), OutputGuard(saved[1])
    try:
        code = execute(settings, selection, scope, install_tools, wait)
        for guard in guards:
            guard.flush()
    finally:
        sys.stdout, sys.stderr = saved
    lost = [guard for guard in guards if guard.failure is not None]
    if not lost:
        return code
    for guard in lost:
        # Whatever the failed stream still buffers would fail again at exit.
        try:
            null = os.open(os.devnull, os.O_WRONLY)
            try:
                os.dup2(null, guard.stream.fileno())
            finally:
                os.close(null)
        except (OSError, ValueError, io.UnsupportedOperation):
            pass
    failure = lost[0].failure
    try:
        print(f"sweep: output unavailable: {failure.strerror or failure}", file=sys.stderr, flush=True)
    except OSError:
        pass
    return code or 1


def execute(settings, selection, scope, install_tools, wait=False):
    """Run the passes and return the exit code, or None when `wait` is set and a build interrupted them."""
    run = Run(settings, selection, scope, manual=wait)
    if wait:
        for root in selection.roots:
            run.baseline(root.resolved)
        for target in scope.targets:
            if target.present:
                run.baseline(target.path)
    else:
        print(f"Sweeping {len(selection.roots)} checkout(s):")
        for root in selection.roots:
            print(f"  {describe_checkout(root)}")
        print_scope(selection, scope)
    stopped = None
    try:
        run.guard()
        if install_tools:
            helper = os.path.join(os.path.dirname(os.path.abspath(__file__)), "ensure-cargo-sweep.sh")
            if subprocess.run(["bash", helper], stdin=subprocess.DEVNULL).returncode != 0:
                raise Unavailable()
        if not wait:
            census(scope)
        drive(run, settings, selection, scope)
        run.guard()
        thin_snapshots()
    except (Deferred, Failed, Unavailable) as stop:
        stopped = stop
    finally:
        # Every way out of a discovered plan confirms the whole selection
        # before any result is reported, so a checkout lost before an early
        # deferral or failure is still named and leaves the run incomplete.
        run.confirm_checkouts()
    if wait:
        draw_run(run, stopped)
        if isinstance(stopped, Deferred):
            return None
        return int(bool(stopped or run.issues))
    if isinstance(stopped, Unavailable):
        print("sweep: cargo-sweep could not be installed", file=sys.stderr)
        run.print_unassessed("These parts were left unassessed:")
        return 1
    if stopped is not None:
        if isinstance(stopped, Deferred):
            print("Sweep deferred because build processes are active.")
        else:
            print(f"Sweep failed during {stopped.label} on {stopped.location}: {stopped.detail}. "
                  f"That pass may be partially applied; no further cleanup ran.")
        run.print_applied()
        run.report_volumes()
        # A build deferral is a successful exit only when nothing was left unassessed.
        unassessed = run.print_unassessed("These parts were left unassessed:")
        return 1 if unassessed or isinstance(stopped, Failed) else 0
    run.report_volumes()
    run.print_applied()
    if run.print_unassessed("Sweep finished, but these parts were left unassessed:"):
        return 1
    print("Sweep complete.")
    return 0


def census(scope):
    sizes = []
    for target in scope.targets:
        if target.present:
            size = allocated_kib([target.path])
            if size is None:
                print(f"[census] {target.path}: size could not be read", flush=True)
            else:
                sizes.append((size, target.path))
    for size, path in sorted(sizes, reverse=True)[:10]:
        print(f"[census] {size / 1048576:8.1f} GiB  {path}", flush=True)


def render_mode():
    mode = os.environ.get("SWEEP_STATUS_RENDER")
    if mode is None and sys.stdout.isatty() and os.environ.get("TERM", "dumb") != "dumb":
        mode = "bold" if os.environ.get("NO_COLOR") else "color"
    return mode or "plain"


def report_style(mode):
    def style(text, code):
        if mode == "bold":
            code = "1" if code.split(";")[0] == "1" else ""
        return f"\033[{code}m{text}\033[0m" if mode != "plain" and code else text

    def heading(text):
        return style(f"{text}:", "1;36")

    return style, heading


def draw_scope(report, title, amount_for, style, heading):
    selection, scope = report.selection, report.scope
    print(f"{heading(title)} {style(socket.gethostname(), '1')}")
    print(f"\n{heading('Checkouts')}")
    for root in selection.roots:
        lost = report.lost.get(root.identity)
        print(f"  {describe_checkout(root)}" + (style(f": {lost.detail}", "33") if lost else ""))
    for skip in selection.skipped:
        print(f"  {style('Skipped', '33')} {skip.path}: {skip.reason}{f' ({skip.detail})' if skip.detail else ''}")

    print(f"\n{heading('Targets')}")
    for target in scope.targets:
        amount = amount_for(target) if target.present else "absent"
        print(f"  {target.path}  {amount}")
        users = ", ".join(user.path + (f" ({report.lost[user.identity].code.rsplit('-', 1)[1]})"
                                       if user.identity in report.lost else "") for user in target.users)
        print(style(f"    used by {users}", "2"))
    for skip in scope.skipped:
        print(f"  {style('Skipped', '33')} {skip.path}: {skip.detail} (used by {', '.join(skip.users)})")
    if not scope.targets and not scope.skipped:
        print("  None")


def draw_orphans(report, style, heading, *, estimated):
    if report.orphans or report.left:
        print(f"\n{heading(ORPHANS)}")
        for path, size in report.orphans:
            amount = size_cell(size, estimated=estimated).strip() if size is not None else "unknown"
            print(f"  {path}  {amount}")
        for path, reason, _ in report.left:
            print(f"  {style('Kept', '33')} {path}: {reason}")


def draw_run(run, stopped):
    style, heading = report_style(render_mode())
    counts = Counter(path for _, path, _ in run.applied)
    passes_per_target = 1 + len(CRITERION_NAMES)  # Incremental cleanup plus each Cargo criterion.
    failed = stopped.location if isinstance(stopped, Failed) else None

    def amount_for(target):
        path = target.path
        if path == failed:
            return style("failed", "1;33")
        if path in run.dropped or counts[path] < passes_per_target:
            return style("incomplete" if counts[path] or path in run.dropped else "not run", "33")
        return "unknown" if path in run.unknown else size_cell(run.by_target[path]).strip()

    draw_scope(run, "Sweep results", amount_for, style, heading)
    print(f"\n{heading('Disk space')}")
    print(style(f"  {'Volume':<20} {'Total':>12} {'Free before':>12} {'Free after':>12} {'Change':>14}", "1"))
    net = 0
    for pool, point in run.points.items():
        volume = run.disk.volumes[pool]
        try:
            after = volume_usage(point)[2]
        except OSError:
            after = None
        before = volume.free
        if before is None or after is None:
            run.issues.append(sweep_scope.Issue(point, "volume-unreadable", "free space could not be read"))
            net = None
            change = style("unknown".rjust(14), "33")
        else:
            delta = after - before
            if net is not None:
                net += delta
            sign = "+" if delta > 0 else ""
            change = style((sign + display(delta)).rjust(14), "1;32" if delta >= 0 else "33")
        cells = " ".join(size_cell(n) if n is not None else "unknown".rjust(12) for n in (volume.total, before, after))
        print(f"  {volume.label:<20} {cells} {change}")

    if run.points and net is not None and not any(issue.code == "volume-unreadable" for issue in run.issues):
        signed = ("+" if net > 0 else "") + display(net)
        print(f"  {style('Net space change'.ljust(59), '1')} {style(signed.rjust(14), '1;32' if net >= 0 else '33')}")

    print(f"\n{heading('Artifacts removed')}")
    positive = {label: size for label, size in run.removed.items() if size and label not in run.unknown}
    for label, size in positive.items():
        print(f"  {label:<36} {size_cell(size).rstrip()}")
    if not positive:
        print("  None recorded")
    print(f"\n{heading('No artifacts removed')}")
    print("\n".join(f"  {label}" for label, size in run.removed.items()
                    if not size and label not in run.unknown) or "  None")
    draw_orphans(run, style, heading, estimated=False)
    if run.unknown:
        print(style("Some removal sizes were unavailable.", "33"))
    if run.issues:
        run.print_unassessed("\n" + heading("Not assessed"))
    print()
    print(style("Disk changes include other activity and can differ from reported artifact sizes.", "2"))
    if isinstance(stopped, Deferred):
        print(style("Sweep paused because a build started.", "1;33"))
    elif isinstance(stopped, Failed):
        print(style(f"Sweep failed during {stopped.label} on {failed}: {stopped.detail}. "
                    "That pass may be partially applied; no further cleanup ran.", "1;33"))
    elif isinstance(stopped, Unavailable):
        print("sweep: cargo-sweep could not be installed", file=sys.stderr)
    elif run.issues:
        print(style("Sweep incomplete.", "1;33"))
    else:
        print(style("Sweep complete.", "1;32"))


def draw(preview, schedule=None, *, mode="plain"):
    style, heading = report_style(mode)
    scope, disk = preview.scope, preview.disk
    unassessed = {path for path, _ in preview.missing}

    def amount_for(target):
        if target.path in unassessed:
            return style("incomplete", "33")
        return size_cell(sum(preview.by_target.get(target.path, Counter()).values()), estimated=True).strip()

    draw_scope(preview, "Sweep preview", amount_for, style, heading)
    print(f"\n{heading('Disk space')}")
    print(style(f"  {'Volume':<20} {'Total':>12} {'Used':>12} {'Free now':>12} {'Free after':>14}", "1"))
    totals = Counter()
    for buckets in preview.savings.values():
        for pool, value in buckets.items():
            used = disk.volumes[pool].used or 0
            buckets[pool] = max(0, min(value, used - totals[pool]))
        totals.update(buckets)
    for pool, volume in disk.volumes.items():
        if volume.free is None:
            cells = " ".join("unknown".rjust(12) for _ in range(3))
        else:
            cells = " ".join(size_cell(size) for size in (volume.total, volume.used, volume.free))
        if preview.uncertain(pool):
            after = style("Incomplete".rjust(14), "33")
        else:
            after = style(size_cell(volume.free + totals[pool], 14, estimated=True).rstrip(), "1;32")
        print(f"  {volume.label:<20} {cells} {after}")

    print(f"\n{heading('Expected to reclaim')}")
    positive = {label: sum(items.values()) for label, items in preview.savings.items() if sum(items.values())}
    checkout_labels = [label for label in positive if label != ORPHANS]
    for label in checkout_labels:
        note = " (estimated share)" if label in preview.estimated_labels else ""
        print(f"  {(label + note):<36} {size_cell(positive[label], estimated=True).rstrip()}")
    if ORPHANS in positive:
        print(f"  {ORPHANS:<36} {size_cell(positive[ORPHANS], estimated=True).rstrip()}")
    if positive:
        total = size_cell(sum(positive.values()), estimated=True).rstrip()
        print(f"  {style('Estimated reclaim'.ljust(36), '1')} {style(total, '1;32')}")
    else:
        print("  None")

    missing_labels = {label for _, label in preview.missing}
    print(f"\n{heading('No savings expected')}")
    zero = [label for label in preview.savings if label not in positive and label not in missing_labels]
    print("\n".join(f"  {label}" for label in zero) or "  None")

    draw_orphans(preview, style, heading, estimated=True)

    if preview.leftovers:
        print(f"\n{heading('Scratch not removed')}")
        print("\n".join(f"  {style(line, '33')}" for line in preview.leftovers))

    if not preview.complete:
        print(f"\n{heading('Not assessed')}")
        for issue in (*scope.issues, *preview.lost.values()):
            print(f"  {issue}")
        for note in preview.notes:
            print(f"  {note}")
        for path in preview.disk.unreadable[:10]:
            print(f"  {path}: could not be read")
        for volume in disk.volumes.values():
            if volume.free is None:
                print(f"  {volume.label}: free space could not be read")
        names = ", ".join(f"{path} ({label})" for path, label in preview.missing)
        print(f"{style('Estimate incomplete', '1;33')}{f' for {names}' if names else ''}.")

    # `schedule` is sweep-schedule.describe's [(headline, warn, details)].
    for index, (headline, warn, details) in enumerate(schedule or ()):
        state, *parts = headline.split(" | ")
        line = style(state, "33" if warn else "32") + "".join(f" {style('|', '2')} {part}" for part in parts)
        print(f"\n{heading('Schedule')} {line}" if index == 0 else f"  {line}")
        for detail in details:
            print(f"    {style(detail, '33')}" if detail.startswith("Cannot start") else f"    {detail}")
    print(style("Shared blocks and snapshots can reduce actual savings.", "2"))


def parse_arguments(argv):
    options = {"dry_run": False, "status": False, "install_tools": False, "wait": False}
    roots = []
    arguments = iter(argv)
    for argument in arguments:
        if roots or argument == "--":
            roots.extend([] if argument == "--" else [argument])
            roots.extend(arguments)
            break
        if argument == "--dry-run":
            options["dry_run"] = True
        elif argument == "--status":
            options["dry_run"] = options["status"] = True
        elif argument == "--install-tools":
            options["install_tools"] = True
        elif argument == "--wait":
            options["wait"] = True
        elif argument.startswith("-"):
            raise UsageError(f"unknown option: {argument}")
        else:
            roots.append(argument)
    return options, roots


def main(argv=None):
    try:
        options, roots = parse_arguments(sys.argv[1:] if argv is None else argv)
        settings = load_settings(os.environ)
    except UsageError as error:
        print(f"sweep: {error}", file=sys.stderr)
        print("usage: sweep.sh [--dry-run] [ROOT ...]", file=sys.stderr)
        return 2
    try:
        launch_dir = os.getcwd()
    except OSError as error:
        print(f"sweep: cannot read the launch directory: {error}", file=sys.stderr)
        return 1
    wait = options["wait"] and not options["dry_run"]
    while True:
        if wait:
            try:
                wait_for_builds()
            except KeyboardInterrupt:
                print("\nSweep cancelled while waiting for build processes.", file=sys.stderr)
                return 130
            except OSError:
                return 1
        # A build can register a new worktree inside a previously eligible target.
        try:
            selection = sweep_scope.select_roots(roots, launch_dir)
            scope = sweep_scope.collect_targets(selection)
        except sweep_scope.ScopeError as error:
            print(f"sweep: {error.location}: {error.detail}", file=sys.stderr)
            return 1
        if options["dry_run"]:
            break
        code = execute_guarded(settings, selection, scope, options["install_tools"], wait)
        if code is not None:
            return code

    preview = Preview(settings, selection, scope)
    drive(preview, settings, selection, scope)
    schedule = schedule_report(settings) if options["status"] else None
    draw(preview, schedule, mode=render_mode())
    return 0 if preview.complete else 1


if __name__ == "__main__":
    sys.exit(main())
