#!/usr/bin/env python3
"""Regression fixtures for multi-environment, per-cell evidence reuse.

Each fixture builds a real Git repository, attaches real notes, and asks the
evidence module the question CI asks. Phase 4 implemented every contract these
fixtures were written to hold, so none of them is pending any more.

The two entry points they pin:

    verify_cells(plan_path, base, head) -> (accepted_cells, rejection_reasons)
    gate_input_identity(plan, package, gate, commit) -> str

`verify_cells` supersedes `verified_environment()`, which returns the *first*
matching environment as a bare name and so can never combine two hosts. The
older function survives only for the version-1 notes of spec section 3.6, and
the `test_today_*` fixtures below pin that narrower job.
"""

from __future__ import annotations

import contextlib
import hashlib
import io
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
import unittest.mock
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import hosted_observations  # noqa: E402
import local_evidence  # noqa: E402
import observation_notes  # noqa: E402
import plan_fixtures  # noqa: E402
import schema  # noqa: E402
import test_completion  # noqa: E402
from real_planner import install as install_planner, real_planner  # noqa: E402
from local_evidence import NOTES_PREFIX, verified_environment  # noqa: E402
from row_tests import assert_rows_have_tests, stamp_row_tests  # noqa: E402


#: What the planner reports for a two-file source diff, frozen from
#: `ci-planner select --resolved-plan -- alpha/src/lib.rs beta/src/lib.rs`
#: (the `change_inventory` member) so the fixture plan has the emitted shape.
CHANGE_INVENTORY = {
    "diff_available": True,
    "paths": {
        "configuration": [],
        "documentation": [],
        "source": ["alpha/src/lib.rs", "beta/src/lib.rs"],
        "other": [],
    },
    "counts": {"configuration": 0, "documentation": 0, "source": 2, "other": 0, "total": 2},
    "deleted": [],
}


def target(name: str):
    """The entry point `name`, or a failure that says it is gone.

    A rename turns every fixture below into one legible message rather than
    twenty `AttributeError`s.
    """
    function = getattr(local_evidence, name, None)
    if function is None:
        raise AssertionError(
            f"local_evidence has no {name}(): per-cell, multi-environment "
            "verification is the contract of spec section 3, and nothing else "
            "in this repository provides it."
        )
    return function


def setUpModule() -> None:
    install_planner(enforced_by="the repo-deps companion suites (BISCUIT_REQUIRE_CARGO)")


class EvidenceFixture(unittest.TestCase):
    """A two-package repository with a resolved plan and writable notes."""

    def setUp(self) -> None:
        self.previous_cwd = Path.cwd()
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name)
        os.chdir(self.root)
        self.git("init", "-q", "-b", "main")
        self.git("config", "user.name", "CI Test")
        self.git("config", "user.email", "ci@example.com")
        self.write("pkg/alpha/src/lib.rs", "pub fn alpha() {}\n")
        self.write("pkg/beta/src/lib.rs", "pub fn beta() {}\n")
        self.write("docs/unrelated.md", "prose\n")
        self.git("add", "-A")
        self.git("commit", "-q", "-m", "base")
        self.base = self.git("rev-parse", "HEAD")
        self.write("pkg/alpha/src/lib.rs", "pub fn alpha() { /* work */ }\n")
        self.git("commit", "-q", "-am", "head")
        self.head = self.git("rev-parse", "HEAD")
        self.plan_path = self.root / "plan.json"
        self.plan_path.write_text(schema.canonical(self.plan()), encoding="utf-8")

    def tearDown(self) -> None:
        local_evidence.close_helpers()
        os.chdir(self.previous_cwd)
        self.temporary_directory.cleanup()

    def git(self, *args: str) -> str:
        return subprocess.run(
            ["git", *args], check=True, capture_output=True, text=True
        ).stdout.strip()

    def write(self, relative: str, text: str) -> None:
        path = self.root / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")

    def add_note(self, environment: str, document: dict | str, commit: str | None = None) -> None:
        contents = document if isinstance(document, str) else schema.canonical(document)
        self.git(
            "notes",
            "--ref",
            f"{NOTES_PREFIX}/{environment}",
            "add",
            "-f",
            "-m",
            contents,
            commit or self.head,
        )

    # -- staged reports, as `just _stage_junit` leaves them -----------------

    def stage(self, *records: dict) -> Path:
        directory = self.root / "stage"
        directory.mkdir(exist_ok=True)
        manifest = directory / "manifest.jsonl"
        manifest.write_text(
            "".join(json.dumps(record) + "\n" for record in records), encoding="utf-8"
        )
        return directory

    def staged(self, package: str, gate: str = "L1", exit_code: int = 0, **extra) -> dict:
        return {
            "tier": gate,
            "package": package,
            "xml": f"{gate}/{package}.xml",
            "exit_code": exit_code,
            "environment": "macos-latest",
            "duration_s": 12,
            "report_present": True,
            **extra,
        }

    def report(self, directory: Path, record: dict, *, failures: list[str] = ()) -> None:
        # nextest spells a case as `classname` (the test binary) plus `name`
        # (the test path inside it); the receipt joins them back into one
        # Rust-shaped identity.
        cases = "".join(
            f'<testcase classname="{record["package"]}" name="{name}">'
            '<failure message="boom"/></testcase>'
            for name in failures
        )
        cases += '<testcase classname="ok" name="fine"/>' * 3
        total = len(failures) + 3
        path = directory / record["xml"]
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(
            f'<?xml version="1.0"?><testsuites>'
            f'<testsuite name="{record["package"]}" tests="{total}" '
            f'failures="{len(failures)}" errors="0" skipped="0">{cases}</testsuite>'
            "</testsuites>",
            encoding="utf-8",
        )

    def publish(self, contents: str, environment: str = "macos-latest") -> None:
        self.add_note(environment, contents)

    # -- documents ----------------------------------------------------------

    def plan(self) -> dict:
        cells = [
            self.plan_cell(package, environment, gate)
            for package in ("alpha", "beta")
            for environment, gate in (
                ("macos-latest", "L1"),
                ("ubuntu-latest", "L1"),
                ("wsl2-ubuntu", "L1"),
            )
        ]
        document = {
            "schema_version": schema.RESOLVED_PLAN_SCHEMA_VERSION,
            "base": self.base,
            "head": self.head,
            "change_class": "package",
            "change_inventory": CHANGE_INVENTORY,
            "full_scope": False,
            "full_scope_gates": [],
            "areas": [
                {"area": "pkg", "selection_reason": "source change", "packages": ["alpha", "beta"]}
            ],
            "packages": [
                {
                    "package": name,
                    "area": "pkg",
                    "selection_reason": "source change",
                    "gates": ["L1"],
                    "targets": ["lib", "test"],
                    "tiers": ["L1"],
                    "test_args": "",
                    "check_args": f"-p {name}",
                    "l2_backends": [],
                    "runner_tools": [],
                    "archive_includes": [],
                    "sidecars": [],
                    "companion_suites": [],
                    "l1_include_slow": False,
                    "native": {},
                    # The build closure the gate-input identity covers. Real
                    # plans get this from `cargo metadata`; here the two
                    # packages are independent, so each closure is its own
                    # directory.
                    "input_paths": [f"pkg/{name}"],
                }
                for name in ("alpha", "beta")
            ],
            "source_packages": ["alpha"],
            "reverse_dependencies": [],
            "environments": [
                {
                    "name": name,
                    "runner": "windows-latest" if name == "wsl2-ubuntu" else name,
                    "native_key": "ubuntu-latest" if name == "wsl2-ubuntu" else name,
                    "capabilities": {
                        "tmux": name in ("ubuntu-latest", "macos-latest"),
                        "headless_browser": name == "ubuntu-latest",
                        "node_pnpm": name == "ubuntu-latest",
                        "archive_only": name == "wsl2-ubuntu",
                    },
                }
                for name in schema.ENVIRONMENTS
            ],
            "cells": cells,
            "builds": [],
            "accepted_evidence": [],
            "policy_gaps": [],
            "prohibited_cells": [],
            "job_estimate": len(cells),
            "preflight_os": ["ubuntu-latest"],
            "preflight_reason": "package-local change",
            "flags": {},
        }
        return plan_fixtures.finalize_plan(document)

    def plan_cell(self, package: str, environment: str, gate: str) -> dict:
        return {
            "package": package,
            "area": "pkg",
            "environment": environment,
            "gate": gate,
            "execution": "execute",
            "origin": "ci",
            "state": "pending",
            "reusable": True,
            "target_kinds": ["lib", "test"],
            "compile_coverage_from": gate,
            "selection_reason": "source package on a required environment",
        }

    def receipt(self, environment: str, cells: list[dict], **overrides: object) -> dict:
        document = {
            "schema_version": schema.RECEIPT_SCHEMA_VERSION,
            "environment": environment,
            "base": self.base,
            "head": self.head,
            "tree": self.git("rev-parse", f"{self.head}^{{tree}}"),
            "scope_identity": "00112233445566778899aabb",
            "completion": "complete",
            "host": {
                "os": "MacOS",
                "kernel": "Darwin 27.0.0",
                "report_dir": "~/.rusty-biscuit/ci-evidence/head",
            },
            "cells": cells,
        }
        document.update(overrides)
        return document

    def receipt_cell(self, package: str, gate: str = "L1", **overrides: object) -> dict:
        cell = {
            "package": package,
            "gate": gate,
            "outcome": "pass",
            "exit_code": 0,
            "completion": "complete",
            "counts": {"total": 4, "passed": 4, "failed": 0, "skipped": 0, "errored": 0},
            "duration_s": 12,
            "gate_input_identity": "aabbccddeeff",
            "backends": [],
            "report": f"{package}-{gate}.xml",
        }
        cell.update(overrides)
        return cell

    def keys(self, cells: list[dict]) -> list[str]:
        return sorted(
            f"{cell['package']}/{cell['environment']}/{cell['gate']}" for cell in cells
        )


class MultiEnvironmentTests(EvidenceFixture):
    """AC5: macOS and WSL evidence reused in one run."""

    def test_two_environments_are_accepted_together(self) -> None:
        for environment in ("macos-latest", "wsl2-ubuntu"):
            self.add_note(
                environment,
                self.receipt(
                    environment, [self.receipt_cell("alpha"), self.receipt_cell("beta")]
                ),
            )
        accepted, rejections = target("verify_cells")(
            str(self.plan_path), self.base, self.head
        )
        self.assertEqual(
            [
                "alpha/macos-latest/L1",
                "alpha/wsl2-ubuntu/L1",
                "beta/macos-latest/L1",
                "beta/wsl2-ubuntu/L1",
            ],
            self.keys(accepted),
        )
        self.assertEqual([], rejections)

    def test_one_environment_covering_one_package_leaves_the_other_scheduled(self) -> None:
        self.add_note("macos-latest", self.receipt("macos-latest", [self.receipt_cell("alpha")]))
        accepted, _ = target("verify_cells")(str(self.plan_path), self.base, self.head)
        self.assertEqual(["alpha/macos-latest/L1"], self.keys(accepted))

    def test_today_one_environment_is_the_most_that_can_be_named(self) -> None:
        # Non-pending: pins the defect PR #76 exposed, so Phase 4's change is
        # visibly a replacement and not an addition alongside it.
        self.assertEqual(
            "", verified_environment(str(self.plan_path), self.base, self.head)
        )
        self.assertIsInstance(
            verified_environment(str(self.plan_path), self.base, self.head), str
        )


class GateInputIdentityTests(EvidenceFixture):
    """AC7: an older head is reusable only when the cell's inputs are identical."""

    def advance(self, relative: str, text: str) -> str:
        self.write(relative, text)
        self.git("commit", "-q", "-am", f"touch {relative}")
        return self.git("rev-parse", "HEAD")

    def identity(self, commit: str) -> str:
        return target("gate_input_identity")(self.plan(), "alpha", "L1", commit)

    def test_an_unrelated_change_leaves_the_identity_equal(self) -> None:
        before = self.identity(self.head)
        self.assertEqual(before, self.identity(self.advance("docs/unrelated.md", "more prose\n")))

    def test_a_change_inside_the_closure_changes_the_identity(self) -> None:
        before = self.identity(self.head)
        after_head = self.advance("pkg/alpha/src/lib.rs", "pub fn alpha() { /* v2 */ }\n")
        self.assertNotEqual(before, self.identity(after_head))

    def test_an_older_receipt_is_reused_when_its_inputs_did_not_change(self) -> None:
        old_head = self.head
        note = self.receipt("macos-latest", [self.receipt_cell("alpha")])
        self.add_note("macos-latest", note, commit=old_head)
        self.advance("docs/unrelated.md", "more prose\n")
        self.head = self.git("rev-parse", "HEAD")
        self.plan_path.write_text(schema.canonical(self.plan()), encoding="utf-8")
        accepted, rejections = target("verify_cells")(
            str(self.plan_path), self.base, self.head
        )
        self.assertEqual(["alpha/macos-latest/L1"], self.keys(accepted))
        self.assertEqual([], rejections)

    def test_an_older_receipt_is_rejected_when_its_inputs_changed(self) -> None:
        old_head = self.head
        self.add_note(
            "macos-latest",
            self.receipt("macos-latest", [self.receipt_cell("alpha")]),
            commit=old_head,
        )
        self.advance("pkg/alpha/src/lib.rs", "pub fn alpha() { /* v2 */ }\n")
        self.head = self.git("rev-parse", "HEAD")
        self.plan_path.write_text(schema.canonical(self.plan()), encoding="utf-8")
        accepted, rejections = target("verify_cells")(
            str(self.plan_path), self.base, self.head
        )
        self.assertEqual([], self.keys(accepted))
        self.assertTrue(
            any(reason.startswith("gate-inputs-changed:") for reason in rejections),
            rejections,
        )

    def test_the_rejection_code_is_in_the_shared_vocabulary(self) -> None:
        self.assertIn("gate-inputs-changed", schema.REJECTIONS)


#: The recipes every gate's CI jobs start from (`gate-input-policy.json`), so
#: a closure over the fixture's justfile resolves.
CI_RECIPES = "".join(
    f"{name} package='':\n    echo {name}\n\n"
    for name in ("_test_l2", "_test_browser", "_expected_manifest", "_ensure-native-libs")
)
JUSTFILE = (
    "import 'just/devops.just'\n\n"
    "_test package='':\n    cargo nextest run -p {{ package }}\n    just _tier\n\n"
    "_lint package='':\n    cargo clippy -p {{ package }}\n\n"
    + CI_RECIPES
    + "pre-push:\n    just ci-local --l2\n"
)
DEVOPS = "_tier:\n    echo L1\n\nnotify message:\n    echo {{ message }}\n"


def manifest(name: str, extra: str = "") -> str:
    return f'[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2024"\n{extra}'


class DelegatedIdentityTests(EvidenceFixture):
    """The note verifier's answer to one committed edit, through the real
    `ci-planner notes-helper`: which of the two packages' older L1 receipts
    it still credits. `beta` depends on `alpha`.

    `evidence-client/lib/tests/l1/input_boundaries.rs` holds the same edits
    against the Rust reader.
    """

    TREE = {
        "Cargo.toml": '[workspace]\nresolver = "2"\nmembers = ["pkg/alpha", "pkg/beta"]\n',
        "Cargo.lock": "version = 4\n",
        "pkg/alpha/Cargo.toml": manifest("alpha"),
        "pkg/alpha/src/lib.rs": "pub const LOGO: &[u8] = include_bytes!(\"../assets/logo.png\");\n#[cfg(test)]\nmod tests;\n",
        "pkg/alpha/src/tests.rs": "#[test]\nfn one() {}\n",
        "pkg/alpha/src/spare.rs": "",
        "pkg/alpha/assets/logo.png": "logo",
        "pkg/alpha/tests/api.rs": '#[path = "support/helper.rs"]\nmod helper;\n',
        "pkg/alpha/tests/support/helper.rs": "pub fn help() {}\n",
        "pkg/beta/Cargo.toml": manifest("beta", '[dependencies]\nalpha = { path = "../alpha" }\n'),
        "pkg/beta/src/lib.rs": "pub fn beta() {}\n",
        "pkg/beta/tests/api.rs": '#[path = "../../alpha/tests/support/helper.rs"]\nmod helper;\n',
        "justfile": JUSTFILE,
        "just/devops.just": DEVOPS,
    }

    def setUp(self) -> None:
        super().setUp()
        for path, text in self.TREE.items():
            self.write(path, text)
        self.head = self.commit("workspace")
        self.add_note(
            "macos-latest",
            self.receipt("macos-latest", [self.receipt_cell("alpha"), self.receipt_cell("beta")]),
        )

    def commit(self, message: str) -> str:
        self.git("add", "-A", "--", "Cargo.toml", "Cargo.lock", "pkg", "just", "justfile")
        self.git("commit", "-q", "-m", message)
        return self.git("rev-parse", "HEAD")

    def plan(self) -> dict:
        document = super().plan()
        for entry in document["packages"]:
            if entry["package"] == "beta":
                entry["input_paths"] = ["pkg/alpha", "pkg/beta"]
        return document

    def verify(self) -> tuple[list[str], list[str]]:
        self.plan_path.write_text(schema.canonical(self.plan()), encoding="utf-8")
        accepted, rejections = target("verify_cells")(str(self.plan_path), self.base, self.head)
        return [key.split("/")[0] for key in self.keys(accepted)], rejections

    def credited_after(self, **edits: str) -> list[str]:
        for path, text in edits.items():
            self.write(path, text)
        self.head = self.commit("edit")
        return self.verify()[0]

    def test_an_edit_no_gate_reads_keeps_both_receipts(self) -> None:
        self.assertEqual(["alpha", "beta"], self.credited_after(**{
            "just/devops.just": DEVOPS.replace("echo {{ message }}", "say {{ message }}"),
            "justfile": JUSTFILE.replace("just ci-local --l2", "just ci-local"),
        }))

    def test_a_test_module_edit_costs_only_its_owner(self) -> None:
        self.assertEqual(["beta"], self.credited_after(**{"pkg/alpha/src/tests.rs": "#[test]\nfn two() {}\n"}))

    def test_a_helper_both_packages_tests_compile_costs_both(self) -> None:
        self.assertEqual([], self.credited_after(**{"pkg/alpha/tests/support/helper.rs": "pub fn more() {}\n"}))

    def test_an_embedded_image_costs_every_package_that_builds_it(self) -> None:
        self.assertEqual([], self.credited_after(**{"pkg/alpha/assets/logo.png": "new"}))

    def test_a_recipe_the_test_gate_calls_costs_both(self) -> None:
        self.assertEqual([], self.credited_after(**{"just/devops.just": DEVOPS.replace("echo L1", "echo all")}))

    def test_a_lint_only_recipe_keeps_the_test_receipts(self) -> None:
        self.assertEqual(
            ["alpha", "beta"],
            self.credited_after(justfile=JUSTFILE.replace("cargo clippy", "cargo clippy --release")),
        )

    def test_a_plan_whose_refined_inputs_are_not_its_heads_is_refused(self) -> None:
        self.write("docs/unrelated.md", "more prose\n")
        self.git("commit", "-q", "-am", "prose")
        self.head = self.git("rev-parse", "HEAD")
        true_lists = {"alpha": ([], []), "beta": (["pkg/alpha/src/tests.rs", "pkg/alpha/tests/api.rs"], [])}

        def verify(lists: dict) -> tuple[list[str], list[str]]:
            plan = self.plan()
            for entry in plan["packages"]:
                entry["input_exclusions"], entry["input_additions"] = lists[entry["package"]]
            self.plan_path.write_text(schema.canonical(plan), encoding="utf-8")
            accepted, rejections = target("verify_cells")(str(self.plan_path), self.base, self.head)
            return [key.split("/")[0] for key in self.keys(accepted)], rejections

        self.assertEqual((["alpha", "beta"], []), verify(true_lists))
        accepted, rejections = verify(true_lists | {"beta": (["pkg/alpha/src/tests.rs"], [])})
        self.assertEqual(["alpha"], accepted)
        self.assertEqual(1, len(rejections), rejections)
        self.assertIn("the plan's refined inputs for beta are not the ones its head commit has", rejections[0])


