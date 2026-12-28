#!/usr/bin/env python3
"""Tests for runner-loss attribution and the one-shot retry decision."""
from __future__ import annotations

import contextlib
import io
import json
import re
import tempfile
import unittest
import zipfile
from datetime import datetime, timezone
from pathlib import Path

import post_merge_report
import runner_loss
from runner_loss import (
    RATE_LIMIT_MAX_WAIT_SECONDS,
    SECONDARY_RATE_LIMIT_WAIT_SECONDS,
    classify,
    concerns,
    decide,
    fence,
    failed_step,
    failure_stage,
    interrupted_step,
    is_non_producer,
    parse_build_job_name,
    parse_job_name,
    rate_limit_delay,
    retry_route,
    selected_packages,
    should_rerun,
    status_directory,
    synthesize_build_status,
    synthesize_status,
)
import cell_contract
from workflow_reading import job_blocks

WORKFLOWS = Path(__file__).resolve().parents[2] / ".github" / "workflows"

# Trimmed from run 33209311538 attempt 1 (2026-08-28): the playa-cli WSL2 leg
# whose runner died during guest provisioning. The name is respelled for the
# area restructure, which put the area above the package and moved the
# environment out of the parenthetical; `JobNameCorpusTests` below derives the
# same spelling from the shipped workflows rather than trusting this string.
LOST_WSL_JOB = {
    "id": 99003990899,
    "name": "area-ci (playa) / playa-cli / wsl2 / test (wsl2-ubuntu)",
    "status": "completed",
    "conclusion": "failure",
    "steps": [
        {"name": "Set up job", "status": "completed", "conclusion": "success"},
        {"name": "Run actions/checkout@v4", "status": "completed", "conclusion": "success"},
        {"name": "Download the nextest archive", "status": "completed", "conclusion": "success"},
        {"name": "Provision the WSL2 guest", "status": "in_progress", "conclusion": None},
        {"name": "Let the endpoint settle before a second attempt", "status": "pending", "conclusion": None},
        {"name": "L1 tests from the archive", "status": "pending", "conclusion": None},
    ],
}
LOST_ANNOTATION = [
    {
        "annotation_level": "failure",
        "message": (
            "The hosted runner lost communication with the server. Anything in "
            "your workflow that terminates the runner process, starves it for "
            "CPU/Memory, or blocks its network access can cause this error."
        ),
    }
]
REAL_FAILURE_JOB = {
    "id": 98559525155,
    "name": "area-ci (claudine) / claudine-cli / test-l2 (macos-latest)",
    "status": "completed",
    "conclusion": "failure",
    "steps": [{"name": "L2 tests", "status": "completed", "conclusion": "failure"}],
}
REAL_FAILURE_ANNOTATION = [
    {"annotation_level": "failure", "message": "Process completed with exit code 100."}
]
GATE_JOB = {"id": 1, "name": "ci-gate", "status": "completed", "conclusion": "failure"}
# A coverage-audit failure is independent: its enforcement step runs only when
# every producer succeeded.
AREA_AUDIT_JOB = {
    "id": 4,
    "name": "area-ci (playa) / coverage-audit",
    "status": "completed",
    "conclusion": "failure",
    "steps": [
        {
            "name": "Enforce coverage completeness and exceptions",
            "status": "completed",
            "conclusion": "failure",
        }
    ],
}
# Before the coverage-audit change, the rollup itself failed for a producer
# that lost its runner. Retry classification must remain compatible with those
# already-recorded runs.
LEGACY_AREA_ROLLUP_JOB = {
    **AREA_AUDIT_JOB,
    "id": 8,
    "name": "area-ci (playa) / rollup",
    "steps": [{"name": "Judge this area", "status": "completed", "conclusion": "failure"}],
}
ADVISORY_SUMMARY_JOB = {
    "id": 6,
    "name": "infrastructure summary (advisory)",
    "status": "completed",
    "conclusion": "failure",
    "steps": [],
}
PASSING_JOB = {
    "id": 2,
    "name": "area-ci (darkmatter) / darkmatter / test (ubuntu-latest)",
    "status": "completed",
    "conclusion": "success",
}
# The shape the repository's own rule calls out: the suite passed and the
# publication step failed. It is not a test regression and rerunning the suite
# would prove nothing.
UPLOAD_FAILURE_JOB = {
    "id": 3,
    "name": "area-ci (sniff) / sniff / test (windows-latest)",
    "status": "completed",
    "conclusion": "failure",
    "steps": [
        {"name": "L1 tests", "status": "completed", "conclusion": "success"},
        {"name": "Stage the JUnit report", "status": "completed", "conclusion": "success"},
        {"name": "Upload the JUnit report", "status": "completed", "conclusion": "failure"},
    ],
}
UPLOAD_FAILURE_ANNOTATION = [
    {"annotation_level": "failure", "message": "Artifact storage quota has been hit."}
]
# A failed gate command fails its producer visibly. Its status artifact still
# gives the area coverage audit the cell-level diagnosis.
VISIBLE_GATE_FAILURE_JOB = {
    "id": 5,
    "name": "area-ci (messenger) / messenger / test (windows-latest)",
    "status": "completed",
    "conclusion": "failure",
    "steps": [
        {"name": "L1 tests", "status": "completed", "conclusion": "failure"},
        {"name": "Upload L1 JUnit", "status": "completed", "conclusion": "success"},
        {"name": "Record producer status", "status": "completed", "conclusion": "success"},
    ],
}


class JobNameTests(unittest.TestCase):
    def test_wsl2_leg_maps_to_l1_on_wsl2_ubuntu(self) -> None:
        self.assertEqual(
            {"package": "playa-cli", "job": "L1", "environment": "wsl2-ubuntu"},
            parse_job_name(LOST_WSL_JOB["name"]),
        )

    def test_native_legs_map_to_their_status_names(self) -> None:
        cases = {
            "area-ci (sniff) / sniff / test (windows-latest)": ("sniff", "L1", "windows-latest"),
            "area-ci (darkmatter) / dmls / test-l2 (macos-latest)": ("dmls", "L2", "macos-latest"),
            "area-ci (darkmatter) / darkmatter / test-browser (ubuntu-latest)": ("darkmatter", "browser", "ubuntu-latest"),
            "area-ci (biscuit-file) / biscuit-file / check (windows-latest)": ("biscuit-file", "check", "windows-latest"),
            # `lint`'s label names its environment; its artifact does not.
            "area-ci (claudine) / claudine-cli / lint (ubuntu-latest)": ("claudine-cli", "lint", "ubuntu-latest"),
        }
        for name, (package, job, environment) in cases.items():
            self.assertEqual(
                {"package": package, "job": job, "environment": environment},
                parse_job_name(name),
                name,
            )

    def test_a_nested_area_name_still_yields_its_package(self) -> None:
        # `claudine/rendezvous` contains the segment separator's own `/`, but
        # not the `" / "` GitHub joins job labels with.
        self.assertEqual(
            {"package": "rendezvous-cli", "job": "L1", "environment": "ubuntu-latest"},
            parse_job_name(
                "area-ci (claudine/rendezvous) / rendezvous-cli / test (ubuntu-latest)"
            ),
        )

    def test_non_producer_and_archive_jobs_map_to_nothing(self) -> None:
        for name in [
            "ci-gate",
            "Determine affected scope",
            "preflight (windows-latest)",
            "area-ci (playa) / coverage-audit",
            "area-ci (playa) / playa-cli / wsl2 / archive (playa-cli for wsl2)",
            "biscuit-tui-captured-stdout / biscuit-tui / captured-stdout / windows",
        ]:
            self.assertIsNone(parse_job_name(name), name)

    def test_the_retired_pre_area_spelling_no_longer_parses(self) -> None:
        # The label the parser was written for before the area level existed.
        # Kept as a fixture so the break Phase 6 introduced cannot silently
        # come back as "both spellings work".
        self.assertIsNone(parse_job_name("sniff / test (sniff on windows-latest)"))
        self.assertIsNone(
            parse_job_name("playa-cli / wsl2 (playa-cli) / test (playa-cli on wsl2-ubuntu)")
        )

    def test_status_directory_names_the_whole_cell(self) -> None:
        self.assertEqual(
            "status-claudine-cli-lint-ubuntu-latest",
            status_directory({"package": "claudine-cli", "job": "lint", "environment": "ubuntu-latest"}),
        )
        self.assertEqual(
            "status-playa-cli-L1-wsl2-ubuntu",
            status_directory({"package": "playa-cli", "job": "L1", "environment": "wsl2-ubuntu"}),
        )


