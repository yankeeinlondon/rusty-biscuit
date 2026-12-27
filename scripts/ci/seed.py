#!/usr/bin/env python3
"""Seed post-merge Windows and WSL2 evidence on the test rigs.

`just ci-seed` proves, ahead of the post-merge run, the Level 1 cells a
full plan schedules on `windows-latest` and `wsl2-ubuntu` at one pinned
`main` revision, using the rigs `BUILD_WIN` and `BUILD_WSL` name, so the
post-merge run reuses that proof instead of running the whole workspace on
hosted runners.

The pass is resumable by construction rather than by bookkeeping:

1. One plan is resolved: `ci-planner select --all --environment
   windows-latest --environment wsl2-ubuntu` (through the local launcher,
   `scripts/ci/ci-planner.sh calc`) at the pinned revision, which
   must be the clean checkout and reachable from `origin/main`. The
   selection is explicit rather than an event's, so it does not follow the
   workflow's triggers; the Linux producer of the WSL2 archives joins the
   plan cell-less.
2. The cells already proved are found by the same verifier post-merge CI runs,
   with the all-zero bootstrap base, so a cell proved by any earlier pass, the
   pre-push hook, or another host is reused and never run again. Which
   verifier follows the evidence authority, read once with the activation
   (`evidence_client.py activation`): `notes` fetches the rig environments'
   notes and runs `local_evidence.verify_cells`; `r2` asks `evidence-client
   verify`; `paused` reuses nothing, so every owed cell runs and stays
   unproved until cutover. The activation's plan generation is the one
   resolved; when it refuses credit nothing is verified, every owed cell
   runs, and `cross-check.sh` publishes none of it.
3. Each package still owing a cell runs `scripts/cross-check.sh <package>
   --os windows|wsl`. That script publishes one observation per finished leg
   the moment the leg ends, so an interruption loses only the leg in flight.
   Under `r2` the legs are chosen by mode rather than left to the default:
   `--mode native` on native Windows and `--mode archive` on WSL2, which
   consumes the relocated Linux archive. Either leg is judged by the facts it
   captured, not by the host that ran it.
4. After every run the whole pass is verified again by the same verifier,
   so a cell another host proved meanwhile is reused rather than run. The
   state file (`<evidence dir>/seed/<seed id>/state.json`) records each
   attempt. It is a progress report, never a source of proof: deleting it
   changes nothing a rerun decides.

Running the command again continues where it stopped. A pass pinned to an
older revision keeps its proof; post-merge CI reuses it wherever the cell's
inputs are unchanged and runs the rest.

The seed proves a package's Level 1 Rust suite only, so a pending cell of
any other gate (Level 2, browser, ...), and a Level 1 cell the plan also
attaches companion suites to, is never run: it is reported as `unsupported`
and left for post-merge CI, which schedules it on hosted runners. A Unix
`cross-check` leg runs a cell's companion suites, but the native Windows leg
runs none, and the registry attaches them to `ubuntu-latest` alone, which
the seed never proves.

The exit code is 0 only when every requested cell is proved or a governed
accepted gap. A busy or unreachable rig, a missing `BUILD_*` host, a failed
run, a run that published nothing, and a gate the transport cannot run each
leave their cells unproved and are reported separately, and every unproved
cell is listed at the end. An attempt that was retained locally or never
verified completes nothing: only proof the verifier reads does. Under `r2`
without a bucket reader configured on this host (the `EVIDENCE_R2_*` or
`EVIDENCE_R2_READ_*` variables, or the evidence client's `config.json`), a
leg can submit to the inbox but nothing here can verify it, so such a cell
is reported as `inbox-only`.
"""

from __future__ import annotations

import argparse
import contextlib
import functools
import hashlib
import json
import os
import subprocess
import sys
import tempfile
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Callable, Iterator

sys.path.insert(0, str(Path(__file__).resolve().parent))
import evidence_client  # noqa: E402
import local_evidence  # noqa: E402
import schema  # noqa: E402

