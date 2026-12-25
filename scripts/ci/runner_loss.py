#!/usr/bin/env python3
"""Attribute jobs whose hosted runner died, and decide whether to retry them.

A job whose runner stops talking to GitHub ("The hosted runner lost
communication with the server") is terminated after roughly 45 minutes with
every step left `in_progress`/`null` and no log uploaded. Its producer status
step never runs, so `ci-rollup` can only render `MISSING` — the same cell a
genuinely absent report gets — and nothing distinguishes a dead machine from a
broken package. Seen three times on 2026-08-27/28, every time on the WSL2
guest-provisioning step, every time during Windows-runner saturation, and every
time green on a plain rerun.

Two consumers, one classification:

- The coverage-audit job runs `attribute` before rolling up. For every runner-lost job
  it synthesizes the `status-<package>-<job>[-<environment>]/status.json` the
  dead producer would have written, with `detail` naming the step that was
  running, so the grid reads `MISSING — … the hosted runner lost communication
  …`. A status a live producer did upload is never overwritten. `--package`
  narrows the synthesis to one area's packages, so an area-owned rollup
  attributes its own producers and nobody else's.
- `ci-infra-retry.yml` runs `decide` once the run has completed (the rerun
  endpoint refuses an in-progress run). It retries only when this is attempt
  1 AND every failed job is runner-lost: a real test failure is never
  retried, and a second loss is left for a human. `retry_route` then picks
  how: a pull request or a positively identified full dispatch reruns its
  failed jobs; a scoped request (a push, or a re-check dispatch) reruns its
  admission job, and only while its trusted admitted head is still `main`'s
  tip, which `fence` checks against a tip read just before the POST.

Every failure also carries the STEP that failed and the stage it belongs to.
A job whose tests passed and whose artifact upload then failed is a
`artifact-upload` failure, not a test failure: it establishes no test
regression and rerunning the suite would prove nothing (spec section 4, and the
repository's own classification rule).

A failed test, lint, or compile command fails its producer visibly and is an
ordinary non-runner-loss failure here. If another job also loses its runner,
that real gate failure vetoes the automatic retry. The producer still uploads
its status and report when possible so the area's coverage audit can attribute the
cell precisely.

Both read the same GitHub data — the run's jobs and each failed job's check-run
annotations — through `gh api`, and the classification itself is pure so the
tests never touch the network.
"""
from __future__ import annotations

import argparse
import io
import json
import re
import subprocess
import sys
import time
import zipfile
from pathlib import Path
from typing import Any, Callable

import post_merge_report
import schema

RUNNER_LOST_MARKER = "lost communication with the server"

# The job ids a producer can carry, mapped to the gate they prove when the
# label does not say. Under the row-driven layout the gate IS in the label —
# a row is `{package, gate, environment, runner}` and GitHub renders every one
# of its values — so this table only decides the THREE-token form the
# workflows carried before, and the pre-row `test-l2`/`test-browser` job ids
# that historical runs still hold. `lint` carries no environment (its artifact
# is `status-<package>-lint`).
JOB_KINDS = {
    "test": "L1",
    "test-l2": "L2",
    "test-browser": "browser",
    "check": "check",
    "lint": "lint",
}

#: The gates a row's second token may name, as the plan spells them. `test` is
#: the job id, never a gate: a status under that name would manufacture a
#: phantom cell beside the real L1 one.
ROW_GATES = frozenset({"L1", "L2", "browser", "check", "lint"})

# GitHub labels a called workflow's job `<caller job label> / <called job
# label>`, and it builds a matrix job's own label from EVERY value in its row.
# Both label shapes therefore reach this parser (ruling R1):
#
#   area-ci (claudine) / Run package work / test (claudine-cli, L1, macos-latest, macos-latest)
#   area-ci (playa) / Run package work / wsl2 (playa-cli, L1, wsl2-ubuntu, windows-latest) / Run guest tests
#   area-ci (claudine) / package-ci / test (claudine-cli, L1, macos-latest, macos-latest)  <- historical
#   area-ci (playa) / package-ci / wsl2 (playa-cli, L1, wsl2-ubuntu, windows-latest) / test (wsl2-ubuntu)  <- historical
#   area-ci (claudine) / claudine-cli / test (ubuntu-latest)                      <- pre-row
#   area-ci (claudine) / claudine-cli / wsl2 / test (wsl2-ubuntu)                 <- pre-row
#
# Every shape is parsed, and deliberately: reverting R1 must be a label-format
# change rather than a silent attribution loss, and a retry decision is
# routinely taken over a run created before the current layout, so the
# historical and pre-row names stay recognized.
#
# Parsed from the TAIL, never from a fixed segment count. A four-token
# parenthetical carries the whole cell; a three-token one carries only the
# environment, and the package is then the segment that owns it — which the
# pre-row `_area-ci.yml` labelled `name: ${{ matrix.package }}`. A caller chain
# that gains or loses a level changes nothing here, which matters because the
# chain is at GitHub's four-level ceiling and the previous whole-name regexes
# stopped matching the moment the area level was inserted.
GATE_SEGMENT = re.compile(
    r"^(?P<kind>test|test-l2|test-browser|check|lint) \((?P<detail>[^()]+)\)$"
)
NAME_TOKEN = re.compile(r"[A-Za-z0-9_.-]+")

