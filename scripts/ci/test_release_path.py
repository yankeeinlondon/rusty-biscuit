#!/usr/bin/env python3
"""Release readiness planning follows canonical main's activation.

The release path's other cases run in `tools/test-toolkit`'s driver; these
cover only which resolved-plan generation the trusted planner is handed, and
that a decision withholding (or unable to establish) credit refuses.
"""
from __future__ import annotations

import json
import subprocess
import tempfile
import unittest
import unittest.mock
from pathlib import Path

import release_path as rp


def decision(state: str) -> dict:
    active = state == "active"
    return {"state": state, "reason": {"active": "enabled", "refused": "runtime-not-capable"}.get(state, "pin-absent"),
            "detail": "fixture", "authority": "r2", "plan_generation": 9 if active else 8,
            "proof_writes": "attempt-proof" if active else "legacy", "envelope_version": 2 if active else 1,
            "credit": state != "refused", "writes": state != "refused"}


class Recorder(rp.Runner):
    """Answers every command with `answer` (or raises it) and records argv."""

    def __init__(self, answer) -> None:
        self.answer, self.calls = answer, []

    def run(self, argv, *, cwd, env=None):
        self.calls.append(list(argv))
        if isinstance(self.answer, BaseException):
            raise self.answer
        code, stdout = self.answer
        return subprocess.CompletedProcess(argv, code, stdout, "")


class PlanGenerationTests(unittest.TestCase):
    def generation(self, answer) -> tuple[int, list]:
        runner = Recorder(answer)
        client = rp.EvidenceClientRunner(runner, "evidence-client", repo=Path("."), env={})
        return client.plan_generation(), runner.calls

    def test_only_an_active_decision_selects_generation_9(self) -> None:
        for state, expected in (("active", 9), ("legacy", 8)):
            with self.subTest(state):
                generation, calls = self.generation((0, json.dumps(decision(state))))
                self.assertEqual(expected, generation)
                self.assertEqual([["evidence-client", "activation"]], calls, "main is read live, once")

    def test_a_refused_decision_refuses_the_release(self) -> None:
        with self.assertRaises(rp.ReleasePathError) as raised:
            self.generation((0, json.dumps(decision("refused"))))
        self.assertIn("withholds evidence credit", str(raised.exception))

    def test_a_client_that_cannot_decide_refuses_the_release(self) -> None:
        for answer in ((2, ""), (0, "not json"), (0, "[]"), (0, json.dumps({**decision("legacy"), "credit": 1})),
                       FileNotFoundError("evidence-client")):
            with self.subTest(answer=repr(answer)):
                with self.assertRaises(rp.ReleasePathError) as raised:
                    self.generation(answer)
                self.assertIn("cannot be established", str(raised.exception))


class TrustedPlannerTests(unittest.TestCase):
    def planned(self, **kwargs) -> list[str]:
        runner = Recorder((0, "{}"))
        rp._run_planner(runner, Path("/source"), Path("/checkout"), "--head", "a" * 40, **kwargs)
        (argv,) = runner.calls
        return argv

    def test_the_default_generation_passes_no_flag(self) -> None:
        self.assertNotIn("--plan-generation", self.planned())
        self.assertNotIn("--plan-generation", self.planned(generation=8))

    def test_an_activated_generation_is_handed_to_the_planner(self) -> None:
        argv = self.planned(generation=9)
        self.assertEqual("9", argv[argv.index("--plan-generation") + 1])

    def test_readiness_planning_uses_the_admissions_generation(self) -> None:
        with tempfile.TemporaryDirectory() as work, \
                unittest.mock.patch.object(rp, "_git"), \
                unittest.mock.patch.object(rp, "_run_planner") as planner:
            rp._ready_plan(rp.Runner(), Path(work), Path(work), "a" * 40, 9)
            rp._ready_plan(rp.Runner(), Path(work), Path(work), "a" * 40)
        self.assertEqual([9, 8], [call.kwargs["generation"] for call in planner.call_args_list])


if __name__ == "__main__":
    unittest.main()
