#!/usr/bin/env python3
"""Record hosted producer cells as durable observations.

A scheduled hosted producer proves its own cell (`completion.py`). That proof
lives in workflow artifacts, which nothing outside the run can find, so a
nightly that failed *elsewhere* left the cells it had proved unreachable. This
module turns a finished cell into an observation (`schema.py`) that the same
verifier every other producer feeds can read:

* `emit` runs in the producer job, after its completion step, and writes ONE
  observation file for the cell. A pass needs the gate to have succeeded **and**
  a valid completion record bound to this run; an honest failure needs a real
  report that names a failing test. A cell with no usable report, an unfinished
  or cancelled gate, or a gate that failed outside its tests writes nothing and
  exits nonzero with the reason: interrupted work never earns proof, and nothing
  is fabricated.
* `identities` runs in the scope job, the one job with a `ci-planner`, and
  writes the gate-input identity of every planned cell beside the plan. `emit`
  and `publish` run where no planner is, so they read identities from this
  file and never compute one: a cell the file omits records nothing.
* `publish` runs in a trusted scheduled job that holds `contents: write`. It
  validates every observation of one run, drops invalid ones loudly, groups the
  rest by `(environment, head)`, and hands each group to
  `observation_notes.publish` (local write, fetch, union, non-force push).
* `publish --recent` is recovery: it does the same for the newest
  `RECOVERY_RUNS` completed scheduled runs of `ci.yml` on `main`, so a cell
  whose run never reached (or never finished) its own `publish` is still
  discovered. The nightly's `scope` job runs it with `--no-push` before
  verification, which needs only `actions: read`; `publish-observations` runs
  it with a push so the recovery outlives the run. Republishing an observation
  a note already holds changes nothing.
* `gh_probe` is the discovery-time half: it fetches the cited artifact and
  compares bytes, so a pass earns credit only while its report is retrievable
  and unaltered.

## Conventions this module and the workflows share

* Artifact names are derived, never stored: the junit artifact is
  `junit-<package>-<gate>-<environment>` (`completion.JUNIT_DIRECTORY`, the
  `junit_artifact` output of `cell_contract.py`), the completion artifact is
  `completion-<package>-<gate>-<environment>`, and the observation artifact is
  `observation-<package>-<gate>-<environment>`. The run is the observation's
  `producer.run_id`.
* An observation's `producer.host.label` is the cell's **environment** name. The
  observation document carries no environment (the note it sits under does), so
  this is how a probe that is handed only `(report, observation)` recomputes the
  artifact name.
* A report reference is `{path, sha256, bytes, store: "artifact"}` where `path`
  is the member of the junit artifact (`L1/<package>.xml`). The proof's
  `expected_listing_digest` names the artifact's `expected-<gate>.json` and its
  `completion_record_digest` names `completion.json` in the completion
  artifact.
* `gate-input-identities.json` is `{schema_version, head, plan_digest, cells}`,
  each cell `{package, environment, gate, identity}` in that sort order. It
  travels in the plan artifact and names the plan it was computed for, by the
  digest an observation records as `scope_identity`.
* An emitted file is an envelope `{schema_version, environment, head,
  observation}`: the observation itself cannot say where it belongs.

Python 3.9 stdlib plus this directory only: hosted runners, including Windows
(`PYTHONUTF8=1`), run it.

## Exit status

`emit`: `0` written, `1` refused (reason on stderr, nothing written).
`identities`: `0` written (a cell whose identity is unproved is left out and
named on stderr), `1` refused.
`publish`: `0` everything valid is on the remote, or recorded locally under
`--no-push` (or there was nothing to publish), `3` an observation was rejected
or could not be recorded locally, or (`--recent`) one run's artifacts could not
be collected, `4` recorded locally but the remote refused it, `5` the run's
(or, `--recent`, the run list's) artifacts could not be listed. `4` outranks
`3`.
"""

from __future__ import annotations

import argparse
import hashlib
import io
import json
import os
import platform
import re
import subprocess
import sys
import tempfile
import zipfile
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Callable, Optional

sys.path.insert(0, str(Path(__file__).resolve().parent))

import completion  # noqa: E402
import local_evidence  # noqa: E402
import observation_notes  # noqa: E402
import schema  # noqa: E402

ENVELOPE_VERSION = 1
OBSERVATION_FILE = "observation.json"
COMPLETION_FILE = "completion.json"
IDENTITIES_FILE = "gate-input-identities.json"
IDENTITIES_VERSION = 1

#: Largest member or envelope read from a downloaded artifact. Nothing this
#: module reads is near it; the cap exists so a hostile zip cannot exhaust memory.
MEMBER_LIMIT = 64 * 1024 * 1024
ENVELOPE_LIMIT = 1024 * 1024

#: Artifact listing bounds: `per_page` and the page cap together bound the API
#: calls one run costs. Sized for a full-scope run (at least 1,144 artifacts)
#: and its reruns; kept equal to `artifact_dirs.py` and evidence-client's
#: `hosted.rs`.
PAGE_SIZE = 100
MAX_PAGES = 100

#: How many of the newest completed scheduled runs `publish --recent` collects.
#: Each nightly re-reads this window, so an orphaned observation gets this many
#: nightlies to be recovered before only a manual `--run-id` reaches it.
RECOVERY_RUNS = 5
WORKFLOW_FILE = "ci.yml"
WORKFLOW_PATH = f".github/workflows/{WORKFLOW_FILE}"

EXIT_REFUSED = 1
EXIT_REJECTED = 3
EXIT_LOCAL_ONLY = 4
EXIT_NO_ARTIFACTS = 5

LOCAL_ONLY_MESSAGE = "hosted observations are local to this runner; remote reuse unavailable"

#: Fetches one GitHub API path and returns the response body. Injected so tests
#: and the probe never need the network.
Fetch = Callable[[str], bytes]


class HostedError(Exception):
    """An observation could not be built, or an artifact could not be read."""


# ---------------------------------------------------------------------------
# Names
# ---------------------------------------------------------------------------


def junit_artifact(package: str, gate: str, environment: str) -> str:
    return completion.JUNIT_DIRECTORY.format(
        package=package, gate=gate, environment=environment
    )


def completion_artifact(package: str, gate: str, environment: str) -> str:
    return f"completion-{package}-{gate}-{environment}"


def observation_artifact(package: str, gate: str, environment: str) -> str:
    return f"observation-{package}-{gate}-{environment}"


def expected_member(gate: str) -> str:
    return f"expected-{gate}.json"


# ---------------------------------------------------------------------------
# emit
# ---------------------------------------------------------------------------


@dataclass
class RunContext:
    """What the workflow knows about the run that produced the cell."""

    run_id: str
    attempt: int
    workflow: str
    host_os: str = ""
    host_kernel: str = ""


