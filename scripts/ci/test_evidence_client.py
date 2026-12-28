#!/usr/bin/env python3
"""`evidence_client.py`: binary resolution, the authority reading, and protocol checks.

The binary is a fake: a small Python script named by `BISCUIT_EVIDENCE_CLIENT`
that logs its arguments and prints and exits as the test tells it. What the
real binary prints is `evidence-client`'s own suite; this one pins what the
launcher accepts, refuses, and projects.
"""

from __future__ import annotations

import hashlib
import io
import json
import os
import sys
import tempfile
import unittest
import unittest.mock
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import evidence_client  # noqa: E402
import schema  # noqa: E402
from evidence_client import EvidenceClientError  # noqa: E402

#: Prints `FAKE_STDOUT`, writes `FAKE_STDERR`, logs argv to `FAKE_LOG`, and
#: exits `FAKE_EXIT`.
FAKE = """\
import json, os, sys
with open(os.environ["FAKE_LOG"], "a", encoding="utf-8") as log:
    log.write(json.dumps(sys.argv[1:]) + "\\n")
sys.stdout.write(os.environ.get("FAKE_STDOUT", ""))
sys.stderr.write(os.environ.get("FAKE_STDERR", ""))
raise SystemExit(int(os.environ.get("FAKE_EXIT", "0")))
"""


def reading(authority: str, source: str = "canonical_main") -> str:
    return json.dumps({"authority": authority, "kind": "cutover_reading", "reason": "test",
                       "schema_version": 1, "repository_id": 1131837348,
                       "source": source, "commit": "a" * 40})


DECISION = {
    "kind": "decision",
    "schema_version": 1,
    "accepted": [{"package": "alpha", "environment": "macos-latest", "gate": "L1",
                  "origin": "local", "evidence": {"ref": "r2:rb/main/alpha/macos-latest/L1/k.json#o1"}}],
    "rejections": ["gate-inputs-changed: beta/macos-latest/L1"],
    "blocked": [{"package": "beta", "environment": "wsl2-ubuntu", "gate": "L1",
                 "reason": "a newer failure on abc123"}],
}


class FakeBinary(unittest.TestCase):
    def setUp(self) -> None:
        temporary = tempfile.TemporaryDirectory(prefix="evidence-client-")
        self.addCleanup(temporary.cleanup)
        self.directory = Path(temporary.name)
        self.home = self.directory / "home"
        self.home.mkdir()
        self.log = self.directory / "calls.jsonl"
        binary = self.directory / "evidence-client"
        binary.write_text(f"#!{sys.executable}\n{FAKE}", encoding="utf-8")
        binary.chmod(0o755)
        self.env = {
            key: value for key, value in os.environ.items()
            if not key.startswith("EVIDENCE_R2_") and not key.startswith("FAKE_")
        }
        self.env.update({evidence_client.BINARY_VARIABLE: str(binary), "FAKE_LOG": str(self.log)})

    def answer(self, stdout: str = "", exit_code: int = 0, stderr: str = "") -> None:
        self.env.update({"FAKE_STDOUT": stdout, "FAKE_EXIT": str(exit_code), "FAKE_STDERR": stderr})

    def configure(self) -> None:
        self.env["EVIDENCE_R2_READ_BUCKET"] = "bucket"

    def calls(self) -> list[list[str]]:
        if not self.log.exists():
            return []
        return [json.loads(line) for line in self.log.read_text(encoding="utf-8").splitlines()]

    def authority(self) -> str:
        return evidence_client.authority(env=self.env, home=self.home)


