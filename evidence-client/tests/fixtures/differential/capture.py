#!/usr/bin/env python3
"""Freeze the Python verifier's decisions on this repository's real evidence.

Snapshots a bounded window of `main`'s history, the per-environment Git note
refs that annotate it, the report and proof bytes those notes cite that this
host still holds, and real resolved plans from `scripts/ci/affected_scope.py`,
then records what the Python verifier decides over them. The Rust test
`differential` (evidence-client/lib/tests/l1/differential.rs) rebuilds the
same repository, imports the notes with the client, and compares its own
decisions with these. See evidence-client/docs/differential.md.

    python3 -I evidence-client/tests/fixtures/differential/capture.py           # recapture from this repository
    python3 -I evidence-client/tests/fixtures/differential/capture.py --check   # replay today's Python on the fixture
    python3 -I evidence-client/tests/fixtures/differential/capture.py --report DIR  # assemble report.json

Standard library only, POSIX hosts only. Capture reads this repository's
objects and refs and the report directories its notes name; it never writes
a ref here, never fetches, and works under `/tmp/evidence-client-differential/`,
which it holds with a lock. The Python under `scripts/ci` is imported and
called, never edited.

Historical tool: the Python planner is retired, so capture (and `--check`) works only from a
checkout that still has `scripts/ci/affected_scope.py` (last present at
revision `41df3cce5`).
"""

from __future__ import annotations

import argparse
import fcntl
import hashlib
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any, Callable

HERE = Path(__file__).resolve().parent
REPO_ROOT = HERE.parents[3]
SCRIPTS = REPO_ROOT / "scripts" / "ci"
SANDBOX_ROOT = Path("/tmp/evidence-client-differential")
GENERATOR = "evidence-client/tests/fixtures/differential/capture.py"

REPOSITORY = "yankeeinlondon/rusty-biscuit"
ZERO = "0" * 40
FIXED_DATE = "2026-01-01T00:00:00Z"

#: `main`'s tip when the fixture was captured, and the oldest commit of the
#: window: every commit reachable from the tip and not from the bottom's
#: parents is kept, plus the boundary commits those parents are.
MAIN_TIP = "ffd10072203630f0e68f5b9e809dffc78be5c55e"
WINDOW_BOTTOM = "758c39850e70c631b3c564482b15a43746d3e168"

#: Each note ref as it stood at capture. Only notes on window commits are kept.
NOTE_TIPS = {
    "refs/notes/ci-local/macos-latest": "98c62c132505c92cae169d8f9e5779affc20ccff",
    "refs/notes/ci-local/windows-latest": "eb0e1f042ddd1220302fc9824cb6782e845c3514",
    "refs/notes/ci-local/wsl2-ubuntu": "accee6cdcef128e8959ec4154174af0149f6d500",
    "refs/notes/ci-remote/macos-latest": "26975266ef51c9a6b574b0e004a26ef1d67ab0f3",
    "refs/notes/ci-remote/windows-latest": "3a075bf6fc1c0109e9d9d075c0ad7d72b69a7aa2",
    "refs/notes/ci-remote/wsl2-ubuntu": "22db68ef22315c049a3269062b9900a42ba4ff18",
}

#: The changed files of the pull-request plans, in four groups: one source
#: file in each of eight package directories whose notes cover passes,
#: failures, retries, narrowed runs, rig proofs, and hosted artifacts. The
#: planner adds what they select (`test-toolkit`), so each plan stays the
#: planner's own. Groups keep each Rust scenario test within its time budget.
CHANGED_FILES = {
    "terminal": ("biscuit-file/cli/src/main.rs", "biscuit-terminal/cli/src/main.rs", "sniff/cli/src/main.rs"),
    "claudine": ("claudine/cli/src/main.rs",),
    "workspace": ("messenger/lib/src/lib.rs", "worktree/cli/src/main.rs"),
    "models": ("darkmatter/dmls/zed-dmls-cli/src/main.rs", "unchained-ai/model_id/src/lib.rs"),
}