#: `cross-check.sh --os` name → the plan environment its leg proves.
SEED_ENVIRONMENTS = {"windows": "windows-latest", "wsl": "wsl2-ubuntu"}
#: The variable that declares each rig, as `cross-check.sh` reads it.
HOST_VARIABLES = {"windows": "BUILD_WIN", "wsl": "BUILD_WSL"}
#: The `cross-check.sh --mode` each leg runs under `r2`. Native Windows is
#: native-capable, so it skips producing an archive; WSL2 runs only a verified
#: archive (any native WSL2 leg is smoke).
R2_LEG_MODES = {"windows": "native", "wsl": "archive"}
#: Any variable of either bucket credential family, as the evidence client
#: reads them (`evidence-client/lib/src/config.rs`).
BUCKET_VARIABLE_PREFIXES = ("EVIDENCE_R2_",)
#: The evidence client's host configuration file, below the home directory.
BUCKET_CONFIG_FILE = Path(".rusty-biscuit/evidence-client/config.json")
#: The gates `cross-check.sh` executes and publishes: its archive consumers
#: list and run the Level 1 recipe only.
SEED_GATES = frozenset({"L1"})
#: Statuses whose cells a leg can still prove.
OWING = ("pending", "failed", "unproved", "busy", "unreachable")
STATE_SCHEMA_VERSION = 1
#: `cross-check.sh` exits 75 while another run holds the rig's clone lock.
EXIT_BUSY = 75
#: ssh exits 255 when it cannot reach the host.
EXIT_UNREACHABLE = 255
#: This command's own exit when another seed already holds the pass.
EXIT_LOCKED = 75

ROOT = Path(__file__).resolve().parents[2]
#: Builds this checkout's `ci-planner` (or runs `BISCUIT_CI_PLANNER`) and
#: passes its arguments through.
PLANNER_LAUNCHER = ROOT / "scripts/ci/ci-planner.sh"


class SeedError(RuntimeError):
    """A precondition the pass refuses to start without."""


def git(*args: str, cwd: Path = ROOT, check: bool = True) -> str:
    result = subprocess.run(
        ["git", *args], cwd=cwd, capture_output=True, text=True, timeout=120
    )
    if check and result.returncode != 0:
        raise SeedError(f"git {' '.join(args)} failed: {result.stderr.strip()}")
    return result.stdout.strip()


def pin_revision(revision: str, cwd: Path = ROOT, preview: bool = False) -> tuple[str, str]:
    """The pinned `(commit, tree)`, refusing anything but a clean `main` checkout.

    `cross-check.sh` tests the local tree and ships a dirty one as a synthetic
    commit, so the checkout must BE the pinned revision, with nothing on top,
    for its observations to describe that commit. Requiring it on
    `origin/main` keeps seed proof on commits the post-merge plan can verify as ancestors.
    """
    commit = git("rev-parse", "--verify", f"{revision}^{{commit}}", cwd=cwd)
    head = git("rev-parse", "HEAD", cwd=cwd)
    if commit != head:
        raise SeedError(
            f"the checkout is at {head[:12]}, not the pinned {commit[:12]}; "
            f"check it out first (`git switch --detach {commit[:12]}`)"
        )
    if git("status", "--porcelain", "--untracked-files=normal", cwd=cwd):
        raise SeedError("the checkout has uncommitted or untracked changes; a seed tests a committed revision only")
    on_main = subprocess.run(
        ["git", "merge-base", "--is-ancestor", commit, "origin/main"],
        cwd=cwd, capture_output=True, timeout=60,
    ).returncode == 0
    if not on_main and preview:
        print(
            f"warning: {commit[:12]} is not on origin/main; a seed run would refuse it",
            file=sys.stderr,
        )
    elif not on_main:
        raise SeedError(
            f"{commit[:12]} is not reachable from origin/main; seed a revision "
            "post-merge CI will descend from (fetch origin first if it is new)"
        )
    return commit, git("rev-parse", f"{commit}^{{tree}}", cwd=cwd)


def fetch_notes(cwd: Path = ROOT) -> list[str]:
    """Bring published observations in without ever overwriting local ones.

    A non-forced fetch refuses to replace a local ref that holds notes origin
    lacks (an unpublished observation), and that refusal is reported rather
    than resolved here: the local proof stays and origin's is not consulted.
    """
    warnings = []
    for environment in SEED_ENVIRONMENTS.values():
        ref = f"{local_evidence.NOTES_PREFIX}/{environment}"
        result = subprocess.run(
            ["git", "fetch", "--quiet", "origin", f"{ref}:{ref}"],
            cwd=cwd, capture_output=True, text=True, timeout=300,
        )
        if result.returncode != 0 and "couldn't find remote ref" not in result.stderr:
            warnings.append(f"{ref}: not updated from origin ({result.stderr.strip() or 'fetch failed'})")
    return warnings


