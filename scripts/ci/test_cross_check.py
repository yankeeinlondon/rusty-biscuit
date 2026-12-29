#!/usr/bin/env python3
"""Exercise the real `scripts/cross-check.sh` with stubbed SSH, without a host.

The script's whole product is the remote script it generates and ships, so that
is what these fixtures capture: `ssh` and `scp` are stubs that record their
arguments and stage the shipped files, and every assertion is about the bytes a
build host would actually have run.

One part is executed rather than read: `CrossCheckSourceIdentityTests` runs the
shipped prelude against a real clone, because "every host lands on `plan.head`
with a clean tree" is the precondition `ci-build produce` enforces, and a test
that only reads the generated text cannot tell whether it holds.

What cannot be asserted here — that the remote TIER works on a real machine —
is `just cross-check`'s own job. What can be asserted, and is, is that the
sequence it ships is the producer/consumer contract CI uses rather than a
second implementation of it.
"""

from __future__ import annotations

import base64
import json
import os
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path
from typing import Callable

sys.path.insert(0, str(Path(__file__).resolve().parent))

import companion_suites  # noqa: E402
import evidence_client  # noqa: E402
import plan_fixtures  # noqa: E402
import schema  # noqa: E402
from real_planner import real_planner  # noqa: E402
from row_tests import assert_rows_have_tests, stamp_row_tests  # noqa: E402
from tool_guard import require_tools  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / "scripts" / "cross-check.sh"
HOSTS_SCRIPT = ROOT / "scripts" / "cross-check-hosts.sh"
LAUNCHER = ROOT / "scripts" / "ci" / "ci-planner.sh"
PACKAGE = "alpha"

#: What the stub planner writes wherever the real planner would write the head
#: it was given. Substituted at call time so `plan.head` is the revision the
#: script actually shipped.
HEAD_PLACEHOLDER = "b" * 40

#: Every SSH destination the script may be told about, and the OS each names.
HOSTS = {
    "linux": ("BUILD_LINUX", "build-linux"),
    "windows": ("BUILD_WIN", "build-win-native"),
    "wsl": ("BUILD_WSL", "build-win"),
    "macos": ("BUILD_MACOS", "build-mac"),
}

#: `ssh`/`scp` replacements: they append one JSON line per invocation and, for
#: `scp`, copy the shipped files where the fixture can read them. The one query
#: `ssh` answers is the host preparation: a Unix one (its script on stdin) is
#: EXECUTED under the fixture's remote home (and its `CODING_DIR`, when a test
#: sets one), so the layout and pruning policy is the shell's rather than the
#: stub's; a Windows one answers with the directory the fixture names.
SSH_STUB = """#!/usr/bin/env python3
import json, os, subprocess, sys
with open(os.environ['CROSS_CHECK_LOG'], 'a', encoding='utf-8') as log:
    log.write(json.dumps({'tool': 'ssh', 'argv': sys.argv[1:]}) + '\\n')
command = sys.argv[-1]
host = sys.argv[-2] if len(sys.argv) > 1 else ''
runs = json.loads(os.environ.get('CROSS_CHECK_REMOTE_RUNS', '{}'))
if host in runs and 'cross-check-' in command and ('.sh' in command or '.ps1' in command):
    # The remote run itself: replay what a real host printed and exited with.
    import signal, time
    run = runs[host]
    sys.stdout.write(run['output'].replace('{TREE}', os.environ.get('CROSS_CHECK_TREE', '')))
    sys.stdout.flush()
    if run.get('interrupt'):
        # Ctrl-C at the terminal reaches the whole foreground process group.
        signal.signal(signal.SIGINT, signal.SIG_DFL)
        os.killpg(os.getpgrp(), signal.SIGINT)
        time.sleep(30)
    raise SystemExit(run.get('exit', 0))
if '-EncodedCommand' in command:
    print('clone-dir: ' + os.environ['CROSS_CHECK_WIN_CLONE_DIR'])
elif command == 'bash -ls':
    env = {k: v for k, v in os.environ.items() if k != 'CODING_DIR'}
    env['HOME'] = os.environ['CROSS_CHECK_REMOTE_HOME']
    if os.environ.get('CROSS_CHECK_REMOTE_CODING_DIR'):
        env['CODING_DIR'] = os.environ['CROSS_CHECK_REMOTE_CODING_DIR']
    raise SystemExit(subprocess.run(['bash', '-c', command], env=env).returncode)
"""

#: A stand-in `evidence-client` (named by `BISCUIT_EVIDENCE_CLIENT`): it logs
#: each argv to `CROSS_CHECK_CLIENT_LOG` and answers from
#: `CROSS_CHECK_CLIENT` (`{authority, activation, predecessor, publish_exit}`,
#: where `activation` is the decision's state, `legacy` by default); an
#: `authority` of `garbage` prints an unreadable reading and decision.
CLIENT_STUB = """#!/usr/bin/env python3
import json, os, sys
with open(os.environ['CROSS_CHECK_CLIENT_LOG'], 'a', encoding='utf-8') as log:
    log.write(json.dumps(sys.argv[1:]) + '\\n')
answers = json.loads(os.environ['CROSS_CHECK_CLIENT'])
if sys.argv[1:3] == ['operator', 'cutover']:
    if answers['authority'] == 'garbage':
        print('not a reading')
    else:
        print(json.dumps({'authority': answers['authority'], 'kind': 'cutover_reading', 'schema_version': 1, 'repository_id': 1131837348,
                          'reason': 'fixture', 'source': 'canonical_main', 'commit': 'a'*40, 'state': answers['authority']}))
elif sys.argv[1:2] == ['activation']:
    if answers['authority'] == 'garbage':
        print('not a decision')
    else:
        state = answers.get('activation', 'legacy')
        active, refused = state == 'active', state == 'refused'
        reason = {'active': 'enabled', 'refused': 'runtime-not-capable'}.get(
            state, 'pin-not-capable' if answers['authority'] == 'r2' else 'authority-' + answers['authority'])
        print(json.dumps({'state': state, 'reason': reason, 'detail': 'fixture decision',
                          'authority': answers['authority'], 'plan_generation': 15 if active else 14,
                          'proof_writes': 'attempt-proof' if active else 'legacy',
                          'envelope_version': 2 if active else 1, 'credit': not refused, 'writes': not refused}))
elif sys.argv[1:2] == ['retry-predecessor']:
    print(answers.get('predecessor', ''))
elif sys.argv[1:2] == ['publish-receipt']:
    print('evidence-client: publish-receipt answered')
    raise SystemExit(answers.get('publish_exit', 0))
"""

#: What the Windows host answers for its clone directory, minus the offset.
WIN_CODING_DIR = "B:\\coding"


def origin_host() -> str:
    """This machine as the script names it: sanitized, lowercased, no `--`."""
    host = re.sub(r"[^A-Za-z0-9-]", "-", socket.gethostname().split(".")[0])
    return re.sub(r"-+", "-", host).lower()


def clone_offset(worktree: str = "main") -> str:
    """The `{host}--{worktree}` offset the script must derive for this machine."""
    return f"{origin_host()}--{re.sub(r'[^A-Za-z0-9._-]', '-', worktree).lower()}"

SCP_STUB = """#!/usr/bin/env python3
import json, os, shutil, sys
argv = sys.argv[1:]
with open(os.environ['CROSS_CHECK_LOG'], 'a', encoding='utf-8') as log:
    log.write(json.dumps({'tool': 'scp', 'argv': argv}) + '\\n')
positional = []
skip = False
for arg in argv:
    if skip:
        skip = False
        continue
    if arg == '-o':
        skip = True
        continue
    if not arg.startswith('-'):
        positional.append(arg)
if len(positional) >= 2 and ':' in positional[0] and ':' not in positional[-1]:
    # A fetch (`scp -r host:dir local/`): serve the directory the fixture names
    # for that host, or fail the way a remote that left nothing behind does.
    host, remote = positional[0].split(':', 1)
    source = json.loads(os.environ.get('CROSS_CHECK_FETCH_DIRS', '{}')).get(host)
    if not source:
        raise SystemExit(1)
    shutil.copytree(source, os.path.join(positional[-1], os.path.basename(remote.rstrip('/'))))
    raise SystemExit(0)
files = []
skip = False
for arg in argv:
    if skip:
        skip = False
        continue
    if arg == '-o':
        skip = True
        continue
    if arg.startswith('-') or ':' in arg:
        continue
    files.append(arg)
shipped = os.environ['CROSS_CHECK_SHIPPED']
os.makedirs(shipped, exist_ok=True)
for path in files:
    if not os.path.isfile(path):
        # A fetch of something the remote never produced — the receipt path's
        # "no JUnit report" branch.
        raise SystemExit(1)
    shutil.copyfile(path, os.path.join(shipped, os.path.basename(path)))
"""


def planner_stub(package: str, companions: tuple[str, ...] = ()) -> str:
    """A `ci-planner` (named by `BISCUIT_CI_PLANNER`) that answers one
    `select --all --resolved-plan` call with a fixed plan, and
    `compatibility --json` with the plan generations it reads.

    The real planner needs `cargo metadata` over a workspace; what the script
    consumes from it is `builds[]`, and `plan_fixtures` derives those as the
    planner does (`CrossCheckRealPlannerTests` runs the real one).
    `companions` are registry suite names attached to each L1 cell by the
    planner's rule (only the environment a suite declares gets it).
    """
    registry = companion_suites.load_registry()
    cells = [
        {
            "package": package,
            "area": "pkg",
            "environment": environment,
            "gate": "L1",
            "execution": "execute",
            "origin": "ci",
            "state": "pending",
            "reusable": True,
            "target_kinds": ["lib", "test"],
            "compile_coverage_from": "L1",
            "selection_reason": "selected by --all",
        }
        for environment in schema.ENVIRONMENTS
    ]
    for cell in cells:
        attached = companion_suites.companion_records(registry, list(companions), cell["environment"], "L1")
        if attached:
            cell["companions"] = attached
    plan = plan_fixtures.finalize_plan(
        {
            "schema_version": schema.RESOLVED_PLAN_SCHEMA_VERSION,
            "base": "a" * 40,
            "head": HEAD_PLACEHOLDER,
            "change_class": "full",
            # As the planner classifies the one source path, so the plan stays
            # valid for the publisher that reads it back
            # (`schema.validate_resolved_plan`).
            "change_inventory": {
                "diff_available": True,
                "paths": {
                    "configuration": [],
                    "documentation": [],
                    "source": [f"{package}/src/lib.rs"],
                    "other": [],
                },
                "counts": {"configuration": 0, "documentation": 0, "source": 1, "other": 0, "total": 1},
                "deleted": [],
            },
            "full_scope": True,
            "full_scope_gates": [],
            "areas": [
                {"area": "pkg", "selection_reason": "--all", "packages": [package]}
            ],
            "packages": [
                {
                    "package": package,
                    "area": "pkg",
                    "selection_reason": "--all",
                    "gates": ["lint", "L1"],
                    "targets": ["lib", "test"],
                    "tiers": ["L1"],
                    "test_args": "",
                    "check_args": f"-p {package}",
                    "l2_backends": [],
                    "runner_tools": [],
                    "archive_includes": [],
                    "sidecars": [],
                    "companion_suites": [],
                    "l1_include_slow": False,
                    "native": {},
                }
            ],
            "source_packages": [package],
            "reverse_dependencies": [],
            "environments": [
                {
                    "name": name,
                    "runner": "windows-latest" if name == "wsl2-ubuntu" else name,
                    "native_key": "ubuntu-latest" if name == "wsl2-ubuntu" else name,
                    "capabilities": {
                        "tmux": False,
                        "headless_browser": False,
                        "node_pnpm": False,
                        "archive_only": name == "wsl2-ubuntu",
                    },
                }
                for name in schema.ENVIRONMENTS
            ],
            "cells": cells,
            "accepted_evidence": [],
            "builds": [],
            "policy_gaps": [],
            "prohibited_cells": [],
            "job_estimate": 4,
            "preflight_os": ["ubuntu-latest"],
            "preflight_reason": "--all",
            "flags": {"ci_tooling": False},
        }
    )
    # The stub answers with the head it was ASKED for. `ci-build` binds every
    # archive to `plan.head`, so a fixture whose plan named a fixed revision
    # could not tell a correct orchestration from a broken one.
    return (
        "#!/usr/bin/env python3\n"
        "import json, os, sys\n"
        "argv = sys.argv[1:]\n"
        "if argv[:2] == ['compatibility', '--json']:\n"
        "    print(json.dumps({'kind': 'ci_planner_compatibility', 'plan_read': [10, 11]}))\n"
        "    raise SystemExit(0)\n"
        "if os.environ.get('CROSS_CHECK_PLANNER_LOG'):\n"
        "    with open(os.environ['CROSS_CHECK_PLANNER_LOG'], 'a', encoding='utf-8') as log:\n"
        "        log.write(json.dumps(argv) + '\\n')\n"
        f"head = argv[argv.index('--head') + 1] if '--head' in argv else {HEAD_PLACEHOLDER!r}\n"
        f"print({schema.canonical(plan)!r}.replace({HEAD_PLACEHOLDER!r}, head))\n"
    )


