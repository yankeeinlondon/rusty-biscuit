#!/usr/bin/env python3
"""Run `scripts/ci/affected_scope.py` once, recording or replaying everything it reads.

`capture.py` starts one of these processes per corpus case. In `record` mode
the planner runs over a real sandbox checkout: every file it opens, every
directory it lists, and every path it stats under the sandbox root is written
to the trace, and every subprocess it starts is run for real and taped,
except the two external verifiers a case answers with fixed output
(`evidence-client` and `release-guard`). In `replay` mode the sandbox holds
only what the trace recorded, every subprocess is answered from the tapes
(an unknown call fails the run), and a read of anything the trace did not
record fails it too. Both modes pin the policy date and the environment.

    python3 -I harness.py SPEC

SPEC is a JSON document: `mode` (`record` or `replay`), `repo` (the checkout
whose `scripts/ci` is the reference planner), `root` (the sandbox), `out`
(the directory holding the case's argument files and its `plan.json`),
`result` (where this process writes what it observed), `argv`,
`policy_date`, `environment`, `canned` (the fixed verifier answers), and,
for replay, `tapes` and `recorded_files`.

Historical tool: the Python planner is retired, so this harness works only
from a checkout that still has `scripts/ci/affected_scope.py` (last present
at revision `41df3cce5`).

Standard library only, POSIX hosts only.
"""

from __future__ import annotations

import base64
import builtins
import datetime as _datetime
import hashlib
import io
import json
import os
import subprocess
import sys
from pathlib import Path
from typing import Any

# The planner's TOML parser must load before `pin_date` replaces
# `datetime.date`, so the dates it parses stay real dates; only the import
# matters.
import tomllib  # noqa: E402

del tomllib

_REAL_DATE = _datetime.date


def encode(data: bytes) -> dict[str, str]:
    """A byte string as JSON: text when it is UTF-8, base64 otherwise."""
    try:
        return {"text": data.decode("utf-8")}
    except UnicodeDecodeError:
        return {"base64": base64.b64encode(data).decode("ascii")}


def decode(value: dict[str, str]) -> bytes:
    if "text" in value:
        return value["text"].encode("utf-8")
    return base64.b64decode(value["base64"])


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


class Placeholders:
    """Rewrites the run's absolute directories to stable placeholders and back."""

    def __init__(self, spec: dict[str, Any]) -> None:
        self.pairs = [
            ("{root}", os.path.realpath(spec["root"])),
            ("{out}", os.path.realpath(spec["out"])),
            ("{repo}", os.path.realpath(spec["repo"])),
        ]
        self.pairs += [(f"{{{name}}}", path) for name, path in spec.get("tools", {}).items()]

    def fold(self, text: str) -> str:
        # Longest path first, so a sandbox under the repository folds to `{root}`.
        for name, path in sorted(self.pairs, key=lambda pair: -len(pair[1])):
            text = text.replace(path, name)
        return text

    def unfold(self, text: str) -> str:
        for name, path in self.pairs:
            text = text.replace(name, path)
        return text


def pin_date(policy_date: str) -> None:
    """Make `date.today()` the case's policy date wherever the planner asks."""
    today = _REAL_DATE.fromisoformat(policy_date)

    class _Meta(type):
        def __instancecheck__(cls, instance: object) -> bool:
            return isinstance(instance, _REAL_DATE)

        def __subclasscheck__(cls, subclass: type) -> bool:
            return issubclass(subclass, _REAL_DATE)

    class PinnedDate(_REAL_DATE, metaclass=_Meta):
        @classmethod
        def today(cls) -> _datetime.date:  # type: ignore[override]
            return today

    _datetime.date = PinnedDate  # type: ignore[misc]


class Trace:
    """What the planner observed of the sandbox: file bytes, listings, and stats."""

    def __init__(self, root: str) -> None:
        self.root = os.path.realpath(root)
        self.files: dict[str, bytes] = {}
        self.listings: dict[str, list[list[str]]] = {}
        self.stats: dict[str, str] = {}
        self.unrecorded: list[str] = []
        self.busy = False

    def relative(self, path: Any) -> str | None:
        if isinstance(path, int):
            return None
        try:
            text = os.fspath(path)
        except TypeError:
            return None
        if isinstance(text, bytes):
            text = os.fsdecode(text)
        absolute = os.path.abspath(text)
        if absolute == self.root:
            return "."
        if absolute.startswith(self.root + os.sep):
            return os.path.relpath(absolute, self.root).replace(os.sep, "/")
        return None


def kind_of(path: str) -> str:
    try:
        os.stat(path)
    except OSError:
        return "missing" if not os.path.islink(path) else "dangling"
    if os.path.isdir(path):
        return "dir"
    return "file" if os.path.isfile(path) else "other"