def resolve_plan(
    path: Path, cwd: Path = ROOT, generation: int = schema.RESOLVED_PLAN_SCHEMA_VERSION
) -> dict[str, Any]:
    """The pass's plan at `generation`, which the activation decides; the
    planner's default generation is passed as no flag at all.

    Both seed environments are always selected, whatever `--os` or `--package`
    later narrows (`Pass`), so the plan's builds and the WSL2 archive's Linux
    producer are those of a full Windows and WSL2 plan."""
    selected = [] if generation == schema.RESOLVED_PLAN_SCHEMA_VERSION else ["--plan-generation", str(generation)]
    environments = [flag for name in SEED_ENVIRONMENTS.values() for flag in ("--environment", name)]
    subprocess.run(
        ["bash", str(PLANNER_LAUNCHER), "calc", "select", "--all", *environments,
         "--resolved-plan", *selected, "--plan-out", str(path)],
        cwd=cwd, check=True, stdout=subprocess.DEVNULL, timeout=600,
    )
    return schema.loads_strict(path.read_text(encoding="utf-8"))


@dataclass
class Cell:
    package: str
    environment: str
    gate: str
    state: str
    status: str = "pending"
    detail: str = ""
    #: Whether the plan narrows the cell to selected tests.
    narrowed: bool = False
    #: The companion suites the plan attaches to the cell, which the seed
    #: never schedules.
    companions: tuple[str, ...] = ()

    @property
    def key(self) -> str:
        return f"{self.package}/{self.environment}/{self.gate}"


@dataclass
class Pass:
    """One seed pass over one plan; every decision is re-derived from proof."""

    plan_path: Path
    plan: dict[str, Any]
    commit: str
    oses: list[str]
    packages: set[str] | None = None
    verify: Callable[[Path, str], set[tuple[str, str, str]]] = field(default=None)  # type: ignore[assignment]
    cells: list[Cell] = field(default_factory=list)

    def __post_init__(self) -> None:
        if self.verify is None:
            self.verify = verified_cells
        environments = {SEED_ENVIRONMENTS[name] for name in self.oses}
        for cell in self.plan["cells"]:
            if cell["environment"] not in environments:
                continue
            if self.packages is not None and cell["package"] not in self.packages:
                continue
            companions = tuple(sorted(entry["name"] for entry in cell.get("companions") or ()))
            self.cells.append(
                Cell(cell["package"], cell["environment"], cell["gate"], cell["state"],
                     narrowed=bool(cell.get("test_filter")), companions=companions)
            )
        self.cells.sort(key=lambda cell: (cell.package, cell.environment, cell.gate))

    def refresh(self, running: list[Cell] = ()) -> set[tuple[str, str, str]]:
        """Re-derive every cell but `running` (the leg just run, which the
        caller classifies) from the verifier; the proved set."""
        proved = self.verify(self.plan_path, self.commit)
        for cell in self.cells:
            if cell in running or cell.status == "proved":
                continue
            if cell.state == "accepted-gap":
                cell.status, cell.detail = "gap", "governed accepted gap; nothing to prove"
            elif (cell.package, cell.environment, cell.gate) in proved:
                cell.status, cell.detail = "reused", "already proved; not run again"
            elif cell.gate not in SEED_GATES:
                cell.status, cell.detail = (
                    "unsupported",
                    f"the seed runs Level 1 only; this {cell.gate} cell stays for post-merge CI",
                )
            elif cell.narrowed:
                # `cross-check.sh` resolves its own whole-workspace plan, so
                # its leg proves the whole tier, which is another selection.
                cell.status, cell.detail = (
                    "unsupported",
                    "the seed runs the whole Level 1 suite; this cell asks for selected tests, "
                    "so it stays for post-merge CI",
                )
            elif cell.companions:
                # A rig leg runs the Rust suite alone; without the suites the
                # cell's proof would be incomplete, so the leg is never run.
                cell.status, cell.detail = (
                    "unsupported",
                    "the seed runs the Level 1 Rust suite only; this cell also needs companion "
                    f"suite(s) {', '.join(cell.companions)}, so it stays for post-merge CI",
                )
        return proved

    def owing(self) -> list[tuple[str, str]]:
        """`(package, os)` pairs that still have an unproved cell, in order."""
        by_environment = {value: key for key, value in SEED_ENVIRONMENTS.items()}
        pairs: list[tuple[str, str]] = []
        for cell in self.cells:
            if cell.status in OWING:
                pair = (cell.package, by_environment[cell.environment])
                if pair not in pairs:
                    pairs.append(pair)
        return pairs

    def unproved(self) -> list[Cell]:
        return [cell for cell in self.cells if cell.status not in ("reused", "proved", "gap")]


