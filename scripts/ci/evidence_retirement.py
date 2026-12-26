#!/usr/bin/env python3
"""Bind retirement to successful protected runs and the current main."""

import argparse
import os
from pathlib import Path
import subprocess
import sys

from evidence_cutover import (DIGEST, ENVIRONMENT, HEX, REPO, REPO_ID, Refusal,
    admit, api, command, digest, exact, git, matches, positive, read,
    receipt_from, require, strict, write)

WORKFLOW = ".github/workflows/evidence-retirement.yml"
RECOVERY = ".github/workflows/evidence-ingest.yml"
CUTOVER = ".github/workflows/evidence-cutover.yml"
PIN = Path(".github/ci/evidence-client-pin.json")
PROOFS = Path(".github/ci/evidence-retirement-proofs.json")
DEMO = ".github/workflows/evidence-store-demo.yml"


def protected_run(run_id, workflow, job_names):
    source = f"run {run_id}"
    run = api(f"actions/runs/{run_id}")
    for field, expected in {
        "id": run_id, "path": workflow, "head_branch": "main", "event": "workflow_dispatch",
        "status": "completed", "conclusion": "success",
    }.items():
        exact(run, field, expected, source)
    for field in ("repository", "head_repository"):
        repository = run.get(field)
        require(isinstance(repository, dict), f"{source} /{field}", "missing repository")
        exact(repository, "id", REPO_ID, f"{source} /{field}")
        exact(repository, "full_name", REPO, f"{source} /{field}")
    head, attempt = run.get("head_sha"), run.get("run_attempt")
    require(matches(HEX, head) and positive(attempt), source, "invalid head or attempt")
    jobs = api(f"actions/runs/{run_id}/attempts/{attempt}/jobs").get("jobs")
    require(isinstance(jobs, list) and all(isinstance(job, dict) for job in jobs),
            source, "expected a protected job listing")
    for name in job_names:
        selected = [job for job in jobs if job.get("name") == name]
        require(len(selected) == 1, source, f"expected exactly one {name!r} job")
        for field, value in {"run_id": run_id, "run_attempt": attempt,
                             "head_sha": head, "conclusion": "success"}.items():
            exact(selected[0], field, value, f"{source} /jobs/{name}")
    return head, attempt


def prerequisites(head, directory):
    proof = read(PROOFS)
    exact(proof, "schema_version", 1, str(PROOFS))
    require(set(proof) == {"schema_version", "comparison_run_id", "recovery_run_id",
                           "legacy_demo_workflow_id", "release_pin_sha256"},
            str(PROOFS), "expected the exact prerequisite fields")
    for field in ("comparison_run_id", "recovery_run_id", "legacy_demo_workflow_id"):
        require(positive(proof[field]), f"{PROOFS} /{field}", "expected a positive ID")
    require(matches(DIGEST, proof["release_pin_sha256"]) and digest(PIN.read_bytes()) == proof["release_pin_sha256"],
            f"{PROOFS} /release_pin_sha256", "current installed release pin differs")
    compare_id = proof["comparison_run_id"]
    compare_head, _ = protected_run(compare_id, CUTOVER, ("Protected cutover (compare)",))
    compare = receipt_from(compare_id, "compare", compare_head, directory / "comparison")
    exact(compare, "unexplained", 0, "migration comparison")
    require(positive(compare.get("inventory_run_id")) and positive(compare.get("import_run_id")),
            "migration comparison", "receipt lacks its inventory or import run")
    recovery_id = proof["recovery_run_id"]
    recovery_head, _ = protected_run(recovery_id, RECOVERY,
                                     ("Ingest the run's evidence", "Drain verified inbox refs"))
    git("merge-base", "--is-ancestor", compare_head, recovery_head)
    git("merge-base", "--is-ancestor", recovery_head, head)
    authority = command("git", "show", f"{recovery_head}:.github/ci/evidence-authority.json")
    exact(strict(authority, "recovery authority"), "state", "r2", "recovery authority")

    workflow = proof["legacy_demo_workflow_id"]
    demo = api(f"actions/workflows/{workflow}")
    exact(demo, "id", workflow, "legacy demo")
    exact(demo, "path", DEMO, "legacy demo")
    exact(demo, "state", "disabled_manually", "legacy demo")
    for status in ("requested", "queued", "pending", "waiting", "in_progress"):
        runs = api(f"actions/workflows/{workflow}/runs?status={status}&per_page=1")
        exact(runs, "total_count", 0, f"legacy demo /{status}")
    search = subprocess.run(
        ["git", "grep", "-InE", "EVIDENCE_STORE_ENDPOINT|tools/evidence-store[/ ]", head,
         "--", ".github/actions", ".github/workflows", ".githooks", "scripts",
         f":!{DEMO}", ":!scripts/ci/evidence_retirement.py", ":!scripts/ci/test_evidence_retirement.py"],
        stdout=subprocess.PIPE, stdin=subprocess.DEVNULL, check=False,
    )
    require(search.returncode == 1, "legacy caller audit",
            "a tracked caller still reaches the Worker or the audit failed")
    return {**proof, "active_legacy_callers": 0}


