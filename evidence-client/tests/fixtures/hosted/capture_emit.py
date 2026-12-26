"""Freezes `hosted_observations.py emit` envelopes for the `hosted` tests.

Run from anywhere: `python3 -I evidence-client/tests/fixtures/hosted/capture_emit.py`.
It rewrites `emit/pass` and `emit/fail` beside this file.
"""

import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[3]
sys.path.insert(0, str(REPO / "scripts" / "ci"))
import hosted_observations as h  # noqa: E402
import local_evidence as le  # noqa: E402

root = HERE / "emit"
plan = json.load(open(HERE.parent / "release-plan" / "plan.json"))
for package in plan["packages"]:
    package["input_paths"] = []
HEAD = plan["head"]
le.revision = lambda ref: HEAD
XML_PASS = '<?xml version="1.0" encoding="UTF-8"?>\n<testsuites name="nextest-run" tests="3" failures="0" errors="0"><testsuite name="alpha-core" tests="3" disabled="0" errors="0" failures="0" skipped="1"><testcase name="one" classname="alpha-core::l1"/><testcase name="two" classname="alpha-core::l1"/><testcase name="three" classname="alpha-core::l1"><skipped/></testcase></testsuite></testsuites>\n'
XML_FAIL = '<?xml version="1.0" encoding="UTF-8"?>\n<testsuites name="nextest-run" tests="2" failures="1" errors="0"><testsuite name="alpha-core" tests="2" disabled="0" errors="0" failures="1" skipped="0"><testcase name="one" classname="alpha-core::l1"/><testcase name="two" classname="alpha-core::l1"><failure message="boom"/></testcase></testsuite></testsuites>\n'
for case, xml, outcome, code in [("pass", XML_PASS, "success", 0), ("fail", XML_FAIL, "failure", 100)]:
    d = root / case
    stage = d / "stage"
    (stage / "L1").mkdir(parents=True, exist_ok=True)
    (d / "plan.json").write_text(json.dumps(plan, indent=1) + "\n")
    (stage / "L1" / "alpha-core.xml").write_text(xml)
    (stage / "manifest.jsonl").write_text(json.dumps({"tier": "L1", "package": "alpha-core", "xml": "L1/alpha-core.xml", "exit_code": code, "environment": "ubuntu-latest", "duration_s": 12.5, "report_present": True}) + "\n")
    (stage / "expected-L1.json").write_text(json.dumps({"schema_version": 2, "target": "x86_64-unknown-linux-gnu", "nextest_version": "0.9.100", "packages": {}}, indent=2) + "\n")
    completion = None
    if case == "pass":
        record = {"schema_version": 1, "package": "alpha-core", "environment": "ubuntu-latest", "gate": "L1", "complete": True, "head": HEAD, "run": "777", "attempt": 2, "reports": ["L1/alpha-core.xml"], "nextest_version": "0.9.100"}
        completion = d / "completion.json"
        completion.write_text(json.dumps(record, indent=2) + "\n")
    env = h.build_observation(plan, "alpha-core/ubuntu-latest/L1", stage, completion, outcome,
        h.RunContext(run_id="777", attempt=2, workflow=h.workflow_path("yankeeinlondon/rusty-biscuit/.github/workflows/ci.yml@refs/pull/9/merge"), host_os="Linux", host_kernel="Linux 6.8.0-1017-azure"))
    h.write_atomic(d / "envelope.json", env)
    print(case, env["observation"]["observation_id"])
