#!/usr/bin/env python3
"""The setup-ci-planner action: its installer, its pin, and the pin generator.

Release assets are served from `127.0.0.1` by an in-process HTTP server for a
tagged fixture release (`ci-planner-cli-v0.1.0`) with fake provenance; the
archives are built here and hold a small shell script standing in for the
binary, which prints the `--version` and `compatibility --json` the test
chooses. Tests that run that script need a POSIX shell, so they are not run on
native Windows; this suite's environment is `ubuntu-latest`.
"""

from __future__ import annotations

import ast
import copy
import hashlib
import io
import json
import os
import platform
import shutil
import subprocess
import sys
import tarfile
import tempfile
import threading
import unittest
from contextlib import redirect_stderr, redirect_stdout
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Any
from unittest import mock

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import ci_planner_pin  # noqa: E402
from tool_guard import require_tools  # noqa: E402

COMPANION_STEP = "`_package-ci.yml`'s companion-suite step, which sets BISCUIT_REQUIRE_BASH"

install = ci_planner_pin.install
SetupError = install.SetupError
ROOT = HERE.parents[1]
ACTION_DIR = ROOT / ".github" / "actions" / "setup-ci-planner"
PACKAGE = "ci-planner-cli"
VERSION = "0.1.0"
TAG = f"{PACKAGE}-v{VERSION}"
COMMIT = "0123456789abcdef0123456789abcdef01234567"
WINDOWS = "x86_64-pc-windows-msvc"
FOUR_TARGETS = ("aarch64-apple-darwin", "x86_64-apple-darwin", "aarch64-unknown-linux-gnu", "x86_64-unknown-linux-gnu")
# What this checkout's planner advertises, as `checkout_advertised` reads it
# for the generator's fixture cases.
ADVERTISED = {"plan_read": [10, 11], "plan_write": [10, 11], "plan_default_write": 10,
              "context_version": 1, "envelope_version": 1, "conflict_version": 1}
COMPATIBILITY = {
    "kind": "ci_planner_compatibility",
    "schema_version": 1,
    "planner_version": VERSION,
    "plan_read": [10, 11],
    "plan_write": [10, 11],
    "plan_default_write": 10,
    "context_version": 1,
    "envelope_version": 1,
    "conflict_version": 1,
    "inbox_protocol": 2,
    "gate_input_policy_version": 1,
    "gate_input_policy_sha256": "22" * 32,
    "build_key_version": 1,
    "implementation_sha256": "73" * 32,
}
POSIX = os.name != "nt"
HOST = install.runner_target(platform.system(), platform.machine()) if POSIX else "x86_64-unknown-linux-gnu"


def fake_binary(version_line: str = f"ci-planner {VERSION}", compatibility: Any = COMPATIBILITY) -> bytes:
    printed = compatibility if isinstance(compatibility, str) else json.dumps(compatibility, separators=(",", ":"))
    return (f"#!/bin/sh\ncase \"$1\" in\n  --version) echo '{version_line}' ;;\n"
            f"  compatibility) [ \"$2\" = --json ] || exit 2; echo '{printed}' ;;\n  *) exit 2 ;;\nesac\n").encode()


def tar_archive(members: list[tuple[str, bytes | None, bytes]]) -> bytes:
    """`(name, data, type)`: `data` None for a directory; a link's data is its target."""
    buffer = io.BytesIO()
    with tarfile.open(fileobj=buffer, mode="w:xz", format=tarfile.PAX_FORMAT) as tar:
        for name, data, kind in members:
            info = tarfile.TarInfo(name)
            info.type = kind
            if kind in (tarfile.SYMTYPE, tarfile.LNKTYPE):
                info.linkname = (data or b"").decode()
                tar.addfile(info)
            elif kind == tarfile.DIRTYPE:
                info.mode = 0o755
                tar.addfile(info)
            else:
                info.size, info.mode = len(data or b""), 0o755
                tar.addfile(info, io.BytesIO(data or b""))
    return buffer.getvalue()


def release_tar(target: str = HOST, binary: bytes | None = None, *, root: str | None = None,
                extra: list[tuple[str, bytes | None, bytes]] = ()) -> bytes:
    root = root or f"{PACKAGE}-{target}"
    return tar_archive([
        (f"{root}/", None, tarfile.DIRTYPE),
        (f"{root}/ci-planner", binary if binary is not None else fake_binary(), tarfile.REGTYPE),
        (f"{root}/LICENSE", b"AGPL-3.0-only\n", tarfile.REGTYPE),
        (f"{root}/README.md", b"# ci-planner\n", tarfile.REGTYPE),
        *extra,
    ])


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def pin_document(archives: dict[str, bytes] | None = None) -> dict[str, Any]:
    """A valid pin; targets without archive bytes get placeholder entries."""
    archives = archives or {}
    assets = {}
    for target in install.TARGETS:
        data = archives.get(target, b"x")
        assets[target] = {"name": install.archive_name(PACKAGE, target), "size": len(data), "sha256": sha256(data)}
    return {
        "kind": "ci_planner_pin", "schema_version": 1, "package": PACKAGE, "command": "ci-planner",
        "version": VERSION, "tag": TAG, "repository": "yankeeinlondon/rusty-biscuit", "commit": COMMIT,
        "release_id": 123456, "provenance": {"name": "distribution-provenance.json", "sha256": "ab" * 32},
        "compatibility": copy.deepcopy(COMPATIBILITY), "assets": assets,
    }