class AuthorityTests(FakeBinary):
    def test_without_storage_configuration_it_uses_canonical_main(self) -> None:
        self.answer(reading("r2"))
        self.assertEqual("r2", self.authority())
        self.assertEqual(1, len(self.calls()))

    def test_a_configured_host_asks_the_binary_for_the_cutover_reading(self) -> None:
        self.configure()
        for word in evidence_client.AUTHORITIES:
            with self.subTest(word):
                self.answer(reading(word))
                self.assertEqual(word, self.authority())
        self.assertEqual(["operator", "cutover", "--output", "json"], self.calls()[0])

    def test_a_host_config_file_alone_launches_the_binary(self) -> None:
        config = self.home / ".rusty-biscuit" / "evidence-client" / "config.json"
        config.parent.mkdir(parents=True)
        config.write_text("{}", encoding="utf-8")
        self.answer(reading("r2"))
        self.assertEqual("r2", self.authority())
        self.assertEqual(1, len(self.calls()))

    def test_a_malformed_reading_is_paused(self) -> None:
        self.configure()
        cases = {
            "not json": "authority: r2",
            "two values": reading("r2") + reading("r2"),
            "wrong kind": json.dumps({"kind": "decision", "authority": "r2"}),
            "unknown authority": reading("git"),
            "quoted repository": json.dumps({**json.loads(reading("r2")), "repository_id": "1131837348"}),
            "float repository": json.dumps({**json.loads(reading("r2")), "repository_id": 1131837348.0}),
            "null commit": json.dumps({**json.loads(reading("r2")), "commit": None}),
            "quoted version": json.dumps({**json.loads(reading("r2")), "schema_version": "1"}),
            "duplicate key": '{"kind":"cutover_reading","authority":"notes","authority":"r2"}',
            "not an object": '["r2"]',
            "empty": "",
        }
        for name, stdout in cases.items():
            with self.subTest(name):
                self.answer(stdout)
                self.assertEqual("paused", self.authority())

    def test_an_unexpected_exit_or_a_missing_binary_is_paused(self) -> None:
        self.configure()
        for code in (1, 6, 7, 101):
            with self.subTest(code):
                self.answer(reading("r2"), exit_code=code)
                self.assertEqual("paused", self.authority())
        self.env[evidence_client.BINARY_VARIABLE] = str(self.directory / "absent")
        word, why = evidence_client.read_authority(env=self.env, home=self.home)
        self.assertEqual("paused", word)
        self.assertIn("could not be started", why)


class RunTests(FakeBinary):
    def test_a_data_command_returns_its_one_value(self) -> None:
        self.answer('{"kind":"compatibility"}\n')
        completed = evidence_client.run(["compatibility"], env=self.env)
        self.assertEqual({"kind": "compatibility"}, completed.document)
        self.assertEqual(0, completed.exit_code)

    def test_a_raw_command_returns_its_stdout_unparsed(self) -> None:
        self.answer("obs-1\n")
        completed = evidence_client.run(["retry-predecessor"], data=False, env=self.env)
        self.assertEqual("obs-1\n", completed.stdout)
        self.assertIsNone(completed.document)

    def test_an_exit_the_caller_did_not_expect_raises_with_its_code(self) -> None:
        self.answer("", exit_code=3, stderr="nothing recorded")
        with self.assertRaises(EvidenceClientError) as raised:
            evidence_client.run(["publish-receipt"], data=False, env=self.env)
        self.assertEqual(3, raised.exception.exit_code)
        self.assertIn("nothing recorded", str(raised.exception))
        completed = evidence_client.run(["publish-receipt"], expect=(0, 3, 4), data=False, env=self.env)
        self.assertEqual(3, completed.exit_code)

    def test_an_undocumented_exit_is_a_protocol_failure_even_when_expected(self) -> None:
        self.answer("{}", exit_code=101)
        with self.assertRaises(EvidenceClientError) as raised:
            evidence_client.run(["verify"], expect=(101,), env=self.env)
        self.assertIn("no documented exit code", str(raised.exception))

    def test_without_a_pinned_binary_the_worktree_build_is_run(self) -> None:
        env = {key: value for key, value in self.env.items() if key != evidence_client.BINARY_VARIABLE}
        argv = evidence_client.command(env, Path("/repo"))
        self.assertEqual(["cargo", "run", "--quiet"], argv[:3])
        self.assertEqual(["-p", "evidence-client-cli", "--"], argv[-3:])
        self.assertIn(str(Path("/repo") / "Cargo.toml"), argv)


