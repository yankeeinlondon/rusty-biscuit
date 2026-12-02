"""Regression checks for the sweep policy engine, scope discovery, and recipe dispatcher."""

from contextlib import redirect_stderr, redirect_stdout
import importlib.util
import io
import json
import os
from pathlib import Path
import plistlib
import re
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
        self.root = Path(scratch.name)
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
                         [f"ran:local --install-tools {self.root.name}",
                          "ran:guest --install-tools rusty-biscuit", "ran:mac --install-tools rusty-biscuit"])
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
        for operation, expected in (("run", "ran:guest --install-tools rusty-biscuit"),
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


class FakeScheduler:
    """systemctl, busctl, journalctl, crontab, loginctl, launchctl, and plutil, in memory.

    `daemon-reload` loads the unit files on disk, `bootstrap` loads a plist,
    and everything a reader asks for comes from that loaded state, so a test
    sees what a real manager would report rather than what was written.
    """

    def __init__(self, units):
        self.units = units
        self.manager = True
        self.loaded = None
        self.active = False
        self.result, self.exit_timestamp, self.journal = "success", "", []
        self.crontab = None
        self.linger = "yes"
        self.gui = True
        self.agent = None
        self.fail = set()
        self.calls = []

    def __call__(self, argv, stdin=None):
        self.calls.append(argv)
        tool, *rest = argv
        if tool == "systemctl":
            return self.systemctl(rest[1:])
        if tool == "busctl":
            return self.busctl(rest[-1])
        if tool == "journalctl":
            return 0, "".join(json.dumps(entry) + "\n" for entry in self.journal), ""
        if tool == "crontab":
            if rest == ["-l"]:
                return (1, "", "no crontab for fixture\n") if self.crontab is None else (0, self.crontab, "")
            if "crontab" in self.fail:
                return 1, "", "crontab refused"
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
        return {"WorkingDirectory": directory, "Result": self.result, "ExecMainStatus": "0",
                "ExecMainExitTimestamp": self.exit_timestamp,
                "FragmentPath": str(self.units / "rusty-biscuit-sweep.service")}

    def busctl(self, name):
        argv, _, environment = schedule.parse_unit(self.loaded)
        if name == "ExecStart":
            return 0, json.dumps({"type": "a(sasbttttuii)", "data": [[argv[0], argv, False, 0, 0, 0, 0, 0, 0, 0]]}), ""
        return 0, json.dumps({"type": "as", "data": [f"{key}={value}" for key, value in environment.items()]}), ""

    def launchctl(self, rest):
        verb, target = rest[0], rest[1]
        if verb == "print":
            if "/" not in target.split("/", 1)[1]:
                return (0, "", "") if self.gui or target.startswith("user/") else (113, "", "")
            if self.agent and target == f"{self.agent[0]}/{schedule.LABEL}":
                domain, argv, directory, environment = self.agent
                lines = [f"{target} = {{", "\tstate = not running", "\targuments = {",
                         *(f"\t\t{word}" for word in argv), "\t}", f"\tworking directory = {directory}",
                         "\tinherited environment = {", "\t\tPATH => /usr/bin", "\t}", "\tenvironment = {",
                         *(f"\t\t{key} => {value}" for key, value in environment.items()), "\t}",
                         "\tendpoints = {", '\t\t"x" = {', "\t\t\tport = 0", "\t\t}", "\t}",
                         "\tlast exit code = (never exited)", "}"]
                return 0, "\n".join(lines) + "\n", ""
            return 113, "", "Could not find service"
        if verb == "bootout":
            if self.agent and target == f"{self.agent[0]}/{schedule.LABEL}":
                self.agent = None
                return 0, "", ""
            return 3, "", "No such process"
        if verb == "bootstrap":
            if "bootstrap" in self.fail:
                return 5, "", "Bootstrap failed: 5: Input/output error"
            argv, directory, environment = schedule.read_plist(Path(rest[2]).read_bytes())
            self.agent = (target, argv, directory, environment)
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
        self.assertEqual(schedule.log_outcome(self.home / "state" / "rusty-biscuit-sweep.log").split(" (")[0],
                         "success")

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
        self.assertEqual(schedule.parse_unit(service), (["/bin/bash", runner, "run"], directory,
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
            reply = replies[name]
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
        # The same distinction holds for a loaded job, read from `launchctl print`.
        self.fake.agent = (f"gui/{os.getuid()}", [], str(self.primary), {})
        [found] = self.inspect("macos")
        self.assertEqual((found.loaded, found.argv, found.blockers), (True, [], ["no command is registered"]))
        self.assertEqual(self.schedule("macos", "status")[0], 0)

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
        self.calls.append((tuple(arguments), cwd, target))
        quoted = json.dumps(target)
        reply = self.replies.get((target, criterion, dry))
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
        self.patches = [patch.object(os, "stat", self.wrap(self.real_stat)),
                        patch.object(os, "lstat", self.wrap(self.real_lstat))]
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

    def sweep(self, *argv, cargo=None, building=lambda: False, usage=None, remove=None, cwd=None, env=None):
        """Run the engine in-process; return (exit code, stdout, stderr)."""
        out, err = io.StringIO(), io.StringIO()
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
        expected = []
        for target, owner in ((self.primary / "target", self.primary), (shared, self.linked)):
            for criterion in (("--installed",), ("--time", "14"), ("--maxsize", "200GB")):
                expected.append(((*criterion, str(owner)), str(owner), str(target)))
        for argv, prefix in ((["--dry-run"], ("--dry-run", "--verbose")), ([], ())):
            with self.subTest(argv=argv):
                cargo = FakeCargoSweep()
                code, out, err = self.sweep(*argv, cargo=cargo, cwd=self.locked)
                self.assertEqual(code, 0, out + err)
                self.assertEqual(cargo.calls, [((*prefix, *arguments), cwd, target)
                                               for arguments, cwd, target in expected])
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
        for launch in (self.primary, self.linked, self.locked / "src"):
            cargo = FakeCargoSweep(replies)
            code, out, err = self.sweep("--dry-run", cargo=cargo, cwd=launch)
            self.assertEqual(code, 0, out + err)
            outputs.append((out, cargo.calls))
        self.assertEqual(outputs[0], outputs[1])
        self.assertEqual(outputs[0], outputs[2])
        self.assertEqual(tree_state(self.root), before)
        out, calls = outputs[0]
        self.assertEqual([(cwd, target) for _, cwd, target in calls],
                         [(str(owner), str(owner / "target")) for owner in (self.primary, self.linked)
                          for _ in range(3)])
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
        self.assertIn(f"Estimate incomplete for {guarded} ({report.ORPHANS})", out)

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

    def test_a_failure_logged_with_a_zero_exit_stops_the_run_nonzero(self):
        primary = str(self.primary / "target")
        for line in ('[WARN] Failed to remove: "x"', "[ERROR] permission denied"):
            with self.subTest(line=line):
                cargo = FakeCargoSweep({(primary, "--time", False): (0, [line, f'[INFO] Cleaned 1.0 KiB from "{primary}"'])})
                code, out, _ = self.sweep(cargo=cargo)
                self.assertEqual(code, 1)
                self.assertIn(f"Sweep failed during Artifacts older than 14 days on {primary}: {line}. "
                              "That pass may be partially applied; no further cleanup ran.", out)
                self.assertIn(f"Passes applied:\n  Incremental caches: {primary} (checkout {self.primary})\n"
                              f"  Artifacts from removed toolchains: {primary} (checkout {self.primary})\n", out)
                self.assertEqual(len(cargo.calls), 2)

    def test_a_build_starting_between_passes_defers_successfully(self):
        state = {"active": False}
        cargo = FakeCargoSweep(after=lambda arguments: state.update(active=True))
        code, out, _ = self.sweep(cargo=cargo, building=lambda: state["active"])
        self.assertEqual(code, 0, out)
        self.assertEqual(len(cargo.calls), 1)
        self.assertIn("Sweep deferred because build processes are active.\nPasses applied:\n"
                      f"  Incremental caches: {self.primary / 'target'} (checkout {self.primary})\n"
                      f"  Artifacts from removed toolchains: {self.primary / 'target'} (checkout {self.primary})\n",
                      out)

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
        replies = {(str(target), "--time", True): candidates(stale),
                   (str(target), "--maxsize", True): candidates(stale, excess, criterion="--maxsize",
                                                                excess=12_288)}
        code, out, _ = self.sweep("--dry-run", cargo=FakeCargoSweep(replies), cwd=self.primary)
        self.assertEqual(code, 0, out)
        cap = out.split("Expected to reclaim:\n")[1]
        self.assertRegex(cap, r"Artifacts older than 14 days +~8\.0 KiB")
        self.assertRegex(cap, r"Cargo size cap \(200 GB\) \(estimated share\) +~4\.0 KiB")


import base64  # noqa: E402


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
                self.assertEqual(loader, (SCRIPTS / "windows-sweep-remote.ps1").read_text())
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


if __name__ == "__main__":
    outcome = unittest.main(exit=False).result
    print(f"sweep fixtures: Unix adapter ({sys.platform}, Python {sys.version.split()[0]})")
    sys.exit(0 if outcome.wasSuccessful() else 1)
