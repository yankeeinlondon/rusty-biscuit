#!/usr/bin/env python3
"""Tests for `npm_package.py`: container and metadata validation of dist's
real 0.34.0 npm package for `bh`, the anchored patches, deterministic repacking,
and the hardened wrapper's behavior under Node with test-only seams.

Fixtures in `fixtures/npm/`:
- `biscuit-hash-cli-npm-package.tar.gz`: the raw npm artifact the pinned dist
  0.34.0 generated for the staged `biscuit-hash-cli` (installers shell + npm,
  npm-scope `@yankeeinlondon`), unmodified.
- `dist-plan-npm.json`: that run's `dist plan` fragment for the artifact.
- `selection.json`: the verify selection with `channels.npm` set.
- `sha256.sum`: dist's format; the npm tarball line is the real digest, the
  four archive digests are synthetic (only their shape matters there).
- `seams/`: `preload.js` (a `node --require` preload that fakes the host,
  records spawns, and serves https from a directory) and a `detect-libc`
  stand-in. The published package never contains or loads either.

The Node tests build tiny real `.tar.xz` archives per target and harden with
their digests, so the wrapper's checksum check sees real bytes. No network.
"""

from __future__ import annotations

import os
import sys

_HERE = os.path.dirname(os.path.abspath(__file__))

import gzip
import hashlib
import io
import json
import shutil
import subprocess
import tarfile
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
from pathlib import Path
from typing import Any

sys.path.append(_HERE)
import npm_package  # noqa: E402
from npm_package import NpmPackageError  # noqa: E402

FIXTURES = Path(_HERE) / "fixtures" / "npm"
RAW = FIXTURES / "biscuit-hash-cli-npm-package.tar.gz"
SELECTION = FIXTURES / "selection.json"
SUMS = FIXTURES / "sha256.sum"
PLAN = FIXTURES / "dist-plan-npm.json"
SEAMS = FIXTURES / "seams"

PACKAGE = "biscuit-hash-cli"
COMMAND = "bh"
NPM_NAME = "@yankeeinlondon/biscuit-hash-cli"
TAG = "biscuit-hash-cli-v0.1.0"
RELEASE_PATH = f"/yankeeinlondon/rusty-biscuit/releases/download/{TAG}"
SYSTEM_PATH = "/usr/bin:/bin:/usr/sbin:/sbin"

# Fake host facts for each supported target, at or above the floor.
HOSTS = {
    "aarch64-apple-darwin": {"NPM_SEAM_OS_TYPE": "Darwin", "NPM_SEAM_ARCH": "arm64", "NPM_SEAM_RELEASE": "24.0.0"},
    "x86_64-apple-darwin": {"NPM_SEAM_OS_TYPE": "Darwin", "NPM_SEAM_ARCH": "x64", "NPM_SEAM_RELEASE": "25.1.0"},
    "aarch64-unknown-linux-gnu": {"NPM_SEAM_OS_TYPE": "Linux", "NPM_SEAM_ARCH": "arm64",
                                  "NPM_SEAM_LIBC_FAMILY": "glibc", "NPM_SEAM_LIBC_VERSION": "2.35"},
    "x86_64-unknown-linux-gnu": {"NPM_SEAM_OS_TYPE": "Linux", "NPM_SEAM_ARCH": "x64",
                                 "NPM_SEAM_LIBC_FAMILY": "glibc", "NPM_SEAM_LIBC_VERSION": "2.39"},
}

COMMAND_SCRIPT = """\
#!/bin/sh
case "$1" in
    --exit) exit "$2" ;;
    --signal) kill -TERM $$ ;;
    --stdin) exec cat ;;
esac
echo "target={target}"
for arg in "$@"; do printf '<%s>\\n' "$arg"; done
"""


def selection(**changes: Any) -> dict[str, Any]:
    data = json.loads(SELECTION.read_text(encoding="utf-8"))
    data.update(changes)
    return data


def raw_files() -> dict[str, bytes]:
    with tarfile.open(RAW, "r:gz") as archive:
        return {m.name.split("/", 1)[1]: archive.extractfile(m).read() for m in archive.getmembers() if m.isreg()}


def fixture_sums() -> dict[str, str]:
    return npm_package.read_checksums(SUMS)


