#!/usr/bin/env python3
"""Wrap one inspected release archive's command in a platform wheel for PyPI.

The wheel carries the archive's exact command bytes as a script, the license,
the third-party notices, and `SOURCE.txt`; it contains no Python code and is
never repaired or relinked. Every wheel needs an audit before it is written:

- macOS: the target build's native linkage inspection report
  (`inspect-{package}-{target}.json` from `inspect_archive.py archive`), whose
  Mach-O deployment target must be at or below the wheel's macOS 15.0 tag.
- Linux: `auditwheel==6.8.2 show --json` run on an intermediate
  `py3-none-linux_{arch}` wheel with the same bytes, whose overall policy must
  be `manylinux_2_{N}_{arch}` with `N <= 35`.

The audit is retained as `{out-dir}/audits/{target}.json` whenever one was
produced, including when it refuses the wheel. `claudine-cli` keeps its `uv`
channel disabled for this reason: its Linux build links `libasound.so.2`
(permitted by `package_extras` in `.github/distribution/build-images.json`),
which no manylinux policy allows as an external library, so its audit refuses
the wheel; compliance would need bundling or relinking, which this step never
does.

Wheel layout follows https://packaging.python.org/en/latest/specifications/binary-distribution-format/
and Core Metadata 2.4. Stdlib plus `packaging==25.0`, Python 3.10-compatible:
it runs in the pinned Ubuntu 22.04 build container and on macOS runners.

    pypi_wheel.py build --archive A --selection S.json --target T --out-dir D
                        [--inspection-report R]   (macOS targets)
                        [--auditwheel PATH]       (Linux targets)

Prints a result JSON and writes it to `D/wheel-{target}.json`. Exit status is
0 when the wheel is written, 1 when the audit refuses it (the result JSON then
has `status: refused` and the reasons), and 2 on invalid input, in which case
nothing is written.
"""

from __future__ import annotations

import argparse
import base64
import hashlib
import io
import json
import os
import re
import subprocess
import sys
import tempfile
import zipfile
from dataclasses import dataclass
from pathlib import Path, PurePosixPath
from typing import Any, Callable, Dict, List, Mapping, Optional, Sequence, Tuple

from packaging.licenses import InvalidLicenseExpression, canonicalize_license_expression

import inspect_archive

GENERATOR = "rusty-biscuit pypi_wheel.py 1"
RESULT_SCHEMA_VERSION = 1
CANONICAL_URL = inspect_archive.CANONICAL_URL
LICENSE_FILES = ("LICENSE", "THIRD-PARTY-NOTICES.md")
# Pinned so the same inputs give the same bytes; 1980-01-01 is ZIP's epoch.
ZIP_DATE_TIME = (1980, 1, 1, 0, 0, 0)
ZIP_LEVEL = 9
ZIP_UNIX = 3
FILE_MODE = 0o100644
SCRIPT_MODE = 0o100755
AUDIT_TIMEOUT = 300

# target -> (wheel tag, binary format, CPU as inspect_archive.identify_binary names it)
TARGETS: Dict[str, Tuple[str, str, str]] = {
    "aarch64-apple-darwin": ("py3-none-macosx_15_0_arm64", "macho", "arm64"),
    "x86_64-apple-darwin": ("py3-none-macosx_15_0_x86_64", "macho", "x86_64"),
    "aarch64-unknown-linux-gnu": ("py3-none-manylinux_2_35_aarch64", "elf", "aarch64"),
    "x86_64-unknown-linux-gnu": ("py3-none-manylinux_2_35_x86_64", "elf", "x86_64"),
}
MACOS_FLOOR = (15, 0)
MANYLINUX_FLOOR = (2, 35)

_NAME = re.compile(r"[A-Za-z0-9][A-Za-z0-9._-]*")
_PYPI_NAME = re.compile(r"[A-Za-z0-9]([A-Za-z0-9._-]*[A-Za-z0-9])?")
_STABLE = re.compile(r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)")
_COMMIT = re.compile(r"[0-9a-f]{40}")
_MANYLINUX = re.compile(r"manylinux_([0-9]+)_([0-9]+)_([a-z0-9_]+)")

# Runs `auditwheel show --json` on a wheel: (exit status, stdout).
AuditRunner = Callable[[Path], Tuple[int, str]]


