#!/usr/bin/env python3
"""`artifact_dirs.py`: one directory per downloaded artifact, at the workflow boundary.

`download_like_the_action` reproduces `actions/download-artifact`'s
extraction rule (v7 `src/download-artifact.ts`: a lone match is extracted
into `path`, every other into `path/<name>/`, regardless of
`merge-multiple: false`). The boundary tests hand that layout, for zero, one,
and many matches, through the normalizer to the real readers: the run
record's slice and build readers, the audit's binding verifier, and the
per-name directory walk the rollup and runner-loss attribution share. The
same tests also run the readers on the action's raw layout, which is the
defect: a lone artifact there is read as never published.
"""
from __future__ import annotations

import contextlib
import hashlib
import io
import json
import shutil
import tempfile
import unittest
import zipfile
from pathlib import Path

import artifact_binding
import artifact_dirs
import post_merge_report
from artifact_dirs import ANCHOR_MEMBER, LayoutError
from test_post_merge_report import REPOSITORY, Scenario

ANCHOR = "ci-download-anchor-record-1"
ABSENT = object()
COUNTED = object()


def scratch(test: unittest.TestCase) -> Path:
    directory = tempfile.TemporaryDirectory()
    test.addCleanup(directory.cleanup)
    return Path(directory.name)


def download_like_the_action(uploaded: dict[str, Path], listed: list[str], path: Path) -> Path:
    """What `download-artifact` writes for a pattern that selected `listed`."""
    path.mkdir(parents=True, exist_ok=True)
    for name in listed:
        target = path if len(listed) == 1 else path / name
        shutil.copytree(uploaded[name], target, dirs_exist_ok=True)
    return path


def anchor_dir(root: Path, name: str = ANCHOR) -> Path:
    directory = root / "uploads" / name
    artifact_dirs.write_anchor(directory, name)
    return directory


def zipped(directory: Path) -> bytes:
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, "w") as archive:
        for member in sorted(directory.rglob("*")):
            if member.is_file():
                archive.write(member, member.relative_to(directory).as_posix())
    return buffer.getvalue()


class PatternTests(unittest.TestCase):
    def test_the_anchor_joins_a_glob_or_a_flat_list(self) -> None:
        self.assertEqual("{ci-results-*,a}", artifact_dirs.with_anchor("ci-results-*", "a"))
        self.assertEqual("{ci-results-*,build-status-*,a}",
                         artifact_dirs.with_anchor("{ci-results-*,build-status-*}", "a"))
        self.assertTrue(artifact_dirs.matches("{status-alpha-*,build-status-*}", "build-status-x-y-z"))
        self.assertFalse(artifact_dirs.matches("{status-alpha-*,build-status-*}", "status-beta-L1-x"))

    def test_a_nested_or_partial_brace_is_refused(self) -> None:
        for pattern in ("{a,{b,c}}", "a{b,c}", "{a,}", "{}"):
            with self.assertRaises(LayoutError, msg=pattern):
                artifact_dirs.patterns_of(pattern)

    def test_an_unsafe_name_is_never_placed(self) -> None:
        for name in ("", ".", "..", "a/b", "a\\b", ".hidden"):
            with self.assertRaises(LayoutError, msg=name):
                artifact_dirs.write_anchor(scratch(self), name)


