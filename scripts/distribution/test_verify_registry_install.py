#!/usr/bin/env python3
"""Tests for `verify_registry_install.py`: input validation, the public npm
and uv invocations and their isolated environments, the post-install checks,
and the dry runs with real npm and Node, and the pinned uv, on this host.

Every test is offline and credential-free. The bundle is built here, as the
Package job builds one, from the checked-in fixtures: the real dist 0.34.0 raw
npm package and selection in `fixtures/npm/` (given a `uv` channel and a
license), the captured dist plan
`scripts/ci/fixtures/distribution/dist-plan-biscuit-hash-cli-npm.json`, and
small shell-script "commands" in real `.tar.xz` archives, hardened by the
production `npm_package.harden` and wrapped in wheels by the production
`pypi_wheel.wheel_bytes`. The real-uv tests need the pinned uv beside this
interpreter (`pinned-python.sh` installs it) and fail without it.

`fixtures/registry-install/detect-libc-2.1.2.tgz` is the unmodified registry
tarball `https://registry.npmjs.org/detect-libc/-/detect-libc-2.1.2.tgz`
(7776 bytes, SHA-256 270dec0f…9427), whose sha512 is the integrity dist's
shrinkwrap pins (asserted below). The real-npm tests seed a temporary npm
cache with it and a one-version packument and run npm offline, with every
proxy pointed at a closed port, so any registry or GitHub request fails.
"""

from __future__ import annotations

import base64
import dataclasses
import hashlib
import io
import json
import os
import shutil
import subprocess
import sys
import tarfile
import tempfile
import unittest
from contextlib import redirect_stderr
from io import StringIO
from pathlib import Path
from typing import Any

_HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(_HERE))
import npm_package  # noqa: E402
import pypi_wheel  # noqa: E402
import verify_registry_install as v  # noqa: E402

d = v.d

FIXTURES = _HERE / "fixtures"
SELECTION = FIXTURES / "npm" / "selection.json"
RAW = FIXTURES / "npm" / "biscuit-hash-cli-npm-package.tar.gz"
SEAM = FIXTURES / "npm" / "seams" / "preload.js"
PLAN = _HERE.parent / "ci" / "fixtures" / "distribution" / "dist-plan-biscuit-hash-cli-npm.json"
DETECT_LIBC = FIXTURES / "registry-install" / "detect-libc-2.1.2.tgz"
DETECT_LIBC_URL = "https://registry.npmjs.org/detect-libc/-/detect-libc-2.1.2.tgz"

NAME = "@yankeeinlondon/biscuit-hash-cli"
UV_NAME = "biscuit-hash-cli"
LICENSE = "AGPL-3.0-only"
REAL_UV = Path(sys.executable).parent / "uv"
PACKAGE = "biscuit-hash-cli"
COMMAND = "bh"
VERSION = "0.1.0"
TAG = "biscuit-hash-cli-v0.1.0"
RUN_ID = 4242
RECEIPT_KEYS = {"kind", "schema_version", "channel", "mode", "environment", "package", "version", "tag", "commit", "name",
                "target", "run_id", "result", "command_sha256", "reason", "transcript"}
DEAD_PROXY = "http://127.0.0.1:1"

# A stand-in for `bh` that prints the version and rejects unknown options
# with clap's status.
COMMAND_SCRIPT = b"""#!/bin/sh
case "$1" in
    --version) echo "bh 0.1.0" ;;
    -*) echo "error: unexpected argument '$1' found ($2)" >&2; exit 2 ;;
esac
"""

HOST = v.host_target()


def command_bytes(target: str) -> bytes:
    return COMMAND_SCRIPT.replace(b"($2)", f"({target})".encode())


def other_os_target(target: str) -> str:
    """A target of the other OS family, whose wheel no tag of `target` matches."""
    return next(other for other in d.TARGETS if other.split("-", 1)[1] != target.split("-", 1)[1])


def wheel_members(selection: d.Selection, command: bytes) -> dict[str, bytes]:
    return {COMMAND: command, "LICENSE": b"license\n", "THIRD-PARTY-NOTICES.md": b"notices\n",
            "SOURCE.txt": d.source_text(selection).encode()}


def build_wheel(selection: d.Selection, target: str, command: bytes, directory: Path) -> Path:
    chosen = pypi_wheel.parse_selection(selection.record)
    tag = f"py3-none-{d.WHEEL_PLATFORMS[target]}"
    path = directory / pypi_wheel.wheel_filename(chosen, tag)
    directory.mkdir(parents=True, exist_ok=True)
    path.write_bytes(pypi_wheel.wheel_bytes(chosen, wheel_members(selection, command), tag))
    return path


