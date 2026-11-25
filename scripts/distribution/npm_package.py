#!/usr/bin/env python3
"""Harden dist 0.34.0's generated npm package into the published `.tgz`.

`harden` takes dist's raw `{package}-npm-package.tar.gz`, the verified
selection, and the archive checksums from dist's `sha256.sum` (already checked
by `installers.py check-sums`), and writes `{package}-npm-package.tgz`:

1. The container is checked before any JSON is read: a gzip tar whose every
   member is a regular file directly under one `package/` root (plus that root
   directory), with no duplicate, absolute, `..`, linked or device member and
   exactly the files dist generates.
2. `package.json` and `npm-shrinkwrap.json` must agree with each other and with
   the selection: npm name, version, the single `run-{command}.js` bin, the
   template's scripts and dependencies, the canonical repository, exactly one
   `releases/download/{tag}` base, glibc floor, and exactly the four selected
   target mappings. The entrypoints must be the exact dist templates.
3. Each target's archive SHA-256 is embedded as `supportedPlatforms[target]
   .sha256`, and the checked-in anchored patches under
   `npm/dist-{DIST_VERSION}/` are applied to `binary.js` and
   `binary-install.js` (platform floors and refusals, checksum before
   extraction, staged install, signal exit status). Each anchor must occur
   exactly once.
4. The package is repacked with sorted members and fixed tar and gzip
   metadata, so equal inputs give byte-identical output.

This module is standalone standard-library Python (3.10+): it runs in the
Package job, which has no repository Python dependencies. The CLI prints a
JSON report on stdout; a failure is a located message on stderr and exit
status 1, as in `installers.py`.
"""

from __future__ import annotations

import argparse
import gzip
import hashlib
import io
import json
import os
import re
import sys
import tarfile
import tempfile
import zlib
from collections.abc import Mapping
from dataclasses import dataclass
from pathlib import Path
from typing import Any

DIST_VERSION = "0.34.0"
PATCH_DIR = Path(__file__).resolve().parent / "npm" / f"dist-{DIST_VERSION}"
PATCHED_FILES = ("binary.js", "binary-install.js")

REPOSITORY_URL = "https://github.com/yankeeinlondon/rusty-biscuit"
# Mirrors `distribution.TARGETS` and `distribution.MIN_GLIBC`; the tests
# compare them, since this module cannot import distribution.py.
TARGETS = ("aarch64-apple-darwin", "x86_64-apple-darwin", "aarch64-unknown-linux-gnu", "x86_64-unknown-linux-gnu")
GLIBC_MINIMUM = {"major": 2, "series": 35}

ROOT = "package"
# The dist 0.34.0 template's own fields. `fmt`/`fmt:check` and the `prettier`
# devDependency are template conveniences: npm never runs them on install, and
# removing them would mean rewriting the generated shrinkwrap, so they stay.
SCRIPTS = {"fmt": "prettier --write **/*.js", "fmt:check": "prettier --check **/*.js", "postinstall": "node ./install.js"}
DEPENDENCIES = {"detect-libc": "^2.1.2"}
DEV_DEPENDENCIES = {"prettier": "^3.9.10"}
REQUIRED_KEYS = frozenset({
    "artifactDownloadUrls", "bin", "dependencies", "devDependencies", "engines", "glibcMinimum", "name",
    "preferUnplugged", "repository", "scripts", "supportedPlatforms", "version", "volta",
})
# Cargo metadata dist copies only when the package declares it.
OPTIONAL_STRING_KEYS = frozenset({"author", "description", "homepage", "license"})
OPTIONAL_KEYS = OPTIONAL_STRING_KEYS | {"keywords"}
SHRINKWRAP_PACKAGES = frozenset({"", "node_modules/detect-libc", "node_modules/prettier"})

INSTALL_JS = '#!/usr/bin/env node\n\nconst { install } = require("./binary");\ninstall(false);\n'
GITIGNORE = "/node_modules\n\n"
OPTIONAL_FILES = frozenset({"README.md"})

# npm pack's fixed timestamp (1985-10-26T08:15:00Z).
FIXED_MTIME = 499162500