class WheelInputError(Exception):
    """An input the builder cannot use (exit 2); nothing was written."""


class WheelRefused(Exception):
    """The audit refuses the wheel (exit 1). `audit` is the retained audit
    file, or None when the audit tool produced nothing."""

    def __init__(self, reasons: List[str], audit: Optional[Path]) -> None:
        super().__init__("; ".join(reasons))
        self.reasons = reasons
        self.audit = audit


@dataclass(frozen=True)
class WheelResult:
    target: str
    tag: str
    filename: str
    path: Path
    size: int
    sha256: str
    audit_path: Path
    audit_sha256: str
    audit_kind: str

    def as_json(self, out_dir: Path) -> Dict[str, Any]:
        """Paths are relative to `out_dir`, so the record survives a move."""
        return {"schema_version": RESULT_SCHEMA_VERSION, "status": "built", "target": self.target, "tag": self.tag,
                "wheel": self.filename, "size": self.size, "sha256": self.sha256,
                "audit": self.audit_path.relative_to(out_dir).as_posix(), "audit_sha256": self.audit_sha256,
                "audit_kind": self.audit_kind}


@dataclass(frozen=True)
class _Selection:
    package: str
    command: str
    version: str
    tag: str
    commit: str
    package_dir: str
    name: str
    license: str

    @property
    def stem(self) -> str:
        return f"{self.name.replace('-', '_')}-{self.version}"

    @property
    def source_url(self) -> str:
        # The same tagged tree URL `distribution.py source_text` writes into SOURCE.txt.
        return f"{CANONICAL_URL}/tree/{self.tag}/{self.package_dir}"


# ---------------------------------------------------------------------------
# Inputs
# ---------------------------------------------------------------------------


def load_json(text: str, source: str) -> Any:
    """Strict JSON: duplicate keys and NaN/Infinity are errors."""
    try:
        return json.loads(text, object_pairs_hook=inspect_archive._no_duplicates,
                          parse_constant=inspect_archive._no_constant)
    except ValueError as error:
        raise ValueError(f"{source}: invalid JSON: {error}") from None


def _string(record: Mapping[str, Any], path: Sequence[str], source: str) -> str:
    node: Any = record
    for part in path:
        node = node.get(part, inspect_archive._ABSENT) if isinstance(node, dict) else inspect_archive._ABSENT
    where = f"{source}: {'.'.join(path)}"
    if node is inspect_archive._ABSENT:
        raise WheelInputError(f"{where}: is required")
    if node is None:
        raise WheelInputError(f"{where}: must not be null")
    if not isinstance(node, str):
        raise WheelInputError(f"{where}: must be a string, found {inspect_archive._type_name(node)}")
    if not node.strip():
        raise WheelInputError(f"{where}: must not be empty")
    return node


