"""Regression checks for the sweep policy engine, scope discovery, and recipe dispatcher."""

from contextlib import redirect_stderr, redirect_stdout
from datetime import datetime
import errno
import importlib.util
import io
import json
import os
from pathlib import Path
import plistlib
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
from types import SimpleNamespace
from unittest.mock import patch

SCRIPTS = Path(__file__).resolve().parent
sys.dont_write_bytecode = True

if __name__ == "__main__" and os.name == "nt":
    # These suites drive Bash, systemd, cron, and launchd; native Windows has its own fixture.
    print("sweep fixtures: native Windows adapter (scripts/test-sweep-windows.ps1)", flush=True)
    sys.exit(subprocess.run(["powershell.exe", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
                             "-File", str(SCRIPTS / "test-sweep-windows.ps1")]).returncode)

spec = importlib.util.spec_from_file_location("sweep_report", SCRIPTS / "sweep-report.py")
report = importlib.util.module_from_spec(spec)
spec.loader.exec_module(report)
sys.path.insert(0, str(SCRIPTS))
import sweep_scope as scope  # noqa: E402

AS_ROOT = hasattr(os, "geteuid") and os.geteuid() == 0


class MirrorParentTests(unittest.TestCase):
    """Where a macOS preview clones fingerprints when the temporary directory is on another volume."""

    def setUp(self):
        base = tempfile.TemporaryDirectory()
        self.addCleanup(base.cleanup)
        self.volume = Path(os.path.realpath(base.name)) / "volume"
        self.target = self.volume / "coding" / "repo" / "target"
        self.target.mkdir(parents=True)
        self.elsewhere = Path(os.path.realpath(base.name)) / "tmp"
        self.elsewhere.mkdir()
        real_stat = os.stat

        def stat(path, *args, **kwargs):
            found = real_stat(path, *args, **kwargs)
            if os.path.realpath(path) == str(self.elsewhere):
                return SimpleNamespace(st_dev=found.st_dev + 1)
            return found

        for patcher in (patch.object(report, "_CLONE_MIRROR", True),
                        patch.object(report.os, "stat", stat),
                        patch.object(report, "mount_point", lambda path: str(self.volume)),
                        patch.object(report.tempfile, "gettempdir", lambda: str(self.elsewhere))):
            patcher.start()
            self.addCleanup(patcher.stop)

    def test_the_mirror_goes_in_the_highest_writable_directory_on_the_targets_volume(self):
        self.assertEqual(report.mirror_parent(str(self.target)), str(self.volume))

    def test_an_unwritable_mount_point_moves_the_mirror_toward_the_target_but_never_into_it(self):
        writable = {str(self.target.parent)}
        with patch.object(report.os, "access", lambda path, mode: path in writable):
            self.assertEqual(report.mirror_parent(str(self.target)), str(self.target.parent))
            writable.clear()
            writable.add(str(self.target))
            self.assertIsNone(report.mirror_parent(str(self.target)))

    def test_a_mount_point_that_is_not_an_ancestor_still_ends_at_an_ancestor_or_none(self):
        with patch.object(report, "mount_point", lambda path: str(self.elsewhere)):
            chosen = report.mirror_parent(str(self.target))
        self.assertTrue(chosen is None or report.within(str(self.target.parent), chosen), chosen)

    def test_a_temporary_directory_on_the_targets_volume_or_a_noatime_copy_needs_no_choice(self):
        with patch.object(report.tempfile, "gettempdir", lambda: str(self.volume)):
            self.assertIsNone(report.mirror_parent(str(self.target)))
        with patch.object(report, "_CLONE_MIRROR", False):
            self.assertIsNone(report.mirror_parent(str(self.target)))


class FingerprintSearchTests(unittest.TestCase):
    """Cleanup's timestamp capture and the preview's mirror find the profiles cargo-sweep reads."""

    def test_capture_and_mirror_reach_every_profile_depth_cargo_sweep_reads(self):
        with tempfile.TemporaryDirectory() as scratch:
            root = Path(scratch).resolve()
            target, outside = root / "target", root / "outside"
            profiles = [target / "debug",  # standard
                        target / "x86_64-unknown-linux-gnu" / "release",  # cross-compiled
                        target / "dest" / "linked" / "debug",  # another target nested under a shared cache
                        target / "dest" / "linked" / "aarch64-apple-darwin" / "release"]
            for profile in (*profiles, outside / "debug"):
                write(profile / ".fingerprint" / "x-0123456789abcdef" / "lib-x.json", '{"rustc":1}')
            # cargo-sweep does not follow symbolic links, and neither does either search.
            (target / "elsewhere").symlink_to(outside, target_is_directory=True)
            json_files = {str(profile / ".fingerprint" / "x-0123456789abcdef" / "lib-x.json") for profile in profiles}
            self.assertEqual({path for path in report.fingerprint_times(str(target)) if path.endswith(".json")},
                             json_files)
            mirror = root / "mirror"
            report.mirror_fingerprints(str(target), str(mirror))
            copied = {str(target / path.relative_to(mirror)) for path in mirror.rglob("*.json")}
            self.assertEqual(copied, json_files)


