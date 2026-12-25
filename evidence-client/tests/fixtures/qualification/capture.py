#!/usr/bin/env python3
"""Freeze the Python CI evidence-qualification behavior as replayable fixtures.

Runs five existing `scripts/ci` test suites under a recorder that wraps the
qualification entry points, and writes one JSON case per recorded call plus a
manifest. See README.md beside this file for the corpus layout and schema.

    python3 -I evidence-client/tests/fixtures/qualification/capture.py           # rewrite
    python3 -I evidence-client/tests/fixtures/qualification/capture.py --check   # compare
    python3 -I evidence-client/tests/fixtures/qualification/capture.py --replay  # self-test

Standard library only, POSIX hosts only (it pins a fixed sandbox under /tmp so
that the absolute paths written into Git notes, and therefore every
observation id, are identical on every run). It never touches the real
repository's refs, the network, or anything outside the sandbox and this
directory. The Python under `scripts/ci` is wrapped in-process, never edited.

Historical tool: the Python planner is retired, so this script works only from a
checkout that still has `scripts/ci/affected_scope.py` (last present at
revision `41df3cce5`).
"""

from __future__ import annotations

import argparse
import base64
import dataclasses
import fcntl
import hashlib
import importlib
import inspect
import json
import math
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import traceback
import unittest
import zlib
from pathlib import Path, PurePath
from typing import Any

HERE = Path(__file__).resolve().parent
REPO_ROOT = HERE.parents[3]
SCRIPTS = REPO_ROOT / "scripts" / "ci"
GENERATOR = "evidence-client/tests/fixtures/qualification/capture.py"

#: Fixed so note contents (which embed report directories) hash identically.
SANDBOX_ROOT = Path("/tmp/evidence-client-qualification")

SUITES = (
    "test_local_evidence",
    "test_evidence_reuse",
    "test_hosted_observations",
    "test_reuse_validation",
    "test_evidence_index",
)

#: `module.function` entry points whose calls are recorded.
ENTRY_POINTS = (
    "local_evidence.verify_cells",
    "local_evidence.blocking_evidence",
    "local_evidence._resolve",
    "local_evidence.verified_environment",
    "local_evidence.verify_scope",
    "local_evidence.gate_input_identity",
    "local_evidence.cell_input_paths",
    "local_evidence.candidate_commits",
    "local_evidence.expected_evidence",
    "local_evidence.cross_check_rejection",
    "local_evidence._observation_refusal",
    "local_evidence.gate_global_inputs",
    "local_evidence.just_gate_inputs",
    "local_evidence.record_cells",
    "observation_notes.receipt_observations",
    "affected_scope.check_evidence",
    "observation_notes.merge_observations",
    "observation_notes.retry_predecessor",
    "reuse_validation.resolve_anchors",
    "reuse_validation.certification_document",
    "reuse_validation.find_validation",
    "reuse_validation.check_validation",
    "reuse_validation.run_certification",
    "reuse_validation.eligible_runs",
    "reuse_validation.legacy_audits_passed",
    "reuse_validation.count_audits",
    "evidence_index.collect",
    "evidence_index.summarize_environment",
    "hosted_observations.build_observation",
    "hosted_observations.load_envelopes",
    "hosted_observations.recent_scheduled_runs",
)

#: Entry points also recorded when an outer entry point calls them; every
#: other nested call is covered by its caller's case.
NESTED_ENTRY_POINTS = frozenset({"local_evidence.gate_input_identity"})

FIXED_DATE = "2026-01-01T00:00:00Z"
#: Serialized arguments, results, and tape entries larger than this move to
#: the content-addressed `values/` store, so a plan repeated across cases is
#: stored once.
SPILL_LIMIT = 4 * 1024
MANAGED = ("manifest.json", "cases", "graphs", "snapshots", "values", "blobs", "objects")


# ---------------------------------------------------------------------------
# Output helpers
# ---------------------------------------------------------------------------


def dump(document: Any) -> bytes:
    return (json.dumps(document, indent=2, sort_keys=True, ensure_ascii=False) + "\n").encode("utf-8")


def compact(document: Any) -> bytes:
    """The store files' form: sorted keys, no indentation, trailing newline."""
    return (json.dumps(document, sort_keys=True, ensure_ascii=False, separators=(",", ":")) + "\n").encode("utf-8")


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def blob_id(data: bytes) -> str:
    """`git hash-object --no-filters` without running Git."""
    return hashlib.sha1(b"blob %d\0" % len(data) + data).hexdigest()


# ---------------------------------------------------------------------------
# Worker: one suite under the recorder
# ---------------------------------------------------------------------------


class Normalizer:
    """Replaces sandbox, home, test-root, and repository paths with placeholders."""

    ADDRESS = re.compile(r"0x[0-9a-fA-F]{6,}")
    MOCK_ID = re.compile(r"id='\d+'")

    def identity_free(self, text: str) -> str:
        """`text` without the memory addresses and mock ids a repr carries."""
        return self.MOCK_ID.sub("id='<id>'", self.ADDRESS.sub("0x<addr>", self.text(text)))

    def __init__(self, sandbox: Path, home: Path) -> None:
        self.sandbox = sandbox
        self.home = home
        self.root: Path | None = None

    def pairs(self) -> list[tuple[str, str]]:
        """Every spelling of each placeholder's path, longest first.

        On macOS `/tmp` is `/private/tmp`, and a test may name its directory
        either way, so each sandbox path is spelled under both sandbox forms.
        """
        bases = {str(self.sandbox), os.path.realpath(self.sandbox)}
        found: list[tuple[str, str]] = []
        for path, placeholder in ((self.root, "<root>"), (self.home, "<home>"), (self.sandbox, "<tmp>")):
            if path is None:
                continue
            relative = os.path.relpath(os.path.realpath(path), os.path.realpath(self.sandbox))
            for base in bases:
                found.append((base if relative == "." else f"{base}/{relative}", placeholder))
        for spelling in {str(REPO_ROOT), os.path.realpath(REPO_ROOT)}:
            found.append((spelling, "<repo>"))
        return sorted(set(found), key=lambda pair: len(pair[0]), reverse=True)

    def text(self, value: str) -> str:
        for raw, placeholder in self._pairs:
            if raw in value:
                value = value.replace(raw, placeholder)
        return value

    def refresh(self) -> None:
        self._pairs = self.pairs()

    def mapping(self) -> dict[str, str]:
        """Each placeholder in force, spelled under the (non-resolved) sandbox path."""
        found = {"<tmp>": str(self.sandbox), "<home>": str(self.home), "<repo>": "<the monorepo checkout>"}
        if self.root is not None:
            relative = os.path.relpath(os.path.realpath(self.root), os.path.realpath(self.sandbox))
            found["<root>"] = f"{self.sandbox}/{relative}"
        return found