def build_bundle(root: Path) -> tuple[Path, Path]:
    """A schema-2 bundle with the hardened npm package and the four wheels;
    returns (bundle, selection)."""
    record = d.load_json(SELECTION.read_bytes(), source=SELECTION.name)
    record["channels"]["uv"] = UV_NAME
    record["license"] = LICENSE
    selection = d.Selection.from_json(record, source=SELECTION.name)
    plan = d.load_json(PLAN.read_bytes(), source=PLAN.name)
    assets = root / "assets"
    assets.mkdir(parents=True)
    lines = []
    for target in selection.targets:
        name = d.archive_name(PACKAGE, target)
        members = {COMMAND: command_bytes(target), "LICENSE": b"license\n", "README.md": b"readme\n",
                   "SOURCE.txt": d.source_text(selection).encode(), "THIRD-PARTY-NOTICES.md": b"notices\n"}
        with tarfile.open(assets / name, "w:xz") as tar:
            for member, data in members.items():
                info = tarfile.TarInfo(f"{PACKAGE}-{target}/{member}")
                info.size, info.mode = len(data), 0o755 if member == COMMAND else 0o644
                tar.addfile(info, io.BytesIO(data))
        line = f"{hashlib.sha256((assets / name).read_bytes()).hexdigest()}  {name}\n"
        (assets / f"{name}.sha256").write_text(line)
        lines.append(line)
    (assets / f"{PACKAGE}-installer.sh").write_bytes(b"#!/bin/sh\n")
    (assets / "sha256.sum").write_text("".join(lines))
    environments = [{"target": target, "rustc": "rustc 1.98.1", "image": {"runner": "macos-15"}} for target in selection.targets]
    (assets / d.PROVENANCE_NAME).write_bytes(d.render_json(d.build_provenance(selection, plan, assets, environments)))
    npm_package.harden(RAW, selection.record, d.read_checksums(assets), root / "registries" / "npm")
    for target in selection.targets:
        build_wheel(selection, target, command_bytes(target), root / "registries" / "uv")
        (root / "registries" / "audits").mkdir(exist_ok=True)
        (root / "registries" / "audits" / f"{target}.json").write_text(json.dumps({"target": target}))
    bundle = root / "bundle"
    d.write_bundle(selection, plan, assets, environments, RUN_ID, bundle, registries=root / "registries")
    return bundle, bundle / "selection.json"


def _cacache(cache: Path, data: bytes) -> str:
    digest = hashlib.sha512(data)
    hexdigest = digest.hexdigest()
    path = cache / "_cacache" / "content-v2" / "sha512" / hexdigest[:2] / hexdigest[2:4] / hexdigest[4:]
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)
    return "sha512-" + base64.b64encode(digest.digest()).decode()


def _cacache_index(cache: Path, key: str, integrity: str, size: int, metadata: dict[str, Any]) -> None:
    """One line of npm's cacache index (`index-v5`, keyed by the SHA-256 of
    the key, each line `sha1(entry)<TAB>entry`)."""
    entry = json.dumps({"key": key, "integrity": integrity, "time": 0, "size": size, "metadata": metadata})
    bucket = hashlib.sha256(key.encode()).hexdigest()
    path = cache / "_cacache" / "index-v5" / bucket[:2] / bucket[2:4] / bucket[4:]
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("a", encoding="utf-8") as handle:
        handle.write(f"\n{hashlib.sha1(entry.encode()).hexdigest()}\t{entry}")


def seed_npm_cache(cache: Path) -> None:
    """npm's HTTP cache holding detect-libc 2.1.2 and a packument listing only
    that version, under both of npm's packument Accept headers, so an offline
    install resolves the wrapper's `^2.1.2` dependency."""
    tarball = DETECT_LIBC.read_bytes()
    integrity = _cacache(cache, tarball)
    _cacache_index(cache, f"make-fetch-happen:request-cache:{DETECT_LIBC_URL}", integrity, len(tarball),
                   {"url": DETECT_LIBC_URL, "reqHeaders": {}, "resHeaders": {}, "options": {"compress": True}})
    packument = json.dumps({"name": "detect-libc", "dist-tags": {"latest": "2.1.2"}, "versions": {"2.1.2": {
        "name": "detect-libc", "version": "2.1.2", "engines": {"node": ">=8"},
        "dist": {"integrity": integrity, "tarball": DETECT_LIBC_URL}}}}).encode()
    packument_integrity = _cacache(cache, packument)
    url = "https://registry.npmjs.org/detect-libc"
    for accept, kind in (("application/json", "application/json"),
                         ("application/vnd.npm.install-v1+json; q=1.0, application/json; q=0.8, */*",
                          "application/vnd.npm.install-v1+json")):
        _cacache_index(cache, f"make-fetch-happen:request-cache:{url}", packument_integrity, len(packument),
                       {"url": url, "reqHeaders": {"accept": accept},
                        "resHeaders": {"content-type": kind, "vary": "accept-encoding, accept"}, "options": {"compress": True}})


def offline(cache: Path) -> dict[str, str]:
    return {"npm_config_cache": str(cache), "npm_config_offline": "true", "HTTPS_PROXY": DEAD_PROXY,
            "HTTP_PROXY": DEAD_PROXY, "NO_PROXY": "github.com"}


class BundleCase(unittest.TestCase):
    CHANNEL = "npm"

    @classmethod
    def setUpClass(cls) -> None:
        cls.root = Path(tempfile.mkdtemp())
        cls.bundle, cls.selection_path = build_bundle(cls.root / "build")

    @classmethod
    def tearDownClass(cls) -> None:
        shutil.rmtree(cls.root)

    def setUp(self) -> None:
        if HOST is None:
            self.fail("this host is not a distribution target; the install proof cannot run here")
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp)
        self.out = self.tmp / "out" / "receipt.json"

    def inputs(self, mode: str = "fixture") -> v.Inputs:
        return v.load_inputs(self.CHANNEL, bundle=self.bundle, selection=self.selection_path, target=HOST, mode=mode,
                             environment="native", run_id=RUN_ID)

    def main(self, *extra: str, selection: Path | None = None, bundle: Path | None = None, target: str | None = None,
             env: dict[str, str] | None = None, **options: Any) -> tuple[int, str]:
        argv = [self.CHANNEL, "--bundle", str(bundle or self.bundle), "--selection", str(selection or self.selection_path),
                "--target", target or HOST, "--mode", "public", "--out", str(self.out), *extra]
        stderr = StringIO()
        with redirect_stderr(stderr):
            code = v.main(argv, env={} if env is None else env, **options)
        return code, stderr.getvalue()

    def assertReceipt(self, value: dict[str, Any], *, mode: str, result: str) -> None:
        self.assertEqual(set(value), RECEIPT_KEYS)
        expected = {"kind": "registry_install", "schema_version": 1, "channel": self.CHANNEL, "mode": mode,
                    "environment": "native", "package": PACKAGE, "version": VERSION, "tag": TAG,
                    "commit": "8c245898a84726505d2cbe2fda2f3f3f2fccd374",
                    "name": NAME if self.CHANNEL == "npm" else UV_NAME, "target": HOST, "result": result}
        self.assertEqual({key: value[key] for key in expected}, expected)
        self.assertEqual(value["reason"] is None, result == "pass")
        parsed = d.parse_install_receipt(json.loads(d.render_json(value)), source="receipt")
        self.assertEqual((parsed.result, parsed.command_sha256), (result, value["command_sha256"]))


