#!/usr/bin/env python3
"""Contract tests for the resolved plan and the validation receipt."""

from __future__ import annotations

import json
import re
import sys
import unittest
from copy import deepcopy
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parent))

import pending_contracts  # noqa: E402
import schema  # noqa: E402
from pending_contracts import ContractLanded, pending  # noqa: E402


SHA_A = "a" * 40
SHA_B = "b" * 40
SHA_T = "c" * 40


def plan(**overrides: object) -> dict:
    document = {
        "schema_version": schema.RESOLVED_PLAN_SCHEMA_VERSION,
        "base": SHA_A,
        "head": SHA_B,
        "change_class": "package",
        "change_inventory": change_inventory(),
        "full_scope": False,
        "full_scope_gates": [],
        "areas": [
            {
                "area": "claudine",
                "selection_reason": "source change under claudine/",
                "packages": ["claudine"],
                "execution_path": "rows",
            }
        ],
        "packages": [package()],
        "source_packages": ["claudine"],
        "reverse_dependencies": ["claudine-cli"],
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
        "cells": [cell()],
        "builds": None,
        "accepted_evidence": [],
        "skip_policy": skip_policy(),
        "policy_gaps": [],
        "prohibited_cells": [],
        "job_estimate": 3,
        "preflight_os": ["ubuntu-latest"],
        "preflight_reason": "package-local change",
        "flags": {},
        "reductions": [],
    }
    if overrides.get("schema_version", document["schema_version"]) not in schema.REFINED_PLAN_SCHEMA_VERSIONS:
        for name in schema.REFINED_PLAN_FIELDS:
            document.pop(name, None)
    document.update(overrides)
    if document.get("builds") is None:
        document["builds"] = builds_for(document["cells"])
    return document


def change_inventory(**overrides: object) -> dict:
    document = {
        "diff_available": True,
        "paths": {
            "configuration": [],
            "documentation": [],
            "source": ["claudine/lib/src/lib.rs"],
            "other": [],
        },
        "counts": {
            "configuration": 0,
            "documentation": 0,
            "source": 1,
            "other": 0,
            "total": 1,
        },
        "deleted": [],
    }
    document.update(overrides)
    return document


def package(**overrides: object) -> dict:
    record = {
        "package": "claudine",
        "area": "claudine",
        "selection_reason": "source change in claudine/lib/src/lib.rs",
        "gates": ["lint", "check", "L1"],
        "targets": ["lib", "test"],
        "tiers": ["L1"],
        "test_args": "",
        "check_args": "-p claudine",
        "l2_backends": [],
        "runner_tools": [],
        "archive_includes": [],
        "sidecars": [],
        "companion_suites": [],
        "l1_include_slow": False,
        "native": {},
    }
    record.update(overrides)
    return record


def cell(**overrides: object) -> dict:
    record = {
        "package": "claudine",
        "area": "claudine",
        "environment": "ubuntu-latest",
        "gate": "L1",
        "execution": "execute",
        "origin": "ci",
        "state": "pending",
        "reusable": True,
        "target_kinds": ["lib", "test"],
        "compile_coverage_from": "L1",
        "selection_reason": "source package on a required environment",
    }
    record.update(overrides)
    # A build reference belongs to an executing test tier and nowhere else, so
    # the fixture adds one on exactly the shape that must carry it. A case that
    # wants the *absence* asserted passes `build=None` and pops it.
    if (
        "build" not in overrides
        and record["execution"] == "execute"
        and record["gate"] in schema.BUILD_GATES
    ):
        record["build"] = BUILD_KEY
    if record.get("build") is None:
        record.pop("build", None)
    # The nextest profile follows the same rule as the build reference, so the
    # fixture derives it the same way rather than leaving every caller to
    # remember which shape carries one.
    if (
        "profile" not in overrides
        and record["execution"] == "execute"
        and record["gate"] in schema.BUILD_GATES
    ):
        record["profile"] = schema.CI_PROFILE
    if record.get("profile") is None:
        record.pop("profile", None)
    return record


#: One key for the whole module. A case that needs two distinct builds spells
#: the second out rather than deriving it, so a fixture cannot accidentally
#: satisfy a uniqueness rule it meant to break.
BUILD_KEY = "0123456789abcdef"


def build_identity(**overrides: object) -> dict:
    record = {
        "source_commit": SHA_B,
        "lockfile": "fedcba9876543210",
        "rust": "1.97.1",
        "nextest": "latest",
        "host": "x86_64-unknown-linux-gnu",
        "target": "x86_64-unknown-linux-gnu",
        "profile": "test",
        "rustflags": "",
        "cargo_config": [],
        "linker": "cc",
        "archive_format": "tar.zst",
        "package": "claudine",
        "target_kinds": ["lib", "test"],
        "features": "",
        "native": [],
        "archive_includes": [],
        "sidecars": [],
    }
    record.update(overrides)
    return record


def build(**overrides: object) -> dict:
    key = str(overrides.get("key", BUILD_KEY))
    package = str(overrides.get("package", "claudine"))
    producer = str(overrides.get("producer", "ubuntu-latest"))
    record = {
        "key": key,
        "package": package,
        "producer": producer,
        "artifact": f"build-{package}-{producer}-{key}",
        "compatible_environments": ["ubuntu-latest", "wsl2-ubuntu"],
        "compatibility_reason": "x86_64-unknown-linux-gnu archive produced on ubuntu-latest",
        "consumers": [{"environment": "ubuntu-latest", "gate": "L1"}],
        "identity": build_identity(package=package),
    }
    record.update(overrides)
    return record


def builds_for(cells: list[dict]) -> list[dict]:
    """The build records the given cells demand, one per referenced key.

    Derived rather than written out so a fixture that changes a cell's
    execution cannot leave behind a record claiming a consumer that no longer
    exists — which is a different defect from the one most cases are testing.
    """
    demand: dict[str, list[dict]] = {}
    owner: dict[str, dict] = {}
    for entry in cells:
        key = entry.get("build")
        if key is None:
            continue
        demand.setdefault(key, []).append(
            {"environment": entry["environment"], "gate": entry["gate"]}
        )
        owner.setdefault(key, entry)
    records = []
    for key, consumers in sorted(demand.items()):
        consumers.sort(key=lambda item: (item["environment"], item["gate"]))
        records.append(
            build(
                key=key,
                package=owner[key]["package"],
                consumers=consumers,
                compatible_environments=sorted(
                    {entry["environment"] for entry in consumers} | {"ubuntu-latest"}
                ),
            )
        )
    return records


def receipt(**overrides: object) -> dict:
    document = {
        "schema_version": schema.RECEIPT_SCHEMA_VERSION,
        "environment": "macos-latest",
        "base": SHA_A,
        "head": SHA_B,
        "tree": SHA_T,
        "scope_identity": "0123456789abcdef",
        "completion": "complete",
        "host": {
            "os": "MacOS",
            "kernel": "Darwin 27.0.0",
            "report_dir": "~/.rusty-biscuit/ci-evidence/bbbbbbbbb",
        },
        "cells": [receipt_cell()],
    }
    document.update(overrides)
    return document


def receipt_cell(**overrides: object) -> dict:
    record = {
        "package": "claudine",
        "gate": "L1",
        "outcome": "pass",
        "exit_code": 0,
        "completion": "complete",
        "counts": {"total": 10, "passed": 9, "failed": 0, "skipped": 1, "errored": 0},
        "duration_s": 35,
        "gate_input_identity": "deadbeefcafe",
        "backends": [],
        "report": "claudine-L1.xml",
    }
    record.update(overrides)
    return record


class ContractArtifactTests(unittest.TestCase):
    """The shipped `.github/ci/schemas/contract.json` is the cross-language copy."""

    def test_shipped_contract_matches_this_module(self):
        shipped = json.loads(schema.CONTRACT_PATH.read_text(encoding="utf-8"))
        self.assertEqual(
            shipped,
            schema.contract(),
            "contract.json has drifted; regenerate with "
            "`python3 scripts/ci/schema.py`",
        )

    def test_shipped_contract_is_byte_stable(self):
        expected = json.dumps(schema.contract(), indent=2) + "\n"
        self.assertEqual(schema.CONTRACT_PATH.read_text(encoding="utf-8"), expected)

    # -----------------------------------------------------------------------
    # R9: `RESOLVED_PLAN_SCHEMA_VERSION` moves when the plan's required field
    # set does. It reached 4 because build records and the change inventory
    # each claimed 3 on separate branches, so the merged shape needed a version
    # of its own, 5 when the archive-path guard's scan scope joined them, and
    # 10 (with the reporting generation's 11) when that scope left again.
    # `RECEIPT_SCHEMA_VERSION`, `LEGACY_RECEIPT_SCHEMA_VERSION`, and
    # `SCOPE_RECEIPT_SCHEMA_VERSION` do NOT move; the scope receipt's embedded
    # `plan_schema_version` check is what produces the one intended miss.
    # -----------------------------------------------------------------------

    def test_the_plan_schema_carries_the_inventory_and_builds(self):
        for field in ("builds", "change_inventory"):
            self.assertIs(
                True,
                schema.RESOLVED_PLAN_FIELDS.get(field),
                f"{field} is a REQUIRED plan field, not an optional sibling",
            )
        shipped = json.loads(schema.CONTRACT_PATH.read_text(encoding="utf-8"))
        self.assertEqual(
            schema.RESOLVED_PLAN_SCHEMA_VERSION,
            shipped["resolved_plan"]["schema_version"],
        )
        self.assertIn("change_inventory", shipped["resolved_plan"]["document"])

    def test_the_guard_scope_is_only_a_historical_field(self):
        # The guard always scans the full tree, so no current generation
        # carries a scope; only a stored plan of a retired generation does.
        shipped = json.loads(schema.CONTRACT_PATH.read_text(encoding="utf-8"))["resolved_plan"]
        for current in ("document", "reporting_document"):
            self.assertNotIn("archive_guard", shipped[current])
        self.assertEqual({"archive_guard": True}, shipped["historical_document"])
        self.assertEqual([7, 8, 9], shipped["historical_schema_versions"])
        self.assertEqual([10, 11, 12, 13, 14, 15], shipped["readable_schema_versions"])
        vocabulary = json.loads(schema.CONTRACT_PATH.read_text(encoding="utf-8"))["vocabulary"]
        self.assertNotIn("archive_guard_modes", vocabulary)

    def test_a_plan_without_the_inventory_is_rejected(self):
        document = plan()
        document.pop("change_inventory", None)
        problems = schema.validate_resolved_plan(document)
        if not problems:
            raise AssertionError(
                "a plan without a change inventory must be rejected; "
                "validate_resolved_plan reported nothing"
            )
        self.assertTrue(
            any("change_inventory" in problem for problem in problems),
            f"the rejection must name the missing field: {problems}",
        )

    def test_the_other_schema_counters_do_not_move(self):
        # NOT pending (R9): pinned so the inventory bump cannot drag a receipt
        # version with it and invalidate evidence this fix never touched.
        self.assertEqual(2, schema.RECEIPT_SCHEMA_VERSION)
        self.assertEqual(1, schema.LEGACY_RECEIPT_SCHEMA_VERSION)
        self.assertEqual(1, schema.SCOPE_RECEIPT_SCHEMA_VERSION)

    def test_the_producer_documents_are_on_their_own_version_lines(self):
        # The manifest and the record version independently of the plan: a
        # producer's proof shape is not a reason to invalidate a resolved plan,
        # and the reverse is what version 5 already established.
        self.assertEqual(2, schema.EXPECTED_MANIFEST_SCHEMA_VERSION)
        self.assertEqual(1, schema.COMPLETION_RECORD_SCHEMA_VERSION)
        shipped = json.loads(schema.CONTRACT_PATH.read_text(encoding="utf-8"))
        self.assertEqual(
            schema.EXPECTED_MANIFEST_SCHEMA_VERSION,
            shipped["expected_manifest"]["schema_version"],
        )
        self.assertEqual(
            schema.COMPLETION_RECORD_SCHEMA_VERSION,
            shipped["completion_record"]["schema_version"],
        )
        self.assertEqual(
            list(schema.COMPLETION_REJECTIONS),
            shipped["completion_record"]["rejections"],
        )

    def test_completion_rejections_are_their_own_vocabulary(self):
        # A producer refusal says "this job did not prove its cell". Sharing a
        # spelling with a receipt rejection or a build rejection would let a
        # summary report one as the other.
        codes = set(schema.COMPLETION_REJECTIONS)
        self.assertEqual(codes & set(schema.REJECTIONS), set())
        self.assertEqual(codes & set(schema.SCOPE_REJECTIONS), set())
        self.assertEqual(codes & set(schema.BUILD_REJECTIONS), set())
        self.assertTrue(all(code.startswith("completion-") for code in codes))

    def test_vocabularies_are_disjoint_where_they_must_be(self):
        # A cell state and an execution are separate axes; overlapping spellings
        # would let a reader confuse "what will happen" with "what is true now".
        self.assertEqual(set(schema.CELL_STATES) & set(schema.EXECUTIONS), set())

    def test_scope_rejections_are_their_own_vocabulary(self):
        # A scope miss refuses a whole document; a cell rejection refuses one
        # outcome. Sharing a spelling would let a summary conflate the two.
        self.assertEqual(set(schema.SCOPE_REJECTIONS) & set(schema.REJECTIONS), set())
        self.assertTrue(all(code.startswith("scope-") for code in schema.SCOPE_REJECTIONS))
        self.assertEqual(
            schema.contract()["scope_receipt"]["rejections"], list(schema.SCOPE_REJECTIONS)
        )

    def test_accepted_gap_state_is_not_a_github_conclusion(self):
        # Design Decision 10: the machine-readable state is never inferred from
        # GitHub's conclusion, so it must not be spelled like one.
        self.assertNotIn(
            schema.ACCEPTED_GAP_STATE.lower(),
            {"cancelled", "neutral", "skipped", "success", "failure"},
        )


SCHEMA_README_PATH = schema.ROOT / ".github" / "ci" / "schemas" / "README.md"


def schema_readme_prose() -> str:
    """The schema README as one line, with blockquote markers and wrapping removed."""
    lines = [
        re.sub(r"^\s*>\s?", "", line)
        for line in SCHEMA_README_PATH.read_text(encoding="utf-8").splitlines()
    ]
    return re.sub(r"\s+", " ", " ".join(lines))


class CanonicalSelectionContractTests(unittest.TestCase):
    """`CANONICAL_SELECTION` is the gate-to-marker binding `completion.py`
    checks a listing's filter against, and the contract document carries it."""

    def test_the_selection_contract_partitions_the_marker_vocabulary(self):
        contract = schema.CANONICAL_SELECTION
        selected = list(contract["selects"].values())
        excluded = contract["excludes"]["must"] + contract["excludes"]["may"]
        # Every positive tier's marker is one L1 must take out, and the two
        # L1-internal markers are the only ones no positive tier owns.
        self.assertEqual(sorted(selected), sorted(contract["excludes"]["must"]))
        self.assertEqual(sorted(schema.TIER_MARKERS), sorted(excluded))
        self.assertEqual(len(set(excluded)), len(excluded), "a marker binds once")

    def test_every_plan_test_gate_has_a_canonical_selection(self):
        contract = schema.CANONICAL_SELECTION
        for gate in schema.BUILD_GATES:
            with self.subTest(gate):
                self.assertTrue(
                    gate in contract["selects"] or gate in contract["excludes"]["tiers"],
                    f"an executing {gate} cell's listing could not be checked",
                )

    def test_the_contract_document_publishes_the_selection_contract(self):
        self.assertEqual(
            schema.CANONICAL_SELECTION,
            schema.contract()["vocabulary"]["canonical_selection"],
        )


class SchemaReadmeVersionTests(unittest.TestCase):
    """The schema README states this module's version counters in prose.

    Prose does not check itself: the README went on claiming a baseline
    generation the rollup had already moved past. Every version number it
    states about a document defined here is asserted against the constant
    that defines it. The result and baseline counters belong to
    `scripts/ci-rollup.rs` and are covered by `scripts/ci-rollup-tests.rs`.
    """

    def version_in_table(self, document: str) -> int:
        match = re.search(
            # A retired format keeps its last version, annotated: `1 (retired)`.
            rf"^\|\s*{re.escape(document)}\s*\|\s*(\d+)(?:\s*\(retired\))?\s*\|",
            SCHEMA_README_PATH.read_text(encoding="utf-8"),
            re.MULTILINE,
        )
        if match is None:
            raise AssertionError(
                f"the schema README's table states no version for {document!r}; "
                "a reworded row has to be taught to this contract, not ignored"
            )
        return int(match.group(1))

    def test_the_table_states_this_modules_versions(self):
        self.assertEqual(
            schema.RESOLVED_PLAN_SCHEMA_VERSION, self.version_in_table("Resolved plan")
        )
        self.assertEqual(
            schema.RECEIPT_SCHEMA_VERSION, self.version_in_table("Validation receipt")
        )
        self.assertEqual(
            schema.COLLECTION_SCHEMA_VERSION,
            self.version_in_table("Observation collection"),
        )
        self.assertEqual(
            schema.SCOPE_RECEIPT_SCHEMA_VERSION, self.version_in_table("Scope receipt")
        )
        self.assertEqual(
            schema.EXPECTED_MANIFEST_SCHEMA_VERSION,
            self.version_in_table("Expected manifest"),
        )
        self.assertEqual(
            schema.COMPLETION_RECORD_SCHEMA_VERSION,
            self.version_in_table("Completion record"),
        )

    def test_the_prose_version_inventory_states_this_modules_versions(self):
        match = re.search(
            r"versioned independently of the plan's (\d+), the receipt's (\d+)",
            schema_readme_prose(),
        )
        if match is None:
            raise AssertionError(
                "the schema README no longer states the plan and receipt versions "
                "alongside the rollup's own; a reworded inventory has to be taught "
                "to this contract, not ignored"
            )
        self.assertEqual(schema.RESOLVED_PLAN_SCHEMA_VERSION, int(match.group(1)))
        self.assertEqual(schema.RECEIPT_SCHEMA_VERSION, int(match.group(2)))

    def test_the_prose_restates_the_receipt_version_correctly(self):
        prose = schema_readme_prose()
        for pattern in (r"Both receipt producers.*?write version (\d+)",):
            match = re.search(pattern, prose)
            if match is None:
                raise AssertionError(
                    f"the schema README no longer states {pattern!r}; a reworded "
                    "claim has to be taught to this contract, not ignored"
                )
            self.assertEqual(schema.RECEIPT_SCHEMA_VERSION, int(match.group(1)), pattern)


SCHEMA_CHANGELOG_PATH = schema.ROOT / "docs" / "cicd" / "schema-versions.md"


class SchemaChangelogVersionTests(unittest.TestCase):
    """`docs/cicd/schema-versions.md` states every CI document's current version.

    It is the one changelog for these documents, so its "Current versions"
    table is asserted against the constant that defines each number, including
    the Rust owners, whose constants are read from source rather than trusted.
    """

    @staticmethod
    def rust_constant(relative: str, name: str) -> int:
        text = (schema.ROOT / relative).read_text(encoding="utf-8")
        match = re.search(rf"\bconst {name}: u\d+ = (\d+);", text)
        if match is None:
            raise AssertionError(f"{relative} no longer declares {name}")
        return int(match.group(1))

    def stated(self, document: str) -> int:
        match = re.search(
            rf"^\|\s*\[{re.escape(document)}\]\([^)]*\)[^|]*\|\s*(\d+)",
            SCHEMA_CHANGELOG_PATH.read_text(encoding="utf-8"),
            re.MULTILINE,
        )
        if match is None:
            raise AssertionError(
                f"the schema changelog's table states no version for {document!r}; "
                "a reworded row has to be taught to this contract, not ignored"
            )
        return int(match.group(1))

    def test_the_table_states_every_owners_current_version(self):
        rollup = "scripts/ci-rollup.rs"
        archive = "scripts/ci-build-archive.rs"
        expected = {
            "Resolved plan": schema.RESOLVED_PLAN_SCHEMA_VERSION,
            "Validation receipt": schema.RECEIPT_SCHEMA_VERSION,
            "Observation collection": schema.COLLECTION_SCHEMA_VERSION,
            "Scope receipt": schema.SCOPE_RECEIPT_SCHEMA_VERSION,
            "Expected-test manifest": schema.EXPECTED_MANIFEST_SCHEMA_VERSION,
            "Completion record": schema.COMPLETION_RECORD_SCHEMA_VERSION,
            "Result document": self.rust_constant(rollup, "RESULT_SCHEMA_VERSION"),
            "Skip baseline": self.rust_constant(rollup, "BASELINE_SCHEMA_VERSION"),
            "Environment table": self.rust_constant(rollup, "ENVIRONMENTS_SCHEMA_VERSION"),
            "Build archive documents": self.rust_constant(archive, "MANIFEST_SCHEMA_VERSION"),
            "Build key and compiler-work documents": self.rust_constant(
                "scripts/ci-build.rs", "KEY_SCHEMA_VERSION"
            ),
        }
        for document, version in expected.items():
            with self.subTest(document=document):
                self.assertEqual(version, self.stated(document))

    def test_the_mirrors_it_names_agree_with_their_owners(self):
        # The table names these as mirrors that move together; a mirror that
        # stayed behind is the drift the changelog's rules section describes.
        self.assertEqual(
            schema.RESOLVED_PLAN_SCHEMA_VERSION,
            self.rust_constant("scripts/ci-rollup.rs", "PLAN_SCHEMA_VERSION"),
        )
        self.assertEqual(
            schema.COMPLETION_RECORD_SCHEMA_VERSION,
            self.rust_constant("scripts/ci-rollup.rs", "COMPLETION_RECORD_SCHEMA_VERSION"),
        )
        # `scripts/ci-push/documents.rs` derives its generations from
        # `evidence-client/lib/src/contracts.rs`, so it cannot drift alone.
        for mirror in (
            "scripts/ci-rollup.rs",
            "evidence-client/lib/src/contracts.rs",
        ):
            with self.subTest(mirror=mirror):
                self.assertEqual(
                    schema.REPORTING_PLAN_SCHEMA_VERSION,
                    self.rust_constant(mirror, "REPORTING_PLAN_SCHEMA_VERSION"),
                )

    def test_the_receipt_version_claim_holds(self):
        text = re.sub(r"\s+", " ", SCHEMA_CHANGELOG_PATH.read_text(encoding="utf-8"))
        match = re.search(r"Every plan bump since has left this at (\d+)", text)
        if match is None:
            raise AssertionError(
                "the schema changelog no longer states the receipt version the plan "
                "bumps left alone; a reworded claim has to be taught to this contract"
            )
        self.assertEqual(schema.RECEIPT_SCHEMA_VERSION, int(match.group(1)))