def target_archive(target: str) -> bytes:
    """A tagged-layout release archive holding `{package}-{target}/bh`."""
    buffer = io.BytesIO()
    with tarfile.open(fileobj=buffer, mode="w:xz") as archive:
        root = tarfile.TarInfo(f"{PACKAGE}-{target}")
        root.type, root.mode = tarfile.DIRTYPE, 0o755
        archive.addfile(root)
        script = COMMAND_SCRIPT.format(target=target).encode()
        info = tarfile.TarInfo(f"{PACKAGE}-{target}/{COMMAND}")
        info.mode, info.size = 0o755, len(script)
        archive.addfile(info, io.BytesIO(script))
    return buffer.getvalue()


def write_raw(directory: Path, files: dict[str, bytes], *, extra: list[tuple[tarfile.TarInfo, bytes | None]] = ()) -> Path:
    """A raw npm container like dist's, from `files` under `package/` plus any
    hand-built members."""
    path = directory / f"{PACKAGE}-npm-package.tar.gz"
    with tarfile.open(path, "w:gz") as archive:
        root = tarfile.TarInfo("package")
        root.type, root.mode = tarfile.DIRTYPE, 0o755
        archive.addfile(root)
        for name, data in files.items():
            info = tarfile.TarInfo(f"package/{name}")
            info.size = len(data)
            archive.addfile(info, io.BytesIO(data))
        for info, data in extra:
            archive.addfile(info, io.BytesIO(data) if data is not None else None)
    return path


def member(name: str, data: bytes = b"", kind: bytes = tarfile.REGTYPE, link: str = "") -> tuple[tarfile.TarInfo, bytes | None]:
    info = tarfile.TarInfo(name)
    info.type, info.linkname = kind, link
    if kind == tarfile.REGTYPE:
        info.size = len(data)
        return info, data
    return info, None


def manifest_with(change) -> dict[str, bytes]:
    files = raw_files()
    manifest = json.loads(files["package.json"])
    change(manifest)
    files["package.json"] = json.dumps(manifest, indent=2, sort_keys=True).encode()
    return files


class FixtureTest(unittest.TestCase):
    def test_plan_fragment_describes_the_raw_artifact(self) -> None:
        plan = json.loads(PLAN.read_text(encoding="utf-8"))
        self.assertEqual(plan["dist_version"], npm_package.DIST_VERSION)
        artifact = plan["artifacts"][RAW.name]
        self.assertEqual(artifact["kind"], "installer")
        self.assertEqual(artifact["target_triples"], sorted(npm_package.TARGETS))
        self.assertEqual(artifact["install_hint"], f"npm install {NPM_NAME}@0.1.0")
        # The plan names the run template `run.js`; dist renders it per command.
        assets = {a["name"] if a["name"] != "run.js" else f"run-{COMMAND}.js" for a in artifact["assets"]}
        self.assertEqual(assets, set(raw_files()))

    def test_contract_constants_match_distribution(self) -> None:
        sys.path.insert(0, str(Path(_HERE).parent / "ci"))
        import distribution

        self.assertEqual(set(npm_package.TARGETS), set(distribution.TARGETS))
        glibc = npm_package.GLIBC_MINIMUM
        self.assertEqual(f"{glibc['major']}.{glibc['series']}", distribution.MIN_GLIBC)
        self.assertEqual(npm_package.read_checksums(SUMS), distribution.read_checksums(FIXTURES))