def verified_cells(plan_path: Path, commit: str) -> set[tuple[str, str, str]]:
    accepted, _ = local_evidence.verify_cells(str(plan_path), local_evidence.ZERO_REVISION, commit)
    return {(cell["package"], cell["environment"], cell["gate"]) for cell in accepted}


def client_verified_cells(plan_path: Path, commit: str) -> set[tuple[str, str, str]]:
    """`verified_cells` under the `r2` authority. An outage verifies nothing."""
    try:
        accepted, _, _ = evidence_client.verify(
            plan_path, local_evidence.ZERO_REVISION, commit, ROOT
        )
    except evidence_client.EvidenceClientError as error:
        print(f"warning: no cell is reused: {error}", file=sys.stderr)
        return set()
    return {(cell["package"], cell["environment"], cell["gate"]) for cell in accepted}


def nothing_verified(_plan_path: Path, _commit: str) -> set[tuple[str, str, str]]:
    return set()


def verifier_for(authority: str) -> Callable[[Path, str], set[tuple[str, str, str]]]:
    """The verifier the evidence authority selects; `paused` reuses nothing."""
    return {"notes": verified_cells, "r2": client_verified_cells}.get(authority, nothing_verified)


def bucket_reader_configured(environ: dict[str, str] | None = None, home: Path | None = None) -> bool:
    """Whether this host names a bucket credential the verifier could read
    with. Presence only: the client itself validates what it finds."""
    environ = os.environ if environ is None else environ
    if any(name.startswith(BUCKET_VARIABLE_PREFIXES) and value for name, value in environ.items()):
        return True
    return ((Path.home() if home is None else home) / BUCKET_CONFIG_FILE).is_file()


def classify(exit_code: int, proved: bool, inbox_only: bool = False) -> tuple[str, str]:
    if proved:
        return "proved", "proved by this pass"
    if exit_code == EXIT_BUSY:
        return "busy", "the rig's clone is locked by another run; rerun to retry"
    if exit_code == EXIT_UNREACHABLE:
        return "unreachable", "ssh could not reach the rig"
    if exit_code == 0 and inbox_only:
        return "inbox-only", (
            "submitted to the inbox at most; no bucket reader is configured here, "
            "so nothing verifies it and the cell stays unproved"
        )
    if exit_code == 0:
        return "unproved", (
            "the run passed but no verified proof exists: an unsubmitted or retained "
            "attempt completes nothing; see its log"
        )
    return "failed", f"cross-check exited {exit_code}; a completed failure is published and blocks reuse"


def run_cross_check(package: str, os_name: str, log: Path, modes: dict[str, str] | None = None) -> int:
    """One `cross-check.sh` leg, streamed to the terminal and kept in `log`.
    `modes` picks the leg's `--mode` by OS; absent, the script's default."""
    mode = ["--mode", modes[os_name]] if modes and os_name in modes else []
    with log.open("w", encoding="utf-8") as sink:
        process = subprocess.Popen(
            [str(ROOT / "scripts/cross-check.sh"), package, "--os", os_name, *mode],
            cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
        )
        assert process.stdout is not None
        for line in process.stdout:
            sys.stdout.write(line)
            sink.write(line)
        return process.wait()


def file_digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def seed_id(commit: str, plan_path: Path) -> str:
    return f"{commit[:12]}-{file_digest(plan_path)[:12]}"


def write_state(path: Path, state: dict[str, Any]) -> None:
    """Atomic: a reader sees the previous state or this one, never half of it."""
    path.parent.mkdir(parents=True, exist_ok=True)
    handle, temporary = tempfile.mkstemp(dir=path.parent, prefix=".state-", suffix=".json")
    with os.fdopen(handle, "w", encoding="utf-8") as stream:
        json.dump(state, stream, indent=2, sort_keys=True)
        stream.write("\n")
    os.replace(temporary, path)


