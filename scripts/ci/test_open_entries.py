#!/usr/bin/env python3
"""Tests for `open-entries.sh`, which runs what `main` owes on this machine.

The script runs for real, in a clone of a bare `origin`, with stubs for the
evidence client, the planner, `cargo`, and `gh`. What `ci-push --open-entries`
does with the plan is tested in `scripts/ci-push/tests/open_entries.rs`.
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from tool_guard import require_tools

HERE = Path(__file__).resolve().parent
ENFORCED_BY = "the repo-deps companion suites, whose runner provides Bash and Git"
#: Bash looks up a path that has only backslashes on PATH.
PYTHON = Path(sys.executable).as_posix()

#: Logs its call, then answers from `answers.json`:
#: `{command: {"exit", "stdout", "stderr", "files": {option: text}}}`.
STUB = '''
import json, os, sys
from pathlib import Path
role, args = sys.argv[1], sys.argv[2:]
home = Path(__file__).parent
command = {"client": lambda: "client " + ("open-work" if args[0] == "exec" else args[0]),
           "planner": lambda: "planner " + " ".join(args[:2])}.get(role, lambda: role)()
with open(home / "calls.jsonl", "a", encoding="utf-8") as log:
    log.write(json.dumps({"command": command, "args": args, "cwd": os.getcwd(),
                          "token": os.environ.get("GITHUB_TOKEN")}) + "\\n")
answer = json.loads((home / "answers.json").read_text(encoding="utf-8")).get(command, {})
for option, text in answer.get("files", {}).items():
    Path(args[args.index(option) + 1]).write_text(text, encoding="utf-8")
if command == "cargo" and "--open-entries" in args:
    plan = Path(args[args.index("--open-entries") + 1])
    (home / "plan-seen.json").write_text(plan.read_text(encoding="utf-8"), encoding="utf-8")
if role == "gh":  # not a Python program: it never writes CRLF
    sys.stdout.reconfigure(newline="\\n")
sys.stdout.write(answer.get("stdout", ""))
sys.stderr.write(answer.get("stderr", ""))
sys.exit(answer.get("exit", 0))
'''

ANSWERS = {
    "client authority": {"stdout": "r2\n"},
    "client open-work": {"files": {"--out": '{"open":[]}'}},
    "planner calc start": {"files": {"--plan-out": '{"plan":"open"}'}},
    "gh": {"stdout": "from-gh\n"},
}
ORDER = ["client authority", "client open-work", "planner calc start", "cargo"]


class OpenEntriesTests(unittest.TestCase):
    def setUp(self) -> None:
        require_tools("bash", "git", enforced_by=ENFORCED_BY)
        temporary = tempfile.TemporaryDirectory(prefix="open entries ")
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name).resolve()
        self.stubs = self.root / "stubs"
        self.stubs.mkdir()
        (self.stubs / "stub.py").write_text(STUB, encoding="utf-8")
        # The script calls the tools of the checkout that holds it.
        scripts = self.root / "tools" / "scripts" / "ci"
        scripts.mkdir(parents=True)
        self.script = scripts / "open-entries.sh"
        self.script.write_bytes((HERE / "open-entries.sh").read_bytes())
        stub = self.stubs / "stub.py"
        (scripts / "ci-planner.sh").write_text(f'exec "{PYTHON}" "{stub.as_posix()}" planner "$@"\n', encoding="utf-8", newline="\n")
        (scripts / "evidence_client.py").write_text(
            f"import subprocess, sys\nsys.exit(subprocess.run([sys.executable, {str(stub)!r}, 'client', *sys.argv[1:]]).returncode)\n",
            encoding="utf-8")
        self.bin = self.root / "bin"
        self.bin.mkdir()
        for name in ("cargo", "gh"):
            launcher = self.bin / name
            launcher.write_text(f'#!/usr/bin/env bash\nexec "{PYTHON}" "{stub.as_posix()}" {name} "$@"\n', encoding="utf-8", newline="\n")
            launcher.chmod(0o755)
        self.env = {key: value for key, value in os.environ.items()
                    if not key.startswith("GIT_") and key not in ("GH_TOKEN", "GITHUB_TOKEN")}
        self.env["PATH"] = f"{self.bin}{os.pathsep}{self.env['PATH']}"
        self.origin = self.root / "origin.git"
        self.work = self.root / "work"
        self.git("init", "-q", "--bare", "-b", "main", str(self.origin), cwd=self.root)
        self.git("init", "-q", "-b", "main", str(self.work), cwd=self.root)
        self.git("remote", "add", "origin", str(self.origin))
        self.first = self.commit("first")
        self.head = self.commit("second")
        self.git("push", "-q", "origin", "main", f"{self.first}:refs/pull/7/head")

    def git(self, *args: str, cwd: Path | None = None) -> str:
        return subprocess.run(
            ["git", "-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false",
             "-c", "core.hooksPath=/dev/null", *args],
            cwd=cwd or self.work, env=self.env, check=True, capture_output=True, text=True).stdout.strip()

    def commit(self, name: str) -> str:
        self.git("commit", "-q", "--allow-empty", "-m", name)
        return self.git("rev-parse", "HEAD")

    def run_script(self, *args: str, **changes: dict) -> subprocess.CompletedProcess[str]:
        answers = {**ANSWERS, **{name.replace("__", " ").replace("open_work", "open-work"): value
                                 for name, value in changes.items()}}
        (self.stubs / "answers.json").write_text(json.dumps(answers), encoding="utf-8")
        return subprocess.run(["bash", str(self.script), "--repo", str(self.work), *args], env=self.env,
                              cwd=self.root, capture_output=True, text=True, check=False)

    def calls(self) -> list[dict]:
        log = self.stubs / "calls.jsonl"
        return [json.loads(line) for line in log.read_text(encoding="utf-8").splitlines()] if log.is_file() else []

    def commands(self) -> list[str]:
        return [call["command"] for call in self.calls()]

    def assert_refused(self, run: subprocess.CompletedProcess[str], expected: str, commands: list[str]) -> None:
        self.assertEqual(1, run.returncode, run.stderr)
        self.assertIn(f"open-entries: {expected}", run.stderr)
        self.assertEqual(commands, self.commands())

    def test_the_open_entries_are_read_planned_and_run_in_order(self) -> None:
        self.env["GITHUB_TOKEN"] = "mine"
        run = self.run_script()
        self.assertEqual(0, run.returncode, run.stderr)
        self.assertEqual(ORDER, self.commands())
        _, read, start, push = self.calls()
        self.assertEqual("mine", read["token"])
        for option, value in (("--head", self.head), ("--event", "push")):
            self.assertEqual(value, read["args"][read["args"].index(option) + 1])
        self.assertEqual(read["args"][read["args"].index("--out") + 1], start["args"][start["args"].index("--open-work") + 1])
        self.assertEqual("ci-push", push["args"][push["args"].index("--bin") + 1])
        self.assertNotIn("--preview", push["args"])
        self.assertEqual(self.work, Path(push["cwd"]).resolve())
        self.assertEqual('{"plan":"open"}', (self.stubs / "plan-seen.json").read_text(encoding="utf-8"))
        self.assertFalse(Path(start["args"][start["args"].index("--plan-out") + 1]).exists(), "the working files are removed")
        self.assertEqual(self.first, self.git("rev-parse", "refs/remotes/origin/pull/7"), "pull-request heads are fetched")
        self.assertNotIn("behind", run.stderr)

    def test_a_plan_is_only_previewed(self) -> None:
        run = self.run_script("--plan")
        self.assertEqual(0, run.returncode, run.stderr)
        self.assertEqual("--preview", self.calls()[-1]["args"][-1])

    def test_the_exit_code_of_the_run_is_kept(self) -> None:
        self.assertEqual(5, self.run_script(cargo={"exit": 5}).returncode)

    def test_the_token_comes_from_gh_when_none_is_set(self) -> None:
        self.assertEqual(0, self.run_script().returncode)
        self.assertEqual(["client authority", "gh", *ORDER[1:]], self.commands())
        self.assertEqual("from-gh", self.calls()[2]["token"])

    def test_no_token_reads_nothing(self) -> None:
        self.assert_refused(self.run_script(gh={"exit": 1}), "reading main's merged pull requests needs a GitHub token",
                            ["client authority", "gh"])

    def test_an_older_commit_of_main_runs_and_says_what_it_leaves_out(self) -> None:
        self.git("checkout", "-q", "--detach", self.first)
        run = self.run_script()
        self.assertEqual(0, run.returncode, run.stderr)
        self.assertIn(f"{self.first[:9]} is 1 commit(s) behind origin/main", run.stderr)

    def test_a_commit_that_is_not_on_main_runs_nothing(self) -> None:
        head = self.commit("local only")
        self.assert_refused(self.run_script(), f"{head[:9]} is not on origin/main", ["client authority"])

    def test_uncommitted_work_runs_nothing(self) -> None:
        (self.work / "untracked.txt").write_text("", encoding="utf-8")
        self.assert_refused(self.run_script(), f"{self.git('rev-parse', '--show-toplevel')} has uncommitted work", [])

    def test_only_the_bucket_can_take_the_results(self) -> None:
        for authority in ("notes", "paused"):
            with self.subTest(authority):
                (self.stubs / "calls.jsonl").unlink(missing_ok=True)
                run = self.run_script(client__authority={"stdout": f"{authority}\n"})
                self.assert_refused(run, "main's results are not kept in Cloudflare R2 now", ["client authority"])
                self.assertIn(f"'{authority}'", run.stderr)

    def test_a_failed_step_runs_nothing_after_it(self) -> None:
        self.env["GITHUB_TOKEN"] = "mine"
        cases = {"fetch": ({}, "origin's main and pull requests could not be fetched", 1),
                 "read": ({"client__open_work": {"exit": 7}}, "what main still owes", 2),
                 "plan": ({"planner__calc__start": {"exit": 1}}, "main's open entries", 3)}
        for case, (changes, expected, reached) in cases.items():
            with self.subTest(case):
                (self.stubs / "calls.jsonl").unlink(missing_ok=True)
                self.git("remote", "set-url", "origin", str(self.root / "absent" if case == "fetch" else self.origin))
                self.assert_refused(self.run_script(**changes), expected, ORDER[:reached])

    def test_a_wrong_call_does_nothing(self) -> None:
        for args in (("--package", "x"), ("--repo",), ("--os", "all")):
            with self.subTest(args):
                run = self.run_script(*args)
                self.assertEqual(2, run.returncode)
                self.assertIn("usage: open-entries.sh", run.stderr)
        self.assertEqual([], self.calls())


if __name__ == "__main__":
    unittest.main(verbosity=2)
