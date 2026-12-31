"""Give each row of a test matrix its own discovered unittest test.

Shared by the contract suites in `scripts/ci/`: a matrix looped inside one test
runs every row inside that one test's Level 1 time budget, which grows with the
table.
"""

from __future__ import annotations

import re
import unittest
from typing import Callable, Iterable


def row_test_name(prefix: str, row: str) -> str:
    """The name `stamp_row_tests` gives `row`'s test."""
    return f"{prefix}__{re.sub(r'[^0-9A-Za-z]+', '_', row).strip('_').lower()}"


def stamp_row_tests(
    cls: type[unittest.TestCase],
    prefix: str,
    rows: Iterable[str],
    check: Callable[[unittest.TestCase, str], None],
) -> None:
    """Give each row of a matrix its own discovered test, `check(self, row)`.

    A matrix looped inside one test runs every row in that one test's Level 1
    time budget, which grows with the table. Pair each use with a guard that
    calls `assert_rows_have_tests`, so a row without its test fails.
    """
    for row in rows:
        name = row_test_name(prefix, row)
        if hasattr(cls, name):
            raise RuntimeError(f"{cls.__name__}.{name} would test two rows")

        def test(self: unittest.TestCase, row: str = row) -> None:
            check(self, row)

        test.__name__ = name
        setattr(cls, name, test)


def assert_rows_have_tests(case: unittest.TestCase, prefix: str, rows: Iterable[str]) -> None:
    """Every row has exactly one `prefix` test, and no `prefix` test outlives its row."""
    expected = [row_test_name(prefix, row) for row in rows]
    stamped = {name for name in dir(type(case)) if name.startswith(f"{prefix}__")}
    case.assertEqual(len(expected), len(set(expected)), f"two rows share one {prefix} test")
    case.assertEqual([], sorted(set(expected) - stamped), "rows without their own test")
    case.assertEqual([], sorted(stamped - set(expected)), "tests whose row is gone")