_COMMAND = re.compile(r"^[a-z0-9][a-z0-9_-]*$")
_SHA256 = re.compile(r"^[0-9a-f]{64}$")
_SUM_LINE = re.compile(r"^([0-9a-f]{64}) [ *](\S+)$")
_DIRECTIVE = "==== "


class NpmPackageError(Exception):
    def __init__(self, where: str, message: str) -> None:
        super().__init__(f"{where}: {message}")


@dataclass(frozen=True)
class Patch:
    name: str
    anchor: str
    replacement: str


@dataclass(frozen=True)
class Identity:
    package: str
    command: str
    version: str
    tag: str
    npm_name: str


def expected_files(command: str) -> frozenset[str]:
    """Every file dist 0.34.0 writes under `package/` for one command; only
    `README.md` depends on the crate having one."""
    return frozenset({
        ".gitignore", "LICENSE", "SOURCE.txt", "THIRD-PARTY-NOTICES.md", "binary-install.js", "binary.js",
        "install.js", "npm-shrinkwrap.json", "package.json", f"run-{command}.js",
    })


def run_js(command: str) -> str:
    return f'#!/usr/bin/env node\n\nconst {{ run }} = require("./binary");\nrun("{command}");\n'


def download_base(tag: str) -> str:
    return f"{REPOSITORY_URL}/releases/download/{tag}"


def archive_name(package: str, target: str) -> str:
    return f"{package}-{target}.tar.xz"


def output_name(package: str) -> str:
    return f"{package}-npm-package.tgz"


# ---------------------------------------------------------------------------
# Patches


def parse_patches(text: str, source: str) -> list[Patch]:
    """Blocks of `==== patch NAME`, `==== anchor`, verbatim text, `==== replacement`,
    verbatim text, `==== end`. Outside blocks only blank and `#` lines are allowed."""
    patches: list[Patch] = []
    state = "outside"
    name = ""
    anchor: list[str] = []
    replacement: list[str] = []
    for number, line in enumerate(text.splitlines(keepends=True), 1):
        where = f"{source}:{number}"
        directive = line.rstrip("\n") if line.startswith(_DIRECTIVE) else None
        if state == "outside":
            if directive is None:
                if line.strip() and not line.startswith("#"):
                    raise NpmPackageError(where, f"text outside a patch block: {line.rstrip()!r}")
                continue
            match = re.fullmatch(r"==== patch ([a-z0-9-]+)", directive)
            if not match:
                raise NpmPackageError(where, f"expected '==== patch NAME', found {directive!r}")
            name = match.group(1)
            if any(p.name == name for p in patches):
                raise NpmPackageError(where, f"patch {name!r} is declared twice")
            anchor, replacement = [], []
            state = "header"
        elif state == "header":
            if directive != "==== anchor":
                raise NpmPackageError(where, f"patch {name!r} must continue with '==== anchor'")
            state = "anchor"
        elif state == "anchor":
            if directive is None:
                anchor.append(line)
            elif directive == "==== replacement":
                state = "replacement"
            else:
                raise NpmPackageError(where, f"patch {name!r}: expected '==== replacement', found {directive!r}")
        elif state == "replacement":
            if directive is None:
                replacement.append(line)
            elif directive == "==== end":
                if not anchor:
                    raise NpmPackageError(where, f"patch {name!r} has an empty anchor")
                patches.append(Patch(name, "".join(anchor), "".join(replacement)))
                state = "outside"
            else:
                raise NpmPackageError(where, f"patch {name!r}: expected '==== end', found {directive!r}")
    if state != "outside":
        raise NpmPackageError(source, f"patch {name!r} is not closed with '==== end'")
    if not patches:
        raise NpmPackageError(source, "declares no patches")
    return patches


def load_patches(directory: Path = PATCH_DIR) -> dict[str, list[Patch]]:
    loaded = {}
    for name in PATCHED_FILES:
        path = directory / f"{name}.patch"
        try:
            text = path.read_text(encoding="utf-8")
        except (OSError, UnicodeDecodeError) as error:
            raise NpmPackageError(path.as_posix(), f"cannot read the checked-in patch: {error}") from None
        loaded[name] = parse_patches(text, path.as_posix())
    return loaded


