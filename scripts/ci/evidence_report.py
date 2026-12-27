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
the setup and suites a test report leaves out.
Those are kept in `~/.rusty-biscuit/test-timings/github-jobs.json`, because a
finished run never changes; without `gh` or a network the cache is used as is.
"""

from __future__ import annotations

import argparse
import json
import platform
import re
import statistics
import subprocess
import sys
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
#: Why a column can be empty, said once below the table.
EMPTY_GATES = {
    "check": "only packages with examples, benchmarks, or unchanged dependents need it",
    "L2": "none of these packages has any",
    "browser": "none of these packages has any",
}
PASSED, PENDING, FAILED, GAP, BLOCKED = "✓", "●", "✗", "○", "⊘"
LEGEND = {PASSED: "passed", PENDING: "not tested yet", FAILED: "failed last time", GAP: "known gap, not tested", BLOCKED: "blocked on this machine"}

#: The runs an estimate looks back over, and how many of them it uses.
RECENT_RUNS = 10
ESTIMATE_RUNS = 5


#: The CI runs whose job times are kept, newest first.
KEPT_CI_RUNS = 20
JOB_NAME = re.compile(r"(?:^|/ )(?:test|lint|check|wsl2) \(([^,()]+), ([^,()]+), ([^,()]+)(?:, [^()]+)?\)(?: / Run guest tests)?$")
BUILD_NAME = re.compile(r"^build \(([^()]+)\)$")


class Estimate(NamedTuple):
    tests: int
    seconds: float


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
    #: The observations GitHub produced, by ID.
    hosted: set[str]


def history(environments: list[str]) -> History:
    runs: dict[tuple[bool, Key], list[tuple[str, int, float]]] = defaultdict(list)
    hosted: set[str] = set()
    for environment in environments:
        for note in read_notes(environment):
            for observation in note.get("observations") or []:
                on_github = (observation.get("producer") or {}).get("kind") == "hosted"
                if on_github:
                    hosted.add(observation.get("observation_id", ""))
                cell = observation.get("cell") or {}
                tests = (cell.get("counts") or {}).get("total") or 0
                seconds = cell.get("duration_s") or 0
                if cell.get("completion") == "complete" and cell.get("outcome") == "pass" and tests and seconds:
                    runs[on_github, (cell["package"], environment, cell["gate"])].append((note.get("head", ""), tests, seconds))
    times = commit_times({head for found in runs.values() for head, _, _ in found if head})
    estimates: dict[bool, dict[Key, Estimate]] = {False: {}, True: {}}
    for (on_github, key), found in runs.items():
        estimates[on_github][key] = estimate([(times.get(head, 0), tests, seconds) for head, tests, seconds in found])
    return History(estimates[False], estimates[True], hosted)


def gh(*arguments: str) -> Any:
    try:
        output = subprocess.run(["gh", *arguments], capture_output=True, check=True, timeout=20).stdout
        return json.loads(output)
    except (OSError, ValueError, subprocess.SubprocessError):
        return None


def job_times(run: int) -> list[list[Any]] | None:
    """`[package, gate, environment, seconds]` of each passing job; a build job is `["", "build", …]`."""
    pages = gh("api", f"repos/{{owner}}/{{repo}}/actions/runs/{run}/jobs?per_page=100", "--paginate", "--slurp")
    if pages is None:
        return None
    times = []
    for job in (job for page in pages for job in page["jobs"] if job["conclusion"] == "success"):
        start, end = (datetime.fromisoformat(job[key].replace("Z", "+00:00")) for key in ("started_at", "completed_at"))
        seconds = (end - start).total_seconds()
        if named := JOB_NAME.search(job["name"]):
            times.append([*named.groups(), seconds])
        elif built := BUILD_NAME.match(job["name"]):
            times.append(["", "build", built[1], seconds])
    return times


def github_times(cache: Path) -> dict[Key, float]:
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
    found: dict[Key, list[float]] = defaultdict(list)
    for run in sorted(kept, key=int, reverse=True):
        for package, gate, environment, seconds in kept[run]:
            found[package, environment, gate].append(seconds)
    return {key: statistics.median(seconds[:ESTIMATE_RUNS]) for key, seconds in found.items()}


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
        return PASSED
    if cell["execution"] != "execute":
        return GAP
    return FAILED if f"{cell['package']}/{cell['environment']}/{cell['gate']}" in failed else PENDING


class Times(NamedTuple):
    host: str
    recorded: History
    github: dict[Key, float]
    #: Test counts this plan's passed cells measured, by package and gate.
    sizes: dict[tuple[str, str], int]

    def local(self, cell: dict[str, Any]) -> float | None:
        return self.scaled(cell, self.recorded.local)

    def on_github(self, cell: dict[str, Any]) -> float | None:
        return self.github.get(key_of(cell)) or self.scaled(cell, self.recorded.github)

    def scaled(self, cell: dict[str, Any], estimates: dict[Key, Estimate]) -> float | None:
        """An earlier run's time, adjusted to how many tests the suite has now."""
        known, tests = estimates.get(key_of(cell)), self.tests(cell)
        return known.seconds * (tests or known.tests) / known.tests if known else None

    def tests(self, cell: dict[str, Any]) -> int | None:
        """The suite's size: as just measured on another system, else as last recorded here."""
        if measured := self.sizes.get((cell["package"], cell["gate"])):
            return measured
        known = self.recorded.local.get(key_of(cell)) or self.recorded.github.get(key_of(cell))
        return known.tests if known else None

    def describe(self, cell: dict[str, Any]) -> tuple[int | None, str]:
        """Test count and labeled time: a passed cell's own, else the expected ones where it will run."""
        evidence = cell.get("evidence") or {}
        tests = (evidence.get("counts") or {}).get("total")
        if cell["execution"] == "reuse":
            if not tests or evidence.get("gate") != cell["gate"]:
                return None, ""
            observation = (evidence.get("evidence") or {}).get("observation")
            place = "GitHub" if observation in self.recorded.hosted else "local"
            return tests, f"{place} {spell(evidence.get('duration_s') or 0)}"
        if cell["execution"] != "execute":
            return None, ""
        here = cell["environment"] == self.host
        seconds = self.local(cell) if here else self.on_github(cell)
        return self.tests(cell), f"{'local' if here else 'GitHub'} ~{spell(seconds)}" if seconds else ""


