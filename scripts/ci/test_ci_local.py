#!/usr/bin/env python3
"""Exercise the real local CI recipe with isolated command stubs, without Rust builds.

The one exception is the planner: the suites that need the real `ci-planner`
(a fed plan's projection, the scope job's step, the plan-shape fixtures) take
`BISCUIT_CI_PLANNER` or build `ci-planner-cli` once (`real_planner.py`).
"""

from __future__ import annotations

import copy
import functools
import hashlib
import json
import os
import re
import shutil
import subprocess
import tempfile
import sys
import unittest
import unittest.mock
from collections.abc import Callable, Mapping, Sequence
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import companion_suites  # noqa: E402
import evidence_report  # noqa: E402
import plan_fixtures  # noqa: E402
import schema  # noqa: E402
import tool_guard  # noqa: E402
from real_planner import real_planner, warm  # noqa: E402
from row_tests import assert_rows_have_tests, stamp_row_tests  # noqa: E402
from tool_guard import require_tools, requires_tools  # noqa: E402
from workflow_reading import (  # noqa: E402
    BLOCK_INDENT,
    WorkflowLayoutError,
    job_block,
    job_names,
    job_run_steps,
    job_steps,
    step_run_lines,
    step_script,
)


ROOT = Path(__file__).resolve().parents[2]
RECIPE = ROOT / "just" / "ci-local.just"
DEVOPS = ROOT / "just" / "devops.just"
CONSTRAINTS = ROOT / "scripts" / "ci" / "constraints.py"
LAUNCHER = ROOT / "scripts" / "ci" / "ci-planner.sh"
JUST = shutil.which("just")
#: The declared suite registry, the Rust planner's frozen table.
SUITE_REGISTRY = companion_suites.load_registry()
ARCHIVE_GUARD_SUITE = "archive-path-guard"
#: Where the suites that run the real planner say it is guaranteed to run.
REAL_PLANNER_ENFORCED_BY = "the repo-deps companion suites (BISCUIT_REQUIRE_CARGO)"

#: The only job that runs this suite. `preflight` does not, so the tools below
#: are declared required in exactly one place and a developer host without them
#: still skips. It installs `just`; `jq` and a Bash >= 4.4 are in the
#: ubuntu-latest runner image.
CI_TOOLING = (
    "`ci.yml`'s `ci-tooling` job, the only one that runs this suite, which "
    "installs just and sets BISCUIT_REQUIRE_JUST, BISCUIT_REQUIRE_JQ, and "
    "BISCUIT_REQUIRE_BASH"
)


def relocate_home(environment: dict[str, str], home: Path) -> None:
    """Point the recipe's default constraint store at a home the test owns.

    Both variables, because `constraints.py` reads `Path.home()`: HOME on
    Unix, USERPROFILE on native Windows. Without this the developer's real
    `~/.rusty-biscuit/ci-constraints/` would decide these tests.
    """
    home.mkdir(parents=True, exist_ok=True)
    environment["HOME"] = str(home)
    environment["USERPROFILE"] = str(home)
    environment.pop("BISCUIT_CI_CONSTRAINTS_DIR", None)


def thread_policy_recipe() -> str:
    lines = DEVOPS.read_text(encoding="utf-8").splitlines(keepends=True)
    recipes = []
    for name in ("_test_threads", "_test_l2_threads"):
        start = next(index for index, line in enumerate(lines) if line.startswith((f"{name}:", f"{name} ")))
        end = start + 1
        while end < len(lines) and (not lines[end].strip() or lines[end][0].isspace()):
            end += 1
        recipes.append("".join(lines[start:end]))
    return "\n".join(recipes)


#: Every stub planner's preamble. `command` is the `ci-planner` subcommand and
#: `args` the rest. It answers `compatibility --json` for the launcher's
#: carried mode with both plan generations these fixtures write.
STUB_PLANNER_PREAMBLE = (
    "import json, sys\n"
    "command, args = (sys.argv[1:2] or [''])[0], sys.argv[2:]\n"
    "if command == 'compatibility':\n"
    "    print(json.dumps({'kind': 'ci_planner_compatibility', 'plan_read': [10, 11, 14, 15]}))\n"
    "    raise SystemExit(0)\n"
)


def install_planner(root: Path, environment: dict[str, str], body: str) -> None:
    """The shipped launcher at `root/scripts/ci/ci-planner.sh`, with
    `BISCUIT_CI_PLANNER` naming a stub planner that runs `body` after
    `STUB_PLANNER_PREAMBLE`.

    The stub is `scripts/ci/planner-stub.py` (so `body` can import its
    neighbors), started by a Bash wrapper under this suite's own interpreter,
    so a broken `python3` on PATH never runs it.
    """
    scripts = root / "scripts" / "ci"
    scripts.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(LAUNCHER, scripts / "ci-planner.sh")
    (scripts / "planner-stub.py").write_text(STUB_PLANNER_PREAMBLE + body, encoding="utf-8")
    wrapper = scripts / "planner-stub"
    wrapper.write_text(f'#!/usr/bin/env bash\nexec "{sys.executable}" "$0.py" "$@"\n', encoding="utf-8")
    wrapper.chmod(0o755)
    environment["BISCUIT_CI_PLANNER"] = str(wrapper)


def install_logged_planner(root: Path, environment: dict[str, str], planner: Path, *, refuse_selection: bool) -> None:
    """The shipped launcher, with `BISCUIT_CI_PLANNER` naming a Bash wrapper
    around the REAL `planner` that appends each call's arguments to
    `$TEST_PLANNER_LOG`, one line per call.

    The launcher's own `compatibility --json` probe is not logged: it is how
    the carried mode picks a binary, not a planner operation. With
    `refuse_selection`, a selection (`select`, `context`, `resolve`) fails
    the recipe loudly instead of running.
    """
    scripts = root / "scripts" / "ci"
    scripts.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(LAUNCHER, scripts / "ci-planner.sh")
    refusal = (
        'case "${1:-}" in select | context | resolve)\n'
        '    echo "the planner selected scope although a plan was fed in" >&2; exit 1 ;;\nesac\n'
        if refuse_selection else ""
    )
    wrapper = root / "logged-planner"
    wrapper.write_text(
        "#!/usr/bin/env bash\n"
        'if [[ "${1:-}" != compatibility ]]; then printf \'%s\\n\' "$*" >> "$TEST_PLANNER_LOG"; fi\n'
        + refusal
        + f'exec "{planner}" "$@"\n',
        encoding="utf-8",
    )
    wrapper.chmod(0o755)
    environment["BISCUIT_CI_PLANNER"] = str(wrapper)


def change_inventory(source: Sequence[str] = (), documentation: Sequence[str] = (), *, diff_available: bool = True) -> dict:
    """A plan's `change_inventory` for these paths, in the shape the planner
    emits (each fixture plan carrying one is validated by `schema`)."""
    paths = {"configuration": [], "documentation": sorted(documentation), "source": sorted(source), "other": []}
    counts = {bucket: len(listed) for bucket, listed in paths.items()}
    return {
        "diff_available": diff_available,
        "paths": paths,
        "counts": {**counts, "total": sum(counts.values())},
        "deleted": [],
    }


def clean_policy_environment() -> dict[str, str]:
    environment = os.environ.copy()
    # Evidence storage would make `evidence_client.py` launch the binary.
    for key in (
        "BISCUIT_EVIDENCE_CLIENT",
        *(f"EVIDENCE_R2_{family}{name}" for family in ("", "READ_")
          for name in ("ENDPOINT", "BUCKET", "ACCESS_KEY_ID", "SECRET_ACCESS_KEY")),
    ):
        environment.pop(key, None)
    for key in (
        "CI",
        "GITHUB_ACTIONS",
        "BISCUIT_CI_ENVIRONMENT",
        "BISCUIT_CI_REPORTS_OUT",
        "BISCUIT_CI_TARGET_DIR",
        "BISCUIT_JUNIT_TARGET_DIR",
        "BISCUIT_JUNIT_WORKSPACE_ROOT",
        "NEXTEST_PROFILE",
        "NEXTEST_TEST_THREADS",
        "BISCUIT_CI_PLANNER",
    ):
        environment.pop(key, None)
    return environment


def gate_loop_package(name: str, **overrides: object) -> dict:
    """A plan package record carrying the fields the gate loop reads."""
    return {
        "package": name,
        "area": name,
        "gates": ["lint", "check", "L1", "L2"],
        "tiers": ["L1", "L2"],
        "test_args": "--features terminal-tests,daemon-tests",
        "check_args": f"-p {name}",
        "runner_tools": ["l2-serial"] if name == "serial" else [],
        "l2_backends": ["tmux"],
    } | overrides


def gate_loop_cells(name: str, l2: str = "execute") -> list[dict]:
    """`name`'s L1 and L2 cells on the fixture's host, `macos-latest`."""
    return [
        {"package": name, "environment": "macos-latest", "gate": "L1", "execution": "execute"},
        {"package": name, "environment": "macos-latest", "gate": "L2", "execution": l2},
    ]


def commit_fixture(root: Path, environment: dict[str, str], dirty: bool) -> None:
    """Commits the recipe fixture in `root` as a branch with an `origin`
    remote and a stub pre-push launcher that records how it was started."""
    # A run without selectors diffs against origin/main; the real parser
    # renders that (empty or one-file) diff.
    shutil.copyfile(ROOT / "scripts" / "ci" / "diff_scope.py", root / "scripts" / "ci" / "diff_scope.py")
    launcher = root / ".githooks" / "pre-push"
    launcher.parent.mkdir()
    launcher.write_text(
        "#!/bin/sh\n"
        'python3 -c \'import json, os, sys; json.dump({"args": sys.argv[1:], "stdin": sys.stdin.read(), '
        '"mode": os.environ.get("RUSTY_BISCUIT_PRE_PUSH"), "areas": os.environ.get("RUSTY_BISCUIT_PRE_PUSH_AREAS")}, '
        'open("hook.json", "w"))\' "$@"\n',
        encoding="utf-8",
    )
    (root / ".gitignore").write_text(
        "calls.jsonl\ncompanions.jsonl\nhook.json\nreports/\nhome/\npolluted-target/\n", encoding="utf-8"
    )
    git = ["git", "-C", str(root), "-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false"]
    quiet = {"check": True, "capture_output": True, "env": {**environment, "GIT_CONFIG_NOSYSTEM": "1"}}
    subprocess.run([*git, "init", "-q", "-b", "feature"], **quiet)
    subprocess.run([*git, "add", "-A"], **quiet)
    subprocess.run([*git, "commit", "-qm", "fixture"], **quiet)
    subprocess.run([*git, "remote", "add", "origin", "https://example.invalid/owner/repo.git"], **quiet)
    subprocess.run([*git, "update-ref", "refs/remotes/origin/main", "HEAD"], **quiet)
    if dirty:
        (root / "edited.txt").write_text("not committed\n", encoding="utf-8")


#: Each recipe run that cannot earn reuse: its arguments, the checkout state,
#: and the reason the run must print. One test per row, because each row runs
#: the real recipe over its own fixture.
SMOKE_RUNS: dict[str, tuple[tuple[str, ...], str, str]] = {
    "smoke_flag": (("--smoke", "--all"), "clean", "--smoke was given"),
    "all_packages": (("--all",), "clean", "package selectors and --all replace the push's selection"),
    "lint_only": (("--lint-only",), "dirty", "--lint-only changes what the push's validation would run or read"),
    "dirty_checkout": ((), "dirty", "the checkout has uncommitted or untracked changes"),
}

#: The plan's execution of an L2 cell no backend can host, and whether the run
#: succeeds. One test per row, because each row runs the real recipe.
UNHOSTABLE_L2_EXECUTIONS: dict[str, bool] = {"execute": False, "omit": True, "reuse": True}



@requires_tools("just", "jq", enforced_by=CI_TOOLING)
class CiLocalTests(unittest.TestCase):
    """The gate loop, fed the planner's two documents as they ship.

    The scope document carries no package matrix (Phase 8 of
    `2026-09-19-direct-cell-execution` retired it), so every per-package fact
    the loop acts on must come from the plan `--plan-out` writes.
    """

    def run_recipe(
        self,
        threads: str | None = None,
        cores: int = 16,
        reports: dict | None = None,
        packages: list[dict] | None = None,
        cells: list[dict] | None = None,
        arguments: Sequence[str] = ("--all", "--l2"),
        expect_success: bool = True,
        output: dict | None = None,
        plan_fields: dict | None = None,
        wrapper: str | None = "kache",
        repository: str | None = None,
    ) -> list[dict]:
        if packages is None:
            packages = [gate_loop_package(name) for name in ("parallel", "serial")]
        if cells is None:
            cells = [cell for record in packages for cell in gate_loop_cells(record["package"])]
        with tempfile.TemporaryDirectory(prefix="ci-local-test-") as temporary:
            root = Path(temporary)
            bin_dir = root / "bin"
            scripts = root / "scripts" / "ci"
            bin_dir.mkdir()
            scripts.mkdir(parents=True)
            shutil.copyfile(RECIPE, root / "ci-local.just")
            # The real wrapper decision, which picks the target directory.
            shutil.copyfile(ROOT / "scripts" / "kache-host.sh", root / "scripts" / "kache-host.sh")
            (root / "policy.just").write_text(thread_policy_recipe(), encoding="utf-8")
            (root / "justfile").write_text(
                'red := ""\ngreen := ""\nreset := ""\nimport "ci-local.just"\n',
                encoding="utf-8",
            )
            scope = {
                "packages": [record["package"] for record in packages],
                "full_scope": False,
                "change_class": "package",
                "full_scope_gates": [],
            }
            (root / "scope.json").write_text(json.dumps(scope), encoding="utf-8")
            # The recipe hands the planner `--plan-out`; the canonical plan it
            # writes there is what the loop and the archive-path guard's
            # attachment come from, so the stub has to produce it rather than
            # only stdout.
            (root / "plan.json").write_text(
                json.dumps({"packages": packages, "cells": cells, **(plan_fields or {})}),
                encoding="utf-8",
            )
            planner = (
                "from pathlib import Path\n"
                "assert command == 'select', sys.argv\n"
                "if '--plan-out' in args:\n"
                "    Path(args[args.index('--plan-out') + 1]).write_text(Path('plan.json').read_text())\n"
                "print(Path('scope.json').read_text())\n"
            )
            # Records each invocation's arguments, one line per invocation, so
            # the log's length is the invocation count. The RECIPE each suite
            # runs is `companion_suites.py`'s to resolve from `SUITE_REGISTRY`,
            # which `test_the_guard_runs_through_the_registrys_canonical_recipe`
            # pins against the real module.
            (scripts / "companion_suites.py").write_text(
                "#!/usr/bin/env python3\n"
                "import json, os, sys\n"
                "argv = sys.argv[1:]\n"
                'with open(os.environ["TEST_COMPANION_LOG"], "a", encoding="utf-8") as log:\n'
                '    log.write(json.dumps({"args": argv}) + "\\n")\n'
                'out = argv[argv.index("--out") + 1]\n'
                'open(out, "w", encoding="utf-8").write("{}\\n")\n',
                encoding="utf-8",
            )
            shutil.copyfile(CONSTRAINTS, scripts / "constraints.py")
            stubs = {
                "sniff": (
                    "import json, os, sys\n"
                    "if sys.argv[1:] == ['os', '--json']:\n"
                    "    print(json.dumps({'os_type': 'MacOS'}))\n"
                    "elif sys.argv[1:] == ['cpu', '--json']:\n"
                    "    print(json.dumps({'logical_cores': int(os.environ['TEST_CORES'])}))\n"
                    "else:\n"
                    "    raise SystemExit('unexpected sniff arguments: ' + repr(sys.argv))\n"
                ),
                "just": (
                    "import json, os, subprocess, sys\n"
                    "if sys.argv[1] in ('_test_threads', '_test_l2_threads'):\n"
                    "    raise SystemExit(subprocess.run([os.environ['TEST_REAL_JUST'], '--justfile', os.environ['TEST_POLICY_RECIPE'], *sys.argv[1:]], check=False).returncode)\n"
                    "assert sys.argv[1] in ('_lint', '_test', '_test_l2'), sys.argv\n"
                    "with open(os.environ['TEST_CALL_LOG'], 'a', encoding='utf-8') as log:\n"
                    "    log.write(json.dumps({'args': sys.argv[1:], "
                    "'threads': os.environ.get('BISCUIT_L2_THREADS'), "
                    "'backends': os.environ.get('BISCUIT_TEST_REQUIRED_BACKENDS'), "
                    "'target_dir': os.environ.get('CARGO_TARGET_DIR'), "
                    "'rustc_wrapper': os.environ.get('RUSTC_WRAPPER'), "
                    "'junit_target_dir': os.environ.get('BISCUIT_JUNIT_TARGET_DIR'), "
                    "'junit_workspace_root': os.environ.get('BISCUIT_JUNIT_WORKSPACE_ROOT'), "
                    "'nextest_profile': os.environ.get('NEXTEST_PROFILE')}) + '\\n')\n"
                ),
                "tmux": "raise SystemExit('tmux must only be detected, never started')\n",
                # `cargo check` is logged, never run: the check-only branch is
                # asserted by the arguments it passes, and no build happens.
                "cargo": (
                    "import json, os, sys\n"
                    "if sys.argv[1:] == ['nextest', '--version']:\n"
                    "    print('cargo-nextest 0.9.100')\n"
                    "    raise SystemExit(0)\n"
                    "if sys.argv[1:2] != ['check']:\n"
                    "    raise SystemExit('Rust builds are forbidden in this test')\n"
                    "with open(os.environ['TEST_CALL_LOG'], 'a', encoding='utf-8') as log:\n"
                    "    log.write(json.dumps({'args': ['cargo', *sys.argv[1:]]}) + '\\n')\n"
                ),
                # The build facts' toolchain, never a real compiler.
                "rustc": (
                    "import sys\n"
                    "assert sys.argv[1:] == ['-vV'], sys.argv\n"
                    "print('rustc 1.97.1 (stub)\\nhost: aarch64-apple-darwin\\nrelease: 1.97.1')\n"
                ),
            }
            for name, body in stubs.items():
                path = bin_dir / name
                path.write_text("#!/usr/bin/env python3\n" + body, encoding="utf-8")
                path.chmod(0o755)
            environment = clean_policy_environment()
            relocate_home(environment, root / "home")
            install_planner(root, environment, planner)
            environment.update({
                "PATH": str(bin_dir) + os.pathsep + environment.get("PATH", ""),
                "CARGO_TARGET_DIR": str(root / "polluted-target"),
                "TEST_CALL_LOG": str(root / "calls.jsonl"),
                "TEST_CORES": str(cores),
                "TEST_REAL_JUST": JUST,
                "TEST_POLICY_RECIPE": str(root / "policy.just"),
                "TEST_COMPANION_LOG": str(root / "companions.jsonl"),
            })
            # The hook runs this suite with CARGO_HOME exported, which would
            # hand the wrapper decision the developer's own Cargo config.
            environment["CARGO_HOME"] = str(root / "home" / ".cargo")
            environment.pop("CARGO_BUILD_RUSTC_WRAPPER", None)
            environment.pop("RUSTC_WRAPPER", None)
            if wrapper is not None:
                environment["RUSTC_WRAPPER"] = wrapper
            # The hook exports these for the run it wraps, and this suite can
            # run inside that run as a companion; a fed plan would refuse `--all`.
            for key in (
                "BISCUIT_L2_THREADS", "BISCUIT_TEST_REQUIRED_BACKENDS",
                "BISCUIT_CI_SCOPE_OUT", "BISCUIT_CI_PLAN_OUT", "BISCUIT_CI_PLAN_IN",
                "WEZTERM_UNIX_SOCKET", "KITTY_LISTEN_ON",
            ):
                environment.pop(key, None)
            if threads is not None:
                environment["BISCUIT_L2_THREADS"] = threads
            if reports is not None:
                environment["BISCUIT_CI_REPORTS_OUT"] = str(root / "reports")
            if repository is not None:
                commit_fixture(root, environment, dirty=repository == "dirty")
            result = subprocess.run(
                [JUST, "--justfile", str(root / "justfile"), "ci-local", *arguments],
                cwd=root,
                env=environment,
                capture_output=True,
                text=True,
                timeout=30,
            )
            if expect_success:
                self.assertEqual(0, result.returncode, result.stdout + result.stderr)
            else:
                self.assertNotEqual(0, result.returncode, result.stdout + result.stderr)
            if output is not None:
                output["stdout"] = result.stdout
                companion_log = root / "companions.jsonl"
                output["companions"] = (
                    [json.loads(line) for line in companion_log.read_text().splitlines()]
                    if companion_log.is_file()
                    else []
                )
                hook_log = root / "hook.json"
                output["hook"] = json.loads(hook_log.read_text()) if hook_log.is_file() else None
            if reports is not None:
                staged = root / "reports" / "gate-backends.jsonl"
                reports["gate_backends"] = (
                    [json.loads(line) for line in staged.read_text().splitlines()]
                    if staged.is_file()
                    else []
                )
                facts = root / "reports" / "build-facts.json"
                reports["build_facts"] = json.loads(facts.read_text()) if facts.is_file() else None
            log = root / "calls.jsonl"
            if not log.is_file():
                return []
            return [json.loads(line) for line in log.read_text().splitlines()]

    def test_a_hook_run_records_the_build_facts_of_the_checkout_it_runs_in(self) -> None:
        reports: dict = {}
        self.run_recipe(reports=reports)
        facts = reports["build_facts"]
        self.assertIsNotNone(facts)
        self.assertEqual(
            {"rust": "1.97.1", "target": "aarch64-apple-darwin", "nextest": "cargo-nextest 0.9.100",
             "profile": "test", "lint_rustflags": ""},
            {key: value for key, value in facts.items() if key != "env"},
        )
        # The gates' own environment, from which the capture derives the
        # effective flags, linker, and Cargo configuration; never a constant.
        variables = facts["env"]
        self.assertIsInstance(variables, dict)
        self.assertTrue(variables, "the gates' environment carries at least HOME or a CARGO_ variable")
        for name in variables:
            self.assertRegex(name, r"^(CARGO_|RUSTC|RUSTFLAGS$|HOME$|USERPROFILE$)")

    def test_a_standalone_run_is_labeled_smoke_and_a_hook_run_is_not(self) -> None:
        standalone: dict = {}
        self.run_recipe(output=standalone)
        self.assertIn("Evidence: none (smoke)", standalone["stdout"])
        hooked: dict = {}
        reports: dict = {}
        self.run_recipe(output=hooked, reports=reports)
        self.assertNotIn("Evidence: none (smoke)", hooked["stdout"])

    def test_a_bare_run_on_a_clean_committed_branch_is_the_hooks_validation_of_its_push(self) -> None:
        output: dict = {}
        calls = self.run_recipe(arguments=(), output=output, repository="clean")
        self.assertEqual([], calls, "no gate runs in this checkout")
        hook = output["hook"]
        self.assertIsNotNone(hook, output["stdout"])
        self.assertEqual(["origin", "https://example.invalid/owner/repo.git"], hook["args"])
        self.assertEqual("strict", hook["mode"])
        self.assertIsNone(hook["areas"], "an area override would make the hook's run smoke")
        local, head, remote, tip = hook["stdin"].split()
        self.assertEqual(("refs/heads/feature", "refs/heads/feature"), (local, remote))
        self.assertRegex(head, r"^[0-9a-f]{40}$")
        self.assertEqual("0" * len(head), tip, "the branch is new on origin")
        self.assertIn("Evidence: reusable: validating", output["stdout"])
        self.assertNotIn("Evidence: none (smoke)", output["stdout"])

    def check_smoke_run(self, row: str) -> None:
        """A run that cannot earn reuse says why and never starts the hook."""
        arguments, repository, reason = SMOKE_RUNS[row]
        output: dict = {}
        self.run_recipe(arguments=arguments, output=output, repository=repository)
        self.assertIsNone(output["hook"])
        self.assertIn(f"Evidence: none (smoke): {reason}", output["stdout"])

    def test_every_smoke_run_has_its_own_test(self) -> None:
        assert_rows_have_tests(self, "test_smoke_run", SMOKE_RUNS)

    def test_gates_use_local_evidence_profile_and_an_unwrapped_reserved_target(self) -> None:
        calls = self.run_recipe()
        self.assertTrue(calls)
        for call in calls:
            self.assertTrue(call["target_dir"].endswith("/target/ci-local"), call)
            self.assertEqual("", call["rustc_wrapper"])
            self.assertEqual("local-evidence", call["nextest_profile"])
            self.assertTrue(call["junit_target_dir"].endswith("/target"), call)
            self.assertEqual(
                call["junit_target_dir"].removesuffix("/target"),
                call["junit_workspace_root"],
            )

    def test_with_no_rustc_wrapper_the_gates_share_the_normal_target(self) -> None:
        # No wrapper, so no kache hardlinks to collide with: the gates build
        # where the developer's own builds go, here the exported directory.
        calls = self.run_recipe(wrapper=None)
        self.assertTrue(calls)
        for call in calls:
            self.assertTrue(call["target_dir"].replace("\\", "/").endswith("/polluted-target"), call)
            self.assertEqual("", call["rustc_wrapper"])

    def test_parallel_policy_is_bounded_and_does_not_leak_to_other_gates(self) -> None:
        calls = self.run_recipe()
        l2 = [call for call in calls if call["args"][0] == "_test_l2"]
        # 16 cores: parallel L2 takes half of them.
        self.assertEqual(["8", "1"], [call["threads"] for call in l2])
        for call in l2:
            self.assertEqual("tmux", call["backends"])
            self.assertEqual(["--features", "terminal-tests,daemon-tests"], call["args"][2:])
        other = [call for call in calls if call["args"][0] != "_test_l2"]
        self.assertEqual(4, len(other))
        self.assertTrue(all(call["threads"] is None and call["backends"] is None for call in other))

    def test_explicit_thread_override_is_preserved_for_every_package(self) -> None:
        for threads in ("1", "4"):
            with self.subTest(threads=threads):
                calls = self.run_recipe(threads=threads)
                l2 = [call for call in calls if call["args"][0] == "_test_l2"]
                self.assertEqual([threads, threads], [call["threads"] for call in l2])

    def test_each_l2_invocation_records_the_backends_it_required(self) -> None:
        # The receipt's backend proof is the intersection of these names with
        # the backends `test-toolkit` saw drive a test. Without this half a
        # Level 2 cell that merely SKIPPED — nextest prints PASS in about
        # 0.02 s — would be indistinguishable from evidence.
        reports: dict = {}
        self.run_recipe(reports=reports)
        self.assertEqual(
            [
                {"package": "parallel", "gate": "L2", "backends": ["tmux"]},
                {"package": "serial", "gate": "L2", "backends": ["tmux"]},
            ],
            reports["gate_backends"],
        )

    def test_parallel_policy_keeps_one_worker_on_small_hosts(self) -> None:
        calls = self.run_recipe(cores=3)
        l2 = [call for call in calls if call["args"][0] == "_test_l2"]
        self.assertEqual(["1", "1"], [call["threads"] for call in l2])

    def test_each_plan_gate_vocabulary_reaches_the_legacy_gate_it_folds_into(self) -> None:
        # The plan spells test gates by tier (`L1`, `L2`, `browser`); the loop
        # runs `lint`, `check`-only, `test`, and `L2`. A package the scope
        # names but the plan does not carry, and one with `gates = false`,
        # run nothing — the same answer the retired matrix gave by omission.
        packages = [
            gate_loop_package("lint-and-l1", gates=["lint", "L1"], tiers=["L1"]),
            gate_loop_package("browser-only", gates=["lint", "browser"], tiers=["browser"]),
            gate_loop_package("check-only", gates=["check"], tiers=[]),
            gate_loop_package("gates-false", gates=[], tiers=[]),
        ]
        cells = [
            cell
            for name in ("lint-and-l1", "browser-only")
            for cell in gate_loop_cells(name)
        ]
        cells.append({"package": "check-only", "environment": "macos-latest", "gate": "check", "execution": "execute"})
        calls = self.run_recipe(packages=packages, cells=cells)
        self.assertEqual(
            [
                ["_lint", "lint-and-l1"],
                ["_test", "lint-and-l1", "--no-fail-fast", "--features", "terminal-tests,daemon-tests"],
                ["_lint", "browser-only"],
                ["_test", "browser-only", "--no-fail-fast", "--features", "terminal-tests,daemon-tests"],
                ["cargo", "check", "-p", "check-only"],
            ],
            [call["args"] for call in calls],
        )

    def test_a_package_the_plan_does_not_carry_runs_nothing(self) -> None:
        calls = self.run_recipe(
            packages=[gate_loop_package("parallel")],
            cells=gate_loop_cells("parallel"),
            arguments=("--all",),
        )
        self.assertEqual(
            {"parallel"}, {call["args"][1] for call in calls}, "only the planned package runs"
        )

    def check_unhostable_l2_cell(self, execution: str) -> None:
        """An unhostable L2 cell fails only where the plan executes it."""
        # No non-focusing backend is available: `wezterm` needs a socket this
        # environment does not carry. Whether that is a failure is the plan's
        # call — its L2 cell on this host executes, or it is a governed gap.
        expect_success = UNHOSTABLE_L2_EXECUTIONS[execution]
        output: dict = {}
        calls = self.run_recipe(
            packages=[gate_loop_package("serial", l2_backends=["wezterm"])],
            cells=gate_loop_cells("serial", l2=execution),
            expect_success=expect_success,
            output=output,
        )
        self.assertNotIn("_test_l2", [call["args"][0] for call in calls])
        self.assertEqual(
            not expect_success,
            "L2 serial (no non-focusing backend available)" in output["stdout"],
            output["stdout"],
        )

    def test_every_unhostable_l2_execution_has_its_own_test(self) -> None:
        assert_rows_have_tests(self, "test_unhostable_l2_cell", UNHOSTABLE_L2_EXECUTIONS)

    def test_a_dry_run_lists_the_plans_test_arguments_and_runs_nothing(self) -> None:
        output: dict = {}
        calls = self.run_recipe(arguments=("--all", "--dry-run"), output=output)
        self.assertEqual([], calls)
        self.assertIn(
            "  parallel  (test: --features terminal-tests,daemon-tests)", output["stdout"]
        )
        self.assertIn("  serial  (test: --features terminal-tests,daemon-tests)", output["stdout"])


stamp_row_tests(CiLocalTests, "test_smoke_run", SMOKE_RUNS, CiLocalTests.check_smoke_run)
stamp_row_tests(
    CiLocalTests, "test_unhostable_l2_cell", UNHOSTABLE_L2_EXECUTIONS, CiLocalTests.check_unhostable_l2_cell
)


#: The guard owner's package record exactly as the planner writes a
#: guard-only selection: a lint gate, no
#: tier. Its one cell, in `GUARD_PLAN`, carries the companions as the whole
#: required work.
GUARD_PACKAGE = {
    "package": "test-toolkit",
    "area": "tools",
    "gates": ["lint"],
    "tiers": [],
    "test_args": "",
    "check_args": "-p test-toolkit",
    "runner_tools": [],
    "l2_backends": [],
}

GUARD_PLAN = {
    "schema_version": schema.RESOLVED_PLAN_SCHEMA_VERSION,
    "cells": [
        {
            "package": "test-toolkit",
            "area": "tools",
            "environment": "ubuntu-latest",
            "gate": "lint",
            "execution": "execute",
            "origin": "ci",
            "state": "pending",
            "reusable": False,
            "companions_only": True,
            "companions": [{"name": "archive-path-guard"}],
        }
    ],
}


def _guard_cell(**changes) -> dict:
    return {**GUARD_PLAN["cells"][0], **changes}


#: Guard-owner cells that must launch no guard, by case.
UNGUARDED_CELLS: dict[str, Callable[[], dict]] = {
    # A lint cell the guard is not attached to.
    "no attachment": lambda: _guard_cell(companions=[]),
    "omitted companions": lambda: {
        key: value for key, value in GUARD_PLAN["cells"][0].items() if key != "companions"
    },
    # The planner attaches companions before applying a prohibition, so a
    # prohibited cell still names the guard it must not launch.
    "prohibited": lambda: _guard_cell(
        execution="omit",
        origin="none",
        state="prohibited",
        prohibition={"owner": "ken", "reason": "fixture", "expiry": "2099-01-01"},
    ),
    "another environment": lambda: _guard_cell(environment="macos-latest"),
}


@requires_tools("just", "jq", enforced_by=CI_TOOLING)
class ArchiveGuardLocalExecutionTests(unittest.TestCase):
    """`2026-09-19-less-brittle`: local validation of a planned guard cell.

    The specification allows a local run to execute the planned guard through
    its canonical recipe OR to report that the Linux execution is outstanding.
    The recipe does both, because a macOS run cannot manufacture Linux evidence
    and a silent local pass would read as if it had.
    """

    @classmethod
    def setUpClass(cls) -> None:
        # The planner build is fixture work, not this class's tests'.
        warm(enforced_by=REAL_PLANNER_ENFORCED_BY)

    def guard_run(
        self,
        capture: dict,
        guard_cell: dict | None = None,
        arguments: Sequence[str] = ("--all", "--l2"),
    ) -> list[dict]:
        """One `ci-local` over the ordinary fixture plus one guard-owner cell.

        `guard_cell` replaces `GUARD_PLAN`'s executing guard cell.
        """
        ordinary = [gate_loop_package(name) for name in ("parallel", "serial")]
        return CiLocalTests.run_recipe(
            self,
            packages=[*ordinary, GUARD_PACKAGE],
            cells=[
                *(cell for record in ordinary for cell in gate_loop_cells(record["package"])),
                guard_cell if guard_cell is not None else GUARD_PLAN["cells"][0],
            ],
            plan_fields={key: value for key, value in GUARD_PLAN.items() if key != "cells"},
            arguments=arguments,
            output=capture,
        )

    def test_a_planned_guard_cell_runs_once_with_the_canonical_arguments(self) -> None:
        capture: dict = {}
        self.guard_run(capture)

        self.assertEqual(
            1,
            len(capture["companions"]),
            f"the guard must run exactly once: {capture['companions']}",
        )
        arguments = capture["companions"][0]["args"]
        self.assertEqual(
            [
                "--suites", '["archive-path-guard"]',
                "--environment", "ubuntu-latest",
                "--gate", "lint",
                "--plan",
            ],
            arguments[:7],
        )
        # The records run are the ones the plan carries on the guard owner's cell.
        self.assertEqual(["--package", "test-toolkit", "--out"], arguments[8:11])
        self.assertEqual(12, len(arguments), arguments)
        self.assertTrue(arguments[-1].endswith("/archive-path-guard.json"), arguments)

    def test_no_guard_runs_without_the_lint_gate(self) -> None:
        capture: dict = {}
        self.guard_run(capture, arguments=("--all", "--test-only"))
        self.assertEqual([], capture["companions"])

    def check_no_guard_runs(self, case: str) -> None:
        """No guard runs without an executing Ubuntu guard attachment; each
        case is its own test (stamped below the class)."""
        capture: dict = {}
        self.guard_run(capture, guard_cell=UNGUARDED_CELLS[case]())
        self.assertEqual([], capture["companions"])
        self.assertNotIn("OUTSTANDING", capture["stdout"])

    def test_every_unguarded_cell_has_its_own_test(self) -> None:
        assert_rows_have_tests(self, "test_no_guard_runs", UNGUARDED_CELLS)

    def test_the_guard_runs_through_the_registrys_canonical_recipe(self) -> None:
        # The recipe string itself is `companion_suites.py`'s to resolve, from
        # the one registry CI reads. This is the other half of the proof above:
        # the arguments the recipe passes select exactly this record, and the
        # record names the canonical recipe.
        records = companion_suites.companion_records(
            SUITE_REGISTRY, ["archive-path-guard"], "ubuntu-latest", "lint"
        )
        self.assertEqual(
            ["cd tools/test-toolkit && just archive-path-guard"],
            [record["recipe"] for record in records],
        )

    def test_a_companions_only_cell_does_not_lint_its_package(self) -> None:
        capture: dict = {}
        calls = self.guard_run(capture)
        self.assertEqual(
            [],
            [call for call in calls if call["args"][:2] == ["_lint", "test-toolkit"]],
            "the planner selected the guard, not the package; clippy is CI's to "
            "skip and must be skipped here too",
        )

    def test_a_non_linux_host_reports_the_linux_execution_as_outstanding(self) -> None:
        # The stub host is macOS. A local pass on it proves the source policy
        # holds in this tree; it is not the ubuntu-latest execution the plan
        # scheduled, and the run must say so rather than let a green summary
        # line imply otherwise.
        capture: dict = {}
        self.guard_run(capture)
        self.assertIn("not ubuntu-latest", capture["stdout"])
        self.assertIn(
            "test-toolkit/ubuntu-latest/lint remains OUTSTANDING", capture["stdout"]
        )

    def test_a_guard_only_lint_cell_is_reusable(self) -> None:
        # The guard scans the whole checkout, so its pass closes the cell for
        # that exact tree.
        planner = real_planner(enforced_by=REAL_PLANNER_ENFORCED_BY)
        plan = json.loads(
            subprocess.run(
                [str(planner), "select", "--resolved-plan", "darkmatter/dmls/src/lib.rs"],
                cwd=ROOT,
                capture_output=True,
                text=True,
                check=True,
            ).stdout
        )
        guard_cells = [
            cell
            for cell in plan["cells"]
            if cell["package"] == "test-toolkit" and cell["gate"] == "lint"
        ]
        self.assertEqual(1, len(guard_cells), guard_cells)
        self.assertTrue(guard_cells[0]["companions_only"])
        self.assertTrue(guard_cells[0]["reusable"])
        self.assertEqual(
            [ARCHIVE_GUARD_SUITE],
            [companion["name"] for companion in guard_cells[0]["companions"]],
        )


stamp_row_tests(
    ArchiveGuardLocalExecutionTests,
    "test_no_guard_runs",
    UNGUARDED_CELLS,
    ArchiveGuardLocalExecutionTests.check_no_guard_runs,
)


