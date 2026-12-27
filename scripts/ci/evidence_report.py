#!/usr/bin/env python3
"""The report `just test-evidence` prints: what a change needs tested, what has
already passed, and how long the rest should take.

Reads one resolved plan and the test times recorded with earlier results in the
Git notes under `refs/notes/ci-local/<environment>`. It decides nothing: which
checks exist, and which saved results count, is the plan's answer.

An estimate is the median of the newest comparable passing runs of the same
package, gate, and operating system, so every run improves it. Local and GitHub
times are never mixed: local ones come from runs developers' machines recorded
in the notes, and GitHub ones from its own past job times (`gh`), which include
the setup and suites a test report leaves out. Lint and compile checks publish
no local result, so `record` logs how long each took on this machine.
GitHub's are kept in `~/.rusty-biscuit/test-timings/github-suite-jobs.json`, because
a finished run never changes; without `gh` or a network the cache is used as is.

A check that runs only some of its suite is never timed from, or into, the whole
suite's times, and its pass has a mark of its own.
"""

from __future__ import annotations

import argparse
import json
import os
import platform
import re
import statistics
import subprocess
import sys
import tempfile
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime
from pathlib import Path
from typing import Any, NamedTuple

NOTES_PREFIX = "refs/notes/ci-local"
SYSTEMS = {"macos-latest": "macOS", "ubuntu-latest": "Linux", "windows-latest": "Windows", "wsl2-ubuntu": "WSL2"}
GATES = {
    "lint": "Lint",
    "check": "Compile",
    "L1": "Unit tests (L1)",
    "L2": "Terminal tests (L2)",
    "browser": "Browser tests",
}
PASSED, SELECTED, PENDING, FAILED, GAP, BLOCKED, UNNEEDED = "✓", "◐", "○", "✗", "△", "⊘", "–"
LEGEND = {
    PASSED: "passed",
    SELECTED: "passed, but only the tests this change affects",
    PENDING: "not tested yet",
    FAILED: "failed last time",
    GAP: "known gap, never tested",
    BLOCKED: "blocked on this machine",
    UNNEEDED: "not needed on this system",
}
STYLES = {PASSED: "32", SELECTED: "32", PENDING: "2", FAILED: "31", GAP: "33", BLOCKED: "31", UNNEEDED: "2;90"}
HEADING, DIM = "1", "2"

#: The runs an estimate looks back over, and how many of them it uses.
RECENT_RUNS = 10
ESTIMATE_RUNS = 5


#: The CI runs whose job times are kept, newest first.
KEPT_CI_RUNS = 20
#: A canceled test job that ran this long hit its time limit.
TIME_LIMIT_SECONDS = 40 * 60
JOB_NAME = re.compile(r"(?:^|/ )(?:test|lint|check|wsl2) \(([^,()]+), ([^,()]+), ([^,()]+)(?:, [^()]+)?\)(?: / Run guest tests)?$")
BUILD_NAME = re.compile(r"^build \(([^()]+)\)$")


class Estimate(NamedTuple):
    tests: int
    seconds: float


class JobTime(NamedTuple):
    seconds: float
    #: GitHub canceled a job behind this at its time limit, so it takes longer.
    at_least: bool = False


Key = tuple[str, str, str]


def git(*arguments: str, stdin: bytes = b"") -> bytes:
    """Git's output, or nothing: a report without history is still a report."""
    try:
        return subprocess.run(["git", *arguments], input=stdin, capture_output=True, check=True, timeout=60).stdout
    except (OSError, subprocess.SubprocessError):
        return b""


def read_notes(environment: str) -> list[dict[str, Any]]:
    listing = git("notes", f"--ref={NOTES_PREFIX}/{environment}", "list").decode()
    blobs = [line.split()[0] for line in listing.splitlines() if line.strip()]
    if not blobs:
        return []
    output = git("cat-file", "--batch", stdin=("\n".join(blobs) + "\n").encode())
    notes, position = [], 0
    while position < len(output):
        end = output.index(b"\n", position)
        size = int(output[position:end].split()[2])
        try:
            note = json.loads(output[end + 1 : end + 1 + size])
        except ValueError:
            note = None
        if isinstance(note, dict):
            notes.append(note)
        position = end + size + 2
    return notes


