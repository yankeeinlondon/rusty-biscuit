#!/usr/bin/env python3
"""Attempt-bound records of a scoped `main` request: admission and run record.

A scoped request is a push to `main` or a manual re-check of `main`. The
`validation` job admits it by writing `admission.json` (`ci_admission`
version 1) into the artifact `ci-admission-<attempt>` before reading any
evidence. This module writes that document, reads it strictly, and binds it
to GitHub's facts of the exact run attempt, which is what the infrastructure
retry relies on before it reruns a scoped request: it reruns the admitted
head, never the triggering head. `admission recheck` adds the fence a rerun
attempt applies: the admitted head counts only while it is still `main`'s
tip, and a stale one exits 3 so the attempt dispatches nothing.

The Rust reader (`evidence_client::run_records::Admission`) applies the same
rules: `kind`, then `schema_version` (a different version is refused before
any field is read), every field required, unknown fields refused, `null`
never read as a value, and duplicate keys or trailing content refused by
`schema.loads_strict`. Both read
`scripts/ci/fixtures/run-records/admission-v1.json`.

## The run record

`ci.yml`'s advisory `post-merge-record` job writes `post-merge-record.json`
(`ci_post_merge_record` version 2; `record read` also accepts version 1)
into `ci-post-merge-record-<attempt>` after earlier jobs succeed or fail. It
records what this attempt observed and predicts no durable write:

- `admission`: repository, run ID, `source_attempt` (the attempt whose
  admission this attempt kept), event, mode, triggering and admitted head,
  and admission time.
- `github`: the attempt's run ID, attempt, status, conclusion, `created_at`,
  `run_started_at`, and URL.
- `plan_sha256` and `scope_attempt` of the exact plan bytes, both `null`
  with a `plan_unavailable_reason` (`PLAN_UNAVAILABLE_REASONS`) when no plan
  reached the record.
- `environments`: each coverage anchor's environment, mode, anchor, reason,
  source, worst observed cell `coverage`, and a count per disposition.
- `cells`: `{package, environment, gate}`, `narrowed`, `disposition`
  (`DISPOSITIONS`), `provenance` (`inherited`, `reused`, `executed`, or
  `null`), `failure_class` (`FAILURE_CLASSES` or `null`), `failed_tests`
  (only real test identities from the slice, else `null`), `source_attempt`,
  `evidence` (`failure`/`conflict` references from the plan's
  `blocking_evidence`, a `reuse` locator, or the `anchor` an inherited cell
  rests on), `job_url`, and `detail`.
- `builds`: one row per planned build, published or not: package, key,
  artifact, the actual producer (`ubuntu-latest` for the Linux archive WSL2
  consumes), target, profile, the owner's reported `stage` and `result`
  (`null` when unknown), its job's conclusion and URL, `source_attempt`,
  `detail`, and the `affected_cells` it feeds. Version 2 adds the owner's
  `job_id` (`null` unless exactly one job owns the build), an `outcome`
  (`BUILD_OUTCOMES`), the `completed_stages`, the verified `archive`
  identity (exactly for `built` and `compatible-reuse`), and a bounded
  `diagnostic` (required for `compile-failed` and `infrastructure`). They
  come from the producer's `build-classification.json` in the bound status
  artifact (`read_classification`); a built archive a retained job of an
  earlier attempt uploaded is `compatible-reuse`. With nothing published, a
  cancelled or failed owner job is an `infrastructure` interruption;
  anything else, including a status with no classification, a wrong
  binding, or an invalid or foreign classification, is `unavailable`, with
  the located reason in `detail`. A version-1 row's `compile` stage could
  label any producer error, so it proves an interrupted build at most.
- `latency`: the run's creation time as the observed request time, the
  admission time, the earliest started native Windows producer or WSL2
  execution job (never the Linux owner that builds WSL2's archive), and the
  push-to-start seconds on a push (`null` on a re-check). No target applies.

Every input is read strictly and bound to the exact attempt's job listing:
a slice is read only from `ci-results-<slug>-<k>`, `k` being the
`run_attempt` of its area's audit job, and an older upload of a job that
ran again is never read. An invalid admission, run, job listing, or plan is
a located error and writes nothing; a missing or invalid slice, build
status, or build classification is recorded as `unavailable` with its
reason. Without an admission
the writer exits 4 and writes nothing. `request classify` reports a
request's observed state; a canceled request is `superseded` only when the
supplied replacement facts establish it, otherwise `canceled` with cause
`unknown`.

## Examples

```bash
python3 scripts/ci/post_merge_report.py admission write \\
    --repository owner/name --repository-id 42 --run-id 900 --attempt 1 \\
    --event push --mode push --triggering-head <sha> --admitted-head <sha> \\
    --out admission.json
python3 scripts/ci/post_merge_report.py admission head \\
    --admission admission.json --run run-attempt.json
python3 scripts/ci/post_merge_report.py admission recheck \\
    --admission admission.json --run run-attempt-1.json --main-tip <sha>
python3 scripts/ci/post_merge_report.py record write \\
    --admission ci-admission/admission.json --run run.json --jobs jobs.json \\
    --plan ci-resolved-plan/resolved-plan.json --scope-attempt 1 \\
    --artifacts ci-artifacts --out post-merge-record.json
python3 scripts/ci/post_merge_report.py record read --record post-merge-record.json
python3 scripts/ci/post_merge_report.py request classify --run run.json --jobs jobs.json \\
    --replacement-admission later/admission.json --replacement-run later-run.json
```
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import sys
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

import schema

ADMISSION_KIND = "ci_admission"
ADMISSION_SCHEMA_VERSION = 1
ADMISSION_ARTIFACT = "ci-admission"
ADMISSION_MEMBER = "admission.json"
WORKFLOW_PATH = ".github/workflows/ci.yml"
MAIN_BRANCH = "main"
# Each scoped mode is admitted by exactly one GitHub event.
MODE_OF_EVENT = {"push": "push", "workflow_dispatch": "recheck"}
ADMISSION_FIELDS = (
    "kind", "schema_version", "repository", "repository_id", "workflow_path", "run_id", "attempt",
    "event", "mode", "triggering_head", "admitted_head", "admitted_at",
)

_SHA = re.compile(r"[0-9a-f]{40}")
_REPOSITORY = re.compile(r"[^/\s]+/[^/\s]+")
_INSTANT = re.compile(r"\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d+)?Z")


class AdmissionError(ValueError):
    """A located refusal: the source, then one `pointer: detail` per problem."""

    def __init__(self, source: str, problems: list[str]) -> None:
        super().__init__(f"{source}: " + "; ".join(problems))
        self.source = source
        self.problems = problems


def _positive(value: Any) -> bool:
    return type(value) is int and value > 0


def _instant(value: Any) -> bool:
    if not isinstance(value, str) or not _INSTANT.fullmatch(value):
        return False
    try:
        datetime.strptime(value[:19], "%Y-%m-%dT%H:%M:%S")
    except ValueError:
        return False
    return True


# (accepts, what a valid value is), per body field.
_VALIDATORS: dict[str, tuple[Any, str]] = {
    "repository": (lambda value: isinstance(value, str) and _REPOSITORY.fullmatch(value) is not None, "owner/name"),
    "repository_id": (_positive, "a positive integer"),
    "workflow_path": (lambda value: value == WORKFLOW_PATH, repr(WORKFLOW_PATH)),
    "run_id": (_positive, "a positive integer"),
    "attempt": (_positive, "a positive integer"),
    "event": (lambda value: isinstance(value, str) and value in MODE_OF_EVENT, f"one of {sorted(MODE_OF_EVENT)}"),
    "mode": (
        lambda value: isinstance(value, str) and value in MODE_OF_EVENT.values(),
        f"one of {sorted(MODE_OF_EVENT.values())}",
    ),
    "triggering_head": (lambda value: isinstance(value, str) and _SHA.fullmatch(value) is not None, "a full Git object ID"),
    "admitted_head": (lambda value: isinstance(value, str) and _SHA.fullmatch(value) is not None, "a full Git object ID"),
    "admitted_at": (_instant, "a UTC RFC 3339 time ending in Z"),
}


def admission_problems(document: Any) -> list[str]:
    """Every located problem of an admission document; empty when valid.

    A wrong `kind` or `schema_version` is the only problem reported, so a
    document from another generation never reads as a pile of field errors.
    """
    if not isinstance(document, dict):
        return ["(document): must be a ci_admission object"]
    if "kind" not in document:
        return ["/kind: is required"]
    if document["kind"] != ADMISSION_KIND:
        return [f"/kind: is {document['kind']!r}, expected {ADMISSION_KIND!r}"]
    if "schema_version" not in document:
        return ["/schema_version: is required"]
    if not schema.is_version(document["schema_version"], ADMISSION_SCHEMA_VERSION):
        return [
            f"/schema_version: incompatible {ADMISSION_KIND} version "
            f"{json.dumps(document['schema_version'])}; this reader reads {ADMISSION_SCHEMA_VERSION}"
        ]
    problems = []
    for name, (accepts, what) in _VALIDATORS.items():
        if name not in document:
            problems.append(f"/{name}: is required")
        elif document[name] is None:
            problems.append(f"/{name}: is null")
        elif not accepts(document[name]):
            problems.append(f"/{name}: must be {what}, not {json.dumps(document[name])}")
    problems.extend(f"/{name}: is not a field of this document" for name in sorted(set(document) - set(ADMISSION_FIELDS)))
    event, mode = document.get("event"), document.get("mode")
    if not problems and MODE_OF_EVENT[event] != mode:
        problems.append(f"/mode: is {mode!r}, but a {event} request is admitted as {MODE_OF_EVENT[event]!r}")
    return problems


def build_admission(
    *,
    repository: str,
    repository_id: int,
    run_id: int,
    attempt: int,
    event: str,
    mode: str,
    triggering_head: str,
    admitted_head: str,
    admitted_at: datetime | None = None,
) -> dict[str, Any]:
    """The admission `validation` uploads, admitted now unless `admitted_at`.

    ## Errors

    Raises `AdmissionError` when the result would not read back.
    """
    instant = (admitted_at or datetime.now(timezone.utc)).astimezone(timezone.utc)
    document = {
        "kind": ADMISSION_KIND,
        "schema_version": ADMISSION_SCHEMA_VERSION,
        "repository": repository,
        "repository_id": repository_id,
        "workflow_path": WORKFLOW_PATH,
        "run_id": run_id,
        "attempt": attempt,
        "event": event,
        "mode": mode,
        "triggering_head": triggering_head,
        "admitted_head": admitted_head,
        "admitted_at": instant.strftime("%Y-%m-%dT%H:%M:%SZ"),
    }
    problems = admission_problems(document)
    if problems:
        raise AdmissionError("the admission to write", problems)
    return document


def read_admission(text: str, source: str) -> dict[str, Any]:
    """The admission in `text`, strictly loaded; `source` names it in errors.

    ## Errors

    Raises `AdmissionError` for invalid or non-strict JSON, a wrong kind or
    version, or any field problem.
    """
    try:
        document = schema.loads_strict(text)
    except ValueError as error:
        raise AdmissionError(source, [f"(document): {error}"]) from None
    problems = admission_problems(document)
    if problems:
        raise AdmissionError(source, problems)
    return document


def _run_field(run: dict[str, Any], path: str, accepts: Any, what: str, problems: list[str]) -> Any:
    value: Any = run
    for part in path.split("/"):
        if not isinstance(value, dict) or part not in value:
            problems.append(f"/{path}: is absent")
            return None
        value = value[part]
    if value is None:
        problems.append(f"/{path}: is null")
        return None
    if not accepts(value):
        problems.append(f"/{path}: must be {what}")
        return None
    return value


def bind_admission(admission: dict[str, Any], run: Any, source: str = "the run attempt") -> str:
    """The admitted head, once `admission` matches GitHub's `run` document
    (`/actions/runs/{id}/attempts/{n}`) of the attempt that wrote it.

    The admission must name this run's repository and not a fork, `ci.yml`
    on `main`, the run's event, the exact run and attempt, and GitHub's
    head as its triggering head. `main`'s tip is not read here.

    ## Errors

    Raises `AdmissionError` for a malformed run document or any mismatch.
    """
    if not isinstance(run, dict):
        raise AdmissionError(source, ["(document): must be an object"])
    problems: list[str] = []
    text = lambda value: isinstance(value, str) and value != ""  # noqa: E731
    facts = {
        "id": _run_field(run, "id", _positive, "a positive integer", problems),
        "run_attempt": _run_field(run, "run_attempt", _positive, "a positive integer", problems),
        "path": _run_field(run, "path", text, "a non-empty string", problems),
        "event": _run_field(run, "event", text, "a non-empty string", problems),
        "head_sha": _run_field(run, "head_sha", text, "a non-empty string", problems),
        "head_branch": _run_field(run, "head_branch", text, "a non-empty string", problems),
        "repository/id": _run_field(run, "repository/id", _positive, "a positive integer", problems),
        "repository/full_name": _run_field(run, "repository/full_name", text, "a non-empty string", problems),
        "head_repository/id": _run_field(run, "head_repository/id", _positive, "a positive integer", problems),
    }
    if problems:
        raise AdmissionError(source, problems)
    expected = (
        ("repository", "repository/full_name"),
        ("repository_id", "repository/id"),
        ("workflow_path", "path"),
        ("event", "event"),
        ("run_id", "id"),
        ("attempt", "run_attempt"),
        ("triggering_head", "head_sha"),
    )
    for field, fact in expected:
        if admission[field] != facts[fact]:
            problems.append(f"/{fact}: is {json.dumps(facts[fact])}, but the admission's {field} is {json.dumps(admission[field])}")
    if facts["head_repository/id"] != facts["repository/id"]:
        problems.append(f"/head_repository/id: is {facts['head_repository/id']}; a fork's run is never admitted")
    if facts["head_branch"] != MAIN_BRANCH:
        problems.append(f"/head_branch: is {json.dumps(facts['head_branch'])}; only {MAIN_BRANCH} is admitted")
    if problems:
        raise AdmissionError(source, problems)
    return admission["admitted_head"]


class StaleAdmission(Exception):
    """A trusted admitted head that is no longer `main`'s tip."""

    def __init__(self, admitted_head: str, main_tip: str) -> None:
        super().__init__(f"stale: admitted {admitted_head} but main is now {main_tip}")
        self.admitted_head = admitted_head
        self.main_tip = main_tip