#: The smallest workspace the real planner plans: one member, `alpha`, its
#: lockfile, the toolchain file, and the frozen environments table the
#: `ci-push` fixture repositories also commit.
REAL_WORKSPACE = {
    "Cargo.toml": '[workspace]\nresolver = "3"\nmembers = ["alpha"]\n',
    "Cargo.lock": (
        "# This file is automatically @generated by Cargo.\n"
        "# It is not intended for manual editing.\n"
        'version = 4\n\n[[package]]\nname = "alpha"\nversion = "0.1.0"\n'
    ),
    "alpha/Cargo.toml": '[package]\nname = "alpha"\nversion = "0.1.0"\nedition = "2024"\n',
    "alpha/src/lib.rs": "pub fn alpha() {}\n",
    "rust-toolchain.toml": (ROOT / "rust-toolchain.toml").read_text(encoding="utf-8"),
    ".github/ci/environments.json": (
        ROOT / "scripts" / "ci" / "fixtures" / "pre-push" / "policy" / "environments.json"
    ).read_text(encoding="utf-8"),
}


class CrossCheckHarness(unittest.TestCase):
    """Runs the real script with stubbed `ssh`/`scp`; owns no assertions."""

    maxDiff = None

    def ship(
        self,
        os_name: str,
        *extra: str,
        prepare: Callable[[Path, Callable[..., str]], None] | None = None,
        replay: bool = False,
        coding_dir: str | None = None,
        worktree: str | None = None,
        remote_setup: Callable[[Path], None] | None = None,
        publisher: bool = False,
        declared: tuple[str, ...] | None = None,
        os_arg: str | None = None,
        remote_runs: dict[str, dict] | None = None,
        fetch_dirs: dict[str, Path] | None = None,
        client: dict | None = None,
        env: dict[str, str] | None = None,
        companions: tuple[str, ...] = (),
        real_planner: Path | None = None,
    ) -> dict:
        """Run the script for one OS and return everything it shipped.

        `prepare` is handed the fixture checkout and its `git` helper after the
        base commit is pushed, so a test can leave the tree dirty, ahead of the
        base, or both. `replay` then EXECUTES the shipped remote prelude against
        a fresh clone of the fixture's origin — the identity boundary itself,
        not an assertion about the text that implements it — and reports the
        revision that host ended up on. `coding_dir` is the remote host's
        `CODING_DIR`; `worktree` runs the script from a linked worktree of that
        name instead of the main checkout. `remote_setup` is handed the remote
        host's coding dir before the run, to plant existing clones there.

        `publisher` installs the REAL evidence tooling beside the stub planner,
        so the leg-end publication runs for real against the fixture's repository
        and bare origin; `remote_runs` (SSH destination -> `{output, exit,
        interrupt}`) replays what a rig printed for its run script, and
        `fetch_dirs` (destination -> directory) is what `scp -r` fetches from it.
        `declared` names every OS the environment declares and `os_arg` is the
        `--os` value (default: `os_name`). `client` configures evidence storage
        and installs `CLIENT_STUB` as the binary, answering as it says; without
        it every storage variable is removed, so the authority is `notes`.
        `env` adds the caller's own variables, such as `BISCUIT_TEST_NARROW`.
        `companions` names the registry suites the stub plan attaches.
        `real_planner` replaces the stub with that `ci-planner` binary and
        commits `REAL_WORKSPACE` (one member, `alpha`) for it to plan.
        """
        with tempfile.TemporaryDirectory(prefix="cross-check-") as temporary:
            root = Path(temporary)
            repo = root / "repo"
            bin_dir = root / "bin"
            shipped = root / "shipped"
            bin_dir.mkdir()
            (repo / "scripts" / "ci").mkdir(parents=True)
            shutil.copyfile(SCRIPT, repo / "scripts" / "cross-check.sh")
            # The script sources its clone-layout and pruning rules.
            shutil.copyfile(HOSTS_SCRIPT, repo / "scripts" / "cross-check-hosts.sh")
            shutil.copyfile(LAUNCHER, repo / "scripts" / "ci" / "ci-planner.sh")
            if publisher:
                # The real evidence tooling, with the gate-input policy
                # `local_evidence.py` reads beside itself.
                for module in (ROOT / "scripts" / "ci").glob("*.py"):
                    if not module.name.startswith("test_"):
                        shutil.copyfile(module, repo / "scripts" / "ci" / module.name)
                shutil.copyfile(
                    ROOT / "scripts" / "ci" / "gate-input-policy.json",
                    repo / "scripts" / "ci" / "gate-input-policy.json",
                )
            (repo / "README.md").write_text("fixture\n", encoding="utf-8")
            if real_planner is not None:
                for relative, content in REAL_WORKSPACE.items():
                    (repo / relative).parent.mkdir(parents=True, exist_ok=True)
                    (repo / relative).write_text(content, encoding="utf-8")

            def git(*args: str, cwd: Path = repo) -> str:
                return subprocess.run(
                    ["git", *args],
                    cwd=cwd,
                    check=True,
                    capture_output=True,
                    text=True,
                    env={
                        **os.environ,
                        "GIT_AUTHOR_NAME": "t",
                        "GIT_AUTHOR_EMAIL": "t@example.com",
                        "GIT_COMMITTER_NAME": "t",
                        "GIT_COMMITTER_EMAIL": "t@example.com",
                        "GIT_CONFIG_GLOBAL": "/dev/null",
                    },
                ).stdout.strip()

            git("init", "--quiet", "--initial-branch=main")
            git("add", "-A")
            git("commit", "--quiet", "-m", "fixture")
            origin = root / "origin.git"
            subprocess.run(
                ["git", "init", "--bare", "--quiet", str(origin)], check=True
            )
            git("remote", "add", "origin", str(origin))
            git("push", "--quiet", "origin", "main")
            git("fetch", "--quiet", "origin")
            if prepare is not None:
                prepare(repo, git)
            checkout = repo
            if worktree is not None:
                checkout = root / worktree
                git("worktree", "add", "--quiet", "-b", worktree, str(checkout))

            remote_coding = Path(coding_dir) if coding_dir else root / "remote-home" / "coding"
            if remote_setup is not None:
                remote_coding.mkdir(parents=True, exist_ok=True)
                remote_setup(remote_coding)

            planner = root / "planner" / "ci-planner"
            planner.parent.mkdir()
            planner.write_text(planner_stub(PACKAGE, companions=companions), encoding="utf-8")
            planner.chmod(0o755)
            for name, body in (("ssh", SSH_STUB), ("scp", SCP_STUB)):
                path = bin_dir / name
                path.write_text(body, encoding="utf-8")
                path.chmod(0o755)

            log = root / "calls.jsonl"
            environment = {
                **os.environ,
                "PATH": str(bin_dir) + os.pathsep + os.environ["PATH"],
                "CROSS_CHECK_LOG": str(log),
                "CROSS_CHECK_SHIPPED": str(shipped),
                "CROSS_CHECK_REMOTE_HOME": str(root / "remote-home"),
                "CROSS_CHECK_REMOTE_CODING_DIR": coding_dir or "",
                "CROSS_CHECK_WIN_CLONE_DIR": WIN_CODING_DIR
                + "\\"
                + clone_offset(worktree or "main"),
                "CROSS_CHECK_TREE": git("rev-parse", "HEAD^{tree}"),
                "CROSS_CHECK_REMOTE_RUNS": json.dumps(remote_runs or {}),
                "CROSS_CHECK_FETCH_DIRS": json.dumps(
                    {host: str(path) for host, path in (fetch_dirs or {}).items()}
                ),
                "BISCUIT_CI_EVIDENCE_DIR": str(root / "evidence"),
                "GIT_AUTHOR_NAME": "t",
                "GIT_AUTHOR_EMAIL": "t@example.com",
                "GIT_COMMITTER_NAME": "t",
                "GIT_COMMITTER_EMAIL": "t@example.com",
            }
            # The developer's own layout is not the remote's.
            environment.pop("CODING_DIR", None)
            for variable in tuple(name for name in environment if name.startswith("EVIDENCE_R2_")) + (evidence_client.BINARY_VARIABLE,):
                environment.pop(variable, None)
            client_log = root / "client.jsonl"
            planner_log = root / "planner.jsonl"
            stub = bin_dir / "evidence-client"
            stub.write_text(CLIENT_STUB, encoding="utf-8")
            stub.chmod(0o755)
            environment.update({
                evidence_client.BINARY_VARIABLE: str(stub),
                "EVIDENCE_R2_READ_BUCKET": "fixture",
                "CROSS_CHECK_CLIENT": json.dumps(client if client is not None else {"authority": "notes"}),
                "CROSS_CHECK_CLIENT_LOG": str(client_log),
                "CROSS_CHECK_PLANNER_LOG": str(planner_log),
                "BISCUIT_CI_PLANNER": str(real_planner or planner),
            })
            environment.pop("BISCUIT_TEST_NARROW", None)
            environment.pop("BISCUIT_TEST_SELECTORS", None)
            environment.update(env or {})
            for other, (variable, name) in HOSTS.items():
                environment[variable] = name
                if other not in (declared or (os_name,)):
                    environment.pop(variable, None)
            result = subprocess.run(
                [
                    "/bin/bash" if sys.platform == "darwin" else "bash",
                    str(checkout / "scripts" / "cross-check.sh"),
                    "--os",
                    os_arg or os_name,
                    PACKAGE,
                    *extra,
                ],
                cwd=checkout,
                env=environment,
                capture_output=True,
                text=True,
                timeout=120,
                start_new_session=True,
            )
            calls = [
                json.loads(line)
                for line in (log.read_text().splitlines() if log.is_file() else [])
            ]
            remote = ""
            for candidate in sorted(shipped.glob("cross-check-*")):
                if candidate.suffix in (".sh", ".ps1"):
                    remote = candidate.read_text()
            plan = ""
            for candidate in sorted(shipped.glob("*-plan.json")):
                plan = candidate.read_text()
            clone_dir = ""
            prefix = f"clone: {HOSTS[os_name][1]}:"
            for line in result.stdout.splitlines():
                if line.startswith(prefix):
                    clone_dir = line[len(prefix):]
            report = {
                "stdout": result.stdout,
                "clone_dir": clone_dir,
                "remote_entries": self.settled_entries(remote_coding),
                "stderr": result.stderr,
                "returncode": result.returncode,
                "calls": calls,
                "remote": remote,
                "plan": plan,
                "bundled": sorted(p.name for p in shipped.glob("*.bundle")),
                # The developer's own repository, after the run.
                "local_branch": git("rev-parse", "--abbrev-ref", "HEAD"),
                "local_status": git("status", "--porcelain"),
                "local_stash": git("stash", "list"),
                "local_refs": git("for-each-ref", "--format=%(refname)"),
                "notes": {
                    name: self.note_of(git, "refs/notes/ci-local/" + name)
                    for name in schema.ENVIRONMENTS
                },
                "remote_refs": subprocess.run(
                    ["git", "--git-dir", str(origin), "for-each-ref", "--format=%(refname)",
                     "refs/notes"],
                    capture_output=True, text=True,
                ).stdout.split(),
                "evidence": sorted(
                    str(p.relative_to(root / "evidence"))
                    for p in (root / "evidence").rglob("*") if p.is_file()
                ),
                "client_calls": [
                    json.loads(line)
                    for line in (client_log.read_text().splitlines() if client_log.is_file() else [])
                ],
                "planner_calls": [
                    json.loads(line)
                    for line in (planner_log.read_text().splitlines() if planner_log.is_file() else [])
                ],
            }
            if replay:
                report.update(self.replay_prelude(Path(clone_dir), shipped, remote))
            return report

    @staticmethod
    def note_of(git: Callable[..., str], ref: str) -> dict | None:
        """The collection on the fixture's HEAD under `ref`, or `None`."""
        try:
            return json.loads(git("notes", "--ref", ref, "show", "HEAD"))
        except subprocess.CalledProcessError:
            return None

    @staticmethod
    def settled_entries(coding: Path) -> list[str]:
        """The remote coding dir once this origin's background deletes finish."""
        if not coding.is_dir():
            return []
        mine = f".cross-check-trash--{origin_host()}--"
        deadline = time.monotonic() + 15
        while time.monotonic() < deadline:
            if not any(p.name.startswith(mine) for p in coding.iterdir()):
                break
            time.sleep(0.1)
        return sorted(p.name for p in coding.iterdir())

    def replay_prelude(self, clone_dir: Path, shipped: Path, remote: str) -> dict:
        """Run the shipped remote prelude on a fresh clone, as a host would.

        Everything up to and including the checkout, which is the whole of the
        source-identity contract: after this the host either IS `plan.head` with
        a clean tree, or `ci-build produce` refuses it.
        """
        marker = "\ngit checkout --quiet --detach '"
        self.assertIn(marker, remote, "the prelude must end by checking out one revision")
        prelude = remote[: remote.index("\n", remote.index(marker) + 1)] + "\n"

        # What `scp` delivers before the remote script runs, into the directory
        # the host resolved.
        for artifact in shipped.iterdir():
            shutil.copyfile(artifact, clone_dir / artifact.name)

        run = subprocess.run(
            ["/bin/bash" if sys.platform == "darwin" else "bash", "-c", prelude],
            cwd=clone_dir,
            env=os.environ,
            capture_output=True,
            text=True,
            timeout=120,
        )
        host_repo = clone_dir / "rusty-biscuit"
        if run.returncode != 0 or not host_repo.is_dir():
            return {
                "replay_returncode": run.returncode,
                "replay_stderr": run.stderr,
                "host_head": "",
                "host_dirty": "",
                "host_tracked": [],
                "host_readme": "",
            }

        def host_git(*args: str) -> str:
            return subprocess.run(
                ["git", *args],
                cwd=host_repo,
                check=True,
                capture_output=True,
                text=True,
                env={**os.environ, "GIT_CONFIG_GLOBAL": "/dev/null"},
            ).stdout.strip()

        return {
            "replay_returncode": run.returncode,
            "replay_stderr": run.stderr,
            "host_head": host_git("rev-parse", "HEAD"),
            "host_dirty": host_git("status", "--porcelain"),
            "host_tracked": host_git("ls-files").splitlines(),
            "host_readme": (host_repo / "README.md").read_text(encoding="utf-8"),
        }

    def expected_key(self, os_name: str) -> str:
        return plan_fixtures._key(PACKAGE, plan_fixtures.PRODUCER_OF[
            {"linux": "ubuntu-latest", "wsl": "wsl2-ubuntu",
             "macos": "macos-latest", "windows": "windows-latest"}[os_name]
        ])


