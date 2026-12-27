#!/usr/bin/env python3
"""`just ci-seed`: pinning, reuse, per-leg outcomes, interruption, and resume.

The rigs and the planner are stubbed: a leg is a function that returns an exit
code and may publish proof, and proof is a set the verifier stub reads. The
real producer and verifier behind them are covered by `test_cross_check.py`
and `test_evidence_reuse.py`.
"""
from __future__ import annotations

import io
import json
import os
import subprocess
import tempfile
import unittest
import unittest.mock
from pathlib import Path

import schema
import seed
from seed import Pass, SeedError

DEFAULT, REPORTING = schema.RESOLVED_PLAN_SCHEMA_VERSION, schema.REPORTING_PLAN_SCHEMA_VERSION


def plan_of(*cells: tuple[str, str, str, str]) -> dict:
    return {"cells": [
        {"package": package, "environment": environment, "gate": gate, "state": state}
        for package, environment, gate, state in cells
    ]}


PLAN = plan_of(
    ("alpha", "windows-latest", "L1", "pending"),
    ("alpha", "wsl2-ubuntu", "L1", "pending"),
    ("alpha", "windows-latest", "L2", "accepted-gap"),
    ("beta", "windows-latest", "L1", "pending"),
    ("beta", "wsl2-ubuntu", "L1", "pending"),
    ("gamma", "ubuntu-latest", "L1", "pending"),
)
HOSTS = {"windows": "build-win", "wsl": "build-wsl"}


def decision(authority: str, state: str = "legacy") -> dict:
    """An `evidence_client.activation` decision of `state` under `authority`."""
    active, refused = state == "active", state == "refused"
    reason = {"active": "enabled", "refused": "runtime-not-capable"}.get(state, f"authority-{authority}")
    return {"state": state, "reason": reason, "detail": f"fixture {state} decision", "authority": authority,
            "plan_generation": REPORTING if active else DEFAULT, "proof_writes": "attempt-proof" if active else "legacy",
            "envelope_version": 2 if active else 1, "credit": not refused, "writes": not refused}