class InputTest(BundleCase):
    """Invalid input exits 2 with a located message and writes no receipt."""

    def assertInvalid(self, pattern: str, *extra: str, **options: Any) -> None:
        code, stderr = self.main(*extra, **options)
        self.assertEqual(code, 2, stderr)
        self.assertRegex(stderr, pattern)
        self.assertFalse(self.out.exists())

    def write_selection(self, edit) -> Path:
        record = json.loads(self.selection_path.read_text())
        edit(record)
        path = self.tmp / "selection.json"
        path.write_text(json.dumps(record))
        return path

    def test_selection_shapes(self) -> None:
        self.assertInvalid(r"nowhere\.json: cannot read", selection=self.tmp / "nowhere.json")
        broken = self.tmp / "broken.json"
        broken.write_text("{")
        self.assertInvalid(r"broken\.json", selection=broken)
        self.assertInvalid(r"selection\.json.*status", selection=self.write_selection(lambda r: r.update(status="ignored")))

    def test_selection_without_npm(self) -> None:
        self.assertInvalid(r"selection\.json: channels\.npm: is absent",
                           selection=self.write_selection(lambda r: r.update(channels={})))

    def test_target_outside_selection(self) -> None:
        self.assertInvalid(r"--target: 'x86_64-pc-windows-msvc' is not one of the selection's targets",
                           target="x86_64-pc-windows-msvc")

    def test_target_of_another_host(self) -> None:
        other = next(target for target in d.TARGETS if target != HOST)
        self.assertInvalid(rf"--target: is {other}, but this host installs {HOST}", target=other)

    def test_bundle_shapes(self) -> None:
        self.assertInvalid(r"absent: cannot read the build bundle", bundle=self.tmp / "absent")
        copy = self.tmp / "bundle"
        shutil.copytree(self.bundle, copy)
        tgz = copy / "registries" / "npm" / f"{PACKAGE}-npm-package.tgz"
        tgz.write_bytes(tgz.read_bytes() + b"\0")
        self.assertInvalid(r"bundle\.json: registries", bundle=copy)
        changed = self.write_selection(lambda r: r.update(commit="0" * 40))
        self.assertInvalid(r"selection\.json: commit: is '8c24", selection=changed)

    def test_run_id_shapes(self) -> None:
        self.assertInvalid(r"--run-id: must be a positive workflow run id, found '0'", "--run-id", "0")
        self.assertInvalid(r"GITHUB_RUN_ID: must be a positive workflow run id, found 'abc'", env={"GITHUB_RUN_ID": "abc"})


class FakeNpm:
    """A runner standing in for npm and the installed commands: `npm install`
    lays out a global install the way npm 11 does on POSIX."""

    def __init__(self, *, install_exit: int = 0, version_out: str = f"bh {VERSION}\n", executable: bytes | None = None,
                 extra_bin: str | None = None, manifest_version: str = VERSION, wrapped_exit: int = 2) -> None:
        self.calls: list[tuple[list[str], dict[str, Any]]] = []
        self.install_exit, self.version_out, self.executable = install_exit, version_out, executable
        self.extra_bin, self.manifest_version, self.wrapped_exit = extra_bin, manifest_version, wrapped_exit

    def __call__(self, argv: list[str], **options: Any) -> subprocess.CompletedProcess:
        self.calls.append((argv, options))
        if argv[0] == "npm":
            if self.install_exit:
                return subprocess.CompletedProcess(argv, self.install_exit, "", "npm error code E404\nnpm error 404 Not Found\n")
            prefix = Path(argv[argv.index("--prefix") + 1])
            package = prefix / "lib" / "node_modules" / NAME
            (package / "node_modules" / ".bin_real").mkdir(parents=True)
            (package / "package.json").write_text(json.dumps({"name": NAME, "version": self.manifest_version}))
            (package / f"run-{COMMAND}.js").write_text("// wrapper\n")
            exe = package / "node_modules" / ".bin_real" / COMMAND
            exe.write_bytes(command_bytes(HOST) if self.executable is None else self.executable)
            exe.chmod(0o755)
            (prefix / "bin").mkdir()
            (prefix / "bin" / COMMAND).symlink_to(f"../lib/node_modules/{NAME}/run-{COMMAND}.js")
            if self.extra_bin:
                (prefix / "bin" / self.extra_bin).symlink_to(f"../lib/node_modules/{NAME}/run-{COMMAND}.js")
            return subprocess.CompletedProcess(argv, 0, "added 2 packages\n", "")
        if argv[1] == "--version":
            return subprocess.CompletedProcess(argv, 0, self.version_out, "")
        wrapped = argv[0].endswith(f"/bin/{COMMAND}")
        return subprocess.CompletedProcess(argv, self.wrapped_exit if wrapped else 2, "", "error: unexpected argument\n")


