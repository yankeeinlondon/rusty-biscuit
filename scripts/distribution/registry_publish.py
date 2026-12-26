#!/usr/bin/env python3
"""Publish one release's verified registry payload, never overwriting a byte.

The operational guide is `docs/distribution.md`.

- `npm-plan` is read-only: it checks the build bundle against a fresh
  selection, reads the public npm packument, and says whether the hardened
  `{package}-npm-package.tgz` is reused (the registry already holds identical
  bytes), conflicts (it holds different bytes), or is published, with which
  dist-tag and through which route (`first-publish` for a project the
  registry does not know, `trusted` otherwise).
- `npm` repeats that plan, then, immediately before the single write,
  rechecks the npm CLI version, the fresh authorization (the current policy on
  canonical main, the Release, tag, and proof), the packument, and the stable
  version, and runs exactly `npm publish <verified.tgz> --ignore-scripts
  --access public --tag <tag> --registry https://registry.npmjs.org/`. After
  any write, or a write error, read-only reconciliation polls the registry
  until the bytes match or the bounded polling ends. It always writes the
  per-channel publication receipt, also on failure.
- `pypi-plan` checks the bundle's four wheels against a fresh selection,
  authorizes, reads PyPI's project and exact-version JSON, downloads every
  expected wheel already there and compares its full bytes, and applies the
  storage limits (`PYPI_STORAGE_LIMITS`). It copies only the missing wheels,
  each re-verified, into an empty stage directory for the trusted-publishing
  upload action, authorizes again as its last step, and writes the plan
  (`action` publish, complete, conflict, pending, or failed; `staged`; and
  per-file records) and the pre-write receipt. Any source distribution, any
  wheel this release does not build, or a yanked expected wheel in the exact
  version refuses the release.
- `pypi-reconcile` runs after the upload action, whatever its outcome:
  read-only, it compares every expected wheel's bytes again, polling while a
  staged wheel is missing, and writes the final receipt. Byte equality alone
  decides the verdict.

Registry reads use public production HTTPS endpoints only, stay on the
registry's host across redirects (PyPI files are read from
files.pythonhosted.org by a reader of their own), retry transport errors a
bounded number of times, and fail closed on any status but 200 or an
authoritative 404.

Exit status: 0 complete or a planned publish/reuse (for `pypi-plan`, the
upload action runs only when `staged` is nonempty), 1 conflict, failed or
partial write, or a refused registry state (PyPI metadata, unexpected or
yanked files), 2 invalid input or a refused precondition (including a
revoked authorization), 3 pending (trusted-publisher configuration,
credentials, or OIDC permission; for PyPI, a storage limit, or an upload
action that failed with none of the staged wheels on PyPI).
"""

from __future__ import annotations

import argparse
import hashlib
import http.client
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.parse
import urllib.request
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Callable, Iterable, Mapping, Sequence

import semver

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "ci"))
import distribution  # noqa: E402
from distribution import Document, DistributionError, Fields, PendingSetup, Selection  # noqa: E402

NPM_HOST = "registry.npmjs.org"
NPM_REGISTRY = f"https://{NPM_HOST}/"
NPM_VERSION = "11.21.0"
FIRST_PUBLISH_TOKEN = "NPM_FIRST_PUBLISH_TOKEN"
OIDC_VARIABLES = ("ACTIONS_ID_TOKEN_REQUEST_URL", "ACTIONS_ID_TOKEN_REQUEST_TOKEN")
# Token variables npm or setup-node read; every `npm_config_*` variable is
# also dropped, so no inherited setting (an auth token, `ignore-scripts`, a
# registry, a userconfig) reaches the publisher.
TOKEN_VARIABLES = (FIRST_PUBLISH_TOKEN, "NODE_AUTH_TOKEN", "NPM_TOKEN")
PUBLISHABLE_MODES = ("release", "recovery")
ROUTES = ("trusted", "first-publish")
REGISTRY_NAMES = {"npm": "npm", "uv": "PyPI"}

PYPI_HOST = "pypi.org"
PYPI_FILES_HOST = "files.pythonhosted.org"
_MIB = 1 << 20
# PyPI's default personal-project limits (https://docs.pypi.org/project-management/storage-limits/).
PYPI_FILE_LIMIT = 100 * _MIB
PYPI_PROJECT_LIMIT = 10 * 1024 * _MIB
# Reviewed limit increases PyPI has granted: exact canonical project name ->
# (per-file bytes, project bytes). A bundle left pending by a limit publishes
# on a recovery run once its increase is recorded here.
PYPI_STORAGE_LIMITS: Mapping[str, tuple[int, int]] = {}
PYPI_ACTIONS = ("publish", "complete", "conflict", "pending", "failed")
ACTION_OUTCOMES = ("success", "failure", "cancelled", "skipped")

READ_ATTEMPTS = 3
READ_RETRY_WAITS = (1, 2)
# Eventual consistency after a write: five reads, waiting this long between them.
POLL_WAITS = (1, 2, 4, 8)
MAX_REDIRECTS = 5
TIMEOUT = 60
PUBLISH_TIMEOUT = 600
_CHUNK = 1 << 16
_OUTPUT_LIMIT = 4000

RECEIPT_KIND = "registry_publication"
RECEIPT_SCHEMA = 1

# npm's own error codes and messages (npm 11.21.0, registry.npmjs.org).
_CONFLICT_MARKERS = ("cannot publish over", "previously published", "epublishconflict")
_AUTH_MARKERS = ("e401", "e403", "eneedauth", "eotp", "e404", "oidc", "trusted publish", "unable to authenticate",
                 "not authorized", "forbidden", "permission")


# ---------------------------------------------------------------------------
# Read-only registry access
# ---------------------------------------------------------------------------


@dataclass
class Response:
    """One HTTP response without redirects followed. `headers` has
    lowercase names."""

    status: int
    headers: Mapping[str, str]
    body: Iterable[bytes] = ()
    close: Callable[[], None] = lambda: None


Transport = Callable[[str, Mapping[str, str]], Response]


class _NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args: Any, **kwargs: Any) -> None:
        return None


_OPENER = urllib.request.build_opener(_NoRedirect)


def urllib_transport(url: str, headers: Mapping[str, str]) -> Response:
    """One GET; a redirect comes back as its 3xx response so the reader can
    check the next hop before following it."""
    request = urllib.request.Request(url, headers=dict(headers), method="GET")
    try:
        response = _OPENER.open(request, timeout=TIMEOUT)
    except urllib.error.HTTPError as error:
        response = error

    def chunks() -> Iterable[bytes]:
        try:
            while chunk := response.read(_CHUNK):
                yield chunk
        finally:
            response.close()

    return Response(response.code,
                    {name.lower(): value for name, value in response.headers.items()}, chunks(), response.close)


class _Transient(Exception):
    pass


@dataclass(frozen=True)
class Comparison:
    """The registry's bytes for one file against the bundle's."""

    equal: bool
    sha256: str
    size: int


