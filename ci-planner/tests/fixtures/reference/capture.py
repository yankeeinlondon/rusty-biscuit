#!/usr/bin/env python3
"""Freeze the Python planner's plans for real pushes, with every input it read.

Each case runs `scripts/ci/affected_scope.py` once over a sandbox checkout,
through `harness.py`, and stores what the planner read (file bytes, directory
listings, stats), every subprocess it started with its answer (`git`, `cargo
metadata`, the `ci-build key` helper), the fixed answers of the external
verifiers (`evidence-client`, `release-guard`), its argv and argument files,
the pinned policy date and environment, and what it produced: the canonical
plan written by `--plan-out`, its stdout projection, its exit status, and its
error. `--check` rebuilds each case's sandbox from those records alone and
replays today's Python over it, with every subprocess answered from the
tapes, so the replay needs no network, no Cargo, and no history. The Rust
planner replays the same records (`just reference-replay`). See README.md.

Historical tool: the Python planner is retired, so this script works only
from a checkout that still has `scripts/ci/affected_scope.py` (last present
at revision `41df3cce5`).

    python3 -I ci-planner/tests/fixtures/reference/capture.py                 # recapture every case
    python3 -I ci-planner/tests/fixtures/reference/capture.py --case NAME     # recapture one case
    python3 -I ci-planner/tests/fixtures/reference/capture.py --check         # replay; exit 1 on a difference

Capture reads this repository's objects (it never writes a ref here and never
fetches) and works under `/tmp/ci-planner-reference/`, which it holds with a
lock. Standard library only, POSIX hosts only.
"""

from __future__ import annotations

import argparse
import base64
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
REPO_ROOT = HERE.parents[3]
SANDBOX_ROOT = Path("/tmp/ci-planner-reference")
GENERATOR = "ci-planner/tests/fixtures/reference/capture.py"
CASES_DIRECTORY = HERE / "cases"
BLOBS_DIRECTORY = HERE / "blobs"
NULL = "0" * 40

#: The commits the real cases plan, all on the R2 handoff branch, whose
#: environment table schedules Windows and WSL2 on `push` (the landed
#: post-merge schedule) rather than on `schedule`, which `main` still had.
#: `HANDOFF` is the branch tip when the corpus was captured.
HANDOFF = "8c245898a"
DOCS_CHANGE = "67a05ebea"        # docs(ci): five CI documents
DARKMATTER_FIX = "f999a4cdc"     # one darkmatter source file, 30 direct dependents
CLAUDINE_REFACTOR = "34a581e8f"  # 28 paths, six deletions and renames
WINDOWS_RECIPE = "ff18eecc1"     # a Just recipe and two tooling files
FEATURE_CHANGE = "7eecfdf8c"     # 82 paths across scripts, workflows, and evidence-client

#: The day every case evaluates expiry against: after each approval's
#: creation, before its expiry, so the gaps are in force.
POLICY_DATE = "2026-11-25"

#: Binary blobs above `PLACEHOLDER_BYTES`, and every blob above
#: `PLACEHOLDER_LIMIT`, are written as empty placeholders in a real sandbox:
#: the planner reads none of them, and capture fails if it does.
PLACEHOLDER_BYTES = 256 * 1024
PLACEHOLDER_LIMIT = 8 * 1024 * 1024

PINNED_ENVIRONMENT = {
    "GIT_AUTHOR_NAME": "CI Test",
    "GIT_AUTHOR_EMAIL": "ci@example.com",
    "GIT_AUTHOR_DATE": "2026-01-01T00:00:00Z",
    "GIT_COMMITTER_NAME": "CI Test",
    "GIT_COMMITTER_EMAIL": "ci@example.com",
    "GIT_COMMITTER_DATE": "2026-01-01T00:00:00Z",
    "GIT_CONFIG_NOSYSTEM": "1",
    "GIT_CONFIG_GLOBAL": "/dev/null",
    "GIT_TERMINAL_PROMPT": "0",
    "TZ": "UTC",
    "LC_ALL": "C.UTF-8",
    "PYTHONHASHSEED": "0",
    "CARGO_NET_OFFLINE": "true",
    "BISCUIT_EVIDENCE_CLIENT": "evidence-client",
}

#: The reference planner: the Python under `scripts/ci` whose behavior the
#: corpus freezes, and the shared policy the evidence verifier also binds.
REFERENCE_FILES = (
    "scripts/ci/affected_scope.py",
    "scripts/ci/schema.py",
    "scripts/ci/test_inputs.py",
    "scripts/ci/build_key.py",
    "scripts/ci/diff_scope.py",
    "scripts/ci/evidence_client.py",
    "scripts/ci/release_path.py",
    "scripts/ci/gate-input-policy.json",
)


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def is_text(data: bytes) -> bool:
    try:
        data.decode("utf-8")
    except UnicodeDecodeError:
        return False
    return True


def dump(document: Any) -> bytes:
    return (json.dumps(document, indent=2, sort_keys=True, ensure_ascii=False) + "\n").encode("utf-8")


def run(args: list[str], cwd: Path | None = None, data: bytes | None = None,
        env: dict[str, str] | None = None) -> bytes:
    completed = subprocess.run(args, cwd=cwd, input=data, capture_output=True, env=env)
    if completed.returncode != 0:
        raise SystemExit(f"{' '.join(args[:4])} failed: {completed.stderr.decode(errors='replace')}")
    return completed.stdout


def git(repo: Path, *args: str, data: bytes | None = None) -> str:
    environment = {**os.environ, **PINNED_ENVIRONMENT}
    return run(["git", "-C", str(repo), *args], data=data, env=environment).decode("utf-8").strip()


def full(revision: str) -> str:
    return git(REPO_ROOT, "rev-parse", "--verify", f"{revision}^{{commit}}")


