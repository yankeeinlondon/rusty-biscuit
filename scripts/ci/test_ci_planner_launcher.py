#!/usr/bin/env python3
"""`scripts/ci/ci-planner.sh`: which `ci-planner` binary each mode runs, and
`scripts/ci/plan-generation.sh`: which plan generation it is asked for.

Each test copies the launcher into a scratch tree, so its "checkout" is that
tree and its `target/` holds only the fake binaries the test puts there. A
fake binary is a shell script that answers `compatibility --json` with the
`plan_read` it was given and otherwise prints its own label and arguments.
`cargo` is either a logging shim or absent from PATH; no test builds anything.
"""
from __future__ import annotations

import json
import os
import shutil
import stat
import subprocess
import tempfile
import unittest
from pathlib import Path

LAUNCHER = Path(__file__).resolve().parent / "ci-planner.sh"


def _executable(path: Path, text: str) -> Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")
    path.chmod(path.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
    return path


def fake_planner(path: Path, label: str, plan_read: list[int]) -> Path:
    report = json.dumps({"kind": "ci_planner_compatibility", "plan_read": plan_read})
    return _executable(path, f"""#!/usr/bin/env bash
if [[ "${{1:-}}" == compatibility ]]; then
    echo '{report}'
    exit 0
fi
echo "{label} $*"
""")


def path_without_cargo() -> list[str]:
    """PATH's directories, minus every one that holds a `cargo`."""
    return [
        entry for entry in os.environ.get("PATH", "").split(os.pathsep)
        if entry and not os.access(os.path.join(entry, "cargo"), os.X_OK)
    ]


@unittest.skipIf(os.name == "nt", "the fake binaries are shell scripts")
class LauncherTests(unittest.TestCase):
    def setUp(self) -> None:
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name).resolve()
        shutil.copy(LAUNCHER, self.root / "launcher.sh")
        (self.root / "scripts/ci").mkdir(parents=True)
        self.launcher = shutil.move(str(self.root / "launcher.sh"), self.root / "scripts/ci/ci-planner.sh")
        self.target = self.root / "target"
        self.plan = self.root / "plan.json"
        self.plan.write_text(json.dumps({"schema_version": 10, "cells": []}), encoding="utf-8")
        self.cargo_log = self.root / "cargo.log"
        self.shims = self.root / "shims"
        self.shims.mkdir()

    def cargo_shim(self, *, builds: bool) -> None:
        """A `cargo` that logs each call; with `builds`, `cargo build` leaves
        a fake release binary and `cargo metadata` names the target directory,
        and otherwise every call fails."""
        if builds:
            built = self.target / "release/ci-planner"
            metadata = json.dumps({"target_directory": str(self.target)})
            body = f"""
case "$1" in
    build) mkdir -p '{built.parent}'; cp '{self.root}/built-source' '{built}'; chmod +x '{built}' ;;
    metadata) echo '{metadata}' ;;
esac
"""
            fake_planner(self.root / "built-source", "built", [10, 11])
        else:
            body = "exit 101\n"
        _executable(self.shims / "cargo", f"#!/usr/bin/env bash\necho \"$*\" >> '{self.cargo_log}'\n{body}")

    def cargo_calls(self) -> list[str]:
        if not self.cargo_log.exists():
            return []
        return self.cargo_log.read_text(encoding="utf-8").splitlines()

    def run_launcher(self, *args: str, cargo: bool = True, planner: str = "") -> subprocess.CompletedProcess[str]:
        entries = ([str(self.shims)] if cargo else []) + path_without_cargo()
        environment = {key: value for key, value in os.environ.items()
                       if key not in ("BISCUIT_CI_PLANNER", "CARGO_TARGET_DIR")}
        environment["PATH"] = os.pathsep.join(entries)
        if planner:
            environment["BISCUIT_CI_PLANNER"] = planner
        return subprocess.run(
            ["bash", str(self.launcher), *args],
            cwd=self.root, env=environment, capture_output=True, text=True, timeout=30,
        )

    def test_carried_runs_a_compatible_prebuilt_binary_without_invoking_cargo(self) -> None:
        fake_planner(self.target / "debug/ci-planner", "debug", [10, 11])
        self.cargo_shim(builds=False)
        result = self.run_launcher("carried", "project", "--plan", str(self.plan))
        self.assertEqual(0, result.returncode, result.stderr)
        self.assertEqual(f"debug project --plan {self.plan}", result.stdout.strip())
        self.assertEqual([], self.cargo_calls())

    def test_carried_prefers_release_and_skips_a_binary_that_cannot_read_the_plan(self) -> None:
        fake_planner(self.target / "release/ci-planner", "release", [11])
        fake_planner(self.target / "debug/ci-planner", "debug", [10])
        self.cargo_shim(builds=False)
        result = self.run_launcher("carried", "apply", f"--selection={self.plan}", "--resolved-plan")
        self.assertEqual(0, result.returncode, result.stderr)
        self.assertTrue(result.stdout.startswith("debug apply"), result.stdout)
        self.assertEqual([], self.cargo_calls())

    def test_carried_with_no_compatible_binary_and_no_cargo_fails_clearly(self) -> None:
        fake_planner(self.target / "debug/ci-planner", "debug", [9])
        result = self.run_launcher("carried", "project", "--plan", str(self.plan), cargo=False)
        self.assertEqual(1, result.returncode)
        self.assertEqual("", result.stdout)
        self.assertIn("schema_version 10", result.stderr)
        self.assertIn("cargo is not on PATH", result.stderr)
        self.assertIn("BISCUIT_CI_PLANNER", result.stderr)

    def test_carried_builds_when_cargo_is_available_and_nothing_built_can_read_the_plan(self) -> None:
        self.cargo_shim(builds=True)
        result = self.run_launcher("carried", "project", "--plan", str(self.plan))
        self.assertEqual(0, result.returncode, result.stderr)
        self.assertTrue(result.stdout.startswith("built project"), result.stdout)
        self.assertIn("build --quiet --release --locked -p ci-planner-cli --bin ci-planner", self.cargo_calls())

    def test_the_override_is_honored_in_both_modes_and_never_built(self) -> None:
        override = fake_planner(self.root / "elsewhere/ci-planner", "override", [10])
        fake_planner(self.target / "release/ci-planner", "release", [10])
        self.cargo_shim(builds=False)
        carried = self.run_launcher("carried", "project", "--plan", str(self.plan), planner=str(override))
        self.assertEqual("override project --plan " + str(self.plan), carried.stdout.strip(), carried.stderr)
        calc = self.run_launcher("calc", "select", "--all", planner=str(override))
        self.assertEqual("override select --all", calc.stdout.strip(), calc.stderr)
        self.assertEqual([], self.cargo_calls())

    def test_an_override_that_cannot_read_the_plan_is_refused_rather_than_replaced(self) -> None:
        override = fake_planner(self.root / "elsewhere/ci-planner", "override", [11])
        fake_planner(self.target / "debug/ci-planner", "debug", [10])
        result = self.run_launcher("carried", "project", "--plan", str(self.plan), cargo=False, planner=str(override))
        self.assertEqual(1, result.returncode)
        self.assertIn("cannot read plan schema_version 10", result.stderr)

    def test_calc_builds_with_cargo_then_runs_the_built_binary(self) -> None:
        fake_planner(self.target / "debug/ci-planner", "debug", [10])
        self.cargo_shim(builds=True)
        result = self.run_launcher("calc", "select", "--all", "--resolved-plan")
        self.assertEqual(0, result.returncode, result.stderr)
        self.assertEqual("built select --all --resolved-plan", result.stdout.strip())
        calls = self.cargo_calls()
        self.assertEqual("build --quiet --release --locked -p ci-planner-cli --bin ci-planner", calls[0])
        self.assertTrue(any(call.startswith("metadata") for call in calls), calls)

    def test_a_planner_on_path_is_never_used(self) -> None:
        fake_planner(self.shims / "ci-planner", "global", [10])
        result = self.run_launcher("carried", "project", "--plan", str(self.plan), cargo=False)
        self.assertEqual(1, result.returncode)
        self.assertNotIn("global", result.stdout)

    def test_an_unknown_mode_is_a_usage_error(self) -> None:
        result = self.run_launcher("select", "--all")
        self.assertEqual(2, result.returncode)
        self.assertIn("usage: ci-planner.sh calc|carried", result.stderr)