def require_current(admitted_head: str, main_tip: Any, source: str = "--main-tip") -> str:
    """`admitted_head`, once it is still `main_tip`.

    A rerun attempt retests its admitted head only while that head is
    `main`'s tip (ruling `stale-retry-recovery`); an older head is left for
    the next admission to carry forward.

    ## Errors

    Raises `AdmissionError` when `main_tip` is not a full Git object ID, and
    `StaleAdmission` when it differs from `admitted_head`.
    """
    if not isinstance(main_tip, str) or _SHA.fullmatch(main_tip) is None:
        raise AdmissionError(source, [f"(value): must be a full Git object ID, not {json.dumps(main_tip)}"])
    if main_tip != admitted_head:
        raise StaleAdmission(admitted_head, main_tip)
    return admitted_head


# ---------------------------------------------------------------------------
# The run record (`ci_post_merge_record`, written at 2, read at 1 and 2)
# ---------------------------------------------------------------------------

RECORD_KIND = "ci_post_merge_record"
RECORD_SCHEMA_VERSION = 2
#: The versions `read_record` accepts. A version-1 record is history: its
#: build rows carry none of the version-2 fields.
READABLE_RECORD_VERSIONS = (1, 2)
RECORD_ARTIFACT = "ci-post-merge-record"
RECORD_MEMBER = "post-merge-record.json"

#: `--admission` names no readable file: nothing was admitted, so no
#: admission-backed record exists to write.
EXIT_NO_ADMISSION = 4

DISPOSITIONS = ("proven", "failed", "conflict", "unproved", "unavailable", "accepted-gap")
PROVENANCES = ("inherited", "reused", "executed")
FAILURE_CLASSES = (
    "test-failure", "build-failure", "shared-producer-failure", "not-executed", "incomplete-publication",
)
#: Why a record carries no plan. `plan-artifact-unavailable` is a scope job
#: that succeeded but whose plan the record job could not download; the
#: others name how the exact attempt's scope job ended.
PLAN_UNAVAILABLE_REASONS = (
    "scope-not-listed", "scope-skipped", "scope-cancelled", "scope-failed", "scope-incomplete",
    "plan-artifact-unavailable",
)
#: The display name of `ci.yml`'s `scope` job, as the jobs listing spells it.
SCOPE_JOB_NAME = "Choose required work"
#: An area's audit job: `Check required results` today, `coverage-audit` in
#: historical runs.
AUDIT_JOB = re.compile(r"(^|/ )(?:coverage-audit|Check required results)$")
#: The Windows and WSL2 environments whose first job start the record times.
WINDOWS = "windows-latest"
WSL2 = "wsl2-ubuntu"

#: `ci-rollup`'s `RESULT_SCHEMA_VERSION` and its `coverage-proof.json`
#: (`ci_slice_proof` version 1), the two members of an area slice.
SLICE_RESULT_VERSION = 5
PROOF_KIND = "ci_slice_proof"
PROOF_SCHEMA_VERSION = 1
PROOF_MEMBER = "coverage-proof.json"
PROOF_FIELDS = ("kind", "schema_version", "cells", "global_findings")
PROOF_CELL_FIELDS = ("package", "environment", "gate", "disposition", "findings")
#: The proof's closed vocabulary, as observed coverage. Only `proven` (and
#: its narrowed form, which proves exactly the narrowed cell the plan holds)
#: claims the cell; a value this reader does not know claims nothing.
PROOF_DISPOSITIONS = {
    "proven": "proven",
    "proven-narrowed": "proven",
    "failed": "failed",
    "accepted-gap": "accepted-gap",
    "missing": "unproved",
    "skipped-excused": "unproved",
    "nothing-to-run": "unproved",
    "unproved": "unproved",
}
#: The failure stage of a producer's failed step (`runner_loss.failure_stage`)
#: as a failure class. A stage absent here (`setup`, `other`, `unknown`)
#: means the gate never ran: `not-executed`.
STAGE_FAILURE_CLASSES = {
    "test": "test-failure",
    "lint": "test-failure",
    "check": "build-failure",
    "archive": "build-failure",
    "artifact-upload": "incomplete-publication",
}
#: `build_status.RESULTS`: what a build owner's status may report.
BUILD_RESULTS = ("success", "failure", "cancelled")

#: `build-classification.json` (`ci_build_classification` version 1), the
#: producer's own account beside `build-status.json` in the bound status
#: artifact; `ci-build-archive.rs::BuildClassification` writes it and
#: `evidence_client::run_records::BuildClassification` is its Rust reader.
CLASSIFICATION_KIND = "ci_build_classification"
CLASSIFICATION_SCHEMA_VERSION = 1
CLASSIFICATION_MEMBER = "build-classification.json"
#: The stages of one planned build, in the order a producer passes them.
BUILD_STAGES = ("preflight", "setup", "compile", "archive", "manifest", "upload")
#: A version-2 build row's outcome; a producer claims only `PRODUCER_OUTCOMES`.
BUILD_OUTCOMES = ("built", "compatible-reuse", "compile-failed", "infrastructure", "unavailable")
PRODUCER_OUTCOMES = ("built", "compile-failed", "infrastructure")
DIAGNOSTIC_CLASSES = (
    "compiler-error", "linker-error", "build-interrupted", "preflight-refused", "setup-failed",
    "archive-failed", "manifest-failed", "upload-failed", "cancelled",
)
#: The classes that establish a compile failure.
COMPILE_FAILURE_CLASSES = ("compiler-error", "linker-error")
DIAGNOSTIC_MAX_BYTES = 4096
DIAGNOSTIC_MAX_LINES = 20
#: The version-2 build-row fields, after the version-1 ones.
BUILD_V2_FIELDS = ("job_id", "outcome", "completed_stages", "archive", "diagnostic")
#: Job statuses before a job has started on a runner.
_UNSTARTED = ("queued", "waiting", "pending", "requested")