STDLIB_BASELINE = {
    "time.sleep": time.sleep,
    "time.monotonic": time.monotonic,
    "subprocess.run": subprocess.run,
}


class Recorder:
    def __init__(self, suite: str, sandbox: Path, home: Path, out: Path) -> None:
        self.suite = suite
        self.sandbox = sandbox
        self.home = home
        self.out = out
        self.norm = Normalizer(sandbox, home)
        self.norm.refresh()
        self.test_id: str | None = None
        self.calls: list[dict[str, Any]] = []
        self.stack: list[dict[str, Any]] = []
        self.graphs: dict[str, bytes] = {}
        self.snapshots: dict[str, bytes] = {}
        self.test_objects: dict[str, tuple[str, bytes]] = {}
        self.values: dict[str, bytes] = {}
        self.blobs: dict[str, bytes] = {}
        self.objects: dict[str, bytes] = {}
        self.case_files: list[dict[str, Any]] = []
        self.counter = 0
        self.serializing = False
        self.errors: list[str] = []
        self.baseline: dict[tuple[str, str], Any] = {}
        self.taped_collaborators: list[tuple[Any, str, Any, Any]] = []
        self.wrappers: set[int] = set()

    # -- serialization -----------------------------------------------------

    def ser(self, value: Any, depth: int = 0) -> Any:
        if depth > 60:
            return {"$repr": "<too deep>"}
        if value is None or isinstance(value, bool) or isinstance(value, int):
            return value
        if isinstance(value, float):
            return value if math.isfinite(value) else {"$float": repr(value)}
        if isinstance(value, str):
            return self.norm.text(value)
        if isinstance(value, (bytes, bytearray)):
            return {"$bytes": base64.b64encode(bytes(value)).decode("ascii")}
        if isinstance(value, PurePath):
            return {"$path": self.norm.text(str(value))}
        if isinstance(value, dict):
            if all(isinstance(key, str) for key in value):
                return {self.norm.text(key): self.ser(item, depth + 1) for key, item in value.items()}
            items = [[self.ser(key, depth + 1), self.ser(item, depth + 1)] for key, item in value.items()]
            return {"$map": sorted(items, key=lambda pair: json.dumps(pair[0], sort_keys=True))}
        if isinstance(value, tuple):
            return {"$tuple": [self.ser(item, depth + 1) for item in value]}
        if isinstance(value, list):
            return [self.ser(item, depth + 1) for item in value]
        if isinstance(value, (set, frozenset)):
            items = [self.ser(item, depth + 1) for item in value]
            return {"$set": sorted(items, key=lambda item: json.dumps(item, sort_keys=True))}
        if dataclasses.is_dataclass(value) and not isinstance(value, type):
            return {
                "$dataclass": type(value).__qualname__,
                "fields": {
                    field.name: self.ser(getattr(value, field.name), depth + 1)
                    for field in dataclasses.fields(value)
                },
            }
        if isinstance(value, BaseException):
            return {"$exception": qualified(type(value)), "message": self.norm.text(str(value))}
        if callable(value):
            return {"$callable": self.norm.identity_free(getattr(value, "__qualname__", None) or repr(value))}
        return {"$type": qualified(type(value)), "$repr": self.norm.identity_free(repr(value))}

    def wall_clock(self, value: Any) -> Any:
        """`value` with every `recorded` file time near the capture's clock as `<mtime>`.

        A time a test pinned (`os.utime`) is far from now and kept verbatim.
        """
        if isinstance(value, dict):
            return {
                key: (
                    "<mtime>" if key == "recorded" and isinstance(item, float) and near_now(item)
                    else self.wall_clock(item)
                )
                for key, item in value.items()
            }
        if isinstance(value, list):
            return [self.wall_clock(item) for item in value]
        return value

    def spill(self, value: Any) -> Any:
        """`value`, or a reference to it in the shared value store when large."""
        if len(dump(value)) <= SPILL_LIMIT:
            return value
        data = compact(value)
        digest = sha256(data)
        self.values.setdefault(digest, data)
        return {"$value": f"values/{digest}.json"}

    # -- state capture -----------------------------------------------------

    def git(self, directory: Path, *args: str, data: bytes | None = None) -> bytes | None:
        env = dict(os.environ, GIT_CEILING_DIRECTORIES=str(self.sandbox))
        try:
            return subprocess.run(
                ["git", *args], cwd=directory, input=data, capture_output=True,
                check=True, timeout=60, env=env,
            ).stdout
        except (OSError, subprocess.SubprocessError):
            return None

    def inside_sandbox(self, path: Path) -> bool:
        real = os.path.realpath(path)
        base = os.path.realpath(self.sandbox)
        return real == base or real.startswith(base + os.sep)

    def capture_graph(self, directory: Path) -> tuple[dict[str, Any] | None, str]:
        """The refs, HEAD, and object set of the repository at `directory`.

        Object contents go to the test's shared object store (written by
        [`finish_test`]); the case keeps which of them were absent at the call.
        """
        if not directory.is_dir() or not self.inside_sandbox(directory):
            return None, "the call's repository is outside the sandbox"
        git_dir = self.git(directory, "rev-parse", "--absolute-git-dir")
        if git_dir is None:
            return None, "the call ran outside any Git repository"
        if not self.inside_sandbox(Path(git_dir.decode().strip())):
            return None, "the call's repository is outside the sandbox"
        listing = self.git(directory, "for-each-ref", "--format=%(refname)%00%(objectname)%00%(symref)") or b""
        refs: dict[str, str] = {}
        symrefs: dict[str, str] = {}
        for line in listing.decode().splitlines():
            name, oid, target = line.split("\0")
            if target:
                symrefs[name] = target
            else:
                refs[name] = oid
        head = self.git(directory, "symbolic-ref", "-q", "HEAD")
        if head is not None:
            head_value = "ref: " + head.decode().strip()
        else:
            detached = self.git(directory, "rev-parse", "-q", "--verify", "HEAD")
            head_value = detached.decode().strip() if detached else None
        objects = self.git(directory, "cat-file", "--batch-all-objects", "--batch-check=%(objectname)")
        if objects is None:
            raise RuntimeError(f"cannot list the objects of {directory}")
        present = set(objects.decode().split())
        missing = sorted(present - set(self.test_objects))
        if missing:
            self.read_objects(directory, missing)
        return {
            "repository": self.norm.text(str(directory)),
            "head": head_value,
            "refs": refs,
            "symrefs": symrefs,
            "$present": present,
        }, ""

    def read_objects(self, directory: Path, oids: list[str]) -> None:
        raw = self.git(directory, "cat-file", "--batch", data="".join(f"{oid}\n" for oid in oids).encode())
        if raw is None:
            raise RuntimeError(f"cannot read objects from {directory}")
        offset = 0
        for oid in oids:
            newline = raw.index(b"\n", offset)
            header = raw[offset:newline].decode().split()
            if header[0] != oid or len(header) != 3:
                raise RuntimeError(f"unexpected cat-file header {header}")
            size = int(header[2])
            content = raw[newline + 1 : newline + 1 + size]
            offset = newline + 1 + size + 1
            if hashlib.sha1(f"{header[1]} {size}".encode() + b"\0" + content).hexdigest() != oid:
                raise RuntimeError(f"object {oid} does not hash to its id")
            self.test_objects[oid] = (header[1], content)

    def tracked_unmodified(self, directory: Path) -> tuple[set[str], list[Path]]:
        """Worktree files identical to the HEAD tree (replayed by a checkout),
        and the HEAD files the worktree no longer has."""
        listing = self.git(directory, "ls-tree", "-r", "--full-tree", "HEAD")
        top = self.git(directory, "rev-parse", "--show-toplevel")
        if listing is None or top is None:
            return set(), []
        root = Path(top.decode().strip())
        same = set()
        gone = []
        for line in listing.decode("utf-8", "replace").splitlines():
            meta, path = line.split("\t", 1)
            mode, kind, oid = meta.split()
            target = root / path
            if kind == "blob" and not target.exists() and not target.is_symlink():
                gone.append(target)
                continue
            if kind != "blob" or mode == "120000" or not target.is_file() or target.is_symlink():
                continue
            if blob_id(target.read_bytes()) == oid:
                same.add(os.path.realpath(target))
        return same, gone

    def capture_files(self, arguments: Any, directory: Path, graph: dict[str, Any] | None) -> dict[str, Any] | None:
        """Every top-level sandbox directory the call can name, as file contents."""
        mentioned: set[Path] = set()
        texts = [str(directory)]
        if graph is not None:
            texts.extend(
                self.test_objects[oid][1].decode("utf-8", "replace")
                for oid in graph["$present"] if self.test_objects[oid][0] == "blob"
            )
        for text in texts:
            for base in {str(self.sandbox), os.path.realpath(self.sandbox)}:
                for match in re.finditer(re.escape(base) + r"/([^/\"'\s\\]+)", text):
                    mentioned.add(self.sandbox / match.group(1))
        serialized = json.dumps(arguments)
        mentioned.update(self.sandbox / name for name in re.findall(r"<tmp>/([^/\"'\s\\]+)", serialized))
        if "<root>" in serialized and self.norm.root is not None:
            mentioned.add(self.norm.root)
        if "<home>" in serialized:
            mentioned.add(self.home)
        if self.inside_sandbox(directory):
            mentioned.add(directory)
        skip, gone = self.tracked_unmodified(directory) if graph is not None else (set(), [])
        entries: dict[str, Any] = {self.norm.text(str(path)): {"absent": True} for path in gone}
        sandbox = os.path.realpath(self.sandbox)
        tops = {os.path.realpath(top): top for top in sorted(mentioned) if top.exists()}
        for real, top in sorted(tops.items()):
            if real == sandbox or any(real.startswith(other + os.sep) for other in tops):
                continue
            for path in walk(top):
                if os.path.realpath(path) in skip:
                    continue
                key = self.norm.text(str(path))
                if path.is_dir() and not path.is_symlink():
                    entries[key] = {"directory": True}
                    continue
                if path.is_symlink():
                    entries[key] = {"symlink": self.norm.text(os.readlink(path))}
                    continue
                content = path.read_bytes()
                digest = sha256(content)
                self.blobs.setdefault(digest, content)
                entries[key] = {"sha256": digest, "bytes": len(content)}
                mtime = path.stat().st_mtime
                if not near_now(mtime):
                    entries[key]["mtime"] = mtime
        if not entries:
            return None
        data = compact({"format": "qualification-snapshot/v1", "files": entries})
        digest = sha256(data)
        self.snapshots.setdefault(digest, data)
        return {"file": f"snapshots/{digest}.json"}

    # -- recording ---------------------------------------------------------

    def begin(self, entry_point: str, signature: inspect.Signature, bound: inspect.BoundArguments,
              tapes: dict[str, list[dict[str, Any]]]) -> dict[str, Any]:
        """The call record, with the Git and file state captured at entry."""
        arguments = {
            name: (
                {"$callable": self.ser(value)["$callable"], "tape": tapes[name]}
                if name in tapes else self.spill(self.ser(value))
            )
            for name, value in bound.arguments.items()
        }
        variadic = (inspect.Parameter.VAR_POSITIONAL, inspect.Parameter.VAR_KEYWORD)
        call: dict[str, Any] = {
            "entry_point": entry_point,
            "arguments": arguments,
            "defaulted": [
                name for name, parameter in signature.parameters.items()
                if name not in bound.arguments and parameter.kind not in variadic
            ],
            "cwd": self.norm.text(os.getcwd()),
            "placeholders": self.norm.mapping(),
            "nested_in": self.stack[-1]["id"] if self.stack else None,
            "id": f"{self.test_id}-{self.counter:03d}",
        }
        self.counter += 1
        if self.stack:
            # A nested call sees the state its outermost recorded caller saw.
            outer = self.stack[0]
            if outer.get("patched"):
                call["patched"] = outer["patched"]
                call["patched_in_outer"] = True
            call["graph"] = outer["graph"]
            call["filesystem"] = outer["filesystem"]
            call["state_of"] = outer["id"]
            return call
        directory = Path(os.getcwd())
        repo = bound.arguments.get("repo")
        if isinstance(repo, (str, PurePath)):
            directory = Path(repo)
        graph, reason = self.capture_graph(directory)
        call["graph"] = graph
        if graph is None:
            call["graph_absent"] = reason
        call["filesystem"] = self.capture_files(arguments, directory, graph)
        call["state_of"] = call["id"]
        patched = {}
        for module, attr, value in self.patched():
            name = f"{module.__name__}.{attr}"
            if callable(value) and not isinstance(value, type) and not inspect.ismodule(value):
                tape: list[dict[str, Any]] = []
                patched[name] = {"$callable": self.ser(value)["$callable"], "tape": tape}
                self.taped_collaborators.append((module, attr, value, self.tape(value, tape)))
            else:
                patched[name] = self.spill(self.ser(value))
        if patched:
            call["patched"] = patched
        return call

    def wrap(self, entry_point: str, original: Any) -> Any:
        signature = inspect.signature(original)
        recorder = self

        def recorded(*args: Any, **kwargs: Any) -> Any:
            if recorder.test_id is None or recorder.serializing or (
                recorder.stack and entry_point not in NESTED_ENTRY_POINTS
            ):
                return original(*args, **kwargs)
            bound = signature.bind(*args, **kwargs)
            tapes: dict[str, list[dict[str, Any]]] = {}
            for name, value in list(bound.arguments.items()):
                if callable(value) and not isinstance(value, type):
                    tapes[name] = []
                    bound.arguments[name] = recorder.tape(value, tapes[name])
            recorder.serializing = True
            try:
                call = recorder.begin(entry_point, signature, bound, tapes)
            except Exception:
                recorder.errors.append(f"{entry_point} in {recorder.test_id}:\n{traceback.format_exc()}")
                call = None
            finally:
                recorder.serializing = False
            if call is None:
                return original(*bound.args, **bound.kwargs)
            recorder.calls.append(call)
            recorder.stack.append(call)
            taped = recorder.taped_collaborators if len(recorder.stack) == 1 else []
            recorder.taped_collaborators = []
            for module, attr, _value, tape in taped:
                setattr(module, attr, tape)
            try:
                result = original(*bound.args, **bound.kwargs)
            except BaseException as error:
                call["raised"] = {"type": qualified(type(error)), "message": recorder.norm.text(str(error))}
                raise
            finally:
                for module, attr, value, _tape in taped:
                    setattr(module, attr, value)
                recorder.stack.pop()
            recorder.serializing = True
            try:
                call["result"] = recorder.spill(recorder.wall_clock(recorder.ser(result)))
            finally:
                recorder.serializing = False
            return result

        recorded.__wrapped__ = original  # type: ignore[attr-defined]
        self.wrappers.add(id(recorded))
        return recorded

    def patched(self) -> list[tuple[Any, str, Any]]:
        """`(module, attribute, value)` for every collaborator a test replaced."""
        found = []
        for module in collaborator_modules():
            for attr, value in vars(module).items():
                if attr.startswith("__") or id(value) in self.wrappers:
                    continue
                key = (module.__name__, attr)
                if key not in self.baseline or self.baseline[key] is not value:
                    found.append((module, attr, value))
        for dotted in STDLIB_COLLABORATORS:
            module_name, attr = dotted.rsplit(".", 1)
            module = sys.modules[module_name]
            if getattr(module, attr) is not STDLIB_BASELINE[dotted]:
                found.append((module, attr, getattr(module, attr)))
        return found

    def tape(self, function: Any, log: list[dict[str, Any]]) -> Any:
        recorder = self

        def taped(*args: Any, **kwargs: Any) -> Any:
            was = recorder.serializing
            recorder.serializing = True
            try:
                entry: dict[str, Any] = {"args": recorder.spill(recorder.ser(list(args)))}
                if kwargs:
                    entry["kwargs"] = recorder.spill(recorder.ser(kwargs))
            finally:
                recorder.serializing = was
            log.append(entry)
            try:
                result = function(*args, **kwargs)
            except BaseException as error:
                entry["raised"] = {"type": qualified(type(error)), "message": recorder.norm.text(str(error))}
                raise
            recorder.serializing = True
            try:
                entry["result"] = recorder.spill(recorder.ser(result))
            finally:
                recorder.serializing = was
            return result

        return taped

    def object_store(self) -> str | None:
        """Write the test's object list; its path, or `None` if empty.

        Each object's content is stored once, corpus-wide, as `objects/<oid>`
        in Git's canonical `<type> <size>\\0<content>` form.
        """
        if not self.test_objects:
            return None
        for oid, (kind, content) in self.test_objects.items():
            self.objects.setdefault(oid, f"{kind} {len(content)}".encode() + b"\0" + content)
        data = compact({"format": "qualification-objects/v1", "objects": sorted(self.test_objects)})
        digest = sha256(data)
        self.graphs.setdefault(digest, data)
        return f"graphs/{digest}.json"

    def finish_test(self, outcome: str) -> None:
        store = self.object_store()
        union = set(self.test_objects)
        for call in self.calls:
            graph = call.get("graph")
            if graph is not None and "$present" in graph:
                present = graph.pop("$present")
                graph["objects"] = store
                graph["absent_objects"] = sorted(union - present)
        for call in self.calls:
            case = {
                "schema": "qualification-case/v1",
                "suite": self.suite,
                "test_id": self.test_id,
                "test_outcome": outcome,
                **call,
            }
            relative = f"cases/{self.suite}/{call['id']}.json"
            data = dump(case)
            target = self.out / relative
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)
            self.case_files.append({
                "file": relative,
                "suite": self.suite,
                "entry_point": call["entry_point"],
                "sha256": sha256(data),
            })
        self.calls = []
        self.stack = []
        self.test_objects = {}


