#!/usr/bin/env python3
"""Tests for `pypi_wheel.py`.

Run: /tmp/dist-venv/bin/python -m unittest test_pypi_wheel (from this
directory; needs `packaging` from `scripts/ci/requirements-distribution.txt`).
No network or Docker: the archives under `fixtures/wheel/` hold real
executables, and the audits are real `auditwheel 6.8.2 show --json` and
`inspect_archive.py archive` output captured once (see that directory's
README). Every refusal case starts from one of those controls and changes one
thing.
"""

from __future__ import annotations

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))

import base64  # noqa: E402
import csv  # noqa: E402
import hashlib  # noqa: E402
import io  # noqa: E402
import json  # noqa: E402
import shutil  # noqa: E402
import stat  # noqa: E402
import struct  # noqa: E402
import tarfile  # noqa: E402
import tempfile  # noqa: E402
import unittest  # noqa: E402
import zipfile  # noqa: E402
from contextlib import redirect_stderr, redirect_stdout  # noqa: E402
from pathlib import Path  # noqa: E402
from typing import Any, Dict, List, Optional, Tuple  # noqa: E402

from packaging.metadata import Metadata  # noqa: E402
from packaging.utils import parse_wheel_filename  # noqa: E402

import inspect_archive  # noqa: E402
import pypi_wheel  # noqa: E402

FIXTURES = Path(HERE) / "fixtures" / "wheel"
BH = "biscuit-hash-cli"
CLAUDINE = "claudine-cli"
LINUX_ARM = "aarch64-unknown-linux-gnu"
LINUX_X86 = "x86_64-unknown-linux-gnu"
MAC_ARM = "aarch64-apple-darwin"
MAC_X86 = "x86_64-apple-darwin"
STEM = "biscuit_hash_cli-0.1.0"
SCRIPT = f"{STEM}.data/scripts/bh"
DIST_INFO = f"{STEM}.dist-info"


def selection(package: str = BH) -> Dict[str, Any]:
    return json.loads((FIXTURES / f"selection-{package}.json").read_text(encoding="utf-8"))


def audit_text(package: str = BH) -> str:
    return (FIXTURES / f"auditwheel-{package}-{LINUX_ARM}.json").read_text(encoding="utf-8")


def audit_json(package: str = BH) -> Dict[str, Any]:
    return json.loads(audit_text(package))


def read_tar(path: Path) -> List[Tuple[tarfile.TarInfo, Optional[bytes]]]:
    with tarfile.open(path, "r:xz") as tar:
        return [(member, tar.extractfile(member).read() if member.isreg() else None) for member in tar.getmembers()]


class Archive:
    """A fixture archive's members, re-rooted for another target or edited."""

    def __init__(self, package: str = BH, target: str = LINUX_ARM, source_target: Optional[str] = None) -> None:
        self.package, self.target = package, target
        source_target = source_target or target
        old_root, self.root = f"{package}-{source_target}", f"{package}-{target}"
        self.members = []
        for member, data in read_tar(FIXTURES / f"{old_root}.tar.xz"):
            member.name = self.root + member.name[len(old_root):]
            self.members.append((member, data))

    def data(self, name: str) -> bytes:
        return next(data for member, data in self.members if member.name == f"{self.root}/{name}")

    def replace(self, name: str, data: bytes) -> None:
        for index, (member, _) in enumerate(self.members):
            if member.name == f"{self.root}/{name}":
                member.size = len(data)
                self.members[index] = (member, data)

    def add(self, info: tarfile.TarInfo, data: Optional[bytes] = None) -> None:
        self.members.append((info, data))

    def drop(self, name: str) -> None:
        self.members = [(m, d) for m, d in self.members if m.name != f"{self.root}/{name}"]

    def write(self, directory: Path) -> Path:
        path = directory / f"{self.root}.tar.xz"
        with tarfile.open(path, "w:xz", format=tarfile.PAX_FORMAT) as tar:
            for info, data in self.members:
                tar.addfile(info, io.BytesIO(data) if data is not None else None)
        return path


def macho_x86() -> bytes:
    """A thin x86_64 MH_EXECUTE header; this host builds only arm64."""
    return inspect_archive.MACHO_64_LE + struct.pack("<iIIIII", 0x01000007, 3, 2, 0, 0, 0) + b"\0" * 64


def elf_x86(real_arm: bytes) -> bytes:
    """The real aarch64 executable with `e_machine` set to x86_64."""
    return real_arm[:18] + struct.pack("<H", 62) + real_arm[20:]