class EstimateTests(unittest.TestCase):
    def test_sizes_align_at_the_decimal_with_mixed_units_and_estimates(self):
        cells = [report.size_cell(size, estimated=estimated) for size, estimated in (
            (284 * 1024, True), (0, False), (1000 * report.GIB, True),
        )]
        self.assertEqual({cell.index(".") for cell in cells}, {6})
        self.assertEqual({len(cell) for cell in cells}, {12})

    def test_apfs_volumes_with_the_same_capacity_share_a_row(self):
        devices = {"/": 10, "/coding": 11, "/restricted": 12}
        sizes = {"/": 1000, "/coding": 1000, "/restricted": 500}
        disk = report.Allocation()
        with (patch.object(report.sys, "platform", "darwin"),
              patch.object(report.os, "stat", lambda path: SimpleNamespace(st_dev=devices[path])),
              patch.object(report, "mount_point", lambda path: path),
              patch.object(report, "volume_usage", lambda path: (sizes[path], 100, 900)),
              patch.object(report, "apfs_container", return_value="disk3")):
            self.assertEqual(disk.volume("/"), disk.volume("/coding"))
            self.assertNotEqual(disk.volume("/"), disk.volume("/restricted"))
        self.assertEqual(len(disk.volumes), 2)

    def test_an_apfs_volume_with_unreadable_capacity_leaves_its_container_siblings_uncertain(self):
        devices = {"/": 10, "/coding": 11, "/other": 12}
        containers = {"/": "disk3", "/coding": "disk3", "/other": "disk5"}
        settings = report.load_settings({"SWEEP_MIN_FREE_GIB": "1"})
        empty = SimpleNamespace(roots=[], targets=[], issues=[])
        for unreadable in (None, "/"):
            def usage(path):
                if path == unreadable:
                    raise OSError(errno.EIO, "Input/output error")
                return 1000 * report.GIB, 100 * report.GIB, 900 * report.GIB
            with (self.subTest(unreadable=unreadable),
                  patch.object(report.sys, "platform", "darwin"),
                  patch.object(report.os, "stat", lambda path: SimpleNamespace(st_dev=devices[path])),
                  patch.object(report, "mount_point", lambda path: path),
                  patch.object(report, "volume_usage", usage),
                  patch.object(report, "apfs_container", lambda path: containers[path])):
                preview = report.Preview(settings, empty, empty)
                pools = {path: preview.pool(path) for path in devices}
                # Each fake volume path stands for a target on that volume.
                preview.target_pools.update(pools)
                caps = {path: preview.choose_cap(SimpleNamespace(path=path)) for path in devices}
                if unreadable is None:
                    self.assertEqual(caps, dict.fromkeys(devices, "200GB"))
                    self.assertTrue(preview.complete)
                else:
                    # The unreadable volume's cleanup frees space its sibling shares; another container is unaffected.
                    self.assertEqual(caps, {"/": "120GB", "/coding": "120GB", "/other": "200GB"})
                    self.assertEqual([preview.uncertain(pools[path]) for path in ("/coding", "/other")],
                                     [True, False])
                    self.assertFalse(preview.complete)

    @patch.object(report, "apfs_container", lambda path: None)
    def test_blocks_are_counted_only_when_last_hardlink_is_selected(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            first, second = root / "first", root / "second"
            first.write_bytes(b"x" * 8192)
            os.link(first, second)
            disk = report.Allocation()
            self.assertFalse(disk.commit(*disk.scan([first])[:2])[1])
            self.assertEqual(sum(disk.commit(*disk.scan([first, second])[:2])[1].values()),
                             first.stat().st_blocks * 512)

    @patch.object(report, "apfs_container", lambda path: None)
    def test_a_proportional_share_never_completes_a_hard_link_count(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            single, linked, other = root / "single", root / "linked", root / "other"
            single.write_bytes(b"x" * 8192)
            linked.write_bytes(b"y" * 8192)
            os.link(linked, other)
            disk = report.Allocation()
            roots, entries, complete = disk.scan([single, linked])
            self.assertTrue(complete)
            blocks = disk.estimate(roots, entries, 0.5)
            self.assertEqual(sum(blocks.values()), single.stat().st_blocks * 256)
            # The estimated entries are skipped later and do not count as a selected link.
            self.assertEqual(disk.scan([single])[1], [])
            self.assertFalse(disk.commit(*disk.scan([other])[:2])[1])

    @patch.object(report, "apfs_container", lambda path: None)
    def test_a_later_parent_credits_only_entries_no_earlier_pass_counted(self):
        def allocated(*paths):
            return sum(os.lstat(path).st_blocks * 512 for path in paths)

        with tempfile.TemporaryDirectory() as directory:
            parent = Path(directory) / "build" / "crate-1"
            child = parent / "out" / "incremental"
            child.mkdir(parents=True)
            (child / "query").write_bytes(b"x" * 8192)
            (parent / "output").write_bytes(b"y" * 4096)
            for credit, spelling in (("commit", str(child)), ("estimate", str(child)),
                                     ("commit", f"{child}{os.sep}"), ("commit", str(child / ".." / "incremental"))):
                with self.subTest(earlier=credit, spelling=spelling):
                    disk = report.Allocation()
                    roots, entries, _ = disk.scan([spelling])
                    getattr(disk, credit)(roots, entries, *([1.0] if credit == "estimate" else []))
                    roots, entries, complete = disk.scan([parent])
                    self.assertTrue(complete)
                    self.assertEqual(sum(entry[3] for entry in entries), 4096)
                    self.assertEqual(sum(disk.commit(roots, entries)[1].values()),
                                     allocated(parent, parent / "out", parent / "output"))

    def test_a_scan_of_many_independent_candidates_stays_linear(self):
        # A list scan of the batch for each ancestor took about 5 s here; a set takes about 0.05 s.
        with tempfile.TemporaryDirectory() as directory:
            deps = os.path.join(directory, "target", "debug", "deps")
            paths = [os.path.join(deps, f"lib{index:05d}.rlib") for index in range(16384)]
            disk = report.Allocation()
            started = time.perf_counter()
            roots, _, _ = disk.scan(paths)
            elapsed = time.perf_counter() - started
        self.assertEqual(sorted(roots), paths)
        self.assertLess(elapsed, 1.0)

    @patch.object(report, "apfs_container", lambda path: None)
    def test_a_link_credited_under_a_later_parent_waits_for_its_outside_link(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            parent, outside = root / "build", root / "outside"
            child = parent / "incremental"
            child.mkdir(parents=True)
            linked = child / "query"
            linked.write_bytes(b"x" * 8192)
            os.link(linked, outside)
            inode = linked.stat().st_ino
            disk = report.Allocation()
            disk.commit(*disk.scan([child])[:2])
            roots, entries, _ = disk.scan([parent])
            self.assertNotIn(inode, [entry[1] for entry in entries])
            self.assertEqual(sum(disk.commit(roots, entries)[1].values()), parent.lstat().st_blocks * 512)
            self.assertEqual(sum(disk.commit(*disk.scan([outside])[:2])[1].values()),
                             linked.stat().st_blocks * 512)

    def test_dry_run_records_stay_grouped_under_the_planned_target(self):
        target = SimpleNamespace(path="/repo/target")
        artifact = "/repo/target/debug/deps/old"
        lines = [
            '[DEBUG] cleaning: "/repo/target" with remove_older_until_fits',
            '[DEBUG] size_to_remove: 1234',
            '[DEBUG] cleaning: "/repo/target/debug" with remove_not_built_with_in_a_profile',
            f'[DEBUG] Would remove: "{artifact}"',
            '[INFO] Would clean: 1.00 KiB from "/repo/target"',
        ]
        self.assertEqual(report.read_dry_run(0, lines, target, "--maxsize"), ({artifact}, 1234, None))
        for problem_lines, code in (
            (lines[:-1], 0),
            (lines[:3] + ['[DEBUG] Would remove: "/elsewhere/x"'] + lines[4:], 0),
            (lines + ["[ERROR] boom"], 0),
            (lines, 1),
        ):
            with self.subTest(lines=problem_lines[-1], code=code):
                self.assertIsNotNone(report.read_dry_run(code, problem_lines, target, "--maxsize")[2])

    def test_cleanup_failures_are_detected_even_with_a_zero_exit(self):
        target = SimpleNamespace(path="/repo/target")
        done = '[INFO] Cleaned 1.00 KiB from "/repo/target"'
        self.assertIsNone(report.read_run(0, [done], target))
        self.assertIsNone(report.read_run(0, ['[INFO] Cleaned nothing from "/repo/target"'], target))
        for lines, code in (([], 0), (['[WARN] Failed to remove: "/repo/target/x"', done], 0),
                            (["[ERROR] boom", done], 0), ([done], 1),
                            (['[INFO] Cleaned nothing from "/other/target"'], 0)):
            with self.subTest(lines=lines, code=code):
                self.assertIsNotNone(report.read_run(code, lines, target))

    def test_settings_default_when_unset_or_empty_and_reject_invalid_values(self):
        defaults = report.load_settings({"HOME": "/home/u"})
        self.assertEqual(defaults, report.load_settings({"HOME": "/home/u", "SWEEP_TIME_DAYS": "",
                                                         "SWEEP_MAX_SIZE": "", "SWEEP_ORPHAN_DIRS": ""}))
        self.assertEqual((defaults.time_days, defaults.max_size, defaults.hard_max_size, defaults.min_free_gib,
                          defaults.incremental_max_gib, defaults.orphan_days, defaults.orphan_dirs),
                         (14, "120GB", "200GB", 100, 15, 14, ("/home/u/.cache",)))
        custom = report.load_settings({"SWEEP_TIME_DAYS": "3", "SWEEP_ORPHAN_DIRS": "a::/b:",
                                       "XDG_CACHE_HOME": "/x"})
        self.assertEqual((custom.orphan_days, custom.orphan_dirs), (3, ("a", "/b")))
        for name, value in (("SWEEP_MIN_FREE_GIB", "-1"), ("SWEEP_TIME_DAYS", "two"),
                            ("SWEEP_INCREMENTAL_MAX_GIB", "1.5"), ("SWEEP_MAX_SIZE", "lots")):
            with self.subTest(name=name), self.assertRaises(report.UsageError) as raised:
                report.load_settings({name: value})
            self.assertIn(f"{name} must be", str(raised.exception))
            self.assertIn(value, str(raised.exception))

    def test_size_caps_accept_exactly_what_cargo_sweep_reads_as_a_size(self):
        # Probed against cargo-sweep 0.8.0 (`cargo sweep --maxsize V --dry-run`).
        accepted = (("500", "500"), ("+500", "+500"), ("007", "007"), ("1.5GB", "1.5GB"), ("100MiB", "100MiB"),
                    ("1 GiB", "1 GiB"), (" 200GB ", "200GB"), ("\t5 gb\u3000", "5 gb"), ("1.GB", "1.GB"),
                    (".5TB", ".5TB"), ("0GB", "0GB"), ("5Kb", "5Kb"), ("5 kib", "5 kib"), ("5 B", "5 B"),
                    (str(report.MAX_BARE_MB), str(report.MAX_BARE_MB)))
        rejected = ("120bogus", " 500 ", "1.5", "5.", "-5GB", "+5GB", "GB", "   ", ".GB", "1.2.3GB", "1e3GB",
                    "5k", "5G", "5 GB GB", "5\u212aB", "five", str(report.MAX_BARE_MB + 1),
                    "1" + "0" * 400 + "GB")
        for name in ("SWEEP_MAX_SIZE", "SWEEP_HARD_MAX_SIZE"):
            field = name[len("SWEEP_"):].lower()
            default = report.load_settings({})
            for env in ({}, {name: ""}):
                with self.subTest(name=name, value=env.get(name)):
                    self.assertEqual(getattr(report.load_settings(env), field), getattr(default, field))
            for value, passed in accepted:
                with self.subTest(name=name, value=value):
                    self.assertEqual(getattr(report.load_settings({name: value}), field), passed)
            for value in rejected:
                with self.subTest(name=name, value=value), self.assertRaises(report.UsageError) as raised:
                    report.load_settings({name: value})
                self.assertIn(f"{name} must be a size cargo-sweep accepts", str(raised.exception))
                self.assertIn(repr(value), str(raised.exception))

    def test_day_counts_that_would_overflow_cargo_sweeps_age_are_refused(self):
        for name in ("SWEEP_TIME_DAYS", "SWEEP_ORPHAN_DAYS"):
            field = name[len("SWEEP_"):].lower()
            self.assertEqual(getattr(report.load_settings({name: str(report.MAX_DAYS)}), field), report.MAX_DAYS)
            with self.subTest(name=name), self.assertRaises(report.UsageError) as raised:
                report.load_settings({name: str(report.MAX_DAYS + 1)})
            self.assertIn(f"{name} must be at most {report.MAX_DAYS}", str(raised.exception))


class DispatcherTests(unittest.TestCase):
    """`sweep-host.sh` with a stub engine: local and remote dispatch, host groups, installs."""

    ENGINE = '''import os, sys
host = os.environ.get("SWEEP_FIXTURE_HOST", "local")
if "--status" in sys.argv:
    print("Sweep preview:", host, os.environ.get("SWEEP_STATUS_RENDER"), os.getcwd())
else:
    print("ran:" + host, " ".join(sys.argv[1:]), os.path.basename(os.getcwd()))
print("engine:", os.path.dirname(os.path.abspath(__file__)))
sys.exit(int(os.environ.get("SWEEP_FIXTURE_EXIT", "0")))
'''

    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        # Physical path: on macOS the engine's cwd reports /private/var for /var.
        self.root = Path(os.path.realpath(scratch.name))
        self.scripts = self.root / "scripts"
        self.tools = self.root / "bin"
        # CODING_DIR keeps a space through the remote login shell.
        self.remote = self.root / "coding dir" / "rusty-biscuit"
        self.home = self.root / "home"
        self.staging = self.root / "staging"
        for path in (self.scripts, self.tools, self.remote / "scripts", self.home, self.staging):
            path.mkdir(parents=True)
        shutil.copyfile(SCRIPTS / "sweep-host.sh", self.scripts / "sweep-host.sh")
        (self.scripts / "sweep-report.py").write_text(self.ENGINE)
        for name in ("sweep.sh", "sweep_scope.py", "sweep-schedule.py", "ensure-cargo-sweep.sh"):
            (self.scripts / name).write_text("")
        for scripts in (self.scripts, self.remote / "scripts"):
            (scripts / "cargo-path.sh").write_text(":\n")
            (scripts / "linux-cargo-sweep.sh").write_text('echo "linux:$1"\n')
            (scripts / "macos-cargo-sweep.sh").write_text('echo "macos:$1"\n')
        # The destination checkout predates the engine: only its entry file exists.
        (self.remote / "scripts" / "sweep.sh").write_text("echo old-destination-policy\n")
        (self.scripts / "cross-check-hosts.sh").write_text(
            'SSH=(ssh)\ncalling_host_identity() { origin_host=local; worktree=main; }\n'
        )
        self.env = dict(os.environ, PATH=f"{self.tools}:{os.environ['PATH']}", HOME=str(self.home),
                        CODING_DIR=str(self.remote.parent), BUILD_WIN="offline", TMPDIR=str(self.staging),
                        BUILD_WSL="guest", BUILD_MACOS="mac", BUILD_LINUX="guest")
        self.fake("uname", 'echo "${FIXTURE_OS:-Linux}"\n')
        self.fake("crontab", 'exit 1\n')
        self.fake("systemctl", 'exit 1\n')
        self.fake("powershell.exe", 'printf "%s\\n" "$@"\n')
        self.fake("launchctl", 'echo "launchctl:$1"\n')
        self.fake("plutil", 'exit 0\n')
        # The remote command string runs through a POSIX shell, as a login shell would run it.
        self.fake("ssh", '''while [[ $# -gt 0 && "$1" != -- ]]; do printf '%s\\n' "$1" >> "$HOME/ssh-options"; shift; done
host="$2"
command="$3"
[[ "$host" != offline ]] || exit 42
case "$command" in
    echo*) echo "unix" ;;
    *) SWEEP_FIXTURE_HOST="$host" sh -c "$command" ;;
esac
''')

    def fake(self, name, body):
        path = self.tools / name
        path.write_text("#!/bin/bash\n" + body)
        path.chmod(0o755)

    def dispatch(self, *args, **env):
        return subprocess.run(["bash", "scripts/sweep-host.sh", *args], cwd=self.root,
                              env=dict(self.env, **env), capture_output=True, text=True)

    def test_all_visits_local_and_unique_remotes_even_after_failure(self):
        run = self.dispatch("run", "all")
        self.assertEqual(run.returncode, 1)
        self.assertEqual([line for line in run.stdout.splitlines() if line.startswith("ran:")],
                         [f"ran:local --install-tools --wait {self.root.name}",
                          "ran:guest --install-tools --wait rusty-biscuit",
                          "ran:mac --install-tools --wait rusty-biscuit"])
        self.assertNotIn("old-destination-policy", run.stdout)
        status = self.dispatch("status", "all")
        self.assertEqual(status.returncode, 1)
        self.assertEqual(status.stdout.count("Sweep preview:"), 3)
        self.assertIn(f"Sweep preview: guest plain {self.remote}", status.stdout)
        self.assertIn("failed for offline (BUILD_WIN)", status.stderr)
        self.assertEqual(list(self.staging.iterdir()), [])

    def test_engine_exit_status_reaches_the_caller_locally_and_remotely(self):
        for host in ("", "guest"):
            with self.subTest(host=host):
                result = self.dispatch("run", host, SWEEP_FIXTURE_EXIT="3")
                self.assertEqual(result.returncode, 3, result.stderr)
                self.assertEqual(self.dispatch("status", host, SWEEP_FIXTURE_EXIT="3").returncode, 3)
        self.assertEqual(list(self.staging.iterdir()), [])

    def test_install_dispatches_for_linux_windows_and_macos(self):
        linux = self.dispatch("install")
        self.assertEqual((linux.returncode, linux.stdout), (0, "linux:install\n"))
        windows = self.dispatch("install", FIXTURE_OS="CYGWIN_NT")
        self.assertEqual(windows.returncode, 0, windows.stderr)
        self.assertIn("scripts/windows-cargo-sweep.ps1\n-Operation\ninstall\n", windows.stdout)
        mac = self.dispatch("uninstall", FIXTURE_OS="Darwin")
        self.assertEqual((mac.returncode, mac.stdout), (0, "macos:uninstall\n"))
        remote = self.dispatch("install", "guest")
        self.assertEqual(remote.returncode, 2)
        self.assertIn("apply to the local host", remote.stderr)

    def test_a_fallback_checkout_without_the_new_scripts_runs_the_shipped_engine(self):
        # Only the cross-check clone exists on the destination, at an old
        # revision with nothing but its entry file.
        fallback = self.remote.parent / "local--main" / "rusty-biscuit"
        shutil.rmtree(self.remote)
        (fallback / "scripts").mkdir(parents=True)
        (fallback / "scripts" / "sweep.sh").write_text("echo old-destination-policy\n")
        for operation, expected in (("run", "ran:guest --install-tools --wait rusty-biscuit"),
                                    ("status", f"Sweep preview: guest bold {fallback}")):
            for code in ("0", "3"):
                with self.subTest(operation=operation, code=code):
                    result = self.dispatch(operation, "guest", SWEEP_FIXTURE_EXIT=code, SWEEP_STATUS_RENDER="bold")
                    self.assertEqual(result.returncode, int(code), result.stderr)
                    self.assertIn(expected, result.stdout)
                    engine = result.stdout.split("engine: ")[1].strip()
                    self.assertTrue(engine.startswith(str(self.staging / "rusty-biscuit-sweep.")), engine)
                    self.assertNotIn("old-destination-policy", result.stdout)
                    self.assertEqual(list(self.staging.iterdir()), [])
                    self.assertEqual(list((fallback / "scripts").iterdir()), [fallback / "scripts" / "sweep.sh"])
        options = (self.home / "ssh-options").read_text().split()
        self.assertIn("-T", options)
        shutil.rmtree(fallback)
        missing = self.dispatch("run", "guest")
        self.assertEqual(missing.returncode, 1)
        self.assertIn("No sweep checkout found", missing.stderr)
        self.assertEqual(list(self.staging.iterdir()), [])



class RemoteQuotingTests(unittest.TestCase):
    """The dispatcher's shell encoders give the same command under every Bash that may run them."""

    SAMPLES = ["", "plain", "it's", "''", "\\'", 'say "hi"', "back\\slash", "$HOME `id` $(id)",
               "a space", "new\nline", "& \\&", "*?[a]", "~"]

    @staticmethod
    def bashes():
        """`bash` on PATH (what `just` runs), plus /bin/bash when it differs: Bash 3.2 on macOS."""
        found = [shutil.which("bash")]
        if os.path.exists("/bin/bash") and os.path.realpath("/bin/bash") != os.path.realpath(found[0]):
            found.append("/bin/bash")
        return found

    def encode(self, bash, definitions, function, values):
        script = definitions + f'\nfor s in "$@"; do {function} "$s"; printf "\\0"; done\n'
        result = subprocess.run([bash, "-c", script, "encode", *values], capture_output=True, text=True, timeout=5)
        self.assertEqual(result.returncode, 0, result.stderr)
        return result.stdout.split("\0")[:-1]

    def test_the_unix_loader_and_its_arguments_reach_the_remote_shell_unchanged(self):
        source = (SCRIPTS / "sweep-host.sh").read_text()
        quote = re.search(r"^ *(quote\(\) \{.*\})$", source, re.M).group(1)
        assignment = re.search(r"^ *(loader='.*?exit \"\$status\"')$", source, re.M | re.S).group(1)
        loader = subprocess.run(["bash", "-c", assignment + '\nprintf %s "$loader"'], capture_output=True,
                                text=True, timeout=5).stdout
        self.assertIn("""trap 'rm -rf -- "$staged"' EXIT""", loader)
        for bash in self.bashes():
            with self.subTest(bash=bash):
                encoded = self.encode(bash, quote, "quote", [loader, *self.SAMPLES])
                # The destination's login shell parses the command; a POSIX `sh` stands in for it.
                decoded = subprocess.run(["sh", "-c", 'for e in "$@"; do eval "set -- $e"; printf "%s\\0" "$1"; done',
                                          "decode", *encoded], capture_output=True, text=True, timeout=5)
                self.assertEqual(decoded.returncode, 0, decoded.stderr)
                self.assertEqual(decoded.stdout.split("\0")[:-1], [loader, *self.SAMPLES])

    def test_no_substitution_in_the_dispatch_scripts_quotes_its_pattern_or_replacement(self):
        # Bash 3.2 and 5 disagree on quotes inside `${var//pattern/replacement}`,
        # which a Linux Bash cannot show; such characters belong in a variable.
        for name in ("sweep-host.sh", "cross-check-hosts.sh", "sweep.sh", "linux-cargo-sweep.sh",
                     "macos-cargo-sweep.sh", "cargo-path.sh", "ensure-cargo-sweep.sh", "storage-preflight.sh"):
            for match in re.finditer(r"\$\{[A-Za-z0-9_]+//?([^}]*)\}", (SCRIPTS / name).read_text()):
                with self.subTest(script=name, substitution=match.group(0)):
                    self.assertNotRegex(match.group(1), r"['\"\\]")

    def test_powershell_literals_keep_every_character(self):
        source = (SCRIPTS / "cross-check-hosts.sh").read_text()
        function = re.search(r"^powershell_quote\(\) \{\n.*?^\}$", source, re.M | re.S).group(0)
        for bash in self.bashes():
            with self.subTest(bash=bash):
                encoded = self.encode(bash, function, "powershell_quote", self.SAMPLES)
                self.assertEqual(len(encoded), len(self.SAMPLES))
                for sample, literal in zip(self.SAMPLES, encoded):
                    inner = literal[1:-1]
                    self.assertEqual((literal[:1], literal[-1:]), ("'", "'"), literal)
                    self.assertNotIn("'", inner.replace("''", ""), literal)
                    self.assertEqual(inner.replace("''", "'"), sample)


class FakeScheduler:
    """systemctl, busctl, journalctl, crontab, loginctl, launchctl, and plutil, in memory.

    `daemon-reload` loads the unit files on disk, `bootstrap` loads a plist,
    and everything a reader asks for comes from that loaded state, so a test
    sees what a real manager would report rather than what was written.
    """

    def __init__(self, units):
        self.units = units
        self.manager = True
        # The user manager's Environment property: the environment every service inherits.
        # `"manager-environment" in self.fail` makes reading it fail.
        self.manager_environment = {}
        self.loaded = None
        self.active = False
        self.result, self.exit_timestamp, self.journal = "success", "", []
        # journalctl's (exit status, stderr) when it cannot read the journal, else None.
        self.journal_error = None
        self.exec_status = "0"
        # The last main process's start and exit, in epoch microseconds; 0 when systemd has none.
        self.exec_window = (0, 0)
        # The loaded agent's `last exit code` and the StandardOutPath its plist configured.
        self.last_exit, self.stdout = "(never exited)", None
        self.crontab = None
        self.linger = "yes"
        self.gui = True
        self.agent = None
        # A copy of the job in another domain, keyed by that domain, as left by an older install.
        self.extra = {}
        # The plist each domain's job was loaded from, as `launchctl print` reports it.
        self.paths = {}
        # How many of the next bootstraps launchctl refuses.
        self.refuse_bootstraps = 0
        # {NAME: (written, effective)}: each scheduler reports `effective` for a
        # policy setting registered as `written`, as a drop-in or an edit would.
        self.alter = {}
        self.fail = set()
        self.calls = []

    def __call__(self, argv, stdin=None):
        self.calls.append(argv)
        tool, *rest = argv
        if tool == "systemctl":
            return self.systemctl(rest[1:])
        if tool == "busctl":
            interface, name = rest[-2:]
            if interface == "org.freedesktop.systemd1.Manager":
                return self.manager_bus(name)
            return self.busctl(name)
        if tool == "journalctl":
            if self.journal_error:
                return self.journal_error[0], "", self.journal_error[1]
            return 0, "".join(json.dumps(entry) + "\n" for entry in self.journal), ""
        if tool == "crontab":
            if rest == ["-l"]:
                if "crontab -l" in self.fail:
                    return 1, "", "crontab: cannot open /var/spool/cron/fixture: Permission denied\n"
                return (1, "", "no crontab for fixture\n") if self.crontab is None else (0, self.crontab, "")
            if "crontab" in self.fail or f"crontab {rest[0]}" in self.fail:
                return 1, "", "crontab refused"
            if f"crontab {rest[0]} ignored" in self.fail:
                return 0, "", ""
            if rest == ["-r"] and self.crontab is None:
                return 1, "", "no crontab for fixture\n"
            if rest == ["-"]:
                for name, (written, effective) in self.alter.items():
                    stdin = re.sub(rf"(?<=[ ']){name}={re.escape(written)}(?=[ '])", f"{name}={effective}", stdin)
            self.crontab = stdin if rest == ["-"] else None
            return 0, "", ""
        if tool == "loginctl":
            return (0, self.linger + "\n", "") if rest[0] == "show-user" else (1, "", "Auth denied")
        if tool == "plutil":
            return 0, "", ""
        if tool == "launchctl":
            return self.launchctl(rest)
        raise AssertionError(f"unexpected tool call {argv}")

    def systemctl(self, rest):
        verb = rest[0]
        if not self.manager:
            return 1, "", "Failed to connect to bus"
        if verb in self.fail:
            return 1, "", f"{verb} refused"
        if verb == "daemon-reload":
            service = self.units / "rusty-biscuit-sweep.service"
            self.loaded = service.read_text() if service.exists() else None
        elif verb == "start":
            if self.loaded is None:
                return 5, "", "Unit not found"
            self.active = True
        elif verb == "stop":
            self.active = False
        elif verb == "show-environment":
            # systemctl shell-escapes a value with spaces, so only the liveness probe may read this.
            return 0, "".join(f"{key}=$'{value}'\n" if " " in value else f"{key}={value}\n"
                              for key, value in self.manager_environment.items()), ""
        elif verb == "is-active":
            return 0 if self.active else 3, "active\n" if self.active else "inactive\n", ""
        elif verb == "show":
            return 0, "".join(f"{key}={value}\n" for key, value in self.show(rest[1]).items()), ""
        return 0, "", ""

    def show(self, unit):
        if self.loaded is None:
            return {"LoadState": "not-found"}
        if unit.endswith(".timer"):
            return {"LoadState": "loaded", "NextElapseUSecRealtime": "Wed 2026-12-02 04:26:00 UTC"}
        _, directory, _ = schedule.parse_unit(self.loaded)
        return {"WorkingDirectory": directory, "Result": self.result, "ExecMainStatus": self.exec_status,
                "ExecMainExitTimestamp": self.exit_timestamp,
                "FragmentPath": str(self.units / "rusty-biscuit-sweep.service")}

    def manager_bus(self, name):
        if not self.manager:
            return 1, "", "Failed to connect to bus: No such file or directory\n"
        if "manager-environment" in self.fail:
            return 1, "", "Failed to get property Environment on interface org.freedesktop.systemd1.Manager: " \
                          "Access denied\n"
        if name != "Environment":
            raise AssertionError(f"unexpected Manager property {name}")
        return 0, json.dumps({"type": "as", "data": [f"{key}={value}"
                                                     for key, value in self.manager_environment.items()]}), ""

    def busctl(self, name):
        if name.startswith("ExecMain"):
            return 0, json.dumps({"type": "t", "data": self.exec_window[name == "ExecMainExitTimestamp"]}), ""
        commands, _, environment = schedule.parse_unit(self.loaded)
        if name == "ExecStart":
            return 0, json.dumps({"type": "a(sasbttttuii)",
                                  "data": [[argv[0], argv, False, 0, 0, 0, 0, 0, 0, 0] for argv in commands or []]}), ""
        # A service-level override appends its assignment; systemd applies the last one.
        override = [f"{name}={effective}" for name, (written, effective) in self.alter.items()
                    if environment.get(name) == written]
        return 0, json.dumps({"type": "as", "data": [f"{key}={value}" for key, value in environment.items()]
                              + override}), ""

    def launchctl(self, rest):
        verb, target = rest[0], rest[1]
        if verb == "print":
            if "/" not in target.split("/", 1)[1]:
                return (0, "", "") if self.gui or target.startswith("user/") else (112, "", "")
            if "print" in self.fail:
                return 1, "", "Could not print domain: 1: Operation not permitted\n"
            job = self.agent if self.agent and target == f"{self.agent[0]}/{schedule.LABEL}" else \
                self.extra.get(target.rsplit("/", 1)[0]) if target.endswith(f"/{schedule.LABEL}") else None
            if job:
                domain, argv, directory, environment = job
                source = self.paths.get(domain)
                lines = [f"{target} = {{", *([f"\tpath = {source}"] if source else []),
                         "\tstate = not running", "\targuments = {",
                         *(f"\t\t{word}" for word in argv), "\t}",
                         *([f"\tworking directory = {directory}"] if directory is not None else []),
                         "\tinherited environment = {", "\t\tPATH => /usr/bin", "\t}", "\tenvironment = {",
                         *(f"\t\t{key} => {value}" for key, value in environment.items()), "\t}",
                         "\tendpoints = {", '\t\t"x" = {', "\t\t\tport = 0", "\t\t}", "\t}",
                         *([f"\tstdout path = {self.stdout}"] if self.stdout else []),
                         f"\tlast exit code = {self.last_exit}", "}"]
                return 0, "\n".join(lines) + "\n", ""
            return 113, "", "Could not find service"
        if verb == "bootout":
            if "bootout" in self.fail:
                return 1, "", "Boot-out failed: 1: Operation not permitted\n"
            domain = target.rsplit("/", 1)[0]
            if self.agent and self.agent[0] == domain:
                self.agent = None
            elif not self.extra.pop(domain, None):
                return 3, "", "No such process"
            self.paths.pop(domain, None)
            return 0, "", ""
        if verb == "bootstrap":
            if "bootstrap" in self.fail or self.refuse_bootstraps:
                self.refuse_bootstraps = max(0, self.refuse_bootstraps - 1)
                return 5, "", "Bootstrap failed: 5: Input/output error"
            argv, directory, environment = schedule.read_plist(Path(rest[2]).read_bytes())
            environment = {name: self.alter[name][1] if name in self.alter and value == self.alter[name][0] else value
                           for name, value in environment.items()}
            if self.agent and self.agent[0] != target:
                self.extra[target] = (target, argv, directory, environment)
            else:
                self.agent = (target, argv, directory, environment)
            self.paths[target] = rest[2]
            self.stdout = plistlib.loads(Path(rest[2]).read_bytes()).get("StandardOutPath")
            return 0, "", ""
        raise AssertionError(f"unexpected launchctl {rest}")


spec = importlib.util.spec_from_file_location("sweep_schedule", SCRIPTS / "sweep-schedule.py")
schedule = importlib.util.module_from_spec(spec)
spec.loader.exec_module(schedule)

RUNTIME_SCRIPTS = ("linux-cargo-sweep.sh", "macos-cargo-sweep.sh", "sweep.sh", "sweep-report.py", "sweep_scope.py",
                   "sweep-schedule.py", "cargo-path.sh")
JOURNAL_203 = [
    {"USER_UNIT": "rusty-biscuit-sweep.service", "JOB_TYPE": "start", "JOB_RESULT": "done", "MESSAGE": "Finished."},
    {"USER_UNIT": "rusty-biscuit-sweep.service", "EXIT_CODE": "exited", "EXIT_STATUS": "203", "COMMAND": "ExecStart",
     "MESSAGE": "rusty-biscuit-sweep.service: Main process exited, code=exited, status=203/EXEC"},
    {"USER_UNIT": "rusty-biscuit-sweep.service", "UNIT_RESULT": "exit-code",
     "MESSAGE": "rusty-biscuit-sweep.service: Failed with result 'exit-code'."},
    {"USER_UNIT": "rusty-biscuit-sweep.service", "JOB_TYPE": "start", "JOB_RESULT": "failed", "MESSAGE": "Failed."},
]


def usec(stamp):
    """Epoch microseconds of an ISO 8601 time, as systemd and the journal report them."""
    return int(datetime.fromisoformat(stamp).timestamp() * 1_000_000)


def journal_run(start, end, status=None):
    """The user journal entries of one run from `start` to `end`: `done`, or a failed exit with `status`."""
    unit = {"USER_UNIT": "rusty-biscuit-sweep.service"}
    entries = [dict(unit, JOB_TYPE="start", MESSAGE="Starting.", __REALTIME_TIMESTAMP=str(usec(start)))]
    if status is None:
        return entries + [dict(unit, JOB_TYPE="start", JOB_RESULT="done", __REALTIME_TIMESTAMP=str(usec(end)))]
    return entries + [dict(unit, EXIT_CODE="exited", EXIT_STATUS=status.split("/")[0],
                           MESSAGE=f"Main process exited, code=exited, status={status}",
                           __REALTIME_TIMESTAMP=str(usec(end))),
                      dict(unit, JOB_TYPE="start", JOB_RESULT="failed", __REALTIME_TIMESTAMP=str(usec(end)))]


class ScheduleTests(unittest.TestCase):
    """sweep-schedule.py against an in-memory scheduler and a real repository with spaces and `%`."""

    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name).resolve() / "with space 50%"
        self.primary = self.root / "repo"
        self.primary.mkdir(parents=True)
        git(self.primary, "init", "-q")
        crate(self.primary, "fixture")
        for name in RUNTIME_SCRIPTS:
            shutil.copyfile(SCRIPTS / name, self.primary / "scripts" / name if (self.primary / "scripts").is_dir()
                            else (self.primary / "scripts").mkdir() or self.primary / "scripts" / name)
        git(self.primary, "add", "-A")
        git(self.primary, "commit", "-q", "-m", "fixture")
        self.linked = self.root / "linked"
        git(self.primary, "worktree", "add", "-q", "-b", "linked", str(self.linked))
        self.home = self.root / "home"
        self.units = self.home / "data" / "systemd" / "user"
        self.tools = self.root / "bin"
        self.tools.mkdir()
        self.home.mkdir()
        (self.home / "cache").mkdir()
        # Cargo answers metadata only (no target exists), and no build is ever running.
        (self.tools / "cargo").write_text('#!/bin/sh\n[ "$1" = metadata ] || exit 1\n'
                                          'printf \'{"packages":[],"target_directory":"%s/target"}\' "$PWD"\n')
        (self.tools / "pgrep").write_text("#!/bin/sh\nexit 1\n")
        for tool in ("cargo", "pgrep"):
            (self.tools / tool).chmod(0o755)
        self.fake = FakeScheduler(self.units)
        # A user manager that imported the session's state directory, as the runner then sees it.
        self.fake.manager_environment = {"HOME": str(self.home), "XDG_STATE_HOME": str(self.home / "state")}
        self.env = {"HOME": str(self.home), "XDG_DATA_HOME": str(self.home / "data"),
                    "XDG_STATE_HOME": str(self.home / "state"), "XDG_CACHE_HOME": str(self.home / "cache"),
                    "XDG_RUNTIME_DIR": str(self.home / "run"), "USER": "fixture"}
        self.module = self.load(self.linked)

    def load(self, checkout):
        spec = importlib.util.spec_from_file_location("sweep_schedule_fixture",
                                                      checkout / "scripts" / "sweep-schedule.py")
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        module.run = self.fake
        return module

    def schedule(self, platform, operation, module=None, **env):
        out, err = io.StringIO(), io.StringIO()
        variables = dict(self.env, **env)
        with patch.dict(os.environ, variables), redirect_stdout(out), redirect_stderr(err):
            for name in (*schedule.KNOBS, "SWEEP_LOG"):
                if name not in variables:
                    os.environ.pop(name, None)
            try:
                code = (module or self.module).main([platform, operation])
            except SystemExit as exit:
                code = exit.code
        return code, out.getvalue(), err.getvalue()

    def inspect(self, platform="linux"):
        with patch.dict(os.environ, self.env), patch.object(schedule, "run", self.fake):
            return schedule.inspect(platform)

    def registered_run(self, argv, directory, environment):
        """Start the registered command from its registered directory, as the scheduler would."""
        env = dict(os.environ, **self.env, **environment, PATH=f"{self.tools}:/usr/bin:/bin")
        env.pop("CARGO_TARGET_DIR", None)
        result = subprocess.run(argv, cwd=directory, env=env, capture_output=True, text=True, stdin=subprocess.DEVNULL)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        return result.stdout

    def test_a_schedule_installed_from_a_linked_worktree_follows_the_primary(self):
        code, out, err = self.schedule("linux", "install", SWEEP_MAX_SIZE="90GB")
        self.assertEqual(code, 0, err)
        runner = str(self.primary / "scripts" / "linux-cargo-sweep.sh")
        service = (self.units / "rusty-biscuit-sweep.service").read_text()
        self.assertIn(f"WorkingDirectory={self.primary}".replace("%", "%%"), service)
        self.assertIn(f'ExecStart=:/bin/bash "{runner}" run'.replace("%", "%%"), service)
        self.assertIn('Environment="SWEEP_MAX_SIZE=90GB"', service)
        self.assertTrue((self.units / "timers.target.wants" / "rusty-biscuit-sweep.timer").is_symlink())
        self.assertTrue(self.fake.active)
        self.assertIn(f"Runner: {runner}", out)
        [found] = self.inspect()
        self.assertEqual((found.argv, found.directory, found.blockers), (["/bin/bash", runner, "run"],
                                                                         str(self.primary), []))
        self.assertEqual(found.environment["SWEEP_MAX_SIZE"], "90GB")

        git(self.primary, "worktree", "remove", str(self.linked))
        self.registered_run(found.argv, found.directory, found.environment)
        log = (self.home / "state" / "rusty-biscuit-sweep.log").read_text()
        self.assertIn(f"Sweeping 1 checkout(s):\n  {self.primary}", log)
        self.assertIn("=== exit 0 ===", log)
        later = self.root / "later"
        git(self.primary, "worktree", "add", "-q", "-b", "later", str(later))
        self.registered_run(found.argv, found.directory, found.environment)
        log = (self.home / "state" / "rusty-biscuit-sweep.log").read_text()
        self.assertIn(f"Sweeping 2 checkout(s):\n  {self.primary}", log.split("=== exit 0 ===")[1])
        self.assertIn(str(later), log.split("=== exit 0 ===")[1])
        self.assertEqual(schedule.last_logged_run(self.home / "state" / "rusty-biscuit-sweep.log")[0].split(" (")[0],
                         "complete")
        # A build deferral right after that cleanup still exits 0, and the log tells it apart.
        (self.tools / "pgrep").write_text("#!/bin/sh\nexit 0\n")
        self.registered_run(found.argv, found.directory, found.environment)
        self.assertEqual(schedule.last_logged_run(self.home / "state" / "rusty-biscuit-sweep.log")[0].split(" (")[0],
                         "deferred: build processes were active")

    def test_an_outdated_primary_is_refused_before_any_scheduler_call(self):
        (self.primary / "scripts" / "sweep_scope.py").write_text("# an older revision\n")
        code, out, err = self.schedule("linux", "install")
        self.assertEqual((code, out), (1, ""))
        self.assertIn(f"sweep: {self.primary}: the primary checkout lacks the current sweep scripts "
                      "(scripts/sweep_scope.py)", err)
        self.assertIn("rerun `just install-sweep`", err)
        self.assertEqual(self.fake.calls, [])
        # A setting no scheduler can represent is refused just as early.
        (self.primary / "scripts" / "sweep_scope.py").write_text((SCRIPTS / "sweep_scope.py").read_text())
        code, _, err = self.schedule("linux", "install", SWEEP_ORPHAN_DIRS="/cache\n/other")
        self.assertEqual(code, 1)
        self.assertIn("control character", err)
        self.assertEqual(self.fake.calls, [])

    def test_an_unusable_cap_is_refused_before_any_scheduler_call_and_a_padded_one_is_trimmed(self):
        for name in ("SWEEP_MAX_SIZE", "SWEEP_HARD_MAX_SIZE"):
            with self.subTest(name=name):
                code, out, err = self.schedule("linux", "install", **{name: "120bogus"})
                self.assertEqual((code, out), (2, ""))
                self.assertIn(f"sweep: {name} must be a size cargo-sweep accepts", err)
                self.assertEqual(self.fake.calls, [])
        code, _, err = self.schedule("linux", "install", SWEEP_HARD_MAX_SIZE=" 200GB ")
        self.assertEqual(code, 0, err)
        self.assertIn('Environment="SWEEP_HARD_MAX_SIZE=200GB"',
                      (self.units / "rusty-biscuit-sweep.service").read_text())

    def legacy_timer(self, checkout):
        self.units.mkdir(parents=True, exist_ok=True)
        legacy = (f"[Service]\nType=oneshot\nWorkingDirectory={checkout}\n"
                  f"ExecStart={checkout}/scripts/linux-cargo-sweep.sh run {checkout}\n")
        (self.units / "rusty-biscuit-sweep.service").write_text(legacy)
        (self.units / "rusty-biscuit-sweep.timer").write_text("[Timer]\nOnCalendar=*-*-* 04:00:00\n")
        self.fake.loaded, self.fake.active = legacy, True
        return legacy

    def test_a_loaded_legacy_timer_with_a_missing_runner_is_blocked_then_replaced(self):
        # build-linux's case: the runner was deleted, the directory survives,
        # the manager says success, and only the journal holds the 203/EXEC.
        # The old generator wrote paths unquoted, so its checkouts had no spaces.
        survivor = self.root.parent / "survivor"
        survivor.mkdir()
        self.legacy_timer(survivor)
        self.fake.journal = JOURNAL_203
        [found] = self.inspect()
        manual = schedule.policy_environment(report.load_settings({"HOME": str(self.home)}))
        [(headline, warn, details)] = schedule.describe([found], manual)
        self.assertTrue(warn)
        self.assertEqual(headline, "Systemd timer loaded | Next Wed 2026-12-02 04:26:00 UTC | "
                                   "Last result: failed with exit status 203/EXEC")
        self.assertEqual(details[0], f"Cannot start: runner missing: {survivor}/scripts/linux-cargo-sweep.sh")
        self.assertNotIn("working directory missing", "\n".join(details))
        self.assertIn(f"Roots      {survivor} (registered explicitly; the manual preview covers every worktree)",
                      details)
        self.assertIn("Settings   SWEEP_TIME_DAYS, SWEEP_MAX_SIZE, SWEEP_HARD_MAX_SIZE, SWEEP_MIN_FREE_GIB, "
                      "SWEEP_INCREMENTAL_MAX_GIB, SWEEP_ORPHAN_DAYS, SWEEP_ORPHAN_DIRS inherited from the "
                      "scheduler: unknown", details)
        code, out, _ = self.schedule("linux", "status")
        self.assertEqual(code, 0)
        self.assertIn("Cannot start: runner missing", out)

        # A missing directory is named on its own, too.
        shutil.rmtree(survivor)
        self.assertEqual(self.inspect()[0].blockers,
                         [f"runner missing: {survivor}/scripts/linux-cargo-sweep.sh",
                          f"working directory missing: {survivor}"])

        self.assertEqual(self.schedule("linux", "install")[0], 0)
        [found] = self.inspect()
        self.assertEqual((found.directory, found.roots, found.blockers), (str(self.primary), [], []))

    # Each run's output as sweep-report.py prints it, with the exit status the runner logs.
    DEFERRED = "Sweep deferred because build processes are active."
    RUNS = {
        "complete": (["Sweeping 1 checkout(s):", "  /repo (primary)", "No passes were applied.", "Sweep complete."], 0),
        "deferred": (["Sweeping 1 checkout(s):", "  /repo (primary)", DEFERRED, "No passes were applied."], 0),
        "deferred-lost": (["Sweeping 2 checkout(s):", "  /repo (primary)", DEFERRED, "No passes were applied.",
                           "These parts were left unassessed:", "  /wt/a: the selected checkout no longer exists"], 1),
        "failed": (["Sweeping 1 checkout(s):", "Sweep failed during Artifacts older than 14 days on /repo/target: boom. "
                    "That pass may be partially applied; no further cleanup ran.", "No passes were applied."], 1),
        "unfinished": (["Sweeping 1 checkout(s):", "Passes applied:", "  incremental: /repo/target",
                        "Sweep finished, but these parts were left unassessed:", "  /repo/target: unreadable"], 1),
        "scope-error": (["sweep: /repo: not a Git checkout"], 1),
    }
    EXPECTED = {"complete": "complete", "deferred": "deferred: build processes were active",
                "deferred-lost": "incomplete: deferred, and parts were left unassessed",
                "failed": "failed during Artifacts older than 14 days", "unfinished": "incomplete: parts were left unassessed",
                "scope-error": "failed with exit status 1"}

    def write_runner_log(self, *runs, path=None):
        """A Linux runner log holding `runs` oldest first, each bracketed as the runner writes it."""
        path = path or self.home / "state" / "rusty-biscuit-sweep.log"
        path.parent.mkdir(parents=True, exist_ok=True)
        text = "".join(f"=== 2026-12-0{day}T04:00:00+00:00 ===\n" + "".join(line + "\n" for line in self.RUNS[run][0])
                       + f"=== exit {self.RUNS[run][1]} ===\n" for day, run in enumerate(runs, 1))
        path.write_text(text)
        return path

    def test_cron_status_reports_the_logged_outcome_of_the_last_run(self):
        self.fake.manager = False
        self.assertEqual(self.schedule("linux", "install")[0], 0)
        [found] = self.inspect()
        self.assertEqual((found.provider, found.last_result), ("cron", None))
        # cron itself sets no XDG_STATE_HOME and the crontab holds none, so the runner's default is under HOME.
        default = self.home / ".local" / "state" / "rusty-biscuit-sweep.log"
        self.assertEqual(found.log, str(default))
        for run, expected in self.EXPECTED.items():
            with self.subTest(run=run):
                self.write_runner_log("complete", run, path=default)
                [found] = self.inspect()
                self.assertEqual((found.last_result, found.last_logged),
                                 (f"{expected} (2026-12-02T04:00:00+00:00)", None))
                [(headline, warn, _)] = schedule.describe([found], {})
                self.assertIn(f"Last result: {expected} (2026-12-02", headline)
                self.assertEqual(warn, run != "complete")
        # A run still writing its block does not hide the last finished one.
        path = self.write_runner_log("complete", "deferred", path=default)
        path.write_text(path.read_text() + "=== 2026-12-03T04:00:00+00:00 ===\nSweeping 1 checkout(s):\n")
        self.assertEqual(self.inspect()[0].last_result,
                         "deferred: build processes were active (2026-12-02T04:00:00+00:00)")
        # An outcome line its exit status contradicts is described by the exit status alone.
        path.write_text("=== 2026-12-04T04:00:00+00:00 ===\nSweep complete.\n=== exit 3 ===\n")
        self.assertEqual(self.inspect()[0].last_result, "failed with exit status 3 (2026-12-04T04:00:00+00:00)")

    # Each fixture log block N starts at 2026-12-0N 04:00:00; a scheduler window around one of them.
    DAY_2 = ("2026-12-02T03:59:59.600000+00:00", "2026-12-02T04:21:57+00:00")
    DAY_3 = ("2026-12-03T04:00:01+00:00", "2026-12-03T04:20:00+00:00")

    def last(self, platform="linux"):
        [found] = self.inspect(platform)
        return found.last_result, found.last_logged

    def test_systemd_status_attaches_only_the_log_block_its_last_run_wrote(self):
        self.assertEqual(self.schedule("linux", "install")[0], 0)
        self.fake.exit_timestamp = "Wed 2026-12-02 04:21:57 UTC"
        self.fake.exec_window = tuple(map(usec, self.DAY_2))
        for run, expected in self.EXPECTED.items():
            with self.subTest(run=run):
                self.write_runner_log("complete", run)
                code = self.RUNS[run][1]
                self.fake.result, self.fake.exec_status = ("success", "0") if code == 0 else ("exit-code", str(code))
                self.assertEqual(self.last(), (f"{expected} (2026-12-02T04:00:00+00:00)", None))
        # A newer run that wrote no block of its own, with the same exit status as
        # an older deferral: the scheduler's result stands and the log is history.
        self.write_runner_log("complete", "deferred")
        self.fake.result, self.fake.exec_status = "success", "0"
        self.fake.exec_window = tuple(map(usec, self.DAY_3))
        older = "deferred: build processes were active (2026-12-02T04:00:00+00:00)"
        self.assertEqual(self.last(), ("success", older))
        [(headline, warn, details)] = schedule.describe(self.inspect(), {})
        self.assertTrue(headline.endswith("| Last result: success"), headline)
        self.assertIn(f"Last logged: {older}", details)
        self.assertFalse(warn)
        # A failed start, a signal, or a timeout writes no finished block, so the older one stays history.
        for result, status, shown in (("exit-code", "203", "exit-code (exit status 203)"),
                                      ("signal", "9", "signal (exit status 9)"),
                                      ("timeout", "0", "timeout (exit status 0)")):
            with self.subTest(result=result):
                self.fake.result, self.fake.exec_status = result, status
                self.assertEqual(self.last(), (shown, older))
        # Unknown process times tie no block to the run.
        self.fake.result, self.fake.exec_status, self.fake.exec_window = "success", "0", (0, 0)
        self.assertEqual(self.last(), ("success", older))
        # Without a log the scheduler's own result stands alone.
        (self.home / "state" / "rusty-biscuit-sweep.log").unlink()
        self.assertEqual(self.last(), ("success", None))

    def test_systemd_journal_fallback_attaches_only_the_log_block_its_last_run_wrote(self):
        self.assertEqual(self.schedule("linux", "install")[0], 0)
        self.write_runner_log("complete", "deferred")
        older = "deferred: build processes were active (2026-12-02T04:00:00+00:00)"
        cells = (
            ("failed start after the log", journal_run(*self.DAY_3, "203/EXEC"),
             ("failed with exit status 203/EXEC", older)),
            ("newer clean exit, no block", journal_run(*self.DAY_2) + journal_run(*self.DAY_3), ("success", older)),
            ("the run that wrote the block", journal_run(*self.DAY_2), (older, None)),
            ("start rotated out of the journal", journal_run(*self.DAY_2)[1:], ("success", older)),
            ("the original fixture without times", [*JOURNAL_203[:2], {"JOB_TYPE": "start", "JOB_RESULT": "done"}],
             ("success", older)),
        )
        for name, journal, expected in cells:
            with self.subTest(name):
                self.fake.journal = journal
                self.assertEqual(self.last(), expected)
        self.fake.journal = journal_run(*self.DAY_2)
        self.assertTrue(schedule.describe(self.inspect(), {})[0][1])
        # The log configured in the registration is the one read.
        custom = self.home / "custom.log"
        self.assertEqual(self.schedule("linux", "install", SWEEP_LOG=str(custom))[0], 0)
        self.write_runner_log("complete", "failed", path=custom)
        self.fake.journal = journal_run(*self.DAY_2, "1/FAILURE")
        self.assertEqual(self.last(), ("failed during Artifacts older than 14 days (2026-12-02T04:00:00+00:00)", None))

    def test_launchd_status_attaches_the_newest_bracketed_block_that_ended_as_launchd_reports(self):
        log = self.home / "agent.log"
        self.assertEqual(self.schedule("macos", "install", SWEEP_LOG=str(log))[0], 0)
        self.assertEqual(self.last("macos"), (None, None))
        for run, expected in self.EXPECTED.items():
            with self.subTest(run=run):
                self.write_runner_log("complete", run, path=log)
                self.fake.last_exit = str(self.RUNS[run][1])
                self.assertEqual(self.last("macos"), (f"{expected} (2026-12-02T04:00:00+00:00)", None))
        # Two failures in a row: the newest block is the last run, even one that failed before discovery.
        self.write_runner_log("unfinished", "scope-error", path=log)
        self.fake.last_exit = "1"
        self.assertEqual(self.last("macos"), ("failed with exit status 1 (2026-12-02T04:00:00+00:00)", None))
        # A run stopped before its exit line, while launchd still reports the earlier exit.
        path = self.write_runner_log("complete", path=log)
        path.write_text(path.read_text() + "=== 2026-12-02T04:00:00+00:00 ===\nSweeping 1 checkout(s):\n")
        self.fake.last_exit = "0"
        self.assertEqual(self.last("macos"), ("success", "complete (2026-12-01T04:00:00+00:00)"))
        # A job launchd could not start writes no block; the older one is history.
        self.write_runner_log("complete", path=log)
        self.fake.last_exit = "78: Function not implemented"
        self.assertEqual(self.last("macos"), ("failed with exit status 78: Function not implemented",
                                              "complete (2026-12-01T04:00:00+00:00)"))
        self.fake.last_exit = "(never exited)"
        self.assertEqual(self.last("macos"), (None, "complete (2026-12-01T04:00:00+00:00)"))
        # A log from before the runner bracketed its runs is history only, never the last result.
        legacy = [*self.RUNS["unfinished"][0], *self.RUNS["scope-error"][0]]
        log.write_text("".join(line + "\n" for line in legacy))
        self.fake.last_exit = "1"
        self.assertEqual(self.last("macos"), ("failed with exit status 1", "incomplete: parts were left unassessed"))
        log.unlink()
        self.fake.last_exit = "0"
        self.assertEqual(self.last("macos"), ("success", None))

    def test_the_macos_runner_brackets_a_run_that_fails_before_discovery(self):
        log = self.home / "agent.log"
        self.assertEqual(self.schedule("macos", "install", SWEEP_LOG=str(log))[0], 0)
        [found] = self.inspect("macos")
        self.write_runner_log("unfinished", path=log)
        (self.primary / ".git").rename(self.primary / "git-aside")
        try:
            env = dict(os.environ, **self.env, **found.environment, PATH=f"{self.tools}:/usr/bin:/bin")
            env.pop("CARGO_TARGET_DIR", None)
            done = subprocess.run(found.argv, cwd=found.directory, env=env, capture_output=True, text=True,
                                  stdin=subprocess.DEVNULL)
        finally:
            (self.primary / "git-aside").rename(self.primary / ".git")
        self.assertEqual(done.returncode, 1, done.stdout + done.stderr)
        # launchd appends the job's output to its log.
        with log.open("a") as output:
            output.write(done.stdout)
        self.assertRegex(done.stdout, r"\A=== \S+ ===\n(.+\n)+=== exit 1 ===\n\Z")
        self.assertIn("not inside a Git repository", done.stdout)
        self.fake.last_exit = "1"
        result, logged = self.last("macos")
        self.assertIsNone(logged)
        self.assertRegex(result, r"^failed with exit status 1 \(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\+00:00\)$")

    def unreadable_logs(self, path):
        """(log, OS reason) cells that exist but cannot be read: a directory always, mode 000 unless root."""
        cells = []
        path.parent.mkdir(parents=True, exist_ok=True)
        if os.geteuid() != 0:
            path.write_text("=== 2026-12-01T04:00:00+00:00 ===\nSweep complete.\n=== exit 0 ===\n")
            path.chmod(0)
            self.addCleanup(path.chmod, 0o644)
            cells.append((path, "Permission denied"))
        directory = path.parent / "log-is-a-directory"
        directory.mkdir()
        cells.append((directory, "Is a directory"))
        return cells

    def test_an_unreadable_history_is_named_beside_the_scheduler_result(self):
        # systemd: the scheduler's own result and its warning stand; the log is named with its OS reason.
        log = self.home / "state" / "rusty-biscuit-sweep.log"
        for cell, reason in self.unreadable_logs(log):
            with self.subTest(provider="systemd", log=reason):
                self.assertEqual(self.schedule("linux", "install", SWEEP_LOG=str(cell))[0], 0)
                self.fake.exit_timestamp = "Wed 2026-12-02 04:21:57 UTC"
                self.fake.exec_window = tuple(map(usec, self.DAY_2))
                for result, status, shown, warns in (("exit-code", "1", "exit-code (exit status 1)", True),
                                                     ("success", "0", "success", False)):
                    self.fake.result, self.fake.exec_status = result, status
                    [found] = self.inspect()
                    self.assertEqual((found.last_result, found.last_logged, found.history),
                                     (shown, None, [f"could not read {cell}: {reason}"]))
                    [(headline, warn, details)] = schedule.describe([found], {})
                    self.assertTrue(headline.endswith(f"| Last result: {shown}"), headline)
                    self.assertIn(f"History unavailable: could not read {cell}: {reason}", details)
                    self.assertEqual(warn, warns)
                code, out, err = self.schedule("linux", "status", SWEEP_LOG=str(cell))
                self.assertEqual((code, err), (0, ""))
                self.assertIn(f"  History unavailable: could not read {cell}: {reason}\n", out)
                self.assertNotIn("--- last run", out)
        # The journal fallback: an unreadable journal is named, and the log is still read.
        readable = self.write_runner_log("complete", path=self.home / "readable.log")
        self.assertEqual(self.schedule("linux", "install", SWEEP_LOG=str(readable))[0], 0)
        self.fake.exit_timestamp = ""
        self.fake.journal_error = (1, "Failed to open journal: Permission denied\n")
        [found] = self.inspect()
        self.assertEqual((found.last_result, found.last_logged, found.history),
                         (None, "complete (2026-12-01T04:00:00+00:00)",
                          ["could not read the user journal: Failed to open journal: Permission denied"]))
        self.fake.journal_error = None
        self.assertEqual(self.inspect()[0].history, [])

    def test_an_unreadable_history_leaves_cron_and_launchd_status_complete(self):
        log = self.home / "state" / "rusty-biscuit-sweep.log"
        cells = self.unreadable_logs(log)
        self.fake.manager = False
        for cell, reason in cells:
            with self.subTest(provider="cron", log=reason):
                self.assertEqual(self.schedule("linux", "install", SWEEP_LOG=str(cell))[0], 0)
                [found] = self.inspect()
                self.assertEqual((found.provider, found.last_result, found.history),
                                 ("cron", None, [f"could not read {cell}: {reason}"]))
                code, out, err = self.schedule("linux", "status")
                self.assertEqual((code, err), (0, ""))
                self.assertIn(f"  History unavailable: could not read {cell}: {reason}\n", out)
                self.assertNotIn("--- last run", out)
        for cell, reason in cells:
            with self.subTest(provider="launchd", log=reason):
                self.assertEqual(self.schedule("macos", "install", SWEEP_LOG=str(cell))[0], 0)
                self.fake.last_exit = "1"
                [found] = self.inspect("macos")
                self.assertEqual((found.last_result, found.last_logged, found.history),
                                 ("failed with exit status 1", None, [f"could not read {cell}: {reason}"]))
                code, out, err = self.schedule("macos", "status")
                self.assertEqual((code, err), (0, ""))
                self.assertIn("| Last result: failed with exit status 1\n", out)
                self.assertIn(f"  History unavailable: could not read {cell}: {reason}\n", out)
        # An absent log is no history, not an unreadable one.
        self.assertEqual(self.schedule("macos", "install", SWEEP_LOG=str(self.home / "absent.log"))[0], 0)
        self.assertEqual(self.inspect("macos")[0].history, [])

    def stub_tools(self, log, manager=()):
        """A PATH directory whose systemctl and busctl report a loaded timer whose last run exited 1.

        The unit registers SWEEP_LOG=`log` unless `log` is None; the user
        manager's Environment holds `manager`, or cannot be read when it is None.
        """
        stubs = self.root / "stubs"
        stubs.mkdir()
        runner = self.primary / "scripts" / "linux-cargo-sweep.sh"
        argv = ["/bin/bash", str(runner), "run"]
        service, managed = "org.freedesktop.systemd1.Service", "org.freedesktop.systemd1.Manager"
        replies = {f"{service} ExecStart": {"type": "a(sasbttttuii)",
                                            "data": [[argv[0], argv, False, 0, 0, 0, 0, 0, 0, 0]]},
                   f"{service} Environment": {"type": "as", "data": [] if log is None else [f"SWEEP_LOG={log}"]}}
        if manager is not None:
            replies[f"{managed} Environment"] = {"type": "as", "data": list(manager)}
        (stubs / "systemctl").write_text(
            "#!/bin/sh\ncase \"$2 $3\" in\n"
            "  show-environment*) exit 0 ;;\n"
            "  *.timer) echo LoadState=loaded; echo 'NextElapseUSecRealtime=Thu 2026-12-03 04:00:00 UTC' ;;\n"
            f"  *.service) echo Result=exit-code; echo ExecMainStatus=1; echo WorkingDirectory={self.primary}; "
            "echo 'ExecMainExitTimestamp=Wed 2026-12-02 04:21:57 UTC' ;;\nesac\n")
        (stubs / "busctl").write_text("#!/bin/sh\ncase \"$6 $7\" in\n" + "".join(
            f"  '{name}') printf '%s\\n' '{json.dumps(reply)}' ;;\n" for name, reply in replies.items())
            + "  *) echo \"Failed to get property $7 on interface $6: Access denied\" >&2; exit 1 ;;\nesac\n")
        (stubs / "crontab").write_text("#!/bin/sh\necho 'no crontab for fixture' >&2\nexit 1\n")
        for tool in ("systemctl", "busctl", "crontab"):
            (stubs / tool).chmod(0o755)
        return stubs

    def test_the_linux_status_wrapper_names_an_unreadable_log_and_keeps_the_last_result(self):
        log = self.home / "state" / "rusty-biscuit-sweep.log"
        stubs = None
        for cell, reason in self.unreadable_logs(log):
            with self.subTest(log=reason):
                # The registered path, not the shell's, is the one status reads and tails.
                stubs = self.stub_tools(cell) if stubs is None else stubs
                (stubs / "busctl").write_text((stubs / "busctl").read_text().replace(str(log), str(cell)))
                env = dict(os.environ, **self.env, SWEEP_LOG=str(self.home / "manual.log"),
                           PATH=f"{stubs}:/usr/bin:/bin")
                done = subprocess.run(["bash", str(self.primary / "scripts" / "linux-cargo-sweep.sh"), "status"],
                                      env=env, capture_output=True, text=True, stdin=subprocess.DEVNULL)
                self.assertEqual((done.returncode, done.stderr), (0, ""), done.stdout)
                self.assertIn("Systemd timer loaded | Next Thu 2026-12-03 04:00:00 UTC | "
                              "Last result: exit-code (exit status 1)\n", done.stdout)
                self.assertIn(f"  Log        {cell}\n", done.stdout)
                self.assertIn(f"  History unavailable: could not read {cell}: {reason}\n", done.stdout)
                self.assertEqual(done.stdout.count("History unavailable"), 1, done.stdout)
                self.assertNotIn("tail:", done.stdout)
                self.assertNotIn("--- last run", done.stdout)
        if os.geteuid() == 0:
            return
        # Control: a readable log keeps its tail, named with its source.
        cell = log
        (stubs / "busctl").write_text((stubs / "busctl").read_text().replace(str(log.parent / "log-is-a-directory"),
                                                                             str(log)))
        env = dict(os.environ, **self.env, PATH=f"{stubs}:/usr/bin:/bin")
        cell.chmod(0o644)
        done = subprocess.run(["bash", str(self.primary / "scripts" / "linux-cargo-sweep.sh"), "status"],
                              env=env, capture_output=True, text=True, stdin=subprocess.DEVNULL)
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertTrue(done.stdout.endswith(f"--- last run: Systemd timer log {cell} ---\n"
                                             "=== 2026-12-01T04:00:00+00:00 ===\n"
                                             "Sweep complete.\n=== exit 0 ===\n"), done.stdout)

    DEFERRED_DAY_2 = "deferred: build processes were active (2026-12-02T04:00:00+00:00)"

    @staticmethod
    def tail(path, count=5):
        return "".join(line + "\n" for line in path.read_text().splitlines()[-count:])

    def assert_status_reads(self, log, label, result, warns, **shell):
        """Status, run with `shell` settings, reports `result` from `log` and ends with that log's tail."""
        code, out, err = self.schedule("linux", "status", **shell)
        self.assertEqual((code, err), (0, ""))
        [headline] = [line for line in out.splitlines() if line.startswith(label)]
        self.assertTrue(headline.endswith(f"| Last result: {result}"), headline)
        self.assertIn(f"  Log        {log}\n", out)
        self.assertTrue(out.endswith(f"--- last run: {label} log {log} ---\n{self.tail(log)}"), out)
        for other in shell.values():
            self.assertNotIn(other, out)
        with patch.dict(os.environ, shell):
            [(_, warn, _)] = schedule.describe(self.inspect(), {})
        self.assertEqual(warn, warns)

    def test_cron_status_reads_the_installed_jobs_log_never_the_shells(self):
        self.fake.manager = False
        code, out, _ = self.schedule("linux", "install")
        # cron itself sets no XDG_STATE_HOME and the crontab holds none, so the runner's default is under HOME.
        default = self.home / ".local" / "state" / "rusty-biscuit-sweep.log"
        self.assertEqual(code, 0)
        self.assertIn(f"Log: {default}\n", out)
        self.write_runner_log("complete", "deferred", path=default)
        manual = self.write_runner_log("complete", "deferred", "complete", path=self.home / "manual.log")
        for shell in ({}, {"SWEEP_LOG": str(manual)}, {"XDG_STATE_HOME": str(self.home / "elsewhere")}):
            with self.subTest(shell=shell):
                self.assert_status_reads(default, "Cron entry", self.DEFERRED_DAY_2, True, **shell)
        # An override given at install moves the job's log, and status follows it.
        custom = self.write_runner_log("deferred", "complete", path=self.home / "custom.log")
        code, out, _ = self.schedule("linux", "install", SWEEP_LOG=str(custom))
        self.assertEqual(code, 0)
        self.assertIn(f"Log: {custom}\n", out)
        self.assert_status_reads(custom, "Cron entry", "complete (2026-12-02T04:00:00+00:00)", False)
        # A legacy entry names no log, so the runner's default applies.
        self.fake.crontab = f"{schedule.CRON_MARKER}\n0 4 * * * /a/scripts/linux-cargo-sweep.sh run /a\n"
        self.assertEqual(self.inspect()[0].log, str(default))

    # The settings cron passes the job, one per variable the runner reads its log from, each quoted around a space.
    CRON_WIDE = {"SWEEP_LOG": ('SWEEP_LOG = "{}"', ("job logs", "cron.log"), ()),
                 "XDG_STATE_HOME": ("XDG_STATE_HOME='{}'", ("job state",), ("rusty-biscuit-sweep.log",)),
                 "HOME": ('HOME="{}"', ("other home",), (".local", "state", "rusty-biscuit-sweep.log"))}

    def cron_wide(self, name):
        """(the crontab line setting `name`, the log the job then writes)."""
        line, value, under = self.CRON_WIDE[name]
        value = self.root.joinpath(*value)
        return line.format(value), value.joinpath(*under)

    def test_cron_status_reads_the_log_the_crontabs_own_settings_name(self):
        self.fake.manager = False
        default = self.write_runner_log("complete", "deferred", path=self.home / ".local" / "state"
                                        / "rusty-biscuit-sweep.log")
        for name in self.CRON_WIDE:
            with self.subTest(name=name):
                setting, log = self.cron_wide(name)
                custom = self.write_runner_log("deferred", "complete", path=log)
                kept = ["MAILTO=me@example.com", setting, "15 3 * * * /usr/bin/true backup"]
                self.fake.crontab = "\n".join([*kept, ""])
                code, out, err = self.schedule("linux", "install")
                self.assertEqual((code, err), (0, ""))
                # The settings stay above the appended entry, so the job inherits them.
                lines = self.fake.crontab.split("\n")
                self.assertEqual((lines[:3], lines[3]), (kept, schedule.CRON_MARKER))
                self.assertIn(f"Log: {custom}\n", out)
                # Its Log row, its tail, its headline, and the warning all follow that log, not the default.
                self.assert_status_reads(custom, "Cron entry", "complete (2026-12-02T04:00:00+00:00)", False)
                self.assertNotIn(str(default), self.schedule("linux", "status")[1])

    def test_cron_settings_reach_the_entry_as_cron_reads_them(self):
        self.fake.manager = False
        self.assertEqual(self.schedule("linux", "install")[0], 0)
        managed = self.fake.crontab.rstrip("\n").split("\n")
        default = str(self.home / ".local" / "state" / "rusty-biscuit-sweep.log")
        state = str(self.root / "st ate" / "rusty-biscuit-sweep.log")
        cells = {"a setting below the entry": ([], ["SWEEP_LOG=/below.log"], default),
                 "a later setting overrides an earlier one": (["SWEEP_LOG=/a.log", "SWEEP_LOG=/b.log"], [], "/b.log"),
                 "blanks around = and an unquoted value with a space": (["  SWEEP_LOG\t =  /x y.log  "], [], "/x y.log"),
                 "a single-quoted name and value": (["'SWEEP_LOG'='/q l.log'"], [], "/q l.log"),
                 # The quoted value keeps its leading blank, so it is relative: the job opens it in its checkout.
                 "a double-quoted name and value": (['"SWEEP_LOG" = " /q d.log "'], [],
                                                    str(self.primary) + "/ /q d.log "),
                 "comments and blank lines": (["# SWEEP_LOG=/comment.log", "", "   # SWEEP_LOG=/c.log"], [], default),
                 "a schedule line holding =": (["30 2 * * * env SWEEP_LOG=/s.log /bin/true",
                                                "@daily SWEEP_LOG=/d.log /bin/true"], [], default),
                 "an unterminated quote": (['SWEEP_LOG="/u.log'], [], default),
                 "an empty SWEEP_LOG": ([f"XDG_STATE_HOME={state[:-24]}", "SWEEP_LOG="], [], state),
                 "an empty quoted SWEEP_LOG": ([f"XDG_STATE_HOME={state[:-24]}", 'SWEEP_LOG=""'], [], state),
                 "an empty SWEEP_LOG alone": (["SWEEP_LOG="], [], default),
                 "a legacy entry": ([f"XDG_STATE_HOME={state[:-24]}",
                                     "0 4 * * * /a/scripts/linux-cargo-sweep.sh run /a"], None, state)}
        for cell, (above, below, log) in cells.items():
            with self.subTest(cell=cell):
                self.fake.crontab = "\n".join([*above, *(managed if below is not None else []), *(below or []), ""])
                [found] = self.inspect()
                self.assertEqual((found.log, found.history), (log, []))

    def test_cron_inline_settings_override_the_crontabs(self):
        self.fake.manager = False
        inline = self.write_runner_log("complete", "complete", path=self.home / "inline logs" / "job.log")
        wide = self.write_runner_log("complete", "deferred", path=self.root / "job logs" / "cron.log")
        for name in ("SWEEP_LOG", "XDG_STATE_HOME"):
            with self.subTest(name=name):
                self.fake.crontab = f"{self.cron_wide(name)[0]}\nSWEEP_TIME_DAYS=1\n"
                code, out, _ = self.schedule("linux", "install", SWEEP_LOG=str(inline))
                self.assertEqual(code, 0)
                self.assertIn(f"Log: {inline}\n", out)
                self.assert_status_reads(inline, "Cron entry", "complete (2026-12-02T04:00:00+00:00)", False)
                self.assertNotIn(str(wide), self.schedule("linux", "status")[1])
                # Every policy knob is set inline too, so a crontab-wide one never reaches the job or its settings.
                [found] = self.inspect()
                [(_, _, details)] = schedule.describe([found], found.environment)
                self.assertFalse([detail for detail in details if "inherited" in detail or "=1 " in detail], details)

    def test_the_linux_status_wrapper_reads_the_cron_log_the_crontab_names(self):
        stubs = self.root / "stubs"
        stubs.mkdir()
        setting, log = self.cron_wide("XDG_STATE_HOME")
        custom = self.write_runner_log("deferred", "complete", path=log)
        default = self.write_runner_log("complete", "deferred", path=self.home / ".local" / "state"
                                        / "rusty-biscuit-sweep.log")
        runner = str(self.primary / "scripts" / "linux-cargo-sweep.sh")
        entry = schedule.cron_entry(str(self.primary), runner, {knob: "1" for knob in schedule.KNOBS})
        crontab = self.root / "crontab.txt"
        crontab.write_text(f"MAILTO=me@example.com\n{setting}\n{schedule.CRON_MARKER}\n{entry}\n")
        # No user manager answers, so status reads cron.
        (stubs / "systemctl").write_text("#!/bin/sh\necho 'Failed to connect to bus: No medium found' >&2\nexit 1\n")
        (stubs / "crontab").write_text(f"#!/bin/sh\n[ \"$1\" = -l ] && exec cat {shlex.quote(str(crontab))}\nexit 1\n")
        for tool in ("systemctl", "crontab"):
            (stubs / tool).chmod(0o755)
        env = dict(os.environ, **self.env, PATH=f"{stubs}:/usr/bin:/bin")
        env.pop("SWEEP_LOG", None)
        done = subprocess.run(["bash", runner, "status"], env=env, capture_output=True, text=True,
                              stdin=subprocess.DEVNULL)
        self.assertEqual((done.returncode, done.stderr), (0, ""), done.stdout)
        self.assertIn("Cron entry loaded | Next daily at 04:00 | Last result: complete (2026-12-02T04:00:00+00:00)\n",
                      done.stdout)
        self.assertIn(f"  Log        {custom}\n", done.stdout)
        self.assertTrue(done.stdout.endswith(f"--- last run: Cron entry log {custom} ---\n{self.tail(custom)}"),
                        done.stdout)
        self.assertNotIn(str(default), done.stdout)
        preview = subprocess.run(["bash", str(self.primary / "scripts" / "sweep.sh"), "--status"], cwd=self.primary,
                                 env=dict(env, PATH=f"{stubs}:{self.tools}:/usr/bin:/bin", SWEEP_STATUS_RENDER="plain"),
                                 capture_output=True, text=True, stdin=subprocess.DEVNULL)
        self.assertEqual(preview.returncode, 0, preview.stdout + preview.stderr)
        self.assertIn("Schedule: Cron entry loaded | Next daily at 04:00 | "
                      "Last result: complete (2026-12-02T04:00:00+00:00)\n", preview.stdout)
        self.assertIn(f"    Log        {custom}\n", preview.stdout)
        self.assertNotIn(str(default), preview.stdout)

    def test_systemd_status_resolves_the_log_from_the_registration_and_its_manager(self):
        code, out, _ = self.schedule("linux", "install")
        # The fixture's manager passes XDG_STATE_HOME to the job.
        default = self.home / "state" / "rusty-biscuit-sweep.log"
        self.assertEqual(code, 0)
        self.assertIn(f"Log: {default}\n", out)
        self.fake.exit_timestamp = "Wed 2026-12-02 04:21:57 UTC"
        self.fake.exec_window = tuple(map(usec, self.DAY_2))
        self.write_runner_log("complete", "deferred")
        # The manual log's block 2 starts at the same time, inside the scheduler's window.
        manual = self.write_runner_log("complete", "complete", path=self.home / "manual.log")
        for shell in ({}, {"SWEEP_LOG": str(manual)}):
            with self.subTest(shell=shell):
                self.assert_status_reads(default, "Systemd timer", self.DEFERRED_DAY_2, True, **shell)
        # A manager without XDG_STATE_HOME leaves the runner's default under HOME, whatever the shell says.
        self.fake.manager_environment = {"HOME": str(self.home)}
        self.assertEqual(self.inspect()[0].log, str(self.home / ".local" / "state" / "rusty-biscuit-sweep.log"))
        # A SWEEP_LOG the manager passes reaches the job; one the unit registers wins over it.
        self.fake.manager_environment = {"SWEEP_LOG": str(manual)}
        self.assertEqual(self.last(), ("complete (2026-12-02T04:00:00+00:00)", None))
        custom = self.write_runner_log("complete", "failed", path=self.home / "custom.log")
        self.assertEqual(self.schedule("linux", "install", SWEEP_LOG=str(custom))[0], 0)
        self.assertEqual(self.inspect()[0].log, str(custom))
        self.assertEqual(self.last(), ("failed during Artifacts older than 14 days (2026-12-02T04:00:00+00:00)", None))
        # An environment that cannot be read leaves the log unknown rather than guessed.
        with patch.object(schedule, "_bus_environment", side_effect=ValueError("Environment: not an array")):
            [found] = self.inspect()
        self.assertEqual((found.log, found.last_result, found.last_logged), (None, "success", None))
        self.assertIn("the log path is unknown: the registered environment could not be read", found.history)
        self.assertNotIn("  Log ", "\n".join(schedule.describe([found], {})[0][2]))
        self.assertEqual(schedule.history_tails([found]), [])

    MANAGER_UNREADABLE = ("the log path is unknown: could not read the systemd user manager's environment: "
                          "Failed to get property Environment on interface org.freedesktop.systemd1.Manager: "
                          "Access denied")

    def assert_no_log_shown(self, found):
        """`found` names no log: no Log row, no Last logged, and nothing tailed."""
        [(_, _, details)] = schedule.describe([found], {})
        self.assertFalse([line for line in details if line.startswith(("Log ", "Last logged"))], details)
        self.assertEqual(schedule.history_tails([found]), [])

    def test_an_unreadable_manager_environment_leaves_the_systemd_log_unknown(self):
        self.assertEqual(self.schedule("linux", "install")[0], 0)
        self.fake.exit_timestamp = "Wed 2026-12-02 04:21:57 UTC"
        self.fake.exec_window = tuple(map(usec, self.DAY_2))
        # The default log holds a complete run; the manager points the job at a custom log whose run deferred.
        default = self.write_runner_log("complete", "complete")
        custom = self.write_runner_log("complete", "deferred", path=self.home / "custom.log")
        self.fake.manager_environment = {"HOME": str(self.home), "SWEEP_LOG": str(custom)}
        [found] = self.inspect()
        self.assertEqual((found.log, found.last_result, found.history), (str(custom), self.DEFERRED_DAY_2, []))

        self.fake.fail.add("manager-environment")
        [found] = self.inspect()
        # The scheduler's own result stays; the log is neither guessed nor read.
        self.assertEqual((found.log, found.last_result, found.last_logged), (None, "success", None))
        self.assertEqual((found.history, found.problems), ([self.MANAGER_UNREADABLE], []))
        self.assert_no_log_shown(found)
        code, out, err = self.schedule("linux", "status")
        self.assertEqual((code, err), (0, ""))
        self.assertIn("Systemd timer loaded | Next Wed 2026-12-02 04:26:00 UTC | Last result: success\n", out)
        self.assertIn(f"  History unavailable: {self.MANAGER_UNREADABLE}\n", out)
        for absent in ("--- last run", "Last logged", "  Log ", str(default), str(custom)):
            self.assertNotIn(absent, out)
        # The registration still verifies, so install succeeds and says the log is unknown.
        code, out, err = self.schedule("linux", "install")
        self.assertEqual(code, 0, err)
        self.assertIn("\nLog: unknown\n", out)

        # Control: a SWEEP_LOG the unit registers needs nothing from the manager.
        code, out, err = self.schedule("linux", "install", SWEEP_LOG=str(custom))
        self.assertEqual(code, 0, err)
        self.assertIn(f"\nLog: {custom}\n", out)
        [found] = self.inspect()
        self.assertEqual((found.log, found.last_result, found.history), (str(custom), self.DEFERRED_DAY_2, []))
        # Control: an unreadable unit environment is still named as that, whatever the manager.
        with patch.object(schedule, "_bus_environment", side_effect=ValueError("Environment: not an array")):
            [found] = self.inspect()
        self.assertEqual((found.log, found.last_result), (None, "success"))
        self.assertEqual(found.history, ["the log path is unknown: the registered environment could not be read"])

        # Each name the runner reads is taken from the unit when it sets it, even empty, and is unknown otherwise.
        state = self.home / "unit state"
        for settings, expected in (
                ({"SWEEP_LOG": "", "XDG_STATE_HOME": str(state)}, str(state / "rusty-biscuit-sweep.log")),
                ({"SWEEP_LOG": "", "XDG_STATE_HOME": "", "HOME": str(state)},
                 str(state / ".local" / "state" / "rusty-biscuit-sweep.log")),
                ({"XDG_STATE_HOME": str(state)}, None),
                ({"SWEEP_LOG": ""}, None),
                ({"SWEEP_LOG": "", "XDG_STATE_HOME": ""}, None)):
            with self.subTest(unit=settings):
                self.fake.loaded = schedule.systemd_units(str(self.primary), "/r", settings)[0]
                [found] = self.inspect()
                self.assertEqual(found.log, expected)
                self.assertEqual(found.history, [] if expected else [self.MANAGER_UNREADABLE])

    def test_the_manager_environment_reply_is_validated_before_it_names_the_log(self):
        self.assertEqual(self.schedule("linux", "install")[0], 0)
        valid = {"type": "as", "data": [f"HOME={self.home}"]}
        cells = [
            ((1, "", "Failed to connect to bus: Permission denied\n"), "Failed to connect to bus: Permission denied"),
            ((0, '{"type":', ""), "Expecting value"),
            ((0, '{"type":"as","data":[],"data":[]}', ""), "duplicate key"),
            ((0, json.dumps(valid) + "x", ""), "Extra data"),
            ((0, json.dumps({"type": "a{ss}", "data": []}), ""), "Environment.type: expected as..."),
            ((0, json.dumps({"data": []}), ""), "Environment.type"),
            ((0, json.dumps({"type": "as"}), ""), "Environment: the reply has no data member"),
            ((0, json.dumps({"type": "as", "data": f"HOME={self.home}"}), ""), "Environment.data: not an array"),
            ((0, json.dumps({"type": "as", "data": [f"HOME={self.home}", 5]}), ""),
             "Environment.data[1]: not a NAME=value string"),
            ((0, json.dumps({"type": "as", "data": ["HOME"]}), ""), "Environment.data[0]: not a NAME=value string"),
        ]
        prefix = "the log path is unknown: could not read the systemd user manager's environment: "
        for reply, problem in cells:
            with self.subTest(reply=reply), patch.object(self.fake, "manager_bus", lambda name, reply=reply: reply):
                [found] = self.inspect()
                self.assertEqual((found.loaded, found.log, found.problems), (True, None, []))
                [history] = found.history
                self.assertTrue(history.startswith(prefix), history)
                self.assertIn(problem, history)
                self.assert_no_log_shown(found)
        # An empty environment is a known one: the runner's defaults apply under this account's home.
        with patch.object(self.fake, "manager_bus", lambda name: (0, json.dumps({"type": "as", "data": []}), "")):
            [found] = self.inspect()
        self.assertEqual((found.log, found.history),
                         (str(self.home / ".local" / "state" / "rusty-biscuit-sweep.log"), []))

    def test_manager_environment_values_with_spaces_name_the_systemd_log(self):
        # The fake's show-environment shell-escapes these as systemctl does; the structured property does not.
        spaced = self.root / "sweep logs"
        runs = {"SWEEP_LOG": (spaced / "job.log", {"SWEEP_LOG": str(spaced / "job.log")}),
                "XDG_STATE_HOME": (spaced / "state dir" / "rusty-biscuit-sweep.log",
                                   {"XDG_STATE_HOME": str(spaced / "state dir")}),
                "HOME": (spaced / "home dir" / ".local" / "state" / "rusty-biscuit-sweep.log",
                         {"HOME": str(spaced / "home dir")})}
        for name, (log, environment) in runs.items():
            with self.subTest(name=name):
                self.fake.manager_environment = environment
                self.write_runner_log("complete", "deferred", path=log)
                code, out, err = self.schedule("linux", "install")
                self.assertEqual(code, 0, err)
                self.assertIn(f"\nLog: {log}\n", out)
                [found] = self.inspect()
                self.assertEqual((found.log, found.last_logged, found.history), (str(log), self.DEFERRED_DAY_2, []))
                self.assertEqual(schedule.history_tails([found])[0], f"--- last run: Systemd timer log {log} ---")

    def test_an_unloaded_unit_reads_its_log_from_an_answering_manager_only(self):
        self.assertEqual(self.schedule("linux", "install")[0], 0)
        # The unit files remain, but the manager no longer has the timer loaded.
        self.fake.loaded = None
        custom = self.home / "manager.log"
        self.fake.manager_environment = {"SWEEP_LOG": str(custom)}
        [found] = self.inspect()
        self.assertEqual((found.loaded, found.log, found.history), (False, str(custom), []))
        self.fake.fail.add("manager-environment")
        [found] = self.inspect()
        self.assertEqual((found.loaded, found.log, found.history), (False, None, [self.MANAGER_UNREADABLE]))
        # No user manager: nothing is inherited, so the runner's defaults name the log.
        self.fake.manager = False
        [found] = self.inspect()
        self.assertEqual((found.log, found.history),
                         (str(self.home / ".local" / "state" / "rusty-biscuit-sweep.log"), []))

    def test_the_linux_status_wrapper_names_an_unreadable_manager_environment(self):
        default = self.write_runner_log("complete", "complete")
        stubs = self.stub_tools(None, manager=None)
        env = dict(os.environ, **self.env, PATH=f"{stubs}:/usr/bin:/bin")
        done = subprocess.run(["bash", str(self.primary / "scripts" / "linux-cargo-sweep.sh"), "status"],
                              env=env, capture_output=True, text=True, stdin=subprocess.DEVNULL)
        self.assertEqual((done.returncode, done.stderr), (0, ""), done.stdout)
        self.assertIn("Last result: exit-code (exit status 1)\n", done.stdout)
        self.assertIn(f"  History unavailable: {self.MANAGER_UNREADABLE}\n", done.stdout)
        for absent in ("--- last run", "Last logged", "  Log ", str(default)):
            self.assertNotIn(absent, done.stdout)
        # The manual preview's schedule section reports the same registration.
        preview = subprocess.run(["bash", str(self.primary / "scripts" / "sweep.sh"), "--status"], cwd=self.primary,
                                 env=dict(env, PATH=f"{stubs}:{self.tools}:/usr/bin:/bin", SWEEP_STATUS_RENDER="plain"),
                                 capture_output=True, text=True, stdin=subprocess.DEVNULL)
        self.assertEqual(preview.returncode, 0, preview.stdout + preview.stderr)
        self.assertIn("Schedule: Systemd timer loaded | Next Thu 2026-12-03 04:00:00 UTC | "
                      "Last result: exit-code (exit status 1)\n", preview.stdout)
        self.assertIn(f"    History unavailable: {self.MANAGER_UNREADABLE}\n", preview.stdout)
        for absent in ("Last logged", "    Log ", str(default)):
            self.assertNotIn(absent, preview.stdout)
        # Control: the manager's SWEEP_LOG, spaces and all, names the log status tails.
        spaced = self.write_runner_log("complete", "deferred", path=self.root / "sweep logs" / "job.log")
        busctl = (stubs / "busctl").read_text()
        (stubs / "busctl").write_text(busctl.replace(
            "  *)", f"  'org.freedesktop.systemd1.Manager Environment') printf '%s\\n' "
                    f"'{json.dumps({'type': 'as', 'data': [f'SWEEP_LOG={spaced}']})}' ;;\n  *)"))
        done = subprocess.run(["bash", str(self.primary / "scripts" / "linux-cargo-sweep.sh"), "status"],
                              env=env, capture_output=True, text=True, stdin=subprocess.DEVNULL)
        self.assertEqual((done.returncode, done.stderr), (0, ""), done.stdout)
        self.assertIn(f"  Log        {spaced}\n", done.stdout)
        self.assertTrue(done.stdout.endswith(f"--- last run: Systemd timer log {spaced} ---\n{self.tail(spaced)}"),
                        done.stdout)

    def test_linux_status_tails_each_registered_log_under_its_registration(self):
        runner = str(self.primary / "scripts" / "linux-cargo-sweep.sh")
        timer_log = self.write_runner_log("complete", "deferred", path=self.home / "timer.log")
        cron_log = self.write_runner_log("deferred", "complete", path=self.home / "cron.log")
        self.assertEqual(self.schedule("linux", "install", SWEEP_LOG=str(timer_log))[0], 0)
        for log, tails in ((cron_log, [("Systemd timer", timer_log), ("Cron entry", cron_log)]),
                           (timer_log, [("Systemd timer, Cron entry", timer_log)])):
            with self.subTest(cron=log.name):
                entry = schedule.cron_entry(str(self.primary), runner, {"SWEEP_LOG": str(log)})
                self.fake.crontab = f"{schedule.CRON_MARKER}\n{entry}\n"
                code, out, _ = self.schedule("linux", "status", SWEEP_LOG=str(self.home / "manual.log"))
                self.assertEqual(code, 0)
                expected = "".join(f"--- last run: {label} log {path} ---\n{self.tail(path)}" for label, path in tails)
                self.assertTrue(out.endswith(expected), out)

    def test_the_linux_status_wrapper_tails_the_registered_log_not_the_shells(self):
        registered = self.write_runner_log("complete", "deferred", path=self.home / "registered.log")
        manual = self.write_runner_log("deferred", "complete", path=self.home / "manual.log")
        stubs = self.stub_tools(registered)
        env = dict(os.environ, **self.env, SWEEP_LOG=str(manual), PATH=f"{stubs}:/usr/bin:/bin")
        done = subprocess.run(["bash", str(self.primary / "scripts" / "linux-cargo-sweep.sh"), "status"],
                              env=env, capture_output=True, text=True, stdin=subprocess.DEVNULL)
        self.assertEqual((done.returncode, done.stderr), (0, ""), done.stdout)
        self.assertIn("| Last result: exit-code (exit status 1)\n", done.stdout)
        self.assertIn(f"  Last logged: {self.DEFERRED_DAY_2}\n", done.stdout)
        self.assertTrue(done.stdout.endswith(f"--- last run: Systemd timer log {registered} ---\n"
                                             f"{self.tail(registered)}"), done.stdout)
        self.assertNotIn("Sweep complete.", done.stdout)
        self.assertNotIn(str(manual), done.stdout)

    def test_launchd_status_without_a_stdout_path_never_reads_the_shells_log(self):
        log = self.write_runner_log("complete", path=self.home / "agent.log")
        self.assertEqual(self.schedule("macos", "install", SWEEP_LOG=str(log))[0], 0)
        self.fake.stdout, self.fake.last_exit = None, "1"
        with patch.dict(os.environ, SWEEP_LOG=str(log)):
            [found] = self.inspect("macos")
        self.assertEqual((found.log, found.last_result, found.last_logged),
                         (None, "failed with exit status 1", None))
        self.assertEqual(found.history, ["the loaded job has no stdout path, so launchd keeps no log of its runs"])

    # Each variable the runner reads its log from, set to a relative value: (value, the log under the job's directory).
    RELATIVE = {"SWEEP_LOG": ("logs/job.log", ("logs", "job.log")),
                "XDG_STATE_HOME": ("logs", ("logs", "rusty-biscuit-sweep.log")),
                "HOME": ("logs", ("logs", ".local", "state", "rusty-biscuit-sweep.log"))}
    COMPLETE_DAY_2 = "complete (2026-12-02T04:00:00+00:00)"

    def from_linked(self):
        """Run the rest of the test from the linked worktree, as status run there would."""
        self.addCleanup(os.chdir, os.getcwd())
        os.chdir(self.linked)

    def relative_logs(self, parts):
        """(the job's log under the primary, whose last run completed; a decoy at the same relative path in the
        linked worktree, whose last run deferred)."""
        job = self.write_runner_log("complete", "complete", path=self.primary.joinpath(*parts))
        decoy = self.write_runner_log("complete", "deferred", path=self.linked.joinpath(*parts))
        return job, decoy

    def assert_reads_job_log(self, found, log, label, result=COMPLETE_DAY_2):
        """`found` names `log` and reports `result` from it in its detail and tail; the decoy appears nowhere."""
        self.assertEqual((found.log, found.history, found.last_result), (str(log), [], result))
        [(headline, _, details)] = schedule.describe([found], {})
        self.assertTrue(headline.endswith(f"| Last result: {result}"), headline)
        self.assertIn(f"Log        {log}", details)
        self.assertEqual(schedule.history_tails([found])[0], f"--- last run: {label} log {log} ---")

    def test_a_relative_systemd_log_is_read_in_the_jobs_checkout_never_the_inspecting_one(self):
        self.from_linked()
        runner = str(self.primary / "scripts" / "linux-cargo-sweep.sh")
        self.assertEqual(self.schedule("linux", "install")[0], 0)
        installed = self.fake.loaded
        self.fake.exit_timestamp = "Wed 2026-12-02 04:21:57 UTC"
        self.fake.exec_window = tuple(map(usec, self.DAY_2))
        for name, (value, parts) in self.RELATIVE.items():
            job, decoy = self.relative_logs(parts)
            # The unit registers it; the names before it are set empty so the manager's do not apply.
            unit = {**{other: "" for other in list(self.RELATIVE)[:list(self.RELATIVE).index(name)]}, name: value}
            with self.subTest(source="unit", name=name):
                self.fake.loaded = schedule.systemd_units(str(self.primary), runner, unit)[0]
                [found] = self.inspect()
                self.assert_reads_job_log(found, job, "Systemd timer")
            with self.subTest(source="unloaded unit file", name=name):
                (self.units / "rusty-biscuit-sweep.service").write_text(self.fake.loaded)
                self.fake.loaded = None
                [found] = self.inspect()
                # Nothing runs it now, so no history is read, but its log is still the job's file.
                self.assertEqual((found.loaded, found.log, found.history), (False, str(job), []))
            with self.subTest(source="manager", name=name):
                (self.units / "rusty-biscuit-sweep.service").write_text(installed)
                self.fake.loaded = installed
                self.fake.manager_environment = {name: value}
                [found] = self.inspect()
                self.assert_reads_job_log(found, job, "Systemd timer")
                self.fake.loaded = None
                [found] = self.inspect()
                self.assertEqual((found.loaded, found.log, found.history), (False, str(job), []))
                self.fake.loaded = installed
                self.fake.manager_environment = {"HOME": str(self.home)}
            for path in (job, decoy):
                path.unlink()
        # The real runner, started from the linked worktree, writes the relative log in its own checkout.
        self.registered_run(["/bin/bash", runner, "run"], self.linked, {"SWEEP_LOG": "logs/real.log"})
        self.assertTrue((self.primary / "logs" / "real.log").read_text().endswith("=== exit 0 ===\n"))
        self.assertFalse((self.linked / "logs" / "real.log").exists())

    def test_a_relative_cron_log_is_read_in_the_jobs_checkout_never_the_inspecting_one(self):
        self.from_linked()
        self.fake.manager = False
        runner = str(self.primary / "scripts" / "linux-cargo-sweep.sh")
        for name, (value, parts) in self.RELATIVE.items():
            job, decoy = self.relative_logs(parts)
            entry = schedule.cron_entry(str(self.primary), runner, {})
            for source, crontab in (
                    ("inline", f"{schedule.CRON_MARKER}\n{schedule.cron_entry(str(self.primary), runner, {name: value})}\n"),
                    ("crontab-wide", f"{name}={value}\n{schedule.CRON_MARKER}\n{entry}\n")):
                with self.subTest(source=source, name=name):
                    self.fake.crontab = crontab
                    [found] = self.inspect()
                    self.assert_reads_job_log(found, job, "Cron entry")
                    # Without the job's log the deferral beside the inspecting checkout is still not its history.
                    job.rename(job.with_name("aside"))
                    [found] = self.inspect()
                    self.assertEqual((found.log, found.last_result), (str(job), None))
                    job.with_name("aside").rename(job)
            for path in (job, decoy):
                path.unlink()

    def test_a_legacy_relative_log_is_read_in_its_working_directory_or_left_unknown(self):
        self.from_linked()
        # A legacy unit with explicit roots stays in its working directory, not the runner's checkout.
        legacy = self.root / "legacy dir"
        job = self.write_runner_log("complete", "complete", path=legacy / "logs" / "job.log")
        self.write_runner_log("complete", "deferred", path=self.primary / "logs" / "job.log")
        self.write_runner_log("complete", "deferred", path=self.linked / "logs" / "job.log")
        runner = self.primary / "scripts" / "linux-cargo-sweep.sh"
        self.legacy_timer(self.primary)
        self.fake.loaded = (f"[Service]\nType=oneshot\nWorkingDirectory={legacy}\nEnvironment=SWEEP_LOG=logs/job.log\n"
                            f'ExecStart="{runner}" run "{self.primary}"\n')
        self.fake.exit_timestamp = "Wed 2026-12-02 04:21:57 UTC"
        self.fake.exec_window = tuple(map(usec, self.DAY_2))
        [found] = self.inspect()
        self.assertEqual(found.roots, [str(self.primary)])
        self.assert_reads_job_log(found, job, "Systemd timer")
        # A legacy cron line names no directory, so its relative log is unknown and nothing is read.
        self.fake.manager = False
        self.fake.crontab = (f"SWEEP_LOG=logs/job.log\n{schedule.CRON_MARKER}\n"
                             "0 4 * * * /a/scripts/linux-cargo-sweep.sh run /a\n")
        [found] = [entry for entry in self.inspect() if entry.provider == "cron"]
        self.assertEqual((found.log, found.last_result, found.last_logged), (None, None, None))
        self.assertEqual(found.history, ["the log path is unknown: logs/job.log is relative and the job runs with "
                                         "explicit roots from its working directory, which the registration does "
                                         "not name as an absolute path"])
        self.assert_no_log_shown(found)

    def test_the_linux_status_wrapper_and_preview_from_a_linked_worktree_read_the_jobs_relative_log(self):
        job, decoy = self.relative_logs(("logs", "sweep.log"))
        stubs = self.root / "stubs"
        stubs.mkdir()
        entry = schedule.cron_entry(str(self.primary), str(self.primary / "scripts" / "linux-cargo-sweep.sh"),
                                    {"SWEEP_LOG": "logs/sweep.log"})
        crontab = self.root / "crontab.txt"
        crontab.write_text(f"{schedule.CRON_MARKER}\n{entry}\n")
        (stubs / "systemctl").write_text("#!/bin/sh\necho 'Failed to connect to bus: No medium found' >&2\nexit 1\n")
        (stubs / "crontab").write_text(f"#!/bin/sh\n[ \"$1\" = -l ] && exec cat {shlex.quote(str(crontab))}\nexit 1\n")
        for tool in ("systemctl", "crontab"):
            (stubs / tool).chmod(0o755)
        env = dict(os.environ, **self.env, PATH=f"{stubs}:/usr/bin:/bin")
        env.pop("SWEEP_LOG", None)
        done = subprocess.run(["bash", str(self.linked / "scripts" / "linux-cargo-sweep.sh"), "status"],
                              cwd=self.linked, env=env, capture_output=True, text=True, stdin=subprocess.DEVNULL)
        self.assertEqual((done.returncode, done.stderr), (0, ""), done.stdout)
        self.assertIn(f"Cron entry loaded | Next daily at 04:00 | Last result: {self.COMPLETE_DAY_2}\n", done.stdout)
        self.assertIn(f"  Log        {job}\n", done.stdout)
        self.assertTrue(done.stdout.endswith(f"--- last run: Cron entry log {job} ---\n{self.tail(job)}"), done.stdout)
        self.assertNotIn("deferred", done.stdout)
        preview = subprocess.run(["bash", str(self.linked / "scripts" / "sweep.sh"), "--status"], cwd=self.linked,
                                 env=dict(env, PATH=f"{stubs}:{self.tools}:/usr/bin:/bin", SWEEP_STATUS_RENDER="plain"),
                                 capture_output=True, text=True, stdin=subprocess.DEVNULL)
        self.assertEqual(preview.returncode, 0, preview.stdout + preview.stderr)
        self.assertIn(f"Schedule: Cron entry loaded | Next daily at 04:00 | Last result: {self.COMPLETE_DAY_2}\n",
                      preview.stdout)
        self.assertIn(f"    Log        {job}\n", preview.stdout)
        self.assertNotIn(str(decoy), preview.stdout)

    def test_a_relative_launchd_stdout_path_is_read_in_the_jobs_working_directory(self):
        self.from_linked()
        self.assertEqual(self.schedule("macos", "install")[0], 0)
        job, decoy = self.relative_logs(("logs", "job.log"))
        self.fake.stdout, self.fake.last_exit = "logs/job.log", "0"
        [found] = self.inspect("macos")
        self.assert_reads_job_log(found, job, "Launch agent")
        # A pre-bracket log is read from the same file.
        job.write_text("Sweeping 1 checkout(s):\nSweep complete.\n")
        decoy.write_text("Sweeping 1 checkout(s):\n" + self.DEFERRED + "\n")
        [found] = self.inspect("macos")
        self.assertEqual((found.last_result, found.last_logged), ("success", "complete"))
        # Without a working directory the relative path names no known file, so nothing is read.
        domain, argv, _, environment = self.fake.agent
        self.fake.agent = (domain, argv, None, environment)
        [found] = self.inspect("macos")
        self.assertEqual((found.log, found.last_result, found.last_logged), (None, "success", None))
        self.assertEqual(found.history, ["the log path is unknown: logs/job.log is relative and the loaded job has "
                                         "no working directory"])
        self.assert_no_log_shown(found)

    def test_a_relative_sweep_log_is_installed_under_the_primary_checkout(self):
        self.from_linked()
        log = self.primary / "logs" / "job.log"
        code, out, err = self.schedule("macos", "install", SWEEP_LOG="logs/job.log")
        self.assertEqual(code, 0, err)
        self.assertIn(f"\nLog: {log}\n", out)
        # launchd opens its log from the primary, so that is the directory install prepares.
        self.assertTrue((self.primary / "logs").is_dir())
        self.assertFalse((self.linked / "logs").exists())
        plist = plistlib.loads((self.home / "Library" / "LaunchAgents" / f"{schedule.LABEL}.plist").read_bytes())
        self.assertEqual((plist["StandardOutPath"], plist["StandardErrorPath"], plist["EnvironmentVariables"]["SWEEP_LOG"]),
                         (str(log), str(log), str(log)))
        self.assertEqual(self.inspect("macos")[0].log, str(log))
        for manager in (True, False):
            with self.subTest(provider="systemd" if manager else "cron"):
                self.fake.manager = manager
                code, out, err = self.schedule("linux", "install", SWEEP_LOG="logs/job.log")
                self.assertEqual(code, 0, err)
                self.assertIn(f"\nLog: {log}\n", out)
                found = [entry for entry in self.inspect() if entry.loaded][0]
                self.assertEqual((found.environment["SWEEP_LOG"], found.log), (str(log), str(log)))
        self.assertFalse((self.linked / "logs").exists())

    def test_a_linux_run_that_cannot_append_its_log_still_sweeps_and_exits_nonzero(self):
        log = self.home / "state" / "log-is-a-directory"
        log.mkdir(parents=True)
        env = dict(os.environ, **self.env, SWEEP_LOG=str(log), PATH=f"{self.tools}:/usr/bin:/bin")
        env.pop("CARGO_TARGET_DIR", None)
        done = subprocess.run(["bash", str(self.primary / "scripts" / "linux-cargo-sweep.sh"), "run"],
                              cwd=self.primary, env=env, capture_output=True, text=True, stdin=subprocess.DEVNULL)
        self.assertEqual(done.returncode, 1, done.stdout + done.stderr)
        self.assertEqual(done.stderr, f"sweep: history unavailable: could not append to {log}: Is a directory\n")
        self.assertIn(f"Sweeping 2 checkout(s):\n  {self.primary} (primary)", done.stdout)
        self.assertIn("Sweep complete.", done.stdout)
        self.assertEqual(list(log.iterdir()), [])

    def test_cron_migrates_in_both_directions_and_keeps_unrelated_entries(self):
        old = "/home/fixture/old checkout"
        unrelated = ["# keep me  ", "PATH=/usr/bin", "0 4 * * * cd /x && just sweep   ", "*/5 * * * * echo '%'", ""]
        self.fake.crontab = "\n".join([unrelated[0], f"0 4 * * * {old}/scripts/linux-cargo-sweep.sh run {old}",
                                       *unrelated[1:3], schedule.CRON_MARKER,
                                       "0 4 * * * /elsewhere/scripts/linux-cargo-sweep.sh run /elsewhere",
                                       *unrelated[3:]])
        self.assertEqual(len(self.inspect()), 2)
        self.fake.manager = False
        code, out, err = self.schedule("linux", "install")
        self.assertEqual(code, 0, err)
        self.assertIn("Installed cron entry", out)
        lines = self.fake.crontab.split("\n")
        self.assertEqual([line for line in lines if not line.startswith(("# rusty", "0 4 * * * cd '"))],
                         unrelated[:4] + [""])
        self.assertEqual(lines.count(schedule.CRON_MARKER), 1)
        [found] = self.inspect()
        runner = str(self.primary / "scripts" / "linux-cargo-sweep.sh")
        self.assertEqual((found.provider, found.argv, found.directory), ("cron", ["/bin/bash", runner, "run"],
                                                                         str(self.primary)))
        entry = lines[lines.index(schedule.CRON_MARKER) + 1]
        self.assertIn("50\\%", entry)
        # The entry as cron hands it to the shell runs the anchored policy.
        command = entry.split(None, 5)[5].replace("\\%", "%")
        result = subprocess.run(["sh", "-c", command], env=dict(os.environ, **self.env,
                                PATH=f"{self.tools}:/usr/bin:/bin"), capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn(f"Sweeping 2 checkout(s):\n  {self.primary}", result.stdout)

        self.fake.manager = True
        self.assertEqual(self.schedule("linux", "install")[0], 0)
        self.assertEqual(self.fake.crontab.split("\n"), unrelated)
        self.assertEqual([entry.provider for entry in self.inspect()], ["systemd"])

        # Back to cron: the units are removed once no manager could still run them.
        self.fake.manager = False
        self.assertEqual(self.schedule("linux", "install")[0], 0)
        self.assertFalse((self.units / "rusty-biscuit-sweep.service").exists())
        self.assertEqual([entry.provider for entry in self.inspect()], ["cron"])

        # A manager that exists but does not answer cannot confirm the timer stopped.
        self.fake.manager = True
        self.assertEqual(self.schedule("linux", "install")[0], 0)
        before = (self.fake.crontab, (self.units / "rusty-biscuit-sweep.service").read_text())
        (self.home / "run" / "systemd").mkdir(parents=True)
        (self.home / "run" / "systemd" / "private").write_text("")
        self.fake.manager = False
        code, _, err = self.schedule("linux", "install")
        self.assertEqual(code, 1)
        self.assertIn("cannot be confirmed stopped", err)
        self.assertEqual((self.fake.crontab, (self.units / "rusty-biscuit-sweep.service").read_text()), before)

    def test_a_cron_marker_claims_only_a_sweep_command_shape(self):
        backup = "10 6 * * * /usr/local/bin/backup"
        lookalikes = ["15 2 * * * /opt/bin/cargo-sweep sweep --time 30 /srv",
                      "0 4 * * * /srv/scripts/linux-cargo-sweep.sh.bak run /srv",
                      "0 4 * * * cd /srv && env /bin/bash /srv/scripts/sweep.sh run",
                      "0 4 * * * cd /srv && /bin/bash /srv/scripts/linux-cargo-sweep.sh run && backup"]
        for between in ([], [""], ["# note"]):
            for following in (backup, *lookalikes):
                kept = [*between, following]
                crontab = "\n".join(["MAILTO=x", schedule.CRON_MARKER, *kept, ""])
                with self.subTest(kept=kept):
                    self.fake.crontab = crontab
                    self.assertEqual(self.inspect(), [])
                    code, out, _ = self.schedule("linux", "status")
                    self.assertEqual(code, 0)
                    self.assertNotIn("Cron entry", out)
                    self.assertNotIn(following.split()[5], out)

                    # The orphaned marker goes; the line after it stays.
                    self.fake.manager = True
                    self.assertEqual(self.schedule("linux", "install")[0], 0)
                    self.assertEqual(self.fake.crontab, "\n".join(["MAILTO=x", *kept, ""]))
                    self.assertEqual([entry.provider for entry in self.inspect()], ["systemd"])
                    self.assertEqual(self.schedule("linux", "uninstall")[0], 0)

                    self.fake.crontab, self.fake.manager = crontab, False
                    self.assertEqual(self.schedule("linux", "install")[0], 0)
                    lines = self.fake.crontab.split("\n")
                    self.assertEqual(lines[:len(kept) + 1], ["MAILTO=x", *kept])
                    self.assertEqual(lines.count(schedule.CRON_MARKER), 1)
                    self.assertEqual([entry.provider for entry in self.inspect()], ["cron"])

                    self.fake.crontab = crontab
                    code, out, _ = self.schedule("linux", "uninstall")
                    self.assertEqual(code, 0)
                    self.assertIn("Removed orphaned cron marker.", out)
                    self.assertNotIn("Removed cron entry.", out)
                    self.assertEqual(self.fake.crontab, "\n".join(["MAILTO=x", *kept, ""]))

        # A marked line in a shape a generator wrote is still the managed entry.
        runner = str(self.primary / "scripts" / "linux-cargo-sweep.sh")
        for entry in (schedule.cron_entry(str(self.primary), runner, {"SWEEP_TIME_DAYS": "7"}),
                      "0 4 * * * /a/scripts/linux-cargo-sweep.sh run /a /b"):
            with self.subTest(entry=entry):
                self.fake.crontab = "\n".join(["MAILTO=x", schedule.CRON_MARKER, entry, backup, ""])
                self.assertEqual(len(self.inspect()), 1)
                code, out, _ = self.schedule("linux", "uninstall")
                self.assertEqual(code, 0)
                self.assertIn("Removed cron entry.", out)
                self.assertEqual(self.fake.crontab, f"MAILTO=x\n{backup}\n")

        # Without a marker only the old generator's exact line is recognized.
        echo = "0 4 * * * echo /a/scripts/linux-cargo-sweep.sh run echo /a"
        self.fake.crontab = f"{echo}\n"
        self.assertEqual(self.inspect(), [])
        self.assertEqual(self.schedule("linux", "uninstall")[0], 0)
        self.assertEqual(self.fake.crontab, f"{echo}\n")

    def test_a_failed_replacement_restores_the_previous_registration(self):
        legacy = self.legacy_timer(self.root.parent / "survivor")
        self.fake.crontab = "MAILTO=\"\"\n"
        self.fake.fail = {"start"}
        code, _, err = self.schedule("linux", "install")
        self.assertEqual(code, 1)
        self.assertIn("schedule install failed: starting the timer failed: start refused", err)
        self.assertIn("Registered now: Systemd timer loaded", err)
        self.assertIn(f"Runner     {self.root.parent}/survivor/scripts/linux-cargo-sweep.sh", err)
        self.assertEqual((self.units / "rusty-biscuit-sweep.service").read_text(), legacy)
        self.assertEqual(self.fake.loaded, legacy)
        self.assertEqual(self.fake.crontab, "MAILTO=\"\"\n")

        # launchd: the prior plist comes back and is loaded again where it was.
        previous = {"Label": schedule.LABEL, "ProgramArguments": ["/bin/bash", "/old/macos-cargo-sweep.sh", "run"],
                    "WorkingDirectory": "/old"}
        plist = self.home / "Library" / "LaunchAgents" / f"{schedule.LABEL}.plist"
        plist.parent.mkdir(parents=True)
        plist.write_bytes(plistlib.dumps(previous))
        self.fake.agent = (f"gui/{os.getuid()}", previous["ProgramArguments"], "/old", {})
        self.fake.paths = {f"gui/{os.getuid()}": str(plist)}
        self.fake.fail = {"bootstrap"}
        code, _, err = self.schedule("macos", "install")
        self.assertEqual(code, 1)
        self.assertIn("loading the job failed: Bootstrap failed", err)
        self.assertIn("rollback could not restore the previous job", err)
        self.assertIn("Registered now: Launch agent installed but not loaded", err)
        self.assertEqual(plistlib.loads(plist.read_bytes()), previous)
        self.assertEqual(sorted(path.name for path in plist.parent.iterdir()), [plist.name])

        self.fake.fail = set()
        code, out, err = self.schedule("macos", "install", SWEEP_TIME_DAYS="7")
        self.assertEqual(code, 0, err)
        [found] = self.inspect("macos")
        runner = str(self.primary / "scripts" / "macos-cargo-sweep.sh")
        self.assertEqual((found.loaded, found.argv, found.directory), (True, ["/bin/bash", runner, "run"],
                                                                       str(self.primary)))
        self.assertEqual(found.environment["SWEEP_TIME_DAYS"], "7")
        written = plistlib.loads(plist.read_bytes())
        self.assertEqual([entry["Weekday"] for entry in written["StartCalendarInterval"]], [0, 3])
        self.assertEqual(written["StandardOutPath"], str(self.home / "Library/Logs/rusty-biscuit-sweep.log"))

    def load_old_copy(self, domain, environment=None):
        """Load a job from an older checkout's own plist into `domain`, beside the current install."""
        old = ["/bin/bash", "/old/macos-cargo-sweep.sh", "run"]
        source = self.root / "old" / f"{schedule.LABEL}.plist"
        source.parent.mkdir(exist_ok=True)
        source.write_bytes(plistlib.dumps({"Label": schedule.LABEL, "ProgramArguments": old, "WorkingDirectory": "/old",
                                           **({"EnvironmentVariables": environment} if environment else {})}))
        self.fake.extra[domain] = (domain, old, "/old", dict(environment or {}))
        self.fake.paths[domain] = str(source)
        return old, source

    def loaded_copies(self):
        """{domain: (argv, directory)} read back from `launchctl print`, as a rollback checks them."""
        copies = {}
        with patch.dict(os.environ, self.env):
            for domain in self.module.launchd_domains():
                text = self.module.launchd_job(domain)
                if text is not None:
                    copies[domain] = self.module.parse_launchctl(text)[:2]
        return copies

    def test_a_job_loaded_in_both_launchd_domains_is_named_and_reinstall_keeps_one(self):
        gui, user = f"gui/{os.getuid()}", f"user/{os.getuid()}"
        runner = str(self.primary / "scripts" / "macos-cargo-sweep.sh")
        plist = self.home / "Library" / "LaunchAgents" / f"{schedule.LABEL}.plist"
        self.assertEqual(self.schedule("macos", "install")[0], 0)
        old, source = self.load_old_copy(user)
        both = {gui: (["/bin/bash", runner, "run"], str(self.primary)), user: (old, "/old")}
        self.assertEqual(self.loaded_copies(), both)

        code, out, _ = self.schedule("macos", "status")
        self.assertEqual(code, 0)
        self.assertIn(f"a second copy of the job is loaded in {user}: runner /old/macos-cargo-sweep.sh, "
                      "directory /old; reinstall to keep one", out)

        # Failed restorative bootstraps are each named.
        self.fake.fail, self.fake.calls = {"bootstrap"}, []
        code, _, err = self.schedule("macos", "install")
        self.assertEqual(code, 1)
        self.assertIn(f"rollback could not restore the previous job in {gui}\n", err)
        self.assertIn(f"rollback could not restore the previous job in {user}\n", err)
        restored = [call[2:] for call in self.fake.calls if call[1] == "bootstrap"][1:]
        self.assertEqual(restored, [[gui, str(plist)], [user, str(source)]])

        # Only the replacement is refused: each domain gets back its own definition from its own file.
        self.fake.fail = set()
        self.fake.extra, self.fake.agent, self.fake.paths = {}, None, {}
        self.assertEqual(self.schedule("macos", "install")[0], 0)
        self.load_old_copy(user)
        self.fake.refuse_bootstraps, self.fake.calls = 1, []
        code, _, err = self.schedule("macos", "install")
        self.assertEqual(code, 1)
        self.assertIn("schedule install failed: loading the job failed: Bootstrap failed", err)
        self.assertNotIn("rollback could not restore", err)
        restored = [call[2:] for call in self.fake.calls if call[1] == "bootstrap"][1:]
        self.assertEqual(restored, [[gui, str(plist)], [user, str(source)]])
        self.assertEqual(self.loaded_copies(), both)
        self.assertIn("Registered now: Launch agent loaded", err)
        self.assertIn(f"Runner     {runner}", err)
        self.assertIn(f"a second copy of the job is loaded in {user}: runner /old/macos-cargo-sweep.sh, "
                      "directory /old; reinstall to keep one", err)

        # A restorative bootstrap that loads some other definition is read back and named.
        original = self.fake.launchctl

        def misload(rest):
            return original(rest[:2] + [str(plist)] if rest[:2] == ["bootstrap", user] else rest)
        self.fake.refuse_bootstraps = 1
        with patch.object(self.fake, "launchctl", misload):
            code, _, err = self.schedule("macos", "install")
        self.assertEqual(code, 1)
        self.assertIn(f"rollback could not restore the previous job in {user}: it runs "
                      f"['/bin/bash', '{runner}', 'run'] in {self.primary}, not {old} in /old", err)
        self.assertNotIn(f"previous job in {gui}", err)

        code, _, err = self.schedule("macos", "install")
        self.assertEqual(code, 0, err)
        self.assertEqual(self.fake.extra, {})
        self.assertEqual(self.fake.agent[0], gui)
        [found] = self.inspect("macos")
        self.assertEqual(found.problems, [])

    def test_a_loaded_launchd_job_its_file_cannot_reload_is_kept_and_reinstall_refused(self):
        gui, user = f"gui/{os.getuid()}", f"user/{os.getuid()}"
        plist = self.home / "Library" / "LaunchAgents" / f"{schedule.LABEL}.plist"
        self.assertEqual(self.schedule("macos", "install")[0], 0)
        old, source = self.load_old_copy(user)
        cells = (
            # The older copy was loaded from the file the current install later rewrote.
            ("rewritten", lambda: self.fake.paths.update({user: str(plist)}),
             f"it runs {old} in /old, but {plist} now holds"),
            ("deleted", source.unlink, f"{source} no longer exists"),
            ("unreported", lambda: self.fake.paths.pop(user), "launchd reports none"),
        )
        for name, damage, reason in cells:
            with self.subTest(source=name):
                self.load_old_copy(user)
                damage()
                before = (plist.read_bytes(), self.fake.agent, dict(self.fake.extra), dict(self.fake.paths),
                          self.loaded_copies())
                self.fake.calls = []
                code, out, err = self.schedule("macos", "install")
                self.assertEqual((code, out), (1, ""))
                self.assertIn(f"schedule install failed: the job loaded in {user} cannot be reloaded from its "
                              f"property list: {reason}", err)
                self.assertIn("so a failed replacement could not restore it; remove it with `just uninstall-sweep`, "
                              "then install again", err)
                self.assertIn(f"a second copy of the job is loaded in {user}: runner /old/macos-cargo-sweep.sh, "
                              "directory /old\n", err)
                self.assertEqual([call for call in self.fake.calls if call[1] in ("bootout", "bootstrap")], [])
                self.assertEqual((plist.read_bytes(), self.fake.agent, self.fake.extra, self.fake.paths,
                                  self.loaded_copies()), before)
                self.assertEqual(sorted(path.name for path in plist.parent.iterdir()), [plist.name])
                status = self.schedule("macos", "status")[1]
                self.assertIn(f"the job loaded in {user} cannot be reloaded from its property list: {reason}", status)
                self.assertIn("; reinstalling is refused until `just uninstall-sweep` removes it\n", status)

        # Uninstall still removes every copy, after which install succeeds.
        self.assertEqual(self.schedule("macos", "uninstall")[0], 0)
        self.assertEqual(self.loaded_copies(), {})
        self.assertEqual(self.schedule("macos", "install")[0], 0)
        self.assertEqual(list(self.loaded_copies()), [gui])

    def test_a_launchd_rollback_keeps_each_domains_loaded_cap_or_refuses_and_names_a_changed_one(self):
        gui, user = f"gui/{os.getuid()}", f"user/{os.getuid()}"
        plist = self.home / "Library" / "LaunchAgents" / f"{schedule.LABEL}.plist"
        self.assertEqual(self.schedule("macos", "install", SWEEP_MAX_SIZE="80GB")[0], 0)
        _, source = self.load_old_copy(user, {"SWEEP_MAX_SIZE": "80GB"})

        def recap(path):
            document = plistlib.loads(path.read_bytes())
            document["EnvironmentVariables"]["SWEEP_MAX_SIZE"] = "8GB"
            path.write_bytes(plistlib.dumps(document))

        # Each domain's file was edited to another cap without reloading: the loaded
        # 80GB job cannot be restored from it, so nothing is unloaded.
        for domain, path in ((gui, plist), (user, source)):
            with self.subTest(domain=domain):
                original = path.read_bytes()
                recap(path)
                before = (plist.read_bytes(), source.read_bytes(), self.fake.agent, dict(self.fake.extra),
                          dict(self.fake.paths))
                self.fake.refuse_bootstraps, self.fake.calls = 1, []
                code, out, err = self.schedule("macos", "install", SWEEP_MAX_SIZE="50GB")
                self.fake.refuse_bootstraps = 0
                self.assertEqual((code, out), (1, ""))
                self.assertIn(f"schedule install failed: the job loaded in {domain} cannot be reloaded from its "
                              f"property list: {path} now holds other settings: SWEEP_MAX_SIZE loaded 80GB, file 8GB, "
                              "so a failed replacement could not restore it", err)
                self.assertEqual([call for call in self.fake.calls if call[1] in ("bootout", "bootstrap")], [])
                self.assertEqual((plist.read_bytes(), source.read_bytes(), self.fake.agent, self.fake.extra,
                                  self.fake.paths), before)
                self.assertIn(f"{path} now holds other settings: SWEEP_MAX_SIZE loaded 80GB, file 8GB; reinstalling "
                              "is refused", self.schedule("macos", "status")[1])
                path.write_bytes(original)

        # Control: with both files intact, a refused replacement restores each domain's 80GB job.
        self.fake.refuse_bootstraps = 1
        code, _, err = self.schedule("macos", "install", SWEEP_MAX_SIZE="50GB")
        self.assertEqual(code, 1)
        self.assertNotIn("rollback could not restore", err)
        self.assertEqual({domain: job[3]["SWEEP_MAX_SIZE"] for domain, job in
                          ((self.fake.agent[0], self.fake.agent), *self.fake.extra.items())},
                         {gui: "80GB", user: "80GB"})

        # A restorative bootstrap that loads another cap is read back and named for each domain.
        self.fake.refuse_bootstraps, self.fake.alter = 1, {"SWEEP_MAX_SIZE": ("80GB", "8GB")}
        code, _, err = self.schedule("macos", "install", SWEEP_MAX_SIZE="50GB")
        self.fake.alter = {}
        self.assertEqual(code, 1)
        self.assertIn("schedule install failed: loading the job failed: Bootstrap failed", err)
        for domain in (gui, user):
            self.assertIn(f"rollback could not restore the previous job in {domain}: it runs with other settings: "
                          "SWEEP_MAX_SIZE previously 80GB, restored 8GB\n", err)
        self.assertIn("Registered now: Launch agent loaded", err)

    def test_a_linux_rollback_names_a_restored_timer_or_cron_entry_with_another_cap(self):
        # systemd: the unit file was edited to 8GB without a reload, so the timer runs 80GB until the
        # rollback's reload; the restored files cannot reproduce it and the read-back names the cap.
        self.assertEqual(self.schedule("linux", "install", SWEEP_MAX_SIZE="80GB")[0], 0)
        service = self.units / "rusty-biscuit-sweep.service"
        service.write_text(service.read_text().replace("SWEEP_MAX_SIZE=80GB", "SWEEP_MAX_SIZE=8GB"))
        self.fake.fail = {"start"}
        code, _, err = self.schedule("linux", "install", SWEEP_MAX_SIZE="50GB")
        self.fake.fail = set()
        self.assertEqual(code, 1)
        self.assertIn("schedule install failed: starting the timer failed: start refused", err)
        self.assertIn("rollback could not restore the previous rusty-biscuit-sweep.timer: it runs with other "
                      "settings: SWEEP_MAX_SIZE previously 80GB, restored 8GB\n", err)
        self.assertIn("Registered now: Systemd timer loaded", err)
        # Control: a timer loaded from its own files is restored without a report.
        self.fake.fail = {"start"}
        code, _, err = self.schedule("linux", "install", SWEEP_MAX_SIZE="50GB")
        self.fake.fail = set()
        self.assertEqual(code, 1)
        self.assertNotIn("rollback could not restore", err)
        self.assertEqual(self.schedule("linux", "uninstall")[0], 0)

        # cron: the restored crontab is read back, and an entry that returns with another cap is named.
        self.fake.manager = False
        self.assertEqual(self.schedule("linux", "install", SWEEP_MAX_SIZE="80GB")[0], 0)
        self.fake.alter = {"SWEEP_MAX_SIZE": ("80GB", "8GB")}
        code, _, err = self.schedule("linux", "install", SWEEP_MAX_SIZE="80GB", SWEEP_TIME_DAYS="3")
        self.fake.alter = {}
        self.assertEqual(code, 1)
        self.assertIn("SWEEP_MAX_SIZE requested 80GB, registered 8GB", err)
        self.assertIn("rollback could not restore the previous cron entry: it runs with other settings: "
                      "SWEEP_MAX_SIZE previously 80GB, restored 8GB\n", err)
        self.assertIn("Registered now: Cron entry", err)
        # Control: only the replacement is altered, so the restored entry reads back as it was.
        self.assertEqual(self.schedule("linux", "uninstall")[0], 0)
        self.assertEqual(self.schedule("linux", "install", SWEEP_MAX_SIZE="80GB")[0], 0)
        self.fake.alter = {"SWEEP_TIME_DAYS": ("3", "1")}
        code, _, err = self.schedule("linux", "install", SWEEP_MAX_SIZE="80GB", SWEEP_TIME_DAYS="3")
        self.fake.alter = {}
        self.assertEqual(code, 1)
        self.assertIn("SWEEP_TIME_DAYS requested 3, registered 1", err)
        self.assertNotIn("rollback could not restore", err)
        self.assertEqual(self.inspect()[0].environment["SWEEP_MAX_SIZE"], "80GB")
        # A restore the crontab silently ignores leaves no entry, which the read-back counts.
        self.fake.alter, self.fake.fail = {"SWEEP_TIME_DAYS": ("3", "1")}, set()
        original = self.fake.__call__

        def ignore_restore(argv, stdin=None):
            if argv == ["crontab", "-"] and "SWEEP_TIME_DAYS=3" not in stdin:
                self.fake.crontab = ""
                return 0, "", ""
            return original(argv, stdin)
        self.module.run = ignore_restore
        try:
            code, _, err = self.schedule("linux", "install", SWEEP_MAX_SIZE="80GB", SWEEP_TIME_DAYS="3")
        finally:
            self.module.run, self.fake.alter = self.fake, {}
        self.assertEqual(code, 1)
        self.assertIn("rollback could not restore the previous crontab: it holds 0 sweep entries, not 1\n", err)
        self.assertIn("No sweep schedule is registered now.", err)

    def test_uninstall_removes_both_providers_and_launchd_from_either_domain(self):
        self.assertEqual(self.schedule("linux", "install")[0], 0)
        self.fake.crontab = f"PATH=/bin\n{schedule.CRON_MARKER}\n0 4 * * * /a/scripts/linux-cargo-sweep.sh run /a\n"
        code, out, _ = self.schedule("linux", "uninstall")
        self.assertEqual(code, 0)
        self.assertIn("Removed systemd user timer", out)
        self.assertIn("Removed cron entry.", out)
        self.assertEqual((self.fake.active, self.fake.crontab), (False, "PATH=/bin\n"))
        self.assertFalse(any(self.units.rglob("rusty-biscuit-sweep*")))
        self.assertEqual(self.inspect(), [])
        self.assertEqual(self.schedule("linux", "uninstall")[1], "No sweep schedule was registered.\n")

        self.fake.gui = False
        self.assertEqual(self.schedule("macos", "install")[0], 0)
        self.assertEqual(self.fake.agent[0], f"user/{os.getuid()}")
        code, out, _ = self.schedule("macos", "uninstall")
        self.assertIn(f"Removed launch agent in user/{os.getuid()}.", out)
        self.assertIsNone(self.fake.agent)
        self.assertEqual(self.inspect("macos"), [])

    def test_an_unreadable_crontab_is_named_and_stops_every_change(self):
        self.assertEqual(self.schedule("linux", "install")[0], 0)
        service = (self.units / "rusty-biscuit-sweep.service").read_text()
        crontab = f"MAILTO=x\n{schedule.CRON_MARKER}\n0 4 * * * /a/scripts/linux-cargo-sweep.sh run /a\n"
        self.fake.crontab, self.fake.fail = crontab, {"crontab -l"}
        code, out, _ = self.schedule("linux", "status")
        self.assertEqual(code, 0)
        self.assertIn("Systemd timer loaded", out)
        self.assertIn("Cron entry unknown: reading the crontab failed: crontab: cannot open "
                      "/var/spool/cron/fixture: Permission denied", out)
        self.assertNotIn("Not installed", out)

        def unchanged():
            self.assertEqual((self.fake.crontab, self.fake.active), (crontab, True))
            self.assertEqual((self.units / "rusty-biscuit-sweep.service").read_text(), service)

        # Neither provider is touched: a switch to cron would rewrite the
        # crontab without the lines it could not read.
        for manager in (True, False):
            with self.subTest(manager=manager):
                self.fake.manager = manager
                code, out, err = self.schedule("linux", "install")
                self.assertEqual((code, out), (1, ""))
                self.assertIn("schedule install failed: reading the crontab failed", err)
                self.assertIn("Registered now: Cron entry unknown", err)
                unchanged()
        self.fake.manager = True
        code, out, err = self.schedule("linux", "uninstall")
        self.assertEqual(code, 1)
        self.assertIn("Removed systemd user timer", out)
        self.assertIn("schedule uninstall failed: reading the crontab failed", err)
        self.assertIn("Registered now: Cron entry unknown", err)
        self.assertEqual(self.fake.crontab, crontab)

    def test_a_cron_entry_that_survives_removal_blocks_the_timer_and_fails_uninstall(self):
        crontab = f"{schedule.CRON_MARKER}\n0 4 * * * /a/scripts/linux-cargo-sweep.sh run /a\n"
        for failure, reported in (("crontab -r", "removing the crontab failed: crontab refused"),
                                  ("crontab -r ignored", "the crontab still holds the sweep entry")):
            with self.subTest(failure=failure):
                self.fake.crontab, self.fake.fail = crontab, {failure}
                code, out, err = self.schedule("linux", "install")
                self.assertEqual(code, 1)
                self.assertIn(f"schedule install failed: {reported}", err)
                self.assertIn("Registered now: Cron entry loaded", err)
                self.assertIn("Runner     /a/scripts/linux-cargo-sweep.sh", err)
                self.assertEqual((self.fake.loaded, self.fake.active, self.fake.crontab), (None, False, crontab))

                code, out, err = self.schedule("linux", "uninstall")
                self.assertEqual((code, out), (1, ""))
                self.assertIn(f"schedule uninstall failed: {reported}", err)
                self.assertIn("Registered now: Cron entry loaded", err)
                self.assertIn("Runner     /a/scripts/linux-cargo-sweep.sh", err)
                self.assertEqual(self.fake.crontab, crontab)

    def test_an_unreadable_timer_state_is_named_not_read_as_absent(self):
        self.assertEqual(self.schedule("linux", "install")[0], 0)
        self.fake.fail = {"is-active"}
        code, _, err = self.schedule("linux", "install")
        self.assertEqual(code, 1)
        self.assertIn("schedule install failed: reading the timer state failed: is-active refused", err)
        self.fake.fail = {"show"}
        code, out, _ = self.schedule("linux", "status")
        self.assertEqual(code, 0)
        self.assertIn("Systemd timer unknown: reading the timer state failed: show refused", out)
        self.assertNotIn("Not installed", out)
        code, out, err = self.schedule("linux", "uninstall")
        self.assertEqual((code, out), (1, ""))
        self.assertIn("schedule uninstall failed: reading the timer state failed: show refused", err)
        self.assertIn("Registered now: Systemd timer unknown", err)
        self.assertTrue(self.fake.active)

    def test_a_user_manager_that_does_not_answer_leaves_the_timer_unknown_and_unchanged(self):
        self.assertEqual(self.schedule("linux", "install")[0], 0)
        self.fake.crontab = "MAILTO=x\n"
        units = {path: path.read_bytes() for path in self.units.rglob("*") if path.is_file()}
        # The manager still holds the active timer; only its endpoint stops answering.
        (self.home / "run" / "systemd").mkdir(parents=True)
        (self.home / "run" / "systemd" / "private").write_text("")
        self.fake.manager = False
        unknown = "Systemd timer unknown: the systemd user manager is running but does not answer: " \
                  "Failed to connect to bus"

        def unchanged():
            self.assertEqual({path: path.read_bytes() for path in self.units.rglob("*") if path.is_file()}, units)
            self.assertEqual((self.fake.crontab, self.fake.active), ("MAILTO=x\n", True))

        code, out, _ = self.schedule("linux", "status")
        self.assertEqual(code, 0)
        self.assertIn(unknown, out)
        self.assertNotIn("Not installed", out)
        code, out, err = self.schedule("linux", "uninstall")
        self.assertEqual((code, out), (1, ""))
        self.assertIn("schedule uninstall failed: the systemd user manager is running but does not answer: "
                      "Failed to connect to bus, so its sweep timer cannot be confirmed removed", err)
        self.assertIn(f"Registered now: {unknown}", err)
        unchanged()

        # With the unit files gone the manager can still hold the loaded timer,
        # so cron is not registered beside it.
        for path in units:
            path.unlink()
        units = {}
        self.assertIn(unknown, self.schedule("linux", "status")[1])
        code, out, err = self.schedule("linux", "install")
        self.assertEqual((code, out), (1, ""))
        self.assertIn("schedule install failed: the systemd user manager is running but does not answer: "
                      "Failed to connect to bus, so its sweep timer cannot be confirmed stopped", err)
        self.assertIn(f"Registered now: {unknown}", err)
        unchanged()
        self.assertFalse([call for call in self.fake.calls if call[:2] == ["crontab", "-"]])

    def test_an_unreadable_launch_agent_is_unknown_and_neither_replaced_nor_removed(self):
        self.assertEqual(self.schedule("macos", "install")[0], 0)
        plist = self.home / "Library" / "LaunchAgents" / f"{schedule.LABEL}.plist"
        before = (plist.read_bytes(), self.fake.agent)
        self.fake.fail = {"print", "bootout"}
        unknown = (f"Launch agent unknown: reading the launch agent in gui/{os.getuid()} failed: "
                   "Could not print domain: 1: Operation not permitted")

        def unchanged():
            self.assertEqual((plist.read_bytes(), self.fake.agent), before)
            self.assertEqual(sorted(path.name for path in plist.parent.iterdir()), [plist.name])

        code, out, _ = self.schedule("macos", "status")
        self.assertEqual(code, 0)
        self.assertIn(unknown, out)
        self.assertNotIn("Not installed", out)
        self.fake.calls = []
        for operation in ("uninstall", "install"):
            with self.subTest(operation=operation):
                code, out, err = self.schedule("macos", operation)
                self.assertEqual((code, out), (1, ""))
                self.assertIn(f"schedule {operation} failed: reading the launch agent in gui/{os.getuid()} failed",
                              err)
                self.assertIn(f"Registered now: {unknown}", err)
                unchanged()
        self.assertEqual([call for call in self.fake.calls if call[1] in ("bootout", "bootstrap")], [])

    def test_a_refused_stop_or_bootout_of_a_readable_job_fails_and_names_it(self):
        self.assertEqual(self.schedule("linux", "install")[0], 0)
        self.fake.fail = {"stop"}
        code, out, err = self.schedule("linux", "uninstall")
        self.assertEqual((code, out), (1, ""))
        self.assertIn("schedule uninstall failed: stopping the timer failed: stop refused", err)
        self.assertIn("Registered now: Systemd timer loaded", err)
        self.assertTrue(self.fake.active)
        self.assertTrue((self.units / "rusty-biscuit-sweep.service").exists())

        self.assertEqual(self.schedule("macos", "install")[0], 0)
        plist = self.home / "Library" / "LaunchAgents" / f"{schedule.LABEL}.plist"
        before = (plist.read_bytes(), self.fake.agent)
        self.fake.fail = {"bootout"}
        code, out, err = self.schedule("macos", "uninstall")
        self.assertEqual((code, out), (1, ""))
        self.assertIn(f"schedule uninstall failed: the launch agent in gui/{os.getuid()} is still loaded after "
                      "bootout: Boot-out failed: 1: Operation not permitted", err)
        self.assertIn("Registered now: Launch agent loaded", err)
        self.assertEqual((plist.read_bytes(), self.fake.agent), before)

    def test_a_rollback_names_the_scheduler_state_it_could_not_restore(self):
        self.legacy_timer(self.root.parent / "survivor")
        self.fake.crontab = "MAILTO=x\n"
        with patch.dict(os.environ, self.env):
            snapshot = self.module.LinuxSnapshot()
        snapshot.crontab_changed = True
        self.fake.active, self.fake.crontab = False, None
        self.fake.fail = {"daemon-reload", "start", "crontab -"}
        with patch.dict(os.environ, self.env):
            failures = snapshot.restore()
        self.assertEqual(failures, ["the previous crontab: writing the crontab failed: crontab refused",
                                    "the unit files the systemd user manager has loaded",
                                    "the active state of rusty-biscuit-sweep.timer"])
        self.fake.fail = set()
        with patch.dict(os.environ, self.env):
            self.assertEqual(snapshot.restore(), [])
        self.assertEqual((self.fake.active, self.fake.crontab), (True, "MAILTO=x\n"))

    def test_linux_install_keeps_the_timer_when_linger_requires_admin(self):
        self.fake.linger = "no"
        code, out, err = self.schedule("linux", "install")
        self.assertEqual(code, 0, err)
        self.assertIn("Installed systemd user timer", out)
        self.assertIn("Scheduled sweeps may stop after you sign out.", err)
        self.assertIn("sudo loginctl enable-linger fixture", err)
        self.assertNotIn("Auth denied", err)
        self.assertIn(["loginctl", "--no-ask-password", "enable-linger", "fixture"], self.fake.calls)

    def test_scheduler_encodings_keep_spaces_and_percent_and_refuse_control_characters(self):
        directory, runner = "/a b/50%", '/a b/50%/x"y\\z.sh'
        service, _ = schedule.systemd_units(directory, runner, {"SWEEP_LOG": "/l 1%/log"})
        self.assertIn("WorkingDirectory=/a b/50%%\n", service)
        self.assertIn('ExecStart=:/bin/bash "/a b/50%%/x\\"y\\\\z.sh" run\n', service)
        self.assertEqual(schedule.parse_unit(service), ([["/bin/bash", runner, "run"]], directory,
                                                        {"SWEEP_LOG": "/l 1%/log"}))
        entry = schedule.cron_entry(directory, runner, {"SWEEP_LOG": "/l 1%/log"})
        self.assertEqual(schedule.parse_cron_command(entry), (["/bin/bash", runner, "run"], directory,
                                                              {"SWEEP_LOG": "/l 1%/log"}))
        self.assertNotRegex(entry, r"(?<!\\)%")
        for bad in ("/a\nb", "/a\tb", "/a\x7fb", " /lead"):
            for render in (lambda value: schedule.systemd_units(value, "/r", {}),
                           lambda value: schedule.cron_entry(value, "/r", {})):
                with self.subTest(bad=bad), self.assertRaises(schedule.ScheduleError):
                    render(bad)

    def bus_reply(self, execstart=None, environment=None):
        """Replace one busctl property reply; the other keeps FakeScheduler's control reply."""
        original = self.fake.busctl
        replies = {"ExecStart": execstart, "Environment": environment}

        def busctl(name):
            reply = replies.get(name)
            if reply is None:
                return original(name)
            return 0, reply if isinstance(reply, str) else json.dumps(reply), ""
        return patch.object(self.fake, "busctl", busctl)

    def test_systemd_replies_with_invalid_shapes_are_reported_not_trusted(self):
        # The control is the reply busctl gives for the legacy unit; each cell edits one field of it.
        self.legacy_timer(self.root.parent)
        runner = f"{self.root.parent}/scripts/linux-cargo-sweep.sh"
        kind, argv = "a(sasbttttuii)", [runner, "run", str(self.root.parent)]
        entry = [runner, argv, False, 0, 0, 0, 0, 0, 0, 0]
        with self.bus_reply({"type": kind, "data": [entry]}):
            [control] = self.inspect()
        self.assertEqual((control.argv, control.problems, control.environment), (argv, [], {}))
        self.assertEqual(control.blockers, [f"runner missing: {runner}"])

        cells = [
            ({"type": kind}, "no data member"),
            ({"type": kind, "data": None}, "ExecStart.data: not an array"),
            ({"type": kind, "data": "x"}, "ExecStart.data: not an array"),
            ({"data": [entry]}, "ExecStart.type"),
            ({"type": None, "data": [entry]}, "ExecStart.type"),
            ({"type": "as", "data": [entry]}, "ExecStart.type"),
            ({"type": kind, "data": [5]}, "ExecStart.data[0]: not an (sasb"),
            ({"type": kind, "data": [[runner]]}, "ExecStart.data[0]: not an (sasb"),
            ({"type": kind, "data": [[5, *entry[1:]]]}, "ExecStart.data[0].path"),
            ({"type": kind, "data": [["", *entry[1:]]]}, "ExecStart.data[0].path"),
            ({"type": kind, "data": [[runner, None, *entry[2:]]]}, "ExecStart.data[0].argv"),
            ({"type": kind, "data": [[runner, [runner, 5], *entry[2:]]]}, "ExecStart.data[0].argv"),
            ({"type": kind, "data": [[runner, [5], *entry[2:]]]}, "ExecStart.data[0].argv"),
            ({"type": kind, "data": [[runner, [], *entry[2:]]]}, "ExecStart.data[0].argv"),
            # Every command is checked, not only the first: a valid entry never vouches for a later one.
            ({"type": kind, "data": [entry, None]}, "ExecStart.data[1]: not an (sasb"),
            ({"type": kind, "data": [entry, 5]}, "ExecStart.data[1]: not an (sasb"),
            ({"type": kind, "data": [entry, [5, *entry[1:]]]}, "ExecStart.data[1].path"),
            ({"type": kind, "data": [entry, [runner, [runner, None], *entry[2:]]]}, "ExecStart.data[1].argv"),
            ({"type": kind, "data": [None, None]}, "ExecStart.data[0]: not an (sasb"),
            ('{"type":"a(sasb)","data":[],"data":[]}', "duplicate key"),
            (json.dumps({"type": kind, "data": [entry]}) + "x", "Extra data"),
            ('{"type":', "Expecting value"),
        ]
        for reply, problem in cells:
            with self.subTest(reply=reply), self.bus_reply(reply):
                [found] = self.inspect()
                self.assertEqual((found.provider, found.loaded), ("systemd", True))
                self.assertEqual(len(found.problems), 1, found.problems)
                self.assertIn("could not read the loaded command: ", found.problems[0])
                self.assertIn(problem, found.problems[0])
                self.assertEqual(found.blockers, ["the registered command could not be read"])
                [(headline, warn, details)] = schedule.describe([found], {})
                self.assertTrue(headline.startswith("Systemd timer loaded") and warn)
                self.assertIn("Runner     unknown", details)
                self.assertIn(found.problems[0], details)

        # Schedule-only status renders the same located problem and never the first command's runner.
        with self.bus_reply({"type": kind, "data": [entry, None]}):
            code, out, err = self.schedule("linux", "status")
        self.assertEqual(code, 0, err)
        self.assertIn("Systemd timer loaded", out)
        self.assertIn("could not read the loaded command: ExecStart.data[1]: not an (sasb...) entry", out)
        self.assertIn("Runner     unknown", out)
        self.assertNotIn(f"Runner     {runner}", out)
        # Two valid commands: the first is the one that starts the job, and both are kept in order.
        second = ["/bin/true", ["/bin/true"], False, 0, 0, 0, 0, 0, 0, 0]
        with self.bus_reply({"type": kind, "data": [entry, second]}):
            [found] = self.inspect()
        self.assertEqual((found.argv, found.invocation, found.problems), (argv, [argv, ["/bin/true"]], []))

        for reply, problem in ((["SWEEP_TIME_DAYS=3", 5], "Environment.data[1]"),
                               (["SWEEP_TIME_DAYS"], "Environment.data[0]"),
                               ({"type": "as", "data": None}, "Environment.data: not an array")):
            body = reply if isinstance(reply, dict) else {"type": "as", "data": reply}
            with self.subTest(environment=reply), self.bus_reply(environment=body):
                [found] = self.inspect()
                self.assertEqual(found.argv, argv)
                self.assertIn(problem, "\n".join(found.problems))

        # A unit with no ExecStart is still registered; it simply has nothing to start.
        with self.bus_reply({"type": kind, "data": []}):
            [found] = self.inspect()
        self.assertEqual((found.loaded, found.argv, found.problems, found.blockers),
                         (True, [], [], ["no command is registered"]))
        [(_, warn, details)] = schedule.describe([found], {})
        self.assertTrue(warn)
        self.assertEqual(details[0], "Cannot start: no command is registered")
        self.assertIn("Runner     none", details)

        self.fake.journal = [*JOURNAL_203[:2], {"JOB_TYPE": "start", "JOB_RESULT": "done"}]
        self.assertEqual(self.inspect()[0].last_result, "success")
        self.fake.exit_timestamp, self.fake.result = "Tue 2026-12-01 04:21:57 UTC", "exit-code"
        self.assertEqual(self.inspect()[0].last_result, "exit-code (exit status 0)")

    def test_an_install_whose_command_reads_back_malformed_fails_and_keeps_the_registration_visible(self):
        # The control reply for whatever is loaded, with one malformed command after the valid one.
        original = self.fake.busctl

        def busctl(name):
            code, out, err = original(name)
            if name != "ExecStart":
                return code, out, err
            reply = json.loads(out)
            return code, json.dumps(dict(reply, data=[*reply["data"], None])), err

        survivor = self.root.parent / "survivor"
        legacy = self.legacy_timer(survivor)
        with patch.object(self.fake, "busctl", busctl):
            code, _, err = self.schedule("linux", "install")
        self.assertEqual(code, 1)
        self.assertIn("schedule install failed: the new registration does not read back cleanly: could not read "
                      "the loaded command: ExecStart.data[1]: not an (sasb...) entry", err)
        # The previous timer is restored and still reported as registered, with the same located problem.
        self.assertEqual(self.fake.loaded, legacy)
        self.assertIn("Registered now: Systemd timer loaded", err)
        self.assertIn("  could not read the loaded command: ExecStart.data[1]: not an (sasb...) entry", err)
        self.assertIn("  Runner     unknown", err)

        # The same reply for an install with nothing before it: the failure is reported and nothing is left.
        (self.units / "rusty-biscuit-sweep.service").unlink()
        (self.units / "rusty-biscuit-sweep.timer").unlink()
        self.fake.loaded, self.fake.active = None, False
        with patch.object(self.fake, "busctl", busctl):
            code, _, err = self.schedule("linux", "install")
        self.assertEqual(code, 1)
        self.assertIn("does not read back cleanly: could not read the loaded command: ExecStart.data[1]", err)
        self.assertIn("No sweep schedule is registered now.", err)
        # Control: the unmodified reply installs.
        self.assertEqual(self.schedule("linux", "install")[0], 0)

    def exec_start_after(self, extra, when):
        """Patch busctl to list the valid command `extra` after the loaded ones while `when(loaded)` holds."""
        original = self.fake.busctl

        def busctl(name):
            code, out, err = original(name)
            if name != "ExecStart" or not when(self.fake.loaded):
                return code, out, err
            reply = json.loads(out)
            return code, json.dumps(dict(reply, data=[*reply["data"], [extra[0], extra, False, 0, 0, 0, 0, 0, 0, 0]])), err
        return patch.object(self.fake, "busctl", busctl)

    def test_an_install_whose_service_runs_another_command_fails_and_restores_the_previous_one(self):
        # A drop-in adds a valid second command to the written service; only the first is the sweep.
        runner = str(self.primary / "scripts" / "linux-cargo-sweep.sh")
        argv = ["/bin/bash", runner, "run"]
        self.assertEqual(self.schedule("linux", "install", SWEEP_MAX_SIZE="50GB")[0], 0)
        previous = self.fake.loaded
        with self.exec_start_after(["/bin/false"], lambda loaded: "80GB" in loaded):
            code, _, err = self.schedule("linux", "install", SWEEP_MAX_SIZE="80GB")
        self.assertEqual(code, 1)
        self.assertIn(f"schedule install failed: the scheduler reports {[argv, ['/bin/false']]} in {self.primary}, "
                      f"expected {argv} in {self.primary}\n", err)
        self.assertNotIn("rollback could not restore", err)
        self.assertEqual(self.fake.loaded, previous)
        self.assertIn("Registered now: Systemd timer loaded", err)
        self.assertNotIn("Then runs", err)
        # With nothing before it, the same read-back leaves nothing registered.
        self.assertEqual(self.schedule("linux", "uninstall")[0], 0)
        with self.exec_start_after(["/bin/false"], lambda loaded: True):
            code, _, err = self.schedule("linux", "install")
        self.assertEqual(code, 1)
        self.assertIn(f"the scheduler reports {[argv, ['/bin/false']]} in {self.primary}", err)
        self.assertIn("No sweep schedule is registered now.", err)
        # Status still describes such a job by its first command and names the one after it.
        self.assertEqual(self.schedule("linux", "install")[0], 0)
        with self.exec_start_after(["/bin/false"], lambda loaded: True):
            code, out, err = self.schedule("linux", "status")
        self.assertEqual(code, 0, err)
        self.assertIn(f"Runner     {runner}\n  Then runs  /bin/false\n", out)

    def test_a_cron_install_that_reads_back_another_command_fails_and_restores_the_previous_entry(self):
        # cron has one command per row: a command chained onto the written row unmanages it, and a
        # second row is a second managed entry; the post-install count refuses both.
        self.fake.manager = False
        self.assertEqual(self.schedule("linux", "install", SWEEP_MAX_SIZE="50GB")[0], 0)
        previous = self.fake.crontab
        original = self.fake.__call__
        for edit, count in ((lambda row: row + " && /bin/false", 0), (lambda row: f"{row}\n{schedule.CRON_MARKER}\n{row}", 2)):
            def written(argv, stdin=None, edit=edit):
                if argv == ["crontab", "-"] and "SWEEP_MAX_SIZE=80GB" in stdin:
                    lines = stdin.split("\n")
                    row = lines.index(schedule.CRON_MARKER) + 1
                    lines[row] = edit(lines[row])
                    stdin = "\n".join(lines)
                return original(argv, stdin)
            self.module.run = written
            try:
                code, _, err = self.schedule("linux", "install", SWEEP_MAX_SIZE="80GB")
            finally:
                self.module.run = self.fake
            with self.subTest(count=count):
                self.assertEqual(code, 1)
                self.assertIn(f"schedule install failed: the crontab holds {count} managed sweep entries, "
                              "expected 1\n", err)
                self.assertNotIn("rollback could not restore", err)
                self.assertEqual(self.fake.crontab, previous)

    def test_a_systemd_rollback_names_a_restored_timer_that_runs_another_command(self):
        runner = str(self.primary / "scripts" / "linux-cargo-sweep.sh")
        argv = ["/bin/bash", runner, "run"]
        self.assertEqual(self.schedule("linux", "install", SWEEP_MAX_SIZE="50GB")[0], 0)
        replaced = []

        # The previous timer comes back from the rollback with its cap and first command, plus a second command.
        def restored_with_more(loaded):
            if "80GB" in loaded:
                replaced.append(True)
            return bool(replaced) and "50GB" in loaded
        self.fake.alter = {"SWEEP_MAX_SIZE": ("80GB", "8GB")}
        with self.exec_start_after(["/bin/true"], restored_with_more):
            code, _, err = self.schedule("linux", "install", SWEEP_MAX_SIZE="80GB")
            self.fake.alter = {}
            self.assertEqual(code, 1)
            self.assertIn("schedule install failed: the new registration runs with other settings: "
                          "SWEEP_MAX_SIZE requested 80GB, registered 8GB\n", err)
            self.assertIn(f"rollback could not restore the previous rusty-biscuit-sweep.timer: it runs "
                          f"{[argv, ['/bin/true']]} in {self.primary}, not {argv} in {self.primary}\n", err)
            self.assertIn("Registered now: Systemd timer loaded", err)
            self.assertIn("  Then runs  /bin/true\n", err)
            code, out, err = self.schedule("linux", "status", SWEEP_MAX_SIZE="50GB")
        self.assertEqual(code, 0, err)
        self.assertIn(f"Runner     {runner}\n  Then runs  /bin/true\n", out)
        # Control: a restored timer with the same commands is not reported.
        self.fake.alter = {"SWEEP_MAX_SIZE": ("80GB", "8GB")}
        code, _, err = self.schedule("linux", "install", SWEEP_MAX_SIZE="80GB")
        self.fake.alter = {}
        self.assertEqual(code, 1)
        self.assertNotIn("rollback could not restore", err)

    def test_policy_differences_compare_only_the_settings_install_writes(self):
        written = {"SWEEP_MAX_SIZE": "80GB", "SWEEP_TIME_DAYS": "14"}
        self.assertEqual(schedule.policy_differences(written, dict(written, PATH="/usr/bin", XPC_SERVICE_NAME="x")), [])
        self.assertEqual(schedule.policy_differences(written, {"SWEEP_MAX_SIZE": "8GB", "SWEEP_LOG": "/x.log"}),
                         ["SWEEP_TIME_DAYS requested 14, registered not set",
                          "SWEEP_MAX_SIZE requested 80GB, registered 8GB",
                          "SWEEP_LOG requested not set, registered /x.log"])
        self.assertEqual(schedule.policy_differences(written, None), ["the registered settings could not be read"])
        self.assertEqual(schedule.policy_differences(written, {"SWEEP_MAX_SIZE": "8GB", "SWEEP_TIME_DAYS": "14"},
                                                     "previously", "restored"),
                         ["SWEEP_MAX_SIZE previously 80GB, restored 8GB"])

    def test_an_install_the_scheduler_reports_with_other_settings_fails_and_restores_the_previous_one(self):
        """Each scheduler starts the job with a different cap (or age) than install wrote."""
        altered = (({"SWEEP_MAX_SIZE": "80GB"}, {"SWEEP_MAX_SIZE": ("80GB", "8GB")},
                    "SWEEP_MAX_SIZE requested 80GB, registered 8GB"),
                   ({"SWEEP_MAX_SIZE": "80GB", "SWEEP_TIME_DAYS": "30"}, {"SWEEP_TIME_DAYS": ("30", "3")},
                    "SWEEP_TIME_DAYS requested 30, registered 3"))
        for provider, platform, manager in (("systemd", "linux", True), ("cron", "linux", False),
                                            ("launchd", "macos", True)):
            with self.subTest(provider=provider):
                self.fake.manager = manager
                self.assertEqual(self.schedule(platform, "install", SWEEP_MAX_SIZE="50GB")[0], 0)
                for requested, alter, named in altered:
                    self.fake.alter = alter
                    code, out, err = self.schedule(platform, "install", **requested)
                    self.fake.alter = {}
                    self.assertEqual(code, 1, out)
                    self.assertIn(f"schedule install failed: the new registration runs with other settings: {named}\n",
                                  err)
                    self.assertNotIn("rollback could not restore", err)
                    self.assertIn(f"Registered now: {schedule.PROVIDER_LABELS[provider]}", err)
                    # The previous registration is what the scheduler reports, and status shows its own cap.
                    [found] = self.inspect(platform)
                    self.assertEqual((found.provider, found.environment["SWEEP_MAX_SIZE"]), (provider, "50GB"))
                    status = self.schedule(platform, "status", SWEEP_MAX_SIZE="80GB")[1]
                    self.assertIn("Settings   SWEEP_MAX_SIZE=50GB (manual 80GB)", status)
                # With nothing registered before, a mismatch leaves nothing registered.
                self.assertEqual(self.schedule(platform, "uninstall")[0], 0)
                self.fake.alter = altered[0][1]
                code, _, err = self.schedule(platform, "install", SWEEP_MAX_SIZE="80GB")
                self.fake.alter = {}
                self.assertEqual(code, 1)
                self.assertIn(altered[0][2], err)
                self.assertIn("No sweep schedule is registered now.", err)
                self.assertEqual(self.inspect(platform), [])
                # Control: the same request read back unchanged installs, and the defaults do too.
                self.assertEqual(self.schedule(platform, "install", SWEEP_MAX_SIZE="80GB")[0], 0)
                self.assertEqual(self.inspect(platform)[0].environment["SWEEP_MAX_SIZE"], "80GB")
                code, _, err = self.schedule(platform, "install")
                self.assertEqual(code, 0, err)
                self.assertIn("Settings   same as the manual preview", self.schedule(platform, "status")[1])
                self.assertEqual(self.schedule(platform, "uninstall")[0], 0)

    def test_an_unloaded_unit_file_reports_its_first_command_as_systemd_would_run_it(self):
        self.fake.manager = False
        self.units.mkdir(parents=True)
        service = self.units / "rusty-biscuit-sweep.service"
        first, second = "/opt/a b/linux-cargo-sweep.sh", "/opt/other.sh"
        for text, argv, invocation in (
                (f'ExecStart=/bin/bash "{first}" run\nExecStart={second}\n', ["/bin/bash", first, "run"],
                 [["/bin/bash", first, "run"], [second]]),
                (f"ExecStart={second}\nExecStart=\nExecStart=/bin/bash {first.replace(' ', '_')} run\n",
                 ["/bin/bash", first.replace(" ", "_"), "run"], [["/bin/bash", first.replace(" ", "_"), "run"]]),
                (f"ExecStart={second}\nExecStart=\n", [], []),
                ("WorkingDirectory=/opt\n", None, None)):
            with self.subTest(text=text):
                service.write_text("[Service]\n" + text)
                [found] = self.inspect()
                self.assertEqual((found.provider, found.loaded, found.argv), ("systemd", False, argv))
                self.assertEqual(found.invocation, invocation)
                [(_, _, details)] = schedule.describe([found], {})
                self.assertEqual([line for line in details if line.startswith("Then runs")],
                                 [f"Then runs  {shlex.join(command)}" for command in (invocation or [])[1:]])

    def test_launch_agent_files_with_invalid_shapes_are_reported_not_trusted(self):
        plist = self.home / "Library" / "LaunchAgents" / f"{schedule.LABEL}.plist"
        plist.parent.mkdir(parents=True)
        runner = str(self.primary / "scripts" / "macos-cargo-sweep.sh")
        control = {"Label": schedule.LABEL, "ProgramArguments": ["/bin/bash", runner, "run"],
                   "WorkingDirectory": str(self.primary), "EnvironmentVariables": {"SWEEP_TIME_DAYS": "7"}}

        def read(document):
            plist.write_bytes(document if isinstance(document, bytes) else plistlib.dumps(document))
            [found] = self.inspect("macos")
            return found

        found = read(control)
        self.assertEqual((found.loaded, found.argv, found.directory, found.environment, found.problems, found.blockers),
                         (False, ["/bin/bash", runner, "run"], str(self.primary), {"SWEEP_TIME_DAYS": "7"}, [], []))
        valid = plistlib.dumps(control)
        duplicate = valid.replace(b"<key>WorkingDirectory</key>",
                                  b"<key>ProgramArguments</key><array><string>/b</string></array>"
                                  b"<key>WorkingDirectory</key>", 1)
        cells = [
            ({k: v for k, v in control.items() if k != "ProgramArguments"}, "ProgramArguments is missing"),
            (dict(control, ProgramArguments=runner), "ProgramArguments is not a string array"),
            (dict(control, ProgramArguments=["/bin/bash", 5]), "ProgramArguments is not a string array"),
            (dict(control, ProgramArguments=[5]), "ProgramArguments is not a string array"),
            (dict(control, WorkingDirectory=5), "WorkingDirectory is not a string"),
            (dict(control, EnvironmentVariables=["SWEEP_TIME_DAYS=7"]), "EnvironmentVariables is not a dictionary"),
            (dict(control, EnvironmentVariables={"SWEEP_TIME_DAYS": 7}), "EnvironmentVariables is not a dictionary"),
            (duplicate, "duplicate key 'ProgramArguments'"),
            (valid + b"<plist/>", "not well-formed"),
            (valid[:-20], "not well-formed"),
        ]
        for document, problem in cells:
            with self.subTest(problem=problem, document=str(document)[-60:]):
                found = read(document)
                self.assertEqual((found.provider, found.loaded, found.source), ("launchd", False, str(plist)))
                self.assertEqual(len(found.problems), 1, found.problems)
                self.assertTrue(found.problems[0].startswith(f"could not read {plist}: "), found.problems[0])
                self.assertIn(problem, found.problems[0])
                self.assertEqual(found.blockers, ["the registered command could not be read"])
                self.assertIn("Settings   unknown (the registration could not be read)",
                              schedule.describe([found], {})[0][2])

        found = read(dict(control, ProgramArguments=[]))
        self.assertEqual((found.argv, found.problems, found.blockers), ([], [], ["no command is registered"]))
        # The interpreter launchd starts is checked apart from the script and directory it is given.
        gone = str(self.root / "gone" / "bash")
        for argv, directory, blockers in (
                (["bash", runner, "run"], str(self.primary), []),
                ([gone, runner, "run"], str(self.primary), [f"interpreter missing: {gone}"]),
                ([gone, f"{gone}.sh", "run"], gone, [f"interpreter missing: {gone}", f"runner missing: {gone}.sh",
                                                    f"working directory missing: {gone}"])):
            with self.subTest(argv=argv):
                found = read(dict(control, ProgramArguments=argv, WorkingDirectory=directory))
                self.assertEqual((found.problems, found.blockers), ([], blockers))
                details = schedule.describe([found], {})[0][2]
                self.assertEqual([detail for detail in details if detail.startswith("Cannot start: ")],
                                 [f"Cannot start: {blocker}" for blocker in blockers])
        # The same distinction holds for a loaded job, read from `launchctl print`.
        self.fake.agent = (f"gui/{os.getuid()}", [], str(self.primary), {})
        [found] = self.inspect("macos")
        self.assertEqual((found.loaded, found.argv, found.blockers), (True, [], ["no command is registered"]))
        self.assertEqual(self.schedule("macos", "status")[0], 0)
        # A loaded job whose `launchctl print` has no arguments block is unknown, not empty.
        self.fake.agent = (f"gui/{os.getuid()}", ["/bin/bash", runner, "run"], str(self.primary), {})
        original = self.fake.launchctl

        def without_arguments(rest):
            code, out, err = original(rest)
            return code, re.sub(r"\targuments = \{\n(?:\t\t.*\n)*\t\}\n", "", out), err
        with patch.object(self.fake, "launchctl", without_arguments):
            [found] = self.inspect("macos")
        self.assertEqual((found.loaded, found.argv, found.blockers),
                         (True, None, ["the registered command could not be read"]))
        self.assertIn("launchctl did not report the job's arguments", found.problems)

    def test_status_reads_the_registration_without_changing_it(self):
        manual = schedule.policy_environment(report.load_settings({"HOME": str(self.home)}))
        mutating = {"start", "stop", "restart", "enable", "disable", "daemon-reload", "set-property", "bootstrap",
                    "bootout", "enable", "kickstart", "enable-linger", "-", "-r"}

        def state():
            files = {path: path.read_bytes() for path in sorted(self.home.rglob("*")) if path.is_file()}
            return files, self.fake.crontab, self.fake.loaded, self.fake.active, self.fake.agent

        for platform, setting, value in (("linux", "SWEEP_MAX_SIZE", "90GB"), ("macos", "SWEEP_TIME_DAYS", "7")):
            with self.subTest(platform=platform):
                self.assertEqual(self.schedule(platform, "install", **{setting: value})[0], 0)
                self.fake.crontab = "MAILTO=x\n" if platform == "linux" else self.fake.crontab
                before, self.fake.calls = state(), []
                code, out, err = self.schedule(platform, "status")
                self.assertEqual(code, 0, err)
                self.assertEqual(state(), before)
                self.assertTrue(self.fake.calls)
                self.assertEqual([call for call in self.fake.calls if mutating & set(call[1:])], [])
                # The registered value is what the scheduled job uses; the manual one is named beside it.
                self.assertIn(f"Settings   {setting}={value} (manual {manual[setting]})", out)
                same = self.schedule(platform, "status", **{setting: value})[1]
                self.assertIn("Settings   same as the manual preview", same)


class LauncherTests(unittest.TestCase):
    """`sweep.sh` reaches the engine and reports discovery and settings errors before any work."""

    def test_errors_stop_before_any_cleanup(self):
        with tempfile.TemporaryDirectory() as directory:
            env = dict(os.environ, PATH=f"{directory}:{os.environ['PATH']}")
            marker = Path(directory) / "cargo-ran"
            (Path(directory) / "cargo").write_text(f"#!/bin/sh\ntouch '{marker}'\n")
            (Path(directory) / "cargo").chmod(0o755)
            missing = subprocess.run(["bash", str(SCRIPTS / "sweep.sh"), "no such root"], cwd=directory,
                                     env=env, capture_output=True, text=True)
            self.assertEqual((missing.returncode, missing.stdout), (1, ""))
            self.assertEqual(missing.stderr, "sweep: no such root: the requested sweep root does not exist\n")
            invalid = subprocess.run(["bash", str(SCRIPTS / "sweep.sh"), "--dry-run", directory], cwd=directory,
                                     env=dict(env, SWEEP_MIN_FREE_GIB="lots"), capture_output=True, text=True)
            self.assertEqual(invalid.returncode, 2)
            self.assertIn("SWEEP_MIN_FREE_GIB must be a non-negative integer, got: lots", invalid.stderr)
            self.assertFalse(marker.exists())


class RunnerOutputTests(unittest.TestCase):
    """The scheduled runners finish cleanup when the output recording it stops accepting writes."""

    # Over 64 KiB, more than a pipe buffer, so a relay that stopped reading would stall the cleanup,
    # yet under the 2000 lines at which the Linux runner trims its log.
    LINES, PAD = 1500, "x" * 40

    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        scripts = self.root / "scripts"
        scripts.mkdir()
        for name in ("linux-cargo-sweep.sh", "macos-cargo-sweep.sh", "cargo-path.sh"):
            shutil.copyfile(SCRIPTS / name, scripts / name)
        # The engine's stand-in, started as the runners start sweep.sh, marks where the cleanup reached.
        (scripts / "sweep.sh").write_text(
            'touch "$SWEEP_MARKS/started"\n'
            f'for i in $(seq {self.LINES}); do echo "cleanup output line $i: {self.PAD}"; done\n'
            'touch "$SWEEP_MARKS/finished"\nexit "${SWEEP_FAKE_EXIT:-0}"\n')
        self.marks = self.root / "marks"
        self.marks.mkdir()
        self.env = dict(os.environ, HOME=str(self.root), XDG_STATE_HOME=str(self.root / "state"),
                        SWEEP_MARKS=str(self.marks))
        self.env.pop("SWEEP_LOG", None)

    def run_runner(self, name, stdout=subprocess.PIPE, **env):
        """Run `name run`; assert the cleanup started and finished; return the completed process."""
        for mark in self.marks.iterdir():
            mark.unlink()
        done = subprocess.run(["bash", str(self.root / "scripts" / name), "run"], cwd=self.root,
                              env=dict(self.env, **env), stdout=stdout, stderr=subprocess.PIPE,
                              stdin=subprocess.DEVNULL, text=True, timeout=60)
        self.assertEqual(sorted(mark.name for mark in self.marks.iterdir()), ["finished", "started"], done.stderr)
        return done

    def failing_outputs(self):
        """(descriptor, OS reason) outputs that open but refuse writes: a full device, and a pipe nobody reads."""
        outputs = []
        if os.path.exists("/dev/full"):
            full = os.open("/dev/full", os.O_WRONLY)
            self.addCleanup(os.close, full)
            outputs.append((full, "No space left on device"))
        read, write = os.pipe()
        os.close(read)
        self.addCleanup(os.close, write)
        outputs.append((write, "the output was closed"))
        return outputs

    @unittest.skipUnless(sys.platform.startswith("linux"), "the Linux runner (GNU date)")
    def test_a_linux_run_whose_log_refuses_writes_still_sweeps_and_reports_the_lost_history(self):
        # /dev/full opens, and every write to it fails with ENOSPC.
        done = self.run_runner("linux-cargo-sweep.sh", SWEEP_LOG="/dev/full")
        self.assertEqual((done.returncode, done.stdout), (1, ""))
        self.assertEqual(done.stderr, "sweep: history unavailable: could not write to /dev/full: No space left on device\n")
        # A cleanup failure keeps its own status.
        self.assertEqual(self.run_runner("linux-cargo-sweep.sh", SWEEP_LOG="/dev/full", SWEEP_FAKE_EXIT="3").returncode, 3)
        # Control: a writable log records the whole bracketed run, and the run succeeds.
        log = self.root / "state" / "rusty-biscuit-sweep.log"
        done = self.run_runner("linux-cargo-sweep.sh")
        self.assertEqual((done.returncode, done.stderr), (0, ""))
        self.assertRegex(log.read_text(), rf"\A=== \S+ ===\n(cleanup output line \d+: {self.PAD}\n){{{self.LINES}}}=== exit 0 ===\n\Z")

    @unittest.skipUnless(sys.platform.startswith("linux"), "the Linux runner (GNU date)")
    def test_a_linux_run_without_its_log_still_sweeps_when_the_scheduler_output_refuses_writes(self):
        log = self.root / "log-is-a-directory"
        log.mkdir()
        for output, reason in self.failing_outputs():
            with self.subTest(reason=reason):
                done = self.run_runner("linux-cargo-sweep.sh", stdout=output, SWEEP_LOG=str(log))
                self.assertEqual(done.returncode, 1)
                self.assertEqual(done.stderr, f"sweep: history unavailable: could not append to {log}: Is a directory\n"
                                              "sweep: history unavailable: could not write to the scheduler output: "
                                              f"{reason}\n")

    @unittest.skipUnless(sys.platform.startswith("linux"), "the Linux runner (GNU date)")
    def test_a_linux_log_that_cannot_be_trimmed_is_reported_and_keeps_the_result(self):
        log = self.root / "state" / "rusty-biscuit-sweep.log"
        log.parent.mkdir()
        log.write_text("older run\n" * 2500)
        (self.root / "state" / "rusty-biscuit-sweep.log.tmp").mkdir()
        done = self.run_runner("linux-cargo-sweep.sh")
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual(done.stderr, f"sweep: {log} was not trimmed: Is a directory\n")
        self.assertTrue(log.read_text().endswith("=== exit 0 ===\n"))
        self.assertEqual(len(log.read_text().splitlines()), 2500 + self.LINES + 2)
        # Control: the same log is trimmed to its newest 1000 lines.
        (self.root / "state" / "rusty-biscuit-sweep.log.tmp").rmdir()
        done = self.run_runner("linux-cargo-sweep.sh")
        self.assertEqual((done.returncode, done.stderr), (0, ""))
        self.assertEqual(len(log.read_text().splitlines()), 1000)

    @unittest.skipUnless(sys.platform.startswith("linux"), "the Linux runner (GNU date)")
    def test_a_cron_job_writes_the_log_status_resolves_from_its_crontab(self):
        runner = str(self.root / "scripts" / "linux-cargo-sweep.sh")
        knobs = {knob: "1" for knob in schedule.KNOBS}
        inline = str(self.root / "inline logs" / "job.log")
        cells = {"a crontab-wide XDG_STATE_HOME": ([f"XDG_STATE_HOME='{self.root / 'job state'}'"], knobs),
                 "a crontab-wide HOME": ([f'HOME = "{self.root / "other home"}"'], knobs),
                 "an inline SWEEP_LOG over a crontab-wide one": ([f"SWEEP_LOG={self.root / 'wide.log'}"],
                                                                 dict(knobs, SWEEP_LOG=inline))}
        expected = [str(self.root / "job state" / "rusty-biscuit-sweep.log"),
                    str(self.root / "other home" / ".local" / "state" / "rusty-biscuit-sweep.log"), inline]
        for (cell, (settings, environment)), log in zip(cells.items(), expected):
            with self.subTest(cell=cell):
                lines = ["MAILTO=me@example.com", *settings, schedule.CRON_MARKER,
                         schedule.cron_entry(str(self.root), runner, environment)]
                found = schedule.Registration("cron", True, "crontab")
                found.argv, found.directory, found.environment = schedule.parse_cron_command(lines[-1])
                schedule.registered_log_run(found, schedule.cron_settings(lines, len(lines) - 1))
                # cron starts the command's shell with its own HOME and the crontab's settings, and nothing else.
                cron = {"HOME": str(self.root), "PATH": "/usr/bin:/bin", "SWEEP_MARKS": str(self.marks),
                        **schedule.cron_settings(lines, len(lines) - 1)}
                for mark in self.marks.iterdir():
                    mark.unlink()
                done = subprocess.run(["/bin/sh", "-c", lines[-1].split(None, 5)[5].replace("\\%", "%")], env=cron,
                                      capture_output=True, text=True, stdin=subprocess.DEVNULL, timeout=60)
                self.assertEqual((done.returncode, done.stderr), (0, ""))
                self.assertEqual(sorted(mark.name for mark in self.marks.iterdir()), ["finished", "started"])
                self.assertEqual(found.log, log)
                self.assertTrue(Path(log).read_text().endswith("=== exit 0 ===\n"), log)

    def test_a_macos_run_whose_output_refuses_writes_still_sweeps_and_exits_nonzero(self):
        for output, reason in self.failing_outputs():
            with self.subTest(reason=reason):
                done = self.run_runner("macos-cargo-sweep.sh", stdout=output)
                self.assertEqual(done.returncode, 1)
                self.assertEqual(done.stderr, f"sweep: history unavailable: could not write the run's output: {reason}\n")
                failed = self.run_runner("macos-cargo-sweep.sh", stdout=output, SWEEP_FAKE_EXIT="3")
                self.assertEqual(failed.returncode, 3)
        # Control: launchd's log receives the whole bracketed run.
        done = self.run_runner("macos-cargo-sweep.sh")
        self.assertEqual((done.returncode, done.stderr), (0, ""))
        self.assertRegex(done.stdout, rf"\A=== \S+ ===\n(cleanup output line \d+: {self.PAD}\n){{{self.LINES}}}=== exit 0 ===\n\Z")


class PreflightTests(unittest.TestCase):
    """`storage-preflight.sh` as Git Bash runs it on Windows, with stub native tools and real Git."""

    LOW, HIGH = 1024, 60 * 1024 * 1024  # KiB free, against the default 50 GiB floor

    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name).resolve()
        self.tools = self.root / "bin"
        self.tools.mkdir()
        self.primary = self.root / "repo"
        self.primary.mkdir()
        git(self.primary, "init", "-q")
        crate(self.primary, "fixture")
        git(self.primary, "add", "-A")
        git(self.primary, "commit", "-q", "-m", "fixture")
        self.linked = self.root / "linked wt"
        git(self.primary, "worktree", "add", "-q", "-b", "linked", str(self.linked))
        stubs = {
            "uname": 'echo MINGW64_NT-10.0-26100\n',
            "cargo": 'printf \'{"packages":[],"target_directory":"%s/target"}\\n\' "$PWD"\n',
            "jq": 'exec python3 -c \'import json, sys; print(json.load(sys.stdin)["target_directory"])\'\n',
            # -u keeps the POSIX path; -aw spells it the way Windows would.
            "cygpath": '[ "$1" = -u ] && echo "$2" || echo "W:$2" | tr / \'\\\\\'\n',
            # Each call answers with the next free-space reading.
            "df": 'n=$(cat "$FIXTURE/df-calls" 2>/dev/null || echo 0); echo $((n + 1)) > "$FIXTURE/df-calls"\n'
                  'set -- $FIXTURE_FREE; shift "$n" 2>/dev/null || true\n'
                  'echo "Filesystem 1024-blocks Used Available Capacity Mounted"\n'
                  'echo "C: 100000000 1000 ${1:-0} 1% /c"\n',
            "powershell.exe": 'printf "%s\\n" "$@" > "$FIXTURE/powershell"; exit "${FIXTURE_PS_EXIT:-0}"\n',
        }
        for name, body in stubs.items():
            (self.tools / name).write_text("#!/bin/bash\n" + body)
            (self.tools / name).chmod(0o755)
        system = [os.path.dirname(shutil.which(tool)) for tool in ("git", "python3", "awk")]
        self.env = {"PATH": os.pathsep.join([str(self.tools), *dict.fromkeys(system), "/usr/bin", "/bin"]),
                    "HOME": str(self.root), "FIXTURE": str(self.root)}

    def preflight(self, cwd, *free, **env):
        (self.root / "df-calls").unlink(missing_ok=True)
        (self.root / "powershell").unlink(missing_ok=True)
        result = subprocess.run(["bash", str(SCRIPTS / "storage-preflight.sh")], cwd=cwd, capture_output=True,
                                text=True, env=dict(self.env, FIXTURE_FREE=" ".join(map(str, free)), **env))
        recorded = self.root / "powershell"
        return result, recorded.read_text().splitlines() if recorded.exists() else None

    def windows(self, path):
        return "W:" + str(path).replace("/", "\\")

    def test_a_low_volume_reclaims_only_the_building_checkout_with_native_arguments(self):
        result, native = self.preflight(self.linked / "src", self.LOW, self.HIGH, BISCUIT_BUILD_SWEEP_MAX_GB="25")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(native, ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File",
                                  self.windows(SCRIPTS / "windows-cargo-sweep.ps1"), "-Operation", "run",
                                  "-RepoRoot", self.windows(self.linked), "-MaxSizeGB", "25"])
        self.assertIn("below 50 GiB free; attempting the 25 GB Windows artifact cap", result.stderr)
        self.assertIn("Cargo storage preflight restored 60.0 GiB free (required: 50 GiB).", result.stderr)

    def test_reclaim_outcomes_are_reported_when_headroom_stays_low(self):
        for case, free, env, message in (
            ("completed", (self.LOW, self.LOW), {}, "reclaim completed, but did not restore the required headroom"),
            ("failed", (self.LOW, self.LOW), {"FIXTURE_PS_EXIT": "3"}, "reclaim failed with exit 3"),
        ):
            with self.subTest(case=case):
                result, native = self.preflight(self.primary, *free, **env)
                self.assertEqual(result.returncode, 1, result.stderr)
                self.assertEqual(native[native.index("-RepoRoot") + 1], self.windows(self.primary))
                self.assertIn("Cargo storage preflight failed.", result.stderr)
                self.assertIn(f"Automatic Cargo artifact {message}.", result.stderr)

    def test_no_reclaim_runs_when_it_is_not_needed_allowed_or_anchored(self):
        outside = self.root / "outside"
        crate(outside, "outside")
        for case, cwd, free, env, code, message in (
            ("roomy", self.linked, (self.HIGH,), {}, 0, None),
            ("disabled", self.linked, (self.LOW,), {"BISCUIT_BUILD_AUTO_SWEEP": "0"}, 1, "preflight failed"),
            ("outside Git", outside, (self.LOW, self.LOW), {}, 1,
             "reclaim was skipped: this build is not inside a Git checkout"),
            ("invalid cap", self.linked, (self.LOW,), {"BISCUIT_BUILD_SWEEP_MAX_GB": "0"}, 2,
             "BISCUIT_BUILD_SWEEP_MAX_GB must be an integer from 1 to 1000, got: 0"),
        ):
            with self.subTest(case=case):
                result, native = self.preflight(cwd, *free, **env)
                self.assertEqual(result.returncode, code, result.stderr)
                self.assertIsNone(native)
                if message:
                    self.assertIn(message, result.stderr)
                else:
                    self.assertEqual(result.stderr, "")


FIXTURE_GIT = ("-c", "user.name=Sweep Fixture", "-c", "user.email=sweep-fixture@example.invalid",
               "-c", "init.defaultBranch=main", "-c", "commit.gpgsign=false")


def git(cwd, *args):
    env = dict(os.environ, GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1")
    subprocess.run(["git", *FIXTURE_GIT, "-C", str(cwd), *args], check=True, capture_output=True, env=env)


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)


def pin_toolchain(directory):
    """Build `directory` with this repository's Rust, not the host default.

    cargo-sweep recognizes a profile by its `.fingerprint` directory. A newer
    default toolchain can lay `target` out without one, which would test a
    layout this repository's targets do not have.
    """
    shutil.copyfile(SCRIPTS.parent / "rust-toolchain.toml", directory / "rust-toolchain.toml")


def settle():
    """Make `st_blocks` final: ZFS allocates, and compresses, only when a write reaches disk."""
    os.sync()


def allocated(path):
    return os.lstat(path).st_blocks * 512


def crate(directory, name, *, workspace=False):
    write(directory / "Cargo.toml", f'[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2021"\n'
          + ("\n[workspace]\n" if workspace else ""))
    write(directory / "src" / "lib.rs", "")


class ScopeFixture(unittest.TestCase):
    """A primary checkout, two linked worktrees, a stale registration, and a nested clone."""

    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name).resolve()
        self.primary = self.root / "repo"
        self.primary.mkdir()
        git(self.primary, "init", "-q")
        crate(self.primary, "fixture")
        # Deliberately invalid and without output: discovery must never ask Cargo about it.
        write(self.primary / "tests" / "fixtures" / "bad" / "Cargo.toml", "[package\n")
        git(self.primary, "add", "-A")
        git(self.primary, "commit", "-q", "-m", "fixture")
        self.linked = self.root / "linked one"
        self.locked = self.root / "locked two"
        stale = self.root / "stale"
        git(self.primary, "worktree", "add", "-q", "-b", "one", str(self.linked))
        git(self.primary, "worktree", "add", "-q", "--detach", "--lock", "--reason", "held for\n a test",
            str(self.locked))
        git(self.primary, "worktree", "add", "-q", "-b", "stale", str(stale))
        shutil.rmtree(stale)
        self.clone = self.primary / "vendor" / "clone"
        self.clone.mkdir(parents=True)
        git(self.clone, "init", "-q")
        crate(self.clone, "clone")
        (self.clone / "target").mkdir()

    def configure(self, checkout, target):
        write(checkout / ".cargo" / "config.toml", f"[build]\ntarget-dir = {str(target)!r}\n")

    def selected(self, selection):
        return [Path(root.resolved) for root in selection.roots]


