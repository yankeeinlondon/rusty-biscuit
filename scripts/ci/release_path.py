#!/usr/bin/env python3
"""Checks, diagnostics, and publication for the release workflow (`release-plz.yml`).

- `request` lists the release candidates at a head *H*: each release-enabled
  package whose manifest version at *H* has no tag yet, or whose tag names *H*
  itself (an unfinished publication). It writes the evidence client's
  `release_request` and the planner's `release_packages` list.
- `publish` invokes `evidence-client release authorize` and acts only on the
  verified `release_authorization` it prints, cross-checked against Git and
  the forge. It releases each authorized candidate from a fresh clone detached
  at *H*, one release-plz process per package, recovering a tag whose Release
  is missing without ever moving a tag, rechecks each previous tag's ancestry
  immediately before that package's tag operation, and hands every GitHub
  write back through `evidence-client release record-result`.
- `inventory` reports each candidate package's remote tag and Release.
- `bootstrap-check` and `bootstrap-publish` are the evidence client's one-time
  bootstrap (`.github/workflows/evidence-client-bootstrap.yml`): its first
  release, `evidence-client-cli-v0.1.0`, published alone through the same
  per-package release-plz invocation, with no evidence-client authorization,
  because the client being published is what would authorize it. The workflow
  proves the old Git-note evidence first. Both are retired at cutover.
- `select_publication` is no command: it is the read-only check distribution
  uses to recognize a historical, proposal-published release. Nothing opens
  or publishes a release proposal any more.
- `update` is the dry run's calculation: `release-plz update` in the release
  calculation environment (`calculation_env`).
- `calculation-report` and `diagnose` are the dry run's read-only evidence.
  `diagnose` captures the Git state a calculation runs in; every Git call runs
  with `GIT_OPTIONAL_LOCKS=0`, so not even the index stat cache is refreshed,
  and a stale stat cache is itself one of the states worth capturing.

Event data is read from `GITHUB_EVENT_PATH`, never interpolated into shell.
The operational guide is `docs/releases.md`.
"""

from __future__ import annotations

import argparse
import fnmatch
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
import urllib.error
import urllib.parse
import urllib.request
from contextlib import contextmanager
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Callable, Iterator, Sequence

# The file a historical calculation reported as locally modified, and the
# revision it was checking out at the time.
DEFAULT_PROBE_PATH = "scripts/init.ps1"
DEFAULT_HISTORICAL_REVISION = "9ba25e4636e5725c224017b870b07352684e3c30"

# Only configuration that can change how Git reads or writes file content is
# reported. Anything else may hold a credential (an `http.*.extraheader`, a
# credential helper, a token-bearing remote URL) and is never printed.
_REPORTED_CONFIG = re.compile(
    r"^(core\.(autocrlf|eol|safecrlf|filemode|symlinks|ignorecase|precomposeunicode"
    r"|checkstat|trustctime|fsmonitor|untrackedcache|attributesfile)"
    r"|filter\.[^=]*\.(clean|smudge|process|required)"
    r"|checkout\.[a-z]+|index\.[a-z]+|feature\.[a-z]+)$",
    re.IGNORECASE,
)


def _git_env() -> dict[str, str]:
    env = dict(os.environ)
    env["GIT_OPTIONAL_LOCKS"] = "0"
    env["GIT_TERMINAL_PROMPT"] = "0"
    env.setdefault("LC_ALL", "C")
    return env


def run_probe(repo: Path, argv: Sequence[str]) -> dict[str, Any]:
    """Run one read-only command and record its outcome without raising."""
    try:
        completed = subprocess.run(
            list(argv),
            cwd=repo,
            env=_git_env(),
            capture_output=True,
            check=False,
        )
    except OSError as error:
        return {"argv": list(argv), "exit": None, "error": str(error)}
    return {
        "argv": list(argv),
        "exit": completed.returncode,
        "stdout": completed.stdout.decode("utf-8", "replace"),
        "stderr": completed.stderr.decode("utf-8", "replace"),
    }


def _stdout(probe: dict[str, Any]) -> str | None:
    """A successful probe's output without its final newline, or `None` when it
    failed. Leading whitespace is kept: it is the index column of a porcelain
    status line."""
    if probe.get("exit") != 0:
        return None
    return probe["stdout"].rstrip("\n")


def byte_profile(data: bytes) -> dict[str, int]:
    """Line-ending counts: `crlf` pairs, plus `lf` and `cr` bytes outside a pair."""
    crlf = data.count(b"\r\n")
    return {
        "size": len(data),
        "crlf": crlf,
        "lf": data.count(b"\n") - crlf,
        "cr": data.count(b"\r") - crlf,
    }


def _probe_file(repo: Path, path: str) -> dict[str, Any]:
    git = ["git"]
    staged = run_probe(repo, [*git, "ls-files", "-s", "--", path])
    staged_line = _stdout(staged)
    index: dict[str, Any] = {"ls_files": staged}
    if staged_line:
        mode, blob, _stage_and_path = staged_line.split(" ", 2)
        index.update(mode=mode, blob=blob)
        content = subprocess.run(
            [*git, "cat-file", "blob", blob],
            cwd=repo,
            env=_git_env(),
            capture_output=True,
            check=False,
        )
        if content.returncode == 0:
            index["bytes"] = byte_profile(content.stdout)

    worktree: dict[str, Any] = {"present": (repo / path).is_file()}
    if worktree["present"]:
        worktree["bytes"] = byte_profile((repo / path).read_bytes())
        worktree["hash_with_filters"] = _stdout(
            run_probe(repo, [*git, "hash-object", f"--path={path}", "--", path])
        )
        worktree["hash_without_filters"] = _stdout(
            run_probe(repo, [*git, "hash-object", "--no-filters", "--", path])
        )
        # Equal to the index blob exactly when Git, re-reading the file with the
        # current attributes, sees no content change.
        worktree["matches_index_after_filters"] = (
            index.get("blob") is not None
            and worktree["hash_with_filters"] == index.get("blob")
        )

    return {
        "path": path,
        "eol": _stdout(run_probe(repo, [*git, "ls-files", "--eol", "--", path])),
        "attributes": _stdout(run_probe(repo, [*git, "check-attr", "-a", "--", path])),
        "diff_quiet_exit": run_probe(repo, [*git, "diff", "--quiet", "--", path]).get("exit"),
        "index": index,
        "worktree": worktree,
    }


def _historical(repo: Path, revision: str, path: str) -> dict[str, Any]:
    present = run_probe(repo, ["git", "cat-file", "-e", f"{revision}^{{commit}}"])
    result: dict[str, Any] = {"revision": revision, "available": present.get("exit") == 0}
    if result["available"]:
        for label, candidate in (("probe", path), ("gitattributes", ".gitattributes")):
            exists = run_probe(repo, ["git", "cat-file", "-e", f"{revision}:{candidate}"])
            result[f"{label}_present"] = exists.get("exit") == 0
    return result


def _reported_config(repo: Path) -> list[dict[str, str]]:
    listing = _stdout(run_probe(repo, ["git", "config", "--list", "--show-scope"]))
    entries: list[dict[str, str]] = []
    for line in (listing or "").splitlines():
        scope, _, setting = line.partition("\t")
        key, _, value = setting.partition("=")
        if _REPORTED_CONFIG.match(key):
            entries.append({"scope": scope, "key": key, "value": value})
    return entries


def collect_diagnostics(
    repo: Path,
    *,
    probe_path: str = DEFAULT_PROBE_PATH,
    historical_revision: str = DEFAULT_HISTORICAL_REVISION,
    tool: Sequence[str] = ("release-plz", "--version"),
) -> dict[str, Any]:
    """The read-only release diagnostic report for the checkout at `repo`.

    Raises `NotAGitCheckout` when `repo` is not inside a Git working tree; every
    other failed probe is recorded in the report rather than raised, because a
    diagnosis must survive the broken state it is describing.
    """
    inside = run_probe(repo, ["git", "rev-parse", "--is-inside-work-tree"])
    if _stdout(inside) != "true":
        raise NotAGitCheckout(f"{repo}: not inside a Git working tree ({inside.get('stderr', '').strip()})")

    tracked = _stdout(
        run_probe(repo, ["git", "status", "--porcelain=v1", "--untracked-files=no"])
    )
    untracked = _stdout(run_probe(repo, ["git", "ls-files", "--others", "--exclude-standard"]))
    return {
        "source_sha": _stdout(run_probe(repo, ["git", "rev-parse", "HEAD"])),
        "branch": _stdout(run_probe(repo, ["git", "rev-parse", "--abbrev-ref", "HEAD"])),
        "upstream": _stdout(
            run_probe(
                repo,
                ["git", "rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{upstream}"],
            )
        ),
        "git_version": _stdout(run_probe(repo, ["git", "--version"])),
        "tool_version": _stdout(run_probe(repo, list(tool))),
        "config": _reported_config(repo),
        "tracked_changes": tracked.splitlines() if tracked is not None else None,
        "untracked_not_ignored": untracked.splitlines() if untracked is not None else None,
        "probe": _probe_file(repo, probe_path),
        "historical": _historical(repo, historical_revision, probe_path),
    }


class NotAGitCheckout(Exception):
    """The diagnostic target is not a Git working tree."""


def render_summary(report: dict[str, Any]) -> str:
    """A Markdown digest of a report, for a job summary."""
    probe = report["probe"]
    history = report["historical"]
    lines = [
        "### Release calculation diagnostics",
        "",
        f"- source: `{report['source_sha']}` on `{report['branch']}` (upstream `{report['upstream']}`)",
        f"- tools: `{report['tool_version']}`, `{report['git_version']}`",
        f"- tracked changes: {len(report['tracked_changes'] or [])}; "
        f"untracked, not ignored: {len(report['untracked_not_ignored'] or [])}",
        f"- `{probe['path']}`: `{probe['eol']}`; matches index after filters: "
        f"{probe['worktree'].get('matches_index_after_filters')}",
        f"- `{history['revision']}` available: {history['available']}; "
        f"probe present: {history.get('probe_present')}; "
        f"`.gitattributes` present: {history.get('gitattributes_present')}",
    ]
    for entry in (report["tracked_changes"] or [])[:50]:
        lines.append(f"  - tracked: `{entry}`")
    for entry in (report["untracked_not_ignored"] or [])[:50]:
        lines.append(f"  - untracked: `{entry}`")
    return "\n".join(lines) + "\n"


# ---------------------------------------------------------------------------
# Strict loaders and field validators
#
# Every load-bearing value read from a GitHub event, an API response, or the
# release configuration goes through these. An invalid shape is a located
# `ReleasePathError`, raised before any credential is minted or any release
# command runs; nothing is defaulted, filtered, or coerced.
# ---------------------------------------------------------------------------

CANONICAL_REPOSITORY = "yankeeinlondon/rusty-biscuit"
RELEASE_BRANCH = "main"
RELEASE_LABEL = "release"
PR_BRANCH_PREFIX = "release-plz-"
TAG_TEMPLATE = "{{ package }}-v{{ version }}"
# The temporary first-release allowlist `release-plz.toml` declares. A
# calculation that names any other package is an error, never a reason to
# release it. Restoring workspace-wide eligibility edits both.
APPROVED_RELEASE_SET = frozenset({"git-wt-cli", "sniff-detection-cli", "evidence-client-cli", "ci-planner-cli"})
# GitHub's numeric ID for `CANONICAL_REPOSITORY`, which every evidence-client
# release document carries (`RepositoryContext::rusty_biscuit`).
CANONICAL_REPOSITORY_ID = 1131837348
# The evidence client a publication invokes when `--evidence-client` names none.
DEFAULT_EVIDENCE_CLIENT = "evidence-client"
# The one release published without an evidence-client authorization: the
# client's own first release, by the protected bootstrap workflow while Git
# notes are authoritative. `distribution.py` accepts its bootstrap certificate
# for this tag alone. Retired at cutover.
BOOTSTRAP_PACKAGE = "evidence-client-cli"
BOOTSTRAP_TAG = f"{BOOTSTRAP_PACKAGE}-v0.1.0"

_SHA = re.compile(r"^[0-9a-f]{40}$")
_REPOSITORY = re.compile(r"^[A-Za-z0-9-]+/[A-Za-z0-9._-]+$")
# SemVer 2.0.0, including prerelease and build identifiers.
SEMVER = (
    r"(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)"
    r"(?:-(?:0|[1-9]\d*|\d*[A-Za-z-][0-9A-Za-z-]*)(?:\.(?:0|[1-9]\d*|\d*[A-Za-z-][0-9A-Za-z-]*))*)?"
    r"(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?"
)
_SEMVER = re.compile(rf"^{SEMVER}$")


class ReleasePathError(Exception):
    """An invalid input or a refused release state, located by `path`."""

    def __init__(self, path: str, message: str) -> None:
        super().__init__(f"{path}: {message}")
        self.path = path
        self.message = message


def _reject_duplicates(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
    result: dict[str, Any] = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate object key {key!r}")
        result[key] = value
    return result


def _reject_constant(token: str) -> Any:
    raise ValueError(f"invalid JSON constant {token}")


def load_json(text: str, *, source: str) -> Any:
    """Parse one JSON document, refusing duplicate keys, `NaN`/`Infinity`,
    and trailing content (which `json.loads` already rejects)."""
    try:
        return json.loads(text, object_pairs_hook=_reject_duplicates, parse_constant=_reject_constant)
    except ValueError as error:
        raise ReleasePathError(source, f"invalid JSON: {error}") from None


def load_event(path: Path) -> dict[str, Any]:
    try:
        text = path.read_text(encoding="utf-8")
    except OSError as error:
        raise ReleasePathError(str(path), f"cannot read event file: {error}") from None
    event = load_json(text, source=str(path))
    if not isinstance(event, dict):
        raise ReleasePathError(str(path), f"event root must be an object, found {type(event).__name__}")
    return event


_ABSENT = object()


def _lookup(root: Any, path: str) -> Any:
    """The value at dotted `path`, or `_ABSENT`. An intermediate that is null or
    not an object is located at that intermediate."""
    current = root
    walked: list[str] = []
    for part in path.split("."):
        if current is None:
            raise ReleasePathError(".".join(walked), "is null")
        if not isinstance(current, dict):
            raise ReleasePathError(".".join(walked), f"must be an object, found {type(current).__name__}")
        walked.append(part)
        if part not in current:
            return _ABSENT
        current = current[part]
    return current


def _present(root: Any, path: str) -> Any:
    value = _lookup(root, path)
    if value is _ABSENT:
        raise ReleasePathError(path, "is absent")
    if value is None:
        raise ReleasePathError(path, "is null")
    return value


def req_object(root: Any, path: str) -> dict[str, Any]:
    value = _present(root, path)
    if not isinstance(value, dict):
        raise ReleasePathError(path, f"must be an object, found {type(value).__name__}")
    return value


def req_str(root: Any, path: str) -> str:
    value = _present(root, path)
    if not isinstance(value, str):
        raise ReleasePathError(path, f"must be a string, found {type(value).__name__}")
    if not value:
        raise ReleasePathError(path, "must not be empty")
    return value


def req_bool(root: Any, path: str) -> bool:
    value = _present(root, path)
    if not isinstance(value, bool):
        raise ReleasePathError(path, f"must be a boolean, found {type(value).__name__}")
    return value


def req_int(root: Any, path: str) -> int:
    value = _present(root, path)
    if isinstance(value, bool) or not isinstance(value, int):
        raise ReleasePathError(path, f"must be an integer, found {type(value).__name__}")
    return value


def req_repository(root: Any, path: str) -> str:
    value = req_str(root, path)
    if not _REPOSITORY.match(value):
        raise ReleasePathError(path, f"must be an owner/name repository, found {value!r}")
    return value


def req_sha(root: Any, path: str) -> str:
    value = req_str(root, path)
    if not _SHA.match(value):
        raise ReleasePathError(path, f"must be a full 40-digit commit SHA, found {value!r}")
    return value


def req_label_names(root: Any, path: str) -> list[str]:
    """Label names from a list of label objects. `[]` is valid; a bad element
    fails the whole list rather than being skipped."""
    value = _present(root, path)
    if not isinstance(value, list):
        raise ReleasePathError(path, f"must be a list, found {type(value).__name__}")
    names = []
    for index, element in enumerate(value):
        if not isinstance(element, dict):
            raise ReleasePathError(f"{path}[{index}]", f"must be a label object, found {type(element).__name__}")
        try:
            names.append(req_str(element, "name"))
        except ReleasePathError as error:
            raise ReleasePathError(f"{path}[{index}].{error.path}", error.message) from None
    return names


def _within(prefix: str, validator: Any, root: Any, path: str) -> Any:
    """`validator(root, path)` with any error located under `prefix`, the
    document the field was read from. A root that is not an object is located
    at `prefix` itself."""
    try:
        return validator(root, path)
    except ReleasePathError as error:
        raise ReleasePathError(f"{prefix}.{error.path}" if error.path else prefix, error.message) from None


# ---------------------------------------------------------------------------
# Release configuration
# ---------------------------------------------------------------------------

# Workspace settings the per-package publication configuration carries over
# unchanged. Anything absent keeps release-plz's documented default.
_CARRIED_SETTINGS = (
    "git_release_enable",
    "git_release_draft",
    "git_release_type",
    "git_release_latest",
    "git_release_name",
    "git_release_body",
    "git_tag_enable",
    "semver_check",
)


@dataclass(frozen=True)
class ReleaseConfig:
    workspace: dict[str, Any]
    packages: dict[str, dict[str, Any]]

    @property
    def enabled(self) -> frozenset[str]:
        return frozenset(name for name, entry in self.packages.items() if entry.get("release") is True)


def load_release_config(text: str, *, source: str = "release-plz.toml") -> ReleaseConfig:
    """Parse and validate the release configuration orchestration depends on.

    `tomllib` already refuses duplicate keys and trailing content. The checks
    here are the invariants publication relies on: the tag template it derives
    tags from, Git-only operation without a registry, the branch prefix it
    authenticates proposals by, and the temporary allowlist.
    """
    try:
        document = tomllib.loads(text)
    except tomllib.TOMLDecodeError as error:
        raise ReleasePathError(source, f"invalid TOML: {error}") from None

    workspace = req_object(document, "workspace")
    expected = {
        "release": False,
        "git_only": True,
        "publish": False,
        "release_always": False,
        "pr_branch_prefix": PR_BRANCH_PREFIX,
        "git_tag_name": TAG_TEMPLATE,
    }
    for key, wanted in expected.items():
        path = f"{source}:workspace.{key}"
        value = _within(f"{source}:workspace", req_bool if isinstance(wanted, bool) else req_str, workspace, key)
        if value != wanted:
            raise ReleasePathError(path, f"must be {wanted!r}, found {value!r}")
    for key in _CARRIED_SETTINGS:
        value = workspace.get(key, _ABSENT)
        if value is not _ABSENT and not isinstance(value, (str, bool)):
            raise ReleasePathError(f"{source}:workspace.{key}", f"must be a string or boolean, found {type(value).__name__}")
    if workspace.get("git_release_draft", False) is not False:
        raise ReleasePathError(f"{source}:workspace.git_release_draft", "must be false; publication refuses draft Releases")

    raw_packages = _present(document, "package")
    if not isinstance(raw_packages, list):
        raise ReleasePathError(f"{source}:package", f"must be a list of tables, found {type(raw_packages).__name__}")
    packages: dict[str, dict[str, Any]] = {}
    for index, entry in enumerate(raw_packages):
        where = f"{source}:package[{index}]"
        if not isinstance(entry, dict):
            raise ReleasePathError(where, f"must be a table, found {type(entry).__name__}")
        try:
            name = req_str(entry, "name")
        except ReleasePathError as error:
            raise ReleasePathError(f"{where}.{error.path}", error.message) from None
        if name in packages:
            raise ReleasePathError(f"{where}.name", f"duplicate package {name!r}")
        if "release" in entry and not isinstance(entry["release"], bool):
            raise ReleasePathError(f"{where}.release", f"must be a boolean, found {type(entry['release']).__name__}")
        if "changelog_path" in entry:
            try:
                req_str(entry, "changelog_path")
            except ReleasePathError as error:
                raise ReleasePathError(f"{where}.{error.path}", error.message) from None
        packages[name] = entry

    config = ReleaseConfig(workspace=workspace, packages=packages)
    if config.enabled != APPROVED_RELEASE_SET:
        raise ReleasePathError(
            f"{source}:package",
            f"release-eligible packages must be exactly {sorted(APPROVED_RELEASE_SET)}, "
            f"found {sorted(config.enabled)}",
        )
    return config


def _toml_value(value: Any) -> str:
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, str):
        # A JSON string literal is a valid TOML basic string.
        return json.dumps(value, ensure_ascii=False)
    raise ReleasePathError("generated-config", f"unsupported value type {type(value).__name__}")