def install_trace(trace: Trace, recording: bool, recorded: set[str] | None) -> None:
    real_open = io.open
    real_stat = os.stat
    real_scandir = os.scandir
    real_listdir = os.listdir

    def note_read(relative: str, absolute: str) -> None:
        if recording:
            if relative not in trace.files:
                trace.busy = True
                try:
                    with real_open(absolute, "rb") as handle:
                        trace.files[relative] = handle.read()
                finally:
                    trace.busy = False
        elif recorded is not None and relative not in recorded:
            trace.unrecorded.append(relative)

    def traced_open(file: Any, mode: str = "r", *args: Any, **kwargs: Any) -> Any:
        relative = None if trace.busy else trace.relative(file)
        if relative is not None and not any(flag in mode for flag in "wax+"):
            if os.path.isfile(os.fspath(file)):
                note_read(relative, os.fspath(file))
        return real_open(file, mode, *args, **kwargs)

    def traced_stat(path: Any, *args: Any, **kwargs: Any) -> Any:
        relative = None if trace.busy else trace.relative(path)
        if relative is not None and recording and relative not in trace.stats:
            trace.busy = True
            try:
                trace.stats[relative] = kind_of(os.fspath(path))
            finally:
                trace.busy = False
        return real_stat(path, *args, **kwargs)

    def listing(relative: str, absolute: str) -> None:
        if not recording or relative in trace.listings:
            return
        trace.busy = True
        try:
            entries = []
            with real_scandir(absolute) as iterator:
                for entry in iterator:
                    full = os.path.join(absolute, entry.name)
                    entries.append([entry.name, kind_of(full)])
            trace.listings[relative] = sorted(entries)
        finally:
            trace.busy = False

    def traced_scandir(path: Any = ".") -> Any:
        relative = None if trace.busy else trace.relative(path)
        if relative is not None:
            listing(relative, os.fspath(path))
        return real_scandir(path)

    def traced_listdir(path: Any = ".") -> Any:
        relative = None if trace.busy else trace.relative(path)
        if relative is not None:
            listing(relative, os.fspath(path))
        return real_listdir(path)

    io.open = traced_open  # type: ignore[assignment]
    builtins.open = traced_open  # type: ignore[assignment]
    os.stat = traced_stat  # type: ignore[assignment]
    os.scandir = traced_scandir  # type: ignore[assignment]
    os.listdir = traced_listdir  # type: ignore[assignment]


class Tapes:
    """Every subprocess the planner starts, as `{argv, cwd, stdin}` → result."""

    def __init__(self, spec: dict[str, Any], folds: Placeholders, recording: bool) -> None:
        self.folds = folds
        self.recording = recording
        self.canned = spec.get("canned", {})
        self.recorded: list[dict[str, Any]] = []
        self.pending = [dict(tape, used=False) for tape in spec.get("tapes", [])]
        self.errors: list[str] = []

    def key(self, argv: list[str], cwd: Any, stdin: bytes) -> dict[str, Any]:
        return {
            "argv": [self.folds.fold(str(part)) for part in argv],
            "cwd": self.folds.fold(os.path.realpath(os.fspath(cwd))) if cwd is not None else None,
            "stdin_sha256": sha256(stdin),
        }

    def answer(self, argv: list[str], cwd: Any, stdin: bytes, run: Any) -> tuple[int, bytes, bytes]:
        key = self.key(argv, cwd, stdin)
        canned = self.canned.get(key["argv"][0])
        if canned is not None:
            return self.from_canned(canned, key)
        if self.recording:
            code, stdout, stderr = run()
            self.recorded.append({
                **key, "stdin": encode(stdin), "returncode": code,
                "stdout": encode(self.folds.fold(stdout.decode("utf-8")).encode("utf-8"))
                if is_text(stdout) else encode(stdout),
                "stderr": encode(self.folds.fold(stderr.decode("utf-8", "replace")).encode("utf-8")),
            })
            return code, stdout, stderr
        for tape in self.pending:
            if not tape["used"] and all(tape[field] == key[field] for field in ("argv", "cwd", "stdin_sha256")):
                tape["used"] = True
                stdout = decode(tape["stdout"])
                if "text" in tape["stdout"]:
                    stdout = self.folds.unfold(stdout.decode("utf-8")).encode("utf-8")
                return tape["returncode"], stdout, decode(tape["stderr"])
        self.errors.append(f"untaped subprocess: {json.dumps(key)}")
        raise OSError(f"replay has no tape for {key['argv'][:3]}")

    def from_canned(self, canned: dict[str, Any], key: dict[str, Any]) -> tuple[int, bytes, bytes]:
        """A fixed verifier answer: the first rule whose `argv_prefix` matches."""
        for rule in canned:
            prefix = rule["argv_prefix"]
            if key["argv"][: len(prefix)] == prefix:
                stdout = self.folds.unfold(rule["stdout"]).encode("utf-8")
                return rule["returncode"], stdout, rule.get("stderr", "").encode("utf-8")
        self.errors.append(f"no canned answer for {json.dumps(key)}")
        raise OSError(f"no canned answer for {key['argv'][:3]}")