@requires_tools("just", "jq", enforced_by=CI_TOOLING)
class CiLocalDiffScopeTests(unittest.TestCase):
    """`just ci-local`'s selection boundary, run over a real repository.

    The third caller of the planner, and the only one whose changed set also
    unions untracked files. It has to declare deletions exactly as CI's scope
    step does, and an untracked file — which no diff reports and which can
    never be a deletion — must not be dragged into that declaration.
    """

    @classmethod
    def setUpClass(cls) -> None:
        require_tools("just", "jq", "git", enforced_by=CI_TOOLING)

    #: Enough of a legacy projection for the recipe to reach its `--dry-run`
    #: exit: one package, so the zero-package branch (which reads the plan
    #: through `jq`) is not taken.
    SCOPE_DOCUMENT = {
        "packages": ["alpha"],
        "full_scope": False,
        "change_class": "package",
        "full_scope_gates": [],
        "matrix": [{"package": "alpha", "gates": ["lint"], "tiers": ["L1"],
                    "test_args": "", "runner_tools": [], "archive_includes": [],
                    "sidecars": [], "l2_environments": [], "l2_backends": []}],
    }

    def planner_arguments(self) -> list[str]:
        """Every argument `ci-local` handed the planner, for a fixture whose
        `base..head` deletes one Rust file and renames another, and whose
        working tree carries one untracked file."""
        with tempfile.TemporaryDirectory(prefix="ci-local-scope-") as temporary:
            root = Path(temporary).resolve()
            scripts = root / "scripts" / "ci"
            scripts.mkdir(parents=True)
            shutil.copyfile(RECIPE, root / "ci-local.just")
            (root / "policy.just").write_text(thread_policy_recipe(), encoding="utf-8")
            (root / "justfile").write_text(
                'red := ""\ngreen := ""\nreset := ""\nimport "ci-local.just"\n',
                encoding="utf-8",
            )
            shutil.copyfile(CONSTRAINTS, scripts / "constraints.py")
            # The parser is the boundary under test, so the shipped one runs.
            shutil.copyfile(ROOT / "scripts" / "ci" / "diff_scope.py",
                            scripts / "diff_scope.py")
            planner = (
                "import os\n"
                "with open(os.environ['TEST_PLANNER_LOG'], 'w', encoding='utf-8') as log:\n"
                "    log.write(json.dumps(sys.argv[1:]))\n"
                f"print(json.dumps({self.SCOPE_DOCUMENT!r}))\n"
            )
            # Installed before the commits, so the stub is no changed file.
            planner_environment: dict[str, str] = {}
            install_planner(root, planner_environment, planner)

            for name, body in (
                ("kept.rs", "pub fn kept() {}\n"),
                ("gone.rs", "pub fn gone() {}\n"),
                ("before.rs", "pub fn moved() {}\n"),
            ):
                (root / name).write_text(body, encoding="utf-8")
            fixture_git(root, "init", "-q", "-b", "main")
            fixture_git(root, "add", "-A")
            fixture_git(root, "commit", "-q", "-m", "base")
            base = fixture_git(root, "rev-parse", "HEAD")
            (root / "kept.rs").write_text("pub fn kept() { let _ = 1; }\n", encoding="utf-8")
            fixture_git(root, "rm", "-q", "gone.rs")
            fixture_git(root, "mv", "before.rs", "after.rs")
            fixture_git(root, "add", "-A")
            fixture_git(root, "commit", "-q", "-m", "head")
            (root / "untracked.rs").write_text("pub fn fresh() {}\n", encoding="utf-8")

            environment = clean_policy_environment()
            relocate_home(environment, root / "home")
            environment.update(planner_environment)
            environment.update({
                "TEST_PLANNER_LOG": str(root / "planner.json"),
                "CI_LOCAL_BASE": base,
            })
            for key in ("BISCUIT_CI_SCOPE_OUT", "BISCUIT_CI_PLAN_OUT",
                        "BISCUIT_CI_PLAN_IN", "GIT_DIR", "GIT_WORK_TREE",
                        "GIT_INDEX_FILE"):
                environment.pop(key, None)
            result = subprocess.run(
                [JUST, "--justfile", str(root / "justfile"), "ci-local", "--dry-run"],
                cwd=root, env=environment, capture_output=True, text=True, timeout=60,
            )
            self.assertEqual(0, result.returncode, result.stdout + result.stderr)
            return json.loads((root / "planner.json").read_text(encoding="utf-8"))

    def test_the_recipe_declares_its_deletion_and_lists_the_rename_destination(self) -> None:
        command, *arguments = self.planner_arguments()
        self.assertEqual("select", command)
        separator = arguments.index("--")
        options, changed = arguments[:separator], arguments[separator + 1:]
        deleted = [
            options[index + 1]
            for index, option in enumerate(options)
            if option == "--deleted"
        ]
        self.assertEqual(["gone.rs"], deleted)
        # The deletion changed; its destination-less rename partner did not
        # change under its old name, and the untracked file is neither.
        self.assertEqual({"after.rs", "gone.rs", "kept.rs", "untracked.rs"}, set(changed))
        self.assertNotIn("before.rs", changed)
        self.assertNotIn("before.rs", deleted)
        self.assertNotIn("untracked.rs", deleted)
        # The rename's source reaches the planner only as the old name the
        # test-input search looks for.
        renamed = [
            options[index + 1]
            for index, option in enumerate(options)
            if option == "--renamed-from"
        ]
        self.assertEqual(["before.rs"], renamed)


#: The CI markers the thread policy honors, one test each: every row runs the
#: real `just` recipe once per core count.
CI_MARKERS: dict[str, dict[str, str]] = {
    "ci": {"CI": "true"},
    "github_actions": {"GITHUB_ACTIONS": "true"},
    "biscuit_ci_environment": {"BISCUIT_CI_ENVIRONMENT": "windows-latest"},
}

#: The hosts the L2 policy must treat alike, one test each.
L2_POLICY_HOSTS: dict[str, dict[str, str] | None] = {
    "local": None,
    "ci": {"CI": "true"},
    "github_actions": {"GITHUB_ACTIONS": "true"},
    "biscuit_ci_environment": {"BISCUIT_CI_ENVIRONMENT": "macos-latest"},
}


class ThreadPolicyTests(unittest.TestCase):
    def run_policy(
        self, cores: int, markers: dict[str, str] | None = None, sniff_fails: bool = False, recipe_name: str = "_test_threads"
    ) -> str:
        with tempfile.TemporaryDirectory(prefix="test-thread-policy-") as temporary:
            root = Path(temporary)
            bin_dir = root / "bin"
            bin_dir.mkdir()
            recipe = root / "justfile"
            recipe.write_text(thread_policy_recipe(), encoding="utf-8")
            sniff = bin_dir / "sniff"
            sniff.write_text(
                "#!/usr/bin/env python3\nimport json, os, sys\n"
                "assert sys.argv[1:] == ['cpu', '--json'], sys.argv\n"
                "if os.environ.get('TEST_SNIFF_FAILS') == '1':\n    raise SystemExit(1)\n"
                "print(json.dumps({'logical_cores': int(os.environ['TEST_CORES'])}))\n",
                encoding="utf-8",
            )
            sniff.chmod(0o755)
            for name in ("getconf", "sysctl", "nproc"):
                path = bin_dir / name
                path.write_text(
                    "#!/usr/bin/env python3\nimport os\nprint(os.environ['TEST_CORES'])\n",
                    encoding="utf-8",
                )
                path.chmod(0o755)
            environment = clean_policy_environment()
            environment.update({
                "PATH": str(bin_dir) + os.pathsep + environment.get("PATH", ""),
                "TEST_CORES": str(cores),
                "TEST_SNIFF_FAILS": "1" if sniff_fails else "0",
            })
            environment.update(markers or {})
            result = subprocess.run(
                [JUST, "--justfile", str(recipe), recipe_name],
                cwd=root,
                env=environment,
                capture_output=True,
                text=True,
                timeout=10,
            )
            self.assertEqual(0, result.returncode, result.stdout + result.stderr)
            actual = result.stdout.strip()
            self.assertRegex(actual, r"^[1-9][0-9]*$")
            return actual

    def test_local_policy_leaves_two_cores_with_one_thread_floor(self) -> None:
        for cores, expected in ((1, 1), (2, 1), (3, 1), (4, 2), (5, 3), (8, 6), (16, 14)):
            with self.subTest(cores=cores):
                self.assertEqual(str(expected), self.run_policy(cores))

    def check_ci_marker(self, row: str) -> None:
        """Each CI marker keeps all cores on small runners."""
        for cores, expected in ((1, 1), (2, 2), (3, 3), (4, 4), (5, 3), (8, 6), (16, 14)):
            with self.subTest(cores=cores):
                self.assertEqual(str(expected), self.run_policy(cores, CI_MARKERS[row]))

    def test_every_ci_marker_has_its_own_test(self) -> None:
        assert_rows_have_tests(self, "test_ci_marker", CI_MARKERS)

    def test_false_ci_markers_keep_local_policy(self) -> None:
        self.assertEqual("2", self.run_policy(4, {"CI": "false", "GITHUB_ACTIONS": "false", "BISCUIT_CI_ENVIRONMENT": ""}))

    def check_l2_policy(self, row: str) -> None:
        """L2 takes half the cores, rounded down, on every host."""
        for cores, expected in ((1, 1), (2, 1), (3, 1), (4, 2), (5, 2), (8, 4), (16, 8)):
            with self.subTest(cores=cores):
                self.assertEqual(str(expected), self.run_policy(cores, L2_POLICY_HOSTS[row], recipe_name="_test_l2_threads"))

    def test_every_l2_policy_host_has_its_own_test(self) -> None:
        assert_rows_have_tests(self, "test_l2_policy", L2_POLICY_HOSTS)

    def test_platform_fallback_retains_policy_when_sniff_fails(self) -> None:
        self.assertEqual("6", self.run_policy(8, sniff_fails=True))
        self.assertEqual("4", self.run_policy(4, {"CI": "true"}, sniff_fails=True))


stamp_row_tests(ThreadPolicyTests, "test_ci_marker", CI_MARKERS, ThreadPolicyTests.check_ci_marker)
stamp_row_tests(ThreadPolicyTests, "test_l2_policy", L2_POLICY_HOSTS, ThreadPolicyTests.check_l2_policy)


@requires_tools("just", "jq", enforced_by=CI_TOOLING)
class L1ThreadForwardingTests(unittest.TestCase):
    def test_canonical_l1_forwards_default_and_preserves_explicit_override(self) -> None:
        lines = DEVOPS.read_text(encoding="utf-8").splitlines(keepends=True)
        start = next(index for index, line in enumerate(lines) if line.startswith("_test pkg "))
        end = start + 1
        while end < len(lines) and (not lines[end].strip() or lines[end][0].isspace()):
            end += 1
        recipe = "".join(lines[start:end])
        for override, expected in ((None, "14"), ("1", "1"), ("7", "7")):
            with self.subTest(override=override), tempfile.TemporaryDirectory(prefix="l1-threads-") as temporary:
                root = Path(temporary)
                bin_dir = root / "bin"
                bin_dir.mkdir()
                policy = root / "policy.just"
                policy.write_text(thread_policy_recipe(), encoding="utf-8")
                justfile = root / "justfile"
                justfile.write_text(
                    "".join(f'{name} := ""\n' for name in ("bold", "reset", "red", "green", "yellow"))
                    + "_storage_preflight:\n    @true\n\n_stage_junit_reset:\n    @true\n\n" + recipe,
                    encoding="utf-8",
                )
                stubs = {
                    "sniff": "import json\nprint(json.dumps({'logical_cores': 16}))\n",
                    "cargo": (
                        "import json, os, sys\n"
                        "assert sys.argv[1] == 'nextest', sys.argv\n"
                        "assert sys.argv[2] in ('--version', 'run'), sys.argv\n"
                        "if sys.argv[2] == 'run':\n"
                        "    with open(os.environ['TEST_CALL_LOG'], 'a') as log:\n"
                        "        log.write(json.dumps({'args': sys.argv[1:], 'threads': os.environ.get('NEXTEST_TEST_THREADS')}) + '\\n')\n"
                    ),
                    "just": (
                        "import os, subprocess, sys\n"
                        "if sys.argv[1] == '_test_threads':\n"
                        "    assert 'TEST_POLICY_FORBIDDEN' not in os.environ, 'explicit override must skip calculation'\n"
                        "    raise SystemExit(subprocess.run([os.environ['TEST_REAL_JUST'], '--justfile', os.environ['TEST_POLICY_RECIPE'], '_test_threads'], check=False).returncode)\n"
                        "if sys.argv[1] == '_tier_filter':\n    print('all()')\n"
                        "else:\n    assert sys.argv[1] in ('_stage_junit_reset', '_stage_junit', '_speak', '_report_elapsed'), sys.argv\n"
                    ),
                }
                for name, body in stubs.items():
                    path = bin_dir / name
                    path.write_text("#!/usr/bin/env python3\n" + body, encoding="utf-8")
                    path.chmod(0o755)
                environment = clean_policy_environment()
                for key in ("BISCUIT_BUILD_SCOPE", "BISCUIT_BUILD_FEATURES", "BISCUIT_TEST_RECORD_TIMING"):
                    environment.pop(key, None)
                environment.update({
                    "PATH": str(bin_dir) + os.pathsep + environment.get("PATH", ""),
                    "BISCUIT_NEXTEST_BIN": "cargo nextest",
                    "TEST_REAL_JUST": JUST,
                    "TEST_POLICY_RECIPE": str(policy),
                    "TEST_CALL_LOG": str(root / "calls.jsonl"),
                })
                if override is not None:
                    environment["NEXTEST_TEST_THREADS"] = override
                    environment["TEST_POLICY_FORBIDDEN"] = "1"
                result = subprocess.run(
                    [JUST, "--justfile", str(justfile), "_test", "fixture-package"],
                    cwd=root, env=environment, capture_output=True, text=True, timeout=10,
                )
                self.assertEqual(0, result.returncode, result.stdout + result.stderr)
                calls = [json.loads(line) for line in (root / "calls.jsonl").read_text().splitlines()]
                self.assertEqual(1, len(calls))
                self.assertEqual(expected, calls[0]["threads"])
                self.assertEqual(["nextest", "run", "-p", "fixture-package"], calls[0]["args"][:4])

    def test_a_narrowed_l1_fails_on_no_tests_and_does_not_leak_its_filter(self) -> None:
        # docs/cicd/test-inputs.md. `repo-deps`' archive fixtures run
        # `just _test` from inside a test; an exported narrowing reached them
        # and selected nothing, so `_test` consumes it before nextest starts.
        lines = DEVOPS.read_text(encoding="utf-8").splitlines(keepends=True)
        start = next(index for index, line in enumerate(lines) if line.startswith("_test pkg "))
        end = start + 1
        while end < len(lines) and (not lines[end].strip() or lines[end][0].isspace()):
            end += 1
        recipe = "".join(lines[start:end])
        with tempfile.TemporaryDirectory(prefix="l1-narrow-") as temporary:
            root = Path(temporary)
            bin_dir = root / "bin"
            bin_dir.mkdir()
            justfile = root / "justfile"
            justfile.write_text(
                "".join(f'{name} := ""\n' for name in ("bold", "reset", "red", "green", "yellow"))
                + "_storage_preflight:\n    @true\n\n_stage_junit_reset:\n    @true\n\n" + recipe,
                encoding="utf-8",
            )
            stubs = {
                "cargo": (
                    "import json, os, sys\n"
                    "if sys.argv[2] == 'run':\n"
                    "    with open(os.environ['TEST_CALL_LOG'], 'a') as log:\n"
                    "        log.write(json.dumps({'args': sys.argv[1:], "
                    "'narrow': os.environ.get('BISCUIT_TEST_NARROW')}) + '\\n')\n"
                ),
                "just": (
                    "import sys\n"
                    "if sys.argv[1] == '_tier_filter':\n    print('all()')\n"
                    "elif sys.argv[1] == '_test_threads':\n    print('2')\n"
                ),
            }
            for name, body in stubs.items():
                path = bin_dir / name
                path.write_text("#!/usr/bin/env python3\n" + body, encoding="utf-8")
                path.chmod(0o755)
            environment = clean_policy_environment()
            environment.update({
                "PATH": str(bin_dir) + os.pathsep + environment.get("PATH", ""),
                "BISCUIT_NEXTEST_BIN": "cargo nextest",
                "BISCUIT_TEST_NARROW": "binary_id(fixture-package::l1)",
                "TEST_CALL_LOG": str(root / "calls.jsonl"),
            })
            result = subprocess.run(
                [JUST, "--justfile", str(justfile), "_test", "fixture-package"],
                cwd=root, env=environment, capture_output=True, text=True, timeout=10,
            )
            self.assertEqual(0, result.returncode, result.stdout + result.stderr)
            calls = [json.loads(line) for line in (root / "calls.jsonl").read_text().splitlines()]
        self.assertEqual(1, len(calls))
        self.assertIn("--no-tests=fail", calls[0]["args"])
        self.assertIsNone(calls[0]["narrow"], "the narrowing leaked into the test processes")


def timed_cell(package: str, environment: str, gate: str, **extra: object) -> dict:
    return {"package": package, "environment": environment, "gate": gate,
            "execution": "execute", "state": "pending", **extra}


class TestEvidenceEstimates(unittest.TestCase):
    """How the report's times are chosen: per system, and never local for GitHub."""

    WINDOWS = ("alpha", "windows-latest", "L1")
    LINUX = ("alpha", "ubuntu-latest", "L1")

    def times(self, host: str = "macos-latest", github: dict | None = None, checks: dict | None = None):
        one = evidence_report.Estimate
        recorded = evidence_report.History({self.WINDOWS: one(100, 30.0)}, {self.WINDOWS: one(50, 40.0)})
        return evidence_report.Times(host, recorded, github or {}, {("alpha", "L1"): 100}, checks or {})

    def test_an_estimate_is_the_median_of_the_newest_whole_runs(self) -> None:
        runs = [(1, 100, 500.0), *((time, 100, float(time)) for time in range(10, 15)), (20, 3, 0.5)]
        self.assertEqual(evidence_report.Estimate(100, 12.0), evidence_report.estimate(runs))

    def test_local_and_github_times_stay_apart(self) -> None:
        cell, job = timed_cell(*self.WINDOWS), evidence_report.JobTime
        self.assertEqual(job(80.0), self.times().expected(cell), "twice the recorded tests, twice the time")
        self.assertEqual(job(300.0), self.times(github={self.WINDOWS: job(300.0)}).expected(cell))
        self.assertEqual(job(30.0), self.times(host="windows-latest").expected(cell))
        self.assertIsNone(self.times().expected(timed_cell(*self.LINUX)))

    def test_recorded_lint_and_compile_times_become_estimates(self) -> None:
        with tempfile.TemporaryDirectory(prefix="local-checks-") as temporary:
            log = Path(temporary) / "timings" / "local-checks.jsonl"
            self.assertEqual({}, evidence_report.local_checks(log))
            for seconds in (900, 10, 30, 20, 40, 50):
                evidence_report.record(log, "alpha", "lint", seconds)
            host = evidence_report.host_environment()
            checks = evidence_report.local_checks(log)
            self.assertEqual({("alpha", host, "lint"): 30.0}, checks, "the newest five")
            self.assertEqual(30.0, self.times(host=host, checks=checks).expected(timed_cell("alpha", host, "lint")).seconds)

    def test_a_job_stopped_at_its_time_limit_is_a_lower_bound(self) -> None:
        names = {name: f"area-ci (a) / Run package work / test ({name}, L1, windows-latest, windows-latest)" for name in ("a", "b", "c")}
        ends = {"a": ("success", "00:05:00"), "b": ("cancelled", "00:45:00"), "c": ("cancelled", "00:05:00")}
        jobs = [{"name": names[key], "conclusion": conclusion, "started_at": "2026-12-26T00:00:00Z", "completed_at": f"2026-12-26T{end}Z"}
                for key, (conclusion, end) in ends.items()]
        with tempfile.TemporaryDirectory(prefix="github-jobs-") as temporary, unittest.mock.patch.object(
            evidence_report, "gh", side_effect=lambda *words: [{"databaseId": 7}] if words[0] == "run" else [{"jobs": jobs}]
        ), unittest.mock.patch.object(evidence_report, "partial_cells", return_value=set()):
            times = evidence_report.github_times(Path(temporary) / "jobs.json")
        self.assertEqual({("a", "windows-latest", "L1"): (300.0, False), ("b", "windows-latest", "L1"): (2700.0, True)}, times)
        self.assertEqual("45m+", evidence_report.spell_time(times["b", "windows-latest", "L1"]))

    def test_github_job_names_give_the_package_gate_and_system(self) -> None:
        for name, expected in (
            ("area-ci (sniff) / Run package work / check (sniff, check, ubuntu-latest, ubuntu-latest)", ("sniff", "check", "ubuntu-latest")),
            ("area-ci (a) / Run package work / wsl2 (a-cli, L1, wsl2-ubuntu, windows-latest) / Run guest tests", ("a-cli", "L1", "wsl2-ubuntu")),
        ):
            self.assertEqual(expected, evidence_report.JOB_NAME.search(name).groups())
        self.assertIsNone(evidence_report.JOB_NAME.search("area-ci (sniff) / Check required results"))

    def test_an_earlier_failure_is_marked_until_something_passes(self) -> None:
        failed = evidence_report.failed_cells({"evidence_rejections": ["failed-cell: alpha/windows-latest/L1 failed; x", "stale: y"]})
        cell = timed_cell(*self.WINDOWS)
        self.assertEqual("✗", evidence_report.mark(cell, failed))
        self.assertEqual("✓", evidence_report.mark({**cell, "execution": "reuse", "state": "reused"}, failed))

    NARROWED = {"test_filter": "test(=a)", "filter_kind": "test-code"}

    def test_a_pass_of_selected_tests_is_not_a_pass_of_the_suite(self) -> None:
        reused = {"execution": "reuse", "state": "reused"}
        self.assertEqual("◐", evidence_report.mark(timed_cell(*self.LINUX, **{**reused, **self.NARROWED}), set()))
        self.assertEqual("✓", evidence_report.mark(timed_cell(*self.LINUX, **reused), set()))

    def test_a_recorded_lint_passes_unless_its_other_checks_remain(self) -> None:
        lint = ("alpha", "ubuntu-latest", "lint")
        credited = timed_cell(*lint, **{"execution": "reuse", "state": "reused", "evidence": {"outcome": "pass"}})
        self.assertEqual("✓", evidence_report.mark(credited, set()))
        partly = timed_cell(*lint, companions_only=True, clippy_evidence={"outcome": "pass"})
        self.assertEqual("○", evidence_report.mark(partly, set()))
        job = evidence_report.JobTime(90.0)
        self.assertIsNone(self.times(github={lint: job}).expected(partly), "the whole lint's time is not what is left")

    def test_partial_runs_neither_get_nor_give_whole_suite_times(self) -> None:
        job = evidence_report.JobTime(300.0)
        self.assertIsNone(self.times(github={self.LINUX: job}).expected(timed_cell(*self.LINUX, **self.NARROWED)))
        evidence = {"gate": "L1", "counts": {"total": 3}}
        reused = timed_cell(*self.LINUX, **{"execution": "reuse", "evidence": evidence})
        self.assertEqual({("alpha", "L1"): 3}, evidence_report.measured_sizes({"cells": [reused]}))
        self.assertEqual({}, evidence_report.measured_sizes({"cells": [{**reused, **self.NARROWED}]}))
        passed = {"package": "alpha", "gate": "L1", "completion": "complete", "outcome": "pass", "counts": {"total": 3}, "duration_s": 1}
        for cell, expected in ((passed, {self.LINUX: evidence_report.Estimate(3, 1)}), ({**passed, **self.NARROWED}, {})):
            with unittest.mock.patch.object(evidence_report, "read_notes", return_value=[{"observations": [{"cell": cell}]}]):
                self.assertEqual(expected, evidence_report.history(["ubuntu-latest"]).local)

    def test_a_github_run_gives_no_time_for_its_partial_checks(self) -> None:
        jobs = [{"name": f"area-ci (a) / Run package work / test ({name}, L1, ubuntu-latest, ubuntu-latest)", "conclusion": "success",
                 "started_at": "2026-12-26T00:00:00Z", "completed_at": "2026-12-26T00:05:00Z"} for name in ("a", "b")]
        for partial, expected in (({("a", "ubuntu-latest", "L1")}, [["b", "L1", "ubuntu-latest", 300.0, True]]), (None, None)):
            with unittest.mock.patch.object(evidence_report, "gh", return_value=[{"jobs": jobs}]), unittest.mock.patch.object(
                evidence_report, "partial_cells", return_value=partial
            ):
                self.assertEqual(expected, evidence_report.job_times(7))


# ---------------------------------------------------------------------------
# Frozen contracts for `just test-evidence` (fixes/2026-09-11-cicd-cleanup)
#
# The worker-limit, explicit-override, and non-focusing-L2 contracts this fix
# must PRESERVE are already covered above by CiLocalTests, ThreadPolicyTests,
# and L1ThreadForwardingTests. Nothing is duplicated here; what follows is only
# the pre-trigger plan surface, which does not exist yet.
# ---------------------------------------------------------------------------


@requires_tools("just", "jq", enforced_by=CI_TOOLING)
class PlanSurfaceTests(unittest.TestCase):
    """AC17: the reviewable plan shown before a push or other trigger."""

    @staticmethod
    def environment_records() -> list[dict]:
        return [
            {
                "name": name,
                "runner": "windows-latest" if name == "wsl2-ubuntu" else name,
                "native_key": "ubuntu-latest" if name == "wsl2-ubuntu" else name,
                "capabilities": {
                    "tmux": name in ("ubuntu-latest", "macos-latest"),
                    "headless_browser": name == "ubuntu-latest",
                    "node_pnpm": name == "ubuntu-latest",
                    "archive_only": name == "wsl2-ubuntu",
                },
            }
            for name in schema.ENVIRONMENTS
        ]

    def documentation_plan(self) -> dict:
        """A documentation-only change's plan: an inventory and no cell at all.

        Spec section 7's local half. The recipe must name the documents and
        state that no package test is required, as an affirmative scheduling
        decision rather than a warning.
        """
        return plan_fixtures.finalize_plan({
            "schema_version": schema.RESOLVED_PLAN_SCHEMA_VERSION,
            "base": "a" * 40,
            "head": "b" * 40,
            "change_class": "documentation",
            "change_inventory": change_inventory(
                documentation=["docs/topics/ci-cd.md", "alpha/README.md"]
            ),
            "full_scope": False,
            "full_scope_gates": [],
            "areas": [],
            "packages": [],
            "source_packages": [],
            "reverse_dependencies": [],
            "environments": self.environment_records(),
            "cells": [],
            "accepted_evidence": [],
            "policy_gaps": [],
            # No cell means no consumer, and an unconsumed build record is
            # removed rather than left in the plan.
            "builds": [],
            "prohibited_cells": [],
            "job_estimate": 0,
            "preflight_os": [],
            "preflight_reason": "no gating package; preflight establishes nothing",
            "flags": {},
        })

    def resolved_plan(self, prohibited_is_covered: bool) -> dict:
        cells = [
            {
                "package": "alpha",
                "area": "pkg",
                "environment": "macos-latest",
                "gate": "L1",
                "execution": "reuse",
                "origin": "local",
                "state": "reused",
                "reusable": True,
                "target_kinds": ["lib", "test"],
                "compile_coverage_from": "L1",
                "selection_reason": "satisfied by this host's receipt",
                "evidence": {"ref": "refs/notes/ci-local/macos-latest"},
            },
            {
                "package": "alpha",
                "area": "pkg",
                "environment": "ubuntu-latest",
                "gate": "L1",
                "execution": "execute",
                "origin": "ci",
                "state": "pending",
                "reusable": True,
                "target_kinds": ["lib", "test"],
                "compile_coverage_from": "L1",
                "selection_reason": "no evidence for this environment",
            },
            {
                "package": "alpha",
                "area": "pkg",
                "environment": "windows-latest",
                "gate": "L2",
                "execution": "omit",
                "origin": "none",
                "state": "accepted-gap",
                "reusable": True,
                "target_kinds": ["test"],
                "compile_coverage_from": None,
                "selection_reason": "no L2 backend is provisionable on Windows",
                "gap": {
                    "owner": "@yankeeinlondon",
                    "reason": "no L2 terminal backend is provisionable on Windows",
                    "expiry": "2027-01-31",
                },
            },
            {
                "package": "alpha",
                "area": "pkg",
                "environment": "wsl2-ubuntu",
                "gate": "L1",
                "execution": "reuse" if prohibited_is_covered else "omit",
                "origin": "prior-local" if prohibited_is_covered else "none",
                "state": "reused" if prohibited_is_covered else "prohibited",
                "reusable": True,
                "target_kinds": ["lib", "test"],
                "compile_coverage_from": "L1",
                "selection_reason": (
                    "satisfied by a prior cross-check receipt"
                    if prohibited_is_covered
                    else "a persisted constraint forbids running WSL for this branch"
                ),
                **(
                    {"evidence": {"ref": "refs/notes/ci-local/wsl2-ubuntu"}}
                    if prohibited_is_covered
                    else {
                        "prohibition": {
                            "owner": "ken",
                            "reason": "do not rerun WSL for this branch",
                            "expiry": "2099-01-01",
                        }
                    }
                ),
            },
        ]
        return plan_fixtures.finalize_plan({
            "schema_version": schema.RESOLVED_PLAN_SCHEMA_VERSION,
            "base": "a" * 40,
            "head": "b" * 40,
            "change_class": "package",
            "change_inventory": change_inventory(["alpha/src/lib.rs"]),
            "full_scope": False,
            "full_scope_gates": [],
            "areas": [
                {"area": "pkg", "selection_reason": "source change", "packages": ["alpha"]}
            ],
            "packages": [
                {
                    "package": "alpha",
                    "area": "pkg",
                    "selection_reason": "source change",
                    "gates": ["L1", "L2"],
                    "targets": ["lib", "test"],
                    "tiers": ["L1", "L2"],
                    "test_args": "",
                    "check_args": "-p alpha",
                    "l2_backends": ["tmux"],
                    "runner_tools": [],
                    "archive_includes": [],
                    "sidecars": [],
                    "companion_suites": [],
                    "l1_include_slow": False,
                    "native": {},
                }
            ],
            "source_packages": ["alpha"],
            "reverse_dependencies": [],
            "environments": self.environment_records(),
            "cells": cells,
            "accepted_evidence": [],
            "policy_gaps": [],
            "builds": [],
            "prohibited_cells": [] if prohibited_is_covered else ["alpha/wsl2-ubuntu/L1"],
            "job_estimate": len(cells),
            "preflight_os": ["ubuntu-latest"],
            "preflight_reason": "package-local change",
            "flags": {},
        })

    def run_plan_with_output(self) -> tuple[str, dict]:
        """The rendered plan and the canonical JSON `--plan-out` wrote."""
        captured: dict = {}
        result = self.run_plan(capture=captured, verbose=True)
        self.assertEqual(0, result.returncode, result.stdout + result.stderr)
        return result.stdout, captured["plan"]

    #: The stand-in planner. It prints the fixture plan, except that every cell
    #: in an environment the store handed through `--constraints` forbids is
    #: resolved to `prohibited` carrying that record — the one planner behavior
    #: the plan surface depends on, so the recipe's store resolution is proven
    #: by the reason a refusal names.
    STUB_PLANNER = (
        "from pathlib import Path\n"
        "sys.path.insert(0, str(Path(__file__).resolve().parent))\n"
        "import constraints\n"
        "assert command == 'select', sys.argv\n"
        "plan = json.loads(Path('plan.json').read_text())\n"
        "store = args[args.index('--constraints') + 1] if '--constraints' in args else ''\n"
        "active, _expired, malformed = constraints.load(store)\n"
        "for entry in active + malformed:\n"
        "    for cell in plan['cells']:\n"
        "        if cell['environment'] != entry.environment:\n"
        "            continue\n"
        "        cell.pop('evidence', None)\n"
        "        record = {key: str(entry.document.get(key, '')) for key in ('owner', 'reason', 'expiry')}\n"
        "        cell.update(execution='omit', origin='none', state='prohibited', prohibition=record,\n"
        "                    selection_reason='a persisted constraint forbids this environment')\n"
        "        key = f\"{cell['package']}/{cell['environment']}/{cell['gate']}\"\n"
        "        if key not in plan['prohibited_cells']:\n"
        "            plan['prohibited_cells'].append(key)\n"
        "print(json.dumps(plan))\n"
    )

    def run_plan(
        self,
        prohibited_is_covered: bool = True,
        capture: dict | None = None,
        origin: str = "",
        records: Mapping[str, dict] | None = None,
        document: dict | None = None,
        verbose: bool = False,
        selectors: tuple[str, ...] = (),
    ) -> subprocess.CompletedProcess:
        """Run `just test-evidence --all` (or `selectors`) in a temp root with a relocated home.

        `records` maps a store-relative path to a record written under the
        relocated home's default store; `origin` becomes the root's `origin`
        remote so the recipe derives the store directory from it. `document`
        replaces the default package-change plan.
        """
        document = document or self.resolved_plan(prohibited_is_covered)
        self.assertEqual(
            [],
            schema.validate_resolved_plan(document),
            "the fixture's own plan must be valid, or a failure here would be "
            "the fixture's fault rather than the recipe's",
        )
        with tempfile.TemporaryDirectory(prefix="ci-local-plan-") as temporary:
            root = Path(temporary)
            bin_dir = root / "bin"
            scripts = root / "scripts" / "ci"
            bin_dir.mkdir()
            scripts.mkdir(parents=True)
            shutil.copyfile(RECIPE, root / "ci-local.just")
            (root / "policy.just").write_text(thread_policy_recipe(), encoding="utf-8")
            (root / "justfile").write_text(
                'red := ""\ngreen := ""\nreset := ""\nimport "ci-local.just"\n',
                encoding="utf-8",
            )
            (root / "plan.json").write_text(schema.canonical(document), encoding="utf-8")
            shutil.copyfile(CONSTRAINTS, scripts / "constraints.py")
            shutil.copyfile(ROOT / "scripts" / "ci" / "evidence_report.py", scripts / "evidence_report.py")
            home = root / "home"
            for relative, record in (records or {}).items():
                path = home / ".rusty-biscuit" / "ci-constraints" / relative
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(json.dumps(record), encoding="utf-8")
            if origin:
                for command in (["git", "init", "-q"], ["git", "remote", "add", "origin", origin]):
                    subprocess.run(command, cwd=root, check=True, capture_output=True, timeout=30)
            for name in ("cargo", "sniff", "gh"):
                path = bin_dir / name
                path.write_text(
                    "#!/usr/bin/env python3\n"
                    f"raise SystemExit('--plan must run nothing, but called {name}')\n",
                    encoding="utf-8",
                )
                path.chmod(0o755)
            if selectors:
                # Names are resolved against `cargo metadata`, which builds nothing.
                fixture_git(root, "init", "-q")
                names = [package["package"] for package in document["packages"]]
                metadata = {"workspace_members": names,
                            "packages": [{"id": name, "name": name, "manifest_path": f"{root.resolve().as_posix()}/{name}/Cargo.toml"}
                                         for name in names]}
                (bin_dir / "cargo").write_text(
                    "#!/usr/bin/env python3\nimport sys\n"
                    "assert sys.argv[1] == 'metadata', sys.argv\n"
                    f"print({json.dumps(metadata)!r})\n", encoding="utf-8")
            environment = clean_policy_environment()
            relocate_home(environment, home)
            install_planner(root, environment, self.STUB_PLANNER)
            environment["PATH"] = str(bin_dir) + os.pathsep + environment.get("PATH", "")
            environment.pop("BISCUIT_CI_PLAN_OUT", None)
            environment.pop("BISCUIT_CI_PLAN_IN", None)
            command = [JUST, "--justfile", str(root / "justfile"), "test-evidence", *(selectors or ("--all",))]
            if verbose:
                command.append("--verbose")
            if capture is not None:
                # Forward slashes: the recipe re-reads its arguments through
                # bash, which would eat a Windows path's backslashes.
                command += ["--plan-out", (root / "written-plan.json").as_posix()]
            result = subprocess.run(
                command,
                cwd=root,
                env=environment,
                capture_output=True,
                text=True,
                timeout=30,
            )
            if capture is not None:
                capture["plan"] = json.loads(
                    (root / "written-plan.json").read_text(encoding="utf-8")
                )
            return result

    def test_plan_is_an_accepted_flag(self) -> None:
        result = self.run_plan()
        self.assertEqual(0, result.returncode, result.stdout + result.stderr)

    def two_package_plan(self) -> dict:
        """`alpha` with every gate's disposition, and `beta` with lint alone."""
        document = self.guard_plan("absent")
        beta = {**document["cells"][-1], "package": "beta"}
        document["cells"].append(beta)
        document["packages"].append({**document["packages"][0], "package": "beta", "gates": ["lint"]})
        document["areas"][0]["packages"].append("beta")
        document["source_packages"].append("beta")
        document["job_estimate"] = len(document["cells"])
        return plan_fixtures.finalize_plan(document)

    def test_plan_is_a_table_of_packages_by_gate(self) -> None:
        # A gate no package needs has no column, and one a package does not
        # need is a dash; the deferred environments are named, not implied.
        result = self.run_plan(document=self.two_package_plan())
        self.assertEqual(0, result.returncode, result.stdout + result.stderr)
        report = result.stdout[result.stdout.index("  macOS") :]
        self.assertEqual(["macOS", "Linux", "Windows", "WSL2"], report.splitlines()[0].split())
        rows = [line.rstrip() for line in report.splitlines()[1:7]]
        self.assertEqual(
            ["alpha", "Lint – ○ – –", "Unit tests (L1) ✓ ○ – ✓", "Terminal tests (L2) – – △ –", "beta", "Lint – ○ – –"],
            [" ".join(row.split()) for row in rows],
        )
        self.assertIn("✓ passed   ○ not tested yet   △ known gap, never tested   – not needed on this system", report)
        self.assertIn("- Compile and Browser tests are not present for any of the packages in the blast radius", report)
        self.assertRegex(report, r"(?m)^alpha +✓ +\? +✓ +✓$")
        self.assertIn("`?` means some of it has not been timed yet", report)
        self.assertNotIn("\033", report, "color belongs to a terminal")
        self.assertNotIn("alpha/src/lib.rs", report, "the changed files belong to --verbose")

    def test_named_packages_are_the_only_rows(self) -> None:
        result = self.run_plan(document=self.two_package_plan(), selectors=("beta",))
        self.assertEqual(0, result.returncode, result.stdout + result.stderr)
        self.assertRegex(result.stdout, r"(?m)^beta$")
        self.assertNotRegex(result.stdout, r"(?m)^alpha")
        self.assertIn("Results saved before the last merge are not looked up here", result.stdout)

    def test_plan_marks_a_blocked_cell_in_the_table(self) -> None:
        result = self.run_plan(prohibited_is_covered=False)
        self.assertRegex(result.stdout, r"Unit tests \(L1\) .*⊘")
        self.assertIn("⊘ blocked on this machine", result.stdout)

    def test_verbose_plan_shows_every_cell_disposition(self) -> None:
        result = self.run_plan(verbose=True)
        self.assertEqual(0, result.returncode, result.stdout + result.stderr)
        for marker in ("macos-latest", "ubuntu-latest", "windows-latest", "wsl2-ubuntu"):
            self.assertIn(marker, result.stdout, f"the plan omits {marker}")
        for marker in ("reuse", "execute", "accepted-gap"):
            self.assertIn(marker, result.stdout, f"the plan never says {marker!r}")

    def test_plan_exits_nonzero_when_a_prohibited_cell_is_unsatisfied(self) -> None:
        result = self.run_plan(prohibited_is_covered=False)
        self.assertNotEqual(
            0,
            result.returncode,
            "a prohibited environment with no qualifying evidence must stop the "
            "trigger, not be silently dropped",
        )
        self.assertIn("wsl2-ubuntu", result.stdout + result.stderr)

    def test_plan_exits_zero_when_the_prohibited_cell_is_covered_by_evidence(self) -> None:
        result = self.run_plan(prohibited_is_covered=True)
        self.assertEqual(0, result.returncode, result.stdout + result.stderr)

    def test_plan_runs_no_gate_and_builds_nothing(self) -> None:
        # `cargo` and `sniff` are stubbed to fail loudly in `run_plan`, so a
        # zero exit is itself the proof that neither was reached.
        result = self.run_plan()
        self.assertEqual(0, result.returncode, result.stdout + result.stderr)
        self.assertNotIn("must run nothing", result.stdout + result.stderr)

    def test_plan_extends_the_preview_rather_than_replacing_it(self) -> None:
        self.assertIn("--dry-run", RECIPE.read_text(encoding="utf-8"))

    def test_plan_names_the_constraint_that_blocks_the_trigger(self) -> None:
        result = self.run_plan(prohibited_is_covered=False)
        combined = result.stdout + result.stderr
        self.assertIn("do not rerun WSL for this branch", combined)
        self.assertIn("ken", combined)
        self.assertIn("2099-01-01", combined)

    def test_plan_finds_a_record_in_the_default_store_without_the_variable(self) -> None:
        # Review-5: a record written in one session must bind a fresh one that
        # never set BISCUIT_CI_CONSTRAINTS_DIR. The store directory is derived
        # from `origin`, so a record under another repository's directory is
        # not this repository's constraint.
        def record(reason: str, repository: str) -> dict:
            return {
                "environment": "wsl2-ubuntu",
                "reason": reason,
                "owner": "ken",
                "expiry": "2099-01-01",
                "repository": repository,
            }

        records = {
            "github.com/acme/widgets/wsl.json": record(
                "recorded in an earlier session", "github.com/acme/widgets"
            ),
            "github.com/other/repo/wsl.json": record("another repository's", "github.com/other/repo"),
        }
        result = self.run_plan(origin="git@github.com:acme/widgets.git", records=records)
        combined = result.stdout + result.stderr
        self.assertNotEqual(0, result.returncode, combined)
        self.assertIn("recorded in an earlier session", combined)
        self.assertNotIn("another repository's", combined)
        self.assertIn("Constraint store:", result.stdout)
        self.assertIn(str(Path("github.com", "acme", "widgets")), result.stdout)

        result = self.run_plan(origin="git@github.com:acme/other.git", records=records)
        self.assertEqual(0, result.returncode, result.stdout + result.stderr)

    def test_plan_renders_the_change_inventory_it_was_given(self) -> None:
        # Spec section 7: the local surface reads the plan's own inventory
        # field, so it cannot describe a different change than `ci-reporting`.
        rendered, document = self.run_plan_with_output()
        self.assertIn("Change inventory: 1 changed path(s)", rendered)
        self.assertIn("source (1) — alpha/src/lib.rs", rendered)
        self.assertEqual(
            ["alpha/src/lib.rs"],
            document["change_inventory"]["paths"]["source"],
            "the rendered inventory must be the written plan's, not a second one",
        )

    def guard_plan(self, attachment: str) -> dict:
        """The package plan plus one ubuntu-latest lint cell for `alpha`.

        `attachment` is `executing`, `prohibited`, or `absent` (the cell omits
        `companions`, as every cell no companion attaches to does).
        """
        document = self.resolved_plan(True)
        lint = {
            "package": "alpha",
            "area": "pkg",
            "environment": "ubuntu-latest",
            "gate": "lint",
            "execution": "execute",
            "origin": "ci",
            "state": "pending",
            "reusable": False,
            "target_kinds": ["lib", "test"],
            "compile_coverage_from": None,
            "selection_reason": "source change",
        }
        if attachment != "absent":
            lint["companions"] = companion_suites.companion_records(
                SUITE_REGISTRY, [ARCHIVE_GUARD_SUITE], "ubuntu-latest", "lint"
            )
        if attachment == "prohibited":
            lint.update(
                execution="omit",
                origin="none",
                state="prohibited",
                prohibition={"owner": "ken", "reason": "fixture", "expiry": "2099-01-01"},
            )
            document["prohibited_cells"] = ["alpha/ubuntu-latest/lint"]
        document["cells"].append(lint)
        document["packages"][0]["gates"].append("lint")
        document["job_estimate"] = len(document["cells"])
        return plan_fixtures.finalize_plan(document)

    def test_the_fallback_states_the_guard_intent_of_the_dispatch_cells(self) -> None:
        # The same three sentences `ci-plan`'s `guard_intent` renders, from the
        # same cells: the jq fallback runs because no `ci-plan` binary is built
        # in the fixture root.
        cases = (
            ("executing", "Archive-path guard — full-tree scan of the eligible corpus planned."),
            ("prohibited", "Archive-path guard — full-tree scan prohibited."),
            ("absent", "Archive-path guard — no guard execution planned."),
        )
        for attachment, sentence in cases:
            with self.subTest(attachment):
                result = self.run_plan(document=self.guard_plan(attachment), verbose=True)
                lines = [line for line in result.stdout.splitlines() if "Archive-path guard" in line]
                self.assertEqual([sentence], lines, result.stdout + result.stderr)
                self.assertEqual(attachment == "prohibited", result.returncode != 0, result.stderr)

    def test_a_documentation_only_plan_names_its_documents_and_requires_no_test(
        self,
    ) -> None:
        result = self.run_plan(document=self.documentation_plan(), verbose=True)
        self.assertEqual(0, result.returncode, result.stdout + result.stderr)
        self.assertIn("Change inventory: 2 changed path(s)", result.stdout)
        for named in ("alpha/README.md", "docs/topics/ci-cd.md"):
            self.assertIn(named, result.stdout, f"the plan never names {named}")
        self.assertIn(
            "No package needs testing: nothing in this change reaches one.",
            result.stdout,
        )

    def test_a_narrowed_plan_names_what_it_leaves_out_and_why(self) -> None:
        document = self.resolved_plan(True)
        package = document["packages"][0]["package"]
        held = {(cell["package"], cell["gate"]) for cell in document["cells"]}
        self.assertNotIn((package, "browser"), held, "the tier the plan leaves out")
        document["reductions"] = [
            {"package": package, "environment": environment, "gate": "browser", "state": "omitted",
             "reasons": ["no changed test code reaches the browser tier"]}
            for environment in ("macos-latest", "ubuntu-latest")
        ]
        result = self.run_plan(document=document)
        self.assertIn(
            "Work narrowed for this change\n"
            f"  {package}\n"
            "    browser omitted on macos-latest, ubuntu-latest: no changed test code reaches the browser tier\n",
            result.stdout,
            result.stderr,
        )
        self.assertNotIn("Work narrowed", self.run_plan().stdout)

    def test_a_partly_credited_lint_names_the_checks_still_to_run(self) -> None:
        document = self.resolved_plan(True)
        document["event"] = "pull_request"
        package = document["packages"][0]
        package["gates"].append("lint")
        evidence = {"package": package["package"], "environment": "ubuntu-latest", "gate": "lint", "outcome": "pass",
                    "origin": "local", "completion": "complete"}
        reused = {"execution": "reuse", "origin": "local", "state": "reused"}
        partial = {"companions_only": True, "companions": [
            {"name": "archive-paths", "environment": "ubuntu-latest", "recipe": "just guard",
             "counts": None, "counts_reason": "fixture"}]}
        name = package["package"]
        for case, members, line in (
            ("checks left", {**partial, "clippy_evidence": evidence},
             f"  {name}/ubuntu-latest: Clippy already passed (local); still to run: archive-paths\n"),
            ("whole", {**reused, "evidence": evidence}, None),
            ("executing", {}, None),
        ):
            with self.subTest(case):
                plan = json.loads(json.dumps(document))
                plan["cells"].append({
                    "package": name, "area": package["area"], "environment": "ubuntu-latest", "gate": "lint",
                    "execution": "execute", "origin": "ci", "state": "pending", "reusable": True, "target_kinds": [],
                    "compile_coverage_from": "", "selection_reason": "fixture", **members,
                })
                plan["job_estimate"] = sum(cell["execution"] == "execute" for cell in plan["cells"])
                result = self.run_plan(document=plan_fixtures.finalize_plan(plan))
                self.assertEqual(0, result.returncode, result.stdout + result.stderr)
                heading = "Lint partly satisfied by a recorded run\n"
                if line is None:
                    self.assertNotIn(heading, result.stdout)
                else:
                    self.assertIn(heading + line, result.stdout)

    def test_a_documentation_only_plan_is_an_affirmative_decision(self) -> None:
        # Never a warning, failure, accepted gap, or fabricated passing result.
        result = self.run_plan(document=self.documentation_plan())
        combined = result.stdout + result.stderr
        for forbidden in ("WARN", "warning", "accepted-gap", "prohibited", "✗", "⛔"):
            self.assertNotIn(forbidden, combined, f"{forbidden!r} in:\n{combined}")

    def test_a_full_scope_plan_reports_that_no_diff_was_consulted(self) -> None:
        document = self.documentation_plan()
        document["change_inventory"] = {
            "diff_available": False,
            "reason": "explicit full-scope request selects every package; no diff was consulted",
        }
        result = self.run_plan(document=document, verbose=True)
        self.assertEqual(0, result.returncode, result.stdout + result.stderr)
        self.assertIn("Change inventory: no diff was consulted", result.stdout)

    def test_plan_writes_the_same_cells_it_rendered(self) -> None:
        # The rendered table is a projection; the canonical JSON is the machine
        # interface. AC17 needs them to describe one plan, not two.
        rendered, document = self.run_plan_with_output()
        self.assertEqual([], schema.validate_resolved_plan(document))
        for cell in document["cells"]:
            key = f"{cell['package']}/{cell['environment']}/{cell['gate']}"
            self.assertIn(key, rendered, f"the rendered plan omits {key}")