def near_now(seconds: float) -> bool:
    return abs(seconds - time.time()) < 7 * 24 * 3600


class Sentinel:
    """A named stand-in for a bare `object()` sentinel, whose repr is an address."""

    def __init__(self, name: str) -> None:
        self.name = name

    def __repr__(self) -> str:
        return f"<{self.name}>"


def name_sentinels() -> None:
    """Replace every module-level bare `object()` in `scripts/ci` with a `Sentinel`.

    Tests format such sentinels into labels (and directory names derived from
    them), which would otherwise change with every process's memory layout.
    """
    loaded = [
        module for module in list(sys.modules.values())
        if getattr(module, "__file__", None) and Path(module.__file__).resolve().parent == SCRIPTS
    ]
    for module in loaded:
        for attr, value in list(vars(module).items()):
            if type(value) is object:
                replacement = Sentinel(attr)
                for other in loaded:
                    for name, bound in list(vars(other).items()):
                        if bound is value:
                            setattr(other, name, replacement)


def qualified(kind: type) -> str:
    return f"{kind.__module__}.{kind.__qualname__}"


def walk(top: Path) -> list[Path]:
    """Files under `top` (or `top` itself), skipping Git internals and bare repos."""
    if top.is_file() or top.is_symlink():
        return [top]
    found = []
    for directory, subdirectories, files in os.walk(top):
        here = Path(directory)
        subdirectories[:] = sorted(
            name for name in subdirectories
            if name != ".git" and not is_bare(here / name)
        )
        found.extend(here / name for name in sorted(files))
        if not files and not subdirectories:
            found.append(here)
    return found