#: Every `os/mode` leg that captures its checkout (WSL2 runs archives only).
CAPTURED_LEGS = [
    f"{os_name}/{mode}"
    for os_name in ("linux", "macos", "wsl", "windows")
    for mode in ("archive", "native")
    if (os_name, mode) != ("wsl", "native")
]

#: Under r2, each publisher exit code and the line it must print (`None`: no
#: refusal line at all).
R2_PUBLISHER_EXITS = {
    "3": None,
    "4": None,
    "7": "canonical evidence authority or inbox capability was unavailable (exit 7)",
    "9": "the publisher failed (exit 9)",
}

#: The fixture's `observation_notes.py` when its pushes must fail fast: the
#: real module (renamed beside it) with `publish` given a no-op backoff.
UNHURRIED_PUBLISHER = """\
import functools, importlib.util, sys
from pathlib import Path

spec = importlib.util.spec_from_file_location(
    "observation_notes", Path(__file__).with_name("observation_notes_unhurried.py")
)
module = importlib.util.module_from_spec(spec)
sys.modules["observation_notes"] = module
spec.loader.exec_module(module)
module.publish = functools.partial(module.publish, sleep=lambda _seconds: None)
if __name__ == "__main__":
    module.main()
"""


#: Every OS `cross-check` ships a leg to; one test per row where each row ships
#: a whole leg.
SHIPPED_OSES = ("linux", "windows", "wsl", "macos")

#: The OSes whose default leg runs a relocated archive.
ARCHIVE_OSES = ("wsl", "windows")

#: Unix legs and the environment each is published for.
UNIX_LEG_ENVIRONMENTS = {"linux": "ubuntu-latest", "macos": "macos-latest"}

#: The checkout states whose branch a leg names under r2: a named branch, and
#: a detached checkout, which names none.
R2_CHECKOUTS = ("feature_branch", "detached")

#: Legs that must run no companion suite: the OS, extra `cross-check`
#: arguments, whether the node suites are attached, and whether the run's exit
#: is asserted. The registry attaches these suites to `ubuntu-latest` alone; a
#: forwarded filter no plan names is smoke, so nothing is run for it. One test
#: per row, because each row ships a whole leg.
COMPANION_EXCLUSIONS: dict[str, tuple[str, tuple[str, ...], bool, bool]] = {
    "wsl": ("wsl", (), True, True),
    "macos": ("macos", (), True, True),
    "windows": ("windows", (), True, True),
    "filtered_linux": ("linux", ("level2_",), True, False),
    "linux_without_companions": ("linux", (), False, False),
}

#: Capture markers a remote leg may leave incomplete, `(before, after)`:
#: `None` means the marker is absent. One test per row, because each row runs
#: a whole rig leg.
INCOMPLETE_CAPTURES: dict[str, tuple[str | None, str | None]] = {
    "both_absent": (None, None),
    "before_unavailable": ("unavailable", "a" * 64),
    "after_unavailable": ("b" * 64, "unavailable"),
}