class RateLimitDelayTests(unittest.TestCase):
    PRIMARY = "gh: API rate limit exceeded for installation. (HTTP 403)"
    SECONDARY = "You have exceeded a secondary rate limit. Please wait a few minutes"

    def test_primary_limit_waits_until_just_after_reset(self) -> None:
        self.assertEqual(rate_limit_delay(self.PRIMARY, reset=1_100, now=1_000.0), 105.0)

    def test_primary_limit_beyond_the_cap_is_not_waited_for(self) -> None:
        reset = 1_000 + RATE_LIMIT_MAX_WAIT_SECONDS + 60
        self.assertIsNone(rate_limit_delay(self.PRIMARY, reset=reset, now=1_000.0))

    def test_primary_limit_without_a_known_reset_fails(self) -> None:
        self.assertIsNone(rate_limit_delay(self.PRIMARY, reset=None, now=1_000.0))

    def test_reset_already_past_still_waits_briefly(self) -> None:
        self.assertEqual(rate_limit_delay(self.PRIMARY, reset=900, now=1_000.0), 1.0)

    def test_secondary_limit_backs_off_a_fixed_minute(self) -> None:
        self.assertEqual(
            rate_limit_delay(self.SECONDARY, reset=None, now=0.0),
            float(SECONDARY_RATE_LIMIT_WAIT_SECONDS),
        )

    def test_other_errors_are_not_rate_limits(self) -> None:
        self.assertIsNone(rate_limit_delay("HTTP 502: Bad Gateway", reset=1_100, now=1_000.0))


class ConcernsTests(unittest.TestCase):
    def test_own_package_row_is_kept(self) -> None:
        self.assertTrue(concerns(LOST_WSL_JOB, {"playa-cli"}))

    def test_other_area_row_is_dropped(self) -> None:
        self.assertFalse(concerns(LOST_WSL_JOB, {"darkmatter"}))

    def test_build_jobs_are_always_kept(self) -> None:
        self.assertTrue(concerns({"name": "build (ubuntu-latest)"}, {"darkmatter"}))

    def test_non_producer_jobs_are_dropped(self) -> None:
        self.assertFalse(concerns({"name": "ci-gate"}, {"darkmatter"}))


class ClassifyTests(unittest.TestCase):
    def test_lost_runner_is_attributed_to_the_interrupted_step(self) -> None:
        result = classify([LOST_WSL_JOB, PASSING_JOB], {LOST_WSL_JOB["id"]: LOST_ANNOTATION})
        self.assertEqual([], result["other_failures"])
        [record] = result["runner_lost"]
        self.assertEqual("Provision the WSL2 guest", record["step"])
        self.assertEqual("wsl2-ubuntu", record["cell"]["environment"])

    def test_a_real_failure_is_not_a_lost_runner(self) -> None:
        result = classify(
            [REAL_FAILURE_JOB], {REAL_FAILURE_JOB["id"]: REAL_FAILURE_ANNOTATION}
        )
        self.assertEqual([], result["runner_lost"])
        self.assertEqual([REAL_FAILURE_JOB["name"]], result["other_failures"])

    def test_the_gate_job_never_counts_as_a_failure(self) -> None:
        result = classify([LOST_WSL_JOB, GATE_JOB], {LOST_WSL_JOB["id"]: LOST_ANNOTATION})
        self.assertEqual([], result["other_failures"])

    def test_a_judging_job_never_counts_as_a_failure(self) -> None:
        # The legacy area rollup and advisory summary can fail only because the
        # run already failed elsewhere, so neither vetoes a runner-loss retry.
        for judge in (LEGACY_AREA_ROLLUP_JOB, ADVISORY_SUMMARY_JOB):
            self.assertTrue(is_non_producer(judge["name"]), judge["name"])
        result = classify(
            [LOST_WSL_JOB, LEGACY_AREA_ROLLUP_JOB, ADVISORY_SUMMARY_JOB],
            {
                LOST_WSL_JOB["id"]: LOST_ANNOTATION,
                LEGACY_AREA_ROLLUP_JOB["id"]: [],
                ADVISORY_SUMMARY_JOB["id"]: [],
            },
        )
        self.assertEqual([], result["other_failures"])
        self.assertEqual([], result["failures"])
        rerun, reason = should_rerun(result, attempt=1)
        self.assertTrue(rerun, reason)

    def test_a_coverage_audit_failure_vetoes_a_runner_loss_retry(self) -> None:
        result = classify(
            [LOST_WSL_JOB, AREA_AUDIT_JOB],
            {LOST_WSL_JOB["id"]: LOST_ANNOTATION, AREA_AUDIT_JOB["id"]: []},
        )
        self.assertEqual([AREA_AUDIT_JOB["name"]], result["other_failures"])
        self.assertEqual("other", result["failures"][0]["stage"])
        rerun, reason = should_rerun(result, attempt=1)
        self.assertFalse(rerun, reason)

    def test_a_producer_is_never_mistaken_for_a_judge(self) -> None:
        self.assertFalse(is_non_producer(REAL_FAILURE_JOB["name"]))
        self.assertFalse(is_non_producer("area-ci (playa) / playa-cli / test (ubuntu-latest)"))

    def test_no_running_step_reports_none(self) -> None:
        self.assertIsNone(interrupted_step({"steps": [{"status": "completed", "conclusion": "success"}]}))

    def test_a_visible_gate_failure_vetoes_a_runner_loss_retry(self) -> None:
        result = classify(
            [LOST_WSL_JOB, VISIBLE_GATE_FAILURE_JOB],
            {LOST_WSL_JOB["id"]: LOST_ANNOTATION},
        )
        self.assertEqual([VISIBLE_GATE_FAILURE_JOB["name"]], result["other_failures"])
        self.assertEqual("test", result["failures"][0]["stage"])
        self.assertEqual([LOST_WSL_JOB["name"]], [lost["name"] for lost in result["runner_lost"]])
        rerun, reason = should_rerun(result, attempt=1)
        self.assertFalse(rerun, reason)
        # A genuinely lost runner during the gate step is still attributed to
        # that step rather than classified as a test failure.
        lost_during_gate = {
            **VISIBLE_GATE_FAILURE_JOB,
            "id": 7,
            "conclusion": "failure",
            "steps": [{"name": "L1 tests", "status": "in_progress", "conclusion": None}],
        }
        result = classify([lost_during_gate], {7: LOST_ANNOTATION})
        [record] = result["runner_lost"]
        self.assertEqual("L1 tests", record["step"])
        self.assertEqual(
            {"package": "messenger", "job": "L1", "environment": "windows-latest"},
            record["cell"],
        )


class RerunDecisionTests(unittest.TestCase):
    def lost_only(self) -> dict:
        return classify([LOST_WSL_JOB, GATE_JOB], {LOST_WSL_JOB["id"]: LOST_ANNOTATION})

    def test_first_attempt_with_only_lost_runners_reruns(self) -> None:
        rerun, reason = should_rerun(self.lost_only(), attempt=1)
        self.assertTrue(rerun, reason)

    def test_second_attempt_never_reruns(self) -> None:
        rerun, reason = should_rerun(self.lost_only(), attempt=2)
        self.assertFalse(rerun)
        self.assertIn("human", reason)

    def test_a_real_failure_alongside_a_lost_runner_blocks_the_rerun(self) -> None:
        classification = classify(
            [LOST_WSL_JOB, REAL_FAILURE_JOB],
            {LOST_WSL_JOB["id"]: LOST_ANNOTATION, REAL_FAILURE_JOB["id"]: REAL_FAILURE_ANNOTATION},
        )
        rerun, reason = should_rerun(classification, attempt=1)
        self.assertFalse(rerun)
        self.assertIn("claudine-cli / test-l2", reason)

    def test_nothing_lost_means_nothing_to_rerun(self) -> None:
        rerun, _ = should_rerun(classify([REAL_FAILURE_JOB], {REAL_FAILURE_JOB["id"]: []}), 1)
        self.assertFalse(rerun)


