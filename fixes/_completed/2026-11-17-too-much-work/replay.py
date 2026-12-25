#!/usr/bin/env python3
"""Phase 3 replay of the saved change inventory and its counterexamples.

Runs each scenario through the local route (`ci-planner select`, as
`just ci-local` does) and the hosted scope job's lookup-free route
(`ci-planner context` -> `resolve` with no candidates -> `project`), with no
evidence overlay, and writes `replay-selection.json` beside this file.

usage: python3 -I fixes/2026-11-17-too-much-work/replay.py PLANNER
"""

import json
import pathlib
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parent.parent
INVENTORY = json.loads((HERE / "change-inventory.json").read_text())
BASELINE = json.loads((HERE / "baseline-selection.json").read_text())

SCENARIOS = {
    "pr": INVENTORY["changed"],
    "justfile_only": ["justfile"],
    "sweep_only": ["scripts/sweep.sh"],
    "fixture_only": ["scripts/sweep-tests.sh"],
    "ordinary_rust": ["scripts/lib.rs"],
    "ci_implementation": ["scripts/ci/schema.py", ".github/workflows/_package-ci.yml"],
    "mixed": ["scripts/sweep.sh", "scripts/lib.rs", "justfile"],
}
EVENTS = ["pull_request", "push"]


def run(planner, *args):
    done = subprocess.run([planner, *args], cwd=REPO, capture_output=True, text=True)
    if done.returncode != 0:
        raise SystemExit(f"{' '.join(args[:1])} failed: {done.stderr.strip()}")
    return done.stdout


def units(test_filter):
    return [] if not test_filter else [u.strip() for u in test_filter.split(" | ")]


def summarize(plan):
    cells = []
    for c in plan["cells"]:
        if c["execution"] not in ("execute", "reuse") and c.get("state") == "skipped":
            continue
        cells.append({
            "key": f'{c["package"]}/{c["environment"]}/{c["gate"]}',
            "execution": c["execution"],
            "companions_only": c.get("companions_only", False),
            "target_kinds": c.get("target_kinds", []),
            "filter_units": units(c.get("test_filter")),
            "companions": [
                {
                    "name": m["name"],
                    "recipe": m["recipe"],
                    "cases": (m.get("maintenance") or {}).get("cases"),
                }
                for m in c.get("companions", [])
            ],
            "cargo_gap": bool(c.get("cargo_gap")),
            "reusable": c.get("reusable"),
        })
    builds = [
        {
            "build": f'{b["package"]}@{b["producer"]}',
            "consumers": [f'{x["environment"]}/{x["gate"]}' for x in b["consumers"]],
        }
        for b in plan.get("builds", [])
    ]
    return {
        "schema_version": plan["schema_version"],
        "scheduled_environments": [e["name"] for e in plan["environments"]],
        "deferred_environments": plan.get("deferred_environments", []),
        "executing_cells": sum(1 for c in cells if c["execution"] == "execute"),
        "cells": cells,
        "builds": builds,
    }


def plan_for(planner, event, paths, tmp):
    base, head = INVENTORY["base"], INVENTORY["head"]
    request = ["--repo", ".", "--resolved-plan", "--base", base, "--head", head, "--event", event]
    local = tmp / "local.json"
    run(planner, "select", *request, "--plan-out", str(local), "--", *paths)
    # The scope job's context options; a fixed repository id is enough
    # because nothing is looked up or published.
    context_args = ["--repository-id", "1", "--integration-ref", "refs/heads/main"]
    context = tmp / "context.json"
    run(planner, "context", *context_args, "--context-out", str(context), *request, "--", *paths)
    hosted = tmp / "hosted.json"
    run(planner, "resolve", *context_args, "--context", str(context), "--plan-out", str(hosted),
        "--claim-out", str(tmp / "claim.json"), "--status-out", str(tmp / "status.json"),
        *request, "--", *paths)
    rows = json.loads(run(planner, "project", "--plan", str(hosted)))
    local_plan, hosted_plan = json.loads(local.read_text()), json.loads(hosted.read_text())
    status = json.loads((tmp / "status.json").read_text())
    return local_plan, hosted_plan, rows, status


def main():
    planner = sys.argv[1]
    out = {
        "kind": "phase3_replay",
        "planner": run(planner, "--version").strip(),
        "inventory": "change-inventory.json",
        "evidence_overlay": False,
        "shared_lookup": False,
        "scenarios": {},
    }
    for name, paths in SCENARIOS.items():
        out["scenarios"][name] = {"changed": paths, "events": {}}
        for event in EVENTS:
            with tempfile.TemporaryDirectory() as raw:
                local, hosted, rows, status = plan_for(planner, event, paths, pathlib.Path(raw))
            # The resolved plans differ only in fields a calculated
            # resolution adds; compare the selection itself.
            same = summarize(local) == summarize(hosted) and local["rows"] == hosted["rows"]
            dispatch = sorted(
                f'{kind}:{r["package"]}/{r["environment"]}/{r["gate"]}@{r["runner"]}'
                for area in rows["area_rows"].values()
                for kind in ("test", "check", "lint", "wsl")
                for r in area[kind]
            )
            out["scenarios"][name]["events"][event] = {
                "local_equals_hosted": same,
                "plans_identical": local == hosted,
                "hosted_resolution": status.get("resolution"),
                "local": summarize(local),
                "hosted_dispatch_rows": dispatch,
                "preflight_os": rows["preflight_os"],
                "job_estimate": rows["job_estimate"],
            }
    baseline = BASELINE["projections"]
    out["baseline"] = {
        k: {
            "executing_cells": sum(1 for c in v["cells"] if c["execution"] == "execute"),
            "builds": len(v.get("builds", [])),
        }
        for k, v in baseline.items()
    }
    (HERE / "replay-selection.json").write_text(json.dumps(out, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
