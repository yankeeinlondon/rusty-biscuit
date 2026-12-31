#!/usr/bin/env python3
"""The `ci_artifact_binding` contract of `artifact_binding.py`.

The positive fixture `evidence-client/tests/fixtures/run-records/binding-v1.json`
is the Rust reader's (`evidence_client::run_records::ArtifactBinding`) own
fixture; this suite proves the Python writer emits exactly those bytes and the
Python reader accepts them, so the two languages are pinned to one document.
"""
from __future__ import annotations

import contextlib
import io
import json
import tempfile
import unittest
from pathlib import Path

import artifact_binding
import schema
from artifact_binding import (
    BindingError,
    build_binding,
    read_binding,
    read_jobs,
    verify_artifact,
    write_binding,
)

HERE = Path(__file__).resolve().parent
FIXTURE = HERE.parents[1] / "evidence-client" / "tests" / "fixtures" / "run-records" / "binding-v1.json"
HEAD = "2" * 40
PLAN_BYTES = b'{"head":"' + HEAD.encode() + b'"}\n'
STATUS = b'{"package":"alpha","result":"success"}'


def fixture() -> dict:
    return json.loads(FIXTURE.read_text(encoding="utf-8"))


def problems_of(document: object) -> list[str]:
    try:
        read_binding(json.dumps(document), "binding.json")
    except BindingError as error:
        return error.problems
    raise AssertionError(f"accepted {document}")


def listing(*jobs: tuple[int, int]) -> dict:
    """One exact-attempt jobs page holding `(id, run_attempt)` jobs."""
    return {
        "total_count": len(jobs),
        "jobs": [{"id": job_id, "name": f"job {job_id}", "run_attempt": run_attempt} for job_id, run_attempt in jobs],
    }


class DocumentTests(unittest.TestCase):
    def test_the_python_writer_emits_the_rust_fixture(self) -> None:
        document = fixture()
        built = build_binding(
            run_id=900, source_attempt=1, admitted_head=HEAD, plan_sha256=document["plan_sha256"],
            artifact="ci-results-alpha", area="alpha", producer_job_id=7001, members=document["members"],
        )
        self.assertEqual(FIXTURE.read_text(encoding="utf-8"), schema.canonical(built) + "\n")
        self.assertEqual(document, read_binding(FIXTURE.read_text(encoding="utf-8"), str(FIXTURE)))

    def test_explicit_null_area_and_producer_round_trip(self) -> None:
        document = fixture()
        document["area"] = None
        document["producer_job_id"] = None
        self.assertEqual(document, read_binding(schema.canonical(document), "binding.json"))

    def test_every_field_refuses_absent_null_wrong_type_and_empty(self) -> None:
        # (field, wrong-typed value, empty value or None when the type has none)
        shapes = [
            ("run_id", "900", 0),
            ("source_attempt", True, 0),
            ("admitted_head", 2, ""),
            ("plan_sha256", 1.5, ""),
            ("artifact", ["ci-results-alpha"], ""),
            ("area", 7, ""),
            ("producer_job_id", 7001.0, 0),
            ("members", ["ci-results.json"], {}),
        ]
        for name, wrong, empty in shapes:
            with self.subTest(field=name):
                absent = fixture()
                del absent[name]
                self.assertEqual([f"/{name}"], [problem.split(":")[0] for problem in problems_of(absent)])
                null = fixture()
                null[name] = None
                if name in artifact_binding.NULLABLE_FIELDS:
                    self.assertEqual(null, read_binding(json.dumps(null), "binding.json"))
                else:
                    self.assertEqual([f"/{name}: is null"], problems_of(null))
                for value in (wrong, empty):
                    bad = fixture()
                    bad[name] = value
                    self.assertTrue(problems_of(bad)[0].startswith(f"/{name}"), problems_of(bad))

    def test_kind_and_version_are_read_first_and_unknown_fields_refused(self) -> None:
        document = fixture()
        document["kind"] = "ci_admission"
        document["run_id"] = "nonsense"
        self.assertEqual(["/kind: is \"ci_admission\", expected 'ci_artifact_binding'"], problems_of(document))
        for version in (2, True, 1.0):
            document = fixture()
            document["schema_version"] = version
            document["run_id"] = "nonsense"
            self.assertEqual(1, len(problems_of(document)))
            self.assertIn("incompatible ci_artifact_binding version", problems_of(document)[0])
        extra = fixture()
        extra["attempt"] = 1
        self.assertEqual(["/attempt: is not a field of this document"], problems_of(extra))

    def test_members_never_list_the_binding_and_need_strict_digests(self) -> None:
        for members in ({"binding.json": "a" * 64}, {"": "a" * 64}, {"x.json": "A" * 64}, {"x.json": "a" * 63}):
            with self.subTest(members=members):
                document = fixture()
                document["members"] = members
                self.assertTrue(problems_of(document)[0].startswith("/members/"))

    def test_a_duplicate_key_or_trailing_content_is_refused(self) -> None:
        text = FIXTURE.read_text(encoding="utf-8")
        with self.assertRaises(BindingError) as caught:
            read_binding(text.replace('"run_id":900', '"run_id":900,"run_id":901'), "binding.json")
        self.assertIn("duplicate key", str(caught.exception))
        with self.assertRaises(BindingError) as caught:
            read_binding(text + "{}", "binding.json")
        self.assertIn("(document)", str(caught.exception))


class VerifyTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        self.plan = self.root / "resolved-plan.json"
        self.plan.write_bytes(PLAN_BYTES)
        self.plan_sha256 = artifact_binding.file_sha256(self.plan)

    def tearDown(self) -> None:
        self.temp.cleanup()

    def artifact(self, name: str, source_attempt: int, producer: int | None) -> Path:
        directory = self.root / "artifacts" / name
        directory.mkdir(parents=True)
        (directory / "status.json").write_bytes(STATUS)
        write_binding(
            directory, members=["status.json"], run_id=900, source_attempt=source_attempt, admitted_head=HEAD,
            plan_sha256=self.plan_sha256, artifact=name, area=None, producer_job_id=producer,
        )
        return directory

    def verify(self, directory: Path, attempt: int, jobs: dict) -> list[str]:
        return verify_artifact(
            directory, run_id=900, attempt=attempt, admitted_head=HEAD, plan_sha256=self.plan_sha256,
            jobs=read_jobs(jobs, attempt, "jobs.json"),
        )

    def test_a_current_upload_is_accepted(self) -> None:
        directory = self.artifact("status-alpha-L1-ubuntu-latest", 2, 11)
        self.assertEqual([], self.verify(directory, 2, listing((11, 2))))

    def test_a_retained_jobs_earlier_upload_is_accepted(self) -> None:
        directory = self.artifact("status-alpha-L1-ubuntu-latest", 1, 11)
        self.assertEqual([], self.verify(directory, 2, listing((11, 1), (12, 2))))

    def test_a_rerun_jobs_older_upload_is_refused(self) -> None:
        directory = self.artifact("status-alpha-L1-ubuntu-latest", 1, 11)
        reasons = self.verify(directory, 2, listing((11, 2)))
        self.assertEqual(1, len(reasons))
        self.assertIn("ran in attempt 2", reasons[0])

    def test_a_producer_absent_from_the_attempt_is_refused(self) -> None:
        directory = self.artifact("status-alpha-L1-ubuntu-latest", 1, 11)
        self.assertIn("is not a job of attempt 2", self.verify(directory, 2, listing((12, 2)))[0])

    def test_an_unnamed_producer_counts_only_for_the_current_attempt(self) -> None:
        current = self.artifact("status-alpha-check-ubuntu-latest", 2, None)
        self.assertEqual([], self.verify(current, 2, listing()))
        older = self.artifact("status-alpha-lint", 1, None)
        self.assertIn("names no producer job", self.verify(older, 2, listing())[0])

    def test_a_missing_member_and_an_unlisted_json_member_are_refused(self) -> None:
        missing = self.artifact("status-alpha-L1-ubuntu-latest", 2, 11)
        (missing / "status.json").unlink()
        self.assertEqual(["status.json is listed but absent"], self.verify(missing, 2, listing((11, 2))))
        extra = self.artifact("status-alpha-L2-ubuntu-latest", 2, 11)
        (extra / "stale.json").write_text("{}", encoding="utf-8")
        (extra / "notes.txt").write_text("rides along", encoding="utf-8")
        self.assertEqual(["stale.json is not listed by the binding"], self.verify(extra, 2, listing((11, 2))))

    def test_another_request_or_artifact_is_refused(self) -> None:
        directory = self.artifact("status-alpha-L1-ubuntu-latest", 2, 11)
        jobs = read_jobs(listing((11, 2)), 2, "jobs.json")
        common = {"run_id": 900, "attempt": 2, "admitted_head": HEAD, "plan_sha256": self.plan_sha256, "jobs": jobs}
        for name, value in (("run_id", 901), ("admitted_head", "3" * 40), ("plan_sha256", "0" * 64)):
            with self.subTest(field=name):
                self.assertIn(f"/{name}", verify_artifact(directory, **{**common, name: value})[0])
        renamed = directory.with_name("status-beta-L1-ubuntu-latest")
        directory.rename(renamed)
        self.assertIn("/artifact", verify_artifact(renamed, **common)[0])
        (renamed / "binding.json").unlink()
        self.assertEqual(["holds no binding.json"], verify_artifact(renamed, **common))

    def test_the_writer_refuses_an_unlisted_json_member(self) -> None:
        directory = self.root / "status-alpha-lint"
        directory.mkdir()
        (directory / "status.json").write_bytes(STATUS)
        (directory / "other.json").write_text("{}", encoding="utf-8")
        with self.assertRaises(BindingError):
            write_binding(
                directory, members=["status.json"], run_id=900, source_attempt=1, admitted_head=HEAD,
                plan_sha256=self.plan_sha256, artifact=directory.name, area=None, producer_job_id=None,
            )
        self.assertFalse((directory / "binding.json").exists())

    def test_an_incomplete_or_inconsistent_listing_is_refused(self) -> None:
        short = listing((11, 1))
        short["total_count"] = 2
        later = listing((11, 3))
        repeated = [listing((11, 1)), listing((11, 1))]
        for document in (short, later, repeated, [], {"jobs": []}):
            with self.subTest(document=document):
                with self.assertRaises(BindingError):
                    read_jobs(document, 2, "jobs.json")
        pages = [{"total_count": 2, "jobs": listing((11, 1))["jobs"]}, {"total_count": 2, "jobs": listing((12, 2))["jobs"]}]
        self.assertEqual({11, 12}, set(read_jobs(pages, 2, "jobs.json")))