class HelperFailureTests(EvidenceFixture):
    """A helper that does not answer proves nothing, and exact-tree evidence
    never asks it."""

    GOOD = json.dumps({"identity": "a" * 64})

    def helper(self, body: str) -> None:
        """Make `BISCUIT_CI_PLANNER` a stub that records its start."""
        stub = self.root / "stub-planner"
        stub.write_text(f"#!/bin/sh\necho started >>'{self.root}/starts'\n{body}\n", encoding="utf-8")
        stub.chmod(0o755)
        patch = unittest.mock.patch.dict(os.environ, {"BISCUIT_CI_PLANNER": str(stub)})
        patch.start()
        self.addCleanup(patch.stop)

    def starts(self) -> int:
        started = self.root / "starts"
        return len(started.read_text().splitlines()) if started.exists() else 0

    def verify_older(self) -> tuple[list[str], list[str]]:
        """Verify both packages' receipts from the commit before the head."""
        self.add_note(
            "macos-latest", self.receipt("macos-latest", [self.receipt_cell("alpha"), self.receipt_cell("beta")])
        )
        self.write("docs/unrelated.md", "more prose\n")
        self.git("commit", "-q", "-am", "prose")
        self.head = self.git("rev-parse", "HEAD")
        self.plan_path.write_text(schema.canonical(self.plan()), encoding="utf-8")
        with contextlib.redirect_stderr(io.StringIO()):
            accepted, rejections = target("verify_cells")(str(self.plan_path), self.base, self.head)
        return self.keys(accepted), rejections

    def test_one_helper_answers_a_whole_verification(self) -> None:
        self.helper(f"while read -r line; do echo '{self.GOOD}'; done")
        accepted, rejections = self.verify_older()
        self.assertEqual(["alpha/macos-latest/L1", "beta/macos-latest/L1"], accepted)
        self.assertEqual([], rejections)
        self.assertEqual(1, self.starts())

    def refused(self, body: str, reason: str) -> None:
        self.helper(body)
        accepted, rejections = self.verify_older()
        self.assertEqual([], accepted)
        self.assertEqual(2, len(rejections), rejections)
        for rejection in rejections:
            self.assertTrue(rejection.startswith("gate-inputs-changed:"), rejection)
            self.assertIn(reason, rejection)
        self.assertEqual(1, self.starts(), "a failed helper is not started again")

    def test_a_crashed_helper_proves_nothing(self) -> None:
        self.refused("exit 3", "notes-helper")

    def test_a_helper_that_ends_without_answering_proves_nothing(self) -> None:
        self.refused("read -r line; exit 0", "gave no answer")

    def test_a_cut_off_answer_proves_nothing(self) -> None:
        self.refused(f"read -r line; printf '%s' '{self.GOOD}'", "unreadable answer")

    def test_an_answer_of_another_shape_proves_nothing(self) -> None:
        self.refused("while read -r line; do echo '{\"identity\": null}'; done", "unreadable answer")

    def test_an_unproved_answer_is_reported_with_its_reason(self) -> None:
        self.refused(
            "while read -r line; do echo '{\"unproved\": true, \"reason\": \"object x is absent\"}'; done",
            "object x is absent",
        )

    def test_exact_tree_evidence_needs_no_helper(self) -> None:
        self.helper("exit 3")
        self.add_note("macos-latest", self.receipt("macos-latest", [self.receipt_cell("alpha")]))
        accepted, rejections = target("verify_cells")(str(self.plan_path), self.base, self.head)
        self.assertEqual((["alpha/macos-latest/L1"], []), (self.keys(accepted), rejections))
        self.assertEqual(0, self.starts())


class GateInputPolicyTests(unittest.TestCase):
    """The policy file is read strictly, at one version."""

    def load(self, text: str) -> dict:
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "gate-input-policy.json"
            path.write_text(text, encoding="utf-8")
            with unittest.mock.patch.object(local_evidence, "GATE_INPUT_POLICY_PATH", path):
                return local_evidence.gate_input_policy()

    def test_only_version_2_is_read(self) -> None:
        shipped = local_evidence.gate_input_policy()
        self.assertEqual(shipped, self.load(json.dumps(shipped)))
        for value in (1, 3, None, "2", 2.0, True):
            with self.subTest(value=value), self.assertRaisesRegex(ValueError, "schema_version is"):
                self.load(json.dumps(shipped | {"schema_version": value}))
        with self.assertRaisesRegex(ValueError, "schema_version is None"):
            self.load("[]")
        with self.assertRaisesRegex(ValueError, "duplicate key"):
            self.load('{"schema_version": 2, "schema_version": 2}')


class NoteAttachmentTests(EvidenceFixture):
    """AC5/AC7/AC12: a receipt is credited only to the ref and commit it was filed under."""

    def test_a_receipt_under_the_wrong_environment_ref_is_credited_to_neither(self) -> None:
        self.add_note(
            "wsl2-ubuntu", self.receipt("macos-latest", [self.receipt_cell("alpha")])
        )
        accepted, rejections = target("verify_cells")(
            str(self.plan_path), self.base, self.head
        )
        self.assertEqual([], self.keys(accepted))
        self.assertEqual(1, len(rejections), rejections)
        self.assertTrue(rejections[0].startswith("environment-mismatch:"), rejections)
        self.assertIn("wsl2-ubuntu", rejections[0])
        self.assertIn("macos-latest", rejections[0])

    def test_a_receipt_declaring_another_head_is_rejected(self) -> None:
        self.add_note(
            "macos-latest",
            self.receipt("macos-latest", [self.receipt_cell("alpha")], head=self.base),
        )
        accepted, rejections = target("verify_cells")(
            str(self.plan_path), self.base, self.head
        )
        self.assertEqual([], self.keys(accepted))
        self.assertTrue(
            any(reason.startswith("revision-mismatch:") for reason in rejections),
            rejections,
        )

    def test_a_receipt_declaring_another_tree_is_rejected(self) -> None:
        # The declared tree is the base's, whose `pkg/alpha` differs from the
        # head's; pre-fix this was accepted as `prior-local` because the note
        # sits on the head itself and equivalence compared head with head.
        self.add_note(
            "macos-latest",
            self.receipt(
                "macos-latest",
                [self.receipt_cell("alpha")],
                tree=self.git("rev-parse", f"{self.base}^{{tree}}"),
            ),
        )
        accepted, rejections = target("verify_cells")(
            str(self.plan_path), self.base, self.head
        )
        self.assertEqual([], self.keys(accepted))
        self.assertTrue(
            any(reason.startswith("revision-mismatch:") for reason in rejections),
            rejections,
        )

    def test_the_rejection_codes_are_in_the_shared_vocabulary(self) -> None:
        self.assertIn("environment-mismatch", schema.REJECTIONS)
        self.assertIn("revision-mismatch", schema.REJECTIONS)


class OutcomeTests(EvidenceFixture):
    """Only a complete passing cell may suppress execution."""

    def test_a_complete_failure_is_retained_for_diagnosis_only(self) -> None:
        failing = self.receipt_cell(
            "alpha", outcome="fail", exit_code=100, failed_tests=["alpha::boom"]
        )
        self.add_note("macos-latest", self.receipt("macos-latest", [failing]))
        accepted, rejections = target("verify_cells")(
            str(self.plan_path), self.base, self.head
        )
        self.assertEqual([], accepted)
        self.assertEqual(1, len(rejections), rejections)
        self.assertTrue(
            rejections[0].startswith(
                "failed-cell: alpha/macos-latest/L1 failed; failing evidence is diagnostic only"
            ),
            rejections,
        )

    def test_an_interrupted_run_yields_no_reusable_cell(self) -> None:
        self.add_note(
            "macos-latest",
            self.receipt(
                "macos-latest", [self.receipt_cell("alpha")], completion="interrupted"
            ),
        )
        accepted, rejections = target("verify_cells")(
            str(self.plan_path), self.base, self.head
        )
        self.assertEqual([], accepted)
        self.assertTrue(
            any(reason.startswith("incomplete-run:") for reason in rejections), rejections
        )

    def test_an_interrupted_cell_leaves_its_siblings_reusable(self) -> None:
        self.add_note(
            "macos-latest",
            self.receipt(
                "macos-latest",
                [
                    self.receipt_cell("alpha"),
                    self.receipt_cell("beta", completion="interrupted"),
                ],
            ),
        )
        accepted, rejections = target("verify_cells")(
            str(self.plan_path), self.base, self.head
        )
        self.assertEqual(["alpha/macos-latest/L1"], self.keys(accepted))
        self.assertEqual(1, len(rejections))


class DuplicateEvidenceTests(EvidenceFixture):
    """Two receipts for one cell: agreement is fine, disagreement is not."""

    def test_agreeing_duplicates_are_accepted_once(self) -> None:
        self.add_note(
            "macos-latest",
            self.receipt(
                "macos-latest", [self.receipt_cell("alpha"), self.receipt_cell("alpha")]
            ),
        )
        accepted, rejections = target("verify_cells")(
            str(self.plan_path), self.base, self.head
        )
        self.assertEqual(["alpha/macos-latest/L1"], self.keys(accepted))
        self.assertEqual([], rejections)

    def test_conflicting_duplicates_fail_safe(self) -> None:
        self.add_note(
            "macos-latest",
            self.receipt(
                "macos-latest",
                [
                    self.receipt_cell("alpha"),
                    self.receipt_cell(
                        "alpha", outcome="fail", exit_code=100, failed_tests=["boom"]
                    ),
                ],
            ),
        )
        accepted, rejections = target("verify_cells")(
            str(self.plan_path), self.base, self.head
        )
        self.assertEqual([], accepted)
        self.assertTrue(
            any(reason.startswith("conflicting-evidence:") for reason in rejections),
            rejections,
        )


class RejectionTests(EvidenceFixture):
    """AC7: every refusal names its specific reason."""

    def test_a_malformed_note_is_rejected_with_a_reason(self) -> None:
        self.add_note("macos-latest", "{not json")
        accepted, rejections = target("verify_cells")(
            str(self.plan_path), self.base, self.head
        )
        self.assertEqual([], accepted)
        self.assertTrue(
            any(reason.startswith("malformed-receipt:") for reason in rejections),
            rejections,
        )

    def test_today_a_malformed_note_fails_safe_but_says_nothing(self) -> None:
        # Non-pending: the fail-safe half already holds and must survive Phase 4.
        self.add_note("macos-latest", "{not json")
        self.assertEqual(
            "", verified_environment(str(self.plan_path), self.base, self.head)
        )

    def test_today_a_missing_note_fails_safe(self) -> None:
        self.assertEqual(
            "", verified_environment(str(self.plan_path), self.base, self.head)
        )

    def test_a_future_schema_version_is_rejected_with_its_own_code(self) -> None:
        note = self.receipt("macos-latest", [self.receipt_cell("alpha")])
        note["schema_version"] = 99
        self.add_note("macos-latest", note)
        _, rejections = target("verify_cells")(str(self.plan_path), self.base, self.head)
        self.assertTrue(
            any(reason.startswith("unknown-schema-version:") for reason in rejections),
            rejections,
        )


class LegacyReceiptTests(EvidenceFixture):
    """AC16: version-1 notes stay exact-tree, pass-only, and unmeasured."""

    def legacy_note(self) -> dict:
        return {
            "schema_version": 1,
            "base": self.base,
            "head": self.head,
            "tree": self.git("rev-parse", f"{self.head}^{{tree}}"),
            "environment": "macos-latest",
            "source_packages": ["alpha"],
            "reverse_dependencies": [],
            "l1_packages": ["alpha"],
            "l2_packages": [],
        }

    def test_a_v1_note_is_accepted_on_exact_tree_identity(self) -> None:
        self.add_note("macos-latest", self.legacy_note())
        accepted, _ = target("verify_cells")(str(self.plan_path), self.base, self.head)
        self.assertIn("alpha/macos-latest/L1", self.keys(accepted))

    def test_a_v1_note_is_never_accepted_through_gate_input_equivalence(self) -> None:
        old_head = self.head
        self.add_note("macos-latest", self.legacy_note(), commit=old_head)
        self.write("docs/unrelated.md", "more prose\n")
        self.git("commit", "-q", "-am", "unrelated")
        self.head = self.git("rev-parse", "HEAD")
        self.plan_path.write_text(schema.canonical(self.plan()), encoding="utf-8")
        accepted, rejections = target("verify_cells")(
            str(self.plan_path), self.base, self.head
        )
        self.assertEqual([], accepted)
        self.assertTrue(
            any(
                reason.startswith("v1-not-equivalence-eligible:") for reason in rejections
            ),
            rejections,
        )

    def test_a_v1_note_under_the_wrong_environment_ref_is_credited_to_neither(self) -> None:
        self.add_note("wsl2-ubuntu", self.legacy_note())
        accepted, rejections = target("verify_cells")(
            str(self.plan_path), self.base, self.head
        )
        self.assertEqual([], self.keys(accepted))
        self.assertEqual(1, len(rejections), rejections)
        self.assertTrue(rejections[0].startswith("environment-mismatch:"), rejections)

    def test_a_v1_cell_renders_its_measurements_as_unrecorded(self) -> None:
        self.add_note("macos-latest", self.legacy_note())
        accepted, _ = target("verify_cells")(str(self.plan_path), self.base, self.head)
        legacy = next(cell for cell in accepted if cell["package"] == "alpha")
        self.assertEqual(schema.UNRECORDED_MEASUREMENT, legacy["measurements"])

    def test_the_v1_note_the_hook_writes_today_is_still_understood(self) -> None:
        # Non-pending: v1 notes in the wild must keep working across the
        # migration, so this pins the current acceptance path.
        contents = local_evidence.record(
            str(self.legacy_scope()), self.base, self.head, "macos-latest"
        )
        self.add_note("macos-latest", contents)
        self.assertEqual(
            "macos-latest",
            verified_environment(str(self.legacy_scope()), self.base, self.head),
        )

    def legacy_scope(self) -> Path:
        path = self.root / "legacy-scope.json"
        if not path.exists():
            path.write_text(
                json.dumps(
                    {
                        "source_packages": ["alpha"],
                        "reverse_dependencies": [],
                        "matrix": [
                            {
                                "package": "alpha",
                                "gates": ["lint", "check", "test"],
                                "tiers": ["L1"],
                                "native_environments": ["macos-latest"],
                                "l2_environments": [],
                                "wsl": False,
                            }
                        ],
                    }
                ),
                encoding="utf-8",
            )
        return path


class SuccessiveReceiptTests(EvidenceFixture):
    """AC5/AC7: receipts on successive commits of one environment combine per cell.

    A later run that covered fewer packages must not hide an older, still
    valid receipt for the packages it did not cover; conflicts on one cell go
    to the newest qualifying candidate, whatever its outcome.
    """

    ENV = "wsl2-ubuntu"

    def advance(self, relative: str, text: str) -> str:
        self.write(relative, text)
        self.git("commit", "-q", "-am", f"touch {relative}")
        self.head = self.git("rev-parse", "HEAD")
        self.plan_path.write_text(schema.canonical(self.plan()), encoding="utf-8")
        return self.head

    def receipt_at(self, commit: str, cells: list[dict], environment: str = ENV) -> dict:
        return self.receipt(
            environment, cells, head=commit, tree=self.git("rev-parse", f"{commit}^{{tree}}")
        )

    def legacy_note_at(self, commit: str, environment: str = "macos-latest") -> dict:
        return {
            "schema_version": 1,
            "base": self.base,
            "head": commit,
            "tree": self.git("rev-parse", f"{commit}^{{tree}}"),
            "environment": environment,
            "source_packages": ["alpha"],
            "reverse_dependencies": [],
            "l1_packages": ["alpha"],
            "l2_packages": [],
        }

    def by_key(self, accepted: list[dict]) -> dict[str, dict]:
        return {
            f"{cell['package']}/{cell['environment']}/{cell['gate']}": cell for cell in accepted
        }

    def test_a_newer_partial_receipt_does_not_hide_an_older_one(self) -> None:
        # The review's reproduction: alpha on C1, an unrelated commit C2 that
        # carries beta only, both packages' inputs unchanged.
        first = self.head
        self.add_note(self.ENV, self.receipt_at(first, [self.receipt_cell("alpha")]), first)
        second = self.advance("docs/unrelated.md", "more prose\n")
        self.add_note(self.ENV, self.receipt_at(second, [self.receipt_cell("beta")]), second)
        accepted, rejections = target("verify_cells")(
            str(self.plan_path), self.base, self.head
        )
        cells = self.by_key(accepted)
        self.assertEqual(["alpha/wsl2-ubuntu/L1", "beta/wsl2-ubuntu/L1"], sorted(cells))
        self.assertEqual("prior-local", cells["alpha/wsl2-ubuntu/L1"]["origin"])
        self.assertEqual(first, cells["alpha/wsl2-ubuntu/L1"]["evidence"]["commit"])
        self.assertEqual("local", cells["beta/wsl2-ubuntu/L1"]["origin"])
        self.assertEqual(second, cells["beta/wsl2-ubuntu/L1"]["evidence"]["commit"])
        self.assertEqual([], rejections)

    def test_an_older_cell_whose_inputs_changed_is_refused_and_its_sibling_kept(self) -> None:
        first = self.head
        self.add_note(self.ENV, self.receipt_at(first, [self.receipt_cell("alpha")]), first)
        second = self.advance("pkg/alpha/src/lib.rs", "pub fn alpha() { /* v2 */ }\n")
        self.add_note(self.ENV, self.receipt_at(second, [self.receipt_cell("beta")]), second)
        accepted, rejections = target("verify_cells")(
            str(self.plan_path), self.base, self.head
        )
        self.assertEqual(["beta/wsl2-ubuntu/L1"], self.keys(accepted))
        self.assertEqual(1, len(rejections), rejections)
        self.assertTrue(rejections[0].startswith("gate-inputs-changed:"), rejections)
        self.assertIn(first[:9], rejections[0])

    def test_a_malformed_newer_note_does_not_hide_an_older_one(self) -> None:
        first = self.head
        self.add_note(
            self.ENV,
            self.receipt_at(first, [self.receipt_cell("alpha"), self.receipt_cell("beta")]),
            first,
        )
        second = self.advance("docs/unrelated.md", "more prose\n")
        self.add_note(self.ENV, "{not json", second)
        accepted, rejections = target("verify_cells")(
            str(self.plan_path), self.base, self.head
        )
        self.assertEqual(["alpha/wsl2-ubuntu/L1", "beta/wsl2-ubuntu/L1"], self.keys(accepted))
        self.assertEqual({first}, {cell["evidence"]["commit"] for cell in accepted})
        self.assertEqual(1, len(rejections), rejections)
        self.assertTrue(rejections[0].startswith("malformed-receipt:"), rejections)
        self.assertIn(second[:9], rejections[0])

    def test_a_newer_complete_failure_shadows_an_older_pass(self) -> None:
        first = self.head
        self.add_note(self.ENV, self.receipt_at(first, [self.receipt_cell("alpha")]), first)
        second = self.advance("docs/unrelated.md", "more prose\n")
        failing = self.receipt_cell(
            "alpha", outcome="fail", exit_code=100, failed_tests=["alpha::boom"]
        )
        self.add_note(self.ENV, self.receipt_at(second, [failing]), second)
        accepted, rejections = target("verify_cells")(
            str(self.plan_path), self.base, self.head
        )
        self.assertEqual([], accepted)
        self.assertEqual(1, len(rejections), rejections)
        self.assertTrue(rejections[0].startswith("failed-cell: alpha/wsl2-ubuntu/L1"), rejections)
        self.assertIn(second[:9], rejections[0])

    def test_a_newer_pass_shadows_an_older_failure_too(self) -> None:
        # Precedence is recency, not outcome: the newest qualifying candidate
        # wins in both directions.
        first = self.head
        failing = self.receipt_cell(
            "alpha", outcome="fail", exit_code=100, failed_tests=["alpha::boom"]
        )
        self.add_note(self.ENV, self.receipt_at(first, [failing]), first)
        second = self.advance("docs/unrelated.md", "more prose\n")
        self.add_note(self.ENV, self.receipt_at(second, [self.receipt_cell("alpha")]), second)
        accepted, rejections = target("verify_cells")(
            str(self.plan_path), self.base, self.head
        )
        self.assertEqual(["alpha/wsl2-ubuntu/L1"], self.keys(accepted))
        self.assertEqual("pass", accepted[0]["outcome"])
        self.assertEqual(second, accepted[0]["evidence"]["commit"])
        self.assertEqual(1, len(rejections), rejections)
        self.assertTrue(rejections[0].startswith("failed-cell: alpha/wsl2-ubuntu/L1"), rejections)
        self.assertIn(first[:9], rejections[0])

    def test_an_older_v1_note_does_not_claim_a_cell_a_newer_v2_note_resolved(self) -> None:
        # An empty commit keeps the tree, so the older v1 note is exact-tree
        # eligible for the head and would otherwise claim both cells.
        first = self.head
        self.add_note("macos-latest", self.legacy_note_at(first), first)
        self.git("commit", "-q", "--allow-empty", "-m", "empty")
        self.head = self.git("rev-parse", "HEAD")
        self.plan_path.write_text(schema.canonical(self.plan()), encoding="utf-8")
        self.add_note(
            "macos-latest",
            self.receipt_at(self.head, [self.receipt_cell("alpha")], "macos-latest"),
            self.head,
        )
        accepted, rejections = target("verify_cells")(
            str(self.plan_path), self.base, self.head
        )
        cells = self.by_key(accepted)
        self.assertEqual(["alpha/macos-latest/L1", "beta/macos-latest/L1"], sorted(cells))
        alpha, beta = cells["alpha/macos-latest/L1"], cells["beta/macos-latest/L1"]
        self.assertEqual(self.head, alpha["evidence"]["commit"])
        self.assertNotEqual(schema.UNRECORDED_MEASUREMENT, alpha["measurements"])
        self.assertEqual(schema.UNRECORDED_MEASUREMENT, beta["measurements"])
        self.assertEqual([], rejections)

    def test_a_v1_note_on_the_head_is_not_overridden_by_an_older_v2_note(self) -> None:
        first = self.head
        self.add_note(
            "macos-latest",
            self.receipt_at(first, [self.receipt_cell("alpha")], "macos-latest"),
            first,
        )
        second = self.advance("docs/unrelated.md", "more prose\n")
        self.add_note("macos-latest", self.legacy_note_at(second), second)
        accepted, rejections = target("verify_cells")(
            str(self.plan_path), self.base, self.head
        )
        cells = self.by_key(accepted)
        self.assertEqual(["alpha/macos-latest/L1", "beta/macos-latest/L1"], sorted(cells))
        for cell in cells.values():
            self.assertEqual(schema.UNRECORDED_MEASUREMENT, cell["measurements"])
            self.assertEqual(1, cell["evidence"]["schema_version"])
            self.assertNotIn("commit", cell["evidence"])
        self.assertEqual([], rejections)

    def test_a_head_note_and_two_older_notes_on_another_environment_combine(self) -> None:
        first = self.head
        self.add_note(self.ENV, self.receipt_at(first, [self.receipt_cell("alpha")]), first)
        second = self.advance("docs/unrelated.md", "more prose\n")
        self.add_note(self.ENV, self.receipt_at(second, [self.receipt_cell("beta")]), second)
        third = self.advance("docs/unrelated.md", "even more prose\n")
        self.add_note(
            "macos-latest",
            self.receipt_at(
                third, [self.receipt_cell("alpha"), self.receipt_cell("beta")], "macos-latest"
            ),
            third,
        )
        accepted, rejections = target("verify_cells")(
            str(self.plan_path), self.base, self.head
        )
        cells = self.by_key(accepted)
        self.assertEqual(
            {
                "alpha/macos-latest/L1": ("local", third),
                "beta/macos-latest/L1": ("local", third),
                "alpha/wsl2-ubuntu/L1": ("prior-local", first),
                "beta/wsl2-ubuntu/L1": ("prior-local", second),
            },
            {key: (cell["origin"], cell["evidence"]["commit"]) for key, cell in cells.items()},
        )
        self.assertEqual([], rejections)


