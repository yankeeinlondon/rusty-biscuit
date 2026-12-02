"""Preview or apply the Unix Cargo sweep policy over the selected checkouts.

`sweep.sh` launches this engine. Preview and execution select the same
checkouts and targets through `sweep_scope`, visit them in the same order, and
choose the same passes for each physical target:

1. incremental caches over SWEEP_INCREMENTAL_MAX_GIB combined (default 15)
2. artifacts from toolchains that are no longer installed
3. artifacts untouched for SWEEP_TIME_DAYS (default 14)
4. a size cap: SWEEP_HARD_MAX_SIZE (default 200GB) while the target's volume
   has SWEEP_MIN_FREE_GIB (default 100) free, else SWEEP_MAX_SIZE (120GB)

Passes 1-3 finish for every target a checkout owns before any of its caps.
One stale-target pass then removes aged Cargo output directories under
SWEEP_ORPHAN_DIRS that no checkout, configured target, or Git checkout
overlaps.

Usage: sweep-report.py [--dry-run] [ROOT ...]
Internal: --status (preview plus the registered schedule, read through
sweep-schedule.py), --install-tools (execution installs cargo-sweep after the
build check).

Design: fixes/2026-11-01-fix-broken-sweep/spec.md (see "Required behavior").
Python 3.9 and the standard library only: the macOS build host runs 3.9.
"""
# sweep-schedule-contract: 1

from collections import Counter
from dataclasses import dataclass
import importlib.util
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
import time
from typing import Dict, List, Optional, Tuple

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import sweep_scope  # noqa: E402

GIB = 1024**3
BUILD_PROCESSES = "cargo|rustc|clippy-driver|cargo-nextest"
INCREMENTAL = "Incremental caches"
INSTALLED = "Artifacts from removed toolchains"
ORPHANS = "Stale external targets"
CRITERION_NAMES = {
    "--time": "remove_older_than",
    "--installed": "remove_not_built_with",
    "--maxsize": "remove_older_until_fits",
}
SIZE_PATTERN = re.compile(r"[0-9]+(?:\.[0-9]+)?\s*[A-Za-z]*")


class UsageError(Exception):
    pass


class Deferred(Exception):
    """A build is running; stop before the next mutation."""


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

    def integer(name, default):
        value = text(name, str(default))
        if not re.fullmatch(r"[0-9]+", value):
            raise UsageError(f"{name} must be a non-negative integer, got: {value}")
        return int(value)

    def size(name, default):
        value = text(name, default)
        if not SIZE_PATTERN.fullmatch(value):
            raise UsageError(f"{name} must be a size such as 120GB, got: {value}")
        return value

    time_days = integer("SWEEP_TIME_DAYS", 14)
    cache = env.get("XDG_CACHE_HOME") or os.path.join(env.get("HOME") or os.path.expanduser("~"), ".cache")
    return Settings(
        time_days=time_days,
        max_size=size("SWEEP_MAX_SIZE", "120GB"),
        hard_max_size=size("SWEEP_HARD_MAX_SIZE", "200GB"),
        min_free_gib=integer("SWEEP_MIN_FREE_GIB", 100),
        incremental_max_gib=integer("SWEEP_INCREMENTAL_MAX_GIB", 15),
        orphan_days=integer("SWEEP_ORPHAN_DAYS", time_days),
        orphan_dirs=tuple(part for part in text("SWEEP_ORPHAN_DIRS", cache).split(":") if part),
    )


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
    """`rm -rf` the paths; return (exit code, diagnostics)."""
    result = subprocess.run(["rm", "-rf", "--", *paths], env=dict(os.environ, LC_ALL="C"),
                            stdin=subprocess.DEVNULL, capture_output=True, text=True, errors="replace")
    return result.returncode, result.stderr.strip()