RECORD_FIELDS = (
    "kind", "schema_version", "admission", "github", "plan_sha256", "scope_attempt",
    "plan_unavailable_reason", "environments", "cells", "builds", "latency",
)


class RecordError(AdmissionError):
    """A located refusal of a record input or document; nothing is written."""


class NoAdmission(Exception):
    """No admission document exists, so there is no admission-backed record."""


def _located(source: str, problems: list[str]) -> RecordError:
    return RecordError(source, problems)


def _read_strict(path: Path) -> tuple[bytes, Any]:
    """`path`'s exact bytes and its strictly loaded JSON document."""
    try:
        raw = path.read_bytes()
    except OSError as error:
        raise _located(str(path), [f"(document): cannot be read: {error}"]) from None
    try:
        return raw, schema.loads_strict(raw.decode("utf-8"))
    except (UnicodeDecodeError, ValueError) as error:
        raise _located(str(path), [f"(document): {error}"]) from None


def _nullable(accepts: Any) -> Any:
    return lambda value: value is None or accepts(value)


def _string(value: Any) -> bool:
    return isinstance(value, str) and value != ""


def _strings(value: Any) -> bool:
    return isinstance(value, list) and all(_string(item) for item in value)


def _shape_problems(value: Any, fields: dict[str, tuple[Any, str]], at: str, closed: bool = True) -> list[str]:
    """Each `fields` entry present and accepted (an explicit `null` only where
    its validator admits one); with `closed`, no other member.

    The one field validator every GitHub fact and record object below shares.
    """
    if not isinstance(value, dict):
        return [f"{at or '(document)'}: must be an object, not {json.dumps(value)[:80]}"]
    problems = []
    for name, (accepts, what) in fields.items():
        if name not in value:
            problems.append(f"{at}/{name}: is required")
        elif not accepts(value[name]):
            shown = "null" if value[name] is None else json.dumps(value[name])[:80]
            problems.append(f"{at}/{name}: must be {what}, not {shown}")
    if closed:
        problems.extend(f"{at}/{name}: is not a field of this document" for name in sorted(set(value) - set(fields)))
    return problems


_RUN_FIELDS: dict[str, tuple[Any, str]] = {
    "id": (_positive, "a positive integer"),
    "run_attempt": (_positive, "a positive integer"),
    "status": (_string, "a non-empty string"),
    "conclusion": (_nullable(_string), "a non-empty string or null"),
    "created_at": (_instant, "a UTC RFC 3339 time ending in Z"),
    "run_started_at": (_instant, "a UTC RFC 3339 time ending in Z"),
    "html_url": (_string, "a non-empty string"),
}

_STEP_FIELDS: dict[str, tuple[Any, str]] = {
    "name": (_string, "a non-empty string"),
    "status": (_string, "a non-empty string"),
    "conclusion": (_nullable(_string), "a non-empty string or null"),
}

_JOB_FIELDS: dict[str, tuple[Any, str]] = {
    "status": (_string, "a non-empty string"),
    "conclusion": (_nullable(_string), "a non-empty string or null"),
    "started_at": (_nullable(_instant), "a UTC RFC 3339 time or null"),
    "html_url": (_nullable(_string), "a non-empty string or null"),
}


_REQUEST_RUN_FIELDS: dict[str, tuple[Any, str]] = {
    **_RUN_FIELDS,
    "head_sha": (lambda value: isinstance(value, str) and _SHA.fullmatch(value) is not None, "a full Git object ID"),
    "repository": (lambda value: isinstance(value, dict) and _string(value.get("full_name")),
                   "an object with a full_name"),
}


def read_run(document: Any, source: str, *, request: bool = False) -> dict[str, Any]:
    """GitHub's `/actions/runs/{id}/attempts/{n}` facts the record reports;
    with `request`, also the head and repository `classify_request` compares.

    ## Errors

    Raises `RecordError` naming every absent, null, or mistyped fact.
    """
    problems = _shape_problems(document, _REQUEST_RUN_FIELDS if request else _RUN_FIELDS, "", closed=False)
    if problems:
        raise _located(source, problems)
    return document


def read_attempt_jobs(document: Any, attempt: int, source: str) -> list[dict[str, Any]]:
    """The exact attempt's jobs (`gh api --paginate --slurp` pages), by ID.

    The listing must be complete and name no job of a later attempt
    (`artifact_binding.read_jobs`); each job must state its status,
    conclusion, start, and URL, `null` where GitHub has none.

    ## Errors

    Raises `RecordError` with the page and job pointer of the first bad job.
    """
    import artifact_binding

    try:
        by_id = artifact_binding.read_jobs(document, attempt, source)
    except artifact_binding.BindingError as error:
        raise _located(error.source, error.problems) from None
    pages = document if isinstance(document, list) else [document]
    problems = []
    for index, page in enumerate(pages):
        at = f"/{index}" if isinstance(document, list) else ""
        for position, job in enumerate(page["jobs"]):
            where = f"{at}/jobs/{position}"
            problems.extend(_shape_problems(job, _JOB_FIELDS, where, closed=False))
            steps = job.get("steps")
            if "steps" in job and not isinstance(steps, list):
                problems.append(f"{where}/steps: must be a list when present")
            for number, step in enumerate(steps if isinstance(steps, list) else []):
                problems.extend(_shape_problems(step, _STEP_FIELDS, f"{where}/steps/{number}", closed=False))
    if problems:
        raise _located(source, problems)
    return [by_id[identifier] for identifier in sorted(by_id)]


def _single_job(jobs: list[dict[str, Any]], name: str) -> tuple[dict[str, Any] | None, int]:
    matches = [job for job in jobs if job["name"] == name]
    return (matches[0] if len(matches) == 1 else None), len(matches)


def started(job: dict[str, Any]) -> bool:
    """Whether a listed job reached a runner.

    GitHub stamps `started_at` on a skipped job and on one cancelled while
    queued, so a start also needs a running or completed job that is not
    skipped and that either is still running or reported a step.
    """
    return (
        job["started_at"] is not None
        and job["conclusion"] != "skipped"
        and job["status"] not in _UNSTARTED
        and (job["status"] == "in_progress" or bool(job.get("steps")))
    )


def _parse_instant(value: str) -> datetime:
    return datetime.strptime(value[:19], "%Y-%m-%dT%H:%M:%S").replace(tzinfo=timezone.utc)


def bind_record_inputs(
    admission: dict[str, Any], run: dict[str, Any], jobs: list[dict[str, Any]], *, run_source: str, jobs_source: str
) -> None:
    """Refuse an admission that is not this run's, or not from the attempt the
    exact attempt's jobs say last ran the admission job.

    A partial rerun that keeps the admission job keeps its admission, so the
    admission's attempt may precede the run's; GitHub's run facts other than
    the attempt are the same for every attempt.

    ## Errors

    Raises `RecordError` (or `AdmissionError` from `bind_admission`).
    """
    import runner_loss

    if run["id"] != admission["run_id"]:
        raise _located(run_source, [f"/id: is {run['id']}, but the admission is of run {admission['run_id']}"])
    if admission["attempt"] > run["run_attempt"]:
        raise _located(
            run_source, [f"/run_attempt: is {run['run_attempt']}, before the admission's attempt {admission['attempt']}"]
        )
    bind_admission(admission, {**run, "run_attempt": admission["attempt"]}, run_source)
    job, count = _single_job(jobs, runner_loss.ADMISSION_JOB_NAME)
    if job is None:
        raise _located(jobs_source, [f"(document): lists {count} `{runner_loss.ADMISSION_JOB_NAME}` jobs, expected 1"])
    if job["run_attempt"] != admission["attempt"]:
        raise _located(
            jobs_source,
            [f"/jobs/{job['id']}/run_attempt: `{runner_loss.ADMISSION_JOB_NAME}` last ran in attempt "
             f"{job['run_attempt']}, but the admission is attempt {admission['attempt']}"],
        )


def read_record_plan(
    path: Path, scope_attempt: int, admission: dict[str, Any], jobs: list[dict[str, Any]], jobs_source: str
) -> tuple[dict[str, Any], str]:
    """The scoped plan `ci-resolved-plan-<scope_attempt>` and its exact-byte SHA-256.

    It must validate as a resolved plan (as of the admission's day), plan
    the admitted head as a push with coverage anchors, and come from the
    attempt the exact attempt's jobs say last ran the scope job.

    ## Errors

    Raises `RecordError`; the plan's problems carry the planner's codes.
    """
    raw, document = _read_strict(path)
    problems = schema.validate_resolved_plan(document, admission["admitted_at"][:10])
    if problems:
        raise _located(str(path), problems)
    if document["head"] != admission["admitted_head"]:
        problems.append(f"/head: is {document['head']}, but the admitted head is {admission['admitted_head']}")
    if document.get("event") != "push":
        problems.append(f"/event: is {json.dumps(document.get('event'))}; a scoped request plans as push")
    if "coverage_anchors" not in document:
        problems.append("/coverage_anchors: is required on a scoped request's plan")
    if problems:
        raise _located(str(path), problems)
    job, count = _single_job(jobs, SCOPE_JOB_NAME)
    if job is None or job["run_attempt"] != scope_attempt:
        ran = f"last ran in attempt {job['run_attempt']}" if job else f"is listed {count} times"
        raise _located(jobs_source, [f"(document): `{SCOPE_JOB_NAME}` {ran}, but --scope-attempt is {scope_attempt}"])
    return document, hashlib.sha256(raw).hexdigest()


def plan_unavailable_reason(jobs: list[dict[str, Any]]) -> str:
    """Why no plan reached the record, from the exact attempt's scope job."""
    job, _ = _single_job(jobs, SCOPE_JOB_NAME)
    if job is None:
        return "scope-not-listed"
    if job["status"] != "completed":
        return "scope-incomplete"
    return {
        "success": "plan-artifact-unavailable",
        "skipped": "scope-skipped",
        "cancelled": "scope-cancelled",
    }.get(job["conclusion"], "scope-failed")