class NarrowedEvidenceTests(EvidenceFixture):
    """A narrowed test-input run stands in for its planned cell from any host.

    The one cross-environment rule (docs/cicd/test-inputs.md): the receipt
    cell must carry the plan cell's exact `test_filter`, and the receipt must
    be the head's exact tree.
    """

    SELECTORS = [{"binary_id": "alpha::l1", "match": "exact", "test": "docs::guide_wording_holds"}]
    NARROW = schema.selector_filter(SELECTORS)

    def setUp(self) -> None:
        super().setUp()
        self.write_narrowed_plan()

    def write_narrowed_plan(self, kind: str = "test-input") -> None:
        plan = self.plan()
        for cell in plan["cells"]:
            if (cell["package"], cell["environment"], cell["gate"]) == ("alpha", "ubuntu-latest", "L1"):
                cell.update(test_filter=self.NARROW, filter_kind=kind, selectors=self.SELECTORS)
        self.plan_path.write_text(schema.canonical(plan), encoding="utf-8")

    def verify(self) -> tuple[dict[str, dict], list[str]]:
        accepted, rejections = target("verify_cells")(str(self.plan_path), self.base, self.head)
        return {
            f"{cell['package']}/{cell['environment']}/{cell['gate']}": cell for cell in accepted
        }, rejections

    def test_a_macos_narrowed_run_satisfies_the_planned_linux_cell(self) -> None:
        self.add_note(
            "macos-latest",
            self.receipt("macos-latest", [self.receipt_cell("alpha", test_filter=self.NARROW)]),
        )
        accepted, _ = self.verify()
        self.assertEqual(["alpha/ubuntu-latest/L1"], sorted(accepted))
        cell = accepted["alpha/ubuntu-latest/L1"]
        self.assertEqual(("local", self.NARROW), (cell["origin"], cell["test_filter"]))
        self.assertEqual(f"{NOTES_PREFIX}/macos-latest", cell["evidence"]["ref"])
        self.assertIn("on macos-latest", cell["measurements"])

    def test_a_test_code_filter_is_satisfied_only_by_its_own_environment_and_kind(self) -> None:
        self.write_narrowed_plan("test-code")
        code = {"test_filter": self.NARROW, "filter_kind": "test-code"}
        for environment, cell, satisfied in (
            ("ubuntu-latest", code, ["alpha/ubuntu-latest/L1"]),
            ("macos-latest", code, []),
            ("ubuntu-latest", {"test_filter": self.NARROW}, []),
        ):
            with self.subTest(environment=environment, cell=cell):
                self.add_note(environment, self.receipt(environment, [self.receipt_cell("alpha", **cell)]))
                accepted, _ = self.verify()
                self.assertEqual(satisfied, [name for name in sorted(accepted) if name == "alpha/ubuntu-latest/L1"])
                self.git("update-ref", "-d", f"{NOTES_PREFIX}/{environment}")

    def test_it_never_stands_in_for_the_hosts_own_whole_tier(self) -> None:
        self.add_note(
            "macos-latest",
            self.receipt("macos-latest", [self.receipt_cell("alpha", test_filter=self.NARROW)]),
        )
        accepted, _ = self.verify()
        self.assertNotIn("alpha/macos-latest/L1", accepted)

    def test_a_run_narrowed_to_other_tests_satisfies_nothing(self) -> None:
        self.add_note(
            "macos-latest",
            self.receipt(
                "macos-latest",
                [self.receipt_cell("alpha", test_filter="(binary_id(alpha::l1))")],
            ),
        )
        accepted, _ = self.verify()
        self.assertEqual({}, accepted)

    def test_an_older_narrowed_run_is_refused_even_when_gate_inputs_match(self) -> None:
        older = self.head
        self.add_note(
            "macos-latest",
            self.receipt("macos-latest", [self.receipt_cell("alpha", test_filter=self.NARROW)]),
            commit=older,
        )
        # A documentation change leaves alpha's gate inputs identical, which is
        # exactly why only the exact tree may vouch for a narrowed run.
        self.write("docs/unrelated.md", "edited prose\n")
        self.git("commit", "-q", "-am", "edit the document the test reads")
        self.head = self.git("rev-parse", "HEAD")
        self.write_narrowed_plan()
        accepted, rejections = self.verify()
        self.assertNotIn("alpha/ubuntu-latest/L1", accepted)
        self.assertTrue(
            any("narrowed" in reason and "exact tree" in reason for reason in rejections),
            rejections,
        )

    def test_whole_tier_evidence_on_linux_does_not_satisfy_the_narrowed_cell(self) -> None:
        self.add_note(
            "ubuntu-latest",
            self.receipt(
                "ubuntu-latest",
                [self.receipt_cell("alpha")],
                host={"os": "Linux", "kernel": "6.8", "report_dir": "/r"},
            ),
        )
        accepted, _ = self.verify()
        # Accepted by verification like any exact-tree cell; the planner's
        # `cell_evidence` is what refuses it for the narrowed cell, because
        # the filters differ (`TestInputSelectionTests`).
        self.assertIsNone(accepted["alpha/ubuntu-latest/L1"].get("test_filter"))


class NoVerifyTests(EvidenceFixture):
    """AC7 / spec 3.7: `--no-verify` adds nothing and invalidates nothing."""

    def test_a_prior_receipt_survives_a_push_that_published_none(self) -> None:
        self.add_note("macos-latest", self.receipt("macos-latest", [self.receipt_cell("alpha")]))
        # `--no-verify` means the hook never ran: no new note is written, and
        # nothing removes the one already published for this exact head.
        accepted, _ = target("verify_cells")(str(self.plan_path), self.base, self.head)
        self.assertEqual(["alpha/macos-latest/L1"], self.keys(accepted))

    def test_today_a_head_with_no_note_verifies_to_nothing(self) -> None:
        self.assertEqual(
            "", verified_environment(str(self.plan_path), self.base, self.head)
        )


class ReceiptRecordingTests(EvidenceFixture):
    """AC4/AC8: what a finished local run publishes, and what CI then reads.

    The producing half of the contract. Every fixture above hands `verify_cells`
    a hand-built receipt; these build one the way the hook does — from the JUnit
    staging manifest `just _stage_junit` appends to — and feed it back through
    verification, so the writer and the reader are pinned to each other rather
    than to a fixture's idea of the document.

    The stage directory doubles as the retained report directory here: unlike
    the hook's, it outlives the call, so naming it is truthful.
    """

    def retained(self, directory: Path) -> Path:
        """A copy of the staged reports where the hook keeps them: elsewhere."""
        destination = self.root / "evidence" / self.head / "macos-latest"
        shutil.copytree(directory, destination)
        return destination

    def test_the_recorded_report_dir_is_exactly_what_was_passed(self) -> None:
        record = self.staged("alpha")
        directory = self.stage(record)
        self.report(directory, record)
        retained = self.retained(directory)
        document = json.loads(
            local_evidence.record_cells(
                str(self.plan_path),
                str(directory),
                "macos-latest",
                self.base,
                self.head,
                report_dir=str(retained),
            )
        )
        self.assertEqual(str(retained), document["host"]["report_dir"])
        self.assertNotIn("~/.rusty-biscuit", document["host"]["report_dir"])
        for cell in document["cells"]:
            self.assertTrue((retained / cell["report"]).is_file(), cell["report"])

    def test_an_empty_report_dir_is_refused(self) -> None:
        # Spec section 2: the receipt records where the reports are retained so
        # a reviewer can ask for them. Nothing may invent that path.
        record = self.staged("alpha")
        directory = self.stage(record)
        self.report(directory, record)
        for empty in ("", "   "):
            with self.subTest(report_dir=repr(empty)):
                with self.assertRaisesRegex(ValueError, "--report-dir"):
                    local_evidence.record_cells(
                        str(self.plan_path),
                        str(directory),
                        "macos-latest",
                        self.base,
                        self.head,
                        report_dir=empty,
                    )

    def test_a_report_dir_that_does_not_hold_the_reports_is_refused(self) -> None:
        record = self.staged("alpha")
        directory = self.stage(record)
        self.report(directory, record)
        elsewhere = self.root / "elsewhere"
        elsewhere.mkdir()
        with self.assertRaisesRegex(ValueError, "does not retain L1/alpha.xml"):
            local_evidence.record_cells(
                str(self.plan_path),
                str(directory),
                "macos-latest",
                self.base,
                self.head,
                report_dir=str(elsewhere),
            )

    def test_a_narrowed_test_input_run_is_recorded_with_its_filter(self) -> None:
        # docs/cicd/test-inputs.md: the narrowed cell is planned on
        # ubuntu-latest, run here on macOS, and recorded WITH its filter so it
        # can never read as this host's whole tier. The planner gives such a
        # package no other cell.
        narrow = self.narrow_alpha("ubuntu-latest", "test-input", only=True)
        self.assertEqual(
            {"alpha": (narrow, None), "beta": (None, None)}, self.recorded_on_macos()
        )

    def test_a_test_code_run_is_recorded_with_its_kind_on_its_own_environment_only(self) -> None:
        narrow = self.narrow_alpha("macos-latest", "test-code")
        self.assertEqual((narrow, "test-code"), self.recorded_on_macos()["alpha"])

    def test_this_hosts_own_cell_decides_what_its_run_was(self) -> None:
        # Linux runs selected tests and macOS the whole tier, whichever kind
        # the Linux filter is: the macOS run is of the macOS cell.
        for kind in ("test-input", "test-code"):
            with self.subTest(kind):
                self.narrow_alpha("ubuntu-latest", kind)
                self.assertEqual((None, None), self.recorded_on_macos()["alpha"])

    def narrow_alpha(self, environment: str, kind: str, *, only: bool = False) -> str:
        """Narrow alpha's L1 cell on `environment`; `only` drops its others."""
        selectors = [{"binary_id": "alpha::l1", "match": "exact", "test": "docs::t"}]
        narrow = schema.selector_filter(selectors)
        plan = json.loads(self.plan_path.read_text(encoding="utf-8"))
        for cell in list(plan["cells"]):
            if (cell["package"], cell["gate"]) != ("alpha", "L1"):
                continue
            if cell["environment"] == environment:
                cell.update(test_filter=narrow, filter_kind=kind, selectors=selectors)
            elif only and cell["environment"] == "macos-latest":
                plan["cells"].remove(cell)
                plan["builds"] = [record for record in plan["builds"] if record["key"] != cell["build"]]
        self.plan_path.write_text(schema.canonical(plan), encoding="utf-8")
        return narrow

    def recorded_on_macos(self) -> dict[str, tuple[str | None, str | None]]:
        alpha, beta = self.staged("alpha"), self.staged("beta")
        directory = self.stage(alpha, beta)
        self.report(directory, alpha)
        self.report(directory, beta)
        document = json.loads(
            local_evidence.record_cells(
                str(self.plan_path),
                str(directory),
                "macos-latest",
                self.base,
                self.head,
                report_dir=str(directory),
            )
        )
        self.assertEqual([], schema.validate_receipt(document))
        return {
            cell["package"]: (cell.get("test_filter"), cell.get("filter_kind")) for cell in document["cells"]
        }

    def test_a_passing_run_publishes_measured_cells_that_verify_back(self) -> None:
        record = self.staged("alpha")
        directory = self.stage(record)
        self.report(directory, record)
        contents = local_evidence.record_cells(
            str(self.plan_path),
            str(directory),
            "macos-latest",
            self.base,
            self.head,
            report_dir=str(directory),
        )
        document = json.loads(contents)
        self.assertEqual([], schema.validate_receipt(document))
        cell = document["cells"][0]
        self.assertEqual("pass", cell["outcome"])
        self.assertEqual(
            {"total": 3, "passed": 3, "failed": 0, "skipped": 0, "errored": 0},
            cell["counts"],
        )
        self.assertEqual(12, cell["duration_s"])

        # Read back through the consumer, not through the fixture's own idea of
        # the document: the receipt must satisfy the very cell it claims.
        self.publish(contents)
        accepted, rejections = target("verify_cells")(
            str(self.plan_path), self.base, self.head
        )
        self.assertEqual(["alpha/macos-latest/L1"], self.keys(accepted))
        self.assertEqual([], rejections)
        self.assertEqual("3 test(s), 0 failed, 12s", accepted[0]["measurements"])

    def test_recording_the_same_run_twice_produces_identical_bytes(self) -> None:
        record = self.staged("alpha")
        directory = self.stage(record)
        self.report(directory, record)
        first = local_evidence.record_cells(
            str(self.plan_path),
            str(directory),
            "macos-latest",
            self.base,
            self.head,
            report_dir=str(directory),
        )
        self.publish(first)
        second = local_evidence.record_cells(
            str(self.plan_path),
            str(directory),
            "macos-latest",
            self.base,
            self.head,
            report_dir=str(directory),
        )
        self.assertEqual(first, second)
        self.assertEqual(first, schema.canonical(json.loads(second)))

    def test_a_same_head_retry_replaces_its_cell_and_preserves_prior_cells(self) -> None:
        alpha = self.staged("alpha", exit_code=100)
        beta = self.staged("beta")
        directory = self.stage(alpha, beta)
        self.report(directory, alpha, failures=["boom"])
        self.report(directory, beta)
        prior = local_evidence.record_cells(
            str(self.plan_path),
            str(directory),
            "macos-latest",
            self.base,
            self.head,
            report_dir=str(directory),
        )
        prior_path = self.root / "prior-receipt.json"
        prior_path.write_text(prior, encoding="utf-8")

        rerun = self.staged("alpha", duration_s=7)
        self.stage(rerun)
        self.report(directory, rerun)
        merged = json.loads(
            local_evidence.record_cells(
                str(self.plan_path),
                str(directory),
                "macos-latest",
                self.base,
                self.head,
                report_dir=str(directory),
                prior_receipt_path=str(prior_path),
            )
        )

        cells = {cell["package"]: cell for cell in merged["cells"]}
        self.assertEqual(["alpha", "beta"], sorted(cells))
        self.assertEqual("pass", cells["alpha"]["outcome"])
        self.assertEqual(7, cells["alpha"]["duration_s"])
        self.assertEqual("pass", cells["beta"]["outcome"])

    def test_a_complete_failure_is_published_for_diagnosis(self) -> None:
        record = self.staged("alpha", exit_code=100)
        directory = self.stage(record)
        self.report(directory, record, failures=["boom"])
        contents = local_evidence.record_cells(
            str(self.plan_path),
            str(directory),
            "macos-latest",
            self.base,
            self.head,
            report_dir=str(directory),
        )
        self.publish(contents)
        accepted, rejections = target("verify_cells")(
            str(self.plan_path), self.base, self.head
        )
        self.assertEqual([], accepted)
        self.assertEqual(1, len(rejections), rejections)
        self.assertTrue(rejections[0].startswith("failed-cell: alpha/macos-latest/L1"), rejections)

    def test_a_gate_that_produced_no_report_is_not_reusable(self) -> None:
        # A compile failure: nextest emits no XML, so the run has an exit code
        # and no attributable outcome.
        record = self.staged("alpha", exit_code=101, report_present=False)
        directory = self.stage(record)
        contents = local_evidence.record_cells(
            str(self.plan_path),
            str(directory),
            "macos-latest",
            self.base,
            self.head,
            report_dir=str(directory),
        )
        self.assertEqual("partial", json.loads(contents)["cells"][0]["completion"])
        self.publish(contents)
        accepted, rejections = target("verify_cells")(
            str(self.plan_path), self.base, self.head
        )
        self.assertEqual([], accepted)
        self.assertTrue(
            any(reason.startswith("incomplete-run:") for reason in rejections), rejections
        )

    def test_a_run_that_staged_nothing_publishes_nothing(self) -> None:
        directory = self.stage()
        with self.assertRaisesRegex(ValueError, "staged no L1/L2/browser report"):
            local_evidence.record_cells(
                str(self.plan_path),
                str(directory),
                "macos-latest",
                self.base,
                self.head,
                report_dir=str(directory),
            )

    def test_lint_and_check_are_never_published_from_a_local_run(self) -> None:
        # They stage no report, so a local receipt can never claim them; the
        # plan keeps them as CI-origin cells.
        directory = self.stage(
            {**self.staged("alpha"), "tier": "lint"},
            {**self.staged("alpha"), "tier": "check"},
        )
        with self.assertRaisesRegex(ValueError, "staged no L1/L2/browser report"):
            local_evidence.record_cells(
                str(self.plan_path),
                str(directory),
                "macos-latest",
                self.base,
                self.head,
                report_dir=str(directory),
            )

    def test_an_advanced_base_can_record_measured_cells(self) -> None:
        record = self.staged("alpha")
        directory = self.stage(record)
        self.report(directory, record)
        self.git("checkout", "-q", "-b", "advanced", self.base)
        self.git("commit", "-q", "--allow-empty", "-m", "advance")
        advanced = self.git("rev-parse", "HEAD")
        plan = json.loads(self.plan_path.read_text(encoding="utf-8"))
        plan["base"] = advanced
        self.plan_path.write_text(schema.canonical(plan), encoding="utf-8")
        receipt = json.loads(local_evidence.record_cells(
            str(self.plan_path), str(directory), "macos-latest", advanced, self.head,
            report_dir=str(directory),
        ))
        self.assertEqual(advanced, receipt["base"])
        self.assertEqual("pass", receipt["cells"][0]["outcome"])


class BackendProofTests(EvidenceFixture):
    """A Level 2 cell is evidence only if a backend actually drove a test.

    An installed backend plus zero backend tests is not evidence: a Level 2
    suite whose backend is absent *skips*, and nextest prints PASS in about
    0.02 s. These fixtures pin the receipt's refusal to call that a tested cell.
    """

    def l2_plan_cells(self) -> None:
        plan = json.loads(self.plan_path.read_text(encoding="utf-8"))
        # An executing L2 cell names the backends its producer must prove
        # (plan schema 6): here the one tmux the package declares.
        plan["cells"].append({**self.plan_cell("alpha", "macos-latest", "L2"), "backends": ["tmux"]})
        for entry in plan["packages"]:
            if entry["package"] == "alpha":
                entry["gates"] = ["L1", "L2"]
                entry["tiers"] = ["L1", "L2"]
                entry["l2_backends"] = ["tmux"]
        plan["job_estimate"] = len(plan["cells"])
        # The added L2 cell executes, so it owes a build: the macOS record it
        # shares with alpha's own L1 cell on that producer.
        plan_fixtures.finalize_plan(plan)
        self.assertEqual([], schema.validate_resolved_plan(plan))
        self.plan_path.write_text(schema.canonical(plan), encoding="utf-8")

    def staged_l2(self, *, required: list[str], ran: list[str]) -> Path:
        record = self.staged("alpha", gate="L2")
        directory = self.stage(self.staged("alpha"), record)
        self.report(directory, self.staged("alpha"))
        self.report(directory, record)
        (directory / "gate-backends.jsonl").write_text(
            json.dumps({"package": "alpha", "gate": "L2", "backends": required}) + "\n",
            encoding="utf-8",
        )
        (directory / "backend-executions.jsonl").write_text(
            "".join(
                json.dumps({"backend": backend, "test": "level2::x", "decision": "run"})
                + "\n"
                for backend in ran
            ),
            encoding="utf-8",
        )
        return directory

    def cells_of(self, directory: Path) -> dict[str, dict]:
        contents = local_evidence.record_cells(
            str(self.plan_path),
            str(directory),
            "macos-latest",
            self.base,
            self.head,
            report_dir=str(directory),
        )
        return {cell["gate"]: cell for cell in json.loads(contents)["cells"]}

    def test_a_proven_backend_is_named_on_the_cell(self) -> None:
        self.l2_plan_cells()
        cells = self.cells_of(self.staged_l2(required=["tmux"], ran=["tmux"]))
        self.assertEqual(["tmux"], cells["L2"]["backends"])
        self.assertEqual("complete", cells["L2"]["completion"])

    def test_a_backend_that_never_ran_makes_the_cell_unreusable(self) -> None:
        self.l2_plan_cells()
        directory = self.staged_l2(required=["tmux"], ran=[])
        cells = self.cells_of(directory)
        self.assertEqual([], cells["L2"]["backends"])
        self.assertEqual("partial", cells["L2"]["completion"])

        self.publish(
            local_evidence.record_cells(
                str(self.plan_path),
                str(directory),
                "macos-latest",
                self.base,
                self.head,
                report_dir=str(directory),
            )
        )
        accepted, rejections = target("verify_cells")(
            str(self.plan_path), self.base, self.head
        )
        self.assertEqual(
            ["alpha/macos-latest/L1"],
            self.keys(accepted),
            "an unproven L2 cell must stay scheduled while its L1 sibling is reused",
        )
        self.assertTrue(
            any("incomplete-run" in reason for reason in rejections), rejections
        )

    def test_only_a_required_backend_counts(self) -> None:
        # A backend that ran but was not required by this invocation belongs to
        # some other package's suite; the execution records name a test, not a
        # package, so the required list is what attributes them.
        self.l2_plan_cells()
        cells = self.cells_of(self.staged_l2(required=["tmux"], ran=["tmux", "kitty"]))
        self.assertEqual(["tmux"], cells["L2"]["backends"])

    def test_an_l1_cell_needs_no_backend_proof(self) -> None:
        self.l2_plan_cells()
        cells = self.cells_of(self.staged_l2(required=["tmux"], ran=[]))
        self.assertEqual("complete", cells["L1"]["completion"])
        self.assertEqual([], cells["L1"]["backends"])