class NormalizeTests(unittest.TestCase):
    """The three layouts the action can leave once the anchor is in the pattern."""

    def setUp(self) -> None:
        self.root = scratch(self)
        self.uploaded = {ANCHOR: anchor_dir(self.root)}
        for name in ("status-alpha-L1-ubuntu-latest", "status-beta-L1-ubuntu-latest"):
            directory = self.root / "uploads" / name
            (directory / "nested").mkdir(parents=True)
            (directory / "status.json").write_text(json.dumps({"name": name}), encoding="utf-8")
            (directory / "nested" / "junit.xml").write_text("<x/>", encoding="utf-8")
            self.uploaded[name] = directory
        self.dest = self.root / "ci-artifacts"
        (self.dest / "ci-resolved-plan").mkdir(parents=True)

    def place(self, *names: str) -> list[str]:
        download = download_like_the_action(self.uploaded, [*names, ANCHOR], self.root / "download")
        return artifact_dirs.normalize(download, ANCHOR, self.dest)

    def test_zero_matches_leave_only_the_anchor_at_the_root_and_place_nothing(self) -> None:
        self.assertEqual([], self.place())
        self.assertEqual(["ci-resolved-plan"], sorted(entry.name for entry in self.dest.iterdir()))

    def test_one_match_arrives_in_its_own_directory(self) -> None:
        self.assertEqual(["status-alpha-L1-ubuntu-latest"], self.place("status-alpha-L1-ubuntu-latest"))
        placed = self.dest / "status-alpha-L1-ubuntu-latest"
        self.assertEqual({"name": "status-alpha-L1-ubuntu-latest"},
                         json.loads((placed / "status.json").read_text(encoding="utf-8")))
        self.assertTrue((placed / "nested" / "junit.xml").is_file())
        self.assertFalse((self.dest / ANCHOR).exists())

    def test_many_matches_each_arrive_in_their_own_directory(self) -> None:
        names = ["status-alpha-L1-ubuntu-latest", "status-beta-L1-ubuntu-latest"]
        self.assertEqual(names, self.place(*names))
        self.assertEqual(["ci-resolved-plan", *names], sorted(entry.name for entry in self.dest.iterdir()))

    def test_the_actions_lone_match_without_an_anchor_is_refused_not_guessed(self) -> None:
        download = download_like_the_action(self.uploaded, ["status-alpha-L1-ubuntu-latest"], self.root / "raw")
        with self.assertRaisesRegex(LayoutError, "flattened and its name is unknown"):
            artifact_dirs.normalize(download, ANCHOR, self.dest)

    def test_directories_without_the_anchor_are_refused(self) -> None:
        names = ["status-alpha-L1-ubuntu-latest", "status-beta-L1-ubuntu-latest"]
        download = download_like_the_action(self.uploaded, names, self.root / "raw")
        with self.assertRaisesRegex(LayoutError, "was not downloaded"):
            artifact_dirs.normalize(download, ANCHOR, self.dest)

    def test_a_listing_with_the_anchor_is_kept_with_or_without_matches(self) -> None:
        for names in ([], ["status-alpha-L1-ubuntu-latest"]):
            with self.subTest(names=names):
                download = download_like_the_action(self.uploaded, [*names, ANCHOR], self.root / f"kept-{len(names)}")
                self.assertTrue(artifact_dirs.listed(download, ANCHOR))
                self.assertEqual(names, artifact_dirs.normalize(download, ANCHOR, self.dest))

    def test_a_stale_listing_is_cleared_so_the_second_download_starts_empty(self) -> None:
        both = ["status-alpha-L1-ubuntu-latest", "status-beta-L1-ubuntu-latest"]
        for index, names in enumerate((both, both[:1])):
            with self.subTest(names=names):
                download = download_like_the_action(self.uploaded, names, self.root / f"stale-{index}")
                self.assertFalse(artifact_dirs.listed(download, ANCHOR))
                self.assertFalse(download.exists())
        self.assertFalse(artifact_dirs.listed(self.root / "never-created", ANCHOR))

    def test_another_jobs_anchor_or_a_missing_download_is_refused(self) -> None:
        other = "ci-download-anchor-report-1"
        self.uploaded[other] = anchor_dir(self.root, other)
        download = download_like_the_action(self.uploaded, [other], self.root / "other")
        with self.assertRaises(LayoutError):
            artifact_dirs.normalize(download, ANCHOR, self.dest)
        with self.assertRaisesRegex(LayoutError, "does not exist"):
            artifact_dirs.normalize(self.root / "never", ANCHOR, self.dest)

    def test_an_artifact_lands_over_an_existing_directory_member_by_member(self) -> None:
        existing = self.dest / "status-alpha-L1-ubuntu-latest"
        existing.mkdir()
        (existing / "status.json").write_text("old", encoding="utf-8")
        (existing / "kept.txt").write_text("kept", encoding="utf-8")
        self.place("status-alpha-L1-ubuntu-latest")
        self.assertEqual({"name": "status-alpha-L1-ubuntu-latest"},
                         json.loads((existing / "status.json").read_text(encoding="utf-8")))
        self.assertEqual("kept", (existing / "kept.txt").read_text(encoding="utf-8"))

    def test_the_cli_writes_the_anchor_and_reports_what_it_placed(self) -> None:
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = artifact_dirs.main(["anchor", "--name", "ci-download-anchor-x-2",
                                       "--dir", str(self.root / "cli-anchor"), "--pattern", "ci-results-*"])
        self.assertEqual((0, "{ci-results-*,ci-download-anchor-x-2}\n"), (code, out.getvalue()))
        self.assertTrue((self.root / "cli-anchor" / ANCHOR_MEMBER).is_file())
        download = download_like_the_action(self.uploaded, ["status-alpha-L1-ubuntu-latest"], self.root / "raw")
        err = io.StringIO()
        with contextlib.redirect_stderr(err):
            code = artifact_dirs.main(["normalize", "--download", str(download), "--anchor", ANCHOR,
                                       "--dest", str(self.dest)])
        self.assertEqual(1, code)
        self.assertIn("artifact_dirs:", err.getvalue())


