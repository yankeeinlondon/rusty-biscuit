#!/usr/bin/env python3
"""Install the pinned `evidence-client` release asset for this runner.

The composite action beside this file runs it. It reads
`.github/ci/evidence-client-pin.json`, downloads the one archive the pin names
for this runner's target, checks its size and SHA-256 before opening it,
extracts only the members a release archive may hold, installs into a
versioned directory under the tool cache, and runs the binary's `--version`
and `compatibility` against the pin. Only then does it append the binary's
directory to `GITHUB_PATH` and `BISCUIT_EVIDENCE_CLIENT` to `GITHUB_ENV`.

Every failure exits 1 with one message naming its kind; nothing is skipped.
Standard library only, Python 3.10 or later, so a runner needs no Rust
toolchain (the WSL2 guest has none). The pin's validator lives here and
`scripts/ci/evidence_client_pin.py` imports it, so the generator and the
installer cannot disagree about the format. See
`evidence-client/docs/installation.md`.

    install.py [--pin FILE] [--dest DIR] [--base-url URL]
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import platform
import re
import secrets
import shutil
import stat
import subprocess
import sys
import tarfile
import tempfile
import urllib.error
import urllib.request
import zipfile
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Callable, Mapping, Sequence

PIN_KIND = "evidence_client_pin"
PIN_SCHEMA_VERSION = 1
PACKAGE = "evidence-client-cli"
COMMAND = "evidence-client"
REPOSITORY = "yankeeinlondon/rusty-biscuit"
PROVENANCE_NAME = "distribution-provenance.json"
# The client's five release targets, as `scripts/ci/distribution.py`'s
# `PACKAGE_TARGETS` lists them; `test_setup_evidence_client.py` fails when the
# two drift.
TARGETS = (
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
    "aarch64-unknown-linux-gnu",
    "x86_64-unknown-linux-gnu",
    "x86_64-pc-windows-msvc",
)
# Documentation dist puts beside the binary; nothing else may be in an archive.
DOC_FILES = frozenset({"LICENSE", "README.md", "SOURCE.txt", "THIRD-PARTY-NOTICES.md", "CHANGELOG.md"})
DEFAULT_BASE_URL = "https://github.com"
TIMEOUT_SECONDS = 60
CHUNK = 1 << 16

_SHA256 = re.compile(r"[0-9a-f]{64}")
_COMMIT = re.compile(r"[0-9a-f]{40}")
_VERSION = re.compile(r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-[0-9A-Za-z.-]+)?")


class SetupError(Exception):
    """A visible setup failure. `kind` names which one, for the annotation and tests."""

    def __init__(self, kind: str, message: str) -> None:
        super().__init__(f"{kind}: {message}")
        self.kind = kind


def archive_name(package: str, target: str) -> str:
    """dist's archive for `target`: a ZIP on Windows, `.tar.xz` elsewhere."""
    return f"{package}-{target}{'.zip' if target.endswith('-windows-msvc') else '.tar.xz'}"


def binary_name(target: str) -> str:
    return f"{COMMAND}.exe" if target.endswith("-windows-msvc") else COMMAND


# ---------------------------------------------------------------------------
# Strict JSON and the pin's validators
# ---------------------------------------------------------------------------


def strict_json(text: str, source: str, kind: str = "invalid pin") -> Any:
    """One JSON value: duplicate keys, `NaN`/`Infinity`, and trailing content refused."""

    def pairs(items: list[tuple[str, Any]]) -> dict[str, Any]:
        result: dict[str, Any] = {}
        for key, value in items:
            if key in result:
                raise ValueError(f"duplicate key {key!r}")
            result[key] = value
        return result

    def constant(name: str) -> Any:
        raise ValueError(f"{name} is not JSON")

    try:
        return json.loads(text, object_pairs_hook=pairs, parse_constant=constant)
    except json.JSONDecodeError as error:
        raise SetupError(kind, f"{source}:{error.lineno}:{error.colno}: {error.msg}") from None
    except ValueError as error:
        raise SetupError(kind, f"{source}: {error}") from None