class CrossCheckPublicationTests(EvidenceFixture):
    """AC5 / spec 3.8: a cross-check run becomes a receipt, or says why not.

    `cross-check` ships the developer's local tree — uncommitted work included —
    to a standing clone, so most of its runs must publish nothing. These
    fixtures pin the boundary in both directions.
    """

    def setUp(self) -> None:
        super().setUp()
        self.head_tree = self.git("rev-parse", f"{self.head}^{{tree}}")
        # The plan's wsl2-ubuntu L1 cells for alpha/beta already exist.
        record = self.staged("alpha")
        self.directory = self.stage(record)
        self.report(self.directory, record)
        self.report_path = self.directory / record["xml"]

    def publish_cross_check(self, **overrides) -> str:
        arguments = {
            "plan_path": str(self.plan_path),
            "package": "alpha",
            "report": str(self.report_path),
            "exit_code": 0,
            "duration_s": 61,
            "tested_tree": self.head_tree,
            "remote_dirty": False,
            "run_filters": "",
            "base": self.base,
            "head": self.head,
        }
        arguments.update(overrides)
        return local_evidence.record_cross_check(**arguments)

    def test_an_exact_tree_clean_unfiltered_run_publishes_and_verifies(self) -> None:
        contents = self.publish_cross_check()
        document = json.loads(contents)
        self.assertEqual("wsl2-ubuntu", document["environment"])
        self.assertEqual(self.head_tree, document["tree"])
        self.publish(contents, environment="wsl2-ubuntu")
        accepted, rejections = target("verify_cells")(
            str(self.plan_path), self.base, self.head
        )
        self.assertEqual(["alpha/wsl2-ubuntu/L1"], self.keys(accepted))
        self.assertEqual([], rejections)

    def test_a_verified_archive_run_records_the_build_it_actually_ran(self) -> None:
        """Task 6.3: an exact-tree receipt names the build key and digest.

        The archive is the program the cell tested; without the key and the
        producer's realized digest the receipt says only that *something*
        passed on that tree.
        """
        contents = self.publish_cross_check(
            build_key="0f1e2d3c4b5a6978", build_digest="9a8b7c6d5e4f3021"
        )
        document = json.loads(contents)
        self.assertEqual(
            {"key": "0f1e2d3c4b5a6978", "digest": "9a8b7c6d5e4f3021"},
            document["cells"][0]["build"],
        )
        self.assertEqual([], schema.validate_receipt(document))
        # And it is still ordinary evidence: naming a build changes nothing
        # about which cell it satisfies.
        self.publish(contents, environment="wsl2-ubuntu")
        accepted, rejections = target("verify_cells")(
            str(self.plan_path), self.base, self.head
        )
        self.assertEqual(["alpha/wsl2-ubuntu/L1"], self.keys(accepted))
        self.assertEqual([], rejections)

    def test_a_run_that_named_no_archive_records_no_build(self) -> None:
        # The native path — and every receipt written before archives existed —
        # must stay valid rather than carry a half-named build.
        document = json.loads(self.publish_cross_check(build_key="0f1e2d3c4b5a6978"))
        self.assertNotIn("build", document["cells"][0])
        self.assertEqual([], schema.validate_receipt(document))

    def test_a_patched_tree_publishes_nothing(self) -> None:
        with self.assertRaisesRegex(ValueError, "is not this head's tree"):
            self.publish_cross_check(tested_tree="0" * 40)

    def test_a_dirty_remote_worktree_publishes_nothing(self) -> None:
        with self.assertRaisesRegex(ValueError, "dirty"):
            self.publish_cross_check(remote_dirty=True)

    def test_a_filtered_run_publishes_nothing(self) -> None:
        with self.assertRaisesRegex(ValueError, "narrowed by"):
            self.publish_cross_check(run_filters="level2_")

    def test_a_package_outside_the_plan_publishes_nothing(self) -> None:
        with self.assertRaisesRegex(ValueError, "has no gamma/wsl2-ubuntu/L1 cell"):
            self.publish_cross_check(package="gamma")

    def test_a_run_with_no_report_publishes_nothing(self) -> None:
        self.report_path.unlink()
        with self.assertRaisesRegex(ValueError, "no usable report"):
            self.publish_cross_check()

    def test_a_complete_remote_failure_is_still_evidence(self) -> None:
        record = self.staged("alpha", exit_code=100)
        self.report(self.directory, record, failures=["boom"])
        contents = self.publish_cross_check(exit_code=100)
        self.assertEqual("fail", json.loads(contents)["cells"][0]["outcome"])

    def test_a_hook_receipt_and_a_cross_check_receipt_combine(self) -> None:
        # AC5 end to end: macOS from the hook, WSL from cross-check, one answer.
        self.publish(
            local_evidence.record_cells(
                str(self.plan_path),
                str(self.directory),
                "macos-latest",
                self.base,
                self.head,
                report_dir=str(self.directory),
            )
        )
        self.publish(self.publish_cross_check(), environment="wsl2-ubuntu")
        accepted, rejections = target("verify_cells")(
            str(self.plan_path), self.base, self.head
        )
        self.assertEqual(
            ["alpha/macos-latest/L1", "alpha/wsl2-ubuntu/L1"], self.keys(accepted)
        )
        self.assertEqual([], rejections)


class GateGlobalInputTests(EvidenceFixture):
    """Design Decision 4: one per-gate input classification, two consumers."""

    def test_every_gate_carries_the_shared_global_inputs(self) -> None:
        for gate in schema.GATES:
            with self.subTest(gate=gate):
                inputs = local_evidence.gate_global_inputs(gate)
                for shared in ("Cargo.lock", "Cargo.toml", "rust-toolchain.toml", ".cargo"):
                    self.assertIn(shared, inputs)

    def test_orchestration_files_move_no_gate_identity(self) -> None:
        # A workflow decides what CI runs, never what a local gate produces,
        # so editing one leaves every published cell reusable
        # (fixes/2026-09-18-ci-cadence, decision 5). Measured on the branch
        # that motivated it: one workflow edit invalidated 38 cells and cost
        # a 45-minute pre-push.
        orchestration = {
            ".github/ci/environments.json",
            ".github/workflows/_package-ci.yml",
            ".github/workflows/_wsl-ci.yml",
            ".github/workflows/ci.yml",
            ".github/actions",
        }
        for gate in schema.GATES:
            with self.subTest(gate=gate):
                inputs = set(local_evidence.gate_global_inputs(gate))
                self.assertEqual(set(), inputs & orchestration)
                # And the inputs that DO change a local gate's product stay.
                self.assertLessEqual({"Cargo.lock", "rust-toolchain.toml"}, inputs)
                # The Just files are read by recipe (`DelegatedIdentityTests`),
                # never as whole paths: as paths they made every edit under
                # `just/` invalidate every published cell.
                self.assertEqual(set(), inputs & {"justfile", "just"})

    def test_clippy_configuration_moves_only_the_lint_identity(self) -> None:
        self.assertIn("clippy.toml", local_evidence.gate_global_inputs("lint"))
        for gate in ("check", "L1", "L2"):
            self.assertNotIn("clippy.toml", local_evidence.gate_global_inputs(gate))

    def test_the_test_tiers_share_one_classification(self) -> None:
        self.assertEqual(
            local_evidence.gate_global_inputs("L1"),
            local_evidence.gate_global_inputs("L2"),
        )
        self.assertIn(".config/nextest.toml", local_evidence.gate_global_inputs("L1"))

    def test_a_lockfile_change_moves_the_identity(self) -> None:
        before = local_evidence.gate_input_identity(self.plan(), "alpha", "L1", self.head)
        self.write("Cargo.lock", "version = 4\n")
        self.git("add", "-A")
        self.git("commit", "-q", "-m", "lockfile")
        after = local_evidence.gate_input_identity(self.plan(), "alpha", "L1", self.git("rev-parse", "HEAD"))
        self.assertNotEqual(before, after)

    def test_a_package_with_no_declared_closure_has_no_input_paths(self) -> None:
        plan = json.loads(self.plan_path.read_text(encoding="utf-8"))
        self.assertEqual(["pkg/alpha"], local_evidence.cell_input_paths(plan, "alpha"))
        for entry in plan["packages"]:
            entry.pop("input_paths", None)
        self.assertIsNone(local_evidence.cell_input_paths(plan, "alpha"))


class ObservationFixture(EvidenceFixture):
    """Version-3 observation collections, built the way a producer writes them."""

    def retained_dir(self, name: str = "retained") -> Path:
        directory = self.root / name
        directory.mkdir(exist_ok=True)
        return directory

    def proof_for(self, directory: Path, package: str, gate: str, outcome: str) -> dict:
        """The proof a rig writes, with the two documents it cites retained."""
        listing = f'{{"package": "{package}", "run": "{directory.name}", "tests": 4}}'
        record = json.dumps(
            {"package": package, "gate": gate, "complete": True, "run": directory.name}
        )
        names = (
            schema.PROOF_EXPECTED_FILE.format(package=package, gate=gate),
            schema.PROOF_COMPLETION_FILE.format(package=package, gate=gate),
        )
        (directory / names[0]).write_text(listing, encoding="utf-8")
        proof = {
            "nextest_version": "0.9.99",
            "target": "aarch64-apple-darwin",
            "expected_listing_digest": hashlib.sha256(listing.encode()).hexdigest(),
        }
        if outcome == "pass":
            (directory / names[1]).write_text(record, encoding="utf-8")
            proof["completion_record_digest"] = hashlib.sha256(record.encode()).hexdigest()
        return proof

    def observation(
        self,
        package: str,
        gate: str = "L1",
        *,
        outcome: str = "pass",
        kind: str = "hook",
        retry_of: str | None = None,
        report_dir: Path | None = None,
        store: str = "host-dir",
        write_report: bool = True,
        **cell_overrides: object,
    ) -> dict:
        directory = report_dir or self.retained_dir()
        cell = self.receipt_cell(package, gate, outcome=outcome, **cell_overrides)
        cell["report"] = cell_overrides.get(
            "report", f"{package}-{gate}-{outcome}-{cell['duration_s']}.xml"
        )
        if outcome == "fail":
            cell.setdefault("failed_tests", ["suite::boom"])
            cell["exit_code"] = 100
            cell["counts"] = {"total": 4, "passed": 3, "failed": 1, "skipped": 0, "errored": 0}
        report = directory / cell["report"]
        if write_report:
            report.write_text(f"<testsuites>{package}{outcome}{cell['duration_s']}</testsuites>")
        digest, size = (
            observation_notes.file_digest(report) if report.is_file() else ("0" * 64, 0)
        )
        document = {
            "producer": {
                "kind": kind,
                "host": {"os": "Darwin", "kernel": "Darwin 27", "report_dir": str(directory)},
            },
            "base": self.base,
            "scope_identity": "00112233445566778899aabb",
            "completion": "complete",
            "cell": cell,
            "reports": [
                {"path": cell["report"], "sha256": digest, "bytes": size, "store": store}
            ],
        }
        if kind != "hook":
            document["proof"] = self.proof_for(directory, package, gate, outcome)
        if retry_of:
            document["retry_of"] = retry_of
        return observation_notes.with_identity(document)

    def collection(
        self, observations: list[dict], environment: str = "macos-latest", commit: str | None = None
    ) -> dict:
        commit = commit or self.head
        return {
            "schema_version": schema.COLLECTION_SCHEMA_VERSION,
            "environment": environment,
            "head": commit,
            "tree": self.git("rev-parse", f"{commit}^{{tree}}"),
            "observations": sorted(observations, key=lambda o: o["observation_id"]),
        }

    def verify(self, base: str | None = None, head: str | None = None, **kwargs):
        return local_evidence.verify_cells(
            str(self.plan_path), base or self.base, head or self.head, **kwargs
        )

    def accepted_keys(self, **kwargs) -> list[str]:
        accepted, _ = self.verify(**kwargs)
        return self.keys(accepted)


COMMAND_FIXTURE = Path(__file__).resolve().parent / "fixtures" / "command-record" / "macos-lint.json"


class LintCommandTests(ObservationFixture):
    """A version-4 note's lint record against a plan's Linux lint cell, through
    the real `ci-planner notes-helper`. What makes a record qualify is held in
    `evidence-client/lib/tests/l1/lint_credit.rs`."""

    NATIVE = {"macos-latest": {"state": "eligible"}, "windows-latest": {"state": "refused", "reason": "alpha compiles build.rs"}}

    def plan(self, **lint: object) -> dict:
        document = super().plan()
        settings = {entry["name"]: entry for entry in json.loads(COMMAND_FIXTURE.read_text())["plan"]["environments"]}
        for entry in document["environments"]:
            entry["build"] = settings[entry["name"]]["build"]
        document["rust_toolchain"] = "1.98.1"
        document["event"] = "pull_request"
        document["packages"][0]["gates"] = ["lint", "L1"]
        cell = {
            **self.plan_cell("alpha", "ubuntu-latest", "lint"),
            "compile_coverage_from": "lint",
            "native_lint": self.NATIVE,
            **lint,
        }
        document["cells"].append(cell)
        return plan_fixtures.finalize_plan(document)

    def record(self, environment: str = "macos-latest", commit: str | None = None, **execution: object) -> dict:
        commit = commit or self.head
        record = json.loads(COMMAND_FIXTURE.read_text())["record"]
        record["proof"]["execution"].update(execution)
        members = {
            name: text.replace("b" * 40, commit).replace("macos-latest", environment)
            for name, text in record["members"].items()
        }
        observation = {name: value for name, value in record["observation"].items() if name != "observation_id"}
        for name, field in (("status.json", "status"), ("completion.json", "completion")):
            content = members[name].encode()
            observation[field].update(sha256=hashlib.sha256(content).hexdigest(), bytes=len(content))
        stated = {"head": commit, "tree": self.git("rev-parse", f"{commit}^{{tree}}")}
        observation.update(stated, environment=environment)
        record["proof"]["binding"].update(stated)
        record["proof"]["binding"]["cell"]["environment"] = environment
        return {
            "observation": observation_notes.with_identity(observation),
            "proof": record["proof"],
            "members": members,
        }

    def note(self, *records: dict, observations: tuple[dict, ...] = (), environment: str = "macos-latest") -> dict:
        collection = self.collection(list(observations), environment)
        return observation_notes.collection_of(
            environment, collection["head"], collection["tree"], collection["observations"], records
        )

    def lint(self, accepted: list[dict]) -> dict | None:
        return next((entry for entry in accepted if entry["gate"] == "lint"), None)

    def test_a_portable_macos_lint_satisfies_the_linux_cell_beside_the_notes_tests(self) -> None:
        self.assertEqual([], schema.validate_resolved_plan(self.plan()))
        record = self.record()
        self.add_note("macos-latest", self.note(record, observations=(self.observation("alpha"),)))
        accepted, rejections = self.verify()
        self.assertEqual([], rejections)
        self.assertEqual(["alpha/macos-latest/L1", "alpha/ubuntu-latest/lint"], self.keys(accepted))
        lint = self.lint(accepted)
        self.assertEqual(("pass", "macos-latest"), (lint["outcome"], lint["supplied_by"]))
        self.assertEqual(
            {
                "ref": "refs/notes/ci-local/macos-latest",
                "commit": self.head,
                "observation": record["observation"]["observation_id"],
            },
            lint["evidence"],
        )

    def test_a_note_of_a_lint_alone_satisfies_the_linux_cell_and_no_test(self) -> None:
        self.add_note("macos-latest", self.note(self.record()))
        accepted, rejections = self.verify()
        self.assertEqual([], rejections)
        self.assertEqual(["alpha/ubuntu-latest/lint"], self.keys(accepted))

    def publish_receipt(self, *arguments: str) -> tuple[int, str, dict | None]:
        """`publish-receipt` of the head's macOS note, and that note."""
        ended = subprocess.run(
            [sys.executable, str(Path(observation_notes.__file__)), "publish-receipt", "--head", self.head,
             "--environment", "macos-latest", "--no-push", *arguments],
            capture_output=True, text=True, check=False,
        )
        text = observation_notes.read_note(observation_notes.ref_for("macos-latest"), self.head)
        return ended.returncode, ended.stderr, json.loads(text) if text else None

    def test_lints_are_published_without_a_receipt_and_the_reader_credits_them(self) -> None:
        commands = self.root / "commands.json"
        commands.write_text(json.dumps([self.record()]))
        status, stderr, note = self.publish_receipt("--commands", str(commands))
        self.assertEqual(4, status, stderr)
        self.assertEqual((4, 0, 1), (note["schema_version"], len(note["observations"]), len(note["commands"])))
        self.assertEqual(["alpha/ubuntu-latest/lint"], self.accepted_keys())

    def test_a_publication_of_nothing_writes_no_note(self) -> None:
        commands = self.root / "commands.json"
        self.assertEqual((2, None), self.publish_receipt("--plan", str(self.plan_path))[::2])
        self.assertEqual((2, None), self.publish_receipt("--receipt", str(commands))[::2])
        oversized = self.record()
        oversized["members"]["log.txt"] = "x" * schema.COMMAND_COLLECTION_SIZE_LIMIT
        for records, reason in (([], "no command record"), ([oversized], "over the")):
            with self.subTest(reason):
                commands.write_text(json.dumps(records))
                status, stderr, note = self.publish_receipt("--commands", str(commands))
                self.assertEqual((3, None), (status, note), stderr)
                self.assertIn(reason, stderr)

    def test_a_refused_environment_is_rejected_with_the_plans_reason(self) -> None:
        self.add_note("windows-latest", self.note(self.record("windows-latest"), environment="windows-latest"))
        accepted, rejections = self.verify()
        self.assertEqual([], accepted)
        self.assertTrue(any(r.startswith("native-lint-refused:") and "alpha compiles build.rs" in r for r in rejections), rejections)

    def test_a_wsl2_note_supplies_no_lint(self) -> None:
        self.add_note("wsl2-ubuntu", self.note(self.record("wsl2-ubuntu"), environment="wsl2-ubuntu"))
        self.assertEqual([], self.verify()[0])

    def test_no_test_result_or_legacy_receipt_stands_for_a_lint(self) -> None:
        self.add_note("ubuntu-latest", self.collection([self.observation("alpha")], "ubuntu-latest"))
        self.assertIsNone(self.lint(self.verify()[0]))
        legacy = {
            "schema_version": schema.LEGACY_RECEIPT_SCHEMA_VERSION,
            "environment": "ubuntu-latest",
            "head": self.head,
            "tree": self.git("rev-parse", f"{self.head}^{{tree}}"),
        }
        self.assertIn("alpha/ubuntu-latest/L1", self.with_note(legacy))
        self.assertNotIn("alpha/ubuntu-latest/lint", self.with_note(legacy))

    def with_note(self, document: dict) -> list[str]:
        self.add_note("ubuntu-latest", document)
        return self.keys(self.verify()[0])

    def test_a_malformed_command_record_costs_only_the_lint(self) -> None:
        broken = self.record()
        broken["proof"]["schema_version"] = 7
        self.add_note("macos-latest", self.note(broken, observations=(self.observation("alpha"),)))
        accepted, rejections = self.verify()
        self.assertEqual(["alpha/macos-latest/L1"], self.keys(accepted))
        self.assertTrue(any("holds no readable command records" in r for r in rejections), rejections)

    def test_a_failed_helper_leaves_the_lint_scheduled(self) -> None:
        self.add_note("macos-latest", self.note(self.record(), observations=(self.observation("alpha"),)))
        for body in ("exit 3", "read -r line; echo '{\"cells\": 7, \"rejections\": []}'",
                     "read -r line; echo '{\"cells\": [{\"package\": \"alpha\"}], \"rejections\": []}'"):
            with self.subTest(body):
                local_evidence.close_helpers()
                stub = self.root / "stub-planner"
                stub.write_text(f"#!/bin/sh\n{body}\n", encoding="utf-8")
                stub.chmod(0o755)
                with unittest.mock.patch.dict(os.environ, {"BISCUIT_CI_PLANNER": str(stub)}), \
                        contextlib.redirect_stderr(io.StringIO()):
                    accepted, rejections = self.verify()
                self.assertEqual(["alpha/macos-latest/L1"], self.keys(accepted))
                self.assertTrue(any("no recorded lint could be judged" in r for r in rejections), rejections)
        local_evidence.close_helpers()

    def test_publication_unions_lint_records_and_keeps_both_kinds(self) -> None:
        def publish(observations: list[dict], commands: list[dict]) -> dict:
            observation_notes.publish("macos-latest", self.head, observations, commands=commands, remote=None)
            text = observation_notes.read_note(observation_notes.ref_for("macos-latest"), self.head)
            return schema.loads_strict(text)

        record, other = self.record(), self.record(mode="archive")
        other["observation"] = observation_notes.with_identity({**other["observation"], "gate_input_identity": "0" * 12})
        self.assertEqual(3, publish([self.observation("alpha")], [])["schema_version"])
        first = publish([], [record])
        self.assertEqual((4, 1, 1), (first["schema_version"], len(first["observations"]), len(first["commands"])))
        self.assertEqual(first, publish([], [record]), "republication changes nothing")
        both = publish([self.observation("beta")], [other])
        self.assertEqual((2, 2), (len(both["observations"]), len(both["commands"])))
        self.assertEqual([], schema.validate_command_collection(both))
        changed = {**record, "members": {**record["members"], "status.json": "{}"}}
        with self.assertRaisesRegex(observation_notes.PublicationError, "exists with different content"):
            publish([], [changed])

    def test_lint_records_too_large_for_a_note_do_not_cost_the_tests(self) -> None:
        record = self.record()
        record["members"]["log.txt"] = "x" * schema.COMMAND_COLLECTION_SIZE_LIMIT
        with self.assertRaises(observation_notes.NoteTooLarge):
            observation_notes.publish("macos-latest", self.head, [], commands=[record], remote=None)
        receipt, commands = self.root / "receipt.json", self.root / "commands.json"
        observation = self.observation("alpha")
        cell = observation["cell"]
        receipt.write_text(json.dumps(self.receipt(
            "macos-latest", [cell], host={"os": "MacOS", "kernel": "Darwin", "report_dir": str(self.retained_dir())}
        )))
        script = str(Path(observation_notes.__file__))
        arguments = [sys.executable, script, "publish-receipt", "--receipt", str(receipt), "--plan", str(self.plan_path),
                     "--head", self.head, "--environment", "macos-latest", "--commands", str(commands), "--no-push"]

        def run(records: object) -> tuple[int, str, dict]:
            commands.write_text(json.dumps(records))
            ended = subprocess.run(arguments, capture_output=True, text=True, check=False)
            text = observation_notes.read_note(observation_notes.ref_for("macos-latest"), self.head)
            return ended.returncode, ended.stderr, json.loads(text or "{}")

        status, stderr, _ = run({"not": "a list"})
        self.assertEqual(3, status, stderr)
        status, stderr, note = run([record])
        self.assertEqual((4, 3), (status, note["schema_version"]), stderr)
        self.assertIn("no lint recorded", stderr)
        status, stderr, note = run([self.record()])
        self.assertEqual((4, 4, 1), (status, note["schema_version"], len(note["commands"])), stderr)