def is_text(data: bytes) -> bool:
    try:
        data.decode("utf-8")
        return True
    except UnicodeDecodeError:
        return False


def install_tapes(tapes: Tapes) -> None:
    real_run = subprocess.run
    real_popen = subprocess.Popen
    inside = {"run": False}

    def taped_run(args: Any, *pargs: Any, **kwargs: Any) -> subprocess.CompletedProcess:
        argv = [os.fspath(part) for part in (args if isinstance(args, (list, tuple)) else [args])]
        given = kwargs.get("input")
        textual = bool(kwargs.get("text") or kwargs.get("encoding") or kwargs.get("universal_newlines"))
        encoding = kwargs.get("encoding") or "utf-8"
        stdin = (given.encode(encoding) if isinstance(given, str) else given) or b""

        def run() -> tuple[int, bytes, bytes]:
            forwarded = dict(kwargs)
            for name in ("text", "encoding", "universal_newlines", "errors", "check", "capture_output"):
                forwarded.pop(name, None)
            forwarded["input"] = stdin
            forwarded["stdout"] = subprocess.PIPE
            forwarded["stderr"] = subprocess.PIPE
            inside["run"] = True
            try:
                done = real_run(argv, *pargs, **forwarded)
            finally:
                inside["run"] = False
            return done.returncode, done.stdout, done.stderr

        code, stdout, stderr = tapes.answer(argv, kwargs.get("cwd"), stdin, run)
        out: Any = stdout.decode(encoding) if textual else stdout
        err: Any = stderr.decode(encoding, "replace") if textual else stderr
        if not (kwargs.get("capture_output") or kwargs.get("stdout") is not None):
            out = None
        if not (kwargs.get("capture_output") or kwargs.get("stderr") is not None):
            err = None
        completed = subprocess.CompletedProcess(argv, code, out, err)
        if kwargs.get("check") and code != 0:
            raise subprocess.CalledProcessError(code, argv, out, err)
        return completed

    def refused_popen(*args: Any, **kwargs: Any) -> Any:
        if inside["run"]:
            return real_popen(*args, **kwargs)
        tapes.errors.append(f"unsupported Popen: {args[:1]!r}")
        raise OSError("the reference harness tapes subprocess.run only")

    subprocess.run = taped_run  # type: ignore[assignment]
    subprocess.Popen = refused_popen  # type: ignore[assignment,misc]


def main() -> int:
    spec = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
    recording = spec["mode"] == "record"
    folds = Placeholders(spec)
    root = os.path.realpath(spec["root"])

    os.environ.clear()
    os.environ.update(spec["environment"])
    pin_date(spec["policy_date"])

    recorded = None if recording else set(spec["recorded_files"])
    trace = Trace(root)
    tapes = Tapes(spec, folds, recording)
    sys.path.insert(0, os.path.join(os.path.realpath(spec["repo"]), "scripts", "ci"))
    os.chdir(root)

    import affected_scope  # noqa: PLC0415  (after the pins, so module state sees them)

    install_trace(trace, recording, recorded)
    install_tapes(tapes)

    stdout, stderr = io.StringIO(), io.StringIO()
    sys.argv = ["affected_scope.py", *(folds.unfold(part) for part in spec["argv"])]
    real_stdout, real_stderr = sys.stdout, sys.stderr
    sys.stdout, sys.stderr = stdout, stderr
    exit_code, error = 0, None
    try:
        affected_scope.main()
    except SystemExit as stop:
        exit_code = stop.code if isinstance(stop.code, int) else (0 if stop.code is None else 2)
        if isinstance(stop.code, str):
            stderr.write(stop.code + "\n")
    except Exception as failure:  # noqa: BLE001  (the error is the case's expected result)
        exit_code, error = 1, f"{type(failure).__name__}: {failure}"
    finally:
        sys.stdout, sys.stderr = real_stdout, real_stderr

    result = {
        "exit": exit_code,
        "error": folds.fold(error) if error else None,
        "stdout": stdout.getvalue(),
        "stderr": folds.fold(stderr.getvalue()),
        "harness_errors": tapes.errors + [f"unrecorded read: {path}" for path in trace.unrecorded],
    }
    if recording:
        document = {
            "files": {path: encode(data) for path, data in sorted(trace.files.items())},
            "listings": dict(sorted(trace.listings.items())),
            "stats": dict(sorted(trace.stats.items())),
            "tapes": tapes.recorded,
            "result": result,
        }
    else:
        unused = [tape["argv"] for tape in tapes.pending if not tape["used"]]
        result["harness_errors"] += [f"unused tape: {argv}" for argv in unused]
        document = {"result": result}
    real_open = io.FileIO
    with real_open(spec["result"], "w") as handle:
        handle.write(json.dumps(document, sort_keys=True).encode("utf-8"))
    return 0


if __name__ == "__main__":
    sys.exit(main())