#: One decision each. `plan` names how the plan was resolved at `head`:
#: `files` is `affected_scope.py` over the [`CHANGED_FILES`] group `files`,
#: as a pull request touching them gets; `schedule-anchors` is a nightly's
#: plan with full-scope anchors (no certified run exists), which
#: certifications are written over. A nightly plan covers the whole
#: workspace, so its Rust side evaluates the cells of `evaluate_like`'s
#: packages only, and the test requires the Python to have accepted and
#: blocked nothing outside them.
MERGE_146 = "8d7d5608479b0977d71071799abb0b720e3d4b98"
SCENARIOS = (
    *({"name": f"main-tip-{group}", "head": MAIN_TIP, "plan": "files", "files": group} for group in CHANGED_FILES),
    *({"name": f"merge-146-{group}", "head": MERGE_146, "plan": "files", "files": group} for group in CHANGED_FILES),
    {"name": "main-tip-nightly", "head": MAIN_TIP, "plan": "schedule-anchors", "evaluate_like": "main-tip-models"},
    {"name": "main-tip-pruned", "head": MAIN_TIP, "plan": "files", "files": "models", "pruned_reports": True},
)

#: The run a certification describes; any fixed values serve.
CERTIFICATION_RUN = {"run_id": 1000, "attempt": 1}

PINNED_ENVIRONMENT = {
    "GIT_AUTHOR_NAME": "CI Test",
    "GIT_AUTHOR_EMAIL": "ci@example.com",
    "GIT_AUTHOR_DATE": FIXED_DATE,
    "GIT_COMMITTER_NAME": "CI Test",
    "GIT_COMMITTER_EMAIL": "ci@example.com",
    "GIT_COMMITTER_DATE": FIXED_DATE,
    "GIT_CONFIG_NOSYSTEM": "1",
    "TZ": "UTC",
    "LC_ALL": "C.UTF-8",
    "PYTHONHASHSEED": "0",
}

MANAGED = ("manifest.json", "objects.pack", "python.json", "tapes.json")


def dump(document: Any) -> bytes:
    return (json.dumps(document, indent=2, sort_keys=True, ensure_ascii=False) + "\n").encode("utf-8")


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def run(args: list[str], cwd: Path | None = None, data: bytes | None = None, env: dict[str, str] | None = None,
        check: bool = True) -> bytes:
    result = subprocess.run(args, cwd=cwd, input=data, capture_output=True, env=env, timeout=600)
    if check and result.returncode != 0:
        raise SystemExit(f"{' '.join(args[:4])}…: {result.stderr.decode('utf-8', 'replace').strip()}")
    return result.stdout


def git(directory: Path, *args: str, data: bytes | None = None, env: dict[str, str] | None = None) -> str:
    return run(["git", "-C", str(directory), *args], data=data, env=env).decode("utf-8").strip()


def sandbox_environment(home: Path) -> dict[str, str]:
    env = {key: value for key, value in os.environ.items() if not key.startswith("GIT_")}
    env.update(PINNED_ENVIRONMENT)
    env["HOME"] = str(home)
    return env


# ---------------------------------------------------------------------------
# Capture: read the window from this repository
# ---------------------------------------------------------------------------


def window(repo: Path) -> tuple[list[str], list[str]]:
    """`(commits, boundary)`: the window's commits and the parents it cuts."""
    parents = git(repo, "rev-parse", f"{WINDOW_BOTTOM}^@").split()
    listing = git(repo, "rev-list", "--boundary", MAIN_TIP, "--not", *parents).split()
    commits = sorted(line for line in listing if not line.startswith("-"))
    boundary = sorted(line[1:] for line in listing if line.startswith("-"))
    return commits, boundary


def pinned_notes(repo: Path, commits: set[str]) -> dict[str, dict[str, str]]:
    """Each ref's notes on window commits: annotated commit -> note blob."""
    notes: dict[str, dict[str, str]] = {}
    for reference, tip in NOTE_TIPS.items():
        kept: dict[str, str] = {}
        for line in git(repo, "ls-tree", "-r", tip).splitlines():
            meta, path = line.split("\t", 1)
            commit = path.replace("/", "")
            if commit in commits:
                kept[commit] = meta.split()[2]
        notes[reference] = dict(sorted(kept.items()))
    return notes