def _stream_compare(local: Path, chunks: Iterable[bytes]) -> Comparison:
    """Consumes the whole remote body even after a difference, so the
    receipt carries the registry's real digest."""
    digest = hashlib.sha256()
    size = 0
    equal = True
    with local.open("rb") as handle:
        for chunk in chunks:
            digest.update(chunk)
            size += len(chunk)
            if equal and handle.read(len(chunk)) != chunk:
                equal = False
        if equal and handle.read(1):
            equal = False
    return Comparison(equal, digest.hexdigest(), size)


class RegistryReader:
    """GETs against one registry host. Every URL, including each redirect
    hop, must be `https://{host}`; a 404 is `None` (missing); 429, 5xx, and
    transport errors are retried `READ_ATTEMPTS` times; every other status,
    and a malformed redirect, fails closed."""

    def __init__(self, host: str, *, transport: Transport = urllib_transport,
                 sleep: Callable[[float], None] = time.sleep) -> None:
        self.host = host
        self.transport = transport
        self.sleep = sleep

    def _check_url(self, url: str, where: str) -> None:
        parsed = urllib.parse.urlsplit(url)
        if parsed.scheme != "https" or parsed.hostname != self.host or parsed.port not in (None, 443) \
                or parsed.username is not None:
            raise DistributionError(where, f"{url!r} is not on https://{self.host}; registry reads never leave it")

    def _open(self, url: str, accept: str) -> Response | None:
        self._check_url(url, url)
        current = url
        for _ in range(MAX_REDIRECTS + 1):
            try:
                response = self.transport(current, {"Accept": accept, "User-Agent": "rusty-biscuit-distribution"})
            except (OSError, http.client.HTTPException) as error:
                raise _Transient(f"{current}: {error}") from None
            status = response.status
            if status == 200:
                return response
            response.close()
            if status == 404:
                return None
            if status in (301, 302, 303, 307, 308):
                location = response.headers.get("location")
                if not location:
                    raise DistributionError(url, f"redirect {status} from {current} has no Location")
                current = urllib.parse.urljoin(current, location)
                self._check_url(current, f"{url}: redirect")
                continue
            if status == 429 or 500 <= status < 600:
                raise _Transient(f"{current}: HTTP {status}")
            raise DistributionError(url, f"registry answered HTTP {status}; only 200 or 404 is accepted")
        raise DistributionError(url, f"more than {MAX_REDIRECTS} redirects")

    def _retry(self, url: str, action: Callable[[], Any]) -> Any:
        last = ""
        for attempt in range(READ_ATTEMPTS):
            try:
                return action()
            except _Transient as error:
                last = str(error)
            except (OSError, http.client.HTTPException) as error:
                last = f"{url}: {error}"
            if attempt < len(READ_RETRY_WAITS):
                self.sleep(READ_RETRY_WAITS[attempt])
        raise DistributionError(url, f"registry read failed after {READ_ATTEMPTS} attempts: {last}")

    def json(self, url: str) -> Any | None:
        """The parsed body, or `None` for 404."""
        def read() -> Any | None:
            response = self._open(url, "application/json")
            if response is None:
                return None
            return distribution.load_json(b"".join(response.body), source=url)
        return self._retry(url, read)

    def compare(self, url: str, local: Path) -> Comparison | None:
        def read() -> Comparison | None:
            response = self._open(url, "application/octet-stream")
            return None if response is None else _stream_compare(local, response.body)
        return self._retry(url, read)


# ---------------------------------------------------------------------------
# npm packument and plan
# ---------------------------------------------------------------------------


def npm_leaf(name: str) -> str:
    return name.rpartition("/")[2]


def npm_tarball_url(name: str, version: str) -> str:
    """The canonical `dist.tarball` registry.npmjs.org writes for a version."""
    return f"{NPM_REGISTRY}{name}/-/{npm_leaf(name)}-{version}.tgz"


def npm_packument_url(name: str) -> str:
    return NPM_REGISTRY + name.replace("/", "%2f")


@dataclass(frozen=True)
class Packument:
    """The load-bearing parts of a full packument: every published version
    (parsed), the current `latest` (when set), and the expected version's
    tarball URL (when that version exists)."""

    name: str
    versions: Mapping[str, semver.Version]
    latest: str | None
    tarball: str | None


def parse_packument(payload: Any, *, name: str, version: str, source: str) -> Packument:
    fields = Fields(Document(source, payload))
    found = fields.string(["name"])
    if found != name:
        raise fields.error(["name"], f"is {found!r}, not {name!r}")
    raw = fields.mapping(["versions"])
    versions = {key: distribution.parse_version(key, fields.document.where(["versions", key])) for key in raw}
    latest = None
    # `dist-tags` and its `latest` may be absent; present, they must be valid.
    if "dist-tags" in payload:
        if "latest" in fields.mapping(["dist-tags"]):
            latest = fields.string(["dist-tags", "latest"])
            distribution.parse_version(latest, fields.document.where(["dist-tags", "latest"]))
            if latest not in versions:
                raise fields.error(["dist-tags", "latest"], f"names {latest!r}, which is not in versions")
    tarball = None
    if version in raw:
        base = ["versions", version]
        for key, expected in (("name", name), ("version", version)):
            if fields.string([*base, key]) != expected:
                raise fields.error([*base, key], f"is {fields.string([*base, key])!r}, not {expected!r}")
        tarball = fields.string([*base, "dist", "tarball"])
        if tarball != npm_tarball_url(name, version):
            raise fields.error([*base, "dist", "tarball"], f"is {tarball!r}, not the canonical {npm_tarball_url(name, version)!r}")
    return Packument(found, versions, latest, tarball)


class NpmRegistry:
    """Read-only public npm registry access."""

    def __init__(self, reader: RegistryReader | None = None) -> None:
        self.reader = reader or RegistryReader(NPM_HOST)

    def packument(self, name: str, version: str) -> Packument | None:
        url = npm_packument_url(name)
        payload = self.reader.json(url)
        return None if payload is None else parse_packument(payload, name=name, version=version, source=url)

    def compare(self, url: str, local: Path) -> Comparison | None:
        return self.reader.compare(url, local)


def choose_dist_tag(version: str, packument: Packument | None) -> str:
    """`latest` only for a candidate strictly greater than every stable
    version and the current `latest`; an older missing version gets
    `release-MAJOR.MINOR.PATCH` so it never moves `latest` backwards."""
    candidate = semver.Version.parse(version)
    if packument is None:
        return "latest"
    others = [parsed for parsed in packument.versions.values() if not parsed.prerelease]
    if packument.latest is not None:
        others.append(packument.versions[packument.latest])
    if all(candidate.compare(other) > 0 for other in others):
        return "latest"
    return f"release-{candidate.major}.{candidate.minor}.{candidate.patch}"