def commit_times(commits: set[str]) -> dict[str, int]:
    output = git(
        "rev-list", "--no-walk=unsorted", "--ignore-missing", "--timestamp", "--stdin",
        stdin=("\n".join(sorted(commits)) + "\n").encode(),
    ) if commits else b""
    return {commit: int(time) for time, commit in (line.split() for line in output.decode().splitlines())}


def whole_suite(cell: dict[str, Any]) -> bool:
    """Whether a cell's time and result describe its whole check, not selected tests or attached checks alone."""
    return not (cell.get("test_filter") or cell.get("companions_only"))


def estimate(runs: list[tuple[int, int, float]]) -> Estimate:
    """The expected test count and time from `(commit time, tests, seconds)` runs.

    A run of fewer than half the tests of the largest recent one covered a
    selected few, so it says nothing about the whole suite.
    """
    recent = sorted(runs, reverse=True)[:RECENT_RUNS]
    largest = max(tests for _, tests, _ in recent)
    whole = [run for run in recent if run[1] * 2 >= largest][:ESTIMATE_RUNS]
    return Estimate(whole[0][1], statistics.median(seconds for _, _, seconds in whole))


class History(NamedTuple):
    #: What runs on developers' machines lead one to expect.
    local: dict[Key, Estimate]
    #: The same from GitHub's results, for a cell with no job time.
    github: dict[Key, Estimate]


def history(environments: list[str]) -> History:
    runs: dict[tuple[bool, Key], list[tuple[str, int, float]]] = defaultdict(list)
    for environment in environments:
        for note in read_notes(environment):
            for observation in note.get("observations") or []:
                on_github = (observation.get("producer") or {}).get("kind") == "hosted"
                cell = observation.get("cell") or {}
                tests = (cell.get("counts") or {}).get("total") or 0
                seconds = cell.get("duration_s") or 0
                if whole_suite(cell) and cell.get("completion") == "complete" and cell.get("outcome") == "pass" and tests and seconds:
                    runs[on_github, (cell["package"], environment, cell["gate"])].append((note.get("head", ""), tests, seconds))
    times = commit_times({head for found in runs.values() for head, _, _ in found if head})
    estimates: dict[bool, dict[Key, Estimate]] = {False: {}, True: {}}
    for (on_github, key), found in runs.items():
        estimates[on_github][key] = estimate([(times.get(head, 0), tests, seconds) for head, tests, seconds in found])
    return History(estimates[False], estimates[True])


def gh(*arguments: str) -> Any:
    try:
        output = subprocess.run(["gh", *arguments], capture_output=True, check=True, timeout=20).stdout
        return json.loads(output)
    except (OSError, ValueError, subprocess.SubprocessError):
        return None


def partial_cells(run: int) -> set[Key] | None:
    """The cells of a CI run that ran less than their whole check, which only its plan says."""
    with tempfile.TemporaryDirectory(prefix="ci-plan-") as directory:
        try:
            subprocess.run(
                ["gh", "run", "download", str(run), "--pattern", "ci-resolved-plan*", "--dir", directory],
                capture_output=True, check=True, timeout=60,
            )
            plans = [json.loads(path.read_text(encoding="utf-8")) for path in Path(directory).rglob("*.json")]
            return {key_of(cell) for plan in plans for cell in plan["cells"] if not whole_suite(cell)} if plans else None
        except (KeyError, OSError, TypeError, ValueError, subprocess.SubprocessError):
            return None


def job_times(run: int) -> list[list[Any]] | None:
    """`[package, gate, environment, seconds, passed]` of each whole check that passed or hit its time limit.

    A passing build job is `["", "build", …]`. Nothing is returned for a run
    whose partial checks cannot be told apart.
    """
    pages = gh("api", f"repos/{{owner}}/{{repo}}/actions/runs/{run}/jobs?per_page=100", "--paginate", "--slurp")
    if pages is None:
        return None
    times = []
    for job in (job for page in pages for job in page["jobs"]):
        passed = job["conclusion"] == "success"
        if not passed and job["conclusion"] != "cancelled":
            continue
        start, end = (datetime.fromisoformat(job[key].replace("Z", "+00:00")) for key in ("started_at", "completed_at"))
        seconds = (end - start).total_seconds()
        if (named := JOB_NAME.search(job["name"])) and (passed or seconds >= TIME_LIMIT_SECONDS):
            times.append([*named.groups(), seconds, passed])
        elif passed and (built := BUILD_NAME.match(job["name"])):
            times.append(["", "build", built[1], seconds, passed])
    if not any(package for package, *_ in times):
        return times
    partial = partial_cells(run)
    return None if partial is None else [entry for entry in times if (entry[0], entry[2], entry[1]) not in partial]


