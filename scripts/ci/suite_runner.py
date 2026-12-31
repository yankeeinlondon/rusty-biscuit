#!/usr/bin/env python3
"""Run one Python contract suite and record machine-readable counts.

Every suite in `scripts/ci/` ends with `unittest.main(verbosity=2)` and reports
its result as prose on stderr (`Ran 130 tests in 11.503s` / `OK`). That prose is
a drift surface: a wording change in the standard library silently turns a
measured suite into an unmeasured one. This runner loads the same module and
runs it under its own `TestResult`, so the counts come from the objects unittest
already built rather than from re-reading its output (S3).

It also times every test and, after the run, repeats on stderr each one that
reached `SLOW_SECONDS`, slowest first, the way Nextest's final summary repeats
its SLOW tests. A slow test does not fail the suite.

Running a suite directly still works and is unchanged; it simply reports no
counts and no slow tests. This wrapper is what CI runs, and what the suite registry names as the
canonical recipe, so the command in the registry is the command a developer can
reproduce.

## Examples

```bash
python3 scripts/ci/suite_runner.py test_schema.py
python3 scripts/ci/suite_runner.py test_schema.py --counts-out /tmp/counts.json
```
"""

from __future__ import annotations

import argparse
import importlib
import json
import subprocess
import sys
import time
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))


# Nextest's `[profile.default] slow-timeout.period` in `.config/nextest.toml`,
# so a Python contract suite and a Rust suite mark the same tests SLOW.
SLOW_SECONDS = 5.0

# The macOS process-start probe nextest runs as its `exec-preflight` setup
# script. A suite started while fresh executables wait on a backlogged
# code-signing check reports host waits as slow or erroring tests.
PREFLIGHT = HERE.parent / "exec-preflight.sh"


def exec_preflight() -> bool:
    """False when the probe refuses the run; on any other host, or in a
    checkout without the probe, there is nothing to check. The probe reports
    a slow start on stderr itself."""
    if sys.platform != "darwin" or not PREFLIGHT.is_file():
        return True
    return subprocess.run(["bash", str(PREFLIGHT)], check=False).returncode == 0


class TimedResult(unittest.TextTestResult):
    """A text result that also records each test's elapsed seconds, setup and
    teardown included."""

    def __init__(self, *args, **kwargs) -> None:
        super().__init__(*args, **kwargs)
        self.durations: dict[str, float] = {}
        self._started: dict[str, float] = {}

    def startTest(self, test: unittest.TestCase) -> None:
        self._started[test.id()] = time.monotonic()
        super().startTest(test)

    def stopTest(self, test: unittest.TestCase) -> None:
        super().stopTest(test)
        started = self._started.pop(test.id(), None)
        if started is not None:
            self.durations[test.id()] = time.monotonic() - started


def slow_tests(durations: dict[str, float]) -> list[tuple[str, float]]:
    """Tests at or above `SLOW_SECONDS`, slowest first."""
    slow = [(name, seconds) for name, seconds in durations.items() if seconds >= SLOW_SECONDS]
    return sorted(slow, key=lambda item: (-item[1], item[0]))


def counts_of(result: unittest.TestResult) -> dict[str, int]:
    """The five-field count document `schema.COUNT_FIELDS` names.

    `testsRun` includes skipped tests, so `passed` is what is left after every
    non-passing outcome is removed — an unexpected success included, because a
    test that was expected to fail and did not is not a pass.
    """
    failed = len(result.failures)
    errored = len(result.errors)
    skipped = len(result.skipped)
    unexpected = len(result.unexpectedSuccesses)
    return {
        "total": result.testsRun,
        "passed": max(result.testsRun - failed - errored - skipped - unexpected, 0),
        "failed": failed + unexpected,
        "skipped": skipped,
        "errored": errored,
    }


def run_suite(module_name: str) -> tuple[unittest.TestResult, float]:
    """Load `module_name` from this directory and run every test it defines."""
    module = importlib.import_module(module_name)
    tests = unittest.TestLoader().loadTestsFromModule(module)
    runner = unittest.TextTestRunner(verbosity=2, resultclass=TimedResult)
    started = time.monotonic()
    result = runner.run(tests)
    return result, time.monotonic() - started


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "suite",
        help="suite module in scripts/ci/, with or without its .py suffix",
    )
    parser.add_argument(
        "--counts-out",
        type=Path,
        help="write the counts document here; omitted, the suite reports counts nowhere",
    )
    args = parser.parse_args(argv)

    module_name = args.suite.removesuffix(".py")
    if not exec_preflight():
        print(f"suite_runner: {module_name} was not started", file=sys.stderr)
        return 1
    result, duration = run_suite(module_name)

    slow = slow_tests(result.durations)
    if slow:
        print(
            f"{len(slow)} test(s) reached the {SLOW_SECONDS:g}s slow threshold:",
            file=sys.stderr,
        )
        for name, seconds in slow:
            print(f"        SLOW [{seconds:>8.3f}s] {name}", file=sys.stderr)

    if args.counts_out is not None:
        document = {**counts_of(result), "duration_s": round(duration, 3)}
        args.counts_out.parent.mkdir(parents=True, exist_ok=True)
        args.counts_out.write_text(
            json.dumps(document, indent=2) + "\n", encoding="utf-8"
        )

    return 0 if result.wasSuccessful() else 1


if __name__ == "__main__":
    raise SystemExit(main())