@dataclass(frozen=True)
class NpmPlan:
    route: str            # trusted | first-publish
    action: str           # publish | reuse | conflict
    dist_tag: str | None  # set only for publish
    name: str
    file: str
    size: int
    sha256: str
    remote_sha256: str | None

    def as_json(self) -> dict[str, Any]:
        return {"route": self.route if self.action == "publish" else "none", "action": self.action,
                "dist_tag": self.dist_tag, "name": self.name, "file": self.file, "sha256": self.sha256}


def _sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        while chunk := handle.read(_CHUNK):
            digest.update(chunk)
    return digest.hexdigest()


def plan_npm_publish(selection: Selection, tgz_path: Path, packument: Packument | None, *,
                     compare: Callable[[str, Path], Comparison | None]) -> NpmPlan:
    """Reuse identical bytes, refuse different ones, or publish a missing
    version. `packument` is `None` for a project the registry does not know
    (404), which only the `first-publish` route may create. `compare` reads
    the registry's tarball for an existing version."""
    name = selection.channels["npm"]
    size, digest = tgz_path.stat().st_size, _sha256(tgz_path)
    route = "first-publish" if packument is None else "trusted"
    if packument is None or packument.tarball is None:
        return NpmPlan(route, "publish", choose_dist_tag(selection.version, packument), name, tgz_path.name, size, digest, None)
    comparison = compare(packument.tarball, tgz_path)
    if comparison is None:
        raise DistributionError(packument.tarball, f"{name}@{selection.version} is listed, but its tarball is missing (404)")
    action = "reuse" if comparison.equal else "conflict"
    return NpmPlan(route, action, None, name, tgz_path.name, size, digest, comparison.sha256)


# ---------------------------------------------------------------------------
# Receipt
# ---------------------------------------------------------------------------


def receipt_status(outcomes: Iterable[str], blocker: str) -> str:
    """`complete` when every file is uploaded or reused, `conflict` with any
    conflict, `partial` when some but not all are present, else `blocker`
    (`pending` or `failed`)."""
    values = list(outcomes)
    if "conflict" in values:
        return "conflict"
    present = [value in ("uploaded", "reused") for value in values]
    if all(present):
        return "complete"
    return "partial" if any(present) else blocker


def publication_receipt(selection: Selection, channel: str, files: Mapping[str, Mapping[str, Any]], *, run_id: int,
                        route: str | None, dist_tag: str | None, status: str, reason: str | None) -> dict[str, Any]:
    return {
        "kind": RECEIPT_KIND,
        "schema_version": RECEIPT_SCHEMA,
        "channel": channel,
        "status": status,
        "package": selection.package,
        "version": selection.version,
        "tag": selection.tag,
        "commit": selection.commit,
        "name": selection.channels[channel],
        "run_id": run_id,
        "route": route,
        "dist_tag": dist_tag,
        "files": {name: dict(record) for name, record in sorted(files.items())},
        "reason": None if status == "complete" else reason,
    }


# ---------------------------------------------------------------------------
# npm publisher
# ---------------------------------------------------------------------------


Runner = Callable[..., subprocess.CompletedProcess]


def run_npm(argv: Sequence[str], *, env: Mapping[str, str], cwd: Path, timeout: float) -> subprocess.CompletedProcess:
    executable = shutil.which(argv[0], path=env.get("PATH"))
    if executable is None:
        raise DistributionError(argv[0], "is not on PATH")
    return subprocess.run([executable, *argv[1:]], env=dict(env), cwd=cwd, stdin=subprocess.DEVNULL,
                          capture_output=True, text=True, timeout=timeout, check=False)


def _base_env(env: Mapping[str, str]) -> dict[str, str]:
    drop = set(TOKEN_VARIABLES) | set(OIDC_VARIABLES)
    return {key: value for key, value in env.items() if key not in drop and not key.lower().startswith("npm_config_")}


def npm_env(route: str | None, env: Mapping[str, str], config_dir: Path) -> dict[str, str]:
    """The publisher's whole environment. `trusted`: the OIDC request
    variables and no token at all. `first-publish`: the token, referenced
    from a temporary userconfig, and no OIDC variables, so npm cannot mix the
    two. `None` (the version check): neither. Both config files are fresh,
    and scripts are off in the environment as well as in argv."""
    result = _base_env(env)
    userconfig = config_dir / "userconfig"
    globalconfig = config_dir / "globalconfig"
    globalconfig.write_text("", encoding="utf-8")
    userconfig.write_text("", encoding="utf-8")
    if route == "trusted":
        missing = [name for name in OIDC_VARIABLES if not env.get(name)]
        if missing:
            raise PendingSetup(", ".join(missing), "npm trusted publishing needs `id-token: write` on the npm-publish job")
        result.update({name: env[name] for name in OIDC_VARIABLES})
    elif route == "first-publish":
        if not env.get(FIRST_PUBLISH_TOKEN):
            raise PendingSetup(FIRST_PUBLISH_TOKEN, "a first publish needs an npm token for the scope in the `npm` environment")
        result[FIRST_PUBLISH_TOKEN] = env[FIRST_PUBLISH_TOKEN]
        userconfig.write_text(f"//{NPM_HOST}/:_authToken=${{{FIRST_PUBLISH_TOKEN}}}\n", encoding="utf-8")
    result.update(NPM_CONFIG_USERCONFIG=str(userconfig), NPM_CONFIG_GLOBALCONFIG=str(globalconfig),
                  npm_config_ignore_scripts="true")
    return result


def npm_publish_argv(tgz: Path, tag: str) -> list[str]:
    return ["npm", "publish", str(tgz), "--ignore-scripts", "--access", "public", "--tag", tag, "--registry", NPM_REGISTRY]


def check_npm_version(runner: Runner, env: Mapping[str, str], cwd: Path) -> None:
    try:
        result = runner(["npm", "--version"], env=env, cwd=cwd, timeout=TIMEOUT)
    except (OSError, subprocess.SubprocessError) as error:
        raise DistributionError("npm --version", f"cannot run: {error}") from None
    found = (result.stdout or "").strip()
    if result.returncode != 0 or found != NPM_VERSION:
        raise DistributionError("npm --version", f"is {found!r} (exit {result.returncode}); the publisher requires exactly {NPM_VERSION}")


def _output(result: subprocess.CompletedProcess | None, error: Exception | None, secret: str | None) -> str:
    text = f"{error}" if result is None else f"exit {result.returncode}\n{result.stdout or ''}{result.stderr or ''}"
    if secret:
        text = text.replace(secret, "***")
    return text[-_OUTPUT_LIMIT:]