class WorktreeScopeTests(ScopeFixture):
    def test_every_live_worktree_selects_the_same_roots_and_targets(self):
        results = []
        for launch in (self.primary, self.linked, self.locked / "src"):
            selection = scope.select_roots(launch_dir=launch)
            targets = scope.collect_targets(selection)
            results.append((self.selected(selection), [(t.path, [u.path for u in t.users]) for t in targets.targets],
                            [(s.path, s.reason) for s in selection.skipped]))
            self.assertTrue(targets.complete, targets.issues)
        self.assertEqual(results[0], results[1])
        self.assertEqual(results[0], results[2])
        roots, targets, skipped = results[0]
        self.assertEqual(roots, [self.primary, self.linked, self.locked])
        self.assertEqual([path for path, _ in targets],
                         [str(self.primary / "target"), str(self.linked / "target"), str(self.locked / "target")])
        self.assertEqual(skipped, [(str(self.root / "stale"), "prunable")])

        selection = scope.select_default(self.linked)
        self.assertEqual([(root.origin, root.locked, root.detached) for root in selection.roots],
                         [("primary", False, False), ("linked", False, False), ("linked", True, True)])
        self.assertEqual(selection.roots[1].path, str(self.linked))
        self.assertFalse(any(str(self.clone) in path for path, _ in targets))

    def test_a_shared_configured_target_is_one_target_with_every_user(self):
        shared = self.root / "shared out"
        shared.mkdir()
        for checkout in (self.primary, self.linked, self.locked):
            self.configure(checkout, shared)
        # A nested project whose output is reached through a symlink is resolved
        # to the physical directory before scope checks.
        aliased = self.root / "aliased out"
        aliased.mkdir()
        crate(self.primary / "tools" / "helper", "helper", workspace=True)
        (self.primary / "tools" / "helper" / "target").symlink_to(aliased, target_is_directory=True)

        result = scope.collect_targets(scope.select_default(self.locked))
        self.assertTrue(result.complete, result.issues)
        self.assertEqual([(Path(t.path), [Path(u.resolved) for u in t.users]) for t in result.targets],
                         [(shared, [self.primary, self.linked, self.locked])])
        self.assertEqual(result.targets[0].manifest, str(self.primary / "Cargo.toml"))
        self.assertEqual(result.targets[0].owner.cwd, str(self.primary))

        for checkout in (self.primary, self.linked, self.locked):
            (checkout / ".cargo" / "config.toml").unlink()
        result = scope.collect_targets(scope.select_default(self.locked))
        self.assertTrue(result.complete, result.issues)
        self.assertEqual([Path(t.path) for t in result.targets][:2], [self.primary / "target", aliased])
        self.assertEqual(result.targets[1].manifest, str(self.primary / "tools" / "helper" / "Cargo.toml"))

    def test_a_worktree_registered_inside_the_primary_and_a_symlinked_launch_keep_one_scope(self):
        nested = self.primary / "worktrees" / "nested wt"
        git(self.primary, "worktree", "add", "-q", "-b", "nested", str(nested))
        alias = self.root / "alias to linked"
        alias.symlink_to(self.linked, target_is_directory=True)
        results = []
        for launch in (self.primary, nested / "src", alias):
            selection = scope.select_roots(launch_dir=launch)
            targets = scope.collect_targets(selection)
            self.assertTrue(targets.complete, targets.issues)
            results.append(([Path(root.resolved) for root in selection.roots],
                            [(Path(t.path), Path(t.owner.resolved), [Path(u.resolved) for u in t.users])
                             for t in targets.targets]))
        self.assertEqual(results[0], results[1])
        self.assertEqual(results[0], results[2])
        roots, targets = results[0]
        self.assertEqual(roots, [self.primary, self.linked, self.locked, nested])
        # The primary's walk does not claim the nested worktree's project or output.
        self.assertEqual(targets, [(checkout / "target", checkout, [checkout]) for checkout in roots])

    def test_explicit_roots_change_only_the_selected_artifact_scope(self):
        alias = self.root / "alias"
        alias.symlink_to(self.linked, target_is_directory=True)
        outside = self.root / "plain"
        crate(outside, "plain")
        selection = scope.select_explicit(["linked one", "alias", str(self.primary / "src"), "plain"], self.root)
        self.assertEqual([(Path(r.scope), Path(r.cwd)) for r in selection.roots],
                         [(self.linked, self.linked), (self.primary / "src", self.primary), (outside, outside)])
        self.assertEqual([Path(c.resolved) for c in selection.protected], [self.primary, self.linked, self.locked])
        self.assertIsNone(selection.roots[2].checkout)
        result = scope.collect_targets(selection)
        self.assertTrue(result.complete, result.issues)
        self.assertEqual([Path(t.path) for t in result.targets], [self.linked / "target", outside / "target"])

        for given, code in (("missing", "root-missing"), ("plain/Cargo.toml", "root-not-directory")):
            with self.assertRaises(scope.ScopeError) as raised:
                scope.select_explicit([given], self.root)
            self.assertEqual((raised.exception.location, raised.exception.code), (given, code))
        with self.assertRaises(scope.ScopeError) as raised:
            scope.select_roots(launch_dir=outside)
        self.assertEqual(raised.exception.code, "outside-git")

    def test_targets_outside_the_selected_checkouts_are_skipped_and_named(self):
        selection = scope.select_explicit([str(self.linked)], self.root)
        for target, reason in ((self.primary / "out", "unselected-checkout"),
                               (self.locked, "checkout-root"),
                               (self.root, "contains-checkout"),
                               (self.clone / "target", "unselected-checkout")):
            with self.subTest(target=target):
                self.configure(self.linked, target)
                result = scope.collect_targets(selection)
                self.assertEqual(result.targets, [])
                self.assertEqual([(Path(s.path), s.reason, s.users) for s in result.skipped],
                                 [(target, reason, (str(self.linked),))])
        # A configured path that reaches an unselected checkout through a symlink is judged where it lands.
        alias = self.root / "alias to primary"
        alias.symlink_to(self.primary, target_is_directory=True)
        self.configure(self.linked, alias / "out")
        result = scope.collect_targets(selection)
        self.assertEqual(result.targets, [])
        self.assertEqual([(Path(s.path), s.reason) for s in result.skipped],
                         [(self.primary / "out", "unselected-checkout")])
        external = self.root / "external" / "not yet built"
        self.configure(self.linked, external)
        result = scope.collect_targets(selection)
        self.assertEqual([(Path(t.path), t.present) for t in result.targets], [(external, False)])

    def test_reused_deleted_and_denied_paths_have_located_outcomes(self):
        reused = self.root / "reused"
        git(self.primary, "worktree", "add", "-q", "-b", "reused", str(reused))
        shutil.rmtree(reused)
        git(reused.parent, "init", "-q", str(reused))
        selection = scope.select_default(self.primary)
        self.assertNotIn(reused, self.selected(selection))
        self.assertIn((str(reused), "foreign"), [(s.path, s.reason) for s in selection.skipped])

        denied = self.primary / "crates" / "private"
        denied.mkdir(parents=True)
        denied.chmod(0)
        self.addCleanup(denied.chmod, 0o755)
        result = scope.collect_targets(selection)
        self.assertFalse(result.complete)
        self.assertEqual([(i.location, i.code) for i in result.issues], [(str(denied), "directory-unreadable")])
        self.assertEqual(len(result.targets), 3)

        guarded = self.root / "guarded"
        git(self.primary, "worktree", "add", "-q", "-b", "guarded", str(guarded / "worktree"))
        guarded.chmod(0)
        self.addCleanup(guarded.chmod, 0o755)
        with self.assertRaises(scope.ScopeError) as raised:
            scope.select_default(self.primary)
        self.assertEqual((raised.exception.location, raised.exception.code),
                         (str(guarded / "worktree"), "worktree-unreadable"))
        guarded.chmod(0o755)

        linked_target = next(t for t in result.targets if t.owner.resolved == str(self.linked))
        self.assertIsNone(scope.revalidate(linked_target))
        shutil.rmtree(self.linked)
        self.assertEqual(scope.revalidate(linked_target).code, "owner-missing")

    @unittest.skipIf(AS_ROOT, "root reads directories whose permissions are removed")
    def test_a_manifest_that_cannot_be_checked_is_named_not_passed_over(self):
        project = self.primary / "crates" / "listed"
        write(project / "Cargo.toml", "[package]\nname = 'listed'\n")
        (project / "target").mkdir()
        # Listed, but nothing inside can be inspected.
        project.chmod(0o644)
        self.addCleanup(project.chmod, 0o755)
        result = scope.collect_targets(scope.select_default(self.primary))
        self.assertEqual([(i.location, i.code) for i in result.issues], [(str(project), "directory-unreadable")])
        self.assertIn("cannot check its Cargo manifest", result.issues[0].detail)

    def test_schedules_anchor_only_to_a_current_primary_checkout(self):
        with self.assertRaises(scope.ScopeError) as raised:
            scope.check_primary_anchor(self.linked, "linux-cargo-sweep.sh")
        self.assertEqual((raised.exception.location, raised.exception.code), (str(self.primary), "primary-outdated"))
        self.assertIn("scripts/linux-cargo-sweep.sh", str(raised.exception))
        self.assertIn("just install-sweep", str(raised.exception))
        for name in ("linux-cargo-sweep.sh", *scope.UNIX_CONTRACT_FILES):
            write(self.primary / "scripts" / name, f"#!/bin/sh\n{scope.CONTRACT_MARKER}\n")
        self.assertEqual(Path(scope.check_primary_anchor(self.linked, "linux-cargo-sweep.sh").resolved),
                         self.primary)

        bare = self.root / "bare.git"
        git(self.root, "clone", "-q", "--bare", str(self.primary), str(bare))
        git(bare, "worktree", "add", "-q", "-b", "from-bare", str(self.root / "from bare"))
        self.assertEqual(self.selected(scope.select_default(self.root / "from bare")), [self.root / "from bare"])
        with self.assertRaises(scope.ScopeError) as raised:
            scope.check_primary_anchor(self.root / "from bare", "linux-cargo-sweep.sh")
        self.assertEqual((raised.exception.location, raised.exception.code), (str(bare), "primary-unusable"))