def arguments_tail(changed: list[str], deleted: list[str], renamed: list[str]) -> bytes:
    """The NUL-delimited tail `diff_scope.py` writes for these lists."""
    sys.path.insert(0, str(REPO_ROOT / "scripts" / "ci"))
    import diff_scope  # noqa: PLC0415

    return diff_scope.arguments(
        [os.fsencode(path) for path in changed],
        [os.fsencode(path) for path in deleted],
        [os.fsencode(path) for path in renamed],
    )


def name_status(repo: Path, base: str, head: str) -> tuple[list[str], list[str], list[str]]:
    """`(changed, deleted, renamed_from)` exactly as the workflow derives them."""
    sys.path.insert(0, str(REPO_ROOT / "scripts" / "ci"))
    import diff_scope  # noqa: PLC0415

    stream = run(["git", "-C", str(repo), "diff", "--name-status", "-z", base, head])
    changed, deleted, renamed = diff_scope.parse_name_status(stream)
    return ([os.fsdecode(p) for p in changed], [os.fsdecode(p) for p in deleted],
            [os.fsdecode(p) for p in renamed])


# ---------------------------------------------------------------------------
# Sandboxes
# ---------------------------------------------------------------------------


def real_sandbox(head: str, into: Path) -> tuple[Path, set[str]]:
    """A Git checkout of `head` borrowing this repository's objects.

    Every tracked file is written, except that blobs over `PLACEHOLDER_BYTES`
    are empty placeholders; the second value names them.
    """
    if into.exists():
        shutil.rmtree(into)
    into.mkdir(parents=True)
    git(into, "init", "-q")
    objects = Path(git(REPO_ROOT, "rev-parse", "--path-format=absolute", "--git-common-dir")) / "objects"
    (into / ".git" / "objects" / "info" / "alternates").write_text(f"{objects}\n", encoding="utf-8")
    git(into, "update-ref", "refs/heads/main", head)
    git(into, "symbolic-ref", "HEAD", "refs/heads/main")
    git(into, "read-tree", head)
    listing = run(["git", "-C", str(into), "ls-tree", "-r", "-z", "-l", "--full-tree", head])
    placeholders: set[str] = set()
    wanted: list[tuple[str, str]] = []
    for record in listing.split(b"\0"):
        if not record:
            continue
        meta, raw_path = record.split(b"\t", 1)
        mode, kind, oid, size = meta.decode().split()
        path = os.fsdecode(raw_path)
        target = into / path
        target.parent.mkdir(parents=True, exist_ok=True)
        if kind == "commit":
            target.mkdir(parents=True, exist_ok=True)
        elif mode == "120000":
            link = run(["git", "-C", str(into), "cat-file", "blob", oid]).decode()
            os.symlink(link, target)
        elif int(size) > PLACEHOLDER_LIMIT:
            target.write_bytes(b"")
            placeholders.add(path)
        else:
            wanted.append((path, oid))
    if wanted:
        stream = run(["git", "-C", str(into), "cat-file", "--batch"],
                     data="".join(f"{oid}\n" for _, oid in wanted).encode())
        offset = 0
        for path, _ in wanted:
            end = stream.index(b"\n", offset)
            size = int(stream[offset:end].split()[2])
            body = stream[end + 1:end + 1 + size]
            offset = end + 1 + size + 1
            if size > PLACEHOLDER_BYTES and not is_text(body):
                body = b""
                placeholders.add(path)
            (into / path).write_bytes(body)
    executable = run(["git", "-C", str(into), "ls-files", "-s", "-z"])
    for record in executable.split(b"\0"):
        if record.startswith(b"100755"):
            os.chmod(into / os.fsdecode(record.split(b"\t", 1)[1]), 0o755)
    subprocess.run(["git", "-C", str(into), "update-index", "-q", "--refresh"], capture_output=True)
    return into, placeholders


#: The `a816f1447` shape: `alpha-core` is a library with no example or bench
#: target, `beta-app` its unchanged direct consumer. The head commit edits the
#: library alone.
SYNTHETIC_FILES = {
    "Cargo.toml": '[workspace]\nresolver = "3"\nmembers = ["alpha/lib", "beta/app"]\n',
    "alpha/lib/Cargo.toml": '[package]\nname = "alpha-core"\nversion = "0.1.0"\nedition = "2024"\n',
    "alpha/lib/src/lib.rs": "pub fn value() -> u32 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn value_is_one() {\n        assert_eq!(super::value(), 1);\n    }\n}\n",
    "beta/app/Cargo.toml": '[package]\nname = "beta-app"\nversion = "0.1.0"\nedition = "2024"\n\n[dependencies]\nalpha-core = { path = "../../alpha/lib" }\n',
    "beta/app/src/main.rs": "fn main() {\n    println!(\"{}\", alpha_core::value());\n}\n",
}
SYNTHETIC_CHANGE = {
    "alpha/lib/src/lib.rs": "pub fn value() -> u32 {\n    2 - 1\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn value_is_one() {\n        assert_eq!(super::value(), 1);\n    }\n}\n",
}
#: Copied from the reference head, so the synthetic workspace is planned
#: under the landed environment table and sidecar vocabulary.
SYNTHETIC_COPIED = (".github/ci/environments.json", ".github/ci/sidecars.json", "rust-toolchain.toml")


def synthetic_sandbox(into: Path) -> tuple[Path, set[str], str, str]:
    """The synthetic workspace as a two-commit repository: `(root, set(), base, head)`."""
    if into.exists():
        shutil.rmtree(into)
    into.mkdir(parents=True)
    git(into, "init", "-q", "-b", "main")
    for path, text in SYNTHETIC_FILES.items():
        (into / path).parent.mkdir(parents=True, exist_ok=True)
        (into / path).write_text(text, encoding="utf-8")
    for path in SYNTHETIC_COPIED:
        (into / path).parent.mkdir(parents=True, exist_ok=True)
        (into / path).write_bytes(run(["git", "-C", str(REPO_ROOT), "show", f"{HANDOFF}:{path}"]))
    environment = {**os.environ, **PINNED_ENVIRONMENT}
    run(["cargo", "generate-lockfile", "--offline"], cwd=into, env=environment)
    git(into, "add", "-A")
    git(into, "commit", "-q", "-m", "base")
    base = git(into, "rev-parse", "HEAD")
    for path, text in SYNTHETIC_CHANGE.items():
        (into / path).write_text(text, encoding="utf-8")
    git(into, "commit", "-q", "-am", "change the library")
    head = git(into, "rev-parse", "HEAD")
    return into, set(), base, head