class Fields:
    """Located reads from one parsed document; every error names its field path."""

    def __init__(self, source: str, kind: str = "invalid pin") -> None:
        self.source = source
        self.kind = kind

    def error(self, path: str, message: str) -> SetupError:
        return SetupError(self.kind, f"{self.source}: {path or '<document>'}: {message}")

    def mapping(self, value: Any, path: str, keys: Sequence[str] | None = None,
                allow_empty: bool = True) -> dict[str, Any]:
        if not isinstance(value, dict):
            raise self.error(path, f"must be an object, found {_type(value)}")
        if not allow_empty and not value:
            raise self.error(path, "must not be empty")
        if keys is not None:
            missing = sorted(set(keys) - set(value))
            unexpected = sorted(set(value) - set(keys))
            if missing:
                raise self.error(_join(path, missing[0]), "is required")
            if unexpected:
                raise self.error(_join(path, unexpected[0]), "is not a field of this document")
        return value

    def string(self, value: Any, path: str, pattern: re.Pattern[str] | None = None,
               describe: str = "") -> str:
        if not isinstance(value, str):
            raise self.error(path, f"must be a string, found {_type(value)}")
        if not value:
            raise self.error(path, "must not be empty")
        if pattern is not None and not pattern.fullmatch(value):
            raise self.error(path, f"must be {describe}, found {value!r}")
        return value

    def exact(self, value: Any, path: str, expected: str) -> str:
        if self.string(value, path) != expected:
            raise self.error(path, f"must be {expected!r}, found {value!r}")
        return value

    def integer(self, value: Any, path: str, minimum: int) -> int:
        # `bool` is an `int` in Python; JSON `true` is not a number.
        if not isinstance(value, int) or isinstance(value, bool):
            raise self.error(path, f"must be an integer, found {_type(value)}")
        if value < minimum:
            raise self.error(path, f"must be at least {minimum}, found {value}")
        return value

    def sha256(self, value: Any, path: str) -> str:
        return self.string(value, path, _SHA256, "64 lowercase hex digits")

    def generations(self, value: Any, path: str, allow_empty: bool) -> dict[str, int]:
        table = self.mapping(value, path, allow_empty=allow_empty)
        for kind, version in table.items():
            if not kind:
                raise self.error(path, "has an empty document kind")
            self.integer(version, _join(path, kind), 1)
        return table


def _join(path: str, key: Any) -> str:
    return f"{path}.{key}" if path else str(key)


def _type(value: Any) -> str:
    if value is None:
        return "null"
    if isinstance(value, bool):
        return "a boolean"
    return {dict: "an object", list: "an array", str: "a string", int: "an integer",
            float: "a number"}.get(type(value), type(value).__name__)


@dataclass(frozen=True)
class Asset:
    target: str
    name: str
    size: int
    sha256: str


@dataclass(frozen=True)
class Pin:
    version: str
    tag: str
    repository: str
    commit: str
    release_id: int
    compatibility: dict[str, Any]
    assets: dict[str, Asset]
    document: dict[str, Any]


PIN_FIELDS = ("kind", "schema_version", "package", "command", "version", "tag", "repository",
              "commit", "release_id", "provenance", "compatibility", "assets")
COMPATIBILITY_FIELDS = ("kind", "schema_version", "client_version", "existing", "introduced")


def validate_compatibility(value: Any, fields: Fields, path: str, version: str) -> dict[str, Any]:
    """The `evidence-client compatibility` document, as the binary prints it."""
    document = fields.mapping(value, path, COMPATIBILITY_FIELDS)
    fields.exact(document["kind"], _join(path, "kind"), "compatibility")
    fields.integer(document["schema_version"], _join(path, "schema_version"), 1)
    fields.exact(document["client_version"], _join(path, "client_version"), version)
    fields.generations(document["existing"], _join(path, "existing"), allow_empty=False)
    fields.generations(document["introduced"], _join(path, "introduced"), allow_empty=True)
    return document