class WorktreeListShapeTests(unittest.TestCase):
    def test_records_keep_verbatim_values_and_ignore_unknown_attributes(self):
        records = scope.parse_worktree_list(
            b"worktree /a b\nc\0HEAD 1\0branch refs/heads/x\0\0"
            b"worktree /d\0detached\0locked held for\n a test\0future-flag\0\0", "anchor")
        self.assertEqual(records, [
            {"worktree": "/a b\nc", "HEAD": "1", "branch": "refs/heads/x"},
            {"worktree": "/d", "detached": None, "locked": "held for\n a test", "future-flag": None},
        ])

    def test_invalid_streams_are_located_errors(self):
        for data in (b"", b"worktree /a\0", b"worktree /a\0\0worktree /b\0", b"HEAD 1\0\0",
                     b"worktree \0\0", b"worktree\0\0", b"worktree /a\0worktree /b\0\0",
                     b"worktree /a\0\0\0worktree /b\0\0"):
            with self.subTest(data=data), self.assertRaises(scope.ScopeError) as raised:
                scope.parse_worktree_list(data, "anchor")
            self.assertEqual((raised.exception.location, raised.exception.code), ("anchor", "worktree-list-invalid"))


class CargoMetadataShapeTests(ScopeFixture):
    """Field and document shapes of `cargo metadata`, derived from a genuine result."""

    def setUp(self):
        super().setUp()
        self.control = subprocess.run(
            ["cargo", "metadata", "--offline", "--no-deps", "--format-version", "1",
             "--manifest-path", str(self.primary / "Cargo.toml")],
            check=True, capture_output=True, text=True, cwd=self.primary).stdout
        self.document = scope.json.loads(self.control)
        self.selection = scope.select_explicit([str(self.primary)], self.root)

    def collect(self, text):
        # Cargo's reply is injected in-process: exec'ing a freshly written
        # script stalls on some macOS hosts, and the validator is the subject.
        def run(command, **options):
            self.assertEqual(command[:2], ["fixture-cargo", "metadata"])
            self.assertEqual(options["cwd"], str(self.primary))
            return subprocess.CompletedProcess(command, 0, text.encode(), b"")

        with patch.object(scope.subprocess, "run", run):
            return scope.collect_targets(self.selection, cargo="fixture-cargo")

    def edited(self, **changes):
        document = dict(self.document)
        for key, value in changes.items():
            if value is KeyError:
                document.pop(key)
            else:
                document[key] = value
        return scope.json.dumps(document)

    def test_the_genuine_result_and_an_empty_package_list_are_accepted(self):
        for text in (self.control, self.edited(packages=[])):
            result = self.collect(text)
            self.assertTrue(result.complete, result.issues)
            self.assertEqual([Path(t.path) for t in result.targets], [self.primary / "target"])

    def test_invalid_shapes_leave_no_target_and_name_the_field(self):
        package = self.document["packages"][0]
        manifest = str(self.primary / "Cargo.toml")
        cases = {
            "target_directory": [KeyError, None, 123, "", "relative/target"],
            "packages": [KeyError, None, {"0": package}],
            "packages[1].manifest_path": [[package, dict(package, manifest_path=7)]],
            "packages[0].manifest_path": [[dict(package, manifest_path=None)], [dict(package, manifest_path="")],
                                          [dict(package, manifest_path="x/Cargo.toml"), 5]],
        }
        for location, values in cases.items():
            for value in values:
                field_name = location.split("[")[0]
                with self.subTest(field=location, value=value):
                    result = self.collect(self.edited(**{field_name: value}))
                    self.assertEqual(result.targets, [])
                    self.assertEqual([(i.location, i.code) for i in result.issues],
                                     [(f"{manifest} (cargo metadata: {location})", "cargo-metadata-invalid")])

        duplicate = self.control.replace('"target_directory":', '"target_directory":"/elsewhere","target_directory":', 1)
        for text in (duplicate, self.control + "{}", self.control[:-5], "[]"):
            with self.subTest(text=text[-40:]):
                result = self.collect(text)
                self.assertEqual(result.targets, [])
                self.assertEqual([(i.location, i.code) for i in result.issues],
                                 [(f"{manifest} (cargo metadata)", "cargo-metadata-invalid")])


