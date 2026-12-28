#!/usr/bin/env python3
"""The `ci_admission` contract of `post_merge_report.py`.

The positive fixture `fixtures/run-records/admission-v1.json` is the writer's
own output, and the Rust reader (`evidence_client::run_records`) reads the
same file, so the two readers are pinned to one document.
"""
from __future__ import annotations

import contextlib
import copy
import hashlib
import io
import json
import os
import shutil
import tempfile
import unittest
from datetime import datetime, timezone
from pathlib import Path

import artifact_binding
import post_merge_report
import schema
from real_planner import real_planner, warm
from post_merge_report import (
    AdmissionError,
    StaleAdmission,
    bind_admission,
    build_admission,
    read_admission,
    require_current,
)

HERE = Path(__file__).resolve().parent
FIXTURE = HERE / "fixtures" / "run-records" / "admission-v1.json"
TRIGGER = "1" * 40
ADMITTED = "2" * 40


def fixture() -> dict:
    return json.loads(FIXTURE.read_text(encoding="utf-8"))


def run_attempt(**edits) -> dict:
    """GitHub's `/actions/runs/900/attempts/1` for the fixture's request."""
    run = {
        "id": 900, "run_attempt": 1, "path": ".github/workflows/ci.yml", "event": "push", "status": "in_progress",
        "head_sha": TRIGGER, "head_branch": "main",
        "repository": {"id": 1131837348, "full_name": "yankeeinlondon/rusty-biscuit"},
        "head_repository": {"id": 1131837348},
    }
    run.update(edits)
    return run


def problems_of(document: dict) -> list[str]:
    try:
        read_admission(json.dumps(document), "admission.json")
    except AdmissionError as error:
        return error.problems
    raise AssertionError(f"accepted {document}")