def apply_patches(text: str, patches: list[Patch], source: str) -> str:
    """Each anchor must occur exactly once in the text as patched so far."""
    for patch in patches:
        count = text.count(patch.anchor)
        if count != 1:
            raise NpmPackageError(source, f"patch anchor {patch.name!r} must occur exactly once, found {count}; "
                                  f"is this dist {DIST_VERSION}'s template?")
        text = text.replace(patch.anchor, patch.replacement, 1)
    return text


# ---------------------------------------------------------------------------
# Inputs


def _strict_pairs(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
    result: dict[str, Any] = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate key {key!r}")
        result[key] = value
    return result


def _nonfinite(token: str) -> Any:
    raise ValueError(f"nonfinite constant {token}")


def load_json(data: bytes, source: str) -> Any:
    try:
        return json.loads(data.decode("utf-8"), object_pairs_hook=_strict_pairs, parse_constant=_nonfinite)
    except (UnicodeDecodeError, ValueError) as error:
        raise NpmPackageError(source, f"is not valid JSON: {error}") from None


def _string(value: Any, where: str) -> str:
    if not isinstance(value, str) or not value:
        raise NpmPackageError(where, f"must be a nonempty string, found {value!r}")
    return value


def selection_identity(selection: Mapping[str, Any]) -> Identity:
    """The fields of a verified selection this package depends on."""
    if not isinstance(selection, Mapping):
        raise NpmPackageError("selection", f"must be an object, found {type(selection).__name__}")
    package = _string(selection.get("package"), "selection.package")
    command = _string(selection.get("command"), "selection.command")
    if not _COMMAND.match(command):
        raise NpmPackageError("selection.command", f"{command!r} is not a plain command name")
    version = _string(selection.get("version"), "selection.version")
    tag = _string(selection.get("tag"), "selection.tag")
    channels = selection.get("channels")
    if not isinstance(channels, Mapping):
        raise NpmPackageError("selection.channels", f"must be an object, found {channels!r}")
    npm_name = _string(channels.get("npm"), "selection.channels.npm")
    targets = selection.get("targets")
    if not isinstance(targets, list) or sorted(targets, key=str) != sorted(TARGETS) or len(set(targets)) != len(targets):
        raise NpmPackageError("selection.targets", f"must be exactly {sorted(TARGETS)}, found {targets!r}")
    return Identity(package, command, version, tag, npm_name)


def target_checksums(identity: Identity, archive_sha256: Mapping[str, str]) -> dict[str, str]:
    """Each target's archive digest; other entries of `sha256.sum` are ignored."""
    digests = {}
    for target in TARGETS:
        name = archive_name(identity.package, target)
        digest = archive_sha256.get(name)
        if digest is None:
            raise NpmPackageError("archive checksums", f"have no SHA-256 for {name}")
        if not isinstance(digest, str) or not _SHA256.match(digest):
            raise NpmPackageError("archive checksums", f"{name}: {digest!r} is not a lowercase SHA-256")
        digests[target] = digest
    return digests


def read_checksums(path: Path) -> dict[str, str]:
    """dist's `sha256.sum` (`<sha256> *<name>` lines, blank lines ignored), in
    the same shape as `distribution.read_checksums`."""
    source = path.as_posix()
    try:
        text = path.read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError) as error:
        raise NpmPackageError(source, f"cannot read dist's checksums: {error}") from None
    sums: dict[str, str] = {}
    for number, line in enumerate(text.splitlines(), 1):
        if not line:
            continue
        match = _SUM_LINE.match(line)
        if not match:
            raise NpmPackageError(f"{source}:{number}", f"is not '<sha256> *<name>': {line!r}")
        if match.group(2) in sums:
            raise NpmPackageError(f"{source}:{number}", f"lists {match.group(2)!r} twice")
        sums[match.group(2)] = match.group(1)
    return sums


# ---------------------------------------------------------------------------
# Container