class PublicModeTest(BundleCase):
    BASE = {"PATH": "/usr/bin:/bin", "LANG": "C", "NODE_OPTIONS": "--require /evil.js", "NPM_TOKEN": "t",
            "NPM_FIRST_PUBLISH_TOKEN": "t", "NODE_AUTH_TOKEN": "t", "npm_config__authToken": "t",
            "npm_config_//registry.npmjs.org/:_authToken": "t", "NPM_CONFIG_REGISTRY": "https://evil.example/",
            "npm_config_ignore_scripts": "true", "ACTIONS_ID_TOKEN_REQUEST_URL": "u", "ACTIONS_ID_TOKEN_REQUEST_TOKEN": "t",
            "GITHUB_TOKEN": "t", "GH_TOKEN": "t", "FIXTURE_ROUTE_URL": "https://evil.example/"}

    def run_public(self, runner: FakeNpm) -> tuple[int, dict[str, Any]]:
        code, stderr = self.main("--run-id", str(RUN_ID), env=self.BASE, runner=runner)
        self.assertIn(code, (0, 1), stderr)
        return code, json.loads(self.out.read_text())

    def test_exact_argv_and_isolated_environment(self) -> None:
        runner = FakeNpm(install_exit=1)
        code, receipt = self.run_public(runner)
        self.assertEqual(code, 1)
        self.assertReceipt(receipt, mode="public", result="fail")
        self.assertEqual(receipt["reason"], "npm install exited with status 1: 404 Not Found")
        self.assertIsNone(receipt["command_sha256"])
        self.assertEqual(receipt["run_id"], RUN_ID)
        [(argv, options)] = runner.calls
        prefix = argv[4]
        self.assertEqual(argv, ["npm", "install", "--global", "--prefix", prefix, "--registry",
                                "https://registry.npmjs.org/", f"{NAME}@{VERSION}"])
        self.assertEqual(receipt["transcript"], [{"argv": argv, "exit": 1, "stdout": "",
                                                  "stderr": "npm error code E404\nnpm error 404 Not Found\n"}])
        env = options["env"]
        work = Path(prefix).parent
        self.assertEqual(env, {
            "PATH": "/usr/bin:/bin", "LANG": "C", "HOME": str(work / "home"), "TMPDIR": str(work / "tmp"),
            "npm_config_cache": str(work / "npm-cache"), "npm_config_userconfig": str(work / "user-npmrc"),
            "npm_config_globalconfig": str(work / "global-npmrc"), "npm_config_update_notifier": "false",
            "npm_config_fund": "false", "npm_config_audit": "false"})
        self.assertEqual(options["stdin"], subprocess.DEVNULL)
        self.assertFalse(work.exists(), "the temporary install tree is removed")

    def test_pass_checks_every_installed_fact(self) -> None:
        runner = FakeNpm()
        code, receipt = self.run_public(runner)
        self.assertEqual(code, 0, receipt["reason"])
        self.assertReceipt(receipt, mode="public", result="pass")
        self.assertEqual(receipt["command_sha256"], hashlib.sha256(command_bytes(HOST)).hexdigest())
        prefix = Path(runner.calls[0][0][4])
        package = prefix / "lib" / "node_modules" / NAME
        self.assertEqual([step["argv"] for step in receipt["transcript"]], [
            runner.calls[0][0],
            [str(prefix / "bin" / COMMAND), "--version"],
            [str(package / "node_modules" / ".bin_real" / COMMAND), "--no-such-distribution-option"],
            [str(prefix / "bin" / COMMAND), "--no-such-distribution-option"],
        ])
        self.assertTrue(all("NODE_OPTIONS" not in options["env"] for _, options in runner.calls))

    def test_each_failed_check_is_a_located_fail(self) -> None:
        member = hashlib.sha256(command_bytes(HOST)).hexdigest()
        other = hashlib.sha256(b"other").hexdigest()
        cases = (
            (FakeNpm(manifest_version="0.0.9"), f"the installed package.json names '{NAME}' '0.0.9', not {NAME} {VERSION}", None),
            (FakeNpm(extra_bin="bh-helper"), r"exposes ['bh', 'bh-helper'], not exactly ['bh']", None),
            (FakeNpm(version_out="bh 9.9.9\n"), f"`bh --version` exited 0 without printing {VERSION}", None),
            (FakeNpm(executable=b"other"), f"has SHA-256 {other}, but the archive's member is {member}", other),
            (FakeNpm(wrapped_exit=1), "exits 2 directly and 1 through the wrapper", member),
        )
        for runner, reason, digest in cases:
            with self.subTest(reason=reason):
                code, receipt = self.run_public(runner)
                self.assertEqual(code, 1)
                self.assertReceipt(receipt, mode="public", result="fail")
                self.assertIn(reason, receipt["reason"])
                self.assertEqual(receipt["command_sha256"], digest)

    def test_run_id_falls_back_to_github_then_null(self) -> None:
        self.main(env={**self.BASE, "GITHUB_RUN_ID": "77"}, runner=FakeNpm(install_exit=1))
        self.assertEqual(json.loads(self.out.read_text())["run_id"], 77)
        self.main(env=self.BASE, runner=FakeNpm(install_exit=1))
        self.assertIsNone(json.loads(self.out.read_text())["run_id"])