def _cell_key(entry: dict[str, Any], gate: str = "gate") -> tuple[str, str, str]:
    return (entry["package"], entry["environment"], entry[gate])


def _proof_problems(document: Any) -> list[str]:
    if not isinstance(document, dict):
        return [f"(document): must be a {PROOF_KIND} object"]
    if document.get("kind") != PROOF_KIND:
        return [f"/kind: must be {PROOF_KIND!r}, not {json.dumps(document.get('kind'))}"]
    if not schema.is_version(document.get("schema_version"), PROOF_SCHEMA_VERSION):
        return [f"/schema_version: this reader reads {PROOF_SCHEMA_VERSION}, not {json.dumps(document.get('schema_version'))}"]
    fields = {
        "kind": (lambda value: True, ""),
        "schema_version": (lambda value: True, ""),
        "cells": (lambda value: isinstance(value, list), "a list"),
        "global_findings": (_strings, "a list of non-empty strings"),
    }
    problems = _shape_problems(document, fields, "")
    cell_fields = {
        "package": (_string, "a non-empty string"),
        "environment": (_string, "a non-empty string"),
        "gate": (_string, "a non-empty string"),
        "disposition": (_string, "a non-empty string"),
        "findings": (_strings, "a list of non-empty strings"),
    }
    seen = set()
    for index, cell in enumerate(document.get("cells") if isinstance(document.get("cells"), list) else []):
        cell_problems = _shape_problems(cell, cell_fields, f"/cells/{index}")
        problems.extend(cell_problems)
        if not cell_problems:
            if _cell_key(cell) in seen:
                problems.append(f"/cells/{index}: repeats an earlier cell")
            seen.add(_cell_key(cell))
    return problems


def _result_problems(document: Any) -> list[str]:
    """The result document's version, then each cell's key and test identities."""
    if not isinstance(document, dict):
        return ["(document): must be a result object"]
    if not schema.is_version(document.get("schema_version"), SLICE_RESULT_VERSION):
        return [f"/schema_version: this reader reads {SLICE_RESULT_VERSION}, not {json.dumps(document.get('schema_version'))}"]
    cells = document.get("cells")
    if not isinstance(cells, list):
        return ["/cells: must be a list"]
    fields = {
        "package": (_string, "a non-empty string"),
        "environment": (_string, "a non-empty string"),
        "tier": (_string, "a non-empty string"),
    }
    problems = []
    for index, cell in enumerate(cells):
        problems.extend(_shape_problems(cell, fields, f"/cells/{index}", closed=False))
        if isinstance(cell, dict) and "failed_tests" in cell and not _strings(cell["failed_tests"]):
            problems.append(f"/cells/{index}/failed_tests: must be a list of non-empty strings")
    return problems


def _slice_member(directory: Path, name: str, problems_of: Any) -> tuple[Any, list[str]]:
    path = directory / name
    try:
        document = schema.loads_strict(path.read_bytes().decode("utf-8"))
    except (OSError, UnicodeDecodeError, ValueError) as error:
        return None, [f"{directory.name}/{name}: (document): {error}"]
    return document, [f"{directory.name}/{name}: {problem}" for problem in problems_of(document)]


def read_area_slice(
    area: str,
    jobs: list[dict[str, Any]],
    artifacts: Path,
    *,
    run_id: int,
    attempt: int,
    admitted_head: str,
    plan_sha256: str,
) -> dict[str, Any]:
    """One area's slice, taken only from `ci-results-<slug>-<k>`.

    `k` is the `run_attempt` the exact attempt's jobs give the area's audit
    job, so a job that ran again in this attempt never reads its older
    upload, and a retained slice is read only once its `binding.json`
    proves it (`artifact_binding.verify_artifact`).

    ## Returns

    `{failure_class, detail, source_attempt, proof, failed_tests,
    global_findings}`: `proof` maps a cell key to its proof disposition and
    is `None` when the slice is unavailable, `failure_class` and `detail`
    then saying why (`not-executed` for an audit that never ran,
    `incomplete-publication` for one whose slice is missing or invalid).
    """
    import artifact_binding

    unavailable = {"proof": None, "failed_tests": {}, "global_findings": [], "source_attempt": None}
    audits = [
        job for job in jobs
        if job["name"].startswith(f"area-ci ({area}) / ") and AUDIT_JOB.search(job["name"])
    ]
    if len(audits) != 1:
        return {**unavailable, "failure_class": "not-executed",
                "detail": f"the attempt lists {len(audits)} audit jobs for area {area}, expected 1"}
    [audit] = audits
    source = audit["run_attempt"]
    # The planner's `projection::area_slug`: `/` is rejected in artifact names.
    logical = f"ci-results-{area.replace('/', '--')}"
    directory = artifacts / f"{logical}-{source}"
    unavailable["source_attempt"] = source
    if not directory.is_dir():
        if audit["status"] != "completed" or audit["conclusion"] in ("skipped", "cancelled"):
            return {**unavailable, "failure_class": "not-executed",
                    "detail": f"the area audit ended {audit['conclusion'] or audit['status']} before publishing {directory.name}"}
        return {**unavailable, "failure_class": "incomplete-publication",
                "detail": f"the attempt-{source} audit published no {directory.name}"}
    problems = artifact_binding.verify_artifact(
        directory, run_id=run_id, attempt=attempt, admitted_head=admitted_head, plan_sha256=plan_sha256,
        jobs={job["id"]: job for job in jobs}, artifact=logical,
    )
    if not problems:
        binding = artifact_binding.read_binding(
            (directory / artifact_binding.BINDING_MEMBER).read_text(encoding="utf-8"), artifact_binding.BINDING_MEMBER
        )
        if binding["source_attempt"] != source:
            problems.append(f"/source_attempt is {binding['source_attempt']}, but the artifact is named for attempt {source}")
        if binding["area"] != area:
            problems.append(f"/area is {json.dumps(binding['area'])}, not {area!r}")
        if binding["producer_job_id"] not in (None, audit["id"]):
            problems.append(f"/producer_job_id {binding['producer_job_id']} is not the area audit job {audit['id']}")
    if problems:
        return {**unavailable, "failure_class": "incomplete-publication",
                "detail": f"{directory.name}/binding.json: " + "; ".join(problems)}
    proof, problems = _slice_member(directory, PROOF_MEMBER, _proof_problems)
    results, result_problems = _slice_member(directory, f"{logical}.json", _result_problems)
    problems += result_problems
    if problems:
        return {**unavailable, "failure_class": "incomplete-publication", "detail": "; ".join(problems)}
    return {
        "failure_class": None,
        "detail": None,
        "source_attempt": source,
        "proof": {_cell_key(cell): cell["disposition"] for cell in proof["cells"]},
        "failed_tests": {
            _cell_key(cell, "tier"): sorted(set(cell.get("failed_tests", []))) for cell in results["cells"]
        },
        "global_findings": proof["global_findings"],
    }


# --- build classification (`ci_build_classification` version 1) --------------

_HEX16 = re.compile(r"[0-9a-f]{16}")
_HEX64 = re.compile(r"[0-9a-f]{64}")
_COMPILER_CODE = re.compile(r"[A-Z][A-Za-z0-9]{4,15}")


def _ordered_stages(value: Any) -> bool:
    """A list of `BUILD_STAGES` in their canonical order, each once."""
    if not isinstance(value, list) or not all(isinstance(stage, str) and stage in BUILD_STAGES for stage in value):
        return False
    positions = [BUILD_STAGES.index(stage) for stage in value]
    return all(left < right for left, right in zip(positions, positions[1:]))


def bounded_text(value: Any) -> bool:
    """`contracts::is_bounded_text`: non-empty, within the diagnostic bounds,
    and free of control characters other than newline and tab."""
    import unicodedata

    return (
        isinstance(value, str) and value != ""
        and len(value.encode("utf-8")) <= DIAGNOSTIC_MAX_BYTES
        and len(value.split("\n")) <= DIAGNOSTIC_MAX_LINES
        and not any(unicodedata.category(char) == "Cc" and char not in "\n\t" for char in value)
    )


_ARCHIVE_IDENTITY = {
    "realized_digest": (lambda value: isinstance(value, str) and _HEX16.fullmatch(value) is not None,
                        "16 lowercase hex digits"),
    "archive_blake3": (lambda value: isinstance(value, str) and _HEX64.fullmatch(value) is not None,
                       "64 lowercase hex digits"),
}
_DIAGNOSTIC = {
    "failure_class": (lambda value: value in DIAGNOSTIC_CLASSES, f"one of {DIAGNOSTIC_CLASSES}"),
    "compiler_code": (lambda value: value is None or (isinstance(value, str) and _COMPILER_CODE.fullmatch(value) is not None),
                      "a compiler error code such as E0308, or null"),
    "text": (lambda value: value is None or bounded_text(value),
             f"sanitized text of at most {DIAGNOSTIC_MAX_LINES} lines and {DIAGNOSTIC_MAX_BYTES} bytes, or null"),
}


def _nested(value: Any, fields: dict[str, tuple[Any, str]], at: str) -> list[str]:
    """A nullable closed object: `null`, or `fields` exactly."""
    return [] if value is None else _shape_problems(value, fields, at)