@requires_tools("just", "jq", enforced_by=CI_TOOLING)
class PlanPreviewEvidenceTests(unittest.TestCase):
    """`just test-evidence` over a diff: which verifier previews reuse.

    The verifier follows the evidence authority. The planner and the Python
    verifier are stubs that log their calls; `evidence_client.py` is the real
    launcher in front of a fake binary, so the authority reading and the
    `verify` projection are the shipped ones.
    """

    @classmethod
    def setUpClass(cls) -> None:
        require_tools("just", "jq", "git", enforced_by=CI_TOOLING)

    #: `context` records the request it was given; a bound `apply` refuses a
    #: decision whose head is not that context's or whose plan digest is not
    #: the selection's bytes (the binding the real planner's
    #: `apply_binds_a_verification_to_its_selection_and_context` and
    #: `apply_refuses_a_passing_decision_for_another_head` prove), and
    #: otherwise marks the decision's accepted cells reused.
    PLANNER = (
        "import hashlib, os\n"
        "from pathlib import Path\n"
        "with open(os.environ['TEST_CALL_LOG'], 'a', encoding='utf-8') as log:\n"
        "    log.write(json.dumps(['planner', command, *args]) + '\\n')\n"
        "assert command in ('select', 'context', 'apply', 'project'), sys.argv\n"
        "value = lambda name: args[args.index(name) + 1]\n"
        "if command == 'context':\n"
        "    Path(value('--context-out')).write_text(json.dumps({'head': value('--head'), 'event': value('--event')}), encoding='utf-8')\n"
        "    print(json.dumps({'publishable': False}))\n"
        "    raise SystemExit(0)\n"
        "source = {'apply': '--selection', 'project': '--plan'}.get(command)\n"
        "source = value(source) if source else os.environ['TEST_PLAN']\n"
        "text = Path(source).read_text(encoding='utf-8')\n"
        "if '--verification' in args:\n"
        "    context = json.loads(Path(value('--context')).read_text(encoding='utf-8'))\n"
        "    decision = json.loads(Path(value('--verification')).read_text(encoding='utf-8'))\n"
        "    if decision['head'] != context['head']:\n"
        "        sys.stderr.write(f\"evidence-binding: the verification is of head {decision['head']}, not the context's {context['head']}\\n\")\n"
        "        raise SystemExit(1)\n"
        "    if decision['plan_sha256'] != hashlib.sha256(Path(source).read_bytes()).hexdigest():\n"
        "        sys.stderr.write(f\"evidence-binding: the verification is of plan {decision['plan_sha256']}\\n\")\n"
        "        raise SystemExit(1)\n"
        "    plan = json.loads(text)\n"
        "    keys = ('package', 'environment', 'gate')\n"
        "    for cell in plan['cells']:\n"
        "        if any(all(cell[key] == accepted[key] for key in keys) for accepted in decision['accepted']):\n"
        "            cell.update(execution='reuse', origin='local', state='reused')\n"
        "    text = json.dumps(plan, sort_keys=True, separators=(',', ':'))\n"
        "if '--plan-out' in args:\n"
        "    Path(value('--plan-out')).write_text(text, encoding='utf-8')\n"
        "print(text)\n"
    )
    VERIFIER = (
        "import json, os, sys\n"
        "from pathlib import Path\n"
        "args = sys.argv[1:]\n"
        "with open(os.environ['TEST_CALL_LOG'], 'a', encoding='utf-8') as log:\n"
        "    log.write(json.dumps(['local_evidence', *args]) + '\\n')\n"
        "Path(args[args.index('--rejections') + 1]).write_text('[]', encoding='utf-8')\n"
        "print('[]')\n"
    )
    CLIENT = (
        "import json, os, sys\n"
        "with open(os.environ['TEST_CALL_LOG'], 'a', encoding='utf-8') as log:\n"
        "    log.write(json.dumps(['evidence-client', *sys.argv[1:]]) + '\\n')\n"
        "if sys.argv[1:3] == ['operator', 'cutover']:\n"
        "    word = os.environ['TEST_AUTHORITY']\n"
        "    print(json.dumps({'authority': word, 'kind': 'cutover_reading', 'reason': 'fixture', 'schema_version': 1, 'repository_id': 1131837348,\n"
        "                      'source': 'canonical_main', 'commit': 'a'*40}))\n"
        "elif sys.argv[1:2] == ['activation']:\n"
        "    print(os.environ['TEST_ACTIVATION'])\n"
        "elif sys.argv[1:3] == ['plan', 'fetch']:\n"
        "    if not os.path.exists(os.environ['TEST_LIST']):\n"
        "        raise SystemExit(int(os.environ['TEST_LIST_EXIT']))\n"
        "    import shutil\n"
        "    shutil.copyfile(os.environ['TEST_LIST'], sys.argv[sys.argv.index('--out') + 1])\n"
        "elif sys.argv[1:2] == ['verify']:\n"
        "    if os.environ.get('TEST_VERIFY_EXIT'):\n"
        "        sys.stderr.write('storage unavailable\\n')\n"
        "        raise SystemExit(int(os.environ['TEST_VERIFY_EXIT']))\n"
        "    import hashlib\n"
        "    from pathlib import Path\n"
        "    args = sys.argv[2:]\n"
        "    head = args[args.index('--head') + 1]\n"
        "    digest = hashlib.sha256(Path(args[args.index('--plan') + 1]).read_bytes()).hexdigest()\n"
        "    transplant = os.environ.get('TEST_TRANSPLANT', '')\n"
        "    print(json.dumps({'kind': 'decision', 'schema_version': 1, 'scope': 'branches/' + 'd' * 64 if '--branch' in args else 'main',\n"
        "                      'repository': {'full_name': 'yankeeinlondon/rusty-biscuit', 'id': 1131837348, 'segment': 'rb'},\n"
        "                      'head': '1' * 40 if transplant == 'head' else head,\n"
        "                      'plan_sha256': '9c' * 32 if transplant == 'selection' else digest,\n"
        "                      'accepted': [{'package': 'alpha', 'environment': 'ubuntu-latest', 'gate': 'L1'}],\n"
        "                      'rejections': [], 'blocked': []}))\n"
    )

    #: What the fake client's `activation` answers: the decisions the real
    #: one makes on `r2`, keyed by state.
    DECISIONS = {
        "legacy": {"state": "legacy", "reason": "pin-not-capable", "detail": "fixture", "authority": "r2",
                   "plan_generation": schema.RESOLVED_PLAN_SCHEMA_VERSION, "proof_writes": "legacy",
                   "envelope_version": 1, "credit": True, "writes": True},
        "active": {"state": "active", "reason": "enabled", "detail": "fixture", "authority": "r2",
                   "plan_generation": schema.REPORTING_PLAN_SCHEMA_VERSION, "proof_writes": "attempt-proof",
                   "envelope_version": 2, "credit": True, "writes": True},
        "refused": {"state": "refused", "reason": "runtime-not-capable", "detail": "fixture", "authority": "r2",
                    "plan_generation": schema.RESOLVED_PLAN_SCHEMA_VERSION, "proof_writes": "legacy",
                    "envelope_version": 1, "credit": False, "writes": False},
    }

    def preview(self, authority: str | None, verify_exit: str = "",
                activation: str = "legacy", transplant: str = "",
                arguments: tuple[str, ...] = (), listed: str | None = None,
                edited: bool = False) -> tuple[subprocess.CompletedProcess, list]:
        """`just test-evidence` with `authority` (`None`: no storage configured).

        `activation` names one of [`DECISIONS`], or is the client's raw answer.
        `listed` previews branch `feature` against the default base, with its
        commit's list `stored`, or the client's exit code without one;
        `edited` leaves the checkout dirty.
        `transplant` (`head` or `selection`) makes the client's decision claim
        another head or another selection's digest. The plan the recipe ends
        with is returned as `result.plan`.
        """
        with tempfile.TemporaryDirectory(prefix="ci-local-preview-") as temporary:
            root = Path(temporary).resolve()
            scripts = root / "scripts" / "ci"
            scripts.mkdir(parents=True)
            shutil.copyfile(RECIPE, root / "ci-local.just")
            (root / "policy.just").write_text(thread_policy_recipe(), encoding="utf-8")
            (root / "justfile").write_text(
                'red := ""\ngreen := ""\nreset := ""\nimport "ci-local.just"\n', encoding="utf-8"
            )
            for module in ("constraints.py", "diff_scope.py", "evidence_client.py", "schema.py", "evidence_report.py"):
                shutil.copyfile(ROOT / "scripts" / "ci" / module, scripts / module)
            (scripts / "local_evidence.py").write_text(self.VERIFIER, encoding="utf-8")
            # Installed before the commits, so the stub is no changed file.
            planner_environment: dict[str, str] = {}
            install_planner(root, planner_environment, self.PLANNER)
            plan = root / "fixture-plan.json"
            plan.write_text(schema.canonical(PlanSurfaceTests().resolved_plan(True)), encoding="utf-8")
            client = root / "evidence-client"
            client.write_text(f"#!{sys.executable}\n{self.CLIENT}", encoding="utf-8")
            client.chmod(0o755)
            (root / "lib.rs").write_text("pub fn a() {}\n", encoding="utf-8")
            fixture_git(root, "init", "-q", "-b", "main")
            fixture_git(root, "add", "-A")
            fixture_git(root, "commit", "-q", "-m", "base")
            base = fixture_git(root, "rev-parse", "HEAD")
            (root / "lib.rs").write_text("pub fn a() { let _ = 1; }\n", encoding="utf-8")
            fixture_git(root, "commit", "-q", "-am", "head")
            # The harness's own files (the call log) are not changes.
            (root / ".git" / "info" / "exclude").write_text("*\n", encoding="utf-8")

            stored = root / "stored-list.json"
            if listed is not None:
                fixture_git(root, "update-ref", "refs/remotes/origin/main", base)
                fixture_git(root, "checkout", "-q", "-b", "feature")
                if listed == "stored":
                    stored.write_text(schema.canonical({**PlanSurfaceTests().resolved_plan(True), "base": base}), encoding="utf-8")
            if edited:
                (root / "lib.rs").write_text("pub fn a() { let _ = 2; }\n", encoding="utf-8")

            log = root / "calls.jsonl"
            log.touch()
            environment = clean_policy_environment()
            relocate_home(environment, root / "home")
            for key in ("BISCUIT_CI_SCOPE_OUT", "BISCUIT_CI_PLAN_OUT", "BISCUIT_CI_PLAN_IN",
                        "BISCUIT_CI_PLAN_BIN", "GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"):
                environment.pop(key, None)
            environment.update(planner_environment)
            environment.update({
                "CI_LOCAL_BASE": base if listed is None else "",
                "TEST_LIST": str(stored),
                "TEST_LIST_EXIT": listed or "7",
                "TEST_CALL_LOG": str(log),
                "TEST_PLAN": str(plan),
                "TEST_AUTHORITY": authority or "notes",
                "TEST_VERIFY_EXIT": verify_exit,
                "TEST_TRANSPLANT": transplant,
                "TEST_ACTIVATION": json.dumps(self.DECISIONS[activation]) if activation in self.DECISIONS else activation,
                "BISCUIT_EVIDENCE_CLIENT": str(client),
            })
            if authority is not None:
                environment["EVIDENCE_R2_READ_BUCKET"] = "fixture"
            written = root / "written-plan.json"
            result = subprocess.run(
                [JUST, "--justfile", str(root / "justfile"), "test-evidence", *arguments, "--plan-out", str(written)],
                cwd=root, env=environment, capture_output=True, text=True, timeout=60,
            )
            calls = [json.loads(line) for line in log.read_text(encoding="utf-8").splitlines()]
            result.plan = json.loads(written.read_text(encoding="utf-8")) if written.is_file() else None
            result.head = fixture_git(root, "rev-parse", "HEAD")
            return result, calls

    @staticmethod
    def overlaid(calls: list) -> bool:
        return any(call[:2] == ["planner", "apply"] for call in calls)

    def test_without_storage_the_python_verifier_previews_reuse(self) -> None:
        result, calls = self.preview(None)
        self.assertEqual(0, result.returncode, result.stdout + result.stderr)
        self.assertTrue([c for c in calls if c[:3] == ["local_evidence", "verify", "--cells"]], calls)
        self.assertEqual(1, len([c for c in calls if c[:3] == ["evidence-client", "operator", "cutover"]]))
        self.assertTrue(self.overlaid(calls), calls)

    @staticmethod
    def planned_generations(calls: list) -> list:
        return ["--plan-generation" in call for call in calls if call[0] == "planner"]

    def test_r2_previews_reuse_through_the_client(self) -> None:
        result, calls = self.preview("r2")
        self.assertEqual(0, result.returncode, result.stdout + result.stderr)
        self.assertEqual([], [c for c in calls if c[0] == "local_evidence"])
        self.assertEqual(1, len([c for c in calls if c[:2] == ["evidence-client", "activation"]]), calls)
        (verify,) = [c for c in calls if c[:2] == ["evidence-client", "verify"]]
        self.assertIn("--head", verify)
        self.assertTrue(self.overlaid(calls), calls)
        self.assertEqual([False, False, False], self.planned_generations(calls),
                         "a legacy decision plans, keys, and overlays the default generation")

    def test_an_active_decision_previews_the_reporting_generation_with_reuse(self) -> None:
        result, calls = self.preview("r2", activation="active")
        self.assertEqual(0, result.returncode, result.stdout + result.stderr)
        self.assertTrue([c for c in calls if c[:2] == ["evidence-client", "verify"]], calls)
        self.assertEqual([True, True, True], self.planned_generations(calls),
                         "the plan, its context, and its overlay are the reporting generation")
        for call in (c for c in calls if c[0] == "planner"):
            self.assertEqual(str(schema.REPORTING_PLAN_SCHEMA_VERSION),
                             call[call.index("--plan-generation") + 1])

    def test_an_active_decision_naming_retired_generation_9_asks_for_no_generation(self) -> None:
        # The reporting generation before the scan-scope member was retired.
        retired = json.dumps({**self.DECISIONS["active"], "plan_generation": 9})
        result, calls = self.preview("r2", activation=retired)
        self.assertEqual(0, result.returncode, result.stdout + result.stderr)
        self.assertFalse(any(self.planned_generations(calls)), calls)

    def test_a_refused_or_unreadable_decision_previews_no_reuse_and_says_so(self) -> None:
        for activation, why in (("refused", "refused (runtime-not-capable)"),
                                ("", "could not be read"), ('{"state": "active"}', "credit is withheld")):
            with self.subTest(activation=activation):
                result, calls = self.preview("r2", activation=activation)
                self.assertEqual(0, result.returncode, result.stdout + result.stderr)
                self.assertIn("the preview reuses no evidence", result.stderr)
                self.assertIn(why, result.stderr)
                self.assertEqual([], [c for c in calls if c[0] == "local_evidence" or c[1:2] == ["verify"]])
                self.assertFalse(self.overlaid(calls), calls)
                self.assertEqual([False], self.planned_generations(calls))

    def test_a_checkout_with_no_changes_points_at_all(self) -> None:
        result, _ = self.preview(None, arguments=("--base", "HEAD"))
        self.assertEqual(0, result.returncode, result.stdout + result.stderr)
        self.assertIn("Nothing differs from HEAD", result.stdout)
        self.assertIn("just test-evidence --all", result.stdout)

    def test_paused_previews_no_reuse_and_says_so(self) -> None:
        result, calls = self.preview("paused")
        self.assertEqual(0, result.returncode, result.stdout + result.stderr)
        self.assertIn("evidence authority is paused; the preview reuses no evidence", result.stderr)
        self.assertEqual([], [c for c in calls if c[0] == "local_evidence" or c[1:2] == ["verify"]])
        self.assertFalse(self.overlaid(calls), calls)

    def test_a_failed_verifier_is_reported_not_swallowed(self) -> None:
        result, calls = self.preview("r2", verify_exit="7")
        self.assertEqual(0, result.returncode, "a preview without reuse is still a preview")
        self.assertIn("evidence verification failed (exit 7)", result.stderr)
        self.assertIn("storage unavailable", result.stderr)
        self.assertFalse(self.overlaid(calls), calls)

    @staticmethod
    def cell_state(plan: dict, environment: str) -> tuple[str, str]:
        (cell,) = [cell for cell in plan["cells"]
                   if (cell["package"], cell["environment"], cell["gate"]) == ("alpha", environment, "L1")]
        return cell["execution"], cell["state"]

    def test_r2_overlays_the_whole_decision_bound_to_its_own_context(self) -> None:
        result, calls = self.preview("r2")
        self.assertEqual(0, result.returncode, result.stdout + result.stderr)
        self.assertEqual(("reuse", "reused"), self.cell_state(result.plan, "ubuntu-latest"), "the bound cell is reused")
        self.assertRegex(result.stdout, r"Unit tests \(L1\) +✓ +✓", "the table shows the bound cell as reused")
        (context,) = [c for c in calls if c[:2] == ["planner", "context"]]
        self.assertEqual(result.head, context[context.index("--head") + 1], "the context is the receiver's own head")
        self.assertEqual("1131837348", context[context.index("--repository-id") + 1])
        self.assertEqual("refs/heads/main", context[context.index("--integration-ref") + 1])
        (select,) = [c for c in calls if c[:2] == ["planner", "select"]]
        self.assertEqual("pull_request", select[select.index("--event") + 1], "the plan's event is its context's")
        self.assertEqual("pull_request", context[context.index("--event") + 1])

    def test_r2_overlay_reselects_nothing_and_takes_no_bare_projection(self) -> None:
        _, calls = self.preview("r2")
        order = [c[1] if c[0] == "planner" else c[0] + " " + c[1] for c in calls
                 if c[0] == "planner" or c[1:2] == ["verify"]]
        self.assertEqual(["select", "context", "evidence-client verify", "apply"], order,
                         "one selection, before the evidence; the overlay is not a selection")
        (verify,) = [c for c in calls if c[:2] == ["evidence-client", "verify"]]
        (apply,) = [c for c in calls if c[:2] == ["planner", "apply"]]
        self.assertEqual(["--output", "json"], verify[-2:], "the whole decision, not the launcher's projection")
        self.assertEqual(verify[verify.index("--plan") + 1], apply[apply.index("--selection") + 1],
                         "the overlay reads the stored selection the decision was made for")
        self.assertEqual("main", apply[apply.index("--scope") + 1])
        for flag in ("--verification", "--context"):
            self.assertIn(flag, apply)
        for flag in ("--accepted-cells", "--evidence-rejections", "--accepted-environment"):
            self.assertNotIn(flag, apply)

    def test_r2_shows_the_list_stored_for_the_commit_and_plans_nothing(self) -> None:
        result, calls = self.preview("r2", listed="stored")
        self.assertEqual(0, result.returncode, result.stdout + result.stderr)
        self.assertIn(f"This is the stored list of tests of {result.head[:9]}", result.stdout)
        self.assertEqual(["project", "context", "apply"], [c[1] for c in calls if c[0] == "planner"], "the list is read, never planned")
        self.assertEqual(("reuse", "reused"), self.cell_state(result.plan, "ubuntu-latest"))
        (verify,) = [c for c in calls if c[:2] == ["evidence-client", "verify"]]
        self.assertEqual("refs/heads/feature", verify[verify.index("--branch") + 1], "this machine stored its results under the branch")
        (apply,) = [c for c in calls if c[:2] == ["planner", "apply"]]
        self.assertEqual("branches/" + "d" * 64, apply[apply.index("--scope") + 1])

    def test_r2_computes_a_list_only_where_none_can_be_read_and_says_why(self) -> None:
        for listed, edited, fetches, said in (("7", False, 1, "No list of tests is stored for"),
                                              ("stored", True, 0, "This checkout has uncommitted work"),
                                              ("3", False, 1, "could not be read or used")):
            with self.subTest(listed=listed, edited=edited):
                result, calls = self.preview("r2", listed=listed, edited=edited)
                self.assertEqual(0, result.returncode, result.stdout + result.stderr)
                self.assertIn(said, result.stdout + result.stderr)
                self.assertEqual(fetches, len([c for c in calls if c[:3] == ["evidence-client", "plan", "fetch"]]), calls)
                self.assertEqual(["select", "context", "apply"], [c[1] for c in calls if c[0] == "planner"])

    def test_a_transplanted_decision_keeps_the_pristine_plan_and_reuses_nothing(self) -> None:
        for transplant, refusal in (("head", "the verification is of head " + "1" * 40),
                                    ("selection", "the verification is of plan " + "9c" * 32)):
            with self.subTest(transplant=transplant):
                result, calls = self.preview("r2", transplant=transplant)
                self.assertEqual(0, result.returncode, "a preview without reuse is still a preview")
                self.assertIn("the planner refused the verification (exit 1); the preview reuses no evidence",
                              result.stderr)
                self.assertIn(refusal, result.stderr)
                self.assertEqual(("execute", "pending"), self.cell_state(result.plan, "ubuntu-latest"),
                                 "the refused decision's cell still executes")
                pristine = json.loads(schema.canonical(PlanSurfaceTests().resolved_plan(True)))
                self.assertEqual(pristine, result.plan, "the selection is the one planned, untouched")
                self.assertEqual(1, len([c for c in calls if c[:2] == ["planner", "select"]]), calls)