class FixtureModeTest(BundleCase):
    """Real npm and Node installing the hardened package offline, with the
    archive served by `npm/fixture-route.js`."""

    @classmethod
    def setUpClass(cls) -> None:
        super().setUpClass()
        cls.cache = cls.root / "npm-cache"
        seed_npm_cache(cls.cache)
        cls.node, cls.npm = shutil.which("node"), shutil.which("npm")

    def setUp(self) -> None:
        super().setUp()
        if self.node is None or self.npm is None:
            self.fail("node and npm must be on PATH; the dry-run install cannot be exercised (install Node.js)")
        self.work = self.tmp / "work"
        self.work.mkdir()
        self.base = {"PATH": f"{os.path.dirname(self.npm)}:{os.path.dirname(self.node)}:/usr/bin:/bin"}

    def verify(self, plan: v.NpmPlan | None = None, **extra: str) -> dict[str, Any]:
        inputs = self.inputs()
        return v.verify_npm(inputs, plan or v.npm_plan(inputs), base_env=self.base,
                            extra_env={**offline(self.cache), **extra}, work=self.work)

    def executables(self) -> list[str]:
        prefix = self.work / "prefix"
        return sorted(path.relative_to(prefix).as_posix() for path in prefix.rglob(COMMAND) if path.exists())

    def wrapper_temporaries(self) -> list[str]:
        """What the wrapper left in TMPDIR; npm keeps its own Node compile
        cache there."""
        return sorted(p.name for p in (self.work / "tmp").iterdir() if p.name != "node-compile-cache")

    def test_detect_libc_fixture_is_the_pinned_tarball(self) -> None:
        with tarfile.open(RAW) as raw:
            shrinkwrap = json.loads(raw.extractfile("package/npm-shrinkwrap.json").read())
        pinned = shrinkwrap["packages"]["node_modules/detect-libc"]
        data = DETECT_LIBC.read_bytes()
        self.assertEqual(pinned["resolved"], DETECT_LIBC_URL)
        self.assertEqual(pinned["integrity"], "sha512-" + base64.b64encode(hashlib.sha512(data).digest()).decode())

    def test_installs_the_bundle_package_and_matches_the_archive(self) -> None:
        receipt = self.verify()
        self.assertReceipt(receipt, mode="fixture", result="pass")
        self.assertEqual(receipt["command_sha256"], hashlib.sha256(command_bytes(HOST)).hexdigest())
        tgz = (self.bundle / "registries" / "npm" / f"{PACKAGE}-npm-package.tgz").resolve()
        steps = receipt["transcript"]
        self.assertEqual(steps[0]["argv"], ["npm", "install", "--global", "--prefix", str(self.work / "prefix"),
                                            "--registry", "https://registry.npmjs.org/", str(tgz)])
        self.assertEqual([(step["argv"][1:], step["exit"]) for step in steps[1:]],
                         [(["--version"], 0), ([v.INVALID_OPTION], 2), ([v.INVALID_OPTION], 2)])
        self.assertEqual(steps[1]["stdout"], f"bh {VERSION}\n")
        self.assertIn(f"({HOST})", steps[3]["stderr"])
        archive = d.archive_name(PACKAGE, HOST)
        self.assertEqual([json.loads(line) for line in (self.work / "fixture-route.log").read_text().splitlines()],
                         [{"url": f"https://github.com/yankeeinlondon/rusty-biscuit/releases/download/{TAG}/{archive}",
                           "bytes": (self.bundle / "assets" / archive).stat().st_size}])
        self.assertEqual(self.wrapper_temporaries(), [])

    def test_wrong_archive_digest_fails_before_extraction(self) -> None:
        inputs = self.inputs()
        other = next(target for target in d.TARGETS if target != HOST)
        plan = dataclasses.replace(v.npm_plan(inputs), archive=(self.bundle / "assets" / d.archive_name(PACKAGE, other)).resolve())
        receipt = self.verify(plan)
        self.assertReceipt(receipt, mode="fixture", result="fail")
        self.assertIn(f"checksum mismatch for {d.archive_name(PACKAGE, HOST)}: expected SHA-256 ", receipt["reason"])
        self.assertIn("nothing was installed", receipt["reason"])
        self.assertIsNone(receipt["command_sha256"])
        self.assertEqual(len(receipt["transcript"]), 1)
        self.assertEqual(self.executables(), [])
        self.assertEqual(self.wrapper_temporaries(), [])

    def test_unsupported_host_is_refused_before_download(self) -> None:
        seam_log = self.tmp / "seam.log"
        archives = self.tmp / "archives"
        archives.mkdir()
        # The existing seam fakes the host for every Node process npm starts;
        # loaded after the route, its https stub also records any request.
        receipt = self.verify(NODE_OPTIONS=f'--require "{v.ROUTE_PRELOAD}" --require "{SEAM}"',
                              NPM_SEAM_LOG=str(seam_log), NPM_SEAM_ARCHIVES=str(archives),
                              NPM_SEAM_OS_TYPE="Darwin", NPM_SEAM_ARCH="arm64", NPM_SEAM_RELEASE="23.6.0")
        self.assertReceipt(receipt, mode="fixture", result="fail")
        self.assertIn(f"npm install exited with status 1: {NAME} cannot be installed on this host: "
                      "macOS 15.0 or newer is required, and Darwin 23.6.0 is older. | "
                      "This host: Darwin arm64 (Darwin 23.6.0).", receipt["reason"])
        self.assertIsNone(receipt["command_sha256"])
        self.assertFalse(seam_log.exists() and any('"module"' in line for line in seam_log.read_text().splitlines()))
        self.assertFalse((self.work / "fixture-route.log").exists())
        self.assertEqual(self.executables(), [])