def measured_sizes(plan: dict[str, Any]) -> dict[tuple[str, str], int]:
    sizes: dict[tuple[str, str], int] = {}
    for cell in plan["cells"]:
        evidence = cell.get("evidence") or {}
        tests = (evidence.get("counts") or {}).get("total") or 0
        if cell["execution"] == "reuse" and evidence.get("gate") == cell["gate"]:
            sizes[cell["package"], cell["gate"]] = max(tests, sizes.get((cell["package"], cell["gate"]), 0))
    return sizes


def key_of(cell: dict[str, Any]) -> Key:
    return cell["package"], cell["environment"], cell["gate"]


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


def where(environment: dict[str, Any], host: str) -> str:
    if environment["name"] == host:
        return "this machine, when you push"
    # An entry that names no events is scheduled by all of them.
    if "pull_request" in environment.get("events", ["pull_request"]):
        return "GitHub, on the pull request"
    return "GitHub, after the merge"


def table(rows: list[list[list[str]]]) -> list[str]:
    """Aligned lines from rows of cells, each cell a list of stacked lines."""
    widths = [max(len(line) for row in rows for line in row[column] or [""]) for column in range(len(rows[0]))]
    lines = []
    for index, row in enumerate(rows):
        for level in range(max(len(cell) for cell in row)):
            parts = [(cell[level] if level < len(cell) else "").ljust(width) for cell, width in zip(row, widths)]
            lines.append("  ".join(parts).rstrip())
        if index == 0:
            lines.append("  ".join("─" * width for width in widths))
    return lines


def package_table(cells: list[dict[str, Any]], known: Times, failed: set[str]) -> list[str]:
    order = list(SYSTEMS)
    gates = [*GATES, *sorted({cell["gate"] for cell in cells} - set(GATES))]
    entries: dict[tuple[str, str], list[dict[str, Any]]] = defaultdict(list)
    for cell in sorted(cells, key=lambda cell: order.index(cell["environment"]) if cell["environment"] in order else len(order)):
        entries[cell["package"], cell["gate"]].append(cell)
    # Aligned within a column, so systems, counts, and times each line up.
    texts: dict[tuple[str, str], list[str]] = {}
    for gate in gates:
        parts = [
            (mark(cell, failed), SYSTEMS.get(cell["environment"], cell["environment"]), cell["package"], *known.describe(cell))
            for (_, column), group in entries.items() if column == gate for cell in group
        ]
        name_width = max((len(name) for _, name, *_ in parts), default=0)
        count_width = max((len(f"{tests:,} tests") for *_, tests, _ in parts if tests), default=-2)
        for symbol, name, package, tests, time in parts:
            count = f"{tests:,} tests" if tests else ""
            text = f"{symbol} {name:<{name_width}}  {count:>{max(count_width, 0)}}{'  ' if count_width > 0 else ''}{time}".rstrip()
            texts.setdefault((package, gate), []).append(text)
    rows = [[["Package"], *([GATES.get(gate, gate)] for gate in gates)]]
    for package in sorted({cell["package"] for cell in cells}):
        rows.append([[package], *(texts.get((package, gate), ["–"]) for gate in gates)])
    return table(rows)


