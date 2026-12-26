"""Test the protected cutover CLI and the provenance it requires for writes."""

import copy
import contextlib
import io
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import evidence_cutover as cutover

HEAD = "a" * 40
OTHER = "b" * 40
REPO = {"id": cutover.REPO_ID, "full_name": cutover.REPO}
RUN = {
    "id": 123, "path": cutover.WORKFLOW, "head_branch": "main", "head_sha": HEAD,
    "event": "workflow_dispatch", "status": "completed", "conclusion": "success",
    "repository": REPO, "head_repository": REPO, "run_attempt": 2,
}
JOB = {
    "name": "Protected cutover (inventory)", "head_sha": HEAD, "run_id": 123,
    "run_attempt": 2, "conclusion": "success",
}
SETUP = {
    "kind": "evidence_setup_receipt", "schema_version": 1, "repository_id": cutover.REPO_ID,
    "repository": cutover.REPO, "bucket": cutover.BUCKET, "storage_class": "Standard",
    "private": True, "main": HEAD, "account_fingerprint": cutover.digest(b"a" * 32),
    "lifecycle": {"id": "rb-superseded-grace", "prefix": "rb/superseded/", "days": 14},
    "environments": {"client-bootstrap": 1, cutover.ENVIRONMENT: 2},
    "inbox_ruleset": 34, "capabilities": dict.fromkeys(cutover.CAPABILITIES, "proven"),
    "monthly_growth_bytes": dict.fromkeys(cutover.GROWTH_CLASSES, 10),
    "growth_basis": "last month's measured sizes at the recorded sweep cadence",
}


