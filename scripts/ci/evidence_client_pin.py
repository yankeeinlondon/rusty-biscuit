#!/usr/bin/env python3
"""Generate and check `.github/ci/evidence-client-pin.json`.

The pin names the one published `evidence-client` release CI installs: its
version, tag, source commit, GitHub Release id, the SHA-256 of its
`distribution-provenance.json`, the document generations the binary reports,
and each of the five archives' name, size, and SHA-256. It is generated from
the published release, never written by hand:

    evidence_client_pin.py generate --provenance distribution-provenance.json \\
        --compatibility compatibility.json --release release.json \\
        --commit <peeled tag commit> --archives <download directory> \
        --out .github/ci/evidence-client-pin.json
    evidence_client_pin.py check [PIN]

`--provenance` is the Release's downloaded provenance asset, `--compatibility`
the stdout of the downloaded binary's `evidence-client compatibility`,
`--release` the GitHub API's Release document
(`gh api repos/<repo>/releases/tags/<tag>`), and `--commit` the tag's peeled
commit. `generate` requires all of them to agree and writes canonical JSON
(sorted keys, two-space indent, trailing newline), so the same inputs give the
same bytes. Exit codes: 0 written or valid, 2 invalid input or pin.

The format and its validator are owned by the installer the setup action runs
(`.github/actions/setup-evidence-client/install.py`); this module imports
them. See `evidence-client/docs/installation.md`.
"""

from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import os
import sys
import tempfile
from pathlib import Path
from typing import Any, Sequence

ROOT = Path(__file__).resolve().parents[2]
INSTALLER = ROOT / ".github" / "actions" / "setup-evidence-client" / "install.py"
DEFAULT_PIN = ROOT / ".github" / "ci" / "evidence-client-pin.json"


def _load_installer() -> Any:
    spec = importlib.util.spec_from_file_location("setup_evidence_client_install", INSTALLER)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


install = _load_installer()
SetupError = install.SetupError


def _read(path: Path) -> bytes:
    try:
        return path.read_bytes()
    except OSError as error:
        raise SetupError("invalid input", f"{path}: cannot be read: {error}") from None


def _document(data: bytes, source: str) -> Any:
    try:
        text = data.decode("utf-8")
    except UnicodeDecodeError as error:
        raise SetupError("invalid input", f"{source}: is not UTF-8: {error}") from None
    return install.strict_json(text, source, "invalid input")


def _records(fields: Any, value: Any, path: str) -> list[dict[str, Any]]:
    if not isinstance(value, list):
        raise fields.error(path, f"must be an array, found {install._type(value)}")
    return [fields.mapping(item, f"{path}[{index}]") for index, item in enumerate(value)]


def _by_name(fields: Any, records: list[dict[str, Any]], path: str) -> dict[str, tuple[int, dict[str, Any]]]:
    named: dict[str, tuple[int, dict[str, Any]]] = {}
    for index, record in enumerate(records):
        name = fields.string(record.get("name"), f"{path}[{index}].name")
        if name in named:
            raise fields.error(f"{path}[{index}].name", f"duplicate asset {name!r}")
        named[name] = (index, record)
    return named