def validate_pin(document: Any, source: str) -> Pin:
    """Every field of a version-1 pin, exactly; the first problem is a located error."""
    fields = Fields(source)
    pin = fields.mapping(document, "", PIN_FIELDS)
    fields.exact(pin["kind"], "kind", PIN_KIND)
    if fields.integer(pin["schema_version"], "schema_version", 1) != PIN_SCHEMA_VERSION:
        raise fields.error("schema_version", f"must be {PIN_SCHEMA_VERSION}, found {pin['schema_version']}")
    fields.exact(pin["package"], "package", PACKAGE)
    fields.exact(pin["command"], "command", COMMAND)
    version = fields.string(pin["version"], "version", _VERSION, "a SemVer version")
    tag = fields.exact(pin["tag"], "tag", f"{PACKAGE}-v{version}")
    repository = fields.exact(pin["repository"], "repository", REPOSITORY)
    commit = fields.string(pin["commit"], "commit", _COMMIT, "a 40-hex commit")
    release_id = fields.integer(pin["release_id"], "release_id", 1)
    provenance = fields.mapping(pin["provenance"], "provenance", ("name", "sha256"))
    fields.exact(provenance["name"], "provenance.name", PROVENANCE_NAME)
    fields.sha256(provenance["sha256"], "provenance.sha256")
    compatibility = validate_compatibility(pin["compatibility"], fields, "compatibility", version)
    table = fields.mapping(pin["assets"], "assets", TARGETS)
    assets = {}
    for target in TARGETS:
        path = f"assets.{target}"
        entry = fields.mapping(table[target], path, ("name", "size", "sha256"))
        name = fields.exact(entry["name"], f"{path}.name", archive_name(PACKAGE, target))
        assets[target] = Asset(target, name, fields.integer(entry["size"], f"{path}.size", 1),
                               fields.sha256(entry["sha256"], f"{path}.sha256"))
    return Pin(version, tag, repository, commit, release_id, compatibility, assets, pin)


def load_pin(path: Path) -> Pin:
    try:
        text = path.read_text(encoding="utf-8")
    except FileNotFoundError:
        raise SetupError("invalid pin", f"{path}: does not exist; the pin is generated from the published "
                         "release by scripts/ci/evidence_client_pin.py") from None
    except (OSError, UnicodeDecodeError) as error:
        raise SetupError("invalid pin", f"{path}: cannot be read: {error}") from None
    return validate_pin(strict_json(text, str(path)), str(path))


# ---------------------------------------------------------------------------
# The runner's target
# ---------------------------------------------------------------------------

_MACHINES = {"x86_64": "x86_64", "amd64": "x86_64", "x64": "x86_64",
             "aarch64": "aarch64", "arm64": "aarch64"}
_SYSTEMS = {
    # WSL2 reports `Linux` from inside its guest and runs the GNU Linux asset.
    ("Linux", "x86_64"): "x86_64-unknown-linux-gnu",
    ("Linux", "aarch64"): "aarch64-unknown-linux-gnu",
    ("Darwin", "x86_64"): "x86_64-apple-darwin",
    ("Darwin", "aarch64"): "aarch64-apple-darwin",
    ("Windows", "x86_64"): "x86_64-pc-windows-msvc",
}


def runner_target(system: str, machine: str) -> str:
    """The release target for `platform.system()` and `platform.machine()`.

    The interpreter's own platform decides, not `RUNNER_OS`: a WSL2 step runs
    on a Windows runner but executes inside the Linux guest.
    """
    target = _SYSTEMS.get((system, _MACHINES.get(machine.lower(), machine.lower())))
    if target is None:
        raise SetupError("unsupported runner", f"no evidence-client asset for {system} {machine}; "
                         f"released targets are {', '.join(TARGETS)}")
    return target


# ---------------------------------------------------------------------------
# Download
# ---------------------------------------------------------------------------


def download(url: str, destination: Path, asset: Asset, token: str | None) -> None:
    """Stream `url` to `destination`, refusing more than `asset.size` bytes,
    then require the exact size and SHA-256."""
    request = urllib.request.Request(url, headers={"Accept": "application/octet-stream",
                                                   "User-Agent": "setup-evidence-client"})
    if token:
        # Not forwarded on redirect: GitHub redirects downloads to signed
        # storage URLs that refuse a second credential.
        request.add_unredirected_header("Authorization", f"Bearer {token}")
    digest = hashlib.sha256()
    total = 0
    try:
        with urllib.request.urlopen(request, timeout=TIMEOUT_SECONDS) as response, destination.open("wb") as out:
            while chunk := response.read(CHUNK):
                total += len(chunk)
                if total > asset.size:
                    raise SetupError("size mismatch", f"{asset.name} is larger than the pinned {asset.size} bytes")
                digest.update(chunk)
                out.write(chunk)
    except urllib.error.HTTPError as error:
        raise SetupError("asset unavailable", f"{url} answered HTTP {error.code}; the pinned release asset "
                         "must exist, and setup never continues without it") from None
    except (urllib.error.URLError, OSError) as error:
        reason = getattr(error, "reason", error)
        raise SetupError("asset unavailable", f"{url} could not be downloaded: {reason}") from None
    if total != asset.size:
        raise SetupError("size mismatch", f"{asset.name} is {total} bytes, the pin says {asset.size}")
    if digest.hexdigest() != asset.sha256:
        raise SetupError("digest mismatch", f"{asset.name} has SHA-256 {digest.hexdigest()}, "
                         f"the pin says {asset.sha256}")