class AssetServer:
    """Serves `files` (URL path to bytes) on 127.0.0.1; anything else is a 404."""

    def __init__(self, files: dict[str, bytes]) -> None:
        self.files = files
        self.requests: list[tuple[str, dict[str, str]]] = []
        server = self

        class Handler(BaseHTTPRequestHandler):
            def do_GET(self) -> None:  # noqa: N802
                server.requests.append((self.path, dict(self.headers)))
                data = server.files.get(self.path)
                if data is None:
                    self.send_error(404)
                    return
                self.send_response(200)
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)

            def log_message(self, *_: Any) -> None:
                pass

        self.httpd = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.url = f"http://127.0.0.1:{self.httpd.server_address[1]}"
        self.thread = threading.Thread(target=self.httpd.serve_forever, kwargs={"poll_interval": 0.01},
                                       daemon=True)
        self.thread.start()

    def close(self) -> None:
        if self.thread.is_alive():
            self.httpd.shutdown()
            self.httpd.server_close()


def asset_path(target: str) -> str:
    return f"/yankeeinlondon/rusty-biscuit/releases/download/{TAG}/{install.archive_name(PACKAGE, target)}"


class Workspace(unittest.TestCase):
    """A temporary install root, GitHub files, and an asset server per test."""

    def setUp(self) -> None:
        temporary = tempfile.TemporaryDirectory(prefix="setup ci planner ")
        self.addCleanup(temporary.cleanup)
        self.directory = Path(temporary.name)
        self.dest = self.directory / "tool cache"
        self.github_path = self.directory / "github_path"
        self.github_env = self.directory / "github_env"
        self.github_path.touch()
        self.github_env.touch()
        self.server = AssetServer({})
        self.addCleanup(self.server.close)

    def serve(self, data: bytes, target: str = HOST) -> dict[str, Any]:
        self.server.files[asset_path(target)] = data
        return pin_document({target: data})

    def write_pin(self, document: Any, name: str = "pin.json") -> Path:
        path = self.directory / name
        path.write_text(document if isinstance(document, str) else json.dumps(document), encoding="utf-8")
        return path

    def run_main(self, document: Any, *, target: str | None = HOST, extra_env: dict[str, str] | None = None,
                 dest: Path | None = None) -> tuple[int, str, str]:
        env = {"GITHUB_PATH": str(self.github_path), "GITHUB_ENV": str(self.github_env), **(extra_env or {})}
        argv = ["--pin", str(self.write_pin(document)), "--dest", str(dest or self.dest), "--base-url", self.server.url]
        stdout, stderr = io.StringIO(), io.StringIO()
        with redirect_stdout(stdout), redirect_stderr(stderr):
            code = install.main(argv, env, target=target)
        return code, stdout.getvalue(), stderr.getvalue()

    def install(self, document: dict[str, Any], target: str = HOST) -> Any:
        return install.install(install.validate_pin(document, "pin"), target, self.dest, base_url=self.server.url)

    def assert_refused(self, document: Any, kind: str, *, target: str | None = HOST) -> str:
        code, stdout, stderr = self.run_main(document, target=target)
        self.assertEqual(1, code, stdout)
        self.assertIn(f"setup-ci-planner: {kind}: ", stderr)
        self.assertEqual("", self.github_path.read_text(), "nothing is exported after a failure")
        self.assertEqual("", self.github_env.read_text())
        if target is not None:
            self.assertFalse((self.dest / "ci-planner" / VERSION / target).exists(), "nothing is installed after a failure")
        return stderr