# `ci.yml`'s build owner. A top-level matrix job, so its label is one segment
# and `parse_job_name` already answers `None` for it — a build owns no result
# cell. It still owes its consumers an account of itself: a lost runner leaves
# no build status either, and without one every dependent cell reads as an
# unexplained MISSING rather than as blocked by a named build.
BUILD_JOB_SEGMENT = re.compile(r"^build \((?P<artifact>[A-Za-z0-9_.-]+)\)$")


def parse_build_job_name(name: str) -> str | None:
    """The producer environment (or legacy artifact name) of a build job."""
    matched = BUILD_JOB_SEGMENT.match(name.strip())
    return matched["artifact"] if matched else None

# `_package-ci.yml`'s delegating job, which owns no cell of its own. Under the
# row layout it expands a matrix, so its label carries the row the delegated
# workflow's static job name cannot — which is exactly where the WSL2 cell's
# identity has to be read from.
WSL_DELEGATION_SEGMENT = "wsl2"
WSL_DELEGATION_ROW = re.compile(r"^wsl2 \((?P<detail>[^()]+)\)$")

# The guest job's static name in `_wsl-ci.yml`. It is prose, carrying neither
# package nor gate, so the cell comes only from the delegating row it sits in.
WSL_GUEST_SEGMENT = "Run guest tests"

# Jobs that only fold or summarize the run rather than produce evidence. Their
# failure follows from producers and must not veto a retry. The legacy `rollup`
# spelling remains recognized because runs created before the coverage-audit
# change could fail it for a lost producer. A new `coverage-audit` failure is
# not ignored: its enforcement runs only after every producer succeeded, so it
# represents an independent completeness or exception-policy failure.
# The audit is labelled `Check required results` today and `coverage-audit` in
# historical runs; neither spelling is listed here.
# `Report CI results (advisory)` is the current advisory label;
# `ci-reporting (advisory)` and the older `infrastructure summary (advisory)`
# are kept for the same reason as the legacy rollup one: a retry decision may
# be taken over a run created before a rename. The post-merge record job is
# advisory too, and listed by its id as well because a job without a `name:`
# is labelled with its id.
NON_PRODUCER_JOBS = {
    "ci-gate",
    "Report CI results (advisory)",
    "Record post-merge observations (advisory)",
    "post-merge-record",
    "ci-reporting (advisory)",
    "infrastructure summary (advisory)",
}
LEGACY_AREA_ROLLUP_JOB = re.compile(r"^area-ci \(.+\) / rollup$")


def is_non_producer(name: str) -> bool:
    """Whether a job judges the run instead of producing a result cell."""
    return name in NON_PRODUCER_JOBS or LEGACY_AREA_ROLLUP_JOB.match(name) is not None


def row_cell(detail: str) -> dict[str, str | None] | None:
    """The cell a four-token row parenthetical names, if it is one.

    `package, gate, environment, runner` — ruling R1's order, which is also
    the order GitHub renders the row's values in. The runner is dropped: it is
    dispatch, not identity, and `wsl2-ubuntu` on `windows-latest` is precisely
    the pair that must not collapse. `lint` keeps its environment out of the
    key, because its status artifact has never carried one.
    """
    tokens = [token.strip() for token in detail.split(",")]
    if len(tokens) != 4:
        return None
    package, gate, environment, runner = tokens
    if gate not in ROW_GATES:
        return None
    if not all(NAME_TOKEN.fullmatch(token) for token in (package, environment, runner)):
        return None
    return {
        "package": package,
        "job": gate,
        "environment": None if gate == "lint" else environment,
    }


def parse_job_name(name: str) -> dict[str, str | None] | None:
    """Map a GitHub job name to the producer cell it would have reported."""
    segments = [segment.strip() for segment in name.split(" / ")]
    if len(segments) < 2:
        return None
    last = segments.pop()
    if last == WSL_GUEST_SEGMENT:
        # Only the immediately enclosing row identifies the guest cell; a bare
        # `wsl2` or malformed row leaves nothing to infer it from.
        delegation = WSL_DELEGATION_ROW.match(segments[-1])
        return row_cell(delegation["detail"]) if delegation else None
    gate = GATE_SEGMENT.match(last)
    if gate is None:
        return None
    # A row-driven label carries the whole cell in its own parenthetical, so
    # no enclosing segment is consulted at all.
    cell = row_cell(gate["detail"])
    if cell is not None:
        return cell
    # The delegated WSL2 workflow labels its job statically, so the row rides
    # one segment out — on the delegating matrix job that called it.
    while segments:
        delegation = WSL_DELEGATION_ROW.match(segments[-1])
        if delegation is not None:
            cell = row_cell(delegation["detail"])
            if cell is not None:
                return cell
            segments.pop()
            continue
        if segments[-1] == WSL_DELEGATION_SEGMENT:
            segments.pop()
            continue
        break
    if not segments or not NAME_TOKEN.fullmatch(segments[-1]):
        return None
    kind = gate["kind"]
    # `lint` runs on one environment and its artifact records none, so the
    # label's environment is presentation only and must not reach the key.
    environment = None if kind == "lint" else gate["detail"]
    if environment is not None and not NAME_TOKEN.fullmatch(environment):
        return None
    return {
        "package": segments[-1],
        "job": JOB_KINDS[kind],
        "environment": environment,
    }