class VerifyTests(FakeBinary):
    PLAN = b'{"cells":[]}'

    def setUp(self) -> None:
        super().setUp()
        self.plan = self.directory / "plan.json"
        self.plan.write_bytes(self.PLAN)

    def bound(self, **members) -> dict:
        """`DECISION` bound to this suite's plan, head, and `main`, then `members`."""
        return {**DECISION, "repository": {"full_name": "yankeeinlondon/rusty-biscuit", "id": 1131837348, "segment": "rb"},
                "plan_sha256": hashlib.sha256(self.PLAN).hexdigest(), "head": "b" * 40, "scope": "main", **members}

    def verify(self, **kwargs):
        return evidence_client.verify(self.plan, "a" * 40, "b" * 40, ".", env=self.env, **kwargs)

    def test_the_decision_is_projected_onto_the_python_verifiers_shapes(self) -> None:
        self.answer(json.dumps(self.bound()))
        rejections_file = self.directory / "rejected.json"
        accepted, rejections, blocked = self.verify(rejections_out=rejections_file)
        self.assertEqual(DECISION["accepted"], accepted)
        self.assertEqual(DECISION["rejections"], rejections)
        self.assertEqual({("beta", "wsl2-ubuntu", "L1"): "a newer failure on abc123"}, blocked)
        self.assertEqual(DECISION["rejections"], json.loads(rejections_file.read_text(encoding="utf-8")))
        (call,) = self.calls()
        self.assertEqual("verify", call[0])
        self.assertEqual(["--output", "json"], call[-2:])
        self.assertTrue(Path(call[call.index("--plan") + 1]).is_absolute(), call)

    def test_a_pull_request_or_branch_scope_is_passed_through(self) -> None:
        self.answer(json.dumps(self.bound(scope="prs/12")))
        self.verify(pull_request=12)
        self.answer(json.dumps(self.bound(scope="branches/" + "c" * 64)))
        self.verify(branch="refs/heads/topic")
        first, second = self.calls()
        self.assertEqual("12", first[first.index("--pull-request") + 1])
        self.assertEqual("refs/heads/topic", second[second.index("--branch") + 1])

    def test_a_malformed_decision_raises(self) -> None:
        bound = self.bound()
        cases = {
            "wrong kind": {**bound, "kind": "cutover_reading"},
            "no blocked": {key: value for key, value in bound.items() if key != "blocked"},
            "blocked without a reason": {**bound, "blocked": [{"package": "a", "environment": "e", "gate": "L1"}]},
            "accepted not a list": {**bound, "accepted": {}},
            "rejection not a string": {**bound, "rejections": [1]},
        }
        for name, document in cases.items():
            with self.subTest(name):
                self.answer(json.dumps(document))
                with self.assertRaises(EvidenceClientError):
                    self.verify()

    def test_a_decision_bound_to_another_request_projects_nothing(self) -> None:
        cases = {
            "another plan": (self.bound(plan_sha256="9c" * 32), {}),
            "another head": (self.bound(head="1" * 40), {}),
            "another repository": (self.bound(repository={**self.bound()["repository"], "id": 7}), {}),
            "no binding": (DECISION, {}),
            "another scope": (self.bound(scope="prs/12"), {}),
            "main for a pull request": (self.bound(), {"pull_request": 12}),
        }
        for name, (document, kwargs) in cases.items():
            with self.subTest(name):
                self.answer(json.dumps(document))
                with self.assertRaises(EvidenceClientError):
                    self.verify(**kwargs)

    def test_an_unavailable_store_raises_with_its_exit(self) -> None:
        self.answer("", exit_code=7, stderr="storage unavailable")
        with self.assertRaises(EvidenceClientError) as raised:
            self.verify()
        self.assertEqual(7, raised.exception.exit_code)