@unittest.skipUnless(POSIX, "the stand-in binary is a shell script")
class InstallTests(Workspace):
    def test_control_install_exports_path_and_env(self) -> None:
        code, stdout, stderr = self.run_main(self.serve(release_tar()))
        self.assertEqual(0, code, stderr)
        binary = (self.dest / "ci-planner" / VERSION / HOST / "ci-planner").resolve()
        self.assertEqual(f"{binary.parent}\n", self.github_path.read_text())
        self.assertEqual(f"BISCUIT_CI_PLANNER={binary}\n", self.github_env.read_text())
        self.assertIn("installed at", stdout)
        self.assertEqual(["LICENSE", "README.md", "ci-planner"], sorted(p.name for p in binary.parent.iterdir()))
        self.assertTrue((binary.parent.parent / f"{HOST}.complete").is_file())
        self.assertEqual([], sorted(p.name for p in binary.parent.parent.glob(".*")), "no temporaries are left")

    def test_a_compatible_install_needs_no_rust_toolchain(self) -> None:
        # Toolchain programs that log and fail: setup must invoke none of them.
        shims = self.directory / "shims"
        shims.mkdir()
        log = self.directory / "toolchain.log"
        for tool in ("cargo", "rustc", "rustup"):
            shim = shims / tool
            shim.write_text(f"#!/bin/sh\necho {tool} \"$@\" >> '{log}'\nexit 97\n", encoding="utf-8")
            shim.chmod(0o755)
        with mock.patch.dict(os.environ, {"PATH": f"{shims}{os.pathsep}{os.environ.get('PATH', '')}"}):
            code, _, stderr = self.run_main(self.serve(release_tar()))
            self.assertEqual(0, code, stderr)
            binary = self.github_env.read_text()[len("BISCUIT_CI_PLANNER="):-1]
            printed = subprocess.run([binary, "compatibility", "--json"], capture_output=True, text=True,
                                     check=True).stdout
        self.assertFalse(log.exists(), log.read_text() if log.exists() else "")
        self.assertEqual(COMPATIBILITY, json.loads(printed))

    def test_a_complete_install_is_reused_without_downloading(self) -> None:
        document = self.serve(release_tar())
        self.assertFalse(self.install(document).reused)
        again = self.install(document)
        self.assertTrue(again.reused)
        self.assertEqual(1, len(self.server.requests))

    def test_a_crashed_install_is_removed_and_redone(self) -> None:
        document = self.serve(release_tar())
        home = self.dest / "ci-planner" / VERSION
        (home / f".{HOST}.partial-dead").mkdir(parents=True)
        (home / f".{HOST}.partial-dead" / "ci-planner").write_text("half")
        (home / f".{HOST}.download-dead").write_bytes(b"half")
        (home / HOST).mkdir()
        (home / HOST / "ci-planner").write_text("renamed but never marked complete")
        result = self.install(document)
        self.assertFalse(result.reused)
        self.assertEqual(sorted([HOST, f"{HOST}.complete"]), sorted(p.name for p in home.iterdir()))
        self.assertEqual(fake_binary(), result.binary.read_bytes())

    def test_a_tampered_complete_install_is_reinstalled(self) -> None:
        document = self.serve(release_tar())
        first = self.install(document)
        first.binary.write_bytes(fake_binary("ci-planner 9.9.9"))
        again = self.install(document)
        self.assertFalse(again.reused)
        self.assertEqual(2, len(self.server.requests))
        self.assertEqual(fake_binary(), again.binary.read_bytes())

    def test_wrong_checksum_is_refused_before_extraction(self) -> None:
        document = self.serve(release_tar())
        document["assets"][HOST]["sha256"] = "0" * 64
        self.assertIn("the pin says " + "0" * 64, self.assert_refused(document, "digest mismatch"))

    def test_wrong_size_is_refused(self) -> None:
        for delta in (1, -1):
            with self.subTest(delta=delta):
                document = self.serve(release_tar())
                document["assets"][HOST]["size"] += delta
                self.assert_refused(document, "size mismatch")

    def test_an_unavailable_asset_is_a_failure_not_a_skip(self) -> None:
        stderr = self.assert_refused(pin_document(), "asset unavailable")
        self.assertIn("HTTP 404", stderr)

    def test_an_unreachable_host_is_a_failure(self) -> None:
        self.server.close()
        stderr = self.assert_refused(pin_document(), "asset unavailable")
        self.assertIn("could not be downloaded", stderr)

    def test_an_asset_built_for_another_target_is_refused(self) -> None:
        other = next(t for t in install.TARGETS if t != HOST)
        stderr = self.assert_refused(self.serve(release_tar(root=f"{PACKAGE}-{other}")), "wrong target")
        self.assertIn(f"belongs to {other}", stderr)

    def test_version_mismatch_is_refused(self) -> None:
        stderr = self.assert_refused(self.serve(release_tar(binary=fake_binary("ci-planner 0.2.0"))),
                                     "version mismatch")
        self.assertIn("'ci-planner 0.2.0'", stderr)

    def test_compatibility_mismatch_is_refused(self) -> None:
        cases = {
            "older context": {**COMPATIBILITY, "context_version": 2},
            "another implementation": {**COMPATIBILITY, "implementation_sha256": "00" * 32},
            "a missing field": {k: v for k, v in COMPATIBILITY.items() if k != "inbox_protocol"},
            # Equal as Python values, different as JSON.
            "a boolean for a version": {**COMPATIBILITY, "build_key_version": True},
            "not JSON": "not json",
        }
        for name, report in cases.items():
            with self.subTest(name):
                self.assert_refused(self.serve(release_tar(binary=fake_binary(compatibility=report))),
                                    "compatibility mismatch")

    def test_a_binary_that_cannot_report_is_unusable(self) -> None:
        script = b"#!/bin/sh\n[ \"$1\" = --version ] && echo 'ci-planner 0.1.0' && exit 0\nexit 3\n"
        self.assert_refused(self.serve(release_tar(binary=script)), "binary unusable")

    def test_paths_with_spaces_and_quotes(self) -> None:
        dest = self.directory / "it's a \"quoted\" cache"
        code, _, stderr = self.run_main(self.serve(release_tar()), dest=dest)
        self.assertEqual(0, code, stderr)
        line = self.github_env.read_text()
        self.assertTrue(line.startswith("BISCUIT_CI_PLANNER=") and line.endswith("\n"))
        binary = line[len("BISCUIT_CI_PLANNER="):-1]
        self.assertIn("it's a \"quoted\" cache", binary)
        output = subprocess.run([binary, "--version"], capture_output=True, text=True, check=True).stdout
        self.assertEqual(f"ci-planner {VERSION}\n", output)

    def test_the_token_is_sent_and_never_printed(self) -> None:
        token = "ghs_secret-value"
        code, stdout, stderr = self.run_main(self.serve(release_tar()), extra_env={"GH_TOKEN": token})
        self.assertEqual(0, code, stderr)
        self.assertEqual(f"Bearer {token}", self.server.requests[0][1].get("Authorization"))
        self.assertNotIn(token, stdout + stderr)
        code, stdout, stderr = self.run_main(pin_document(), target=next(t for t in install.TARGETS if t != HOST),
                                             extra_env={"GH_TOKEN": token})
        self.assertEqual(1, code)
        self.assertNotIn(token, stdout + stderr)