def is_runner_lost(annotations: list[dict[str, Any]]) -> bool:
    return any(
        RUNNER_LOST_MARKER in str(annotation.get("message", ""))
        for annotation in annotations
        if annotation.get("annotation_level") == "failure"
    )


def interrupted_step(job: dict[str, Any]) -> str | None:
    """The step that was running when the runner went silent, if any."""
    for step in job.get("steps", []):
        if step.get("status") == "in_progress" and step.get("conclusion") is None:
            return str(step.get("name"))
    return None


def failed_step(job: dict[str, Any]) -> str | None:
    """The first step that concluded `failure`, if any."""
    for step in job.get("steps", []):
        if step.get("conclusion") == "failure":
            return str(step.get("name"))
    return None


#: Step-name markers, most specific first. A step matches the first stage whose
#: marker it contains. Ordering matters: "Upload the JUnit report" names both an
#: upload and a report, and it is an upload failure.
STAGE_MARKERS: tuple[tuple[str, tuple[str, ...]], ...] = (
    ("artifact-upload", ("upload", "artifact")),
    ("archive", ("archive",)),
    ("setup", ("set up", "setup", "checkout", "install", "provision", "toolchain")),
    ("test", ("test", "l1", "l2", "l3", "browser", "nextest")),
    ("lint", ("lint", "clippy", "fmt")),
    ("check", ("check", "compile", "build")),
)


def failure_stage(step: str | None) -> str:
    """Which stage a failed step belongs to.

    ## Notes

    Classifying by stage is what keeps "the tests failed" honest. Passing tests
    followed by a failed artifact upload are an infrastructure failure of the
    publication step; calling that a test regression sends someone to read a
    green report looking for a red test.
    """
    if not step:
        return "unknown"
    lowered = step.lower()
    for stage, markers in STAGE_MARKERS:
        if any(marker in lowered for marker in markers):
            return stage
    return "other"


def classify(
    jobs: list[dict[str, Any]], annotations: dict[int, list[dict[str, Any]]]
) -> dict[str, Any]:
    """Split a run's jobs into runner-lost producers and other failures.

    `annotations` is keyed by job id and need only cover failed jobs.
    """
    lost: list[dict[str, Any]] = []
    other_failures: list[str] = []
    failures: list[dict[str, Any]] = []
    for job in jobs:
        if job.get("conclusion") != "failure":
            continue
        name = str(job.get("name"))
        if is_non_producer(name):
            continue
        if is_runner_lost(annotations.get(int(job["id"]), [])):
            cell = parse_job_name(name)
            lost.append(
                {
                    "id": int(job["id"]),
                    "name": name,
                    "step": interrupted_step(job),
                    "cell": cell,
                }
            )
        else:
            step = failed_step(job)
            other_failures.append(name)
            failures.append(
                {
                    "id": int(job["id"]),
                    "name": name,
                    "step": step,
                    "stage": failure_stage(step),
                    "cell": parse_job_name(name),
                }
            )
    return {
        "runner_lost": lost,
        "other_failures": other_failures,
        "failures": failures,
    }


def should_rerun(classification: dict[str, Any], attempt: int) -> tuple[bool, str]:
    lost = classification["runner_lost"]
    other = classification["other_failures"]
    if not lost:
        return False, "no job lost its runner"
    if attempt != 1:
        return False, f"attempt {attempt}: a runner was lost again; leaving it for a human"
    if other:
        # Named by the STAGE that failed, not by the job alone: a reader
        # deciding what to do next needs to know whether a test failed or a
        # publication step did.
        stages = {
            f"{failure['name']} ({failure['stage']})"
            for failure in classification.get("failures", [])
        } or set(other)
        listed = sorted(stages)
        return False, (
            f"{len(other)} job(s) failed for reasons other than a lost runner "
            f"({', '.join(listed[:3])}{'…' if len(listed) > 3 else ''}); "
            "a retry would only re-run the infrastructure failures"
        )
    return True, f"all {len(lost)} failed job(s) lost their runner; rerunning them once"


# ---------------------------------------------------------------------------
# Retry routing (Rule 10 of 2026-11-06-merge-triggered-os-runs)
# ---------------------------------------------------------------------------

