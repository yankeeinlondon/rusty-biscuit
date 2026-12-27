#!/usr/bin/env python3
"""Plan the recorded example change on top of this checkout.

`change.patch` holds the changes one real branch made: test code, Just files,
prompts, documents, and a helper script, with no shipped source. This script
applies it to the working files in a temporary repository, asks the planner
what a pull request with that change must run, and compares the cells with
`case.json`. The checkout, its index, and its refs are never written; the
temporary repository borrows the checkout's objects and keeps its own.

    just example-replay            # from ci-planner/
    just example-replay --record   # rewrite case.json from the result

A cell that differs after a real change to the planner or to a test's inputs is
expected: read the differences, then record again. `case.json` also records the
trees and the date it was made from; those are history and are not compared.

`BISCUIT_CI_PLANNER` names a planner binary to use instead of building one.

Exit status: 0 when the cells match and every expectation holds, 1 otherwise.
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import tempfile
from datetime import datetime, timezone
from pathlib import Path

FIXTURE = Path(__file__).resolve().parent
ROOT = FIXTURE.parents[3]
sys.path.insert(0, str(ROOT / "scripts" / "ci"))

import diff_scope  # noqa: E402

#: The fixture is left out of the tree it is applied to: a recorded base tree
#: that contained `case.json` could never name itself.
FIXTURE_PATH = FIXTURE.relative_to(ROOT).as_posix()

CLEAN_ACTION_TEST = "agent_errors_check::fleet_clean_action_requires_explicit_clean_status"

SOURCE = {
    "branch": "fix/schematic-improvements",
    "from": "58534ef5a",
    "to": "23bf50dd0",
    "applied-to": "d16b27b5d",
}

EXCLUDED = {
    "CLAUDE.md": "rewritten since, so the branch's edit no longer applies",
    "scripts/ci/affected_scope.py": "the Python planner is retired",
    "scripts/ci/test_affected_scope.py": "the Python planner is retired",
}


class ReplayError(Exception):
    """The example could not be applied or planned."""


def run(arguments: list[str], *, cwd: Path, env: dict[str, str], show_stderr: bool = False) -> bytes:
    done = subprocess.run(arguments, cwd=cwd, env=env, capture_output=True, check=False)
    if done.returncode != 0:
        detail = done.stderr.decode(errors="replace").strip()
        raise ReplayError(f"`{' '.join(arguments[:4])} …` exited {done.returncode}:\n{detail}")
    if show_stderr:
        sys.stderr.buffer.write(done.stderr)
    return done.stdout


def environment() -> dict[str, str]:
    """The caller's environment without the Git variables a hook would set."""
    env = {name: value for name, value in os.environ.items() if not name.startswith("GIT_")}
    env["GIT_TERMINAL_PROMPT"] = "0"
    for role in ("AUTHOR", "COMMITTER"):
        env[f"GIT_{role}_NAME"] = "example"
        env[f"GIT_{role}_EMAIL"] = "example@example.invalid"
        env[f"GIT_{role}_DATE"] = "2000-01-01T00:00:00Z"
    return env


def text(output: bytes) -> str:
    return output.decode().strip()


def working_tree(scratch: Path, env: dict[str, str]) -> tuple[Path, str]:
    """A repository holding the working files, uncommitted changes included, as one tree."""
    objects = Path(text(run(["git", "rev-parse", "--path-format=absolute", "--git-path", "objects"], cwd=ROOT, env=env)))
    repository = scratch / "repository"
    run(["git", "init", "--quiet", str(repository)], cwd=scratch, env=env)
    alternates = repository / ".git" / "objects" / "info" / "alternates"
    alternates.write_text(f"{objects.as_posix()}\n", encoding="utf-8", newline="\n")

    index = scratch / "index"
    index.write_bytes(
        Path(text(run(["git", "rev-parse", "--path-format=absolute", "--git-path", "index"], cwd=ROOT, env=env))).read_bytes()
    )
    capture = {
        **env,
        "GIT_INDEX_FILE": str(index),
        "GIT_OBJECT_DIRECTORY": str(repository / ".git" / "objects"),
        "GIT_ALTERNATE_OBJECT_DIRECTORIES": str(objects),
    }
    run(["git", "add", "--all"], cwd=ROOT, env=capture)
    run(["git", "rm", "-r", "--quiet", "--cached", "--ignore-unmatch", "--", FIXTURE_PATH], cwd=ROOT, env=capture)
    return repository, text(run(["git", "write-tree"], cwd=ROOT, env=capture))


