#!/usr/bin/env python3
"""Regenerate or check the frozen parity corpus in `parity/`.

`parity_program.py` runs the real `scripts/ci` Python (`schema.py`,
`observation_notes.py`, `hosted_observations.py`) over a fixed set of inputs
and writes what it answers: raw input text, canonical bytes, SHA-256
identities, adapted collections, and exact problem strings. This driver runs
it with a pinned environment in a fresh temporary directory, then compares
that output with `parity/` byte for byte.

Usage, from any directory:

    python3 -I evidence-client/tests/fixtures/capture_parity.py          # regenerate
    python3 -I evidence-client/tests/fixtures/capture_parity.py --check  # exit 1 on drift

It never touches Git refs, the network, or any path outside the temporary
directory and `parity/`. `HOME`/`USERPROFILE` point into the temporary
directory so `~` expansion in the v2 receipt adapter is deterministic, and
`GIT_DIR` names a missing repository so every Git call fails fast.
"""

from __future__ import annotations

import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
FIXTURES = HERE / "parity"
PROGRAM = HERE / "parity_program.py"


def list_files(root: Path) -> list[str]:
    return sorted(
        path.relative_to(root).as_posix() for path in root.rglob("*") if path.is_file()
    )


def capture(output: Path, scratch: Path) -> None:
    home = scratch / "home-root"
    home.mkdir(parents=True)
    environment = {
        "PATH": os.environ.get("PATH", ""),
        "HOME": str(home),
        "USERPROFILE": str(home),
        "LANG": "C.UTF-8",
        "LC_ALL": "C.UTF-8",
        "TZ": "UTC",
        "GIT_CONFIG_NOSYSTEM": "1",
        "GIT_DIR": str(scratch / "no-repository"),
        "GIT_CEILING_DIRECTORIES": str(scratch),
    }
    if "SYSTEMROOT" in os.environ:
        environment["SYSTEMROOT"] = os.environ["SYSTEMROOT"]
    result = subprocess.run(
        [sys.executable, "-I", str(PROGRAM), str(ROOT), str(output), str(scratch)],
        cwd=ROOT,
        env=environment,
        capture_output=True,
        text=True,
        check=False,
    )
    if result.returncode != 0:
        raise SystemExit(f"capture_parity: program exited {result.returncode}\n{result.stderr}")


def remove_empty_directories(root: Path) -> None:
    for path in sorted(root.rglob("*"), key=lambda p: len(p.parts), reverse=True):
        if path.is_dir() and not any(path.iterdir()):
            path.rmdir()


def main(argv: list[str]) -> int:
    check = "--check" in argv
    unknown = [argument for argument in argv if argument != "--check"]
    if unknown:
        print(f"capture_parity: unknown argument {' '.join(unknown)}", file=sys.stderr)
        print("usage: capture_parity.py [--check]", file=sys.stderr)
        return 2
    with tempfile.TemporaryDirectory(prefix="evidence-parity-") as temporary:
        scratch = Path(temporary)
        output = scratch / "out"
        output.mkdir()
        capture(output, scratch)
        fresh = list_files(output)
        frozen = list_files(FIXTURES) if FIXTURES.exists() else []
        differing = sorted(
            name
            for name in set(fresh) | set(frozen)
            if name not in fresh
            or name not in frozen
            or (output / name).read_bytes() != (FIXTURES / name).read_bytes()
        )
        if check:
            if not differing:
                print(f"capture_parity: {len(fresh)} files match the Python contract")
                return 0
            print(
                f"capture_parity: {len(differing)} parity files differ from the Python contract:",
                file=sys.stderr,
            )
            for name in differing:
                print(f"  {name}", file=sys.stderr)
            print("regenerate with: python3 -I evidence-client/tests/fixtures/capture_parity.py", file=sys.stderr)
            return 1
        for name in frozen:
            if name not in fresh:
                (FIXTURES / name).unlink()
        for name in differing:
            if name in fresh:
                target = FIXTURES / name
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(output / name, target)
        if FIXTURES.exists():
            remove_empty_directories(FIXTURES)
        print(f"capture_parity: wrote {len(fresh)} files ({len(differing)} changed)")
        return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