class UvInputTest(BundleCase):
    CHANNEL = "uv"

    def test_selection_without_uv(self) -> None:
        record = json.loads(self.selection_path.read_text())
        record["channels"] = {"npm": NAME}
        path = self.tmp / "selection.json"
        path.write_text(json.dumps(record))
        code, stderr = self.main(selection=path, uv=REAL_UV)
        self.assertEqual(code, 2, stderr)
        self.assertRegex(stderr, r"selection\.json: channels\.uv: is absent")
        self.assertFalse(self.out.exists())

    def test_missing_uv_is_invalid_input(self) -> None:
        missing = self.tmp / "bin" / "uv"
        code, stderr = self.main(uv=missing)
        self.assertEqual(code, 2, stderr)
        self.assertIn(f"error: {missing.as_posix()}: is not an executable; install the pinned uv 0.9.5", stderr)
        self.assertFalse(self.out.exists())


class FakeUv:
    """A runner standing in for uv and the installed command: `uv tool
    install` lays out a tool environment the way uv 0.9.5 does on POSIX."""

    def __init__(self, *, uv_version: str = "uv 0.9.5 (d5f39331a 2025-10-21)\n", install_exit: int = 0,
                 version_out: str = f"bh {VERSION}\n", executable: bytes | None = None, extra_bin: str | None = None,
                 link_elsewhere: bool = False) -> None:
        self.calls: list[tuple[list[str], dict[str, Any]]] = []
        self.uv_version, self.install_exit, self.version_out = uv_version, install_exit, version_out
        self.executable, self.extra_bin, self.link_elsewhere = executable, extra_bin, link_elsewhere

    def __call__(self, argv: list[str], **options: Any) -> subprocess.CompletedProcess:
        self.calls.append((argv, options))
        if argv[0].endswith("/uv") and argv[1] == "--version":
            return subprocess.CompletedProcess(argv, 0, self.uv_version, "")
        if argv[0].endswith("/uv"):
            if self.install_exit:
                return subprocess.CompletedProcess(argv, self.install_exit, "", "error: Request failed after 3 retries\n")
            env = options["env"]
            scripts = Path(env["UV_TOOL_DIR"]) / UV_NAME / "bin"
            scripts.mkdir(parents=True)
            (scripts / COMMAND).write_bytes(command_bytes(HOST) if self.executable is None else self.executable)
            (scripts / COMMAND).chmod(0o755)
            bin_dir = Path(env["UV_TOOL_BIN_DIR"])
            (bin_dir / COMMAND).symlink_to(scripts / ("python" if self.link_elsewhere else COMMAND))
            if self.extra_bin:
                (bin_dir / self.extra_bin).symlink_to(scripts / COMMAND)
            return subprocess.CompletedProcess(argv, 0, "", f"Installed 1 executable: {COMMAND}\n")
        return subprocess.CompletedProcess(argv, 0, self.version_out, "")