class CrossCheckShipTests(CrossCheckHarness):
    """What a build host is actually handed, per OS and per mode."""

    # -- the Unix hosts -----------------------------------------------------

    def test_each_unix_host_is_shipped_the_producer_consumer_sequence(self) -> None:
        for os_name in ("linux", "wsl", "macos"):
            with self.subTest(os=os_name):
                run = self.ship(os_name)
                self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
                remote = run["remote"]
                head = json.loads(run["plan"])["head"]
                key = self.expected_key(os_name)
                producer = {
                    "linux": "ubuntu-latest",
                    "wsl": "ubuntu-latest",
                    "macos": "macos-latest",
                }[os_name]
                environment = {
                    "linux": "ubuntu-latest",
                    "wsl": "wsl2-ubuntu",
                    "macos": "macos-latest",
                }[os_name]

                # The producer, named by the plan rather than by this script.
                self.assertIn(
                    f"produce --plan \"$plan\" --producer '{producer}' --key '{key}'",
                    remote,
                )
                # The verifier travels with what it verifies.
                self.assertIn('cp "$tool" "$out/tools/"', remote)
                # The transfer, into a directory the consumer owns.
                self.assertIn('cp -R "$out" "$consume/build"', remote)
                # A different checkout at the SAME revision the host is on,
                # named explicitly: the consumer's tree is the tree the archive
                # was bound to.
                self.assertIn(
                    f'git worktree add --detach --quiet "$src" \'{head}\'', remote
                )
                self.assertIn("mv target target.hold", remote)
                # Verification BEFORE the tier, and the tier in archive mode.
                verify = remote.index("just _ci_build_verify")
                test = remote.index("just _test ")
                self.assertLess(verify, test, "nothing may be extracted before the verdict")
                self.assertIn(
                    f"just _ci_build_verify \"$consume/build\" "
                    f"'build-{PACKAGE}-{producer}-{key}' '{environment}' \"$plan\"",
                    remote,
                )
                self.assertIn(
                    "--archive-file \"$archive_file\" --workspace-remap \"$src\"", remote
                )
                self.assertIn("BISCUIT_NEXTEST_BIN='cargo-nextest nextest'", remote)
                # The planner's key helper is the verifier the archive carried,
                # bound after it was verified and before any test runs.
                binding = 'export BISCUIT_CI_BUILD_BIN="$consume/build/tools/ci-build"'
                self.assertEqual(1, remote.count(binding), remote)
                self.assertLess(verify, remote.index(binding))
                self.assertLess(remote.index(binding), test)
                self.assertNotIn("BISCUIT_CI_BUILD_BIN=\"\\$", remote)
                # The markers the receipt is assembled from.
                for marker in (
                    "cross-check-tree:",
                    "cross-check-dirty:",
                    "cross-check-key:",
                    "cross-check-digest:",
                    "cross-check-exit:",
                    "cross-check-duration:",
                ):
                    self.assertIn(marker, remote)
                # And the plan it all reads from was shipped beside it.
                self.assertIn('"builds"', run["plan"])
                self.assertIn(key, run["plan"])

    def test_no_unix_consumer_can_reach_a_compiler_for_the_package(self) -> None:
        # The producer compiles; the consumer must not. `cargo` appears exactly
        # twice — the producer tool and the archive — and never as a test runner.
        for os_name in ("linux", "wsl", "macos"):
            with self.subTest(os=os_name):
                remote = self.ship(os_name)["remote"]
                self.assertNotIn("cargo nextest run", remote)
                self.assertNotIn("cargo test", remote)
                self.assertIn("cargo build --release --manifest-path scripts/Cargo.toml", remote)

    def test_the_run_script_is_not_handed_to_a_login_shell(self) -> None:
        """A login shell's status is its `~/.bash_logout`'s, not the script's.

        On the WSL guest that file ends with a `clear_console -q` that fails
        without a tty, so `bash -l <script>` returned 1 for a run whose every
        test passed (diagnosed 2026-09-22). `bash -lc` still sources the
        profile, so `cargo` is on PATH, and the inner shell inherits it.
        """
        for os_name in ("linux", "wsl", "macos"):
            with self.subTest(os=os_name):
                run = self.ship(os_name)
                commands = [c["argv"][-1] for c in run["calls"] if c["tool"] == "ssh"]
                launch = [c for c in commands if "cross-check-" in c and ".sh" in c]
                self.assertTrue(launch, commands)
                for command in launch:
                    self.assertIn("bash -lc 'bash \"$0\"'", command)
                    self.assertNotIn("bash -l /", command)

    def test_every_ssh_and_scp_invocation_is_non_interactive(self) -> None:
        run = self.ship("linux")
        self.assertTrue(run["calls"], "the script must reach a host")
        for call in run["calls"]:
            self.assertIn(
                "BatchMode=yes",
                call["argv"],
                f"{call['tool']} must never be able to prompt: {call['argv']}",
            )

    # -- native Windows -----------------------------------------------------

    def test_native_windows_is_shipped_the_same_sequence_in_powershell(self) -> None:
        run = self.ship("windows")
        self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
        remote = run["remote"]
        key = self.expected_key("windows")
        self.assertIn(
            f"produce --plan $plan --producer 'windows-latest' --key '{key}'", remote
        )
        head = json.loads(run["plan"])["head"]
        self.assertIn(f"git worktree add --detach --quiet $src '{head}'", remote)
        self.assertIn('Move-Item "$repo\\target" "$repo\\target.hold"', remote)
        verify = remote.index("just _ci_build_verify")
        test = remote.index("just _test ")
        self.assertLess(verify, test)
        # The same binding, spelled the way native Windows spells the file.
        binding = '$env:BISCUIT_CI_BUILD_BIN = "$consume\\build\\tools\\ci-build.exe"'
        self.assertEqual(1, remote.count(binding), remote)
        self.assertLess(verify, remote.index(binding))
        self.assertLess(remote.index(binding), test)
        # Every path handed to a `just` recipe goes through `_native_path`: a
        # backslash in a recipe's `*args` is eaten by bash before nextest sees it.
        self.assertIn("just _native_path $src", remote)
        # `scripts` is a root-workspace member: its binaries land in the
        # workspace target dir, which is also the one the run hides.
        self.assertIn('$tool = "$repo\\target\\release\\ci-build.exe"', remote)
        self.assertIn('Move-Item "$repo\\target" "$repo\\target.hold"', remote)
        # Git for Windows caps a path at 260 characters unless told otherwise,
        # and this repository is deep enough to exceed that from the clone.
        self.assertIn("git config core.longpaths true", remote)
        self.assertIn("--archive-file $archiveFile --workspace-remap $nativeSrc", remote)
        self.assertNotIn("cargo nextest run", remote)
        self.assertIn("cross-check-key:", remote)
        self.assertPowerShellExitIsNotTheFunctionsOutput(remote)

    def assertPowerShellExitIsNotTheFunctionsOutput(self, remote: str) -> None:
        """A PowerShell function's output stream is not its return value.

        Every native command inside `Invoke-CrossCheck` writes to stdout, and
        that stdout becomes part of the function's output — so
        `$code = Invoke-CrossCheck` binds an array whose first element is a git
        message, and a failing run exits 0 and is summarized as a pass.
        Measured on `build-win-native`, 2026-09-14: a tier that exited 1 was
        reported `windows  pass`.
        """
        self.assertNotIn(
            "$code = Invoke-CrossCheck",
            remote,
            "the exit code must not be bound to the function's output stream",
        )
        self.assertIn("Invoke-CrossCheck | Out-Host", remote)
        self.assertIn("exit $script:code", remote)
        self.assertNotIn("return $LASTEXITCODE", remote)

    # -- mode selection -----------------------------------------------------

    def assertNothingContacted(self, run: dict) -> None:
        self.assertEqual(2, run["returncode"], run["stdout"] + run["stderr"])
        # `ssh -G` only resolves the local client's options; it reaches no host.
        contacted = [call for call in run["calls"] if call["argv"][:1] != ["-G"]]
        self.assertEqual([], contacted, "no host may be contacted")
        self.assertEqual("", run["remote"])

    def check_default_leg_captures_the_archive(self, os_name: str) -> None:
        """Without a mode every leg runs and captures the archive."""
        run = self.ship(os_name)
        self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
        self.assertIn("mode: archive", run["stdout"])
        self.assertIn("capture begin", run["remote"])
        self.assertIn("ci-build", run["remote"])
        self.assertNotEqual("", run["plan"])

    def test_every_os_has_its_own_default_leg_test(self) -> None:
        assert_rows_have_tests(self, "test_default_leg_captures_the_archive", SHIPPED_OSES)

    def check_explicit_archive_mode_is_the_default(self, os_name: str) -> None:
        """An explicit archive mode is the default sequence."""
        default, explicit = self.ship(os_name), self.ship(os_name, "--mode", "archive")
        self.assertEqual(0, explicit["returncode"], explicit["stdout"] + explicit["stderr"])
        self.assertIn("mode: archive", explicit["stdout"])
        steps = lambda text: [line for line in text.splitlines()
                              if re.search(r"capture|produce --plan|_ci_build_verify|just _test|--mode", line)
                              and "cross-check-" not in line]
        self.assertEqual(steps(default["remote"]), steps(explicit["remote"]))

    def test_every_archive_os_has_its_own_explicit_mode_test(self) -> None:
        assert_rows_have_tests(self, "test_explicit_archive_mode_is_the_default", ARCHIVE_OSES)

    def test_the_archive_leg_captures_its_facts_around_the_verified_tier(self) -> None:
        remote = self.ship("wsl")["remote"]
        # The client is the tested revision's own, built before the producer's
        # target dir is hidden.
        self.assertLess(remote.index("capture_tool\n"), remote.index("mv target target.hold"))
        self.assertIn("cargo build --release -p evidence-client-cli --bin evidence-client", remote)
        # Bound after the verifier, before the listing; checked again after the tier.
        verify = remote.index("just _ci_build_verify")
        self.assertLess(verify, remote.index("echo \"cross-check-archive-verdict: verified\""))
        self.assertLess(verify, remote.index("\ncapture before\n"))
        self.assertLess(remote.index("\ncapture before\n"), remote.index("just _expected_manifest"))
        self.assertLess(remote.index("just _test "), remote.index("\ncapture after\n"))
        self.assertIn('--checkout "$src"', remote)
        self.assertIn("--mode archive --isolation disposable-checkout --output target", remote)
        # The archive's build settings are its verified manifest's; only the
        # runner tools are observed, before the tests, where they run.
        self.assertIn("capture observe", remote)
        self.assertIn("--profile test --tools-only", remote)
        self.assertIn('echo "cross-check-observed: $printed"', remote)
        self.assertNotIn("cross-check-rustflags", remote)
        self.assertIn("--cell alpha/wsl2-ubuntu/L1", remote)
        # The facts travel with the reports, and the capture leaves with the leg.
        self.assertLess(remote.index('cp -R "$reports" "$reports_out"'), remote.index("\ncapture_stage\n"))
        self.assertIn('rm -rf "$consume" "$out" "$cap"', remote)

    # The registry's own selection for `test-toolkit`'s Linux L1 cell.
    NODE_SUITES = ("test-audit-typecheck", "test-audit-vitest")

    def test_a_linux_leg_runs_its_cells_companion_suites_into_the_staged_reports(self) -> None:
        for mode in ("archive", "native"):
            with self.subTest(mode=mode):
                run = self.ship("linux", "--mode", mode, companions=self.NODE_SUITES)
                self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
                remote = run["remote"]
                invocation = (
                    "python3 scripts/ci/companion_suites.py --suites "
                    "'[\"test-audit-typecheck\",\"test-audit-vitest\"]' "
                    "--environment 'ubuntu-latest' --gate L1"
                )
                self.assertEqual(1, remote.count(invocation), remote)
                # The listing names the same suites, or the leg proves nothing.
                self.assertIn(
                    "BISCUIT_CI_COMPANION_SUITES='test-audit-typecheck,test-audit-vitest' just _expected_manifest L1",
                    remote,
                )
                # The suites run the records the shipped plan carries on the cell.
                self.assertIn(
                    '--plan "$plan" --package \'alpha\' --install-node --out "$reports/companions/alpha-L1.json"',
                    remote,
                )
                # A missing tool fails rather than skips.
                self.assertIn("BISCUIT_FRONTEND_REQUIRED=1", remote)
                runs = remote.index(invocation)
                # After the tier, inside the capture, and before the reports
                # are staged for the fetch.
                self.assertLess(remote.index("just _test "), runs)
                self.assertLess(runs, remote.index("\ncapture after\n"))
                self.assertLess(runs, remote.index('cp -R "$reports" "$reports_out"'))
                # A suite's failure is recorded, never the leg's exit status.
                self.assertLess(remote.index("set +e", runs - 200), runs)
                self.assertIn("exit $run_code", remote[runs:])

    def check_leg_writes_no_bytecode(self, leg: str) -> None:
        """Tests and companions run repository Python in the captured
        checkout; an ignored `__pycache__` there makes the after capture
        nonreusable, so the setting must precede the before capture, the
        manifest, and the tier, for the whole run. One test per leg (stamped
        below the class)."""
        os_name, mode = leg.split("/")
        run = self.ship(os_name, "--mode", mode)
        self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
        remote = run["remote"]
        setting = (
            "$env:PYTHONDONTWRITEBYTECODE = '1'" if os_name == "windows"
            else "\nexport PYTHONDONTWRITEBYTECODE=1\n"
        )
        self.assertEqual(1, remote.count(setting), remote)
        at = remote.index(setting)
        before = "Invoke-Capture before" if os_name == "windows" else "\ncapture before\n"
        for command in (before, "just _expected_manifest", "just _test "):
            self.assertLess(at, remote.index(command), command)
        self.assertNotIn("PYTHONDONTWRITEBYTECODE=0", remote)

    def test_every_captured_leg_has_its_own_bytecode_test(self) -> None:
        assert_rows_have_tests(self, "test_no_bytecode_before_the_first_command", CAPTURED_LEGS)

    def check_leg_owes_no_companion(self, row: str) -> None:
        """A leg whose cell owes no companion suite runs none."""
        os_name, arguments, attach, succeeds = COMPANION_EXCLUSIONS[row]
        run = self.ship(os_name, *arguments, **({"companions": self.NODE_SUITES} if attach else {}))
        if succeeds:
            self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
        self.assertNotIn("companion_suites.py", run["remote"])

    def test_every_companion_exclusion_has_its_own_test(self) -> None:
        assert_rows_have_tests(self, "test_leg_owes_no_companion", COMPANION_EXCLUSIONS)

    def test_every_capture_declares_the_workspace_install_directories(self) -> None:
        workspace = (ROOT / "pnpm-workspace.yaml").read_text(encoding="utf-8")
        members = []
        for line in workspace.split("packages:", 1)[1].splitlines()[1:]:
            if not line.startswith("  - "):
                break
            members.append(line[4:].strip())
        self.assertTrue(members, workspace)
        expected = ["target", "node_modules", *sorted(f"{member}/node_modules" for member in members)]
        for os_name in ("linux", "windows"):
            with self.subTest(os=os_name):
                remote = self.ship(os_name)["remote"]
                quoted = re.findall(r"--output'? '?([^\s']+)", remote)
                self.assertEqual(expected, quoted, remote)

    def test_an_explicit_native_windows_leg_runs_the_native_recipes_in_powershell(self) -> None:
        run = self.ship("windows", "--mode", "native")
        self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
        self.assertIn("mode: native", run["stdout"])
        self.assertIn("windows  native windows-latest", run["stdout"])
        remote = run["remote"]
        self.assertNotIn("produce --plan", remote)
        self.assertNotIn("wsl", remote.lower().replace("windows", ""))
        self.assertIn(f"just _test '{PACKAGE}' --no-fail-fast", remote)
        self.assertIn(f"just _expected_manifest L1 '{PACKAGE}'", remote)
        self.assertIn("$env:BISCUIT_CI_ENVIRONMENT = 'windows-latest'", remote)
        self.assertLess(remote.index("Invoke-Capture before $repo"), remote.index("just _expected_manifest"))
        self.assertLess(remote.index("just _test "), remote.index("Invoke-Capture after $repo"))
        self.assertIn("'--mode' 'native'", remote)
        self.assertIn("evidence-client.exe", remote)
        # A native leg's build settings are observed in the checkout the
        # tests build in, never assumed from the target triple.
        self.assertIn("capture observe --plan $plan --cell 'alpha/windows-latest/L1' --checkout $Checkout --profile test |", remote)
        self.assertIn('Write-Host "cross-check-observed: $observed"', remote)
        self.assertNotIn("cross-check-rustflags", remote)
        self.assertNotEqual("", run["plan"], "a captured native leg binds the plan")
        self.assertPowerShellExitIsNotTheFunctionsOutput(remote)

    def test_an_explicit_native_leg_without_a_flag_builds_the_plans_features(self) -> None:
        remote = self.ship("linux", "--mode", "native")["remote"]
        self.assertIn(f"just _test '{PACKAGE}' --no-fail-fast \n", remote.replace(" \n", "\n").replace("--no-fail-fast\n", "--no-fail-fast \n"))
        self.assertNotIn("--features", remote)
        flagged = self.ship("linux", "--mode", "native", "--features", "extra")["remote"]
        self.assertIn(f"just _test '{PACKAGE}' --no-fail-fast --features extra", flagged)
        self.assertIn("--features --features\\ extra", flagged, "the override is captured for its judgment")

    def test_an_explicit_wsl2_archive_leg_runs_the_archive(self) -> None:
        run = self.ship("wsl", "--mode", "archive")
        self.assertIn('"$tool" produce', run["remote"])
        self.assertIn(f"{self.expected_key('wsl')} produced on ubuntu-latest", run["stdout"])

    def test_a_native_wsl2_leg_is_announced_and_captured_as_smoke(self) -> None:
        run = self.ship("wsl", "--mode", "native")
        self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
        self.assertIn("wsl      smoke: wsl2-ubuntu runs only a verified archive", run["stdout"])
        self.assertIn("(build-win, native, smoke: wsl2-ubuntu runs only a verified archive)", run["stdout"])
        self.assertIn("--mode native", run["remote"])
        self.assertNotIn("produce --plan", run["remote"])

    def test_unknown_and_unsupported_modes_are_refused_before_any_leg(self) -> None:
        unknown = self.ship("wsl", "--mode", "remote")
        self.assertNothingContacted(unknown)
        self.assertIn("unknown --mode 'remote' (native|archive)", unknown["stderr"])
        flagged = self.ship("windows", "--mode", "archive", "--features", "extra")
        self.assertNothingContacted(flagged)
        self.assertIn("--mode archive runs the archive's own features", flagged["stderr"])
        missing = self.ship("wsl", "--mode")
        self.assertNotEqual(0, missing["returncode"])
        self.assertNotIn("== wsl", missing["stdout"])

    def test_only_the_planners_narrowing_is_captured_as_the_runs_filter(self) -> None:
        narrow = "test(=reads_the_fixture)"
        remote = self.ship("wsl", env={"BISCUIT_TEST_NARROW": narrow})["remote"]
        self.assertIn("export BISCUIT_TEST_NARROW=test\\(=reads_the_fixture\\)", remote)
        self.assertIn("--filter test\\(=reads_the_fixture\\)", remote)
        forwarded = self.ship("wsl", "level2_", env={"BISCUIT_TEST_NARROW": narrow})["remote"]
        self.assertIn("--filter nextest\\ arguments:\\ level2_", forwarded)
        windows = self.ship("windows", env={"BISCUIT_TEST_NARROW": narrow})["remote"]
        self.assertIn(f"$env:BISCUIT_TEST_NARROW = '{narrow}'", windows)
        self.assertNothingContacted(self.ship("wsl", env={"BISCUIT_TEST_NARROW": "a\nb"}))

    def test_a_narrowed_legs_selectors_reach_its_listing(self) -> None:
        selectors = json.dumps([{"binary_id": "alpha::l1", "match": "exact", "test": "it's \"quoted\""}], separators=(",", ":"))
        narrowed = {"BISCUIT_TEST_NARROW": "test(=reads_the_fixture)"}
        remote = self.ship("linux", env={**narrowed, "BISCUIT_TEST_SELECTORS": selectors})["remote"]
        (line,) = [line for line in remote.splitlines() if line.startswith("export BISCUIT_TEST_SELECTORS=")]
        echoed = subprocess.run(["bash", "-c", f'{line}; printf %s "$BISCUIT_TEST_SELECTORS"'],
                                check=True, capture_output=True, text=True).stdout
        self.assertEqual(selectors, echoed, "the remote shell reads back exactly what the caller gave")
        windows = self.ship("windows", env={**narrowed, "BISCUIT_TEST_SELECTORS": selectors})["remote"]
        self.assertIn("$env:BISCUIT_TEST_SELECTORS = '" + selectors.replace("'", "''") + "'", windows)
        self.assertNotIn("BISCUIT_TEST_SELECTORS", self.ship("linux", env=narrowed)["remote"])

    def test_selectors_that_describe_no_filter_are_refused(self) -> None:
        narrow = "test(=reads_the_fixture)"
        for env in (
            {"BISCUIT_TEST_SELECTORS": '[{"binary_id": "a", "match": "binary"}]'},
            {"BISCUIT_TEST_NARROW": narrow, "BISCUIT_TEST_SELECTORS": "[]"},
            {"BISCUIT_TEST_NARROW": narrow, "BISCUIT_TEST_SELECTORS": "{}"},
            {"BISCUIT_TEST_NARROW": narrow, "BISCUIT_TEST_SELECTORS": "[1"},
            {"BISCUIT_TEST_NARROW": narrow, "BISCUIT_TEST_SELECTORS": "[1] [2]"},
        ):
            with self.subTest(env):
                self.assertNothingContacted(self.ship("linux", env=env))

    # -- the native escape hatch -------------------------------------------

    def test_a_build_flag_selects_the_native_path_and_ships_no_plan(self) -> None:
        """Archive mode cannot honor an override without changing the key.

        The declared feature arguments ARE the archive's, so a caller who wants
        others gets the older path — announced, and carrying nothing a receipt
        could be built from.
        """
        run = self.ship("linux", "--features", "terminal-tests", "level2_")
        self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
        self.assertIn("mode: native", run["stdout"])
        self.assertIn(
            f"cargo nextest run -p '{PACKAGE}' --no-fail-fast", run["remote"]
        )
        self.assertNotIn("produce --plan", run["remote"])
        self.assertEqual("", run["plan"], "a native run ships no plan")
        # No archive, so no verified verifier to bind.
        self.assertNotIn("BISCUIT_CI_BUILD_BIN", run["remote"])
        windows = self.ship("windows", "--all-features")
        self.assertNotIn("BISCUIT_CI_BUILD_BIN", windows["remote"])

    def test_the_build_flag_fallback_keeps_execution_options_and_lists_nothing(self) -> None:
        for os_name, fallback in (
            ("linux", f"cargo nextest run -p '{PACKAGE}' --no-fail-fast --features extra -j 1"),
            ("windows", f"cargo nextest run -p '{PACKAGE}' --no-fail-fast '--features' 'extra' '-j' '1'"),
        ):
            with self.subTest(os=os_name):
                run = self.ship(os_name, "--features", "extra", "-j", "1")
                self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
                self.assertIn(fallback, run["remote"])
                self.assertNotIn("_expected_manifest", run["remote"])

    # -- execution options reach the run, and the listing drops them ----------

    @staticmethod
    def command_from(remote: str, start: str) -> str:
        """The logical command beginning at `start`, continuations joined."""
        text = remote[remote.index(start):]
        command = []
        for line in text.splitlines():
            if line.endswith("\\"):
                command.append(line[:-1].strip())
                continue
            command.append(line.strip())
            break
        return " ".join(command)

    def check_leg_forwards_execution_options_to_both_recipes(self, leg: str) -> None:
        """The listing and the run receive one argument list; the shared
        `_expected_manifest` recipe projects the listing's copy
        (`test_completion.ShippedListingProjectionTests`), so the leg itself
        must keep forwarding `-j 1` to both. One test per captured leg."""
        os_name, mode = leg.split("/")
        run = self.ship(os_name, "--mode", mode, "-j", "1")
        self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
        listing = self.command_from(run["remote"], f"just _expected_manifest L1 '{PACKAGE}'")
        tier = self.command_from(run["remote"], f"just _test '{PACKAGE}' --no-fail-fast")
        listed = listing.split(f"'{PACKAGE}'", 1)[1].strip()
        ran = tier.split("--no-fail-fast", 1)[1].strip()
        self.assertEqual(ran, listed)
        self.assertRegex(ran, r"(^| )'?-j'? '?1'?$")

    def test_every_captured_leg_has_its_own_execution_option_test(self) -> None:
        assert_rows_have_tests(self, "test_execution_options_reach_both_recipes", CAPTURED_LEGS)

    def test_the_native_windows_path_reports_its_exit_code_the_same_way(self) -> None:
        # The escape hatch shares the wrapper, so it shares the hazard.
        self.assertPowerShellExitIsNotTheFunctionsOutput(
            self.ship("windows", "--all-features")["remote"]
        )

    def test_archive_mode_is_announced_with_the_key_each_host_will_run(self) -> None:
        run = self.ship("wsl")
        self.assertIn("mode: archive", run["stdout"])
        self.assertIn(
            f"wsl      {self.expected_key('wsl')} produced on ubuntu-latest, "
            "consumed as wsl2-ubuntu",
            run["stdout"],
        )