def outcome_problems(
    outcome: str, stage: str | None, completed: list[str], archive: Any, diagnostic: Any, at: str
) -> list[str]:
    """`contracts::outcome_problems`: an archive exactly for a finished build,
    a compiler or linker diagnostic exactly for a compile failure that never
    completed `compile`, and no failed stage that was also completed."""
    problems = []
    finished = outcome in ("built", "compatible-reuse")
    compiled = "compile" in completed
    compile_class = isinstance(diagnostic, dict) and diagnostic.get("failure_class") in COMPILE_FAILURE_CLASSES
    if finished != (archive is not None):
        problems.append(f"{at}/archive: is given exactly when the outcome is built or compatible-reuse, not {outcome}")
    if finished and not compiled:
        problems.append(f"{at}/completed_stages: must include compile for a finished build")
    if finished and diagnostic is not None:
        problems.append(f"{at}/diagnostic: is null for a finished build")
    if outcome == "compile-failed":
        if diagnostic is None:
            problems.append(f"{at}/diagnostic: is required for a compile failure")
        elif not compile_class:
            problems.append(f"{at}/diagnostic/failure_class: must be a compiler or linker error for a compile failure")
        elif compiled or (stage is not None and stage != "compile"):
            problems.append(f"{at}/stage: a compile failure stops at compile and never completes it")
    if outcome == "infrastructure":
        if diagnostic is None:
            problems.append(f"{at}/diagnostic: is required for an infrastructure failure")
        elif compile_class:
            problems.append(f"{at}/diagnostic/failure_class: a structured compiler error is a compile failure, "
                            "not infrastructure")
    if stage is not None and stage in completed:
        problems.append(f"{at}/stage: names a stage the build also completed")
    return problems


_CLASSIFICATION_FIELDS = {
    "kind": (lambda value: True, ""),
    "schema_version": (lambda value: True, ""),
    "package": (_string, "a non-empty string"),
    "key": (_string, "a non-empty string"),
    "producer": (_string, "a non-empty string"),
    "artifact": (_string, "a non-empty string"),
    "outcome": (lambda value: value in PRODUCER_OUTCOMES, f"one of {PRODUCER_OUTCOMES}"),
    "stage": (lambda value: value is None or value in BUILD_STAGES, f"one of {BUILD_STAGES} or null"),
    "completed_stages": (_ordered_stages, "the stages completed, each once, in order"),
    "archive": (lambda value: value is None or isinstance(value, dict), "an archive identity or null"),
    "diagnostic": (lambda value: value is None or isinstance(value, dict), "a build diagnostic or null"),
}


def classification_problems(document: Any) -> list[str]:
    """Every located problem of a `build-classification.json`; empty when valid.

    Mirrors `evidence_client::run_records::BuildClassification`: `kind` and
    `schema_version` are judged first, unknown fields are refused, and the
    outcome invariants apply with `stage` null exactly for a built archive.
    """
    if not isinstance(document, dict):
        return [f"(document): must be a {CLASSIFICATION_KIND} object"]
    if document.get("kind") != CLASSIFICATION_KIND:
        return [f"/kind: is {json.dumps(document.get('kind'))}, expected {CLASSIFICATION_KIND!r}"]
    if not schema.is_version(document.get("schema_version"), CLASSIFICATION_SCHEMA_VERSION):
        return [f"/schema_version: incompatible {CLASSIFICATION_KIND} version "
                f"{json.dumps(document.get('schema_version'))}; this reader reads {CLASSIFICATION_SCHEMA_VERSION}"]
    problems = _shape_problems(document, _CLASSIFICATION_FIELDS, "")
    if problems:
        return problems
    problems += _nested(document["archive"], _ARCHIVE_IDENTITY, "/archive")
    problems += _nested(document["diagnostic"], _DIAGNOSTIC, "/diagnostic")
    if problems:
        return problems
    problems += outcome_problems(
        document["outcome"], document["stage"], document["completed_stages"], document["archive"],
        document["diagnostic"], "",
    )
    if (document["outcome"] == "built") == (document["stage"] is not None):
        problems.append("/stage: is null exactly when the archive was built")
    return problems


def read_classification(path: Path, build: dict[str, Any]) -> tuple[dict[str, Any] | None, str | None]:
    """The classification at `path` for the planned `build`, or why it is unusable.

    Returns `(document, None)` or `(None, reason)`; the reason locates the
    member and each problem. A classification naming another record is
    refused, as `build_status.parse` refuses such a status.
    """
    source = f"{path.parent.name}/{CLASSIFICATION_MEMBER}"
    try:
        document = schema.loads_strict(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError, ValueError) as error:
        return None, f"{source}: (document): {error}"
    problems = classification_problems(document)
    if not problems:
        problems = [
            f"/{field}: is {json.dumps(document[field])}, but the planned build's is {json.dumps(build[field])}"
            for field in ("package", "key", "producer", "artifact") if document[field] != build[field]
        ]
    if problems:
        return None, f"{source}: " + "; ".join(problems)
    return document, None


def _unclassified(owner: dict[str, Any] | None) -> tuple[str, dict[str, Any] | None]:
    """A build with no classification to read: an owner job that was
    cancelled or failed interrupted it; otherwise nothing is known."""
    conclusion = owner["conclusion"] if owner else None
    if conclusion == "cancelled":
        return "infrastructure", {"failure_class": "cancelled", "compiler_code": None, "text": None}
    if conclusion == "failure":
        return "infrastructure", {"failure_class": "build-interrupted", "compiler_code": None, "text": None}
    return "unavailable", None


def build_rows(
    plan: dict[str, Any],
    jobs: list[dict[str, Any]],
    artifacts: Path,
    *,
    run_id: int,
    attempt: int,
    admitted_head: str,
    plan_sha256: str,
) -> list[dict[str, Any]]:
    """One row per planned build: what its owner reported, `null` where unknown.

    A status is read from `build-status-{package}-{producer}-{key}` only once
    its binding proves it this attempt's or a retained job's, and then
    through `build_status.parse`, which refuses one naming another record.
    The row's outcome is the classification beside it (`read_classification`):
    a built archive whose bound upload came from an earlier attempt's
    retained producer job is `compatible-reuse`, since the binding already
    proved the same plan (so the same producer, target, and profile). With
    no artifact or no classification, a cancelled or failed owner job is an
    `infrastructure` interruption and anything else is `unavailable`; a
    wrong binding, a refused status, an invalid or foreign classification,
    or one that disagrees with its status is `unavailable` with the reason
    in `detail`. Nothing is `built` without the archive identity a
    classification states.
    """
    import artifact_binding
    import build_status
    import runner_loss

    by_id = {job["id"]: job for job in jobs}
    rows = []
    for build in plan["builds"]:
        owners = [job for job in jobs if runner_loss.parse_build_job_name(job["name"]) in (build["artifact"], build["producer"])]
        owner = owners[0] if len(owners) == 1 else None
        name = f"build-status-{build['package']}-{build['producer']}-{build['key']}"
        directory = artifacts / name
        stage = result = detail = None
        source_attempt = owner["run_attempt"] if owner else None
        # The outcome comes from a valid classification; without one, from
        # the owner job when nothing was published to read (`silent`), and
        # otherwise it is `unavailable`, `detail` saying why.
        classification = None
        silent = False
        if not directory.is_dir():
            detail = f"no {name} was published"
            silent = True
        else:
            problems = artifact_binding.verify_artifact(
                directory, run_id=run_id, attempt=attempt, admitted_head=admitted_head, plan_sha256=plan_sha256,
                jobs=by_id,
            )
            status = directory / "build-status.json"
            if problems:
                detail = f"{name}/binding.json: " + "; ".join(problems)
            elif not status.is_file():
                detail = f"{name} holds no build-status.json"
            else:
                cell = build_status.Cell(
                    package=build["package"], key=build["key"], producer=build["producer"], artifact=build["artifact"]
                )
                try:
                    build_status.check(status, cell)
                    document = schema.loads_strict(status.read_text(encoding="utf-8"))
                    stage, result = document["stage"], document["result"]
                    binding = artifact_binding.read_binding(
                        (directory / artifact_binding.BINDING_MEMBER).read_text(encoding="utf-8"), name
                    )
                    source_attempt = binding["source_attempt"]
                except build_status.StatusError as error:
                    detail = str(error)
                else:
                    member = directory / CLASSIFICATION_MEMBER
                    if not member.is_file():
                        detail = f"{name} holds no {CLASSIFICATION_MEMBER}"
                        silent = True
                    else:
                        classification, detail = read_classification(member, build)
                        if classification is not None and (classification["outcome"] == "built") != (result == "success"):
                            detail = (f"{name}/{CLASSIFICATION_MEMBER}: /outcome: is {classification['outcome']}, "
                                      f"but its status reports {result}")
                            classification = None
        completed: list[str] = []
        archive = None
        if classification is not None:
            outcome = classification["outcome"]
            if outcome == "built" and source_attempt < attempt:
                outcome = "compatible-reuse"
            completed, archive, diagnostic = (
                classification["completed_stages"], classification["archive"], classification["diagnostic"]
            )
        elif silent:
            outcome, diagnostic = _unclassified(owner)
        else:
            outcome, diagnostic = "unavailable", None
        rows.append({
            "package": build["package"],
            "key": build["key"],
            "artifact": build["artifact"],
            "producer": build["producer"],
            "target": build["identity"]["target"],
            "profile": build["identity"]["profile"],
            "stage": stage,
            "result": result,
            "job_conclusion": owner["conclusion"] if owner else None,
            "job_url": owner["html_url"] if owner else None,
            "source_attempt": source_attempt,
            "detail": detail,
            "affected_cells": sorted(
                ({"package": build["package"], "environment": consumer["environment"], "gate": consumer["gate"]}
                 for consumer in build["consumers"]),
                key=lambda key: (key["package"], key["environment"], key["gate"]),
            ),
            "job_id": owner["id"] if owner else None,
            "outcome": outcome,
            "completed_stages": completed,
            "archive": archive,
            "diagnostic": diagnostic,
        })
    return sorted(rows, key=lambda row: (row["package"], row["producer"], row["key"]))


def _build_failed(row: dict[str, Any]) -> bool:
    if row["result"] is not None:
        return row["result"] != "success"
    return row["job_conclusion"] in ("failure", "cancelled")


def _producer_job(cell: dict[str, Any], jobs: list[dict[str, Any]]) -> dict[str, Any] | None:
    """The one listed job `runner_loss.parse_job_name` attributes to `cell`."""
    import runner_loss

    wanted = {
        "package": cell["package"],
        "job": cell["gate"],
        "environment": cell["environment"],
    }
    matches = [job for job in jobs if runner_loss.parse_job_name(job["name"]) == wanted]
    return matches[0] if len(matches) == 1 else None


