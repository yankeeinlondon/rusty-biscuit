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
    evidence_client.py verify --plan P --base B --head H [--rejections F] [--repo R]
                                              print the accepted cells as JSON
    evidence_client.py exec -- <command> ...  run the binary, passing its exit through
"""

from __future__ import annotations

import argparse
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
    if type(document.get("repository_id")) is not int or document["repository_id"] != 1131837348:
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

    ## Errors

    Raises [`EvidenceClientError`] for any launch, exit, or protocol failure;
    a caller treats that as "nothing verified".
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


def main(argv: Sequence[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("authority", help="print the evidence authority (notes, paused, or r2)")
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
