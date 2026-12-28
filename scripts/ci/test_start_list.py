#!/usr/bin/env python3
"""Tests for `start-list.sh` and `store-list.sh`, the two ends of a commit's
stored list of tests: what a CI run starts of it, and how one is stored by
hand.

Both scripts run for real against a stub planner and a stub evidence client.
`test_ci_local.py`'s `WorkflowScopeStepTests` covers `start-list.sh` inside the
scope job with the real planner.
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
ENFORCED_BY = "the repo-deps companion suites, whose runner provides Bash, Git, and jq"
HEAD = "a" * 40
BASE = "b" * 40
CREDENTIALS = ("GH_TOKEN", "GITHUB_TOKEN", "EVIDENCE_R2_READ_ENDPOINT", "EVIDENCE_R2_READ_BUCKET",
               "EVIDENCE_R2_READ_ACCESS_KEY_ID", "EVIDENCE_R2_READ_SECRET_ACCESS_KEY")

#: Logs its arguments and the credentials it can see, then answers from
#: `answers.json`: `{command: {"exit", "stderr", "stdout", "files": {option: text}}}`.
STUB = '''
import json, os, sys
from pathlib import Path
role, args = Path(sys.argv[0]).stem, sys.argv[1:]
home = Path(__file__).parent
words = 2 if args[0] in ("plan", "open-work", "calc", "exec") else 1
command = f"{role} {' '.join(args[:words])}"
seen = [name for name in %r if name in os.environ]
with open(home / "calls.jsonl", "a", encoding="utf-8") as log:
    log.write(json.dumps({"command": command, "args": args, "credentials": seen}) + "\\n")
answer = json.loads((home / "answers.json").read_text(encoding="utf-8")).get(command, {})
for option, text in answer.get("files", {}).items():
    if option in args:
        Path(args[args.index(option) + 1]).write_text(text, encoding="utf-8")
sys.stdout.write(answer.get("stdout", ""))
sys.stderr.write(answer.get("stderr", ""))
sys.exit(answer.get("exit", 0))
''' % (CREDENTIALS,)


def plan(name: str, generation: int = 15) -> str:
    return json.dumps({"schema_version": generation, "base": BASE, "head": HEAD, "name": name})


class ScriptTests(unittest.TestCase):
    def setUp(self) -> None:
        require_tools("bash", "git", "jq", enforced_by=ENFORCED_BY)
        temporary = tempfile.TemporaryDirectory(prefix="start list ")
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name).resolve()
        self.stubs = self.root / "stubs"
        self.stubs.mkdir()
        self.work = self.root / "work"
        self.work.mkdir()

    def stub(self, name: str) -> str:
        (self.stubs / f"{name}.py").write_text(STUB, encoding="utf-8")
        launcher = self.stubs / name
        launcher.write_text(f'#!/usr/bin/env bash\nexec "{sys.executable}" "$0.py" "$@"\n', encoding="utf-8")
        launcher.chmod(0o755)
        return str(launcher)

    def calls(self) -> list[dict]:
        log = self.stubs / "calls.jsonl"
        return [json.loads(line) for line in log.read_text(encoding="utf-8").splitlines()] if log.is_file() else []

    def called(self, command: str) -> list[dict]:
        return [call for call in self.calls() if call["command"] == command]


class StartListTests(ScriptTests):
    def setUp(self) -> None:
        super().setUp()
        self.env = {**os.environ, **{name: "secret" for name in CREDENTIALS},
                    "BISCUIT_CI_PLANNER": self.stub("planner"), "BISCUIT_EVIDENCE_CLIENT": self.stub("client")}

    #: A pull request whose list is stored and one of whose entries is closed.
    PULL_REQUEST = {
        "client plan fetch": {"files": {"--out": plan("stored")}},
        "planner start": {"files": {"--plan-out": plan("started")}, "stdout": '{"scope":"started"}'},
        "client verify": {"files": {"--advisory": "{}"}, "stdout": '{"accepted":[]}'},
        "planner apply": {"files": {"--plan-out": plan("applied")}, "stdout": '{"scope":"applied"}'},
    }

    def start(self, *args: str, answers: dict) -> subprocess.CompletedProcess[str]:
        (self.stubs / "answers.json").write_text(json.dumps(answers), encoding="utf-8")
        return subprocess.run(["bash", str(HERE / "start-list.sh"), *args], cwd=self.work, env=self.env,
                              capture_output=True, text=True, check=False)

    def pull_request(self, *args: str, **changes: dict) -> subprocess.CompletedProcess[str]:
        answers = {**self.PULL_REQUEST, **{name.replace("__", " ").replace("_", " "): value for name, value in changes.items()}}
        return self.start("pull_request", "--head", HEAD, "--pull-request", "7", *args, answers=answers)

    def read(self, name: str) -> dict:
        return json.loads((self.work / name).read_text(encoding="utf-8"))

    def assert_started(self, name: str, *, failure: str, advisory: str) -> None:
        self.assertEqual(name, self.read("resolved-plan.json")["name"])
        self.assertEqual({"scope": name}, self.read("scope.json"))
        self.assertEqual({"source": f"the stored list of {HEAD[:9]}", "evidence_failure": failure,
                          "advisory_unavailable": advisory}, self.read("start-report.json"))

    def assert_refused(self, run: subprocess.CompletedProcess[str], *expected: str) -> None:
        self.assertEqual(1, run.returncode, run.stderr)
        (annotation,) = [line for line in run.stderr.splitlines() if line.startswith("::error title=Tests to start::")]
        for text in expected:
            self.assertIn(text, annotation)
        for name in ("resolved-plan.json", "scope.json", "start-report.json"):
            self.assertFalse((self.work / name).exists(), name)

    def test_stored_results_leave_out_what_they_close(self) -> None:
        run = self.pull_request()
        self.assertEqual(0, run.returncode, run.stderr)
        self.assert_started("applied", failure="", advisory="")
        (verify,) = self.called("client verify")
        for option, value in (("--base", BASE), ("--head", HEAD), ("--pull-request", "7")):
            self.assertEqual(value, verify["args"][verify["args"].index(option) + 1])
        (overlay,) = self.called("planner apply")
        self.assertEqual("prs/7", overlay["args"][overlay["args"].index("--scope") + 1])

    def test_the_planner_sees_no_credential_and_the_client_does(self) -> None:
        self.pull_request()
        self.assertEqual({"planner": [], "client": list(CREDENTIALS)},
                         {call["command"].split()[0]: call["credentials"] for call in self.calls()})

    def test_a_missing_list_starts_nothing_and_repeats_the_client_on_one_line(self) -> None:
        run = self.pull_request(client__plan_fetch={"exit": 7, "stderr": "missing: 100% absent\nrun `just store-list`\n"})
        self.assert_refused(run, "there is no list of tests to start", "100%25 absent run `just store-list`")
        self.assertEqual(["client plan fetch"], [call["command"] for call in self.calls()])

    def test_a_list_the_planner_refuses_starts_nothing(self) -> None:
        self.assert_refused(self.pull_request(planner__start={"exit": 1, "stderr": "bad list"}), "bad list")

    def test_a_failed_check_of_the_results_starts_every_entry(self) -> None:
        cases = {
            "verifier": ({"client__verify": {"exit": 9}}, "verifier failed (exit 9)", "verifier-failed"),
            # The overlay wrote before it died; its file must not be used.
            "overlay": ({"planner__apply": {"exit": 7, "files": {"--plan-out": "corrupt"}}},
                        "overlay failed (exit 7)", ""),
        }
        for case, (changes, failure, advisory) in cases.items():
            with self.subTest(case):
                run = self.pull_request(**changes)
                self.assertEqual(0, run.returncode, run.stderr)
                self.assert_started("started", failure=failure, advisory=advisory)
                self.assertIn(f"::warning title=CI scope::stored results: {failure}", run.stderr)
                self.assertFalse((self.work / "applied-plan.json").exists())

    def test_refused_credit_reads_no_result(self) -> None:
        run = self.pull_request("--credit", "false")
        self.assertEqual(0, run.returncode, run.stderr)
        self.assert_started("started", failure="evidence credit refused", advisory="credit-refused")
        self.assertEqual([], self.called("client verify"))

    def test_an_older_list_has_no_advisory(self) -> None:
        run = self.pull_request(planner__start={"files": {"--plan-out": plan("started", 14)}, "stdout": "{}"})
        self.assertEqual(0, run.returncode, run.stderr)
        self.assertEqual("plan-generation-14", self.read("start-report.json")["advisory_unavailable"])
        self.assertNotIn("--advisory", self.called("client verify")[0]["args"])

    def test_every_environment_is_started_only_when_asked(self) -> None:
        for args in ((), ("--all-environments",)):
            with self.subTest(args):
                self.pull_request(*args)
                self.assertEqual(bool(args), "--all-environments" in self.called("planner start")[-1]["args"])

    def push(self, lists: list[dict], **changes: dict) -> subprocess.CompletedProcess[str]:
        return self.start("push", "--head", HEAD, answers={
            "client open-work read": {"files": {"--out": json.dumps({"lists": lists})}},
            "planner start": self.PULL_REQUEST["planner start"],
            **{name.replace("__", " ").replace("_", " "): value for name, value in changes.items()}})

    def test_a_push_names_the_lists_it_starts_from(self) -> None:
        cases = {
            "none": ([], "no list: main owes nothing"),
            "two": ([{"commit": "c" * 40, "pull_request": 9}, {"commit": "d" * 40, "pull_request": None}],
                    f"#9, {'d' * 9}"),
        }
        for case, (lists, named) in cases.items():
            with self.subTest(case):
                run = self.push(lists)
                self.assertEqual(0, run.returncode, run.stderr)
                self.assertEqual({"source": f"the open entries of {named}", "evidence_failure": "",
                                  "advisory_unavailable": "open-work"}, self.read("start-report.json"))
        self.assertEqual([], self.called("client verify"), "what is closed is decided while the open work is read")

    def test_a_push_whose_open_work_cannot_be_read_or_started_starts_nothing(self) -> None:
        run = self.start("push", "--head", HEAD,
                         answers={"client open-work read": {"exit": 7, "stderr": "missing: list of #9"}})
        self.assert_refused(run, "what main still owes", "list of #9")
        self.assertEqual([], self.called("planner start"))
        self.assert_refused(self.push([], planner__start={"exit": 1, "stderr": "stale"}), "stale")

    def test_an_earlier_runs_files_are_never_left_as_this_ones(self) -> None:
        self.pull_request()
        self.assert_refused(self.pull_request(client__plan_fetch={"exit": 7, "stderr": "missing"}), "missing")
        self.assertFalse((self.work / "evidence-advisory.json").exists())

    def test_a_wrong_call_reads_nothing(self) -> None:
        for args in ((), ("merge_group", "--head", HEAD), ("push",), ("push", "--head", "main"), ("push", "--head"),
                     ("pull_request", "--head", HEAD), ("pull_request", "--head", HEAD, "--pull-request", "x"),
                     ("push", "--head", HEAD, "--unknown", "x")):
            with self.subTest(args):
                run = self.start(*args, answers={})
                self.assertEqual(2, run.returncode, run.stderr)
                self.assertTrue(run.stderr.startswith("start-list.sh: "), run.stderr)
        self.env["BISCUIT_CI_PLANNER"] = str(self.root / "absent")
        self.assertEqual(2, self.start("push", "--head", HEAD, answers={}).returncode)
        self.assertEqual([], self.calls())


class StoreListTests(ScriptTests):
    def setUp(self) -> None:
        super().setUp()
        # The script calls the tools of the checkout that holds it.
        scripts = self.root / "tools" / "scripts" / "ci"
        scripts.mkdir(parents=True)
        for name in ("store-list.sh", "diff_scope.py"):
            (scripts / name).write_bytes((HERE / name).read_bytes())
        planner = self.stub("planner")
        client = self.stub("client")
        (scripts / "ci-planner.sh").write_text(f'exec "{planner}" "$@"\n', encoding="utf-8")
        (scripts / "evidence_client.py").write_text(
            f"import subprocess, sys\nsys.exit(subprocess.run(['bash', {client!r}, *sys.argv[1:]]).returncode)\n",
            encoding="utf-8")
        self.script = scripts / "store-list.sh"
        (self.stubs / "answers.json").write_text(json.dumps({
            "planner calc select": {"files": {"--plan-out": '{"cells":[{"package":"one"},{"package":"one"}]}'}},
        }), encoding="utf-8")
        self.git("init", "-q", "-b", "main")
        self.base = self.commit("kept.txt", "1")
        self.git("checkout", "-q", "-b", "topic")
        self.head = self.commit("a name.txt", "2")

    def git(self, *args: str) -> str:
        env = {key: value for key, value in os.environ.items() if not key.startswith("GIT_")}
        return subprocess.run(
            ["git", "-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false", *args],
            cwd=self.work, env=env, check=True, capture_output=True, text=True).stdout.strip()

    def commit(self, name: str, text: str) -> str:
        (self.work / name).write_text(text, encoding="utf-8")
        self.git("add", "-A")
        self.git("commit", "-q", "-m", name)
        return self.git("rev-parse", "HEAD")

    def store(self, *args: str) -> subprocess.CompletedProcess[str]:
        env = {key: value for key, value in os.environ.items() if not key.startswith("GIT_")}
        return subprocess.run(["bash", str(self.script), "--repo", str(self.work), *args], env=env,
                              capture_output=True, text=True, check=False)

    def test_a_clean_commit_is_planned_for_every_system_and_stored(self) -> None:
        run = self.store("--base", "main")
        self.assertEqual(0, run.returncode, run.stderr)
        self.assertIn("1 package(s)", run.stdout)
        select, publish = self.calls()
        args = select["args"]
        for option, value in (("--base", self.base), ("--head", self.head), ("--event", "pull_request"),
                              ("--plan-generation", "15")):
            self.assertEqual(value, args[args.index(option) + 1])
        self.assertIn("--all-environments", args)
        self.assertEqual(["a name.txt"], args[args.index("--") + 1:])
        self.assertEqual(["exec", "--", "plan", "publish", args[args.index("--plan-out") + 1]], publish["args"])

    def test_a_failed_selection_stores_nothing(self) -> None:
        (self.stubs / "answers.json").write_text('{"planner calc select": {"exit": 3}}', encoding="utf-8")
        self.assertNotEqual(0, self.store("--base", "main").returncode)
        self.assertEqual(["planner calc select"], [call["command"] for call in self.calls()])

    def test_what_has_no_list_of_its_own_is_refused(self) -> None:
        cases = {"unknown base": (("--base", "absent"), "no common commit"),
                 "already on the base": (("--base", "topic"), "already holds"),
                 "no value": (("--base",), "usage: ")}
        for case, (args, expected) in cases.items():
            with self.subTest(case):
                run = self.store(*args)
                self.assertNotEqual(0, run.returncode)
                self.assertIn(expected, run.stderr)
        (self.work / "untracked.txt").write_text("", encoding="utf-8")
        run = self.store("--base", "main")
        self.assertEqual(1, run.returncode)
        self.assertIn("has uncommitted work", run.stderr)
        self.assertEqual([], self.calls())


if __name__ == "__main__":
    unittest.main(verbosity=2)