def total(cells: list[dict[str, Any]], time_of: Any, combine: Any) -> str:
    if not cells:
        return "–"
    times = [(cell["gate"], time_of(cell)) for cell in cells]
    known = [seconds for _, seconds in times if seconds]
    if not known:
        return "no earlier run"
    missing = [gate for gate, seconds in times if not seconds]
    if not missing:
        return f"~{spell(combine(known))}"
    if set(missing) <= {"lint", "check"} and not any(gate in ("lint", "check") for gate, seconds in times if seconds):
        return f"~{spell(combine(known))} (tests only)"
    return f"~{spell(combine(known))} + {len(missing)} not timed"


def system_table(
    plan: dict[str, Any], cells: list[dict[str, Any]], known: Times, failed: set[str]
) -> list[str]:
    environments = {environment["name"]: environment for environment in plan["environments"]}
    rows = [[["System"], ["Passed"], ["Still to test"], ["Time locally"], ["Time on GitHub"], ["Where it will run"]]]
    for name in [*SYSTEMS, *sorted(set(environments) - set(SYSTEMS))]:
        own = [cell for cell in cells if cell["environment"] == name and mark(cell, failed) != GAP]
        if not own or name not in environments:
            continue
        waiting = [cell for cell in own if mark(cell, failed) in (PENDING, FAILED)]
        tests = sum(known.tests(cell) or 0 for cell in waiting)
        gates = Counter(cell["gate"] for cell in waiting)
        work = [f"{tests:,} tests"] if tests else []
        work += [f"{gates[gate]} {word}" for gate, word in (("lint", "lint"), ("check", "compile")) if gates[gate]]
        suites = sum(count for gate, count in gates.items() if gate not in ("lint", "check"))
        if suites and not tests:
            work.insert(0, f"{suites} test suite{'s' if suites > 1 else ''}")
        # GitHub runs the checks side by side, after building their tests; WSL2
        # runs what the Linux job built. One machine runs them in turn.
        builder = "ubuntu-latest" if name == "wsl2-ubuntu" else name
        build = known.github.get(("", builder, "build"), 0) if suites else 0
        local = total(waiting, known.local, sum)
        github = total(waiting, known.on_github, lambda seconds: build + max(seconds))
        rows.append([
            [SYSTEMS.get(name, name)],
            [f"{sum(mark(cell, failed) == PASSED for cell in own)} of {len(own)}"],
            [", ".join(work) or "nothing"],
            [local],
            [github],
            [where(environments[name], known.host) if waiting else "–"],
        ])
    return table(rows)


def render(plan: dict[str, Any], packages: list[str], known: Times) -> list[str]:
    cells = [cell for cell in plan["cells"] if not packages or cell["package"] in packages]
    if not cells:
        return ["No package needs testing: nothing in this change reaches one."]
    failed = failed_cells(plan)
    used = {mark(cell, failed) for cell in cells}
    empty = [gate for gate in EMPTY_GATES if not any(cell["gate"] == gate for cell in cells)]
    lines = package_table(cells, known, failed)
    lines += ["", "  ".join(f"{symbol} {meaning}" for symbol, meaning in LEGEND.items() if symbol in used)]
    lines += [f"{GATES[gate]}: {EMPTY_GATES[gate]}." for gate in empty]
    lines += ["", *system_table(plan, cells, known, failed), ""]
    lines.append("Estimates come from recent passing runs. GitHub runs checks side by side; one machine runs them in turn.")
    return lines


def main(arguments: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=(__doc__ or "").split("\n\n")[0])
    parser.add_argument("--plan", required=True, type=Path)
    parser.add_argument("--package", action="append", default=[], help="show only this package; repeatable")
    options = parser.parse_args(arguments)
    # A native Windows console may default to a code page without these symbols.
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    plan = json.loads(options.plan.read_text(encoding="utf-8"))
    cache = Path.home() / ".rusty-biscuit" / "test-timings" / "github-jobs.json"
    recorded = history(sorted({cell["environment"] for cell in plan["cells"]}))
    known = Times(host_environment(), recorded, github_times(cache), measured_sizes(plan))
    print("\n".join(render(plan, options.package, known)))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
