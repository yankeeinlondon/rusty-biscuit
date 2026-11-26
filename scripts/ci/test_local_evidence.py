#!/usr/bin/env python3
"""Tests for exact-tree local CI evidence."""

from __future__ import annotations

import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

import affected_scope  # noqa: E402
import local_evidence  # noqa: E402
import plan_fixtures  # noqa: E402
import schema  # noqa: E402
import test_evidence_reuse  # noqa: E402
from local_evidence import (  # noqa: E402
    NOTES_PREFIX,
    gate_global_inputs,
    SCOPE_NOTES_REF,
    record,
    record_scope,
    verified_environment,
    verify_cells,
    verify_scope,
)


class RepositoryFixture(unittest.TestCase):
    """Two commits, `base` then `head`, with a legacy scope document beside them."""

    def setUp(self) -> None:
        self.previous_cwd = Path.cwd()
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name)
        os.chdir(self.root)
        self.git("init", "-q", "-b", "main")
        self.git("config", "user.name", "CI Test")
        self.git("config", "user.email", "ci@example.com")
        (self.root / "file").write_text("base\n", encoding="utf-8")
        self.git("add", "file")
        self.git("commit", "-q", "-m", "base")
        self.base = self.git("rev-parse", "HEAD")
        (self.root / "file").write_text("head\n", encoding="utf-8")
        self.git("commit", "-q", "-am", "head")
        self.head = self.git("rev-parse", "HEAD")
        self.scope = self.root / "scope.json"
        self.scope.write_text(
            json.dumps(
                {
                    "source_packages": ["alpha"],
                    "reverse_dependencies": ["consumer"],
                    "matrix": [
                        {
                            "package": "alpha",
                            "gates": ["lint", "check", "test"],
                            "tiers": ["L1", "L2"],
                            "native_environments": [
                                "ubuntu-latest",
                                "windows-latest",
                                "macos-latest",
                            ],
                            "l2_environments": ["ubuntu-latest", "macos-latest"],
                            "wsl": True,
                        },
                        {"package": "consumer", "gates": ["check"]},
                    ],
                }
            ),
            encoding="utf-8",
        )

    def tearDown(self) -> None:
        os.chdir(self.previous_cwd)
        self.temporary_directory.cleanup()

    def git(self, *args: str) -> str:
        return subprocess.run(
            ["git", *args], check=True, capture_output=True, text=True
        ).stdout.strip()

    def add_note(self, environment: str, contents: str) -> None:
        self.git(
            "notes",
            "--ref",
            f"{NOTES_PREFIX}/{environment}",
            "add",
            "-m",
            contents,
            self.head,
        )



class LocalEvidenceTests(RepositoryFixture):
    def test_record_names_exact_source_reverse_and_tier_scope(self) -> None:
        document = json.loads(
            record(str(self.scope), self.base, self.head, "macos-latest")
        )
        self.assertEqual(["alpha"], document["source_packages"])
        self.assertEqual(["consumer"], document["reverse_dependencies"])
        self.assertEqual(["alpha"], document["l1_packages"])
        self.assertEqual(["alpha"], document["l2_packages"])

    def test_matching_note_excludes_its_environment(self) -> None:
        contents = record(str(self.scope), self.base, self.head, "macos-latest")
        self.add_note("macos-latest", contents)
        self.assertEqual(
            "macos-latest", verified_environment(str(self.scope), self.base, self.head)
        )

    def test_scope_drift_invalidates_the_note(self) -> None:
        contents = record(str(self.scope), self.base, self.head, "macos-latest")
        self.add_note("macos-latest", contents)
        document = json.loads(self.scope.read_text(encoding="utf-8"))
        document["source_packages"].append("beta")
        self.scope.write_text(json.dumps(document), encoding="utf-8")
        self.assertEqual("", verified_environment(str(self.scope), self.base, self.head))

    def test_advanced_pr_base_reuses_only_matching_scope(self) -> None:
        contents = record(str(self.scope), self.base, self.head, "macos-latest")
        self.add_note("macos-latest", contents)
        self.git("checkout", "-q", "-b", "advanced-base", self.base)
        (self.root / "file").write_text("upstream\n", encoding="utf-8")
        self.git("commit", "-q", "-am", "advance PR base")
        pr_base = self.git("rev-parse", "HEAD")
        self.assertNotEqual(pr_base, self.git("merge-base", pr_base, self.head))
        self.assertEqual(
            "macos-latest", verified_environment(str(self.scope), pr_base, self.head)
        )

        document = json.loads(self.scope.read_text(encoding="utf-8"))
        document["source_packages"].append("upstream-package")
        self.scope.write_text(json.dumps(document), encoding="utf-8")
        self.assertEqual("", verified_environment(str(self.scope), pr_base, self.head))
        with self.assertRaisesRegex(ValueError, "must be an ancestor"):
            record(str(self.scope), pr_base, self.head, "macos-latest")

    def test_invalid_or_unrelated_base_is_a_cache_miss(self) -> None:
        contents = record(str(self.scope), self.base, self.head, "macos-latest")
        self.add_note("macos-latest", contents)
        self.assertEqual("", verified_environment(str(self.scope), "missing-ref", self.head))
        self.git("checkout", "-q", "--orphan", "unrelated")
        self.git("commit", "-q", "-am", "unrelated history")
        unrelated = self.git("rev-parse", "HEAD")
        self.assertEqual("", verified_environment(str(self.scope), unrelated, self.head))