class ChangeInventoryValidationTests(unittest.TestCase):
    """AC10: a malformed inventory is a rejected plan, not a rendered lie.

    Every reader of the plan — the local renderer, `ci-reporting`, a human
    reading the artifact — takes the inventory at face value, so each invariant
    it rests on is refused here rather than discovered downstream.
    """

    def problems(self, **overrides: object) -> list[str]:
        return schema.validate_resolved_plan(
            plan(change_inventory=change_inventory(**overrides))
        )

    def assert_named(self, problems: list[str], fragment: str) -> None:
        self.assertTrue(problems, "the defect was accepted")
        self.assertTrue(
            all(problem.startswith("malformed-receipt:") for problem in problems),
            f"every inventory problem carries a code: {problems}",
        )
        self.assertTrue(
            any(fragment in problem for problem in problems),
            f"no problem named {fragment!r}: {problems}",
        )

    def test_a_no_diff_inventory_validates_with_its_reason(self):
        document = plan(
            change_inventory={"diff_available": False, "reason": "manual full scope"}
        )
        self.assertEqual([], schema.validate_resolved_plan(document))

    def test_a_no_diff_inventory_must_state_why(self):
        document = plan(change_inventory={"diff_available": False})
        self.assert_named(schema.validate_resolved_plan(document), "must state why")

    def test_a_no_diff_inventory_may_not_also_carry_buckets(self):
        document = plan(
            change_inventory={
                "diff_available": False,
                "reason": "manual full scope",
                "paths": {bucket: [] for bucket in schema.CHANGE_BUCKETS},
            }
        )
        self.assert_named(schema.validate_resolved_plan(document), "'paths'")

    def test_a_diff_inventory_may_not_also_carry_an_absence_reason(self):
        self.assert_named(self.problems(reason="both at once"), "absence reason")

    def test_a_diff_inventory_must_carry_its_deletions(self):
        document = plan(change_inventory=change_inventory())
        del document["change_inventory"]["deleted"]
        self.assert_named(schema.validate_resolved_plan(document), "'deleted'")

    def test_a_no_diff_inventory_may_not_carry_deletions(self):
        # Gated exactly like the buckets: a run that consulted no diff learned
        # of no deletion either, and an empty list would claim otherwise.
        document = plan(
            change_inventory={
                "diff_available": False,
                "reason": "manual full scope",
                "deleted": [],
            }
        )
        self.assert_named(schema.validate_resolved_plan(document), "'deleted'")

    def test_an_unsorted_or_windows_spelled_deletion_is_rejected(self):
        self.assert_named(self.problems(deleted=["b.rs", "a.rs"]), "is not sorted")
        self.assert_named(
            self.problems(deleted=["a\\b.rs"]),
            "not a normalized repository-relative path",
        )
        self.assert_named(self.problems(deleted=["a.rs", "a.rs"]), "repeats a path")

    def test_a_deletion_that_leaves_the_checkout_is_rejected(self):
        for spelling in ("/etc/passwd.rs", "C:/windows/a.rs", "../outside.rs"):
            with self.subTest(path=spelling):
                self.assert_named(
                    self.problems(deleted=[spelling]),
                    "not a normalized repository-relative path",
                )

    def test_a_diff_inventory_must_carry_its_buckets(self):
        document = plan(change_inventory={"diff_available": True})
        self.assert_named(schema.validate_resolved_plan(document), "'paths'")

    def test_an_unknown_bucket_is_rejected(self):
        paths = {bucket: [] for bucket in schema.CHANGE_BUCKETS}
        paths["vendored"] = []
        self.assert_named(self.problems(paths=paths), "must name exactly")

    def test_an_unsorted_bucket_is_rejected(self):
        self.assert_named(
            self.problems(
                paths={
                    "configuration": [],
                    "documentation": ["docs/b.md", "docs/a.md"],
                    "source": ["claudine/lib/src/lib.rs"],
                    "other": [],
                },
                counts={
                    "configuration": 0,
                    "documentation": 2,
                    "source": 1,
                    "other": 0,
                    "total": 3,
                },
            ),
            "is not sorted",
        )

    def test_a_windows_spelled_path_is_rejected(self):
        self.assert_named(
            self.problems(
                paths={
                    "configuration": [],
                    "documentation": [],
                    "source": ["claudine\\lib\\src\\lib.rs"],
                    "other": [],
                }
            ),
            "not a normalized repository-relative path",
        )

    def test_a_bucket_path_that_leaves_the_checkout_is_rejected(self):
        for spelling in ("/etc/passwd.rs", "C:/windows/a.rs", "../outside.rs"):
            with self.subTest(path=spelling):
                self.assert_named(
                    self.problems(
                        paths={
                            "configuration": [],
                            "documentation": [],
                            "source": [spelling],
                            "other": [],
                        }
                    ),
                    "not a normalized repository-relative path",
                )

    def test_a_path_in_two_buckets_is_rejected(self):
        self.assert_named(
            self.problems(
                paths={
                    "configuration": [],
                    "documentation": ["README.md"],
                    "source": ["README.md"],
                    "other": [],
                },
                counts={
                    "configuration": 0,
                    "documentation": 1,
                    "source": 1,
                    "other": 0,
                    "total": 2,
                },
            ),
            "more than one bucket",
        )

    def test_a_count_that_disagrees_with_its_bucket_is_rejected(self):
        self.assert_named(
            self.problems(
                counts={
                    "configuration": 0,
                    "documentation": 0,
                    "source": 7,
                    "other": 0,
                    "total": 7,
                }
            ),
            "but the bucket holds 1",
        )

    def test_a_total_that_disagrees_with_the_buckets_is_rejected(self):
        self.assert_named(
            self.problems(
                counts={
                    "configuration": 0,
                    "documentation": 0,
                    "source": 1,
                    "other": 0,
                    "total": 99,
                }
            ),
            "but the buckets hold 1",
        )

    def test_an_unknown_inventory_field_is_rejected(self):
        self.assert_named(self.problems(change_class="documentation"), "unknown field")

    def test_a_non_object_inventory_is_rejected(self):
        self.assert_named(
            schema.validate_resolved_plan(plan(change_inventory=[])), "must be an object"
        )


CONTRACT_A, CONTRACT_B = "c" * 64, "d" * 64


def coverage_anchor(**overrides: object) -> dict:
    document = {
        "environment": "wsl2-ubuntu", "mode": "incremental", "anchor": SHA_A,
        "reason": "certified-ancestor",
        "source": {"kind": "nightly-certified", "run_id": 7, "head": SHA_A},
        "policy_delta": [{"package": "claudine", "gate": "L1"}],
        "inherited_cells": [{"package": "sniff", "gate": "L1"}],
        "reopened_cells": [],
        "required_cells": [
            {"package": "claudine", "gate": "L1", "contract": CONTRACT_A},
            {"package": "sniff", "gate": "L1", "contract": CONTRACT_B},
        ],
    }
    document.update(overrides)
    return document


def used_anchor(**overrides: object) -> dict:
    """A certification's `anchors_used` entry: the plan's anchor less its contracts."""
    return {k: v for k, v in coverage_anchor(**overrides).items() if k != "required_cells"}


def certification(**overrides: object) -> dict:
    document = {
        "schema_version": schema.CERTIFICATION_SCHEMA_VERSION,
        "run_id": 7, "attempt": 1, "workflow_path": ".github/workflows/ci.yml",
        "event": "schedule", "head": SHA_B, "tree": SHA_A,
        "environment": "wsl2-ubuntu",
        "coverage_policy_version": schema.COVERAGE_POLICY_VERSION,
        "environments_digest": "a" * 64, "plan_identity": "b" * 64,
        "anchors_used": [used_anchor()],
        "certified": True,
        "cells": {"executing": 1, "reused": 0, "accepted_gap": 2, "inherited": 1},
        "covered_cells": [
            {"package": "claudine", "gate": "L1", "contract": CONTRACT_A},
            {"package": "sniff", "gate": "L1", "contract": CONTRACT_B},
        ],
        "audits": {"required": 3, "passed": 3},
    }
    document.update(overrides)
    return document


class CoverageAnchorValidationTests(unittest.TestCase):
    """The plan's optional `coverage_anchors`, one edit per cell."""

    def valid(self, *anchors: dict) -> dict:
        return plan(coverage_anchors=list(anchors or [coverage_anchor()]))

    def test_a_plan_with_an_anchor_per_environment_validates(self):
        self.assertEqual([], schema.validate_resolved_plan(self.valid()))
        full = coverage_anchor(
            environment="windows-latest", mode="full", anchor=None, reason="bootstrap-no-run",
            source={"kind": "none", "run_id": None, "head": None},
            policy_delta=[], inherited_cells=[], reopened_cells=[], required_cells=[],
        )
        self.assertEqual([], schema.validate_resolved_plan(self.valid(coverage_anchor(), full)))

    def test_a_reopened_cell_is_a_scheduled_cell_and_never_also_inherited(self):
        # The plan's one cell is claudine/ubuntu-latest/L1.
        reopened = coverage_anchor(
            environment="ubuntu-latest", policy_delta=[],
            reopened_cells=[{"package": "claudine", "gate": "L1"}],
        )
        self.assertEqual([], schema.validate_resolved_plan(self.valid(reopened)))
        unscheduled = coverage_anchor(reopened_cells=[{"package": "claudine", "gate": "L1"}])
        self.assertIn(
            "malformed-receipt: resolved plan coverage_anchors entry 'wsl2-ubuntu' reopens "
            "a cell the plan does not schedule",
            schema.validate_resolved_plan(self.valid(unscheduled)),
        )

    def test_the_field_is_optional_and_never_empty(self):
        self.assertEqual([], schema.validate_resolved_plan(plan()))
        self.assertTrue(schema.validate_resolved_plan(plan(coverage_anchors=[])))
        self.assertTrue(schema.validate_resolved_plan(plan(coverage_anchors=None)))
        self.assertTrue(schema.validate_resolved_plan(plan(coverage_anchors="x")))

    def test_every_field_shape_and_contradiction_is_rejected(self):
        edits = {}
        control = coverage_anchor()
        for field, required in schema.COVERAGE_ANCHOR_FIELDS.items():
            if required:
                edits[f"{field} absent"] = {k: v for k, v in control.items() if k != field}
            edits[f"{field} null"] = {**control, field: None}
            edits[f"{field} wrong type"] = {**control, field: 3}
        edits.update({
            "unknown field": {**control, "extra": 1},
            "unknown reason": {**control, "reason": "because"},
            "reason implies full": {**control, "reason": "bootstrap-no-run"},
            "full with an anchor": {**control, "mode": "full", "reason": "bootstrap-no-run",
                                    "source": {"kind": "none", "run_id": None, "head": None}},
            "anchor not a sha": {**control, "anchor": "abc"},
            "source run id zero": {**control, "source": {"kind": "nightly-certified", "run_id": 0, "head": SHA_A}},
            "source missing head": {**control, "source": {"kind": "nightly-certified", "run_id": 7}},
            "delta cell unknown gate": {**control, "policy_delta": [{"package": "a", "gate": "fuzz"}]},
            "inherited cell extra key": {**control, "inherited_cells": [{"package": "a", "gate": "L1", "x": 1}]},
            "reopened cell unknown gate": {**control, "reopened_cells": [{"package": "a", "gate": "fuzz"}]},
            "reopened cell also inherited": {**control, "reopened_cells": [{"package": "sniff", "gate": "L1"}]},
            "full fallback reopens": {**control, "mode": "full", "anchor": None, "reason": "bootstrap-no-run",
                                      "source": {"kind": "none", "run_id": None, "head": None},
                                      "policy_delta": [], "inherited_cells": [],
                                      "reopened_cells": [{"package": "claudine", "gate": "L1"}]},
            "unknown environment": {**control, "environment": "beos"},
            "required cell without a contract": {**control, "required_cells": [
                {"package": "claudine", "gate": "L1"}, control["required_cells"][1],
            ]},
            "required cell contract not a digest": {**control, "required_cells": [
                {"package": "claudine", "gate": "L1", "contract": "abc"}, control["required_cells"][1],
            ]},
            "required cell wrong element type": {**control, "required_cells": ["claudine/L1"]},
            "required cell repeated": {**control, "required_cells": [
                *control["required_cells"], control["required_cells"][0],
            ]},
            "delta names an unrequired cell": {**control, "required_cells": control["required_cells"][1:]},
            "inherited names an unrequired cell": {**control, "required_cells": control["required_cells"][:1]},
            "reopened names an unrequired cell": {**control, "reopened_cells": [{"package": "zeta", "gate": "L1"}]},
        })
        for label, entry in edits.items():
            with self.subTest(edit=label):
                self.assertTrue(
                    schema.validate_resolved_plan(self.valid(entry)),
                    "a malformed anchor must never validate",
                )

    def test_two_anchors_for_one_environment_are_refused(self):
        self.assertTrue(schema.validate_resolved_plan(self.valid(coverage_anchor(), coverage_anchor())))


DIGEST_A, DIGEST_B = "d" * 64, "e" * 64


def probe_for(*packages: str, environment: str = "wsl2-ubuntu") -> dict:
    """The minimal inherited probe of `packages`' L1 cells, one build each."""
    cells, records, builds = [], [], []
    for index, name in enumerate(packages):
        key = f"{index:016x}"
        cells.append(cell(package=name, area=name, environment=environment, build=key))
        records.append(package(package=name, area=name))
        builds.append(build(key=key, package=name, consumers=[{"environment": environment, "gate": "L1"}]))
    return {"packages": records, "cells": cells, "builds": builds}


class AnchorProbeAndDigestTests(unittest.TestCase):
    """`inherited_probe` and the source digests a coverage anchor row carries.

    The control is the row the current planner writes; the historical row,
    without either, is the second control.
    """

    def row(self, **overrides: object) -> dict:
        source = {"kind": "nightly-certified", "run_id": 7, "head": SHA_A,
                  "certification_sha256": DIGEST_A, "plan_sha256": DIGEST_B}
        return coverage_anchor(source=source, inherited_probe=probe_for("sniff")) | overrides

    @staticmethod
    def problems(row: dict) -> list[str]:
        return schema.validate_resolved_plan(plan(coverage_anchors=[row]))

    def test_the_current_and_the_historical_rows_validate(self):
        self.assertEqual([], self.problems(self.row()))
        historical = coverage_anchor()
        self.assertNotIn("inherited_probe", historical)
        self.assertEqual([], self.problems(historical))
        unbound = self.row(source={**self.row()["source"], "certification_sha256": None, "plan_sha256": None})
        self.assertEqual([], self.problems(unbound), "a plan records null when its input had no digests")
        full = coverage_anchor(
            environment="windows-latest", mode="full", anchor=None, reason="bootstrap-no-run",
            source={"kind": "none", "run_id": None, "head": None,
                    "certification_sha256": None, "plan_sha256": None},
            policy_delta=[], inherited_cells=[], reopened_cells=[], required_cells=[],
            inherited_probe={"packages": [], "cells": [], "builds": []},
        )
        self.assertEqual([], self.problems(full), "an empty probe is a real empty")

    def test_every_probe_shape_and_contradiction_is_refused(self):
        control = self.row()
        probe = control["inherited_probe"]
        two = probe_for("sniff", "claudine")
        edits = {
            "probe unknown field": {**probe, "extra": []},
            "probe cell from another environment": probe_for("sniff", environment="windows-latest"),
            "probe misses an inherited cell": {"packages": [], "cells": [], "builds": []},
            "probe holds a cell the row does not inherit": two,
            "probe repeats a cell": {**probe, "cells": probe["cells"] * 2},
            "probe cell unknown gate": {**probe, "cells": [{**probe["cells"][0], "gate": "fuzz"}]},
            "probe cell unknown field": {**probe, "cells": [{**probe["cells"][0], "extra": 1}]},
            "probe package unreferenced": {**probe, "packages": probe["packages"] + [package()]},
            "probe package missing": {**probe, "packages": []},
            "probe build unreferenced": {**probe, "builds": probe["builds"] + [two["builds"][1]]},
            "probe build missing": {**probe, "builds": []},
            "probe build without a key": {**probe, "builds": [{**probe["builds"][0], "key": 3}]},
        }
        for name in schema.INHERITED_PROBE_FIELDS:
            edits[f"probe {name} absent"] = {k: v for k, v in probe.items() if k != name}
            edits[f"probe {name} null"] = {**probe, name: None}
            edits[f"probe {name} wrong type"] = {**probe, name: {}}
            edits[f"probe {name} one bad element"] = {**probe, name: [*probe[name], 5]}
            edits[f"probe {name} all bad elements"] = {**probe, name: [5, "x"]}
        for label, value in edits.items():
            with self.subTest(edit=label):
                problems = self.problems({**control, "inherited_probe": value})
                self.assertTrue(problems, "a malformed probe must never validate")
                self.assertTrue(
                    any("inherited_probe" in problem for problem in problems),
                    f"the problem is located at the probe: {problems}",
                )

    def test_every_source_digest_shape_is_refused(self):
        control = self.row()
        source = control["source"]
        none = {"kind": "none", "run_id": None, "head": None}
        full = dict(mode="full", anchor=None, reason="bootstrap-no-run", policy_delta=[],
                    inherited_cells=[], inherited_probe={"packages": [], "cells": [], "builds": []})
        edits = {
            "certification digest not hex": {**source, "certification_sha256": "g" * 64},
            "plan digest uppercase": {**source, "plan_sha256": "D" * 64},
            "plan digest short": {**source, "plan_sha256": "d" * 40},
            "certification digest wrong type": {**source, "certification_sha256": 5},
            "one digest without the other": {k: v for k, v in source.items() if k != "plan_sha256"},
            "one digest null": {**source, "plan_sha256": None},
            "a legacy source carries a digest": {**source, "kind": "nightly-legacy"},
        }
        for label, value in edits.items():
            with self.subTest(edit=label):
                row = {**control, "source": value}
                if value.get("kind") == "nightly-legacy":
                    row["reason"] = "legacy-wsl2-ancestor"
                self.assertTrue(
                    any("source" in problem for problem in self.problems(row)), label,
                )
        with self.subTest(edit="a 'none' source carries a digest"):
            row = coverage_anchor(**full, source={**none, "certification_sha256": DIGEST_A,
                                                  "plan_sha256": None})
            self.assertIn(
                "malformed-receipt: resolved plan coverage_anchors entry source certification_sha256 "
                f"must be null for a 'none' source, not {DIGEST_A!r}",
                self.problems(row),
            )
        with self.subTest(edit="control: a 'none' source with null digests"):
            row = coverage_anchor(**full, source={**none, "certification_sha256": None, "plan_sha256": None})
            self.assertEqual([], self.problems(row))

    def anchor_input(self, source: dict) -> dict:
        entry = {key: value for key, value in self.row(source=source).items()
                 if key in schema.ANCHOR_INPUT_ENTRY_FIELDS}
        entry["covered_cells"] = coverage_anchor()["required_cells"]
        return {"schema_version": 1, "anchors": [entry]}

    def test_an_anchor_input_carries_real_digests_or_none(self):
        bound = self.row()["source"]
        self.assertEqual([], schema.validate_anchor_input(self.anchor_input(bound)))
        historical = {"kind": "nightly-certified", "run_id": 7, "head": SHA_A}
        self.assertEqual([], schema.validate_anchor_input(self.anchor_input(historical)))
        for label, source in {
            "null on a certified source": {**bound, "certification_sha256": None, "plan_sha256": None},
            "not hex": {**bound, "certification_sha256": "x"},
            "half present": {**historical, "plan_sha256": DIGEST_B},
        }.items():
            with self.subTest(edit=label):
                problems = schema.validate_anchor_input(self.anchor_input(source))
                self.assertTrue(any("anchor input entry source" in p for p in problems), problems)
        probe = self.anchor_input(bound)
        probe["anchors"][0]["inherited_probe"] = probe_for("sniff")
        self.assertIn(
            "malformed-receipt: anchor input entry has unknown field 'inherited_probe'",
            schema.validate_anchor_input(probe),
        )

    def test_a_certification_anchor_is_the_v1_projection(self):
        projected = schema.certification_anchor(self.row())
        self.assertEqual(used_anchor(), projected)
        self.assertEqual([], schema.validate_certification(certification(anchors_used=[projected])))
        for label, entry in {
            "inherited_probe": {**used_anchor(), "inherited_probe": probe_for("sniff")},
            "source digests": {**used_anchor(), "source": self.row()["source"]},
        }.items():
            with self.subTest(carries=label):
                self.assertTrue(schema.validate_certification(certification(anchors_used=[entry])))