class FailureStageTests(unittest.TestCase):
    def test_an_upload_failure_after_passing_tests_is_not_a_test_failure(self) -> None:
        result = classify(
            [UPLOAD_FAILURE_JOB], {UPLOAD_FAILURE_JOB["id"]: UPLOAD_FAILURE_ANNOTATION}
        )

        self.assertEqual([], result["runner_lost"])
        [failure] = result["failures"]
        self.assertEqual("Upload the JUnit report", failure["step"])
        self.assertEqual("artifact-upload", failure["stage"])
        self.assertNotEqual("test", failure["stage"])
        self.assertEqual(
            {"package": "sniff", "job": "L1", "environment": "windows-latest"},
            failure["cell"],
        )

    def test_a_test_step_failure_is_a_test_failure(self) -> None:
        result = classify([REAL_FAILURE_JOB], {REAL_FAILURE_JOB["id"]: REAL_FAILURE_ANNOTATION})
        [failure] = result["failures"]
        self.assertEqual("L2 tests", failure["step"])
        self.assertEqual("test", failure["stage"])

    def test_the_stage_reaches_the_retry_reason(self) -> None:
        # A human reading the retry decision must be able to tell what failed
        # without opening the job.
        classification = classify(
            [LOST_WSL_JOB, UPLOAD_FAILURE_JOB],
            {
                LOST_WSL_JOB["id"]: LOST_ANNOTATION,
                UPLOAD_FAILURE_JOB["id"]: UPLOAD_FAILURE_ANNOTATION,
            },
        )
        rerun, reason = should_rerun(classification, 1)
        self.assertFalse(rerun)
        self.assertIn("artifact-upload", reason)

    def test_a_job_that_failed_before_any_step_reports_unknown(self) -> None:
        self.assertIsNone(failed_step({"steps": []}))
        self.assertEqual("unknown", failure_stage(None))
        self.assertEqual("unknown", failure_stage(""))

    def test_every_stage_marker_classifies_a_real_step_name(self) -> None:
        cases = {
            "Upload the machine-readable rollup": "artifact-upload",
            "Build the nextest archive": "archive",
            "Set up the pinned Rust toolchain": "setup",
            "L2 tests": "test",
            "Lint": "lint",
            "Compile check": "check",
            "Post Run actions/checkout@v5": "setup",
            "Something nobody named": "other",
        }
        for step, stage in cases.items():
            self.assertEqual(stage, failure_stage(step), step)


class SynthesizeStatusTests(unittest.TestCase):
    def test_an_area_synthesizes_only_its_own_packages(self) -> None:
        records = classify([LOST_WSL_JOB], {LOST_WSL_JOB["id"]: LOST_ANNOTATION})["runner_lost"]
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual([], synthesize_status(records, Path(tmp), {"claudine"}))
            self.assertEqual([], list(Path(tmp).iterdir()))
            [path] = synthesize_status(records, Path(tmp), {"playa-cli"})
            self.assertTrue(Path(path).exists())

    def test_no_narrowing_attributes_every_package(self) -> None:
        records = classify([LOST_WSL_JOB], {LOST_WSL_JOB["id"]: LOST_ANNOTATION})["runner_lost"]
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(1, len(synthesize_status(records, Path(tmp), None)))

    def test_package_selection_flattens_repeats_and_commas(self) -> None:
        self.assertEqual({"a", "b", "c"}, selected_packages(["a,b", " c "]))
        self.assertIsNone(selected_packages([]))
        self.assertIsNone(selected_packages([" , "]))


    def test_writes_the_status_the_dead_producer_could_not(self) -> None:
        records = classify([LOST_WSL_JOB], {LOST_WSL_JOB["id"]: LOST_ANNOTATION})["runner_lost"]
        with tempfile.TemporaryDirectory() as tmp:
            [path] = synthesize_status(records, Path(tmp))
            # Compare path components, not a string: Windows joins with `\`.
            self.assertEqual(
                ("status-playa-cli-L1-wsl2-ubuntu", "status.json"), Path(path).parts[-2:]
            )
            status = json.loads(Path(path).read_text())
            self.assertEqual("failure", status["result"])
            self.assertEqual("wsl2-ubuntu", status["environment"])
            self.assertIn("Provision the WSL2 guest", status["detail"])
            self.assertIn("lost communication", status["detail"])

    def test_never_overwrites_a_live_producers_status(self) -> None:
        records = classify([LOST_WSL_JOB], {LOST_WSL_JOB["id"]: LOST_ANNOTATION})["runner_lost"]
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp) / "status-playa-cli-L1-wsl2-ubuntu"
            directory.mkdir()
            (directory / "status.json").write_text('{"result":"success"}')
            self.assertEqual([], synthesize_status(records, Path(tmp)))
            self.assertEqual('{"result":"success"}', (directory / "status.json").read_text())

    def test_unmappable_jobs_are_skipped(self) -> None:
        record = {"id": 5, "name": "preflight (windows-latest)", "step": None, "cell": None}
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual([], synthesize_status([record], Path(tmp)))


def jobs_in(workflow: str) -> dict[str, str]:
    """Every job id in a shipped workflow, mapped to its block as text."""
    return job_blocks(WORKFLOWS / workflow)


def resolve(text: str, package: str, environment: str) -> str:
    return (
        text.replace("${{ inputs.package }}", package)
        .replace("${{ matrix.package }}", package)
        .replace("${{ matrix.os }}", environment)
        .replace("${{ matrix.environment }}", environment)
        .replace("${{ matrix.area }}", environment)
    )


def declared_name(block: str) -> str | None:
    """A job's own `name:`, when it declares one."""
    declared = re.search(r"^    name: (.+)$", block, re.M)
    return declared.group(1).strip() if declared else None


def row_set_input(block: str) -> str | None:
    """The row-set input a job's `include:` matrix expands, if it has one."""
    matched = re.search(
        r"^        include: \$\{\{ fromJSON\(inputs\.([a-z-]+)\) \}\}$", block, re.M
    )
    return matched.group(1) if matched else None


def matrix_keys(block: str) -> list[str] | None:
    """A job's `strategy.matrix` keys in declared order; `None` without a matrix."""
    lines = block.splitlines()
    if "      matrix:" not in lines:
        return None
    keys: list[str] = []
    for line in lines[lines.index("      matrix:") + 1 :]:
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        if not line.startswith("        "):
            break
        key = re.match(r"^        ([A-Za-z0-9_-]+):", line)
        if key:
            keys.append(key.group(1))
    return keys


def job_label(job_id: str, block: str, row: dict[str, str]) -> str:
    """The label GitHub gives an EXPANDED job, derived from what the file declares.

    The base is the declared `name:`, or the id when there is none. A matrix
    job then gets its values appended in parentheses whether or not it is
    named: display check run 42963148323 rendered a static `name: Run tests`
    as `Run tests (claudine-cli, L1, ubuntu-latest, ubuntu-latest)`. An
    `include:` row contributes every value in the order the planner emitted
    them, which is why `runner` is in the row at all (ruling R1); a keyed
    matrix contributes `row[key]` per declared key. A name that itself reads
    the matrix gets no suffix (GitHub's documented rule, not observed there).
    A skipped job is not modelled: it shows the bare base.
    """
    declared = declared_name(block)
    if declared and "${{" in declared:
        return resolve(declared, row["package"], row["environment"])
    base = declared or job_id
    keys = matrix_keys(block)
    if keys is None:
        return base
    fields = ("package", "gate", "environment", "runner") if row_set_input(block) else keys
    return f"{base} ({', '.join(row[field] for field in fields)})"


def uploads_cell_status(block: str) -> bool:
    """Whether a job uploads its cell's status artifact.

    The NAME is not spelled in the workflow any more: it comes from
    `cell_contract.py`, the one reader that derives every result identity. What
    the workflow declares is that it publishes that output, which is what this
    recognizes.
    """
    return "name: ${{ steps.cell.outputs.status_artifact }}" in block