class PlanFedRunTests(unittest.TestCase):
    """The hook's path (ruling D2, audit W14): gates run FROM a resolved plan.

    A fed plan carries the evidence its caller verified, so the recipe must
    run only the cells the plan leaves executing for this host — plus a cell
    reused from a FAILURE, which is rerun — and must never run the planner's
    selection again. The planner is the REAL `ci-planner`, behind a wrapper
    that logs every invocation and refuses selection outright, so the count is
    of real invocations and the projection is the shipped one.
    """

    @classmethod
    def setUpClass(cls) -> None:
        cls.planner = real_planner(enforced_by=REAL_PLANNER_ENFORCED_BY)

    def fed_plan(self, alpha_reused_outcome: str) -> dict:
        """alpha/L1 reused (with the given outcome) beside beta/L1 executing.

        Both packages own a lint cell on each host, and alpha also owns an L1 cell on ubuntu-latest so a cell
        executing in ANOTHER environment is present to be left alone.
        """
        def package(name: str) -> dict:
            return {
                "package": name,
                "area": "pkg",
                "selection_reason": "source change",
                "gates": ["lint", "L1"],
                "targets": ["lib", "test"],
                "tiers": ["L1"],
                "test_args": f"--features {name}-tests",
                "check_args": f"-p {name}",
                "l2_backends": [],
                "runner_tools": [],
                "archive_includes": [],
                "sidecars": [],
                "companion_suites": [],
                "l1_include_slow": False,
                "native": {},
            }

        def cell(name: str, environment: str, gate: str, **overrides) -> dict:
            record = {
                "package": name,
                "area": "pkg",
                "environment": environment,
                "gate": gate,
                "execution": "execute",
                "origin": "ci",
                "state": "pending",
                "reusable": True,
                "target_kinds": ["lib", "test"],
                "compile_coverage_from": "L1" if gate == "L1" else "",
                "selection_reason": "no evidence for this environment",
            }
            record.update(overrides)
            return record

        cells = [
            cell("alpha", "ubuntu-latest", "lint"),
            cell(
                "alpha",
                "macos-latest",
                "L1",
                execution="reuse",
                origin="prior-local",
                state="reused",
                selection_reason="satisfied by a prior receipt",
                evidence={
                    "ref": "refs/notes/ci-local/macos-latest",
                    "commit": "c" * 40,
                    "outcome": alpha_reused_outcome,
                    "completion": "complete",
                },
            ),
            cell("alpha", "ubuntu-latest", "L1"),
            cell("beta", "ubuntu-latest", "lint"),
            cell("beta", "macos-latest", "L1"),
            cell("alpha", "macos-latest", "lint"),
            cell("beta", "macos-latest", "lint"),
        ]
        return plan_fixtures.finalize_plan({
            "schema_version": schema.RESOLVED_PLAN_SCHEMA_VERSION,
            "base": "a" * 40,
            "head": "b" * 40,
            "change_class": "package",
            "change_inventory": change_inventory(["alpha/src/lib.rs", "beta/src/lib.rs"]),
            "full_scope": False,
            "full_scope_gates": [],
            "areas": [
                {"area": "pkg", "selection_reason": "source change", "packages": ["alpha", "beta"]}
            ],
            "packages": [package("alpha"), package("beta")],
            "source_packages": ["alpha", "beta"],
            "reverse_dependencies": [],
            "environments": [
                {
                    "name": name,
                    "runner": "windows-latest" if name == "wsl2-ubuntu" else name,
                    "native_key": "ubuntu-latest" if name == "wsl2-ubuntu" else name,
                    "capabilities": {
                        "tmux": name in ("ubuntu-latest", "macos-latest"),
                        "headless_browser": name == "ubuntu-latest",
                        "node_pnpm": name == "ubuntu-latest",
                        "archive_only": name == "wsl2-ubuntu",
                    },
                }
                for name in schema.ENVIRONMENTS
            ],
            "cells": cells,
            "accepted_evidence": [cells[1]["evidence"]],
            "evidence_rejections": [],
            "builds": [],
            "policy_gaps": [],
            "prohibited_cells": [],
            "job_estimate": 4,
            "preflight_os": ["ubuntu-latest"],
            "preflight_reason": "package-local change",
            "flags": {},
        })

    def run_fed(
        self,
        alpha_reused_outcome: str = "pass",
        through_env: bool = False,
        staging: str = "",
        edit=None,
    ) -> dict:
        """Run `just ci-local --l2` from the fed plan; the gate and planner calls.

        `staging` runs it as the hook's proof-staging run (a reports
        directory, that `BISCUIT_CI_STAGE_PUBLIC_PROOF`, and a capture session's
        `BISCUIT_CI_RUN_ID`), with `completion.py` and `companion_suites.py`
        stubbed to log how they were called."""
        document = self.fed_plan(alpha_reused_outcome)
        if edit is not None:
            edit(document)
        self.assertEqual([], schema.validate_resolved_plan(document), "fixture plan must be valid")
        with tempfile.TemporaryDirectory(prefix="ci-local-fed-") as temporary:
            root = Path(temporary)
            bin_dir = root / "bin"
            scripts = root / "scripts" / "ci"
            bin_dir.mkdir()
            scripts.mkdir(parents=True)
            shutil.copyfile(RECIPE, root / "ci-local.just")
            (root / "policy.just").write_text(thread_policy_recipe(), encoding="utf-8")
            (root / "justfile").write_text(
                'red := ""\ngreen := ""\nreset := ""\nimport "ci-local.just"\n',
                encoding="utf-8",
            )
            (root / "plan.json").write_text(schema.canonical(document), encoding="utf-8")
            shutil.copyfile(CONSTRAINTS, scripts / "constraints.py")
            stubs = {
                "sniff": (
                    "import json, sys\n"
                    "assert sys.argv[1:] == ['os', '--json'], sys.argv\n"
                    "print(json.dumps({'os_type': 'MacOS', 'kernel': 'Darwin'}))\n"
                ),
                "just": (
                    "import json, os, sys\n"
                    "assert sys.argv[1] in ('_lint', '_test', '_test_l2'), sys.argv\n"
                    "with open(os.environ['TEST_CALL_LOG'], 'a', encoding='utf-8') as log:\n"
                    "    log.write(json.dumps({'args': sys.argv[1:], 'rustflags': os.environ.get('RUSTFLAGS')}) + '\\n')\n"
                ),
                "cargo": (
                    "import sys\n"
                    "if sys.argv[1:] == ['nextest', '--version']:\n"
                    "    print('cargo-nextest 0.9.100')\n"
                    "    raise SystemExit(0)\n"
                    "assert sys.argv[1] == 'check', 'only a check may build in this test'\n"
                    "import json, os\n"
                    "with open(os.environ['TEST_CALL_LOG'], 'a', encoding='utf-8') as log:\n"
                    "    log.write(json.dumps({'args': ['cargo', *sys.argv[1:]]}) + '\\n')\n"
                ),
                "rustc": "print('rustc 1.97.1 (stub)\\nhost: aarch64-apple-darwin\\nrelease: 1.97.1')\n",
                "tmux": "raise SystemExit('tmux must only be detected, never started')\n",
            }
            if staging:
                for helper in ("completion.py", "companion_suites.py"):
                    (scripts / helper).write_text(
                        "import json, os, sys\n"
                        "argv = sys.argv[1:]\n"
                        "with open(os.environ['TEST_HELPER_LOG'], 'a', encoding='utf-8') as log:\n"
                        f"    log.write(json.dumps({{'helper': '{helper}', 'args': argv, "
                        "'frontend_required': os.environ.get('BISCUIT_FRONTEND_REQUIRED')}) + '\\n')\n"
                        "out = argv[argv.index('--out') + 1]\n"
                        "suites = json.loads(argv[argv.index('--suites') + 1]) if '--suites' in argv else []\n"
                        "open(out, 'w').write(json.dumps({name: {'outcome': 'success'} for name in suites} or {'complete': True}))\n",
                        encoding="utf-8",
                    )
            for name, body in stubs.items():
                path = bin_dir / name
                path.write_text("#!/usr/bin/env python3\n" + body, encoding="utf-8")
                path.chmod(0o755)
            environment = clean_policy_environment()
            relocate_home(environment, root / "home")
            install_logged_planner(root, environment, self.planner, refuse_selection=True)
            environment.update({
                "PATH": str(bin_dir) + os.pathsep + environment.get("PATH", ""),
                "TEST_CALL_LOG": str(root / "calls.jsonl"),
                "TEST_PLANNER_LOG": str(root / "planner.log"),
            })
            for key in (
                "BISCUIT_L2_THREADS", "BISCUIT_TEST_REQUIRED_BACKENDS", "BISCUIT_CI_SCOPE_OUT",
                "BISCUIT_CI_PLAN_OUT", "BISCUIT_CI_PLAN_IN", "BISCUIT_CI_REPORTS_OUT",
                "WEZTERM_UNIX_SOCKET", "KITTY_LISTEN_ON",
            ):
                environment.pop(key, None)
            if staging:
                environment.update({
                    "BISCUIT_CI_REPORTS_OUT": str(root / "reports"),
                    "BISCUIT_CI_STAGE_PUBLIC_PROOF": staging,
                    "BISCUIT_CI_RUN_ID": "f" * 64,
                    "TEST_HELPER_LOG": str(root / "helpers.jsonl"),
                })
                environment.pop("RUSTFLAGS", None)
            command = [JUST, "--justfile", str(root / "justfile"), "ci-local", "--l2"]
            if through_env or staging:
                environment["BISCUIT_CI_PLAN_IN"] = str(root / "plan.json")
            else:
                # Forward slashes: the recipe re-reads its arguments through
                # bash, which would eat a Windows path's backslashes.
                command += ["--plan-in", (root / "plan.json").as_posix()]
            command += ["--plan-out", (root / "written-plan.json").as_posix()]
            result = subprocess.run(
                command, cwd=root, env=environment, capture_output=True, text=True, timeout=60
            )
            self.assertEqual(0, result.returncode, result.stdout + result.stderr)
            calls_path = root / "calls.jsonl"
            calls = (
                [json.loads(line)["args"] for line in calls_path.read_text().splitlines()]
                if calls_path.is_file()
                else []
            )
            planner_log = root / "planner.log"
            helper_log = root / "helpers.jsonl"
            commands = root / "reports" / "commands"
            return {
                "helpers": [json.loads(line) for line in helper_log.read_text().splitlines()] if helper_log.is_file() else [],
                "commands": {
                    path.relative_to(commands).as_posix(): json.loads(path.read_text())
                    for path in sorted(commands.rglob("*.json"))
                } if commands.is_dir() else {},
                "lint_flags": [
                    json.loads(line).get("rustflags") for line in calls_path.read_text().splitlines()
                    if json.loads(line)["args"][0] == "_lint"
                ] if calls_path.is_file() else [],
                "calls": calls,
                "planner": planner_log.read_text().splitlines() if planner_log.is_file() else [],
                "stdout": result.stdout,
                "written_plan": json.loads((root / "written-plan.json").read_text()),
                "plan": document,
            }

    @staticmethod
    def edit_cell(package: str, gate: str, **members: object):
        """An edit setting `members` on `package`'s macOS cell of `gate`."""
        def edit(document: dict) -> None:
            for cell in document["cells"]:
                if (cell["package"], cell["environment"], cell["gate"]) == (package, "macos-latest", gate):
                    cell.update(members)
        return edit

    def test_a_note_staging_run_records_this_hosts_lints(self) -> None:
        run = self.run_fed(staging="commands")
        self.assertEqual({"alpha-lint", "beta-lint"}, {path.split("/")[0] for path in run["commands"]})
        self.assertEqual({"-D warnings"}, set(run["lint_flags"]))
        completions = [entry["args"] for entry in run["helpers"] if entry["helper"] == "completion.py"]
        self.assertEqual(
            ["alpha/macos-latest/lint", "beta/macos-latest/lint"],
            [arguments[arguments.index("--cell") + 1] for arguments in completions],
        )
        for arguments in completions:
            self.assertIn("--command-only", arguments)

    def test_a_companions_only_lint_cell_runs_no_clippy(self) -> None:
        run = self.run_fed(staging="commands", edit=self.edit_cell("alpha", "lint", companions_only=True, companions=[
            {"name": "archive-paths", "environment": "macos-latest", "recipe": "just guard",
             "counts": None, "counts_reason": "fixture"}]))
        self.assertEqual({"beta-lint"}, {path.split("/")[0] for path in run["commands"]})
        self.assertNotIn(["_lint", "alpha"], run["calls"])

    def test_a_lint_that_already_passed_here_is_not_run_again(self) -> None:
        def reuse(document: dict) -> None:
            evidence = next(cell for cell in document["cells"] if "evidence" in cell)["evidence"]
            self.edit_cell("alpha", "lint", execution="reuse", origin="prior-local", state="reused",
                           selection_reason="satisfied by a prior receipt", evidence=dict(evidence))(document)
        run = self.run_fed(edit=reuse)
        self.assertEqual([["_lint", "beta"]], [call for call in run["calls"] if call[0] == "_lint"])
        self.assertIn("skip   alpha/lint", run["stdout"])

    def test_a_check_compiles_the_uncovered_targets_then_the_dependents(self) -> None:
        def checks(document: dict) -> None:
            document["packages"][0]["gates"].append("check")
            document["packages"][0]["dependent_seam"] = {
                "dependents": ["gamma"], "check_args": "-p gamma --lib", "native": []}
            lint = next(cell for cell in document["cells"] if (cell["environment"], cell["gate"]) == ("macos-latest", "lint"))
            for environment in ("macos-latest", "ubuntu-latest"):
                document["cells"].append({
                    **lint, "environment": environment, "gate": "check", "target_kinds": ["example"],
                    "compile_coverage_from": "check", "dependents": ["gamma"], "reusable": False})
        run = self.run_fed(edit=checks)
        self.assertEqual(
            [["cargo", "check", "-p", "alpha"], ["cargo", "check", "-p", "gamma", "--lib"]],
            [call for call in run["calls"] if call[0] == "cargo"],
        )

    def test_a_proof_staging_run_records_its_commands_and_runs_the_planned_companions(self) -> None:
        def owe_frontend(document: dict) -> None:
            for cell in document["cells"]:
                if (cell["package"], cell["environment"], cell["gate"]) == ("beta", "macos-latest", "L1"):
                    cell["companions"] = [{
                        "name": "frontend", "environment": "macos-latest", "recipe": "just frontend",
                        "counts": None, "counts_reason": "fixture",
                    }]

        run = self.run_fed(staging="1", edit=owe_frontend)
        # Lint builds as CI's lint does, so the recorded build is the planned one.
        self.assertTrue(run["lint_flags"], run["calls"])
        self.assertEqual({"-D warnings"}, set(run["lint_flags"]))
        lint = run["commands"]
        for package in ("alpha", "beta"):
            self.assertEqual(
                {"package": package, "job": "lint", "environment": "macos-latest", "result": "success"},
                lint[f"{package}-lint/status.json"],
            )
            self.assertEqual("_lint", lint[f"{package}-lint/argv.json"][1])
            self.assertIn(f"{package}-lint/completion.json", lint)
        completions = [entry["args"] for entry in run["helpers"] if entry["helper"] == "completion.py"]
        self.assertTrue(completions)
        for arguments in completions:
            self.assertEqual("f" * 64, arguments[arguments.index("--run") + 1], "bound to the capture session")
            self.assertEqual("1", arguments[arguments.index("--attempt") + 1])
        suites = [entry for entry in run["helpers"] if entry["helper"] == "companion_suites.py"]
        self.assertEqual(1, len(suites), run["helpers"])
        arguments = suites[0]["args"]
        self.assertEqual(["frontend"], json.loads(arguments[arguments.index("--suites") + 1]))
        self.assertEqual("L1", arguments[arguments.index("--gate") + 1])
        self.assertEqual("1", suites[0]["frontend_required"], "a missing tool fails, never skips green")
        # A bound capture runs in the hook's private worktree, which holds
        # no `node_modules`: the runner installs the workspace there first.
        self.assertIn("--install-node", arguments)

    def test_a_reused_passing_cell_is_skipped_and_the_planner_never_selects(self) -> None:
        run = self.run_fed("pass")
        self.assertEqual(
            [["_lint", "alpha"], ["_lint", "beta"], ["_test", "beta", "--no-fail-fast", "--features", "beta-tests"]],
            run["calls"],
            "only beta's L1 runs here: alpha's is reused from a pass, alpha's other L1 "
            "belongs to ubuntu-latest",
        )
        # One projection and no selection: the wrapper would have failed the
        # recipe on a selection call, and the log proves the projection call
        # is the only one.
        self.assertEqual(1, len(run["planner"]), run["planner"])
        self.assertTrue(run["planner"][0].startswith("project --plan "), run["planner"])
        self.assertIn("skip   alpha/L1", run["stdout"])
        self.assertIn("run    beta/L1", run["stdout"])

    def test_a_reused_failing_cell_is_rerun(self) -> None:
        run = self.run_fed("fail")
        self.assertEqual(
            [
                ["_lint", "alpha"],
                ["_test", "alpha", "--no-fail-fast", "--features", "alpha-tests"],
                ["_lint", "beta"],
                ["_test", "beta", "--no-fail-fast", "--features", "beta-tests"],
            ],
            run["calls"],
            "a cell whose newest prior evidence is a failure is rerun locally (D2)",
        )
        self.assertIn("rerun  alpha/L1", run["stdout"])
        self.assertEqual(1, len(run["planner"]), run["planner"])

    def test_the_cells_that_run_here_report_the_build_key_they_were_planned_for(self) -> None:
        """Task 6.2: one local target tree, and the key that says what it holds.

        A same-process run serializes no archive, so the planned build key is
        the only thing by which this run and a CI run can be said to have
        compiled the same program. It is reported for the cells that run on
        THIS environment, and for no others.
        """
        run = self.run_fed("pass")
        beta_key = plan_fixtures._key("beta", "macos-latest")
        alpha_linux_key = plan_fixtures._key("alpha", "ubuntu-latest")
        self.assertIn(
            "Build keys for macos-latest (one local target tree, no archive serialized)",
            run["stdout"],
        )
        self.assertIn(f"  beta  {beta_key}  L1", run["stdout"])
        self.assertNotIn(
            alpha_linux_key,
            run["stdout"],
            "a cell planned for another environment is not this run's build",
        )
        # alpha's macOS L1 is reused, so the planner gave it no build record at
        # all; a reported key here would be an invented one.
        self.assertNotIn("  alpha  ", run["stdout"].split("Build keys for")[1])

    def test_the_environment_form_feeds_the_same_plan_and_writes_it_back_unchanged(self) -> None:
        # The hook hands the plan over as BISCUIT_CI_PLAN_IN; `--plan-out` must
        # then be that plan byte-for-byte, evidence rejections included, so
        # the receipt the hook records is against the plan the gates ran from.
        run = self.run_fed("pass", through_env=True)
        self.assertEqual(
            [["_lint", "alpha"], ["_lint", "beta"], ["_test", "beta", "--no-fail-fast", "--features", "beta-tests"]],
            run["calls"],
        )
        self.assertEqual(run["plan"], run["written_plan"])


#: The CI suites `just ci-local` used to run unconditionally before its gates.
#: A plan-driven run now runs a CI suite only as a companion a planned cell
#: names, so each is a logging stub in the maintenance fixture below.
RETIRED_SELF_TEST_SUITES = (
    "test_schema.py",
    "test_diff_scope.py",
    "test_companion_suites.py",
    "test_resolved_plan.py",
    "test_ci_local.py",
    "test_completion.py",
    "test_constraints.py",
    "test_publish_gaps.py",
    "test_runner_loss.py",
    "test_consolidation.py",
    "test_evidence_index.py",
)

#: A logging stand-in for a real helper: it appends its argv (and the working
#: directory) to `$TEST_HELPER_LOG`, then runs the real `scripts/ci/<name>`
#: unless `$TEST_<NAME>_MODE` says otherwise.
#: `companion_suites.py` modes: `drop-results` deletes the staged
#: `companions.json` after a successful run and still exits 0.
#: `completion.py` modes: `pass` writes a record without validating.
HELPER_SHIM = '''\
import json, os, runpy, sys
from pathlib import Path
name = Path(__file__).name
argv = sys.argv[1:]
with open(os.environ["TEST_HELPER_LOG"], "a", encoding="utf-8") as log:
    log.write(json.dumps({"helper": name, "args": argv, "cwd": os.getcwd()}) + "\\n")
mode = os.environ.get("TEST_" + name.split(".")[0].upper() + "_MODE", "")
if name == "completion.py" and mode == "pass" and argv[0] != "selectors":
    out = Path(argv[argv.index("--out") + 1])
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps({"complete": True}))
    raise SystemExit(0)
real = os.path.join(os.environ["TEST_REAL_SCRIPTS"], name)
sys.argv = [real, *argv]
try:
    runpy.run_path(real, run_name="__main__")
except SystemExit as exit:
    code = exit.code if isinstance(exit.code, int) else (0 if exit.code is None else 1)
else:
    code = 0
if name == "companion_suites.py" and mode == "drop-results" and code == 0:
    stage = Path(argv[argv.index("--stage") + 1])
    gate, package = argv[argv.index("--gate") + 1], argv[argv.index("--package") + 1]
    (stage / "companions" / gate / package / "companions.json").unlink()
raise SystemExit(code)
'''


@requires_tools("just", "jq", "git", enforced_by=CI_TOOLING)
class MaintenanceRoutingTests(unittest.TestCase):
    """Bash maintenance attachments, routed from the plan's cells.

    The plans are the REAL planner's for the registered `sweep` check, so the
    cells, attachments, and case lists are exactly what CI dispatches. The
    real companion runner and completion validator run behind logging shims;
    `scripts/sweep-tests.sh` is a stand-in that logs each case and fails the
    one `$TEST_FAILING_CASE` names, so no real sweep runs.
    """

    @classmethod
    def setUpClass(cls) -> None:
        cls.planner = real_planner(enforced_by=REAL_PLANNER_ENFORCED_BY)
        head = subprocess.run(
            ["git", "-C", str(ROOT), "rev-parse", "HEAD"], check=True, capture_output=True, text=True
        ).stdout.strip()
        cls.plans: dict[str, dict] = {}
        for name, event, paths in (
            # No event plans every environment, macOS and WSL2 together.
            ("sweep", None, ["scripts/sweep.sh"]),
            ("shared", "pull_request", ["scripts/sweep.sh", "justfile"]),
            ("source", "pull_request", ["scripts/sweep.sh", "scripts/lib.rs"]),
        ):
            with tempfile.TemporaryDirectory(prefix="ci-local-maintenance-plan-") as temporary:
                out = Path(temporary) / "plan.json"
                subprocess.run(
                    [str(cls.planner), "select", "--repo", str(ROOT), *(["--event", event] if event else []), "--resolved-plan",
                     "--base", head, "--head", head, "--plan-out", str(out), "--", *paths],
                    check=True, capture_output=True, text=True,
                )
                cls.plans[name] = json.loads(out.read_text(encoding="utf-8"))
        if not any("maintenance" in companion for cell in cls.plans["sweep"]["cells"]
                   for companion in cell.get("companions", [])):
            raise unittest.SkipTest("this planner plans no maintenance attachment (it predates the sweep registration)")

    def cell(self, plan: str, package: str, environment: str, gate: str) -> dict:
        return next(
            cell for cell in self.plans[plan]["cells"]
            if (cell["package"], cell["environment"], cell["gate"]) == (package, environment, gate)
        )

    def run_plan(
        self,
        plan: str,
        host: str = "macos-latest",
        failing_case: str = "",
        runner_mode: str = "",
        completion_mode: str = "",
        staging: bool = False,
        arguments: tuple[str, ...] = (),
        ban: str = "",
    ) -> dict:
        """`just ci-local --plan-in` over `plan` on a `host`-identified machine.

        `ban` names a gate a recorded constraint forbids on that host.
        """
        with tempfile.TemporaryDirectory(prefix="ci-local-maintenance-") as temporary:
            root = Path(temporary).resolve()
            bin_dir = root / "bin"
            scripts = root / "scripts" / "ci"
            bin_dir.mkdir()
            scripts.mkdir(parents=True)
            shutil.copyfile(RECIPE, root / "ci-local.just")
            (root / "justfile").write_text(
                'red := ""\ngreen := ""\nreset := ""\nimport "ci-local.just"\n', encoding="utf-8"
            )
            (root / "plan.json").write_text(json.dumps(self.plans[plan]), encoding="utf-8")
            shutil.copyfile(CONSTRAINTS, scripts / "constraints.py")
            for helper in ("companion_suites.py", "completion.py"):
                (scripts / helper).write_text(HELPER_SHIM, encoding="utf-8")
            for suite in RETIRED_SELF_TEST_SUITES:
                (scripts / suite).write_text(
                    "import os\nopen(os.environ['TEST_SUITE_LOG'], 'a').write(__file__ + '\\n')\n",
                    encoding="utf-8",
                )
            (root / "scripts" / "sweep.sh").write_text("#!/usr/bin/env bash\ntrue\n", encoding="utf-8")
            (root / "scripts" / "sweep-tests.sh").write_text(
                '#!/usr/bin/env bash\nprintf \'%s\\n\' "$1" >> "$TEST_CASE_LOG"\n'
                '[[ "$1" != "${TEST_FAILING_CASE:-}" ]]\n',
                encoding="utf-8",
            )
            kernel = {"macos-latest": ("MacOS", "Darwin"), "ubuntu-latest": ("Linux", "6.8.0-generic")}[host]
            stubs = {
                "sniff": (
                    "import json, sys\n"
                    "assert sys.argv[1:] == ['os', '--json'], sys.argv\n"
                    f"print(json.dumps({{'os_type': {kernel[0]!r}, 'kernel': {kernel[1]!r}}}))\n"
                ),
                "just": (
                    "import json, os, sys\n"
                    "assert sys.argv[1] in ('_lint', '_test', '_test_l2', '_test_l2_threads', '_expected_manifest'), sys.argv\n"
                    "if sys.argv[1] == '_test_l2_threads':\n"
                    "    print(4)\n"
                    "    raise SystemExit(0)\n"
                    "with open(os.environ['TEST_CALL_LOG'], 'a', encoding='utf-8') as log:\n"
                    "    log.write(json.dumps({'args': sys.argv[1:], 'narrow': os.environ.get('BISCUIT_TEST_NARROW'),"
                    " 'selectors': os.environ.get('BISCUIT_TEST_SELECTORS'), 'stage': os.environ.get('BISCUIT_JUNIT_STAGE_DIR')}) + '\\n')\n"
                    "if sys.argv[1] == '_expected_manifest':\n"
                    # Every selected binary exists here but one named `…-renamed`.
                    "    selectors = json.loads(os.environ.get('BISCUIT_TEST_SELECTORS') or '[]')\n"
                    "    binaries = [selector['binary_id'] for selector in selectors]\n"
                    "    tests = [f\"{selector['binary_id']}::{selector['test']}\" for selector in selectors if 'test' in selector]\n"
                    "    listing = {'tests': tests, 'ignored': [], 'binaries': [name for name in binaries if not name.endswith('-renamed')]}\n"
                    "    with open(os.environ['BISCUIT_CI_EXPECTED_OUTPUT'], 'w') as out:\n"
                    "        json.dump({'packages': {sys.argv[3]: listing}}, out)\n"
                ),
                "cargo": (
                    "import json, os, sys\n"
                    "if sys.argv[1:] == ['nextest', '--version']:\n"
                    "    print('cargo-nextest 0.9.100')\n"
                    "    raise SystemExit(0)\n"
                    "with open(os.environ['TEST_CALL_LOG'], 'a', encoding='utf-8') as log:\n"
                    "    log.write(json.dumps({'args': ['cargo', *sys.argv[1:]]}) + '\\n')\n"
                    "raise SystemExit('Rust builds are forbidden in this test')\n"
                ),
                # Only its presence is read: no terminal is ever started.
                "tmux": "raise SystemExit('a terminal is forbidden in this test')\n",
                "rustc": "print('rustc 1.97.1 (stub)\\nhost: aarch64-apple-darwin\\nrelease: 1.97.1')\n",
            }
            for name, body in stubs.items():
                path = bin_dir / name
                path.write_text("#!/usr/bin/env python3\n" + body, encoding="utf-8")
                path.chmod(0o755)
            environment = clean_policy_environment()
            relocate_home(environment, root / "home")
            install_logged_planner(root, environment, self.planner, refuse_selection=True)
            for key in (
                "BISCUIT_L2_THREADS", "BISCUIT_TEST_REQUIRED_BACKENDS", "BISCUIT_CI_SCOPE_OUT",
                "BISCUIT_CI_PLAN_OUT", "BISCUIT_CI_PLAN_IN", "BISCUIT_CI_REPORTS_OUT",
                "BISCUIT_CI_STAGE_PUBLIC_PROOF", "BISCUIT_CI_RUN_ID", "BISCUIT_CI_PYTHON",
                "BISCUIT_CI_PYTHON_ARGS_FILE", "TEST_FAILING_CASE", "WEZTERM_UNIX_SOCKET", "KITTY_LISTEN_ON",
            ):
                environment.pop(key, None)
            environment.update({
                "PATH": str(bin_dir) + os.pathsep + environment.get("PATH", ""),
                "TEST_CALL_LOG": str(root / "calls.jsonl"),
                "TEST_PLANNER_LOG": str(root / "planner.log"),
                "TEST_HELPER_LOG": str(root / "helpers.jsonl"),
                "TEST_CASE_LOG": str(root / "cases.log"),
                "TEST_SUITE_LOG": str(root / "suites.log"),
                "TEST_REAL_SCRIPTS": str(ROOT / "scripts" / "ci"),
                "TEST_FAILING_CASE": failing_case,
                "TEST_COMPANION_SUITES_MODE": runner_mode,
                "TEST_COMPLETION_MODE": completion_mode,
                "BISCUIT_CI_PLAN_IN": str(root / "plan.json"),
                "BISCUIT_CI_REPORTS_OUT": str(root / "reports"),
            })
            if staging:
                environment["BISCUIT_CI_STAGE_PUBLIC_PROOF"] = "1"
                environment["BISCUIT_CI_RUN_ID"] = "f" * 64
            if ban:
                (root / "constraints").mkdir()
                (root / "constraints" / "ban.json").write_text(json.dumps({
                    "environment": host, "gates": [ban], "reason": "a fixture ban", "owner": "@fixture",
                    "expiry": "2099-01-01",
                }), encoding="utf-8")
                environment["BISCUIT_CI_CONSTRAINTS_DIR"] = str(root / "constraints")
            result = subprocess.run(
                [JUST, "--justfile", str(root / "justfile"), "ci-local", *arguments],
                cwd=root, env=environment, capture_output=True, text=True, timeout=120,
            )

            def lines(name: str) -> list[str]:
                path = root / name
                return path.read_text(encoding="utf-8").splitlines() if path.is_file() else []

            reports = root / "reports"
            return {
                "result": result,
                "output": result.stdout + result.stderr,
                "calls": [json.loads(line) for line in lines("calls.jsonl")],
                "helpers": [json.loads(line) for line in lines("helpers.jsonl")],
                "cases": lines("cases.log"),
                "suites": lines("suites.log"),
                "planner": lines("planner.log"),
                "staged": sorted(
                    path.relative_to(reports).as_posix() for path in reports.rglob("*") if path.is_file()
                ) if reports.is_dir() else [],
                "reports": reports.as_posix(),
                "completions": {
                    path.relative_to(reports).as_posix(): json.loads(path.read_text())
                    for path in (reports / "completions").glob("*.json")
                } if (reports / "completions").is_dir() else {},
            }

    def helper_calls(self, run: dict, helper: str) -> list[list[str]]:
        return [entry["args"] for entry in run["helpers"] if entry["helper"] == helper]

    @staticmethod
    def flag(arguments: list[str], name: str) -> str:
        return arguments[arguments.index(name) + 1]

    def test_a_sweep_only_plan_on_macos_runs_its_cases_through_the_runner_and_nothing_else(self) -> None:
        run = self.run_plan("sweep")
        self.assertEqual(0, run["result"].returncode, run["output"])
        self.assertEqual([], run["calls"], "a companion-only cell runs no _lint, _test, nextest, or cargo")
        runs = self.helper_calls(run, "companion_suites.py")
        self.assertEqual(1, len(runs), run["helpers"])
        self.assertEqual("macos-latest", self.flag(runs[0], "--environment"))
        self.assertEqual("L1", self.flag(runs[0], "--gate"))
        self.assertEqual(["sweep"], json.loads(self.flag(runs[0], "--suites")))
        self.assertEqual(Path(run["reports"]), Path(self.flag(runs[0], "--stage")), "the run's JUnit stage")
        planned = self.cell("sweep", "repo-deps", "macos-latest", "L1")["companions"][0]["maintenance"]["cases"]
        self.assertEqual(planned, run["cases"], "every planned case, once, in the plan's order")
        self.assertIn("companions/L1/repo-deps/companions.json", run["staged"])
        self.assertIn("companions/L1/repo-deps/companions-expected.json", run["staged"])
        completions = self.helper_calls(run, "completion.py")
        self.assertEqual(1, len(completions), run["helpers"])
        self.assertEqual("repo-deps/macos-latest/L1", self.flag(completions[0], "--cell"))
        self.assertNotIn("--expected-manifest", completions[0], "a companion-only L1 has no nextest listing")
        record = run["completions"]["completions/repo-deps-L1.json"]
        self.assertTrue(record["complete"], record)
        self.assertEqual(["companions/L1/repo-deps/companions.json"], record["reports"])
        for cell in ("repo-deps/ubuntu-latest/lint", "repo-deps/ubuntu-latest/L1", "repo-deps/wsl2-ubuntu/L1"):
            self.assertIn(f"outstanding  {cell}  (sweep)", run["output"])
            self.assertIn(f"○ outstanding {cell}  (sweep)", run["output"])
        self.assertIn("run    repo-deps/L1  (checks only: sweep; no Cargo work)", run["output"])
        self.assertIn("checks repo-deps/macos-latest/L1 (sweep): complete", run["output"])

    def test_a_sweep_only_plan_runs_no_ci_infrastructure_suite(self) -> None:
        run = self.run_plan("sweep")
        self.assertEqual(0, run["result"].returncode, run["output"])
        self.assertEqual([], run["suites"], "no CI suite runs unless a planned cell names it")
        self.assertNotIn("ci-infra", run["output"])

    def test_a_failing_case_fails_the_gate_and_the_run(self) -> None:
        run = self.run_plan("sweep", failing_case="preflight")
        self.assertEqual(1, run["result"].returncode, run["output"])
        self.assertIn("checks repo-deps/macos-latest/L1 (sweep): not complete", run["output"])
        self.assertIn("gate(s) would fail in CI", run["output"])
        self.assertEqual({}, run["completions"], "a refused cell leaves no completion record")

    def test_a_missing_case_result_fails_the_gate_even_when_the_runner_exits_zero(self) -> None:
        run = self.run_plan("sweep", runner_mode="drop-results")
        self.assertEqual(1, run["result"].returncode, run["output"])
        self.assertNotIn("companions/L1/repo-deps/companions.json", run["staged"])
        self.assertIn("checks repo-deps/macos-latest/L1 (sweep): not complete", run["output"])

    def test_on_ubuntu_the_lint_attachment_runs_without_clippy(self) -> None:
        run = self.run_plan("sweep", host="ubuntu-latest")
        self.assertEqual(0, run["result"].returncode, run["output"])
        self.assertEqual([], run["calls"], "no _lint, _test, or cargo")
        gates = sorted(self.flag(arguments, "--gate") for arguments in self.helper_calls(run, "companion_suites.py"))
        self.assertEqual(["L1", "lint"], gates)
        self.assertIn("companions/lint/repo-deps/companions.json", run["staged"])
        self.assertIn("checks repo-deps/ubuntu-latest/lint (sweep): complete", run["output"])
        self.assertIn("outstanding  repo-deps/macos-latest/L1  (sweep)", run["output"])

    def test_a_shared_ubuntu_cell_stages_once_and_gets_one_combined_verdict(self) -> None:
        shared = self.cell("shared", "repo-deps", "ubuntu-latest", "L1")
        self.assertNotIn("companions_only", shared)
        narrow = shared["test_filter"]
        run = self.run_plan("shared", host="ubuntu-latest", staging=True, completion_mode="pass")
        self.assertEqual(0, run["result"].returncode, run["output"])
        repo_deps = [call for call in run["calls"] if call["args"][:2] in (["_test", "repo-deps"], ["_expected_manifest", "L1"])
                     and "repo-deps" in call["args"]]
        listing = [call for call in repo_deps if call["args"][0] == "_expected_manifest"]
        tests = [call for call in repo_deps if call["args"][0] == "_test"]
        self.assertEqual(1, len(listing), run["calls"])
        self.assertEqual(1, len(tests), run["calls"])
        self.assertEqual(narrow, listing[0]["narrow"], "the listing carries the cell's filter")
        self.assertEqual(narrow, tests[0]["narrow"], "and so does the execution")
        self.assertEqual(Path(run["reports"]), Path(tests[0]["stage"]))
        runs = [arguments for arguments in self.helper_calls(run, "companion_suites.py")
                if self.flag(arguments, "--gate") == "L1"]
        self.assertEqual(1, len(runs), run["helpers"])
        self.assertEqual(Path(run["reports"]), Path(self.flag(runs[0], "--stage")), "one stage for both components")
        verdicts = [arguments for arguments in self.helper_calls(run, "completion.py")
                    if arguments[0] != "selectors" and self.flag(arguments, "--cell") == "repo-deps/ubuntu-latest/L1"]
        self.assertEqual(1, len(verdicts), run["helpers"])
        self.assertEqual(Path(run["reports"]), Path(self.flag(verdicts[0], "--artifacts")))
        self.assertEqual(
            Path(run["reports"]) / "public-listings" / "L1" / "repo-deps.json",
            Path(self.flag(verdicts[0], "--expected-manifest")),
        )
        self.assertIn("cell repo-deps/ubuntu-latest/L1 (narrowed tests and sweep): complete", run["output"])

    def test_a_refused_shared_verdict_fails_the_gate(self) -> None:
        # The real validator over the stand-in listing: the Cargo component
        # proves nothing, so the one verdict refuses and the run fails.
        run = self.run_plan("shared", host="ubuntu-latest", staging=True)
        self.assertEqual(1, run["result"].returncode, run["output"])
        self.assertIn("checks repo-deps/ubuntu-latest/L1 (sweep)", run["output"])
        self.assertIn("cell repo-deps/ubuntu-latest/L1 (narrowed tests and sweep): not complete", run["output"])

    def test_on_macos_the_shared_cells_attachment_is_outstanding_and_its_reader_still_runs(self) -> None:
        run = self.run_plan("shared")
        self.assertEqual(0, run["result"].returncode, run["output"])
        narrow = self.cell("shared", "repo-deps", "ubuntu-latest", "L1")["test_filter"]
        tests = [call for call in run["calls"] if call["args"][:2] == ["_test", "repo-deps"]]
        self.assertEqual([narrow], [call["narrow"] for call in tests], "only the narrowed reader, cross-host")
        self.assertIn("outstanding  repo-deps/ubuntu-latest/L1  (sweep)", run["output"])
        runs = self.helper_calls(run, "companion_suites.py")
        self.assertEqual(["macos-latest"], [self.flag(arguments, "--environment") for arguments in runs])

    def test_an_ordinary_package_plan_still_runs_its_cargo_gates_beside_the_attachment(self) -> None:
        run = self.run_plan("source")
        self.assertEqual(0, run["result"].returncode, run["output"])
        gates = [call["args"][:2] for call in run["calls"]]
        self.assertIn(["_lint", "repo-deps"], gates)
        self.assertIn(["_test", "repo-deps"], gates)
        self.assertEqual([None], [call["narrow"] for call in run["calls"] if call["args"][:2] == ["_test", "repo-deps"]])
        runs = self.helper_calls(run, "companion_suites.py")
        self.assertEqual([["sweep"]], [json.loads(self.flag(arguments, "--suites")) for arguments in runs],
                         "outside proof staging only the attachment runs; ordinary companions keep their rule")
        self.assertIn("checks repo-deps/macos-latest/L1 (sweep)", run["output"])
        self.assertEqual([], run["suites"])


@requires_tools("just", "jq", "git", enforced_by=CI_TOOLING)
class NarrowedCellRoutingTests(unittest.TestCase):
    """A fed plan's narrowed cells: which run on this host, and with whose filter.

    The planner writes no `test-code` filter yet, so each plan is the real
    planner's with filters set by hand (`narrowed`).
    """

    cell = MaintenanceRoutingTests.cell
    PACKAGE = "content-policy-cli"

    @classmethod
    def setUpClass(cls) -> None:
        cls.planner = real_planner(enforced_by=REAL_PLANNER_ENFORCED_BY)
        head = subprocess.run(
            ["git", "-C", str(ROOT), "rev-parse", "HEAD"], check=True, capture_output=True, text=True
        ).stdout.strip()
        cls.selected: dict[str, dict] = {}
        for name, event, path in (
            ("pull_request", "pull_request", "content-policy/cli/src/main.rs"),
            # Plans no macOS cell, so a macOS host has none of its own.
            ("push", "push", "content-policy/cli/src/main.rs"),
            ("browser", "pull_request", "biscuit-terminal/lib/src/lib.rs"),
        ):
            with tempfile.TemporaryDirectory(prefix="ci-local-narrowed-plan-") as temporary:
                out = Path(temporary) / "plan.json"
                subprocess.run(
                    [str(cls.planner), "select", "--repo", str(ROOT), "--event", event, "--resolved-plan",
                     "--base", head, "--head", head, "--plan-out", str(out), "--", path],
                    check=True, capture_output=True, text=True,
                )
                cls.selected[name] = json.loads(out.read_text(encoding="utf-8"))

    def setUp(self) -> None:
        self.plans = copy.deepcopy(self.selected)

    def narrowed(self, plan: str, environment: str, gate: str, kind: str, package: str = PACKAGE) -> str:
        """Narrow one planned cell, and return its filter, unlike every other cell's."""
        selectors = [{"binary_id": f"{package}::{environment}-{gate}", "match": "binary"}]
        cell = self.cell(plan, package, environment, gate)
        cell.update({"test_filter": schema.selector_filter(selectors), "filter_kind": kind, "selectors": selectors})
        self.assertEqual([], schema.validate_resolved_plan(self.plans[plan]))
        return cell["test_filter"]

    def run_plan(self, plan: str, **options: object) -> dict:
        """The test tiers alone: a stand-in checkout cannot pass the lint's archive guard."""
        return MaintenanceRoutingTests.run_plan(self, plan, arguments=("--test-only", "--l2"), **options)

    def gates(self, run: dict) -> list[tuple[str, str | None]]:
        """The test recipes the run launched, each with the filter it was given."""
        self.assertEqual(0, run["result"].returncode, run["output"])
        return [(call["args"][0], call["narrow"]) for call in run["calls"] if call["args"][0] in ("_test", "_test_l2")]

    def test_each_tier_runs_and_lists_its_own_cells_filter(self) -> None:
        for environment in ("ubuntu-latest", "macos-latest"):
            for gate in ("L1", "L2"):
                self.narrowed("pull_request", environment, gate, "test-code")
        run = self.run_plan("pull_request", staging=True)
        own = {gate: self.cell("pull_request", self.PACKAGE, "macos-latest", gate) for gate in ("L1", "L2")}
        self.assertEqual(
            [("_test", own["L1"]["test_filter"]), ("_test_l2", own["L2"]["test_filter"])], self.gates(run)
        )
        listings = {call["args"][1]: call for call in run["calls"] if call["args"][0] == "_expected_manifest"}
        for gate, cell in own.items():
            self.assertEqual(cell["test_filter"], listings[gate]["narrow"], gate)
            self.assertEqual(cell["selectors"], json.loads(listings[gate]["selectors"]), gate)
        self.assertIn(f"run    {self.PACKAGE}/L2  (only the tests that use changed test code)", run["output"])
        self.assertIn(f"L2 {self.PACKAGE} (tmux) — only the tests that use changed test code", run["output"])

    def test_a_selected_test_missing_here_fails_its_gate_unrun(self) -> None:
        """The other half of the filter would pass and be recorded as the cell's result."""
        for gate, others in (("L1", [("_test_l2", None)]), ("L2", [("_test", None)])):
            with self.subTest(gate):
                self.plans = copy.deepcopy(self.selected)
                self.narrowed("pull_request", "macos-latest", gate, "test-code")
                cell = self.cell("pull_request", self.PACKAGE, "macos-latest", gate)
                cell["selectors"].append({"binary_id": f"{self.PACKAGE}::z-renamed", "match": "binary"})
                cell["test_filter"] = schema.selector_filter(cell["selectors"])
                self.assertEqual([], schema.validate_resolved_plan(self.plans["pull_request"]))
                run = self.run_plan("pull_request", staging=True)
                self.assertEqual(1, run["result"].returncode, run["output"])
                self.assertIn(f"completion-selector-unmatched: the plan selected any test of {self.PACKAGE}::z-renamed", run["output"])
                ran = [(call["args"][0], call["narrow"]) for call in run["calls"] if call["args"][0] in ("_test", "_test_l2")]
                self.assertEqual(others, ran, "a refused cell leaves no report")

    def test_narrowing_one_tier_leaves_the_other_whole(self) -> None:
        for narrowed, expected in (
            ("L1", lambda narrow: [("_test", narrow), ("_test_l2", None)]),
            ("L2", lambda narrow: [("_test", None), ("_test_l2", narrow)]),
        ):
            with self.subTest(narrowed):
                self.plans = copy.deepcopy(self.selected)
                narrow = self.narrowed("pull_request", "macos-latest", narrowed, "test-code")
                run = self.run_plan("pull_request")
                self.assertEqual(expected(narrow), self.gates(run))

    def test_a_linux_cell_never_runs_here(self) -> None:
        for plan, own in (("push", []), ("pull_request", [("_test", None), ("_test_l2", None)])):
            for kind in ("test-input", "test-code"):
                with self.subTest(plan=plan, kind=kind):
                    self.plans = copy.deepcopy(self.selected)
                    self.narrowed(plan, "ubuntu-latest", "L1", kind)
                    run = self.run_plan(plan)
                    self.assertEqual(own, self.gates(run))
                    self.assertNotIn("(for ubuntu-latest)", run["output"])

    def test_a_narrowed_failure_is_rerun_and_a_pass_is_not(self) -> None:
        for outcome in ("fail", "pass"):
            with self.subTest(outcome):
                self.plans = copy.deepcopy(self.selected)
                narrow = self.narrowed("pull_request", "macos-latest", "L1", "test-code")
                self.reuse("macos-latest", "L1", outcome)
                run = self.run_plan("pull_request")
                self.assertEqual(
                    [*([("_test", narrow)] if outcome == "fail" else []), ("_test_l2", None)], self.gates(run)
                )

    def reuse(self, environment: str, gate: str, outcome: str) -> None:
        """Satisfy a planned cell with prior evidence of `outcome`."""
        plan = self.plans["pull_request"]
        cell = self.cell("pull_request", self.PACKAGE, environment, gate)
        del cell["profile"]
        key = cell.pop("build")
        for build in plan["builds"]:
            if (build["package"], build["key"]) == (self.PACKAGE, key):
                build["consumers"].remove({"environment": environment, "gate": gate})
        cell.update({
            "execution": "reuse", "target_kinds": [], "compile_coverage_from": "", "origin": "local", "state": "reused",
            "evidence": {"outcome": outcome, "commit": plan["head"]},
        })

    def test_a_browser_cell_is_named_and_not_run(self) -> None:
        self.narrowed("browser", "ubuntu-latest", "browser", "test-code", package="biscuit-terminal")
        run = self.run_plan("browser", host="ubuntu-latest")
        self.assertEqual([("_test", None)], self.gates(run))
        self.assertIn(
            "skip   biscuit-terminal/browser  (not run locally; CI runs it)  (only the tests that use changed test code)",
            run["output"],
        )

    def test_a_ban_on_this_host_stops_a_narrowed_run_before_any_gate(self) -> None:
        for plan, environment, gate, kind in (
            ("pull_request", "macos-latest", "L2", "test-code"),
            ("pull_request", "macos-latest", "L1", "test-input"),
        ):
            with self.subTest(gate):
                self.plans = copy.deepcopy(self.selected)
                self.narrowed(plan, environment, gate, kind)
                run = self.run_plan(plan, ban=gate)
                self.assertEqual(1, run["result"].returncode, run["output"])
                self.assertIn("a recorded execution constraint forbids", run["output"])
                self.assertEqual([], run["calls"])