def package_release_config(config: ReleaseConfig, package: str, *, recovery: bool) -> str:
    """The release-plz configuration that releases `package` alone.

    Workspace eligibility stays off and only `package` opts in, with the
    original tag template, Git-only and registry settings, carried release
    settings, and its canonical changelog path. Recovery (the tag exists, its
    Release does not) disables tag creation so release-plz creates only the
    Release. The text is re-parsed before it is returned.
    """
    if package not in config.enabled:
        raise ReleasePathError(f"package {package}", "is not release-eligible")
    workspace: dict[str, Any] = {
        "release": False,
        "git_only": True,
        "publish": False,
        "release_always": False,
        "pr_branch_prefix": PR_BRANCH_PREFIX,
        "git_tag_name": TAG_TEMPLATE,
    }
    for key in _CARRIED_SETTINGS:
        if key in config.workspace:
            workspace[key] = config.workspace[key]
    if recovery:
        workspace["git_tag_enable"] = False
    entry: dict[str, Any] = {"name": package, "release": True}
    if "changelog_path" in config.packages[package]:
        entry["changelog_path"] = config.packages[package]["changelog_path"]

    lines = ["# Generated per-package publication configuration; never committed.", "[workspace]"]
    lines += [f"{key} = {_toml_value(value)}" for key, value in workspace.items()]
    lines += ["", "[[package]]"]
    lines += [f"{key} = {_toml_value(value)}" for key, value in entry.items()]
    text = "\n".join(lines) + "\n"
    reparsed = tomllib.loads(text)
    if reparsed["workspace"] != workspace or reparsed["package"] != [entry]:
        raise ReleasePathError("generated-config", "did not round-trip")
    return text


# ---------------------------------------------------------------------------
# Selection: recognizing a historical, proposal-published release
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class Selection:
    """`selected` false is a deliberate, successful no-op with a `reason`."""

    selected: bool
    reason: str
    outputs: dict[str, str] = field(default_factory=dict)


def _skip(reason: str) -> Selection:
    return Selection(False, reason)


def select_publication(
    event_name: str, repository: str, event: dict[str, Any], bot_login: str | None
) -> Selection:
    """Whether this event is the merge of a release proposal authored by the
    configured App. Unrelated pull requests are no-ops; a plausible proposal
    (merged into `main`, labeled `release`, on a `release-plz-` branch) that
    fails any identity check is an error.

    Legacy verification only: nothing publishes on this selection any more.
    `distribution.py` uses it to recognize a release that a merged proposal
    published before evidence-client authorization existed."""
    if event_name != "pull_request":
        return _skip(f"event {event_name!r} does not publish releases")
    if repository != CANONICAL_REPOSITORY:
        return _skip(f"repository {repository!r} is not {CANONICAL_REPOSITORY}")
    action = req_str(event, "action")
    if action != "closed":
        return _skip(f"pull request action {action!r} is not closed")
    if not req_bool(event, "pull_request.merged"):
        return _skip("the pull request was closed without merging")
    if RELEASE_LABEL not in req_label_names(event, "pull_request.labels"):
        return _skip(f"the pull request has no {RELEASE_LABEL!r} label")
    base_ref = req_str(event, "pull_request.base.ref")
    if base_ref != RELEASE_BRANCH:
        return _skip(f"the pull request merged into {base_ref!r}, not {RELEASE_BRANCH}")
    head_ref = req_str(event, "pull_request.head.ref")
    if not head_ref.startswith(PR_BRANCH_PREFIX):
        return _skip(f"branch {head_ref!r} is not a {PR_BRANCH_PREFIX}* release proposal")

    for path in ("pull_request.base.repo.full_name", "pull_request.head.repo.full_name"):
        found = req_repository(event, path)
        if found != CANONICAL_REPOSITORY:
            raise ReleasePathError(path, f"must be {CANONICAL_REPOSITORY}, found {found!r}")
    author_type = req_str(event, "pull_request.user.type")
    if author_type != "Bot":
        raise ReleasePathError("pull_request.user.type", f"must be 'Bot', found {author_type!r}")
    if not bot_login:
        raise ReleasePathError(
            "RELEASE_APP_BOT_LOGIN",
            "repository variable is not set; set it to the release App's bot login, "
            "including the [bot] suffix (see docs/releases.md)",
        )
    author = req_str(event, "pull_request.user.login")
    if author != bot_login:
        raise ReleasePathError("pull_request.user.login", f"must be the release App {bot_login!r}, found {author!r}")
    return Selection(
        True,
        "merged release proposal authored by the release App",
        {
            "merge_sha": req_sha(event, "pull_request.merge_commit_sha"),
            "head_sha": req_sha(event, "pull_request.head.sha"),
            "number": str(req_int(event, "pull_request.number")),
        },
    )


# ---------------------------------------------------------------------------
# Git and the forge
# ---------------------------------------------------------------------------


class Runner:
    """Runs commands. Tests substitute a recording fake."""

    def run(self, argv: Sequence[str], *, cwd: Path, env: dict[str, str] | None = None) -> subprocess.CompletedProcess[str]:
        return subprocess.run(list(argv), cwd=cwd, env=env, capture_output=True, text=True, check=False)

    def run_bytes(self, argv: Sequence[str], *, cwd: Path, env: dict[str, str]) -> subprocess.CompletedProcess[bytes]:
        return subprocess.run(list(argv), cwd=cwd, env=env, capture_output=True, check=False)


def _git_stdout(runner: Runner, repo: Path, *args: str, env: dict[str, str] | None = None) -> str:
    completed = runner.run(["git", *args], cwd=repo, env=env if env is not None else _git_env())
    if completed.returncode != 0:
        raise ReleasePathError(f"git {' '.join(args)}", completed.stderr.strip() or f"exit {completed.returncode}")
    return completed.stdout


def _git(runner: Runner, repo: Path, *args: str, env: dict[str, str] | None = None) -> str:
    return _git_stdout(runner, repo, *args, env=env).strip()


def _git_lines(runner: Runner, repo: Path, *args: str) -> list[str]:
    """Non-empty output lines, unstripped: a porcelain status line's leading
    space is its index column."""
    return [line for line in _git_stdout(runner, repo, *args).splitlines() if line]


@dataclass(frozen=True)
class ReleaseRecord:
    """The Release for one tag: `exists` false only on an explicit 404."""

    exists: bool
    draft: bool = False
    url: str | None = None


class Forge:
    """Remote tag and Release state. Tests substitute a fake."""

    def remote_tag_target(self, tag: str) -> str | None:
        raise NotImplementedError

    def release(self, tag: str) -> ReleaseRecord:
        raise NotImplementedError

    def remote_tags(self, prefix: str) -> dict[str, str]:
        """Every remote tag whose name starts with `prefix`, peeled to the
        commit it names."""
        raise NotImplementedError

    def user_id(self, login: str) -> int:
        raise NotImplementedError


class GitHubForge(Forge):
    def __init__(self, *, repository: str, token: str | None, repo: Path, runner: Runner, git_env: dict[str, str]):
        self.repository = repository
        self.token = token
        self.repo = repo
        self.runner = runner
        self.git_env = git_env
        self.api = os.environ.get("GITHUB_API_URL", "https://api.github.com").rstrip("/")

    def _get(self, path: str) -> tuple[int, Any]:
        return self._api_request("GET", path)

    def _api_request(self, method: str, path: str, payload: dict[str, Any] | None = None) -> tuple[int, Any]:
        data = None if payload is None else json.dumps(payload).encode()
        request = urllib.request.Request(f"{self.api}{path}", data=data, method=method)
        if data is not None:
            request.add_header("Content-Type", "application/json")
        request.add_header("Accept", "application/vnd.github+json")
        request.add_header("X-GitHub-Api-Version", "2022-11-28")
        if self.token:
            request.add_header("Authorization", f"Bearer {self.token}")
        try:
            with urllib.request.urlopen(request, timeout=30) as response:
                return response.status, load_json(response.read().decode("utf-8"), source=f"GET {path}")
        except urllib.error.HTTPError as error:
            return error.code, None
        except (urllib.error.URLError, TimeoutError, OSError) as error:
            raise ReleasePathError(f"GET {path}", f"request failed: {error}") from None

    def main_tip(self) -> str:
        status, body = self._get(f"/repos/{self.repository}/git/ref/heads/main")
        if status != 200:
            raise ReleasePathError("GitHub main", f"unexpected HTTP {status}")
        return req_sha(body, "object.sha")

    def pull(self, number: int) -> dict[str, Any]:
        status, body = self._get(f"/repos/{self.repository}/pulls/{number}")
        if status != 200 or req_int(body, "number") != number:
            raise ReleasePathError(f"GitHub PR {number}", f"unexpected HTTP {status} or identity")
        return body

    def pulls(self, suffix: str, query: str = "") -> list[dict[str, Any]]:
        pulls = []
        for page in range(1, 11):
            status, body = self._get(f"/repos/{self.repository}/{suffix}?per_page=100&page={page}{query}")
            if status != 200 or not isinstance(body, list) or any(not isinstance(pull, dict) for pull in body):
                raise ReleasePathError(f"GitHub {suffix}", f"unexpected HTTP {status} or pull list")
            pulls.extend(body)
            if len(body) < 100:
                return pulls
        raise ReleasePathError(f"GitHub {suffix}", "pull request listing exceeds 1,000 entries")

    def close_draft(self, number: int) -> None:
        status, _ = self._api_request("PATCH", f"/repos/{self.repository}/pulls/{number}", {"state": "closed"})
        if status != 200:
            raise ReleasePathError(f"GitHub PR {number}", f"close returned HTTP {status}")

    def open_draft(self, branch: str, title: str, body: str) -> dict[str, Any]:
        status, result = self._api_request("POST", f"/repos/{self.repository}/pulls",
            {"head": branch, "base": "main", "title": title, "body": body, "draft": True})
        if status != 201:
            raise ReleasePathError("GitHub draft", f"create returned HTTP {status}")
        return result

    def remote_tag_target(self, tag: str) -> str | None:
        ref = f"refs/tags/{tag}"
        listing = _git(self.runner, self.repo, "ls-remote", "--tags", "origin", ref, f"{ref}^{{}}", env=self.git_env)
        return peeled_tag_target(listing, tag)

    def remote_tags(self, prefix: str) -> dict[str, str]:
        listing = _git(self.runner, self.repo, "ls-remote", "--tags", "origin", f"refs/tags/{prefix}*", env=self.git_env)
        return peeled_tags(listing, prefix)

    def release(self, tag: str) -> ReleaseRecord:
        quoted = urllib.parse.quote(tag, safe="")
        status, body = self._get(f"/repos/{self.repository}/releases/tags/{quoted}")
        if status == 200:
            return _release_record(body, tag, f"GET releases/tags/{tag}")
        if status != 404:
            raise ReleasePathError(f"GET releases/tags/{tag}", f"unexpected HTTP {status}")
        # The by-tag endpoint omits drafts; a draft is visible only in the list
        # to a token with write access.
        for page in range(1, 11):
            status, body = self._get(f"/repos/{self.repository}/releases?per_page=100&page={page}")
            if status != 200 or not isinstance(body, list):
                raise ReleasePathError("GET releases", f"unexpected HTTP {status} or non-list body")
            for index, item in enumerate(body):
                if _within(f"GET releases[{index}]", req_str, item, "tag_name") == tag:
                    return _release_record(item, tag, f"GET releases[{index}]")
            if len(body) < 100:
                return ReleaseRecord(exists=False)
        raise ReleasePathError("GET releases", "more than 1000 Releases; cannot prove a draft is absent")

    def user_id(self, login: str) -> int:
        status, body = self._get(f"/users/{urllib.parse.quote(login, safe='')}")
        if status != 200:
            raise ReleasePathError(f"GET users/{login}", f"unexpected HTTP {status}")
        return _within(f"GET users/{login}", req_int, body, "id")


def _release_record(body: Any, tag: str, source: str) -> ReleaseRecord:
    if not isinstance(body, dict):
        raise ReleasePathError(source, "must be a Release object")
    found = _within(source, req_str, body, "tag_name")
    if found != tag:
        raise ReleasePathError(f"{source}.tag_name", f"expected {tag!r}, found {found!r}")
    return ReleaseRecord(exists=True, draft=_within(source, req_bool, body, "draft"),
                         url=_within(source, req_str, body, "html_url"))


def peeled_tag_target(listing: str, tag: str) -> str | None:
    """The commit a remote tag names, from `git ls-remote` output for the tag
    and its peeled `^{}` form. An annotated tag's own object is never the
    answer; its peeled commit is."""
    direct = peeled = None
    for line in listing.splitlines():
        sha, _, ref = line.partition("\t")
        if ref == f"refs/tags/{tag}":
            direct = sha
        elif ref == f"refs/tags/{tag}^{{}}":
            peeled = sha
        else:
            raise ReleasePathError(f"ls-remote {tag}", f"unexpected ref {ref!r}")
    target = peeled or direct
    if target is not None and not _SHA.match(target):
        raise ReleasePathError(f"ls-remote {tag}", f"invalid object name {target!r}")
    return target