ORDINARY = schema.RESOLVED_PLAN_SCHEMA_VERSION
REPORTING = schema.REPORTING_PLAN_SCHEMA_VERSION
ACTIVE = {"state": "active", "reason": "enabled", "detail": "enabled", "authority": "r2",
          "plan_generation": REPORTING, "proof_writes": "attempt-proof", "envelope_version": 2,
          "credit": True, "writes": True}
REFUSED = {**ACTIVE, "state": "refused", "reason": "runtime-not-capable", "plan_generation": ORDINARY,
           "proof_writes": "legacy", "envelope_version": 1, "credit": False, "writes": False}
LEGACY = {**ACTIVE, "state": "legacy", "reason": "pin-not-capable", "plan_generation": ORDINARY,
          "proof_writes": "legacy", "envelope_version": 1}


class ActivationTests(FakeBinary):
    def activation(self, **kwargs) -> dict:
        return evidence_client.activation(env=self.env, **kwargs)

    def assert_fallback(self, decided: dict, authority: str = "paused", *, legacy: bool = False) -> None:
        """The `client-unavailable` decision: `refused` unless the rule needs no binary."""
        self.assertEqual({"state": "legacy" if legacy else "refused", "reason": "client-unavailable",
                          "authority": authority, "plan_generation": ORDINARY, "proof_writes": "legacy",
                          "envelope_version": 1, "credit": legacy, "writes": legacy},
                         {key: value for key, value in decided.items() if key != "detail"})
        self.assertTrue(decided["detail"])

    def test_a_valid_decision_passes_through(self) -> None:
        for document in (ACTIVE, REFUSED, LEGACY):
            with self.subTest(document["state"]):
                self.answer(json.dumps(document))
                self.assertEqual(document, self.activation())
        self.assertEqual([["activation"], ["activation"], ["activation"]], self.calls())

    def test_an_offline_authority_and_pin_are_passed_through(self) -> None:
        self.answer(json.dumps(ACTIVE))
        self.activation(authority="r2", pin="pin.json")
        (call,) = self.calls()
        self.assertEqual(["activation", "--authority", "r2", "--pin"], call[:4])
        self.assertTrue(Path(call[4]).is_absolute(), call)

    #: Every malformed answer, each of which must withhold credit and writes
    #: wherever the rule's answer depends on the binary.
    MALFORMED = {
        "extra key": json.dumps({**ACTIVE, "kind": "activation"}),
        "missing writes": json.dumps({key: value for key, value in ACTIVE.items() if key != "writes"}),
        "missing credit": json.dumps({key: value for key, value in ACTIVE.items() if key != "credit"}),
        "unknown state": json.dumps({**ACTIVE, "state": "enabled"}),
        "unknown authority": json.dumps({**ACTIVE, "authority": "git"}),
        "empty reason": json.dumps({**ACTIVE, "reason": ""}),
        "detail not a string": json.dumps({**ACTIVE, "detail": None}),
        "quoted generation": json.dumps({**ACTIVE, "plan_generation": str(REPORTING)}),
        "boolean generation": json.dumps({**REFUSED, "envelope_version": True}),
        "float generation": json.dumps({**ACTIVE, "plan_generation": float(REPORTING)}),
        "credit not a boolean": json.dumps({**ACTIVE, "credit": 1}),
        "writes not a boolean": json.dumps({**ACTIVE, "writes": "true"}),
        "active on the old plan": json.dumps({**ACTIVE, "plan_generation": ORDINARY}),
        "active on the predecessor reporting plan": json.dumps({**ACTIVE, "plan_generation": REPORTING - 2}),
        "active on the retired reporting plan": json.dumps({**ACTIVE, "plan_generation": 9}),
        "legacy on the retired plan": json.dumps({**LEGACY, "plan_generation": 8}),
        "refused with writes": json.dumps({**REFUSED, "writes": True}),
        "legacy without credit": json.dumps({**LEGACY, "credit": False, "writes": False}),
        "unknown proof writes": json.dumps({**ACTIVE, "proof_writes": "attempt_proof"}),
        "not an object": json.dumps(["active"]),
        "invalid JSON": "{",
        "trailing JSON": "{}{}",
        "no output": "",
    }

    def test_an_invalid_decision_read_from_main_refuses_credit_and_writes(self) -> None:
        for name, answer in self.MALFORMED.items():
            with self.subTest(name):
                self.answer(answer)
                self.assert_fallback(self.activation())

    def test_an_invalid_decision_against_mains_pin_refuses_credit_and_writes(self) -> None:
        for name, answer in self.MALFORMED.items():
            with self.subTest(name):
                self.answer(answer)
                self.assert_fallback(self.activation(authority="r2", pin="pin.json"), authority="r2")

    def test_an_invalid_decision_stays_legacy_only_where_the_rule_reads_no_runtime(self) -> None:
        # `notes` and `paused` are answered before the rule reads the runtime, so
        # the binary's failure cannot change them.
        for authority in ("notes", "paused"):
            for name, answer in self.MALFORMED.items():
                with self.subTest(authority=authority, case=name):
                    self.answer(answer)
                    self.assert_fallback(self.activation(authority=authority), authority=authority, legacy=True)

    def test_an_invalid_decision_on_the_bucket_is_refused_without_a_pin_too(self) -> None:
        for name, answer in self.MALFORMED.items():
            with self.subTest(case=name):
                self.answer(answer)
                self.assert_fallback(self.activation(authority="r2"), authority="r2")

    def test_an_older_client_or_a_missing_binary_refuses_unless_the_rule_reads_no_runtime(self) -> None:
        self.answer("", exit_code=2, stderr="error: unrecognized subcommand 'activation'")
        decided = self.activation()
        self.assert_fallback(decided)
        self.assertIn("unrecognized subcommand", decided["detail"])
        self.assert_fallback(self.activation(authority="r2", pin="pin.json"), authority="r2")
        self.answer("", exit_code=9, stderr="crashed")
        self.assert_fallback(self.activation(authority="r2", pin="pin.json"), authority="r2")
        self.env[evidence_client.BINARY_VARIABLE] = str(self.directory / "absent")
        decided = self.activation(authority="r2", pin="pin.json")
        self.assert_fallback(decided, authority="r2")
        self.assertIn("could not be started", decided["detail"])
        self.assert_fallback(self.activation(authority="notes"), authority="notes", legacy=True)