# ---------------------------------------------------------------------------
# Cases
# ---------------------------------------------------------------------------


def fixed_verifier(blocked: list[dict[str, str]] | None = None) -> list[dict[str, Any]]:
    """`evidence-client verify`'s answer: nothing accepted, these cells blocked."""
    decision = {"kind": "decision", "accepted": [], "rejections": [], "blocked": blocked or []}
    return [{"argv_prefix": ["evidence-client", "verify"], "returncode": 0,
             "stdout": json.dumps(decision, separators=(",", ":"))}]


def guard_verdict(base: str, head: str, outcome: str) -> dict[str, Any]:
    trees = [git(REPO_ROOT, "rev-parse", f"{revision}^{{tree}}") for revision in (base, head)]
    return {
        "schema_version": 1, "base": base, "base_tree": trees[0], "head": head, "head_tree": trees[1],
        "outcome": outcome, "packages": [], "paths": ["evidence-client/cli/Cargo.toml"],
        "violations": [{"path": "evidence-client/cli/Cargo.toml", "code": "not-a-release-edit",
                        "detail": "the change edits more than a version and its changelog"}],
    }


def comparison_document(base: str, head: str) -> dict[str, Any]:
    trees = [git(REPO_ROOT, "rev-parse", f"{revision}^{{tree}}") for revision in (base, head)]
    return {"schema_version": 1, "head": head, "outcome": "verified", "reason": "verified", "pr": 162,
            "base": base, "base_tree": trees[0], "head_tree": trees[1], "packages": ["evidence-client-cli"]}


class Context:
    """What a case builder may consult: the frozen outputs of earlier cases."""

    def plan_of(self, name: str) -> dict[str, Any]:
        return json.loads((CASES_DIRECTORY / name / "plan.json").read_text(encoding="utf-8"))


def certified_anchors(context: Context, head: str, anchor: str) -> dict[str, Any]:
    """Windows certified at `anchor` for every cell the full-recovery plan required; the rest in full.

    The contracts come from that plan's `required_cells`, which is what a
    certification copies. Every environment the push schedules needs exactly
    one anchor.
    """
    bootstrap = context.plan_of("post-merge-full-recovery")
    rows = {entry["environment"]: entry for entry in bootstrap["coverage_anchors"]}
    anchors = []
    for environment in sorted(rows):
        if environment == "windows-latest":
            anchors.append({
                "environment": environment, "mode": "incremental", "anchor": anchor,
                "reason": "certified-ancestor",
                "source": {"kind": "nightly-certified", "run_id": 7, "head": anchor},
                "covered_cells": [{"package": c["package"], "gate": c["gate"], "contract": c["contract"]}
                                  for c in rows[environment]["required_cells"]],
            })
        else:
            anchors.append({
                "environment": environment, "mode": "full", "anchor": None, "reason": "bootstrap-no-run",
                "source": {"kind": "none", "run_id": None, "head": None}, "covered_cells": None,
            })
    return {"schema_version": 1, "anchors": anchors}


def accepted_for(context: Context) -> list[dict[str, Any]]:
    """Two verified passes for the pull-request plan, as the hook's verifier projects them."""
    plan = context.plan_of("pr-docs-hook")
    chosen = [cell for cell in plan["cells"] if cell["gate"] == "L1"][:2]
    return [{"package": cell["package"], "environment": cell["environment"], "gate": cell["gate"],
             "origin": "local", "outcome": "pass"} for cell in chosen]