# How FakeCargoSweep records a preview's toolchain pass, which reads a
# temporary copy of the target's fingerprints instead of the target.
MIRROR = "<fingerprint copy>"


class FakeCargoSweep:
    """Records each cargo-sweep invocation and replies as cargo-sweep 0.8.0 does."""

    def __init__(self, replies=None, after=None):
        self.calls = []
        self.replies = replies or {}
        self.after = after

    def __call__(self, arguments, cwd, env, echo):
        target = env["CARGO_TARGET_DIR"]
        criterion = next(argument for argument in arguments if argument in report.CRITERION_NAMES)
        dry = "--dry-run" in arguments
        shown = MIRROR if os.path.basename(target).startswith(".sweep-preview-") else target
        self.calls.append((tuple(arguments), cwd, shown))
        quoted = json.dumps(target)
        reply = self.replies.get((shown, criterion, dry))
        if reply is not None:
            code, lines = reply(quoted) if callable(reply) else reply
        elif dry:
            code, lines = 0, [f"[DEBUG] cleaning: {quoted} with {report.CRITERION_NAMES[criterion]}",
                              f"[INFO] Would clean: nothing from {quoted}"]
        else:
            code, lines = 0, [f"[INFO] Cleaned nothing from {quoted}"]
        if echo:
            print("\n".join(lines))
        if self.after:
            self.after(arguments)
        return code, lines