# ---------------------------------------------------------------------------
# Extraction with a member allowlist
# ---------------------------------------------------------------------------


def _member_path(raw: str, root: str, allow_flat: bool) -> str | None:
    """The member's name inside the install directory, `None` for the root
    directory entry itself; a refused member raises."""
    where = f"archive member {raw!r}"
    if not raw or raw.startswith("/") or re.match(r"^[A-Za-z]:", raw) or "\\" in raw or "\0" in raw:
        raise SetupError("archive refused", f"{where} is an absolute or non-POSIX path")
    parts = raw.rstrip("/").split("/")
    if any(part in ("", ".", "..") for part in parts):
        raise SetupError("archive refused", f"{where} has a '..', '.', or empty path component")
    if parts[0] == root:
        parts = parts[1:]
    elif parts[0].startswith(f"{PACKAGE}-") and parts[0][len(PACKAGE) + 1:] in TARGETS:
        raise SetupError("wrong target", f"{where} belongs to {parts[0][len(PACKAGE) + 1:]}, not {root[len(PACKAGE) + 1:]}")
    elif not allow_flat:
        raise SetupError("archive refused", f"{where} is outside the archive root {root}/")
    if not parts:
        return None
    if len(parts) != 1:
        raise SetupError("archive refused", f"{where} is nested below the archive root")
    return parts[0]


def _expected(target: str) -> frozenset[str]:
    return frozenset({binary_name(target), *DOC_FILES})


def _check_member(name: str | None, raw: str, target: str, seen: set[str]) -> bool:
    """Whether to write the member; `False` for the root directory entry."""
    if name is None:
        return False
    if name not in _expected(target):
        raise SetupError("archive refused", f"archive member {raw!r} is not one of the expected entries "
                         f"{sorted(_expected(target))}")
    if name in seen:
        raise SetupError("archive refused", f"archive member {raw!r} appears more than once")
    seen.add(name)
    return True


def _write(directory: Path, name: str, data: bytes, executable: bool) -> None:
    path = directory / name
    with path.open("xb") as out:
        out.write(data)
    os.chmod(path, 0o755 if executable else 0o644)