class FetchTests(unittest.TestCase):
    """The run-wide form: the action's REST `findBy` listing, newest ID per name."""

    def setUp(self) -> None:
        self.root = scratch(self)
        self.listing: list[dict] = []
        self.archives: dict[int, bytes] = {}
        self.calls: list[str] = []

    def upload(self, name: str, identifier: int, members: dict[str, str], **fields: object) -> None:
        directory = self.root / "uploads" / f"{name}-{identifier}"
        directory.mkdir(parents=True)
        for member, text in members.items():
            (directory / member).parent.mkdir(parents=True, exist_ok=True)
            (directory / member).write_text(text, encoding="utf-8")
        archive = zipped(directory)
        self.archives[identifier] = archive
        self.listing.append({"id": identifier, "name": name, "expired": False,
                             "digest": "sha256:" + hashlib.sha256(archive).hexdigest(), **fields})

    def get(self, path: str) -> bytes:
        self.calls.append(path)
        if path.startswith(f"repos/{REPOSITORY}/actions/runs/900/artifacts?"):
            page = int(path.rsplit("page=", 1)[1])
            size = artifact_dirs.PAGE_SIZE
            return json.dumps({"total_count": len(self.listing),
                               "artifacts": self.listing[(page - 1) * size:page * size]}).encode()
        identifier = int(path.split("/artifacts/")[1].split("/")[0])
        return self.archives[identifier]

    def fetch(self, pattern: str) -> list[str]:
        return artifact_dirs.fetch(REPOSITORY, 900, pattern, self.root / "dest", self.root / "scratch", self.get)

    def test_one_match_arrives_in_its_own_directory(self) -> None:
        self.upload("ci-results-alpha-1", 11, {"ci-results-alpha.json": "{}"})
        self.upload("junit-alpha-L1-ubuntu-latest", 12, {"L1/alpha.xml": "<x/>"})
        self.assertEqual(["ci-results-alpha-1"], self.fetch("{ci-results-*,build-status-*}"))
        self.assertTrue((self.root / "dest" / "ci-results-alpha-1" / "ci-results-alpha.json").is_file())
        self.assertEqual(["ci-results-alpha-1"], [entry.name for entry in (self.root / "dest").iterdir()])

    def test_zero_matches_place_nothing_and_many_each_get_a_directory(self) -> None:
        self.assertEqual([], self.fetch("ci-results-*"))
        self.upload("ci-results-alpha-1", 11, {"a.json": "{}"})
        self.upload("ci-results-beta-1", 12, {"b.json": "{}"})
        self.assertEqual(["ci-results-alpha-1", "ci-results-beta-1"], self.fetch("ci-results-*"))

    def test_the_newest_artifact_of_a_repeated_name_wins_wherever_it_is_listed(self) -> None:
        self.upload("status-alpha-L1-ubuntu-latest", 30, {"status.json": "attempt 2"})
        self.upload("status-alpha-L1-ubuntu-latest", 10, {"status.json": "attempt 1"})
        self.fetch("status-*")
        self.assertEqual("attempt 2", (self.root / "dest" / "status-alpha-L1-ubuntu-latest" / "status.json")
                         .read_text(encoding="utf-8"))
        self.assertNotIn(f"repos/{REPOSITORY}/actions/artifacts/10/zip", self.calls)

    def test_every_page_is_read(self) -> None:
        for index in range(artifact_dirs.PAGE_SIZE + 1):
            self.listing.append({"id": index + 1, "name": f"other-{index}", "expired": False})
        self.upload("ci-results-alpha-1", 500, {"a.json": "{}"})
        self.assertEqual(["ci-results-alpha-1"], self.fetch("ci-results-*"))

    def test_a_digest_mismatch_and_an_escaping_member_are_refused(self) -> None:
        self.upload("ci-results-alpha-1", 11, {"a.json": "{}"}, digest="sha256:" + "0" * 64)
        with self.assertRaisesRegex(LayoutError, "downloaded as sha256:"):
            self.fetch("ci-results-*")
        self.listing.clear()
        buffer = io.BytesIO()
        with zipfile.ZipFile(buffer, "w") as archive:
            archive.writestr("../escape.json", "{}")
        self.archives[12] = buffer.getvalue()
        self.listing.append({"id": 12, "name": "ci-results-beta-1", "expired": False})
        with self.assertRaisesRegex(LayoutError, "would leave its artifact directory"):
            self.fetch("ci-results-*")
        self.assertFalse((self.root / "escape.json").exists())

    def test_an_expired_artifact_is_skipped_and_reported(self) -> None:
        self.upload("ci-results-alpha-1", 11, {"a.json": "{}"}, expired=True)
        err = io.StringIO()
        with contextlib.redirect_stderr(err):
            self.assertEqual([], self.fetch("ci-results-*"))
        self.assertIn("has expired", err.getvalue())

    def test_a_malformed_listing_is_refused(self) -> None:
        for body in (b"[]", b"{}", b'{"artifacts": [1]}', b'{"total_count": 1, "artifacts": [{"name": "x"}]}'):
            with self.assertRaises(LayoutError, msg=body):
                artifact_dirs.fetch(REPOSITORY, 900, "*", self.root / "dest", self.root / "scratch",
                                    lambda path, body=body: body)