def full_trees(repo: Path, commit: str) -> list[str]:
    root = git(repo, "rev-parse", f"{commit}^{{tree}}")
    listing = git(repo, "ls-tree", "-r", "-t", commit)
    return [root] + [line.split()[2] for line in listing.splitlines() if line.split()[1] == "tree"]


def just_blobs(repo: Path, commit: str) -> list[str]:
    """The root justfile and `just/*.just` blobs, which gate identities read."""
    found = []
    for line in git(repo, "ls-tree", "-r", "--full-tree", commit, "--", "justfile", "just").splitlines():
        meta, path = line.split("\t", 1)
        if path == "justfile" or (path.startswith("just/") and path.endswith(".just") and path.count("/") == 1):
            found.append(meta.split()[2])
    return found


def blob_at(repo: Path, commit: str, path: str) -> str:
    return git(repo, "rev-parse", f"{commit}:{path}")


def exported_tree(repo: Path, commit: str, into: Path) -> Path:
    """`commit`'s tree with today's `scripts/ci` over it, so the planner that
    resolves the plan is the one under comparison."""
    target = into / f"export-{commit[:12]}"
    if target.exists():
        return target
    target.mkdir(parents=True)
    archive = run(["git", "-C", str(repo), "archive", commit])
    run(["tar", "-x", "-C", str(target)], data=archive)
    shutil.rmtree(target / "scripts" / "ci")
    shutil.copytree(SCRIPTS, target / "scripts" / "ci", ignore=shutil.ignore_patterns("__pycache__"))
    return target


def resolve_plan(repo: Path, scenario: dict[str, Any], into: Path) -> bytes:
    """The canonical resolved plan `affected_scope.py` writes for `scenario`."""
    export = exported_tree(repo, scenario["head"], into)
    out = into / f"plan-{scenario['name']}.json"
    args = [sys.executable, "-I", "scripts/ci/affected_scope.py", "--head", scenario["head"], "--plan-out", str(out)]
    if scenario["plan"] == "files":
        args += list(CHANGED_FILES[scenario["files"]])
    elif scenario["plan"] == "schedule-anchors":
        anchors = into / f"anchors-{scenario['name']}.json"
        anchors.write_text(json.dumps(bootstrap_anchors(export)), encoding="utf-8")
        args += ["--anchors", str(anchors), "--event", "schedule"]
    else:
        raise SystemExit(f"unknown plan kind {scenario['plan']}")
    env = dict(os.environ, CARGO_NET_OFFLINE="true")
    run(args, cwd=export, env=env)
    return out.read_bytes()


def bootstrap_anchors(export: Path) -> dict[str, Any]:
    """`reuse_validation.resolve_anchors` when no nightly ever succeeded."""
    code = (
        "import json, sys\n"
        "sys.path.insert(0, 'scripts/ci')\n"
        "import reuse_validation\n"
        "table = json.load(open('.github/ci/environments.json'))['environments']\n"
        "doc = reuse_validation.resolve_anchors(%r, table, api=lambda e: {'workflow_runs': [], 'total_count': 0})\n"
        "print(json.dumps(doc))\n" % REPOSITORY
    )
    return json.loads(run([sys.executable, "-I", "-c", code], cwd=export))


def report_files(
    repo: Path, notes: dict[str, dict[str, str]], planned: set[str]
) -> tuple[dict[str, Any], list[tuple[str, Path]]]:
    """The report directories the notes name, which exist here, and the files
    they still hold; plus the files to store, as `(key, path)`.

    Only planned packages' files are stored: no other cell is compared, and
    the rest (some 15 MB) would only make the fixture large. A withheld file
    is listed under `withheld`, and both verifiers see it as gone."""
    directories: set[str] = set()
    named: set[str] = set()
    files: dict[str, str] = {}
    withheld: list[str] = []
    stored: list[tuple[str, Path]] = []
    for reference in sorted(notes):
        for blob in notes[reference].values():
            document = json.loads(git(repo, "cat-file", "blob", blob))
            for observation in document.get("observations") or []:
                producer = observation.get("producer") or {}
                directory = (producer.get("host") or {}).get("report_dir")
                if not isinstance(directory, str):
                    continue
                named.add(directory)
                local = Path(directory).expanduser()
                if not local.is_dir():
                    continue
                directories.add(directory)
                cell = observation["cell"]
                names = [report["path"] for report in observation.get("reports") or [] if report.get("store") == "host-dir"]
                if observation.get("proof"):
                    names += [f"{cell['package']}-{cell['gate']}.expected.json", f"{cell['package']}-{cell['gate']}.completion.json"]
                for name in names:
                    key = f"{directory}\n{name}"
                    path = local / name
                    if key in files or key in withheld or not path.is_file():
                        continue
                    if cell["package"] not in planned:
                        withheld.append(key)
                        continue
                    files[key] = ""
                    stored.append((key, path))
    return {
        "named": sorted(named),
        "directories": sorted(directories),
        "withheld": sorted(withheld),
        "files": files,
    }, stored


