#!/usr/bin/env python3
"""Binary distribution decisions for a published package release.

release-plz owns versions, tags, and GitHub Releases (`release-plz.yml`,
`release_path.py`). This module decides whether one published release is
distributed, and with what, before anything is built or uploaded:

- `preflight` selects the single approved CLI whose `{package}-v{version}` tag
  was released, after checking approval in both the current and the tagged
  `docs/deployment.yaml`, the tag's commit, the manifest version, the Release,
  and its `publication_proof`: the evidence client's recorded authorization
  (`r2-authorization`), a historical merged release proposal in recovery only
  (`legacy-proposal`), or the client's own bootstrap certificate for
  `evidence-client-cli-v0.1.0` alone (`client-bootstrap`). An enabled `npm`
  or `uv` (PyPI) channel also requires a stable version and Release, rechecked
  against the Release as it is at each registry write. Its JSON
  record is the only input the later commands accept.
- `verify-select` selects the current checkout for a nonpublishing
  verification build, approved by command-line fixture channels instead of the
  policy. Its record says `publishable: false`, which every later command
  checks and `publish` refuses.
- `bootstrap-select`, `bootstrap-certificate`, and `bootstrap-run` serve the
  one-time bootstrap of `evidence-client-cli-v0.1.0` and are retired at
  cutover: the first selects the client's publishable pre-tag build on `main`;
  the second writes the certificate the bootstrap run stores before the tag
  exists, from the Git-note verifier's accepted cells for the frozen plan,
  main's post-merge CI run, and that build's bundle; the third finds that run
  in GitHub's run listing.
- `build-matrix` names the pinned runner for each selected target.
- `config` renders the `dist` opt-in for that one package; `stage` copies the
  tagged checkout into a temporary tree, appends that opt-in, adds
  `SOURCE.txt` and the third-party notices, and proves nothing else changed.
  The repository never carries an opt-in.
- `validate-plan` checks a `dist plan --output-format=json` document against
  the selection.
- `provenance` writes `distribution-provenance.json` from the plan, dist's
  checksums, and each target's build environment.
- `reconcile-assets` compares built assets with a Release's existing assets
  byte for byte: identical ones are reused, missing ones uploaded, and a
  same-name asset with different bytes refuses the whole upload.
- `bundle` keeps one complete build (selection, plan, build environments,
  assets, provenance) as a workflow artifact; `check-bundle` proves a bundle
  matches a fresh preflight, and that a bundle from an earlier run came from
  the distribution workflow's successful `Package` job.
- `publish` rechecks approval, the Release, the tag, and the proof, then
  attaches only the missing assets of a checked bundle to the published
  Release, provenance last. Approval and channels come from canonical main,
  fetched into `--current-root` afresh before the checks and again before each
  upload (`read_main_policy`); the registry publishers and the tap use the
  same fresh read (`authorize_write`, `registry_authorizer`). It never edits
  or deletes anything.
- `tap-update` decides whether a Homebrew formula is created, updated, or left
  alone, by SemVer order; it never downgrades.
- `preflight` also reads the rollout ledger (`.github/distribution/rollout.json`):
  no package but `biscuit-hash-cli` is distributed until the ledger holds a
  verified `biscuit-hash-cli` entry with every channel `pass` whose run GitHub
  reports successful. The GitHub-assets-only evidence client is exempt. A
  registry (`npm`, `uv`) publisher additionally needs, in that channel, a
  verified bh pass before bf and both before any other package
  (`rollout_supporters`); preflight does not apply that gate, so one
  registry's blocker stops only its own publisher. `rollout-candidate` writes
  the entry a successful publishing run proposes; a channel is `pass` only
  when its installation job succeeded on every target, and a registry is
  recorded only from this run's complete publication receipt and a passing
  public install receipt per target.

Every input is parsed strictly: an invalid document or field is a located
error (`file:line:column: field path: message`) and nothing runs. Exit codes:
0 selected, ignored, decided, or published; 1 refused (an asset conflict); 2 invalid
input; 3 pending setup. The operational guide is `docs/distribution.md`.
"""

from __future__ import annotations

import abc
import argparse
import difflib
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tomllib
import urllib.error
import urllib.parse
import urllib.request
from dataclasses import dataclass, field
from pathlib import Path, PurePath
from typing import Any, Callable, Iterable, Iterator, Mapping, Sequence

import semver
import yaml

sys.path.insert(0, str(Path(__file__).resolve().parent))
from release_path import (  # noqa: E402
    BOOTSTRAP_TAG,
    CANONICAL_REPOSITORY_ID,
    EvidenceClientRunner,
    ReleasePathError,
    Runner,
    peeled_tag_target,
    select_publication,
)

CANONICAL_REPOSITORY = "yankeeinlondon/rusty-biscuit"
CANONICAL_URL = f"https://github.com/{CANONICAL_REPOSITORY}"
HOMEBREW_TAP = "yankeeinlondon/homebrew-tap"

DIST_VERSION = "0.34.0"
BINSTALL_VERSION = "1.26.2"

# The targets every package ships unless `PACKAGE_TARGETS` names its own.
TARGETS = (
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
    "aarch64-unknown-linux-gnu",
    "x86_64-unknown-linux-gnu",
)
MSVC_TARGET = "x86_64-pc-windows-msvc"
# A package's own target list. Only the evidence client adds a Windows
# archive (a ZIP); no other package gains a Windows target. The planner is
# named to pin its four targets explicitly: it ships no Windows asset (native
# Windows builds it from source; WSL2 uses the x86_64 GNU asset), and its
# setup action's `TARGETS` is checked against this entry.
PACKAGE_TARGETS: Mapping[str, tuple[str, ...]] = {
    "evidence-client-cli": (*TARGETS, MSVC_TARGET),
    "ci-planner-cli": TARGETS,
}

# Packages able to ship a binary, and the one command each ships. This is a
# capability list, not an approval: `docs/deployment.yaml` approves.
ROSTER: Mapping[str, str] = {
    "biscuit-hash-cli": "bh",
    "biscuit-file-cli": "bf",
    "tree-hugger-cli": "hug",
    "git-wt-cli": "wt",
    "sniff-detection-cli": "sniff",
    "darkmatter-cli": "md",
    "darkmatter-lsp": "dmls",
    "claudine-cli": "claudine",
    "evidence-client-cli": "evidence-client",
    "ci-planner-cli": "ci-planner",
}
# Packages whose only route is assets on their GitHub Release: no package
# manager channel may be enabled, the manifest carries no binstall block, and
# the `bh` first-chain rollout prerequisite does not apply, because such a
# package can never record brew or binstall installation success.
ASSETS_ONLY = frozenset({"evidence-client-cli", "ci-planner-cli"})

# The one release a protected bootstrap run may publish before evidence-client
# authorization exists: the client's own first release (`BOOTSTRAP_TAG`, shared
# with `release_path.py`, which publishes it). Its proof is a certificate the
# bootstrap run stores as an artifact before it writes the tag. The whole path
# is retired at cutover.
BOOTSTRAP_WORKFLOW = ".github/workflows/evidence-client-bootstrap.yml"
BOOTSTRAP_REQUIRED_JOBS = ("Verify bootstrap evidence", "Publish bootstrap release")
BOOTSTRAP_CERTIFICATE_ARTIFACT = "client-bootstrap-certificate"


def package_targets(package: str) -> tuple[str, ...]:
    return PACKAGE_TARGETS.get(package, TARGETS)

# The channel vocabulary of `docs/deployment.yaml`. A selection may carry only
# `SUPPORTED_CHANNELS`; any other enabled channel on a selected package
# (including `install`, crates.io) is refused rather than reported as
# published. `npm` and `uv` (PyPI) are the registry channels, which receive
# only stable versions (`require_registry_stable`).
CHANNELS = (
    "brew", "uv", "apt", "nixpkgs", "winget", "chocolatey", "npm",
    "dnf", "scoop", "aur", "binstall", "install", "snap",
)
SUPPORTED_CHANNELS = frozenset({"binstall", "brew", "npm", "uv"})
REGISTRY_CHANNELS = ("npm", "uv")
POLICY_TOP_LEVEL = frozenset({"$schema", "types", "packages"})
ENTRY_FIELDS = frozenset({"crate", "approved", *CHANNELS})

# The binstall block every capable manifest carries (`[package.metadata.binstall]`).
BINSTALL_URLS = {
    "pkg-url": "{ repo }/releases/download/{ name }-v{ version }/{ name }-{ target }{ archive-suffix }",
    "pkg-fmt": "txz",
    "bin-dir": "{ name }-{ target }/{ bin }{ binary-ext }",
}
BINSTALL_ENABLED_STRATEGIES = ["quick-install", "compile"]
BINSTALL_DISABLED_STRATEGIES = ["crate-meta-data", "quick-install", "compile"]

# The glibc floor: Ubuntu 22.04's, the pinned Linux build image
# (`.github/distribution/build-images.json`).
MIN_GLIBC = "2.35"
GNU_TARGETS = tuple(target for target in TARGETS if target.endswith("-linux-gnu"))

# Settings `dist-workspace.toml` must hold; see that file for why.
DIST_BASE = {
    "cargo-dist-version": DIST_VERSION,
    "dist": False,
    "precise-builds": True,
    "ci": "github",
    "allow-dirty": ["ci"],
    "pr-run-mode": "skip",
    "create-release": False,
    "install-updater": False,
    "install-path": "CARGO_HOME",
    "source-tarball": False,
    "checksum": "sha256",
    "unix-archive": ".tar.xz",
    "installers": ["shell"],
    "targets": list(TARGETS),
    "min-glibc-version": {target: MIN_GLIBC for target in GNU_TARGETS},
}

# Files `stage` writes beside the selected manifest for dist to `include` in
# every archive, and the provenance asset `provenance` writes.
GENERATED_DIR = ".distribution"
SOURCE_NAME = "SOURCE.txt"
NOTICES_NAME = "THIRD-PARTY-NOTICES.md"
GENERATED_FILES = (SOURCE_NAME, NOTICES_NAME)
PROVENANCE_NAME = "distribution-provenance.json"
CHANGELOG_NAME = "CHANGELOG.md"

# `bootstrap` builds `BOOTSTRAP_TAG`'s assets before its tag exists, so the
# bootstrap certificate can name their digests; it is publishable (its bundle
# is the one the bootstrap Release receives), but `publish` accepts only a
# `release` or `recovery` selection.
SELECTION_MODES = ("release", "recovery", "verify", "bootstrap")

# The distribution workflow, which alone may produce a reusable build bundle,
# and the job in it that builds and bundles.
DISTRIBUTION_WORKFLOW = ".github/workflows/distribute-binaries.yml"
PACKAGE_JOB = "Package"

SELECTED = "selected"
IGNORED = "ignored"
PENDING_SETUP = "pending-setup"
INVALID = "invalid"

_CHANNEL_NAME = re.compile(r"^[a-z0-9][a-z0-9+._-]*$")
_SHA = re.compile(r"^[0-9a-f]{40}$")
_CHUNK = 1 << 16


class DistributionError(Exception):
    """Invalid input or a refused state, located by `where` (a file position
    and field path when one exists)."""

    def __init__(self, where: str, message: str) -> None:
        super().__init__(f"{where}: {message}")
        self.where = where
        self.message = message


class PendingSetup(Exception):
    """A selected release cannot proceed until `setting` is configured."""

    def __init__(self, setting: str, instruction: str) -> None:
        super().__init__(f"{setting}: {instruction}")
        self.setting = setting
        self.instruction = instruction


# ---------------------------------------------------------------------------
# Loaders: one strict loader per format
# ---------------------------------------------------------------------------


class StrictYamlLoader(yaml.SafeLoader):
    """`SafeLoader` with YAML 1.2-style plain-scalar resolution: only `true`
    and `false` are booleans (`on`, `yes`, `True` stay strings), and there are
    no timestamps, octals, or merge keys. Used only to compose nodes;
    `_convert` turns them into values and rejects what the loader allows but
    a policy must not contain."""

    yaml_implicit_resolvers: dict[Any, Any] = {}


StrictYamlLoader.add_implicit_resolver("tag:yaml.org,2002:bool", re.compile(r"^(?:true|false)$"), list("tf"))
StrictYamlLoader.add_implicit_resolver("tag:yaml.org,2002:null", re.compile(r"^(?:~|null|)$"), ["~", "n", ""])
StrictYamlLoader.add_implicit_resolver("tag:yaml.org,2002:int", re.compile(r"^[-+]?(?:0|[1-9][0-9]*)$"), list("-+0123456789"))
StrictYamlLoader.add_implicit_resolver(
    "tag:yaml.org,2002:float",
    re.compile(r"^[-+]?(?:[0-9]+\.[0-9]*|\.[0-9]+|[0-9]+(?=[eE]))(?:[eE][-+]?[0-9]+)?$"),
    list("-+0123456789."),
)

_STR, _INT, _FLOAT, _BOOL, _NULL = (f"tag:yaml.org,2002:{name}" for name in ("str", "int", "float", "bool", "null"))
_SEQ, _MAP = "tag:yaml.org,2002:seq", "tag:yaml.org,2002:map"


@dataclass(frozen=True)
class Document:
    """A parsed document and the position of every value in it, keyed by its
    field path (a tuple of keys and indexes)."""

    source: str
    value: Any
    marks: dict[tuple[Any, ...], tuple[int, int]] = field(default_factory=dict)

    def where(self, path: Sequence[Any]) -> str:
        """`source:line:column: a.b[0]`, using the nearest located ancestor."""
        key = tuple(path)
        while key not in self.marks and key:
            key = key[:-1]
        position = self.marks.get(key)
        prefix = f"{self.source}:{position[0]}:{position[1]}" if position else self.source
        return f"{prefix}: {render_path(path)}" if path else prefix


def render_path(path: Sequence[Any]) -> str:
    text = ""
    for part in path:
        text += f"[{part}]" if isinstance(part, int) else (f".{part}" if text else str(part))
    return text or "<document>"


def _mark(node: yaml.Node) -> tuple[int, int]:
    return node.start_mark.line + 1, node.start_mark.column + 1


def load_yaml(data: bytes, *, source: str) -> Document:
    """Exactly one YAML document whose root is a mapping."""
    try:
        text = data.decode("utf-8")
    except UnicodeDecodeError as error:
        raise DistributionError(source, f"not UTF-8: {error}") from None
    loader = StrictYamlLoader(text)
    try:
        root = loader.get_single_node()
    except yaml.MarkedYAMLError as error:
        mark = error.problem_mark or error.context_mark
        where = f"{source}:{mark.line + 1}:{mark.column + 1}" if mark else source
        raise DistributionError(where, f"invalid YAML: {error.problem or error.context}") from None
    except yaml.YAMLError as error:
        raise DistributionError(source, f"invalid YAML: {error}") from None
    finally:
        loader.dispose()
    if root is None:
        raise DistributionError(source, "empty document; expected one mapping")
    document = Document(source, None)
    value = _convert(root, (), document, set())
    if not isinstance(value, dict):
        raise DistributionError(f"{source}:1:1", "the document root must be a mapping")
    return Document(source, value, document.marks)


def _convert(node: yaml.Node, path: tuple[Any, ...], document: Document, active: set[int]) -> Any:
    document.marks.setdefault(path, _mark(node))
    where = lambda: document.where(path)  # noqa: E731 - only formatted on error
    if id(node) in active:
        raise DistributionError(where(), "recursive alias")
    if isinstance(node, yaml.ScalarNode):
        if node.tag == _STR:
            return node.value
        if node.tag == _BOOL:
            return node.value == "true"
        if node.tag == _NULL:
            return None
        if node.tag == _INT:
            return int(node.value)
        if node.tag == _FLOAT:
            return float(node.value)
        raise DistributionError(where(), f"unsupported tag {node.tag!r}")
    active = active | {id(node)}
    if isinstance(node, yaml.SequenceNode):
        if node.tag != _SEQ:
            raise DistributionError(where(), f"unsupported tag {node.tag!r}")
        return [_convert(item, (*path, index), document, active) for index, item in enumerate(node.value)]
    if node.tag != _MAP:
        raise DistributionError(where(), f"unsupported tag {node.tag!r}")
    result: dict[str, Any] = {}
    for key_node, value_node in node.value:
        if not isinstance(key_node, yaml.ScalarNode) or key_node.tag != _STR:
            line, column = _mark(key_node)
            raise DistributionError(f"{document.source}:{line}:{column}: {render_path(path)}", "mapping keys must be strings")
        key = key_node.value
        child = (*path, key)
        if key == "<<" and key_node.style is None:
            raise DistributionError(f"{document.source}:{_mark(key_node)[0]}:{_mark(key_node)[1]}: {render_path(child)}", "YAML merge keys are not supported")
        if key in result:
            line, column = _mark(key_node)
            raise DistributionError(f"{document.source}:{line}:{column}: {render_path(child)}", "duplicate key")
        document.marks[child] = _mark(key_node)
        result[key] = _convert(value_node, child, document, active)
        document.marks[child] = _mark(key_node)
    return result