def apply_change(repository: Path, base_tree: str, env: dict[str, str]) -> tuple[str, str, str]:
    """Commit both sides and check the change out: `(base, head, resulting tree)`."""
    base = text(run(["git", "commit-tree", base_tree, "-m", "base"], cwd=repository, env=env))
    run(["git", "reset", "--hard", "--quiet", base], cwd=repository, env=env)
    run(["git", "apply", "--3way", "--index", str(FIXTURE / "change.patch")], cwd=repository, env=env)
    tree = text(run(["git", "write-tree"], cwd=repository, env=env))
    head = text(run(["git", "commit-tree", tree, "-p", base, "-m", "example"], cwd=repository, env=env))
    run(["git", "reset", "--hard", "--quiet", head], cwd=repository, env=env)
    return base, head, tree


def plan(repository: Path, scratch: Path, base: str, head: str, env: dict[str, str]) -> dict:
    """The pull-request plan, with no evidence and no execution ban."""
    env = {name: value for name, value in env.items() if name != "BISCUIT_CI_CONSTRAINTS_DIR"}
    names = run(["git", "diff", "--name-status", "-z", "-M", base, head], cwd=repository, env=env)
    changed, deleted, renamed_from = diff_scope.parse_name_status(names)
    tail = scratch / "arguments"
    tail.write_bytes(diff_scope.arguments(changed, deleted, renamed_from))
    out = scratch / "plan.json"
    run(
        ["bash", str(ROOT / "scripts" / "ci" / "ci-planner.sh"), "calc", "select", "--repo", str(repository)]
        + ["--base", base, "--head", head, "--event", "pull_request", "--resolved-plan"]
        + ["--plan-out", str(out), "--arguments-file", str(tail)],
        cwd=ROOT,
        env=env,
        show_stderr=True,
    )
    return json.loads(out.read_text(encoding="utf-8"))


def key(cell: dict) -> str:
    return f"{cell['package']} | {cell['environment']} | {cell['gate']}"


def runs(cell: dict) -> object:
    """What the cell runs, in terms that survive an unrelated edit of a line number."""
    if cell.get("companions_only"):
        return {"only": sorted(companion["name"] for companion in cell["companions"])}
    if cell.get("selectors"):
        return [
            item["binary_id"] if item["match"] == "binary" else f"{item['binary_id']} {item['test']}"
            for item in cell["selectors"]
        ]
    return "all"


def outcome(resolved: dict) -> dict:
    """The three cell groups `case.json` records, keyed and sorted."""
    cells = sorted(resolved["cells"], key=key)
    gaps = [cell for cell in cells if cell["state"] == "accepted-gap"]
    return {
        "required": [key(cell) for cell in cells],
        "executing": {key(cell): runs(cell) for cell in cells if cell["execution"] == "execute"},
        "accepted-gap": [key(cell) for cell in gaps],
    }


