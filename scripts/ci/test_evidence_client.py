#!/usr/bin/env python3
"""`evidence_client.py`: binary resolution, the authority reading, and protocol checks.

The binary is a fake: a small Python script named by `BISCUIT_EVIDENCE_CLIENT`
that logs its arguments and prints and exits as the test tells it. What the
real binary prints is `evidence-client`'s own suite; this one pins what the
launcher accepts, refuses, and projects.
"""

from __future__ import annotations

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


def reading(authority: str, source: str = "stored") -> str:
    return json.dumps({"authority": authority, "kind": "cutover_reading", "reason": None,
                       "source": source, "state": authority})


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
            if key not in evidence_client.STORAGE_VARIABLES and not key.startswith("FAKE_")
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
    def test_without_storage_configuration_it_is_notes_and_nothing_is_launched(self) -> None:
        self.answer(reading("r2"))
        self.assertEqual("notes", self.authority())
        self.assertEqual([], self.calls(), "an unconfigured host must not start the binary")

    def test_any_storage_variable_or_the_host_file_counts_as_configuration(self) -> None:
        for name in ("EVIDENCE_R2_ENDPOINT", "EVIDENCE_R2_READ_SECRET_ACCESS_KEY"):
            with self.subTest(name):
                env = {**self.env, name: ""}
                self.assertTrue(evidence_client.is_configured(env, self.home))
        self.assertFalse(evidence_client.is_configured(self.env, self.home))
        config = self.home / ".rusty-biscuit" / "evidence-client" / "config.json"
        config.parent.mkdir(parents=True)
        config.write_text("{}", encoding="utf-8")
        self.assertTrue(evidence_client.is_configured(self.env, self.home))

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
            "unknown authority": json.dumps({"kind": "cutover_reading", "authority": "git"}),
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
    def verify(self, **kwargs):
        return evidence_client.verify("plan.json", "a" * 40, "b" * 40, ".", env=self.env, **kwargs)

    def test_the_decision_is_projected_onto_the_python_verifiers_shapes(self) -> None:
        self.answer(json.dumps(DECISION))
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
        self.answer(json.dumps(DECISION))
        self.verify(pull_request=12)
        self.verify(branch="refs/heads/topic")
        first, second = self.calls()
        self.assertEqual("12", first[first.index("--pull-request") + 1])
        self.assertEqual("refs/heads/topic", second[second.index("--branch") + 1])

    def test_a_malformed_decision_raises(self) -> None:
        cases = {
            "wrong kind": {**DECISION, "kind": "cutover_reading"},
            "no blocked": {key: value for key, value in DECISION.items() if key != "blocked"},
            "blocked without a reason": {**DECISION, "blocked": [{"package": "a", "environment": "e", "gate": "L1"}]},
            "accepted not a list": {**DECISION, "accepted": {}},
            "rejection not a string": {**DECISION, "rejections": [1]},
        }
        for name, document in cases.items():
            with self.subTest(name):
                self.answer(json.dumps(document))
                with self.assertRaises(EvidenceClientError):
                    self.verify()

    def test_an_unavailable_store_raises_with_its_exit(self) -> None:
        self.answer("", exit_code=7, stderr="storage unavailable")
        with self.assertRaises(EvidenceClientError) as raised:
            self.verify()
        self.assertEqual(7, raised.exception.exit_code)


class CommandLineTests(FakeBinary):
    def main(self, *argv: str) -> tuple[int, str, str]:
        stdout, stderr = io.StringIO(), io.StringIO()
        with unittest.mock.patch.dict(os.environ, self.env, clear=True), \
                unittest.mock.patch.object(Path, "home", return_value=self.home), \
                redirect_stdout(stdout), redirect_stderr(stderr):
            code = evidence_client.main(list(argv))
        return code, stdout.getvalue(), stderr.getvalue()

    def test_authority_prints_one_word(self) -> None:
        self.assertEqual((0, "notes\n"), self.main("authority")[:2])
        self.configure()
        self.answer("garbage")
        code, stdout, stderr = self.main("authority")
        self.assertEqual((0, "paused\n"), (code, stdout))
        self.assertIn("authority paused", stderr)

    def test_verify_prints_the_accepted_cells_and_writes_the_rejections(self) -> None:
        self.answer(json.dumps(DECISION))
        rejected = self.directory / "rejected.json"
        code, stdout, _ = self.main("verify", "--plan", "p.json", "--base", "a", "--head", "b",
                                    "--rejections", str(rejected))
        self.assertEqual(0, code)
        self.assertEqual(DECISION["accepted"], json.loads(stdout))
        self.assertTrue(rejected.is_file())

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