#: The `validation` job's display name. It admits a scoped request and is the
#: only job whose steps say which dispatch mode ran.
ADMISSION_JOB_NAME = "Admit CI request"

#: The admission job's step that runs only for `workflow_dispatch` with
#: `mode: full`; every other request reports it `skipped`.
MODE_FULL_STEP = "mode-full"

#: Largest `admission.json` read from a downloaded artifact. The document is a
#: few hundred bytes; the cap exists so a hostile zip cannot exhaust memory.
ADMISSION_MEMBER_LIMIT = 64 * 1024

ROUTE_FAILED_JOBS = "failed-jobs"
ROUTE_ADMISSION = "admission"

#: `fence` exit code for a scoped retry whose admitted head is no longer
#: `main`'s tip, matching `post_merge_report.py admission recheck`.
EXIT_STALE = 3


class AdmissionUnavailable(Exception):
    """No trusted admitted head: the retry declines and recovery is left to
    the next push or re-check (ruling `stale-retry-recovery`)."""


def decline(reason: str) -> dict[str, Any]:
    return {"route": None, "reason": reason, "admission_job_id": None, "admission_attempt": None}


def admission_job(jobs: list[dict[str, Any]]) -> tuple[dict[str, Any] | None, str]:
    """The exact attempt's single admission job, or `None` and why not."""
    matches = [job for job in jobs if job.get("name") == ADMISSION_JOB_NAME]
    if not matches:
        return None, f"the attempt lists no `{ADMISSION_JOB_NAME}` job"
    if len(matches) > 1:
        return None, f"the attempt lists {len(matches)} `{ADMISSION_JOB_NAME}` jobs"
    return matches[0], ""


def mode_full_conclusion(job: dict[str, Any]) -> tuple[str | None, str]:
    """The `mode-full` step's conclusion; `None` with a reason when absent or ambiguous."""
    steps = job.get("steps")
    if not isinstance(steps, list):
        return None, f"`{ADMISSION_JOB_NAME}` reports no steps"
    matches = [step for step in steps if isinstance(step, dict) and step.get("name") == MODE_FULL_STEP]
    if not matches:
        return None, f"`{ADMISSION_JOB_NAME}` has no `{MODE_FULL_STEP}` step"
    if len(matches) > 1:
        return None, f"`{ADMISSION_JOB_NAME}` has {len(matches)} `{MODE_FULL_STEP}` steps"
    conclusion = matches[0].get("conclusion")
    if not isinstance(conclusion, str):
        return None, f"`{MODE_FULL_STEP}` has no conclusion"
    return conclusion, ""


def retry_route(event: str, jobs: list[dict[str, Any]]) -> dict[str, Any]:
    """How a qualifying lost-runner retry reruns, from the exact attempt's jobs.

    `route` is `failed-jobs` for a pull request or a full dispatch, whose
    retained outputs carry no admitted head; `admission` for a scoped request,
    whose admission job must rerun so its dependents see a fresh admission
    (the failed-jobs endpoint would keep the old one); `None` to decline. A
    dispatch is full only on a `mode-full` step that concluded `success`:
    missing or ambiguous evidence declines rather than being read as full.
    """
    if event == "pull_request":
        return {**decline(""), "route": ROUTE_FAILED_JOBS,
                "reason": "a pull-request run reruns its failed jobs"}
    if event not in ("push", "workflow_dispatch"):
        return decline(f"a `{event}` run has no automatic retry route")
    job, problem = admission_job(jobs)
    if job is None:
        if event == "workflow_dispatch":
            return decline(f"dispatch mode evidence is missing: {problem}; a dispatch is never assumed full")
        return decline(f"no trusted admission: {problem}")
    conclusion, problem = mode_full_conclusion(job)
    if event == "workflow_dispatch":
        if conclusion is None:
            return decline(f"dispatch mode evidence is missing: {problem}; a dispatch is never assumed full")
        if conclusion == "success":
            return {**decline(""), "route": ROUTE_FAILED_JOBS,
                    "reason": "a full dispatch reruns its failed jobs"}
        if conclusion != "skipped":
            return decline(f"dispatch mode evidence is ambiguous: `{MODE_FULL_STEP}` concluded `{conclusion}`")
    elif conclusion not in (None, "skipped"):
        return decline(f"a push's `{MODE_FULL_STEP}` concluded `{conclusion}`; its mode is ambiguous")
    job_id, attempt = job.get("id"), job.get("run_attempt")
    if type(job_id) is not int or job_id <= 0 or type(attempt) is not int or attempt <= 0:
        return decline(f"no trusted admission: `{ADMISSION_JOB_NAME}` lacks a job id or run attempt")
    return {
        "route": ROUTE_ADMISSION,
        "reason": "a scoped request reruns its admission job",
        "admission_job_id": job_id,
        "admission_attempt": attempt,
    }


