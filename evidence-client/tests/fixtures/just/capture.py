#!/usr/bin/env python3
"""Freeze what the installed `just` reports for each fixture.

`dumps/<name>.json` is `just --dump --dump-format json` for one root file,
without the `source` paths, which name this checkout. `--dump` parses and
resolves a Just file; it runs no recipe and evaluates no backtick. The parser
tests in `lib/tests/l1/just_recipes.rs` compare with these files, so they need
no `just` and do not change when one is upgraded.

    python3 -I tests/fixtures/just/capture.py          # rewrite the dumps
    python3 -I tests/fixtures/just/capture.py --check  # compare only
"""

import json
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent


def roots() -> dict[str, Path]:
    found = {"repository": HERE / "repository" / "justfile"}
    for path in sorted((HERE / "syntax").iterdir()):
        found[path.stem] = path / "justfile" if path.is_dir() else path
    return found


def without_source(value):
    if isinstance(value, dict):
        return {key: without_source(item) for key, item in value.items() if key != "source"}
    if isinstance(value, list):
        return [without_source(item) for item in value]
    return value


def capture(root: Path) -> str:
    command = ["just", "--justfile", str(root), "--dump", "--dump-format", "json"]
    result = subprocess.run(command, check=True, capture_output=True, text=True, encoding="utf-8")
    return json.dumps(without_source(json.loads(result.stdout)), ensure_ascii=False, sort_keys=True) + "\n"


def main() -> int:
    check = sys.argv[1:] == ["--check"]
    stale = []
    (HERE / "dumps").mkdir(exist_ok=True)
    for name, root in roots().items():
        target = HERE / "dumps" / f"{name}.json"
        text = capture(root)
        if not check:
            target.write_text(text, encoding="utf-8", newline="\n")
        elif not target.is_file() or target.read_text(encoding="utf-8") != text:
            stale.append(name)
    if stale:
        print(f"just dumps differ from the installed just: {', '.join(stale)}", file=sys.stderr)
    return 1 if stale else 0


if __name__ == "__main__":
    sys.exit(main())