class ArchiveTests(unittest.TestCase):
    """The member allowlist, read without running anything."""

    TARGET = "x86_64-unknown-linux-gnu"
    ROOT = f"{PACKAGE}-x86_64-unknown-linux-gnu"

    def setUp(self) -> None:
        temporary = tempfile.TemporaryDirectory(prefix="archive-")
        self.addCleanup(temporary.cleanup)
        self.directory = Path(temporary.name)

    def extract(self, data: bytes) -> list[str]:
        archive = self.directory / "asset"
        archive.write_bytes(data)
        out = self.directory / "out"
        shutil.rmtree(out, ignore_errors=True)
        out.mkdir()
        install.extract(archive, out, self.TARGET, 1 << 20)
        return sorted(p.name for p in out.iterdir())

    def refused(self, data: bytes, fragment: str) -> None:
        with self.assertRaises(SetupError) as caught:
            self.extract(data)
        self.assertEqual("archive refused", caught.exception.kind)
        self.assertIn(fragment, str(caught.exception))
        self.assertEqual([], list((self.directory / "out").iterdir()), "nothing is written from a refused archive")

    def test_control_tar_with_every_allowed_document(self) -> None:
        docs = [(f"{self.ROOT}/{name}", b"text\n", tarfile.REGTYPE)
                for name in ("SOURCE.txt", "THIRD-PARTY-NOTICES.md", "CHANGELOG.md")]
        names = self.extract(release_tar(self.TARGET, extra=docs))
        self.assertEqual(sorted(["ci-planner", "LICENSE", "README.md", "SOURCE.txt", "THIRD-PARTY-NOTICES.md",
                                 "CHANGELOG.md"]), names)

    def test_tar_refusals(self) -> None:
        root = self.ROOT
        cases = {
            "unexpected member": ([(f"{root}/install.sh", b"x", tarfile.REGTYPE)], "is not one of the expected"),
            "Windows binary name": ([(f"{root}/ci-planner.exe", b"MZ", tarfile.REGTYPE)], "is not one of the expected"),
            "traversal": ([(f"{root}/../evil", b"x", tarfile.REGTYPE)], "'..'"),
            "absolute path": ([("/etc/evil", b"x", tarfile.REGTYPE)], "absolute"),
            "symlink": ([(f"{root}/SOURCE.txt", b"/etc/passwd", tarfile.SYMTYPE)], "is a link"),
            "hardlink": ([(f"{root}/SOURCE.txt", f"{root}/LICENSE".encode(), tarfile.LNKTYPE)], "is a link"),
            "duplicate": ([(f"{root}/LICENSE", b"again", tarfile.REGTYPE)], "more than once"),
            "nested directory": ([(f"{root}/bin/", None, tarfile.DIRTYPE)], "unexpected directory"),
            "outside the root": ([("elsewhere/LICENSE", b"x", tarfile.REGTYPE)], "outside the archive root"),
            "device": ([(f"{root}/SOURCE.txt", b"", tarfile.FIFOTYPE)], "not a regular file"),
        }
        for name, (extra, fragment) in cases.items():
            with self.subTest(name):
                self.refused(release_tar(self.TARGET, extra=extra), fragment)

    def test_a_tar_without_the_binary_is_refused(self) -> None:
        self.refused(tar_archive([(f"{self.ROOT}/LICENSE", b"x", tarfile.REGTYPE)]), "has no ci-planner")

    def test_a_corrupt_archive_is_refused(self) -> None:
        self.refused(b"not an archive", "not a readable tar.xz")


class RunnerTests(unittest.TestCase):
    def test_runner_mapping(self) -> None:
        table = [
            ("Linux", "x86_64", "x86_64-unknown-linux-gnu"),
            ("Linux", "aarch64", "aarch64-unknown-linux-gnu"),
            # WSL2's guest reports Linux, whatever RUNNER_OS the Windows host set.
            ("Linux", "amd64", "x86_64-unknown-linux-gnu"),
            ("Darwin", "arm64", "aarch64-apple-darwin"),
            ("Darwin", "x86_64", "x86_64-apple-darwin"),
        ]
        for system, machine, target in table:
            with self.subTest(system=system, machine=machine):
                self.assertEqual(target, install.runner_target(system, machine))

    def test_a_windows_interpreter_has_no_asset(self) -> None:
        for machine in ("AMD64", "ARM64"):
            with self.subTest(machine=machine), self.assertRaises(SetupError) as caught:
                install.runner_target("Windows", machine)
            self.assertEqual("no Windows asset", caught.exception.kind)

    def test_unsupported_runners_are_refused(self) -> None:
        for system, machine in [("Linux", "riscv64"), ("FreeBSD", "amd64"), ("MSYS_NT-10.0", "x86_64")]:
            with self.subTest(system=system, machine=machine), self.assertRaises(SetupError) as caught:
                install.runner_target(system, machine)
            self.assertEqual("unsupported runner", caught.exception.kind)


def _remove(document: dict[str, Any], path: list[Any]) -> None:
    target = document
    for key in path[:-1]:
        target = target[key]
    del target[path[-1]]


def _set(document: dict[str, Any], path: list[Any], value: Any) -> None:
    target = document
    for key in path[:-1]:
        target = target[key]
    target[path[-1]] = value


