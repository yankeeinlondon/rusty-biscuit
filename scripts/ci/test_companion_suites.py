#!/usr/bin/env python3
"""Tests for `companion_suites.py`, the runner that executes a cell's
companion suites, and `suite_runner.py`, the wrapper that counts them."""

from __future__ import annotations

import io
import json
import os
import shlex
import subprocess
import sys
import tempfile
import unittest
import unittest.mock
from pathlib import Path

import companion_suites
import suite_runner

ROOT = Path(__file__).resolve().parents[2]


class CompanionRunnerTests(unittest.TestCase):
    """`companion_suites.py` runs each declared suite once and records it."""

    COUNTS = {"total": 3, "passed": 2, "failed": 0, "skipped": 1, "errored": 0}

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name)
        self.out = self.root / "companions.json"

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def fake_suite(self, name: str, *, counts: bool, exit_code: int) -> str:
        """A suite command that behaves like a real one, on any OS."""
        script = self.root / f"{name}.py"
        body = "import sys\n"
        if counts:
            body += (
                "import json\n"
                f"json.dump({self.COUNTS!r}, open(sys.argv[1], 'w'))\n"
            )
        body += f"sys.exit({exit_code})\n"
        script.write_text(body, encoding="utf-8")
        return f'"{sys.executable}" "{script}"'

    def registry(self, **entries: dict[str, object]) -> dict[str, dict[str, object]]:
        return entries

    def run_suites(
        self, registry: dict[str, dict[str, object]], names: list[str], gate: str = "L1"
    ) -> tuple[int, dict[str, dict[str, object]]]:
        with unittest.mock.patch.object(
            companion_suites, "load_registry", return_value=registry
        ):
            code = companion_suites.main(
                [
                    "--suites",
                    json.dumps(names),
                    "--environment",
                    "ubuntu-latest",
                    "--gate",
                    gate,
                    "--out",
                    str(self.out),
                    "--root",
                    str(self.root),
                ]
            )
        if not self.out.is_file():
            return code, {}
        return code, json.loads(self.out.read_text(encoding="utf-8"))

    def companion(self, **overrides: object) -> dict[str, object]:
        entry: dict[str, object] = {
            "owner": "owner",
            "kind": "companion",
            "environment": "ubuntu-latest",
            "counts": "json",
            "counts_args": "{out}",
        }
        entry.update(overrides)
        return entry

    def test_each_declared_suite_records_its_own_outcome_and_counts(self) -> None:
        registry = self.registry(
            first=self.companion(recipe=self.fake_suite("first", counts=True, exit_code=0)),
            second=self.companion(recipe=self.fake_suite("second", counts=True, exit_code=0)),
        )
        code, results = self.run_suites(registry, ["first", "second"])
        self.assertEqual(0, code)
        self.assertEqual(["first", "second"], sorted(results))
        for name in ("first", "second"):
            with self.subTest(suite=name):
                self.assertEqual("success", results[name]["outcome"])
                self.assertEqual(self.COUNTS, results[name]["counts"])
                self.assertGreaterEqual(results[name]["duration_s"], 0)

    def test_a_recipes_relative_cd_ignores_the_callers_cdpath(self) -> None:
        # Regression: pushed from a worktree, by a shell whose `CDPATH` named the
        # main checkout, `cd tools/test-toolkit && just archive-path-guard` ran
        # in the main checkout and failed with "justfile does not contain
        # recipe". `--root` decides where a recipe runs; `CDPATH` must not.
        (self.root / "area").mkdir()
        decoy = self.root / "elsewhere"
        (decoy / "area").mkdir(parents=True)
        marker = self.root / "ran-in.txt"
        script = self.root / "where.py"
        script.write_text(
            "import json, os, sys\n"
            f"open({str(marker)!r}, 'w', encoding='utf-8').write(os.getcwd())\n"
            f"json.dump({self.COUNTS!r}, open(sys.argv[1], 'w'))\n",
            encoding="utf-8",
        )
        registry = self.registry(
            guarded=self.companion(recipe=f'cd area && "{sys.executable}" "{script}"')
        )
        with unittest.mock.patch.dict(os.environ, {"CDPATH": str(decoy)}):
            code, results = self.run_suites(registry, ["guarded"])
        self.assertEqual(0, code)
        self.assertEqual("success", results["guarded"]["outcome"])
        self.assertEqual(
            (self.root / "area").resolve(),
            Path(marker.read_text(encoding="utf-8")).resolve(),
        )

    def test_one_suites_failure_does_not_stop_or_cover_the_others(self) -> None:
        registry = self.registry(
            broken=self.companion(recipe=self.fake_suite("broken", counts=True, exit_code=1)),
            healthy=self.companion(recipe=self.fake_suite("healthy", counts=True, exit_code=0)),
        )
        code, results = self.run_suites(registry, ["broken", "healthy"])
        self.assertEqual(1, code, "a failed companion fails the step")
        self.assertEqual("failure", results["broken"]["outcome"])
        self.assertEqual(
            "success",
            results["healthy"]["outcome"],
            "the runner must not stop at the first failure; the other suite's "
            "evidence is exactly what a reviewer needs",
        )

    def test_an_unmeasured_suite_records_a_reason_and_never_a_zero(self) -> None:
        registry = self.registry(
            silent=self.companion(recipe=self.fake_suite("silent", counts=False, exit_code=0)),
            gate=self.companion(
                recipe=self.fake_suite("gate", counts=False, exit_code=0),
                counts=None,
                counts_args=None,
                counts_reason="typecheck gate reports no test counts",
            ),
        )
        _, results = self.run_suites(registry, ["silent", "gate"])
        for name in ("silent", "gate"):
            with self.subTest(suite=name):
                self.assertNotIn(
                    "counts",
                    results[name],
                    "an absent measurement is absent, not a zero that reads as "
                    "a suite which ran and found nothing",
                )
                self.assertTrue(results[name]["reason"])
        self.assertEqual(
            "typecheck gate reports no test counts", results["gate"]["reason"]
        )

    def test_a_suite_the_cell_does_not_host_is_not_run(self) -> None:
        registry = self.registry(
            elsewhere=self.companion(
                recipe=self.fake_suite("elsewhere", counts=True, exit_code=1),
                environment="macos-latest",
            ),
        )
        code, results = self.run_suites(registry, ["elsewhere"])
        self.assertEqual(0, code)
        self.assertEqual({}, results)

    def test_the_lint_gate_runs_only_the_suites_with_a_lint_recipe(self) -> None:
        registry = self.registry(
            both=self.companion(
                recipe=self.fake_suite("both-test", counts=True, exit_code=1),
                lint_recipe=self.fake_suite("both-lint", counts=False, exit_code=0),
            ),
            test_only=self.companion(
                recipe=self.fake_suite("test-only", counts=True, exit_code=1)
            ),
        )
        code, results = self.run_suites(registry, ["both", "test_only"], gate="lint")
        self.assertEqual(0, code, "the test halves must not run in the lint job")
        self.assertEqual(["both"], sorted(results))
        self.assertEqual("success", results["both"]["outcome"])

    def test_an_unregistered_suite_name_is_a_runner_error(self) -> None:
        code, _ = self.run_suites(self.registry(), ["no-such-suite"])
        self.assertEqual(
            2, code, "an unregistered name is a mis-wired producer, not a test failure"
        )

    def write_plan(self, records: list[dict[str, object]]) -> Path:
        """A plan whose one `alpha` L1 cell carries `records` as its companions."""
        plan = self.root / "plan.json"
        cell = {"package": "alpha", "environment": "ubuntu-latest", "gate": "L1", "companions": records}
        plan.write_text(json.dumps({"cells": [cell]}), encoding="utf-8")
        return plan

    def run_carried(self, plan: Path, names: list[str]) -> tuple[int, dict[str, dict[str, object]]]:
        registry = {name: self.companion(recipe="unused") for name in names}
        with unittest.mock.patch.object(companion_suites, "load_registry", return_value=registry):
            code = companion_suites.main(
                [
                    "--suites", json.dumps(names),
                    "--environment", "ubuntu-latest",
                    "--gate", "L1",
                    "--out", str(self.out),
                    "--root", str(self.root),
                    "--plan", str(plan),
                    "--package", "alpha",
                ]
            )
        if not self.out.is_file():
            return code, {}
        return code, json.loads(self.out.read_text(encoding="utf-8"))

    def test_a_plan_runs_the_records_its_cell_carries_not_the_registrys(self) -> None:
        # The registry's recipe for `carried` would fail; the plan's record is
        # the one that runs, because the plan is what CI scheduled.
        record = {
            "name": "carried",
            "recipe": self.fake_suite("carried", counts=True, exit_code=0),
            "environment": "ubuntu-latest",
            "counts": "json",
            "counts_args": "{out}",
        }
        code, results = self.run_carried(self.write_plan([record]), ["carried"])
        self.assertEqual(0, code)
        self.assertEqual("success", results["carried"]["outcome"])
        self.assertEqual(self.COUNTS, results["carried"]["counts"])

    def test_a_suite_the_plan_does_not_attach_is_a_runner_error(self) -> None:
        code, results = self.run_carried(self.write_plan([]), ["absent"])
        self.assertEqual(2, code, "running an unscheduled record would prove nothing")
        self.assertEqual({}, results)

    def test_the_registry_is_the_rust_planners_frozen_table(self) -> None:
        self.assertEqual(
            ROOT / "ci-planner" / "lib" / "src" / "tables" / "suite_registry.json",
            companion_suites.REGISTRY_PATH,
        )
        registry = companion_suites.load_registry()
        self.assertIn("test_companion_suites.py", registry)
        self.assertEqual("companion", registry["test_companion_suites.py"]["kind"])

    def test_a_shipped_suite_runs_and_reports_its_real_counts(self) -> None:
        # End to end through the shipped artifact and its normal invocation
        # path: the registry's own recipe for a real suite, run as CI runs it.
        entry = companion_suites.load_registry()["test_runner_loss.py"]
        counts_out = self.root / "counts.json"
        # POSIX `shlex` treats a Windows path's backslashes as escapes, so the
        # path is spelled with forward slashes, which Windows also accepts.
        command = shlex.split(entry["recipe"]) + shlex.split(
            entry["counts_args"].replace(
                companion_suites.COUNTS_OUT_PLACEHOLDER, counts_out.as_posix()
            )
        )
        # The recipe's own interpreter spelling, resolved to the one running
        # this suite: `python3` is not on PATH under every Windows shell, and
        # the subject here is the wrapper, not the launcher.
        self.assertEqual("python3", command[0])
        command[0] = sys.executable
        completed = subprocess.run(command, cwd=ROOT, capture_output=True, text=True)
        self.assertEqual(0, completed.returncode, completed.stderr)
        counts = json.loads(counts_out.read_text(encoding="utf-8"))
        self.assertGreater(counts["total"], 0)
        self.assertEqual(counts["total"], counts["passed"] + counts["skipped"])
        self.assertEqual(0, counts["failed"])
        self.assertIn("duration_s", counts)

    def test_the_wrapper_reports_a_failing_suite_as_failed(self) -> None:
        wrapper = ROOT / "scripts" / "ci" / "suite_runner.py"
        self.assertTrue(wrapper.is_file(), "the wrapper under test must exist")
        script = self.root / "failing_suite.py"
        script.write_text(
            "import unittest\n"
            "class T(unittest.TestCase):\n"
            "    def test_fails(self):\n"
            "        self.fail('deliberate')\n"
            "    def test_passes(self):\n"
            "        pass\n",
            encoding="utf-8",
        )
        counts_out = self.root / "counts.json"
        completed = subprocess.run(
            [
                sys.executable,
                str(wrapper),
                "failing_suite",
                "--counts-out",
                str(counts_out),
            ],
            cwd=self.root,
            capture_output=True,
            text=True,
            env={**os.environ, "PYTHONPATH": str(self.root)},
        )
        self.assertEqual(1, completed.returncode, completed.stderr)
        counts = json.loads(counts_out.read_text(encoding="utf-8"))
        self.assertEqual(2, counts["total"])
        self.assertEqual(1, counts["failed"])
        self.assertEqual(1, counts["passed"])

    def test_every_test_is_timed_and_those_at_the_threshold_are_slow(self) -> None:
        class Sample(unittest.TestCase):
            def test_fails(self) -> None:
                self.fail("deliberate")

            def test_passes(self) -> None:
                pass

        result = suite_runner.TimedResult(io.StringIO(), True, 0)
        unittest.TestLoader().loadTestsFromTestCase(Sample).run(result)
        self.assertEqual(
            {"test_fails", "test_passes"},
            {name.rsplit(".", 1)[-1] for name in result.durations},
        )
        threshold = suite_runner.SLOW_SECONDS
        self.assertEqual(
            [("b", threshold + 2), ("a", threshold), ("c", threshold)],
            suite_runner.slow_tests(
                {"a": threshold, "b": threshold + 2, "c": threshold, "d": threshold - 0.001}
            ),
        )

    def test_the_slow_threshold_is_nextests_slow_period(self) -> None:
        import tomllib

        config = tomllib.loads((ROOT / ".config" / "nextest.toml").read_text(encoding="utf-8"))
        period = config["profile"]["default"]["slow-timeout"]["period"]
        self.assertEqual(f"{suite_runner.SLOW_SECONDS:g}s", period)


if __name__ == "__main__":
    unittest.main()