def peeled_tags(listing: str, prefix: str) -> dict[str, str]:
    """Every tag `git ls-remote` lists under `prefix`, peeled as
    `peeled_tag_target` peels one."""
    names: set[str] = set()
    for line in listing.splitlines():
        _, _, ref = line.partition("\t")
        name = ref.removeprefix("refs/tags/").removesuffix("^{}")
        if not ref.startswith(f"refs/tags/{prefix}") or not name:
            raise ReleasePathError(f"ls-remote {prefix}*", f"unexpected ref {ref!r}")
        names.add(name)
    found: dict[str, str] = {}
    for name in sorted(names):
        lines = [line for line in listing.splitlines()
                 if line.partition("\t")[2] in (f"refs/tags/{name}", f"refs/tags/{name}^{{}}")]
        target = peeled_tag_target("\n".join(lines), name)
        if target is not None:
            found[name] = target
    return found


# ---------------------------------------------------------------------------
# Candidates and their remote state
# ---------------------------------------------------------------------------

COMPLETE = "complete"
NEW = "new"
RECOVERY = "recovery"


@dataclass
class Candidate:
    package: str
    version: str
    tag: str
    manifest: str
    previous_tag: str | None = None
    previous_target: str | None = None
    state: str | None = None
    remote_tag_target: str | None = None
    release_url: str | None = None
    error: str | None = None

    def as_dict(self) -> dict[str, Any]:
        return dict(self.__dict__)


def _parse_manifest(text: str, source: str) -> dict[str, Any]:
    try:
        return tomllib.loads(text)
    except tomllib.TOMLDecodeError as error:
        raise ReleasePathError(source, f"invalid TOML: {error}") from None


def _read_revision(runner: Runner, repo: Path, revision: str | None, path: str) -> str | None:
    """`path`'s text at `revision` (the working tree when None), or None when
    the file does not exist there."""
    if revision is None:
        file = repo / path
        return file.read_text(encoding="utf-8") if file.is_file() else None
    show = runner.run(["git", "show", f"{revision}:{path}"], cwd=repo, env=_git_env())
    return show.stdout if show.returncode == 0 else None


def _package_version(runner: Runner, repo: Path, revision: str | None, path: str) -> tuple[str, str] | None:
    """`(name, version)` declared by the manifest at `path`, or None when the
    file is absent at `revision` or declares no `[package]`. A version
    inherited from `[workspace.package]` is resolved from the root manifest at
    the same revision."""
    where = f"{revision or 'worktree'}:{path}"
    text = _read_revision(runner, repo, revision, path)
    if text is None:
        return None
    manifest = _parse_manifest(text, where)
    if "package" not in manifest:
        return None
    name = req_str(manifest, "package.name")
    version = _lookup(manifest, "package.version")
    if version == {"workspace": True}:
        root_text = _read_revision(runner, repo, revision, "Cargo.toml")
        root = _parse_manifest(root_text, f"{revision or 'worktree'}:Cargo.toml") if root_text is not None else {}
        version = _lookup(root, "workspace.package.version")
    if not isinstance(version, str) or not _SEMVER.match(version):
        raise ReleasePathError(f"{where}:package.version", f"must be a SemVer string, found {version!r}")
    return name, version


@dataclass(frozen=True)
class VersionChange:
    previous: str | None
    version: str
    manifest: str


def version_changes(runner: Runner, repo: Path, base: str, head: str | None) -> dict[str, VersionChange]:
    """Packages whose manifest version differs between `base` and `head` (the
    working tree when `head` is None), by package name."""
    names = _git(runner, repo, "diff", "--name-only", "--no-renames", base, *([head] if head else []), "--", "*Cargo.toml")
    changes: dict[str, VersionChange] = {}
    for path in filter(None, names.splitlines()):
        new = _package_version(runner, repo, head, path)
        if new is None:
            continue
        old = _package_version(runner, repo, base, path)
        if old == new:
            continue
        name, version = new
        if name in changes:
            raise ReleasePathError(path, f"duplicate package {name!r}")
        changes[name] = VersionChange(previous=old[1] if old and old[0] == name else None, version=version, manifest=path)
    return changes


def _semver_key(version: str) -> tuple[Any, ...]:
    """SemVer 2.0.0 precedence: build metadata is ignored, a prerelease sorts
    before its release, numeric identifiers sort numerically and before
    alphanumeric ones, and a shorter identifier list sorts first."""
    core, _, prerelease = version.split("+", 1)[0].partition("-")
    major, minor, patch = (int(part) for part in core.split("."))
    identifiers = tuple((0, int(part), "") if part.isdigit() else (1, 0, part)
                        for part in prerelease.split(".")) if prerelease else ()
    return (major, minor, patch, 0 if prerelease else 1, identifiers)


def previous_release_tag(package: str, version: str, tags: dict[str, str]) -> str | None:
    """The highest `{package}-v{semver}` tag in `tags` below `version`: the
    release the candidate follows. Tags with any other suffix are not this
    package's releases (`sniff-v1.0.0` is not a `sniff-detection-cli` tag)."""
    prefix = f"{package}-v"
    below = [(_semver_key(name[len(prefix):]), name) for name in tags
             if name.startswith(prefix) and _SEMVER.match(name[len(prefix):])
             and _semver_key(name[len(prefix):]) < _semver_key(version)]
    return max(below)[1] if below else None


def workspace_versions(runner: Runner, repo: Path, revision: str) -> dict[str, tuple[str, str]]:
    """`{package: (version, manifest path)}` for every workspace member at
    `revision`, read from Git so a later checkout cannot change the answer.
    Only members are read: a fixture `Cargo.toml` elsewhere in the tree is
    never parsed."""
    root_text = _read_revision(runner, repo, revision, "Cargo.toml")
    if root_text is None:
        raise ReleasePathError(f"{revision}:Cargo.toml", "is absent")
    root = _parse_manifest(root_text, f"{revision}:Cargo.toml")
    members = _lookup(root, "workspace.members")
    excluded = _lookup(root, "workspace.exclude")
    if not isinstance(members, list) or not all(isinstance(member, str) for member in members):
        raise ReleasePathError(f"{revision}:Cargo.toml:workspace.members", "must be a list of paths")
    excluded = excluded if isinstance(excluded, list) else []
    listing = _git_stdout(runner, repo, "ls-tree", "-r", "--name-only", "-z", revision)
    directories = sorted(path.removesuffix("/Cargo.toml") for path in listing.split("\0")
                         if path.endswith("/Cargo.toml"))
    found: dict[str, tuple[str, str]] = {}
    for directory in directories:
        if not any(fnmatch.fnmatchcase(directory, member) for member in members):
            continue
        if any(fnmatch.fnmatchcase(directory, path) for path in excluded if isinstance(path, str)):
            continue
        path = f"{directory}/Cargo.toml"
        declared = _package_version(runner, repo, revision, path)
        if declared is None:
            continue
        name, version = declared
        if name in found:
            raise ReleasePathError(path, f"duplicate package {name!r}")
        found[name] = (version, path)
    return found


def publication_candidates(runner: Runner, repo: Path, head: str, config: ReleaseConfig, forge: Forge) -> list[Candidate]:
    """The packages a release at `head` publishes: every release-enabled
    package whose manifest version at `head` has no tag, or whose tag already
    names `head` (an unfinished publication, kept in the batch so recovery
    sees the same candidates). A version tagged at another commit was released
    there and is not a candidate. Each candidate carries the release it
    follows, for the ancestry check before its tag."""
    versions = workspace_versions(runner, repo, head)
    candidates = []
    for name in sorted(config.enabled):
        if name not in versions:
            raise ReleasePathError(f"{head}:{name}", "is release-enabled, but no workspace member declares it")
        version, manifest = versions[name]
        tag = f"{name}-v{version}"
        tags = forge.remote_tags(f"{name}-v")
        if tags.get(tag, head) != head:
            continue
        previous = previous_release_tag(name, version, tags)
        candidates.append(Candidate(package=name, version=version, tag=tag, manifest=manifest, previous_tag=previous,
                                    previous_target=tags[previous] if previous else None))
    return candidates


def release_request(head: str, candidates: Sequence[Candidate]) -> dict[str, Any]:
    """The evidence client's `release_request` for `candidates` at `head`."""
    entries = []
    for candidate in sorted(candidates, key=lambda item: item.package):
        entry = {"package": candidate.package, "version": candidate.version, "tag": candidate.tag}
        if candidate.previous_tag is not None:
            entry["previous_tag"] = candidate.previous_tag
        entries.append(entry)
    return {"kind": "release_request", "schema_version": 1, "repository_id": CANONICAL_REPOSITORY_ID,
            "head": head, "candidates": entries}


def release_packages(candidates: Sequence[Candidate]) -> dict[str, Any]:
    """The planner's `--release-packages-file` document for `candidates`."""
    return {"kind": "release_packages", "schema_version": 1,
            "packages": sorted(candidate.package for candidate in candidates)}


def classify(candidate: Candidate, forge: Forge, head_sha: str) -> Candidate:
    """Fill `state` from the remote tag and Release. A tag at another commit, a
    Release without its tag, and a draft Release are refused."""
    candidate.state = candidate.error = None
    target = forge.remote_tag_target(candidate.tag)
    record = forge.release(candidate.tag)
    candidate.remote_tag_target = target
    candidate.release_url = record.url
    if target is not None and target != head_sha:
        candidate.error = f"tag {candidate.tag} points at {target}, not the authorized head {head_sha}; a published tag is never moved"
    elif record.exists and record.draft:
        candidate.error = f"an unexpected draft Release exists for {candidate.tag}"
    elif record.exists and target is None:
        candidate.error = f"a Release exists for {candidate.tag} but its tag does not"
    elif record.exists:
        candidate.state = COMPLETE
    elif target is not None:
        candidate.state = RECOVERY
    else:
        candidate.state = NEW
    return candidate


def inventory(candidates: list[Candidate], forge: Forge, head_sha: str) -> list[Candidate]:
    """Classify every candidate; API failures are recorded as errors, never
    read as absence."""
    for candidate in candidates:
        try:
            classify(candidate, forge, head_sha)
        except ReleasePathError as error:
            candidate.state = None
            candidate.error = str(error)
    return candidates


# ---------------------------------------------------------------------------
# Release authorization: the evidence client's decision, never Python's
#
# Publication acts only on a `release_authorization` that
# `evidence-client release authorize` printed in this process; Python never
# reads evidence. The document is validated strictly (`kind` and
# `schema_version` first, then every field: unknown fields, duplicate keys,
# and null are refused), then cross-checked against Git and the forge.
# Shapes: `evidence-client/docs/release.md`.
# ---------------------------------------------------------------------------

AUTHORIZATION_OUTCOMES = ("authorized", "nothing-to-release", "not-ready", "stale-prepared-release",
                          "main-advanced", "refused")
AUTHORIZATION_BASES = ("fresh", "rechecked", "reevaluated", "recovery")
CANDIDATE_STATES = ("new", "recover", "complete", "prepared", "stale", "conflict")
# The client's publishable candidate states, as `classify` names them.
AUTHORIZED_STATES = {"new": NEW, "recover": RECOVERY, "complete": COMPLETE}
RECORD_STATES = ("not-published", "tagged", "published", "conflict")
_HEX64 = re.compile(r"^[0-9a-f]{64}$")


@dataclass(frozen=True)
class ContentRef:
    sha256: str
    bytes: int


@dataclass(frozen=True)
class AuthorizedCandidate:
    package: str
    version: str
    tag: str
    previous_tag: str | None
    previous_target: str | None
    state: str


@dataclass(frozen=True)
class Authorization:
    repository_id: int
    outcome: str
    basis: str | None
    head: str
    main_tip: str | None
    manifest: ContentRef | None
    candidates: tuple[AuthorizedCandidate, ...]
    reasons: tuple[str, ...]


@dataclass(frozen=True)
class PublicationRecord:
    """`release record-result`'s answer for one tag. `result` is the stored
    `publication_result`'s head and manifest, absent when nothing is recorded."""

    tag: str
    state: str
    appended: bool
    reasons: tuple[str, ...]
    head: str | None
    manifest: ContentRef | None
    last_state: str | None
    release_id: int | None = None


def _versioned(text: str, *, source: str, kind: str) -> dict[str, Any]:
    """A parsed document whose `kind` and `schema_version` are checked before
    any other field is read, so a document of another kind or version is
    named as such rather than as a confusing field error."""
    return _kind(load_json(text, source=source), source, kind)


def _kind(document: Any, source: str, kind: str) -> dict[str, Any]:
    if not isinstance(document, dict):
        raise ReleasePathError(source, f"must be an object, found {type(document).__name__}")
    found = document.get("kind", _ABSENT)
    if found != kind:
        raise ReleasePathError(f"{source}.kind", f"must be {kind!r}, found {'absent' if found is _ABSENT else repr(found)}")
    version = document.get("schema_version", _ABSENT)
    if isinstance(version, bool) or version != 1:
        raise ReleasePathError(f"{source}.schema_version",
                               f"must be 1, found {'absent' if version is _ABSENT else repr(version)}")
    return document


def _exact(value: Any, where: str, required: Sequence[str], optional: Sequence[str] = ()) -> dict[str, Any]:
    """`value` as an object holding every `required` field, no field outside
    `required` and `optional`, and no null: an optional field is omitted."""
    if not isinstance(value, dict):
        raise ReleasePathError(where, f"must be an object, found {type(value).__name__}")
    for key, item in value.items():
        if key not in required and key not in optional:
            raise ReleasePathError(f"{where}.{key}", "is not a field of this document")
        if item is None:
            raise ReleasePathError(f"{where}.{key}", "is null; an optional field is omitted, never null")
    for key in required:
        if key not in value:
            raise ReleasePathError(f"{where}.{key}", "is absent")
    return value


def _one_of(value: Any, where: str, allowed: Sequence[str]) -> str:
    if value not in allowed:
        raise ReleasePathError(where, f"must be one of {list(allowed)}, found {value!r}")
    return value


def _positive(root: dict[str, Any], where: str, key: str) -> int:
    value = _within(where, req_int, root, key)
    if value <= 0:
        raise ReleasePathError(f"{where}.{key}", f"must be positive, found {value}")
    return value


def _content_ref(value: Any, where: str) -> ContentRef:
    ref = _exact(value, where, ("sha256", "bytes"))
    digest = _within(where, req_str, ref, "sha256")
    if not _HEX64.match(digest):
        raise ReleasePathError(f"{where}.sha256", f"must be 64 lowercase hex digits, found {digest!r}")
    return ContentRef(digest, _positive(ref, where, "bytes"))


def _strings(value: Any, where: str) -> tuple[str, ...]:
    if not isinstance(value, list):
        raise ReleasePathError(where, f"must be a list, found {type(value).__name__}")
    for index, item in enumerate(value):
        if not isinstance(item, str) or not item:
            raise ReleasePathError(f"{where}[{index}]", f"must be a non-empty string, found {item!r}")
    return tuple(value)


def _release_candidate(value: Any, where: str, extra: Sequence[str] = ()) -> dict[str, Any]:
    """One `{package, version, tag, previous_tag?}` entry, plus `extra`
    required fields; `previous_target` is optional wherever `extra` is given."""
    entry = _exact(value, where, ("package", "version", "tag", *extra),
                   ("previous_tag", "previous_target") if extra else ("previous_tag",))
    package = _within(where, req_str, entry, "package")
    version = _within(where, req_str, entry, "version")
    if not _SEMVER.match(version):
        raise ReleasePathError(f"{where}.version", f"must be a SemVer version, found {version!r}")
    if _within(where, req_str, entry, "tag") != f"{package}-v{version}":
        raise ReleasePathError(f"{where}.tag", f"must be {package}-v{version}")
    if "previous_tag" in entry:
        previous = _within(where, req_str, entry, "previous_tag")
        if not previous.startswith(f"{package}-v") or previous == entry["tag"]:
            raise ReleasePathError(f"{where}.previous_tag", f"must be an earlier {package}-v* tag, found {previous!r}")
    if "previous_target" in entry:
        _within(where, req_sha, entry, "previous_target")
    if extra and ("previous_tag" in entry) != ("previous_target" in entry):
        raise ReleasePathError(f"{where}.previous_target", "must be present exactly when previous_tag is")
    return entry


def _sorted_by_package(entries: list[dict[str, Any]], where: str) -> None:
    packages = [entry["package"] for entry in entries]
    if packages != sorted(set(packages)):
        raise ReleasePathError(where, "must be sorted by package, one per package")


def parse_release_request(text: str, *, source: str = "release_request") -> dict[str, Any]:
    """A `release_request` document, as `release_request` writes one."""
    document = _exact(_versioned(text, source=source, kind="release_request"), source,
                      ("kind", "schema_version", "repository_id", "head", "candidates"))
    _positive(document, source, "repository_id")
    _within(source, req_sha, document, "head")
    candidates = document["candidates"]
    if not isinstance(candidates, list):
        raise ReleasePathError(f"{source}.candidates", f"must be a list, found {type(candidates).__name__}")
    entries = [_release_candidate(entry, f"{source}.candidates[{index}]") for index, entry in enumerate(candidates)]
    _sorted_by_package(entries, f"{source}.candidates")
    return document