class CertificationValidationTests(unittest.TestCase):
    def test_the_control_validates_and_names_a_stable_artifact(self):
        self.assertEqual([], schema.validate_certification(certification()))
        name = schema.certification_name("wsl2-ubuntu", SHA_B, "a" * 64)
        self.assertEqual(
            f"ci-coverage-v{schema.CERTIFICATION_SCHEMA_VERSION}-wsl2-ubuntu-{SHA_B}-{'a' * 16}", name
        )
        with self.assertRaises(ValueError):
            schema.certification_name("beos", SHA_B, "a" * 64)
        with self.assertRaises(ValueError):
            schema.certification_name("wsl2-ubuntu", "abc", "a" * 64)

    def test_the_digest_follows_the_scheduling_events_alone(self):
        before = {"name": "windows-latest", "events": ["pull_request", "push"], "runner": "x"}
        after = {"name": "windows-latest", "events": ["schedule", "workflow_dispatch"], "runner": "y"}
        self.assertNotEqual(schema.policy_digest(before), schema.policy_digest(after))
        self.assertEqual(
            schema.policy_digest(after),
            schema.policy_digest({**after, "runner": "z", "capabilities": {}}),
        )
        self.assertEqual(
            schema.policy_digest({"name": "a", "events": ["push", "schedule"]}),
            schema.policy_digest({"name": "a", "events": ["schedule", "push"]}),
        )

    def test_version_is_read_before_the_fields(self):
        for version in (schema.CERTIFICATION_SCHEMA_VERSION + 1, True, 1.0, None, "1"):
            with self.subTest(version=version):
                problems = schema.validate_certification({"schema_version": version})
                self.assertEqual(1, len(problems))
                self.assertTrue(problems[0].startswith("unknown-schema-version:"))

    def test_component_entries_are_admitted_only_from_version_2(self):
        components = {"maintenance": "a" * 64, "ordinary": "b" * 64}
        entry = {"package": "p", "gate": "L1", "contract": schema.component_contract(components), "components": components}
        for version, expected in ((schema.CERTIFICATION_SCHEMA_VERSION, []), (1, None)):
            with self.subTest(version=version):
                document = certification()
                document.update(schema_version=version, covered_cells=[entry])
                document["cells"] = {**document["cells"], "executing": 1, "reused": 0, "inherited": 0}
                problems = schema.validate_certification(document)
                if expected is None:
                    self.assertTrue(any("covered_cells entries are exactly" in p for p in problems), problems)
                else:
                    self.assertEqual(expected, problems)
        for edit, message in (
            ({"components": None}, "must be an object"),
            ({"components": {}}, "must name at least one component"),
            ({"components": {"cargo": "a" * 64}}, "names unknown component 'cargo'"),
            ({"components": {"ordinary": "A" * 64}}, "ordinary must be 64 lowercase hex digits"),
            ({"contract": "c" * 64}, "contract is not the digest of its components"),
        ):
            with self.subTest(edit=edit):
                problems = schema._contract_cells("cells", [{**entry, **edit}])
                self.assertEqual(1, len(problems), problems)
                self.assertIn(message, problems[0])

    def test_every_field_and_shape_edit_is_rejected(self):
        control = certification()
        edits = {}
        for field in schema.CERTIFICATION_FIELDS:
            if field == "schema_version":
                continue
            edits[f"{field} absent"] = {k: v for k, v in control.items() if k != field}
            edits[f"{field} null"] = {**control, field: None}
            edits[f"{field} wrong type"] = {**control, field: 3.5}
        edits.update({
            "unknown field": {**control, "extra": 1},
            "run id zero": {**control, "run_id": 0},
            "run id bool": {**control, "run_id": True},
            "event unknown": {**control, "event": "cron"},
            "anchors empty": {**control, "anchors_used": []},
            "anchors one wrong": {**control, "anchors_used": [used_anchor(), 5]},
            "anchor carries its contracts": {**control, "anchors_used": [coverage_anchor()]},
            "certified but audit short": {**control, "audits": {"required": 3, "passed": 2}},
            "covered disagrees with counts": {**control, "covered_cells": []},
            "covered repeats a cell": {**control, "covered_cells": [
                {"package": "a", "gate": "L1", "contract": CONTRACT_A},
                {"package": "a", "gate": "L1", "contract": CONTRACT_A},
            ], "cells": {"executing": 2, "reused": 0, "accepted_gap": 0, "inherited": 0}},
            "covered cell wrong gate": {**control, "covered_cells": [
                {"package": "a", "gate": "fuzz", "contract": CONTRACT_A},
                {"package": "b", "gate": "L1", "contract": CONTRACT_B},
            ]},
            "covered cell without a contract": {**control, "covered_cells": [
                {"package": "a", "gate": "L1"}, {"package": "b", "gate": "L1", "contract": CONTRACT_B},
            ]},
            "covered cell contract null": {**control, "covered_cells": [
                {"package": "a", "gate": "L1", "contract": None},
                {"package": "b", "gate": "L1", "contract": CONTRACT_B},
            ]},
            "covered cell contract short": {**control, "covered_cells": [
                {"package": "a", "gate": "L1", "contract": "c" * 16},
                {"package": "b", "gate": "L1", "contract": CONTRACT_B},
            ]},
            "count negative": {**control, "cells": {**control["cells"], "executing": -1}},
            "count bool": {**control, "cells": {**control["cells"], "executing": True}},
            "digest not hex": {**control, "environments_digest": "xyz"},
            "audit counts negative": {**control, "audits": {"required": -1, "passed": -1}},
        })
        for label, document in edits.items():
            with self.subTest(edit=label):
                self.assertTrue(schema.validate_certification(document))

    def test_an_honestly_uncertified_document_is_still_well_formed(self):
        document = certification(certified=False, audits={"required": 3, "passed": 1})
        self.assertEqual([], schema.validate_certification(document))

    def test_empty_covered_cells_are_a_real_empty_only_with_zero_counts(self):
        document = certification(
            covered_cells=[], cells={"executing": 0, "reused": 0, "accepted_gap": 4, "inherited": 0},
        )
        self.assertEqual([], schema.validate_certification(document))


class ResolvedPlanValidationTests(unittest.TestCase):
    def test_a_well_formed_plan_validates(self):
        self.assertEqual(schema.validate_resolved_plan(plan()), [])

    def test_round_trip_is_byte_identical(self):
        once = schema.canonical(plan())
        twice = schema.canonical(json.loads(once))
        thrice = schema.canonical(json.loads(twice))
        self.assertEqual(once, twice)
        self.assertEqual(twice, thrice)
        self.assertEqual(schema.validate_resolved_plan(json.loads(thrice)), [])

    def test_a_future_schema_version_is_rejected_by_code(self):
        problems = schema.validate_resolved_plan(plan(schema_version=99))
        self.assertEqual(len(problems), 1)
        self.assertTrue(problems[0].startswith("unknown-schema-version:"))

    def test_a_stale_version_is_named_even_when_the_shape_also_differs(self):
        # Why the version check precedes the field check. A real version-3
        # document is not just mislabeled — it also lacks a field this reader
        # requires, and reporting the field sends a reader after a corrupt
        # document when the answer is that the tool moved on.
        document = plan(schema_version=3)
        del document["change_inventory"]
        problems = schema.validate_resolved_plan(document)
        self.assertEqual(len(problems), 1)
        self.assertEqual(
            "unknown-schema-version: resolved plan is version 3, this tool writes "
            f"{schema.RESOLVED_PLAN_SCHEMA_VERSION} and reads 10, 11, 12, 13, 14, 15",
            problems[0],
        )

    def test_a_missing_field_names_the_field(self):
        document = plan()
        del document["cells"]
        self.assertIn(
            "malformed-receipt: resolved plan is missing required field 'cells'",
            schema.validate_resolved_plan(document),
        )

    def test_an_unknown_field_is_rejected(self):
        problems = schema.validate_resolved_plan(plan(excluded_environment="macos-latest"))
        self.assertIn(
            "malformed-receipt: resolved plan has unknown field 'excluded_environment'",
            problems,
        )

    def test_an_area_record_that_is_not_an_object_is_refused(self):
        # A bare name where a record belongs is the shape a hand-edited plan
        # drifts into; every field check downstream would read it as a string.
        self.assertIn(
            "malformed-receipt: area record must be an object",
            schema.validate_resolved_plan(plan(areas=["claudine"])),
        )

    def test_a_base_or_head_that_is_not_a_full_object_id_is_refused(self):
        # Both ends are checked, because evidence reuse compares the pair and
        # an abbreviated revision on either side would compare unequal.
        for field in ("base", "head"):
            with self.subTest(field=field):
                self.assertIn(
                    f"malformed-receipt: resolved plan {field} is not a full Git "
                    "object ID: 'abc1234'",
                    schema.validate_resolved_plan(plan(**{field: "abc1234"})),
                )

    def test_source_packages_must_be_a_list_of_strings(self):
        self.assertIn(
            "malformed-receipt: resolved plan source_packages must be a list of strings",
            schema.validate_resolved_plan(plan(source_packages="claudine")),
        )

    def test_an_environment_table_without_named_records_is_refused(self):
        # The table is what the fan-out reads `runs-on` from; a record with no
        # name would schedule a job nothing could attribute to a cell.
        self.assertIn(
            "malformed-receipt: resolved plan environments must be a list of named records",
            schema.validate_resolved_plan(plan(environments=[{"runner": "ubuntu-latest"}])),
        )

    def test_a_negative_job_estimate_is_refused(self):
        self.assertIn(
            "malformed-receipt: resolved plan job_estimate must be a non-negative integer",
            schema.validate_resolved_plan(plan(job_estimate=-1)),
        )

    def test_a_reverse_dependency_that_also_holds_a_package_record_is_refused(self):
        # AC1: naming a dependent is reporting, never selecting.
        self.assertIn(
            "unknown-package: 'claudine' is reported as an unchanged reverse "
            "dependency and must not also hold a package record",
            schema.validate_resolved_plan(plan(reverse_dependencies=["claudine"])),
        )

    def test_a_seam_dependent_that_also_holds_a_package_record_is_refused(self):
        # The seam compiles a dependent inside the changed package's check cell
        # precisely because the plan does not select it on its own.
        document = plan(
            packages=[
                package(
                    dependent_seam={
                        "dependents": ["claudine-cli"],
                        "check_args": "-p claudine-cli",
                        "native": [],
                    }
                ),
                package(package="claudine-cli"),
            ],
            reverse_dependencies=[],
        )
        self.assertIn(
            "unknown-package: 'claudine-cli' is compiled as a dependent of 'claudine' "
            "and must not also hold a package record",
            schema.validate_resolved_plan(document),
        )

    def test_open_work_may_schedule_a_compiled_dependent(self):
        # Open work joins several lists: one changed the dependent, another
        # compiles it.
        document = plan(
            packages=[
                package(
                    dependent_seam={
                        "dependents": ["claudine-cli"],
                        "check_args": "-p claudine-cli",
                        "native": [],
                    }
                ),
                package(package="claudine-cli"),
            ],
            reverse_dependencies=[],
            coverage_anchors=[coverage_anchor(
                environment="ubuntu-latest", reason="open-work",
                source={"kind": "none", "run_id": None, "head": None},
                policy_delta=[], inherited_cells=[], required_cells=[],
            )],
        )
        self.assertEqual([], [p for p in schema.validate_resolved_plan(document)
                              if "compiled as a dependent" in p or "coverage_anchors" in p])

    def test_a_package_naming_an_unselected_area_is_refused(self):
        self.assertIn(
            "unknown-package: package 'claudine' names area 'playa', which the plan "
            "does not select",
            schema.validate_resolved_plan(plan(packages=[package(area="playa")])),
        )

    def test_a_non_boolean_l1_include_slow_is_refused(self):
        # It is projected into the legacy matrix verbatim, so a truthy string
        # would reach the test job as the enabled policy.
        self.assertIn(
            "malformed-receipt: package claudine l1_include_slow must be a boolean",
            schema.validate_resolved_plan(plan(packages=[package(l1_include_slow="yes")])),
        )

    def test_an_exclusion_on_a_package_that_gates_something_is_refused(self):
        document = plan(
            packages=[
                package(
                    exclusion={
                        "class": "unsupported",
                        "owner": "@o",
                        "reason": "no backend",
                        "expiry": "2027-01-31",
                    }
                )
            ]
        )
        self.assertIn(
            "malformed-receipt: package claudine carries an exclusion but gates something",
            schema.validate_resolved_plan(document),
        )

    def test_a_package_gating_nothing_needs_an_exclusion_while_anything_is_scheduled(self):
        self.assertIn(
            "malformed-receipt: package claudine gates nothing without an exclusion",
            schema.validate_resolved_plan(plan(packages=[package(gates=[])], cells=[])),
        )

    def test_a_fully_proven_push_may_select_packages_that_gate_nothing(self):
        # A push whose pull request proved every environment it schedules
        # plans none, so its packages gate nothing and carry no exclusion.
        problems = schema.validate_resolved_plan(
            plan(packages=[package(gates=[])], cells=[], environments=[])
        )
        self.assertFalse([problem for problem in problems if "exclusion" in problem], problems)

    def test_an_unimplemented_marker_must_be_well_formed(self):
        good = {"reason": "not built yet", "tests_found": False}
        self.assertEqual(
            [],
            [p for p in schema.validate_resolved_plan(
                plan(packages=[package(tiers=[], unimplemented=good)])
            ) if "unimplemented" in p],
        )
        for marker, fragment in (
            ("yes", "must be {reason, tests_found}"),
            ({"reason": "x"}, "must be {reason, tests_found}"),
            ({"reason": "", "tests_found": False}, "non-empty string"),
            ({"reason": "x", "tests_found": "no"}, "must be a boolean"),
        ):
            with self.subTest(marker=marker):
                problems = schema.validate_resolved_plan(
                    plan(packages=[package(tiers=[], unimplemented=marker)])
                )
                self.assertTrue(any(fragment in p for p in problems), problems)

    def test_a_package_without_tests_cannot_declare_a_test_tier(self):
        problems = schema.validate_resolved_plan(
            plan(packages=[package(unimplemented={"reason": "x", "tests_found": False})])
        )
        self.assertTrue(any("has no tests but declares tiers" in p for p in problems), problems)

    def test_a_dependent_seam_that_is_not_an_object_is_refused(self):
        self.assertIn(
            "malformed-receipt: package claudine dependent_seam must be an object",
            schema.validate_resolved_plan(
                plan(packages=[package(dependent_seam="claudine-cli")])
            ),
        )

    def test_a_dependent_seam_with_no_dependent_is_refused(self):
        document = plan(
            packages=[
                package(
                    dependent_seam={
                        "dependents": [],
                        "check_args": "-p claudine-cli",
                        "native": [],
                    }
                )
            ]
        )
        self.assertIn(
            "malformed-receipt: package claudine dependent_seam names no dependent; a "
            "record with none to compile carries no seam at all",
            schema.validate_resolved_plan(document),
        )

    def test_a_dependent_seam_without_check_args_is_refused(self):
        # The seam exists so the check cell compiles the dependents explicitly;
        # with no arguments it would compile the changed package a second time.
        document = plan(
            packages=[
                package(
                    dependent_seam={
                        "dependents": ["claudine-cli"],
                        "check_args": "",
                        "native": [],
                    }
                )
            ]
        )
        self.assertIn(
            "malformed-receipt: package claudine dependent_seam check_args must be a "
            "non-empty string",
            schema.validate_resolved_plan(document),
        )

    def test_a_cell_carrying_dependents_outside_check_is_refused(self):
        self.assertIn(
            "malformed-receipt: cell claudine/ubuntu-latest/L1 carries dependents but "
            "only a check cell compiles them",
            schema.validate_resolved_plan(plan(cells=[cell(dependents=["claudine-cli"])])),
        )

    def test_a_companions_only_lint_cell_validates(self):
        # The archive-path guard's own cell: nothing selected the package, so
        # its required work is the companion and not Clippy.
        document = plan(
            cells=[
                cell(
                    gate="lint",
                    reusable=False,
                    target_kinds=[],
                    compile_coverage_from="",
                    companions=[
                        {
                            "name": "archive-path-guard",
                            "recipe": "cd tools/test-toolkit && just archive-path-guard",
                            "environment": "ubuntu-latest",
                            "counts": None,
                            "counts_reason": "a lint gate reports no test counts",
                        }
                    ],
                    companions_only=True,
                )
            ]
        )
        self.assertEqual([], schema.validate_resolved_plan(document))

    def test_a_companions_only_cell_with_no_companion_is_refused(self):
        # It would stand Clippy down and run nothing at all — a green cell that
        # verified nothing, which is the shape the plan exists to prevent.
        problems = schema.validate_resolved_plan(
            plan(cells=[cell(gate="lint", reusable=False, companions_only=True)])
        )
        self.assertTrue(
            any("names no companion" in problem for problem in problems), problems
        )

    def test_companions_only_outside_a_lint_or_l1_cell_is_refused(self):
        problems = schema.validate_resolved_plan(
            plan(cells=[cell(gate="check", companions_only=True, companions=[{"name": "x"}])])
        )
        self.assertTrue(
            any("only a lint or L1 cell can be" in problem for problem in problems),
            problems,
        )

    def test_a_false_companions_only_is_refused(self):
        # Present only to assert the claim: `false` would be a third state a
        # reader has to interpret, and absence already says "Clippy is required".
        problems = schema.validate_resolved_plan(
            plan(cells=[cell(gate="lint", reusable=False, companions_only=False)])
        )
        self.assertTrue(
            any("present only to assert" in problem for problem in problems), problems
        )

    def test_area_must_be_derived_from_the_package_record(self):
        problems = schema.validate_resolved_plan(plan(cells=[cell(area="playa")]))
        self.assertTrue(
            any("area is derived from package" in problem for problem in problems),
            problems,
        )

    def test_every_cell_carries_a_package_identity(self):
        # The build the cell demands is unselected for the same reason, and it
        # answers to the same code, so only the exact text pins this rule.
        self.assertIn(
            "unknown-package: cell ghost/ubuntu-latest/L1 has no package record; "
            "package is the stored identity and every cell must carry one",
            schema.validate_resolved_plan(plan(cells=[cell(package="ghost")])),
        )

    def test_every_area_package_and_cell_states_a_selection_reason(self):
        # Three separate rules end in the same words, so matching the shared
        # tail would also pass on the wrong one of the three firing.
        for mutate, expected in (
            (
                lambda doc: doc["areas"][0].update({"selection_reason": ""}),
                "malformed-receipt: area 'claudine' has no selection reason",
            ),
            (
                lambda doc: doc["packages"][0].update({"selection_reason": ""}),
                "malformed-receipt: package 'claudine' has no selection reason",
            ),
            (
                lambda doc: doc["cells"][0].update({"selection_reason": ""}),
                "malformed-receipt: cell claudine/ubuntu-latest/L1 has no selection "
                "reason",
            ),
        ):
            document = plan()
            mutate(document)
            self.assertIn(expected, schema.validate_resolved_plan(document))

    def test_a_reused_cell_must_name_its_evidence(self):
        problems = schema.validate_resolved_plan(
            plan(cells=[cell(execution="reuse", origin="local", state="reused")])
        )
        self.assertTrue(
            any(problem.startswith("missing-receipt:") for problem in problems), problems
        )

    def test_a_reused_cell_may_not_claim_ci_origin(self):
        problems = schema.validate_resolved_plan(
            plan(
                cells=[
                    cell(
                        execution="reuse",
                        origin="ci",
                        state="reused",
                        evidence={"ref": "refs/notes/ci-local/macos-latest"},
                    )
                ]
            )
        )
        self.assertTrue(any("is reused but its origin" in p for p in problems), problems)

    def test_an_accepted_gap_without_a_policy_entry_is_rejected(self):
        problems = schema.validate_resolved_plan(
            plan(cells=[cell(execution="omit", origin="none", state="accepted-gap")])
        )
        self.assertTrue(
            any("ungoverned gap" in problem for problem in problems), problems
        )

    def test_a_prohibited_cell_may_not_be_scheduled(self):
        problems = schema.validate_resolved_plan(
            plan(
                cells=[
                    cell(
                        execution="execute",
                        origin="ci",
                        state="prohibited",
                        prohibition={"reason": "do not rerun WSL", "owner": "ken"},
                    )
                ]
            )
        )
        self.assertTrue(
            any("prohibited yet scheduled to execute" in p for p in problems), problems
        )

    def test_a_non_boolean_reusable_is_refused(self):
        # Reusability is decided once at resolution time and read later without
        # policy, so a string here would be read as permission to reuse.
        self.assertIn(
            "malformed-receipt: cell claudine/ubuntu-latest/L1 reusable must be a boolean",
            schema.validate_resolved_plan(plan(cells=[cell(reusable="yes")])),
        )

    def test_a_reused_cell_that_no_evidence_may_satisfy_is_refused(self):
        document = plan(
            cells=[
                cell(
                    execution="reuse",
                    origin="local",
                    state="reused",
                    reusable=False,
                    evidence={"ref": "refs/notes/ci-local/ubuntu-latest"},
                )
            ]
        )
        self.assertIn(
            "malformed-receipt: cell claudine/ubuntu-latest/L1 is reused although no "
            "evidence may satisfy it",
            schema.validate_resolved_plan(document),
        )

    def test_an_executing_cell_with_a_non_ci_origin_is_refused(self):
        # The mirror of the reuse rule: what CI runs, CI owns.
        self.assertIn(
            "malformed-receipt: cell claudine/ubuntu-latest/L1 will execute but its "
            "origin is 'local'",
            schema.validate_resolved_plan(plan(cells=[cell(origin="local")])),
        )

    def test_a_prohibited_cell_without_a_constraint_is_refused(self):
        document = plan(cells=[cell(execution="omit", origin="none", state="prohibited")])
        self.assertIn(
            "malformed-receipt: cell claudine/ubuntu-latest/L1 is prohibited but names "
            "no constraint",
            schema.validate_resolved_plan(document),
        )

    def test_a_reused_state_without_a_reuse_execution_is_refused(self):
        # State and execution are separate axes, so nothing but this rule keeps
        # a cell from reporting reuse while it is scheduled to run.
        self.assertIn(
            "malformed-receipt: cell claudine/ubuntu-latest/L1 is in state 'reused' but "
            "its execution is 'execute'",
            schema.validate_resolved_plan(plan(cells=[cell(state="reused")])),
        )

    def test_unknown_environment_and_gate_use_their_own_codes(self):
        problems = schema.validate_resolved_plan(
            plan(cells=[cell(environment="freebsd", gate="L9")])
        )
        self.assertTrue(any(p.startswith("unknown-environment:") for p in problems), problems)
        self.assertTrue(any(p.startswith("unknown-gate:") for p in problems), problems)

    def test_blanket_all_targets_is_not_a_target_kind(self):
        problems = schema.validate_resolved_plan(
            plan(cells=[cell(target_kinds=["all-targets"])])
        )
        self.assertTrue(
            any("unknown value 'all-targets'" in problem for problem in problems), problems
        )