def _settle(registry: NpmRegistry, selection: Selection, tgz: Path, sleep: Callable[[float], None]) -> tuple[NpmPlan | None, str | None]:
    """Read-only reconciliation after a write: the plan once the registry
    shows the version (reuse or conflict), else `None` and the last read
    error after `len(POLL_WAITS) + 1` reads."""
    last = None
    for index in range(len(POLL_WAITS) + 1):
        if index:
            sleep(POLL_WAITS[index - 1])
        try:
            plan = plan_npm_publish(selection, tgz, registry.packument(selection.channels["npm"], selection.version),
                                    compare=registry.compare)
        except DistributionError as error:
            last = str(error)
            continue
        if plan.action != "publish":
            return plan, None
        last = None
    return None, last


def _require_publishable(selection: Selection, channel: str = "npm") -> None:
    if selection.mode not in PUBLISHABLE_MODES or selection.publishable is not True:
        raise DistributionError("selection: mode", f"is {selection.mode!r} (publishable {selection.publishable!r}); "
                                                   "only a release or recovery selection publishes")
    if channel not in selection.channels:
        raise DistributionError(f"selection: channels.{channel}", f"is not enabled; nothing publishes to {REGISTRY_NAMES[channel]}")


def publish_npm(selection: Selection, tgz: Path, *, route: str, registry: NpmRegistry, authorize: Callable[[], None],
                env: Mapping[str, str], run_id: int, runner: Runner = run_npm,
                sleep: Callable[[float], None] = time.sleep) -> tuple[int, dict[str, Any]]:
    """Publish `tgz` (the checked bundle's npm payload) at most once and
    return `(exit status, publication receipt)`. `authorize` is the fresh
    authorization check; it runs before planning and again immediately
    before the write."""
    if "npm" not in selection.channels:
        raise DistributionError("selection: channels.npm", "is not enabled; nothing publishes to npm")
    record = {"size": tgz.stat().st_size, "sha256": _sha256(tgz), "outcome": "missing", "remote_sha256": None}
    state: dict[str, Any] = {"route": None, "dist_tag": None}

    def receipt(code: int, blocker: str, reason: str | None) -> tuple[int, dict[str, Any]]:
        status = receipt_status([record["outcome"]], blocker)
        return code, publication_receipt(selection, "npm", {tgz.name: record}, run_id=run_id, route=state["route"],
                                         dist_tag=state["dist_tag"], status=status, reason=reason)

    def planned() -> NpmPlan:
        plan = plan_npm_publish(selection, tgz, registry.packument(selection.channels["npm"], selection.version),
                                compare=registry.compare)
        record["remote_sha256"] = plan.remote_sha256
        if plan.action == "publish" and plan.route != route:
            raise DistributionError("--route", f"is {route!r}, but the registry read plans {plan.route!r}"
                                               + (" (the project exists; a token is never used for it)" if route == "first-publish" else ""))
        return plan

    def stable() -> None:
        distribution.require_registry_stable(["npm"], selection.version, selection.prerelease,
                                             version_where="selection: version", release_where="selection: prerelease")

    def terminal(plan: NpmPlan) -> tuple[int, dict[str, Any]] | None:
        if plan.action == "reuse":
            record["outcome"] = "reused"
            return receipt(0, "failed", None)
        if plan.action == "conflict":
            record["outcome"] = "conflict"
            return receipt(1, "failed", f"{plan.name}@{selection.version} already holds different bytes "
                                        f"(registry sha256 {plan.remote_sha256}); a published version is never overwritten")
        return None

    secret = env.get(FIRST_PUBLISH_TOKEN) or None
    try:
        if route not in ROUTES:
            raise DistributionError("--route", f"must be one of {list(ROUTES)}, found {route!r}")
        _require_publishable(selection)
        stable()
        authorize()
        done = terminal(planned())
        if done:
            return done
        with tempfile.TemporaryDirectory(prefix="npm-publish-") as temporary:
            work = Path(temporary)
            (work / "version").mkdir()
            check_npm_version(runner, npm_env(None, env, work / "version"), work)
            authorize()
            plan = planned()
            done = terminal(plan)
            if done:
                return done
            stable()
            (work / "config").mkdir()
            publish_env = npm_env(route, env, work / "config")
            verified = work / tgz.name
            shutil.copyfile(tgz, verified)
            if _sha256(verified) != record["sha256"]:
                raise DistributionError(tgz.as_posix(), "changed while it was copied for publishing")
            assert plan.dist_tag is not None
            state["route"] = route
            result, error = None, None
            try:
                result = runner(npm_publish_argv(verified, plan.dist_tag), env=publish_env, cwd=work, timeout=PUBLISH_TIMEOUT)
            except (OSError, subprocess.SubprocessError) as raised:
                error = raised
            output = _output(result, error, secret)
            wrote = result is not None and result.returncode == 0
            lowered = output.lower()
            concurrent = not wrote and any(marker in lowered for marker in _CONFLICT_MARKERS)
            settled, last = _settle(registry, selection, tgz, sleep)
        if settled is not None:
            record["remote_sha256"] = settled.remote_sha256
            if settled.action == "conflict":
                record["outcome"] = "conflict"
                return receipt(1, "failed", f"the registry holds different bytes after the write; npm said: {output}")
            record["outcome"] = "uploaded" if not concurrent else "reused"
            if record["outcome"] == "uploaded":
                state["dist_tag"] = plan.dist_tag
            return receipt(0, "failed", None)
        if not wrote and not concurrent and any(marker in lowered for marker in _AUTH_MARKERS):
            return receipt(3, "pending", f"npm refused the {route} publish; configure the npm trusted publisher "
                                         f"(or the first-publish token) and rerun: {output}")
        detail = f"; last read error: {last}" if last else ""
        return receipt(1, "failed", f"the registry never showed identical bytes after {len(POLL_WAITS) + 1} reads{detail}; npm said: {output}")
    except PendingSetup as error:
        return receipt(3, "pending", str(error))
    except DistributionError as error:
        return receipt(2, "failed", str(error))


# ---------------------------------------------------------------------------
# PyPI project and version metadata
# ---------------------------------------------------------------------------


class RegistryRefusal(DistributionError):
    """The registry's state refuses the release: malformed or inconsistent
    metadata, an unexpected or yanked file, or a read that kept failing.
    Exit status 1, where invalid local input is 2."""


_SHA256 = re.compile(r"[0-9a-f]{64}")


def pypi_project_url(name: str) -> str:
    return f"https://{PYPI_HOST}/pypi/{name}/json"


def pypi_version_url(name: str, version: str) -> str:
    return f"https://{PYPI_HOST}/pypi/{name}/{version}/json"


@dataclass(frozen=True)
class PypiFile:
    filename: str
    packagetype: str
    size: int
    sha256: str
    yanked: bool
    url: str


@dataclass(frozen=True)
class PypiProject:
    """Every file size in every release, yanked files included, since all
    of them count against the project's storage limit."""

    name: str
    sizes: tuple[int, ...]

    @property
    def stored(self) -> int:
        return sum(self.sizes)


@dataclass(frozen=True)
class PypiRelease:
    name: str
    version: str
    files: Mapping[str, PypiFile]