class CrossCheckRealPlannerTests(CrossCheckHarness):
    """The plan step end to end: `scripts/ci/ci-planner.sh calc select`
    running the real `ci-planner` over a committed one-member workspace."""

    @classmethod
    def setUpClass(cls) -> None:
        enforced_by = "the repo-deps companion suites (BISCUIT_REQUIRE_CARGO)"
        cls.planner = real_planner(enforced_by=enforced_by)
        # The planner asks `cargo metadata` for the members even when injected.
        require_tools("cargo", enforced_by=enforced_by)

    def test_the_shipped_plan_is_the_real_planners_for_the_tested_revision(self) -> None:
        run = self.ship("linux", real_planner=self.planner)
        self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
        plan = json.loads(run["plan"])
        self.assertEqual([], schema.validate_resolved_plan(plan))
        self.assertEqual(schema.RESOLVED_PLAN_SCHEMA_VERSION, plan["schema_version"])
        self.assertTrue(plan["full_scope"])
        self.assertIn(("alpha", "ubuntu-latest", "L1"),
                      {(c["package"], c["environment"], c["gate"]) for c in plan["cells"]})
        # Every host lands on `plan.head`, and the key announced for the leg
        # is the one the real planner derived for it.
        self.assertIn(plan["head"][:9], run["stdout"])
        (key,) = [b["key"] for b in plan["builds"] if b["producer"] == "ubuntu-latest"]
        self.assertIn(f"linux    {key} produced on ubuntu-latest", run["stdout"])
        self.assertEqual([], run["planner_calls"], "the stub planner must not have run")


class CrossCheckSourceIdentityTests(CrossCheckHarness):
    """The revision every host tests, executed rather than asserted about.

    `ci-build produce` refuses any checkout whose `HEAD` is not `plan.head` or
    whose tracked tree is dirty, so the orchestration has exactly one job here:
    put every host on that revision, clean. These fixtures run the shipped
    prelude on a real clone and read back where it landed, for the two trees
    that used to arrive as a base checkout plus an unapplied-or-dirty patch.
    """

    @staticmethod
    def dirty_tree(repo: Path, git: Callable[..., str]) -> None:
        """Uncommitted tracked edits and an untracked file, as a developer has."""
        (repo / "README.md").write_text("fixture\nlocal edit\n", encoding="utf-8")
        (repo / "new-file.txt").write_text("untracked\n", encoding="utf-8")

    @staticmethod
    def ahead_tree(repo: Path, git: Callable[..., str]) -> None:
        """Committed but unpushed, and dirty on top of that."""
        (repo / "README.md").write_text("fixture\ncommitted\n", encoding="utf-8")
        git("add", "-A")
        git("commit", "--quiet", "-m", "local work")
        (repo / "README.md").write_text("fixture\ncommitted\nand dirty\n", encoding="utf-8")
        (repo / "new-file.txt").write_text("untracked\n", encoding="utf-8")

    def assertHostIsThePlannedRevision(self, run: dict) -> None:
        self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
        self.assertEqual(
            0, run["replay_returncode"], run.get("replay_stderr", "")
        )
        head = json.loads(run["plan"])["head"]
        self.assertEqual(
            head,
            run["host_head"],
            "the host must check out the revision the plan names, or `ci-build "
            "produce` refuses it as build-source-mismatch",
        )
        self.assertEqual(
            "",
            run["host_dirty"],
            "a tracked-dirty host is refused as build-source-mismatch",
        )

    def test_a_dirty_tree_reaches_the_host_as_one_clean_revision(self) -> None:
        run = self.ship("linux", prepare=self.dirty_tree, replay=True)
        self.assertHostIsThePlannedRevision(run)
        # The local content is there, and as COMMITTED content: the untracked
        # file is tracked on the host, so nothing about the tree is dirty.
        self.assertEqual("fixture\nlocal edit\n", run["host_readme"])
        self.assertIn("new-file.txt", run["host_tracked"])
        self.assertEqual(1, len(run["bundled"]), run["bundled"])

    def test_an_ahead_and_dirty_tree_reaches_the_host_as_one_clean_revision(self) -> None:
        run = self.ship("linux", prepare=self.ahead_tree, replay=True)
        self.assertHostIsThePlannedRevision(run)
        self.assertEqual("fixture\ncommitted\nand dirty\n", run["host_readme"])
        self.assertIn("new-file.txt", run["host_tracked"])

    def test_a_clean_tree_at_the_base_names_the_base_and_ships_no_bundle(self) -> None:
        run = self.ship("linux", replay=True)
        self.assertHostIsThePlannedRevision(run)
        self.assertEqual([], run["bundled"], "there is nothing to ship")

    def test_the_native_escape_hatch_lands_on_the_same_revision(self) -> None:
        # Native mode compiles on the host instead of consuming an archive, but
        # it must still test the tree the caller has, not the base.
        run = self.ship("linux", "--all-features", prepare=self.dirty_tree, replay=True)
        self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
        self.assertEqual(0, run["replay_returncode"], run.get("replay_stderr", ""))
        self.assertEqual("", run["host_dirty"])
        self.assertEqual("fixture\nlocal edit\n", run["host_readme"])

    def check_host_applies_no_patch(self, os_name: str) -> None:
        """`git apply` over the base is what `build-source-mismatch` refuses."""
        remote = self.ship(os_name, prepare=self.dirty_tree)["remote"]
        self.assertNotIn("git apply", remote)
        self.assertIn("git fetch --quiet", remote)

    def test_every_os_has_its_own_no_patch_test(self) -> None:
        assert_rows_have_tests(self, "test_host_applies_no_patch", SHIPPED_OSES)

    def test_shipping_leaves_the_developers_repository_alone(self) -> None:
        """The commit is a throwaway object, not a change to the working repo."""
        run = self.ship("linux", prepare=self.dirty_tree)
        self.assertEqual("main", run["local_branch"])
        self.assertEqual("", run["local_stash"], "the shared stash stack is not ours")
        # Still UNSTAGED and still untracked: the throwaway commit was written
        # through a scratch index, so the real one never saw either file.
        self.assertIn("M README.md", run["local_status"])
        self.assertIn("?? new-file.txt", run["local_status"])
        self.assertNotIn(
            "refs/cross-check/",
            run["local_refs"],
            "the ref the bundle was cut from must not outlive the run",
        )


stamp_row_tests(
    CrossCheckSourceIdentityTests,
    "test_host_applies_no_patch",
    SHIPPED_OSES,
    CrossCheckSourceIdentityTests.check_host_applies_no_patch,
)


class CrossCheckLayoutTests(CrossCheckHarness):
    """Where a host keeps the clone: the HOST's coding dir, one per checkout.

    Nothing about a build host's disk may be assumed locally. The coding dir is
    the host's `CODING_DIR`, else `~/coding`; under it each originating
    checkout gets `{host}-{worktree | main}`, so two checkouts never share a
    clone, its lock, or its target dir.
    """

    def assertNoFixedLayout(self, run: dict) -> None:
        shipped_to = [a for c in run["calls"] for a in c["argv"]]
        for text in [run["remote"], *shipped_to]:
            self.assertNotIn("ci-verification", text)
            self.assertNotIn("W:", text)

    def test_a_unix_host_defaults_to_its_home_coding_dir(self) -> None:
        for os_name in ("linux", "wsl", "macos"):
            with self.subTest(os=os_name):
                run = self.ship(os_name)
                self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
                self.assertTrue(
                    run["clone_dir"].endswith(f"/remote-home/coding/{clone_offset()}"),
                    run["clone_dir"],
                )
                self.assertIn(f"base={run['clone_dir']}\n", run["remote"])
                self.assertIn('repo="$base/rusty-biscuit"', run["remote"])
                scp = [c for c in run["calls"] if c["tool"] == "scp"]
                self.assertTrue(scp[0]["argv"][-1].endswith(f":{run['clone_dir']}/"))
                self.assertNoFixedLayout(run)

    def test_a_unix_host_honors_its_coding_dir(self) -> None:
        with tempfile.TemporaryDirectory(prefix="coding-dir-") as coding:
            run = self.ship("linux", coding_dir=coding)
            self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
            self.assertEqual(
                os.path.realpath(Path(coding) / clone_offset()),
                os.path.realpath(run["clone_dir"]),
            )

    def test_a_linked_worktree_gets_its_own_clone(self) -> None:
        run = self.ship("linux", worktree="feat-thing", replay=True)
        self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
        self.assertTrue(
            run["clone_dir"].endswith(f"/coding/{clone_offset('feat-thing')}"),
            run["clone_dir"],
        )
        self.assertEqual(0, run["replay_returncode"], run.get("replay_stderr", ""))

    def test_windows_uses_the_directory_the_host_resolves(self) -> None:
        run = self.ship("windows")
        self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
        expected = f"{WIN_CODING_DIR}\\{clone_offset()}"
        self.assertEqual(expected, run["clone_dir"])
        # Resolved on the host from its own environment, never assumed here.
        lookup = next(c for c in run["calls"] if "-EncodedCommand" in c["argv"][-1])
        encoded = lookup["argv"][-1].split("-EncodedCommand ", 1)[1]
        command = base64.b64decode(encoded).decode("utf-16-le")
        self.assertIn("$env:CODING_DIR", command)
        self.assertIn("Join-Path $env:USERPROFILE 'coding'", command)
        self.assertIn(f"'{clone_offset()}'", command)
        self.assertIn(f"$base = '{expected}'", run["remote"])
        self.assertIn('$repo = "$base\\rusty-biscuit"', run["remote"])
        scp = [c for c in run["calls"] if c["tool"] == "scp"]
        self.assertTrue(scp[0]["argv"][-1].endswith(":" + expected.replace("\\", "/") + "/"))
        self.assertNoFixedLayout(run)