def is_bare(path: Path) -> bool:
    return (path / "HEAD").is_file() and (path / "objects").is_dir() and (path / "refs").is_dir()


class DeterministicNames:
    """Replaces `tempfile`'s random candidate names: `<test index>-<n>`."""

    def __init__(self, prefix: str) -> None:
        self.prefix = prefix
        self.count = 0

    def __iter__(self) -> "DeterministicNames":
        return self

    def __next__(self) -> str:
        self.count += 1
        return f"{self.prefix}{self.count - 1:02d}"


class OutcomeResult(unittest.TestResult):
    def __init__(self, recorder: Recorder) -> None:
        super().__init__()
        self.recorder = recorder
        self.outcomes: dict[str, dict[str, Any]] = {}
        self.index = 0
        self.buffer = True

    def test_key(self, test: unittest.TestCase) -> str:
        return test.id()

    def startTest(self, test: unittest.TestCase) -> None:  # noqa: N802
        super().startTest(test)
        key = self.test_key(test)
        tempfile._name_sequence = DeterministicNames(f"t{self.index:03d}-")  # type: ignore[attr-defined]
        self.index += 1
        self.outcomes[key] = {"status": "pass"}
        self.recorder.test_id = key.split(".", 1)[1] if "." in key else key
        self.recorder.counter = 0
        self.recorder.norm.root = None
        self.recorder.norm.refresh()

    def _set(self, test: Any, status: str, err: Any = None) -> None:
        key = test.id() if not isinstance(test, unittest.case._SubTest) else test.test_case.id()  # type: ignore[attr-defined]
        record = self.outcomes.setdefault(key, {"status": "pass"})
        rank = {"pass": 0, "skip": 1, "expected-failure": 1, "unexpected-success": 2, "fail": 3, "error": 4}
        if rank[status] >= rank[record["status"]]:
            record["status"] = status
            if err is not None:
                if isinstance(err, str):
                    record["detail"] = self.recorder.norm.text(err)
                else:
                    last = traceback.format_exception_only(err[0], err[1])[-1].strip()
                    record["detail"] = self.recorder.norm.text(last)

    def addSuccess(self, test: unittest.TestCase) -> None:  # noqa: N802
        super().addSuccess(test)

    def addFailure(self, test, err) -> None:  # noqa: N802
        super().addFailure(test, err)
        self._set(test, "fail", err)

    def addError(self, test, err) -> None:  # noqa: N802
        super().addError(test, err)
        self._set(test, "error", err)

    def addSkip(self, test, reason) -> None:  # noqa: N802
        super().addSkip(test, reason)
        self._set(test, "skip", reason)

    def addExpectedFailure(self, test, err) -> None:  # noqa: N802
        super().addExpectedFailure(test, err)
        self._set(test, "expected-failure")

    def addUnexpectedSuccess(self, test) -> None:  # noqa: N802
        super().addUnexpectedSuccess(test)
        self._set(test, "unexpected-success")

    def addSubTest(self, test, subtest, err) -> None:  # noqa: N802
        super().addSubTest(test, subtest, err)
        if err is not None:
            failure = issubclass(err[0], test.failureException)
            self._set(subtest, "fail" if failure else "error", err)

    def stopTest(self, test: unittest.TestCase) -> None:  # noqa: N802
        key = self.test_key(test)
        self.recorder.finish_test(self.outcomes[key]["status"])
        self.recorder.test_id = None
        super().stopTest(test)