def parse_authorization(text: str, *, source: str = "release_authorization") -> Authorization:
    """A `release_authorization` document, refused at a located path for any
    shape the client never prints."""
    document = _exact(_versioned(text, source=source, kind="release_authorization"), source,
                      ("kind", "schema_version", "repository_id", "outcome", "head", "candidates", "reasons"),
                      ("basis", "main_tip", "manifest"))
    outcome = _one_of(document["outcome"], f"{source}.outcome", AUTHORIZATION_OUTCOMES)
    basis = _one_of(document["basis"], f"{source}.basis", AUTHORIZATION_BASES) if "basis" in document else None
    raw = document["candidates"]
    if not isinstance(raw, list):
        raise ReleasePathError(f"{source}.candidates", f"must be a list, found {type(raw).__name__}")
    entries = [_release_candidate(entry, f"{source}.candidates[{index}]", extra=("state",))
               for index, entry in enumerate(raw)]
    _sorted_by_package(entries, f"{source}.candidates")
    candidates = tuple(
        AuthorizedCandidate(entry["package"], entry["version"], entry["tag"], entry.get("previous_tag"),
                            entry.get("previous_target"),
                            _one_of(entry["state"], f"{source}.candidates[{index}].state", CANDIDATE_STATES))
        for index, entry in enumerate(entries)
    )
    authorization = Authorization(
        repository_id=_positive(document, source, "repository_id"),
        outcome=outcome,
        basis=basis,
        head=_within(source, req_sha, document, "head"),
        main_tip=_within(source, req_sha, document, "main_tip") if "main_tip" in document else None,
        manifest=_content_ref(document["manifest"], f"{source}.manifest") if "manifest" in document else None,
        candidates=candidates,
        reasons=_strings(document["reasons"], f"{source}.reasons"),
    )
    authorized = outcome == "authorized"
    if authorized != (basis is not None):
        raise ReleasePathError(f"{source}.basis", "must be present exactly when the outcome is authorized")
    if authorized and authorization.manifest is None:
        raise ReleasePathError(f"{source}.manifest", "is absent; an authorization cites its manifest")
    if (authorized or outcome == "nothing-to-release") != (not authorization.reasons):
        raise ReleasePathError(f"{source}.reasons", "must be empty exactly when the outcome is authorized or nothing-to-release")
    return authorization


def parse_publication_record(text: str, *, source: str = "publication_record") -> PublicationRecord:
    """A `publication_record` document, with its `publication_result`."""
    document = _exact(_versioned(text, source=source, kind="publication_record"), source,
                      ("kind", "schema_version", "tag", "state", "appended", "reasons"), ("result",))
    tag = _within(source, req_str, document, "tag")
    state = _one_of(document["state"], f"{source}.state", RECORD_STATES)
    head = manifest = last_state = release_id = None
    if "result" in document:
        where = f"{source}.result"
        result = _exact(_kind(document["result"], where, "publication_result"), where,
                        ("kind", "schema_version", "repository_id", "tag", "head", "manifest", "entries"))
        if _positive(result, where, "repository_id") != CANONICAL_REPOSITORY_ID:
            raise ReleasePathError(f"{where}.repository_id", f"must be {CANONICAL_REPOSITORY_ID}")
        if _within(where, req_str, result, "tag") != tag:
            raise ReleasePathError(f"{where}.tag", f"must be {tag!r}")
        head = _within(where, req_sha, result, "head")
        manifest = _content_ref(result["manifest"], f"{where}.manifest")
        entries = result["entries"]
        if not isinstance(entries, list) or not entries:
            raise ReleasePathError(f"{where}.entries", "must be a non-empty list")
        for index, raw in enumerate(entries):
            at = f"{where}.entries[{index}]"
            entry = _exact(raw, at, ("state", "tag_target", "time"), ("release_id",))
            last_state = _one_of(entry["state"], f"{at}.state", ("tagged", "published"))
            if _within(at, req_sha, entry, "tag_target") != head:
                raise ReleasePathError(f"{at}.tag_target", "must be the result's head")
            if _within(at, req_int, entry, "time") < 0:
                raise ReleasePathError(f"{at}.time", "must not be negative")
            if (last_state == "published") != ("release_id" in entry):
                raise ReleasePathError(f"{at}.release_id", "must be present exactly when the state is published")
            release_id = _positive(entry, at, "release_id") if "release_id" in entry else None
    if state in ("tagged", "published") and head is None:
        raise ReleasePathError(f"{source}.result", f"is absent, but the state is {state!r}")
    return PublicationRecord(tag, state, _within(source, req_bool, document, "appended"),
                             _strings(document["reasons"], f"{source}.reasons"), head, manifest, last_state,
                             release_id)


class EvidenceClientError(ReleasePathError):
    """The client exited with no decision document; `exit_code` says why
    (`evidence-client/docs/release.md`: 2 invalid input, 6 another version,
    7 an outage)."""

    def __init__(self, path: str, message: str, exit_code: int) -> None:
        super().__init__(path, message)
        self.exit_code = exit_code


class EvidenceClientRunner:
    """`evidence-client release …` through `runner`, so tests stub the binary.
    Only exit 0 or 1 carries a decision document; any other exit (invalid
    input, another version, an outage) is an error and nothing is published."""

    def __init__(self, runner: Runner, executable: str, *, repo: Path, env: dict[str, str]) -> None:
        self.runner, self.executable, self.repo, self.env = runner, executable, repo, env

    def _run(self, *args: str, use_repo: bool = True) -> subprocess.CompletedProcess[str]:
        argv = [self.executable, "release", *args]
        if use_repo:
            argv += ["--repo", str(self.repo)]
        argv += ["--output", "json"]
        where = f"evidence-client release {args[0]}"
        try:
            completed = self.runner.run(argv, cwd=self.repo, env=self.env)
        except OSError as error:
            raise ReleasePathError(where, f"cannot run {self.executable!r}: {error}") from None
        if completed.returncode not in (0, 1):
            raise EvidenceClientError(where, f"exited {completed.returncode}: {_client_error(completed)}",
                                      completed.returncode)
        return completed

    def proposal(self, pr: int) -> dict[str, Any] | None:
        output = self._run("proposal-get", "--pr", str(pr), use_repo=False)
        if output.returncode != 0:
            self._refuse(output, "proposal-get")
        value = load_json(output.stdout, source="release proposal")
        return None if value is None else parse_proposal(value, pr)

    def comparison(self, head: str) -> dict[str, Any]:
        """The client's push comparison of `head` (`evidence-client release
        comparison`). It reports every outcome with exit 0; the trusted
        planner validates the document's fields."""
        output = self._run("comparison", "--event", "push", "--head", head)
        if output.returncode != 0:
            self._refuse(output, "comparison")
        document = load_json(output.stdout, source="release comparison")
        if req_int(document, "schema_version") != 1 or req_sha(document, "head") != head:
            raise ReleasePathError("release comparison", "document names another schema or head")
        _one_of(document.get("outcome"), "release comparison.outcome", ("ordinary", "verified", "unavailable"))
        return document

    def put_proposal(self, document: dict[str, Any]) -> None:
        with tempfile.TemporaryDirectory(prefix="release-proposal-") as directory:
            path = Path(directory) / "proposal.json"
            _write_report(path, document)
            output = self._run("proposal-put", str(path), use_repo=False)
            if output.returncode != 0:
                self._refuse(output, "proposal-put")
            if parse_proposal(load_json(output.stdout, source="stored proposal"), document["pr"]) != document:
                raise ReleasePathError("release proposal", "stored document differs from the draft's provenance")

    def ready(self, request: Path, plan: Path) -> bool:
        import schema
        request_data = parse_release_request(request.read_text(encoding="utf-8"))
        document = load_json(plan.read_text(encoding="utf-8"), source=str(plan))
        problems = schema.validate_resolved_plan(document)
        names = [candidate["package"] for candidate in request_data["candidates"]]
        if problems:
            raise ReleasePathError(str(plan), problems[0])
        if (document.get("head") != request_data["head"]
                or _lookup(document, "release_scope.packages") != names
                or "release_comparison" in document):
            raise ReleasePathError(str(plan), "readiness requires the named release plan for the proposed commit")
        output = self._run("ready", "--request", str(request), "--plan", str(plan))
        if output.returncode != 0:
            self._refuse(output, "ready")
        document = load_json(output.stdout, source="release readiness")
        if req_sha(document, "head") != request_data["head"] or req_int(document, "repository_id") != CANONICAL_REPOSITORY_ID:
            raise ReleasePathError("release readiness", "decision names a different repository or head")
        _append_summary("### Release readiness\n\n" + "\n".join(
            f"- {row['package']} / {row['environment']}: {row['state']}"
            for row in document["environments"]
        ) + "\n")
        return _one_of(document.get("verdict"), "release readiness.verdict", ("ready", "not-ready", "nothing-to-release")) == "ready"

    def plan_generation(self) -> int:
        """The resolved-plan generation canonical main's activation selects
        for this trusted client (`evidence-client activation`).

        Only an `active` decision selects the reporting generation
        (`schema.REPORTING_PLAN_SCHEMA_VERSION`); a `legacy` one keeps the
        default (`schema.RESOLVED_PLAN_SCHEMA_VERSION`).

        ## Errors

        Raises [`ReleasePathError`] when the decision withholds evidence
        credit (`refused`), or when the client cannot answer (it predates
        `activation`, is absent, or prints no decision): readiness is read
        from evidence, so a release that cannot establish credit is refused
        rather than planned on the previous generation.
        """
        where = "evidence-client activation"
        try:
            result = self.runner.run([self.executable, "activation"], cwd=self.repo, env=self.env)
            decision = load_json(result.stdout, source=where) if result.returncode == 0 else None
        except (OSError, ReleasePathError):
            decision = None
        if not isinstance(decision, dict) or decision.get("state") not in ("legacy", "active", "refused") \
                or type(decision.get("credit")) is not bool:
            raise ReleasePathError(where, "printed no decision, so evidence credit cannot be established")
        if not decision["credit"]:
            raise ReleasePathError(where, f"withholds evidence credit ({decision['state']}, {decision.get('reason')})")
        import schema
        if decision["state"] == "active" and schema.is_version(
                decision.get("plan_generation"), schema.REPORTING_PLAN_SCHEMA_VERSION):
            return schema.REPORTING_PLAN_SCHEMA_VERSION
        return schema.RESOLVED_PLAN_SCHEMA_VERSION

    def require_live_r2(self, head: str) -> None:
        where = "evidence-client operator cutover"
        result = self.runner.run([self.executable, "operator", "cutover", "--output", "json"],
                                 cwd=self.repo, env=self.env)
        if result.returncode != 0:
            self._refuse(result, "operator cutover")
        reading = load_json(result.stdout, source=where)
        if (req_str(reading, "source"), req_str(reading, "authority"), req_sha(reading, "commit")) != ("canonical_main", "r2", head):
            raise ReleasePathError(where, "canonical main does not authorize R2 at this head")

    @staticmethod
    def _refuse(output: subprocess.CompletedProcess[str], operation: str) -> None:
        raise EvidenceClientError(f"evidence-client {operation}", _client_error(output), output.returncode)

    def prepared(self, tag: str) -> dict[str, Any] | None:
        completed = self._run("prepared", "--tag", tag)
        if completed.returncode != 0:
            self._refuse(completed, "prepared")
        value = load_json(completed.stdout, source=f"prepared release {tag}")
        if value is None:
            return None
        if req_str(value, "kind") != "release_manifest" or req_int(value, "schema_version") not in (1, 2):
            raise ReleasePathError(tag, "unsupported prepared release manifest")
        return value

    def publication_recorded(self, tag: str) -> bool:
        result = self._run("distribution-proof", "--tag", tag)
        decision = load_json(result.stdout, source=f"distribution proof {tag}")
        if req_str(decision, "tag") != tag:
            raise ReleasePathError(tag, "distribution proof names another tag")
        return result.returncode == 0 and req_str(decision, "state") == "proven"

    def authorize(self, request: Path, plan: Path, *, accepted_plan: Path | None = None) -> Authorization:
        arguments = ["authorize", "--request", str(request), "--plan", str(plan)]
        if accepted_plan is not None:
            arguments += ["--accepted-plan", str(accepted_plan)]
        completed = self._run(*arguments)
        authorization = parse_authorization(completed.stdout, source="evidence-client release authorize")
        proceeds = authorization.outcome in ("authorized", "nothing-to-release")
        if proceeds != (completed.returncode == 0):
            raise ReleasePathError("evidence-client release authorize",
                                   f"exited {completed.returncode} with outcome {authorization.outcome!r}")
        return authorization

    def record_result(self, tag: str) -> PublicationRecord:
        completed = self._run("record-result", "--tag", tag)
        record = parse_publication_record(completed.stdout, source="evidence-client release record-result")
        if (record.state in ("tagged", "published")) != (completed.returncode == 0):
            raise ReleasePathError("evidence-client release record-result",
                                   f"exited {completed.returncode} with state {record.state!r}")
        return record


def _client_error(completed: subprocess.CompletedProcess[str]) -> str:
    """The client's error envelope message, or its stderr."""
    try:
        envelope = json.loads(completed.stdout)
        return str(envelope["error"]["message"])
    except (ValueError, KeyError, TypeError):
        return completed.stderr.strip() or "no message"


def check_previous_release(runner: Runner, repo: Path, forge: Forge, candidate: Candidate, head: str) -> None:
    """The candidate's previous release tag still names the commit the
    authorization verified, and that commit is an ancestor of `head`. Called
    immediately before each tag operation: a moved or rewritten previous tag
    stops the batch."""
    if candidate.previous_tag is None:
        return
    where = f"tag {candidate.previous_tag}"
    target = forge.remote_tag_target(candidate.previous_tag)
    if target != candidate.previous_target:
        raise ReleasePathError(where, f"names {target}, but the release was authorized after {candidate.previous_target}")
    ancestry = runner.run(["git", "merge-base", "--is-ancestor", target, head], cwd=repo, env=_git_env())
    if ancestry.returncode == 1:
        raise ReleasePathError(where, f"{target} is not an ancestor of {head}; {candidate.tag} cannot follow it")
    if ancestry.returncode != 0:
        raise ReleasePathError(f"git merge-base --is-ancestor {target} {head}",
                               ancestry.stderr.strip() or f"exit {ancestry.returncode}")


def check_authorization(authorization: Authorization, candidates: Sequence[Candidate], *, head: str,
                        runner: Runner, repo: Path, forge: Forge) -> None:
    """Refuse an authorization that does not match this repository, `head`,
    the candidates computed from Git at `head`, or what the forge now shows.
    A refusal comes before any release command runs."""
    where = "release authorization"
    if authorization.repository_id != CANONICAL_REPOSITORY_ID:
        raise ReleasePathError(f"{where}.repository_id", f"is {authorization.repository_id}, not {CANONICAL_REPOSITORY_ID}")
    if authorization.outcome != "authorized":
        reasons = "; ".join(authorization.reasons) or "no reason given"
        raise ReleasePathError(f"{where}.outcome", f"is {authorization.outcome!r}: {reasons}")
    if authorization.head != head:
        raise ReleasePathError(f"{where}.head", f"is {authorization.head}, but the request is for {head}")
    present = runner.run(["git", "cat-file", "-e", f"{head}^{{commit}}"], cwd=repo, env=_git_env())
    if present.returncode != 0:
        raise ReleasePathError(f"{where}.head", f"{head} is not a commit in {repo}")
    if authorization.basis == "recovery":
        if authorization.main_tip is not None:
            raise ReleasePathError(f"{where}.main_tip", "is present, but a recovery never reads main's tip")
    elif authorization.main_tip != head:
        raise ReleasePathError(f"{where}.main_tip", f"is {authorization.main_tip}, but a {authorization.basis} "
                                                    f"authorization holds only at main's tip {head}")
    wanted = [(c.package, c.version, c.tag, c.previous_tag) for c in candidates]
    found = [(c.package, c.version, c.tag, c.previous_tag) for c in authorization.candidates]
    if found != wanted:
        raise ReleasePathError(f"{where}.candidates", f"authorize {found}, but the candidates at {head} are {wanted}")
    tagged = False
    for index, (entry, candidate) in enumerate(zip(authorization.candidates, candidates)):
        at = f"{where}.candidates[{index}]"
        if entry.previous_target != candidate.previous_target:
            raise ReleasePathError(f"{at}.previous_target",
                                   f"is {entry.previous_target}, but {candidate.previous_tag} names {candidate.previous_target}")
        if entry.state not in AUTHORIZED_STATES:
            raise ReleasePathError(f"{at}.state", f"is {entry.state!r}; only {sorted(AUTHORIZED_STATES)} are published")
        classify(candidate, forge, head)
        if candidate.error:
            raise ReleasePathError(at, candidate.error)
        if candidate.state != AUTHORIZED_STATES[entry.state]:
            raise ReleasePathError(f"{at}.state", f"is {entry.state!r}, but the forge now shows {candidate.tag} as "
                                                  f"{candidate.state}; authorize again")
        tagged = tagged or entry.state != "new"
        check_previous_release(runner, repo, forge, candidate, head)
    if authorization.basis == "recovery" and not tagged:
        raise ReleasePathError(f"{where}.basis", "is 'recovery', but no candidate's tag exists")


