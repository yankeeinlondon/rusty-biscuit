"""Time actual L1 identity requests with the existing ci-planner notes helper."""
import json
import os
from pathlib import Path
import subprocess
import sys
from time import perf_counter

ROOT = Path(__file__).resolve().parents[4]
PLANNER = os.environ.get("CI_PLANNER", ROOT / "target/release/ci-planner")
HEAD = "1c537b5e7f1a734e3512ce8abbf735319b2ed371"
commits = sys.argv[1:] or [HEAD]
plan = json.loads(subprocess.check_output(
    [PLANNER, "select", "--all", "--resolved-plan", "--event", "pull_request",
     "--head", HEAD], cwd=ROOT))
paths = {p["package"]: p["input_paths"] for p in plan["packages"] if p.get("input_paths")}
packages = sorted({cell["package"] for cell in plan["cells"]
                   if cell["gate"] == "L1" and cell["execution"] == "execute"
                   and cell["package"] in paths})
assert packages
print(f"{len(packages)} L1 packages, {len(commits)} revisions", flush=True)
with subprocess.Popen([PLANNER, "notes-helper", "--repo", str(ROOT)], cwd=ROOT,
                      stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as helper:
    results = {}
    for turn in range(2):
        for commit in commits:
            start = perf_counter()
            for index, package in enumerate(packages):
                request = dict(commit=commit, package=package, gate="L1", paths=paths[package],
                               additions=None, exclusions=None, plan_digest=None)
                helper.stdin.write(json.dumps(request) + "\n")
                helper.stdin.flush()
                reply = json.loads(helper.stdout.readline())
                assert "identity" in reply, reply
                assert results.setdefault((commit, package), reply) == reply
                if index == 0:
                    first = perf_counter() - start
            print(f"{turn+1} {commit[:10]} first={first:.3f}s total={perf_counter()-start:.3f}s", flush=True)
    helper.stdin.close()
    assert helper.wait() == 0
