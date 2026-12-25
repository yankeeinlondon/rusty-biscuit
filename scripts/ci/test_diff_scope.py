#!/usr/bin/env python3
"""Tests for `diff_scope.py`, the NUL-framed changed-path parser every
selection boundary shares."""

from __future__ import annotations

import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import diff_scope
from tool_guard import require_tools

ROOT = Path(__file__).resolve().parents[2]

#: Git is how the repo-deps job obtained the checkout it runs this suite from,
#: so its absence is a host anomaly rather than an unprovisioned runner.
GIT_ENFORCED_BY = "`_package-ci.yml`'s `test` job for repo-deps, which checks this repository out with Git"


class DiffScopeParserTests(unittest.TestCase):
    """`--name-status -z` into the planner's `--deleted`/`--renamed-from`/`--` tail.

    The parser every selection boundary shares, so the NUL framing is proved
    once: a status and each path are separate records, and a rename or copy
    carries TWO paths for one status. Mis-stepping that puts a rename's SOURCE
    in the changed list, which is exactly the "unexpectedly missing path" the
    deletion identity exists to distinguish. The source travels on its own,
    as `--renamed-from`, for the test-input search alone.
    """

    @staticmethod
    def stream(*records: str) -> bytes:
        return b"".join(record.encode() + b"\0" for record in records)

    def parse(self, *records: str) -> tuple[list[str], list[str]]:
        changed, deleted, _ = diff_scope.parse_name_status(self.stream(*records))
        return (
            [path.decode() for path in changed],
            [path.decode() for path in deleted],
        )

    def renamed_from(self, *records: str) -> list[str]:
        return [path.decode() for path in diff_scope.parse_name_status(self.stream(*records))[2]]

    def test_a_deletion_is_reported_as_changed_and_as_deleted(self) -> None:
        self.assertEqual((["gone.rs"], ["gone.rs"]), self.parse("D", "gone.rs"))

    def test_an_ordinary_edit_is_changed_and_not_deleted(self) -> None:
        self.assertEqual((["kept.rs"], []), self.parse("M", "kept.rs"))

    def test_a_rename_reports_its_destination_and_neither_path_as_deleted(self) -> None:
        self.assertEqual(
            (["after.rs"], []), self.parse("R100", "before.rs", "after.rs")
        )

    def test_a_copy_reports_its_destination_too(self) -> None:
        self.assertEqual((["copy.rs"], []), self.parse("C75", "source.rs", "copy.rs"))

    def test_a_rename_reports_its_source_as_renamed_from(self) -> None:
        # 869cbb225..330805a84 moved a document a test still named; the old
        # name is the only thing that finds that test.
        self.assertEqual(["before.md"], self.renamed_from("R098", "before.md", "after.md"))

    def test_a_copy_leaves_its_source_in_place_and_reports_no_rename(self) -> None:
        self.assertEqual([], self.renamed_from("C75", "source.rs", "copy.rs"))

    def test_a_rename_beside_a_deletion_keeps_the_two_apart(self) -> None:
        # The regression in one record set: a parser that read the rename's
        # two paths as two records would emit `before.rs` as a changed path
        # that does not exist, and shift `D` onto the wrong name.
        self.assertEqual(
            (["after.rs", "gone.rs", "edited.rs"], ["gone.rs"]),
            self.parse("R100", "before.rs", "after.rs", "D", "gone.rs", "M", "edited.rs"),
        )

    def test_a_path_containing_a_newline_survives(self) -> None:
        self.assertEqual((["odd\nname.rs"], ["odd\nname.rs"]), self.parse("D", "odd\nname.rs"))

    def test_an_empty_diff_yields_empty_lists(self) -> None:
        self.assertEqual(([], []), self.parse())

    def test_a_status_without_a_path_is_an_error(self) -> None:
        with self.assertRaisesRegex(ValueError, "truncated"):
            diff_scope.parse_name_status(self.stream("M"))

    def test_a_rename_without_a_destination_is_an_error(self) -> None:
        with self.assertRaisesRegex(ValueError, "no destination"):
            diff_scope.parse_name_status(self.stream("R100", "before.rs"))

    def test_the_argument_tail_names_every_deletion_before_the_separator(self) -> None:
        tail = diff_scope.arguments([b"after.rs", b"gone.rs"], [b"gone.rs"])
        self.assertEqual(
            ["--deleted", "gone.rs", "--", "after.rs", "gone.rs"],
            [part.decode() for part in tail.split(b"\0")[:-1]],
        )

    def test_the_argument_tail_names_every_rename_source_before_the_separator(self) -> None:
        tail = diff_scope.arguments([b"after.rs"], [], [b"before.rs"])
        self.assertEqual(
            ["--renamed-from", "before.rs", "--", "after.rs"],
            [part.decode() for part in tail.split(b"\0")[:-1]],
        )

    def test_an_empty_change_set_still_emits_the_separator(self) -> None:
        # `xargs -0` on a BSD host runs nothing at all for empty input, which
        # is why the boundaries no longer need a branch for "no changes".
        self.assertEqual(b"--\0", diff_scope.arguments([], []))

    def test_the_tool_parses_a_real_git_diff_and_appends_untracked_paths(self) -> None:
        require_tools("git", enforced_by=GIT_ENFORCED_BY)
        with tempfile.TemporaryDirectory(prefix="diff-scope-") as temporary:
            root = Path(temporary)
            commit = [
                "git", "-c", "user.name=t", "-c", "user.email=t@example.invalid",
                "-c", "commit.gpgsign=false",
            ]

            def git(*args: str) -> None:
                subprocess.run(
                    commit + list(args), cwd=root, check=True, capture_output=True
                )

            (root / "kept.rs").write_text("a\n", encoding="utf-8")
            (root / "gone.rs").write_text("b\n", encoding="utf-8")
            (root / "before.rs").write_text("c" * 200 + "\n", encoding="utf-8")
            git("init", "-q", "-b", "main")
            git("add", "-A")
            git("commit", "-q", "-m", "base")
            (root / "kept.rs").write_text("a2\n", encoding="utf-8")
            git("rm", "-q", "gone.rs")
            git("mv", "before.rs", "after.rs")
            git("add", "-A")
            git("commit", "-q", "-m", "head")

            diff = subprocess.run(
                ["git", "diff", "--name-status", "-z", "HEAD~1", "HEAD"],
                cwd=root, check=True, capture_output=True,
            ).stdout
            parsed = subprocess.run(
                [sys.executable, str(ROOT / "scripts" / "ci" / "diff_scope.py"), "new.rs"],
                input=diff, check=True, capture_output=True,
            ).stdout
            tail = [part.decode() for part in parsed.split(b"\0")[:-1]]

        self.assertEqual(
            ["--deleted", "gone.rs", "--renamed-from", "before.rs", "--"], tail[:5]
        )
        self.assertEqual({"after.rs", "gone.rs", "kept.rs", "new.rs"}, set(tail[5:]))


if __name__ == "__main__":
    unittest.main()