#: The state fields a resumed pass appends to, and their types.
STATE_FIELDS: dict[str, type] = {
    "schema_version": int,
    "seed_id": str,
    "repository": dict,
    "pinned": dict,
    "plan": dict,
}


def read_state(path: Path, identity: str | None = None) -> dict[str, Any] | None:
    """The previous attempts, or None when absent, malformed, or another seed's.

    The state decides nothing, so a bad one is replaced rather than repaired:
    the pass re-derives every cell from published proof either way, and only
    the attempt history of the unreadable file is lost.
    """
    try:
        state = schema.loads_strict(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return None
    if not isinstance(state, dict):
        return None
    for name, kind in STATE_FIELDS.items():
        value = state.get(name)
        if type(value) is not kind or (kind is str and not value):
            return None
    if state["schema_version"] != STATE_SCHEMA_VERSION:
        return None
    if identity is not None and state["seed_id"] != identity:
        return None
    if not isinstance(state.get("attempts", {}), dict):
        return None
    return state


@contextlib.contextmanager
def pass_lock(directory: Path) -> Iterator[None]:
    """One pass per seed at a time: a second would race the same rig clones."""
    directory.mkdir(parents=True, exist_ok=True)
    lock = directory / "lock"
    try:
        lock.mkdir()
    except FileExistsError:
        raise SeedError(f"another seed holds {lock}; remove it if no seed is running") from None
    try:
        yield
    finally:
        lock.rmdir()


def render(seed: Pass, hosts: dict[str, str | None], out: Any = None) -> None:
    out = out or sys.stdout
    by_status: dict[str, int] = {}
    for cell in seed.cells:
        by_status[cell.status] = by_status.get(cell.status, 0) + 1
        os_name = next(key for key, value in SEED_ENVIRONMENTS.items() if value == cell.environment)
        host = hosts.get(os_name) or f"no {HOST_VARIABLES[os_name]}"
        print(f"  {cell.status:<11} {cell.key:<55} {host}  {cell.detail}".rstrip(), file=out)
    summary = ", ".join(f"{count} {status}" for status, count in sorted(by_status.items()))
    print(f"\n{len(seed.cells)} cell(s): {summary or 'none'}", file=out)
    if by_status.get("unsupported"):
        print(
            f"{by_status['unsupported']} cell(s) need a gate other than Level 1, a selection of tests, or a companion "
            "suite, which the seed cannot run; they stay unproved for post-merge CI",
            file=out,
        )
    if by_status.get("gap"):
        print(f"{by_status['gap']} governed accepted gap(s): nothing to prove", file=out)


def render_unproved(seed: Pass, out: Any = None) -> None:
    """Every cell still owed, so a nonzero exit names its work."""
    out = out or sys.stdout
    unproved = seed.unproved()
    if not unproved:
        return
    print(f"\n{len(unproved)} cell(s) remain unproved:", file=out)
    for cell in unproved:
        print(f"  {cell.key}  ({cell.status})", file=out)


def run(
    seed: Pass,
    hosts: dict[str, str | None],
    state_path: Path,
    state: dict[str, Any],
    leg: Callable[[str, str, Path], int],
    inbox_only: bool = False,
) -> None:
    attempts: dict[str, list[dict[str, Any]]] = state.setdefault("attempts", {})
    for package, os_name in seed.owing():
        cells = [
            cell for cell in seed.cells
            if cell.package == package and cell.environment == SEED_ENVIRONMENTS[os_name]
            and cell.status in OWING
        ]
        if not cells:  # proved since the pass began, by an earlier refresh
            continue
        if not hosts.get(os_name):
            for cell in cells:
                cell.status, cell.detail = "no-host", f"{HOST_VARIABLES[os_name]} is not set"
            continue
        log = state_path.parent / "logs" / f"{package}-{os_name}-{len(attempts.get(f'{package}/{os_name}', [])) + 1}.log"
        log.parent.mkdir(parents=True, exist_ok=True)
        print(f"\n== {package} on {SEED_ENVIRONMENTS[os_name]} ({hosts[os_name]})", flush=True)
        exit_code = leg(package, os_name, log)
        proved = seed.refresh(cells)
        for cell in cells:
            cell.status, cell.detail = classify(
                exit_code, (cell.package, cell.environment, cell.gate) in proved, inbox_only
            )
        attempts.setdefault(f"{package}/{os_name}", []).append(
            {"exit_code": exit_code, "log": str(log),
             "cells": {cell.key: cell.status for cell in cells}}
        )
        state["cells"] = {cell.key: cell.status for cell in seed.cells}
        write_state(state_path, state)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--os", choices=("windows", "wsl", "all"), default="all")
    parser.add_argument("--revision", default="HEAD", help="the pinned main revision (default: the checkout)")
    parser.add_argument("--plan", action="store_true", help="preview: list the cells and what would run; prove nothing")
    parser.add_argument("--package", action="append", help="limit the pass to this package (repeatable)")
    args = parser.parse_args(argv)

    oses = ["windows", "wsl"] if args.os == "all" else [args.os]
    hosts = {name: os.environ.get(HOST_VARIABLES[name]) or None for name in oses}
    evidence = Path(os.environ.get("BISCUIT_CI_EVIDENCE_DIR") or Path.home() / ".rusty-biscuit/ci-evidence")
    try:
        commit, tree = pin_revision(args.revision, preview=args.plan)
        # One canonical main reading: its authority picks the verifier, its
        # generation the plan, and its credit whether anything is reused.
        decision = evidence_client.activation()
        authority = decision["authority"]
        print(f"evidence generations: {decision['state']} ({decision['reason']}): {decision['detail']}")
        if not decision["credit"]:
            print(
                f"warning: evidence credit and writes are refused ({decision['reason']}): nothing is "
                "reused or published; every owed cell runs and stays unproved",
                file=sys.stderr,
            )
        inbox_only = authority == "r2" and decision["writes"] and not bucket_reader_configured()
        if inbox_only:
            print(
                "warning: no bucket reader is configured on this host: legs submit to the "
                "inbox only, nothing they publish can be verified here, and every owed cell "
                "stays unproved",
                file=sys.stderr,
            )
        if authority == "notes":
            for warning in fetch_notes():
                print(f"warning: {warning}", file=sys.stderr)
        elif authority == "paused":
            print(
                "warning: evidence authority is paused: nothing is reused or published; "
                "every owed cell runs and stays unproved until after cutover",
                file=sys.stderr,
            )
        with tempfile.TemporaryDirectory(prefix="ci-seed-") as scratch:
            plan_path = Path(scratch) / "plan.json"
            plan = resolve_plan(plan_path, generation=decision["plan_generation"])
            identity = seed_id(commit, plan_path)
            directory = evidence / "seed" / identity
            verify = verifier_for(authority) if decision["credit"] else nothing_verified
            seed = Pass(plan_path, plan, commit, oses, set(args.package) if args.package else None, verify)
            if args.package and not seed.cells:
                raise SeedError(f"no {'/'.join(oses)} cell is planned for {', '.join(args.package)}")
            seed.refresh()
            print(f"seed {identity}: {commit[:12]} (tree {tree[:12]}), {', '.join(SEED_ENVIRONMENTS[o] for o in oses)}")
            if args.plan:
                render(seed, hosts)
                return 0
            with pass_lock(directory):
                state_path = directory / "state.json"
                state = read_state(state_path, identity) or {
                    "schema_version": STATE_SCHEMA_VERSION,
                    "seed_id": identity,
                    "repository": {"remote": git("remote", "get-url", "origin")},
                    "pinned": {"revision": commit, "tree": tree},
                    "plan": {"sha256": file_digest(plan_path), "cell_count": len(seed.cells)},
                }
                leg = run_cross_check
                if authority == "r2":
                    leg = functools.partial(run_cross_check, modes=R2_LEG_MODES)
                run(seed, hosts, state_path, state, leg, inbox_only)
                state["cells"] = {cell.key: cell.status for cell in seed.cells}
                write_state(state_path, state)
            print(f"\nseed {identity}: state in {state_path}")
            render(seed, hosts)
            render_unproved(seed)
            return 1 if seed.unproved() else 0
    except SeedError as error:
        print(f"ci-seed: {error}", file=sys.stderr)
        return EXIT_LOCKED if "another seed holds" in str(error) else 2


if __name__ == "__main__":
    sys.exit(main())