def _pypi_name(fields: Fields, path: list[Any], name: str) -> None:
    """PyPI reports the display spelling; it must normalize to `name`."""
    found = fields.string(path)
    try:
        canonical = distribution.resolve_channel_name("uv", found)
    except ValueError as error:
        raise fields.error(path, str(error)) from None
    if canonical != name:
        raise fields.error(path, f"is {found!r}, not the project {name!r}")


def _size(fields: Fields, path: list[Any]) -> int:
    size = fields.integer(path)
    if size < 0:
        raise fields.error(path, f"must not be negative, found {size}")
    return size


def _check_file_url(fields: Fields, path: list[Any], filename: str) -> str:
    url = fields.string(path)
    parsed = urllib.parse.urlsplit(url)
    segments = parsed.path.split("/")[2:]
    if (parsed.scheme != "https" or parsed.netloc != PYPI_FILES_HOST or not parsed.path.startswith("/packages/")
            or not segments or segments[-1] != filename or any(part in ("", ".", "..") for part in segments)
            or parsed.query or parsed.fragment):
        raise fields.error(path, f"is {url!r}, not a canonical https://{PYPI_FILES_HOST}/packages/.../{filename} URL")
    return url


def parse_pypi_project(payload: Any, *, name: str, source: str) -> PypiProject:
    """`https://pypi.org/pypi/{name}/json`. An empty `releases` map is a
    valid project with no files."""
    fields = Fields(Document(source, payload))
    _pypi_name(fields, ["info", "name"], name)
    sizes = []
    for version in fields.mapping(["releases"]):
        for index in range(len(fields.records(["releases", version], allow_empty=True))):
            sizes.append(_size(fields, ["releases", version, index, "size"]))
    return PypiProject(name, tuple(sizes))


def parse_pypi_release(payload: Any, *, name: str, version: str, source: str) -> PypiRelease:
    """`https://pypi.org/pypi/{name}/{version}/json`: the exact version and
    every file it lists (`urls`, possibly empty)."""
    fields = Fields(Document(source, payload))
    _pypi_name(fields, ["info", "name"], name)
    found = fields.string(["info", "version"])
    if found != version:
        raise fields.error(["info", "version"], f"is {found!r}, not {version!r}")
    files: dict[str, PypiFile] = {}
    for index in range(len(fields.records(["urls"], allow_empty=True))):
        base = ["urls", index]
        filename = fields.asset_name([*base, "filename"])
        if filename in files:
            raise fields.error([*base, "filename"], f"lists {filename!r} more than once")
        packagetype = fields.string([*base, "packagetype"])
        size = _size(fields, [*base, "size"])
        yanked = fields.boolean([*base, "yanked"])
        digest = fields.string([*base, "digests", "sha256"])
        if not _SHA256.fullmatch(digest):
            raise fields.error([*base, "digests", "sha256"], f"must be a lowercase SHA-256, found {digest!r}")
        url = _check_file_url(fields, [*base, "url"], filename)
        files[filename] = PypiFile(filename, packagetype, size, digest, yanked, url)
    return PypiRelease(name, version, files)


class PypiRegistry:
    """Read-only PyPI access: JSON from pypi.org, file bytes from
    files.pythonhosted.org, each through its own single-host reader."""

    def __init__(self, metadata: RegistryReader | None = None, files: RegistryReader | None = None) -> None:
        self.metadata = metadata or RegistryReader(PYPI_HOST)
        self.files = files or RegistryReader(PYPI_FILES_HOST)

    def project(self, name: str) -> PypiProject | None:
        url = pypi_project_url(name)
        payload = self.metadata.json(url)
        return None if payload is None else parse_pypi_project(payload, name=name, source=url)

    def release(self, name: str, version: str) -> PypiRelease | None:
        url = pypi_version_url(name, version)
        payload = self.metadata.json(url)
        return None if payload is None else parse_pypi_release(payload, name=name, version=version, source=url)

    def compare(self, url: str, local: Path) -> Comparison | None:
        return self.files.compare(url, local)

    def state(self, name: str, version: str) -> tuple[PypiProject | None, PypiRelease | None]:
        """Both documents; any read or metadata error is a `RegistryRefusal`."""
        try:
            return self.project(name), self.release(name, version)
        except RegistryRefusal:
            raise
        except DistributionError as error:
            raise RegistryRefusal(error.where, error.message) from None


# ---------------------------------------------------------------------------
# PyPI plan
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class PypiPlan:
    """`files` maps each expected wheel to its receipt record; `staged` is
    the missing wheels a `publish` uploads (empty for every other action)."""

    action: str  # publish | complete | conflict | pending | failed
    name: str
    files: Mapping[str, Mapping[str, Any]]
    staged: tuple[str, ...]
    reason: str | None

    def as_json(self) -> dict[str, Any]:
        return {"action": self.action, "name": self.name, "staged": sorted(self.staged),
                "files": {name: dict(record) for name, record in sorted(self.files.items())}}


def _bundle_records(wheels: Mapping[str, Path]) -> dict[str, dict[str, Any]]:
    return {name: {"size": path.stat().st_size, "sha256": _sha256(path), "outcome": "missing", "remote_sha256": None}
            for name, path in sorted(wheels.items())}