def thin_snapshots():
    # APFS local snapshots can pin freed blocks; thinning returns the space.
    if shutil.which("tmutil"):
        subprocess.run(["tmutil", "thinlocalsnapshots", "/", "9999999999"], stdin=subprocess.DEVNULL,
                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def allocated_kib(paths):
    """Allocated KiB of `paths` together, or None when du cannot read them."""
    result = subprocess.run(["du", "-skc", *paths], stdin=subprocess.DEVNULL, capture_output=True, text=True)
    try:
        return int(result.stdout.splitlines()[-1].split()[0]) if result.returncode == 0 else None
    except (IndexError, ValueError):
        return None


def find_incremental(target):
    """Incremental cache directories under `target`, and whether the search was complete."""
    result = subprocess.run(
        ["find", target, "-type", "d", "(", "-name", "incremental", "-o", "-name", "incremental.kache-auto", ")",
         "-prune", "-print0"], stdin=subprocess.DEVNULL, capture_output=True)
    paths = [os.fsdecode(part) for part in result.stdout.split(b"\0") if part]
    return paths, result.returncode == 0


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
    """The problem with a cargo-sweep cleanup, or None when it completed.

    cargo-sweep 0.8.0 can log a failed removal and still exit zero, so the
    diagnostics and the completion record decide as much as the exit code.
    """
    problem, finished = None, False
    for line in lines:
        if line.startswith("[ERROR]") or line.startswith("[WARN] Failed to remove:"):
            problem = problem or line
        elif line.startswith("[INFO] Cleaned "):
            finished = True
            match = re.search(r' from (".*")$', line)
            try:
                reported = json.loads(match.group(1)) if match else None
            except ValueError:
                reported = None
            if reported is None or os.path.normpath(reported) != target.path:
                problem = problem or f"cargo-sweep reported cleaning {reported or line} instead of the planned target"
    if code != 0:
        return problem or f"cargo-sweep exited {code}"
    if not finished:
        return problem or "cargo-sweep left no completion record"
    return problem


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
        self.links_seen = Counter()
        self.unreadable: List[str] = []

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
        if sys.platform == "darwin" and total is not None:
            container = apfs_container(path)
            if container:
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

        Each entry is (device, inode, links, logical bytes, allocated bytes, pool).
        """
        roots, entries, complete = [], [], True
        for candidate in sorted({os.fspath(path) for path in candidates}, key=len):
            if self._covered(candidate, roots):
                continue
            roots.append(candidate)
            pending = [candidate]
            while pending:
                path = pending.pop()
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
                                0 if directory else metadata.st_size, metadata.st_blocks * 512, pool))
        return roots, entries, complete

    def commit(self, roots, entries):
        """Count `entries` as removed; return (logical bytes, allocated bytes by pool)."""
        logical, blocks = 0, Counter()
        for device, inode, links, size, allocated, pool in entries:
            logical += size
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
        for _, _, links, _, allocated, pool in entries:
            if links == 1:
                blocks[pool] += int(allocated * share)
        self.estimated.update(roots)
        return blocks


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
                except OSError:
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

    @staticmethod
    def _tags(location):
        """CACHEDIR.TAG files at depth 2-3, without following symlinks."""
        def directories(path):
            try:
                with os.scandir(path) as listing:
                    return sorted(entry.path for entry in listing if entry.is_dir(follow_symlinks=False))
            except OSError:
                return []

        for first in directories(location):
            for directory in (first, *directories(first)):
                tag = os.path.join(directory, "CACHEDIR.TAG")
                if os.path.isfile(tag) and not os.path.islink(tag):
                    yield tag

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
        self.incomplete_pools = set()
        self.all_incomplete = bool(scope.issues)
        self.logical = Counter()
        self.orphans: List[Tuple[str, int]] = []
        self.left: List[Tuple[str, str, bool]] = []
        for root in selection.roots:
            self.pool(root.resolved)

    def pool(self, path):
        try:
            return self.disk.volume(path)
        except OSError:
            # The volume of unassessed cleanup is unknown: any projection may be affected.
            self.all_incomplete = True
            return None

    def unassessed(self, target, label):
        self.missing.append((target.path, label))
        pool = self.pool(target.path)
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
            logical, blocks = self.disk.commit(roots, entries)
            self.logical[target.path] += logical
            self.record(target, INCREMENTAL, blocks)

    def cargo(self, target, label, criterion):
        self.savings.setdefault(label, Counter())
        arguments, cwd, env = cargo_invocation(target, criterion, preview=True)
        code, lines = run_cargo_sweep(arguments, cwd, env, False)
        candidates, excess, problem = read_dry_run(code, lines, target, criterion[0])
        if problem:
            self.unassessed(target, label)
            return
        roots, entries, readable = self.disk.scan(candidates)
        if not readable:
            self.unassessed(target, label)
        earlier = self.logical[target.path]
        new = sum(entry[3] for entry in entries)
        if criterion[0] == "--maxsize" and excess is not None:
            # Cargo sized the cap against the unchanged tree, so only the
            # overage the earlier passes did not already cover remains.
            remaining = max(0, excess - earlier)
            if remaining < new:
                self.estimated_labels.add(label)
                self.record(target, label, self.disk.estimate(roots, entries, remaining / new))
                return
        logical, blocks = self.disk.commit(roots, entries)
        self.logical[target.path] += logical
        self.record(target, label, blocks)

    def choose_cap(self, target):
        pool = self.pool(target.path)
        volume = self.disk.volumes.get(pool)
        if volume is None or volume.free is None or pool in self.incomplete_pools:
            if pool is not None:
                self.incomplete_pools.add(pool)
            return self.settings.max_size
        projected = volume.free + sum(items[pool] for items in self.savings.values())
        roomy = projected >= self.settings.min_free_gib * GIB
        return self.settings.hard_max_size if roomy else self.settings.max_size

    def stale_targets(self, scan):
        self.savings.setdefault(ORPHANS, Counter())
        if self.scope.issues:
            self.missing.append(("checkout scope", ORPHANS))
            return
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
    """Apply the passes in the one order preview and execution share."""
    for _, targets in owned_targets(selection, scope):
        for target in targets:
            engine.incremental(target)
            engine.cargo(target, INSTALLED, ["--installed"])
            engine.cargo(target, aged_label(settings.time_days), ["--time", str(settings.time_days)])
        for target in targets:
            cap = engine.choose_cap(target)
            engine.cargo(target, cap_label(cap), ["--maxsize", cap])
    engine.stale_targets(OrphanScan(settings, selection, scope))


class Run:
    """Apply the passes, logging each one and the observed free-space change."""

    def __init__(self, settings, selection, scope):
        self.settings = settings
        self.selection = selection
        self.scope = scope
        self.applied: List[Tuple[str, str, str]] = []
        self.issues: List[sweep_scope.Issue] = list(scope.issues)
        self.dropped = set()
        self.baselines: Dict[int, List] = {}

    def guard(self):
        if building():
            raise Deferred()

    def baseline(self, path):
        try:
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

    def ready(self, target):
        """Revalidate `target` before a destructive pass; a changed target is left alone."""
        if target.path in self.dropped:
            return False
        problem = sweep_scope.revalidate(target)
        if problem is not None:
            self.dropped.add(target.path)
            self.issues.append(problem)
            print(f"[skip] {target.path}: {problem.detail}; left in place", flush=True)
            return False
        return True

    def done(self, target, label):
        self.applied.append((target.owner.path, target.path, label))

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
        paths, _ = find_incremental(target.path)
        if paths:
            size_kib = allocated_kib(paths)
            if size_kib is None:
                self.issues.append(sweep_scope.Issue(target.path, "incremental-unreadable",
                                                     "cannot measure the incremental caches"))
                return
            cap_kib = self.settings.incremental_max_gib * 1024 * 1024
            if size_kib > cap_kib:
                print(f"[incremental] {size_kib / 1048576:.1f} GiB > {cap_kib / 1048576:.1f} GiB combined cap "
                      f"-- removing incremental caches under {target.path}", flush=True)
                self.baseline(target.path)
                self.remove_tree(paths, INCREMENTAL, target.path, lambda: self.ready(target))
        self.done(target, INCREMENTAL)

    def cargo(self, target, label, criterion):
        self.guard()
        if not self.ready(target):
            return
        self.baseline(target.path)
        print(f"[{label}] {target.path}", flush=True)
        arguments, cwd, env = cargo_invocation(target, criterion, preview=False)
        code, lines = run_cargo_sweep(arguments, cwd, env, True)
        problem = read_run(code, lines, target)
        if problem:
            raise Failed(label, target.path, problem)
        self.done(target, label)

    def choose_cap(self, target):
        # Bound target growth even on roomy volumes; reserve the tighter cap
        # for disk pressure because eviction can discard reusable dependencies.
        floor = self.settings.min_free_gib * GIB
        try:
            free = volume_usage(target.path)[2]
        except OSError:
            print(f"[capacity] {target.path}: free space unavailable -- applying maxsize backstop", flush=True)
            return self.settings.max_size
        if free >= floor:
            print(f"[capacity] {display(free)} free >= {display(floor)} floor at {target.path} "
                  f"-- applying unconditional cap", flush=True)
            return self.settings.hard_max_size
        print(f"[capacity] {display(free)} free < {display(floor)} floor at {target.path} "
              f"-- applying maxsize backstop", flush=True)
        return self.settings.max_size

    def stale_targets(self, scan):
        if self.scope.issues:
            # An unassessed checkout may configure a target the scan cannot protect.
            print("[orphan] stale external targets not assessed because the checkout scope is incomplete",
                  flush=True)
            return
        for item in scan.candidates():
            size_kib = allocated_kib([item.resolved]) or 0
            print(f"[orphan] {size_kib / 1048576:.1f} GiB untouched >{self.settings.orphan_days} days "
                  f"-- removing {item.path}", flush=True)
            self.baseline(item.resolved)

            def recheck(item=item):
                problem, uncertain = scan.check(item)
                if problem is not None:
                    print(f"[orphan] {item.path} left in place: {problem or 'it is in use again'}", flush=True)
                    if uncertain:
                        self.issues.append(sweep_scope.Issue(item.path, "orphan-unassessed", problem))
                return problem is None

            if self.remove_tree([item.resolved], ORPHANS, item.path, recheck):
                self.applied.append(("", item.path, ORPHANS))
        for path, reason, uncertain in scan.left:
            print(f"[orphan] {path} left in place: {reason}", flush=True)
            if uncertain:
                self.issues.append(sweep_scope.Issue(path, "orphan-unassessed", reason))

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


def execute(settings, selection, scope, install_tools):
    run = Run(settings, selection, scope)
    print(f"Sweeping {len(selection.roots)} checkout(s):")
    for root in selection.roots:
        print(f"  {describe_checkout(root)}")
    print_scope(selection, scope)
    try:
        run.guard()
        if install_tools:
            helper = os.path.join(os.path.dirname(os.path.abspath(__file__)), "ensure-cargo-sweep.sh")
            if subprocess.run(["bash", helper], stdin=subprocess.DEVNULL).returncode != 0:
                print("sweep: cargo-sweep could not be installed", file=sys.stderr)
                return 1
        census(scope)
        drive(run, settings, selection, scope)
        run.guard()
        thin_snapshots()
    except Deferred:
        print("Sweep deferred because build processes are active.")
        run.print_applied()
        run.report_volumes()
        return 1 if run.issues else 0
    except Failed as failure:
        print(f"Sweep failed during {failure.label} on {failure.location}: {failure.detail}. "
              f"That pass may be partially applied; no further cleanup ran.")
        run.print_applied()
        run.report_volumes()
        return 1
    run.report_volumes()
    run.print_applied()
    if run.issues:
        print("Sweep finished, but these parts were left unassessed:")
        for issue in run.issues:
            print(f"  {issue}")
        return 1
    print("Sweep complete.")
    return 0


def census(scope):
    sizes = []
    for target in scope.targets:
        if target.present:
            size = allocated_kib([target.path])
            if size is not None:
                sizes.append((size, target.path))
    for size, path in sorted(sizes, reverse=True)[:10]:
        print(f"[census] {size / 1048576:8.1f} GiB  {path}", flush=True)


def draw(preview, schedule=None, *, mode="plain"):
    def style(text, code):
        if mode == "bold":
            code = "1" if code.split(";")[0] == "1" else ""
        return f"\033[{code}m{text}\033[0m" if mode != "plain" and code else text

    def heading(text):
        return style(f"{text}:", "1;36")

    selection, scope, disk = preview.selection, preview.scope, preview.disk
    print(f"{heading('Sweep preview')} {style(socket.gethostname(), '1')}")

    print(f"\n{heading('Checkouts')}")
    for root in selection.roots:
        print(f"  {describe_checkout(root)}")
    for skip in selection.skipped:
        print(f"  {style('Skipped', '33')} {skip.path}: {skip.reason}{f' ({skip.detail})' if skip.detail else ''}")

    print(f"\n{heading('Targets')}")
    unassessed = {path for path, _ in preview.missing}
    for target in scope.targets:
        if not target.present:
            amount = "absent"
        elif target.path in unassessed:
            amount = style("incomplete", "33")
        else:
            amount = size_cell(sum(preview.by_target.get(target.path, Counter()).values()), estimated=True).strip()
        print(f"  {target.path}  {amount}")
        print(style(f"    used by {', '.join(user.path for user in target.users)}", "2"))
    for skip in scope.skipped:
        print(f"  {style('Skipped', '33')} {skip.path}: {skip.detail} (used by {', '.join(skip.users)})")
    if not scope.targets and not scope.skipped:
        print("  None")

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
        if preview.all_incomplete or pool in preview.incomplete_pools or volume.free is None:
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

    if preview.orphans or preview.left:
        print(f"\n{heading(ORPHANS)}")
        for path, size in preview.orphans:
            print(f"  {path}  {size_cell(size, estimated=True).strip()}")
        for path, reason, _ in preview.left:
            print(f"  {style('Kept', '33')} {path}: {reason}")

    if not preview.complete:
        print(f"\n{heading('Not assessed')}")
        for issue in scope.issues:
            print(f"  {issue}")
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
    options = {"dry_run": False, "status": False, "install_tools": False}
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
        selection = sweep_scope.select_roots(roots, os.getcwd())
        scope = sweep_scope.collect_targets(selection)
    except sweep_scope.ScopeError as error:
        print(f"sweep: {error.location}: {error.detail}", file=sys.stderr)
        return 1
    if not options["dry_run"]:
        return execute(settings, selection, scope, options["install_tools"])

    preview = Preview(settings, selection, scope)
    drive(preview, settings, selection, scope)
    mode = os.environ.get("SWEEP_STATUS_RENDER")
    if mode is None and sys.stdout.isatty() and os.environ.get("TERM", "dumb") != "dumb":
        mode = "bold" if os.environ.get("NO_COLOR") else "color"
    schedule = schedule_report(settings) if options["status"] else None
    draw(preview, schedule, mode=mode or "plain")
    return 0 if preview.complete else 1


if __name__ == "__main__":
    sys.exit(main())