def parse_selection(selection: Any, source: str = "selection") -> _Selection:
    """The fields of a preflight selection a wheel needs, each validated."""
    if not isinstance(selection, dict):
        raise WheelInputError(f"{source}: must be a mapping, found {inspect_archive._type_name(selection)}")
    package = _string(selection, ["package"], source)
    command = _string(selection, ["command"], source)
    for field, value in (("package", package), ("command", command)):
        if not _NAME.fullmatch(value):
            raise WheelInputError(f"{source}: {field}: {value!r} must match {_NAME.pattern}")
    version = _string(selection, ["version"], source)
    if not _STABLE.fullmatch(version):
        raise WheelInputError(f"{source}: version: {version!r} must be a stable MAJOR.MINOR.PATCH version for uv")
    tag = _string(selection, ["tag"], source)
    if tag != f"{package}-v{version}":
        raise WheelInputError(f"{source}: tag: {tag!r} is not {package}-v{version}")
    commit = _string(selection, ["commit"], source)
    if not _COMMIT.fullmatch(commit):
        raise WheelInputError(f"{source}: commit: {commit!r} must be 40 lowercase hex digits")
    manifest = _string(selection, ["manifest_path"], source)
    manifest_path = PurePosixPath(manifest)
    if (manifest_path.is_absolute() or "\\" in manifest or manifest_path.name != "Cargo.toml"
            or any(part in ("..", ".") for part in manifest.split("/")) or manifest_path.parent == PurePosixPath(".")):
        raise WheelInputError(f"{source}: manifest_path: {manifest!r} must be a relative path to a package's Cargo.toml")
    channels = selection.get("channels", inspect_archive._ABSENT)
    if not isinstance(channels, dict):
        found = "absent" if channels is inspect_archive._ABSENT else inspect_archive._type_name(channels)
        raise WheelInputError(f"{source}: channels: must be a mapping, found {found}")
    name = _string(selection, ["channels", "uv"], source)
    canonical = re.sub(r"[-_.]+", "-", name).lower()
    if not _PYPI_NAME.fullmatch(name) or canonical != name:
        raise WheelInputError(f"{source}: channels.uv: {name!r} must be a canonical PyPI name"
                              + (f" ({canonical!r})" if _PYPI_NAME.fullmatch(name) else ""))
    license = _string(selection, ["license"], source)
    try:
        canonical_license = canonicalize_license_expression(license)
    except InvalidLicenseExpression as error:
        raise WheelInputError(f"{source}: license: {license!r} is not a valid SPDX license expression: {error}") from None
    # The stored selection's string is what bundle readback compares with the
    # wheel's METADATA, so it must already be the canonical form.
    if canonical_license != license:
        raise WheelInputError(f"{source}: license: {license!r} must be the canonical SPDX form {canonical_license!r}")
    return _Selection(package, command, version, tag, commit, manifest_path.parent.as_posix(), name, license)


def read_archive(archive: Path, chosen: _Selection, target: str) -> Tuple[Dict[str, bytes], bytes]:
    """The archive's validated members by name, after `inspect_archive.check_archive`
    accepts every member and the command matches the target's format and CPU,
    and the canonical JSON of its member listing (as an inspection report records it)."""
    report = inspect_archive.Report("wheel-archive", archive=archive.name)
    members: Dict[str, bytes] = {}
    inspect_archive.check_archive(archive, chosen.package, chosen.command, target, chosen.tag, report, members=members)
    if report.failures:
        details = "; ".join(f"{f['where']}: {f['reason']}" for f in report.failures)
        raise WheelInputError(f"{archive}: the archive fails inspection: {details}")
    _tag, binary_format, arch = TARGETS[target]
    found = inspect_archive.identify_binary(members[chosen.command])
    if "error" in found or found.get("format") != binary_format or found.get("arch") != arch:
        raise WheelInputError(f"{archive}: {chosen.command} is {found}, expected a {binary_format} {arch} executable")
    source = members["SOURCE.txt"].decode("utf-8")
    for url in (chosen.source_url, f"{CANONICAL_URL}/commit/{chosen.commit}"):
        if not re.search(rf"{re.escape(url)}(?=\s|$)", source):
            raise WheelInputError(f"{archive}: SOURCE.txt does not name the selection's {url}")
    return members, json.dumps(report.data["entries"], sort_keys=True).encode()


# ---------------------------------------------------------------------------
# Wheel bytes
# ---------------------------------------------------------------------------


def _record_hash(data: bytes) -> str:
    return "sha256=" + base64.urlsafe_b64encode(hashlib.sha256(data).digest()).rstrip(b"=").decode("ascii")


def wheel_filename(chosen: _Selection, tag: str) -> str:
    return f"{chosen.stem}-{tag}.whl"