class JobNameCorpusTests(unittest.TestCase):
    """Every producer job in the shipped workflows, at its real label.

    The unit fixtures above spell job names by hand, which is how they stayed
    green while the area restructure renamed every one of them. This walks
    `_package-ci.yml` and `_wsl-ci.yml` instead, builds each producer's
    composite label from the caller chain and the row shape those files
    actually declare, and requires the parser to land on the `status-…`
    directory `cell_contract.py` gives that same row — so a rename on either
    side fails here.
    """

    AREA = "playa"
    PACKAGE = "playa-cli"
    RUNNER = "windows-latest"

    def row(self, gate: str, environment: str, runner: str | None = None) -> dict[str, str]:
        return {
            "package": self.PACKAGE,
            "gate": gate,
            "environment": environment,
            "runner": runner or environment,
        }

    def expected_status(self, row: dict[str, str]) -> str:
        """The status directory the shipped cell reader derives for this row."""
        return cell_contract.contract(
            {
                "head": "",
                "cells": [
                    {
                        "package": row["package"],
                        "area": self.AREA,
                        "environment": row["environment"],
                        "gate": row["gate"],
                        "execution": "execute",
                        "state": "pending",
                        "target_kinds": [],
                    }
                ],
                "packages": [
                    {
                        "package": row["package"],
                        "test_args": "",
                        "check_args": "",
                        "l1_include_slow": False,
                        "runner_tools": [],
                        "l2_backends": [],
                        "native": {},
                    }
                ],
                "environments": [
                    {
                        "name": row["environment"],
                        "runner": row["runner"],
                        "native_key": row["environment"],
                        "capabilities": {},
                        "build": {},
                    }
                ],
                "builds": [],
            },
            row,
            "",
        )["status_artifact"]

    def caller(self) -> str:
        """`area-ci (<area>)`, the automatic matrix label of ci.yml's caller."""
        area_ci = jobs_in("ci.yml")["area-ci"]
        self.assertIsNone(
            declared_name(area_ci),
            "ci.yml's area-ci must stay unnamed so GitHub labels it from the matrix",
        )
        return f"area-ci ({self.AREA})"

    def area_prefix(self) -> str:
        """`area-ci (<area>) / <execution call label> / `, derived, not assumed."""
        execution = jobs_in("_area-ci.yml")["package-ci"]
        name = job_label("package-ci", execution, self.row("L1", "ubuntu-latest"))
        self.assertNotIn(
            "${{",
            name,
            "the area's execution call is skippable, so its name must be static: "
            "GitHub renders an expression in a skipped job's name raw",
        )
        return f"{self.caller()} / {name} / "

    def producers(self) -> dict[str, tuple[str, str, dict[str, str]]]:
        """Composite label -> (job id, status directory, row) per producer."""
        prefix = self.area_prefix()
        package_ci = jobs_in("_package-ci.yml")
        wsl2 = package_ci["wsl2"]
        self.assertIn(
            "uses: ./.github/workflows/_wsl-ci.yml",
            wsl2,
            "the WSL2 delegation the parser reads the row from must still be "
            "the `wsl2` job",
        )
        # One representative row per row-expanding job. The gate is what the
        # planner would put in the row: the test set carries the tiers, and
        # `check`/`lint` name themselves.
        rows_by_input = {
            "test-rows": [
                self.row("L1", "ubuntu-latest"),
                self.row("L1", "windows-latest"),
                self.row("L2", "macos-latest"),
                self.row("browser", "ubuntu-latest"),
            ],
            "check-rows": [self.row("check", "windows-latest")],
            "lint-rows": [self.row("lint", "ubuntu-latest")],
            "wsl-rows": [self.row("L1", "wsl2-ubuntu", self.RUNNER)],
        }
        found: dict[str, tuple[str, str, dict[str, str]]] = {}
        for job_id, block in package_ci.items():
            row_input = row_set_input(block)
            if row_input is None:
                continue
            for row in rows_by_input[row_input]:
                label = prefix + job_label(job_id, block, row)
                if row_input == "wsl-rows":
                    # The delegated workflow's job is statically named, so the
                    # row rides on the delegating label one segment out.
                    guest = jobs_in("_wsl-ci.yml")["wsl"]
                    self.assertTrue(
                        uploads_cell_status(guest),
                        "the guest job is the producer of the wsl2-ubuntu cell",
                    )
                    label = f"{label} / {job_label('wsl', guest, row)}"
                    owner = "wsl"
                else:
                    self.assertTrue(
                        uploads_cell_status(block),
                        f"{job_id} expands rows but uploads no cell status",
                    )
                    owner = job_id
                found[label] = (owner, self.expected_status(row), row)
        return found

    def test_every_producer_job_parses_to_the_status_it_uploads(self) -> None:
        producers = self.producers()
        self.assertTrue(producers, "the walk found no producer at all")
        for label, (job_id, status, row) in producers.items():
            cell = parse_job_name(label)
            self.assertIsNotNone(cell, f"{job_id}: {label} parses to no cell")
            self.assertEqual(self.PACKAGE, cell["package"], label)
            self.assertEqual(row["gate"], cell["job"], label)
            self.assertEqual(status, status_directory(cell), label)

    def test_every_status_uploading_job_is_covered(self) -> None:
        # Non-vacuity: the walk must find the whole gate set, not an empty one.
        found = {job_id for job_id, _, _ in self.producers().values()}
        self.assertEqual({"check", "test", "lint", "wsl"}, found)

    def test_a_native_and_a_guest_row_of_one_package_are_two_cells(self) -> None:
        # The pair the whole environment-is-not-a-runner rule exists for: both
        # rows name `playa-cli`, one runs on `windows-latest` natively and the
        # other runs a Linux guest hosted by it, and they must not merge.
        labels = list(self.producers())
        native = [
            label for label in labels if "windows-latest, windows-latest" in label
        ]
        guest = [label for label in labels if "wsl2-ubuntu" in label]
        self.assertTrue(native and guest, labels)
        cells = {status_directory(parse_job_name(label)) for label in native + guest}
        self.assertEqual(len(native) + len(guest), len(cells), cells)

    def test_the_areas_coverage_audit_is_not_a_cell_but_can_veto_retry(self) -> None:
        audit = jobs_in("_area-ci.yml")["coverage-audit"]
        label = self.caller() + " / " + job_label(
            "coverage-audit", audit, self.row("L1", "ubuntu-latest")
        )
        self.assertFalse(is_non_producer(label), label)
        self.assertIsNone(parse_job_name(label), label)
        failed = {
            **AREA_AUDIT_JOB,
            "name": label,
            "steps": [
                {
                    "name": "Verify required results and policy exceptions",
                    "status": "completed",
                    "conclusion": "failure",
                }
            ],
        }
        result = classify(
            [LOST_WSL_JOB, failed],
            {LOST_WSL_JOB["id"]: LOST_ANNOTATION, failed["id"]: []},
        )
        self.assertEqual([label], result["other_failures"])
        rerun, reason = should_rerun(result, attempt=1)
        self.assertFalse(rerun, reason)

    def test_the_legacy_area_rollup_label_remains_non_producer(self) -> None:
        self.assertTrue(is_non_producer("area-ci (playa) / rollup"))

    def test_the_advisory_report_is_recognized_as_a_judge(self) -> None:
        report = jobs_in("ci.yml")["ci-reporting"]
        label = job_label("ci-reporting", report, self.row("L1", "ubuntu-latest"))
        self.assertIn("continue-on-error: true", report)
        self.assertTrue(is_non_producer(label), label)

    def test_the_model_reproduces_the_observed_static_named_matrix_label(self) -> None:
        # Verbatim from display check run 42963148323: a literal `name:` does
        # not suppress the matrix suffix.
        block = (
            "    name: Run tests\n"
            "    strategy:\n"
            "      fail-fast: false\n"
            "      matrix:\n"
            "        include: ${{ fromJSON(inputs.test-rows) }}\n"
        )
        row = {
            "package": "claudine-cli",
            "gate": "L1",
            "environment": "ubuntu-latest",
            "runner": "ubuntu-latest",
        }
        self.assertEqual(
            "Run tests (claudine-cli, L1, ubuntu-latest, ubuntu-latest)",
            job_label("test-static", block, row),
        )

    def test_static_named_matrix_jobs_render_a_suffix_and_stay_unclassified(self) -> None:
        # The shipped literal-named matrix job. It neither owns a cell nor
        # judges the run, so its true label classifies exactly as the automatic
        # `preflight (windows-latest)` did, expanded or skipped.
        ci = jobs_in("ci.yml")
        expected = {
            "preflight": ({"os": "windows-latest"}, "Verify build prerequisites (windows-latest)"),
        }
        named_matrix = {
            job
            for job, block in ci.items()
            if declared_name(block) and matrix_keys(block) is not None
        }
        self.assertEqual(set(expected), named_matrix)
        for job, (row, label) in expected.items():
            with self.subTest(job=job):
                self.assertEqual(label, job_label(job, ci[job], row))
                for name in (label, declared_name(ci[job])):
                    self.assertIsNone(parse_job_name(name), name)
                    self.assertIsNone(parse_build_job_name(name), name)
                    self.assertFalse(is_non_producer(name), name)

    def test_the_pre_rename_advisory_spelling_stays_recognized(self) -> None:
        # A retry decision may be taken over a run created before `summary`
        # became `ci-reporting`; reading that run's advisory job as a producer
        # would veto an otherwise legitimate runner-loss retry.
        self.assertTrue(is_non_producer("infrastructure summary (advisory)"))


