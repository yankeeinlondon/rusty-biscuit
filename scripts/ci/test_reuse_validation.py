#!/usr/bin/env python3
"""Regression tests for the boundary that decides whether expensive CI runs."""
from __future__ import annotations

import copy
import io
import json
import os
import subprocess
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest.mock import Mock, patch

import reuse_validation
import schema
from reuse_validation import (
    certification_document, check_validation, count_audits, find_validation, main,
    nightly_anchors_summary, pending_waiter, proof_digest, record_receipt, resolve_anchors, run_receipt_digest,
    superseded, validate_run_receipt,
)

REPO = "owner/repo"
BASE, HEAD, MERGE, TREE = (c * 40 for c in "abcd")
RECEIPT = f"ci-validation-v2-{TREE}-{BASE}-{HEAD}"
PR = {
    "number": 70, "merged_at": "2026-09-08T00:00:00Z",
    "merge_commit_sha": MERGE,
    "base": {"sha": BASE, "ref": "main", "repo": {"full_name": REPO}},
    "head": {"sha": HEAD},
}
RUN = {
    "id": 295, "run_attempt": 2, "event": "pull_request", "path": ".github/workflows/ci.yml",
    "head_sha": HEAD, "status": "completed", "conclusion": "success",
    "repository": {"full_name": REPO}, "pull_requests": [{"number": 70}],
}


#: What a plan says of a Linux lint: which other systems' lint may stand for it.
PORTABLE = {"macos-latest": {"state": "eligible"}, "windows-latest": {"state": "eligible"}}
LINUX_ONLY = {name: {"state": "refused", "reason": "cfg(target_os = \"linux\")"} for name in PORTABLE}


def lint_cell(package: str, native_lint: object = LINUX_ONLY, **members: object) -> dict:
    return {"package": package, "environment": "ubuntu-latest", "gate": "lint", "execution": "execute",
            "native_lint": native_lint, **members}


def written_receipt(reduced=(), lint=(), *, plan=None, run_id: int = 295, attempt: int = 2) -> dict:
    """The document the real writer makes for the merged pull request's run."""
    if plan is None:
        plan = {"schema_version": 14, "head": HEAD, "reduced_packages": list(reduced),
                "cells": [lint_cell(package) for package in lint]}
    with patch("reuse_validation.git_revision", side_effect=[HEAD, TREE]):
        return record_receipt({"pull_request": PR}, plan, run_id, attempt)[1]


def resealed(document: dict, **edits) -> dict:
    """`document` with `edits` and the digest that matches them."""
    document = {**document, **edits}
    return {**document, "digest": run_receipt_digest(document)}


def zip_of(*members: tuple[str, bytes]) -> bytes:
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, "w") as archive:
        for name, data in members:
            archive.writestr(name, data)
    return buffer.getvalue()


class ValidationTests(unittest.TestCase):
    def setUp(self) -> None:
        self.pr = copy.deepcopy(PR)
        self.run = copy.deepcopy(RUN)
        self.artifact = {"name": RECEIPT, "expired": False, "id": 7}
        self.document = written_receipt()
        downloads = patch("reuse_validation.download_run_receipt", side_effect=lambda _repo, _id: self.document)
        self.download = downloads.start()
        self.addCleanup(downloads.stop)
        self.api = Mock(side_effect=lambda endpoint: self.response(endpoint))

    def response(self, endpoint: str):
        if "/commits/" in endpoint:
            return [self.pr]
        if "/workflows/ci.yml/runs?" in endpoint:
            return {"workflow_runs": [self.run]}
        if "/artifacts?" in endpoint:
            return {"artifacts": [self.artifact]}
        self.fail(f"unexpected API request: {endpoint}")

    def find(self, **kwargs):
        return find_validation(REPO, MERGE, kwargs.get("before", BASE),
                               kwargs.get("tree", TREE), self.api)[0]

    def test_matching_merge_reuses_successful_pr_run(self) -> None:
        self.assertEqual(self.find(), "295")
        self.assertIn(f"head_sha={HEAD}", self.api.call_args_list[1].args[0])
        self.assertIn(f"name={RECEIPT}", self.api.call_args_list[2].args[0])

    def test_different_tree_or_integration_base_runs_ci(self) -> None:
        for changed in ({"tree": "e" * 40}, {"before": "f" * 40}):
            with self.subTest(changed=changed):
                self.assertEqual(self.find(**changed), "")

    def test_direct_push_and_wrong_pr_associations_run_ci(self) -> None:
        for change in (
            {"merged_at": None}, {"merge_commit_sha": HEAD},
            {"base": {"ref": "feature", "repo": {"full_name": REPO}}},
            {"base": {"ref": "main", "repo": {"full_name": "other/repo"}}},
        ):
            with self.subTest(change=change):
                self.pr = {**copy.deepcopy(PR), **change}
                self.assertEqual(self.find(), "")

    def test_untrusted_or_unsuccessful_runs_cannot_supply_receipts(self) -> None:
        for change in (
            {"event": "push"}, {"path": ".github/workflows/other.yml"},
            {"head_sha": MERGE}, {"repository": {"full_name": "other/repo"}},
            {"status": "in_progress"}, {"status": "queued"},
            {"conclusion": "failure"}, {"conclusion": "cancelled"},
            {"conclusion": "skipped"}, {"conclusion": None},
        ):
            with self.subTest(change=change):
                self.run = {**copy.deepcopy(RUN), **change}
                self.assertEqual(self.find(), "")

    def test_run_level_pr_associations_are_not_required(self) -> None:
        # GitHub can return an empty pull_requests array for a run even when
        # the commit endpoint authoritatively identifies the merged PR.
        self.run["pull_requests"] = []
        self.assertEqual(self.find(), "295")

    def test_newer_failed_run_cannot_resurrect_old_success(self) -> None:
        self.api.side_effect = [
            [PR], {"workflow_runs": [RUN, {**RUN, "id": 296, "conclusion": "failure"}]},
        ]
        self.assertEqual(self.find(), "")
        self.assertEqual(self.api.call_count, 2)

    def test_an_unfinished_pr_run_is_awaited_and_then_reused(self) -> None:
        pending = {**RUN, "status": "in_progress", "conclusion": None}
        self.api.side_effect = [
            [PR], {"workflow_runs": [{**pending, "status": "queued"}]},
            {"workflow_runs": [pending]}, {"workflow_runs": [RUN]},
            {"artifacts": [self.artifact]},
        ]
        waits = Mock(return_value=True)
        run = find_validation(REPO, MERGE, BASE, TREE, self.api, waits).run_id
        self.assertEqual(run, "295")
        self.assertEqual(waits.call_count, 2)

    def test_an_awaited_run_that_fails_runs_ci(self) -> None:
        self.api.side_effect = [
            [PR], {"workflow_runs": [{**RUN, "status": "in_progress", "conclusion": None}]},
            {"workflow_runs": [{**RUN, "conclusion": "failure"}]},
        ]
        self.assertEqual(find_validation(REPO, MERGE, BASE, TREE, self.api, Mock(return_value=True))[0], "")

    def test_an_unfinished_run_past_the_wait_budget_runs_ci(self) -> None:
        self.api.side_effect = [
            [PR], {"workflow_runs": [{**RUN, "status": "in_progress", "conclusion": None}]},
        ]
        waits = Mock(return_value=False)
        run, reason = find_validation(REPO, MERGE, BASE, TREE, self.api, waits)[:2]
        self.assertEqual(run, "")
        self.assertIn("not completed", reason)
        waits.assert_called_once()
        self.assertEqual(self.api.call_count, 2)

    def test_missing_expired_and_old_protocol_receipts_run_ci(self) -> None:
        for artifact in ({}, {"name": RECEIPT, "expired": True, "id": 7},
                         {"name": RECEIPT.replace("v2", "v1"), "expired": False, "id": 7}):
            with self.subTest(artifact=artifact):
                self.artifact = artifact
                self.assertEqual(self.find(), "")
        self.download.assert_not_called()

    def validate(self) -> reuse_validation.Validation:
        return find_validation(REPO, MERGE, BASE, TREE, self.api)

    def test_a_matching_receipt_names_the_packages_to_restore(self) -> None:
        for reduced in ([], ["alpha", "beta"]):
            with self.subTest(reduced=reduced):
                self.document = written_receipt(reduced)
                found = self.validate()
                self.assertEqual(("295", tuple(reduced), self.document["digest"]),
                                 (found.run_id, found.reduced_packages, found.digest))
        self.download.assert_called_with(REPO, 7)

    def test_a_receipt_from_an_earlier_attempt_of_the_run_counts(self) -> None:
        # A rerun of failed jobs does not plan again.
        self.document = written_receipt(attempt=1)
        self.assertEqual("295", self.validate().run_id)

    def test_a_receipt_that_is_not_this_runs_grants_nothing_and_says_why(self) -> None:
        other = "e" * 40
        good = written_receipt(["alpha"])
        for name, document, named in (
            ("edited list", {**good, "reduced_packages": []}, "digest"),
            ("another tree", resealed(good, tree=other), "tree"),
            ("another base", resealed(good, base=other), "base"),
            ("another head", resealed(good, head=other), "head"),
            ("another run", written_receipt(["alpha"], run_id=294), "run_id"),
            ("a later attempt", written_receipt(["alpha"], attempt=3), "attempt"),
            ("another generation", resealed(good, schema_version=3), "schema_version"),
        ):
            with self.subTest(name):
                self.document = document
                found = self.validate()
                self.assertEqual(("", (), ""), (found.run_id, found.reduced_packages, found.digest))
                self.assertIn(f"run receipt {named}", found.reason)

    def test_a_run_without_an_attempt_number_grants_nothing(self) -> None:
        del self.run["run_attempt"]
        self.assertEqual("", self.validate().run_id)

    def test_two_live_receipts_of_one_name_grant_nothing(self) -> None:
        self.api.side_effect = [[PR], {"workflow_runs": [RUN]}, {"artifacts": [self.artifact, {**self.artifact, "id": 8}]}]
        found = self.validate()
        self.assertEqual("", found.run_id)
        self.assertIn("2 live receipts", found.reason)

    def test_an_unreadable_receipt_runs_ci_and_says_why(self) -> None:
        self.download.side_effect = ValueError("duplicate key 'tree'")
        with patch("reuse_validation.git_revision", side_effect=[MERGE, TREE]):
            found = check_validation("push", "refs/heads/main", {"before": BASE}, REPO, MERGE, self.api)
        self.assertEqual("", found.run_id)
        self.assertIn("duplicate key 'tree'", found.reason)

    def test_empty_api_results_run_ci(self) -> None:
        for responses in ([[]], [[PR], {"workflow_runs": []}],
                          [[PR], {"workflow_runs": [RUN]}, {"artifacts": []}]):
            with self.subTest(responses=responses):
                self.api.side_effect = responses
                self.assertEqual(self.find(), "")

    def test_new_branch_does_not_query_github(self) -> None:
        self.assertEqual(self.find(before="0" * 40), "")
        self.api.assert_not_called()

    def test_api_and_git_errors_fall_back_to_normal_ci(self) -> None:
        for error in (PermissionError(), subprocess.TimeoutExpired("gh", 15),
                      json.JSONDecodeError("bad response", "", 0), KeyError("missing")):
            with self.subTest(error=error), patch(
                "reuse_validation.git_revision", side_effect=[MERGE, TREE]
            ):
                self.api.side_effect = error
                run, reason = check_validation(
                    "push", "refs/heads/main", {"before": BASE}, REPO, MERGE, self.api,
                )[:2]
                self.assertEqual(run, "")
                self.assertIn("could not be verified", reason)
        with patch("reuse_validation.git_revision", side_effect=OSError()):
            self.assertEqual(check_validation(
                "push", "refs/heads/main", {"before": BASE}, REPO, MERGE, self.api,
            )[0], "")

    def test_manual_pr_and_other_branch_runs_never_reuse(self) -> None:
        with patch("reuse_validation.git_revision") as git:
            for event, ref in (("workflow_dispatch", "refs/heads/main"),
                               ("pull_request", "refs/pull/70/merge"),
                               ("push", "refs/heads/feature")):
                self.assertEqual(check_validation(event, ref, {}, REPO, MERGE, self.api)[0], "")
            git.assert_not_called()
            self.api.assert_not_called()

    def test_wrong_checkout_runs_ci_without_querying_github(self) -> None:
        with patch("reuse_validation.git_revision", return_value=HEAD):
            self.assertEqual(check_validation(
                "push", "refs/heads/main", {"before": BASE}, REPO, MERGE, self.api,
            )[0], "")
        self.api.assert_not_called()