class PlanGenerationTests(unittest.TestCase):
    """`plan-generation.sh`: the generation a hosted job asks its planner for."""

    SCRIPT = LAUNCHER.with_name("plan-generation.sh")

    def ask(self, writes: list[int], *wanted: str) -> subprocess.CompletedProcess[str]:
        with tempfile.TemporaryDirectory() as directory:
            planner = _executable(
                Path(directory) / "ci-planner",
                f"#!/usr/bin/env bash\n[[ \"$*\" == 'compatibility --json' ]] && echo '{json.dumps({'plan_write': writes})}'\n",
            )
            return subprocess.run(
                ["bash", str(self.SCRIPT), str(planner), *wanted], capture_output=True, text=True, timeout=30
            )

    def test_a_planner_that_writes_the_wanted_generation_is_asked_for_it(self) -> None:
        for wanted, answer in ((("14",), "14"), (("15",), "15"), ((), "14"), (("",), "14")):
            with self.subTest(wanted=wanted):
                self.assertEqual(answer, self.ask([14, 15], *wanted).stdout.strip())

    def test_an_older_planner_is_asked_for_the_generation_before(self) -> None:
        for wanted, answer in (("14", "12"), ("15", "13"), ("", "12")):
            with self.subTest(wanted=wanted):
                self.assertEqual(answer, self.ask([12, 13], wanted).stdout.strip())

    def test_an_older_activation_keeps_its_own_generation(self) -> None:
        for wanted in ("12", "13"):
            self.assertEqual(wanted, self.ask([14, 15], wanted).stdout.strip())

    def test_any_other_generation_is_refused(self) -> None:
        for wanted in ("11", "16", "x"):
            with self.subTest(wanted=wanted):
                result = self.ask([14, 15], wanted)
                self.assertEqual((2, ""), (result.returncode, result.stdout))
                self.assertIn(wanted, result.stderr)


if __name__ == "__main__":
    unittest.main()