def github_times(cache: Path) -> dict[Key, JobTime]:
    """The median job time per cell over the newest CI runs, reading only runs not seen before."""
    try:
        kept: dict[str, list[list[Any]]] = json.loads(cache.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        kept = {}
    listed = gh("run", "list", "--workflow", "ci.yml", "--status", "completed", "--limit", str(KEPT_CI_RUNS), "--json", "databaseId")
    if listed:
        newest = [run["databaseId"] for run in listed]
        unseen = [run for run in newest if str(run) not in kept]
        with ThreadPoolExecutor(max_workers=6) as pool:
            fetched = {str(run): times for run, times in zip(unseen, pool.map(job_times, unseen)) if times is not None}
        if fetched:
            kept = {str(run): (kept | fetched)[str(run)] for run in newest if str(run) in kept | fetched}
            try:
                cache.parent.mkdir(parents=True, exist_ok=True)
                temporary = cache.with_suffix(".tmp")
                temporary.write_text(json.dumps(kept), encoding="utf-8")
                temporary.replace(cache)
            except OSError:
                pass  # An estimate is not worth failing the report over.
    found: dict[Key, list[tuple[float, bool]]] = defaultdict(list)
    for run in sorted(kept, key=int, reverse=True):
        for package, gate, environment, seconds, passed in kept[run]:
            found[package, environment, gate].append((seconds, passed))
    return {
        key: JobTime(statistics.median(seconds for seconds, _ in runs), not all(passed for _, passed in runs))
        for key, runs in ((key, runs[:ESTIMATE_RUNS]) for key, runs in found.items())
    }


def local_checks(log: Path) -> dict[Key, float]:
    """The median time of this machine's recent passing lint and compile checks (`record`)."""
    found: dict[Key, list[float]] = defaultdict(list)
    try:
        lines = log.read_text(encoding="utf-8").splitlines()
    except OSError:
        return {}
    for line in lines:
        try:
            entry = json.loads(line)
            found[entry["package"], entry["environment"], entry["gate"]].append(float(entry["seconds"]))
        except (KeyError, TypeError, ValueError):
            continue
    return {key: statistics.median(seconds[-ESTIMATE_RUNS:]) for key, seconds in found.items()}


def record(log: Path, package: str, gate: str, seconds: float) -> None:
    log.parent.mkdir(parents=True, exist_ok=True)
    entry = {"package": package, "environment": host_environment(), "gate": gate, "seconds": seconds}
    with log.open("a", encoding="utf-8") as stream:
        stream.write(json.dumps(entry) + "\n")


def failed_cells(plan: dict[str, Any]) -> set[str]:
    marker = "failed-cell: "
    return {
        rejection[len(marker) :].split()[0]
        for rejection in plan.get("evidence_rejections") or []
        if isinstance(rejection, str) and rejection.startswith(marker)
    }


def mark(cell: dict[str, Any], failed: set[str]) -> str:
    if cell["state"] == "prohibited":
        return BLOCKED
    if cell["execution"] == "reuse":
        return PASSED if whole_suite(cell) else SELECTED
    if cell["execution"] != "execute":
        return GAP
    return FAILED if f"{cell['package']}/{cell['environment']}/{cell['gate']}" in failed else PENDING


class Times(NamedTuple):
    host: str
    recorded: History
    github: dict[Key, JobTime]
    #: Test counts this plan's passed cells measured, by package and gate.
    sizes: dict[tuple[str, str], int]
    checks: dict[Key, float]

    def local(self, cell: dict[str, Any]) -> JobTime | None:
        if seconds := self.checks.get(key_of(cell)):
            return JobTime(seconds)
        return self.scaled(cell, self.recorded.local)

    def on_github(self, cell: dict[str, Any]) -> JobTime | None:
        return self.github.get(key_of(cell)) or self.scaled(cell, self.recorded.github)

    def expected(self, cell: dict[str, Any]) -> JobTime | None:
        """The time where the cell will run: here for this system, else on GitHub.

        A partial check has none: its whole suite's time is not its own.
        """
        if not whole_suite(cell):
            return None
        return self.local(cell) if cell["environment"] == self.host else self.on_github(cell)

    def scaled(self, cell: dict[str, Any], estimates: dict[Key, Estimate]) -> JobTime | None:
        """An earlier run's time, adjusted to how many tests the suite has now."""
        known = estimates.get(key_of(cell))
        if not known:
            return None
        tests = self.sizes.get((cell["package"], cell["gate"])) or known.tests
        return JobTime(known.seconds * tests / known.tests)


def key_of(cell: dict[str, Any]) -> Key:
    return cell["package"], cell["environment"], cell["gate"]


def cells_owed(plan: dict[str, Any]) -> list[dict[str, Any]]:
    """The plan's cells, with each suite that only the merge runs shown whole.

    A pull request's plan narrows every system it lists, but a system the pull
    request does not start is tested after the merge, which never narrows.
    """
    if plan.get("event") != "pull_request":
        return plan["cells"]
    later = {system["name"] for system in plan["environments"] if "pull_request" not in system.get("events", ["pull_request"])}
    owed = {
        key_of(entry): {**{name: entry[name] for name in ("package", "environment", "gate")}, "execution": "execute", "state": "pending"}
        for entry in plan.get("reductions") or []
        if entry["environment"] in later
    }
    return [owed.pop(key_of(cell), cell) for cell in plan["cells"]] + list(owed.values())


def measured_sizes(plan: dict[str, Any]) -> dict[tuple[str, str], int]:
    sizes: dict[tuple[str, str], int] = {}
    for cell in plan["cells"]:
        evidence = cell.get("evidence") or {}
        tests = (evidence.get("counts") or {}).get("total") or 0
        if cell["execution"] == "reuse" and whole_suite(cell) and evidence.get("gate") == cell["gate"]:
            sizes[cell["package"], cell["gate"]] = max(tests, sizes.get((cell["package"], cell["gate"]), 0))
    return sizes


def spell(seconds: float) -> str:
    whole = max(1, round(seconds))
    if whole < 60:
        return f"{whole}s"
    if whole >= 600:
        whole = round(whole / 60) * 60
        if whole < 3600:
            return f"{whole // 60}m"
    if whole < 3600:
        return f"{whole // 60}m {whole % 60:02}s"
    return f"{whole // 3600}h {whole % 3600 // 60:02}m"


def host_environment() -> str:
    system = platform.system()
    if system == "Linux":
        return "wsl2-ubuntu" if "microsoft" in platform.release().lower() else "ubuntu-latest"
    return {"Darwin": "macos-latest", "Windows": "windows-latest"}.get(system, "")


def paint(text: str, style: str, color: bool) -> str:
    return f"\033[{style}m{text}\033[0m" if color and style and text.strip() else text


def systems_of(cells: list[dict[str, Any]]) -> list[str]:
    present = {cell["environment"] for cell in cells}
    return [name for name in SYSTEMS if name in present] + sorted(present - set(SYSTEMS))


def grid(cells: list[dict[str, Any]], failed: set[str], color: bool) -> list[str]:
    """A block per package: a row per test type it needs, a column per system."""
    systems = systems_of(cells)
    titles = [SYSTEMS.get(name, name) for name in systems]
    gates = [*GATES, *sorted({cell["gate"] for cell in cells} - set(GATES))]
    marks = {key_of(cell): mark(cell, failed) for cell in cells}
    packages = sorted({cell["package"] for cell in cells})
    width = max(len(text) for text in [*packages, *(f"  {GATES.get(gate, gate)}" for gate in gates)])
    lines = [paint(" " * width + "".join(f"   {title}" for title in titles), HEADING, color)]
    for package in packages:
        lines.append(paint(package, HEADING, color))
        for gate in gates:
            row = [marks.get((package, name, gate), UNNEEDED) for name in systems]
            if set(row) == {UNNEEDED}:
                continue
            symbols = "".join(
                "   " + paint(symbol, STYLES[symbol], color) + " " * (len(title) - 1)
                for symbol, title in zip(row, titles)
            )
            lines.append(f"  {GATES.get(gate, gate):<{width - 2}}{symbols}".rstrip())
    return lines


def absent_gates(cells: list[dict[str, Any]]) -> list[str]:
    present = {cell["gate"] for cell in cells}
    absent = [title for gate, title in GATES.items() if gate not in present]
    if not absent:
        return []
    names = absent[0] if len(absent) == 1 else ", ".join(absent[:-1]) + " and " + absent[-1]
    return [f"- {names} {'is' if absent in (['Lint'], ['Compile']) else 'are'} not present for any of the packages in the blast radius"]


def spell_time(time: JobTime) -> str:
    return spell(time.seconds) + ("+" if time.at_least else "")


def remaining(cells: list[dict[str, Any]], known: Times, failed: set[str], color: bool) -> list[str]:
    """What is left per package and system: the summed time of its untested checks."""
    waiting = [cell for cell in cells if mark(cell, failed) in (PENDING, FAILED)]
    if not waiting:
        return ["Everything in the blast radius has been tested."]
    systems = systems_of(cells)
    rows = [["Estimated time left", *(SYSTEMS.get(name, name) for name in systems)],
            ["", *("local" if name == known.host else "GitHub" for name in systems)]]
    untimed = False
    for package in sorted({cell["package"] for cell in waiting}):
        row = [package]
        for name in systems:
            own = [cell for cell in waiting if cell["package"] == package and cell["environment"] == name]
            times = [known.expected(cell) for cell in own]
            timed = [time for time in times if time]
            missing = len(timed) < len(own)
            untimed |= missing
            total = JobTime(sum(time.seconds for time in timed), any(time.at_least for time in timed))
            row.append("✓" if not own else (spell_time(total) if timed else "") + ("?" if missing else ""))
        rows.append(row)
    widths = [max(len(row[column]) for row in rows) for column in range(len(rows[0]))]
    lines = []
    for index, row in enumerate(rows):
        first = f"{row[0]:<{widths[0]}}"
        texts = [first if index else paint(first, HEADING, color)]
        for text, width in zip(row[1:], widths[1:]):
            style = HEADING if index == 0 else DIM if index == 1 else STYLES[PASSED] if text == "✓" else ""
            texts.append(paint(f"{text:>{width}}", style, color))
        lines.append("   ".join(texts).rstrip())
    notes = ["GitHub runs many checks at once, so a run takes less than its column adds up to"]
    if any("+" in cell for row in rows for cell in row):
        notes.append("`+` means GitHub stopped it at its time limit, so it takes longer than shown")
    if untimed:
        notes.append("`?` means some of it has not been timed yet, or runs only part of its suite")
    return [*lines, "", *(f"- {note}" for note in notes)]


def render(plan: dict[str, Any], packages: list[str], known: Times, color: bool = False) -> list[str]:
    cells = [cell for cell in cells_owed(plan) if not packages or cell["package"] in packages]
    if not cells:
        return ["No package needs testing: nothing in this change reaches one."]
    failed = failed_cells(plan)
    symbols = {mark(cell, failed) for cell in cells} | {UNNEEDED}
    legend = "   ".join(f"{paint(symbol, STYLES[symbol], color)} {text}" for symbol, text in LEGEND.items() if symbol in symbols)
    return [*grid(cells, failed, color), "", legend, *absent_gates(cells), "", *remaining(cells, known, failed, color)]


def main(arguments: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=(__doc__ or "").split("\n\n")[0])
    commands = parser.add_subparsers(dest="command", required=True)
    show = commands.add_parser("show", help="print the report for a resolved plan")
    show.add_argument("--plan", required=True, type=Path)
    show.add_argument("--package", action="append", default=[], help="show only this package; repeatable")
    timed = commands.add_parser("record", help="log how long a passing local lint or compile check took")
    timed.add_argument("--package", required=True)
    timed.add_argument("--gate", required=True, choices=("lint", "check"))
    timed.add_argument("--seconds", required=True, type=float)
    options = parser.parse_args(arguments)
    timings = Path.home() / ".rusty-biscuit" / "test-timings"
    if options.command == "record":
        record(timings / "local-checks.jsonl", options.package, options.gate, options.seconds)
        return 0
    # A native Windows console may default to a code page without these symbols.
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    color = sys.stdout.isatty() and "NO_COLOR" not in os.environ
    plan = json.loads(options.plan.read_text(encoding="utf-8"))
    recorded = history(sorted({cell["environment"] for cell in plan["cells"]}))
    known = Times(host_environment(), recorded, github_times(timings / "github-suite-jobs.json"), measured_sizes(plan), local_checks(timings / "local-checks.jsonl"))
    print("\n".join(render(plan, options.package, known, color)))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