class BuildRecordValidationTests(unittest.TestCase):
    """Build ownership, machine-checked before any workflow acts on the plan.

    `fixes/2026-09-12-single-os-compile/spec.md` Design Decision 1: "Plan
    validation rejects dangling references, unconsumed builds, duplicate owners
    for one planned build key, and a consumer whose environment is incompatible
    with the producer."
    """

    def linux_and_wsl_plan(self) -> dict:
        """One Linux build serving distinct Linux and WSL2 result cells.

        The shape spec section 5 is written around: two `{package, environment,
        gate}` results, one archive, one owner.
        """
        cells = [
            cell(environment="ubuntu-latest", gate="L1"),
            cell(environment="wsl2-ubuntu", gate="L1", compile_coverage_from="ubuntu-latest archive build"),
        ]
        return plan(cells=cells)

    # -- positive shapes ----------------------------------------------------

    def test_one_linux_build_serves_distinct_linux_and_wsl2_cells(self):
        document = self.linux_and_wsl_plan()
        self.assertEqual([], schema.validate_resolved_plan(document))
        self.assertEqual(1, len(document["builds"]))
        record = document["builds"][0]
        self.assertEqual(
            [
                {"environment": "ubuntu-latest", "gate": "L1"},
                {"environment": "wsl2-ubuntu", "gate": "L1"},
            ],
            record["consumers"],
        )
        self.assertEqual(
            {record["key"]}, {entry["build"] for entry in document["cells"]}
        )

    def test_a_mixed_reuse_execute_and_gap_plan_validates(self):
        document = plan(
            cells=[
                cell(environment="ubuntu-latest", gate="L1"),
                cell(
                    environment="macos-latest",
                    gate="L1",
                    execution="reuse",
                    origin="local",
                    state="reused",
                    evidence={"ref": "refs/notes/ci-local/macos-latest"},
                ),
                cell(
                    environment="windows-latest",
                    gate="L2",
                    execution="omit",
                    origin="none",
                    state="accepted-gap",
                    gap={"owner": "@o", "reason": "no backend", "expiry": "2027-01-31"},
                ),
            ]
        )
        self.assertEqual([], schema.validate_resolved_plan(document))
        # Only the executing cell demands a build.
        self.assertEqual(1, len(document["builds"]))
        self.assertEqual(
            [{"environment": "ubuntu-latest", "gate": "L1"}],
            document["builds"][0]["consumers"],
        )

    def test_an_all_reused_plan_carries_no_build_at_all(self):
        document = plan(
            cells=[
                cell(
                    execution="reuse",
                    origin="local",
                    state="reused",
                    evidence={"ref": "refs/notes/ci-local/ubuntu-latest"},
                )
            ]
        )
        self.assertEqual([], schema.validate_resolved_plan(document))
        self.assertEqual([], document["builds"])

    # -- refusals -----------------------------------------------------------

    def test_a_test_execution_without_a_build_is_refused(self):
        document = plan()
        del document["cells"][0]["build"]
        problems = schema.validate_resolved_plan(document)
        self.assertTrue(
            any("will execute but references no build" in p for p in problems), problems
        )

    def test_a_dangling_build_reference_is_refused(self):
        document = plan()
        document["cells"][0]["build"] = "ffffffffffffffff"
        problems = schema.validate_resolved_plan(document)
        self.assertTrue(
            any("which the plan does not carry" in p for p in problems), problems
        )

    def test_an_unconsumed_build_is_refused(self):
        document = plan(cells=[cell()], builds=[build(consumers=[])])
        problems = schema.validate_resolved_plan(document)
        self.assertTrue(any("has no consumer" in p for p in problems), problems)

    def test_two_owners_for_one_build_key_are_refused(self):
        document = plan(
            cells=[cell()],
            builds=[build(), build(producer="macos-latest")],
        )
        problems = schema.validate_resolved_plan(document)
        self.assertTrue(any("has two owners" in p for p in problems), problems)

    def test_an_artifact_that_copies_a_sibling_records_name_is_refused(self):
        # The two artifact cases deliberately reach one rule from opposite
        # sides: here the name is well formed but belongs to another key, and
        # in the test below it is not derived from `{package, producer, key}`
        # at all. A hand-spelled name is what makes both reachable.
        document = plan(
            cells=[cell()],
            builds=[build(), build(key="fedcba9876543210", artifact=build()["artifact"])],
        )
        problems = schema.validate_resolved_plan(document)
        self.assertIn(
            "malformed-receipt: build claudine/ubuntu-latest/fedcba9876543210 artifact "
            f"is 'build-claudine-ubuntu-latest-{BUILD_KEY}', expected "
            "'build-claudine-ubuntu-latest-fedcba9876543210'",
            problems,
        )

    def test_an_artifact_that_is_not_package_keyed_is_refused(self):
        document = plan(builds=[build(artifact="build-claudine-L1")])
        problems = schema.validate_resolved_plan(document)
        self.assertTrue(any("artifact is 'build-claudine-L1'" in p for p in problems), problems)

    def test_a_consumer_outside_the_producers_compatibility_is_refused(self):
        # Native Windows may never execute the Linux owner's archive.
        document = plan(
            cells=[cell(environment="windows-latest")],
            builds=[
                build(
                    consumers=[{"environment": "windows-latest", "gate": "L1"}],
                    compatible_environments=["ubuntu-latest", "wsl2-ubuntu"],
                )
            ],
        )
        problems = schema.validate_resolved_plan(document)
        self.assertTrue(
            any("does not declare compatible" in p for p in problems), problems
        )

    def test_a_producer_outside_its_own_compatibility_list_is_refused(self):
        document = plan(builds=[build(compatible_environments=["wsl2-ubuntu"])])
        problems = schema.validate_resolved_plan(document)
        self.assertTrue(
            any("not among its own compatible_environments" in p for p in problems),
            problems,
        )

    def test_unsorted_or_duplicated_consumers_are_refused(self):
        document = plan(
            cells=[
                cell(environment="ubuntu-latest"),
                cell(environment="wsl2-ubuntu"),
            ],
            builds=[
                build(
                    consumers=[
                        {"environment": "wsl2-ubuntu", "gate": "L1"},
                        {"environment": "ubuntu-latest", "gate": "L1"},
                    ]
                )
            ],
        )
        problems = schema.validate_resolved_plan(document)
        self.assertTrue(any("must be sorted by" in p for p in problems), problems)

    def test_a_consumer_the_cells_do_not_demand_is_refused(self):
        document = plan(
            cells=[cell(environment="ubuntu-latest")],
            builds=[
                build(
                    consumers=[
                        {"environment": "ubuntu-latest", "gate": "L1"},
                        {"environment": "wsl2-ubuntu", "gate": "L1"},
                    ]
                )
            ],
        )
        problems = schema.validate_resolved_plan(document)
        self.assertTrue(
            any("but the cells referencing it are" in p for p in problems), problems
        )

    def test_a_build_attached_to_lint_or_check_is_refused(self):
        for gate in ("lint", "check"):
            document = plan(
                cells=[cell(gate=gate, target_kinds=[], build=BUILD_KEY)],
                builds=[build()],
            )
            problems = schema.validate_resolved_plan(document)
            # One rule covers both halves of "only an executing test tier" —
            # the gate being wrong and the cell not executing — so only the
            # cell label in the exact text says which half reached it.
            self.assertIn(
                f"malformed-receipt: cell claudine/ubuntu-latest/{gate} references "
                f"build '{BUILD_KEY}', but only an executing L1, L2, or browser "
                "cell consumes one",
                problems,
            )

    def test_a_reused_cell_may_not_reference_a_build(self):
        document = plan(
            cells=[
                cell(
                    execution="reuse",
                    origin="local",
                    state="reused",
                    evidence={"ref": "refs/notes/ci-local/ubuntu-latest"},
                    build=BUILD_KEY,
                )
            ],
            builds=[build()],
        )
        problems = schema.validate_resolved_plan(document)
        # The label naming a build gate is what separates this from the
        # lint/check case above: on `L1` the rule is only reachable because the
        # cell does not execute.
        self.assertIn(
            f"malformed-receipt: cell claudine/ubuntu-latest/L1 references build "
            f"'{BUILD_KEY}', but only an executing L1, L2, or browser cell "
            "consumes one",
            problems,
        )

    def test_a_build_compiling_another_package_than_its_consumer_is_refused(self):
        document = plan(builds=[build(package="playa")])
        problems = schema.validate_resolved_plan(document)
        self.assertTrue(any("which compiles 'playa'" in p for p in problems), problems)

    def test_a_build_for_an_unselected_package_is_refused(self):
        document = plan(
            cells=[cell()],
            builds=[build(), build(key="fedcba9876543210", package="ghost", consumers=[])],
        )
        problems = schema.validate_resolved_plan(document)
        self.assertTrue(
            any(p.startswith("unknown-package:") for p in problems), problems
        )

    def test_unsorted_compatible_environments_are_refused(self):
        # The list is part of what a reader compares between plan and manifest,
        # so one order is one contract.
        document = plan(
            builds=[build(compatible_environments=["wsl2-ubuntu", "ubuntu-latest"])]
        )
        self.assertIn(
            f"malformed-receipt: build claudine/ubuntu-latest/{BUILD_KEY} "
            "compatible_environments must be sorted and free of duplicates",
            schema.validate_resolved_plan(document),
        )

    def test_a_build_without_a_compatibility_reason_is_refused(self):
        self.assertIn(
            f"malformed-receipt: build claudine/ubuntu-latest/{BUILD_KEY} has no "
            "compatibility reason",
            schema.validate_resolved_plan(plan(builds=[build(compatibility_reason="")])),
        )

    def test_a_producer_outside_the_plans_environment_table_is_refused(self):
        document = plan(
            builds=[
                build(
                    producer="freebsd",
                    artifact=f"build-claudine-freebsd-{BUILD_KEY}",
                    compatible_environments=["ubuntu-latest"],
                )
            ]
        )
        problems = schema.validate_resolved_plan(document)
        self.assertTrue(
            any(p.startswith("unknown-environment:") for p in problems), problems
        )

    # -- identity -----------------------------------------------------------

    def test_the_key_must_be_a_sixteen_digit_hex_digest(self):
        # A SHA-256 here would mean the key came from somewhere other than the
        # one `ci-build key` boundary.
        for forged in ("0" * 64, "not-a-digest", "ABCDEF0123456789"):
            document = plan(
                cells=[cell(build=forged)],
                builds=[build(key=forged, artifact=f"build-claudine-ubuntu-latest-{forged}")],
            )
            problems = schema.validate_resolved_plan(document)
            self.assertTrue(
                any("16-digit hex build key" in p for p in problems), (forged, problems)
            )

    def test_every_unhashed_identity_field_is_required(self):
        for field in schema.BUILD_IDENTITY_FIELDS:
            identity = build_identity()
            del identity[field]
            problems = schema.validate_resolved_plan(plan(builds=[build(identity=identity)]))
            self.assertTrue(
                any(f"missing required field '{field}'" in p for p in problems),
                (field, problems),
            )

    def test_an_identity_naming_another_package_is_refused(self):
        document = plan(builds=[build(identity=build_identity(package="playa"))])
        problems = schema.validate_resolved_plan(document)
        self.assertTrue(any("identity names package 'playa'" in p for p in problems), problems)

    def test_an_empty_identity_field_is_refused(self):
        # Present-but-empty is the drift `_keys` cannot catch: the field is
        # there, so the key is computed over a configuration nobody declared.
        document = plan(builds=[build(identity=build_identity(profile=""))])
        self.assertIn(
            f"malformed-receipt: build claudine/ubuntu-latest/{BUILD_KEY} identity "
            "profile must be a non-empty string",
            schema.validate_resolved_plan(document),
        )

    def test_identity_rustflags_and_features_must_be_strings(self):
        # These two are the fields an absent value is spelled `""` for, so
        # `None` would hash differently from the empty configuration it means.
        document = plan(builds=[build(identity=build_identity(rustflags=None))])
        self.assertIn(
            f"malformed-receipt: build claudine/ubuntu-latest/{BUILD_KEY} identity "
            "rustflags and features must be strings; an absent value is the empty string",
            schema.validate_resolved_plan(document),
        )

    def test_identity_lists_must_be_sorted_so_one_configuration_is_one_key(self):
        document = plan(
            builds=[build(identity=build_identity(sidecars=["messenger-desktop-stubs", "darkmatter-md-fixture"]))]
        )
        problems = schema.validate_resolved_plan(document)
        self.assertTrue(any("identity sidecars must be sorted" in p for p in problems), problems)

    def test_builds_must_be_a_list(self):
        problems = schema.validate_resolved_plan(plan(builds={"key": "x"}))
        self.assertTrue(any("builds must be a list" in p for p in problems), problems)


class ReceiptValidationTests(unittest.TestCase):
    def test_a_well_formed_receipt_validates(self):
        self.assertEqual(schema.validate_receipt(receipt()), [])

    def test_round_trip_is_byte_identical(self):
        once = schema.canonical(receipt())
        twice = schema.canonical(json.loads(once))
        self.assertEqual(once, twice)
        self.assertEqual(schema.validate_receipt(json.loads(twice)), [])

    def test_a_version_one_note_is_legacy_not_malformed(self):
        problems = schema.validate_receipt({"schema_version": 1, "environment": "macos-latest"})
        self.assertEqual(len(problems), 1)
        self.assertTrue(problems[0].startswith("v1-requires-exact-tree:"))

    def test_the_v1_measurement_text_is_exact(self):
        self.assertEqual(schema.UNRECORDED_MEASUREMENT, "not recorded (v1 receipt)")

    def test_counts_must_add_up(self):
        broken = receipt_cell(
            counts={"total": 10, "passed": 1, "failed": 0, "skipped": 0, "errored": 0}
        )
        problems = schema.validate_receipt(receipt(cells=[broken]))
        self.assertTrue(any("parts sum to 1" in problem for problem in problems), problems)

    def test_a_failure_must_name_a_failing_test_or_declare_truncation(self):
        problems = schema.validate_receipt(
            receipt(cells=[receipt_cell(outcome="fail", exit_code=100)])
        )
        self.assertTrue(
            any("names no failing test" in problem for problem in problems), problems
        )
        truncated = receipt_cell(
            outcome="fail", exit_code=100, failed_tests=[], failure_detail_truncated=True
        )
        self.assertEqual(schema.validate_receipt(receipt(cells=[truncated])), [])

    def test_failure_detail_is_bounded(self):
        overflowing = receipt_cell(
            outcome="fail",
            exit_code=100,
            failed_tests=[f"t{index}" for index in range(schema.FAILURE_DETAIL_LIMIT + 1)],
        )
        problems = schema.validate_receipt(receipt(cells=[overflowing]))
        self.assertTrue(
            any("failure_detail_truncated" in problem for problem in problems), problems
        )

    def test_every_cell_carries_a_gate_input_identity(self):
        problems = schema.validate_receipt(
            receipt(cells=[receipt_cell(gate_input_identity="")])
        )
        self.assertTrue(
            any("no gate-input identity" in problem for problem in problems), problems
        )

    def test_two_records_for_one_cell_that_disagree_are_conflicting(self):
        problems = schema.validate_receipt(
            receipt(cells=[receipt_cell(), receipt_cell(outcome="fail", failed_tests=["t"])])
        )
        self.assertTrue(
            any(problem.startswith("conflicting-evidence:") for problem in problems), problems
        )

    def test_two_identical_records_for_one_cell_agree(self):
        self.assertEqual(
            schema.validate_receipt(receipt(cells=[receipt_cell(), receipt_cell()])), []
        )

    def test_an_empty_receipt_is_rejected(self):
        problems = schema.validate_receipt(receipt(cells=[]))
        self.assertTrue(any("non-empty list" in problem for problem in problems), problems)

    def test_a_mixed_cell_names_its_nextest_reports_beside_its_case_results(self):
        mixed = receipt_cell(
            report="companions/L1/claudine/companions.json", cargo_reports=["L1/claudine.xml"]
        )
        self.assertEqual(schema.validate_receipt(receipt(cells=[mixed])), [])
        for bad in ([], ["companions/L1/claudine/companions.json"], [""], [3], "L1/claudine.xml"):
            cell = {**mixed, schema.CARGO_REPORTS: bad}
            problems = schema.validate_receipt(receipt(cells=[cell]))
            self.assertTrue(
                any("cargo_reports must be a non-empty list" in problem for problem in problems),
                (bad, problems),
            )

    def test_an_observation_cell_never_carries_cargo_reports(self):
        mixed = receipt_cell(cargo_reports=["L1/claudine.xml"])
        problems = schema.receipt_cell_problems(mixed, "macos-latest")
        self.assertTrue(any("cargo_reports" in problem for problem in problems), problems)


class ReceiptReaderRobustnessTests(unittest.TestCase):
    """Defects found in the version-2 reader: each used to crash or misread."""

    def test_the_version_is_read_before_the_field_set(self):
        problems = schema.validate_receipt({"schema_version": 9})
        self.assertEqual(1, len(problems))
        self.assertTrue(problems[0].startswith("unknown-schema-version:"), problems)

    def test_a_boolean_or_float_is_not_a_version(self):
        for version in (True, 2.0, "2", None):
            with self.subTest(version=version):
                problems = schema.validate_receipt(receipt(schema_version=version))
                self.assertEqual(1, len(problems))
                self.assertTrue(problems[0].startswith("unknown-schema-version:"), problems)
        problems = schema.validate_receipt({"schema_version": True})
        self.assertTrue(problems[0].startswith("unknown-schema-version:"), problems)

    def test_a_cell_that_is_not_an_object_is_a_problem_not_a_crash(self):
        problems = schema.validate_receipt(receipt(cells=["alpha", 123, None]))
        self.assertTrue(problems)
        self.assertTrue(all(p.startswith("malformed-receipt:") for p in problems), problems)

    def test_a_bad_test_filter_on_the_first_cell_is_a_problem_not_a_crash(self):
        for bad in ("", "  ", 123, None):
            with self.subTest(test_filter=bad):
                problems = schema.validate_receipt(
                    receipt(cells=[receipt_cell(test_filter=bad)])
                )
                self.assertTrue(
                    any("test_filter" in problem for problem in problems), problems
                )

    def test_a_boolean_duration_or_exit_code_is_refused(self):
        for field, value in (("duration_s", True), ("exit_code", True), ("exit_code", 1.5)):
            with self.subTest(field=field, value=value):
                problems = schema.validate_receipt(
                    receipt(cells=[receipt_cell(**{field: value})])
                )
                self.assertTrue(any(field in problem for problem in problems), problems)

    def test_a_null_build_or_report_is_refused(self):
        for overrides in ({"build": None}, {"report": None}):
            with self.subTest(overrides=overrides):
                self.assertTrue(
                    schema.validate_receipt(receipt(cells=[receipt_cell(**overrides)]))
                )


class StrictJsonTests(unittest.TestCase):
    def test_a_plain_document_parses(self):
        self.assertEqual({"a": [1, 2.5, None]}, schema.loads_strict('{"a":[1,2.5,null]}'))

    def test_the_refusals(self):
        for text in (
            '{"a":1,"a":2}',
            '{"a":{"b":1,"b":2}}',
            '{"a":NaN}',
            '{"a":Infinity}',
            '{"a":-Infinity}',
            '{"a":1} trailing',
            '{"a":1}{"b":2}',
            '{"a":1 /* comment */}',
            '// comment\n{"a":1}',
            '{"a":[1,2,],}',
            '{"a":1,}',
            "",
            "{",
        ):
            with self.subTest(text=text):
                with self.assertRaises(ValueError):
                    schema.loads_strict(text)


def observation(**overrides: object) -> dict:
    body = {
        "producer": {
            "kind": "hook",
            "host": {"os": "MacOS", "kernel": "Darwin 27.0.0", "report_dir": "/evidence"},
        },
        "base": SHA_A,
        "scope_identity": "0123456789abcdef",
        "completion": "complete",
        "cell": receipt_cell(),
        "reports": [
            {"path": "claudine-L1.xml", "sha256": "ab" * 32, "bytes": 12, "store": "host-dir"}
        ],
    }
    body.update(overrides)
    return {"observation_id": schema.observation_identity(body), **body}


def collection(*observations: dict, **overrides: object) -> dict:
    document = {
        "schema_version": schema.COLLECTION_SCHEMA_VERSION,
        "environment": "macos-latest",
        "head": SHA_B,
        "tree": SHA_T,
        "observations": sorted(observations, key=lambda o: o["observation_id"]),
    }
    document.update(overrides)
    return document


class CollectionValidationTests(unittest.TestCase):
    def test_a_well_formed_collection_validates_and_round_trips(self):
        document = collection(observation())
        self.assertEqual([], schema.validate_collection(document))
        again = json.loads(schema.canonical(document))
        self.assertEqual(schema.canonical(document), schema.canonical(again))
        self.assertEqual([], schema.validate_collection(again))

    def test_an_empty_collection_is_valid_zero_proof(self):
        self.assertEqual([], schema.validate_collection(collection()))

    def test_the_version_is_read_first(self):
        problems = schema.validate_collection({"schema_version": 4})
        self.assertTrue(problems[0].startswith("unknown-schema-version:"), problems)
        problems = schema.validate_collection({"schema_version": True})
        self.assertTrue(problems[0].startswith("unknown-schema-version:"), problems)

    def test_an_id_is_the_identity_of_the_rest(self):
        forged = {**observation(), "observation_id": "ab" * 32}
        problems = schema.validate_collection(collection(forged))
        self.assertTrue(problems[0].startswith("observation-id-mismatch:"), problems)

    def test_the_observation_id_changes_with_any_field(self):
        first = observation()
        second = observation(completion="partial")
        self.assertNotEqual(first["observation_id"], second["observation_id"])
        self.assertEqual(first["observation_id"], observation()["observation_id"])

    def test_proof_is_required_unless_the_producer_is_a_hook(self):
        rig = observation(
            producer={
                "kind": "rig",
                "host": {"os": "Windows", "kernel": "10", "report_dir": "C:/evidence"},
            }
        )
        problems = schema.validate_collection(collection(rig))
        self.assertTrue(problems[0].startswith("observation-proof-missing:"), problems)
        proven = observation(
            producer=rig["producer"],
            proof={
                "nextest_version": "0.9",
                "target": "x86_64-pc-windows-msvc",
                "expected_listing_digest": "ab" * 32,
                "completion_record_digest": "cd" * 32,
            },
        )
        self.assertEqual([], schema.validate_collection(collection(proven)))

    def test_a_case_only_proof_carries_no_cargo_provenance(self):
        rig = {
            "kind": "rig",
            "host": {"os": "Windows", "kernel": "10", "report_dir": "C:/evidence"},
        }
        case_only = {"expected_listing_digest": "ab" * 32, "completion_record_digest": "cd" * 32}
        proven = observation(producer=rig, proof=case_only)
        self.assertEqual([], schema.validate_observation(proven, "windows-latest"))
        label = f"observation {proven['observation_id'][:12]}"
        cases = (
            (
                "an unknown field",
                {**case_only, "listing": "x"},
                [f"malformed-receipt: {label} proof has unknown field 'listing'"],
            ),
            (
                "an empty listing digest",
                {**case_only, "expected_listing_digest": ""},
                [f"malformed-receipt: {label} proof expected_listing_digest must be a non-empty string"],
            ),
            (
                "a pass with no completion record",
                {"expected_listing_digest": "ab" * 32},
                [f"observation-proof-missing: {label} passed and its proof cites no completion record"],
            ),
            (
                "half the Cargo provenance is judged as a Rust proof",
                {**case_only, "target": "x86_64-pc-windows-msvc"},
                [f"malformed-receipt: {label} proof is missing required field 'nextest_version'"],
            ),
            (
                "no listing digest is judged as a Rust proof",
                {"completion_record_digest": "cd" * 32},
                [
                    f"malformed-receipt: {label} proof is missing required field '{name}'"
                    for name in ("nextest_version", "target", "expected_listing_digest")
                ],
            ),
        )
        for name, proof, expected in cases:
            with self.subTest(name):
                document = observation(producer=rig, proof=proof)
                document["observation_id"] = proven["observation_id"]
                problems = schema.validate_observation(document, "windows-latest")
                self.assertEqual(
                    expected,
                    [p for p in problems if not p.startswith("observation-id-mismatch:")],
                )

    def test_a_hosted_producer_names_its_run(self):
        hosted = observation(
            producer={"kind": "hosted", "host": {"os": "Linux", "kernel": "6"}},
            proof={
                "nextest_version": "0.9",
                "target": "x86_64-unknown-linux-gnu",
                "expected_listing_digest": "ab" * 32,
                "completion_record_digest": "cd" * 32,
            },
            reports=[
                {"path": "claudine-L1.xml", "sha256": "ab" * 32, "bytes": 1, "store": "artifact"}
            ],
        )
        problems = schema.validate_collection(collection(hosted))
        self.assertTrue(any("needs 'workflow'" in p for p in problems), problems)

    def test_a_retry_must_name_a_present_observation_of_the_same_cell(self):
        first = observation()
        dangling = observation(retry_of="ab" * 32, scope_identity="1111111111111111")
        problems = schema.validate_collection(collection(first, dangling))
        self.assertTrue(any(p.startswith("observation-link-invalid") for p in problems), problems)
        other_cell = observation(
            cell=receipt_cell(package="other", report="o.xml"),
            retry_of=first["observation_id"],
            reports=[{"path": "o.xml", "sha256": "ab" * 32, "bytes": 1, "store": "host-dir"}],
        )
        problems = schema.validate_collection(collection(first, other_cell))
        self.assertTrue(any("another cell" in p for p in problems), problems)

    def test_a_valid_retry_chain_validates(self):
        first = observation()
        second = observation(retry_of=first["observation_id"], scope_identity="2222222222222222")
        third = observation(retry_of=second["observation_id"], scope_identity="3333333333333333")
        self.assertEqual([], schema.validate_collection(collection(first, second, third)))

    def test_observations_must_be_sorted_and_unique(self):
        a, b = observation(), observation(scope_identity="2222222222222222")
        document = collection(a, b)
        document["observations"].reverse()
        self.assertTrue(schema.validate_collection(document))
        document["observations"] = [a, a]
        self.assertTrue(
            any(p.startswith("conflicting-evidence") for p in schema.validate_collection(document))
        )

    def test_a_complete_cell_must_be_cited_by_its_reports(self):
        problems = schema.validate_collection(collection(observation(reports=[])))
        self.assertTrue(problems[0].startswith("observation-report-unavailable:"), problems)

    def test_a_host_dir_report_needs_a_report_dir(self):
        host_less = observation(
            producer={"kind": "hook", "host": {"os": "MacOS", "kernel": "Darwin"}}
        )
        problems = schema.validate_collection(collection(host_less))
        self.assertTrue(any("names no report_dir" in p for p in problems), problems)

    def test_the_contract_artifact_publishes_the_collection(self):
        published = schema.contract()["receipt"]["collection"]
        self.assertEqual(schema.COLLECTION_SCHEMA_VERSION, published["schema_version"])
        self.assertEqual(list(schema.OBSERVATION_PRODUCER_KINDS), published["producer_kinds"])
        for code in (
            "observation-link-invalid",
            "observation-id-mismatch",
            "observation-report-unavailable",
            "observation-proof-missing",
        ):
            self.assertIn(code, schema.REJECTIONS)