def workflow_path(reference: str) -> str:
    """`.github/workflows/ci.yml` from `owner/repo/.github/workflows/ci.yml@ref`."""
    path = reference.split("@", 1)[0]
    marker = path.find(".github/")
    return path[marker:] if marker >= 0 else path


def _digest(path: Path) -> tuple[str, int]:
    content = path.read_bytes()
    return hashlib.sha256(content).hexdigest(), len(content)


def _combine(cells: list[dict[str, Any]]) -> dict[str, Any]:
    """One cell from several invocations of the same gate and package."""
    if len(cells) == 1:
        return cells[0]
    combined = dict(cells[0])
    combined["counts"] = {
        name: sum(cell["counts"][name] for cell in cells) for name in schema.COUNT_FIELDS
    }
    combined["duration_s"] = sum(cell["duration_s"] for cell in cells)
    combined["outcome"] = "fail" if any(cell["outcome"] == "fail" for cell in cells) else "pass"
    combined["exit_code"] = next((cell["exit_code"] for cell in cells if cell["exit_code"]), 0)
    failed = sorted({name for cell in cells for name in cell.get("failed_tests", [])})
    combined.pop("failed_tests", None)
    combined.pop("failure_detail_truncated", None)
    if len(failed) > schema.FAILURE_DETAIL_LIMIT:
        combined["failed_tests"] = failed[: schema.FAILURE_DETAIL_LIMIT]
        combined["failure_detail_truncated"] = True
    elif failed:
        combined["failed_tests"] = failed
    return combined


def _completion_record(
    path: Optional[Path],
    package: str,
    environment: str,
    gate: str,
    head: str,
    run: RunContext,
    cargo: bool = True,
) -> tuple[dict[str, Any], str]:
    """The record, validated and bound to this cell and run, with its digest.

    A companion-only cell (`cargo` false) runs no nextest, so its record
    names no nextest version; its case listing is its provenance.
    """
    if path is None or not path.is_file():
        raise HostedError(
            "the gate succeeded but its completion record is absent, so the cell is "
            "unproven and earns no observation"
        )
    content = path.read_bytes()
    try:
        record = schema.loads_strict(content.decode("utf-8"))
    except (UnicodeDecodeError, ValueError) as error:
        raise HostedError(f"the completion record is not valid JSON: {error}") from error
    problems = schema.validate_completion_record(record)
    if problems:
        raise HostedError(f"the completion record is invalid: {problems[0]}")
    expected = {
        "package": package,
        "environment": environment,
        "gate": gate,
        "head": head,
        "run": run.run_id,
        "attempt": run.attempt,
    }
    for name, value in expected.items():
        if record[name] != value:
            raise HostedError(
                f"the completion record's {name} is {record[name]!r}, this cell's is "
                f"{value!r}; a record from another cell or run proves nothing here"
            )
    if cargo and (not isinstance(record.get("nextest_version"), str) or not record["nextest_version"]):
        raise HostedError("the completion record names no nextest version")
    return record, hashlib.sha256(content).hexdigest()


def _expected_manifest(stage: Path, gate: str) -> tuple[Optional[dict[str, Any]], Optional[str]]:
    return _staged_object(stage, expected_member(gate))


def _staged_object(stage: Path, member: str) -> tuple[Optional[dict[str, Any]], Optional[str]]:
    """`<stage>/<member>` when it is a strict JSON object, and its digest."""
    path = stage / member
    if not path.is_file():
        return None, None
    content = path.read_bytes()
    try:
        document = schema.loads_strict(content.decode("utf-8"))
    except (UnicodeDecodeError, ValueError):
        return None, None
    return (document if isinstance(document, dict) else None), hashlib.sha256(content).hexdigest()