def install(recorder: Recorder) -> None:
    for entry_point in ENTRY_POINTS:
        module_name, name = entry_point.split(".", 1)
        module = importlib.import_module(module_name)
        original = getattr(module, name)
        wrapper = recorder.wrap(entry_point, original)
        # Rebind every module-level name bound to the original, so `from x
        # import y` in a test module and internal calls both go through it.
        for loaded in list(sys.modules.values()):
            file = getattr(loaded, "__file__", None)
            if not file or Path(file).resolve().parent != SCRIPTS:
                continue
            for attr, value in list(vars(loaded).items()):
                if value is original:
                    setattr(loaded, attr, wrapper)
    recorder.baseline = {
        (module.__name__, attr): value
        for module in collaborator_modules()
        for attr, value in vars(module).items()
        if not attr.startswith("__")
    }


#: Standard-library functions the suites patch (`patch("x.time.sleep")`).
STDLIB_COLLABORATORS = ("time.sleep", "time.monotonic", "subprocess.run")


def collaborator_modules() -> list[Any]:
    """The non-test `scripts/ci` modules, plus the patched standard library."""
    found = [
        module for module in list(sys.modules.values())
        if getattr(module, "__file__", None)
        and Path(module.__file__).resolve().parent == SCRIPTS
        and not module.__name__.startswith("test_")
    ]
    return sorted(found, key=lambda module: module.__name__)