def candidates(*paths, criterion="--time", excess=None):
    """A dry-run reply listing `paths` for removal."""
    def reply(quoted):
        lines = [f"[DEBUG] cleaning: {quoted} with {report.CRITERION_NAMES[criterion]}"]
        if excess is not None:
            lines.append(f"[DEBUG] size_to_remove: {excess}")
        lines += [f"[DEBUG] Would remove: {json.dumps(str(path))}" for path in paths]
        lines.append(f"[INFO] Would clean: 8.00 KiB from {quoted}")
        return 0, lines
    return reply


def cargo_output(path):
    """A directory Cargo would recognize as its own output."""
    write(path / "CACHEDIR.TAG", "Signature: 8a477f597d28d172789f06886806bc55\n"
                                 "# This file is a cache directory tag created by cargo.\n")
    write(path / "debug" / "deps" / "artifact", "x" * 4096)
    return path


def tree_state(root):
    """Every entry under `root` with its type, size, and modification time."""
    return sorted((directory, name, os.lstat(os.path.join(directory, name)).st_mtime_ns,
                   os.lstat(os.path.join(directory, name)).st_size)
                  for directory, names, files in os.walk(root) for name in (*names, *files))


class OtherDevice:
    """`os.stat`/`os.lstat` results for paths under `root`, reported on a second device."""

    def __init__(self, root):
        self.root = str(root)
        self.real_stat, self.real_lstat = os.stat, os.lstat

    def wrap(self, real):
        def stat(path, *args, **kwargs):
            result = real(path, *args, **kwargs)
            text = os.fspath(path) if isinstance(path, (str, os.PathLike)) else ""
            if text == self.root or text.startswith(self.root + os.sep):
                fields = {name: getattr(result, name) for name in dir(result) if name.startswith("st_")}
                return SimpleNamespace(**dict(fields, st_dev=result.st_dev + 1))
            return result
        return stat

    def __enter__(self):
        # The device is simulated, so a macOS preview must not place its clone
        # mirror there: removing it would trip rmtree's lstat/fstat identity
        # check. MirrorParentTests covers where the mirror goes.
        self.patches = [patch.object(os, "stat", self.wrap(self.real_stat)),
                        patch.object(os, "lstat", self.wrap(self.real_lstat)),
                        patch.object(report, "_CLONE_MIRROR", False)]
        for item in self.patches:
            item.start()
        return self

    def __exit__(self, *exc):
        for item in reversed(self.patches):
            item.stop()