def check_publication_record(record: PublicationRecord, authorization: Authorization, tag: str) -> None:
    """A recorded result links this tag to the authorization's head and
    prepared manifest; a conflict or a result for anything else is refused."""
    where = f"publication result {tag}"
    if record.tag != tag:
        raise ReleasePathError(f"{where}.tag", f"is {record.tag!r}")
    if record.state == "conflict":
        raise ReleasePathError(where, f"conflict: {'; '.join(record.reasons) or 'no reason given'}")
    if record.head is not None and record.head != authorization.head:
        raise ReleasePathError(f"{where}.head", f"is {record.head}, but the release was authorized at {authorization.head}")
    if record.manifest is not None and record.manifest != authorization.manifest:
        raise ReleasePathError(f"{where}.manifest", "is not the authorization's prepared manifest")


# ---------------------------------------------------------------------------
# The calculation environment `update` runs release-plz in
# ---------------------------------------------------------------------------

# A version calculation checks out every package's last release commit in
# release-plz's own copy of the repository. Walking back from a commit that has
# `.gitattributes` to one that predates it leaves `scripts/init.ps1` (unchanged
# blob) in its CRLF form under no rule; the copy's stale stat cache then makes
# Git see it as modified, and the next checkout aborts. Supplying the
# repository's own PowerShell rule as a fallback attributes file keeps that rule
# in force at commits without `.gitattributes`; where `.gitattributes` exists it
# takes precedence, so current trees behave exactly as before. The rule must
# stay identical to the `.gitattributes` line (a contract test compares them).
CALCULATION_ATTRIBUTES = "*.ps1 text eol=crlf\n"


def append_git_config(base: dict[str, str], entries: Sequence[tuple[str, str]]) -> dict[str, str]:
    """`base` plus `entries` as process-scoped Git configuration
    (`GIT_CONFIG_COUNT`/`KEY_n`/`VALUE_n`), after any entries already there."""
    env = dict(base)
    count = int(env.get("GIT_CONFIG_COUNT", "0") or "0")
    for offset, (key, value) in enumerate(entries):
        env[f"GIT_CONFIG_KEY_{count + offset}"] = key
        env[f"GIT_CONFIG_VALUE_{count + offset}"] = value
    env["GIT_CONFIG_COUNT"] = str(count + len(entries))
    return env


def calculation_env(base: dict[str, str], *, attributes_dir: Path) -> dict[str, str]:
    """`base` with `CALCULATION_ATTRIBUTES` as `core.attributesFile`, written
    into `attributes_dir`, which must lie outside the checkout so the clean-tree
    checks still see every file release-plz writes. Only processes receiving
    this environment are affected: no checkout, `.gitattributes`, or Git
    configuration file changes."""
    path = attributes_dir / "release-calculation.gitattributes"
    path.write_text(CALCULATION_ATTRIBUTES, encoding="utf-8")
    return append_git_config(base, [("core.attributesFile", str(path))])


@contextmanager
def calculation_environment(base: dict[str, str]) -> Iterator[dict[str, str]]:
    """`calculation_env` in a temporary directory removed afterwards."""
    with tempfile.TemporaryDirectory(prefix="release-calculation-") as directory:
        yield calculation_env(base, attributes_dir=Path(directory))


# ---------------------------------------------------------------------------
# Automation identity and authentication for one release-plz process
# ---------------------------------------------------------------------------

# Reads the token from the release-plz process's own environment, so the token
# is never written to disk, a remote URL, or a command line.
_CREDENTIAL_HELPER = '!f() { test "$1" = get || exit 0; echo username=x-access-token; echo "password=${GIT_TOKEN}"; }; f'


def credential_env(base: dict[str, str], *, token: str) -> dict[str, str]:
    """`base` with Git HTTPS authentication by `token`, scoped to the processes
    that receive this environment. The workflow's default token is removed."""
    env = {key: value for key, value in base.items() if key not in {"GITHUB_TOKEN", "GH_TOKEN"}}
    # An empty value first resets any helper inherited from other config.
    env = append_git_config(env, [("credential.helper", ""), ("credential.helper", _CREDENTIAL_HELPER)])
    env.update(GIT_TOKEN=token, GIT_TERMINAL_PROMPT="0")
    return env


def automation_env(base: dict[str, str], *, token: str, bot_login: str, bot_id: int) -> dict[str, str]:
    """The environment for one release-plz process: the App token for its API
    calls (`GIT_TOKEN`) and Git pushes, and the App bot as author and
    committer. Nothing global is changed."""
    env = credential_env(base, token=token)
    email = f"{bot_id}+{bot_login}@users.noreply.github.com"
    env.update(
        GIT_AUTHOR_NAME=bot_login,
        GIT_AUTHOR_EMAIL=email,
        GIT_COMMITTER_NAME=bot_login,
        GIT_COMMITTER_EMAIL=email,
    )
    return env


# ---------------------------------------------------------------------------
# Publication
# ---------------------------------------------------------------------------


@dataclass
class PublicationResult:
    exit_status: int
    candidates: list[Candidate]
    failures: list[str] = field(default_factory=list)


def publish(
    *,
    runner: Runner,
    forge: Forge,
    repo: Path,
    workdir: Path,
    config: ReleaseConfig,
    candidates: list[Candidate],
    head_sha: str,
    authorization: Authorization,
    record: Callable[[str], PublicationRecord],
    env: dict[str, str],
    repository: str = CANONICAL_REPOSITORY,
    notes: dict[str, str] | None = None,
) -> PublicationResult:
    """Publish or recover every authorized candidate, one release-plz process
    each, from a fresh clone detached at `head_sha`, the request's head.

    Nothing runs unless `check_authorization` accepts `authorization` for
    `candidates` at `head_sha`. Every candidate is classified before any is touched, and
    re-checked, with its previous tag's ancestry, just before its own
    invocation. `record` (`release record-result`) runs after every
    release-plz invocation, whatever its exit, and for each already complete
    candidate, so a crash between a GitHub write and its record is reconciled
    on rerun. Complete candidates are otherwise skipped, so a rerun writes no
    tag or Release. The first failing exit status is preserved; a final
    inventory follows success or failure.
    """
    try:
        check_authorization(authorization, candidates, head=head_sha, runner=runner, repo=repo, forge=forge)
    except ReleasePathError as error:
        return PublicationResult(1, candidates, [f"refused before any mutation: {error}"])
    failures: list[str] = []
    inventory(candidates, forge, head_sha)
    refused = [candidate.error for candidate in candidates if candidate.error]
    if refused:
        return PublicationResult(1, candidates, [f"refused before any mutation: {reason}" for reason in refused])

    if notes is not None and authorization.basis != "recovery" and forge.main_tip() != head_sha:
        return PublicationResult(1, candidates, ["refused before any mutation: main moved after authorization"])
    status = 0
    for candidate in candidates:
        code = 0
        try:
            classify(candidate, forge, head_sha)
            if candidate.error:
                failures.append(candidate.error)
                status = 1
                break
            if candidate.state != COMPLETE:
                check_previous_release(runner, repo, forge, candidate, head_sha)
                code = _release_one(runner, repo, workdir, config, candidate, head_sha, env, repository,
                                    notes[candidate.package] if notes is not None else None)
        except ReleasePathError as error:
            failures.append(f"{candidate.package}: {error}")
            status = 1
            break
        if code != 0:
            failures.append(f"release-plz release for {candidate.package} exited {code}")
            status = code
        try:
            recorded = record(candidate.tag)
            check_publication_record(recorded, authorization, candidate.tag)
            if code == 0 and recorded.state != "published":
                raise ReleasePathError(f"publication result {candidate.tag}",
                                       f"is {recorded.state!r} after release-plz succeeded")
        except ReleasePathError as error:
            failures.append(f"{candidate.package}: {error}")
            status = status or 1
        if status != 0:
            break

    inventory(candidates, forge, head_sha)
    for candidate in candidates:
        if candidate.error:
            failures.append(candidate.error)
        elif candidate.state != COMPLETE and status == 0:
            failures.append(f"{candidate.tag} is {candidate.state} after publication")
    if failures and status == 0:
        status = 1
    return PublicationResult(status, candidates, failures)


def _release_one(
    runner: Runner,
    repo: Path,
    workdir: Path,
    config: ReleaseConfig,
    candidate: Candidate,
    head_sha: str,
    env: dict[str, str],
    repository: str,
    notes: str | None = None,
) -> int:
    recovery = candidate.state == RECOVERY
    target = workdir / candidate.package
    if target.exists():
        shutil.rmtree(target)
    target.mkdir(parents=True)
    clone = target / "clone"
    _git(runner, repo, "clone", "--quiet", "--no-checkout", str(repo), str(clone))
    _git(runner, clone, "remote", "set-url", "origin", f"https://github.com/{repository}.git")
    _git(runner, clone, "checkout", "--quiet", "--detach", head_sha)
    if _git(runner, clone, "rev-parse", "HEAD") != head_sha:
        raise ReleasePathError("publication clone", f"HEAD is not {head_sha}")
    if recovery:
        # Local only: release-plz skips a package whose tag it can see, before
        # it checks the Release. The remote tag is never deleted or moved.
        _git(runner, clone, "tag", "-d", candidate.tag)
    # Outside the clone, so the checkout release-plz inspects stays clean.
    config_path = target / "release-plz.toml"
    config_path.write_text(package_release_config(config, candidate.package, recovery=recovery), encoding="utf-8")
    command = [
        "release-plz", "release",
        "--config", str(config_path),
        "--manifest-path", str(clone / "Cargo.toml"),
        "--forge", "github",
        "--repo-url", f"https://github.com/{repository}",
        "--output", "json",
    ]
    if notes is not None:
        notes_path = target / "accepted-notes.md"
        notes_path.write_bytes(notes.encode("utf-8"))
        command += ["--release-notes-file", str(notes_path)]
    completed = runner.run(command, cwd=clone, env=env)
    sys.stdout.write(completed.stdout)
    sys.stderr.write(completed.stderr)
    return completed.returncode


def bootstrap_candidate(runner: Runner, repo: Path, head_sha: str, config: ReleaseConfig, forge: Forge) -> Candidate:
    """The bootstrap's one candidate at `head_sha`, classified `new`.

    The client must be release-enabled at the head, at exactly
    `BOOTSTRAP_TAG`'s version, with no release tag of its own anywhere and no
    Release: the bootstrap publishes the first release once, and a tag that
    already exists (at this head or any other) is refused rather than
    recovered."""
    if BOOTSTRAP_PACKAGE not in config.enabled:
        raise ReleasePathError(f"{head_sha}:release-plz.toml", f"does not release-enable {BOOTSTRAP_PACKAGE}")
    versions = workspace_versions(runner, repo, head_sha)
    if BOOTSTRAP_PACKAGE not in versions:
        raise ReleasePathError(f"{head_sha}:{BOOTSTRAP_PACKAGE}", "is release-enabled, but no workspace member declares it")
    version, manifest = versions[BOOTSTRAP_PACKAGE]
    tag = f"{BOOTSTRAP_PACKAGE}-v{version}"
    if tag != BOOTSTRAP_TAG:
        raise ReleasePathError(f"{head_sha}:{manifest}", f"declares version {version}; only {BOOTSTRAP_TAG} is bootstrapped")
    existing = forge.remote_tags(f"{BOOTSTRAP_PACKAGE}-v")
    if existing:
        raise ReleasePathError(f"tag {tag}", f"the client already has release tags {sorted(existing)}; "
                                             "the bootstrap publishes its first release once and never recovers or moves a tag")
    candidate = Candidate(package=BOOTSTRAP_PACKAGE, version=version, tag=tag, manifest=manifest)
    classify(candidate, forge, head_sha)
    if candidate.error:
        raise ReleasePathError(f"release {tag}", candidate.error)
    if candidate.state != NEW:
        raise ReleasePathError(f"release {tag}", f"is {candidate.state}; the bootstrap publishes only a new release")
    return candidate


def bootstrap_publish(*, runner: Runner, forge: Forge, repo: Path, workdir: Path, config: ReleaseConfig, head_sha: str,
                      env: dict[str, str], repository: str = CANONICAL_REPOSITORY) -> PublicationResult:
    """Publish `BOOTSTRAP_TAG` alone at `head_sha` with one release-plz
    process from a fresh clone, as `publish` releases each package, but with
    no evidence-client authorization or result record. Refused before any
    mutation unless `bootstrap_candidate` accepts the head."""
    try:
        candidate = bootstrap_candidate(runner, repo, head_sha, config, forge)
    except ReleasePathError as error:
        return PublicationResult(1, [], [f"refused before any mutation: {error}"])
    code = _release_one(runner, repo, workdir, config, candidate, head_sha, env, repository)
    failures = [f"release-plz release for {candidate.package} exited {code}"] if code != 0 else []
    inventory([candidate], forge, head_sha)
    if candidate.error:
        failures.append(candidate.error)
    elif candidate.state != COMPLETE:
        failures.append(f"{candidate.tag} is {candidate.state} after publication")
    return PublicationResult(code or (1 if failures else 0), [candidate], failures)


def render_inventory(title: str, candidates: list[Candidate], *, context: dict[str, str]) -> str:
    lines = [f"### {title}", ""]
    lines += [f"- {key}: `{value}`" for key, value in context.items()]
    lines += ["", "| Package | Tag | State | Remote tag target | Release |", "| --- | --- | --- | --- | --- |"]
    for candidate in candidates:
        state = candidate.state or f"ERROR: {candidate.error}"
        lines.append(
            f"| {candidate.package} | `{candidate.tag}` | {state} | "
            f"`{candidate.remote_tag_target or '-'}` | {candidate.release_url or '-'} |"
        )
    return "\n".join(lines) + "\n"


def calculation_report(runner: Runner, repo: Path) -> dict[str, Any]:
    """What a local `release-plz update` changed: version bumps by package,
    plus tracked edits and new non-ignored files. Any bump outside the approved
    set is an error."""
    changes = version_changes(runner, repo, "HEAD", None)
    unexpected = sorted(set(changes) - APPROVED_RELEASE_SET)
    tracked = _git_lines(runner, repo, "status", "--porcelain=v1", "--untracked-files=no")
    untracked = _git_lines(runner, repo, "ls-files", "--others", "--exclude-standard")
    return {
        "version_changes": {
            name: {"from": change.previous, "to": change.version, "manifest": change.manifest}
            for name, change in sorted(changes.items())
        },
        "unexpected_packages": unexpected,
        "proves_initial_release": set(changes) == APPROVED_RELEASE_SET,
        "tracked_changes": tracked,
        "untracked_not_ignored": untracked,
    }


# ---------------------------------------------------------------------------
# Command entry points
# ---------------------------------------------------------------------------


def _escape(text: str) -> str:
    """Workflow-command escaping, so event-derived text cannot start a second
    command or end an annotation early."""
    return text.replace("%", "%25").replace("\r", "%0D").replace("\n", "%0A")


def annotate(kind: str, title: str, message: str) -> None:
    print(f"::{kind} title={_escape(title).replace(':', '%3A').replace(',', '%2C')}::{_escape(message)}")


def _append_summary(text: str) -> None:
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a", encoding="utf-8") as handle:
            handle.write(text)
    sys.stdout.write(text)


def _forge(args: argparse.Namespace, env: dict[str, str], runner: Runner, token_var: str) -> GitHubForge:
    token = env.get(token_var) or None
    git_env = credential_env(_git_env(), token=token) if token else _git_env()
    return GitHubForge(repository=env.get("GITHUB_REPOSITORY", CANONICAL_REPOSITORY), token=token,
                       repo=args.repo.resolve(), runner=runner, git_env=git_env)


def _publication_context(head_sha: str, env: dict[str, str]) -> dict[str, str]:
    server = env.get("GITHUB_SERVER_URL", "https://github.com")
    return {
        "workflow run": f"{server}/{env.get('GITHUB_REPOSITORY', '')}/actions/runs/{env.get('GITHUB_RUN_ID', '?')} "
                        f"(attempt {env.get('GITHUB_RUN_ATTEMPT', '?')})",
        "authorized head (every tag's target)": head_sha,
        "recovery": "rerun publication with the same release request; the authorization keeps this head",
    }


def _config_at(runner: Runner, repo: Path, head_sha: str) -> ReleaseConfig:
    return load_release_config(_git(runner, repo, "show", f"{head_sha}:release-plz.toml"),
                               source=f"{head_sha}:release-plz.toml")