def worker(suite: str, out: Path) -> int:
    sandbox = SANDBOX_ROOT / suite
    if sandbox.exists():
        shutil.rmtree(sandbox)
    sandbox.mkdir(parents=True)
    home = sandbox / "home"
    home.mkdir()
    os.environ["HOME"] = str(home)
    os.environ["TMPDIR"] = str(sandbox)
    tempfile.tempdir = str(sandbox)
    os.chdir(sandbox)
    sys.dont_write_bytecode = True
    sys.path.insert(0, str(SCRIPTS))
    for module in ("schema", "local_evidence", "affected_scope", "observation_notes",
                   "reuse_validation", "evidence_index", "hosted_observations"):
        importlib.import_module(module)
    test_module = importlib.import_module(suite)

    name_sentinels()
    recorder = Recorder(suite, sandbox, home, out)
    install(recorder)

    original_chdir = os.chdir

    def tracking_chdir(path: Any) -> None:
        original_chdir(path)
        current = Path(os.getcwd())
        inside = recorder.inside_sandbox(current) and os.path.realpath(current) != os.path.realpath(sandbox)
        recorder.norm.root = current if inside else None
        recorder.norm.refresh()

    os.chdir = tracking_chdir  # type: ignore[assignment]

    suite_object = unittest.TestLoader().loadTestsFromModule(test_module)
    result = OutcomeResult(recorder)
    started = time.monotonic()
    suite_object.run(result)
    os.chdir = original_chdir  # type: ignore[assignment]

    for directory, data, suffix in (
        ("graphs", recorder.graphs, ".json"),
        ("snapshots", recorder.snapshots, ".json"),
        ("values", recorder.values, ".json"),
        ("blobs", recorder.blobs, ""),
        ("objects", recorder.objects, ""),
    ):
        (out / directory).mkdir(parents=True, exist_ok=True)
        for digest, content in data.items():
            # Workers run concurrently and may share a content-addressed file.
            target = out / directory / f"{digest}{suffix}"
            scratch = target.with_name(f".{target.name}.{suite}")
            scratch.write_bytes(content)
            os.replace(scratch, target)

    sources = sorted(
        Path(module.__file__).resolve()
        for module in list(sys.modules.values())
        if getattr(module, "__file__", None) and Path(module.__file__).resolve().parent == SCRIPTS
    )
    counts: dict[str, int] = {}
    for record in result.outcomes.values():
        counts[record["status"]] = counts.get(record["status"], 0) + 1
    partial = {
        "suite": suite,
        "tests": result.outcomes,
        "counts": counts,
        "cases": recorder.case_files,
        "sources": [str(path.relative_to(REPO_ROOT)) for path in sources],
        "seconds": round(time.monotonic() - started, 1),
    }
    (out / f".{suite}.partial.json").write_bytes(dump(partial))
    if recorder.errors:
        print("\n".join(recorder.errors), file=sys.stderr)
        return 1
    original_chdir(SANDBOX_ROOT)
    shutil.rmtree(sandbox, ignore_errors=True)
    return 0



# ---------------------------------------------------------------------------
# Replay: rebuild each case's state from the corpus alone and re-ask Python
# ---------------------------------------------------------------------------


class Replay:
    """Rebuilds one case's repository, files, and callbacks from the corpus."""

    def __init__(self, corpus: Path, case: dict[str, Any]) -> None:
        self.corpus = corpus
        self.case = case
        self.placeholders = {
            key: value for key, value in case["placeholders"].items() if key != "<repo>"
        }
        self.placeholders["<repo>"] = str(REPO_ROOT)

    def raw(self, text: str) -> str:
        for placeholder in ("<root>", "<home>", "<tmp>", "<repo>"):
            if placeholder in self.placeholders:
                text = text.replace(placeholder, self.placeholders[placeholder])
        return text

    def load(self, value: Any) -> Any:
        if isinstance(value, str):
            return self.raw(value)
        if isinstance(value, list):
            return [self.load(item) for item in value]
        if not isinstance(value, dict):
            return value
        if "$value" in value:
            return self.load(json.loads((self.corpus / value["$value"]).read_text(encoding="utf-8")))
        if "$path" in value:
            return Path(self.raw(value["$path"]))
        if "$bytes" in value:
            return base64.b64decode(value["$bytes"])
        if "$float" in value:
            return float(value["$float"])
        if "$tuple" in value:
            return tuple(self.load(item) for item in value["$tuple"])
        if "$set" in value:
            return {freeze(self.load(item)) for item in value["$set"]}
        if "$map" in value:
            return {freeze(self.load(key)): self.load(item) for key, item in value["$map"]}
        if "$dataclass" in value:
            kind = find_class(value["$dataclass"])
            return kind(**{name: self.load(item) for name, item in value["fields"].items()})
        if "$callable" in value and "tape" in value:
            return self.player(value["tape"])
        if "$repr" in value or "$exception" in value:
            raise Unreplayable(f"argument {value} has no faithful reconstruction")
        return {self.raw(key): self.load(item) for key, item in value.items()}

    def load_recorded(self, value: Any) -> Any:
        """A recorded result with spilled values inlined, placeholders kept."""
        if isinstance(value, list):
            return [self.load_recorded(item) for item in value]
        if isinstance(value, dict):
            if set(value) == {"$value"}:
                return self.load_recorded(json.loads((self.corpus / value["$value"]).read_text(encoding="utf-8")))
            return {key: self.load_recorded(item) for key, item in value.items()}
        return value

    def player(self, tape: list[dict[str, Any]]) -> Any:
        entries = iter(tape)

        def play(*args: Any, **kwargs: Any) -> Any:
            entry = next(entries, None)
            if entry is None:
                raise Mismatch("a callback was called more often than recorded")
            if "raised" in entry:
                raise rebuild_exception(entry["raised"])
            return self.load(entry["result"])

        return play

    def build(self) -> None:
        graph = self.case.get("graph")
        if graph is not None:
            repository = Path(self.raw(graph["repository"]))
            repository.mkdir(parents=True, exist_ok=True)
            run_git(repository, "init", "-q")
            git_dir = Path(run_git(repository, "rev-parse", "--absolute-git-dir").strip())
            store = json.loads((self.corpus / graph["objects"]).read_text(encoding="utf-8"))
            absent = set(graph["absent_objects"])
            for oid in store["objects"]:
                if oid in absent:
                    continue
                target = git_dir / "objects" / oid[:2] / oid[2:]
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(zlib.compress((self.corpus / "objects" / oid).read_bytes()))
            updates = "".join(f"update {name} {oid}\n" for name, oid in sorted(graph["refs"].items()))
            if updates:
                run_git(repository, "update-ref", "--stdin", data=updates)
            for name, target in sorted(graph["symrefs"].items()):
                run_git(repository, "symbolic-ref", name, target)
            head = graph["head"]
            if head is None:
                pass
            elif head.startswith("ref: "):
                run_git(repository, "symbolic-ref", "HEAD", head[len("ref: "):])
            else:
                (git_dir / "HEAD").write_text(head + "\n", encoding="utf-8")
            if head is not None and git_optional_ok(repository, "rev-parse", "-q", "--verify", "HEAD^{tree}"):
                run_git(repository, "read-tree", "HEAD")
                run_git(repository, "checkout-index", "-a", "-f")
        files = self.case.get("filesystem")
        if files is not None:
            snapshot = json.loads((self.corpus / files["file"]).read_text(encoding="utf-8"))
            for name, entry in sorted(snapshot["files"].items()):
                path = Path(self.raw(name))
                if entry.get("absent"):
                    if path.exists() or path.is_symlink():
                        path.unlink()
                    continue
                if entry.get("directory"):
                    path.mkdir(parents=True, exist_ok=True)
                    continue
                path.parent.mkdir(parents=True, exist_ok=True)
                if "symlink" in entry:
                    if path.is_symlink() or path.exists():
                        path.unlink()
                    os.symlink(self.raw(entry["symlink"]), path)
                    continue
                path.write_bytes((self.corpus / "blobs" / entry["sha256"]).read_bytes())
                if "mtime" in entry:
                    os.utime(path, (entry["mtime"], entry["mtime"]))
        Path(self.raw(self.case["cwd"])).mkdir(parents=True, exist_ok=True)