def plant_clone(coding: Path, name: str, locked: bool = False) -> None:
    """A clone directory as an earlier run (or something else) left it."""
    clone = coding / name
    (clone / "rusty-biscuit" / "target").mkdir(parents=True)
    if locked:
        (clone / ".cross-check.lock").mkdir()


class CrossCheckStaleCloneTests(CrossCheckHarness):
    """Clones whose origin worktree is gone are removed before any leg runs.

    A clone is `<host>--<worktree>`, and the host part never contains `--`,
    so the first `--` always separates the two and only this origin host's
    clones are stale candidates. Every pass re-deletes all leftover trash,
    whichever origin left it.
    """

    def test_a_clone_for_a_removed_worktree_is_deleted(self) -> None:
        stale = f"{origin_host()}--gone"
        run = self.ship("linux", remote_setup=lambda c: plant_clone(c, stale))
        self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
        self.assertNotIn(stale, run["remote_entries"])
        self.assertIn(
            f"removing clone build-linux:{run['clone_dir'].rsplit('/', 1)[0]}/{stale} in the background"
            " (worktree no longer exists)",
            run["stdout"],
        )
        # Renamed to trash, then deleted detached: nothing of it remains.
        self.assertEqual([clone_offset()], run["remote_entries"])

    def test_trash_a_previous_delete_left_behind_is_deleted_again(self) -> None:
        trash = f".cross-check-trash--{origin_host()}--gone-1-1"
        run = self.ship("linux", remote_setup=lambda c: plant_clone(c, trash))
        self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
        self.assertEqual([clone_offset()], run["remote_entries"])

    def test_live_worktrees_keep_their_clones(self) -> None:
        def extra_worktree(repo: Path, git: Callable[..., str]) -> None:
            git("worktree", "add", "--quiet", "-b", "other", str(repo.parent / "other--x"))

        live = clone_offset("other--x")
        run = self.ship("linux", prepare=extra_worktree, remote_setup=lambda c: plant_clone(c, live))
        self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
        self.assertIn(live, run["remote_entries"])
        self.assertNotIn("removing clone", run["stdout"])

    def test_a_worktree_whose_directory_is_gone_counts_as_removed(self) -> None:
        # `git worktree list` still names it, marked `prunable`.
        def vanished_worktree(repo: Path, git: Callable[..., str]) -> None:
            path = repo.parent / "vanished"
            git("worktree", "add", "--quiet", "-b", "vanished", str(path))
            shutil.rmtree(path)

        stale = clone_offset("vanished")
        run = self.ship("linux", prepare=vanished_worktree, remote_setup=lambda c: plant_clone(c, stale))
        self.assertNotIn(stale, run["remote_entries"])

    def test_only_this_hosts_clones_are_candidates(self) -> None:
        host = origin_host()
        others = (
            f"{host}-notes",  # a real project that merely shares the prefix
            f"{host}-mini--main",  # another origin whose name extends this one
            f"other--{host}",
            "rusty-biscuit",
        )
        others_trash = ".cross-check-trash--other--gone-1-1"

        def plant(coding: Path) -> None:
            for name in (*others, others_trash):
                plant_clone(coding, name)

        run = self.ship("linux", remote_setup=plant)
        self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
        for name in others:
            self.assertIn(name, run["remote_entries"])
        self.assertNotIn("removing clone", run["stdout"])
        # Trash is never a candidate clone, but leftover trash is deleted whoever left it.
        self.assertNotIn(others_trash, run["remote_entries"])

    def test_a_locked_stale_clone_is_kept_and_reported(self) -> None:
        stale = f"{origin_host()}--gone"
        run = self.ship("linux", remote_setup=lambda c: plant_clone(c, stale, locked=True))
        self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
        self.assertIn(stale, run["remote_entries"])
        self.assertIn("its lock is held", run["stdout"])

    def test_pruning_happens_before_anything_is_shipped(self) -> None:
        run = self.ship("linux")
        # `ssh -G` only resolves the client configuration; it never connects.
        calls = [c for c in run["calls"] if "-G" not in c["argv"]]
        tools = [c["tool"] for c in calls]
        self.assertEqual("ssh", tools[0])
        self.assertEqual(["bash -ls"], calls[0]["argv"][-1:])
        self.assertIn("scp", tools[1:])

    def test_windows_prunes_under_the_same_rules(self) -> None:
        run = self.ship("windows")
        lookup = next(c for c in run["calls"] if "-EncodedCommand" in c["argv"][-1])
        command = base64.b64decode(
            lookup["argv"][-1].split("-EncodedCommand ", 1)[1]
        ).decode("utf-16-le")
        self.assertIn("$live = @('main')", command)
        self.assertIn(f"$prefix = '{origin_host()}--'", command)
        self.assertIn("-not ($live -contains $name.Substring($prefix.Length))", command)
        self.assertIn(".cross-check.lock", command)
        # Renamed at once, deleted outside the SSH session's job, past MAX_PATH.
        self.assertIn("Rename-Item -LiteralPath $dir -NewName $trash", command)
        self.assertIn("Invoke-CimMethod -ClassName Win32_Process -MethodName Create", command)
        self.assertIn('''rd /s /q "\\\\?\\''', command)
        self.assertIn('".cross-check-trash--$name-$PID-', command)
        self.assertNotIn("Remove-Item", command)


stamp_row_tests(
    CrossCheckShipTests,
    "test_execution_options_reach_both_recipes",
    CAPTURED_LEGS,
    CrossCheckShipTests.check_leg_forwards_execution_options_to_both_recipes,
)
stamp_row_tests(
    CrossCheckShipTests,
    "test_no_bytecode_before_the_first_command",
    CAPTURED_LEGS,
    CrossCheckShipTests.check_leg_writes_no_bytecode,
)
stamp_row_tests(
    CrossCheckShipTests,
    "test_default_leg_captures_the_archive",
    SHIPPED_OSES,
    CrossCheckShipTests.check_default_leg_captures_the_archive,
)
stamp_row_tests(
    CrossCheckShipTests,
    "test_explicit_archive_mode_is_the_default",
    ARCHIVE_OSES,
    CrossCheckShipTests.check_explicit_archive_mode_is_the_default,
)
stamp_row_tests(
    CrossCheckShipTests,
    "test_leg_owes_no_companion",
    COMPANION_EXCLUSIONS,
    CrossCheckShipTests.check_leg_owes_no_companion,
)