def planned_packages(plan: dict[str, Any]) -> set[str]:
    """A nightly plans every package; only the pull-request plans' packages
    are evaluated, so only theirs need report bytes."""
    if plan.get("coverage_anchors"):
        return set()
    return {cell["package"] for cell in plan["cells"]}


def merges(repo: Path) -> list[dict[str, Any]]:
    """`main`'s first-parent pull-request merges inside the window."""
    found = []
    for line in git(repo, "log", "--first-parent", "--format=%H %P", f"{WINDOW_BOTTOM}..{MAIN_TIP}").splitlines():
        fields = line.split()
        if len(fields) != 3:
            continue
        merge, before, head = fields
        subject = git(repo, "log", "-1", "--format=%s", merge)
        number = re.match(r"Merge pull request #(\d+) ", subject)
        if not number:
            continue
        found.append({
            "merge": merge, "before": before, "head": head, "number": int(number.group(1)),
            "tree": git(repo, "rev-parse", f"{merge}^{{tree}}"),
            "head_tree": git(repo, "rev-parse", f"{head}^{{tree}}"),
        })
    return sorted(found, key=lambda entry: entry["merge"])


def receipt_tape(entries: list[dict[str, Any]]) -> dict[str, Any]:
    """The GitHub answers whole-run reuse reads, as a pull request whose last
    run passed against `before` and uploaded its receipt would give them.

    The receipt names the tree the run tested (the pull request head's), so
    whether a merge reuses its run is decided by the real trees."""
    tape: dict[str, Any] = {}
    root = f"repos/{REPOSITORY}"
    for index, entry in enumerate(entries):
        run_id = 9000 + index
        name = f"ci-validation-v1-{entry['head_tree']}-{entry['before']}-{entry['head']}"
        expected = f"ci-validation-v1-{entry['tree']}-{entry['before']}-{entry['head']}"
        tape[f"{root}/commits/{entry['merge']}/pulls?per_page=100"] = [{
            "number": entry["number"], "merged_at": FIXED_DATE, "merge_commit_sha": entry["merge"],
            "base": {"ref": "main", "repo": {"full_name": REPOSITORY}}, "head": {"sha": entry["head"]},
        }]
        tape[f"{root}/actions/workflows/ci.yml/runs?event=pull_request&head_sha={entry['head']}&per_page=20"] = {
            "workflow_runs": [{
                "id": run_id, "event": "pull_request", "path": ".github/workflows/ci.yml",
                "head_sha": entry["head"], "repository": {"full_name": REPOSITORY},
                "status": "completed", "conclusion": "success",
            }],
        }
        tape[f"{root}/actions/runs/{run_id}/artifacts?name={expected}&per_page=100"] = {
            "artifacts": [{"name": name, "expired": False}],
        }
    return tape