def case_table() -> list[dict[str, Any]]:
    """Every case, in capture order: a builder may read the frozen output of an earlier one."""
    def pair(revision: str) -> tuple[str, str]:
        return full(f"{revision}^1"), full(revision)

    docs_base, docs = pair(DOCS_CHANGE)
    dm_base, dm = pair(DARKMATTER_FIX)
    cl_base, cl = pair(CLAUDINE_REFACTOR)
    win_base, win = pair(WINDOWS_RECIPE)
    feat_base, feat = pair(FEATURE_CHANGE)
    tip_parent, tip = pair(HANDOFF)
    plan_out = ["--plan-out", "{out}/plan.json"]
    return [
        {
            "name": "pr-docs-hook",
            "description": "a pull-request push of five CI documents as the pre-push hook plans it, "
                           "through the NUL argument file: documents select only the tests that read "
                           "them; stdout is the legacy projection",
            "tree": ("real", docs), "base": docs_base,
            "argv": ["--repo", "{root}", "--event", "pull_request", *plan_out, "--base", docs_base,
                     "--head", docs, "--arguments-file", "{out}/arguments"],
            "diff": (docs_base, docs, "file"),
        },
        {
            "name": "pr-darkmatter-ci",
            "description": "a one-file darkmatter fix as `ci.yml`'s scope job plans a pull request, the "
                           "lists spelled as argv: source ownership plus one Linux check compiling the "
                           "unchanged direct dependents",
            "tree": ("real", dm), "base": dm_base,
            "argv": ["--repo", "{root}", *plan_out, "--base", dm_base, "--head", dm,
                     "--event", "pull_request"],
            "diff": (dm_base, dm, "argv"),
        },
        {
            "name": "pr-claudine-all-os",
            "description": "a claudine refactor with deletions and renames, on a pull request carrying "
                           "the ci:all-os label: all four environments",
            "tree": ("real", cl), "base": cl_base,
            "argv": ["--repo", "{root}", *plan_out, "--base", cl_base, "--head", cl,
                     "--event", "pull_request", "--all-environments", "--arguments-file", "{out}/arguments"],
            "diff": (cl_base, cl, "file"),
        },
        {
            "name": "push-tooling",
            "description": "a push changing a Just recipe and two tooling files: no blanket trigger; "
                           "selection follows source ownership, suite ownership, and narrowed test inputs",
            "tree": ("real", win), "base": win_base,
            "argv": ["--repo", "{root}", *plan_out, "--base", win_base, "--head", win, "--event", "push",
                     "--arguments-file", "{out}/arguments"],
            "diff": (win_base, win, "file"),
        },
        {
            "name": "pr-feature-resolved",
            "description": "an 82-path feature commit with a deletion, as a pull request, printing the "
                           "resolved plan",
            "tree": ("real", feat), "base": feat_base,
            "argv": ["--repo", "{root}", *plan_out, "--base", feat_base, "--head", feat,
                     "--event", "pull_request", "--resolved-plan", "--arguments-file", "{out}/arguments"],
            "diff": (feat_base, feat, "file"),
        },
        {
            "name": "push-darkmatter-proven",
            "description": "the darkmatter fix pushed after its pull request proved it: Linux and macOS "
                           "are proven, Windows and WSL2 execute, Linux stays only as WSL2's archive "
                           "producer, and no Linux dependents check is planned",
            "tree": ("real", dm), "base": dm_base,
            "argv": ["--repo", "{root}", *plan_out, "--base", dm_base, "--head", dm, "--event", "push",
                     "--proven-event", "pull_request", "--arguments-file", "{out}/arguments"],
            "diff": (dm_base, dm, "file"),
        },
        {
            "name": "post-merge-full-recovery",
            "description": "`ci.yml`'s post-merge plan when the anchors cannot be read: every push "
                           "environment in full (api-failure), with the evidence authority paused",
            "tree": ("real", tip), "base": NULL, "authority": "paused",
            "argv": ["--repo", "{root}", *plan_out, "--base", NULL, "--head", tip, "--event", "push",
                     "--full-recovery-anchors", "api-failure"],
        },
        {
            "name": "post-merge-certified-anchor",
            "description": "a post-merge plan from coverage anchors, generation 11: Windows certified at "
                           "the tip's parent (its two-path diff only), the other three environments in "
                           "full; the fixed verifier blocks nothing, so Windows' covered cells are inherited",
            "tree": ("real", tip), "base": NULL, "authority": "r2",
            "canned": {"evidence-client": fixed_verifier()},
            "argv": ["--repo", "{root}", "--plan-generation", "11", *plan_out, "--base", NULL, "--head", tip,
                     "--event", "push", "--anchors", "{out}/anchors.json"],
            "files": {"anchors.json": lambda context: dump(certified_anchors(context, tip, tip_parent))},
        },
        {
            "name": "post-merge-reopened-cell",
            "description": "the same anchored plan when the fixed verifier reports a qualifying failure "
                           "for one inherited Windows cell: that cell is reopened and executes",
            "tree": ("real", tip), "base": NULL, "authority": "r2",
            "canned": {"evidence-client": fixed_verifier([
                {"package": "biscuit-file", "environment": "windows-latest", "gate": "L1",
                 "reason": "failure: a qualifying windows-latest run of biscuit-file L1 failed at these inputs"},
            ])},
            "argv": ["--repo", "{root}", "--plan-generation", "11", *plan_out, "--base", NULL, "--head", tip,
                     "--event", "push", "--anchors", "{out}/anchors.json"],
            "files": {"anchors.json": lambda context: dump(certified_anchors(context, tip, tip_parent))},
        },
        {
            "name": "dispatch-full",
            "description": "a manual full dispatch (`ci.yml`'s promotion form): the whole workspace",
            "tree": ("real", tip), "base": NULL,
            "argv": ["--repo", "{root}", "--all", "--resolved-plan", "--base", NULL, "--head", tip, *plan_out],
        },
        {
            "name": "seed-windows-wsl2",
            "description": "`just ci-seed`'s request: the whole workspace on Windows and WSL2, Linux "
                           "joining cell-less as WSL2's producer",
            "tree": ("real", tip), "base": NULL,
            "argv": ["--repo", "{root}", "--all", "--environment", "windows-latest", "--environment",
                     "wsl2-ubuntu", "--resolved-plan", "--base", NULL, "--head", tip, *plan_out],
        },
        {
            "name": "release-readiness",
            "description": "`release-publication.yml`'s readiness plan for two candidates, one of them "
                           "not enabled for release",
            "tree": ("real", tip), "base": NULL,
            "argv": ["--repo", "{root}", "--release-packages-file", "{out}/release-packages.json",
                     "--head", tip, *plan_out],
            "files": {"release-packages.json": lambda context: json.dumps(
                {"kind": "release_packages", "schema_version": 1,
                 "packages": ["evidence-client-cli", "sniff"]}, separators=(",", ":")).encode()},
        },
        {
            "name": "release-guard-rejected",
            "description": "a push with a verified forge comparison whose trusted guard rejects the "
                           "release edit: the comparison is recorded and selection stays ordinary",
            "tree": ("real", tip), "base": tip_parent,
            "canned": {"release-guard": [{"argv_prefix": ["release-guard", "check"], "returncode": 1,
                                          "stdout": json.dumps(guard_verdict(tip_parent, tip, "rejected"))}]},
            "argv": ["--repo", "{root}", "--release-comparison", "{out}/comparison.json",
                     "--release-guard", "release-guard", *plan_out, "--base", tip_parent, "--head", tip,
                     "--event", "push"],
            "files": {"comparison.json": lambda context: dump(comparison_document(tip_parent, tip))},
        },
        {
            "name": "release-guard-error",
            "description": "the same comparison when the guard fails: the comparison is unavailable and "
                           "selection stays ordinary",
            "tree": ("real", tip), "base": tip_parent,
            "canned": {"release-guard": [{"argv_prefix": ["release-guard", "check"], "returncode": 2,
                                          "stdout": "", "stderr": "release-guard: cannot read the base"}]},
            "argv": ["--repo", "{root}", "--release-comparison", "{out}/comparison.json",
                     "--release-guard", "release-guard", *plan_out, "--base", tip_parent, "--head", tip,
                     "--event", "push"],
            "files": {"comparison.json": lambda context: dump(comparison_document(tip_parent, tip))},
        },
        {
            "name": "apply-hook-evidence",
            "description": "the hook's evidence overlay on the documents pull request's carried plan: "
                           "two verified passes and one coded rejection; nothing is read from the checkout",
            "tree": ("real", docs), "base": docs_base,
            "argv": ["--repo", "{root}", "--apply-to", "{out}/carried.json", "--accepted-cells",
                     "{out}/accepted.json", "--evidence-rejections", "{out}/rejected.json",
                     "--resolved-plan", *plan_out],
            "files": {
                "carried.json": lambda context: (CASES_DIRECTORY / "pr-docs-hook" / "plan.json").read_bytes(),
                "accepted.json": lambda context: json.dumps(accepted_for(context)).encode(),
                "rejected.json": lambda context: json.dumps(
                    ["tree-mismatch: windows-latest evidence for a cell names another tree"]).encode(),
            },
        },
        {
            "name": "refuse-environment-without-all",
            "description": "a seed request without --all is a usage error: exit 2, no plan",
            "tree": ("real", tip), "base": NULL,
            "argv": ["--repo", "{root}", "--environment", "windows-latest", "--resolved-plan",
                     "--head", tip, *plan_out],
        },
        {
            "name": "refuse-malformed-anchors",
            "description": "an anchor document naming one environment twice stops planning: exit 1, no plan",
            "tree": ("real", tip), "base": NULL, "authority": "paused",
            "argv": ["--repo", "{root}", *plan_out, "--base", NULL, "--head", tip, "--event", "push",
                     "--anchors", "{out}/anchors.json"],
            "files": {"anchors.json": lambda context: dump({"schema_version": 1, "anchors": [
                {"environment": "wsl2-ubuntu", "mode": "full", "anchor": None, "reason": "bootstrap-no-run",
                 "source": {"kind": "none", "run_id": None, "head": None}, "covered_cells": None}] * 2})},
        },
        {
            "name": "a816f1447-proven-push",
            "description": "the a816f1447 regression, repaired: a changed library with an unchanged direct "
                           "consumer and no example or bench target, on a push its pull request proved. "
                           "No Linux dependents check; Windows and WSL2 execute; Linux is WSL2's "
                           "archive-only producer",
            "tree": ("synthetic", None),
            "argv": ["--repo", "{root}", *plan_out, "--base", "{base}", "--head", "{head}", "--event",
                     "push", "--proven-event", "pull_request", "--arguments-file", "{out}/arguments"],
            "diff": ("{base}", "{head}", "file"),
        },
        {
            "name": "a816f1447-unproven-push",
            "description": "the same push without pull-request proof: exactly one Linux check cell "
                           "compiles the unchanged consumer",
            "tree": ("synthetic", None),
            "argv": ["--repo", "{root}", *plan_out, "--base", "{base}", "--head", "{head}", "--event",
                     "push", "--arguments-file", "{out}/arguments"],
            "diff": ("{base}", "{head}", "file"),
        },
    ]