class PlanSelectionTests(unittest.TestCase):
    def test_seeding_selects_windows_and_wsl2_explicitly_rather_than_by_event(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "plan.json"
            path.write_text(json.dumps(PLAN), encoding="utf-8")
            with unittest.mock.patch.object(seed.subprocess, "run") as planner:
                self.assertEqual(PLAN, seed.resolve_plan(path))
            args = planner.call_args.args[0]
            self.assertEqual(["bash", str(seed.PLANNER_LAUNCHER), "calc", "select"], args[:4])
            self.assertEqual(
                ["windows-latest", "wsl2-ubuntu"],
                [args[index + 1] for index, flag in enumerate(args) if flag == "--environment"],
            )
            self.assertIn("--all", args)
            self.assertIn("--resolved-plan", args)
            self.assertFalse({"--event", "--proven-event", "--all-environments"} & set(args))
            self.assertNotIn("--plan-generation", args, "the default generation passes no flag")

    def test_os_and_package_filters_narrow_the_pass_after_both_environments_are_planned(self) -> None:
        calls: list = []

        def planner(args, **_kwargs):
            calls.append(args)
            Path(args[args.index("--plan-out") + 1]).write_text(json.dumps(PLAN), encoding="utf-8")

        built: list = []
        real_pass = seed.Pass
        patches = [
            unittest.mock.patch.object(seed, "pin_revision", return_value=("c" * 40, "d" * 40)),
            unittest.mock.patch.object(seed, "fetch_notes", return_value=[]),
            unittest.mock.patch.object(seed.subprocess, "run", side_effect=planner),
            unittest.mock.patch.object(seed, "Pass", side_effect=lambda *a, **k: built.append(real_pass(*a, **k)) or built[-1]),
            unittest.mock.patch.object(seed.evidence_client, "activation", return_value=decision("notes")),
            unittest.mock.patch.object(seed.local_evidence, "verify_cells", return_value=([], [])),
        ]
        for patch in patches:
            patch.start()
            self.addCleanup(patch.stop)
        with unittest.mock.patch("sys.stdout", io.StringIO()), unittest.mock.patch("sys.stderr", io.StringIO()):
            code = seed.main(["--plan", "--os", "wsl", "--package", "beta"])
        self.assertEqual(0, code)
        self.assertEqual(1, len(calls))
        self.assertEqual(
            ["windows-latest", "wsl2-ubuntu"],
            [calls[0][index + 1] for index, flag in enumerate(calls[0]) if flag == "--environment"],
        )
        self.assertEqual(["beta/wsl2-ubuntu/L1"], [cell.key for cell in built[0].cells])

    @unittest.skipIf(os.name == "nt", "the fake planner is a shell script")
    def test_the_plan_is_resolved_through_the_launcher_by_the_planner_it_names(self) -> None:
        """No mock: the launcher runs the `BISCUIT_CI_PLANNER` binary it is
        handed, here a fake that records its argv and writes the plan."""
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            argv, path = root / "argv.json", root / "plan.json"
            fake = root / "ci-planner"
            fake.write_text(
                "#!/usr/bin/env python3\n"
                "import json, sys\n"
                f"json.dump(sys.argv[1:], open({str(argv)!r}, 'w'))\n"
                "out = sys.argv[sys.argv.index('--plan-out') + 1]\n"
                f"open(out, 'w').write({json.dumps(json.dumps(PLAN))})\n",
                encoding="utf-8",
            )
            fake.chmod(0o755)
            with unittest.mock.patch.dict(os.environ, {"BISCUIT_CI_PLANNER": str(fake)}):
                self.assertEqual(PLAN, seed.resolve_plan(path, generation=REPORTING))
            self.assertEqual(
                ["select", "--all", "--environment", "windows-latest", "--environment", "wsl2-ubuntu",
                 "--resolved-plan", "--plan-generation", str(REPORTING), "--plan-out", str(path)],
                json.loads(argv.read_text(encoding="utf-8")),
            )

    def test_an_activated_generation_is_handed_to_the_planner(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "plan.json"
            path.write_text(json.dumps(PLAN), encoding="utf-8")
            with unittest.mock.patch.object(seed.subprocess, "run") as planner:
                seed.resolve_plan(path, generation=REPORTING)
            args = planner.call_args.args[0]
            self.assertEqual(str(REPORTING), args[args.index("--plan-generation") + 1])


class Rigs:
    """Stub legs and proof: `outcomes[(package, os)]` is the exit code, and a
    leg listed in `publishes` proves its cells."""

    def __init__(self, outcomes: dict | None = None, publishes: set | None = None,
                 proved: set | None = None) -> None:
        self.outcomes = outcomes or {}
        self.publishes = publishes if publishes is not None else {
            ("alpha", "windows"), ("alpha", "wsl"), ("beta", "windows"), ("beta", "wsl")}
        self.proved: set[tuple[str, str, str]] = set(proved or ())
        self.calls: list[tuple[str, str]] = []

    def verify(self, _plan: Path, _commit: str) -> set[tuple[str, str, str]]:
        return set(self.proved)

    def leg(self, package: str, os_name: str, log: Path) -> int:
        self.calls.append((package, os_name))
        log.write_text("leg output\n", encoding="utf-8")
        if (package, os_name) in self.publishes:
            self.proved.add((package, seed.SEED_ENVIRONMENTS[os_name], "L1"))
        return self.outcomes.get((package, os_name), 0)


class SeedRunTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temporary = tempfile.TemporaryDirectory()
        self.directory = Path(self.temporary.name)
        self.state_path = self.directory / "state.json"

    def tearDown(self) -> None:
        self.temporary.cleanup()

    def seed(self, rigs: Rigs, oses=("windows", "wsl"), packages=None) -> Pass:
        result = Pass(self.directory / "plan.json", PLAN, "c" * 40, list(oses), packages, rigs.verify)
        result.refresh()
        return result

    def run_seed(self, rigs: Rigs, hosts=HOSTS, **kwargs) -> Pass:
        result = self.seed(rigs, **kwargs)
        seed.run(result, hosts, self.state_path, {"schema_version": 1}, rigs.leg)
        return result

    @staticmethod
    def statuses(result: Pass) -> dict[str, str]:
        return {cell.key: cell.status for cell in result.cells}

    def test_only_the_scheduled_rig_environments_are_requested(self) -> None:
        keys = [cell.key for cell in self.seed(Rigs()).cells]
        self.assertNotIn("gamma/ubuntu-latest/L1", keys)
        self.assertEqual(5, len(keys))
        self.assertEqual(
            ["alpha/windows-latest/L1", "alpha/windows-latest/L2", "beta/windows-latest/L1"],
            [cell.key for cell in self.seed(Rigs(), oses=("windows",)).cells],
        )

    def test_a_full_pass_proves_every_cell_and_leaves_gaps_alone(self) -> None:
        rigs = Rigs()
        result = self.run_seed(rigs)
        self.assertEqual(
            [("alpha", "windows"), ("alpha", "wsl"), ("beta", "windows"), ("beta", "wsl")],
            rigs.calls,
        )
        self.assertEqual("gap", self.statuses(result)["alpha/windows-latest/L2"])
        self.assertEqual([], result.unproved())

    def test_already_proved_cells_are_reused_and_never_run(self) -> None:
        rigs = Rigs(proved={("alpha", "windows-latest", "L1"), ("beta", "wsl2-ubuntu", "L1")})
        result = self.run_seed(rigs)
        self.assertEqual([("alpha", "wsl"), ("beta", "windows")], rigs.calls)
        self.assertEqual("reused", self.statuses(result)["alpha/windows-latest/L1"])
        self.assertEqual("proved", self.statuses(result)["alpha/wsl2-ubuntu/L1"])

    def test_each_leg_outcome_is_reported_apart(self) -> None:
        rigs = Rigs(
            outcomes={("alpha", "windows"): 75, ("alpha", "wsl"): 255,
                      ("beta", "windows"): 1, ("beta", "wsl"): 0},
            publishes=set(),
        )
        statuses = self.statuses(self.run_seed(rigs))
        self.assertEqual("busy", statuses["alpha/windows-latest/L1"])
        self.assertEqual("unreachable", statuses["alpha/wsl2-ubuntu/L1"])
        self.assertEqual("failed", statuses["beta/windows-latest/L1"])
        # A passing run that published nothing proves nothing.
        self.assertEqual("unproved", statuses["beta/wsl2-ubuntu/L1"])

    def test_a_missing_rig_is_explicit_and_runs_nothing_there(self) -> None:
        rigs = Rigs()
        result = self.run_seed(rigs, hosts={"windows": "build-win", "wsl": None})
        self.assertEqual([("alpha", "windows"), ("beta", "windows")], rigs.calls)
        self.assertEqual("no-host", self.statuses(result)["alpha/wsl2-ubuntu/L1"])
        self.assertEqual(2, len(result.unproved()))

    def test_proof_published_before_an_interruption_survives_it_and_resume_runs_the_rest(self) -> None:
        rigs = Rigs()

        def interrupted(package: str, os_name: str, log: Path) -> int:
            if (package, os_name) == ("beta", "windows"):
                raise KeyboardInterrupt
            return rigs.leg(package, os_name, log)

        with self.assertRaises(KeyboardInterrupt):
            seed.run(self.seed(rigs), HOSTS, self.state_path, {"schema_version": 1}, interrupted)
        written = json.loads(self.state_path.read_text(encoding="utf-8"))
        self.assertEqual({"alpha/windows", "alpha/wsl"}, set(written["attempts"]))

        rigs.calls.clear()
        resumed = self.run_seed(rigs)
        self.assertEqual([("beta", "windows"), ("beta", "wsl")], rigs.calls)
        self.assertEqual("reused", self.statuses(resumed)["alpha/windows-latest/L1"])
        self.assertEqual([], resumed.unproved())

    def test_a_retry_after_a_failure_runs_only_the_failed_leg(self) -> None:
        rigs = Rigs(outcomes={("beta", "wsl"): 1}, publishes={
            ("alpha", "windows"), ("alpha", "wsl"), ("beta", "windows")})
        self.run_seed(rigs)
        rigs.calls.clear()
        rigs.outcomes.clear()
        rigs.publishes.add(("beta", "wsl"))
        self.assertEqual([], self.run_seed(rigs).unproved())
        self.assertEqual([("beta", "wsl")], rigs.calls)

    def test_attempts_accumulate_across_passes(self) -> None:
        rigs = Rigs(outcomes={("alpha", "windows"): 75}, publishes=set())
        state = {"schema_version": 1}
        seed.run(self.seed(rigs), HOSTS, self.state_path, state, rigs.leg)
        seed.run(self.seed(rigs), HOSTS, self.state_path, state, rigs.leg)
        attempts = json.loads(self.state_path.read_text(encoding="utf-8"))["attempts"]
        self.assertEqual([75, 75], [entry["exit_code"] for entry in attempts["alpha/windows"]])
        self.assertTrue(attempts["alpha/windows"][1]["log"].endswith("alpha-windows-2.log"))

    def test_a_package_filter_limits_the_pass(self) -> None:
        rigs = Rigs()
        self.run_seed(rigs, packages={"beta"})
        self.assertEqual([("beta", "windows"), ("beta", "wsl")], rigs.calls)

    def test_a_pending_higher_tier_is_reported_unsupported_and_never_run_as_level_1(self) -> None:
        # Level 1 proved, Level 2 pending: the transport runs Level 1 only, so
        # no leg may start for alpha, and the Level 2 cells must stay unproved.
        plan = plan_of(
            ("alpha", "windows-latest", "L1", "pending"),
            ("alpha", "windows-latest", "L2", "pending"),
            ("alpha", "wsl2-ubuntu", "L1", "pending"),
            ("alpha", "wsl2-ubuntu", "L2", "pending"),
            ("beta", "windows-latest", "L1", "pending"),
            ("beta", "wsl2-ubuntu", "L1", "pending"),
        )
        rigs = Rigs(proved={("alpha", "windows-latest", "L1"), ("alpha", "wsl2-ubuntu", "L1")})
        for attempt in ("first pass", "resume"):
            with self.subTest(attempt=attempt):
                rigs.calls.clear()
                result = Pass(self.directory / "plan.json", plan, "c" * 40, ["windows", "wsl"], None, rigs.verify)
                result.refresh()
                seed.run(result, HOSTS, self.state_path, {"schema_version": 1}, rigs.leg)
                self.assertNotIn(("alpha", "windows"), rigs.calls)
                self.assertNotIn(("alpha", "wsl"), rigs.calls)
                statuses = self.statuses(result)
                for environment in ("windows-latest", "wsl2-ubuntu"):
                    self.assertEqual("unsupported", statuses[f"alpha/{environment}/L2"])
                    self.assertEqual("reused", statuses[f"alpha/{environment}/L1"])
                self.assertEqual(
                    {"alpha/windows-latest/L2", "alpha/wsl2-ubuntu/L2"},
                    {cell.key for cell in result.unproved()},
                )
                out = io.StringIO()
                seed.render(result, HOSTS, out)
                self.assertIn("2 unsupported", out.getvalue())
                self.assertIn("Level 1", out.getvalue())

    def test_a_level_1_cell_that_needs_companion_suites_is_unsupported_and_never_run(self) -> None:
        # The native Windows leg runs the Rust suite alone, so its record of
        # this cell could never carry the companion proof the cell requires.
        plan = plan_of(
            ("alpha", "windows-latest", "L1", "pending"),
            ("beta", "windows-latest", "L1", "pending"),
        )
        plan["cells"][0]["companions"] = [{"name": "frontend"}, {"name": "contracts"}]
        rigs = Rigs()
        result = Pass(self.directory / "plan.json", plan, "c" * 40, ["windows"], None, rigs.verify)
        result.refresh()
        seed.run(result, HOSTS, self.state_path, {"schema_version": 1}, rigs.leg)
        self.assertEqual([("beta", "windows")], rigs.calls)
        statuses = self.statuses(result)
        self.assertEqual("unsupported", statuses["alpha/windows-latest/L1"])
        self.assertEqual("proved", statuses["beta/windows-latest/L1"])
        detail = next(cell.detail for cell in result.cells if cell.package == "alpha")
        self.assertIn("contracts, frontend", detail)
        self.assertEqual(["alpha/windows-latest/L1"], [cell.key for cell in result.unproved()])

    def test_a_narrowed_level_1_cell_is_unsupported_and_never_run_as_the_whole_tier(self) -> None:
        plan = plan_of(
            ("alpha", "windows-latest", "L1", "pending"),
            ("beta", "windows-latest", "L1", "pending"),
        )
        plan["cells"][0].update({"test_filter": "(binary_id(=alpha::l1))", "filter_kind": "test-code"})
        rigs = Rigs()
        result = Pass(self.directory / "plan.json", plan, "c" * 40, ["windows"], None, rigs.verify)
        result.refresh()
        seed.run(result, HOSTS, self.state_path, {"schema_version": 1}, rigs.leg)
        self.assertEqual([("beta", "windows")], rigs.calls)
        self.assertEqual("unsupported", self.statuses(result)["alpha/windows-latest/L1"])

    def test_a_pending_higher_tier_beside_a_pending_level_1_does_not_inherit_its_outcome(self) -> None:
        plan = plan_of(
            ("alpha", "windows-latest", "L1", "pending"),
            ("alpha", "windows-latest", "L2", "pending"),
            ("alpha", "wsl2-ubuntu", "L1", "pending"),
            ("alpha", "wsl2-ubuntu", "L2", "pending"),
        )
        rigs = Rigs()
        result = Pass(self.directory / "plan.json", plan, "c" * 40, ["windows", "wsl"], None, rigs.verify)
        result.refresh()
        seed.run(result, HOSTS, self.state_path, {"schema_version": 1}, rigs.leg)
        self.assertEqual([("alpha", "windows"), ("alpha", "wsl")], rigs.calls)
        statuses = self.statuses(result)
        for environment in ("windows-latest", "wsl2-ubuntu"):
            self.assertEqual("proved", statuses[f"alpha/{environment}/L1"])
            self.assertEqual("unsupported", statuses[f"alpha/{environment}/L2"])

    def test_the_seed_exits_nonzero_while_a_higher_tier_stays_unproved(self) -> None:
        plan = plan_of(
            ("alpha", "windows-latest", "L1", "pending"),
            ("alpha", "windows-latest", "L2", "pending"),
            ("alpha", "wsl2-ubuntu", "L1", "pending"),
        )
        rigs = Rigs(proved={("alpha", "windows-latest", "L1"), ("alpha", "wsl2-ubuntu", "L1")})
        self.directory.joinpath("plan.json").write_text(json.dumps(plan), encoding="utf-8")
        with unittest.mock.patch.object(seed, "pin_revision", return_value=("c" * 40, "d" * 40)), \
                unittest.mock.patch.object(seed.evidence_client, "activation", return_value=decision("notes")), \
                unittest.mock.patch.object(seed, "fetch_notes", return_value=[]), \
                unittest.mock.patch.object(seed, "resolve_plan", side_effect=lambda path, **_: (
                    path.write_text(json.dumps(plan), encoding="utf-8"), plan)[1]), \
                unittest.mock.patch.object(seed, "verified_cells", rigs.verify), \
                unittest.mock.patch.object(seed, "run_cross_check", rigs.leg), \
                unittest.mock.patch.object(seed, "git", return_value="git@example.com:o/r.git"), \
                unittest.mock.patch.dict("os.environ", {"BUILD_WIN": "build-win", "BUILD_WSL": "build-wsl",
                                               "BISCUIT_CI_EVIDENCE_DIR": str(self.directory)}), \
                unittest.mock.patch("sys.stdout", new_callable=io.StringIO):
            self.assertEqual(1, seed.main([]))
            self.assertEqual(0, seed.main(["--plan"]))
        self.assertEqual([], rigs.calls)
        (state_path,) = self.directory.glob("seed/*/state.json")
        cells = json.loads(state_path.read_text(encoding="utf-8"))["cells"]
        self.assertEqual("unsupported", cells["alpha/windows-latest/L2"])

    def test_a_cell_proved_elsewhere_during_the_pass_is_reused_not_run(self) -> None:
        rigs = Rigs()
        real_leg = rigs.leg

        def leg(package: str, os_name: str, log: Path) -> int:
            if (package, os_name) == ("alpha", "windows"):
                # Another host proves beta's Windows cell while this leg runs.
                rigs.proved.add(("beta", "windows-latest", "L1"))
            return real_leg(package, os_name, log)

        result = self.seed(rigs)
        seed.run(result, HOSTS, self.state_path, {"schema_version": 1}, leg)
        self.assertNotIn(("beta", "windows"), rigs.calls)
        self.assertEqual("reused", self.statuses(result)["beta/windows-latest/L1"])
        self.assertEqual("proved", self.statuses(result)["alpha/windows-latest/L1"])

    def test_a_passing_leg_whose_attempt_was_never_verified_completes_nothing(self) -> None:
        rigs = Rigs(publishes=set())
        for inbox_only, status in ((False, "unproved"), (True, "inbox-only")):
            with self.subTest(inbox_only=inbox_only):
                result = self.seed(rigs)
                seed.run(result, HOSTS, self.state_path, {"schema_version": 1}, rigs.leg, inbox_only)
                statuses = self.statuses(result)
                self.assertEqual(status, statuses["alpha/windows-latest/L1"])
                self.assertEqual(4, len([c for c in result.unproved() if c.gate == "L1"]))

    def test_a_resumed_r2_seed_without_a_bucket_reader_is_inbox_only_and_lists_what_remains(self) -> None:
        plan = plan_of(
            ("alpha", "windows-latest", "L1", "pending"),
            ("alpha", "windows-latest", "L2", "pending"),
            ("alpha", "wsl2-ubuntu", "L1", "pending"),
            ("beta", "windows-latest", "L2", "accepted-gap"),
        )
        legs: list[tuple[str, str, dict | None]] = []

        def leg(package: str, os_name: str, log: Path, modes: dict | None = None) -> int:
            legs.append((package, os_name, modes))
            log.write_text("submitted to the inbox\n", encoding="utf-8")
            return 0

        with unittest.mock.patch.object(seed, "pin_revision", return_value=("c" * 40, "d" * 40)), \
                unittest.mock.patch.object(seed.evidence_client, "activation", return_value=decision("r2")), \
                unittest.mock.patch.object(seed.evidence_client, "verify", return_value=([], [], {})), \
                unittest.mock.patch.object(seed, "bucket_reader_configured", return_value=False), \
                unittest.mock.patch.object(seed, "resolve_plan", side_effect=lambda path, **_: (
                    path.write_text(json.dumps(plan), encoding="utf-8"), plan)[1]), \
                unittest.mock.patch.object(seed, "run_cross_check", leg), \
                unittest.mock.patch.object(seed, "git", return_value="git@example.com:o/r.git"), \
                unittest.mock.patch.dict("os.environ", {"BUILD_WIN": "build-win", "BUILD_WSL": "build-wsl",
                                               "BISCUIT_CI_EVIDENCE_DIR": str(self.directory)}):
            for attempt in ("first pass", "resume"):
                with self.subTest(attempt=attempt), \
                        unittest.mock.patch("sys.stdout", new_callable=io.StringIO) as out, \
                        unittest.mock.patch("sys.stderr", new_callable=io.StringIO) as err:
                    legs.clear()
                    self.assertEqual(1, seed.main([]))
                    self.assertEqual(
                        [("alpha", "windows", seed.R2_LEG_MODES), ("alpha", "wsl", seed.R2_LEG_MODES)], legs)
                    self.assertIn("no bucket reader is configured", err.getvalue())
                    text = out.getvalue()
                    self.assertIn("3 cell(s) remain unproved:", text)
                    for line in ("alpha/windows-latest/L1  (inbox-only)", "alpha/wsl2-ubuntu/L1  (inbox-only)",
                                 "alpha/windows-latest/L2  (unsupported)"):
                        self.assertIn(line, text)
                    self.assertNotIn("beta/windows-latest/L2  (", text, "a governed gap is not owed")
                    self.assertIn("1 governed accepted gap(s)", text)
        self.assertEqual({"windows": "native", "wsl": "archive"}, seed.R2_LEG_MODES)

    def test_the_preview_lists_every_cell_with_its_host(self) -> None:
        out = io.StringIO()
        seed.render(self.seed(Rigs(proved={("alpha", "windows-latest", "L1")})),
                    {"windows": "build-win", "wsl": None}, out)
        text = out.getvalue()
        self.assertIn("reused", text)
        self.assertIn("no BUILD_WSL", text)
        self.assertIn("5 cell(s)", text)


class LegTests(unittest.TestCase):
    def test_a_leg_passes_its_mode_only_when_one_is_chosen(self) -> None:
        for modes, expected in ((None, []), (seed.R2_LEG_MODES, ["--mode", "native"])):
            with self.subTest(modes=modes), tempfile.TemporaryDirectory() as temp, \
                    unittest.mock.patch.object(seed.subprocess, "Popen") as popen, \
                    unittest.mock.patch("sys.stdout", new_callable=io.StringIO):
                popen.return_value.stdout = iter(["line\n"])
                popen.return_value.wait.return_value = 0
                self.assertEqual(0, seed.run_cross_check("alpha", "windows", Path(temp) / "log", modes))
                self.assertEqual(["alpha", "--os", "windows", *expected], popen.call_args.args[0][1:])

    def test_a_bucket_reader_is_any_credential_variable_or_the_client_config(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            home = Path(temp)
            self.assertFalse(seed.bucket_reader_configured({"PATH": "/bin"}, home))
            self.assertFalse(seed.bucket_reader_configured({"EVIDENCE_R2_READ_BUCKET": ""}, home))
            self.assertTrue(seed.bucket_reader_configured({"EVIDENCE_R2_READ_BUCKET": "b"}, home))
            self.assertTrue(seed.bucket_reader_configured({"EVIDENCE_R2_BUCKET": "b"}, home))
            config = home / seed.BUCKET_CONFIG_FILE
            config.parent.mkdir(parents=True)
            config.write_text("{}", encoding="utf-8")
            self.assertTrue(seed.bucket_reader_configured({}, home))


class AuthorityTests(unittest.TestCase):
    """Which verifier a pass uses, and the per-environment note fetch, follow
    the evidence authority. `evidence_client` itself is stubbed here; its
    protocol checks are `test_evidence_client.py`'s."""

    def preview(self, authority: str, verify=None, state: str = "legacy") -> tuple[int, list, Pass]:
        """`main(["--plan"])` under `authority` and an activation of `state`;
        returns its exit, the note fetches it made, and the pass it built. The
        generation each plan was resolved at is kept in `self.generations`."""
        fetched: list = []
        built: list = []
        self.generations: list = []
        real_pass = seed.Pass

        def resolve(path: Path, cwd: Path = seed.ROOT, generation: int = DEFAULT) -> dict:
            self.generations.append(generation)
            path.write_text(json.dumps(PLAN), encoding="utf-8")
            return PLAN

        def capture(*args, **kwargs) -> Pass:
            built.append(real_pass(*args, **kwargs))
            return built[-1]

        patches = [
            unittest.mock.patch.object(seed, "pin_revision", return_value=("c" * 40, "d" * 40)),
            unittest.mock.patch.object(seed, "fetch_notes", side_effect=lambda: fetched.append(1) or []),
            unittest.mock.patch.object(seed, "resolve_plan", side_effect=resolve),
            unittest.mock.patch.object(seed, "Pass", side_effect=capture),
            unittest.mock.patch.object(seed.evidence_client, "activation", return_value=decision(authority, state)),
            unittest.mock.patch.object(seed.evidence_client, "verify", side_effect=verify),
            unittest.mock.patch.object(seed.local_evidence, "verify_cells", return_value=([], [])),
        ]
        for patch in patches:
            patch.start()
            self.addCleanup(patch.stop)
        with unittest.mock.patch("sys.stdout", io.StringIO()), \
                unittest.mock.patch("sys.stderr", io.StringIO()) as stderr:
            code = seed.main(["--plan"])
        self.stderr = stderr.getvalue()
        return code, fetched, built[0]

    def test_notes_fetches_the_rig_notes_and_verifies_in_python(self) -> None:
        code, fetched, result = self.preview("notes")
        self.assertEqual(0, code)
        self.assertEqual([1], fetched)
        self.assertIs(seed.verified_cells, result.verify)

    def test_r2_fetches_no_notes_and_reuses_what_the_client_verifies(self) -> None:
        accepted = [{"package": "alpha", "environment": "windows-latest", "gate": "L1"}]
        calls: list = []

        def verify(plan, base, head, repo, **_):
            calls.append((base, head))
            return accepted, [], {}

        code, fetched, result = self.preview("r2", verify)
        self.assertEqual(0, code)
        self.assertEqual([], fetched, "the r2 path must not fetch per-environment notes")
        self.assertEqual([(seed.local_evidence.ZERO_REVISION, "c" * 40)], calls[:1])
        statuses = {cell.key: cell.status for cell in result.cells}
        self.assertEqual("reused", statuses["alpha/windows-latest/L1"])
        self.assertEqual("pending", statuses["beta/windows-latest/L1"])

    def test_an_r2_outage_reuses_nothing_and_says_so(self) -> None:
        def verify(*_args, **_kwargs):
            raise seed.evidence_client.EvidenceClientError("storage unavailable", 7)

        code, _, result = self.preview("r2", verify)
        self.assertEqual(0, code)
        self.assertNotIn("reused", {cell.status for cell in result.cells})
        self.assertIn("storage unavailable", self.stderr)

    def test_paused_reuses_nothing_and_fetches_nothing(self) -> None:
        code, fetched, result = self.preview("paused")
        self.assertEqual(0, code)
        self.assertEqual([], fetched)
        self.assertIs(seed.nothing_verified, result.verify)
        self.assertIn("paused", self.stderr)


    def test_a_legacy_activation_resolves_the_default_generation(self) -> None:
        code, _, _ = self.preview("r2", lambda *_args, **_kwargs: ([], [], {}))
        self.assertEqual(0, code)
        self.assertEqual([DEFAULT], self.generations)

    def test_an_active_activation_resolves_the_reporting_generation_and_reuses_what_the_client_verifies(self) -> None:
        accepted = [{"package": "alpha", "environment": "windows-latest", "gate": "L1"}]
        code, _, result = self.preview("r2", lambda *_args, **_kwargs: (accepted, [], {}), "active")
        self.assertEqual(0, code)
        self.assertEqual([REPORTING], self.generations)
        self.assertEqual("reused", {cell.key: cell.status for cell in result.cells}["alpha/windows-latest/L1"])

    def test_a_refused_activation_verifies_nothing_and_says_why(self) -> None:
        def verify(*_args, **_kwargs):
            raise AssertionError("a refused activation must verify nothing")

        code, fetched, result = self.preview("r2", verify, "refused")
        self.assertEqual(0, code)
        self.assertEqual([DEFAULT], self.generations)
        self.assertEqual([], fetched)
        self.assertIs(seed.nothing_verified, result.verify)
        self.assertNotIn("reused", {cell.status for cell in result.cells})
        self.assertIn("refused (runtime-not-capable)", self.stderr)
        self.assertNotIn("no bucket reader", self.stderr, "a leg that writes nothing is not inbox-only")


class StateTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temporary = tempfile.TemporaryDirectory()
        self.directory = Path(self.temporary.name)

    def tearDown(self) -> None:
        self.temporary.cleanup()

    STATE = {
        "schema_version": 1,
        "seed_id": "cccccccccccc-0123456789ab",
        "repository": {"remote": "git@example.com:o/r.git"},
        "pinned": {"revision": "c" * 40, "tree": "d" * 40},
        "plan": {"sha256": "e" * 64, "cell_count": 5},
        "attempts": {},
        "cells": {"a": "proved"},
    }

    def test_state_round_trips_and_leaves_no_temporary_file(self) -> None:
        path = self.directory / "seed" / "state.json"
        seed.write_state(path, self.STATE)
        self.assertEqual({"a": "proved"}, seed.read_state(path, self.STATE["seed_id"])["cells"])
        self.assertEqual(["state.json"], [entry.name for entry in path.parent.iterdir()])

    def test_unreadable_state_is_ignored_not_trusted(self) -> None:
        path = self.directory / "state.json"
        good = json.dumps(self.STATE)
        for text in ("{broken", "[]", good + " trailing",
                     good.replace('"schema_version": 1', '"schema_version": 1, "schema_version": 1')):
            with self.subTest(text=text[:40]):
                path.write_text(text, encoding="utf-8")
                self.assertIsNone(seed.read_state(path))
        self.assertIsNone(seed.read_state(self.directory / "absent.json"))

    def test_state_matrix_every_field_edit_makes_it_ignored(self) -> None:
        # The control: the unedited state is read.
        path = self.directory / "state.json"
        seed.write_state(path, self.STATE)
        self.assertIsNotNone(seed.read_state(path, self.STATE["seed_id"]))
        edits = {"absent": ..., "null": None, "wrong type": ["x"]}
        for field in seed.STATE_FIELDS:
            for label, value in edits.items():
                with self.subTest(field=field, edit=label):
                    state = dict(self.STATE)
                    if value is ...:
                        del state[field]
                    else:
                        state[field] = value
                    seed.write_state(path, state)
                    self.assertIsNone(seed.read_state(path, self.STATE["seed_id"]))
        for field, value in (("schema_version", 2), ("schema_version", True), ("seed_id", ""),
                             ("attempts", [])):
            with self.subTest(field=field, value=value):
                seed.write_state(path, {**self.STATE, field: value})
                self.assertIsNone(seed.read_state(path, self.STATE["seed_id"]))

    def test_another_seeds_state_is_not_resumed(self) -> None:
        path = self.directory / "state.json"
        seed.write_state(path, self.STATE)
        self.assertIsNone(seed.read_state(path, "000000000000-ffffffffffff"))

    def test_a_second_pass_on_the_same_seed_is_refused(self) -> None:
        with seed.pass_lock(self.directory):
            with self.assertRaises(SeedError), seed.pass_lock(self.directory):
                pass
        with seed.pass_lock(self.directory):
            pass

    def test_the_seed_id_binds_the_revision_and_the_plan(self) -> None:
        plan = self.directory / "plan.json"
        plan.write_text("{}", encoding="utf-8")
        first = seed.seed_id("a" * 40, plan)
        plan.write_text('{"cells": []}', encoding="utf-8")
        self.assertNotEqual(first, seed.seed_id("a" * 40, plan))
        self.assertNotEqual(seed.seed_id("a" * 40, plan), seed.seed_id("b" * 40, plan))


class PinTests(unittest.TestCase):
    """The checkout must be the pinned revision, clean, and on `origin/main`."""

    def setUp(self) -> None:
        self.temporary = tempfile.TemporaryDirectory()
        root = Path(self.temporary.name)
        self.origin = root / "origin.git"
        self.work = root / "work"
        git = lambda *args, cwd=root: subprocess.run(  # noqa: E731
            ["git", *args], cwd=cwd, check=True, capture_output=True)
        git("init", "--quiet", "--bare", "--initial-branch=main", str(self.origin))
        git("clone", "--quiet", str(self.origin), str(self.work))
        for key, value in (("user.name", "t"), ("user.email", "t@example.com"), ("commit.gpgsign", "false")):
            git("config", key, value, cwd=self.work)
        (self.work / "file.txt").write_text("one\n", encoding="utf-8")
        git("add", "file.txt", cwd=self.work)
        git("commit", "--quiet", "-m", "one", cwd=self.work)
        git("push", "--quiet", "origin", "HEAD:main", cwd=self.work)
        git("fetch", "--quiet", "origin", cwd=self.work)
        self.git = git

    def tearDown(self) -> None:
        self.temporary.cleanup()

    def test_a_clean_main_checkout_is_pinned(self) -> None:
        commit, tree = seed.pin_revision("HEAD", cwd=self.work)
        self.assertEqual(40, len(commit))
        self.assertEqual(40, len(tree))

    def test_uncommitted_or_untracked_changes_are_refused(self) -> None:
        for change in ("file.txt", "new.txt"):
            with self.subTest(change=change):
                (self.work / change).write_text("changed\n", encoding="utf-8")
                with self.assertRaises(SeedError) as raised:
                    seed.pin_revision("HEAD", cwd=self.work)
                self.assertIn("uncommitted", str(raised.exception))
                self.git("checkout", "--quiet", "--", ".", cwd=self.work)
                (self.work / "new.txt").unlink(missing_ok=True)

    def test_a_revision_other_than_the_checkout_is_refused(self) -> None:
        first = seed.pin_revision("HEAD", cwd=self.work)[0]
        self.git("commit", "--quiet", "--allow-empty", "-m", "two", cwd=self.work)
        with self.assertRaises(SeedError) as raised:
            seed.pin_revision(first, cwd=self.work)
        self.assertIn("not the pinned", str(raised.exception))

    def test_a_revision_not_on_origin_main_is_refused_but_previewable(self) -> None:
        self.git("commit", "--quiet", "--allow-empty", "-m", "unpushed", cwd=self.work)
        with self.assertRaises(SeedError) as raised:
            seed.pin_revision("HEAD", cwd=self.work)
        self.assertIn("origin/main", str(raised.exception))
        self.assertEqual(40, len(seed.pin_revision("HEAD", cwd=self.work, preview=True)[0]))


if __name__ == "__main__":
    unittest.main()
