#!/usr/bin/env python3
"""The real `ci-planner` binary, for suites that test a recipe end to end.

`BISCUIT_CI_PLANNER` wins when it names an executable (CI installs a pinned
binary that way, and `scripts/ci/ci-planner.sh` honors the same variable).
Otherwise this checkout's `ci-planner-cli` is built once per process with
`cargo build --locked`, which is a no-op when the sources have not changed.

Importable from a suite with no `sys.path` prologue, like `tool_guard`.
"""

from __future__ import annotations

import functools
import json
import os
import subprocess
import unittest
import unittest.mock
from pathlib import Path

from tool_guard import require_tools

ROOT = Path(__file__).resolve().parents[2]
EXE = ".exe" if os.name == "nt" else ""


@functools.cache
def _built() -> Path:
    subprocess.run(
        ["cargo", "build", "--quiet", "--locked", "-p", "ci-planner-cli", "--bin", "ci-planner"],
        cwd=ROOT,
        check=True,
    )
    metadata = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--no-deps", "--locked"],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    binary = Path(json.loads(metadata)["target_directory"]) / "debug" / f"ci-planner{EXE}"
    if not binary.is_file():
        raise RuntimeError(f"cargo build left no ci-planner at {binary}")
    return binary


def real_planner(*, enforced_by: str) -> Path:
    """The planner binary; skips (or, under `BISCUIT_REQUIRE_CARGO`, fails)
    where none is injected and Cargo is absent."""
    injected = os.environ.get("BISCUIT_CI_PLANNER")
    if injected and os.access(injected, os.X_OK):
        return Path(injected)
    require_tools(
        "cargo",
        enforced_by=enforced_by,
        detail="Set BISCUIT_CI_PLANNER to a built ci-planner to run it without Cargo.",
    )
    return _built()


def install(*, enforced_by: str) -> None:
    """Name the planner in `BISCUIT_CI_PLANNER` until the calling module's
    tests end; for a `setUpModule` whose tests compute gate-input identities,
    so no test pays for the launcher's build check."""
    patch = unittest.mock.patch.dict(os.environ, {"BISCUIT_CI_PLANNER": str(real_planner(enforced_by=enforced_by))})
    patch.start()
    unittest.addModuleCleanup(patch.stop)


def warm(*, enforced_by: str) -> None:
    """Build the planner in a class's `setUpClass`, so the one-time
    `cargo build` is never charged to whichever test first asks for it.

    A host that would skip leaves each test to skip on its own call, so the
    class's tests that need no planner still run; under
    `BISCUIT_REQUIRE_CARGO` the setup fails as such a test would.
    """
    try:
        real_planner(enforced_by=enforced_by)
    except unittest.SkipTest:
        pass
