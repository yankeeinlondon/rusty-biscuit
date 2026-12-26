"""`cargo metadata --no-deps` for the `ci-push` test workspace, without Cargo.

Usage: `cargo_metadata.py TEMPLATE [cargo arguments...]`, run in the
workspace root; the Cargo arguments are ignored. `TEMPLATE` is real Cargo
output for the workspace with its root spelled `@ROOT@`: every path and
`path+file://` package ID is respelled under the current directory, with this
operating system's separators, as Cargo would print them. The tests run from
relocated archives on hosts that have no Rust toolchain, so Cargo itself is
never available to them.
"""

import json
import os
import sys
from pathlib import Path

ROOT = Path(os.getcwd())
PLACEHOLDER = "@ROOT@"
URL_PREFIX = "path+file://" + PLACEHOLDER


def under_root(rest: str) -> Path:
    parts = [part for part in rest.split("/") if part]
    return ROOT.joinpath(*parts)


def spell(text: str) -> str:
    if text.startswith(URL_PREFIX):
        path, _, version = text[len(URL_PREFIX):].partition("#")
        return "path+" + under_root(path).as_uri() + "#" + version
    if text.startswith(PLACEHOLDER):
        return str(under_root(text[len(PLACEHOLDER):]))
    return text


def walk(value):
    if isinstance(value, dict):
        return {key: walk(item) for key, item in value.items()}
    if isinstance(value, list):
        return [walk(item) for item in value]
    if isinstance(value, str):
        return spell(value)
    return value


with open(sys.argv[1], encoding="utf-8") as template:
    print(json.dumps(walk(json.load(template))))