class ScopeActivationTests(FakeBinary):
    """The scope job's activation step, through `activation --github-output`.

    Each case is a deployment the plan names; the fake client answers what the
    real one decides there, and the assertions are on the outputs the
    workflow reads and on whether a client was launched at all.
    """

    def project(self, authority: str, *, pin: bool = False) -> dict[str, str]:
        outputs = self.directory / "github-output"
        outputs.write_text("earlier=kept\n", encoding="utf-8")
        argv = ["activation", "--authority", authority, "--github-output", str(outputs)]
        if pin:
            argv += ["--pin", str(self.directory / "main-pin.json")]
        stdout = io.StringIO()
        with unittest.mock.patch.dict(os.environ, self.env, clear=True), redirect_stdout(stdout):
            self.assertEqual(0, evidence_client.main(argv))
        lines = outputs.read_text(encoding="utf-8").splitlines()
        self.assertEqual("earlier=kept", lines[0], "the step's other outputs are appended to, never replaced")
        projected = dict(line.split("=", 1) for line in lines[1:])
        self.assertEqual(json.loads(stdout.getvalue())["state"], projected["activation_state"])
        return projected

    def expect(self, projected: dict[str, str], state: str, reason: str, *, generation: str = str(ORDINARY),
               proof: str = "legacy", credit: str = "true") -> None:
        self.assertEqual(
            {"plan_generation": generation, "evidence_proof": proof, "evidence_credit": credit,
             "evidence_writes": credit, "activation_state": state, "activation_reason": reason},
            {key: value for key, value in projected.items() if key != "activation_detail"},
        )
        self.assertTrue(projected["activation_detail"])
        self.assertNotIn("\n", projected["activation_detail"])

    def test_the_older_pin_and_authority_stay_legacy_without_a_client(self) -> None:
        self.env[evidence_client.BINARY_VARIABLE] = str(self.directory / "absent")
        self.expect(self.project("notes"), "legacy", "authority-notes")
        self.assertEqual([], self.calls())

    def test_staged_readers_with_legacy_writes_follow_the_pin(self) -> None:
        self.answer(json.dumps(LEGACY))
        self.expect(self.project("r2", pin=True), "legacy", "pin-not-capable")
        (call,) = self.calls()
        self.assertEqual(["activation", "--authority", "r2", "--pin"], call[:4])

    def test_an_active_deployment_plans_the_reporting_generation_and_writes_attempt_proofs(self) -> None:
        self.answer(json.dumps(ACTIVE))
        self.expect(self.project("r2", pin=True), "active", "enabled", generation=str(REPORTING), proof="attempt-proof")

    def test_a_client_missing_an_enabled_generation_reuses_and_writes_nothing(self) -> None:
        self.answer(json.dumps(REFUSED))
        self.expect(self.project("r2", pin=True), "refused", "runtime-not-capable", credit="false")

    def test_a_client_that_cannot_decide_against_mains_pin_credits_and_writes_nothing(self) -> None:
        self.answer("", exit_code=2, stderr="error: unrecognized subcommand 'activation'\n  usage")
        projected = self.project("r2", pin=True)
        self.expect(projected, "refused", "client-unavailable", credit="false")
        self.assertIn("unrecognized subcommand", projected["activation_detail"])
        self.answer('{"state": "legacy"}')
        self.expect(self.project("r2", pin=True), "refused", "client-unavailable", credit="false")

    def test_a_client_that_cannot_decide_without_a_main_pin_is_refused(self) -> None:
        self.answer("", exit_code=2, stderr="error: unrecognized subcommand 'activation'")
        self.expect(self.project("r2"), "refused", "client-unavailable", credit="false")

    def test_a_rollback_to_paused_stays_legacy_without_a_client(self) -> None:
        self.answer(json.dumps(ACTIVE))
        self.expect(self.project("paused"), "legacy", "authority-paused")
        self.assertEqual([], self.calls())

    def test_the_workflow_form_needs_an_authority(self) -> None:
        with self.assertRaises(SystemExit) as raised, redirect_stderr(io.StringIO()):
            evidence_client.main(["activation", "--github-output", str(self.directory / "out")])
        self.assertEqual(2, raised.exception.code)
        self.assertFalse((self.directory / "out").exists())