def _proven_backends(stage: Path) -> set[str]:
    path = stage / local_evidence.BACKEND_PROOFS_FILE
    if not path.is_file():
        return set()
    try:
        document = schema.loads_strict(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return set()
    if not isinstance(document, dict):
        return set()
    return {
        name
        for name, entry in document.items()
        if isinstance(entry, dict) and entry.get("proven") is True
    }


#: The domain tag of [`maintenance_gate_identity`]'s document. Mirrors
#: `MAINTENANCE_IDENTITY_DOMAIN` in the evidence client's
#: `qualification/maintenance.rs`.
MAINTENANCE_IDENTITY_DOMAIN = "maintenance-gate-input/v1"


def _maintenance_bearing(planned: dict[str, Any]) -> bool:
    return any(isinstance(companion, dict) and "maintenance" in companion for companion in planned.get("companions", []))


def maintenance_gate_identity(plan: dict[str, Any], planned: dict[str, Any], head: str) -> str:
    """The `gate_input_identity` a maintenance-bearing cell records.

    Mirrors `qualification::maintenance::maintenance_gate_identity`: the
    identity of `{domain, environment, gate, mode, test_filter?, filter_kind?,
    attachments: [{name, identity, inputs}] sorted, ordinary?}`, where `identity` is the
    plan record's and `inputs` the committed identity of exactly its declared
    input paths; a mixed cell's `ordinary` is its Cargo gate-input identity,
    or `tree-<tree>` when the plan declares no closure.

    ## Errors

    Raises [`local_evidence.IdentityUnproved`].
    """
    attachments = sorted(
        (
            companion["name"],
            schema.companion_identity(companion),
            local_evidence.path_identity(companion["maintenance"]["inputs"], head),
        )
        for companion in planned.get("companions", [])
        if "maintenance" in companion
    )
    companions_only = bool(planned.get("companions_only"))
    document: dict[str, Any] = {
        "domain": MAINTENANCE_IDENTITY_DOMAIN,
        "environment": planned["environment"],
        "gate": planned["gate"],
        "mode": "companions-only" if companions_only else "mixed",
        "attachments": [
            {"name": name, "identity": record, "inputs": inputs} for name, record, inputs in attachments
        ],
    }
    schema.write_narrowing(document, planned)
    if not companions_only:
        document["ordinary"] = (
            local_evidence.gate_input_identity(plan, planned["package"], planned["gate"], head)
            if local_evidence.cell_input_paths(plan, planned["package"]) is not None
            else "tree-" + local_evidence.git("rev-parse", f"{head}^{{tree}}")
        )
    return schema.identity(schema.canonical(document))


# ---------------------------------------------------------------------------
# identities
# ---------------------------------------------------------------------------


def _cell_key(cell: dict[str, Any]) -> tuple[str, str, str]:
    return cell["package"], cell["environment"], cell["gate"]


def recorded_identity(plan: dict[str, Any], planned: dict[str, Any]) -> str:
    """The `gate_input_identity` an observation of `planned` at the plan's
    head records. Mirrors `qualification::maintenance::recorded_identity`.

    ## Errors

    Raises [`local_evidence.IdentityUnproved`].
    """
    package, gate, head = planned["package"], planned["gate"], plan["head"]
    if _maintenance_bearing(planned):
        return maintenance_gate_identity(plan, planned, head)
    if local_evidence.cell_input_paths(plan, package) is None:
        return schema.identity(f"{package}/{gate}")
    return local_evidence.gate_input_identity(plan, package, gate, head)


def planned_identities(plan: dict[str, Any]) -> tuple[dict[str, Any], list[str]]:
    """The identities document of `plan`, and why each cell it omits has none."""
    cells, omitted = [], []
    for planned in sorted(plan["cells"], key=_cell_key):
        package, environment, gate = _cell_key(planned)
        try:
            identity = recorded_identity(plan, planned)
        except local_evidence.IdentityUnproved as why:
            omitted.append(f"{package}/{environment}/{gate}: {why}")
            continue
        cells.append({"package": package, "environment": environment, "gate": gate, "identity": identity})
    return {
        "schema_version": IDENTITIES_VERSION,
        "head": plan["head"],
        "plan_digest": schema.identity(schema.canonical(plan)),
        "cells": cells,
    }, omitted


@dataclass
class Identities:
    """A read identities document."""

    head: str
    plan_digest: str
    cells: dict[tuple[str, str, str], str]


_SHA256 = re.compile(r"[0-9a-f]{64}")


def load_identities(path: Path) -> Identities:
    """Read the document [`planned_identities`] writes.

    ## Errors

    Raises [`HostedError`], naming the file and the member, for anything but
    that exact shape: an absent, unknown, null, or mistyped member, another
    version, or cells that are unsorted or repeated.
    """

    def refuse(where: str, why: str) -> HostedError:
        return HostedError(f"{path.name}: {where or 'the document'} {why}")

    def members(value: Any, where: str, names: set[str]) -> dict[str, Any]:
        if not isinstance(value, dict):
            raise refuse(where, "must be an object")
        for name in sorted(value.keys() ^ names):
            raise refuse(f"{where}/{name}", "is required" if name in names else "is not a known member")
        return value

    try:
        if path.stat().st_size > ENVELOPE_LIMIT * 8:
            raise refuse("", f"is larger than {ENVELOPE_LIMIT * 8} bytes")
        document = schema.loads_strict(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as error:
        raise refuse("", f"is unreadable: {error}") from error
    members(document, "", {"schema_version", "head", "plan_digest", "cells"})
    version = document["schema_version"]
    if type(version) is not int or version != IDENTITIES_VERSION:
        raise refuse("/schema_version", f"is {version!r}, not {IDENTITIES_VERSION}")
    if not isinstance(document["head"], str) or not _HEAD.fullmatch(document["head"]):
        raise refuse("/head", "is not a full Git object ID")
    if not isinstance(document["plan_digest"], str) or not _SHA256.fullmatch(document["plan_digest"]):
        raise refuse("/plan_digest", "is not a SHA-256")
    if not isinstance(document["cells"], list):
        raise refuse("/cells", "must be a list")
    cells: dict[tuple[str, str, str], str] = {}
    previous: tuple[str, str, str] | None = None
    for index, entry in enumerate(document["cells"]):
        where = f"/cells/{index}"
        members(entry, where, {"package", "environment", "gate", "identity"})
        for name in ("package", "environment", "gate"):
            if not isinstance(entry[name], str) or not entry[name]:
                raise refuse(f"{where}/{name}", "must be a non-empty string")
        if not isinstance(entry["identity"], str) or not _SHA256.fullmatch(entry["identity"]):
            raise refuse(f"{where}/identity", "is not a SHA-256")
        key = _cell_key(entry)
        if previous is not None and key <= previous:
            raise refuse(where, "is out of order or repeated")
        cells[key] = entry["identity"]
        previous = key
    return Identities(document["head"], document["plan_digest"], cells)


def _identity_of(identities: Identities, plan_digest: str, head: str, key: tuple[str, str, str]) -> str:
    """The identity `identities` states for one cell of one plan.

    ## Errors

    Raises [`HostedError`] when the document describes another head or plan,
    or omits the cell.
    """
    if identities.head != head:
        raise HostedError(f"{IDENTITIES_FILE} describes head {identities.head[:12]}, not {head[:12]}")
    if identities.plan_digest != plan_digest:
        raise HostedError(f"{IDENTITIES_FILE} describes plan {identities.plan_digest[:12]}, not {plan_digest[:12]}")
    if key not in identities.cells:
        raise HostedError(f"{IDENTITIES_FILE} states no identity for {'/'.join(key)}, so nothing can be recorded for it")
    return identities.cells[key]


def _sum(values: list[Any]) -> Any:
    numbers = [value for value in values if isinstance(value, (int, float)) and not isinstance(value, bool)]
    if all(isinstance(number, int) for number in numbers):
        return sum(numbers)
    return float(sum(float(number) for number in numbers))


def maintenance_cell(
    plan: dict[str, Any],
    planned: dict[str, Any],
    head: str,
    stage: Path,
    cargo: Optional[dict[str, Any]],
    identity: Optional[str] = None,
) -> tuple[dict[str, Any], bool]:
    """The cell of a maintenance-bearing run, and whether its case report was staged.

    Mirrors `recording::staged::maintenance_cell`: the staged
    `companions.json` is read against every attachment of `planned`, its case
    counts and durations are added to the Rust half (`cargo`, a mixed cell's
    combined nextest cell), and `report` names the case report. A missing
    report leaves the cell `partial`; a malformed one raises. `identity` is the
    cell's identity when the caller already has it.
    """
    package, gate = planned["package"], planned["gate"]
    report = schema.companion_report_path(gate, package)
    path = stage / report
    label = f"{package}/{planned['environment']}/{gate}"
    results: Optional[dict[str, Any]] = None
    if path.is_file():
        try:
            document = schema.loads_strict(path.read_text(encoding="utf-8"))
        except (UnicodeDecodeError, ValueError) as error:
            raise HostedError(f"{report}: is not strict JSON ({error})") from error
        if not isinstance(document, dict):
            raise HostedError(f"{report}: must be a JSON object keyed by suite")
        results = {"total": 0, "passed": 0, "failed": 0, "failing": [], "durations": []}
        for companion in planned.get("companions", []):
            if "maintenance" not in companion:
                continue
            where = f"{report} {companion['name']}"
            malformed = [
                problem
                for problem in schema.maintenance_result_problems(
                    where, document.get(companion["name"]), label, companion, gate
                )
                if not problem.startswith("completion-companion-failed")
            ]
            if malformed:
                raise HostedError(malformed[0])
            entry = document[companion["name"]]
            for case in companion["maintenance"]["cases"] if gate != "lint" else []:
                result = entry["cases"][case]
                results["total"] += 1
                if result["outcome"] == "pass":
                    results["passed"] += 1
                else:
                    results["failed"] += 1
                    results["failing"].append(f"{companion['name']}::{case}")
                results["durations"].append(result["duration_s"])
    cargo_counts = (cargo or {}).get("counts", {})
    case_counts = (
        dict(zip(schema.COUNT_FIELDS, (results["total"], results["passed"], results["failed"], 0, 0)))
        if results is not None
        else {name: 0 for name in schema.COUNT_FIELDS}
    )
    counts = {name: cargo_counts.get(name, 0) + case_counts[name] for name in schema.COUNT_FIELDS}
    cargo_complete = cargo is None or cargo.get("completion") == "complete"
    cases_failed = results is None or results["failed"] > 0
    outcome = "fail" if (cargo or {}).get("outcome") == "fail" or cases_failed else "pass"
    cargo_exit = (cargo or {}).get("exit_code", 0)
    durations = ([cargo["duration_s"]] if cargo is not None and "duration_s" in cargo else []) + (
        results["durations"] if results is not None else []
    )
    failing = sorted(set((cargo or {}).get("failed_tests", [])) | set(results["failing"] if results else []))
    truncated = (cargo or {}).get("failure_detail_truncated") is True
    cell = {key: value for key, value in (cargo or {}).items() if key not in ("failed_tests", "failure_detail_truncated")}
    cell.update({
        "package": package,
        "gate": gate,
        "outcome": outcome,
        "exit_code": cargo_exit if cargo_exit else int(cases_failed),
        "completion": "complete" if cargo_complete and results is not None else "partial",
        "counts": counts,
        "duration_s": _sum(durations) if durations else 0,
        "gate_input_identity": identity or maintenance_gate_identity(plan, planned, head),
        "backends": (cargo or {}).get("backends", []),
        "report": report,
    })
    if truncated or len(failing) > schema.FAILURE_DETAIL_LIMIT:
        cell["failed_tests"] = failing[: schema.FAILURE_DETAIL_LIMIT]
        cell["failure_detail_truncated"] = True
    elif failing:
        cell["failed_tests"] = failing
    return cell, results is not None


def build_observation(
    plan: dict[str, Any],
    cell_id: str,
    stage: Path,
    completion_path: Optional[Path],
    gate_outcome: str,
    run: RunContext,
    identities: Identities,
    *,
    checkout: Optional[str] = None,
) -> dict[str, Any]:
    """The envelope for one finished hosted cell. `identities` is the scope
    job's document; the producer has no planner to compute one with.

    ## Errors

    Raises [`HostedError`] for every case that must produce no observation: an
    unknown or unplanned cell, a cell `identities` does not cover, a checkout that is not the tested revision, a
    gate that did not finish (`cancelled`, `skipped`, empty), a missing or
    unreadable report, a pass without a valid completion record, a failure the
    report cannot attribute, and an observation the schema would reject.
    """
    parts = cell_id.rsplit("/", 2)
    if len(parts) != 3:
        raise HostedError(f"{cell_id!r} is not package/environment/gate")
    package, environment, gate = parts
    planned = next(
        (
            cell
            for cell in plan["cells"]
            if (cell["package"], cell["environment"], cell["gate"]) == (package, environment, gate)
        ),
        None,
    )
    if planned is None:
        raise HostedError(f"{cell_id} is not a cell of the resolved plan")
    if gate not in local_evidence.RECORDABLE_GATES:
        raise HostedError(f"{gate} produces no report, so {cell_id} has nothing to record")
    if gate_outcome not in ("success", "failure"):
        raise HostedError(
            f"the gate step of {cell_id} ended {gate_outcome or 'unknown'}; interrupted "
            "work earns no observation"
        )
    head = plan["head"]
    scope_identity = schema.identity(schema.canonical(plan))
    identity = _identity_of(identities, scope_identity, head, (package, environment, gate))
    try:
        actual = local_evidence.revision(checkout or "HEAD")
    except (ValueError, OSError, subprocess.SubprocessError) as error:
        raise HostedError(f"the checkout does not resolve: {error}") from error
    if actual != head:
        raise HostedError(
            f"the checkout is {actual[:12]}, the plan tested {head[:12]}; an observation "
            "binds to the revision the plan names"
        )

    records = [
        record
        for record in local_evidence.staged_records(stage)
        if record.get("package") == package
        and record.get("tier") == gate
        and record.get("environment") in ("", None, environment)
    ]
    # A companion-only cell runs no nextest, so its case results are its
    # only report; any other cell needs its Rust report.
    companions_only = bool(planned.get("companions_only")) and _maintenance_bearing(planned)
    if not records and not companions_only:
        raise HostedError(f"{stage} stages no {gate} report for {package}")
    proven = _proven_backends(stage)
    pass_record: Optional[dict[str, Any]] = None
    completion_digest: Optional[str] = None
    if gate_outcome == "success":
        pass_record, completion_digest = _completion_record(
            completion_path, package, environment, gate, head, run, cargo=not companions_only
        )
        proven |= set(pass_record.get("backends", []))
    required = {(package, gate): list(planned.get("backends", []))}
    cells = []
    for staged in records:
        if staged.get("report_present") is False:
            raise HostedError(f"{package} {gate} ran but staged no report; nothing to cite")
        cell = local_evidence.receipt_cell(staged, stage, plan, head, proven, required, identity)
        if cell["completion"] != "complete":
            raise HostedError(
                f"the {gate} report of {package} ({staged.get('xml')}) is missing, "
                "unreadable, or attributes no failing test"
                + (" or no backend drove a test" if gate in local_evidence.BACKEND_PROVEN_GATES else "")
                + "; the cell is partial and earns no observation"
            )
        cells.append(cell)
    combined = _combine(cells) if cells else None
    if _maintenance_bearing(planned):
        combined, staged_cases = maintenance_cell(plan, planned, head, stage, combined, identity)
        if not staged_cases:
            raise HostedError(
                f"{stage} stages no case report {schema.companion_report_path(gate, package)} for "
                f"{cell_id}; the cell is partial and earns no observation"
            )
    assert combined is not None, "a cell with no Rust report is companion-only"
    cell = combined
    if gate_outcome == "success" and (
        cell["outcome"] != "pass" or cell["counts"]["failed"] or cell["counts"]["errored"]
    ):
        raise HostedError("the gate succeeded but its report records a failure; contradictory")
    if gate_outcome == "failure" and cell["outcome"] != "fail":
        raise HostedError(
            "the gate failed but its report records no failing test, so the failure is "
            "outside the tests and not an observation"
        )
    schema.write_narrowing(cell, planned)

    reports = []
    cited = [staged["xml"] for staged in records]
    if _maintenance_bearing(planned):
        cited.append(schema.companion_report_path(gate, package))
    for reference in cited:
        digest, size = _digest(stage / reference)
        reports.append({"path": reference, "sha256": digest, "bytes": size, "store": "artifact"})

    manifest, listing_digest = _expected_manifest(stage, gate)
    proof: dict[str, str] = {}
    if companions_only:
        # The case-only proof: the attached case listing and the completion
        # record, with no nextest version or target.
        listing_member = f"{schema.companion_stage_dir(gate, package)}/{schema.COMPANIONS_EXPECTED_FILE}"
        listing, case_listing_digest = _staged_object(stage, listing_member)
        if listing is not None and case_listing_digest is not None:
            proof["expected_listing_digest"] = case_listing_digest
            if completion_digest is not None:
                proof["completion_record_digest"] = completion_digest
        elif gate_outcome == "success":
            raise HostedError(f"the case listing {listing_member} is absent or unreadable")
    elif gate_outcome == "success":
        if manifest is None or listing_digest is None:
            raise HostedError(f"the expected listing {expected_member(gate)} is absent or unreadable")
        if not isinstance(manifest.get("target"), str) or not manifest["target"]:
            raise HostedError("the expected listing names no target")
        assert pass_record is not None and completion_digest is not None
        proof = {
            "nextest_version": pass_record["nextest_version"],
            "target": manifest["target"],
            "expected_listing_digest": listing_digest,
            "completion_record_digest": completion_digest,
        }
    elif (
        manifest is not None
        and listing_digest is not None
        and isinstance(manifest.get("target"), str)
        and manifest["target"]
        and isinstance(manifest.get("nextest_version"), str)
        and manifest["nextest_version"]
    ):
        # A failure needs no proof; what the listing does show is kept.
        proof = {
            "nextest_version": manifest["nextest_version"],
            "target": manifest["target"],
            "expected_listing_digest": listing_digest,
        }

    host = {
        "os": run.host_os or platform.system(),
        "kernel": run.host_kernel or f"{platform.system()} {platform.release()}",
        "label": environment,
    }
    body: dict[str, Any] = {
        "producer": {
            "kind": "hosted",
            "host": host,
            "workflow": run.workflow,
            "run_id": run.run_id,
            "attempt": run.attempt,
        },
        "base": plan["base"],
        "scope_identity": scope_identity,
        "completion": "complete",
        "cell": cell,
        "reports": reports,
    }
    if proof:
        body["proof"] = proof
    features = local_evidence._planned_features(plan, planned)
    if features:
        body["features"] = features
    observation = observation_notes.with_identity(body)
    problems = schema.validate_observation(observation, environment)
    if problems:
        raise HostedError(f"the observation would be invalid: {problems[0]}")
    return {
        "schema_version": ENVELOPE_VERSION,
        "environment": environment,
        "head": head,
        "observation": observation,
    }


def write_atomic(path: Path, document: dict[str, Any]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_name(path.name + ".tmp")
    temporary.write_text(schema.canonical(document) + "\n", encoding="utf-8")
    os.replace(temporary, path)


# ---------------------------------------------------------------------------
# publish
# ---------------------------------------------------------------------------


@dataclass
class Loaded:
    path: Path
    environment: str
    head: str
    observation: dict[str, Any]


@dataclass
class PublishSummary:
    """What a publication did, for the exit status and the step log."""

    published: list[str] = field(default_factory=list)
    #: Recorded in the local notes because no remote was asked for.
    recorded: list[str] = field(default_factory=list)
    local_only: list[str] = field(default_factory=list)
    rejected: list[str] = field(default_factory=list)
    unrecorded: list[str] = field(default_factory=list)
    error: Optional[str] = None

    @property
    def exit_status(self) -> int:
        if self.local_only:
            return EXIT_LOCAL_ONLY
        if self.rejected or self.unrecorded:
            return EXIT_REJECTED
        return 0


_HEAD = re.compile(r"[0-9a-f]{40}")


def _commit_exists(head: str, repo: Optional[Path]) -> bool:
    result = subprocess.run(
        ["git", "cat-file", "-e", f"{head}^{{commit}}"],
        cwd=repo, capture_output=True, timeout=30,
    )
    return result.returncode == 0


def load_envelopes(
    root: Path, *, repo: Optional[Path] = None, run_id: Optional[str] = None
) -> tuple[list[Loaded], list[str]]:
    """Every valid envelope under `root`, and a reason for each file that is not.

    A file is rejected, never repaired: a malformed observation is never
    published. Duplicate observations (the same id) are kept once.
    """
    loaded: dict[str, Loaded] = {}
    rejected: list[str] = []
    for path in sorted(root.rglob("*.json")):
        label = str(path.relative_to(root))
        if path.is_symlink() or not path.is_file():
            rejected.append(f"{label}: not a regular file")
            continue
        if path.stat().st_size > ENVELOPE_LIMIT:
            rejected.append(f"{label}: larger than {ENVELOPE_LIMIT} bytes")
            continue
        try:
            document = schema.loads_strict(path.read_text(encoding="utf-8"))
        except (OSError, UnicodeDecodeError, ValueError) as error:
            rejected.append(f"{label}: unreadable: {error}")
            continue
        reason = _envelope_problem(document, repo, run_id)
        if reason:
            rejected.append(f"{label}: {reason}")
            continue
        loaded.setdefault(
            document["observation"]["observation_id"],
            Loaded(path, document["environment"], document["head"], document["observation"]),
        )
    return list(loaded.values()), rejected


def _envelope_problem(document: Any, repo: Optional[Path], run_id: Optional[str]) -> Optional[str]:
    if not isinstance(document, dict) or set(document) != {
        "schema_version", "environment", "head", "observation",
    }:
        return "not an observation envelope"
    if type(document["schema_version"]) is not int or document["schema_version"] != ENVELOPE_VERSION:
        return f"envelope version {document['schema_version']!r} is not {ENVELOPE_VERSION}"
    environment = document["environment"]
    if environment not in schema.ENVIRONMENTS:
        return f"unknown environment {environment!r}"
    head = document["head"]
    if not isinstance(head, str) or not _HEAD.fullmatch(head):
        return "head is not a full Git object ID"
    observation = document["observation"]
    problems = schema.validate_observation(observation, environment)
    if problems:
        return problems[0]
    producer = observation["producer"]
    if producer["kind"] != "hosted":
        return f"producer kind {producer['kind']!r} is not hosted"
    if producer["host"].get("label") != environment:
        return "host label is not the cell's environment, so its artifact cannot be derived"
    if run_id is not None and producer["run_id"] != run_id:
        return f"belongs to run {producer['run_id']}, not {run_id}"
    if any(report["store"] != "artifact" for report in observation["reports"]):
        return "cites a report that is not an artifact"
    if not _commit_exists(head, repo):
        return f"head {head[:12]} is not in this checkout"
    return None


def _identity_problem(item: Loaded, identities: Identities) -> Optional[str]:
    cell = item.observation["cell"]
    try:
        stated = _identity_of(
            identities, item.observation["scope_identity"], item.head, (cell["package"], item.environment, cell["gate"])
        )
    except HostedError as error:
        return str(error)
    if cell["gate_input_identity"] != stated:
        return f"records gate inputs {cell['gate_input_identity'][:12]}, and {IDENTITIES_FILE} states {stated[:12]}"
    return None


def publish_directory(
    root: Path,
    *,
    repo: Optional[Path] = None,
    remote: Optional[str] = "origin",
    run_id: Optional[str] = None,
    identities: Optional[Identities] = None,
    publisher: Callable[..., Any] = observation_notes.publish,
    **publish_options: Any,
) -> PublishSummary:
    """Publish every valid observation under `root`.

    Groups are published independently, so one group's remote failure does not
    withhold another's. With `identities`, an observation that document does
    not vouch for is rejected. Re-running over the same directory publishes nothing
    new: the collection union drops a republished observation.
    """
    summary = PublishSummary()
    loaded, rejected = load_envelopes(root, repo=repo, run_id=run_id)
    if identities is not None:
        vouched = []
        current = [item for item in loaded if item.observation["scope_identity"] == identities.plan_digest]
        if current and len(current) < len(loaded):
            # Rerunning every job plans again, and the run still lists what the
            # earlier attempt recorded (and published) under its own plan.
            print(
                f"hosted_observations: leaving out {len(loaded) - len(current)} observation(s) of an earlier "
                "attempt's plan"
            )
            loaded = current
        for item in loaded:
            reason = _identity_problem(item, identities)
            if reason:
                rejected.append(f"{item.path.relative_to(root)}: {reason}")
            else:
                vouched.append(item)
        loaded = vouched
    summary.rejected = rejected
    for reason in rejected:
        print(f"hosted_observations: rejected {reason}", file=sys.stderr)
    groups: dict[tuple[str, str], list[Loaded]] = {}
    for item in loaded:
        groups.setdefault((item.environment, item.head), []).append(item)
    for (environment, head), items in sorted(groups.items()):
        observations = [item.observation for item in items]
        try:
            result = publisher(
                environment, head, observations, remote=remote, repo=repo, **publish_options
            )
        except (observation_notes.PublicationError, subprocess.SubprocessError, OSError) as error:
            summary.unrecorded.append(f"{environment}@{head[:12]}: {error}")
            print(
                f"hosted_observations: nothing recorded for {environment}@{head[:12]}: {error}",
                file=sys.stderr,
            )
            continue
        ids = [observation["observation_id"] for observation in observations]
        if result.published:
            summary.published.extend(ids)
            print(f"hosted_observations: published {len(ids)} observation(s) for {environment}@{head[:12]}")
        elif remote is None:
            summary.recorded.extend(ids)
            print(f"hosted_observations: recorded {len(ids)} observation(s) locally for {environment}@{head[:12]}")
        else:
            summary.local_only.extend(ids)
            summary.error = result.error
            print(
                f"hosted_observations: {LOCAL_ONLY_MESSAGE} "
                f"({environment}@{head[:12]}): {result.error}",
                file=sys.stderr,
            )
    if not loaded and not rejected:
        print("hosted_observations: no observations to publish")
    return summary


# ---------------------------------------------------------------------------
# GitHub artifacts
# ---------------------------------------------------------------------------


def gh_fetch(path: str) -> bytes:
    """`gh api <path>`, as bytes. Needs `GH_TOKEN` on a runner."""
    try:
        result = subprocess.run(
            ["gh", "api", path], capture_output=True, timeout=180, check=False
        )
    except (OSError, subprocess.SubprocessError) as error:
        raise HostedError(f"gh api {path} could not run: {error}") from error
    if result.returncode != 0:
        detail = result.stderr.decode("utf-8", "replace").strip().splitlines()
        raise HostedError(f"gh api {path} failed: {detail[-1] if detail else result.returncode}")
    return result.stdout


def list_artifacts(repository: str, run_id: str, fetch: Fetch) -> list[dict[str, Any]]:
    """Every artifact of a run, page by page, up to `MAX_PAGES`.

    Complete when `total_count` entries are listed, so a full last page ends
    it; a short page before that, or a missing or oversized `total_count`, is
    refused.
    """
    found: list[dict[str, Any]] = []
    listed = 0
    for page in range(1, MAX_PAGES + 1):
        body = fetch(
            f"repos/{repository}/actions/runs/{run_id}/artifacts?per_page={PAGE_SIZE}&page={page}"
        )
        try:
            document = json.loads(body)
        except ValueError as error:
            raise HostedError(f"the artifact listing is not JSON: {error}") from error
        batch = document.get("artifacts") if isinstance(document, dict) else None
        if not isinstance(batch, list):
            raise HostedError("the artifact listing has no artifacts list")
        total = document.get("total_count")
        if not isinstance(total, int) or isinstance(total, bool) or total < 0:
            raise HostedError(f"artifact listing page {page}: total_count must be a non-negative integer, not {total!r}")
        if total > MAX_PAGES * PAGE_SIZE:
            raise HostedError(f"run {run_id} has {total} artifacts, more than {MAX_PAGES * PAGE_SIZE}")
        if len(batch) > PAGE_SIZE:
            raise HostedError(f"artifact listing page {page} holds more than {PAGE_SIZE} artifacts")
        found.extend(entry for entry in batch if isinstance(entry, dict))
        listed += len(batch)
        if listed > total or (listed < total and len(batch) < PAGE_SIZE):
            raise HostedError(f"artifact listing page {page}: total_count is {total}, but {listed} artifacts are listed")
        if listed == total:
            return found
    raise HostedError(f"run {run_id} has more than {MAX_PAGES * PAGE_SIZE} artifacts")


def _members(archive: bytes) -> dict[str, tuple[str, int]]:
    """`{member: (sha256, bytes)}` for every file in a zip, size-capped."""
    members: dict[str, tuple[str, int]] = {}
    with zipfile.ZipFile(io.BytesIO(archive)) as zipped:
        for info in zipped.infolist():
            if info.is_dir():
                continue
            if info.file_size > MEMBER_LIMIT:
                continue
            content = zipped.read(info)
            members[info.filename.replace("\\", "/")] = (
                hashlib.sha256(content).hexdigest(), len(content),
            )
    return members


def collect_run(
    repository: str, run_id: str, destination: Path, fetch: Fetch = gh_fetch
) -> list[str]:
    """Download this run's `observation-*` artifacts under `destination`.

    Each artifact gets its own subdirectory, and only top-level files of a
    bounded size are written: a downloaded zip is untrusted data. Expired
    artifacts are skipped with a message.
    """
    names = []
    for artifact in list_artifacts(repository, run_id, fetch):
        name = artifact.get("name")
        if not isinstance(name, str) or not name.startswith("observation-"):
            continue
        if artifact.get("expired") is True:
            print(f"hosted_observations: {name} has expired and cannot be published", file=sys.stderr)
            continue
        if type(artifact.get("id")) is not int:
            continue
        archive = fetch(f"repos/{repository}/actions/artifacts/{artifact['id']}/zip")
        target = destination / re.sub(r"[^A-Za-z0-9._-]", "_", name)
        target.mkdir(parents=True, exist_ok=True)
        with zipfile.ZipFile(io.BytesIO(archive)) as zipped:
            for info in zipped.infolist():
                member = info.filename
                if (
                    info.is_dir()
                    or "/" in member
                    or "\\" in member
                    or member.startswith(".")
                    or info.file_size > ENVELOPE_LIMIT
                ):
                    continue
                (target / member).write_bytes(zipped.read(info))
        names.append(name)
    return names


def recent_scheduled_runs(
    repository: str, fetch: Fetch = gh_fetch, limit: int = RECOVERY_RUNS, event: str = "schedule"
) -> list[str]:
    """The ids of the newest `limit` completed scheduled `ci.yml` runs on `main`.

    Only a scheduled run on `main` executes default-branch code and records
    observations, so the query's filters are re-checked on every entry: another
    event, workflow, branch, or repository, or a run still in progress, is never
    collected whatever the API returned. Its conclusion is deliberately not
    checked; a failed or cancelled nightly is exactly the run whose finished
    cells need recovering.
    """
    body = fetch(
        f"repos/{repository}/actions/workflows/{WORKFLOW_FILE}/runs"
        f"?event={event}&branch=main&status=completed&per_page={limit}"
    )
    try:
        document = json.loads(body)
    except ValueError as error:
        raise HostedError(f"the run listing is not JSON: {error}") from error
    runs = document.get("workflow_runs") if isinstance(document, dict) else None
    if not isinstance(runs, list):
        raise HostedError("the run listing has no workflow_runs list")
    kept = [
        run for run in runs
        if isinstance(run, dict)
        and run.get("event") == event
        and run.get("path") == WORKFLOW_PATH
        and run.get("head_branch") == "main"
        and run.get("status") == "completed"
        and isinstance(run.get("repository"), dict)
        and run["repository"].get("full_name") == repository
        and type(run.get("id")) is int
    ]
    kept.sort(key=lambda run: run["id"], reverse=True)
    return [str(run["id"]) for run in kept[:limit]]


def recover_recent(
    repository: str,
    *,
    remote: Optional[str] = "origin",
    repo: Optional[Path] = None,
    fetch: Fetch = gh_fetch,
    limit: int = RECOVERY_RUNS,
    main_recovery: bool = False,
) -> PublishSummary:
    """Publish the observations of every run `recent_scheduled_runs` names.

    Each run is collected and validated exactly as `publish --run-id` would,
    and one run that cannot be collected is reported without withholding the
    others.

    ## Errors

    Raises [`HostedError`] when the run list itself cannot be read.
    """
    summary = PublishSummary()
    runs = recent_scheduled_runs(repository, fetch, limit)
    if main_recovery:
        runs.extend(recent_scheduled_runs(repository, fetch, limit, "push"))
        runs.extend(recent_scheduled_runs(repository, fetch, limit, "workflow_dispatch"))
        runs = sorted(set(runs), key=int, reverse=True)

    print(f"hosted_observations: recovering {len(runs)} earlier main run(s): {', '.join(runs) or 'none'}")
    for run_id in runs:
        with tempfile.TemporaryDirectory(prefix="hosted-observations-") as scratch:
            try:
                collect_run(repository, run_id, Path(scratch), fetch)
            except (HostedError, zipfile.BadZipFile, OSError) as error:
                summary.unrecorded.append(f"run {run_id}: {error}")
                print(f"hosted_observations: cannot collect run {run_id}: {error}", file=sys.stderr)
                continue
            part = publish_directory(Path(scratch), repo=repo, remote=remote, run_id=run_id)
        summary.published.extend(part.published)
        summary.recorded.extend(part.recorded)
        summary.local_only.extend(part.local_only)
        summary.rejected.extend(part.rejected)
        summary.unrecorded.extend(part.unrecorded)
        summary.error = part.error or summary.error
    return summary


def gh_probe(
    repository: str, *, fetch: Fetch = gh_fetch, log: Optional[Callable[[str], None]] = None
) -> Callable[[dict[str, Any], dict[str, Any]], bool]:
    """The `report_probe` for `local_evidence.verify_cells`.

    The returned callable answers whether an `artifact` report reference is
    still retrievable *and unaltered*: the producer run's artifact of the
    conventional name must exist and be unexpired, the cited member must hash to
    the reference, and the proof's documents must hash to the proof's digests.
    Listings and archives are cached per process. Any failure — API, network,
    malformed archive — answers `False` with a reason on stderr and never raises,
    so the cell simply executes.
    """
    emit_log = log or (lambda message: print(f"hosted_observations: {message}", file=sys.stderr))
    listings: dict[str, list[dict[str, Any]]] = {}
    archives: dict[int, dict[str, tuple[str, int]]] = {}

    def members_of(run_id: str, name: str) -> dict[str, tuple[str, int]]:
        if run_id not in listings:
            listings[run_id] = list_artifacts(repository, run_id, fetch)
        matches = [a for a in listings[run_id] if a.get("name") == name]
        if not matches:
            raise HostedError(f"run {run_id} has no artifact named {name}")
        live = [a for a in matches if a.get("expired") is not True and type(a.get("id")) is int]
        if not live:
            raise HostedError(f"artifact {name} of run {run_id} has expired")
        identifier = live[0]["id"]
        if identifier not in archives:
            archives[identifier] = _members(
                fetch(f"repos/{repository}/actions/artifacts/{identifier}/zip")
            )
        return archives[identifier]

    def check(report: dict[str, Any], observation: dict[str, Any]) -> bool:
        producer = observation["producer"]
        if producer.get("kind") != "hosted" or not isinstance(producer.get("run_id"), str):
            raise HostedError("the observation is not a hosted one with a run")
        environment = producer["host"].get("label")
        if environment not in schema.ENVIRONMENTS:
            raise HostedError(f"host label {environment!r} names no environment")
        cell = observation["cell"]
        package, gate = cell["package"], cell["gate"]
        run_id = producer["run_id"]
        junit = members_of(run_id, junit_artifact(package, gate, environment))
        cited = junit.get(report["path"])
        if cited is None:
            raise HostedError(f"{junit_artifact(package, gate, environment)} has no {report['path']}")
        if cited != (report["sha256"], report["bytes"]):
            raise HostedError(f"{report['path']} differs from the digest the observation recorded")
        proof = observation.get("proof")
        if proof is None:
            return True
        listing = junit.get(expected_member(gate))
        if listing is None or listing[0] != proof["expected_listing_digest"]:
            raise HostedError(f"{expected_member(gate)} is absent or differs from the proof")
        if "completion_record_digest" in proof:
            record = members_of(run_id, completion_artifact(package, gate, environment))
            held = record.get(COMPLETION_FILE)
            if held is None or held[0] != proof["completion_record_digest"]:
                raise HostedError(f"{COMPLETION_FILE} is absent or differs from the proof")
        return True

    def probe(report: dict[str, Any], observation: dict[str, Any]) -> bool:
        try:
            return check(report, observation)
        except Exception as error:  # noqa: BLE001 - discovery must fail safe, never crash
            emit_log(f"report not retrievable, the cell will execute: {error}")
            return False

    return probe


# ---------------------------------------------------------------------------
# command line
# ---------------------------------------------------------------------------


def _read_plan(path: str) -> dict[str, Any]:
    plan = schema.loads_strict(Path(path).read_text(encoding="utf-8"))
    problems = schema.validate_resolved_plan(plan, historical=True)
    if problems:
        raise HostedError(f"the resolved plan is invalid: {problems[0]}")
    return plan


def _identities_command(args: argparse.Namespace, fetch: Fetch) -> int:
    out = Path(args.out)
    out.unlink(missing_ok=True)
    try:
        document, omitted = planned_identities(_read_plan(args.plan))
        write_atomic(out, document)
    except (HostedError, OSError, ValueError, subprocess.SubprocessError) as error:
        print(f"hosted_observations: no identities: {error}", file=sys.stderr)
        return EXIT_REFUSED
    for reason in omitted:
        print(f"hosted_observations: no identity for {reason}", file=sys.stderr)
    print(f"hosted_observations: {len(document['cells'])} gate-input identities, {len(omitted)} omitted")
    return 0


def _emit_command(args: argparse.Namespace, fetch: Fetch) -> int:
    try:
        plan = _read_plan(args.plan)
        envelope = build_observation(
            plan,
            args.cell,
            Path(args.stage),
            Path(args.completion) if args.completion else None,
            args.gate_outcome,
            RunContext(
                run_id=args.run_id,
                attempt=args.attempt,
                workflow=workflow_path(args.workflow),
                host_os=args.host_os,
                host_kernel=args.host_kernel,
            ),
            load_identities(Path(args.identities)),
        )
    except (HostedError, OSError, ValueError) as error:
        out = Path(args.out)
        if out.exists():
            out.unlink()
        message = f"no observation for {args.cell}: {error}"
        print(f"hosted_observations: {message}", file=sys.stderr)
        if os.environ.get("GITHUB_ACTIONS"):
            print(f"::warning title=no observation recorded::{message}")
        return EXIT_REFUSED
    write_atomic(Path(args.out), envelope)
    print(
        f"hosted_observations: recorded {envelope['observation']['cell']['outcome']} "
        f"observation {envelope['observation']['observation_id'][:12]} for {args.cell}"
    )
    return 0


def _publish_command(args: argparse.Namespace, fetch: Fetch) -> int:
    remote = None if args.no_push else args.remote
    identities = None
    if args.identities:
        if args.recent:
            print("hosted_observations: --identities describes one run, so it cannot go with --recent", file=sys.stderr)
            return EXIT_REJECTED
        try:
            identities = load_identities(Path(args.identities))
        except HostedError as error:
            print(f"hosted_observations: nothing published: {error}", file=sys.stderr)
            return EXIT_REJECTED
    if args.directory:
        summary = publish_directory(
            Path(args.directory), remote=remote, run_id=args.expect_run_id, identities=identities
        )
        return summary.exit_status
    repository = args.repository or os.environ.get("GITHUB_REPOSITORY", "")
    if repository and args.recent and not args.run_id:
        try:
            return recover_recent(repository, remote=remote, fetch=fetch, main_recovery=args.main_recovery).exit_status
        except HostedError as error:
            print(f"hosted_observations: cannot list earlier scheduled runs: {error}",
                  file=sys.stderr)
            return EXIT_NO_ARTIFACTS
    if not repository or not args.run_id or args.recent:
        print("hosted_observations: publish needs --directory, or --repository and one of "
              "--run-id or --recent", file=sys.stderr)
        return EXIT_NO_ARTIFACTS
    with tempfile.TemporaryDirectory(prefix="hosted-observations-") as scratch:
        try:
            names = collect_run(repository, args.run_id, Path(scratch), fetch)
        except (HostedError, zipfile.BadZipFile, OSError) as error:
            print(f"hosted_observations: cannot collect run {args.run_id}: {error}", file=sys.stderr)
            return EXIT_NO_ARTIFACTS
        print(f"hosted_observations: collected {len(names)} observation artifact(s) of run {args.run_id}")
        summary = publish_directory(Path(scratch), remote=remote, run_id=args.run_id, identities=identities)
        return summary.exit_status


def main(argv: Optional[list[str]] = None, *, fetch: Fetch = gh_fetch) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    commands = parser.add_subparsers(dest="command", required=True)

    identities = commands.add_parser("identities", help="write every planned cell's gate-input identity")
    identities.add_argument("--plan", required=True)
    identities.add_argument("--out", required=True)
    identities.set_defaults(handler=_identities_command)

    emit = commands.add_parser("emit", help="write the observation of one finished cell")
    emit.add_argument("--plan", required=True)
    emit.add_argument("--identities", required=True, help="the scope job's gate-input identities")
    emit.add_argument("--cell", required=True, help="package/environment/gate")
    emit.add_argument("--stage", required=True, help="the staged JUnit tree")
    emit.add_argument("--completion", default="", help="the cell's completion record, if any")
    emit.add_argument("--gate-outcome", required=True, help="the gate step's outcome")
    emit.add_argument("--run-id", required=True)
    emit.add_argument("--attempt", required=True, type=int)
    emit.add_argument("--workflow", required=True)
    emit.add_argument("--host-os", default="")
    emit.add_argument("--host-kernel", default="")
    emit.add_argument("--out", required=True)
    emit.set_defaults(handler=_emit_command)

    publish = commands.add_parser("publish", help="publish a run's observations to the notes refs")
    publish.add_argument("--directory", help="a directory of downloaded observation artifacts")
    publish.add_argument("--repository", help="owner/name; GITHUB_REPOSITORY by default")
    publish.add_argument("--run-id", help="collect this run's observation artifacts")
    publish.add_argument(
        "--recent", action="store_true",
        help=f"collect the newest {RECOVERY_RUNS} completed scheduled runs' observation artifacts",
    )
    publish.add_argument("--main-recovery", action="store_true", help="with --recent, include push and dispatch runs on main")
    publish.add_argument("--expect-run-id", help="with --directory, require this run id")
    publish.add_argument("--identities", help="the run's gate-input identities; every observation must match them")
    publish.add_argument("--remote", default="origin")
    publish.add_argument("--no-push", action="store_true")
    publish.set_defaults(handler=_publish_command)

    args = parser.parse_args(argv)
    return args.handler(args, fetch)


if __name__ == "__main__":
    raise SystemExit(main())