class PinLoaderTests(Workspace):
    """The input robustness matrix: every case is a located error naming its
    field, and nothing is installed or exported."""

    LINUX = "x86_64-unknown-linux-gnu"

    def refused_at(self, document: Any, field: str) -> None:
        stderr = self.assert_refused(document, "invalid pin", target=self.LINUX)
        self.assertIn(f"pin.json: {field}: ", stderr)
        self.assertEqual([], self.server.requests, "an invalid pin downloads nothing")

    def test_control_pin_is_valid(self) -> None:
        pin = install.validate_pin(pin_document(), "pin")
        self.assertEqual(TAG, pin.tag)
        self.assertEqual(set(FOUR_TARGETS), set(pin.assets))

    def test_every_load_bearing_field(self) -> None:
        # Each field gets absent, null, a wrong type, and an empty value.
        shapes = {
            "string": [None, 7, ""],
            "integer": [None, "1", True, 0],
            "object": [None, [], "x", {}],
            "versions": [None, 10, ["10"], []],
            "sha256": [None, 7, ""],
        }
        fields = [
            (["kind"], "string"), (["package"], "string"), (["command"], "string"), (["version"], "string"),
            (["tag"], "string"), (["repository"], "string"), (["commit"], "string"),
            (["schema_version"], "integer"), (["release_id"], "integer"),
            (["provenance"], "object"), (["compatibility"], "object"), (["assets"], "object"),
            (["provenance", "sha256"], "sha256"),
            (["compatibility", "planner_version"], "string"),
            (["compatibility", "plan_read"], "versions"), (["compatibility", "plan_write"], "versions"),
            (["compatibility", "plan_default_write"], "integer"),
            (["compatibility", "context_version"], "integer"), (["compatibility", "envelope_version"], "integer"),
            (["compatibility", "conflict_version"], "integer"), (["compatibility", "inbox_protocol"], "integer"),
            (["compatibility", "gate_input_policy_version"], "integer"),
            (["compatibility", "gate_input_policy_sha256"], "sha256"),
            (["compatibility", "build_key_version"], "integer"),
            (["compatibility", "implementation_sha256"], "sha256"),
            (["assets", self.LINUX, "size"], "integer"), (["assets", self.LINUX, "sha256"], "sha256"),
        ]
        for path, shape in fields:
            name = ".".join(path)
            with self.subTest(path=name, value="absent"):
                document = pin_document()
                _remove(document, path)
                self.refused_at(document, name)
            for value in shapes[shape]:
                # An empty object is a valid shape only for the tables whose
                # keys are then required; the first missing key is named.
                if value == {} and path != ["provenance"]:
                    continue
                with self.subTest(path=name, value=value):
                    document = pin_document()
                    _set(document, path, value)
                    located = f"{name}.name" if value == {} else f"{name}[0]" if value == ["10"] else name
                    self.refused_at(document, located)

    def test_values_with_the_right_shape_but_wrong_content(self) -> None:
        shaped = [
            (["version"], "1.0", "version"),
            (["tag"], f"{PACKAGE}-v9.9.9", "tag"),
            (["repository"], "someone/fork", "repository"),
            (["commit"], "ABC", "commit"),
            (["provenance", "sha256"], "0" * 63, "provenance.sha256"),
            (["provenance", "name"], "provenance.json", "provenance.name"),
            (["compatibility", "kind"], "compatibility", "compatibility.kind"),
            (["compatibility", "planner_version"], "0.2.0", "compatibility.planner_version"),
            (["compatibility", "plan_read"], [11, 10], "compatibility.plan_read"),
            (["compatibility", "plan_write"], [12], "compatibility.plan_write"),
            (["compatibility", "plan_default_write"], 11, None),
            (["compatibility", "unexpected"], 1, "compatibility.unexpected"),
            (["assets", self.LINUX], [], f"assets.{self.LINUX}"),
            (["assets", self.LINUX, "name"], f"{PACKAGE}-x86_64-apple-darwin.tar.xz", f"assets.{self.LINUX}.name"),
            (["unexpected"], 1, "unexpected"),
            (["assets", WINDOWS], {}, f"assets.{WINDOWS}"),
        ]
        for path, value, field in shaped:
            with self.subTest(path=path, value=value):
                document = pin_document()
                _set(document, path, value)
                if field is None:  # plan_default_write = 11 is valid: 11 is written
                    install.validate_pin(document, "pin")
                    continue
                self.refused_at(document, field)
        with self.subTest("default write outside plan_write"):
            document = pin_document()
            document["compatibility"]["plan_write"] = [11]
            self.refused_at(document, "compatibility.plan_default_write")
        with self.subTest("missing target"):
            document = pin_document()
            _remove(document, ["assets", "aarch64-apple-darwin"])
            self.refused_at(document, "assets.aarch64-apple-darwin")
        with self.subTest("not an object"):
            self.refused_at([], "<document>")

    def test_duplicate_keys_and_trailing_content(self) -> None:
        text = json.dumps(pin_document())
        stderr = self.assert_refused(text[:-1] + ', "release_id": 7}', "invalid pin", target=self.LINUX)
        self.assertIn("duplicate key 'release_id'", stderr)
        stderr = self.assert_refused(text + "\n{}", "invalid pin", target=self.LINUX)
        self.assertIn("pin.json:2:1: Extra data", stderr)

    def test_a_missing_pin_is_a_visible_failure(self) -> None:
        stdout, stderr = io.StringIO(), io.StringIO()
        with redirect_stdout(stdout), redirect_stderr(stderr):
            code = install.main(["--pin", str(self.directory / "absent.json"), "--dest", str(self.dest)],
                                {"GITHUB_ACTIONS": "true"}, target=self.LINUX)
        self.assertEqual(1, code)
        self.assertIn("::error title=Set up the CI planner::invalid pin: ", stdout.getvalue())
        self.assertIn("does not exist", stderr.getvalue())
        self.assertFalse(self.dest.exists())

    def test_a_windows_interpreter_fails_before_downloading(self) -> None:
        with mock.patch.object(install.platform, "system", return_value="Windows"), \
                mock.patch.object(install.platform, "machine", return_value="AMD64"):
            self.assert_refused(pin_document(), "no Windows asset", target=None)
        self.assertEqual([], self.server.requests)