# ---------------------------------------------------------------------------
# Blobs and case records
# ---------------------------------------------------------------------------


def put_blob(data: bytes) -> str:
    digest = sha256(data)
    BLOBS_DIRECTORY.mkdir(parents=True, exist_ok=True)
    target = BLOBS_DIRECTORY / digest
    if not target.exists():
        target.write_bytes(data)
    return digest


def get_blob(digest: str) -> bytes:
    data = (BLOBS_DIRECTORY / digest).read_bytes()
    if sha256(data) != digest:
        raise SystemExit(f"blob {digest} is corrupt")
    return data


def decoded(value: dict[str, str]) -> bytes:
    return value["text"].encode("utf-8") if "text" in value else base64.b64decode(value["base64"])


def harness(spec: dict[str, Any], scratch: Path) -> dict[str, Any]:
    spec_path = scratch / "spec.json"
    spec_path.write_text(json.dumps(spec), encoding="utf-8")
    completed = subprocess.run([sys.executable, "-I", str(HERE / "harness.py"), str(spec_path)],
                               capture_output=True, text=True)
    if completed.returncode != 0:
        raise SystemExit(f"harness failed for {spec['argv'][:6]}:\n{completed.stderr}")
    return json.loads(Path(spec["result"]).read_text(encoding="utf-8"))


def environment_for(case: dict[str, Any], scratch: Path) -> dict[str, str]:
    cargo_home = scratch / "cargo-home"
    cargo_home.mkdir(exist_ok=True)
    environment = {
        **PINNED_ENVIRONMENT,
        "PATH": os.environ.get("PATH", "/usr/bin:/bin"),
        "HOME": os.environ.get("HOME", "/tmp"),
        "CARGO_HOME": str(cargo_home),
        "BISCUIT_CI_BUILD_BIN": str(REPO_ROOT / "target" / "debug" / "ci-build"),
    }
    for name in ("RUSTUP_HOME", "RUSTUP_TOOLCHAIN"):
        if name in os.environ:
            environment[name] = os.environ[name]
    if "authority" in case:
        environment["BISCUIT_CI_EVIDENCE_AUTHORITY"] = case["authority"]
    return environment