class HardenTest(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp)

    def harden(self, raw: Path = RAW, sel: dict[str, Any] | None = None, sums: dict[str, str] | None = None) -> Path:
        return npm_package.harden(raw, sel or selection(), fixture_sums() if sums is None else sums, self.tmp / "out")

    def hardened_files(self) -> dict[str, tuple[tarfile.TarInfo, bytes]]:
        with tarfile.open(self.harden(), "r:gz") as archive:
            return {m.name: (m, archive.extractfile(m).read() if m.isreg() else b"") for m in archive.getmembers()}

    def test_real_package_hardens_with_exact_entrypoints_and_identity(self) -> None:
        out = self.hardened_files()
        names = list(out)
        self.assertEqual(names, ["package", *sorted(f"package/{n}" for n in raw_files())])
        files = {name.removeprefix("package/"): data for name, (_, data) in out.items()}
        raw = raw_files()
        for name in raw.keys() - {"package.json", "binary.js", "binary-install.js"}:
            self.assertEqual(files[name], raw[name], name)
        self.assertEqual(files["install.js"].decode(), npm_package.INSTALL_JS)
        self.assertEqual(files["run-bh.js"].decode(), '#!/usr/bin/env node\n\nconst { run } = require("./binary");\nrun("bh");\n')

        manifest = json.loads(files["package.json"])
        shrinkwrap = json.loads(files["npm-shrinkwrap.json"])
        for document in (manifest, shrinkwrap, shrinkwrap["packages"][""]):
            self.assertEqual((document["name"], document["version"]), (NPM_NAME, "0.1.0"))
        self.assertEqual(manifest["bin"], {"bh": "run-bh.js"})
        self.assertEqual(shrinkwrap["packages"][""]["bin"], {"bh": "run-bh.js"})
        self.assertEqual(manifest["scripts"]["postinstall"], "node ./install.js")
        self.assertEqual(manifest["artifactDownloadUrls"], [f"https://github.com{RELEASE_PATH}"])
        sums = fixture_sums()
        expected = json.loads(raw["package.json"])
        for target in npm_package.TARGETS:
            expected["supportedPlatforms"][target]["sha256"] = sums[f"{PACKAGE}-{target}.tar.xz"]
        self.assertEqual(manifest, expected)
        self.assertEqual(files["package.json"], npm_package.render_manifest(expected))

    def test_repack_metadata_is_fixed_and_output_is_byte_identical(self) -> None:
        first = self.harden().read_bytes()
        second = npm_package.harden(RAW, selection(), fixture_sums(), self.tmp / "again").read_bytes()
        self.assertEqual(first, second)
        self.assertEqual(first[3], 0, "gzip header must carry no flags (no file name)")
        self.assertEqual(first[4:8], b"\0\0\0\0", "gzip header mtime must be 0")
        for name, (info, _) in self.hardened_files().items():
            self.assertEqual((info.mtime, info.uid, info.gid, info.uname, info.gname), (npm_package.FIXED_MTIME, 0, 0, "", ""), name)
            self.assertEqual(info.mode, 0o755 if info.isdir() else 0o644, name)

    def test_patches_keep_the_https_download_path_and_add_no_override(self) -> None:
        raw = raw_files()
        files = {name.removeprefix("package/"): data.decode() for name, (_, data) in self.hardened_files().items() if data}
        install = files["binary-install.js"]
        self.assertIn('const https = require("node:https");', install)
        start = raw["binary-install.js"].decode().index("function getProxyForUrl(")
        end = raw["binary-install.js"].decode().index("class Package {")
        self.assertIn(raw["binary-install.js"].decode()[start:end], install, "proxy and download code must be upstream's")
        for name in npm_package.PATCHED_FILES:
            self.assertEqual(files[name].count("process.env"), raw[name].decode().count("process.env"), name)
        self.assertNotIn("const getPlatform = () => {\n  const rawOsType = os.type();\n  const rawArchitecture = os.arch();\n\n  // We want",
                         files["binary.js"])

    def test_cli_writes_package_and_reports_digest(self) -> None:
        stdout = StringIO()
        with redirect_stdout(stdout):
            code = npm_package.main(["harden", "--raw", str(RAW), "--selection", str(SELECTION),
                                     "--checksums", str(SUMS), "--output-dir", str(self.tmp / "cli")])
        self.assertEqual(code, 0)
        report = json.loads(stdout.getvalue())
        output = Path(report["output"])
        self.assertEqual(output.name, f"{PACKAGE}-npm-package.tgz")
        self.assertEqual(report["sha256"], hashlib.sha256(output.read_bytes()).hexdigest())
        self.assertEqual((report["name"], report["version"]), (NPM_NAME, "0.1.0"))

    def test_cli_refuses_with_located_error(self) -> None:
        bad = self.tmp / "selection.json"
        bad.write_text(json.dumps(selection(channels={"npm": "@yankeeinlondon/other"})), encoding="utf-8")
        stderr = StringIO()
        with redirect_stderr(stderr), redirect_stdout(StringIO()):
            code = npm_package.main(["harden", "--raw", str(RAW), "--selection", str(bad),
                                     "--checksums", str(SUMS), "--output-dir", str(self.tmp / "cli")])
        self.assertEqual(code, 1)
        self.assertRegex(stderr.getvalue(), r"^error: package/package.json: name: must be '@yankeeinlondon/other'")
        self.assertFalse((self.tmp / "cli" / f"{PACKAGE}-npm-package.tgz").exists())

    # --- container -------------------------------------------------------

    def assertRefused(self, pattern: str, raw: Path | None = None, **kwargs: Any) -> None:
        with self.assertRaisesRegex(NpmPackageError, pattern):
            self.harden(raw or RAW, **kwargs)
        self.assertFalse((self.tmp / "out").exists())

    def test_refuses_traversal_member(self) -> None:
        self.assertRefused(r"'package/\.\./evil'.*not a plain relative path",
                           write_raw(self.tmp, raw_files(), extra=[member("package/../evil", b"x")]))

    def test_refuses_linked_and_device_members(self) -> None:
        for kind, link in ((tarfile.SYMTYPE, "binary.js"), (tarfile.LNKTYPE, "package/binary.js"), (tarfile.CHRTYPE, "")):
            with self.subTest(kind=kind):
                raw = write_raw(self.tmp, raw_files(), extra=[member("package/linked", kind=kind, link=link)])
                self.assertRefused(r"'package/linked'.*not a regular file", raw)

    def test_refuses_duplicate_name(self) -> None:
        self.assertRefused(r"'package/package.json'.*duplicate",
                           write_raw(self.tmp, raw_files(), extra=[member("package/package.json", b"{}")]))

    def test_refuses_second_root_and_nested_member(self) -> None:
        self.assertRefused(r"'other/x'.*outside the single package/ root",
                           write_raw(self.tmp, raw_files(), extra=[member("other/x", b"x")]))
        self.assertRefused(r"'package/lib/x'.*not directly under package/",
                           write_raw(self.tmp, raw_files(), extra=[member("package/lib/x", b"x")]))

    def test_refuses_missing_unexpected_and_non_gzip(self) -> None:
        files = raw_files()
        del files["package.json"]
        self.assertRefused(r"is missing package/package.json", write_raw(self.tmp, files))
        self.assertRefused(r"unexpected files package/extra.js",
                           write_raw(self.tmp, {**raw_files(), "extra.js": b""}))
        plain = self.tmp / f"{PACKAGE}-npm-package.tar.gz"
        plain.write_bytes(b"not gzip")
        self.assertRefused(r"is not a gzip file", plain)

    def test_refuses_malformed_metadata(self) -> None:
        for name, data, pattern in (
            ("package.json", b"{", r"package/package.json: is not valid JSON"),
            ("package.json", b'{"name": 1, "name": 2}', r"duplicate key 'name'"),
            ("npm-shrinkwrap.json", b"[]", r"npm-shrinkwrap.json: must be a JSON object"),
        ):
            with self.subTest(name=name, data=data):
                self.assertRefused(pattern, write_raw(self.tmp, {**raw_files(), name: data}))

    # --- metadata --------------------------------------------------------

    def test_refuses_identity_mismatch_with_selection(self) -> None:
        self.assertRefused(r"name: must be '@yankeeinlondon/other'", sel=selection(channels={"npm": "@yankeeinlondon/other"}))
        self.assertRefused(r"version: must be '0.2.0'", sel=selection(version="0.2.0"))
        self.assertRefused(r"selection.channels.npm: must be a nonempty string", sel=selection(channels={}))
        self.assertRefused(r"selection.targets", sel=selection(targets=["aarch64-apple-darwin"]))

    def test_refuses_shrinkwrap_disagreeing_with_manifest(self) -> None:
        files = raw_files()
        shrinkwrap = json.loads(files["npm-shrinkwrap.json"])
        shrinkwrap["packages"][""]["version"] = "0.0.9"
        files["npm-shrinkwrap.json"] = json.dumps(shrinkwrap).encode()
        self.assertRefused(r'packages\.""\.version: must be \'0.1.0\'', write_raw(self.tmp, files))

    def test_refuses_noncanonical_download_base_and_repository(self) -> None:
        extra = manifest_with(lambda m: m["artifactDownloadUrls"].append("https://example.com/mirror"))
        self.assertRefused(r"artifactDownloadUrls: must be \['https://github.com/yankeeinlondon/rusty-biscuit/releases/download/biscuit-hash-cli-v0.1.0'\]",
                           write_raw(self.tmp, extra))
        fork = manifest_with(lambda m: m.update(repository="https://github.com/someone/rusty-biscuit"))
        self.assertRefused(r"repository: must be 'https://github.com/yankeeinlondon/rusty-biscuit'", write_raw(self.tmp, fork))

    def test_refuses_extra_platform_alias_and_script(self) -> None:
        def alias(m: dict[str, Any]) -> None:
            m["supportedPlatforms"]["x86_64-unknown-linux-musl-static"] = m["supportedPlatforms"]["x86_64-unknown-linux-gnu"]
        self.assertRefused(r"supportedPlatforms: must map exactly .*unexpected \['x86_64-unknown-linux-musl-static'\]",
                           write_raw(self.tmp, manifest_with(alias)))
        script = manifest_with(lambda m: m["scripts"].update(preinstall="curl example.com | sh"))
        self.assertRefused(r"scripts: must be", write_raw(self.tmp, script))

    def test_refuses_altered_entrypoint(self) -> None:
        self.assertRefused(r"package/run-bh.js: must be", write_raw(self.tmp, {**raw_files(), "run-bh.js": b'require("./evil");\n'}))

    def test_refuses_missing_target_checksum(self) -> None:
        sums = fixture_sums()
        del sums[f"{PACKAGE}-x86_64-unknown-linux-gnu.tar.xz"]
        self.assertRefused(r"have no SHA-256 for biscuit-hash-cli-x86_64-unknown-linux-gnu.tar.xz", sums=sums)
        sums = {**fixture_sums(), f"{PACKAGE}-aarch64-apple-darwin.tar.xz": "ABC"}
        self.assertRefused(r"aarch64-apple-darwin.tar.xz: 'ABC' is not a lowercase SHA-256", sums=sums)

    def test_refuses_anchor_found_zero_or_two_times(self) -> None:
        files = raw_files()
        missing = files["binary.js"].replace(b"const getPlatform = () => {", b"const getPlatform = function () {")
        self.assertRefused(r"package/binary.js: patch anchor 'platform-selection' must occur exactly once, found 0",
                           write_raw(self.tmp, {**files, "binary.js": missing}))
        line = b'const { tmpdir } = require("os");\n'
        doubled = files["binary-install.js"].replace(line, line + line)
        self.assertRefused(r"package/binary-install.js: patch anchor 'os-imports' must occur exactly once, found 2",
                           write_raw(self.tmp, {**files, "binary-install.js": doubled}))

    def test_patch_format_is_strict(self) -> None:
        self.assertEqual([p.name for p in npm_package.load_patches()["binary-install.js"]],
                         ["fs-imports", "os-imports", "download-and-extract", "run-exit-status"])
        for text, pattern in (
            ("stray\n", "text outside a patch block"),
            ("==== patch a\n==== anchor\nx\n==== replacement\ny\n", "is not closed"),
            ("==== patch a\n==== anchor\n==== replacement\ny\n==== end\n", "empty anchor"),
            ("# only a comment\n", "declares no patches"),
        ):
            with self.subTest(text=text):
                with self.assertRaisesRegex(NpmPackageError, pattern):
                    npm_package.parse_patches(text, "t.patch")