class GeneratorTests(unittest.TestCase):
    """`ci_planner_pin.py generate` and `check`, from fake provenance for the
    tagged fixture release."""

    def setUp(self) -> None:
        temporary = tempfile.TemporaryDirectory(prefix="pin generator ")
        self.addCleanup(temporary.cleanup)
        self.directory = Path(temporary.name)
        self.archives = {target: f"archive for {target}".encode() for target in FOUR_TARGETS}
        for target, data in self.archives.items():
            (self.directory / install.archive_name(PACKAGE, target)).write_bytes(data)
        self.provenance = {
            "schema_version": 1, "package": PACKAGE, "command": "ci-planner",
            "version": VERSION, "tag": TAG, "commit": COMMIT,
            "source": f"https://github.com/yankeeinlondon/rusty-biscuit/tree/{TAG}",
            "tools": {"dist": "0.34.0", "rustc": "rustc 1.91.0"},
            "targets": [{"target": t, "archive": install.archive_name(PACKAGE, t)} for t in FOUR_TARGETS],
            "assets": sorted([{"name": install.archive_name(PACKAGE, t), "size": len(data), "sha256": sha256(data)}
                              for t, data in self.archives.items()]
                             + [{"name": install.archive_name(PACKAGE, t) + ".sha256", "size": 90, "sha256": None}
                                for t in FOUR_TARGETS]
                             + [{"name": f"{PACKAGE}-installer.sh", "size": 4000, "sha256": None},
                                {"name": "sha256.sum", "size": 400, "sha256": None}], key=lambda a: a["name"]),
        }

    def provenance_bytes(self) -> bytes:
        return (json.dumps(self.provenance, indent=2, sort_keys=True) + "\n").encode()

    def release(self, provenance: bytes | None = None) -> dict[str, Any]:
        provenance = provenance if provenance is not None else self.provenance_bytes()
        assets = [{"id": 1, "name": "distribution-provenance.json", "size": len(provenance),
                   "digest": f"sha256:{sha256(provenance)}"}]
        for target, data in self.archives.items():
            assets.append({"id": 2, "name": install.archive_name(PACKAGE, target), "size": len(data),
                           "digest": f"sha256:{sha256(data)}", "state": "uploaded"})
        return {"id": 987654, "url": "https://api.github.com/repos/yankeeinlondon/rusty-biscuit/releases/987654",
                "tag_name": TAG, "draft": False, "prerelease": False, "assets": assets}

    def build(self, **changes: Any) -> dict[str, Any]:
        return ci_planner_pin.build_pin(
            changes.get("provenance", self.provenance_bytes()), changes.get("compatibility", COMPATIBILITY),
            changes.get("release", self.release()), changes.get("commit", COMMIT),
            changes.get("advertised", ADVERTISED))

    def refused(self, fragment: str, **changes: Any) -> None:
        with self.assertRaises(SetupError) as caught:
            self.build(**changes)
        self.assertEqual("invalid input", caught.exception.kind)
        self.assertIn(fragment, str(caught.exception))

    def test_control_pins_the_four_target_archive_manifest(self) -> None:
        pin = self.build()
        install.validate_pin(pin, "pin")
        self.assertEqual(987654, pin["release_id"])
        self.assertEqual(sha256(self.provenance_bytes()), pin["provenance"]["sha256"])
        self.assertEqual(list(FOUR_TARGETS), list(pin["assets"]))
        for target in FOUR_TARGETS:
            self.assertEqual({"name": f"{PACKAGE}-{target}.tar.xz", "size": len(self.archives[target]),
                              "sha256": sha256(self.archives[target])}, pin["assets"][target])
        self.assertEqual(COMPATIBILITY, pin["compatibility"])
        self.assertEqual(
            {f"{PACKAGE}-{t}.tar.xz" for t in FOUR_TARGETS} | {f"{PACKAGE}-{t}.tar.xz.sha256" for t in FOUR_TARGETS}
            | {f"{PACKAGE}-installer.sh", "sha256.sum"}, ci_planner_pin.release_asset_names())

    def test_a_windows_target_is_refused(self) -> None:
        self.provenance["targets"].append({"target": WINDOWS, "archive": f"{PACKAGE}-{WINDOWS}.zip"})
        self.refused(f"provenance: targets[4].target: is {WINDOWS}, but ci-planner ships no Windows asset")
        self.setUp()
        self.provenance["assets"].append({"name": f"{PACKAGE}-{WINDOWS}.zip", "size": 10, "sha256": "cd" * 32})
        self.refused("provenance: assets: has 'ci-planner-cli-x86_64-pc-windows-msvc.zip', but ci-planner ships "
                     "no Windows asset")
        self.setUp()
        release = self.release()
        release["assets"].append({"id": 3, "name": f"{PACKAGE}-{WINDOWS}.zip", "size": 10, "digest": "sha256:" + "cd" * 32})
        self.refused("release: assets: has 'ci-planner-cli-x86_64-pc-windows-msvc.zip'", release=release)

    def test_package_manager_channel_assets_are_refused(self) -> None:
        for name in ("ci-planner.rb", f"{PACKAGE}-npm-package.tgz", "ci_planner-0.1.0-py3-none-manylinux_2_35_x86_64.whl"):
            with self.subTest(name=name):
                self.setUp()
                self.provenance["assets"].append({"name": name, "size": 10, "sha256": "cd" * 32})
                self.refused(f"provenance: assets: has {name!r}, a package-manager channel's asset")
                release = self.release()
                release["assets"].append({"id": 3, "name": name, "size": 10, "digest": "sha256:" + "cd" * 32})
                self.setUp()
                self.refused(f"release: assets: has {name!r}, a package-manager channel's asset", release=release)

    def test_a_missing_target_is_refused(self) -> None:
        self.provenance["assets"] = [a for a in self.provenance["assets"]
                                     if a["name"] != f"{PACKAGE}-x86_64-unknown-linux-gnu.tar.xz"]
        self.refused("provenance: assets: has no 'ci-planner-cli-x86_64-unknown-linux-gnu.tar.xz'")
        self.setUp()
        self.provenance["targets"].pop()
        self.refused("provenance: targets: must be exactly")
        self.setUp()
        release = self.release()
        release["assets"] = [a for a in release["assets"] if a["name"] != f"{PACKAGE}-aarch64-apple-darwin.tar.xz"]
        self.refused("release: assets: has no 'ci-planner-cli-aarch64-apple-darwin.tar.xz'", release=release)

    def test_a_tag_mismatch_is_refused(self) -> None:
        release = self.release()
        release["tag_name"] = f"{PACKAGE}-v0.2.0"
        self.refused("release: tag_name", release=release)
        self.provenance["tag"] = f"{PACKAGE}-v0.2.0"
        self.refused("provenance: tag")

    def test_a_commit_mismatch_is_refused(self) -> None:
        self.refused("provenance: commit: must be", commit="f" * 40)
        self.refused("--commit: <document>: must be a 40-hex commit", commit="HEAD")

    def test_a_checksum_mismatch_is_refused(self) -> None:
        index = next(i for i, a in enumerate(self.release()["assets"]) if a["name"].endswith("x86_64-apple-darwin.tar.xz"))
        release = self.release()
        release["assets"][index]["digest"] = "sha256:" + "0" * 64
        self.refused(f"release: assets[{index}].digest: must be", release=release)
        release = self.release()
        release["assets"][index]["size"] += 1
        self.refused(f"release: assets[{index}].size", release=release)
        # The provenance file must be the Release's own provenance asset.
        edited = self.provenance_bytes().replace(b'"rustc 1.91.0"', b'"rustc 1.91.1"')
        self.refused("release: assets[0].digest", provenance=edited, release=self.release())

    def test_a_compatibility_mismatch_is_refused(self) -> None:
        self.refused("compatibility: planner_version: must be '0.1.0'",
                     compatibility={**COMPATIBILITY, "planner_version": "0.2.0"})
        self.refused("compatibility: kind", compatibility={**COMPATIBILITY, "kind": "compatibility"})
        self.refused("compatibility: <document>: must be an object", compatibility="not a report")
        for field, value in (("plan_read", [10, 11, 12]), ("plan_write", [10]), ("plan_default_write", 11),
                             ("context_version", 2), ("envelope_version", 2), ("conflict_version", 2)):
            with self.subTest(field=field):
                self.refused(f"compatibility: {field}: is {json.dumps(value, separators=(',', ':'))}, but this "
                             "checkout's planner advertises",
                             compatibility={**COMPATIBILITY, field: value})

    def test_repository_and_publication_state(self) -> None:
        release = self.release()
        release["url"] = "https://api.github.com/repos/someone/fork/releases/987654"
        self.refused("release: url", release=release)
        release = self.release()
        release["draft"] = True
        self.refused("release: draft", release=release)
        self.provenance["source"] = "https://github.com/someone/fork/tree/" + TAG
        self.refused("provenance: source")

    def write_inputs(self, compatibility: str | None = None) -> list[str]:
        (self.directory / "provenance.json").write_bytes(self.provenance_bytes())
        (self.directory / "compatibility.json").write_text(
            compatibility if compatibility is not None else json.dumps(COMPATIBILITY) + "\n")
        (self.directory / "release.json").write_text(json.dumps(self.release()))
        return ["generate", "--provenance", str(self.directory / "provenance.json"),
                "--compatibility", str(self.directory / "compatibility.json"),
                "--release", str(self.directory / "release.json"), "--commit", COMMIT,
                "--archives", str(self.directory)]

    def test_round_trip_through_the_command_line(self) -> None:
        out = self.directory / "out dir" / "ci-planner-pin.json"
        argv = [*self.write_inputs(), "--out", str(out)]
        with redirect_stdout(io.StringIO()):
            self.assertEqual(0, ci_planner_pin.main(argv, ADVERTISED))
            first = out.read_bytes()
            self.assertEqual(0, ci_planner_pin.main(["check", str(out)]))
            self.assertEqual(0, ci_planner_pin.main(argv, ADVERTISED))
        self.assertEqual(first, out.read_bytes())
        self.assertTrue(first.endswith(b"}\n"))
        self.assertEqual(first.decode(), ci_planner_pin.render(json.loads(first)))
        archive = self.directory / install.archive_name(PACKAGE, "aarch64-unknown-linux-gnu")
        original = archive.read_bytes()
        with redirect_stderr(io.StringIO()) as stderr:
            archive.write_bytes(b"x" * len(original))
            self.assertEqual(2, ci_planner_pin.main(argv, ADVERTISED))
            archive.write_bytes(original[:-1])
            self.assertEqual(2, ci_planner_pin.main(argv, ADVERTISED))
            archive.unlink()
            self.assertEqual(2, ci_planner_pin.main(argv, ADVERTISED))
        for message in ("digest mismatch", "size mismatch", "asset unavailable"):
            self.assertIn(message, stderr.getvalue())
        self.assertEqual(first, out.read_bytes())

    def test_a_compatibility_report_that_does_not_parse_exits_two(self) -> None:
        out = self.directory / "pin.json"
        for text, fragment in (('{"kind": "ci_planner_compatibility", "kind": "x"}', "duplicate key 'kind'"),
                               ("", "Expecting value"), ("{} trailing", "Extra data")):
            with self.subTest(text=text):
                stderr = io.StringIO()
                with redirect_stderr(stderr):
                    code = ci_planner_pin.main([*self.write_inputs(text), "--out", str(out)], ADVERTISED)
                self.assertEqual(2, code)
                self.assertIn(fragment, stderr.getvalue())
                self.assertFalse(out.exists())
        with redirect_stderr(io.StringIO()):
            self.assertEqual(2, ci_planner_pin.main(["check", str(self.directory / "absent.json")]))