@requires_tools("just", "jq", "git", enforced_by=CI_TOOLING)
class SelectedInterpreterTests(unittest.TestCase):
    """`ci-push` hands the recipe the interpreter it selected; nothing restarts `python3`.

    On native Windows `python3` can be a broken shim while `py -3` works, so a
    helper launched as `python3` would fail after the selection succeeded. The
    fixture puts such a shim first on PATH and selects a recording wrapper
    around this suite's own interpreter. Every stub on PATH is a Bash script,
    because a `#!/usr/bin/env python3` stub would itself reach the shim.
    """

    #: Two records, one containing a space: each must reach the interpreter as
    #: exactly one argument, in order.
    PREFIX = ("--selected prefix", "-3")

    @classmethod
    def setUpClass(cls) -> None:
        # The planner build is fixture work, not this class's tests'.
        warm(enforced_by=REAL_PLANNER_ENFORCED_BY)

    #: Logs its arguments and fails, as the Cygwin shim does; with
    #: `TEST_PYTHON3_WORKS` it records and then runs the real interpreter.
    PYTHON3 = (
        "#!/usr/bin/env bash\n"
        'printf \'%s\\n\' "$*" >> "$TEST_PYTHON3_LOG"\n'
        'if [[ -n "${TEST_PYTHON3_WORKS:-}" ]]; then exec "$TEST_REAL_PYTHON" "$@"; fi\n'
        "echo 'python3: this shim cannot start an interpreter' >&2\n"
        "exit 9\n"
    )

    #: The selected interpreter: one tab-separated log line per launch (argc,
    #: then each argument), then the real interpreter without the prefix.
    SELECTED = (
        "#!/usr/bin/env bash\n"
        '{ printf \'%s\' "$#"; printf \'\\t%s\' "$@"; printf \'\\n\'; } >> "$TEST_SELECTED_LOG"\n'
        'shift "$TEST_PREFIX_COUNT"\n'
        'exec "$TEST_REAL_PYTHON" "$@"\n'
    )

    #: The replanning path's planner: a plan that schedules no package, so
    #: the run reaches its gate summary without a gate.
    REPLANNER = (
        "import os\n"
        "from pathlib import Path\n"
        "with open(os.environ['TEST_PLANNER_LOG'], 'a', encoding='utf-8') as log:\n"
        "    log.write(' '.join(sys.argv[1:]) + '\\n')\n"
        "assert command == 'select', sys.argv\n"
        "plan = {'packages': [], 'cells': [], 'change_inventory': {}}\n"
        "Path(args[args.index('--plan-out') + 1]).write_text(json.dumps(plan))\n"
        "print(json.dumps({'packages': [], 'full_scope': False,\n"
        "                  'change_class': 'package', 'full_scope_gates': []}))\n"
    )

    def stub(self, directory: Path, name: str, body: str) -> None:
        """A Bash launcher on PATH running `body` under the real interpreter."""
        (directory / f"{name}.stub.py").write_text(body, encoding="utf-8")
        path = directory / name
        path.write_text('#!/usr/bin/env bash\nexec "$TEST_REAL_PYTHON" "$0.stub.py" "$@"\n', encoding="utf-8")
        path.chmod(0o755)

    def run_recipe(
        self,
        prefix: bytes | None,
        fed: bool = True,
        prefix_count: int | None = None,
        python3_works: bool = False,
        selected: bool = True,
    ) -> dict:
        """Run `just ci-local` with a broken `python3` first on PATH.

        `prefix` is the args file's raw bytes (None: the variable is unset).
        `fed` runs the hook's reviewed-plan path; otherwise a real repository
        with one committed change takes the working-tree replan.
        """
        with tempfile.TemporaryDirectory(prefix="ci-local-python-") as temporary:
            root = Path(temporary).resolve()
            bin_dir = root / "bin"
            scripts = root / "scripts" / "ci"
            bin_dir.mkdir()
            scripts.mkdir(parents=True)
            shutil.copyfile(RECIPE, root / "ci-local.just")
            (root / "justfile").write_text(
                'red := ""\ngreen := ""\nreset := ""\nimport "ci-local.just"\n',
                encoding="utf-8",
            )
            shutil.copyfile(CONSTRAINTS, scripts / "constraints.py")
            (bin_dir / "python3").write_text(self.PYTHON3, encoding="utf-8")
            (bin_dir / "python3").chmod(0o755)
            self.stub(bin_dir, "sniff", (
                "import json, sys\n"
                "assert sys.argv[1:] == ['os', '--json'], sys.argv\n"
                "print(json.dumps({'os_type': 'MacOS', 'kernel': 'Darwin'}))\n"
            ))
            self.stub(bin_dir, "just", (
                "import json, os, sys\n"
                "assert sys.argv[1] in ('_lint', '_test', '_test_l2'), sys.argv\n"
                "with open(os.environ['TEST_CALL_LOG'], 'a', encoding='utf-8') as log:\n"
                "    log.write(json.dumps({'args': sys.argv[1:]}) + '\\n')\n"
            ))
            self.stub(bin_dir, "cargo", "raise SystemExit('Rust builds are forbidden in this test')\n")
            self.stub(bin_dir, "tmux", "raise SystemExit('tmux must only be detected, never started')\n")
            interpreter = root / "selected" / "python-selected"
            interpreter.parent.mkdir()
            interpreter.write_text(self.SELECTED, encoding="utf-8")
            interpreter.chmod(0o755)

            environment = clean_policy_environment()
            relocate_home(environment, root / "home")
            for key in (
                "BISCUIT_L2_THREADS", "BISCUIT_TEST_REQUIRED_BACKENDS", "BISCUIT_CI_SCOPE_OUT",
                "BISCUIT_CI_PLAN_OUT", "BISCUIT_CI_PLAN_IN", "BISCUIT_CI_REPORTS_OUT",
                "BISCUIT_CI_PYTHON", "BISCUIT_CI_PYTHON_ARGS_FILE", "TEST_PYTHON3_WORKS",
                "WEZTERM_UNIX_SOCKET", "KITTY_LISTEN_ON", "GIT_DIR", "GIT_WORK_TREE",
                "GIT_INDEX_FILE",
            ):
                environment.pop(key, None)
            environment.update({
                "PATH": str(bin_dir) + os.pathsep + environment.get("PATH", ""),
                "TEST_REAL_PYTHON": sys.executable,
                "TEST_CALL_LOG": str(root / "calls.jsonl"),
                "TEST_PLANNER_LOG": str(root / "planner.log"),
                "TEST_PYTHON3_LOG": str(root / "python3.log"),
                "TEST_SELECTED_LOG": str(root / "selected.log"),
                "TEST_PREFIX_COUNT": str(
                    prefix_count if prefix_count is not None else len(self.PREFIX)
                ),
            })
            if python3_works:
                environment["TEST_PYTHON3_WORKS"] = "1"
            if selected:
                environment["BISCUIT_CI_PYTHON"] = str(interpreter)
            if prefix is not None:
                (root / "python-args").write_bytes(prefix)
                environment["BISCUIT_CI_PYTHON_ARGS_FILE"] = str(root / "python-args")

            if fed:
                document = PlanFedRunTests.fed_plan(self, "pass")  # type: ignore[arg-type]
                (root / "plan.json").write_text(schema.canonical(document), encoding="utf-8")
                install_logged_planner(
                    root, environment, real_planner(enforced_by=REAL_PLANNER_ENFORCED_BY), refuse_selection=True
                )
                environment["BISCUIT_CI_PLAN_IN"] = str(root / "plan.json")
            else:
                shutil.copyfile(ROOT / "scripts" / "ci" / "diff_scope.py", scripts / "diff_scope.py")
                install_planner(root, environment, self.REPLANNER)
                (root / "lib.rs").write_text("pub fn kept() {}\n", encoding="utf-8")
                fixture_git(root, "init", "-q", "-b", "main")
                fixture_git(root, "add", "-A")
                fixture_git(root, "commit", "-q", "-m", "base")
                environment["CI_LOCAL_BASE"] = fixture_git(root, "rev-parse", "HEAD")
                (root / "lib.rs").write_text("pub fn kept() { let _ = 1; }\n", encoding="utf-8")
                fixture_git(root, "commit", "-q", "-am", "head")

            result = subprocess.run(
                [JUST, "--justfile", str(root / "justfile"), "ci-local"],
                cwd=root, env=environment, capture_output=True, text=True, timeout=60,
            )

            def lines(name: str) -> list[str]:
                path = root / name
                return path.read_text(encoding="utf-8").splitlines() if path.is_file() else []

            return {
                "result": result,
                "output": result.stdout + result.stderr,
                "python3": lines("python3.log"),
                "selected": [line.split("\t")[1:] for line in lines("selected.log")],
                "calls": [json.loads(line)["args"] for line in lines("calls.jsonl")],
                "planner": lines("planner.log"),
            }

    def assert_only_the_selected_interpreter_ran(self, run: dict, prefix: tuple[str, ...]) -> None:
        self.assertEqual(0, run["result"].returncode, run["output"])
        self.assertEqual([], run["python3"], "the broken `python3` must never be launched")
        self.assertTrue(run["selected"], run["output"])
        for argv in run["selected"]:
            self.assertEqual(list(prefix), argv[: len(prefix)], argv)
        scripts = {Path(argv[len(prefix)]).name for argv in run["selected"]}
        self.assertIn("constraints.py", scripts)
        self.assertFalse(set(RETIRED_SELF_TEST_SUITES) & scripts, "no CI suite runs unless a cell names it")
        # The planner is no Python helper: the launcher runs the binary itself.
        self.assertNotIn("ci-planner.sh", scripts)
        self.assertTrue(run["planner"], "the planner ran")

    def test_a_fed_plan_runs_every_helper_under_the_selected_interpreter(self) -> None:
        prefix = b"".join(argument.encode() + b"\0" for argument in self.PREFIX)
        run = self.run_recipe(prefix)
        self.assert_only_the_selected_interpreter_ran(run, self.PREFIX)
        # The run went through to its gates, and the planner only projected.
        self.assertIn(["_test", "beta", "--no-fail-fast", "--features", "beta-tests"], run["calls"])
        self.assertEqual(1, len(run["planner"]), run["planner"])
        self.assertTrue(run["planner"][0].startswith("project --plan "), run["planner"])

    def test_a_working_tree_replan_runs_every_helper_under_the_selected_interpreter(self) -> None:
        prefix = b"".join(argument.encode() + b"\0" for argument in self.PREFIX)
        run = self.run_recipe(prefix, fed=False)
        self.assert_only_the_selected_interpreter_ran(run, self.PREFIX)
        scripts = [Path(argv[len(self.PREFIX)]).name for argv in run["selected"]]
        self.assertIn("diff_scope.py", scripts)
        self.assertIn("Changed vs ", run["output"])

    def test_an_empty_args_file_adds_no_prefix(self) -> None:
        run = self.run_recipe(b"", prefix_count=0)
        self.assert_only_the_selected_interpreter_ran(run, ())

    def test_a_truncated_args_file_fails_and_runs_nothing(self) -> None:
        run = self.run_recipe(b"--selected prefix\0-3")
        self.assertNotEqual(0, run["result"].returncode, run["output"])
        self.assertIn("ci-local: BISCUIT_CI_PYTHON_ARGS_FILE", run["result"].stderr)
        self.assertIn("no terminating NUL", run["result"].stderr)
        self.assertEqual([], run["selected"])
        self.assertEqual([], run["python3"])
        self.assertEqual([], run["calls"])
        self.assertEqual([], run["planner"])

    def test_without_a_selection_the_helpers_run_under_python3(self) -> None:
        run = self.run_recipe(None, python3_works=True, selected=False)
        self.assertEqual(0, run["result"].returncode, run["output"])
        self.assertEqual([], run["selected"])
        launched = {Path(line.split(" ")[0]).name for line in run["python3"]}
        self.assertIn("constraints.py", launched)


#: `CI_WORKFLOW_UNDER_TEST=<path>` runs the step suites against another copy
#: of the workflow, so a new regression can be shown to fail on the pre-change
#: step (the same seam `PRE_PUSH_HOOK_UNDER_TEST` gives the hook suite).
WORKFLOW = Path(os.environ.get("CI_WORKFLOW_UNDER_TEST") or ROOT / ".github" / "workflows" / "ci.yml")
SCOPE_STEP = "Choose the tests to start"
#: A step `env:` value that is exactly one earlier step's output.
STEP_OUTPUT_REFERENCE = re.compile(r"\$\{\{ steps\.(?P<id>[A-Za-z0-9_-]+)\.outputs\.(?P<key>[A-Za-z0-9_-]+) \}\}")
# How the scope job gets a planner while main has no planner pin.
PLANNER_SETUP_STEPS = frozenset({"Look for main's planner pin", "Build the CI planner while main has no pin"})
#: The scope job's Release PR steps, which run only for a configured Release App.
RELEASE_PROBE_STEPS = frozenset({
    "Identify a possible Release PR",
    "Build the release comparison tools from main",
    "Verify the release comparison",
})
NULL_OID = "0" * 40


BASH_OVERRIDE = "BISCUIT_TEST_BASH"
# Prefixes that commonly hold a modern Bash *behind* the system one on PATH:
# Homebrew (Apple Silicon and Intel), distro `/usr/bin`, and Git for Windows.
WELL_KNOWN_BASH: tuple[str, ...] = (
    "/opt/homebrew/bin/bash",
    "/usr/local/bin/bash",
    "/usr/bin/bash",
    str(Path(os.environ.get("ProgramFiles", r"C:\Program Files")) / "Git" / "bin" / "bash.exe"),
)
STEP_BASH_REQUIREMENT = "Bash >= 4.4 (`mapfile -d`) and jq"


def bash_version(candidate: str) -> tuple[int, int] | None:
    probe = 'printf "%s %s" "${BASH_VERSINFO[0]}" "${BASH_VERSINFO[1]}"'
    try:
        result = subprocess.run(
            [candidate, "-c", probe], capture_output=True, text=True, timeout=10
        )
    except (OSError, subprocess.TimeoutExpired):
        return None
    if result.returncode != 0:
        return None
    parts = result.stdout.split()
    if len(parts) != 2 or not all(part.isdigit() for part in parts):
        return None
    return int(parts[0]), int(parts[1])


def bash_runs_the_scope_step(version: tuple[int, int]) -> bool:
    # The step's `mapfile -d ''` needs 4.4; macOS ships 3.2 as `/bin/bash`.
    major, minor = version
    return major >= 5 or (major == 4 and minor >= 4)


def bash_candidates(
    environment: Mapping[str, str], well_known: Sequence[str] = WELL_KNOWN_BASH
) -> list[str]:
    """Every place a Bash may live, in the order they are tried.

    `shutil.which` stops at the first PATH hit, which on macOS is whichever of
    the system 3.2 and a Homebrew 5.x the developer happened to put first —
    the exact PATH-ordering accident this resolver exists to remove.

    An override is the *only* candidate: falling through past an incompatible
    one to some other Bash would hide the misconfiguration it was set to fix.
    """
    override = environment.get(BASH_OVERRIDE)
    if override:
        return [override]
    names = ["bash"]
    if sys.platform == "win32":
        names = ["bash" + ext.lower() for ext in environment.get("PATHEXT", ".EXE").split(";") if ext]
    candidates: list[str] = []
    for entry in environment.get("PATH", "").split(os.pathsep):
        if entry:
            candidates.extend(str(Path(entry) / name) for name in names)
    candidates.extend(well_known)
    return list(dict.fromkeys(candidates))


def resolve_step_bash(
    environment: Mapping[str, str] | None = None,
    well_known: Sequence[str] = WELL_KNOWN_BASH,
) -> str | None:
    """The first Bash able to run the extracted scope step, as an absolute path, or None."""
    for candidate in bash_candidates(os.environ if environment is None else environment, well_known):
        if not Path(candidate).is_file():
            continue
        version = bash_version(candidate)
        if version is not None and bash_runs_the_scope_step(version):
            return str(Path(candidate).resolve())
    return None


STEP_BASH = resolve_step_bash()
#: The `mode` the validation job resolves each event to by default; a main
#: re-check (`recheck`) is a `workflow_dispatch` that names its mode.
EVENT_MODES = {"pull_request": "pull_request", "push": "push", "workflow_dispatch": "full"}
#: The scope source of a scoped request under `notes`, which certifies nothing.
UNCERTIFIED_SCOPE_SOURCE = "CI (post-merge plan, every environment in full: policy-uncertified)"
#: A real workspace source path, so a fixture commit touching it selects a
#: real package and the plan owns cells a validation receipt can satisfy.
SOURCE_FILE = "biscuit-hash/lib/src/lib.rs"
#: Three more paths in that same package, for the deletion-identity fixtures.
DELETED_FILE = "biscuit-hash/lib/src/gone.rs"
RENAMED_FROM = "biscuit-hash/lib/src/before.rs"
RENAMED_TO = "biscuit-hash/lib/src/after.rs"
#: The fixture repository's forge identity and integration branch, which the
#: planning context records.
REPOSITORY_ID = "1131837348"
INTEGRATION_REF = "refs/heads/main"


#: Variables a Git hook exports that would point a fixture's Git elsewhere.
GIT_LOCATION_VARIABLES = (
    "GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES", "GIT_COMMON_DIR",
)


def fixture_git(root: Path, *args: str, stdin: str | None = None) -> str:
    # Under a hook, an exported `GIT_DIR` or `GIT_INDEX_FILE` would aim an
    # index write at the workspace instead of `root`.
    environment = {key: value for key, value in os.environ.items() if key not in GIT_LOCATION_VARIABLES}
    return subprocess.run(
        ["git", "-c", "user.name=t", "-c", "user.email=t@example.invalid",
         "-c", "commit.gpgsign=false", *args],
        cwd=root, check=True, capture_output=True, text=True, input=stdin,
        env={**environment, "GIT_TERMINAL_PROMPT": "0"},
    ).stdout.strip()


def workspace_git(*args: str, index: Path | None = None, stdin: str | None = None) -> str:
    environment = {key: value for key, value in os.environ.items() if key not in GIT_LOCATION_VARIABLES}
    environment.update({
        "GIT_TERMINAL_PROMPT": "0",
        "GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@example.invalid",
        "GIT_COMMITTER_NAME": "t", "GIT_COMMITTER_EMAIL": "t@example.invalid",
    })
    if index is not None:
        environment["GIT_INDEX_FILE"] = str(index)
    return subprocess.run(
        ["git", "-C", str(ROOT), *args], check=True, capture_output=True, text=True,
        input=stdin, env=environment,
    ).stdout.strip()


_WORKSPACE_SNAPSHOT: list[str] = []


def workspace_snapshot() -> str:
    """The tree of the workspace's working state: every tracked and
    nonignored untracked file as it is on disk, written to the workspace's
    object database once per process.

    The fixture commits start from it rather than from `HEAD`'s tree so the
    scope step plans the policy, manifests, and scripts the developer is
    about to commit, which are also the scripts its trampolines run. It goes
    through a copy of the workspace's index so only files whose stat changed
    are hashed; the real index is untouched.
    """
    if not _WORKSPACE_SNAPSHOT:
        with tempfile.TemporaryDirectory(prefix="ci-scope-snapshot-") as temporary:
            index = Path(temporary) / "index"
            real_index = Path(workspace_git("rev-parse", "--path-format=absolute", "--git-path", "index"))
            if real_index.is_file():
                shutil.copyfile(real_index, index)
            workspace_git("add", "-A", index=index)
            _WORKSPACE_SNAPSHOT.append(workspace_git("write-tree", index=index))
    return _WORKSPACE_SNAPSHOT[0]


def workspace_commit(parent: str | None, edits: Mapping[str, str | None], message: str) -> str:
    """A commit in the workspace's own object database: `parent`'s tree (the
    `workspace_snapshot` tree when None) with `edits` applied, each a path's
    new text or None to remove it.

    The planner reads the head's tree and the committed diff from `--repo`'s
    object database, so the scope step's commits must exist there. Nothing
    else of the workspace changes: no ref, index, or working-tree file. The
    unreferenced objects are Git's to prune.
    """
    with tempfile.TemporaryDirectory(prefix="ci-scope-index-") as temporary:
        index = Path(temporary) / "index"
        workspace_git("read-tree", f"{parent}^{{tree}}" if parent else workspace_snapshot(), index=index)
        for path, text in edits.items():
            if text is None:
                workspace_git("update-index", "--force-remove", "--", path, index=index)
            else:
                blob = workspace_git("hash-object", "-w", "--stdin", stdin=text)
                workspace_git("update-index", "--add", "--cacheinfo", f"100644,{blob},{path}", index=index)
        tree = workspace_git("write-tree", index=index)
    parents = ["-p", parent] if parent else ["-p", workspace_git("rev-parse", "HEAD")]
    return workspace_git("commit-tree", tree, *parents, "-m", message)


def fixture_repository(root: Path) -> None:
    """An empty repository at `root` that reads the workspace's objects, so
    the step's diff, notes, and verifier see the `workspace_commit`s."""
    fixture_git(root, "init", "-q", "-b", "main")
    objects = Path(workspace_git("rev-parse", "--path-format=absolute", "--git-common-dir")) / "objects"
    (root / ".git" / "objects" / "info" / "alternates").write_text(f"{objects}\n", encoding="utf-8")


#: Blobs at least this large stay out of `HostedCheckout`'s working tree.
#: They are images, recordings, and captured galleries that planning never
#: reads, and they are over half the tree's bytes.
CHECKOUT_BLOB_LIMIT = 1_000_000


class HostedCheckout:
    """The checkout the hosted scope job plans in (`--repo
    "$GITHUB_WORKSPACE"`): `actions/checkout` of the head, detached, with the
    index of the head's tree and its files on disk.

    The planner treats a checkout that is not the clean committed tree of
    `--head` as a worktree preview and shares nothing
    (`ci-planner/docs/plan-reuse.md`), so the step cannot plan in the
    workspace itself, whose `HEAD` is never a fixture head. One checkout
    serves a whole test class: materializing the tree costs seconds, and a
    two-way `read-tree` to the next head rewrites only the paths the
    commits edit. The blobs over `CHECKOUT_BLOB_LIMIT` stay unmaterialized
    as skip-worktree entries, as in a sparse checkout, which Git status,
    and so the planner, reads as unchanged.
    """

    def __init__(self, root: Path) -> None:
        self.root = root
        fixture_repository(root)
        snapshot = workspace_commit(None, {}, "hosted checkout")
        fixture_git(root, "read-tree", snapshot)
        large = "".join(
            line.split("\t", 1)[1] + "\0"
            for line in workspace_git("ls-tree", "-r", "-l", "-z", snapshot).split("\0")
            if line and line.split()[3] != "-" and int(line.split()[3]) >= CHECKOUT_BLOB_LIMIT
        )
        fixture_git(root, "update-index", "-z", "--skip-worktree", "--stdin", stdin=large)
        # Materialized here, once, so no single test pays for it.
        fixture_git(root, "checkout-index", "--all", "--index")
        # Rewritten after every file is on disk, so no entry is racily clean
        # and no planner status walk rehashes the tree.
        fixture_git(root, "update-index", "-q", "--really-refresh")
        fixture_git(root, "update-ref", "--no-deref", "HEAD", snapshot)

    def check_out(self, head: str) -> None:
        # Refuses, rather than overwrites, a tracked file the steps changed.
        fixture_git(self.root, "read-tree", "-m", "-u", "HEAD", head)
        fixture_git(self.root, "update-ref", "--no-deref", "HEAD", head)

    def assert_clean(self) -> None:
        """Nothing the steps ran wrote into the checkout, which would make
        the next test's request a worktree preview. Checked once, when the
        class is done, since a status walk costs as much as a planner call;
        a changed tracked file already fails the next `check_out`."""
        status = fixture_git(self.root, "status", "--porcelain", "--untracked-files=all")
        if status:
            raise AssertionError(f"the steps wrote into the hosted checkout:\n{status}")


PLANNER_CALL = "ci-planner "
RUSTUP_CALL = "rustup "


class StepRun:
    """One execution of the scope job's `run:` steps through the scope step.

    `result` is the scope step's own process. `calls` is the shared tool log
    in invocation order — every planner and `rustup` call any step made —
    with `planner_calls` and `rustup_calls` the two projections of it.
    `evidence_calls` is every `local_evidence.py` invocation's arguments.
    `blocking_evidence` is the list the step handed the overlay, or `None`
    when it wrote none. `pristine` is the selection `resolve` wrote, before
    any overlay, and `projection` the real planner's projection of the plan
    the step finally wrote.
    """

    def __init__(self, root: Path, result: subprocess.CompletedProcess, output: Path, summary: Path,
                 call_log: Path, planner: Path) -> None:
        self.result = result
        self.summary = summary.read_text(encoding="utf-8")
        self.calls = call_log.read_text(encoding="utf-8").splitlines() if call_log.is_file() else []
        self.planner_calls = [call[len(PLANNER_CALL):] for call in self.calls if call.startswith(PLANNER_CALL)]
        self.rustup_calls = [call for call in self.calls if call.startswith(RUSTUP_CALL)]
        evidence_log = root / "evidence-calls.log"
        self.evidence_calls = (
            evidence_log.read_text(encoding="utf-8").splitlines() if evidence_log.is_file() else []
        )
        blocking_path = root / "blocking-evidence.json"
        self.blocking_evidence = (
            json.loads(blocking_path.read_text(encoding="utf-8")) if blocking_path.is_file() else None
        )
        self.outputs = dict(
            line.split("=", 1)
            for line in output.read_text(encoding="utf-8").splitlines()
            if "=" in line
        )
        plan_path = root / "resolved-plan.json"
        self.plan_bytes = plan_path.read_text(encoding="utf-8") if plan_path.is_file() else ""
        self.plan = json.loads(self.plan_bytes) if self.plan_bytes else {}
        pristine_path = root / "pristine-copy.json"
        self.pristine = pristine_path.read_text(encoding="utf-8") if pristine_path.is_file() else ""
        scope_path = root / "scope.json"
        self.scope = json.loads(scope_path.read_text(encoding="utf-8")) if scope_path.is_file() else {}
        self.projection = (
            json.loads(subprocess.run(
                [str(planner), "project", "--plan", str(plan_path)],
                capture_output=True, text=True, check=True,
            ).stdout)
            if self.plan_bytes else {}
        )

    def summary_row(self, field: str) -> str:
        for line in self.summary.splitlines():
            if line.startswith(f"| {field} |"):
                return line.split("|")[2].strip()
        return ""

    def scope_source(self) -> str:
        return self.summary_row("scope source")

    def subcommand_calls(self, subcommand: str) -> list[str]:
        return [call for call in self.planner_calls if call.split(" ", 1)[0] == subcommand]


#: The evidence client's stand-in under `r2`: it answers each command with the
#: document `TEST_BUCKET` holds for it, and logs the call beside the verifier's.
BUCKET_CLIENT = """
import json, os, sys
args = sys.argv[1:]
command = " ".join(args[:2]) if args[:1] in (["plan"], ["open-work"]) else args[0]
with open(os.environ["TEST_EVIDENCE_LOG"], "a", encoding="utf-8") as log:
    log.write(" ".join(["evidence-client", *args]) + "\\n")
answer = json.load(open(os.environ["TEST_BUCKET"], encoding="utf-8")).get(command)
if answer is None:
    sys.exit(f"evidence-client: missing: {command}: run `just store-list`")
if "--out" in args:
    json.dump(answer, open(args[args.index("--out") + 1], "w", encoding="utf-8"))
else:
    print(json.dumps(answer))
"""

#: The pinned planner's stand-in: the REAL planner behind a logging wrapper.
#: It records every call but the launcher-free `compatibility` probe, keeps a
#: copy of the selection `resolve` wrote, and carries the overlay fault
#: `run_step` arms, which fires on `apply` alone. `TEST_PLANNER_REFUSES` names a
#: subcommand that exits 2: always, or with `:proof` only when it is given the
#: whole-run proof, as a pinned planner that predates one of its options does.
SCOPE_PLANNER_TRAMPOLINE = (
    "import os, shutil, subprocess, sys\n"
    "args = sys.argv[1:]\n"
    "if args[:1] != ['compatibility'] and os.environ.get('TEST_CALL_LOG'):\n"
    "    with open(os.environ['TEST_CALL_LOG'], 'a', encoding='utf-8') as log:\n"
    f"        log.write({PLANNER_CALL!r} + ' '.join(args) + '\\n')\n"
    "if os.environ.get('TEST_OVERLAY_FAILURE') and args[:1] == ['apply']:\n"
    "    out = args[args.index('--plan-out') + 1]\n"
    "    open(out, 'w', encoding='utf-8').write('{\"corrupt\": true}')\n"
    "    sys.exit(7)\n"
    "refused, _, only = os.environ.get('TEST_PLANNER_REFUSES', '').partition(':')\n"
    "if refused and args[:1] == [refused] and (not only or '--proven-event' in args):\n"
    "    sys.exit(2)\n"
    "code = subprocess.run([os.environ['TEST_REAL_PLANNER'], *args], check=False).returncode\n"
    "if code == 0 and args[:1] == ['resolve']:\n"
    "    shutil.copyfile(args[args.index('--plan-out') + 1], 'pristine-copy.json')\n"
    "sys.exit(code)\n"
)


