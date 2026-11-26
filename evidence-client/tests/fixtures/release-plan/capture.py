#!/usr/bin/env python3
"""Write, or with `--check` compare, the release-readiness plan fixture.

    python3 -I evidence-client/tests/fixtures/release-plan/capture.py          # rewrite
    python3 -I evidence-client/tests/fixtures/release-plan/capture.py --check  # compare

The input workspace and the plan come from `release_plan_fixture` in
`scripts/ci/test_affected_scope.py`, whose `ReleasePlanTests` asserts the
committed bytes; this script only writes what that function returns.

Historical tool: `test_affected_scope.py` and the Python planner are retired,
so this script works only from a checkout that still has them (last present
at revision `41df3cce5`).
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[3] / "scripts" / "ci"))

import schema  # noqa: E402
import test_affected_scope  # noqa: E402


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="compare instead of writing")
    args = parser.parse_args()
    document, plan = test_affected_scope.release_plan_fixture()
    problems = schema.validate_resolved_plan(plan)
    if problems:
        print(f"the fixture plan is invalid: {problems[0]}", file=sys.stderr)
        return 1
    files = {
        "release-packages.json": schema.canonical(document),
        "plan.json": schema.canonical(plan),
    }
    stale = [
        name
        for name, text in files.items()
        if not (HERE / name).exists() or (HERE / name).read_text(encoding="utf-8") != text
    ]
    if args.check:
        for name in stale:
            print(f"differs: {name}", file=sys.stderr)
        return 1 if stale else 0
    for name, text in files.items():
        (HERE / name).write_text(text, encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