def read_container(raw: Path, command: str) -> dict[str, bytes]:
    """Every file under `package/`, keyed by its name there, after checking the
    container's shape. Nothing in it is interpreted here."""
    source = raw.as_posix()
    try:
        data = raw.read_bytes()
    except OSError as error:
        raise NpmPackageError(source, f"cannot read: {error}") from None
    if data[:2] != b"\x1f\x8b":
        raise NpmPackageError(source, "is not a gzip file")
    files: dict[str, bytes] = {}
    seen: set[str] = set()
    try:
        with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as archive:
            for member in archive.getmembers():
                where = f"{source}: member {member.name!r}"
                if member.name in seen:
                    raise NpmPackageError(where, "is a duplicate name")
                seen.add(member.name)
                parts = member.name.split("/")
                if member.name.startswith("/") or "\\" in member.name or any(p in ("", ".", "..") for p in parts):
                    raise NpmPackageError(where, "is not a plain relative path")
                if parts[0] != ROOT:
                    raise NpmPackageError(where, f"is outside the single {ROOT}/ root")
                if len(parts) == 1:
                    if not member.isdir():
                        raise NpmPackageError(where, "the root must be a directory")
                    continue
                if len(parts) != 2:
                    raise NpmPackageError(where, f"is not directly under {ROOT}/")
                if not member.isreg():
                    raise NpmPackageError(where, f"is not a regular file (tar type {member.type!r})")
                extracted = archive.extractfile(member)
                if extracted is None:
                    raise NpmPackageError(where, "has no readable contents")
                files[parts[1]] = extracted.read()
    except (tarfile.TarError, EOFError, OSError, zlib.error) as error:
        raise NpmPackageError(source, f"is not a readable gzip tar: {error}") from None
    required = expected_files(command)
    missing = sorted(required - files.keys())
    unexpected = sorted(files.keys() - required - OPTIONAL_FILES)
    if missing:
        raise NpmPackageError(source, f"is missing {', '.join(f'{ROOT}/{n}' for n in missing)}")
    if unexpected:
        raise NpmPackageError(source, f"has unexpected files {', '.join(f'{ROOT}/{n}' for n in unexpected)}")
    return files


# ---------------------------------------------------------------------------
# Metadata


def _expect(actual: Any, expected: Any, where: str) -> None:
    if actual != expected:
        raise NpmPackageError(where, f"must be {expected!r}, found {actual!r}")


def check_manifest(manifest: Any, identity: Identity, source: str = f"{ROOT}/package.json") -> None:
    if not isinstance(manifest, dict):
        raise NpmPackageError(source, "must be a JSON object")
    missing = sorted(REQUIRED_KEYS - manifest.keys())
    if missing:
        raise NpmPackageError(source, f"is missing {missing}")
    unexpected = sorted(manifest.keys() - REQUIRED_KEYS - OPTIONAL_KEYS)
    if unexpected:
        raise NpmPackageError(source, f"has unexpected fields {unexpected}")
    for key in sorted(OPTIONAL_STRING_KEYS & manifest.keys()):
        _string(manifest[key], f"{source}: {key}")
    if "keywords" in manifest and (not isinstance(manifest["keywords"], list)
                                   or not all(isinstance(k, str) for k in manifest["keywords"])):
        raise NpmPackageError(f"{source}: keywords", "must be a list of strings")
    _expect(manifest["name"], identity.npm_name, f"{source}: name")
    _expect(manifest["version"], identity.version, f"{source}: version")
    _expect(manifest["bin"], {identity.command: f"run-{identity.command}.js"}, f"{source}: bin")
    _expect(manifest["scripts"], SCRIPTS, f"{source}: scripts")
    _expect(manifest["dependencies"], DEPENDENCIES, f"{source}: dependencies")
    _expect(manifest["devDependencies"], DEV_DEPENDENCIES, f"{source}: devDependencies")
    _expect(manifest["repository"], REPOSITORY_URL, f"{source}: repository")
    _expect(manifest["artifactDownloadUrls"], [download_base(identity.tag)], f"{source}: artifactDownloadUrls")
    _expect(manifest["glibcMinimum"], GLIBC_MINIMUM, f"{source}: glibcMinimum")
    platforms = manifest["supportedPlatforms"]
    if not isinstance(platforms, dict):
        raise NpmPackageError(f"{source}: supportedPlatforms", "must be an object")
    extra = sorted(platforms.keys() - set(TARGETS))
    absent = sorted(set(TARGETS) - platforms.keys())
    if extra or absent:
        raise NpmPackageError(f"{source}: supportedPlatforms",
                              f"must map exactly {sorted(TARGETS)}; unexpected {extra}, missing {absent}")
    for target in TARGETS:
        _expect(platforms[target], {
            "artifactName": archive_name(identity.package, target),
            "bins": {identity.command: identity.command},
            "zipExt": ".tar.xz",
        }, f"{source}: supportedPlatforms.{target}")


