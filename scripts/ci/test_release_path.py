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
import schema

DEFAULT, REPORTING = schema.RESOLVED_PLAN_SCHEMA_VERSION, schema.REPORTING_PLAN_SCHEMA_VERSION


def decision(state: str) -> dict:
    active = state == "active"
    return {"state": state, "reason": {"active": "enabled", "refused": "runtime-not-capable"}.get(state, "pin-absent"),
            "detail": "fixture", "authority": "r2", "plan_generation": REPORTING if active else DEFAULT,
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

    def test_only_an_active_decision_selects_the_reporting_generation(self) -> None:
        for state, expected in (("active", REPORTING), ("legacy", DEFAULT)):
            with self.subTest(state):
                generation, calls = self.generation((0, json.dumps(decision(state))))
                self.assertEqual(expected, generation)
                self.assertEqual([["evidence-client", "activation"]], calls, "main is read live, once")

    def test_an_active_decision_naming_a_retired_generation_keeps_the_default(self) -> None:
        # 9 was the reporting generation before the guard scope left the plan;
        # the planner no longer writes it, so it is never handed through.
        for retired in (9, 8, "11", True):
            with self.subTest(retired=retired):
                answer = (0, json.dumps({**decision("active"), "plan_generation": retired}))
                self.assertEqual(DEFAULT, self.generation(answer)[0])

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
        self.assertNotIn("--plan-generation", self.planned(generation=DEFAULT))

    def test_an_activated_generation_is_handed_to_the_planner(self) -> None:
        argv = self.planned(generation=REPORTING)
        self.assertEqual(str(REPORTING), argv[argv.index("--plan-generation") + 1])

    def test_readiness_planning_uses_the_admissions_generation(self) -> None:
        with tempfile.TemporaryDirectory() as work, \
                unittest.mock.patch.object(rp, "_git"), \
                unittest.mock.patch.object(rp, "_run_planner") as planner:
            rp._ready_plan(rp.Runner(), Path(work), Path(work), "a" * 40, REPORTING)
            rp._ready_plan(rp.Runner(), Path(work), Path(work), "a" * 40)
        self.assertEqual([REPORTING, None], [call.kwargs["generation"] for call in planner.call_args_list])


class ReleaseRosterTests(unittest.TestCase):
    """The shipped `release-plz.toml` opts in exactly `APPROVED_RELEASE_SET`,
    which now names the CI planner beside the evidence client. The rest of
    the loader's cases run in `tools/test-toolkit`'s driver."""

    SHIPPED = (Path(__file__).resolve().parents[2] / "release-plz.toml").read_text(encoding="utf-8")
    PLANNER_OPT_IN = 'name = "ci-planner-cli"\nrelease = true'

    def test_the_shipped_configuration_enables_the_four_package_allowlist(self) -> None:
        config = rp.load_release_config(self.SHIPPED)
        self.assertEqual(config.enabled, rp.APPROVED_RELEASE_SET)
        self.assertEqual(rp.APPROVED_RELEASE_SET,
                         {"git-wt-cli", "sniff-detection-cli", "evidence-client-cli", "ci-planner-cli"})

    def test_a_configuration_without_the_planner_opt_in_is_refused(self) -> None:
        self.assertIn(self.PLANNER_OPT_IN, self.SHIPPED)
        narrowed = self.SHIPPED.replace(self.PLANNER_OPT_IN, 'name = "ci-planner-cli"\nrelease = false')
        with self.assertRaises(rp.ReleasePathError) as raised:
            rp.load_release_config(narrowed)
        self.assertIn("release-eligible packages must be exactly", str(raised.exception))
        self.assertIn("'ci-planner-cli'", str(raised.exception))


if __name__ == "__main__":
    unittest.main()