class RigPublicationRunTests(CrossCheckHarness):
    """The leg-end publication, EXECUTED against a fixture repository and bare origin.

    `ssh` and `scp` are stubs, so what the rig printed and what `scp -r` fetches
    are the fixture's; everything after that is the real script, the real
    `observation_notes.py publish-receipt --kind rig`, the real `completion.py`,
    and real notes in the fixture's repository. That is a faithful offline model
    of the orchestrating host; what it cannot model is the rig itself, which is
    exercised by `just cross-check` on the real hosts.
    """

    ENVIRONMENT = {"wsl": "wsl2-ubuntu", "windows": "windows-latest", "linux": "ubuntu-latest", "macos": "macos-latest"}

    BEFORE, AFTER = "b" * 64, "a" * 64

    def markers(self, *, exit_code: int = 0, manifest: int = 0, dirty: int = 0, tree: str = "{TREE}",
                before: str | None = BEFORE, after: str | None = AFTER) -> str:
        captured = "".join(
            f"cross-check-capture-{phase}: {session}\n"
            for phase, session in (("before", before), ("after", after)) if session is not None
        )
        return (
            "cross-check-rust: 1.97.1\n"
            f"cross-check-tree: {tree}\n"
            f"cross-check-dirty: {dirty}\n"
            "cross-check-key: 0f1e2d3c4b5a6978\n"
            "cross-check-digest: 9a8b7c6d5e4f3021\n"
            "cross-check-archive-verdict: verified\n"
            f"cross-check-archive-sha256: {'5' * 64}\n"
            f"{captured}"
            f"cross-check-manifest-exit: {manifest}\n"
            f"cross-check-exit: {exit_code}\n"
            "cross-check-duration: 12\n"
        )

    def reports(self, tmp: Path, os_name: str, **kwargs) -> Path:
        import test_evidence_reuse  # the shared builder of a rig's staging directory

        return test_evidence_reuse.write_rig_reports(
            tmp / f"rig-{os_name}", PACKAGE, self.ENVIRONMENT[os_name], **kwargs
        )

    def leg(self, os_name: str, *extra: str, output: str | None = None, exit_code: int = 0,
            reports: dict | None = None, fetch: bool = True, **options) -> dict:
        """One rig leg: what it printed, what it left behind, and the script's reaction."""
        host = HOSTS[os_name][1]
        with tempfile.TemporaryDirectory(prefix="rig-reports-") as scratch:
            fetch_dirs = {}
            if fetch:
                fetch_dirs[host] = self.reports(Path(scratch), os_name, **(reports or {}))
            return self.ship(
                os_name,
                *extra,
                publisher=True,
                remote_runs={
                    host: {"output": self.markers() if output is None else output, "exit": exit_code}
                },
                fetch_dirs=fetch_dirs,
                **options,
            )

    def observations(self, run: dict, os_name: str) -> list[dict]:
        note = run["notes"][self.ENVIRONMENT[os_name]]
        return note["observations"] if note else []

    # -- publication: one leg, its own environment -------------------------------

    def test_a_wsl_leg_publishes_a_wsl2_observation_and_nothing_else(self) -> None:
        run = self.leg("wsl")
        self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
        self.assertIn("published a passing wsl2-ubuntu observation", run["stdout"])
        (observation,) = self.observations(run, "wsl")
        self.assertEqual("rig", observation["producer"]["kind"])
        self.assertEqual("Linux", observation["producer"]["host"]["os"])
        self.assertEqual("pass", observation["cell"]["outcome"])
        self.assertEqual(
            {"refs/notes/ci-local/wsl2-ubuntu"}, {r for r in run["remote_refs"] if "ci-local" in r},
            "published to the remote, under the WSL2 environment only",
        )
        self.assertIsNone(run["notes"]["windows-latest"])
        # The proof the observation cites survives the work directory's removal.
        retained = Path(observation["producer"]["host"]["report_dir"])
        self.assertTrue(any(e.endswith("alpha-L1.completion.json") for e in run["evidence"]), run["evidence"])
        self.assertEqual("evidence", retained.parent.parent.parent.name)

    def test_a_native_windows_leg_publishes_a_windows_observation_and_nothing_else(self) -> None:
        run = self.leg("windows")
        self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
        self.assertIn("published a passing windows-latest observation", run["stdout"])
        (observation,) = self.observations(run, "windows")
        self.assertEqual("Windows", observation["producer"]["host"]["os"])
        self.assertEqual("x86_64-pc-windows-msvc", observation["proof"]["target"])
        self.assertEqual({"refs/notes/ci-local/windows-latest"}, {r for r in run["remote_refs"] if "ci-local" in r})
        self.assertIsNone(run["notes"]["wsl2-ubuntu"], "WSL2 is never filed under Windows or the reverse")
        # PowerShell and `scp` spell the fetched path with forward slashes.
        fetches = [c["argv"] for c in run["calls"] if c["tool"] == "scp" and "-r" in c["argv"]]
        self.assertEqual(1, len(fetches), run["calls"])
        self.assertRegex(fetches[0][-2], r"^build-win-native:B:/coding/.+-reports$")

    def check_remote_reports_are_discarded(self, os_name: str) -> None:
        """The remote reports are discarded after each leg."""
        removal = {"wsl": "rm -rf ", "windows": "Remove-Item -Recurse -Force "}[os_name]
        run = self.leg(os_name)
        self.assertTrue(
            [c for c in run["calls"] if c["tool"] == "ssh"
             and c["argv"][-1].startswith(removal) and "-reports" in c["argv"][-1]],
            run["calls"])

    def test_every_archive_os_has_its_own_report_discard_test(self) -> None:
        assert_rows_have_tests(self, "test_remote_reports_are_discarded", ARCHIVE_OSES)

    def test_a_completed_failure_is_published_as_a_failing_observation(self) -> None:
        run = self.leg(
            "windows", output=self.markers(exit_code=100), exit_code=100,
            reports={"reported": {"t_one": "fail", "t_two": "pass", "t_three": "pass"}},
        )
        self.assertEqual(1, run["returncode"], "the failing leg still fails the script")
        self.assertIn("published a FAILING windows-latest observation", run["stdout"])
        (observation,) = self.observations(run, "windows")
        self.assertEqual("fail", observation["cell"]["outcome"])
        self.assertNotIn("completion_record_digest", observation["proof"])
        self.assertIn("windows  FAIL", run["stdout"])

    def test_a_leg_retries_the_observation_that_existed_when_it_started(self) -> None:
        failing = self.leg(
            "wsl", output=self.markers(exit_code=100), exit_code=100,
            reports={"reported": {"t_one": "fail", "t_two": "pass", "t_three": "pass"}},
        )
        (failed,) = self.observations(failing, "wsl")

        def plant_the_failure(repo: Path, git: Callable[..., str]) -> None:
            head = git("rev-parse", "HEAD")
            note = repo.parent / "failure-note.json"
            note.write_text(json.dumps({**failing["notes"]["wsl2-ubuntu"], "head": head}), encoding="utf-8")
            git("notes", "--ref", "refs/notes/ci-local/wsl2-ubuntu", "add", "-F", str(note), head)

        run = self.leg("wsl", prepare=plant_the_failure)
        self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
        passed = [o for o in self.observations(run, "wsl") if o["cell"]["outcome"] == "pass"]
        self.assertEqual([failed["observation_id"]], [o.get("retry_of") for o in passed])

    def test_a_leg_with_nothing_to_retry_names_no_predecessor(self) -> None:
        (observation,) = self.observations(self.leg("wsl"), "wsl")
        self.assertNotIn("retry_of", observation)

    # -- the evidence authority picks the publisher --------------------------------

    def client_calls(self, run: dict, command: str) -> list[list[str]]:
        return [call for call in run["client_calls"] if call[:1] == [command]]

    def test_under_r2_a_leg_publishes_through_the_client_and_writes_no_note(self) -> None:
        run = self.leg("wsl", client={"authority": "r2", "predecessor": "obs-9"})
        self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
        self.assertIn("publish-receipt answered", run["stdout"])
        (predecessor,) = self.client_calls(run, "retry-predecessor")
        self.assertEqual(
            ["retry-predecessor", "--head", "HEAD", "--environment", "wsl2-ubuntu", "--package", PACKAGE,
             "--repo", ".", "--branch", "refs/heads/main"],
            predecessor,
        )
        (publish,) = self.client_calls(run, "publish-receipt")
        self.assertEqual(["publish-receipt", "--kind", "rig"], publish[:3])
        self.assertEqual("wsl2-ubuntu", publish[publish.index("--environment") + 1])
        self.assertEqual("obs-9", publish[publish.index("--retry-of") + 1])
        self.assertNotIn("--remote", publish, "the client owns its transport")
        # The client judges the leg by its captured facts, never by markers.
        for flag, value in (("--capture-session", self.BEFORE), ("--capture-after", self.AFTER),
                            ("--rust", "1.97.1"), ("--archive-verdict", "verified"),
                            ("--archive-sha256", "5" * 64)):
            self.assertEqual(value, publish[publish.index(flag) + 1], flag)
        for legacy in ("--tested-tree", "--remote-dirty", "--run-filters"):
            self.assertNotIn(legacy, publish)
        self.assertIn("cross-check archive mode", publish[publish.index("--host-label") + 1])
        self.assertIn("--evidence-dir", publish)
        self.assertEqual(".", publish[publish.index("--repo") + 1], "the checkout certifies the leg")
        order = [call[0] for call in run["client_calls"]]
        self.assertLess(order.index("retry-predecessor"), order.index("publish-receipt"))
        for name, note in run["notes"].items():
            self.assertIsNone(note, f"the r2 path must write no {name} note")
        self.assertEqual([], [r for r in run["remote_refs"] if "ci-local" in r])

    def check_r2_leg_names_its_branch(self, row: str) -> None:
        """Under r2 a leg names its branch and the client decides the scope."""
        # The script never claims a scope: it names the branch it tested, and
        # the client records main for a head origin/main reaches, else that
        # branch. A detached checkout names no branch.
        def detach(repo: Path, git: Callable[..., str]) -> None:
            git("checkout", "--quiet", "--detach")

        options, expected = {
            "feature_branch": ({"worktree": "feature"}, ["--branch", "refs/heads/feature"]),
            "detached": ({"prepare": detach}, None),
        }[row]
        run = self.leg("wsl", client={"authority": "r2", "predecessor": "obs-9"}, **options)
        self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
        (predecessor,) = self.client_calls(run, "retry-predecessor")
        (publish,) = self.client_calls(run, "publish-receipt")
        for call in (predecessor, publish):
            if expected is None:
                self.assertNotIn("--branch", call)
            else:
                self.assertEqual(expected, call[call.index("--branch"):call.index("--branch") + 2])

    def test_every_r2_checkout_has_its_own_branch_test(self) -> None:
        assert_rows_have_tests(self, "test_r2_leg_names_its_branch", R2_CHECKOUTS)

    def check_r2_publisher_exit(self, code: str) -> None:
        """Under r2 the publisher's exit keeps its meaning; one test per exit
        (stamped below the class)."""
        expected = R2_PUBLISHER_EXITS[code]
        run = self.leg("windows", client={"authority": "r2", "publish_exit": int(code)})
        self.assertEqual(0, run["returncode"], "the leg passed; publication never fails it")
        output = run["stdout"] + run["stderr"]
        if expected is None:
            self.assertNotIn("publishing no windows-latest observation", output)
        else:
            self.assertIn(expected, output)

    def test_every_r2_publisher_exit_has_its_own_test(self) -> None:
        assert_rows_have_tests(self, "test_under_r2_the_publishers_exit", R2_PUBLISHER_EXITS)

    def test_under_r2_a_leg_with_nothing_to_retry_passes_no_predecessor(self) -> None:
        run = self.leg("wsl", client={"authority": "r2"})
        (publish,) = self.client_calls(run, "publish-receipt")
        self.assertNotIn("--retry-of", publish)

    def test_under_r2_a_filtered_leg_names_no_whole_tier_predecessor(self) -> None:
        # A narrowed run covers less than the tier, so it cannot supersede a
        # whole-tier observation; the client is not asked for one.
        run = self.leg("wsl", client={"authority": "r2", "predecessor": "obs-9"},
                       env={"BISCUIT_TEST_NARROW": "test(=reads_the_fixture)"})
        self.assertEqual([], self.client_calls(run, "retry-predecessor"))
        (publish,) = self.client_calls(run, "publish-receipt")
        self.assertNotIn("--retry-of", publish)

    def test_an_unreadable_decision_publishes_nothing_and_leaves_the_leg_passing(self) -> None:
        run = self.leg("wsl", client={"authority": "garbage", "publish_exit": 4})
        self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
        self.assertIn("evidence generations: refused (client-unavailable)", run["stdout"])
        self.assertIn("publishing no wsl2-ubuntu observation - evidence writes are refused: "
                      "refused (client-unavailable)", run["stdout"])
        self.assertEqual([], self.client_calls(run, "publish-receipt"))
        self.assertEqual([], self.client_calls(run, "retry-predecessor"))
        for name, note in run["notes"].items():
            self.assertIsNone(note, f"an undecided leg must write no {name} note")

    def test_paused_keeps_the_leg_as_a_pending_bundle_and_names_no_predecessor(self) -> None:
        for answer in ("paused",):
            with self.subTest(answer):
                run = self.leg("wsl", client={"authority": answer, "publish_exit": 4})
                self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
                self.assertIn("evidence publication paused; rerun after cutover", run["stdout"])
                (publish,) = self.client_calls(run, "publish-receipt")
                self.assertNotIn("--retry-of", publish)
                self.assertEqual([], self.client_calls(run, "retry-predecessor"))
                self.assertNotIn("publisher failed", run["stdout"], "exit 4 is the client's own report")
                for name, note in run["notes"].items():
                    self.assertIsNone(note, f"a paused leg must write no {name} note")

    def check_incomplete_capture(self, row: str) -> None:
        """An incomplete remote capture passes no fact it did not record."""
        before, after = INCOMPLETE_CAPTURES[row]
        run = self.leg("windows", output=self.markers(before=before, after=after),
                       client={"authority": "r2", "publish_exit": 3})
        (publish,) = self.client_calls(run, "publish-receipt")
        self.assertEqual(before not in (None, "unavailable"), "--capture-session" in publish)
        self.assertEqual(after not in (None, "unavailable"), "--capture-after" in publish)
        self.assertNotIn("unavailable", publish)

    def test_every_incomplete_capture_has_its_own_test(self) -> None:
        assert_rows_have_tests(self, "test_incomplete_capture", INCOMPLETE_CAPTURES)

    def check_captured_leg_is_offered_to_the_client(self, os_name: str) -> None:
        """Every captured leg is offered to the client, on every OS."""
        environment = UNIX_LEG_ENVIRONMENTS[os_name]
        run = self.leg(os_name, client={"authority": "r2"}, reports={"manifest": False})
        self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
        calls = self.client_calls(run, "publish-receipt")
        self.assertEqual(1, len(calls), run["stdout"] + run["stderr"])
        (publish,) = calls
        self.assertEqual(environment, publish[publish.index("--environment") + 1])

    def test_every_unix_leg_has_its_own_client_offer_test(self) -> None:
        assert_rows_have_tests(self, "test_captured_leg_is_offered_to_the_client", UNIX_LEG_ENVIRONMENTS)

    # -- the activation picks the generations, or refuses writes -----------------

    def planner_generation(self, run: dict) -> list[str]:
        (planner,) = run["planner_calls"]
        at = planner.index("--plan-generation") if "--plan-generation" in planner else None
        return [] if at is None else planner[at:at + 2]

    def test_the_activation_is_read_once_per_run_and_announced(self) -> None:
        run = self.leg("wsl", client={"authority": "r2"})
        self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
        self.assertEqual(1, len(self.client_calls(run, "activation")), run["client_calls"])
        self.assertEqual([], self.client_calls(run, "operator"), "the authority comes with the activation")
        self.assertIn("evidence generations: legacy (pin-not-capable): fixture decision", run["stdout"])

    def test_a_legacy_activation_keeps_the_planner_and_publisher_arguments(self) -> None:
        run = self.leg("wsl", client={"authority": "r2", "activation": "legacy"})
        self.assertEqual([], self.planner_generation(run))
        (publish,) = self.client_calls(run, "publish-receipt")
        self.assertNotIn("--proof-writes", publish, "a client older than the flag still publishes")

    def test_an_active_activation_plans_the_reporting_generation_and_writes_attempt_proofs(self) -> None:
        run = self.leg("wsl", client={"authority": "r2", "activation": "active", "predecessor": "obs-9"})
        self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
        self.assertEqual(["--plan-generation", str(schema.REPORTING_PLAN_SCHEMA_VERSION)], self.planner_generation(run))
        (publish,) = self.client_calls(run, "publish-receipt")
        self.assertEqual("attempt-proof", publish[publish.index("--proof-writes") + 1])
        self.assertEqual("obs-9", publish[publish.index("--retry-of") + 1])

    def test_a_refused_activation_publishes_nothing_and_leaves_the_leg_passing(self) -> None:
        run = self.leg("wsl", client={"authority": "r2", "activation": "refused", "predecessor": "obs-9"})
        self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
        self.assertEqual([], self.planner_generation(run))
        self.assertIn("publishing no wsl2-ubuntu observation - evidence writes are refused: "
                      "refused (runtime-not-capable): fixture decision", run["stdout"])
        self.assertEqual([], self.client_calls(run, "publish-receipt"))
        self.assertEqual([], self.client_calls(run, "retry-predecessor"))
        for name, note in run["notes"].items():
            self.assertIsNone(note, f"a refused leg must write no {name} note")

    def test_a_configured_notes_authority_keeps_the_python_publisher(self) -> None:
        run = self.leg("wsl", client={"authority": "notes"})
        self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
        self.assertIn("published a passing wsl2-ubuntu observation", run["stdout"])
        self.assertEqual([], self.client_calls(run, "publish-receipt"))
        self.assertIsNotNone(run["notes"]["wsl2-ubuntu"])

    # -- publication declined, with the reason printed ----------------------------

    def assertDeclined(self, run: dict, os_name: str, reason: str) -> None:
        self.assertIn(f"publishing no {self.ENVIRONMENT[os_name]} observation", run["stdout"] + run["stderr"])
        self.assertIn(reason, run["stdout"] + run["stderr"])
        for name, note in run["notes"].items():
            self.assertIsNone(note, f"a declined leg must leave no {name} note")
        self.assertEqual([], run["evidence"], "nothing is retained for a declined leg")

    def check_failed_manifest_step_declines(self, os_name: str) -> None:
        """A failed manifest step declines, but the tests ran."""
        run = self.leg(os_name, output=self.markers(manifest=1))
        self.assertEqual(0, run["returncode"], "the tests passed, so the leg passes")
        self.assertDeclined(run, os_name, "expected-test manifest step reported '1'")

    def test_every_archive_os_has_its_own_failed_manifest_test(self) -> None:
        assert_rows_have_tests(self, "test_failed_manifest_step_declines", ARCHIVE_OSES)

    def test_a_run_that_never_reached_its_tests_declines(self) -> None:
        run = self.leg("wsl", output="cross-check-tree: {TREE}\n", exit_code=1)
        self.assertDeclined(run, "wsl", "no cross-check-exit marker")
        self.assertEqual(1, run["returncode"])

    def test_a_tree_that_is_not_the_heads_declines(self) -> None:
        run = self.leg("wsl", output=self.markers(tree="0" * 40))
        self.assertDeclined(run, "wsl", "is not this head's tree")

    def test_a_dirty_remote_declines(self) -> None:
        run = self.leg("windows", output=self.markers(dirty=3))
        self.assertDeclined(run, "windows", "worktree was dirty")

    def test_a_filtered_run_declines(self) -> None:
        run = self.leg("wsl", "level2_")
        self.assertDeclined(run, "wsl", "narrowed by")

    def test_a_leg_whose_reports_cannot_be_fetched_declines(self) -> None:
        run = self.leg("wsl", fetch=False)
        self.assertDeclined(run, "wsl", "left no staged reports to fetch")

    def test_an_incomplete_run_declines_with_completions_codes(self) -> None:
        run = self.leg("windows", reports={"reported": {"t_one": "pass"}})
        self.assertDeclined(run, "windows", "completion-test-missing")

    def test_a_native_mode_run_publishes_nothing_and_fetches_nothing(self) -> None:
        for os_name in ("wsl", "windows"):
            with self.subTest(os=os_name):
                run = self.leg(os_name, "--features", "extra")
                self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
                self.assertIn("mode: native", run["stdout"])
                self.assertNotIn("publishing no", run["stdout"] + run["stderr"])
                self.assertFalse(
                    [c for c in run["calls"] if c["tool"] == "scp" and "-r" in c["argv"]],
                    "a native run stages no reports",
                )
                for note in run["notes"].values():
                    self.assertIsNone(note)

    def test_an_unreachable_origin_keeps_the_observation_local(self) -> None:
        def break_origin(repo: Path, git: Callable[..., str]) -> None:
            # Every push fails, so the publisher retries; the fixture's copy is
            # wrapped to skip production's randomized backoff (2-10 s) between
            # attempts, which this test is not about.
            scripts = repo / "scripts" / "ci"
            (scripts / "observation_notes.py").rename(scripts / "observation_notes_unhurried.py")
            (scripts / "observation_notes.py").write_text(UNHURRIED_PUBLISHER, encoding="utf-8")
            git("add", "-A")
            git("commit", "--quiet", "-m", "unhurried publisher")
            git("remote", "set-url", "--push", "origin", str(repo.parent / "gone.git"))

        run = self.leg("wsl", prepare=break_origin)
        self.assertEqual(0, run["returncode"], "the leg passed; only the remote copy failed")
        self.assertIn("locally; it could not be pushed", run["stdout"] + run["stderr"])
        self.assertEqual(1, len(self.observations(run, "wsl")), "the proof is on this host")
        self.assertEqual([], [r for r in run["remote_refs"] if "ci-local" in r])

    # -- rig busy, unreachable, interrupted ---------------------------------------

    def test_a_busy_rig_is_reported_as_busy_not_as_a_test_failure(self) -> None:
        run = self.leg("wsl", output="cross-check: gave up after 1800s\n", exit_code=75)
        self.assertEqual(1, run["returncode"])
        self.assertIn("wsl      BUSY", run["stdout"])
        self.assertIn("rig busy", run["stdout"] + run["stderr"])
        self.assertNotIn("publishing no", run["stdout"] + run["stderr"])
        self.assertFalse([c for c in run["calls"] if c["tool"] == "scp" and "-r" in c["argv"]])

    def test_an_unreachable_rig_is_reported_as_unreachable(self) -> None:
        run = self.leg("windows", output="", exit_code=255)
        self.assertIn("windows  UNREACHABLE", run["stdout"])
        self.assertEqual(1, run["returncode"])

    def test_an_interrupted_leg_records_nothing_and_keeps_earlier_proof(self) -> None:
        if sys.platform.startswith("linux") and "microsoft" in Path("/proc/version").read_text().lower():
            self.skipTest("--os all skips the local WSL2 leg on a WSL2 host")
        with tempfile.TemporaryDirectory(prefix="rig-reports-") as scratch:
            fetch_dirs = {
                HOSTS["windows"][1]: self.reports(Path(scratch), "windows"),
                HOSTS["wsl"][1]: self.reports(Path(scratch), "wsl"),
            }
            run = self.ship(
                "windows",
                publisher=True,
                declared=("windows", "wsl"),
                os_arg="all",
                remote_runs={
                    HOSTS["windows"][1]: {"output": self.markers()},
                    HOSTS["wsl"][1]: {"output": "cross-check-tree: {TREE}\n", "interrupt": True},
                },
                fetch_dirs=fetch_dirs,
            )
        self.assertNotEqual(0, run["returncode"])
        self.assertIn("cross-check: wsl interrupted; no observation recorded", run["stderr"])
        self.assertIn("windows  pass", run["stdout"])
        self.assertIn("wsl      INTERRUPTED", run["stdout"])
        self.assertEqual(1, len(self.observations(run, "windows")), "earlier proof is intact")
        self.assertIsNone(run["notes"]["wsl2-ubuntu"])
        self.assertEqual({"refs/notes/ci-local/windows-latest"}, {r for r in run["remote_refs"] if "ci-local" in r})

    def test_each_leg_is_published_before_the_next_leg_is_contacted(self) -> None:
        if sys.platform.startswith("linux") and "microsoft" in Path("/proc/version").read_text().lower():
            self.skipTest("--os all skips the local WSL2 leg on a WSL2 host")
        with tempfile.TemporaryDirectory(prefix="rig-reports-") as scratch:
            run = self.ship(
                "windows",
                publisher=True,
                declared=("windows", "wsl"),
                os_arg="all",
                remote_runs={
                    HOSTS["windows"][1]: {"output": self.markers()},
                    HOSTS["wsl"][1]: {"output": self.markers()},
                },
                fetch_dirs={
                    HOSTS["windows"][1]: self.reports(Path(scratch), "windows"),
                    HOSTS["wsl"][1]: self.reports(Path(scratch), "wsl"),
                },
            )
        self.assertEqual(0, run["returncode"], run["stdout"] + run["stderr"])
        windows = run["stdout"].index("published a passing windows-latest observation")
        wsl_leg = run["stdout"].index(f"== wsl ({HOSTS['wsl'][1]}")
        wsl = run["stdout"].index("published a passing wsl2-ubuntu observation")
        self.assertLess(windows, wsl_leg, "windows is published before the WSL2 leg starts")
        self.assertLess(wsl_leg, wsl)
        self.assertEqual(
            {"refs/notes/ci-local/windows-latest", "refs/notes/ci-local/wsl2-ubuntu"},
            {r for r in run["remote_refs"] if "ci-local" in r},
        )

    # -- what the rig is told to do ------------------------------------------------

    def test_every_rig_lists_its_expected_tests_before_running_them(self) -> None:
        for os_name, listing in (
            ("wsl", "just _expected_manifest L1 'alpha' \\\n    --archive-file \"$archive_file\" --workspace-remap \"$src\""),
            ("windows", "just _expected_manifest L1 'alpha' --archive-file $archiveFile --workspace-remap $nativeSrc"),
        ):
            with self.subTest(os=os_name):
                remote = self.ship(os_name)["remote"]
                self.assertIn(listing, remote)
                self.assertLess(remote.index("_expected_manifest L1"), remote.index("just _test "))
                self.assertIn("cross-check-manifest-exit", remote)
                binding = "export BISCUIT_CI_ENVIRONMENT" if os_name == "wsl" else "$env:BISCUIT_CI_ENVIRONMENT"
                self.assertLess(
                    remote.index(binding), remote.index("_expected_manifest L1"),
                    "the manifest is keyed by the environment the leg exports",
                )

    def test_the_staging_directory_survives_for_the_fetch(self) -> None:
        unix = self.ship("wsl")["remote"]
        self.assertIn('cp -R "$reports" "$reports_out"', unix)
        self.assertNotIn("-report.xml", unix)
        windows = self.ship("windows")["remote"]
        self.assertIn("Copy-Item $reports $reportsOut -Recurse -Force", windows)
        self.assertNotIn("-report.xml", windows)
        # The cleanup removes the consumer directory but not the per-run copy.
        self.assertNotIn("reportsOut -ErrorAction", windows.split("finally")[1])