def capture_case(case: dict[str, Any], context: Context) -> dict[str, Any]:
    scratch = SANDBOX_ROOT / case["name"]
    if scratch.exists():
        shutil.rmtree(scratch)
    scratch.mkdir(parents=True)
    out = scratch / "out"
    out.mkdir()
    kind, head = case["tree"]
    if kind == "real":
        root, placeholders = real_sandbox(head, scratch / "root")
        substitutions: dict[str, str] = {}
    else:
        root, placeholders, base, head = synthetic_sandbox(scratch / "root")
        substitutions = {"{base}": base, "{head}": head}
    argv = [substitutions.get(part, part) for part in case["argv"]]
    files = {name: build(context) for name, build in case.get("files", {}).items()}
    lists = None
    if "diff" in case:
        base_rev, head_rev, form = (substitutions.get(part, part) for part in case["diff"])
        changed, deleted, renamed = name_status(root, base_rev, head_rev)
        lists = {"changed": changed, "deleted": deleted, "renamed_from": renamed}
        if form == "file":
            files["arguments"] = arguments_tail(changed, deleted, renamed)
        else:
            argv += [arg for path in deleted for arg in ("--deleted", path)]
            argv += [arg for path in renamed for arg in ("--renamed-from", path)]
            argv += ["--", *changed]
    for name, data in files.items():
        (out / name).write_bytes(data)
    environment = environment_for(case, scratch)
    spec = {
        "mode": "record", "repo": str(REPO_ROOT), "root": str(root), "out": str(out),
        "result": str(scratch / "trace.json"), "argv": argv, "policy_date": POLICY_DATE,
        "environment": environment, "canned": case.get("canned", {}),
        "tools": {"ci-build": environment["BISCUIT_CI_BUILD_BIN"]},
    }
    trace = harness(spec, scratch)
    result = trace["result"]
    if result["harness_errors"]:
        raise SystemExit(f"{case['name']}: {result['harness_errors']}")
    touched = sorted(set(trace["files"]) & placeholders)
    if touched:
        raise SystemExit(f"{case['name']}: the planner read placeholder blob(s) {touched}")

    plan_path = out / "plan.json"
    plan = plan_path.read_bytes() if plan_path.exists() else None
    target = CASES_DIRECTORY / case["name"]
    if target.exists():
        shutil.rmtree(target)
    target.mkdir(parents=True)
    if plan is not None:
        (target / "plan.json").write_bytes(plan)
    (target / "stdout.json").write_text(result["stdout"], encoding="utf-8")
    record = {
        "name": case["name"],
        "description": case["description"],
        "tree": {"kind": kind, "head": head, "base": substitutions.get("{base}", case.get("base"))},
        "argv": argv,
        "policy_date": POLICY_DATE,
        "environment": {name: environment[name] for name in sorted(environment)
                        if name in PINNED_ENVIRONMENT or name == "BISCUIT_CI_EVIDENCE_AUTHORITY"},
        "canned": case.get("canned", {}),
        "argument_files": {name: put_blob(data) for name, data in sorted(files.items())},
        "path_lists": lists,
        "inputs": {"listings": trace["listings"], "stats": trace["stats"]},
        "tapes": [
            {"argv": tape["argv"], "cwd": tape["cwd"], "stdin": put_blob(decoded(tape["stdin"])),
             "returncode": tape["returncode"], "stdout": put_blob(decoded(tape["stdout"])),
             "stdout_text": "text" in tape["stdout"], "stderr": decoded(tape["stderr"]).decode("utf-8", "replace")}
            for tape in trace["tapes"]
        ],
        "expected": {
            "exit": result["exit"],
            "error": result["error"],
            "stderr": result["stderr"],
            "plan_sha256": sha256(plan) if plan is not None else None,
            "stdout_sha256": sha256(result["stdout"].encode("utf-8")),
        },
    }
    full_files = {path: decoded(value) for path, value in trace["files"].items()}
    needles = needles_for(lists, full_files)
    for level in MINIMIZATION_LEVELS:
        record["inputs"]["minimization"] = level
        record["inputs"]["files"] = {
            path: put_blob(minimized(path, data, needles, level)) for path, data in sorted(full_files.items())
        }
        with tempfile.TemporaryDirectory(prefix=f"ci-planner-minimize-{case['name']}-") as scratch:
            problems = replay(record, Path(scratch))
        if not problems:
            break
        print(f"  {case['name']}: {level} inputs do not reproduce the result: {problems}", file=sys.stderr)
    else:
        raise SystemExit(f"{case['name']}: the full inputs do not reproduce the result")
    (target / "case.json").write_bytes(dump(record))
    return record


# ---------------------------------------------------------------------------
# Minimization
# ---------------------------------------------------------------------------

#: How much of what the planner read a case stores, from least to most. Each
#: level is kept only when the planner, replayed over it, reproduces the
#: result it gave over the real checkout; otherwise the next level is tried.
MINIMIZATION_LEVELS = ("structure", "markdown", "none")


def minimized(path: str, data: bytes, needles: frozenset[str], level: str) -> bytes:
    """The bytes a case stores for one file the planner read.

    `markdown` keeps only a Markdown file's `::file` lines, the one thing
    the planner reads it for. `structure` also reduces a Rust file that holds
    no literal the test-input search could match (`needles`) and no indented
    module declaration to its module declarations, the attribute lines above
    them, and its test markers: what the module walk and `package_has_tests`
    read of a file the scanner never tokenizes. Everything else is kept.
    """
    sys.path.insert(0, str(REPO_ROOT / "scripts" / "ci"))
    import affected_scope  # noqa: PLC0415
    import test_inputs  # noqa: PLC0415

    if level == "none" or not is_text(data):
        return data
    text = data.decode("utf-8")
    if path.endswith(".md"):
        kept = [line for line in text.splitlines(keepends=True) if test_inputs._TRANSCLUSION.match(line)]
        return "".join(kept).encode("utf-8")
    if level != "structure" or not path.endswith(".rs"):
        return data
    if not needles.isdisjoint(test_inputs._literal_tails(text)):
        return data
    modules = test_inputs._module_lines(text)
    if any(match.group("indent") for match in modules):
        return data
    lines = text.splitlines(keepends=True)
    keep: set[int] = set()
    starts = [0]
    for line in lines:
        starts.append(starts[-1] + len(line))
    for match in modules:
        index = next(i for i in range(len(lines)) if starts[i] <= match.start() < starts[i + 1])
        last = next(i for i in range(index, len(lines)) if match.end() <= starts[i + 1])
        keep.update(range(index, last + 1))
        cursor = index - 1
        while cursor >= 0 and lines[cursor].strip().startswith("#["):
            keep.add(cursor)
            cursor -= 1
    for index, line in enumerate(lines):
        if affected_scope._TEST_MARKER.search(line):
            keep.add(index)
    return "".join(lines[i] for i in sorted(keep)).encode("utf-8")