def _write_report(path: Path | None, payload: dict[str, Any]) -> None:
    if path is not None:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps(payload, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def parse_proposal(value: Any, pr: int) -> dict[str, Any]:
    where = "release proposal"
    keys = ("kind", "schema_version", "pr", "repository", "repository_id", "base",
            "base_tree", "initial_head", "branch", "bot_id", "packages")
    _exact(value, where, keys)
    if (req_str(value, "kind"), req_int(value, "schema_version")) != ("release-proposal", 1):
        raise ReleasePathError(where, "unsupported document kind or version")
    if (req_int(value, "pr"), req_int(value, "repository_id"), req_str(value, "repository")) != (
            pr, CANONICAL_REPOSITORY_ID, CANONICAL_REPOSITORY):
        raise ReleasePathError(where, "pull request or repository differs from the lookup")
    for key in ("base", "base_tree", "initial_head"):
        req_sha(value, key)
    _positive(value, where, "bot_id")
    names = _strings(value["packages"], f"{where}.packages")
    if not names or tuple(sorted(set(names))) != names:
        raise ReleasePathError(f"{where}.packages", "must be sorted, nonempty and distinct")
    if not _draft_branch(req_str(value, "branch"), value["base"]) or value["initial_head"] == value["base"]:
        raise ReleasePathError(where, "invalid draft branch or initial head")
    return value


def _draft_branch(branch: str, base: str) -> bool:
    return re.fullmatch(re.escape(PR_BRANCH_PREFIX + base) + r"-[1-9][0-9]*-[1-9][0-9]*", branch) is not None


def _parents(runner: Runner, repo: Path, oid: str) -> list[str]:
    return _git(runner, repo, "show", "-s", "--format=%P", oid).split()


def _trusted_pull(pull: dict[str, Any], login: str, bot: int) -> bool:
    return (
        _lookup(pull, "user.login") == login
        and type(_lookup(pull, "user.id")) is int
        and pull["user"]["id"] == bot
        and _lookup(pull, "user.type") == "Bot"
        and type(_lookup(pull, "base.repo.id")) is int
        and pull["base"]["repo"]["id"] == CANONICAL_REPOSITORY_ID
        and type(_lookup(pull, "head.repo.id")) is int
        and pull["head"]["repo"]["id"] == CANONICAL_REPOSITORY_ID
        and _lookup(pull, "base.ref") == "main"
    )


def _draft_report(path: Path) -> list[dict[str, Any]]:
    where = str(path)
    value = _exact(load_json(path.read_text(encoding="utf-8"), source=where), where, ("schema_version", "packages"))
    if req_int(value, "schema_version") != 1 or not isinstance(value["packages"], list):
        raise ReleasePathError(where, "expected a version 1 draft calculation with packages")
    packages = value["packages"]
    for index, package in enumerate(packages):
        here = f"{where}.packages[{index}]"
        _exact(package, here, ("name", "manifest", "changelog", "from", "to", "boundaries", "commits"))
        for field in ("name", "manifest", "changelog", "from", "to"):
            _within(here, req_str, package, field)
        if not _SEMVER.fullmatch(package["from"]) or not _SEMVER.fullmatch(package["to"]):
            raise ReleasePathError(here, "from and to must be SemVer")
        for field in ("manifest", "changelog"):
            _literal_path(package[field], f"{here}.{field}")
        for oid in _strings(package["boundaries"], f"{here}.boundaries"):
            req_sha({"boundary": oid}, "boundary")
        if not isinstance(package["commits"], list):
            raise ReleasePathError(f"{here}.commits", "must be a list")
        for commit in package["commits"]:
            _exact(commit, f"{here}.commits[]", ("oid", "paths"))
            _within(here, req_sha, commit, "oid")
            for source in _strings(commit["paths"], f"{here}.commits[].paths"):
                _literal_path(source, f"{here}.commits[].paths")
    names = [package["name"] for package in packages]
    if sorted(set(names)) != names:
        raise ReleasePathError(where, "package names must be sorted and distinct")
    return packages


def _literal_path(path: str, where: str) -> None:
    if path == ".":
        return
    if any(component in ("", ".", "..") for component in path.split("/")) or any(c in path for c in "\\:\0\n\r"):
        raise ReleasePathError(where, f"invalid repository path {path!r}")


def _guard(runner: Runner, repo: Path, executable: str, base: str, head: str) -> dict[str, Any]:
    result = runner.run([executable, "check", "--repo", str(repo), "--base", base, "--head", head], cwd=repo, env=_git_env())
    where = "release-guard"
    verdict = load_json(result.stdout, source=where)
    _exact(verdict, where, ("schema_version", "base", "base_tree", "head", "head_tree", "outcome", "packages", "paths", "violations"))
    trees = _git_lines(runner, repo, "rev-parse", f"{base}^{{tree}}", f"{head}^{{tree}}")
    if len(trees) != 2:
        raise ReleasePathError(where, "cannot resolve the compared trees")
    expected = (base, head, req_sha({"tree": trees[0]}, "tree"), req_sha({"tree": trees[1]}, "tree"))
    reported = tuple(req_sha(verdict, key) for key in ("base", "head", "base_tree", "head_tree"))
    if req_int(verdict, "schema_version") != 1 or reported != expected:
        raise ReleasePathError(where, "guard verdict does not bind the exact committed comparison")
    outcome = _one_of(verdict.get("outcome"), where, ("conforming", "rejected"))
    if result.returncode != (0 if outcome == "conforming" else 1):
        raise ReleasePathError(where, f"exit {result.returncode} disagrees with {outcome}")
    _strings(verdict["paths"], "release-guard.paths")
    if not isinstance(verdict["packages"], list) or not isinstance(verdict["violations"], list):
        raise ReleasePathError(where, "packages and violations must be lists")
    names = []
    for package in verdict["packages"]:
        _exact(package, where, ("name", "manifest", "changelog", "from", "to"))
        for key in package:
            req_str(package, key)
        for key in ("manifest", "changelog"):
            _literal_path(package[key], f"release-guard.{key}")
        names.append(package["name"])
    for violation in verdict["violations"]:
        _exact(violation, where, ("path", "code", "detail"))
        for key in ("code", "detail"):
            req_str(violation, key)
        if not isinstance(violation["path"], str):
            raise ReleasePathError(where, "violation path must be a string")
    if names != sorted(set(names)) or (outcome == "conforming" and (not names or verdict["violations"])):
        raise ReleasePathError(where, "guard reported inconsistent package selection or violations")
    return verdict


def _calculated_candidates(repo: Path, runner: Runner, forge: Forge, config: ReleaseConfig,
                           base: str, packages: list[dict[str, Any]]) -> list[Candidate]:
    versions = workspace_versions(runner, repo, base)
    candidates = []
    for p in packages:
        name, version, manifest = p["name"], p["to"], p["manifest"]
        if (name not in config.enabled or versions.get(name) != (p["from"], manifest)
                or _semver_key(version) <= _semver_key(p["from"])):
            raise ReleasePathError(f"calculation {name}", "package identity, eligibility or version does not match")
        tag = f"{name}-v{version}"
        tags = forge.remote_tags(f"{name}-v")
        if tag in tags or forge.release(tag).exists:
            raise ReleasePathError(tag, "calculated release tag or Release already exists")
        previous = previous_release_tag(name, version, tags)
        candidates.append(Candidate(name, version, tag, manifest, previous, tags.get(previous)))
    return candidates


_SECTION_KEYS = ("heading_start", "heading_end", "body_start", "body_end")


def _release_section(runner: Runner, checkout: Path, head: str, guard: str,
                     path: str, version: str, cache: dict[tuple[str, str, str], Any] | None = None,
                     ) -> tuple[bytes, dict[str, int]]:
    """The committed changelog bytes at `head` and the guard's offsets of the
    `version` section in them (the one changelog reader, `release-guard`).
    `cache` holds earlier answers for the same commit, path, and version;
    commits are immutable, so a cached answer is the same answer."""
    key = (head, path, version)
    if cache is not None and key in cache:
        return cache[key]
    data = runner.run_bytes(["git", "show", f"{head}:{path}"], cwd=checkout, env=_git_env())
    if data.returncode != 0:
        raise ReleasePathError(path, "cannot read the committed changelog")
    command = [guard, "changelog-section", "--repo", str(checkout), "--commit", head,
               "--path", path, "--version", version]
    result = runner.run(command, cwd=checkout, env=_git_env())
    if result.returncode != 0:
        raise ReleasePathError(path, "guard could not locate the release notes")
    section = load_json(result.stdout, source=path)
    _exact(section, path, ("schema_version", *_SECTION_KEYS))
    offsets = {key: req_int(section, key) for key in _SECTION_KEYS}
    if req_int(section, "schema_version") != 1 or not (
            0 <= offsets["heading_start"] <= offsets["heading_end"] <= offsets["body_start"]
            <= offsets["body_end"] <= len(data.stdout)):
        raise ReleasePathError(path, "guard returned invalid changelog offsets")
    if cache is not None:
        cache[key] = (data.stdout, offsets)
    return data.stdout, offsets


def _release_notes(runner: Runner, checkout: Path, head: str, guard: str,
                   path: str, version: str) -> tuple[bytes, int, int]:
    data, offsets = _release_section(runner, checkout, head, guard, path, version)
    return data, offsets["body_start"], offsets["body_end"]


#: `notes.ts`'s `FALLBACK_REASONS`: why the notes step kept release-plz's notes.
NOTES_FALLBACK_REASONS = (
    "no-key", "no-prompt", "no-history", "history-unavailable", "unsafe-input", "input-too-large",
    "provider-error", "timeout", "response-too-large", "unusable-response",
)
#: Reasons `draft-content` itself assigns: notes were not asked for, the notes
#: document was missing or malformed, or the spliced result failed validation.
DRAFT_FALLBACK_REASONS = ("not-requested", "notes-unavailable", "notes-rejected")
DRAFT_BODY_LIMIT = 60 * 1024
_FALLBACK_TEXT = {
    "not-requested": "notes were not requested",
    "notes-unavailable": "the notes step produced no usable result",
    "notes-rejected": "the drafted notes failed validation",
    "no-key": "no provider key",
    "no-prompt": "no release prompt at this commit",
    "no-history": "no committed changes to describe",
    "history-unavailable": "the package history could not be read",
    "unsafe-input": "the changes looked like they contain credentials",
    "input-too-large": "the changes were too large to send",
    "provider-error": "the provider returned an error",
    "timeout": "the provider timed out",
    "response-too-large": "the provider's reply was too large",
    "unusable-response": "the provider's reply was not usable notes",
}


def _report_identity(package: dict[str, Any]) -> dict[str, str]:
    return {key: package[key] for key in ("name", "manifest", "changelog", "from", "to")}


def _guarded_release(runner: Runner, checkout: Path, guard: str, base: str, commit: str,
                     packages: list[dict[str, Any]]) -> bool:
    """True when `commit` is a single conforming release edit of `base` for exactly the report's packages."""
    if _parents(runner, checkout, commit) != [base]:
        return False
    verdict = _guard(runner, checkout, guard, base, commit)
    return verdict["outcome"] == "conforming" and verdict["packages"] == [_report_identity(p) for p in packages]


def _draft_notes_document(path: Path, packages: list[dict[str, Any]]) -> dict[str, dict[str, Any]] | None:
    """`notes.ts draft`'s result keyed by package, or None when it is absent or
    malformed; a notes failure never stops the draft."""
    where = str(path)
    try:
        value = _exact(load_json(path.read_text(encoding="utf-8"), source=where), where, ("schema_version", "packages"))
        if req_int(value, "schema_version") != 1 or not isinstance(value["packages"], list):
            raise ReleasePathError(where, "expected a version 1 notes result")
        notes: dict[str, dict[str, Any]] = {}
        for entry in value["packages"]:
            source = _one_of(entry.get("source") if isinstance(entry, dict) else None, f"{where}.source", ("ai", "deterministic"))
            if source == "ai":
                _exact(entry, where, ("name", "source", "notes", "bump"))
                req_str(entry, "notes")
                _one_of(entry["bump"], f"{where}.bump", ("patch", "minor", "major"))
            else:
                _exact(entry, where, ("name", "source", "reason"))
                _one_of(entry["reason"], f"{where}.reason", NOTES_FALLBACK_REASONS)
            notes[req_str(entry, "name")] = entry
        if [entry["name"] for entry in value["packages"]] != [p["name"] for p in packages]:
            raise ReleasePathError(where, "notes name a different package set than the calculation")
        return notes
    except (OSError, UnicodeDecodeError, ReleasePathError) as error:
        annotate("warning", "release notes", f"keeping release-plz notes: {error}")
        return None


def _changed_paths(runner: Runner, checkout: Path) -> set[str]:
    status = runner.run_bytes(["git", "status", "--porcelain=v1", "-z", "--untracked-files=all"],
                              cwd=checkout, env=_git_env())
    if status.returncode != 0:
        raise ReleasePathError(str(checkout), "cannot read the calculation checkout's status")
    return {entry[3:].decode("utf-8", "surrogateescape") for entry in status.stdout.split(b"\0") if entry}


def _restore(runner: Runner, checkout: Path, commit: str) -> None:
    _git(runner, checkout, "reset", "--quiet", "--hard", commit)
    _git(runner, checkout, "clean", "--quiet", "-fd")


def _apply_notes(runner: Runner, checkout: Path, base: str, deterministic: str, guard: str,
                 packages: list[dict[str, Any]], notes: dict[str, dict[str, Any]] | None,
                 sections: dict[tuple[str, str, str], Any],
                 ) -> tuple[str, dict[str, dict[str, Any]]]:
    """Commit the spliced notes over the deterministic commit when every byte
    is the validated splice and the result still guards; otherwise restore the
    deterministic sections. Returns the final commit and each package's source."""
    if notes is None:
        _restore(runner, checkout, deterministic)
        return deterministic, {p["name"]: {"source": "deterministic", "reason": "notes-unavailable"} for p in packages}
    sources = {name: ({"source": "ai", "bump": entry["bump"]} if entry["source"] == "ai"
                      else {"source": "deterministic", "reason": entry["reason"]})
               for name, entry in notes.items()}
    drafted = [p for p in packages if sources[p["name"]]["source"] == "ai"]
    expected: dict[str, bytes] = {}
    for package in drafted:
        data, offsets = _release_section(runner, checkout, deterministic, guard, package["changelog"], package["to"],
                                         sections)
        text = notes[package["name"]]["notes"]
        expected[package["changelog"]] = (data[:offsets["body_start"]] + f"\n{text}\n\n".encode()
                                          + data[offsets["body_end"]:])

    def rejected() -> tuple[str, dict[str, dict[str, Any]]]:
        _restore(runner, checkout, deterministic)
        for package in drafted:
            sources[package["name"]] = {"source": "deterministic", "reason": "notes-rejected"}
        annotate("warning", "release notes", "drafted notes failed validation; keeping release-plz notes")
        return deterministic, sources

    if not drafted:
        if _changed_paths(runner, checkout):
            _restore(runner, checkout, deterministic)
        return deterministic, sources
    if _changed_paths(runner, checkout) != set(expected) or any(
            (checkout / path).read_bytes() != data for path, data in expected.items()):
        return rejected()
    _git(runner, checkout, "add", "--all")
    _git(runner, checkout, "-c", "commit.gpgsign=false", "-c", "core.hooksPath=.git/no-hooks",
         "commit", "--amend", "--quiet", "--no-edit", "--no-gpg-sign",
         env={**_git_env(), "GIT_COMMITTER_NAME": "Release calculation",
              "GIT_COMMITTER_EMAIL": "release@users.noreply.github.com"})
    final = _git(runner, checkout, "rev-parse", "HEAD")
    if not _guarded_release(runner, checkout, guard, base, final, packages):
        return rejected()
    for package in drafted:
        data, offsets = _release_section(runner, checkout, final, guard, package["changelog"], package["to"], sections)
        if data != expected[package["changelog"]]:
            return rejected()
    return final, sources


def _draft_body(head: str, packages: list[dict[str, Any]], copies: dict[str, str]) -> str:
    """The PR description: what changes, where the notes came from, and a copy
    of each section's prose. It only mirrors the changelogs; publication reads
    the changelog at the accepted commit, never this text."""
    lines = []
    for package in packages:
        link = (f"https://github.com/{CANONICAL_REPOSITORY}/blob/{head}/"
                + urllib.parse.quote(package["changelog"], safe="/"))
        if package["source"] == "ai":
            detail = f"AI-drafted notes, suggested {package['bump']} bump"
        else:
            detail = f"release-plz notes ({_FALLBACK_TEXT[package['reason']]})"
        lines.append(f"- `{package['name']}` `{package['from']}` → `{package['to']}`: {detail} ([changelog]({link}))")
    body = ("Review the proposed versions and changelog sections before merging. The changelog sections are "
            "published as the release notes; editing this description changes nothing that is released. "
            "The suggested bump is advice; only the versions in the manifests are released.\n\n"
            + "\n".join(lines))
    omitted: list[str] = []
    for package in packages:
        addition = f"\n\n### {package['name']}\n\n{copies[package['name']]}"
        tail = "\n\nNotes omitted here for length: " + ", ".join(f"`{name}`" for name in [*omitted, package["name"]]) \
            + ". Read them in the linked changelogs."
        if omitted or len((body + addition + tail).encode()) > DRAFT_BODY_LIMIT:
            omitted.append(package["name"])
            continue
        body += addition
    if omitted:
        body += "\n\nNotes omitted here for length: " + ", ".join(f"`{name}`" for name in omitted) \
            + ". Read them in the linked changelogs."
    return body + "\n"


def draft_content(runner: Runner, checkout: Path, base: str, guard: str, report: Path,
                  notes_path: Path | None) -> dict[str, Any]:
    """Validate the calculation checkout's deterministic release commit against
    H and describe it; with `notes_path`, first apply `notes.ts`'s spliced notes."""
    packages = _draft_report(report)
    sections: dict[tuple[str, str, str], Any] = {}
    deterministic = _git(runner, checkout, "rev-parse", "HEAD")
    if not packages:
        if deterministic != base or _changed_paths(runner, checkout):
            raise ReleasePathError("release calculation", "changed files without selecting a package")
        return {"schema_version": 1, "base": base, "head": base, "packages": [], "body": ""}
    if not _guarded_release(runner, checkout, guard, base, deterministic, packages):
        raise ReleasePathError("release calculation", "guard rejected the edit or selected a different release set")
    if notes_path is None:
        if _changed_paths(runner, checkout):
            raise ReleasePathError("release calculation", "the calculation checkout has uncommitted changes")
        head, sources = deterministic, {p["name"]: {"source": "deterministic", "reason": "not-requested"} for p in packages}
    else:
        head, sources = _apply_notes(runner, checkout, base, deterministic, guard, packages,
                                     _draft_notes_document(notes_path, packages), sections)
    described, copies = [], {}
    for package in packages:
        data, offsets = _release_section(runner, checkout, head, guard, package["changelog"], package["to"], sections)
        copies[package["name"]] = data[offsets["body_start"]:offsets["body_end"]].decode("utf-8").strip()
        described.append({**_report_identity(package), **sources[package["name"]], "section": offsets})
    return {"schema_version": 1, "base": base, "head": head, "packages": described,
            "body": _draft_body(head, described, copies)}


def _command_draft_content(args: argparse.Namespace, env: dict[str, str], runner: Runner) -> int:
    content = draft_content(runner, args.repo.resolve(), req_sha({"head": args.head}, "head"), args.release_guard,
                            args.report, args.notes)
    _write_report(args.output, content)
    for package in content["packages"]:
        print(f"{package['name']} {package['from']} -> {package['to']}: {package['source']} notes"
              + (f" ({package['reason']})" if "reason" in package else ""))
    return 0


def _command_draft_calculate(args: argparse.Namespace, env: dict[str, str], runner: Runner) -> int:
    """Run the draft-report calculation at H in a fresh clone and commit its
    edit as the deterministic release commit; `draft-content` proves it."""
    repo = args.repo.resolve()
    head = req_sha({"head": args.head}, "head")
    forge = _forge(args, env, runner, "GITHUB_TOKEN")
    if forge.main_tip() != head:
        raise ReleasePathError("release calculation", "main moved before calculation")
    work = args.workdir.resolve()
    work.mkdir(parents=True, exist_ok=True)
    checkout, report = work / "checkout", work / "calculation.json"
    if checkout.exists() or report.exists():
        raise ReleasePathError(str(work), "calculation requires a fresh work directory")
    _git(runner, repo, "clone", "--quiet", "--no-checkout", str(repo), str(checkout))
    _git(runner, checkout, "remote", "set-url", "origin", f"https://github.com/{CANONICAL_REPOSITORY}.git")
    _git(runner, checkout, "checkout", "--quiet", "-b", "release-calculation", head)
    calculation_env = {key: value for key, value in env.items() if not (
        key.startswith(("EVIDENCE_R2_", "GIT_CONFIG_", "RELEASE_APP_"))
        or key in {"GITHUB_TOKEN", "GH_TOKEN", "GIT_TOKEN", "ZAI_API_KEY"})}
    with calculation_environment(calculation_env) as calculation:
        result = runner.run(["release-plz", "update", "--config", "release-plz.toml",
                             "--release-draft-report", str(report)], cwd=checkout, env=calculation)
    if result.returncode != 0:
        raise ReleasePathError("release-plz update", result.stderr.strip() or f"exit {result.returncode}")
    packages = _draft_report(report)
    candidates = _calculated_candidates(repo, runner, forge, _config_at(runner, repo, head), head, packages)
    _write_report(work / "request.json", release_request(head, candidates))
    _write_report(work / "packages.json", release_packages(candidates))
    if not candidates:
        if _git(runner, checkout, "status", "--porcelain"):
            raise ReleasePathError("release-plz update", "changed files without selecting a package")
        return 0
    _git(runner, checkout, "add", "--all")
    _git(runner, checkout, "-c", "user.name=Release calculation", "-c", "user.email=release@users.noreply.github.com",
         "-c", "commit.gpgsign=false", "-c", "core.hooksPath=.git/no-hooks", "commit", "--quiet", "-m", "chore(release): propose versions")
    draft = _git(runner, checkout, "rev-parse", "HEAD")
    if not _guarded_release(runner, checkout, args.release_guard, head, draft, packages):
        raise ReleasePathError("release calculation", "guard rejected the edit or selected a different release set")
    return 0


def maintain_drafts(forge: GitHubForge, client: EvidenceClientRunner, head: str, login: str, bot: int,
                    exact_branch: str | None = None, exact_head: str | None = None) -> dict[str, Any] | None:
    """Keep an already recorded H draft and preserve any author edits."""
    found = None
    for pull in forge.pulls("pulls", "&state=open&base=main"):
        if not _trusted_pull(pull, login, bot):
            continue
        number = _positive(pull, "pull listing", "number")
        pull = forge.pull(number)
        if not _trusted_pull(pull, login, bot) or req_str(pull, "state") != "open":
            continue
        branch = req_str(pull, "head.ref")
        match = re.fullmatch(re.escape(PR_BRANCH_PREFIX) + r"([0-9a-f]{40})-[1-9][0-9]*-[1-9][0-9]*", branch)
        if not match:
            continue
        proposal = client.proposal(number)
        if proposal is not None and (proposal["branch"] != branch or proposal["bot_id"] != bot):
            raise ReleasePathError(f"PR {number}", "proposal disagrees with the live App and branch")
        if proposal is not None and proposal["base"] == head:
            if found is not None:
                raise ReleasePathError("release drafts", "multiple proposals already exist for the same commit")
            found = pull
        elif proposal is None and branch == exact_branch and req_sha(pull, "head.sha") == exact_head:
            if found is not None:
                raise ReleasePathError("release drafts", "multiple proposals already exist for the same commit")
            found = pull
        elif proposal is not None or req_bool(pull, "draft"):
            if forge.main_tip() != head:
                raise ReleasePathError("release drafts", "main moved during draft maintenance")
            forge.close_draft(number)
    return found


def _command_propose(args: argparse.Namespace, env: dict[str, str], runner: Runner) -> int:
    repo = args.repo.resolve()
    work = args.workdir.resolve()
    token = env.get("GIT_TOKEN")
    if not token or env.get("GITHUB_REPOSITORY") != CANONICAL_REPOSITORY:
        raise ReleasePathError("release proposal", "a canonical release App installation token is required")
    head = req_sha({"head": args.head}, "head")
    login = _bot_login(env)
    forge = _forge(args, env, runner, "GIT_TOKEN")
    client = EvidenceClientRunner(runner, args.evidence_client, repo=repo, env=env)
    client.require_live_r2(head)
    if forge.main_tip() != head:
        raise ReleasePathError("release proposal", "main moved before proposal maintenance")
    bot = forge.user_id(login)
    checkout = work / "checkout"
    draft = _git(runner, checkout, "rev-parse", "HEAD")
    run_id = _positive({ "id": int(env.get("GITHUB_RUN_ID", "0")) }, "release proposal", "id")
    attempt = _positive({ "attempt": int(env.get("GITHUB_RUN_ATTEMPT", "0")) }, "release proposal", "attempt")
    branch = f"{PR_BRANCH_PREFIX}{head}-{run_id}-{attempt}"
    existing = maintain_drafts(forge, client, head, login, bot, branch, draft)
    already_recorded = existing is not None and client.proposal(req_int(existing, "number")) is not None
    request_path = work / "request.json"
    request = parse_release_request(request_path.read_text(encoding="utf-8"))
    if request["head"] != head:
        raise ReleasePathError("release request", "calculation does not bind the proposed base")
    if not request["candidates"]:
        client.ready(request_path, args.plan)
        return 0
    content = load_json((work / "content.json").read_text(encoding="utf-8"), source="draft content")
    if req_sha(content, "base") != head or req_sha(content, "head") != draft:
        raise ReleasePathError("draft content", "the description does not describe the checked-out draft")
    body = req_str(content, "body")
    verdict = _guard(runner, checkout, args.release_guard, head, draft)
    candidates = {item["package"]: item["version"] for item in request["candidates"]}
    if (_parents(runner, checkout, draft) != [head] or verdict["outcome"] != "conforming"
            or candidates != {p["name"]: p["to"] for p in verdict["packages"]}):
        raise ReleasePathError("release proposal", "calculation does not match the release request")
    if not client.ready(request_path, args.plan) or already_recorded:
        return 0
    if forge.main_tip() != head:
        raise ReleasePathError("release proposal", "main moved after readiness evaluation")
    if existing is None:
        ref = f"refs/heads/{branch}"
        remote = _git(runner, checkout, "ls-remote", "--refs", "origin", ref, env=forge.git_env)
        if not remote:
            _git(runner, checkout, "push", f"--force-with-lease={ref}:", "origin", f"{draft}:{ref}", env=forge.git_env)
        elif remote.split() != [draft, ref]:
            raise ReleasePathError("release proposal", "proposal branch already points somewhere else")
        if forge.main_tip() != head:
            raise ReleasePathError("release proposal", "main moved before opening the draft")
        try:
            existing = forge.open_draft(branch, "Release proposed package versions", body)
        except ReleasePathError:
            existing = maintain_drafts(forge, client, head, login, bot, branch, draft)
            if existing is None:
                raise
    number = _positive(existing, "draft", "number")
    if (not _trusted_pull(existing, login, bot) or req_str(existing, "head.ref") != branch
            or req_sha(existing, "head.sha") != draft or not req_bool(existing, "draft")):
        raise ReleasePathError("release proposal", "GitHub returned a different pull request")
    document = {"schema_version": 1, "kind": "release-proposal", "repository_id": CANONICAL_REPOSITORY_ID,
                "repository": CANONICAL_REPOSITORY, "pr": number, "base": head, "base_tree": verdict["base_tree"],
                "initial_head": draft, "branch": branch, "bot_id": bot, "packages": sorted(candidates)}
    client.put_proposal(document)
    # A merge that landed while the draft was opened makes H stale. The draft
    # was opened and recorded by this run, so its provenance is verified; the
    # next run at the new tip calculates afresh.
    if forge.main_tip() != head:
        forge.close_draft(number)
        annotate("notice", "release proposal", f"main moved after opening PR {number}; closed it as stale")
    return 0


def _request_candidates(runner: Runner, repo: Path, forge: Forge, request: dict[str, Any]) -> list[Candidate]:
    head = request["head"]
    versions = workspace_versions(runner, repo, head)
    candidates = []
    for item in request["candidates"]:
        name, version, tag = item["package"], item["version"], item["tag"]
        if name not in versions or versions[name][0] != version:
            raise ReleasePathError(name, "requested version differs from the accepted manifest")
        previous = item.get("previous_tag")
        candidates.append(Candidate(name, version, tag, versions[name][1], previous,
                                    forge.remote_tag_target(previous) if previous else None))
    return candidates


def _accepted_request(forge: Forge, head: str, verdict: dict[str, Any]) -> list[Candidate]:
    candidates = []
    for package in verdict["packages"]:
        name, version = package["name"], package["to"]
        tags = forge.remote_tags(f"{name}-v")
        tag = f"{name}-v{version}"
        if tag in tags and tags[tag] != head:
            raise ReleasePathError(tag, "existing tag targets a different commit")
        previous = previous_release_tag(name, version, tags)
        candidates.append(Candidate(name, version, tag, package["manifest"], previous, tags.get(previous)))
    return candidates


def _recovery_request(runner: Runner, repo: Path, forge: GitHubForge,
                      client: EvidenceClientRunner, enabled: frozenset[str]) -> dict[str, Any] | None:
    pending: dict[str, dict[str, Any]] = {}
    seen = set()
    for name in sorted(enabled):
        prefix = f"{name}-v"
        tags = forge.remote_tags(prefix)
        tagged = [tag for tag in tags if tag.startswith(prefix) and _SEMVER.fullmatch(tag[len(prefix):])]
        if not tagged:
            continue
        latest = max(tagged, key=lambda tag: _semver_key(tag[len(prefix):]))
        if latest in seen:
            continue
        manifest = client.prepared(latest)
        if manifest is None:
            continue
        head = req_sha(manifest, "head")
        batch = manifest["batch"]
        candidates = [entry["candidate"] for entry in batch]
        if not any(item["tag"] == latest for item in candidates):
            raise ReleasePathError(latest, "prepared release does not include its lookup tag")
        request = parse_release_request(json.dumps({"kind": "release_request", "schema_version": 1,
            "repository_id": CANONICAL_REPOSITORY_ID, "head": head,
            "candidates": sorted(candidates, key=lambda item: item["package"])}))
        seen.update(item["tag"] for item in candidates)
        entries = _request_candidates(runner, repo, forge, request)
        if any(classify(candidate, forge, head).state != COMPLETE for candidate in entries) or (
            manifest.get("approval") and not all(client.publication_recorded(c.tag) for c in entries)
        ):
            pending[manifest["lead_tag"]] = request
    if len(pending) > 1:
        raise ReleasePathError("pending releases", "multiple in-flight batches need recovery")
    return next(iter(pending.values()), None)


def _run_planner(runner: Runner, source: Path, checkout: Path, *argv: str,
                 generation: int | None = None) -> dict[str, Any]:
    """Main's trusted planner (`ci-planner select`) over `checkout`, at the
    plan `generation` the activation selects; the planner's default (`None`,
    or `schema.RESOLVED_PLAN_SCHEMA_VERSION` itself) is passed as no flag at
    all. It runs through main's launcher, which executes the pinned binary
    `BISCUIT_CI_PLANNER` names (the release workflow installs it) and builds
    `source`'s planner only on a host that names none."""
    import schema
    clean = {key: value for key, value in _git_env().items() if not (
        key.startswith(("EVIDENCE_R2_", "GIT_CONFIG_", "RELEASE_APP_"))
        or key in {"GITHUB_TOKEN", "GH_TOKEN", "GIT_TOKEN", "ZAI_API_KEY"})}
    default = generation is None or generation == schema.RESOLVED_PLAN_SCHEMA_VERSION
    selected = [] if default else ["--plan-generation", str(generation)]
    command = ["bash", str(source / "scripts/ci/ci-planner.sh"), "calc", "select", "--repo", str(checkout),
               "--resolved-plan", *selected, *argv]
    result = runner.run(command, cwd=source, env=clean)
    if result.returncode != 0:
        raise ReleasePathError("ci planner", result.stderr.strip() or f"exit {result.returncode}")
    return load_json(result.stdout, source="ci planner")


def _compare_plan(runner: Runner, repo: Path, client: EvidenceClientRunner, head: str, guard: str,
                  directory: Path, generation: int | None = None) -> tuple[dict[str, Any], Path | None]:
    comparison = client.comparison(head)
    if comparison["outcome"] != "verified":
        return comparison, None
    source = Path(__file__).resolve().parents[2]
    compare_file = directory / "comparison.json"
    accepted_plan = directory / "accepted-plan.json"
    _write_report(compare_file, comparison)
    plan = _run_planner(runner, source, repo, "--event", "push", "--base", comparison["base"],
                        "--head", head, "--release-comparison", str(compare_file),
                        "--release-guard", guard, "--plan-out", str(accepted_plan), generation=generation)
    verdict = req_object(plan, "release_comparison")
    return verdict, accepted_plan


def _ready_plan(runner: Runner, repo: Path, work: Path, head: str, generation: int | None = None) -> None:
    source = Path(__file__).resolve().parents[2]
    with tempfile.TemporaryDirectory(prefix="release-plan-") as temporary:
        checkout = Path(temporary) / "checkout"
        _git(runner, repo, "clone", "--quiet", "--no-checkout", str(repo), str(checkout))
        _git(runner, checkout, "checkout", "--quiet", "--detach", head)
        _run_planner(runner, source, checkout, "--head", head,
                     "--release-packages-file", str(work / "packages.json"),
                     "--plan-out", str(work / "release-plan.json"), generation=generation)


def _command_admit(args: argparse.Namespace, env: dict[str, str], runner: Runner) -> int:
    repo, work = args.repo.resolve(), args.workdir.resolve()
    work.mkdir(parents=True, exist_ok=True)
    head = req_sha({"head": args.head}, "head")
    forge = _forge(args, env, runner, "GITHUB_TOKEN")
    client = EvidenceClientRunner(runner, args.evidence_client, repo=repo, env=env)
    if forge.main_tip() != head:
        raise ReleasePathError("release admission", "main moved before admission")
    # One activation reading decides every plan this admission resolves.
    generation = client.plan_generation()
    recovery = _recovery_request(runner, repo, forge, client, _config_at(runner, repo, head).enabled)
    if recovery is not None:
        _write_report(work / "request.json", recovery)
        names = [item["package"] for item in recovery["candidates"]]
        _write_report(work / "packages.json", {"kind": "release_packages", "schema_version": 1, "packages": names})
        _ready_plan(runner, repo, work, recovery["head"], generation)
        _write_report(work / "admission.json", {"mode": "recover", "head": recovery["head"]})
        return 0

    _bot_login(env)
    result, _ = _compare_plan(runner, repo, client, head, args.release_guard, work, generation)
    if result["outcome"] == "ordinary":
        _write_report(work / "admission.json", {"mode": "draft", "head": head})
        return 0
    if result["outcome"] != "conforming":
        _write_report(work / "admission.json", {"mode": "refused", "head": head, "reason": result["reason"]})
        annotate("error", "release admission", result["reason"])
        return 1
    candidates = _accepted_request(forge, head, result["verdict"])
    _write_report(work / "request.json", release_request(head, candidates))
    _write_report(work / "packages.json", release_packages(candidates))
    _ready_plan(runner, repo, work, result["base"], generation)
    _write_report(work / "admission.json", {"mode": "publish", "head": head})
    return 0


def _command_request(args: argparse.Namespace, env: dict[str, str], runner: Runner) -> int:
    repo = args.repo.resolve()
    forge = _forge(args, env, runner, args.token_env)
    candidates = publication_candidates(runner, repo, args.head_sha, _config_at(runner, repo, args.head_sha), forge)
    _write_report(args.request_out, release_request(args.head_sha, candidates))
    _write_report(args.packages_out, release_packages(candidates))
    lines = ["### Release request", "", f"- head: `{args.head_sha}`"]
    lines += [f"- `{c.tag}` (after `{c.previous_tag or 'no earlier release'}`)" for c in candidates]
    if not candidates:
        lines.append("- no release-enabled package has an untagged version: nothing to release")
    _append_summary("\n".join(lines) + "\n")
    return 0


def _command_inventory(args: argparse.Namespace, env: dict[str, str], runner: Runner) -> int:
    repo = args.repo.resolve()
    forge = _forge(args, env, runner, args.token_env)
    candidates = publication_candidates(runner, repo, args.head_sha, _config_at(runner, repo, args.head_sha), forge)
    inventory(candidates, forge, args.head_sha)
    context = _publication_context(args.head_sha, env)
    _write_report(args.output, {"context": context, "candidates": [c.as_dict() for c in candidates]})
    _append_summary(render_inventory(args.title, candidates, context=context))
    errors = [candidate.error for candidate in candidates if candidate.error]
    for error in errors:
        annotate("error", "release inventory", error)
    return 1 if errors else 0


def _bot_login(env: dict[str, str]) -> str:
    """The App bot login a release-plz process commits as. Refused before any
    API request, so an empty login never becomes a `GET /users/` lookup."""
    login = env.get("RELEASE_APP_BOT_LOGIN", "").strip()
    if not login:
        raise ReleasePathError(
            "RELEASE_APP_BOT_LOGIN",
            "repository variable is not set; set it to the release App's bot login, "
            "including the [bot] suffix (see docs/releases.md)",
        )
    return login


def _command_publish(args: argparse.Namespace, env: dict[str, str], runner: Runner) -> int:
    repo = args.repo.resolve()
    token = env.get("GIT_TOKEN", "")
    if not token:
        raise ReleasePathError("GIT_TOKEN", "the App installation token is missing")
    login = _bot_login(env)
    try:
        request_text = args.request.read_text(encoding="utf-8")
    except OSError as error:
        raise ReleasePathError(str(args.request), f"cannot read the release request: {error}") from None
    request = parse_release_request(request_text, source=str(args.request))
    head_sha = request["head"]
    config = _config_at(runner, repo, head_sha)
    forge = _forge(args, env, runner, "GIT_TOKEN")
    if args.release_guard:
        candidates = _request_candidates(runner, repo, forge, request)
    else:
        candidates = publication_candidates(runner, repo, head_sha, config, forge)
    if release_request(head_sha, candidates) != request:
        raise ReleasePathError(str(args.request), f"does not name the release candidates at {head_sha}; write it again")
    context = _publication_context(head_sha, env)
    if not candidates:
        _append_summary(render_inventory("Release publication inventory", candidates, context=context))
        return 0
    # The App token lets the client see draft Releases, which a read token cannot.
    client = EvidenceClientRunner(runner, args.evidence_client, repo=repo,
                                  env={**env, "GITHUB_TOKEN": token, "GH_TOKEN": token})
    notes = None
    if args.release_guard:
        with tempfile.TemporaryDirectory(prefix="release-approval-") as temporary:
            accepted = None
            compared = None
            if args.reviewed:
                if forge.main_tip() != head_sha:
                    raise ReleasePathError("release authorization", "main moved before the accepted comparison")
                compared, accepted = _compare_plan(runner, repo, client, head_sha, args.release_guard,
                                                   Path(temporary), client.plan_generation())
                if compared["outcome"] != "conforming" or accepted is None:
                    raise ReleasePathError("release authorization", "accepted comparison is no longer conforming")
                checked = _accepted_request(forge, head_sha, compared["verdict"])
                if release_request(head_sha, checked) != request:
                    raise ReleasePathError("release authorization", "accepted packages, version or previous tags changed")
            else:
                prepared = next((manifest for manifest in (client.prepared(c.tag) for c in candidates) if manifest), None)
                if prepared is not None and prepared.get("approval"):
                    compared = {"verdict": _guard(runner, repo, args.release_guard, prepared["approval"]["base"], head_sha)}
                    if compared["verdict"]["outcome"] != "conforming":
                        raise ReleasePathError("release recovery", "stored comparison no longer conforms")
            if compared is not None:
                notes = {}
                for package in compared["verdict"]["packages"]:
                    data, start, end = _release_notes(runner, repo, head_sha, args.release_guard,
                                                      package["changelog"], package["to"])
                    notes[package["name"]] = data[start:end].decode("utf-8").strip()
                if set(notes) != {candidate.package for candidate in candidates}:
                    raise ReleasePathError("release notes", "accepted changelogs and publication set differ")
            authorization = client.authorize(args.request, args.plan, accepted_plan=accepted)
    else:
        authorization = client.authorize(args.request, args.plan)
    executor_env = {key: value for key, value in env.items() if not key.startswith("EVIDENCE_R2_")}
    release_env = automation_env(executor_env, token=token, bot_login=login, bot_id=forge.user_id(login))
    args.workdir.mkdir(parents=True, exist_ok=True)
    result = publish(runner=runner, forge=forge, repo=repo, workdir=args.workdir, config=config,
                     candidates=candidates, head_sha=head_sha, authorization=authorization, record=client.record_result,
                     env=release_env, repository=env.get("GITHUB_REPOSITORY", CANONICAL_REPOSITORY), notes=notes)
    _write_report(args.output, {"context": context, "exit_status": result.exit_status, "failures": result.failures,
                                "authorization": {"outcome": authorization.outcome, "basis": authorization.basis,
                                                  "reasons": list(authorization.reasons)},
                                "candidates": [c.as_dict() for c in result.candidates]})
    _append_summary(render_inventory("Release publication inventory", result.candidates, context=context))
    for failure in result.failures:
        annotate("error", "release publication", failure)
    return result.exit_status


def _command_bootstrap_check(args: argparse.Namespace, env: dict[str, str], runner: Runner) -> int:
    repo = args.repo.resolve()
    forge = _forge(args, env, runner, args.token_env)
    candidate = bootstrap_candidate(runner, repo, args.head_sha, _config_at(runner, repo, args.head_sha), forge)
    _write_report(args.packages_out, release_packages([candidate]))
    _append_summary(f"### Bootstrap candidate\n\n- head: `{args.head_sha}`\n- `{candidate.tag}`: new, no earlier release\n")
    return 0


def _command_bootstrap_publish(args: argparse.Namespace, env: dict[str, str], runner: Runner) -> int:
    repo = args.repo.resolve()
    token = env.get("GIT_TOKEN", "")
    if not token:
        raise ReleasePathError("GIT_TOKEN", "the App installation token is missing")
    login = _bot_login(env)
    config = _config_at(runner, repo, args.head_sha)
    forge = _forge(args, env, runner, "GIT_TOKEN")
    release_env = automation_env(dict(env), token=token, bot_login=login, bot_id=forge.user_id(login))
    args.workdir.mkdir(parents=True, exist_ok=True)
    result = bootstrap_publish(runner=runner, forge=forge, repo=repo, workdir=args.workdir, config=config,
                               head_sha=args.head_sha, env=release_env,
                               repository=env.get("GITHUB_REPOSITORY", CANONICAL_REPOSITORY))
    context = _publication_context(args.head_sha, env)
    _write_report(args.output, {"context": context, "exit_status": result.exit_status, "failures": result.failures,
                                "candidates": [c.as_dict() for c in result.candidates]})
    _append_summary(render_inventory("Bootstrap publication inventory", result.candidates, context=context))
    for failure in result.failures:
        annotate("error", "bootstrap publication", failure)
    return result.exit_status


def _command_update(args: argparse.Namespace, env: dict[str, str], runner: Runner) -> int:
    """The dry run's calculation: `release-plz update`, edits left in place.
    No credential is added; its exit status is the command's."""
    command = ["release-plz", "update", "--config", "release-plz.toml"]
    if args.draft_report:
        command += ["--release-draft-report", str(args.draft_report.resolve())]
    with calculation_environment(dict(env)) as calculation:
        completed = runner.run(command,
                               cwd=args.repo.resolve(), env=calculation)
    sys.stdout.write(completed.stdout)
    sys.stderr.write(completed.stderr)
    if completed.returncode != 0:
        annotate("error", "release calculation", f"release-plz update exited {completed.returncode}")
    return completed.returncode


def _command_calculation_report(args: argparse.Namespace, env: dict[str, str], runner: Runner) -> int:
    report = calculation_report(runner, args.repo.resolve())
    _write_report(args.output, report)
    lines = ["### Release calculation result", ""]
    for name, change in report["version_changes"].items():
        lines.append(f"- `{name}`: {change['from']} → {change['to']}")
    if not report["version_changes"]:
        lines.append("- no package version changed; this run does not prove the initial release of the approved packages")
    lines += [f"  - tracked: `{line}`" for line in report["tracked_changes"]]
    lines += [f"  - new: `{line}`" for line in report["untracked_not_ignored"]]
    _append_summary("\n".join(lines) + "\n")
    if report["unexpected_packages"]:
        annotate("error", "release calculation", f"bumped packages outside the approved set: {report['unexpected_packages']}")
        return 1
    return 0


def _command_diagnose(args: argparse.Namespace, env: dict[str, str], runner: Runner) -> int:
    try:
        report = collect_diagnostics(
            args.repo,
            probe_path=args.probe_path,
            historical_revision=args.historical_revision,
        )
    except NotAGitCheckout as error:
        print(f"release diagnostics: {error}", file=sys.stderr)
        return 2
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    summary = render_summary(report)
    if args.summary is not None:
        with args.summary.open("a", encoding="utf-8") as handle:
            handle.write(summary)
    sys.stdout.write(summary)
    return 0


def _parse_args(argv: Sequence[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(prog="release_path.py", description=__doc__.splitlines()[0])
    commands = parser.add_subparsers(dest="command", required=True)

    diagnose = commands.add_parser("diagnose", help="write a read-only release diagnostic report")
    diagnose.add_argument("--repo", type=Path, default=Path.cwd())
    diagnose.add_argument("--output", type=Path, required=True, help="JSON report path")
    diagnose.add_argument("--summary", type=Path, help="append a Markdown digest here")
    diagnose.add_argument("--probe-path", default=DEFAULT_PROBE_PATH)
    diagnose.add_argument("--historical-revision", default=DEFAULT_HISTORICAL_REVISION)

    request = commands.add_parser("request", help="write the release request and planner package list at a head")
    request.add_argument("--repo", type=Path, default=Path.cwd())
    request.add_argument("--head-sha", required=True)
    request.add_argument("--request-out", type=Path, required=True, help="the evidence client's release_request")
    request.add_argument("--packages-out", type=Path, required=True, help="the planner's --release-packages-file")
    request.add_argument("--token-env", default="GITHUB_TOKEN", help="environment variable holding the API token")

    inventory_command = commands.add_parser("inventory", help="report every candidate's remote tag and Release state")
    inventory_command.add_argument("--repo", type=Path, default=Path.cwd())
    inventory_command.add_argument("--head-sha", required=True)
    inventory_command.add_argument("--output", type=Path)
    inventory_command.add_argument("--title", default="Release inventory")
    inventory_command.add_argument("--token-env", default="GITHUB_TOKEN", help="environment variable holding the API token")

    publish_command = commands.add_parser("publish", help="publish or recover what the evidence client authorizes")
    publish_command.add_argument("--repo", type=Path, default=Path.cwd())
    publish_command.add_argument("--request", type=Path, required=True, help="the release_request `request` wrote")
    publish_command.add_argument("--plan", type=Path, required=True, help="the canonical all-environment release plan")
    publish_command.add_argument("--evidence-client", default=DEFAULT_EVIDENCE_CLIENT, help="the pinned client binary")
    publish_command.add_argument("--workdir", type=Path, required=True, help="disposable clones and configuration")
    publish_command.add_argument("--output", type=Path)
    publish_command.add_argument("--release-guard")
    publish_command.add_argument("--reviewed", action="store_true", help="recheck an unstarted accepted release")

    boot_check = commands.add_parser("bootstrap-check", help=f"refuse unless {BOOTSTRAP_TAG} can be bootstrapped at a head")
    boot_check.add_argument("--repo", type=Path, default=Path.cwd())
    boot_check.add_argument("--head-sha", required=True)
    boot_check.add_argument("--packages-out", type=Path, required=True, help="the planner's --release-packages-file")
    boot_check.add_argument("--token-env", default="GITHUB_TOKEN", help="environment variable holding the API token")

    boot_publish = commands.add_parser("bootstrap-publish", help=f"publish {BOOTSTRAP_TAG} alone with the release App")
    boot_publish.add_argument("--repo", type=Path, default=Path.cwd())
    boot_publish.add_argument("--head-sha", required=True)
    boot_publish.add_argument("--workdir", type=Path, required=True, help="disposable clones and configuration")
    boot_publish.add_argument("--output", type=Path)

    update = commands.add_parser("update", help="run release-plz update in the release calculation environment")
    update.add_argument("--repo", type=Path, default=Path.cwd())
    update.add_argument("--draft-report", type=Path)

    admit = commands.add_parser("admit", help="read-only selection of the next protected release operation")
    admit.add_argument("--repo", type=Path, default=Path.cwd())
    admit.add_argument("--head", required=True)
    admit.add_argument("--workdir", required=True, type=Path)
    admit.add_argument("--release-guard", required=True)
    admit.add_argument("--evidence-client", default="evidence-client")

    for name in ("draft-calculate", "propose"):
        draft = commands.add_parser(name, help="calculate release content" if name == "draft-calculate" else "open a protected release draft")
        draft.add_argument("--repo", type=Path, default=Path.cwd())
        draft.add_argument("--head", required=True)
        draft.add_argument("--workdir", required=True, type=Path)
        draft.add_argument("--release-guard", required=True)
        if name == "propose":
            draft.add_argument("--plan", required=True, type=Path)
            draft.add_argument("--evidence-client", default="evidence-client")

    content = commands.add_parser("draft-content", help="prove the calculated draft and describe it, applying drafted notes")
    content.add_argument("--repo", type=Path, required=True, help="the calculation checkout")
    content.add_argument("--head", required=True, help="H, the commit the draft was calculated from")
    content.add_argument("--report", type=Path, required=True, help="release-plz's draft report")
    content.add_argument("--notes", type=Path, help="notes.ts's result; its splice is already in the worktree")
    content.add_argument("--release-guard", required=True)
    content.add_argument("--output", type=Path, required=True)

    report = commands.add_parser("calculation-report", help="summarize what a local release-plz update changed")
    report.add_argument("--repo", type=Path, default=Path.cwd())
    report.add_argument("--output", type=Path)
    return parser.parse_args(argv)


_COMMANDS = {
    "diagnose": _command_diagnose,
    "admit": _command_admit,
    "draft-calculate": _command_draft_calculate,
    "draft-content": _command_draft_content,
    "propose": _command_propose,
    "request": _command_request,
    "inventory": _command_inventory,
    "publish": _command_publish,
    "bootstrap-check": _command_bootstrap_check,
    "bootstrap-publish": _command_bootstrap_publish,
    "update": _command_update,
    "calculation-report": _command_calculation_report,
}


def main(argv: Sequence[str] | None = None, *, env: dict[str, str] | None = None, runner: Runner | None = None) -> int:
    args = _parse_args(sys.argv[1:] if argv is None else argv)
    for name in ("head_sha",):
        value = getattr(args, name, None)
        if value is not None and not _SHA.match(value):
            print(f"release path: --{name.replace('_', '-')} must be a full 40-digit commit SHA", file=sys.stderr)
            return 2
    try:
        return _COMMANDS[args.command](args, dict(os.environ) if env is None else env, runner or Runner())
    except (ReleasePathError, OSError, ValueError, subprocess.SubprocessError) as error:
        annotate("error", "release path", str(error))
        return 1


if __name__ == "__main__":
    sys.exit(main())