stamp_row_tests(
    RigPublicationRunTests,
    "test_captured_leg_is_offered_to_the_client",
    UNIX_LEG_ENVIRONMENTS,
    RigPublicationRunTests.check_captured_leg_is_offered_to_the_client,
)
stamp_row_tests(
    RigPublicationRunTests,
    "test_failed_manifest_step_declines",
    ARCHIVE_OSES,
    RigPublicationRunTests.check_failed_manifest_step_declines,
)
stamp_row_tests(
    RigPublicationRunTests,
    "test_r2_leg_names_its_branch",
    R2_CHECKOUTS,
    RigPublicationRunTests.check_r2_leg_names_its_branch,
)
stamp_row_tests(
    RigPublicationRunTests,
    "test_remote_reports_are_discarded",
    ARCHIVE_OSES,
    RigPublicationRunTests.check_remote_reports_are_discarded,
)
stamp_row_tests(
    RigPublicationRunTests,
    "test_incomplete_capture",
    INCOMPLETE_CAPTURES,
    RigPublicationRunTests.check_incomplete_capture,
)
stamp_row_tests(
    RigPublicationRunTests,
    "test_under_r2_the_publishers_exit",
    R2_PUBLISHER_EXITS,
    RigPublicationRunTests.check_r2_publisher_exit,
)


class RigPublicationContractTests(unittest.TestCase):
    """The shape of the leg-end publication, read from the script.

    The behavior itself is executed in `RigPublicationRunTests`; these pin what
    a run cannot show from the outside: that nothing but the publisher writes
    notes, and the ordering the "publish as each cell finishes" contract needs.
    """

    def text(self) -> str:
        return SCRIPT.read_text(encoding="utf-8")

    def function_body(self, name: str) -> str:
        text = self.text()
        start = text.index(f"{name}() {{")
        return text[start : text.index("\n}\n", start)]

    def test_publication_goes_through_the_observation_publisher_only(self) -> None:
        body = self.function_body("publish_rig_observation")
        self.assertIn("scripts/ci/observation_notes.py publish-receipt --kind rig", body)
        self.assertIn("scripts/ci/evidence_client.py exec -- publish-receipt --kind rig", body)
        self.assertNotIn("git notes", body)
        self.assertNotIn("git push", body)
        self.assertNotIn("publish_wsl_receipt", self.text())

    def test_the_proof_is_retained_where_the_publisher_creates_the_per_run_directory(self) -> None:
        body = self.function_body("publish_rig_observation")
        self.assertIn("BISCUIT_CI_EVIDENCE_DIR", body)
        self.assertIn('--run-id "${run_id}"', body)

    def test_each_leg_is_recorded_before_the_next_one_starts(self) -> None:
        loop = self.text()[self.text().index('for os in "${ORDER[@]}"; do\n    [[ -n "${want[${os}]:-}" && -z'):]
        self.assertLess(loop.index("run_unix"), loop.index("publish_rig_observation"))
        self.assertLess(loop.index("publish_rig_observation"), loop.index("\ndone\n"))
        self.assertLess(loop.index("\ndone\n"), loop.index("print_summary"))

    def test_a_legs_predecessor_is_fixed_before_the_leg_runs(self) -> None:
        loop = self.text()[self.text().index('for os in "${ORDER[@]}"; do\n    [[ -n "${want[${os}]:-}" && -z'):]
        self.assertLess(loop.index("retry-predecessor"), loop.index("run_windows"))
        self.assertLess(loop.index("retry-predecessor"), loop.index("run_unix"))
        self.assertIn('--retry-of "${RETRY_OF[${os}]}"', self.function_body("publish_rig_observation"))

    def test_only_the_legacy_notes_publisher_names_its_rig_oses(self) -> None:
        body = self.function_body("notes_records")
        self.assertIn('"${mode}" == "archive"', body)
        self.assertIn('"$1" == "wsl"', body)
        self.assertIn('"$1" == "windows"', body)
        self.assertNotIn("linux", body)
        self.assertNotIn("macos", body)
        self.assertNotIn("is_rig", self.text())
        loop = self.text()[self.text().index('for os in "${ORDER[@]}"; do\n    [[ -n "${want[${os}]:-}" && -z'):]
        publish = loop[loop.rindex("if ((captured))", 0, loop.index("publish_rig_observation")):loop.index("publish_rig_observation")]
        self.assertIn('[[ "${AUTHORITY[${os}]}" != "notes" ]] || notes_records', publish)

    def test_interrupts_are_trapped_and_leave_a_nonzero_exit(self) -> None:
        text = self.text()
        self.assertIn("trap 'on_interrupt 130' INT", text)
        self.assertIn("trap 'on_interrupt 143' TERM", text)
        body = self.function_body("on_interrupt")
        self.assertIn("interrupted; no observation recorded", body)
        self.assertIn('exit "$1"', body)

    def test_the_script_still_parses(self) -> None:
        completed = subprocess.run(["bash", "-n", str(SCRIPT)], capture_output=True, text=True)
        self.assertEqual(0, completed.returncode, completed.stderr)

    def test_shellcheck_has_no_warnings_when_installed(self) -> None:
        if shutil.which("shellcheck") is None:
            self.skipTest("shellcheck is not installed")
        completed = subprocess.run(
            # `-x` follows the script's `source` of cross-check-hosts.sh, which
            # assigns the globals it reads.
            ["shellcheck", "-x", "-P", "SCRIPTDIR", "-S", "warning", str(SCRIPT)],
            capture_output=True,
            text=True,
        )
        self.assertEqual(0, completed.returncode, completed.stdout)


if __name__ == "__main__":
    unittest.main()