class WorkflowScopeStepTests(unittest.TestCase):
    """The scope job's shell, run for real against every event shape it handles.

    Every `run:` step of the job through the scope step executes, in order,
    one shell each as GitHub runs them, so a toolchain step placed ahead of
    the selection is seen. The REAL `ci-planner` runs (as the pinned one,
    `BISCUIT_CI_PLANNER`, behind a logging trampoline) and so does the real
    evidence verifier (through a trampoline in the temp cwd, since the step
    spells it as a cwd-relative path); `rustup` is a counting stub first on
    PATH, since the toolchain must not be materialized by a test.

    The fixture's three commits — `root`, `base`, `head` — are the
    workspace's working state (`workspace_snapshot`) with one edit each,
    written to its object database with no ref (`workspace_commit`), once
    per process for each seed, since the objects are immutable; the
    fixture repository the step runs in reads those objects. The planner's
    `--repo` is `GITHUB_WORKSPACE`, a clean checkout of the head
    (`HostedCheckout`), as `actions/checkout` leaves it, since a checkout
    that departs from the head is a worktree preview that shares nothing. A
    pull request diffs `base..head`; a full dispatch and a scoped request
    (push, re-check) diff nothing.

    A run of the step over the full checkout costs seconds, so each test
    makes at most one. Tests that read the same evidence-free scoped request
    share one memoized run (`scoped_run`); the push baseline the re-check
    comparison needs is made in class setup.

    The step runs under the Bash that `resolve_step_bash` found, never a bare
    `bash` from PATH; `BISCUIT_TEST_BASH` names one explicitly and is then the
    only one considered.
    """

    @classmethod
    def setUpClass(cls) -> None:
        # A developer host may lack a modern Bash, and skipping there is
        # honest. The hosted `ci-tooling` job is the only place these contracts
        # are guaranteed to execute, so a skip there would be a green cell that
        # verified nothing — which is what BISCUIT_REQUIRE_BASH rules out.
        require_tools(
            "bash",
            "jq",
            enforced_by=CI_TOOLING,
            detail=(
                f"This class needs {STEP_BASH_REQUIREMENT}; set {BASH_OVERRIDE} to "
                f"point at one (tried: {', '.join(bash_candidates(os.environ))})."
            ),
            locate=lambda tool: STEP_BASH if tool == "bash" else shutil.which(tool),
        )
        cls.planner = real_planner(enforced_by=REAL_PLANNER_ENFORCED_BY)
        workspace = Path(tempfile.mkdtemp(prefix="ci-scope-checkout-")).resolve()
        cls.addClassCleanup(shutil.rmtree, workspace, ignore_errors=True)
        cls.checkout = HostedCheckout(workspace)
        cls.addClassCleanup(cls.checkout.assert_clean)
        steps = job_run_steps(WORKFLOW, "scope")
        names = [step.name for step in steps]
        if SCOPE_STEP not in names:
            raise AssertionError(f"the scope job has no {SCOPE_STEP!r} run step")
        missing = sorted((RELEASE_PROBE_STEPS | PLANNER_SETUP_STEPS) - set(names))
        if missing:
            raise AssertionError(f"the scope job has no {missing!r} run step")
        # The reader keeps no `if:`. With no Release App configured the probe
        # reports no Release PR and the two steps behind it are skipped, so a
        # fixture run omits all three as such a run does.
        # The planner setup is omitted too: `run_step` exports the planner it
        # would leave, and the source build needs a full checkout.
        cls.steps = [
            step for step in steps[: names.index(SCOPE_STEP) + 1]
            if step.name not in RELEASE_PROBE_STEPS | PLANNER_SETUP_STEPS
        ]
        cls.scoped_runs = {}
        cls.receipt_plans = {}
        # The re-check comparison needs the push as well as its own run, and
        # two runs exceed one test's budget.
        cls().scoped_run("push")

    def scoped_run(self, event: str, *, mode: str | None = None) -> StepRun:
        """`run_step(event, mode=mode)` with no evidence,
        made once per class and handed to each caller as its own copy.

        A failed run is kept and raised to every test that asks for it, so
        a run that failed once is never retried into a pass.
        """
        key = (event, mode or EVENT_MODES[event])
        if key not in self.scoped_runs:
            try:
                self.scoped_runs[key] = self.run_step(event, mode=mode)
            except Exception as error:  # noqa: BLE001 - re-raised to each caller below
                self.scoped_runs[key] = error
        run = self.scoped_runs[key]
        if isinstance(run, Exception):
            raise run
        return copy.deepcopy(run)

    def run_step(
        self,
        event: str,
        *,
        mode: str | None = None,
        validation_receipt: bool = False,
        evidence: Sequence[dict] | None = None,
        expect_failure: bool = False,
        verifier_failure: str | None = None,
        overlay_failure: bool = False,
        all_environments: bool = False,
        seed=None,
        authority: str | None = "notes",
        proof: str | None = None,
        planner_refuses: str | None = None,
        bucket: Callable[[str, str], dict] | None = None,
    ) -> StepRun:
        """The job's run steps through the scope step, for one event, over a
        fresh fixture repository.

        `mode` is the validation job's `mode` output (`MODE`); it defaults to
        the one the event resolves to (`pull_request`, `push`, and `full` for a
        `workflow_dispatch`), so a main re-check is `workflow_dispatch` with
        `mode="recheck"`.

        `seed() -> (first, base, head)` writes the commits; the default is
        `seed_commits`, and every receipt fixture depends on the paths it
        commits, so a test needing other history supplies its own.

        `validation_receipt` publishes a complete passing macOS L1 receipt for
        the source package so the accepted-cells path is exercised, and
        `evidence` publishes one receipt per entry with
        `publish_validation_receipt`'s keyword arguments (environment,
        outcome, mutate).

        `verifier_failure` breaks only `local_evidence.py verify` (the
        trampoline's other subcommands stay real): a digit string is the exit
        code it dies with, `"garbage"` prints a non-JSON line and exits 0.
        `overlay_failure` breaks only the planner's `apply`: it clobbers the
        `--plan-out` target and exits 7, so a step that let the overlay write
        straight into `resolved-plan.json` would hand the fan-out a corrupt
        plan. `all_environments` is the `ci:all-os` label on the pull request
        (`ALL_ENVIRONMENTS`, `true` or `false` as GitHub renders it).
        `authority` is the validation job's `authority` output (`AUTHORITY`);
        `notes` is what an unconfigured repository reads, and `None` leaves it
        unset, as when that reading never ran.
        `proof` is the `reuse` step's `proof` output. `planner_refuses` is the
        trampoline's `TEST_PLANNER_REFUSES`.
        `bucket(base, head)` gives what the stub `evidence-client` answers
        from under the `r2` authority: `{command: document}`, where a command
        with none fails as the real client does for an absent object.
        """
        with tempfile.TemporaryDirectory(prefix="ci-scope-step-") as temporary:
            root = Path(temporary).resolve()
            fixture_repository(root)
            first, base, head = (seed or self.seed_commits)()
            self.checkout.check_out(head)
            scripts = root / "scripts" / "ci"
            scripts.mkdir(parents=True)
            # The diff parser is a real file, not a trampoline: it is the
            # boundary under test here, so the step must run the shipped one.
            shutil.copyfile(
                ROOT / "scripts" / "ci" / "diff_scope.py", scripts / "diff_scope.py"
            )
            for script in ("plan-generation.sh", "start-list.sh"):
                shutil.copyfile(ROOT / "scripts" / "ci" / script, scripts / script)
            call_log = root / "tool-calls.log"
            # The activation step's launcher, unchanged: for `notes` and
            # `paused` it decides `legacy` without launching a client.
            (scripts / "evidence_client.py").write_text(
                "import runpy\n"
                f"runpy.run_path({str(ROOT / 'scripts' / 'ci' / 'evidence_client.py')!r}, run_name='__main__')\n",
                encoding="utf-8",
            )
            # The verifier trampoline logs every invocation and carries an
            # evidence-processing fault, armed by `run_step`, that fires on
            # exactly one subcommand.
            (scripts / "local_evidence.py").write_text(
                "import runpy\n"
                "import os, sys\n"
                "if os.environ.get('TEST_EVIDENCE_LOG'):\n"
                "    with open(os.environ['TEST_EVIDENCE_LOG'], 'a', encoding='utf-8') as log:\n"
                "        log.write(' '.join(sys.argv[1:]) + '\\n')\n"
                "mode = os.environ.get('TEST_VERIFIER_FAILURE')\n"
                "if mode and sys.argv[1:2] == ['verify']:\n"
                "    if mode == 'garbage':\n"
                "        print('not json {')\n"
                "        sys.exit(0)\n"
                "    sys.exit(int(mode))\n"
                f"runpy.run_path({str(ROOT / 'scripts' / 'ci' / 'local_evidence.py')!r}, run_name='__main__')\n",
                encoding="utf-8",
            )
            (root / "planner-trampoline.py").write_text(SCOPE_PLANNER_TRAMPOLINE, encoding="utf-8")
            pinned = root / "planner-trampoline"
            pinned.write_text(f'#!/usr/bin/env bash\nexec "{sys.executable}" "$0.py" "$@"\n', encoding="utf-8")
            pinned.chmod(0o755)
            shutil.copyfile(ROOT / "rust-toolchain.toml", root / "rust-toolchain.toml")
            # The toolchain invocation counter. A real `rustup show` would
            # install the pinned toolchain on a bare host, which is exactly
            # the cost a reused selection must never pay, so the stub records
            # the call and does nothing else.
            stubs = root / "bin"
            stubs.mkdir()
            rustup = stubs / "rustup"
            rustup.write_text(
                "#!/bin/sh\n"
                f"printf '%s%s\\n' {RUSTUP_CALL!r} \"$*\" >> \"$TEST_CALL_LOG\"\n",
                encoding="utf-8",
            )
            rustup.chmod(0o755)
            client = stubs / "evidence-client"
            client.write_text(f'#!/usr/bin/env bash\nexec "{sys.executable}" "$0.py" "$@"\n', encoding="utf-8")
            client.chmod(0o755)
            (stubs / "evidence-client.py").write_text(BUCKET_CLIENT, encoding="utf-8")
            (root / "bucket.json").write_text(
                json.dumps(bucket(base, head) if bucket else {}), encoding="utf-8")
            if bucket:
                # The push path fetches the pull requests' heads.
                fixture_git(root, "remote", "add", "origin", str(root))
            for receipt in ([{}] if validation_receipt else []) + list(evidence or []):
                self.publish_validation_receipt(root, base, head, **receipt)
            output = root / "github-output"
            summary = root / "github-step-summary"
            output.touch()
            summary.touch()

            environment = clean_policy_environment()
            for key in GIT_LOCATION_VARIABLES:
                environment.pop(key, None)
            environment.update(
                {
                    "PATH": os.pathsep.join([str(stubs), environment.get("PATH", "")]),
                    "GITHUB_OUTPUT": str(output),
                    "GITHUB_STEP_SUMMARY": str(summary),
                    # Actions always sets it; the verifier names it as the
                    # repository whose hosted artifacts back an observation.
                    "GITHUB_REPOSITORY": "owner/repo",
                    "GITHUB_REPOSITORY_ID": REPOSITORY_ID,
                    "INTEGRATION_REF": INTEGRATION_REF,
                    # Actions sets it too; a scoped request names its plan
                    # artifacts after it.
                    "GITHUB_RUN_ATTEMPT": "1",
                    "TEST_CALL_LOG": str(call_log),
                    "TEST_EVIDENCE_LOG": str(root / "evidence-calls.log"),
                    "TEST_REAL_PLANNER": str(self.planner),
                    # What the job's setup action exports.
                    "BISCUIT_CI_PLANNER": str(pinned),
                    "BISCUIT_EVIDENCE_CLIENT": str(client),
                    "TEST_BUCKET": str(root / "bucket.json"),
                    "EVENT_NAME": event,
                    # The planner reads workspace metadata, CI policy, and the
                    # commits from `--repo`, a clean checkout of the head; the
                    # fixture, the steps' working directory, holds the refs,
                    # notes, trampolines, and scratch output.
                    "GITHUB_WORKSPACE": str(self.checkout.root),
                    "RUNNER_TEMP": str(root),
                    # A manual run defaults to the explicit full dispatch.
                    "MODE": mode or EVENT_MODES[event],
                    # The PR fields are empty outside a pull request.
                    "PUSH_HEAD": head,
                    "PR_BASE": base if event == "pull_request" else "",
                    "PR_HEAD": head if event == "pull_request" else "",
                    "PR_NUMBER": "7" if event == "pull_request" else "",
                    "ALL_ENVIRONMENTS": "true" if all_environments else "false",
                }
            )
            if authority is not None:
                environment["AUTHORITY"] = authority
            if verifier_failure is not None:
                environment["TEST_VERIFIER_FAILURE"] = verifier_failure
            if overlay_failure:
                environment["TEST_OVERLAY_FAILURE"] = "1"
            if proof is not None:
                environment["PULL_REQUEST_PROOF"] = proof
            if planner_refuses is not None:
                environment["TEST_PLANNER_REFUSES"] = planner_refuses
            # One shell per step, as GitHub runs them; a failing step ends
            # the job unless it is `continue-on-error` (the notes fetch is,
            # and fails here because the fixture has no `origin`).
            # Each step's `$GITHUB_OUTPUT` lines, by step id: a later step's
            # `${{ steps.<id>.outputs.<key> }}` env entry reads them, and an
            # output a step never wrote renders empty, as Actions does.
            outputs: dict[str, dict[str, str]] = {}
            staged = self.scratch_paths(root)
            for index, step in enumerate(self.steps):
                step_environment = dict(environment)
                for name, value in step.env.items():
                    reference = STEP_OUTPUT_REFERENCE.fullmatch(value)
                    if reference:
                        step_environment[name] = outputs.get(reference["id"], {}).get(reference["key"], "")
                written = output.read_text(encoding="utf-8")
                # From a file, as GitHub runs a step: on Windows a `-c`
                # argument goes through the command line, where MSYS and
                # Cygwin re-split the script at its nested quotes and bash
                # runs only the first fragment.
                script = root / f"step-{index}.sh"
                script.write_text(step.script, encoding="utf-8", newline="\n")
                result = subprocess.run(
                    [STEP_BASH, script.as_posix()],
                    cwd=root,
                    env=step_environment,
                    capture_output=True,
                    text=True,
                    timeout=120,
                )
                if step.id:
                    for line in output.read_text(encoding="utf-8")[len(written):].splitlines():
                        key, separator, value = line.partition("=")
                        if separator:
                            outputs.setdefault(step.id, {})[key] = value
                if result.returncode != 0 and not step.continue_on_error:
                    break
            self.assert_scratch_is_no_planning_input(head, self.scratch_paths(root) - staged)
            run = StepRun(root, result, output, summary, call_log, self.planner)
            if expect_failure:
                self.assertNotEqual(0, result.returncode, result.stdout + result.stderr)
                return run
            self.assertEqual(0, result.returncode, result.stdout + result.stderr)
            self.assertEqual([], schema.validate_resolved_plan(run.plan))
            self.assertEqual(head, run.plan["head"])
            return run

    #: What the harness itself writes beside the steps' output: the step
    #: scripts, the tool logs, and the trampoline's copy of the selection.
    HARNESS_SCRATCH = re.compile(r"step-\d+\.sh|tool-calls\.log|evidence-calls\.log|pristine-copy\.json")

    @staticmethod
    def scratch_paths(root: Path) -> set[str]:
        return {
            path.relative_to(root).as_posix()
            for path in root.rglob("*")
            if path.is_file() and path.relative_to(root).parts[0] != ".git"
        }

    def assert_scratch_is_no_planning_input(self, head: str, written: set[str]) -> None:
        """On a hosted runner the steps' working directory IS the checkout,
        so a file they write under a top-level name the head's tree has (or
        under `.cargo/`) that Git does not ignore would make every hosted
        request a worktree preview. Here the two directories are apart, so
        the rule is checked on what the steps wrote."""
        tops = set(fixture_git(self.checkout.root, "ls-tree", "--name-only", head).splitlines()) | {".cargo"}
        guarded = sorted(
            path for path in written
            if path.split("/", 1)[0] in tops and not self.HARNESS_SCRATCH.fullmatch(path)
        )
        if not guarded:
            return
        # Exit 1 is "nothing ignored", which `fixture_git` would raise on.
        ignored = subprocess.run(
            ["git", "check-ignore", "--no-index", "--stdin"], cwd=self.checkout.root,
            input="\n".join(guarded) + "\n", capture_output=True, text=True, check=False,
            env={key: value for key, value in os.environ.items() if key not in GIT_LOCATION_VARIABLES},
        ).stdout.splitlines()
        self.assertEqual([], sorted(set(guarded) - set(ignored)), "scratch a hosted checkout would carry as a change")

    @staticmethod
    @functools.cache
    def seed_commits() -> tuple[str, str, str]:
        # `base..head` changes only Rust source. A changed non-source file
        # makes every planner run scan the whole workspace for its readers,
        # which no test of this step is about.
        first = workspace_commit(None, {"README.md": "zero\n"}, "first")
        base = workspace_commit(first, {"README.md": "one\n"}, "base")
        head = workspace_commit(base, {SOURCE_FILE: "pub fn fixture() {}\n"}, "head")
        return first, base, head

    @staticmethod
    @functools.cache
    def seed_deletion_and_rename() -> tuple[str, str, str]:
        """`base..head` deletes one Rust file and renames another.

        The two shapes the boundary must keep apart. A deletion has to reach
        the planner declared as one; a rename's SOURCE has to reach it as
        nothing at all, because a changed path that does not exist and was
        never reported deleted is precisely the ambiguity `--deleted` removes.
        """
        first = workspace_commit(None, {"README.md": "zero\n"}, "first")
        base = workspace_commit(first, {
            SOURCE_FILE: "pub fn fixture() {}\n",
            DELETED_FILE: "pub fn gone() {}\n",
            RENAMED_FROM: "pub fn moved() {}\n",
        }, "base")
        head = workspace_commit(base, {
            SOURCE_FILE: "pub fn fixture() { let _ = 1; }\n",
            DELETED_FILE: None,
            RENAMED_FROM: None,
            RENAMED_TO: "pub fn moved() {}\n",
        }, "head")
        return first, base, head

    # -- receipts ------------------------------------------------------------

    @staticmethod
    def tool(root: Path, name: str, *args: str) -> str:
        result = subprocess.run(
            [sys.executable, str(root / "scripts" / "ci" / name), *args],
            cwd=root, capture_output=True, text=True, check=False,
            env={**os.environ, "GIT_TERMINAL_PROMPT": "0"},
        )
        if result.returncode != 0:
            raise AssertionError(f"{name} {' '.join(args)} failed: {result.stderr}")
        return result.stdout

    def planned_plan(self, root: Path, base: str, head: str) -> dict:
        """The real planner's plan for the fixture's `base..head`, selected
        once per class for each pair (a selection over the workspace costs
        as much as a step's), and returned as the caller's own copy."""
        if (base, head) not in self.receipt_plans:
            subprocess.run(
                [str(self.planner), "select", "--repo", str(ROOT), "--plan-out", "receipt-plan.json",
                 "--base", base, "--head", head, "--", SOURCE_FILE],
                cwd=root, capture_output=True, text=True, check=True,
            )
            self.receipt_plans[(base, head)] = (root / "receipt-plan.json").read_text(encoding="utf-8")
        return json.loads(self.receipt_plans[(base, head)])

    def publish_validation_receipt(
        self,
        root: Path,
        base: str,
        head: str,
        environment: str = "macos-latest",
        outcome: str = "pass",
        mutate=None,
    ) -> None:
        """A complete L1 receipt for the source package on `head`, under
        `refs/notes/ci-local/<environment>`.

        A failing outcome names its failing test, since a failure the report
        cannot attribute is recorded `partial` and reused by nothing.
        `mutate(document)` edits the recorded receipt before it is attached,
        for notes the verifier must refuse.
        """
        plan = self.planned_plan(root, base, head)
        (root / "validation-plan.json").write_text(schema.canonical(plan), encoding="utf-8")
        stage_root = root / "stage" / environment
        stage = stage_root / "L1"
        stage.mkdir(parents=True)
        failures = 0 if outcome == "pass" else 1
        case = (
            '<testcase classname="biscuit-hash" name="one"/>' if outcome == "pass"
            else '<testcase classname="biscuit-hash" name="one"><failure message="boom"/></testcase>'
        )
        (stage / "biscuit-hash.xml").write_text(
            f'<?xml version="1.0"?><testsuites><testsuite name="biscuit-hash" tests="1" '
            f'failures="{failures}" errors="0" skipped="0">{case}</testsuite></testsuites>',
            encoding="utf-8",
        )
        (stage_root / "manifest.jsonl").write_text(
            json.dumps({"tier": "L1", "package": "biscuit-hash", "xml": "L1/biscuit-hash.xml",
                        "exit_code": failures, "environment": environment, "duration_s": 1,
                        "report_present": True}) + "\n",
            encoding="utf-8",
        )
        receipt = self.tool(
            root, "local_evidence.py", "record-cells", "--plan", "validation-plan.json",
            "--stage", str(stage_root), "--base", base, "--head", head,
            "--environment", environment, "--report-dir", str(stage_root),
        ).strip()
        if mutate is not None:
            document = json.loads(receipt)
            mutate(document)
            receipt = schema.canonical(document)
        fixture_git(root, "notes", "--ref", f"refs/notes/ci-local/{environment}", "add", "-f", "-m", receipt, head)

    # -- event shapes --------------------------------------------------------

    def test_a_manual_run_reaches_the_planner_with_full_scope(self) -> None:
        run = self.run_step("workflow_dispatch")
        self.assertEqual("true", run.outputs["full_scope"])
        self.assertEqual(NULL_OID, run.plan["base"])
        # Selection reads `cargo metadata`, so the manual path still sets up
        # the toolchain, and says it ran no verifier rather than `none`.
        self.assertEqual(["rustup show"], run.rustup_calls)
        self.assertEqual("n/a (workflow_dispatch runs no verifier)", run.summary_row("validation environments"))
        self.assertEqual("CI (full dispatch)", run.scope_source())

    def test_a_pull_request_diffs_its_base_and_head(self) -> None:
        run = self.run_step("pull_request")
        self.assertEqual("false", run.outputs["full_scope"])
        self.assertNotEqual(NULL_OID, run.plan["base"])
        self.assertEqual("CI (pull request diff)", run.scope_source())

    def test_the_context_and_the_selection_share_one_request(self) -> None:
        # `resolve` rebuilds the context from its own flags and refuses a
        # context file that differs, so both must be handed the same request.
        run = self.run_step("pull_request")
        (context,) = run.subcommand_calls("context")
        (resolve,) = run.subcommand_calls("resolve")
        for call in (context, resolve):
            arguments = call.split()
            self.assertEqual(REPOSITORY_ID, arguments[arguments.index("--repository-id") + 1], call)
            self.assertEqual(INTEGRATION_REF, arguments[arguments.index("--integration-ref") + 1], call)
            self.assertEqual(str(self.checkout.root), arguments[arguments.index("--repo") + 1], call)
        self.assertEqual(
            context.split("--repository-id", 1)[1],
            resolve.split("--repository-id", 1)[1],
            "the request after the command's own options is the same",
        )

    def assert_uncertified_scoped_plan(self, run: StepRun) -> None:
        """A scoped request planned as `push` through the anchored path, every
        environment in full because the authority certifies no anchors: no
        diff and no file list."""
        self.assertEqual(UNCERTIFIED_SCOPE_SOURCE, run.scope_source())
        self.assertEqual(NULL_OID, run.plan["base"])
        self.assertEqual("push", run.plan["event"])
        selection = run.subcommand_calls("resolve")
        self.assertEqual(1, len(selection), run.planner_calls)
        arguments = selection[0].split()
        self.assertEqual("push", arguments[arguments.index("--event") + 1], selection[0])
        self.assertEqual(
            "policy-uncertified",
            arguments[arguments.index("--full-recovery-anchors") + 1],
            selection[0],
        )
        self.assertEqual(NULL_OID, arguments[arguments.index("--base") + 1], selection[0])
        self.assertNotIn("--anchors", arguments)
        self.assertNotIn("--deleted", arguments)
        self.assertNotIn("--", arguments, "a scoped plan carries no file list")

    # Nothing under `notes` certifies what main already proved, so the push
    # plans each of its environments in full, with the coded reason.

    def test_a_scoped_push_plans_every_push_environment_without_a_diff_under_notes(self) -> None:
        run = self.scoped_run("push")
        self.assert_uncertified_scoped_plan(run)
        self.assertEqual(["rustup show"], run.rustup_calls)

    def test_a_recheck_is_planned_exactly_as_a_scoped_push_under_notes(self) -> None:
        push = self.scoped_run("push")
        recheck = self.scoped_run("workflow_dispatch", mode="recheck")
        self.assert_uncertified_scoped_plan(recheck)
        self.assertEqual(push.outputs["full_scope"], recheck.outputs["full_scope"])
        # The admitted mode is part of the planning context and nothing else:
        # with it removed, each planner call is the push's, up to the head.
        for call in (*recheck.subcommand_calls("context"), *recheck.subcommand_calls("resolve")):
            self.assertIn("--request-mode recheck", call)
        self.assertEqual(
            [call.replace(push.plan["head"], "HEAD") for call in push.planner_calls],
            [call.replace(recheck.plan["head"], "HEAD").replace(" --request-mode recheck", "")
             for call in recheck.planner_calls],
        )
        self.assertEqual(
            [(cell["package"], cell["environment"], cell["gate"], cell["execution"]) for cell in push.plan["cells"]],
            [(cell["package"], cell["environment"], cell["gate"], cell["execution"]) for cell in recheck.plan["cells"]],
        )

    # -- the stored lists (fixes/2026-12-26-test-once) -----------------------

    ACTIVATION = {"state": "active", "reason": "enabled", "detail": "enabled", "authority": "r2",
                  "plan_generation": 15, "proof_writes": "attempt-proof", "envelope_version": 2,
                  "credit": True, "writes": True}

    def stored_list(self, base: str, head: str) -> dict:
        """The list the pushing machine stored for the fixture's head: its
        change over every system."""
        key = (base, head, "list")
        if key not in self.receipt_plans:
            with tempfile.TemporaryDirectory(prefix="ci-scope-list-") as temporary:
                written = Path(temporary) / "list.json"
                subprocess.run(
                    [str(self.planner), "select", "--repo", str(ROOT), "--plan-out", str(written),
                     "--plan-generation", "15", "--event", "pull_request", "--all-environments",
                     "--base", base, "--head", head, "--", SOURCE_FILE],
                    capture_output=True, text=True, check=True,
                )
                self.receipt_plans[key] = written.read_text(encoding="utf-8")
        return json.loads(self.receipt_plans[key])

    @staticmethod
    def entries(plan: dict, environments: set[str]) -> set[tuple[str, str, str]]:
        return {(cell["package"], cell["environment"], cell["gate"]) for cell in plan["cells"]
                if cell["environment"] in environments and cell["execution"] == "execute"}

    def assert_selected_nothing(self, run: StepRun) -> None:
        for subcommand in ("context", "resolve", "select"):
            self.assertEqual([], run.subcommand_calls(subcommand), run.planner_calls)

    def test_a_pull_request_starts_the_linux_and_macos_entries_of_its_stored_list(self) -> None:
        stored = {}

        def bucket(base: str, head: str) -> dict:
            stored.update(self.stored_list(base, head))
            return {"activation": self.ACTIVATION, "plan fetch": stored}

        # The stub answers no `verify`, so nothing is known to be closed.
        run = self.run_step("pull_request", authority="r2", bucket=bucket)
        self.assert_selected_nothing(run)
        started = {"ubuntu-latest", "macos-latest"}
        self.assertTrue(self.entries(stored, started))
        self.assertEqual(self.entries(stored, started),
                         self.entries(run.plan, {cell["environment"] for cell in run.plan["cells"]}))
        self.assertEqual(f"the stored list of {run.plan['head'][:9]}", run.scope_source())
        self.assertIn("every entry of the list is started", run.result.stderr)
        self.assertEqual("true", run.outputs["has_packages"])
        self.assertEqual(run.projection, run.scope)

    def test_a_push_starts_only_what_main_still_owes(self) -> None:
        owed = {"windows-latest", "wsl2-ubuntu"}
        stored = {}

        def bucket(base: str, head: str) -> dict:
            stored.update(self.stored_list(base, head))
            return {"activation": self.ACTIVATION, "open-work read": {
                "kind": "open_work", "schema_version": 1, "head": head,
                "complete": [{"environment": name, "commit": base} for name in sorted({"ubuntu-latest", *owed})],
                "lists": [{"commit": head, "pull_request": 7, "list_head": head,
                           "plan_sha256": hashlib.sha256(schema.canonical(stored).encode()).hexdigest(),
                           "plan": stored}],
                "open": [{"package": package, "environment": environment, "gate": gate, "list": 0}
                         for package, environment, gate in sorted(self.entries(stored, owed))],
            }}

        run = self.run_step("push", authority="r2", bucket=bucket)
        self.assert_selected_nothing(run)
        self.assertTrue(self.entries(stored, owed))
        self.assertEqual(self.entries(stored, owed),
                         self.entries(run.plan, {cell["environment"] for cell in run.plan["cells"]}))
        self.assertEqual("the open entries of #7", run.scope_source())
        self.assertEqual([], [call for call in run.evidence_calls if call.startswith("evidence-client verify")])

    def test_a_request_with_no_stored_list_starts_nothing_and_names_the_command(self) -> None:
        for event in ("pull_request", "push"):
            with self.subTest(event):
                run = self.run_step(event, authority="r2", bucket=lambda *_: {"activation": self.ACTIVATION},
                                    expect_failure=True)
                self.assertIn("::error title=Tests to start::", run.result.stderr)
                self.assertIn("just store-list", run.result.stderr)
                self.assertNotIn("has_packages", run.outputs)
                self.assertEqual([], run.planner_calls)

    def test_a_paused_or_unreported_authority_starts_nothing(self) -> None:
        # A failed reading is `paused` (`evidence-client/docs/cutover.md`).
        for event, mode, authority in (("pull_request", None, "paused"), ("push", None, "paused"),
                                       ("workflow_dispatch", "recheck", "paused"), ("pull_request", None, None)):
            with self.subTest(event=event, mode=mode, authority=authority):
                run = self.run_step(event, mode=mode, authority=authority, expect_failure=True)
                self.assertIn("the evidence authority is paused or could not be read", run.result.stdout)
                self.assertNotIn("has_packages", run.outputs)
                self.assertEqual([], run.planner_calls)

    def test_a_full_dispatch_tests_everything_while_paused(self) -> None:
        run = self.run_step("workflow_dispatch", authority="paused")
        self.assertEqual("true", run.outputs["full_scope"])

    # -- the merged pull request's own run as proof for Linux ----------------

    PROOF = "a" * 64

    @staticmethod
    def linux_cells(run: StepRun) -> list[dict]:
        return [cell for cell in run.plan["cells"] if cell["environment"] == "ubuntu-latest"]

    def test_a_proven_push_leaves_linux_out(self) -> None:
        run = self.run_step("push", proof=self.PROOF)
        self.assertIn("less Linux, which the pull request proved on this tree", run.scope_source())
        self.assertEqual([], self.linux_cells(run))
        for call in (*run.subcommand_calls("context"), *run.subcommand_calls("resolve")):
            self.assertIn(f"--proven-event pull_request --whole-run-proof {self.PROOF}", call)
        self.assertEqual("none", run.summary_row("narrowed cells"))

    def assert_refused_proof_plans_linux(self, subcommand: str) -> None:
        """The planner's `subcommand` refuses the proof: the same request is
        planned again without it, which is the plan of an unproven push."""
        run = self.run_step("push", proof=self.PROOF, planner_refuses=f"{subcommand}:proof")
        refused, replanned = run.subcommand_calls(subcommand)
        self.assertIn(f"--proven-event pull_request --whole-run-proof {self.PROOF}", refused)
        # The context binds the proof, so the last one was built without it.
        for call in (replanned, run.subcommand_calls("context")[-1], run.subcommand_calls("resolve")[-1]):
            for option in ("--proven-event", "--whole-run-proof"):
                self.assertNotIn(option, call)
        unproven = self.scoped_run("push")
        self.assertTrue(self.linux_cells(run))
        self.assertEqual(unproven.plan["cells"], run.plan["cells"])
        why = f"the planner's {'selection' if subcommand == 'resolve' else subcommand} failed with the pull request's Linux proof"
        self.assertIn(f"::warning title=CI scope::{why}", run.result.stdout)
        self.assertIn(why, run.scope_source())
        self.assertNotIn("less Linux", run.scope_source())

    def test_a_context_that_refuses_the_proof_is_built_again_with_linux_planned(self) -> None:
        self.assert_refused_proof_plans_linux("context")

    def test_a_selection_that_refuses_the_proof_is_made_again_with_linux_planned(self) -> None:
        self.assert_refused_proof_plans_linux("resolve")

    def test_a_planner_failure_without_a_proof_fails_the_job(self) -> None:
        for subcommand in ("context", "resolve"):
            with self.subTest(subcommand):
                run = self.run_step("push", planner_refuses=subcommand, expect_failure=True)
                self.assertEqual(1, len(run.subcommand_calls(subcommand)), "nothing is planned again")
                self.assertEqual({}, run.scope)

    def test_the_all_os_label_plans_every_environment(self) -> None:
        # On PR #112 a carried scope stood in for `ci:all-os`, and Windows and
        # WSL2 were deferred although the label was set.
        run = self.run_step("pull_request", all_environments=True)
        self.assertEqual("CI (ci:all-os plans every environment)", run.scope_source())
        (selection,) = run.subcommand_calls("resolve")
        self.assertIn("--all-environments", selection)
        self.assertEqual([], run.plan.get("deferred_environments", []), "nothing deferred")

    def test_a_pull_request_declares_every_deletion_to_the_planner(self) -> None:
        run = self.run_step("pull_request", seed=self.seed_deletion_and_rename)
        self.assertTrue(
            any("--deleted" in call for call in run.planner_calls),
            f"the step never passed --deleted: {run.planner_calls}",
        )
        inventory = run.plan["change_inventory"]
        self.assertTrue(inventory["diff_available"])
        self.assertEqual([DELETED_FILE], inventory["deleted"])
        changed = {path for paths in inventory["paths"].values() for path in paths}
        # A deletion changed: it is in its bucket AND declared removed, while
        # the rename's destination is an ordinary changed path.
        self.assertIn(DELETED_FILE, changed)
        self.assertIn(RENAMED_TO, changed)
        self.assertNotIn(RENAMED_TO, inventory["deleted"])
        for call in (call.split() for call in run.planner_calls):
            if "--deleted" in call:
                self.assertEqual(DELETED_FILE, call[call.index("--deleted") + 1], call)

    def test_a_renames_source_is_neither_changed_nor_deleted(self) -> None:
        # The unexpectedly-missing path, produced the only way a real diff
        # produces one: mis-stepping `--name-status -z`, whose rename record
        # carries two paths for one status. The source exists nowhere at
        # `head`, so listing it as changed would hand the guard an absence it
        # could not explain — and listing it as deleted would claim the diff
        # reported a removal it never reported.
        run = self.run_step("pull_request", seed=self.seed_deletion_and_rename)
        inventory = run.plan["change_inventory"]
        changed = {path for paths in inventory["paths"].values() for path in paths}
        self.assertIn(RENAMED_TO, changed)
        self.assertNotIn(RENAMED_FROM, changed)
        self.assertNotIn(RENAMED_FROM, inventory["deleted"])

    # -- the toolchain is set up only for selection (2026-09-10 spec R9) -----

    def test_a_calculated_selection_sets_up_the_toolchain_once_before_it(self) -> None:
        run = self.run_step("pull_request")
        self.assertEqual(["rustup show"], run.rustup_calls)
        # Order, from the shared log: the context (which reads no Cargo
        # metadata) first, then the toolchain, then the one selection run that
        # needs it, and nothing in between.
        self.assertEqual(3, len(run.calls), run.calls)
        self.assertTrue(run.calls[0].startswith(PLANNER_CALL + "context "), run.calls)
        self.assertEqual("rustup show", run.calls[1])
        self.assertTrue(run.calls[2].startswith(PLANNER_CALL + "resolve "), run.calls)

    # -- the summary's evidence provenance (2026-09-10 spec R9, AC15) --------

    def test_accepted_evidence_is_reused_and_reported(self) -> None:
        run = self.run_step("pull_request", validation_receipt=True)
        self.assertEqual(["reuse"], self.reused_l1(run))
        self.assertEqual(["rustup show"], run.rustup_calls, "only the selection sets up Rust")
        self.assertEqual(1, len(run.subcommand_calls("apply")), run.planner_calls)
        self.assertEqual("consulted: macos-latest; matched: macos-latest", run.summary_row("validation environments"))
        # No check rides on the macOS pass: check is a single-environment gate
        # hosted on Linux (fixes/2026-09-18-ci-cadence, decision 3).
        self.assertEqual("1: biscuit-hash/macos-latest/L1", run.summary_row("reused passing cells"))
        self.assertEqual("none", run.summary_row("cells retained (evidence incomplete or rejected)"))

    def test_all_rejected_evidence_still_publishes_its_rejections(self) -> None:
        def interrupted(document: dict) -> None:
            document["completion"] = "interrupted"

        run = self.run_step("pull_request", evidence=[{"mutate": interrupted}])
        rejections = run.plan["evidence_rejections"]
        self.assertEqual(1, len(rejections), rejections)
        self.assertTrue(rejections[0].startswith("incomplete-run: the macos-latest run is interrupted"), rejections)
        self.assertEqual([], run.plan["accepted_evidence"])
        self.assertEqual(["execute"], self.reused_l1(run))
        # The refusal reached the plan through the overlay, with nothing to
        # accept, after the one selection.
        self.assertEqual(1, len(run.subcommand_calls("resolve")), run.planner_calls)
        self.assertEqual(1, len(run.subcommand_calls("apply")), run.planner_calls)
        self.assertEqual("consulted: macos-latest; matched: none", run.summary_row("validation environments"))
        self.assertEqual("none", run.summary_row("reused passing cells"))
        self.assertEqual("1 rejection(s): incomplete-run (1)", run.summary_row("cells retained (evidence incomplete or rejected)"))

    def test_passing_cells_are_reused_and_failing_cells_are_retained(self) -> None:
        run = self.run_step(
            "pull_request",
            evidence=[{"environment": "macos-latest", "outcome": "pass"},
                      {"environment": "ubuntu-latest", "outcome": "fail"}],
        )
        reused = {
            (cell["environment"], cell["evidence"]["outcome"])
            for cell in run.plan["cells"] if cell["execution"] == "reuse"
        }
        self.assertEqual({("macos-latest", "pass")}, reused)
        self.assertEqual("consulted: macos-latest, ubuntu-latest; matched: macos-latest",
                         run.summary_row("validation environments"))
        # No check rides on the macOS pass: check is a single-environment gate
        # hosted on Linux (fixes/2026-09-18-ci-cadence, decision 3).
        self.assertEqual("1: biscuit-hash/macos-latest/L1", run.summary_row("reused passing cells"))
        self.assertEqual("1 rejection(s): failed-cell (1)", run.summary_row("cells retained (evidence incomplete or rejected)"))
        self.assertEqual(["rustup show"], run.rustup_calls)

    def test_dispatch_ignores_published_validation_outcomes(self) -> None:
        run = self.run_step(
            "workflow_dispatch",
            evidence=[{"environment": "macos-latest", "outcome": "pass"},
                      {"environment": "ubuntu-latest", "outcome": "fail"}],
            verifier_failure="7",
        )
        self.assertEqual("true", run.outputs["full_scope"])
        self.assertTrue(run.plan["cells"])
        self.assertFalse(any(cell["execution"] == "reuse" for cell in run.plan["cells"]))
        self.assertEqual([], run.plan["accepted_evidence"])
        self.assertEqual("n/a (workflow_dispatch runs no verifier)",
                         run.summary_row("validation environments"))
        self.assertEqual(1, len(run.subcommand_calls("resolve")), run.planner_calls)
        self.assertEqual([], run.subcommand_calls("apply"), run.planner_calls)
        self.assertEqual([], [call for call in run.evidence_calls if call.startswith("verify ")])

    # -- validation evidence on top of the selection (review-2) --------------

    #: What applying evidence may change. Everything else on the selection —
    #: areas, targets, features, environments, policy — must reach the
    #: fan-out byte-for-byte as `resolve` wrote it.
    EVIDENCE_PLAN_FIELDS = (
        "accepted_evidence", "evidence_rejections", "prohibited_cells", "job_estimate",
        "change_class", "preflight_os", "preflight_reason",
        # A cell satisfied by evidence stops demanding its build, and a record
        # whose last consumer is satisfied is removed. The overlay derives no
        # key — it only drops demand the selection already computed.
        "builds",
        # For the same reason: a cell that will not run dispatches no row.
        "rows",
    )
    EVIDENCE_CELL_FIELDS = (
        "execution", "origin", "state", "evidence", "prohibition", "build",
        # The execution inputs go with the execution: a reused cell selects no
        # nextest profile and provisions no Node.
        "profile", "requires_node",
    )

    @classmethod
    def without_evidence(cls, plan: dict) -> str:
        stripped = {key: value for key, value in plan.items() if key not in cls.EVIDENCE_PLAN_FIELDS}
        stripped["cells"] = [
            {key: value for key, value in cell.items() if key not in cls.EVIDENCE_CELL_FIELDS}
            for cell in plan["cells"]
        ]
        return schema.canonical(stripped)

    @staticmethod
    def reused_l1(run: StepRun) -> list[str]:
        return [
            cell["execution"] for cell in run.plan["cells"]
            if cell["package"] == "biscuit-hash" and cell["environment"] == "macos-latest" and cell["gate"] == "L1"
        ]

    def test_evidence_is_applied_to_the_selection_after_one_selection_run(self) -> None:
        run = self.run_step("pull_request", validation_receipt=True)
        (selection,) = run.subcommand_calls("resolve")
        (application,) = run.subcommand_calls("apply")
        self.assertNotIn("--accepted-cells", selection, "selection must not resolve evidence")
        self.assertIn("--selection resolved-plan.json", application)
        self.assertEqual(["reuse"], self.reused_l1(run))
        carried = json.loads(run.pristine)
        self.assertEqual(self.without_evidence(carried), self.without_evidence(run.plan))

        # The reused macOS L1 cell was biscuit-hash's only consumer of the macOS
        # build, so the overlay removes that record while every other producer's
        # survives. No key is recomputed: the overlay reads no checkout.
        def macos_builds(plan: dict) -> list[str]:
            return [
                record["key"]
                for record in plan["builds"]
                if record["package"] == "biscuit-hash" and record["producer"] == "macos-latest"
            ]

        self.assertEqual(1, len(macos_builds(carried)), carried["builds"])
        self.assertEqual([], macos_builds(run.plan), run.plan["builds"])
        self.assertTrue(run.plan["builds"], "unrelated producers must keep their records")
        self.assertTrue(
            {record["key"] for record in run.plan["builds"]}
            <= {record["key"] for record in carried["builds"]},
            "the overlay may only remove records, never mint one",
        )

    def test_the_projection_on_an_evidence_hit_is_derived_from_the_written_plan(self) -> None:
        run = self.run_step("pull_request", validation_receipt=True)
        self.assertEqual(run.projection, run.scope)
        hash_rows = [
            row
            for document in run.scope["area_rows"].values()
            for name in schema.ROW_SET_NAMES
            for row in document[name]
            if row["package"] == "biscuit-hash"
        ]
        self.assertTrue(hash_rows, "the package's other cells still fan out")
        self.assertNotIn(
            ("macos-latest", "L1"),
            {(row["environment"], row["gate"]) for row in hash_rows},
            "the reused cell must leave the fan-out",
        )
        self.assertEqual(run.scope["job_estimate"], run.plan["job_estimate"])
        self.assertEqual(str(run.plan["job_estimate"]), run.outputs["job_estimate"])

    # -- typed blocking evidence on scoped requests --------------------------

    @staticmethod
    def overlay_calls(run: StepRun) -> list[list[str]]:
        return [call.split() for call in run.subcommand_calls("apply")]

    def assert_overlays_empty_blocking_evidence(self, run: StepRun) -> None:
        """No evidence at all: the verifier blocks nothing, and the overlay
        still runs with the (empty) typed list, never the old decision."""
        (verify,) = [call.split() for call in run.evidence_calls if call.startswith("verify ")]
        self.assertEqual("blocking-evidence.json", verify[verify.index("--blocking-evidence") + 1], verify)
        (overlay,) = self.overlay_calls(run)
        self.assertEqual("blocking-evidence.json", overlay[overlay.index("--blocking-evidence") + 1], overlay)
        self.assertNotIn("--failure-decision", overlay)
        self.assertEqual([], run.blocking_evidence)
        self.assertFalse(any(cell.get("state") == "known-failure" for cell in run.plan["cells"]))

    def test_a_scoped_push_overlays_its_blocking_evidence_even_when_empty(self) -> None:
        self.assert_overlays_empty_blocking_evidence(self.scoped_run("push"))

    def test_a_recheck_overlays_its_blocking_evidence_even_when_empty(self) -> None:
        self.assert_overlays_empty_blocking_evidence(self.scoped_run("workflow_dispatch", mode="recheck"))

    def test_a_scoped_requests_qualifying_failure_reaches_the_overlay_as_blocking(self) -> None:
        run = self.run_step("push", evidence=[{"environment": "ubuntu-latest", "outcome": "fail"}])
        (overlay,) = self.overlay_calls(run)
        self.assertIn("--blocking-evidence", overlay)
        self.assertNotIn("--failure-decision", overlay)
        self.assertEqual(
            {("biscuit-hash", "ubuntu-latest", "L1")},
            {(entry["package"], entry["environment"], entry["gate"]) for entry in run.blocking_evidence},
        )
        (cell,) = [
            cell for cell in run.plan["cells"]
            if (cell["package"], cell["environment"], cell["gate"]) == ("biscuit-hash", "ubuntu-latest", "L1")
        ]
        self.assertEqual("known-failure", cell.get("state"), cell)

    def test_a_pull_request_passes_no_blocking_evidence(self) -> None:
        run = self.run_step(
            "pull_request",
            evidence=[{"environment": "macos-latest", "outcome": "pass"},
                      {"environment": "ubuntu-latest", "outcome": "fail"}],
        )
        (verify,) = [call.split() for call in run.evidence_calls if call.startswith("verify ")]
        self.assertNotIn("--blocking-evidence", verify)
        (overlay,) = self.overlay_calls(run)
        self.assertNotIn("--blocking-evidence", overlay)
        self.assertNotIn("--failure-decision", overlay)
        self.assertIsNone(run.blocking_evidence)
        # The failing cell keeps executing on a pull request.
        (cell,) = [
            cell for cell in run.plan["cells"]
            if (cell["package"], cell["environment"], cell["gate"]) == ("biscuit-hash", "ubuntu-latest", "L1")
        ]
        self.assertNotEqual("known-failure", cell.get("state"), cell)
        self.assertNotEqual("omit", cell.get("execution"), cell)

    # -- evidence processing adds work, never removes it (R8, audit W4) ------

    #: Every matrix output the fan-out reads. A step that died before writing
    #: them would lose the run's package work, which is the defect.
    MATRIX_OUTPUTS = (
        "scheduled_areas", "area_rows", "area_slugs", "gap_areas", "packages",
        "package_names", "has_packages", "full_scope", "sniff",
        "job_estimate", "preflight_os", "preflight_reason", "change_class",
    )

    def assert_unmodified_plan_and_nothing_reused(self, run: StepRun) -> None:
        self.assertTrue(run.pristine)
        self.assertEqual(run.pristine, run.plan_bytes,
                         "the written plan must be the pre-overlay selection, byte for byte")
        self.assertEqual([], run.plan.get("accepted_evidence", []))
        self.assertEqual([], [cell for cell in run.plan["cells"] if cell.get("execution") == "reuse"])
        self.assertEqual(run.projection, run.scope)
        self.assertEqual("true", run.outputs["has_packages"])
        self.assertEqual(set(), set(self.MATRIX_OUTPUTS) - set(run.outputs), "matrix outputs missing")
        # The provenance rows describe the unmodified plan, honestly.
        self.assertEqual("consulted: macos-latest; matched: none", run.summary_row("validation environments"))
        self.assertEqual("none", run.summary_row("reused passing cells"))
        self.assertEqual("none", run.summary_row("cells retained (evidence incomplete or rejected)"))

    def test_a_crashing_verifier_retains_the_plan_and_reuses_nothing(self) -> None:
        run = self.run_step("pull_request", validation_receipt=True, verifier_failure="42")
        self.assert_unmodified_plan_and_nothing_reused(run)
        self.assertEqual([], run.subcommand_calls("apply"), "no overlay may run on a verifier crash")
        self.assertIn("| evidence processing | verifier failed (exit 42); no cell reused |", run.summary)
        self.assertIn("::warning title=CI scope::local evidence verifier failed (exit 42)", run.result.stdout)

    def test_a_verifier_printing_garbage_is_a_failure_not_evidence(self) -> None:
        run = self.run_step("pull_request", validation_receipt=True, verifier_failure="garbage")
        self.assert_unmodified_plan_and_nothing_reused(run)
        self.assertEqual([], run.subcommand_calls("apply"))
        self.assertIn("| evidence processing | verifier output is not a JSON list; no cell reused |", run.summary)
        self.assertIn("::warning title=CI scope::local evidence verifier output is not a JSON list", run.result.stdout)

    def test_a_crashing_overlay_retains_the_plan_and_reuses_nothing(self) -> None:
        run = self.run_step("pull_request", validation_receipt=True, overlay_failure=True)
        # The verifier accepted the macOS L1 cell, so the overlay was reached.
        (overlay,) = run.subcommand_calls("apply")
        self.assertIn("--selection resolved-plan.json", overlay)
        self.assert_unmodified_plan_and_nothing_reused(run)
        self.assertIn("| evidence processing | overlay failed (exit 7); no cell reused |", run.summary)
        self.assertIn("::warning title=CI scope::local evidence overlay failed (exit 7)", run.result.stdout)