def plan_pypi_publish(selection: Selection, wheels: Mapping[str, Path], project: PypiProject | None,
                      release: PypiRelease | None, *, compare: Callable[[str, Path], Comparison | None],
                      limits: Mapping[str, tuple[int, int]] = PYPI_STORAGE_LIMITS) -> PypiPlan:
    """Reuse, conflict, publish the missing wheels, or wait for a storage
    limit. `project` and `release` are `None` for a 404. Raises
    `RegistryRefusal` for a state no upload may join: a file the release
    never builds (any sdist, any other wheel), a yanked expected wheel, or
    metadata that disagrees with the bytes `compare` downloads."""
    name = selection.channels["uv"]
    expected = distribution.expected_registry_files(selection, "uv")
    if set(wheels) != expected:
        raise DistributionError("registries/uv", f"must hold exactly {sorted(expected)}, found {sorted(wheels)}")
    files = _bundle_records(wheels)
    where = pypi_version_url(name, selection.version)
    if release is not None:
        if project is None:
            raise RegistryRefusal(pypi_project_url(name), f"is missing (404), but {where} lists the version")
        unexpected = sorted(filename for filename, entry in release.files.items()
                            if filename not in expected or entry.packagetype != "bdist_wheel")
        if unexpected:
            sdists = sorted(filename for filename in unexpected if release.files[filename].packagetype == "sdist")
            detail = f", including source distributions {sdists}" if sdists else ""
            raise RegistryRefusal(where, f"lists files this release never builds: {unexpected}{detail}; "
                                         "no wheel is uploaded beside them")
        yanked = sorted(filename for filename, entry in release.files.items() if entry.yanked)
        if yanked:
            raise RegistryRefusal(where, f"has yanked {yanked}; a yanked file is never replaced, so fix it with a new version")
        for filename, entry in sorted(release.files.items()):
            comparison = compare(entry.url, wheels[filename])
            if comparison is None:
                raise RegistryRefusal(entry.url, f"is listed for {filename}, but the file is missing (404)")
            if (comparison.size, comparison.sha256) != (entry.size, entry.sha256):
                raise RegistryRefusal(entry.url, f"served {comparison.size} bytes with sha256 {comparison.sha256}, but the "
                                                 f"metadata records {entry.size} bytes with sha256 {entry.sha256}")
            files[filename].update(outcome="reused" if comparison.equal else "conflict", remote_sha256=comparison.sha256)
    conflicts = sorted(filename for filename, record in files.items() if record["outcome"] == "conflict")
    if conflicts:
        return PypiPlan("conflict", name, files, (), f"{name} {selection.version} already holds different bytes for "
                                                     f"{conflicts}; a published file is never overwritten")
    missing = sorted(filename for filename, record in files.items() if record["outcome"] == "missing")
    if not missing:
        return PypiPlan("complete", name, files, (), None)
    file_limit, project_limit = limits.get(name, (PYPI_FILE_LIMIT, PYPI_PROJECT_LIMIT))
    stored = project.stored if project is not None else 0
    adding = sum(files[filename]["size"] for filename in missing)
    problems = [f"{filename} is over the {file_limit}-byte per-file limit"
                for filename in missing if files[filename]["size"] > file_limit]
    if stored + adding > project_limit:
        problems.append(f"the project would hold {stored + adding} bytes ({stored} stored plus {adding} to upload), "
                        f"over its {project_limit}-byte limit")
    if problems:
        sizes = ", ".join(f"{filename} {files[filename]['size']} bytes" for filename in missing)
        return PypiPlan("pending", name, files, (), f"{'; '.join(problems)} (missing wheels: {sizes}); nothing was "
                                                    "uploaded. Request a PyPI limit increase, record it in "
                                                    "PYPI_STORAGE_LIMITS, and recover with this bundle")
    return PypiPlan("publish", name, files, tuple(missing), None)


# ---------------------------------------------------------------------------
# PyPI publisher: staging before the action, reconciliation after it
# ---------------------------------------------------------------------------


def _pypi_stable(selection: Selection) -> None:
    distribution.require_registry_stable(["uv"], selection.version, selection.prerelease,
                                         version_where="selection: version", release_where="selection: prerelease")


def _clear_stage(stage: Path, names: Iterable[str]) -> None:
    for name in names:
        (stage / name).unlink(missing_ok=True)


def prepare_pypi(selection: Selection, wheels: Mapping[str, Path], *, registry: PypiRegistry,
                 authorize: Callable[[], None], stage: Path, run_id: int,
                 limits: Mapping[str, tuple[int, int]] = PYPI_STORAGE_LIMITS) -> tuple[int, PypiPlan, dict[str, Any]]:
    """Plan the upload and copy only the missing wheels, each re-verified,
    into the empty `stage`; return `(exit status, plan, pre-write receipt)`.
    `authorize` runs before the registry read and, after staging, as the
    last check before the upload action; when anything after staging fails,
    `stage` is left empty."""
    if "uv" not in selection.channels:
        raise DistributionError("selection: channels.uv", "is not enabled; nothing publishes to PyPI")
    name = selection.channels["uv"]
    planned: PypiPlan | None = None

    def result(code: int, plan: PypiPlan, blocker: str) -> tuple[int, PypiPlan, dict[str, Any]]:
        status = receipt_status([record["outcome"] for record in plan.files.values()], blocker)
        return code, plan, publication_receipt(selection, "uv", plan.files, run_id=run_id, route=None, dist_tag=None,
                                               status=status, reason=plan.reason)

    def refused(code: int, action: str, error: Exception) -> tuple[int, PypiPlan, dict[str, Any]]:
        files = planned.files if planned is not None else _bundle_records(wheels)
        return result(code, PypiPlan(action, name, files, (), str(error)), "pending" if action == "pending" else "failed")

    try:
        _require_publishable(selection, "uv")
        _pypi_stable(selection)
        authorize()
        planned = plan_pypi_publish(selection, wheels, *registry.state(name, selection.version),
                                    compare=registry.compare, limits=limits)
        if planned.action != "publish":
            code = {"complete": 0, "conflict": 1, "pending": 3}[planned.action]
            return result(code, planned, "pending" if planned.action == "pending" else "failed")
        try:
            for filename in planned.staged:
                copy = stage / filename
                shutil.copyfile(wheels[filename], copy)
                record = planned.files[filename]
                if (copy.stat().st_size, _sha256(copy)) != (record["size"], record["sha256"]):
                    raise DistributionError(copy.as_posix(), "differs from the bundle's verified wheel after copying")
            _pypi_stable(selection)
            authorize()
        except BaseException:
            _clear_stage(stage, planned.staged)
            raise
        reason = (f"staged {len(planned.staged)} missing wheel(s) for the upload action; this receipt precedes "
                  "the upload, and pypi-reconcile replaces it")
        return result(0, PypiPlan("publish", name, planned.files, planned.staged, reason), "failed")
    except RegistryRefusal as error:
        return refused(1, "failed", error)
    except PendingSetup as error:
        return refused(3, "pending", error)
    except (DistributionError, OSError) as error:
        return refused(2, "failed", error)


def parse_pypi_plan(payload: Any, *, selection: Selection, wheels: Mapping[str, Path], source: str) -> PypiPlan:
    """A plan `pypi-plan` wrote for this selection and these exact wheels."""
    fields = Fields(Document(source, payload))
    distribution._exact_keys(fields, [], frozenset({"action", "name", "staged", "files"}))
    action = fields.string(["action"])
    if action not in PYPI_ACTIONS:
        raise fields.error(["action"], f"must be one of {list(PYPI_ACTIONS)}, found {action!r}")
    name = fields.string(["name"])
    if name != selection.channels["uv"]:
        raise fields.error(["name"], f"is {name!r}, but the selection publishes {selection.channels['uv']!r}")
    bundle = _bundle_records(wheels)
    stored = fields.mapping(["files"])
    if set(stored) != set(bundle):
        raise fields.error(["files"], f"must list exactly {sorted(bundle)}, found {sorted(stored)}")
    files: dict[str, dict[str, Any]] = {}
    for filename, want in bundle.items():
        base = ["files", filename]
        distribution._receipt_keys(fields, base, distribution.PUBLICATION_FILE_FIELDS)
        for key, found in (("size", fields.integer([*base, "size"])), ("sha256", fields.string([*base, "sha256"]))):
            if found != want[key]:
                raise fields.error([*base, key], f"is {found!r}, not the bundled wheel's {want[key]!r}")
        outcome = fields.string([*base, "outcome"])
        if outcome not in ("reused", "missing", "conflict"):
            raise fields.error([*base, "outcome"], f"must be reused, missing, or conflict before an upload, found {outcome!r}")
        remote = fields.lookup([*base, "remote_sha256"])
        if remote is not None and (not isinstance(remote, str) or not _SHA256.fullmatch(remote)):
            raise fields.error([*base, "remote_sha256"], "must be null or a lowercase SHA-256")
        files[filename] = {**want, "outcome": outcome, "remote_sha256": remote}
    staged = fields.strings(["staged"], allow_empty=True)
    missing = sorted(filename for filename, record in files.items() if record["outcome"] == "missing")
    if staged != sorted(set(staged)) or not set(staged) <= set(missing):
        raise fields.error(["staged"], f"must be sorted, distinct wheels the plan found missing ({missing}), found {staged}")
    if bool(staged) != (action == "publish"):
        raise fields.error(["staged"], f"must be nonempty exactly for a publish plan; this one is {action!r}")
    return PypiPlan(action, name, files, tuple(staged), None)