def scope_receipt(**overrides: object) -> dict:
    document = {
        "schema_version": schema.SCOPE_RECEIPT_SCHEMA_VERSION,
        "base": SHA_A,
        "head": SHA_B,
        "tree": SHA_T,
        "plan_schema_version": schema.RESOLVED_PLAN_SCHEMA_VERSION,
        "plan": plan(),
        "scope": {name: [] for name in schema.SCOPE_PROJECTION_FIELDS} | {"packages": ["claudine"]},
    }
    document.update(overrides)
    return document


def command_record(observation_id: str = "11" * 32, **overrides: object) -> dict:
    return {
        "observation": {"kind": "command_observation", "observation_id": observation_id},
        "proof": {"kind": "attempt_proof"},
        "members": {"status.json": '{"result":"success"}'},
        **overrides,
    }


def command_collection(*commands: object, **overrides: object) -> dict:
    return {**collection(observation()), "schema_version": 4, "commands": list(commands), **overrides}


class CommandCollectionValidationTests(unittest.TestCase):
    """The version-4 note collection: one edit of a valid document per case."""

    FIRST, SECOND, THIRD = "11" * 32, "22" * 32, "33" * 32

    def three(self) -> list[dict]:
        return [command_record(name) for name in (self.FIRST, self.SECOND, self.THIRD)]

    def check(self, document: object, *problems: str) -> None:
        self.assertEqual(list(problems), schema.validate_command_collection(document))

    def test_the_control_and_an_empty_list_are_valid(self):
        self.check(command_collection(*self.three()))
        self.check(command_collection())
        self.check({**collection(), "schema_version": 4, "commands": []})
        document = command_collection(*self.three())
        self.assertEqual(document, schema.loads_strict(schema.canonical(document)))

    def test_commands_that_are_not_a_list(self):
        absent = command_collection()
        del absent["commands"]
        self.check(absent, "malformed-receipt: observation collection is missing required field 'commands'")
        for bad in (None, {}, "commands", 7):
            with self.subTest(commands=bad):
                self.check(command_collection(commands=bad), "malformed-receipt: collection commands must be a list")

    def test_a_bad_element_is_named_by_its_index(self):
        where = "malformed-receipt: collection commands[1]"
        without = command_record(self.SECOND)
        del without["proof"]
        cases = (
            (None, f"{where} must be an object"),
            ("record", f"{where} must be an object"),
            (without, f"{where} is missing required field 'proof'"),
            (command_record(self.SECOND, note="x"), f"{where} has unknown field 'note'"),
            (command_record(self.SECOND, observation=None), f"{where} observation must be an object"),
            (command_record(self.SECOND, proof=[]), f"{where} proof must be an object"),
            (command_record(self.SECOND, members=None), f"{where} members must be a non-empty object"),
            (command_record(self.SECOND, members=[]), f"{where} members must be a non-empty object"),
            (command_record(self.SECOND, members={}), f"{where} members must be a non-empty object"),
            (command_record(self.SECOND, members={"a": "x", "b": 7}), f"{where} members 'b' must be UTF-8 text"),
            (command_record(self.SECOND, members={"a": "\ud800"}), f"{where} members 'a' must be UTF-8 text"),
            (
                command_record(self.SECOND, members={"": "x"}),
                f"{where} members has a name that is not non-empty UTF-8 text: ''",
            ),
            (command_record("22"), f"{where} observation observation_id is not a digest: '22'"),
            (command_record("AB" * 32), f"{where} observation observation_id is not a digest: {'AB' * 32!r}"),
            (command_record(None), f"{where} observation observation_id is not a digest: None"),
        )
        for bad, problem in cases:
            with self.subTest(problem=problem):
                first, _, third = self.three()
                self.check(command_collection(first, bad, third), problem)

    def test_every_bad_element_is_reported(self):
        self.check(
            command_collection(None, 7),
            "malformed-receipt: collection commands[0] must be an object",
            "malformed-receipt: collection commands[1] must be an object",
        )

    def test_the_order_is_by_observation_id_and_unique(self):
        first, second, _ = self.three()
        self.check(
            command_collection(second, first), "malformed-receipt: collection commands[1] is not in observation_id order"
        )
        self.check(
            command_collection(first, first),
            "malformed-receipt: collection commands[1] repeats observation 111111111111",
        )

    def test_the_collection_around_the_commands_is_held_to_version_3(self):
        self.check(
            command_collection(notes=[]), "malformed-receipt: observation collection has unknown field 'notes'"
        )
        self.check(
            command_collection(None, observations=None),
            "malformed-receipt: collection observations must be a list",
            "malformed-receipt: collection commands[0] must be an object",
        )

    def test_the_version_is_read_first_and_neither_generation_reads_the_other(self):
        for version in (3, 5, 4.0, "4", True, None):
            with self.subTest(version=version):
                self.check(
                    {"schema_version": version},
                    f"unknown-schema-version: collection is version {version!r}, this tool reads 4",
                )
        problems = schema.validate_collection(command_collection())
        self.assertEqual(["unknown-schema-version: collection is version 4, this tool reads 3"], problems)
        self.check([], "malformed-receipt: observation collection must be an object")

    def test_the_text_is_loaded_strictly(self):
        text = schema.canonical(command_collection(command_record()))
        self.check(schema.loads_strict(text))
        for name, bad in (
            ("duplicate key", text[:-1] + ',"commands":[]}'),
            ("trailing content", text + "{}"),
            ("NaN", text.replace('"schema_version":4', '"schema_version":NaN')),
        ):
            with self.subTest(name), self.assertRaises(ValueError):
                schema.loads_strict(bad)

    def test_the_contract_states_this_generation(self):
        shipped = json.loads(schema.CONTRACT_PATH.read_text(encoding="utf-8"))["receipt"]
        self.assertEqual(
            {
                "schema_version": 4,
                "size_limit": 1024 * 1024,
                "document": {**shipped["collection"]["document"], "commands": True},
                "record": {"observation": True, "proof": True, "members": True},
            },
            shipped["command_collection"],
        )


class ScopeReceiptValidationTests(unittest.TestCase):
    def test_a_well_formed_scope_receipt_validates(self):
        self.assertEqual(schema.validate_scope_receipt(scope_receipt()), [])

    def test_round_trip_is_byte_identical(self):
        once = schema.canonical(scope_receipt())
        twice = schema.canonical(json.loads(once))
        self.assertEqual(once, twice)

    def test_every_problem_is_a_scope_code(self):
        broken = [
            scope_receipt(schema_version=99),
            scope_receipt(plan_schema_version=99),
            scope_receipt(tree="not-a-sha"),
            scope_receipt(plan=plan(cells=[cell(package="ghost")])),
            scope_receipt(plan=plan(head=SHA_T)),
            scope_receipt(scope={"packages": ["claudine"]}),
            scope_receipt(scope={name: [] for name in schema.SCOPE_PROJECTION_FIELDS} | {"packages": ["other"]}),
            {"schema_version": schema.SCOPE_RECEIPT_SCHEMA_VERSION},
            "not an object",
        ]
        for document in broken:
            problems = schema.validate_scope_receipt(document)
            self.assertTrue(problems, document)
            for problem in problems:
                self.assertIn(problem.split(":")[0], schema.SCOPE_REJECTIONS, problem)

    def test_a_schema_mismatch_is_reported_as_scope_schema(self):
        # A receipt one generation behind is the live migration case: the plan
        # it carries lacks the fields CI needs to apply evidence and project
        # it, so it must miss as `scope-schema` rather than hit.
        other = schema.SCOPE_RECEIPT_SCHEMA_VERSION + 1
        previous_plan = schema.EARLIER_PLAN_SCHEMA_VERSION - 1
        self.assertTrue(schema.validate_scope_receipt(scope_receipt(schema_version=other))[0].startswith("scope-schema:"))
        self.assertTrue(schema.validate_scope_receipt(scope_receipt(plan_schema_version=previous_plan))[0].startswith("scope-schema:"))

    def test_a_version_two_plan_misses_whole_rather_than_being_upgraded(self):
        # The live migration case for `fixes/2026-09-12-single-os-compile`: a
        # receipt written before build records carries cells that name no
        # build. CI must decline the whole document and resolve the plan
        # itself — deriving the missing builds here would mean inventing
        # ownership for a selection this tool did not make.
        stale = plan()
        del stale["builds"]
        for entry in stale["cells"]:
            entry.pop("build", None)
        stale["schema_version"] = schema.EARLIER_PLAN_SCHEMA_VERSION - 1
        receipt = scope_receipt(
            plan=stale, plan_schema_version=schema.EARLIER_PLAN_SCHEMA_VERSION - 1
        )
        problems = schema.validate_scope_receipt(receipt)
        self.assertTrue(problems[0].startswith("scope-schema:"), problems)
        self.assertEqual(1, len(problems), problems)
        # Refused as a document, not repaired in place.
        self.assertNotIn("builds", receipt["plan"])
        self.assertTrue(all("build" not in cell for cell in receipt["plan"]["cells"]))

    def test_a_receipt_carrying_the_retired_environment_lists_still_validates(self):
        # A receipt published before Phase 8 of
        # `2026-09-19-direct-cell-execution` carries the same version-5 plan
        # plus `matrix` and `area_matrix`. Retiring them from the projection is
        # not a reason to invalidate the receipt: CI re-projects from `plan`.
        projection = {name: [] for name in schema.SCOPE_PROJECTION_FIELDS} | {
            "packages": ["claudine"],
            "matrix": [{"package": "claudine", "native_environments": ["macos-latest"]}],
            "area_matrix": {"claudine": {"include": []}},
        }
        self.assertEqual([], schema.validate_scope_receipt(scope_receipt(scope=projection)))
        # Missing keys are still refused: tolerance is for extra keys only.
        del projection["area_rows"]
        problems = schema.validate_scope_receipt(scope_receipt(scope=projection))
        self.assertTrue(any("'area_rows'" in problem for problem in problems), problems)

    def test_the_carried_plan_must_name_the_receipts_base_and_head(self):
        problems = schema.validate_scope_receipt(scope_receipt(plan=plan(base=SHA_T)))
        self.assertTrue(any("names base" in problem for problem in problems), problems)

    def test_the_carried_projection_must_agree_with_the_plan(self):
        projection = {name: [] for name in schema.SCOPE_PROJECTION_FIELDS} | {"packages": []}
        problems = schema.validate_scope_receipt(scope_receipt(scope=projection))
        self.assertTrue(any("other packages" in problem for problem in problems), problems)

    def test_the_projection_fields_are_what_the_workflow_reads(self):
        # `ci.yml` reads these keys of `scope.json`; a projection missing one
        # would fail the fan-out after the planner was already skipped.
        workflow = (schema.ROOT / ".github" / "workflows" / "ci.yml").read_text(encoding="utf-8")
        for name in ("scheduled_areas", "area_rows", "area_slugs", "packages",
                     "full_scope", "flags", "job_estimate", "preflight_os",
                     "preflight_reason", "change_class"):
            self.assertIn(name, schema.SCOPE_PROJECTION_FIELDS)
            self.assertIn(f".{name}", workflow)
        # The environment-list projections are retired (Phase 8 of
        # `2026-09-19-direct-cell-execution`): nothing reads them, so the
        # receipt contract must not require a projection to carry them.
        for retired in ("matrix", "area_matrix"):
            self.assertNotIn(retired, schema.SCOPE_PROJECTION_FIELDS)
            self.assertNotIn(f".{retired} ", workflow)
            self.assertNotIn(f".{retired}[", workflow)
            self.assertNotIn(f".{retired}'", workflow)


class ReusableCellsTests(unittest.TestCase):
    def test_a_complete_pass_is_reusable(self):
        accepted, rejected = schema.reusable_cells(receipt())
        self.assertEqual([entry["package"] for entry in accepted], ["claudine"])
        self.assertEqual(rejected, [])

    def test_a_complete_failure_is_diagnostic_only(self):
        failing = receipt(
            cells=[receipt_cell(outcome="fail", exit_code=100, failed_tests=["boom"])]
        )
        accepted, rejected = schema.reusable_cells(failing)
        self.assertEqual(accepted, [])
        self.assertEqual(
            rejected,
            ["failed-cell: claudine/macos-latest/L1 failed; failing evidence is diagnostic only"],
        )

    def test_an_interrupted_run_contributes_nothing(self):
        accepted, rejected = schema.reusable_cells(receipt(completion="interrupted"))
        self.assertEqual(accepted, [])
        self.assertTrue(rejected[0].startswith("incomplete-run:"), rejected)

    def test_an_interrupted_cell_leaves_its_siblings_reusable(self):
        mixed = receipt(
            cells=[
                receipt_cell(),
                receipt_cell(package="claudine-cli", completion="interrupted"),
            ]
        )
        accepted, rejected = schema.reusable_cells(mixed)
        self.assertEqual([entry["package"] for entry in accepted], ["claudine"])
        self.assertEqual(len(rejected), 1)
        self.assertIn("claudine-cli/macos-latest/L1", rejected[0])

    def test_a_malformed_receipt_reuses_nothing(self):
        broken = deepcopy(receipt())
        del broken["tree"]
        accepted, rejected = schema.reusable_cells(broken)
        self.assertEqual(accepted, [])
        self.assertTrue(rejected)


def completion_record(**overrides: object) -> dict:
    record: dict = {
        "schema_version": schema.COMPLETION_RECORD_SCHEMA_VERSION,
        "package": "claudine",
        "environment": "macos-latest",
        "gate": "L1",
        "complete": True,
        "head": "b" * 40,
        "run": "123456",
        "attempt": 1,
        "nextest_version": "cargo-nextest 0.9.136",
        "reports": ["L1/claudine.xml"],
    }
    record.update(overrides)
    return record


class CompletionRecordValidationTests(unittest.TestCase):
    """`validate_completion_record` — the record's structure, not its truth.

    Whether the record is *true* is the producer's question and whether it is
    bound to a given run is the audit's; this is the shape both of them read.
    """

    def test_a_well_formed_record_is_accepted(self):
        self.assertEqual([], schema.validate_completion_record(completion_record()))

    def test_the_optional_bindings_are_optional_and_checked_when_present(self):
        with_build = completion_record(
            build="0123456789abcdef",
            gate_inputs=["claudine/lib"],
            companions=["test_schema.py"],
            backends=["tmux"],
        )
        self.assertEqual([], schema.validate_completion_record(with_build))
        # A check or lint cell drives no nextest, so its record names none.
        lean = completion_record(gate="check", reports=[])
        del lean["nextest_version"]
        self.assertEqual([], schema.validate_completion_record(lean))

    def test_the_version_is_read_before_the_field_set(self):
        for version in (2, True, 1.0, "1"):
            with self.subTest(version=version):
                problems = schema.validate_completion_record({"schema_version": version})
                self.assertEqual(1, len(problems))
                self.assertTrue(problems[0].startswith("completion-manifest-schema:"), problems)

    def test_run_and_attempt_are_typed(self):
        for overrides in (
            {"run": 123},
            {"run": ""},
            {"run": None},
            {"attempt": "1"},
            {"attempt": True},
            {"attempt": 0},
            {"attempt": None},
        ):
            with self.subTest(overrides=overrides):
                self.assertTrue(
                    schema.validate_completion_record(completion_record(**overrides))
                )

    def test_a_record_missing_a_required_binding_is_rejected(self):
        for field in ("head", "run", "attempt", "reports", "complete"):
            document = completion_record()
            del document[field]
            problems = schema.validate_completion_record(document)
            self.assertTrue(problems, f"a record without {field} must be rejected")
            self.assertIn(field, problems[0])

    def test_a_record_that_did_not_validate_is_not_a_record(self):
        problems = schema.validate_completion_record(completion_record(complete=False))
        self.assertTrue(problems)
        self.assertIn("complete", problems[0])

    def test_an_unknown_field_is_rejected_rather_than_carried(self):
        problems = schema.validate_completion_record(completion_record(verdict="green"))
        self.assertTrue(problems)
        self.assertIn("verdict", problems[0])

    def test_a_future_version_is_refused_by_version_before_field_set(self):
        future = completion_record(schema_version=99)
        problems = schema.validate_completion_record(future)
        self.assertEqual(1, len(problems), problems)
        self.assertIn("completion-manifest-schema", problems[0])

    def test_an_unknown_environment_or_gate_is_rejected(self):
        for field, value in (("environment", "solaris"), ("gate", "L9")):
            problems = schema.validate_completion_record(
                completion_record(**{field: value})
            )
            self.assertTrue(problems, f"an unknown {field} must be rejected")
            self.assertIn("completion-cell-unknown", problems[0])

    def test_a_record_naming_a_short_revision_is_rejected(self):
        problems = schema.validate_completion_record(completion_record(head="bbbb"))
        self.assertTrue(problems)
        self.assertIn("completion-plan-unreadable", problems[0])

    def test_every_rejection_this_validator_emits_is_in_the_vocabulary(self):
        emitted = set()
        for document in (
            {},
            completion_record(schema_version=99),
            completion_record(environment="solaris"),
            completion_record(head="bbbb"),
            completion_record(complete=False),
            completion_record(reports="L1/claudine.xml"),
        ):
            for problem in schema.validate_completion_record(document):
                emitted.add(problem.split(":", 1)[0])
        self.assertTrue(emitted)
        self.assertTrue(
            emitted <= set(schema.COMPLETION_REJECTIONS),
            f"undeclared rejection codes: {sorted(emitted - set(schema.COMPLETION_REJECTIONS))}",
        )


# ---------------------------------------------------------------------------
# Direct cell execution (features/2026-09-19-direct-cell-execution), Phase 2.
#
# Every fixture below is a pending oracle: it asserts the version-5 plan
# contract Phase 3 of that feature implements, and today it fails for the
# recorded reason. The shapes are pinned here so Phase 3 implements exactly
# this vocabulary:
#
# - plan-level `skip_policy` (REQUIRED): the snapshot of
#   `.github/ci/ci-baseline.toml` with `{source, content_hash, entries}` and
#   per-entry `{package, environment, gate, owner, reason, source_run}` plus
#   optional `backend` and `expiry`;
# - area-level `execution_path` (REQUIRED): "rows" (ruling R9; `lists` was
#   admitted until Phase 7 retired the per-area switch);
# - cell-level `profile` (optional in the table, required by consistency on
#   exactly an executing L1/L2/browser cell) and `requires_node` (optional
#   boolean, absent reads as false);
# - new rejection codes `skip-policy-cell`, `skip-policy-expired`, and
#   `skip-policy-provenance`, joining REJECTIONS;
# - `validate_resolved_plan(document, today=None)`: the optional date is what
#   turns an expired approval into a planner-time coded error (ruling R8).
# ---------------------------------------------------------------------------


def skip_policy(**overrides: object) -> dict:
    """A well-formed snapshot of an empty baseline file.

    The shipped `ci-baseline.toml` is empty, so the honest snapshot carries no
    entries; the fixture adds one through `entries=` where a case needs it.
    """
    document: dict = {
        "source": ".github/ci/ci-baseline.toml",
        "content_hash": "0123456789abcdef",
        "entries": [],
    }
    entries = overrides.pop("entries", None)
    if entries is not None:
        document["entries"] = entries
    document.update(overrides)
    return document


def skip_entry(**overrides: object) -> dict:
    record: dict = {
        "package": "claudine",
        "environment": "ubuntu-latest",
        "gate": "L1",
        "owner": "@ken",
        "reason": "flaky under load; tracked in the baseline file",
        "source_run": "12345678901",
    }
    record.update(overrides)
    return record