def admission_artifact_name(attempt: int) -> str:
    return f"{post_merge_report.ADMISSION_ARTIFACT}-{attempt}"


def admission_artifact_id(listing: Any, name: str, run_id: int) -> int:
    """The id of the one unexpired artifact `name` this run uploaded.

    ## Errors

    Raises `AdmissionUnavailable` when the listing is malformed, or names no
    such artifact, several, or one from another run.
    """
    artifacts = listing.get("artifacts") if isinstance(listing, dict) else None
    if not isinstance(artifacts, list):
        raise AdmissionUnavailable("the artifact listing has no artifacts list")
    matches = [entry for entry in artifacts if isinstance(entry, dict) and entry.get("name") == name]
    if not matches:
        raise AdmissionUnavailable(f"run {run_id} uploaded no `{name}` artifact")
    if len(matches) > 1:
        raise AdmissionUnavailable(f"run {run_id} lists {len(matches)} `{name}` artifacts")
    [artifact] = matches
    workflow_run = artifact.get("workflow_run")
    if not isinstance(workflow_run, dict) or workflow_run.get("id") != run_id:
        raise AdmissionUnavailable(f"`{name}` is not recorded as an artifact of run {run_id}")
    if artifact.get("expired") is not False:
        raise AdmissionUnavailable(f"`{name}` has expired or reports no expiry")
    identifier = artifact.get("id")
    if type(identifier) is not int or identifier <= 0:
        raise AdmissionUnavailable(f"`{name}` has no artifact id")
    return identifier


def admission_from_archive(archive: bytes, name: str) -> dict[str, Any]:
    """The strictly read `admission.json`, the archive's only member.

    ## Errors

    Raises `AdmissionUnavailable` for an unreadable archive or other members,
    and `post_merge_report.AdmissionError` for an invalid document.
    """
    member = post_merge_report.ADMISSION_MEMBER
    try:
        with zipfile.ZipFile(io.BytesIO(archive)) as zipped:
            files = [info for info in zipped.infolist() if not info.is_dir()]
            if [info.filename for info in files] != [member]:
                raise AdmissionUnavailable(
                    f"`{name}` holds {[info.filename for info in files]}, expected [{member!r}]"
                )
            if files[0].file_size > ADMISSION_MEMBER_LIMIT:
                raise AdmissionUnavailable(f"`{name}/{member}` exceeds {ADMISSION_MEMBER_LIMIT} bytes")
            text = zipped.read(files[0]).decode("utf-8")
    except (zipfile.BadZipFile, zipfile.LargeZipFile, NotImplementedError, UnicodeDecodeError) as error:
        raise AdmissionUnavailable(f"`{name}` cannot be read: {error}") from None
    return post_merge_report.read_admission(text, f"{name}/{member}")


def bound_admitted_head(admission: dict[str, Any], run_document: Any, run_id: int, attempt: int) -> str:
    """The admitted head, once the admission names this run and attempt and
    binds to GitHub's `/actions/runs/{run_id}/attempts/{attempt}` document.

    ## Errors

    Raises `AdmissionUnavailable` or `post_merge_report.AdmissionError`.
    """
    if admission["run_id"] != run_id or admission["attempt"] != attempt:
        raise AdmissionUnavailable(
            f"the admission names run {admission['run_id']} attempt {admission['attempt']}, "
            f"not run {run_id} attempt {attempt}"
        )
    source = f"/actions/runs/{run_id}/attempts/{attempt}"
    return post_merge_report.bind_admission(admission, run_document, source)


def read_admitted_head(
    repo: str,
    run_id: int,
    attempt: int,
    fetch_text: Callable[[str], str],
    fetch_bytes: Callable[[str], bytes],
) -> tuple[str | None, str]:
    """`(admitted head, reason)`, or `(None, why not)` for any untrusted input.

    The fetchers are the only network access, so tests pass fakes.
    """
    name = admission_artifact_name(attempt)
    try:
        listing = schema.loads_strict(
            fetch_text(f"repos/{repo}/actions/runs/{run_id}/artifacts?name={name}&per_page=100")
        )
        identifier = admission_artifact_id(listing, name, run_id)
        admission = admission_from_archive(
            fetch_bytes(f"repos/{repo}/actions/artifacts/{identifier}/zip"), name
        )
        run_document = schema.loads_strict(fetch_text(f"repos/{repo}/actions/runs/{run_id}/attempts/{attempt}"))
        head = bound_admitted_head(admission, run_document, run_id, attempt)
    except (AdmissionUnavailable, post_merge_report.AdmissionError, ValueError, RuntimeError) as error:
        # A fetch failure is a missing admission too: declining leaves the
        # request to the next admission, which a crash here would not.
        return None, f"no trusted admission: {error}"
    return head, f"admitted head {head} is bound to run {run_id} attempt {attempt}"