class Unreplayable(Exception):
    """The case records something the corpus cannot reconstruct."""


class Mismatch(Exception):
    """Replaying the case produced a different answer."""


def freeze(value: Any) -> Any:
    return tuple(freeze(item) for item in value) if isinstance(value, list) else value


def find_class(name: str) -> type:
    for module in list(sys.modules.values()):
        if getattr(module, "__file__", None) and Path(module.__file__).resolve().parent == SCRIPTS:
            found = getattr(module, name, None)
            if isinstance(found, type):
                return found
    raise Unreplayable(f"no class {name}")


def rebuild_exception(raised: dict[str, Any]) -> BaseException:
    module_name, _, name = raised["type"].rpartition(".")
    try:
        kind = getattr(importlib.import_module(module_name), name)
        return kind(raised["message"])
    except Exception:
        return RuntimeError(raised["message"])


def run_git(directory: Path, *args: str, data: str | None = None) -> str:
    return subprocess.run(
        ["git", *args], cwd=directory, input=data, capture_output=True, text=True, check=True,
    ).stdout


def git_optional_ok(directory: Path, *args: str) -> bool:
    return subprocess.run(["git", *args], cwd=directory, capture_output=True).returncode == 0


#: Entry points `--replay` re-asks: all of them.
REPLAYABLE = frozenset(ENTRY_POINTS)


def replay_worker(suite: str, corpus: Path) -> int:
    sandbox = SANDBOX_ROOT / suite
    sys.dont_write_bytecode = True
    sys.path.insert(0, str(SCRIPTS))
    for module in ("schema", "local_evidence", "affected_scope", "observation_notes",
                   "reuse_validation", "evidence_index", "hosted_observations"):
        importlib.import_module(module)
    manifest = json.loads((corpus / "manifest.json").read_text(encoding="utf-8"))
    counts = {"replayed": 0, "skipped": 0, "mismatched": 0}
    for listed in manifest["cases"]:
        if listed["suite"] != suite or listed["entry_point"] not in REPLAYABLE:
            continue
        case = json.loads((corpus / listed["file"]).read_text(encoding="utf-8"))
        if sandbox.exists():
            shutil.rmtree(sandbox)
        sandbox.mkdir(parents=True)
        replay = Replay(corpus, case)
        home = case["placeholders"]["<home>"]
        Path(home).mkdir(parents=True, exist_ok=True)
        os.environ["HOME"] = home
        os.chdir(sandbox)
        module_name, name = case["entry_point"].split(".", 1)
        function = getattr(importlib.import_module(module_name), name)
        restore: list[tuple[Any, str, Any]] = []
        try:
            replay.build()
            arguments = {key: replay.load(value) for key, value in case["arguments"].items()}
            if case.get("patched_in_outer"):
                raise Unreplayable("its outer call's patched collaborators were taped for the outer call")
            for dotted, value in (case.get("patched") or {}).items():
                module_name, attr = dotted.rsplit(".", 1)
                module = importlib.import_module(module_name)
                restore.append((module, attr, getattr(module, attr, None)))
                setattr(module, attr, replay.load(value))
            os.chdir(replay.raw(case["cwd"]))
            signature = inspect.signature(function)
            bound = signature.bind_partial()
            bound.arguments.update(arguments)
            try:
                result = function(*bound.args, **bound.kwargs)
                outcome: dict[str, Any] = {"result": result}
            except Mismatch:
                raise
            except Exception as error:
                outcome = {"raised": {"type": qualified(type(error)), "message": str(error)}}
            recorder = Recorder(suite, sandbox, Path(home), corpus)
            root = case["placeholders"].get("<root>")
            recorder.norm.root = Path(root) if root else None
            recorder.norm.refresh()
            if "result" in outcome:
                got = {"result": json.loads(dump(recorder.wall_clock(recorder.ser(outcome["result"]))))}
                want = {"result": replay.load_recorded(case.get("result"))}
            else:
                got = {"raised": {**outcome["raised"], "message": recorder.norm.text(outcome["raised"]["message"])}}
                want = {"raised": case.get("raised")}
            if got != want:
                raise Mismatch(f"replayed {json.dumps(got)[:400]} != recorded {json.dumps(want)[:400]}")
            counts["replayed"] += 1
        except Unreplayable as reason:
            counts["skipped"] += 1
            print(f"skipped {listed['file']}: {reason}")
        except Exception as error:
            counts["mismatched"] += 1
            print(f"MISMATCH {listed['file']}: {type(error).__name__}: {error}")
        finally:
            for module, attr, value in reversed(restore):
                setattr(module, attr, value)
            os.chdir(SANDBOX_ROOT)
    shutil.rmtree(sandbox, ignore_errors=True)
    print(f"{suite}: {counts}")
    return 1 if counts["mismatched"] else 0