class EngineTests(ScopeFixture):
    """Preview and execution over the primary checkout and its linked worktrees."""

    def setUp(self):
        super().setUp()
        self.cache = self.root / "cache"
        self.cache.mkdir()
        self.env = {"SWEEP_ORPHAN_DIRS": str(self.cache), "SWEEP_MIN_FREE_GIB": "0"}
        for checkout in (self.primary, self.linked):
            (checkout / "target").mkdir()

    def sweep(self, *argv, cargo=None, building=lambda: False, usage=None, remove=None, cwd=None, env=None, out=None):
        """Run the engine in-process; return (exit code, stdout, stderr)."""
        out, err = out or io.StringIO(), io.StringIO()
        previous = os.getcwd()
        os.chdir(cwd or self.linked)
        # diskutil can take ~30 s a call on a macOS host reached over SSH; the
        # APFS pool rule has its own test.
        patches = [patch.object(report, "apfs_container", lambda path: None),
                   patch.object(report, "run_cargo_sweep", cargo or FakeCargoSweep()),
                   patch.object(report, "building", building),
                   patch.object(report, "thin_snapshots", lambda: None),
                   patch.dict(os.environ, dict(self.env, **(env or {})))]
        if usage:
            patches.append(patch.object(report, "volume_usage", usage))
        if remove:
            patches.append(patch.object(report, "remove_paths", remove))
        try:
            for item in patches:
                item.start()
            # The caller's own build output must not leak into the fixture's scope.
            os.environ.pop("CARGO_TARGET_DIR", None)
            with redirect_stdout(out), redirect_stderr(err):
                code = report.main(list(argv))
        finally:
            for item in reversed(patches):
                item.stop()
            os.chdir(previous)
        return code, out.getvalue(), err.getvalue()

    def age(self, *paths, days=40):
        past = time.time() - days * 86400
        for path in paths:
            for directory, names, files in os.walk(path):
                for name in (*names, *files):
                    os.utime(os.path.join(directory, name), (past, past), follow_symlinks=False)
            os.utime(path, (past, past))

    def test_each_pass_runs_once_per_physical_target_from_its_owner(self):
        shared = self.root / "shared out"
        shared.mkdir()
        for checkout in (self.linked, self.locked):
            self.configure(checkout, shared)
        for argv, prefix in ((["--dry-run"], ("--dry-run", "--verbose")), ([], ())):
            with self.subTest(argv=argv):
                expected = []
                for target, owner in ((self.primary / "target", self.primary), (shared, self.linked)):
                    for criterion in (("--time", "14"), ("--installed",), ("--maxsize", "200GB")):
                        read = MIRROR if argv and criterion == ("--installed",) else str(target)
                        expected.append(((*prefix, *criterion, str(owner)), str(owner), read))
                cargo = FakeCargoSweep()
                code, out, err = self.sweep(*argv, cargo=cargo, cwd=self.locked)
                self.assertEqual(code, 0, out + err)
                self.assertEqual(cargo.calls, expected)
                self.assertFalse(any("--recursive" in call[0] for call in cargo.calls))
        code, out, _ = self.sweep("--dry-run", cwd=self.primary)
        self.assertIn(f"  {shared}  ~0.0 B\n    used by {self.linked}, {self.locked}\n", out)
        self.assertIn(f"Checkouts:\n  {self.primary} (primary)\n  {self.linked} (linked)\n"
                      f"  {self.locked} (linked, locked, detached)\n  Skipped {self.root / 'stale'}: prunable", out)

    def test_the_preview_is_the_same_from_every_launch_directory_and_changes_nothing(self):
        files = []
        for checkout in (self.primary, self.linked):
            files.append(checkout / "target" / "debug" / "old")
            files[-1].parent.mkdir(parents=True)
            files[-1].write_bytes(b"x" * 16384)
        replies = {(str(path.parents[1]), "--time", True): candidates(path) for path in files}
        before = tree_state(self.root)
        outputs = []
        # A live reading of the shared temporary volume changes between previews.
        usage = lambda path: (500 << 30, 100 << 30, 400 << 30)
        for launch in (self.primary, self.linked, self.locked / "src"):
            cargo = FakeCargoSweep(replies)
            code, out, err = self.sweep("--dry-run", cargo=cargo, cwd=launch, usage=usage)
            self.assertEqual(code, 0, out + err)
            outputs.append((out, cargo.calls))
        self.assertEqual(outputs[0], outputs[1])
        self.assertEqual(outputs[0], outputs[2])
        self.assertEqual(tree_state(self.root), before)
        out, calls = outputs[0]
        self.assertEqual([(cwd, target) for _, cwd, target in calls],
                         [(str(owner), read) for owner in (self.primary, self.linked)
                          for read in (str(owner / "target"), MIRROR, str(owner / "target"))])
        each = report.size_cell(files[0].stat().st_blocks * 512, estimated=True).strip()
        for path in files:
            self.assertIn(f"  {path.parents[1]}  {each}\n", out)

        # Naming both checkouts directly gives one aggregate for their shared volume.
        code, out, _ = self.sweep("--dry-run", str(self.primary), str(self.linked), cargo=FakeCargoSweep(replies),
                                  cwd=self.root)
        self.assertEqual(code, 0, out)
        both = report.size_cell(sum(path.stat().st_blocks * 512 for path in files), estimated=True).strip()
        self.assertEqual(out.count("Estimated reclaim"), 1)
        self.assertRegex(out, rf"Estimated reclaim +{re.escape(both)}\n")
        rows = out.split("Disk space:\n")[1].split("\n\n")[0].splitlines()[1:]
        self.assertEqual(len(rows), 1, rows)
        self.assertEqual(tree_state(self.root), before)

    def test_a_target_on_another_volume_gets_its_own_cap_projection_and_delta(self):
        other = self.root / "other volume"
        external = other / "target"
        (external / "debug").mkdir(parents=True)
        self.configure(self.linked, external)
        floor = report.GIB

        def usage(path):
            return (10 * floor, 5 * floor, 4 * floor if str(path).startswith(str(other)) else floor // 2)

        def mount(path):
            return "/other" if str(path).startswith(str(other)) else "/main"

        for argv in (["--dry-run"], []):
            with self.subTest(argv=argv), OtherDevice(other), patch.object(report, "mount_point", mount):
                cargo = FakeCargoSweep()
                code, out, err = self.sweep(*argv, cargo=cargo, usage=usage, env={"SWEEP_MIN_FREE_GIB": "1"})
                self.assertEqual(code, 0, out + err)
                self.assertEqual([(call[2], call[0][-2]) for call in cargo.calls if "--maxsize" in call[0]],
                                 [(str(self.primary / "target"), "120GB"), (str(external), "200GB")])
                if not argv:
                    self.assertEqual(sorted(line.split(":")[0] for line in out.splitlines()
                                            if line.startswith("[volume]")), ["[volume] /main", "[volume] /other"])
                else:
                    rows = out.split("Disk space:\n")[1].split("\n\n")[0].splitlines()[1:]
                    self.assertEqual([row.split()[0] for row in rows], ["/main", "/other"])

    def test_a_file_linked_into_two_targets_is_counted_once_and_only_when_both_go(self):
        first = self.primary / "target" / "debug" / "shared"
        second = self.linked / "target" / "debug" / "shared"
        first.parent.mkdir(parents=True)
        second.parent.mkdir(parents=True)
        first.write_bytes(b"x" * 16384)
        os.link(first, second)
        blocks = report.size_cell(first.stat().st_blocks * 512, estimated=True).strip()
        replies = {(str(self.primary / "target"), "--time", True): candidates(first),
                   (str(self.linked / "target"), "--time", True): candidates(second)}
        code, out, _ = self.sweep("--dry-run", cargo=FakeCargoSweep(replies))
        self.assertEqual(code, 0, out)
        self.assertRegex(out, rf"Artifacts older than 14 days +{re.escape(blocks)}\n")
        self.assertRegex(out, rf"Estimated reclaim +{re.escape(blocks)}\n")
        del replies[(str(self.linked / "target"), "--time", True)]
        code, out, _ = self.sweep("--dry-run", cargo=FakeCargoSweep(replies))
        self.assertEqual(code, 0, out)
        self.assertIn("Expected to reclaim:\n  None\n", out)
        self.assertIn("  Artifacts older than 14 days\n", out.split("No savings expected:\n")[1])

    def test_a_checkout_removed_after_discovery_is_left_alone_and_reported(self):
        def remove_linked(arguments):
            if self.linked.exists():
                shutil.rmtree(self.linked)
        cargo = FakeCargoSweep(after=remove_linked)
        code, out, _ = self.sweep(cargo=cargo, cwd=self.primary)
        self.assertEqual(code, 1, out)
        linked = str(self.linked / "target")
        self.assertEqual([call[2] for call in cargo.calls], [str(self.primary / "target")] * 3)
        self.assertIn(f"[skip] {linked}: the checkout that uses this target no longer exists; left in place", out)
        self.assertIn(f"Sweep finished, but these parts were left unassessed:\n  {self.linked}", out)

    def lose_after_discovery(self, checkout):
        """Patch discovery so `checkout`'s `.git` entry vanishes once targets are resolved; restore it after."""
        entry = checkout / ".git"
        content = entry.read_bytes()
        real = scope.collect_targets

        def collect(*args, **kwargs):
            result = real(*args, **kwargs)
            if entry.exists():
                entry.unlink()
            return result

        self.addCleanup(lambda: entry.exists() or entry.write_bytes(content))
        return patch.object(scope, "collect_targets", collect), lambda: entry.write_bytes(content)

    def test_a_shared_target_user_lost_after_discovery_is_named_and_incomplete(self):
        shared = self.root / "shared out"
        shared.mkdir()
        for checkout in (self.primary, self.linked):
            self.configure(checkout, shared)
        lose, restore = self.lose_after_discovery(self.linked)
        lost = f"{self.linked}: the selected checkout no longer exists"
        for argv in (["--dry-run"], ["--status"], []):
            with self.subTest(argv=argv), lose, patch.object(report, "schedule_report", lambda settings: []):
                restore()
                cargo = FakeCargoSweep()
                code, out, _ = self.sweep(*argv, cargo=cargo, cwd=self.primary)
                self.assertEqual(code, 1, out)
                # The surviving owner still uses the shared target.
                self.assertIn(str(shared), [call[2] for call in cargo.calls])
                if argv:
                    self.assertIn(f"  {self.linked} (linked): the selected checkout no longer exists\n", out)
                    self.assertIn(f"used by {self.primary}, {self.linked} (missing)\n", out)
                    self.assertIn(f"Not assessed:\n  {lost}\n", out)
                    self.assertIn(f"Estimate incomplete for {self.linked} (the selected checkout no longer exists).",
                                  out)
                else:
                    self.assertIn(f"[checkout] {lost}\n", out)
                    self.assertIn(f"Sweep finished, but these parts were left unassessed:\n  {lost}\n", out)
                    self.assertNotIn("Sweep complete.", out)

    def test_a_checkout_with_an_absent_target_lost_after_discovery_is_named_and_incomplete(self):
        # The locked worktree has no target yet, so no per-target pass ever revalidates it.
        lose, restore = self.lose_after_discovery(self.locked)
        lost = f"{self.locked}: the selected checkout no longer exists"
        for argv in (["--dry-run"], []):
            with self.subTest(argv=argv), lose:
                restore()
                code, out, _ = self.sweep(*argv, cwd=self.primary)
                self.assertEqual(code, 1, out)
                if argv:
                    self.assertIn(f"Not assessed:\n  {lost}\n", out)
                    self.assertIn(f"Estimate incomplete for {self.locked} (the selected checkout no longer exists).",
                                  out)
                else:
                    self.assertIn(f"Sweep finished, but these parts were left unassessed:\n  {lost}\n", out)

    def test_stale_targets_respect_the_depth_boundary_overlaps_and_uncertainty(self):
        write(self.cache / "CACHEDIR.TAG", "# created by cargo\n")     # depth 1: the search location itself
        two = cargo_output(self.cache / "two")                          # depth 2
        three = cargo_output(self.cache / "group" / "three")            # depth 3
        deep = cargo_output(self.cache / "a" / "b" / "deep")            # depth 4
        wrap = cargo_output(self.cache / "wrap")                        # contains a configured target
        (wrap / "inner").mkdir()
        self.configure(self.linked, wrap / "inner")
        outer = self.cache / "outer"                                    # a configured target holding a candidate
        inside = cargo_output(outer / "inside")
        self.configure(self.primary, outer)
        guarded = cargo_output(self.cache / "guarded")                  # a safety check cannot complete
        (guarded / "sealed").mkdir()
        self.age(self.cache)
        (guarded / "sealed").chmod(0)
        self.addCleanup((guarded / "sealed").chmod, 0o755)

        code, out, _ = self.sweep("--dry-run")
        self.assertEqual(code, 1, out)
        section = out.split(f"{report.ORPHANS}:\n")[1]
        found = [line.split()[0] for line in section.splitlines() if line.startswith(f"  {self.cache}")]
        self.assertEqual(found, [str(three), str(two)])
        self.assertIn(f"Kept {wrap}: overlaps the protected path {wrap / 'inner'}", section)
        self.assertIn(f"Kept {inside}: overlaps the protected path {outer}", section)
        self.assertIn(f"Kept {guarded}: cannot confirm it is safe to remove", section)
        self.assertNotIn(str(deep), out)
        self.assertIn(f"Kept {guarded / 'sealed'}: cannot check for a Cargo marker", section)
        self.assertIn(f" {guarded} ({report.ORPHANS})", out.split("Estimate incomplete for")[1])

        # Naming one checkout still protects the other checkout's configured target.
        code, out, _ = self.sweep("--dry-run", str(self.linked), cwd=self.root)
        self.assertIn(f"Kept {inside}: overlaps the protected path {outer}", out)

        code, out, _ = self.sweep()
        self.assertEqual(code, 1, out)
        self.assertEqual((two.exists(), three.exists()), (False, False))
        self.assertTrue(all(path.exists() for path in (deep, wrap / "inner", inside, guarded / "sealed")))
        self.assertIn(f"[orphan] {guarded} left in place: cannot confirm it is safe to remove", out)
        self.assertIn(f"Sweep finished, but these parts were left unassessed:\n  {guarded}", out)

    def test_an_earlier_owner_reclaim_raises_a_later_target_to_the_roomy_cap(self):
        stale = self.primary / "target" / "debug" / "old"
        stale.parent.mkdir(parents=True)
        stale.write_bytes(b"x" * 16384)
        reclaim = stale.stat().st_blocks * 512
        floor = report.GIB
        usage = lambda path: (10 * floor, 5 * floor, floor - reclaim // 2)  # noqa: E731
        linked = str(self.linked / "target")
        for listed, cap in ((True, "200GB"), (False, "120GB")):
            with self.subTest(primary_reclaims=listed):
                replies = {(str(self.primary / "target"), "--time", True): candidates(stale)} if listed else {}
                cargo = FakeCargoSweep(replies)
                code, out, err = self.sweep("--dry-run", cargo=cargo, usage=usage, env={"SWEEP_MIN_FREE_GIB": "1"})
                self.assertEqual(code, 0, out + err)
                caps = [call[0][-2] for call in cargo.calls if "--maxsize" in call[0]]
                self.assertEqual(caps, [cap, cap])
                self.assertIn(f"Cargo size cap ({cap[:-2]} GB)", out)
        self.assertTrue(stale.exists())

        # Execution reads each target's volume afresh just before its cap.
        readings = iter([floor - 1, floor])
        def fresh(path):
            free = next(readings) if path.endswith("target") else floor
            return 10 * floor, 5 * floor, free
        cargo = FakeCargoSweep()
        code, out, err = self.sweep(cargo=cargo, usage=fresh, env={"SWEEP_MIN_FREE_GIB": "1"})
        self.assertEqual(code, 0, out + err)
        self.assertEqual([call[0][-2] for call in cargo.calls if "--maxsize" in call[0]], ["120GB", "200GB"])
        self.assertIn(f"< 1.0 GiB floor at {self.primary / 'target'} -- applying maxsize backstop", out)
        self.assertIn(f">= 1.0 GiB floor at {linked} -- applying unconditional cap", out)

    def test_unassessed_input_makes_the_affected_projection_incomplete(self):
        code, out, _ = self.sweep("--dry-run")
        self.assertEqual(code, 0)
        self.assertNotIn("Incomplete", out)
        self.assertIn("~", out.split("Disk space:")[1].split("Expected")[0])

        linked = str(self.linked / "target")
        cargo = FakeCargoSweep({(linked, "--time", True): (0, ["[ERROR] cannot read fingerprint"])})
        code, out, _ = self.sweep("--dry-run", cargo=cargo, env={"SWEEP_MIN_FREE_GIB": "1"})
        self.assertEqual(code, 1)
        self.assertIn("Incomplete", out.split("Disk space:")[1])
        self.assertIn(f"Estimate incomplete for {linked} (Artifacts older than 14 days).", out)
        self.assertIn(f"  {linked}  incomplete", out)
        # An unassessed earlier pass on the pool leaves its cap at the pressure value.
        self.assertEqual([call[0][-2] for call in cargo.calls if call[2] == linked and "--maxsize" in call[0]],
                         ["120GB"])

        denied = self.primary / "crates" / "private"
        denied.mkdir(parents=True)
        denied.chmod(0)
        self.addCleanup(denied.chmod, 0o755)
        code, out, _ = self.sweep("--dry-run")
        self.assertEqual(code, 1)
        self.assertIn(f"Not assessed:\n  {denied}: cannot search for Cargo projects", out)
        self.assertIn(f"  {self.primary / 'target'}  ~0.0 B", out)

    def caps(self, cargo):
        return [(call[2], call[0][-2]) for call in cargo.calls if "--maxsize" in call[0]]

    def test_a_target_moved_during_its_passes_takes_the_pressure_cap_on_its_discovered_volume(self):
        primary, linked = str(self.primary / "target"), str(self.linked / "target")
        moved = self.root / "moved"
        floor = report.GIB
        usage = lambda path: (10 * floor, 5 * floor, 5 * floor)  # noqa: E731

        def move(arguments):
            if "--time" in arguments and (self.primary / "target").exists():
                (self.primary / "target").rename(moved)

        def restore():
            if moved.exists():
                moved.rename(self.primary / "target")
        self.addCleanup(restore)
        failed = {(primary, "--time", True): (0, ["[ERROR] cannot read fingerprint"])}
        for argv in (["--dry-run"], ["--status"]):
            with self.subTest(argv=argv), patch.object(report, "schedule_report", lambda settings: []):
                restore()
                cargo = FakeCargoSweep(failed, after=move)
                code, out, err = self.sweep(*argv, cargo=cargo, usage=usage, env={"SWEEP_MIN_FREE_GIB": "1"})
                self.assertEqual(code, 1, out + err)
                self.assertEqual(self.caps(cargo), [(primary, "120GB"), (linked, "120GB")])
                self.assertIn("Incomplete", out.split("Disk space:")[1].split("Expected")[0])
                self.assertIn(f"Estimate incomplete for {primary} (Artifacts older than 14 days)", out)

        # The discovered volume is known, so a target on another volume keeps its own projection.
        other = self.root / "other volume"
        external = other / "target"
        (external / "debug").mkdir(parents=True)
        self.configure(self.linked, external)
        mount = lambda path: "/other" if str(path).startswith(str(other)) else "/main"  # noqa: E731
        restore()
        with OtherDevice(other), patch.object(report, "mount_point", mount):
            cargo = FakeCargoSweep(failed, after=move)
            code, out, err = self.sweep("--dry-run", cargo=cargo, usage=usage, env={"SWEEP_MIN_FREE_GIB": "1"})
        self.assertEqual(code, 1, out + err)
        self.assertEqual(self.caps(cargo), [(primary, "120GB"), (str(external), "200GB")])
        rows = out.split("Disk space:\n")[1].split("\n\n")[0].splitlines()[1:]
        self.assertEqual([(row.split()[0], row.split()[-1] == "Incomplete") for row in rows],
                         [("/main", True), ("/other", False)])

    def test_a_scope_wide_assessment_failure_takes_the_pressure_cap_on_every_volume(self):
        denied = self.primary / "crates" / "private"
        denied.mkdir(parents=True)
        denied.chmod(0)
        self.addCleanup(denied.chmod, 0o755)
        floor = report.GIB
        usage = lambda path: (10 * floor, 5 * floor, 5 * floor)  # noqa: E731
        cargo = FakeCargoSweep()
        code, out, err = self.sweep("--dry-run", cargo=cargo, usage=usage, env={"SWEEP_MIN_FREE_GIB": "1"})
        self.assertEqual(code, 1, out + err)
        self.assertIn(f"Not assessed:\n  {denied}: cannot search for Cargo projects", out)
        self.assertEqual([cap for _, cap in self.caps(cargo)], ["120GB", "120GB"])
        self.assertIn("Incomplete", out.split("Disk space:")[1].split("Expected")[0])

    def test_unreadable_free_space_takes_the_pressure_cap_in_preview_and_execution(self):
        def usage(path):
            raise OSError(errno.EIO, "Input/output error")
        for argv in (["--dry-run"], []):
            with self.subTest(argv=argv):
                cargo = FakeCargoSweep()
                code, out, err = self.sweep(*argv, cargo=cargo, usage=usage, env={"SWEEP_MIN_FREE_GIB": "1"})
                self.assertEqual(code, 1, out + err)
                self.assertEqual([cap for _, cap in self.caps(cargo)], ["120GB", "120GB"])
                if argv:
                    self.assertIn("Incomplete", out.split("Disk space:")[1].split("Expected")[0])
                else:
                    self.assertIn("free space unavailable -- applying maxsize backstop", out)

    def test_incremental_caches_are_removed_by_execution_only(self):
        cache = self.primary / "target" / "debug" / "incremental" / "crate-1"
        cache.mkdir(parents=True)
        artifact = cache / "query-cache.bin"
        artifact.write_bytes(b"x" * 8192)
        env = {"SWEEP_INCREMENTAL_MAX_GIB": "0"}
        code, out, _ = self.sweep("--dry-run", env=env, building=lambda: True)
        self.assertEqual(code, 0, out)
        self.assertTrue(artifact.exists())
        self.assertRegex(out, r"Expected to reclaim:\n  Incremental caches +~")
        code, out, err = self.sweep(env=env)
        self.assertEqual(code, 0, out + err)
        self.assertFalse(cache.parent.exists())
        self.assertIn(f"-- removing incremental caches under {self.primary / 'target'}", out)
        self.assertRegex(out, r"\[volume\] .*free before, .* after \(observed change [+-]")
        self.assertIn(f"  Incremental caches: {self.primary / 'target'} (checkout {self.primary})", out)
        self.assertTrue(out.rstrip().endswith("Sweep complete."))

    def test_an_invalid_setting_stops_before_the_incremental_pass_removes_anything(self):
        cache = self.primary / "target" / "debug" / "incremental" / "crate-1"
        cache.mkdir(parents=True)
        artifact = cache / "query-cache.bin"
        artifact.write_bytes(b"x" * 8192)
        for name, value in (("SWEEP_MAX_SIZE", "120bogus"), ("SWEEP_HARD_MAX_SIZE", "120bogus"),
                            ("SWEEP_TIME_DAYS", str(report.MAX_DAYS + 1))):
            cargo = FakeCargoSweep()
            for argv in ((), ("--dry-run",)):
                with self.subTest(name=name, argv=argv):
                    code, out, err = self.sweep(*argv, cargo=cargo,
                                                env={"SWEEP_INCREMENTAL_MAX_GIB": "0", name: value})
                    self.assertEqual((code, out), (2, ""))
                    self.assertIn(f"sweep: {name} must be", err)
                    self.assertIn(value, err)
            self.assertTrue(artifact.exists())
            self.assertEqual(cargo.calls, [])

    @unittest.skipIf(AS_ROOT, "root reads directories whose permissions are removed")
    def test_an_unsearchable_directory_leaves_the_incremental_pass_unapplied(self):
        target = self.primary / "target"
        (target / "debug" / ".fingerprint").mkdir(parents=True)
        cache = target / "debug" / "incremental" / "crate-1"
        cache.mkdir(parents=True)
        (cache / "query-cache.bin").write_bytes(b"x" * 8192)
        # The checkout search stops at an admitted source-only checkout's
        # `.git`; the cache search does not.
        out = target / "vendored"
        out.mkdir(parents=True)
        git(out, "init", "-q")
        sealed = out / ".git" / "sealed"
        sealed.mkdir()
        sealed.chmod(0)
        self.addCleanup(sealed.chmod, 0o755)
        env = {"SWEEP_INCREMENTAL_MAX_GIB": "0"}
        code, out, _ = self.sweep("--dry-run", env=env)
        self.assertEqual(code, 1, out)
        self.assertIn(f"Estimate incomplete for {target} ({report.INCREMENTAL})", out)

        code, out, err = self.sweep(env=env)
        self.assertEqual(code, 1, out + err)
        # The caches the search did reach are still measured against the cap.
        self.assertFalse(cache.exists())
        self.assertNotIn(f"  {report.INCREMENTAL}: {target}", out)
        self.assertIn(f"[incremental] {target}: not every directory could be searched", out)
        self.assertIn(f"Sweep finished, but these parts were left unassessed:\n  {target}: ", out)
        self.assertIn(f"[census] {target}: size could not be read", out)

    @unittest.skipIf(AS_ROOT, "root reads directories whose permissions are removed")
    def test_an_unreadable_stale_marker_search_is_named_and_left_in_place(self):
        sealed = self.cache / "sealed"                          # cannot be listed
        hidden = cargo_output(sealed / "hidden")
        listed = self.cache / "listed"                          # listed, but its entries cannot be read
        unchecked = cargo_output(listed / "unchecked")
        locked = cargo_output(self.cache / "locked")            # the marker itself cannot be read
        self.age(self.cache)
        modes = ((sealed, 0), (listed, 0o644), (locked / "CACHEDIR.TAG", 0))
        for path, mode in modes:
            path.chmod(mode)
            self.addCleanup(path.chmod, 0o755)

        code, out, _ = self.sweep("--dry-run")
        self.assertEqual(code, 1, out)
        self.assertIn(f"Kept {sealed}: cannot search for stale targets", out)
        self.assertIn(f"Kept {listed}: cannot check for a Cargo marker", out)
        self.assertIn(f"Kept {locked}: cannot confirm it is Cargo output", out)
        for path in (sealed, listed, locked):
            self.assertIn(f"{path} ({report.ORPHANS})", out)

        code, out, err = self.sweep()
        self.assertEqual(code, 1, out + err)
        self.assertNotIn("-- removing", out)
        self.assertIn(f"[orphan] {locked} left in place: cannot confirm it is Cargo output", out)
        unassessed = out.split("Sweep finished, but these parts were left unassessed:\n")[1]
        for path in (sealed, listed, locked):
            self.assertIn(f"  {path}: ", unassessed)
        for path, _ in modes:
            path.chmod(0o755)
        self.assertTrue(all(path.exists() for path in (hidden, unchecked, locked)))

    def test_a_target_containing_an_independent_checkout_is_skipped_by_every_pass(self):
        target = self.primary / "target"
        clone = target / "clone"
        clone.mkdir()
        git(clone, "init", "-q")
        cache = clone / "target" / "debug" / "incremental" / "crate-1" / "query-cache.bin"
        write(cache, "x" * 8192)
        env = {"SWEEP_INCREMENTAL_MAX_GIB": "0"}
        skipped = rf"Skipped (target )?{re.escape(f'{target}: contains the Git checkout at {clone}, which holds Cargo build output (used by {self.primary})')}"
        for argv in (["--dry-run"], [], ["--dry-run", str(self.primary)]):
            with self.subTest(argv=argv):
                cargo = FakeCargoSweep()
                code, out, err = self.sweep(*argv, cargo=cargo, env=env, cwd=self.root if len(argv) > 1 else None)
                self.assertEqual(code, 0, out + err)
                self.assertRegex(out, skipped)
                self.assertTrue(cache.exists())
                self.assertNotIn(str(target), [called for _, _, called in cargo.calls])
                self.assertNotIn(f"incremental caches under {target}", out)

    def test_a_checkout_with_build_output_anywhere_the_passes_reach_keeps_the_target_out(self):
        target = self.primary / "target"
        write(target / "debug" / ".fingerprint" / "x-1" / "lib-x", "")
        env = {"SWEEP_INCREMENTAL_MAX_GIB": "0"}
        # Inside a subtree a pass removes whole, the checkout itself is what
        # would be deleted; elsewhere, only the output it holds.
        delete, holds = "which a cleanup pass could delete", "which holds Cargo build output"
        layouts = [(target / "debug" / parent / "clone", "incremental", harm)
                   for parent, harm in ((Path("build") / "x-1" / "out", delete), ("deps", delete), ("examples", holds),
                                        ("incremental", delete), (".fingerprint", delete))]
        layouts.append((target / "clone", "incremental.kache-auto", holds))
        for clone, cache_dir, harm in layouts:
            clone.mkdir(parents=True)
            git(clone, "init", "-q")
            cache = clone / "target" / "debug" / cache_dir / "crate-1" / "query-cache.bin"
            write(cache, "x" * 8192)
            skipped = re.escape(f"{target}: contains the Git checkout at {clone}, {harm}")
            for argv in (["--dry-run"], [], ["--dry-run", str(self.primary)]):
                with self.subTest(clone=str(clone.relative_to(target)), cache=cache_dir, argv=argv):
                    cargo = FakeCargoSweep()
                    code, out, err = self.sweep(*argv, cargo=cargo, env=env,
                                                cwd=self.root if len(argv) > 1 else None)
                    self.assertEqual(code, 0, out + err)
                    self.assertRegex(out, rf"Skipped (target )?{skipped}")
                    self.assertTrue(cache.exists())
                    self.assertNotIn(str(target), [called for _, _, called in cargo.calls])
                    self.assertNotIn(f"incremental caches under {target}", out)
            shutil.rmtree(clone)

    def test_checkout_search_enters_cargo_artifact_subtrees_and_reports_unreadable_ones(self):
        target = self.primary / "target"
        # A build script's clone in its OUT_DIR goes with its unit, output or not.
        write(target / "debug" / ".fingerprint" / "x-1" / "lib-x", "")
        out = target / "debug" / "build" / "x-1" / "out"
        out.mkdir(parents=True)
        git(out, "init", "-q")
        selection = scope.select_explicit([str(self.primary)], self.root)
        result = scope.collect_targets(selection)
        self.assertEqual((result.targets, result.issues), ([], []))
        self.assertEqual([(skip.path, skip.reason, skip.detail) for skip in result.skipped],
                         [(str(target), "contains-checkout",
                           f"contains the Git checkout at {out}, which a cleanup pass could delete")])
        shutil.rmtree(out)

        denied = target / "tmp"
        denied.mkdir()
        denied.chmod(0)
        self.addCleanup(denied.chmod, 0o755)
        result = scope.collect_targets(selection)
        self.assertEqual((result.targets, result.skipped), ([], []))
        self.assertEqual([(i.location, i.code) for i in result.issues], [(str(target), "target-unreadable")])
        self.assertIn("cannot search the target for nested Git checkouts", result.issues[0].detail)

    def test_a_source_only_checkout_is_judged_by_what_the_passes_remove_whole(self):
        # cargo-sweep 0.8 removes any `{name}-{16 hex}` entry of a profile and
        # of its `build`, `deps`, `native` and `.fingerprint`; the Unix
        # incremental pass removes both cache names anywhere.
        target = self.primary / "target"
        write(target / "debug" / ".fingerprint" / "x-0123456789abcdef" / "lib-x", "")
        removable = ["debug/build/x-0123456789abcdef/out/clone", "debug/deps/clone", "debug/native/clone",
                     "debug/.fingerprint/x-0123456789abcdef/clone", "debug/clone-0123456789abcdef.d",
                     "debug/incremental/clone", "other/incremental.kache-auto/x/clone"]
        kept = ["clone", "debug/clone", "debug/clone-0123456789abcdeg", "debug/examples/clone",
                "other/build/x-0123456789abcdef/out/clone"]
        for relative in removable + kept:
            clone = target / relative
            clone.mkdir(parents=True)
            git(clone, "init", "-q")
            write(clone / "src" / "lib.rs", "pub fn edited() {}\n")
            with self.subTest(clone=relative):
                expected = (str(clone), scope.REMOVABLE) if relative in removable else None
                self.assertEqual(scope.nested_checkout(target), expected)
            shutil.rmtree(clone)

    def test_a_target_holding_a_source_only_checkout_is_still_swept(self):
        target = self.primary / "target"
        write(target / "debug" / ".fingerprint" / "x-1" / "lib-x", "")
        # The shape `scripts/ci-build-tests.rs` leaves behind: sources, no Cargo output.
        workspace = target / "debug" / ".ci-build-wrappers" / "fixture" / "abc" / "workspace"
        workspace.mkdir(parents=True)
        git(workspace, "init", "-q")
        write(workspace / "Cargo.toml", "[workspace]\n")
        write(workspace / "crate" / "src" / "lib.rs", "")
        for argv in (["--dry-run"], []):
            with self.subTest(argv=argv):
                cargo = FakeCargoSweep()
                code, out, err = self.sweep(*argv, cargo=cargo)
                self.assertEqual(code, 0, out + err)
                self.assertNotRegex(out, rf"Skipped (target )?{re.escape(str(target))}")
                if argv:
                    self.assertIn(f"Targets:\n  {target}  ", out)
                self.assertIn(str(target), [called for _, _, called in cargo.calls])

    def test_a_nested_checkout_holding_only_fingerprints_keeps_the_target_out(self):
        target = self.primary / "target"
        clone = target / "clone"
        clone.mkdir()
        git(clone, "init", "-q")
        write(clone / "target" / "release" / ".fingerprint" / "x-1" / "lib-x", "")
        selection = scope.select_explicit([str(self.primary)], self.root)
        result = scope.collect_targets(selection)
        self.assertEqual((result.targets, result.issues), ([], []))
        self.assertEqual([(skip.path, skip.reason, skip.detail) for skip in result.skipped],
                         [(str(target), "contains-checkout",
                           f"contains the Git checkout at {clone}, which holds Cargo build output")])

        # Output that might sit beneath an unreadable directory leaves the target unassessed.
        (clone / "target" / "release" / ".fingerprint").rename(clone / "target" / "release" / "moved")
        denied = clone / "private"
        denied.mkdir()
        denied.chmod(0)
        self.addCleanup(denied.chmod, 0o755)
        result = scope.collect_targets(selection)
        self.assertEqual((result.targets, result.skipped), ([], []))
        self.assertEqual([(i.location, i.code) for i in result.issues], [(str(target), "target-unreadable")])


    def test_cleanup_finishes_and_fails_when_its_output_stops_accepting_writes(self):
        class FullOutput(io.StringIO):
            """Accepts `room` writes, then fails each one as a full volume does."""

            def __init__(self, room):
                super().__init__()
                self.room = room

            def write(self, text):
                if self.room == 0:
                    raise OSError(errno.ENOSPC, "No space left on device")
                self.room -= 1
                return super().write(text)

        control = FakeCargoSweep()
        code, out, err = self.sweep(cargo=control)
        self.assertEqual((code, err), (0, ""))
        self.assertTrue(out.endswith("Sweep complete.\n"))
        cargo = FakeCargoSweep()
        code, _, err = self.sweep(cargo=cargo, out=FullOutput(1))
        self.assertEqual(code, 1)
        self.assertEqual(err, "sweep: output unavailable: No space left on device\n")
        self.assertEqual(cargo.calls, control.calls)
        self.assertEqual(len(cargo.calls), 6)

    def test_a_failure_logged_with_a_zero_exit_stops_the_run_nonzero(self):
        primary = str(self.primary / "target")
        for line in ('[WARN] Failed to remove: "x"', "[ERROR] permission denied"):
            with self.subTest(line=line):
                cargo = FakeCargoSweep({(primary, "--installed", False): (0, [line, f'[INFO] Cleaned 1.0 KiB from "{primary}"'])})
                code, out, _ = self.sweep(cargo=cargo)
                self.assertEqual(code, 1)
                self.assertIn(f"Sweep failed during Artifacts from removed toolchains on {primary}: {line}. "
                              "That pass may be partially applied; no further cleanup ran.", out)
                self.assertIn(f"Passes applied:\n  Incremental caches: {primary} (checkout {self.primary})\n"
                              f"  Artifacts older than 14 days: {primary} (checkout {self.primary})\n", out)
                self.assertEqual(len(cargo.calls), 2)

    def test_fingerprint_times_are_never_written_by_a_preview_and_a_refused_restore_is_reported(self):
        target = self.primary / "target"
        fingerprint = target / "debug" / ".fingerprint" / "x-0123456789abcdef" / "lib-x.json"
        write(fingerprint, '{"rustc":1}')
        (target / "debug" / "deps").mkdir()
        past = time.time() - 40 * 86400
        os.utime(fingerprint, (past, past))
        # A directory just created has atime == mtime, so relatime refreshes its
        # access time on the first read only if the clock ticked in between;
        # an access time after both its change times keeps it fixed.
        for directory in (fingerprint.parent, fingerprint.parent.parent):
            os.utime(directory, (time.time() + 60, past))
        real_utime, writes = os.utime, []

        def refuse(*args, **kwargs):
            writes.append(args)
            raise PermissionError(1, "Operation not permitted")

        def read_fingerprints(arguments):
            # What a real cargo-sweep read does to the access time.
            if "--installed" in arguments and "--dry-run" not in arguments:
                real_utime(fingerprint, (time.time(), past))

        with patch.object(os, "utime", refuse):
            code, out, _ = self.sweep("--dry-run", cwd=self.primary)
        self.assertEqual((code, writes), (0, []), out)
        self.assertEqual(fingerprint.stat().st_atime, past)

        # A fingerprint that cannot be read without refreshing its access
        # time (another user's file on Linux) leaves the pass unestimated.
        cargo = FakeCargoSweep()
        with patch.object(report, "copy_without_access", refuse):
            code, out, _ = self.sweep("--dry-run", cargo=cargo, cwd=self.primary)
        self.assertEqual(code, 1, out)
        # Only the linked worktree's target, which has no fingerprints, is copied.
        self.assertEqual([call[2] for call in cargo.calls].count(MIRROR), 1)
        self.assertIn(f"Estimate incomplete for {target} (Artifacts from removed toolchains).", out)
        writes.clear()

        cargo = FakeCargoSweep(after=read_fingerprints)
        with patch.object(os, "utime", refuse):
            code, out, _ = self.sweep(cargo=cargo, cwd=self.primary)
        self.assertEqual(code, 1, out)
        self.assertEqual(writes, [(str(fingerprint),)])
        self.assertFalse([call for call in cargo.calls if "--maxsize" in call[0] and call[2] == str(target)])
        self.assertIn(f"Sweep finished, but these parts were left unassessed:\n  {target}: 1 fingerprint access "
                      f"time refreshed by the toolchain pass could not be put back (first {fingerprint}: "
                      "Operation not permitted); the size cap was skipped", out)

    def test_a_toolchain_dry_run_that_fails_on_the_copy_leaves_only_that_pass_unassessed(self):
        target, linked = self.primary / "target", self.linked / "target"
        old = target / "debug" / "old"
        write(old, "x" * 16384)
        cargo = FakeCargoSweep({(MIRROR, "--installed", True): (101, ["[ERROR] cannot read fingerprint"]),
                                (str(target), "--time", True): candidates(old)})
        code, out, _ = self.sweep("--dry-run", cargo=cargo, cwd=self.primary)
        self.assertEqual(code, 1, out)
        for path in (target, linked):
            self.assertIn(f"{path} ({report.INSTALLED})", out.split("Estimate incomplete for ")[1])
        expected = out.split("Expected to reclaim:\n")[-1].split("\n\n")[0]
        self.assertRegex(expected, r"Artifacts older than 14 days +~[1-9]", out)
        self.assertTrue(old.exists())

    def test_an_incremental_search_that_cannot_start_is_named_not_raised(self):
        target = self.primary / "target"
        real = subprocess.run

        def run(argv, *args, **kwargs):
            if argv[0] == "find":
                raise FileNotFoundError(2, "No such file or directory", "find")
            return real(argv, *args, **kwargs)

        with patch.object(report.subprocess, "run", run):
            code, out, _ = self.sweep("--dry-run")
            self.assertEqual(code, 1, out)
            self.assertIn(f"{target} ({report.INCREMENTAL})", out.split("Estimate incomplete for ")[1])
            self.assertIn("  Artifacts older than 14 days\n", out.split("No savings expected:\n")[1])
            code, out, err = self.sweep()
        self.assertEqual(code, 1, out + err)
        self.assertIn(f"[incremental] {target}: not every directory could be searched", out)
        self.assertIn(f"Sweep finished, but these parts were left unassessed:\n  {target}: ", out)

    def test_a_removal_that_cannot_start_fails_the_pass_and_names_what_was_applied(self):
        cache = self.primary / "target" / "debug" / "incremental" / "crate-1"
        write(cache / "query-cache.bin", "x" * 8192)
        real = subprocess.run

        def run(argv, *args, **kwargs):
            if argv[0] == "rm":
                raise FileNotFoundError(2, "No such file or directory", "rm")
            return real(argv, *args, **kwargs)

        with patch.object(report.subprocess, "run", run):
            code, out, err = self.sweep(env={"SWEEP_INCREMENTAL_MAX_GIB": "0"})
        self.assertEqual(code, 1, out + err)
        self.assertNotIn("Traceback", err)
        self.assertIn("No such file or directory", err)
        self.assertIn(f"Sweep failed during {report.INCREMENTAL}", out)
        self.assertIn("No passes were applied.\n", out)
        self.assertTrue(cache.exists())

    def test_a_size_reader_that_cannot_start_leaves_the_caches_unmeasured_not_raised(self):
        target = self.primary / "target"
        cache = target / "debug" / "incremental" / "crate-1"
        write(cache / "query-cache.bin", "x" * 8192)
        real = subprocess.run

        def run(argv, *args, **kwargs):
            if argv[0] == "du":
                raise FileNotFoundError(2, "No such file or directory", "du")
            return real(argv, *args, **kwargs)

        with patch.object(report.subprocess, "run", run):
            code, out, err = self.sweep(env={"SWEEP_INCREMENTAL_MAX_GIB": "0"})
        self.assertEqual(code, 1, out + err)
        self.assertIn(f"[census] {target}: size could not be read", out)
        self.assertIn(f"  {target}: cannot measure the incremental caches", out)
        self.assertTrue(cache.exists())

    def test_a_launch_directory_removed_before_discovery_is_named_not_raised(self):
        gone = self.root / "gone"
        gone.mkdir()
        previous = os.getcwd()
        out, err = io.StringIO(), io.StringIO()
        os.chdir(gone)
        try:
            gone.rmdir()
            try:
                os.getcwd()
                self.skipTest("this platform still reports a removed working directory")
            except FileNotFoundError:
                pass
            with redirect_stdout(out), redirect_stderr(err):
                code = report.main(["--dry-run"])
        finally:
            os.chdir(previous)
        self.assertEqual((code, out.getvalue()), (1, ""))
        self.assertIn("sweep: cannot read the launch directory: ", err.getvalue())

    def test_a_worktree_that_cannot_be_resolved_after_its_identity_is_located(self):
        real = Path.resolve
        for error, check in (
                (PermissionError(13, "Permission denied"),
                 lambda code, out, err: (self.assertEqual((code, out), (1, "")),
                                         self.assertIn(f"sweep: {self.locked}: cannot inspect registered worktree: ",
                                                       err))),
                (FileNotFoundError(2, "No such file or directory"),
                 lambda code, out, err: (self.assertEqual(code, 0, out + err),
                                         self.assertIn(f"  Skipped {self.locked}: missing", out)))):
            def resolve(path, strict=False, error=error):
                if strict and path == self.locked:
                    raise error
                return real(path, strict=strict)

            with self.subTest(error=type(error).__name__), patch.object(Path, "resolve", resolve):
                check(*self.sweep("--dry-run"))

    def test_a_build_starting_between_passes_defers_successfully(self):
        state = {"active": False}
        cargo = FakeCargoSweep(after=lambda arguments: state.update(active=True))
        code, out, _ = self.sweep(cargo=cargo, building=lambda: state["active"])
        self.assertEqual(code, 0, out)
        self.assertEqual(len(cargo.calls), 1)
        self.assertIn("Sweep deferred because build processes are active.\nPasses applied:\n"
                      f"  Incremental caches: {self.primary / 'target'} (checkout {self.primary})\n"
                      f"  Artifacts older than 14 days: {self.primary / 'target'} (checkout {self.primary})\n",
                      out)

    def waited(self, *answers, **options):
        """A `--wait` run whose build checks answer in turn, then stay quiet; no real sleeping."""
        checks = iter(answers)
        with patch.object(report.time, "sleep", lambda seconds: None), \
                patch.object(report, "describe_builds", lambda: "cargo in /src/repo"):
            return self.sweep("--wait", building=lambda: next(checks, False), **options)

    def test_a_requested_sweep_waits_for_a_running_build_then_cleans(self):
        code, out, _ = self.waited(True, True, True)
        self.assertEqual(code, 0, out)
        self.assertTrue(out.startswith("Waiting for build processes to finish: cargo in /src/repo. "
                                       "Press Ctrl-C to cancel.\nBuild processes finished; sweeping now.\nSweeping "),
                        out)
        self.assertNotIn("deferred", out)
        self.assertTrue(out.endswith("Sweep complete.\n"), out)

    def test_a_build_starting_between_passes_is_waited_out_and_the_targets_found_again(self):
        state = {"active": False}
        checkout = self.primary / "target" / "debug" / "incremental" / "clone"

        def build_starts(arguments):
            # Only the first pass is interrupted; the build leaves a Git checkout in the target.
            if not checkout.exists():
                checkout.mkdir(parents=True)
                git(checkout, "init", "-q")
                state.update(active=True)

        cargo = FakeCargoSweep(after=build_starts)
        with patch.object(report.time, "sleep", lambda seconds: state.update(active=False)), \
                patch.object(report, "describe_builds", lambda: "cargo"):
            code, out, _ = self.sweep("--wait", cargo=cargo, building=lambda: state["active"])
        self.assertEqual(code, 0, out)
        first, second = out.split("Build processes finished; sweeping now.\n")
        self.assertIn("Sweep paused because a build started.\nPasses applied:\n", first)
        self.assertIn(f"Skipped target {self.primary / 'target'}: contains the Git checkout at {checkout}", second)
        self.assertTrue(second.endswith("Sweep complete.\n"), out)

    def test_a_cancelled_or_abandoned_wait_cleans_nothing(self):
        def interrupt(seconds):
            raise KeyboardInterrupt

        class Gone(io.StringIO):
            def write(self, text):
                raise BrokenPipeError(32, "Broken pipe")

        for name, sleep, out, expected in (("cancelled", interrupt, None, 130),
                                           ("caller gone", lambda seconds: None, Gone(), 1)):
            cargo = FakeCargoSweep()
            with self.subTest(name), patch.object(report.time, "sleep", sleep):
                code, _, err = self.sweep("--wait", cargo=cargo, building=lambda: True, out=out)
                self.assertEqual((code, cargo.calls), (expected, []), err)

    def test_a_build_deferral_after_an_unassessed_part_names_it_and_exits_nonzero(self):
        denied = self.primary / "crates" / "private"
        denied.mkdir(parents=True)
        denied.chmod(0)
        self.addCleanup(denied.chmod, 0o755)
        cargo = FakeCargoSweep()
        code, out, _ = self.sweep(cargo=cargo, building=lambda: True)
        self.assertEqual(code, 1, out)
        self.assertEqual(cargo.calls, [])
        self.assertIn("Sweep deferred because build processes are active.\nNo passes were applied.\n"
                      f"These parts were left unassessed:\n  {denied}: cannot search for Cargo projects", out)

    def test_a_failed_pass_after_an_unassessed_part_still_names_it(self):
        denied = self.primary / "crates" / "private"
        denied.mkdir(parents=True)
        denied.chmod(0)
        self.addCleanup(denied.chmod, 0o755)
        primary = str(self.primary / "target")
        cargo = FakeCargoSweep({(primary, "--time", False): (1, ["[ERROR] permission denied"])})
        code, out, _ = self.sweep(cargo=cargo)
        self.assertEqual(code, 1, out)
        self.assertIn("Sweep failed during Artifacts older than 14 days", out)
        self.assertIn(f"These parts were left unassessed:\n  {denied}: cannot search for Cargo projects", out)

    def test_a_worktree_lost_before_an_early_exit_is_named_and_the_outcome_kept(self):
        primary = self.primary / "target"
        applied = (f"Passes applied:\n  Incremental caches: {primary} (checkout {self.primary})\n"
                   f"  Artifacts older than 14 days: {primary} (checkout {self.primary})\n")
        lost = f"{self.linked}: the selected checkout no longer exists"
        entry = self.linked / ".git"
        content = entry.read_bytes()
        self.addCleanup(lambda: entry.exists() or entry.write_bytes(content))
        deferred = {"active": False}

        def lose(arguments):
            if entry.exists():
                entry.unlink()

        def lose_then_build(arguments):
            lose(arguments)
            deferred.update(active=True)

        failing = {(str(primary), "--installed", False): (1, ["[ERROR] permission denied"])}
        cases = {
            # The later worktree goes while the first Cargo pass runs; a build then starts.
            "deferred between passes": (FakeCargoSweep(after=lose_then_build), lambda: deferred["active"], 1,
                                        "Sweep deferred because build processes are active.\n" + applied),
            # The same loss, followed by that pass failing.
            "failed pass": (FakeCargoSweep(failing, after=lose), lambda: False, 2,
                            f"Sweep failed during Artifacts from removed toolchains on {primary}: "
                            "[ERROR] permission denied. That pass may be partially applied; no further cleanup ran.\n"
                            + applied),
        }
        for name, (cargo, building, calls, outcome) in cases.items():
            with self.subTest(name):
                deferred.update(active=False)
                entry.exists() or entry.write_bytes(content)
                code, out, _ = self.sweep(cargo=cargo, building=building, cwd=self.primary)
                self.assertEqual(code, 1, out)
                self.assertEqual(len(cargo.calls), calls)
                self.assertIn(outcome, out)
                self.assertIn(f"[checkout] {lost}\n", out)
                self.assertIn(f"These parts were left unassessed:\n  {lost}\n", out)

    def test_a_worktree_lost_before_a_startup_exit_is_named(self):
        # The locked worktree has no target, so no pass would ever revalidate it.
        lose, restore = self.lose_after_discovery(self.locked)
        lost = f"{self.locked}: the selected checkout no longer exists"
        real_run = subprocess.run
        cases = {
            "build already active": ((), lambda: True, None, "Sweep deferred because build processes are active.\n"
                                                             "No passes were applied.\n"),
            "tool install failed": (("--install-tools",), lambda: False, SimpleNamespace(returncode=1), ""),
        }
        for name, (argv, building, install, outcome) in cases.items():
            def run(command, *args, install=install, **kwargs):
                # Only the cargo-sweep installer is replaced; discovery still runs Git and Cargo.
                if command[0] == "bash":
                    return install
                return real_run(command, *args, **kwargs)

            with self.subTest(name), lose, patch.object(subprocess, "run", run):
                restore()
                cargo = FakeCargoSweep()
                code, out, err = self.sweep(*argv, cargo=cargo, building=building, cwd=self.primary)
                self.assertEqual(code, 1, out + err)
                self.assertEqual(cargo.calls, [])
                self.assertIn(outcome, out)
                self.assertIn(f"[checkout] {lost}\n", out)
                self.assertIn(f"These parts were left unassessed:\n  {lost}\n", out)
                if install:
                    self.assertIn("sweep: cargo-sweep could not be installed", err)

    def test_an_early_exit_with_every_worktree_present_keeps_its_exit(self):
        code, out, _ = self.sweep(building=lambda: True)
        self.assertEqual(code, 0, out)
        self.assertIn("Sweep deferred because build processes are active.\nNo passes were applied.\n", out)
        self.assertNotIn("unassessed", out)

    def test_incremental_removal_retries_once_only_for_a_directory_race(self):
        env = {"SWEEP_INCREMENTAL_MAX_GIB": "0"}
        for case in ("race", "denied", "build"):
            with self.subTest(case=case):
                cache = self.primary / "target" / "debug" / "incremental"
                cache.mkdir(parents=True, exist_ok=True)
                (cache / "file").write_bytes(b"x" * 8192)
                calls = []
                def remove(paths, case=case):
                    calls.append(paths)
                    if case == "denied":
                        return 1, "rm: cannot remove 'file': Permission denied"
                    if len(calls) == 1:
                        return 1, "rm: cannot remove 'incremental': Directory not empty"
                    return REAL_REMOVE(paths)
                code, out, err = self.sweep(env=env, remove=remove,
                                            building=lambda case=case: case == "build" and len(calls) == 1)
                if case == "race":
                    self.assertEqual(code, 0, out + err)
                    self.assertEqual(len(calls), 2)
                    self.assertIn("A cleanup directory changed during removal. Retrying once.", err)
                    self.assertFalse(cache.exists())
                elif case == "denied":
                    self.assertEqual(code, 1)
                    self.assertEqual(len(calls), 1)
                    self.assertIn("Permission denied", err)
                    self.assertIn("Sweep failed during Incremental caches", out)
                else:
                    self.assertEqual(code, 0)
                    self.assertEqual(len(calls), 1)
                    self.assertIn("Sweep deferred", out)
                    self.assertNotIn("Retrying", err)
                    self.assertTrue(cache.exists())

    def test_stale_external_targets_are_removed_once_and_protected_ones_kept(self):
        tagged = cargo_output
        old = tagged(self.cache / "old")
        fresh = tagged(self.cache / "fresh")
        configured = tagged(self.cache / "configured")
        self.configure(self.linked, configured)
        holder = tagged(self.cache / "holder")
        git(holder / "debug" / "deps", "init", "-q", "nested")
        nested = self.cache / "clone"
        nested.mkdir()
        git(nested, "init", "-q")
        inside = tagged(nested / "target")
        self.age(old, configured, holder, nested)

        code, out, err = self.sweep("--dry-run")
        self.assertEqual(code, 0, out + err)
        section = out.split(f"{report.ORPHANS}:\n")[1]
        self.assertIn(f"  {old}  ~", section)
        self.assertIn(f"Kept {configured}: overlaps the protected path {configured}", section)
        self.assertIn(f"Kept {holder}: contains the Git checkout at {holder / 'debug' / 'deps' / 'nested'}", section)
        self.assertIn(f"Kept {inside}: is inside the Git checkout at {nested}", section)
        self.assertNotIn(str(fresh), out)
        self.assertTrue(all(path.exists() for path in (old, fresh, configured, holder, inside)))

        code, out, err = self.sweep()
        self.assertEqual(code, 0, out + err)
        self.assertIn(f"-- removing {old}", out)
        self.assertFalse(old.exists())
        self.assertTrue(all(path.exists() for path in (fresh, configured, holder, inside)))
        code, out, _ = self.sweep()
        self.assertEqual(code, 0)
        self.assertNotIn("-- removing", out)

        # An explicit root still protects the other registered checkouts' configured targets.
        code, out, _ = self.sweep("--dry-run", str(self.primary), cwd=self.root)
        self.assertEqual(code, 0)
        self.assertIn(f"Kept {configured}: overlaps the protected path {configured}", out)

    def test_status_renders_the_schedule_in_plain_bold_and_color(self):
        blocked = schedule.Registration("systemd", True, "unit", argv=["/gone/linux-cargo-sweep.sh", "run", "/gone"],
                                        directory=str(self.primary), environment={}, next_run="Wed 04:26",
                                        last_result="failed with exit status 203/EXEC")
        described = schedule.describe([blocked], {})
        for mode, heading, value, blocker in (
            ("plain", "Schedule:", "Systemd timer loaded | Next Wed 04:26",
             "    Cannot start: runner missing: /gone/linux-cargo-sweep.sh"),
            ("color", "\x1b[1;36mSchedule:\x1b[0m", "\x1b[33mSystemd timer loaded\x1b[0m \x1b[2m|\x1b[0m Next Wed 04:26",
             "    \x1b[33mCannot start: runner missing: /gone/linux-cargo-sweep.sh\x1b[0m"),
            ("bold", "\x1b[1mSchedule:\x1b[0m", "Systemd timer loaded | Next Wed 04:26",
             "    Cannot start: runner missing: /gone/linux-cargo-sweep.sh"),
        ):
            with self.subTest(mode=mode), patch.object(report, "schedule_report", lambda settings: described):
                code, out, _ = self.sweep("--status", env={"SWEEP_STATUS_RENDER": mode})
                self.assertEqual(code, 0, out)
                self.assertIn(f"{heading} {value}", out)
                self.assertIn(f"\n{blocker}\n", out)
                self.assertIn(f"    Directory  {self.primary}\n", out)
                if mode == "plain":
                    self.assertNotIn("\x1b[", out)
        # A loaded timer whose command reply failed validation keeps its registration and the located problem.
        unknown = schedule.Registration("systemd", True, "unit", directory=str(self.primary), problems=[
            "could not read the loaded command: ExecStart.data[1]: not an (sasb...) entry"])
        with patch.object(report, "schedule_report", lambda settings: schedule.describe([unknown], {})):
            code, out, _ = self.sweep("--status", env={"SWEEP_STATUS_RENDER": "plain"})
        self.assertEqual(code, 0, out)
        self.assertIn("Schedule: Systemd timer loaded | Last result: none recorded\n"
                      "    Cannot start: the registered command could not be read\n"
                      "    could not read the loaded command: ExecStart.data[1]: not an (sasb...) entry\n"
                      "    Runner     unknown\n", out)
        # An unreadable history is named beside the scheduler's result; the warning and exit stay the scheduler's.
        history = schedule.Registration("systemd", True, "unit", argv=["/bin/bash", str(SCRIPTS / "linux-cargo-sweep.sh"), "run"],
                                        directory=str(self.primary), environment={}, last_result="success",
                                        history=["could not read /logs/sweep.log: Permission denied"])
        with patch.object(report, "schedule_report", lambda settings: schedule.describe([history], {})):
            code, out, _ = self.sweep("--status", env={"SWEEP_STATUS_RENDER": "color"})
        self.assertEqual(code, 0, out)
        self.assertIn("\x1b[32mSystemd timer loaded\x1b[0m \x1b[2m|\x1b[0m Last result: success\n"
                      "    History unavailable: could not read /logs/sweep.log: Permission denied\n", out)
        with patch.object(report, "schedule_report", lambda settings: schedule.describe([], {})):
            code, out, _ = self.sweep("--status", env={"SWEEP_STATUS_RENDER": "plain"})
        # A missing schedule is health information; the complete preview still succeeds.
        self.assertEqual(code, 0, out)
        self.assertIn("Schedule: Not installed\n    Run `just install-sweep` to install it.\n", out)
        code, out, _ = self.sweep("--dry-run")
        self.assertNotIn("Schedule:", out)
        code, _, err = self.sweep("--status", "--schedule-summary", "Not installed")
        self.assertEqual(code, 2)
        self.assertIn("unknown option: --schedule-summary", err)

    def test_a_cap_overage_already_covered_by_earlier_passes_is_an_estimated_share(self):
        target = self.primary / "target"
        stale, excess = target / "stale", target / "excess"
        for path in (stale, excess):
            path.write_bytes(b"x" * 8192)
        settle()
        replies = {(str(target), "--time", True): candidates(stale),
                   (str(target), "--maxsize", True): candidates(stale, excess, criterion="--maxsize",
                                                                excess=12_288)}
        code, out, _ = self.sweep("--dry-run", cargo=FakeCargoSweep(replies), cwd=self.primary)
        self.assertEqual(code, 0, out)
        cap = out.split("Expected to reclaim:\n")[1]
        # The 12 KiB overage less the 8 KiB already credited is half of `excess`.
        for label, size in (("Artifacts older than 14 days", allocated(stale)),
                            ("Cargo size cap (200 GB) (estimated share)", allocated(excess) // 2)):
            cell = report.size_cell(size, estimated=True).strip()
            self.assertRegex(cap, rf"{re.escape(label)} +{re.escape(cell)}\n")

    def test_a_nested_targets_cap_subtracts_what_the_other_targets_cap_already_removes_under_it(self):
        outer = self.root / "shared cache"
        inner = outer / "inner"
        inner.mkdir(parents=True)
        credited, other = inner / "credited", inner / "other"
        credited.write_bytes(b"x" * 16384)
        other.write_bytes(b"y" * 8192)
        settle()
        replies = {(str(outer), "--maxsize", True): candidates(credited, criterion="--maxsize", excess=16_384),
                   (str(inner), "--maxsize", True): candidates(other, criterion="--maxsize", excess=12_288)}
        big, small = (path.stat().st_blocks * 512 for path in (credited, other))
        # Selection order is primary, linked, locked: the linked checkout's target is capped first.
        for first, second, rows in (
            # The outer cap removes 16 KiB under the inner target, more than its 12 KiB overage.
            (outer, inner, {outer: big, inner: 0}),
            # The inner cap removes 8 KiB, leaving 8 KiB of the outer 16 KiB overage as a share.
            (inner, outer, {inner: small, outer: int(big * 0.5)}),
        ):
            with self.subTest(first=first.name):
                self.configure(self.linked, first)
                self.configure(self.locked, second)
                code, out, _ = self.sweep("--dry-run", cargo=FakeCargoSweep(replies), cwd=self.primary)
                self.assertEqual(code, 0, out)
                for path, blocks in rows.items():
                    self.assertIn(f"  {path}  {report.size_cell(blocks, estimated=True).strip()}\n", out)
                total = report.size_cell(sum(rows.values()), estimated=True).strip()
                self.assertRegex(out, rf"Estimated reclaim +{re.escape(total)}\n")
                if big == 16384 and small == 8192:
                    self.assertRegex(out, r"Estimated reclaim +~16\.0 KiB\n")

    def test_an_age_parent_of_a_counted_incremental_cache_feeds_the_cap_only_new_bytes(self):
        target = self.primary / "target"
        build = target / "debug" / "build" / "crate-1"
        cache = build / "out" / "incremental"
        cache.mkdir(parents=True)
        (cache / "query").write_bytes(b"x" * 8192)
        (build / "output").write_bytes(b"y" * 4096)
        excess = target / "excess"
        excess.write_bytes(b"z" * 8192)
        settle()
        once = sum(os.lstat(os.path.join(directory, name)).st_blocks * 512
                   for directory, names, files in os.walk(build) for name in (*names, *files))
        once += build.lstat().st_blocks * 512
        # Logical bytes already credited: 8 KiB incremental plus 4 KiB age.
        replies = {(str(target), "--time", True): candidates(build),
                   (str(target), "--maxsize", True): candidates(build, excess, criterion="--maxsize",
                                                                excess=16_384)}
        env = {"SWEEP_INCREMENTAL_MAX_GIB": "0"}
        code, out, _ = self.sweep("--dry-run", cargo=FakeCargoSweep(replies), cwd=self.primary, env=env)
        self.assertEqual(code, 0, out)
        reclaim = out.split("Expected to reclaim:\n")[1]
        # The 16 KiB overage less the 12 KiB already credited is half of `excess`.
        share = allocated(excess) // 2
        cell = report.size_cell(share, estimated=True).strip()
        self.assertRegex(reclaim, rf"Cargo size cap \(200 GB\) \(estimated share\) +{re.escape(cell)}\n")
        total = report.size_cell(once + share, estimated=True).strip()
        self.assertRegex(reclaim, rf"Estimated reclaim +{re.escape(total)}\n")

        # The capacity projection sees the subtree once and stays below the floor.
        usage = lambda path: (10 * report.GIB, 5 * report.GIB, report.GIB - once - 1)  # noqa: E731
        cargo = FakeCargoSweep(replies)
        code, out, _ = self.sweep("--dry-run", cargo=cargo, cwd=self.primary, usage=usage,
                                  env=dict(env, SWEEP_MIN_FREE_GIB="1"))
        self.assertEqual(code, 0, out)
        self.assertEqual([call[0][-2] for call in cargo.calls if call[2] == str(target) and "--maxsize" in call[0]],
                         ["120GB"])


import base64  # noqa: E402


def real_cargo_sweep():
    """None when the real `cargo` and `cargo sweep` can run, else why not."""
    if shutil.which("cargo") is None:
        return "cargo is not installed"
    try:
        probe = subprocess.run(["cargo", "sweep", "--version"], stdin=subprocess.DEVNULL, capture_output=True)
    except OSError as error:
        return f"cargo sweep cannot run: {error}"
    return None if probe.returncode == 0 else "cargo-sweep is not installed"


@unittest.skipIf(real_cargo_sweep(), real_cargo_sweep())
class RealCargoSweepTests(unittest.TestCase):
    """The shipped engine against real Cargo and cargo-sweep output."""

    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name).resolve()
        if not self.refreshes_access_times() and os.path.isdir("/dev/shm"):
            # A `noatime` temporary directory would skip the access-time cases.
            memory = tempfile.TemporaryDirectory(dir="/dev/shm")
            self.addCleanup(memory.cleanup)
            self.root = Path(memory.name).resolve()
        self.project = self.root / "aged"
        crate(self.project, "aged")
        pin_toolchain(self.project)
        self.cache = self.root / "cache"
        self.cache.mkdir()
        env = {key: value for key, value in os.environ.items()
               if key not in ("CARGO_TARGET_DIR", "RUSTC_WRAPPER", "CARGO_BUILD_RUSTC_WRAPPER")}
        subprocess.run(["cargo", "build", "--offline", "--quiet"], cwd=self.project, env=env, check=True,
                       stdin=subprocess.DEVNULL, capture_output=True)
        self.artifacts = sorted((self.project / "target" / "debug" / "deps").glob("libaged-*.rlib"))
        self.assertTrue(self.artifacts)

    def age(self, days=40):
        # An access time older than the modification time is refreshed by
        # the next read under both Linux `relatime` and APFS's default.
        past = time.time() - days * 86400
        for directory, names, files in os.walk(self.project / "target"):
            for name in (*names, *files):
                os.utime(os.path.join(directory, name), (past, past + 3600), follow_symlinks=False)

    def fingerprint_metadata(self):
        """(atime, mtime, ctime) of each file under the target's `.fingerprint` directories.

        Directories keep only (mtime, ctime): listing one, as every pass
        must, refreshes its access time, and cargo-sweep never reads it.
        """
        state = {}
        for top in (self.project / "target").glob("*/.fingerprint"):
            for directory, names, files in os.walk(top):
                for name in (*names, *files):
                    entry = os.lstat(os.path.join(directory, name))
                    times = (entry.st_mtime_ns, entry.st_ctime_ns)
                    state[os.path.join(directory, name)] = times if name in names else (entry.st_atime_ns, *times)
        self.assertTrue(any(path.endswith(".json") for path in state), state)
        return state

    def refreshes_access_times(self):
        probe = self.root / "probe"
        probe.write_text("x")
        past = time.time() - 40 * 86400
        os.utime(probe, (past, past + 3600))
        probe.read_text()
        return probe.stat().st_atime > past + 86400

    def sweep(self, *argv, utime=None, env=None, checkout=None):
        out = io.StringIO()
        patches = [patch.object(report, "building", lambda: False),
                   patch.object(report, "thin_snapshots", lambda: None),
                   patch.dict(os.environ, {"SWEEP_ORPHAN_DIRS": str(self.cache), "SWEEP_MIN_FREE_GIB": "0",
                                           **(env or {})})]
        if utime is not None:
            patches.append(patch.object(os, "utime", utime))
        for item in patches:
            item.start()
        try:
            os.environ.pop("CARGO_TARGET_DIR", None)
            with redirect_stdout(out), redirect_stderr(out):
                code = report.main([*argv, str(checkout or self.project)])
        finally:
            for item in reversed(patches):
                item.stop()
        return code, out.getvalue()

    def test_artifacts_past_the_age_threshold_are_estimated_then_removed(self):
        # cargo-sweep's toolchain pass reads fingerprints, even as a dry run,
        # which refreshes the access times its age pass reads. The run follows
        # the preview without re-aging: previewing must not protect them.
        self.age()
        before = self.fingerprint_metadata()
        writes = []
        code, out = self.sweep("--dry-run", utime=lambda *args, **kwargs: writes.append(args))
        self.assertEqual(code, 0, out)
        expected = out.split("Expected to reclaim:\n")[-1].split("\n\n")[0]
        self.assertRegex(expected, r"Artifacts older than 14 days +~[1-9]", out)
        # Read-only: no timestamp write, and access, modification and
        # inode-change times all as they were.
        self.assertEqual(writes, [])
        self.assertEqual(self.fingerprint_metadata(), before)
        code, out = self.sweep()
        self.assertEqual(code, 0, out)
        self.assertEqual([path for path in self.artifacts if path.exists()], [], out)

    def test_the_preview_still_estimates_the_toolchain_pass(self):
        # Fresh artifacts from the installed toolchain: the pass is assessed
        # (on a copy of the fingerprints) and expects no savings.
        code, out = self.sweep("--dry-run")
        self.assertEqual(code, 0, out)
        self.assertIn("No savings expected:\n", out)
        self.assertIn("  Artifacts from removed toolchains\n", out.split("No savings expected:\n")[1])
        self.assertNotIn("Estimate incomplete", out)

    def test_the_toolchain_estimate_from_the_copy_matches_the_cleanup(self):
        # A fingerprint from a toolchain that is not installed.
        for path in (self.project / "target").glob("*/.fingerprint/aged-*/lib-aged.json"):
            path.write_text(re.sub(r'"rustc":[0-9]+', '"rustc":1', path.read_text()))
        before = self.fingerprint_metadata()
        code, out = self.sweep("--dry-run")
        self.assertEqual(code, 0, out)
        self.assertEqual(self.fingerprint_metadata(), before)
        expected = out.split("Expected to reclaim:\n")[-1].split("\n\n")[0]
        self.assertRegex(expected, r"Artifacts from removed toolchains +~[1-9]", out)
        code, out = self.sweep()
        self.assertEqual(code, 0, out)
        self.assertEqual([path for path in self.artifacts if path.exists()], [], out)

    @unittest.skipIf(AS_ROOT, "root may create directories in a read-only one")
    def test_a_scratch_copy_that_cannot_be_created_leaves_only_the_toolchain_pass_unassessed(self):
        self.age()
        sealed = self.root / "sealed-tmp"
        sealed.mkdir()
        sealed.chmod(0o500)
        self.addCleanup(sealed.chmod, 0o755)
        before = self.fingerprint_metadata()
        target = self.project / "target"
        writes = []
        # The temporary directory is on the target's volume, so macOS needs no other placement either.
        with patch.object(tempfile, "tempdir", str(sealed)), \
                patch.object(report, "schedule_report", lambda settings: []):
            for mode in ("--dry-run", "--status"):
                with self.subTest(mode=mode):
                    code, out = self.sweep(mode, utime=lambda *args, **kwargs: writes.append(args))
                    self.assertEqual(code, 1, out)
                    self.assertNotIn("Traceback", out)
                    self.assertIn(f"Not assessed:\n  {target}: the toolchain estimate's scratch copy of its "
                                  f"fingerprints could not be created in the system temporary directory: ", out)
                    self.assertIn(str(sealed), out.split("Not assessed:\n")[1])
                    self.assertIn(f"Estimate incomplete for {target} (Artifacts from removed toolchains).", out)
                    expected = out.split("Expected to reclaim:\n")[-1].split("\n\n")[0]
                    self.assertRegex(expected, r"Artifacts older than 14 days +~[1-9]", out)
                    # The cap is still estimated; an incomplete volume projection keeps it at the pressure value.
                    self.assertIn("  Cargo size cap (120 GB)\n", out.split("No savings expected:\n")[1])
                    self.assertEqual(os.listdir(sealed), [])
        # A macOS placement on the target's volume is named as the place the copy was to go.
        with patch.object(report, "mirror_parent", lambda path: str(sealed)):
            code, out = self.sweep("--dry-run", utime=lambda *args, **kwargs: writes.append(args))
        self.assertEqual(code, 1, out)
        self.assertIn(f"Not assessed:\n  {target}: the toolchain estimate's scratch copy of its fingerprints "
                      f"could not be created in {sealed}: ", out)
        self.assertEqual(writes, [])
        self.assertEqual(self.fingerprint_metadata(), before)

    def test_a_scratch_copy_that_cannot_be_removed_keeps_the_toolchain_estimate_and_names_it(self):
        for path in (self.project / "target").glob("*/.fingerprint/aged-*/lib-aged.json"):
            path.write_text(re.sub(r'"rustc":[0-9]+', '"rustc":1', path.read_text()))
        scratch = self.root / "tmp"
        scratch.mkdir()
        target = self.project / "target"

        def refuse(path, *args, **kwargs):
            raise PermissionError(13, "Permission denied", path)

        with patch.object(tempfile, "tempdir", str(scratch)), patch.object(report.shutil, "rmtree", refuse), \
                patch.object(report, "schedule_report", lambda settings: []):
            for mode in ("--dry-run", "--status"):
                with self.subTest(mode=mode):
                    earlier = set(os.listdir(scratch))
                    code, out = self.sweep(mode)
                    left = [scratch / name for name in set(os.listdir(scratch)) - earlier]
                    self.assertEqual(len(left), 1, out)
                    # The estimate stands, so the preview is complete.
                    self.assertEqual(code, 0, out)
                    expected = out.split("Expected to reclaim:\n")[-1].split("\n\n")[0]
                    self.assertRegex(expected, r"Artifacts from removed toolchains +~[1-9]", out)
                    self.assertIn(f"Scratch not removed:\n  {left[0]}: the scratch copy of {target}'s fingerprints "
                                  f"could not be removed: [Errno 13] Permission denied", out)
                    self.assertNotIn("Estimate incomplete", out)

    def test_cleanup_keeps_the_age_of_a_nested_targets_fingerprints(self):
        if not self.refreshes_access_times():
            self.skipTest("this filesystem does not refresh access times on read")
        # Another checkout's configured target under this one's, its profile
        # three directories below the outer target: the outer toolchain pass
        # reads those fingerprints as well.
        inner = self.root / "inner"
        crate(inner, "inner")
        pin_toolchain(inner)
        nested = self.project / "target" / "dest" / "linked"
        write(inner / ".cargo" / "config.toml", f"[build]\ntarget-dir = {str(nested)!r}\n")
        env = {key: value for key, value in os.environ.items()
               if key not in ("CARGO_TARGET_DIR", "RUSTC_WRAPPER", "CARGO_BUILD_RUSTC_WRAPPER")}
        subprocess.run(["cargo", "build", "--offline", "--quiet"], cwd=inner, env=env, check=True,
                       stdin=subprocess.DEVNULL, capture_output=True)
        fingerprints = sorted(nested.glob("debug/.fingerprint/inner-*/lib-inner.json"))
        self.assertTrue(fingerprints)
        # Aged, but inside a 60-day age limit: the cleanup keeps them.
        self.age()
        before = {path: path.stat().st_atime_ns for path in fingerprints}

        def estimate():
            code, out = self.sweep("--dry-run", checkout=inner)
            self.assertEqual(code, 0, out)
            return out.split("Expected to reclaim:\n")[-1].split("\n\n")[0]

        self.assertRegex(estimate(), r"Artifacts older than 14 days +~[1-9]")
        # The outer preview's toolchain estimate reads a copy of the nested fingerprints.
        code, out = self.sweep("--dry-run")
        self.assertEqual(code, 0, out)
        code, out = self.sweep(env={"SWEEP_TIME_DAYS": "60"})
        self.assertEqual(code, 0, out)
        self.assertIn(f"[Artifacts from removed toolchains] {self.project / 'target'}", out)
        self.assertEqual({path: path.stat().st_atime_ns for path in fingerprints}, before, out)
        self.assertRegex(estimate(), r"Artifacts older than 14 days +~[1-9]")

    def test_a_refused_time_restoration_skips_the_cap_and_fails_the_run(self):
        if not self.refreshes_access_times():
            self.skipTest("this filesystem does not refresh access times on read")
        # Aged, but inside a 60-day age limit: the artifacts survive the age
        # pass and the toolchain pass's reads refresh their fingerprints.
        self.age()

        def refuse(*args, **kwargs):
            raise PermissionError(1, "Operation not permitted")

        code, out = self.sweep(utime=refuse, env={"SWEEP_TIME_DAYS": "60"})
        self.assertEqual(code, 1, out)
        target = self.project / "target"
        self.assertRegex(out, rf"Sweep finished, but these parts were left unassessed:\n  {re.escape(str(target))}: "
                              r"[0-9]+ fingerprint access times? .*could not be put back.*size cap was skipped")
        self.assertNotIn(f"[Cargo size cap (200 GB)] {target}", out)
        self.assertNotIn("Cargo size cap", out.split("Passes applied:")[1])


@unittest.skipIf(real_cargo_sweep(), real_cargo_sweep())
class RealOutDirCheckoutTests(unittest.TestCase):
    """An independent clone with edited source and no output of its own, inside real Cargo output.

    One real build per class: a crate whose build script gives it an
    `OUT_DIR`, and a clone built with an external `CARGO_TARGET_DIR`. Each
    test works on its own copy.
    """

    @classmethod
    def setUpClass(cls):
        scratch = tempfile.TemporaryDirectory()
        cls.addClassCleanup(scratch.cleanup)
        cls.template = Path(scratch.name).resolve()
        # An empty wrapper also overrides one set in Cargo configuration; a
        # caching wrapper such as kache leaves no incremental cache behind.
        env = {key: value for key, value in os.environ.items() if key != "CARGO_TARGET_DIR"}
        env.update(RUSTC_WRAPPER="", CARGO_BUILD_RUSTC_WRAPPER="", CARGO_INCREMENTAL="1")
        project = cls.template / "repo"
        crate(project, "scripted")
        pin_toolchain(project)
        write(project / "build.rs", "fn main() {}\n")
        git(project, "init", "-q")
        source = cls.template / "source"
        crate(source, "vendored")
        pin_toolchain(source)
        git(source, "init", "-q")
        git(source, "add", "-A")
        git(source, "commit", "-q", "-m", "vendored")
        write(source / "src" / "lib.rs", "pub fn edited() {}\n")
        for directory, extra in ((project, {}), (source, {"CARGO_TARGET_DIR": str(cls.template / "external")})):
            subprocess.run(["cargo", "build", "--offline", "--quiet"], cwd=directory, env=dict(env, **extra),
                           check=True, stdin=subprocess.DEVNULL, capture_output=True)

    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name).resolve()
        shutil.copytree(self.template, self.root, symlinks=True, dirs_exist_ok=True)
        self.project = self.root / "repo"
        self.target = self.project / "target"
        [self.out_dir] = (self.target / "debug" / "build").glob("scripted-*/out")
        self.artifacts = sorted((self.target / "debug" / "deps").glob("libscripted-*.rlib"))
        self.assertTrue(self.artifacts)

    def place(self, directory):
        """Move the clone to `directory`; return its edited source file."""
        shutil.move(self.root / "source", directory)
        self.assertEqual(scope.nested_checkout(directory), None)
        return directory / "src" / "lib.rs"

    def age(self):
        past = time.time() - 40 * 86400
        for directory, names, files in os.walk(self.target):
            for name in (*names, *files):
                os.utime(os.path.join(directory, name), (past, past + 3600), follow_symlinks=False)

    def sweep(self, *argv, env=None):
        """Run the engine with the real cargo-sweep; return (code, output, targets cargo-sweep received)."""
        received = []

        def record(arguments, cwd, child_env, echo):
            received.append(child_env["CARGO_TARGET_DIR"])
            return REAL_RUN_CARGO_SWEEP(arguments, cwd, child_env, echo)

        out = io.StringIO()
        previous = os.getcwd()
        os.chdir(self.project)
        patches = [patch.object(report, "building", lambda: False),
                   patch.object(report, "thin_snapshots", lambda: None),
                   patch.object(report, "run_cargo_sweep", record),
                   patch.dict(os.environ, {"SWEEP_ORPHAN_DIRS": str(self.root / "cache"), "SWEEP_MIN_FREE_GIB": "0",
                                           **(env or {})})]
        for item in patches:
            item.start()
        try:
            os.environ.pop("CARGO_TARGET_DIR", None)
            with redirect_stdout(out), redirect_stderr(out):
                code = report.main(list(argv))
        finally:
            for item in reversed(patches):
                item.stop()
            os.chdir(previous)
        return code, out.getvalue(), received

    def assert_kept_out(self, clone, edited, env):
        detail = f"contains the Git checkout at {clone}, which a cleanup pass could delete"
        selection = scope.select_explicit([str(self.project)], self.root)
        result = scope.collect_targets(selection)
        self.assertEqual((result.targets, result.issues), ([], []))
        self.assertEqual([(skip.path, skip.detail) for skip in result.skipped],
                         [(str(self.target), detail)])
        for argv in (["--dry-run"], [], ["--dry-run", str(self.project)], [str(self.project)]):
            with self.subTest(argv=argv):
                code, out, received = self.sweep(*argv, env=env)
                self.assertEqual(code, 0, out)
                self.assertRegex(out, rf"Skipped (target )?{re.escape(f'{self.target}: {detail} (used by {self.project})')}")
                self.assertEqual(received, [], out)
                self.assertNotIn(f"incremental caches under {self.target}", out)
                self.assertEqual(edited.read_text(), "pub fn edited() {}\n")
                self.assertTrue(all(path.exists() for path in self.artifacts), out)

    def test_a_clone_in_a_build_script_out_dir_is_withheld_from_every_cargo_pass(self):
        clone = self.out_dir / "clone"
        edited = self.place(clone)
        fingerprints = list(self.target.glob("debug/.fingerprint/scripted-*/lib-scripted.json"))
        self.assertTrue(fingerprints)
        for path in fingerprints:
            path.write_text(re.sub(r'"rustc":[0-9]+', '"rustc":1', path.read_text()))
        self.age()
        self.assert_kept_out(clone, edited, {"SWEEP_MAX_SIZE": "1B", "SWEEP_HARD_MAX_SIZE": "1B"})

    def test_a_clone_in_either_incremental_cache_is_neither_credited_nor_deleted(self):
        incremental = self.target / "debug" / "incremental"
        self.assertTrue(any(incremental.iterdir()))
        for parent in (incremental, self.target / "debug" / "incremental.kache-auto"):
            with self.subTest(parent=parent.name):
                clone = parent / "clone"
                edited = self.place(clone)
                self.assert_kept_out(clone, edited, {"SWEEP_INCREMENTAL_MAX_GIB": "0"})
                shutil.move(clone, self.root / "source")

    def test_a_clone_directly_under_the_target_is_swept_around(self):
        clone = self.target / "clone"
        edited = self.place(clone)
        self.age()
        selection = scope.select_explicit([str(self.project)], self.root)
        self.assertEqual([t.path for t in scope.collect_targets(selection).targets], [str(self.target)])
        code, out, received = self.sweep(env={"SWEEP_INCREMENTAL_MAX_GIB": "0", "SWEEP_MAX_SIZE": "1B",
                                              "SWEEP_HARD_MAX_SIZE": "1B"})
        self.assertEqual(code, 0, out)
        self.assertIn(str(self.target), received)
        self.assertEqual([path for path in self.artifacts if path.exists()], [], out)
        self.assertFalse(self.out_dir.exists(), out)
        self.assertEqual(edited.read_text(), "pub fn edited() {}\n")


class WindowsDispatchTests(unittest.TestCase):
    """`sweep-host.sh` against a Windows SSH host: the calling scripts travel on stdin."""

    FILES = ("windows-cargo-sweep.ps1", "windows-sweep-preview.ps1", "windows-sweep-scope.ps1",
             "windows-sweep-policy.ps1", "windows-sweep-schedule.ps1")

    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        scripts, tools = self.root / "scripts", self.root / "bin"
        scripts.mkdir()
        tools.mkdir()
        for name in ("sweep-host.sh", "windows-sweep-remote.ps1", *self.FILES):
            shutil.copyfile(SCRIPTS / name, scripts / name)
        (scripts / "cross-check-hosts.sh").write_text(
            'SSH=(ssh -o BatchMode=yes)\ncalling_host_identity() { origin_host=caller; worktree=feat; }\n')
        ssh = tools / "ssh"
        ssh.write_text("""#!/bin/bash
while [[ "$1" != -- ]]; do shift; done
command="$3"
case "$command" in
    echo*) echo "sweep-powershell=Windows_NT sweep-cmd=%OS%" ;;
    *) printf '%s' "$command" > "$FIXTURE/command"; cat > "$FIXTURE/stdin"; exit "${FIXTURE_EXIT:-0}" ;;
esac
""")
        ssh.chmod(0o755)
        self.env = dict(os.environ, PATH=f"{tools}:{os.environ['PATH']}", FIXTURE=str(self.root))

    def dispatch(self, *args, **env):
        return subprocess.run(["bash", "scripts/sweep-host.sh", *args], cwd=self.root,
                              env=dict(self.env, **env), capture_output=True, text=True)

    def test_run_and_status_ship_the_calling_scripts_and_settings(self):
        for operation, render in (("run", "plain"), ("status", "color")):
            with self.subTest(operation=operation):
                result = self.dispatch(operation, "win-host", SWEEP_STATUS_RENDER=render)
                self.assertEqual(result.returncode, 0, result.stderr)
                command = (self.root / "command").read_text()
                self.assertLess(len(command), 8191)
                prefix = "powershell.exe -NoProfile -NonInteractive -OutputFormat Text -ExecutionPolicy Bypass -EncodedCommand "
                self.assertTrue(command.startswith(prefix), command[:120])
                loader = base64.b64decode(command[len(prefix):]).decode("utf-16-le")
                self.assertEqual(loader, (SCRIPTS / "windows-sweep-remote.ps1").read_bytes().decode())
                bundle = json.loads(base64.b64decode((self.root / "stdin").read_text()))
                self.assertEqual((bundle["operation"], bundle["style"], bundle["clone"]),
                                 (operation, render, "caller--feat/rusty-biscuit"))
                self.assertEqual(sorted(bundle["files"]), sorted(self.FILES))
                for name, data in bundle["files"].items():
                    self.assertEqual(base64.b64decode(data), (SCRIPTS / name).read_bytes(), name)

    def test_the_remote_exit_status_reaches_the_caller(self):
        for operation in ("run", "status"):
            with self.subTest(operation=operation):
                self.assertEqual(self.dispatch(operation, "win-host", FIXTURE_EXIT="3").returncode, 3)


REAL_REMOVE = report.remove_paths
REAL_RUN_CARGO_SWEEP = report.run_cargo_sweep


class TimedResult(unittest.TextTestResult):
    """Fails a test that passes but takes longer than the Level 1 limit, setup and cleanup included."""

    LIMIT_SECONDS = 5.0

    def startTest(self, test):
        self._started = time.perf_counter()
        super().startTest(test)

    def addSuccess(self, test):
        elapsed = time.perf_counter() - self._started
        if elapsed <= self.LIMIT_SECONDS:
            super().addSuccess(test)
            return
        failure = AssertionError(f"took {elapsed:.2f}s, over the {self.LIMIT_SECONDS:g} s Level 1 limit")
        self.addFailure(test, (AssertionError, failure, None))


class TimedRunner(unittest.TextTestRunner):
    resultclass = TimedResult


if __name__ == "__main__":
    outcome = unittest.main(exit=False, testRunner=TimedRunner).result
    print(f"sweep fixtures: Unix adapter ({sys.platform}, Python {sys.version.split()[0]})")
    sys.exit(0 if outcome.wasSuccessful() else 1)