class ScopeReceiptTests(RepositoryFixture):
    """The scope receipt of fixes/2026-09-10-local-affected-scope, R1-R3."""

    def setUp(self) -> None:
        super().setUp()
        self.plan = plan_fixtures.finalize_plan({
            "schema_version": schema.RESOLVED_PLAN_SCHEMA_VERSION,
            "base": self.base,
            "head": self.head,
            "change_class": "package",
            # Frozen from `ci-planner select --resolved-plan -- alpha/src/lib.rs`.
            "change_inventory": {
                "diff_available": True,
                "paths": {"configuration": [], "documentation": [], "source": ["alpha/src/lib.rs"], "other": []},
                "counts": {"configuration": 0, "documentation": 0, "source": 1, "other": 0, "total": 1},
                "deleted": [],
            },
            "full_scope": False,
            "full_scope_gates": [],
            "areas": [{"area": "pkg", "selection_reason": "source change", "packages": ["alpha"]}],
            "packages": [
                {
                    "package": "alpha",
                    "area": "pkg",
                    "selection_reason": "source change",
                    "gates": ["L1"],
                    "targets": ["lib", "test"],
                    "tiers": ["L1"],
                    "test_args": "",
                    "check_args": "-p alpha",
                    "l2_backends": [],
                    "runner_tools": [],
                    "archive_includes": [],
                    "sidecars": [],
                    "companion_suites": [],
                    "l1_include_slow": False,
                    "native": {},
                }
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
            "cells": [
                {
                    "package": "alpha",
                    "area": "pkg",
                    "environment": "macos-latest",
                    "gate": "L1",
                    "execution": "execute",
                    "origin": "ci",
                    "state": "pending",
                    "reusable": True,
                    "target_kinds": ["lib", "test"],
                    "compile_coverage_from": "L1",
                    "selection_reason": "no evidence",
                    "build": "1111222233334444",
                }
            ],
            "builds": [
                {
                    "key": "1111222233334444",
                    "package": "alpha",
                    "producer": "macos-latest",
                    "artifact": "build-alpha-macos-latest-1111222233334444",
                    "compatible_environments": ["macos-latest"],
                    "compatibility_reason": "aarch64-apple-darwin archive produced on macos-latest",
                    "consumers": [{"environment": "macos-latest", "gate": "L1"}],
                    "identity": {
                        "source_commit": self.head,
                        "lockfile": "aaaabbbbccccdddd",
                        "rust": "1.97.1",
                        "nextest": "latest",
                        "host": "aarch64-apple-darwin",
                        "target": "aarch64-apple-darwin",
                        "profile": "test",
                        "rustflags": "",
                        "cargo_config": [],
                        "linker": "cc",
                        "archive_format": "tar.zst",
                        "package": "alpha",
                        "target_kinds": ["lib", "test"],
                        "features": "",
                        "native": [],
                        "archive_includes": [],
                        "sidecars": [],
                    },
                }
            ],
            "accepted_evidence": [],
            "policy_gaps": [],
            "prohibited_cells": [],
            "job_estimate": 1,
            "preflight_os": ["macos-latest"],
            "preflight_reason": "package-local change",
            "flags": {},
        })
        self.projection = {
            name: [] for name in schema.SCOPE_PROJECTION_FIELDS
        } | {
            "packages": ["alpha"],
            "area_matrix": {},
            "area_slugs": {},
            "full_scope": False,
            "change_class": "package",
            "preflight_reason": "package-local change",
            "job_estimate": 1,
            "flags": {},
        }
        self.plan_path = self.root / "plan.json"
        self.plan_path.write_text(schema.canonical(self.plan), encoding="utf-8")
        self.projection_path = self.root / "projection.json"
        self.projection_path.write_text(schema.canonical(self.projection), encoding="utf-8")

    def receipt(self) -> str:
        return record_scope(str(self.plan_path), str(self.projection_path), self.base, self.head)

    def add_scope_note(self, contents: str) -> None:
        self.git("notes", "--ref", SCOPE_NOTES_REF, "add", "-f", "-m", contents, self.head)

    def test_a_receipt_binds_the_exact_base_head_and_tree(self) -> None:
        document = json.loads(self.receipt())
        self.assertEqual([], schema.validate_scope_receipt(document))
        self.assertEqual(self.base, document["base"])
        self.assertEqual(self.head, document["head"])
        self.assertEqual(self.git("rev-parse", f"{self.head}^{{tree}}"), document["tree"])
        self.assertEqual(self.plan, document["plan"])
        self.assertEqual(self.projection, document["scope"])

    def test_recording_twice_is_byte_identical(self) -> None:
        self.assertEqual(self.receipt(), self.receipt())

    def test_an_advanced_base_is_exactly_bound(self) -> None:
        self.git("checkout", "-q", "-b", "elsewhere", self.base)
        (self.root / "file").write_text("elsewhere\n", encoding="utf-8")
        self.git("commit", "-q", "-am", "elsewhere")
        elsewhere = self.git("rev-parse", "HEAD")
        self.plan["base"] = elsewhere
        self.plan_path.write_text(schema.canonical(self.plan), encoding="utf-8")
        self.add_scope_note(record_scope(str(self.plan_path), str(self.projection_path), elsewhere, self.head))
        document, reason = verify_scope(elsewhere, self.head)
        self.assertEqual("", reason)
        self.assertEqual(elsewhere, document["base"])
        document, reason = verify_scope(self.base, self.head)
        self.assertIsNone(document)
        self.assertTrue(reason.startswith("scope-base-mismatch:"), reason)

    def test_the_exact_identity_is_a_hit_carrying_both_documents(self) -> None:
        self.add_scope_note(self.receipt())
        document, reason = verify_scope(self.base, self.head)
        self.assertEqual("", reason)
        self.assertEqual(self.plan, document["plan"])
        self.assertEqual(self.projection, document["scope"])

    def test_a_missing_note_is_scope_missing(self) -> None:
        document, reason = verify_scope(self.base, self.head)
        self.assertIsNone(document)
        self.assertTrue(reason.startswith("scope-missing:"), reason)

    def test_an_unresolvable_pair_is_scope_missing(self) -> None:
        self.add_scope_note(self.receipt())
        _, reason = verify_scope("no-such-ref", self.head)
        self.assertTrue(reason.startswith("scope-missing:"), reason)

    def test_another_base_is_scope_base_mismatch(self) -> None:
        self.add_scope_note(self.receipt())
        self.git("checkout", "-q", "-b", "advanced", self.base)
        (self.root / "file").write_text("upstream\n", encoding="utf-8")
        self.git("commit", "-q", "-am", "advance the base")
        advanced = self.git("rev-parse", "HEAD")
        document, reason = verify_scope(advanced, self.head)
        self.assertIsNone(document)
        self.assertTrue(reason.startswith("scope-base-mismatch:"), reason)

    def test_a_note_declaring_another_head_is_scope_head_mismatch(self) -> None:
        document = json.loads(self.receipt())
        document["head"] = self.base
        self.add_scope_note(schema.canonical(document))
        _, reason = verify_scope(self.base, self.head)
        self.assertTrue(reason.startswith("scope-head-mismatch:"), reason)

    def test_a_note_declaring_another_tree_is_scope_tree_mismatch(self) -> None:
        document = json.loads(self.receipt())
        document["tree"] = self.git("rev-parse", f"{self.base}^{{tree}}")
        self.add_scope_note(schema.canonical(document))
        _, reason = verify_scope(self.base, self.head)
        self.assertTrue(reason.startswith("scope-tree-mismatch:"), reason)

    def test_another_schema_version_is_scope_schema(self) -> None:
        document = json.loads(self.receipt())
        document["schema_version"] = 99
        self.add_scope_note(schema.canonical(document))
        _, reason = verify_scope(self.base, self.head)
        self.assertTrue(reason.startswith("scope-schema:"), reason)

    def test_a_receipt_of_another_plan_generation_is_scope_schema(self) -> None:
        # The run's activation decision names the plan generation; a receipt
        # the hook planned under another decision must be recalculated.
        self.add_scope_note(self.receipt())
        document, reason = verify_scope(self.base, self.head, plan_generation=schema.REPORTING_PLAN_SCHEMA_VERSION)
        self.assertIsNone(document)
        self.assertTrue(reason.startswith("scope-schema:"), reason)
        self.assertIn(f"this run plans version {schema.REPORTING_PLAN_SCHEMA_VERSION}", reason)
        # The reporting generation, and the retired generations a receipt
        # written before the guard's scope left the plan still carries.
        for carried in (schema.REPORTING_PLAN_SCHEMA_VERSION, 8, 9):
            with self.subTest(carried=carried):
                newer = json.loads(self.receipt())
                newer["plan_schema_version"] = carried
                self.add_scope_note(schema.canonical(newer))
                _, reason = verify_scope(self.base, self.head)
                self.assertTrue(reason.startswith("scope-schema:"), reason)
                self.assertIn(f"this run plans version {schema.RESOLVED_PLAN_SCHEMA_VERSION}", reason)

    def test_a_malformed_note_is_scope_malformed(self) -> None:
        self.add_scope_note("{not json")
        _, reason = verify_scope(self.base, self.head)
        self.assertTrue(reason.startswith("scope-malformed:"), reason)
        document = json.loads(self.receipt())
        del document["plan"]
        self.add_scope_note(schema.canonical(document))
        _, reason = verify_scope(self.base, self.head)
        self.assertTrue(reason.startswith("scope-malformed:"), reason)

    def test_a_receipt_carrying_a_release_comparison_is_never_reused(self) -> None:
        # Only the trusted planner projects a release comparison; a receipt
        # the hook recorded cannot supply one, on any route.
        document = json.loads(self.receipt())
        document["plan"]["release_comparison"] = {
            "head": self.head, "outcome": "unavailable", "reason": "record-missing",
            "applied_environments": [],
        }
        self.add_scope_note(schema.canonical(document))
        for event in (None, "pull_request", "push"):
            with self.subTest(event=event):
                found, reason = verify_scope(self.base, self.head, event)
                self.assertIsNone(found)
                self.assertTrue(reason.startswith("scope-malformed:"), reason)
                self.assertIn("trusted planner", reason)
        self.add_scope_note(self.receipt())
        self.assertEqual("", verify_scope(self.base, self.head)[1], "control")

    def test_an_older_commits_note_is_never_consulted(self) -> None:
        # Scope binds to an exact head: a note on the parent, however valid
        # for the parent, says nothing about this head.
        older = json.loads(self.receipt())
        self.git("notes", "--ref", SCOPE_NOTES_REF, "add", "-f", "-m", schema.canonical(older), self.base)
        _, reason = verify_scope(self.base, self.head)
        self.assertTrue(reason.startswith("scope-missing:"), reason)

    def test_the_scope_ref_is_not_an_environment_ref(self) -> None:
        # `verify_cells` walks `refs/notes/ci-local/<environment>`; the scope
        # note lives beside them and must be invisible to that walk.
        self.assertNotIn("scope", schema.ENVIRONMENTS)
        self.assertNotIn(SCOPE_NOTES_REF, {f"{NOTES_PREFIX}/{env}" for env in schema.ENVIRONMENTS})
        self.add_scope_note(self.receipt())
        accepted, rejections = verify_cells(str(self.plan_path), self.base, self.head)
        self.assertEqual(([], []), (accepted, rejections))

    def test_every_miss_code_is_in_the_shared_vocabulary(self) -> None:
        for code in ("scope-missing", "scope-schema", "scope-head-mismatch",
                     "scope-tree-mismatch", "scope-base-mismatch", "scope-malformed"):
            self.assertIn(code, schema.SCOPE_REJECTIONS)

    def test_the_cli_projects_the_canonical_plan_on_a_hit_and_exits_3_on_a_miss(self) -> None:
        tool = Path(__file__).resolve().parent / "local_evidence.py"

        def run(*args: str) -> subprocess.CompletedProcess:
            return subprocess.run(
                ["python3", str(tool), *args], capture_output=True, text=True, check=False
            )

        recorded = run(
            "scope-record", "--plan", str(self.plan_path), "--scope",
            str(self.projection_path), "--base", self.base, "--head", self.head,
        )
        self.assertEqual(0, recorded.returncode, recorded.stderr)
        self.assertEqual(self.receipt(), recorded.stdout.strip())
        outputs = ["--plan-out", "plan-out.json", "--scope-out", "scope-out.json",
                   "--reason-out", "reason.txt"]
        missed = run("scope-verify", "--base", self.base, "--head", self.head, *outputs)
        self.assertEqual(3, missed.returncode, missed.stderr)
        self.assertTrue(Path("reason.txt").read_text(encoding="utf-8").startswith("scope-missing:"))
        self.assertFalse(Path("plan-out.json").exists())
        self.add_scope_note(recorded.stdout.strip())
        hit = run("scope-verify", "--base", self.base, "--head", self.head, *outputs)
        self.assertEqual(0, hit.returncode, hit.stderr)
        self.assertEqual(schema.canonical(self.plan), Path("plan-out.json").read_text(encoding="utf-8"))
        # `scope-verify` projects through the planner module `local_evidence`
        # itself imports; the scope-note path and that import retire together.
        self.assertEqual(
            schema.canonical(affected_scope.legacy_scope_document(self.plan)),
            Path("scope-out.json").read_text(encoding="utf-8"),
        )
        Path("plan-out.json").unlink()
        newer = run("scope-verify", "--base", self.base, "--head", self.head, "--plan-generation", "11", *outputs)
        self.assertEqual(3, newer.returncode, newer.stderr)
        self.assertTrue(Path("reason.txt").read_text(encoding="utf-8").startswith("scope-schema:"))
        self.assertFalse(Path("plan-out.json").exists())


class BlockingDispositionTests(test_evidence_reuse.ObservationFixture):
    """`blocking_dispositions` is `blocking_evidence` typed: the failure or
    conflict behind each blocked cell and the survivors it rests on."""

    KEY = ("alpha", "macos-latest", "L1")

    def dispositions(self) -> list[dict]:
        plan = json.loads(self.plan_path.read_text(encoding="utf-8"))
        return local_evidence.blocking_dispositions(plan, self.head)

    def blocked(self) -> dict:
        plan = json.loads(self.plan_path.read_text(encoding="utf-8"))
        return local_evidence.blocking_evidence(plan, self.head)

    def reference(self, observation: dict) -> dict:
        return {"identifier": observation["observation_id"], "source": f"{NOTES_PREFIX}/macos-latest"}

    def test_a_failure_cites_every_failing_survivor(self) -> None:
        first = self.observation("alpha", outcome="fail")
        second = self.observation("alpha", outcome="fail", duration_s=13)
        self.add_note("macos-latest", self.collection([first, second]))
        expected = sorted([self.reference(first), self.reference(second)], key=lambda r: r["identifier"])
        self.assertEqual(
            [{"package": "alpha", "environment": "macos-latest", "gate": "L1", "kind": "failure",
              "reason": self.blocked()[self.KEY], "references": expected}],
            self.dispositions(),
        )

    def test_a_conflict_cites_the_pass_and_the_failure_in_survivor_order(self) -> None:
        passed, failed = self.observation("alpha"), self.observation("alpha", outcome="fail")
        self.add_note("macos-latest", self.collection([passed, failed]))
        [disposition] = self.dispositions()
        self.assertEqual("conflict", disposition["kind"])
        self.assertEqual(self.blocked()[self.KEY], disposition["reason"])
        expected = sorted([self.reference(passed), self.reference(failed)], key=lambda r: r["identifier"])
        self.assertEqual(expected, disposition["references"])

    def test_an_ordered_retry_or_a_descendant_pass_leaves_none(self) -> None:
        failed = self.observation("alpha", outcome="fail")
        self.add_note("macos-latest", self.collection([failed, self.observation("alpha", retry_of=failed["observation_id"])]))
        self.assertEqual([], self.dispositions())

        # Beta's inputs are unchanged since the base, so its failure there is
        # qualifying and the pass on the head supersedes it by ancestry.
        self.add_note("macos-latest", self.collection([self.observation("beta", outcome="fail")], commit=self.base), self.base)
        self.add_note("macos-latest", self.collection([self.observation("beta")]))
        self.assertEqual([], self.dispositions())

    def test_a_failure_whose_gate_inputs_changed_leaves_none(self) -> None:
        self.add_note("macos-latest", self.collection([self.observation("alpha", outcome="fail")], commit=self.base), self.base)
        self.assertEqual({}, self.blocked())
        self.assertEqual([], self.dispositions())

    def test_the_cli_writes_the_array_only_when_asked(self) -> None:
        self.add_note("macos-latest", self.collection([self.observation("alpha", outcome="fail")]))
        tool = Path(__file__).resolve().parent / "local_evidence.py"
        command = ["python3", str(tool), "verify", "--plan", str(self.plan_path), "--base", self.base,
                   "--head", self.head, "--cells"]
        target = self.root / "blocking.json"

        plain = subprocess.run(command, capture_output=True, text=True, check=False)
        self.assertEqual(0, plain.returncode, plain.stderr)
        self.assertFalse(target.exists())

        typed = subprocess.run([*command, "--blocking-evidence", str(target)], capture_output=True, text=True, check=False)
        self.assertEqual(0, typed.returncode, typed.stderr)
        self.assertEqual(plain.stdout, typed.stdout)
        written = json.loads(target.read_text(encoding="utf-8"))
        expected: list[dict] = []
        verify_cells(str(self.plan_path), self.base, self.head, dispositions=expected)
        self.assertEqual(expected, written)
        self.assertEqual(["failure"], [entry["kind"] for entry in written])


class OrchestrationExclusionTests(unittest.TestCase):
    """Ruling R11's identity half, through the function that computes it.

    A workflow that forces workspace scope decides what CI RUNS; it never
    changes what a local gate PRODUCES. `gate_global_inputs` is where that
    distinction is applied, so the exclusion is asserted there rather than
    against the table it reads.
    """

    SCHEDULING = ".github/workflows/_area-ci.yml"

    def test_no_gates_identity_includes_a_scheduling_workflow(self) -> None:
        for gate in ("L1", "L2", "browser", "lint", "check"):
            inputs = gate_global_inputs(gate)
            for path in inputs:
                self.assertFalse(
                    path.startswith(".github/workflows/"),
                    f"{gate} counts {path} as a gate input; editing a workflow "
                    "would invalidate every published local cell for it",
                )

    def test_the_scheduling_workflow_still_forces_workspace_scope(self) -> None:
        # The other half of the pairing, restated here so a reader of this file
        # sees both: excluded from identity, and still global to selection.
        # The shared gate-input policy, which selection and identity both load.
        policy = json.loads(
            (Path(__file__).resolve().parent / "gate-input-policy.json").read_text(encoding="utf-8")
        )
        self.assertIn(self.SCHEDULING, policy["global_paths_all_gates"])
        self.assertIn(self.SCHEDULING, policy["orchestration_paths"])

    def test_the_toolchain_and_lockfile_inputs_are_not_swept_away_with_them(
        self,
    ) -> None:
        # Non-vacuity: the exclusion is narrow. A real compile input must still
        # be in every gate's identity.
        for gate in ("L1", "lint"):
            inputs = gate_global_inputs(gate)
            self.assertIn("rust-toolchain.toml", inputs)
            self.assertIn("Cargo.lock", inputs)


class BatchedGitReadTests(RepositoryFixture):
    """The batched reads answer exactly what one Git command per read did."""

    def spy(self) -> list[tuple[str, ...]]:
        calls: list[tuple[str, ...]] = []
        original_git = local_evidence.git

        def spy(*args: str) -> str:
            calls.append(args)
            return original_git(*args)

        local_evidence.git = spy
        self.addCleanup(setattr, local_evidence, "git", original_git)
        return calls

    def test_prefetch_answers_what_rev_parse_answers(self) -> None:
        names = [self.head, self.base, f"{self.head}^{{tree}}", "HEAD", "main"]
        resolved = local_evidence.prefetch_revisions(*names, f"{NOTES_PREFIX}/macos-latest")
        for name in names:
            self.assertEqual(self.git("rev-parse", "--verify", name), resolved[name], name)
        self.assertIsNone(resolved[f"{NOTES_PREFIX}/macos-latest"])

    def test_a_present_notes_ref_resolves(self) -> None:
        self.add_note("macos-latest", "{}")
        ref = f"{NOTES_PREFIX}/macos-latest"
        self.assertEqual(
            self.git("rev-parse", "--verify", ref), local_evidence.prefetch_revisions(ref)[ref]
        )

    def test_a_prefetched_object_id_and_its_tree_need_no_further_git(self) -> None:
        local_evidence.prefetch_revisions(self.head, f"{self.head}^{{tree}}", "HEAD")
        calls = self.spy()
        self.assertEqual(self.head, local_evidence.revision(self.head))
        self.assertEqual(
            self.git("rev-parse", f"{self.head}^{{tree}}"),
            local_evidence.revision(f"{self.head}^{{tree}}"),
        )
        self.assertEqual([], calls)
        # A ref can move, so its answer is never remembered.
        self.assertEqual(self.head, local_evidence.revision("HEAD"))
        self.assertEqual([("rev-parse", "--verify", "HEAD")], calls)

    def test_an_object_id_git_has_not_got_is_left_to_rev_parse(self) -> None:
        missing = "1" * 40
        self.assertIsNone(local_evidence.prefetch_revisions(missing)[missing])
        calls = self.spy()
        # `rev-parse --verify` accepts a well-formed ID it does not hold.
        self.assertEqual(missing, local_evidence.revision(missing))
        self.assertEqual([("rev-parse", "--verify", missing)], calls)
        with self.assertRaises(subprocess.CalledProcessError):
            local_evidence.revision(f"{missing}^{{tree}}")

    def test_only_existing_notes_refs_are_listed(self) -> None:
        self.add_note("macos-latest", "{}")
        calls = self.spy()
        plan = {"cells": [], "packages": [], "builds": []}
        local_evidence._resolve(plan, self.base, self.head, None)
        listed = [call for call in calls if call[:1] == ("notes",)]
        self.assertEqual([("notes", "--ref", f"{NOTES_PREFIX}/macos-latest", "list")], listed)

    def test_a_bootstrap_lists_only_existing_notes_refs(self) -> None:
        self.add_note("ubuntu-latest", "{}")
        calls = self.spy()
        commits = local_evidence.candidate_commits(
            local_evidence.ZERO_REVISION,
            self.head,
            absent=frozenset(local_evidence.ENVIRONMENTS) - {"ubuntu-latest"},
        )
        self.assertEqual([self.head], commits)
        listed = [call for call in calls if call[:1] == ("notes",)]
        self.assertEqual([("notes", "--ref", f"{NOTES_PREFIX}/ubuntu-latest", "list")], listed)

    def per_path_identity(self, paths: list[str]) -> str:
        entries: set[str] = set()
        for path in paths:
            listing = self.git("ls-tree", "-r", "--full-tree", self.head, "--", path)
            entries.update(line for line in listing.splitlines() if line.strip())
        return schema.identity("\n".join(sorted(entries)))

    def test_a_batched_identity_is_the_union_of_per_path_listings(self) -> None:
        for path in ("a/x", "a/nested/y", "b/z", "c", "alphabet/w"):
            (self.root / path).parent.mkdir(parents=True, exist_ok=True)
            (self.root / path).write_text(f"{path}\n", encoding="utf-8")
        self.git("add", "-A")
        self.git("commit", "-q", "-m", "inputs")
        self.head = self.git("rev-parse", "HEAD")
        paths = ["a", "b/z", "missing", "c", "alpha", "file"]
        original_batch = local_evidence.LS_TREE_BATCH
        self.addCleanup(setattr, local_evidence, "LS_TREE_BATCH", original_batch)
        for batch in (1, 2, original_batch):
            local_evidence.LS_TREE_BATCH = batch
            self.assertEqual(
                self.per_path_identity(paths),
                local_evidence.gate_input_identity(paths, self.head),
                batch,
            )

    def test_a_refused_batch_is_listed_path_by_path(self) -> None:
        original = local_evidence.git_optional

        def refuse_batches(*args: str) -> str | None:
            if args[0] == "ls-tree" and len(args) > args.index("--") + 2:
                return None
            return original(*args)

        local_evidence.git_optional = refuse_batches
        self.addCleanup(setattr, local_evidence, "git_optional", original)
        self.assertEqual(
            self.per_path_identity(["file", "absent"]),
            local_evidence.gate_input_identity(["file", "absent"], self.head),
        )


if __name__ == "__main__":
    unittest.main()
