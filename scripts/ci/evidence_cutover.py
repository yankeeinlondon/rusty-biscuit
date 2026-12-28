#!/usr/bin/env python3
"""Admit a protected cutover operation and bind its receipts to immutable inputs."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
from pathlib import Path
import subprocess
import sys
from typing import Any, Callable

from schema import loads_strict

REPO = "yankeeinlondon/rusty-biscuit"
REPO_ID = 1131837348
ENVIRONMENT = "evidence-operator"
WORKFLOW = ".github/workflows/evidence-cutover.yml"
AUTHORITY = ".github/ci/evidence-authority.json"
SETUP_PATH = ".github/ci/evidence-setup-receipt.json"
BUCKET = "rusty-biscuit-evidence"
ZERO = "0" * 40
HEX = re.compile(r"[0-9a-f]{40}")
DIGEST = re.compile(r"[0-9a-f]{64}")
NUMBER = re.compile(r"[1-9][0-9]*")
REF = re.compile(r"refs/notes/ci-(?:local|remote)/[a-z0-9-]+")
OPERATIONS = ("acceptance", "export-rehearsal", "inventory", "import", "compare", "export")
CAPABILITIES = {
    "storage_management", "account_tokens_read", "account_tokens_write", "analytics",
    "repository_reader", "operator_writer_read", "metrics_reader", "default_branch_only",
    "inbox_ruleset", "main_bypass",
}
GROWTH_CLASSES = {"release_pins", "post_merge_runs", "conflicts", "orphan_revisions", "grace_copies"}


class Refusal(ValueError):
    pass


def strict(data: bytes, source: str) -> dict[str, Any]:
    try:
        value = loads_strict(data.decode("utf-8"))
    except (ValueError, RecursionError) as error:
        raise Refusal(f"{source}: {error}") from None
    require(isinstance(value, dict), source, "expected a JSON object")
    return value


def require(condition: bool, location: str, message: str) -> None:
    if not condition:
        raise Refusal(f"{location}: {message}")


def matches(pattern: re.Pattern[str], value: Any) -> bool:
    return isinstance(value, str) and pattern.fullmatch(value) is not None


def positive(value: Any) -> bool:
    return type(value) is int and value > 0


def exact(document: dict, field: str, expected: Any, source: str) -> None:
    actual = document.get(field)
    require(type(actual) is type(expected) and actual == expected,
            f"{source} /{field}", f"expected {expected!r}")


def digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def read(path: Path) -> dict:
    return strict(path.read_bytes(), str(path))


def write(path: Path, document: dict) -> None:
    path.write_text(json.dumps(document, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def command(*args: str, cwd: Path | None = None) -> bytes:
    return subprocess.check_output(args, stdin=subprocess.DEVNULL, cwd=cwd)


def git(*args: str, cwd: Path | None = None) -> str:
    return command("git", *args, cwd=cwd).decode("utf-8").strip()


def api(route: str) -> dict:
    return strict(command("gh", "api", f"repos/{REPO}/{route}"), route)


def run_attempt(run: dict, run_id: int, head: str) -> int:
    source = f"run {run_id}"
    for field, expected in {
        "id": run_id, "path": WORKFLOW, "head_branch": "main", "head_sha": head,
        "event": "workflow_dispatch", "status": "completed", "conclusion": "success",
    }.items():
        exact(run, field, expected, source)
    for field in ("repository", "head_repository"):
        repo = run.get(field)
        require(isinstance(repo, dict), f"{source} /{field}", "missing repository")
        exact(repo, "id", REPO_ID, f"{source} /{field}")
        exact(repo, "full_name", REPO, f"{source} /{field}")
    attempt = run.get("run_attempt")
    require(positive(attempt), f"{source} /run_attempt", "expected a positive attempt")
    return attempt


def protected_job(jobs: dict, run_id: int, attempt: int, operation: str, head: str) -> None:
    source = f"run {run_id} attempt {attempt} jobs"
    entries = jobs.get("jobs")
    require(isinstance(entries, list) and all(isinstance(job, dict) for job in entries),
            f"{source} /jobs", "expected job objects")
    selected = [job for job in entries if job.get("name") == f"Protected cutover ({operation})"]
    require(len(selected) == 1, source, "expected one successful protected operation job")
    for field, value in {"run_id": run_id, "run_attempt": attempt, "head_sha": head,
                         "conclusion": "success"}.items():
        exact(selected[0], field, value, source)


def source_receipt(path: Path, operation: str, run_id: int, attempt: int, head: str) -> dict:
    record = read(path)
    for field, value in {
        "kind": "evidence_cutover_receipt", "schema_version": 1, "operation": operation,
        "run_id": run_id, "attempt": attempt, "head": head, "repository_id": REPO_ID,
        "environment": ENVIRONMENT,
    }.items():
        exact(record, field, value, str(path))
    return record


def receipt_from(run_id: int, operation: str, head: str, directory: Path) -> dict:
    attempt = run_attempt(api(f"actions/runs/{run_id}"), run_id, head)
    protected_job(api(f"actions/runs/{run_id}/attempts/{attempt}/jobs"),
                  run_id, attempt, operation, head)
    # The exact workflow path and same trusted main commit bind the required
    # job name above to the evidence-operator deployment environment.
    command("gh", "run", "download", str(run_id), "--repo", REPO,
            "--name", f"cutover-{operation}-{attempt}", "--dir", str(directory))
    return source_receipt(directory / "receipt.json", operation, run_id, attempt, head)


def setup_receipt(data: bytes, sha: str) -> dict:
    require(matches(DIGEST, sha) and digest(data) == sha, "setup receipt", "SHA-256 mismatch")
    document = strict(data, "setup receipt")
    for field, value in {
        "kind": "evidence_setup_receipt", "schema_version": 1, "repository_id": REPO_ID,
        "repository": REPO, "bucket": BUCKET, "storage_class": "Standard", "private": True,
        "lifecycle": {"id": "rb-superseded-grace", "prefix": "rb/superseded/", "days": 14},
    }.items():
        exact(document, field, value, "setup receipt")
    for field, pattern in (("main", HEX), ("account_fingerprint", DIGEST)):
        require(matches(pattern, document.get(field)), f"setup receipt /{field}", "invalid identity")
    environments = document.get("environments")
    require(isinstance(environments, dict) and set(environments) == {ENVIRONMENT, "client-bootstrap"}
            and all(positive(value) for value in environments.values())
            and len(set(environments.values())) == 2, "setup receipt /environments", "invalid environment IDs")
    require(positive(document.get("inbox_ruleset")), "setup receipt /inbox_ruleset", "invalid ruleset ID")
    capabilities = document.get("capabilities")
    require(isinstance(capabilities, dict) and set(capabilities) == CAPABILITIES
            and all(value == "proven" for value in capabilities.values()),
            "setup receipt /capabilities", "setup must prove every named capability")
    forecast = document.get("monthly_growth_bytes")
    require(isinstance(forecast, dict) and set(forecast) == GROWTH_CLASSES
            and all(type(value) is int and 0 <= value <= (1 << 64) - 1 for value in forecast.values()),
            "setup receipt /monthly_growth_bytes", "expected nonnegative estimates for every named class")
    require(isinstance(document.get("growth_basis"), str) and bool(document["growth_basis"].strip()),
            "setup receipt /growth_basis", "expected the estimate's source and cleanup cadence")
    return document


def verify_setup_resources(setup: dict) -> None:
    for name, identifier in setup["environments"].items():
        route = f"environments/{name}"
        environment = api(route)
        exact(environment, "id", identifier, route)
        exact(environment, "name", name, route)
        exact(environment, "deployment_branch_policy",
              {"custom_branch_policies": True, "protected_branches": False}, route)
        policies = api(f"{route}/deployment-branch-policies?per_page=100")
        exact(policies, "total_count", 1, route)
        entries = policies.get("branch_policies")
        require(isinstance(entries, list) and len(entries) == 1 and isinstance(entries[0], dict),
                route, "expected one branch policy")
        exact(entries[0], "name", "main", route)
        exact(entries[0], "type", "branch", route)
    route = f"rulesets/{setup['inbox_ruleset']}"
    ruleset = api(route)
    exact(ruleset, "id", setup["inbox_ruleset"], route)
    exact(ruleset, "target", "branch", route)
    exact(ruleset, "enforcement", "active", route)


def project_capacity(inventory: dict, setup: dict) -> dict:
    require(inventory.get("unreadable") == [], "capacity /unreadable", "inventory is incomplete")
    base = inventory["total"]["bytes"]
    allowance = inventory["storage_allowance_bytes"]
    require(type(base) is int and base >= 0 and positive(allowance), "capacity", "invalid storage totals")
    growth = setup["monthly_growth_bytes"]
    projected = base + sum(growth.values())
    return {"current_bytes": base, "monthly_growth_bytes": growth, "projected_bytes": projected,
            "allowance_bytes": allowance, "state": "alert" if projected * 100 >= allowance * 70 else "ok",
            "basis": setup["growth_basis"]}


def check_runtime_writer(setup: dict) -> None:
    variables = ("EVIDENCE_R2_ENDPOINT", "EVIDENCE_R2_BUCKET", "EVIDENCE_R2_ACCESS_KEY_ID",
                 "EVIDENCE_R2_SECRET_ACCESS_KEY")
    for name in variables:
        require(bool(os.environ.get(name)), name, "protected writer is unconfigured")
    endpoint = os.environ[variables[0]]
    match = re.fullmatch(r"https://([0-9a-f]{32})\.r2\.cloudflarestorage\.com", endpoint)
    require(match is not None and digest(match[1].encode()) == setup["account_fingerprint"],
            variables[0], "writer account differs from setup receipt")
    require(os.environ[variables[1]] == BUCKET, variables[1], "writer bucket differs from setup receipt")


def admit(head: str, expected_authority: str) -> None:
    require(matches(HEX, head) and head == git("rev-parse", "HEAD"),
            "expected-main", "must equal the exact checkout")
    repository = strict(command("gh", "api", f"repos/{REPO}"), REPO)
    exact(repository, "id", REPO_ID, REPO)
    exact(repository, "default_branch", "main", REPO)
    ref = api("git/ref/heads/main")
    require(isinstance(ref.get("object"), dict), "canonical main", "missing ref object")
    exact(ref["object"], "sha", head, "canonical main")
    reading = strict(command("evidence-client", "operator", "cutover", "--output", "json"), AUTHORITY)
    for field, value in {"source": "canonical_main", "commit": head, "authority": expected_authority,
                         "repository_id": REPO_ID}.items():
        exact(reading, field, value, AUTHORITY)


def remote_refs() -> dict[str, str]:
    refs = {}
    for line in git("ls-remote", "--refs", "origin", "refs/notes/ci-local/*",
                    "refs/notes/ci-remote/*").splitlines():
        oid, sep, ref = line.partition("\t")
        require(bool(sep) and matches(HEX, oid) and matches(REF, ref) and ref not in refs,
                "remote notes refs", "invalid ref listing")
        refs[ref] = oid
    return refs


def freeze_notes(refs: dict[str, str]) -> None:
    if refs:
        git("fetch", "--no-tags", "origin", *(f"+{ref}:{ref}" for ref in sorted(refs)))
    for ref, oid in refs.items():
        require(git("rev-parse", "--verify", ref) == oid, ref, "moved during fetch")
    local = git("for-each-ref", "--format=%(refname)", "refs/notes/ci-local/", "refs/notes/ci-remote/")
    require(set(local.splitlines()) == refs.keys(), "local notes refs", "contain refs outside inventory")
    require(remote_refs() == refs, "remote notes refs", "moved during fetch")


def require_drained_publishers(head: str) -> None:
    for state in ("queued", "in_progress", "waiting", "pending", "requested"):
        listing = api(f"actions/workflows/ci.yml/runs?branch=main&status={state}&per_page=100")
        entries = listing.get("workflow_runs")
        require(isinstance(entries, list) and listing.get("total_count") == len(entries),
                "hosted publishers", f"incomplete {state} CI run listing")
        for run in entries:
            require(isinstance(run, dict) and matches(HEX, run.get("head_sha")),
                    "hosted publishers", "invalid running CI record")
            require(run["head_sha"] == head or run.get("event") not in {"push", "workflow_dispatch"},
                    "hosted publishers", f"CI run {run.get('id')} could still publish notes")


def inventory_binding(record: dict, head: str, plan: bytes, refs: dict[str, str]) -> None:
    for field, value in {"head": head, "plan_sha256": digest(plan), "note_refs": refs}.items():
        exact(record, field, value, "inventory receipt")
    exact(strict(plan, "plan.json"), "head", head, "plan.json")


def settle_comparison(python_pass: list, python_blocked: list, rust: dict) -> dict:
    def cells(rows, accepted):
        result = set()
        for row in rows:
            key = tuple(row[name] for name in ("package", "environment", "gate"))
            if accepted:
                evidence = row["evidence"]
                observation = "legacy" if evidence.get("schema_version") == 1 else evidence.get("observation")
                key += (row["origin"], evidence.get("commit"), observation)
            result.add(key)
        return result

    differences = {}
    for label, earlier, later in (("accepted", python_pass, rust["accepted"]),
                                  ("blocked", python_blocked, rust["blocked"])):
        old, new = cells(earlier, label == "accepted"), cells(later, label == "accepted")
        differences[label] = {"notes_only": sorted(old - new, key=str), "r2_only": sorted(new - old, key=str)}
    return {"differences": differences, "unexplained": sum(
        len(items) for sides in differences.values() for items in sides.values()
    )}


def export_isolated(output: Path, refs: dict[str, str]) -> None:
    target = output.parent / "export-repository"
    git("clone", "--no-checkout", "--no-hardlinks", ".", str(target))
    if refs:
        git("fetch", "--no-tags", str(Path.cwd()), *(f"+{ref}:{ref}" for ref in sorted(refs)), cwd=target)
    git("config", "user.name", "Evidence export rehearsal", cwd=target)
    git("config", "user.email", "evidence-export@users.noreply.github.com", cwd=target)
    (output / "export.json").write_bytes(command("evidence-client", "export-notes",
                                                "--repo", str(target), "--output", "json"))
    exported = git("for-each-ref", "--format=%(refname)", "refs/notes/ci-local/", cwd=target)
    if exported:
        git("bundle", "create", str(output / "export.bundle"), *exported.splitlines(), cwd=target)


def operate(args: argparse.Namespace) -> None:
    op, head, out = args.operation, args.expected_main, args.output.resolve()
    expected = "notes" if op in {"acceptance", "export-rehearsal"} else "paused"
    admit(head, expected)
    require(matches(NUMBER, os.environ.get("GITHUB_RUN_ID")), "GITHUB_RUN_ID", "expected run ID")
    require(matches(NUMBER, os.environ.get("GITHUB_RUN_ATTEMPT")), "GITHUB_RUN_ATTEMPT", "expected attempt")
    out.mkdir(parents=True, exist_ok=True)
    receipt = dict(kind="evidence_cutover_receipt", schema_version=1, operation=op, head=head,
                   run_id=int(os.environ["GITHUB_RUN_ID"]), attempt=int(os.environ["GITHUB_RUN_ATTEMPT"]),
                   repository_id=REPO_ID, environment=ENVIRONMENT)
    if op == "acceptance":
        require(matches(HEX, args.setup_receipt_ref), "setup-receipt-ref", "expected a full commit SHA")
        git("merge-base", "--is-ancestor", args.setup_receipt_ref, head)
        setup = setup_receipt(command("git", "show", f"{args.setup_receipt_ref}:{SETUP_PATH}"),
                              args.setup_receipt_sha256)
        git("merge-base", "--is-ancestor", setup["main"], args.setup_receipt_ref)
        verify_setup_resources(setup)
        check_runtime_writer(setup)
        admit(head, expected)
        logs = command("just", "test-real", cwd=Path("evidence-client"))
        (out / "conditional-write.log").write_bytes(logs)
        capacity = strict(command("evidence-client", "operator", "inventory", "--output", "json"), "capacity")
        write(out / "capacity.json", {"observed": capacity, "projection": project_capacity(capacity, setup)})
        receipt.update(setup_receipt_ref=args.setup_receipt_ref, setup_receipt_sha256=args.setup_receipt_sha256,
                       conditional_write={"create_only": "proven", "exact_etag": "proven",
                                          "stale_etag": "rejected", "cleanup": "proven",
                                          "prefix": f"rb/acceptance/{receipt['run_id']}/"})
    elif op == "export-rehearsal":
        report = command("cargo", "nextest", "run", "--locked", "-p", "evidence-client", "-E",
                         "test(=migration::export_writes_post_cutover_failures_back_to_notes_in_an_isolated_repository)")
        (out / "export-rehearsal.log").write_bytes(report)
        receipt["export_fixture"] = "passed"
    else:
        require_drained_publishers(head)
        refs = remote_refs()
        freeze_notes(refs)
        if op == "inventory":
            plan_path = out / "plan.json"
            command("bash", "scripts/ci/ci-planner.sh", "calc", "select", "--all", "--base", ZERO,
                    "--head", head, "--plan-out", str(plan_path))
            receipt.update(plan_sha256=digest(plan_path.read_bytes()), note_refs=refs)
        else:
            source_dir = out.parent / "inventory-source"
            inventory = receipt_from(args.inventory_run_id, "inventory", head, source_dir)
            plan_path = source_dir / "plan.json"
            inventory_binding(inventory, head, plan_path.read_bytes(), refs)
            receipt.update(inventory_run_id=args.inventory_run_id,
                           inventory_sha256=digest((source_dir / "receipt.json").read_bytes()),
                           plan_sha256=inventory["plan_sha256"], note_refs=refs)
        require(remote_refs() == refs, "remote notes refs", "moved after inventory")
        admit(head, expected)
        if op in {"inventory", "import"}:
            if op == "inventory":
                flags = ("--dry-run",)
            else:
                planned = source_dir / "migration.json"
                plan_bytes = planned.read_bytes()
                exact(inventory, "migration_sha256", digest(plan_bytes), "inventory receipt")
                report = strict(plan_bytes, str(planned))
                exact(report, "dry_run", True, str(planned))
                journal_path = out.parent / "inventory-journal.json"
                write(journal_path, report["journal"])
                flags = ("--inventory", str(journal_path))
            body = command("evidence-client", "import-notes", "--plan", str(plan_path),
                           "--evidence-dir", str(out.parent / "migration-staging"), "--output", "json", *flags)
            (out / "migration.json").write_bytes(body)
            migration = strict(body, "migration.json")
            if op == "import":
                exact(migration, "state", "reconciled", "migration.json")
            receipt["migration_sha256"] = digest(body)
        elif op == "compare":
            imported_dir = out.parent / "import-source"
            imported = receipt_from(args.import_run_id, "import", head, imported_dir)
            for field in ("inventory_run_id", "inventory_sha256", "plan_sha256", "note_refs"):
                exact(imported, field, receipt[field], "import receipt")
            migrated = (imported_dir / "migration.json").read_bytes()
            exact(imported, "migration_sha256", digest(migrated), "import receipt")
            exact(strict(migrated, "migration.json"), "state", "reconciled", "migration.json")
            # Import only after a matching inventory. Compare over those exact
            # Git refs and the stored proof, excluding inbox and promotion.
            sys.path.insert(0, str(Path(__file__).resolve().parent))
            import hosted_observations
            import local_evidence

            probe = hosted_observations.gh_probe(REPO)
            accepted, rejected = local_evidence.verify_cells(str(plan_path), ZERO, head, report_probe=probe)
            # The migration imports no command record, so R2 holds no lint.
            accepted = [cell for cell in accepted if cell["gate"] != "lint"]
            blocked = [dict(zip(("package", "environment", "gate"), cell))
                       for cell in local_evidence.blocking_evidence(read(plan_path), head, report_probe=probe)]
            rust = strict(command("evidence-client", "verify", "--migration-comparison", "--plan",
                                  str(plan_path), "--base", ZERO, "--head", head, "--output", "json"), "R2 comparison")
            for field, value in {"head": head, "plan_sha256": receipt["plan_sha256"], "scope": "main"}.items():
                exact(rust, field, value, "R2 comparison")
            result = settle_comparison(accepted, blocked, rust)
            write(out / "comparison.json", {**result, "notes": {"accepted": accepted, "blocked": blocked,
                  "rejections": rejected}, "r2": rust})
            require(result["unexplained"] == 0, "comparison.json", "unexplained decisions differ")
            receipt.update(import_run_id=args.import_run_id, unexplained=0)
        else:
            export_isolated(out, refs)
        require(remote_refs() == refs, "remote notes refs", "moved during operation; inventory must be refreshed")
    admit(head, expected)
    write(out / "receipt.json", receipt)


def main(argv: list[str] | None = None, execute: Callable = operate) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--operation", required=True, choices=OPERATIONS)
    parser.add_argument("--expected-main", required=True)
    parser.add_argument("--inventory-run-id", default="")
    parser.add_argument("--import-run-id", default="")
    parser.add_argument("--setup-receipt-ref", default="")
    parser.add_argument("--setup-receipt-sha256", default="")
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args(argv)
    try:
        require(matches(HEX, args.expected_main), "expected-main", "expected a full lowercase commit SHA")
        for option, used, pattern in (
            ("inventory-run-id", args.operation in {"import", "compare", "export"}, NUMBER),
            ("import-run-id", args.operation == "compare", NUMBER),
            ("setup-receipt-ref", args.operation == "acceptance", HEX),
            ("setup-receipt-sha256", args.operation == "acceptance", DIGEST),
        ):
            value = getattr(args, option.replace("-", "_"))
            require(matches(pattern, value) if used else not value, option,
                    "required with a valid value" if used else "unused for this operation")
            if used and pattern is NUMBER:
                setattr(args, option.replace("-", "_"), int(value))
        execute(args)
        return 0
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        print(f"evidence-cutover: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