def capture(out: Path, work: Path) -> None:
    repo = REPO_ROOT
    commits, boundary = window(repo)
    notes = pinned_notes(repo, set(commits))
    noted = sorted({commit for kept in notes.values() for commit in kept})
    tree_commits = sorted(set(noted) | {scenario["head"] for scenario in SCENARIOS})

    objects: set[str] = set(commits) | set(boundary)
    for commit in tree_commits:
        objects.update(full_trees(repo, commit))
        objects.update(just_blobs(repo, commit))
    objects.update(blob for kept in notes.values() for blob in kept.values())
    environments_blob = {scenario["name"]: blob_at(repo, scenario["head"], ".github/ci/environments.json") for scenario in SCENARIOS}
    objects.update(environments_blob.values())

    home = work / "home"
    home.mkdir(parents=True)
    staging = work / "staging"
    staging.mkdir()
    env = sandbox_environment(home)
    git(staging, "init", "-q", env=env)
    pack = run(["git", "-C", str(repo), "pack-objects", "--stdout"], data="".join(f"{oid}\n" for oid in sorted(objects)).encode())
    git(staging, "index-pack", "--stdin", data=pack, env=env)

    plans: dict[str, str] = {}
    for scenario in SCENARIOS:
        if scenario["name"] in plans:
            continue
        reuse = next((other for other in SCENARIOS if other["name"] in plans
                      and (other["head"], other["plan"], other.get("files")) == (scenario["head"], scenario["plan"], scenario.get("files"))), None)
        if reuse is not None:
            plans[scenario["name"]] = plans[reuse["name"]]
            continue
        plan = resolve_plan(repo, scenario, work)
        plans[scenario["name"]] = git(staging, "hash-object", "-w", "--stdin", data=plan, env=env)

    planned = set()
    for blob in set(plans.values()):
        plan = json.loads(git(staging, "cat-file", "blob", blob))
        planned.update(cell["package"] for cell in plan["cells"] if cell["package"] in planned_packages(plan))
    files, stored = report_files(repo, notes, planned)
    for key, path in stored:
        files["files"][key] = git(staging, "hash-object", "-w", "--", str(path), env=env)

    refs: dict[str, str] = {}
    for reference in sorted(notes):
        for commit, blob in notes[reference].items():
            git(staging, "notes", "--ref", reference, "add", "-f", "-C", blob, commit, env=env)
        if notes[reference]:
            refs[reference] = git(staging, "rev-parse", reference, env=env)
    refs["refs/heads/main"] = MAIN_TIP

    every = git(staging, "cat-file", "--batch-all-objects", "--batch-check=%(objectname)").split()
    packed = run(["git", "-C", str(staging), "pack-objects", "--stdout", "--threads=1"],
                 data="".join(f"{oid}\n" for oid in sorted(every)).encode())
    (out / "objects.pack").write_bytes(packed)

    found_merges = merges(repo)
    tape = receipt_tape(found_merges)
    (out / "tapes.json").write_bytes(dump({"schema": "differential-tapes/v1", "receipts": tape}))

    manifest = {
        "schema": "differential-fixture/v1",
        "generator": GENERATOR,
        "repository": REPOSITORY,
        "main_tip": MAIN_TIP,
        "window": {"bottom": WINDOW_BOTTOM, "commits": len(commits), "boundary": boundary},
        "note_tips": NOTE_TIPS,
        "refs": refs,
        "notes": notes,
        "objects": {"pack": "objects.pack", "sha256": sha256(packed), "count": len(every)},
        "scenarios": [
            {**scenario, "plan_blob": plans[scenario["name"]], "environments_blob": environments_blob[scenario["name"]],
             "pruned_reports": bool(scenario.get("pruned_reports")), "evaluate_like": scenario.get("evaluate_like"),
             "files": scenario.get("files")}
            for scenario in SCENARIOS
        ],
        "reports": {**files, "stored_packages": sorted(planned)},
        "merges": found_merges,
        "changed_files": {group: list(files) for group, files in CHANGED_FILES.items()},
        "certification_run": CERTIFICATION_RUN,
        "pinned_environment": PINNED_ENVIRONMENT,
        "sources": sources(),
    }
    (out / "manifest.json").write_bytes(dump(manifest))


def sources() -> dict[str, str]:
    """The Git blob id of every `scripts/ci` module the verifier imports."""
    code = (
        "import json, sys\n"
        f"sys.path.insert(0, {str(SCRIPTS)!r})\n"
        "import affected_scope, local_evidence, reuse_validation\n"
        f"root = {str(SCRIPTS) + os.sep!r}\n"
        "print(json.dumps(sorted(m.__file__ for m in list(sys.modules.values()) "
        "if (getattr(m, '__file__', None) or '').startswith(root))))\n"
    )
    found = {}
    for name in json.loads(run([sys.executable, "-I", "-c", code], cwd=SCRIPTS)):
        path = Path(name)
        data = path.read_bytes()
        found[path.name] = hashlib.sha1(b"blob %d\0" % len(data) + data).hexdigest()
    return found