def reconcile_pypi(selection: Selection, wheels: Mapping[str, Path], planned: PypiPlan, *, outcome: str,
                   registry: PypiRegistry, run_id: int, sleep: Callable[[float], None] = time.sleep) -> tuple[int, dict[str, Any]]:
    """Read-only reconciliation after the upload action, whatever its
    `outcome`; return `(exit status, final receipt)`. Every expected wheel's
    bytes are compared again, polling while a staged wheel is missing. Only
    byte equality counts: a failed action whose wheels all appeared
    (a concurrent identical upload) is complete, a successful one whose
    wheels never appeared is not, and a failed one that placed none of the
    staged wheels is pending setup."""
    if outcome not in ACTION_OUTCOMES:
        raise DistributionError("--action-outcome", f"must be one of {list(ACTION_OUTCOMES)}, found {outcome!r}")
    name = selection.channels["uv"]
    attempted = outcome != "skipped"
    reads = len(POLL_WAITS) + 1 if attempted and planned.staged else 1
    current: PypiPlan | None = None
    last: str | None = None
    for index in range(reads):
        if index:
            sleep(POLL_WAITS[index - 1])
        try:
            current = plan_pypi_publish(selection, wheels, *registry.state(name, selection.version), compare=registry.compare)
            last = None
        except DistributionError as error:
            current, last = None, str(error)
            continue
        if current.action in ("complete", "conflict"):
            break
    files = {filename: dict(record) for filename, record in (current or planned).files.items()}
    if current is None:
        for record in files.values():
            record.update(outcome="missing", remote_sha256=None)
    for filename in planned.staged if attempted else ():
        if files[filename]["outcome"] == "reused":
            files[filename]["outcome"] = "uploaded"
    status = receipt_status([record["outcome"] for record in files.values()], "pending" if planned.action == "pending" else "failed")
    done = {"uploaded", "reused"}
    if status == "complete":
        code, reason = 0, None
    elif status == "conflict":
        conflicts = sorted(filename for filename, record in files.items() if record["outcome"] == "conflict")
        code, reason = 1, f"PyPI holds different bytes for {conflicts}; the upload action reported {outcome}"
    elif last is not None:
        code, reason = 1, f"the last of {reads} registry read(s) failed after the upload action reported {outcome}: {last}"
    else:
        absent = sorted(filename for filename, record in files.items() if record["outcome"] not in done)
        refused = outcome == "failure" and not any(files[filename]["outcome"] in done for filename in planned.staged)
        if refused:
            # PyPI refused the whole upload. Its answer (no matching trusted
            # publisher, a storage limit) is in the action's log only; both
            # are setup the operator completes before recovering with this bundle.
            status = "pending"
        code = 3 if status == "pending" else 1
        if not attempted:
            reason = f"the upload action did not run ({planned.action} plan); {absent} are not on PyPI"
        elif refused:
            reason = (f"the upload action failed and PyPI holds none of {sorted(planned.staged)} after {reads} reads; read "
                      "the action's log for PyPI's answer (a missing trusted publisher or a storage limit), complete that "
                      "setup, and recover with this bundle")
        else:
            reason = (f"{absent} still missing after {reads} reads; the upload action reported {outcome}, and a quota "
                      "or other PyPI rejection shows only in the action's log")
    return code, publication_receipt(selection, "uv", files, run_id=run_id, route="trusted" if attempted else None,
                                     dist_tag=None, status=status, reason=reason)


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------


def _load(path: Path) -> Any:
    try:
        data = path.read_bytes()
    except OSError as error:
        raise DistributionError(path.as_posix(), f"cannot read: {error}") from None
    return distribution.load_json(data, source=path.as_posix())


def _run_id(env: Mapping[str, str], *, required: bool) -> int | None:
    text = env.get("GITHUB_RUN_ID")
    if not text:
        if required:
            raise DistributionError("GITHUB_RUN_ID", "is required; the receipt names this run")
        return None
    if not text.isdigit() or int(text) <= 0:
        raise DistributionError("GITHUB_RUN_ID", f"must be a positive integer, found {text!r}")
    return int(text)


def _registry_payload(args: argparse.Namespace, selection: Selection, run_id: int | None, channel: str) -> dict[str, Path]:
    """The checked bundle's `channel` payload: exactly the files the fresh
    selection expects, by filename."""
    if channel not in selection.channels:
        raise DistributionError(f"{args.selection.as_posix()}: channels.{channel}", "is not enabled")
    if (args.bundle_run is None) != (args.bundle_jobs is None):
        raise DistributionError("--bundle-run", "and --bundle-jobs are given together or not at all")
    run = _load(args.bundle_run) if args.bundle_run else None
    jobs = _load(args.bundle_jobs) if args.bundle_jobs else None
    bundle = distribution.check_bundle(args.bundle, selection, current_run_id=run_id, run=run, jobs=jobs,
                                       run_source=str(args.bundle_run), jobs_source=str(args.bundle_jobs))
    files = bundle.registries.get(channel, {})
    expected = distribution.expected_registry_files(selection, channel)
    if set(files) != expected:
        raise DistributionError(f"{args.bundle.as_posix()}: registries/{channel}", f"must hold exactly {sorted(expected)}, found {sorted(files)}")
    return files


def _npm_payload(args: argparse.Namespace, selection: Selection, run_id: int | None) -> Path:
    return _registry_payload(args, selection, run_id, "npm")[distribution.npm_package_name(selection.package)]


def _fresh_stage(stage: Path) -> None:
    """The action uploads everything in `stage`, so it must start empty."""
    try:
        stage.mkdir(parents=True, exist_ok=True)
        entries = sorted(entry.name for entry in stage.iterdir())
    except OSError as error:
        raise DistributionError(stage.as_posix(), f"cannot prepare the stage directory: {error}") from None
    if entries:
        raise DistributionError(stage.as_posix(), f"must be a fresh, empty directory; it holds {entries}")