# ---------------------------------------------------------------------------
# Driver
# ---------------------------------------------------------------------------


def worker_environment() -> dict[str, str]:
    environment = {
        "PATH": os.environ.get("PATH", "/usr/bin:/bin"),
        "TZ": "UTC",
        "LANG": "C.UTF-8",
        "LC_ALL": "C.UTF-8",
        "PYTHONHASHSEED": "0",
        "PYTHONDONTWRITEBYTECODE": "1",
        "PYTHONUTF8": "1",
        "GIT_CONFIG_NOSYSTEM": "1",
        "GIT_TERMINAL_PROMPT": "0",
        "GIT_AUTHOR_NAME": "CI Test",
        "GIT_AUTHOR_EMAIL": "ci@example.com",
        "GIT_COMMITTER_NAME": "CI Test",
        "GIT_COMMITTER_EMAIL": "ci@example.com",
        "GIT_AUTHOR_DATE": FIXED_DATE,
        "GIT_COMMITTER_DATE": FIXED_DATE,
        "GH_TOKEN": "",
        "GITHUB_TOKEN": "",
    }
    return environment


def generate(out: Path) -> dict[str, Any]:
    out.mkdir(parents=True, exist_ok=True)
    started = time.monotonic()
    processes = {}
    for suite in SUITES:
        processes[suite] = subprocess.Popen(
            [sys.executable, "-s", str(Path(__file__).resolve()), "--worker", suite, "--out", str(out)],
            env=worker_environment(),
            cwd=str(SANDBOX_ROOT),
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
        )
    failures = []
    for suite, process in processes.items():
        output, _ = process.communicate()
        if process.returncode != 0:
            failures.append(f"{suite} worker exited {process.returncode}:\n{output.decode(errors='replace')}")
    if failures:
        raise SystemExit("\n".join(failures))

    cases: list[dict[str, Any]] = []
    suite_results: dict[str, Any] = {}
    source_names: set[str] = set()
    timings = {}
    for suite in SUITES:
        partial_path = out / f".{suite}.partial.json"
        partial = json.loads(partial_path.read_text(encoding="utf-8"))
        partial_path.unlink()
        cases.extend(partial["cases"])
        suite_results[suite] = {"counts": partial["counts"], "tests": partial["tests"]}
        source_names.update(partial["sources"])
        timings[suite] = partial["seconds"]
    sources = {
        name: blob_id((REPO_ROOT / name).read_bytes()) for name in sorted(source_names)
    }
    entry_counts: dict[str, dict[str, int]] = {}
    for case in cases:
        per = entry_counts.setdefault(case["suite"], {})
        per[case["entry_point"]] = per.get(case["entry_point"], 0) + 1
    manifest = {
        "schema": "qualification-manifest/v1",
        "generator": GENERATOR,
        "sandbox": str(SANDBOX_ROOT),
        "pinned_environment": {
            key: value for key, value in worker_environment().items() if key != "PATH"
        },
        "entry_points": list(ENTRY_POINTS),
        "sources": sources,
        "suite_results": suite_results,
        "case_counts": entry_counts,
        "cases": sorted(cases, key=lambda case: case["file"]),
    }
    (out / "manifest.json").write_bytes(dump(manifest))
    return {"seconds": round(time.monotonic() - started, 1), "suites": timings, "cases": len(cases)}


def tree_files(root: Path) -> dict[str, bytes]:
    files = {}
    for name in MANAGED:
        path = root / name
        if path.is_file():
            files[name] = path.read_bytes()
        elif path.is_dir():
            for item in sorted(path.rglob("*")):
                if item.is_file():
                    files[str(item.relative_to(root))] = item.read_bytes()
    return files


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true", help="regenerate into a temp dir and compare")
    parser.add_argument("--replay", action="store_true", help="re-ask Python every frozen case from the corpus alone")
    parser.add_argument("--worker", help=argparse.SUPPRESS)
    parser.add_argument("--replay-worker", help=argparse.SUPPRESS)
    parser.add_argument("--out", help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.worker:
        return worker(args.worker, Path(args.out))
    if args.replay_worker:
        return replay_worker(args.replay_worker, HERE)

    if os.name != "posix":
        raise SystemExit("capture.py needs a POSIX host: its sandbox is the fixed path /tmp/evidence-client-qualification")
    SANDBOX_ROOT.mkdir(parents=True, exist_ok=True)
    with open(SANDBOX_ROOT / ".lock", "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        for stale in SANDBOX_ROOT.iterdir():
            if stale.name != ".lock":
                shutil.rmtree(stale, ignore_errors=True)
        if args.replay:
            processes = {
                suite: subprocess.Popen(
                    [sys.executable, "-s", str(Path(__file__).resolve()), "--replay-worker", suite],
                    env=worker_environment(), cwd=str(SANDBOX_ROOT), stdin=subprocess.DEVNULL,
                    stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                )
                for suite in SUITES
            }
            status = 0
            for suite, process in processes.items():
                output, _ = process.communicate()
                sys.stdout.write(output.decode(errors="replace"))
                status = status or process.returncode
            return status
        staging = Path(tempfile.mkdtemp(prefix="staging-", dir=SANDBOX_ROOT))
        try:
            stats = generate(staging)
            fresh = tree_files(staging)
            if args.check:
                frozen = tree_files(HERE)
                differing = sorted(
                    name for name in set(fresh) | set(frozen) if fresh.get(name) != frozen.get(name)
                )
                for name in differing:
                    state = "added" if name not in frozen else "removed" if name not in fresh else "differs"
                    print(f"{state}: {name}")
                print(f"capture: {stats['cases']} cases in {stats['seconds']}s {stats['suites']}")
                if differing:
                    print(f"capture --check: {len(differing)} file(s) differ from the frozen corpus")
                    return 1
                print("capture --check: frozen corpus is up to date")
                return 0
            for name in MANAGED:
                path = HERE / name
                if path.is_dir():
                    shutil.rmtree(path)
                elif path.exists():
                    path.unlink()
            for name in MANAGED:
                source = staging / name
                if source.is_dir():
                    shutil.copytree(source, HERE / name)
                elif source.exists():
                    shutil.copyfile(source, HERE / name)
            print(f"capture: wrote {stats['cases']} cases in {stats['seconds']}s {stats['suites']}")
            return 0
        finally:
            shutil.rmtree(staging, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