GATE_STEP = "Fold the blocking jobs' results"


class WorkflowGateStepTests(unittest.TestCase):
    """`ci-gate`'s fold, run for real over every `needs.*.result` shape.

    The semantics come from the scratch-repository fixture
    (`fixes/2026-09-11-cicd-cleanup/fixtures/scratch-2026-09-12.md`): an
    unselected area's job is `skipped` and must not block; `failure` and
    `cancelled` must. The step needs nothing beyond POSIX shell plus Bash's
    here-string, so any Bash runs it; the scope step's version floor is not
    required here.
    """

    @classmethod
    def setUpClass(cls) -> None:
        cls.script = step_script(WORKFLOW, GATE_STEP)
        require_tools(
            "bash",
            enforced_by=CI_TOOLING,
            locate=lambda tool: STEP_BASH or shutil.which(tool),
        )
        cls.bash = STEP_BASH or shutil.which("bash")

    def fold(self, results: dict[str, str], script: str | None = None) -> subprocess.CompletedProcess:
        env_block = "".join(f"{job}:{result}\n" for job, result in results.items())
        return subprocess.run(
            [self.bash, "-c", script or self.script],
            env={**clean_policy_environment(), "RESULTS": env_block},
            capture_output=True,
            text=True,
            timeout=30,
        )

    @staticmethod
    def all_success() -> dict[str, str]:
        return {
            job: "success"
            for job in ("validation", "scope", "preflight", "area-ci")
        }

    def test_every_job_succeeded_passes(self) -> None:
        run = self.fold(self.all_success())
        self.assertEqual(0, run.returncode, run.stdout + run.stderr)
        self.assertIn("every blocking job succeeded or was skipped", run.stdout)

    def test_a_skipped_job_is_accepted(self) -> None:
        # An unselected area, and the documentation-class preflight that now
        # expands no job at all (R10).
        results = {**self.all_success(), "area-ci": "skipped", "preflight": "skipped"}
        run = self.fold(results)
        self.assertEqual(0, run.returncode, run.stdout + run.stderr)

    def test_a_failed_job_blocks_and_is_named(self) -> None:
        run = self.fold({**self.all_success(), "area-ci": "failure"})
        self.assertEqual(1, run.returncode, run.stdout + run.stderr)
        self.assertIn("ci-gate: blocked by area-ci", run.stderr)
        self.assertIn("area-ci: failure (blocks)", run.stdout)

    def test_a_cancelled_job_blocks(self) -> None:
        run = self.fold({**self.all_success(), "area-ci": "cancelled"})
        self.assertEqual(1, run.returncode, run.stdout + run.stderr)
        self.assertIn("area-ci", run.stderr)

    def test_every_blocking_job_is_named_not_just_the_first(self) -> None:
        run = self.fold({**self.all_success(), "scope": "failure", "preflight": "cancelled"})
        self.assertEqual(1, run.returncode)
        self.assertIn("blocked by scope preflight", run.stderr)

    def test_the_assertions_reject_a_fold_that_accepts_failure(self) -> None:
        # Non-vacuity: the same inputs against a fold widened to accept
        # `failure` exit 0, so the blocking assertions above are load-bearing.
        widened = self.script.replace("success|skipped)", "success|skipped|failure)")
        self.assertNotEqual(widened, self.script, "the accept clause must be where the tests expect it")
        run = self.fold({**self.all_success(), "area-ci": "failure"}, script=widened)
        self.assertEqual(0, run.returncode, "a widened fold lets a failed job through")


class StepBashResolverTests(unittest.TestCase):
    """`resolve_step_bash` against fake Bash executables, with no well-known fallbacks."""

    def setUp(self) -> None:
        self.temporary = tempfile.TemporaryDirectory(prefix="ci-step-bash-")
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name).resolve()

    def fake_bash(self, name: str, body: str) -> str:
        directory = self.root / name
        directory.mkdir()
        if sys.platform == "win32":
            path = directory / "bash.exe"
            path.write_text(body, encoding="utf-8")
        else:
            path = directory / "bash"
            path.write_text("#!/bin/sh\n" + body + "\n", encoding="utf-8")
            path.chmod(0o755)
        return str(path)

    def resolve(self, path_entries: list[str], override: str | None = None) -> str | None:
        environment = {"PATH": os.pathsep.join(path_entries)}
        if override is not None:
            environment[BASH_OVERRIDE] = override
        return resolve_step_bash(environment, well_known=())

    @unittest.skipIf(sys.platform == "win32", "the fake Bash executables are POSIX shell scripts")
    def test_version_threshold_is_4_4(self) -> None:
        old = self.fake_bash("old", "printf '3 2'")
        floor = self.fake_bash("floor", "printf '4 4'")
        below = self.fake_bash("below", "printf '4 3'")
        broken = self.fake_bash("broken", "exit 7")

        self.assertIsNone(self.resolve([str(Path(old).parent)]))
        self.assertIsNone(self.resolve([str(Path(below).parent)]))
        self.assertIsNone(self.resolve([str(Path(broken).parent)]))
        self.assertEqual(floor, self.resolve([str(Path(floor).parent)]))
        # First compatible candidate in PATH order, not first candidate.
        self.assertEqual(
            floor,
            self.resolve([str(Path(old).parent), str(Path(broken).parent), str(Path(floor).parent)]),
        )

    @unittest.skipIf(sys.platform == "win32", "the fake Bash executables are POSIX shell scripts")
    def test_override_wins_over_path(self) -> None:
        on_path = self.fake_bash("on-path", "printf '5 3'")
        override = self.fake_bash("override", "printf '5 0'")
        old_override = self.fake_bash("old-override", "printf '3 2'")

        self.assertEqual(override, self.resolve([str(Path(on_path).parent)], override=override))
        # An incompatible override is reported, never quietly replaced.
        self.assertIsNone(self.resolve([str(Path(on_path).parent)], override=old_override))

    @unittest.skipIf(sys.platform == "win32", "the fake Bash executables are POSIX shell scripts")
    def test_missing_candidates_are_skipped(self) -> None:
        modern = self.fake_bash("modern", "printf '5 3'")
        missing_dir = str(self.root / "no-such-dir")
        missing_override = str(self.root / "no-such-bash")

        self.assertEqual(modern, self.resolve([missing_dir, str(Path(modern).parent)]))
        self.assertIsNone(self.resolve([missing_dir]))
        self.assertIsNone(self.resolve([str(Path(modern).parent)], override=missing_override))

    def test_override_is_exclusive_and_well_known_comes_last(self) -> None:
        path = os.pathsep.join(["/p1", "/p2"])
        self.assertEqual(
            ["/override/bash"],
            bash_candidates({"PATH": path, BASH_OVERRIDE: "/override/bash"}, well_known=("/well/known/bash",)),
        )
        candidates = bash_candidates({"PATH": path}, well_known=("/well/known/bash",))
        self.assertEqual("/well/known/bash", candidates[-1])
        first_p1 = next(i for i, c in enumerate(candidates) if c.startswith(str(Path("/p1"))))
        first_p2 = next(i for i, c in enumerate(candidates) if c.startswith(str(Path("/p2"))))
        self.assertLess(first_p1, first_p2)


ABSENT: Callable[[str], object] = lambda tool: None
PRESENT: Callable[[str], object] = lambda tool: f"/fake/bin/{tool}"


class ToolGuardTests(unittest.TestCase):
    """`tool_guard`, in all three directions a host-tool guard can go.

    Presence and environment are injected rather than reached for: a test that
    mutated PATH or `os.environ` to prove a guard would leak that mutation into
    every other class in this file.
    """

    def test_a_present_tool_runs_the_contract(self) -> None:
        tool_guard.require_tools(
            "just", "jq", enforced_by=CI_TOOLING, locate=PRESENT, environment={}
        )

    def test_an_absent_undeclared_tool_skips_and_names_where_it_is_enforced(self) -> None:
        with self.assertRaises(unittest.SkipTest) as raised:
            tool_guard.require_tools(
                "jq", enforced_by=CI_TOOLING, locate=ABSENT, environment={}
            )
        message = str(raised.exception)
        self.assertIn("jq is absent", message)
        self.assertIn("ci-tooling", message)
        self.assertIn("BISCUIT_REQUIRE_JQ", message)

    def test_an_absent_tool_the_job_declared_fails_instead_of_skipping(self) -> None:
        with self.assertRaises(AssertionError) as raised:
            tool_guard.require_tools(
                "jq",
                enforced_by=CI_TOOLING,
                locate=ABSENT,
                environment={"BISCUIT_REQUIRE_JQ": "1"},
            )
        message = str(raised.exception)
        self.assertIn("BISCUIT_REQUIRE_JQ declared jq provisioned", message)
        self.assertIn("ci-tooling", message)

    def test_only_the_absent_tool_decides_and_only_its_own_variable(self) -> None:
        # `just` present, `jq` absent, and only `just` declared: the declaration
        # that matters is the missing tool's, so this still skips.
        with self.assertRaises(unittest.SkipTest):
            tool_guard.require_tools(
                "just",
                "jq",
                enforced_by=CI_TOOLING,
                locate=lambda tool: None if tool == "jq" else "/fake/bin/just",
                environment={"BISCUIT_REQUIRE_JUST": "1"},
            )

    def test_a_multi_tool_guard_names_every_missing_tool(self) -> None:
        with self.assertRaises(unittest.SkipTest) as raised:
            tool_guard.require_tools(
                "just", "jq", enforced_by=CI_TOOLING, locate=ABSENT, environment={}
            )
        self.assertIn("just, jq are absent", str(raised.exception))

    def test_the_detail_reaches_the_message(self) -> None:
        with self.assertRaises(unittest.SkipTest) as raised:
            tool_guard.require_tools(
                "jq",
                enforced_by=CI_TOOLING,
                detail="Set BISCUIT_TEST_BASH to point at one.",
                locate=ABSENT,
                environment={},
            )
        self.assertTrue(str(raised.exception).endswith("Set BISCUIT_TEST_BASH to point at one."))

    def test_a_guard_cannot_be_written_without_naming_its_enforcing_job(self) -> None:
        # The defect this module replaces, made unrepresentable: `enforced_by`
        # is keyword-only with no default.
        with self.assertRaises(TypeError):
            tool_guard.require_tools("jq")  # type: ignore[call-arg]

    def test_the_declaring_variable_is_derived_from_the_tool_name(self) -> None:
        self.assertEqual("BISCUIT_REQUIRE_SNIFF", tool_guard.declaring_variable("sniff"))
        self.assertEqual(
            "BISCUIT_REQUIRE_CARGO_NEXTEST", tool_guard.declaring_variable("cargo-nextest")
        )

    def test_the_class_decorator_skips_fails_and_runs_the_same_three_ways(self) -> None:
        for variables, expected in (
            ({}, unittest.SkipTest),
            ({"BISCUIT_REQUIRE_JQ": "1"}, AssertionError),
        ):
            with self.subTest(environment=variables):
                @tool_guard.requires_tools(
                    "jq", enforced_by=CI_TOOLING, locate=ABSENT, environment=variables
                )
                class Guarded(unittest.TestCase):
                    pass

                with self.assertRaises(expected):
                    Guarded.setUpClass()

        ran: list[str] = []

        @tool_guard.requires_tools("jq", enforced_by=CI_TOOLING, locate=PRESENT, environment={})
        class Present(unittest.TestCase):
            @classmethod
            def setUpClass(cls) -> None:
                ran.append(cls.__name__)

        Present.setUpClass()
        self.assertEqual(["Present"], ran)


@requires_tools("bash", "jq", enforced_by=CI_TOOLING)
class HookCompanionPreparationTests(unittest.TestCase):
    """The hook's companion runner in a fresh private worktree.

    The suites are the registry's own selection for `test-toolkit`'s
    `ubuntu-latest` L1 cell, run by the real `companion_suites.py`. Only
    `pnpm` is a stub: it records each call, installs by creating the
    workspace's `node_modules`, and, like the real typecheck, fails a
    suite whose dependencies were never installed.
    """

    PNPM = (
        "import json, os, sys\n"
        "argv = sys.argv[1:]\n"
        "with open(os.environ['TEST_PNPM_LOG'], 'a', encoding='utf-8') as log:\n"
        "    log.write(json.dumps({'argv': argv, 'cwd': os.getcwd()}) + '\\n')\n"
        "if argv[:1] == ['install']:\n"
        "    if os.environ.get('TEST_PNPM_INSTALL_FAILS'):\n"
        "        raise SystemExit(1)\n"
        "    for member in ('', 'tools/test-audit'):\n"
        "        os.makedirs(os.path.join(member, 'node_modules'), exist_ok=True)\n"
        "    raise SystemExit(0)\n"
        "assert argv[:2] == ['--dir', 'tools/test-audit'], argv\n"
        "if not os.path.isdir('tools/test-audit/node_modules'):\n"
        "    print('Local package.json exists, but node_modules missing', file=sys.stderr)\n"
        "    raise SystemExit(2)\n"
        "for arg in argv:\n"
        "    if arg.startswith('--outputFile='):\n"
        "        json.dump({'numTotalTests': 4, 'numPassedTests': 4, 'numFailedTests': 0, 'numPendingTests': 0},\n"
        "                  open(arg.split('=', 1)[1], 'w'))\n"
    )

    def setUp(self) -> None:
        self.temporary = tempfile.TemporaryDirectory(prefix="hook-companions-")
        self.root = Path(self.temporary.name) / "worktree"
        (self.root / "tools" / "test-audit").mkdir(parents=True)
        self.bin = Path(self.temporary.name) / "bin"
        self.bin.mkdir()
        self.log = Path(self.temporary.name) / "pnpm.jsonl"
        script = self.bin / "pnpm"
        script.write_text(f"#!{sys.executable}\n" + self.PNPM, encoding="utf-8")
        script.chmod(0o755)
        (self.bin / "pnpm.cmd").write_text(f'@"{sys.executable}" "{script}" %*\r\n', encoding="utf-8")
        self.suites = sorted(
            name for name, entry in SUITE_REGISTRY.items()
            if entry.get("owner") == "test-toolkit" and entry.get("kind") == "companion"
            and entry.get("environment") == "ubuntu-latest" and entry.get("recipe")
        )

    def tearDown(self) -> None:
        self.temporary.cleanup()

    def run_suites(self, *flags: str, path: str | None = None, **env: str) -> tuple[int, dict, list[dict]]:
        out = Path(self.temporary.name) / "companions.json"
        environment = {**os.environ, "TEST_PNPM_LOG": str(self.log), **env}
        environment["PATH"] = path if path is not None else str(self.bin) + os.pathsep + os.environ.get("PATH", "")
        result = subprocess.run(
            [sys.executable, str(ROOT / "scripts" / "ci" / "companion_suites.py"), "--suites", json.dumps(self.suites),
             "--environment", "ubuntu-latest", "--gate", "L1", "--root", str(self.root), "--out", str(out), *flags],
            env=environment, capture_output=True, text=True, timeout=60,
        )
        calls = [json.loads(line) for line in self.log.read_text().splitlines()] if self.log.is_file() else []
        results = json.loads(out.read_text()) if out.is_file() else {}
        return result.returncode, results, calls

    def test_the_registry_selects_the_test_audit_node_suites(self) -> None:
        self.assertEqual(["test-audit-typecheck", "test-audit-vitest"], self.suites)
        self.assertTrue(all(SUITE_REGISTRY[name].get("node") for name in self.suites))

    def test_a_fresh_worktree_is_installed_once_before_its_node_suites_run(self) -> None:
        code, results, calls = self.run_suites("--install-node")
        self.assertEqual(0, code, results)
        self.assertEqual(
            [["install", "--frozen-lockfile"], ["--dir", "tools/test-audit", "typecheck"]],
            [call["argv"] for call in calls[:2]],
            "one install, at the root, before the first suite",
        )
        self.assertEqual(1, sum(call["argv"][:1] == ["install"] for call in calls))
        self.assertEqual(Path(calls[0]["cwd"]).resolve(), self.root.resolve())
        self.assertEqual({"success"}, {result["outcome"] for result in results.values()})
        self.assertEqual(4, results["test-audit-vitest"]["counts"]["passed"])
        # Without the install the same fresh worktree fails, as it did.
        shutil.rmtree(self.root / "node_modules")
        shutil.rmtree(self.root / "tools" / "test-audit" / "node_modules")
        code, results, _ = self.run_suites()
        self.assertEqual(1, code)
        self.assertEqual("failure", results["test-audit-typecheck"]["outcome"])

    def test_an_install_that_cannot_run_or_fails_runs_no_node_suite_and_passes_nothing(self) -> None:
        for label, path, env, reason in (
            ("pnpm missing", str(Path(self.temporary.name) / "empty"), {}, "pnpm is not on PATH"),
            ("install fails", None, {"TEST_PNPM_INSTALL_FAILS": "1"}, "`pnpm install --frozen-lockfile` exited 1"),
        ):
            with self.subTest(label):
                self.log.unlink(missing_ok=True)
                code, results, calls = self.run_suites("--install-node", path=path, **env)
                self.assertEqual(1, code, results)
                self.assertEqual(self.suites, sorted(results))
                for result in results.values():
                    self.assertEqual("failure", result["outcome"])
                    self.assertIn(reason, result["reason"])
                self.assertTrue(all(call["argv"][:1] == ["install"] for call in calls), calls)


class NativeProvisioningTests(unittest.TestCase):
    def provision(self, workflow: str, job: str, runner: str, native: dict, dependents: list) -> list[str]:
        """The step's real script, given what `cell_contract.py` would publish.

        `native` is still spelled as the planner's runner-keyed map so the
        fixtures read the same; the cell reader narrows it to one environment's
        list before the job ever sees it, which is what this mirrors.
        """
        step = next(
            step for step in job_run_steps(ROOT / ".github/workflows" / workflow, job)
            if step.name == "Install native prerequisites"
        )
        with tempfile.TemporaryDirectory(prefix="ci-native-") as temporary:
            output = Path(temporary) / "arguments"
            environment = os.environ.copy()
            environment.update(
                NATIVE=json.dumps(native.get(runner, [])), ENVIRONMENT=runner,
                DEPENDENTS_NATIVE=json.dumps(dependents), NATIVE_OUTPUT=str(output),
            )
            result = subprocess.run(
                [shutil.which("bash"), "-c", 'just() { printf "%s\\n" "$@" >> "$NATIVE_OUTPUT"; }\n' + step.script],
                cwd=temporary, env=environment, capture_output=True, text=True, timeout=10,
            )
            self.assertEqual(0, result.returncode, result.stderr)
            return output.read_text().splitlines() if output.exists() else []

    def test_only_the_ubuntu_check_adds_dependent_prerequisites(self) -> None:
        native = {"ubuntu-latest": ["own-dev"], "macos-latest": ["own-macos"]}
        dependents = ["own-dev", "consumer-dev", "transitive-dev"]
        self.assertEqual(
            ["_ensure-native-libs", "consumer-dev", "own-dev", "transitive-dev"],
            self.provision("_package-ci.yml", "check", "ubuntu-latest", native, dependents),
        )
        self.assertEqual(
            ["_ensure-native-libs", "own-macos"],
            self.provision("_package-ci.yml", "check", "macos-latest", native, dependents),
        )
        for job in ["test", "lint"]:
            with self.subTest(job=job):
                self.assertEqual(
                    ["_ensure-native-libs", "own-dev"],
                    self.provision("_package-ci.yml", job, "ubuntu-latest", native, dependents),
                )

    def test_empty_native_lists_never_invoke_the_whole_workspace_installer(self) -> None:
        for job in ["check", "test", "lint"]:
            with self.subTest(job=job):
                self.assertEqual([], self.provision("_package-ci.yml", job, "ubuntu-latest", {}, []))

    def provision_owner(self, native: list) -> list[str]:
        """The build owner's provisioning step, which takes a flat list.

        The owner leg is given the prerequisites of the ONE record it compiles,
        already resolved for its producer's runner label by the planner — not a
        runner-keyed map to index into.
        """
        # One named step, not `job_run_steps`: the build job's diagnostic steps
        # use `run: >-`, which the whole-job reader refuses. The name occurs
        # once in ci.yml, inside `build`.
        script = step_script(ROOT / ".github/workflows/ci.yml", "Install native prerequisites")
        with tempfile.TemporaryDirectory(prefix="ci-native-owner-") as temporary:
            output = Path(temporary) / "arguments"
            environment = os.environ.copy()
            environment.update(NATIVE=json.dumps(native), NATIVE_OUTPUT=str(output))
            result = subprocess.run(
                [
                    shutil.which("bash"),
                    "-c",
                    'just() { printf "%s\\n" "$@" >> "$NATIVE_OUTPUT"; }\n' + script,
                ],
                cwd=temporary,
                env=environment,
                capture_output=True,
                text=True,
                timeout=10,
            )
            self.assertEqual(0, result.returncode, result.stderr)
            return output.read_text().splitlines() if output.exists() else []

    def test_the_build_owner_installs_only_its_own_records_closure(self) -> None:
        # The WSL2 archive producer that used to own this step is gone: the
        # guest consumes the run's Linux build, and that build's owner installs
        # exactly what the record it compiles needs.
        self.assertEqual(
            ["_ensure-native-libs", "own-dev"], self.provision_owner(["own-dev"])
        )
        self.assertEqual([], self.provision_owner([]))

    def test_native_names_are_passed_as_literal_arguments(self) -> None:
        self.assertEqual(
            ["_ensure-native-libs", "literal*name", "name with spaces"],
            self.provision("_package-ci.yml", "check", "ubuntu-latest",
                           {"ubuntu-latest": ["literal*name", "name with spaces"]}, []),
        )


MUTANTS = Path(__file__).resolve().parent / "fixtures" / "workflow_mutants"

#: Mutants that really are a different workflow, so a reader that reads them
#: differently is right rather than broken. Measured with `yaml.safe_load`
#: during Spike 1; `comment-in-block` and `trailing-blank` add a line to a
#: literal block scalar, `folded-scalar` rejoins one, and `alias-run` replaces
#: a step's script.
CHANGED_MUTANTS = frozenset({"folded-scalar", "comment-in-block", "trailing-blank", "alias-run"})

#: `{mutant: {probe: "raises" | "differs"}}`, every probe not named here
#: reading exactly what it reads on `base.yml`. A `differs` is only admissible
#: for a `CHANGED_MUTANTS` entry -- see the non-vacuity test below.
MUTANT_VERDICTS = {
    "reindent-job": {"job_run_steps(ci-gate)": "raises", "step_run_lines(gate)": "raises"},
    "folded-scalar": {"job_run_steps(preflight)": "raises", "step_script(toolchain)": "raises"},
    "anchor": {},
    "flow-mapping": {},
    "key-reorder": {"step_script(toolchain)": "raises"},
    "comment-in-block": {"job_run_steps(preflight)": "differs", "step_script(toolchain)": "differs"},
    "quoted-job-name": {
        "job_names": "raises",
        "job_run_steps(preflight)": "raises",
        "job_run_steps(ci-gate)": "raises",
    },
    "trailing-blank": {"job_run_steps(preflight)": "differs", "step_script(toolchain)": "differs"},
    "flow-step": {"job_run_steps(preflight)": "raises"},
    "alias-run": {"job_run_steps(preflight)": "raises"},
}

PROBES = {
    "job_names": lambda path: job_names(path),
    "job_run_steps(preflight)": lambda path: [
        (step.name, step.script, step.continue_on_error) for step in job_run_steps(path, "preflight")
    ],
    "job_run_steps(ci-gate)": lambda path: [
        (step.name, step.script, step.continue_on_error) for step in job_run_steps(path, "ci-gate")
    ],
    "step_script(toolchain)": lambda path: step_script(path, "Verify toolchain and required tooling"),
    "step_run_lines(gate)": lambda path: step_run_lines(path, "Fold the blocking jobs' results"),
}


class WorkflowReadingCorpusTests(unittest.TestCase):
    """`workflow_reading` against YAML it does not implement.

    The reader is an indentation heuristic, which is what keeps `scripts/ci`
    free of a PyYAML dependency the stock macOS and `build-linux` interpreters
    do not have. The trade is only sound while every layout it cannot handle
    makes it REFUSE: a reader that silently returns a shorter step list lets
    `WorkflowScopeStepTests` execute a shorter job and still pass, and that
    suite is the only thing that runs `ci.yml`'s scope step for real.

    Each fixture in `fixtures/workflow_mutants/` is one YAML edit to
    `base.yml`, itself cut verbatim from `ci.yml`. Spike 1 measured each
    against a `yaml.safe_load` implementation of the same API and found no
    case where the heuristic reads a mutant differently without refusing.
    That is the property these tests hold onto.
    """

    def read(self, mutant: str, probe: str):
        return PROBES[probe](MUTANTS / f"{mutant}.yml")

    def test_every_mutant_is_either_read_the_same_or_refused(self) -> None:
        for mutant, verdicts in MUTANT_VERDICTS.items():
            for probe in PROBES:
                with self.subTest(mutant=mutant, probe=probe):
                    expected = verdicts.get(probe, "same")
                    if expected == "raises":
                        with self.assertRaises(WorkflowLayoutError):
                            self.read(mutant, probe)
                        continue
                    read = self.read(mutant, probe)
                    base = PROBES[probe](MUTANTS / "base.yml")
                    if expected == "same":
                        self.assertEqual(base, read)
                    else:
                        self.assertNotEqual(base, read)

    def test_only_a_semantically_changed_mutant_may_be_read_differently(self) -> None:
        # The load-bearing half: a silent `differs` on a mutant that did not
        # change the workflow is the failure mode the heuristic is allowed to
        # have none of.
        for mutant, verdicts in MUTANT_VERDICTS.items():
            for probe, verdict in verdicts.items():
                if verdict == "differs":
                    self.assertIn(mutant, CHANGED_MUTANTS, f"{mutant}/{probe}")

    def test_the_corpus_on_disk_is_the_corpus_under_test(self) -> None:
        # Non-vacuity: a mutant added to the fixtures without a verdict, or a
        # verdict for a mutant nobody cut, would otherwise pass unnoticed.
        on_disk = {path.stem for path in MUTANTS.glob("*.yml")} - {"base"}
        self.assertEqual(set(MUTANT_VERDICTS), on_disk)

    def test_the_base_itself_reads_cleanly(self) -> None:
        base = MUTANTS / "base.yml"
        self.assertEqual(["preflight", "ci-gate"], job_names(base))
        for probe in PROBES:
            with self.subTest(probe=probe):
                self.assertTrue(PROBES[probe](base))


# ---------------------------------------------------------------------------
# Phase 2 pending contracts — fixes/2026-09-13-cicd-redundancies
# ---------------------------------------------------------------------------


def workflow_job_block(workflow: Path, job: str) -> list[str]:
    """One job's raw lines, from its `  <id>:` header to the next job's.

    Same fixed-layout reading as `job_run_steps`, but the whole block
    rather than only its `run:` steps: the guards these fixtures assert on are
    job keys (`if:`, `name:`, `strategy:`), not step scripts.
    """
    lines = workflow.read_text(encoding="utf-8").splitlines()
    start = lines.index(f"  {job}:")
    end = next(
        (
            index
            for index in range(start + 1, len(lines))
            if lines[index][:2] == "  " and lines[index][2:3] not in (" ", "")
        ),
        len(lines),
    )
    return lines[start:end]


def job_key(block: list[str], key: str) -> str | None:
    """A job-level key's value, with a `>-` folded scalar joined onto one line."""
    for index, line in enumerate(block):
        if not line.startswith(f"    {key}:"):
            continue
        value = line[len(f"    {key}:") :].strip()
        if value not in (">-", ">", "|"):
            return value
        folded = []
        for following in block[index + 1 :]:
            if following.strip() and len(following) - len(following.lstrip()) <= 4:
                break
            folded.append(following.strip())
        return " ".join(folded)
    return None


class PreflightPrerequisiteTests(unittest.TestCase):
    """AC1/spec section 3: preflight establishes prerequisites and runs no suite."""

    def test_preflight_runs_no_test_suite(self) -> None:
        offenders = [
            step.name
            for step in job_run_steps(WORKFLOW, "preflight")
            # `cargo nextest run`, not `cargo nextest`: the retained tooling
            # check runs `cargo nextest --version`, which is a prerequisite
            # probe rather than a suite.
            if "python3 scripts/ci/test_" in step.script
            or "cargo nextest run" in step.script
            or "pnpm " in step.script
        ]
        if offenders:
            raise AssertionError(
                "preflight must run no test suite; it still runs "
                f"{len(offenders)}: {offenders}"
            )

    def test_preflight_retains_its_prerequisite_steps(self) -> None:
        # NOT pending, and the non-vacuity guard for the fixture above: the
        # suites must be REMOVED, not the whole job emptied. Slimming preflight
        # by deleting its toolchain and canonical-recipe checks would satisfy
        # AC1 while deleting the bootstrap gate the fan-out depends on.
        names = {step.name for step in job_run_steps(WORKFLOW, "preflight")}
        for required in (
            "Verify toolchain and required tooling",
            "Cargo metadata without build acceleration",
            "Validate canonical area recipes",
        ):
            self.assertIn(required, names)


class EmptyMatrixGuardTests(unittest.TestCase):
    """AC14/R12: a matrix job is guarded by a scalar plan output, before expansion.

    The two halves are asserted separately on purpose. The static half reads
    `ci.yml`; the plan half computes the scalar outputs `ci.yml` reads for each
    of the three plan shapes the specification names, so a guard cannot be
    declared against an output the planner never produces.
    """

    MATRIX_JOBS = ("preflight", "area-ci")

    @classmethod
    def setUpClass(cls) -> None:
        cls.blocks = {job: workflow_job_block(WORKFLOW, job) for job in cls.MATRIX_JOBS}
        # The planner build is fixture work, not this class's tests'.
        warm(enforced_by=REAL_PLANNER_ENFORCED_BY)

    def test_neither_matrix_job_is_labelled_with_a_matrix_expression(self) -> None:
        # Pinned so adding the scalar guard cannot come with a display name
        # that reaches the Checks tab as raw expression text. `preflight`
        # owns no result cell, so a literal name is safe (GitHub still appends
        # the `os` value when the job expands); `area-ci` keeps its automatic
        # `area-ci (<directory>)` label, the spelling the naming contract and
        # every recorded run use. A literal there would read `<name>
        # (<directory>)`, not hide the area.
        expected = {"preflight": "Verify build prerequisites", "area-ci": None}
        self.assertEqual(set(expected), set(self.blocks))
        for job, block in self.blocks.items():
            with self.subTest(job=job):
                name = job_key(block, "name")
                self.assertEqual(
                    expected[job],
                    name,
                    f"{job} is skippable as a whole, so it may carry only a "
                    f"literal name or none; got {name!r}",
                )
                self.assertNotIn("${{", name or "")

    def test_both_matrix_jobs_carry_a_scalar_guard(self) -> None:
        for job, block in self.blocks.items():
            guard = job_key(block, "if")
            if not guard or "needs.scope.outputs." not in guard:
                raise AssertionError(
                    f"{job} must be guarded by a scalar plan output before "
                    f"matrix expansion; its `if:` is {guard!r}"
                )
            self.assertNotIn(
                "matrix.", guard, f"{job}'s guard must not read the matrix it gates"
            )

    @classmethod
    def plans(cls) -> dict[str, dict]:
        """The three plan shapes spec section 8 names, from the real planner.

        Cached on the class: each selection shells out to `cargo metadata`.
        """
        if getattr(cls, "_plans", None) is None:
            planner = real_planner(enforced_by=REAL_PLANNER_ENFORCED_BY)

            def run(*arguments: str) -> dict:
                return json.loads(subprocess.run(
                    [str(planner), *arguments, "--resolved-plan"],
                    cwd=ROOT, capture_output=True, text=True, check=True,
                ).stdout)

            def plan_for(files: list[str]) -> dict:
                return run("select", "--", *files)

            scheduled = plan_for([SOURCE_FILE])
            with tempfile.TemporaryDirectory(prefix="empty-matrix-") as temporary:
                selection = Path(temporary) / "selection.json"
                selection.write_text(schema.canonical(scheduled), encoding="utf-8")
                accepted = Path(temporary) / "accepted.json"
                accepted.write_text(json.dumps([
                    {
                        "package": cell["package"],
                        "environment": cell["environment"],
                        "gate": cell["gate"],
                        "outcome": "pass",
                        "evidence": {"origin": "prior-local"},
                    }
                    for cell in scheduled["cells"]
                ]), encoding="utf-8")
                reused = run("apply", "--selection", str(selection), "--accepted-cells", str(accepted))
            cls._plans = {
                # No test reads this document; one that a test does read
                # schedules that test (fixes/2026-09-22-test-input-blind-spot).
                "documentation-only": plan_for(["docs/comment-quality.md"]),
                "scheduled": scheduled,
                "all-cells-reused": reused,
            }
        return cls._plans

    def test_a_documentation_only_plan_skips_both_matrix_jobs(self) -> None:
        plan = self.plans()["documentation-only"]
        # `has_packages` already resolves to false; the guard `preflight` is
        # gaining reads `preflight_os`, emitted through `jq -c` (ci.yml:267),
        # so `'[]'` is an exact comparison against an empty list.
        self.assertEqual([], [entry for entry in plan["packages"] if entry["gates"]])
        if plan["preflight_os"] != []:
            raise AssertionError(
                "a documentation-only plan must publish an empty preflight "
                f"matrix, got {plan['preflight_os']}"
            )

    def test_a_plan_with_no_executing_test_cell_still_fans_out_its_area(self) -> None:
        # NOT pending, and the counterweight to the fixture above (AC16): an
        # all-reused plan must NOT empty its matrices. `ci-reporting` reads the
        # area slices, so an area whose test cells are all reused still has to
        # fan out far enough to publish one.
        #
        # `lint` and `check` stay CI-origin by design — a local receipt carries
        # no JUnit evidence for them — so "every cell reused" is unreachable and
        # "every TEST cell reused" is the real shape.
        plan = self.plans()["all-cells-reused"]
        self.assertEqual(
            [],
            [
                cell
                for cell in plan["cells"]
                if cell["execution"] == "execute" and cell["gate"] not in ("lint", "check")
            ],
            "the fixture must present a plan with no test cell left to execute",
        )
        self.assertNotEqual(
            [],
            [entry for entry in plan["packages"] if entry["gates"]],
            "reuse resolves cells; it never unselects a package",
        )
        self.assertNotEqual(
            [], plan["preflight_os"], "reuse is not the documentation class"
        )

    def test_a_scheduled_plan_publishes_both_matrices(self) -> None:
        # NOT pending: the non-vacuity guard for the whole class. A planner
        # that emptied every matrix would satisfy the pending fixture above.
        plan = self.plans()["scheduled"]
        self.assertNotEqual([], plan["preflight_os"])
        self.assertNotEqual([], [entry for entry in plan["packages"] if entry["gates"]])