class CutoverTests(unittest.TestCase):
    def test_dispatch_refuses_bad_inputs_before_executing(self):
        control = ["--operation", "compare", "--expected-main", HEAD, "--output", "unused",
                   "--inventory-run-id", "123", "--import-run-id", "124"]
        invoked = []
        self.assertEqual(cutover.main(control, invoked.append), 0)
        self.assertEqual((invoked[0].inventory_run_id, invoked[0].import_run_id), (123, 124))
        cases = [
            ("expected-main", "aaaa", "/main"),
            ("inventory-run-id", "0", "--inventory-run-id"),
            ("import-run-id", "", "--import-run-id"),
            ("import-run-id", "1;2", "--import-run-id"),
        ]
        for key, invalid, _ in cases:
            with self.subTest(key=key, value=invalid), contextlib.redirect_stderr(io.StringIO()) as out:
                args = control.copy()
                args[args.index(f"--{key}") + 1] = invalid
                self.assertEqual(cutover.main(args, invoked.append), 1)
                self.assertIn(key, out.getvalue())
        self.assertEqual(len(invoked), 1)

    def test_run_and_attempt_provenance_bound_before_artifact_download(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            receipt = {"kind": "evidence_cutover_receipt", "schema_version": 1, "run_id": 123,
                       "attempt": 2, "head": HEAD, "operation": "inventory",
                       "repository_id": cutover.REPO_ID, "environment": cutover.ENVIRONMENT}
            cutover.write(root / "receipt.json", receipt)
            with patch.object(cutover, "api", side_effect=[RUN, {"jobs": [JOB]}]), \
                 patch.object(cutover, "command") as subprocess:
                self.assertEqual(cutover.receipt_from(123, "inventory", HEAD, root), receipt)
                self.assertIn("cutover-inventory-2", subprocess.call_args.args)
            for field, invalid in {"path": ".github/workflows/ci.yml", "event": "push",
                                   "head_branch": "feature", "head_sha": OTHER, "status": "in_progress",
                                   "conclusion": "failure", "repository": {"id": 5},
                                   "head_repository": {"id": 5}, "run_attempt": None}.items():
                with self.subTest(field=field), patch.object(cutover, "api", return_value={**RUN, field: invalid}), \
                     patch.object(cutover, "command") as subprocess:
                    with self.assertRaisesRegex(cutover.Refusal, field):
                        cutover.receipt_from(123, "inventory", HEAD, root)
                    subprocess.assert_not_called()
            with patch.object(cutover, "api", side_effect=[RUN, {"jobs": [{**JOB, "run_attempt": 1}]}]), \
                 patch.object(cutover, "command") as subprocess:
                with self.assertRaisesRegex(cutover.Refusal, "run_attempt"):
                    cutover.receipt_from(123, "inventory", HEAD, root)
                subprocess.assert_not_called()
            cutover.write(root / "receipt.json", {**receipt, "environment": "client-bootstrap"})
            with patch.object(cutover, "api", side_effect=[RUN, {"jobs": [JOB]}]), patch.object(cutover, "command"):
                with self.assertRaisesRegex(cutover.Refusal, "environment"):
                    cutover.receipt_from(123, "inventory", HEAD, root)

    def test_setup_receipt_matches_exact_bytes_identities_and_proven_capabilities(self):
        def check(value):
            data = json.dumps(value).encode()
            return cutover.setup_receipt(data, cutover.digest(data))

        self.assertEqual(check(SETUP), SETUP)
        for key, variants in {
            "main": [None, 5, "", OTHER[:8]], "account_fingerprint": [None, 5, "", HEAD],
            "repository_id": [None, "1131837348", 0], "private": [None, 1, False],
            "lifecycle": [None, [], {}, {**SETUP["lifecycle"], "days": 15}],
            "environments": [None, [], {}, {"evidence-operator": 1, "client-bootstrap": 1}],
            "inbox_ruleset": [None, "1", 0],
            "monthly_growth_bytes": [None, [], {}, {**SETUP["monthly_growth_bytes"], "conflicts": True}],
            "growth_basis": [None, " ", 1],
            "capabilities": [None, 1, {"analytics": "proven"}, {},
                             {**SETUP["capabilities"], "metrics_reader": "configured"}],
        }.items():
            for invalid in variants:
                with self.subTest(key=key, invalid=invalid):
                    with self.assertRaisesRegex(cutover.Refusal, key):
                        check({**SETUP, key: invalid})
            missing = copy.copy(SETUP)
            del missing[key]
            with self.assertRaisesRegex(cutover.Refusal, key):
                check(missing)
        for bad in (b'{"a": {"p": 1, "p":2}}', b'{} x', b'\xff', b'{"a": [1,]}'):
            with self.assertRaisesRegex(cutover.Refusal, "setup receipt"):
                cutover.setup_receipt(bad, cutover.digest(bad))
        with self.assertRaisesRegex(cutover.Refusal, "SHA-256 mismatch"):
            cutover.setup_receipt(json.dumps(SETUP).encode(), "a" * 64)

    def test_runtime_writer_checks_the_bucket_and_account_without_serializing_secrets(self):
        env = {"EVIDENCE_R2_ENDPOINT": f"https://{'a' * 32}.r2.cloudflarestorage.com",
               "EVIDENCE_R2_BUCKET": cutover.BUCKET, "EVIDENCE_R2_ACCESS_KEY_ID": "discard",
               "EVIDENCE_R2_SECRET_ACCESS_KEY": "discard-secret"}
        with patch.dict(os.environ, env, clear=True):
            cutover.check_runtime_writer(SETUP)
        for key in env:
            with patch.dict(os.environ, {**env, key: ""}, clear=True):
                with self.assertRaisesRegex(cutover.Refusal, key) as err:
                    cutover.check_runtime_writer(SETUP)
                self.assertNotIn("discard", str(err.exception))
        for key in ("EVIDENCE_R2_ENDPOINT", "EVIDENCE_R2_BUCKET"):
            with patch.dict(os.environ, {**env, key: env[key].replace("a", "b") if key.endswith("ENDPOINT") else env[key] + "-other"}, clear=True):
                with self.assertRaisesRegex(cutover.Refusal, key):
                    cutover.check_runtime_writer(SETUP)

    def test_acceptance_checks_immutable_setup_before_running_exactly_one_writer_check(self):
        payload = json.dumps(SETUP).encode()
        calls = []
        def command(*args, **kwargs):
            calls.append(args)
            if args[:2] == ("git", "show"):
                return payload
            if args == ("just", "test-real"):
                return b"one successful conditional write test"
            if args[:3] == ("evidence-client", "operator", "inventory"):
                return b'{"unreadable":[],"total":{"bytes":10},"storage_allowance_bytes":1000}'
            self.fail(f"unexpected command {args!r}")

        setup_env = {"GITHUB_RUN_ID": "123", "GITHUB_RUN_ATTEMPT": "2"}
        with tempfile.TemporaryDirectory() as directory, patch.dict(os.environ, setup_env), \
             patch.object(cutover, "admit") as admitted, patch.object(cutover, "git"), \
             patch.object(cutover, "verify_setup_resources") as resources, \
             patch.object(cutover, "check_runtime_writer") as writer, patch.object(cutover, "command", command):
            out = Path(directory) / "cutover"
            args = ["--operation", "acceptance", "--expected-main", HEAD,
                    "--setup-receipt-ref", OTHER, "--output", str(out), "--setup-receipt-sha256"]
            with contextlib.redirect_stderr(io.StringIO()) as error:
                self.assertEqual(cutover.main([*args, "c" * 64]), 1)
                self.assertIn("SHA-256 mismatch", error.getvalue())
            resources.assert_not_called()
            writer.assert_not_called()
            self.assertFalse((out / "receipt.json").exists())
            self.assertEqual(cutover.main([*args, cutover.digest(payload)]), 0)
            resources.assert_called_once_with(SETUP)
            writer.assert_called_once_with(SETUP)
            self.assertEqual(calls.count(("just", "test-real")), 1)
            self.assertTrue(all(call.args == (HEAD, "notes") for call in admitted.call_args_list))
            receipt = cutover.source_receipt(out / "receipt.json", "acceptance", 123, 2, HEAD)
            self.assertEqual(receipt["conditional_write"]["prefix"], "rb/acceptance/123/")
            self.assertEqual(cutover.read(out / "capacity.json")["projection"]["projected_bytes"], 60)

    def test_inventory_pins_plan_bytes_head_and_final_note_refs(self):
        body = json.dumps({"head": HEAD}).encode()
        refs = {"refs/notes/ci-local/ubuntu-latest": OTHER}
        receipt = {"head": HEAD, "note_refs": refs, "plan_sha256": cutover.digest(body)}
        cutover.inventory_binding(receipt, HEAD, body, refs)
        for key, args in {"head": (OTHER, body, refs), "plan_sha256": (HEAD, body + b"\n", refs),
                          "note_refs": (HEAD, body, {})}.items():
            with self.subTest(key=key), self.assertRaisesRegex(cutover.Refusal, key):
                cutover.inventory_binding(receipt, *args)

    def test_budget_projection_includes_each_class_and_alerts_at_seventy_percent(self):
        inventory = {"total": {"bytes": 650}, "storage_allowance_bytes": 1000, "unreadable": []}
        forecast = cutover.project_capacity(inventory, SETUP)
        self.assertEqual(forecast["projected_bytes"], 700)
        self.assertEqual(forecast["state"], "alert")
        inventory["total"]["bytes"] -= 1
        self.assertEqual(cutover.project_capacity(inventory, SETUP)["state"], "ok")
        inventory["unreadable"] = ["rb/main/missing"]
        with self.assertRaisesRegex(cutover.Refusal, "incomplete"):
            cutover.project_capacity(inventory, SETUP)

    def test_inventory_refuses_undrained_hosted_publishers(self):
        with patch.object(cutover, "api", return_value={"workflow_runs": [], "total_count": 0}):
            cutover.require_drained_publishers(HEAD)
        old_run = {"head_sha": OTHER, "event": "push", "id": 27}
        with patch.object(cutover, "api", return_value={"workflow_runs": [old_run], "total_count": 1}):
            with self.assertRaisesRegex(cutover.Refusal, "CI run 27"):
                cutover.require_drained_publishers(HEAD)

    def test_comparison_records_pass_and_blocker_differences(self):
        cell = {"package": "evidence-client", "environment": "macos-latest", "gate": "L1"}
        accepted = {**cell, "origin": "local", "evidence": {"commit": HEAD, "observation": "pass-id"}}
        self.assertEqual(cutover.settle_comparison([accepted], [], {"accepted": [accepted], "blocked": []})["unexplained"], 0)
        changed = {**accepted, "evidence": {"commit": HEAD, "observation": "another-pass-id"}}
        self.assertEqual(cutover.settle_comparison([accepted], [], {"accepted": [changed], "blocked": []})["unexplained"], 2)
        result = cutover.settle_comparison([accepted], [], {"accepted": [], "blocked": [cell]})
        self.assertEqual(result["unexplained"], 2)
        self.assertEqual(result["differences"]["blocked"]["r2_only"], [tuple(cell.values())])

    def test_shipped_dispatch_keeps_write_credentials_on_the_protected_operations(self):
        workflow = (Path(__file__).resolve().parents[2] / cutover.WORKFLOW).read_text(encoding="utf-8")
        self.assertIn(f"environment: {cutover.ENVIRONMENT}", workflow)
        self.assertIn("options: [" + ", ".join(cutover.OPERATIONS) + "]", workflow)
        guarded = workflow.split("- name: Run the protected write")[1]
        self.assertIn("if: inputs.operation == 'acceptance' || inputs.operation == 'import'", guarded)
        self.assertIn("EVIDENCE_R2_SECRET_ACCESS_KEY:", guarded)
        self.assertNotIn("EVIDENCE_R2_SECRET_ACCESS_KEY:", workflow.split("- name: Run the protected write")[0])
        self.assertNotIn("CLOUDFLARE_API_TOKEN:", workflow)


if __name__ == "__main__":
    unittest.main()