class DriftTests(unittest.TestCase):
    """The installer's constants are `scripts/ci/distribution.py`'s, read
    from its source (it needs PyYAML and semver to import), and the
    generator's advertised generations are this checkout's."""

    def distribution_names(self) -> dict[str, Any]:
        tree = ast.parse((HERE / "distribution.py").read_text(encoding="utf-8"))
        names: dict[str, Any] = {}
        wanted = {"TARGETS", "MSVC_TARGET", "PACKAGE_TARGETS", "ROSTER", "ASSETS_ONLY", "CANONICAL_REPOSITORY",
                  "PROVENANCE_NAME"}
        for node in tree.body:
            target = node.targets[0] if isinstance(node, ast.Assign) else getattr(node, "target", None)
            if isinstance(target, ast.Name) and target.id in wanted and node.value is not None:
                names[target.id] = eval(compile(ast.Expression(node.value), "distribution.py", "eval"), {}, names)
            if isinstance(node, ast.FunctionDef) and node.name == "archive_name":
                exec(compile(ast.Module([node], []), "distribution.py", "exec"), {}, names)
        return names

    def test_targets_archive_names_and_repository_match_distribution(self) -> None:
        names = self.distribution_names()
        self.assertEqual(tuple(names["PACKAGE_TARGETS"][PACKAGE]), install.TARGETS)
        self.assertEqual(FOUR_TARGETS, install.TARGETS)
        self.assertNotIn(names["MSVC_TARGET"], install.TARGETS)
        self.assertEqual(names["ROSTER"][PACKAGE], install.COMMAND)
        self.assertIn(PACKAGE, names["ASSETS_ONLY"])
        self.assertEqual(names["CANONICAL_REPOSITORY"], install.REPOSITORY)
        self.assertEqual(names["PROVENANCE_NAME"], install.PROVENANCE_NAME)
        for target in install.TARGETS:
            self.assertEqual(names["archive_name"](PACKAGE, target), install.archive_name(PACKAGE, target))

    def test_the_checkout_advertises_readable_generations(self) -> None:
        advertised = ci_planner_pin.checkout_advertised()
        self.assertEqual(set(ci_planner_pin.ADVERTISED_FIELDS), set(advertised))
        fields = install.Fields("checkout", "invalid input")
        report = {**COMPATIBILITY, **advertised}
        install.validate_compatibility(report, fields, "", VERSION)

    def test_an_unreadable_generation_table_is_an_error(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            table = Path(temporary) / "contracts.rs"
            table.write_text('Generation { kind: "plan_context", version: 1, },\n', encoding="utf-8")
            with self.assertRaises(SetupError) as caught:
                ci_planner_pin.checkout_advertised(generation_table=table)
        self.assertIn("'ci_planning_context' 0 times", str(caught.exception))


class ActionTests(unittest.TestCase):
    """The composite action: no third-party steps, and its one run block
    resolves the default pin beside the action, fails visibly without it, and
    refuses a Windows runner."""

    def run_block(self) -> str:
        lines = (ACTION_DIR / "action.yml").read_text(encoding="utf-8").splitlines()
        start = next(i for i, line in enumerate(lines) if line.strip() == "run: |") + 1
        indent = len(lines[start]) - len(lines[start].lstrip())
        block = []
        for line in lines[start:]:
            if line.strip() and len(line) - len(line.lstrip()) < indent:
                break
            block.append(line[indent:])
        return "\n".join(block) + "\n"

    def run_action(self, runner_os: str) -> tuple[subprocess.CompletedProcess[str], Path]:
        require_tools("bash", enforced_by=COMPANION_STEP)
        temporary = tempfile.TemporaryDirectory(prefix="checkout ")
        self.addCleanup(temporary.cleanup)
        action = Path(temporary.name) / "current" / ".github" / "actions" / "setup-ci-planner"
        action.mkdir(parents=True)
        shutil.copy(ACTION_DIR / "install.py", action / "install.py")
        cache = Path(temporary.name) / "cache"
        env = {**os.environ, "ACTION_PATH": str(action), "PIN": "", "GH_TOKEN": "",
               "RUNNER_TOOL_CACHE": str(cache), "RUNNER_OS": runner_os}
        completed = subprocess.run(["bash", "-c", self.run_block()], env=env, capture_output=True, text=True,
                                   check=False)
        return completed, cache

    def test_the_action_uses_no_other_action(self) -> None:
        text = (ACTION_DIR / "action.yml").read_text(encoding="utf-8")
        self.assertIn("using: composite", text)
        self.assertNotIn("uses:", text)
        self.assertEqual(1, text.count("run: |"))

    @unittest.skipUnless(POSIX, "the run block resolves the POSIX python3")
    def test_the_default_pin_is_the_checkouts_and_its_absence_fails(self) -> None:
        completed, cache = self.run_action("Linux")
        self.assertEqual(1, completed.returncode, completed.stdout)
        self.assertIn("invalid pin: ", completed.stderr)
        self.assertIn(str(Path("current", ".github", "actions", "setup-ci-planner", "..", "..", "ci",
                               "ci-planner-pin.json")), completed.stderr)
        self.assertFalse(cache.exists())

    def test_a_windows_runner_fails_with_no_windows_asset(self) -> None:
        completed, cache = self.run_action("Windows")
        self.assertEqual(1, completed.returncode, completed.stdout)
        self.assertIn("setup-ci-planner: no Windows asset: ", completed.stderr)
        self.assertIn("::error title=Set up the CI planner::no Windows asset", completed.stdout)
        self.assertFalse(cache.exists())


if __name__ == "__main__":
    unittest.main(verbosity=2)