class ObservationCollectionTests(ObservationFixture):
    def test_a_cell_with_a_maintenance_check_needs_a_result_that_ran_it(self) -> None:
        plan = json.loads(self.plan_path.read_text(encoding="utf-8"))
        (cell,) = [entry for entry in plan["cells"]
                   if (entry["package"], entry["environment"], entry["gate"]) == ("alpha", "macos-latest", "L1")]
        cell["companions"] = [{
            "name": "sweep", "recipe": "bash scripts/sweep-tests.sh", "environment": "macos-latest",
            "counts": None, "counts_reason": "a maintenance suite reports one result per listed case",
            "maintenance": {"cases": ["one"], "inputs": ["docs/unrelated.md"]},
        }]
        self.plan_path.write_text(schema.canonical(plan), encoding="utf-8")
        identity = hosted_observations.maintenance_gate_identity(plan, cell, self.head)

        # The same tree, but a run that never executed the check.
        self.add_note("macos-latest", self.collection([self.observation("alpha")]))
        accepted, rejections = self.verify()
        self.assertEqual([], self.keys(accepted))
        self.assertIn("does not record the maintenance check(s) sweep", "\n".join(rejections))

        ran = self.observation("alpha", gate_input_identity=identity)
        self.add_note("macos-latest", self.collection([ran]))
        self.assertEqual(["alpha/macos-latest/L1"], self.accepted_keys())

    def test_a_collection_credits_every_package_it_holds(self) -> None:
        self.add_note(
            "macos-latest",
            self.collection([self.observation("alpha"), self.observation("beta")]),
        )
        accepted, rejections = self.verify()
        self.assertEqual(
            ["alpha/macos-latest/L1", "beta/macos-latest/L1"], self.keys(accepted)
        )
        self.assertEqual([], rejections)
        self.assertTrue(all("observation" in cell["evidence"] for cell in accepted))
        self.assertTrue(all(cell["origin"] == "local" for cell in accepted))

    def test_the_coverage_boundary_commit_is_a_candidate(self) -> None:
        # Beta's inputs never changed between the base and the head, so a pass
        # recorded ON the base commit still describes the head.
        self.add_note(
            "macos-latest",
            self.collection([self.observation("beta")], commit=self.base),
            self.base,
        )
        accepted, _ = self.verify()
        self.assertEqual(["beta/macos-latest/L1"], self.keys(accepted))
        self.assertEqual("prior-local", accepted[0]["origin"])

    def test_a_changed_gate_input_on_the_boundary_is_refused(self) -> None:
        self.add_note(
            "macos-latest",
            self.collection([self.observation("alpha")], commit=self.base),
            self.base,
        )
        accepted, rejections = self.verify()
        self.assertEqual([], accepted)
        self.assertTrue(any(r.startswith("gate-inputs-changed") for r in rejections))

    def test_a_newer_failure_beats_an_older_pass_of_equivalent_inputs(self) -> None:
        self.add_note(
            "macos-latest",
            self.collection([self.observation("beta")], commit=self.base),
            self.base,
        )
        self.add_note(
            "macos-latest",
            self.collection([self.observation("beta", outcome="fail")]),
        )
        accepted, rejections = self.verify()
        self.assertEqual([], accepted)
        self.assertTrue(any(r.startswith("failed-cell") for r in rejections))

    def test_a_later_passing_commit_restores_reuse_over_an_older_failure(self) -> None:
        self.add_note(
            "macos-latest",
            self.collection([self.observation("beta", outcome="fail")], commit=self.base),
            self.base,
        )
        self.add_note("macos-latest", self.collection([self.observation("beta")]))
        self.assertEqual(["beta/macos-latest/L1"], self.accepted_keys())

    def test_a_retry_that_passes_supersedes_the_failure_it_names(self) -> None:
        failed = self.observation("alpha", outcome="fail")
        passed = self.observation("alpha", retry_of=failed["observation_id"])
        self.add_note("macos-latest", self.collection([failed, passed]))
        self.assertEqual(["alpha/macos-latest/L1"], self.accepted_keys())

    def test_a_retry_that_fails_supersedes_the_pass_it_names(self) -> None:
        passed = self.observation("alpha")
        failed = self.observation("alpha", outcome="fail", retry_of=passed["observation_id"])
        self.add_note("macos-latest", self.collection([passed, failed]))
        accepted, _ = self.verify()
        self.assertEqual([], accepted)

    def test_unlinked_disagreeing_observations_on_one_commit_conflict(self) -> None:
        self.add_note(
            "macos-latest",
            self.collection(
                [self.observation("alpha"), self.observation("alpha", outcome="fail")]
            ),
        )
        accepted, rejections = self.verify()
        self.assertEqual([], accepted)
        self.assertTrue(any(r.startswith("conflicting-evidence") for r in rejections))

    def test_unlinked_agreeing_passes_credit_the_cell_once(self) -> None:
        self.add_note(
            "macos-latest",
            self.collection(
                [self.observation("alpha"), self.observation("alpha", duration_s=99)]
            ),
        )
        self.assertEqual(["alpha/macos-latest/L1"], self.accepted_keys())

    def test_results_on_unordered_commits_conflict(self) -> None:
        # Two parents of a merge: neither descends from the other.
        self.git("checkout", "-q", "-b", "side", self.base)
        self.write("docs/side.md", "side\n")
        self.git("add", "-A")
        self.git("commit", "-q", "-m", "side")
        side = self.git("rev-parse", "HEAD")
        self.git("checkout", "-q", "main")
        self.git("merge", "-q", "--no-ff", "-m", "merge", "side")
        merged = self.git("rev-parse", "HEAD")
        self.add_note("macos-latest", self.collection([self.observation("beta")], commit=self.head), self.head)
        self.add_note(
            "macos-latest",
            self.collection([self.observation("beta", outcome="fail")], commit=side),
            side,
        )
        accepted, rejections = self.verify(head=merged)
        self.assertEqual([], accepted)
        self.assertTrue(any(r.startswith("conflicting-evidence") for r in rejections))

    def test_an_incomplete_observation_neither_credits_nor_supersedes(self) -> None:
        good = self.observation("alpha")
        partial = self.observation("alpha", completion="partial")
        interrupted = {**self.observation("beta"), "completion": "interrupted"}
        interrupted = observation_notes.with_identity(
            {k: v for k, v in interrupted.items() if k != "observation_id"}
        )
        self.add_note(
            "macos-latest", self.collection([good, partial, interrupted])
        )
        accepted, rejections = self.verify()
        self.assertEqual(["alpha/macos-latest/L1"], self.keys(accepted))
        self.assertTrue(any(r.startswith("incomplete-run") for r in rejections))

    def test_a_dangling_retry_link_rejects_the_whole_collection(self) -> None:
        orphan = self.observation("alpha", retry_of="ab" * 32)
        self.add_note("macos-latest", self.collection([orphan]))
        accepted, rejections = self.verify()
        self.assertEqual([], accepted)
        self.assertTrue(any(r.startswith("observation-link-invalid") for r in rejections))

    def test_a_retry_across_cells_is_rejected(self) -> None:
        first = self.observation("alpha")
        crossing = self.observation("beta", retry_of=first["observation_id"])
        self.add_note("macos-latest", self.collection([first, crossing]))
        accepted, rejections = self.verify()
        self.assertEqual([], accepted)
        self.assertTrue(any(r.startswith("observation-link-invalid") for r in rejections))

    def test_an_id_that_is_not_the_identity_of_its_content_is_rejected(self) -> None:
        forged = {**self.observation("alpha"), "observation_id": "ab" * 32}
        self.add_note("macos-latest", self.collection([forged]))
        accepted, rejections = self.verify()
        self.assertEqual([], accepted)
        self.assertTrue(any(r.startswith("observation-id-mismatch") for r in rejections))

    def test_a_note_filed_under_the_wrong_environment_is_credited_to_neither(self) -> None:
        self.add_note(
            "ubuntu-latest",
            self.collection([self.observation("alpha")], environment="macos-latest"),
        )
        accepted, rejections = self.verify()
        self.assertEqual([], accepted)
        self.assertTrue(any(r.startswith("environment-mismatch") for r in rejections))


class ObservationReportTests(ObservationFixture):
    def test_missing_report_bytes_reject_a_pass(self) -> None:
        directory = self.retained_dir()
        observation = self.observation("alpha", report_dir=directory)
        (directory / observation["cell"]["report"]).unlink()
        self.add_note("macos-latest", self.collection([observation]))
        accepted, rejections = self.verify()
        self.assertEqual([], accepted)
        self.assertTrue(any(r.startswith("observation-report-unavailable") for r in rejections))

    def test_altered_report_bytes_reject_a_pass(self) -> None:
        directory = self.retained_dir()
        observation = self.observation("alpha", report_dir=directory)
        (directory / observation["cell"]["report"]).write_text("tampered")
        self.add_note("macos-latest", self.collection([observation]))
        accepted, rejections = self.verify()
        self.assertEqual([], accepted)
        self.assertTrue(any("differ from the recorded digest" in r for r in rejections))

    def test_a_directory_on_another_host_is_accepted_with_provenance(self) -> None:
        observation = self.observation("alpha")
        observation["producer"]["host"]["report_dir"] = str(self.root / "other-host" / "evidence")
        observation = observation_notes.with_identity(
            {k: v for k, v in observation.items() if k != "observation_id"}
        )
        self.add_note("macos-latest", self.collection([observation]))
        accepted, _ = self.verify()
        self.assertEqual(["alpha/macos-latest/L1"], self.keys(accepted))
        self.assertEqual(str(self.root / "other-host" / "evidence"),
                         accepted[0]["evidence"]["host"]["report_dir"])

    def test_an_artifact_reference_needs_a_probe_that_finds_it(self) -> None:
        observation = self.observation("alpha", store="artifact")
        self.add_note("macos-latest", self.collection([observation]))
        with self.subTest("no probe"):
            accepted, rejections = self.verify()
            self.assertEqual([], accepted)
            self.assertTrue(any("cannot be retrieved" in r for r in rejections))
        with self.subTest("expired"):
            self.assertEqual([], self.accepted_keys(report_probe=lambda report, obs: False))
        with self.subTest("retained"):
            self.assertEqual(
                ["alpha/macos-latest/L1"],
                self.accepted_keys(report_probe=lambda report, obs: True),
            )

    def test_a_rig_pass_is_rechecked_against_the_documents_its_proof_cites(self) -> None:
        for what, name in (("listing", schema.PROOF_EXPECTED_FILE), ("record", schema.PROOF_COMPLETION_FILE)):
            for damage in ("missing", "altered"):
                with self.subTest(what=what, damage=damage):
                    directory = self.retained_dir(f"{what}-{damage}")
                    observation = self.observation("alpha", kind="rig", report_dir=directory)
                    cited = directory / name.format(package="alpha", gate="L1")
                    if damage == "missing":
                        cited.unlink()
                    else:
                        cited.write_text("tampered")
                    self.add_note("macos-latest", self.collection([observation]))
                    accepted, rejections = self.verify()
                    self.assertEqual([], accepted)
                    self.assertTrue(
                        any(r.startswith("observation-report-unavailable") for r in rejections),
                        rejections,
                    )

    def test_a_record_that_certifies_another_cell_is_not_proof(self) -> None:
        directory = self.retained_dir()
        observation = self.observation("alpha", kind="rig", report_dir=directory)
        record = directory / schema.PROOF_COMPLETION_FILE.format(package="alpha", gate="L1")
        record.write_text('{"package": "beta", "gate": "L1", "complete": true}')
        document = {k: v for k, v in observation.items() if k != "observation_id"}
        document["proof"] = {
            **document["proof"],
            "completion_record_digest": hashlib.sha256(record.read_bytes()).hexdigest(),
        }
        self.add_note("macos-latest", self.collection([observation_notes.with_identity(document)]))
        accepted, rejections = self.verify()
        self.assertEqual([], accepted)
        self.assertTrue(any("does not certify" in r for r in rejections), rejections)

    def assert_rig_failure_blocks(self, with_proof: bool) -> None:
        failed = self.observation("beta", kind="rig", outcome="fail")
        if not with_proof:
            failed = observation_notes.with_identity(
                {k: v for k, v in failed.items() if k not in ("observation_id", "proof")}
            )
        self.add_note(
            "macos-latest",
            self.collection([self.observation("beta")], commit=self.base),
            self.base,
        )
        self.add_note("macos-latest", self.collection([failed]))
        self.assertEqual([], schema.validate_collection(self.collection([failed])))
        self.assertEqual([], self.accepted_keys())

    def test_a_rig_failure_with_a_listing_but_no_record_blocks_an_older_pass(self) -> None:
        self.assert_rig_failure_blocks(with_proof=True)

    def test_a_rig_failure_with_no_proof_blocks_an_older_pass(self) -> None:
        self.assert_rig_failure_blocks(with_proof=False)

    def test_a_passing_rig_observation_without_a_record_or_proof_is_invalid(self) -> None:
        passed = self.observation("alpha", kind="rig")
        for what in ("record", "proof"):
            with self.subTest(what=what):
                body = {k: v for k, v in passed.items() if k != "observation_id"}
                if what == "proof":
                    del body["proof"]
                else:
                    body["proof"] = {
                        k: v for k, v in body["proof"].items() if k != "completion_record_digest"
                    }
                problems = schema.validate_collection(
                    self.collection([observation_notes.with_identity(body)])
                )
                self.assertTrue(
                    problems and problems[0].startswith("observation-proof-missing"), problems
                )

    def test_a_failure_whose_reports_are_gone_still_blocks_an_older_pass(self) -> None:
        directory = self.retained_dir()
        failed = self.observation("beta", outcome="fail", report_dir=directory)
        (directory / failed["cell"]["report"]).unlink()
        self.add_note(
            "macos-latest",
            self.collection([self.observation("beta")], commit=self.base),
            self.base,
        )
        self.add_note("macos-latest", self.collection([failed]))
        self.assertEqual([], self.accepted_keys())

    def test_a_complete_cell_must_cite_its_report(self) -> None:
        observation = self.observation("alpha")
        observation["reports"] = []
        observation = observation_notes.with_identity(
            {k: v for k, v in observation.items() if k != "observation_id"}
        )
        self.add_note("macos-latest", self.collection([observation]))
        accepted, rejections = self.verify()
        self.assertEqual([], accepted)
        self.assertTrue(any(r.startswith("observation-report-unavailable") for r in rejections))

    def test_features_other_than_the_plans_are_refused(self) -> None:
        plain = self.observation("alpha")
        featured = observation_notes.with_identity(
            {**{k: v for k, v in self.observation("beta").items() if k != "observation_id"},
             "features": "--features extra"}
        )
        self.add_note("macos-latest", self.collection([plain, featured]))
        accepted, rejections = self.verify()
        self.assertEqual(["alpha/macos-latest/L1"], self.keys(accepted))
        self.assertTrue(any("ran with features" in r for r in rejections))

    def test_an_observation_that_misses_a_planned_backend_is_refused(self) -> None:
        observation = self.observation("alpha")
        plan = json.loads(self.plan_path.read_text(encoding="utf-8"))
        planned = {**plan["cells"][0], "backends": ["tmux"]}
        self.assertIn(
            "did not prove backend(s) ['tmux']",
            local_evidence._observation_refusal(
                observation, ("alpha", "macos-latest", "L1"), {"cells": [planned], "builds": []},
                "alpha/macos-latest/L1",
            ),
        )
        observation = self.observation("alpha", backends=["tmux"])
        self.assertIsNone(
            local_evidence._observation_refusal(
                observation, ("alpha", "macos-latest", "L1"), {"cells": [planned], "builds": []},
                "alpha/macos-latest/L1",
            )
        )


class BootstrapDiscoveryTests(ObservationFixture):
    ZERO = "0" * 40

    def test_an_all_zero_base_reads_the_head_note(self) -> None:
        self.add_note("macos-latest", self.collection([self.observation("alpha")]))
        accepted, rejections = self.verify(base=self.ZERO)
        self.assertEqual(["alpha/macos-latest/L1"], self.keys(accepted))
        self.assertEqual([], rejections)

    def test_an_all_zero_base_finds_equivalent_proof_on_an_ancestor(self) -> None:
        self.add_note(
            "macos-latest",
            self.collection([self.observation("beta")], commit=self.base),
            self.base,
        )
        self.assertEqual(["beta/macos-latest/L1"], self.accepted_keys(base=self.ZERO))

    def test_an_all_zero_base_ignores_proof_that_is_not_an_ancestor(self) -> None:
        self.git("checkout", "-q", "-b", "elsewhere", self.base)
        self.write("docs/elsewhere.md", "x\n")
        self.git("add", "-A")
        self.git("commit", "-q", "-m", "elsewhere")
        stranger = self.git("rev-parse", "HEAD")
        self.git("checkout", "-q", "main")
        self.add_note(
            "macos-latest",
            self.collection([self.observation("beta")], commit=stranger),
            stranger,
        )
        accepted, _ = self.verify(base=self.ZERO)
        self.assertEqual([], accepted)

    def test_an_all_zero_base_needs_no_merge_base(self) -> None:
        calls: list[tuple[str, ...]] = []
        original = local_evidence.git

        def spy(*args: str) -> str:
            calls.append(args)
            return original(*args)

        local_evidence.git = spy
        try:
            self.verify(base=self.ZERO)
        finally:
            local_evidence.git = original
        self.assertFalse([call for call in calls if call[0] == "merge-base"])

    def test_the_search_is_bounded_by_the_notes_that_exist(self) -> None:
        for index in range(3):
            self.write("docs/unrelated.md", f"edit {index}\n")
            self.git("commit", "-q", "-am", f"edit {index}")
        later = self.git("rev-parse", "HEAD")
        self.assertEqual([later, self.head], local_evidence.candidate_commits(self.ZERO, later)[:1] + [self.head][:1])
        self.add_note(
            "macos-latest", self.collection([self.observation("beta")], commit=self.base), self.base
        )
        commits = local_evidence.candidate_commits(self.ZERO, later)
        self.assertEqual([later, self.base], commits)