def rerun_endpoint(repo: str, run_id: int, route: dict[str, Any]) -> str:
    if route["route"] == ROUTE_FAILED_JOBS:
        return f"repos/{repo}/actions/runs/{run_id}/rerun-failed-jobs"
    return f"repos/{repo}/actions/jobs/{route['admission_job_id']}/rerun"


def fence(decision: dict[str, Any], main_tip: str) -> tuple[str | None, str]:
    """`(endpoint to POST, reason)`, or `(None, reason)` when nothing may rerun.

    `main_tip` must be read immediately before the POST. A failed-jobs route
    ignores it; an admission route reruns only while its admitted head is
    still the tip (ruling `stale-retry-recovery`), never the trigger SHA.

    ## Errors

    Raises `post_merge_report.AdmissionError` for a malformed `main_tip`.
    """
    if decision.get("rerun") is not True or not isinstance(decision.get("endpoint"), str):
        return None, str(decision.get("reason", "the decision plans no rerun"))
    if decision.get("route") == ROUTE_FAILED_JOBS:
        return decision["endpoint"], decision["reason"]
    if decision.get("route") != ROUTE_ADMISSION or not isinstance(decision.get("admitted_head"), str):
        return None, "the decision carries no trusted admitted head"
    try:
        post_merge_report.require_current(decision["admitted_head"], main_tip)
    except post_merge_report.StaleAdmission as error:
        return None, str(error)
    return decision["endpoint"], f"admitted head {decision['admitted_head']} is still main's tip"


def decide(
    classification: dict[str, Any],
    *,
    repo: str,
    run_id: int,
    attempt: int,
    event: str,
    jobs: list[dict[str, Any]],
    fetch_text: Callable[[str], str],
    fetch_bytes: Callable[[str], bytes],
) -> dict[str, Any]:
    """The retry decision: `should_rerun`, then `retry_route`, then, for a
    scoped route, the trusted admitted head. `rerun` is true only when a
    POST is planned; `fence` still has the final word for a scoped one."""
    rerun, reason = should_rerun(classification, attempt)
    basis = f"all {len(classification['runner_lost'])} failed job(s) lost their runner"
    decision: dict[str, Any] = {
        "event": event, "rerun": False, "reason": reason, "route": None,
        "endpoint": None, "admitted_head": None, "admission_job_id": None, "admission_attempt": None,
    }
    if not rerun:
        return decision
    route = retry_route(event, jobs)
    decision.update(route)
    if route["route"] is None:
        decision["reason"] = f"{basis}; not retried: {route['reason']}"
        return decision
    if route["route"] == ROUTE_ADMISSION:
        head, why = read_admitted_head(repo, run_id, route["admission_attempt"], fetch_text, fetch_bytes)
        if head is None:
            decision["reason"] = f"{basis}; not retried: {why}; the next push or re-check recovers it"
            return decision
        decision["admitted_head"] = head
    decision.update(
        rerun=True,
        endpoint=rerun_endpoint(repo, run_id, route),
        reason=f"{basis}; {route['reason']} once",
    )
    return decision


def status_directory(cell: dict[str, str | None]) -> str:
    name = f"status-{cell['package']}-{cell['job']}"
    if cell["environment"]:
        name += f"-{cell['environment']}"
    return name


def synthesize_status(
    records: list[dict[str, Any]],
    artifacts: Path,
    packages: set[str] | None = None,
) -> list[str]:
    """Write the producer status each runner-lost job could not; return paths.

    `packages`, when given, is the owning area's package set: an area-owned
    rollup attributes its own producers and leaves another area's to that
    area's coverage audit. Package, not area, because package is the stored identity of
    every cell (Design Decision 1) and a job name carries no area.
    """
    written: list[str] = []
    for record in records:
        cell = record["cell"]
        if cell is None:
            continue
        if packages is not None and cell["package"] not in packages:
            continue
        directory = artifacts / status_directory(cell)
        target = directory / "status.json"
        if target.exists():
            # A live producer's own account always wins over this proxy.
            continue
        step = record["step"] or "before any step reported"
        status: dict[str, Any] = {
            "package": cell["package"],
            "job": cell["job"],
            "result": "failure",
            "detail": (
                f"the hosted runner lost communication with the server during "
                f"`{step}`; GitHub terminated the job and no log was uploaded "
                f"(job {record['id']})"
            ),
        }
        if cell["environment"]:
            status["environment"] = cell["environment"]
        directory.mkdir(parents=True, exist_ok=True)
        target.write_text(json.dumps(status, indent=2) + "\n", encoding="utf-8")
        written.append(str(target))
    return written