# ---------------------------------------------------------------------------
# Replay: rebuild the repository and ask the Python
# ---------------------------------------------------------------------------


def rebuild(fixture: Path, work: Path) -> Path:
    """The fixture's repository, notes, and visible report files under `work`."""
    manifest = json.loads((fixture / "manifest.json").read_text(encoding="utf-8"))
    home = work / "home"
    home.mkdir(parents=True, exist_ok=True)
    repo = work / "repo"
    env = sandbox_environment(home)
    repo.mkdir()
    git(repo, "init", "-q", env=env)
    git(repo, "index-pack", "--stdin", data=(fixture / "objects.pack").read_bytes(), env=env)
    for reference, oid in sorted(manifest["refs"].items()):
        git(repo, "update-ref", reference, oid, env=env)
    (repo / ".git" / "shallow").write_text("".join(f"{oid}\n" for oid in manifest["window"]["boundary"]), encoding="utf-8")
    return repo


def directory_slot(directory: str) -> str:
    return hashlib.sha256(directory.encode("utf-8")).hexdigest()[:16]


def materialize_reports(fixture: Path, repo: Path, root: Path, pruned: bool) -> None:
    """Write each report directory and its retained files under `root`. A
    pruned view keeps the directories and drops every file, as when retention
    deleted the reports but not the run's directory."""
    manifest = json.loads((fixture / "manifest.json").read_text(encoding="utf-8"))
    reports = manifest["reports"]
    for directory in reports["directories"]:
        (root / directory_slot(directory)).mkdir(parents=True, exist_ok=True)
    if pruned:
        return
    for key, blob in reports["files"].items():
        directory, name = key.split("\n", 1)
        target = root / directory_slot(directory) / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(run(["git", "-C", str(repo), "cat-file", "blob", blob]))


def worker(fixture: Path, work: Path) -> int:
    """Runs in a child with `cwd` at the rebuilt repository; prints decisions."""
    sys.path.insert(0, str(SCRIPTS))
    import affected_scope  # noqa: PLC0415
    import local_evidence  # noqa: PLC0415
    import reuse_validation  # noqa: PLC0415

    manifest = json.loads((fixture / "manifest.json").read_text(encoding="utf-8"))
    named = set(manifest["reports"]["named"])
    view = {"root": work / "reports"}

    def rooted(*parts: Any) -> pathlib.Path:
        # Report directories are absolute paths on the hosts that wrote them.
        # Each one the notes name is redirected into the fixture's view, so
        # what is visible is what the fixture recorded, on any host.
        path = pathlib.Path(*parts)
        text = str(path)
        for directory in named:
            if text == directory or text.startswith(directory.rstrip("/") + "/"):
                return view["root"] / directory_slot(directory) / text[len(directory):].lstrip("/")
        return path

    local_evidence.Path = rooted  # type: ignore[assignment]
    decisions: dict[str, Any] = {}
    for scenario in manifest["scenarios"]:
        view["root"] = work / ("reports-pruned" if scenario["pruned_reports"] else "reports")
        plan_bytes = subprocess.run(["git", "cat-file", "blob", scenario["plan_blob"]], capture_output=True, check=True).stdout
        plan_path = work / f"plan-{scenario['name']}.json"
        plan_path.write_bytes(plan_bytes)
        plan = json.loads(plan_bytes)
        head = scenario["head"]
        accepted, rejections = local_evidence.verify_cells(str(plan_path), ZERO, head)
        blocked = local_evidence.blocking_evidence(plan, head)
        applied = affected_scope.apply_accepted_cells(plan, accepted, rejections)
        decision: dict[str, Any] = {
            "accepted": accepted,
            "rejections": rejections,
            "blocked": [[*key, why] for key, why in sorted(blocked.items())],
            "scope": [
                {"package": cell["package"], "environment": cell["environment"], "gate": cell["gate"],
                 "state": cell["state"], "execution": cell["execution"]}
                for cell in applied["cells"]
            ],
        }
        decision["identities"] = lookup_identities(local_evidence, manifest, scenario, plan)
        if plan.get("coverage_anchors"):
            table_bytes = subprocess.run(["git", "cat-file", "blob", scenario["environments_blob"]],
                                         capture_output=True, check=True).stdout
            table = json.loads(table_bytes)["environments"]
            tree = local_evidence.git("rev-parse", f"{head}^{{tree}}")
            areas = {entry["area"] for entry in applied["packages"] if entry["gates"]}
            decision["certifications"] = {
                anchor["environment"]: reuse_validation.certification_document(
                    applied, anchor["environment"], run_id=manifest["certification_run"]["run_id"],
                    attempt=manifest["certification_run"]["attempt"], head=head, tree=tree, table=table,
                    audits=(len(areas), len(areas)), gate_passed=True,
                )
                for anchor in plan["coverage_anchors"]
            }
        decisions[scenario["name"]] = decision

    tape = json.loads((fixture / "tapes.json").read_text(encoding="utf-8"))["receipts"]
    reuse = []
    for entry in manifest["merges"]:
        run_id, reason = reuse_validation.find_validation(
            REPOSITORY, entry["merge"], entry["before"], entry["tree"], api=lambda endpoint: tape[endpoint])
        reuse.append({"merge": entry["merge"], "run_id": run_id, "reason": reason})
    document = {"schema": "differential-python/v1", "scenarios": decisions, "whole_run_reuse": reuse}
    sys.stdout.buffer.write(dump(document))
    return 0