class StrictDocumentTests(ObservationFixture):
    def assert_nothing_accepted(self, text: str) -> None:
        self.add_note("macos-latest", text)
        accepted, rejections = self.verify()
        self.assertEqual([], accepted)
        self.assertTrue(any(r.startswith("malformed-receipt") for r in rejections), rejections)

    def test_a_duplicate_key_is_refused(self) -> None:
        text = schema.canonical(self.collection([self.observation("alpha")]))
        self.assert_nothing_accepted(text.replace('"environment":', '"environment":"x","environment":', 1))

    def test_trailing_content_is_refused(self) -> None:
        self.assert_nothing_accepted(
            schema.canonical(self.collection([self.observation("alpha")])) + "\ngarbage"
        )

    def test_a_non_finite_number_is_refused(self) -> None:
        text = schema.canonical(self.collection([self.observation("alpha")]))
        self.assert_nothing_accepted(text.replace('"duration_s":12', '"duration_s":NaN', 1))

    def test_a_boolean_schema_version_is_not_version_one(self) -> None:
        document = self.receipt("macos-latest", [self.receipt_cell("alpha")], schema_version=True)
        self.add_note("macos-latest", document)
        accepted, rejections = self.verify()
        self.assertEqual([], accepted)
        self.assertTrue(any(r.startswith("unknown-schema-version") for r in rejections))


def _dumps_with_duplicate(value, path, key):
    """`value` as JSON text with `key` written twice in the object at `path`."""
    if isinstance(value, dict):
        pairs = []
        if not path:
            pairs.append(f"{json.dumps(key)}:{json.dumps(value[key])}")
        for name, item in value.items():
            pairs.append(f"{json.dumps(name)}:{_dumps_with_duplicate(item, path[1:] if path and path[0] == name else None, key) if path and path[0] == name else json.dumps(item)}")
        return "{" + ",".join(pairs) + "}"
    if isinstance(value, list):
        index = path[0] if path else None
        return "[" + ",".join(
            _dumps_with_duplicate(item, path[1:], key) if position == index else json.dumps(item)
            for position, item in enumerate(value)
        ) + "]"
    return json.dumps(value)


MATRIX_ALL_REJECT = {"absent": "R", "null": "R", "whole-type": "R"}
_MATRIX_REJECT = {**MATRIX_ALL_REJECT, "empty": "R"}
OBSERVATION_BASE = ("observations", 0)

#: The collection's top-level fields and each shape's expected outcome.
#: `observations` records its outcomes; `check_envelope_field` tests it
#: without `walk`.
ENVELOPE_FIELDS = {
    "schema_version": _MATRIX_REJECT,
    "environment": _MATRIX_REJECT,
    "head": _MATRIX_REJECT,
    "tree": _MATRIX_REJECT,
    "observations": {**MATRIX_ALL_REJECT, "one-element": None, "empty": "E"},
}

#: The fields of an observation's first report reference.
REPORT_REFERENCE_FIELDS = {
    "path": _MATRIX_REJECT,
    "sha256": _MATRIX_REJECT,
    "bytes": _MATRIX_REJECT,
    "store": _MATRIX_REJECT,
}

#: Every field of an observation and each shape's expected outcome. The
#: `observation_id` and `retry_of` rows document their outcomes; their test
#: edits them without `walk` (see `check_observation_field`), and `retry_of`'s
#: absent outcome is the hook control itself.
OBSERVATION_FIELDS = {
    "observation_id": _MATRIX_REJECT,
    "retry_of": {"absent": "D", "null": "R", "whole-type": "R", "empty": "R"},
    "producer": _MATRIX_REJECT,
    "base": _MATRIX_REJECT,
    "scope_identity": _MATRIX_REJECT,
    "completion": _MATRIX_REJECT,
    "cell": _MATRIX_REJECT,
    "reports": {**MATRIX_ALL_REJECT, "one-element": "R", "every-element": "R", "empty": "R"},
    "features": {"absent": "D", "null": "R", "whole-type": "R"},
}

#: Paths below the observation, `/`-separated, and each shape's expected outcome.
PRODUCER_AND_PROOF_FIELDS = {
    "producer/kind": _MATRIX_REJECT,
    "producer/host": _MATRIX_REJECT,
    "producer/host/os": _MATRIX_REJECT,
    "producer/host/kernel": _MATRIX_REJECT,
    "producer/host/report_dir": MATRIX_ALL_REJECT,
    "proof": _MATRIX_REJECT,
    "proof/nextest_version": _MATRIX_REJECT,
    "proof/target": _MATRIX_REJECT,
    "proof/expected_listing_digest": _MATRIX_REJECT,
    "proof/completion_record_digest": _MATRIX_REJECT,
}

CELL_FIELDS = {
    "package": _MATRIX_REJECT,
    "gate": _MATRIX_REJECT,
    "outcome": _MATRIX_REJECT,
    "exit_code": _MATRIX_REJECT,
    "completion": _MATRIX_REJECT,
    "counts": {**_MATRIX_REJECT, "one-element": None},
    "duration_s": MATRIX_ALL_REJECT,
    "gate_input_identity": _MATRIX_REJECT,
    "backends": {**MATRIX_ALL_REJECT, "empty": "E"},
    "report": _MATRIX_REJECT,
    "failed_tests": {"absent": "D", "null": "R", "whole-type": "R", "empty": "E"},
    "build": {"absent": "D", "null": "R", "whole-type": "R"},
    "test_filter": {"absent": "D", "null": "R", "whole-type": "R"},
}


class ObservationMatrixTests(ObservationFixture):
    """The input robustness matrix, walked through `verify_cells`.

    One edit per cell of the matrix, against unedited real-shape controls. The
    public decision is whether the edited cell is credited. `R` rows must
    leave the cell scheduled AND say why; `D` and `E` rows must still credit
    (the field has a defined absent or empty meaning).
    """

    ABSENT, NULL, WHOLE, ONE, EVERY, EMPTY, DUPLICATE = (
        "absent", "null", "whole-type", "one-element", "every-element", "empty", "duplicate-key",
    )

    def setUp(self) -> None:
        super().setUp()
        self.directory = self.retained_dir()

    def control(self, kind: str = "hook") -> dict:
        return self.collection([self.observation("alpha", kind=kind, report_dir=self.directory)])

    def publish_text(self, text: str) -> None:
        self.git("notes", "--ref", f"{NOTES_PREFIX}/macos-latest", "remove", "--ignore-missing", self.head)
        self.add_note("macos-latest", text)

    def credited(self, text: str) -> tuple[bool, list[str]]:
        self.publish_text(text)
        accepted, rejections = self.verify()
        return bool(accepted), rejections

    def get(self, document, path):
        for step in path:
            document = document[step]
        return document

    def reseal(self, document: dict) -> dict:
        """Recompute every id after an edit, so the edit and not the id is tested."""
        for index, observation in enumerate(document["observations"]):
            if isinstance(observation, dict) and "observation_id" in observation:
                body = {k: v for k, v in observation.items() if k != "observation_id"}
                document["observations"][index] = observation_notes.with_identity(body)
        return document

    def edit(self, kind: str, path: tuple, shape: str):
        """The control with `path` edited to `shape`, or `None` if the shape does not apply."""
        document = self.control(kind)
        parent = self.get(document, path[:-1])
        key = path[-1]
        current = parent[key] if (isinstance(parent, dict) and key in parent) or isinstance(parent, list) else None
        if shape == self.ABSENT:
            if not isinstance(parent, dict) or key not in parent:
                return None
            del parent[key]
        elif shape == self.NULL:
            parent[key] = None
        elif shape == self.WHOLE:
            parent[key] = 123 if not isinstance(current, int) or isinstance(current, bool) else "wrong"
        elif shape == self.ONE:
            if not isinstance(current, list) or not current:
                return None
            parent[key] = [*current[:-1], 123]
        elif shape == self.EVERY:
            if not isinstance(current, list) or not current:
                return None
            parent[key] = [123 for _ in current]
        elif shape == self.EMPTY:
            parent[key] = [] if isinstance(current, list) else {} if isinstance(current, dict) else ""
        elif shape == self.DUPLICATE:
            return None
        return document

    def assert_control_credited(self, kind: str) -> None:
        credited, rejections = self.credited(schema.canonical(self.control(kind)))
        self.assertTrue(credited, rejections)

    def walk(self, kind: str, fields: dict[tuple, dict[str, str]]) -> None:
        """Every applicable shape of every field; the control is checked separately."""
        for path, outcomes in fields.items():
            for shape in (self.ABSENT, self.NULL, self.WHOLE, self.ONE, self.EVERY, self.EMPTY):
                expected = outcomes.get(shape)
                if expected is None:
                    continue
                with self.subTest(field="/".join(map(str, path)), shape=shape):
                    document = self.edit(kind, path, shape)
                    if document is None:
                        # A field the control does not carry has no absent edit:
                        # the control already IS the absent case.
                        self.assertEqual("D", expected)
                        continue
                    if path[0] == "observations":
                        document = self.reseal(document)
                    credited, rejections = self.credited(schema.canonical(document))
                    if expected == "R":
                        self.assertFalse(credited, "an edited field must not earn credit")
                        self.assertTrue(rejections, "a refusal must say why")
                    else:
                        self.assertTrue(credited, rejections)
            with self.subTest(field="/".join(map(str, path)), shape=self.DUPLICATE):
                document = self.control(kind)
                parent_path = path[:-1]
                parent = self.get(document, parent_path)
                if path[-1] not in parent:
                    continue
                text = _dumps_with_duplicate(document, tuple(parent_path), path[-1])
                credited, rejections = self.credited(text)
                self.assertFalse(credited)
                self.assertTrue(rejections)

    # `observations` is not walked: its empty shape is a valid zero proof that
    # credits nothing, which `walk`'s credited/refused outcomes cannot express.
    def check_envelope_field(self, field: str) -> None:
        if field != "observations":
            self.walk("hook", {(field,): ENVELOPE_FIELDS[field]})
            return
        # An empty collection is a real "zero proof": valid, and credits nothing.
        empty = self.control("hook")
        empty["observations"] = []
        self.publish_text(schema.canonical(empty))
        accepted, rejections = self.verify()
        self.assertEqual(([], []), (accepted, rejections))
        for shape in ("absent", "null", "whole-type"):
            document = self.edit("hook", ("observations",), shape)
            credited, rejections = self.credited(schema.canonical(document))
            self.assertFalse(credited, shape)
            self.assertTrue(rejections, shape)

    def test_every_envelope_field_has_its_own_test(self) -> None:
        assert_rows_have_tests(self, "test_envelope_field", ENVELOPE_FIELDS)

    # retry_of / observation_id edits are tested by their own loops in
    # `check_observation_field`: the reseal step `walk` performs would
    # otherwise repair a deliberately wrong id.
    def check_observation_field(self, field: str) -> None:
        if field == "retry_of":
            for shape in ("null", "whole-type", "empty"):
                with self.subTest(shape=shape):
                    document = self.control("hook")
                    observation = document["observations"][0]
                    observation["retry_of"] = None if shape == "null" else 123 if shape == "whole-type" else ""
                    document = self.reseal(document)
                    credited, rejections = self.credited(schema.canonical(document))
                    self.assertFalse(credited, shape)
                    self.assertTrue(rejections, shape)
            return
        if field == "observation_id":
            for shape in ("absent", "null", "whole-type", "empty"):
                with self.subTest(shape=shape):
                    document = self.control("hook")
                    observation = document["observations"][0]
                    if shape == "absent":
                        del observation["observation_id"]
                    else:
                        observation["observation_id"] = None if shape == "null" else 123 if shape == "whole-type" else ""
                    credited, rejections = self.credited(schema.canonical(document))
                    self.assertFalse(credited, shape)
                    self.assertTrue(rejections, shape)
            return
        self.walk("hook", {(*OBSERVATION_BASE, field): OBSERVATION_FIELDS[field]})

    def test_hook_control_is_credited(self) -> None:
        """The unedited control every envelope, observation, and report
        reference row edits."""
        self.assert_control_credited("hook")

    def test_every_observation_field_has_its_own_test(self) -> None:
        assert_rows_have_tests(self, "test_observation_field", OBSERVATION_FIELDS)

    # The producer/proof and cell matrices each give every field its own test
    # (stamped below the class), so no one test carries a whole matrix.
    def check_producer_or_proof_field(self, field: str) -> None:
        self.walk("rig", {(*OBSERVATION_BASE, *field.split("/")): PRODUCER_AND_PROOF_FIELDS[field]})

    def test_producer_and_proof_control_is_credited(self) -> None:
        self.assert_control_credited("rig")

    def test_every_producer_and_proof_field_has_its_own_test(self) -> None:
        assert_rows_have_tests(self, "test_producer_or_proof_field", PRODUCER_AND_PROOF_FIELDS)

    def test_a_hook_observation_carries_no_proof_and_the_others_must(self) -> None:
        hook = self.control("hook")
        hook["observations"][0]["proof"] = self.control("rig")["observations"][0]["proof"]
        credited, rejections = self.credited(schema.canonical(self.reseal(hook)))
        self.assertFalse(credited)
        self.assertTrue(rejections)

    def check_report_reference_field(self, field: str) -> None:
        self.walk("hook", {(*OBSERVATION_BASE, "reports", 0, field): REPORT_REFERENCE_FIELDS[field]})

    def test_every_report_reference_field_has_its_own_test(self) -> None:
        assert_rows_have_tests(self, "test_report_reference_field", REPORT_REFERENCE_FIELDS)

    def use_cell_control(self) -> None:
        """Replace the control with one carrying every optional cell field, so
        an absent edit of those fields has something to remove."""
        control = self.control("hook")
        cell = control["observations"][0]["cell"]
        cell["failed_tests"] = []
        cell["build"] = {"key": "ab" * 8, "digest": "cd" * 8}
        cell["backends"] = ["tmux"]
        self.reseal(control)
        self.control = lambda kind="hook": json.loads(json.dumps(control))

    def check_cell_field(self, field: str) -> None:
        self.use_cell_control()
        self.walk("hook", {(*OBSERVATION_BASE, "cell", field): CELL_FIELDS[field]})

    def test_cell_control_is_credited(self) -> None:
        self.use_cell_control()
        self.assert_control_credited("hook")

    def test_every_cell_field_has_its_own_test(self) -> None:
        assert_rows_have_tests(self, "test_cell_field", CELL_FIELDS)


stamp_row_tests(
    ObservationMatrixTests,
    "test_producer_or_proof_field",
    PRODUCER_AND_PROOF_FIELDS,
    ObservationMatrixTests.check_producer_or_proof_field,
)
stamp_row_tests(ObservationMatrixTests, "test_cell_field", CELL_FIELDS, ObservationMatrixTests.check_cell_field)
stamp_row_tests(
    ObservationMatrixTests, "test_observation_field", OBSERVATION_FIELDS, ObservationMatrixTests.check_observation_field
)
stamp_row_tests(ObservationMatrixTests, "test_envelope_field", ENVELOPE_FIELDS, ObservationMatrixTests.check_envelope_field)
stamp_row_tests(
    ObservationMatrixTests,
    "test_report_reference_field",
    REPORT_REFERENCE_FIELDS,
    ObservationMatrixTests.check_report_reference_field,
)