def synthesize_build_status(
    records: list[dict[str, Any]],
    artifacts: Path,
    builds: list[dict[str, Any]],
    packages: set[str] | None = None,
) -> list[str]:
    """Write the build status each runner-lost owner leg could not; return paths.

    A build record is plumbing, never a result cell: this creates no cell, and
    the document it writes is only ever read to explain a cell that could not
    run. `builds` is the resolved plan's `builds` list, which is the only place
    the artifact name, package, producer, and key agree.
    """
    written: list[str] = []
    for record in records:
        artifact = parse_build_job_name(record["name"])
        if artifact is None:
            continue
        for build in builds:
            if artifact not in (build["artifact"], build["producer"]):
                continue
            if packages is not None and build["package"] not in packages:
                continue
            directory = artifacts / (
                f"build-status-{build['package']}-{build['producer']}-{build['key']}"
            )
            target = directory / "build-status.json"
            if target.exists():
                # The owner's own account always wins over this proxy.
                continue
            step = record["step"] or "before any step reported"
            directory.mkdir(parents=True, exist_ok=True)
            target.write_text(
                json.dumps(
                    {
                        "schema_version": 1,
                        "key": build["key"],
                        "package": build["package"],
                        "producer": build["producer"],
                        "artifact": build["artifact"],
                        "result": "failure",
                        "stage": "produce",
                        "consumers": build.get("consumers", []),
                        # A lost owner may have published this record's
                        # archive before it died; only the status is missing.
                        "detail": (
                            f"the hosted runner lost communication with the server during "
                            f"`{step}`; GitHub terminated the build owner before it reported "
                            f"this record, so its per-record production/publication outcome "
                            f"is unknown (job {record['id']})"
                        ),
                    },
                    indent=2,
                )
                + "\n",
                encoding="utf-8",
            )
            written.append(str(target))
    return written


def plan_builds(path: str | None) -> list[dict[str, Any]]:
    """The resolved plan's build records, or an empty list without a plan."""
    if not path:
        return []
    document = json.loads(Path(path).read_text(encoding="utf-8"))
    builds = document.get("builds")
    return builds if isinstance(builds, list) else []


# ---------------------------------------------------------------------------
# GitHub access (kept behind one seam so everything above stays offline)
# ---------------------------------------------------------------------------


#: The longest `gh_api` sleeps, in total, for a rate limit to lift. Every job
#: in a run shares one installation budget, and a job that waits it out is
#: cheaper than a red audit or a retry decision that was never taken.
RATE_LIMIT_MAX_WAIT_SECONDS = 15 * 60

#: GitHub publishes no reset time for its secondary limit and asks callers to
#: back off for at least a minute.
SECONDARY_RATE_LIMIT_WAIT_SECONDS = 60


def rate_limit_delay(stderr: str, reset: int | None, now: float) -> float | None:
    """Seconds to wait before retrying a rate-limited call, or `None` to fail.

    `reset` is the primary limit's reset epoch. A primary limit whose reset is
    further away than [`RATE_LIMIT_MAX_WAIT_SECONDS`] is not waited for.
    """
    lowered = stderr.lower()
    if "secondary rate limit" in lowered:
        return float(SECONDARY_RATE_LIMIT_WAIT_SECONDS)
    if "rate limit exceeded" not in lowered or reset is None:
        return None
    delay = reset - now + 5
    if delay > RATE_LIMIT_MAX_WAIT_SECONDS:
        return None
    return max(delay, 1.0)


def primary_reset() -> int | None:
    """The primary rate limit's reset epoch; `/rate_limit` is not itself counted."""
    result = subprocess.run(
        ["gh", "api", "rate_limit", "--jq", ".resources.core.reset"],
        capture_output=True,
        text=True,
        check=False,
    )
    try:
        return int(result.stdout.strip()) if result.returncode == 0 else None
    except ValueError:
        return None


def gh_api(path: str, *args: str, attempts: int = 3) -> str:
    """`gh api` stdout, retried on transient 5xx and waited out on rate limits.

    A rate-limited call does not spend an attempt: it sleeps until the limit
    lifts, within [`RATE_LIMIT_MAX_WAIT_SECONDS`] for the whole call.
    """
    last_error = ""
    attempt = 0
    waited = 0.0
    while attempt < attempts:
        result = subprocess.run(
            ["gh", "api", path, *args],
            capture_output=True,
            text=True,
            check=False,
        )
        if result.returncode == 0:
            return result.stdout
        last_error = result.stderr.strip()
        if "rate limit" in last_error.lower():
            delay = rate_limit_delay(last_error, primary_reset(), time.time())
            if delay is not None and waited + delay <= RATE_LIMIT_MAX_WAIT_SECONDS:
                print(
                    f"gh api {path}: rate limited; waiting {delay:.0f}s before retrying",
                    file=sys.stderr,
                )
                time.sleep(delay)
                waited += delay
                continue
        attempt += 1
        if attempt < attempts:
            time.sleep(5 * attempt)
    raise RuntimeError(f"gh api {path} failed after {attempts} attempts: {last_error}")


def fetch_jobs(repo: str, run_id: int, attempt: int) -> list[dict[str, Any]]:
    # `--paginate` follows the Link header, so a 400-job run needs no page
    # arithmetic here; `--jq` flattens each page's `jobs` into one line each.
    lines = gh_api(
        f"repos/{repo}/actions/runs/{run_id}/attempts/{attempt}/jobs?per_page=100",
        "--paginate",
        "--jq",
        ".jobs[]",
    )
    return [json.loads(line) for line in lines.splitlines() if line.strip()]