def unmet(resolved: dict) -> list[str]:
    """The expectations of the example this plan does not meet."""
    cells = resolved["cells"]
    named = {key(cell): cell for cell in cells}
    problems = []

    def forbid(why: str, found: list[dict]) -> None:
        problems.extend(f"{key(cell)}: {why}" for cell in found)

    forbid("only test code changed, so nothing needs a compile check", [c for c in cells if c["gate"] == "check"])
    forbid("no L2 test of claudine-gen changed", [c for c in cells if (c["package"], c["gate"]) == ("claudine-gen", "L2")])
    forbid("no browser test of darkmatter changed", [c for c in cells if (c["package"], c["gate"]) == ("darkmatter", "browser")])
    forbid("no schematic package changed", [c for c in cells if c["area"] == "schematic"])

    expected = [f"claudine-gen::l1 {CLEAN_ACTION_TEST}"]
    generated = [cell for cell in cells if (cell["package"], cell["gate"]) == ("claudine-gen", "L1")]
    if not generated:
        problems.append("claudine-gen | L1: its changed test is not planned")
    forbid(f"runs something other than `{CLEAN_ACTION_TEST}`", [c for c in generated if runs(c) != expected])

    for package, suite in (("repo-deps", "sync-recipe"), ("test-toolkit", "archive-path-guard")):
        lint = named.get(f"{package} | ubuntu-latest | lint")
        if lint is None:
            problems.append(f"{package} | ubuntu-latest | lint: the `{suite}` check is not planned")
        elif runs(lint) != {"only": [suite]}:
            problems.append(f"{key(lint)}: runs more than the `{suite}` check")
        forbid(
            "a descriptive edit started an owner suite",
            [c for c in cells if c["package"] == package and c["gate"] != "lint" and c.get("filter_kind") != "test-input"],
        )
    return problems


def differences(recorded: dict, found: dict) -> list[str]:
    lines = []
    for group in ("required", "executing", "accepted-gap"):
        before, after = recorded[group], found[group]
        lines.extend(f"{group}: {name} is recorded but not planned" for name in before if name not in after)
        lines.extend(f"{group}: {name} is planned but not recorded" for name in after if name not in before)
    for name, selection in recorded["executing"].items():
        now = found["executing"].get(name, selection)
        if now != selection:
            lines.append(f"executing: {name} runs {json.dumps(now)}, recorded {json.dumps(selection)}")
    return lines


def main() -> int:
    parser = argparse.ArgumentParser(prog="example-replay", description=__doc__.split("\n\n", 1)[0])
    parser.add_argument("--record", action="store_true", help="rewrite case.json from this result")
    parser.add_argument("--plan-out", type=Path, help="also write the resolved plan here")
    options = parser.parse_args()

    env = environment()
    with tempfile.TemporaryDirectory(prefix="ci-planner-example-") as directory:
        scratch = Path(directory).resolve()
        repository, base_tree = working_tree(scratch, env)
        base, head, tree = apply_change(repository, base_tree, env)
        resolved = plan(repository, scratch, base, head, env)
    if options.plan_out:
        options.plan_out.write_text(json.dumps(resolved, indent=1) + "\n", encoding="utf-8", newline="\n")

    found = outcome(resolved)
    for name, selection in found["executing"].items():
        count = f"{len(selection)} selector(s)" if isinstance(selection, list) else json.dumps(selection)
        print(f"{name}: {count}")
    print(
        f"{len(found['required'])} required, {len(found['executing'])} executing, "
        f"{len(found['accepted-gap'])} accepted gap(s)"
    )

    failures = unmet(resolved)
    case = FIXTURE / "case.json"
    if options.record and not failures:
        document = {
            "source": SOURCE,
            "excluded": EXCLUDED,
            "event": "pull_request",
            "policy-date": datetime.now(timezone.utc).date().isoformat(),
            "base-tree": base_tree,
            "resulting-tree": tree,
            "cells": found,
        }
        case.write_text(json.dumps(document, indent=2) + "\n", encoding="utf-8", newline="\n")
        print("recorded case.json")
    elif not options.record:
        failures += differences(json.loads(case.read_text(encoding="utf-8"))["cells"], found)
    for failure in failures:
        print(f"example-replay: {failure}", file=sys.stderr)
    return 1 if failures else 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except ReplayError as error:
        print(f"example-replay: {error}", file=sys.stderr)
        sys.exit(1)