def check_shrinkwrap(shrinkwrap: Any, manifest: Mapping[str, Any], source: str = f"{ROOT}/npm-shrinkwrap.json") -> None:
    """The lockfile describes the same package as the manifest and pins only
    the template's dependencies."""
    if not isinstance(shrinkwrap, dict):
        raise NpmPackageError(source, "must be a JSON object")
    _expect(shrinkwrap.get("lockfileVersion"), 3, f"{source}: lockfileVersion")
    _expect(shrinkwrap.get("requires"), True, f"{source}: requires")
    _expect(shrinkwrap.get("name"), manifest["name"], f"{source}: name")
    _expect(shrinkwrap.get("version"), manifest["version"], f"{source}: version")
    packages = shrinkwrap.get("packages")
    if not isinstance(packages, dict):
        raise NpmPackageError(f"{source}: packages", "must be an object")
    _expect(set(packages), set(SHRINKWRAP_PACKAGES), f"{source}: packages keys")
    root = packages[""]
    if not isinstance(root, dict):
        raise NpmPackageError(f"{source}: packages.\"\"", "must be an object")
    for key in ("name", "version", "bin", "dependencies", "devDependencies", "engines", "license"):
        _expect(root.get(key), manifest.get(key), f"{source}: packages.\"\".{key}")
    _expect(root.get("hasInstallScript"), True, f"{source}: packages.\"\".hasInstallScript")
    for path in sorted(SHRINKWRAP_PACKAGES - {""}):
        entry = packages[path]
        where = f"{source}: packages.{path}"
        if not isinstance(entry, dict):
            raise NpmPackageError(where, "must be an object")
        dependency = path.removeprefix("node_modules/")
        version = _string(entry.get("version"), f"{where}.version")
        _expect(entry.get("resolved"), f"https://registry.npmjs.org/{dependency}/-/{dependency}-{version}.tgz",
                f"{where}.resolved")
        integrity = _string(entry.get("integrity"), f"{where}.integrity")
        if not integrity.startswith("sha512-"):
            raise NpmPackageError(f"{where}.integrity", f"must be a sha512 integrity, found {integrity!r}")
        _expect(entry.get("dev", False), dependency in DEV_DEPENDENCIES, f"{where}.dev")


def _text(files: Mapping[str, bytes], name: str) -> str:
    try:
        return files[name].decode("utf-8")
    except UnicodeDecodeError as error:
        raise NpmPackageError(f"{ROOT}/{name}", f"is not UTF-8: {error}") from None


def render_manifest(manifest: Mapping[str, Any]) -> bytes:
    """dist's own layout: sorted keys, two-space indent, no final newline."""
    return json.dumps(manifest, indent=2, sort_keys=True, ensure_ascii=False).encode("utf-8")


# ---------------------------------------------------------------------------
# Output


def pack(files: Mapping[str, bytes]) -> bytes:
    """A gzip tar of `package/` and its files in sorted order, with fixed
    owner, mode, and timestamps and a gzip header without name or time."""
    buffer = io.BytesIO()
    with tarfile.open(fileobj=buffer, mode="w", format=tarfile.USTAR_FORMAT) as archive:
        def member(name: str, kind: bytes, mode: int, size: int) -> tarfile.TarInfo:
            info = tarfile.TarInfo(name)
            info.type, info.mode, info.size, info.mtime = kind, mode, size, FIXED_MTIME
            info.uid = info.gid = 0
            info.uname = info.gname = ""
            return info
        archive.addfile(member(ROOT, tarfile.DIRTYPE, 0o755, 0))
        for name in sorted(files):
            data = files[name]
            archive.addfile(member(f"{ROOT}/{name}", tarfile.REGTYPE, 0o644, len(data)), io.BytesIO(data))
    out = io.BytesIO()
    with gzip.GzipFile(filename="", mode="wb", fileobj=out, compresslevel=9, mtime=0) as stream:
        stream.write(buffer.getvalue())
    return out.getvalue()