def fetch_annotations(repo: str, jobs: list[dict[str, Any]]) -> dict[int, list[dict[str, Any]]]:
    return {
        int(job["id"]): json.loads(gh_api(f"repos/{repo}/check-runs/{job['id']}/annotations"))
        for job in jobs
        if job.get("conclusion") == "failure"
    }


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=["attribute", "decide", "fence"])
    parser.add_argument("--repo", help="attribute, decide: owner/name")
    parser.add_argument("--run-id", type=int, help="attribute, decide")
    parser.add_argument("--attempt", type=int, help="attribute, decide")
    parser.add_argument(
        "--event",
        help="decide: the run's triggering event (`github.event.workflow_run.event`)",
    )
    parser.add_argument(
        "--artifacts",
        help="attribute: the ci-rollup artifacts root to synthesize status.json into",
    )
    parser.add_argument(
        "--package",
        action="append",
        default=[],
        metavar="NAME",
        help=(
            "attribute: synthesize only these packages' statuses; repeatable and "
            "comma-separated. An area-owned rollup passes its own packages"
        ),
    )
    parser.add_argument(
        "--plan",
        help=(
            "attribute: the resolved plan, so a runner-lost BUILD owner can be "
            "attributed to the build record its consumers name"
        ),
    )
    parser.add_argument("--out", help="write the classification JSON here as well")
    parser.add_argument("--decision", help="fence: the decision JSON `decide --out` wrote")
    parser.add_argument("--main-tip", help="fence: main's tip, read immediately before the POST")
    args = parser.parse_args(argv)
    needed = {
        "attribute": ("repo", "run_id", "attempt", "artifacts"),
        "decide": ("repo", "run_id", "attempt", "event"),
        "fence": ("decision", "main_tip"),
    }[args.command]
    missing = [f"--{name.replace('_', '-')}" for name in needed if getattr(args, name) is None]
    if missing:
        parser.error(f"{args.command} requires {', '.join(missing)}")
    return args


def selected_packages(raw: list[str]) -> set[str] | None:
    """The `--package` narrowing, or `None` for every package."""
    names = {name.strip() for entry in raw for name in entry.split(",") if name.strip()}
    return names or None


def concerns(job: dict[str, Any], packages: set[str]) -> bool:
    """Whether an area narrowed to `packages` needs this job classified.

    Build jobs always do: which package a build serves is only known from the
    plan, and [`synthesize_build_status`] narrows them there.
    """
    name = str(job.get("name"))
    if parse_build_job_name(name) is not None:
        return True
    cell = parse_job_name(name)
    return cell is not None and cell["package"] in packages


def fetch_bytes(path: str) -> bytes:
    """`gh api` bytes for an artifact zip, through the hosted-observation seam."""
    from hosted_observations import HostedError, gh_fetch

    try:
        return gh_fetch(path)
    except HostedError as error:
        raise RuntimeError(str(error)) from None


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    if args.command == "fence":
        decision = json.loads(Path(args.decision).read_text(encoding="utf-8"))
        try:
            endpoint, reason = fence(decision, args.main_tip)
        except post_merge_report.AdmissionError as error:
            print(f"runner_loss: {error}", file=sys.stderr)
            return 1
        if endpoint is None:
            print(reason, file=sys.stderr)
            return EXIT_STALE
        print(endpoint)
        return 0

    jobs = fetch_jobs(args.repo, args.run_id, args.attempt)
    selected = selected_packages(args.package)
    if args.command == "attribute" and selected is not None:
        # Every area's audit runs this; classifying only its own jobs keeps the
        # per-failed-job annotation requests from multiplying by the area count.
        jobs = [job for job in jobs if concerns(job, selected)]
    classification = classify(jobs, fetch_annotations(args.repo, jobs))

    if args.command == "attribute":
        rerun, reason = should_rerun(classification, args.attempt)
        report = {**classification, "attempt": args.attempt, "rerun": rerun, "reason": reason}
        report["synthesized"] = synthesize_status(
            classification["runner_lost"], Path(args.artifacts), selected
        )
        report["synthesized_builds"] = synthesize_build_status(
            classification["runner_lost"],
            Path(args.artifacts),
            plan_builds(args.plan),
            selected,
        )
    else:
        report = {
            **classification,
            "attempt": args.attempt,
            **decide(
                classification,
                repo=args.repo,
                run_id=args.run_id,
                attempt=args.attempt,
                event=args.event,
                jobs=jobs,
                fetch_text=gh_api,
                fetch_bytes=fetch_bytes,
            ),
        }

    if args.out:
        Path(args.out).write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(report, separators=(",", ":")))
    return 0


if __name__ == "__main__":
    sys.exit(main())