class DirectExecutionSchemaOracleTests(unittest.TestCase):
    """Pending contracts for the version-5 resolved plan (Phase 3 implements)."""

    def v5_plan(self, **overrides: object) -> dict:
        """A complete version-5 document: today's shape plus the new fields."""
        document = plan(
            skip_policy=skip_policy(
                entries=[skip_entry(backend="tmux", expiry="2027-06-30")]
            ),
        )
        document["schema_version"] = schema.RESOLVED_PLAN_SCHEMA_VERSION
        for entry in document["areas"]:
            entry["execution_path"] = "rows"
        for entry in document["cells"]:
            if entry["execution"] == "execute" and entry["gate"] in schema.BUILD_GATES:
                entry["profile"] = "ci"
        document.update(overrides)
        return document

    def test_version_14_is_the_plans_schema_and_the_receipts_do_not_move(self):
        self.assertEqual(
            14,
            schema.RESOLVED_PLAN_SCHEMA_VERSION,
            "the direct-cell-execution fields (rows, the skip policy, and an "
            "executing L2 cell's backends) reached 6 on their own branch while "
            "the archive-path guard's scope first joined in v7; v8 carries failed "
            "evidence, v10 is v8 without the guard's scope, v12 is v10 with "
            "the maintenance shapes, and v14 is v12 with the change-aware members",
        )
        self.assertEqual([], schema.validate_resolved_plan(self.v5_plan(), today="2026-09-20"))
        # The version-5 plan schema moves alone: validation receipts stay
        # reusable under their existing cell and gate-input checks, and the
        # scope receipt keeps missing through its plan_schema_version check.
        self.assertEqual(2, schema.RECEIPT_SCHEMA_VERSION)
        self.assertEqual(1, schema.LEGACY_RECEIPT_SCHEMA_VERSION)
        self.assertEqual(1, schema.SCOPE_RECEIPT_SCHEMA_VERSION)
        shipped = json.loads(schema.CONTRACT_PATH.read_text(encoding="utf-8"))
        self.assertEqual(14, shipped["resolved_plan"]["schema_version"])

    def test_a_version_4_plan_is_refused_by_version_before_field_set(self):
        self.assertEqual(
            14,
            schema.RESOLVED_PLAN_SCHEMA_VERSION,
            "a version-4 refusal only exists once the tool writes a later plan schema",
        )
        stale = self.v5_plan()
        stale["schema_version"] = 4
        # A stale document also differs in shape; the version complaint must
        # still be the only one, or a reader is sent after a corrupt document
        # when the answer is that this tool moved on.
        del stale["skip_policy"]
        problems = schema.validate_resolved_plan(stale)
        self.assertEqual(
            [
                "unknown-schema-version: resolved plan is version 4, this tool "
                "writes 14 and reads 10, 11, 12, 13, 14, 15"
            ],
            problems,
        )

    def test_the_new_execution_fields_are_required_where_the_spec_requires_them(self):
        self.assertIn(
            "skip_policy",
            schema.RESOLVED_PLAN_FIELDS,
            "skip_policy is a REQUIRED plan field: an optional snapshot would "
            "let a plan silently lack the exact-skip policy (skip_policy is "
            "the version-5 field this contract waits for)",
        )
        self.assertIs(True, schema.RESOLVED_PLAN_FIELDS["skip_policy"])
        self.assertIn("execution_path", schema.AREA_FIELDS)
        self.assertIs(True, schema.AREA_FIELDS["execution_path"])
        # Optional in the table, required by consistency exactly where the
        # specification assigns them.
        self.assertIs(False, schema.CELL_FIELDS.get("profile"))
        self.assertIs(False, schema.CELL_FIELDS.get("requires_node"))

        missing_policy = self.v5_plan()
        del missing_policy["skip_policy"]
        self.assertIn(
            "malformed-receipt: resolved plan is missing required field 'skip_policy'",
            schema.validate_resolved_plan(missing_policy, today="2026-09-20"),
        )
        missing_path = self.v5_plan()
        for entry in missing_path["areas"]:
            entry.pop("execution_path")
        self.assertTrue(
            any(
                "execution_path" in problem
                for problem in schema.validate_resolved_plan(
                    missing_path, today="2026-09-20"
                )
            ),
            "an area record without its execution path must be refused by name",
        )

    def test_an_area_on_the_environment_list_path_is_refused(self):
        # No shipped workflow dispatches environment lists any more (Phase 7),
        # so a plan claiming that path would describe work nothing runs. The
        # native and the quoted-by-hand spellings are both outside the
        # vocabulary; only `rows` is admitted.
        self.assertEqual(("rows",), schema.EXECUTION_PATHS)
        self.assertEqual([], schema.validate_resolved_plan(self.v5_plan(), today="2026-09-20"))
        for claimed in ("lists", "LISTS", "", None, ["rows"]):
            with self.subTest(execution_path=claimed):
                document = self.v5_plan()
                document["areas"][0]["execution_path"] = claimed
                problems = schema.validate_resolved_plan(document, today="2026-09-20")
                self.assertTrue(
                    any(
                        problem.startswith("malformed-receipt")
                        and "execution_path" in problem
                        for problem in problems
                    ),
                    f"{claimed!r} was admitted: {problems}",
                )

    def test_an_entry_naming_a_cell_the_plan_does_not_carry_is_rejected(self):
        self.assertIn(
            "skip_policy",
            schema.RESOLVED_PLAN_FIELDS,
            "the skip-policy-cell rejection this fixture waits for cannot exist "
            "while the plan carries no skip_policy",
        )
        document = self.v5_plan(
            skip_policy=skip_policy(
                entries=[
                    skip_entry(),
                    skip_entry(package="claudine", environment="macos-latest", gate="lint"),
                ]
            ),
        )
        problems = schema.validate_resolved_plan(document, today="2026-09-20")
        self.assertTrue(
            any(problem.startswith("skip-policy-cell:") for problem in problems),
            f"an approval for a cell the plan does not carry is a coded "
            f"rejection, not a silent pass: {problems}",
        )

    def test_an_expired_entry_is_rejected_with_a_coded_reason(self):
        self.assertIn(
            "skip_policy",
            schema.RESOLVED_PLAN_FIELDS,
            "the skip-policy-expired rejection this fixture waits for cannot "
            "exist while the plan carries no skip_policy",
        )
        document = self.v5_plan(
            skip_policy=skip_policy(entries=[skip_entry(expiry="2026-01-01")]),
        )
        problems = schema.validate_resolved_plan(document, today="2026-09-20")
        self.assertTrue(
            any(problem.startswith("skip-policy-expired:") for problem in problems),
            f"an expired approval is a planner-time error (ruling R8): {problems}",
        )
        # An unexpired entry on the same shape stays valid, so the rule is the
        # expiry and not the presence of the field.
        fresh = self.v5_plan(
            skip_policy=skip_policy(entries=[skip_entry(expiry="2027-06-30")]),
        )
        self.assertEqual([], schema.validate_resolved_plan(fresh, today="2026-09-20"))

    def test_malformed_provenance_is_rejected_with_a_coded_reason(self):
        self.assertIn(
            "skip_policy",
            schema.RESOLVED_PLAN_FIELDS,
            "the skip-policy-provenance rejection this fixture waits for cannot "
            "exist while the plan carries no skip_policy",
        )
        no_hash = skip_policy()
        del no_hash["content_hash"]
        for broken in (
            skip_policy(content_hash="not-hex!"),
            skip_policy(source=""),
            no_hash,
        ):
            with self.subTest(policy=broken):
                document = self.v5_plan(skip_policy=broken)
                problems = schema.validate_resolved_plan(document, today="2026-09-20")
                self.assertTrue(
                    any(
                        problem.startswith("skip-policy-provenance:")
                        for problem in problems
                    ),
                    f"provenance names the file and its content hash; a "
                    f"snapshot that cannot say what it read excuses nothing: "
                    f"{problems}",
                )

    def test_a_profile_belongs_to_exactly_an_executing_test_cell(self):
        self.assertIn("profile", schema.CELL_FIELDS)
        document = self.v5_plan()
        executing_l1 = next(
            entry
            for entry in document["cells"]
            if entry["gate"] == "L1" and entry["execution"] == "execute"
        )
        del executing_l1["profile"]
        problems = schema.validate_resolved_plan(document, today="2026-09-20")
        self.assertTrue(
            any("profile" in problem for problem in problems),
            f"an executing test cell without its canonical profile leaves the "
            f"consumer to guess the selection: {problems}",
        )
        # The negative half: a lint cell carries no nextest profile at all.
        linting = self.v5_plan(
            cells=[cell(gate="lint", execution="execute", build=None, profile="ci")],
        )
        linting["cells"][0].pop("build", None)
        problems = schema.validate_resolved_plan(linting, today="2026-09-20")
        self.assertTrue(
            any("profile" in problem for problem in problems),
            f"a lint gate runs no nextest selection; a profile on it is a "
            f"misbinding: {problems}",
        )

    def test_the_skip_policy_codes_join_the_rejection_vocabulary(self):
        for code in ("skip-policy-cell", "skip-policy-expired", "skip-policy-provenance"):
            self.assertIn(code, schema.REJECTIONS)
        self.assertIn("skip-policy-cell", schema.contract()["vocabulary"]["rejections"])


class CellBackendsValidationTests(unittest.TestCase):
    """Version 6: an executing L2 cell names the backends its producer must prove.

    `completion.py` reads that list and nothing else, so the schema refuses the
    three shapes that would leave it guessing or bind a proof to the wrong gate.
    """

    def l2_plan(self, **cell_overrides: object) -> dict:
        return plan(
            packages=[package(tiers=["L1", "L2"], l2_backends=["tmux", "wezterm"])],
            cells=[cell(gate="L2", **cell_overrides)],
        )

    def test_the_hostable_subset_on_an_executing_l2_cell_validates(self):
        self.assertEqual([], schema.validate_resolved_plan(self.l2_plan(backends=["tmux"])))
        self.assertIs(False, schema.CELL_FIELDS["backends"])

    def test_an_executing_l2_cell_without_backends_is_malformed(self):
        problems = schema.validate_resolved_plan(self.l2_plan())
        self.assertTrue(
            any("names no required backend" in problem for problem in problems), problems
        )
        for empty in ([], "tmux"):
            with self.subTest(backends=empty):
                problems = schema.validate_resolved_plan(self.l2_plan(backends=empty))
                self.assertTrue(
                    any("non-empty list of strings" in problem for problem in problems),
                    problems,
                )

    def test_backends_on_a_non_l2_or_non_executing_cell_are_malformed(self):
        l1 = plan(cells=[cell(gate="L1", backends=["tmux"])])
        gap = plan(
            packages=[package(tiers=["L1", "L2"], l2_backends=["tmux"])],
            cells=[
                cell(
                    environment="windows-latest",
                    gate="L2",
                    execution="omit",
                    origin="none",
                    state="accepted-gap",
                    gap={"owner": "@o", "reason": "no backend", "expiry": "2027-01-31"},
                    backends=["tmux"],
                )
            ],
        )
        for label, document in (("L1", l1), ("gap", gap)):
            with self.subTest(label):
                problems = schema.validate_resolved_plan(document)
                self.assertTrue(
                    any("not an executing L2 cell" in problem for problem in problems),
                    problems,
                )

    def test_a_backend_the_package_does_not_declare_is_malformed(self):
        problems = schema.validate_resolved_plan(self.l2_plan(backends=["tmux", "kitty"]))
        self.assertTrue(
            any("'kitty'" in problem and "l2_backends" in problem for problem in problems),
            problems,
        )


class PendingHarnessTests(unittest.TestCase):
    """The harness itself, so a pending fixture cannot pass vacuously."""

    def setUp(self):
        # These assert the harness's own branching, so they must see it in its
        # normal mode even under BISCUIT_PROMOTE_PENDING.
        self.promote = pending_contracts.PROMOTE
        pending_contracts.PROMOTE = False

    def tearDown(self):
        pending_contracts.PROMOTE = self.promote

    def test_a_body_failing_for_the_recorded_reason_passes(self):
        @pending("X", "not built yet", oracle="expected marker")
        def body(_self):
            raise AssertionError("expected marker in the failure")

        body(self)

    def test_a_body_failing_for_another_reason_reports_broken_setup(self):
        @pending("X", "not built yet", oracle="expected marker")
        def body(_self):
            raise AssertionError("no such file or directory")

        with self.assertRaises(AssertionError) as caught:
            body(self)
        self.assertIn("not for the recorded reason", str(caught.exception))

    def test_a_body_that_passes_demands_promotion(self):
        @pending("X", "not built yet", oracle="expected marker")
        def body(_self):
            return None

        with self.assertRaises(ContractLanded) as caught:
            body(self)
        self.assertIn("Remove the @pending decorator", str(caught.exception))


REPORTING_FIXTURE = schema.ROOT / "scripts" / "ci" / "fixtures" / "resolved-plan" / "plan-v11-reporting.json"
#: The retired reporting generation, frozen with its `archive_guard` scope: the
#: historical-read and old-generation-refusal control.
V9_FIXTURE = schema.ROOT / "scripts" / "ci" / "fixtures" / "resolved-plan" / "plan-v9-reporting.json"
V10_FIXTURE = schema.ROOT / "scripts" / "ci" / "fixtures" / "pre-push" / "plans" / "plan-wsl-executing.json"
#: A stored plan's scan scope, in the shape the retired generations wrote.
RETIRED_GUARD_SCOPE = {"selected": True, "mode": "changed", "paths": ["alpha/src/lib.rs"], "reason": "stored"}
REPORTING_ARRAYS = tuple(schema.REPORTING_PLAN_FIELDS)
JUDGED = "2026-11-21"


def reporting_plan(version: int = 11) -> dict:
    """The version-11 fixture, rewritten as the later reporting generation `version`."""
    document = json.loads(REPORTING_FIXTURE.read_text(encoding="utf-8"))
    document["schema_version"] = version
    if version in schema.REFINED_PLAN_SCHEMA_VERSIONS:
        document.update(reductions=[])
        for record in [*document["cells"], *(row["coverage"] for row in document["reporting_requirements"])]:
            if "test_filter" in record:
                selectors = [{"binary_id": "alpha::l1", "match": "exact", "test": "reads_the_changed_fixture"}]
                record.update(
                    filter_kind="test-code", selectors=selectors, test_filter=schema.selector_filter(selectors)
                )
    return document


def v10_plan() -> dict:
    """The pre-push fixture, written at the current generation, as the version-10 plan it also is."""
    document = json.loads(V10_FIXTURE.read_text(encoding="utf-8"))
    document["schema_version"] = schema.EARLIER_PLAN_SCHEMA_VERSION
    for name in schema.REFINED_PLAN_FIELDS:
        document.pop(name, None)
    return document


def retired_plan(version: int) -> dict:
    """The version-10 fixture as a stored plan of a retired generation."""
    document = v10_plan()
    document["schema_version"] = version
    document["archive_guard"] = deepcopy(RETIRED_GUARD_SCOPE)
    return document


def requirement(document: dict, package: str, environment: str, gate: str) -> dict:
    return next(
        row
        for row in document["reporting_requirements"]
        if (row["package"], row["environment"], row["gate"]) == (package, environment, gate)
    )


class ReportingPlanValidationTests(unittest.TestCase):
    """Version 11's reporting arrays, one edit to the valid fixture per case."""

    def problems(self, document: Any, historical: bool = False) -> list[str]:
        return schema.validate_resolved_plan(document, JUDGED, historical=historical)

    def assert_refused(self, document: Any, fragment: str) -> None:
        problems = self.problems(document)
        self.assertTrue(
            any(fragment in problem for problem in problems),
            f"expected a problem naming {fragment!r}, got {problems}",
        )

    def test_the_version_11_fixture_and_older_baselines_validate(self):
        self.assertEqual([], self.problems(reporting_plan()))
        self.assertEqual([], self.problems(v10_plan()))
        v9 = json.loads(V9_FIXTURE.read_text(encoding="utf-8"))
        self.assertEqual([], self.problems(v9, historical=True))
        self.assert_refused(v9, "unknown-schema-version")

    def test_the_fixture_covers_the_reporting_shapes(self):
        document = reporting_plan()
        rows = document["reporting_requirements"]
        reporting_only = {
            entry["package"] for entry in document["packages"] if entry.get("reporting_only")
        }
        self.assertTrue(reporting_only)
        self.assertFalse({cell["package"] for cell in document["cells"]} & reporting_only)
        self.assertTrue(any(row["package"] in reporting_only for row in rows))
        self.assertTrue(any("test_filter" in row["coverage"] for row in rows))
        self.assertTrue(any((row["coverage"]["gap"] or {}).get("governed") for row in rows))
        self.assertTrue(any(row["coverage"]["companions"] for row in rows))
        self.assertTrue(document["fresh_output_guards"])
        self.assertEqual(
            ["ubuntu-latest", "macos-latest"], [entry["name"] for entry in document["environments"]]
        )
        self.assertEqual(4, len(document["reporting_environments"]))

    def test_each_array_is_required_in_version_11_and_refused_in_version_10(self):
        v8 = v10_plan()
        for name in REPORTING_ARRAYS:
            with self.subTest(field=name):
                document = reporting_plan()
                del document[name]
                self.assert_refused(document, f"missing required field '{name}'")
                older = deepcopy(v8)
                older[name] = []
                self.assert_refused(older, "which only version 11 defines")

    def test_each_array_refuses_null_a_wrong_type_and_wrong_members(self):
        for name in REPORTING_ARRAYS:
            for label, edit in (
                ("null", lambda value: None),
                ("object", lambda value: {}),
                ("one member", lambda value: value + [7]),
                ("every member", lambda value: [7, "x"]),
            ):
                with self.subTest(field=name, shape=label):
                    document = reporting_plan()
                    document[name] = edit(document[name])
                    self.assertTrue(self.problems(document))

    def test_empty_arrays_are_explicit(self):
        document = reporting_plan()
        document["fresh_output_guards"] = []
        self.assertEqual([], self.problems(document))
        for field in ("cells", "builds", "accepted_evidence", "policy_gaps", "reporting_requirements"):
            document[field] = []
        self.assertEqual([], self.problems(document))
        # Empty requirements are "none" only where the dispatch view is empty too.
        nonempty = reporting_plan()
        nonempty["reporting_requirements"] = []
        self.assert_refused(nonempty, "has no reporting requirement")
        # The dispatch table is part of the view, so the view is never empty.
        view = reporting_plan()
        view["reporting_environments"] = []
        self.assert_refused(view, "omits the dispatch environment 'macos-latest'")

    def test_a_requirement_outside_the_reporting_view_is_refused(self):
        document = reporting_plan()
        document["reporting_environments"] = [
            entry for entry in document["reporting_environments"] if entry["name"] != "windows-latest"
        ]
        self.assert_refused(document, "names an environment outside reporting_environments")
        document = reporting_plan()
        requirement(document, "alpha", "windows-latest", "L1")["package"] = "omega"
        document["reporting_requirements"].sort(
            key=lambda row: (row["package"], row["environment"], row["gate"])
        )
        self.assert_refused(document, "names a package the plan carries no record for")

    def test_duplicate_and_unsorted_requirements_are_refused(self):
        document = reporting_plan()
        rows = document["reporting_requirements"]
        rows.insert(1, deepcopy(rows[0]))
        self.assert_refused(document, "names cell ('alpha', 'macos-latest', 'L1') twice")
        document = reporting_plan()
        document["reporting_requirements"].reverse()
        self.assert_refused(document, "reporting_requirements must be sorted by cell")

    def test_unsupported_coverage_is_refused(self):
        for package, environment, gate, field, value, fragment in (
            ("alpha", "ubuntu-latest", "check", "test_filter", "test(=x)", "only an L1 row narrows"),
            ("alpha", "ubuntu-latest", "L1", "backends", ["tmux"], "which a L1 row cannot use"),
            ("alpha", "ubuntu-latest", "lint", "profile", "ci", "which a lint row cannot use"),
            ("alpha", "ubuntu-latest", "check", "dependents", None, "requires 'dependents'"),
            ("alpha", "ubuntu-latest", "L1", "mode", "archive", "require 'native-or-archive'"),
            ("delta", "wsl2-ubuntu", "L1", "mode", "native-or-archive", "require 'archive'"),
            ("alpha", "ubuntu-latest", "L1", "features", "--features extra", "features differ"),
            ("alpha", "ubuntu-latest", "L1", "build", "a1a1a1a1a1a1a1a1", "unknown field 'build'"),
        ):
            with self.subTest(field=field, gate=gate):
                document = reporting_plan()
                coverage = requirement(document, package, environment, gate)["coverage"]
                if value is None:
                    del coverage[field]
                else:
                    coverage[field] = value
                self.assert_refused(document, fragment)

    def test_a_dispatch_cell_must_agree_with_its_requirement(self):
        document = reporting_plan()
        requirement(document, "alpha", "ubuntu-latest", "L1")["coverage"]["test_filter"] = "test(=other)"
        self.assert_refused(document, "the dispatch cell's test_filter")
        document = reporting_plan()
        requirement(document, "alpha", "ubuntu-latest", "lint")["coverage"]["companions"] = []
        self.assert_refused(document, "the dispatch cell's companions")
        document = reporting_plan()
        requirement(document, "gamma", "macos-latest", "browser")["coverage"]["gap"] = None
        self.assert_refused(document, "the dispatch cell's gap")
        document = reporting_plan()
        next(
            cell for cell in document["cells"]
            if (cell["package"], cell["environment"], cell["gate"]) == ("alpha", "macos-latest", "L1")
        )["target_kinds"] = ["lib"]
        self.assert_refused(document, "the dispatch cell's target_kinds")
        document = reporting_plan()
        document["reporting_requirements"].remove(requirement(document, "alpha", "macos-latest", "check"))
        self.assert_refused(document, "cell alpha/macos-latest/check has no reporting requirement")

    def test_reporting_environments_are_unique_and_carry_the_table_verbatim(self):
        document = reporting_plan()
        document["reporting_environments"].insert(0, deepcopy(document["reporting_environments"][0]))
        self.assert_refused(document, "names environment 'macos-latest' twice")
        document = reporting_plan()
        document["reporting_environments"] = [
            entry for entry in document["reporting_environments"] if entry["name"] != "ubuntu-latest"
        ]
        self.assert_refused(document, "omits the dispatch environment 'ubuntu-latest'")
        document = reporting_plan()
        document["reporting_environments"][0]["runner"] = "elsewhere"
        self.assert_refused(document, "differs from the plan's environments record")

    def test_guard_producers_are_unique_dispatch_archive_producers(self):
        document = reporting_plan()
        document["fresh_output_guards"].append(deepcopy(document["fresh_output_guards"][-1]))
        self.assert_refused(document, "names producer 'ubuntu-latest' twice")
        document = reporting_plan()
        document["fresh_output_guards"][0]["producer"] = "nowhere-latest"
        self.assert_refused(document, "is not in the plan's environment table")
        document = reporting_plan()
        document["fresh_output_guards"][0]["producer"] = "windows-latest"
        self.assert_refused(document, "for reporting only")
        document = reporting_plan()
        document["fresh_output_guards"][1]["native"] = []
        self.assert_refused(document, "native differs")

    def test_a_reporting_only_package_holds_no_dispatch_work(self):
        document = reporting_plan()
        document["cells"].append(
            cell(package="delta", area="delta", environment="ubuntu-latest", build=None, profile=None)
        )
        self.assert_refused(document, "dispatches the reporting-only package 'delta'")
        document = reporting_plan()
        document["areas"][0]["packages"].append("delta")
        self.assert_refused(document, "selects the reporting-only package 'delta'")
        older = v10_plan()
        older["packages"][0]["reporting_only"] = True
        self.assert_refused(older, "which only a version 11 plan defines")

    def test_version_forms(self):
        for version, valid in (
            (11, True), (10, False), (9, False), (8, False), (7, False), (12, False),
            ("11", False), (11.0, False), (True, False),
        ):
            with self.subTest(version=version):
                document = reporting_plan()
                document["schema_version"] = version
                self.assertEqual(valid, not self.problems(document))
        # A version-10 label on the fixture is refused by its arrays; the
        # version-10 baseline itself is valid (above).
        older = v10_plan()
        for version, historical, valid in ((10, False, True), (10, True, True), (8, False, False), (7, False, False)):
            with self.subTest(version=version, historical=historical):
                older["schema_version"] = version
                self.assertEqual(valid, not self.problems(older, historical=historical))
        for version in (16, "11", 11.0, True):
            with self.subTest(version=version):
                document = reporting_plan()
                document["schema_version"] = version
                self.assertTrue(self.problems(document)[0].startswith("unknown-schema-version:"))

    def test_the_strict_loader_refuses_each_extension_on_the_fixture(self):
        text = REPORTING_FIXTURE.read_text(encoding="utf-8")
        self.assertEqual([], self.problems(schema.loads_strict(text)))
        self.assertEqual(reporting_plan(), schema.loads_strict(" \n\t" + text + "\n "))
        for label, edited in (
            ("root duplicate", text.replace("{", '{"schema_version": 11,', 1)),
            ("nested duplicate", text.replace('"capabilities": {', '"capabilities": {"tmux": true,', 1)),
            ("trailing", text + "{}"),
            ("nan", text.replace('"job_estimate": 8', '"job_estimate": NaN', 1)),
            ("infinity", text.replace('"job_estimate": 8', '"job_estimate": Infinity', 1)),
            ("comment", "// plan\n" + text),
        ):
            with self.subTest(label):
                self.assertNotEqual(text, edited)
                with self.assertRaises(ValueError):
                    schema.loads_strict(edited)

    def test_a_scope_receipt_reads_versions_10_and_11(self):
        document = reporting_plan()
        scope = {name: [] for name in schema.SCOPE_PROJECTION_FIELDS}
        scope["packages"] = [entry["package"] for entry in document["packages"] if not entry.get("reporting_only")]
        receipt = {
            "schema_version": schema.SCOPE_RECEIPT_SCHEMA_VERSION,
            "base": document["base"],
            "head": document["head"],
            "tree": SHA_T,
            "plan_schema_version": 11,
            "plan": document,
            "scope": scope,
        }
        self.assertEqual([], schema.validate_scope_receipt(receipt))
        receipt["plan_schema_version"] = 7
        self.assertTrue(schema.validate_scope_receipt(receipt)[0].startswith("scope-schema:"))
        receipt["plan_schema_version"] = 10
        self.assertIn("the receipt declares generation 10", schema.validate_scope_receipt(receipt)[0])