def _write_outputs(outputs: Sequence[tuple[Path, Any]]) -> str | None:
    for path, value in outputs:
        text = distribution.render_json(value)
        try:
            path.write_bytes(text)
        except OSError as error:
            return f"{path.as_posix()}: cannot write: {error}"
    return None


def _pypi_main(args: argparse.Namespace, env: Mapping[str, str], transport: Transport, sleep: Callable[[float], None]) -> int:
    registry = PypiRegistry(RegistryReader(PYPI_HOST, transport=transport, sleep=sleep),
                            RegistryReader(PYPI_FILES_HOST, transport=transport, sleep=sleep))
    try:
        selection = Selection.from_json(_load(args.selection), source=args.selection.as_posix())
        _require_publishable(selection, "uv")
        _pypi_stable(selection)
        run_id = _run_id(env, required=True)
        assert run_id is not None
        wheels = _registry_payload(args, selection, run_id, "uv")
        if args.command == "pypi-reconcile":
            planned = parse_pypi_plan(_load(args.plan), selection=selection, wheels=wheels, source=args.plan.as_posix())
            code, receipt = reconcile_pypi(selection, wheels, planned, outcome=args.action_outcome, registry=registry,
                                           run_id=run_id, sleep=sleep)
        else:
            _fresh_stage(args.stage)
    except PendingSetup as error:
        print(f"registry-publish: {error}", file=sys.stderr)
        return 3
    except DistributionError as error:
        print(f"registry-publish: {error}", file=sys.stderr)
        return 2

    if args.command == "pypi-plan":
        checks: list[Callable[[], None]] = []

        def authorize() -> None:
            # Built on first use, inside `prepare_pypi`, so its own failures land in the receipt.
            if not checks:
                checks.append(distribution.registry_authorizer(selection, "uv", current_root=args.current_root, env=env,
                                                               evidence_client=args.evidence_client))
            checks[0]()

        code, plan, receipt = prepare_pypi(selection, wheels, registry=registry, authorize=authorize, stage=args.stage,
                                           run_id=run_id)
        sys.stdout.write(distribution.render_json(plan.as_json()).decode("utf-8"))
        failure = _write_outputs([(args.receipt, receipt), (args.plan_out, plan.as_json())])
        if failure:
            _clear_stage(args.stage, plan.staged)
    else:
        sys.stdout.write(distribution.render_json(receipt).decode("utf-8"))
        failure = _write_outputs([(args.receipt, receipt)])
    if failure:
        print(f"registry-publish: {failure}", file=sys.stderr)
        return code or 2
    if code and receipt["reason"]:
        print(f"registry-publish: {receipt['status']}: {receipt['reason']}", file=sys.stderr)
    return code


def _parse_args(argv: Sequence[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    commands = parser.add_subparsers(dest="command", required=True)
    plan = commands.add_parser("npm-plan", help="read-only: reuse, conflict, or publish, and through which route")
    publish = commands.add_parser("npm", help="publish the bundle's npm package once and write the receipt")
    pypi_plan = commands.add_parser("pypi-plan", help="authorize, plan, and stage only the missing verified wheels")
    pypi_reconcile = commands.add_parser("pypi-reconcile", help="read-only: reconcile PyPI after the upload action")
    for command in (plan, publish, pypi_plan, pypi_reconcile):
        command.add_argument("--selection", type=Path, required=True, help="the fresh preflight selection")
        command.add_argument("--bundle", type=Path, required=True)
        command.add_argument("--bundle-run", type=Path, help="the bundle's run document, when it came from another run")
        command.add_argument("--bundle-jobs", type=Path, help="that run's jobs document")
    plan.add_argument("--output", type=Path)
    publish.add_argument("--route", choices=ROUTES, required=True)
    for command in (publish, pypi_plan):
        command.add_argument("--current-root", type=Path, required=True, help="a checkout to fetch canonical main into")
        command.add_argument("--evidence-client", help="the evidence client used for the publication proof")
    pypi_plan.add_argument("--stage", type=Path, required=True, help="a fresh, empty directory the upload action reads")
    pypi_plan.add_argument("--plan-out", type=Path, required=True)
    pypi_reconcile.add_argument("--plan", type=Path, required=True, help="the plan pypi-plan wrote")
    pypi_reconcile.add_argument("--action-outcome", choices=ACTION_OUTCOMES, required=True,
                                help="the upload step's outcome (`steps.<id>.outcome`)")
    for command in (publish, pypi_plan, pypi_reconcile):
        command.add_argument("--receipt", type=Path, required=True)
    return parser.parse_args(argv)


def main(argv: Sequence[str] | None = None, *, env: Mapping[str, str] | None = None,
         transport: Transport = urllib_transport, runner: Runner = run_npm,
         sleep: Callable[[float], None] = time.sleep) -> int:
    args = _parse_args(sys.argv[1:] if argv is None else argv)
    env = os.environ if env is None else env
    if args.command in ("pypi-plan", "pypi-reconcile"):
        return _pypi_main(args, env, transport, sleep)
    registry = NpmRegistry(RegistryReader(NPM_HOST, transport=transport, sleep=sleep))
    try:
        selection = Selection.from_json(_load(args.selection), source=args.selection.as_posix())
        if args.command == "npm-plan":
            tgz = _npm_payload(args, selection, _run_id(env, required=False))
            plan = plan_npm_publish(selection, tgz, registry.packument(selection.channels["npm"], selection.version),
                                    compare=registry.compare)
            text = distribution.render_json(plan.as_json())
            sys.stdout.write(text.decode("utf-8"))
            if args.output:
                args.output.write_bytes(text)
            return 1 if plan.action == "conflict" else 0
        _require_publishable(selection)
        run_id = _run_id(env, required=True)
        assert run_id is not None
        tgz = _npm_payload(args, selection, run_id)
    except PendingSetup as error:
        print(f"registry-publish: {error}", file=sys.stderr)
        return 3
    except DistributionError as error:
        print(f"registry-publish: {error}", file=sys.stderr)
        return 2

    checks: list[Callable[[], None]] = []

    def authorize() -> None:
        # Built on first use, inside `publish_npm`, so its own failures land in the receipt.
        if not checks:
            checks.append(distribution.registry_authorizer(selection, "npm", current_root=args.current_root, env=env,
                                                           evidence_client=args.evidence_client))
        checks[0]()

    code, receipt = publish_npm(selection, tgz, route=args.route, registry=registry, authorize=authorize,
                                env=env, run_id=run_id, runner=runner, sleep=sleep)
    text = distribution.render_json(receipt)
    sys.stdout.write(text.decode("utf-8"))
    try:
        args.receipt.write_bytes(text)
    except OSError as error:
        print(f"registry-publish: {args.receipt.as_posix()}: cannot write the receipt: {error}", file=sys.stderr)
        return code or 2
    if receipt["reason"]:
        print(f"registry-publish: {receipt['status']}: {receipt['reason']}", file=sys.stderr)
    return code


if __name__ == "__main__":
    sys.exit(main())