class FakeAudit:
    """An `AuditRunner` that returns a fixed result and keeps the wheel it saw."""

    def __init__(self, stdout: str, status: int = 0) -> None:
        self.stdout, self.status = stdout, status
        self.seen: List[Tuple[str, bytes]] = []

    def __call__(self, wheel: Path) -> Tuple[int, str]:
        self.seen.append((wheel.name, wheel.read_bytes()))
        return self.status, self.stdout


def inspection_for(archive: Path, target: str, package: str = BH, command: str = "bh") -> Dict[str, Any]:
    """The captured macOS report, re-bound to `archive` the way
    `inspect_archive.py archive` would describe it."""
    report = json.loads((FIXTURES / f"inspect-{BH}-{MAC_ARM}.json").read_text(encoding="utf-8"))
    probe = inspect_archive.Report("archive")
    inspect_archive.check_archive(archive, package, command, target, report["tag"], probe)
    report.update(archive=archive.name, target=target, entries=probe.data["entries"],
                  binary={"format": "macho", "arch": pypi_wheel.TARGETS[target][2]})
    return report


class WheelCase(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = Path(tempfile.mkdtemp(prefix="test-pypi-wheel-"))
        self.addCleanup(shutil.rmtree, self.tmp, ignore_errors=True)
        self.out = self.tmp / "out"

    def linux(self, stdout: Optional[str] = None, *, archive: Optional[Path] = None, chosen: Any = None,
              target: str = LINUX_ARM, out: Optional[Path] = None, status: int = 0) -> pypi_wheel.WheelResult:
        runner = FakeAudit(audit_text() if stdout is None else stdout, status)
        self.runner = runner
        return pypi_wheel.build_wheel(archive or FIXTURES / f"{BH}-{LINUX_ARM}.tar.xz",
                                      selection() if chosen is None else chosen, target, out or self.out,
                                      auditwheel=runner)

    def mac(self, report: Optional[Dict[str, Any]] = None, *, archive: Optional[Path] = None,
            target: str = MAC_ARM, text: Optional[str] = None) -> pypi_wheel.WheelResult:
        path = self.tmp / "inspect.json"
        if text is not None:
            path.write_text(text, encoding="utf-8")
        elif report is not None:
            path.write_text(json.dumps(report), encoding="utf-8")
        else:
            path = FIXTURES / f"inspect-{BH}-{MAC_ARM}.json"
        self.report_path = path
        return pypi_wheel.build_wheel(archive or FIXTURES / f"{BH}-{MAC_ARM}.tar.xz", selection(), target, self.out,
                                      inspection_report=path)

    def wheels(self) -> List[str]:
        return sorted(p.name for p in self.out.glob("*.whl")) if self.out.exists() else []

    def assert_input_error(self, fragment: str, build: Any) -> None:
        with self.assertRaises(pypi_wheel.WheelInputError) as caught:
            build()
        self.assertIn(fragment, str(caught.exception))
        self.assertFalse(self.out.exists(), "an invalid input wrote nothing")

    def assert_refused(self, fragment: str, build: Any, audit: Optional[bytes]) -> None:
        with self.assertRaises(pypi_wheel.WheelRefused) as caught:
            build()
        self.assertIn(fragment, " | ".join(caught.exception.reasons))
        self.assertEqual(self.wheels(), [], "a refused wheel is not written")
        if audit is not None:
            self.assertEqual(caught.exception.audit.read_bytes(), audit, "the audit report is retained as produced")


# ---------------------------------------------------------------------------
# The wheel itself
# ---------------------------------------------------------------------------


class LinuxWheelTests(WheelCase):
    def setUp(self) -> None:
        super().setUp()
        self.result = self.linux()
        self.zip = zipfile.ZipFile(self.result.path)
        self.addCleanup(self.zip.close)
        self.archive = Archive()

    def test_result_describes_the_written_wheel_and_audit(self) -> None:
        data = self.result.path.read_bytes()
        self.assertEqual(self.result.filename, f"{STEM}-py3-none-manylinux_2_35_aarch64.whl")
        self.assertEqual(self.result.path, self.out / self.result.filename)
        self.assertEqual((self.result.size, self.result.sha256), (len(data), hashlib.sha256(data).hexdigest()))
        self.assertEqual(self.result.audit_path, self.out / "audits" / f"{LINUX_ARM}.json")
        self.assertEqual(self.result.audit_path.read_text(encoding="utf-8"), audit_text())
        self.assertEqual(self.result.audit_sha256, hashlib.sha256(audit_text().encode()).hexdigest())
        self.assertEqual(self.result.as_json(self.out)["audit"], f"audits/{LINUX_ARM}.json")

    def test_same_inputs_give_identical_bytes(self) -> None:
        again = self.linux(out=self.tmp / "again")
        self.assertEqual(again.path.read_bytes(), self.result.path.read_bytes())

    def test_filename_and_wheel_file_carry_the_manylinux_tag(self) -> None:
        name, version, build, tags = parse_wheel_filename(self.result.filename)
        self.assertEqual((str(name), str(version), build), (BH, "0.1.0", ()))
        self.assertEqual({str(tag) for tag in tags}, {"py3-none-manylinux_2_35_aarch64"})
        self.assertEqual(self.zip.read(f"{DIST_INFO}/WHEEL").decode(),
                         f"Wheel-Version: 1.0\nGenerator: {pypi_wheel.GENERATOR}\nRoot-Is-Purelib: false\n"
                         "Tag: py3-none-manylinux_2_35_aarch64\n")

    def test_auditwheel_sees_a_linux_wheel_with_the_same_executable(self) -> None:
        (name, data), = self.runner.seen
        self.assertEqual(name, f"{STEM}-py3-none-linux_aarch64.whl")
        with zipfile.ZipFile(io.BytesIO(data)) as intermediate:
            self.assertEqual(intermediate.read(SCRIPT), self.zip.read(SCRIPT))
            self.assertIn("Tag: py3-none-linux_aarch64\n", intermediate.read(f"{DIST_INFO}/WHEEL").decode())

    def test_record_lists_every_file_with_its_digest_and_length(self) -> None:
        names = self.zip.namelist()
        self.assertEqual(names[-1], f"{DIST_INFO}/RECORD")
        self.assertEqual(names[:-1], sorted(names[:-1]))
        rows = list(csv.reader(io.StringIO(self.zip.read(f"{DIST_INFO}/RECORD").decode())))
        self.assertEqual([row[0] for row in rows], names)
        self.assertEqual(rows[-1], [f"{DIST_INFO}/RECORD", "", ""])
        for path, digest, size in rows[:-1]:
            data = self.zip.read(path)
            expected = base64.urlsafe_b64encode(hashlib.sha256(data).digest()).rstrip(b"=").decode()
            self.assertEqual((digest, size), (f"sha256={expected}", str(len(data))), path)

    def test_wheel_holds_exactly_the_expected_files(self) -> None:
        self.assertEqual(set(self.zip.namelist()), {
            SCRIPT, *(f"{DIST_INFO}/{name}" for name in ("METADATA", "WHEEL", "RECORD", "SOURCE.txt",
                                                         "licenses/LICENSE", "licenses/THIRD-PARTY-NOTICES.md"))})

    def test_executable_license_notices_and_source_are_the_archive_bytes(self) -> None:
        self.assertEqual(self.zip.read(SCRIPT), self.archive.data("bh"))
        self.assertTrue(self.archive.data("bh").startswith(b"\x7fELF"), "the control is a real ELF executable")
        self.assertEqual(self.zip.read(f"{DIST_INFO}/licenses/LICENSE"), self.archive.data("LICENSE"))
        self.assertEqual(self.zip.read(f"{DIST_INFO}/licenses/THIRD-PARTY-NOTICES.md"),
                         self.archive.data("THIRD-PARTY-NOTICES.md"))
        self.assertEqual(self.zip.read(f"{DIST_INFO}/SOURCE.txt"), self.archive.data("SOURCE.txt"))

    def test_zip_entries_have_fixed_times_modes_and_compression(self) -> None:
        for info in self.zip.infolist():
            self.assertEqual(info.date_time, (1980, 1, 1, 0, 0, 0), info.filename)
            self.assertEqual(info.create_system, 3, info.filename)
            self.assertEqual(info.compress_type, zipfile.ZIP_DEFLATED, info.filename)
            mode = info.external_attr >> 16
            self.assertTrue(stat.S_ISREG(mode), info.filename)
            self.assertEqual(stat.S_IMODE(mode), 0o755 if info.filename == SCRIPT else 0o644, info.filename)

    def test_metadata_is_valid_core_metadata_2_4(self) -> None:
        text = self.zip.read(f"{DIST_INFO}/METADATA").decode()
        metadata = Metadata.from_email(text, validate=True)
        self.assertEqual(metadata.metadata_version, "2.4")
        self.assertEqual((str(metadata.name), str(metadata.version)), (BH, "0.1.0"))
        self.assertEqual(str(metadata.license_expression), "AGPL-3.0-only")
        self.assertEqual([str(p) for p in metadata.license_files], ["LICENSE", "THIRD-PARTY-NOTICES.md"])
        self.assertEqual(metadata.project_urls, {
            "Source": f"{inspect_archive.CANONICAL_URL}/tree/{BH}-v0.1.0/biscuit-hash/cli"})


class TargetTagTests(WheelCase):
    def test_each_target_gets_its_tag_and_filename(self) -> None:
        real = Archive().data("bh")
        for target, tag in (("aarch64-apple-darwin", "py3-none-macosx_15_0_arm64"),
                            ("x86_64-apple-darwin", "py3-none-macosx_15_0_x86_64"),
                            ("aarch64-unknown-linux-gnu", "py3-none-manylinux_2_35_aarch64"),
                            ("x86_64-unknown-linux-gnu", "py3-none-manylinux_2_35_x86_64")):
            with self.subTest(target=target):
                self.out = self.tmp / target
                work = self.tmp / f"in-{target}"
                work.mkdir()
                if target == MAC_X86:
                    archive = Archive(target=MAC_X86, source_target=MAC_ARM)
                    archive.replace("bh", macho_x86())
                    path = archive.write(work)
                    result = self.mac(inspection_for(path, target), archive=path, target=target)
                elif target == MAC_ARM:
                    result = self.mac()
                elif target == LINUX_X86:
                    archive = Archive(target=LINUX_X86, source_target=LINUX_ARM)
                    archive.replace("bh", elf_x86(real))
                    stdout = audit_text().replace("aarch64", "x86_64")
                    result = self.linux(stdout, archive=archive.write(work), target=target)
                else:
                    result = self.linux()
                self.assertEqual(result.filename, f"{STEM}-{tag}.whl")
                self.assertEqual(result.tag, tag)
                with zipfile.ZipFile(result.path) as wheel:
                    self.assertIn(f"Tag: {tag}\n", wheel.read(f"{DIST_INFO}/WHEEL").decode())


class MacWheelTests(WheelCase):
    def test_real_inspection_report_admits_the_real_macho(self) -> None:
        result = self.mac()
        report = (FIXTURES / f"inspect-{BH}-{MAC_ARM}.json").read_bytes()
        self.assertEqual(result.audit_path.read_bytes(), report)
        self.assertEqual(result.audit_sha256, hashlib.sha256(report).hexdigest())
        self.assertEqual(result.audit_kind, "inspection")
        with zipfile.ZipFile(result.path) as wheel:
            self.assertEqual(wheel.read(SCRIPT), Archive(target=MAC_ARM).data("bh"))
            self.assertEqual(stat.S_IMODE(wheel.getinfo(SCRIPT).external_attr >> 16), 0o755)

    def control(self) -> Dict[str, Any]:
        return json.loads((FIXTURES / f"inspect-{BH}-{MAC_ARM}.json").read_text(encoding="utf-8"))

    def refused(self, fragment: str, report: Optional[Dict[str, Any]] = None, *, text: Optional[str] = None) -> None:
        def build() -> None:
            self.mac(report, text=text)
        with self.assertRaises(pypi_wheel.WheelRefused) as caught:
            build()
        self.assertIn(fragment, " | ".join(caught.exception.reasons))
        self.assertEqual(self.wheels(), [])
        self.assertEqual(caught.exception.audit.read_bytes(), self.report_path.read_bytes())

    def test_minimum_macos_above_the_tag_is_refused(self) -> None:
        report = self.control()
        report["linkage"]["minos"] = "15.4"
        self.refused("15.4 is above the wheel tag's macOS 15.0", report)

    def test_older_minimum_macos_is_admitted(self) -> None:
        report = self.control()
        report["linkage"]["minos"] = "14.0"
        self.assertTrue(self.mac(report).path.is_file())

    def test_failed_inspection_is_refused(self) -> None:
        report = self.control()
        report.update(passed=False, failures=[{"where": "bh", "reason": "links /opt/homebrew/lib/libpcre2.dylib"}])
        self.refused("passed: must be True", report)

    def test_report_for_other_identity_is_refused(self) -> None:
        for key, value in (("package", CLAUDINE), ("target", MAC_X86), ("tag", f"{BH}-v0.2.0"), ("command", "bf"),
                           ("archive", f"{BH}-{MAC_X86}.tar.xz"), ("mode", "ldd"), ("schema_version", 2)):
            with self.subTest(key=key):
                report = self.control()
                report[key] = value
                self.refused(f"{key}: must be", report)

    def test_report_of_different_archive_members_is_refused(self) -> None:
        report = self.control()
        report["entries"][1]["size"] += 1
        self.refused("entries: do not match", report)

    def test_malformed_reports_are_refused(self) -> None:
        cases = [("not JSON", None, "{"), ("list root", None, "[]"),
                 ("duplicate key", None, '{"passed": true, "passed": true}')]
        for missing in ("passed", "linkage", "binary", "entries"):
            report = self.control()
            del report[missing]
            cases.append((f"missing {missing}", report, None))
        for value in (None, 15, "", "fifteen"):
            report = self.control()
            report["linkage"]["minos"] = value
            cases.append((f"minos {value!r}", report, None))
        report = self.control()
        report["binary"]["arch"] = "x86_64"
        cases.append(("wrong arch", report, None))
        report = self.control()
        report["passed"] = 1
        cases.append(("passed not boolean", report, None))
        for label, report, text in cases:
            with self.subTest(label):
                self.refused("inspection report", report, text=text)

    def test_unreadable_report_is_invalid_input(self) -> None:
        self.assert_input_error("cannot read the inspection report", lambda: pypi_wheel.build_wheel(
            FIXTURES / f"{BH}-{MAC_ARM}.tar.xz", selection(), MAC_ARM, self.out,
            inspection_report=self.tmp / "absent.json"))


# ---------------------------------------------------------------------------
# Linux audit results
# ---------------------------------------------------------------------------


class AuditwheelTests(WheelCase):
    def refused(self, fragment: str, result: Any, *, raw: Optional[str] = None, status: int = 0) -> None:
        stdout = raw if raw is not None else json.dumps(result)
        self.assert_refused(fragment, lambda: self.linux(stdout, status=status), stdout.encode())

    def test_empty_external_library_map_is_valid(self) -> None:
        self.assertEqual(audit_json()["external_libs"], {})
        self.assertTrue(self.linux().path.is_file())

    def test_older_manylinux_policy_is_admitted(self) -> None:
        result = audit_json()
        result["overall_tag"] = "manylinux_2_17_aarch64"
        self.assertTrue(self.linux(json.dumps(result)).path.is_file())

    def test_policy_above_glibc_2_35_is_refused(self) -> None:
        for tag in ("manylinux_2_36_aarch64", "manylinux_2_39_aarch64", "manylinux_3_0_aarch64"):
            with self.subTest(tag):
                result = audit_json()
                result["overall_tag"] = tag
                self.refused("needs a newer glibc", result)

    def test_wrong_architecture_is_refused(self) -> None:
        result = audit_json()
        result["overall_tag"] = "manylinux_2_34_x86_64"
        self.refused("is for x86_64, not aarch64", result)

    def test_non_manylinux_policy_is_refused(self) -> None:
        for tag in ("linux_aarch64", "musllinux_1_2_aarch64", "manylinux2014_aarch64"):
            with self.subTest(tag):
                result = audit_json()
                result["overall_tag"] = tag
                self.refused("is not a manylinux_X_Y policy", result)

    def test_pure_result_is_refused(self) -> None:
        # auditwheel's own shape for a pure wheel shown with --only-plat off.
        self.refused("pure: must be false", {"version": 1, "wheel": f"{STEM}-py3-none-linux_aarch64.whl", "pure": True})

    def test_error_result_and_nonzero_exit_are_refused(self) -> None:
        self.refused("auditwheel exited 1", {"version": 1, "wheel": f"{STEM}-py3-none-linux_aarch64.whl",
                                             "error": "This does not look like a platform wheel"}, status=1)
        self.out = self.tmp / "second"
        self.refused("auditwheel exited 2", audit_json(), status=2)

    def test_audit_of_another_wheel_is_refused(self) -> None:
        result = audit_json()
        result["wheel"] = f"{STEM}-py3-none-linux_x86_64.whl"
        self.refused("wheel: must be", result)

    def test_absent_load_bearing_fields_are_refused(self) -> None:
        for key in ("version", "wheel", "pure", "overall_tag", "sym_tag", "pyfpe", "ucs2", "unsupported_isa",
                    "versioned_symbols", "external_libs", "policy_upgrades"):
            with self.subTest(key):
                result = audit_json()
                del result[key]
                self.refused(f"{key}: is required", result)

    def test_wrong_types_and_nulls_are_refused(self) -> None:
        for key, value in (("version", "1"), ("version", True), ("version", 2), ("version", None), ("pure", "false"),
                           ("pure", None), ("overall_tag", None), ("overall_tag", ""), ("overall_tag", 35),
                           ("sym_tag", None), ("pyfpe", True), ("ucs2", None), ("unsupported_isa", True),
                           ("versioned_symbols", []), ("versioned_symbols", {"libc.so.6": "GLIBC_2.17"}),
                           ("external_libs", None), ("external_libs", []), ("external_libs", {"libz.so.1": 1}),
                           ("policy_upgrades", None), ("policy_upgrades", [])):
            with self.subTest(key=key, value=value):
                result = audit_json()
                result[key] = value
                self.refused(f"{key}: must be", result)

    def test_unparseable_results_are_refused(self) -> None:
        control = audit_text()
        for label, raw in (("empty", ""), ("truncated", control[:-3]), ("trailing", control + "{}"),
                           ("null", "null"), ("list", "[]"), ("NaN", control.replace('"version": 1', '"version": NaN')),
                           ("duplicate", control.replace('"pure": false', '"pure": false, "pure": false'))):
            with self.subTest(label):
                self.refused("auditwheel result", None, raw=raw)

    def test_forbidden_native_library_is_refused_and_report_kept(self) -> None:
        stdout = audit_text(CLAUDINE)
        self.assertIn("libasound.so.2", audit_json(CLAUDINE)["external_libs"])
        self.assert_refused("links ['libasound.so.2']", lambda: pypi_wheel.build_wheel(
            FIXTURES / f"{CLAUDINE}-{LINUX_ARM}.tar.xz", selection(CLAUDINE), LINUX_ARM, self.out,
            auditwheel=FakeAudit(stdout)), stdout.encode())
        self.assertEqual((self.out / "audits" / f"{LINUX_ARM}.json").read_text(encoding="utf-8"), stdout)

    def test_auditwheel_that_cannot_run_is_refused(self) -> None:
        def missing(_wheel: Path) -> Tuple[int, str]:
            raise FileNotFoundError("auditwheel")
        with self.assertRaises(pypi_wheel.WheelRefused) as caught:
            pypi_wheel.build_wheel(FIXTURES / f"{BH}-{LINUX_ARM}.tar.xz", selection(), LINUX_ARM, self.out,
                                   auditwheel=missing)
        self.assertIsNone(caught.exception.audit)
        self.assertEqual(self.wheels(), [])


# ---------------------------------------------------------------------------
# Invalid inputs: located errors, nothing written
# ---------------------------------------------------------------------------


class InputTests(WheelCase):
    def bad_selection(self, fragment: str, path: List[str], value: Any) -> None:
        chosen = selection()
        node = chosen
        for part in path[:-1]:
            node = node[part]
        if value is KeyError:
            del node[path[-1]]
        else:
            node[path[-1]] = value
        self.assert_input_error(fragment, lambda: self.linux(chosen=chosen))

    def test_license_must_be_a_canonical_spdx_expression(self) -> None:
        for value, fragment in ((KeyError, "license: is required"), (None, "license: must not be null"),
                                ("", "license: must not be empty"), (3, "license: must be a string"),
                                ("Not-A-License", "is not a valid SPDX license expression"),
                                ("AGPL-3.0-only OR", "is not a valid SPDX license expression"),
                                ("agpl-3.0-only", "must be the canonical SPDX form 'AGPL-3.0-only'"),
                                ("MIT or Apache-2.0", "must be the canonical SPDX form 'MIT OR Apache-2.0'")):
            with self.subTest(value=value):
                self.bad_selection(fragment, ["license"], value)

    def test_compound_canonical_license_is_accepted(self) -> None:
        chosen = selection()
        chosen["license"] = "MIT OR Apache-2.0"
        with zipfile.ZipFile(self.linux(chosen=chosen).path) as wheel:
            self.assertIn("License-Expression: MIT OR Apache-2.0\n", wheel.read(f"{DIST_INFO}/METADATA").decode())

    def test_uv_name_must_be_canonical(self) -> None:
        for value, fragment in (("Biscuit_Hash.CLI", "must be a canonical PyPI name ('biscuit-hash-cli')"),
                                ("biscuit--hash-cli", "must be a canonical PyPI name"),
                                ("-biscuit", "must be a canonical PyPI name"), ("biscuit-", "must be a canonical PyPI name"),
                                (KeyError, "channels.uv: is required"), (None, "channels.uv: must not be null"),
                                (["biscuit-hash-cli"], "channels.uv: must be a string")):
            with self.subTest(value=value):
                self.bad_selection(fragment, ["channels", "uv"], value)
        self.bad_selection("channels: must be a mapping, found absent", ["channels"], KeyError)
        self.bad_selection("channels: must be a mapping, found null", ["channels"], None)

    def test_identity_fields_are_validated(self) -> None:
        for path, value, fragment in ((["version"], "0.1.0-rc.1", "must be a stable MAJOR.MINOR.PATCH"),
                                      (["version"], "0.1", "must be a stable MAJOR.MINOR.PATCH"),
                                      (["tag"], "biscuit-hash-cli-0.1.0", "is not biscuit-hash-cli-v0.1.0"),
                                      (["commit"], "ABC", "must be 40 lowercase hex"),
                                      (["manifest_path"], "../biscuit-hash/cli/Cargo.toml", "manifest_path"),
                                      (["manifest_path"], "Cargo.toml", "manifest_path"),
                                      (["command"], "../bh", "command"), (["package"], None, "package: must not be null")):
            with self.subTest(path=path, value=value):
                self.bad_selection(fragment, path, value)

    def test_selection_not_matching_source_is_refused(self) -> None:
        chosen = selection()
        chosen["manifest_path"] = "biscuit-hash/lib/Cargo.toml"
        self.assert_input_error("SOURCE.txt does not name the selection's", lambda: self.linux(chosen=chosen))

    def test_unknown_target_and_wrong_audit_kind(self) -> None:
        self.assert_input_error("is not one of", lambda: self.linux(target="x86_64-pc-windows-msvc"))
        self.assert_input_error("a Linux wheel takes auditwheel", lambda: pypi_wheel.build_wheel(
            FIXTURES / f"{BH}-{LINUX_ARM}.tar.xz", selection(), LINUX_ARM, self.out,
            inspection_report=FIXTURES / f"inspect-{BH}-{MAC_ARM}.json"))
        self.assert_input_error("a macOS wheel takes the inspection report", lambda: pypi_wheel.build_wheel(
            FIXTURES / f"{BH}-{MAC_ARM}.tar.xz", selection(), MAC_ARM, self.out, auditwheel=FakeAudit(audit_text())))

    def tampered(self, fragment: str, edit: Any) -> None:
        archive = Archive()
        edit(archive)
        work = self.tmp / "in"
        work.mkdir(exist_ok=True)
        path = archive.write(work)
        self.assert_input_error(fragment, lambda: self.linux(archive=path))
        self.assertEqual(self.runner.seen if hasattr(self, "runner") else [], [], "no audit ran")

    def test_tampered_archives_are_invalid_input(self) -> None:
        def traversal(archive: Archive) -> None:
            info = tarfile.TarInfo(f"{archive.root}/../evil")
            info.size = 1
            archive.add(info, b"x")

        def symlink(archive: Archive) -> None:
            archive.drop("LICENSE")
            info = tarfile.TarInfo(f"{archive.root}/LICENSE")
            info.type, info.linkname = tarfile.SYMTYPE, "/etc/passwd"
            archive.add(info)

        def extra(archive: Archive) -> None:
            info = tarfile.TarInfo(f"{archive.root}/setup.py")
            info.size = 1
            archive.add(info, b"x")

        cases = (("contains a '..'", traversal),
                 ("THIRD-PARTY-NOTICES.md': is missing", lambda a: a.drop("THIRD-PARTY-NOTICES.md")),
                 ("LICENSE': is empty", lambda a: a.replace("LICENSE", b"\n")),
                 ("is a symlink", symlink),
                 ("is not one of the expected entries", extra),
                 ("bh': is missing", lambda a: a.drop("bh")),
                 ("does not name the exact tagged source URL", lambda a: a.replace("SOURCE.txt", b"Source: elsewhere\n")),
                 ("expected a elf aarch64 executable", lambda a: a.replace("bh", elf_x86(a.data("bh")))))
        for fragment, edit in cases:
            with self.subTest(fragment):
                self.tampered(fragment, edit)

    def test_unreadable_archive_is_invalid_input(self) -> None:
        path = self.tmp / f"{BH}-{LINUX_ARM}.tar.xz"
        path.write_bytes(b"not an archive")
        self.assert_input_error("is not a readable tar.xz archive", lambda: self.linux(archive=path))


# ---------------------------------------------------------------------------
# Command line
# ---------------------------------------------------------------------------


class CliTests(WheelCase):
    def run_cli(self, *args: str) -> Tuple[int, str, str]:
        stdout, stderr = io.StringIO(), io.StringIO()
        with redirect_stdout(stdout), redirect_stderr(stderr):
            status = pypi_wheel.main(["build", *args])
        return status, stdout.getvalue(), stderr.getvalue()

    def mac_args(self, report: Path) -> List[str]:
        return ["--archive", str(FIXTURES / f"{BH}-{MAC_ARM}.tar.xz"), "--selection",
                str(FIXTURES / f"selection-{BH}.json"), "--target", MAC_ARM, "--out-dir", str(self.out),
                "--inspection-report", str(report)]

    def test_built_wheel_exits_zero_with_result_record(self) -> None:
        status, stdout, _ = self.run_cli(*self.mac_args(FIXTURES / f"inspect-{BH}-{MAC_ARM}.json"))
        self.assertEqual(status, 0)
        record = json.loads(stdout)
        self.assertEqual(record, json.loads((self.out / f"wheel-{MAC_ARM}.json").read_text(encoding="utf-8")))
        wheel = (self.out / record["wheel"]).read_bytes()
        self.assertEqual((record["status"], record["size"], record["sha256"]),
                         ("built", len(wheel), hashlib.sha256(wheel).hexdigest()))
        self.assertEqual(record["audit_sha256"], hashlib.sha256((self.out / record["audit"]).read_bytes()).hexdigest())

    def test_refusal_exits_one_and_records_the_audit(self) -> None:
        report = json.loads((FIXTURES / f"inspect-{BH}-{MAC_ARM}.json").read_text(encoding="utf-8"))
        report["linkage"]["minos"] = "26.0"
        path = self.tmp / "inspect.json"
        path.write_text(json.dumps(report), encoding="utf-8")
        status, stdout, stderr = self.run_cli(*self.mac_args(path))
        self.assertEqual(status, 1)
        self.assertEqual(json.loads(stdout)["status"], "refused")
        self.assertEqual(json.loads(stdout)["audit"], f"audits/{MAC_ARM}.json")
        self.assertIn("refused: inspection report: linkage.minos: 26.0", stderr)
        self.assertEqual(self.wheels(), [])

    def test_invalid_input_exits_two_and_writes_nothing(self) -> None:
        chosen = selection()
        chosen["license"] = "agpl-3.0-only"
        path = self.tmp / "selection.json"
        path.write_text(json.dumps(chosen), encoding="utf-8")
        args = self.mac_args(FIXTURES / f"inspect-{BH}-{MAC_ARM}.json")
        args[args.index("--selection") + 1] = str(path)
        status, stdout, stderr = self.run_cli(*args)
        self.assertEqual((status, stdout), (2, ""))
        self.assertIn("selection: license:", stderr)
        self.assertFalse(self.out.exists())

    def test_duplicate_key_selection_is_invalid_input(self) -> None:
        path = self.tmp / "selection.json"
        path.write_text('{"package": "a", "package": "b"}', encoding="utf-8")
        args = self.mac_args(FIXTURES / f"inspect-{BH}-{MAC_ARM}.json")
        args[args.index("--selection") + 1] = str(path)
        status, _, stderr = self.run_cli(*args)
        self.assertEqual(status, 2)
        self.assertIn("duplicate object key", stderr)

    @unittest.skipIf(os.name == "nt", "the auditwheel stand-in is a POSIX script")
    def test_auditwheel_executable_receives_show_json_and_the_wheel(self) -> None:
        stand_in = self.tmp / "auditwheel"
        log = self.tmp / "argv.json"
        stand_in.write_text(f"#!{sys.executable}\nimport json, sys\n"
                            f"json.dump(sys.argv[1:], open({str(log)!r}, 'w'))\n"
                            f"sys.stdout.write(open({str(FIXTURES / f'auditwheel-{BH}-{LINUX_ARM}.json')!r}).read())\n",
                            encoding="utf-8")
        stand_in.chmod(0o755)
        status, stdout, _ = self.run_cli("--archive", str(FIXTURES / f"{BH}-{LINUX_ARM}.tar.xz"), "--selection",
                                         str(FIXTURES / f"selection-{BH}.json"), "--target", LINUX_ARM,
                                         "--out-dir", str(self.out), "--auditwheel", str(stand_in))
        self.assertEqual(status, 0)
        argv = json.loads(log.read_text(encoding="utf-8"))
        self.assertEqual(argv[:2], ["show", "--json"])
        self.assertEqual(Path(argv[2]).name, f"{STEM}-py3-none-linux_aarch64.whl")
        self.assertEqual(json.loads(stdout)["tag"], "py3-none-manylinux_2_35_aarch64")


class ArchiveMembersTests(unittest.TestCase):
    """The `members` access `pypi_wheel` reads through `check_archive`."""

    def test_members_are_the_validated_bytes_by_name(self) -> None:
        report = inspect_archive.Report("archive")
        members: Dict[str, bytes] = {}
        binary = inspect_archive.check_archive(FIXTURES / f"{BH}-{LINUX_ARM}.tar.xz", BH, "bh", LINUX_ARM,
                                               f"{BH}-v0.1.0", report, members=members)
        self.assertEqual(report.failures, [])
        self.assertEqual(sorted(members), sorted(["bh", *inspect_archive.NOTICE_FILES]))
        self.assertEqual(members["bh"], binary)
        archive = Archive()
        for name, data in members.items():
            self.assertEqual(data, archive.data(name), name)

    def test_without_members_the_report_is_unchanged(self) -> None:
        reports = []
        for members in (None, {}):
            report = inspect_archive.Report("archive")
            inspect_archive.check_archive(FIXTURES / f"{BH}-{LINUX_ARM}.tar.xz", BH, "bh", LINUX_ARM,
                                          f"{BH}-v0.1.0", report, members=members)
            reports.append(report.as_json())
        self.assertEqual(reports[0], reports[1])


if __name__ == "__main__":
    unittest.main()