class MaintenanceGenerationTests(unittest.TestCase):
    """The maintenance shapes are defined from version 12 on.

    Each shape validates on the current generation; every earlier generation,
    the readable generations 10 and 11 and the historical 7, 8, and 9, refuses
    it by generation before the field set, located at the record that carries
    it. `evidence-client`'s `plan_contract::maintenance_generations` pins the
    same texts.
    """

    GAP = {
        "capability": "cargo_toolchain", "governed": True, "policy": ".github/ci/environments.json",
        "owner": "@o", "reason": "no Rust toolchain in the guest", "expiry": "2027-01-31",
    }
    COMPONENTS = {"maintenance": "a" * 64, "ordinary": "b" * 64}
    DEFINES = "which no version before 12 defines"

    def companion_only(self, version: int = schema.RESOLVED_PLAN_SCHEMA_VERSION) -> dict:
        """The fixture's L1 cell as a companion-only cell with one maintenance attachment and a Cargo gap."""
        document = plan(schema_version=version)
        entry = document["cells"][0]
        for name in ("build", "profile"):
            entry.pop(name, None)
        entry.update(
            target_kinds=[], compile_coverage_from="", reusable=False, companions_only=True,
            companions=[{
                "name": "sweep", "recipe": "bash scripts/sweep-tests.sh", "environment": "ubuntu-latest",
                "counts": None, "counts_reason": "a maintenance suite reports one result per listed case",
                "maintenance": {"cases": ["space_above_floor"], "inputs": ["scripts/sweep.sh"]},
            }],
            cargo_gap=dict(self.GAP),
        )
        document["builds"] = []
        return document

    def anchored(self, version: int = schema.RESOLVED_PLAN_SCHEMA_VERSION) -> dict:
        """A coverage anchor whose claudine/L1 required cell carries components."""
        required = [
            {"package": "claudine", "gate": "L1", "contract": schema.component_contract(self.COMPONENTS),
             "components": dict(self.COMPONENTS)},
            {"package": "sniff", "gate": "L1", "contract": CONTRACT_B},
        ]
        coverage = [{"package": "claudine", "gate": "L1", "selected": dict(self.COMPONENTS), "inherited": {}}]
        row = coverage_anchor(required_cells=required, component_coverage=coverage)
        return plan(schema_version=version, coverage_anchors=[row])

    def test_the_current_generation_admits_each_shape(self):
        self.assertEqual([], schema.validate_resolved_plan(self.companion_only(), JUDGED))
        self.assertEqual([], schema.validate_resolved_plan(self.anchored(), JUDGED))

    def test_an_earlier_generation_refuses_each_cell_shape_by_generation(self):
        for version, historical in ((10, False), (8, True)):
            with self.subTest(version=version):
                document = self.companion_only(version)
                if historical:
                    document["archive_guard"] = deepcopy(RETIRED_GUARD_SCOPE)
                self.assertEqual(
                    [
                        f"malformed-receipt: resolved plan version {version} cell claudine/ubuntu-latest/L1 "
                        f"carries companions_only, {self.DEFINES}",
                        f"malformed-receipt: resolved plan version {version} cell claudine/ubuntu-latest/L1 "
                        f"companions[0] carries maintenance, {self.DEFINES}",
                        f"malformed-receipt: resolved plan version {version} cell claudine/ubuntu-latest/L1 "
                        f"carries cargo_gap, {self.DEFINES}",
                    ],
                    schema.validate_resolved_plan(document, JUDGED, historical=historical),
                )

    def test_an_earlier_generation_refuses_each_anchor_shape_by_generation(self):
        self.assertEqual(
            [
                "malformed-receipt: resolved plan version 10 coverage anchor wsl2-ubuntu required cell "
                f"claudine/L1 carries components, {self.DEFINES}",
                f"malformed-receipt: resolved plan version 10 coverage anchor wsl2-ubuntu carries "
                f"component_coverage, {self.DEFINES}",
            ],
            schema.validate_resolved_plan(self.anchored(10), JUDGED),
        )

    def test_an_earlier_reporting_generation_refuses_each_row_shape_by_generation(self):
        document = reporting_plan()
        self.assertEqual(11, document["schema_version"])
        row = next(row for row in document["reporting_requirements"] if row["gate"] == "L1")
        row["coverage"]["companions_only"] = True
        row["coverage"]["cargo_gap"] = dict(self.GAP)
        where = f"reporting requirement {row['package']}/{row['environment']}/L1 coverage"
        self.assertEqual(
            [
                f"malformed-receipt: resolved plan version 11 {where} carries companions_only, {self.DEFINES}",
                f"malformed-receipt: resolved plan version 11 {where} carries cargo_gap, {self.DEFINES}",
            ],
            schema.validate_resolved_plan(document, JUDGED),
        )

    def test_a_companion_only_lint_cell_is_as_old_as_version_7(self):
        # Only the L1 meaning of `companions_only` is new.
        companion = {"name": "archive-path-guard", "recipe": "x", "environment": "ubuntu-latest"}
        lint = schema._maintenance_generation_problems(
            {"cells": [{"gate": "lint", "companions_only": True, "companions": [companion]}]}, 10
        )
        self.assertEqual([], lint)

    def test_the_shape_table_is_the_contract_artifacts(self):
        shipped = json.loads(schema.CONTRACT_PATH.read_text(encoding="utf-8"))["resolved_plan"]
        self.assertEqual(
            {location: list(members) for location, members in schema.MAINTENANCE_PLAN_SHAPES.items()},
            shipped["maintenance_shapes"],
        )
        self.assertEqual([12, 13, 14, 15], shipped["maintenance_schema_versions"])
        self.assertEqual([11, 13, 15], shipped["reporting_schema_versions"])


class RefinedPlanTests(unittest.TestCase):
    """The change-aware members, one edit of a valid plan per case.

    `evidence-client`'s `plan_contract::refined_generations` replays the same
    file, so the two validators cannot differ on a case or in its text.
    """

    CASES = schema.ROOT / "scripts" / "ci" / "fixtures" / "resolved-plan" / "refined-plan-cases.json"

    @staticmethod
    def edited(document: dict, edits: list[dict]) -> dict:
        document = deepcopy(document)
        for edit in edits:
            *path, last = edit["at"].split("/")[1:]
            parent: Any = document
            for token in path:
                parent = parent[int(token)] if isinstance(parent, list) else parent[token]
            if edit["op"] == "remove":
                del parent[last]
            else:
                parent[int(last) if isinstance(parent, list) else last] = edit["value"]
        return document

    def test_each_case_is_judged_as_the_shared_file_states(self):
        fixture = schema.loads_strict(self.CASES.read_text(encoding="utf-8"))
        self.assertEqual([], fixture["cases"][0]["edits"], "the first case is the unedited control")
        for case in fixture["cases"]:
            with self.subTest(case["name"]):
                self.assertEqual(
                    case["problems"],
                    schema.validate_resolved_plan(self.edited(fixture["plan"], case["edits"]), fixture["judged"]),
                )

    def test_the_shape_table_is_the_contract_artifacts(self):
        shipped = json.loads(schema.CONTRACT_PATH.read_text(encoding="utf-8"))["resolved_plan"]
        self.assertEqual(
            {location: list(members) for location, members in schema.REFINED_PLAN_SHAPES.items()},
            shipped["refined_shapes"],
        )
        self.assertEqual([14, 15], shipped["refined_schema_versions"])

    def test_a_filter_is_escaped_for_the_matcher_that_reads_it(self):
        name = "f(x), y\\z/w.v"
        self.assertEqual(
            r"(binary_id(=a) & (test(=f(x\)\, y\\z/w.v) | test(/^f\(x\), y\\z\/w\.v::/)))",
            schema.selector_filter([{"binary_id": "a", "match": "family", "test": name}]),
        )


class PlanGenerationMatrixTests(unittest.TestCase):
    """The plan generation at the public readers, one input mutated per case.

    Versions 10 and 11 are versions 8 and 9 without the archive-path guard's
    scan scope, 12 and 13 are 10 and 11 with the maintenance shapes, and 14 and
    15 are 12 and 13 with the change-aware members. A current reader refuses
    the retired generations by version before it reads a field; a historical read admits them only with the field
    they always carried. Controls are the real fixtures.
    """

    #: Present but not a current generation: each is refused by version.
    INVALID = (None, "10", True, 10.0, 8, 9, 16)

    def current(self) -> list[tuple[str, dict]]:
        return [
            ("version 10", plan(schema_version=schema.EARLIER_PLAN_SCHEMA_VERSION)),
            ("version 11", reporting_plan()),
            ("version 12", plan(schema_version=schema.PREDECESSOR_PLAN_SCHEMA_VERSION)),
            ("version 13", reporting_plan(schema.PREDECESSOR_REPORTING_PLAN_SCHEMA_VERSION)),
            ("version 14", plan()),
            ("version 15", reporting_plan(schema.REPORTING_PLAN_SCHEMA_VERSION)),
        ]

    def test_the_controls_validate(self):
        for label, document in self.current():
            with self.subTest(label):
                self.assertEqual([], schema.validate_resolved_plan(document, JUDGED))

    def test_a_missing_generation_uses_the_required_field_diagnostic(self):
        for label, document in self.current():
            with self.subTest(label):
                del document["schema_version"]
                self.assertIn(
                    "malformed-receipt: resolved plan is missing required field 'schema_version'",
                    schema.validate_resolved_plan(document, JUDGED),
                )

    def test_a_present_invalid_generation_is_an_unknown_version_alone(self):
        for label, document in self.current():
            for version in self.INVALID:
                with self.subTest(label, version=version):
                    document["schema_version"] = version
                    problems = schema.validate_resolved_plan(document, JUDGED)
                    self.assertEqual(1, len(problems), problems)
                    self.assertTrue(problems[0].startswith("unknown-schema-version:"), problems)

    def test_the_generation_refusal_wins_over_a_retired_shape(self):
        # A real retired plan carries `archive_guard` and may lack a field a
        # current generation requires; naming either would send the reader
        # after a corrupt document when the answer is that the tool moved on.
        for version in (8, 9):
            with self.subTest(version=version):
                document = (
                    json.loads(V9_FIXTURE.read_text(encoding="utf-8")) if version == 9 else retired_plan(8)
                )
                self.assertIn("archive_guard", document)
                del document["skip_policy"]
                self.assertEqual(
                    [
                        f"unknown-schema-version: resolved plan is version {version}, this tool "
                        "writes 14 and reads 10, 11, 12, 13, 14, 15"
                    ],
                    schema.validate_resolved_plan(document, JUDGED),
                )

    def test_a_current_plan_carrying_the_retired_scope_is_refused(self):
        for label, document in self.current():
            for historical in (False, True):
                with self.subTest(label, historical=historical):
                    document["archive_guard"] = deepcopy(RETIRED_GUARD_SCOPE)
                    self.assertIn(
                        "malformed-receipt: resolved plan has unknown field 'archive_guard'",
                        schema.validate_resolved_plan(document, JUDGED, historical=historical),
                    )

    def test_a_historical_read_admits_each_retired_generation_with_its_scope(self):
        stored = {7: retired_plan(7), 8: retired_plan(8), 9: json.loads(V9_FIXTURE.read_text(encoding="utf-8"))}
        for version, document in stored.items():
            with self.subTest(version=version):
                self.assertEqual([], schema.validate_resolved_plan(document, JUDGED, historical=True))
                # Its content is never interpreted, so any stored shape is read.
                document["archive_guard"] = {"selected": "never read"}
                self.assertEqual([], schema.validate_resolved_plan(document, JUDGED, historical=True))
                del document["archive_guard"]
                self.assertEqual(
                    ["malformed-receipt: resolved plan is missing required field 'archive_guard'"],
                    schema.validate_resolved_plan(document, JUDGED, historical=True),
                )

    def test_historical_9_still_requires_its_reporting_arrays_and_8_refuses_them(self):
        for name in REPORTING_ARRAYS:
            with self.subTest(field=name):
                document = json.loads(V9_FIXTURE.read_text(encoding="utf-8"))
                del document[name]
                self.assertIn(
                    f"malformed-receipt: resolved plan is missing required field '{name}'",
                    schema.validate_resolved_plan(document, JUDGED, historical=True),
                )
                older = retired_plan(8)
                older[name] = []
                problems = schema.validate_resolved_plan(older, JUDGED, historical=True)
                self.assertTrue(any("which only version 11 defines" in p for p in problems), problems)

    def receipt(self, document: dict, carried: Any) -> dict:
        scope = {name: [] for name in schema.SCOPE_PROJECTION_FIELDS}
        scope["packages"] = [entry["package"] for entry in document["packages"] if not entry.get("reporting_only")]
        return {
            "schema_version": schema.SCOPE_RECEIPT_SCHEMA_VERSION,
            "base": document["base"],
            "head": document["head"],
            "tree": SHA_T,
            "plan_schema_version": carried,
            "plan": document,
            "scope": scope,
        }

    def test_a_scope_receipt_reads_only_a_current_carried_generation(self):
        for label, document in self.current():
            with self.subTest(label):
                self.assertEqual(
                    [], schema.validate_scope_receipt(self.receipt(document, document["schema_version"]))
                )
            for carried in self.INVALID:
                with self.subTest(label, carried=carried):
                    problems = schema.validate_scope_receipt(self.receipt(document, carried))
                    self.assertEqual(1, len(problems), problems)
                    self.assertTrue(problems[0].startswith("scope-schema:"), problems)

    def test_a_scope_receipt_of_a_retired_generation_misses_as_written(self):
        # The live migration case: the previous planner's receipt carries its
        # own plan, `archive_guard` and all. One `scope-schema` miss, and the
        # document is refused as found rather than rewritten.
        for version in (8, 9):
            with self.subTest(version=version):
                document = (
                    json.loads(V9_FIXTURE.read_text(encoding="utf-8")) if version == 9 else retired_plan(8)
                )
                receipt = self.receipt(document, version)
                before = schema.canonical(receipt)
                problems = schema.validate_scope_receipt(receipt)
                self.assertEqual(1, len(problems), problems)
                self.assertTrue(problems[0].startswith("scope-schema:"), problems)
                self.assertEqual(before, schema.canonical(receipt))



#: The verifier's typed disposition as a plan cell carries it.
BLOCKING = {
    "kind": "failure",
    "reason": "a later qualifying failure that no passing retry supersedes",
    "references": [{"identifier": "obs-1", "source": "r2:rb/main/claudine#obs-1"}],
}


class BlockingEvidenceValidationTests(unittest.TestCase):
    """`blocking_evidence`, amended into versions 10 and 11 as an optional cell field."""

    def known_failure(self, **overrides: object) -> dict:
        fields: dict[str, object] = {
            "execution": "omit", "origin": "local", "state": "known-failure", "build": None,
            "failure_reason": BLOCKING["reason"], "blocking_evidence": deepcopy(BLOCKING),
        }
        return cell(**{**fields, **overrides})

    def conflict(self) -> dict:
        return cell(blocking_evidence={**deepcopy(BLOCKING), "kind": "conflict"})

    def problems(self, *cells: dict) -> list[str]:
        return schema.validate_resolved_plan(plan(cells=list(cells)), JUDGED)

    def test_the_shared_validator_refuses_every_shape_once(self):
        keys = ("package", "environment", "gate")
        good = {"package": "claudine", "environment": "ubuntu-latest", "gate": "L1", **deepcopy(BLOCKING)}
        self.assertEqual([], schema.blocking_evidence_problems("f /0", good, keys))
        reference = BLOCKING["references"][0]
        cases = {
            "not an object": [],
            "absent key": {name: value for name, value in good.items() if name != "package"},
            "absent references": {name: value for name, value in good.items() if name != "references"},
            "null reason": {**good, "reason": None},
            "null kind": {**good, "kind": None},
            "wrong type reason": {**good, "reason": 1},
            "unknown kind": {**good, "kind": "pass"},
            "empty reason": {**good, "reason": " "},
            "wrong type references": {**good, "references": "obs-1"},
            "empty references": {**good, "references": []},
            "one bad element": {**good, "references": [reference, {"identifier": "", "source": "x"}]},
            "all bad elements": {**good, "references": [1, None]},
            "repeated reference": {**good, "references": [reference, dict(reference)]},
            "unknown member": {**good, "outcome": "fail"},
            "unknown reference member": {**good, "references": [{**reference, "rank": 0}]},
        }
        for label, value in cases.items():
            with self.subTest(label):
                problems = schema.blocking_evidence_problems("f /0", value, keys)
                self.assertTrue(problems, label)
                self.assertTrue(all(problem.startswith("f /0") for problem in problems), problems)
        self.assertEqual(2, len(schema.blocking_evidence_problems("f /0", cases["all bad elements"], keys)))

    def test_a_typed_known_failure_and_a_conflict_validate_in_both_generations(self):
        self.assertEqual([], self.problems(self.known_failure()))
        self.assertEqual([], self.problems(self.conflict()))
        document = reporting_plan()
        executing = next(entry for entry in document["cells"] if entry["execution"] == "execute")
        executing["blocking_evidence"] = {**deepcopy(BLOCKING), "kind": "conflict"}
        self.assertEqual([], schema.validate_resolved_plan(document, JUDGED))

    def test_a_disposition_must_match_its_cell(self):
        legacy = {
            "package": "claudine", "environment": "ubuntu-latest", "gate": "L1", "outcome": "fail",
            "origin": "local", "reason": BLOCKING["reason"],
            "evidence": {"ref": "r2:rb/main/claudine#obs-1", "observation": "obs-1", "commit": SHA_B},
        }
        cases = {
            "failure on an executing cell": (cell(blocking_evidence=deepcopy(BLOCKING)), "is not a known failure"),
            "conflict on an omitted cell": (
                self.known_failure(blocking_evidence={**deepcopy(BLOCKING), "kind": "conflict"}),
                "does not execute",
            ),
            "both forms": (self.known_failure(evidence=legacy), "both evidence and blocking_evidence"),
            "reason drift": (self.known_failure(failure_reason="another"), "must match its blocking_evidence"),
            "null": (self.known_failure(blocking_evidence=None), "blocking_evidence must be an object"),
            "no references": (
                self.known_failure(blocking_evidence={**deepcopy(BLOCKING), "references": []}),
                "blocking_evidence/references must be a nonempty list",
            ),
            "executing known failure": (
                self.known_failure(execution="execute", origin="ci", build=BUILD_KEY, profile="ci"),
                "known failure must omit",
            ),
        }
        for label, (entry, fragment) in cases.items():
            with self.subTest(label):
                problems = self.problems(entry)
                self.assertTrue(any(fragment in problem for problem in problems), problems)
                self.assertTrue(all(problem.startswith("malformed-receipt:") for problem in problems), problems)
        # The legacy locator form is unchanged.
        legacy_cell = cell(
            execution="omit", origin="local", state="known-failure", build=None,
            failure_reason=BLOCKING["reason"], evidence=legacy,
        )
        self.assertEqual([], self.problems(legacy_cell))

    def test_historical_plans_validate_unchanged_and_refuse_the_amendment(self):
        stored = {7: retired_plan(7), 8: retired_plan(8), 9: json.loads(V9_FIXTURE.read_text(encoding="utf-8"))}
        for version, document in stored.items():
            with self.subTest(version=version):
                self.assertEqual([], schema.validate_resolved_plan(document, JUDGED, historical=True))
                executing = next(entry for entry in document["cells"] if entry["execution"] == "execute")
                executing["blocking_evidence"] = {**deepcopy(BLOCKING), "kind": "conflict"}
                self.assertIn(
                    f"malformed-receipt: cell {executing['package']}/{executing['environment']}/"
                    f"{executing['gate']} carries blocking_evidence, which no version before 10 defines",
                    schema.validate_resolved_plan(document, JUDGED, historical=True),
                )