def needles_for(lists: dict[str, list[str]] | None, files: dict[str, bytes]) -> frozenset[str]:
    """A superset of the needles the test-input search looked for in this run.

    The candidates are every changed, deleted, and renamed-away path (the
    planner searches a subset of them) and every recorded Markdown document
    that transcludes one, directly or through another document.
    """
    sys.path.insert(0, str(REPO_ROOT / "scripts" / "ci"))
    import test_inputs  # noqa: PLC0415

    import affected_scope  # noqa: PLC0415
    from pathlib import PurePosixPath  # noqa: PLC0415

    manifests = b"".join(data for path, data in files.items() if path.endswith("Cargo.toml"))
    paths = sorted(
        path for path in {path for values in (lists or {}).values() for path in values}
        if not path.startswith(affected_scope.INTERNAL_PROMPT_PREFIXES)
        and (not affected_scope.is_package_source_path(PurePosixPath(path)) or path.encode() in manifests)
    )
    if not paths:
        return frozenset()
    documents = sorted(path for path in files if path.endswith(".md"))

    def read(path: str) -> str | None:
        data = files.get(path)
        return data.decode("utf-8", "replace") if data is not None else None

    reached = test_inputs.transcluding_documents(paths, documents, read)
    return frozenset(test_inputs._Matcher([*paths, *sorted(reached)]).needles)


# ---------------------------------------------------------------------------
# Replay
# ---------------------------------------------------------------------------


#: Appended to every frozen `release-plz.toml` a replay materializes. The
#: corpus was frozen before `ci-planner-cli` joined the release allowlist
#: (`release_path.APPROVED_RELEASE_SET`), and the planner requires the enabled
#: set to equal today's allowlist exactly, so without it every frozen
#: configuration is refused. No case names the planner as a release
#: candidate, so the frozen plans do not move. The Rust replay appends the
#: same bytes (`RELEASE_ALLOWLIST_AMENDMENT` in `lib/tests/l1/reference.rs`).
RELEASE_ALLOWLIST_AMENDMENT = b'\n[[package]]\nname = "ci-planner-cli"\nrelease = true\n'


def materialize(record: dict[str, Any], root: Path) -> None:
    """The sandbox a replay plans: exactly what the planner observed, nothing else.

    Listed and stat'd entries that were never read are empty files, which is
    all the planner learned about them. The one change to a recorded file is
    `RELEASE_ALLOWLIST_AMENDMENT`.
    """
    inputs = record["inputs"]
    kinds: dict[str, str] = {}
    for directory, entries in inputs["listings"].items():
        kinds[directory] = "dir"
        for name, kind in entries:
            kinds[name if directory == "." else f"{directory}/{name}"] = kind
    for path, kind in inputs["stats"].items():
        kinds.setdefault(path, kind)
    for path in inputs["files"]:
        kinds[path] = "file"
    root.mkdir(parents=True, exist_ok=True)
    for path, kind in sorted(kinds.items()):
        target = root / path
        if kind == "dir":
            target.mkdir(parents=True, exist_ok=True)
        elif kind == "file":
            target.parent.mkdir(parents=True, exist_ok=True)
            data = get_blob(inputs["files"][path]) if path in inputs["files"] else b""
            if path == "release-plz.toml" and path in inputs["files"]:
                data += RELEASE_ALLOWLIST_AMENDMENT
            target.write_bytes(data)
        elif kind == "dangling":
            target.parent.mkdir(parents=True, exist_ok=True)
            os.symlink("missing-target", target)


def replay(record: dict[str, Any], scratch: Path) -> list[str]:
    """Every difference between today's Python and the frozen result of `record`."""
    root, out = scratch / "root", scratch / "out"
    materialize(record, root)
    out.mkdir(parents=True, exist_ok=True)
    for name, digest in record["argument_files"].items():
        (out / name).write_bytes(get_blob(digest))
    environment = dict(record["environment"])
    environment.update({"PATH": "/nonexistent", "HOME": str(scratch / "home"),
                        "CARGO_HOME": str(scratch / "cargo-home")})
    tool = "{repo}/target/debug/ci-build"
    environment["BISCUIT_CI_BUILD_BIN"] = tool.replace("{repo}", str(REPO_ROOT))
    tapes = [
        {"argv": tape["argv"], "cwd": tape["cwd"], "stdin_sha256": tape["stdin"],
         "returncode": tape["returncode"],
         "stdout": ({"text": get_blob(tape["stdout"]).decode("utf-8")} if tape["stdout_text"]
                    else {"base64": base64.b64encode(get_blob(tape["stdout"])).decode("ascii")}),
         "stderr": {"text": tape["stderr"]}}
        for tape in record["tapes"]
    ]
    spec = {
        "mode": "replay", "repo": str(REPO_ROOT), "root": str(root), "out": str(out),
        "result": str(scratch / "result.json"), "argv": record["argv"], "policy_date": record["policy_date"],
        "environment": environment, "canned": record["canned"], "tapes": tapes,
        "recorded_files": sorted(record["inputs"]["files"]),
        "tools": {"ci-build": environment["BISCUIT_CI_BUILD_BIN"]},
    }
    result = harness(spec, scratch)["result"]
    expected = record["expected"]
    problems = [f"harness: {problem}" for problem in result["harness_errors"]]
    if result["exit"] != expected["exit"]:
        problems.append(f"exit {result['exit']}, expected {expected['exit']}")
    if result["error"] != expected["error"]:
        problems.append(f"error {result['error']!r}, expected {expected['error']!r}")
    if sha256(result["stdout"].encode("utf-8")) != expected["stdout_sha256"]:
        problems.append("stdout differs from stdout.json")
    plan_path = out / "plan.json"
    plan = plan_path.read_bytes() if plan_path.exists() else None
    if (sha256(plan) if plan is not None else None) != expected["plan_sha256"]:
        problems.append("plan.json differs from the frozen plan")
    return problems