def lookup_identities(local_evidence: Any, manifest: dict[str, Any], scenario: dict[str, Any],
                      plan: dict[str, Any]) -> dict[str, Any]:
    """Per evaluated cell, the Python's own gate-input identity and tree at the
    head and at every noted commit holding an observation of that cell: what
    decides which evidence a lookup keyed by identity (or exact tree) can read.
    `identity` is `null` where the plan declares no closure for the package."""
    evaluated = scenario
    if scenario["evaluate_like"]:
        evaluated = next(other for other in manifest["scenarios"] if other["name"] == scenario["evaluate_like"])
        like = json.loads(subprocess.run(["git", "cat-file", "blob", evaluated["plan_blob"]],
                                         capture_output=True, check=True).stdout)
        packages = {cell["package"] for cell in like["cells"]}
    else:
        packages = {cell["package"] for cell in plan["cells"]}
    observed: dict[tuple[str, str, str], set[str]] = {}
    for reference, kept in manifest["notes"].items():
        environment = reference.rsplit("/", 1)[1]
        for commit, blob in kept.items():
            document = json.loads(subprocess.run(["git", "cat-file", "blob", blob], capture_output=True, check=True).stdout)
            for observation in document.get("observations") or []:
                cell = observation["cell"]
                observed.setdefault((cell["package"], environment, cell["gate"]), set()).add(commit)
    trees: dict[str, str] = {}

    def tree(commit: str) -> str:
        if commit not in trees:
            trees[commit] = local_evidence.git("rev-parse", f"{commit}^{{tree}}")
        return trees[commit]

    found: dict[str, Any] = {}
    for cell in plan["cells"]:
        if cell["package"] not in packages:
            continue
        key = (cell["package"], cell["environment"], cell["gate"])
        paths = local_evidence.cell_input_paths(plan, cell["package"], cell["gate"])

        def identity(commit: str) -> str | None:
            return None if paths is None else local_evidence.gate_input_identity(paths, commit, cell["gate"])

        found["/".join(key)] = {
            "head": {"identity": identity(scenario["head"]), "tree": tree(scenario["head"])},
            "commits": {commit: {"identity": identity(commit), "tree": tree(commit)} for commit in sorted(observed.get(key, ()))},
        }
    return found