def build_pin(provenance_bytes: bytes, compatibility: Any, release: Any, commit: str, *,
              provenance_source: str = "provenance", compatibility_source: str = "compatibility",
              release_source: str = "release") -> dict[str, Any]:
    """The pin, after every cross-document agreement is checked.

    ## Errors

    `SetupError` naming the document and field that disagrees.
    """
    prov = install.Fields(provenance_source, "invalid input")
    provenance = prov.mapping(_document(provenance_bytes, provenance_source), "")
    for key in ("schema_version", "package", "command", "version", "tag", "commit", "source", "targets", "assets"):
        if key not in provenance:
            raise prov.error(key, "is required")
    if prov.integer(provenance["schema_version"], "schema_version", 1) != 1:
        raise prov.error("schema_version", f"must be 1, found {provenance['schema_version']}")
    prov.exact(provenance["package"], "package", install.PACKAGE)
    prov.exact(provenance["command"], "command", install.COMMAND)
    version = prov.string(provenance["version"], "version", install._VERSION, "a SemVer version")
    tag = prov.exact(provenance["tag"], "tag", f"{install.PACKAGE}-v{version}")
    prov.exact(provenance["commit"], "commit",
               install.Fields("--commit", "invalid input").string(commit, "", install._COMMIT, "a 40-hex commit"))
    prov.exact(provenance["source"], "source", f"https://github.com/{install.REPOSITORY}/tree/{tag}")
    targets = []
    for index, record in enumerate(_records(prov, provenance["targets"], "targets")):
        target = prov.string(record.get("target"), f"targets[{index}].target")
        prov.exact(record.get("archive"), f"targets[{index}].archive", install.archive_name(install.PACKAGE, target))
        targets.append(target)
    if sorted(targets) != sorted(install.TARGETS):
        raise prov.error("targets", f"must be exactly {sorted(install.TARGETS)}, found {sorted(targets)}")
    built = _by_name(prov, _records(prov, provenance["assets"], "assets"), "assets")

    compat = install.Fields(compatibility_source, "invalid input")
    compatibility = install.validate_compatibility(compatibility, compat, "", version)

    rel = install.Fields(release_source, "invalid input")
    document = rel.mapping(release, "")
    release_id = rel.integer(document.get("id"), "id", 1)
    rel.exact(document.get("url"), "url", f"https://api.github.com/repos/{install.REPOSITORY}/releases/{release_id}")
    rel.exact(document.get("tag_name"), "tag_name", tag)
    if document.get("draft") is not False:
        raise rel.error("draft", f"must be false; a draft Release has no published assets, found {document.get('draft')!r}")
    published = _by_name(rel, _records(rel, document.get("assets"), "assets"), "assets")

    def release_asset(name: str, size: int, sha256: str) -> None:
        if name not in published:
            raise rel.error("assets", f"has no {name!r}")
        index, record = published[name]
        if rel.integer(record.get("size"), f"assets[{index}].size", 0) != size:
            raise rel.error(f"assets[{index}].size", f"is {record.get('size')} for {name}, expected {size}")
        rel.exact(record.get("digest"), f"assets[{index}].digest", f"sha256:{sha256}")

    provenance_sha256 = hashlib.sha256(provenance_bytes).hexdigest()
    release_asset(install.PROVENANCE_NAME, len(provenance_bytes), provenance_sha256)
    assets = {}
    for target in install.TARGETS:
        name = install.archive_name(install.PACKAGE, target)
        if name not in built:
            raise prov.error("assets", f"has no {name!r}")
        index, record = built[name]
        size = prov.integer(record.get("size"), f"assets[{index}].size", 1)
        sha256 = prov.sha256(record.get("sha256"), f"assets[{index}].sha256")
        release_asset(name, size, sha256)
        assets[target] = {"name": name, "size": size, "sha256": sha256}

    pin = {
        "kind": install.PIN_KIND,
        "schema_version": install.PIN_SCHEMA_VERSION,
        "package": install.PACKAGE,
        "command": install.COMMAND,
        "version": version,
        "tag": tag,
        "repository": install.REPOSITORY,
        "commit": commit,
        "release_id": release_id,
        "provenance": {"name": install.PROVENANCE_NAME, "sha256": provenance_sha256},
        "compatibility": compatibility,
        "assets": assets,
    }
    install.validate_pin(pin, "generated pin")
    return pin


def render(pin: dict[str, Any]) -> str:
    return json.dumps(pin, indent=2, sort_keys=True, ensure_ascii=False) + "\n"


def verify_archives(pin: Any, directory: Path) -> None:
    """Require the corresponding downloads before publishing a candidate pin."""
    for asset in pin.assets.values():
        path = directory / asset.name
        try:
            size = path.stat().st_size
            if size != asset.size:
                raise SetupError("size mismatch", f"{path}: found {size}, expected {asset.size}")
            if install.file_sha256(path) != asset.sha256:
                raise SetupError("digest mismatch", f"{path}: SHA-256 differs from the release")
        except OSError as error:
            raise SetupError("asset unavailable", f"{path}: {error}") from None


def write(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile("w", encoding="utf-8", dir=path.parent, prefix=f".{path.name}.",
                                     delete=False, newline="\n") as handle:
        handle.write(text)
    os.replace(handle.name, path)


def main(argv: Sequence[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    commands = parser.add_subparsers(dest="command", required=True)
    generate = commands.add_parser("generate", help="write the pin from the published release's documents")
    generate.add_argument("--provenance", type=Path, required=True)
    generate.add_argument("--compatibility", type=Path, required=True)
    generate.add_argument("--release", type=Path, required=True)
    generate.add_argument("--commit", required=True)
    generate.add_argument("--archives", type=Path, required=True)
    generate.add_argument("--out", type=Path, required=True)
    check = commands.add_parser("check", help="validate a pin file")
    check.add_argument("pin", type=Path, nargs="?", default=DEFAULT_PIN)
    args = parser.parse_args(argv)
    try:
        if args.command == "check":
            pin = install.load_pin(args.pin)
            print(f"{args.pin}: valid pin for {pin.tag} ({pin.commit})")
            return 0
        compatibility = _document(_read(args.compatibility), str(args.compatibility))
        release = _document(_read(args.release), str(args.release))
        pin = build_pin(_read(args.provenance), compatibility, release, args.commit,
                        provenance_source=str(args.provenance), compatibility_source=str(args.compatibility),
                        release_source=str(args.release))
        verify_archives(install.validate_pin(pin, "generated pin"), args.archives)
        write(args.out, render(pin))
    except SetupError as error:
        print(f"evidence_client_pin: {error}", file=sys.stderr)
        return 2
    print(f"wrote {args.out} for {pin['tag']}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