#: The shipped full plan (`ci-planner select --resolved-plan --event
#: workflow_dispatch --all`) executes 286 L1 cells, and each uploads these four
#: artifacts: the run's smallest full-scope inventory.
FULL_PLAN_L1_CELLS = 286
L1_UPLOADS = ("junit", "status", "completion", "observation")
ENVIRONMENTS = ("ubuntu-latest", "macos-latest", "windows-latest", "wsl2-ubuntu")


def full_plan_inventory() -> list[str]:
    return [f"{prefix}-package-{cell // len(ENVIRONMENTS):03}-L1-{ENVIRONMENTS[cell % len(ENVIRONMENTS)]}"
            for cell in range(FULL_PLAN_L1_CELLS) for prefix in L1_UPLOADS]


class ListingCapacityTests(unittest.TestCase):
    """A run-wide listing is complete at its `total_count`, within the page cap."""

    def setUp(self) -> None:
        self.root = scratch(self)
        self.pages: list[int] = []

    def serve(self, rows: list[dict], total: object = COUNTED, page_len: int = artifact_dirs.PAGE_SIZE,
              archives: dict[int, bytes] | None = None):
        """GitHub's pages of `rows`; `total` is `total_count` (`ABSENT` omits it)."""
        def get(path: str) -> bytes:
            if "/actions/artifacts/" in path:
                return (archives or {})[int(path.split("/artifacts/")[1].split("/")[0])]
            page = int(path.rsplit("page=", 1)[1])
            self.pages.append(page)
            body: dict = {"artifacts": rows[(page - 1) * page_len:page * page_len]}
            if total is not ABSENT:
                body["total_count"] = len(rows) if total is COUNTED else total
            return json.dumps(body).encode()
        return get

    @staticmethod
    def rows(count: int) -> list[dict]:
        return [{"id": index + 1, "name": f"artifact-{index + 1}", "expired": False} for index in range(count)]

    def test_a_full_scope_inventory_is_listed_and_its_audit_and_record_inputs_are_fetched(self) -> None:
        inventory = full_plan_inventory()
        self.assertEqual(1_144, len(inventory))
        rows = [{"id": index + 1, "name": name, "expired": False} for index, name in enumerate(inventory)]
        archives = {}
        for name in ("status-package-071-L1-wsl2-ubuntu", "ci-results-alpha-1", "build-status-alpha"):
            directory = self.root / "uploads" / name
            directory.mkdir(parents=True)
            (directory / "result.json").write_text(name, encoding="utf-8")
            identifier = len(rows) + 1
            archives[identifier] = zipped(directory)
            rows.append({"id": identifier, "name": name, "expired": False})
        get = self.serve(rows, archives=archives)
        # The area audit's overlay (a rerun's newer upload of a listed name) and
        # the run record's retained download.
        self.assertEqual(["status-package-071-L1-wsl2-ubuntu"],
                         artifact_dirs.fetch(REPOSITORY, 900, "{status-package-071-L1-wsl2-ubuntu,build-status-*-L2}",
                                             self.root / "audit", self.root / "scratch", get))
        self.assertEqual(list(range(1, 13)), self.pages)
        self.assertEqual(["build-status-alpha", "ci-results-alpha-1"],
                         artifact_dirs.fetch(REPOSITORY, 900, "{ci-results-*,build-status-*}",
                                             self.root / "record", self.root / "scratch", get))
        self.assertEqual("status-package-071-L1-wsl2-ubuntu",
                         (self.root / "audit" / "status-package-071-L1-wsl2-ubuntu" / "result.json")
                         .read_text(encoding="utf-8"))

    def test_a_listing_ends_at_its_total_count_without_another_page(self) -> None:
        cap = artifact_dirs.MAX_PAGES * artifact_dirs.PAGE_SIZE
        for count, pages in ((0, 1), (999, 10), (1_000, 10), (1_144, 12), (cap, artifact_dirs.MAX_PAGES)):
            with self.subTest(count=count):
                self.pages.clear()
                listed = artifact_dirs.list_artifacts(REPOSITORY, 900, self.serve(self.rows(count)))
                self.assertEqual(count, len(listed))
                self.assertEqual(list(range(1, pages + 1)), self.pages)

    def test_an_oversized_incomplete_or_miscounted_listing_is_refused(self) -> None:
        cap = artifact_dirs.MAX_PAGES * artifact_dirs.PAGE_SIZE
        size = artifact_dirs.PAGE_SIZE
        cases = (
            ("over the cap", self.rows(size), cap + 1, size, f"lists {cap + 1} artifacts, more than {cap}", [1]),
            ("short page", self.rows(150), 250, size, r"\(page 2\): total_count is 250, but 150", [1, 2]),
            ("more listed", self.rows(150), 120, size, r"\(page 2\): total_count is 120, but 150", [1, 2]),
            ("oversized page", self.rows(size + 1), size + 1, size + 1, f"holds more than {size} artifacts", [1]),
        )
        for label, rows, total, page_len, message, pages in cases:
            with self.subTest(label):
                self.pages.clear()
                with self.assertRaisesRegex(LayoutError, message):
                    artifact_dirs.list_artifacts(REPOSITORY, 900, self.serve(rows, total, page_len))
                self.assertEqual(pages, self.pages)
        for label, total in (("absent", ABSENT), ("null", None), ("a string", "5"), ("negative", -1),
                             ("fractional", 1.5), ("a boolean", True)):
            with self.subTest(label):
                with self.assertRaisesRegex(LayoutError, r"\(page 1\): total_count must be a non-negative integer"):
                    artifact_dirs.list_artifacts(REPOSITORY, 900, self.serve(self.rows(5), total))