def replay(fixture: Path, work: Path) -> bytes:
    repo = rebuild(fixture, work)
    materialize_reports(fixture, repo, work / "reports", pruned=False)
    materialize_reports(fixture, repo, work / "reports-pruned", pruned=True)
    env = sandbox_environment(work / "home")
    return run([sys.executable, "-I", str(Path(__file__).resolve()), "--worker", str(fixture), str(work)], cwd=repo, env=env)


# ---------------------------------------------------------------------------


def assemble_report(sections: Path) -> int:
    """`report.json` from the sections the `differential` tests wrote into
    `sections` (one `<section>.json` each), with totals over all of them."""
    found = {path.stem: json.loads(path.read_text(encoding="utf-8")) for path in sorted(sections.glob("*.json"))}
    if not found:
        raise SystemExit(f"{sections} holds no sections; run the differential tests with EVIDENCE_CLIENT_DIFFERENTIAL_OUT set")
    dimensions: dict[str, dict[str, int]] = {}
    for section in found.values():
        for name, counts in section["dimensions"].items():
            total = dimensions.setdefault(name, {"compared": 0, "agreed": 0, "expected": 0, "unexplained": 0})
            for field in total:
                total[field] += counts[field]
    report = {
        "schema": "differential-report/v1",
        "fixture": {
            "main_tip": MAIN_TIP,
            "manifest_sha256": sha256((HERE / "manifest.json").read_bytes()),
            "python_sha256": sha256((HERE / "python.json").read_bytes()),
        },
        "sections": found,
        "totals": {
            "dimensions": dimensions,
            "expected_changes": sum(len(section["expected_changes"]) for section in found.values()),
            "stale_expectations": sum(len(section["stale_expectations"]) for section in found.values()),
            "unexplained": sum(len(section["unexplained"]) for section in found.values()),
        },
    }
    (HERE / "report.json").write_bytes(dump(report))
    totals = report["totals"]
    print(f"report.json: {totals['unexplained']} unexplained, {totals['expected_changes']} expected changes, "
          f"{totals['stale_expectations']} stale expectations")
    return 1 if totals["unexplained"] or totals["stale_expectations"] else 0


def locked_sandbox() -> tuple[Any, Path]:
    SANDBOX_ROOT.mkdir(parents=True, exist_ok=True)
    lock = open(SANDBOX_ROOT / ".lock", "w")  # noqa: SIM115
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except OSError:
        raise SystemExit(f"{SANDBOX_ROOT} is in use by another capture") from None
    work = SANDBOX_ROOT / "work"
    if work.exists():
        shutil.rmtree(work)
    work.mkdir()
    return lock, work


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--check", action="store_true", help="replay today's Python on the fixture and compare")
    parser.add_argument("--report", metavar="DIR", help="assemble report.json from the sections in DIR")
    parser.add_argument("--worker", nargs=2, metavar=("FIXTURE", "WORK"), help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.worker:
        return worker(Path(args.worker[0]), Path(args.worker[1]))
    if args.report:
        return assemble_report(Path(args.report))
    if os.name != "posix":
        raise SystemExit("capture.py needs a POSIX host")
    lock, work = locked_sandbox()
    try:
        if args.check:
            recorded = (HERE / "python.json").read_bytes()
            replayed = replay(HERE, work / "replay")
            manifest = json.loads((HERE / "manifest.json").read_text(encoding="utf-8"))
            drifted = sorted(name for name, blob in sources().items() if manifest["sources"].get(name) != blob)
            drifted += sorted(set(manifest["sources"]) - set(sources()))
            if replayed != recorded:
                (work / "python.json").write_bytes(replayed)
                print(f"python.json differs from today's Python; the replay is {work / 'python.json'}", file=sys.stderr)
                return 1
            if drifted:
                print("decisions match, but these scripts/ci modules changed since capture: " + ", ".join(drifted), file=sys.stderr)
                return 1
            print("differential fixture: today's Python makes the recorded decisions")
            return 0
        out = work / "out"
        out.mkdir()
        capture(out, work / "capture")
        (out / "python.json").write_bytes(replay(out, work / "replay"))
        for name in MANAGED:
            shutil.copyfile(out / name, HERE / name)
        print(f"differential fixture captured into {HERE}")
        return 0
    finally:
        lock.close()


if __name__ == "__main__":
    sys.exit(main())