class UvPublicModeTest(BundleCase):
    CHANNEL = "uv"
    KEPT = {"PATH": "/usr/bin:/bin", "LANG": "C", "HTTPS_PROXY": "http://proxy.example:3128"}
    BASE = {**KEPT, "UV_INDEX_URL": "https://evil.example/simple", "UV_INDEX": "evil=https://evil.example/simple",
            "UV_EXTRA_INDEX_URL": "https://evil.example/simple", "UV_PUBLISH_TOKEN": "t", "UV_PYTHON": "/evil/python",
            "UV_CONFIG_FILE": "/evil/uv.toml", "UV_OFFLINE": "1", "uv_no_build": "0", "PIP_INDEX_URL": "https://evil.example/",
            "PIP_CONFIG_FILE": "/evil/pip.conf", "PYPI_API_TOKEN": "t", "TWINE_USERNAME": "__token__",
            "TWINE_PASSWORD": "t", "PYTHONPATH": "/evil", "PYTHONHOME": "/evil", "VIRTUAL_ENV": "/evil/venv",
            "NETRC": "/evil/netrc", "GITHUB_TOKEN": "t", "GH_TOKEN": "t", "ACTIONS_ID_TOKEN_REQUEST_URL": "u",
            "ACTIONS_ID_TOKEN_REQUEST_TOKEN": "t", "NPM_TOKEN": "t", "NODE_OPTIONS": "--require /evil.js",
            "AWS_SECRET_ACCESS_KEY": "t", "R2_CREDENTIALS": "t", "XDG_CONFIG_HOME": "/evil/config", "HOME": "/evil/home"}

    def setUp(self) -> None:
        super().setUp()
        self.uv = self.tmp / "pinned" / "uv"
        self.uv.parent.mkdir()
        self.uv.write_bytes(b"#!/bin/sh\nexit 99\n")
        self.uv.chmod(0o755)

    def run_public(self, runner: FakeUv) -> tuple[int, dict[str, Any]]:
        code, stderr = self.main("--run-id", str(RUN_ID), env=self.BASE, runner=runner, uv=self.uv)
        self.assertIn(code, (0, 1), stderr)
        return code, json.loads(self.out.read_text())

    def test_exact_argv_and_isolated_environment(self) -> None:
        runner = FakeUv(install_exit=2)
        code, receipt = self.run_public(runner)
        self.assertEqual(code, 1)
        self.assertReceipt(receipt, mode="public", result="fail")
        self.assertEqual(receipt["reason"], "uv tool install exited with status 2: error: Request failed after 3 retries")
        self.assertIsNone(receipt["command_sha256"])
        [(version, version_options), (argv, options)] = runner.calls
        self.assertEqual(version, [str(self.uv), "--version"])
        self.assertEqual(argv, [str(self.uv), "--no-config", "tool", "install", "--no-build", "--python", sys.executable,
                                "--no-python-downloads", "--index-url", "https://pypi.org/simple", f"{UV_NAME}=={VERSION}"])
        self.assertEqual([step["argv"] for step in receipt["transcript"]], [version, argv])
        env = options["env"]
        work = Path(env["UV_TOOL_DIR"]).parent
        self.assertEqual(env, {**self.KEPT, **{key: str(work / name) for key, name in (
            ("HOME", "home"), ("TMPDIR", "tmp"), ("XDG_CONFIG_HOME", "xdg-config"), ("XDG_CACHE_HOME", "xdg-cache"),
            ("XDG_DATA_HOME", "xdg-data"), ("XDG_STATE_HOME", "xdg-state"), ("XDG_BIN_HOME", "xdg-bin"),
            ("UV_CACHE_DIR", "uv-cache"), ("UV_TOOL_DIR", "tools"), ("UV_TOOL_BIN_DIR", "bin"),
            ("UV_PYTHON_INSTALL_DIR", "python"))}, "UV_PYTHON_DOWNLOADS": "never"})
        self.assertEqual(version_options["env"], env)
        self.assertEqual(options["stdin"], subprocess.DEVNULL)
        self.assertFalse(work.exists(), "the temporary install tree is removed")

    def test_pass_checks_every_installed_fact(self) -> None:
        runner = FakeUv()
        code, receipt = self.run_public(runner)
        self.assertEqual(code, 0, receipt["reason"])
        self.assertReceipt(receipt, mode="public", result="pass")
        self.assertEqual(receipt["command_sha256"], hashlib.sha256(command_bytes(HOST)).hexdigest())
        bin_dir = Path(runner.calls[1][1]["env"]["UV_TOOL_BIN_DIR"])
        self.assertEqual([step["argv"] for step in receipt["transcript"]],
                         [runner.calls[0][0], runner.calls[1][0], [str(bin_dir / COMMAND), "--version"]])

    def test_pinned_uv_is_recognized_with_or_without_build_details(self) -> None:
        # macOS wheels print the commit and date; the manylinux wheels print
        # only the version (seen on the Linux and WSL2 rigs).
        for output in ("uv 0.9.5 (d5f39331a 2025-10-21)\n", "uv 0.9.5\n", "uv 0.9.5"):
            self.assertTrue(v.is_pinned_uv(output), output)
        for output in ("uv 0.9.50\n", "uv 0.9.4 (aaaaaaaaa 2025-10-01)\n", "uvx 0.9.5\n", "", "0.9.5\n", "warning\nuv 0.9.5\n"):
            self.assertFalse(v.is_pinned_uv(output), output)

    def test_linux_uv_version_output_passes_the_pin_check(self) -> None:
        code, receipt = self.run_public(FakeUv(uv_version="uv 0.9.5\n"))
        self.assertEqual(code, 0, receipt["reason"])
        self.assertReceipt(receipt, mode="public", result="pass")

    def test_wrong_uv_version_fails_before_installing(self) -> None:
        runner = FakeUv(uv_version="uv 0.9.4 (aaaaaaaaa 2025-10-01)\n")
        code, receipt = self.run_public(runner)
        self.assertEqual(code, 1)
        self.assertReceipt(receipt, mode="public", result="fail")
        self.assertEqual(receipt["reason"], f"{self.uv} is 'uv 0.9.4 (aaaaaaaaa 2025-10-01)' (exit 0), not the pinned uv 0.9.5")
        self.assertEqual(len(runner.calls), 1)

    def test_each_failed_check_is_a_located_fail(self) -> None:
        member = hashlib.sha256(command_bytes(HOST)).hexdigest()
        other = hashlib.sha256(b"other").hexdigest()
        cases = (
            (FakeUv(extra_bin="bh-helper"), "exposes ['bh', 'bh-helper'], not exactly ['bh']", None),
            (FakeUv(link_elsewhere=True), "/bin/bh resolves to ", None),
            (FakeUv(version_out="bh 9.9.9\n"), f"`bh --version` exited 0 without printing {VERSION}", None),
            (FakeUv(executable=b"other"), f"has SHA-256 {other}, but the archive's member is {member}", other),
        )
        for runner, reason, digest in cases:
            with self.subTest(reason=reason):
                code, receipt = self.run_public(runner)
                self.assertEqual(code, 1)
                self.assertReceipt(receipt, mode="public", result="fail")
                self.assertIn(reason, receipt["reason"])
                self.assertEqual(receipt["command_sha256"], digest)


