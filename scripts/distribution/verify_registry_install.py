#!/usr/bin/env python3
"""Credential-free install proof of one registry channel on one target.

    verify_registry_install.py npm|uv --bundle DIR --selection PATH --target TARGET \\
        --mode public|fixture --out PATH [--environment native|wsl2] [--run-id ID]

The selection must name the channel and the target, and the bundle must pass
`distribution.check_bundle` against it. The bundle supplies what the install
is compared with: the target's release archive (whose command member is the
expected executable) and the channel's payload (npm's hardened package
tarball, uv's wheel for the target).

npm installs into a fresh temporary HOME, npm cache, global prefix, and empty
user and global npmrc, with every npm setting, token, and OIDC request variable
removed from the environment:

- `public` runs exactly `npm install --global --prefix DIR --registry
  https://registry.npmjs.org/ NAME@VERSION`, with no Node preload.
- `fixture` (the dry run) installs the bundle's hardened tarball with the same
  command and registry, loading `npm/fixture-route.js`, which answers only the
  wrapper's request for the canonical Release archive with the bundle's bytes.
  npm still resolves the wrapper's pinned `detect-libc` from the public
  registry, read-only.

Then the installed `package.json` must name NAME and VERSION, the prefix's
`bin/` must hold exactly the command, linked to the package's
`run-{command}.js`, the wrapper's `--version` must print VERSION, the
executable the wrapper extracted (`node_modules/.bin_real/{command}` in the
package) must have the SHA-256 of the archive's command member, and the
executable and the wrapper must exit with the same nonzero status for
`--no-such-distribution-option`. A host the hardened wrapper does not support
fails with the wrapper's refusal, which it prints before downloading.

uv must be the pinned uv 0.9.5 beside the running interpreter
(`{sys.executable}/../uv`, which `pinned-python.sh` and setup-dist install);
its absence is invalid input, and a `uv --version` that is not 0.9.5 is a
failure. It installs into a fresh temporary HOME, XDG directories,
`UV_CACHE_DIR`, `UV_TOOL_DIR`, and `UV_TOOL_BIN_DIR`, with every inherited
`UV_*`, `PIP_*`, `PYPI*`, `TWINE*`, `PYTHONPATH`, `PYTHONHOME`,
`VIRTUAL_ENV`, `NETRC`, token, password, and credential variable removed, and
managed Python downloads off. The tool environment is built on the running
interpreter:

- `public` runs exactly `uv --no-config tool install --no-build --python
  PYTHON --no-python-downloads --index-url https://pypi.org/simple
  NAME==VERSION`. uv 0.9.5's `tool install` has no `--only-binary`;
  `--no-build` is its spelling of "wheels only, never a source build".
- `fixture` (the dry run) runs the same command with `--offline` and the
  `file://` URL of a PEP 503 simple index written under the work directory,
  holding only the bundle's wheel for the target.

Then the tool bin directory must hold exactly the command, linked to the
tool environment's script, `{command} --version` must print VERSION, and the
script must have the SHA-256 of the archive's command member. A host no wheel
matches fails with uv's resolver refusal, named a no-compatible-wheel
failure; `--no-build` rules out a source build in its place.

The install receipt (`registry_install`, schema 1; read back by
`distribution.parse_install_receipt`) is written to `--out` for a pass and for
a failure. Exit 0 is a pass, 1 a failure (receipt written), and 2 invalid
input: a located message on stderr and no receipt, since nothing was
installed. The run id is `--run-id`, else `GITHUB_RUN_ID`, else null (a rig
run outside GitHub Actions).

POSIX hosts only: neither npm's global layout nor uv's tool layout checked
here is Windows's.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import platform
import shutil
import subprocess
import sys
import tempfile
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Callable, Mapping, Sequence

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "ci"))
import distribution as d  # noqa: E402

NPM_REGISTRY = "https://registry.npmjs.org/"
ROUTE_PRELOAD = Path(__file__).resolve().parent / "npm" / "fixture-route.js"
MODES = ("public", "fixture")
ENVIRONMENTS = ("native", "wsl2")
INVALID_OPTION = "--no-such-distribution-option"
PYPI_INDEX = "https://pypi.org/simple"
UV_VERSION = "0.9.5"
# uv 0.9.5's resolver wording when no wheel's platform tag matches the host:
# without a source distribution, and with one that `--no-build` refuses.
UV_NO_WHEEL = ("has no wheels with a matching platform tag", "has no usable wheels")

INSTALL_TIMEOUT = 600
COMMAND_TIMEOUT = 60
# The status recorded for a step killed at its timeout, as timeout(1) reports.
TIMEOUT_STATUS = 124

Runner = Callable[..., subprocess.CompletedProcess]


class VerificationFailed(Exception):
    """The install ran, and its result does not meet the channel contract."""


# ---------------------------------------------------------------------------
# Inputs shared by every channel


@dataclass(frozen=True)
class Inputs:
    channel: str
    mode: str
    environment: str
    target: str
    run_id: int | None
    selection: d.Selection
    bundle: d.Bundle


def host_target() -> str | None:
    """This host's distribution target by OS and CPU alone, or None; the
    wrapper itself judges the platform floors."""
    machine = {"arm64": "aarch64", "aarch64": "aarch64", "x86_64": "x86_64", "AMD64": "x86_64"}.get(platform.machine())
    system = {"Darwin": "apple-darwin", "Linux": "unknown-linux-gnu"}.get(platform.system())
    return f"{machine}-{system}" if machine and system else None


def parse_run_id(value: str | None, where: str) -> int | None:
    if value is None:
        return None
    if not value.isdigit() or int(value) <= 0:
        raise d.DistributionError(where, f"must be a positive workflow run id, found {value!r}")
    return int(value)


def load_inputs(channel: str, *, bundle: Path, selection: Path, target: str, mode: str, environment: str,
                run_id: int | None) -> Inputs:
    """Raises `DistributionError` for any invalid input."""
    chosen = d.Selection.from_json(d.load_json(d._read_file(selection), source=selection.as_posix()),
                                   source=selection.as_posix())
    if channel not in chosen.channels:
        raise d.DistributionError(f"{selection.as_posix()}: channels.{channel}", "is absent; the selection does not publish this channel")
    if target not in chosen.targets:
        raise d.DistributionError("--target", f"{target!r} is not one of the selection's targets {list(chosen.targets)}")
    host = host_target()
    if host is not None and host != target:
        # The wrapper would select this host's archive instead, which is not
        # the one under test and which the dry run would fetch from GitHub.
        raise d.DistributionError("--target", f"is {target}, but this host installs {host}")
    # The install job runs after the Package job and the publisher, which
    # prove the bundle's origin run (check-bundle, check_bundle_run). Here the
    # bundle only supplies the bytes to compare with, so it is checked for
    # content and identity against its own recorded run.
    record = bundle / d.BUNDLE_RECORD
    recorded = d.load_json(d._read_file(record), source=record.as_posix()) if record.is_file() else None
    own_run = recorded.get("run_id") if isinstance(recorded, dict) else None
    checked = d.check_bundle(bundle, chosen, current_run_id=own_run if isinstance(own_run, int) else None)
    return Inputs(channel, mode, environment, target, run_id, chosen, checked)


# ---------------------------------------------------------------------------
# Receipt and transcript


@dataclass
class Session:
    """Every external command a verification runs, in order, for the receipt."""

    runner: Runner
    env: Mapping[str, str]
    cwd: Path
    transcript: list[dict[str, Any]] = field(default_factory=list)

    def run(self, argv: Sequence[str], *, timeout: int = COMMAND_TIMEOUT) -> subprocess.CompletedProcess:
        argv = [str(part) for part in argv]
        try:
            result = self.runner(argv, env=dict(self.env), cwd=str(self.cwd), stdin=subprocess.DEVNULL,
                                 capture_output=True, text=True, timeout=timeout)
        except subprocess.TimeoutExpired as error:
            self.transcript.append({"argv": argv, "exit": TIMEOUT_STATUS, "stdout": _text(error.stdout),
                                    "stderr": _text(error.stderr)})
            raise VerificationFailed(f"{argv[0]} did not finish within {timeout} s") from None
        except OSError as error:
            raise VerificationFailed(f"cannot run {argv[0]}: {error}") from None
        self.transcript.append({"argv": argv, "exit": result.returncode, "stdout": _text(result.stdout),
                                "stderr": _text(result.stderr)})
        return result


def _text(value: bytes | str | None) -> str:
    if value is None:
        return ""
    return value.decode("utf-8", "replace") if isinstance(value, bytes) else value


def receipt(inputs: Inputs, *, result: str, command_sha256: str | None, reason: str | None,
            transcript: list[dict[str, Any]]) -> dict[str, Any]:
    selection = inputs.selection
    return {
        "kind": "registry_install",
        "schema_version": 1,
        "channel": inputs.channel,
        "mode": inputs.mode,
        "environment": inputs.environment,
        "package": selection.package,
        "version": selection.version,
        "tag": selection.tag,
        "commit": selection.commit,
        "name": selection.channels[inputs.channel],
        "target": inputs.target,
        "run_id": inputs.run_id,
        "result": result,
        "command_sha256": command_sha256,
        "reason": reason,
        "transcript": transcript,
    }


def write_receipt(path: Path, value: Mapping[str, Any]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(d.render_json(value))


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        while chunk := handle.read(1 << 16):
            digest.update(chunk)
    return digest.hexdigest()


# ---------------------------------------------------------------------------
# npm


@dataclass(frozen=True)
class NpmPlan:
    """What one npm install is compared with, all from the checked bundle."""

    name: str
    version: str
    command: str
    package_tgz: Path
    # The bundle's release archive for the target: the bytes the dry run
    # serves and whose command member is the expected executable.
    archive: Path
    url: str
    command_sha256: str


def npm_plan(inputs: Inputs) -> NpmPlan:
    selection = inputs.selection
    archive_name = d.archive_name(selection.package, inputs.target)
    archive = inputs.bundle.assets[archive_name]
    return NpmPlan(
        name=selection.channels["npm"],
        version=selection.version,
        command=selection.command,
        package_tgz=inputs.bundle.registries["npm"][d.npm_package_name(selection.package)].resolve(),
        archive=archive.resolve(),
        url=f"{d.CANONICAL_URL}/releases/download/{selection.tag}/{archive_name}",
        command_sha256=d._archive_command_digest(selection, archive, inputs.target),
    )


def npm_install_argv(prefix: Path, spec: str) -> list[str]:
    return ["npm", "install", "--global", "--prefix", str(prefix), "--registry", NPM_REGISTRY, spec]


def _credential_or_npm_setting(key: str) -> bool:
    upper = key.upper()
    return (upper.startswith("NPM_CONFIG_") or (upper.startswith("NPM_") and "TOKEN" in upper)
            or upper == "NODE_AUTH_TOKEN" or upper.startswith("ACTIONS_ID_TOKEN_")
            or upper in {"GITHUB_TOKEN", "GH_TOKEN", "NODE_OPTIONS"} or upper.startswith("FIXTURE_ROUTE_"))


def npm_env(base: Mapping[str, str], work: Path, route: Mapping[str, str] | None) -> dict[str, str]:
    """`base` without any npm setting (`npm_config_*`, which includes every
    auth and token key), npm or Node auth token, GitHub token, OIDC request
    variable, Node preload, or dry-run route variable, isolated under `work`. `route` is the dry run's
    preload variables; public mode passes None and loads nothing."""
    env = {key: value for key, value in base.items() if not _credential_or_npm_setting(key)}
    for name in ("home", "npm-cache", "tmp"):
        (work / name).mkdir(parents=True, exist_ok=True)
    # npm refuses one file loaded as both the user and the global config.
    for name in ("user-npmrc", "global-npmrc"):
        (work / name).write_bytes(b"")
    env.update({
        "HOME": str(work / "home"),
        "TMPDIR": str(work / "tmp"),
        "npm_config_cache": str(work / "npm-cache"),
        "npm_config_userconfig": str(work / "user-npmrc"),
        "npm_config_globalconfig": str(work / "global-npmrc"),
        "npm_config_update_notifier": "false",
        "npm_config_fund": "false",
        "npm_config_audit": "false",
    })
    if route is not None:
        env.update(route)
        env["NODE_OPTIONS"] = f'--require "{ROUTE_PRELOAD}"'
    return env


def npm_failure(result: subprocess.CompletedProcess) -> str:
    """npm's own summary of a failed install, keeping the lifecycle script's
    message (the wrapper's refusal or checksum error) and dropping npm's
    bookkeeping lines."""
    bookkeeping = ("code ", "path ", "command ", "A complete log", "errno ", "syscall ")
    lines = [line.removeprefix("npm error").strip() for line in _text(result.stderr).splitlines()
             if line.startswith("npm error")]
    detail = [line for line in lines if line and line != "command failed" and not line.startswith(bookkeeping)]
    if not detail:
        detail = [line.strip() for line in _text(result.stderr).splitlines() if line.strip()][-5:]
    return f"npm install exited with status {result.returncode}: {' | '.join(detail[-12:]) or 'no error output'}"


def check_npm_install(plan: NpmPlan, prefix: Path, session: Session) -> str:
    """The post-install checks; returns the installed executable's digest."""
    package = prefix / "lib" / "node_modules" / plan.name
    manifest_path = package / "package.json"
    if not manifest_path.is_file():
        raise VerificationFailed(f"npm installed no {manifest_path.relative_to(prefix).as_posix()}")
    try:
        manifest = d.load_json(manifest_path.read_bytes(), source=manifest_path.as_posix())
    except (OSError, d.DistributionError) as error:
        raise VerificationFailed(f"the installed package.json is unreadable: {error}") from None
    found = (manifest.get("name"), manifest.get("version")) if isinstance(manifest, dict) else (None, None)
    if found != (plan.name, plan.version):
        raise VerificationFailed(f"the installed package.json names {found[0]!r} {found[1]!r}, not {plan.name} {plan.version}")

    bin_dir = prefix / "bin"
    exposed = sorted(entry.name for entry in bin_dir.iterdir()) if bin_dir.is_dir() else []
    if exposed != [plan.command]:
        raise VerificationFailed(f"{bin_dir.as_posix()} exposes {exposed}, not exactly [{plan.command!r}]")
    wrapper = bin_dir / plan.command
    run_js = package / f"run-{plan.command}.js"
    if os.path.realpath(wrapper) != os.path.realpath(run_js):
        raise VerificationFailed(f"{wrapper.as_posix()} resolves to {os.path.realpath(wrapper)}, not the package's {run_js.name}")

    version = session.run([wrapper, "--version"])
    if version.returncode != 0 or plan.version not in _text(version.stdout):
        raise VerificationFailed(f"`{plan.command} --version` exited {version.returncode} without printing {plan.version}")

    executable = package / "node_modules" / ".bin_real" / plan.command
    if executable.is_symlink() or not executable.is_file() or not os.access(executable, os.X_OK):
        raise VerificationFailed(f"the wrapper installed no executable {executable.as_posix()}")
    digest = sha256_file(executable)
    if digest != plan.command_sha256:
        raise VerificationFailed(f"the installed {plan.command} has SHA-256 {digest}, but the archive's member is {plan.command_sha256}",
                                 digest)

    direct = session.run([executable, INVALID_OPTION])
    wrapped = session.run([wrapper, INVALID_OPTION])
    if direct.returncode == 0 or direct.returncode != wrapped.returncode:
        raise VerificationFailed(f"{INVALID_OPTION} exits {direct.returncode} directly and {wrapped.returncode} through the wrapper; "
                                 "both must be the same nonzero status", digest)
    return digest


def verify_npm(inputs: Inputs, plan: NpmPlan, *, runner: Runner = subprocess.run,
               base_env: Mapping[str, str] | None = None, extra_env: Mapping[str, str] | None = None,
               work: Path | None = None) -> dict[str, Any]:
    """Install and check; returns the receipt. `extra_env` (applied last) and
    `work` (kept afterwards for inspection) exist for the tests: an offline
    npm cache, a fake host. Production callers pass neither."""
    keep = work is not None
    work = work if work is not None else Path(tempfile.mkdtemp(prefix="registry-install-npm-"))
    try:
        prefix = work / "prefix"
        prefix.mkdir()
        route_log = work / "fixture-route.log"
        route = None
        if inputs.mode == "fixture":
            route = {"FIXTURE_ROUTE_URL": plan.url, "FIXTURE_ROUTE_FILE": str(plan.archive),
                     "FIXTURE_ROUTE_LOG": str(route_log)}
        env = npm_env(os.environ if base_env is None else base_env, work, route)
        env.update(extra_env or {})
        session = Session(runner, env, work)
        spec = f"{plan.name}@{plan.version}" if inputs.mode == "public" else str(plan.package_tgz)
        digest = None
        try:
            installed = session.run(npm_install_argv(prefix, spec), timeout=INSTALL_TIMEOUT)
            if installed.returncode != 0:
                raise VerificationFailed(npm_failure(installed))
            digest = check_npm_install(plan, prefix, session)
            if route is not None:
                served = route_log.read_text(encoding="utf-8").splitlines() if route_log.is_file() else []
                if len(served) != 1:
                    raise VerificationFailed(f"the wrapper requested {plan.url} {len(served)} times through the dry-run route, not once")
        except VerificationFailed as failure:
            reached = failure.args[1] if len(failure.args) > 1 else digest
            return receipt(inputs, result="fail", command_sha256=reached, reason=str(failure.args[0]),
                           transcript=session.transcript)
        return receipt(inputs, result="pass", command_sha256=digest, reason=None, transcript=session.transcript)
    finally:
        if not keep:
            shutil.rmtree(work, ignore_errors=True)


def run_npm(inputs: Inputs, out: Path, **options: Any) -> int:
    result = verify_npm(inputs, npm_plan(inputs), **options)
    write_receipt(out, result)
    return 0 if result["result"] == "pass" else 1


# ---------------------------------------------------------------------------
# uv


@dataclass(frozen=True)
class UvPlan:
    """What one uv install is compared with, all from the checked bundle."""

    name: str
    version: str
    command: str
    # What the dry run's index serves: the bundle's wheel for the target.
    index_files: tuple[Path, ...]
    command_sha256: str
    uv: Path
    python: Path


def uv_plan(inputs: Inputs, *, uv: Path | None = None) -> UvPlan:
    """Raises `DistributionError` when the pinned uv is not installed."""
    selection = inputs.selection
    uv = uv if uv is not None else Path(sys.executable).parent / "uv"
    if not (uv.is_file() and os.access(uv, os.X_OK)):
        raise d.DistributionError(uv.as_posix(), f"is not an executable; install the pinned uv {UV_VERSION} beside "
                                  f"{sys.executable} (scripts/distribution/requirements-uv.txt)")
    archive = inputs.bundle.assets[d.archive_name(selection.package, inputs.target)]
    return UvPlan(
        name=selection.channels["uv"],
        version=selection.version,
        command=selection.command,
        index_files=(inputs.bundle.registries["uv"][d.wheel_name(selection, inputs.target)].resolve(),),
        command_sha256=d._archive_command_digest(selection, archive, inputs.target),
        uv=uv,
        python=Path(sys.executable),
    )


def uv_install_argv(plan: UvPlan, index_url: str, *, offline: bool) -> list[str]:
    return [str(plan.uv), "--no-config", "tool", "install", "--no-build", "--python", str(plan.python),
            "--no-python-downloads", "--index-url", index_url, *(["--offline"] if offline else []),
            f"{plan.name}=={plan.version}"]


def _credential_or_python_setting(key: str) -> bool:
    upper = key.upper()
    return (_credential_or_npm_setting(key) or upper.startswith(("UV_", "PIP_", "PYPI", "TWINE"))
            or any(word in upper for word in ("TOKEN", "PASSWORD", "CREDENTIAL", "SECRET"))
            or upper in {"PYTHONPATH", "PYTHONHOME", "VIRTUAL_ENV", "NETRC"})


def uv_env(base: Mapping[str, str], work: Path) -> dict[str, str]:
    """`base` without any uv, pip, PyPI, or twine setting, Python path,
    active virtual environment, netrc, or credential, isolated under `work`."""
    env = {key: value for key, value in base.items() if not _credential_or_python_setting(key)}
    dirs = {"HOME": "home", "TMPDIR": "tmp", "XDG_CONFIG_HOME": "xdg-config", "XDG_CACHE_HOME": "xdg-cache",
            "XDG_DATA_HOME": "xdg-data", "XDG_STATE_HOME": "xdg-state", "XDG_BIN_HOME": "xdg-bin",
            "UV_CACHE_DIR": "uv-cache", "UV_TOOL_DIR": "tools", "UV_TOOL_BIN_DIR": "bin",
            "UV_PYTHON_INSTALL_DIR": "python"}
    for key, name in dirs.items():
        (work / name).mkdir(parents=True, exist_ok=True)
        env[key] = str(work / name)
    env["UV_PYTHON_DOWNLOADS"] = "never"
    return env


def write_simple_index(root: Path, name: str, files: Sequence[Path]) -> str:
    """A PEP 503 project page for `name` serving copies of `files`; returns
    the index's `file://` URL."""
    project = root / name
    project.mkdir(parents=True)
    links = []
    for path in files:
        shutil.copyfile(path, project / path.name)
        links.append(f'<a href="{path.name}#sha256={sha256_file(path)}">{path.name}</a>')
    (project / "index.html").write_text("<!DOCTYPE html>\n<html><body>\n" + "\n".join(links) + "\n</body></html>\n",
                                        encoding="utf-8")
    return root.as_uri()


def uv_failure(plan: UvPlan, target: str, result: subprocess.CompletedProcess) -> str:
    message = " ".join(line.strip() for line in _text(result.stderr).splitlines() if line.strip()) or "no error output"
    summary = f"uv tool install exited with status {result.returncode}: {message}"
    if any(phrase in message for phrase in UV_NO_WHEEL):
        return f"no compatible wheel of {plan.name}=={plan.version} for {target}; {summary}"
    return summary


def check_uv_install(plan: UvPlan, tools: Path, bin_dir: Path, session: Session) -> str:
    """The post-install checks; returns the installed executable's digest."""
    exposed = sorted(entry.name for entry in bin_dir.iterdir()) if bin_dir.is_dir() else []
    if exposed != [plan.command]:
        raise VerificationFailed(f"{bin_dir.as_posix()} exposes {exposed}, not exactly [{plan.command!r}]")
    link = bin_dir / plan.command
    script = tools / plan.name / "bin" / plan.command
    executable = Path(os.path.realpath(script))
    if os.path.realpath(link) != str(executable):
        raise VerificationFailed(f"{link.as_posix()} resolves to {os.path.realpath(link)}, not the tool environment's {script.as_posix()}")
    if not executable.is_file() or not os.access(executable, os.X_OK):
        raise VerificationFailed(f"uv installed no executable {script.as_posix()}")

    version = session.run([link, "--version"])
    if version.returncode != 0 or plan.version not in _text(version.stdout):
        raise VerificationFailed(f"`{plan.command} --version` exited {version.returncode} without printing {plan.version}")

    digest = sha256_file(executable)
    if digest != plan.command_sha256:
        raise VerificationFailed(f"the installed {plan.command} has SHA-256 {digest}, but the archive's member is {plan.command_sha256}",
                                 digest)
    return digest



def is_pinned_uv(version_output: str) -> bool:
    """`uv --version` names the pin: `uv 0.9.5`, which macOS builds follow
    with `(commit date)` and the Linux wheels print alone."""
    words = version_output.split("\n", 1)[0].split()
    return words[:2] == ["uv", UV_VERSION]

def verify_uv(inputs: Inputs, plan: UvPlan, *, runner: Runner = subprocess.run,
              base_env: Mapping[str, str] | None = None, extra_env: Mapping[str, str] | None = None,
              work: Path | None = None) -> dict[str, Any]:
    """Install and check; returns the receipt. `extra_env` (applied last) and
    `work` (kept afterwards for inspection) exist for the tests. Production
    callers pass neither."""
    keep = work is not None
    work = work if work is not None else Path(tempfile.mkdtemp(prefix="registry-install-uv-"))
    try:
        env = uv_env(os.environ if base_env is None else base_env, work)
        env.update(extra_env or {})
        session = Session(runner, env, work)
        fixture = inputs.mode == "fixture"
        index_url = write_simple_index(work / "index", plan.name, plan.index_files) if fixture else PYPI_INDEX
        digest = None
        try:
            found = session.run([plan.uv, "--version"])
            if found.returncode != 0 or not is_pinned_uv(_text(found.stdout)):
                raise VerificationFailed(f"{plan.uv} is {_text(found.stdout).strip() or 'unknown'!r} (exit {found.returncode}), "
                                         f"not the pinned uv {UV_VERSION}")
            installed = session.run(uv_install_argv(plan, index_url, offline=fixture), timeout=INSTALL_TIMEOUT)
            if installed.returncode != 0:
                raise VerificationFailed(uv_failure(plan, inputs.target, installed))
            digest = check_uv_install(plan, Path(env["UV_TOOL_DIR"]), Path(env["UV_TOOL_BIN_DIR"]), session)
        except VerificationFailed as failure:
            reached = failure.args[1] if len(failure.args) > 1 else digest
            return receipt(inputs, result="fail", command_sha256=reached, reason=str(failure.args[0]),
                           transcript=session.transcript)
        return receipt(inputs, result="pass", command_sha256=digest, reason=None, transcript=session.transcript)
    finally:
        if not keep:
            shutil.rmtree(work, ignore_errors=True)


def run_uv(inputs: Inputs, out: Path, *, uv: Path | None = None, **options: Any) -> int:
    try:
        plan = uv_plan(inputs, uv=uv)
    except d.DistributionError as error:
        print(f"error: {error}", file=sys.stderr)
        return 2
    result = verify_uv(inputs, plan, **options)
    write_receipt(out, result)
    return 0 if result["result"] == "pass" else 1


CHANNELS: Mapping[str, Callable[..., int]] = {"npm": run_npm, "uv": run_uv}


# ---------------------------------------------------------------------------
# CLI


def _parse_args(argv: Sequence[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    channels = parser.add_subparsers(dest="channel", required=True)
    # One literal parser per channel, so the workflow contract can read the
    # subcommands this script dispatches.
    parsers = {"npm": channels.add_parser("npm", help="install and check the npm package on this host"),
               "uv": channels.add_parser("uv", help="install and check the PyPI wheel with uv on this host")}
    if set(parsers) != set(CHANNELS):
        raise AssertionError(f"parsers {sorted(parsers)} do not match CHANNELS {sorted(CHANNELS)}")
    for sub in parsers.values():
        sub.add_argument("--bundle", type=Path, required=True, help="the checked distribution bundle directory")
        sub.add_argument("--selection", type=Path, required=True, help="the fresh selection JSON")
        sub.add_argument("--target", required=True, help="this host's distribution target")
        sub.add_argument("--mode", choices=MODES, required=True,
                         help="public: the live registry; fixture: the bundle's bytes (dry run)")
        sub.add_argument("--out", type=Path, required=True, help="the install receipt to write")
        sub.add_argument("--environment", choices=ENVIRONMENTS, default="native")
        sub.add_argument("--run-id", help="workflow run id (default: GITHUB_RUN_ID, else null)")
    return parser.parse_args(argv)


def main(argv: Sequence[str] | None = None, *, env: Mapping[str, str] | None = None, **options: Any) -> int:
    args = _parse_args(sys.argv[1:] if argv is None else argv)
    env = os.environ if env is None else env
    try:
        run_id = (parse_run_id(args.run_id, "--run-id") if args.run_id is not None
                  else parse_run_id(env.get("GITHUB_RUN_ID") or None, "GITHUB_RUN_ID"))
        inputs = load_inputs(args.channel, bundle=args.bundle, selection=args.selection, target=args.target,
                             mode=args.mode, environment=args.environment, run_id=run_id)
    except d.DistributionError as error:
        print(f"error: {error}", file=sys.stderr)
        return 2
    return CHANNELS[args.channel](inputs, args.out, base_env=env, **options)


if __name__ == "__main__":
    sys.exit(main())