class CliTests(unittest.TestCase):
    def call(self, *argv: str) -> tuple[int, str, str]:
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = artifact_binding.main(list(argv))
        return code, out.getvalue(), err.getvalue()

    def test_write_then_verify_removes_only_the_stale_directory(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            plan = root / "resolved-plan.json"
            plan.write_bytes(PLAN_BYTES)
            identity = ["--run-id", "900", "--admitted-head", HEAD, "--plan", str(plan)]
            directories = []
            for name, attempt, job in (("status-a-lint", "1", "11"), ("status-b-lint", "1", "12")):
                directory = root / name
                directory.mkdir()
                (directory / "status.json").write_bytes(STATUS)
                code, _, err = self.call(
                    "write", "--dir", str(directory), "--artifact", name, "--attempt", attempt,
                    "--producer-job-id", job, "--member", "status.json", *identity,
                )
                self.assertEqual((0, ""), (code, err))
                directories.append(str(directory))
            written = json.loads((root / "status-a-lint" / "binding.json").read_text(encoding="utf-8"))
            self.assertEqual((None, 11), (written["area"], written["producer_job_id"]))
            jobs = root / "jobs.json"
            # gh api --paginate --slurp: a list of pages.
            jobs.write_text(json.dumps([listing((11, 1), (12, 2))]), encoding="utf-8")
            code, out, err = self.call(
                "verify", "--attempt", "2", "--jobs", str(jobs), "--remove", *identity, *directories,
            )
            self.assertEqual(0, code)
            report = json.loads(out)
            self.assertEqual(["status-a-lint"], report["accepted"])
            self.assertEqual(["status-b-lint"], [entry["artifact"] for entry in report["refused"]])
            self.assertIn("refused status-b-lint", err)
            self.assertTrue((root / "status-a-lint").is_dir())
            self.assertFalse((root / "status-b-lint").exists())

    def test_an_empty_producer_writes_null_and_a_bad_one_fails(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            plan = root / "plan.json"
            plan.write_bytes(PLAN_BYTES)
            (root / "status.json").write_bytes(STATUS)
            base = ["write", "--dir", str(root), "--artifact", "x", "--run-id", "900", "--attempt", "1",
                    "--admitted-head", HEAD, "--plan", str(plan), "--member", "status.json", "--member", "plan.json"]
            self.assertEqual(0, self.call(*base, "--producer-job-id", "")[0])
            written = json.loads((root / "binding.json").read_text(encoding="utf-8"))
            self.assertIsNone(written["producer_job_id"])
            code, _, err = self.call(*base, "--producer-job-id", "abc")
            self.assertEqual(1, code)
            self.assertIn("--producer-job-id", err)

    def test_an_unreadable_listing_fails_without_removing_anything(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            plan = root / "plan.json"
            plan.write_bytes(PLAN_BYTES)
            jobs = root / "jobs.json"
            jobs.write_text('{"total_count":0,"jobs":[]}{}', encoding="utf-8")
            kept = root / "status-a-lint"
            kept.mkdir()
            code, _, err = self.call(
                "verify", "--run-id", "900", "--attempt", "2", "--admitted-head", HEAD, "--plan", str(plan),
                "--jobs", str(jobs), "--remove", str(kept),
            )
            self.assertEqual(1, code)
            self.assertIn("jobs.json", err)
            self.assertTrue(kept.is_dir())


if __name__ == "__main__":
    unittest.main(verbosity=2)
