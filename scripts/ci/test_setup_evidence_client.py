#!/usr/bin/env python3
"""The setup-evidence-client action: its installer, its pin, and the pin generator.

Release assets are served from `127.0.0.1` by an in-process HTTP server; the
archives are built here and hold a small shell script standing in for the
binary, which prints the `--version` and `compatibility` the test chooses.
Tests that run that script need a POSIX shell, so they are not run on
native Windows; this suite's environment is `ubuntu-latest`.
"""

from __future__ import annotations

import ast
import copy
import hashlib
import importlib.util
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
import zipfile
from contextlib import redirect_stderr, redirect_stdout
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import evidence_client_pin  # noqa: E402
from tool_guard import require_tools  # noqa: E402

COMPANION_STEP = "`_package-ci.yml`'s companion-suite step, which sets BISCUIT_REQUIRE_BASH"

install = evidence_client_pin.install
SetupError = install.SetupError
ROOT = HERE.parents[1]
ACTION_DIR = ROOT / ".github" / "actions" / "setup-evidence-client"
VERSION = "0.1.0"
TAG = f"evidence-client-cli-v{VERSION}"
COMMIT = "0123456789abcdef0123456789abcdef01234567"
COMPATIBILITY = {
    "kind": "compatibility",
    "schema_version": 1,
    "client_version": VERSION,
    "existing": {"collection": 3, "resolved-plan": 7},
    "introduced": {"coverage-anchor": 1},
}
POSIX = os.name != "nt"
HOST = install.runner_target(platform.system(), platform.machine()) if POSIX else "x86_64-unknown-linux-gnu"


def fake_binary(version_line: str = f"evidence-client {VERSION}", compatibility: Any = COMPATIBILITY) -> bytes:
    printed = compatibility if isinstance(compatibility, str) else json.dumps(compatibility)
    return (f"#!/bin/sh\ncase \"$1\" in\n  --version) echo '{version_line}' ;;\n"
            f"  compatibility) echo '{printed}' ;;\n  *) exit 2 ;;\nesac\n").encode()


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
    root = root or f"evidence-client-cli-{target}"
    return tar_archive([
        (f"{root}/", None, tarfile.DIRTYPE),
        (f"{root}/{install.binary_name(target)}", binary if binary is not None else fake_binary(), tarfile.REGTYPE),
        (f"{root}/LICENSE", b"AGPL-3.0-only\n", tarfile.REGTYPE),
        (f"{root}/README.md", b"# evidence-client\n", tarfile.REGTYPE),
        *extra,
    ])