class ReleaseComparisonValidationTests(unittest.TestCase):
    """`validate_resolved_plan`'s check of the optional `release_comparison`.

    One valid control per outcome, then one malformed field per case. Every
    case is asserted by the field it names, so a case that fails for some
    other reason is not mistaken for coverage.
    """

    TODAY = "2026-09-20"
    TREE_A, TREE_B = "d" * 40, "e" * 40

    def verdict(self, outcome: str = "conforming", **changes: object) -> dict:
        conforming = outcome == "conforming"
        document = {
            "schema_version": 1, "base": SHA_A, "head": SHA_B, "base_tree": self.TREE_A,
            "head_tree": self.TREE_B, "outcome": outcome,
            "packages": [
                {"name": "alpha", "manifest": "alpha/Cargo.toml", "changelog": "alpha/CHANGELOG.md",
                 "from": "0.1.0", "to": "0.1.1"},
                {"name": "beta", "manifest": "beta/Cargo.toml", "changelog": "beta/CHANGELOG.md",
                 "from": "1.0.0", "to": "1.1.0"},
            ] if conforming else [],
            "paths": ["Cargo.lock", "alpha/CHANGELOG.md", "alpha/Cargo.toml"],
            "violations": [] if conforming else [
                {"path": "alpha/src/lib.rs", "code": "unsupported-path", "detail": "outside the edit"}
            ],
        }
        document.update(changes)
        return document

    def comparison(self, outcome: str = "conforming", **changes: object) -> dict:
        document: dict = {
            "head": SHA_B, "outcome": outcome, "pr": 8, "base": SHA_A, "applied_environments": [],
        }
        if outcome == "conforming":
            document.update(reason="verified", verdict=self.verdict(),
                            applied_environments=["macos-latest", "ubuntu-latest"])
        elif outcome == "rejected":
            document.update(reason="guard-rejected", verdict=self.verdict("rejected"))
        else:
            document.update(reason="stale-base")
        document.update(changes)
        return {key: value for key, value in document.items() if value is not ABSENT}

    def problems(self, comparison: object) -> list[str]:
        document = DirectExecutionSchemaOracleTests("test_version_14_is_the_plans_schema_and_the_receipts_do_not_move").v5_plan()
        document["release_comparison"] = comparison
        return schema.validate_resolved_plan(document, today=self.TODAY)

    def assert_refused(self, comparison: object, fragment: str) -> None:
        problems = self.problems(comparison)
        self.assertTrue(any("release_comparison" in p and fragment in p for p in problems),
                        f"expected a release_comparison problem naming {fragment!r}: {problems}")

    def test_each_valid_shape_and_an_absent_field_are_admitted(self) -> None:
        plan = DirectExecutionSchemaOracleTests("test_version_14_is_the_plans_schema_and_the_receipts_do_not_move").v5_plan()
        self.assertEqual([], schema.validate_resolved_plan(plan, today=self.TODAY), "absent")
        for name, comparison in {
            "conforming": self.comparison(),
            "conforming, nothing narrowed": self.comparison(applied_environments=[]),
            "guard-rejected": self.comparison("rejected"),
            "package-selection": self.comparison("rejected", reason="package-selection", verdict=self.verdict()),
            "changelog-input": self.comparison("rejected", reason="changelog-input", verdict=self.verdict(),
                                               path="beta/CHANGELOG.md"),
            "unavailable with its pull request": self.comparison("unavailable"),
            "unavailable without a pull request": self.comparison("unavailable", pr=ABSENT, base=ABSENT,
                                                                  reason="association-mismatch"),
            "rejected violation without a path": self.comparison("rejected", verdict=self.verdict(
                "rejected", violations=[{"path": "", "code": "no-version-bump", "detail": "none"}])),
        }.items():
            with self.subTest(name):
                self.assertEqual([], self.problems(comparison))

    def test_the_field_itself_is_an_object_when_present(self) -> None:
        for value in (None, [], "conforming", 1):
            with self.subTest(value=value):
                self.assert_refused(value, "must be an object")

    def test_required_and_unknown_fields(self) -> None:
        for name in ("head", "outcome", "reason", "applied_environments"):
            with self.subTest(missing=name):
                self.assert_refused(self.comparison(**{name: ABSENT}), f"missing required field '{name}'")
        self.assert_refused(self.comparison(notes="x"), "unknown field 'notes'")
        for name in ("pr", "base", "verdict"):
            for outcome in ("conforming", "rejected"):
                with self.subTest(outcome=outcome, missing=name):
                    self.assert_refused(self.comparison(outcome, **{name: ABSENT}), f"must carry {name}")

    def test_head_binds_the_plan(self) -> None:
        for value, fragment in ((None, "not a full Git object ID"), ("b" * 39, "not a full Git object ID"),
                                (SHA_A, "differs from the plan's head")):
            with self.subTest(head=value):
                self.assert_refused(self.comparison(head=value), fragment)

    def test_outcome_and_reason_vocabularies(self) -> None:
        for value in (None, "", "verified", "error", ["conforming"]):
            with self.subTest(outcome=value):
                self.assert_refused(self.comparison(outcome=value), "outcome")
        for outcome, reasons in schema.RELEASE_COMPARISON_REASONS.items():
            for reason in sorted({r for rs in schema.RELEASE_COMPARISON_REASONS.values() for r in rs} - set(reasons)):
                with self.subTest(outcome=outcome, reason=reason):
                    self.assert_refused(self.comparison(outcome, reason=reason), "reason")
        for value in (None, "", 7):
            with self.subTest(reason=value):
                self.assert_refused(self.comparison(reason=value), "reason")

    def test_pr_base_and_path_shapes(self) -> None:
        for value in (None, 0, -1, True, "8", 8.0):
            with self.subTest(pr=value):
                self.assert_refused(self.comparison(pr=value), "pr must be a positive integer")
        for value in (None, "", "a" * 39, "A" * 40):
            with self.subTest(base=value):
                self.assert_refused(self.comparison(base=value), "base")
        self.assert_refused(self.comparison("rejected", reason="changelog-input", verdict=self.verdict()),
                            "path exactly on changelog-input")
        self.assert_refused(self.comparison(path="alpha/CHANGELOG.md"), "path exactly on changelog-input")
        for value, fragment in ((None, "repository path"), ("", "repository path"),
                                ("/alpha/CHANGELOG.md", "repository path"),
                                ("gamma/CHANGELOG.md", "not a released package's changelog")):
            with self.subTest(path=value):
                self.assert_refused(self.comparison("rejected", reason="changelog-input", verdict=self.verdict(),
                                                    path=value), fragment)

    def test_applied_environments_require_a_conforming_result_in_the_plan(self) -> None:
        for value, fragment in ((None, "list of strings"), ("ubuntu-latest", "list of strings"),
                                ([1], "list of strings"),
                                (["ubuntu-latest", "macos-latest"], "sorted and distinct"),
                                (["ubuntu-latest", "ubuntu-latest"], "sorted and distinct"),
                                (["nowhere"], "unplanned environment")):
            with self.subTest(applied=value):
                self.assert_refused(self.comparison(applied_environments=value), fragment)
        for outcome in ("rejected", "unavailable"):
            with self.subTest(outcome=outcome):
                self.assert_refused(self.comparison(outcome, applied_environments=["ubuntu-latest"]),
                                    f"applies an {outcome} comparison")

    def test_the_verdict_is_present_exactly_when_decided_and_matches_the_outcome(self) -> None:
        self.assert_refused(self.comparison("unavailable", verdict=self.verdict()), "must not carry a verdict")
        self.assert_refused(self.comparison("unavailable", verdict=None), "must not carry a verdict")
        for value in (None, [], "conforming"):
            with self.subTest(verdict=value):
                self.assert_refused(self.comparison(verdict=value), "verdict must be an object")
        self.assert_refused(self.comparison(verdict=self.verdict("rejected")), "verified needs a conforming verdict")
        self.assert_refused(self.comparison("rejected", verdict=self.verdict()),
                            "guard-rejected needs a rejected verdict")
        self.assert_refused(self.comparison("rejected", reason="package-selection"),
                            "package-selection needs a conforming verdict")
        for name, value in (("head", SHA_T), ("base", SHA_T)):
            with self.subTest(binding=name):
                self.assert_refused(self.comparison(verdict=self.verdict(**{name: value})),
                                    "verdict compares other commits")

    def test_the_verdict_shape(self) -> None:
        package = self.verdict()["packages"][0]
        violation = self.verdict("rejected")["violations"][0]
        cases = [
            ({"schema_version": ABSENT}, "missing required field 'schema_version'"),
            ({"notes": "x"}, "unknown field 'notes'"),
            ({"schema_version": 2}, "schema_version must be 1"),
            ({"schema_version": True}, "schema_version must be 1"),
            ({"base_tree": "tree"}, "base_tree"),
            ({"head_tree": None}, "head_tree"),
            ({"outcome": "error"}, "outcome"),
            ({"packages": None}, "packages must be a list"),
            ({"packages": []}, "must name packages and paths"),
            ({"packages": [package, package]}, "sorted by distinct name"),
            ({"packages": list(reversed(self.verdict()["packages"]))}, "sorted by distinct name"),
            ({"packages": [{k: v for k, v in package.items() if k != "to"}]}, "missing required field 'to'"),
            ({"packages": [{**package, "extra": "x"}]}, "unknown field 'extra'"),
            ({"packages": [{**package, "from": ""}]}, "must hold non-empty strings"),
            ({"packages": ["alpha"]}, "package must be an object"),
            ({"paths": None}, "paths must be a list of non-empty strings"),
            ({"paths": [""]}, "paths must be a list of non-empty strings"),
            ({"paths": []}, "must name packages and paths"),
            ({"paths": ["b", "a"]}, "paths must be sorted and distinct"),
            ({"paths": ["a", "a"]}, "paths must be sorted and distinct"),
            ({"violations": None}, "violations must be a list"),
            ({"violations": [violation]}, "no violation"),
        ]
        for changes, fragment in cases:
            verdict = {key: value for key, value in self.verdict(**changes).items() if value is not ABSENT}
            with self.subTest(changes=changes):
                self.assert_refused(self.comparison(verdict=verdict), fragment)
        for changes, fragment in (
            ({"violations": []}, "must locate a violation"),
            ({"violations": [{**violation, "code": ""}]}, "must hold a path, code, and detail"),
            ({"violations": [{**violation, "path": None}]}, "must hold a path, code, and detail"),
            ({"violations": [{k: v for k, v in violation.items() if k != "detail"}]},
             "missing required field 'detail'"),
            ({"violations": [{**violation, "path": "z"}, violation]}, "violations must be sorted"),
        ):
            with self.subTest(changes=changes):
                self.assert_refused(self.comparison("rejected", verdict=self.verdict("rejected", **changes)),
                                    fragment)

    def test_the_contract_carries_the_reason_vocabulary(self) -> None:
        shipped = json.loads(schema.CONTRACT_PATH.read_text(encoding="utf-8"))["resolved_plan"]
        self.assertIs(False, shipped["document"]["release_comparison"], "optional")
        self.assertEqual(
            {outcome: list(reasons) for outcome, reasons in schema.RELEASE_COMPARISON_REASONS.items()},
            shipped["release_comparison_reasons"],
        )
        self.assertEqual(schema.RELEASE_VERDICT_FIELDS, shipped["release_verdict"])


#: A field a test case removes rather than sets.
ABSENT = object()


MAINTENANCE_CELL = "repo-deps/ubuntu-latest/L1"


def maintenance_record(gate: str = "L1", cases: tuple[str, ...] = ("alpha", "beta")) -> dict:
    """A plan companion record carrying a maintenance attachment."""
    return {
        "name": "sweep",
        "recipe": "bash scripts/sweep-tests.sh" if gate == "L1" else "bash -n scripts/sweep.sh",
        "environment": "ubuntu-latest",
        "counts": None,
        "counts_reason": "a maintenance suite reports one result per listed case",
        "maintenance": {"cases": list(cases) if gate == "L1" else [], "inputs": ["scripts/sweep.sh"]},
    }


def maintenance_result(record: dict, cell: str = MAINTENANCE_CELL, **overrides: object) -> dict:
    """The passing result the runner writes for `record`."""
    if record["maintenance"]["cases"]:
        cases = {case: {"outcome": "pass", "duration_s": 0.5} for case in record["maintenance"]["cases"]}
        result: dict = {
            "outcome": "success",
            "duration_s": 1.0,
            "cell": cell,
            "identity": schema.companion_identity(record),
            "counts": {"total": len(cases), "passed": len(cases), "failed": 0, "skipped": 0, "errored": 0},
            "cases": cases,
        }
    else:
        result = {
            "outcome": "success",
            "duration_s": 0.1,
            "cell": cell,
            "identity": schema.companion_identity(record),
            "reason": schema.MAINTENANCE_SYNTAX_REASON,
        }
    result.update(overrides)
    return result


class MaintenanceResultValidationTests(unittest.TestCase):
    """The one shared reader of a maintenance result entry and case listing.

    Every result reader (completion, receipt recording) calls these, so the
    input robustness matrix is pinned here once; callers test only wiring.
    """

    def problems(self, result: object, gate: str = "L1", record: dict | None = None) -> list[str]:
        record = record or maintenance_record(gate)
        cell = MAINTENANCE_CELL if gate == "L1" else "repo-deps/ubuntu-latest/lint"
        return schema.maintenance_result_problems("companions.json suite sweep", result, cell, record, gate)

    def assertRefused(self, problems: list[str], code: str, fragment: str) -> None:
        self.assertTrue(problems, "a refused result must say why")
        self.assertTrue(
            any(problem.startswith(f"{code}:") and fragment in problem for problem in problems),
            f"expected a {code} problem naming {fragment!r}, got {problems}",
        )
        self.assertTrue(all("companions.json suite sweep" in problem for problem in problems), problems)

    def test_the_runners_passing_l1_and_lint_results_are_accepted(self) -> None:
        self.assertEqual([], self.problems(maintenance_result(maintenance_record())))
        lint = maintenance_record("lint")
        self.assertEqual(
            [], self.problems(maintenance_result(lint, "repo-deps/ubuntu-latest/lint"), "lint", lint)
        )

    def test_absent_null_and_wrong_container_results_are_refused(self) -> None:
        for value in (None, [], "success", 1, True):
            with self.subTest(value=value):
                self.assertRefused(self.problems(value), "completion-companion-incomplete", "no result object")

    def test_missing_and_unknown_fields_are_refused(self) -> None:
        for name in ("outcome", "duration_s", "cell", "identity", "counts", "cases"):
            result = maintenance_result(maintenance_record())
            del result[name]
            with self.subTest(missing=name):
                self.assertRefused(self.problems(result), "completion-companion-incomplete", f"missing '{name}'")
        extra = maintenance_result(maintenance_record(), extra=1)
        self.assertRefused(self.problems(extra), "completion-companion-incomplete", "unknown field 'extra'")

    def test_another_cell_or_identity_is_refused(self) -> None:
        record = maintenance_record()
        self.assertRefused(
            self.problems(maintenance_result(record, cell="repo-deps/macos-latest/L1")),
            "completion-companion-incomplete",
            "names cell 'repo-deps/macos-latest/L1'",
        )
        self.assertRefused(
            self.problems(maintenance_result(record, identity="0" * 64)),
            "completion-companion-incomplete",
            "names identity",
        )
        # A record the plan carries with other cases is another invocation.
        other = maintenance_record(cases=("alpha", "gamma"))
        self.assertRefused(
            self.problems(maintenance_result(record), record=other), "completion-companion-incomplete", "names identity"
        )

    def test_wrong_types_and_bad_elements_are_refused(self) -> None:
        record = maintenance_record()
        cases = {
            "empty cases": ({"cases": {}}, "nonempty object"),
            "list cases": ({"cases": ["alpha", "beta"]}, "nonempty object"),
            "null case": ({"cases": {"alpha": None, "beta": {"outcome": "pass", "duration_s": 0}}}, "case alpha must be"),
            "case extra field": (
                {"cases": {"alpha": {"outcome": "pass", "duration_s": 0, "x": 1}, "beta": {"outcome": "pass", "duration_s": 0}}},
                "case alpha must be",
            ),
            "bad case outcome": (
                {"cases": {"alpha": {"outcome": "ok", "duration_s": 0}, "beta": {"outcome": "pass", "duration_s": 0}}},
                "case alpha outcome 'ok'",
            ),
            "negative duration": ({"duration_s": -1}, "duration_s must be"),
            "boolean duration": ({"duration_s": True}, "duration_s must be"),
            "bad outcome": ({"outcome": "passed"}, "outcome 'passed'"),
            "counts null": ({"counts": None}, "counts must be exactly"),
            "counts as float": (
                {"counts": {"total": 2.0, "passed": 2, "failed": 0, "skipped": 0, "errored": 0}},
                "counts must be exactly",
            ),
            "counts missing field": ({"counts": {"total": 2, "passed": 2, "failed": 0, "skipped": 0}}, "counts must be exactly"),
        }
        for label, (overrides, fragment) in cases.items():
            with self.subTest(label):
                self.assertRefused(
                    self.problems(maintenance_result(record, **overrides)), "completion-companion-incomplete", fragment
                )

    def test_a_missing_or_extra_case_is_refused(self) -> None:
        record = maintenance_record()
        missing = maintenance_result(
            record,
            cases={"alpha": {"outcome": "pass", "duration_s": 0}},
            counts={"total": 1, "passed": 1, "failed": 0, "skipped": 0, "errored": 0},
        )
        self.assertRefused(self.problems(missing), "completion-companion-incomplete", "no result for planned case beta")
        extra = maintenance_result(record)
        extra["cases"]["gamma"] = {"outcome": "pass", "duration_s": 0}
        extra["counts"] = {"total": 3, "passed": 3, "failed": 0, "skipped": 0, "errored": 0}
        self.assertRefused(self.problems(extra), "completion-companion-incomplete", "case gamma, which the plan does not list")

    def test_a_skipped_case_is_never_a_pass(self) -> None:
        result = maintenance_result(maintenance_record())
        result["cases"]["beta"]["outcome"] = "skip"
        result["counts"] = {"total": 2, "passed": 1, "failed": 0, "skipped": 1, "errored": 0}
        self.assertRefused(self.problems(result), "completion-companion-incomplete", "never skipped")

    def test_a_failed_case_fails_the_suite(self) -> None:
        result = maintenance_result(maintenance_record(), outcome="failure")
        result["cases"]["beta"]["outcome"] = "fail"
        result["counts"] = {"total": 2, "passed": 1, "failed": 1, "skipped": 0, "errored": 0}
        problems = self.problems(result)
        self.assertRefused(problems, "completion-companion-failed", "case beta failed")
        # A failure the suite outcome hides is still refused, and the
        # inconsistency itself is named.
        hidden = deepcopy(result)
        hidden["outcome"] = "success"
        self.assertRefused(self.problems(hidden), "completion-companion-incomplete", "'success' although a case failed")

    def test_inconsistent_totals_are_refused(self) -> None:
        result = maintenance_result(
            maintenance_record(), counts={"total": 3, "passed": 3, "failed": 0, "skipped": 0, "errored": 0}
        )
        self.assertRefused(self.problems(result), "completion-companion-incomplete", "do not match its case results")

    def test_a_syntax_result_needs_success_and_a_reason_instead_of_counts(self) -> None:
        lint = maintenance_record("lint")
        cell = "repo-deps/ubuntu-latest/lint"
        self.assertRefused(
            self.problems(maintenance_result(lint, cell, reason=""), "lint", lint),
            "completion-companion-incomplete",
            "reason must say",
        )
        counted = maintenance_result(lint, cell, counts={"total": 1, "passed": 1, "failed": 0, "skipped": 0, "errored": 0})
        self.assertRefused(self.problems(counted, "lint", lint), "completion-companion-incomplete", "unknown field 'counts'")
        self.assertRefused(
            self.problems(maintenance_result(lint, cell, outcome="failure"), "lint", lint),
            "completion-companion-failed",
            "reported 'failure'",
        )

    def test_the_case_listing_must_be_the_plans(self) -> None:
        record = maintenance_record()
        listing = schema.companions_expected(MAINTENANCE_CELL, [record])
        self.assertEqual(
            {
                "cell": MAINTENANCE_CELL,
                "suites": {
                    "sweep": {
                        "identity": schema.companion_identity(record),
                        "recipe": record["recipe"],
                        "cases": ["alpha", "beta"],
                    }
                },
            },
            listing,
        )
        self.assertEqual([], schema.maintenance_listing_problems("listing", listing, MAINTENANCE_CELL, [record]))
        tampered = deepcopy(listing)
        tampered["suites"]["sweep"]["cases"] = ["alpha"]
        for label, value, fragment in (
            ("null", None, "exactly 'cell' and 'suites'"),
            ("empty", {}, "exactly 'cell' and 'suites'"),
            ("other cell", dict(listing, cell="repo-deps/macos-latest/L1"), "names cell"),
            ("suites list", dict(listing, suites=[]), "suites must be an object"),
            ("unlisted", dict(listing, suites={}), "does not list the planned maintenance suite sweep"),
            ("tampered", tampered, "the plan carries"),
        ):
            with self.subTest(label):
                problems = schema.maintenance_listing_problems("listing", value, MAINTENANCE_CELL, [record])
                self.assertTrue(
                    any(p.startswith("completion-companion-incomplete:") and fragment in p for p in problems), problems
                )

    def test_the_identity_is_the_canonical_hash_of_the_plan_record(self) -> None:
        record = maintenance_record()
        self.assertEqual(schema.identity(schema.canonical(record)), schema.companion_identity(record))
        self.assertEqual("companions/L1/repo-deps/companions.json", schema.companion_report_path("L1", "repo-deps"))


if __name__ == "__main__":
    unittest.main(verbosity=2)
