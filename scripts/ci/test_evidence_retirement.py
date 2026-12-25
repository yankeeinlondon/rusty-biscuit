"""Protected retirement admission against fake GitHub runs and artifacts."""

import argparse
import os
import shutil
import subprocess
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import evidence_retirement as retirement
from evidence_cutover import REPO, REPO_ID, Refusal, write
from workflow_reading import job_run_steps

HEAD = "a" * 40
INVENTORY_RUN = 12
PROOFS = {"active_legacy_callers": 0, "comparison_run_id": 10, "recovery_run_id": 11}


class RetirementAdmissionTests(unittest.TestCase):
    def attributes(self):
        identity = {"id": REPO_ID, "full_name": REPO}
        return {"id": INVENTORY_RUN, "path": retirement.WORKFLOW, "head_branch": "main",
                "head_sha": HEAD, "event": "workflow_dispatch", "status": "completed",
                "conclusion": "success", "run_attempt": 2,
                "repository": identity, "head_repository": identity}

    def fake_api(self, run):
        def answer(route):
            if route == f"actions/runs/{INVENTORY_RUN}":
                return run
            self.assertEqual(route, "actions/runs/12/attempts/2/jobs")
            return {"jobs": [{"name": "Protected retirement (inventory)", "head_sha": HEAD,
                              "conclusion": "success", "run_id": INVENTORY_RUN, "run_attempt": 2}]}
        return answer

    def test_only_exact_successful_nonfork_inventory_is_admitted(self):
        for field, value in (("head_sha", "b" * 40), ("path", retirement.RECOVERY),
                             ("run_attempt", "2"), ("conclusion", "failure"),
                             ("head_repository", {"id": 99, "full_name": REPO})):
            with self.subTest(field=field):
                with patch.object(retirement, "api", self.fake_api(self.attributes() | {field: value})):
                    with patch.object(retirement, "command") as command:
                        with self.assertRaises(Refusal):
                            retirement.admit_inventory(INVENTORY_RUN, HEAD, PROOFS, Path("."))
                        command.assert_not_called()

    def test_inventory_round_trip_checks_digest_before_apply(self):
        control = b'{"kind":"worker_store_retirement_inventory"}\n'
        receipt = retirement.receipt(HEAD, "inventory", INVENTORY_RUN, 2, PROOFS, control)

        def download(*args):
            self.assertEqual(args[:-1], ("gh", "run", "download", "12", "--repo", REPO,
                                         "--name", "retirement-inventory-2", "--dir"))
            directory = Path(args[-1])
            (directory / "inventory.json").write_bytes(data)
            write(directory / "receipt.json", receipt)

        with tempfile.TemporaryDirectory() as tmp:
            with patch.object(retirement, "api", self.fake_api(self.attributes())):
                with patch.object(retirement, "command", download):
                    data = control
                    path = retirement.admit_inventory(INVENTORY_RUN, HEAD, PROOFS, Path(tmp))
                    self.assertEqual(path.read_bytes(), control)
                    data = control.replace(b"retirement", b"REPLACED")
                    with self.assertRaisesRegex(Refusal, "inventory digest"):
                        retirement.admit_inventory(INVENTORY_RUN, HEAD, PROOFS, Path(tmp))

    def test_shipped_apply_dispatch_refuses_without_inventory_before_any_receipt(self):
        root = Path(__file__).resolve().parents[2]
        workflow = root / ".github/workflows/evidence-retirement.yml"
        step, = job_run_steps(workflow, "operation")
        self.assertEqual(step.name, "Run retirement operation")
        bash = shutil.which("bash")
        self.assertIsNotNone(bash, "the declared Ubuntu companion supplies Bash")
        with tempfile.TemporaryDirectory() as tmp:
            env = {**os.environ, "OPERATION": "apply", "EXPECTED_MAIN": HEAD,
                   "INVENTORY_RUN_ID": "", "RUNNER_TEMP": tmp}
            result = subprocess.run([bash, "-c", step.script], cwd=root, env=env,
                                    stdin=subprocess.DEVNULL, capture_output=True, text=True, check=False)
            self.assertEqual(1, result.returncode, result.stderr)
            self.assertIn("inventory-run-id", result.stderr)
            self.assertFalse((Path(tmp) / "retirement").exists())

    def test_main_move_between_verify_and_apply_sends_no_deletion_command(self):
        with tempfile.TemporaryDirectory() as tmp:
            args = argparse.Namespace(operation="apply", expected_main=HEAD,
                                      inventory_run_id=12, output=Path(tmp) / "output")
            with (
                patch.dict(os.environ, GITHUB_RUN_ID="13", GITHUB_RUN_ATTEMPT="3"),
                patch.object(retirement, "admit", side_effect=[None, Refusal("main moved")]),
                patch.object(retirement, "prerequisites", return_value=PROOFS),
                patch.object(retirement, "admit_inventory", return_value=Path(tmp) / "inventory.json"),
                patch.object(retirement, "command") as command,
            ):
                with self.assertRaisesRegex(Refusal, "main moved"):
                    retirement.execute(args)
                self.assertEqual(command.call_count, 1)
                self.assertEqual(command.call_args.args[:4], ("evidence-client", "operator",
                                                              "retire-worker-store", "verify"))
                self.assertFalse((args.output / "receipt.json").exists())


if __name__ == "__main__":
    unittest.main()