class DispatchAcceptanceTests(unittest.TestCase):
    PLAN = {"cells": [{"package": "alpha", "environment": "macos-latest", "gate": "L1"},
                      {"package": "beta", "environment": "wsl2-ubuntu", "gate": "L1"}]}

    def test_only_the_plans_dispatch_cells_reach_the_overlay(self) -> None:
        deferred = {"package": "alpha", "environment": "windows-latest", "gate": "L1", "origin": "local"}
        decision = {**DECISION, "accepted": [*DECISION["accepted"], deferred]}
        self.assertEqual(DECISION["accepted"], evidence_client.dispatch_acceptances(decision, self.PLAN))

    def test_a_document_without_its_cells_raises(self) -> None:
        for decision, plan in (({**DECISION, "kind": "advisory"}, self.PLAN), (DECISION, {}),
                               ({**DECISION, "accepted": None}, self.PLAN)):
            with self.subTest(decision=decision.get("kind"), plan=plan):
                with self.assertRaises(EvidenceClientError):
                    evidence_client.dispatch_acceptances(decision, plan)

    def test_the_command_prints_the_overlay_or_exits_unavailable(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            decision, plan = Path(directory, "decision.json"), Path(directory, "plan.json")
            decision.write_text(json.dumps(DECISION), encoding="utf-8")
            plan.write_text(json.dumps(self.PLAN), encoding="utf-8")
            argv = ["dispatch-acceptances", "--decision", str(decision), "--plan", str(plan)]
            stdout = io.StringIO()
            with redirect_stdout(stdout):
                self.assertEqual(0, evidence_client.main(argv))
            self.assertEqual(DECISION["accepted"], json.loads(stdout.getvalue()))
            decision.write_text("{}{}", encoding="utf-8")
            stdout = io.StringIO()
            with redirect_stdout(stdout), redirect_stderr(io.StringIO()):
                self.assertEqual(evidence_client.EXIT_UNAVAILABLE, evidence_client.main(argv))
            self.assertEqual("", stdout.getvalue())


class CommandLineTests(FakeBinary):
    def main(self, *argv: str) -> tuple[int, str, str]:
        stdout, stderr = io.StringIO(), io.StringIO()
        with unittest.mock.patch.dict(os.environ, self.env, clear=True), \
                unittest.mock.patch.object(Path, "home", return_value=self.home), \
                redirect_stdout(stdout), redirect_stderr(stderr):
            code = evidence_client.main(list(argv))
        return code, stdout.getvalue(), stderr.getvalue()

    def test_authority_prints_one_word(self) -> None:
        self.answer(reading("notes"))

        self.assertEqual((0, "notes\n"), self.main("authority")[:2])
        self.configure()
        self.answer("garbage")
        code, stdout, stderr = self.main("authority")
        self.assertEqual((0, "paused\n"), (code, stdout))
        self.assertIn("authority paused", stderr)

    def test_activation_prints_the_decision_and_needs_an_authority_for_a_pin(self) -> None:
        self.answer(json.dumps(ACTIVE))
        code, stdout, _ = self.main("activation", "--authority", "r2")
        self.assertEqual((0, ACTIVE), (code, json.loads(stdout)))
        with self.assertRaises(SystemExit) as raised:
            self.main("activation", "--pin", "pin.json")
        self.assertEqual(2, raised.exception.code)

    def test_verify_prints_the_accepted_cells_and_writes_the_rejections(self) -> None:
        plan = self.directory / "p.json"
        plan.write_bytes(b"{}")
        self.answer(json.dumps({**DECISION, "head": "b", "scope": "main", "plan_sha256": hashlib.sha256(b"{}").hexdigest(),
                                "repository": {"id": evidence_client.REPOSITORY_ID}}))
        rejected = self.directory / "rejected.json"
        code, stdout, _ = self.main("verify", "--plan", str(plan), "--base", "a", "--head", "b",
                                    "--rejections", str(rejected))
        self.assertEqual(0, code)
        self.assertEqual(DECISION["accepted"], json.loads(stdout))
        self.assertTrue(rejected.is_file())
        self.answer(json.dumps(DECISION))
        code, stdout, _ = self.main("verify", "--plan", str(plan), "--base", "a", "--head", "b")
        self.assertEqual((evidence_client.EXIT_UNAVAILABLE, ""), (code, stdout), "an unbound decision accepts nothing")

    def test_a_failed_verify_exits_nonzero_with_the_reason_and_prints_nothing(self) -> None:
        self.answer("", exit_code=7, stderr="storage unavailable")
        code, stdout, stderr = self.main("verify", "--plan", "p.json", "--base", "a", "--head", "b")
        self.assertEqual((7, ""), (code, stdout))
        self.assertIn("storage unavailable", stderr)
        self.answer("not json")
        code, _, stderr = self.main("verify", "--plan", "p.json", "--base", "a", "--head", "b")
        self.assertEqual(evidence_client.EXIT_UNAVAILABLE, code, "a protocol failure is never a 0")

    def test_exec_passes_arguments_and_the_exit_code_through(self) -> None:
        self.answer("", exit_code=4)
        code, _, _ = self.main("exec", "--", "publish-receipt", "--kind", "rig")
        self.assertEqual(4, code)
        self.assertEqual([["publish-receipt", "--kind", "rig"]], self.calls())


if __name__ == "__main__":
    unittest.main()