def _failure_class(
    cell: dict[str, Any], build: dict[str, Any] | None, job: dict[str, Any] | None, failed_tests: list[str]
) -> str:
    """Why an executed cell did not prove itself."""
    import runner_loss

    if build is not None and _build_failed(build):
        return "build-failure" if build["producer"] == cell["environment"] else "shared-producer-failure"
    if failed_tests:
        return "test-failure"
    if job is None or not started(job) or job["conclusion"] in (None, "skipped", "cancelled"):
        return "not-executed"
    if job["conclusion"] == "success":
        return "incomplete-publication"
    stage = runner_loss.failure_stage(runner_loss.failed_step(job))
    return STAGE_FAILURE_CLASSES.get(stage, "not-executed")


def _reference_rows(blocking: dict[str, Any]) -> list[dict[str, Any]]:
    return [
        {"kind": blocking["kind"], "identifier": reference["identifier"], "source": reference["source"],
         "reason": blocking["reason"]}
        for reference in blocking["references"]
    ]


def cell_rows(
    plan: dict[str, Any],
    scope_attempt: int,
    jobs: list[dict[str, Any]],
    slices: dict[str, dict[str, Any]],
    builds: list[dict[str, Any]],
) -> list[dict[str, Any]]:
    """Every plan cell and every inherited cell, as this attempt observed it."""
    by_build = {(row["package"], row["key"]): row for row in builds}
    rows = []
    for cell in plan["cells"]:
        key = _cell_key(cell)
        row: dict[str, Any] = {
            "package": cell["package"], "environment": cell["environment"], "gate": cell["gate"],
            "narrowed": "test_filter" in cell,
            "provenance": {"execute": "executed", "reuse": "reused"}.get(cell["execution"]),
            "failure_class": None, "failed_tests": None, "source_attempt": scope_attempt,
            "evidence": [], "job_url": None, "detail": None,
        }
        blocking = cell.get("blocking_evidence")
        if blocking is not None:
            row["evidence"] = _reference_rows(blocking)
        elif cell["state"] == "known-failure":
            locator = cell["evidence"]["evidence"]
            row["evidence"] = [{"kind": "failure", "identifier": locator["observation"], "source": locator["ref"],
                                "reason": cell["failure_reason"]}]
        if cell["execution"] == "reuse":
            row["evidence"] = [{"kind": "reuse", "origin": cell["origin"], "locator": cell["evidence"].get("evidence")}]
        if cell["state"] == "known-failure":
            rows.append({**row, "disposition": "failed", "detail": cell["failure_reason"]})
            continue
        if cell["state"] == "accepted-gap":
            gap = cell["gap"] if isinstance(cell["gap"], dict) else {}
            rows.append({**row, "disposition": "accepted-gap", "detail": gap.get("reason") or None})
            continue
        # Nothing ran for a reused cell in this attempt, so its area's slice
        # cannot observe it: the plan's cited evidence is the observation, and
        # protected certification checks that evidence is durable.
        if cell["execution"] == "reuse":
            rows.append({**row, "disposition": "proven"})
            continue
        area = slices[cell["area"]]
        job = _producer_job(cell, jobs) if cell["execution"] == "execute" else None
        row["job_url"] = job["html_url"] if job else None
        if area["proof"] is None:
            rows.append({**row, "disposition": "unavailable", "failure_class": area["failure_class"],
                         "source_attempt": area["source_attempt"], "detail": area["detail"]})
            continue
        row["source_attempt"] = area["source_attempt"]
        if key not in area["proof"]:
            rows.append({**row, "disposition": "unavailable", "failure_class": "incomplete-publication",
                         "detail": "the area's coverage proof omits this cell"})
            continue
        disposition = PROOF_DISPOSITIONS.get(area["proof"][key], "unproved")
        if disposition == "proven" and area["global_findings"]:
            disposition = "unproved"
            row["detail"] = "the slice's global findings vouch for no cell: " + ", ".join(area["global_findings"])
        if disposition != "failed" and blocking is not None and blocking["kind"] == "conflict":
            disposition = "conflict"
            row["detail"] = blocking["reason"]
        if disposition in ("failed", "unproved") and cell["execution"] == "execute":
            tests = area["failed_tests"].get(key, [])
            build = by_build.get((cell["package"], cell.get("build"))) if cell.get("build") else None
            row["failure_class"] = _failure_class(cell, build, job, tests)
            if row["failure_class"] == "test-failure" and tests:
                row["failed_tests"] = tests
        rows.append({**row, "disposition": disposition})
    for anchor in plan["coverage_anchors"]:
        for inherited in anchor["inherited_cells"]:
            rows.append({
                "package": inherited["package"], "environment": anchor["environment"], "gate": inherited["gate"],
                "narrowed": False, "disposition": "proven", "provenance": "inherited", "failure_class": None,
                "failed_tests": None, "source_attempt": None, "job_url": None, "detail": None,
                "evidence": [{"kind": "anchor", "anchor": anchor["anchor"], "source_kind": anchor["source"]["kind"],
                              "source_run_id": anchor["source"]["run_id"]}],
            })
    return sorted(rows, key=lambda row: (row["package"], row["environment"], row["gate"]))


#: An environment's observed coverage: its worst cell, in this order.
_COVERAGE_ORDER = ("failed", "conflict", "unavailable", "unproved")


def environment_rows(plan: dict[str, Any], cells: list[dict[str, Any]]) -> list[dict[str, Any]]:
    """Each anchored environment's anchor, why it was chosen, and its coverage.

    `coverage` is the worst cell disposition; with none of those it is
    `proven`, or `accepted-gap` when every cell is one. An environment that
    requires no cell is `proven`: its anchor covers it.
    """
    rows = []
    for anchor in plan["coverage_anchors"]:
        mine = [cell["disposition"] for cell in cells if cell["environment"] == anchor["environment"]]
        coverage = next((state for state in _COVERAGE_ORDER if state in mine), None)
        if coverage is None:
            coverage = "accepted-gap" if mine and set(mine) == {"accepted-gap"} else "proven"
        rows.append({
            "environment": anchor["environment"],
            "mode": anchor["mode"],
            "anchor": anchor["anchor"],
            "reason": anchor["reason"],
            "source": {"kind": anchor["source"]["kind"], "run_id": anchor["source"]["run_id"],
                       "head": anchor["source"]["head"]},
            "coverage": coverage,
            "counts": {state: mine.count(state) for state in DISPOSITIONS},
        })
    return sorted(rows, key=lambda row: row["environment"])


def first_os_start(jobs: list[dict[str, Any]]) -> dict[str, Any] | None:
    """The earliest started native Windows producer or WSL2 execution job.

    A cell job is attributed by `runner_loss.parse_job_name`; the Windows
    build owner `build (windows-latest)` counts as a native Windows producer.
    The Linux owner that builds WSL2's archive (`build (ubuntu-latest)`) runs
    on Linux and never counts.
    """
    import runner_loss

    candidates = []
    for job in jobs:
        cell = runner_loss.parse_job_name(job["name"])
        environment = cell["environment"] if cell else None
        if environment is None and runner_loss.parse_build_job_name(job["name"]) == WINDOWS:
            environment = WINDOWS
        if environment in (WINDOWS, WSL2) and started(job):
            candidates.append((job["started_at"], job["id"], environment, job))
    if not candidates:
        return None
    at, _, environment, job = min(candidates)
    return {"at": at, "environment": environment, "job_url": job["html_url"]}


def latency(admission: dict[str, Any], run: dict[str, Any], jobs: list[dict[str, Any]]) -> dict[str, Any]:
    """Observed request-to-start timing; no target is applied to it."""
    first = first_os_start(jobs)
    elapsed = None
    if first is not None and admission["mode"] == "push":
        elapsed = int((_parse_instant(first["at"]) - _parse_instant(run["created_at"])).total_seconds())
    return {
        "request_observed_at": run["created_at"],
        "admitted_at": admission["admitted_at"],
        "first_os_start_at": first["at"] if first else None,
        "first_os_start_environment": first["environment"] if first else None,
        "first_os_start_job_url": first["job_url"] if first else None,
        "push_to_first_start_seconds": elapsed,
    }


def build_record(
    admission: dict[str, Any],
    run: dict[str, Any],
    jobs: list[dict[str, Any]],
    artifacts: Path,
    plan: tuple[dict[str, Any], str, int] | None,
) -> dict[str, Any]:
    """The `ci_post_merge_record` of one attempt from already-validated inputs.

    `plan` is `(document, exact-byte SHA-256, scope attempt)`, or `None`
    when no plan reached the record; cells, builds, and environments are
    then empty and `plan_unavailable_reason` says why.
    """
    record: dict[str, Any] = {
        "kind": RECORD_KIND,
        "schema_version": RECORD_SCHEMA_VERSION,
        "admission": {
            "repository": admission["repository"], "run_id": admission["run_id"],
            "source_attempt": admission["attempt"], "event": admission["event"], "mode": admission["mode"],
            "triggering_head": admission["triggering_head"], "admitted_head": admission["admitted_head"],
            "admitted_at": admission["admitted_at"],
        },
        "github": {
            "run_id": run["id"], "attempt": run["run_attempt"], "status": run["status"],
            "conclusion": run["conclusion"], "created_at": run["created_at"],
            "run_started_at": run["run_started_at"], "html_url": run["html_url"],
        },
        "plan_sha256": None, "scope_attempt": None, "plan_unavailable_reason": None,
        "environments": [], "cells": [], "builds": [],
        "latency": latency(admission, run, jobs),
    }
    if plan is None:
        record["plan_unavailable_reason"] = plan_unavailable_reason(jobs)
    else:
        _observe_plan(record, admission, run, jobs, artifacts, plan)
    problems = record_problems(record)
    if problems:
        raise _located("the record to write", problems)
    return record