class PendingWaiterTests(unittest.TestCase):
    def test_a_spent_budget_stops_waiting_without_sleeping(self) -> None:
        with patch("reuse_validation.time.sleep") as sleep:
            self.assertFalse(pending_waiter(0)())
            sleep.assert_not_called()

    def test_each_wait_sleeps_at_most_one_interval(self) -> None:
        with patch("reuse_validation.time.sleep") as sleep:
            self.assertTrue(pending_waiter(10, interval=60)())
            self.assertLessEqual(sleep.call_args.args[0], 60)


class ReceiptTests(unittest.TestCase):
    PLAN = {"schema_version": 14, "head": HEAD, "reduced_packages": [], "cells": []}

    def test_receipt_records_the_tree_of_the_pr_head_checkout(self) -> None:
        with patch("reuse_validation.git_revision", side_effect=[HEAD, TREE]):
            name, document = record_receipt({"pull_request": PR}, self.PLAN, 295, 1)
        self.assertEqual(RECEIPT, name)
        self.assertEqual((TREE, BASE, HEAD), (document["tree"], document["base"], document["head"]))

    def test_receipt_rejects_a_checkout_that_is_not_the_pr_head(self) -> None:
        # GitHub's synthetic merge is what `pull_request` checks out by default;
        # `ci.yml` overrides that with the head, and a receipt from any other
        # revision would name a tree this run did not test.
        for checkout in (MERGE, BASE):
            with self.subTest(checkout=checkout), patch(
                "reuse_validation.git_revision", return_value=checkout
            ):
                with self.assertRaises(ValueError):
                    record_receipt({"pull_request": PR}, self.PLAN, 295, 1)

    def test_a_plan_that_could_not_narrow_reduces_nothing(self) -> None:
        for version in (10, 11, 12, 13):
            with self.subTest(version=version):
                document = written_receipt(plan={"schema_version": version, "head": HEAD})
                self.assertEqual(([], []), (document["reduced_packages"], document["lint_packages"]))

    def test_a_plan_that_does_not_say_what_it_narrowed_records_nothing(self) -> None:
        def without(field: str) -> dict:
            return {key: value for key, value in self.PLAN.items() if key != field}

        for name, plan, named in (
            ("not an object", [], "object"),
            ("no version", without("schema_version"), "schema_version"),
            ("boolean version", {**self.PLAN, "schema_version": True}, "schema_version"),
            ("unreadable version", {**self.PLAN, "schema_version": 99}, "schema_version"),
            ("no head", without("head"), "head"),
            ("another head", {**self.PLAN, "head": BASE}, "head"),
            ("no list", without("reduced_packages"), "reduced_packages"),
            ("null list", {**self.PLAN, "reduced_packages": None}, "reduced_packages"),
            ("a bad element", {**self.PLAN, "reduced_packages": ["alpha", 3]}, "reduced_packages[1]"),
            ("no cells", without("cells"), "cells"),
            ("null cells", {**self.PLAN, "cells": None}, "cells"),
            ("a cell that is no object", {**self.PLAN, "cells": [7]}, "cells"),
            ("a list its generation lacks", {**self.PLAN, "schema_version": 13}, "reduced_packages"),
        ):
            with self.subTest(name), self.assertRaises(ValueError) as refused:
                written_receipt(plan=plan)
            self.assertIn(named, str(refused.exception), name)

    def test_a_lint_another_environment_supplied_is_work_the_push_restores(self) -> None:
        def lint(package: str, **members: object) -> dict:
            return {"package": package, "environment": "ubuntu-latest", "gate": "lint", **members}

        plan = {**self.PLAN, "reduced_packages": ["delta"], "cells": [
            lint("whole", evidence={"outcome": "pass", "supplied_by": "macos-latest"}),
            lint("partial", clippy_evidence={"outcome": "pass", "supplied_by": "windows-latest"}),
            lint("linux", evidence={"outcome": "pass"}),
            lint("executed", execution="execute", native_lint=PORTABLE),
            lint("delta", evidence={"outcome": "pass", "supplied_by": "macos-latest"}),
        ]}
        written = written_receipt(plan=plan)
        self.assertEqual((["delta", "partial", "whole"], []), (written["reduced_packages"], written["lint_packages"]))

    def test_a_lint_no_other_system_may_stand_for_runs_again_after_the_merge(self) -> None:
        def one_refused(supplier: str) -> dict:
            return {**PORTABLE, supplier: LINUX_ONLY[supplier]}

        supplied = {"outcome": "pass", "supplied_by": "macos-latest"}
        for name, cell, listed in (
            ("both systems refused", lint_cell("alpha"), True),
            ("only macOS refused", lint_cell("alpha", one_refused("macos-latest")), True),
            ("only Windows refused", lint_cell("alpha", one_refused("windows-latest")), True),
            ("no verdict", lint_cell("alpha", None), True),
            ("an empty verdict", lint_cell("alpha", {}), True),
            ("a verdict of another shape", lint_cell("alpha", {"macos-latest": "eligible"}), True),
            ("an unknown state", lint_cell("alpha", {"macos-latest": {"state": "maybe"}}), True),
            ("portable", lint_cell("alpha", PORTABLE), False),
            ("only its other checks run", lint_cell("alpha", companions_only=True), False),
            ("Linux's own evidence", lint_cell("alpha", execution="reuse", evidence={"outcome": "pass"}), False),
            ("another gate", lint_cell("alpha", gate="L1"), False),
            ("another environment", lint_cell("alpha", environment="macos-latest"), False),
        ):
            with self.subTest(name):
                written = written_receipt(plan={**self.PLAN, "reduced_packages": [], "cells": [cell]})
                self.assertEqual([], written["reduced_packages"])
                self.assertEqual(["alpha"] if listed else [], written["lint_packages"])
        with self.subTest("restored in full anyway"):
            written = written_receipt(plan={**self.PLAN, "reduced_packages": ["alpha"], "cells": [
                lint_cell("beta"), lint_cell("alpha"),
                lint_cell("gamma", one_refused("windows-latest"), execution="reuse", evidence=supplied),
            ]})
            self.assertEqual(["alpha", "gamma"], written["reduced_packages"])
            self.assertEqual(["beta"], written["lint_packages"])

    def run_record(self, root: Path, plan: str) -> dict[str, str]:
        """`record` run for real in `root` for run 295, attempt 2; its outputs."""
        (root / "event.json").write_text(json.dumps({"pull_request": PR}), encoding="utf-8")
        (root / "plan.json").write_text(plan, encoding="utf-8")
        (root / "output").write_text("", encoding="utf-8")
        environment = {
            "GITHUB_EVENT_PATH": str(root / "event.json"), "GITHUB_OUTPUT": str(root / "output"),
            "GITHUB_RUN_ID": "295", "GITHUB_RUN_ATTEMPT": "2",
        }
        directory = os.getcwd()
        os.chdir(root)
        try:
            with patch.dict(os.environ, environment), \
                    patch("sys.argv", ["reuse_validation.py", "record", "--plan", "plan.json"]), \
                    patch("reuse_validation.git_revision", side_effect=[HEAD, TREE]):
                main()
        finally:
            os.chdir(directory)
        return dict(line.split("=", 1) for line in (root / "output").read_text(encoding="utf-8").splitlines())

    def test_what_record_writes_check_reads_back(self) -> None:
        for reduced, lint in (([], []), (["alpha", "beta"], []), ([], ["gamma"]), (["alpha"], ["gamma"])):
            with self.subTest(reduced=reduced, lint=lint), tempfile.TemporaryDirectory() as temp:
                root = Path(temp).resolve()
                outputs = self.run_record(root, json.dumps({
                    **self.PLAN, "reduced_packages": reduced, "cells": [lint_cell(package) for package in lint],
                }))
                self.assertEqual({"receipt": RECEIPT}, outputs)
                archive = zip_of(("ci-validation.json", (root / "ci-validation.json").read_bytes()))
                answers = iter([
                    [PR], {"workflow_runs": [RUN]},
                    {"artifacts": [{"name": outputs["receipt"], "expired": False, "id": 7}]},
                ])
                with patch("reuse_validation.git_revision", side_effect=[MERGE, TREE]), \
                        patch("reuse_validation.subprocess.run", return_value=Mock(stdout=archive)):
                    found = check_validation(
                        "push", "refs/heads/main", {"before": BASE}, REPO, MERGE, lambda _endpoint: next(answers),
                    )
                self.assertEqual(
                    ("295", tuple(reduced), tuple(lint)), (found.run_id, found.reduced_packages, found.lint_packages),
                    found.reason,
                )

    def test_a_refused_record_leaves_no_receipt(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp).resolve()
            (root / "ci-validation.json").write_text("stale", encoding="utf-8")
            for plan in ('{"schema_version": 14, "schema_version": 14}', "not json", json.dumps({**self.PLAN, "head": BASE})):
                with self.subTest(plan), self.assertRaises(SystemExit) as refused:
                    self.run_record(root, plan)
                self.assertIn("no receipt is written", str(refused.exception))
                self.assertFalse((root / "ci-validation.json").exists())
                self.assertEqual("", (root / "output").read_text(encoding="utf-8"))

    def test_every_wrong_field_shape_is_refused_by_name(self) -> None:
        good = written_receipt(["alpha", "beta"], ["gamma"])
        self.assertEqual([], validate_run_receipt(good))
        self.assertEqual([], validate_run_receipt(written_receipt()), "an empty list means none")
        for field in good:
            with self.subTest(field, shape="absent"):
                self.assertIn(field, " ".join(validate_run_receipt({k: v for k, v in good.items() if k != field})))
            for wrong in (None, True, 1.5, {}, ""):
                with self.subTest(field, wrong=wrong):
                    edited = {**good, field: wrong}
                    if field != "digest":
                        edited = resealed(edited)
                    self.assertIn(f"run receipt {field}", " ".join(validate_run_receipt(edited)))
        for name, edit, named in (
            ("text identifier", {"run_id": "295"}, "run_id"),
            ("zero attempt", {"attempt": 0}, "attempt"),
            ("short tree", {"tree": "abc"}, "tree"),
            ("uppercase head", {"head": "C" * 40}, "head"),
            ("old generation", {"schema_version": 1}, "schema_version"),
            ("float generation", {"schema_version": 2.0}, "schema_version"),
            ("wrong element", {"reduced_packages": ["alpha", 3]}, "reduced_packages[1]"),
            ("null element", {"reduced_packages": [None, "beta"]}, "reduced_packages[0]"),
            ("empty element", {"reduced_packages": ["", "beta"]}, "reduced_packages[0]"),
            ("lone surrogate", {"reduced_packages": ["alpha\ud800"]}, "reduced_packages[0]"),
            ("every element wrong", {"reduced_packages": [1, 2]}, "reduced_packages[0]"),
            ("unsorted", {"reduced_packages": ["beta", "alpha"]}, "reduced_packages"),
            ("duplicate", {"reduced_packages": ["alpha", "alpha"]}, "reduced_packages"),
            ("text for a list", {"reduced_packages": "alpha"}, "reduced_packages"),
            ("wrong lint element", {"lint_packages": ["gamma", 3]}, "lint_packages[1]"),
            ("unsorted lint", {"lint_packages": ["gamma", "delta"]}, "lint_packages must be sorted"),
            ("in both lists", {"lint_packages": ["beta", "gamma"]}, "lint_packages names 'beta'"),
            ("unknown member", {"extra": 1}, "'extra'"),
        ):
            with self.subTest(name):
                self.assertIn(named, " ".join(validate_run_receipt(resealed(good, **edit))))
        unsealed = {**good, "lint_packages": []}
        self.assertEqual(["run receipt digest does not match its contents"], validate_run_receipt(unsealed))
        for document in (None, [], "text", 2):
            with self.subTest(document=document):
                self.assertEqual(["run receipt must be an object"], validate_run_receipt(document))

    def test_every_wrong_document_shape_is_refused_while_loading(self) -> None:
        member = "ci-validation.json"
        good = schema.canonical(written_receipt(["alpha"])).encode()

        def load(*members: tuple[str, bytes]) -> dict:
            with patch("reuse_validation.subprocess.run", return_value=Mock(stdout=zip_of(*members))):
                return reuse_validation.download_run_receipt(REPO, 7)

        self.assertEqual(written_receipt(["alpha"]), load((member, good)))
        for name, members in (
            ("duplicate key", [(member, good.replace(b'{', b'{"attempt":1,', 1))]),
            ("trailing content", [(member, good + b"{}")]),
            ("NaN", [(member, good.replace(b'"attempt":2', b'"attempt":NaN'))]),
            ("not UTF-8", [(member, good.replace(b"alpha", b"\xff"))]),
            ("over the size limit", [(member, good + b" " * reuse_validation.RUN_RECEIPT_MAX_BYTES)]),
            ("extra member", [(member, good), ("other.json", b"{}")]),
            ("another member", [("other.json", good)]),
            ("no member", []),
        ):
            with self.subTest(name), self.assertRaises(ValueError):
                load(*members)

    def test_the_proof_covers_the_receipt(self) -> None:
        proofs = {
            proof_digest(TREE, BASE, "295", written_receipt(*lists)["digest"])
            for lists in ([], [["alpha"]], [["beta"]], [[], ["alpha"]], [["alpha"], ["beta"]])
        }
        self.assertEqual(5, len(proofs))

    def test_check_writes_reuse_output_and_original_run_link(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            event = root / "event.json"
            event.write_text(json.dumps({"before": BASE}), encoding="utf-8")
            output, summary = root / "output", root / "summary"
            env = {
                "GITHUB_EVENT_PATH": str(event), "GITHUB_SHA": MERGE,
                "GITHUB_EVENT_NAME": "push", "GITHUB_REF": "refs/heads/main",
                "GITHUB_REPOSITORY": REPO, "GITHUB_SERVER_URL": "https://github.com",
                "GITHUB_OUTPUT": str(output), "GITHUB_STEP_SUMMARY": str(summary),
            }
            with patch.dict(os.environ, env), patch("sys.argv", ["reuse_validation.py", "check"]), \
                    patch("reuse_validation.check_validation",
                          return_value=reuse_validation.Validation("295", "Matched.", (), "f" * 64)), \
                    patch("reuse_validation.superseded", side_effect=["", "Replaced.", OSError("no API")]), \
                    patch("reuse_validation.git_revision", return_value=TREE):
                main()
                proof = proof_digest(TREE, BASE, "295", "f" * 64)
                self.assertRegex(proof, r"^[0-9a-f]{64}$")
                self.assertEqual(output.read_text(encoding="utf-8"), f"reuse=true\nrun_id=295\nproof={proof}\nreduced=0\nlint=0\n")
                self.assertIn("https://github.com/owner/repo/actions/runs/295",
                              summary.read_text(encoding="utf-8"))
                for case in ("the previous merge was replaced", "its run could not be read"):
                    with self.subTest(case):
                        output.unlink()
                        main()
                        self.assertEqual(output.read_text(encoding="utf-8"), "reuse=false\nrun_id=\nproof=\nreduced=0\nlint=0\n")

    def run_check(self, root: Path, found: reuse_validation.Validation, *options: str, unproved: str = "") -> tuple[str, str]:
        """`check` run for real over what validation `found`; `(outputs, summary)`."""
        event, output, summary = root / "event.json", root / "output", root / "summary"
        event.write_text(json.dumps({"before": BASE}), encoding="utf-8")
        for path in (output, summary):
            path.write_text("", encoding="utf-8")
        environment = {
            "GITHUB_EVENT_PATH": str(event), "GITHUB_SHA": MERGE,
            "GITHUB_EVENT_NAME": "push", "GITHUB_REF": "refs/heads/main",
            "GITHUB_REPOSITORY": REPO, "GITHUB_SERVER_URL": "https://github.com",
            "GITHUB_OUTPUT": str(output), "GITHUB_STEP_SUMMARY": str(summary),
        }
        with patch.dict(os.environ, environment), patch("sys.argv", ["reuse_validation.py", "check", *options]), \
                patch("reuse_validation.check_validation", return_value=found), \
                patch("reuse_validation.superseded", return_value=unproved), \
                patch("reuse_validation.git_revision", return_value=TREE):
            main()
        return output.read_text(encoding="utf-8"), summary.read_text(encoding="utf-8")

    def test_check_hands_over_the_packages_to_restore_only_when_it_grants_reuse(self) -> None:
        granted = reuse_validation.Validation("295", "Matched.", ("alpha", "beta"), "f" * 64)
        refused = reuse_validation.Validation("", "No receipt.")
        for name, found, unproved, reuse, handed in (
            ("a nonempty list", granted, "", "true", ["alpha", "beta"]),
            ("an empty list", granted._replace(reduced_packages=()), "", "true", None),
            ("no receipt", refused, "", "false", None),
            ("an unproved previous merge", granted, "Replaced.", "false", None),
        ):
            with self.subTest(name), tempfile.TemporaryDirectory() as temp:
                root = Path(temp)
                listed = root / "reduced.json"
                listed.write_text('["stale"]', encoding="utf-8")
                output, summary = self.run_check(root, found, "--reduced-packages-out", str(listed), unproved=unproved)
                self.assertIn(f"reuse={reuse}\n", output)
                self.assertIn(f"reduced={len(handed or [])}\n", output)
                self.assertEqual(handed, json.loads(listed.read_text(encoding="utf-8")) if listed.exists() else None)
                self.assertEqual(bool(handed), "Linux work this push restores: `alpha`, `beta`" in summary)

    def test_check_hands_over_the_packages_to_lint_again(self) -> None:
        both = reuse_validation.Validation("295", "Matched.", ("alpha",), "f" * 64, ("beta",))
        for name, found, unproved, handed in (
            ("both lists", both, "", (["alpha"], ["beta"])),
            ("only lint", both._replace(reduced_packages=()), "", (None, ["beta"])),
            ("an unproved previous merge", both, "Replaced.", (None, None)),
        ):
            with self.subTest(name), tempfile.TemporaryDirectory() as temp:
                root = Path(temp)
                files = (root / "reduced.json", root / "lint.json")
                for file in files:
                    file.write_text('["stale"]', encoding="utf-8")
                output, summary = self.run_check(
                    root, found, "--reduced-packages-out", str(files[0]), "--lint-packages-out", str(files[1]),
                    unproved=unproved,
                )
                read = tuple(json.loads(file.read_text(encoding="utf-8")) if file.exists() else None for file in files)
                self.assertEqual(handed, read)
                self.assertIn(f"reduced={len(handed[0] or [])}\nlint={len(handed[1] or [])}\n", output)
                self.assertEqual(bool(handed[1]), "Linux lint this push runs again: `beta`" in summary)

    def test_check_grants_nothing_when_it_cannot_hand_over_the_packages(self) -> None:
        for reduced, lint, option in (
            (("alpha",), (), None), ((), ("beta",), None),
            (("alpha",), ("beta",), "--reduced-packages-out"), (("alpha",), ("beta",), "--lint-packages-out"),
        ):
            with self.subTest(reduced=reduced, lint=lint, option=option), tempfile.TemporaryDirectory() as temp:
                listed = Path(temp) / "listed.json"
                output, _ = self.run_check(
                    Path(temp), reuse_validation.Validation("295", "Matched.", reduced, "f" * 64, lint),
                    *([option, str(listed)] if option else []),
                )
                self.assertEqual("reuse=false\nrun_id=\nproof=\nreduced=0\nlint=0\n", output)
                self.assertFalse(listed.exists())

    def test_only_a_finished_run_of_the_previous_merge_vouches_for_it(self) -> None:
        def run(identifier: int, status: str = "completed", conclusion: str | None = "success") -> dict:
            return {"id": identifier, "event": "push", "head_sha": BASE, "status": status, "conclusion": conclusion}

        cases = (
            ("success", [run(1)], True),
            ("a failure was still tested", [run(1, conclusion="failure")], True),
            ("replaced while pending", [run(1, conclusion="cancelled")], False),
            ("the newest run decides", [run(1), run(2, conclusion="cancelled")], False),
            ("still running", [run(1, "in_progress", None)], False),
            ("no run", [], False),
            ("another commit's run", [{**run(1), "head_sha": MERGE}], False),
        )
        for name, runs, vouched in cases:
            with self.subTest(name):
                reason = superseded(REPO, BASE, lambda _endpoint: {"workflow_runs": runs})
                self.assertEqual(vouched, reason == "", reason)


WINDOWS, WSL2, LINUX = "windows-latest", "wsl2-ubuntu", "ubuntu-latest"
SCHEDULED = ["schedule", "workflow_dispatch"]
TABLE_NOW = [
    {"name": LINUX, "events": ["pull_request", "push", "workflow_dispatch"]},
    {"name": WINDOWS, "events": SCHEDULED},
    {"name": WSL2, "events": SCHEDULED},
]
#: The table as committed before the move: only WSL2 was scheduled.
TABLE_BEFORE = [
    {"name": LINUX, "events": ["pull_request", "push", "schedule", "workflow_dispatch"]},
    {"name": WINDOWS, "events": ["pull_request", "push", "workflow_dispatch"]},
    {"name": WSL2, "events": SCHEDULED},
]


def contract_of(package: str, gate: str) -> str:
    """A stand-in coverage contract digest, distinct per cell."""
    return schema.identity(f"{package}/{gate}")


def tiny_plan(anchors: list[dict], covered: dict[str, list[tuple[str, str]]] | None = None) -> dict:
    """The few plan fields a certification reads, with a cell per `(package, gate)`.

    Each anchor that names no `required_cells` is given one per cell of its
    environment and per inherited cell, as the planner records them.
    """
    cells = []
    for environment, keys in (covered or {}).items():
        for package, gate in keys:
            cells.append({
                "package": package, "environment": environment, "gate": gate,
                "execution": "execute", "state": "pending",
            })
    for anchor in anchors:
        if not anchor["required_cells"]:
            keys = {
                (cell["package"], cell["gate"])
                for cell in cells if cell["environment"] == anchor["environment"]
            } | {(cell["package"], cell["gate"]) for cell in anchor["inherited_cells"]}
            anchor["required_cells"] = [
                {"package": package, "gate": gate, "contract": contract_of(package, gate)}
                for package, gate in sorted(keys)
            ]
    return {"head": "e" * 40, "cells": cells, "coverage_anchors": anchors,
            "packages": [{"area": "a", "gates": ["L1"]}]}


def anchor_entry(environment: str, **overrides) -> dict:
    entry = {
        "environment": environment, "mode": "full", "anchor": None,
        "reason": "bootstrap-no-run",
        "source": {"kind": "none", "run_id": None, "head": None},
        "policy_delta": [], "inherited_cells": [], "reopened_cells": [], "required_cells": [],
    }
    entry.update(overrides)
    return entry


class NightlyAnchorTests(unittest.TestCase):
    """Each scheduled environment is anchored to the newest successful nightly
    that proved THAT environment, never to a run-wide base."""

    OLDER, NEWER, FOREIGN = ("1" * 40, "2" * 40, "3" * 40)

    def run_record(self, run_id: int, sha: str, **overrides) -> dict:
        return {
            "id": run_id, "event": "schedule", "path": ".github/workflows/ci.yml",
            "head_sha": sha, "head_branch": "main", "status": "completed",
            "conclusion": "success", "repository": {"full_name": REPO}, **overrides,
        }

    def certification(self, environment: str, run: dict, **edits) -> dict:
        """A real recorder-built certification: the control every edit starts from."""
        record = next(e for e in TABLE_NOW if e["name"] == environment)
        plan = tiny_plan([anchor_entry(environment)], {environment: [("pkg", "L1")]})
        document = certification_document(
            plan, environment, run_id=run["id"], attempt=1, head=run["head_sha"],
            tree="9" * 40, table=TABLE_NOW, audits=(1, 1), gate_passed=True,
        )
        self.assertEqual([], schema.validate_certification(document))
        self.assertEqual(schema.policy_digest(record), document["environments_digest"])
        document.update(edits)
        return document

    def resolve(
        self, runs, *, certifications=None, ancestors=None, legacy_table=None,
        audits=("success",), table=None, api_error=None,
    ):
        """Drive `resolve_anchors` with a fake GitHub.

        `certifications` maps (run id, environment) to the document (or a
        callable that raises) downloaded for that artifact; an environment with
        no entry has no artifact for that run.
        """
        certifications = certifications or {}
        ancestors = {self.OLDER, self.NEWER} if ancestors is None else ancestors
        table = TABLE_NOW if table is None else table

        def api(endpoint: str):
            if api_error is not None:
                raise api_error
            if "/workflows/ci.yml/runs?" in endpoint:
                self.assertIn("event=schedule", endpoint)
                self.assertIn("branch=main", endpoint)
                self.assertIn("status=success", endpoint)
                page = int(endpoint.split("&page=")[1])
                size = reuse_validation.NIGHTLY_PAGE_SIZE
                return {"workflow_runs": runs[(page - 1) * size: page * size], "total_count": len(runs)}
            if "/artifacts?name=" in endpoint:
                run_id = int(endpoint.split("/runs/")[1].split("/")[0])
                name = endpoint.split("name=")[1].split("&")[0]
                for (rid, environment), _ in certifications.items():
                    if rid == run_id and name.startswith(f"ci-coverage-v{schema.CERTIFICATION_SCHEMA_VERSION}-{environment}-"):
                        index = [WINDOWS, WSL2, LINUX].index(environment) + 1
                        return {"artifacts": [{"name": name, "expired": False, "id": rid * 100 + index}]}
                return {"artifacts": []}
            if "/jobs?" in endpoint:
                return {"jobs": [
                    {"name": f"area-ci (a{n}) / coverage-audit", "conclusion": result}
                    for n, result in enumerate(audits)
                ]}
            self.fail(f"unexpected API request: {endpoint}")

        def download(repo: str, artifact_id: int):
            run_id, index = divmod(artifact_id, 100)
            environment = [WINDOWS, WSL2, LINUX][index - 1]
            document = certifications[(run_id, environment)]
            if isinstance(document, Exception):
                raise document
            return document

        document = resolve_anchors(
            REPO, table, api, lambda sha: sha in ancestors,
            lambda sha: legacy_table if legacy_table is not None else None, download,
        )
        self.assertEqual([], schema.validate_anchor_input(document))
        return {entry["environment"]: entry for entry in document["anchors"]}

    def test_no_successful_nightly_is_a_bootstrap_for_every_scheduled_environment(self) -> None:
        anchors = self.resolve([])
        self.assertEqual({WINDOWS, WSL2}, set(anchors))
        for entry in anchors.values():
            self.assertEqual(("full", None, "bootstrap-no-run"), (entry["mode"], entry["anchor"], entry["reason"]))

    def test_an_api_failure_is_a_visible_full_scope_fallback_not_a_bootstrap(self) -> None:
        anchors = self.resolve([], api_error=RuntimeError("rate limited"))
        self.assertEqual({"api-failure"}, {entry["reason"] for entry in anchors.values()})
        self.assertEqual({"full"}, {entry["mode"] for entry in anchors.values()})

    def test_a_certified_dual_environment_nightly_anchors_both_environments(self) -> None:
        run = self.run_record(11, self.NEWER)
        anchors = self.resolve(
            [run], certifications={
                (11, WINDOWS): self.certification(WINDOWS, run),
                (11, WSL2): self.certification(WSL2, run),
            },
        )
        for entry in anchors.values():
            self.assertEqual("incremental", entry["mode"])
            self.assertEqual(self.NEWER, entry["anchor"])
            self.assertEqual("certified-ancestor", entry["reason"])
            self.assertEqual(
                [{"package": "pkg", "gate": "L1", "contract": contract_of("pkg", "L1")}],
                entry["covered_cells"],
                "the anchor hands the planner each covered cell's contract",
            )
            self.assertEqual("nightly-certified", entry["source"]["kind"])

    def test_a_legacy_wsl2_only_success_anchors_wsl2_and_leaves_windows_in_full_scope(self) -> None:
        run = self.run_record(10, self.OLDER)
        anchors = self.resolve([run], legacy_table=TABLE_BEFORE)
        self.assertEqual(
            ("incremental", self.OLDER, "legacy-wsl2-ancestor", None),
            tuple(anchors[WSL2][key] for key in ("mode", "anchor", "reason", "covered_cells")),
        )
        self.assertEqual(("full", None, "policy-uncertified"), (
            anchors[WINDOWS]["mode"], anchors[WINDOWS]["anchor"], anchors[WINDOWS]["reason"],
        ))

    def test_a_legacy_run_with_a_skipped_audit_earns_neither_anchor(self) -> None:
        run = self.run_record(10, self.OLDER)
        anchors = self.resolve([run], legacy_table=TABLE_BEFORE, audits=("success", "skipped"))
        self.assertEqual({"policy-uncertified"}, {e["reason"] for e in anchors.values()})
        anchors = self.resolve([run], legacy_table=TABLE_BEFORE, audits=())
        self.assertEqual({"policy-uncertified"}, {e["reason"] for e in anchors.values()}, "no audit at all")

    def test_a_legacy_run_without_readable_policy_provenance_earns_nothing(self) -> None:
        run = self.run_record(10, self.OLDER)
        anchors = self.resolve([run], legacy_table=None)
        self.assertEqual({"policy-uncertified"}, {e["reason"] for e in anchors.values()})

    def test_the_newest_qualifying_ancestor_wins(self) -> None:
        older, newer = self.run_record(10, self.OLDER), self.run_record(11, self.NEWER)
        anchors = self.resolve([older, newer], legacy_table=TABLE_BEFORE)
        self.assertEqual(self.NEWER, anchors[WSL2]["anchor"])
        self.assertEqual(11, anchors[WSL2]["source"]["run_id"])

    def test_failed_incomplete_foreign_and_non_ancestor_runs_never_anchor(self) -> None:
        runs = [
            self.run_record(10, self.OLDER),
            self.run_record(11, self.NEWER, conclusion="failure"),
            self.run_record(12, self.NEWER, status="in_progress", conclusion=None),
            self.run_record(13, self.NEWER, repository={"full_name": "other/repo"}),
            self.run_record(14, self.NEWER, path=".github/workflows/fuzz-nightly.yml"),
            self.run_record(15, self.NEWER, event="workflow_dispatch"),
            self.run_record(16, self.NEWER, head_branch="topic"),
            self.run_record(17, self.FOREIGN),
        ]
        anchors = self.resolve(runs, legacy_table=TABLE_BEFORE)
        self.assertEqual((self.OLDER, 10), (anchors[WSL2]["anchor"], anchors[WSL2]["source"]["run_id"]))

    def test_only_non_ancestor_runs_report_no_qualifying_ancestor(self) -> None:
        anchors = self.resolve([self.run_record(17, self.FOREIGN)], legacy_table=TABLE_BEFORE)
        self.assertEqual({"no-qualifying-ancestor"}, {e["reason"] for e in anchors.values()})

    def test_an_exhausted_search_is_reported_as_such(self) -> None:
        runs = [self.run_record(100 + n, self.FOREIGN) for n in range(3)]
        with patch.object(reuse_validation, "NIGHTLY_PAGE_SIZE", 2), \
                patch.object(reuse_validation, "NIGHTLY_MAX_PAGES", 1):
            anchors = self.resolve(runs)
        self.assertEqual({"search-exhausted"}, {e["reason"] for e in anchors.values()})

    def test_a_qualifying_run_found_before_the_budget_ends_is_not_exhausted(self) -> None:
        runs = [self.run_record(100, self.NEWER), self.run_record(99, self.FOREIGN), self.run_record(98, self.FOREIGN)]
        with patch.object(reuse_validation, "NIGHTLY_PAGE_SIZE", 2), \
                patch.object(reuse_validation, "NIGHTLY_MAX_PAGES", 1):
            anchors = self.resolve(runs, legacy_table=TABLE_BEFORE)
        self.assertEqual("legacy-wsl2-ancestor", anchors[WSL2]["reason"])

    def test_a_run_certified_for_another_environment_is_not_a_legacy_credit(self) -> None:
        # Windows is certified; WSL2 has no certification of that run, so the
        # legacy path (which presumes the run predates certifications) is shut.
        run = self.run_record(11, self.NEWER)
        anchors = self.resolve(
            [run], certifications={(11, WINDOWS): self.certification(WINDOWS, run)},
            legacy_table=TABLE_BEFORE,
        )
        self.assertEqual("certified-ancestor", anchors[WINDOWS]["reason"])
        self.assertEqual(("full", "policy-uncertified"), (anchors[WSL2]["mode"], anchors[WSL2]["reason"]))

    def test_certification_input_matrix_every_edit_loses_the_anchor(self) -> None:
        """One edit per cell of the certification document; the control is credited."""
        run = self.run_record(11, self.NEWER)
        control = self.certification(WSL2, run)
        credited = self.resolve([run], certifications={(11, WSL2): control, (11, WINDOWS): self.certification(WINDOWS, run)})
        self.assertEqual("certified-ancestor", credited[WSL2]["reason"], "control row")
        edits: dict[str, object] = {}
        for field in schema.CERTIFICATION_FIELDS:
            absent = {k: v for k, v in control.items() if k != field}
            edits[f"{field} absent"] = absent
            edits[f"{field} null"] = {**control, field: None}
            edits[f"{field} wrong type"] = {**control, field: {"x": 1} if not isinstance(control[field], dict) else 3}
            edits[f"{field} empty"] = {**control, field: [] if not isinstance(control[field], list) else "x"}
        edits["unknown field"] = {**control, "extra": 1}
        cell = control["covered_cells"][0]
        for label, value in (
            ("absent", ...), ("null", None), ("wrong type", 3), ("empty", ""),
            ("not a digest", "abc"), ("uppercase digest", "A" * 64),
        ):
            edited_cell = {k: v for k, v in cell.items() if k != "contract"}
            if value is not ...:
                edited_cell["contract"] = value
            edits[f"covered cell contract {label}"] = {**control, "covered_cells": [edited_cell]}
        edits["covered cell wrong element type"] = {**control, "covered_cells": ["pkg/L1"]}
        edits["covered cell extra key"] = {**control, "covered_cells": [{**cell, "extra": 1}]}
        edits["covered cell repeated"] = {
            **control, "covered_cells": [cell, cell],
            "cells": {**control["cells"], "executing": 2},
        }
        edits["other run"] = {**control, "run_id": 999}
        edits["other head"] = {**control, "head": self.OLDER}
        edits["other environment"] = {**control, "environment": WINDOWS}
        edits["other digest"] = {**control, "environments_digest": "f" * 64}
        edits["not certified"] = {**control, "certified": False}
        edits["audit skipped"] = {**control, "audits": {"required": 2, "passed": 1}}
        edits["duplicate key"] = ValueError("duplicate key 'head'")
        edits["trailing content"] = ValueError("Extra data")
        edits["unreadable artifact"] = OSError("zip")
        for label, edited in edits.items():
            with self.subTest(edit=label):
                anchors = self.resolve([run], certifications={(11, WSL2): edited})
                self.assertEqual(
                    ("full", None), (anchors[WSL2]["mode"], anchors[WSL2]["anchor"]),
                    "a malformed or mismatched certification never grants an anchor",
                )
                self.assertEqual("policy-uncertified", anchors[WSL2]["reason"])

    def test_an_expired_or_duplicated_certification_artifact_earns_nothing(self) -> None:
        run = self.run_record(11, self.NEWER)

        def api(endpoint: str):
            if "/workflows/ci.yml/runs?" in endpoint:
                return {"workflow_runs": [run], "total_count": 1}
            name = endpoint.split("name=")[1].split("&")[0]
            return {"artifacts": [{"name": name, "expired": True, "id": 1}]}

        document = resolve_anchors(REPO, TABLE_NOW, api, lambda sha: True, lambda sha: None,
                                   Mock(side_effect=AssertionError("must not download")))
        self.assertEqual({"policy-uncertified"}, {e["reason"] for e in document["anchors"]})

    def test_a_table_that_schedules_nothing_has_no_anchors(self) -> None:
        document = resolve_anchors(REPO, [TABLE_NOW[0]], Mock(return_value={"workflow_runs": [], "total_count": 0}))
        self.assertEqual([], document["anchors"])

    def test_the_summary_names_each_environments_anchor_and_reason(self) -> None:
        run = self.run_record(10, self.OLDER)
        document = {"anchors": list(self.resolve([run], legacy_table=TABLE_BEFORE).values())}
        text = nightly_anchors_summary(document)
        self.assertIn(f"`{WSL2}`: since {self.OLDER[:9]} (run 10) — legacy-wsl2-ancestor", text)
        self.assertIn(f"`{WINDOWS}`: the full gated workspace — policy-uncertified", text)

    def test_the_command_prints_the_anchor_document(self) -> None:
        env = {"GITHUB_REPOSITORY": REPO}
        document = {"schema_version": 1, "anchors": [anchor_entry(WSL2) | {"covered_cells": None}]}
        with patch.dict(os.environ, env), patch(
            "reuse_validation.resolve_anchors", return_value=document
        ), patch("sys.argv", ["reuse_validation.py", "nightly-anchors"]), patch(
            "sys.stdout", new_callable=io.StringIO
        ) as out, patch("sys.stderr", new_callable=io.StringIO):
            main()
        self.assertEqual(document, json.loads(out.getvalue()))


class CertificationTests(unittest.TestCase):
    def plan(self) -> dict:
        anchors = [anchor_entry(
            WSL2, mode="incremental", anchor="1" * 40, reason="certified-ancestor",
            source={"kind": "nightly-certified", "run_id": 7, "head": "1" * 40},
            inherited_cells=[{"package": "old", "gate": "L1"}],
        )]
        plan = tiny_plan(anchors, {WSL2: [("changed", "L1")]})
        plan["cells"].append({
            "package": "reused", "environment": WSL2, "gate": "L1",
            "execution": "reuse", "state": "reused",
        })
        plan["coverage_anchors"][0]["required_cells"].append(
            {"package": "reused", "gate": "L1", "contract": contract_of("reused", "L1")}
        )
        plan["coverage_anchors"][0]["required_cells"].sort(key=lambda c: (c["package"], c["gate"]))
        plan["cells"].append({
            "package": "gap", "environment": WSL2, "gate": "L2",
            "execution": "omit", "state": "accepted-gap",
        })
        return plan

    def build(self, **overrides) -> dict:
        arguments = dict(
            run_id=21, attempt=1, head="e" * 40, tree="9" * 40, table=TABLE_NOW,
            audits=(2, 2), gate_passed=True,
        )
        arguments.update(overrides)
        return certification_document(self.plan(), WSL2, **arguments)

    def test_coverage_is_transitive_and_gaps_cover_nothing(self) -> None:
        document = self.build()
        self.assertEqual([], schema.validate_certification(document))
        self.assertEqual(
            [("changed", "L1"), ("old", "L1"), ("reused", "L1")],
            [(c["package"], c["gate"]) for c in document["covered_cells"]],
        )
        self.assertEqual(
            {"executing": 1, "reused": 1, "accepted_gap": 1, "inherited": 1}, document["cells"],
        )
        self.assertTrue(document["certified"])

    def test_each_covered_cell_carries_the_contract_the_plan_required(self) -> None:
        document = self.build()
        self.assertEqual(
            [contract_of(c["package"], c["gate"]) for c in document["covered_cells"]],
            [c["contract"] for c in document["covered_cells"]],
        )
        for entry in document["anchors_used"]:
            self.assertNotIn("required_cells", entry, "contracts live on covered_cells alone")

    def test_anchors_used_keeps_the_v1_fields_of_a_current_plan(self) -> None:
        historical = self.build()
        current = self.plan()
        anchor = current["coverage_anchors"][0]
        anchor["source"] |= {"certification_sha256": "c" * 64, "plan_sha256": "d" * 64}
        anchor["inherited_probe"] = {"packages": [{"package": "old"}], "cells": [], "builds": []}
        document = certification_document(
            current, WSL2, run_id=21, attempt=1, head="e" * 40, tree="9" * 40,
            table=TABLE_NOW, audits=(2, 2), gate_passed=True,
        )
        self.assertEqual([], schema.validate_certification(document))
        self.assertEqual(historical["anchors_used"], document["anchors_used"])
        self.assertNotEqual(historical["plan_identity"], document["plan_identity"], "the plan still binds them")

    def test_a_cell_without_a_whole_cell_contract_is_never_certified(self) -> None:
        missing = self.plan()
        missing["coverage_anchors"][0]["required_cells"] = [
            c for c in missing["coverage_anchors"][0]["required_cells"] if c["package"] != "old"
        ]
        narrowed = self.plan()
        selectors = [{"binary_id": "changed::l1", "match": "exact", "test": "x"}]
        next(c for c in narrowed["cells"] if c["package"] == "changed").update(
            test_filter=schema.selector_filter(selectors), filter_kind="test-input", selectors=selectors
        )
        for label, plan in (("inherited without a contract", missing), ("narrowed cell", narrowed)):
            with self.subTest(label), self.assertRaises(ValueError):
                certification_document(
                    plan, WSL2, run_id=21, attempt=1, head="e" * 40, tree="9" * 40,
                    table=TABLE_NOW, audits=(2, 2), gate_passed=True,
                )

    def reopened_plan(self) -> dict:
        """`old` was inherited, and later evidence reopened it: it now executes."""
        plan = self.plan()
        anchor = plan["coverage_anchors"][0]
        anchor["inherited_cells"] = []
        anchor["reopened_cells"] = [{"package": "old", "gate": "L1"}]
        plan["cells"].append({
            "package": "old", "environment": WSL2, "gate": "L1",
            "execution": "execute", "state": "pending",
        })
        return plan

    def test_a_reopened_cell_is_covered_only_by_this_runs_result(self) -> None:
        arguments = dict(
            run_id=21, attempt=1, head="e" * 40, tree="9" * 40, table=TABLE_NOW, audits=(2, 2),
        )
        passed = certification_document(self.reopened_plan(), WSL2, gate_passed=True, **arguments)
        self.assertTrue(passed["certified"])
        self.assertIn("old", [c["package"] for c in passed["covered_cells"]])
        self.assertEqual(
            {"executing": 2, "reused": 1, "accepted_gap": 1, "inherited": 0}, passed["cells"],
        )
        # The reopened cell failed: the gate is red, and nothing certifies it.
        failed = certification_document(self.reopened_plan(), WSL2, gate_passed=False, **arguments)
        self.assertFalse(failed["certified"])
        self.assertEqual([], schema.validate_certification(failed))

    def test_a_cell_both_inherited_and_reopened_is_refused(self) -> None:
        plan = self.reopened_plan()
        plan["coverage_anchors"][0]["inherited_cells"] = [{"package": "old", "gate": "L1"}]
        with self.assertRaises(ValueError):
            certification_document(
                plan, WSL2, run_id=21, attempt=1, head="e" * 40, tree="9" * 40,
                table=TABLE_NOW, audits=(2, 2), gate_passed=True,
            )

    def test_a_failed_gate_or_an_unfinished_audit_never_certifies(self) -> None:
        self.assertFalse(self.build(gate_passed=False)["certified"])
        document = self.build(audits=(2, 1))
        self.assertFalse(document["certified"])
        self.assertEqual([], schema.validate_certification(document), "honestly uncertified, still well-formed")

    def test_a_plan_without_the_environments_anchor_cannot_be_certified(self) -> None:
        with self.assertRaises(ValueError):
            certification_document(
                self.plan(), WINDOWS, run_id=21, attempt=1, head="e" * 40, tree="9" * 40,
                table=TABLE_NOW, audits=(1, 1), gate_passed=True,
            )

    def test_only_successful_audit_jobs_count(self) -> None:
        jobs = [
            {"name": "area-ci (a) / coverage-audit", "conclusion": "success"},
            {"name": "area-ci (b) / coverage-audit", "conclusion": "skipped"},
            {"name": "area-ci (b) / test", "conclusion": "success"},
        ]
        self.assertEqual((2, 1), count_audits(jobs, 2))

    def test_the_command_refuses_a_plan_with_a_duplicate_key_or_trailing_content(self) -> None:
        text = json.dumps(self.plan())
        self.assertIn('"head"', text)
        for label, edited in (("duplicate key", text.replace("{", '{"head": "x", ', 1)),
                              ("trailing content", text + "{}")):
            with self.subTest(label), tempfile.TemporaryDirectory() as temp:
                plan_path = Path(temp) / "plan.json"
                plan_path.write_text(edited, encoding="utf-8")
                with patch.dict(os.environ, {"GITHUB_REPOSITORY": REPO}), patch(
                    "sys.argv", ["reuse_validation.py", "certify", "--plan", str(plan_path),
                                 "--out", temp, "--gate-result", "success"],
                ), self.assertRaises(SystemExit) as raised:
                    main()
                self.assertIn("unreadable", str(raised.exception))

    def test_the_command_writes_one_artifact_per_anchored_environment(self) -> None:
        plan = self.plan()
        plan["packages"] = [{"area": "a", "gates": ["L1"]}, {"area": "b", "gates": ["L1"]}]
        jobs = [{"name": f"area-ci ({a}) / coverage-audit", "conclusion": "success"} for a in "ab"]
        with tempfile.TemporaryDirectory() as temp:
            plan_path = Path(temp) / "plan.json"
            plan_path.write_text(json.dumps(plan), encoding="utf-8")
            env = {"GITHUB_REPOSITORY": REPO, "GITHUB_RUN_ID": "21", "GITHUB_RUN_ATTEMPT": "2",
                   "GITHUB_EVENT_NAME": "schedule"}
            with patch.dict(os.environ, env), patch(
                "sys.argv", ["reuse_validation.py", "certify", "--plan", str(plan_path),
                             "--out", temp, "--gate-result", "success"],
            ), patch("reuse_validation.run_jobs", return_value=jobs), patch(
                "reuse_validation.git_revision", return_value="9" * 40
            ), patch("schema.validate_resolved_plan", return_value=[]), patch(
                "sys.stdout", new_callable=io.StringIO
            ) as out:
                main()
            written = json.loads(out.getvalue())
            self.assertEqual([WSL2], [entry["environment"] for entry in written])
            document = json.loads(
                (Path(temp) / written[0]["name"] / "certification.json").read_text(encoding="utf-8")
            )
        self.assertEqual([], schema.validate_certification(document))
        self.assertEqual((21, 2, True), (document["run_id"], document["attempt"], document["certified"]))
        self.assertTrue(written[0]["name"].startswith(f"ci-coverage-v{schema.CERTIFICATION_SCHEMA_VERSION}-{WSL2}-{'e' * 40}-"))


class AuditJobNameTests(unittest.TestCase):
    """An area's audit counts under its current and its historical label.

    `Check required results` is the audit's display name today; runs created
    before the rename carry `coverage-audit`. Both consumers of `AUDIT_JOB` —
    the legacy-run anchor check and certification counting — must accept
    either, and a mixed run (one area per spelling) as well.
    """

    RENAMED = "area-ci (a) / Check required results"
    HISTORICAL = "area-ci (b) / coverage-audit"

    @staticmethod
    def legacy_passed(jobs: list[dict]) -> bool:
        return reuse_validation.legacy_audits_passed(
            REPO, {"id": 10}, lambda endpoint: {"jobs": jobs}
        )

    def test_renamed_audits_are_counted(self) -> None:
        jobs = [
            {"name": self.RENAMED, "conclusion": "success"},
            {"name": "area-ci (c) / Check required results", "conclusion": "skipped"},
        ]
        self.assertEqual((2, 1), count_audits(jobs, 2))

    def test_a_mixed_run_counts_both_spellings(self) -> None:
        jobs = [
            {"name": self.RENAMED, "conclusion": "success"},
            {"name": self.HISTORICAL, "conclusion": "success"},
        ]
        self.assertEqual((2, 2), count_audits(jobs, 2))
        self.assertTrue(self.legacy_passed(jobs))

    def test_a_renamed_or_historical_failed_audit_fails_a_legacy_run(self) -> None:
        for failed in (self.RENAMED, self.HISTORICAL):
            with self.subTest(failed):
                jobs = [
                    {"name": self.RENAMED, "conclusion": "success"},
                    {"name": self.HISTORICAL, "conclusion": "success"},
                ]
                next(job for job in jobs if job["name"] == failed)["conclusion"] = "failure"
                self.assertFalse(self.legacy_passed(jobs))

    def test_only_renamed_audits_prove_a_legacy_run(self) -> None:
        self.assertTrue(self.legacy_passed([{"name": self.RENAMED, "conclusion": "success"}]))

    def test_lookalike_jobs_are_not_audits(self) -> None:
        lookalikes = [
            {"name": "area-ci (a) / Check required results extra", "conclusion": "success"},
            {"name": "area-ci (a) / Publish accepted capability gaps", "conclusion": "success"},
            {"name": "area-ci (a) / Run package work / test (a, L1, ubuntu-latest, ubuntu-latest)",
             "conclusion": "success"},
        ]
        self.assertEqual((1, 0), count_audits(lookalikes, 1))
        self.assertFalse(self.legacy_passed(lookalikes), "no audit at all proves nothing")
        # A failing lookalike does not count against a passing real audit.
        lookalikes[0]["conclusion"] = "failure"
        self.assertTrue(
            self.legacy_passed([*lookalikes, {"name": self.RENAMED, "conclusion": "success"}])
        )


if __name__ == "__main__":
    unittest.main()