def check(names: list[str] | None = None) -> dict[str, list[str]]:
    """`{case: differences}` for every frozen case (or the named ones)."""
    manifest = json.loads((HERE / "manifest.json").read_text(encoding="utf-8"))
    differences: dict[str, list[str]] = {}
    for entry in manifest["cases"]:
        if names and entry["name"] not in names:
            continue
        case_bytes = (CASES_DIRECTORY / entry["name"] / "case.json").read_bytes()
        if sha256(case_bytes) != entry["case_sha256"]:
            differences[entry["name"]] = ["case.json differs from the manifest's digest"]
            continue
        with tempfile.TemporaryDirectory(prefix=f"ci-planner-replay-{entry['name']}-") as scratch:
            differences[entry["name"]] = replay(json.loads(case_bytes), Path(scratch))
    return differences


# ---------------------------------------------------------------------------
# Manifest
# ---------------------------------------------------------------------------


def reference_identity() -> dict[str, Any]:
    """The planner code and policy the corpus froze, by digest, and the tree they sit on.

    The working tree may carry uncommitted planner edits, so each file is
    named by the Git blob id and SHA-256 of its bytes as read, not by HEAD.
    """
    files = {}
    for path in REFERENCE_FILES:
        data = (REPO_ROOT / path).read_bytes()
        blob = git(REPO_ROOT, "hash-object", "--stdin", data=data)
        files[path] = {"git_blob": blob, "sha256": sha256(data)}
    status = git(REPO_ROOT, "status", "--porcelain", "--", *REFERENCE_FILES)
    sys.path.insert(0, str(REPO_ROOT / "scripts" / "ci"))
    import schema  # noqa: PLC0415

    return {
        "head": git(REPO_ROOT, "rev-parse", "HEAD"),
        "handoff": full(HANDOFF),
        "uncommitted_reference_files": sorted(line.split(maxsplit=1)[1] for line in status.splitlines()),
        "files": files,
        "resolved_plan_version": schema.RESOLVED_PLAN_SCHEMA_VERSION,
        "readable_plan_versions": list(schema.READABLE_PLAN_SCHEMA_VERSIONS),
        "evidence_client_version": evidence_client_version(),
    }


def evidence_client_version() -> str:
    for line in (REPO_ROOT / "evidence-client" / "lib" / "Cargo.toml").read_text(encoding="utf-8").splitlines():
        if line.startswith("version"):
            return line.split("=", 1)[1].strip().strip('"')
    raise SystemExit("evidence-client/lib/Cargo.toml declares no version")


def write_manifest(records: list[dict[str, Any]]) -> None:
    referenced: set[str] = set()
    for record in records:
        referenced |= set(record["argument_files"].values())
        referenced |= set(record["inputs"]["files"].values())
        for tape in record["tapes"]:
            referenced |= {tape["stdin"], tape["stdout"]}
    for blob in BLOBS_DIRECTORY.iterdir():
        if blob.name not in referenced:
            blob.unlink()
    manifest = {
        "kind": "planner_reference_corpus",
        "schema_version": 1,
        "generator": GENERATOR,
        "reference": reference_identity(),
        "policy_date": POLICY_DATE,
        "cases": [
            {
                "name": record["name"],
                "case_sha256": sha256((CASES_DIRECTORY / record["name"] / "case.json").read_bytes()),
                "plan_sha256": record["expected"]["plan_sha256"],
                "stdout_sha256": record["expected"]["stdout_sha256"],
                "exit": record["expected"]["exit"],
            }
            for record in records
        ],
    }
    (HERE / "manifest.json").write_bytes(dump(manifest))


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--check", action="store_true", help="replay the frozen cases; exit 1 on a difference")
    parser.add_argument("--case", action="append", default=[], metavar="NAME", help="limit to this case")
    args = parser.parse_args()
    if args.check:
        differences = check(args.case or None)
        failed = {name: problems for name, problems in differences.items() if problems}
        for name, problems in differences.items():
            print(f"{'FAIL' if problems else 'ok  '} {name}")
            for problem in problems:
                print(f"     {problem}")
        return 1 if failed else 0

    import fcntl  # noqa: PLC0415  (capture is POSIX-only; replay imports this module anywhere)

    SANDBOX_ROOT.mkdir(parents=True, exist_ok=True)
    with open(SANDBOX_ROOT / ".lock", "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        context = Context()
        table = case_table()
        records = []
        for case in table:
            existing = CASES_DIRECTORY / case["name"] / "case.json"
            if args.case and case["name"] not in args.case:
                if existing.exists():
                    records.append(json.loads(existing.read_text(encoding="utf-8")))
                continue
            print(f"capture {case['name']}", file=sys.stderr)
            records.append(capture_case(case, context))
        known = {case["name"] for case in table}
        for stale in CASES_DIRECTORY.iterdir():
            if stale.name not in known:
                shutil.rmtree(stale)
        write_manifest(records)
    return 0


if __name__ == "__main__":
    sys.exit(main())