class PublicationTests(ObservationFixture):
    """`observation_notes.publish` against a real bare remote and second clone."""

    def setUp(self) -> None:
        super().setUp()
        self.remote = self.root / "remote.git"
        subprocess.run(["git", "init", "-q", "--bare", str(self.remote)], check=True)
        self.git("remote", "add", "origin", str(self.remote))
        self.git("push", "-q", "origin", "main")
        self.clone = self.root / "clone"
        subprocess.run(
            ["git", "clone", "-q", str(self.remote), str(self.clone)], check=True
        )
        subprocess.run(["git", "-C", str(self.clone), "config", "user.name", "B"], check=True)
        subprocess.run(["git", "-C", str(self.clone), "config", "user.email", "b@example.com"], check=True)
        self.ref = f"{NOTES_PREFIX}/macos-latest"

    def publish_from(self, observations, *, repo: Path | None = None, **kwargs):
        return observation_notes.publish(
            "macos-latest", self.head, observations, repo=repo,
            sleep=lambda seconds: None, **kwargs,
        )

    def remote_ids(self, commit: str | None = None) -> list[str]:
        shown = subprocess.run(
            ["git", "--git-dir", str(self.remote), "notes", "--ref", self.ref, "show", commit or self.head],
            capture_output=True, text=True, check=True,
        ).stdout
        return [o["observation_id"] for o in json.loads(shown)["observations"]]

    def test_publication_lands_locally_and_on_the_remote(self) -> None:
        observation = self.observation("alpha")
        result = self.publish_from([observation])
        self.assertTrue(result.local and result.published, result.error)
        self.assertEqual(1, result.attempts)
        self.assertEqual([observation["observation_id"]], self.remote_ids())
        self.assertEqual(["alpha/macos-latest/L1"], self.accepted_keys())

    def test_sequential_packages_at_one_head_do_not_overwrite_each_other(self) -> None:
        alpha, beta = self.observation("alpha"), self.observation("beta")
        self.publish_from([alpha])
        self.publish_from([beta])
        self.assertEqual(
            sorted([alpha["observation_id"], beta["observation_id"]]), self.remote_ids()
        )
        self.assertEqual(
            ["alpha/macos-latest/L1", "beta/macos-latest/L1"], self.accepted_keys()
        )

    def test_republishing_one_observation_is_idempotent(self) -> None:
        observation = self.observation("alpha")
        self.publish_from([observation])
        before = self.git("notes", "--ref", self.ref, "show", self.head)
        result = self.publish_from([observation])
        self.assertTrue(result.published)
        self.assertEqual(before, self.git("notes", "--ref", self.ref, "show", self.head))

    def test_republishing_does_not_move_the_notes_ref(self) -> None:
        observation = self.observation("alpha")
        self.publish_from([observation])
        tip = self.git("rev-parse", self.ref)
        self.publish_from([observation])
        self.assertEqual(tip, self.git("rev-parse", self.ref))

    def kind_observation(self, kind: str, **options) -> dict:
        observation = self.observation("alpha", kind=kind, **options)
        if kind == "seed":
            producer = {**observation["producer"], "seed_id": "seed-1"}
            observation = observation_notes.with_identity({**observation, "producer": producer})
        return observation

    def forget_notes(self) -> None:
        subprocess.run(["git", "update-ref", "-d", self.ref], check=True)
        subprocess.run(["git", "--git-dir", str(self.remote), "update-ref", "-d", self.ref], check=True)

    def test_a_delayed_pass_published_after_a_newer_failure_is_not_its_retry(self) -> None:
        for kind in ("hook", "rig", "seed"):
            with self.subTest(kind):
                self.forget_notes()
                # The pass ran first; its publication was delayed past the failure's.
                passed = self.kind_observation(kind)
                failed = self.kind_observation(kind, outcome="fail", duration_s=33)
                self.publish_from([failed])
                self.publish_from([passed])
                collection = json.loads(self.git("notes", "--ref", self.ref, "show", self.head))
                self.assertEqual(
                    sorted([passed["observation_id"], failed["observation_id"]]),
                    sorted(o["observation_id"] for o in collection["observations"]),
                    "both are stored exactly as their producers wrote them",
                )
                self.assertEqual([], self.accepted_keys())
                _, rejections = self.verify()
                self.assertTrue(
                    [r for r in rejections if r.startswith("conflicting-evidence")], rejections
                )

    def test_a_retry_naming_its_predecessor_supersedes_it(self) -> None:
        for kind in ("hook", "rig", "seed"):
            with self.subTest(kind):
                self.forget_notes()
                failed = self.kind_observation(kind, outcome="fail")
                self.publish_from([failed])
                self.assertEqual([], self.accepted_keys())
                self.publish_from([self.kind_observation(
                    kind, duration_s=33, retry_of=failed["observation_id"])])
                self.assertEqual(["alpha/macos-latest/L1"], self.accepted_keys())

    def test_the_predecessor_is_the_cells_one_unsuperseded_observation_at_retry_start(self) -> None:
        predecessor = lambda: observation_notes.retry_predecessor(  # noqa: E731
            "macos-latest", self.head, "alpha", "L1")
        self.assertIsNone(predecessor(), "nothing to retry")
        first = self.observation("alpha", outcome="fail")
        self.publish_from([first, self.observation("beta")])
        self.assertEqual(first["observation_id"], predecessor())
        second = self.observation("alpha", duration_s=33, retry_of=first["observation_id"])
        self.publish_from([second])
        self.assertEqual(second["observation_id"], predecessor(), "the chain's head")
        self.publish_from([self.observation("alpha", outcome="fail", duration_s=34)])
        self.assertIsNone(predecessor(), "two unordered observations: neither is named")

    def test_a_second_host_unions_with_what_the_remote_already_holds(self) -> None:
        alpha, beta = self.observation("alpha"), self.observation("beta")
        self.publish_from([alpha])
        subprocess.run(["git", "-C", str(self.clone), "fetch", "-q", "origin", "main"], check=True)
        # The clone has never seen the first host's note.
        result = observation_notes.publish(
            "macos-latest", self.head, [beta], repo=self.clone, sleep=lambda s: None
        )
        self.assertTrue(result.published, result.error)
        self.assertEqual(
            sorted([alpha["observation_id"], beta["observation_id"]]), self.remote_ids()
        )

    def test_a_lost_race_is_retried_without_losing_the_winner(self) -> None:
        alpha, beta = self.observation("alpha"), self.observation("beta")
        winner = {"done": False}

        def other_host_wins(attempt: int) -> None:
            if not winner["done"]:
                winner["done"] = True
                subprocess.run(["git", "-C", str(self.clone), "fetch", "-q", "origin", "main"], check=True)
                observation_notes.publish(
                    "macos-latest", self.head, [beta], repo=self.clone, sleep=lambda s: None
                )

        # Seed the remote ref so this publisher's first push is non-fast-forward
        # after the other host moves it.
        self.publish_from([self.observation("beta", duration_s=1)])
        result = self.publish_from([alpha], before_push=other_host_wins)
        self.assertTrue(result.published, result.error)
        self.assertEqual(2, result.attempts)
        self.assertIn(alpha["observation_id"], self.remote_ids())
        self.assertIn(beta["observation_id"], self.remote_ids())

    def test_unrelated_commits_notes_survive_a_rebase_onto_the_remote(self) -> None:
        other = self.observation("beta")
        other_collection = self.collection([other], commit=self.base)
        subprocess.run(["git", "-C", str(self.clone), "fetch", "-q", "origin", "main"], check=True)
        observation_notes.publish(
            "macos-latest", self.base, other_collection["observations"],
            repo=self.clone, sleep=lambda s: None,
        )
        # This host holds an unpublished note of its own on another commit.
        unpublished = self.observation("beta", duration_s=5)
        observation_notes.publish(
            "macos-latest", self.head, [unpublished], remote=None, repo=None
        )
        result = self.publish_from([self.observation("alpha")])
        self.assertTrue(result.published, result.error)
        self.assertEqual([other["observation_id"]], self.remote_ids(self.base))
        self.assertIn(unpublished["observation_id"], self.remote_ids())

    def test_an_unreachable_remote_keeps_the_proof_local(self) -> None:
        self.git("remote", "set-url", "origin", str(self.root / "missing.git"))
        result = self.publish_from([self.observation("alpha")], attempts=2)
        self.assertTrue(result.local)
        self.assertFalse(result.published)
        self.assertIn("local only", result.error)
        self.assertEqual(["alpha/macos-latest/L1"], self.accepted_keys())

    def test_a_remote_that_keeps_winning_stops_after_the_bound(self) -> None:
        counter = {"n": 0}

        def always_lose(attempt: int) -> None:
            counter["n"] += 1
            subprocess.run(["git", "-C", str(self.clone), "fetch", "-q", "origin", "main"], check=True)
            observation_notes.publish(
                "macos-latest", self.head, [self.observation("beta", duration_s=100 + counter["n"])],
                repo=self.clone, sleep=lambda s: None,
            )

        self.publish_from([self.observation("beta", duration_s=1)])
        result = self.publish_from(
            [self.observation("alpha")], attempts=2, before_push=always_lose
        )
        self.assertFalse(result.published)
        self.assertEqual(2, result.attempts)
        self.assertIn("rejecting the push after 2 attempt", result.error)
        # The proof stays local, along with whatever the fetches merged in.
        self.assertEqual(
            ["alpha/macos-latest/L1", "beta/macos-latest/L1"], self.accepted_keys()
        )

    def test_an_oversized_collection_writes_nothing(self) -> None:
        observation = self.observation("alpha")
        observation["cell"]["failed_tests"] = []
        padded = dict(observation)
        padded["reports"] = [
            {**observation["reports"][0], "path": f"{n}-" + "x" * 200}
            for n in range(schema.COLLECTION_SIZE_LIMIT // 150)
        ]
        with self.assertRaises(observation_notes.PublicationError):
            self.publish_from([observation_notes.with_identity(
                {k: v for k, v in padded.items() if k != "observation_id"})])
        self.assertEqual(
            "", subprocess.run(["git", "notes", "--ref", self.ref, "list"],
                               capture_output=True, text=True).stdout.strip()
        )

    def test_the_same_id_with_different_content_is_refused(self) -> None:
        observation = self.observation("alpha")
        forged = {**observation, "cell": {**observation["cell"], "duration_s": 99}}
        with self.assertRaises(observation_notes.PublicationError):
            observation_notes.merge_observations([observation], [forged])


class RecorderPublicationTests(ObservationFixture):
    """The recorder's receipt, carried into a collection and read back."""

    def recorded_receipt(self) -> tuple[dict, Path]:
        record = self.staged("alpha")
        directory = self.stage(record)
        self.report(directory, record)
        retained = self.root / "evidence" / self.head / "macos-latest"
        shutil.copytree(directory, retained)
        document = json.loads(
            local_evidence.record_cells(
                str(self.plan_path), str(directory), "macos-latest", self.base, self.head,
                report_dir=str(retained),
            )
        )
        return document, retained

    def test_a_recorded_receipt_round_trips_through_the_collection(self) -> None:
        receipt, _ = self.recorded_receipt()
        result = observation_notes.publish(
            "macos-latest", self.head, observation_notes.receipt_observations(receipt),
            remote=None,
        )
        self.assertTrue(result.local)
        accepted, rejections = self.verify()
        self.assertEqual(["alpha/macos-latest/L1"], self.keys(accepted))
        self.assertEqual([], rejections)
        # read / write / read: a second publication of the same receipt changes nothing.
        before = self.git("notes", "--ref", f"{NOTES_PREFIX}/macos-latest", "show", self.head)
        observation_notes.publish(
            "macos-latest", self.head, observation_notes.receipt_observations(receipt), remote=None
        )
        self.assertEqual(
            before, self.git("notes", "--ref", f"{NOTES_PREFIX}/macos-latest", "show", self.head)
        )
        self.assertEqual(["alpha/macos-latest/L1"], self.accepted_keys())

    def test_an_existing_version_two_note_is_carried_not_overwritten(self) -> None:
        receipt, _ = self.recorded_receipt()
        self.add_note("macos-latest", receipt)
        beta = self.observation("beta")
        result = observation_notes.publish("macos-latest", self.head, [beta], remote=None)
        self.assertTrue(result.local)
        self.assertEqual(
            ["alpha/macos-latest/L1", "beta/macos-latest/L1"], self.accepted_keys()
        )

    def test_a_receipt_whose_reports_are_gone_publishes_nothing(self) -> None:
        receipt, retained = self.recorded_receipt()
        shutil.rmtree(retained)
        with self.assertRaises(observation_notes.PublicationError):
            observation_notes.receipt_observations(receipt)

    def test_the_publish_receipt_command_records_locally_without_a_remote(self) -> None:
        receipt, _ = self.recorded_receipt()
        path = self.root / "receipt.json"
        path.write_text(json.dumps(receipt))
        completed = subprocess.run(
            [sys.executable, str(Path(local_evidence.__file__).with_name("observation_notes.py")),
             "publish-receipt", "--receipt", str(path), "--plan", str(self.plan_path),
             "--head", self.head, "--environment", "macos-latest", "--no-push"],
            capture_output=True, text=True,
        )
        self.assertEqual(4, completed.returncode, completed.stderr)
        self.assertIn("local only", completed.stderr)
        self.assertEqual(["alpha/macos-latest/L1"], self.accepted_keys())

    def test_a_hook_receipt_is_published_only_with_the_plan_it_ran_under(self) -> None:
        receipt, _ = self.recorded_receipt()
        path = self.root / "receipt.json"
        path.write_text(json.dumps(receipt))
        completed = subprocess.run(
            [sys.executable, str(OBSERVATION_NOTES), "publish-receipt", "--receipt", str(path),
             "--head", self.head, "--environment", "macos-latest", "--no-push"],
            capture_output=True, text=True,
        )
        self.assertEqual(2, completed.returncode, completed.stderr)
        self.assertIn("--plan", completed.stderr)
        self.assertEqual([], self.accepted_keys())

    def test_a_hook_observation_carries_the_feature_arguments_its_package_ran_with(self) -> None:
        receipt, _ = self.recorded_receipt()
        plan = json.loads(self.plan_path.read_text(encoding="utf-8"))
        for package in plan["packages"]:
            if package["package"] == "alpha":
                package["test_args"] = "--features remote"
        observation, = observation_notes.receipt_observations(
            receipt, package_features=observation_notes.hook_features(plan)
        )
        self.assertEqual("--features remote", observation["features"])
        # The plan keys alpha's build on the same string, so the verifier
        # accepts the cell; an observation without it is refused, which every
        # hook observation was before it recorded its features.
        planned = {**plan["cells"][0], "build": "alpha-build"}
        featured_plan = {
            "cells": [planned],
            "builds": [{"key": "alpha-build", "identity": {"features": "--features remote"}}],
        }
        key = ("alpha", "macos-latest", "L1")
        self.assertIsNone(
            local_evidence._observation_refusal(observation, key, featured_plan, "alpha/macos-latest/L1")
        )
        bare, = observation_notes.receipt_observations(receipt)
        self.assertIn(
            "ran with features ''",
            local_evidence._observation_refusal(bare, key, featured_plan, "alpha/macos-latest/L1"),
        )


# ---------------------------------------------------------------------------
# Rig legs of `scripts/cross-check.sh`: producer -> discovery -> reuse
# ---------------------------------------------------------------------------

RIG_TARGETS = {
    "wsl2-ubuntu": "x86_64-unknown-linux-gnu",
    "windows-latest": "x86_64-pc-windows-msvc",
}
RIG_OS = {"wsl2-ubuntu": "Linux", "windows-latest": "Windows"}
OBSERVATION_NOTES = Path(observation_notes.__file__)


def write_rig_reports(
    directory: Path,
    package: str = "alpha",
    environment: str = "wsl2-ubuntu",
    *,
    expected: tuple[str, ...] = ("t_one", "t_two", "t_three"),
    reported: dict[str, str] | None = None,
    manifest: bool = True,
    report: bool = True,
    skip_listing: bool = False,
) -> Path:
    """A rig leg's staging directory, written the way `_stage_junit` and
    `_expected_manifest` leave it (`manifest.jsonl`, `L1/<package>.xml`,
    `expected-L1.json`) and `scp -r` fetches it."""
    shutil.rmtree(directory, ignore_errors=True)
    directory.mkdir(parents=True)
    suite = f"{package}::l1"
    reported = reported if reported is not None else {name: "pass" for name in expected}
    if report:
        cases = ""
        for name, outcome in reported.items():
            body = {"pass": "", "fail": "<failure>boom</failure>", "skip": "<skipped/>"}[outcome]
            cases += f'<testcase classname="{suite}" name="{name}">{body}</testcase>'
        failed = sum(1 for o in reported.values() if o == "fail")
        skipped = sum(1 for o in reported.values() if o == "skip")
        (directory / "L1").mkdir()
        (directory / "L1" / f"{package}.xml").write_text(
            f'<?xml version="1.0"?><testsuites><testsuite name="{suite}" '
            f'tests="{len(reported)}" failures="{failed}" errors="0" '
            f'skipped="{skipped}">{cases}</testsuite></testsuites>',
            encoding="utf-8",
        )
        entry = {
            "tier": "L1", "package": package, "xml": f"L1/{package}.xml",
            "exit_code": 100 if failed else 0, "environment": environment,
            "duration_s": 9, "report_present": True,
        }
        (directory / "manifest.jsonl").write_text(json.dumps(entry) + "\n", encoding="utf-8")
    else:
        (directory / "manifest.jsonl").write_text("", encoding="utf-8")
    if manifest:
        (directory / "expected-L1.json").write_text(
            json.dumps(
                {
                    "schema_version": 2,
                    "environment": environment,
                    "tier": "L1",
                    "target": RIG_TARGETS[environment],
                    "nextest_version": "cargo-nextest 0.9.136 (fixture)",
                    "from_archive": True,
                    "selection": {
                        "filter": f"package({package}) & ({test_completion.L1_SELECTION})",
                        "profile": "ci",
                        "test_args": "--archive-file x --workspace-remap y",
                    },
                    "backends": [],
                    "companion_suites": [],
                    "packages": {
                        package: {
                            "tests": [] if skip_listing else [f"{suite}::{n}" for n in expected],
                            "ignored": [],
                            "excluded": [],
                        }
                    },
                }
            ),
            encoding="utf-8",
        )
    return directory


class BlockingEvidenceTests(ObservationFixture):
    """`blocking_evidence` is `verify_cells`' decision read the other way round:
    the cells an unsuperseded failure, or an unordered conflict, keeps
    scheduled."""

    def blocked(self) -> dict:
        plan = json.loads(self.plan_path.read_text(encoding="utf-8"))
        return local_evidence.blocking_evidence(plan, self.head)

    def test_failure_conflict_retry_and_pass_decide_as_the_verifier_does(self) -> None:
        failed = self.observation("alpha", outcome="fail")
        retried = self.observation("alpha", retry_of=failed["observation_id"])
        cases = {
            "unsuperseded failure": ([failed], "later qualifying failure"),
            "unordered pass and failure": ([self.observation("alpha"), failed], "nothing orders"),
            "passing retry": ([failed, retried], None),
            "pass": ([self.observation("alpha")], None),
        }
        for label, (observations, reason) in cases.items():
            with self.subTest(label):
                self.add_note("macos-latest", self.collection(observations))
                blocked = self.blocked()
                accepted = self.accepted_keys()
                if reason is None:
                    self.assertEqual({}, blocked)
                    self.assertEqual(["alpha/macos-latest/L1"], accepted)
                else:
                    self.assertEqual([("alpha", "macos-latest", "L1")], list(blocked))
                    self.assertIn(reason, blocked[("alpha", "macos-latest", "L1")])
                    self.assertEqual([], accepted)

    def test_a_head_that_does_not_resolve_stops_rather_than_credits(self) -> None:
        plan = json.loads(self.plan_path.read_text(encoding="utf-8"))
        with self.assertRaises(RuntimeError):
            local_evidence.blocking_evidence(plan, "f" * 40)


class RigCellFixture(ObservationFixture):
    """A fetched rig staging directory published through the real command.

    The staging directories are written the way `_stage_junit` and
    `_expected_manifest` leave them (`manifest.jsonl`, `L1/<package>.xml`,
    `expected-L1.json`), and the command under test is the one
    `scripts/cross-check.sh` runs on the orchestrating host. Notes are read back
    through `verify_cells`, the question CI and the hook ask.
    """

    def plan(self) -> dict:
        document = super().plan()
        document["cells"] += [
            self.plan_cell(package, "windows-latest", "L1") for package in ("alpha", "beta")
        ]
        document["job_estimate"] = len(document["cells"])
        return plan_fixtures.finalize_plan(document)

    def setUp(self) -> None:
        super().setUp()
        self.head_tree = self.git("rev-parse", f"{self.head}^{{tree}}")
        self.remote = self.root / "remote.git"
        subprocess.run(["git", "init", "-q", "--bare", str(self.remote)], check=True)
        self.git("remote", "add", "origin", str(self.remote))
        self.git("push", "-q", "origin", "main")
        self.evidence = self.root / "evidence"

    def fetched(self, package: str = "alpha", environment: str = "wsl2-ubuntu", **kwargs) -> Path:
        """The staging directory a rig leg leaves, as `scp -r` fetches it."""
        return write_rig_reports(
            self.root / f"fetched-{environment}-{package}", package, environment, **kwargs
        )

    def publish_rig(
        self,
        environment: str,
        directory: Path,
        *,
        package: str = "alpha",
        exit_code: int = 0,
        tested_tree: str | None = None,
        dirty: bool = False,
        filters: str = "",
        run_id: str = "run-1",
        push: bool = True,
        cwd: Path | None = None,
        retry_of: str | None = None,
    ) -> subprocess.CompletedProcess:
        command = [
            sys.executable, str(OBSERVATION_NOTES), "publish-receipt", "--kind", "rig",
            "--plan", str(self.plan_path), "--package", package,
            "--environment", environment, "--reports-dir", str(directory),
            "--evidence-dir", str(self.evidence), "--run-id", run_id,
            "--head", self.head, "--base", self.base,
            "--tested-tree", self.head_tree if tested_tree is None else tested_tree,
            "--exit-code", str(exit_code), "--duration", "61",
            "--build-key", "0f1e2d3c4b5a6978", "--build-digest", "9a8b7c6d5e4f3021",
        ]
        if dirty:
            command.append("--remote-dirty")
        if filters:
            command += ["--run-filters", filters]
        if retry_of:
            command += ["--retry-of", retry_of]
        command += ["--remote", "origin"] if push else ["--no-push"]
        return subprocess.run(
            command, cwd=cwd or self.root, capture_output=True, text=True, timeout=120
        )

    def note(self, environment: str) -> dict | None:
        shown = subprocess.run(
            ["git", "notes", "--ref", f"{NOTES_PREFIX}/{environment}", "show", self.head],
            capture_output=True, text=True,
        )
        return json.loads(shown.stdout) if shown.returncode == 0 else None

    def observations(self, environment: str) -> list[dict]:
        note = self.note(environment)
        return note["observations"] if note else []

    def assertPublishedNothing(self, completed: subprocess.CompletedProcess, *reasons: str) -> None:
        self.assertEqual(3, completed.returncode, completed.stdout + completed.stderr)
        self.assertRegex(completed.stderr, r"cross-check: publishing no \S+ observation - ")
        for reason in reasons:
            self.assertIn(reason, completed.stderr)
        for environment in RIG_TARGETS:
            self.assertIsNone(self.note(environment), "a declined leg must record nothing")


class RigProducerToReuseTests(RigCellFixture):
    """AC: a finished rig leg is proof for its own environment's cell, only."""

    def test_wsl2_round_trips_to_exactly_its_own_cell(self) -> None:
        self.assertRoundTrip("wsl2-ubuntu", "windows-latest")

    def test_native_windows_round_trips_to_exactly_its_own_cell(self) -> None:
        self.assertRoundTrip("windows-latest", "wsl2-ubuntu")

    def assertRoundTrip(self, environment: str, other: str) -> None:
        completed = self.publish_rig(environment, self.fetched("alpha", environment))
        self.assertEqual(0, completed.returncode, completed.stdout + completed.stderr)
        self.assertIn(f"published a passing {environment} observation", completed.stdout)
        self.assertEqual([f"alpha/{environment}/L1"], self.accepted_keys())
        self.assertIsNone(self.note(other), "the other rig must be untouched")
        (observation,) = self.observations(environment)
        self.assertEqual("rig", observation["producer"]["kind"])
        self.assertEqual(RIG_OS[environment], observation["producer"]["host"]["os"])
        self.assertEqual("run-1", observation["producer"]["run_id"])
        self.assertEqual(RIG_TARGETS[environment], observation["proof"]["target"])
        self.assertEqual("pass", observation["cell"]["outcome"])

    def test_the_cited_proof_is_retained_in_one_directory_per_run(self) -> None:
        self.publish_rig("windows-latest", self.fetched("alpha", "windows-latest"))
        (observation,) = self.observations("windows-latest")
        retained = Path(observation["producer"]["host"]["report_dir"])
        self.assertEqual(
            self.evidence / self.head / "windows-latest" / "alpha-L1-run-1", retained
        )
        for name, field in (
            (schema.PROOF_EXPECTED_FILE, "expected_listing_digest"),
            (schema.PROOF_COMPLETION_FILE, "completion_record_digest"),
        ):
            content = (retained / name.format(package="alpha", gate="L1")).read_bytes()
            self.assertEqual(hashlib.sha256(content).hexdigest(), observation["proof"][field])
        record = json.loads((retained / "alpha-L1.completion.json").read_text())
        self.assertTrue(record["complete"])
        self.assertEqual("windows-latest", record["environment"])
        self.assertTrue((retained / "alpha-L1.xml").is_file())

    def test_both_rigs_for_one_package_are_credited_independently(self) -> None:
        self.publish_rig("windows-latest", self.fetched("alpha", "windows-latest"), run_id="w")
        self.publish_rig("wsl2-ubuntu", self.fetched("alpha", "wsl2-ubuntu"), run_id="l")
        self.assertEqual(
            ["alpha/windows-latest/L1", "alpha/wsl2-ubuntu/L1"], self.accepted_keys()
        )

    def test_sequential_packages_from_one_rig_are_unioned_not_overwritten(self) -> None:
        self.publish_rig("wsl2-ubuntu", self.fetched("alpha"), run_id="a")
        self.publish_rig("wsl2-ubuntu", self.fetched("beta"), package="beta", run_id="b")
        self.assertEqual(
            ["alpha/wsl2-ubuntu/L1", "beta/wsl2-ubuntu/L1"], self.accepted_keys()
        )
        shown = subprocess.run(
            ["git", "--git-dir", str(self.remote), "notes", "--ref",
             f"{NOTES_PREFIX}/wsl2-ubuntu", "show", self.head],
            capture_output=True, text=True, check=True,
        ).stdout
        self.assertEqual(2, len(json.loads(shown)["observations"]), "the remote carries both")

    def test_a_declined_later_cell_leaves_the_earlier_proof_untouched(self) -> None:
        self.publish_rig("wsl2-ubuntu", self.fetched("alpha"), run_id="a")
        before = self.git("notes", "--ref", f"{NOTES_PREFIX}/wsl2-ubuntu", "show", self.head)
        incomplete = self.fetched("beta", reported={"t_one": "pass"})
        completed = self.publish_rig("wsl2-ubuntu", incomplete, package="beta", run_id="b")
        self.assertEqual(3, completed.returncode)
        self.assertEqual(
            before, self.git("notes", "--ref", f"{NOTES_PREFIX}/wsl2-ubuntu", "show", self.head)
        )
        self.assertEqual(["alpha/wsl2-ubuntu/L1"], self.accepted_keys())


class RigFailureAndIncompleteTests(RigCellFixture):
    """A completed failure is an observation; an incomplete run is nothing."""

    def test_a_completed_failure_is_published_and_blocks_an_older_pass(self) -> None:
        self.publish_rig("wsl2-ubuntu", self.fetched("alpha"), run_id="pass")
        self.assertEqual(["alpha/wsl2-ubuntu/L1"], self.accepted_keys())
        failing = self.fetched("alpha", reported={"t_one": "pass", "t_two": "fail", "t_three": "pass"})
        completed = self.publish_rig("wsl2-ubuntu", failing, exit_code=100, run_id="fail")
        self.assertEqual(0, completed.returncode, completed.stdout + completed.stderr)
        self.assertIn("published a FAILING wsl2-ubuntu observation", completed.stdout)
        accepted, rejections = self.verify()
        self.assertEqual([], self.keys(accepted), "the newer failure must hide the older pass")
        self.assertTrue([r for r in rejections if r.startswith("failed-cell")], rejections)
        failure = next(o for o in self.observations("wsl2-ubuntu") if o["cell"]["outcome"] == "fail")
        self.assertNotIn("completion_record_digest", failure["proof"])
        self.assertEqual(
            {"nextest_version", "target", "expected_listing_digest"}, set(failure["proof"])
        )
        retained = Path(failure["producer"]["host"]["report_dir"])
        self.assertFalse(
            (retained / "alpha-L1.completion.json").exists(), "a failure has no completion record"
        )

    def retry_predecessor(self, environment: str) -> str:
        return subprocess.run(
            [sys.executable, str(OBSERVATION_NOTES), "retry-predecessor", "--head", self.head,
             "--environment", environment, "--package", "alpha"],
            cwd=self.root, capture_output=True, text=True, check=True, timeout=60,
        ).stdout.strip()

    def test_a_later_passing_retry_restores_reuse(self) -> None:
        failing = self.fetched(
            "alpha", "windows-latest", reported={"t_one": "fail", "t_two": "pass", "t_three": "pass"}
        )
        completed = self.publish_rig("windows-latest", failing, exit_code=100, run_id="fail")
        self.assertEqual(0, completed.returncode, completed.stdout + completed.stderr)
        self.assertEqual([], self.accepted_keys())
        # The retry learns its predecessor when it starts, as `cross-check.sh` does.
        predecessor = self.retry_predecessor("windows-latest")
        self.assertTrue(predecessor)
        completed = self.publish_rig(
            "windows-latest", self.fetched("alpha", "windows-latest"), run_id="pass",
            retry_of=predecessor,
        )
        self.assertEqual(0, completed.returncode, completed.stdout + completed.stderr)
        self.assertEqual(["alpha/windows-latest/L1"], self.accepted_keys())

    def test_a_delayed_pass_does_not_retry_a_failure_published_while_it_ran(self) -> None:
        # The passing leg started when the cell had no observation to retry.
        predecessor = self.retry_predecessor("wsl2-ubuntu")
        self.assertEqual("", predecessor)
        failing = self.fetched("alpha", reported={"t_one": "fail", "t_two": "pass", "t_three": "pass"})
        completed = self.publish_rig("wsl2-ubuntu", failing, exit_code=100, run_id="fail")
        self.assertEqual(0, completed.returncode, completed.stdout + completed.stderr)
        completed = self.publish_rig("wsl2-ubuntu", self.fetched("alpha"), run_id="pass")
        self.assertEqual(0, completed.returncode, completed.stdout + completed.stderr)
        self.assertEqual([], [o for o in self.observations("wsl2-ubuntu") if "retry_of" in o])
        accepted, rejections = self.verify()
        self.assertEqual([], self.keys(accepted))
        self.assertTrue([r for r in rejections if r.startswith("conflicting-evidence")], rejections)

    def test_a_hook_receipt_cannot_name_a_predecessor(self) -> None:
        completed = subprocess.run(
            [sys.executable, str(OBSERVATION_NOTES), "publish-receipt", "--receipt", "r.json",
             "--plan", "plan.json", "--head", self.head, "--environment", "macos-latest",
             "--retry-of", "ab" * 32],
            cwd=self.root, capture_output=True, text=True, timeout=60,
        )
        self.assertEqual(2, completed.returncode)
        self.assertIn("a hook receipt retries nothing", completed.stderr)

    def test_a_failure_without_a_manifest_is_published_without_proof(self) -> None:
        failing = self.fetched(
            "alpha", reported={"t_one": "fail", "t_two": "pass", "t_three": "pass"}, manifest=False
        )
        completed = self.publish_rig("wsl2-ubuntu", failing, exit_code=100)
        self.assertEqual(0, completed.returncode, completed.stdout + completed.stderr)
        (observation,) = self.observations("wsl2-ubuntu")
        self.assertEqual("fail", observation["cell"]["outcome"])
        self.assertNotIn("proof", observation)
        self.assertEqual([], self.accepted_keys())

    def test_a_pass_without_a_manifest_publishes_nothing(self) -> None:
        completed = self.publish_rig("wsl2-ubuntu", self.fetched("alpha", manifest=False))
        self.assertPublishedNothing(completed, "completion-manifest-missing")

    def test_a_missing_test_is_an_incomplete_run(self) -> None:
        short = self.fetched(
            "alpha", "windows-latest", reported={"t_one": "pass", "t_two": "pass"}
        )
        completed = self.publish_rig("windows-latest", short)
        self.assertPublishedNothing(completed, "completion-test-missing", "t_three")
        self.assertEqual([], self.accepted_keys())

    def test_zero_reports_against_a_nonempty_expectation_publish_nothing(self) -> None:
        completed = self.publish_rig("windows-latest", self.fetched("alpha", "windows-latest", report=False))
        self.assertPublishedNothing(completed, "no JUnit report")
        # The same, when a stray empty report exists but staged no entry for it.
        directory = self.fetched("alpha", "windows-latest", reported={})
        completed = self.publish_rig("windows-latest", directory)
        self.assertPublishedNothing(completed, "completion-test-missing")

    def test_a_failure_alongside_a_missing_test_is_incomplete_not_a_failure(self) -> None:
        mixed = self.fetched("alpha", reported={"t_one": "fail", "t_two": "pass"})
        completed = self.publish_rig("wsl2-ubuntu", mixed, exit_code=100)
        self.assertPublishedNothing(completed, "completion-test-missing")

    def test_an_empty_expectation_keeps_completions_refusal(self) -> None:
        empty = self.fetched("alpha", expected=(), reported={}, skip_listing=True)
        completed = self.publish_rig("wsl2-ubuntu", empty)
        self.assertPublishedNothing(completed, "completion-expected-empty")

    def test_an_exit_code_that_contradicts_the_report_publishes_nothing(self) -> None:
        completed = self.publish_rig("wsl2-ubuntu", self.fetched("alpha"), exit_code=1)
        self.assertPublishedNothing(completed, "exited 1", "passing")
        failing = self.fetched("alpha", reported={"t_one": "fail", "t_two": "pass", "t_three": "pass"})
        completed = self.publish_rig("wsl2-ubuntu", failing, exit_code=0)
        self.assertPublishedNothing(completed, "exited 0", "failing test")

    def test_a_manifest_from_the_other_environment_is_never_filed(self) -> None:
        """A WSL2 listing cannot make a native Windows observation, or the reverse."""
        wrong = self.fetched("alpha", "wsl2-ubuntu")
        completed = self.publish_rig("windows-latest", wrong)
        self.assertPublishedNothing(completed, "completion-manifest-provenance", "names environment 'wsl2-ubuntu'")

    def test_only_rig_environments_can_be_recorded(self) -> None:
        completed = self.publish_rig("macos-latest", self.fetched("alpha"))
        self.assertPublishedNothing(completed, "not a rig environment")


class RigQualificationTests(RigCellFixture):
    """Runs that are smoke evidence only: the reason is printed, nothing recorded."""

    def test_a_tree_that_is_not_the_heads_publishes_nothing(self) -> None:
        completed = self.publish_rig("wsl2-ubuntu", self.fetched("alpha"), tested_tree="0" * 40)
        self.assertPublishedNothing(completed, "is not this head's tree")
        self.assertFalse(self.evidence.exists(), "nothing is retained for a declined leg")

    def test_a_dirty_remote_publishes_nothing(self) -> None:
        completed = self.publish_rig("windows-latest", self.fetched("alpha", "windows-latest"), dirty=True)
        self.assertPublishedNothing(completed, "dirty")

    def test_a_filtered_run_publishes_nothing(self) -> None:
        completed = self.publish_rig("wsl2-ubuntu", self.fetched("alpha"), filters="level2_")
        self.assertPublishedNothing(completed, "narrowed by")

    def test_a_package_the_plan_did_not_schedule_publishes_nothing(self) -> None:
        completed = self.publish_rig("wsl2-ubuntu", self.fetched("gamma"), package="gamma")
        self.assertPublishedNothing(completed, "has no gamma/wsl2-ubuntu/L1 cell")

    def test_a_missing_staging_directory_publishes_nothing(self) -> None:
        completed = self.publish_rig("wsl2-ubuntu", self.root / "never-fetched")
        self.assertPublishedNothing(completed, "no JUnit report")

    def test_an_unreachable_remote_keeps_the_proof_local_and_others_scheduled(self) -> None:
        self.git("remote", "set-url", "origin", str(self.root / "missing.git"))
        # In-process, so the retries skip production's randomized backoff; the
        # CLI wiring is covered by the successful and `--no-push` rig tests.
        real_publish = observation_notes.publish
        backoffs: list[float] = []

        def unhurried(*args, **kwargs):
            return real_publish(*args, **kwargs, sleep=backoffs.append)

        stderr = io.StringIO()
        previous = Path.cwd()
        os.chdir(self.root)
        try:
            with unittest.mock.patch.object(observation_notes, "publish", unhurried), \
                    contextlib.redirect_stderr(stderr):
                code = observation_notes.publish_rig_cell(
                    remote="origin",
                    plan_path=str(self.plan_path),
                    package="alpha",
                    environment="wsl2-ubuntu",
                    reports_dir=str(self.fetched("alpha")),
                    evidence_dir=str(self.evidence),
                    run_id="run-1",
                    head=self.head,
                    base=self.base,
                    tested_tree=self.head_tree,
                    remote_dirty=False,
                    run_filters="",
                    exit_code=0,
                    duration_s=61,
                    host_label="",
                    build_key="0f1e2d3c4b5a6978",
                    build_digest="9a8b7c6d5e4f3021",
                )
        finally:
            os.chdir(previous)
        self.assertEqual(4, code, stderr.getvalue())
        self.assertIn("locally; it could not be pushed", stderr.getvalue())
        self.assertEqual(
            observation_notes.MAX_ATTEMPTS - 1, len(backoffs), "every failed attempt but the last backs off"
        )
        self.assertEqual(["alpha/wsl2-ubuntu/L1"], self.accepted_keys(), "proof stays on this host")
        # A reader who only has the remote sees nothing, so the cell stays scheduled.
        clone = self.root / "clone"
        subprocess.run(["git", "clone", "-q", str(self.remote), str(clone)], check=True)
        previous = Path.cwd()
        os.chdir(clone)
        try:
            accepted, _ = local_evidence.verify_cells(str(self.plan_path), self.base, self.head)
        finally:
            os.chdir(previous)
        self.assertEqual([], accepted)

    def test_a_run_with_no_push_target_is_recorded_locally_only(self) -> None:
        completed = self.publish_rig("wsl2-ubuntu", self.fetched("alpha"), push=False)
        self.assertEqual(4, completed.returncode)
        self.assertEqual(["alpha/wsl2-ubuntu/L1"], self.accepted_keys())

    def test_two_runs_of_one_cell_keep_separate_proof_directories(self) -> None:
        self.publish_rig("wsl2-ubuntu", self.fetched("alpha"), run_id="first")
        self.publish_rig("wsl2-ubuntu", self.fetched("alpha"), run_id="second")
        first = self.evidence / self.head / "wsl2-ubuntu" / "alpha-L1-first"
        second = self.evidence / self.head / "wsl2-ubuntu" / "alpha-L1-second"
        self.assertTrue((first / "alpha-L1.completion.json").is_file())
        self.assertTrue((second / "alpha-L1.completion.json").is_file())
        self.assertEqual(["alpha/wsl2-ubuntu/L1"], self.accepted_keys())

    def test_retained_proof_that_was_altered_is_not_credited(self) -> None:
        self.publish_rig("windows-latest", self.fetched("alpha", "windows-latest"))
        retained = self.evidence / self.head / "windows-latest" / "alpha-L1-run-1"
        (retained / "alpha-L1.completion.json").write_text("{}", encoding="utf-8")
        accepted, rejections = self.verify()
        self.assertEqual([], accepted)
        self.assertTrue([r for r in rejections if "observation-report-unavailable" in r], rejections)


class PartialRecoveryTests(ObservationFixture):
    """Rig and hosted proof through one verifier and overlay, across partial runs.

    A nightly can pass in one environment, fail or be cancelled in another, and
    be retried; what survives must be exactly what completed, and the retry must
    execute only what is still unproved.
    """

    def hosted(self, package: str, *, outcome: str = "pass", retry_of: str | None = None) -> dict:
        observation = self.observation(
            package, kind="hosted", store="artifact", outcome=outcome, retry_of=retry_of
        )
        body = {k: v for k, v in observation.items() if k != "observation_id"}
        body["producer"] = {
            **body["producer"],
            "workflow": ".github/workflows/ci.yml",
            "run_id": "424242",
            "attempt": 1,
        }
        if outcome == "fail":
            body.pop("proof", None)
        return observation_notes.with_identity(body)

    def rig(self, package: str, **kwargs) -> dict:
        return self.observation(
            package, kind="rig", report_dir=self.retained_dir(f"rig-{package}-{len(kwargs)}"), **kwargs
        )

    @classmethod
    def setUpClass(cls) -> None:
        super().setUpClass()
        cls.planner = real_planner(enforced_by="the repo-deps companion suites (BISCUIT_REQUIRE_CARGO)")

    def overlaid(self, **kwargs) -> dict[str, tuple[str, str]]:
        """The verifier's decision overlaid by the real `ci-planner apply`,
        exactly as `just ci-local --plan` overlays it."""
        accepted, rejections = self.verify(report_probe=lambda report, observation: True, **kwargs)
        accepted_file = self.root / "accepted.json"
        rejected_file = self.root / "rejections.json"
        accepted_file.write_text(json.dumps(accepted), encoding="utf-8")
        rejected_file.write_text(json.dumps(rejections), encoding="utf-8")
        completed = subprocess.run(
            [
                str(self.planner), "apply", "--selection", str(self.plan_path),
                "--accepted-cells", str(accepted_file),
                "--evidence-rejections", str(rejected_file), "--resolved-plan",
            ],
            capture_output=True, text=True, check=False,
        )
        self.assertEqual(0, completed.returncode, completed.stderr)
        applied = json.loads(completed.stdout)
        self.assertEqual([], schema.validate_resolved_plan(applied))
        return {
            f"{c['package']}/{c['environment']}/{c['gate']}": (c["execution"], c["state"])
            for c in applied["cells"]
        }

    def advance(self, relative: str, text: str) -> str:
        self.write(relative, text)
        self.git("commit", "-q", "-am", f"touch {relative}")
        self.head = self.git("rev-parse", "HEAD")
        self.plan_path.write_text(schema.canonical(self.plan()), encoding="utf-8")
        return self.head

    def test_proof_survives_a_failure_and_a_cancellation_and_the_retry_runs_only_the_rest(self) -> None:
        self.add_note(
            "wsl2-ubuntu",
            self.collection([self.rig("alpha"), self.rig("beta")], environment="wsl2-ubuntu"),
        )
        failed_beta = self.hosted("beta", outcome="fail")
        self.add_note(
            "macos-latest", self.collection([self.hosted("alpha"), failed_beta])
        )
        # ubuntu-latest was cancelled before it recorded anything.
        first = self.overlaid()
        self.assertEqual(("reuse", "reused"), first["alpha/wsl2-ubuntu/L1"])
        self.assertEqual(("reuse", "reused"), first["beta/wsl2-ubuntu/L1"])
        self.assertEqual(("reuse", "reused"), first["alpha/macos-latest/L1"])
        executing = sorted(key for key, (execution, _) in first.items() if execution == "execute")
        self.assertEqual(
            ["alpha/ubuntu-latest/L1", "beta/macos-latest/L1", "beta/ubuntu-latest/L1"], executing
        )

        # The retry passes the failed cell and runs the cancelled environment; the
        # earlier proof is untouched.
        self.add_note(
            "macos-latest",
            self.collection(
                [
                    self.hosted("alpha"),
                    failed_beta,
                    self.hosted("beta", retry_of=failed_beta["observation_id"]),
                ]
            ),
        )
        self.add_note(
            "ubuntu-latest",
            self.collection([self.hosted("alpha"), self.hosted("beta")], environment="ubuntu-latest"),
        )
        second = self.overlaid()
        self.assertEqual({"reuse"}, {execution for execution, _ in second.values()})

    def test_a_later_main_commit_reuses_unchanged_inputs_and_reruns_changed_ones(self) -> None:
        for environment, kind in (("wsl2-ubuntu", "rig"), ("macos-latest", "hosted")):
            made = self.rig if kind == "rig" else self.hosted
            self.add_note(
                environment,
                self.collection([made("alpha"), made("beta")], environment=environment),
            )
        self.advance("docs/unrelated.md", "prose that no gate reads\n")
        unchanged = self.overlaid()
        for key in ("alpha/wsl2-ubuntu/L1", "beta/wsl2-ubuntu/L1", "alpha/macos-latest/L1"):
            self.assertEqual(("reuse", "reused"), unchanged[key], key)
        self.advance("pkg/alpha/src/lib.rs", "pub fn alpha() { /* changed again */ }\n")
        changed = self.overlaid()
        self.assertEqual(("execute", "pending"), changed["alpha/wsl2-ubuntu/L1"])
        self.assertEqual(("execute", "pending"), changed["alpha/macos-latest/L1"])
        self.assertEqual(("reuse", "reused"), changed["beta/wsl2-ubuntu/L1"])
        self.assertEqual(("reuse", "reused"), changed["beta/macos-latest/L1"])

    def test_a_warn_mode_failure_in_one_environment_does_not_hide_a_pass_in_another(self) -> None:
        self.add_note(
            "macos-latest", self.collection([self.observation("alpha", outcome="fail")])
        )
        self.add_note(
            "wsl2-ubuntu",
            self.collection([self.rig("alpha")], environment="wsl2-ubuntu"),
        )
        states = self.overlaid()
        self.assertEqual(("execute", "pending"), states["alpha/macos-latest/L1"])
        self.assertEqual(("reuse", "reused"), states["alpha/wsl2-ubuntu/L1"])

    def test_an_unordered_rig_and_hosted_disagreement_executes_until_a_later_commit_settles_it(self) -> None:
        self.add_note(
            "wsl2-ubuntu",
            self.collection(
                [self.rig("beta"), self.hosted("beta", outcome="fail")], environment="wsl2-ubuntu"
            ),
        )
        conflicted = self.overlaid()
        self.assertEqual(("execute", "pending"), conflicted["beta/wsl2-ubuntu/L1"])
        _, rejections = self.verify(report_probe=lambda report, observation: True)
        self.assertTrue(any(r.startswith("conflicting-evidence") for r in rejections), rejections)

        later = self.advance("docs/unrelated.md", "prose that no gate reads\n")
        self.add_note(
            "wsl2-ubuntu",
            self.collection([self.rig("beta", duration_s=77)], environment="wsl2-ubuntu", commit=later),
            later,
        )
        settled = self.overlaid()
        self.assertEqual(("reuse", "reused"), settled["beta/wsl2-ubuntu/L1"])

    def test_a_hosted_pass_whose_artifacts_expired_executes_while_the_rig_pass_stays_reusable(self) -> None:
        self.add_note(
            "wsl2-ubuntu", self.collection([self.rig("alpha")], environment="wsl2-ubuntu")
        )
        self.add_note("macos-latest", self.collection([self.hosted("alpha")]))
        accepted, rejections = self.verify(report_probe=lambda report, observation: False)
        self.assertEqual(["alpha/wsl2-ubuntu/L1"], self.keys(accepted))
        self.assertTrue(
            any(r.startswith("observation-report-unavailable") for r in rejections), rejections
        )


if __name__ == "__main__":
    unittest.main(verbosity=2)
