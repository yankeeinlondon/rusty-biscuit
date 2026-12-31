#!/usr/bin/env python3
"""The `binding.json` beside an attempt-bound artifact: writer and verifier.

A scoped `main` request (a push or a manual re-check) can be rerun, and a
rerun attempt sees every artifact the run ever uploaded under one name space.
A status or result artifact written by attempt 1 therefore looks exactly like
the one attempt 2 should have written. The binding (`ci_artifact_binding`
version 1) says which run, attempt, admitted head, and plan the artifact's
members belong to, which job uploaded them, and the SHA-256 of each member,
so a reader can tell a retained job's output from a stale one.

`write` hashes the named members of an artifact directory and writes the
binding beside them. `verify` checks downloaded artifact directories against
this request and GitHub's exact-attempt job listing
(`GET /repos/{owner}/{repo}/actions/runs/{run}/attempts/{attempt}/jobs`): an
artifact is accepted only when its binding names a job of that listing whose
`run_attempt` is the binding's `source_attempt`. A rerun job's older upload
therefore never fills the current attempt's missing one. The single
exception is a binding naming no job (`producer_job_id: null`), which is
accepted only when it was uploaded by the attempt being verified.

The Rust reader (`evidence_client::run_records::ArtifactBinding`) applies
the same document rules: `kind`, then `schema_version` (a different version
is refused before any field is read), unknown fields refused, `area` and
`producer_job_id` present and possibly `null`, every other field present and
never `null`, and duplicate keys or trailing content refused by
`schema.loads_strict`. Both read
`evidence-client/tests/fixtures/run-records/binding-v1.json`.

## Examples

```bash
python3 scripts/ci/artifact_binding.py write --dir "$RUNNER_TEMP/status" \\
    --artifact status-sniff-L1-ubuntu-latest --run-id 900 --attempt 2 \\
    --admitted-head <sha> --plan ci-artifacts/ci-resolved-plan/resolved-plan.json \\
    --producer-job-id "$JOB_CHECK_RUN_ID" --member status.json
python3 scripts/ci/artifact_binding.py verify --run-id 900 --attempt 2 \\
    --admitted-head <sha> --plan ci-artifacts/ci-resolved-plan/resolved-plan.json \\
    --jobs jobs.json --remove ci-artifacts/status-*
```
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import sys
from pathlib import Path
from typing import Any

import schema

BINDING_KIND = "ci_artifact_binding"
BINDING_SCHEMA_VERSION = 1
BINDING_MEMBER = "binding.json"
#: `contracts::CONTROL_DOCUMENT_LIMIT`, the Rust reader's size bound.
BINDING_SIZE_LIMIT = 1024 * 1024
BINDING_FIELDS = (
    "kind",
    "schema_version",
    "run_id",
    "source_attempt",
    "admitted_head",
    "plan_sha256",
    "artifact",
    "area",
    "producer_job_id",
    "members",
)
#: The fields that are present and may be `null`; every other is never `null`.
NULLABLE_FIELDS = ("area", "producer_job_id")

_SHA = re.compile(r"[0-9a-f]{40}")
_SHA256 = re.compile(r"[0-9a-f]{64}")
_U64_MAX = 2**64 - 1


class BindingError(ValueError):
    """A binding, job listing, or input that cannot be used, with every problem."""

    def __init__(self, source: str, problems: list[str]) -> None:
        super().__init__(f"{source}: " + "; ".join(problems))
        self.source = source
        self.problems = problems


def _positive(value: Any) -> bool:
    return type(value) is int and 0 < value <= _U64_MAX


def _text(value: Any) -> bool:
    return isinstance(value, str) and value != ""


def _members_problems(value: Any) -> list[str]:
    if not isinstance(value, dict):
        return [f"/members: must be an object of member digests, not {json.dumps(value)}"]
    if not value:
        return ["/members: must name at least one member"]
    problems = []
    for name in sorted(value):
        digest = value[name]
        if name in ("", BINDING_MEMBER):
            problems.append(f"/members/{name}: is not a member a binding can list")
        elif not (isinstance(digest, str) and _SHA256.fullmatch(digest)):
            problems.append(
                f"/members/{name}: must be a SHA-256 digest (64 lowercase hex digits), not {json.dumps(digest)}"
            )
    return problems


# (accepts, what a valid value is), per scalar body field.
_VALIDATORS: dict[str, tuple[Any, str]] = {
    "run_id": (_positive, "a positive integer"),
    "source_attempt": (_positive, "a positive integer"),
    "admitted_head": (lambda value: isinstance(value, str) and _SHA.fullmatch(value) is not None, "a full Git object ID"),
    "plan_sha256": (
        lambda value: isinstance(value, str) and _SHA256.fullmatch(value) is not None,
        "a SHA-256 digest (64 lowercase hex digits)",
    ),
    "artifact": (_text, "a non-empty string"),
    "area": (_text, "a non-empty string or null"),
    "producer_job_id": (_positive, "a positive integer or null"),
}


def binding_problems(document: Any) -> list[str]:
    """Every located problem of a binding document; empty when valid.

    A wrong `kind` or `schema_version` is the only problem reported, so a
    document from another generation never reads as a pile of field errors.
    """
    if not isinstance(document, dict):
        return [f"(document): must be a {BINDING_KIND} object"]
    if "kind" not in document:
        return ["/kind: is required"]
    if document["kind"] != BINDING_KIND:
        return [f"/kind: is {json.dumps(document['kind'])}, expected {BINDING_KIND!r}"]
    if "schema_version" not in document:
        return ["/schema_version: is required"]
    if not schema.is_version(document["schema_version"], BINDING_SCHEMA_VERSION):
        return [
            f"/schema_version: incompatible {BINDING_KIND} version "
            f"{json.dumps(document['schema_version'])}; this reader reads {BINDING_SCHEMA_VERSION}"
        ]
    problems = []
    for name, (accepts, what) in _VALIDATORS.items():
        if name not in document:
            hint = "; write null when there is no value" if name in NULLABLE_FIELDS else ""
            problems.append(f"/{name}: is required{hint}")
        elif document[name] is None:
            if name not in NULLABLE_FIELDS:
                problems.append(f"/{name}: is null")
        elif not accepts(document[name]):
            problems.append(f"/{name}: must be {what}, not {json.dumps(document[name])}")
    if "members" not in document:
        problems.append("/members: is required")
    elif document["members"] is None:
        problems.append("/members: is null")
    else:
        problems.extend(_members_problems(document["members"]))
    problems.extend(f"/{name}: is not a field of this document" for name in sorted(set(document) - set(BINDING_FIELDS)))
    return problems


def build_binding(
    *,
    run_id: int,
    source_attempt: int,
    admitted_head: str,
    plan_sha256: str,
    artifact: str,
    area: str | None,
    producer_job_id: int | None,
    members: dict[str, str],
) -> dict[str, Any]:
    """The binding of `artifact`'s `members` (name to SHA-256).

    ## Errors

    Raises `BindingError` when the result would not read back.
    """
    document = {
        "kind": BINDING_KIND,
        "schema_version": BINDING_SCHEMA_VERSION,
        "run_id": run_id,
        "source_attempt": source_attempt,
        "admitted_head": admitted_head,
        "plan_sha256": plan_sha256,
        "artifact": artifact,
        "area": area,
        "producer_job_id": producer_job_id,
        "members": dict(members),
    }
    problems = binding_problems(document)
    if problems:
        raise BindingError("the binding to write", problems)
    return document


def read_binding(text: str, source: str) -> dict[str, Any]:
    """The binding in `text`, strictly loaded; `source` names it in errors.

    ## Errors

    Raises `BindingError` for oversized, invalid, or non-strict JSON, a wrong
    kind or version, or any field problem.
    """
    if len(text.encode("utf-8")) > BINDING_SIZE_LIMIT:
        raise BindingError(source, [f"(document): is over the {BINDING_SIZE_LIMIT}-byte limit"])
    try:
        document = schema.loads_strict(text)
    except ValueError as error:
        raise BindingError(source, [f"(document): {error}"]) from None
    problems = binding_problems(document)
    if problems:
        raise BindingError(source, problems)
    return document


def file_sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def directory_members(directory: Path) -> list[str]:
    """Every file under `directory`, as the archive member names (`/`-joined)."""
    return sorted(
        path.relative_to(directory).as_posix()
        for path in directory.rglob("*")
        if path.is_file()
    )


def member_problems(binding: dict[str, Any], directory: Path) -> list[str]:
    """Whether `directory` holds exactly what `binding` lists.

    Each listed member must be present with its digest, and no JSON member
    besides `binding.json` may be unlisted; a non-JSON file may ride along.
    """
    present = set(directory_members(directory))
    problems = []
    for name, digest in sorted(binding["members"].items()):
        if name not in present:
            problems.append(f"{name} is listed but absent")
        elif file_sha256(directory / name) != digest:
            problems.append(f"{name} does not have its listed SHA-256")
    problems.extend(
        f"{name} is not listed by the binding"
        for name in sorted(present)
        if name.endswith(".json") and name != BINDING_MEMBER and name not in binding["members"]
    )
    return problems


def write_binding(
    directory: Path,
    *,
    members: list[str],
    run_id: int,
    source_attempt: int,
    admitted_head: str,
    plan_sha256: str,
    artifact: str,
    area: str | None,
    producer_job_id: int | None,
) -> Path:
    """Hash `members` of `directory` and write its `binding.json`.

    ## Errors

    Raises `BindingError` when a member is missing, the directory holds a
    JSON member the list leaves out, or the binding would not read back.
    Nothing is written then.
    """
    missing = [name for name in members if not (directory / name).is_file()]
    if missing:
        raise BindingError(str(directory), [f"{name} is not a file of the artifact" for name in missing])
    document = build_binding(
        run_id=run_id,
        source_attempt=source_attempt,
        admitted_head=admitted_head,
        plan_sha256=plan_sha256,
        artifact=artifact,
        area=area,
        producer_job_id=producer_job_id,
        members={name: file_sha256(directory / name) for name in members},
    )
    problems = member_problems(document, directory)
    if problems:
        raise BindingError(str(directory), problems)
    target = directory / BINDING_MEMBER
    temporary = target.with_name(target.name + ".tmp")
    # Bytes, so a Windows runner writes `\n` rather than translating it.
    temporary.write_bytes((schema.canonical(document) + "\n").encode("utf-8"))
    os.replace(temporary, target)
    return target


def read_jobs(document: Any, attempt: int, source: str) -> dict[int, dict[str, Any]]:
    """The jobs of exactly `attempt`, by ID, from GitHub's listing.

    `document` is one page (`{total_count, jobs}`) or the list of pages
    `gh api --paginate --slurp` writes. The listing must be complete
    (`total_count` jobs), name each job once, and name no job from a later
    attempt, as `run_records::list_attempt_jobs` requires.

    ## Errors

    Raises `BindingError` for any malformed page or job, or an incomplete or
    inconsistent listing.
    """
    pages = document if isinstance(document, list) else [document]
    if not pages:
        raise BindingError(source, ["(document): holds no page"])
    jobs: dict[int, dict[str, Any]] = {}
    totals = set()
    for index, page in enumerate(pages):
        at = f"/{index}" if isinstance(document, list) else ""
        if not isinstance(page, dict) or not isinstance(page.get("jobs"), list):
            raise BindingError(source, [f"{at or '(document)'}: must be a page with a jobs list"])
        total = page.get("total_count")
        if type(total) is not int or total < 0:
            raise BindingError(source, [f"{at}/total_count: must be a non-negative integer"])
        totals.add(total)
        for position, job in enumerate(page["jobs"]):
            where = f"{at}/jobs/{position}"
            if not isinstance(job, dict):
                raise BindingError(source, [f"{where}: must be an object"])
            for name in ("id", "run_attempt"):
                if not _positive(job.get(name)):
                    raise BindingError(source, [f"{where}/{name}: must be a positive integer"])
            if not _text(job.get("name")):
                raise BindingError(source, [f"{where}/name: must be a non-empty string"])
            if job["run_attempt"] > attempt:
                raise BindingError(source, [f"{where}/run_attempt: is after attempt {attempt}"])
            if job["id"] in jobs:
                raise BindingError(source, [f"{where}/id: repeats a listed job"])
            jobs[job["id"]] = job
    if len(totals) != 1 or totals != {len(jobs)}:
        raise BindingError(source, [f"/total_count: is {sorted(totals)}, but {len(jobs)} jobs are listed"])
    return jobs


def verify_artifact(
    directory: Path,
    *,
    run_id: int,
    attempt: int,
    admitted_head: str,
    plan_sha256: str,
    jobs: dict[int, dict[str, Any]],
    artifact: str | None = None,
) -> list[str]:
    """Why the artifact downloaded to `directory` may not be read; empty when it may.

    `artifact` is the logical artifact name its binding must carry, the
    directory's name by default; an attempt-named download
    (`ci-results-<slug>-<attempt>`) passes its logical name.
    """
    binding_file = directory / BINDING_MEMBER
    if not binding_file.is_file():
        return [f"holds no {BINDING_MEMBER}"]
    try:
        binding = read_binding(binding_file.read_text(encoding="utf-8"), BINDING_MEMBER)
    except (OSError, UnicodeDecodeError) as error:
        return [f"{BINDING_MEMBER} cannot be read: {error}"]
    except BindingError as error:
        return [str(error)]
    expected = {
        "run_id": run_id,
        "admitted_head": admitted_head,
        "plan_sha256": plan_sha256,
        "artifact": artifact or directory.name,
    }
    for name, wanted in expected.items():
        if binding[name] != wanted:
            return [f"/{name} is {binding[name]}, this request's is {wanted}"]
    source = binding["source_attempt"]
    if source > attempt:
        return [f"/source_attempt {source} is after attempt {attempt}"]
    producer = binding["producer_job_id"]
    if producer is None:
        if source != attempt:
            return [f"names no producer job, so its attempt-{source} upload cannot be shown to be retained"]
    else:
        job = jobs.get(producer)
        if job is None:
            return [f"producer job {producer} is not a job of attempt {attempt}"]
        if job["run_attempt"] != source:
            return [
                f"producer job {producer} ran in attempt {job['run_attempt']}, so this attempt-{source} "
                "upload is stale"
            ]
    return member_problems(binding, directory)


def verify_directories(
    directories: list[Path],
    *,
    run_id: int,
    attempt: int,
    admitted_head: str,
    plan_sha256: str,
    jobs: dict[int, dict[str, Any]],
    remove: bool,
) -> dict[str, Any]:
    """`{accepted: [name], refused: [{artifact, reasons}]}`; refused ones deleted when `remove`."""
    accepted, refused = [], []
    for directory in sorted(directories, key=lambda path: path.name):
        reasons = verify_artifact(
            directory, run_id=run_id, attempt=attempt, admitted_head=admitted_head, plan_sha256=plan_sha256, jobs=jobs
        )
        if reasons:
            refused.append({"artifact": directory.name, "reasons": reasons})
            if remove:
                shutil.rmtree(directory)
        else:
            accepted.append(directory.name)
    return {"accepted": accepted, "refused": refused}


def _producer(text: str | None) -> int | None:
    """`--producer-job-id`: empty or absent is `null` (GitHub supplied no ID)."""
    if text is None or text == "":
        return None
    if re.fullmatch(r"[0-9]+", text) is None:
        raise BindingError("--producer-job-id", [f"must be a positive integer or empty, not {text!r}"])
    return int(text)


def _read_text(path: Path) -> str:
    try:
        return path.read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError) as error:
        raise BindingError(str(path), [f"(document): cannot be read: {error}"]) from None


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    actions = parser.add_subparsers(dest="action", required=True)

    def identity(command: argparse.ArgumentParser) -> None:
        command.add_argument("--run-id", required=True, type=int)
        command.add_argument("--attempt", required=True, type=int)
        command.add_argument("--admitted-head", required=True)
        command.add_argument("--plan", required=True, type=Path, help="the resolved plan whose exact bytes are bound")

    write = actions.add_parser("write", help="hash an artifact directory's members and write its binding.json")
    write.add_argument("--dir", required=True, type=Path)
    write.add_argument("--artifact", required=True, help="the logical artifact name")
    identity(write)
    write.add_argument("--area", help="the package area; omit for an artifact of no area (null)")
    write.add_argument("--producer-job-id", help="the uploading job's ID; empty or omitted writes null")
    write.add_argument("--member", required=True, action="append", help="a member to bind (repeatable)")

    verify = actions.add_parser("verify", help="verify downloaded artifact directories against this attempt")
    identity(verify)
    verify.add_argument("--jobs", required=True, type=Path, help="the exact-attempt jobs listing JSON")
    verify.add_argument("--remove", action="store_true", help="delete every refused directory")
    verify.add_argument("directories", nargs="*", type=Path)

    args = parser.parse_args(argv)
    try:
        if not args.plan.is_file():
            raise BindingError(str(args.plan), ["(document): is not a readable file"])
        plan_sha256 = file_sha256(args.plan)
        if args.action == "write":
            write_binding(
                args.dir,
                members=args.member,
                run_id=args.run_id,
                source_attempt=args.attempt,
                admitted_head=args.admitted_head,
                plan_sha256=plan_sha256,
                artifact=args.artifact,
                area=args.area,
                producer_job_id=_producer(args.producer_job_id),
            )
            return 0
        text = _read_text(args.jobs)
        try:
            listing = schema.loads_strict(text)
        except ValueError as error:
            raise BindingError(str(args.jobs), [f"(document): {error}"]) from None
        jobs = read_jobs(listing, args.attempt, str(args.jobs))
        report = verify_directories(
            [directory for directory in args.directories if directory.is_dir()],
            run_id=args.run_id,
            attempt=args.attempt,
            admitted_head=args.admitted_head,
            plan_sha256=plan_sha256,
            jobs=jobs,
            remove=args.remove,
        )
    except BindingError as error:
        print(f"artifact_binding: {error}", file=sys.stderr)
        return 1
    for entry in report["refused"]:
        print(f"artifact_binding: refused {entry['artifact']}: {'; '.join(entry['reasons'])}", file=sys.stderr)
    print(schema.canonical(report))
    return 0


if __name__ == "__main__":
    sys.exit(main())