def _observe_plan(
    record: dict[str, Any],
    admission: dict[str, Any],
    run: dict[str, Any],
    jobs: list[dict[str, Any]],
    artifacts: Path,
    plan: tuple[dict[str, Any], str, int],
) -> None:
    document, digest, scope_attempt = plan
    identity = {
        "run_id": run["id"], "attempt": run["run_attempt"], "admitted_head": admission["admitted_head"],
        "plan_sha256": digest,
    }
    builds = build_rows(document, jobs, artifacts, **identity)
    areas = sorted({cell["area"] for cell in document["cells"]})
    slices = {area: read_area_slice(area, jobs, artifacts, **identity) for area in areas}
    cells = cell_rows(document, scope_attempt, jobs, slices, builds)
    record.update(
        plan_sha256=digest, scope_attempt=scope_attempt, builds=builds, cells=cells,
        environments=environment_rows(document, cells),
    )


def write_record(
    *,
    admission_path: Path,
    run_path: Path,
    jobs_path: Path,
    artifacts: Path,
    plan_path: Path | None,
    scope_attempt: int | None,
) -> dict[str, Any]:
    """Read and bind every input, then build the record.

    ## Errors

    Raises `NoAdmission` when `admission_path` does not exist and
    `RecordError` (or `AdmissionError`) for any invalid input; nothing may
    be written then.
    """
    if not admission_path.is_file():
        raise NoAdmission(f"no-admission: {admission_path} does not exist, so this attempt has no admission-backed record")
    if (plan_path is None) != (scope_attempt is None):
        raise _located("--plan/--scope-attempt", ["(arguments): are given together or not at all"])
    admission = read_admission(_read_text(admission_path), str(admission_path))
    run = read_run(_read_strict(run_path)[1], str(run_path))
    jobs = read_attempt_jobs(_read_strict(jobs_path)[1], run["run_attempt"], str(jobs_path))
    bind_record_inputs(admission, run, jobs, run_source=str(run_path), jobs_source=str(jobs_path))
    plan = None
    if plan_path is not None and scope_attempt is not None:
        document, digest = read_record_plan(plan_path, scope_attempt, admission, jobs, str(jobs_path))
        plan = (document, digest, scope_attempt)
    return build_record(admission, run, jobs, artifacts, plan)


# --- the record's own reader -------------------------------------------------

def _member_of(allowed: tuple[Any, ...]) -> Any:
    return lambda value: value in allowed


def _list_of(fields: dict[str, tuple[Any, str]]) -> Any:
    return lambda value: isinstance(value, list) and all(not _shape_problems(item, fields, "") for item in value)


_SHA256 = re.compile(r"[0-9a-f]{64}")
_head = (lambda value: isinstance(value, str) and _SHA.fullmatch(value) is not None, "a full Git object ID")
_positive_field = (_positive, "a positive integer")
_nullable_positive = (_nullable(_positive), "a positive integer or null")
_text_field = (_string, "a non-empty string")
_nullable_text = (_nullable(_string), "a non-empty string or null")
_instant_field = (_instant, "a UTC RFC 3339 time ending in Z")
_nullable_instant = (_nullable(_instant), "a UTC RFC 3339 time or null")
_KEY_FIELDS = {"package": _text_field, "environment": _text_field, "gate": _text_field}

_RECORD_ADMISSION = {
    "repository": _VALIDATORS["repository"], "run_id": _positive_field, "source_attempt": _positive_field,
    "event": _VALIDATORS["event"], "mode": _VALIDATORS["mode"], "triggering_head": _head, "admitted_head": _head,
    "admitted_at": _instant_field,
}
_RECORD_GITHUB = {
    "run_id": _positive_field, "attempt": _positive_field, "status": _text_field, "conclusion": _nullable_text,
    "created_at": _instant_field, "run_started_at": _instant_field, "html_url": _text_field,
}
_RECORD_ENVIRONMENT = {
    "environment": _text_field, "mode": (_member_of(schema.ANCHOR_MODES), f"one of {schema.ANCHOR_MODES}"),
    "anchor": (_nullable(_head[0]), "a full Git object ID or null"),
    "reason": (_member_of(schema.ANCHOR_REASONS), "an anchor reason"),
    "source": (lambda value: not _shape_problems(value, {
        "kind": (_member_of(schema.ANCHOR_SOURCE_KINDS), ""), "run_id": _nullable_positive,
        "head": (_nullable(_head[0]), "")}, ""), "an anchor source {kind, run_id, head}"),
    "coverage": (_member_of(DISPOSITIONS), f"one of {DISPOSITIONS}"),
    "counts": (lambda value: isinstance(value, dict) and set(value) == set(DISPOSITIONS)
               and all(type(count) is int and count >= 0 for count in value.values()),
               "a count per disposition"),
}
_EVIDENCE_SHAPES = {
    "failure": {"kind": _text_field, "identifier": _text_field, "source": _text_field, "reason": _text_field},
    "conflict": {"kind": _text_field, "identifier": _text_field, "source": _text_field, "reason": _text_field},
    "reuse": {"kind": _text_field, "origin": _text_field, "locator": (lambda value: True, "a locator or null")},
    "anchor": {"kind": _text_field, "anchor": (_nullable(_head[0]), ""), "source_kind": _text_field,
               "source_run_id": _nullable_positive},
}


def _evidence(value: Any) -> bool:
    return isinstance(value, list) and all(
        isinstance(item, dict) and item.get("kind") in _EVIDENCE_SHAPES
        and not _shape_problems(item, _EVIDENCE_SHAPES[item["kind"]], "")
        for item in value
    )


_RECORD_CELL = {
    **_KEY_FIELDS,
    "narrowed": (lambda value: isinstance(value, bool), "a boolean"),
    "disposition": (_member_of(DISPOSITIONS), f"one of {DISPOSITIONS}"),
    "provenance": (_member_of((*PROVENANCES, None)), f"one of {PROVENANCES} or null"),
    "failure_class": (_member_of((*FAILURE_CLASSES, None)), f"one of {FAILURE_CLASSES} or null"),
    "failed_tests": (_nullable(lambda value: _strings(value) and value != []), "a non-empty list of tests or null"),
    "source_attempt": _nullable_positive,
    "evidence": (_evidence, "a list of evidence references"),
    "job_url": _nullable_text,
    "detail": _nullable_text,
}
_RECORD_BUILD = {
    "package": _text_field, "key": _text_field, "artifact": _text_field, "producer": _text_field,
    "target": _text_field, "profile": _text_field, "stage": _nullable_text,
    "result": (_member_of((*BUILD_RESULTS, None)), f"one of {BUILD_RESULTS} or null"),
    "job_conclusion": _nullable_text, "job_url": _nullable_text, "source_attempt": _nullable_positive,
    "detail": _nullable_text, "affected_cells": (_list_of(_KEY_FIELDS), "a list of cell keys"),
}
#: A version-2 build row: every version-1 field, then `BUILD_V2_FIELDS`.
_RECORD_BUILD_V2 = {
    **_RECORD_BUILD,
    "job_id": _nullable_positive,
    "outcome": (_member_of(BUILD_OUTCOMES), f"one of {BUILD_OUTCOMES}"),
    "completed_stages": (_ordered_stages, "the stages completed, each once, in order"),
    "archive": (lambda value: value is None or not _shape_problems(value, _ARCHIVE_IDENTITY, ""),
                "an archive identity {realized_digest, archive_blake3} or null"),
    "diagnostic": (lambda value: value is None or not _shape_problems(value, _DIAGNOSTIC, ""),
                   "a build diagnostic {failure_class, compiler_code, text} or null"),
}
_RECORD_LATENCY = {
    "request_observed_at": _instant_field, "admitted_at": _instant_field,
    "first_os_start_at": _nullable_instant,
    "first_os_start_environment": (_member_of((WINDOWS, WSL2, None)), f"{WINDOWS}, {WSL2}, or null"),
    "first_os_start_job_url": _nullable_text,
    "push_to_first_start_seconds": (_nullable(lambda value: type(value) is int), "an integer or null"),
}


def record_problems(document: Any) -> list[str]:
    """Every located problem of a record; empty when valid.

    `kind` and `schema_version` are judged before any other field. The plan
    fields are all present or all `null`, with a reason exactly when null.
    """
    if not isinstance(document, dict):
        return [f"(document): must be a {RECORD_KIND} object"]
    if document.get("kind") != RECORD_KIND:
        return [f"/kind: is {json.dumps(document.get('kind'))}, expected {RECORD_KIND!r}"]
    version = document.get("schema_version")
    if not any(schema.is_version(version, readable) for readable in READABLE_RECORD_VERSIONS):
        return [
            f"/schema_version: incompatible {RECORD_KIND} version "
            f"{json.dumps(version)}; this reader reads {' and '.join(map(str, READABLE_RECORD_VERSIONS))}"
        ]
    fields: dict[str, tuple[Any, str]] = {
        "kind": (lambda value: True, ""),
        "schema_version": (lambda value: True, ""),
        "admission": (lambda value: isinstance(value, dict), "an object"),
        "github": (lambda value: isinstance(value, dict), "an object"),
        "plan_sha256": (_nullable(lambda value: isinstance(value, str) and _SHA256.fullmatch(value) is not None),
                        "a SHA-256 digest or null"),
        "scope_attempt": _nullable_positive,
        "plan_unavailable_reason": (_member_of((*PLAN_UNAVAILABLE_REASONS, None)),
                                    f"one of {PLAN_UNAVAILABLE_REASONS} or null"),
        "environments": (lambda value: isinstance(value, list), "a list"),
        "cells": (lambda value: isinstance(value, list), "a list"),
        "builds": (lambda value: isinstance(value, list), "a list"),
        "latency": (lambda value: isinstance(value, dict), "an object"),
    }
    problems = _shape_problems(document, fields, "")
    if problems:
        return problems
    problems += _shape_problems(document["admission"], _RECORD_ADMISSION, "/admission")
    problems += _shape_problems(document["github"], _RECORD_GITHUB, "/github")
    problems += _shape_problems(document["latency"], _RECORD_LATENCY, "/latency")
    build_shape = _RECORD_BUILD_V2 if version == 2 else _RECORD_BUILD
    for name, shape in (("environments", _RECORD_ENVIRONMENT), ("cells", _RECORD_CELL), ("builds", build_shape)):
        for index, entry in enumerate(document[name]):
            problems += _shape_problems(entry, shape, f"/{name}/{index}")
    builds = [build for build in document["builds"] if isinstance(build, dict)]
    identities = [(build.get("package"), build.get("producer"), build.get("key")) for build in builds]
    if len(identities) != len(set(map(json.dumps, identities))):
        problems.append("/builds: repeats a planned build")
    if version == 2 and not problems:
        for index, build in enumerate(document["builds"]):
            at = f"/builds/{index}"
            problems += outcome_problems(
                build["outcome"], None, build["completed_stages"], build["archive"], build["diagnostic"], at
            )
            if build["outcome"] == "built" and build["result"] != "success":
                problems.append(f"{at}/outcome: is built only over a successful status")
    planned = [document[name] is not None for name in ("plan_sha256", "scope_attempt")]
    if planned[0] != planned[1]:
        problems.append("/scope_attempt: is given exactly when /plan_sha256 is")
    if planned[0] == (document["plan_unavailable_reason"] is not None):
        problems.append("/plan_unavailable_reason: is given exactly when no plan is recorded")
    keys = [json.dumps([cell.get(name) for name in _KEY_FIELDS]) for cell in document["cells"] if isinstance(cell, dict)]
    if len(keys) != len(set(keys)):
        problems.append("/cells: names a cell more than once")
    return problems