def _write_atomic(path: Path, data: bytes) -> None:
    descriptor, temporary = tempfile.mkstemp(prefix=f".{path.name}.", dir=path.parent)
    try:
        with os.fdopen(descriptor, "wb") as stream:
            stream.write(data)
        os.chmod(temporary, 0o644)
        os.replace(temporary, path)
    except BaseException:
        Path(temporary).unlink(missing_ok=True)
        raise


def harden(raw: Path, selection: Mapping[str, Any], archive_sha256: Mapping[str, str], output_dir: Path,
           *, patch_dir: Path = PATCH_DIR) -> Path:
    """Validate dist's raw npm package against the selection, embed the
    verified archive checksums, apply the checked-in patches, and write the
    deterministic `{package}-npm-package.tgz` in `output_dir`. `archive_sha256`
    is dist's `sha256.sum` after `installers.py check-sums` verified it."""
    identity = selection_identity(selection)
    expected_raw = f"{identity.package}-npm-package.tar.gz"
    if raw.name != expected_raw:
        raise NpmPackageError(raw.as_posix(), f"is not dist's npm artifact {expected_raw}")
    digests = target_checksums(identity, archive_sha256)
    patches = load_patches(patch_dir)
    files = read_container(raw, identity.command)

    manifest = load_json(files["package.json"], f"{ROOT}/package.json")
    check_manifest(manifest, identity)
    shrinkwrap = load_json(files["npm-shrinkwrap.json"], f"{ROOT}/npm-shrinkwrap.json")
    check_shrinkwrap(shrinkwrap, manifest)
    _expect(_text(files, "install.js"), INSTALL_JS, f"{ROOT}/install.js")
    run_name = f"run-{identity.command}.js"
    _expect(_text(files, run_name), run_js(identity.command), f"{ROOT}/{run_name}")
    _expect(_text(files, ".gitignore"), GITIGNORE, f"{ROOT}/.gitignore")

    hardened = dict(files)
    for name in PATCHED_FILES:
        hardened[name] = apply_patches(_text(files, name), patches[name], f"{ROOT}/{name}").encode("utf-8")
    for target, digest in digests.items():
        manifest["supportedPlatforms"][target]["sha256"] = digest
    hardened["package.json"] = render_manifest(manifest)

    try:
        output_dir.mkdir(parents=True, exist_ok=True)
        output = output_dir / output_name(identity.package)
        _write_atomic(output, pack(hardened))
    except OSError as error:
        raise NpmPackageError(output_dir.as_posix(), f"cannot write the package: {error}") from None
    return output


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    commands = parser.add_subparsers(dest="command", required=True)
    harden_cmd = commands.add_parser("harden", help="validate, patch, and repack dist's raw npm package")
    harden_cmd.add_argument("--raw", type=Path, required=True, help="dist's {package}-npm-package.tar.gz")
    harden_cmd.add_argument("--selection", type=Path, required=True, help="the verified selection JSON")
    harden_cmd.add_argument("--checksums", type=Path, required=True, help="dist's sha256.sum, already verified")
    harden_cmd.add_argument("--output-dir", type=Path, required=True)
    args = parser.parse_args(argv)
    try:
        try:
            selection_data = args.selection.read_bytes()
        except OSError as error:
            raise NpmPackageError(args.selection.as_posix(), f"cannot read: {error}") from None
        selection = load_json(selection_data, args.selection.as_posix())
        output = harden(args.raw, selection, read_checksums(args.checksums), args.output_dir)
        data = output.read_bytes()
    except (NpmPackageError, OSError) as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    identity = selection_identity(selection)
    report = {
        "output": output.as_posix(),
        "name": identity.npm_name,
        "version": identity.version,
        "size": len(data),
        "sha256": hashlib.sha256(data).hexdigest(),
        "dist": DIST_VERSION,
    }
    print(json.dumps(report, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