class WrapperTest(unittest.TestCase):
    """The hardened wrapper under Node, with the fake host from `seams/`."""

    @classmethod
    def setUpClass(cls) -> None:
        cls.node = shutil.which("node")
        cls.work = Path(tempfile.mkdtemp())
        cls.archives = cls.work / "archives"
        cls.archives.mkdir()
        sums = {}
        for target in npm_package.TARGETS:
            data = target_archive(target)
            name = f"{PACKAGE}-{target}.tar.xz"
            (cls.archives / name).write_bytes(data)
            sums[name] = hashlib.sha256(data).hexdigest()
        cls.package = npm_package.harden(RAW, selection(), sums, cls.work / "out")

    @classmethod
    def tearDownClass(cls) -> None:
        shutil.rmtree(cls.work)

    def setUp(self) -> None:
        if self.node is None:
            self.fail("node is not on PATH; the hardened npm wrapper cannot be exercised (install Node.js)")
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp)
        with tarfile.open(self.package, "r:gz") as archive:
            archive.extractall(self.tmp, **({"filter": "data"} if hasattr(tarfile, "data_filter") else {}))
        self.root = self.tmp / "package"
        shutil.copytree(SEAMS / "detect-libc", self.root / "node_modules" / "detect-libc")
        self.temp = self.tmp / "tmp"
        self.temp.mkdir()
        self.log = self.tmp / "seam.log"
        self.served = self.tmp / "served"
        shutil.copytree(self.archives, self.served)

    def node_run(self, script: str, *args: str, host: str | dict[str, str] = "aarch64-apple-darwin",
                 response: str = "archive", stdin: str = "") -> subprocess.CompletedProcess[str]:
        facts = HOSTS[host] if isinstance(host, str) else host
        env = {"PATH": f"{os.path.dirname(self.node)}:{SYSTEM_PATH}", "HOME": str(self.tmp), "TMPDIR": str(self.temp),
               "NPM_SEAM_LOG": str(self.log), "NPM_SEAM_ARCHIVES": str(self.served), "NPM_SEAM_RESPONSE": response, **facts}
        return subprocess.run([self.node, "--require", str(SEAMS / "preload.js"), str(self.root / script), *args],
                              cwd=self.tmp, env=env, input=stdin, capture_output=True, text=True, timeout=30)

    def events(self) -> list[dict[str, Any]]:
        if not self.log.exists():
            return []
        return [json.loads(line) for line in self.log.read_text(encoding="utf-8").splitlines()]

    def requests(self) -> list[dict[str, Any]]:
        return [e for e in self.events() if "module" in e]

    def assertNothingInstalled(self) -> None:
        installed = self.root / "node_modules" / ".bin_real"
        self.assertEqual(list(installed.iterdir()) if installed.exists() else [], [])
        self.assertEqual([p.name for p in (self.root / "node_modules").iterdir() if ".bin_real.tmp-" in p.name], [])
        self.assertEqual(list(self.temp.iterdir()), [])

    def assertRefusedBeforeDownload(self, result: subprocess.CompletedProcess[str], host: str, reason: str) -> None:
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn(f"{NPM_NAME} cannot be installed on this host: {reason}", result.stderr)
        self.assertIn(f"This host: {host}.", result.stderr)
        self.assertIn("Supported hosts: macOS 15.0 or newer (Darwin 24+) on arm64 or x64; "
                      "Linux with glibc 2.35 or newer on arm64 or x64.", result.stderr)
        self.assertEqual(self.requests(), [])
        self.assertNothingInstalled()

    def test_routes_each_supported_target_through_https(self) -> None:
        for target in npm_package.TARGETS:
            with self.subTest(target=target):
                shutil.rmtree(self.root / "node_modules" / ".bin_real", ignore_errors=True)
                self.log.unlink(missing_ok=True)
                result = self.node_run(f"run-{COMMAND}.js", "x", host=target)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(result.stdout, f"target={target}\n<x>\n")
                self.assertEqual(self.requests(), [{"module": "https", "hostname": "github.com", "port": 443,
                                                     "path": f"{RELEASE_PATH}/{PACKAGE}-{target}.tar.xz", "method": "GET"}])
                self.assertEqual(list(self.temp.iterdir()), [])

    def test_glibc_floor(self) -> None:
        old = {**HOSTS["x86_64-unknown-linux-gnu"], "NPM_SEAM_LIBC_VERSION": "2.34"}
        self.assertRefusedBeforeDownload(self.node_run("install.js", host=old), "Linux x64 (glibc 2.34)",
                                         "glibc 2.35 or newer is required, and glibc 2.34 is older")
        floor = {**HOSTS["x86_64-unknown-linux-gnu"], "NPM_SEAM_LIBC_VERSION": "2.35"}
        self.assertEqual(self.node_run("install.js", host=floor).returncode, 0)

    def test_darwin_floor(self) -> None:
        old = {**HOSTS["aarch64-apple-darwin"], "NPM_SEAM_RELEASE": "23.6.0"}
        self.assertRefusedBeforeDownload(self.node_run("install.js", host=old), "Darwin arm64 (Darwin 23.6.0)",
                                         "macOS 15.0 or newer is required, and Darwin 23.6.0 is older")
        floor = {**HOSTS["aarch64-apple-darwin"], "NPM_SEAM_RELEASE": "24.0.0"}
        self.assertEqual(self.node_run("install.js", host=floor).returncode, 0)

    def test_refuses_unsupported_hosts_before_download(self) -> None:
        linux = HOSTS["x86_64-unknown-linux-gnu"]
        cases = (
            ({"NPM_SEAM_OS_TYPE": "Windows_NT", "NPM_SEAM_ARCH": "x64"}, "Windows_NT x64",
             "the operating system Windows_NT is not supported"),
            ({**linux, "NPM_SEAM_LIBC_FAMILY": "musl"}, "Linux x64 (musl libc)", "musl libc is not supported; glibc is required"),
            ({**linux, "NPM_SEAM_LIBC_FAMILY": ""}, "Linux x64 (libc unknown)", "the C library cannot be identified as glibc"),
            ({**linux, "NPM_SEAM_LIBC_VERSION": ""}, "Linux x64 (glibc unknown)", "the glibc version cannot be determined"),
            ({**linux, "NPM_SEAM_ARCH": "arm"}, "Linux arm", "the CPU architecture arm is not supported"),
            ({**linux, "NPM_SEAM_ARCH": "ia32"}, "Linux ia32", "the CPU architecture ia32 is not supported"),
            ({**HOSTS["x86_64-apple-darwin"], "NPM_SEAM_RELEASE": "unknown"}, "Darwin x64 (Darwin unknown)",
             'the macOS version cannot be determined from Darwin release "unknown"'),
        )
        for facts, host, reason in cases:
            with self.subTest(host=host):
                self.log.unlink(missing_ok=True)
                self.assertRefusedBeforeDownload(self.node_run(f"run-{COMMAND}.js", host=facts), host, reason)

    def test_checksum_mismatch_is_refused_before_extraction(self) -> None:
        name = f"{PACKAGE}-aarch64-apple-darwin.tar.xz"
        (self.served / name).write_bytes((self.archives / f"{PACKAGE}-x86_64-apple-darwin.tar.xz").read_bytes())
        result = self.node_run("install.js")
        self.assertEqual(result.returncode, 1)
        self.assertIn(f"checksum mismatch for {name}: expected SHA-256 ", result.stderr)
        self.assertEqual(len(self.requests()), 1)
        self.assertNotIn({"spawn": "tar"}, self.events())
        self.assertNothingInstalled()

    def test_failed_download_cleans_up_and_retry_succeeds(self) -> None:
        for response, message in (("abort", "connection reset by the test seam"), ("status:503", "HTTP 503")):
            with self.subTest(response=response):
                result = self.node_run("install.js", response=response)
                self.assertEqual(result.returncode, 1)
                self.assertIn(f"Error fetching release: {message}", result.stderr)
                self.assertNotIn({"spawn": "tar"}, self.events())
                self.assertNothingInstalled()
        result = self.node_run("install.js")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(len(self.requests()), 3)
        self.assertTrue(os.access(self.root / "node_modules" / ".bin_real" / COMMAND, os.X_OK))
        self.assertEqual(list(self.temp.iterdir()), [])

    def test_postinstall_install_is_reused_by_run(self) -> None:
        self.assertEqual(self.node_run("install.js").returncode, 0)
        result = self.node_run(f"run-{COMMAND}.js")
        self.assertEqual((result.returncode, result.stdout), (0, "target=aarch64-apple-darwin\n"))
        self.assertEqual(len(self.requests()), 1)

    def test_forwards_argv_stdin_and_numeric_status(self) -> None:
        args = ["plain", "with space", 'quo"te', "it's", "", "--flag=a b", "$HOME"]
        result = self.node_run(f"run-{COMMAND}.js", *args)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout, "target=aarch64-apple-darwin\n" + "".join(f"<{a}>\n" for a in args))
        result = self.node_run(f"run-{COMMAND}.js", "--stdin", stdin="line one\nline two\n")
        self.assertEqual((result.returncode, result.stdout), (0, "line one\nline two\n"))
        self.assertEqual(self.node_run(f"run-{COMMAND}.js", "--exit", "7").returncode, 7)

    def test_signal_termination_exits_128_plus_signal(self) -> None:
        self.assertEqual(self.node_run(f"run-{COMMAND}.js", "--signal").returncode, 143)


if __name__ == "__main__":
    unittest.main()