def extract(archive: Path, directory: Path, target: str, limit: int) -> None:
    """Write the archive's allowed members into `directory`, flattened.

    A `.tar.xz` holds one `<package>-<target>/` root. A ZIP may instead be
    flat (dist writes Windows ZIPs without a root directory), but never a mix.
    Links, devices, duplicates, traversal, and unlisted names are refused
    before anything is written; members are read through the archive
    libraries' readers, never their extract helpers, which honor links.
    """
    root = f"{PACKAGE}-{target}"
    members: list[tuple[str, bytes]] = []
    seen: set[str] = set()
    if target.endswith("-windows-msvc"):
        try:
            with zipfile.ZipFile(archive) as bundle:
                infos = bundle.infolist()
                rooted = [info.filename.split("/")[0] == root for info in infos]
                if any(rooted) and not all(rooted):
                    raise SetupError("archive refused", f"mixes members inside and outside {root}/")
                for info in infos:
                    raw = info.filename
                    if stat.S_ISLNK(info.external_attr >> 16):
                        raise SetupError("archive refused", f"archive member {raw!r} is a symlink")
                    if info.flag_bits & 0x1:
                        raise SetupError("archive refused", f"archive member {raw!r} is encrypted")
                    name = _member_path(raw, root, allow_flat=True)
                    if info.is_dir():
                        if name is not None:
                            raise SetupError("archive refused", f"archive member {raw!r} is an unexpected directory")
                        continue
                    if not _check_member(name, raw, target, seen):
                        continue
                    if info.file_size > limit:
                        raise SetupError("archive refused", f"archive member {raw!r} is larger than {limit} bytes")
                    members.append((name, bundle.read(info)))
        except (zipfile.BadZipFile, OSError, EOFError) as error:
            raise SetupError("archive refused", f"{archive.name} is not a readable ZIP: {error}") from None
    else:
        try:
            with tarfile.open(archive, mode="r:xz") as bundle:
                for member in bundle:
                    raw = member.name
                    if member.issym() or member.islnk():
                        raise SetupError("archive refused", f"archive member {raw!r} is a link to "
                                         f"{member.linkname!r}; release archives hold no links")
                    if not (member.isreg() or member.isdir()):
                        raise SetupError("archive refused", f"archive member {raw!r} is not a regular file or directory")
                    name = _member_path(raw, root, allow_flat=False)
                    if member.isdir():
                        if name is not None:
                            raise SetupError("archive refused", f"archive member {raw!r} is an unexpected directory")
                        continue
                    if not _check_member(name, raw, target, seen):
                        continue
                    if member.size > limit:
                        raise SetupError("archive refused", f"archive member {raw!r} is larger than {limit} bytes")
                    handle = bundle.extractfile(member)
                    members.append((name, handle.read() if handle else b""))
        except (tarfile.TarError, OSError, EOFError) as error:
            raise SetupError("archive refused", f"{archive.name} is not a readable tar.xz: {error}") from None
    if binary_name(target) not in seen:
        raise SetupError("archive refused", f"{archive.name} has no {binary_name(target)}")
    for name, data in members:
        _write(directory, name, data, name == binary_name(target))


# ---------------------------------------------------------------------------
# The installed binary must be the pinned one
# ---------------------------------------------------------------------------


def verify_binary(binary: Path, pin: Pin) -> None:
    expected = f"{COMMAND} {pin.version}"
    version = _run(binary, "--version").strip()
    if version != expected:
        raise SetupError("version mismatch", f"{binary} --version printed {version!r}, the pin says {expected!r}")
    output = _run(binary, "compatibility")
    reported = strict_json(output, f"{binary} compatibility", "compatibility mismatch")
    if reported != pin.compatibility:
        raise SetupError("compatibility mismatch", f"{binary} compatibility printed "
                         f"{json.dumps(reported, sort_keys=True)}, the pin says "
                         f"{json.dumps(pin.compatibility, sort_keys=True)}")


def _run(binary: Path, argument: str) -> str:
    try:
        completed = subprocess.run([str(binary), argument], capture_output=True, text=True,
                                   timeout=TIMEOUT_SECONDS, check=False)
    except (OSError, subprocess.SubprocessError) as error:
        raise SetupError("binary unusable", f"{binary} {argument} could not run: {error}") from None
    if completed.returncode != 0:
        raise SetupError("binary unusable", f"{binary} {argument} exited {completed.returncode}: "
                         f"{completed.stderr.strip()}")
    return completed.stdout


# ---------------------------------------------------------------------------
# Installation
# ---------------------------------------------------------------------------


def file_sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        while chunk := handle.read(CHUNK):
            digest.update(chunk)
    return digest.hexdigest()


def _remove(path: Path) -> None:
    if path.is_dir() and not path.is_symlink():
        def retry(function: Callable[..., Any], target: str, *_: Any) -> None:
            # Windows refuses to delete read-only files.
            os.chmod(target, stat.S_IWRITE)
            function(target)

        if sys.version_info >= (3, 12):
            shutil.rmtree(path, onexc=retry)
        else:
            shutil.rmtree(path, onerror=retry)
    elif path.exists() or path.is_symlink():
        path.unlink()


def _complete(final: Path, marker: Path, pin: Pin, asset: Asset) -> Path | None:
    """The binary of a complete earlier install of exactly this asset, else `None`."""
    binary = final / binary_name(asset.target)
    try:
        record = json.loads(marker.read_text(encoding="utf-8"))
        if (isinstance(record, dict) and record.get("archive_sha256") == asset.sha256
                and record.get("version") == pin.version and binary.is_file()
                and record.get("binary_sha256") == file_sha256(binary)):
            return binary
    except (OSError, ValueError):
        pass
    return None