def wheel_bytes(chosen: _Selection, members: Mapping[str, bytes], tag: str) -> bytes:
    """A deterministic wheel: sorted entries with RECORD last, fixed times
    and modes, and one compression level."""
    dist_info = f"{chosen.stem}.dist-info"
    script = f"{chosen.stem}.data/scripts/{chosen.command}"
    metadata = "".join(f"{key}: {value}\n" for key, value in (
        ("Metadata-Version", "2.4"), ("Name", chosen.name), ("Version", chosen.version),
        ("License-Expression", chosen.license), *(("License-File", name) for name in LICENSE_FILES),
        ("Project-URL", f"Source, {chosen.source_url}")))
    wheel = f"Wheel-Version: 1.0\nGenerator: {GENERATOR}\nRoot-Is-Purelib: false\nTag: {tag}\n"
    files: Dict[str, bytes] = {
        script: members[chosen.command],
        f"{dist_info}/METADATA": metadata.encode("utf-8"),
        f"{dist_info}/WHEEL": wheel.encode("utf-8"),
        f"{dist_info}/SOURCE.txt": members["SOURCE.txt"],
        **{f"{dist_info}/licenses/{name}": members[name] for name in LICENSE_FILES},
    }
    record_name = f"{dist_info}/RECORD"
    order = sorted(files)
    record = "".join(f"{name},{_record_hash(files[name])},{len(files[name])}\n" for name in order) + f"{record_name},,\n"
    files[record_name] = record.encode("utf-8")
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, "w") as archive:
        for name in [*order, record_name]:
            info = zipfile.ZipInfo(name, date_time=ZIP_DATE_TIME)
            info.create_system = ZIP_UNIX
            info.external_attr = (SCRIPT_MODE if name == script else FILE_MODE) << 16
            info.compress_type = zipfile.ZIP_DEFLATED
            archive.writestr(info, files[name], compress_type=zipfile.ZIP_DEFLATED, compresslevel=ZIP_LEVEL)
    return buffer.getvalue()


def _write(path: Path, data: bytes) -> None:
    """Write through a sibling temporary file so a reader never sees a partial file."""
    path.parent.mkdir(parents=True, exist_ok=True)
    handle, temporary = tempfile.mkstemp(prefix=f".{path.name}.", dir=path.parent)
    try:
        with os.fdopen(handle, "wb") as stream:
            stream.write(data)
        # mkstemp creates 0600; a wheel and its audit are ordinary readable files.
        os.chmod(temporary, 0o644)
        os.replace(temporary, path)
    except BaseException:
        if os.path.exists(temporary):
            os.unlink(temporary)
        raise


# ---------------------------------------------------------------------------
# Audits
# ---------------------------------------------------------------------------


def check_inspection_report(text: str, chosen: _Selection, target: str, archive: Path, entries: bytes) -> List[str]:
    """Reasons a macOS inspection report does not vouch for this archive
    (empty when it does). The report must be `inspect_archive.py archive`'s
    passing report for this package, target, tag, and archive, list the same
    members, and record a Mach-O minimum macOS at or below the wheel tag's."""
    try:
        report = load_json(text, "inspection report")
    except ValueError as error:
        return [str(error)]
    if not isinstance(report, dict):
        return [f"inspection report: must be a mapping, found {inspect_archive._type_name(report)}"]
    reasons: List[str] = []
    expected = {"schema_version": inspect_archive.SCHEMA_VERSION, "mode": "archive", "archive": archive.name,
                "package": chosen.package, "command": chosen.command, "target": target, "tag": chosen.tag,
                "passed": True, "failures": []}
    for key, value in expected.items():
        found = report.get(key, inspect_archive._ABSENT)
        if found is inspect_archive._ABSENT:
            reasons.append(f"inspection report: {key}: is required")
        elif type(found) is not type(value) or found != value:
            reasons.append(f"inspection report: {key}: must be {value!r}, found {found!r}")
    if json.dumps(report.get("entries"), sort_keys=True).encode() != entries:
        reasons.append("inspection report: entries: do not match this archive's members")
    _tag, binary_format, arch = TARGETS[target]
    binary = report.get("binary")
    if not isinstance(binary, dict) or binary.get("format") != binary_format or binary.get("arch") != arch:
        reasons.append(f"inspection report: binary: must be a {binary_format} {arch} executable, found {binary!r}")
    linkage = report.get("linkage")
    minos = linkage.get("minos") if isinstance(linkage, dict) else None
    floor = inspect_archive.version_tuple(minos) if isinstance(minos, str) else None
    if floor is None:
        reasons.append(f"inspection report: linkage.minos: must be a dotted macOS version, found {minos!r}")
    elif floor > MACOS_FLOOR:
        reasons.append(f"inspection report: linkage.minos: {minos} is above the wheel tag's macOS "
                       f"{'.'.join(map(str, MACOS_FLOOR))}")
    return reasons


def _is_strings(value: Any) -> bool:
    return isinstance(value, list) and all(isinstance(item, str) for item in value)


