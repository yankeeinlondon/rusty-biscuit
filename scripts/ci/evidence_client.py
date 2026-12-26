#!/usr/bin/env python3
"""The thin launcher every Python and shell caller uses to reach `evidence-client`.

It launches the binary, checks the exit code and the machine protocol that
`evidence-client/docs/cli.md` fixes, and projects the result. It decides
nothing about evidence: qualification, storage, and report availability are
the binary's.

The binary is `BISCUIT_EVIDENCE_CLIENT` (the path of an installed or pinned
build) or, without it, this worktree's own build through
`cargo run --quiet -p evidence-client-cli --`, so a launcher never runs a
client older than the checkout it serves.

Command line, for shell scripts and workflows:

    evidence_client.py authority              print notes, paused, or r2
    evidence_client.py activation [--authority A] [--pin F] [--github-output FILE]
                                              print the activation decision as JSON
    evidence_client.py dispatch-acceptances --decision D --plan P
                                              print the decision's accepted dispatch cells
    evidence_client.py verify --plan P --base B --head H [--rejections F] [--repo R]
                                              print the accepted cells as JSON, once the
                                              decision is shown to be for P, H, and main
    evidence_client.py exec -- <command> ...  run the binary, passing its exit through
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import subprocess
import sys
from collections.abc import Mapping, Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parent))
import schema  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]

#: The path of a prebuilt binary; unset means this worktree's build.
BINARY_VARIABLE = "BISCUIT_EVIDENCE_CLIENT"
#: This repository's GitHub ID: the only one a reading or decision may name.
REPOSITORY_ID = 1131837348
AUTHORITIES = ("notes", "paused", "r2")
#: The exit codes `cli.md` defines; anything else is a protocol failure.
KNOWN_EXITS = frozenset(range(8))
EXIT_UNAVAILABLE = 7


class EvidenceClientError(RuntimeError):
    """The binary could not be launched, exited unexpectedly, or broke protocol.

    `exit_code` is the binary's status, or `None` when it never ran.
    """

    def __init__(self, message: str, exit_code: int | None = None) -> None:
        super().__init__(message)
        self.exit_code = exit_code


@dataclass(frozen=True)
class Completed:
    """One finished command. `document` is the parsed data value, when one was asked for."""

    exit_code: int
    stdout: str
    stderr: str
    document: Any = None


def command(env: Mapping[str, str] | None = None, root: Path = ROOT) -> list[str]:
    env = os.environ if env is None else env
    binary = env.get(BINARY_VARIABLE)
    if binary:
        return [binary]
    if (root / ".github" / "ci" / "evidence-client-pin.json").exists():
        raise EvidenceClientError("the evidence client is pinned; set BISCUIT_EVIDENCE_CLIENT to the verified installation")
    return ["cargo", "run", "--quiet", "--manifest-path", str(root / "Cargo.toml"),
            "-p", "evidence-client-cli", "--"]


def run(
    args: Sequence[str],
    *,
    expect: Sequence[int] = (0,),
    data: bool = True,
    env: Mapping[str, str] | None = None,
    root: Path = ROOT,
) -> Completed:
    """Run one command and check its exit and, for `data`, its stdout.

    `expect` lists the exit codes the caller handles; `data` requires stdout to
    be exactly one JSON value (duplicate keys and trailing content refused).

    ## Errors

    Raises [`EvidenceClientError`] when the binary cannot start, exits with a
    code outside `expect`, or prints anything but one JSON value.
    """
    argv = [*command(env, root), *args]
    try:
        completed = subprocess.run(
            argv, cwd=root, capture_output=True, text=True, env=None if env is None else dict(env),
            check=False,
        )
    except OSError as error:
        raise EvidenceClientError(f"evidence-client could not be started ({argv[0]}): {error}") from error
    code = completed.returncode
    stderr = completed.stderr.strip()
    if code not in KNOWN_EXITS:
        raise EvidenceClientError(
            f"evidence-client {args[0] if args else ''} exited {code}, which is no documented "
            f"exit code: {stderr or 'no message'}",
            code,
        )
    if code not in expect:
        raise EvidenceClientError(
            f"evidence-client {args[0] if args else ''} exited {code}: {stderr or 'no message'}", code
        )
    document = None
    if data:
        try:
            document = schema.loads_strict(completed.stdout)
        except ValueError as error:
            raise EvidenceClientError(
                f"evidence-client {args[0] if args else ''} printed no single JSON value: {error}", code
            ) from error
    return Completed(code, completed.stdout, completed.stderr, document)


def read_authority(
    env: Mapping[str, str] | None = None, home: Path | None = None, root: Path = ROOT
) -> tuple[str, str]:
    """Return the authority sampled at canonical main, plus its provenance."""
    if home is not None:
        env = {**(os.environ if env is None else env), "HOME": str(home), "USERPROFILE": str(home)}
    try:
        document = run(["operator", "cutover", "--output", "json"], env=env, root=root).document
    except EvidenceClientError as error:
        return "paused", str(error)
    if not isinstance(document, dict) or document.get("kind") != "cutover_reading":
        return "paused", "evidence-client operator cutover printed no cutover_reading document"
    if type(document.get("schema_version")) is not int or document["schema_version"] != 1:
        return "paused", "evidence-client operator cutover returned an incompatible reading"
    if type(document.get("repository_id")) is not int or document["repository_id"] != REPOSITORY_ID:
        return "paused", "evidence-client operator cutover returned a reading for another repository"
    authority = document.get("authority")
    if authority not in AUTHORITIES:
        return "paused", f"evidence-client operator cutover named an unknown authority {authority!r}"
    source = document.get("source")
    reason = document.get("reason")
    commit = document.get("commit")
    if not isinstance(reason, str) or not reason:
        return "paused", "evidence-client operator cutover did not report a reason"
    if source in ("canonical_main", "local_cache"):
        if not isinstance(commit, str) or len(commit) != 40 or any(char not in "0123456789abcdef" for char in commit):
            return "paused", "evidence-client operator cutover did not identify a full main commit"
        return authority, f"{source} at {commit}: {reason}"
    if source == "unavailable" and authority == "paused":
        return authority, reason
    return "paused", "evidence-client operator cutover returned inconsistent authority provenance"


def authority(
    env: Mapping[str, str] | None = None, home: Path | None = None, root: Path = ROOT
) -> str:
    return read_authority(env, home, root)[0]


ACTIVATION_STATES = ("legacy", "active", "refused")
ACTIVATION_FIELDS = frozenset(("state", "reason", "detail", "authority", "plan_generation", "proof_writes",
                               "envelope_version", "credit", "writes"))


def _activation_problem(document: Any) -> str | None:
    """Why `document` is not an `activation` decision, or `None`."""
    if not isinstance(document, dict) or set(document) != ACTIVATION_FIELDS:
        return "printed no activation decision"
    state = document["state"]
    if state not in ACTIVATION_STATES:
        return f"named an unknown state {state!r}"
    if document["authority"] not in AUTHORITIES:
        return f"named an unknown authority {document['authority']!r}"
    if not isinstance(document["reason"], str) or not document["reason"]:
        return "did not report a reason code"
    if not isinstance(document["detail"], str):
        return "did not report a detail"
    for name in ("plan_generation", "envelope_version"):
        if type(document[name]) is not int:
            return f"reported a non-integer {name}"
    for name in ("credit", "writes"):
        if type(document[name]) is not bool:
            return f"reported a non-boolean {name}"
    active = state == "active"
    generation = schema.REPORTING_PLAN_SCHEMA_VERSION if active else schema.RESOLVED_PLAN_SCHEMA_VERSION
    expected = (generation, "attempt-proof" if active else "legacy", 2 if active else 1, state != "refused")
    found = (document["plan_generation"], document["proof_writes"], document["envelope_version"], document["credit"])
    if found != expected or document["writes"] != document["credit"]:
        return f"reported outputs inconsistent with state {state!r}"
    return None


def activation(
    env: Mapping[str, str] | None = None,
    root: Path = ROOT,
    authority: str | None = None,
    pin: str | Path | None = None,
) -> dict[str, Any]:
    """The binary's `activation` decision, strictly validated.

    `authority` decides offline (with `pin`, a pin file, when given);
    without it the binary reads canonical main.

    When the binary cannot start, fails, or breaks the protocol, the result
    is the `client-unavailable` decision of [`unavailable_activation`].
    """
    args = ["activation"]
    if authority is not None:
        args += ["--authority", authority]
    if pin is not None:
        args += ["--pin", str(Path(pin).resolve())]
    try:
        document = run(args, env=env, root=root).document
        problem = _activation_problem(document)
        if problem is not None:
            raise EvidenceClientError(f"evidence-client activation {problem}")
        return document
    except EvidenceClientError as error:
        return unavailable_activation(str(error), authority, pin)


def unavailable_activation(detail: str, authority: str | None, pin: str | Path | None) -> dict[str, Any]:
    """The decision when no binary answered: `legacy` only where the rule needs none.

    The rule answers `legacy` before it reads the runtime for `notes`, for
    `paused`, and for `r2` when the caller names no pin (main commits none,
    or it was not read). Everywhere else (`r2` with main's pin, or no stated
    authority, so the binary would have read main itself) whether main
    enabled the attempt-proof generations is unknown, so the decision is
    `refused`: the work runs and earns no credit, and nothing new is written.
    """
    stated = authority if authority in AUTHORITIES else None
    legacy = stated in ("notes", "paused") or (stated == "r2" and pin is None)
    return {"state": "legacy" if legacy else "refused", "reason": "client-unavailable", "detail": detail,
            "authority": stated or "paused", "plan_generation": schema.RESOLVED_PLAN_SCHEMA_VERSION,
            "proof_writes": "legacy", "envelope_version": 1, "credit": legacy, "writes": legacy}


def scope_activation(
    authority: str,
    pin: str | Path | None = None,
    env: Mapping[str, str] | None = None,
    root: Path = ROOT,
) -> dict[str, Any]:
    """The CI scope job's one activation decision for `authority`.

    Off `r2` the decision's first rule answers `legacy` whatever the pin says,
    and the scope job installs no client there, so that answer is stated
    without launching one. On `r2` it is [`activation`], including its
    `client-unavailable` fallback, which refuses credit and writes when
    main's pin was supplied.
    """
    if authority not in AUTHORITIES:
        raise ValueError(f"unknown authority {authority!r}")
    if authority != "r2":
        return {"state": "legacy", "reason": f"authority-{authority}",
                "detail": f"the evidence authority is {authority}, so the previous generations stay in use",
                "authority": authority, "plan_generation": schema.RESOLVED_PLAN_SCHEMA_VERSION,
                "proof_writes": "legacy", "envelope_version": 1, "credit": True, "writes": True}
    return activation(env, root, authority, pin)


def activation_outputs(decision: Mapping[str, Any]) -> str:
    """`decision` as the scope job's `$GITHUB_OUTPUT` lines.

    The detail is folded onto one line: an output value cannot span lines.
    """
    flag = {True: "true", False: "false"}
    pairs = (
        ("plan_generation", decision["plan_generation"]),
        ("evidence_proof", decision["proof_writes"]),
        ("evidence_credit", flag[decision["credit"]]),
        ("evidence_writes", flag[decision["writes"]]),
        ("activation_state", decision["state"]),
        ("activation_reason", decision["reason"]),
        ("activation_detail", " ".join(decision["detail"].split())),
    )
    return "".join(f"{name}={value}\n" for name, value in pairs)


def dispatch_acceptances(decision: Any, plan: Any) -> list[dict[str, Any]]:
    """The decision's `accepted` cells that are dispatch cells of `plan`.

    Only a dispatch cell may skip its execution. The verifier decides the
    plan's `cells` alone, so a key outside them would be a requirement the
    event defers or reports only, and it is dropped rather than overlaid.

    ## Errors

    Raises [`EvidenceClientError`] when either document lacks its cells.
    """
    if not isinstance(decision, dict) or decision.get("kind") != "decision":
        raise EvidenceClientError("the evidence decision is not a decision document")
    accepted = _cells(decision.get("accepted"), "accepted")
    if not isinstance(plan, dict):
        raise EvidenceClientError("the resolved plan is not an object")
    scheduled = {(cell["package"], cell["environment"], cell["gate"])
                 for cell in _cells(plan.get("cells"), "cells")}
    return [cell for cell in accepted if (cell["package"], cell["environment"], cell["gate"]) in scheduled]


def _cells(value: Any, what: str, reason: bool = False) -> list[dict[str, Any]]:
    fields = ("package", "environment", "gate", *(("reason",) if reason else ()))
    if not isinstance(value, list) or not all(
        isinstance(cell, dict) and all(isinstance(cell.get(name), str) for name in fields)
        for cell in value
    ):
        raise EvidenceClientError(f"the decision's `{what}` is not a list of cells naming {', '.join(fields)}")
    return value


def verify(
    plan: str | Path,
    base: str,
    head: str,
    repo: str | Path,
    *,
    rejections_out: str | Path | None = None,
    pull_request: int | None = None,
    branch: str | None = None,
    env: Mapping[str, str] | None = None,
    root: Path = ROOT,
) -> tuple[list[dict[str, Any]], list[str], dict[tuple[str, str, str], str]]:
    """`(accepted, rejections, blocked)` projected from one `decision` document.

    `accepted` and `rejections` are the shapes `local_evidence.verify_cells`
    returned; `blocked` maps `(package, environment, gate)` to why evidence
    requires the cell to execute. `rejections_out` is written as the Python
    verifier's `--rejections` file was.

    The projection keeps none of the decision's binding, so it is made only
    after the decision is shown to answer this request: this repository,
    the SHA-256 of `plan`'s bytes as read here, `head`, and the scope asked
    for. A planner overlay binds the whole decision itself
    (`ci-planner apply --verification`) and does not come through here.

    ## Errors

    Raises [`EvidenceClientError`] for any launch, exit, or protocol failure,
    or a decision bound to another request; a caller treats that as "nothing
    verified".
    """
    args = ["verify", "--plan", str(Path(plan).resolve()), "--base", base, "--head", head,
            "--repo", str(Path(repo).resolve()), "--output", "json"]
    if pull_request is not None:
        args += ["--pull-request", str(pull_request)]
    if branch is not None:
        args += ["--branch", branch]
    document = run(args, env=env, root=root).document
    if not isinstance(document, dict) or document.get("kind") != "decision":
        raise EvidenceClientError("evidence-client verify printed no decision document")
    try:
        plan_sha256 = hashlib.sha256(Path(plan).read_bytes()).hexdigest()
    except OSError as error:
        raise EvidenceClientError(f"the plan {plan} cannot be read: {error}") from error
    _check_binding(document, plan_sha256, head, pull_request, branch)
    accepted = _cells(document.get("accepted"), "accepted")
    rejections = document.get("rejections")
    if not isinstance(rejections, list) or not all(isinstance(item, str) for item in rejections):
        raise EvidenceClientError("the decision's `rejections` is not a list of strings")
    blocked = {
        (cell["package"], cell["environment"], cell["gate"]): cell["reason"]
        for cell in _cells(document.get("blocked"), "blocked", reason=True)
    }
    if rejections_out is not None:
        Path(rejections_out).write_text(json.dumps(rejections, indent=0), encoding="utf-8")
    return accepted, rejections, blocked


def _check_binding(document: dict[str, Any], plan_sha256: str, head: str,
                   pull_request: int | None, branch: str | None) -> None:
    repository = document.get("repository")
    if not isinstance(repository, dict) or type(repository.get("id")) is not int \
            or repository["id"] != REPOSITORY_ID:
        raise EvidenceClientError("the decision is for another repository")
    if document.get("plan_sha256") != plan_sha256:
        raise EvidenceClientError(
            f"the decision is of plan {document.get('plan_sha256')!r}, not the plan given ({plan_sha256})")
    if document.get("head") != head:
        raise EvidenceClientError(f"the decision is of head {document.get('head')!r}, not {head}")
    scope = document.get("scope")
    if branch is not None:
        bound = isinstance(scope, str) and scope.startswith("branches/")
    else:
        bound = scope == ("main" if pull_request is None else f"prs/{pull_request}")
    if not bound:
        raise EvidenceClientError(f"the decision read scope {scope!r}, not the scope asked for")


def main(argv: Sequence[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("authority", help="print the evidence authority (notes, paused, or r2)")
    activator = commands.add_parser("activation", help="print the activation decision as JSON")
    activator.add_argument("--authority", choices=AUTHORITIES)
    activator.add_argument("--pin", metavar="FILE")
    activator.add_argument(
        "--github-output", metavar="FILE",
        help="the scope job's form: needs --authority, launches no client off r2, and appends "
             "the decision's step outputs to FILE",
    )
    dispatcher = commands.add_parser("dispatch-acceptances",
                                     help="print the decision's accepted cells that the plan dispatches")
    dispatcher.add_argument("--decision", required=True, metavar="FILE")
    dispatcher.add_argument("--plan", required=True, metavar="FILE")
    verifier = commands.add_parser("verify", help="print the accepted cells, as `local_evidence.py verify --cells` did")
    verifier.add_argument("--plan", required=True)
    verifier.add_argument("--base", required=True)
    verifier.add_argument("--head", required=True)
    verifier.add_argument("--repo", default=".")
    verifier.add_argument("--rejections", metavar="FILE")
    passthrough = commands.add_parser("exec", help="run the binary with these arguments and its exit code")
    passthrough.add_argument("arguments", nargs=argparse.REMAINDER)
    args = parser.parse_args(argv)

    if args.command == "authority":
        word, why = read_authority()
        if word == "paused":
            print(f"evidence-client: authority paused ({why})", file=sys.stderr)
        print(word)
        return 0
    if args.command == "activation":
        if args.pin is not None and args.authority is None:
            parser.error("--pin requires --authority")
        if args.github_output is None:
            decided = activation(authority=args.authority, pin=args.pin)
        elif args.authority is None:
            parser.error("--github-output requires --authority")
        else:
            decided = scope_activation(args.authority, args.pin)
            with open(args.github_output, "a", encoding="utf-8") as outputs:
                outputs.write(activation_outputs(decided))
        print(json.dumps(decided, sort_keys=True, separators=(",", ":")))
        return 0
    if args.command == "dispatch-acceptances":
        try:
            documents = [schema.loads_strict(Path(path).read_text(encoding="utf-8"))
                         for path in (args.decision, args.plan)]
            accepted = dispatch_acceptances(*documents)
        except (OSError, ValueError, EvidenceClientError) as error:
            print(f"evidence-client: {error}", file=sys.stderr)
            return EXIT_UNAVAILABLE
        print(json.dumps(accepted, separators=(",", ":")))
        return 0
    if args.command == "verify":
        try:
            accepted, _, _ = verify(args.plan, args.base, args.head, args.repo,
                                    rejections_out=args.rejections)
        except EvidenceClientError as error:
            print(f"evidence-client: {error}", file=sys.stderr)
            return error.exit_code if error.exit_code not in (None, 0) else EXIT_UNAVAILABLE
        print(json.dumps(accepted, separators=(",", ":")))
        return 0
    arguments = args.arguments[1:] if args.arguments[:1] == ["--"] else args.arguments
    try:
        argv_ = [*command(), *arguments]
        return subprocess.run(argv_, check=False).returncode
    except (OSError, EvidenceClientError) as error:
        print(f"evidence-client could not be started: {error}", file=sys.stderr)
        return EXIT_UNAVAILABLE


if __name__ == "__main__":
    sys.exit(main())