class UvFixtureModeTest(BundleCase):
    """The pinned uv installing the bundle's wheel offline from a `file://`
    simple index, on this host's interpreter."""

    CHANNEL = "uv"

    def setUp(self) -> None:
        super().setUp()
        if not (REAL_UV.is_file() and os.access(REAL_UV, os.X_OK)):
            self.fail(f"the pinned uv 0.9.5 must be installed at {REAL_UV} (scripts/distribution/pinned-python.sh); "
                      "the uv install proof cannot be exercised")
        self.work = self.tmp / "work"
        self.work.mkdir()
        self.base = {"PATH": "/usr/bin:/bin", "HTTPS_PROXY": DEAD_PROXY, "HTTP_PROXY": DEAD_PROXY, "ALL_PROXY": DEAD_PROXY}

    def verify(self, plan: v.UvPlan | None = None) -> dict[str, Any]:
        inputs = self.inputs()
        return v.verify_uv(inputs, plan or v.uv_plan(inputs), base_env=self.base, work=self.work)

    def installed(self) -> list[str]:
        tools = self.work / "tools"
        return sorted(p.relative_to(tools).as_posix() for p in tools.rglob(COMMAND)) + sorted(
            p.name for p in (self.work / "bin").iterdir())

    def test_installs_the_bundle_wheel_and_matches_the_archive(self) -> None:
        code, stderr = self.main("--mode", "fixture", "--run-id", str(RUN_ID), env=self.base)
        self.assertEqual(code, 0, stderr)
        receipt = json.loads(self.out.read_text())
        self.assertReceipt(receipt, mode="fixture", result="pass")
        self.assertEqual(receipt["command_sha256"], hashlib.sha256(command_bytes(HOST)).hexdigest())
        steps = receipt["transcript"]
        self.assertEqual(steps[0]["argv"], [str(REAL_UV), "--version"])
        self.assertTrue(v.is_pinned_uv(steps[0]["stdout"]), steps[0]["stdout"])
        index = steps[1]["argv"][9]
        self.assertTrue(index.startswith("file:///") and index.endswith("/index"), index)
        self.assertEqual(steps[1]["argv"], [str(REAL_UV), "--no-config", "tool", "install", "--no-build", "--python",
                                            sys.executable, "--no-python-downloads", "--index-url", index, "--offline",
                                            f"{UV_NAME}=={VERSION}"])
        self.assertIn(f"+ {UV_NAME}=={VERSION}", steps[1]["stderr"])
        self.assertEqual((steps[2]["argv"][1:], steps[2]["exit"], steps[2]["stdout"]), (["--version"], 0, f"bh {VERSION}\n"))

    def test_the_index_serves_only_the_target_wheel(self) -> None:
        plan = v.uv_plan(self.inputs())
        self.assertEqual([path.name for path in plan.index_files], [d.wheel_name(self.inputs().selection, HOST)])
        receipt = self.verify(plan)
        self.assertEqual(receipt["result"], "pass", receipt["reason"])
        project = self.work / "index" / UV_NAME
        wheel = d.wheel_name(self.inputs().selection, HOST)
        self.assertEqual(sorted(p.name for p in project.iterdir()), sorted([wheel, "index.html"]))
        self.assertIn(f'href="{wheel}#sha256={v.sha256_file(project / wheel)}"', (project / "index.html").read_text())
        self.assertEqual(self.installed(), [f"{UV_NAME}/bin/{COMMAND}", COMMAND])

    def test_tampered_wheel_fails_on_the_installed_digest(self) -> None:
        inputs = self.inputs()
        tampered = build_wheel(inputs.selection, HOST, b"#!/bin/sh\necho bh 0.1.0\n", self.tmp / "tampered")
        receipt = self.verify(dataclasses.replace(v.uv_plan(inputs), index_files=(tampered,)))
        self.assertReceipt(receipt, mode="fixture", result="fail")
        digest = hashlib.sha256(b"#!/bin/sh\necho bh 0.1.0\n").hexdigest()
        self.assertEqual(receipt["reason"], f"the installed bh has SHA-256 {digest}, but the archive's member is "
                                            f"{hashlib.sha256(command_bytes(HOST)).hexdigest()}")
        self.assertEqual(receipt["command_sha256"], digest)

    def test_incompatible_tag_is_refused_without_a_source_build(self) -> None:
        inputs = self.inputs()
        other = other_os_target(HOST)
        foreign = (self.bundle / "registries" / "uv" / d.wheel_name(inputs.selection, other)).resolve()
        sdist = self.tmp / f"{UV_NAME.replace('-', '_')}-{VERSION}.tar.gz"
        with tarfile.open(sdist, "w:gz") as tar:
            data = f"[project]\nname = \"{UV_NAME}\"\nversion = \"{VERSION}\"\n".encode()
            info = tarfile.TarInfo(f"{UV_NAME.replace('-', '_')}-{VERSION}/pyproject.toml")
            info.size = len(data)
            tar.addfile(info, io.BytesIO(data))
        for files, phrase in (((foreign,), f"on the following platform: `{d.WHEEL_PLATFORMS[other]}`"),
                              ((foreign, sdist), "building from source is disabled")):
            with self.subTest(files=[path.name for path in files]):
                shutil.rmtree(self.work)
                self.work.mkdir()
                receipt = self.verify(dataclasses.replace(v.uv_plan(inputs), index_files=files))
                self.assertReceipt(receipt, mode="fixture", result="fail")
                self.assertTrue(receipt["reason"].startswith(
                    f"no compatible wheel of {UV_NAME}=={VERSION} for {HOST}; uv tool install exited with status 1: "), receipt["reason"])
                self.assertIn(phrase, receipt["reason"])
                self.assertIsNone(receipt["command_sha256"])
                self.assertEqual([step["argv"][1:4] for step in receipt["transcript"]],
                                 [["--version"], ["--no-config", "tool", "install"]])
                self.assertEqual(self.installed(), [])
                self.assertEqual(list((self.work / "uv-cache").rglob("pyproject.toml")), [], "no source distribution was unpacked")


if __name__ == "__main__":
    unittest.main()