def check_auditwheel(status: int, stdout: str, wheel: str, arch: str) -> List[str]:
    """Reasons an `auditwheel==6.8.2 show --json` result refuses the wheel
    (empty when it passes). The shape is `_output_json` in
    https://github.com/pypa/auditwheel/blob/6.8.2/src/auditwheel/main_show.py."""
    reasons: List[str] = [] if status == 0 else [f"auditwheel exited {status}"]
    try:
        result = load_json(stdout, "auditwheel result")
    except ValueError as error:
        return [*reasons, str(error)]
    if not isinstance(result, dict):
        return [*reasons, f"auditwheel result: must be a mapping, found {inspect_archive._type_name(result)}"]

    def field(key: str, check: Callable[[Any], bool], expected: str) -> Any:
        value = result.get(key, inspect_archive._ABSENT)
        if value is inspect_archive._ABSENT:
            reasons.append(f"auditwheel result: {key}: is required")
            return inspect_archive._ABSENT
        if not check(value):
            reasons.append(f"auditwheel result: {key}: must be {expected}, found {value!r}")
            return inspect_archive._ABSENT
        return value

    if "error" in result:
        reasons.append(f"auditwheel result: error: {result['error']!r}")
    field("version", lambda v: type(v) is int and v == 1, "1")
    field("wheel", lambda v: v == wheel, repr(wheel))
    field("pure", lambda v: v is False, "false (a platform wheel)")
    overall = field("overall_tag", lambda v: isinstance(v, str) and v != "", "a policy name")
    field("sym_tag", lambda v: isinstance(v, str) and v != "", "a policy name")
    for flag in ("pyfpe", "ucs2", "unsupported_isa"):
        field(flag, lambda v: v is False, "false")
    field("versioned_symbols", lambda v: isinstance(v, dict) and all(_is_strings(s) for s in v.values()),
          "a mapping of library to symbol versions")
    # The external libraries no manylinux policy allows; an empty map is the compliant case.
    libs = field("external_libs", lambda v: isinstance(v, dict) and all(p is None or isinstance(p, str) for p in v.values()),
                 "a mapping of library to path or null")
    field("policy_upgrades", lambda v: isinstance(v, dict), "a mapping")
    if isinstance(libs, dict) and libs:
        reasons.append(f"auditwheel result: external_libs: the executable links {sorted(libs)}, "
                       "which manylinux does not allow; the wheel is never repaired")
    if isinstance(overall, str):
        match = _MANYLINUX.fullmatch(overall)
        if match is None:
            reasons.append(f"auditwheel result: overall_tag: {overall!r} is not a manylinux_X_Y policy")
        elif match.group(3) != arch:
            reasons.append(f"auditwheel result: overall_tag: {overall!r} is for {match.group(3)}, not {arch}")
        elif (int(match.group(1)), int(match.group(2))) > MANYLINUX_FLOOR:
            reasons.append(f"auditwheel result: overall_tag: {overall!r} needs a newer glibc than manylinux_"
                           f"{MANYLINUX_FLOOR[0]}_{MANYLINUX_FLOOR[1]}")
    return reasons


def auditwheel_runner(executable: Path) -> AuditRunner:
    """Runs the pinned auditwheel at `executable`; a missing or hung tool is a refusal."""

    def run(wheel: Path) -> Tuple[int, str]:
        result = subprocess.run([str(executable), "show", "--json", str(wheel)], capture_output=True, text=True,
                                timeout=AUDIT_TIMEOUT, check=False, stdin=subprocess.DEVNULL)
        if result.stderr.strip():
            print(f"pypi_wheel.py: auditwheel: {result.stderr.strip()}", file=sys.stderr)
        return result.returncode, result.stdout

    return run


# ---------------------------------------------------------------------------
# Builder
# ---------------------------------------------------------------------------