def receipt(head, operation, run_id, attempt, proofs, inventory_bytes):
    return dict(kind="worker_store_retirement_receipt", schema_version=1, operation=operation,
                head=head, repository_id=REPO_ID, environment=ENVIRONMENT, run_id=run_id,
                attempt=attempt, proofs=proofs, inventory_sha256=digest(inventory_bytes))


def admit_inventory(run_id, head, proofs, directory):
    inventory_head, attempt = protected_run(run_id, WORKFLOW, ("Protected retirement (inventory)",))
    require(inventory_head == head, "inventory run /head_sha", "inventory was taken on a different commit")
    command("gh", "run", "download", str(run_id), "--repo", REPO,
            "--name", f"retirement-inventory-{attempt}", "--dir", str(directory))
    path = directory / "inventory.json"
    expected = receipt(head, "inventory", run_id, attempt, proofs, path.read_bytes())
    actual = read(directory / "receipt.json")
    require(actual == expected, str(directory / "receipt.json"), "receipt or inventory digest differs")
    return path


def execute(args):
    require(matches(HEX, args.expected_main), "expected-main", "expected a full lowercase commit SHA")
    require((args.inventory_run_id is not None) == (args.operation == "apply"),
            "inventory-run-id", "apply requires exactly one protected inventory run")
    require(args.inventory_run_id is None or positive(args.inventory_run_id),
            "inventory-run-id", "expected a positive run ID")
    head = args.expected_main
    run_id, attempt = int(os.environ["GITHUB_RUN_ID"]), int(os.environ["GITHUB_RUN_ATTEMPT"])
    require(positive(run_id) and positive(attempt), "dispatch", "invalid run ID or attempt")
    admit(head, "r2")
    args.output.mkdir(parents=True, exist_ok=False)
    source = args.output.parent / f"retirement-sources-{run_id}-{attempt}"
    proofs = prerequisites(head, source)
    invoke = ("evidence-client", "operator", "retire-worker-store")
    flags = ("--expected-main", head, "--output", "json")
    if args.operation == "inventory":
        body = command(*invoke, "inventory", *flags)
        result = receipt(head, "inventory", run_id, attempt, proofs, body)
    else:
        pinned = admit_inventory(args.inventory_run_id, head, proofs, source / "inventory")
        command(*invoke, "verify", *flags, "--inventory", str(pinned))
        admit(head, "r2")
        body = command(*invoke, "apply", *flags, "--inventory", str(pinned),
                       "--journal", str(args.output / "journal.jsonl"))
        result = receipt(head, "apply", run_id, attempt, proofs, body)
        result.update(inventory_run_id=args.inventory_run_id, pinned_inventory_sha256=digest(pinned.read_bytes()))
    (args.output / "inventory.json").write_bytes(body)
    write(args.output / "receipt.json", result)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--operation", required=True, choices=("inventory", "apply"))
    parser.add_argument("--expected-main", required=True)
    parser.add_argument("--inventory-run-id", type=int)
    parser.add_argument("--output", required=True, type=Path)
    try:
        execute(parser.parse_args())
    except (Refusal, OSError, KeyError, ValueError, subprocess.CalledProcessError) as error:
        print(f"evidence retirement: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