@dataclass(frozen=True)
class Installed:
    binary: Path
    reused: bool


def install(pin: Pin, target: str, dest: Path, *, base_url: str = DEFAULT_BASE_URL,
            token: str | None = None) -> Installed:
    """Install `pin`'s asset for `target` under `dest/evidence-client/<version>/<target>`.

    The directory is complete only once `<target>.complete` records the
    archive and binary digests. A directory without that record, or whose
    binary no longer matches it, and any `.<target>.partial-*` or
    `.<target>.download-*` left by a crashed run are removed and installed
    again; a complete one is reused after the same binary checks.
    """
    asset = pin.assets[target]
    home = dest / COMMAND / pin.version
    final = home / target
    marker = home / f"{target}.complete"
    home.mkdir(parents=True, exist_ok=True)
    for leftover in home.glob(f".{target}.*"):
        _remove(leftover)
    binary = _complete(final, marker, pin, asset)
    if binary is not None:
        verify_binary(binary, pin)
        return Installed(binary, reused=True)
    _remove(marker)
    _remove(final)
    suffix = secrets.token_hex(4)
    archive = home / f".{target}.download-{suffix}"
    staging = home / f".{target}.partial-{suffix}"
    try:
        url = f"{base_url.rstrip('/')}/{pin.repository}/releases/download/{pin.tag}/{asset.name}"
        download(url, archive, asset, token)
        staging.mkdir()
        extract(archive, staging, target, asset.size * 64)
        verify_binary(staging / binary_name(target), pin)
        os.replace(staging, final)
    finally:
        _remove(archive)
        _remove(staging)
    binary = final / binary_name(target)
    record = {"archive_sha256": asset.sha256, "binary_sha256": file_sha256(binary), "version": pin.version}
    with tempfile.NamedTemporaryFile("w", encoding="utf-8", dir=home, prefix=f".{target}.marker-",
                                     delete=False) as handle:
        json.dump(record, handle, sort_keys=True)
    os.replace(handle.name, marker)
    return Installed(binary, reused=False)


def export(binary: Path, env: Mapping[str, str]) -> None:
    """Put the binary on later steps' `PATH` and name it in `BISCUIT_EVIDENCE_CLIENT`."""
    absolute = binary.resolve()
    if any(character in str(absolute) for character in "\r\n"):
        raise SetupError("unusable path", f"{absolute!r} contains a line break, which GITHUB_ENV cannot carry")
    for variable, line in (("GITHUB_PATH", f"{absolute.parent}\n"),
                           ("GITHUB_ENV", f"BISCUIT_EVIDENCE_CLIENT={absolute}\n")):
        path = env.get(variable)
        if path:
            with open(path, "a", encoding="utf-8") as handle:
                handle.write(line)


def main(argv: Sequence[str] | None = None, env: Mapping[str, str] | None = None,
         target: str | None = None) -> int:
    env = os.environ if env is None else env
    parser = argparse.ArgumentParser(description="Install the pinned evidence-client binary.")
    parser.add_argument("--pin", type=Path, default=Path(__file__).resolve().parents[2] / "ci" / "evidence-client-pin.json")
    parser.add_argument("--dest", type=Path, help="install root (default: RUNNER_TOOL_CACHE)")
    parser.add_argument("--base-url", default=DEFAULT_BASE_URL, help=argparse.SUPPRESS)
    args = parser.parse_args(argv)
    try:
        pin = load_pin(args.pin)
        target = target or runner_target(platform.system(), platform.machine())
        dest = args.dest or (Path(env["RUNNER_TOOL_CACHE"]) if env.get("RUNNER_TOOL_CACHE") else None)
        if dest is None:
            raise SetupError("no install root", "RUNNER_TOOL_CACHE is unset; pass --dest")
        installed = install(pin, target, dest, base_url=args.base_url, token=env.get("GH_TOKEN") or None)
        export(installed.binary, env)
    except SetupError as error:
        if env.get("GITHUB_ACTIONS") == "true":
            print(f"::error title=Set up the evidence client::{error}")
        print(f"setup-evidence-client: {error}", file=sys.stderr)
        return 1
    state = "reused" if installed.reused else "installed"
    print(f"{COMMAND} {pin.version} ({target}) {state} at {installed.binary}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