def build_wheel(archive: Path, selection: Any, target: str, out_dir: Path, *,
                inspection_report: Optional[Path] = None, auditwheel: Optional[AuditRunner] = None) -> WheelResult:
    """Write `{out_dir}/{dist}-{version}-{tag}.whl` and `{out_dir}/audits/{target}.json`.

    A macOS target takes `inspection_report`, a Linux target `auditwheel`.
    Raises `WheelInputError` before writing anything, or `WheelRefused` with
    the audit retained and no wheel written."""
    if target not in TARGETS:
        raise WheelInputError(f"target: {target!r} is not one of {sorted(TARGETS)}")
    tag, binary_format, arch = TARGETS[target]
    macos = binary_format == "macho"
    if macos and (inspection_report is None or auditwheel is not None):
        raise WheelInputError(f"target {target}: a macOS wheel takes the inspection report and no auditwheel")
    if not macos and (auditwheel is None or inspection_report is not None):
        raise WheelInputError(f"target {target}: a Linux wheel takes auditwheel and no inspection report")
    chosen = parse_selection(selection)
    members, entries = read_archive(archive, chosen, target)
    audit_path = out_dir / "audits" / f"{target}.json"
    if macos:
        assert inspection_report is not None
        try:
            audit = inspection_report.read_bytes()
            text = audit.decode("utf-8")
        except (OSError, UnicodeDecodeError) as error:
            raise WheelInputError(f"{inspection_report}: cannot read the inspection report: {error}") from None
        _write(audit_path, audit)
        reasons = check_inspection_report(text, chosen, target, archive, entries)
    else:
        assert auditwheel is not None
        linux_tag = f"py3-none-linux_{arch}"
        with tempfile.TemporaryDirectory(prefix="pypi-wheel-") as scratch:
            intermediate = Path(scratch) / wheel_filename(chosen, linux_tag)
            intermediate.write_bytes(wheel_bytes(chosen, members, linux_tag))
            try:
                status, stdout = auditwheel(intermediate)
            except (OSError, subprocess.TimeoutExpired) as error:
                raise WheelRefused([f"auditwheel could not run: {error}"], None) from None
        audit = stdout.encode("utf-8")
        _write(audit_path, audit)
        reasons = check_auditwheel(status, stdout, intermediate.name, arch)
    if reasons:
        raise WheelRefused(reasons, audit_path)
    data = wheel_bytes(chosen, members, tag)
    path = out_dir / wheel_filename(chosen, tag)
    _write(path, data)
    return WheelResult(target=target, tag=tag, filename=path.name, path=path, size=len(data),
                       sha256=hashlib.sha256(data).hexdigest(), audit_path=audit_path,
                       audit_sha256=hashlib.sha256(audit).hexdigest(),
                       audit_kind="inspection" if macos else "auditwheel")


def main(argv: Optional[Sequence[str]] = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = parser.add_subparsers(dest="mode", required=True)
    build = sub.add_parser("build", help="build one target's wheel from its inspected archive")
    build.add_argument("--archive", type=Path, required=True)
    build.add_argument("--selection", type=Path, required=True, help="the preflight selection JSON")
    build.add_argument("--target", required=True)
    build.add_argument("--out-dir", type=Path, required=True)
    build.add_argument("--inspection-report", type=Path, help="macOS: inspect-{package}-{target}.json")
    build.add_argument("--auditwheel", type=Path, help="Linux: the pinned auditwheel 6.8.2 executable")
    args = parser.parse_args(argv)
    try:
        try:
            selection = load_json(args.selection.read_text(encoding="utf-8"), str(args.selection))
        except (OSError, UnicodeDecodeError, ValueError) as error:
            raise WheelInputError(f"{args.selection}: cannot read the selection: {error}") from None
        runner = auditwheel_runner(args.auditwheel) if args.auditwheel is not None else None
        result = build_wheel(args.archive, selection, args.target, args.out_dir,
                             inspection_report=args.inspection_report, auditwheel=runner)
        record, status = result.as_json(args.out_dir), 0
    except WheelInputError as error:
        print(f"pypi_wheel.py: {error}", file=sys.stderr)
        return 2
    except WheelRefused as refusal:
        record = {"schema_version": RESULT_SCHEMA_VERSION, "status": "refused", "target": args.target,
                  "reasons": refusal.reasons,
                  "audit": refusal.audit.relative_to(args.out_dir).as_posix() if refusal.audit else None}
        status = 1
        for reason in refusal.reasons:
            print(f"pypi_wheel.py: refused: {reason}", file=sys.stderr)
    text = json.dumps(record, indent=2, sort_keys=True) + "\n"
    _write(args.out_dir / f"wheel-{args.target}.json", text.encode("utf-8"))
    sys.stdout.write(text)
    return status


if __name__ == "__main__":
    sys.exit(main())