def _reject_duplicates(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
    result: dict[str, Any] = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate object key {key!r}")
        result[key] = value
    return result


def _reject_constant(token: str) -> Any:
    raise ValueError(f"invalid JSON constant {token}")


def load_json(text: str | bytes, *, source: str) -> Any:
    """One JSON document; duplicate keys, `NaN`/`Infinity`, and trailing
    content are errors."""
    try:
        if isinstance(text, bytes):
            text = text.decode("utf-8")
        return json.loads(text, object_pairs_hook=_reject_duplicates, parse_constant=_reject_constant)
    except (ValueError, UnicodeDecodeError) as error:
        raise DistributionError(source, f"invalid JSON: {error}") from None


def load_toml(text: str | bytes, *, source: str) -> dict[str, Any]:
    try:
        return tomllib.loads(text.decode("utf-8") if isinstance(text, bytes) else text)
    except UnicodeDecodeError as error:
        raise DistributionError(source, f"not UTF-8: {error}") from None
    except tomllib.TOMLDecodeError as error:
        raise DistributionError(source, f"invalid TOML: {error}") from None


# ---------------------------------------------------------------------------
# Shared field validators (absent, null, and wrong type are distinct errors)
# ---------------------------------------------------------------------------

_ABSENT = object()


def _get(root: Any, path: Sequence[Any]) -> Any:
    node = root
    for part in path:
        if isinstance(part, int):
            if not isinstance(node, list) or part >= len(node):
                return _ABSENT
            node = node[part]
        else:
            if not isinstance(node, dict) or part not in node:
                return _ABSENT
            node = node[part]
    return node


def _type_name(value: Any) -> str:
    if value is None:
        return "null"
    return {bool: "boolean", int: "integer", float: "number", str: "string", list: "list", dict: "mapping"}.get(type(value), type(value).__name__)


class Fields:
    """Located, typed reads from one parsed document."""

    def __init__(self, document: Document) -> None:
        self.document = document

    def error(self, path: Sequence[Any], message: str) -> DistributionError:
        return DistributionError(self.document.where(path), message)

    def lookup(self, path: Sequence[Any]) -> Any:
        """The value at `path`, or `_ABSENT` when only its last step is
        missing. An ancestor of the wrong shape (a null `release`, a list
        root where a mapping is required) is an error located at that
        ancestor, never mistaken for an absent field."""
        node = self.document.value
        for depth, part in enumerate(path):
            container = list if isinstance(part, int) else dict
            if not isinstance(node, container):
                raise self.error(path[:depth], f"must be a {'list' if container is list else 'mapping'}, found {_type_name(node)}")
            if part not in node if container is dict else part >= len(node):
                if depth < len(path) - 1:
                    raise self.error(path[:depth + 1], "is required")
                return _ABSENT
            node = node[part]
        return node

    def present(self, path: Sequence[Any]) -> Any:
        value = self.lookup(path)
        if value is _ABSENT:
            raise self.error(path, "is required")
        if value is None:
            raise self.error(path, "must not be null")
        return value

    def mapping(self, path: Sequence[Any]) -> dict[str, Any]:
        value = self.present(path)
        if not isinstance(value, dict):
            raise self.error(path, f"must be a mapping, found {_type_name(value)}")
        return value

    def records(self, path: Sequence[Any], *, allow_empty: bool) -> list[dict[str, Any]]:
        value = self.present(path)
        if not isinstance(value, list):
            raise self.error(path, f"must be a list, found {_type_name(value)}")
        if not value and not allow_empty:
            raise self.error(path, "must not be empty")
        for index, item in enumerate(value):
            if not isinstance(item, dict):
                raise self.error((*path, index), f"must be a mapping, found {_type_name(item)}")
        return value

    def string(self, path: Sequence[Any]) -> str:
        value = self.present(path)
        if not isinstance(value, str):
            raise self.error(path, f"must be a string, found {_type_name(value)}")
        if not value.strip():
            raise self.error(path, "must not be empty")
        return value

    def strings(self, path: Sequence[Any], *, allow_empty: bool) -> list[str]:
        value = self.present(path)
        if not isinstance(value, list):
            raise self.error(path, f"must be a list, found {_type_name(value)}")
        if not value and not allow_empty:
            raise self.error(path, "must not be empty")
        return [self.string((*path, index)) for index in range(len(value))]

    def boolean(self, path: Sequence[Any], *, default: bool | None = None) -> bool:
        if default is not None and self.lookup(path) is _ABSENT:
            return default
        value = self.present(path)
        if not isinstance(value, bool):
            raise self.error(path, f"must be true or false, found {_type_name(value)} {value!r}")
        return value

    def integer(self, path: Sequence[Any]) -> int:
        value = self.present(path)
        if isinstance(value, bool) or not isinstance(value, int):
            raise self.error(path, f"must be an integer, found {_type_name(value)}")
        return value

    def sha(self, path: Sequence[Any]) -> str:
        value = self.string(path)
        if not _SHA.match(value):
            raise self.error(path, f"must be a full 40-digit commit SHA, found {value!r}")
        return value

    def version(self, path: Sequence[Any]) -> semver.Version:
        return parse_version(self.string(path), self.document.where(path))

    def asset_name(self, path: Sequence[Any]) -> str:
        """A release asset name or an in-archive asset path: one file name,
        never a separator or a `.`/`..` step that would leave its directory."""
        value = self.string(path)
        if value in (".", "..") or any(character in value for character in "/\\\0"):
            raise self.error(path, f"must be a single file name, found {value!r}")
        return value


def parse_version(text: str, where: str) -> semver.Version:
    try:
        return semver.Version.parse(text)
    except (ValueError, TypeError) as error:
        raise DistributionError(where, f"must be a complete SemVer version, found {text!r} ({error})") from None


def _json_fields(value: Any, source: str) -> Fields:
    return Fields(Document(source, value))


# ---------------------------------------------------------------------------
# Workspace packages, from `cargo metadata --no-deps`
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class Binary:
    name: str
    required_features: tuple[str, ...]


@dataclass(frozen=True)
class Package:
    name: str
    version: str
    manifest_path: str  # repository-relative, `/`-separated
    repository: str | None
    description: str | None
    homepage: str | None
    license: str | None  # the SPDX expression as written; `pypi_wheel.py` checks its syntax
    binaries: tuple[Binary, ...]
    metadata: dict[str, Any] | None


@dataclass(frozen=True)
class Workspace:
    """Workspace members, plus the names of packages the root manifest
    excludes from the workspace (they may appear in the policy, but are never
    distributable)."""

    packages: dict[str, Package]
    excluded: frozenset[str] = frozenset()

    def knows(self, name: str) -> bool:
        return name in self.packages or name in self.excluded


def load_workspace(metadata: str | bytes, *, source: str, excluded: Iterable[str] = ()) -> Workspace:
    fields = _json_fields(load_json(metadata, source=source), source)
    root = PurePath(fields.string(["workspace_root"]))
    members = set(fields.strings(["workspace_members"], allow_empty=False))
    packages: dict[str, Package] = {}
    for index, _ in enumerate(fields.records(["packages"], allow_empty=False)):
        base = ["packages", index]
        if fields.string([*base, "id"]) not in members:
            continue
        name = fields.string([*base, "name"])
        version = fields.string([*base, "version"])
        fields.version([*base, "version"])
        manifest = PurePath(fields.string([*base, "manifest_path"]))
        try:
            relative = manifest.relative_to(root).as_posix()
        except ValueError:
            raise fields.error([*base, "manifest_path"], f"is outside the workspace root {root}") from None
        binaries = []
        for target_index, _ in enumerate(fields.records([*base, "targets"], allow_empty=False)):
            target = [*base, "targets", target_index]
            if "bin" not in fields.strings([*target, "kind"], allow_empty=False):
                continue
            # Cargo omits `required-features` when a target has none.
            features = () if _get(fields.document.value, [*target, "required-features"]) is _ABSENT else tuple(
                fields.strings([*target, "required-features"], allow_empty=False)
            )
            binaries.append(Binary(fields.string([*target, "name"]), features))
        if name in packages:
            raise fields.error([*base, "name"], f"duplicate workspace package {name!r}")
        packages[name] = Package(
            name=name,
            version=version,
            manifest_path=relative,
            repository=_optional_string(fields, [*base, "repository"]),
            description=_optional_string(fields, [*base, "description"]),
            homepage=_optional_string(fields, [*base, "homepage"]),
            license=_optional_string(fields, [*base, "license"]),
            binaries=tuple(binaries),
            metadata=_optional_mapping(fields, [*base, "metadata"]),
        )
    return Workspace(packages, frozenset(excluded))


def _optional_string(fields: Fields, path: list[Any]) -> str | None:
    """Cargo writes `null` for an unset string field; absence is malformed."""
    value = _get(fields.document.value, path)
    if value is _ABSENT:
        raise fields.error(path, "is required (cargo metadata writes null when unset)")
    return None if value is None else fields.string(path)


def _optional_mapping(fields: Fields, path: list[Any]) -> dict[str, Any] | None:
    value = _get(fields.document.value, path)
    if value is _ABSENT:
        raise fields.error(path, "is required (cargo metadata writes null when unset)")
    return None if value is None else fields.mapping(path)


def excluded_package_names(root_manifest: str | bytes, read: Callable[[str], str | None], *, source: str = "Cargo.toml") -> set[str]:
    """Names of the packages at the root manifest's `[workspace] exclude`
    paths (none when `exclude` is absent; a missing `[workspace]` table is an
    error). `read(path)` returns a repository file's text, or None."""
    manifest = load_toml(root_manifest, source=source)
    fields = _json_fields(manifest, source)
    if fields.lookup(["workspace", "exclude"]) is _ABSENT:
        return set()
    names = set()
    for index, directory in enumerate(fields.strings(["workspace", "exclude"], allow_empty=True)):
        path = f"{directory.rstrip('/')}/Cargo.toml"
        text = read(path)
        if text is None:
            raise fields.error(["workspace", "exclude", index], f"{path} does not exist")
        names.add(_json_fields(load_toml(text, source=path), path).string(["package", "name"]))
    return names


def cargo_workspace(root: Path, *, run: Callable[..., subprocess.CompletedProcess[str]] = subprocess.run) -> Workspace:
    """The workspace at `root`, resolved by Cargo rather than by directory names."""
    result = run(
        ["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1", "--manifest-path", str(root / "Cargo.toml")],
        capture_output=True, text=True, timeout=300, check=False,
    )
    if result.returncode != 0:
        raise DistributionError(f"cargo metadata ({root})", result.stderr.strip() or f"exit {result.returncode}")

    def read(path: str) -> str | None:
        file = root / path
        return file.read_text(encoding="utf-8") if file.is_file() else None

    excluded = excluded_package_names((root / "Cargo.toml").read_text(encoding="utf-8"), read, source=str(root / "Cargo.toml"))
    return load_workspace(result.stdout, source=f"cargo metadata ({root})", excluded=excluded)


# ---------------------------------------------------------------------------
# Approval policy (`docs/deployment.yaml`)
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class PolicyEntry:
    package: str
    crate: str | None
    approved: bool
    channels: dict[str, str]  # enabled channels only, with their resolved names


@dataclass(frozen=True)
class Policy:
    source: str
    raw: bytes
    entries: dict[str, PolicyEntry]
    document: Document


# Destination names. An npm name is one component or `@scope/name`, each
# component in `_NPM_COMPONENT`, 214 characters at most
# (https://docs.npmjs.com/package-name-guidelines/). A PyPI name is
# `_PYPI_NAME`, stored canonically: lowercase, each run of `-`, `_`, `.` one
# hyphen (https://packaging.python.org/en/latest/specifications/name-normalization/).
_NPM_COMPONENT = re.compile(r"[a-z0-9][a-z0-9._-]*")
NPM_NAME_LIMIT = 214
_PYPI_NAME = re.compile(r"[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?")
# Unscoped names npm refuses: `node_modules`, `favicon.ico`, and the Node
# built-in modules in `validate-npm-package-name` 7.0.2 as vendored by npm
# 11.21.0 (https://raw.githubusercontent.com/npm/cli/v11.21.0/node_modules/validate-npm-package-name/lib/builtin-modules.json),
# keeping only the 42 of its 72 entries `_NPM_COMPONENT` accepts (no leading
# `_`, `/`, or `node:`).
NPM_RESERVED_NAMES = frozenset({"node_modules", "favicon.ico"})
NPM_BUILTIN_NAMES = frozenset({
    "assert", "async_hooks", "buffer", "child_process", "cluster", "console", "constants", "crypto", "dgram",
    "diagnostics_channel", "dns", "domain", "events", "fs", "http", "http2", "https", "inspector", "module", "net",
    "os", "path", "perf_hooks", "process", "punycode", "querystring", "readline", "repl", "stream",
    "string_decoder", "sys", "timers", "tls", "trace_events", "tty", "url", "util", "v8", "vm", "wasi",
    "worker_threads", "zlib",
})


def resolve_channel_name(channel: str, value: str) -> str:
    """The canonical destination `value` names in `channel` (for `uv`, the
    normalized PyPI name; otherwise `value` itself). Raises `ValueError` with
    a message for an invalid name; callers locate it. A policy's `true` is
    resolved as its crate name."""
    if channel == "npm":
        if len(value) > NPM_NAME_LIMIT:
            raise ValueError(f"name {value!r} is longer than {NPM_NAME_LIMIT} characters")
        if value.startswith("@"):
            scope, slash, leaf = value[1:].partition("/")
            if not slash:
                raise ValueError(f"name {value!r} must be @scope/name when it starts with @")
            components = (scope, leaf)
        else:
            if value in NPM_RESERVED_NAMES or value in NPM_BUILTIN_NAMES:
                raise ValueError(f"name {value!r} is reserved by npm; use a scoped name")
            components = (value,)
        for component in components:
            if not _NPM_COMPONENT.fullmatch(component):
                raise ValueError(f"name {value!r} must be [@scope/]name with each part matching {_NPM_COMPONENT.pattern}")
        return value
    if channel == "uv":
        if not _PYPI_NAME.fullmatch(value):
            raise ValueError(f"name {value!r} must be ASCII letters, digits, '.', '_', or '-', starting and ending with a letter or digit")
        return re.sub(r"[-_.]+", "-", value).lower()
    if not _CHANNEL_NAME.fullmatch(value):
        raise ValueError(f"name {value!r} must match {_CHANNEL_NAME.pattern}")
    return value


def require_registry_stable(channels: Iterable[str], version: str, prerelease: bool, *,
                            version_where: str, release_where: str) -> None:
    """With `npm` or `uv` among `channels`, `version` must be exactly
    `MAJOR.MINOR.PATCH` and the GitHub Release not flagged `prerelease`.
    Preflight, `Selection.from_json`, and each registry publisher (just before
    its write) apply it; other channels keep their prerelease handling."""
    active = sorted(set(channels) & set(REGISTRY_CHANNELS))
    if not active:
        return
    parsed = parse_version(version, version_where)
    stable = f"{parsed.major}.{parsed.minor}.{parsed.patch}"
    if version != stable:
        raise DistributionError(version_where, f"is {version!r}, but registry channels ({', '.join(active)}) receive only "
                                               "stable versions (no prerelease or build metadata)")
    if prerelease:
        raise DistributionError(release_where, f"is flagged prerelease, but registry channels ({', '.join(active)}) receive only stable releases")


def load_policy(path: Path, packages: Workspace, *, source: str | None = None) -> Policy:
    return parse_policy(_read_file(path), packages, source=source or path.as_posix())


def parse_policy(data: bytes, packages: Workspace, *, source: str) -> Policy:
    """Validate the approval policy. Absent `approved` and absent channels are
    false; an explicit null is invalid. A channel is `false`, `true` (the crate
    name), or a name valid for that channel (`resolve_channel_name`), kept in
    canonical form; `install` is only `true`. No two packages may resolve to
    the same destination in one channel. `$schema` and `types` are
    descriptions only."""
    document = load_yaml(data, source=source)
    fields = Fields(document)
    for key in document.value:
        if key not in POLICY_TOP_LEVEL:
            raise fields.error([key], f"unknown top-level key; expected one of {sorted(POLICY_TOP_LEVEL)}")
    entries: dict[str, PolicyEntry] = {}
    claimed: dict[tuple[str, str], str] = {}
    for package in fields.mapping(["packages"]):
        base = ["packages", package]
        if not packages.knows(package):
            raise fields.error(base, "is not a package in this repository")
        fields.mapping(base)
        for key in document.value["packages"][package]:
            if key not in ENTRY_FIELDS:
                raise fields.error([*base, key], "unknown field")
        crate = _crate(fields, base, package)
        approved = fields.boolean([*base, "approved"], default=False)
        channels: dict[str, str] = {}
        for channel in CHANNELS:
            name = _channel(fields, [*base, channel], channel, crate)
            if name is None:
                continue
            if not approved:
                raise fields.error([*base, channel], "is enabled on an entry that is not approved")
            owner = claimed.get((channel, name))
            if owner is not None:
                raise fields.error([*base, channel], f"resolves to {name!r}, already used by {owner!r}")
            claimed[(channel, name)] = package
            channels[channel] = name
        if crate is None and approved:
            raise fields.error([*base, "crate"], "is null, which only an unapproved entry may be")
        entries[package] = PolicyEntry(package, crate, approved, channels)
    return Policy(source, data, entries, document)


def _crate(fields: Fields, path: list[Any], package: str) -> str | None:
    value = _get(fields.document.value, [*path, "crate"])
    if value is _ABSENT:
        raise fields.error([*path, "crate"], "is required (null marks a package that is never distributed)")
    if value is None:
        return None
    crate = fields.string([*path, "crate"])
    if crate != package:
        raise fields.error([*path, "crate"], f"must equal the package name {package!r}, found {crate!r}")
    return crate


def _channel(fields: Fields, path: list[Any], channel: str, crate: str | None) -> str | None:
    value = _get(fields.document.value, path)
    if value is _ABSENT or value is False:
        return None
    if value is None:
        raise fields.error(path, "must be true, false, or a name; found null")
    if value is True:
        if crate is None:
            raise fields.error(path, "is true but the entry's crate is null")
        value = crate
    elif not isinstance(value, str):
        raise fields.error(path, f"must be true, false, or a name; found {_type_name(value)}")
    elif channel == "install":
        raise fields.error(path, f"must be true or false; crates.io publishes under the crate name, not {value!r}")
    try:
        return resolve_channel_name(channel, value)
    except ValueError as error:
        raise fields.error(path, str(error)) from None


def check_dist_base(text: str, *, source: str = "dist-workspace.toml") -> None:
    """The checked-in `dist` configuration holds exactly the pinned settings
    and opts no package in."""
    document = load_toml(text, source=source)
    fields = _json_fields(document, source)
    if fields.strings(["workspace", "members"], allow_empty=False) != ["cargo:."]:
        raise fields.error(["workspace", "members"], 'must be ["cargo:."]')
    dist = fields.mapping(["dist"])
    for key, expected in DIST_BASE.items():
        found = dist.get(key, _ABSENT)
        if found != expected or type(found) is not type(expected):
            raise fields.error(["dist", key], f"must be {expected!r}, found {'absent' if found is _ABSENT else repr(found)}")
    extra = sorted(set(dist) - set(DIST_BASE))
    if extra:
        raise fields.error(["dist", extra[0]], "is not a reviewed setting; add it to DIST_BASE with its reason")


# ---------------------------------------------------------------------------
# Release selection
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class ReleaseState:
    """The GitHub Release for the tag, as read from the event or the API."""

    tag: str
    release_id: int
    draft: bool
    prerelease: bool
    url: str
    # `author.login`, when the API or event reports it; only the bootstrap
    # proof reads it.
    author: str | None = None


# `publication_proof` variants: what proves a Release was published through a
# reviewed path. Each is gathered from GitHub or the evidence client, never
# from a Release body, and rechecked immediately before any asset upload.

@dataclass(frozen=True)
class R2Authorization:
    """`r2-authorization`: the evidence client's recorded publication of the
    tag, binding its immutable prepared manifest to the actual tag and
    Release at the authorized head (`release distribution-proof`)."""

    tag: str
    head: str
    manifest_sha256: str
    manifest_bytes: int
    release_id: int
    approval: dict[str, Any] | None = None

    def as_json(self) -> dict[str, Any]:
        proof = {"kind": "r2-authorization", "tag": self.tag, "head": self.head,
                "manifest": {"sha256": self.manifest_sha256, "bytes": self.manifest_bytes},
                 "release_id": self.release_id}
        if self.approval is not None:
            proof["approval"] = self.approval
        return proof


DISTRIBUTION_PROOF_STATES = ("proven", "absent", "unpublished", "conflict")
DISTRIBUTION_PROOF_FIELDS = frozenset({"kind", "schema_version", "repository_id", "tag", "state", "proof", "reasons"})
R2_PROOF_FIELDS = frozenset({"kind", "tag", "head", "manifest", "release_id"})


def parse_distribution_proof(text: str, *, source: str, tag: str) -> tuple[str, R2Authorization | None, list[str]]:
    """`(state, proof, reasons)` from `evidence-client release
    distribution-proof --output json` (version 1). Every member is required
    and checked; `proof` is present exactly when `state` is `proven`."""

    def fail(path: str, message: str) -> DistributionError:
        return DistributionError(f"{source}{path}", message)

    def integer(value: Any, path: str) -> int:
        if type(value) is not int or value < 1:
            raise fail(path, f"must be a positive integer, found {value!r}")
        return value

    try:
        document = load_json(text, source=source)
    except DistributionError as error:
        raise fail("", f"is not JSON: {error.message.removeprefix('invalid JSON: ')}") from None
    if not isinstance(document, dict) or set(document) != DISTRIBUTION_PROOF_FIELDS:
        raise fail("", f"must be an object with exactly {sorted(DISTRIBUTION_PROOF_FIELDS)}")
    if document["kind"] != "distribution_proof" or document["schema_version"] != 1 or type(document["schema_version"]) is not int:
        raise fail("", f"is {document['kind']!r} version {document['schema_version']!r}, not distribution_proof version 1")
    if integer(document["repository_id"], ".repository_id") != CANONICAL_REPOSITORY_ID:
        raise fail(".repository_id", f"must be {CANONICAL_REPOSITORY_ID}")
    if document["tag"] != tag:
        raise fail(".tag", f"must be {tag!r}, found {document['tag']!r}")
    state = document["state"]
    if state not in DISTRIBUTION_PROOF_STATES:
        raise fail(".state", f"must be one of {', '.join(DISTRIBUTION_PROOF_STATES)}, found {state!r}")
    reasons = document["reasons"]
    if not isinstance(reasons, list) or not all(isinstance(reason, str) for reason in reasons):
        raise fail(".reasons", "must be a list of strings")
    raw = document["proof"]
    if state != "proven":
        if raw is not None:
            raise fail(".proof", f"must be null when the state is {state!r}")
        return state, None, reasons
    if not isinstance(raw, dict) or set(raw) not in (R2_PROOF_FIELDS, R2_PROOF_FIELDS | {"approval"}) or raw["kind"] != "r2-authorization":
        raise fail(".proof", f"must be an r2-authorization with exactly {sorted(R2_PROOF_FIELDS)}")
    if raw["tag"] != tag:
        raise fail(".proof.tag", f"must be {tag!r}, found {raw['tag']!r}")
    if not isinstance(raw["head"], str) or not _SHA.match(raw["head"]):
        raise fail(".proof.head", f"must be a full commit ID, found {raw['head']!r}")
    manifest = raw["manifest"]
    if not isinstance(manifest, dict) or set(manifest) != {"sha256", "bytes"}:
        raise fail(".proof.manifest", "must be exactly {sha256, bytes}")
    if not isinstance(manifest["sha256"], str) or not _HEX64.match(manifest["sha256"]):
        raise fail(".proof.manifest.sha256", f"must be 64 lowercase hex digits, found {manifest['sha256']!r}")
    approval = None
    if "approval" in raw:
        approval = raw["approval"]
        if not isinstance(approval, dict) or set(approval) != {"base", "pr", "guard"}:
            raise fail(".proof.approval", "must be exactly {base, pr, guard}")
        if not isinstance(approval["base"], str) or not _SHA.fullmatch(approval["base"]) or approval["base"] == raw["head"]:
            raise fail(".proof.approval.base", "must be the distinct proven commit")
        integer(approval["pr"], ".proof.approval.pr")
        guard = approval["guard"]
        if (not isinstance(guard, dict) or set(guard) != {"sha256", "bytes"}
                or not isinstance(guard["sha256"], str) or not _HEX64.fullmatch(guard["sha256"])):
            raise fail(".proof.approval.guard", "must carry a full guard verdict digest and size")
        integer(guard["bytes"], ".proof.approval.guard.bytes")
    proof = R2Authorization(tag, raw["head"], manifest["sha256"], integer(manifest["bytes"], ".proof.manifest.bytes"),
                            integer(raw["release_id"], ".proof.release_id"), approval)
    return state, proof, reasons


def run_distribution_proof(client: EvidenceClientRunner, tag: str) -> tuple[str, R2Authorization | None, list[str]]:
    """Runs the pinned client's read-only `release distribution-proof`. Exit
    0 is a proven tag and 1 any other decision; every other exit (2 invalid
    input or no storage configured, 6 another version, 7 an outage) is an
    error, never absence."""
    where = f"evidence-client release distribution-proof {tag}"
    argv = [client.executable, "release", "distribution-proof", "--tag", tag, "--repo", str(client.repo), "--output", "json"]
    try:
        completed = client.runner.run(argv, cwd=client.repo, env=client.env)
    except OSError as error:
        raise DistributionError(where, f"cannot run {client.executable!r}: {error}") from None
    if completed.returncode not in (0, 1):
        try:
            message = str(json.loads(completed.stdout)["error"]["message"])
        except (ValueError, KeyError, TypeError):
            message = (completed.stderr or "").strip() or "no message"
        raise DistributionError(where, f"exited {completed.returncode}: {message}")
    state, proof, reasons = parse_distribution_proof(completed.stdout, source=where, tag=tag)
    if (state == "proven") != (completed.returncode == 0):
        raise DistributionError(where, f"exited {completed.returncode} with state {state!r}")
    return state, proof, reasons


@dataclass(frozen=True)
class ProposalProof:
    """`legacy-proposal`: the merged release proposal whose final commit the
    tag names. It recovers only a historical Release (mode `recovery`); a
    newly published Release needs an `r2-authorization`."""

    number: int
    head_sha: str
    merge_sha: str

    def as_json(self) -> dict[str, Any]:
        return {"kind": "legacy-proposal", "number": self.number, "head_sha": self.head_sha, "merge_sha": self.merge_sha}


@dataclass(frozen=True)
class ClientBootstrap:
    """`client-bootstrap`: the protected bootstrap run that published
    `BOOTSTRAP_TAG` alone, validated from that run's GitHub record and its
    stored certificate."""

    tag: str
    run_id: int
    run_attempt: int
    source_commit: str
    certificate_sha256: str
    plan_sha256: str
    selected_ids: tuple[str, ...]
    note_refs: tuple[str, ...]
    artifacts: tuple[tuple[str, str], ...]  # (asset name, sha256)

    def as_json(self) -> dict[str, Any]:
        return {"kind": "client-bootstrap", "tag": self.tag, "run_id": self.run_id, "run_attempt": self.run_attempt,
                "source_commit": self.source_commit, "certificate_sha256": self.certificate_sha256,
                "old_verifier": {"plan_sha256": self.plan_sha256, "selected_ids": list(self.selected_ids),
                                 "note_refs": list(self.note_refs)},
                "artifacts": [{"name": name, "sha256": digest} for name, digest in self.artifacts]}


PublicationProof = R2Authorization | ProposalProof | ClientBootstrap


@dataclass(frozen=True)
class ReleaseFacts:
    """Everything preflight decides on, gathered before it runs. `mode` is
    `release` (a published-release event) or `recovery` (a manual run naming
    an existing tag)."""

    mode: str
    repository: str
    tag: str
    release: ReleaseState | None
    tag_commit: str | None
    checkout_commit: str | None
    publication_proof: PublicationProof | PendingSetup | None


@dataclass(frozen=True)
class Policies:
    current: Policy
    tagged: Policy


@dataclass(frozen=True)
class Preflight:
    status: str
    reason: str
    tag: str | None = None
    record: dict[str, Any] | None = None

    def as_json(self) -> dict[str, Any]:
        result: dict[str, Any] = {"status": self.status, "reason": self.reason, "tag": self.tag}
        if self.record is not None:
            result.update(self.record)
        result["build_matrix"] = [{"target": target} for target in self.record["targets"]] if self.status == SELECTED and self.record else []
        return result


def _ignored(reason: str, tag: str | None) -> Preflight:
    return Preflight(IGNORED, reason, tag)


def recognize_tag(tag: str, packages: Workspace) -> tuple[Package, semver.Version] | Preflight:
    """The roster package a `{package}-v{version}` tag names, or an ignored
    result for a library, integration, or foreign tag. A malformed version on
    a roster package's tag is an error."""
    matches = [name for name in packages.packages if tag.startswith(f"{name}-v")]
    if not matches:
        return _ignored(f"tag {tag!r} names no workspace package", tag)
    name = max(matches, key=len)
    if name not in ROSTER:
        return _ignored(f"package {name!r} does not ship a binary (libraries and integrations are not distributed)", tag)
    version = parse_version(tag[len(name) + 2:], f"tag {tag}")
    return packages.packages[name], version


def select_release(event: ReleaseFacts, policy: Policies, packages: Workspace) -> Preflight:
    """Decide one release. `packages` is the tagged commit's workspace.

    Approval and every enabled channel must hold in both the tagged and the
    current policy: current policy can revoke an old release, but cannot
    approve a release that was unapproved when tagged. An unapproved release
    is ignored; a revoked one, a wrong revision, or a mismatched manifest is
    an error. Channel names compare in canonical form, so equivalent PyPI
    spellings agree. A channel revoked in the current policy is dropped
    (`revoked_channels`); a remaining registry channel requires a stable
    version and Release (`require_registry_stable`)."""
    tag = event.tag
    if event.mode not in ("release", "recovery"):
        raise DistributionError("event", f"unknown mode {event.mode!r}")
    if event.repository != CANONICAL_REPOSITORY:
        return _ignored(f"repository {event.repository!r} is not {CANONICAL_REPOSITORY}", tag)
    recognized = recognize_tag(tag, packages)
    if isinstance(recognized, Preflight):
        return recognized
    package, version = recognized
    command = ROSTER[package.name]

    tagged = policy.tagged.entries.get(package.name)
    current = policy.current.entries.get(package.name)
    if tagged is None or not tagged.approved:
        return _ignored(f"{package.name} is not approved for distribution in the tagged {policy.tagged.source}", tag)
    if current is None or not current.approved:
        raise DistributionError(f"{policy.current.source}: packages.{package.name}.approved", "approval was revoked after this release was tagged")
    channels: dict[str, str] = {}
    revoked: list[str] = []
    for channel, name in sorted(tagged.channels.items()):
        current_name = current.channels.get(channel)
        if current_name is None:
            revoked.append(channel)
            continue
        if current_name != name:
            raise DistributionError(
                f"{policy.current.source}: packages.{package.name}.{channel}",
                f"resolves to {current_name!r}, but the tagged policy names {name!r}",
            )
        channels[channel] = name
    unsupported = sorted(set(channels) - SUPPORTED_CHANNELS)
    if unsupported:
        raise DistributionError(
            f"{policy.tagged.source}: packages.{package.name}.{unsupported[0]}",
            f"is enabled, but this workflow publishes only {', '.join(sorted(SUPPORTED_CHANNELS))}; disable it",
        )
    if package.name in ASSETS_ONLY and channels:
        raise DistributionError(
            f"{policy.tagged.source}: packages.{package.name}.{sorted(channels)[0]}",
            "is enabled, but this package ships GitHub Release assets only; disable it",
        )
    if "binstall" in channels and channels["binstall"] != package.name:
        raise DistributionError(
            f"{policy.tagged.source}: packages.{package.name}.binstall",
            f"cargo-binstall installs by package name; use true, not {channels['binstall']!r}",
        )

    _check_package(package, command, "binstall" in channels, packages)
    if package.version != str(version):
        raise DistributionError(
            f"{package.manifest_path}: package.version",
            f"is {package.version!r} at the tagged commit, but the tag is {tag}",
        )

    release = event.release
    if release is None:
        raise DistributionError(f"release {tag}", "no GitHub Release exists for this tag")
    if release.tag != tag:
        raise DistributionError(f"release {tag}", f"the Release names tag {release.tag!r}")
    if release.draft:
        raise DistributionError(f"release {tag}", "is a draft; distribution runs only for a published Release")
    require_registry_stable(channels, tag[len(package.name) + 2:], release.prerelease,
                            version_where=f"tag {tag}", release_where=f"release {tag}")
    if event.tag_commit is None:
        raise DistributionError(f"tag {tag}", "does not exist")
    if event.checkout_commit != event.tag_commit:
        raise DistributionError(f"tag {tag}", f"names {event.tag_commit}, but the checkout is {event.checkout_commit}")
    proof = event.publication_proof
    if isinstance(proof, PendingSetup):
        return Preflight(PENDING_SETUP, str(proof), tag)
    check_publication_proof(proof, event.mode, tag, event.tag_commit, release)

    prerelease = version.prerelease is not None or release.prerelease
    record = {
        "package": package.name,
        "command": command,
        "manifest_path": package.manifest_path,
        "version": str(version),
        "commit": event.tag_commit,
        "mode": event.mode,
        "publishable": True,
        "prerelease": prerelease,
        "release": {"id": release.release_id, "url": release.url},
        "publication_proof": proof.as_json(),
        "license": package.license,
        "channels": channels,
        "revoked_channels": revoked,
        # A prerelease never replaces the stable formula.
        "formula_update": "brew" in channels and not prerelease,
        "targets": list(package_targets(package.name)),
        "tools": {"dist": DIST_VERSION, "binstall": BINSTALL_VERSION},
    }
    return Preflight(SELECTED, f"{tag} is approved for distribution", tag, record)


def check_publication_proof(proof: PublicationProof | None, mode: str, tag: str, commit: str, release: ReleaseState) -> None:
    """The proof names this tag, its commit, and (for an evidence-client
    authorization) this Release. A legacy proposal proves only a historical
    Release in recovery; a bootstrap certificate proves only `BOOTSTRAP_TAG`."""
    if proof is None:
        raise DistributionError(
            f"tag {tag}",
            f"no evidence-client authorization records a published Release at {commit}"
            + (", and no merged release proposal ended there" if mode == "recovery" else ""),
        )
    if isinstance(proof, R2Authorization):
        if (proof.tag, proof.head) != (tag, commit):
            raise DistributionError(f"tag {tag}", f"names {commit}, but the evidence client authorized {proof.tag} at {proof.head}; a published tag is never moved")
        if proof.release_id != release.release_id:
            raise DistributionError(f"release {tag}", f"is Release {release.release_id}, but the evidence client recorded Release {proof.release_id}")
    elif isinstance(proof, ProposalProof):
        if mode != "recovery":
            raise DistributionError(
                f"tag {tag}",
                "a newly published Release needs an evidence-client authorization; a legacy release proposal proves only a historical Release during recovery",
            )
        if proof.head_sha != commit:
            raise DistributionError(
                f"tag {tag}",
                f"names {commit}, but release proposal #{proof.number} ended at {proof.head_sha}; a published tag is never moved",
            )
    elif isinstance(proof, ClientBootstrap):
        if tag != BOOTSTRAP_TAG or proof.tag != tag:
            raise DistributionError(f"tag {tag}", f"a bootstrap certificate proves only {BOOTSTRAP_TAG}")
        if proof.source_commit != commit:
            raise DistributionError(f"tag {tag}", f"names {commit}, but the bootstrap run built {proof.source_commit}")
    else:
        raise TypeError(f"unknown publication proof {proof!r}")


def _check_package(package: Package, command: str, binstall: bool, packages: Workspace) -> None:
    where = package.manifest_path
    for other in sorted(packages.packages.values(), key=lambda item: item.name):
        if other.metadata and "dist" in other.metadata:
            raise DistributionError(
                f"{other.manifest_path}: package.metadata.dist",
                "is checked in; dist opt-ins are generated from docs/deployment.yaml only",
            )
    if package.repository != CANONICAL_URL:
        raise DistributionError(f"{where}: package.repository", f"must be {CANONICAL_URL}, found {package.repository!r}")
    for name, value in (("description", package.description), ("homepage", package.homepage)):
        if not value:
            raise DistributionError(f"{where}: package.{name}", "is required for a distributed package")
    shipped = [binary for binary in package.binaries if binary.name == command]
    if not shipped:
        raise DistributionError(f"{where}: [[bin]]", f"declares no {command!r} binary")
    if shipped[0].required_features:
        raise DistributionError(f"{where}: [[bin]] {command}", "must not require features; releases use default features")
    for binary in package.binaries:
        if binary.name != command and not binary.required_features:
            raise DistributionError(
                f"{where}: [[bin]] {binary.name}",
                "is built by default; cargo-binstall would require it in the archive. Gate it with required-features",
            )
    if package.name in ASSETS_ONLY:
        if package.metadata and "binstall" in package.metadata:
            raise DistributionError(f"{where}: package.metadata.binstall",
                                    "must be absent; this package ships GitHub Release assets only")
        return
    _check_binstall_metadata(package, binstall)


def _check_binstall_metadata(package: Package, enabled: bool) -> None:
    fields = _json_fields(package.metadata or {}, f"{package.manifest_path}: package.metadata")
    base = ["binstall"]
    fields.mapping(base)
    for key, expected in BINSTALL_URLS.items():
        if fields.string([*base, key]) != expected:
            raise fields.error([*base, key], f"must be {expected!r}")
    strategies = fields.strings([*base, "disabled-strategies"], allow_empty=False)
    expected = BINSTALL_ENABLED_STRATEGIES if enabled else BINSTALL_DISABLED_STRATEGIES
    if strategies != expected:
        state = "enabled" if enabled else "disabled"
        raise fields.error(
            [*base, "disabled-strategies"],
            f"must be {expected} while the binstall channel is {state}; the policy and manifest change together",
        )


def select_verification(package_name: str, packages: Workspace, checkout_commit: str, channels: Mapping[str, str]) -> Preflight:
    """A nonpublishing selection of the current checkout, approved by the
    caller's fixture `channels` rather than `docs/deployment.yaml`, each name
    validated and stored canonically as a policy's would be. It builds
    exactly what a release of the manifest version would, but its
    `publishable: false` keeps it from every upload and tap step, and it never
    updates a formula."""
    if package_name not in ROSTER:
        raise DistributionError("--package", f"{package_name!r} is not one of the packages that ship a binary: {sorted(ROSTER)}")
    package = packages.packages.get(package_name)
    if package is None:
        raise DistributionError("--package", f"{package_name!r} is not a member of this workspace")
    if not _SHA.match(checkout_commit):
        raise DistributionError("--checkout-commit", f"must be a full 40-digit commit SHA, found {checkout_commit!r}")
    resolved: dict[str, str] = {}
    for channel, name in sorted(channels.items()):
        if channel not in SUPPORTED_CHANNELS:
            raise DistributionError(f"--{channel}", f"is not a channel this workflow publishes; expected one of {sorted(SUPPORTED_CHANNELS)}")
        if not isinstance(name, str):
            raise DistributionError(f"--{channel}", f"must be a name, found {_type_name(name)}")
        try:
            name = resolve_channel_name(channel, name)
        except ValueError as error:
            raise DistributionError(f"--{channel}", str(error)) from None
        if channel == "binstall" and name != package.name:
            raise DistributionError("--binstall", f"cargo-binstall installs by package name; it resolves to {package.name!r}, not {name!r}")
        if package.name in ASSETS_ONLY:
            raise DistributionError(f"--{channel}", f"{package.name} ships GitHub Release assets only")
        resolved[channel] = name
    command = ROSTER[package.name]
    _check_package(package, command, "binstall" in resolved, packages)
    version = parse_version(package.version, f"{package.manifest_path}: package.version")
    require_registry_stable(resolved, package.version, False, version_where=f"{package.manifest_path}: package.version",
                            release_where="verify-select")
    tag = f"{package.name}-v{version}"
    record = {
        "package": package.name,
        "command": command,
        "manifest_path": package.manifest_path,
        "version": str(version),
        "commit": checkout_commit,
        "mode": "verify",
        "publishable": False,
        "prerelease": version.prerelease is not None,
        "release": None,
        "publication_proof": None,
        "license": package.license,
        "channels": resolved,
        "revoked_channels": [],
        "formula_update": False,
        "targets": list(package_targets(package.name)),
        "tools": {"dist": DIST_VERSION, "binstall": BINSTALL_VERSION},
    }
    return Preflight(SELECTED, f"verification build of {tag} at {checkout_commit}; never published", tag, record)


def select_bootstrap(current: Policy, packages: Workspace, checkout_commit: str) -> Preflight:
    """The pre-tag build of `BOOTSTRAP_TAG` at the dispatched `main` commit.

    The bootstrap certificate must name its assets' digests before the tag is
    written, so this selection builds them first. It is decided from the
    checkout's own policy and manifest, which the tag will name: the client
    approved with every channel disabled, at exactly the bootstrap version.
    The record is the one a later release preflight of the tag produces, except
    for `mode`, `release`, and `publication_proof`, so its bundle passes
    `check_bundle` there; `publish` still refuses this mode."""
    recognized = recognize_tag(BOOTSTRAP_TAG, packages)
    if isinstance(recognized, Preflight):
        raise DistributionError("bootstrap", recognized.reason)
    package, version = recognized
    if not _SHA.match(checkout_commit):
        raise DistributionError("--checkout-commit", f"must be a full 40-digit commit SHA, found {checkout_commit!r}")
    entry = current.entries.get(package.name)
    if entry is None or not entry.approved:
        raise DistributionError(f"{current.source}: packages.{package.name}.approved", "must be true to bootstrap the client")
    if entry.channels:
        raise DistributionError(f"{current.source}: packages.{package.name}.{sorted(entry.channels)[0]}",
                                "is enabled, but this package ships GitHub Release assets only; disable it")
    command = ROSTER[package.name]
    _check_package(package, command, False, packages)
    if package.version != str(version):
        raise DistributionError(f"{package.manifest_path}: package.version",
                                f"is {package.version!r}, but only {BOOTSTRAP_TAG} is bootstrapped")
    record = {
        "package": package.name,
        "command": command,
        "manifest_path": package.manifest_path,
        "version": str(version),
        "commit": checkout_commit,
        "mode": "bootstrap",
        "publishable": True,
        "prerelease": False,
        "release": None,
        "publication_proof": None,
        "license": package.license,
        "channels": {},
        "revoked_channels": [],
        "formula_update": False,
        "targets": list(package_targets(package.name)),
        "tools": {"dist": DIST_VERSION, "binstall": BINSTALL_VERSION},
    }
    return Preflight(SELECTED, f"bootstrap build of {BOOTSTRAP_TAG} at {checkout_commit}; published only by its Release", BOOTSTRAP_TAG, record)


# ---------------------------------------------------------------------------
# Gathering facts from an event and the forge
# ---------------------------------------------------------------------------


class Forge:
    """Read-only release state. Tests substitute a fake."""

    def release(self, tag: str) -> ReleaseState | None:
        raise NotImplementedError

    def tag_commit(self, tag: str) -> str | None:
        raise NotImplementedError

    def proposal(self, commit: str) -> ProposalProof | PendingSetup | None:
        raise NotImplementedError

    def r2_publication(self, tag: str) -> R2Authorization | PendingSetup | None:
        """The evidence client's recorded publication of `tag`, or None when
        the client records no published Release for it."""
        raise NotImplementedError

    def workflow_run(self, run_id: int) -> Any | None:
        """The run's API record, or None when no such run exists."""
        raise NotImplementedError

    def workflow_jobs(self, run_id: int, attempt: int) -> Any:
        """`GET /actions/runs/{id}/attempts/{attempt}/jobs`."""
        raise NotImplementedError

    def run_artifacts(self, run_id: int) -> Any:
        """`GET /actions/runs/{id}/artifacts`."""
        raise NotImplementedError


def event_tag(event_name: str, payload: Any, *, source: str) -> tuple[str, str] | Preflight:
    """`(mode, tag)` for a published-release or manual recovery event."""
    fields = _json_fields(payload, source)
    if event_name == "release":
        action = fields.string(["action"])
        if action != "published":
            return _ignored(f"release action {action!r} is not published", None)
        return "release", fields.string(["release", "tag_name"])
    if event_name == "workflow_dispatch":
        return "recovery", fields.string(["inputs", "tag"])
    return _ignored(f"event {event_name!r} does not distribute releases", None)


def release_from_payload(payload: Any, *, source: str) -> ReleaseState:
    fields = _json_fields(payload, source)
    author = fields.string(["release", "author", "login"]) if _get(payload, ["release", "author"]) is not _ABSENT else None
    return ReleaseState(
        tag=fields.string(["release", "tag_name"]),
        release_id=fields.integer(["release", "id"]),
        draft=fields.boolean(["release", "draft"]),
        prerelease=fields.boolean(["release", "prerelease"]),
        url=fields.string(["release", "html_url"]),
        author=author,
    )


# The certificate a protected bootstrap run stores as its
# `BOOTSTRAP_CERTIFICATE_ARTIFACT` before it writes `BOOTSTRAP_TAG`.
BOOTSTRAP_CERTIFICATE_KIND = "client_bootstrap_certificate"
BOOTSTRAP_CERTIFICATE_FIELDS = frozenset({"kind", "schema_version", "repository", "tag", "source_commit", "run",
                                          "release_app", "old_verifier", "artifacts"})
_HEX64 = re.compile(r"^[0-9a-f]{64}$")


def _digest(fields: Fields, path: list[Any]) -> str:
    value = fields.string(path)
    if not _HEX64.match(value):
        raise fields.error(path, f"must be 64 lowercase hex digits, found {value!r}")
    return value


# Each `old_verifier.note_refs` entry: the note ref the old verifier read and
# the commit it pointed at, so the certificate pins the exact evidence.
_NOTE_REF = re.compile(r"^refs/notes/[A-Za-z0-9._/-]+@[0-9a-f]{40}$")


@dataclass(frozen=True)
class BootstrapCertificate:
    source_commit: str
    run_id: int
    run_attempt: int
    release_app: str
    plan_sha256: str
    selected_ids: tuple[str, ...]
    note_refs: tuple[str, ...]
    artifacts: tuple[tuple[str, str], ...]


def parse_bootstrap_certificate(certificate: bytes, *, source: str, tag: str) -> BootstrapCertificate:
    """The certificate's own fields, strictly: exactly
    `BOOTSTRAP_CERTIFICATE_FIELDS`, for `BOOTSTRAP_TAG` only."""
    fields = _json_fields(load_json(certificate, source=source), source)
    kind = fields.string(["kind"])
    if kind != BOOTSTRAP_CERTIFICATE_KIND:
        raise fields.error(["kind"], f"must be {BOOTSTRAP_CERTIFICATE_KIND!r}, found {kind!r}")
    if fields.integer(["schema_version"]) != 1:
        raise fields.error(["schema_version"], "must be 1")
    _exact_keys(fields, [], BOOTSTRAP_CERTIFICATE_FIELDS)
    if fields.string(["repository"]) != CANONICAL_REPOSITORY:
        raise fields.error(["repository"], f"must be {CANONICAL_REPOSITORY}")
    if fields.string(["tag"]) != BOOTSTRAP_TAG or tag != BOOTSTRAP_TAG:
        raise fields.error(["tag"], f"a bootstrap certificate proves only {BOOTSTRAP_TAG}, and this run distributes {tag}")
    source_commit = fields.sha(["source_commit"])
    _exact_keys(fields, ["run"], frozenset({"id", "attempt"}))
    run_id, attempt = fields.integer(["run", "id"]), fields.integer(["run", "attempt"])
    if run_id <= 0 or attempt <= 0:
        raise fields.error(["run"], "must name a positive run id and attempt")
    release_app = fields.string(["release_app"])
    _exact_keys(fields, ["old_verifier"], frozenset({"plan_sha256", "selected_ids", "note_refs"}))
    plan = _digest(fields, ["old_verifier", "plan_sha256"])
    selected = fields.strings(["old_verifier", "selected_ids"], allow_empty=False)
    notes = fields.strings(["old_verifier", "note_refs"], allow_empty=False)
    for index, ref in enumerate(notes):
        if not _NOTE_REF.match(ref):
            raise fields.error(["old_verifier", "note_refs", index], f"must be a refs/notes/ ref and its commit, `<ref>@<sha>`, found {ref!r}")
    artifacts: list[tuple[str, str]] = []
    for index in range(len(fields.records(["artifacts"], allow_empty=False))):
        base = ["artifacts", index]
        _exact_keys(fields, base, frozenset({"name", "sha256"}))
        name = fields.asset_name([*base, "name"])
        if any(name == seen for seen, _ in artifacts):
            raise fields.error([*base, "name"], f"duplicate artifact {name!r}")
        artifacts.append((name, _digest(fields, [*base, "sha256"])))
    return BootstrapCertificate(source_commit, run_id, attempt, release_app, plan, tuple(selected), tuple(notes),
                                tuple(artifacts))


def verify_bootstrap(certificate: bytes, *, source: str, tag: str, commit: str | None, release: ReleaseState | None,
                     forge: Forge) -> ClientBootstrap | PendingSetup:
    """The `client-bootstrap` proof, from the certificate's bytes and GitHub's
    own record of the run it names: the default-branch bootstrap workflow in
    this repository at the certificate's source commit, that exact attempt,
    every required job successful, the certificate stored as that run's
    artifact, the Release authored by the release App, and the tag at the
    source commit. Nothing is read from the Release body."""
    parsed = parse_bootstrap_certificate(certificate, source=source, tag=tag)
    fields = _json_fields(load_json(certificate, source=source), source)
    source_commit, run_id, attempt, release_app = parsed.source_commit, parsed.run_id, parsed.run_attempt, parsed.release_app

    bot_login = getattr(forge, "bot_login", None)
    if not bot_login:
        return PendingSetup("RELEASE_APP_BOT_LOGIN", "the release App's identity is needed to verify the bootstrap Release (see docs/releases.md)")
    if release_app != bot_login:
        raise fields.error(["release_app"], f"is {release_app!r}, not the release App {bot_login!r}")
    if release is None or release.author != bot_login:
        raise DistributionError(f"release {tag}", f"was not published by the release App {bot_login!r}")
    if commit != source_commit:
        raise DistributionError(f"tag {tag}", f"names {commit}, but the bootstrap run built {source_commit}")
    run = forge.workflow_run(run_id)
    if run is None:
        raise fields.error(["run", "id"], f"run {run_id} does not exist")
    where = f"run {run_id}"
    run_fields = _json_fields(run, where)
    for path, expected in ((["id"], run_id), (["run_attempt"], attempt)):
        if run_fields.integer(path) != expected:
            raise run_fields.error(path, f"must be {expected}")
    for path, expected in ((["repository", "full_name"], CANONICAL_REPOSITORY), (["head_branch"], "main"),
                           (["event"], "workflow_dispatch"), (["head_sha"], source_commit)):
        if run_fields.string(path) != expected:
            raise run_fields.error(path, f"must be {expected!r}; only a default-branch bootstrap dispatch at the source commit proves {BOOTSTRAP_TAG}")
    path = run_fields.string(["path"])
    if path != BOOTSTRAP_WORKFLOW and not path.startswith(f"{BOOTSTRAP_WORKFLOW}@"):
        raise run_fields.error(["path"], f"is {path!r}; only {BOOTSTRAP_WORKFLOW} bootstraps the client")
    jobs_where = f"run {run_id} attempt {attempt} jobs"
    jobs = forge.workflow_jobs(run_id, attempt)
    job_fields = _json_fields(jobs, jobs_where)
    records = job_fields.records(["jobs"], allow_empty=False)
    for required in BOOTSTRAP_REQUIRED_JOBS:
        matches = [index for index in range(len(records)) if job_fields.string(["jobs", index, "name"]) == required]
        if len(matches) != 1:
            raise job_fields.error(["jobs"], f"must hold exactly one {required!r} job, found {len(matches)}")
        conclusion = _get(jobs, ["jobs", matches[0], "conclusion"])
        if conclusion != "success":
            raise job_fields.error(["jobs", matches[0], "conclusion"], f"is {conclusion!r}; the bootstrap's {required!r} job must succeed")
    artifact_where = f"run {run_id} artifacts"
    artifact_fields = _json_fields(forge.run_artifacts(run_id), artifact_where)
    stored = [index for index in range(len(artifact_fields.records(["artifacts"], allow_empty=True)))
              if artifact_fields.string(["artifacts", index, "name"]) == BOOTSTRAP_CERTIFICATE_ARTIFACT]
    if len(stored) != 1 or artifact_fields.boolean(["artifacts", stored[0], "expired"]):
        raise artifact_fields.error(["artifacts"], f"must hold one unexpired {BOOTSTRAP_CERTIFICATE_ARTIFACT!r} artifact")
    return ClientBootstrap(BOOTSTRAP_TAG, run_id, attempt, source_commit, hashlib.sha256(certificate).hexdigest(),
                           parsed.plan_sha256, parsed.selected_ids, parsed.note_refs, parsed.artifacts)


# The gates the old Git-note verifier (`local_evidence.py verify --cells`)
# decides, and the Linux-only command gates it cannot: those are proved by the
# successful post-merge `ci.yml` run at the source commit, whose `ci-gate`
# folds them.
BOOTSTRAP_NOTE_GATES = ("L1", "L2", "browser")
BOOTSTRAP_CI_GATES = ("lint", "check")
BOOTSTRAP_ENVIRONMENTS = ("ubuntu-latest", "macos-latest", "windows-latest", "wsl2-ubuntu")
CI_WORKFLOW = ".github/workflows/ci.yml"


def _check_ci_run(run: Any, commit: str, *, source: str) -> int:
    fields = _json_fields(run, source)
    for path, expected in ((["repository", "full_name"], CANONICAL_REPOSITORY), (["head_branch"], "main"),
                           (["event"], "push"), (["head_sha"], commit), (["status"], "completed"),
                           (["conclusion"], "success")):
        if fields.string(path) != expected:
            raise fields.error(path, f"must be {expected!r}; only main's successful post-merge CI run at {commit} proves its lint and check cells")
    path = fields.string(["path"])
    if path != CI_WORKFLOW and not path.startswith(f"{CI_WORKFLOW}@"):
        raise fields.error(["path"], f"is {path!r}, not {CI_WORKFLOW}")
    return fields.integer(["id"])


def bootstrap_certificate(selection: Selection, *, plan: bytes, plan_source: str, accepted: Any, accepted_source: str,
                          note_refs: Sequence[str], bundle: Path, run_id: int, run_attempt: int, release_app: str,
                          ci_run: Any = None, ci_run_source: str = "ci run") -> dict[str, Any]:
    """The `client_bootstrap_certificate` the bootstrap run stores before it
    writes `BOOTSTRAP_TAG`.

    Every cell of the frozen release plan must be proven: the note-recorded
    gates by the old verifier's `accepted` cells, the command gates by
    `ci_run`. The client must have a cell on each of the four environments.
    The artifacts are every asset of the checked bootstrap bundle, which is
    what the Release later receives byte for byte. Nothing here asks the
    evidence client: the client being published is what would answer."""
    if selection.mode != "bootstrap" or selection.tag != BOOTSTRAP_TAG:
        raise DistributionError("selection", f"is a {selection.mode!r} selection of {selection.tag}; only the {BOOTSTRAP_TAG} bootstrap build is certified")
    commit = selection.commit
    plan_fields = _json_fields(load_json(plan, source=plan_source), plan_source)
    if plan_fields.sha(["head"]) != commit:
        raise plan_fields.error(["head"], f"must be the bootstrap commit {commit}")
    cells = plan_fields.records(["cells"], allow_empty=False)
    accepted_fields = _json_fields(accepted, accepted_source)
    if not isinstance(accepted, list):
        raise DistributionError(accepted_source, "must be the old verifier's accepted-cell list")
    credited: dict[tuple[str, str, str], str] = {}
    for index in range(len(accepted)):
        key = tuple(accepted_fields.string([index, name]) for name in ("package", "environment", "gate"))
        outcome = _get(accepted, [index, "outcome"])
        if outcome is not _ABSENT and outcome != "pass":
            raise accepted_fields.error([index, "outcome"], f"is {outcome!r}; an accepted cell passed")
        evidence = accepted_fields.mapping([index, "evidence"])
        if "observation" in evidence:
            identity = accepted_fields.string([index, "evidence", "observation"])
        elif "commit" in evidence:
            identity = f"note:{accepted_fields.sha([index, 'evidence', 'commit'])}"
        else:
            identity = accepted_fields.string([index, "evidence", "ref"])
        credited[key] = identity  # type: ignore[index]
    ci_id: int | None = None
    selected: list[str] = []
    unproven: list[str] = []
    environments: set[str] = set()
    for index in range(len(cells)):
        package, environment, gate = (plan_fields.string(["cells", index, name]) for name in ("package", "environment", "gate"))
        label = f"{package}/{environment}/{gate}"
        if package == selection.package:
            environments.add(environment)
        if gate in BOOTSTRAP_NOTE_GATES:
            identity = credited.get((package, environment, gate))
            if identity is None:
                unproven.append(label)
                continue
            selected.append(f"{label}={identity}")
        elif gate in BOOTSTRAP_CI_GATES:
            if ci_run is None:
                unproven.append(label)
                continue
            if ci_id is None:
                ci_id = _check_ci_run(ci_run, commit, source=ci_run_source)
            selected.append(f"{label}=ci-run:{ci_id}")
        else:
            raise plan_fields.error(["cells", index, "gate"], f"is {gate!r}, which no bootstrap verifier proves")
    if unproven:
        raise DistributionError(plan_source, f"has cells with no qualifying old-note evidence at {commit}: {sorted(unproven)}")
    missing = sorted(set(BOOTSTRAP_ENVIRONMENTS) - environments)
    if missing:
        raise DistributionError(plan_source, f"plans no {selection.package} cell on {missing}; the bootstrap proves all four environments")
    refs = sorted(set(note_refs))
    if not refs:
        raise DistributionError("--note-ref", "at least one final note ref is required")
    for ref in refs:
        if not _NOTE_REF.match(ref):
            raise DistributionError("--note-ref", f"must be `<refs/notes/...>@<sha>`, found {ref!r}")
    if not release_app.strip():
        raise PendingSetup("RELEASE_APP_BOT_LOGIN", "the release App's identity is recorded in the bootstrap certificate (see docs/releases.md)")
    found = _check_bundle_contents(bundle, selection)
    certificate = {
        "kind": BOOTSTRAP_CERTIFICATE_KIND,
        "schema_version": 1,
        "repository": CANONICAL_REPOSITORY,
        "tag": BOOTSTRAP_TAG,
        "source_commit": commit,
        "run": {"id": run_id, "attempt": run_attempt},
        "release_app": release_app,
        "old_verifier": {"plan_sha256": hashlib.sha256(plan).hexdigest(), "selected_ids": sorted(selected),
                         "note_refs": refs},
        "artifacts": [{"name": name, "sha256": hashlib.sha256(_read_file(found.assets[name])).hexdigest()}
                      for name in sorted(found.assets)],
    }
    # What is stored must be what distribution accepts.
    parse_bootstrap_certificate(render_json(certificate), source="bootstrap certificate", tag=BOOTSTRAP_TAG)
    return certificate


def bootstrap_run(listing: Any, commit: str, *, source: str) -> tuple[int, bool]:
    """`(run id, completed)` of the one bootstrap dispatch at `commit` in
    `GET /actions/workflows/evidence-client-bootstrap.yml/runs`: GitHub's
    record, never a Release body. A completed run that did not succeed is
    discarded; a running one is returned so the caller waits for it, because
    the Release is published while the bootstrap's last job still runs."""
    fields = _json_fields(listing, source)
    found: list[tuple[int, bool]] = []
    for index in range(len(fields.records(["workflow_runs"], allow_empty=True))):
        base = ["workflow_runs", index]
        if fields.string([*base, "head_sha"]) != commit:
            continue
        for key, expected in (("event", "workflow_dispatch"), ("head_branch", "main")):
            if fields.string([*base, key]) != expected:
                raise fields.error([*base, key], f"must be {expected!r}; only a default-branch dispatch bootstraps the client")
        if fields.string([*base, "repository", "full_name"]) != CANONICAL_REPOSITORY:
            raise fields.error([*base, "repository", "full_name"], f"must be {CANONICAL_REPOSITORY}")
        path = fields.string([*base, "path"])
        if path != BOOTSTRAP_WORKFLOW and not path.startswith(f"{BOOTSTRAP_WORKFLOW}@"):
            raise fields.error([*base, "path"], f"is {path!r}, not {BOOTSTRAP_WORKFLOW}")
        completed = fields.string([*base, "status"]) == "completed"
        if completed and _get(listing, [*base, "conclusion"]) != "success":
            continue
        found.append((fields.integer([*base, "id"]), completed))
    if len(found) != 1:
        raise DistributionError(source, f"must hold exactly one successful or running bootstrap dispatch at {commit}, found {len(found)}")
    return found[0]


def gather_proof(mode: str, tag: str, commit: str | None, release: ReleaseState | None, forge: Forge, *,
                 certificate: bytes | None = None, certificate_source: str = "bootstrap certificate",
                 ) -> PublicationProof | PendingSetup | None:
    """The proof preflight decides on: a bootstrap certificate when one is
    given, else the evidence client's recorded publication, else (recovery
    only) the historical merged proposal ending at the tag's commit."""
    if commit is None:
        return None
    if certificate is not None:
        return verify_bootstrap(certificate, source=certificate_source, tag=tag, commit=commit, release=release, forge=forge)
    r2 = forge.r2_publication(tag)
    if isinstance(r2, R2Authorization) or mode != "recovery":
        return r2
    legacy = forge.proposal(commit)
    if isinstance(legacy, ProposalProof) or r2 is None:
        return legacy
    return r2


def gather_facts(
    event_name: str, payload: Any, *, source: str, repository: str, forge: Forge, checkout_commit: str | None,
    tagged: Workspace, certificate: bytes | None = None, certificate_source: str = "bootstrap certificate",
) -> ReleaseFacts | Preflight:
    found = event_tag(event_name, payload, source=source)
    if isinstance(found, Preflight):
        return found
    mode, tag = found
    recognized = recognize_tag(tag, tagged)
    if isinstance(recognized, Preflight):
        return recognized
    if mode == "release":
        release = release_from_payload(payload, source=source)
        repo_name = _json_fields(payload, source).string(["repository", "full_name"])
        if repo_name != repository:
            raise DistributionError(f"{source}: repository.full_name", f"is {repo_name!r}, but the run is in {repository!r}")
        # The API, not only the event, must agree the Release is published.
        current = forge.release(tag)
        if current is None or current.release_id != release.release_id:
            raise DistributionError(f"release {tag}", "the event's Release is not the repository's Release for this tag")
        release = current
    else:
        release = forge.release(tag)
    tag_commit = forge.tag_commit(tag)
    proof = gather_proof(mode, tag, tag_commit, release, forge, certificate=certificate,
                         certificate_source=certificate_source)
    return ReleaseFacts(mode, repository, tag, release, tag_commit, checkout_commit, proof)


class FixtureForge(Forge):
    """Forge state from a JSON document, for fixtures and nonpublishing runs:
    `{"releases": {tag: {...}}, "tags": {tag: sha}, "proposals": {sha: {...} | "pending"}}`
    (a release's optional `author` is its author's login),
    plus `"publications": {tag: {"head", "manifest", "release_id"} | "pending"}`,
    `"runs": {id: {...}}`, `"jobs": {"id/attempt": {...}}`, and
    `"artifacts": {id: {...}}`, each required only when it is looked up."""

    def __init__(self, data: Any, *, source: str) -> None:
        self.fields = _json_fields(data, source)
        for key in ("releases", "tags", "proposals"):
            self.fields.mapping([key])

    def release(self, tag: str) -> ReleaseState | None:
        if tag not in self.fields.document.value["releases"]:
            return None
        base = ["releases", tag]
        return ReleaseState(
            tag=self.fields.string([*base, "tag_name"]),
            release_id=self.fields.integer([*base, "id"]),
            draft=self.fields.boolean([*base, "draft"]),
            prerelease=self.fields.boolean([*base, "prerelease"]),
            url=self.fields.string([*base, "html_url"]),
            author=self.fields.string([*base, "author"]) if "author" in self.fields.document.value["releases"][tag] else None,
        )

    def tag_commit(self, tag: str) -> str | None:
        return self.fields.sha(["tags", tag]) if tag in self.fields.document.value["tags"] else None

    def proposal(self, commit: str) -> ProposalProof | PendingSetup | None:
        if commit not in self.fields.document.value["proposals"]:
            return None
        base = ["proposals", commit]
        if self.fields.document.value["proposals"][commit] == "pending":
            return PendingSetup("RELEASE_APP_BOT_LOGIN", "the release App is not configured (see docs/releases.md)")
        return ProposalProof(self.fields.integer([*base, "number"]), self.fields.sha([*base, "head_sha"]), self.fields.sha([*base, "merge_sha"]))

    def r2_publication(self, tag: str) -> R2Authorization | PendingSetup | None:
        publications = self.fields.mapping(["publications"]) if "publications" in self.fields.document.value else {}
        if tag not in publications:
            return None
        if publications[tag] == "pending":
            return PendingSetup("--evidence-client", "the evidence client is not configured")
        base = ["publications", tag]
        return R2Authorization(tag, self.fields.sha([*base, "head"]), _digest(self.fields, [*base, "manifest", "sha256"]),
                               self.fields.integer([*base, "manifest", "bytes"]), self.fields.integer([*base, "release_id"]))

    def workflow_run(self, run_id: int) -> Any | None:
        return self.fields.mapping(["runs"]).get(str(run_id))

    def workflow_jobs(self, run_id: int, attempt: int) -> Any:
        return self.fields.mapping(["jobs", f"{run_id}/{attempt}"])

    def run_artifacts(self, run_id: int) -> Any:
        return self.fields.mapping(["artifacts", str(run_id)])


class GitHubForge(Forge):
    """The GitHub API, `git ls-remote`, and the evidence client, read-only.
    The legacy proposal proof is the merged pull request whose head is the
    tag's commit, accepted only when `release_path.select_publication`
    accepts it as a release proposal. The R2 proof is the client's read-only
    `release distribution-proof` for the tag; `client` None leaves it pending."""

    def __init__(self, *, repository: str, token: str | None, bot_login: str | None, repo: Path,
                 client: EvidenceClientRunner | None = None) -> None:
        self.repository = repository
        self.token = token
        self.bot_login = bot_login
        self.repo = repo
        self.client = client
        self.api = os.environ.get("GITHUB_API_URL", "https://api.github.com").rstrip("/")

    def _get(self, path: str) -> tuple[int, Any]:
        request = urllib.request.Request(f"{self.api}{path}")
        request.add_header("Accept", "application/vnd.github+json")
        request.add_header("X-GitHub-Api-Version", "2022-11-28")
        if self.token:
            request.add_header("Authorization", f"Bearer {self.token}")
        try:
            with urllib.request.urlopen(request, timeout=30) as response:
                return response.status, load_json(response.read(), source=f"GET {path}")
        except urllib.error.HTTPError as error:
            return error.code, None
        except (urllib.error.URLError, TimeoutError, OSError) as error:
            raise DistributionError(f"GET {path}", f"request failed: {error}") from None

    def release(self, tag: str) -> ReleaseState | None:
        path = f"/repos/{self.repository}/releases/tags/{urllib.parse.quote(tag, safe='')}"
        status, body = self._get(path)
        if status == 404:
            return None
        if status != 200:
            raise DistributionError(f"GET {path}", f"unexpected HTTP {status}")
        return release_from_payload({"release": body}, source=f"GET {path}")

    def tag_commit(self, tag: str) -> str | None:
        ref = f"refs/tags/{tag}"
        result = subprocess.run(
            ["git", "ls-remote", "--tags", "origin", ref, f"{ref}^{{}}"],
            cwd=self.repo, capture_output=True, text=True, timeout=60, check=False,
            env={**os.environ, "GIT_TERMINAL_PROMPT": "0"},
        )
        if result.returncode != 0:
            raise DistributionError(f"git ls-remote {tag}", result.stderr.strip() or f"exit {result.returncode}")
        try:
            return peeled_tag_target(result.stdout, tag)
        except ReleasePathError as error:
            raise DistributionError(error.path, error.message) from None

    def proposal(self, commit: str) -> ProposalProof | PendingSetup | None:
        if not self.bot_login:
            return PendingSetup(
                "RELEASE_APP_BOT_LOGIN",
                "repository variable is not set; distribution needs the release App's identity to prove the tag came from a reviewed proposal (see docs/releases.md)",
            )
        path = f"/repos/{self.repository}/commits/{commit}/pulls"
        status, body = self._get(path)
        if status != 200 or not isinstance(body, list):
            raise DistributionError(f"GET {path}", f"unexpected HTTP {status} or non-list body")
        for index, _ in enumerate(body):
            number = _json_fields(body, f"GET {path}").integer([index, "number"])
            pull_path = f"/repos/{self.repository}/pulls/{number}"
            status, pull = self._get(pull_path)
            if status != 200:
                raise DistributionError(f"GET {pull_path}", f"unexpected HTTP {status}")
            event = {"action": "closed", "pull_request": pull}
            try:
                selection = select_publication("pull_request", self.repository, event, self.bot_login)
            except ReleasePathError as error:
                raise DistributionError(f"pull request #{number}: {error.path}", error.message) from None
            if selection.selected and selection.outputs["head_sha"] == commit:
                return ProposalProof(number, selection.outputs["head_sha"], selection.outputs["merge_sha"])
        return None

    def r2_publication(self, tag: str) -> R2Authorization | PendingSetup | None:
        if self.client is None:
            return PendingSetup("--evidence-client", "distribution needs the pinned evidence client to prove a release was authorized (see docs/distribution.md)")
        state, proof, reasons = run_distribution_proof(self.client, tag)
        if state == "conflict":
            raise DistributionError(f"evidence-client release distribution-proof {tag}", f"conflict: {'; '.join(reasons)}")
        return proof

    def workflow_run(self, run_id: int) -> Any | None:
        path = f"/repos/{self.repository}/actions/runs/{run_id}"
        status, body = self._get(path)
        if status == 404:
            return None
        if status != 200:
            raise DistributionError(f"GET {path}", f"unexpected HTTP {status}")
        return body

    def workflow_jobs(self, run_id: int, attempt: int) -> Any:
        path = f"/repos/{self.repository}/actions/runs/{run_id}/attempts/{attempt}/jobs?per_page=100"
        status, body = self._get(path)
        if status != 200:
            raise DistributionError(f"GET {path}", f"unexpected HTTP {status}")
        return body

    def run_artifacts(self, run_id: int) -> Any:
        path = f"/repos/{self.repository}/actions/runs/{run_id}/artifacts?per_page=100"
        status, body = self._get(path)
        if status != 200:
            raise DistributionError(f"GET {path}", f"unexpected HTTP {status}")
        return body


# ---------------------------------------------------------------------------
# dist configuration and plan
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class Selection:
    """A successful preflight record; the only input build steps accept."""

    record: dict[str, Any]

    @classmethod
    def from_json(cls, payload: Any, *, source: str) -> Selection:
        fields = _json_fields(payload, source)
        status = fields.string(["status"])
        if status != SELECTED:
            raise fields.error(["status"], f"is {status!r}; only a selected preflight result can be built")
        package = fields.string(["package"])
        if ROSTER.get(package) != fields.string(["command"]):
            raise fields.error(["command"], f"is not {package}'s shipping command")
        fields.string(["manifest_path"])
        fields.version(["version"])
        fields.string(["tag"])
        fields.sha(["commit"])
        if fields.strings(["targets"], allow_empty=False) != list(package_targets(package)):
            raise fields.error(["targets"], f"must be {list(package_targets(package))}")
        channels = fields.mapping(["channels"])
        for channel in channels:
            if channel not in SUPPORTED_CHANNELS:
                raise fields.error(["channels", channel], "is not a supported channel")
            name = fields.string(["channels", channel])
            try:
                canonical = resolve_channel_name(channel, name)
            except ValueError as error:
                raise fields.error(["channels", channel], str(error)) from None
            if canonical != name:
                raise fields.error(["channels", channel], f"must be the canonical name {canonical!r}, found {name!r}")
        # Selections written before `license` existed omit it; a wheel's
        # metadata needs it, so `uv` requires a string.
        license = fields.lookup(["license"])
        if license is not None and license is not _ABSENT:
            fields.string(["license"])
        elif "uv" in channels:
            raise fields.error(["license"], f"is {'absent' if license is _ABSENT else 'null'}, but the uv channel needs the package's license")
        if any(channel in channels for channel in REGISTRY_CHANNELS):
            require_registry_stable(channels, fields.string(["version"]), fields.boolean(["prerelease"]),
                                    version_where=fields.document.where(["version"]),
                                    release_where=fields.document.where(["prerelease"]))
        fields.boolean(["formula_update"])
        mode = fields.string(["mode"])
        if mode not in SELECTION_MODES:
            raise fields.error(["mode"], f"must be one of {list(SELECTION_MODES)}, found {mode!r}")
        # Only a release or recovery preflight may publish; a verification
        # record claiming otherwise is forged.
        if fields.boolean(["publishable"]) != (mode != "verify"):
            raise fields.error(["publishable"], f"must be {str(mode != 'verify').lower()} for mode {mode!r}")
        return cls(payload)

    def __getattr__(self, name: str) -> Any:
        try:
            return self.record[name]
        except KeyError:
            raise AttributeError(name) from None


@dataclass(frozen=True)
class DistConfig:
    manifest_path: str
    overlay: str


def source_text(selection: Selection) -> str:
    """The archive's `SOURCE.txt`: where the exact source of these binaries is."""
    package_dir = PurePath(selection.manifest_path).parent.as_posix()
    return (
        f"{selection.package} {selection.version} ({selection.command})\n"
        f"License: AGPL-3.0-only, see LICENSE; third-party notices are in {NOTICES_NAME}.\n"
        f"Source: {CANONICAL_URL}/tree/{selection.tag}/{package_dir}\n"
        f"Commit: {CANONICAL_URL}/commit/{selection.commit}\n"
    )


def render_dist_config(selection: Selection) -> DistConfig:
    """The `[package.metadata.dist]` opt-in appended to the selected
    package's manifest in the temporary distribution copy. It names only that
    package and its one command.

    dist 0.34.0 ignores unknown keys silently, so every key here is one its
    `config/v0.rs` defines; `validate_plan` and the archive inspection prove
    their effect rather than trusting acceptance. The glibc floor is not
    here: dist's installer reads `min-glibc-version` from the workspace
    configuration only, so `dist-workspace.toml` carries it."""
    if not isinstance(selection, Selection):
        raise TypeError("render_dist_config requires a Selection from a successful preflight")
    installers = ["shell"]
    lines = ["", "# Generated by scripts/ci/distribution.py config for " + selection.tag + "; never checked in.",
             "[package.metadata.dist]", "dist = true"]
    if "brew" in selection.channels:
        installers.append("homebrew")
        lines += [f"formula = {json.dumps(selection.channels['brew'])}", f"tap = {json.dumps(HOMEBREW_TAP)}"]
    if "npm" in selection.channels:
        # dist writes only the raw wrapper (`{package}-npm-package.tar.gz`);
        # `scripts/distribution/npm_package.py` hardens it and the workflow's
        # own publisher, never dist's, uploads it.
        installers.append("npm")
        scope, _, leaf = selection.channels["npm"].rpartition("/")
        if scope:
            lines.append(f"npm-scope = {json.dumps(scope)}")
        lines.append(f"npm-package = {json.dumps(leaf)}")
    lines.append(f"installers = {json.dumps(installers)}")
    # A package with its own target list (only the evidence client's MSVC ZIP)
    # names it; every other package keeps the workspace's four targets.
    if tuple(selection.targets) != TARGETS:
        lines.append(f"targets = {json.dumps(list(selection.targets))}")
    # Relative to the package directory; `stage` writes both files there.
    lines.append(f"include = {json.dumps([f'{GENERATED_DIR}/{name}' for name in GENERATED_FILES])}")
    # `binaries` replaces the package's packageables (`DistGraphBuilder::add_variant`),
    # so test-helper binaries never reach an archive.
    lines += ["", "[package.metadata.dist.binaries]", f'"*" = [{json.dumps(selection.command)}]', ""]
    return DistConfig(selection.manifest_path, "\n".join(lines))


# ---------------------------------------------------------------------------
# Staging: the tagged checkout plus the generated opt-in, in a temporary copy
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class Staged:
    root: Path
    manifest_path: str
    generated: list[str]
    tracked_files: int
    overlay_diff: str

    def as_json(self) -> dict[str, Any]:
        return {"status": "staged", "root": self.root.as_posix(), "manifest_path": self.manifest_path,
                "generated": self.generated, "tracked_files": self.tracked_files}


def _git(source: Path, *args: str, run: Callable[..., subprocess.CompletedProcess[bytes]] = subprocess.run) -> bytes:
    result = run(["git", *args], cwd=source, capture_output=True, timeout=300, check=False)
    if result.returncode != 0:
        raise DistributionError(f"git {' '.join(args)} ({source.as_posix()})", result.stderr.decode("utf-8", "replace").strip())
    return result.stdout


def tracked_paths(source: Path, commit: str) -> list[str]:
    """The checkout's tracked files, after proving it is exactly `commit`
    with no tracked modification. Untracked and ignored files (a `target/`
    directory, say) are never staged."""
    head = _git(source, "rev-parse", "HEAD").decode().strip()
    if head != commit:
        raise DistributionError(f"checkout {source.as_posix()}", f"is at {head}, not the selected commit {commit}")
    dirty = _git(source, "status", "--porcelain=v1", "-z", "--untracked-files=no")
    if dirty:
        changed = sorted(entry[3:].decode("utf-8", "replace") for entry in dirty.split(b"\0") if entry)
        raise DistributionError(f"checkout {source.as_posix()}", f"has tracked modifications: {changed[:5]}")
    paths = [entry.decode("utf-8") for entry in _git(source, "ls-files", "-z", "--cached").split(b"\0") if entry]
    if not paths:
        raise DistributionError(f"checkout {source.as_posix()}", "tracks no files")
    return paths


def _copy_tracked(source: Path, dest: Path, paths: Sequence[str]) -> None:
    for relative in paths:
        origin = source / relative
        target = dest / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        if origin.is_symlink():
            os.symlink(os.readlink(origin), target)
        elif origin.is_file():
            shutil.copy2(origin, target)
        else:
            raise DistributionError(relative, "is tracked but is not a regular file or symlink (a submodule?); it cannot be staged")


def stage_distribution(selection: Selection, *, source: Path, dest: Path, notices: Path) -> Staged:
    """Copy the selected tagged checkout into `dest`, append the generated
    opt-in to the selected manifest, and add `SOURCE.txt` and the third-party
    notices beside it. `source` is never written.

    Before returning, every staged file is compared byte for byte with the
    checkout: the only differences allowed are the appended opt-in and the
    generated files, so the production sources and `Cargo.lock` that dist
    builds are the tagged ones."""
    if not isinstance(selection, Selection):
        raise TypeError("stage_distribution requires a Selection from a successful preflight")
    if dest.exists() and any(dest.iterdir()):
        raise DistributionError(dest.as_posix(), "must be absent or empty; staging never reuses a tree")
    try:
        notice_bytes = notices.read_bytes()
    except OSError as error:
        raise DistributionError(notices.as_posix(), f"cannot read the third-party notices: {error}") from None
    if not notice_bytes.strip():
        raise DistributionError(notices.as_posix(), "is empty; the archive must carry third-party notices")
    paths = tracked_paths(source, selection.commit)
    package_dir = PurePath(selection.manifest_path).parent
    generated = [(package_dir / GENERATED_DIR / name).as_posix() for name in GENERATED_FILES]
    clash = sorted(set(generated) & set(paths))
    if clash or any(path.startswith(f"{(package_dir / GENERATED_DIR).as_posix()}/") for path in paths):
        raise DistributionError(selection.manifest_path, f"{(package_dir / GENERATED_DIR).as_posix()} is tracked; it is reserved for generated files")
    if selection.manifest_path not in paths:
        raise DistributionError(selection.manifest_path, "is not a tracked file of the checkout")
    dest.mkdir(parents=True, exist_ok=True)
    _copy_tracked(source, dest, paths)
    config = render_dist_config(selection)
    original = (source / selection.manifest_path).read_bytes()
    if not original.endswith(b"\n"):
        raise DistributionError(selection.manifest_path, "must end with a newline before the opt-in is appended")
    (dest / selection.manifest_path).write_bytes(original + config.overlay.encode("utf-8"))
    contents = {generated[0]: source_text(selection).encode("utf-8"), generated[1]: notice_bytes}
    for relative, data in contents.items():
        (dest / relative).parent.mkdir(parents=True, exist_ok=True)
        (dest / relative).write_bytes(data)
    verify_staging(source, dest, paths, selection.manifest_path, config.overlay, contents)
    diff = "".join(difflib.unified_diff(
        original.decode("utf-8").splitlines(keepends=True),
        (original + config.overlay.encode("utf-8")).decode("utf-8").splitlines(keepends=True),
        fromfile=f"a/{selection.manifest_path}", tofile=f"b/{selection.manifest_path}"))
    return Staged(dest, selection.manifest_path, generated, len(paths), diff)


def verify_staging(source: Path, dest: Path, paths: Sequence[str], manifest_path: str, overlay: str,
                   generated: Mapping[str, bytes]) -> None:
    """Refuse a staged tree that differs from the checkout anywhere but the
    appended opt-in and the generated files."""
    expected = set(paths) | set(generated)
    found: set[str] = set()
    for directory, dirnames, filenames in os.walk(dest):
        base = Path(directory)
        for name in [*filenames, *(d for d in dirnames if (base / d).is_symlink())]:
            found.add((base / name).relative_to(dest).as_posix())
    extra = sorted(found - expected)
    missing = sorted(expected - found)
    if extra or missing:
        raise DistributionError(f"staging {dest.as_posix()}", f"file set differs from the checkout: extra {extra[:5]}, missing {missing[:5]}")
    for relative in paths:
        origin, staged = source / relative, dest / relative
        if origin.is_symlink() or staged.is_symlink():
            if not (origin.is_symlink() and staged.is_symlink() and os.readlink(origin) == os.readlink(staged)):
                raise DistributionError(f"staging {relative}", "symlink differs from the checkout")
            continue
        want = origin.read_bytes()
        if relative == manifest_path:
            want += overlay.encode("utf-8")
        if staged.read_bytes() != want:
            raise DistributionError(f"staging {relative}", "differs from the tagged checkout; only the dist opt-in may change")
    for relative, data in generated.items():
        if (dest / relative).read_bytes() != data:
            raise DistributionError(f"staging {relative}", "differs from the generated content")


# ---------------------------------------------------------------------------
# dist plan validation
# ---------------------------------------------------------------------------


def expected_release_assets(selection: Selection) -> set[str]:
    """Every file a selected release publishes besides the provenance record."""
    names = {f"{selection.package}-installer.sh", "sha256.sum"}
    if "brew" in selection.channels:
        names.add(f"{selection.channels['brew']}.rb")
    for target in selection.targets:
        names |= {archive_name(selection.package, target), archive_name(selection.package, target) + ".sha256"}
    return names


def npm_raw_name(package: str) -> str:
    """dist's raw npm wrapper, a global build output that is never a Release
    asset: the hardened `npm_package_name` replaces it."""
    return f"{package}-npm-package.tar.gz"


def npm_package_name(package: str) -> str:
    """The hardened, deterministic npm tarball a schema-2 bundle carries."""
    return f"{package}-npm-package.tgz"


def expected_dist_artifacts(selection: Selection) -> set[str]:
    """Every artifact dist's plan lists: the Release assets plus, with npm
    selected, the raw npm wrapper."""
    names = expected_release_assets(selection)
    if "npm" in selection.channels:
        names.add(npm_raw_name(selection.package))
    return names


def archive_name(package: str, target: str) -> str:
    """dist's archive for `target`: a ZIP on Windows, `.tar.xz` elsewhere."""
    return f"{package}-{target}{'.zip' if target.endswith('-windows-msvc') else '.tar.xz'}"


def installer_targets(selection: Selection) -> list[str]:
    """The targets the shell installer covers: every selected target but Windows."""
    return [target for target in selection.targets if not target.endswith("-windows-msvc")]


def validate_plan(selection: Selection, plan: Any) -> None:
    """A `dist plan --output-format=json` manifest releases exactly the
    selected package and version, for exactly the selection's targets, shipping only
    the selected command plus the license, readme, and generated notices, from
    the tag's own download path, with no installer or publisher beyond the
    effective channels. Field names follow dist 0.34.0's real output
    (`fixtures/distribution/dist-plan-*.json`)."""
    fields = _json_fields(plan, "dist plan")
    if fields.string(["dist_version"]) != DIST_VERSION:
        raise fields.error(["dist_version"], f"must be {DIST_VERSION!r}")
    if fields.string(["announcement_tag"]) != selection.tag:
        raise fields.error(["announcement_tag"], f"must be {selection.tag!r}")
    prerelease = parse_version(selection.version, "selection.version").prerelease is not None
    if fields.boolean(["announcement_is_prerelease"]) != prerelease:
        raise fields.error(["announcement_is_prerelease"], f"must be {str(prerelease).lower()} for {selection.version}")
    releases = fields.records(["releases"], allow_empty=False)
    if len(releases) != 1:
        raise fields.error(["releases"], f"must release exactly one package, found {len(releases)}")
    if fields.string(["releases", 0, "app_name"]) != selection.package:
        raise fields.error(["releases", 0, "app_name"], f"must be {selection.package!r}")
    if fields.string(["releases", 0, "app_version"]) != selection.version:
        raise fields.error(["releases", 0, "app_version"], f"must be {selection.version!r}")
    owner, repo = CANONICAL_REPOSITORY.split("/")
    hosting = ["releases", 0, "hosting", "github"]
    for key, want in (("artifact_base_url", "https://github.com"),
                      ("artifact_download_path", f"/{CANONICAL_REPOSITORY}/releases/download/{selection.tag}"),
                      ("owner", owner), ("repo", repo)):
        if fields.string([*hosting, key]) != want:
            raise fields.error([*hosting, key], f"must be {want!r}")
    if set(fields.mapping(["releases", 0, "hosting"])) != {"github"}:
        raise fields.error(["releases", 0, "hosting"], "must host on GitHub only")
    names = fields.strings(["releases", 0, "artifacts"], allow_empty=False)
    expected = expected_dist_artifacts(selection)
    repeated = sorted({name for name in names if names.count(name) > 1})
    if repeated:
        raise fields.error(["releases", 0, "artifacts"], f"listed more than once: {repeated}")
    if set(names) != expected:
        raise fields.error(["releases", 0, "artifacts"],
                           f"must be exactly {sorted(expected)}; unexpected {sorted(set(names) - expected)}, missing {sorted(expected - set(names))}")
    artifacts = fields.mapping(["artifacts"])
    for name in names:
        if name not in artifacts:
            raise fields.error(["releases", 0, "artifacts"], f"names {name!r}, which artifacts does not define")
    for target in selection.targets:
        name = archive_name(selection.package, target)
        base = ["artifacts", name]
        if fields.string([*base, "kind"]) != "executable-zip":
            raise fields.error([*base, "kind"], "must be 'executable-zip'")
        if fields.strings([*base, "target_triples"], allow_empty=False) != [target]:
            raise fields.error([*base, "target_triples"], f"must be [{target!r}]")
        if fields.string([*base, "checksum"]) != name + ".sha256":
            raise fields.error([*base, "checksum"], f"must be {name + '.sha256'!r}")
        contents = []
        windows = target.endswith("-windows-msvc")
        for index in range(len(fields.records([*base, "assets"], allow_empty=False))):
            name_in_archive = fields.asset_name([*base, "assets", index, "name"])
            kind = fields.string([*base, "assets", index, "kind"])
            # dist names a Windows executable by its command; the file carries `.exe`.
            path = f"{name_in_archive}.exe" if windows and kind == "executable" else name_in_archive
            if fields.asset_name([*base, "assets", index, "path"]) != path:
                raise fields.error([*base, "assets", index, "path"], f"must be {path!r}, at the archive's top level")
            contents.append((kind, name_in_archive))
        contents.sort()
        executables = [asset for kind, asset in contents if kind == "executable"]
        if executables != [selection.command]:
            raise fields.error([*base, "assets"], f"must ship exactly [{selection.command!r}], found {executables}")
        other = [(kind, asset) for kind, asset in contents if kind != "executable"]
        if not {("license", "LICENSE"), ("readme", "README.md")} <= set(other):
            raise fields.error([*base, "assets"], f"must include the root LICENSE and the package README, found {other}")
        for kind, asset in other:
            # dist includes a package's release-plz `CHANGELOG.md` when the
            # package directory has one; it is documentation, never code.
            if (kind, asset) == ("changelog", CHANGELOG_NAME):
                continue
            if kind not in ("license", "readme") and asset not in GENERATED_FILES:
                raise fields.error([*base, "assets"], f"carries an unexpected {kind} asset {asset!r}")
        if not set(GENERATED_FILES) <= {asset for _, asset in other}:
            raise fields.error([*base, "assets"], f"must include the generated {list(GENERATED_FILES)}")
    installer_names = [f"{selection.package}-installer.sh"]
    if "npm" in selection.channels:
        installer_names.append(npm_raw_name(selection.package))
    for installer in installer_names:
        base = ["artifacts", installer]
        if fields.string([*base, "kind"]) != "installer":
            raise fields.error([*base, "kind"], "must be 'installer'")
        if sorted(fields.strings([*base, "target_triples"], allow_empty=False)) != sorted(installer_targets(selection)):
            raise fields.error([*base, "target_triples"], f"must cover exactly {sorted(installer_targets(selection))}")


# ---------------------------------------------------------------------------
# Provenance: one deterministic record of what was built, from dist's outputs
# ---------------------------------------------------------------------------

_SUM_LINE = re.compile(r"^([0-9a-f]{64}) [ *](\S+)$")


def read_checksums(assets: Path) -> dict[str, str]:
    """dist's `sha256.sum`, cross-checked with every `.sha256` sidecar it
    wrote. No digest is computed here: these are dist's own values, and
    `scripts/distribution/installers.py check-sums` verifies them against the
    bytes with the platform's checksum tool."""
    source = (assets / "sha256.sum").as_posix()
    try:
        text = (assets / "sha256.sum").read_text(encoding="utf-8")
    except OSError as error:
        raise DistributionError(source, f"cannot read dist's unified checksums: {error}") from None
    sums: dict[str, str] = {}
    for number, line in enumerate(text.splitlines(), 1):
        if not line:
            continue  # dist ends the file with a blank line
        match = _SUM_LINE.match(line)
        if not match:
            raise DistributionError(f"{source}:{number}", f"is not '<sha256>  <name>': {line!r}")
        if match.group(2) in sums:
            raise DistributionError(f"{source}:{number}", f"lists {match.group(2)!r} twice")
        sums[match.group(2)] = match.group(1)
    for sidecar in sorted(assets.glob("*.sha256")):
        line = sidecar.read_text(encoding="utf-8").strip()
        match = _SUM_LINE.match(line)
        name = sidecar.name[: -len(".sha256")]
        if not match or match.group(2) != name:
            raise DistributionError(sidecar.as_posix(), f"is not '<sha256>  {name}': {line!r}")
        if sums.get(name) != match.group(1):
            raise DistributionError(sidecar.as_posix(), f"disagrees with sha256.sum for {name}")
    return sums


def build_provenance(selection: Selection, plan: Any, assets: Path, environments: Sequence[Any]) -> dict[str, Any]:
    """`distribution-provenance.json`: package, tag, commit, targets,
    toolchain, dist pin, build images, and every asset's size and dist
    checksum, in sorted order so the same inputs give the same bytes. Run
    URLs and times stay out; they belong to the workflow artifacts."""
    validate_plan(selection, plan)
    expected = expected_release_assets(selection)
    present = set(_regular_files(assets)) - {PROVENANCE_NAME}
    if present != expected:
        raise DistributionError(assets.as_posix(), f"must hold exactly the planned assets; unexpected {sorted(present - expected)}, missing {sorted(expected - present)}")
    sums = read_checksums(assets)
    for target in selection.targets:
        if archive_name(selection.package, target) not in sums:
            raise DistributionError((assets / "sha256.sum").as_posix(), f"has no checksum for {archive_name(selection.package, target)}")
    builds: dict[str, dict[str, Any]] = {}
    for index, environment in enumerate(environments):
        fields = _json_fields(environment, f"build environment {index}")
        target = fields.string(["target"])
        if target not in selection.targets or target in builds:
            raise fields.error(["target"], f"must be one of {list(selection.targets)}, once each")
        image = fields.mapping(["image"])
        if not image:
            raise fields.error(["image"], "must not be empty; provenance names the build image")
        for key in image:
            fields.string(["image", key])
        builds[target] = {"rustc": fields.string(["rustc"]), "image": dict(sorted(image.items()))}
    if set(builds) != set(selection.targets):
        raise DistributionError("build environments", f"must cover {sorted(selection.targets)}, found {sorted(builds)}")
    toolchains = {build["rustc"] for build in builds.values()}
    if len(toolchains) != 1:
        raise DistributionError("build environments", f"must share one Rust toolchain, found {sorted(toolchains)}")
    return {
        "schema_version": 1,
        "package": selection.package,
        "command": selection.command,
        "version": selection.version,
        "tag": selection.tag,
        "commit": selection.commit,
        "source": f"{CANONICAL_URL}/tree/{selection.tag}",
        "tools": {"dist": DIST_VERSION, "rustc": toolchains.pop()},
        "targets": [{"target": target, "archive": archive_name(selection.package, target), **builds[target]}
                    for target in selection.targets],
        "assets": [{"name": name, "size": (assets / name).stat().st_size, "sha256": sums.get(name)} for name in sorted(expected)],
    }


# ---------------------------------------------------------------------------
# Immutable assets and the Homebrew formula
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class RemoteAsset:
    name: str
    size: int
    asset_id: int
    url: str


@dataclass(frozen=True)
class AssetPlan:
    reuse: list[str]
    upload: list[str]
    conflicts: list[str]
    unrelated: list[str]

    def as_json(self) -> dict[str, Any]:
        return {"reuse": self.reuse, "upload": self.upload, "conflicts": self.conflicts, "unrelated": self.unrelated}


def remote_assets(listing: Any, *, source: str) -> list[RemoteAsset]:
    """A Release's `assets` list from the API. An empty list is valid before
    the first upload; duplicate names are not."""
    fields = _json_fields(listing, source)
    assets = []
    seen: set[str] = set()
    for index, _ in enumerate(fields.records([], allow_empty=True) if isinstance(listing, list) else fields.records(["assets"], allow_empty=True)):
        base = [index] if isinstance(listing, list) else ["assets", index]
        name = fields.asset_name([*base, "name"])
        if name in seen:
            raise fields.error([*base, "name"], f"duplicate asset {name!r}")
        seen.add(name)
        size = fields.integer([*base, "size"])
        if size < 0:
            raise fields.error([*base, "size"], "must not be negative")
        assets.append(RemoteAsset(name, size, fields.integer([*base, "id"]), fields.string([*base, "browser_download_url"])))
    return assets


def reconcile_assets(
    expected: Mapping[str, Path], existing: Sequence[RemoteAsset], read_remote: Callable[[RemoteAsset], Iterator[bytes]]
) -> AssetPlan:
    """Compare every expected asset with the Release before anything is
    uploaded. An identical asset is reused, a missing one is uploaded, and a
    same-name asset with different bytes is a conflict the caller must refuse;
    nothing is ever replaced or deleted."""
    if not expected:
        raise DistributionError("expected assets", "must not be empty")
    by_name = {asset.name: asset for asset in existing}
    reuse, upload, conflicts = [], [], []
    for name in sorted(expected):
        local = expected[name]
        remote = by_name.get(name)
        if remote is None:
            upload.append(name)
        elif remote.size == local.stat().st_size and _same_bytes(local, read_remote(remote), remote):
            reuse.append(name)
        else:
            conflicts.append(name)
    unrelated = sorted(set(by_name) - set(expected))
    return AssetPlan(reuse, upload, conflicts, unrelated)


def _same_bytes(local: Path, remote: Iterator[bytes], asset: RemoteAsset) -> bool:
    """Byte equality in bounded chunks. A remote body shorter than its listed
    size is an error, not a difference."""
    received = 0
    pending = b""
    with local.open("rb") as handle:
        for chunk in remote:
            received += len(chunk)
            pending += chunk
            while len(pending) >= _CHUNK or (pending and received >= asset.size):
                take = pending[:_CHUNK]
                if handle.read(len(take)) != take:
                    return False
                pending = pending[len(take):]
        if received != asset.size:
            raise DistributionError(f"asset {asset.name}", f"download returned {received} of {asset.size} bytes")
        if pending and handle.read(len(pending)) != pending:
            return False
        return handle.read(1) == b""


def download(asset: RemoteAsset, *, token: str | None = None) -> Iterator[bytes]:
    request = urllib.request.Request(asset.url)
    request.add_header("Accept", "application/octet-stream")
    if token:
        request.add_header("Authorization", f"Bearer {token}")
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            while chunk := response.read(_CHUNK):
                yield chunk
    except (urllib.error.URLError, TimeoutError, OSError) as error:
        raise DistributionError(f"asset {asset.name}", f"download failed: {error}") from None


@dataclass(frozen=True)
class FormulaVersion:
    version: str
    formula: bytes


@dataclass(frozen=True)
class TapDecision:
    action: str  # create, update, noop, skip
    reason: str


def select_tap_update(candidate: FormulaVersion, installed: FormulaVersion | None) -> TapDecision:
    """Whether the tap's formula changes, by SemVer order, never lexically. An
    older candidate is a successful no-op (a retried old run never
    downgrades); the same version must have the same formula bytes."""
    version = parse_version(candidate.version, "candidate formula version")
    if version.prerelease is not None:
        return TapDecision("skip", f"{version} is a prerelease; the stable formula is unchanged")
    if installed is None:
        return TapDecision("create", f"the tap has no formula; creating {version}")
    current = parse_version(installed.version, "installed formula version")
    if version > current:
        return TapDecision("update", f"{current} -> {version}")
    if version < current:
        return TapDecision("noop", f"the tap already has newer {current}; {version} is not installed over it")
    if candidate.formula != installed.formula:
        raise DistributionError("formula", f"version {version} is already in the tap with different contents; publish a new version")
    return TapDecision("noop", f"the tap already has identical {version}")


# ---------------------------------------------------------------------------
# Build runners
# ---------------------------------------------------------------------------


def build_matrix(selection: Selection, images: Any, *, source: str) -> list[dict[str, str]]:
    """One build job per selected target, in the selection's order, on the
    runner `.github/distribution/build-images.json` pins for that target. A
    target with no pinned runner is an error, never skipped."""
    fields = _json_fields(images, source)
    fields.mapping(["targets"])
    entries = []
    for target in selection.targets:
        base = ["targets", target]
        fields.mapping(base)
        runner = fields.string([*base, "runner"])
        family = fields.string([*base, "os"])
        expected = "macos" if target.endswith("-apple-darwin") else "windows" if target.endswith("-windows-msvc") else "linux"
        if family != expected:
            raise fields.error([*base, "os"], f"must be {expected!r} for {target}, found {family!r}")
        entries.append({"target": target, "runner": runner, "os": family})
    return entries


# ---------------------------------------------------------------------------
# Build bundles: one verified build, kept as a workflow artifact so a partial
# upload is completed from the same bytes rather than a nondeterministic rebuild
# ---------------------------------------------------------------------------

# Schema 1 is a build that selects no registry; schema 2 adds `registries/`
# and the `registries` record for the npm and PyPI payloads. A bundle's schema
# follows its stored selection, never the fresh one.
BUNDLE_SCHEMA = 1
BUNDLE_REGISTRY_SCHEMA = 2
BUNDLE_RECORD = "bundle.json"
BUNDLE_ENTRIES = frozenset({BUNDLE_RECORD, "selection.json", "plan.json", "build-env", "assets"})
REGISTRIES_DIR = "registries"
AUDITS_DIR = "audits"
# The selection fields a reused bundle must share with the fresh preflight.
BUNDLE_IDENTITY = ("package", "command", "manifest_path", "version", "tag", "commit", "targets", "channels", "publishable")
# The wheel platform tag for each target: the floors `build-images.json`
# builds for (macOS 15.0, glibc 2.35).
WHEEL_PLATFORMS: Mapping[str, str] = {
    "aarch64-apple-darwin": "macosx_15_0_arm64",
    "x86_64-apple-darwin": "macosx_15_0_x86_64",
    "aarch64-unknown-linux-gnu": "manylinux_2_35_aarch64",
    "x86_64-unknown-linux-gnu": "manylinux_2_35_x86_64",
}
_SHA256 = re.compile(r"^[0-9a-f]{64}$")


def render_json(value: Any) -> bytes:
    """The one rendering of every JSON record this module writes to disk,
    including `distribution-provenance.json`, whose bytes are compared."""
    return (json.dumps(value, indent=2, sort_keys=True) + "\n").encode("utf-8")


def bundle_assets(selection: Selection) -> set[str]:
    """Every asset a bundle carries and a Release receives."""
    return expected_release_assets(selection) | {PROVENANCE_NAME}


def registry_channels(selection: Selection) -> list[str]:
    return [channel for channel in REGISTRY_CHANNELS if channel in selection.channels]


def wheel_stem(selection: Selection) -> str:
    """`{distribution}-{version}`: the wheel filename's and its directories'
    prefix, from the canonical PyPI name with `-` as `_`."""
    return f"{selection.channels['uv'].replace('-', '_')}-{selection.version}"


def wheel_name(selection: Selection, target: str) -> str:
    return f"{wheel_stem(selection)}-py3-none-{WHEEL_PLATFORMS[target]}.whl"


def expected_registry_files(selection: Selection, channel: str) -> set[str]:
    if channel == "npm":
        return {npm_package_name(selection.package)}
    if channel == "uv":
        return {wheel_name(selection, target) for target in selection.targets}
    raise ValueError(channel)


def _sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        while chunk := handle.read(_CHUNK):
            digest.update(chunk)
    return digest.hexdigest()


def detach_npm_checksum(selection: Selection, assets: Path, raw: Path) -> str:
    """Remove dist's `sha256.sum` line for the raw npm wrapper after proving
    it names `raw`'s bytes, and return that digest.

    dist lists the raw wrapper in the unified checksums but writes it no
    sidecar, and it is never a Release asset; the published `sha256.sum`
    names exactly the Release's files, as for a release without npm."""
    if "npm" not in selection.channels:
        raise DistributionError("selection", "selects no npm channel; dist wrote no npm wrapper to detach")
    name = npm_raw_name(selection.package)
    unified = assets / "sha256.sum"
    text = _read_file(unified).decode("utf-8")
    kept, found = [], []
    for number, line in enumerate(text.splitlines(keepends=True), 1):
        match = _SUM_LINE.match(line.rstrip("\n"))
        if match and match.group(2) == name:
            found.append((number, match.group(1)))
        else:
            kept.append(line)
    if len(found) != 1:
        raise DistributionError(unified.as_posix(), f"must list {name!r} exactly once, found {len(found)}")
    number, digest = found[0]
    actual = _sha256_file(raw) if raw.is_file() and not raw.is_symlink() else None
    if actual != digest:
        raise DistributionError(f"{unified.as_posix()}:{number}", f"names {name} {digest}, but {raw.as_posix()} is {actual}")
    unified.write_bytes("".join(kept).encode("utf-8"))
    read_checksums(assets)
    return digest


def _archive_command_digest(selection: Selection, archive: Path, target: str) -> str:
    """SHA-256 of the command in a (bundled, provenance-checked) `.tar.xz`."""
    import tarfile

    member = f"{selection.package}-{target}/{selection.command}"
    try:
        with tarfile.open(archive, "r:xz") as tar:
            info = tar.getmember(member)
            handle = tar.extractfile(info) if info.isreg() else None
            if handle is None:
                raise DistributionError(archive.as_posix(), f"{member} is not a regular file")
            return hashlib.sha256(handle.read()).hexdigest()
    except (tarfile.TarError, KeyError, OSError) as error:
        raise DistributionError(archive.as_posix(), f"cannot read {member}: {error}") from None


def _check_npm_payload(selection: Selection, path: Path, sums: Mapping[str, str]) -> None:
    """The hardened npm tarball names this package, version, and the four
    archives' digests (`npm_package.py`'s embedded `supportedPlatforms`)."""
    import tarfile

    where = path.as_posix()
    try:
        with tarfile.open(path, "r:gz") as tar:
            members = tar.getmembers()
            names = [member.name for member in members]
            if len(set(names)) != len(names) or any(
                    not (name.startswith("package/") or (name == "package" and member.isdir()))
                    or ".." in PurePath(name).parts or not (member.isreg() or member.isdir())
                    for name, member in zip(names, members)):
                raise DistributionError(where, "must hold only regular files under one package/ root, each once")
            handle = tar.extractfile("package/package.json")
            manifest = load_json(handle.read() if handle else b"", source=f"{where}: package/package.json")
    except (tarfile.TarError, KeyError, OSError) as error:
        raise DistributionError(where, f"is not a readable npm package: {error}") from None
    fields = _json_fields(manifest, f"{where}: package/package.json")
    for key, want in (("name", selection.channels["npm"]), ("version", selection.version)):
        if fields.string([key]) != want:
            raise fields.error([key], f"must be {want!r}")
    platforms = fields.mapping(["supportedPlatforms"])
    if set(platforms) != set(selection.targets):
        raise fields.error(["supportedPlatforms"], f"must map exactly {sorted(selection.targets)}")
    for target in selection.targets:
        archive = archive_name(selection.package, target)
        if fields.string(["supportedPlatforms", target, "artifactName"]) != archive:
            raise fields.error(["supportedPlatforms", target, "artifactName"], f"must be {archive!r}")
        if fields.string(["supportedPlatforms", target, "sha256"]) != sums.get(archive):
            raise fields.error(["supportedPlatforms", target, "sha256"], f"must be the bundled {archive} digest {sums.get(archive)}")


def _check_wheel_payload(selection: Selection, path: Path, target: str, command_digest: str) -> None:
    """A wheel carries this distribution, version, and tag, the package's
    license, and the archive's exact command bytes."""
    import base64
    import zipfile

    where = path.as_posix()
    stem = wheel_stem(selection)
    script = f"{stem}.data/scripts/{selection.command}"
    try:
        with zipfile.ZipFile(path) as wheel:
            names = wheel.namelist()
            if len(set(names)) != len(names):
                raise DistributionError(where, "lists a member more than once")
            metadata = wheel.read(f"{stem}.dist-info/METADATA").decode("utf-8")
            tags = wheel.read(f"{stem}.dist-info/WHEEL").decode("utf-8")
            record = wheel.read(f"{stem}.dist-info/RECORD").decode("utf-8")
            data = wheel.read(script)
    except (zipfile.BadZipFile, KeyError, OSError, UnicodeDecodeError) as error:
        raise DistributionError(where, f"is not a readable wheel: {error}") from None
    headers = [line.partition(": ") for line in metadata.split("\n\n", 1)[0].splitlines()]
    def header(name: str) -> list[str]:
        return [value for key, _, value in headers if key == name]
    for key, want in (("Name", selection.channels["uv"]), ("Version", selection.version),
                      ("License-Expression", selection.record.get("license"))):
        if header(key) != [want]:
            raise DistributionError(f"{where}: METADATA {key}", f"must be {want!r}, found {header(key)}")
    want_tag = f"py3-none-{WHEEL_PLATFORMS[target]}"
    found_tags = [line[len("Tag: "):] for line in tags.splitlines() if line.startswith("Tag: ")]
    if found_tags != [want_tag] or "Root-Is-Purelib: false" not in tags.splitlines():
        raise DistributionError(f"{where}: WHEEL", f"must be one non-purelib {want_tag!r} tag, found {found_tags}")
    if hashlib.sha256(data).hexdigest() != command_digest:
        raise DistributionError(f"{where}: {script}", "differs from the command in the bundled archive")
    encoded = base64.urlsafe_b64encode(hashlib.sha256(data).digest()).rstrip(b"=").decode()
    if f"{script},sha256={encoded},{len(data)}" not in record.splitlines():
        raise DistributionError(f"{where}: RECORD", f"does not record {script}'s digest and size")


def _registry_records(selection: Selection, registries: Path, assets: Path) -> dict[str, Any]:
    """Validate a registry payload directory (`registries/` in a bundle)
    against `selection` and the archives in `assets`, and return the
    `registries` record those files give."""
    channels = registry_channels(selection)
    expected = set(channels) | ({AUDITS_DIR} if "uv" in channels else set())
    try:
        found = {entry.name for entry in registries.iterdir()}
    except OSError as error:
        raise DistributionError(registries.as_posix(), f"cannot read: {error}") from None
    if found != expected:
        raise DistributionError(registries.as_posix(), f"must hold exactly {sorted(expected)}; unexpected {sorted(found - expected)}, missing {sorted(expected - found)}")
    sums = read_checksums(assets)
    record: dict[str, Any] = {}
    for channel in channels:
        files = _exact_files(registries / channel, expected_registry_files(selection, channel), f"the {channel} payload")
        entries: dict[str, Any] = {}
        for name, path in sorted(files.items()):
            entries[name] = {"size": path.stat().st_size, "sha256": _sha256_file(path)}
        if channel == "npm":
            _check_npm_payload(selection, files[npm_package_name(selection.package)], sums)
        else:
            audits = _exact_files(registries / AUDITS_DIR, {f"{target}.json" for target in selection.targets}, "one audit per target")
            for target in selection.targets:
                name = wheel_name(selection, target)
                archive = assets / archive_name(selection.package, target)
                _check_wheel_payload(selection, files[name], target, _archive_command_digest(selection, archive, target))
                audit = audits[f"{target}.json"]
                load_json(_read_file(audit), source=audit.as_posix())
                entries[name]["audit_sha256"] = _sha256_file(audit)
        record[channel] = {"name": selection.channels[channel], "files": entries}
    return record


def _check_registry_record(fields: Fields, computed: Mapping[str, Any]) -> None:
    """`bundle.json`'s `registries` names exactly the computed payloads."""
    stored = fields.mapping(["registries"])
    if not stored:
        raise fields.error(["registries"], "must not be empty in a schema-2 bundle")
    if set(stored) != set(computed):
        raise fields.error(["registries"], f"must record exactly {sorted(computed)}, found {sorted(stored)}")
    for channel, want in computed.items():
        base = ["registries", channel]
        _exact_keys(fields, base, frozenset({"name", "files"}))
        if fields.string([*base, "name"]) != want["name"]:
            raise fields.error([*base, "name"], f"must be {want['name']!r}")
        files = fields.mapping([*base, "files"])
        if not files:
            raise fields.error([*base, "files"], "must not be empty")
        if set(files) != set(want["files"]):
            raise fields.error([*base, "files"], f"must list exactly {sorted(want['files'])}, found {sorted(files)}")
        for name, entry in want["files"].items():
            _exact_keys(fields, [*base, "files", name], frozenset(entry))
            if fields.integer([*base, "files", name, "size"]) != entry["size"]:
                raise fields.error([*base, "files", name, "size"], f"records a size other than the bundled file's {entry['size']} bytes")
            for key in sorted(set(entry) - {"size"}):
                value = fields.string([*base, "files", name, key])
                if not _SHA256.match(value):
                    raise fields.error([*base, "files", name, key], "must be a lowercase SHA-256")
                if value != entry[key]:
                    raise fields.error([*base, "files", name, key], f"is {value}, but the bundled file's is {entry[key]}")


def _regular_files(directory: Path) -> dict[str, Path]:
    """Every entry of an asset directory, which may hold only regular files:
    a subdirectory or symlink is an error, never skipped."""
    try:
        entries = sorted(directory.iterdir())
    except OSError as error:
        raise DistributionError(directory.as_posix(), f"cannot read: {error}") from None
    found: dict[str, Path] = {}
    for entry in entries:
        if entry.is_symlink() or not entry.is_file():
            raise DistributionError(entry.as_posix(), "must be a regular file")
        found[entry.name] = entry
    return found


def _exact_files(directory: Path, expected: set[str], what: str) -> dict[str, Path]:
    found = _regular_files(directory)
    if set(found) != expected:
        raise DistributionError(
            directory.as_posix(),
            f"must hold exactly {what}; unexpected {sorted(set(found) - expected)}, missing {sorted(expected - set(found))}",
        )
    return found


def _check_provenance(selection: Selection, plan: Any, assets: Path, environments: Sequence[Any]) -> None:
    stored = assets / PROVENANCE_NAME
    if stored.read_bytes() != render_json(build_provenance(selection, plan, assets, environments)):
        raise DistributionError(stored.as_posix(), "differs from the record its plan, assets, and build environments render")


@dataclass(frozen=True)
class Bundle:
    """A checked bundle. `selection` is the stored build identity; publish
    eligibility comes from the fresh selection it was checked against."""

    root: Path
    run_id: int
    selection: Selection
    assets: dict[str, Path]
    # Channel -> filename -> payload path, for the registries the stored
    # selection built.
    registries: dict[str, dict[str, Path]] = field(default_factory=dict)


def write_bundle(selection: Selection, plan: Any, assets: Path, environments: Sequence[Any], run_id: int, output: Path,
                 registries: Path | None = None) -> dict[str, Any]:
    """Copy one complete, self-consistent build into `output` and return its
    `bundle.json` record. `assets` must hold exactly the release assets and
    the provenance record `provenance --write` rendered from them;
    `registries` holds the npm and uv payloads (and the wheel audits) when,
    and only when, the selection names a registry channel."""
    if not isinstance(selection, Selection):
        raise TypeError("write_bundle requires a Selection from a successful preflight")
    if isinstance(run_id, bool) or not isinstance(run_id, int) or run_id <= 0:
        raise DistributionError("--run-id", f"must be a positive integer, found {run_id!r}")
    if output.exists() and (not output.is_dir() or any(output.iterdir())):
        raise DistributionError(output.as_posix(), "must be absent or empty; a bundle is never written over another")
    channels = registry_channels(selection)
    if bool(channels) != (registries is not None):
        raise DistributionError("--registries-dir", f"is required exactly when the selection names a registry; it names {channels}")
    files = _exact_files(assets, bundle_assets(selection), f"the release assets and {PROVENANCE_NAME}")
    _check_provenance(selection, plan, assets, environments)
    record = {
        "schema_version": BUNDLE_REGISTRY_SCHEMA if channels else BUNDLE_SCHEMA,
        "package": selection.package,
        "version": selection.version,
        "tag": selection.tag,
        "commit": selection.commit,
        "run_id": run_id,
        "assets": {name: files[name].stat().st_size for name in sorted(files)},
    }
    if registries is not None:
        record["registries"] = _registry_records(selection, registries, assets)
    output.mkdir(parents=True, exist_ok=True)
    (output / "selection.json").write_bytes(render_json(selection.record))
    (output / "plan.json").write_bytes(render_json(plan))
    (output / "build-env").mkdir()
    for index, environment in enumerate(environments):
        target = _json_fields(environment, f"build environment {index}").string(["target"])
        (output / "build-env" / f"{target}.json").write_bytes(render_json(environment))
    (output / "assets").mkdir()
    for name, path in files.items():
        shutil.copyfile(path, output / "assets" / name)
    if registries is not None:
        for directory in [*channels, *([AUDITS_DIR] if "uv" in channels else [])]:
            (output / REGISTRIES_DIR / directory).mkdir(parents=True)
            for name, path in _regular_files(registries / directory).items():
                shutil.copyfile(path, output / REGISTRIES_DIR / directory / name)
    (output / BUNDLE_RECORD).write_bytes(render_json(record))
    # The written copy must itself pass the check a later run applies.
    _check_bundle_contents(output, selection)
    return record


def _check_identity(stored: Selection, fresh: Selection, selection_path: Path) -> None:
    """The fresh preflight builds what the bundle holds. Its only allowed
    difference is a registry channel the current policy revoked after the
    build (`revoked_channels`): the bundle keeps those payloads, and nothing
    publishes them. A newly enabled channel or a changed destination never
    borrows old bytes."""
    for key in BUNDLE_IDENTITY:
        if key == "channels":
            continue
        if stored.record[key] != fresh.record[key]:
            raise DistributionError(f"{selection_path.as_posix()}: {key}", f"is {stored.record[key]!r}, but the fresh selection is {fresh.record[key]!r}")
    revoked: set[str] = set()
    if any(channel in REGISTRY_CHANNELS and channel not in fresh.channels for channel in stored.channels):
        listed = _json_fields(fresh.record, "fresh selection").strings(["revoked_channels"], allow_empty=True)
        revoked = set(listed) & set(REGISTRY_CHANNELS) - set(fresh.channels)
    kept = {channel: name for channel, name in stored.channels.items() if channel not in revoked}
    if kept != fresh.channels:
        raise DistributionError(f"{selection_path.as_posix()}: channels", f"is {stored.channels!r}, but the fresh selection is {fresh.channels!r}")


def _check_bundle_contents(bundle: Path, fresh: Selection) -> Bundle:
    selection_path = bundle / "selection.json"
    try:
        entries = {entry.name for entry in bundle.iterdir()}
        stored_payload = _read_json_file(selection_path) if selection_path.is_file() else None
    except OSError as error:
        raise DistributionError(bundle.as_posix(), f"cannot read the build bundle: {error}") from None
    stored = Selection.from_json(stored_payload, source=selection_path.as_posix()) if stored_payload is not None else None
    channels = registry_channels(stored) if stored else []
    expected = BUNDLE_ENTRIES | ({REGISTRIES_DIR} if channels else set())
    if entries != expected:
        raise DistributionError(bundle.as_posix(), f"must hold exactly {sorted(expected)}; unexpected {sorted(entries - expected)}, missing {sorted(expected - entries)}")
    assert stored is not None
    record_path = bundle / BUNDLE_RECORD
    fields = _json_fields(_read_json_file(record_path), record_path.as_posix())
    schema = BUNDLE_REGISTRY_SCHEMA if channels else BUNDLE_SCHEMA
    if fields.integer(["schema_version"]) != schema:
        raise fields.error(["schema_version"], f"must be {schema} for a build {'with registries ' + str(channels) if channels else 'without a registry'}")
    allowed = frozenset({"schema_version", "package", "version", "tag", "commit", "run_id", "assets", *(["registries"] if channels else [])})
    _exact_keys(fields, [], allowed)
    run_id = fields.integer(["run_id"])
    if run_id <= 0:
        raise fields.error(["run_id"], "must be a positive workflow run id")
    for key in ("package", "version", "tag", "commit"):
        if fields.string([key]) != stored.record[key]:
            raise fields.error([key], f"is {fields.string([key])!r}, but selection.json names {stored.record[key]!r}")
    _check_identity(stored, fresh, selection_path)
    plan = _read_json_file(bundle / "plan.json")
    validate_plan(stored, plan)
    env_files = _exact_files(bundle / "build-env", {f"{target}.json" for target in stored.targets}, "one build environment per target")
    environments = []
    for target in stored.targets:
        path = env_files[f"{target}.json"]
        environment = _read_json_file(path)
        if _json_fields(environment, path.as_posix()).string(["target"]) != target:
            raise DistributionError(f"{path.as_posix()}: target", f"must be {target!r}")
        environments.append(environment)
    assets = _exact_files(bundle / "assets", bundle_assets(stored), f"the release assets and {PROVENANCE_NAME}")
    sizes = fields.mapping(["assets"])
    if set(sizes) != set(assets):
        raise fields.error(["assets"], f"must list exactly {sorted(assets)}; unexpected {sorted(set(sizes) - set(assets))}, missing {sorted(set(assets) - set(sizes))}")
    for name in sorted(assets):
        size = fields.integer(["assets", name])
        if size != assets[name].stat().st_size:
            raise fields.error(["assets", name], f"records {size} bytes, but the bundled file has {assets[name].stat().st_size}")
    _check_provenance(stored, plan, bundle / "assets", environments)
    payloads: dict[str, dict[str, Path]] = {}
    if channels:
        _check_registry_record(fields, _registry_records(stored, bundle / REGISTRIES_DIR, bundle / "assets"))
        payloads = {channel: _regular_files(bundle / REGISTRIES_DIR / channel) for channel in channels}
    return Bundle(bundle, run_id, stored, assets, payloads)


def check_bundle(bundle: Path, fresh: Selection, *, current_run_id: int | None = None, run: Any = None, jobs: Any = None,
                 run_source: str = "run", jobs_source: str = "jobs") -> Bundle:
    """Validate a build bundle against a fresh preflight before it is reused
    or uploaded. A bundle from another run (or when the current run is not
    named) is accepted only with that run's API documents proving the
    distribution workflow's `Package` job succeeded."""
    if not isinstance(fresh, Selection):
        raise TypeError("check_bundle requires a Selection from a fresh preflight")
    found = _check_bundle_contents(bundle, fresh)
    if current_run_id is None or found.run_id != current_run_id:
        if run is None or jobs is None:
            raise DistributionError(
                f"{(bundle / BUNDLE_RECORD).as_posix()}: run_id",
                f"names run {found.run_id}, not this run; a reused bundle needs that run's API documents (--run and --jobs)",
            )
        check_bundle_run(run, jobs, found.run_id, run_source=run_source, jobs_source=jobs_source)
    return found


def check_bundle_run(run: Any, jobs: Any, run_id: int, *, run_source: str = "run", jobs_source: str = "jobs") -> None:
    """`GET /repos/{repo}/actions/runs/{id}` and its `/jobs` show the
    canonical distribution workflow's run whose `Package` job succeeded. The
    run's overall conclusion is not read: the upload is what may have failed."""
    fields = _json_fields(run, run_source)
    if fields.integer(["id"]) != run_id:
        raise fields.error(["id"], f"is {fields.integer(['id'])}, but the bundle names run {run_id}")
    repository = fields.string(["repository", "full_name"])
    if repository != CANONICAL_REPOSITORY:
        raise fields.error(["repository", "full_name"], f"is {repository!r}, not {CANONICAL_REPOSITORY}")
    path = fields.string(["path"])
    if path != DISTRIBUTION_WORKFLOW and not path.startswith(f"{DISTRIBUTION_WORKFLOW}@"):
        raise fields.error(["path"], f"is {path!r}; only {DISTRIBUTION_WORKFLOW} produces a reusable bundle")
    job_fields = _json_fields(jobs, jobs_source)
    records = job_fields.records(["jobs"], allow_empty=False)
    matches = [index for index in range(len(records)) if job_fields.string(["jobs", index, "name"]) == PACKAGE_JOB]
    if len(matches) != 1:
        raise job_fields.error(["jobs"], f"must hold exactly one {PACKAGE_JOB!r} job (the latest attempt), found {len(matches)}")
    conclusion_path = ["jobs", matches[0], "conclusion"]
    if _get(jobs, conclusion_path) is None:
        raise job_fields.error(conclusion_path, f"is null: the {PACKAGE_JOB} job has not completed")
    conclusion = job_fields.string(conclusion_path)
    if conclusion != "success":
        raise job_fields.error(conclusion_path, f"is {conclusion!r}; only a successful {PACKAGE_JOB} job's bundle is reused")


# ---------------------------------------------------------------------------
# Rollout ledger: the first `bh` chain gates every other package
# ---------------------------------------------------------------------------

# `bh` proves the whole chain first. Until the ledger holds a verified entry
# for it that records every channel as `pass`, tied to a successful
# distribution run, preflight refuses every other package even when
# `docs/deployment.yaml` approves it. Entries are evidence carried in by a
# reviewed repository change, never approvals.
ROLLOUT_LEDGER = ".github/distribution/rollout.json"
FIRST_PACKAGE = "biscuit-hash-cli"
ROLLOUT_CHANNELS = ("archive", "shell-installer", "brew", "binstall")
ROLLOUT_TOP_LEVEL = frozenset({"first_package", "verified", "pending"})
ROLLOUT_ENTRY_FIELDS = frozenset({"package", "version", "tag", "commit", "run_id", "run_url", "release_url", "targets", "channels"})
ROLLOUT_PENDING_FIELDS = frozenset({"name", "package", "reason"})
# Optional: absent on entries written before the registries existed and on
# entries of a run that published to no registry.
ROLLOUT_OPTIONAL_FIELDS = frozenset({"registries"})
ROLLOUT_REGISTRY_FIELDS = frozenset({"name", "publication", "targets"})
# What a verified entry may record per channel. `pass` is only ever an
# installation the run itself performed: the archive smoke and the shell
# installer on every target, `brew install` from the tap on every target, and
# cargo-binstall on every target. `unchanged` is a formula this run did not
# install (a prerelease, or an older retry under a newer formula); `disabled`
# is a channel the package does not ship. Both are valid records of a release,
# but only an entry with every channel `pass` is the first complete chain.
ROLLOUT_CHANNEL_RESULTS: Mapping[str, frozenset[str]] = {
    "archive": frozenset({"pass"}),
    "shell-installer": frozenset({"pass"}),
    "brew": frozenset({"pass", "unchanged", "disabled"}),
    "binstall": frozenset({"pass", "disabled"}),
}


@dataclass(frozen=True)
class RolloutEntry:
    package: str
    version: semver.Version
    tag: str
    commit: str
    run_id: int
    channels: tuple[tuple[str, str], ...]  # (channel, result), in ROLLOUT_CHANNELS order
    # (registry channel, destination name) this run published completely and
    # installed on every target; never part of `incomplete`.
    registries: tuple[tuple[str, str], ...] = ()

    @property
    def incomplete(self) -> list[str]:
        """The channels this entry did not prove by installation."""
        return [f"{channel} {result!r}" for channel, result in self.channels if result != "pass"]

    def registry(self, channel: str) -> str | None:
        return dict(self.registries).get(channel)


@dataclass(frozen=True)
class RolloutLedger:
    source: str
    first_package: str
    verified: tuple[RolloutEntry, ...]
    pending: tuple[tuple[str, str], ...]  # (name, package)


def _exact_keys(fields: Fields, path: list[Any], allowed: frozenset[str], optional: frozenset[str] = frozenset()) -> dict[str, Any]:
    """`allowed` keys are required; `optional` ones may be absent (an explicit
    null is still an error for the caller's reader)."""
    value = fields.mapping(path)
    for key in value:
        if key not in allowed and key not in optional:
            raise fields.error([*path, key], f"unknown field; expected one of {sorted(allowed | optional)}")
    for key in sorted(allowed):
        fields.present([*path, key])
    return value


def _rollout_entry(fields: Fields, path: list[Any]) -> RolloutEntry:
    _exact_keys(fields, path, ROLLOUT_ENTRY_FIELDS, ROLLOUT_OPTIONAL_FIELDS)
    package = fields.string([*path, "package"])
    if package not in ROSTER:
        raise fields.error([*path, "package"], f"{package!r} does not ship a binary")
    version = fields.version([*path, "version"])
    tag = fields.string([*path, "tag"])
    if tag != f"{package}-v{version}":
        raise fields.error([*path, "tag"], f"must be {package}-v{version}, found {tag!r}")
    commit = fields.sha([*path, "commit"])
    run_id = fields.integer([*path, "run_id"])
    if run_id <= 0:
        raise fields.error([*path, "run_id"], f"must be a positive run id, found {run_id}")
    for key, expected in (("run_url", f"{CANONICAL_URL}/actions/runs/{run_id}"),
                          ("release_url", f"{CANONICAL_URL}/releases/tag/{tag}")):
        if fields.string([*path, key]) != expected:
            raise fields.error([*path, key], f"must be {expected}")
    _exact_keys(fields, [*path, "targets"], frozenset(package_targets(package)))
    for target in package_targets(package):
        if fields.string([*path, "targets", target]) != "pass":
            raise fields.error([*path, "targets", target], "must be 'pass'; a verified entry records only a target whose install passed")
    _exact_keys(fields, [*path, "channels"], frozenset(ROLLOUT_CHANNELS))
    channels = []
    for channel in ROLLOUT_CHANNELS:
        result = fields.string([*path, "channels", channel])
        if result not in ROLLOUT_CHANNEL_RESULTS[channel]:
            raise fields.error([*path, "channels", channel], f"must be one of {sorted(ROLLOUT_CHANNEL_RESULTS[channel])}, found {result!r}")
        channels.append((channel, result))
    return RolloutEntry(package, version, tag, commit, run_id, tuple(channels), _rollout_registries(fields, [*path, "registries"], package))


def _rollout_registries(fields: Fields, path: list[Any], package: str) -> tuple[tuple[str, str], ...]:
    """An entry's optional `registries`: for each registry the run published
    to, its canonical destination, a complete publication, and a passing
    install on every target. Absent is a legacy entry; null or empty is not."""
    if fields.lookup(path) is _ABSENT:
        return ()
    value = fields.mapping(path)
    if not value:
        raise fields.error(path, "must not be empty; omit the field for a run that published to no registry")
    recorded = []
    for channel in value:
        if channel not in REGISTRY_CHANNELS:
            raise fields.error([*path, channel], f"is not a registry channel; expected one of {list(REGISTRY_CHANNELS)}")
    for channel in REGISTRY_CHANNELS:
        if channel not in value:
            continue
        base = [*path, channel]
        _exact_keys(fields, base, ROLLOUT_REGISTRY_FIELDS)
        name = fields.string([*base, "name"])
        try:
            canonical = resolve_channel_name(channel, name)
        except ValueError as error:
            raise fields.error([*base, "name"], str(error)) from None
        if canonical != name:
            raise fields.error([*base, "name"], f"must be the canonical name {canonical!r}, found {name!r}")
        if fields.string([*base, "publication"]) != "complete":
            raise fields.error([*base, "publication"], "must be 'complete'; a verified entry records only a complete publication")
        _exact_keys(fields, [*base, "targets"], frozenset(package_targets(package)))
        for target in package_targets(package):
            if fields.string([*base, "targets", target]) != "pass":
                raise fields.error([*base, "targets", target], "must be 'pass'; a verified entry records only a target whose install passed")
        recorded.append((channel, name))
    return tuple(recorded)


def parse_rollout(data: bytes, *, source: str) -> RolloutLedger:
    """Validate the rollout ledger. Both lists may be empty (nothing verified,
    nothing pending); every other shape is a located error."""
    fields = _json_fields(load_json(data, source=source), source)
    _exact_keys(fields, [], ROLLOUT_TOP_LEVEL)
    first = fields.string(["first_package"])
    if first != FIRST_PACKAGE:
        raise fields.error(["first_package"], f"must be {FIRST_PACKAGE!r}; the first chain is not configurable")
    verified: list[RolloutEntry] = []
    for index in range(len(fields.records(["verified"], allow_empty=True))):
        entry = _rollout_entry(fields, ["verified", index])
        if any(seen.tag == entry.tag for seen in verified):
            raise fields.error(["verified", index, "tag"], f"{entry.tag} is already recorded")
        verified.append(entry)
    pending: list[tuple[str, str]] = []
    for index in range(len(fields.records(["pending"], allow_empty=True))):
        base = ["pending", index]
        _exact_keys(fields, base, ROLLOUT_PENDING_FIELDS)
        name = fields.string([*base, "name"])
        if not _CHANNEL_NAME.match(name):
            raise fields.error([*base, "name"], f"must match {_CHANNEL_NAME.pattern}")
        package = fields.string([*base, "package"])
        if package not in ROSTER:
            raise fields.error([*base, "package"], f"{package!r} does not ship a binary")
        fields.string([*base, "reason"])
        if (name, package) in pending:
            raise fields.error([*base, "name"], f"{name!r} is already pending for {package}")
        pending.append((name, package))
    return RolloutLedger(source, first, tuple(verified), tuple(pending))


def load_rollout(path: Path, *, source: str | None = None) -> RolloutLedger:
    return parse_rollout(_read_file(path), source=source or path.as_posix())


def check_rollout(package: str, ledger: RolloutLedger) -> RolloutEntry | None:
    """The newest verified first-package entry whose every channel is `pass`
    (the first complete chain), which permits distributing `package`; None for
    the first package itself and for an `ASSETS_ONLY` package, which need
    none. An entry with a `disabled` or `unchanged` channel is a valid record
    but never permits widening."""
    if package == ledger.first_package or package in ASSETS_ONLY:
        return None
    return _first_chain(f"{package} cannot be distributed", ledger)


def _first_chain(refused: str, ledger: RolloutLedger) -> RolloutEntry:
    entries = [entry for entry in ledger.verified if entry.package == ledger.first_package]
    if not entries:
        raise DistributionError(
            ledger.source,
            f"{refused} before the first {ledger.first_package} release is verified: "
            f"the ledger has no verified {ledger.first_package} entry (see docs/distribution.md)",
        )
    complete = [entry for entry in entries if not entry.incomplete]
    if not complete:
        found = "; ".join(f"verified[{ledger.verified.index(entry)}] {entry.tag} records {', '.join(entry.incomplete)}"
                          for entry in entries)
        raise DistributionError(
            ledger.source,
            f"{refused} before the first {ledger.first_package} release proves the complete chain: "
            f"no verified {ledger.first_package} entry records every channel as 'pass' ({found}) (see docs/distribution.md)",
        )
    return max(complete, key=lambda entry: entry.version)


# Within one registry channel, the packages whose verified pass in that
# channel must precede everyone else's: bh first, then bf.
REGISTRY_CHAIN = (FIRST_PACKAGE, "biscuit-file-cli")


def rollout_supporters(package: str, ledger: RolloutLedger, channels: Iterable[str] = ()) -> tuple[RolloutEntry, ...]:
    """Every verified entry that permits distributing `package` to the
    requested `channels`: the first complete chain as `check_rollout` finds
    it, and for each requested registry channel the first complete chain
    again (required even for the first package itself) plus the newest entry
    recording that channel for each package `REGISTRY_CHAIN` puts before
    `package`. A prior pass counts under whatever destination its entry
    recorded. Non-registry channels need nothing beyond the base chain."""
    found: list[RolloutEntry] = []

    def add(entry: RolloutEntry | None) -> None:
        if entry is not None and entry not in found:
            found.append(entry)

    requested = set(channels)
    add(check_rollout(package, ledger))
    for channel in [channel for channel in REGISTRY_CHANNELS if channel in requested]:
        add(_first_chain(f"{package} cannot publish to {channel}", ledger))
        before = REGISTRY_CHAIN[:REGISTRY_CHAIN.index(package)] if package in REGISTRY_CHAIN else REGISTRY_CHAIN
        for prior in before:
            passes = [entry for entry in ledger.verified if entry.package == prior and entry.registry(channel) is not None]
            if not passes:
                raise DistributionError(
                    ledger.source,
                    f"{package} cannot publish to {channel} before a verified {prior} entry records a {channel} pass: "
                    f"no verified {prior} entry has registries.{channel} (see docs/distribution.md)",
                )
            add(max(passes, key=lambda entry: entry.version))
    return tuple(found)


def check_policy_rollout(policy: Policy, ledger: RolloutLedger) -> None:
    """Every package the policy approves is permitted by the ledger, for the
    first chain and for each registry channel it enables. Local only: the
    supporting runs are confirmed by `gate_rollout`."""
    for package, entry in sorted(policy.entries.items()):
        if entry.approved:
            try:
                check_rollout(package, ledger)
            except DistributionError as error:
                raise DistributionError(policy.document.where(["packages", package, "approved"]), error.message) from None
            for channel in REGISTRY_CHANNELS:
                if channel in entry.channels:
                    try:
                        rollout_supporters(package, ledger, (channel,))
                    except DistributionError as error:
                        raise DistributionError(policy.document.where(["packages", package, channel]), error.message) from None


def check_rollout_run(run: Any, entry: RolloutEntry, *, source: str) -> None:
    """`GET /repos/{repo}/actions/runs/{id}` shows the ledger entry's run: the
    canonical distribution workflow, completed successfully."""
    fields = _json_fields(run, source)
    if fields.integer(["id"]) != entry.run_id:
        raise fields.error(["id"], f"is {fields.integer(['id'])}, but the ledger names run {entry.run_id}")
    repository = fields.string(["repository", "full_name"])
    if repository != CANONICAL_REPOSITORY:
        raise fields.error(["repository", "full_name"], f"is {repository!r}, not {CANONICAL_REPOSITORY}")
    path = fields.string(["path"])
    if path != DISTRIBUTION_WORKFLOW and not path.startswith(f"{DISTRIBUTION_WORKFLOW}@"):
        raise fields.error(["path"], f"is {path!r}; only a {DISTRIBUTION_WORKFLOW} run verifies a rollout")
    if fields.present(["status"]) != "completed" or _get(run, ["conclusion"]) is None:
        raise fields.error(["conclusion"], "is not set: the run has not completed")
    conclusion = fields.string(["conclusion"])
    if conclusion != "success":
        raise fields.error(["conclusion"], f"is {conclusion!r}; only a successful run verifies a rollout")


def gate_rollout(result: Preflight, ledger: RolloutLedger, forge: Forge, channels: Iterable[str] = ()) -> None:
    """Refuse a selected release the ledger does not permit for `channels`
    (`rollout_supporters`), or whose supporting runs GitHub does not confirm
    succeeded. Preflight passes no channels: a registry's missing evidence
    blocks only that registry's publisher, never the GitHub assets or another
    registry."""
    if result.status != SELECTED or result.record is None:
        return
    for entry in rollout_supporters(result.record["package"], ledger, channels):
        run = forge.workflow_run(entry.run_id)
        if run is None:
            raise DistributionError(ledger.source, f"verified {entry.tag} names run {entry.run_id}, which does not exist")
        check_rollout_run(run, entry, source=f"run {entry.run_id}")


# ---------------------------------------------------------------------------
# Registry receipts: what `registry_publish.py` and
# `verify_registry_install.py` record per run, read back strictly by the
# rollout candidate
# ---------------------------------------------------------------------------

RECEIPT_SCHEMA = 1
PUBLICATION_KIND = "registry_publication"
INSTALL_KIND = "registry_install"
PUBLICATION_FIELDS = frozenset({"kind", "schema_version", "channel", "status", "package", "version", "tag", "commit", "name",
                                "run_id", "route", "dist_tag", "files", "reason"})
PUBLICATION_FILE_FIELDS = frozenset({"size", "sha256", "outcome", "remote_sha256"})
PUBLICATION_STATUSES = ("complete", "partial", "pending", "conflict", "failed")
PUBLICATION_OUTCOMES = ("uploaded", "reused", "missing", "conflict")
PUBLICATION_ROUTES = ("trusted", "first-publish")
INSTALL_FIELDS = frozenset({"kind", "schema_version", "channel", "mode", "environment", "package", "version", "tag", "commit",
                            "name", "target", "run_id", "result", "command_sha256", "reason", "transcript"})
INSTALL_MODES = ("public", "fixture")
INSTALL_ENVIRONMENTS = ("native", "wsl2")
INSTALL_RESULTS = ("pass", "fail")
TRANSCRIPT_FIELDS = frozenset({"argv", "exit", "stdout", "stderr"})


@dataclass(frozen=True)
class ReceiptIdentity:
    """The release and destination a receipt is about."""

    channel: str
    package: str
    version: str
    tag: str
    commit: str
    name: str


@dataclass(frozen=True)
class PublishedFile:
    size: int
    sha256: str
    outcome: str
    remote_sha256: str | None


@dataclass(frozen=True)
class PublicationReceipt:
    source: str
    identity: ReceiptIdentity
    status: str
    run_id: int
    route: str | None
    dist_tag: str | None
    files: dict[str, PublishedFile]
    reason: str | None


@dataclass(frozen=True)
class InstallReceipt:
    source: str
    identity: ReceiptIdentity
    mode: str
    environment: str
    target: str
    run_id: int | None  # None only for a run outside GitHub Actions
    result: str
    command_sha256: str | None
    reason: str | None
    transcript: tuple[dict[str, Any], ...]


def _receipt_keys(fields: Fields, path: list[Any], allowed: frozenset[str]) -> None:
    """Exactly `allowed`, every one present; unlike `_exact_keys`, a null
    value is left to the field's own reader, since receipts have nullable
    fields."""
    value = fields.mapping(path)
    for key in value:
        if key not in allowed:
            raise fields.error([*path, key], f"unknown field; expected one of {sorted(allowed)}")
    for key in sorted(allowed):
        if key not in value:
            raise fields.error([*path, key], "is required")


def _choice(fields: Fields, path: list[Any], allowed: Sequence[str]) -> str:
    value = fields.string(path)
    if value not in allowed:
        raise fields.error(path, f"must be one of {list(allowed)}, found {value!r}")
    return value


def _nullable(fields: Fields, path: list[Any]) -> bool:
    """Whether a required field is explicitly null (absent is an error)."""
    value = fields.lookup(path)
    if value is _ABSENT:
        raise fields.error(path, "is required")
    return value is None


def _nullable_sha256(fields: Fields, path: list[Any]) -> str | None:
    return None if _nullable(fields, path) else _digest(fields, path)


def _text(fields: Fields, path: list[Any]) -> str:
    """A string that may be empty (captured output)."""
    value = fields.present(path)
    if not isinstance(value, str):
        raise fields.error(path, f"must be a string, found {_type_name(value)}")
    return value


def _receipt_identity(fields: Fields, kind: str) -> ReceiptIdentity:
    found = fields.string(["kind"])
    if found != kind:
        raise fields.error(["kind"], f"must be {kind!r}, found {found!r}")
    if fields.integer(["schema_version"]) != RECEIPT_SCHEMA:
        raise fields.error(["schema_version"], f"must be {RECEIPT_SCHEMA}")
    channel = _choice(fields, ["channel"], REGISTRY_CHANNELS)
    package = fields.string(["package"])
    if package not in ROSTER:
        raise fields.error(["package"], f"{package!r} does not ship a binary")
    version = fields.string(["version"])
    fields.version(["version"])
    tag = fields.string(["tag"])
    if tag != f"{package}-v{version}":
        raise fields.error(["tag"], f"must be {package}-v{version}, found {tag!r}")
    commit = fields.sha(["commit"])
    name = fields.string(["name"])
    try:
        canonical = resolve_channel_name(channel, name)
    except ValueError as error:
        raise fields.error(["name"], str(error)) from None
    if canonical != name:
        raise fields.error(["name"], f"must be the canonical name {canonical!r}, found {name!r}")
    return ReceiptIdentity(channel, package, version, tag, commit, name)


def _receipt_reason(fields: Fields, succeeded: bool, state: str) -> str | None:
    """`reason` is null exactly when the receipt records success."""
    if _nullable(fields, ["reason"]):
        if not succeeded:
            raise fields.error(["reason"], f"must explain a {state!r} receipt, found null")
        return None
    reason = fields.string(["reason"])
    if succeeded:
        raise fields.error(["reason"], f"must be null for a {state!r} receipt, found {reason!r}")
    return reason


def parse_publication_receipt(payload: Any, *, source: str) -> PublicationReceipt:
    """One registry's publication record for one run. Every key is required.
    `status` is `complete` exactly when every file was `uploaded` or
    `reused` (whose registry bytes were read back equal), `conflict` exactly
    when some file conflicts, and otherwise `partial` (some file in place),
    `pending`, or `failed`; a `missing` file has no registry digest."""
    fields = _json_fields(payload, source)
    _receipt_keys(fields, [], PUBLICATION_FIELDS)
    identity = _receipt_identity(fields, PUBLICATION_KIND)
    status = _choice(fields, ["status"], PUBLICATION_STATUSES)
    run_id = fields.integer(["run_id"])
    if run_id <= 0:
        raise fields.error(["run_id"], f"must be a positive workflow run id, found {run_id}")
    route = None if _nullable(fields, ["route"]) else _choice(fields, ["route"], PUBLICATION_ROUTES)
    dist_tag = None if _nullable(fields, ["dist_tag"]) else fields.string(["dist_tag"])
    if dist_tag is not None:
        allowed = ("latest", f"release-{identity.version}") if identity.channel == "npm" else ()
        if dist_tag not in allowed:
            raise fields.error(["dist_tag"], f"must be null{' or one of ' + str(list(allowed)) if allowed else ' for ' + identity.channel}, found {dist_tag!r}")
    names = fields.mapping(["files"])
    if not names:
        raise fields.error(["files"], "must not be empty")
    files: dict[str, PublishedFile] = {}
    for name in names:
        base = ["files", name]
        if name in (".", "..") or not name.strip() or any(character in name for character in "/\\\0"):
            raise fields.error(base, "must be a single file name")
        _receipt_keys(fields, base, PUBLICATION_FILE_FIELDS)
        size = fields.integer([*base, "size"])
        if size < 0:
            raise fields.error([*base, "size"], f"must not be negative, found {size}")
        digest = _digest(fields, [*base, "sha256"])
        outcome = _choice(fields, [*base, "outcome"], PUBLICATION_OUTCOMES)
        remote = _nullable_sha256(fields, [*base, "remote_sha256"])
        if outcome in ("uploaded", "reused") and remote != digest:
            raise fields.error([*base, "remote_sha256"], f"must be the file's sha256 {digest} for an {outcome!r} file, found {remote!r}")
        if outcome == "missing" and remote is not None:
            raise fields.error([*base, "remote_sha256"], "must be null for a 'missing' file")
        if outcome == "conflict" and remote == digest:
            raise fields.error([*base, "remote_sha256"], "equals the file's sha256, which is not a conflict")
        files[name] = PublishedFile(size, digest, outcome, remote)
    outcomes = {entry.outcome for entry in files.values()}
    placed = outcomes & {"uploaded", "reused"}
    if "conflict" in outcomes:
        expected: tuple[str, ...] = ("conflict",)
    elif outcomes <= {"uploaded", "reused"}:
        expected = ("complete",)
    else:
        expected = ("partial", "pending", "failed") if placed else ("pending", "failed")
    if status not in expected:
        raise fields.error(["status"], f"is {status!r}, but file outcomes {sorted(outcomes)} make it one of {list(expected)}")
    reason = _receipt_reason(fields, status == "complete", status)
    return PublicationReceipt(source, identity, status, run_id, route, dist_tag, files, reason)


def parse_install_receipt(payload: Any, *, source: str) -> InstallReceipt:
    """One registry install on one target. Every key is required; a `pass`
    names the installed command's digest and its transcript, and only a
    failure may have an empty transcript."""
    fields = _json_fields(payload, source)
    _receipt_keys(fields, [], INSTALL_FIELDS)
    identity = _receipt_identity(fields, INSTALL_KIND)
    mode = _choice(fields, ["mode"], INSTALL_MODES)
    environment = _choice(fields, ["environment"], INSTALL_ENVIRONMENTS)
    target = _choice(fields, ["target"], package_targets(identity.package))
    run_id = None
    if not _nullable(fields, ["run_id"]):
        run_id = fields.integer(["run_id"])
        if run_id <= 0:
            raise fields.error(["run_id"], f"must be a positive workflow run id or null, found {run_id}")
    result = _choice(fields, ["result"], INSTALL_RESULTS)
    command = _nullable_sha256(fields, ["command_sha256"])
    if result == "pass" and command is None:
        raise fields.error(["command_sha256"], "must name the installed command's digest for a 'pass'")
    reason = _receipt_reason(fields, result == "pass", result)
    steps = fields.records(["transcript"], allow_empty=result == "fail")
    for index in range(len(steps)):
        base = ["transcript", index]
        _exact_keys(fields, base, TRANSCRIPT_FIELDS)
        argv = fields.present([*base, "argv"])
        if not isinstance(argv, list):
            raise fields.error([*base, "argv"], f"must be a list, found {_type_name(argv)}")
        if not argv:
            raise fields.error([*base, "argv"], "must not be empty")
        fields.string([*base, "argv", 0])
        for position in range(1, len(argv)):
            _text(fields, [*base, "argv", position])
        fields.integer([*base, "exit"])
        _text(fields, [*base, "stdout"])
        _text(fields, [*base, "stderr"])
    return InstallReceipt(source, identity, mode, environment, target, run_id, result, command, reason, tuple(steps))


def load_receipts(directory: Path) -> list[PublicationReceipt | InstallReceipt]:
    """Every `*.json` under `directory`, at any depth (one downloaded
    artifact per subdirectory), parsed by its `kind`."""
    if not directory.is_dir():
        raise DistributionError(directory.as_posix(), "is not a directory")
    try:
        paths = sorted(directory.rglob("*.json"))
    except OSError as error:
        raise DistributionError(directory.as_posix(), f"cannot read: {error}") from None
    parsers = {PUBLICATION_KIND: parse_publication_receipt, INSTALL_KIND: parse_install_receipt}
    receipts: list[PublicationReceipt | InstallReceipt] = []
    for path in paths:
        source = path.as_posix()
        if path.is_symlink() or not path.is_file():
            raise DistributionError(source, "must be a regular file")
        payload = _read_json_file(path)
        kind = _json_fields(payload, source).string(["kind"])
        if kind not in parsers:
            raise DistributionError(f"{source}: kind", f"must be one of {sorted(parsers)}, found {kind!r}")
        receipts.append(parsers[kind](payload, source=source))
    return receipts


def registry_payloads(bundle: Path, selection: Selection) -> dict[str, dict[str, tuple[int, str]]]:
    """Channel -> filename -> (size, sha256) of the registry payloads a
    bundle holds for `selection`'s registry channels, computed from the
    files themselves (exactly the expected file set per channel)."""
    payloads: dict[str, dict[str, tuple[int, str]]] = {}
    for channel in registry_channels(selection):
        files = _exact_files(bundle / REGISTRIES_DIR / channel, expected_registry_files(selection, channel), f"the {channel} payload")
        payloads[channel] = {name: (path.stat().st_size, _sha256_file(path)) for name, path in sorted(files.items())}
    return payloads


# Each workflow job's `needs.<job>.result`, as the candidate job passes it.
JOB_RESULTS = frozenset({"success", "failure", "cancelled", "skipped"})
# `needs.homebrew-tap.outputs.formula_current`: whether the tap's formula names
# this version after the tap job ran. Empty when the tap job did not run.
FORMULA_CURRENT = {"true": True, "false": False, "": None}


def rollout_candidate(selection: Selection, *, run_id: int, install: str, binstall: str, tap: str,
                      brew_install: str, formula_current: bool | None,
                      npm_publish: str = "skipped", npm_install: str = "skipped",
                      uv_publish: str = "skipped", uv_install: str = "skipped",
                      receipts: Sequence[PublicationReceipt | InstallReceipt] = (),
                      registry_files: Mapping[str, Mapping[str, tuple[int, str]]] | None = None) -> dict[str, Any]:
    """The ledger entry a successful publishing run proposes. The workflow
    keeps it as an artifact; a reviewed change copies it into the ledger.

    A channel is `pass` only when the job that installs through it succeeded on
    every target; a publication job (the tap commit) never proves installation.
    Any combination of job results the workflow cannot produce is refused.

    A selected registry channel is recorded only when its publish and install
    jobs both succeeded, this run's one publication receipt for it is
    `complete` over exactly `registry_files[channel]` (the bundle's payload
    sizes and digests), and every target has exactly one public, native,
    passing install receipt from this run. Receipts of another mode,
    environment, or unselected channel are not counted."""
    if not selection.publishable:
        raise DistributionError("selection", "a verification run proves no rollout")
    registry_jobs = {"npm": (("npm-publish", npm_publish), ("npm-install", npm_install)),
                     "uv": (("pypi-publish", uv_publish), ("pypi-install", uv_install))}
    for name, result in (("install", install), ("binstall", binstall), ("tap", tap), ("brew-install", brew_install),
                         ("npm-publish", npm_publish), ("npm-install", npm_install), ("uv-publish", uv_publish),
                         ("uv-install", uv_install)):
        if result not in JOB_RESULTS:
            raise DistributionError(f"--{name}", f"must be one of {sorted(JOB_RESULTS)}, found {result!r}")
    if install != "success":
        raise DistributionError("install", f"is {install!r}; a rollout needs every target's install to pass")

    def expect(name: str, result: str, expected: str, why: str) -> None:
        if result != expected:
            raise DistributionError(name, f"is {result!r}; {why} must be {expected!r}")

    def skipped(why: str) -> None:
        expect("homebrew-tap", tap, "skipped", why)
        expect("brew-install", brew_install, "skipped", why)
        if formula_current is not None:
            raise DistributionError("formula-current", f"is {formula_current!r}, but the tap job did not run")

    if "brew" not in selection.channels:
        skipped("a disabled channel's job")
        brew = "disabled"
    elif not selection.formula_update:
        skipped("a release that does not update the formula (a prerelease)")
        brew = "unchanged"
    else:
        expect("homebrew-tap", tap, "success", "an enabled channel's job")
        if formula_current is None:
            raise DistributionError("formula-current", "is not set, but the tap job succeeded and must report it")
        if formula_current:
            expect("brew-install", brew_install, "success", "the Homebrew installation of a formula the tap holds at this version")
            brew = "pass"
        else:
            expect("brew-install", brew_install, "skipped", "the Homebrew installation under a newer formula")
            brew = "unchanged"

    if "binstall" in selection.channels:
        expect("binstall", binstall, "success", "an enabled channel's job")
        binstall_result = "pass"
    else:
        expect("binstall", binstall, "skipped", "a disabled channel's job")
        binstall_result = "disabled"

    registries: dict[str, Any] = {}
    for channel, jobs in registry_jobs.items():
        if channel not in selection.channels:
            for name, result in jobs:
                expect(name, result, "skipped", "a disabled channel's job")
            continue
        for name, result in jobs:
            expect(name, result, "success", "an enabled registry channel's job")
        if registry_files is None or channel not in registry_files:
            raise DistributionError("--bundle", f"is required: the {channel} payload digests come from the run's bundle")
        _check_registry_receipts(selection, channel, run_id, receipts, registry_files[channel])
        registries[channel] = {"name": selection.channels[channel], "publication": "complete",
                               "targets": {target: "pass" for target in selection.targets}}
    entry: dict[str, Any] = {
        "package": selection.package,
        "version": selection.version,
        "tag": selection.tag,
        "commit": selection.commit,
        "run_id": run_id,
        "run_url": f"{CANONICAL_URL}/actions/runs/{run_id}",
        "release_url": f"{CANONICAL_URL}/releases/tag/{selection.tag}",
        "targets": {target: "pass" for target in selection.targets},
        "channels": {
            "archive": "pass",
            "shell-installer": "pass",
            "brew": brew,
            "binstall": binstall_result,
        },
    }
    # Omitted, not empty, without a registry: such a candidate is unchanged
    # from the entries written before registries existed.
    if registries:
        entry["registries"] = registries
    # The candidate must be exactly what the ledger accepts.
    _rollout_entry(_json_fields({"verified": [entry]}, "candidate"), ["verified", 0])
    return entry


def _check_registry_receipts(selection: Selection, channel: str, run_id: int,
                             receipts: Sequence[PublicationReceipt | InstallReceipt],
                             files: Mapping[str, tuple[int, str]]) -> None:
    want = ReceiptIdentity(channel, selection.package, selection.version, selection.tag, selection.commit, selection.channels[channel])

    def same(receipt: PublicationReceipt | InstallReceipt) -> None:
        if receipt.identity != want:
            raise DistributionError(receipt.source, f"records {receipt.identity}, but this run's {channel} release is {want}")
        if receipt.run_id != run_id:
            raise DistributionError(f"{receipt.source}: run_id", f"is {receipt.run_id}, not this run's {run_id}")

    published = [receipt for receipt in receipts if isinstance(receipt, PublicationReceipt) and receipt.identity.channel == channel]
    if len(published) != 1:
        raise DistributionError(f"{channel} publication", f"needs exactly one receipt from this run, found {[r.source for r in published]}")
    receipt = published[0]
    same(receipt)
    if receipt.status != "complete":
        raise DistributionError(f"{receipt.source}: status", f"is {receipt.status!r}; only a complete publication is a rollout")
    if set(receipt.files) != set(files):
        raise DistributionError(f"{receipt.source}: files", f"must be exactly the bundle's {sorted(files)}, found {sorted(receipt.files)}")
    for name, (size, digest) in sorted(files.items()):
        if (receipt.files[name].size, receipt.files[name].sha256) != (size, digest):
            raise DistributionError(f"{receipt.source}: files.{name}", f"records {receipt.files[name].size} bytes {receipt.files[name].sha256}, "
                                                                        f"but the bundle's file is {size} bytes {digest}")
    installed: dict[str, InstallReceipt] = {}
    for install in receipts:
        if not isinstance(install, InstallReceipt) or install.identity.channel != channel:
            continue
        # A fixture install proves the bundle, and a WSL2 install is kept
        # beside the native matrix; neither is a native registry install.
        if (install.mode, install.environment) != ("public", "native"):
            continue
        same(install)
        if install.result != "pass":
            raise DistributionError(f"{install.source}: result", f"is {install.result!r}; every target's install must pass")
        if install.target in installed:
            raise DistributionError(f"{install.source}: target", f"{install.target} is already proved by {installed[install.target].source}")
        installed[install.target] = install
    missing = [target for target in selection.targets if target not in installed]
    if missing:
        raise DistributionError(f"{channel} install", f"has no public native passing receipt from this run for {missing}")


# ---------------------------------------------------------------------------
# Immutable publication: attach missing assets to an existing Release
# ---------------------------------------------------------------------------


class AssetConflict(DistributionError):
    """A Release asset has the expected name but different bytes. Nothing is
    replaced or deleted; the version cannot be published from this build."""

    def __init__(self, where: str, message: str, conflicts: Sequence[str]) -> None:
        super().__init__(where, message)
        self.conflicts = list(conflicts)


class AssetExists(Exception):
    """An upload found its name already taken (HTTP 422 `already_exists`):
    a concurrent writer attached it first."""

    def __init__(self, name: str) -> None:
        super().__init__(name)
        self.name = name


class PublishForge(Forge, abc.ABC):
    """Release state plus the only write publication makes: attaching an
    asset. There is deliberately no method that edits or deletes."""

    @abc.abstractmethod
    def release(self, tag: str) -> ReleaseState | None: ...

    @abc.abstractmethod
    def tag_commit(self, tag: str) -> str | None: ...

    @abc.abstractmethod
    def proposal(self, commit: str) -> ProposalProof | PendingSetup | None: ...

    @abc.abstractmethod
    def r2_publication(self, tag: str) -> R2Authorization | PendingSetup | None: ...

    @abc.abstractmethod
    def list_assets(self, release_id: int) -> list[RemoteAsset]: ...

    @abc.abstractmethod
    def read_asset(self, asset: RemoteAsset) -> Iterator[bytes]: ...

    @abc.abstractmethod
    def upload_asset(self, release_id: int, name: str, path: Path) -> RemoteAsset:
        """Attach a new asset; raises `AssetExists` when the name is taken."""


_ASSET_PAGE = 100
_ASSET_PAGES = 10


class GitHubPublishForge(GitHubForge, PublishForge):
    """`GitHubForge` plus asset listing, public download, and upload."""

    def __init__(self, *, repository: str, token: str | None, bot_login: str | None, repo: Path,
                 client: EvidenceClientRunner | None = None) -> None:
        super().__init__(repository=repository, token=token, bot_login=bot_login, repo=repo, client=client)
        self.uploads = os.environ.get("GITHUB_UPLOAD_URL", "https://uploads.github.com").rstrip("/")

    def list_assets(self, release_id: int) -> list[RemoteAsset]:
        base = f"/repos/{self.repository}/releases/{release_id}/assets"
        listing: list[Any] = []
        for page in range(1, _ASSET_PAGES + 1):
            path = f"{base}?per_page={_ASSET_PAGE}&page={page}"
            status, body = self._get(path)
            if status != 200 or not isinstance(body, list):
                raise DistributionError(f"GET {path}", f"unexpected HTTP {status} or non-list body")
            listing += body
            if len(body) < _ASSET_PAGE:
                return remote_assets(listing, source=f"GET {base}")
        raise DistributionError(f"GET {base}", f"lists more than {_ASSET_PAGE * _ASSET_PAGES} assets")

    def read_asset(self, asset: RemoteAsset) -> Iterator[bytes]:
        # A published Release's download URL is public; the token is not sent
        # to the storage host it redirects to.
        return download(asset)

    def upload_asset(self, release_id: int, name: str, path: Path) -> RemoteAsset:
        url = f"{self.uploads}/repos/{self.repository}/releases/{release_id}/assets?name={urllib.parse.quote(name, safe='')}"
        status, body = self._upload(url, path)
        if status == 201:
            return remote_assets([body], source=f"POST {name}")[0]
        if status == 422 and _already_exists(body):
            raise AssetExists(name)
        raise DistributionError(f"POST {name}", f"unexpected HTTP {status}")

    def _upload(self, url: str, path: Path) -> tuple[int, Any]:
        if not self.token:
            raise DistributionError("GITHUB_TOKEN", "is required to upload release assets")
        with path.open("rb") as handle:
            request = urllib.request.Request(url, data=handle, method="POST")
            request.add_header("Accept", "application/vnd.github+json")
            request.add_header("X-GitHub-Api-Version", "2022-11-28")
            request.add_header("Authorization", f"Bearer {self.token}")
            request.add_header("Content-Type", "application/octet-stream")
            request.add_header("Content-Length", str(path.stat().st_size))
            try:
                with urllib.request.urlopen(request, timeout=300) as response:
                    return response.status, load_json(response.read(), source=f"POST {url}")
            except urllib.error.HTTPError as error:
                body = error.read()
                try:
                    return error.code, load_json(body, source=f"POST {url}")
                except DistributionError:
                    # The status alone is reported; an unreadable body never
                    # counts as `already_exists`.
                    return error.code, None
            except (urllib.error.URLError, TimeoutError, OSError) as error:
                raise DistributionError(f"POST {url}", f"upload failed: {error}") from None


def _already_exists(body: Any) -> bool:
    errors = body.get("errors") if isinstance(body, dict) else None
    return isinstance(errors, list) and any(isinstance(item, dict) and item.get("code") == "already_exists" for item in errors)


@dataclass(frozen=True)
class PublishResult:
    tag: str
    release_id: int
    reused: list[str]
    uploaded: list[str]
    unrelated: list[str]

    def as_json(self) -> dict[str, Any]:
        return {"status": "published", "tag": self.tag, "release_id": self.release_id,
                "reused": self.reused, "uploaded": self.uploaded, "unrelated": self.unrelated}


def upload_order(selection: Selection) -> list[str]:
    """Archives and their sidecars, the unified checksums, the installer, the
    formula, then the provenance record: its presence marks a complete set."""
    names = bundle_assets(selection)
    order = sorted(name for name in names if name.endswith((".tar.xz", ".tar.xz.sha256", ".zip", ".zip.sha256")))
    order += ["sha256.sum", f"{selection.package}-installer.sh"]
    if "brew" in selection.channels:
        order.append(f"{selection.channels['brew']}.rb")
    order.append(PROVENANCE_NAME)
    if sorted(order) != sorted(names):
        raise DistributionError("upload order", f"does not cover the bundle exactly: {sorted(set(order) ^ names)}")
    return order


def publish_release_assets(selection: Selection, assets: Mapping[str, Path], forge: PublishForge, read_policy: Callable[[], Policy], *,
                           fresh_rebuild: bool, certificate: bytes | None = None,
                           certificate_source: str = "bootstrap certificate") -> PublishResult:
    """Attach the bundle's missing assets to the selected, already published
    Release. `read_policy` returns canonical main's current policy; approval
    and every selected channel are rechecked against a fresh read first and
    again immediately before each upload, so a revocation stops the next
    write. The Release, the tag, and the publication proof are rechecked
    once (`check_release_identity`); a bootstrap proof's artifact digests
    must be the bundle's bytes. The complete expected set is then compared
    byte for byte, and any conflict uploads nothing. Existing identical
    assets are reused, unrelated ones are left alone, and nothing is ever
    edited or deleted."""
    if not isinstance(selection, Selection):
        raise TypeError("publish_release_assets requires a Selection from a successful preflight")
    _, release_id, _ = _release_claim(selection)
    expected = bundle_assets(selection)
    if set(assets) != expected:
        raise DistributionError("assets", f"must be exactly the bundle's; unexpected {sorted(set(assets) - expected)}, missing {sorted(expected - set(assets))}")
    order = upload_order(selection)
    tag = selection.tag

    _recheck_policy(selection, read_policy())
    _, proof = check_release_identity(selection, forge, certificate=certificate, certificate_source=certificate_source)
    if isinstance(proof, ClientBootstrap):
        for name, digest in proof.artifacts:
            if name not in assets or hashlib.sha256(_read_file(assets[name])).hexdigest() != digest:
                raise DistributionError(f"asset {name}", f"is not the bootstrap certificate's artifact {digest}; nothing was uploaded")

    existing = forge.list_assets(release_id)
    present = sorted(expected & {asset.name for asset in existing})
    if fresh_rebuild and present:
        raise DistributionError(
            f"release {tag}",
            f"already has {present}; a partial release needs its original build bundle: rerun with the bundle run id",
        )
    plan = reconcile_assets(assets, existing, forge.read_asset)
    if plan.conflicts:
        raise AssetConflict(f"release {tag}", f"has different bytes under {plan.conflicts}; nothing was uploaded, and a changed build needs a new version", plan.conflicts)
    reused = list(plan.reuse)
    uploaded: list[str] = []
    missing = set(plan.upload)
    for name in order:
        if name not in missing:
            continue
        _recheck_policy(selection, read_policy())
        try:
            forge.upload_asset(release_id, name, assets[name])
            uploaded.append(name)
        except AssetExists:
            raced = [asset for asset in forge.list_assets(release_id) if asset.name == name]
            if not raced:
                raise DistributionError(f"asset {name}", "the upload reported it already exists, but the Release does not list it") from None
            if reconcile_assets({name: assets[name]}, raced, forge.read_asset).conflicts:
                raise AssetConflict(f"release {tag}", f"a concurrent writer attached {name!r} with different bytes", [name]) from None
            reused.append(name)

    final = reconcile_assets(assets, forge.list_assets(release_id), forge.read_asset)
    if final.reuse != sorted(expected):
        raise DistributionError(
            f"release {tag}",
            f"after upload not every asset is byte-identical: missing {final.upload}, conflicting {final.conflicts}",
        )
    return PublishResult(tag, release_id, sorted(reused), uploaded, final.unrelated)


def _release_claim(selection: Selection) -> tuple[str, int, dict[str, Any]]:
    """The mode, Release id, and proof a publishable selection claims."""
    fields = _json_fields(selection.record, "selection")
    mode = fields.string(["mode"])
    if mode not in ("release", "recovery") or fields.boolean(["publishable"]) is not True:
        raise DistributionError("selection.mode", f"is {mode!r}; only a publishable release or recovery selection uploads assets")
    return mode, fields.integer(["release", "id"]), fields.mapping(["publication_proof"])


def check_release_identity(selection: Selection, forge: Forge, *, certificate: bytes | None = None,
                           certificate_source: str = "bootstrap certificate") -> tuple[ReleaseState, PublicationProof]:
    """The Release is still the published one preflight selected, the tag
    still names the selected commit, and the publication proof, gathered
    afresh exactly as preflight gathered it, is the one preflight recorded.
    The guard every external write runs before it writes."""
    mode, release_id, proved = _release_claim(selection)
    tag = selection.tag
    state = forge.release(tag)
    if state is None:
        raise DistributionError(f"release {tag}", "no GitHub Release exists for this tag")
    if state.release_id != release_id:
        raise DistributionError(f"release {tag}", f"is Release {state.release_id}, but preflight selected Release {release_id}")
    if state.tag != tag:
        raise DistributionError(f"release {tag}", f"the Release names tag {state.tag!r}")
    if state.draft:
        raise DistributionError(f"release {tag}", "is a draft; assets are attached only to a published Release")
    commit = forge.tag_commit(tag)
    if commit is None:
        raise DistributionError(f"tag {tag}", "does not exist")
    if commit != selection.commit:
        raise DistributionError(f"tag {tag}", f"names {commit}, but preflight selected {selection.commit}; a published tag is never moved")
    proof = gather_proof(mode, tag, commit, state, forge, certificate=certificate, certificate_source=certificate_source)
    if isinstance(proof, PendingSetup):
        raise proof
    check_publication_proof(proof, mode, tag, commit, state)
    if proof.as_json() != proved:
        raise DistributionError(f"tag {tag}", f"is now proved by {proof.as_json()}, but preflight proved {proved}; nothing was written")
    return state, proof


def _recheck_policy(selection: Selection, current: Policy, channels: Iterable[str] | None = None) -> None:
    """`current` still approves the package and resolves each of `channels`
    (default: every selected channel) to the name preflight selected."""
    where = f"{current.source}: packages.{selection.package}"
    entry = current.entries.get(selection.package)
    if entry is None or not entry.approved:
        raise DistributionError(f"{where}.approved", "approval was revoked after preflight; nothing more is written")
    names = sorted(selection.channels.items()) if channels is None else [(channel, selection.channels.get(channel)) for channel in sorted(channels)]
    for channel, name in names:
        now = entry.channels.get(channel)
        if now != name:
            raise DistributionError(f"{where}.{channel}", f"resolved to {name!r} at preflight but is now {now!r}; nothing more is written")


# ---------------------------------------------------------------------------
# Fresh authorization: canonical main's policy and ledger, read at write time
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class MainPolicy:
    commit: str              # canonical main's revision that was read
    policy: Policy           # docs/deployment.yaml at that revision, against its own Cargo workspace
    ledger: RolloutLedger    # ROLLOUT_LEDGER at that revision


def read_main_policy(root: Path, *, remote: str = CANONICAL_URL, metadata: Path | None = None,
                     run: Callable[..., subprocess.CompletedProcess[str]] = subprocess.run) -> MainPolicy:
    """Fetch `remote`'s `refs/heads/main` into the Git checkout `root`, check
    it out detached, and load the policy and ledger from that revision. The
    job's initial checkout and the preflight snapshot can both be older than
    main; a write is authorized by main as it is now. `metadata` replaces
    `cargo metadata` (tests)."""
    env = {**os.environ, "GIT_TERMINAL_PROMPT": "0"}
    outputs = []
    for args in (["fetch", "--quiet", "--no-tags", "--depth=1", remote, "refs/heads/main"],
                 ["checkout", "--quiet", "--detach", "FETCH_HEAD"],
                 ["rev-parse", "HEAD"]):
        try:
            result = run(["git", "-C", str(root), *args], capture_output=True, text=True, timeout=300, check=False, env=env,
                         stdin=subprocess.DEVNULL)
        except (OSError, subprocess.SubprocessError) as error:
            raise DistributionError(f"git {args[0]} ({root})", str(error)) from None
        if result.returncode != 0:
            raise DistributionError(f"git {args[0]} ({root})", result.stderr.strip() or f"exit {result.returncode}")
        outputs.append(result.stdout.strip())
    commit = outputs[-1]
    if not _SHA.match(commit):
        raise DistributionError(f"git rev-parse HEAD ({root})", f"is not a commit SHA: {commit!r}")
    workspace = _workspace(root, metadata)
    policy_path = root / "docs/deployment.yaml"
    ledger_path = root / ROLLOUT_LEDGER
    return MainPolicy(commit,
                      load_policy(policy_path, workspace, source=f"main@{commit} {policy_path.as_posix()}"),
                      load_rollout(ledger_path, source=f"main@{commit} {ledger_path.as_posix()}"))


def authorize_write(selection: Selection, forge: Forge, read_main: Callable[[], MainPolicy], *,
                    channels: Sequence[str], certificate: bytes | None = None,
                    certificate_source: str = "bootstrap certificate") -> ReleaseState:
    """Authorize one external write to `channels` now: each is selected, main
    read afresh still approves the package with the same destinations, and
    the Release, tag, and proof are preflight's (`check_release_identity`).
    A registry channel also needs a stable version, a Release not flagged
    prerelease either at preflight or now, and the
    registry rollout gate against main's ledger, every supporting run
    confirmed by `forge`. Raises; returns the Release state."""
    if not isinstance(selection, Selection):
        raise TypeError("authorize_write requires a Selection from a successful preflight")
    channels = tuple(channels)
    if not channels:
        raise DistributionError("channels", "name at least one channel the write publishes to")
    for channel in channels:
        if channel not in selection.channels:
            raise DistributionError(f"selection: channels.{channel}", "is not selected; nothing is written to it")
    main = read_main()
    _recheck_policy(selection, main.policy, channels)
    registries = [channel for channel in channels if channel in REGISTRY_CHANNELS]
    if registries:
        require_registry_stable(registries, selection.version, _json_fields(selection.record, "selection").boolean(["prerelease"]),
                                version_where="selection: version", release_where="selection: prerelease")
    state, _ = check_release_identity(selection, forge, certificate=certificate, certificate_source=certificate_source)
    if registries:
        # The saved flag is preflight's; a maintainer can mark the Release a
        # prerelease after that, and the Release as it is now decides.
        require_registry_stable(registries, selection.version, state.prerelease,
                                version_where="selection: version", release_where=f"release {selection.tag}: prerelease")
        gate_rollout(Preflight(SELECTED, "authorize", selection.tag, selection.record), main.ledger, forge, registries)
    return state


def registry_authorizer(selection: Selection, channel: str, *, current_root: Path, env: Mapping[str, str],
                        evidence_client: str | None) -> Callable[[], None]:
    """The production authorization a registry publisher calls before
    planning and immediately before every write: `authorize_write` for
    `channel` against canonical main fetched into `current_root`, through the
    GitHub API and the evidence client named by `env` and `evidence_client`."""
    if channel not in REGISTRY_CHANNELS:
        raise DistributionError("channel", f"must be one of {list(REGISTRY_CHANNELS)}, found {channel!r}")
    repository = env.get("GITHUB_REPOSITORY", "").strip()
    if repository != CANONICAL_REPOSITORY:
        raise DistributionError("GITHUB_REPOSITORY", f"is {repository!r}; only {CANONICAL_REPOSITORY} publishes to a registry")
    client = EvidenceClientRunner(Runner(), evidence_client, repo=current_root, env=dict(env)) if evidence_client else None
    forge = GitHubForge(repository=repository, token=env.get("GITHUB_TOKEN") or None,
                        bot_login=env.get("RELEASE_APP_BOT_LOGIN") or None, repo=current_root, client=client)

    def authorize() -> None:
        authorize_write(selection, forge, lambda: read_main_policy(current_root), channels=(channel,))

    return authorize


# ---------------------------------------------------------------------------
# Command line
# ---------------------------------------------------------------------------


def _read_file(path: Path) -> bytes:
    """An input file's bytes; an unreadable input is invalid (exit 2), not a
    crash whose exit status 1 would read as a refused upload."""
    try:
        return path.read_bytes()
    except OSError as error:
        raise DistributionError(path.as_posix(), f"cannot read: {error}") from None


def _read_json_file(path: Path) -> Any:
    return load_json(_read_file(path), source=path.as_posix())


def _workspace(root: Path, metadata: Path | None) -> Workspace:
    if metadata is None:
        return cargo_workspace(root)
    def read(path: str) -> str | None:
        file = root / path
        return file.read_text(encoding="utf-8") if file.is_file() else None
    manifest = root / "Cargo.toml"
    excluded = excluded_package_names(_read_file(manifest), read, source=manifest.as_posix())
    return load_workspace(_read_file(metadata), source=metadata.as_posix(), excluded=excluded)


def _checkout_commit(root: Path) -> str:
    result = subprocess.run(["git", "rev-parse", "HEAD"], cwd=root, capture_output=True, text=True, timeout=60, check=False)
    if result.returncode != 0:
        raise DistributionError(f"git rev-parse HEAD ({root})", result.stderr.strip())
    return result.stdout.strip()


def _evidence_client(args: argparse.Namespace, env: Mapping[str, str], repo: Path) -> EvidenceClientRunner | None:
    """The pinned client that reads R2 publication results, or None (the R2
    proof is then pending setup)."""
    if not args.evidence_client:
        return None
    return EvidenceClientRunner(Runner(), args.evidence_client, repo=repo, env=dict(env))


def _command_preflight(args: argparse.Namespace, env: Mapping[str, str]) -> tuple[int, Any]:
    tagged_ws = _workspace(args.tagged_root, args.tagged_metadata)
    current_ws = _workspace(args.current_root, args.current_metadata)
    tagged_policy_path = args.tagged_policy or args.tagged_root / "docs/deployment.yaml"
    current_policy_path = args.current_policy or args.current_root / "docs/deployment.yaml"
    policies = Policies(
        current=load_policy(current_policy_path, current_ws, source=f"current {current_policy_path.as_posix()}"),
        tagged=load_policy(tagged_policy_path, tagged_ws, source=f"tagged {tagged_policy_path.as_posix()}"),
    )
    if args.snapshot_dir:
        args.snapshot_dir.mkdir(parents=True, exist_ok=True)
        (args.snapshot_dir / "current-deployment.yaml").write_bytes(policies.current.raw)
        (args.snapshot_dir / "tagged-deployment.yaml").write_bytes(policies.tagged.raw)
    payload = _read_json_file(args.event_path)
    repository = env.get("GITHUB_REPOSITORY", "").strip()
    if not repository:
        raise DistributionError("GITHUB_REPOSITORY", "is required; it names the repository the run belongs to")
    if args.forge_fixture:
        forge: Forge = FixtureForge(_read_json_file(args.forge_fixture), source=args.forge_fixture.as_posix())
        checkout = args.checkout_commit
    else:
        forge = GitHubForge(repository=repository, token=env.get("GITHUB_TOKEN"), bot_login=env.get("RELEASE_APP_BOT_LOGIN") or None,
                            repo=args.tagged_root, client=_evidence_client(args, env, args.tagged_root))
        checkout = args.checkout_commit or _checkout_commit(args.tagged_root)
    certificate = _read_file(args.bootstrap_certificate) if args.bootstrap_certificate else None
    facts = gather_facts(args.event_name, payload, source=args.event_path.as_posix(), repository=repository,
                         forge=forge, checkout_commit=checkout, tagged=tagged_ws, certificate=certificate,
                         certificate_source=args.bootstrap_certificate.as_posix() if args.bootstrap_certificate else "bootstrap certificate")
    result = facts if isinstance(facts, Preflight) else select_release(facts, policies, tagged_ws)
    if result.status == SELECTED:
        rollout = args.rollout or args.current_root / ROLLOUT_LEDGER
        gate_rollout(result, load_rollout(rollout, source=f"current {rollout.as_posix()}"), forge)
    return (3 if result.status == PENDING_SETUP else 0), result.as_json()


def _command_config(args: argparse.Namespace, env: Mapping[str, str]) -> tuple[int, Any]:
    selection = Selection.from_json(_read_json_file(args.selection), source=args.selection.as_posix())
    config = render_dist_config(selection)
    return 0, {"manifest_path": config.manifest_path, "overlay": config.overlay}


def _command_stage(args: argparse.Namespace, env: Mapping[str, str]) -> tuple[int, Any]:
    selection = Selection.from_json(_read_json_file(args.selection), source=args.selection.as_posix())
    staged = stage_distribution(selection, source=args.source, dest=args.dest, notices=args.notices)
    if args.record_dir:
        args.record_dir.mkdir(parents=True, exist_ok=True)
        (args.record_dir / "overlay.diff").write_text(staged.overlay_diff, encoding="utf-8")
        (args.record_dir / "dist-config.toml").write_text(render_dist_config(selection).overlay, encoding="utf-8")
    return 0, staged.as_json()


def _command_provenance(args: argparse.Namespace, env: Mapping[str, str]) -> tuple[int, Any]:
    selection = Selection.from_json(_read_json_file(args.selection), source=args.selection.as_posix())
    record = build_provenance(selection, _read_json_file(args.plan), args.assets_dir,
                              [_read_json_file(path) for path in args.build_env])
    if args.write:
        (args.assets_dir / PROVENANCE_NAME).write_bytes(render_json(record))
    return 0, record


def _command_validate_plan(args: argparse.Namespace, env: Mapping[str, str]) -> tuple[int, Any]:
    selection = Selection.from_json(_read_json_file(args.selection), source=args.selection.as_posix())
    validate_plan(selection, _read_json_file(args.plan))
    return 0, {"status": "valid", "tag": selection.tag}


def _command_reconcile(args: argparse.Namespace, env: Mapping[str, str]) -> tuple[int, Any]:
    expected = _regular_files(args.expected_dir)
    existing = remote_assets(_read_json_file(args.existing), source=args.existing.as_posix())
    if args.existing_dir:
        def read_remote(asset: RemoteAsset) -> Iterator[bytes]:
            yield _read_file(args.existing_dir / asset.name)
    else:
        token = env.get("GITHUB_TOKEN")
        read_remote = lambda asset: download(asset, token=token)  # noqa: E731
    plan = reconcile_assets(expected, existing, read_remote)
    return (1 if plan.conflicts else 0), plan.as_json()


def _command_tap_update(args: argparse.Namespace, env: Mapping[str, str]) -> tuple[int, Any]:
    candidate = FormulaVersion(args.candidate_version, _read_file(args.candidate_formula))
    installed = None
    if args.installed_version is not None or args.installed_formula is not None:
        if args.installed_version is None or args.installed_formula is None:
            raise DistributionError("tap-update", "--installed-version and --installed-formula go together")
        installed = FormulaVersion(args.installed_version, _read_file(args.installed_formula))
    decision = select_tap_update(candidate, installed)
    return 0, {"action": decision.action, "reason": decision.reason}


def _run_id(text: str, where: str) -> int:
    if not re.fullmatch(r"[1-9][0-9]*", text):
        raise DistributionError(where, f"must be a positive workflow run id, found {text!r}")
    return int(text)


def _command_verify_select(args: argparse.Namespace, env: Mapping[str, str]) -> tuple[int, Any]:
    workspace = _workspace(args.root, args.metadata)
    channels: dict[str, str] = {}
    if args.brew is not None:
        channels["brew"] = args.brew
    if args.binstall:
        channels["binstall"] = args.package
    for channel in REGISTRY_CHANNELS:
        if getattr(args, channel):
            channels[channel] = getattr(args, channel)
    checkout = args.checkout_commit or _checkout_commit(args.root)
    return 0, select_verification(args.package, workspace, checkout, channels).as_json()


def _command_bootstrap_select(args: argparse.Namespace, env: Mapping[str, str]) -> tuple[int, Any]:
    workspace = _workspace(args.root, args.metadata)
    policy_path = args.policy or args.root / "docs/deployment.yaml"
    current = load_policy(policy_path, workspace, source=policy_path.as_posix())
    checkout = args.checkout_commit or _checkout_commit(args.root)
    return 0, select_bootstrap(current, workspace, checkout).as_json()


def _command_bootstrap_run(args: argparse.Namespace, env: Mapping[str, str]) -> tuple[int, Any]:
    if not _SHA.match(args.commit):
        raise DistributionError("--commit", f"must be a full 40-digit commit SHA, found {args.commit!r}")
    run_id, completed = bootstrap_run(_read_json_file(args.runs), args.commit, source=args.runs.as_posix())
    return 0, {"run_id": run_id, "completed": completed}


def _command_bootstrap_certificate(args: argparse.Namespace, env: Mapping[str, str]) -> tuple[int, Any]:
    selection = Selection.from_json(_read_json_file(args.selection), source=args.selection.as_posix())
    certificate = bootstrap_certificate(
        selection, plan=_read_file(args.plan), plan_source=args.plan.as_posix(),
        accepted=_read_json_file(args.accepted), accepted_source=args.accepted.as_posix(), note_refs=args.note_ref,
        bundle=args.bundle, run_id=_run_id(args.run_id, "--run-id"), run_attempt=_run_id(args.run_attempt, "--run-attempt"),
        release_app=env.get("RELEASE_APP_BOT_LOGIN", ""),
        ci_run=_read_json_file(args.ci_run) if args.ci_run else None,
        ci_run_source=args.ci_run.as_posix() if args.ci_run else "ci run")
    return 0, certificate


def _command_rollout_candidate(args: argparse.Namespace, env: Mapping[str, str]) -> tuple[int, Any]:
    selection = Selection.from_json(_read_json_file(args.selection), source=args.selection.as_posix())
    if args.formula_current not in FORMULA_CURRENT:
        raise DistributionError("--formula-current", f"must be one of {sorted(FORMULA_CURRENT)}, found {args.formula_current!r}")
    registries = registry_channels(selection)
    if registries and args.bundle is None:
        raise DistributionError("--bundle", f"is required: the selection publishes to {registries}")
    files = registry_payloads(args.bundle, selection) if registries else None
    receipts = load_receipts(args.receipts) if args.receipts is not None else []
    entry = rollout_candidate(selection, run_id=_run_id(args.run_id, "--run-id"), install=args.install,
                              binstall=args.binstall, tap=args.tap, brew_install=args.brew_install,
                              formula_current=FORMULA_CURRENT[args.formula_current],
                              npm_publish=args.npm_publish, npm_install=args.npm_install,
                              uv_publish=args.uv_publish, uv_install=args.uv_install,
                              receipts=receipts, registry_files=files)
    return 0, entry


def _command_build_matrix(args: argparse.Namespace, env: Mapping[str, str]) -> tuple[int, Any]:
    selection = Selection.from_json(_read_json_file(args.selection), source=args.selection.as_posix())
    matrix = build_matrix(selection, _read_json_file(args.images), source=args.images.as_posix())
    if args.linux_only:
        if selection.record["mode"] != "verify":
            raise DistributionError("--linux-only", f"applies to a verification build only, not mode {selection.record['mode']!r}")
        matrix = [entry for entry in matrix if entry["os"] == "linux"]
    return 0, {"build_matrix": matrix}


def _command_bundle(args: argparse.Namespace, env: Mapping[str, str]) -> tuple[int, Any]:
    selection = Selection.from_json(_read_json_file(args.selection), source=args.selection.as_posix())
    run_id = _run_id(args.run_id, "--run-id")
    record = write_bundle(selection, _read_json_file(args.plan), args.assets_dir,
                          [_read_json_file(path) for path in args.build_env], run_id, args.output_dir,
                          registries=args.registries_dir)
    return 0, {"status": "bundled", "output_dir": args.output_dir.as_posix(), **record}


def _command_check_bundle(args: argparse.Namespace, env: Mapping[str, str]) -> tuple[int, Any]:
    selection = Selection.from_json(_read_json_file(args.selection), source=args.selection.as_posix())
    current = None if args.current_run_id is None else _run_id(args.current_run_id, "--current-run-id")
    run = None if args.run is None else _read_json_file(args.run)
    jobs = None if args.jobs is None else _read_json_file(args.jobs)
    found = check_bundle(args.bundle, selection, current_run_id=current, run=run, jobs=jobs,
                         run_source=args.run.as_posix() if args.run else "run", jobs_source=args.jobs.as_posix() if args.jobs else "jobs")
    return 0, {"status": "valid", "tag": selection.tag, "run_id": found.run_id, "reused": found.run_id != current,
               "assets": sorted(found.assets),
               "registries": {channel: sorted(files) for channel, files in sorted(found.registries.items())}}


def _command_detach_npm_sum(args: argparse.Namespace, env: Mapping[str, str]) -> tuple[int, Any]:
    selection = Selection.from_json(_read_json_file(args.selection), source=args.selection.as_posix())
    digest = detach_npm_checksum(selection, args.assets_dir, args.raw)
    return 0, {"status": "detached", "name": npm_raw_name(selection.package), "sha256": digest}


def _command_publish(args: argparse.Namespace, env: Mapping[str, str]) -> tuple[int, Any]:
    # Refusals that need no file, workspace, or network come first. There is
    # no forge fixture: a run that gets past them talks to GitHub.
    selection = Selection.from_json(_read_json_file(args.selection), source=args.selection.as_posix())
    if selection.mode not in ("release", "recovery") or selection.publishable is not True:
        raise DistributionError(f"{args.selection.as_posix()}: mode", f"is {selection.mode!r}; verification builds are never published")
    repository = env.get("GITHUB_REPOSITORY", "").strip()
    if repository != CANONICAL_REPOSITORY:
        raise DistributionError("GITHUB_REPOSITORY", f"is {repository!r}; only {CANONICAL_REPOSITORY} publishes release assets")
    token = env.get("GITHUB_TOKEN", "").strip()
    if not token:
        raise DistributionError("GITHUB_TOKEN", "is required to upload release assets")
    bundle = _check_bundle_contents(args.bundle, selection)

    def read_policy() -> Policy:
        return read_main_policy(args.current_root, metadata=args.current_metadata).policy

    # Read once before any forge exists, so an invalid main refuses first.
    read_policy()
    forge = GitHubPublishForge(repository=repository, token=token, bot_login=env.get("RELEASE_APP_BOT_LOGIN") or None,
                               repo=args.current_root, client=_evidence_client(args, env, args.current_root))
    certificate = _read_file(args.bootstrap_certificate) if args.bootstrap_certificate else None
    return 0, publish_release_assets(selection, bundle.assets, forge, read_policy, fresh_rebuild=args.fresh_rebuild,
                                     certificate=certificate,
                                     certificate_source=args.bootstrap_certificate.as_posix() if args.bootstrap_certificate else "bootstrap certificate").as_json()


def _parse_args(argv: Sequence[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    commands = parser.add_subparsers(dest="command", required=True)

    preflight = commands.add_parser("preflight", help="select the approved package a release event distributes")
    preflight.add_argument("--event-name", required=True)
    preflight.add_argument("--event-path", type=Path, required=True)
    preflight.add_argument("--tagged-root", type=Path, required=True, help="checkout of the tag")
    preflight.add_argument("--current-root", type=Path, required=True, help="checkout of the default branch")
    preflight.add_argument("--tagged-metadata", type=Path, help="cargo metadata JSON instead of running cargo")
    preflight.add_argument("--current-metadata", type=Path)
    preflight.add_argument("--tagged-policy", type=Path)
    preflight.add_argument("--current-policy", type=Path)
    preflight.add_argument("--forge-fixture", type=Path, help="forge state from JSON instead of GitHub")
    preflight.add_argument("--checkout-commit")
    preflight.add_argument("--snapshot-dir", type=Path, help="write byte-identical policy snapshots here")
    preflight.add_argument("--rollout", type=Path, help=f"the rollout ledger (default: --current-root's {ROLLOUT_LEDGER})")
    preflight.add_argument("--evidence-client", help="the pinned evidence client, which proves an authorized release")
    preflight.add_argument("--bootstrap-certificate", type=Path,
                           help=f"the {BOOTSTRAP_CERTIFICATE_ARTIFACT} artifact; proves {BOOTSTRAP_TAG} only")

    config = commands.add_parser("config", help="render the dist opt-in for a selected release")
    config.add_argument("--selection", type=Path, required=True)

    stage = commands.add_parser("stage", help="copy the tagged checkout and apply the generated opt-in")
    stage.add_argument("--selection", type=Path, required=True)
    stage.add_argument("--source", type=Path, required=True, help="the clean tagged checkout")
    stage.add_argument("--dest", type=Path, required=True, help="an absent or empty staging directory")
    stage.add_argument("--notices", type=Path, required=True, help="third-party notices from scripts/distribution/licenses.sh")
    stage.add_argument("--record-dir", type=Path, help="write overlay.diff and dist-config.toml here")

    provenance = commands.add_parser("provenance", help="record what was built, from dist's outputs")
    provenance.add_argument("--selection", type=Path, required=True)
    provenance.add_argument("--plan", type=Path, required=True)
    provenance.add_argument("--assets-dir", type=Path, required=True, help="every collected release asset")
    provenance.add_argument("--build-env", type=Path, action="append", required=True, help="one per target, from build.sh")
    provenance.add_argument("--write", action="store_true", help=f"also write {PROVENANCE_NAME} into --assets-dir")

    plan = commands.add_parser("validate-plan", help="check a dist JSON plan against a selected release")
    plan.add_argument("--selection", type=Path, required=True)
    plan.add_argument("--plan", type=Path, required=True)

    reconcile = commands.add_parser("reconcile-assets", help="compare built assets with a Release's assets")
    reconcile.add_argument("--expected-dir", type=Path, required=True)
    reconcile.add_argument("--existing", type=Path, required=True, help="the Release's assets JSON from the API")
    reconcile.add_argument("--existing-dir", type=Path, help="local copies of the existing assets instead of downloading")

    tap = commands.add_parser("tap-update", help="decide whether the Homebrew formula changes")
    tap.add_argument("--candidate-version", required=True)
    tap.add_argument("--candidate-formula", type=Path, required=True)
    tap.add_argument("--installed-version")
    tap.add_argument("--installed-formula", type=Path)

    verify = commands.add_parser("verify-select", help="select the current checkout for a nonpublishing verification build")
    verify.add_argument("--package", required=True)
    verify.add_argument("--root", type=Path, required=True, help="the checkout to verify")
    verify.add_argument("--metadata", type=Path, help="cargo metadata JSON instead of running cargo")
    verify.add_argument("--checkout-commit", help="instead of the checkout's HEAD")
    verify.add_argument("--brew", help="fixture approval of the brew channel under this formula name")
    verify.add_argument("--binstall", action="store_true", help="fixture approval of the binstall channel")
    verify.add_argument("--npm", default="", metavar="NAME", help="fixture approval of the npm channel under this package name; empty is off")
    verify.add_argument("--uv", default="", metavar="NAME", help="fixture approval of the uv (PyPI) channel under this project name; empty is off")

    boot = commands.add_parser("bootstrap-select", help=f"select the pre-tag build of {BOOTSTRAP_TAG} at the checkout")
    boot.add_argument("--root", type=Path, required=True, help="the main checkout the tag will name")
    boot.add_argument("--metadata", type=Path, help="cargo metadata JSON instead of running cargo")
    boot.add_argument("--policy", type=Path, help="instead of --root's docs/deployment.yaml")
    boot.add_argument("--checkout-commit", help="instead of the checkout's HEAD")

    boot_run = commands.add_parser("bootstrap-run", help="the one bootstrap dispatch at a commit, from GitHub's run listing")
    boot_run.add_argument("--runs", type=Path, required=True,
                          help=f"GET /repos/{{repo}}/actions/workflows/{PurePath(BOOTSTRAP_WORKFLOW).name}/runs")
    boot_run.add_argument("--commit", required=True, help="the commit the bootstrap tag names")

    cert = commands.add_parser("bootstrap-certificate", help=f"write the {BOOTSTRAP_CERTIFICATE_ARTIFACT} before {BOOTSTRAP_TAG} is tagged")
    cert.add_argument("--selection", type=Path, required=True, help="the bootstrap-select record")
    cert.add_argument("--plan", type=Path, required=True, help="the frozen release-readiness plan")
    cert.add_argument("--accepted", type=Path, required=True, help="local_evidence.py verify --cells output for that plan")
    cert.add_argument("--note-ref", action="append", default=[], help="`<refs/notes/...>@<sha>` the verifier read (repeat)")
    cert.add_argument("--ci-run", type=Path, help="GET /repos/{repo}/actions/runs/{id}: main's ci.yml push run at the commit")
    cert.add_argument("--bundle", type=Path, required=True, help="the checked bootstrap build bundle")
    cert.add_argument("--run-id", required=True, help="this bootstrap run's id")
    cert.add_argument("--run-attempt", required=True, help="this bootstrap run's attempt")

    runners = commands.add_parser("build-matrix", help="the runner for each selected target")
    runners.add_argument("--selection", type=Path, required=True)
    runners.add_argument("--images", type=Path, required=True, help=".github/distribution/build-images.json")
    runners.add_argument("--linux-only", action="store_true", help="keep only the Linux targets (verification builds)")

    bundle = commands.add_parser("bundle", help="keep one verified build as a reusable bundle")
    bundle.add_argument("--selection", type=Path, required=True)
    bundle.add_argument("--plan", type=Path, required=True)
    bundle.add_argument("--assets-dir", type=Path, required=True, help=f"the release assets and {PROVENANCE_NAME}")
    bundle.add_argument("--build-env", type=Path, action="append", required=True, help="one per target, from build.sh")
    bundle.add_argument("--run-id", required=True, help="the workflow run producing the bundle")
    bundle.add_argument("--output-dir", type=Path, required=True, help="an absent or empty directory")
    bundle.add_argument("--registries-dir", type=Path,
                        help="npm/, uv/, and audits/ payloads; required exactly when the selection names npm or uv")

    detach = commands.add_parser("detach-npm-sum", help="drop dist's raw npm wrapper from sha256.sum after checking its digest")
    detach.add_argument("--selection", type=Path, required=True)
    detach.add_argument("--assets-dir", type=Path, required=True, help="the collected release assets, with dist's sha256.sum")
    detach.add_argument("--raw", type=Path, required=True, help=f"dist's raw npm wrapper ({{package}}-npm-package.tar.gz)")

    check = commands.add_parser("check-bundle", help="validate a bundle against a fresh preflight before reuse or upload")
    check.add_argument("--bundle", type=Path, required=True)
    check.add_argument("--selection", type=Path, required=True, help="the fresh preflight record")
    check.add_argument("--run", type=Path, help="GET /repos/{repo}/actions/runs/{bundle run id}")
    check.add_argument("--jobs", type=Path, help="GET /repos/{repo}/actions/runs/{bundle run id}/jobs")
    check.add_argument("--current-run-id", help="this workflow run's id")

    publish = commands.add_parser("publish", help="attach a bundle's missing assets to its published Release")
    publish.add_argument("--selection", type=Path, required=True)
    publish.add_argument("--bundle", type=Path, required=True, help="a bundle check-bundle accepted")
    publish.add_argument("--current-root", type=Path, required=True,
                         help="a Git checkout into which canonical main is fetched and checked out before each write")
    publish.add_argument("--current-metadata", type=Path, help="cargo metadata JSON instead of running cargo (tests)")
    publish.add_argument("--fresh-rebuild", action="store_true", help="the bundle was rebuilt, not reused; refuse a partial Release")
    publish.add_argument("--evidence-client", help="the pinned evidence client, which proves an authorized release")
    publish.add_argument("--bootstrap-certificate", type=Path,
                         help=f"the {BOOTSTRAP_CERTIFICATE_ARTIFACT} artifact; proves {BOOTSTRAP_TAG} only")

    candidate = commands.add_parser("rollout-candidate", help="the rollout ledger entry a successful publishing run proposes")
    candidate.add_argument("--selection", type=Path, required=True)
    candidate.add_argument("--run-id", required=True, help="this workflow run's id")
    candidate.add_argument("--install", required=True, help="needs.install.result")
    candidate.add_argument("--binstall", required=True, help="needs.binstall.result")
    candidate.add_argument("--tap", required=True, help="needs.homebrew-tap.result")
    candidate.add_argument("--brew-install", required=True, help="needs.brew-install.result")
    candidate.add_argument("--formula-current", required=True,
                           help="needs.homebrew-tap.outputs.formula_current: 'true', 'false', or '' when the tap job did not run")
    for flag, job in (("npm-publish", "npm-publish"), ("npm-install", "npm-install"), ("uv-publish", "pypi-publish"),
                      ("uv-install", "pypi-install")):
        candidate.add_argument(f"--{flag}", default="skipped", help=f"needs.{job}.result (default: skipped)")
    candidate.add_argument("--receipts", type=Path, help="every registry publication and install receipt of this run (any depth)")
    candidate.add_argument("--bundle", type=Path, help="this run's checked bundle; required when the selection names npm or uv")

    for command in (preflight, config, stage, plan, provenance, reconcile, tap, verify, boot, boot_run, cert, runners, bundle, check,
                    detach, publish, candidate):
        command.add_argument("--output", type=Path, help="also write the JSON result here")
    return parser.parse_args(argv)


_COMMANDS = {
    "preflight": _command_preflight,
    "config": _command_config,
    "stage": _command_stage,
    "validate-plan": _command_validate_plan,
    "provenance": _command_provenance,
    "reconcile-assets": _command_reconcile,
    "tap-update": _command_tap_update,
    "verify-select": _command_verify_select,
    "bootstrap-select": _command_bootstrap_select,
    "bootstrap-run": _command_bootstrap_run,
    "bootstrap-certificate": _command_bootstrap_certificate,
    "build-matrix": _command_build_matrix,
    "bundle": _command_bundle,
    "check-bundle": _command_check_bundle,
    "detach-npm-sum": _command_detach_npm_sum,
    "publish": _command_publish,
    "rollout-candidate": _command_rollout_candidate,
}


def main(argv: Sequence[str] | None = None, *, env: Mapping[str, str] | None = None) -> int:
    args = _parse_args(sys.argv[1:] if argv is None else argv)
    try:
        code, result = _COMMANDS[args.command](args, os.environ if env is None else env)
    except AssetConflict as error:
        print(f"distribution: {error}", file=sys.stderr)
        result = {"status": "refused", "reason": str(error), "conflicts": error.conflicts}
        code = 1
    except PendingSetup as error:
        print(f"distribution: {error}", file=sys.stderr)
        result = {"status": PENDING_SETUP, "reason": str(error)}
        code = 3
    except DistributionError as error:
        print(f"distribution: {error}", file=sys.stderr)
        result = {"status": INVALID, "reason": str(error)}
        code = 2
    text = json.dumps(result, indent=2, sort_keys=True) + "\n"
    sys.stdout.write(text)
    if args.output:
        args.output.write_text(text, encoding="utf-8")
    return code


if __name__ == "__main__":
    sys.exit(main())