def read_record(text: str, source: str) -> dict[str, Any]:
    """The record in `text`, strictly loaded; `source` names it in errors.

    ## Errors

    Raises `RecordError` for invalid or non-strict JSON or any problem.
    """
    try:
        document = schema.loads_strict(text)
    except ValueError as error:
        raise _located(source, [f"(document): {error}"]) from None
    problems = record_problems(document)
    if problems:
        raise _located(source, problems)
    return document


# --- the request state --------------------------------------------------------

REQUEST_STATES = ("in-progress", "succeeded", "failed", "canceled", "superseded", "other")


def classify_request(
    run: dict[str, Any],
    jobs: list[dict[str, Any]],
    replacement: dict[str, Any] | None = None,
) -> dict[str, Any]:
    """The observed state of a request from its run facts and its attempt's jobs.

    `replacement`, when supplied, is `{admission, run, includes_head}`: a
    later run's validated admission, that run's facts, and whether its
    admitted head is known to contain this request's head (the caller's
    ancestry check; equal heads need none). A canceled request is
    `superseded` only when no job started and those facts establish the
    replacement; otherwise it is `canceled` with cause `unknown`, because a
    request canceled before it started can equally be a manual cancellation.

    ## Returns

    `{state, cause, replaced_by}`; `cause` is `replaced`, `unknown`, the
    unrecognized conclusion of an `other` state, or `null`.
    """
    state = {"state": None, "cause": None, "replaced_by": None}
    if run["status"] != "completed":
        return {**state, "state": "in-progress"}
    conclusion = run["conclusion"]
    if conclusion == "success":
        return {**state, "state": "succeeded"}
    if conclusion in ("failure", "timed_out", "startup_failure"):
        return {**state, "state": "failed", "cause": conclusion}
    if conclusion != "cancelled":
        return {**state, "state": "other", "cause": conclusion}
    if replacement is not None and not any(started(job) for job in jobs):
        later, facts = replacement["admission"], replacement["run"]
        if (
            later["run_id"] != run["id"]
            and later["repository"] == run["repository"]["full_name"]
            and facts["id"] == later["run_id"]
            and _parse_instant(facts["created_at"]) >= _parse_instant(run["created_at"])
            and (later["admitted_head"] == run["head_sha"] or replacement.get("includes_head") is True)
        ):
            return {**state, "state": "superseded", "cause": "replaced", "replaced_by": later["run_id"]}
    return {**state, "state": "canceled", "cause": "unknown"}


def read_replacement(admission_path: Path, run_path: Path, includes_head: bool) -> dict[str, Any]:
    """A later run's admission bound to that run's facts, for `classify_request`.

    ## Errors

    Raises `RecordError` or `AdmissionError` when either does not validate.
    """
    admission = read_admission(_read_text(admission_path), str(admission_path))
    run = read_run(_read_strict(run_path)[1], str(run_path), request=True)
    bind_admission(admission, run, str(run_path))
    return {"admission": admission, "run": run, "includes_head": includes_head}


def _write(path: Path, document: dict[str, Any]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_name(path.name + ".tmp")
    temporary.write_text(schema.canonical(document) + "\n", encoding="utf-8")
    os.replace(temporary, path)


def _read_text(path: Path) -> str:
    try:
        return path.read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError) as error:
        raise AdmissionError(str(path), [f"(document): cannot be read: {error}"]) from None


def _record_command(args: argparse.Namespace) -> int:
    if args.action == "read":
        document = read_record(_read_text(args.record_path), str(args.record_path))
        print(schema.canonical(document))
        return 0
    try:
        document = write_record(
            admission_path=args.admission, run_path=args.run, jobs_path=args.jobs, artifacts=args.artifacts,
            plan_path=args.plan, scope_attempt=args.scope_attempt,
        )
    except NoAdmission as error:
        print(f"post_merge_report: {error}", file=sys.stderr)
        return EXIT_NO_ADMISSION
    _write(args.out, document)
    return 0


def _request_command(args: argparse.Namespace) -> int:
    replacement = None
    if (args.replacement_admission is None) != (args.replacement_run is None):
        raise RecordError("--replacement-admission/--replacement-run", ["(arguments): are given together or not at all"])
    if args.replacement_admission is not None:
        replacement = read_replacement(args.replacement_admission, args.replacement_run, args.replacement_includes_head)
    run = read_run(_read_strict(args.run)[1], str(args.run), request=True)
    jobs = read_attempt_jobs(_read_strict(args.jobs)[1], run["run_attempt"], str(args.jobs))
    print(schema.canonical(classify_request(run, jobs, replacement)))
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    records = parser.add_subparsers(dest="record", required=True)
    admission = records.add_parser("admission", help="the ci_admission contract")
    actions = admission.add_subparsers(dest="action", required=True)

    write = actions.add_parser("write", help="write admission.json")
    write.add_argument("--repository", required=True)
    write.add_argument("--repository-id", required=True, type=int)
    write.add_argument("--run-id", required=True, type=int)
    write.add_argument("--attempt", required=True, type=int)
    write.add_argument("--event", required=True)
    write.add_argument("--mode", required=True)
    write.add_argument("--triggering-head", required=True)
    write.add_argument("--admitted-head", required=True)
    write.add_argument("--out", required=True, type=Path)

    head = actions.add_parser("head", help="print the admitted head bound to a run attempt")
    head.add_argument("--admission", required=True, type=Path)
    head.add_argument("--run", required=True, type=Path, help="GitHub's /actions/runs/{id}/attempts/{n} JSON")

    recheck = actions.add_parser(
        "recheck",
        help="print the admitted head only while it is still main's tip (exit 3 when stale)",
    )
    recheck.add_argument("--admission", required=True, type=Path)
    recheck.add_argument("--run", required=True, type=Path, help="GitHub's /actions/runs/{id}/attempts/{n} JSON")
    recheck.add_argument("--main-tip", required=True, help="main's current tip, read just before this call")

    record = records.add_parser("record", help="the ci_post_merge_record contract")
    record_actions = record.add_subparsers(dest="action", required=True)
    record_write = record_actions.add_parser("write", help="write post-merge-record.json (exit 4 without an admission)")
    record_write.add_argument("--admission", required=True, type=Path)
    record_write.add_argument("--run", required=True, type=Path, help="GitHub's /actions/runs/{id}/attempts/{n} JSON")
    record_write.add_argument("--jobs", required=True, type=Path, help="that attempt's jobs, as `gh api --paginate --slurp` pages")
    record_write.add_argument("--plan", type=Path, help="the downloaded resolved-plan.json; omit when none was published")
    record_write.add_argument("--scope-attempt", type=int, help="the attempt of `ci-resolved-plan-<k>`; given with --plan")
    record_write.add_argument("--artifacts", required=True, type=Path, help="downloaded ci-results-* and build-status-* directories")
    record_write.add_argument("--out", required=True, type=Path)
    record_read = record_actions.add_parser("read", help="validate a record and print it canonically")
    record_read.add_argument("--record", dest="record_path", required=True, type=Path)

    request = records.add_parser("request", help="classify an observed request")
    request_actions = request.add_subparsers(dest="action", required=True)
    classify = request_actions.add_parser("classify", help="print {state, cause, replaced_by} for a run attempt")
    classify.add_argument("--run", required=True, type=Path, help="GitHub's /actions/runs/{id}/attempts/{n} JSON")
    classify.add_argument("--jobs", required=True, type=Path, help="that attempt's jobs, as `gh api --paginate --slurp` pages")
    classify.add_argument("--replacement-admission", type=Path, help="a later run's admission.json")
    classify.add_argument("--replacement-run", type=Path, help="that later run's attempt JSON")
    classify.add_argument(
        "--replacement-includes-head", action="store_true",
        help="the later admitted head is verified to contain this run's head",
    )

    args = parser.parse_args(argv)
    try:
        if args.record == "record":
            return _record_command(args)
        if args.record == "request":
            return _request_command(args)
        if args.action == "write":
            document = build_admission(
                repository=args.repository,
                repository_id=args.repository_id,
                run_id=args.run_id,
                attempt=args.attempt,
                event=args.event,
                mode=args.mode,
                triggering_head=args.triggering_head,
                admitted_head=args.admitted_head,
            )
            _write(args.out, document)
        else:
            document = read_admission(_read_text(args.admission), str(args.admission))
            try:
                run = schema.loads_strict(_read_text(args.run))
            except ValueError as error:
                raise AdmissionError(str(args.run), [f"(document): {error}"]) from None
            admitted = bind_admission(document, run, str(args.run))
            if args.action == "recheck":
                admitted = require_current(admitted, args.main_tip)
            print(admitted)
    except AdmissionError as error:
        print(f"post_merge_report: {error}", file=sys.stderr)
        return 1
    except StaleAdmission as error:
        print(error, file=sys.stderr)
        return 3
    return 0


if __name__ == "__main__":
    sys.exit(main())