def zip_archive(members: list[tuple[str, bytes, int]]) -> bytes:
    """`(name, data, unix mode)`."""
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, "w") as bundle:
        for name, data, mode in members:
            info = zipfile.ZipInfo(name)
            info.external_attr = mode << 16
            bundle.writestr(info, data)
    return buffer.getvalue()


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def pin_document(archives: dict[str, bytes] | None = None) -> dict[str, Any]:
    """A valid pin; targets without archive bytes get placeholder entries."""
    archives = archives or {}
    assets = {}
    for target in install.TARGETS:
        data = archives.get(target, b"x")
        assets[target] = {"name": install.archive_name("evidence-client-cli", target), "size": len(data),
                          "sha256": sha256(data)}
    return {
        "kind": "evidence_client_pin", "schema_version": 1, "package": "evidence-client-cli",
        "command": "evidence-client", "version": VERSION, "tag": TAG,
        "repository": "yankeeinlondon/rusty-biscuit", "commit": COMMIT, "release_id": 123456,
        "provenance": {"name": "distribution-provenance.json", "sha256": "ab" * 32},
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
    return f"/yankeeinlondon/rusty-biscuit/releases/download/{TAG}/{install.archive_name('evidence-client-cli', target)}"


class Workspace(unittest.TestCase):
    """A temporary install root, GitHub files, and an asset server per test."""

    def setUp(self) -> None:
        temporary = tempfile.TemporaryDirectory(prefix="setup evidence client ")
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

    def run_main(self, document: Any, *, target: str = HOST, extra_env: dict[str, str] | None = None,
                 dest: Path | None = None) -> tuple[int, str, str]:
        env = {"GITHUB_PATH": str(self.github_path), "GITHUB_ENV": str(self.github_env), **(extra_env or {})}
        argv = ["--pin", str(self.write_pin(document)), "--dest", str(dest or self.dest), "--base-url", self.server.url]
        stdout, stderr = io.StringIO(), io.StringIO()
        with redirect_stdout(stdout), redirect_stderr(stderr):
            code = install.main(argv, env, target=target)
        return code, stdout.getvalue(), stderr.getvalue()

    def install(self, document: dict[str, Any], target: str = HOST) -> Any:
        return install.install(install.validate_pin(document, "pin"), target, self.dest, base_url=self.server.url)

    def assert_refused(self, document: Any, kind: str, *, target: str = HOST) -> str:
        code, stdout, stderr = self.run_main(document, target=target)
        self.assertEqual(1, code, stdout)
        self.assertIn(f"setup-evidence-client: {kind}: ", stderr)
        self.assertEqual("", self.github_path.read_text(), "nothing is exported after a failure")
        self.assertEqual("", self.github_env.read_text())
        final = self.dest / "evidence-client" / VERSION / target
        self.assertFalse(final.exists(), "nothing is installed after a failure")
        return stderr


@unittest.skipUnless(POSIX, "the stand-in binary is a shell script")
class InstallTests(Workspace):
    def test_control_install_exports_path_and_env(self) -> None:
        code, stdout, stderr = self.run_main(self.serve(release_tar()))
        self.assertEqual(0, code, stderr)
        binary = (self.dest / "evidence-client" / VERSION / HOST / "evidence-client").resolve()
        self.assertEqual(f"{binary.parent}\n", self.github_path.read_text())
        self.assertEqual(f"BISCUIT_EVIDENCE_CLIENT={binary}\n", self.github_env.read_text())
        self.assertIn("installed at", stdout)
        self.assertEqual(["LICENSE", "README.md", "evidence-client"], sorted(p.name for p in binary.parent.iterdir()))
        self.assertTrue((binary.parent.parent / f"{HOST}.complete").is_file())
        self.assertEqual([], sorted(p.name for p in binary.parent.parent.glob(".*")), "no temporaries are left")

    def test_a_complete_install_is_reused_without_downloading(self) -> None:
        document = self.serve(release_tar())
        self.assertFalse(self.install(document).reused)
        again = self.install(document)
        self.assertTrue(again.reused)
        self.assertEqual(1, len(self.server.requests))

    def test_a_crashed_install_is_removed_and_redone(self) -> None:
        document = self.serve(release_tar())
        home = self.dest / "evidence-client" / VERSION
        (home / f".{HOST}.partial-dead").mkdir(parents=True)
        (home / f".{HOST}.partial-dead" / "evidence-client").write_text("half")
        (home / f".{HOST}.download-dead").write_bytes(b"half")
        (home / HOST).mkdir()
        (home / HOST / "evidence-client").write_text("renamed but never marked complete")
        result = self.install(document)
        self.assertFalse(result.reused)
        self.assertEqual(sorted([HOST, f"{HOST}.complete"]), sorted(p.name for p in home.iterdir()))
        self.assertEqual(fake_binary(), result.binary.read_bytes())

    def test_a_tampered_complete_install_is_reinstalled(self) -> None:
        document = self.serve(release_tar())
        first = self.install(document)
        first.binary.write_bytes(fake_binary("evidence-client 9.9.9"))
        again = self.install(document)
        self.assertFalse(again.reused)
        self.assertEqual(2, len(self.server.requests))
        self.assertEqual(fake_binary(), again.binary.read_bytes())

    def test_wrong_digest_is_refused_before_extraction(self) -> None:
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
        other = next(t for t in install.TARGETS if t != HOST and not t.endswith("msvc"))
        stderr = self.assert_refused(self.serve(release_tar(root=f"evidence-client-cli-{other}")), "wrong target")
        self.assertIn(f"belongs to {other}", stderr)

    def test_version_mismatch_is_refused(self) -> None:
        stderr = self.assert_refused(self.serve(release_tar(binary=fake_binary("evidence-client 0.2.0"))),
                                     "version mismatch")
        self.assertIn("'evidence-client 0.2.0'", stderr)

    def test_compatibility_mismatch_is_refused(self) -> None:
        older = {**COMPATIBILITY, "existing": {"collection": 2, "resolved-plan": 7}}
        self.assert_refused(self.serve(release_tar(binary=fake_binary(compatibility=older))), "compatibility mismatch")
        self.assert_refused(self.serve(release_tar(binary=fake_binary(compatibility="not json"))),
                            "compatibility mismatch")

    def test_paths_with_spaces_and_quotes(self) -> None:
        dest = self.directory / "it's a \"quoted\" cache"
        code, _, stderr = self.run_main(self.serve(release_tar()), dest=dest)
        self.assertEqual(0, code, stderr)
        line = self.github_env.read_text()
        self.assertTrue(line.startswith("BISCUIT_EVIDENCE_CLIENT=") and line.endswith("\n"))
        binary = line[len("BISCUIT_EVIDENCE_CLIENT="):-1]
        self.assertIn("it's a \"quoted\" cache", binary)
        output = subprocess.run([binary, "--version"], capture_output=True, text=True, check=True).stdout
        self.assertEqual(f"evidence-client {VERSION}\n", output)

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

    def setUp(self) -> None:
        temporary = tempfile.TemporaryDirectory(prefix="archive-")
        self.addCleanup(temporary.cleanup)
        self.directory = Path(temporary.name)

    def extract(self, data: bytes, target: str = "x86_64-unknown-linux-gnu") -> list[str]:
        archive = self.directory / "asset"
        archive.write_bytes(data)
        out = self.directory / "out"
        shutil.rmtree(out, ignore_errors=True)
        out.mkdir()
        install.extract(archive, out, target, 1 << 20)
        return sorted(p.name for p in out.iterdir())

    def refused(self, data: bytes, fragment: str, target: str = "x86_64-unknown-linux-gnu",
                kind: str = "archive refused") -> None:
        with self.assertRaises(SetupError) as caught:
            self.extract(data, target)
        self.assertEqual(kind, caught.exception.kind)
        self.assertIn(fragment, str(caught.exception))
        self.assertEqual([], list((self.directory / "out").iterdir()), "nothing is written from a refused archive")

    def test_control_tar_with_every_allowed_document(self) -> None:
        root = "evidence-client-cli-x86_64-unknown-linux-gnu"
        docs = [(f"{root}/{name}", b"text\n", tarfile.REGTYPE)
                for name in ("SOURCE.txt", "THIRD-PARTY-NOTICES.md", "CHANGELOG.md")]
        names = self.extract(release_tar("x86_64-unknown-linux-gnu", extra=docs))
        self.assertEqual(sorted(["evidence-client", "LICENSE", "README.md", "SOURCE.txt",
                                 "THIRD-PARTY-NOTICES.md", "CHANGELOG.md"]), names)

    def test_tar_refusals(self) -> None:
        root = "evidence-client-cli-x86_64-unknown-linux-gnu"
        cases = {
            "unexpected member": ([(f"{root}/install.sh", b"x", tarfile.REGTYPE)], "is not one of the expected"),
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
                self.refused(release_tar("x86_64-unknown-linux-gnu", extra=extra), fragment)

    def test_a_tar_without_the_binary_is_refused(self) -> None:
        root = "evidence-client-cli-x86_64-unknown-linux-gnu"
        self.refused(tar_archive([(f"{root}/LICENSE", b"x", tarfile.REGTYPE)]), "has no evidence-client")

    def test_a_corrupt_archive_is_refused(self) -> None:
        self.refused(b"not an archive", "not a readable tar.xz")

    def test_zip_layouts(self) -> None:
        target = "x86_64-pc-windows-msvc"
        root = f"evidence-client-cli-{target}"
        flat = zip_archive([("evidence-client.exe", b"MZ", 0o100755), ("LICENSE", b"x", 0o100644)])
        self.assertEqual(["LICENSE", "evidence-client.exe"], self.extract(flat, target))
        rooted = zip_archive([(f"{root}/", b"", 0o040755), (f"{root}/evidence-client.exe", b"MZ", 0o100755)])
        self.assertEqual(["evidence-client.exe"], self.extract(rooted, target))

    def test_zip_refusals(self) -> None:
        target = "x86_64-pc-windows-msvc"
        root = f"evidence-client-cli-{target}"
        binary = (f"{root}/evidence-client.exe", b"MZ", 0o100755)
        cases = {
            "mixed layout": ([binary, ("LICENSE", b"x", 0o100644)], "mixes members"),
            "symlink": ([binary, (f"{root}/LICENSE", b"C:/Windows", 0o120777)], "is a symlink"),
            "traversal": ([binary, (f"{root}/../evil.exe", b"MZ", 0o100755)], "'..'"),
            "backslash": ([("..\\evil.exe", b"MZ", 0o100755)], "non-POSIX"),
            "unexpected member": ([binary, (f"{root}/evil.dll", b"MZ", 0o100755)], "is not one of the expected"),
            "Unix binary name": ([(f"{root}/evidence-client", b"x", 0o100755)], "is not one of the expected"),
        }
        for name, (members, fragment) in cases.items():
            with self.subTest(name):
                self.refused(zip_archive(members), fragment, target)


class RunnerTests(unittest.TestCase):
    def test_runner_mapping(self) -> None:
        table = [
            ("Linux", "x86_64", "x86_64-unknown-linux-gnu"),
            ("Linux", "aarch64", "aarch64-unknown-linux-gnu"),
            # WSL2's guest reports Linux, whatever RUNNER_OS the Windows host set.
            ("Linux", "amd64", "x86_64-unknown-linux-gnu"),
            ("Darwin", "arm64", "aarch64-apple-darwin"),
            ("Darwin", "x86_64", "x86_64-apple-darwin"),
            ("Windows", "AMD64", "x86_64-pc-windows-msvc"),
        ]
        for system, machine, target in table:
            with self.subTest(system=system, machine=machine):
                self.assertEqual(target, install.runner_target(system, machine))

    def test_unsupported_runners_are_refused(self) -> None:
        for system, machine in [("Windows", "ARM64"), ("Linux", "riscv64"), ("FreeBSD", "amd64"),
                                ("MSYS_NT-10.0", "x86_64")]:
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
        self.assertEqual(set(install.TARGETS), set(pin.assets))

    def test_every_load_bearing_field(self) -> None:
        # (path, a representative value of the field's validator's walk)
        walks = {
            "string": [["package"], ["kind"]],
            "integer": [["release_id"], ["schema_version"]],
            "object": [["provenance"], ["compatibility"], ["assets"]],
        }
        bad = {"string": [None, 7, ""], "integer": [None, "1", True, 0], "object": [None, [], "x"]}
        # One full walk per validator, then one invalid shape per other field sharing it.
        for validator, paths in walks.items():
            for index, path in enumerate(paths):
                for value in bad[validator] if index == 0 else bad[validator][:1]:
                    with self.subTest(path=path, value=value):
                        document = pin_document()
                        _set(document, path, value)
                        self.refused_at(document, ".".join(path))
                with self.subTest(path=path, value="absent"):
                    document = pin_document()
                    _remove(document, path)
                    self.refused_at(document, ".".join(path))
        shaped = [
            (["version"], "1.0", "version"),
            (["tag"], "evidence-client-cli-v9.9.9", "tag"),
            (["repository"], "someone/fork", "repository"),
            (["commit"], "ABC", "commit"),
            (["provenance", "sha256"], "0" * 63, "provenance.sha256"),
            (["provenance", "name"], "provenance.json", "provenance.name"),
            (["compatibility", "client_version"], "0.2.0", "compatibility.client_version"),
            (["compatibility", "existing"], {}, "compatibility.existing"),
            (["compatibility", "existing", "collection"], "3", "compatibility.existing.collection"),
            (["compatibility", "introduced", "coverage-anchor"], None, "compatibility.introduced.coverage-anchor"),
            (["assets", self.LINUX], [], f"assets.{self.LINUX}"),
            (["assets", self.LINUX, "name"], "evidence-client-cli-x86_64-apple-darwin.tar.xz",
             f"assets.{self.LINUX}.name"),
            (["assets", self.LINUX, "size"], 0, f"assets.{self.LINUX}.size"),
            (["assets", self.LINUX, "sha256"], None, f"assets.{self.LINUX}.sha256"),
            (["unexpected"], 1, "unexpected"),
            (["assets", "x86_64-unknown-linux-musl"], {}, "assets.x86_64-unknown-linux-musl"),
        ]
        for path, value, field in shaped:
            with self.subTest(path=path, value=value):
                document = pin_document()
                _set(document, path, value)
                self.refused_at(document, field)
        with self.subTest("missing target"):
            document = pin_document()
            _remove(document, ["assets", "x86_64-pc-windows-msvc"])
            self.refused_at(document, "assets.x86_64-pc-windows-msvc")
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
        self.assertIn("::error title=Set up the evidence client::invalid pin: ", stdout.getvalue())
        self.assertIn("does not exist", stderr.getvalue())
        self.assertFalse(self.dest.exists())


class GeneratorTests(unittest.TestCase):
    """`evidence_client_pin.py generate` and `check`."""

    def setUp(self) -> None:
        temporary = tempfile.TemporaryDirectory(prefix="pin generator ")
        self.addCleanup(temporary.cleanup)
        self.directory = Path(temporary.name)
        self.archives = {target: f"archive for {target}".encode() for target in install.TARGETS}
        for target, data in self.archives.items():
            (self.directory / install.archive_name(install.PACKAGE, target)).write_bytes(data)
        self.provenance = {
            "schema_version": 1, "package": "evidence-client-cli", "command": "evidence-client",
            "version": VERSION, "tag": TAG, "commit": COMMIT,
            "source": f"https://github.com/yankeeinlondon/rusty-biscuit/tree/{TAG}",
            "tools": {"dist": "0.34.0", "rustc": "rustc 1.91.0"},
            "targets": [{"target": t, "archive": install.archive_name("evidence-client-cli", t)}
                        for t in install.TARGETS],
            "assets": [{"name": install.archive_name("evidence-client-cli", t), "size": len(data),
                        "sha256": sha256(data)} for t, data in self.archives.items()]
                      + [{"name": "sha256.sum", "size": 10, "sha256": None}],
        }

    def provenance_bytes(self) -> bytes:
        return (json.dumps(self.provenance, indent=2, sort_keys=True) + "\n").encode()

    def release(self, provenance: bytes | None = None) -> dict[str, Any]:
        provenance = provenance if provenance is not None else self.provenance_bytes()
        assets = [{"id": 1, "name": "distribution-provenance.json", "size": len(provenance),
                   "digest": f"sha256:{sha256(provenance)}"}]
        for target, data in self.archives.items():
            assets.append({"id": 2, "name": install.archive_name("evidence-client-cli", target), "size": len(data),
                           "digest": f"sha256:{sha256(data)}", "state": "uploaded"})
        return {"id": 987654, "url": "https://api.github.com/repos/yankeeinlondon/rusty-biscuit/releases/987654",
                "tag_name": TAG, "draft": False, "prerelease": False, "assets": assets}

    def build(self, **changes: Any) -> dict[str, Any]:
        return evidence_client_pin.build_pin(
            changes.get("provenance", self.provenance_bytes()), changes.get("compatibility", COMPATIBILITY),
            changes.get("release", self.release()), changes.get("commit", COMMIT))

    def refused(self, fragment: str, **changes: Any) -> None:
        with self.assertRaises(SetupError) as caught:
            self.build(**changes)
        self.assertIn(fragment, str(caught.exception))

    def test_control(self) -> None:
        pin = self.build()
        install.validate_pin(pin, "pin")
        self.assertEqual(987654, pin["release_id"])
        self.assertEqual(sha256(self.provenance_bytes()), pin["provenance"]["sha256"])
        self.assertEqual(sha256(self.archives["x86_64-pc-windows-msvc"]), pin["assets"]["x86_64-pc-windows-msvc"]["sha256"])
        self.assertEqual(COMPATIBILITY, pin["compatibility"])

    def test_provenance_and_release_digests_must_agree(self) -> None:
        release = self.release()
        release["assets"][2]["digest"] = "sha256:" + "0" * 64
        self.refused("assets[2].digest: must be", release=release)
        release = self.release()
        release["assets"][2]["size"] += 1
        self.refused("assets[2].size", release=release)
        # The provenance file must be the Release's own provenance asset.
        edited = self.provenance_bytes().replace(b'"rustc 1.91.0"', b'"rustc 1.91.1"')
        self.refused("release: assets[0].digest", provenance=edited, release=self.release())

    def test_every_target_is_required(self) -> None:
        del self.provenance["assets"][4]
        self.refused("provenance: assets: has no 'evidence-client-cli-x86_64-pc-windows-msvc.zip'")
        self.setUp()
        self.provenance["targets"].pop()
        self.refused("provenance: targets: must be exactly")
        self.setUp()
        release = self.release()
        del release["assets"][5]
        self.refused("release: assets: has no 'evidence-client-cli-x86_64-pc-windows-msvc.zip'", release=release)

    def test_version_tag_and_commit_must_agree(self) -> None:
        self.refused("compatibility: client_version: must be '0.1.0'",
                     compatibility={**COMPATIBILITY, "client_version": "0.2.0"})
        release = self.release()
        release["tag_name"] = "evidence-client-cli-v0.2.0"
        self.refused("release: tag_name", release=release)
        self.refused("provenance: commit: must be", commit="f" * 40)
        self.provenance["tag"] = "evidence-client-cli-v0.2.0"
        self.refused("provenance: tag")

    def test_repository_and_publication_state(self) -> None:
        release = self.release()
        release["url"] = "https://api.github.com/repos/someone/fork/releases/987654"
        self.refused("release: url", release=release)
        release = self.release()
        release["draft"] = True
        self.refused("release: draft", release=release)
        self.provenance["source"] = "https://github.com/someone/fork/tree/" + TAG
        self.refused("provenance: source")

    def test_round_trip_through_the_command_line(self) -> None:
        (self.directory / "provenance.json").write_bytes(self.provenance_bytes())
        (self.directory / "compatibility.json").write_text(json.dumps(COMPATIBILITY) + "\n")
        (self.directory / "release.json").write_text(json.dumps(self.release()))
        out = self.directory / "out dir" / "evidence-client-pin.json"
        argv = ["generate", "--provenance", str(self.directory / "provenance.json"),
                "--compatibility", str(self.directory / "compatibility.json"),
                "--release", str(self.directory / "release.json"), "--commit", COMMIT,
                "--archives", str(self.directory), "--out", str(out)]
        with redirect_stdout(io.StringIO()):
            self.assertEqual(0, evidence_client_pin.main(argv))
            first = out.read_bytes()
            self.assertEqual(0, evidence_client_pin.main(["check", str(out)]))
            self.assertEqual(0, evidence_client_pin.main(argv))
        self.assertEqual(first, out.read_bytes())
        self.assertTrue(first.endswith(b"}\n"))
        self.assertEqual(first.decode(), evidence_client_pin.render(json.loads(first)))
        archive = self.directory / install.archive_name(install.PACKAGE, "x86_64-pc-windows-msvc")
        original = archive.read_bytes()
        with redirect_stderr(io.StringIO()) as stderr:
            archive.write_bytes(b"x" * len(original))
            self.assertEqual(2, evidence_client_pin.main(argv))
            archive.write_bytes(original[:-1])
            self.assertEqual(2, evidence_client_pin.main(argv))
            archive.unlink()
            self.assertEqual(2, evidence_client_pin.main(argv))
        for message in ("digest mismatch", "size mismatch", "asset unavailable"):
            self.assertIn(message, stderr.getvalue())
        self.assertEqual(first, out.read_bytes())

    def test_invalid_input_exits_two(self) -> None:
        (self.directory / "provenance.json").write_bytes(self.provenance_bytes())
        (self.directory / "compatibility.json").write_text('{"kind": "compatibility", "kind": "x"}')
        (self.directory / "release.json").write_text(json.dumps(self.release()))
        out = self.directory / "pin.json"
        stderr = io.StringIO()
        with redirect_stderr(stderr):
            code = evidence_client_pin.main([
                "generate", "--provenance", str(self.directory / "provenance.json"),
                "--compatibility", str(self.directory / "compatibility.json"),
                "--release", str(self.directory / "release.json"), "--commit", COMMIT,
                "--archives", str(self.directory), "--out", str(out)])
            self.assertEqual(2, evidence_client_pin.main(["check", str(self.directory / "absent.json")]))
        self.assertEqual(2, code)
        self.assertIn("duplicate key 'kind'", stderr.getvalue())
        self.assertFalse(out.exists())


class DriftTests(unittest.TestCase):
    """The installer's constants are `scripts/ci/distribution.py`'s, read
    from its source (it needs PyYAML and semver to import)."""

    def test_targets_archive_names_and_repository_match_distribution(self) -> None:
        tree = ast.parse((HERE / "distribution.py").read_text(encoding="utf-8"))
        names: dict[str, Any] = {}
        wanted = {"TARGETS", "MSVC_TARGET", "PACKAGE_TARGETS", "CANONICAL_REPOSITORY", "PROVENANCE_NAME"}
        for node in tree.body:
            target = node.targets[0] if isinstance(node, ast.Assign) else getattr(node, "target", None)
            if isinstance(target, ast.Name) and target.id in wanted and node.value is not None:
                names[target.id] = eval(compile(ast.Expression(node.value), "distribution.py", "eval"), {}, names)
            if isinstance(node, ast.FunctionDef) and node.name == "archive_name":
                exec(compile(ast.Module([node], []), "distribution.py", "exec"), {}, names)
        self.assertEqual(tuple(names["PACKAGE_TARGETS"]["evidence-client-cli"]), install.TARGETS)
        self.assertEqual(names["CANONICAL_REPOSITORY"], install.REPOSITORY)
        self.assertEqual(names["PROVENANCE_NAME"], install.PROVENANCE_NAME)
        for target in install.TARGETS:
            self.assertEqual(names["archive_name"](install.PACKAGE, target),
                             install.archive_name(install.PACKAGE, target))


class ActionTests(unittest.TestCase):
    """The composite action: a pin beside it decides alone; without one the
    client comes from this run's artifact or is built from the checkout."""

    ACTION = ACTION_DIR / "action.yml"

    def run_block(self, step: str) -> str:
        lines = self.ACTION.read_text(encoding="utf-8").splitlines()
        named = next(i for i, line in enumerate(lines) if line.strip() == f"- name: {step}")
        start = next(i for i, line in enumerate(lines[named:], named) if line.strip() == "run: |") + 1
        indent = len(lines[start]) - len(lines[start].lstrip())
        block = []
        for line in lines[start:]:
            if line.strip() and len(line) - len(line.lstrip()) < indent:
                break
            block.append(line[indent:])
        return "\n".join(block) + "\n"

    def setUp(self) -> None:
        require_tools("bash", enforced_by=COMPANION_STEP)
        temporary = tempfile.TemporaryDirectory(prefix="checkout ")
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.checkout = self.root / "current"
        self.action = self.checkout / ".github" / "actions" / "setup-evidence-client"
        self.action.mkdir(parents=True)
        shutil.copy(ACTION_DIR / "install.py", self.action / "install.py")
        self.files = {name: self.root / name for name in ("GITHUB_OUTPUT", "GITHUB_PATH", "GITHUB_ENV")}
        for path in self.files.values():
            path.write_text("", encoding="utf-8")

    def run_step(self, step: str, **env: str) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            ["bash", "-c", self.run_block(step)], capture_output=True, text=True, check=False,
            env={**os.environ, "ACTION_PATH": str(self.action), "PIN": "", "GH_TOKEN": "", "RUNNER_OS": "Linux",
                 "RUNNER_TOOL_CACHE": str(self.root / "cache"), "RUNNER_TEMP": str(self.root / "temp"),
                 **{name: str(path) for name, path in self.files.items()}, **env})

    def written(self, name: str) -> list[str]:
        return self.files[name].read_text(encoding="utf-8").splitlines()

    def test_the_action_uses_only_the_artifact_actions(self) -> None:
        text = self.ACTION.read_text(encoding="utf-8")
        self.assertIn("using: composite", text)
        used = [line.split("uses:")[1].strip() for line in text.splitlines() if "uses:" in line]
        self.assertEqual(["actions/download-artifact@v7", "actions/upload-artifact@v6"], used)
        # Every step after the pinned one is for a checkout without a pin.
        self.assertEqual(2, text.count("if: steps.pinned.outputs.present == 'false'"))
        self.assertIn("if: inputs.share == 'true' && steps.built.outputs.built == 'true'", text)

    def test_a_checkout_without_a_pin_installs_nothing_and_says_so(self) -> None:
        completed = self.run_step("Install the pinned evidence client")
        self.assertEqual(0, completed.returncode, completed.stderr)
        self.assertEqual(["present=false"], self.written("GITHUB_OUTPUT"))
        self.assertFalse((self.root / "cache").exists())

    def test_a_pin_that_exists_or_was_asked_for_never_falls_back_to_a_build(self) -> None:
        default = self.checkout / ".github" / "ci" / "evidence-client-pin.json"
        default.parent.mkdir()
        dangling = self.root / "dangling"
        cases = {"invalid": "", "explicit-missing": str(self.root / "absent.json"), "dangling-link": ""}
        for case, pin in cases.items():
            with self.subTest(case=case):
                self.files["GITHUB_OUTPUT"].write_text("", encoding="utf-8")
                default.unlink(missing_ok=True)
                if case == "invalid":
                    default.write_text("{}", encoding="utf-8")
                elif case == "dangling-link":
                    default.symlink_to(dangling)
                completed = self.run_step("Install the pinned evidence client", PIN=pin)
                self.assertEqual(1, completed.returncode, completed.stdout)
                self.assertIn("invalid pin: ", completed.stderr)
                self.assertEqual(["present=true"], self.written("GITHUB_OUTPUT"))
                self.assertFalse((self.root / "cache").exists())

    def test_the_client_is_built_from_the_checkout_only_when_no_artifact_brought_one(self) -> None:
        if os.name == "nt":
            self.skipTest("the stub client is a POSIX script")
        binaries = self.root / "bin"
        binaries.mkdir()
        log = self.root / "cargo.log"
        cargo = binaries / "cargo"
        cargo.write_text('#!/bin/sh\npwd -P > "$CARGO_LOG"\nwhile [ "$1" != --target-dir ]; do shift; done\n'
                         'mkdir -p "$2/release"\nprintf \'#!/bin/sh\\necho built\\n\' > "$2/release/evidence-client"\n',
                         encoding="utf-8")
        cargo.chmod(0o755)
        env = {"PATH": f"{binaries}{os.pathsep}{os.environ['PATH']}", "CARGO_LOG": str(log)}
        directory = self.root / "temp" / "ci-evidence-client"
        step = "Use or build this checkout's evidence client"

        built = self.run_step(step, **env)
        self.assertEqual(0, built.returncode, built.stderr)
        self.assertEqual(str(self.checkout.resolve()), log.read_text(encoding="utf-8").strip())
        self.assertEqual("built", built.stdout.splitlines()[-1])
        self.assertEqual(["built=true"], self.written("GITHUB_OUTPUT"))
        self.assertEqual([str(directory)], self.written("GITHUB_PATH"))
        self.assertEqual([f"BISCUIT_EVIDENCE_CLIENT={directory / 'evidence-client'}"], self.written("GITHUB_ENV"))

        log.unlink()
        self.files["GITHUB_OUTPUT"].write_text("", encoding="utf-8")
        (directory / "evidence-client").write_text("#!/bin/sh\necho downloaded\n", encoding="utf-8")
        (directory / "evidence-client").chmod(0o644)
        downloaded = self.run_step(step, **env)
        self.assertEqual(0, downloaded.returncode, downloaded.stderr)
        self.assertEqual("downloaded", downloaded.stdout.splitlines()[-1])
        self.assertEqual(["built=false"], self.written("GITHUB_OUTPUT"))
        self.assertFalse(log.exists(), "a downloaded client is not built again")

    def test_a_failed_build_fails_the_step(self) -> None:
        binaries = self.root / "bin"
        binaries.mkdir()
        cargo = binaries / "cargo"
        cargo.write_text("#!/bin/sh\nexit 101\n", encoding="utf-8")
        cargo.chmod(0o755)
        failed = self.run_step("Use or build this checkout's evidence client",
                               PATH=f"{binaries}{os.pathsep}{os.environ['PATH']}")
        self.assertNotEqual(0, failed.returncode)
        self.assertEqual([], self.written("GITHUB_ENV"))


if __name__ == "__main__":
    unittest.main(verbosity=2)