class RecordBoundaryTests(unittest.TestCase):
    """The run record's readers over the action's real layout, raw and normalized."""

    def setUp(self) -> None:
        self.scenario = Scenario(self, "full")
        self.files = self.scenario.write_inputs()
        self.uploads = self.scenario.root / "artifacts"
        self.uploaded = {entry.name: entry for entry in self.uploads.iterdir()}
        self.uploaded[ANCHOR] = anchor_dir(self.scenario.root)
        [self.build] = [b for b in self.scenario.plan["builds"]
                        if b["package"] == "alpha" and b["producer"] == "ubuntu-latest"]
        self.build_name = f"build-status-alpha-ubuntu-latest-{self.build['key']}"
        self.count = 0

    def identity(self) -> dict:
        return {"run_id": 900, "attempt": 1, "admitted_head": self.scenario.head,
                "plan_sha256": self.scenario.plan_sha256()}

    def slice_of(self, artifacts: Path, area: str = "alpha") -> dict:
        return post_merge_report.read_area_slice(area, self.scenario.jobs, artifacts, **self.identity())

    def build_of(self, artifacts: Path) -> dict:
        rows = post_merge_report.build_rows(self.scenario.plan, self.scenario.jobs, artifacts, **self.identity())
        [row] = [row for row in rows if row["key"] == self.build["key"]]
        return row

    def raw(self, *names: str) -> Path:
        self.count += 1
        return download_like_the_action(self.uploaded, list(names), self.scenario.root / f"raw-{self.count}")

    def normalized(self, *names: str) -> Path:
        self.count += 1
        download = download_like_the_action(self.uploaded, [*names, ANCHOR], self.scenario.root / f"dl-{self.count}")
        dest = self.scenario.root / f"dest-{self.count}"
        self.assertEqual(sorted(names), artifact_dirs.normalize(download, ANCHOR, dest))
        return dest

    def test_a_lone_slice_in_the_actions_layout_reads_as_unpublished_and_normalized_reads_its_cells(self) -> None:
        control = self.slice_of(self.uploads)
        self.assertIsNotNone(control["proof"])
        raw = self.slice_of(self.raw("ci-results-alpha-1"))
        self.assertEqual((None, "incomplete-publication"), (raw["proof"], raw["failure_class"]))
        self.assertIn("published no ci-results-alpha-1", raw["detail"])
        self.assertEqual(control, self.slice_of(self.normalized("ci-results-alpha-1")))

    def test_a_lone_build_status_in_the_actions_layout_loses_its_stage_and_normalized_keeps_it(self) -> None:
        control = self.build_of(self.uploads)
        self.assertEqual(("success", "publish"), (control["result"], control["stage"]))
        raw = self.build_of(self.raw(self.build_name))
        self.assertEqual((None, None), (raw["result"], raw["stage"]))
        self.assertIn(f"no {self.build_name} was published", raw["detail"])
        self.assertEqual(control, self.build_of(self.normalized(self.build_name)))

    def test_zero_matches_read_as_unpublished_through_the_normalizer(self) -> None:
        dest = self.normalized()
        self.assertEqual("incomplete-publication", self.slice_of(dest)["failure_class"])
        self.assertIn("was published", self.build_of(dest)["detail"])

    def test_every_published_input_reads_as_it_does_in_named_directories(self) -> None:
        names = sorted(name for name in self.uploaded if name != ANCHOR)
        dest = self.normalized(*names)
        for area in ("alpha", "beta"):
            self.assertEqual(self.slice_of(self.uploads, area), self.slice_of(dest, area))
        self.assertEqual(self.build_of(self.uploads), self.build_of(dest))

    def test_the_whole_record_of_a_one_slice_download_keeps_that_areas_cells(self) -> None:
        files = self.files

        def record(artifacts: Path) -> dict:
            return post_merge_report.write_record(
                admission_path=files["admission"], run_path=files["run"], jobs_path=files["jobs"],
                artifacts=artifacts, plan_path=files["plan"], scope_attempt=1)

        def alpha(document: dict) -> list[tuple]:
            return sorted((cell["package"], cell["environment"], cell["gate"], cell["disposition"],
                           cell["failure_class"]) for cell in document["cells"] if cell["package"] == "alpha")

        expected = alpha(record(self.uploads))
        self.assertEqual({"proven"}, {cell[3] for cell in expected})
        self.assertNotEqual(expected, alpha(record(self.raw("ci-results-alpha-1"))))
        self.assertEqual(expected, alpha(record(self.normalized("ci-results-alpha-1"))))