class BuildOwnerAttributionTests(unittest.TestCase):
    """A runner-lost build owner owes its consumers an account of itself.

    A build record is plumbing, never a result cell: nothing here creates a
    cell. What it creates is the document that lets a dependent cell say WHICH
    named build stopped it, instead of rendering the same blank MISSING a
    never-scheduled leg gets.
    """

    ARTIFACT = "build-sniff-detection-cli-ubuntu-latest-abc0123456789def"

    BUILDS = [
        {
            "key": "abc0123456789def",
            "package": "sniff-detection-cli",
            "producer": "ubuntu-latest",
            "artifact": ARTIFACT,
            "consumers": [
                {"environment": "ubuntu-latest", "gate": "L1"},
                {"environment": "wsl2-ubuntu", "gate": "L1"},
            ],
        }
    ]

    def lost(self, name: str) -> list[dict]:
        return [{"id": 42, "name": name, "step": "Produce the archive", "cell": None}]

    def test_a_build_owner_job_owns_no_result_cell(self) -> None:
        name = f"build ({self.ARTIFACT})"
        self.assertIsNone(
            parse_job_name(name),
            "a build produces no {package, environment, gate} result cell",
        )
        self.assertEqual(self.ARTIFACT, parse_build_job_name(name))
        self.assertFalse(is_non_producer(name), "a build owner is not a judge either")

    def test_a_lost_build_owner_is_attributed_to_its_build_record(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            artifacts = Path(temporary)
            written = synthesize_build_status(
                self.lost(f"build ({self.ARTIFACT})"), artifacts, self.BUILDS
            )
            self.assertEqual(1, len(written))
            document = json.loads(
                (
                    artifacts
                    / "build-status-sniff-detection-cli-ubuntu-latest-abc0123456789def"
                    / "build-status.json"
                ).read_text()
            )
        self.assertEqual("failure", document["result"])
        self.assertEqual("produce", document["stage"])
        self.assertEqual("abc0123456789def", document["key"])
        self.assertIn("lost communication", document["detail"])
        self.assertIn("Produce the archive", document["detail"])
        # A missing status does not prove a missing archive.
        self.assertIn(
            "per-record production/publication outcome is unknown", document["detail"]
        )
        self.assertNotIn("no archive was uploaded", document["detail"])
        self.assertEqual(
            [
                {"environment": "ubuntu-latest", "gate": "L1"},
                {"environment": "wsl2-ubuntu", "gate": "L1"},
            ],
            document["consumers"],
            "the proxy names every cell the lost build was resolved for",
        )

    def test_a_lost_environment_owner_accounts_for_every_package_key(self) -> None:
        second = {**self.BUILDS[0], "package": "alpha", "key": "123456789abcdef0",
                  "artifact": "build-alpha-ubuntu-latest-123456789abcdef0"}
        with tempfile.TemporaryDirectory() as temporary:
            written = synthesize_build_status(
                self.lost("build (ubuntu-latest)"), Path(temporary), [*self.BUILDS, second]
            )
            self.assertEqual(2, len(written))
            self.assertEqual(
                {self.ARTIFACT, second["artifact"]},
                {json.loads(Path(p).read_text())["artifact"] for p in written},
            )

    def test_the_owners_own_account_always_wins(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            artifacts = Path(temporary)
            directory = artifacts / "build-status-sniff-detection-cli-ubuntu-latest-abc0123456789def"
            directory.mkdir(parents=True)
            (directory / "build-status.json").write_text('{"result": "success"}')
            self.assertEqual(
                [],
                synthesize_build_status(
                    self.lost(f"build ({self.ARTIFACT})"), artifacts, self.BUILDS
                ),
            )
            self.assertEqual(
                {"result": "success"},
                json.loads((directory / "build-status.json").read_text()),
            )

    def test_an_area_attributes_only_its_own_packages_builds(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            artifacts = Path(temporary)
            self.assertEqual(
                [],
                synthesize_build_status(
                    self.lost(f"build ({self.ARTIFACT})"),
                    artifacts,
                    self.BUILDS,
                    {"queue"},
                ),
            )
            self.assertEqual([], list(artifacts.iterdir()))

    def test_a_build_the_plan_does_not_carry_is_not_invented(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            artifacts = Path(temporary)
            self.assertEqual(
                [],
                synthesize_build_status(
                    self.lost("build (build-ghost-ubuntu-latest-0000000000000000)"),
                    artifacts,
                    self.BUILDS,
                ),
            )

    def test_a_lost_result_producer_writes_no_build_status(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            artifacts = Path(temporary)
            self.assertEqual(
                [],
                synthesize_build_status(
                    self.lost("area-ci (sniff) / sniff-detection-cli / test (ubuntu-latest)"),
                    artifacts,
                    self.BUILDS,
                ),
            )

    def test_a_real_build_failure_is_never_retried(self) -> None:
        # A compile failure is not a lost runner. It reaches `other_failures`,
        # which vetoes the one-shot retry: rerunning would only recompile the
        # same broken tree.
        jobs = [
            {
                "id": 7,
                "name": f"build ({self.ARTIFACT})",
                "status": "completed",
                "conclusion": "failure",
                "steps": [
                    {
                        "name": "Produce the archive",
                        "status": "completed",
                        "conclusion": "failure",
                    }
                ],
            }
        ]
        classification = classify(jobs, {7: []})
        self.assertEqual([], classification["runner_lost"])
        self.assertEqual([f"build ({self.ARTIFACT})"], classification["other_failures"])
        rerun, reason = should_rerun(classification, 1)
        self.assertFalse(rerun)
        self.assertIn("no job lost its runner", reason)

    def test_the_shipped_owner_job_label_is_the_one_this_parser_reads(self) -> None:
        # The label GitHub renders for a matrix leg is `<job id> (<value>)`, and
        # the value is the artifact name the plan projected. Derived from the
        # shipped workflow rather than trusted as a string.
        ci = (WORKFLOWS / "ci.yml").read_text()
        self.assertIn("build: ${{ fromJSON(needs.scope.outputs.build_producers) }}", ci)
        self.assertIn("PRODUCER: ${{ matrix.build }}", ci)


class DirectExecutionAttributionTests(unittest.TestCase):
    """The row-driven labels, in both forms ruling R1 requires.

    Ruling R1 keeps `runner` in the row, so a row-expanding matrix job renders
    a FOUR-token gate segment — `test (homelab-server, L1, ubuntu-latest,
    ubuntu-latest)` — built from every value in the row, ordered `package,
    gate, environment, runner`. The parser must accept both that form and the
    three-token `test (ubuntu-latest)` form the workflows carry today, so a
    later reversal of R1 is a label-format change, never a silent attribution
    loss.
    """

    def test_a_four_token_native_row_label_resolves_to_exactly_one_cell(self):
        cell = parse_job_name(
            "area-ci (homelab) / homelab-server / test "
            "(homelab-server, L1, ubuntu-latest, ubuntu-latest)"
        )
        self.assertIsNotNone(
            cell,
            "the four-token row label must parse: it is the only place a "
            "row-driven producer's cell identity appears",
        )
        self.assertEqual(
            {"package": "homelab-server", "job": "L1", "environment": "ubuntu-latest"},
            cell,
            "the row's keys are package, gate, environment, runner (R1's "
            "order); the cell drops only the duplicated runner token",
        )
        self.assertEqual(
            "status-homelab-server-L1-ubuntu-latest",
            status_directory(cell),
            "the row label resolves to the one status the dead producer owes",
        )

    def test_a_four_token_wsl2_row_label_resolves_to_exactly_one_cell(self):
        cell = parse_job_name(
            "area-ci (playa) / playa-cli / wsl2 / test "
            "(playa-cli, L1, wsl2-ubuntu, windows-latest)"
        )
        self.assertIsNotNone(
            cell,
            "the four-token WSL2 row label must parse: it is the only place "
            "the guest cell's identity appears",
        )
        self.assertEqual(
            {"package": "playa-cli", "job": "L1", "environment": "wsl2-ubuntu"},
            cell,
            "wsl2-ubuntu is an execution environment hosted by a Windows "
            "runner; the environment token is the row's third, never the "
            "runner's fourth",
        )
        self.assertEqual(
            "status-playa-cli-L1-wsl2-ubuntu",
            status_directory(cell),
        )

    def test_the_three_token_form_still_resolves(self) -> None:
        # R1's reversal safety: dropping `runner` from the row is a label
        # format change, and it must never become a silent attribution loss.
        cell = parse_job_name("area-ci (playa) / playa-cli / test (ubuntu-latest)")
        self.assertEqual(
            {"package": "playa-cli", "job": "L1", "environment": "ubuntu-latest"},
            cell,
        )
        self.assertEqual(
            {"package": "playa-cli", "job": "L1", "environment": "wsl2-ubuntu"},
            parse_job_name("area-ci (playa) / playa-cli / wsl2 / test (wsl2-ubuntu)"),
        )

    def test_a_row_naming_a_gate_the_plan_does_not_spell_is_refused(self) -> None:
        # `test` is a JOB id, never a gate. A status under that name would
        # manufacture a phantom cell beside the real L1 one.
        self.assertIsNone(
            parse_job_name(
                "area-ci (playa) / package-ci / test "
                "(playa-cli, test, ubuntu-latest, ubuntu-latest)"
            )
        )

    def test_the_shipped_workflows_declare_the_row_set_inputs(self):
        source = (WORKFLOWS / "_package-ci.yml").read_text(encoding="utf-8")
        declared = [
            name
            for name in ("test-rows", "check-rows", "lint-rows", "wsl-rows")
            if f"{name}:" in source
        ]
        self.assertEqual(
            ["check-rows", "lint-rows", "test-rows", "wsl-rows"],
            sorted(declared),
            "the execution workflow declares the four row-set inputs the area "
            "call passes; JobNameCorpusTests derives every label from them",
        )


class RenamedJobNameTests(unittest.TestCase):
    """The display names the workflows carry today, beside the historical ones.

    The execution call is `Run package work`, the guest job `Run guest tests`,
    the audit `Check required results`, and the advisory report
    `Report CI results (advisory)`. Runs created before the rename keep their
    old labels, and a retry decision may be taken over either.
    """

    GUEST_L1 = (
        "area-ci (schematic) / Run package work / "
        "wsl2 (schematic-gen, L1, wsl2-ubuntu, windows-latest) / Run guest tests"
    )
    GUEST_L2 = (
        "area-ci (schematic) / Run package work / "
        "wsl2 (schematic-gen, L2, wsl2-ubuntu, windows-latest) / Run guest tests"
    )
    NATIVE = (
        "area-ci (messenger) / Run package work / "
        "test (messenger, L1, windows-latest, windows-latest)"
    )
    RENAMED_AUDIT = "area-ci (playa) / Check required results"

    def test_the_guest_leaf_takes_its_cell_from_the_delegating_row(self) -> None:
        self.assertEqual(
            {"package": "schematic-gen", "job": "L1", "environment": "wsl2-ubuntu"},
            parse_job_name(self.GUEST_L1),
        )
        self.assertEqual(
            {"package": "schematic-gen", "job": "L2", "environment": "wsl2-ubuntu"},
            parse_job_name(self.GUEST_L2),
        )

    def test_the_guest_leaf_without_a_valid_delegating_row_is_refused(self) -> None:
        for name in [
            "Run guest tests",
            "area-ci (schematic) / Run guest tests",
            "area-ci (schematic) / Run package work / Run guest tests",
            "area-ci (schematic) / Run package work / wsl2 / Run guest tests",
            "area-ci (schematic) / Run package work / "
            "wsl2 (schematic-gen, wsl2-ubuntu, windows-latest) / Run guest tests",
            "area-ci (schematic) / Run package work / "
            "wsl2 (schematic-gen, L9, wsl2-ubuntu, windows-latest) / Run guest tests",
            # The row must be the IMMEDIATELY enclosing segment.
            "area-ci (schematic) / wsl2 (schematic-gen, L1, wsl2-ubuntu, windows-latest) "
            "/ Run package work / Run guest tests",
        ]:
            self.assertIsNone(parse_job_name(name), name)

    def test_the_documented_projected_names_parse_to_their_cells(self) -> None:
        # The same strings `ci_workflow_contracts.rs::
        # projected_full_names_compose_from_the_declared_names` composes from
        # the workflows; the audit owns no cell and is not a non-producer.
        research = "area-ci (research) / Run package work / test (research, {}, ubuntu-latest, ubuntu-latest)"
        self.assertEqual(
            {"package": "research", "job": "L1", "environment": "ubuntu-latest"},
            parse_job_name(research.format("L1")),
        )
        self.assertEqual(
            {"package": "research", "job": "L2", "environment": "ubuntu-latest"},
            parse_job_name(research.format("L2")),
        )
        self.assertEqual(
            {"package": "schematic-gen", "job": "L1", "environment": "wsl2-ubuntu"},
            parse_job_name(
                "area-ci (schematic) / Run package work / "
                "wsl2 (schematic-gen, L1, wsl2-ubuntu, windows-latest) / Run guest tests"
            ),
        )
        nested_audit = "area-ci (claudine/rendezvous) / Check required results"
        self.assertIsNone(parse_job_name(nested_audit))
        self.assertFalse(is_non_producer(nested_audit))

    def test_a_renamed_native_producer_parses(self) -> None:
        self.assertEqual(
            {"package": "messenger", "job": "L1", "environment": "windows-latest"},
            parse_job_name(self.NATIVE),
        )

    def test_native_windows_and_wsl2_rows_stay_two_cells(self) -> None:
        guest = self.GUEST_L1.replace("schematic-gen", "messenger").replace(
            "schematic", "messenger"
        )
        self.assertNotEqual(
            status_directory(parse_job_name(self.NATIVE)),
            status_directory(parse_job_name(guest)),
        )

    def test_historical_row_names_still_parse(self) -> None:
        cases = {
            "area-ci (messenger) / package-ci / "
            "test (messenger, L1, windows-latest, windows-latest)": (
                "messenger", "L1", "windows-latest",
            ),
            "area-ci (playa) / package-ci / "
            "wsl2 (playa-cli, L1, wsl2-ubuntu, windows-latest) / test (wsl2-ubuntu)": (
                "playa-cli", "L1", "wsl2-ubuntu",
            ),
            "area-ci (playa) / playa-cli / wsl2 / test (wsl2-ubuntu)": (
                "playa-cli", "L1", "wsl2-ubuntu",
            ),
            "area-ci (claudine) / claudine-cli / lint (ubuntu-latest)": (
                "claudine-cli", "lint", "ubuntu-latest",
            ),
        }
        for name, (package, job, environment) in cases.items():
            self.assertEqual(
                {"package": package, "job": job, "environment": environment},
                parse_job_name(name),
                name,
            )

    def test_build_attribution_is_unchanged(self) -> None:
        self.assertEqual("ubuntu-latest", parse_build_job_name("build (ubuntu-latest)"))
        self.assertIsNone(parse_job_name("build (ubuntu-latest)"))

    def test_every_advisory_spelling_is_a_non_producer(self) -> None:
        for name in (
            "Report CI results (advisory)",
            "ci-reporting (advisory)",
            "infrastructure summary (advisory)",
        ):
            self.assertTrue(is_non_producer(name), name)

    def test_the_renamed_and_historical_audit_failures_veto_retry(self) -> None:
        for name in (self.RENAMED_AUDIT, "area-ci (playa) / coverage-audit"):
            with self.subTest(name):
                self.assertFalse(is_non_producer(name))
                self.assertIsNone(parse_job_name(name))
                audit = {**AREA_AUDIT_JOB, "name": name}
                result = classify(
                    [LOST_WSL_JOB, audit],
                    {LOST_WSL_JOB["id"]: LOST_ANNOTATION, audit["id"]: []},
                )
                self.assertEqual([name], result["other_failures"])
                rerun, reason = should_rerun(result, attempt=1)
                self.assertFalse(rerun, reason)

    def test_a_lost_guest_runner_under_the_new_leaf_is_attributed(self) -> None:
        lost = {**LOST_WSL_JOB, "name": self.GUEST_L1}
        result = classify([lost], {lost["id"]: LOST_ANNOTATION})
        [record] = result["runner_lost"]
        self.assertEqual("status-schematic-gen-L1-wsl2-ubuntu", status_directory(record["cell"]))
        rerun, reason = should_rerun(result, attempt=1)
        self.assertTrue(rerun, reason)

    def test_renamed_steps_classify_to_their_stage(self) -> None:
        cases = {
            # Was `test` under the old name, by accident of the words "no test".
            "Check compilation of declared targets": "check",
            "Run planned tests": "test",
            # The old `Companion suites` read as `other`.
            "Run companion test suites": "test",
            "Lint source": "lint",
            "Run companion lint suites": "lint",
            "Verify all expected results reported": "other",
            "Run Level 1 tests from the archive": "archive",
            "Upload WSL2 Level 1 test results": "artifact-upload",
            "Collect guest diagnostics": "other",
            "Collect host diagnostics": "other",
            "Verify required results and policy exceptions": "other",
        }
        for step, stage in cases.items():
            self.assertEqual(stage, failure_stage(step), step)

    def test_the_historical_step_names_keep_their_stages(self) -> None:
        cases = {
            "cargo check (declared kinds no test gate compiles)": "test",
            "Companion suites": "other",
            "L1 tests from the archive": "archive",
            "Upload wsl2-ubuntu L1 JUnit": "artifact-upload",
        }
        for step, stage in cases.items():
            self.assertEqual(stage, failure_stage(step), step)


# ---------------------------------------------------------------------------
# Retry routing through admission (Rule 10)
# ---------------------------------------------------------------------------

REPO = "yankeeinlondon/rusty-biscuit"
RUN_ID = 900
TRIGGER = "1" * 40
ADMITTED = "2" * 40
NEWER_TIP = "3" * 40
ADMISSION_JOB_ID = 5001
ADMISSION_FIXTURE = Path(__file__).resolve().parent / "fixtures" / "run-records" / "admission-v1.json"


def admission_job(mode_full: str | None = "skipped", **edits) -> dict:
    """The exact attempt's `Admit CI request` job; `mode_full=None` drops the step."""
    steps = [{"name": "Set up job", "status": "completed", "conclusion": "success"}]
    if mode_full is not None:
        steps.append({"name": "mode-full", "status": "completed", "conclusion": mode_full})
    job = {
        "id": ADMISSION_JOB_ID, "name": "Admit CI request", "run_attempt": 1,
        "status": "completed", "conclusion": "success", "steps": steps,
    }
    job.update(edits)
    return job


def run_document(**edits) -> dict:
    """GitHub's `/actions/runs/900/attempts/1` for the fixture's push."""
    run = {
        "id": RUN_ID, "run_attempt": 1, "path": ".github/workflows/ci.yml", "event": "push",
        "head_sha": TRIGGER, "head_branch": "main",
        "repository": {"id": 1131837348, "full_name": REPO},
        "head_repository": {"id": 1131837348},
    }
    run.update(edits)
    return run


def zipped(members: dict[str, str]) -> bytes:
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, "w") as archive:
        for name, text in members.items():
            archive.writestr(name, text)
    return buffer.getvalue()


class FakeGitHub:
    """The admission reads `decide` makes, served from memory; anything else raises."""

    def __init__(self, *, admission: str | None = None, listing: dict | None = None,
                 run: dict | None = None, archive: bytes | None = None) -> None:
        text = ADMISSION_FIXTURE.read_text(encoding="utf-8") if admission is None else admission
        self.archive = zipped({"admission.json": text}) if archive is None else archive
        self.listing = listing if listing is not None else {"total_count": 1, "artifacts": [
            {"id": 77, "name": "ci-admission-1", "expired": False, "workflow_run": {"id": RUN_ID}},
        ]}
        self.run = run if run is not None else run_document()
        self.paths: list[str] = []

    def text(self, path: str) -> str:
        self.paths.append(path)
        if path == f"repos/{REPO}/actions/runs/{RUN_ID}/artifacts?name=ci-admission-1&per_page=100":
            return json.dumps(self.listing)
        if path == f"repos/{REPO}/actions/runs/{RUN_ID}/attempts/1":
            return json.dumps(self.run)
        raise RuntimeError(f"unexpected gh api {path}")

    def bytes(self, path: str) -> bytes:
        self.paths.append(path)
        if path == f"repos/{REPO}/actions/artifacts/77/zip":
            return self.archive
        raise RuntimeError(f"unexpected gh api {path}")


class Offline:
    """Fetchers that fail the test if a route that needs no admission reads one."""

    def text(self, path: str) -> str:
        raise AssertionError(f"read {path}")

    bytes = text


def lost_run(*extra: dict) -> tuple[list[dict], dict]:
    jobs = [LOST_WSL_JOB, GATE_JOB, *extra]
    return jobs, classify(jobs, {LOST_WSL_JOB["id"]: LOST_ANNOTATION})


def decision_for(event: str, jobs: list[dict], classification: dict, github, attempt: int = 1) -> dict:
    return decide(
        classification, repo=REPO, run_id=RUN_ID, attempt=attempt, event=event, jobs=jobs,
        fetch_text=github.text, fetch_bytes=github.bytes,
    )


class ScopedRetryTests(unittest.TestCase):
    def test_a_current_admitted_head_reruns_the_admission_job_not_the_trigger(self) -> None:
        jobs, classification = lost_run(admission_job())
        github = FakeGitHub()
        decision = decision_for("push", jobs, classification, github)
        self.assertTrue(decision["rerun"], decision["reason"])
        self.assertEqual("admission", decision["route"])
        self.assertEqual(ADMITTED, decision["admitted_head"])
        self.assertNotEqual(TRIGGER, decision["admitted_head"])
        self.assertEqual(f"repos/{REPO}/actions/jobs/{ADMISSION_JOB_ID}/rerun", decision["endpoint"])
        self.assertEqual((decision["endpoint"], f"admitted head {ADMITTED} is still main's tip"),
                         fence(decision, ADMITTED))
        self.assertNotIn("rerun-failed-jobs", " ".join(github.paths))

    def test_the_admission_attempt_comes_from_the_admission_job(self) -> None:
        jobs, classification = lost_run(admission_job(run_attempt=2))
        decision = decision_for("push", jobs, classification, FakeGitHub())
        # The fake serves only attempt 1's artifact, so attempt 2's is absent.
        self.assertFalse(decision["rerun"])
        self.assertIn("ci-admission-2", decision["reason"])

    def test_a_stale_head_before_the_post_declines(self) -> None:
        jobs, classification = lost_run(admission_job())
        decision = decision_for("push", jobs, classification, FakeGitHub())
        endpoint, reason = fence(decision, NEWER_TIP)
        self.assertIsNone(endpoint)
        self.assertEqual(f"stale: admitted {ADMITTED} but main is now {NEWER_TIP}", reason)
        # The trigger SHA is never a substitute for the admitted head.
        self.assertIsNone(fence(decision, TRIGGER)[0])

    def test_a_malformed_main_tip_is_an_error_not_a_decline(self) -> None:
        jobs, classification = lost_run(admission_job())
        decision = decision_for("push", jobs, classification, FakeGitHub())
        with self.assertRaises(post_merge_report.AdmissionError):
            fence(decision, "")

    def test_no_trusted_admission_declines(self) -> None:
        other_member = zipped({"admission.json": ADMISSION_FIXTURE.read_text(encoding="utf-8"), "x.json": "{}"})
        for label, github, expected in (
            ("artifact missing", FakeGitHub(listing={"total_count": 0, "artifacts": []}), "uploaded no"),
            ("two artifacts", FakeGitHub(listing={"artifacts": [
                {"id": 77, "name": "ci-admission-1", "expired": False, "workflow_run": {"id": RUN_ID}}] * 2}),
             "lists 2"),
            ("expired", FakeGitHub(listing={"artifacts": [
                {"id": 77, "name": "ci-admission-1", "expired": True, "workflow_run": {"id": RUN_ID}}]}),
             "expired"),
            ("another run's artifact", FakeGitHub(listing={"artifacts": [
                {"id": 77, "name": "ci-admission-1", "expired": False, "workflow_run": {"id": 901}}]}),
             "not recorded"),
            ("malformed document", FakeGitHub(admission='{"kind":"ci_admission"'), "admission.json"),
            ("wrong version", FakeGitHub(admission=ADMISSION_FIXTURE.read_text(encoding="utf-8").replace(
                '"schema_version":1', '"schema_version":2')), "/schema_version"),
            ("extra member", FakeGitHub(archive=other_member), "x.json"),
            ("not a zip", FakeGitHub(archive=b"not a zip"), "cannot be read"),
            ("bound to another attempt", FakeGitHub(run=run_document(run_attempt=2)), "/run_attempt"),
            ("bound to another run", FakeGitHub(run=run_document(id=901)), "/id"),
            ("another trigger", FakeGitHub(run=run_document(head_sha=NEWER_TIP)), "/head_sha"),
            ("fork", FakeGitHub(run=run_document(head_repository={"id": 7})), "fork"),
        ):
            with self.subTest(case=label):
                jobs, classification = lost_run(admission_job())
                decision = decision_for("push", jobs, classification, github)
                self.assertFalse(decision["rerun"], decision)
                self.assertIsNone(decision["endpoint"])
                self.assertIsNone(decision["admitted_head"])
                self.assertIn("no trusted admission", decision["reason"])
                self.assertIn(expected, decision["reason"])
                self.assertIn("next push or re-check", decision["reason"])
                self.assertEqual((None, decision["reason"]), fence(decision, ADMITTED))

    def test_an_unreachable_api_declines_instead_of_crashing(self) -> None:
        class Down(FakeGitHub):
            def text(self, path: str) -> str:
                raise RuntimeError("gh api failed after 3 attempts: HTTP 502")

        jobs, classification = lost_run(admission_job())
        decision = decision_for("push", jobs, classification, Down())
        self.assertFalse(decision["rerun"])
        self.assertIn("HTTP 502", decision["reason"])

    def test_a_push_without_an_admission_job_declines(self) -> None:
        jobs, classification = lost_run()
        decision = decision_for("push", jobs, classification, Offline())
        self.assertFalse(decision["rerun"])
        self.assertIn("no `Admit CI request` job", decision["reason"])

    def test_a_push_whose_mode_full_ran_is_ambiguous(self) -> None:
        jobs, classification = lost_run(admission_job("success"))
        decision = decision_for("push", jobs, classification, Offline())
        self.assertFalse(decision["rerun"])
        self.assertIn("ambiguous", decision["reason"])

    def test_a_recheck_dispatch_is_scoped(self) -> None:
        admitted_at = datetime(2026, 11, 22, 12, 0, tzinfo=timezone.utc)
        admission = post_merge_report.build_admission(
            repository=REPO, repository_id=1131837348, run_id=RUN_ID, attempt=1, event="workflow_dispatch",
            mode="recheck", triggering_head=TRIGGER, admitted_head=ADMITTED, admitted_at=admitted_at,
        )
        github = FakeGitHub(admission=json.dumps(admission), run=run_document(event="workflow_dispatch"))
        jobs, classification = lost_run(admission_job("skipped"))
        decision = decision_for("workflow_dispatch", jobs, classification, github)
        self.assertTrue(decision["rerun"], decision["reason"])
        self.assertEqual(f"repos/{REPO}/actions/jobs/{ADMISSION_JOB_ID}/rerun", decision["endpoint"])


class UnscopedRetryTests(unittest.TestCase):
    def test_a_pull_request_reruns_its_failed_jobs(self) -> None:
        jobs, classification = lost_run()
        decision = decision_for("pull_request", jobs, classification, Offline())
        self.assertTrue(decision["rerun"], decision["reason"])
        self.assertEqual(f"repos/{REPO}/actions/runs/{RUN_ID}/rerun-failed-jobs", decision["endpoint"])
        self.assertIsNone(decision["admitted_head"])

    def test_a_positively_full_dispatch_reruns_its_failed_jobs(self) -> None:
        jobs, classification = lost_run(admission_job("success"))
        decision = decision_for("workflow_dispatch", jobs, classification, Offline())
        self.assertTrue(decision["rerun"], decision["reason"])
        self.assertEqual("failed-jobs", decision["route"])
        self.assertEqual(f"repos/{REPO}/actions/runs/{RUN_ID}/rerun-failed-jobs", decision["endpoint"])
        self.assertEqual(decision["endpoint"], fence(decision, NEWER_TIP)[0])

    def test_a_dispatch_without_mode_evidence_is_never_taken_for_full(self) -> None:
        two = [admission_job("success"), admission_job("success", id=5002)]
        for label, extra, expected in (
            ("no admission job", [], "no `Admit CI request` job"),
            ("two admission jobs", two, "2 `Admit CI request` jobs"),
            ("no mode-full step", [admission_job(None)], "no `mode-full` step"),
            ("no steps", [admission_job(steps=None)], "reports no steps"),
            ("mode-full failed", [admission_job("failure")], "concluded `failure`"),
            ("mode-full without a conclusion", [admission_job(None, steps=[{"name": "mode-full"}])],
             "no conclusion"),
        ):
            with self.subTest(case=label):
                jobs, classification = lost_run(*extra)
                decision = decision_for("workflow_dispatch", jobs, classification, Offline())
                self.assertFalse(decision["rerun"], decision)
                self.assertIsNone(decision["endpoint"])
                self.assertIn(expected, decision["reason"])

    def test_another_event_has_no_route(self) -> None:
        jobs, classification = lost_run(admission_job())
        decision = decision_for("schedule", jobs, classification, Offline())
        self.assertFalse(decision["rerun"])
        self.assertIn("`schedule` run has no automatic retry route", decision["reason"])

    def test_a_real_failure_still_declines_before_any_route(self) -> None:
        jobs = [LOST_WSL_JOB, REAL_FAILURE_JOB, admission_job()]
        classification = classify(
            jobs, {LOST_WSL_JOB["id"]: LOST_ANNOTATION, REAL_FAILURE_JOB["id"]: REAL_FAILURE_ANNOTATION}
        )
        for event in ("push", "pull_request", "workflow_dispatch"):
            with self.subTest(event=event):
                decision = decision_for(event, jobs, classification, Offline())
                self.assertFalse(decision["rerun"])
                self.assertIsNone(decision["route"])
                self.assertIn("other than a lost runner", decision["reason"])

    def test_a_second_attempt_still_declines_before_any_route(self) -> None:
        jobs, classification = lost_run(admission_job())
        for event in ("push", "pull_request"):
            with self.subTest(event=event):
                decision = decision_for(event, jobs, classification, Offline(), attempt=2)
                self.assertFalse(decision["rerun"])
                self.assertIn("human", decision["reason"])

    def test_the_advisory_record_job_does_not_veto_a_retry(self) -> None:
        for name in ("Record post-merge observations (advisory)", "post-merge-record"):
            with self.subTest(name=name):
                record = {"id": 9, "name": name, "status": "completed", "conclusion": "failure",
                          "steps": [{"name": "Write the record", "conclusion": "failure"}]}
                self.assertTrue(is_non_producer(name))
                jobs, classification = lost_run(record, admission_job())
                decision = decision_for("push", jobs, classification, FakeGitHub())
                self.assertTrue(decision["rerun"], decision["reason"])

    def test_retry_route_is_pure_over_the_job_listing(self) -> None:
        self.assertEqual("admission", retry_route("push", [admission_job()])["route"])
        self.assertEqual(ADMISSION_JOB_ID, retry_route("push", [admission_job()])["admission_job_id"])
        self.assertIsNone(retry_route("push", [admission_job(id=None)])["route"])


class FenceCliTests(unittest.TestCase):
    def call(self, decision: dict, tip: str) -> tuple[int, str, str]:
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "decision.json"
            path.write_text(json.dumps(decision), encoding="utf-8")
            out, err = io.StringIO(), io.StringIO()
            with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
                code = runner_loss.main(["fence", "--decision", str(path), "--main-tip", tip])
            return code, out.getvalue(), err.getvalue()

    def scoped(self) -> dict:
        jobs, classification = lost_run(admission_job())
        return decision_for("push", jobs, classification, FakeGitHub())

    def test_a_current_head_prints_the_endpoint(self) -> None:
        self.assertEqual((0, f"repos/{REPO}/actions/jobs/{ADMISSION_JOB_ID}/rerun\n", ""),
                         self.call(self.scoped(), ADMITTED))

    def test_a_stale_head_exits_3(self) -> None:
        self.assertEqual((3, "", f"stale: admitted {ADMITTED} but main is now {NEWER_TIP}\n"),
                         self.call(self.scoped(), NEWER_TIP))

    def test_a_malformed_tip_exits_1(self) -> None:
        code, out, err = self.call(self.scoped(), "main")
        self.assertEqual((1, ""), (code, out))
        self.assertIn("--main-tip", err)


if __name__ == "__main__":
    unittest.main()