class WriterTests(unittest.TestCase):
    def test_the_fixture_is_the_writers_output(self) -> None:
        document = fixture()
        admitted_at = datetime.strptime(document["admitted_at"], "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=timezone.utc)
        built = build_admission(
            repository="yankeeinlondon/rusty-biscuit", repository_id=1131837348, run_id=900, attempt=1,
            event="push", mode="push", triggering_head=TRIGGER, admitted_head=ADMITTED, admitted_at=admitted_at,
        )
        self.assertEqual(FIXTURE.read_text(encoding="utf-8"), schema.canonical(built) + "\n")
        self.assertEqual(document, read_admission(FIXTURE.read_text(encoding="utf-8"), str(FIXTURE)))

    def test_the_writer_records_utc_and_refuses_what_would_not_read_back(self) -> None:
        local = datetime(2026, 11, 20, 12, 0, 0).astimezone()
        built = build_admission(
            repository="o/r", repository_id=1, run_id=2, attempt=1, event="workflow_dispatch", mode="recheck",
            triggering_head=TRIGGER, admitted_head=ADMITTED, admitted_at=local,
        )
        self.assertTrue(built["admitted_at"].endswith("Z"))
        with self.assertRaises(AdmissionError) as caught:
            build_admission(
                repository="o/r", repository_id=1, run_id=2, attempt=1, event="workflow_dispatch", mode="push",
                triggering_head=TRIGGER, admitted_head=ADMITTED,
            )
        self.assertIn("/mode", str(caught.exception))


class ReaderShapeTests(unittest.TestCase):
    def assert_refused(self, document: dict, pointer: str) -> None:
        problems = problems_of(document)
        self.assertTrue(any(problem.startswith(f"{pointer}:") for problem in problems), problems)

    def test_each_field_is_absent_null_wrong_type_and_empty_refused(self) -> None:
        for name in post_merge_report.ADMISSION_FIELDS[2:]:
            for label, edit in (
                ("absent", lambda document, name=name: document.pop(name)),
                ("null", lambda document, name=name: document.__setitem__(name, None)),
                ("wrong type", lambda document, name=name: document.__setitem__(name, [])),
                ("empty", lambda document, name=name: document.__setitem__(name, "")),
            ):
                with self.subTest(field=name, shape=label):
                    document = fixture()
                    edit(document)
                    self.assert_refused(document, f"/{name}")

    def test_each_field_rejects_one_bad_value_of_its_validator(self) -> None:
        for name, value in (
            ("repository", "rusty-biscuit"),
            ("repository_id", 0),
            ("workflow_path", ".github/workflows/other.yml"),
            ("run_id", True),
            ("attempt", 1.0),
            ("event", "pull_request"),
            ("mode", "full"),
            ("triggering_head", "A" * 40),
            ("admitted_head", "2" * 39),
            ("admitted_at", "2026-11-20T10:00:00+00:00"),
        ):
            with self.subTest(field=name):
                document = fixture()
                document[name] = value
                self.assert_refused(document, f"/{name}")

    def test_an_invalid_calendar_time_and_a_fraction_are_told_apart(self) -> None:
        document = fixture()
        document["admitted_at"] = "2026-13-01T10:00:00Z"
        self.assert_refused(document, "/admitted_at")
        document["admitted_at"] = "2026-11-20T10:00:00.25Z"
        self.assertEqual(document, read_admission(json.dumps(document), "admission.json"))

    def test_event_and_mode_must_pair(self) -> None:
        for event, mode in (("push", "recheck"), ("workflow_dispatch", "push")):
            with self.subTest(event=event, mode=mode):
                document = fixture()
                document.update(event=event, mode=mode)
                self.assertEqual([f"/mode: is {mode!r}, but a {event} request is admitted as "
                                  f"{post_merge_report.MODE_OF_EVENT[event]!r}"], problems_of(document))

    def test_every_problem_is_reported_and_unknown_fields_are_refused(self) -> None:
        document = fixture()
        document.update(run_id=0, attempt=0, extra=1)
        problems = problems_of(document)
        self.assertEqual(3, len(problems), problems)
        self.assertIn("/extra: is not a field of this document", problems)

    def test_a_wrong_version_is_reported_before_any_field(self) -> None:
        document = fixture()
        document.update(schema_version=2, run_id=None)
        self.assertEqual(
            ["/schema_version: incompatible ci_admission version 2; this reader reads 1"], problems_of(document)
        )
        document["schema_version"] = True
        self.assertEqual(1, len(problems_of(document)))
        document = fixture()
        document["kind"] = "ci_artifact_binding"
        self.assertEqual(["/kind: is 'ci_artifact_binding', expected 'ci_admission'"], problems_of(document))

    def test_duplicate_keys_and_trailing_content_are_refused_with_their_source(self) -> None:
        text = FIXTURE.read_text(encoding="utf-8")
        for label, bad in (
            ("duplicate", text.replace('"attempt":1', '"attempt":1,"attempt":1')),
            ("trailing", text + "{}"),
            ("not JSON", text[:-5]),
        ):
            with self.subTest(case=label), self.assertRaises(AdmissionError) as caught:
                read_admission(bad, "ci-admission-1/admission.json")
            self.assertTrue(str(caught.exception).startswith("ci-admission-1/admission.json: "), caught.exception)


class BindingTests(unittest.TestCase):
    def test_a_matching_run_attempt_yields_the_admitted_head(self) -> None:
        self.assertEqual(ADMITTED, bind_admission(fixture(), run_attempt()))

    def test_each_mismatch_with_github_is_refused(self) -> None:
        for label, run, pointer in (
            ("another repository", run_attempt(repository={"id": 7, "full_name": "yankeeinlondon/rusty-biscuit"}),
             "/repository/id"),
            ("renamed repository", run_attempt(repository={"id": 1131837348, "full_name": "o/r"}),
             "/repository/full_name"),
            ("fork", run_attempt(head_repository={"id": 7}), "/head_repository/id"),
            ("workflow", run_attempt(path=".github/workflows/release.yml"), "/path"),
            ("branch", run_attempt(head_branch="feature"), "/head_branch"),
            ("event", run_attempt(event="workflow_dispatch"), "/event"),
            ("run", run_attempt(id=901), "/id"),
            ("attempt", run_attempt(run_attempt=2), "/run_attempt"),
            ("triggering head", run_attempt(head_sha="3" * 40), "/head_sha"),
        ):
            with self.subTest(case=label), self.assertRaises(AdmissionError) as caught:
                bind_admission(fixture(), run)
            self.assertTrue(any(problem.startswith(f"{pointer}:") for problem in caught.exception.problems),
                            caught.exception.problems)

    def test_a_malformed_run_document_is_located(self) -> None:
        run = run_attempt()
        del run["head_repository"]
        run["head_sha"] = None
        with self.assertRaises(AdmissionError) as caught:
            bind_admission(fixture(), run, "run.json")
        self.assertEqual(["/head_sha: is null", "/head_repository/id: is absent"], caught.exception.problems)


class CliTests(unittest.TestCase):
    def call(self, *argv: str) -> tuple[int, str, str]:
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = post_merge_report.main(list(argv))
        return code, out.getvalue(), err.getvalue()

    def write_args(self, out: Path, mode: str = "push") -> list[str]:
        return [
            "admission", "write", "--repository", "yankeeinlondon/rusty-biscuit", "--repository-id", "1131837348",
            "--run-id", "900", "--attempt", "1", "--event", "push", "--mode", mode,
            "--triggering-head", TRIGGER, "--admitted-head", ADMITTED, "--out", str(out),
        ]

    def test_write_then_head_prints_the_admitted_head(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            admission, run = Path(temp) / "admission.json", Path(temp) / "run.json"
            self.assertEqual(0, self.call(*self.write_args(admission))[0])
            run.write_text(json.dumps(run_attempt()), encoding="utf-8")
            self.assertEqual((0, ADMITTED + "\n", ""), self.call(
                "admission", "head", "--admission", str(admission), "--run", str(run)))

    def test_a_bad_input_is_located_and_writes_nothing(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            admission = Path(temp) / "admission.json"
            code, out, err = self.call(*self.write_args(admission, mode="recheck"))
            self.assertEqual((1, ""), (code, out))
            self.assertIn("/mode", err)
            self.assertEqual([], list(Path(temp).iterdir()))

            document = copy.deepcopy(fixture())
            document["attempt"] = 0
            admission.write_text(json.dumps(document), encoding="utf-8")
            run = Path(temp) / "run.json"
            run.write_text(json.dumps(run_attempt()), encoding="utf-8")
            code, out, err = self.call("admission", "head", "--admission", str(admission), "--run", str(run))
            self.assertEqual((1, ""), (code, out))
            self.assertIn(f"{admission}: /attempt:", err)


class RecheckTests(unittest.TestCase):
    """`admission recheck`: a rerun attempt's fence against main's tip."""

    def recheck(self, main_tip: str, run: dict | None = None) -> tuple[int, str, str]:
        with tempfile.TemporaryDirectory() as temp:
            admission, run_file = Path(temp) / "admission.json", Path(temp) / "run.json"
            admission.write_text(FIXTURE.read_text(encoding="utf-8"), encoding="utf-8")
            run_file.write_text(json.dumps(run or run_attempt()), encoding="utf-8")
            out, err = io.StringIO(), io.StringIO()
            with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
                code = post_merge_report.main([
                    "admission", "recheck", "--admission", str(admission), "--run", str(run_file),
                    "--main-tip", main_tip,
                ])
            return code, out.getvalue(), err.getvalue()

    def test_a_current_head_is_printed(self) -> None:
        self.assertEqual((0, ADMITTED + "\n", ""), self.recheck(ADMITTED))

    def test_a_stale_head_exits_3_with_one_diagnostic_line(self) -> None:
        stale_tip = "4" * 40
        self.assertEqual(
            (3, "", f"stale: admitted {ADMITTED} but main is now {stale_tip}\n"), self.recheck(stale_tip)
        )

    def test_the_triggering_head_is_never_a_substitute(self) -> None:
        self.assertEqual(3, self.recheck(TRIGGER)[0])

    def test_a_malformed_main_tip_is_refused(self) -> None:
        for tip in ("", "4" * 39, "A" * 40, "main"):
            with self.subTest(tip=tip):
                code, out, err = self.recheck(tip)
                self.assertEqual((1, ""), (code, out))
                self.assertIn("--main-tip:", err)

    def test_an_admission_bound_to_another_attempt_is_refused(self) -> None:
        code, out, err = self.recheck(ADMITTED, run_attempt(run_attempt=2))
        self.assertEqual((1, ""), (code, out))
        self.assertIn("/run_attempt:", err)

    def test_require_current_is_the_pure_fence(self) -> None:
        self.assertEqual(ADMITTED, require_current(ADMITTED, ADMITTED))
        with self.assertRaises(StaleAdmission) as caught:
            require_current(ADMITTED, TRIGGER)
        self.assertEqual((ADMITTED, TRIGGER), (caught.exception.admitted_head, caught.exception.main_tip))
        with self.assertRaises(AdmissionError):
            require_current(ADMITTED, None)


# ---------------------------------------------------------------------------
# The run record (`ci_post_merge_record` version 1)
# ---------------------------------------------------------------------------
#
# The plans under `fixtures/run-records/` are the real planner's output for a
# two-area synthetic workspace (`alpha`, `beta`, L1 on all four environments
# and lint on Linux): `plan-push-full.json` from full-recovery anchors,
# `plan-push-mixed.json` that plan with accepted cells applied (`ci-planner
# apply --selection --accepted-cells`) overlaying one reused pass, one known failure, and one conflict, and
# `plan-push-inherited.json` from certified anchors covering every cell, so
# it executes nothing. `slice-mixed-alpha/` is `ci-rollup rollup --area
# alpha` over the mixed plan with no artifacts. The jobs and run documents
# below follow GitHub's REST shapes; no tool produces them offline.

RECORDS = HERE / "fixtures" / "run-records"
#: The writer's output for the mixed scenario, at the version it writes.
RECORD_FIXTURE = RECORDS / "post-merge-record-v2.json"
#: The frozen version-1 record: history the reader still accepts.
RECORD_FIXTURE_V1 = RECORDS / "post-merge-record-v1.json"
CREATED = "2026-11-22T12:00:00Z"
REPOSITORY = "yankeeinlondon/rusty-biscuit"
URL = "https://github.com/yankeeinlondon/rusty-biscuit/actions/runs/900"


def plan_of(name: str) -> dict:
    return json.loads((RECORDS / f"plan-push-{name}.json").read_text(encoding="utf-8"))


def area_jobs(plan: dict) -> list[tuple[str, dict]]:
    """`(job name, cell)` for each executing cell, as the area workflows label them."""
    named = []
    for cell in plan["cells"]:
        if cell["execution"] != "execute":
            continue
        area, package, environment, gate = cell["area"], cell["package"], cell["environment"], cell["gate"]
        prefix = f"area-ci ({area}) / Run package work"
        if environment == "wsl2-ubuntu":
            name = f"{prefix} / wsl2 ({package}, {gate}, wsl2-ubuntu, windows-latest) / Run guest tests"
        elif gate == "lint":
            name = f"{prefix} / lint ({package}, lint, {environment}, {environment})"
        else:
            name = f"{prefix} / test ({package}, {gate}, {environment}, {environment})"
        named.append((name, cell))
    return named


class Scenario:
    """One attempt's record inputs, written to a scratch directory.

    Every job succeeds in attempt 1, every slice proves its cells, and every
    build succeeds, unless a test edits `jobs`, `outcomes`, `builds`, or the
    `retained` attempts before calling `write`.
    """

    def __init__(self, test: unittest.TestCase, plan: str | None = "full", *, attempt: int = 1, mode: str = "push") -> None:
        scratch = tempfile.TemporaryDirectory()
        test.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.plan = plan_of(plan) if plan else None
        self.plan_text = (RECORDS / f"plan-push-{plan}.json").read_text(encoding="utf-8") if plan else ""
        self.head = self.plan["head"] if self.plan else ADMITTED
        self.attempt = attempt
        self.mode = mode
        self.admission_attempt = 1
        self.scope_attempt = 1
        self.run = {
            "id": 900, "run_attempt": attempt, "path": ".github/workflows/ci.yml",
            "event": "push" if mode == "push" else "workflow_dispatch", "status": "in_progress", "conclusion": None,
            "created_at": CREATED, "run_started_at": "2026-11-22T12:00:04Z", "html_url": URL,
            "head_sha": TRIGGER, "head_branch": "main",
            "repository": {"id": 1131837348, "full_name": REPOSITORY}, "head_repository": {"id": 1131837348},
        }
        self.jobs: list[dict] = []
        self.add_job("Admit CI request", minute=1)
        self.add_job("Choose required work", minute=2)
        #: area → the attempt its audit job (and slice) is from.
        self.audit_attempts: dict[str, int] = {}
        #: cell key → proof disposition; absent means `proven`.
        self.outcomes: dict[tuple[str, str, str], str] = {}
        self.failed_tests: dict[tuple[str, str, str], list[str]] = {}
        #: build key → (result, stage) its owner reports; absent means success.
        self.build_results: dict[str, tuple[str, str]] = {}
        #: build key → the `build-classification.json` its owner publishes:
        #: a document, raw text, or `None` for none. Absent means the
        #: producer's own: built for a successful status, else interrupted.
        self.classifications: dict[str, dict | str | None] = {}
        #: Slices of earlier attempts lying in the download, by `(area, attempt)`.
        self.stale_slices: list[tuple[str, int]] = []
        if self.plan:
            for producer in sorted({build["producer"] for build in self.plan["builds"]}):
                self.add_job(f"build ({producer})", minute=5)
            for name, _ in area_jobs(self.plan):
                self.add_job(name, minute=10)
            for area in sorted({cell["area"] for cell in self.plan["cells"]}):
                self.add_job(f"area-ci ({area}) / Check required results", minute=30)
                self.audit_attempts[area] = 1

    def add_job(self, name: str, *, minute: int, attempt: int = 1, conclusion: str | None = "success",
                status: str = "completed", steps: list[dict] | None = None) -> dict:
        job = {
            "id": 7000 + len(self.jobs), "run_id": 900, "run_attempt": attempt, "name": name,
            "status": status, "conclusion": conclusion,
            "started_at": f"2026-11-22T12:{minute:02d}:00Z",
            "html_url": f"{URL}/job/{7000 + len(self.jobs)}",
            "steps": steps if steps is not None else [{"name": "Run the step", "status": "completed", "conclusion": conclusion}],
        }
        self.jobs.append(job)
        return job

    def job(self, name: str) -> dict:
        [job] = [job for job in self.jobs if job["name"] == name]
        return job

    def cell_job(self, package: str, environment: str, gate: str) -> dict:
        [job] = [job for job, cell in ((self.job(name), cell) for name, cell in area_jobs(self.plan))
                 if (cell["package"], cell["environment"], cell["gate"]) == (package, environment, gate)]
        return job

    def rerun(self, job: dict, *, conclusion: str | None = "success", minute: int = 50) -> None:
        """`job` ran again in this attempt."""
        job.update(run_attempt=self.attempt, conclusion=conclusion, started_at=f"2026-11-22T13:{minute:02d}:00Z")

    def proof(self, area: str) -> dict:
        cells = []
        for cell in sorted(self.plan["cells"], key=lambda cell: (cell["package"], cell["environment"], cell["gate"])):
            if cell["area"] != area:
                continue
            key = (cell["package"], cell["environment"], cell["gate"])
            default = {"known-failure": "failed", "accepted-gap": "accepted-gap"}.get(cell["state"], "proven")
            disposition = self.outcomes.get(key, default)
            cells.append({**dict(zip(("package", "environment", "gate"), key)), "disposition": disposition,
                          "findings": [] if disposition == "proven" else ["cell-" + disposition]})
        return {"kind": "ci_slice_proof", "schema_version": 1, "cells": cells, "global_findings": []}

    def results(self, area: str) -> dict:
        cells = []
        for cell in self.plan["cells"]:
            if cell["area"] == area:
                key = (cell["package"], cell["environment"], cell["gate"])
                entry = {"package": key[0], "environment": key[1], "tier": key[2], "state": "PASS"}
                if key in self.failed_tests:
                    entry["failed_tests"] = self.failed_tests[key]
                cells.append(entry)
        return {"schema_version": 5, "cells": cells}

    def write_slice(self, area: str, attempt: int, *, proof: dict | None = None) -> Path:
        directory = self.root / "artifacts" / f"ci-results-{area}-{attempt}"
        directory.mkdir(parents=True)
        (directory / f"ci-results-{area}.json").write_text(json.dumps(self.results(area)), encoding="utf-8")
        (directory / "coverage-proof.json").write_text(json.dumps(proof or self.proof(area)), encoding="utf-8")
        audit = self.job(f"area-ci ({area}) / Check required results")
        artifact_binding.write_binding(
            directory, members=[f"ci-results-{area}.json", "coverage-proof.json"], run_id=900,
            source_attempt=attempt, admitted_head=self.head, plan_sha256=self.plan_sha256(),
            artifact=f"ci-results-{area}", area=area, producer_job_id=audit["id"],
        )
        return directory

    def plan_sha256(self) -> str:
        return hashlib.sha256(self.plan_text.encode("utf-8")).hexdigest()

    def write_inputs(self) -> dict:
        admission = build_admission(
            repository=REPOSITORY, repository_id=1131837348, run_id=900, attempt=self.admission_attempt,
            event=self.run["event"], mode=self.mode, triggering_head=TRIGGER, admitted_head=self.head,
            admitted_at=datetime(2026, 11, 22, 12, 1, 30, tzinfo=timezone.utc),
        )
        self.job("Admit CI request")["run_attempt"] = self.admission_attempt
        if self.plan:
            self.job("Choose required work")["run_attempt"] = self.scope_attempt
        files = {
            "admission": self.root / "admission.json",
            "run": self.root / "run.json",
            "jobs": self.root / "jobs.json",
            "plan": self.root / "resolved-plan.json",
        }
        files["admission"].write_text(schema.canonical(admission) + "\n", encoding="utf-8")
        files["run"].write_text(json.dumps(self.run), encoding="utf-8")
        files["jobs"].write_text(json.dumps([{"total_count": len(self.jobs), "jobs": self.jobs}]), encoding="utf-8")
        (self.root / "artifacts").mkdir(exist_ok=True)
        if self.plan:
            files["plan"].write_text(self.plan_text, encoding="utf-8")
            for area, attempt in self.audit_attempts.items():
                if not (self.root / "artifacts" / f"ci-results-{area}-{attempt}").exists():
                    self.write_slice(area, attempt)
            for area, attempt in self.stale_slices:
                self.write_slice(area, attempt)
            for build in self.plan["builds"]:
                self.write_build_status(build)
        return files

    def write_build_status(self, build: dict) -> None:
        if build["key"] in self.build_results and self.build_results[build["key"]] is None:
            return
        result, stage = self.build_results.get(build["key"]) or ("success", "publish")
        name = f"build-status-{build['package']}-{build['producer']}-{build['key']}"
        directory = self.root / "artifacts" / name
        directory.mkdir(parents=True)
        (directory / "build-status.json").write_text(json.dumps({
            "schema_version": 1, "key": build["key"], "package": build["package"], "producer": build["producer"],
            "artifact": build["artifact"], "result": result, "stage": stage,
        }), encoding="utf-8")
        members = ["build-status.json"]
        classification = self.classifications.get(build["key"], classification_of(build, result))
        if classification is not None:
            text = classification if isinstance(classification, str) else json.dumps(classification)
            (directory / post_merge_report.CLASSIFICATION_MEMBER).write_text(text, encoding="utf-8")
            members.append(post_merge_report.CLASSIFICATION_MEMBER)
        owner = self.job(f"build ({build['producer']})")
        artifact_binding.write_binding(
            directory, members=members, run_id=900, source_attempt=owner["run_attempt"],
            admitted_head=self.head, plan_sha256=self.plan_sha256(), artifact=name, area=None,
            producer_job_id=owner["id"],
        )

    def record(self, *, with_plan: bool = True) -> dict:
        files = self.write_inputs()
        return post_merge_report.write_record(
            admission_path=files["admission"], run_path=files["run"], jobs_path=files["jobs"],
            artifacts=self.root / "artifacts",
            plan_path=files["plan"] if self.plan and with_plan else None,
            scope_attempt=self.scope_attempt if self.plan and with_plan else None,
        )


def archive_of(build: dict) -> dict:
    """A stand-in archive identity: the key as the realized digest, and a
    SHA-256 naming the build as its BLAKE3."""
    name = f"{build['package']}-{build['producer']}-{build['key']}"
    return {"realized_digest": build["key"], "archive_blake3": hashlib.sha256(name.encode()).hexdigest()}


def classification_of(build: dict, result: str = "success", **edits) -> dict:
    """`build-classification.json` as the producer and publisher write it: a
    built and uploaded archive, or a compile stage that ended without a
    structured error."""
    document = {
        "kind": "ci_build_classification", "schema_version": 1, "package": build["package"], "key": build["key"],
        "producer": build["producer"], "artifact": build["artifact"], "outcome": "built", "stage": None,
        "completed_stages": ["preflight", "setup", "compile", "archive", "manifest", "upload"],
        "archive": archive_of(build), "diagnostic": None,
    }
    if result != "success":
        document.update(outcome="infrastructure", stage="compile", completed_stages=["preflight", "setup"], archive=None,
                        diagnostic={"failure_class": "build-interrupted", "compiler_code": None,
                                    "text": "`cargo nextest archive` failed with exit code 101"})
    document.update(edits)
    return document


def compile_failure(build: dict) -> dict:
    return classification_of(build, "failure", outcome="compile-failed", diagnostic={
        "failure_class": "compiler-error", "compiler_code": "E0308",
        "text": "error[E0308]: mismatched types\n --> src/lib.rs:1:20"})


def builds_of(record: dict) -> dict[tuple[str, str], dict]:
    return {(build["package"], build["producer"]): build for build in record["builds"]}


def cells_of(record: dict) -> dict[tuple[str, str, str], dict]:
    return {(cell["package"], cell["environment"], cell["gate"]): cell for cell in record["cells"]}


def environments_of(record: dict) -> dict[str, dict]:
    return {row["environment"]: row for row in record["environments"]}


class RecordFixtureTests(unittest.TestCase):
    def test_the_fixtures_are_the_tools_output(self) -> None:
        for name in ("full", "mixed", "inherited"):
            self.assertEqual([], schema.validate_resolved_plan(plan_of(name), "2026-11-22"), name)
        tool = json.loads((RECORDS / "slice-mixed-alpha" / "coverage-proof.json").read_text(encoding="utf-8"))
        scenario = Scenario(self, "mixed")
        scenario.outcomes = {(c["package"], c["environment"], c["gate"]): c["disposition"] for c in tool["cells"]}
        built = scenario.proof("alpha")
        self.assertEqual([(c["package"], c["environment"], c["gate"], c["disposition"]) for c in tool["cells"]],
                         [(c["package"], c["environment"], c["gate"], c["disposition"]) for c in built["cells"]])
        self.assertEqual(set(tool), set(built))
        self.assertEqual(set(tool["cells"][0]), set(built["cells"][0]))
        for member, problems_of in (("coverage-proof.json", post_merge_report._proof_problems),
                                    ("ci-results-alpha.json", post_merge_report._result_problems)):
            text = (RECORDS / "slice-mixed-alpha" / member).read_text(encoding="utf-8")
            self.assertEqual([], problems_of(schema.loads_strict(text)), member)

    def test_the_record_fixture_is_the_writers_output_and_round_trips_byte_identically(self) -> None:
        record = MixedScenarioTests.mixed(self).record()
        self.assertEqual(2, record["schema_version"])
        text = schema.canonical(record) + "\n"
        self.assertEqual(RECORD_FIXTURE.read_text(encoding="utf-8"), text)
        again = post_merge_report.read_record(text, str(RECORD_FIXTURE))
        self.assertEqual(text, schema.canonical(again) + "\n")
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        out = Path(scratch.name) / "post-merge-record.json"
        post_merge_report._write(out, again)
        self.assertEqual(text, out.read_text(encoding="utf-8"))

    def test_the_frozen_version_one_record_still_reads_and_round_trips(self) -> None:
        text = RECORD_FIXTURE_V1.read_text(encoding="utf-8")
        record = post_merge_report.read_record(text, str(RECORD_FIXTURE_V1))
        self.assertEqual(1, record["schema_version"])
        self.assertEqual(text, schema.canonical(record) + "\n")
        self.assertFalse(set(post_merge_report.BUILD_V2_FIELDS) & set(record["builds"][0]))

    def test_each_record_version_admits_exactly_its_own_build_fields(self) -> None:
        v1 = json.loads(RECORD_FIXTURE_V1.read_text(encoding="utf-8"))
        v2 = json.loads(RECORD_FIXTURE.read_text(encoding="utf-8"))
        extended = {**v1, "builds": [v2["builds"][0], *v1["builds"][1:]]}
        self.assertIn("/builds/0/outcome: is not a field of this document", post_merge_report.record_problems(extended))
        bare = {**v2, "builds": [v1["builds"][0], *v2["builds"][1:]]}
        for field in post_merge_report.BUILD_V2_FIELDS:
            self.assertIn(f"/builds/0/{field}: is required", post_merge_report.record_problems(bare))

    def test_version_two_build_rows_keep_the_classification_invariants(self) -> None:
        v2 = json.loads(RECORD_FIXTURE.read_text(encoding="utf-8"))
        row = v2["builds"][0]
        diagnostic = {"failure_class": "compiler-error", "compiler_code": "E0308", "text": "error[E0308]"}
        for edit, problem in (
            ({"archive": None}, "/builds/0/archive: is given exactly when the outcome is built or compatible-reuse"),
            ({"completed_stages": ["preflight"]}, "/builds/0/completed_stages: must include compile"),
            ({"result": "failure"}, "/builds/0/outcome: is built only over a successful status"),
            ({"outcome": "compile-failed", "archive": None, "diagnostic": diagnostic},
             "/builds/0/stage: a compile failure stops at compile and never completes it"),
            ({"outcome": "infrastructure", "archive": None, "diagnostic": None},
             "/builds/0/diagnostic: is required for an infrastructure failure"),
            ({"completed_stages": ["compile", "setup"]}, "/builds/0/completed_stages: must be"),
            ({"diagnostic": {**diagnostic, "text": "bell\u0007"}}, "/builds/0/diagnostic: must be"),
        ):
            with self.subTest(edit=edit):
                problems = post_merge_report.record_problems({**v2, "builds": [{**row, **edit}, *v2["builds"][1:]]})
                self.assertTrue(any(p.startswith(problem) for p in problems), problems)
        self.assertIn("/builds: repeats a planned build", post_merge_report.record_problems({**v2, "builds": [row, row]}))

    def test_build_results_mirror_the_build_status_reader(self) -> None:
        import build_status
        self.assertEqual(build_status.RESULTS, post_merge_report.BUILD_RESULTS)


class AdmittedRunTests(unittest.TestCase):
    def test_an_all_green_attempt_proves_every_cell_and_build(self) -> None:
        record = Scenario(self, "full").record()
        self.assertEqual([], post_merge_report.record_problems(record))
        self.assertEqual("push", record["admission"]["mode"])
        self.assertEqual(1, record["scope_attempt"])
        self.assertIsNone(record["plan_unavailable_reason"])
        self.assertEqual({"proven"}, {cell["disposition"] for cell in record["cells"]})
        self.assertEqual({"executed"}, {cell["provenance"] for cell in record["cells"]})
        self.assertEqual(10, len(record["cells"]))
        self.assertEqual({("success", "publish")}, {(b["result"], b["stage"]) for b in record["builds"]})
        linux = [b for b in record["builds"] if b["producer"] == "ubuntu-latest"]
        self.assertEqual(
            [["ubuntu-latest", "wsl2-ubuntu"]] * 2,
            [[cell["environment"] for cell in build["affected_cells"]] for build in linux],
        )
        for row in record["environments"]:
            self.assertEqual(("full", None, "policy-uncertified", "proven"),
                             (row["mode"], row["anchor"], row["reason"], row["coverage"]))
        job = cells_of(record)[("alpha", "windows-latest", "L1")]["job_url"]
        self.assertTrue(job.startswith(f"{URL}/job/"))

    def test_the_plan_digest_is_of_its_exact_bytes(self) -> None:
        scenario = Scenario(self, "full")
        self.assertEqual(scenario.plan_sha256(), scenario.record()["plan_sha256"])

    def test_two_writes_of_the_same_inputs_are_byte_identical(self) -> None:
        scenario = Scenario(self, "full")
        files = scenario.write_inputs()
        outputs = []
        for name in ("one.json", "two.json"):
            out = scenario.root / name
            code = post_merge_report.main([
                "record", "write", "--admission", str(files["admission"]), "--run", str(files["run"]),
                "--jobs", str(files["jobs"]), "--plan", str(files["plan"]), "--scope-attempt", "1",
                "--artifacts", str(scenario.root / "artifacts"), "--out", str(out),
            ])
            self.assertEqual(0, code)
            outputs.append(out.read_bytes())
        self.assertEqual(outputs[0], outputs[1])
        stdout = io.StringIO()
        with contextlib.redirect_stdout(stdout):
            self.assertEqual(0, post_merge_report.main(["record", "read", "--record", str(scenario.root / "one.json")]))
        self.assertEqual(outputs[0].decode("utf-8"), stdout.getvalue())


class FailureStageTests(unittest.TestCase):
    def test_a_failure_before_scope_still_writes_a_record_naming_why_there_is_no_plan(self) -> None:
        scenario = Scenario(self, "full")
        scenario.job("Choose required work").update(conclusion="failure")
        record = scenario.record(with_plan=False)
        self.assertEqual("scope-failed", record["plan_unavailable_reason"])
        self.assertEqual((None, None, [], [], []), (
            record["plan_sha256"], record["scope_attempt"], record["cells"], record["builds"], record["environments"],
        ))
        self.assertEqual([], post_merge_report.record_problems(record))

    def test_each_scope_ending_has_its_own_missing_plan_reason(self) -> None:
        for edit, reason in (
            ({"conclusion": "cancelled"}, "scope-cancelled"),
            ({"conclusion": "skipped"}, "scope-skipped"),
            ({"status": "in_progress", "conclusion": None}, "scope-incomplete"),
            ({}, "plan-artifact-unavailable"),
            (None, "scope-not-listed"),
        ):
            with self.subTest(reason=reason):
                scenario = Scenario(self, None)
                if edit is None:
                    scenario.jobs.remove(scenario.job("Choose required work"))
                else:
                    scenario.job("Choose required work").update(edit)
                self.assertEqual(reason, scenario.record()["plan_unavailable_reason"])

    def test_a_failure_before_build_publication_blocks_only_its_consumers(self) -> None:
        scenario = Scenario(self, "full")
        [linux] = [b for b in scenario.plan["builds"] if b["package"] == "alpha" and b["producer"] == "ubuntu-latest"]
        scenario.build_results[linux["key"]] = ("failure", "produce")
        scenario.job("build (ubuntu-latest)")["conclusion"] = "failure"
        for environment in ("ubuntu-latest", "wsl2-ubuntu"):
            scenario.outcomes[("alpha", environment, "L1")] = "missing"
            scenario.rerun(scenario.cell_job("alpha", environment, "L1"), conclusion="skipped")
        record = scenario.record()
        cells = cells_of(record)
        self.assertEqual(("unproved", "build-failure", None),
                         tuple(cells[("alpha", "ubuntu-latest", "L1")][f] for f in ("disposition", "failure_class", "failed_tests")))
        self.assertEqual(("unproved", "shared-producer-failure"),
                         tuple(cells[("alpha", "wsl2-ubuntu", "L1")][f] for f in ("disposition", "failure_class")))
        for key in (("beta", "ubuntu-latest", "L1"), ("beta", "wsl2-ubuntu", "L1"), ("alpha", "ubuntu-latest", "lint")):
            self.assertEqual("proven", cells[key]["disposition"], key)
        [row] = [b for b in record["builds"] if b["key"] == linux["key"]]
        self.assertEqual(("failure", "produce", "failure"), (row["result"], row["stage"], row["job_conclusion"]))
        self.assertEqual("unproved", environments_of(record)["wsl2-ubuntu"]["coverage"])
        self.assertEqual("proven", environments_of(record)["windows-latest"]["coverage"])

    def test_a_build_that_published_no_status_reads_unknown_and_its_unrun_cells_did_not_execute(self) -> None:
        scenario = Scenario(self, "full")
        [windows] = [b for b in scenario.plan["builds"] if b["package"] == "beta" and b["producer"] == "windows-latest"]
        scenario.build_results[windows["key"]] = None
        scenario.outcomes[("beta", "windows-latest", "L1")] = "missing"
        scenario.cell_job("beta", "windows-latest", "L1").update(conclusion="skipped", steps=[])
        record = scenario.record()
        [row] = [b for b in record["builds"] if b["key"] == windows["key"]]
        self.assertEqual((None, None), (row["stage"], row["result"]))
        self.assertIn("no build-status-beta-windows-latest", row["detail"])
        self.assertEqual("not-executed", cells_of(record)[("beta", "windows-latest", "L1")]["failure_class"])

    def test_a_failure_during_tests_names_only_real_test_identities(self) -> None:
        scenario = Scenario(self, "full")
        key = ("beta", "macos-latest", "L1")
        scenario.outcomes[key] = "failed"
        scenario.failed_tests[key] = ["beta::reads::the_fixture"]
        scenario.cell_job(*key).update(conclusion="failure", steps=[
            {"name": "Run the L1 tests", "status": "completed", "conclusion": "failure"}])
        compile_key = ("alpha", "macos-latest", "L1")
        scenario.outcomes[compile_key] = "failed"
        scenario.cell_job(*compile_key).update(conclusion="failure", steps=[
            {"name": "Compile the archive", "status": "completed", "conclusion": "failure"}])
        cells = cells_of(scenario.record())
        self.assertEqual(("failed", "test-failure", ["beta::reads::the_fixture"]),
                         tuple(cells[key][f] for f in ("disposition", "failure_class", "failed_tests")))
        self.assertEqual(("failed", "build-failure", None),
                         tuple(cells[compile_key][f] for f in ("disposition", "failure_class", "failed_tests")))

    def test_a_green_producer_whose_result_never_reached_the_slice_is_incomplete_publication(self) -> None:
        scenario = Scenario(self, "full")
        scenario.outcomes[("alpha", "ubuntu-latest", "lint")] = "missing"
        cells = cells_of(scenario.record())
        self.assertEqual("incomplete-publication", cells[("alpha", "ubuntu-latest", "lint")]["failure_class"])


class BuildClassificationTests(unittest.TestCase):
    """Version-2 build rows: each planned build's outcome, from the producer's
    bound classification or, when it published none, from its owner job."""

    @staticmethod
    def linux_alpha(scenario: Scenario) -> dict:
        [build] = [b for b in scenario.plan["builds"] if b["package"] == "alpha" and b["producer"] == "ubuntu-latest"]
        return build

    def row(self, record: dict, build: dict) -> dict:
        self.assertEqual([], post_merge_report.record_problems(record))
        return builds_of(record)[(build["package"], build["producer"])]

    def test_a_successful_build_names_its_job_stages_and_archive(self) -> None:
        scenario = Scenario(self, "full")
        build = self.linux_alpha(scenario)
        row = self.row(scenario.record(), build)
        self.assertEqual(
            (scenario.job("build (ubuntu-latest)")["id"], "built", archive_of(build), None, 1),
            (row["job_id"], row["outcome"], row["archive"], row["diagnostic"], row["source_attempt"]),
        )
        self.assertEqual(list(post_merge_report.BUILD_STAGES), row["completed_stages"])

    def test_a_structured_compile_error_is_a_compile_failure_of_the_linux_producer_feeding_wsl2(self) -> None:
        scenario = Scenario(self, "full")
        build = self.linux_alpha(scenario)
        scenario.build_results[build["key"]] = ("failure", "compile")
        scenario.classifications[build["key"]] = compile_failure(build)
        scenario.job("build (ubuntu-latest)")["conclusion"] = "failure"
        row = self.row(scenario.record(), build)
        self.assertEqual(("ubuntu-latest", "compile-failed", None, ["preflight", "setup"]),
                         (row["producer"], row["outcome"], row["archive"], row["completed_stages"]))
        self.assertEqual({"failure_class": "compiler-error", "compiler_code": "E0308",
                          "text": "error[E0308]: mismatched types\n --> src/lib.rs:1:20"}, row["diagnostic"])
        self.assertIn("wsl2-ubuntu", {cell["environment"] for cell in row["affected_cells"]})

    def test_a_compile_stage_without_a_structured_error_is_an_interrupted_build(self) -> None:
        scenario = Scenario(self, "full")
        build = self.linux_alpha(scenario)
        scenario.build_results[build["key"]] = ("failure", "compile")
        row = self.row(scenario.record(), build)
        self.assertEqual(("infrastructure", "build-interrupted", "compile"),
                         (row["outcome"], row["diagnostic"]["failure_class"], row["stage"]))

    def test_preflight_archive_and_upload_failures_keep_their_classes_and_completed_stages(self) -> None:
        for stage, failure_class, completed, status_stage in (
            ("preflight", "preflight-refused", [], "preflight"),
            ("archive", "archive-failed", ["preflight", "setup"], "produce"),
            ("upload", "upload-failed", ["preflight", "setup", "compile", "archive", "manifest"], "upload"),
        ):
            with self.subTest(stage=stage):
                scenario = Scenario(self, "full")
                build = self.linux_alpha(scenario)
                scenario.build_results[build["key"]] = ("failure", status_stage)
                scenario.classifications[build["key"]] = classification_of(
                    build, "failure", stage=stage, completed_stages=completed,
                    diagnostic={"failure_class": failure_class, "compiler_code": None, "text": f"{stage} failed"})
                row = self.row(scenario.record(), build)
                self.assertEqual(("infrastructure", failure_class, completed, None),
                                 (row["outcome"], row["diagnostic"]["failure_class"], row["completed_stages"],
                                  row["archive"]))

    def test_an_owner_that_published_nothing_is_cancelled_interrupted_or_unavailable(self) -> None:
        for conclusion, outcome, failure_class in (
            ("cancelled", "infrastructure", "cancelled"),
            ("failure", "infrastructure", "build-interrupted"),
            ("skipped", "unavailable", None),
        ):
            with self.subTest(conclusion=conclusion):
                scenario = Scenario(self, "full")
                scenario.job("build (ubuntu-latest)").update(conclusion=conclusion, steps=[])
                for build in scenario.plan["builds"]:
                    if build["producer"] == "ubuntu-latest":
                        scenario.build_results[build["key"]] = None
                record = scenario.record()
                self.assertEqual([], post_merge_report.record_problems(record))
                linux = [row for row in record["builds"] if row["producer"] == "ubuntu-latest"]
                self.assertEqual(2, len(linux), "one row per planned build, published or not")
                for row in linux:
                    self.assertEqual((outcome, None, [], None), (row["outcome"], row["result"], row["completed_stages"],
                                                                row["archive"]))
                    self.assertEqual(failure_class, row["diagnostic"] and row["diagnostic"]["failure_class"])
                    self.assertIn("no build-status-", row["detail"])

    def test_a_retained_earlier_attempts_built_archive_is_compatible_reuse(self) -> None:
        scenario = Scenario(self, "full", attempt=2)
        scenario.run["run_attempt"] = 2
        windows = scenario.job("build (windows-latest)")
        scenario.rerun(windows)
        record = scenario.record()
        self.assertEqual([], post_merge_report.record_problems(record))
        for row in record["builds"]:
            if row["producer"] == "windows-latest":
                self.assertEqual(("built", 2, windows["id"]), (row["outcome"], row["source_attempt"], row["job_id"]))
            else:
                owner = scenario.job(f"build ({row['producer']})")
                self.assertEqual(("compatible-reuse", 1, owner["id"]),
                                 (row["outcome"], row["source_attempt"], row["job_id"]))
                self.assertIsNotNone(row["archive"])

    def test_a_retained_status_whose_owner_ran_again_is_stale_and_unavailable(self) -> None:
        scenario = Scenario(self, "full", attempt=2)
        scenario.run["run_attempt"] = 2
        scenario.write_inputs()
        owner = scenario.job("build (ubuntu-latest)")
        scenario.rerun(owner)
        (scenario.root / "jobs.json").write_text(json.dumps({"total_count": len(scenario.jobs), "jobs": scenario.jobs}))
        record = post_merge_report.write_record(
            admission_path=scenario.root / "admission.json", run_path=scenario.root / "run.json",
            jobs_path=scenario.root / "jobs.json", artifacts=scenario.root / "artifacts",
            plan_path=scenario.root / "resolved-plan.json", scope_attempt=1,
        )
        row = self.row(record, self.linux_alpha(scenario))
        self.assertEqual(("unavailable", None, None, owner["id"], 2),
                         (row["outcome"], row["archive"], row["diagnostic"], row["job_id"], row["source_attempt"]))
        self.assertIn("binding.json", row["detail"])
        self.assertIn("stale", row["detail"])

    def test_an_admitted_head_newer_than_the_trigger_binds_its_builds_to_the_admitted_head(self) -> None:
        scenario = Scenario(self, "full")
        record = scenario.record()
        self.assertEqual((TRIGGER, scenario.head),
                         (record["admission"]["triggering_head"], record["admission"]["admitted_head"]))
        self.assertNotEqual(TRIGGER, scenario.head)
        self.assertEqual({"built"}, {row["outcome"] for row in record["builds"]})
        # A status bound to the trigger instead is not this request's.
        scenario = Scenario(self, "full")
        scenario.head = TRIGGER
        files = scenario.write_inputs()
        scenario.head = scenario.plan["head"]
        files["admission"].write_text(schema.canonical(build_admission(
            repository=REPOSITORY, repository_id=1131837348, run_id=900, attempt=1, event="push", mode="push",
            triggering_head=TRIGGER, admitted_head=scenario.head,
            admitted_at=datetime(2026, 11, 22, 12, 1, 30, tzinfo=timezone.utc))) + "\n", encoding="utf-8")
        for directory in (scenario.root / "artifacts").glob("ci-results-*"):
            shutil.rmtree(directory)
        for area in scenario.audit_attempts:
            scenario.write_slice(area, 1)
        record = post_merge_report.write_record(
            admission_path=files["admission"], run_path=files["run"], jobs_path=files["jobs"],
            artifacts=scenario.root / "artifacts", plan_path=files["plan"], scope_attempt=1,
        )
        for row in record["builds"]:
            self.assertEqual("unavailable", row["outcome"])
            self.assertIn("/admitted_head", row["detail"])

    def test_a_malformed_or_mismatched_classification_is_unavailable_with_its_location(self) -> None:
        cases = (
            ("{", "build-classification.json: (document)"),
            (lambda build: {**classification_of(build), "key": "0000000000000000"}, "build-classification.json: /key"),
            (lambda build: {**classification_of(build), "extra": 1}, "/extra: is not a field of this document"),
            (lambda build: {**classification_of(build), "schema_version": 2}, "/schema_version: incompatible"),
            (lambda build: {**classification_of(build), "archive": None}, "/archive: is given exactly"),
            (lambda build: compile_failure(build), "/outcome: is compile-failed, but its status reports success"),
            (lambda build: {**classification_of(build), "outcome": "compatible-reuse"}, "/outcome: must be one of"),
        )
        for edit, fragment in cases:
            with self.subTest(fragment=fragment):
                scenario = Scenario(self, "full")
                build = self.linux_alpha(scenario)
                scenario.classifications[build["key"]] = edit if isinstance(edit, str) else edit(build)
                row = self.row(scenario.record(), build)
                self.assertEqual(("unavailable", None, None, [], "success"),
                                 (row["outcome"], row["archive"], row["diagnostic"], row["completed_stages"],
                                  row["result"]))
                self.assertIn(fragment, row["detail"])
                self.assertTrue(row["detail"].startswith(f"build-status-alpha-ubuntu-latest-{build['key']}"),
                                row["detail"])

    def test_an_untyped_status_never_proves_a_build(self) -> None:
        scenario = Scenario(self, "full")
        build = self.linux_alpha(scenario)
        scenario.classifications[build["key"]] = None
        row = self.row(scenario.record(), build)
        self.assertEqual(("unavailable", None, "success"), (row["outcome"], row["archive"], row["result"]))
        self.assertIn("holds no build-classification.json", row["detail"])

    def test_a_classification_the_binding_does_not_list_is_not_read(self) -> None:
        scenario = Scenario(self, "full")
        build = self.linux_alpha(scenario)
        scenario.write_inputs()
        directory = scenario.root / "artifacts" / f"build-status-alpha-ubuntu-latest-{build['key']}"
        binding = json.loads((directory / "binding.json").read_text(encoding="utf-8"))
        del binding["members"][post_merge_report.CLASSIFICATION_MEMBER]
        (directory / "binding.json").write_text(json.dumps(binding), encoding="utf-8")
        record = post_merge_report.write_record(
            admission_path=scenario.root / "admission.json", run_path=scenario.root / "run.json",
            jobs_path=scenario.root / "jobs.json", artifacts=scenario.root / "artifacts",
            plan_path=scenario.root / "resolved-plan.json", scope_attempt=1,
        )
        row = self.row(record, build)
        self.assertEqual(("unavailable", None), (row["outcome"], row["archive"]))
        self.assertIn("binding.json", row["detail"])
        self.assertIn(post_merge_report.CLASSIFICATION_MEMBER, row["detail"])


class MixedScenarioTests(unittest.TestCase):
    @staticmethod
    def mixed(test: unittest.TestCase) -> Scenario:
        return Scenario(test, "mixed")

    def test_reuse_known_failure_and_conflict_stay_distinguishable(self) -> None:
        record = self.mixed(self).record()
        cells = cells_of(record)
        reused = cells[("alpha", "macos-latest", "L1")]
        self.assertEqual(("proven", "reused", None), (reused["disposition"], reused["provenance"], reused["job_url"]))
        self.assertEqual("reuse", reused["evidence"][0]["kind"])
        self.assertEqual("r2:main/macos-latest", reused["evidence"][0]["locator"]["ref"])
        known = cells[("alpha", "windows-latest", "L1")]
        self.assertEqual(("failed", None, None, 1), (known["disposition"], known["provenance"], known["failure_class"],
                                                     known["source_attempt"]))
        self.assertEqual([{"kind": "failure", "identifier": "obs-fail-alpha-windows-latest",
                           "source": "r2:main/windows-latest", "reason": known["detail"]}], known["evidence"])
        conflict = cells[("beta", "macos-latest", "L1")]
        self.assertEqual(("conflict", "executed"), (conflict["disposition"], conflict["provenance"]))
        self.assertEqual("conflict", conflict["evidence"][0]["kind"])
        self.assertEqual("failed", environments_of(record)["windows-latest"]["coverage"])
        self.assertEqual("conflict", environments_of(record)["macos-latest"]["coverage"])
        self.assertEqual(1, environments_of(record)["macos-latest"]["counts"]["conflict"])

    def test_a_failed_conflict_cell_is_a_failure(self) -> None:
        scenario = self.mixed(self)
        scenario.outcomes[("beta", "macos-latest", "L1")] = "failed"
        self.assertEqual("failed", cells_of(scenario.record())[("beta", "macos-latest", "L1")]["disposition"])

    def test_a_slice_with_global_findings_proves_nothing(self) -> None:
        scenario = self.mixed(self)
        proof = scenario.proof("beta")
        proof["global_findings"] = ["unplanned-completion"]
        scenario.write_slice("beta", 1, proof=proof)
        cells = cells_of(scenario.record())
        self.assertEqual("unproved", cells[("beta", "ubuntu-latest", "L1")]["disposition"])
        self.assertIn("unplanned-completion", cells[("beta", "ubuntu-latest", "L1")]["detail"])
        self.assertEqual("proven", cells[("alpha", "ubuntu-latest", "L1")]["disposition"])


class AttemptTests(unittest.TestCase):
    def test_a_partial_rerun_reads_retained_and_rerun_slices_by_their_own_attempts(self) -> None:
        # Attempt 2 kept alpha's audit (and so its attempt-1 slice) and reran
        # beta's, whose attempt-2 slice is missing: beta's attempt-1 slice,
        # lying in the run-wide download, must never stand in for it.
        scenario = Scenario(self, "full", attempt=2)
        scenario.run["run_attempt"] = 2
        beta = scenario.job("area-ci (beta) / Check required results")
        scenario.rerun(beta, conclusion="failure")
        scenario.audit_attempts["beta"] = 2
        scenario.stale_slices.append(("beta", 1))
        scenario.write_inputs()
        shutil.rmtree(scenario.root / "artifacts" / "ci-results-beta-2")
        files = {name: scenario.root / f"{name}.json" for name in ("admission", "run", "jobs")}
        record = post_merge_report.write_record(
            admission_path=files["admission"], run_path=files["run"], jobs_path=files["jobs"],
            artifacts=scenario.root / "artifacts", plan_path=scenario.root / "resolved-plan.json", scope_attempt=1,
        )
        cells = cells_of(record)
        self.assertEqual(2, record["github"]["attempt"])
        self.assertEqual(1, record["admission"]["source_attempt"])
        for key, cell in cells.items():
            if key[0] == "alpha":
                self.assertEqual(("proven", 1), (cell["disposition"], cell["source_attempt"]), key)
            else:
                self.assertEqual(("unavailable", "incomplete-publication", 2),
                                 (cell["disposition"], cell["failure_class"], cell["source_attempt"]), key)
                self.assertIn("ci-results-beta-2", cell["detail"])

    def test_a_retained_slice_whose_binding_names_a_rerun_job_is_refused(self) -> None:
        scenario = Scenario(self, "full", attempt=2)
        scenario.run["run_attempt"] = 2
        scenario.write_inputs()
        # The audit's binding says attempt 1, but the job ran again in attempt 2
        # under a renamed download: the listing proves the upload stale.
        alpha = scenario.job("area-ci (alpha) / Check required results")
        scenario.rerun(alpha)
        (scenario.root / "artifacts" / "ci-results-alpha-1").rename(scenario.root / "artifacts" / "ci-results-alpha-2")
        (scenario.root / "jobs.json").write_text(json.dumps({"total_count": len(scenario.jobs), "jobs": scenario.jobs}))
        record = post_merge_report.write_record(
            admission_path=scenario.root / "admission.json", run_path=scenario.root / "run.json",
            jobs_path=scenario.root / "jobs.json", artifacts=scenario.root / "artifacts",
            plan_path=scenario.root / "resolved-plan.json", scope_attempt=1,
        )
        cell = cells_of(record)[("alpha", "ubuntu-latest", "L1")]
        self.assertEqual(("unavailable", "incomplete-publication"), (cell["disposition"], cell["failure_class"]))
        self.assertIn("binding.json", cell["detail"])

    def test_a_tampered_slice_member_is_unavailable_not_read(self) -> None:
        scenario = Scenario(self, "full")
        scenario.write_inputs()
        (scenario.root / "artifacts" / "ci-results-alpha-1" / "coverage-proof.json").write_text("{}")
        record = post_merge_report.write_record(
            admission_path=scenario.root / "admission.json", run_path=scenario.root / "run.json",
            jobs_path=scenario.root / "jobs.json", artifacts=scenario.root / "artifacts",
            plan_path=scenario.root / "resolved-plan.json", scope_attempt=1,
        )
        cell = cells_of(record)[("alpha", "ubuntu-latest", "L1")]
        self.assertEqual("unavailable", cell["disposition"])
        self.assertIn("SHA-256", cell["detail"])

    def test_a_canceled_attempt_reports_its_unrun_work_as_not_executed(self) -> None:
        scenario = Scenario(self, "full")
        for job in scenario.jobs[2:]:
            job.update(conclusion="cancelled", status="completed", steps=[])
        scenario.audit_attempts.clear()
        scenario.build_results = {build["key"]: None for build in scenario.plan["builds"]}
        record = scenario.record()
        self.assertEqual({("unavailable", "not-executed")},
                         {(cell["disposition"], cell["failure_class"]) for cell in record["cells"]})
        self.assertEqual({None}, {build["result"] for build in record["builds"]})
        self.assertIsNone(record["latency"]["first_os_start_at"])
        self.assertEqual({"unavailable"}, {row["coverage"] for row in record["environments"]})

    def test_a_no_artifacts_attempt_still_reports_its_github_facts(self) -> None:
        scenario = Scenario(self, None)
        scenario.job("Choose required work").update(conclusion="cancelled", steps=[])
        record = scenario.record()
        self.assertEqual("scope-cancelled", record["plan_unavailable_reason"])
        self.assertEqual(URL, record["github"]["html_url"])
        self.assertEqual((CREATED, None, None), (
            record["latency"]["request_observed_at"], record["latency"]["first_os_start_at"],
            record["latency"]["push_to_first_start_seconds"],
        ))

    def test_without_an_admission_nothing_is_written(self) -> None:
        scenario = Scenario(self, "full")
        files = scenario.write_inputs()
        files["admission"].unlink()
        out = scenario.root / "record.json"
        stderr = io.StringIO()
        with contextlib.redirect_stderr(stderr):
            code = post_merge_report.main([
                "record", "write", "--admission", str(files["admission"]), "--run", str(files["run"]),
                "--jobs", str(files["jobs"]), "--artifacts", str(scenario.root / "artifacts"), "--out", str(out),
            ])
        self.assertEqual(post_merge_report.EXIT_NO_ADMISSION, code)
        self.assertIn("no-admission:", stderr.getvalue())
        self.assertFalse(out.exists())


class ZeroWorkTests(unittest.TestCase):
    def test_a_zero_work_plan_names_the_anchor_that_covers_each_inherited_cell(self) -> None:
        scenario = Scenario(self, "inherited")
        record = scenario.record()
        self.assertEqual([], record["builds"])
        self.assertEqual(10, len(record["cells"]))
        for cell in record["cells"]:
            self.assertEqual(("proven", "inherited", None), (cell["disposition"], cell["provenance"], cell["job_url"]))
            [evidence] = cell["evidence"]
            self.assertEqual({"kind": "anchor", "anchor": scenario.head, "source_kind": "nightly-certified",
                              "source_run_id": 800}, evidence)
        for row in record["environments"]:
            self.assertEqual(("incremental", "certified-ancestor", "proven"), (row["mode"], row["reason"], row["coverage"]))
        self.assertIsNone(record["latency"]["first_os_start_at"])


class LatencyTests(unittest.TestCase):
    def test_the_first_windows_or_wsl2_start_excludes_the_linux_archive_producer(self) -> None:
        scenario = Scenario(self, "full")
        for job in scenario.jobs:
            job["started_at"] = "2026-11-22T12:20:00Z"
        scenario.job("build (ubuntu-latest)")["started_at"] = "2026-11-22T12:03:00Z"
        scenario.job("build (macos-latest)")["started_at"] = "2026-11-22T12:03:00Z"
        wsl = scenario.cell_job("beta", "wsl2-ubuntu", "L1")
        wsl["started_at"] = "2026-11-22T12:07:30Z"
        latency = scenario.record()["latency"]
        self.assertEqual(("2026-11-22T12:07:30Z", "wsl2-ubuntu", wsl["html_url"], 450), (
            latency["first_os_start_at"], latency["first_os_start_environment"], latency["first_os_start_job_url"],
            latency["push_to_first_start_seconds"],
        ))
        self.assertEqual("2026-11-22T12:01:30Z", latency["admitted_at"])

    def test_the_windows_build_owner_is_a_native_windows_producer(self) -> None:
        scenario = Scenario(self, "full")
        scenario.job("build (windows-latest)")["started_at"] = "2026-11-22T12:04:00Z"
        latency = scenario.record()["latency"]
        self.assertEqual(("windows-latest", 240), (latency["first_os_start_environment"],
                                                   latency["push_to_first_start_seconds"]))

    def test_a_recheck_reports_its_first_start_with_no_push_interval(self) -> None:
        latency = Scenario(self, "full", mode="recheck").record()["latency"]
        self.assertIsNotNone(latency["first_os_start_at"])
        self.assertIsNone(latency["push_to_first_start_seconds"])

    def test_skipped_or_queued_jobs_have_not_started(self) -> None:
        job = {"started_at": CREATED, "conclusion": None, "status": "in_progress", "steps": []}
        self.assertTrue(post_merge_report.started(job))
        for edit in ({"conclusion": "skipped", "status": "completed"}, {"status": "queued"},
                     {"started_at": None}, {"status": "completed", "conclusion": "cancelled", "steps": []}):
            with self.subTest(edit=edit):
                self.assertFalse(post_merge_report.started({**job, **edit}))


def completed_run(conclusion: str, **edits) -> dict:
    return run_attempt(**{"status": "completed", "conclusion": conclusion, "created_at": CREATED,
                          "run_started_at": CREATED, "html_url": URL, **edits})


class RequestStateTests(unittest.TestCase):
    def replacement(self, *, head: str = TRIGGER, run_id: int = 901, created: str = "2026-11-22T12:05:00Z") -> dict:
        admission = build_admission(
            repository=REPOSITORY, repository_id=1131837348, run_id=run_id, attempt=1, event="push", mode="push",
            triggering_head="3" * 40, admitted_head=head,
        )
        facts = completed_run("success", id=run_id, head_sha="3" * 40, created_at=created)
        return {"admission": admission, "run": facts, "includes_head": False}

    def test_a_canceled_unstarted_request_is_superseded_only_on_a_proven_replacement(self) -> None:
        run = completed_run("cancelled")
        classify = post_merge_report.classify_request
        self.assertEqual({"state": "canceled", "cause": "unknown", "replaced_by": None}, classify(run, []))
        self.assertEqual({"state": "superseded", "cause": "replaced", "replaced_by": 901},
                         classify(run, [], self.replacement()))
        unproven = self.replacement(head="4" * 40)
        self.assertEqual("canceled", classify(run, [], unproven)["state"])
        self.assertEqual("superseded", classify(run, [], {**unproven, "includes_head": True})["state"])
        for weak in (self.replacement(run_id=900), self.replacement(created="2026-11-22T11:00:00Z")):
            self.assertEqual("canceled", classify(run, [], weak)["state"])

    def test_a_request_that_started_work_is_never_superseded(self) -> None:
        started_job = {"started_at": CREATED, "conclusion": "cancelled", "status": "completed",
                       "steps": [{"name": "x", "status": "completed", "conclusion": "cancelled"}]}
        self.assertEqual("canceled", post_merge_report.classify_request(
            completed_run("cancelled"), [started_job], self.replacement())["state"])

    def test_other_conclusions_and_unfinished_runs(self) -> None:
        classify = post_merge_report.classify_request
        self.assertEqual("succeeded", classify(completed_run("success"), [])["state"])
        self.assertEqual(("failed", "timed_out"), tuple(classify(completed_run("timed_out"), []).values())[:2])
        self.assertEqual("in-progress", classify({**completed_run("success"), "status": "in_progress"}, [])["state"])
        self.assertEqual(("other", "neutral"), tuple(classify(completed_run("neutral"), []).values())[:2])

    def test_the_cli_classifies_from_files_and_binds_the_replacement(self) -> None:
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        root = Path(scratch.name)
        replacement = self.replacement()
        (root / "run.json").write_text(json.dumps(completed_run("cancelled")))
        (root / "jobs.json").write_text(json.dumps([{"total_count": 0, "jobs": []}]))
        (root / "later.json").write_text(schema.canonical(replacement["admission"]))
        (root / "later-run.json").write_text(json.dumps(replacement["run"]))
        stdout = io.StringIO()
        with contextlib.redirect_stdout(stdout):
            code = post_merge_report.main([
                "request", "classify", "--run", str(root / "run.json"), "--jobs", str(root / "jobs.json"),
                "--replacement-admission", str(root / "later.json"), "--replacement-run", str(root / "later-run.json"),
            ])
        self.assertEqual(0, code)
        self.assertEqual("superseded", json.loads(stdout.getvalue())["state"])
        (root / "later-run.json").write_text(json.dumps({**replacement["run"], "head_sha": "5" * 40}))
        stderr = io.StringIO()
        with contextlib.redirect_stderr(stderr):
            self.assertEqual(1, post_merge_report.main([
                "request", "classify", "--run", str(root / "run.json"), "--jobs", str(root / "jobs.json"),
                "--replacement-admission", str(root / "later.json"), "--replacement-run", str(root / "later-run.json"),
            ]))
        self.assertIn("later-run.json: /head_sha", stderr.getvalue())


class RecordInputRobustnessTests(unittest.TestCase):
    """Invalid load-bearing input is located (source and pointer) and writes no record."""

    def refused(self, scenario: Scenario, edit, *, with_plan: bool = True) -> str:
        files = scenario.write_inputs()
        edit(files)
        out = scenario.root / "record.json"
        argv = ["record", "write", "--admission", str(files["admission"]), "--run", str(files["run"]),
                "--jobs", str(files["jobs"]), "--artifacts", str(scenario.root / "artifacts"), "--out", str(out)]
        if with_plan:
            argv += ["--plan", str(files["plan"]), "--scope-attempt", str(scenario.scope_attempt)]
        stderr = io.StringIO()
        with contextlib.redirect_stderr(stderr):
            code = post_merge_report.main(argv)
        self.assertEqual(1, code, stderr.getvalue())
        self.assertFalse(out.exists())
        return stderr.getvalue()

    @staticmethod
    def rewrite(path: Path, change) -> None:
        document = json.loads(path.read_text(encoding="utf-8"))
        change(document)
        path.write_text(json.dumps(document), encoding="utf-8")

    def test_each_strict_loader_refuses_duplicate_keys_and_trailing_content(self) -> None:
        for name in ("run", "jobs", "plan"):
            for suffix, fragment in (("\n{}", "Extra data"), (None, "duplicate key")):
                with self.subTest(name=name, suffix=suffix):
                    def edit(files, name=name, suffix=suffix):
                        text = files[name].read_text(encoding="utf-8")
                        if suffix:
                            files[name].write_text(text + suffix, encoding="utf-8")
                        else:
                            start = text.index("{") + 1
                            key = '"kind": 1, "kind": 2, ' if name == "plan" else '"x": 1, "x": 2, '
                            files[name].write_text(text[:start] + key + text[start:], encoding="utf-8")
                    message = self.refused(Scenario(self, "full"), edit)
                    self.assertIn(f"{name}.json" if name != "plan" else "resolved-plan.json", message)
                    self.assertIn(fragment, message)

    def test_the_record_reader_refuses_a_wrong_version_before_any_field_and_strictness_failures(self) -> None:
        text = RECORD_FIXTURE.read_text(encoding="utf-8")
        document = json.loads(text)
        for version in (3, "1", True, None):
            with self.subTest(version=version):
                with self.assertRaises(post_merge_report.RecordError) as caught:
                    post_merge_report.read_record(json.dumps({**{"kind": document["kind"], "schema_version": version}}), "r")
                [problem] = caught.exception.problems
                self.assertTrue(problem.startswith("/schema_version: incompatible"))
        for bad, fragment in ((text.strip() + "{}", "Extra data"), ('{"kind": 1, "kind": 2}', "duplicate key")):
            with self.assertRaises(post_merge_report.RecordError) as caught:
                post_merge_report.read_record(bad, "r")
            self.assertIn(fragment, str(caught.exception))

    def test_the_plan_reader_refuses_a_wrong_version_before_any_field(self) -> None:
        scenario = Scenario(self, "full")
        scenario.plan_text = json.dumps({"schema_version": 99})
        message = self.refused(scenario, lambda files: None)
        self.assertIn("resolved-plan.json: unknown-schema-version", message)
        self.assertNotIn("missing", message)

    def test_the_shared_run_validator_locates_absent_null_wrong_type_and_empty(self) -> None:
        for field in post_merge_report._RUN_FIELDS:
            for value, fragment in ((post_merge_report, "is required"), (None, "must be"), ([], "must be"), ("", "must be")):
                if value is None and field == "conclusion":
                    continue
                with self.subTest(field=field, value=value):
                    def edit(files, field=field, value=value):
                        self.rewrite(files["run"], lambda run: run.pop(field) if value is post_merge_report
                                     else run.__setitem__(field, value))
                    message = self.refused(Scenario(self, "full"), edit)
                    self.assertIn(f"run.json: /{field}: {fragment}", message)

    def test_the_shared_job_validator_locates_one_bad_job_and_every_bad_job(self) -> None:
        def one(files):
            self.rewrite(files["jobs"], lambda pages: pages[0]["jobs"][3].pop("started_at"))
        self.assertIn("jobs.json: /0/jobs/3/started_at: is required", self.refused(Scenario(self, "full"), one))

        def every(files):
            self.rewrite(files["jobs"], lambda pages: [job.__setitem__("status", 7) for job in pages[0]["jobs"]])
        message = self.refused(Scenario(self, "full"), every)
        self.assertEqual(len(Scenario(self, "full").jobs), message.count("/status: must be"))

        def steps(files):
            self.rewrite(files["jobs"], lambda pages: pages[0]["jobs"][2].__setitem__("steps", [{"name": ""}]))
        self.assertIn("/0/jobs/2/steps/0/name: must be", self.refused(Scenario(self, "full"), steps))

        def incomplete(files):
            self.rewrite(files["jobs"], lambda pages: pages[0].__setitem__("total_count", 999))
        self.assertIn("jobs.json: /total_count", self.refused(Scenario(self, "full"), incomplete))

    def test_an_admission_from_another_run_or_attempt_is_refused(self) -> None:
        def other_run(files):
            self.rewrite(files["run"], lambda run: run.__setitem__("id", 901))
        self.assertIn("run.json: /id: is 901", self.refused(Scenario(self, "full"), other_run))

        def rerun_admission(files):
            self.rewrite(files["jobs"], lambda pages: pages[0]["jobs"][0].__setitem__("run_attempt", 2))
            self.rewrite(files["run"], lambda run: run.__setitem__("run_attempt", 2))
        self.assertIn("`Admit CI request` last ran in attempt 2", self.refused(Scenario(self, "full"), rerun_admission))

        def foreign(files):
            self.rewrite(files["run"], lambda run: run.__setitem__("head_sha", "9" * 40))
        self.assertIn("run.json: /head_sha", self.refused(Scenario(self, "full"), foreign))

        def invalid(files):
            self.rewrite(files["admission"], lambda admission: admission.__setitem__("mode", "full"))
        self.assertIn("admission.json: /mode", self.refused(Scenario(self, "full"), invalid))

    def test_a_plan_for_another_head_attempt_or_event_is_refused(self) -> None:
        scenario = Scenario(self, "full")
        scenario.scope_attempt = 2
        scenario.run["run_attempt"] = 2
        def stale(files):
            self.rewrite(files["jobs"], lambda pages: pages[0]["jobs"][1].__setitem__("run_attempt", 1))
        self.assertIn("`Choose required work` last ran in attempt 1, but --scope-attempt is 2",
                      self.refused(scenario, stale))

        scenario = Scenario(self, "full")
        scenario.head = "8" * 40
        scenario.plan_text = scenario.plan_text  # the plan still names its own head
        message = self.refused(scenario, lambda files: None)
        self.assertIn(f"resolved-plan.json: /head: is {scenario.plan['head']}", message)

    def test_plan_and_scope_attempt_come_together(self) -> None:
        scenario = Scenario(self, "full")
        files = scenario.write_inputs()
        with self.assertRaises(post_merge_report.RecordError) as caught:
            post_merge_report.write_record(
                admission_path=files["admission"], run_path=files["run"], jobs_path=files["jobs"],
                artifacts=scenario.root / "artifacts", plan_path=files["plan"], scope_attempt=None,
            )
        self.assertIn("are given together", str(caught.exception))

    def test_the_record_validator_names_each_field_absent_null_and_wrong_type(self) -> None:
        document = json.loads(RECORD_FIXTURE.read_text(encoding="utf-8"))
        for field in post_merge_report.RECORD_FIELDS[2:]:
            with self.subTest(field=field):
                missing = {key: value for key, value in document.items() if key != field}
                self.assertIn(f"/{field}: is required", post_merge_report.record_problems(missing))
                self.assertTrue(post_merge_report.record_problems({**document, field: {}}))
        cell = document["cells"][0]
        for name in cell:
            with self.subTest(cell_field=name):
                bad = {**document, "cells": [{**cell, name: {}}, *document["cells"][1:]]}
                self.assertTrue(any(p.startswith(f"/cells/0/{name}:") for p in post_merge_report.record_problems(bad)))
        self.assertIn("/cells: names a cell more than once",
                      post_merge_report.record_problems({**document, "cells": [cell, cell]}))
        self.assertIn("/plan_unavailable_reason: is given exactly when no plan is recorded",
                      post_merge_report.record_problems({**document, "plan_unavailable_reason": "scope-failed"}))
        self.assertEqual([], post_merge_report.record_problems({**document, "cells": [], "builds": [], "environments": []}))



# ---------------------------------------------------------------------------
# Replay of mixed attempts (`fixtures/run-records/replay/`)
# ---------------------------------------------------------------------------
#
# Four offline requests of run 900, each one or two attempts, that the Rust
# suite (`evidence-client/lib/tests/l1/replay.rs`) drives through ingestion,
# certification, and anchor writes, and that this suite turns into run
# records. `build_replay` is the generator: it writes every input with the
# real writers (`ci-planner apply --selection`, `build_admission`,
# `artifact_binding.write_binding`), and `ReplayFixtureTests` proves the
# committed tree is exactly its output. Regenerate after a contract change
# with `REPLAY_REGENERATE=1 python3 scripts/ci/test_post_merge_report.py
# ReplayFixtureTests ReplayExampleRecordTests` and review the diff.

REPLAY = RECORDS / "replay"
REPLAY_SCENARIOS = ("delayed-admission", "lost-runner-retry", "pre-post-race", "partial-rerun")
#: `main`'s history in the replay: ROOT, then the pushed TRIGGER, then the
#: plan's head (the admitted head of every scenario), then a later push.
REPLAY_ROOT = "9" * 40
REPLAY_NEWER = "5" * 40
REPLAY_TREES = {REPLAY_ROOT: "9a" * 20, TRIGGER: "1b" * 20, "004f0dbd6a69a59f962693ea78e0bdc3095c2a70": "4c" * 20,
                REPLAY_NEWER: "5d" * 20}


def replay_plan_text() -> str:
    return (REPLAY / "resolved-plan.json").read_text(encoding="utf-8")


class ReplayRun:
    """One request of run 900 as GitHub and its artifacts record it, attempt by attempt.

    Every job of an attempt either runs in it (a new job ID, `run_attempt`
    set to the attempt) or is retained from the attempt it last ran in, as
    GitHub's exact-attempt listing reports. A job that runs uploads what the
    workflow uploads; nothing else does.
    """

    def __init__(self, plan_text: str, *, trigger: str) -> None:
        self.plan_text = plan_text
        self.plan = json.loads(plan_text)
        self.head = self.plan["head"]
        self.trigger = trigger
        self.next_id = 7000
        self.plan_sha256 = hashlib.sha256(plan_text.encode("utf-8")).hexdigest()
        cells = {name: cell for name, cell in area_jobs(self.plan)}
        self.cell_jobs = cells
        producers = sorted({build["producer"] for build in self.plan["builds"]})
        areas = sorted({cell["area"] for cell in self.plan["cells"]})
        self.order = (["Admit CI request", "Choose required work"] + [f"build ({p})" for p in producers]
                      + list(cells) + [f"area-ci ({area}) / Check required results" for area in areas] + ["ci-gate"])
        self.current: dict[str, dict] = {}
        #: cell key → the latest producer outcome (`success`, `failure`, `lost`).
        self.outcomes: dict[tuple[str, str, str], str] = {}
        #: build owner (producer) → the attempt it last ran in.
        self.build_attempts: dict[str, int] = {}
        self.attempts: dict[int, dict] = {}

    def digest(self, build: dict) -> str:
        return hashlib.sha256(f"{build['artifact']}@{self.build_attempts[build['producer']]}".encode()).hexdigest()

    def _job(self, name: str, attempt: int, minute: int, conclusion: str, steps: list[tuple[str, str | None, str]]) -> dict:
        identifier, self.next_id = self.next_id, self.next_id + 1
        hour = 11 + attempt
        skipped = conclusion == "skipped"
        return {
            "id": identifier, "run_id": 900, "run_attempt": attempt, "name": name,
            "status": "completed", "conclusion": conclusion,
            "started_at": f"2026-11-22T{hour}:{minute:02d}:00Z",
            "completed_at": f"2026-11-22T{hour}:{minute if skipped else minute + 1:02d}:00Z",
            "html_url": f"{URL}/job/{identifier}",
            "steps": [{"number": index + 1, "name": step, "status": status, "conclusion": result}
                      for index, (step, result, status) in enumerate(steps)],
        }

    def attempt(self, attempt: int, *, admitted_minute: int = 1, rerun: set[str] | None = None,
                outcomes: dict[tuple[str, str, str], str] | None = None, stale: bool = False,
                missing_slices: tuple[str, ...] = ()) -> None:
        """Run `attempt`: every job when `rerun` is None, else only the named
        ones (and every one on attempt 1). `outcomes` sets cell producers'
        results (default `success`); `stale` fails the admission job's
        recheck, so every other job is skipped; `missing_slices` names areas
        whose audit fails before uploading its slice."""
        outcomes = outcomes or {}
        uploads: dict[str, dict[str, bytes]] = {}
        jobs = []
        ran_audit = set()
        for name in self.order:
            runs = attempt == 1 or rerun is None or name in rerun
            if not runs:
                jobs.append(self.current[name])
                continue
            done = ("Set up job", "success", "completed")
            if stale and name != "Admit CI request":
                job = self._job(name, attempt, 2, "skipped", [])
            elif name == "Admit CI request":
                result = "failure" if stale else "success"
                job = self._job(name, attempt, admitted_minute - 1, result, [
                    done, ("mode-full", "skipped", "completed"), ("Admit the tested head", result, "completed"),
                    *([] if stale else [("Upload the admission", "success", "completed")])])
                if not stale:
                    admission = build_admission(
                        repository=REPOSITORY, repository_id=1131837348, run_id=900, attempt=attempt, event="push",
                        mode="push", triggering_head=self.trigger, admitted_head=self.head,
                        admitted_at=datetime(2026, 11, 22, 11 + attempt, admitted_minute, 30, tzinfo=timezone.utc),
                    )
                    uploads[f"ci-admission-{attempt}"] = {"admission.json": (schema.canonical(admission) + "\n").encode()}
            elif name == "Choose required work":
                job = self._job(name, attempt, admitted_minute + 1, "success", [done, ("Resolve the plan", "success", "completed")])
                uploads[f"ci-resolved-plan-{attempt}"] = {"resolved-plan.json": self.plan_text.encode()}
            elif name.startswith("build ("):
                producer = name[len("build ("):-1]
                job = self._job(name, attempt, 5, "success", [done, ("Build archives", "success", "completed")])
                self.build_attempts[producer] = attempt
                for build in self.plan["builds"]:
                    if build["producer"] == producer:
                        artifact = f"build-status-{build['package']}-{producer}-{build['key']}"
                        status = {"schema_version": 1, "key": build["key"], "package": build["package"],
                                  "producer": producer, "artifact": build["artifact"], "result": "success",
                                  "stage": "publish", "digest": self.digest(build)}
                        classification = classification_of(
                            build, archive={"realized_digest": self.digest(build)[:16],
                                            "archive_blake3": self.digest(build)})
                        uploads[artifact] = self._bound(artifact, attempt, job, None, {
                            "build-status.json": (json.dumps(status, indent=2) + "\n").encode(),
                            "build-classification.json": (json.dumps(classification, indent=2) + "\n").encode()})
            elif name in self.cell_jobs:
                cell = self.cell_jobs[name]
                key = (cell["package"], cell["environment"], cell["gate"])
                outcome = outcomes.get(key, "success")
                self.outcomes[key] = outcome
                gate_step = "Run lint" if cell["gate"] == "lint" else "Run L1 tests"
                if outcome == "lost":
                    # The runner went silent mid-step: GitHub fails the job and no step after it reports.
                    job = self._job(name, attempt, 10, "failure", [done, (gate_step, None, "in_progress")])
                else:
                    result = "success" if outcome == "success" else "failure"
                    job = self._job(name, attempt, 10, result, [
                        done, (gate_step, result, "completed"), ("Upload producer status", "success", "completed")])
                    status: dict = {"package": cell["package"], "job": cell["gate"], "environment": cell["environment"],
                                    "result": result}
                    if cell["gate"] == "lint":
                        status["dependents"] = []
                    elif cell.get("build"):
                        [build] = [b for b in self.plan["builds"] if b["key"] == cell["build"]]
                        status["build"] = {"key": build["key"], "producer": build["producer"], "digest": self.digest(build)}
                    artifact = f"status-{cell['package']}-{cell['gate']}-{cell['environment']}"
                    uploads[artifact] = self._bound(artifact, attempt, job, None, {
                        "status.json": (json.dumps(status, separators=(",", ":")) + "\n").encode()})
            elif name.startswith("area-ci ("):
                area = name[len("area-ci ("):name.index(")")]
                ran_audit.add(area)
                if area in missing_slices:
                    job = self._job(name, attempt, 30, "failure", [
                        done, ("Upload this area's result slice", "failure", "completed")])
                else:
                    # Producer failures reach the gate directly; the audit itself succeeds.
                    job = self._job(name, attempt, 30, "success", [
                        done, ("Upload this area's result slice", "success", "completed")])
                    uploads[f"ci-results-{area}-{attempt}"] = self._slice(area, attempt, job)
            else:
                failed = stale or any(result != "success" for result in self.outcomes.values()) or missing_slices
                job = self._job(name, attempt, 40, "failure" if failed else "success", [done])
            self.current[name] = job
            jobs.append(job)
        conclusion = "failure" if any(job["conclusion"] == "failure" for job in jobs) else "success"
        self.attempts[attempt] = {
            "run": {
                "id": 900, "run_attempt": attempt, "path": ".github/workflows/ci.yml", "event": "push",
                "status": "completed", "conclusion": conclusion, "created_at": CREATED,
                "run_started_at": f"2026-11-22T{11 + attempt}:00:04Z", "html_url": URL,
                "head_sha": self.trigger, "head_branch": "main",
                "repository": {"id": 1131837348, "full_name": REPOSITORY}, "head_repository": {"id": 1131837348},
                "pull_requests": [],
            },
            "jobs": [{"total_count": len(jobs), "jobs": jobs}],
            "uploads": uploads,
        }

    def _bound(self, artifact: str, attempt: int, job: dict, area: str | None, members: dict[str, bytes]) -> dict[str, bytes]:
        """`members` with the `binding.json` `artifact_binding.py write` adds beside them."""
        with tempfile.TemporaryDirectory() as scratch:
            directory = Path(scratch)
            for member, data in members.items():
                (directory / member).write_bytes(data)
            artifact_binding.write_binding(
                directory, members=sorted(members), run_id=900, source_attempt=attempt, admitted_head=self.head,
                plan_sha256=self.plan_sha256, artifact=artifact, area=area, producer_job_id=job["id"],
            )
            return {member: (directory / member).read_bytes() for member in [*sorted(members), "binding.json"]}

    def _slice(self, area: str, attempt: int, job: dict) -> dict[str, bytes]:
        """The area slice its audit writes: each cell's latest producer outcome."""
        proof_cells, result_cells = [], []
        for cell in sorted(self.plan["cells"], key=lambda cell: (cell["package"], cell["environment"], cell["gate"])):
            if cell["area"] != area:
                continue
            key = (cell["package"], cell["environment"], cell["gate"])
            outcome = "success" if cell["execution"] == "reuse" else self.outcomes.get(key, "success")
            disposition = "proven" if outcome == "success" else "failed"
            proof_cells.append({**dict(zip(("package", "environment", "gate"), key)), "disposition": disposition,
                                "findings": [] if disposition == "proven" else ["cell-failed"]})
            entry = {"package": key[0], "environment": key[1], "tier": key[2], "state": "PASS" if outcome == "success" else "FAIL"}
            if outcome == "failure":
                entry["failed_tests"] = [f"{key[0]}::tests::broken"]
            result_cells.append(entry)
        proof = {"kind": "ci_slice_proof", "schema_version": 1, "cells": proof_cells, "global_findings": []}
        results = {"schema_version": 5, "cells": result_cells}
        logical = f"ci-results-{area}"
        return self._bound(logical, attempt, job, area, {
            f"{logical}.json": (json.dumps(results, indent=2) + "\n").encode(),
            "coverage-proof.json": (json.dumps(proof, indent=2) + "\n").encode(),
        })


def replay_scenarios(plan_text: str) -> dict[str, tuple[ReplayRun, dict[int, str]]]:
    """Each scenario's run, and `main`'s tip as each attempt completed."""
    head = json.loads(plan_text)["head"]
    windows = [("alpha", "windows-latest", "L1")]

    # Main moved from the pushed TRIGGER to the plan's head while the request was queued.
    delayed = ReplayRun(plan_text, trigger=TRIGGER)
    delayed.attempt(1, admitted_minute=20)

    # Attempt 1 lost the Windows runner; the retry reran the admission job, so every job ran again.
    lost = ReplayRun(plan_text, trigger=head)
    lost.attempt(1, outcomes={key: "lost" for key in windows})
    lost.attempt(2)

    # The same loss, but a push landed after the retry's POST and before attempt 2 admitted.
    race = ReplayRun(plan_text, trigger=head)
    race.attempt(1, outcomes={key: "lost" for key in windows})
    race.attempt(2, stale=True)

    # beta failed on WSL2; "Re-run failed jobs" reran that producer and beta's audit (and the gate),
    # and the rerun audit failed before uploading its slice. alpha's audit and slice are retained.
    partial = ReplayRun(plan_text, trigger=head)
    partial.attempt(1, outcomes={("beta", "wsl2-ubuntu", "L1"): "failure"})
    partial.attempt(2, rerun={
        "area-ci (beta) / Run package work / wsl2 (beta, L1, wsl2-ubuntu, windows-latest) / Run guest tests",
        "area-ci (beta) / Check required results", "ci-gate"}, missing_slices=("beta",))
    return {
        "delayed-admission": (delayed, {1: head}),
        "lost-runner-retry": (lost, {1: head, 2: head}),
        "pre-post-race": (race, {1: head, 2: REPLAY_NEWER}),
        "partial-rerun": (partial, {1: head, 2: head}),
    }


def replay_files(plan_text: str) -> dict[str, bytes]:
    """Every scenario input, by path under `replay/`."""
    files: dict[str, bytes] = {}
    head = json.loads(plan_text)["head"]
    parents = {REPLAY_ROOT: [], TRIGGER: [REPLAY_ROOT], head: [TRIGGER], REPLAY_NEWER: [head]}
    for name, (run, tips) in replay_scenarios(plan_text).items():
        history = {
            "main_tip_after_attempt": {str(attempt): tip for attempt, tip in tips.items()},
            "commits": [{"sha": sha, "tree": REPLAY_TREES[sha], "parents": parents[sha]} for sha in parents],
        }
        files[f"{name}/history.json"] = (json.dumps(history, indent=2) + "\n").encode()
        for attempt, facts in run.attempts.items():
            files[f"{name}/github/run-attempt-{attempt}.json"] = (json.dumps(facts["run"], indent=2) + "\n").encode()
            files[f"{name}/github/jobs-attempt-{attempt}.json"] = (json.dumps(facts["jobs"], indent=2) + "\n").encode()
            for artifact, members in facts["uploads"].items():
                for member, data in members.items():
                    files[f"{name}/uploads/attempt-{attempt}/{artifact}/{member}"] = data
    return files


def replay_tree() -> dict[str, bytes]:
    """The committed scenario inputs, by path under `replay/`."""
    return {
        path.relative_to(REPLAY).as_posix(): path.read_bytes()
        for name in REPLAY_SCENARIOS for path in sorted((REPLAY / name).rglob("*")) if path.is_file()
    }


def replay_record_inputs(scratch: Path, scenario: str, attempt: int) -> dict[str, Path]:
    """What the `post-merge-record` job of `attempt` downloads: its admission
    and plan when listed, and every slice and build status of the run, the
    latest upload of a name winning; and GitHub's facts as the job reads them
    (the run still in progress)."""
    root = REPLAY / scenario
    run = json.loads((root / "github" / f"run-attempt-{attempt}.json").read_text(encoding="utf-8"))
    pages = json.loads((root / "github" / f"jobs-attempt-{attempt}.json").read_text(encoding="utf-8"))
    jobs = {job["name"]: job for job in pages[0]["jobs"]}
    admission_attempt = jobs["Admit CI request"]["run_attempt"]
    scope_attempt = jobs["Choose required work"]["run_attempt"]
    artifacts = scratch / "artifacts"
    artifacts.mkdir(parents=True)
    for uploaded in range(1, attempt + 1):
        for directory in sorted((root / "uploads" / f"attempt-{uploaded}").iterdir()):
            if directory.name.startswith(("ci-results-", "build-status-")):
                shutil.rmtree(artifacts / directory.name, ignore_errors=True)
                shutil.copytree(directory, artifacts / directory.name)
    (scratch / "run.json").write_text(json.dumps({**run, "status": "in_progress", "conclusion": None}), encoding="utf-8")
    (scratch / "jobs.json").write_text(json.dumps(pages), encoding="utf-8")
    return {
        "admission": root / "uploads" / f"attempt-{admission_attempt}" / f"ci-admission-{admission_attempt}" / "admission.json",
        "plan": root / "uploads" / f"attempt-{scope_attempt}" / f"ci-resolved-plan-{scope_attempt}" / "resolved-plan.json",
        "scope_attempt": scope_attempt,
        "run": scratch / "run.json",
        "jobs": scratch / "jobs.json",
        "artifacts": artifacts,
    }


#: The attempt each scenario's example record is written by.
REPLAY_RECORD_ATTEMPTS = {"delayed-admission": 1, "lost-runner-retry": 2, "partial-rerun": 2}


class ReplayFixtureTests(unittest.TestCase):
    """The committed replay inputs are exactly the generator's output."""

    @classmethod
    def setUpClass(cls) -> None:
        # The planner build is fixture work, not this class's tests'.
        warm(enforced_by="the repo-deps companion suites (BISCUIT_REQUIRE_CARGO)")

    def test_the_overlaid_plan_is_the_planners_output(self) -> None:
        import subprocess

        planner = real_planner(enforced_by="the repo-deps companion suites (BISCUIT_REQUIRE_CARGO)")
        out = Path(self.enterContext(tempfile.TemporaryDirectory())) / "plan.json"
        subprocess.run(
            [str(planner), "apply", "--selection", str(RECORDS / "plan-push-full.json"),
             "--accepted-cells", str(REPLAY / "accepted-cells.json"), "--resolved-plan", "--plan-out", str(out)],
            check=True, capture_output=True,
        )
        if os.environ.get("REPLAY_REGENERATE"):
            shutil.copyfile(out, REPLAY / "resolved-plan.json")
        self.assertEqual(out.read_bytes(), (REPLAY / "resolved-plan.json").read_bytes())
        plan = json.loads(replay_plan_text())
        self.assertEqual([], schema.validate_resolved_plan(plan, "2026-11-22"))
        reused = sorted((cell["package"], cell["environment"]) for cell in plan["cells"] if cell["state"] == "reused")
        self.assertEqual([("alpha", "wsl2-ubuntu"), ("beta", "windows-latest")], reused)

    def test_the_scenarios_are_the_generators_output(self) -> None:
        built = replay_files(replay_plan_text())
        if os.environ.get("REPLAY_REGENERATE"):
            for name in REPLAY_SCENARIOS:
                shutil.rmtree(REPLAY / name, ignore_errors=True)
            for relative, data in built.items():
                (REPLAY / relative).parent.mkdir(parents=True, exist_ok=True)
                (REPLAY / relative).write_bytes(data)
        committed = replay_tree()
        self.assertEqual(sorted(built), sorted(committed))
        for relative in built:
            self.assertEqual(built[relative], committed[relative], relative)

    def test_every_admission_reads_strictly_and_binds_to_its_attempt(self) -> None:
        found = []
        for name in REPLAY_SCENARIOS:
            for path in sorted((REPLAY / name / "uploads").glob("attempt-*/ci-admission-*/admission.json")):
                found.append(path.relative_to(REPLAY).as_posix())
                with self.subTest(admission=path.relative_to(REPLAY).as_posix()):
                    admission = read_admission(path.read_text(encoding="utf-8"), str(path))
                    self.assertEqual(("ci_admission", 1), (admission["kind"], admission["schema_version"]))
                    run = json.loads((REPLAY / name / "github" / f"run-attempt-{admission['attempt']}.json").read_text(encoding="utf-8"))
                    self.assertEqual(admission["admitted_head"], bind_admission(admission, run))
        # Attempt 1 of each, and the retry's attempt 2: the race's stale attempt 2
        # admits nothing and the partial rerun keeps attempt 1's admission job.
        self.assertEqual(5, len(found), found)

    def test_every_binding_reads_strictly_and_lists_its_members(self) -> None:
        found = 0
        for name in REPLAY_SCENARIOS:
            for path in sorted((REPLAY / name / "uploads").glob("attempt-*/*/binding.json")):
                found += 1
                with self.subTest(binding=path.relative_to(REPLAY).as_posix()):
                    binding = artifact_binding.read_binding(path.read_text(encoding="utf-8"), str(path))
                    self.assertEqual([], artifact_binding.member_problems(binding, path.parent))
                    self.assertEqual(path.parent.parent.name, f"attempt-{binding['source_attempt']}")
        self.assertGreater(found, 0)


class ReplayExampleRecordTests(unittest.TestCase):
    """`record write` over each replayed attempt is the committed example record."""

    def write(self, scenario: str, attempt: int, out: Path) -> tuple[int, str]:
        scratch = Path(self.enterContext(tempfile.TemporaryDirectory()))
        inputs = replay_record_inputs(scratch, scenario, attempt)
        stderr = io.StringIO()
        with contextlib.redirect_stderr(stderr):
            code = post_merge_report.main([
                "record", "write", "--admission", str(inputs["admission"]), "--run", str(inputs["run"]),
                "--jobs", str(inputs["jobs"]), "--plan", str(inputs["plan"]),
                "--scope-attempt", str(inputs["scope_attempt"]), "--artifacts", str(inputs["artifacts"]),
                "--out", str(out),
            ])
        return code, stderr.getvalue()

    def test_each_record_is_the_committed_example_and_round_trips(self) -> None:
        scratch = Path(self.enterContext(tempfile.TemporaryDirectory()))
        for scenario, attempt in REPLAY_RECORD_ATTEMPTS.items():
            with self.subTest(scenario=scenario):
                out = scratch / f"{scenario}.json"
                self.assertEqual((0, ""), self.write(scenario, attempt, out))
                example = REPLAY / f"post-merge-record-{scenario}.json"
                if os.environ.get("REPLAY_REGENERATE"):
                    shutil.copyfile(out, example)
                self.assertEqual(example.read_bytes(), out.read_bytes())
                stdout = io.StringIO()
                with contextlib.redirect_stdout(stdout):
                    self.assertEqual(0, post_merge_report.main(["record", "read", "--record", str(example)]))
                self.assertEqual(example.read_text(encoding="utf-8"), stdout.getvalue())
                record = post_merge_report.read_record(example.read_text(encoding="utf-8"), str(example))
                self.assertEqual(("ci_post_merge_record", 2), (record["kind"], record["schema_version"]))

    def test_the_delayed_admission_records_both_heads(self) -> None:
        record = json.loads((REPLAY / "post-merge-record-delayed-admission.json").read_text(encoding="utf-8"))
        admission = record["admission"]
        self.assertEqual((TRIGGER, json.loads(replay_plan_text())["head"]),
                         (admission["triggering_head"], admission["admitted_head"]))
        self.assertNotEqual(admission["triggering_head"], admission["admitted_head"])
        self.assertEqual({"proven"}, {row["coverage"] for row in record["environments"]})

    def test_the_retry_records_its_own_admission_and_plan(self) -> None:
        record = json.loads((REPLAY / "post-merge-record-lost-runner-retry.json").read_text(encoding="utf-8"))
        self.assertEqual((2, 2, 2), (record["admission"]["source_attempt"], record["scope_attempt"], record["github"]["attempt"]))
        self.assertEqual({"proven"}, {row["coverage"] for row in record["environments"]})
        self.assertEqual({2}, {cell["source_attempt"] for cell in record["cells"]})

    def test_a_partial_rerun_keeps_the_retained_slice_and_never_reads_the_stale_one(self) -> None:
        record = json.loads((REPLAY / "post-merge-record-partial-rerun.json").read_text(encoding="utf-8"))
        self.assertEqual((1, 1), (record["admission"]["source_attempt"], record["scope_attempt"]))
        cells = cells_of(record)
        self.assertEqual(("proven", 1), (cells[("alpha", "windows-latest", "L1")]["disposition"],
                                         cells[("alpha", "windows-latest", "L1")]["source_attempt"]))
        beta = cells[("beta", "wsl2-ubuntu", "L1")]
        self.assertEqual(("unavailable", "incomplete-publication", 2),
                         (beta["disposition"], beta["failure_class"], beta["source_attempt"]))
        self.assertIn("ci-results-beta-2", beta["detail"])
        self.assertTrue((REPLAY / "partial-rerun" / "uploads" / "attempt-1" / "ci-results-beta-1").is_dir())
        # A reused cell ran nothing in this attempt, so beta's missing slice
        # does not make it unavailable: the record agrees with certification,
        # which advances windows-latest from alpha's retained slice and beta's
        # durable reused pass. Every environment that needs a beta slice stays
        # unavailable.
        reused = cells[("beta", "windows-latest", "L1")]
        self.assertEqual(("proven", "reused", "reuse"),
                         (reused["disposition"], reused["provenance"], reused["evidence"][0]["kind"]))
        coverage = {row["environment"]: row["coverage"] for row in record["environments"]}
        self.assertEqual({"macos-latest": "unavailable", "ubuntu-latest": "unavailable",
                          "windows-latest": "proven", "wsl2-ubuntu": "unavailable"}, coverage)

    def test_the_race_attempt_has_no_admission_and_writes_no_record(self) -> None:
        uploads = REPLAY / "pre-post-race" / "uploads" / "attempt-2"
        self.assertFalse(uploads.exists(), "the stale attempt uploads nothing")
        scratch = Path(self.enterContext(tempfile.TemporaryDirectory()))
        out = scratch / "post-merge-record.json"
        artifacts = scratch / "artifacts"
        artifacts.mkdir()
        (scratch / "run.json").write_text((REPLAY / "pre-post-race" / "github" / "run-attempt-2.json").read_text(encoding="utf-8"), encoding="utf-8")
        stderr = io.StringIO()
        with contextlib.redirect_stderr(stderr):
            code = post_merge_report.main([
                "record", "write", "--admission", str(scratch / "admission" / "admission.json"),
                "--run", str(scratch / "run.json"),
                "--jobs", str(REPLAY / "pre-post-race" / "github" / "jobs-attempt-2.json"),
                "--artifacts", str(artifacts), "--out", str(out),
            ])
        self.assertEqual(post_merge_report.EXIT_NO_ADMISSION, code)
        self.assertIn("no-admission", stderr.getvalue())
        self.assertFalse(out.exists())


class ReplayRaceTests(unittest.TestCase):
    """The pre-POST/admission race on the replayed facts: the retry declines
    when the push lands before its POST, and attempt 2 admits nothing when it
    lands after."""

    def facts(self) -> tuple[dict, list[dict], Path]:
        root = REPLAY / "pre-post-race"
        run = json.loads((root / "github" / "run-attempt-1.json").read_text(encoding="utf-8"))
        jobs = json.loads((root / "github" / "jobs-attempt-1.json").read_text(encoding="utf-8"))[0]["jobs"]
        return run, jobs, root / "uploads" / "attempt-1" / "ci-admission-1" / "admission.json"

    def decision(self) -> dict:
        import runner_loss
        import zipfile

        run, jobs, admission = self.facts()
        lost = [job["id"] for job in jobs if job["conclusion"] == "failure" and "windows-latest, windows-latest" in job["name"]]
        self.assertEqual(1, len(lost))
        annotation = [{"annotation_level": "failure",
                       "message": "The hosted runner lost communication with the server."}]
        classification = runner_loss.classify(jobs, {lost[0]: annotation})
        buffer = io.BytesIO()
        with zipfile.ZipFile(buffer, "w") as archive:
            archive.writestr("admission.json", admission.read_text(encoding="utf-8"))
        listing = {"total_count": 1, "artifacts": [{"id": 77, "name": "ci-admission-1", "expired": False,
                                                    "workflow_run": {"id": 900}}]}
        texts = {
            f"repos/{REPOSITORY}/actions/runs/900/artifacts?name=ci-admission-1&per_page=100": json.dumps(listing),
            f"repos/{REPOSITORY}/actions/runs/900/attempts/1": json.dumps(run),
        }
        decision = runner_loss.decide(
            classification, repo=REPOSITORY, run_id=900, attempt=1, event="push", jobs=jobs,
            fetch_text=texts.__getitem__, fetch_bytes={f"repos/{REPOSITORY}/actions/artifacts/77/zip": buffer.getvalue()}.__getitem__,
        )
        self.assertTrue(decision["rerun"], decision["reason"])
        self.assertEqual(json.loads(replay_plan_text())["head"], decision["admitted_head"])
        return decision

    def fence(self, tip: str) -> tuple[int, str, str]:
        import runner_loss

        path = Path(self.enterContext(tempfile.TemporaryDirectory())) / "decision.json"
        path.write_text(json.dumps(self.decision()), encoding="utf-8")
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = runner_loss.main(["fence", "--decision", str(path), "--main-tip", tip])
        return code, out.getvalue(), err.getvalue()

    def test_a_push_before_the_post_declines_the_retry(self) -> None:
        head = json.loads(replay_plan_text())["head"]
        admit = [job for job in self.facts()[1] if job["name"] == "Admit CI request"][0]
        self.assertEqual((0, f"repos/{REPOSITORY}/actions/jobs/{admit['id']}/rerun\n", ""), self.fence(head))
        self.assertEqual((3, "", f"stale: admitted {head} but main is now {REPLAY_NEWER}\n"), self.fence(REPLAY_NEWER))

    def test_a_push_after_the_post_makes_attempt_2_admit_nothing(self) -> None:
        run, _, admission = self.facts()
        history = json.loads((REPLAY / "pre-post-race" / "history.json").read_text(encoding="utf-8"))
        tip = history["main_tip_after_attempt"]["2"]
        self.assertEqual(REPLAY_NEWER, tip)
        run_path = Path(self.enterContext(tempfile.TemporaryDirectory())) / "attempt-1.json"
        run_path.write_text(json.dumps(run), encoding="utf-8")
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = post_merge_report.main(["admission", "recheck", "--admission", str(admission), "--run", str(run_path),
                                           "--main-tip", tip])
        self.assertEqual((3, ""), (code, out.getvalue()))
        self.assertIn("stale", err.getvalue())
        jobs = json.loads((REPLAY / "pre-post-race" / "github" / "jobs-attempt-2.json").read_text(encoding="utf-8"))[0]["jobs"]
        admit = [job for job in jobs if job["name"] == "Admit CI request"]
        self.assertEqual([("failure", 2)], [(job["conclusion"], job["run_attempt"]) for job in admit])
        self.assertEqual({"skipped"}, {job["conclusion"] for job in jobs if job["name"] != "Admit CI request"})


class AuditJobNameTests(unittest.TestCase):
    def test_the_current_and_historical_audit_labels_are_audits_and_lookalikes_are_not(self) -> None:
        for name in ("area-ci (a) / Check required results", "area-ci (b) / coverage-audit"):
            self.assertRegex(name, post_merge_report.AUDIT_JOB)
        for name in ("area-ci (a) / Check required results extra", "area-ci (a) / Publish accepted capability gaps"):
            self.assertNotRegex(name, post_merge_report.AUDIT_JOB)


if __name__ == "__main__":
    unittest.main(verbosity=2)