class AuditBoundaryTests(unittest.TestCase):
    """The audit reads `status-*` directories: the binding verifier and the rollup's walk."""

    NAME = "status-alpha-L1-ubuntu-latest"

    def setUp(self) -> None:
        self.root = scratch(self)
        self.plan = self.root / "resolved-plan.json"
        self.plan.write_bytes(b'{"head":"' + b"2" * 40 + b'"}\n')
        status = self.root / "uploads" / self.NAME
        status.mkdir(parents=True)
        (status / "status.json").write_text('{"package":"alpha","result":"failure"}', encoding="utf-8")
        artifact_binding.write_binding(
            status, members=["status.json"], run_id=900, source_attempt=2, admitted_head="2" * 40,
            plan_sha256=hashlib.sha256(self.plan.read_bytes()).hexdigest(), artifact=self.NAME, area=None,
            producer_job_id=None,
        )
        self.uploaded = {self.NAME: status, ANCHOR: anchor_dir(self.root)}

    def verify(self, artifacts: Path) -> dict:
        return artifact_binding.verify_directories(
            sorted(artifacts.glob("status-*")), run_id=900, attempt=2, admitted_head="2" * 40,
            plan_sha256=hashlib.sha256(self.plan.read_bytes()).hexdigest(), jobs={}, remove=False,
        )

    def test_a_lone_status_is_invisible_in_the_actions_layout_and_verified_once_normalized(self) -> None:
        raw = download_like_the_action(self.uploaded, [self.NAME], self.root / "raw")
        self.assertEqual({"accepted": [], "refused": []}, self.verify(raw))
        self.assertEqual([], [entry.name for entry in raw.iterdir() if entry.is_dir()])
        download = download_like_the_action(self.uploaded, [self.NAME, ANCHOR], self.root / "download")
        dest = self.root / "ci-artifacts"
        artifact_dirs.normalize(download, ANCHOR, dest)
        self.assertEqual({"accepted": [self.NAME], "refused": []}, self.verify(dest))
        # `ci-rollup`'s `list_artifact_dirs` and `runner_loss.synthesize_status`
        # take each top-level directory's name as its artifact name.
        self.assertEqual([(self.NAME, True)], [(entry.name, entry.is_dir()) for entry in dest.iterdir()])
        self.assertTrue((dest / self.NAME / "status.json").is_file())


if __name__ == "__main__":
    unittest.main(verbosity=2)