# ---------------------------------------------------------------------------
# One focused plan through both producers, the audit, and the gate
# ---------------------------------------------------------------------------

_EXPRESSION_TOKEN = re.compile(
    r"\s*(?:(?P<op>&&|\|\||==|!=|!|\(|\)|,|\.)|(?P<string>'(?:[^']|'')*')"
    r"|(?P<number>\d+(?:\.\d+)?)|(?P<name>[A-Za-z_][A-Za-z0-9_-]*))"
)
_STATUS_FUNCTIONS = re.compile(r"\b(?:always|cancelled|failure|success)\s*\(")


class ActionsExpressions:
    """The subset of GitHub's `${{ }}` expression language the producer jobs
    use: contexts and property access, string and number literals, `!`,
    `&&`, `||`, `==`, `!=`, parentheses, and the functions `always`,
    `cancelled`, `success`, `failure`, `contains`, `fromJSON`, `toJSON`.

    It follows GitHub's rules where they differ from Python's: `&&` and `||`
    yield an operand, `[]` and `{}` are truthy, `null`, `''`, and `0` are
    equal under `==`, and strings compare case-insensitively. An expression
    outside the subset raises, so a workflow edit cannot be misread as false.
    """

    def __init__(self, context: dict, failed: Callable[[], bool]) -> None:
        self.context = context
        self.failed = failed

    def evaluate(self, text: str):
        tokens = []
        position = 0
        text = text.strip()
        while position < len(text):
            match = _EXPRESSION_TOKEN.match(text, position)
            if not match or match.end() == position:
                raise AssertionError(f"unsupported expression syntax at {text[position:]!r} in {text!r}")
            kind = match.lastgroup
            tokens.append((kind, match.group(kind)))
            position = match.end()
        self.tokens, self.index = tokens, 0
        thunk = self._or()
        if self.index != len(self.tokens):
            raise AssertionError(f"unparsed tail {self.tokens[self.index:]!r} in {text!r}")
        return thunk()

    # Each level returns a thunk, so `&&` and `||` short-circuit as Actions
    # does: `matrix.gate == 'L2' && contains(fromJSON(...))` never parses an
    # output a skipped step left empty.
    def _peek(self):
        return self.tokens[self.index] if self.index < len(self.tokens) else (None, None)

    def _take(self, value=None):
        token = self._peek()
        if value is not None and token[1] != value:
            raise AssertionError(f"expected {value!r}, found {token!r}")
        self.index += 1
        return token

    def _or(self):
        left = self._and()
        while self._peek() == ("op", "||"):
            self._take()
            right, first = self._and(), left
            left = lambda first=first, right=right: (lambda value: value if truthy(value) else right())(first())
        return left

    def _and(self):
        left = self._unary()
        while self._peek() == ("op", "&&"):
            self._take()
            right, first = self._unary(), left
            left = lambda first=first, right=right: (lambda value: right() if truthy(value) else value)(first())
        return left

    def _unary(self):
        if self._peek() == ("op", "!"):
            self._take()
            operand = self._unary()
            return lambda: not truthy(operand())
        return self._comparison()

    def _comparison(self):
        left = self._primary()
        if self._peek() in (("op", "=="), ("op", "!=")):
            operator = self._take()[1]
            right = self._primary()
            if operator == "==":
                return lambda: loosely_equal(left(), right())
            return lambda: not loosely_equal(left(), right())
        return left

    def _primary(self):
        kind, value = self._take()
        if (kind, value) == ("op", "("):
            inner = self._or()
            self._take(")")
            thunk = inner
        elif kind == "string":
            literal = value[1:-1].replace("''", "'")
            thunk = lambda: literal
        elif kind == "number":
            number = float(value)
            thunk = lambda: number
        elif kind == "name" and value in ("true", "false", "null"):
            constant = {"true": True, "false": False, "null": None}[value]
            thunk = lambda: constant
        elif kind == "name" and self._peek() == ("op", "("):
            self._take()
            arguments = []
            while self._peek() != ("op", ")"):
                arguments.append(self._or())
                if self._peek() == ("op", ","):
                    self._take()
            self._take(")")
            thunk = self._function(value, arguments)
        elif kind == "name":
            thunk = lambda root=value: self.context.get(root)
        else:
            raise AssertionError(f"unexpected token {value!r}")
        while self._peek() == ("op", "."):
            self._take()
            _, name = self._take()
            thunk = lambda inner=thunk, name=name: (lambda found: found.get(name) if isinstance(found, dict) else None)(inner())
        return thunk

    def _function(self, name: str, arguments: list):
        if name == "always" and not arguments:
            return lambda: True
        if name == "cancelled" and not arguments:
            return lambda: False
        if name == "success" and not arguments:
            return lambda: not self.failed()
        if name == "failure" and not arguments:
            return self.failed
        if name == "fromJSON" and len(arguments) == 1:
            return lambda: json.loads(arguments[0]())
        if name == "toJSON" and len(arguments) == 1:
            return lambda: json.dumps(arguments[0](), indent=2)
        if name == "contains" and len(arguments) == 2:
            def contains():
                haystack, needle = arguments[0](), arguments[1]()
                if isinstance(haystack, list):
                    return any(loosely_equal(item, needle) for item in haystack)
                return render(needle).lower() in render(haystack).lower()
            return contains
        raise AssertionError(f"unsupported function {name}({len(arguments)} arguments)")

    def condition(self, text: str | None) -> bool:
        """A step's `if:`, with Actions' implicit `success() &&` when it
        names no status function; a step with no `if:` is `success()`."""
        expression = "success()" if text is None else text.strip()
        if expression.startswith("${{") and expression.endswith("}}"):
            expression = expression[3:-2]
        if not _STATUS_FUNCTIONS.search(expression):
            expression = f"success() && ({expression})"
        return truthy(self.evaluate(expression))

    def substitute(self, text: str) -> str:
        return re.sub(r"\$\{\{(.*?)\}\}", lambda match: render(self.evaluate(match.group(1))), text, flags=re.S)


def truthy(value) -> bool:
    if value is None or value is False:
        return False
    if isinstance(value, str):
        return value != ""
    if isinstance(value, (int, float)) and not isinstance(value, bool):
        return value != 0
    return True


def _as_number(value) -> float:
    if value is None:
        return 0.0
    if isinstance(value, bool):
        return 1.0 if value else 0.0
    if isinstance(value, (int, float)):
        return float(value)
    try:
        return float(value) if value.strip() else 0.0
    except (AttributeError, ValueError):
        return float("nan")


def loosely_equal(left, right) -> bool:
    if isinstance(left, str) and isinstance(right, str):
        return left.lower() == right.lower()
    if isinstance(left, (dict, list)) or isinstance(right, (dict, list)):
        return left is right
    return _as_number(left) == _as_number(right)


def render(value) -> str:
    if value is None:
        return ""
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, float) and value.is_integer():
        return str(int(value))
    if isinstance(value, (dict, list)):
        return json.dumps(value)
    return str(value)


def github_outputs(path: Path) -> dict[str, str]:
    """A step's `$GITHUB_OUTPUT`, in both of its spellings."""
    outputs: dict[str, str] = {}
    lines = path.read_text(encoding="utf-8").splitlines() if path.is_file() else []
    index = 0
    while index < len(lines):
        line = lines[index]
        if "<<" in line and ("=" not in line or line.index("<<") < line.index("=")):
            name, delimiter = line.split("<<", 1)
            body = []
            index += 1
            while lines[index] != delimiter:
                body.append(lines[index])
                index += 1
            outputs[name] = "\n".join(body)
        elif "=" in line:
            name, value = line.split("=", 1)
            outputs[name] = value
        index += 1
    return outputs


#: Every tool a Bash-only row must never start once the shared bootstrap
#: (checkout, `just`, the plan, the cell contract) is done: Cargo and its
#: subcommands, rustc, Clippy, nextest, the toolchain installer, the native
#: package managers, Node, and the archive tools. Each stand-in appends its
#: name and argv to `$TEST_FORBIDDEN_LOG` and exits 1. `just` is among them:
#: the bootstrap installs it, and nothing on this row may run a recipe.
FORBIDDEN_TOOLS = (
    "cargo", "cargo-nextest", "cargo-clippy", "clippy-driver", "rustc", "rustup", "rustdoc",
    "just", "brew", "apt-get", "apt", "sudo", "dpkg", "choco", "winget", "vcpkg",
    "pnpm", "npm", "node", "tar", "zstd", "unzstd",
)
FORBIDDEN_STAND_IN = (
    "#!/usr/bin/env bash\n"
    'printf \'%s %s\\n\' "${0##*/}" "$*" >> "$TEST_FORBIDDEN_LOG"\n'
    "exit 1\n"
)
#: The version probes `ci-local` makes for the hook's build facts on every
#: plan-fed run (`build-facts.json`). They start no build, list no test, and
#: install nothing; every other call is forbidden.
LOCAL_FACT_PROBES = ("rustc -vV", "cargo nextest --version")
#: The registered maintenance check's stand-in: it logs each case and fails
#: the one `$TEST_FAILING_CASE` names.
CASE_STAND_IN = '#!/usr/bin/env bash\nprintf \'%s\\n\' "$1" >> "$TEST_CASE_LOG"\n[[ "$1" != "${TEST_FAILING_CASE:-}" ]]\n'
PACKAGE_WORKFLOW = ROOT / ".github" / "workflows" / "_package-ci.yml"
AREA_WORKFLOW = ROOT / ".github" / "workflows" / "_area-ci.yml"
#: The helpers the Bash-only test row runs. Each is `HELPER_SHIM` over the
#: real script, so its calls are logged and `TEST_COMPANION_SUITES_MODE`
#: can drop the staged case report after a zero exit.
HOSTED_HELPERS = ("cell_contract.py", "companion_suites.py", "completion.py", "artifact_binding.py", "hosted_observations.py")
#: `HELPER_SHIM` for a helper that imports its neighbors (`schema`) without
#: putting its own directory on `sys.path`, which `runpy` does not do.
HOSTED_HELPER_SHIM = "import os, sys\nsys.path.insert(0, os.environ['TEST_REAL_SCRIPTS'])\n" + HELPER_SHIM
#: The completion steps, which run only while every earlier step succeeded.
COMPLETION_STEPS = ("Verify all expected results reported", "Upload this cell's completion record")
#: The steps a Bash-only L1 row executes, in order. A `uses:` step is
#: emulated (checkout and `setup-just` as no-ops over the prepared workspace,
#: artifact transfer as a copy into the run's artifact store); every other
#: step runs its real script.
BASH_ONLY_STEPS = (
    "Mark the bootstrap start",
    "uses: actions/checkout@v5",
    "Install just",
    "Download the resolved execution plan",
    "Resolve this cell's execution contract",
    "Run companion test suites",
    "Upload JUnit",
    "Record producer status",
    "Bind producer status to this attempt",
    "Upload producer status",
    "Verify all expected results reported",
    "Upload this cell's completion record",
    "Record this cell's observation",
    "Upload this cell's observation",
)


def install_stand_ins(directory: Path, names: Sequence[str], body: str) -> None:
    directory.mkdir(parents=True, exist_ok=True)
    for name in names:
        path = directory / name
        path.write_text(body, encoding="utf-8")
        path.chmod(0o755)


@unittest.skipIf(os.name == "nt", "the registered maintenance checks attach to no windows-latest cell")
@requires_tools("just", "jq", "git", enforced_by=CI_TOOLING)
class ProducerJoinTests(unittest.TestCase):
    """One focused plan through the local runner, the hosted test job, the
    area audit, and `ci-gate` (plan "Join producer contracts").

    The plan is a controlled projection of the REAL planner's plan for a
    `scripts/sweep.sh` push: its one macOS companion-only L1 cell and row,
    every other cell and row removed, and it still validates as a resolved
    plan. Both producers run it with the same stand-in case script, once
    good, once with a failing case, and once with the case report removed
    after the runner exited 0. The hosted job is `_package-ci.yml`'s `test`
    job, read step by step: each `if:` is evaluated against the cell
    contract's real outputs and the earlier steps' outcomes, and every
    executed `run:` script runs as Actions would run it. Its artifacts feed
    the real `ci-rollup` as the area's `coverage-audit` job runs it, and the
    producer's result feeds the real `ci-gate` fold.
    """

    RUN_ID = "31337"
    ROW = {"environment": "macos-latest", "gate": "L1", "package": "repo-deps", "runner": "macos-latest"}
    CELL = "repo-deps/macos-latest/L1"

    @classmethod
    def setUpClass(cls) -> None:
        cls.planner = real_planner(enforced_by=REAL_PLANNER_ENFORCED_BY)
        cls.bash = STEP_BASH or shutil.which("bash")
        head = workspace_git("rev-parse", "HEAD")
        with tempfile.TemporaryDirectory(prefix="producer-join-plan-") as temporary:
            out = Path(temporary) / "plan.json"
            subprocess.run(
                [str(cls.planner), "select", "--repo", str(ROOT), "--resolved-plan",
                 "--base", head, "--head", head, "--plan-out", str(out), "--", "scripts/sweep.sh"],
                check=True, capture_output=True, text=True,
            )
            cls.real_plan = json.loads(out.read_text(encoding="utf-8"))
        cells = [cell for cell in cls.real_plan["cells"] if cell["environment"] == "macos-latest"]
        if not any("maintenance" in companion for cell in cells for companion in cell.get("companions", [])):
            raise unittest.SkipTest("this planner plans no maintenance attachment (it predates the sweep registration)")
        plan = json.loads(json.dumps(cls.real_plan))
        plan["cells"] = cells
        rows = plan["rows"]["root"]
        rows.update(lint=[], wsl=[], has_lint_rows=False, has_wsl_rows=False)
        rows["test"] = [row for row in rows["test"] if row["environment"] == "macos-latest"]
        (package,) = plan["packages"]
        package["gates"] = ["L1"]
        cls.plan = plan
        cls.cases = cells[0]["companions"][0]["maintenance"]["cases"]
        cls.rollup = cls.build_rollup()
        cls.objects = Path(workspace_git("rev-parse", "--path-format=absolute", "--git-common-dir")) / "objects"

    @staticmethod
    def build_rollup() -> str:
        completed = subprocess.run(
            ["cargo", "build", "--quiet", "--no-default-features", "--bin", "ci-rollup",
             "--manifest-path", str(ROOT / "scripts" / "Cargo.toml"), "--message-format", "json"],
            capture_output=True, text=True, timeout=900, cwd=ROOT,
        )
        if completed.returncode != 0:
            raise AssertionError(f"ci-rollup did not build:\n{completed.stderr}")
        executables = [
            message["executable"] for message in map(json.loads, completed.stdout.splitlines())
            if message.get("reason") == "compiler-artifact"
            and message.get("target", {}).get("name") == "ci-rollup" and message.get("executable")
        ]
        if not executables:
            raise AssertionError("cargo reported no ci-rollup executable")
        return executables[-1]

    def setUp(self) -> None:
        self.root = Path(tempfile.mkdtemp(prefix="producer-join-")).resolve()
        self.addCleanup(shutil.rmtree, self.root, True)
        self.stand_ins = self.root / "stand-ins"
        install_stand_ins(self.stand_ins, FORBIDDEN_TOOLS, FORBIDDEN_STAND_IN)
        self.forbidden_log = self.root / "forbidden.log"

    def forbidden_calls(self) -> list[str]:
        return self.forbidden_log.read_text(encoding="utf-8").splitlines() if self.forbidden_log.is_file() else []

    def workspace(self, name: str) -> Path:
        """A checkout of the plan's head with stand-in sweep scripts."""
        workspace = self.root / name
        (workspace / "scripts" / "ci").mkdir(parents=True)
        (workspace / "scripts" / "sweep.sh").write_text("#!/usr/bin/env bash\ntrue\n", encoding="utf-8")
        (workspace / "scripts" / "sweep-tests.sh").write_text(CASE_STAND_IN, encoding="utf-8")
        return workspace

    def environment(self, failing_case: str, runner_mode: str) -> dict[str, str]:
        environment = clean_policy_environment()
        relocate_home(environment, self.root / "home")
        for key in ("TEST_FAILING_CASE", "GITHUB_OUTPUT", "RUNNER_TEMP", "GITHUB_WORKSPACE"):
            environment.pop(key, None)
        environment.update({
            "PATH": str(self.stand_ins) + os.pathsep + environment.get("PATH", ""),
            "TEST_FORBIDDEN_LOG": str(self.forbidden_log),
            "TEST_CASE_LOG": str(self.root / "cases.log"),
            "TEST_HELPER_LOG": str(self.root / "helpers.jsonl"),
            "TEST_REAL_SCRIPTS": str(ROOT / "scripts" / "ci"),
            "TEST_FAILING_CASE": failing_case,
            "TEST_COMPANION_SUITES_MODE": runner_mode,
        })
        return environment

    # -- the local runner ----------------------------------------------------

    def run_local(self, failing_case: str = "", runner_mode: str = "") -> dict:
        """`just ci-local --plan-in` over the projection on a macOS host."""
        root = self.workspace("local")
        scripts = root / "scripts" / "ci"
        shutil.copyfile(RECIPE, root / "ci-local.just")
        (root / "justfile").write_text('red := ""\ngreen := ""\nreset := ""\nimport "ci-local.just"\n', encoding="utf-8")
        (root / "plan.json").write_text(json.dumps(self.plan), encoding="utf-8")
        shutil.copyfile(CONSTRAINTS, scripts / "constraints.py")
        for helper in ("companion_suites.py", "completion.py"):
            (scripts / helper).write_text(HELPER_SHIM, encoding="utf-8")
        sniff = self.root / "host" / "sniff"
        sniff.parent.mkdir()
        sniff.write_text(
            "#!/usr/bin/env python3\nimport json\nprint(json.dumps({'os_type': 'MacOS', 'kernel': 'Darwin'}))\n",
            encoding="utf-8",
        )
        sniff.chmod(0o755)
        environment = self.environment(failing_case, runner_mode)
        install_logged_planner(root, environment, self.planner, refuse_selection=True)
        for key in ("BISCUIT_CI_SCOPE_OUT", "BISCUIT_CI_PLAN_OUT", "BISCUIT_CI_STAGE_PUBLIC_PROOF",
                    "BISCUIT_CI_RUN_ID", "BISCUIT_CI_PYTHON", "BISCUIT_CI_PYTHON_ARGS_FILE"):
            environment.pop(key, None)
        environment.update({
            "PATH": str(sniff.parent) + os.pathsep + environment["PATH"],
            "TEST_PLANNER_LOG": str(self.root / "planner.log"),
            "BISCUIT_CI_PLAN_IN": str(root / "plan.json"),
            "BISCUIT_CI_REPORTS_OUT": str(root / "reports"),
        })
        result = subprocess.run(
            [JUST, "--justfile", str(root / "justfile"), "ci-local"],
            cwd=root, env=environment, capture_output=True, text=True, timeout=120,
        )
        reports = root / "reports"
        return {
            "result": result,
            "output": result.stdout + result.stderr,
            "staged": sorted(path.relative_to(reports).as_posix() for path in reports.rglob("*") if path.is_file())
            if reports.is_dir() else [],
            "completion": reports / "completions" / "repo-deps-L1.json",
        }

    def assert_local_ran_bash_only(self, run: dict) -> None:
        self.assertEqual(self.cases, self.case_log(), "every planned case, once, in the plan's order")
        # The stand-ins answered the two fact probes, so they were the tools
        # on PATH; nothing else reached them.
        self.assertEqual(sorted(LOCAL_FACT_PROBES), sorted(self.forbidden_calls()),
                         "no Cargo, Clippy, nextest, native, or archive tool started")

    def case_log(self) -> list[str]:
        path = self.root / "cases.log"
        return path.read_text(encoding="utf-8").splitlines() if path.is_file() else []

    def test_locally_the_good_plan_completes_its_one_cell(self) -> None:
        run = self.run_local()
        self.assertEqual(0, run["result"].returncode, run["output"])
        self.assert_local_ran_bash_only(run)
        record = json.loads(run["completion"].read_text(encoding="utf-8"))
        self.assertTrue(record["complete"], record)
        self.assertEqual(["companions/L1/repo-deps/companions.json"], record["reports"])
        self.assertIn("checks repo-deps/macos-latest/L1 (sweep): complete", run["output"])

    def test_locally_a_failing_case_fails_the_gate_and_writes_no_completion(self) -> None:
        run = self.run_local(failing_case=self.cases[1])
        self.assertEqual(1, run["result"].returncode, run["output"])
        self.assert_local_ran_bash_only(run)
        self.assertFalse(run["completion"].exists())
        self.assertIn("checks repo-deps/macos-latest/L1 (sweep): not complete", run["output"])
        results = json.loads((self.root / "local" / "reports" / "companions" / "L1" / "repo-deps" / "companions.json")
                             .read_text(encoding="utf-8"))
        self.assertEqual("fail", results["sweep"]["cases"][self.cases[1]]["outcome"], "kept for diagnosis")

    def test_locally_a_missing_report_fails_the_gate_after_a_zero_exit(self) -> None:
        run = self.run_local(runner_mode="drop-results")
        self.assertEqual(1, run["result"].returncode, run["output"])
        self.assert_local_ran_bash_only(run)
        self.assertNotIn("companions/L1/repo-deps/companions.json", run["staged"])
        self.assertFalse(run["completion"].exists())
        self.assertIn("checks repo-deps/macos-latest/L1 (sweep): not complete", run["output"])

    # -- the hosted test job --------------------------------------------------

    def run_hosted(self, failing_case: str = "", runner_mode: str = "") -> dict:
        """`_package-ci.yml`'s `test` job for the projection's one row."""
        workspace = self.workspace("hosted")
        for helper in HOSTED_HELPERS:
            (workspace / "scripts" / "ci" / helper).write_text(HOSTED_HELPER_SHIM, encoding="utf-8")
        head = self.plan["head"]
        # A checkout of the plan's head: the observation step binds to it.
        fixture_git(workspace, "init", "--quiet")
        (workspace / ".git" / "objects" / "info").mkdir(parents=True, exist_ok=True)
        (workspace / ".git" / "objects" / "info" / "alternates").write_text(f"{self.objects}\n", encoding="utf-8")
        fixture_git(workspace, "update-ref", "--no-deref", "HEAD", head)
        store = self.root / "artifacts"
        (store / "ci-resolved-plan").mkdir(parents=True)
        (store / "ci-resolved-plan" / "resolved-plan.json").write_text(json.dumps(self.plan), encoding="utf-8")
        subprocess.run(
            [sys.executable, str(ROOT / "scripts" / "ci" / "hosted_observations.py"), "identities",
             "--plan", str(store / "ci-resolved-plan" / "resolved-plan.json"),
             "--out", str(store / "ci-resolved-plan" / "gate-input-identities.json")],
            cwd=workspace, check=True, capture_output=True, timeout=120,
            env={**os.environ, "BISCUIT_CI_PLANNER": str(real_planner(enforced_by="ProducerJoinTests"))},
        )
        runner_temp = self.root / "runner-temp"
        runner_temp.mkdir()

        steps: dict[str, dict] = {}
        failed = [False]
        inputs = {
            "measure-compiler-work": False, "evidence-writes": True, "evidence-proof": "legacy",
            "tested-revision": head, "plan-artifact": "ci-resolved-plan",
        }
        job_env = {"BISCUIT_CI_ENVIRONMENT": self.ROW["environment"], "BISCUIT_BROWSER_REQUIRED": ""}
        context = {
            "inputs": inputs, "matrix": dict(self.ROW), "steps": steps, "env": job_env,
            "runner": {"temp": str(runner_temp), "os": "macOS"}, "github": {"run_id": self.RUN_ID},
            "job": {},
        }
        expressions = ActionsExpressions(context, lambda: failed[0])
        process = self.environment(failing_case, runner_mode)
        process.update({
            "GITHUB_WORKSPACE": str(workspace), "RUNNER_TEMP": str(runner_temp),
            "GITHUB_RUN_ID": self.RUN_ID, "GITHUB_RUN_ATTEMPT": "1",
            "GITHUB_WORKFLOW_REF": "yankeeinlondon/rusty-biscuit/.github/workflows/ci.yml@refs/heads/main",
            **job_env,
        })
        executed: list[str] = []
        for step in job_steps(PACKAGE_WORKFLOW, "test"):
            label = step.name or f"uses: {step.uses}"
            context["job"]["status"] = "failure" if failed[0] else "success"
            if not expressions.condition(step.condition):
                if step.id:
                    steps[step.id] = {"outcome": "skipped", "conclusion": "skipped", "outputs": {}}
                continue
            executed.append(label)
            outputs: dict[str, str] = {}
            if step.uses is not None:
                outcome = self.emulate(step, expressions, workspace, store)
            else:
                output = self.root / "outputs" / f"{len(executed)}"
                output.parent.mkdir(exist_ok=True)
                output.touch()
                script = self.root / "scripts" / f"{len(executed)}.sh"
                script.parent.mkdir(exist_ok=True)
                script.write_text(expressions.substitute(step.script), encoding="utf-8")
                # A block-scalar env value (`TIMINGS: >-`) is not read by
                # `workflow_reading`; this row's status step discards it.
                step_env = {
                    name: "" if value.strip() in ("|", ">", ">-", "|-") else expressions.substitute(value)
                    for name, value in step.env.items()
                }
                completed = subprocess.run(
                    [self.bash, "--noprofile", "--norc", "-eo", "pipefail", str(script)],
                    cwd=workspace, env={**process, **step_env, "GITHUB_OUTPUT": str(output)},
                    capture_output=True, text=True, timeout=120,
                )
                outcome = "success" if completed.returncode == 0 else "failure"
                outputs = github_outputs(output)
                (self.root / "outputs" / f"{len(executed)}.log").write_text(
                    f"{label}\n{completed.stdout}{completed.stderr}", encoding="utf-8"
                )
            if step.id:
                steps[step.id] = {
                    "outcome": outcome,
                    "conclusion": "success" if step.continue_on_error else outcome,
                    "outputs": outputs,
                }
            if outcome == "failure" and not step.continue_on_error:
                failed[0] = True
        logs = "".join(
            path.read_text(encoding="utf-8") for path in sorted((self.root / "outputs").glob("*.log"),
                                                                key=lambda path: int(path.stem))
        ) if (self.root / "outputs").is_dir() else ""
        return {
            "executed": executed,
            "result": "failure" if failed[0] else "success",
            "store": store,
            "steps": steps,
            "logs": logs,
            "runner_temp": runner_temp,
            "path": process["PATH"],
        }

    def emulate(self, step, expressions: ActionsExpressions, workspace: Path, store: Path) -> str:
        """A `uses:` step: what the action leaves behind, never a tool run."""
        action = step.uses.split("@", 1)[0]
        with_ = {name: expressions.substitute(value) for name, value in step.with_.items()}
        if action in ("actions/checkout", "extractions/setup-just"):
            return "success"
        if action == "actions/download-artifact":
            source = store / with_["name"]
            if not source.is_dir():
                return "failure"
            shutil.copytree(source, workspace / with_["path"], dirs_exist_ok=True)
            return "success"
        if action == "actions/upload-artifact":
            path = Path(with_["path"])
            path = path if path.is_absolute() else workspace / path
            files = [entry for entry in path.rglob("*") if entry.is_file()] if path.is_dir() else []
            if not files:
                return "failure" if with_.get("if-no-files-found") == "error" else "success"
            shutil.copytree(path, store / with_["name"], dirs_exist_ok=True)
            return "success"
        raise AssertionError(f"a Bash-only row executed {step.uses} ({step.name!r}), which this test cannot emulate")

    def assert_hosted_ran_bash_only(self, run: dict, *, completed: bool) -> None:
        expected = [name for name in BASH_ONLY_STEPS if completed or name not in COMPLETION_STEPS]
        self.assertEqual(expected, run["executed"], run["logs"])
        for tool in FORBIDDEN_TOOLS:
            self.assertEqual(str(self.stand_ins / tool), shutil.which(tool, path=run["path"]), f"{tool} is the stand-in")
        self.assertEqual([], self.forbidden_calls(), "no Cargo, Clippy, nextest, native, archive tool, or recipe started")
        self.assertEqual(self.cases, self.case_log(), "every planned case, once, in the plan's order")

    def status(self, run: dict) -> dict:
        return json.loads((run["store"] / "status-repo-deps-L1-macos-latest" / "status.json").read_text(encoding="utf-8"))

    # -- the area audit and the gate -------------------------------------------

    def audit(self, run: dict, producers: str) -> dict:
        """`coverage-audit`'s rollup and verdict over the run's artifacts.

        The artifacts are the store's `junit-`, `status-`, and `completion-`
        uploads, as `Download current-attempt result and status artifacts`
        fetches them. The verdict step runs only when the producers'
        `needs.package-ci.result` is `success` or `skipped`; it is evaluated
        here with that expression, and run whenever asked so a test can show
        what it would conclude.
        """
        artifacts = self.root / "audit" / "ci-artifacts"
        artifacts.mkdir(parents=True)
        for directory in run["store"].iterdir():
            if directory.name.startswith(("junit-", "status-", "completion-")):
                shutil.copytree(directory, artifacts / directory.name)
        plan = self.root / "audit" / "resolved-plan.json"
        plan.write_text(json.dumps(self.plan), encoding="utf-8")
        results = self.root / "audit" / "results.json"
        rollup = subprocess.run(
            [self.rollup, "rollup", "--artifacts", str(artifacts), "--plan", str(plan),
             "--environments", str(ROOT / ".github" / "ci" / "environments.json"),
             "--area", "root", "--out", str(results), "--run-id", self.RUN_ID],
            capture_output=True, text=True, timeout=120,
        )
        self.assertIn(rollup.returncode, (0, 2), rollup.stdout + rollup.stderr)
        verdict_step = next(step for step in job_steps(AREA_WORKFLOW, "coverage-audit")
                            if step.name == "Verify required results and policy exceptions")
        runs_verdict = ActionsExpressions({"needs": {"package-ci": {"result": producers}}}, lambda: False).condition(
            verdict_step.condition
        )
        verdict = subprocess.run(
            [self.rollup, "verdict", "--results", str(results), "--area", "root", "--producers", producers,
             "--baseline", str(ROOT / ".github" / "ci" / "ci-baseline.toml")],
            capture_output=True, text=True, timeout=120,
        )
        document = json.loads(results.read_text(encoding="utf-8"))
        return {
            "rollup": rollup.returncode,
            "verdict": verdict.returncode,
            "verdict_output": verdict.stdout + verdict.stderr,
            "runs_verdict": runs_verdict,
            "results": document,
            "text": json.dumps(document),
        }

    def gate(self, area_result: str) -> subprocess.CompletedProcess:
        """`ci-gate`'s real fold with `area-ci` at `area_result` and every
        other blocking job green.

        A reusable-workflow job's result is `failure` when any job inside it
        failed, so the producer's job result is `package-ci`'s and in turn
        `area-ci`'s; that is the GitHub semantics this mapping assumes.
        """
        block = job_block(WORKFLOW, "ci-gate").splitlines()
        start = block.index(" " * BLOCK_INDENT + "RESULTS: |")
        template = []
        for line in block[start + 1:]:
            if len(line) - len(line.lstrip()) <= BLOCK_INDENT:
                break
            template.append(line.strip())
        needs = {entry.split(":", 1)[0]: {"result": "success"} for entry in template}
        needs["area-ci"] = {"result": area_result}
        results = ActionsExpressions({"needs": needs}, lambda: False).substitute("\n".join(template) + "\n")
        return subprocess.run(
            [self.bash, "-c", step_script(WORKFLOW, GATE_STEP)],
            env={**clean_policy_environment(), "RESULTS": results}, capture_output=True, text=True, timeout=30,
        )

    def cell_state(self, audit: dict) -> str:
        cells = [cell for cell in audit["results"]["cells"]
                 if (cell["package"], cell["environment"], cell["tier"]) == ("repo-deps", "macos-latest", "L1")]
        self.assertEqual(1, len(cells), audit["text"])
        return cells[0]["state"]

    def test_hosted_the_good_plan_completes_and_the_audit_and_gate_pass(self) -> None:
        run = self.run_hosted()
        self.assertEqual("success", run["result"], run["logs"])
        self.assert_hosted_ran_bash_only(run, completed=True)
        junit = run["store"] / "junit-repo-deps-L1-macos-latest"
        self.assertEqual(
            ["companions/L1/repo-deps/companions-expected.json", "companions/L1/repo-deps/companions.json"],
            sorted(path.relative_to(junit).as_posix() for path in junit.rglob("*") if path.is_file()),
            "the Bash-only row's JUnit artifact is its staged case listing and results",
        )
        self.assertEqual("success", self.status(run)["result"])
        record = json.loads((run["store"] / "completion-repo-deps-L1-macos-latest" / "completion.json").read_text())
        self.assertTrue(record["complete"], record)
        self.assertEqual(["companions/L1/repo-deps/companions.json"], record["reports"])
        envelope = json.loads((run["store"] / "observation-repo-deps-L1-macos-latest" / "observation.json").read_text())
        self.assertEqual("pass", envelope["observation"]["cell"]["outcome"], run["logs"])
        audit = self.audit(run, "success")
        self.assertEqual("PASS", self.cell_state(audit), audit["text"])
        self.assertTrue(audit["runs_verdict"])
        self.assertEqual((0, 0), (audit["rollup"], audit["verdict"]), audit["verdict_output"])
        self.assertEqual(0, self.gate(run["result"]).returncode)

    def test_hosted_a_failing_case_fails_the_producer_and_blocks_the_gate(self) -> None:
        run = self.run_hosted(failing_case=self.cases[1])
        self.assertEqual("failure", run["result"], run["logs"])
        self.assert_hosted_ran_bash_only(run, completed=False)
        self.assertEqual("failure", run["steps"]["companion"]["outcome"])
        self.assertEqual("failure", self.status(run)["result"])
        self.assertFalse((run["store"] / "completion-repo-deps-L1-macos-latest").exists())
        envelope = json.loads((run["store"] / "observation-repo-deps-L1-macos-latest" / "observation.json").read_text())
        self.assertEqual("fail", envelope["observation"]["cell"]["outcome"], "an honest failure is still observed")
        self.assertIn(f"sweep::{self.cases[1]}", envelope["observation"]["cell"]["failed_tests"])
        audit = self.audit(run, run["result"])
        self.assertEqual("FAIL", self.cell_state(audit), audit["text"])
        self.assertEqual(2, audit["rollup"], "the rollup's own gate fails the cell")
        self.assertFalse(audit["runs_verdict"], "a failed producer reaches ci-gate directly, not as a second red audit")
        gate = self.gate(run["result"])
        self.assertEqual(1, gate.returncode, gate.stdout + gate.stderr)
        self.assertIn("ci-gate: blocked by area-ci", gate.stderr)

    def test_hosted_a_missing_report_fails_the_producer_and_blocks_the_gate(self) -> None:
        run = self.run_hosted(runner_mode="drop-results")
        self.assertEqual("failure", run["result"], run["logs"])
        self.assertEqual("success", run["steps"]["companion"]["outcome"], "the runner itself exited 0")
        self.assertEqual("failure", run["steps"]["completion"]["outcome"], run["logs"])
        executed = [name for name in BASH_ONLY_STEPS if name != "Upload this cell's completion record"]
        self.assertEqual(executed, run["executed"], run["logs"])
        self.assertEqual([], self.forbidden_calls())
        self.assertFalse((run["store"] / "completion-repo-deps-L1-macos-latest").exists())
        self.assertFalse((run["store"] / "observation-repo-deps-L1-macos-latest").exists(),
                         "a cell with no case report earns no observation")
        audit = self.audit(run, run["result"])
        self.assertFalse(audit["runs_verdict"])
        # The status was written before completion refused, so the grid keeps
        # the companion step's success and names the missing record.
        self.assertEqual("PASS", self.cell_state(audit), audit["text"])
        self.assertIn("no completion record", audit["text"])
        # Had the producer somehow ended green, the audit itself refuses it.
        again = self.audit_again(run, "success")
        self.assertEqual(2, again["verdict"], again["verdict_output"])
        self.assertIn("completion-unproven", again["verdict_output"])
        gate = self.gate(run["result"])
        self.assertEqual(1, gate.returncode, gate.stdout + gate.stderr)

    def audit_again(self, run: dict, producers: str) -> dict:
        shutil.rmtree(self.root / "audit")
        return self.audit(run, producers)

    def test_the_projection_is_the_real_planners_cell_and_row(self) -> None:
        # The control: the projection changes no record it keeps, and both
        # documents are valid resolved plans.
        self.assertEqual([], schema.validate_resolved_plan(self.real_plan))
        self.assertEqual([], schema.validate_resolved_plan(self.plan))
        real = {(cell["package"], cell["environment"], cell["gate"]): cell for cell in self.real_plan["cells"]}
        (kept,) = self.plan["cells"]
        self.assertEqual(real[("repo-deps", "macos-latest", "L1")], kept)
        self.assertIn(self.ROW, self.real_plan["rows"]["root"]["test"])
        self.assertEqual([self.ROW], self.plan["rows"]["root"]["test"])
        self.assertTrue(kept["companions_only"])


if __name__ == "__main__":
    unittest.main()
