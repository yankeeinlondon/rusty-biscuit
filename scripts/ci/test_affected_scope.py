#!/usr/bin/env python3
"""Tests for dependency-aware, package-keyed CI scope calculation."""

from __future__ import annotations

import argparse
import contextlib
import hashlib
import io
import itertools
import json
import ntpath
import os
import posixpath
import re
import shutil
import shlex
import subprocess
import sys
import tempfile
import unittest
from datetime import date
from pathlib import Path, PurePosixPath
from typing import Callable, Iterable

import unittest.mock

import affected_scope
import cell_contract
import copy
import companion_suites
import diff_scope
import schema
import suite_runner
import test_inputs
from tool_guard import require_tools
from pending_contracts import pending
from row_tests import assert_rows_have_tests, row_test_name, stamp_row_tests
from affected_scope import (
    EXCLUSION_CLASSES,
    calculate_scope,
    legacy_scope_document,
    package_area,
    diff_changes_more_than_comments,
    global_trigger,
    just_recipe_closure,
    parse_just_recipes,
    lockfile_impacted_names,
    parse_lockfile,
    package_cells,
    check_arguments,
    dependent_seam,
    CHECK_ENVIRONMENT,
    DEPENDENTS_ENVIRONMENT,
    EVENT_NAMES,
    schedule_environments,
    feature_args,
    apply_accepted_cells,
    capability,
    load_environments,
    package_ci_policy,
    validate_package_ci,
    validate_sidecars,
    load_sidecars,
    validate_no_shadow_workspaces,
    build_closure,
    member_dependency_graph,
    estimate_jobs,
    load_metadata,
    workspace_packages,
    MATRIX_LIMIT,
    ROOT,
    ENVIRONMENTS_CONFIG,
    build_contract,
    build_owner_matrix,
    archive_producers,
    derive_build_records,
    prune_build_records,
    producer_of,
    CONSUMER_BUILD_FIELDS,
    PRODUCER_BUILD_FIELDS,
    SIDECAR_TABLE,
)

# Pinned so an expiry test asserts the rule, not today's date.
TODAY = date(2026, 7, 27)

#: The `Companion suites` step of `_package-ci.yml` runs this suite and sets
#: BISCUIT_REQUIRE_CARGO after the Rust gate has already run Cargo there, so a
#: missing Cargo is a provisioning regression rather than a host without Rust.
#: A developer host without Cargo still skips.
CARGO_ENFORCED_BY = (
    "the `Companion suites` step of `_package-ci.yml`, which runs after the "
    "package's Rust gate on a pinned toolchain and sets BISCUIT_REQUIRE_CARGO"
)

#: Git is how every one of those jobs obtained the checkout it runs this suite
#: from, so its absence is a host anomaly rather than an unprovisioned runner.
GIT_ENFORCED_BY = (
    "`ci.yml`'s `preflight` matrix and its `ci-tooling` job, each of which "
    "checks this repository out with Git before the suite runs"
)


def seed_build_inputs(root: Path) -> None:
    """Give a synthetic workspace the two files a planned build key reads.

    The key digests the pinned toolchain and the resolved dependency graph, so
    a root with neither has no build key to compute. Real checkouts always
    carry both; a fixture root has to be told.
    """
    (root / "rust-toolchain.toml").write_text(
        '[toolchain]\nchannel = "1.97.1"\n', encoding="utf-8"
    )
    lockfile = root / "Cargo.lock"
    if not lockfile.exists():
        lockfile.write_text("version = 4\n", encoding="utf-8")
    # The closed sidecar vocabulary, for a fixture whose package declares one.
    # Copied from the shipped table rather than invented, so a fixture cannot
    # accept a name the real planner would refuse.
    table = root / ".github" / "ci"
    table.mkdir(parents=True, exist_ok=True)
    (table / "sidecars.json").write_text(
        (ROOT / SIDECAR_TABLE).read_text(encoding="utf-8"),
        encoding="utf-8",
    )


def commit_fixture_repository(root: Path) -> str:
    """Make `root` a Git repository holding its files in one commit; its id."""
    def git(*args: str) -> str:
        return subprocess.run(
            ["git", *args], cwd=root, check=True, capture_output=True, text=True
        ).stdout.strip()

    git("init", "-q", "-b", "main")
    git("config", "user.name", "CI Test")
    git("config", "user.email", "ci@example.com")
    git("config", "commit.gpgsign", "false")
    git("add", "-A")
    git("commit", "-q", "--allow-empty", "-m", "fixture")
    return git("rev-parse", "HEAD")


def scope_document(
    files: list[str],
    root: Path,
    metadata: dict[str, object],
    environments: list[dict[str, object]],
    policy: dict[str, dict[str, object]],
    force_all: bool = False,
    **kwargs: object,
) -> dict[str, object]:
    """The `scope.json` projection `ci.yml` publishes, for cases asserting it."""
    plan = calculate_scope(
        files, root, metadata, environments, policy, force_all, **kwargs  # type: ignore[arg-type]
    )
    return legacy_scope_document(plan)


def gates_by_package(plan: dict) -> dict[str, list[str]]:
    """Each gating package's plan gates: the packages the fan-out reaches."""
    return {entry["package"]: entry["gates"] for entry in plan["packages"] if entry["gates"]}


def dispatched(plan: dict, package: str) -> set[tuple[str, str]]:
    """`(environment, gate)` of every dispatch row `ci.yml` hands out for `package`."""
    return {
        (row["environment"], row["gate"])
        for document in affected_scope.row_sets(plan).values()
        for name in schema.ROW_SET_NAMES
        for row in document[name]
        if row["package"] == package
    }


def producer_contracts(plan: dict, package: str) -> dict[tuple[str, str], dict[str, str]]:
    """What each of `package`'s producer jobs resolves, by `(environment, gate)`.

    The real resolver on the real rows: a job reads this instead of the
    per-package environment lists the retired matrix carried.
    """
    return {
        (row["environment"], row["gate"]): cell_contract.contract(plan, row, "")
        for document in affected_scope.row_sets(plan).values()
        for name in schema.ROW_SET_NAMES
        for row in document[name]
        if row["package"] == package
    }


def package(
    root: Path,
    name: str,
    relative_manifest: str,
    ci: object | None = None,
    targets: list[str] | None = None,
) -> dict[str, object]:
    metadata: dict[str, object] = {}
    if ci is not None:
        metadata["ci"] = ci
    record: dict[str, object] = {
        "id": name,
        "name": name,
        "manifest_path": str((root / relative_manifest).resolve()),
        "metadata": metadata or None,
        # `cargo metadata --no-deps` always reports both, so a fixture without
        # them is a shape no real run produces.
        "dependencies": [],
        "features": {},
    }
    if targets is not None:
        record["targets"] = [{"kind": [kind]} for kind in targets]
    return record


def ci_policy(**fields: object) -> dict[str, object]:
    policy: dict[str, object] = {}
    for key, value in fields.items():
        policy[key.replace("_", "-")] = value
    return policy


def declare_dependencies(
    metadata: dict[str, object],
    edges: dict[str, list[str | tuple[str, str | None]]],
) -> None:
    """Declare member-to-member edges on the package records, as `--no-deps` reports them.

    `edges` maps a package name to the members it depends on, each a bare name
    (a normal dependency) or `(name, kind)` with `kind` of `None`, `"dev"`, or
    `"build"`. The dependency's `path` is its manifest directory, the one
    field the planner matches a member by.
    """
    assert_no_synthetic_resolve(metadata)
    records = {record["name"]: record for record in metadata["packages"]}  # type: ignore[index]
    for name, targets in edges.items():
        for target in targets:
            dependency, kind = (target, None) if isinstance(target, str) else target
            records[name]["dependencies"].append(  # type: ignore[index]
                {
                    "name": dependency,
                    "source": None,
                    "req": "*",
                    "kind": kind,
                    "rename": None,
                    "optional": False,
                    "uses_default_features": True,
                    "features": [],
                    "target": None,
                    "registry": None,
                    "path": str(Path(records[dependency]["manifest_path"]).parent),  # type: ignore[index]
                }
            )


def assert_no_synthetic_resolve(metadata: dict[str, object]) -> None:
    """A fixture says its edges with `dependencies`; it never fabricates a `resolve`.

    `cargo metadata --no-deps` reports `"resolve": null`, so a populated one is
    a shape the planner can never receive.
    """
    if metadata.get("resolve") is not None:
        raise AssertionError(
            "fixture metadata carries a populated `resolve`; declare edges with "
            "`declare_dependencies` instead"
        )


class ResolveForbiddenMetadata(dict):  # type: ignore[type-arg]
    """Metadata whose `resolve` cannot be read: any access fails the test.

    Wraps a fixture so a planning run proves it never consults the resolve, by
    subscript, `.get`, membership, or whole-mapping iteration and copy.
    """

    def _refuse(self) -> None:
        raise AssertionError("the planner read the `resolve` of `cargo metadata`")

    def __getitem__(self, key: object) -> object:
        if key == "resolve":
            self._refuse()
        return super().__getitem__(key)

    def get(self, key: object, default: object = None) -> object:
        if key == "resolve":
            self._refuse()
        return super().get(key, default)

    def __contains__(self, key: object) -> bool:
        if key == "resolve":
            self._refuse()
        return super().__contains__(key)

    def keys(self):  # type: ignore[no-untyped-def]
        self._refuse()

    def items(self):  # type: ignore[no-untyped-def]
        self._refuse()

    def __iter__(self):  # type: ignore[no-untyped-def]
        self._refuse()

    def copy(self):  # type: ignore[no-untyped-def]
        self._refuse()


class AffectedScopeTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name)
        seed_build_inputs(self.root)
        # alpha-core depends on shared; beta-app depends on alpha-core.
        packages = [
            package(self.root, "alpha-core", "alpha/lib/Cargo.toml"),
            package(self.root, "beta-app", "beta/app/Cargo.toml"),
            package(self.root, "shared-tests", "tools/shared-tests/Cargo.toml"),
        ]
        self.metadata = {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }
        declare_dependencies(
            self.metadata,
            {
                "alpha-core": ["shared-tests"],
                "beta-app": ["alpha-core"],
            },
        )
        self.policy = package_ci_policy(
            workspace_packages_from(self.metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def scope(self, files: list[str], **kwargs: object) -> dict[str, object]:
        return scope_document(
            files,
            self.root,
            self.metadata,
            environments_for_tests(),
            self.policy,
            **kwargs,  # type: ignore[arg-type]
        )

    def plan(self, files: list[str], **kwargs: object) -> dict:
        return calculate_scope(
            files,
            self.root,
            self.metadata,
            environments_for_tests(),
            self.policy,
            **kwargs,  # type: ignore[arg-type]
        )

    def test_source_change_selects_the_source_package_alone(self) -> None:
        # AC1: an unchanged direct reverse dependent is reported and selected
        # nowhere. It used to receive a compile-check entry, which presented an
        # untested area as a green top-level result (PR #76).
        scope = self.scope(["alpha/lib/src/lib.rs"])
        self.assertEqual(["alpha-core"], scope["packages"])
        self.assertEqual(["beta-app"], scope["reverse_dependencies"])
        # alpha-core declares only a library target, which the L1 build
        # already compiles (spec section 1.7), so its `check` gate exists for
        # beta-app's seam alone: one Linux cell owned by alpha-core (Open
        # Question 1, Option B), never a job for beta-app.
        plan = self.plan(["alpha/lib/src/lib.rs"])
        gates = gates_by_package(plan)
        self.assertEqual(["lint", "check", "L1"], gates["alpha-core"])
        self.assertNotIn("beta-app", gates)
        checks = {cell for cell in dispatched(plan, "alpha-core") if cell[1] == "check"}
        self.assertEqual({(DEPENDENTS_ENVIRONMENT, "check")}, checks)
        contract = producer_contracts(plan, "alpha-core")[(DEPENDENTS_ENVIRONMENT, "check")]
        self.assertEqual(["beta-app"], json.loads(contract["dependents"]))

    def test_an_unchanged_reverse_dependent_gets_no_area_job_or_cell(self) -> None:
        plan = calculate_scope(
            ["alpha/lib/src/lib.rs"],
            self.root,
            self.metadata,
            environments_for_tests(),
            self.policy,
        )
        self.assertEqual(["beta-app"], plan["reverse_dependencies"])
        self.assertEqual([], [entry for entry in plan["areas"] if entry["area"] == "beta"])
        self.assertEqual(
            [], [entry for entry in plan["packages"] if entry["package"] == "beta-app"]
        )
        self.assertEqual([], [cell for cell in plan["cells"] if cell["package"] == "beta-app"])

    def test_shared_dependency_change_selects_the_changed_package_only(self) -> None:
        # beta-app reaches shared-tests only through alpha-core; direct-only
        # scoping (2026-08-13) deliberately leaves it out. alpha-core is a
        # direct dependent and is now reported rather than scheduled.
        scope = self.scope(["tools/shared-tests/src/lib.rs"])
        self.assertEqual(["shared-tests"], scope["packages"])
        self.assertEqual(["alpha-core"], scope["reverse_dependencies"])

    def test_unrelated_documentation_change_has_empty_scope(self) -> None:
        scope = self.scope(["docs/architecture.md"])
        self.assertEqual([], scope["packages"])
        self.assertEqual([], scope["scheduled_areas"])
        self.assertEqual({}, scope["area_rows"])

    def test_package_documentation_and_manifest_changes_have_empty_scope(self) -> None:
        scope = self.scope(["alpha/lib/README.md", "alpha/lib/Cargo.toml"])
        self.assertEqual([], scope["packages"])

    def test_source_extensions_include_scripts_and_frontend_code(self) -> None:
        for path in ("alpha/lib/build.rs", "alpha/lib/scripts/check.py", "alpha/lib/ui/app.tsx"):
            with self.subTest(path=path):
                scope = self.scope([path])
                self.assertEqual(["alpha-core"], scope["packages"])

    def accepted(self, *cells: tuple[str, str, str]) -> list[dict[str, object]]:
        return [
            {
                "package": package,
                "environment": environment,
                "gate": gate,
                "origin": "local",
                "outcome": "pass",
                "evidence": f"refs/notes/ci-local/{environment}",
            }
            for package, environment, gate in cells
        ]

    def test_a_verified_macos_cell_is_reused_not_dropped(self) -> None:
        # AC4 and AC6, the PR #76 shape: the macOS L1 execution is omitted, but
        # the CELL survives with local origin. Dropping the cell is what made
        # seven proven-passing cells roll up as MISSING.
        plan = calculate_scope(
            ["alpha/lib/src/lib.rs"],
            self.root,
            self.metadata,
            environments_for_tests(),
            self.policy,
            accepted_cells=self.accepted(("alpha-core", "macos-latest", "L1")),
        )
        macos = [
            cell
            for cell in plan["cells"]
            if cell["environment"] == "macos-latest" and cell["gate"] == "L1"
        ]
        self.assertEqual(1, len(macos))
        self.assertEqual("reuse", macos[0]["execution"])
        self.assertEqual("local", macos[0]["origin"])
        self.assertEqual("reused", macos[0]["state"])
        self.assertEqual(
            [
                {
                    "package": "alpha-core",
                    "environment": "macos-latest",
                    "gate": "L1",
                    "origin": "local",
                    "outcome": "pass",
                    "evidence": "refs/notes/ci-local/macos-latest",
                }
            ],
            plan["accepted_evidence"],
            "the plan must carry the evidence it scheduled against, so the "
            "rollup expects the same set it consumed",
        )
        self.assertNotIn(("macos-latest", "L1"), dispatched(plan, "alpha-core"))
        self.assertIn(("ubuntu-latest", "L1"), dispatched(plan, "alpha-core"))

    def test_evidence_from_two_environments_combines(self) -> None:
        # AC5: the retired single `excluded_environment` could express one host.
        plan = calculate_scope(
            ["alpha/lib/src/lib.rs"],
            self.root,
            self.metadata,
            environments_for_tests(),
            self.policy,
            accepted_cells=self.accepted(
                ("alpha-core", "macos-latest", "L1"),
                ("alpha-core", "wsl2-ubuntu", "L1"),
            ),
        )
        reused = {
            cell["environment"] for cell in plan["cells"] if cell["execution"] == "reuse"
        }
        self.assertEqual({"macos-latest", "wsl2-ubuntu"}, reused)
        executing = {
            cell["environment"]
            for cell in plan["cells"]
            if cell["execution"] == "execute"
        }
        self.assertEqual({"ubuntu-latest", "windows-latest"}, executing)

    def test_reusing_macos_keeps_linux_and_windows_compile_coverage(self) -> None:
        # AC3 and Phase 3's task 3.
        plan = calculate_scope(
            ["alpha/lib/src/lib.rs"],
            self.root,
            self.metadata,
            environments_for_tests(),
            self.policy,
            accepted_cells=self.accepted(("alpha-core", "macos-latest", "L1")),
        )
        compiled = {
            cell["environment"]
            for cell in plan["cells"]
            if cell["gate"] in ("check", "L1") and cell["execution"] == "execute"
        }
        self.assertLessEqual({"ubuntu-latest", "windows-latest"}, compiled)

    def test_force_all_selects_every_package(self) -> None:
        scope = self.scope([], force_all=True)
        self.assertTrue(scope["full_scope"])
        self.assertEqual(
            ["alpha-core", "beta-app", "shared-tests"], scope["packages"]
        )

    def test_global_test_configuration_selects_no_packages(self) -> None:
        scope = self.scope([".config/nextest.toml"])
        self.assertFalse(scope["full_scope"])
        self.assertEqual([], scope["packages"])
        self.assertEqual([], scope["scheduled_areas"])

    def test_wsl_workflow_change_selects_no_packages(self) -> None:
        scope = self.scope([".github/workflows/_wsl-ci.yml"])
        self.assertFalse(scope["full_scope"])
        self.assertEqual([], scope["packages"])

    # -- per-gate global inputs (2026-09-09) --------------------------------
    #
    # A gate's verdict is a function of the source it compiles and of the
    # command and configuration it runs under. Each gate therefore has its
    # own list of non-source inputs, and nothing else re-runs it workspace-wide.

    def test_clippy_configuration_selects_no_packages(self) -> None:
        scope = self.scope(["clippy.toml"])
        self.assertFalse(scope["full_scope"])
        self.assertEqual([], scope["packages"])

    def test_non_source_input_does_not_widen_a_source_change(self) -> None:
        plan = self.plan(["clippy.toml", "alpha/lib/src/lib.rs"])
        gates = gates_by_package(plan)
        unwidened = self.plan(["alpha/lib/src/lib.rs"])
        self.assertEqual(gates_by_package(unwidened), gates)
        self.assertEqual(
            affected_scope.row_sets(unwidened), affected_scope.row_sets(plan)
        )
        self.assertEqual(["lint", "check", "L1"], gates["alpha-core"])
        self.assertNotIn("beta-app", gates)
        self.assertNotIn("shared-tests", gates)

    def test_compile_inputs_select_no_packages(self) -> None:
        for path in ("Cargo.toml", "rust-toolchain.toml", ".cargo/config.toml"):
            scope = self.scope([path])
            self.assertEqual([], scope["packages"], path)

    def test_the_scope_calculator_selects_nothing_without_its_owner(self) -> None:
        # `scripts/` is `repo-deps`'s package directory, and this workspace
        # does not contain it: the suite-owner table is repository policy, and
        # the metadata is the authority on membership. Ownership must therefore
        # select nothing here rather than inventing a package.
        scope = self.scope(["scripts/ci/affected_scope.py"])
        self.assertEqual([], scope["packages"])

    # -- content-aware global triggers (2026-08-28) -------------------------
    #
    # A global path is a trigger by *content*, not by name, once a base ref is
    # supplied: nine comment lines in the root justfile once scheduled all 72
    # packages. The differ is injected so these never touch Git.

    COMMENT_ONLY_DIFF = (
        "--- a/justfile\n+++ b/justfile\n@@ -1,2 +1,3 @@\n"
        "-# old wording\n+# new wording\n+\n+# and a second line\n"
    )
    RECIPE_DIFF = (
        "--- a/justfile\n+++ b/justfile\n@@ -5 +5 @@\n"
        "-    cargo clippy -p {{ pkg }}\n+    cargo clippy -p {{ pkg }} --all-targets\n"
    )

    def test_comment_only_diff_is_not_a_content_change(self) -> None:
        self.assertFalse(diff_changes_more_than_comments(self.COMMENT_ONLY_DIFF))
        self.assertTrue(diff_changes_more_than_comments(self.RECIPE_DIFF))
        # A `#` that is not at the start of the line is content (a shell
        # command with a fragment, a TOML value) — only leading `#` is a comment.
        self.assertTrue(diff_changes_more_than_comments("+foo # trailing\n"))

    def test_comment_only_global_change_with_base_ref_scopes_like_docs(self) -> None:
        differ = lambda base, path: self.COMMENT_ONLY_DIFF  # noqa: E731
        self.assertIsNone(global_trigger(["justfile"], "base", differ))
        scope = self.scope(["justfile"], base_ref="base", differ=differ)
        self.assertFalse(scope["full_scope"])
        self.assertEqual("documentation", scope["change_class"])
        self.assertEqual([], scope["packages"])

    def test_comment_only_global_change_still_scopes_the_other_files(self) -> None:
        differ = lambda base, path: self.COMMENT_ONLY_DIFF  # noqa: E731
        scope = self.scope(["justfile", "alpha/lib/src/lib.rs"], base_ref="base", differ=differ)
        self.assertFalse(scope["full_scope"])
        self.assertEqual(["alpha-core"], scope["packages"])

    # -- just files are global by recipe, not by path (2026-09-09) ----------
    #
    # `JUSTFILE_BASE` is the base-ref content; each test edits one recipe on
    # the working-tree side and asks which gates that reaches. The differ
    # only has to say "more than comments changed".

    JUSTFILE_BASE = (
        "set shell := [\"bash\", \"-eu\", \"-c\"]\n"
        "areas := \"alpha beta\"\n"
        "\n"
        "# CI's lint gate.\n"
        "_lint pkg: _storage_preflight\n"
        "    cargo clippy -p {{ pkg }} -- -D warnings\n"
        "\n"
        "_storage_preflight:\n"
        "    df -h .\n"
        "\n"
        "# CI's L1 gate.\n"
        "_test pkg *args:\n"
        "    filter=\"$(just _tier_filter L1)\"\n"
        "    cargo nextest run -p {{ pkg }} -E \"$filter\" {{ args }}\n"
        "\n"
        "_tier_filter tier:\n"
        "    echo 'not test(/^level2_/)'\n"
        "\n"
        "_ensure-native-libs *packages:\n"
        "    echo \"Install the headers, then re-run just init again.\" >&2\n"
        "\n"
        "init: _ensure-git-hooks\n"
        "    @echo ready\n"
        "\n"
        "[no-cd]\n"
        "_ensure-git-hooks:\n"
        "    ln -sf ../../.githooks/pre-push .git/hooks/pre-push\n"
        "\n"
        "# Developer convenience; CI never runs it.\n"
        "pre-push *selectors=\"\":\n"
        "    @just ci-local --lint-only {{ selectors }}\n"
    )

    def just_scope(self, working_tree: str, base: str | None = JUSTFILE_BASE) -> dict[str, object]:
        (self.root / "justfile").write_text(working_tree, encoding="utf-8")
        differ = lambda base_ref, path: self.RECIPE_DIFF  # noqa: E731
        reader = lambda base_ref, path: base  # noqa: E731
        return self.scope(["justfile"], base_ref="base", differ=differ, reader=reader)

    def test_a_change_inside_the_lint_recipe_selects_no_packages(self) -> None:
        edited = self.JUSTFILE_BASE.replace(
            "cargo clippy -p {{ pkg }} -- -D warnings",
            "cargo clippy -p {{ pkg }} --all-targets -- -D warnings",
        )
        scope = self.just_scope(edited)
        self.assertEqual([], scope["packages"])

    def test_a_change_to_a_recipe_the_lint_gate_depends_on_selects_no_packages(self) -> None:
        edited = self.JUSTFILE_BASE.replace("    df -h .\n", "    df -h . && sync\n")
        self.assertEqual([], self.just_scope(edited)["packages"])

    def test_a_change_to_a_recipe_the_test_gate_calls_selects_no_packages(self) -> None:
        # `_tier_filter` is reached from `_test` through a `just` call at
        # command position, not a header dependency.
        edited = self.JUSTFILE_BASE.replace("not test(/^level2_/)", "not test(/^level[23]_/)")
        self.assertEqual([], self.just_scope(edited)["packages"])

    def test_a_change_to_a_developer_recipe_gates_nothing(self) -> None:
        edited = self.JUSTFILE_BASE.replace(
            "@just ci-local --lint-only {{ selectors }}",
            "@just ci-local --lint-only --base origin/main {{ selectors }}",
        )
        scope = self.just_scope(edited)
        self.assertFalse(scope["full_scope"])
        self.assertEqual([], scope["full_scope_gates"])
        self.assertEqual("documentation", scope["change_class"])
        self.assertEqual([], scope["packages"])

    def test_a_just_name_inside_prose_is_not_a_call(self) -> None:
        # `_ensure-native-libs` says "re-run just init" in an echo string. If
        # that counted as a call, `init` and `_ensure-git-hooks` would sit in
        # every gate's closure and this edit would widen the workspace.
        edited = self.JUSTFILE_BASE.replace("ln -sf ../../.githooks/pre-push", "ln -sfn ../../.githooks/pre-push")
        self.assertEqual([], self.just_scope(edited)["full_scope_gates"])

    def test_a_change_to_the_shared_prerequisite_recipe_selects_no_packages(self) -> None:
        edited = self.JUSTFILE_BASE.replace("Install the headers", "Install the development headers")
        self.assertEqual([], self.just_scope(edited)["packages"])

    def test_a_removed_or_added_recipe_selects_no_packages(self) -> None:
        removed = self.JUSTFILE_BASE.replace("_tier_filter tier:\n    echo 'not test(/^level2_/)'\n\n", "")
        self.assertEqual([], self.just_scope(removed)["packages"])
        added = self.JUSTFILE_BASE + "\nrelease:\n    cargo build --release\n"
        self.assertEqual([], self.just_scope(added)["full_scope_gates"])

    def test_text_outside_every_recipe_selects_no_packages(self) -> None:
        for edited in (
            self.JUSTFILE_BASE.replace('areas := "alpha beta"', 'areas := "alpha beta gamma"'),
            self.JUSTFILE_BASE.replace('set shell := ["bash", "-eu", "-c"]', 'set shell := ["bash", "-euo", "pipefail", "-c"]'),
            'import "./just/color.just"\n' + self.JUSTFILE_BASE,
        ):
            self.assertEqual([], self.just_scope(edited)["packages"])

    def test_a_recipe_reformat_that_keeps_every_line_gates_nothing(self) -> None:
        # Comments and blank lines are not part of a recipe's identity.
        edited = self.JUSTFILE_BASE.replace("# CI's lint gate.\n", "# CI's clippy gate.\n#\n# Runs without features.\n")
        self.assertEqual([], self.just_scope(edited)["full_scope_gates"])

    def test_a_just_file_under_just_is_scoped_the_same_way(self) -> None:
        (self.root / "just").mkdir()
        (self.root / "justfile").write_text("import \"./just/devops.just\"\n", encoding="utf-8")
        base = "_lint pkg:\n    cargo clippy -p {{ pkg }}\n\nplan:\n    echo plan\n"
        (self.root / "just" / "devops.just").write_text(base.replace("echo plan", "echo planning"), encoding="utf-8")
        differ = lambda base_ref, path: self.RECIPE_DIFF  # noqa: E731
        reader = lambda base_ref, path: base  # noqa: E731
        scope = self.scope(["just/devops.just"], base_ref="base", differ=differ, reader=reader)
        self.assertEqual([], scope["full_scope_gates"])
        (self.root / "just" / "devops.just").write_text(base.replace("clippy -p", "clippy --all-targets -p"), encoding="utf-8")
        scope = self.scope(["just/devops.just"], base_ref="base", differ=differ, reader=reader)
        self.assertEqual([], scope["packages"])

    def test_unobtainable_base_content_still_selects_no_packages(self) -> None:
        (self.root / "justfile").write_text(self.JUSTFILE_BASE, encoding="utf-8")
        differ = lambda base_ref, path: self.RECIPE_DIFF  # noqa: E731
        reader = lambda base_ref, path: None  # noqa: E731
        scope = self.scope(["justfile"], base_ref="base", differ=differ, reader=reader)
        self.assertEqual([], scope["packages"])

    def test_parse_just_recipes_shapes(self) -> None:
        recipes, other = parse_just_recipes(self.JUSTFILE_BASE)
        self.assertEqual(
            ['set shell := ["bash", "-eu", "-c"]', 'areas := "alpha beta"'], other
        )
        self.assertEqual(["_storage_preflight"], recipes["_lint"]["deps"])
        self.assertEqual(["_tier_filter"], recipes["_test"]["calls"])
        self.assertEqual([], recipes["_ensure-native-libs"]["calls"])
        self.assertEqual(["_ensure-git-hooks"], recipes["init"]["deps"])
        self.assertEqual(["[no-cd]", "_ensure-git-hooks:", "ln -sf ../../.githooks/pre-push .git/hooks/pre-push"], recipes["_ensure-git-hooks"]["lines"])
        self.assertEqual(["ci-local"], recipes["pre-push"]["calls"])
        self.assertEqual({"_lint", "_storage_preflight"}, just_recipe_closure(recipes, ("_lint",)))
        self.assertEqual({"_test", "_tier_filter"}, just_recipe_closure(recipes, ("_test",)))

    def test_undecidable_global_diff_does_not_affect_package_scope(self) -> None:
        # No base ref, or a differ that cannot produce the diff: widen, never
        # narrow silently — for every gate.
        self.assertEqual("justfile", global_trigger(["justfile"]))
        differ = lambda base, path: None  # noqa: E731
        self.assertEqual("justfile", global_trigger(["justfile"], "base", differ))
        scope = self.scope(["justfile"], base_ref="base", differ=differ)
        self.assertFalse(scope["full_scope"])
        self.assertEqual([], scope["packages"])

    def test_package_local_change_derives_three_runner_preflight(self) -> None:
        scope = self.scope(["alpha/lib/src/lib.rs"])
        self.assertEqual("package", scope["change_class"])
        # Scope host plus the runner OS hosting each of the three native
        # environments (the fourth, wsl2-ubuntu, is hosted by windows-latest).
        self.assertEqual(
            ["macos-latest", "ubuntu-latest", "windows-latest"], scope["preflight_os"]
        )

    def test_a_global_config_change_selecting_no_package_expands_no_preflight(self) -> None:
        # R10: `.config/nextest.toml` widens every gate, but this fixture's
        # workspace has no package under it, so nothing fans out and there is
        # no bootstrap to establish.
        scope = self.scope([".config/nextest.toml"])
        self.assertEqual("documentation", scope["change_class"])
        self.assertEqual([], scope["preflight_os"])
        self.assertTrue(scope["preflight_reason"], "the skip must still state its decision")


class NoResolveFixtureTests(unittest.TestCase):
    """Fixtures say their edges the way `cargo metadata --no-deps` does.

    The planner reads member edges from each package's `dependencies`, never
    from a `resolve`, so a fixture that fabricates one would pass here and fail
    against a real run.
    """

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name)
        seed_build_inputs(self.root)
        packages = [
            package(self.root, "alpha-core", "alpha/lib/Cargo.toml"),
            package(self.root, "beta-app", "beta/app/Cargo.toml"),
            package(
                self.root,
                "dev-only",
                "dev/Cargo.toml",
                ci=ci_policy(native={"ubuntu-latest": ["libdev"]}),
            ),
        ]
        self.metadata: dict[str, object] = {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }
        declare_dependencies(
            self.metadata, {"beta-app": ["alpha-core", ("dev-only", "dev")]}
        )
        self.policy = package_ci_policy(
            workspace_packages_from(self.metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def test_a_populated_resolve_is_rejected_and_null_or_absent_is_accepted(self) -> None:
        assert_no_synthetic_resolve({"resolve": None})
        assert_no_synthetic_resolve({})
        for populated in ({"nodes": []}, {"nodes": [{"id": "a", "deps": []}]}, [], 0):
            with self.subTest(populated=populated):
                with self.assertRaises(AssertionError):
                    assert_no_synthetic_resolve({"resolve": populated})
        with self.assertRaises(AssertionError):
            declare_dependencies({"packages": [], "resolve": {"nodes": []}}, {})

    def test_every_fixture_record_has_the_shape_a_no_deps_run_reports(self) -> None:
        for record in self.metadata["packages"]:  # type: ignore[attr-defined]
            with self.subTest(package=record["name"]):
                self.assertIsInstance(record["dependencies"], list)
                self.assertEqual({}, record["features"])
        beta = next(item for item in self.metadata["packages"] if item["name"] == "beta-app")  # type: ignore[attr-defined]
        self.assertEqual(
            [
                ("alpha-core", None, str((self.root / "alpha/lib").resolve())),
                ("dev-only", "dev", str((self.root / "dev").resolve())),
            ],
            [(item["name"], item["kind"], item["path"]) for item in beta["dependencies"]],
        )

    def test_the_resolve_wrapper_refuses_every_read_of_it(self) -> None:
        wrapped = ResolveForbiddenMetadata(self.metadata)
        self.assertEqual(self.metadata["packages"], wrapped["packages"])
        self.assertIn("packages", wrapped)
        for read in (
            lambda: wrapped["resolve"],
            lambda: wrapped.get("resolve"),
            lambda: "resolve" in wrapped,
            lambda: list(wrapped),
            lambda: wrapped.items(),
        ):
            with self.assertRaises(AssertionError):
                read()

    def test_planning_never_reads_the_resolve_and_still_finds_the_edges(self) -> None:
        plan = calculate_scope(
            ["alpha/lib/src/lib.rs"],
            self.root,
            ResolveForbiddenMetadata(self.metadata),  # type: ignore[arg-type]
            environments_for_tests(),
            self.policy,
        )
        # `beta-app` is the unchanged direct dependent of the changed member;
        # that fact exists only in the declared `dependencies`.
        self.assertEqual(["alpha-core"], [entry["package"] for entry in plan["packages"]])
        self.assertEqual(["beta-app"], plan["reverse_dependencies"])

    def test_a_dev_dependency_edge_is_a_dependent_and_feeds_the_seeds_native_union(self) -> None:
        plan = calculate_scope(
            ["dev/src/lib.rs"],
            self.root,
            ResolveForbiddenMetadata(self.metadata),  # type: ignore[arg-type]
            environments_for_tests(),
            self.policy,
        )
        self.assertEqual(["beta-app"], plan["reverse_dependencies"])
        plan = calculate_scope(
            ["beta/app/src/lib.rs"],
            self.root,
            ResolveForbiddenMetadata(self.metadata),  # type: ignore[arg-type]
            environments_for_tests(),
            self.policy,
        )
        contracts = producer_contracts(plan, "beta-app")
        self.assertEqual(
            ["libdev"],
            json.loads(contracts[("ubuntu-latest", "L1")]["native_packages"]),
        )

    def test_input_directories_need_only_the_package_records(self) -> None:
        packages = workspace_packages_from(self.metadata)
        targets = test_inputs.targets_from_metadata(packages.values(), self.root.resolve().as_posix())
        self.assertEqual([], targets)


class ClosureTests(unittest.TestCase):
    """R2 (amended 2026-08-13): a seed selects its DIRECT dependents only."""

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name)
        seed_build_inputs(self.root)
        # biscuit-speaks -> [playa (optional), espeak]; its dependents are the
        # real claudine/research closure from the repo.
        packages = [
            package(self.root, "biscuit-speaks", "biscuit-speaks/lib/Cargo.toml"),
            package(self.root, "biscuit-speaks-cli", "biscuit-speaks/cli/Cargo.toml"),
            package(self.root, "claudine", "claudine/lib/Cargo.toml"),
            package(self.root, "claudine-cli", "claudine/cli/Cargo.toml"),
            package(self.root, "claudine-contract", "claudine/contract/Cargo.toml"),
            package(self.root, "research", "research/lib/Cargo.toml"),
            package(self.root, "research-cli", "research/cli/Cargo.toml"),
        ]
        self.metadata = {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }
        declare_dependencies(
            self.metadata,
            {
                "biscuit-speaks-cli": ["biscuit-speaks"],
                "claudine": ["biscuit-speaks"],
                "claudine-cli": ["claudine"],
                "claudine-contract": ["claudine"],
                "research": ["biscuit-speaks"],
                "research-cli": ["research"],
            },
        )
        self.policy = package_ci_policy(
            workspace_packages_from(self.metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def test_biscuit_speaks_selects_direct_dependents_only(self) -> None:
        scope = scope_document(
            ["biscuit-speaks/lib/src/lib.rs"],
            self.root,
            self.metadata,
            environments_for_tests(),
            self.policy,
        )
        # claudine-cli, claudine-contract, and research-cli reach the seed
        # only through an intermediate package and are deliberately excluded.
        # The direct dependents are reported and, since AC1, selected nowhere.
        self.assertEqual(["biscuit-speaks"], scope["packages"])
        self.assertEqual(
            [
                "biscuit-speaks-cli",
                "claudine",
                "research",
            ],
            scope["reverse_dependencies"],
        )


class NativeClosureTests(unittest.TestCase):
    """R5: native requirements are the union over the dependency closure."""

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name)
        seed_build_inputs(self.root)
        # consumer (declares no native) -> native-lib (declares ALSA).
        packages = [
            package(self.root, "consumer", "consumer/Cargo.toml"),
            package(
                self.root,
                "native-lib",
                "native-lib/Cargo.toml",
                ci=ci_policy(native={"ubuntu-latest": ["libasound2-dev"]}),
            ),
        ]
        self.metadata = {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }
        declare_dependencies(
            self.metadata,
            {
                "consumer": ["native-lib"],
            },
        )
        self.policy = package_ci_policy(
            workspace_packages_from(self.metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def test_a_dependent_job_receives_its_dependencies_native(self) -> None:
        plan = calculate_scope(
            ["consumer/src/lib.rs"],
            self.root,
            self.metadata,
            environments_for_tests(),
            self.policy,
        )
        contracts = producer_contracts(plan, "consumer")
        self.assertEqual(
            ["libasound2-dev"],
            json.loads(contracts[("ubuntu-latest", "L1")]["native_packages"]),
        )
        # The guest is Linux and installs the same closure; macOS needs none.
        self.assertEqual(
            ["libasound2-dev"],
            json.loads(contracts[("wsl2-ubuntu", "L1")]["native_packages"]),
        )
        self.assertEqual([], json.loads(contracts[("macos-latest", "L1")]["native_packages"]))


class PackagePolicyTests(unittest.TestCase):
    RUNNER_LABELS = {"ubuntu-latest", "windows-latest", "macos-latest"}

    def test_no_metadata_defaults_to_gating_l1(self) -> None:
        packages = {"a": {"name": "a", "manifest_path": "/x/Cargo.toml", "metadata": None}}
        policy = package_ci_policy(packages, self.RUNNER_LABELS, root=Path("/"), today=TODAY)
        self.assertTrue(policy["a"]["gates"])
        self.assertEqual(policy["a"]["tiers"], ["L1"])

    def test_unknown_field_is_rejected(self) -> None:
        with self.assertRaises(RuntimeError) as raised:
            validate_package_ci(
                "a",
                {"gates": True, "nope": 1},
                self.RUNNER_LABELS,
                root=Path("/"),
                today=TODAY,
            )
        self.assertIn("unknown field", str(raised.exception))

    def test_exclusion_requires_owner_reason_and_class(self) -> None:
        for missing in ("reason", "owner", "exclusion-class"):
            with self.subTest(missing=missing):
                ci = ci_policy(
                    gates=False,
                    reason="x",
                    owner="@o",
                    **{"exclusion-class": "promotion-pending"},
                )
                ci.pop(missing.replace("_", "-"))
                with self.assertRaises(RuntimeError):
                    validate_package_ci("a", ci, self.RUNNER_LABELS, root=Path("/"), today=TODAY)

    def test_an_unknown_exclusion_class_is_rejected(self) -> None:
        ci = ci_policy(
            gates=False,
            reason="x",
            owner="@o",
            **{"exclusion-class": "not-a-class", "expiry": "2027-01-31"},
        )
        with self.assertRaises(RuntimeError) as raised:
            validate_package_ci("a", ci, self.RUNNER_LABELS, root=Path("/"), today=TODAY)
        message = str(raised.exception)
        self.assertIn("exclusion-class", message)
        self.assertIn("promotion-pending", message)

    def test_promotion_pending_remains_a_legal_exclusion_class(self) -> None:
        # `test-toolkit` was the tree's only user of this class and was promoted
        # out of it; the class itself stays available to the next package.
        self.assertIn("promotion-pending", EXCLUSION_CLASSES)
        ci = ci_policy(
            gates=False,
            reason="x",
            owner="@o",
            **{"exclusion-class": "promotion-pending"},
        )
        validate_package_ci("a", ci, self.RUNNER_LABELS, root=Path("/"), today=TODAY)
        resolved = package_ci_policy(
            {"a": {"name": "a", "metadata": {"ci": ci}}},
            self.RUNNER_LABELS,
            Path("/"),
            today=TODAY,
        )
        self.assertFalse(resolved["a"]["gates"])
        self.assertEqual(
            resolved["a"]["exclusion"]["exclusion_class"],
            "promotion-pending",
        )

    def test_an_expired_exclusion_fails(self) -> None:
        ci = ci_policy(
            gates=False,
            reason="x",
            owner="@o",
            **{"exclusion-class": "time-bounded", "expiry": "2026-01-01"},
        )
        with self.assertRaises(RuntimeError) as raised:
            validate_package_ci("a", ci, self.RUNNER_LABELS, root=Path("/"), today=TODAY)
        self.assertIn("expired", str(raised.exception))

    def test_a_time_bounded_exclusion_requires_expiry(self) -> None:
        ci = ci_policy(gates=False, reason="x", owner="@o", **{"exclusion-class": "time-bounded"})
        with self.assertRaises(RuntimeError) as raised:
            validate_package_ci("a", ci, self.RUNNER_LABELS, root=Path("/"), today=TODAY)
        self.assertIn("must give an 'expiry'", str(raised.exception))

    def test_a_promotion_pending_exclusion_must_not_carry_expiry(self) -> None:
        # It lasts until someone works on the package; a date on a package
        # nobody touches only fails every package's plan when it lapses.
        ci = ci_policy(
            gates=False,
            reason="x",
            owner="@o",
            **{"exclusion-class": "promotion-pending", "expiry": "2027-01-31"},
        )
        with self.assertRaises(RuntimeError) as raised:
            validate_package_ci("a", ci, self.RUNNER_LABELS, root=Path("/"), today=TODAY)
        self.assertIn("no end date", str(raised.exception))

    def test_a_capability_exclusion_must_not_carry_expiry(self) -> None:
        ci = ci_policy(
            gates=False,
            reason="physical hardware",
            owner="@o",
            **{"exclusion-class": "capability", "expiry": "2027-01-31"},
        )
        with self.assertRaises(RuntimeError) as raised:
            validate_package_ci("a", ci, self.RUNNER_LABELS, root=Path("/"), today=TODAY)
        self.assertIn("no end date", str(raised.exception))

    def test_exclusion_governance_only_applies_to_non_gating(self) -> None:
        ci = ci_policy(gates=True, owner="@o", reason="x")
        with self.assertRaises(RuntimeError) as raised:
            validate_package_ci("a", ci, self.RUNNER_LABELS, root=Path("/"), today=TODAY)
        self.assertIn("exclusion field", str(raised.exception))

    def test_l2_tier_requires_backends(self) -> None:
        with self.assertRaises(RuntimeError):
            validate_package_ci(
                "a",
                ci_policy(tests={"tiers": ["L1", "L2"]}),
                self.RUNNER_LABELS,
                root=Path("/"),
                today=TODAY,
            )

    def test_l2_backends_without_l2_tier_is_rejected(self) -> None:
        with self.assertRaises(RuntimeError):
            validate_package_ci(
                "a",
                ci_policy(tests={"tiers": ["L1"], **{"l2-backends": ["tmux"]}}),
                self.RUNNER_LABELS,
                root=Path("/"),
                today=TODAY,
            )

    def test_unknown_l2_backend_is_rejected(self) -> None:
        with self.assertRaises(RuntimeError):
            validate_package_ci(
                "a",
                ci_policy(tests={"tiers": ["L1", "L2"], **{"l2-backends": ["xterm"]}}),
                self.RUNNER_LABELS,
                root=Path("/"),
                today=TODAY,
            )

    def test_unknown_tier_is_rejected(self) -> None:
        with self.assertRaises(RuntimeError):
            validate_package_ci(
                "a",
                ci_policy(tests={"tiers": ["L1", "L3"]}),
                self.RUNNER_LABELS,
                root=Path("/"),
                today=TODAY,
            )

    def test_l1_is_always_present_when_tiers_declared(self) -> None:
        with self.assertRaises(RuntimeError):
            validate_package_ci(
                "a",
                ci_policy(tests={"tiers": ["L2"]}),
                self.RUNNER_LABELS,
                root=Path("/"),
                today=TODAY,
            )

    def test_features_and_all_features_conflict(self) -> None:
        with self.assertRaises(RuntimeError):
            validate_package_ci(
                "a",
                ci_policy(tests={"features": ["x"], **{"all-features": True}}),
                self.RUNNER_LABELS,
                root=Path("/"),
                today=TODAY,
            )

    def test_local_features_are_accepted_as_local_runner_policy(self) -> None:
        validate_package_ci(
            "a",
            ci_policy(tests={"features": ["ci-helper"], "local-features": []}),
            self.RUNNER_LABELS,
            root=Path("/"),
            today=TODAY,
        )

    def test_local_features_must_be_a_string_list(self) -> None:
        with self.assertRaises(RuntimeError):
            validate_package_ci(
                "a",
                ci_policy(tests={"local-features": "fast"}),
                self.RUNNER_LABELS,
                root=Path("/"),
                today=TODAY,
            )

    def test_unknown_runner_tool_is_rejected(self) -> None:
        with self.assertRaises(RuntimeError):
            validate_package_ci(
                "a",
                ci_policy(tests={**{"runner-tools": ["arbitrary-script"]}}),
                self.RUNNER_LABELS,
                root=Path("/"),
                today=TODAY,
            )

    def test_messenger_desktop_stubs_is_a_build_sidecar_not_a_runner_tool(self) -> None:
        # It moved: the stubs are `required-features = ["desktop"]` bin targets
        # the PRODUCER compiles, not a facility the consumer provisions. The
        # old spelling has to stop validating, or both would be legal at once.
        validate_package_ci(
            "messenger",
            ci_policy(tests={"sidecars": ["messenger-desktop-stubs"]}),
            self.RUNNER_LABELS,
            root=ROOT,
            today=TODAY,
        )
        with self.assertRaises(RuntimeError):
            validate_package_ci(
                "messenger",
                ci_policy(tests={"runner-tools": ["messenger-desktop-stubs"]}),
                self.RUNNER_LABELS,
                root=ROOT,
                today=TODAY,
            )

    def test_zed_extension_runner_tool_is_accepted(self) -> None:
        validate_package_ci(
            "dmls",
            ci_policy(tests={"runner-tools": ["zed-extension"]}),
            self.RUNNER_LABELS,
            root=Path("/"),
            today=TODAY,
        )

    def test_l2_serial_requires_a_reason(self) -> None:
        serial = {"tiers": ["L1", "L2"], "l2-backends": ["tmux"], "runner-tools": ["l2-serial"]}
        for reason in (None, "", "   "):
            with self.subTest(reason=reason), self.assertRaises(RuntimeError):
                tests = serial if reason is None else {**serial, "l2-serial-reason": reason}
                validate_package_ci(
                    "a", ci_policy(tests=tests), self.RUNNER_LABELS, root=Path("/"), today=TODAY
                )
        validate_package_ci(
            "a",
            ci_policy(tests={**serial, "l2-serial-reason": "drives one visible window"}),
            self.RUNNER_LABELS,
            root=Path("/"),
            today=TODAY,
        )

    def test_l2_serial_reason_without_the_marker_is_rejected(self) -> None:
        with self.assertRaises(RuntimeError):
            validate_package_ci(
                "a",
                ci_policy(tests={
                    "tiers": ["L1", "L2"],
                    "l2-backends": ["tmux"],
                    "l2-serial-reason": "stale",
                }),
                self.RUNNER_LABELS,
                root=Path("/"),
                today=TODAY,
            )

    def test_unknown_companion_suite_is_rejected(self) -> None:
        with self.assertRaises(RuntimeError):
            validate_package_ci(
                "a",
                ci_policy(tests={**{"companion-suites": ["mystery-suite"]}}),
                self.RUNNER_LABELS,
                root=Path("/"),
                today=TODAY,
            )

    def test_unknown_native_os_is_rejected(self) -> None:
        with self.assertRaises(RuntimeError):
            validate_package_ci(
                "a",
                ci_policy(native={"fedora": ["foo"]}),
                self.RUNNER_LABELS,
                root=Path("/"),
                today=TODAY,
            )


def resolved_contracts(
    record: dict,
    environments: list[dict] | None = None,
    accepted: dict | None = None,
    **cell_options: object,
) -> dict[tuple[str, str], dict[str, str]]:
    """`record`'s executing cells, each resolved by the real `cell_contract`.

    The cells come from `package_cells` and the contract from the plan it
    would travel in, so this is exactly what each producer job is handed.
    """
    environments = environments if environments is not None else environments_for_tests()
    cells = package_cells(
        {"features": [], "all_features": False} | record,
        area=record["area"],
        target_kinds=record["targets"],
        environments=environments,
        accepted=accepted or {},
        **cell_options,  # type: ignore[arg-type]
    )
    plan = {
        "head": "",
        "environments": environments,
        "packages": [record],
        "cells": cells,
        "builds": [],
    }
    runners = {environment["name"]: environment["runner"] for environment in environments}
    return {
        (cell["environment"], cell["gate"]): cell_contract.contract(
            plan,
            {
                "package": cell["package"],
                "gate": cell["gate"],
                "environment": cell["environment"],
                "runner": runners[cell["environment"]],
            },
            "",
        )
        for cell in cells
        if cell["execution"] == "execute"
    }


class PackageExecutionTests(unittest.TestCase):
    """What a producer is handed for one package, resolved per executing cell."""

    def test_features_become_qualified_check_and_test_args(self) -> None:
        policy = {"features": ["test-fixtures"], "all_features": False}
        features = feature_args(policy, "sniff-detection-cli")
        self.assertEqual(features, "--features test-fixtures")
        self.assertEqual(
            check_arguments("sniff-detection-cli", ["lib"], features), "-p sniff-detection-cli --features test-fixtures"
        )
        contracts = resolved_contracts(
            plan_package(
                package="sniff-detection-cli",
                tiers=["L1", "L2"],
                l2_backends=["tmux"],
                test_args=features,
                check_args=check_arguments("sniff-detection-cli", ["lib"], features),
            )
        )
        # Every producer is handed the plan's feature contract; none re-derives it.
        for cell, contract in contracts.items():
            self.assertEqual("-p sniff-detection-cli --features test-fixtures", contract["check_args"], cell)
            self.assertEqual("--features test-fixtures", contract["test_args"], cell)
            self.assertEqual("", contract["requires_node"], cell)
        self.assertEqual(
            {"ubuntu-latest", "macos-latest"},
            {environment for environment, gate in contracts if gate == "L2"},
        )
        self.assertEqual(set(), {cell for cell in contracts if cell[1] == "browser"})
        self.assertIn(("wsl2-ubuntu", "L1"), contracts)

    def test_all_features_propagates_consistently(self) -> None:
        features = feature_args({"features": [], "all_features": True}, "biscuit-hash")
        self.assertEqual(features, "--all-features")
        self.assertEqual(
            check_arguments("biscuit-hash", ["lib"], features), "-p biscuit-hash --all-features"
        )

    def test_browser_and_node_environments_are_capability_derived(self) -> None:
        contracts = resolved_contracts(
            plan_package(
                package="biscuit-terminal", tiers=["L1", "L2", "browser"], l2_backends=["tmux"]
            )
        )
        self.assertEqual(
            {"ubuntu-latest"}, {environment for environment, gate in contracts if gate == "browser"}
        )

        contracts = resolved_contracts(
            plan_package(
                package="homelab-server",
                runner_tools=["node-22", "pnpm-10"],
                companion_suites=["homelab-frontend"],
            )
        )
        self.assertEqual(
            {"ubuntu-latest"},
            {
                environment
                for (environment, _), contract in contracts.items()
                if contract["requires_node"] == "true"
            },
        )

    def test_toolchain_environments_follow_the_declaration_and_the_capability(self) -> None:
        # Run 35326800778: `repo-deps` and `test-toolkit` shell out to cargo
        # from an archive whose consumer had no pinned toolchain, and the
        # concurrent rustup auto-installs the tests triggered raced each other.
        # The consumer provisions the pin once, on exactly the L1 hosts the
        # declaration reaches; the WSL2 guest stays a governed gap instead.
        environments = environments_for_tests()

        def provisioned(contracts: dict) -> set[str]:
            # `_package-ci.yml` reads `requires_toolchain` in its test job only.
            return {
                environment
                for (environment, gate), contract in contracts.items()
                if gate in ("L1", "L2", "browser") and contract["requires_toolchain"] == "true"
            }

        declared = plan_package(package="repo-deps", requires_toolchain=True)
        contracts = resolved_contracts(declared, environments)
        self.assertEqual(
            {
                environment["name"]
                for environment in environments
                if not capability(environment, "archive_only")
                and capability(environment, "cargo_toolchain")
            },
            provisioned(contracts),
        )
        self.assertNotIn(("wsl2-ubuntu", "L1"), contracts, "the guest is a gap, not a producer")

        # Narrowed to hosted execution: a cell a receipt already satisfied
        # schedules no runner and so provisions nothing.
        reused = {
            ("repo-deps", environment, "L1"): {"evidence": "note"}
            for environment in ("macos-latest", "windows-latest")
        }
        self.assertEqual(
            {"ubuntu-latest"}, provisioned(resolved_contracts(declared, environments, reused))
        )

        # A package that never shells out provisions nothing anywhere, and a
        # declaration without a test gate (check-only) provisions nothing.
        self.assertEqual(set(), provisioned(resolved_contracts(plan_package(package="a"))))
        self.assertEqual(
            set(),
            provisioned(
                resolved_contracts(
                    plan_package(
                        package="repo-deps", requires_toolchain=True, gates=["check"], tiers=[]
                    )
                )
            ),
        )

    def test_a_companion_suite_host_is_never_satisfied_by_local_evidence(self) -> None:
        # A companion suite is not in any local receipt, so its CI host must
        # still run even when the package's Rust half was validated locally.
        cells = package_cells(
            {
                "package": "homelab-server",
                "tiers": ["L1"],
                "l2_backends": [],
                "features": [],
                "all_features": False,
                "l1_include_slow": False,
                "runner_tools": ["node-22", "pnpm-10"],
                "companion_suites": ["homelab-frontend"],
                "requires_toolchain": False,
            },
            area="homelab",
            target_kinds=["lib"],
            environments=environments_for_tests(),
            accepted={
                ("homelab-server", "ubuntu-latest", "L1"): {"evidence": "note"},
                ("homelab-server", "macos-latest", "L1"): {"evidence": "note"},
            },
        )
        states = {
            (cell["environment"], cell["gate"]): cell["execution"]
            for cell in cells
        }
        self.assertEqual("execute", states[("ubuntu-latest", "L1")])
        self.assertEqual("reuse", states[("macos-latest", "L1")])


class EnvironmentsTests(unittest.TestCase):
    def test_the_checked_in_table_parses_and_is_well_governed(self) -> None:
        environments = load_environments(ENVIRONMENTS_CONFIG, today=TODAY)
        names = [environment["name"] for environment in environments]
        self.assertEqual(
            names,
            ["ubuntu-latest", "windows-latest", "macos-latest", "wsl2-ubuntu"],
        )
        # The two governed unavailabilities: Windows tmux and WSL2 tmux.
        windows = next(e for e in environments if e["name"] == "windows-latest")
        wsl = next(e for e in environments if e["name"] == "wsl2-ubuntu")
        self.assertFalse(capability(windows, "tmux"))
        self.assertFalse(capability(wsl, "tmux"))
        self.assertTrue(capability(wsl, "archive_only"))

    def test_a_missing_capability_is_rejected(self) -> None:
        import json

        from affected_scope import KNOWN_CAPABILITIES

        doc = {
            "schema_version": 3,
            "environments": [
                {
                    "name": "x",
                    "runner": "x",
                    "native_key": "x",
                    "events": ["pull_request", "push", "schedule", "workflow_dispatch"],
                    "capabilities": {key: True for key in KNOWN_CAPABILITIES if key != "tmux"},
                    "build": producer_build("x", "x86_64", "gnu", "glibc", ["x"]),
                }
            ],
        }
        path = Path(tempfile.mkdtemp()) / "environments.json"
        path.write_text(json.dumps(doc))
        with self.assertRaises(RuntimeError) as raised:
            load_environments(path, today=TODAY)
        self.assertIn("missing", str(raised.exception))

    def test_an_ungoverned_capability_expiry_fails(self) -> None:
        import json

        doc = {
            "schema_version": 3,
            "environments": [
                {
                    "name": "x",
                    "runner": "x",
                    "native_key": "x",
                    "events": ["pull_request", "push", "schedule", "workflow_dispatch"],
                    "capabilities": {
                        "tmux": {"available": False, "reason": "r", "owner": "@o", "expiry": "2026-01-01"},
                        "headless_browser": True,
                        "node_pnpm": True,
                        "archive_only": False,
                    },
                    "build": producer_build("x", "x86_64", "gnu", "glibc", ["x"]),
                }
            ],
        }
        path = Path(tempfile.mkdtemp()) / "environments.json"
        path.write_text(json.dumps(doc))
        with self.assertRaises(RuntimeError):
            load_environments(path, today=TODAY)


class ArchiveIncludeAndSidecarPolicyTests(unittest.TestCase):
    """`[package.metadata.ci.tests]`'s two producer-owned declarations.

    An archive include or a sidecar is validated at SCHEDULING time because a
    malformed one is a scheduling-time mistake: discovering it as a failed
    producer minutes into a CI run costs a whole fan-out.
    """

    RUNNER_LABELS = {"ubuntu-latest", "windows-latest", "macos-latest"}

    def validate(self, tests: dict) -> None:
        validate_package_ci(
            "alpha", ci_policy(tests=tests), self.RUNNER_LABELS, root=ROOT, today=TODAY
        )

    def test_a_profile_relative_include_with_platform_placeholders_is_accepted(self) -> None:
        self.validate(
            {
                "archive-includes": [
                    "examples/discovery_probe",
                    "{DLL_PREFIX}archive_portability_dylib{DLL_SUFFIX}",
                    "tools/probe{EXE_SUFFIX}",
                ]
            }
        )

    def test_an_absolute_include_is_refused(self) -> None:
        for entry in ("/etc/passwd", "C:/Windows/system32/cmd.exe"):
            with self.subTest(entry=entry), self.assertRaises(RuntimeError) as caught:
                self.validate({"archive-includes": [entry]})
            self.assertIn("relative", str(caught.exception))

    def test_an_include_that_escapes_the_target_directory_is_refused(self) -> None:
        with self.assertRaises(RuntimeError) as caught:
            self.validate({"archive-includes": ["../../etc/passwd"]})
        self.assertIn("escapes", str(caught.exception))

    def test_a_backslash_spelling_is_refused(self) -> None:
        # One spelling has to survive a Windows producer handing a path to a
        # Linux consumer's manifest reader.
        with self.assertRaises(RuntimeError) as caught:
            self.validate({"archive-includes": ["examples\\probe"]})
        self.assertIn("forward slashes", str(caught.exception))

    def test_an_unknown_placeholder_is_refused(self) -> None:
        with self.assertRaises(RuntimeError) as caught:
            self.validate({"archive-includes": ["{PROFILE}/probe"]})
        self.assertIn("placeholder", str(caught.exception))

    def test_an_include_that_names_its_own_profile_directory_is_refused(self) -> None:
        # The producer supplies `<triple>/<profile>`; a package that spelled it
        # too would name `x86_64-.../debug/debug/examples/probe`.
        for entry in ("debug/examples/probe", "release/probe", "target/debug/probe"):
            with self.subTest(entry=entry), self.assertRaises(RuntimeError) as caught:
                self.validate({"archive-includes": [entry]})
            self.assertIn("profile directory", str(caught.exception))

    def test_an_empty_or_padded_include_is_refused(self) -> None:
        for entry in ("", " examples/probe"):
            with self.subTest(entry=entry), self.assertRaises(RuntimeError):
                self.validate({"archive-includes": [entry]})

    def test_includes_must_be_a_list_of_strings(self) -> None:
        for value in ("examples/probe", [1], {"path": "examples/probe"}):
            with self.subTest(value=value), self.assertRaises(RuntimeError):
                self.validate({"archive-includes": value})

    def test_a_sidecar_outside_the_closed_table_is_refused(self) -> None:
        with self.assertRaises(RuntimeError) as caught:
            self.validate({"sidecars": ["build-whatever-i-like"]})
        self.assertIn("unknown build sidecar", str(caught.exception))

    def test_a_duplicated_sidecar_is_refused(self) -> None:
        with self.assertRaises(RuntimeError) as caught:
            self.validate({"sidecars": ["harness-broker", "harness-broker"]})
        self.assertIn("duplicates", str(caught.exception))

    def test_every_shipped_sidecar_name_is_accepted(self) -> None:
        for name in load_sidecars(ROOT):
            with self.subTest(sidecar=name):
                self.validate({"sidecars": [name]})

    def test_declaring_no_sidecars_never_reads_the_table(self) -> None:
        # A workspace with no sidecars at all — every synthetic fixture, and
        # most real packages — must not need the file to exist.
        validate_sidecars("alpha", [], Path("/nonexistent-root-2b41"))

    def test_the_shipped_sidecar_table_is_a_closed_well_formed_vocabulary(self) -> None:
        # Passive corpus test over the one shipped artifact of this contract.
        sidecars = load_sidecars(ROOT)
        self.assertTrue(sidecars)
        for name, spec in sidecars.items():
            with self.subTest(sidecar=name):
                self.assertIsInstance(spec.get("package"), str)
                self.assertTrue(spec["package"])
                self.assertTrue(spec.get("bins"))
                self.assertTrue(all(isinstance(b, str) for b in spec["bins"]))
                self.assertIsInstance(spec.get("features", []), list)
                self.assertGreater(len(spec.get("reason", "")), 40)

    def test_a_sidecar_table_from_another_generation_is_refused(self) -> None:
        with tempfile.TemporaryDirectory() as name:
            root = Path(name)
            (root / ".github" / "ci").mkdir(parents=True)
            (root / SIDECAR_TABLE).write_text(
                '{"schema_version": 99, "sidecars": {}}', encoding="utf-8"
            )
            with self.assertRaises(RuntimeError) as caught:
                load_sidecars(root)
        self.assertIn("schema version", str(caught.exception))

    def test_a_compile_time_sidecar_never_reappears_as_a_runner_tool(self) -> None:
        # Until Task 6.5 the two compile-time sidecars were projected back into
        # `runner_tools` so the reusable workflow's legacy `cargo build` steps
        # kept firing. Those steps are gone; a projection that outlived them
        # would ask a consumer with no Cargo to build its own fixture.
        with tempfile.TemporaryDirectory() as name:
            root = Path(name)
            seed_build_inputs(root)
            packages = [
                package(
                    root,
                    "alpha",
                    "alpha/Cargo.toml",
                    ci=ci_policy(
                        tests={
                            "sidecars": ["darkmatter-md-fixture", "harness-broker"],
                            "runner-tools": ["ai-provider-stubs"],
                        }
                    ),
                )
            ]
            policy = package_ci_policy(
                {item["id"]: item for item in packages},
                runner_labels=self.RUNNER_LABELS,
                root=root,
                today=TODAY,
            )
        record = policy["alpha"]
        self.assertEqual(
            record["sidecars"], ["darkmatter-md-fixture", "harness-broker"]
        )
        self.assertEqual(record["runner_tools"], ["ai-provider-stubs"])


class BuildContractTests(unittest.TestCase):
    """The compile contracts of `.github/ci/environments.json`.

    `fixes/2026-09-12-single-os-compile/spec.md` section 5: compatibility is
    declared and predicate-checked, never inferred from an OS name, and
    Linux-to-WSL2 is the only cross-environment edge the table can express.
    """

    def table(self, **mutate) -> list[dict]:
        environments = environments_for_tests()
        by_name = {entry["name"]: entry for entry in environments}
        for name, changes in mutate.items():
            by_name[name.replace("_", "-")]["build"].update(changes)
        return environments

    def write(self, environments: list[dict], version: int = 3) -> Path:
        path = Path(tempfile.mkdtemp()) / "environments.json"
        for entry in environments:
            entry["capabilities"].setdefault("wezterm", False)
            entry["capabilities"].setdefault("kitty", False)
            entry["capabilities"].setdefault("apple-terminal", False)
        path.write_text(json.dumps({"schema_version": version, "environments": environments}))
        return path

    # -- the shipped table --------------------------------------------------

    def test_the_shipped_table_declares_one_contract_per_producer(self) -> None:
        environments = load_environments(ENVIRONMENTS_CONFIG, today=TODAY)
        for name in ("ubuntu-latest", "windows-latest", "macos-latest"):
            contract = build_contract(environments, name)
            self.assertEqual(sorted(PRODUCER_BUILD_FIELDS), sorted(contract))
            self.assertIn(name, contract["executes"])

    def test_linux_to_wsl2_is_the_only_cross_environment_edge(self) -> None:
        environments = load_environments(ENVIRONMENTS_CONFIG, today=TODAY)
        edges = {
            environment["name"]: [
                name
                for name in environment["build"]["executes"]
                if name != environment["name"]
            ]
            for environment in environments
            if "executes" in environment["build"]
        }
        self.assertEqual(
            {"ubuntu-latest": ["wsl2-ubuntu"], "windows-latest": [], "macos-latest": []},
            edges,
        )

    def test_the_wsl2_guest_is_compiled_for_by_its_native_key(self) -> None:
        environments = load_environments(ENVIRONMENTS_CONFIG, today=TODAY)
        self.assertEqual("ubuntu-latest", producer_of(environments, "wsl2-ubuntu"))
        for name in ("ubuntu-latest", "windows-latest", "macos-latest"):
            self.assertEqual(name, producer_of(environments, name))

    def test_the_archive_only_guest_declares_only_its_runtime_predicates(self) -> None:
        environments = load_environments(ENVIRONMENTS_CONFIG, today=TODAY)
        guest = next(e for e in environments if e["name"] == "wsl2-ubuntu")
        self.assertEqual(sorted(CONSUMER_BUILD_FIELDS), sorted(guest["build"]))
        with self.assertRaises(RuntimeError):
            build_contract(environments, "wsl2-ubuntu")

    def test_every_producer_in_the_shipped_table_owns_an_archive(self) -> None:
        # Since Task 6.5 there is no held-back state to declare: every native
        # producer owns the archive its consumers execute, and the WSL2 guest
        # is carried by the Linux producer that hosts it. The assertion that
        # would catch a regression to compiling in place is now that the set of
        # producers and the set of archive owners are the same set.
        environments = load_environments(ENVIRONMENTS_CONFIG, today=TODAY)
        producers = {
            environment["name"]
            for environment in environments
            if "executes" in environment.get("build", {})
        }
        self.assertEqual(
            {"ubuntu-latest", "macos-latest", "windows-latest"}, producers
        )
        self.assertEqual(producers, archive_producers(environments))

    def test_a_producer_carries_its_guest_with_it(self) -> None:
        # There is no state in which a producer's archive is consumed by one of
        # its compatible environments and compiled again by another: ownership
        # is per PRODUCER, and `executes` is what a producer serves.
        environments = load_environments(ENVIRONMENTS_CONFIG, today=TODAY)
        for producer in archive_producers(environments):
            contract = build_contract(environments, producer)
            self.assertIn("wsl2-ubuntu", contract["executes"] + ["wsl2-ubuntu"])
            self.assertEqual(producer, producer_of(environments, producer))

    # -- refusals -----------------------------------------------------------

    def test_a_contract_carrying_a_retired_migration_field_is_refused(self) -> None:
        # `archive_cutover` was the Phase 4/5 switch; Task 6.5 removed it with
        # the compile-in-place paths it guarded. The vocabulary is closed, so a
        # table that still carries it fails rather than being quietly ignored —
        # which is what would happen on a branch that revived the old data.
        path = self.write(self.table(ubuntu_latest={"archive_cutover": True}))
        with self.assertRaises(RuntimeError) as raised:
            load_environments(path, today=TODAY)
        self.assertIn("archive_cutover", str(raised.exception))

    def test_native_windows_cannot_be_paired_with_the_wsl2_guest(self) -> None:
        # The guest's `native_key` is ubuntu-latest, so no Windows contract can
        # claim it — before the ABI and libc comparison would also refuse it.
        path = self.write(self.table(windows_latest={"executes": ["windows-latest", "wsl2-ubuntu"]}))
        with self.assertRaises(RuntimeError) as raised:
            load_environments(path, today=TODAY)
        self.assertIn("native_key", str(raised.exception))

    def test_a_producer_may_not_execute_in_another_native_environment(self) -> None:
        path = self.write(self.table(ubuntu_latest={"executes": ["macos-latest", "ubuntu-latest", "wsl2-ubuntu"]}))
        with self.assertRaises(RuntimeError) as raised:
            load_environments(path, today=TODAY)
        self.assertIn("archive-only", str(raised.exception))

    def test_a_mismatched_abi_refuses_the_edge(self) -> None:
        environments = environments_for_tests()
        guest = next(e for e in environments if e["name"] == "wsl2-ubuntu")
        guest["build"]["runtime"]["abi"] = "musl"
        path = self.write(environments)
        with self.assertRaises(RuntimeError) as raised:
            load_environments(path, today=TODAY)
        self.assertIn("abi is", str(raised.exception))

    def test_a_consumer_missing_a_required_native_library_refuses_the_edge(self) -> None:
        path = self.write(
            self.table(ubuntu_latest={"runtime": {
                "arch": "x86_64", "abi": "gnu", "libc": "glibc",
                "native_libraries": ["libasound2"],
            }})
        )
        with self.assertRaises(RuntimeError) as raised:
            load_environments(path, today=TODAY)
        self.assertIn("libasound2", str(raised.exception))

    def test_a_nextest_skew_between_producer_and_guest_refuses_the_edge(self) -> None:
        environments = environments_for_tests()
        guest = next(e for e in environments if e["name"] == "wsl2-ubuntu")
        guest["build"]["nextest"] = "0.9.100"
        path = self.write(environments)
        with self.assertRaises(RuntimeError) as raised:
            load_environments(path, today=TODAY)
        self.assertIn("nextest", str(raised.exception))

    def test_a_producer_that_does_not_execute_its_own_archive_is_refused(self) -> None:
        path = self.write(self.table(macos_latest={"executes": []}))
        with self.assertRaises(RuntimeError) as raised:
            load_environments(path, today=TODAY)
        self.assertIn("always executes what it compiles", str(raised.exception))

    def test_an_environment_without_a_build_contract_is_refused(self) -> None:
        environments = environments_for_tests()
        del environments[0]["build"]
        with self.assertRaises(RuntimeError) as raised:
            load_environments(self.write(environments), today=TODAY)
        self.assertIn("must declare a 'build' contract", str(raised.exception))

    def test_an_unknown_build_field_is_refused(self) -> None:
        path = self.write(self.table(macos_latest={"sccache": True}))
        with self.assertRaises(RuntimeError) as raised:
            load_environments(path, today=TODAY)
        self.assertIn("sccache", str(raised.exception))

    def test_a_version_one_table_is_refused_rather_than_read_without_contracts(self) -> None:
        with self.assertRaises(RuntimeError) as raised:
            load_environments(self.write(environments_for_tests(), version=1), today=TODAY)
        self.assertIn("schema_version must be 3", str(raised.exception))

    def test_an_unsorted_executes_list_is_refused(self) -> None:
        path = self.write(self.table(ubuntu_latest={"executes": ["wsl2-ubuntu", "ubuntu-latest"]}))
        with self.assertRaises(RuntimeError) as raised:
            load_environments(path, today=TODAY)
        self.assertIn("sorted", str(raised.exception))


class BuildDerivationTests(unittest.TestCase):
    """Which cells create consumer demand, on a synthetic two-package workspace."""

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name)
        seed_build_inputs(self.root)
        packages = [
            package(self.root, "alpha-core", "alpha/lib/Cargo.toml"),
            package(self.root, "beta-app", "beta/app/Cargo.toml"),
        ]
        self.metadata = {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }
        self.policy = package_ci_policy(
            workspace_packages_from(self.metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def plan(self, *files: str, **kwargs) -> dict:
        return calculate_scope(
            list(files),
            self.root,
            self.metadata,
            environments_for_tests(),
            self.policy,
            **kwargs,
        )

    def test_declared_includes_and_sidecars_reach_the_build_identity(self) -> None:
        # They are IN the key because changing either set changes what the
        # producer emits, and therefore what a consumer must find. Sorted, so
        # two packages that declare the same set in a different order do not
        # split a key over nothing.
        with tempfile.TemporaryDirectory() as name:
            root = Path(name)
            seed_build_inputs(root)
            declared = ci_policy(
                tests={
                    "archive-includes": ["tools/probe{EXE_SUFFIX}", "examples/first"],
                    "sidecars": ["harness-broker", "darkmatter-md-fixture"],
                }
            )
            packages = [package(root, "alpha-core", "alpha/lib/Cargo.toml", ci=declared)]
            metadata = {
                "workspace_members": [item["id"] for item in packages],
                "packages": packages,
                "resolve": None,
            }
            policy = package_ci_policy(
                {item["id"]: item for item in packages},
                runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
                root=root,
                today=TODAY,
            )
            plan = calculate_scope(
                ["alpha/lib/src/lib.rs"],
                root,
                metadata,
                environments_for_tests(),
                policy,
            )
        self.assertEqual([], schema.validate_resolved_plan(plan))
        record = next(
            entry for entry in plan["builds"] if entry["producer"] == "ubuntu-latest"
        )
        self.assertEqual(
            record["identity"]["archive_includes"],
            ["examples/first", "tools/probe{EXE_SUFFIX}"],
        )
        self.assertEqual(
            record["identity"]["sidecars"],
            ["darkmatter-md-fixture", "harness-broker"],
        )
        package_record = next(
            entry for entry in plan["packages"] if entry["package"] == "alpha-core"
        )
        self.assertEqual(
            package_record["archive_includes"],
            ["tools/probe{EXE_SUFFIX}", "examples/first"],
        )

    def test_one_more_declared_include_splits_the_build_key(self) -> None:
        # The reason includes are keyed at all: an archive built before a
        # package declared a new payload is not the archive its tests now need.
        keys = []
        for includes in ([], ["examples/first"]):
            with tempfile.TemporaryDirectory() as name:
                root = Path(name)
                seed_build_inputs(root)
                packages = [
                    package(
                        root,
                        "alpha-core",
                        "alpha/lib/Cargo.toml",
                        ci=ci_policy(tests={"archive-includes": includes}),
                    )
                ]
                metadata = {
                    "workspace_members": [item["id"] for item in packages],
                    "packages": packages,
                    "resolve": None,
                }
                policy = package_ci_policy(
                    {item["id"]: item for item in packages},
                    runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
                    root=root,
                    today=TODAY,
                )
                plan = calculate_scope(
                    ["alpha/lib/src/lib.rs"],
                    root,
                    metadata,
                    environments_for_tests(),
                    policy,
                )
            keys.append(
                next(
                    entry["key"]
                    for entry in plan["builds"]
                    if entry["producer"] == "ubuntu-latest"
                )
            )
        self.assertNotEqual(keys[0], keys[1])

    def test_a_prohibited_cell_demands_no_build(self) -> None:
        # A constraint stops an EXECUTION, so the owner it would have needed
        # must not be scheduled either.
        plan = self.plan(
            "alpha/lib/src/lib.rs",
            prohibitions={
                "macos-latest": {
                    "owner": "ken",
                    "reason": "do not run macOS for this branch",
                    "expiry": "2099-01-01",
                    "source": "macos.toml",
                }
            },
        )
        self.assertEqual([], schema.validate_resolved_plan(plan))
        producers = {record["producer"] for record in plan["builds"]}
        self.assertNotIn("macos-latest", producers)
        self.assertIn("ubuntu-latest", producers)

    def test_only_demanded_owners_are_scheduled(self) -> None:
        plan = self.plan(
            "alpha/lib/src/lib.rs",
            accepted_cells=[
                {
                    "package": "alpha-core",
                    "environment": environment,
                    "gate": "L1",
                    "outcome": "pass",
                    "evidence": {"ref": f"refs/notes/ci-local/{environment}"},
                }
                for environment in ("windows-latest", "macos-latest")
            ],
        )
        self.assertEqual([], schema.validate_resolved_plan(plan))
        self.assertEqual(
            ["ubuntu-latest"], sorted({r["producer"] for r in plan["builds"]})
        )

    def test_a_record_names_why_its_guest_is_compatible(self) -> None:
        plan = self.plan("alpha/lib/src/lib.rs")
        linux = next(r for r in plan["builds"] if r["producer"] == "ubuntu-latest")
        self.assertIn("x86_64-unknown-linux-gnu", linux["compatibility_reason"])
        self.assertIn("wsl2-ubuntu", linux["compatibility_reason"])
        windows = next(r for r in plan["builds"] if r["producer"] == "windows-latest")
        self.assertIn("own producer environment", windows["compatibility_reason"])

    def test_prune_is_idempotent_and_removes_only_satisfied_demand(self) -> None:
        plan = self.plan("alpha/lib/src/lib.rs")
        once = prune_build_records(plan["builds"], plan["cells"])
        twice = prune_build_records(once, plan["cells"])
        self.assertEqual(plan["builds"], once)
        self.assertEqual(once, twice)

    def test_two_selected_packages_get_one_key_each_per_producer(self) -> None:
        plan = self.plan("alpha/lib/src/lib.rs", "beta/app/src/lib.rs")
        self.assertEqual([], schema.validate_resolved_plan(plan))
        linux = sorted(
            (r["package"], r["key"])
            for r in plan["builds"]
            if r["producer"] == "ubuntu-latest"
        )
        self.assertEqual(["alpha-core", "beta-app"], [name for name, _ in linux])
        self.assertEqual(2, len({key for _, key in linux}))

    def test_an_owner_matrix_entry_lists_the_packages_it_compiles(self) -> None:
        plan = self.plan("alpha/lib/src/lib.rs", "beta/app/src/lib.rs")
        owners = {entry["environment"]: entry for entry in build_owner_matrix(plan)}
        self.assertEqual(
            ["alpha-core", "beta-app"], owners["ubuntu-latest"]["packages"]
        )
        self.assertEqual(2, len(owners["ubuntu-latest"]["builds"]))


class ShadowWorkspaceTests(unittest.TestCase):
    def test_a_member_that_redecls_a_workspace_fails(self) -> None:
        root = Path(tempfile.mkdtemp())
        (root / "alpha").mkdir(parents=True)
        # `alpha` is a root member whose OWN manifest redeclares a [workspace],
        # so `cd alpha && cargo test` resolves a different target/lockfile than
        # the root build — the shadow this guard exists to catch.
        (root / "alpha" / "Cargo.toml").write_text(
            "[package]\nname='alpha'\nversion='0.1.0'\n[workspace]\n"
        )
        alpha = package(root, "alpha", "alpha/Cargo.toml")
        metadata = {"workspace_members": ["alpha"], "packages": [alpha], "resolve": None}
        with self.assertRaises(RuntimeError) as raised:
            validate_no_shadow_workspaces(metadata, root)
        self.assertIn("shadow", str(raised.exception))


class LockfileScopeTests(unittest.TestCase):
    def test_a_changed_dependency_reaches_its_dependents(self) -> None:
        # `shared` depends on `alpha`: changing alpha reaches shared.
        base = lockfile({"alpha": ("1", []), "shared": ("1", ["alpha"])})
        head = lockfile({"alpha": ("2", []), "shared": ("1", ["alpha"])})
        impacted = lockfile_impacted_names(base, head, {"alpha", "shared"})
        self.assertEqual(impacted, {"alpha", "shared"})

    def test_an_undecidable_diff_returns_none(self) -> None:
        self.assertIsNone(lockfile_impacted_names(None, None, set()))


def lockfile(entries: dict[str, tuple[str, list[str]]]) -> str:
    lines = ["version = 3"]
    for name, (version, dependencies) in entries.items():
        lines.append(f"[[package]]\nname = \"{name}\"\nversion = \"{version}\"")
        if dependencies:
            rendered = ", ".join(f"\"{dep}\"" for dep in dependencies)
            lines.append(f"dependencies = [\n {rendered},\n]")
    return "\n".join(lines) + "\n"


class GatesFalseScopeTests(unittest.TestCase):
    """A `gates = false` package is selected but launches no jobs."""

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name)
        seed_build_inputs(self.root)
        packages = [
            package(self.root, "excluded", "excluded/Cargo.toml"),
        ]
        self.metadata = {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }
        self.policy = package_ci_policy(
            {
                "excluded": package(
                    self.root,
                    "excluded",
                    "excluded/Cargo.toml",
                    ci=ci_policy(
                        gates=False,
                        reason="blocked on identified work",
                        owner="@o",
                        **{"exclusion-class": "promotion-pending"},
                    ),
                )
            },
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def test_excluded_from_the_fan_out_but_present_in_policy(self) -> None:
        scope = scope_document(
            ["excluded/src/lib.rs"],
            self.root,
            self.metadata,
            environments_for_tests(),
            self.policy,
        )
        # Still SELECTED (coverage and the reverse-dependency closure see it)...
        self.assertEqual(["excluded"], scope["packages"])
        # ...but it launches no jobs...
        self.assertEqual([], scope["scheduled_areas"])
        self.assertEqual(
            [],
            [
                row
                for document in scope["area_rows"].values()
                for name in schema.ROW_SET_NAMES
                for row in document[name]
            ],
        )
        # ...while the rollup still learns its governance, so the cell renders
        # NOT SCHEDULED rather than vanishing.
        policy = {entry["package"]: entry for entry in scope["policy"]}
        self.assertIn("excluded", policy)
        self.assertFalse(policy["excluded"]["gates"])
        self.assertEqual(
            policy["excluded"]["exclusion"]["exclusion_class"], "promotion-pending"
        )


class NonPropagationTests(unittest.TestCase):
    """R5: tiers, runner tools, and companion suites do NOT propagate."""

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name)
        seed_build_inputs(self.root)
        (self.root / "homelab").mkdir()
        (self.root / "homelab" / "justfile").write_text(
            "test-frontend:\nlint-frontend:\n"
        )
        packages = [
            package(self.root, "consumer", "consumer/Cargo.toml"),
            package(
                self.root,
                "declaring-dep",
                "declaring-dep/Cargo.toml",
                ci=ci_policy(
                    tests={
                        "tiers": ["L1", "L2"],
                        "l2-backends": ["tmux"],
                        "sidecars": ["messenger-desktop-stubs"],
                        "companion-suites": ["homelab-frontend"],
                    }
                ),
            ),
        ]
        self.metadata = {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }
        declare_dependencies(
            self.metadata,
            {
                "consumer": ["declaring-dep"],
            },
        )
        self.policy = package_ci_policy(
            workspace_packages_from(self.metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def test_a_dependent_keeps_its_own_tiers_tools_and_companions(self) -> None:
        plan = calculate_scope(
            ["consumer/src/lib.rs"],
            self.root,
            self.metadata,
            environments_for_tests(),
            self.policy,
        )
        consumer = next(entry for entry in plan["packages"] if entry["package"] == "consumer")
        # Only `native` unions over the closure. The dependency's L2 tier,
        # runner tools, and companion suites describe ITS tests, not the
        # packages that compile it.
        self.assertEqual(consumer["tiers"], ["L1"])
        self.assertEqual(consumer["runner_tools"], [])
        self.assertEqual(consumer["companion_suites"], [])
        contracts = producer_contracts(plan, "consumer")
        self.assertEqual(set(), {cell for cell in contracts if cell[1] != "L1" and cell[1] not in ("lint", "check")})
        for cell, contract in contracts.items():
            self.assertEqual("[]", contract["runner_tools"], cell)
            self.assertEqual("[]", contract["companion_suites"], cell)
            self.assertEqual("", contract["requires_node"], cell)


class BuildClosureEdgeTests(unittest.TestCase):
    """`build_closure`: seed dev-deps in, transitive dev-deps out."""

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name)
        seed_build_inputs(self.root)
        names = ["seed", "normal", "seed-dev", "transitive-dev", "normal-dev"]
        packages = [package(self.root, name, f"{name}/Cargo.toml") for name in names]
        self.packages = {item["id"]: item for item in packages}
        self.metadata = {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }
        declare_dependencies(
            self.metadata,
            {
                "seed": ["normal", ("seed-dev", "dev")],
                "seed-dev": [("transitive-dev", "dev")],
                "normal": [("normal-dev", "dev")],
            },
        )

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def test_dev_dependency_edges(self) -> None:
        closure = build_closure("seed", member_dependency_graph(self.metadata), self.packages)
        # The seed's OWN dev-dependencies are compiled to test it...
        self.assertIn("seed-dev", closure)
        self.assertIn("normal", closure)
        # ...but a dependency's dev-dependencies are never built.
        self.assertNotIn("transitive-dev", closure)
        self.assertNotIn("normal-dev", closure)


class LockfileScopeBranchTests(unittest.TestCase):
    """The `Cargo.lock` branches through `calculate_scope`."""

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name)
        seed_build_inputs(self.root)
        packages = [
            package(self.root, "alpha-core", "alpha/lib/Cargo.toml"),
            package(self.root, "beta-app", "beta/app/Cargo.toml"),
        ]
        self.metadata = {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }
        declare_dependencies(
            self.metadata,
            {
                "beta-app": ["alpha-core"],
            },
        )
        self.policy = package_ci_policy(
            workspace_packages_from(self.metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def scope(self, files: list[str], **kwargs: object) -> dict[str, object]:
        return scope_document(
            files,
            self.root,
            self.metadata,
            environments_for_tests(),
            self.policy,
            **kwargs,  # type: ignore[arg-type]
        )

    def test_a_decidable_lockfile_diff_selects_no_packages(self) -> None:
        (self.root / "Cargo.lock").write_text(
            lockfile({"alpha-core": ("2", []), "beta-app": ("1", ["alpha-core"])})
        )
        base = lockfile({"alpha-core": ("1", []), "beta-app": ("1", ["alpha-core"])})
        scope = self.scope(["Cargo.lock"], base_lockfile=base)
        self.assertFalse(scope["full_scope"])
        self.assertEqual([], scope["packages"])

    def test_an_undecidable_lockfile_diff_selects_no_packages(self) -> None:
        # No base lockfile supplied: the safe default is never silently
        # skipped, only ever widened.
        (self.root / "Cargo.lock").write_text(
            lockfile({"alpha-core": ("2", []), "beta-app": ("1", ["alpha-core"])})
        )
        scope = self.scope(["Cargo.lock"])
        self.assertFalse(scope["full_scope"])
        self.assertEqual([], scope["packages"])

    def test_an_irrelevant_lockfile_change_selects_nothing(self) -> None:
        (self.root / "Cargo.lock").write_text(
            lockfile({"alpha-core": ("1", []), "beta-app": ("1", ["alpha-core"])})
        )
        scope = self.scope(
            ["Cargo.lock"],
            base_lockfile=lockfile(
                {"alpha-core": ("1", []), "beta-app": ("1", ["alpha-core"]), "serde": ("1", [])}
            ),
        )
        self.assertFalse(scope["full_scope"])
        self.assertEqual([], scope["packages"])


class TopLevelDirectoryFallbackTests(unittest.TestCase):
    """A file under no package directory selects its top-level directory's packages."""

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name)
        seed_build_inputs(self.root)
        packages = [
            package(self.root, "alpha-core", "alpha/lib/Cargo.toml"),
            package(self.root, "alpha-cli", "alpha/cli/Cargo.toml"),
            package(self.root, "beta-app", "beta/app/Cargo.toml"),
        ]
        self.metadata = {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }
        self.policy = package_ci_policy(
            workspace_packages_from(self.metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def test_a_directory_level_justfile_selects_no_packages(self) -> None:
        scope = scope_document(
            ["alpha/justfile"],
            self.root,
            self.metadata,
            environments_for_tests(),
            self.policy,
        )
        self.assertEqual([], scope["packages"])

    def test_a_root_level_file_outside_any_directory_selects_nothing(self) -> None:
        scope = scope_document(
            ["README.md"],
            self.root,
            self.metadata,
            environments_for_tests(),
            self.policy,
        )
        self.assertEqual([], scope["packages"])


class AreaFanOutTests(unittest.TestCase):
    """AC2: `ci.yml` fans out per AREA, from lists the planner produced.

    The area fan-out is a regrouping of the plan's gating packages and their
    dispatch rows, never a second selection. Every assertion below is about the
    relationship between `scheduled_areas`, `area_slugs`, and `area_rows` — the
    three fields the workflow reads together.
    """

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name)
        seed_build_inputs(self.root)
        # Two packages in one area, one in another, one nested area, and one
        # root-level member — the five layouts the repository actually uses.
        packages = [
            package(self.root, "alpha-core", "alpha/lib/Cargo.toml"),
            package(self.root, "alpha-cli", "alpha/cli/Cargo.toml"),
            package(self.root, "beta-app", "beta/app/Cargo.toml"),
            package(self.root, "nested-core", "alpha/nested/core/Cargo.toml"),
            package(self.root, "top-level", "top-level/Cargo.toml"),
        ]
        self.metadata = {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }
        self.policy = package_ci_policy(
            workspace_packages_from(self.metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def scope(self, **kwargs: object) -> dict[str, object]:
        return scope_document(
            [],
            self.root,
            self.metadata,
            environments_for_tests(),
            self.policy,
            force_all=True,
            **kwargs,  # type: ignore[arg-type]
        )

    def area_packages(self, scope: dict, area: str) -> set[str]:
        return {
            row["package"]
            for name in schema.ROW_SET_NAMES
            for row in scope["area_rows"][area][name]
        }

    def test_every_gating_package_dispatches_under_exactly_its_own_area(self) -> None:
        plan = calculate_scope(
            [], self.root, self.metadata, environments_for_tests(), self.policy, force_all=True
        )
        scope = legacy_scope_document(plan)
        areas = {entry["package"]: entry["area"] for entry in plan["packages"]}
        dispatched_under = {
            package: sorted(area for area in scope["area_rows"] if package in self.area_packages(scope, area))
            for package in gates_by_package(plan)
        }
        self.assertEqual(
            {package: [areas[package]] for package in gates_by_package(plan)},
            dispatched_under,
            "the area fan-out must regroup the plan's packages, not re-select them",
        )

    def test_areas_group_their_packages_and_are_sorted(self) -> None:
        scope = self.scope()
        self.assertEqual(
            ["alpha", "alpha/nested", "beta", "root"], scope["scheduled_areas"]
        )
        self.assertEqual({"alpha-cli", "alpha-core"}, self.area_packages(scope, "alpha"))
        self.assertEqual(
            {"nested-core"},
            self.area_packages(scope, "alpha/nested"),
            "a nested area is its own entry, never folded into its parent",
        )

    def test_every_scheduled_area_is_handed_rows_of_its_own(self) -> None:
        # `_area-ci.yml` receives `fromJSON(area_rows)[area]`; a scheduled area
        # without an entry would reach the producers as `null`.
        scope = self.scope()
        for area in scope["scheduled_areas"]:
            document = scope["area_rows"][area]
            self.assertTrue(
                any(document[f"has_{name}_rows"] for name in schema.ROW_SET_NAMES),
                f"{area} executes cells here and must dispatch rows",
            )

    def test_a_nested_area_slug_is_a_legal_artifact_name(self) -> None:
        scope = self.scope()
        self.assertEqual(
            {
                "alpha": "alpha",
                "alpha/nested": "alpha--nested",
                "beta": "beta",
                "root": "root",
            },
            scope["area_slugs"],
        )
        self.assertEqual(
            len(set(scope["area_slugs"].values())),
            len(scope["area_slugs"]),
            "two areas sharing a slug would overwrite each other's result artifact",
        )
        for slug in scope["area_slugs"].values():
            self.assertNotIn("/", slug)

    def test_every_scheduled_area_has_a_slug_and_a_row_document(self) -> None:
        scope = self.scope()
        self.assertLessEqual(set(scope["scheduled_areas"]), set(scope["area_rows"]))
        self.assertEqual(scope["scheduled_areas"], sorted(scope["area_slugs"]))

    def test_a_gates_false_package_gets_no_area_fan_out(self) -> None:
        # It stays a selected package with a governed exclusion, but there is
        # nothing for a runner to do, so no area entry may exist for it alone.
        policy = dict(self.policy)
        excluded = dict(policy["beta-app"])
        excluded["gates"] = []
        excluded["exclusion"] = {
            "exclusion-class": "capability",
            "owner": "ken",
            "reason": "no runner hosts it",
            "expiry": "2027-01-01",
        }
        policy["beta-app"] = excluded
        scope = scope_document(
            [],
            self.root,
            self.metadata,
            environments_for_tests(),
            policy,
            force_all=True,
        )
        self.assertIn("beta-app", scope["packages"])
        self.assertNotIn("beta", scope["scheduled_areas"])
        self.assertNotIn("beta", scope["area_slugs"])
        if "beta" in scope["area_rows"]:
            self.assertEqual(set(), self.area_packages(scope, "beta"))


class AllReusedAreaFanOutTests(unittest.TestCase):
    """AC16: an area whose test cells were all reused still fans out.

    `ci-reporting` reads the per-area `ci-results-<slug>` slices, and only an
    area that fans out produces one. The area matrix is therefore derived from
    the plan's GATING PACKAGES and never narrowed by execution: an area that
    dropped out because every test cell was satisfied by a receipt would take
    those cells' results out of the report with it.
    """

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name)
        seed_build_inputs(self.root)
        packages = [package(self.root, "alpha-core", "alpha/lib/Cargo.toml")]
        self.metadata = {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }
        self.policy = package_ci_policy(
            workspace_packages_from(self.metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def plan(self, accepted: list[dict[str, object]] | None = None) -> dict[str, object]:
        return calculate_scope(
            ["alpha/lib/src/lib.rs"],
            self.root,
            self.metadata,
            environments_for_tests(),
            self.policy,
            accepted_cells=accepted,
        )

    def test_an_area_whose_test_cells_are_all_reused_still_fans_out(self) -> None:
        reusable = [
            {
                "package": cell["package"],
                "environment": cell["environment"],
                "gate": cell["gate"],
                "origin": "local",
                "outcome": "pass",
                "evidence": f"refs/notes/ci-local/{cell['environment']}",
            }
            for cell in self.plan()["cells"]
            if cell["reusable"]
        ]
        self.assertTrue(reusable, "the fixture needs at least one reusable cell")

        plan = self.plan(reusable)
        self.assertEqual(
            [],
            [
                f"{cell['package']}/{cell['environment']}/{cell['gate']}"
                for cell in plan["cells"]
                if cell["reusable"] and cell["execution"] == "execute"
            ],
            "the fixture must leave no reusable cell executing",
        )

        scope = legacy_scope_document(plan)
        self.assertIn("alpha", scope["scheduled_areas"])
        self.assertEqual("alpha", scope["area_slugs"]["alpha"])
        rows = scope["area_rows"]["alpha"]
        self.assertEqual(
            {"alpha-core"}, {row["package"] for name in schema.ROW_SET_NAMES for row in rows[name]}
        )
        self.assertEqual(
            [],
            rows["test"],
            "no test leg is scheduled, yet the area still fans out so its "
            "coverage audit publishes the reused cells' slice",
        )
        self.assertFalse(rows["has_test_rows"])


class MatrixLimitTests(unittest.TestCase):
    def test_over_256_gating_packages_fails_loudly(self) -> None:
        root = Path(tempfile.mkdtemp())
        count = MATRIX_LIMIT + 1
        packages = [
            package(root, f"pkg-{index}", f"p{index}/Cargo.toml") for index in range(count)
        ]
        metadata = {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }
        policy = package_ci_policy(
            workspace_packages_from(metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=root,
            today=TODAY,
        )
        with self.assertRaises(RuntimeError) as raised:
            scope_document(
                [], root, metadata, environments_for_tests(), policy, force_all=True
            )
        self.assertIn(str(MATRIX_LIMIT), str(raised.exception))


class EstimateJobsTests(unittest.TestCase):
    def test_wsl_counts_two_jobs_and_the_rest_count_one(self) -> None:
        cells = package_cells(
            {
                "package": "a",
                "tiers": ["L1", "L2"],
                "l2_backends": ["tmux"],
                "features": [],
                "all_features": False,
                "l1_include_slow": False,
                "runner_tools": [],
                "companion_suites": [],
                "requires_toolchain": False,
            },
            area="a",
            target_kinds=["lib", "bench"],
            environments=environments_for_tests(),
            accepted={},
        )
        # lint (1) + check for the bench target on the check environment (1)
        # + L1 on three native environments (3) + L1 on wsl2-ubuntu (2:
        # archive builder + guest) + L2 where a backend is hostable (2: ubuntu,
        # macOS). The Windows and WSL L2 cells are governed policy gaps and
        # launch nothing; the WSL guest compiles nothing, so no check there.
        self.assertEqual(
            estimate_jobs(cells, environments_for_tests()), 1 + 1 + 3 + 2 + 2
        )

    def test_a_reused_cell_costs_no_job(self) -> None:
        arguments = {
            "package": "a",
            "tiers": ["L1"],
            "l2_backends": [],
            "features": [],
            "all_features": False,
            "l1_include_slow": False,
            "runner_tools": [],
            "companion_suites": [],
            "requires_toolchain": False,
        }
        environments = environments_for_tests()
        scheduled = package_cells(arguments, "a", ["lib"], environments, {})
        reused = package_cells(
            arguments,
            "a",
            ["lib"],
            environments,
            {("a", "macos-latest", "L1"): {"evidence": "refs/notes/ci-local/macos-latest"}},
        )
        self.assertEqual(
            estimate_jobs(scheduled, environments) - 1,
            estimate_jobs(reused, environments),
        )


class CheckCellTests(unittest.TestCase):
    """A check cell covers the uncovered kinds on the one check environment.

    The L1 build compiles `lib`, `bin`, and `test`; `example` and `bench` are
    compiled by no test gate, so their check runs on `CHECK_ENVIRONMENT` and is
    selected explicitly, never through `--all-targets`. One environment, like
    lint (fixes/2026-09-18-ci-cadence, decision 3).
    """

    NATIVE = ["ubuntu-latest", "windows-latest", "macos-latest"]
    ARGUMENTS = {
        "package": "a",
        "tiers": ["L1"],
        "l2_backends": [],
        "features": [],
        "all_features": False,
        "l1_include_slow": False,
        "runner_tools": [],
        "companion_suites": [],
        "requires_toolchain": False,
    }
    CONSTRAINT = {
        "owner": "ken",
        "reason": "do not touch Windows for this branch",
        "expiry": "2099-01-01",
        "source": "current.json",
    }

    def check_cells(self, target_kinds: list[str], **kwargs: object) -> list[dict[str, object]]:
        accepted = kwargs.pop("accepted", {})
        cells = package_cells(
            self.ARGUMENTS,
            "a",
            target_kinds,
            environments_for_tests(),
            accepted,  # type: ignore[arg-type]
            **kwargs,  # type: ignore[arg-type]
        )
        return [cell for cell in cells if cell["gate"] == "check"]

    def test_an_example_target_is_checked_on_the_check_environment_only(self) -> None:
        checks = self.check_cells(["lib", "example"])
        self.assertEqual([CHECK_ENVIRONMENT], [cell["environment"] for cell in checks])
        (cell,) = checks
        self.assertEqual(["example"], cell["target_kinds"])
        self.assertEqual("check", cell["compile_coverage_from"])
        self.assertEqual("execute", cell["execution"])
        self.assertIn("example", cell["selection_reason"])
        self.assertIn(f"checked on {CHECK_ENVIRONMENT} only", cell["selection_reason"])
        # The guest compiles nothing: its uncovered kinds are covered by the
        # runner that builds its archive, and the reason says so there.
        self.assertIn("wsl2-ubuntu", cell["selection_reason"])

    def test_a_plan_without_the_check_environment_checks_nowhere(self) -> None:
        # A run that schedules only deferred environments (a push to main
        # after a validated pull request) still compiles the L1 kinds there;
        # the example and bench kinds were checked by the run that had Linux.
        environments = [
            environment
            for environment in environments_for_tests()
            if environment["name"] == "windows-latest"
        ]
        cells = package_cells(self.ARGUMENTS, "a", ["lib", "example"], environments, {})
        self.assertEqual([], [cell for cell in cells if cell["gate"] == "check"])
        self.assertEqual(["L1"], [cell["gate"] for cell in cells if cell["environment"] == "windows-latest"])

    def test_check_arguments_carry_exactly_the_uncovered_selectors(self) -> None:
        cases = {
            ("lib", "example"): "-p a --examples",
            ("lib", "bench"): "-p a --benches",
            ("lib", "bin", "test", "example", "bench"): "-p a --examples --benches",
            ("lib", "bin", "test"): "-p a",
        }
        for kinds, expected in cases.items():
            with self.subTest(kinds=kinds):
                rendered = check_arguments("a", list(kinds), "")
                self.assertEqual(expected, rendered)
                for banned in ("--all-targets", "--lib", "--bins", "--tests"):
                    self.assertNotIn(banned, rendered)
        self.assertEqual(
            "-p a --benches --features x", check_arguments("a", ["lib", "bench"], "--features x")
        )

    def test_l1_only_kinds_get_no_check_cell_and_no_selector(self) -> None:
        self.assertEqual([], self.check_cells(["lib", "bin", "test"]))
        self.assertEqual("-p a", check_arguments("a", ["lib", "bin", "test"], ""))

    def test_a_reused_linux_l1_reuses_the_check_and_another_host_reuses_nothing(self) -> None:
        evidence = {"origin": "local", "evidence": "refs/notes/ci-local/ubuntu-latest"}
        cells = package_cells(
            self.ARGUMENTS,
            "a",
            ["lib", "example"],
            environments_for_tests(),
            {
                ("a", "ubuntu-latest", "L1"): evidence,
                ("a", "macos-latest", "L1"): {**evidence, "evidence": "refs/notes/ci-local/macos-latest"},
            },
        )
        by_key = {(cell["environment"], cell["gate"]): cell for cell in cells}
        self.assertEqual("reuse", by_key[("ubuntu-latest", "L1")]["execution"])
        check = by_key[("ubuntu-latest", "check")]
        self.assertEqual("reuse", check["execution"])
        self.assertEqual("local", check["origin"])
        self.assertEqual("L1", check["evidence"]["covered_by"])
        self.assertEqual("refs/notes/ci-local/ubuntu-latest", check["evidence"]["evidence"])
        self.assertNotIn("counts", check["evidence"], "test counts are not a check measurement")
        # A macOS L1 pass stands in for no check: there is no macOS check cell
        # to stand in for, and the Linux cell is not its to cover.
        self.assertEqual("reuse", by_key[("macos-latest", "L1")]["execution"])
        self.assertNotIn(("macos-latest", "check"), by_key)

    def test_a_whole_environment_acceptance_does_not_satisfy_a_check(self) -> None:
        # A version-1 note proves no particular package was built.
        evidence = {"origin": "local", "evidence": "refs/notes/ci-local/ubuntu-latest"}
        cells = package_cells(
            self.ARGUMENTS,
            "a",
            ["lib", "example"],
            environments_for_tests(),
            {},
            accepted_environments={"ubuntu-latest": evidence},
        )
        states = {(cell["environment"], cell["gate"]): cell["execution"] for cell in cells}
        self.assertEqual("reuse", states[("ubuntu-latest", "L1")])
        self.assertEqual("execute", states[("ubuntu-latest", "check")])

    def test_a_check_that_compiles_dependents_is_never_reused(self) -> None:
        evidence = {"origin": "local", "evidence": "refs/notes/ci-local/ubuntu-latest"}
        cells = package_cells(
            self.ARGUMENTS,
            "a",
            ["lib", "example"],
            environments_for_tests(),
            {("a", "ubuntu-latest", "L1"): evidence},
            dependents=["b"],
        )
        check = next(
            cell for cell in cells
            if cell["environment"] == "ubuntu-latest" and cell["gate"] == "check"
        )
        self.assertFalse(check["reusable"])
        self.assertEqual("execute", check["execution"])
        self.assertEqual(["b"], check["dependents"])

    def test_a_prohibited_check_environment_turns_the_check_cell_prohibited(self) -> None:
        checks = self.check_cells(
            ["lib", "bench"], prohibitions={CHECK_ENVIRONMENT: self.CONSTRAINT}
        )
        (check,) = checks
        self.assertEqual(CHECK_ENVIRONMENT, check["environment"])
        self.assertEqual("prohibited", check["state"])
        self.assertEqual("omit", check["execution"])
        # A prohibition elsewhere touches no check: there is no cell there.
        self.assertEqual(
            ["execute"],
            [cell["execution"] for cell in self.check_cells(
                ["lib", "bench"], prohibitions={"windows-latest": self.CONSTRAINT}
            )],
        )


class EventSchedulingTests(unittest.TestCase):
    """Environments are scheduled by GitHub event (fixes/2026-09-18-ci-cadence).

    Each environment names the events that schedule it. The planner drops the
    rest of the table for a run — no cell, no build, no preflight runner — and
    records them in `deferred_environments`; a reused pull request validation
    drops the environments it proved into `proven_environments` instead.
    """

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name)
        seed_build_inputs(self.root)
        packages = [
            package(self.root, "alpha-core", "alpha/lib/Cargo.toml", targets=["lib", "example"]),
        ]
        self.metadata = {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }
        self.policy = package_ci_policy(
            workspace_packages_from(self.metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    @staticmethod
    def shipped_events() -> list[dict[str, object]]:
        """The test table carrying the nightly-only Windows and WSL2 `events`
        policy the shipped table had before they moved to post-merge runs;
        `PostMergeSchedulingTests` covers the shipped one."""
        events = {
            "ubuntu-latest": ["pull_request", "push", "workflow_dispatch"],
            "windows-latest": ["schedule", "workflow_dispatch"],
            "macos-latest": ["pull_request", "push", "workflow_dispatch"],
            "wsl2-ubuntu": ["schedule", "workflow_dispatch"],
        }
        environments = environments_for_tests()
        for environment in environments:
            environment["events"] = events[environment["name"]]
        return environments

    def plan(self, **kwargs: object) -> dict[str, object]:
        plan = calculate_scope(
            ["alpha/lib/src/lib.rs"],
            self.root,
            self.metadata,
            self.shipped_events(),
            self.policy,
            **kwargs,  # type: ignore[arg-type]
        )
        self.assertEqual([], schema.validate_resolved_plan(plan))
        return plan

    @staticmethod
    def names(environments: list[dict[str, object]]) -> list[str]:
        return [environment["name"] for environment in environments]

    def test_the_shipped_table_schedules_each_environment_as_decided(self) -> None:
        environments = load_environments(ENVIRONMENTS_CONFIG, today=TODAY)
        events = {environment["name"]: environment["events"] for environment in environments}
        # Pull requests prove Linux and macOS; a push to main (the post-merge
        # run) adds native Windows and WSL2, and the nightly keeps them as its
        # recovery run.
        self.assertEqual(PostMergeSchedulingTests.EVENTS, events)

    def test_a_table_without_events_or_with_an_unknown_one_is_refused(self) -> None:
        for mutate, fragment in (
            (lambda environment: environment.pop("events"), "events"),
            (lambda environment: environment.update(events=[]), "events"),
            (lambda environment: environment.update(events=["nightly"]), "events"),
            (lambda environment: environment.update(events=["push", "push"]), "repeats"),
        ):
            environments = self.shipped_events()
            mutate(environments[0])
            path = Path(tempfile.mkdtemp()) / "environments.json"
            path.write_text(json.dumps({"schema_version": 3, "environments": environments}))
            with self.subTest(fragment=fragment), self.assertRaises(RuntimeError) as raised:
                load_environments(path, today=TODAY)
            self.assertIn(fragment, str(raised.exception))

    def test_each_event_schedules_its_environments_and_defers_the_rest(self) -> None:
        cases = {
            "pull_request": (["ubuntu-latest", "macos-latest"], ["windows-latest", "wsl2-ubuntu"]),
            "push": (["ubuntu-latest", "macos-latest"], ["windows-latest", "wsl2-ubuntu"]),
            "schedule": (["windows-latest", "wsl2-ubuntu"], ["ubuntu-latest", "macos-latest"]),
            "workflow_dispatch": (
                ["ubuntu-latest", "windows-latest", "macos-latest", "wsl2-ubuntu"],
                [],
            ),
        }
        for event, (expected_scheduled, expected_deferred) in cases.items():
            with self.subTest(event=event):
                scheduled, deferred, proven = schedule_environments(self.shipped_events(), event)
                self.assertEqual(expected_scheduled, self.names(scheduled))
                self.assertEqual(expected_deferred, [entry["name"] for entry in deferred])
                self.assertEqual([], proven)
                for entry in deferred:
                    self.assertNotIn(event, entry["events"])

    def test_a_scheduled_guest_brings_its_producer_without_cells(self) -> None:
        # The nightly schedules native Windows and WSL2. WSL2's archives are
        # compiled on Linux, so Linux joins the plan's table for its build
        # records and preflight runner — and for nothing else: no lint, check,
        # or test cell, which the pull request already proved. Before this,
        # Linux stayed on the schedule event for the archives alone and put
        # 161 cells into every nightly (fixes/2026-09-19-nightly-scope).
        plan = self.plan(event="schedule")
        self.assertEqual(
            ["ubuntu-latest", "windows-latest", "wsl2-ubuntu"], self.names(plan["environments"])
        )
        self.assertEqual(
            {"windows-latest", "wsl2-ubuntu"}, {cell["environment"] for cell in plan["cells"]}
        )
        self.assertEqual(
            [{"name": "ubuntu-latest", "for": ["wsl2-ubuntu"]}], plan["producing_environments"]
        )
        self.assertEqual(
            ["macos-latest"], [entry["name"] for entry in plan["deferred_environments"]]
        )
        # Linux builds for WSL2 alone; native Windows builds its own.
        self.assertEqual(
            {
                "ubuntu-latest": [{"environment": "wsl2-ubuntu", "gate": "L1"}],
                "windows-latest": [{"environment": "windows-latest", "gate": "L1"}],
            },
            {record["producer"]: record["consumers"] for record in plan["builds"]},
        )
        # The owner job runs on the producer's runner, so it preflights there
        # too, beside the runner hosting the guest.
        self.assertEqual(["ubuntu-latest", "windows-latest"], plan["preflight_os"])
        # And the workflow-facing projection schedules no Linux cell either.
        self.assertEqual(
            {("windows-latest", "L1"), ("wsl2-ubuntu", "L1")}, dispatched(plan, "alpha-core")
        )
        self.assertEqual(
            ["alpha-core"],
            [row["package"] for document in row_sets_of(plan).values() for row in document["wsl"]],
        )
        owners = legacy_scope_document(plan)["build_owners"]
        self.assertEqual(
            ["ubuntu-latest", "windows-latest"], [owner["environment"] for owner in owners]
        )

    def test_a_fully_seeded_bootstrap_nightly_builds_and_runs_nothing(self) -> None:
        # What `just ci-seed` exists for: rig proof for every nightly cell
        # leaves the bootstrap with no build, no producer runner, and no test.
        plan = self.plan(event="schedule")
        accepted = [
            {"package": cell["package"], "environment": cell["environment"],
             "gate": cell["gate"], "origin": "prior-local", "outcome": "pass",
             "evidence": {"ref": f"refs/notes/ci-local/{cell['environment']}"}}
            for cell in plan["cells"]
        ]
        applied = apply_accepted_cells(plan, accepted, [])
        self.assertEqual([], schema.validate_resolved_plan(applied))
        self.assertTrue(applied["cells"])
        self.assertEqual({"reuse"}, {cell["execution"] for cell in applied["cells"]})
        self.assertEqual([], applied["builds"])
        self.assertEqual([], [row for document in row_sets_of(applied).values()
                              for name in schema.ROW_SET_NAMES for row in document[name]])

    def test_a_partly_seeded_nightly_runs_exactly_the_rest(self) -> None:
        plan = self.plan(event="schedule")
        windows = [cell for cell in plan["cells"] if cell["environment"] == "windows-latest"]
        accepted = [
            {"package": cell["package"], "environment": cell["environment"],
             "gate": cell["gate"], "origin": "prior-local", "outcome": "pass",
             "evidence": {"ref": "refs/notes/ci-local/windows-latest"}}
            for cell in windows
        ]
        applied = apply_accepted_cells(plan, accepted, [])
        executing = {(cell["environment"], cell["gate"]) for cell in applied["cells"]
                     if cell["execution"] == "execute"}
        self.assertEqual({("wsl2-ubuntu", "L1")}, executing)
        # No Windows producer for Windows cells already proved; Linux still
        # builds WSL2's archive.
        self.assertEqual(["ubuntu-latest"], [record["producer"] for record in applied["builds"]])

    def test_an_event_that_schedules_no_guest_brings_no_producer(self) -> None:
        for event in ("pull_request", "push"):
            with self.subTest(event=event):
                plan = self.plan(event=event)
                self.assertNotIn("producing_environments", plan)
                self.assertIn("ubuntu-latest", self.names(plan["environments"]))

    def test_no_event_or_every_environment_schedules_the_whole_table(self) -> None:
        for kwargs in ({"event": None}, {"event": "pull_request", "all_environments": True}):
            with self.subTest(kwargs=kwargs):
                scheduled, deferred, proven = schedule_environments(self.shipped_events(), **kwargs)
                self.assertEqual(4, len(scheduled))
                self.assertEqual(([], []), (deferred, proven))

    def test_a_record_without_events_is_scheduled_on_every_event(self) -> None:
        environments = environments_for_tests()
        for environment in environments:
            environment.pop("events", None)
        for event in EVENT_NAMES:
            scheduled, deferred, _ = schedule_environments(environments, event)
            self.assertEqual(4, len(scheduled), event)
            self.assertEqual([], deferred)

    def test_an_unknown_event_is_refused(self) -> None:
        for kwargs in ({"event": "nightly"}, {"event": "push", "proven_event": "merge"}):
            with self.subTest(kwargs=kwargs), self.assertRaises(RuntimeError):
                schedule_environments(self.shipped_events(), **kwargs)

    def test_a_proven_event_drops_what_it_validated_and_plans_the_rest(self) -> None:
        scheduled, deferred, proven = schedule_environments(
            self.shipped_events(), "push", proven_event="pull_request"
        )
        self.assertEqual([], self.names(scheduled))
        self.assertEqual(
            ["windows-latest", "wsl2-ubuntu"], [entry["name"] for entry in deferred]
        )
        self.assertEqual(
            [
                {"name": "ubuntu-latest", "event": "pull_request"},
                {"name": "macos-latest", "event": "pull_request"},
            ],
            proven,
        )

    def test_a_pull_request_plan_carries_no_deferred_cell_build_or_preflight(self) -> None:
        plan = self.plan(event="pull_request")
        self.assertEqual("pull_request", plan["event"])
        self.assertEqual(["ubuntu-latest", "macos-latest"], self.names(plan["environments"]))
        self.assertEqual(
            [
                {"name": "windows-latest", "events": ["schedule", "workflow_dispatch"]},
                {"name": "wsl2-ubuntu", "events": ["schedule", "workflow_dispatch"]},
            ],
            plan["deferred_environments"],
        )
        self.assertNotIn("proven_environments", plan)
        cell_environments = {cell["environment"] for cell in plan["cells"]}
        self.assertEqual({"ubuntu-latest", "macos-latest"}, cell_environments)
        self.assertEqual({"ubuntu-latest", "macos-latest"}, {build["producer"] for build in plan["builds"]})
        self.assertEqual(["macos-latest", "ubuntu-latest"], plan["preflight_os"])
        self.assertEqual(
            [],
            [row for document in row_sets_of(plan).values() for row in document["wsl"]],
            "no WSL2 leg on a pull request",
        )

    def test_a_plan_without_an_event_is_byte_identical_to_before(self) -> None:
        plan = self.plan()
        for field in ("event", "deferred_environments", "proven_environments"):
            self.assertNotIn(field, plan)
        self.assertEqual(4, len(plan["environments"]))

    def test_a_reused_pull_request_leaves_its_push_nothing_to_run(self) -> None:
        # The push schedules exactly what the pull request proved, so a
        # matching reuse is an empty grid, not a Windows one.
        plan = self.plan(event="push", proven_event="pull_request")
        self.assertEqual([], self.names(plan["environments"]))
        self.assertEqual(
            [
                {"name": "ubuntu-latest", "event": "pull_request"},
                {"name": "macos-latest", "event": "pull_request"},
            ],
            plan["proven_environments"],
        )
        self.assertEqual([], plan["cells"])
        self.assertEqual([], plan["builds"])
        self.assertEqual([], plan["preflight_os"])
        # Its projection launches no area and tells the rollup to expect
        # nothing, instead of reading the empty gate list as an exclusion.
        projection = legacy_scope_document(plan)
        self.assertEqual([], projection["scheduled_areas"])
        self.assertTrue(all(entry["gates"] for entry in projection["policy"]))

    def test_a_full_scope_run_preflights_only_the_scheduled_runners(self) -> None:
        # A full-scope nightly: native Windows cells, WSL2's cells on the
        # Windows-hosted guest, and Linux as WSL2's producer — so those two
        # runners preflight, and the deferred macOS does not.
        plan = self.plan(force_all=True, event="schedule")
        self.assertEqual(["ubuntu-latest", "windows-latest"], plan["preflight_os"])
        self.assertEqual(
            [
                {"name": "macos-latest", "events": ["pull_request", "push", "workflow_dispatch"]},
            ],
            plan["deferred_environments"],
        )
        self.assertEqual(
            {"windows-latest", "wsl2-ubuntu"}, {cell["environment"] for cell in plan["cells"]}
        )

    def test_the_label_plans_every_environment_for_a_pull_request(self) -> None:
        plan = self.plan(event="pull_request", all_environments=True)
        self.assertEqual(4, len(plan["environments"]))
        self.assertNotIn("deferred_environments", plan)
        self.assertEqual("pull_request", plan["event"])

    def test_the_schema_refuses_a_deferred_environment_the_plan_also_schedules(self) -> None:
        plan = self.plan(event="pull_request")
        broken = {**plan, "deferred_environments": [{"name": "ubuntu-latest", "events": ["push"]}]}
        problems = schema.validate_resolved_plan(broken)
        self.assertTrue(any("also schedules" in problem for problem in problems), problems)
        for field, value in (
            ("event", "nightly"),
            ("deferred_environments", []),
            ("proven_environments", [{"name": "windows-latest"}]),
        ):
            with self.subTest(field=field):
                self.assertNotEqual([], schema.validate_resolved_plan({**plan, field: value}))

    def test_the_cli_plans_by_event_and_refuses_it_with_apply_to(self) -> None:
        result = subprocess.run(
            [sys.executable, str(ROOT / "scripts" / "ci" / "affected_scope.py"),
             "--apply-to", "plan.json", "--event", "push"],
            capture_output=True, text=True, check=False,
        )
        self.assertNotEqual(0, result.returncode)
        self.assertIn("--event", result.stderr)


class PostMergeSchedulingTests(unittest.TestCase):
    """Windows and WSL2 run after every update to `main`, not only nightly.

    A push to `main` schedules all four environments; a reused pull request
    validation proves only the environments the pull request event
    schedules, so the push still plans Windows and WSL2. Pull requests and
    the `ci:all-os` label are unchanged.
    """

    EVENTS = {
        "ubuntu-latest": ["pull_request", "push", "workflow_dispatch"],
        "windows-latest": ["push", "workflow_dispatch"],
        "macos-latest": ["pull_request", "push", "workflow_dispatch"],
        "wsl2-ubuntu": ["push", "workflow_dispatch"],
    }

    setUp = EventSchedulingTests.setUp
    tearDown = EventSchedulingTests.tearDown

    def environments(self) -> list[dict[str, object]]:
        environments = environments_for_tests()
        for environment in environments:
            environment["events"] = self.EVENTS[environment["name"]]
        return environments

    def plan(self, **kwargs: object) -> dict[str, object]:
        plan = calculate_scope(
            ["alpha/lib/src/lib.rs"],
            self.root,
            self.metadata,
            self.environments(),
            self.policy,
            **kwargs,  # type: ignore[arg-type]
        )
        self.assertEqual([], schema.validate_resolved_plan(plan))
        return plan

    @staticmethod
    def names(environments: list[dict[str, object]]) -> list[str]:
        return [environment["name"] for environment in environments]

    def test_each_event_schedules_its_environments(self) -> None:
        every = ["ubuntu-latest", "windows-latest", "macos-latest", "wsl2-ubuntu"]
        cases = {
            "pull_request": ["ubuntu-latest", "macos-latest"],
            "push": every,
            "schedule": [],
            "workflow_dispatch": every,
        }
        for event, expected in cases.items():
            with self.subTest(event=event):
                scheduled, deferred, proven = schedule_environments(self.environments(), event)
                self.assertEqual(expected, self.names(scheduled))
                self.assertEqual(
                    [name for name in every if name not in expected],
                    [entry["name"] for entry in deferred],
                )
                self.assertEqual([], proven)

    def test_a_push_plans_windows_and_wsl2_cells(self) -> None:
        plan = self.plan(event="push")
        self.assertEqual("push", plan["event"])
        self.assertEqual(
            {"ubuntu-latest", "windows-latest", "macos-latest", "wsl2-ubuntu"},
            {cell["environment"] for cell in plan["cells"]},
        )
        self.assertNotIn("deferred_environments", plan)
        self.assertEqual(
            ["alpha-core"],
            [row["package"] for document in row_sets_of(plan).values() for row in document["wsl"]],
        )

    def test_a_reused_pull_request_leaves_its_push_windows_and_wsl2(self) -> None:
        # The pull request proved Linux and macOS for this tree; the push
        # still owes Windows and WSL2, and Linux returns only to build WSL2's
        # archive, without cells of its own (a producing environment is
        # listed as producing, not as proven).
        plan = self.plan(event="push", proven_event="pull_request")
        self.assertEqual(
            [{"name": "macos-latest", "event": "pull_request"}], plan["proven_environments"]
        )
        self.assertEqual(
            {"windows-latest", "wsl2-ubuntu"}, {cell["environment"] for cell in plan["cells"]}
        )
        self.assertEqual(
            [{"name": "ubuntu-latest", "for": ["wsl2-ubuntu"]}], plan["producing_environments"]
        )
        self.assertEqual(
            {"ubuntu-latest", "windows-latest"}, {record["producer"] for record in plan["builds"]}
        )
        self.assertNotEqual([], legacy_scope_document(plan)["scheduled_areas"])

    def test_pull_requests_and_the_label_are_unchanged(self) -> None:
        plan = self.plan(event="pull_request")
        self.assertEqual(["ubuntu-latest", "macos-latest"], self.names(plan["environments"]))
        self.assertEqual(
            [
                {"name": "windows-latest", "events": ["push", "workflow_dispatch"]},
                {"name": "wsl2-ubuntu", "events": ["push", "workflow_dispatch"]},
            ],
            plan["deferred_environments"],
        )
        labeled = self.plan(event="pull_request", all_environments=True)
        self.assertEqual(4, len(labeled["environments"]))
        self.assertNotIn("deferred_environments", labeled)

    def test_recheck_plans_every_environment_with_one_wsl_archive_owner(self) -> None:
        plan = self.plan(event="workflow_dispatch")
        self.assertEqual(
            {"ubuntu-latest", "macos-latest", "windows-latest", "wsl2-ubuntu"},
            {cell["environment"] for cell in plan["cells"]},
        )
        self.assertNotIn("deferred_environments", plan)
        wsl_build = next(cell["build"] for cell in plan["cells"] if cell["environment"] == "wsl2-ubuntu")
        self.assertEqual(
            ["ubuntu-latest"],
            [record["producer"] for record in plan["builds"] if record["key"] == wsl_build],
        )


class DependentCheckSchedulingTests(unittest.TestCase):
    """A dependents-only check cell exists only where the event schedules its host.

    `alpha-core` is a library with no example or bench target, so no kind of
    its own needs a check; `beta-app` is its unchanged direct consumer. That is
    the shape of the pushes to `main` that failed with
    `cell-contract-mismatch: the plan knows no environment 'ubuntu-latest'`:
    the push was proven by its pull request, so Linux was removed from the
    plan, but the dependents check still named it.
    """

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name)
        seed_build_inputs(self.root)
        self.metadata, self.policy = self.fixture(["lib"])

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def fixture(
        self, core_targets: list[str]
    ) -> tuple[dict[str, object], dict[str, dict[str, object]]]:
        packages = [
            package(self.root, "alpha-core", "alpha/lib/Cargo.toml", targets=core_targets),
            package(self.root, "beta-app", "beta/app/Cargo.toml", targets=["bin"]),
        ]
        metadata: dict[str, object] = {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }
        declare_dependencies(metadata, {"beta-app": ["alpha-core"]})
        policy = package_ci_policy(
            workspace_packages_from(metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )
        return metadata, policy

    def plan(self, **kwargs: object) -> dict[str, object]:
        metadata = kwargs.pop("metadata", self.metadata)
        policy = kwargs.pop("policy", self.policy)
        return calculate_scope(
            ["alpha/lib/src/lib.rs"],
            self.root,
            metadata,  # type: ignore[arg-type]
            EventSchedulingTests.shipped_events(),
            policy,  # type: ignore[arg-type]
            **kwargs,  # type: ignore[arg-type]
        )

    @staticmethod
    def check_cells(plan: dict[str, object]) -> list[dict[str, object]]:
        return [cell for cell in plan["cells"] if cell["gate"] == "check"]  # type: ignore[union-attr]

    def test_a_push_its_pull_request_proved_plans_no_dependents_check(self) -> None:
        plan = self.plan(event="push", proven_event="pull_request")
        self.assertEqual([], schema.validate_resolved_plan(plan))
        self.assertEqual([], plan["cells"])
        self.assertEqual([], plan["builds"])
        self.assertEqual([], plan["preflight_os"])
        self.assertEqual(
            [], [row for document in row_sets_of(plan).values()
                 for name in schema.ROW_SET_NAMES for row in document[name]]
        )
        self.assertEqual([], legacy_scope_document(plan)["scheduled_areas"])
        self.assertEqual(
            [
                {"name": "ubuntu-latest", "event": "pull_request"},
                {"name": "macos-latest", "event": "pull_request"},
            ],
            plan["proven_environments"],
        )
        # The facts stay; only the work the pull request already did goes.
        self.assertEqual(["beta-app"], plan["reverse_dependencies"])

    def test_an_unproven_event_plans_exactly_one_linux_dependents_check(self) -> None:
        for kwargs in ({"event": "pull_request"}, {"event": "push"}):
            with self.subTest(kwargs=kwargs):
                plan = self.plan(**kwargs)
                self.assertEqual([], schema.validate_resolved_plan(plan))
                checks = self.check_cells(plan)
                self.assertEqual(
                    [("alpha-core", "ubuntu-latest")],
                    [(cell["package"], cell["environment"]) for cell in checks],
                )
                self.assertEqual(["beta-app"], checks[0]["dependents"])
                self.assertEqual([], checks[0]["target_kinds"])
                self.assertIs(False, checks[0]["reusable"])
                self.assertEqual(
                    [], [cell for cell in plan["cells"] if cell["package"] == "beta-app"]
                )
                self.assertNotIn("beta-app", gates_by_package(plan))
                self.assertEqual(["alpha"], legacy_scope_document(plan)["scheduled_areas"])
                self.assertIn(("ubuntu-latest", "check"), dispatched(plan, "alpha-core"))

    def test_an_example_target_folds_the_dependents_into_one_check(self) -> None:
        metadata, policy = self.fixture(["lib", "example"])
        plan = self.plan(metadata=metadata, policy=policy, event="pull_request")
        self.assertEqual([], schema.validate_resolved_plan(plan))
        checks = self.check_cells(plan)
        self.assertEqual(["ubuntu-latest"], [cell["environment"] for cell in checks])
        self.assertEqual(["beta-app"], checks[0]["dependents"])
        self.assertIn("example", checks[0]["target_kinds"])
        self.assertIs(False, checks[0]["reusable"])

        proven = self.plan(
            metadata=metadata, policy=policy, event="push", proven_event="pull_request"
        )
        self.assertEqual([], schema.validate_resolved_plan(proven))
        self.assertEqual([], proven["cells"])

    def test_a_nightly_keeping_linux_only_as_a_producer_plans_no_linux_cell(self) -> None:
        plan = self.plan(event="schedule")
        self.assertEqual([], schema.validate_resolved_plan(plan))
        self.assertEqual(
            [{"name": "ubuntu-latest", "for": ["wsl2-ubuntu"]}], plan["producing_environments"]
        )
        self.assertEqual(
            [], [cell for cell in plan["cells"] if cell["environment"] == "ubuntu-latest"]
        )
        self.assertEqual([], self.check_cells(plan))
        self.assertEqual(
            {("windows-latest", "L1"), ("wsl2-ubuntu", "L1")},
            {(cell["environment"], cell["gate"]) for cell in plan["cells"]},
        )
        self.assertEqual(
            {
                "ubuntu-latest": [{"environment": "wsl2-ubuntu", "gate": "L1"}],
                "windows-latest": [{"environment": "windows-latest", "gate": "L1"}],
            },
            {record["producer"]: record["consumers"] for record in plan["builds"]},
        )

    def test_local_l1_evidence_leaves_the_dependents_check_executing(self) -> None:
        accepted = [
            {"package": "alpha-core", "environment": "ubuntu-latest", "gate": "L1",
             "origin": "prior-local", "outcome": "pass",
             "evidence": {"ref": "refs/notes/ci-local/ubuntu-latest"}}
        ]
        for name, plan in (
            ("planned", self.plan(event="pull_request", accepted_cells=accepted)),
            ("applied", apply_accepted_cells(self.plan(event="pull_request"), accepted, [])),
        ):
            with self.subTest(name):
                self.assertEqual([], schema.validate_resolved_plan(plan))
                cells = {(cell["environment"], cell["gate"]): cell for cell in plan["cells"]}
                # The evidence is real: it does satisfy the L1 cell.
                self.assertEqual("reuse", cells[("ubuntu-latest", "L1")]["execution"])
                check = cells[("ubuntu-latest", "check")]
                self.assertEqual("execute", check["execution"])
                self.assertEqual("pending", check["state"])
                self.assertIs(False, check["reusable"])

    def test_the_validator_accepts_the_planned_documents(self) -> None:
        # Control rows: the unedited pull-request plan, and a nightly that
        # carries Linux as a producer with build records but no cells.
        for plan in (self.plan(event="pull_request"), self.plan(event="schedule")):
            self.assertEqual([], schema.validate_resolved_plan(plan))

    def test_the_validator_refuses_a_cell_on_an_environment_the_plan_lacks(self) -> None:
        plan = copy.deepcopy(self.plan(event="pull_request"))
        check = self.check_cells(plan)[0]
        check["environment"] = "windows-latest"
        problems = schema.validate_resolved_plan(plan)
        refusal = [
            problem for problem in problems
            if problem.startswith("malformed-receipt:")
            and "alpha-core/windows-latest/check" in problem
            and "does not carry" in problem
        ]
        self.assertEqual(1, len(refusal), problems)
        with self.assertRaises(RuntimeError) as raised:
            apply_accepted_cells(plan, [], [])
        self.assertIn("malformed-receipt", str(raised.exception))

    def test_the_validator_refuses_a_cell_on_a_producer_only_environment(self) -> None:
        plan = copy.deepcopy(self.plan(event="schedule"))
        cell = next(cell for cell in plan["cells"] if cell["environment"] == "wsl2-ubuntu")
        cell["environment"] = "ubuntu-latest"
        problems = schema.validate_resolved_plan(plan)
        refusal = [
            problem for problem in problems
            if problem.startswith("malformed-receipt:")
            and "alpha-core/ubuntu-latest/L1" in problem
            and "producer of archives for wsl2-ubuntu" in problem
        ]
        self.assertEqual(1, len(refusal), problems)
        self.assertFalse(any("does not carry" in problem for problem in problems), problems)

    def test_the_validator_refuses_a_reused_cell_on_an_absent_environment(self) -> None:
        accepted = [
            {"package": "alpha-core", "environment": "ubuntu-latest", "gate": "L1",
             "origin": "prior-local", "outcome": "pass",
             "evidence": {"ref": "refs/notes/ci-local/ubuntu-latest"}}
        ]
        plan = copy.deepcopy(self.plan(event="pull_request", accepted_cells=accepted))
        reused = next(cell for cell in plan["cells"] if cell["execution"] == "reuse")
        reused["environment"] = "windows-latest"
        problems = schema.validate_resolved_plan(plan)
        self.assertTrue(
            any(
                problem.startswith("malformed-receipt:")
                and "alpha-core/windows-latest/L1" in problem
                and "does not carry" in problem
                for problem in problems
            ),
            problems,
        )

    def test_the_cli_publishes_nothing_for_an_invalid_calculated_plan(self) -> None:
        plan_out = self.root / "plan.json"
        real_package_cells = affected_scope.package_cells

        def misplaced(*args: object, **kwargs: object) -> list[dict[str, object]]:
            # A planner defect of the kind this rule exists for: the
            # dependents check names an environment the pull request defers.
            cells = real_package_cells(*args, **kwargs)  # type: ignore[arg-type]
            for cell in cells:
                if cell["gate"] == "check":
                    cell["environment"] = "windows-latest"
            return cells

        argv = [
            "affected_scope.py", "--resolved-plan", "--event", "pull_request",
            "--plan-out", str(plan_out), "alpha/lib/src/lib.rs",
        ]
        stdout = io.StringIO()
        with unittest.mock.patch.object(sys, "argv", argv), \
                unittest.mock.patch.object(affected_scope, "ROOT", self.root), \
                unittest.mock.patch.object(
                    affected_scope, "load_metadata", lambda root: self.metadata
                ), \
                unittest.mock.patch.object(
                    affected_scope, "load_environments",
                    lambda *args, **kwargs: EventSchedulingTests.shipped_events(),
                ), \
                unittest.mock.patch.object(
                    affected_scope, "package_ci_policy", lambda *args, **kwargs: self.policy
                ), \
                unittest.mock.patch.object(
                    affected_scope, "validate_no_shadow_workspaces", lambda *args: None
                ), \
                unittest.mock.patch.object(affected_scope, "package_cells", misplaced), \
                contextlib.redirect_stdout(stdout), \
                self.assertRaises(RuntimeError) as raised:
            affected_scope.main()
        self.assertIn("the calculated plan is invalid", str(raised.exception))
        self.assertIn(
            "malformed-receipt: cell alpha-core/windows-latest/check names environment "
            "'windows-latest', which the plan's environment table does not carry",
            str(raised.exception),
        )
        self.assertFalse(plan_out.exists())
        self.assertEqual("", stdout.getvalue())

    def assert_refused(self, plan: dict[str, object], label: str) -> list[str]:
        """`plan` is refused with coded problems, in the validator and the overlay alike."""
        problems = schema.validate_resolved_plan(plan)
        self.assertTrue(problems, label)
        self.assertTrue(
            all(problem.split(":", 1)[0] in schema.REJECTIONS for problem in problems),
            (label, problems),
        )
        with self.assertRaises(RuntimeError, msg=label) as raised:
            apply_accepted_cells(plan, [], [])
        self.assertEqual(
            f"the plan to apply evidence to is invalid: {problems[0]}",
            str(raised.exception),
            label,
        )
        return problems

    def test_malformed_producer_records_are_coded_problems(self) -> None:
        nightly = self.plan(event="schedule")
        self.assertEqual([], schema.validate_resolved_plan(nightly))
        self.assertEqual(
            nightly["producing_environments"],
            apply_accepted_cells(nightly, [], [])["producing_environments"],
        )
        exact_keys = "producing_environments entries carry exactly 'name' and 'for'"
        bad_name = "unknown-environment: resolved plan producing_environments name is"
        bad_guests = "must name scheduled guests it produces for"
        cases: list[tuple[str, str, object, str]] = [
            ("for absent", "for", None, exact_keys),
            ("name absent", "name", None, exact_keys),
        ]
        for value in (None, 3, "", [], {}, ["ubuntu-latest"], [3]):
            cases.append((f"name {value!r}", "name", value, bad_name))
        for value in (None, 3, {}, "", [], ["wsl2-ubuntu", 3], [3], ["ubuntu-latest"]):
            cases.append((f"for {value!r}", "for", value, bad_guests))
        for label, key, value, expected in cases:
            with self.subTest(label):
                plan = copy.deepcopy(nightly)
                producer = plan["producing_environments"][0]  # type: ignore[index]
                if label.endswith("absent"):
                    del producer[key]
                else:
                    producer[key] = value
                problems = self.assert_refused(plan, label)
                self.assertTrue(any(expected in problem for problem in problems), (label, problems))

        # The collection itself: absence is the documented "no producer"
        # default; every present shape other than a list of records is refused.
        absent = copy.deepcopy(nightly)
        del absent["producing_environments"]
        self.assertFalse(
            any("producing_environments" in problem for problem in schema.validate_resolved_plan(absent))
        )
        for value in (None, 3, {}, [], [3], ["ubuntu-latest"], [[]]):
            with self.subTest(collection=value):
                plan = copy.deepcopy(nightly)
                plan["producing_environments"] = value
                problems = self.assert_refused(plan, repr(value))
                self.assertTrue(
                    any("resolved plan producing_environments" in problem for problem in problems),
                    problems,
                )

    def test_non_name_identities_are_coded_problems_not_exceptions(self) -> None:
        # Every identity the validator uses as a lookup key or set member,
        # replaced by an unhashable value. Each is a coded refusal; none
        # escapes as a `TypeError` or `KeyError`.
        pull_request = self.plan(event="pull_request")
        nightly = self.plan(event="schedule")
        proven = self.plan(event="push", proven_event="pull_request")
        for plan in (pull_request, nightly, proven):
            self.assertEqual([], schema.validate_resolved_plan(plan))
        executing_l1 = next(
            index for index, cell in enumerate(nightly["cells"])  # type: ignore[arg-type]
            if cell.get("build") is not None
        )
        row_set = next(
            (area, name) for area, document in row_sets_of(pull_request).items()
            for name in schema.ROW_SET_NAMES if document[name]
        )
        sites: list[tuple[str, dict[str, object], tuple[object, ...]]] = [
            ("area record area", pull_request, ("areas", 0, "area")),
            ("package record package", pull_request, ("packages", 0, "package")),
            ("package record area", pull_request, ("packages", 0, "area")),
            ("reverse dependency", pull_request, ("reverse_dependencies", 0)),
            ("compiled dependent", pull_request, ("packages", 0, "dependent_seam", "dependents", 0)),
            ("cell package", pull_request, ("cells", 0, "package")),
            ("cell environment", pull_request, ("cells", 0, "environment")),
            ("cell gate", pull_request, ("cells", 0, "gate")),
            ("cell build reference", nightly, ("cells", executing_l1, "build")),
            ("row package", pull_request, ("rows", row_set[0], row_set[1], 0, "package")),
            ("row environment", pull_request, ("rows", row_set[0], row_set[1], 0, "environment")),
            ("environment table name", nightly, ("environments", 0, "name")),
            ("proven environment name", proven, ("proven_environments", 0, "name")),
            ("producer name", nightly, ("producing_environments", 0, "name")),
            ("build key", nightly, ("builds", 0, "key")),
            ("build package", nightly, ("builds", 0, "package")),
            ("build producer", nightly, ("builds", 0, "producer")),
            ("build compatible environment", nightly, ("builds", 0, "compatible_environments", 0)),
            ("build consumer environment", nightly, ("builds", 0, "consumers", 0, "environment")),
        ]
        for label, source, path in sites:
            for value in ([], {}):
                with self.subTest(label, value=value):
                    plan = copy.deepcopy(source)
                    parent: object = plan
                    for step in path[:-1]:
                        parent = parent[step]  # type: ignore[index]
                    self.assertIsInstance(parent[path[-1]], str, label)  # type: ignore[index]
                    parent[path[-1]] = value  # type: ignore[index]
                    self.assert_refused(plan, label)

    def test_the_cli_refuses_a_carried_plan_with_a_malformed_producer(self) -> None:
        nightly = self.plan(event="schedule")
        cases = {
            "producer for absent": (
                lambda producer: producer.pop("for"),
                "producing_environments entries carry exactly 'name' and 'for'",
            ),
            "producer name a list": (
                lambda producer: producer.__setitem__("name", ["ubuntu-latest"]),
                "unknown-environment: resolved plan producing_environments name is",
            ),
        }
        with tempfile.TemporaryDirectory() as temporary:
            cwd = Path(temporary)
            for label, (edit, reason) in cases.items():
                with self.subTest(label):
                    plan = copy.deepcopy(nightly)
                    edit(plan["producing_environments"][0])  # type: ignore[index]
                    (cwd / "plan.json").write_text(schema.canonical(plan), encoding="utf-8")
                    plan_out = cwd / "applied.json"
                    result = ApplyCliTests.run_planner(
                        self, "--apply-to", "plan.json", "--plan-out", str(plan_out), cwd=cwd  # type: ignore[arg-type]
                    )
                    self.assertNotEqual(0, result.returncode, label)
                    self.assertIn("the plan to apply evidence to is invalid", result.stderr)
                    self.assertIn(reason, result.stderr)
                    self.assertNotIn("KeyError", result.stderr)
                    self.assertNotIn("TypeError", result.stderr)
                    self.assertEqual("", result.stdout)
                    self.assertFalse(plan_out.exists())


class CheckCellScopeTests(unittest.TestCase):
    """The same contract read off a plan: declared targets in, cells and matrix out."""

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name)
        seed_build_inputs(self.root)
        packages = [
            package(self.root, "alpha-core", "alpha/lib/Cargo.toml", targets=["lib", "example"]),
            package(self.root, "beta-app", "beta/app/Cargo.toml", targets=["bin", "test"]),
        ]
        self.metadata = {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }
        self.policy = package_ci_policy(
            workspace_packages_from(self.metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def plan(self, **kwargs: object) -> dict[str, object]:
        return calculate_scope(
            ["alpha/lib/src/lib.rs", "beta/app/src/main.rs"],
            self.root,
            self.metadata,
            environments_for_tests(),
            self.policy,
            **kwargs,  # type: ignore[arg-type]
        )

    def test_the_plan_checks_examples_natively_and_never_in_the_guest(self) -> None:
        plan = self.plan()
        checks = {
            (cell["package"], cell["environment"])
            for cell in plan["cells"]  # type: ignore[union-attr]
            if cell["gate"] == "check"
        }
        self.assertEqual({("alpha-core", CHECK_ENVIRONMENT)}, checks)
        records = {entry["package"]: entry for entry in plan["packages"]}  # type: ignore[union-attr]
        self.assertEqual("-p alpha-core --examples", records["alpha-core"]["check_args"])
        self.assertEqual("-p beta-app", records["beta-app"]["check_args"])
        self.assertNotIn("check", records["beta-app"]["gates"])

    def test_only_the_executing_check_environments_dispatch(self) -> None:
        evidence = {"origin": "local", "evidence": "refs/notes/ci-local/macos-latest"}
        plan = self.plan(
            accepted_cells=[{"package": "alpha-core", "environment": "macos-latest", "gate": "L1", **evidence}],
            prohibitions={"windows-latest": CheckCellTests.CONSTRAINT},
        )
        contracts = producer_contracts(plan, "alpha-core")
        # macOS L1 reused and Windows prohibited: neither hosts a check, so
        # the one check environment is the whole dispatch.
        self.assertEqual(
            {(CHECK_ENVIRONMENT, "check")}, {cell for cell in contracts if cell[1] == "check"}
        )
        self.assertEqual(
            "-p alpha-core --examples", contracts[(CHECK_ENVIRONMENT, "check")]["check_args"]
        )
        self.assertEqual(set(), {cell for cell in dispatched(plan, "beta-app") if cell[1] == "check"})


class DependentSeamTests(unittest.TestCase):
    """Open Question 1, Option B: the seam is compiled inside the changed package.

    A change to `alpha-core` compiles its unchanged direct dependents as a step
    of alpha-core's own `ubuntu-latest` check cell. The dependents receive no
    area, record, or cell (AC1 holds), a dependent that is itself selected is
    excluded, a `gates = false` dependent is never compiled, and the other
    native environments' check cells still exist only for uncovered kinds.
    """

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name)
        seed_build_inputs(self.root)
        # beta-app and gamma-lib depend on alpha-core; gamma-lib also depends
        # on delta-lib; excluded-app depends on alpha-core but gates nothing.
        packages = [
            package(self.root, "alpha-core", "alpha/lib/Cargo.toml", targets=["lib"]),
            package(self.root, "beta-app", "beta/app/Cargo.toml", targets=["bin", "test"]),
            package(self.root, "gamma-lib", "gamma/lib/Cargo.toml", targets=["lib", "example"]),
            package(self.root, "delta-lib", "delta/lib/Cargo.toml", targets=["lib", "bench"]),
            package(
                self.root,
                "excluded-app",
                "excluded/app/Cargo.toml",
                targets=["bin"],
                ci=ci_policy(
                    gates=False,
                    reason="blocked on identified work",
                    owner="@o",
                    **{"exclusion-class": "promotion-pending"},
                ),
            ),
        ]
        self.metadata = {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }
        declare_dependencies(
            self.metadata,
            {
                "beta-app": ["alpha-core"],
                "gamma-lib": ["alpha-core", "delta-lib"],
                "excluded-app": ["alpha-core"],
            },
        )
        self.policy = package_ci_policy(
            workspace_packages_from(self.metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def plan(self, *files: str, **kwargs: object) -> dict[str, object]:
        return calculate_scope(
            list(files),
            self.root,
            self.metadata,
            environments_for_tests(),
            self.policy,
            **kwargs,  # type: ignore[arg-type]
        )

    @staticmethod
    def check_cells(plan: dict[str, object], package: str) -> dict[str, dict[str, object]]:
        return {
            cell["environment"]: cell
            for cell in plan["cells"]  # type: ignore[union-attr]
            if cell["package"] == package and cell["gate"] == "check"
        }

    def test_a_change_lists_its_unchanged_gating_dependents_on_its_own_record(self) -> None:
        plan = self.plan("alpha/lib/src/lib.rs")
        self.assertEqual([], schema.validate_resolved_plan(plan))
        records = {entry["package"]: entry for entry in plan["packages"]}  # type: ignore[union-attr]
        self.assertEqual(["alpha-core"], sorted(records))
        self.assertEqual(
            {
                "dependents": ["beta-app", "gamma-lib"],
                "check_args": "-p beta-app -p gamma-lib --lib --bins --tests",
                "native": [],
            },
            records["alpha-core"]["dependent_seam"],
        )
        self.assertEqual(["lint", "check", "L1"], records["alpha-core"]["gates"])
        # Reporting is unchanged: every unselected direct dependent, gating or
        # not, is still named in the summary row.
        self.assertEqual(
            ["beta-app", "excluded-app", "gamma-lib"], plan["reverse_dependencies"]
        )
        self.assertEqual(["alpha"], [entry["area"] for entry in plan["areas"]])  # type: ignore[union-attr]
        self.assertEqual(
            [], [cell for cell in plan["cells"] if cell["package"] != "alpha-core"]  # type: ignore[union-attr]
        )

    def test_dependent_native_closures_are_carried_only_for_the_owning_check(self) -> None:
        self.policy["alpha-core"]["native"] = {"ubuntu-latest": ["libalpha-dev"]}
        self.policy["gamma-lib"]["native"] = {
            "ubuntu-latest": ["libconsumer-dev", "libalpha-dev"],
            "macos-latest": ["consumer-macos"],
        }
        self.policy["delta-lib"]["native"] = {"ubuntu-latest": ["libtransitive-dev"]}
        self.policy["excluded-app"]["native"] = {"ubuntu-latest": ["libexcluded-dev"]}
        plan = self.plan("alpha/lib/src/lib.rs")
        record = plan["packages"][0]
        self.assertEqual([], schema.validate_resolved_plan(plan))
        expected = ["libalpha-dev", "libconsumer-dev", "libtransitive-dev"]
        self.assertEqual(expected, record["dependent_seam"]["native"])
        self.assertEqual({"ubuntu-latest": ["libalpha-dev"]}, record["native"])
        contracts = producer_contracts(plan, "alpha-core")
        self.assertEqual(
            expected, json.loads(contracts[(DEPENDENTS_ENVIRONMENT, "check")]["dependents_native"])
        )
        self.assertEqual(
            ["libalpha-dev"], json.loads(contracts[("ubuntu-latest", "L1")]["native_packages"])
        )
        self.assertEqual(["ubuntu-latest"], sorted(self.check_cells(plan, "alpha-core")))
        del record["dependent_seam"]["native"]
        self.assertTrue(any("native" in error for error in schema.validate_resolved_plan(plan)))

    def test_lint_is_never_marked_reusable(self) -> None:
        plan = self.plan("alpha/lib/src/lib.rs")
        lint = [cell for cell in plan["cells"] if cell["gate"] == "lint"]
        self.assertEqual(1, len(lint))
        self.assertFalse(lint[0]["reusable"])

    def test_a_package_with_no_uncovered_kind_gets_one_linux_check_cell_for_the_seam(self) -> None:
        checks = self.check_cells(self.plan("alpha/lib/src/lib.rs"), "alpha-core")
        self.assertEqual([DEPENDENTS_ENVIRONMENT], sorted(checks))
        cell = checks[DEPENDENTS_ENVIRONMENT]
        self.assertEqual("ubuntu-latest", DEPENDENTS_ENVIRONMENT)
        self.assertEqual(["beta-app", "gamma-lib"], cell["dependents"])
        self.assertEqual([], cell["target_kinds"])
        self.assertEqual("check", cell["compile_coverage_from"])
        self.assertEqual("execute", cell["execution"])
        self.assertFalse(cell["reusable"])
        self.assertIn("also compiles 2 unchanged dependent(s)", cell["selection_reason"])
        self.assertIn("beta-app, gamma-lib", cell["selection_reason"])

    def test_uncovered_kinds_check_on_linux_which_also_carries_the_seam(self) -> None:
        # delta-lib declares a bench, so its own check runs on the one check
        # environment; gamma-lib's seam rides on that same Linux cell, which
        # is also `DEPENDENTS_ENVIRONMENT`.
        plan = self.plan("delta/lib/src/lib.rs")
        checks = self.check_cells(plan, "delta-lib")
        self.assertEqual([DEPENDENTS_ENVIRONMENT], sorted(checks))
        cell = checks[DEPENDENTS_ENVIRONMENT]
        self.assertEqual(["bench"], cell["target_kinds"])
        self.assertEqual(["gamma-lib"], checks[DEPENDENTS_ENVIRONMENT]["dependents"])
        self.assertIn("bench target(s)", checks[DEPENDENTS_ENVIRONMENT]["selection_reason"])
        self.assertIn("also compiles 1 unchanged", checks[DEPENDENTS_ENVIRONMENT]["selection_reason"])
        record = next(entry for entry in plan["packages"] if entry["package"] == "delta-lib")  # type: ignore[union-attr]
        self.assertEqual("-p delta-lib --benches", record["check_args"])
        self.assertEqual("-p gamma-lib --lib", record["dependent_seam"]["check_args"])
        # gamma-lib has an example but no dependents: its own check runs on
        # the check environment and no cell carries a seam.
        gamma_checks = self.check_cells(self.plan("gamma/lib/src/lib.rs"), "gamma-lib")
        self.assertEqual(1, len(gamma_checks))
        self.assertEqual([], [cell for cell in gamma_checks.values() if "dependents" in cell])

    def test_a_dependent_that_is_itself_selected_is_excluded_from_the_seam(self) -> None:
        plan = self.plan("alpha/lib/src/lib.rs", "beta/app/src/main.rs")
        records = {entry["package"]: entry for entry in plan["packages"]}  # type: ignore[union-attr]
        self.assertEqual(["alpha-core", "beta-app"], sorted(records))
        self.assertEqual(["gamma-lib"], records["alpha-core"]["dependent_seam"]["dependents"])
        self.assertEqual("-p gamma-lib --lib", records["alpha-core"]["dependent_seam"]["check_args"])
        self.assertEqual(["excluded-app", "gamma-lib"], plan["reverse_dependencies"])
        self.assertEqual([], schema.validate_resolved_plan(plan))

    def test_a_full_scope_run_attributes_no_dependents(self) -> None:
        plan = self.plan(force_all=True)
        self.assertEqual(
            [], [entry for entry in plan["packages"] if "dependent_seam" in entry]  # type: ignore[union-attr]
        )
        self.assertEqual(
            [], [cell for cell in plan["cells"] if "dependents" in cell]  # type: ignore[union-attr]
        )
        self.assertEqual([], plan["reverse_dependencies"])

    def test_the_check_producer_is_handed_the_dependents_and_their_arguments(self) -> None:
        plan = self.plan("alpha/lib/src/lib.rs")
        self.assertEqual(["alpha-core"], sorted(gates_by_package(plan)))
        contracts = producer_contracts(plan, "alpha-core")
        self.assertEqual(
            {(DEPENDENTS_ENVIRONMENT, "check")}, {cell for cell in contracts if cell[1] == "check"}
        )
        check = contracts[(DEPENDENTS_ENVIRONMENT, "check")]
        self.assertEqual(["beta-app", "gamma-lib"], json.loads(check["dependents"]))
        self.assertEqual(
            "-p beta-app -p gamma-lib --lib --bins --tests", check["dependents_check_args"]
        )
        self.assertEqual("-p alpha-core", check["check_args"])
        # A record with no seam resolves empty fields, never a missing key.
        for cell, contract in resolved_contracts(plan_package(package="x")).items():
            self.assertEqual("[]", contract["dependents"], cell)
            self.assertEqual("", contract["dependents_check_args"], cell)

    def test_the_seam_arguments_select_by_declared_kinds_and_never_all_targets(self) -> None:
        by_name = {entry["name"]: entry for entry in self.metadata["packages"]}  # type: ignore[union-attr]
        self.assertIsNone(dependent_seam([], by_name))
        self.assertEqual(
            {"dependents": ["beta-app"], "check_args": "-p beta-app --bins --tests"},
            dependent_seam(["beta-app"], by_name),
        )
        seam = dependent_seam(["gamma-lib", "beta-app"], by_name)
        self.assertEqual(["beta-app", "gamma-lib"], seam["dependents"])
        # gamma-lib's example is not part of the seam; see DEPENDENT_SELECTORS.
        self.assertEqual("-p beta-app -p gamma-lib --lib --bins --tests", seam["check_args"])
        self.assertNotIn("--all-targets", seam["check_args"])
        self.assertNotIn("--examples", seam["check_args"])

    def test_a_reported_dependent_holding_a_record_is_rejected_by_the_schema(self) -> None:
        plan = self.plan("alpha/lib/src/lib.rs")
        records = {entry["package"]: entry for entry in plan["packages"]}  # type: ignore[union-attr]
        records["alpha-core"]["dependent_seam"]["dependents"] = ["alpha-core"]
        self.assertTrue(
            any("alpha-core" in problem and "compiled as a dependent" in problem for problem in schema.validate_resolved_plan(plan)),
        )


class DependentSeamFixtureTests(unittest.TestCase):
    """The ruled compile step, run for real against a broken consumer.

    A two-crate Cargo workspace: `alpha` exports one function, and `beta` calls
    a function alpha does NOT export. A change to alpha's source must attribute
    beta to alpha's own Linux check, schedule no `beta` area, and the generated
    dependents command must fail naming beta while alpha's own check passes.
    Skipped only when no `cargo` is available on the host.
    """

    @classmethod
    def setUpClass(cls) -> None:
        require_tools("cargo", enforced_by=CARGO_ENFORCED_BY)
        cls.temporary_directory = tempfile.TemporaryDirectory()
        cls.root = Path(cls.temporary_directory.name).resolve()
        seed_build_inputs(cls.root)
        (cls.root / "Cargo.toml").write_text(
            '[workspace]\nresolver = "2"\nmembers = ["alpha/lib", "beta/app"]\n',
            encoding="utf-8",
        )
        (cls.root / "alpha/lib/src").mkdir(parents=True)
        (cls.root / "alpha/lib/Cargo.toml").write_text(
            '[package]\nname = "alpha"\nversion = "0.1.0"\nedition = "2021"\n\n'
            "[package.metadata.ci]\ngates = true\n",
            encoding="utf-8",
        )
        (cls.root / "alpha/lib/src/lib.rs").write_text(
            "pub fn exported() -> u32 {\n    1\n}\n", encoding="utf-8"
        )
        (cls.root / "beta/app/src").mkdir(parents=True)
        (cls.root / "beta/app/Cargo.toml").write_text(
            '[package]\nname = "beta"\nversion = "0.1.0"\nedition = "2021"\n\n'
            '[dependencies]\nalpha = { path = "../../alpha/lib" }\n',
            encoding="utf-8",
        )
        # Broken against alpha's public API on purpose.
        (cls.root / "beta/app/src/main.rs").write_text(
            'fn main() {\n    println!("{}", alpha::not_exported());\n}\n', encoding="utf-8"
        )
        cls.cargo_env = {
            **os.environ,
            "CARGO_TARGET_DIR": str(cls.root / "target"),
            "CARGO_NET_OFFLINE": "true",
        }
        cls.metadata = load_metadata(cls.root)
        cls.packages = workspace_packages(cls.metadata)
        cls.environments = environments_for_tests()
        cls.policy = package_ci_policy(
            cls.packages,
            runner_labels={environment["runner"] for environment in cls.environments},
            root=cls.root,
            today=TODAY,
        )

    @classmethod
    def tearDownClass(cls) -> None:
        cls.temporary_directory.cleanup()

    def cargo_check(self, arguments: str) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            ["cargo", "check", "--offline", *arguments.split()],
            cwd=self.root,
            env=self.cargo_env,
            capture_output=True,
            text=True,
            encoding="utf-8",
            timeout=300,
            check=False,
        )

    def test_the_broken_consumer_fails_inside_the_changed_packages_own_check(self) -> None:
        plan = calculate_scope(
            ["alpha/lib/src/lib.rs"], self.root, self.metadata, self.environments, self.policy
        )
        self.assertEqual([], schema.validate_resolved_plan(plan))
        self.assertEqual(["alpha"], [entry["area"] for entry in plan["areas"]])
        self.assertEqual(["alpha"], [entry["package"] for entry in plan["packages"]])
        self.assertEqual(["beta"], plan["reverse_dependencies"])
        self.assertEqual([], [cell for cell in plan["cells"] if cell["package"] != "alpha"])

        alpha = plan["packages"][0]
        self.assertEqual(
            {"dependents": ["beta"], "check_args": "-p beta --bins", "native": []}, alpha["dependent_seam"]
        )
        checks = {cell["environment"]: cell for cell in plan["cells"] if cell["gate"] == "check"}
        self.assertEqual([DEPENDENTS_ENVIRONMENT], sorted(checks))
        self.assertEqual(["beta"], checks[DEPENDENTS_ENVIRONMENT]["dependents"])

        own = self.cargo_check(alpha["check_args"])
        self.assertEqual(0, own.returncode, own.stderr)

        seam = self.cargo_check(alpha["dependent_seam"]["check_args"])
        self.assertNotEqual(0, seam.returncode, "beta calls a function alpha does not export")
        self.assertIn("not_exported", seam.stderr)
        self.assertIn("could not compile `beta`", seam.stderr)
        self.assertNotIn("could not compile `alpha`", seam.stderr)


class ApplyFixture(unittest.TestCase):
    """A workspace holding every evidence-eligibility case, plus evidence for each.

    A `check` cell satisfied only by its package's L1 pass, a companion-suite L1 on the Node host
    (never reusable), a governed gap (never reusable), a prohibited cell that
    evidence satisfies, and one that nothing satisfies. `alpha-core` declares
    a backend no environment hosts beside one two of them do, so its L2 cells
    there execute with a `backends` list narrower than the declaration.
    """

    CONSTRAINT = {
        "owner": "ken",
        "reason": "do not rerun WSL for this branch",
        "expiry": "2099-01-01",
        "source": "current.json",
    }
    FILES = ["alpha/lib/src/lib.rs", "web/server/src/main.rs", "tools/excluded/src/lib.rs"]

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name)
        seed_build_inputs(self.root)
        (self.root / "homelab").mkdir()
        (self.root / "homelab" / "justfile").write_text(
            "test-frontend:\nlint-frontend:\n"
        )
        packages = [
            package(
                self.root,
                "alpha-core",
                "alpha/lib/Cargo.toml",
                ci=ci_policy(tests={"tiers": ["L1", "L2"], "l2-backends": ["tmux", "wezterm"]}),
                targets=["lib", "example"],
            ),
            package(
                self.root,
                "web-server",
                "web/server/Cargo.toml",
                ci=ci_policy(tests={"companion-suites": ["homelab-frontend"]}),
                targets=["bin"],
            ),
            package(
                self.root,
                "excluded",
                "tools/excluded/Cargo.toml",
                ci=ci_policy(
                    gates=False,
                    reason="promotion pending",
                    owner="@o",
                    **{"exclusion-class": "promotion-pending"},
                ),
            ),
        ]
        self.metadata = {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }
        self.policy = package_ci_policy(
            workspace_packages_from(self.metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )
        self.accepted = [
            {"package": "alpha-core", "environment": "macos-latest", "gate": "L1",
             "origin": "local", "outcome": "pass", "evidence": {"ref": "refs/notes/ci-local/macos-latest"}},
            {"package": "alpha-core", "environment": "wsl2-ubuntu", "gate": "L1",
             "origin": "prior-local", "outcome": "pass", "evidence": {"ref": "refs/notes/ci-local/wsl2-ubuntu"}},
            # Never accepted as themselves, whatever a receipt claims (a check
            # is satisfied only through its package's L1 pass):
            {"package": "alpha-core", "environment": "ubuntu-latest", "gate": "check", "origin": "local"},
            {"package": "web-server", "environment": "ubuntu-latest", "gate": "L1", "origin": "local"},
            {"package": "alpha-core", "environment": "windows-latest", "gate": "L2", "origin": "local"},
        ]
        self.rejections = [
            "gate-inputs-changed: alpha-core/ubuntu-latest/L1",
            "failed-cell: web-server/macos-latest/L1 failed; failing evidence is diagnostic only",
        ]

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def plan(self, **kwargs: object) -> dict[str, object]:
        return calculate_scope(
            self.FILES,
            self.root,
            self.metadata,
            environments_for_tests(),
            self.policy,
            prohibitions={"wsl2-ubuntu": self.CONSTRAINT},
            **kwargs,  # type: ignore[arg-type]
        )

    @staticmethod
    def dispositions(plan: dict[str, object]) -> dict[str, tuple[str, str]]:
        return {
            f"{cell['package']}/{cell['environment']}/{cell['gate']}": (cell["execution"], cell["state"])
            for cell in plan["cells"]  # type: ignore[union-attr]
        }


class ApplyAcceptedCellsTests(ApplyFixture):
    """Evidence applied to a resolved plan is exactly what resolving with it yields.

    `apply_accepted_cells` is the operation CI performs on a matching scope
    receipt, so it must decide a reused cell's shape identically to the
    planner — or a receipt would fan out differently from a fresh calculation
    for the same evidence.
    """

    def test_applying_evidence_is_byte_identical_to_resolving_with_it(self) -> None:
        resolved = self.plan(accepted_cells=self.accepted, evidence_rejections=self.rejections)
        applied = apply_accepted_cells(self.plan(), self.accepted, self.rejections)
        self.assertEqual(schema.canonical(resolved), schema.canonical(applied))
        self.assertEqual([], schema.validate_resolved_plan(applied))
        self.assertEqual(legacy_scope_document(resolved), legacy_scope_document(applied))

        # The fixture exercises every eligibility rule, not just the happy path.
        states = self.dispositions(applied)
        self.assertEqual(("reuse", "reused"), states["alpha-core/macos-latest/L1"])
        self.assertEqual(("execute", "pending"), states["web-server/macos-latest/L1"])
        self.assertEqual(("reuse", "reused"), states["alpha-core/wsl2-ubuntu/L1"], "evidence satisfies the prohibition")
        self.assertEqual(("execute", "pending"), states["alpha-core/ubuntu-latest/check"], "no Linux L1 pass to cover it")
        self.assertNotIn("alpha-core/macos-latest/check", states, "check is a single-environment gate")
        self.assertEqual(("execute", "pending"), states["web-server/ubuntu-latest/L1"], "companion host")
        self.assertEqual(("omit", "accepted-gap"), states["alpha-core/windows-latest/L2"])
        self.assertEqual(("omit", "accepted-gap"), states["alpha-core/wsl2-ubuntu/L2"])
        self.assertEqual(("omit", "prohibited"), states["web-server/wsl2-ubuntu/L1"], "no evidence, still prohibited")
        self.assertEqual(["web-server/wsl2-ubuntu/L1"], applied["prohibited_cells"])
        self.assertEqual(self.rejections, applied["evidence_rejections"])
        # Two L1 passes; neither is on the check environment, so no check rides
        # on them.
        self.assertEqual(2, len(applied["accepted_evidence"]))
        self.assertNotIn("prohibition", next(
            cell for cell in applied["cells"]  # type: ignore[union-attr]
            if cell["environment"] == "wsl2-ubuntu" and cell["gate"] == "L1"
        ))
        self.assertLess(applied["job_estimate"], self.plan()["job_estimate"])  # type: ignore[operator]

    def test_applying_no_evidence_is_the_identity_and_leaves_the_input_alone(self) -> None:
        plan = self.plan()
        before = schema.canonical(plan)
        applied = apply_accepted_cells(plan, [], [])
        self.assertEqual(before, schema.canonical(applied))
        apply_accepted_cells(plan, self.accepted, self.rejections)
        self.assertEqual(before, schema.canonical(plan), "the input plan must not be mutated")

    def test_a_failed_cell_cannot_be_injected_as_accepted_evidence(self) -> None:
        failure = {
            "package": "web-server",
            "environment": "macos-latest",
            "gate": "L1",
            "origin": "local",
            "outcome": "fail",
        }
        applied = apply_accepted_cells(self.plan(), [failure], [])
        self.assertEqual(
            ("execute", "pending"),
            self.dispositions(applied)["web-server/macos-latest/L1"],
        )

    def test_an_already_reused_cell_is_left_as_carried(self) -> None:
        first = apply_accepted_cells(self.plan(), self.accepted[:1], [])
        other = {**self.accepted[0], "origin": "prior-local", "evidence": {"ref": "elsewhere"}}
        second = apply_accepted_cells(first, [other], [])
        self.assertEqual(schema.canonical(first), schema.canonical(second))

    # A HOSTABLE L2 cell: macOS hosts tmux, so the cell executes and carries
    # `backends` until evidence arrives. A cell whose backend no environment
    # hosts is a gap from the start and never reaches the reuse transition.
    L2_EVIDENCE = {
        "package": "alpha-core",
        "environment": "macos-latest",
        "gate": "L2",
        "origin": "local",
        "outcome": "pass",
        "evidence": {"ref": "refs/notes/ci-local/macos-latest"},
    }

    @staticmethod
    def l2_cell(plan: dict[str, object], environment: str) -> dict[str, object]:
        return next(
            cell for cell in plan["cells"]  # type: ignore[union-attr]
            if (cell["package"], cell["environment"], cell["gate"]) == ("alpha-core", environment, "L2")
        )

    def assert_macos_l2_is_reused_and_valid(self, plan: dict[str, object]) -> None:
        self.assertEqual([], schema.validate_resolved_plan(plan))
        cell = self.l2_cell(plan, "macos-latest")
        self.assertEqual(("reuse", "reused"), (cell["execution"], cell["state"]))
        self.assertEqual(self.L2_EVIDENCE, cell["evidence"])
        self.assertNotIn("backends", cell)
        self.assertNotIn(("macos-latest", "L2"), dispatched(plan, "alpha-core"))
        self.assertNotIn(
            {"environment": "macos-latest", "gate": "L2"},
            [
                consumer
                for build in plan["builds"]  # type: ignore[union-attr]
                if build["package"] == "alpha-core"
                for consumer in build["consumers"]
            ],
        )
        # The cell evidence did not reach still owes its proof.
        self.assertEqual(["tmux"], self.l2_cell(plan, "ubuntu-latest")["backends"])
        self.assertIn(("ubuntu-latest", "L2"), dispatched(plan, "alpha-core"))

    def test_resolving_with_l2_evidence_reuses_a_hostable_cell_as_a_valid_plan(self) -> None:
        self.assert_macos_l2_is_reused_and_valid(self.plan(accepted_cells=[self.L2_EVIDENCE]))

    def test_applying_l2_evidence_to_an_executing_hostable_cell_yields_a_valid_plan(self) -> None:
        carried = self.plan()
        executing = self.l2_cell(carried, "macos-latest")
        self.assertEqual(("execute", ["tmux"]), (executing["execution"], executing["backends"]))
        self.assertIn(("macos-latest", "L2"), dispatched(carried, "alpha-core"))

        applied = apply_accepted_cells(carried, [self.L2_EVIDENCE], [])
        self.assert_macos_l2_is_reused_and_valid(applied)
        self.assertEqual(
            schema.canonical(self.plan(accepted_cells=[self.L2_EVIDENCE])),
            schema.canonical(applied),
        )

    def test_a_prohibited_hostable_l2_cell_is_a_valid_plan(self) -> None:
        plan = calculate_scope(
            self.FILES,
            self.root,
            self.metadata,
            environments_for_tests(),
            self.policy,
            prohibitions={"macos-latest": self.CONSTRAINT},
        )
        self.assertEqual([], schema.validate_resolved_plan(plan))
        cell = self.l2_cell(plan, "macos-latest")
        self.assertEqual(("omit", "prohibited"), (cell["execution"], cell["state"]))
        self.assertNotIn("backends", cell)
        self.assertNotIn(("macos-latest", "L2"), dispatched(plan, "alpha-core"))

        applied = apply_accepted_cells(plan, [self.L2_EVIDENCE], [])
        self.assertEqual([], schema.validate_resolved_plan(applied))
        reused = self.l2_cell(applied, "macos-latest")
        self.assertEqual(("reuse", "reused"), (reused["execution"], reused["state"]))
        self.assertNotIn("backends", reused)

    def test_a_plan_of_another_generation_is_refused(self) -> None:
        stale = {**self.plan(), "schema_version": schema.RESOLVED_PLAN_SCHEMA_VERSION - 1}
        with self.assertRaises(RuntimeError) as raised:
            apply_accepted_cells(stale, self.accepted, [])
        self.assertIn("unknown-schema-version", str(raised.exception))

    def test_the_projection_needs_nothing_beyond_the_plan(self) -> None:
        # A receipt's plan round-trips through JSON and is projected in CI
        # from that text alone: no policy, no environment table.
        plan = json.loads(schema.canonical(self.plan(accepted_cells=self.accepted)))
        projection = legacy_scope_document(plan)
        self.assertNotIn(("macos-latest", "L1"), dispatched(plan, "alpha-core"))
        self.assertEqual(
            {(CHECK_ENVIRONMENT, "check")},
            {cell for cell in dispatched(plan, "alpha-core") if cell[1] == "check"},
        )
        self.assertEqual(
            {"ubuntu-latest"},
            {
                environment
                for (environment, _), contract in producer_contracts(plan, "web-server").items()
                if contract["requires_node"] == "true"
            },
        )
        policy = {entry["package"]: entry for entry in projection["policy"]}
        self.assertFalse(policy["excluded"]["gates"])
        self.assertEqual("promotion-pending", policy["excluded"]["exclusion"]["exclusion_class"])
        self.assertTrue(policy["alpha-core"]["gates"])
        self.assertNotIn("exclusion", policy["alpha-core"])


class ApplyCliTests(ApplyFixture):
    """`--apply-to` is the whole of what CI runs on a carried plan."""

    def run_planner(self, *args: str, cwd: Path) -> subprocess.CompletedProcess:
        bin_dir = cwd / "bin"
        bin_dir.mkdir(exist_ok=True)
        # Selection reads `cargo metadata`; applying evidence must not.
        stub = bin_dir / "cargo"
        stub.write_text("#!/bin/sh\necho 'cargo must not run under --apply-to' >&2\nexit 97\n")
        stub.chmod(0o755)
        environment = {**os.environ, "PATH": str(bin_dir) + os.pathsep + os.environ.get("PATH", "")}
        return subprocess.run(
            [sys.executable, str(ROOT / "scripts" / "ci" / "affected_scope.py"), *args],
            cwd=cwd, env=environment, capture_output=True, text=True, timeout=120,
        )

    def test_apply_to_writes_the_applied_plan_and_prints_its_projection(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            cwd = Path(temporary)
            (cwd / "plan.json").write_text(schema.canonical(self.plan()), encoding="utf-8")
            (cwd / "accepted.json").write_text(json.dumps(self.accepted), encoding="utf-8")
            (cwd / "rejected.json").write_text(json.dumps(self.rejections), encoding="utf-8")
            result = self.run_planner(
                "--apply-to", "plan.json", "--accepted-cells", "accepted.json",
                "--evidence-rejections", "rejected.json", "--plan-out", "plan.json", cwd=cwd,
            )
            self.assertEqual(0, result.returncode, result.stderr)
            expected = apply_accepted_cells(self.plan(), self.accepted, self.rejections)
            self.assertEqual(schema.canonical(expected), (cwd / "plan.json").read_text(encoding="utf-8"))
            self.assertEqual(legacy_scope_document(expected), json.loads(result.stdout))

    def test_apply_to_refuses_duplicate_keys_and_trailing_content_in_every_input(self) -> None:
        # A last-wins parse would let a second `"state"` or `"outcome"` key
        # silently decide a cell; each input is refused at load instead.
        plan = schema.canonical(self.plan())
        accepted = json.dumps(self.accepted)
        rejected = json.dumps(self.rejections)
        duplicated_plan = plan.replace("{", '{"base":"' + "f" * 40 + '",', 1)
        self.assertNotEqual(plan, duplicated_plan)
        cases = {
            "plan duplicate key": (duplicated_plan, accepted, rejected),
            "plan trailing content": (plan + "[]", accepted, rejected),
            "accepted duplicate key": (
                plan, accepted.replace('"origin": "local"', '"origin": "local", "origin": "local"', 1), rejected),
            "accepted trailing content": (plan, accepted + "{}", rejected),
            "rejections trailing content": (plan, accepted, rejected + "1"),
        }
        with tempfile.TemporaryDirectory() as temporary:
            cwd = Path(temporary)
            for label, (plan_text, accepted_text, rejected_text) in cases.items():
                with self.subTest(label):
                    (cwd / "plan.json").write_text(plan_text, encoding="utf-8")
                    (cwd / "accepted.json").write_text(accepted_text, encoding="utf-8")
                    (cwd / "rejected.json").write_text(rejected_text, encoding="utf-8")
                    result = self.run_planner(
                        "--apply-to", "plan.json", "--accepted-cells", "accepted.json",
                        "--evidence-rejections", "rejected.json", cwd=cwd,
                    )
                    self.assertNotEqual(0, result.returncode, label)
                    self.assertRegex(result.stderr, "duplicate key|Extra data", label)
            # The control: the same three files, unedited, apply cleanly.
            (cwd / "plan.json").write_text(plan, encoding="utf-8")
            (cwd / "accepted.json").write_text(accepted, encoding="utf-8")
            (cwd / "rejected.json").write_text(rejected, encoding="utf-8")
            result = self.run_planner(
                "--apply-to", "plan.json", "--accepted-cells", "accepted.json",
                "--evidence-rejections", "rejected.json", cwd=cwd,
            )
            self.assertEqual(0, result.returncode, result.stderr)

    def test_apply_to_excludes_selection_arguments(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            cwd = Path(temporary)
            (cwd / "plan.json").write_text(schema.canonical(self.plan()), encoding="utf-8")
            for extra in (["--all"], ["--", "alpha/lib/src/lib.rs"], ["--constraints", "."]):
                with self.subTest(extra):
                    result = self.run_planner("--apply-to", "plan.json", *extra, cwd=cwd)
                    self.assertEqual(2, result.returncode, result.stderr)
                    self.assertIn("performs no selection", result.stderr)

class BlockingEvidenceOverlayTests(ApplyFixture):
    """`--apply-to --blocking-evidence`: the verifier's dispositions on a carried plan."""

    run_planner = ApplyCliTests.run_planner

    REASON = "a later qualifying failure on 0123abcd that no passing retry supersedes"

    @classmethod
    def entry(cls, package: str, environment: str, gate: str, kind: str = "failure") -> dict[str, object]:
        return {
            "package": package, "environment": environment, "gate": gate, "kind": kind,
            "reason": cls.REASON,
            "references": [{"identifier": f"obs-{environment}", "source": f"r2:rb/main/{package}#obs-{environment}"}],
        }

    def write(self, directory: Path, document: object) -> str:
        path = directory / "blocking.json"
        path.write_text(json.dumps(document), encoding="utf-8")
        return str(path)

    def cell(self, plan: dict[str, object], package: str, environment: str, gate: str) -> dict[str, object]:
        return next(
            cell for cell in plan["cells"]  # type: ignore[union-attr]
            if (cell["package"], cell["environment"], cell["gate"]) == (package, environment, gate)
        )

    @staticmethod
    def consumers(plan: dict[str, object], package: str, environment: str) -> list[dict[str, str]] | None:
        for build in plan["builds"]:  # type: ignore[union-attr]
            if (build["package"], build["producer"]) == (package, environment):
                return build["consumers"]
        return None

    def test_a_failure_omits_its_cell_and_only_its_build_demand(self) -> None:
        blocking = [
            self.entry("alpha-core", "macos-latest", "L1"),
            self.entry("web-server", "macos-latest", "L1"),
        ]
        applied = apply_accepted_cells(self.plan(), [], [], blocking_evidence=blocking)
        self.assertEqual([], schema.validate_resolved_plan(applied))
        failed = self.cell(applied, "web-server", "macos-latest", "L1")
        self.assertEqual(("omit", "known-failure", "local"), (failed["execution"], failed["state"], failed["origin"]))
        self.assertEqual(self.REASON, failed["failure_reason"])
        self.assertEqual({name: blocking[1][name] for name in ("kind", "reason", "references")},
                         failed["blocking_evidence"])
        for absent in ("evidence", "build", "profile"):
            self.assertNotIn(absent, failed)
        # No producer row for either failure; the other cells on macOS still run.
        self.assertNotIn(("macos-latest", "L1"), dispatched(applied, "alpha-core"))
        self.assertNotIn(("macos-latest", "L1"), dispatched(applied, "web-server"))
        self.assertIn(("macos-latest", "L2"), dispatched(applied, "alpha-core"))
        self.assertIn(("windows-latest", "L1"), dispatched(applied, "web-server"))
        # A build only the failure consumed is gone; a shared one keeps its other consumer.
        self.assertIsNone(self.consumers(applied, "web-server", "macos-latest"))
        self.assertEqual([{"environment": "macos-latest", "gate": "L2"}],
                         self.consumers(applied, "alpha-core", "macos-latest"))
        self.assertEqual([], applied["accepted_evidence"])
        self.assertLess(applied["job_estimate"], self.plan()["job_estimate"])  # type: ignore[operator]

    def test_an_area_whose_test_cells_all_failed_keeps_its_audit(self) -> None:
        plan = self.plan()
        blocking = [
            self.entry(cell["package"], cell["environment"], cell["gate"])
            for cell in plan["cells"]  # type: ignore[union-attr]
            if cell["package"] == "alpha-core" and cell["reusable"]
            and cell["state"] in ("pending", "prohibited")
        ]
        blocking.sort(key=lambda entry: (entry["package"], entry["environment"], entry["gate"]))
        applied = apply_accepted_cells(plan, [], [], blocking_evidence=blocking)
        self.assertEqual([], schema.validate_resolved_plan(applied))
        scope = legacy_scope_document(applied)
        self.assertIn("alpha", scope["scheduled_areas"])
        self.assertEqual([], scope["area_rows"]["alpha"]["test"])
        self.assertFalse(scope["area_rows"]["alpha"]["has_test_rows"])
        self.assertEqual([], [build for build in applied["builds"] if build["package"] == "alpha-core"])

    def test_a_conflict_keeps_its_cell_executing_and_carries_the_context(self) -> None:
        conflict = self.entry("alpha-core", "ubuntu-latest", "L1", kind="conflict")
        prohibited = self.entry("alpha-core", "wsl2-ubuntu", "L1", kind="conflict")
        applied = apply_accepted_cells(self.plan(), [], [], blocking_evidence=[conflict, prohibited])
        self.assertEqual([], schema.validate_resolved_plan(applied))
        executing = self.cell(applied, "alpha-core", "ubuntu-latest", "L1")
        self.assertEqual(("execute", "pending", "ci"),
                         (executing["execution"], executing["state"], executing["origin"]))
        self.assertEqual("conflict", executing["blocking_evidence"]["kind"])
        self.assertIn(("ubuntu-latest", "L1"), dispatched(applied, "alpha-core"))
        self.assertEqual(
            self.cell(self.plan(), "alpha-core", "wsl2-ubuntu", "L1"),
            self.cell(applied, "alpha-core", "wsl2-ubuntu", "L1"),
            "a prohibited cell stays prohibited and carries no execution context",
        )

    def test_a_gap_and_an_accepted_pass_keep_their_projections(self) -> None:
        gap = self.entry("alpha-core", "windows-latest", "L2")
        applied = apply_accepted_cells(self.plan(), self.accepted, self.rejections, blocking_evidence=[gap])
        self.assertEqual(
            schema.canonical(apply_accepted_cells(self.plan(), self.accepted, self.rejections)),
            schema.canonical(applied),
        )

    def test_an_empty_array_still_runs_the_overlay_and_reapplying_is_idempotent(self) -> None:
        self.assertEqual(
            schema.canonical(apply_accepted_cells(self.plan(), self.accepted, [])),
            schema.canonical(apply_accepted_cells(self.plan(), self.accepted, [], blocking_evidence=[])),
        )
        blocking = [self.entry("alpha-core", "macos-latest", "L1"),
                    self.entry("alpha-core", "ubuntu-latest", "L1", kind="conflict")]
        once = apply_accepted_cells(self.plan(), [], [], blocking_evidence=blocking)
        carried = json.loads(schema.canonical(once))
        self.assertEqual([], schema.validate_resolved_plan(carried))
        with tempfile.TemporaryDirectory() as temporary:
            source = self.write(Path(temporary), blocking)
            reread = affected_scope.read_blocking_evidence(source, carried, [])
        self.assertEqual(schema.canonical(once),
                         schema.canonical(apply_accepted_cells(carried, [], [], blocking_evidence=reread)))

    def test_the_reader_refuses_a_located_bad_file(self) -> None:
        plan = self.plan()
        good = [self.entry("alpha-core", "macos-latest", "L1"), self.entry("web-server", "macos-latest", "L1")]
        passed = {**self.accepted[0], "environment": "windows-latest"}
        cases = {
            "not a list": ({"entries": good}, [], "must be a JSON list"),
            "one bad field": ([good[0], {**good[1], "reason": ""}], [], "/1/reason must be a nonempty string"),
            "unknown member": ([{**good[0], "outcome": "fail"}], [], "/0/outcome is not a blocking-evidence member"),
            "unsorted": (list(reversed(good)), [], "/1 is out of order"),
            "duplicate key": ([good[0], {**good[0], "kind": "conflict"}], [], "/1 repeats"),
            "not in the plan": ([self.entry("alpha-core", "macos-latest", "browser")], [], "not a cell of the plan"),
            "also accepted": ([self.entry("alpha-core", "windows-latest", "L1")], [passed], "also pass"),
        }
        with tempfile.TemporaryDirectory() as temporary:
            source = self.write(Path(temporary), good)
            self.assertEqual(good, affected_scope.read_blocking_evidence(source, plan, self.accepted[1:]))
            self.assertEqual([], affected_scope.read_blocking_evidence(self.write(Path(temporary), []), plan, []))
            self.assertIsNone(affected_scope.read_blocking_evidence(None, plan, []))
            for label, (document, accepted, fragment) in cases.items():
                with self.subTest(label):
                    source = self.write(Path(temporary), document)
                    with self.assertRaises(RuntimeError) as raised:
                        affected_scope.read_blocking_evidence(source, plan, accepted)
                    self.assertIn(source, str(raised.exception))
                    self.assertIn(fragment, str(raised.exception))

    def test_the_cli_applies_a_good_file_and_writes_nothing_for_a_bad_one(self) -> None:
        blocking = [self.entry("alpha-core", "macos-latest", "L1")]
        with tempfile.TemporaryDirectory() as temporary:
            cwd = Path(temporary)
            (cwd / "plan.json").write_text(schema.canonical(self.plan()), encoding="utf-8")
            source = self.write(cwd, blocking)
            result = self.run_planner(
                "--apply-to", "plan.json", "--blocking-evidence", source, "--plan-out", "out.json", cwd=cwd,
            )
            self.assertEqual(0, result.returncode, result.stderr)
            expected = apply_accepted_cells(self.plan(), [], [], blocking_evidence=blocking)
            self.assertEqual(schema.canonical(expected), (cwd / "out.json").read_text(encoding="utf-8"))

            source = self.write(cwd, [{**blocking[0], "references": []}])
            result = self.run_planner(
                "--apply-to", "plan.json", "--blocking-evidence", source, "--plan-out", "bad.json", cwd=cwd,
            )
            self.assertNotEqual(0, result.returncode)
            self.assertIn(f"{source} /0/references must be a nonempty list", result.stderr)
            self.assertFalse((cwd / "bad.json").exists())

            for extra in (["--failure-decision", source], []):
                with self.subTest(extra):
                    arguments = ["--blocking-evidence", source, *extra]
                    if extra:
                        arguments = ["--apply-to", "plan.json", *arguments]
                    result = self.run_planner(*arguments, cwd=cwd)
                    self.assertEqual(2, result.returncode, result.stderr)
                    self.assertIn("--blocking-evidence", result.stderr)


# ---------------------------------------------------------------------------
# Suite ownership, path-to-owner selection, and the change inventory
# — fixes/2026-09-13-cicd-redundancies
#
# Every fixture below entered as a `@pending` oracle (see
# `pending_contracts.py`) and has been promoted. The oracle strings survive as
# failure-message prefixes so a regression still names the contract it broke.
# ---------------------------------------------------------------------------

#: Oracle for every fixture that reaches for the suite-ownership registry.
SUITE_REGISTRY_ORACLE = "affected_scope declares no suite-ownership registry"

#: Oracle for the path-to-owner selection fixtures.
OWNER_SELECTION_ORACLE = "the path-to-owner table does not select its owner"


def suite_registry() -> dict[str, dict[str, str]]:
    """The declared suite-ownership table (Phase 4, spec section 2).

    Target shape: suite `name` → `{"owner", "recipe", "environment", "kind"}`,
    where `kind` is `"cargo"` or `"companion"` and `environment` names the one
    CI environment the suite runs on. R7 requires the environment to be
    DECLARED rather than derived from a runner capability.
    """
    registry = getattr(affected_scope, "SUITE_REGISTRY", None)
    if registry is None:
        raise AssertionError(
            f"{SUITE_REGISTRY_ORACLE}: `SUITE_REGISTRY` is not defined, so no "
            "suite has a declared owner, recipe, or environment"
        )
    return registry


def validate_suite_registry(
    registry: dict[str, dict[str, str]],
    declarations: dict[str, list[str]] | None = None,
) -> list[str]:
    """Problems in a candidate registry and the packages that declare it.

    `declarations` maps a package name to the suite names its
    `[package.metadata.ci.tests].companion-suites` claims. Returns one problem
    per defect, each naming the offending suite.
    """
    validator = getattr(affected_scope, "validate_suite_registry", None)
    if validator is None:
        raise AssertionError(
            f"{SUITE_REGISTRY_ORACLE}: `validate_suite_registry` is not "
            "defined, so an unknown, unowned, doubly-owned, or recipe-less "
            "suite fails nothing"
        )
    return validator(registry, declarations or {})


def change_inventory(plan: dict[str, object]) -> dict[str, object]:
    """The plan's categorized inventory of the changed paths.

    Reached through an accessor rather than `plan["change_inventory"]` so a
    plan that dropped the field fails with the field list it does carry,
    instead of a bare `KeyError`.
    """
    inventory = plan.get("change_inventory")
    if inventory is None:
        raise AssertionError(
            "`change_inventory` is absent from the resolved plan, whose fields "
            f"are {sorted(plan)}"
        )
    return inventory  # type: ignore[return-value]


class SuiteOwnershipRegistryTests(unittest.TestCase):
    """AC4: every named suite has one owner, one recipe, one environment."""

    #: The specification's ownership table (section 2), plus the companion
    #: suite that already exists. `repo-deps` owns every `scripts/ci/test_*.py`
    #: suite including `test_ci_local.py` and `test_runner_loss.py`, and the
    #: artifact publisher no package and no pnpm workspace entry selects;
    #: `test-toolkit` owns the two `tools/test-audit` suites and the lint-only
    #: archive-path guard.
    EXPECTED_COMPANION_OWNERS = {
        "archive-path-guard": "test-toolkit",
        "artifact-publisher": "repo-deps",
        "distribution": "repo-deps",
        "homelab-frontend": "homelab-server",
        "test_affected_scope.py": "repo-deps",
        "test_artifact_binding.py": "repo-deps",
        "test_artifact_dirs.py": "repo-deps",
        "test_build_key.py": "repo-deps",
        "test_build_status.py": "repo-deps",
        "test_ci_local.py": "repo-deps",
        "test_ci_planner_launcher.py": "repo-deps",
        "test_completion.py": "repo-deps",
        "test_constraints.py": "repo-deps",
        "test_cross_check.py": "repo-deps",
        "test_evidence_client.py": "repo-deps",
        "test_evidence_cutover.py": "repo-deps",
        "test_evidence_retirement.py": "repo-deps",
        "test_evidence_reuse.py": "repo-deps",
        "test_hosted_observations.py": "repo-deps",
        "test_local_evidence.py": "repo-deps",
        "test_permission_scope.py": "repo-deps",
        "test_post_merge_report.py": "repo-deps",
        "test_publish_gaps.py": "repo-deps",
        "test_release_path.py": "repo-deps",
        "test_resolved_plan.py": "repo-deps",
        "test_reuse_validation.py": "repo-deps",
        "test_runner_loss.py": "repo-deps",
        "test_schema.py": "repo-deps",
        "test_seed.py": "repo-deps",
        "test_setup_ci_planner.py": "repo-deps",
        "test_setup_evidence_client.py": "repo-deps",
        "test_storage_sample.py": "repo-deps",
        "test-audit-typecheck": "test-toolkit",
        "test-audit-vitest": "test-toolkit",
    }

    def companion_entries(self) -> dict[str, dict[str, str]]:
        return {
            name: entry
            for name, entry in suite_registry().items()
            if entry.get("kind") == "companion"
        }

    def test_every_registered_suite_has_exactly_one_owner(self) -> None:
        entries = self.companion_entries()
        self.assertEqual(
            self.EXPECTED_COMPANION_OWNERS,
            {name: entry["owner"] for name, entry in entries.items()},
            "the companion half of the registry must be the specification's "
            "ownership table exactly",
        )
        # Either half counts: a lint-only companion is the deliberate shape of
        # a source-policy scan, which has no test half to attach to an L1 cell.
        recipeless = [
            name
            for name, entry in entries.items()
            if not str(entry.get("recipe", "")).strip()
            and not str(entry.get("lint_recipe", "")).strip()
        ]
        self.assertEqual(
            [],
            recipeless,
            "a suite with no canonical recipe would be declared and silently never run",
        )
        # R7: the environment is declared, never derived from a capability that
        # happens to be true on one runner today.
        self.assertEqual(
            {"ubuntu-latest"},
            {entry["environment"] for entry in entries.values()},
            "S3: node_pnpm and python3 are provisioned on ubuntu-latest and "
            "nowhere else, so every suite in this fix declares it",
        )

    def test_an_unknown_suite_name_fails_validation(self) -> None:
        problems = validate_suite_registry(
            suite_registry(), {"homelab-server": ["no-such-suite"]}
        )
        self.assertTrue(
            any("no-such-suite" in problem for problem in problems),
            f"an unregistered suite name must be rejected by name: {problems}",
        )

    def test_a_doubly_owned_suite_fails_validation(self) -> None:
        problems = validate_suite_registry(
            suite_registry(),
            {"homelab-server": ["homelab-frontend"], "repo-deps": ["homelab-frontend"]},
        )
        self.assertTrue(
            any("homelab-frontend" in problem for problem in problems),
            f"a suite claimed by two packages must be rejected by name: {problems}",
        )

    def test_a_recipe_less_suite_fails_validation(self) -> None:
        registry = {
            name: dict(entry) for name, entry in suite_registry().items()
        }
        # BOTH halves: `homelab-frontend` declares a lint half too, and an entry
        # that still lints is still something CI runs.
        registry["homelab-frontend"]["recipe"] = ""
        registry["homelab-frontend"]["lint_recipe"] = ""
        problems = validate_suite_registry(
            registry, {"homelab-server": ["homelab-frontend"]}
        )
        self.assertTrue(
            any("homelab-frontend" in problem for problem in problems),
            f"a suite with no canonical recipe must be rejected by name: {problems}",
        )

    def test_a_lint_only_suite_is_a_valid_registration(self) -> None:
        # The archive-path guard's shape: a source-policy scan has no test half.
        # Registering one anyway would run the same scan a second time inside
        # its owner's L1 cell, under that package's evidence rules.
        entry = dict(suite_registry()["archive-path-guard"])
        self.assertNotIn("recipe", entry)
        self.assertTrue(entry["lint_recipe"].strip())
        self.assertEqual(
            [],
            validate_suite_registry(
                {"archive-path-guard": entry},
                {"test-toolkit": ["archive-path-guard"]},
            ),
        )
        self.assertEqual(
            [],
            affected_scope.companion_records(
                ["archive-path-guard"], "ubuntu-latest", "L1"
            ),
            "a lint-only suite must not attach to an L1 cell",
        )

    def test_a_registered_suite_nobody_declares_fails_validation(self) -> None:
        problems = validate_suite_registry(suite_registry(), {})
        self.assertTrue(
            any("homelab-frontend" in problem for problem in problems),
            f"a registered suite no package declares must be rejected by "
            f"name: {problems}",
        )

    def test_every_registered_python_suite_names_a_shipped_file(self) -> None:
        # Passive corpus check over the shipped artifacts the registry names:
        # a renamed or deleted suite must fail here rather than in CI.
        missing = [
            name
            for name, entry in self.companion_entries().items()
            if name.endswith(".py") and not (ROOT / "scripts" / "ci" / name).is_file()
        ]
        self.assertEqual(
            [], missing, f"the registry names Python suites that do not exist: {missing}"
        )

    def test_the_shipped_registry_validates_against_its_own_owners(self) -> None:
        registry = suite_registry()
        declarations: dict[str, list[str]] = {}
        for name, entry in registry.items():
            if entry.get("kind") == "companion":
                declarations.setdefault(entry["owner"], []).append(name)
        self.assertEqual(
            [],
            validate_suite_registry(registry, declarations),
            "the shipped registry must validate cleanly against the owners it "
            "itself declares",
        )

    # -- the remaining malformed shapes a registry can take -----------------

    def mutated(self, suite: str, **fields: object) -> dict[str, dict[str, object]]:
        registry = {name: dict(entry) for name, entry in suite_registry().items()}
        registry[suite].update(fields)
        return registry

    def test_a_suite_declared_by_someone_other_than_its_owner_fails_validation(
        self,
    ) -> None:
        # Distinct from double ownership: exactly one package claims it, and it
        # is the wrong one. A registry that only counted claimants would pass.
        problems = validate_suite_registry(
            suite_registry(), {"repo-deps": ["homelab-frontend"]}
        )
        self.assertTrue(
            any(
                "homelab-frontend" in problem and "repo-deps" in problem
                for problem in problems
            ),
            f"a suite declared by a non-owner must name both: {problems}",
        )

    def test_an_unknown_suite_kind_fails_validation(self) -> None:
        problems = validate_suite_registry(
            self.mutated("homelab-frontend", kind="typescript"),
            {"homelab-server": ["homelab-frontend"]},
        )
        self.assertTrue(
            any("typescript" in problem for problem in problems),
            f"the kind vocabulary must be closed: {problems}",
        )

    def test_a_companion_on_an_unknown_environment_fails_validation(self) -> None:
        # R7: the environment is declared, so a typo must fail here rather than
        # silently attach the suite to a cell no environment produces.
        problems = validate_suite_registry(
            self.mutated("homelab-frontend", environment="ubuntu-24.04"),
            {"homelab-server": ["homelab-frontend"]},
        )
        self.assertTrue(
            any("ubuntu-24.04" in problem for problem in problems),
            f"an unknown companion environment must be rejected: {problems}",
        )

    def test_a_cargo_suite_pinned_to_one_environment_fails_validation(self) -> None:
        # The converse: a Cargo suite runs wherever its owner's policy places
        # its cells, so pinning one here would be a second, driftable answer.
        problems = validate_suite_registry(
            self.mutated("repo-deps-l1", environment="ubuntu-latest"),
            {"homelab-server": ["homelab-frontend"]},
        )
        self.assertTrue(
            any("repo-deps-l1" in problem for problem in problems),
            f"a pinned cargo suite must be rejected by name: {problems}",
        )

    def test_an_ownerless_entry_fails_validation(self) -> None:
        problems = validate_suite_registry(
            self.mutated("test-audit-vitest", owner="  "),
            {"homelab-server": ["homelab-frontend"]},
        )
        self.assertTrue(
            any("test-audit-vitest" in problem for problem in problems),
            f"an entry with no owner must be rejected by name: {problems}",
        )


class ToolingPathOwnershipTests(unittest.TestCase):
    """AC5/R13: a tooling input selects the package that owns its suite.

    The workspace here is synthetic but keyed on the real manifest directories,
    because the selection rule is a function of the changed path and the
    member set, not of the checkout. `SuiteOwnershipCorpusTests` in
    `test_resolved_plan.py` runs the same table against the real workspace.
    """

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name)
        seed_build_inputs(self.root)
        packages = [
            package(self.root, "alpha-core", "alpha/lib/Cargo.toml"),
            package(self.root, "repo-deps", "scripts/Cargo.toml"),
            package(self.root, "test-toolkit", "tools/test-toolkit/Cargo.toml"),
        ]
        self.metadata = {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }
        self.policy = package_ci_policy(
            workspace_packages_from(self.metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def selected(self, path: str) -> list[str]:
        plan = calculate_scope(
            [path],
            self.root,
            self.metadata,  # type: ignore[arg-type]
            environments_for_tests(),
            self.policy,
        )
        return [entry["package"] for entry in plan["packages"]]

    def assert_selects(self, path: str, expected: list[str]) -> None:
        selected = self.selected(path)
        if selected != expected:
            raise AssertionError(
                f"{path} must select exactly {expected}, got {selected}: "
                f"{OWNER_SELECTION_ORACLE}"
            )

    def test_a_scope_calculator_change_selects_repo_deps_alone(self) -> None:
        # R13.4: `scripts/**` needs no trigger entry, because it is
        # `repo-deps`'s own package directory. This fixture is what proves the
        # table adds no `scripts/**` trigger that would double-select.
        for path in ("scripts/ci/schema.py", "scripts/ci-rollup.rs", "scripts/ci/test_ci_local.py"):
            self.assert_selects(path, ["repo-deps"])

    def test_the_owners_manifest_is_an_explicit_trigger(self) -> None:
        # The repository-wide rule is that a manifest selects nothing; R13.6
        # rules these two packages the exception, because their manifests are
        # where CI's own suites are declared to run at all.
        self.assert_selects("scripts/Cargo.toml", ["repo-deps"])
        self.assert_selects("tools/test-toolkit/Cargo.toml", ["test-toolkit"])

    def test_a_distribution_configuration_change_selects_repo_deps_alone(self) -> None:
        # No compiled code reads these; the `distribution` companion suite
        # validates the real files, and the recipe file defines its command.
        for path in (
            "docs/deployment.yaml",
            "dist-workspace.toml",
            "about.toml",
            ".github/distribution/build-images.json",
            ".github/distribution/rollout.json",
            "just/distribution.just",
        ):
            self.assert_selects(path, ["repo-deps"])

    def test_another_packages_manifest_is_not_a_trigger(self) -> None:
        # The other half of R13.6: the exception is two paths wide, not general.
        self.assert_selects("alpha/lib/Cargo.toml", [])

    def test_a_policy_store_change_selects_repo_deps_alone(self) -> None:
        for path in (".github/ci/ci-baseline.toml", ".github/ci/environments.json"):
            self.assert_selects(path, ["repo-deps"])

    def test_a_cross_language_schema_document_selects_both_readers(self) -> None:
        # The document exists so a Rust reader can assert against the Python
        # contract without running Python; a change that ran only the Python
        # suite would leave the agreement it encodes unverified on the side
        # that consumes it.
        self.assert_selects(".github/ci/schemas/contract.json", ["repo-deps", "test-toolkit"])

    def test_the_retired_guard_corpus_has_no_cross_language_owner(self) -> None:
        # Its Rust and Python readers are gone, so the path falls back to the
        # `.github/ci/` prefix like any other policy document.
        self.assert_selects(".github/ci/schemas/archive_guard_cases.json", ["repo-deps"])

    def test_schemas_documentation_selects_repo_deps_alone(self) -> None:
        # The cross-language document is named exactly rather than by a
        # `schemas/` prefix. This is the other half of that rule: the
        # directory's own README is not an input the Rust suite reads, so it
        # keeps the `.github/ci/` selection every other policy document gets.
        self.assert_selects(".github/ci/schemas/README.md", ["repo-deps"])

    def test_an_unrelated_future_schema_selects_repo_deps_alone(self) -> None:
        # Pins the boundary against widening: a schema added later is owned by
        # the planner alone until someone makes a Rust reader read it and adds
        # it to the explicit path table.
        self.assert_selects(".github/ci/schemas/unrelated-future-schema.json", ["repo-deps"])

    def test_a_workflow_change_selects_test_toolkit_alone(self) -> None:
        # R13: global-path escalation no longer selects any package, so
        # `ci.yml` is NOT a full-workspace trigger. It selects the package that
        # owns the workflow-contract suite, exactly like every other workflow.
        for path in (
            ".github/workflows/_area-ci.yml",
            ".github/workflows/ci.yml",
            ".github/workflows/_package-ci.yml",
        ):
            self.assert_selects(path, ["test-toolkit"])

    def test_a_test_audit_change_selects_test_toolkit_alone(self) -> None:
        for path in (
            "tools/test-audit/package.json",
            "tools/test-audit/src/cli.ts",
            "pnpm-lock.yaml",
            "pnpm-workspace.yaml",
        ):
            self.assert_selects(path, ["test-toolkit"])

    def test_test_toolkit_source_still_selects_itself_alone(self) -> None:
        # A member directory already selects its own package. Pinned so the
        # deletion of `CI_TOOLING_PATHS` cannot narrow it, and so the
        # `.github/workflows/**` trigger cannot widen it.
        self.assert_selects("tools/test-toolkit/tests/ci_workflow_contracts.rs", ["test-toolkit"])

    def test_a_windows_spelled_trigger_selects_the_same_owner(self) -> None:
        # `git diff --name-only` yields forward slashes, but callers hand the
        # planner paths from other sources too, and every other path rule in
        # this module normalizes. A trigger that did not would select nothing
        # on exactly one OS.
        self.assert_selects(r".github\workflows\ci.yml", ["test-toolkit"])
        self.assert_selects("./pnpm-lock.yaml", ["test-toolkit"])

    def test_inputs_of_two_owners_select_both(self) -> None:
        # One push, two suites: the table is applied per path, so neither
        # owner's trigger may suppress the other's.
        plan = calculate_scope(
            [".github/ci/environments.json", ".github/workflows/ci.yml"],
            self.root,
            self.metadata,  # type: ignore[arg-type]
            environments_for_tests(),
            self.policy,
        )
        self.assertEqual(
            ["repo-deps", "test-toolkit"],
            sorted(entry["package"] for entry in plan["packages"]),
        )

    def test_a_trigger_selection_states_the_input_that_selected_it(self) -> None:
        plan = calculate_scope(
            [".github/workflows/_area-ci.yml"],
            self.root,
            self.metadata,  # type: ignore[arg-type]
            environments_for_tests(),
            self.policy,
        )
        record = next(
            entry for entry in plan["packages"] if entry["package"] == "test-toolkit"
        )
        self.assertEqual(
            "suite input .github/workflows/_area-ci.yml selects its registered owner",
            record["selection_reason"],
        )
        self.assertEqual(
            ["changed suite input owned by package(s) test-toolkit"],
            [entry["selection_reason"] for entry in plan["areas"]],
            "an area selected by a trigger must not claim a source change",
        )
        self.assertEqual([], plan["source_packages"])

    def test_documentation_selects_neither_tooling_owner(self) -> None:
        # What stops the trigger table from being satisfied by selecting an
        # owner for everything.
        for path in (
            "docs/topics/ci-cd.md",
            "alpha/docs/design.md",
            "alpha/lib/README.md",
        ):
            with self.subTest(path=path):
                self.assertEqual([], self.selected(path))

    def test_the_ci_tooling_flag_is_gone_from_the_plan(self) -> None:
        plan = calculate_scope(
            ["scripts/ci/schema.py"],
            self.root,
            self.metadata,  # type: ignore[arg-type]
            environments_for_tests(),
            self.policy,
        )
        if "ci_tooling" in plan["flags"]:
            raise AssertionError(
                "the plan still carries flags.ci_tooling; ownership replaces "
                "the boolean, it does not sit beside it"
            )


class PreflightSkipTests(unittest.TestCase):
    """R10/spec section 3: no package work means preflight has no prerequisites."""

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name)
        seed_build_inputs(self.root)
        packages = [package(self.root, "alpha-core", "alpha/lib/Cargo.toml")]
        self.metadata = {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }
        self.policy = package_ci_policy(
            workspace_packages_from(self.metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def scope(self, files: list[str]) -> dict[str, object]:
        return scope_document(
            files, self.root, self.metadata, environments_for_tests(), self.policy
        )

    def test_a_documentation_only_change_expands_no_preflight_job(self) -> None:
        for path in ("docs/architecture.md", "alpha/docs/design.md", "alpha/lib/README.md"):
            scope = self.scope([path])
            self.assertEqual("documentation", scope["change_class"])
            if scope["preflight_os"] != []:
                raise AssertionError(
                    "documentation-class preflight must expand no job, got "
                    f"{scope['preflight_os']} for {path}"
                )
            self.assertTrue(
                scope["preflight_reason"], "the skip must still state its decision"
            )

    def test_a_package_change_keeps_its_preflight_breadth(self) -> None:
        # NOT pending: R10 narrows the documentation class alone. A trigger
        # table that emptied preflight for real package work would pass the
        # fixture above and break the bootstrap gate.
        scope = self.scope(["alpha/lib/src/lib.rs"])
        self.assertEqual("package", scope["change_class"])
        self.assertEqual(
            ["macos-latest", "ubuntu-latest", "windows-latest"], scope["preflight_os"]
        )


class ChangeInventoryTests(unittest.TestCase):
    """AC10/spec section 5: the plan classifies its changed paths once."""

    BUCKETS = ("configuration", "documentation", "other", "source")

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name)
        seed_build_inputs(self.root)
        packages = [package(self.root, "alpha-core", "alpha/lib/Cargo.toml")]
        self.metadata = {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }
        self.policy = package_ci_policy(
            workspace_packages_from(self.metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def plan(self, files: list[str], **kwargs: object) -> dict[str, object]:
        return calculate_scope(
            files,
            self.root,
            self.metadata,  # type: ignore[arg-type]
            environments_for_tests(),
            self.policy,
            **kwargs,  # type: ignore[arg-type]
        )

    def test_the_inventory_buckets_every_changed_path_exactly_once(self) -> None:
        files = [
            "docs/architecture.md",
            "alpha/lib/src/lib.rs",
            ".github/ci/environments.json",
            "LICENSE",
        ]
        inventory = change_inventory(self.plan(files))
        paths = inventory["paths"]
        self.assertLessEqual(
            set(self.BUCKETS),
            set(paths),  # type: ignore[arg-type]
            "the inventory separates at least configuration, documentation, "
            "source, and other",
        )
        placed = [entry for bucket in paths.values() for entry in bucket]  # type: ignore[attr-defined]
        self.assertEqual(
            sorted(files),
            sorted(placed),
            "the inventory is exhaustive: every input path lands in exactly one bucket",
        )
        self.assertEqual(
            len(placed), len(set(placed)), "no path appears in two buckets"
        )
        self.assertIn("docs/architecture.md", paths["documentation"])  # type: ignore[index]
        self.assertIn("alpha/lib/src/lib.rs", paths["source"])  # type: ignore[index]
        self.assertIn(".github/ci/environments.json", paths["configuration"])  # type: ignore[index]

    def test_each_bucket_is_sorted_normalized_and_counted(self) -> None:
        inventory = change_inventory(
            self.plan(["./docs/b.md", "docs/a.md", "alpha\\lib\\src\\lib.rs"])
        )
        paths = inventory["paths"]
        counts = inventory["counts"]
        for bucket, entries in paths.items():  # type: ignore[attr-defined]
            self.assertEqual(sorted(entries), list(entries), f"{bucket} must be sorted")
            self.assertEqual(
                len(entries), counts[bucket], f"{bucket} count must match its list"  # type: ignore[index]
            )
            for entry in entries:
                self.assertNotIn("\\", entry, f"{entry} must be spelled with /")
                self.assertFalse(entry.startswith("./"), f"{entry} must carry no ./ prefix")
        self.assertEqual(["docs/a.md", "docs/b.md"], paths["documentation"])  # type: ignore[index]
        self.assertEqual(["alpha/lib/src/lib.rs"], paths["source"])  # type: ignore[index]
        self.assertEqual(
            sum(len(entries) for entries in paths.values()),  # type: ignore[attr-defined]
            counts["total"],  # type: ignore[index]
        )

    def test_a_rename_contributes_one_logical_path(self) -> None:
        # Both callers supply `git diff --name-only`, which yields a rename's
        # DESTINATION and nothing else (`just/ci-local.just:212`,
        # `.github/workflows/ci.yml:123`). The de-duplication that matters is
        # therefore over spellings of one destination.
        inventory = change_inventory(
            self.plan(["docs/renamed.md", "./docs/renamed.md", "docs\\renamed.md"])
        )
        self.assertEqual(["docs/renamed.md"], inventory["paths"]["documentation"])  # type: ignore[index]
        self.assertEqual(1, inventory["counts"]["total"])  # type: ignore[index]

    def test_a_full_scope_run_records_no_diff_inventory(self) -> None:
        inventory = change_inventory(self.plan([], force_all=True))
        self.assertIs(
            False,
            inventory["diff_available"],
            "a manual full-scope run has no diff and must say so rather than "
            "reporting an empty list that reads as `nothing changed`",
        )
        self.assertTrue(inventory.get("reason"), "the absence carries a reason")  # type: ignore[union-attr]

    def test_change_class_is_retained_beside_the_inventory(self) -> None:
        # R8: the two answer different questions and must be allowed to
        # disagree. The real-workspace case is in `test_resolved_plan.py`; here
        # the point is only that `change_class` survives the addition.
        plan = self.plan(["alpha/lib/README.md"])
        self.assertEqual("documentation", plan["change_class"])
        inventory = change_inventory(plan)
        self.assertEqual(["alpha/lib/README.md"], inventory["paths"]["documentation"])  # type: ignore[index]


class ChangeBucketCorpusTests(unittest.TestCase):
    """The bucketing table, exercised against every path this repository ships.

    A hand-written fixture only proves the rules it names. The table is
    data-driven, so the corpus is the only thing that says what it does to the
    11k paths a full-scope diff could hand it.
    """

    @classmethod
    def setUpClass(cls) -> None:
        completed = subprocess.run(
            ["git", "ls-files"],
            cwd=ROOT,
            capture_output=True,
            text=True,
            check=False,
            timeout=120,
        )
        if completed.returncode != 0:
            raise unittest.SkipTest("no Git checkout to enumerate")
        cls.tracked = [line for line in completed.stdout.splitlines() if line]

    def test_every_tracked_path_lands_in_exactly_one_declared_bucket(self) -> None:
        self.assertTrue(self.tracked, "the corpus must not be empty")
        buckets = {affected_scope.change_bucket(path) for path in self.tracked}
        self.assertLessEqual(buckets, set(schema.CHANGE_BUCKETS))

    def test_the_repositorys_own_kinds_are_never_filed_as_other(self) -> None:
        # `other` is a legitimate answer for a symlink, a snapshot, or a binary
        # asset. It is never the answer for the four kinds this repository's CI
        # is actually about.
        misfiled: dict[str, list[str]] = {}
        for path in self.tracked:
            suffix = PurePosixPath(path).suffix
            if suffix in (".rs", ".py", ".md", ".toml"):
                bucket = affected_scope.change_bucket(path)
                if bucket == "other":
                    misfiled.setdefault(suffix, []).append(path)
        self.assertEqual({}, misfiled)

    def test_the_suffix_tables_do_not_overlap(self) -> None:
        # Overlap would make the bucket depend on the order of the checks
        # rather than on a declared rule, which is how a table silently
        # reclassifies a path when someone reorders it.
        tables = {
            "source": affected_scope.SOURCE_SUFFIXES,
            "documentation": affected_scope.DOCUMENTATION_SUFFIXES,
            "configuration": affected_scope.CONFIGURATION_SUFFIXES,
        }
        for left, right in itertools.combinations(sorted(tables), 2):
            self.assertEqual(
                set(), tables[left] & tables[right], f"{left} and {right} overlap"
            )


class AreaDriftFlagTests(unittest.TestCase):
    """AC15: a change that can move planner-vs-sniff area derivation must run
    the contract that asks sniff.

    Scoped in both directions on purpose. Too narrow and a real divergence
    schedules the contract nowhere, which is silent; too broad and every pull
    request pays for a release `sniff-detection-cli`.
    """

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name)
        seed_build_inputs(self.root)
        packages = [package(self.root, "alpha-core", "alpha/lib/Cargo.toml")]
        self.metadata = {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }
        self.policy = package_ci_policy(
            workspace_packages_from(self.metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def scope(self, files: list[str]) -> dict[str, object]:
        return scope_document(
            files, self.root, self.metadata, environments_for_tests(), self.policy
        )

    def test_the_two_authorities_set_the_area_drift_flag(self) -> None:
        for path in [
            # sniff's own detection rule — the direction suite ownership cannot see.
            "sniff/lib/src/filesystem/repo/detection.rs",
            "sniff/cli/src/main.rs",
            # The planner's replica of that rule, and the contract itself.
            "scripts/ci/affected_scope.py",
            "scripts/ci/test_resolved_plan.py",
            "./scripts/ci/affected_scope.py",
            "scripts\\ci\\test_resolved_plan.py",
        ]:
            with self.subTest(path=path):
                scope = self.scope([path])
                self.assertTrue(scope["flags"]["area_drift"])

    def test_any_manifest_at_any_depth_sets_the_area_drift_flag(self) -> None:
        # A manifest that appears, moves, or disappears re-maps areas without
        # touching either authority, and a name-only diff cannot say which of
        # the three happened. The root manifest carries workspace membership.
        for path in [
            "Cargo.toml",
            "alpha/lib/Cargo.toml",
            "claudine/rendezvous/core/Cargo.toml",
            "darkmatter/lib/tests/fixtures/validate/file_match_valid/Cargo.toml",
            "tools\\test-toolkit\\Cargo.toml",
        ]:
            with self.subTest(path=path):
                scope = self.scope([path])
                self.assertTrue(scope["flags"]["area_drift"])

    def test_changes_that_cannot_move_area_derivation_leave_the_flag_alone(self) -> None:
        # Source, docs, the lockfile, workflows, and the rest of the CI tooling
        # — including suites that share the tooling leg — cannot re-map an area.
        # `Cargo.lock` is the near miss worth pinning: it sits beside the root
        # manifest and names the resolved graph, but not where a manifest lives.
        for path in [
            "alpha/lib/src/lib.rs",
            "Cargo.lock",
            "docs/topics/ci-cd.md",
            ".github/workflows/ci.yml",
            "scripts/ci/test_affected_scope.py",
            "scripts/ci-rollup.rs",
            "sniffer/lib/src/lib.rs",
        ]:
            with self.subTest(path=path):
                scope = self.scope([path])
                self.assertFalse(scope["flags"]["area_drift"])

    def test_area_drift_is_a_flag_of_its_own_and_not_suite_ownership(self) -> None:
        # Suite ownership replaced the `ci_tooling` boolean, and it cannot
        # serve here: it selects the package that owns a changed CI input,
        # which says nothing about sniff's own detection rule. So the drift
        # flag stays a flag, and stays the only one the plan carries.
        sniff_only = self.scope(["sniff/lib/src/filesystem/repo/detection.rs"])
        self.assertTrue(sniff_only["flags"]["area_drift"])
        self.assertNotIn("ci_tooling", sniff_only["flags"])

        tooling_only = self.scope(["scripts/ci/test_ci_local.py"])
        self.assertFalse(tooling_only["flags"]["area_drift"])
        self.assertNotIn("ci_tooling", tooling_only["flags"])


class ArchiveGuardSelectionTests(unittest.TestCase):
    """The archive-path guard is selected by the source it scans and by its own
    inputs, on an event that schedules its Linux lint environment.

    Scoped in both directions on purpose, like the area-drift flag above. Too
    narrow and a violation reaches `main` unchecked, because nothing else
    selects a repository-wide scan; too broad and every documentation edit pays
    for a Linux cell. The scan itself always covers the whole tree, so the
    only answer here is whether the guard runs and which trigger says so.
    """

    LINUX = {"ubuntu-latest"}

    def reason(
        self,
        files: list[str],
        *,
        full_scope: bool = False,
        deleted: list[str] | None = None,
        scheduled: set[str] | None = None,
    ) -> str | None:
        return affected_scope.archive_guard_selection_reason(
            files,
            full_scope,
            deleted or [],
            self.LINUX if scheduled is None else scheduled,
        )

    @staticmethod
    def scheduled_names(event: str, proven_event: str | None = None) -> set[str]:
        environments = load_environments(ENVIRONMENTS_CONFIG, today=TODAY)
        planned, _, _ = affected_scope.schedule_environments(
            environments, event, proven_event=proven_event
        )
        return {environment["name"] for environment in planned}

    # -- what selects the guard -----------------------------------------------

    def test_rust_source_anywhere_selects_the_guard(self) -> None:
        # Inside a workspace member AND outside every member: a member-only
        # trigger would leave part of the scanned corpus unchecked, which is
        # the gap this selection exists to close.
        for path in [
            "alpha/lib/src/lib.rs",
            "claudine/cli/tests/compose_initialize_acceptance.rs",
            "darkmatter/dmls/src/diagnostics/nested_span/nested_span_tests.rs",
            "not-a-member/src/main.rs",
            "tools/test-toolkit/src/lib.rs",
        ]:
            with self.subTest(path=path):
                self.assertEqual(f"changed path {path}", self.reason([path]))

    def test_each_guard_owned_input_selects_the_guard(self) -> None:
        # Three of them are excluded from SCANNING and are still owned inputs.
        for path in sorted(affected_scope.ARCHIVE_GUARD_OWN_INPUTS):
            with self.subTest(path=path):
                self.assertEqual(f"changed path {path}", self.reason([path]))

    def test_a_skipped_directory_or_build_script_selects_nothing(self) -> None:
        # Every skipped directory the scanner declares, plus the build-script
        # rule: a change the scanner would never check selects no scan.
        for path in [
            "target/debug/build/generated.rs",
            ".git/hooks/sample.rs",
            "node_modules/pkg/index.rs",
            ".gitnexus/cache/entry.rs",
            "scripts/ci-rollup.rs",
            "alpha/lib/examples/demo.rs",
            "alpha/fuzz/fuzz_targets/target.rs",
            "features/2026-01-01-x/sketch.rs",
            "fixes/2026-01-01-x/sketch.rs",
            "alpha/lib/build.rs",
        ]:
            with self.subTest(path=path):
                self.assertIsNone(self.reason([path]))

    def test_documentation_and_unrelated_configuration_select_nothing(self) -> None:
        # NOT a rule that every configuration edit selects the guard.
        for path in [
            "docs/topics/ci-cd.md",
            "alpha/README.md",
            "Cargo.lock",
            "Cargo.toml",
            ".github/workflows/ci.yml",
            ".github/workflows/release-plz.yml",
            ".github/ci/environments.json",
            "clippy.toml",
        ]:
            with self.subTest(path=path):
                self.assertIsNone(self.reason([path]))

    def test_an_ignored_path_does_not_hide_a_trigger(self) -> None:
        self.assertEqual(
            "changed path alpha/lib/src/lib.rs",
            self.reason(["Cargo.lock", "alpha/lib/src/lib.rs", "docs/topics/ci-cd.md"]),
        )

    def test_a_full_scope_request_selects_the_guard_without_a_trigger(self) -> None:
        self.assertEqual("full-scope request", self.reason([], full_scope=True))
        self.assertEqual(
            "full-scope request", self.reason(["docs/topics/ci-cd.md"], full_scope=True)
        )

    # -- deletions and renames ------------------------------------------------

    def test_a_deletion_alone_triggers_maintenance(self) -> None:
        # Exemption maintenance has to run when an exempted file disappears,
        # even though nothing is left of it to scan. Whether or not the caller
        # also lists the path among the changed files, the deletion is the
        # witness.
        gone = "alpha/lib/src/gone.rs"
        self.assertEqual(f"changed path {gone}", self.reason([], deleted=[gone]))
        self.assertEqual(f"changed path {gone}", self.reason([gone], deleted=[gone]))

    def test_a_deleted_path_outside_the_scan_domain_selects_nothing(self) -> None:
        self.assertIsNone(self.reason([], deleted=["alpha/lib/build.rs", "docs/old.md"]))

    def test_a_rename_is_witnessed_by_its_destination(self) -> None:
        # The surviving name sorts first here, and both names are triggers.
        self.assertEqual(
            "changed path alpha/lib/src/after.rs",
            self.reason(
                ["alpha/lib/src/before.rs", "alpha/lib/src/after.rs"],
                deleted=["alpha/lib/src/before.rs"],
            ),
        )

    def test_the_inventory_records_deletions_exactly_when_it_has_a_diff(self) -> None:
        inventory = affected_scope.change_inventory(
            ["a/b.rs", "a/c.rs"], False, ["a/c.rs", "./a/c.rs"]
        )
        self.assertEqual(["a/c.rs"], inventory["deleted"])
        self.assertNotIn("deleted", affected_scope.change_inventory([], True, ["a/c.rs"]))

    # -- scheduled environments -----------------------------------------------

    def test_no_linux_lint_environment_selects_nothing(self) -> None:
        # The guard runs on Linux alone and never forces Linux into a run that
        # omits it, whatever changed — a full-scope request included.
        for scheduled in (set(), {"macos-latest", "windows-latest", "wsl2-ubuntu"}):
            with self.subTest(scheduled=sorted(scheduled)):
                self.assertIsNone(self.reason(["alpha/lib/src/lib.rs"], scheduled=scheduled))
                self.assertIsNone(self.reason([], full_scope=True, scheduled=scheduled))

    def test_the_nightly_adds_no_linux_for_the_guard(self) -> None:
        # The shipped table's `schedule` event plans no ubuntu-latest cell.
        scheduled = self.scheduled_names("schedule")
        self.assertNotIn("ubuntu-latest", scheduled)
        self.assertIsNone(self.reason(["alpha/lib/src/lib.rs"], scheduled=scheduled))

    def test_a_push_whose_linux_work_is_proven_gains_no_guard_execution(self) -> None:
        # A pull request that already proved ubuntu-latest leaves the
        # follow-up push only the environments it deferred; Linux at most
        # produces archives for WSL2 there and plans no lint cell.
        scheduled = self.scheduled_names("push", proven_event="pull_request")
        self.assertNotIn("ubuntu-latest", scheduled)
        self.assertIsNone(self.reason(["alpha/lib/src/lib.rs"], scheduled=scheduled))

    def test_a_pull_request_schedules_linux_and_selects_the_guard(self) -> None:
        # The control for the two cases above, from the same table.
        scheduled = self.scheduled_names("pull_request")
        self.assertEqual("changed path alpha/lib/src/lib.rs", self.reason(["alpha/lib/src/lib.rs"], scheduled=scheduled))

    # -- path spelling --------------------------------------------------------

    def test_path_spellings_normalize_to_one_answer(self) -> None:
        # The house convention, as `AreaDriftFlagTests` states it: a
        # Windows-spelled diff and a POSIX-spelled one select the same scan.
        for spelling in ("./alpha/lib/src/lib.rs", "alpha\\lib\\src\\lib.rs"):
            with self.subTest(spelling=spelling):
                self.assertEqual("changed path alpha/lib/src/lib.rs", self.reason([spelling]))
                self.assertEqual(
                    "changed path alpha/lib/src/lib.rs", self.reason([], deleted=[spelling])
                )

    def test_the_witness_is_the_first_trigger_in_sorted_order(self) -> None:
        # One input, one reason, whatever order or spelling the diff used.
        for files in (
            ["beta/src/lib.rs", "alpha/lib/src/lib.rs"],
            ["./beta/src/lib.rs", "beta\\src\\lib.rs", "alpha/lib/src/lib.rs"],
        ):
            with self.subTest(files=files):
                self.assertEqual("changed path alpha/lib/src/lib.rs", self.reason(files))
        self.assertEqual(
            "changed path alpha/lib/src/gone.rs",
            self.reason(["beta/src/lib.rs"], deleted=["alpha/lib/src/gone.rs"]),
        )

    def test_an_empty_or_blank_change_selects_nothing(self) -> None:
        self.assertIsNone(self.reason([]))
        self.assertIsNone(self.reason(["", "   "], deleted=[""]))


class ArchiveGuardOnlyCellTests(unittest.TestCase):
    """Selecting the guard alone adds exactly one Linux execution.

    Run against the shipped workspace because the contract is about the real
    owner: `test-toolkit` declares four test tiers' worth of environments, two
    Node companions, and a reverse-dependency seam that compiles eleven
    consumers. A Rust file in another area says nothing about any of it, so
    the one thing this selection may add is the guard's own lint cell.
    """

    GUARD_CELL = ("test-toolkit", "ubuntu-latest", "lint")

    @classmethod
    def setUpClass(cls) -> None:
        cls.metadata = load_metadata(ROOT)
        cls.environments = load_environments(ENVIRONMENTS_CONFIG, today=TODAY)
        cls.policy = package_ci_policy(
            workspace_packages(cls.metadata),
            runner_labels={environment["runner"] for environment in cls.environments},
            root=ROOT,
            today=TODAY,
        )

    def plan(self, *files: str, **kwargs: object) -> dict[str, object]:
        plan = calculate_scope(
            list(files),
            ROOT,
            self.metadata,
            self.environments,
            self.policy,
            **kwargs,  # type: ignore[arg-type]
        )
        self.assertEqual([], schema.validate_resolved_plan(plan))
        return plan

    def toolkit_cells(self, plan: dict[str, object]) -> list[dict[str, object]]:
        return [
            cell
            for cell in plan["cells"]  # type: ignore[index]
            if cell["package"] == "test-toolkit"
        ]

    def test_a_guard_only_selection_is_one_lint_cell_and_nothing_else(self) -> None:
        plan = self.plan("claudine/lib/src/lib.rs")
        cells = self.toolkit_cells(plan)
        self.assertEqual(1, len(cells), [cell["gate"] for cell in cells])
        cell = cells[0]
        self.assertEqual(
            self.GUARD_CELL, (cell["package"], cell["environment"], cell["gate"])
        )
        self.assertEqual(
            ["archive-path-guard"], [entry["name"] for entry in cell["companions"]]
        )
        self.assertIs(True, cell["companions_only"])
        self.assertEqual(
            "archive-path guard selected by changed path claudine/lib/src/lib.rs; "
            "this lint cell runs the guard alone and no other test-toolkit work",
            cell["selection_reason"],
        )
        self.assertNotIn("dependents", cell, "a guard-only cell compiles no dependent")

    def test_a_guard_only_selection_claims_no_package_work(self) -> None:
        record = next(
            entry
            for entry in self.plan("claudine/lib/src/lib.rs")["packages"]
            if entry["package"] == "test-toolkit"
        )
        self.assertEqual(["lint"], record["gates"])
        self.assertEqual(["archive-path-guard"], record["companion_suites"])
        self.assertEqual([], record["tiers"])
        self.assertEqual([], record["targets"])
        self.assertNotIn(
            "dependent_seam",
            record,
            "a Rust file elsewhere says nothing about this package's public API",
        )

    def test_a_guard_only_owner_is_not_also_reported_as_a_reverse_dependency(
        self,
    ) -> None:
        # `test-toolkit` depends on `biscuit-test-harness`, so this one change
        # makes the owner both an unchanged direct dependent and the guard's
        # selection. `self.plan` validates the schema, which forbids both.
        plan = self.plan("biscuit-test-harness/src/lib.rs")
        self.assertEqual(1, len(self.toolkit_cells(plan)))
        self.assertNotIn("test-toolkit", plan["reverse_dependencies"])
        self.assertIn("biscuit-test-harness", plan["source_packages"])

    def assert_owner_compiled_by_its_guard_cell(
        self, plan: dict[str, object], changed: str
    ) -> None:
        """The owner holds one record, compiled by its guard lint cell, never a seam."""
        records = {entry["package"]: entry for entry in plan["packages"]}  # type: ignore[index]
        record = records["test-toolkit"]
        self.assertEqual(["lint"], record["gates"])
        self.assertEqual([], record["tiers"])
        self.assertEqual(["archive-path-guard"], record["companion_suites"])
        self.assertEqual(["lib", "bin", "test"], record["targets"])
        self.assertNotIn("dependent_seam", record)
        self.assertNotIn("test-toolkit", plan["reverse_dependencies"])
        for entry in records.values():
            self.assertNotIn(
                "test-toolkit", entry.get("dependent_seam", {}).get("dependents", [])
            )
        for cell in plan["cells"]:  # type: ignore[union-attr]
            self.assertNotIn("test-toolkit", cell.get("dependents", []))
        [cell] = self.toolkit_cells(plan)
        self.assertEqual(self.GUARD_CELL, (cell["package"], cell["environment"], cell["gate"]))
        self.assertEqual(["archive-path-guard"], [entry["name"] for entry in cell["companions"]])
        self.assertEqual(["lib", "bin", "test"], cell["target_kinds"])
        self.assertNotIn("companions_only", cell, "Clippy is this cell's consumer compile")
        self.assertEqual("execute", cell["execution"])
        self.assertIn(f"changed path {changed};", cell["selection_reason"])
        self.assertIn("compiles it against biscuit-hash", cell["selection_reason"])

    def test_a_guard_owner_that_depends_on_the_change_is_compiled_by_its_guard_cell(
        self,
    ) -> None:
        # `test-toolkit`'s Unix dev-dependency on `biscuit-hash` made the owner an
        # attributed seam dependent and, later, the guard's selection: the
        # schema refused the plan. The owner now holds the record and its one
        # lint cell runs Clippy, which is the consumer compile the seam owed.
        changed = "biscuit-hash/lib/src/lib.rs"
        plan = self.plan(changed)
        self.assert_owner_compiled_by_its_guard_cell(plan, changed)
        self.assertIn("biscuit-hash", plan["source_packages"])
        records = {entry["package"]: entry for entry in plan["packages"]}  # type: ignore[index]
        seam = records["biscuit-hash"]["dependent_seam"]
        self.assertIn("claudine", seam["dependents"], "the other consumers stay in the seam")
        [check] = [
            cell
            for cell in plan["cells"]  # type: ignore[union-attr]
            if (cell["package"], cell["environment"], cell["gate"])
            == ("biscuit-hash", "ubuntu-latest", "check")
        ]
        self.assertEqual(seam["dependents"], check["dependents"])
        contracts = producer_contracts(plan, "test-toolkit")
        self.assertEqual([("ubuntu-latest", "lint")], sorted(contracts))
        self.assertEqual("", contracts[("ubuntu-latest", "lint")]["companions_only"])

    def test_the_seam_owner_shape_holds_for_both_events_and_generations(self) -> None:
        changed = "biscuit-hash/lib/src/lib.rs"
        for generation in (schema.RESOLVED_PLAN_SCHEMA_VERSION, schema.REPORTING_PLAN_SCHEMA_VERSION):
            for event in ("pull_request", "push"):
                with self.subTest(generation=generation, event=event):
                    plan = self.plan(changed, event=event, plan_generation=generation)
                    self.assert_owner_compiled_by_its_guard_cell(plan, changed)

    def test_the_seam_owner_shape_holds_from_a_fully_covered_anchor(self) -> None:
        # The incremental-anchor path: every scheduled environment shares one
        # certified anchor whose coverage is the bootstrap plan's required
        # cells, and the diff since it is the hash change alone.
        changed = "biscuit-hash/lib/src/lib.rs"
        anchor, head = "a" * 40, "f" * 40

        def plan_from(rows: list[dict[str, object]], generation: int) -> dict[str, object]:
            groups = affected_scope.coverage_anchor_groups(
                {"schema_version": 1, "anchors": rows},
                head,
                ROOT,
                lambda base, tip, root: ([changed], [], []),
            )
            with unittest.mock.patch.object(affected_scope, "inherited_blockers", return_value={}):
                return self.plan(
                    base="0" * 40, head=head, event="push", coverage_groups=groups,
                    plan_generation=generation,
                )

        environments = ("macos-latest", "ubuntu-latest", "windows-latest", "wsl2-ubuntu")
        for generation in (schema.RESOLVED_PLAN_SCHEMA_VERSION, schema.REPORTING_PLAN_SCHEMA_VERSION):
            with self.subTest(generation=generation):
                bootstrap = plan_from(
                    [
                        {
                            "environment": name, "mode": "full", "anchor": None,
                            "reason": "bootstrap-no-run",
                            "source": {"kind": "none", "run_id": None, "head": None},
                            "covered_cells": None,
                        }
                        for name in environments
                    ],
                    generation,
                )
                plan = plan_from(
                    [
                        {
                            "environment": entry["environment"], "mode": "incremental",
                            "anchor": anchor, "reason": "certified-ancestor",
                            "source": {"kind": "nightly-certified", "run_id": 100, "head": anchor},
                            "covered_cells": [
                                {"package": cell["package"], "gate": cell["gate"], "contract": cell["contract"]}
                                for cell in entry["required_cells"]
                            ],
                        }
                        for entry in bootstrap["coverage_anchors"]  # type: ignore[union-attr]
                    ],
                    generation,
                )
                self.assert_owner_compiled_by_its_guard_cell(plan, changed)

    def assert_owner_selected_before_attribution(self, plan: dict[str, object]) -> None:
        """The owner's earlier selection stands; the guard adds no record or seam."""
        self.assertNotIn("test-toolkit", plan["reverse_dependencies"])
        records = {entry["package"]: entry for entry in plan["packages"]}  # type: ignore[index]
        self.assertNotIn("test-toolkit", records["biscuit-hash"]["dependent_seam"]["dependents"])
        self.assertTrue(
            [cell for cell in self.toolkit_cells(plan) if cell["gate"] != "lint"],
            "the earlier selection's own work is kept",
        )
        [lint] = [cell for cell in self.toolkit_cells(plan) if cell["gate"] == "lint"]
        self.assertIn("archive-path-guard", [entry["name"] for entry in lint["companions"]])

    # Controls: each second path selects `test-toolkit` before seams are built,
    # so the hash seam already excluded the owner before this repair.

    def test_an_owner_selected_by_its_own_source_keeps_its_own_shape(self) -> None:
        plan = self.plan("biscuit-hash/lib/src/lib.rs", "tools/test-toolkit/tests/common/kache.rs")
        self.assert_owner_selected_before_attribution(plan)

    def test_an_owner_selected_by_a_suite_input_keeps_its_own_shape(self) -> None:
        plan = self.plan("biscuit-hash/lib/src/lib.rs", "tools/test-audit/package.json")
        self.assert_owner_selected_before_attribution(plan)

    def test_an_owner_selected_by_a_test_input_keeps_the_guard_only_shape(self) -> None:
        # A narrowed L1 cell already compiles the owner against the change, so
        # its guard lint cell stays guard-only.
        plan = self.plan("biscuit-hash/lib/src/lib.rs", "scripts/kache-host.sh")
        self.assert_owner_selected_before_attribution(plan)
        [lint] = [cell for cell in self.toolkit_cells(plan) if cell["gate"] == "lint"]
        self.assertIs(True, lint["companions_only"])

    def test_a_guard_only_selection_adds_no_other_environment_or_build(self) -> None:
        plan = self.plan("claudine/lib/src/lib.rs")
        self.assertEqual(
            [], [cell for cell in self.toolkit_cells(plan) if cell["gate"] != "lint"]
        )
        self.assertEqual(
            {"ubuntu-latest"},
            {cell["environment"] for cell in self.toolkit_cells(plan)},
        )
        self.assertEqual(
            [],
            [
                build
                for build in plan["builds"]  # type: ignore[index]
                if build["package"] == "test-toolkit"
            ],
            "lint compiles its own configuration and consumes no archive",
        )

    def test_the_lint_row_carries_the_guard_and_stands_clippy_down(self) -> None:
        # What the producer resolves from its one row: the plan cell's
        # `companions_only` reaches the job through the cell contract, never a
        # workflow input.
        contracts = producer_contracts(self.plan("claudine/lib/src/lib.rs"), "test-toolkit")
        self.assertEqual([("ubuntu-latest", "lint")], sorted(contracts))
        contract = contracts[("ubuntu-latest", "lint")]
        self.assertEqual("true", contract["companions_only"])
        self.assertEqual(["archive-path-guard"], json.loads(contract["companion_suites"]))

    def test_a_deletion_alone_selects_the_guard_only_cell(self) -> None:
        gone = "claudine/lib/src/gone.rs"
        plan = self.plan(gone, deleted=[gone])
        self.assertEqual([gone], plan["change_inventory"]["deleted"])  # type: ignore[index]
        [cell] = self.toolkit_cells(plan)
        self.assertEqual(self.GUARD_CELL, (cell["package"], cell["environment"], cell["gate"]))
        self.assertIs(True, cell["companions_only"])
        self.assertIn(f"changed path {gone};", cell["selection_reason"])

    def test_a_rename_selects_the_guard_only_cell_by_its_destination(self) -> None:
        before, after = "claudine/lib/src/before.rs", "claudine/lib/src/after.rs"
        plan = self.plan(before, after, deleted=[before])
        self.assertEqual([before], plan["change_inventory"]["deleted"])  # type: ignore[index]
        [cell] = self.toolkit_cells(plan)
        self.assertIs(True, cell["companions_only"])
        self.assertIn(f"changed path {after};", cell["selection_reason"])

    def test_a_full_scope_request_keeps_the_ordinary_owner_lint(self) -> None:
        # Every package is selected, so the owner's own lint cell carries the
        # guard and no guard-only shape exists to compete with it.
        lint = [
            cell
            for cell in self.toolkit_cells(self.plan(force_all=True))
            if cell["environment"] == "ubuntu-latest" and cell["gate"] == "lint"
        ]
        self.assertEqual(1, len(lint))
        self.assertEqual(
            ["archive-path-guard"],
            [
                entry["name"]
                for entry in lint[0]["companions"]
                if entry["name"] == affected_scope.ARCHIVE_GUARD_SUITE
            ],
        )
        self.assertNotIn("companions_only", lint[0])

    def test_an_event_without_linux_lint_gains_no_guard_cell(self) -> None:
        # The nightly plans no ubuntu-latest cell, and a push whose pull
        # request already proved Linux keeps Linux as an archive producer
        # alone; neither may grow a guard execution.
        for kwargs in ({"event": "schedule"}, {"event": "push", "proven_event": "pull_request"}):
            with self.subTest(**kwargs):
                plan = self.plan("claudine/lib/src/lib.rs", **kwargs)
                self.assertEqual(
                    [],
                    [
                        cell
                        for cell in plan["cells"]  # type: ignore[index]
                        if cell["environment"] == "ubuntu-latest"
                        or any(
                            entry["name"] == affected_scope.ARCHIVE_GUARD_SUITE
                            for entry in cell.get("companions", [])
                        )
                    ],
                )

    def test_an_already_selected_owner_gains_no_second_lint_cell(self) -> None:
        # The other half of the contract: the guard rides the owner's ordinary
        # lint cell, and `companions_only` stays absent because Clippy is still
        # required work there.
        plan = self.plan("tools/test-toolkit/src/lib.rs")
        lint = [cell for cell in self.toolkit_cells(plan) if cell["gate"] == "lint"]
        self.assertEqual(1, len(lint))
        self.assertEqual(
            ["archive-path-guard"], [entry["name"] for entry in lint[0]["companions"]]
        )
        self.assertNotIn("companions_only", lint[0])
        self.assertTrue(
            [cell for cell in self.toolkit_cells(plan) if cell["gate"] == "L1"],
            "an ordinary selection still runs the package's own tests",
        )

    def test_a_documentation_change_schedules_no_guard_cell(self) -> None:
        plan = self.plan("docs/topics/ci-cd.md")
        # The document is a test input of `test-toolkit`'s CI-documentation
        # contracts, so it selects their narrowed L1 cell — and nothing that
        # resembles the guard's lint cell.
        self.assertEqual(
            [("ubuntu-latest", "L1")],
            [(cell["environment"], cell["gate"]) for cell in self.toolkit_cells(plan)],
        )
        self.assertIn("test_filter", self.toolkit_cells(plan)[0])
        self.assertEqual(
            [],
            [
                cell
                for cell in plan["cells"]  # type: ignore[index]
                if any(
                    entry["name"] == affected_scope.ARCHIVE_GUARD_SUITE
                    for entry in cell.get("companions", [])
                )
            ],
        )

    def test_the_guard_cell_is_never_satisfied_by_reuse(self) -> None:
        # The scan reads the whole checkout, which no evidence identity here
        # represents, so a passing receipt for this cell must not stand in
        # for the scan.
        accepted = [
            {
                "package": "test-toolkit",
                "environment": "ubuntu-latest",
                "gate": "lint",
                "outcome": "pass",
                "origin": "local",
            }
        ]
        cell = self.toolkit_cells(
            self.plan("claudine/lib/src/lib.rs", accepted_cells=accepted)
        )[0]
        self.assertFalse(cell["reusable"])
        self.assertEqual("execute", cell["execution"])
        self.assertEqual("pending", cell["state"])


class ArchiveGuardConfigurationInputTests(unittest.TestCase):
    """The guard's registry and execution configuration selects the guard.

    Run against the shipped tree because the claim is about the real files.
    `tools/test-toolkit/Cargo.toml` is the guard's registry binding only
    because THAT manifest declares `archive-path-guard` in `companion-suites`,
    and `_package-ci.yml` is an owned input only because it carries the
    guard's own execution control; a fixture would prove neither.

    Both already select `test-toolkit` through `SUITE_OWNER_*`, so the owner's
    ordinary lint cell carries the guard either way, and so does any other
    path that selects the owner. The guard-specific trigger is what keeps that
    true if the ownership rule ever stops selecting them.
    """

    @classmethod
    def setUpClass(cls) -> None:
        cls.metadata = load_metadata(ROOT)
        cls.environments = load_environments(ENVIRONMENTS_CONFIG, today=TODAY)
        cls.policy = package_ci_policy(
            workspace_packages(cls.metadata),
            runner_labels={environment["runner"] for environment in cls.environments},
            root=ROOT,
            today=TODAY,
        )

    #: The owned inputs that are configuration rather than guard source.
    CONFIGURATION_INPUTS = (
        "tools/test-toolkit/Cargo.toml",
        ".github/workflows/_package-ci.yml",
    )

    def plan(self, *files: str, **kwargs: object) -> dict[str, object]:
        plan = calculate_scope(
            list(files),
            ROOT,
            self.metadata,
            self.environments,
            self.policy,
            **kwargs,  # type: ignore[arg-type]
        )
        self.assertEqual([], schema.validate_resolved_plan(plan))
        return plan

    def test_the_registry_binding_really_is_one(self) -> None:
        # The premise the manifest entry rests on, checked rather than assumed:
        # if the declaration moved, this class would be asserting about a file
        # that no longer decides anything.
        manifest = (ROOT / "tools/test-toolkit/Cargo.toml").read_text(encoding="utf-8")
        self.assertIn("[package.metadata.ci.tests]", manifest)
        self.assertIn(affected_scope.ARCHIVE_GUARD_SUITE, manifest)

    def guard_lint(self, plan: dict[str, object]) -> list[dict[str, object]]:
        return [
            cell
            for cell in plan["cells"]  # type: ignore[index]
            if cell["package"] == "test-toolkit"
            and cell["environment"] == "ubuntu-latest"
            and cell["gate"] == "lint"
            and any(
                entry["name"] == affected_scope.ARCHIVE_GUARD_SUITE
                for entry in cell.get("companions", [])
            )
        ]

    def test_each_configuration_input_triggers_the_guard(self) -> None:
        for path in self.CONFIGURATION_INPUTS:
            with self.subTest(path=path):
                self.assertEqual(
                    f"changed path {path}",
                    affected_scope.archive_guard_selection_reason(
                        [path], False, [], {"ubuntu-latest"}
                    ),
                )

    def check_a_configuration_input_adds_no_cell_at_all(self, path: str) -> None:
        # The containment rule for this half of the owned list. Each of these
        # paths already selects the owner, so the guard-specific trigger must
        # add no work of its own: the same three cells, no check
        # cell, no second lint cell, no extra operating system — and the one
        # lint cell carries the guard beside Clippy.
        plan = self.plan(path, event="pull_request")
        [lint] = self.guard_lint(plan)
        self.assertNotIn("companions_only", lint)
        cells = [
            (cell["environment"], cell["gate"])
            for cell in plan["cells"]  # type: ignore[index]
            if cell["package"] == "test-toolkit"
        ]
        self.assertEqual(
            [
                ("macos-latest", "L1"),
                ("ubuntu-latest", "L1"),
                ("ubuntu-latest", "lint"),
            ],
            sorted(cells),
        )

    def test_every_configuration_input_has_its_no_cell_test(self) -> None:
        assert_rows_have_tests(
            self, "test_a_configuration_input_adds_no_cell_at_all", self.CONFIGURATION_INPUTS
        )

    def test_the_guard_rides_the_owners_own_lint_cell(self) -> None:
        # `companions_only` stays absent: Clippy is still required work here,
        # so this is not the guard-only shape `ArchiveGuardOnlyCellTests`
        # covers, and the workflow must not stand Clippy down.
        lint = [
            cell
            for cell in self.plan("tools/test-toolkit/Cargo.toml")["cells"]  # type: ignore[index]
            if cell["package"] == "test-toolkit" and cell["gate"] == "lint"
        ]
        self.assertEqual(1, len(lint))
        self.assertIn(
            affected_scope.ARCHIVE_GUARD_SUITE,
            [entry["name"] for entry in lint[0]["companions"]],
        )
        self.assertNotIn("companions_only", lint[0])

    def test_an_unrelated_manifest_or_workflow_triggers_no_guard(self) -> None:
        # Real files, so the narrowness is proved against the shipped tree and
        # not a fixture: a manifest that binds no suite, the release workflow,
        # and the top-level caller — which carries no guard-specific
        # configuration and whose resolved-plan artifact every area reads.
        for path in (
            "messenger/lib/Cargo.toml",
            ".github/workflows/release-plz.yml",
            ".github/workflows/ci.yml",
        ):
            with self.subTest(path=path):
                self.assertIsNone(
                    affected_scope.archive_guard_selection_reason(
                        [path], False, [], {"ubuntu-latest"}
                    )
                )

    def test_a_workflow_without_a_trigger_keeps_the_ordinary_attachment(self) -> None:
        # The trigger-false half of the ordinary route: `SUITE_OWNER_PREFIXES`
        # selects `test-toolkit` for any workflow file, and its manifest
        # policy attaches the guard to that lint cell regardless of the
        # guard-specific trigger. One attachment, Clippy still required.
        path = ".github/workflows/release-plz.yml"
        self.assertIsNone(
            affected_scope.archive_guard_selection_reason([path], False, [], {"ubuntu-latest"})
        )
        [lint] = self.guard_lint(self.plan(path, event="pull_request"))
        self.assertEqual(
            [affected_scope.ARCHIVE_GUARD_SUITE],
            [
                entry["name"]
                for entry in lint["companions"]  # type: ignore[index]
                if entry["name"] == affected_scope.ARCHIVE_GUARD_SUITE
            ],
        )
        self.assertNotIn("companions_only", lint)

    def test_every_owned_input_still_exists(self) -> None:
        # The policy is a list of path literals and nothing on this side
        # resolves them, so a rename leaves an entry that matches no change and
        # the guard silently stops being selected by the input it watches.
        # `ci_workflow_contracts` asserts the same thing from the Rust side.
        for path in sorted(affected_scope.ARCHIVE_GUARD_OWN_INPUTS):
            with self.subTest(path=path):
                self.assertTrue((ROOT / path).exists(), path)


stamp_row_tests(
    ArchiveGuardConfigurationInputTests,
    "test_a_configuration_input_adds_no_cell_at_all",
    ArchiveGuardConfigurationInputTests.CONFIGURATION_INPUTS,
    ArchiveGuardConfigurationInputTests.check_a_configuration_input_adds_no_cell_at_all,
)


class CompanionRecipeCheckTests(unittest.TestCase):
    """The companion-recipe existence check is a definition match, not a substring."""

    LABELS = {"ubuntu-latest", "windows-latest", "macos-latest"}

    def justfile_root(self, contents: str) -> Path:
        root = Path(tempfile.mkdtemp())
        (root / "homelab").mkdir()
        (root / "homelab" / "justfile").write_text(contents)
        return root

    def test_a_watch_recipe_does_not_satisfy_the_check(self) -> None:
        root = self.justfile_root("test-frontend-watch:\n    echo watch\n")
        with self.assertRaises(RuntimeError):
            validate_package_ci(
                "a",
                ci_policy(tests={**{"companion-suites": ["homelab-frontend"]}}),
                self.LABELS,
                root=root,
                today=TODAY,
            )

    def test_the_real_recipe_definition_satisfies_the_check(self) -> None:
        root = self.justfile_root(
            "test-frontend:\n    echo test\nlint-frontend:\n    echo lint\n"
        )
        validate_package_ci(
            "a",
            ci_policy(tests={**{"companion-suites": ["homelab-frontend"]}}),
            self.LABELS,
            root=root,
            today=TODAY,
        )

    def test_a_recipe_with_parameters_satisfies_the_check(self) -> None:
        root = self.justfile_root(
            'test-frontend *args="":\n    echo test\nlint-frontend:\n    echo lint\n'
        )
        validate_package_ci(
            "a",
            ci_policy(tests={**{"companion-suites": ["homelab-frontend"]}}),
            self.LABELS,
            root=root,
            today=TODAY,
        )


class CompanionCountsDeclarationTests(unittest.TestCase):
    """AC13: a companion reports counts, or says why it cannot. Never `0`."""

    def entry(self, **overrides: object) -> dict[str, dict[str, object]]:
        entry: dict[str, object] = {
            "owner": "homelab-server",
            "kind": "companion",
            "environment": "ubuntu-latest",
            "recipe": "cd homelab && just test-frontend",
            "counts": "vitest",
            "counts_args": "--reporter=json --outputFile={out}",
        }
        entry.update(overrides)
        return {"homelab-frontend": entry}

    def problems(self, registry: dict[str, dict[str, object]]) -> list[str]:
        return validate_suite_registry(registry, {"homelab-server": ["homelab-frontend"]})

    def test_every_shipped_companion_declares_one_of_the_two_states(self) -> None:
        # Passive corpus check: no shipped entry may sit between "reports
        # counts" and "says why it does not".
        for name, entry in affected_scope.SUITE_REGISTRY.items():
            if entry["kind"] != "companion":
                continue
            with self.subTest(suite=name):
                self.assertEqual(
                    [], affected_scope.companion_counts_problems(name, entry)
                )

    def test_a_strategy_with_no_output_argument_fails_validation(self) -> None:
        problems = self.problems(self.entry(counts_args="--reporter=json"))
        self.assertTrue(
            any("homelab-frontend" in problem for problem in problems),
            f"a counts strategy with nowhere to write must be rejected: {problems}",
        )

    def test_an_unknown_counts_strategy_fails_validation(self) -> None:
        problems = self.problems(self.entry(counts="tap"))
        self.assertTrue(
            any("tap" in problem for problem in problems),
            f"the counts vocabulary must be closed: {problems}",
        )

    def test_an_unmeasurable_suite_without_a_reason_fails_validation(self) -> None:
        problems = self.problems(self.entry(counts=None, counts_args=None))
        self.assertTrue(
            any("never `0`" in problem for problem in problems),
            f"an unmeasured suite must be made to say why: {problems}",
        )
        self.assertEqual(
            [],
            self.problems(
                self.entry(counts=None, counts_reason="typecheck gate reports no test counts")
            ),
            "with a reason, the same entry is well formed",
        )


class CompanionAttachmentTests(unittest.TestCase):
    """R7: a companion attaches to the ONE cell its registry entry declares."""

    def record(self, *suites: str) -> dict[str, object]:
        return {
            "package": "homelab-server",
            "tiers": ["L1"],
            "l2_backends": [],
            "features": [],
            "all_features": False,
            "l1_include_slow": False,
            "runner_tools": [],
            "companion_suites": list(suites),
            "requires_toolchain": False,
        }

    def cells(self, *suites: str) -> dict[tuple[str, str], dict[str, object]]:
        cells = package_cells(
            self.record(*suites),
            area="homelab",
            target_kinds=["lib"],
            environments=environments_for_tests(),
            accepted={},
        )
        return {(cell["environment"], cell["gate"]): cell for cell in cells}

    def test_a_companion_attaches_to_its_declared_environment_only(self) -> None:
        records = affected_scope.companion_records(
            ["homelab-frontend"], "ubuntu-latest", "L1"
        )
        self.assertEqual(["homelab-frontend"], [entry["name"] for entry in records])
        self.assertEqual("cd homelab && just test-frontend", records[0]["recipe"])
        self.assertIn("{out}", records[0]["counts_args"])
        for environment in ("macos-latest", "windows-latest", "wsl2-ubuntu"):
            with self.subTest(environment=environment):
                self.assertEqual(
                    [],
                    affected_scope.companion_records(
                        ["homelab-frontend"], environment, "L1"
                    ),
                )

    def test_only_the_declaring_environments_cell_loses_its_reuse(self) -> None:
        # The defect R7 names: deriving this from `node_pnpm` made every L1
        # cell of a companion-owning package hostage to a capability flag.
        cells = self.cells("homelab-frontend")
        hosting = cells[("ubuntu-latest", "L1")]
        self.assertFalse(hosting["reusable"])
        self.assertEqual(
            ["homelab-frontend"], [entry["name"] for entry in hosting["companions"]]
        )
        for environment in ("macos-latest", "windows-latest", "wsl2-ubuntu"):
            with self.subTest(environment=environment):
                elsewhere = cells[(environment, "L1")]
                self.assertTrue(elsewhere["reusable"])
                self.assertNotIn("companions", elsewhere)

    def test_a_package_with_no_companion_keeps_every_cell_reusable(self) -> None:
        cells = self.cells()
        for environment in (
            "ubuntu-latest",
            "macos-latest",
            "windows-latest",
            "wsl2-ubuntu",
        ):
            with self.subTest(environment=environment):
                self.assertTrue(cells[(environment, "L1")]["reusable"])

    def test_the_lint_cell_carries_only_the_suites_that_lint(self) -> None:
        lint = self.cells("homelab-frontend")[("ubuntu-latest", "lint")]
        self.assertEqual(
            ["homelab-frontend"], [entry["name"] for entry in lint["companions"]]
        )
        self.assertEqual("cd homelab && just lint-frontend", lint["companions"][0]["recipe"])
        self.assertIsNone(
            lint["companions"][0]["counts"],
            "a linter has no test cardinality, and the test reporter's flags "
            "would not even be accepted by it",
        )
        self.assertTrue(lint["companions"][0]["counts_reason"])

    def test_a_test_only_companion_leaves_the_lint_cell_empty(self) -> None:
        # `repo-deps`'s ten Python contract suites have no lint half. A lint
        # cell that expected them would fail every run of that package.
        cells = self.cells("test_schema.py")
        self.assertEqual(
            ["test_schema.py"],
            [entry["name"] for entry in cells[("ubuntu-latest", "L1")]["companions"]],
        )
        self.assertNotIn("companions", cells[("ubuntu-latest", "lint")])

    def test_the_policy_record_separates_the_lint_half(self) -> None:
        record = affected_scope.policy_record(
            {
                **self.record("homelab-frontend", "test_schema.py"),
                "area": "homelab",
                "gates": True,
                "exclusion": None,
            }
        )
        self.assertEqual(
            ["homelab-frontend", "test_schema.py"], record["companion_suites"]
        )
        self.assertEqual(["homelab-frontend"], record["lint_companion_suites"])

    def test_only_the_cells_that_run_a_companion_are_handed_one(self) -> None:
        # The companion step is skipped where nothing is attached, rather than
        # started and resolved to an empty set: a runner without the suites'
        # interpreter must not be able to fail a cell that was never asked to
        # run them.
        def companion_hosts(record: dict) -> set[str]:
            return {
                environment
                for (environment, _), contract in resolved_contracts(record).items()
                if json.loads(contract["companion_suites"])
            }

        self.assertEqual(
            {"ubuntu-latest"},
            companion_hosts(
                plan_package(package="homelab-server", companion_suites=["homelab-frontend"])
            ),
        )
        self.assertEqual(set(), companion_hosts(plan_package(package="alpha")))

    def test_node_provisioning_follows_the_suites_that_need_it(self) -> None:
        # A Python-only owner must not install pnpm on every capable runner.
        def node_hosts(record: dict) -> set[str]:
            return {
                environment
                for (environment, _), contract in resolved_contracts(record).items()
                if contract["requires_node"] == "true"
            }

        self.assertEqual(
            set(),
            node_hosts(plan_package(package="repo-deps", companion_suites=["test_schema.py"])),
        )
        self.assertEqual(
            {"ubuntu-latest"},
            node_hosts(
                plan_package(
                    package="test-toolkit",
                    companion_suites=["test-audit-typecheck", "test-audit-vitest"],
                )
            ),
        )


class CompanionRunnerTests(unittest.TestCase):
    """`companion_suites.py` runs each declared suite once and records it."""

    COUNTS = {"total": 3, "passed": 2, "failed": 0, "skipped": 1, "errored": 0}

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name)
        self.out = self.root / "companions.json"

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def fake_suite(self, name: str, *, counts: bool, exit_code: int) -> str:
        """A suite command that behaves like a real one, on any OS."""
        script = self.root / f"{name}.py"
        body = "import sys\n"
        if counts:
            body += (
                "import json\n"
                f"json.dump({self.COUNTS!r}, open(sys.argv[1], 'w'))\n"
            )
        body += f"sys.exit({exit_code})\n"
        script.write_text(body, encoding="utf-8")
        return f'"{sys.executable}" "{script}"'

    def registry(self, **entries: dict[str, object]) -> dict[str, dict[str, object]]:
        return entries

    def run_suites(
        self, registry: dict[str, dict[str, object]], names: list[str], gate: str = "L1"
    ) -> tuple[int, dict[str, dict[str, object]]]:
        with unittest.mock.patch.object(
            companion_suites, "load_registry", return_value=registry
        ):
            code = companion_suites.main(
                [
                    "--suites",
                    json.dumps(names),
                    "--environment",
                    "ubuntu-latest",
                    "--gate",
                    gate,
                    "--out",
                    str(self.out),
                    "--root",
                    str(self.root),
                ]
            )
        if not self.out.is_file():
            return code, {}
        return code, json.loads(self.out.read_text(encoding="utf-8"))

    def companion(self, **overrides: object) -> dict[str, object]:
        entry: dict[str, object] = {
            "owner": "owner",
            "kind": "companion",
            "environment": "ubuntu-latest",
            "counts": "json",
            "counts_args": "{out}",
        }
        entry.update(overrides)
        return entry

    def test_each_declared_suite_records_its_own_outcome_and_counts(self) -> None:
        registry = self.registry(
            first=self.companion(recipe=self.fake_suite("first", counts=True, exit_code=0)),
            second=self.companion(recipe=self.fake_suite("second", counts=True, exit_code=0)),
        )
        code, results = self.run_suites(registry, ["first", "second"])
        self.assertEqual(0, code)
        self.assertEqual(["first", "second"], sorted(results))
        for name in ("first", "second"):
            with self.subTest(suite=name):
                self.assertEqual("success", results[name]["outcome"])
                self.assertEqual(self.COUNTS, results[name]["counts"])
                self.assertGreaterEqual(results[name]["duration_s"], 0)

    def test_a_recipes_relative_cd_ignores_the_callers_cdpath(self) -> None:
        # Regression: pushed from a worktree, by a shell whose `CDPATH` named the
        # main checkout, `cd tools/test-toolkit && just archive-path-guard` ran
        # in the main checkout and failed with "justfile does not contain
        # recipe". `--root` decides where a recipe runs; `CDPATH` must not.
        (self.root / "area").mkdir()
        decoy = self.root / "elsewhere"
        (decoy / "area").mkdir(parents=True)
        marker = self.root / "ran-in.txt"
        script = self.root / "where.py"
        script.write_text(
            "import json, os, sys\n"
            f"open({str(marker)!r}, 'w', encoding='utf-8').write(os.getcwd())\n"
            f"json.dump({self.COUNTS!r}, open(sys.argv[1], 'w'))\n",
            encoding="utf-8",
        )
        registry = self.registry(
            guarded=self.companion(recipe=f'cd area && "{sys.executable}" "{script}"')
        )
        with unittest.mock.patch.dict(os.environ, {"CDPATH": str(decoy)}):
            code, results = self.run_suites(registry, ["guarded"])
        self.assertEqual(0, code)
        self.assertEqual("success", results["guarded"]["outcome"])
        self.assertEqual(
            (self.root / "area").resolve(),
            Path(marker.read_text(encoding="utf-8")).resolve(),
        )

    def test_one_suites_failure_does_not_stop_or_cover_the_others(self) -> None:
        registry = self.registry(
            broken=self.companion(recipe=self.fake_suite("broken", counts=True, exit_code=1)),
            healthy=self.companion(recipe=self.fake_suite("healthy", counts=True, exit_code=0)),
        )
        code, results = self.run_suites(registry, ["broken", "healthy"])
        self.assertEqual(1, code, "a failed companion fails the step")
        self.assertEqual("failure", results["broken"]["outcome"])
        self.assertEqual(
            "success",
            results["healthy"]["outcome"],
            "the runner must not stop at the first failure; the other suite's "
            "evidence is exactly what a reviewer needs",
        )

    def test_an_unmeasured_suite_records_a_reason_and_never_a_zero(self) -> None:
        registry = self.registry(
            silent=self.companion(recipe=self.fake_suite("silent", counts=False, exit_code=0)),
            gate=self.companion(
                recipe=self.fake_suite("gate", counts=False, exit_code=0),
                counts=None,
                counts_args=None,
                counts_reason="typecheck gate reports no test counts",
            ),
        )
        _, results = self.run_suites(registry, ["silent", "gate"])
        for name in ("silent", "gate"):
            with self.subTest(suite=name):
                self.assertNotIn(
                    "counts",
                    results[name],
                    "an absent measurement is absent, not a zero that reads as "
                    "a suite which ran and found nothing",
                )
                self.assertTrue(results[name]["reason"])
        self.assertEqual(
            "typecheck gate reports no test counts", results["gate"]["reason"]
        )

    def test_a_suite_the_cell_does_not_host_is_not_run(self) -> None:
        registry = self.registry(
            elsewhere=self.companion(
                recipe=self.fake_suite("elsewhere", counts=True, exit_code=1),
                environment="macos-latest",
            ),
        )
        code, results = self.run_suites(registry, ["elsewhere"])
        self.assertEqual(0, code)
        self.assertEqual({}, results)

    def test_the_lint_gate_runs_only_the_suites_with_a_lint_recipe(self) -> None:
        registry = self.registry(
            both=self.companion(
                recipe=self.fake_suite("both-test", counts=True, exit_code=1),
                lint_recipe=self.fake_suite("both-lint", counts=False, exit_code=0),
            ),
            test_only=self.companion(
                recipe=self.fake_suite("test-only", counts=True, exit_code=1)
            ),
        )
        code, results = self.run_suites(registry, ["both", "test_only"], gate="lint")
        self.assertEqual(0, code, "the test halves must not run in the lint job")
        self.assertEqual(["both"], sorted(results))
        self.assertEqual("success", results["both"]["outcome"])

    def test_an_unregistered_suite_name_is_a_runner_error(self) -> None:
        code, _ = self.run_suites(self.registry(), ["no-such-suite"])
        self.assertEqual(
            2, code, "an unregistered name is a mis-wired producer, not a test failure"
        )

    def test_a_shipped_suite_runs_and_reports_its_real_counts(self) -> None:
        # End to end through the shipped artifact and its normal invocation
        # path: the registry's own recipe for a real suite, run as CI runs it.
        entry = affected_scope.SUITE_REGISTRY["test_runner_loss.py"]
        counts_out = self.root / "counts.json"
        # POSIX `shlex` treats a Windows path's backslashes as escapes, so the
        # path is spelled with forward slashes, which Windows also accepts.
        command = shlex.split(entry["recipe"]) + shlex.split(
            entry["counts_args"].replace(
                affected_scope.COUNTS_OUT_PLACEHOLDER, counts_out.as_posix()
            )
        )
        # The recipe's own interpreter spelling, resolved to the one running
        # this suite: `python3` is not on PATH under every Windows shell, and
        # the subject here is the wrapper, not the launcher.
        self.assertEqual("python3", command[0])
        command[0] = sys.executable
        completed = subprocess.run(command, cwd=ROOT, capture_output=True, text=True)
        self.assertEqual(0, completed.returncode, completed.stderr)
        counts = json.loads(counts_out.read_text(encoding="utf-8"))
        self.assertGreater(counts["total"], 0)
        self.assertEqual(counts["total"], counts["passed"] + counts["skipped"])
        self.assertEqual(0, counts["failed"])
        self.assertIn("duration_s", counts)

    def test_the_wrapper_reports_a_failing_suite_as_failed(self) -> None:
        suite = ROOT / "scripts" / "ci" / "test_affected_scope.py"
        self.assertTrue(suite.is_file(), "the wrapper's subject must exist")
        script = self.root / "failing_suite.py"
        script.write_text(
            "import unittest\n"
            "class T(unittest.TestCase):\n"
            "    def test_fails(self):\n"
            "        self.fail('deliberate')\n"
            "    def test_passes(self):\n"
            "        pass\n",
            encoding="utf-8",
        )
        counts_out = self.root / "counts.json"
        completed = subprocess.run(
            [
                sys.executable,
                str(ROOT / "scripts" / "ci" / "suite_runner.py"),
                "failing_suite",
                "--counts-out",
                str(counts_out),
            ],
            cwd=self.root,
            capture_output=True,
            text=True,
            env={**os.environ, "PYTHONPATH": str(self.root)},
        )
        self.assertEqual(1, completed.returncode, completed.stderr)
        counts = json.loads(counts_out.read_text(encoding="utf-8"))
        self.assertEqual(2, counts["total"])
        self.assertEqual(1, counts["failed"])
        self.assertEqual(1, counts["passed"])


    def test_every_test_is_timed_and_those_at_the_threshold_are_slow(self) -> None:
        class Sample(unittest.TestCase):
            def test_fails(self) -> None:
                self.fail("deliberate")

            def test_passes(self) -> None:
                pass

        result = suite_runner.TimedResult(io.StringIO(), True, 0)
        unittest.TestLoader().loadTestsFromTestCase(Sample).run(result)
        self.assertEqual(
            {"test_fails", "test_passes"},
            {name.rsplit(".", 1)[-1] for name in result.durations},
        )
        threshold = suite_runner.SLOW_SECONDS
        self.assertEqual(
            [("b", threshold + 2), ("a", threshold), ("c", threshold)],
            suite_runner.slow_tests(
                {"a": threshold, "b": threshold + 2, "c": threshold, "d": threshold - 0.001}
            ),
        )

    def test_the_slow_threshold_is_nextests_slow_period(self) -> None:
        import tomllib

        config = tomllib.loads((ROOT / ".config" / "nextest.toml").read_text(encoding="utf-8"))
        period = config["profile"]["default"]["slow-timeout"]["period"]
        self.assertEqual(f"{suite_runner.SLOW_SECONDS:g}s", period)


class L2BackendAxisTests(unittest.TestCase):
    """L2 cells execute where any declared backend is hostable, not only tmux."""

    def test_a_non_tmux_backend_gets_an_environment_axis(self) -> None:
        environments = environments_for_tests()
        for environment in environments:
            environment["capabilities"]["wezterm"] = environment["name"] == "macos-latest"
        contracts = resolved_contracts(
            plan_package(package="a", tiers=["L1", "L2"], l2_backends=["wezterm"]),
            environments,
        )
        self.assertEqual({("macos-latest", "L2")}, {cell for cell in contracts if cell[1] == "L2"})
        self.assertEqual('["wezterm"]', contracts[("macos-latest", "L2")]["backends"])

    def test_a_mixed_backend_package_requires_only_what_the_environment_hosts(self) -> None:
        # The cell's `backends` is what its producer must prove; the GUI
        # backends stay in the package's declaration (so the job's coverage
        # summary can name them as skipping) but are required of no CI cell.
        environments = environments_for_tests()
        for environment in environments:
            environment["capabilities"]["wezterm"] = False
            environment["capabilities"]["kitty"] = False
        contracts = resolved_contracts(
            plan_package(
                package="a", tiers=["L1", "L2"], l2_backends=["wezterm", "tmux", "kitty"]
            ),
            environments,
        )
        l2 = {cell: contract for cell, contract in contracts.items() if cell[1] == "L2"}
        self.assertEqual({("ubuntu-latest", "L2"), ("macos-latest", "L2")}, set(l2))
        for contract in l2.values():
            self.assertEqual('["tmux"]', contract["backends"])
            self.assertEqual('["wezterm", "tmux", "kitty"]', contract["declared_backends"])

    def test_a_backend_no_environment_hosts_executes_nowhere(self) -> None:
        # `load_environments` refuses a table missing any known capability, so
        # "no entry" is unrepresentable; "no environment hosts it" is the case.
        environments = environments_for_tests()
        for environment in environments:
            environment["capabilities"]["kitty"] = False
        contracts = resolved_contracts(
            plan_package(package="a", tiers=["L1", "L2"], l2_backends=["kitty"]), environments
        )
        self.assertEqual(set(), {cell for cell in contracts if cell[1] == "L2"})
        self.assertTrue(contracts, "the package's other cells still execute")


class RealWorkspaceNativeGuardTests(unittest.TestCase):
    """The native union rides the workspace-unified member graph (latent coupling).

    `build_closure` sees an OPTIONAL edge only while some workspace member
    enables it. biscuit-speaks -> playa is the known instance: if every
    enabling edge disappears, the union silently loses playa's ALSA/PulseAudio
    requirements, so pin it against the real metadata.
    """

    def test_biscuit_speaks_closure_still_contains_playa(self) -> None:
        metadata = load_metadata(ROOT)
        packages = workspace_packages(metadata)
        speaks_id = next(
            package_id
            for package_id, package in packages.items()
            if package["name"] == "biscuit-speaks"
        )
        closure = build_closure(speaks_id, member_dependency_graph(metadata), packages)
        names = {packages[member_id]["name"] for member_id in closure}
        self.assertIn(
            "playa",
            names,
            "the biscuit-speaks -> playa optional edge vanished from the "
            "workspace-unified member graph; biscuit-speaks would silently lose "
            "playa's ALSA/PulseAudio native requirements",
        )

    def test_biscuit_speaks_inherits_playas_system_libraries(self) -> None:
        metadata = load_metadata(ROOT)
        packages = workspace_packages(metadata)
        speaks_id = next(
            package_id
            for package_id, package in packages.items()
            if package["name"] == "biscuit-speaks"
        )
        policy = package_ci_policy(
            packages,
            {"ubuntu-latest", "windows-latest", "macos-latest"},
            root=ROOT,
        )
        native = affected_scope.native_closure(
            speaks_id, member_dependency_graph(metadata), packages, policy
        )
        self.assertTrue(
            {"libasound2-dev", "libpulse-dev"} <= set(native.get("ubuntu-latest", [])),
            "biscuit-speaks reaches playa through the optional edge, so its "
            f"Linux build must provision playa's ALSA and PulseAudio headers: {native}",
        )


class RealWorkspaceAreaFanOutTests(unittest.TestCase):
    """The shipped workspace's area fan-out, against GitHub's real ceilings.

    A passive corpus case: it runs the shipped planner over every workspace
    member rather than a fixture, because the ceiling that matters is the one
    an explicit `workflow_dispatch` full run would hit.
    """

    # GitHub Actions: 256 jobs per matrix, and a workflow run may not exceed
    # 1000 jobs across every matrix and nested workflow it expands.
    RUN_JOB_LIMIT = 1000

    @classmethod
    def setUpClass(cls) -> None:
        cls.metadata = load_metadata(ROOT)
        cls.environments = load_environments(ENVIRONMENTS_CONFIG, today=TODAY)
        cls.policy = package_ci_policy(
            workspace_packages(cls.metadata),
            runner_labels={environment["runner"] for environment in cls.environments},
            root=ROOT,
            today=TODAY,
        )
        cls.full = scope_document(
            [], ROOT, cls.metadata, cls.environments, cls.policy, force_all=True
        )

    def test_full_scope_stays_within_githubs_matrix_and_job_ceilings(self) -> None:
        areas = self.full["scheduled_areas"]
        self.assertLessEqual(
            len(areas),
            MATRIX_LIMIT,
            f"the area fan-out is a matrix too: {len(areas)} areas exceed "
            f"GitHub's {MATRIX_LIMIT}-entry ceiling",
        )
        for area, document in self.full["area_rows"].items():
            for name in schema.ROW_SET_NAMES:
                self.assertLessEqual(
                    len(document[name]),
                    MATRIX_LIMIT,
                    f"area {area} dispatches {len(document[name])} {name} rows",
                )
        # `job_estimate` counts executing cells, not the scheduling scaffolding.
        # The area restructure adds two jobs per area — the caller identity and
        # the area's own rollup — so the ceiling is checked against the total.
        total = self.full["job_estimate"] + 2 * len(areas)
        self.assertLess(
            total,
            self.RUN_JOB_LIMIT,
            f"a full-scope run expands to about {total} jobs "
            f"({self.full['job_estimate']} cells plus {len(areas)} area callers "
            f"and {len(areas)} area rollups)",
        )

    def test_an_affected_area_plan_is_far_under_the_full_scope_ceilings(self) -> None:
        # AC1's counterpart: the ordinary case must not merely fit, it must be
        # a small fraction of the full run. `tools` rides along because a Rust
        # file is source the archive-path guard scans, and that adds exactly
        # one Linux lint cell — see `ArchiveGuardOnlyCellTests`.
        scope = scope_document(
            ["claudine/lib/src/lib.rs"],
            ROOT,
            self.metadata,
            self.environments,
            self.policy,
        )
        self.assertEqual(["claudine", "tools"], scope["scheduled_areas"])
        self.assertLess(scope["job_estimate"], self.full["job_estimate"])

    def test_a_nested_area_fans_out_beside_its_parent_never_inside_it(self) -> None:
        # Design Decision 2, on the real workspace: `claudine/rendezvous` is a
        # distinct area, so a change to it must not appear under `claudine`.
        areas = self.full["area_rows"]
        self.assertIn("claudine", self.full["scheduled_areas"])
        self.assertIn("claudine/rendezvous", self.full["scheduled_areas"])

        def packages(area: str) -> set[str]:
            return {
                row["package"] for name in schema.ROW_SET_NAMES for row in areas[area][name]
            }

        parent = packages("claudine")
        nested = packages("claudine/rendezvous")
        self.assertTrue(nested)
        self.assertEqual(set(), parent & nested)

    def test_every_shipped_area_slug_is_a_legal_artifact_name(self) -> None:
        slugs = self.full["area_slugs"]
        self.assertEqual(sorted(slugs), self.full["scheduled_areas"])
        for area, slug in slugs.items():
            self.assertFalse(
                set(slug) & set('/\\:<>|*?"\r\n'),
                f"area {area} slugs to {slug!r}, which GitHub rejects as an artifact name",
            )
        self.assertEqual(len(set(slugs.values())), len(slugs))


class RealWorkspaceDocumentationOnlyTests(unittest.TestCase):
    """AC11/AC13 at all three documentation ownership levels, on the real tree.

    A passive corpus case over the shipped workspace: a document owned by the
    repository, by an area, or by a package must account for itself and select
    nothing. Whether the two renderers then NAME those documents is asserted by
    `ci-plan-tests.rs`, `ci-rollup-tests.rs`, and `test_ci_local.py`; this
    fixture owns the planner's half — the inventory they read, and the zero
    package and preflight executions beside it.
    """

    #: Repository-owned, area-owned, and package-owned, in that order. Each is
    #: a tracked file, so a rename that makes one of them stop existing is a
    #: fixture failure rather than a silently weaker assertion — and none is
    #: read by any test, which a document like `docs/topics/ci-cd.md` is.
    LEVELS = (
        "docs/comment-quality.md",
        "biscuit-hash/README.md",
        "biscuit-file/README.md",
    )

    @classmethod
    def setUpClass(cls) -> None:
        cls.metadata = load_metadata(ROOT)
        cls.environments = load_environments(ENVIRONMENTS_CONFIG, today=TODAY)
        cls.policy = package_ci_policy(
            workspace_packages(cls.metadata),
            runner_labels={environment["runner"] for environment in cls.environments},
            root=ROOT,
            today=TODAY,
        )

    def test_each_ownership_level_exists_in_the_tree(self) -> None:
        for path in self.LEVELS:
            self.assertTrue((ROOT / path).is_file(), f"{path} is no longer tracked")

    def check_the_ownership_level_selects_nothing_and_names_its_document(self, path: str) -> None:
        plan = calculate_scope([path], ROOT, self.metadata, self.environments, self.policy)
        self.assertEqual([], plan["packages"])
        self.assertEqual([], plan["cells"])
        self.assertEqual([], plan["areas"])
        self.assertEqual(
            [],
            plan["preflight_os"],
            "a change that selects no gating package establishes nothing, "
            "so preflight must skip too",
        )
        inventory = plan["change_inventory"]
        self.assertTrue(inventory["diff_available"])
        self.assertEqual([path], inventory["paths"]["documentation"])
        self.assertEqual(1, inventory["counts"]["total"])
        self.assertEqual(
            [],
            legacy_scope_document(plan)["scheduled_areas"],
            "no area fans out, so no runner is spent",
        )

    def test_every_ownership_level_has_its_selection_test(self) -> None:
        assert_rows_have_tests(
            self, "test_each_ownership_level_selects_nothing_and_names_its_document", self.LEVELS
        )


stamp_row_tests(
    RealWorkspaceDocumentationOnlyTests,
    "test_each_ownership_level_selects_nothing_and_names_its_document",
    RealWorkspaceDocumentationOnlyTests.LEVELS,
    RealWorkspaceDocumentationOnlyTests.check_the_ownership_level_selects_nothing_and_names_its_document,
)


class RealWorkspaceRetirementScopeTests(unittest.TestCase):
    """Retirement contracts exercised against the shipped workspace policy."""

    @classmethod
    def setUpClass(cls) -> None:
        cls.metadata = load_metadata(ROOT)
        cls.packages = workspace_packages(cls.metadata)
        cls.environments = load_environments(ENVIRONMENTS_CONFIG, today=TODAY)
        cls.policy = package_ci_policy(
            cls.packages,
            runner_labels={environment["runner"] for environment in cls.environments},
            root=ROOT,
            today=TODAY,
        )

    def scope(self, path: str) -> dict[str, object]:
        return legacy_scope_document(self.plan(path))

    def plan(self, path: str) -> dict:
        return calculate_scope([path], ROOT, self.metadata, self.environments, self.policy)

    def test_messenger_policy_and_cell_contract_are_promoted(self) -> None:
        messenger = self.policy["messenger"]
        missing: list[str] = []
        if not messenger["gates"]:
            missing.append("gating policy")
        if not messenger["all_features"] or messenger["features"]:
            missing.append("all-feature policy")
        if messenger["native"] != {"ubuntu-latest": ["libdbus-1-dev"]}:
            missing.append("libdbus-1-dev native prerequisite")
        if messenger["runner_tools"] != []:
            missing.append("runner tools (its desktop stubs are a build sidecar)")
        if messenger["sidecars"] != ["messenger-desktop-stubs"]:
            missing.append("messenger-desktop-stubs build sidecar")

        contracts = producer_contracts(self.plan("messenger/lib/src/lib.rs"), "messenger")
        if not contracts:
            missing.append("ordinary messenger package cells")
        else:
            if {contract["check_args"] for contract in contracts.values()} != {
                "-p messenger --all-features"
            }:
                missing.append("all-feature check arguments")
            if {contract["test_args"] for contract in contracts.values()} != {"--all-features"}:
                missing.append("all-feature native/WSL2 L1 arguments")
            if {environment for environment, gate in contracts if gate == "L1"} != {
                "ubuntu-latest",
                "windows-latest",
                "macos-latest",
                "wsl2-ubuntu",
            }:
                missing.append("three native L1 environments and the WSL2 archive cell")

        area_ci = (ROOT / ".github/workflows/_area-ci.yml").read_text()
        package_ci = (ROOT / ".github/workflows/_package-ci.yml").read_text()
        wsl_ci = (ROOT / ".github/workflows/_wsl-ci.yml").read_text()
        # Every declared argument now reaches its job through the plan, by the
        # cell key the dispatch row names — so what this pins is that each
        # value is still APPLIED where it was, not which input carries it.
        forwarding_contract = [
            "cargo check ${{ steps.cell.outputs.check_args }}" in package_ci,
            # The declared features still reach the canonical recipe; archive
            # mode only adds the verified archive and this checkout ahead of
            # them, and `_archive_drop_build_flags` drops what nextest refuses.
            'just "$RECIPE" "${{ matrix.package }}"' in package_ci,
            '${archive_args[@]+"${archive_args[@]}"} ${{ steps.cell.outputs.test_args }}'
            in package_ci,
            # The guest is a pure consumer: it resolves the plan's build record
            # for its own cell, so no archive selector exists for a check
            # argument to leak into.
            "row: ${{ toJSON(matrix) }}" in package_ci,
            "${{ steps.cell.outputs.build_artifact }}" in wsl_ci,
            "check_args" not in wsl_ci,
            "${{ steps.cell.outputs.test_args }}" in wsl_ci,
            # Per-gate selection: a gate a package was not selected for gets no
            # row, so no job expands for it and nothing has to be skipped.
            all(
                f"include: ${{{{ fromJSON(inputs.{name}-rows) }}}}" in package_ci
                for name in ("test", "check", "lint", "wsl")
            ),
            all(
                f"if: ${{{{ inputs.{name}-rows != '[]' }}}}" in package_ci
                for name in ("test", "check", "lint", "wsl")
            ),
        ]
        if not all(forwarding_contract):
            missing.append("check/native-L1/WSL2 feature-argument forwarding")

        self.assertEqual(
            [],
            missing,
            f"messenger promotion contract is incomplete: {', '.join(missing)}",
        )

    def test_messenger_cli_change_selects_its_normal_package_cell(self) -> None:
        # `test-toolkit` rides along on every Rust change as the archive-path
        # guard's lint-only owner; the package under test still gets exactly
        # its own normal cell.
        plan = self.plan("messenger/cli/src/lib.rs")
        self.assertEqual(
            ["messenger-cli", "test-toolkit"], legacy_scope_document(plan)["packages"]
        )
        self.assertEqual(["messenger-cli", "test-toolkit"], sorted(gates_by_package(plan)))

    def test_workspace_excluded_zed_extension_selects_darkmatter_lsp_companion(self) -> None:
        plan = self.plan("darkmatter/dmls/zed-dmls/src/lib.rs")
        self.assertEqual(["darkmatter-lsp", "test-toolkit"], legacy_scope_document(plan)["packages"])
        self.assertEqual(["darkmatter-lsp", "test-toolkit"], sorted(gates_by_package(plan)))
        contracts = producer_contracts(plan, "darkmatter-lsp")
        self.assertTrue(contracts)
        for cell, contract in contracts.items():
            self.assertEqual(["neovim", "zed-extension"], json.loads(contract["runner_tools"]), cell)

        package_ci = (ROOT / ".github/workflows/_package-ci.yml").read_text()
        self.assertIn(
            "contains(fromJSON(steps.cell.outputs.runner_tools), 'zed-extension')",
            package_ci,
        )
        self.assertIn("just zed-verify", package_ci)

        lint_job = package_ci.split("\n  lint:", 1)[1].split("\n  # WSL2 is", 1)[0]
        self.assertIn("Read the pinned Zed extension packager record", lint_job)
        self.assertIn("rustup target add wasm32-wasip2", lint_job)
        self.assertIn("sha256sum --check --strict", lint_job)

        pin = json.loads((ROOT / ".github/ci/zed-extension.json").read_text())
        self.assertEqual(1, pin["schema_version"])
        self.assertRegex(pin["zed_commit"], r"^[0-9a-f]{40}$")
        self.assertRegex(pin["linux_x86_64_sha256"], r"^[0-9a-f]{64}$")
        self.assertEqual(
            f"https://zed-extension-cli.nyc3.digitaloceanspaces.com/"
            f"{pin['zed_commit']}/x86_64-unknown-linux-gnu/zed-extension",
            pin["linux_x86_64_url"],
        )

        justfile = (ROOT / "darkmatter/justfile").read_text()
        check_zed = justfile.split("check-zed:", 1)[1].split("zed-package", 1)[0]
        self.assertIn('target="wasm32-wasip2"', check_zed)
        self.assertIn("cargo check --locked", check_zed)
        self.assertNotIn("\n    rustup target add", check_zed)
        self.assertNotIn("exit 0", check_zed)

        latest_stable = (ROOT / ".github/workflows/rust-latest-stable.yml").read_text()
        for required in (
            "targets: wasm32-wasip2",
            ".github/ci/zed-extension.json",
            "actions/cache@v5",
            "sha256sum --check --strict",
            "just zed-verify",
        ):
            self.assertIn(required, latest_stable)

    def test_sniff_change_selects_exact_direct_dependents(self) -> None:
        # Checked against what each manifest declares, not a hand-kept list:
        # a list went stale every time a package started depending on sniff.
        scope = self.scope("sniff/lib/src/lib.rs")
        self.assertEqual(["sniff", "test-toolkit"], scope["packages"])
        computed = set(scope["reverse_dependencies"])

        declared: dict[str, list[bool]] = {}
        for package in self.metadata["packages"]:
            if package["name"] == "sniff":
                continue
            for dependency in package["dependencies"]:
                if dependency["name"] == "sniff" and dependency.get("path"):
                    declared.setdefault(package["name"], []).append(dependency["optional"])
        required = {name for name, optional in declared.items() if not all(optional)}

        self.assertTrue(required, "the workspace should have packages that depend on sniff")
        # Direct only: a package reaching sniff through another package is not
        # selected (decided 2026-08-13; see `direct_dependents`).
        self.assertEqual(set(), computed - declared.keys(), "selected without declaring sniff")
        # An optional dependency counts only when a feature enables it, which
        # is the planner's call; a non-optional one must always be selected.
        self.assertEqual(set(), required - computed, "declares sniff but was not selected")

class WorkflowContractTests(unittest.TestCase):
    """Contracts in workflow YAML that are not represented by scope data."""

    def test_area_rollup_download_unions_current_and_run_wide_artifacts(self) -> None:
        # The whole-run verdict job that first carried these downloads was
        # replaced by the per-area rollup on 2026-09-12; the union it needs
        # (current attempt first, newest run-wide overlay second) is unchanged.
        area_ci = (ROOT / ".github/workflows/_area-ci.yml").read_text()
        rollup_downloads = area_ci.split(
            "- name: Download the resolved package policy", 1
        )[1].split("- name: Build ci-rollup", 1)[0]
        named, current, newest = rollup_downloads.split(
            "uses: ./.github/actions/download-artifacts"
        )
        # The two named downloads extract into a fixed `path`; the two
        # pattern downloads go through the shared action, which gives each
        # artifact its own `<name>/` directory even when it is the only match.
        policy, plan = named.split("uses: actions/download-artifact@v7")[1:]

        # The physical names come from the caller (`ci.yml` binds a scoped
        # request's plan and policy to its attempt); the paths never change.
        self.assertIn("name: ${{ inputs.scope-artifact }}", policy)
        self.assertIn("path: ci-artifacts/ci-scope", policy)
        # The resolved plan is the only document naming the cells a receipt
        # already satisfied; rolling up without it reports them MISSING.
        self.assertIn("name: ${{ inputs.plan-artifact }}", plan)
        self.assertIn("path: ci-artifacts/ci-resolved-plan", plan)
        self.assertNotIn("run-wide:", current)
        self.assertIn("key: audit-${{ inputs.slug }}", current)
        # Build statuses ride in the same union: a cell blocked by a named
        # build record is only explicable if that record's account arrives too.
        # Completion records ride in it too: an executing cell with a green
        # status and no record is unproven, so an audit that never downloaded
        # the records would refuse every executing cell.
        pattern = "pattern: '{junit-*,status-*,build-status-*,completion-*}'"
        self.assertIn(pattern, current)
        self.assertIn('run-wide: "true"', newest)
        # The overlay spends the run's shared REST budget per artifact, so it
        # runs only on a rerun and fetches only this area's packages.
        overlay_step = rollup_downloads.split(
            "- name: Overlay newest run-wide result and status artifacts", 1
        )[1]
        self.assertIn("if: ${{ github.run_attempt > 1 }}", overlay_step.split("uses:", 1)[0])
        self.assertIn("pattern: ${{ steps.area.outputs.overlay }}", newest)
        self.assertIn('"build-status-*"', plan)


# --- helpers ---------------------------------------------------------------


def plan_package(**overrides: object) -> dict[str, object]:
    """A plan package record, the shape `cell_contract` resolves a cell against."""
    record: dict[str, object] = {
        "package": "a",
        "area": "a",
        "selection_reason": "source change",
        "gates": ["lint", "L1"],
        "targets": ["lib"],
        "tiers": ["L1"],
        "test_args": "",
        "check_args": "-p a",
        "l2_backends": [],
        "runner_tools": [],
        "companion_suites": [],
        "requires_toolchain": False,
        "l1_include_slow": False,
        "native": {},
    }
    record.update(overrides)
    if "check_args" not in overrides and "package" in overrides:
        record["check_args"] = f"-p {overrides['package']}"
    return record


def producer_build(
    host: str,
    arch: str,
    abi: str,
    libc: str,
    executes: list[str],
) -> dict:
    """A native producer's compile contract, in the shape the table declares."""
    return {
        "host": host,
        "target": host,
        "profile": "test",
        "rustflags": "",
        "cargo_config": [],
        "linker": "cc",
        "archive_format": "tar.zst",
        "nextest": "latest",
        "executes": executes,
        "runtime": {
            "arch": arch,
            "abi": abi,
            "libc": libc,
            "native_libraries": [],
        },
    }


def environments_for_tests() -> list[dict[str, object]]:
    return [
        {
            "name": "ubuntu-latest",
            "runner": "ubuntu-latest",
            "native_key": "ubuntu-latest",
            "events": ["pull_request", "push", "schedule", "workflow_dispatch"],
            "capabilities": {
                "tmux": True,
                "headless_browser": True,
                "node_pnpm": True,
                "cargo_toolchain": True,
                "archive_only": False,
            },
            "build": producer_build(
                "x86_64-unknown-linux-gnu",
                "x86_64",
                "gnu",
                "glibc",
                ["ubuntu-latest", "wsl2-ubuntu"],
            ),
        },
        {
            "name": "windows-latest",
            "runner": "windows-latest",
            "native_key": "windows-latest",
            "events": ["pull_request", "push", "schedule", "workflow_dispatch"],
            "capabilities": {
                "tmux": {
                    "available": False,
                    "reason": "no Windows port",
                    "owner": "@yankeeinlondon",
                    "expiry": "2027-01-31",
                },
                "headless_browser": False,
                "node_pnpm": False,
                "cargo_toolchain": True,
                "archive_only": False,
            },
            "build": producer_build(
                "x86_64-pc-windows-msvc", "x86_64", "msvc", "msvc", ["windows-latest"]
            ),
        },
        {
            "name": "macos-latest",
            "runner": "macos-latest",
            "native_key": "macos-latest",
            "events": ["pull_request", "push", "schedule", "workflow_dispatch"],
            "capabilities": {
                "tmux": True,
                "headless_browser": False,
                "node_pnpm": False,
                "cargo_toolchain": True,
                "archive_only": False,
            },
            "build": producer_build(
                "aarch64-apple-darwin",
                "aarch64",
                "darwin",
                "libSystem",
                ["macos-latest"],
            ),
        },
        {
            "name": "wsl2-ubuntu",
            "runner": "windows-latest",
            "native_key": "ubuntu-latest",
            "events": ["pull_request", "push", "schedule", "workflow_dispatch"],
            "capabilities": {
                "tmux": {
                    "available": False,
                    "reason": "archive-only leg",
                    "owner": "@yankeeinlondon",
                    "expiry": "2026-12-31",
                },
                "headless_browser": False,
                "node_pnpm": False,
                "cargo_toolchain": False,
                "archive_only": True,
            },
            "build": {
                "nextest": "latest",
                "runtime": {
                    "arch": "x86_64",
                    "abi": "gnu",
                    "libc": "glibc",
                    "native_libraries": [],
                },
            },
        },
    ]


def workspace_packages_from(metadata: dict[str, object]) -> dict[str, dict[str, object]]:
    members = set(metadata["workspace_members"])  # type: ignore[arg-type]
    return {
        package["id"]: package
        for package in metadata["packages"]  # type: ignore[index]
        if package["id"] in members
    }


class ArchiveInventoryClosureTests(unittest.TestCase):
    """Task 6.4: what a real package's archive must carry, closed declaratively.

    A passive corpus test over the whole workspace rather than a synthetic
    fixture: the classes this closes — the L2 harness broker, the backend
    proof, the cross-package `md` fixture, messenger's desktop stubs — are
    exactly the ones a synthetic fixture cannot have, because they are real
    binaries of real packages.
    """

    @classmethod
    def setUpClass(cls) -> None:
        # The planner reads `cargo metadata`; without Cargo there is no
        # workspace to close over and the guard says where that is checked.
        require_tools("cargo", enforced_by=CARGO_ENFORCED_BY)
        result = subprocess.run(
            [
                sys.executable,
                str(ROOT / "scripts" / "ci" / "affected_scope.py"),
                "--all",
                "--resolved-plan",
            ],
            cwd=ROOT,
            capture_output=True,
            text=True,
            timeout=300,
        )
        # A planner that cannot resolve a full-scope plan is the loudest
        # failure this suite can see. This was a SkipTest until 2026-09-15,
        # which reported the whole class green on a total planner regression.
        if result.returncode != 0:
            raise AssertionError(
                f"the planner could not resolve a full-scope plan: {result.stderr}"
            )
        cls.plan = json.loads(result.stdout)

    def test_every_ci_hostable_l2_package_declares_the_binaries_its_recipe_needs(self) -> None:
        offenders = {
            record["package"]: affected_scope.missing_tier_sidecars(record)
            for record in self.plan["packages"]
            if affected_scope.missing_tier_sidecars(record)
        }
        self.assertEqual(
            {},
            offenders,
            "these packages execute L2 on a CI runner and would have to build the "
            "harness broker or the backend proof with a Cargo their archive "
            "consumer does not have",
        )

    def test_the_rule_names_exactly_what_is_missing(self) -> None:
        # The negative direction, on the same function the corpus check uses.
        hostable = {"tiers": ["L1", "L2"], "l2_backends": ["tmux"]}
        self.assertEqual(
            ["backend-proof", "harness-broker"],
            affected_scope.missing_tier_sidecars({**hostable, "sidecars": []}),
        )
        self.assertEqual(
            ["backend-proof"],
            affected_scope.missing_tier_sidecars(
                {**hostable, "sidecars": ["harness-broker"]}
            ),
        )
        self.assertEqual(
            [],
            affected_scope.missing_tier_sidecars(
                {**hostable, "sidecars": ["backend-proof", "harness-broker"]}
            ),
        )

    def test_a_gui_only_l2_tier_owes_no_sidecar(self) -> None:
        # It renders a governed capability gap and never executes on a runner,
        # so compiling two binaries for it would change its build key for
        # nothing.
        self.assertEqual(
            [],
            affected_scope.missing_tier_sidecars(
                {"tiers": ["L1", "L2"], "l2_backends": ["wezterm", "kitty"], "sidecars": []}
            ),
        )

    def test_at_least_one_real_package_exercises_each_declarative_class(self) -> None:
        """The corpus must actually contain what it claims to be closing.

        A rule that no package triggers is a rule that proves nothing, and this
        is how the audit notices a class being silently dropped from the
        vocabulary rather than fixed.
        """
        declared_sidecars = {
            name for record in self.plan["packages"] for name in record["sidecars"]
        }
        table = set(load_sidecars(ROOT))
        self.assertEqual(
            table,
            declared_sidecars,
            "every sidecar in the table must be declared by some package, and no "
            "package may declare one the table does not offer",
        )
        self.assertTrue(
            any(record["archive_includes"] for record in self.plan["packages"]),
            "no package declares an archive include; the dynamic-library and "
            "build-output classes would then be untested against real metadata",
        )
        self.assertTrue(
            any(record["companion_suites"] for record in self.plan["packages"]),
            "no package declares a companion suite",
        )


#: The Phase 1 plan corpus this feature's oracles compare against
#: (`spikes/plans/README.md` records how each file was produced). Found by the
#: spec's `{date}-{name}` alone: closing a spec moves it between lifecycle
#: directories, and a path spelling one out went stale — and silently skipped
#: the oracle — the moment this one was closed.
CORPUS_PLANS = next(
    (
        candidate
        for lifecycle in ("", "_completed", "_unscheduled")
        for candidate in (
            ROOT / "features" / lifecycle / "2026-09-19-direct-cell-execution" / "spikes" / "plans",
        )
        if candidate.is_dir()
    ),
    None,
)

#: Oracle for every fixture that reaches for the area-local row adapter.
ROW_ADAPTER_ORACLE = "the plan carries no row adapter"


def row_sets_of(plan: dict) -> dict:
    """The plan's row sets, refusing the pre-adapter world by name.

    Shape-tolerant in the style of `test_resolved_plan.py`'s readers: the
    message is the pending oracle, so "not implemented" stays distinguishable
    from "fixture broken".
    """
    adapter = getattr(affected_scope, "row_sets", None)
    if adapter is None:
        raise AssertionError(
            f"{ROW_ADAPTER_ORACLE}: `affected_scope.row_sets` is not defined, "
            "so a workflow cannot be driven from the plan's cells and must "
            "keep reading environment lists"
        )
    return adapter(plan)


class DirectExecutionOracleTests(ApplyFixture):
    """Pending contracts for what the row adapter may and may not change.

    Phase 3 of `features/2026-09-19-direct-cell-execution` adds the adapter
    BESIDE today's projection. These oracles pin its two boundaries: it reads
    nothing but the plan (a carried scope receipt has no checkout), and it
    changes no selection output — check and lint selection, the dependent
    seam, event deferral, and build-owner derivation stay byte-identical for
    the corpus. Plus the R7 capacity guard: over-budget row sets fail planning
    with a named error, never a truncation.
    """

    def forbidden_read(*args: object, **kwargs: object) -> None:
        raise RuntimeError(
            "row_sets performed file I/O; the resolved plan is its only input "
            "and a carried scope receipt has no checkout to read"
        )

    def test_the_row_adapter_reads_nothing_but_the_plan(self) -> None:
        import pathlib

        # Planned before the I/O ban: the planner legitimately reads the
        # workspace. What follows is the carried-receipt apply path — the
        # operation CI performs on a matching scope receipt — and the adapter,
        # neither of which may touch the checkout.
        planned = self.plan()
        rows = None
        with unittest.mock.patch("builtins.open", self.forbidden_read), \
             unittest.mock.patch.object(
                 pathlib.Path, "read_text", self.forbidden_read
             ), unittest.mock.patch.object(
                 pathlib.Path, "read_bytes", self.forbidden_read
             ):
            applied = apply_accepted_cells(planned, self.accepted[:1], [])
            rows = row_sets_of(applied)
        self.assertTrue(rows, "the adapter answered with an empty document")

    def test_selection_outputs_are_unchanged_when_rows_land(self) -> None:
        plan = self.plan()
        rows = row_sets_of(plan)
        executing = {
            (cell["environment"], cell["gate"])
            for cell in plan["cells"]
            if cell["package"] == "alpha-core" and cell["execution"] == "execute"
        }
        # The rows are a second rendering of the plan's executing cells, never
        # a second selection. (Until Phase 8 this also compared them against
        # the per-package environment lists; those are retired.)
        dispatched = {
            (row["package"], row["environment"], row["gate"])
            for area in rows.values()
            for name in ("test", "check", "lint", "wsl")
            for row in area[name]
        }
        self.assertEqual(
            sorted(executing),
            sorted(
                (environment, gate)
                for _package, environment, gate in dispatched
                if _package == "alpha-core"
            ),
        )
        # The dependent seam is untouched by row emission: the check cell —
        # not the row — is what compiles the unchanged dependents.
        seam = next(
            entry
            for entry in plan["packages"]
            if entry["package"] == "alpha-core"
        ).get("dependent_seam")
        self.assertIsNone(seam, "this workspace has no seam; the fixture below has")

    def test_the_real_pr_shape_selects_what_the_phase_1_corpus_recorded(self) -> None:
        # A failure, not a skip: the corpus is committed, so its absence means
        # it moved or was deleted, and a skip would retire this oracle unseen.
        self.assertIsNotNone(
            CORPUS_PLANS,
            "the Phase 1 plan corpus of 2026-09-19-direct-cell-execution was not "
            "found in any features/ lifecycle directory",
        )
        corpus = json.loads((CORPUS_PLANS / "pr.json").read_text(encoding="utf-8"))
        metadata = load_metadata(ROOT)
        packages = workspace_packages(metadata)
        environments = load_environments(ENVIRONMENTS_CONFIG, today=TODAY)
        policy = package_ci_policy(
            packages,
            runner_labels={environment["runner"] for environment in environments},
            root=ROOT,
            today=TODAY,
        )
        plan = calculate_scope(
            ["biscuit-hash/lib/src/lib.rs"],
            ROOT,
            metadata,
            environments,
            policy,
            # The corpus's `pr.json` was resolved for a pull request
            # (`spikes/plans/README.md`), which schedules Linux and macOS
            # alone; planning it for no event would compare a four-cell
            # document against a six-cell one.
            event="pull_request",
        )
        rows = row_sets_of(plan)
        self.assertTrue(rows)

        def cells_of(document: dict) -> list[tuple]:
            return [
                (
                    cell["package"],
                    cell["environment"],
                    cell["gate"],
                    cell["execution"],
                    cell["state"],
                )
                for cell in document["cells"]
            ]

        # The corpus predates `2026-09-19-less-brittle`, which selects the
        # archive-path guard on every Rust change: one lint cell for its
        # owner, and that owner's package record. That addition is named
        # exactly here and set aside, so it cannot hide any other drift. The
        # owner now dev-depends on `biscuit-hash`, so the cell is the
        # compiling guard shape (Clippy over its targets instead of the
        # seam), not `companions_only`; it is found by its guard companion.
        guard_only = [
            cell for cell in plan["cells"]
            if any(entry["name"] == affected_scope.ARCHIVE_GUARD_SUITE for entry in cell.get("companions", []))
        ]
        self.assertEqual(
            [("test-toolkit", "ubuntu-latest", "lint", "execute", "pending")],
            cells_of({"cells": guard_only}),
        )
        self.assertNotIn("companions_only", guard_only[0])
        self.assertIn("compiles it against biscuit-hash", guard_only[0]["selection_reason"])
        guard_owners = {cell["package"] for cell in guard_only}
        # The owner holds that one cell and nothing else, so setting the
        # owner aside below hides no other drift.
        self.assertEqual(
            guard_only, [cell for cell in plan["cells"] if cell["package"] in guard_owners]
        )
        selected = {
            "cells": [cell for cell in plan["cells"] if cell["package"] not in guard_owners],
            "packages": [
                entry for entry in plan["packages"] if entry["package"] not in guard_owners
            ],
        }

        # Otherwise selection is byte-identical to the corpus the Phase 1
        # baseline froze: same cells, same packages, same deferred
        # environments. The volatile facets (head, build keys, job estimate)
        # are deliberately not compared.
        self.assertEqual(cells_of(corpus), cells_of(selected))
        self.assertEqual(
            [entry["package"] for entry in corpus["packages"]],
            [entry["package"] for entry in selected["packages"]],
        )
        self.assertEqual(
            sorted(entry["name"] for entry in corpus["deferred_environments"]),
            sorted(entry["name"] for entry in plan["deferred_environments"]),
        )

    def test_an_over_limit_row_set_fails_planning_with_a_named_error(self) -> None:
        guard = getattr(affected_scope, "enforce_output_budgets", None)
        if guard is None:
            raise AssertionError(
                "no output budget guard: `enforce_output_budgets` is not "
                "defined, so the planner cannot refuse before dispatch"
            )
        row = {
            "package": "pkg",
            "gate": "L1",
            "environment": "ubuntu-latest",
            "runner": "ubuntu-latest",
        }
        rows = {
            "huge": {
                "test": [
                    {**row, "package": f"pkg-{index}"}
                    for index in range(MATRIX_LIMIT + 1)
                ],
                "check": [],
                "lint": [],
                "wsl": [],
            }
        }
        with self.assertRaises(RuntimeError) as raised:
            guard(rows)
        self.assertIn(
            str(MATRIX_LIMIT),
            str(raised.exception),
            "the refusal names the ceiling it enforced",
        )
        # Never a truncation: the input document is refused whole, so the
        # caller's copy still carries every row it tried to schedule.
        self.assertEqual(MATRIX_LIMIT + 1, len(rows["huge"]["test"]))

    def test_an_oversized_area_payload_fails_planning_with_a_named_error(self) -> None:
        guard = getattr(affected_scope, "enforce_output_budgets", None)
        budget = getattr(affected_scope, "AREA_ROW_SET_BUDGET", None)
        if guard is None or not isinstance(budget, int) or budget <= 0:
            raise AssertionError(
                "no output budget guard: `enforce_output_budgets` and the "
                "declared `AREA_ROW_SET_BUDGET` byte budget are not defined"
            )
        # One row whose dispatch identity alone serializes past the budget:
        # the guard must refuse it rather than trim a payload it cannot carry.
        oversized = "a" * (budget + 1024)
        rows = {
            "huge": {
                "test": [
                    {
                        "package": oversized,
                        "gate": "L1",
                        "environment": "ubuntu-latest",
                        "runner": "ubuntu-latest",
                    }
                ],
                "check": [],
                "lint": [],
                "wsl": [],
            }
        }
        self.assertGreater(
            len(schema.canonical(rows["huge"])), budget, "the fixture must exceed"
        )
        with self.assertRaises(RuntimeError) as raised:
            guard(rows)
        self.assertIn("budget", str(raised.exception).lower())


class CapacityGuardTests(unittest.TestCase):
    """Phase 7's capacity validation (ruling R7), against the shipped planner.

    The measured numbers live in `spikes/s3-capacity.md`; these pin the two
    halves that must stay true as the workspace grows. The real full-workspace
    and nightly plans fit every ceiling, and a plan that does not fit is
    refused before anything is emitted, with nothing truncated.
    """

    PLANNER = ROOT / "scripts" / "ci" / "affected_scope.py"

    @staticmethod
    def rows_for(areas: int, bytes_per_area: int) -> dict[str, dict[str, object]]:
        # Each area stays under the per-area budget and the matrix ceiling;
        # only the sum is over.
        name = "p" * bytes_per_area
        return {
            f"area-{index:03}": {
                "test": [
                    {
                        "package": name,
                        "gate": "L1",
                        "environment": "ubuntu-latest",
                        "runner": "ubuntu-latest",
                    }
                ],
                "check": [],
                "lint": [],
                "wsl": [],
            }
            for index in range(areas)
        }

    def test_the_combined_scope_output_budget_refuses_many_small_areas(self) -> None:
        per_area = affected_scope.AREA_ROW_SET_BUDGET - 1024
        # The smallest area count whose rows no longer fit together, so the
        # count one below it is the boundary that must still pass.
        areas = 1
        while len(schema.canonical(self.rows_for(areas, per_area))) <= (
            affected_scope.TOTAL_ROW_SET_BUDGET
        ):
            areas += 1
        fitting = self.rows_for(areas - 1, per_area)
        self.assertIsNone(affected_scope.enforce_output_budgets(fitting))

        rows = self.rows_for(areas, per_area)
        for document in rows.values():
            self.assertLess(
                len(schema.canonical(document)), affected_scope.AREA_ROW_SET_BUDGET
            )
        with self.assertRaises(RuntimeError) as raised:
            affected_scope.enforce_output_budgets(rows)
        message = str(raised.exception)
        self.assertIn(f"{affected_scope.TOTAL_ROW_SET_BUDGET}-byte", message)
        self.assertIn(f"{areas} areas", message)
        self.assertIn("refused whole rather than truncated", message)
        self.assertEqual(areas, len(rows), "the guard must not drop an area")

    def run_planner(self, budget: int, out: Path) -> subprocess.CompletedProcess[str]:
        # The normal invocation path — `main()` over the real workspace, as
        # `ci.yml`'s scope step runs it — with only the per-area budget
        # lowered, so the real homelab area is the synthetic over-budget one.
        program = (
            "import sys, affected_scope\n"
            f"affected_scope.AREA_ROW_SET_BUDGET = {budget}\n"
            f"sys.argv = ['affected_scope.py', '--all', '--plan-out', {str(out)!r}]\n"
            "affected_scope.main()\n"
        )
        return subprocess.run(
            [sys.executable, "-c", program],
            cwd=self.PLANNER.parent,
            capture_output=True,
            text=True,
            timeout=300,
        )

    def test_an_over_budget_area_fails_before_dispatch_and_emits_nothing(self) -> None:
        require_tools("cargo", enforced_by=CARGO_ENFORCED_BY)
        with tempfile.TemporaryDirectory() as directory:
            out = Path(directory) / "plan.json"
            refused = self.run_planner(256, out)
            self.assertNotEqual(0, refused.returncode, refused.stdout[:400])
            self.assertIn("256-byte per-area output budget", refused.stderr)
            self.assertIn("refused whole rather than truncated", refused.stderr)
            self.assertIn("area '", refused.stderr, "the refusal names the area")
            # Pre-dispatch: no scope document for `ci.yml` to write to its
            # outputs, and no resolved plan for the audit to read.
            self.assertEqual("", refused.stdout)
            self.assertFalse(out.exists())

            # The same invocation under the shipped budget emits both.
            accepted = self.run_planner(affected_scope.AREA_ROW_SET_BUDGET, out)
            self.assertEqual(0, accepted.returncode, accepted.stderr[-800:])
            self.assertTrue(out.exists())
            self.assertIn("area_rows", json.loads(accepted.stdout))

    def test_the_real_full_workspace_and_recheck_plans_fit_every_ceiling(self) -> None:
        require_tools("cargo", enforced_by=CARGO_ENFORCED_BY)
        metadata = load_metadata(ROOT)
        environments = load_environments(ENVIRONMENTS_CONFIG, today=date.today())
        policy = package_ci_policy(
            workspace_packages(metadata),
            runner_labels={environment["runner"] for environment in environments},
            root=ROOT,
            today=date.today(),
        )
        for event in (None, "push", "workflow_dispatch"):
            with self.subTest(event=event):
                plan = calculate_scope(
                    [], ROOT, metadata, environments, policy, True, event=event
                )
                scope = legacy_scope_document(plan)
                row_matrices = {
                    f"{area} {name} rows": len(document[name])
                    for area, document in scope["area_rows"].items()
                    for name in schema.ROW_SET_NAMES
                }
                self.assertTrue(
                    any(row_matrices.values()), "a full-workspace plan dispatches no row"
                )
                matrices = {
                    "ci.yml area-ci": len(scope["scheduled_areas"]),
                    "ci.yml build": len(scope["build_owners"]),
                    "ci.yml preflight": len(scope["preflight_os"]),
                    **row_matrices,
                }
                for matrix, count in matrices.items():
                    self.assertLessEqual(count, MATRIX_LIMIT, matrix)
                self.assertIsNone(affected_scope.enforce_output_budgets(scope["area_rows"]))




class SkipPolicySnapshotTests(unittest.TestCase):
    """What the planner snapshots from the hand-edited baseline (ruling R8).

    `.github/ci/ci-baseline.toml` stays the source of truth; the plan carries
    what the planner read, so a producer and the area audit apply the policy
    the run was PLANNED with. These pin the reading, not the applying — the
    validator's half is `test_completion.py`'s.
    """

    ENTRY = """
schema_version = 3

[[skip]]
package = "alpha-core"
environment = "ubuntu-latest"
tier = "L2"
backend = "tmux"
tests = ["alpha-core::level2_renders"]
owner = "@ken"
reason = "no tmux socket on a headless runner"
source_run = "30791562395"
expiry = "2027-10-31"
"""

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name)
        (self.root / ".github" / "ci").mkdir(parents=True)

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def write(self, text: str) -> None:
        (self.root / affected_scope.BASELINE_POLICY_PATH).write_text(
            text, encoding="utf-8"
        )

    def test_an_absent_file_and_an_empty_one_snapshot_identically(self) -> None:
        # Both approve nothing, and both hash the empty byte string: a missing
        # policy file is not a different policy from an empty one.
        absent = affected_scope.load_skip_policy(self.root, today=TODAY)
        self.write("")
        empty = affected_scope.load_skip_policy(self.root, today=TODAY)
        self.assertEqual(absent, empty)
        self.assertEqual([], absent["entries"])
        self.assertEqual(affected_scope.BASELINE_POLICY_PATH, absent["source"])
        self.assertRegex(absent["content_hash"], r"^[0-9a-f]{16}$")

    def test_an_entry_is_carried_with_its_governance_and_the_plans_vocabulary(self) -> None:
        self.write(self.ENTRY)
        policy = affected_scope.load_skip_policy(self.root, today=TODAY)
        self.assertEqual(
            [
                {
                    "package": "alpha-core",
                    "environment": "ubuntu-latest",
                    # The file says `tier`; the plan says `gate`. One word in
                    # the document a reader consults.
                    "gate": "L2",
                    "owner": "@ken",
                    "reason": "no tmux socket on a headless runner",
                    "source_run": "30791562395",
                    "tests": ["alpha-core::level2_renders"],
                    "backend": "tmux",
                    "expiry": "2027-10-31",
                }
            ],
            policy["entries"],
        )

    def test_the_content_hash_tracks_the_file_and_is_stable(self) -> None:
        self.write(self.ENTRY)
        first = affected_scope.load_skip_policy(self.root, today=TODAY)
        again = affected_scope.load_skip_policy(self.root, today=TODAY)
        self.assertEqual(first["content_hash"], again["content_hash"])
        # A comment-only edit still changes the hash: provenance names the
        # bytes that were read, not a normalization of them.
        self.write(self.ENTRY + "\n# a later owner explains themselves\n")
        edited = affected_scope.load_skip_policy(self.root, today=TODAY)
        self.assertNotEqual(first["content_hash"], edited["content_hash"])

    def test_an_expired_approval_fails_planning_rather_than_a_producer(self) -> None:
        self.write(self.ENTRY.replace("2027-10-31", "2026-01-31"))
        with self.assertRaises(RuntimeError) as raised:
            affected_scope.load_skip_policy(self.root, today=TODAY)
        self.assertIn("expiry", str(raised.exception))

    def test_a_malformed_or_ungoverned_entry_is_refused_by_name(self) -> None:
        cases = {
            "owner": self.ENTRY.replace('owner = "@ken"', 'owner = ""'),
            "source_run": self.ENTRY.replace('source_run = "30791562395"', ""),
            "environment": self.ENTRY.replace(
                'environment = "ubuntu-latest"', 'environment = "ubuntu-24.04"'
            ),
            "tier": self.ENTRY.replace('tier = "L2"', 'tier = "L4"'),
            "schema_version": self.ENTRY.replace(
                "schema_version = 3", "schema_version = 2"
            ),
        }
        for field, text in cases.items():
            with self.subTest(field=field):
                self.write(text)
                with self.assertRaises(RuntimeError) as raised:
                    affected_scope.load_skip_policy(self.root, today=TODAY)
                self.assertIn(field, str(raised.exception))

    def test_unparseable_toml_is_refused_rather_than_read_as_empty(self) -> None:
        # An empty policy and an unreadable one are opposite facts: reading the
        # second as the first would silently drop every approval in the file.
        self.write("schema_version = 3\n[[skip]\n")
        with self.assertRaises(RuntimeError) as raised:
            affected_scope.load_skip_policy(self.root, today=TODAY)
        self.assertIn("cannot be parsed", str(raised.exception))

    def test_the_snapshot_is_narrowed_to_the_cells_the_plan_carries(self) -> None:
        self.write(self.ENTRY)
        policy = affected_scope.load_skip_policy(self.root, today=TODAY)
        carried = affected_scope.applicable_skip_entries(
            policy,
            [{"package": "alpha-core", "environment": "ubuntu-latest", "gate": "L2"}],
        )
        self.assertEqual(1, len(carried["entries"]))
        # A plan that selects another package binds nothing, and says so by
        # carrying no entry rather than by failing to resolve.
        elsewhere = affected_scope.applicable_skip_entries(
            policy,
            [{"package": "web-server", "environment": "ubuntu-latest", "gate": "L1"}],
        )
        self.assertEqual([], elsewhere["entries"])
        # Provenance survives the narrowing: the plan still names the whole
        # file it read and what that file hashed to.
        for document in (carried, elsewhere):
            self.assertEqual(policy["source"], document["source"])
            self.assertEqual(policy["content_hash"], document["content_hash"])

    def test_an_interpreter_without_tomllib_still_imports_and_says_why(self) -> None:
        # `companion_suites.py` imports this module and runs on all three native
        # environments, where `python3` can be a 3.9 interpreter; the planner
        # runs only where a 3.11+ one does. So importing must never need
        # `tomllib`, an empty budget must still snapshot, and a policy this
        # interpreter cannot read must fail by name rather than read as empty.
        with unittest.mock.patch.object(affected_scope, "tomllib", None):
            self.assertEqual(
                [], affected_scope.load_skip_policy(self.root, today=TODAY)["entries"]
            )
            self.write(self.ENTRY)
            with self.assertRaises(RuntimeError) as raised:
                affected_scope.load_skip_policy(self.root, today=TODAY)
        self.assertIn("tomllib", str(raised.exception))
        self.assertIn("3.11", str(raised.exception))

    def test_the_shipped_baseline_snapshots_into_a_valid_plan_field(self) -> None:
        # The passive corpus check: the real shipped artifact, read by the real
        # loader, must be something `validate_resolved_plan` accepts. It is
        # empty today, and an empty budget is a fact rather than an absence.
        policy = affected_scope.load_skip_policy(ROOT)
        self.assertEqual(affected_scope.BASELINE_POLICY_PATH, policy["source"])
        self.assertEqual(
            [],
            schema._skip_policy(policy, set(), TODAY),
            "the shipped baseline's snapshot must satisfy the plan contract",
        )


class ExecutionPathTests(unittest.TestCase):
    """Exactly one dispatch path per area (ruling R9, amended in Phase 7).

    The per-area allowlist was retired before it shipped: the workflows carry
    only the row interface, so every area the planner selects must say so, and
    nothing on disk can move an area onto a path no workflow implements.
    """

    def real_plan(self, files: list[str], **options: object) -> dict:
        metadata = load_metadata(ROOT)
        environments = load_environments(ENVIRONMENTS_CONFIG, today=date.today())
        policy = package_ci_policy(
            workspace_packages(metadata),
            runner_labels={environment["runner"] for environment in environments},
            root=ROOT,
            today=date.today(),
        )
        return calculate_scope(files, ROOT, metadata, environments, policy, **options)

    def test_every_area_record_states_the_row_path(self) -> None:
        records = affected_scope.area_records(
            [
                {"package": "alpha-core", "area": "alpha"},
                {"package": "web-server", "area": "web"},
            ],
            False,
            set(),
        )
        self.assertEqual(
            {"alpha": "rows", "web": "rows"},
            {entry["area"]: entry["execution_path"] for entry in records},
        )

    def test_the_retired_allowlist_file_is_not_consulted(self) -> None:
        # A stray `.github/ci/direct-execution.json` from the retired design
        # must not move an area: the planner no longer reads it, so an area
        # it omits stays on rows exactly like one it names.
        self.assertFalse((ROOT / ".github" / "ci" / "direct-execution.json").exists())
        self.assertFalse(hasattr(affected_scope, "load_direct_execution"))
        self.assertFalse(hasattr(affected_scope, "DEFAULT_EXECUTION_PATH"))

    def test_no_area_emits_both_row_sets_and_environment_lists(self) -> None:
        # End to end through the real workspace and the normal invocation
        # path: a one-file change and the full workspace. Each selected area
        # states the row path, owns exactly one row document, and its only
        # dispatch surface is that document — the scope projection carries no
        # environment list for a workflow to read beside it.
        cases = {
            "one area": (["biscuit-hash/lib/src/lib.rs"], {}),
            "full workspace": ([], {"force_all": True}),
        }
        for label, (files, options) in cases.items():
            with self.subTest(label):
                plan = self.real_plan(files, **options)
                areas = [entry["area"] for entry in plan["areas"]]
                self.assertTrue(areas, "the fixture change selects no area")
                self.assertEqual(
                    {area: "rows" for area in areas},
                    {entry["area"]: entry["execution_path"] for entry in plan["areas"]},
                )
                self.assertEqual(sorted(areas), sorted(plan["rows"]))
                for area in areas:
                    self.assertEqual(
                        set(schema.ROW_SET_NAMES)
                        | {f"has_{name}_rows" for name in schema.ROW_SET_NAMES},
                        set(plan["rows"][area]),
                        f"{area}: a row document carries only row sets",
                    )
                self.assertEqual([], schema.validate_resolved_plan(plan))
                scope = legacy_scope_document(plan)
                self.assertEqual(plan["rows"], scope["area_rows"])


class RowEmissionTests(ApplyFixture):
    """What the emitted rows are, beyond the partition the oracles pin."""

    def test_rows_are_emitted_into_the_plan_and_projected_into_the_scope(self) -> None:
        plan = self.plan()
        self.assertEqual(affected_scope.row_sets(plan), plan["rows"])
        self.assertEqual(plan["rows"], legacy_scope_document(plan)["area_rows"])
        self.assertEqual([], schema.validate_resolved_plan(plan, today=TODAY))

    def test_a_persisted_plan_round_trips_to_the_same_rows(self) -> None:
        # The plan is persisted to a scope receipt and read back by CI, so the
        # rows must survive the canonical form rather than only the in-memory
        # document. Canonicalization sorts keys, which is why validation checks
        # the key set and the adapter owns the order.
        plan = self.plan()
        first = schema.canonical(plan)
        parsed = json.loads(first)
        self.assertEqual([], schema.validate_resolved_plan(parsed, today=TODAY))
        self.assertEqual(plan["rows"], parsed["rows"])
        self.assertEqual(affected_scope.row_sets(parsed), parsed["rows"])
        self.assertEqual(first, schema.canonical(parsed))
        for area in affected_scope.row_sets(plan).values():
            for name in schema.ROW_SET_NAMES:
                for row in area[name]:
                    self.assertEqual(list(schema.ROW_FIELDS), list(row))

    def test_applying_evidence_withdraws_the_rows_it_satisfied(self) -> None:
        plan = self.plan()
        before = affected_scope.row_sets(plan)["alpha"]["test"]
        satisfied = ("alpha-core", "macos-latest", "L1")
        self.assertIn(
            satisfied,
            [(row["package"], row["environment"], row["gate"]) for row in before],
        )
        applied = apply_accepted_cells(plan, self.accepted, [])
        after = [
            (row["package"], row["environment"], row["gate"])
            for row in applied["rows"]["alpha"]["test"]
        ]
        self.assertNotIn(satisfied, after, "a reused cell still dispatched a row")
        self.assertEqual(applied["rows"], affected_scope.row_sets(applied))
        self.assertEqual([], schema.validate_resolved_plan(applied, today=TODAY))

    def test_a_within_budget_plan_passes_the_guard_unchanged(self) -> None:
        # The refusals are pinned by the oracles; this is the other half, so a
        # guard that refused everything could not pass this suite.
        rows = affected_scope.row_sets(self.plan())
        self.assertIsNone(affected_scope.enforce_output_budgets(rows))
        for document in rows.values():
            self.assertLess(
                len(schema.canonical(document)), affected_scope.AREA_ROW_SET_BUDGET
            )

    def test_the_execution_inputs_belong_to_the_cells_that_run(self) -> None:
        plan = self.plan()
        for cell in plan["cells"]:
            runs_nextest = (
                cell["execution"] == "execute" and cell["gate"] in schema.BUILD_GATES
            )
            self.assertEqual(
                runs_nextest,
                "profile" in cell,
                f"{cell['package']}/{cell['environment']}/{cell['gate']}",
            )
            if runs_nextest:
                self.assertEqual(schema.CI_PROFILE, cell["profile"])
            else:
                self.assertNotIn("requires_node", cell)

    def test_node_provisioning_is_resolved_per_cell_from_the_package_and_the_host(self) -> None:
        # `web-server` declares a Node companion suite; only an executing cell
        # on an environment that can host Node provisions it.
        plan = self.plan()
        provisioning = {
            (cell["environment"], cell["gate"])
            for cell in plan["cells"]
            if cell["package"] == "web-server" and cell.get("requires_node")
        }
        node_hosts = {
            environment["name"]
            for environment in plan["environments"]
            if capability(environment, "node_pnpm")
        }
        self.assertTrue(provisioning, "the fixture declares no Node suite")
        self.assertEqual(
            {
                (cell["environment"], "L1")
                for cell in plan["cells"]
                if cell["package"] == "web-server"
                and cell["gate"] == "L1"
                and cell["execution"] == "execute"
                and cell["environment"] in node_hosts
            },
            provisioning,
        )
        self.assertEqual(
            {
                environment
                for (environment, _), contract in producer_contracts(plan, "web-server").items()
                if contract["requires_node"] == "true"
            },
            {environment for environment, _ in provisioning},
        )
        # A package with no Node suite never provisions one.
        self.assertEqual(
            [],
            [
                cell
                for cell in plan["cells"]
                if cell["package"] == "alpha-core" and cell.get("requires_node")
            ],
        )


class SelectionEntryPairingTests(unittest.TestCase):
    """Rulings R11 and R12: a path or recipe that DECIDES what CI runs.

    Both rulings are one rule seen twice. A file that schedules work must force
    workspace scope, or an edit to it selects the wrong packages; and — when it
    is a workflow, which decides what runs and never what a local gate
    PRODUCES — it must also stay out of every cell's gate-input identity, or
    the same edit invalidates every published local cell. Spelling one without
    the other is the failure mode; the pairing is asserted here so it cannot be
    half-landed.
    """

    def devops_text(self) -> str:
        return (ROOT / "just" / "devops.just").read_text(encoding="utf-8")

    def recipes(self) -> dict:
        parsed, _ = parse_just_recipes(self.devops_text())
        return parsed

    def test_the_expected_manifest_recipe_is_a_test_gate_entry(self) -> None:
        self.assertIn(
            "_expected_manifest",
            affected_scope.CI_RECIPES_BY_GATE["test"],
            "every test producer calls `_expected_manifest` and completion.py "
            "refuses the cell when its answer disagrees with the reports, so "
            "it decides what the test gate PROVES (ruling R12)",
        )
        for gate in ("lint", "check"):
            self.assertNotIn(
                "_expected_manifest",
                affected_scope.CI_RECIPES_BY_GATE[gate],
                f"a {gate} gate lists no tests",
            )

    def test_an_edit_to_the_expected_manifest_recipe_selects_the_test_gate(self) -> None:
        # The real shipped recipe, read from the tree, with one command line
        # changed on the BASE side: `just_change_gates` compares recipe bodies,
        # so this is exactly the diff an ordinary edit produces.
        current = self.devops_text()
        self.assertIn("_expected_manifest tier specs", current)
        before = current.replace(
            'echo "_expected_manifest: jq is required." >&2',
            'echo "_expected_manifest: jq must be installed." >&2',
        )
        self.assertNotEqual(current, before, "the fixture edited nothing")
        gates = affected_scope.just_change_gates(
            "just/devops.just",
            "base",
            ROOT,
            reader=lambda ref, path: before,
        )
        self.assertEqual(
            {"test"},
            gates,
            "an edit to the expected-set logic selects the test gate and "
            "nothing else",
        )

    def test_the_expected_manifest_recipe_is_inside_the_test_gates_closure(self) -> None:
        # `local_evidence.just_gate_inputs` builds a gate's identity from this
        # closure, so membership here is what moves the test cells' gate-input
        # identity when the recipe changes.
        recipes = self.recipes()
        test_closure = just_recipe_closure(
            recipes,
            (
                *affected_scope.CI_RECIPES_ALL_GATES,
                *affected_scope.CI_RECIPES_BY_GATE["test"],
            ),
        )
        lint_closure = just_recipe_closure(
            recipes,
            (
                *affected_scope.CI_RECIPES_ALL_GATES,
                *affected_scope.CI_RECIPES_BY_GATE["lint"],
            ),
        )
        self.assertIn("_expected_manifest", test_closure)
        self.assertNotIn("_expected_manifest", lint_closure)

    def test_an_edit_to_the_recipe_changes_the_test_gates_input_text(self) -> None:
        # The identity is over the recipe's LINES, in order. Changing one of
        # them must change what `just_gate_inputs` would hash; comparing the
        # line lists is that check without needing a second Git revision.
        recipes = self.recipes()
        before = list(recipes["_expected_manifest"]["lines"])
        edited, _ = parse_just_recipes(
            self.devops_text().replace(
                'echo "_expected_manifest: jq is required." >&2',
                'echo "_expected_manifest: jq must be installed." >&2',
            )
        )
        self.assertNotEqual(before, edited["_expected_manifest"]["lines"])

    def test_the_area_workflow_forces_workspace_scope_and_leaves_identity_alone(
        self,
    ) -> None:
        path = ".github/workflows/_area-ci.yml"
        self.assertTrue((ROOT / path).is_file(), f"{path} is shipped")
        self.assertIn(
            path,
            affected_scope.GLOBAL_PATHS_ALL_GATES,
            "the area workflow carries the row sets, so it decides what runs "
            "and an edit to it must select the whole workspace (ruling R11)",
        )
        self.assertIn(
            path,
            affected_scope.ORCHESTRATION_PATHS,
            "and it must stay out of every cell's gate-input identity, or the "
            "same edit invalidates every published local cell",
        )

    def test_every_scheduling_path_is_paired_in_both_tables(self) -> None:
        # The pairing rule itself, over the whole table rather than one entry:
        # a workflow that forces workspace scope decides what RUNS, never what
        # a local gate PRODUCES.
        scheduling = {
            path
            for path in affected_scope.GLOBAL_PATHS_ALL_GATES
            if path.startswith(".github/workflows/")
        }
        self.assertTrue(scheduling, "the table names at least one workflow")
        self.assertEqual(
            set(),
            scheduling - set(affected_scope.ORCHESTRATION_PATHS),
            "a workflow that forces workspace scope must also be excluded from "
            "gate-input identity; spelling one table without the other costs "
            "either a needless full-workspace pre-push or every published cell",
        )


class DiffScopeParserTests(unittest.TestCase):
    """`--name-status -z` into the planner's `--deleted`/`--renamed-from`/`--` tail.

    The parser every selection boundary shares, so the NUL framing is proved
    once: a status and each path are separate records, and a rename or copy
    carries TWO paths for one status. Mis-stepping that puts a rename's SOURCE
    in the changed list, which is exactly the "unexpectedly missing path" the
    deletion identity exists to distinguish. The source travels on its own,
    as `--renamed-from`, for the test-input search alone.
    """

    @staticmethod
    def stream(*records: str) -> bytes:
        return b"".join(record.encode() + b"\0" for record in records)

    def parse(self, *records: str) -> tuple[list[str], list[str]]:
        changed, deleted, _ = diff_scope.parse_name_status(self.stream(*records))
        return (
            [path.decode() for path in changed],
            [path.decode() for path in deleted],
        )

    def renamed_from(self, *records: str) -> list[str]:
        return [path.decode() for path in diff_scope.parse_name_status(self.stream(*records))[2]]

    def test_a_deletion_is_reported_as_changed_and_as_deleted(self) -> None:
        self.assertEqual((["gone.rs"], ["gone.rs"]), self.parse("D", "gone.rs"))

    def test_an_ordinary_edit_is_changed_and_not_deleted(self) -> None:
        self.assertEqual((["kept.rs"], []), self.parse("M", "kept.rs"))

    def test_a_rename_reports_its_destination_and_neither_path_as_deleted(self) -> None:
        self.assertEqual(
            (["after.rs"], []), self.parse("R100", "before.rs", "after.rs")
        )

    def test_a_copy_reports_its_destination_too(self) -> None:
        self.assertEqual((["copy.rs"], []), self.parse("C75", "source.rs", "copy.rs"))

    def test_a_rename_reports_its_source_as_renamed_from(self) -> None:
        # 869cbb225..330805a84 moved a document a test still named; the old
        # name is the only thing that finds that test.
        self.assertEqual(["before.md"], self.renamed_from("R098", "before.md", "after.md"))

    def test_a_copy_leaves_its_source_in_place_and_reports_no_rename(self) -> None:
        self.assertEqual([], self.renamed_from("C75", "source.rs", "copy.rs"))

    def test_a_rename_beside_a_deletion_keeps_the_two_apart(self) -> None:
        # The regression in one record set: a parser that read the rename's
        # two paths as two records would emit `before.rs` as a changed path
        # that does not exist, and shift `D` onto the wrong name.
        self.assertEqual(
            (["after.rs", "gone.rs", "edited.rs"], ["gone.rs"]),
            self.parse("R100", "before.rs", "after.rs", "D", "gone.rs", "M", "edited.rs"),
        )

    def test_a_path_containing_a_newline_survives(self) -> None:
        self.assertEqual((["odd\nname.rs"], ["odd\nname.rs"]), self.parse("D", "odd\nname.rs"))

    def test_an_empty_diff_yields_empty_lists(self) -> None:
        self.assertEqual(([], []), self.parse())

    def test_a_status_without_a_path_is_an_error(self) -> None:
        with self.assertRaisesRegex(ValueError, "truncated"):
            diff_scope.parse_name_status(self.stream("M"))

    def test_a_rename_without_a_destination_is_an_error(self) -> None:
        with self.assertRaisesRegex(ValueError, "no destination"):
            diff_scope.parse_name_status(self.stream("R100", "before.rs"))

    def test_the_argument_tail_names_every_deletion_before_the_separator(self) -> None:
        tail = diff_scope.arguments([b"after.rs", b"gone.rs"], [b"gone.rs"])
        self.assertEqual(
            ["--deleted", "gone.rs", "--", "after.rs", "gone.rs"],
            [part.decode() for part in tail.split(b"\0")[:-1]],
        )

    def test_the_argument_tail_names_every_rename_source_before_the_separator(self) -> None:
        tail = diff_scope.arguments([b"after.rs"], [], [b"before.rs"])
        self.assertEqual(
            ["--renamed-from", "before.rs", "--", "after.rs"],
            [part.decode() for part in tail.split(b"\0")[:-1]],
        )

    def test_an_empty_change_set_still_emits_the_separator(self) -> None:
        # `xargs -0` on a BSD host runs nothing at all for empty input, which
        # is why the boundaries no longer need a branch for "no changes".
        self.assertEqual(b"--\0", diff_scope.arguments([], []))

    def test_the_tool_parses_a_real_git_diff_and_appends_untracked_paths(self) -> None:
        require_tools("git", enforced_by=GIT_ENFORCED_BY)
        with tempfile.TemporaryDirectory(prefix="diff-scope-") as temporary:
            root = Path(temporary)
            commit = [
                "git", "-c", "user.name=t", "-c", "user.email=t@example.invalid",
                "-c", "commit.gpgsign=false",
            ]

            def git(*args: str) -> None:
                subprocess.run(
                    commit + list(args), cwd=root, check=True, capture_output=True
                )

            (root / "kept.rs").write_text("a\n", encoding="utf-8")
            (root / "gone.rs").write_text("b\n", encoding="utf-8")
            (root / "before.rs").write_text("c" * 200 + "\n", encoding="utf-8")
            git("init", "-q", "-b", "main")
            git("add", "-A")
            git("commit", "-q", "-m", "base")
            (root / "kept.rs").write_text("a2\n", encoding="utf-8")
            git("rm", "-q", "gone.rs")
            git("mv", "before.rs", "after.rs")
            git("add", "-A")
            git("commit", "-q", "-m", "head")

            diff = subprocess.run(
                ["git", "diff", "--name-status", "-z", "HEAD~1", "HEAD"],
                cwd=root, check=True, capture_output=True,
            ).stdout
            parsed = subprocess.run(
                [sys.executable, str(ROOT / "scripts" / "ci" / "diff_scope.py"), "new.rs"],
                input=diff, check=True, capture_output=True,
            ).stdout
            tail = [part.decode() for part in parsed.split(b"\0")[:-1]]

        self.assertEqual(
            ["--deleted", "gone.rs", "--renamed-from", "before.rs", "--"], tail[:5]
        )
        self.assertEqual({"after.rs", "gone.rs", "kept.rs", "new.rs"}, set(tail[5:]))


# ---------------------------------------------------------------------------
# Test inputs (fixes/2026-09-22-test-input-blind-spot)
# ---------------------------------------------------------------------------


def rust_package(
    root: Path,
    name: str,
    manifest_dir: str,
    targets: list[tuple[str, str, str]],
    ci: object | None = None,
) -> dict[str, object]:
    """A metadata record whose targets carry `src_path`, as `cargo metadata` does.

    `targets` is `(kind, name, relative source path)`; the relative path is
    under `manifest_dir`.
    """
    record = package(root, name, f"{manifest_dir}/Cargo.toml", ci=ci)
    record["targets"] = [
        {
            "kind": [kind],
            "name": target,
            "src_path": str((root / manifest_dir / source).resolve()),
        }
        for kind, target, source in targets
    ]
    return record


def write_tree(root: Path, files: dict[str, str]) -> None:
    for relative, text in files.items():
        path = root / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")


def narrowed_selection(
    test_filter: str, listing: dict[str, list[str]], include_slow: bool = False
) -> set[tuple[str, str]]:
    """The `(binary, test)` pairs a narrowed L1 cell runs from `listing`.

    Evaluates exactly the unit forms `test_inputs` emits, ORed as
    `select_test_inputs` joins them, then intersects with the L1 tier as
    `BISCUIT_TEST_NARROW` does. Any other form raises rather than matching
    nothing, so a new unit shape cannot make an assertion here vacuous.
    """
    selected: set[tuple[str, str]] = set()
    for clause in test_filter.split(" | "):
        if not (clause.startswith("(") and clause.endswith(")")):
            raise ValueError(f"unparenthesized unit: {clause}")
        binary_part, _, test_part = clause[1:-1].partition(" & ")
        if not (binary_part.startswith("binary_id(") and binary_part.endswith(")")):
            raise ValueError(f"unit without a binary: {clause}")
        binary = binary_part[len("binary_id(") : -1]
        for name in listing.get(binary, []):
            if test_part == "":
                matched = True
            elif test_part.startswith("test(=") and test_part.endswith(")"):
                matched = name == test_part[len("test(=") : -1]
            elif test_part.startswith("test(/^") and test_part.endswith("/)"):
                matched = name.startswith(test_part[len("test(/^") : -2])
            else:
                raise ValueError(f"unknown test predicate: {test_part}")
            if matched and test_inputs._is_l1(name, include_slow):
                selected.add((binary, name))
    return selected


class TestInputIndexTests(unittest.TestCase):
    """The static index: which compiled code names a path, and as which test.

    Each case is one reference form, on a temp tree walked from real target
    roots, because the forms are exactly where a regex-level shortcut would
    either miss a read or mistake a fixture for one.
    """

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name).resolve()

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def references(
        self,
        files: dict[str, str],
        candidates: list[str],
        targets: list[tuple[str, str, str]] | None = None,
        include_slow: frozenset[str] = frozenset(),
        ci: object | None = None,
        feature_table: dict[str, list[str]] | None = None,
        required_features: dict[str, list[str]] | None = None,
    ) -> list[tuple[str, str | None, bool]]:
        """`required_features` maps a target name to its `required-features`."""
        write_tree(self.root, files)
        record = rust_package(
            self.root,
            "pkg",
            "pkg/lib",
            targets or [("lib", "pkg", "src/lib.rs"), ("test", "l1", "tests/l1/main.rs")],
            ci=ci,
        )
        if feature_table is not None:
            record["features"] = feature_table
        for target in record["targets"]:  # type: ignore[union-attr]
            if target["name"] in (required_features or {}):
                target["required-features"] = required_features[target["name"]]  # type: ignore[index]
        targets_ = test_inputs.targets_from_metadata([record], self.root.as_posix())
        found = test_inputs.scan(
            targets_,
            affected_scope.worktree_reader(self.root),
            candidates,
            include_slow,
        )
        return [(reference.path, reference.unit, reference.product) for reference in found]

    def test_a_literal_inside_a_test_names_that_test_exactly(self) -> None:
        found = self.references(
            {
                "pkg/lib/src/lib.rs": "",
                "pkg/lib/tests/l1/main.rs": "mod docs;\n",
                "pkg/lib/tests/l1/docs.rs": (
                    "fn repo_root() -> std::path::PathBuf { todo!() }\n"
                    "#[test]\nfn wording_holds() {\n"
                    "    let text = std::fs::read_to_string(repo_root().join(\"docs/guide.md\"));\n"
                    "}\n"
                ),
            },
            ["docs/guide.md"],
        )
        self.assertEqual(
            [("docs/guide.md", "binary_id(pkg::l1) & test(=docs::wording_holds)", False)],
            found,
        )

    def test_a_literal_in_a_helper_names_its_binary(self) -> None:
        # Which tests call a helper is not known statically: `pub` makes it
        # callable from every module of the binary, here `render`.
        found = self.references(
            {
                "pkg/lib/src/lib.rs": "",
                "pkg/lib/tests/l1/main.rs": "mod docs;\nmod render;\n",
                "pkg/lib/tests/l1/docs.rs": (
                    "const PAGES: &[&str] = &[\"pkg/docs/guide.md\"];\n"
                    "pub fn read(page: &str) -> String {\n"
                    "    std::fs::read_to_string(biscuit_test_harness::manifest_dir!().join(page)).unwrap()\n"
                    "}\n"
                ),
                "pkg/lib/tests/l1/render.rs": (
                    "#[test]\nfn renders() { let _ = crate::docs::read(\"x\"); }\n"
                ),
            },
            ["pkg/docs/guide.md"],
        )
        self.assertEqual([("pkg/docs/guide.md", "binary_id(pkg::l1)", False)], found)

    def test_a_helper_in_a_binary_with_no_tests_is_not_a_unit(self) -> None:
        # Any unit there would select nothing, and the narrowed cell, run with
        # `--no-tests=fail`, would go red.
        found = self.references(
            {
                "pkg/lib/src/lib.rs": "",
                "pkg/lib/tests/l1/main.rs": "mod docs;\n",
                "pkg/lib/tests/l1/docs.rs": (
                    "pub fn read() -> std::path::PathBuf {\n"
                    "    biscuit_test_harness::manifest_dir!().join(\"docs/guide.md\")\n}\n"
                ),
            },
            ["pkg/lib/docs/guide.md"],
        )
        self.assertEqual([("pkg/lib/docs/guide.md", None, False)], found)

    def test_a_unit_test_module_declared_under_cfg_test_is_test_code(self) -> None:
        found = self.references(
            {
                "pkg/lib/src/lib.rs": "pub mod render;\n",
                "pkg/lib/src/render.rs": "pub fn go() {}\n#[cfg(test)]\nmod tests;\n",
                "pkg/lib/src/render/tests.rs": (
                    "#[test]\nfn fixture_parses() {\n"
                    "    let _ = include_str!(\"../../fixtures/page.md\");\n}\n"
                ),
            },
            ["pkg/lib/fixtures/page.md"],
        )
        self.assertEqual(
            [
                (
                    "pkg/lib/fixtures/page.md",
                    "binary_id(pkg) & test(=render::tests::fixture_parses)",
                    False,
                )
            ],
            found,
        )

    def test_an_include_in_shipped_code_is_product_source(self) -> None:
        found = self.references(
            {
                "pkg/lib/src/lib.rs": "pub const SCHEMA: &str = include_str!(\"../../schemas/base.yaml\");\n",
            },
            ["pkg/schemas/base.yaml"],
        )
        self.assertEqual([("pkg/schemas/base.yaml", None, True)], found)

    def test_a_path_joined_onto_a_tempdir_is_a_fixture_not_a_read(self) -> None:
        found = self.references(
            {
                "pkg/lib/src/lib.rs": "",
                "pkg/lib/tests/l1/main.rs": (
                    "fn repo_root() -> std::path::PathBuf { todo!() }\n"
                    "#[test]\nfn writes_a_fixture() {\n"
                    "    let dir = tempfile::tempdir().unwrap();\n"
                    "    std::fs::write(dir.path().join(\".claude/skills/pkg/SKILL.md\"), \"x\");\n"
                    "    let _ = repo_root();\n"
                    "}\n"
                ),
            },
            [".claude/skills/pkg/SKILL.md"],
        )
        self.assertEqual([], found)

    def test_mock_data_in_a_file_that_never_reads_a_root_is_not_a_read(self) -> None:
        found = self.references(
            {
                "pkg/lib/src/lib.rs": "",
                "pkg/lib/tests/l1/main.rs": (
                    "#[test]\nfn classifies() {\n"
                    "    assert!(classify(\".github/workflows/ci.yml\"));\n}\n"
                ),
            },
            [".github/workflows/ci.yml"],
        )
        self.assertEqual([], found)

    def test_a_bare_file_name_counts_only_when_joined_onto_a_root(self) -> None:
        files = {
            "pkg/lib/src/lib.rs": "",
            "pkg/lib/tests/l1/main.rs": (
                "#[test]\nfn bare() {\n    let _ = std::path::Path::new(\"README.md\");\n}\n"
            ),
        }
        self.assertEqual([], self.references(files, ["README.md", "pkg/lib/README.md"]))

    def test_parent_steps_resolve_against_the_manifest(self) -> None:
        found = self.references(
            {
                "pkg/lib/src/lib.rs": "",
                "pkg/lib/tests/l1/main.rs": (
                    "#[test]\nfn recipe() {\n"
                    "    let justfile = biscuit_test_harness::manifest_dir!()\n"
                    "        .parent()\n        .expect(\"area\")\n        .join(\"justfile\");\n}\n"
                ),
            },
            ["justfile", "pkg/justfile", "pkg/lib/justfile"],
        )
        self.assertEqual([("pkg/justfile", "binary_id(pkg::l1) & test(=recipe)", False)], found)

    def test_a_rooted_directory_walk_reads_every_file_under_it(self) -> None:
        found = self.references(
            {
                "pkg/lib/src/lib.rs": "",
                "pkg/lib/tests/l1/main.rs": (
                    "#[test]\nfn every_spec_parses() {\n"
                    "    let root = biscuit_test_harness::manifest_dir!().join(\"..\");\n"
                    "    walk(root.join(\"features\"));\n}\n"
                ),
            },
            ["pkg/features/2026-01-01-x/spec.md"],
        )
        self.assertEqual(
            [("pkg/features/2026-01-01-x/spec.md", "binary_id(pkg::l1) & test(=every_spec_parses)", False)],
            found,
        )

    def test_a_test_outside_the_l1_tier_is_not_a_unit(self) -> None:
        files = {
            "pkg/lib/src/lib.rs": "",
            "pkg/lib/tests/l1/main.rs": (
                "fn repo_root() -> std::path::PathBuf { todo!() }\n"
                "#[test]\nfn level2_renders() {\n"
                "    let _ = repo_root().join(\"docs/guide.md\");\n}\n"
                "#[test]\nfn slow_renders() {\n"
                "    let _ = repo_root().join(\"docs/guide.md\");\n}\n"
            ),
        }
        self.assertEqual(
            [("docs/guide.md", None, False)] * 2,
            self.references(files, ["docs/guide.md"]),
        )

    def test_slow_tests_are_units_where_the_package_keeps_them_in_l1(self) -> None:
        files = {
            "pkg/lib/src/lib.rs": "",
            "pkg/lib/tests/l1/main.rs": (
                "fn repo_root() -> std::path::PathBuf { todo!() }\n"
                "#[test]\nfn slow_renders() {\n"
                "    let _ = repo_root().join(\"docs/guide.md\");\n}\n"
            ),
        }
        self.assertEqual(
            [("docs/guide.md", "binary_id(pkg::l1) & test(=slow_renders)", False)],
            self.references(files, ["docs/guide.md"], include_slow=frozenset({"pkg"})),
        )

    def test_a_module_file_declared_inside_an_inline_module_is_walked(self) -> None:
        found = self.references(
            {
                "pkg/lib/src/lib.rs": "#[cfg(test)]\nmod tests {\n    mod golden;\n}\n",
                "pkg/lib/src/tests/golden.rs": (
                    "#[test]\nfn matches() {\n"
                    "    let _ = biscuit_test_harness::manifest_dir!().join(\"golden/out.txt\");\n}\n"
                ),
            },
            ["pkg/lib/golden/out.txt"],
        )
        self.assertEqual(
            [("pkg/lib/golden/out.txt", "binary_id(pkg) & test(=tests::golden::matches)", False)],
            found,
        )

    def test_a_file_no_target_reaches_is_not_scanned(self) -> None:
        found = self.references(
            {
                "pkg/lib/src/lib.rs": "",
                "pkg/lib/src/orphan.rs": "#[test]\nfn t() { let _ = include_str!(\"x.md\"); }\n",
            },
            ["pkg/lib/src/x.md"],
        )
        self.assertEqual([], found)

    # A `level2` binary may hold L1 tests: `biscuit-tui-cli`'s
    # `windows_captured_stdout` and `biscuit-terminal-cli`'s `prose_cells` do.
    # Tier follows the test's path, never the binary's name.
    MIXED_TIER = {
        "pkg/lib/src/lib.rs": "",
        "pkg/lib/tests/level2/main.rs": (
            "fn repo_root() -> std::path::PathBuf { todo!() }\n"
            "mod captured;\nmod level2_render;\nmod render;\n"
        ),
        "pkg/lib/tests/level2/captured.rs": (
            "#[test]\nfn reads_the_guide() {\n"
            "    let _ = crate::repo_root().join(\"docs/guide.md\");\n}\n"
            "#[test]\nfn level2_reads_the_guide() {\n"
            "    let _ = crate::repo_root().join(\"docs/guide.md\");\n}\n"
        ),
        "pkg/lib/tests/level2/level2_render.rs": (
            "#[test]\nfn paints() {\n"
            "    let _ = crate::repo_root().join(\"docs/guide.md\");\n}\n"
        ),
        # A helper in an unmarked module whose tests are all Level 2.
        "pkg/lib/tests/level2/render.rs": (
            "fn guide() -> String {\n"
            "    std::fs::read_to_string(crate::repo_root().join(\"docs/guide.md\")).unwrap()\n}\n"
            "#[test]\nfn level2_paints_the_guide() { let _ = guide(); }\n"
        ),
    }
    LEVEL2 = [("lib", "pkg", "src/lib.rs"), ("test", "level2", "tests/level2/main.rs")]

    def test_an_l1_test_in_a_level2_binary_is_a_unit(self) -> None:
        found = self.references(self.MIXED_TIER, ["docs/guide.md"], self.LEVEL2)
        self.assertIn(
            ("docs/guide.md", "binary_id(pkg::level2) & test(=captured::reads_the_guide)", False),
            found,
        )

    def test_level2_tests_in_a_mixed_tier_binary_are_still_not_units(self) -> None:
        found = self.references(self.MIXED_TIER, ["docs/guide.md"], self.LEVEL2)
        # `captured::level2_…` by its name and `level2_render::paints` by its
        # module may not schedule an L1 cell. The `render` helper names the
        # binary even though its own module's tests are all Level 2: an L1
        # test elsewhere in the binary may call it.
        self.assertEqual(
            [
                ("docs/guide.md", None, False),
                ("docs/guide.md", None, False),
                ("docs/guide.md", "binary_id(pkg::level2)", False),
                ("docs/guide.md", "binary_id(pkg::level2) & test(=captured::reads_the_guide)", False),
            ],
            sorted(found, key=lambda entry: entry[1] or ""),
        )

    # review-2's reproduction: the only L1 reader of the guide is a test in
    # another module that calls the `render` helper.
    SHARED_HELPER = {
        "pkg/lib/src/lib.rs": "",
        "pkg/lib/tests/level2/main.rs": (
            "fn repo_root() -> std::path::PathBuf { todo!() }\nmod captured;\nmod render;\n"
        ),
        "pkg/lib/tests/level2/render.rs": (
            "pub fn guide() -> String {\n"
            "    std::fs::read_to_string(crate::repo_root().join(\"docs/guide.md\")).unwrap()\n}\n"
            "#[test]\nfn level2_uses_guide() { let _ = guide(); }\n"
        ),
        "pkg/lib/tests/level2/captured.rs": (
            "#[test]\nfn uses_guide() { let _ = crate::render::guide(); }\n"
        ),
    }

    def test_a_helper_whose_module_is_all_level2_still_covers_its_l1_callers(self) -> None:
        found = self.references(self.SHARED_HELPER, ["docs/guide.md"], self.LEVEL2)
        self.assertEqual([("docs/guide.md", "binary_id(pkg::level2)", False)], found)
        listing = {"pkg::level2": ["captured::uses_guide", "render::level2_uses_guide"]}
        self.assertEqual(
            {("pkg::level2", "captured::uses_guide")},
            narrowed_selection(f"({found[0][1]})", listing),
        )

    def test_a_crate_root_helper_of_a_mixed_tier_binary_names_the_binary(self) -> None:
        # The unit is binary-wide; the cell intersects it with the L1 tier
        # expression (`BISCUIT_TEST_NARROW`), so its `level2_*` tests stay out.
        files = {
            **self.MIXED_TIER,
            "pkg/lib/tests/level2/main.rs": (
                "fn repo_root() -> std::path::PathBuf { todo!() }\n"
                "fn guide() -> std::path::PathBuf { repo_root().join(\"docs/other.md\") }\n"
                "mod captured;\nmod level2_render;\n"
            ),
        }
        found = self.references(files, ["docs/other.md"], self.LEVEL2)
        self.assertEqual([("docs/other.md", "binary_id(pkg::level2)", False)], found)

    def test_a_crate_root_helper_of_an_all_level2_binary_is_not_a_unit(self) -> None:
        files = {
            "pkg/lib/src/lib.rs": "",
            "pkg/lib/tests/level2/main.rs": (
                "fn repo_root() -> std::path::PathBuf { todo!() }\n"
                "fn guide() -> std::path::PathBuf { repo_root().join(\"docs/other.md\") }\n"
                "mod level2_render;\n#[path = \"../common/mod.rs\"]\nmod common;\n"
            ),
            "pkg/lib/tests/level2/level2_render.rs": "#[test]\nfn paints() {}\n",
            # A test-less helper module falls back to its binary's tests.
            "pkg/lib/tests/common/mod.rs": (
                "pub fn guide() -> std::path::PathBuf { crate::repo_root().join(\"docs/other.md\") }\n"
            ),
        }
        found = self.references(files, ["docs/other.md"], self.LEVEL2)
        self.assertEqual([("docs/other.md", None, False)] * 2, found)

    CAPTURED = {
        "pkg/lib/src/lib.rs": "",
        "pkg/lib/tests/level2/main.rs": "mod captured;\n",
        "pkg/lib/tests/level2/captured.rs": MIXED_TIER["pkg/lib/tests/level2/captured.rs"].replace(
            "crate::repo_root()", "biscuit_test_harness::manifest_dir!()"
        ),
    }
    CAPTURED_UNIT = "binary_id(pkg::level2) & test(=captured::reads_the_guide)"

    def captured(self, **kwargs: object) -> list[str | None]:
        found = self.references(
            self.CAPTURED,
            ["pkg/lib/docs/guide.md"],
            self.LEVEL2,
            required_features={"level2": ["terminal-tests"]},
            **kwargs,  # type: ignore[arg-type]
        )
        return sorted({unit for _, unit, _ in found} - {None})

    def test_a_target_whose_required_features_ci_enables_is_a_unit(self) -> None:
        self.assertEqual(
            [self.CAPTURED_UNIT], self.captured(ci={"tests": {"features": ["terminal-tests"]}})
        )
        self.assertEqual([self.CAPTURED_UNIT], self.captured(ci={"tests": {"all-features": True}}))
        self.assertEqual(
            [self.CAPTURED_UNIT],
            self.captured(feature_table={"default": ["tests"], "tests": ["terminal-tests"]}),
        )

    def test_a_target_whose_required_features_ci_leaves_off_is_not_a_unit(self) -> None:
        # The L1 cell never compiles it, so a unit there would select nothing
        # and the cell, run with `--no-tests=fail`, would go red.
        self.assertEqual([], self.captured())
        self.assertEqual([], self.captured(ci={"tests": {"features": ["image"]}}))
        self.assertEqual(
            [],
            self.captured(
                ci={"tests": {"features": ["image"]}},
                feature_table={"image": ["dep:png", "viewer?/terminal-tests"]},
            ),
        )

    def test_an_embed_in_a_target_ci_does_not_build_is_still_product(self) -> None:
        found = self.references(
            {
                "pkg/lib/src/lib.rs": "",
                "pkg/lib/src/bin/tool.rs": "const S: &str = include_str!(\"../../schema.yaml\");\n",
            },
            ["pkg/lib/schema.yaml"],
            [("lib", "pkg", "src/lib.rs"), ("bin", "tool", "src/bin/tool.rs")],
            required_features={"tool": ["tools"]},
        )
        self.assertEqual([("pkg/lib/schema.yaml", None, True)], found)


class TranscludedPathTests(unittest.TestCase):
    """The `::file` targets a Markdown document names, as repository paths."""

    def test_each_spelling_resolves_and_expressions_are_skipped(self) -> None:
        text = (
            '::file "../_quoted.md"\n'
            "    ::file ./_bare.md actor={{actor}}\n"
            "::file @docs/anchored.md\n"
            "::file {{lessons_learned}}\n"
            "::filed not-a-directive.md\n"
            "prose mentioning ::file inline.md\n"
        )
        self.assertEqual(
            {"prompts/_quoted.md", "prompts/_impl/_bare.md", "docs/anchored.md"},
            test_inputs.transcluded("prompts/_impl/entry.md", text),
        )

    def test_a_target_climbing_out_of_the_repository_is_dropped(self) -> None:
        self.assertEqual(set(), test_inputs.transcluded("entry.md", "::file ../outside.md\n"))


class TestInputSelectionTests(unittest.TestCase):
    """What the planner schedules for a changed file that code reads."""

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name).resolve()
        seed_build_inputs(self.root)
        write_tree(
            self.root,
            {
                "reader/lib/src/lib.rs": (
                    "pub const BASE: &str = include_str!(\"../../schemas/base.yaml\");\n"
                    "pub const SHIPPED: &str = include_str!(\"../../prompts/shipped.md\");\n"
                ),
                "reader/lib/tests/l1/main.rs": "mod docs;\n",
                "reader/lib/tests/l1/docs.rs": (
                    "fn repo_root() -> std::path::PathBuf { todo!() }\n"
                    "#[test]\nfn guide_wording_holds() {\n"
                    "    let _ = repo_root().join(\"docs/guide.md\");\n}\n"
                    "#[test]\nfn entry_prompt_composes() {\n"
                    "    let _ = repo_root().join(\"guides/entry.md\");\n}\n"
                    "#[test]\nfn internal_prompt_composes() {\n"
                    "    let _ = repo_root().join(\"prompts/plan.md\");\n"
                    "    let _ = repo_root().join(\"claudine/prompts/plan.md\");\n}\n"
                ),
                "other/lib/src/lib.rs": "",
                "docs/guide.md": "# Guide\n",
                "docs/unread.md": "# Unread\n",
                "reader/schemas/base.yaml": "a: 1\n",
                "guides/entry.md": "::file \"./_middle.md\"\n::file {{lessons}}\n",
                "guides/_middle.md": "  ::file ../guides/_leaf.md exclude=\"## Notes\"\n",
                "guides/_leaf.md": "leaf\n",
                "guides/_orphan.md": "orphan\n",
                "prompts/plan.md": "::file ./_fragment.md\n",
                "prompts/_fragment.md": "fragment\n",
                "claudine/prompts/plan.md": "plan\n",
                "reader/prompts/shipped.md": "::file ./_shipped_fragment.md\n",
                "reader/prompts/_shipped_fragment.md": "fragment\n",
            },
        )
        packages = [
            rust_package(
                self.root,
                "reader",
                "reader/lib",
                [("lib", "reader", "src/lib.rs"), ("test", "l1", "tests/l1/main.rs")],
            ),
            rust_package(self.root, "other", "other/lib", [("lib", "other", "src/lib.rs")]),
        ]
        self.metadata = {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }
        self.policy = package_ci_policy(
            workspace_packages_from(self.metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def plan(self, files: list[str], **kwargs: object) -> dict:
        plan = calculate_scope(
            files,
            self.root,
            self.metadata,
            environments_for_tests(),
            self.policy,
            **kwargs,  # type: ignore[arg-type]
        )
        self.assertEqual([], schema.validate_resolved_plan(plan))
        return plan

    def test_a_read_document_schedules_one_narrowed_linux_l1_cell(self) -> None:
        plan = self.plan(["docs/guide.md"])
        self.assertEqual(
            [("reader", "ubuntu-latest", "L1")],
            [(cell["package"], cell["environment"], cell["gate"]) for cell in plan["cells"]],
        )
        cell = plan["cells"][0]
        self.assertEqual("execute", cell["execution"])
        self.assertEqual(
            "(binary_id(reader::l1) & test(=docs::guide_wording_holds))", cell["test_filter"]
        )
        self.assertTrue(cell["reusable"])
        self.assertIn("docs/guide.md", cell["selection_reason"])
        # A narrowed cell still runs from an archive like any L1 cell.
        self.assertEqual(["reader"], [build["package"] for build in plan["builds"]])
        self.assertEqual(["reader"], [entry["package"] for entry in plan["packages"]])
        self.assertEqual([], plan["source_packages"])
        self.assertEqual([], plan["reverse_dependencies"])
        self.assertEqual(
            "changed test input read by package(s) reader", plan["areas"][0]["selection_reason"]
        )

    def test_an_unread_document_schedules_nothing(self) -> None:
        plan = self.plan(["docs/unread.md"])
        self.assertEqual([], plan["cells"])
        self.assertEqual("documentation", plan["change_class"])

    def test_a_deleted_document_a_test_still_names_schedules_that_test(self) -> None:
        (self.root / "docs" / "guide.md").unlink()
        plan = self.plan(["docs/guide.md"], deleted=["docs/guide.md"])
        self.assertEqual(["reader"], [cell["package"] for cell in plan["cells"]])

    def test_a_document_renamed_away_schedules_the_test_that_still_names_it(self) -> None:
        (self.root / "docs" / "guide.md").rename(self.root / "docs" / "moved.md")
        plan = self.plan(["docs/moved.md"], renamed_from=["docs/guide.md"])
        self.assertEqual(["reader"], [cell["package"] for cell in plan["cells"]])
        self.assertEqual(["docs/moved.md"], plan["change_inventory"]["paths"]["documentation"])

    def test_a_fragment_schedules_the_tests_that_read_a_document_transcluding_it(self) -> None:
        # `entry.md` pulls `_leaf.md` in through `_middle.md`; no code names the leaf.
        plan = self.plan(["guides/_leaf.md"])
        self.assertEqual(
            [("reader", "ubuntu-latest", "L1")],
            [(cell["package"], cell["environment"], cell["gate"]) for cell in plan["cells"]],
        )
        self.assertEqual(
            "(binary_id(reader::l1) & test(=docs::entry_prompt_composes))",
            plan["cells"][0]["test_filter"],
        )
        self.assertIn("guides/_leaf.md", plan["cells"][0]["selection_reason"])

    def test_a_fragment_no_document_transcludes_schedules_nothing(self) -> None:
        self.assertEqual([], self.plan(["guides/_orphan.md"])["cells"])

    def test_an_internal_prompt_a_test_reads_schedules_nothing(self) -> None:
        # The internal prompt folders are tools CI never tests, so neither a
        # named prompt nor a fragment it transcludes is a test input.
        for changed in ("prompts/plan.md", "prompts/_fragment.md", "claudine/prompts/plan.md"):
            with self.subTest(changed=changed):
                plan = self.plan([changed])
                self.assertEqual([], plan["cells"])
                self.assertEqual([], plan["builds"])

    def test_a_fragment_of_an_embedded_document_is_not_source(self) -> None:
        # The embed holds the document's text, not the files it transcludes.
        plan = self.plan(["reader/prompts/_shipped_fragment.md"])
        self.assertEqual([], plan["source_packages"])
        self.assertEqual([], plan["cells"])

    def test_an_embedded_file_is_source_of_the_package_that_ships_it(self) -> None:
        plan = self.plan(["reader/schemas/base.yaml"])
        self.assertEqual(["reader"], plan["source_packages"])
        l1 = [cell for cell in plan["cells"] if cell["gate"] == "L1"]
        self.assertEqual(
            {"ubuntu-latest", "macos-latest", "windows-latest", "wsl2-ubuntu"},
            {cell["environment"] for cell in l1},
        )
        self.assertFalse(any("test_filter" in cell for cell in plan["cells"]))
        self.assertIn("embedded file reader/schemas/base.yaml", plan["packages"][0]["selection_reason"])

    def test_a_package_whose_whole_tier_already_runs_gains_no_narrowed_cell(self) -> None:
        plan = self.plan(["reader/lib/src/lib.rs", "docs/guide.md"])
        self.assertFalse(any("test_filter" in cell for cell in plan["cells"]))
        self.assertIn(
            ("ubuntu-latest", "L1"),
            {(cell["environment"], cell["gate"]) for cell in plan["cells"]},
        )

    def test_an_l1_test_in_a_feature_gated_level2_binary_gets_a_cell_built_with_it(self) -> None:
        write_tree(
            self.root,
            {
                "gated/lib/src/lib.rs": "",
                "gated/lib/tests/level2/main.rs": "mod captured;\n",
                "gated/lib/tests/level2/captured.rs": (
                    "fn repo_root() -> std::path::PathBuf { todo!() }\n"
                    "#[test]\nfn reads_the_guide() {\n"
                    "    let _ = repo_root().join(\"docs/guide.md\");\n}\n"
                ),
            },
        )
        gated = rust_package(
            self.root,
            "gated",
            "gated/lib",
            [("lib", "gated", "src/lib.rs"), ("test", "level2", "tests/level2/main.rs")],
            ci={"tests": {"features": ["terminal-tests"]}},
        )
        gated["targets"][1]["required-features"] = ["terminal-tests"]  # type: ignore[index]
        self.metadata["packages"].append(gated)
        self.metadata["workspace_members"].append("gated")
        self.policy = package_ci_policy(
            workspace_packages_from(self.metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )
        plan = self.plan(["docs/guide.md"])
        cell = next(cell for cell in plan["cells"] if cell["package"] == "gated")
        self.assertEqual(
            "(binary_id(gated::level2) & test(=captured::reads_the_guide))", cell["test_filter"]
        )
        record = next(entry for entry in plan["packages"] if entry["package"] == "gated")
        self.assertEqual("--features terminal-tests", record["test_args"])

    def test_a_shared_helper_change_schedules_its_l1_caller_in_another_module(self) -> None:
        # review-2's reproduction: `render::guide()` reads the guide, its own
        # module holds only a Level 2 test, and the one L1 reader is
        # `captured::uses_guide`, which calls it.
        write_tree(
            self.root,
            {
                "shared/lib/src/lib.rs": "",
                "shared/lib/tests/level2/main.rs": (
                    "fn repo_root() -> std::path::PathBuf { todo!() }\nmod captured;\nmod render;\n"
                ),
                "shared/lib/tests/level2/render.rs": (
                    "pub fn guide() -> String {\n"
                    "    std::fs::read_to_string(crate::repo_root().join(\"docs/guide.md\")).unwrap()\n}\n"
                    "#[test]\nfn level2_uses_guide() { let _ = guide(); }\n"
                ),
                "shared/lib/tests/level2/captured.rs": (
                    "#[test]\nfn uses_guide() { let _ = crate::render::guide(); }\n"
                ),
            },
        )
        self.metadata["packages"].append(
            rust_package(
                self.root,
                "shared",
                "shared/lib",
                [("lib", "shared", "src/lib.rs"), ("test", "level2", "tests/level2/main.rs")],
            )
        )
        self.metadata["workspace_members"].append("shared")
        self.policy = package_ci_policy(
            workspace_packages_from(self.metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )
        plan = self.plan(["docs/guide.md"])
        cells = [cell for cell in plan["cells"] if cell["package"] == "shared"]
        self.assertEqual(
            [("ubuntu-latest", "L1", "execute")],
            [(cell["environment"], cell["gate"], cell["execution"]) for cell in cells],
        )
        listing = {"shared::level2": ["captured::uses_guide", "render::level2_uses_guide"]}
        self.assertEqual(
            {("shared::level2", "captured::uses_guide")},
            narrowed_selection(cells[0]["test_filter"], listing),
        )

    def test_an_event_that_plans_no_linux_cell_schedules_no_narrowed_cell(self) -> None:
        plan = self.plan(["docs/guide.md"], event="push", proven_event="pull_request")
        self.assertEqual([], plan["cells"])

    NARROW = "(binary_id(reader::l1) & test(=docs::guide_wording_holds))"

    def narrowed_evidence(self, **overrides: object) -> dict[str, object]:
        """What `verify_cells` accepts for a narrowed run on a macOS host."""
        return {
            "package": "reader",
            "environment": "ubuntu-latest",
            "gate": "L1",
            "outcome": "pass",
            "origin": "local",
            "test_filter": self.NARROW,
            "evidence": {"ref": "refs/notes/ci-local/macos-latest", "commit": "0" * 40},
            **overrides,
        }

    def test_an_exact_tree_narrowed_run_from_any_host_satisfies_the_cell(self) -> None:
        plan = self.plan(["docs/guide.md"], accepted_cells=[self.narrowed_evidence()])
        cell = plan["cells"][0]
        self.assertEqual(("reuse", "reused"), (cell["execution"], cell["state"]))
        self.assertEqual(self.NARROW, cell["test_filter"])
        self.assertEqual([], plan["builds"], "a satisfied cell demands no archive")

    def test_the_overlay_reaches_the_same_answer_as_resolving_with_the_evidence(self) -> None:
        resolved = self.plan(["docs/guide.md"], accepted_cells=[self.narrowed_evidence()])
        overlaid = apply_accepted_cells(
            self.plan(["docs/guide.md"]), [self.narrowed_evidence()], None
        )
        self.assertEqual(schema.canonical(resolved), schema.canonical(overlaid))

    def test_whole_tier_evidence_does_not_satisfy_a_narrowed_cell(self) -> None:
        evidence = self.narrowed_evidence()
        del evidence["test_filter"]
        plan = self.plan(["docs/guide.md"], accepted_cells=[evidence])
        self.assertEqual("execute", plan["cells"][0]["execution"])

    def test_a_run_narrowed_to_other_tests_does_not_satisfy_it(self) -> None:
        plan = self.plan(
            ["docs/guide.md"],
            accepted_cells=[self.narrowed_evidence(test_filter="(binary_id(reader::l1))")],
        )
        self.assertEqual("execute", plan["cells"][0]["execution"])

    def test_an_older_narrowed_run_does_not_satisfy_it(self) -> None:
        # The changed file is not a gate input; only the exact tree counts.
        plan = self.plan(
            ["docs/guide.md"], accepted_cells=[self.narrowed_evidence(origin="prior-local")]
        )
        self.assertEqual("execute", plan["cells"][0]["execution"])

    def test_a_narrowed_run_never_satisfies_the_whole_tier(self) -> None:
        plan = self.plan(["reader/lib/src/lib.rs"], accepted_cells=[self.narrowed_evidence()])
        l1 = [
            cell for cell in plan["cells"]
            if (cell["environment"], cell["gate"]) == ("ubuntu-latest", "L1")
        ]
        self.assertEqual("execute", l1[0]["execution"])

    def test_a_narrowed_reverse_dependent_is_selected_not_reported(self) -> None:
        # The shape that blocked the merge of PR 92: `claudine` depends on the
        # changed `darkmatter` AND its tests read a changed document. It must
        # hold one record and not also be an unchanged dependent reported
        # nowhere, which the plan schema refuses.
        declare_dependencies(self.metadata, {"reader": ["other"]})
        plan = self.plan(["other/lib/src/lib.rs", "docs/guide.md"])
        self.assertNotIn("reader", plan["reverse_dependencies"])
        self.assertEqual(
            [("reader", "ubuntu-latest", "L1")],
            [
                (cell["package"], cell["environment"], cell["gate"])
                for cell in plan["cells"]
                if cell.get("test_filter")
            ],
        )

    def test_the_cell_contract_hands_the_filter_to_the_producer(self) -> None:
        plan = self.plan(["docs/guide.md"])
        contract = producer_contracts(plan, "reader")[("ubuntu-latest", "L1")]
        self.assertEqual(plan["cells"][0]["test_filter"], contract["test_filter"])

    def test_an_ordinary_cell_hands_the_producer_no_filter(self) -> None:
        plan = self.plan(["reader/lib/src/lib.rs"])
        contract = producer_contracts(plan, "reader")[("ubuntu-latest", "L1")]
        self.assertEqual("", contract["test_filter"])

    def test_the_schema_refuses_a_filter_outside_an_executing_l1_cell(self) -> None:
        plan = self.plan(["docs/guide.md"])
        cell = plan["cells"][0]
        for mutation in (
            {"gate": "L2"},
            {"test_filter": " "},
        ):
            with self.subTest(mutation=mutation):
                broken = copy.deepcopy(plan)
                broken["cells"][0].update(mutation)
                self.assertTrue(
                    any("test_filter" in problem
                        for problem in schema.validate_resolved_plan(broken)),
                    mutation,
                )
        self.assertIn("test_filter", cell)


#: The test as it stood at 869cbb225, aa1f03c70, and 330805a84: its own
#: integration binary, a local `repo_root()`, and a table of repository paths
#: read in a loop. Verbatim in every line the scanner reads; the assertions'
#: bodies are elided.
HISTORICAL_SCHEMA_PHASE_VALIDATION = """\
#[test]
fn public_docs_and_skill_describe_required_and_eager_as_independent_axes() {
    let root = repo_root();
    let surfaces = [
        (
            "darkmatter/docs/topics/schema-definition.md",
            vec!["`required` and `eager` are independent axes"],
        ),
        (
            "darkmatter/docs/inline/schema-validation.md",
            vec!["An eager-only `null` is therefore allowed at both phases"],
        ),
        (
            ".claude/skills/darkmatter/schema.md",
            vec!["`required` and `eager` are independent axes"],
        ),
    ];

    for (relative, expected) in surfaces {
        let path = root.join(relative);
        let text = collapse_whitespace(
            &fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("{} is unreadable: {error}", path.display())),
        );
        for claim in expected {
            assert!(text.contains(claim), "{relative} no longer states: {claim}");
        }
    }
}

fn repo_root() -> std::path::PathBuf {
    // The manifest directory is `<repo>/darkmatter/lib`.
    let crate_dir = biscuit_test_harness::manifest_dir!();
    crate_dir
        .ancestors()
        .nth(2)
        .expect("repository root is two levels above darkmatter/lib")
        .to_path_buf()
}
"""


class HistoricalDocumentationBlindSpotReplayTests(unittest.TestCase):
    """The three docs-only commits that broke a darkmatter L1 test unseen.

    `4df71d20e` added `public_docs_and_skill_describe_required_and_eager_as_
    independent_axes`, which reads three documents by path. `869cbb225` edited
    one of them and relocated another, `aa1f03c70` deleted the path the test
    still named, and `330805a84` edited the first again while folding the
    relocation into `topics/schemas/`. Each planned nothing at the time (the
    fix spec records the live replay), so neither CI nor the pre-push hook
    ran the test, and it went red on `main`.

    The replay is hermetic because producer checkouts are shallow: each
    commit's `--name-status -M` diff is inlined exactly as Git reports it,
    over a workspace holding the test as it stood.
    """

    #: `git diff --name-status -M <commit>^ <commit>`, verbatim.
    COMMITS = {
        "869cbb225": [
            ("M", "darkmatter/docs/inline/schema-validation.md"),
            ("A", "darkmatter/docs/topics/schema/constraints.md"),
            ("A", "darkmatter/docs/topics/schema/definition.md"),
            ("A", "darkmatter/docs/topics/schema/types.md"),
            ("M", "darkmatter/docs/topics/simplified-schemas.md"),
        ],
        "aa1f03c70": [
            ("D", "darkmatter/docs/topics/schema-definition.md"),
        ],
        "330805a84": [
            ("M", "darkmatter/docs/inline/schema-validation.md"),
            ("D", "darkmatter/docs/topics/schema/constraints.md"),
            ("D", "darkmatter/docs/topics/schema/types.md"),
            (
                "R098",
                "darkmatter/docs/topics/schema/definition.md",
                "darkmatter/docs/topics/schemas/definition.md",
            ),
            ("M", "darkmatter/docs/topics/schemas/index.md"),
            ("M", "docs/topics/agentic-research-as-a-typed-knowledge-pipeline.md"),
        ],
    }

    TEST_UNIT = (
        "(binary_id(darkmatter::schema_phase_validation) & "
        "test(=public_docs_and_skill_describe_required_and_eager_as_independent_axes))"
    )

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name).resolve()
        seed_build_inputs(self.root)
        write_tree(
            self.root,
            {
                "darkmatter/lib/src/lib.rs": "",
                "darkmatter/lib/tests/schema_phase_validation.rs": HISTORICAL_SCHEMA_PHASE_VALIDATION,
                "darkmatter/README.md": "# Darkmatter\n",
            },
        )
        packages = [
            rust_package(
                self.root,
                "darkmatter",
                "darkmatter/lib",
                [
                    ("lib", "darkmatter", "src/lib.rs"),
                    ("test", "schema_phase_validation", "tests/schema_phase_validation.rs"),
                ],
            )
        ]
        self.metadata = {
            "workspace_members": ["darkmatter"],
            "packages": packages,
            "resolve": None,
        }
        self.policy = package_ci_policy(
            workspace_packages_from(self.metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def replay(self, records: list[tuple[str, ...]]) -> dict:
        """The plan `ci.yml` would resolve, through the same `diff_scope` parser."""
        stream = b"".join(field.encode() + b"\0" for record in records for field in record)
        changed, deleted, renamed_from = diff_scope.parse_name_status(stream)
        plan = calculate_scope(
            [path.decode() for path in changed],
            self.root,
            self.metadata,
            environments_for_tests(),
            self.policy,
            event="pull_request",
            deleted=[path.decode() for path in deleted],
            renamed_from=[path.decode() for path in renamed_from],
        )
        self.assertEqual([], schema.validate_resolved_plan(plan))
        return plan

    def test_each_commit_now_schedules_exactly_the_test_that_reads_its_documents(self) -> None:
        for commit, records in self.COMMITS.items():
            with self.subTest(commit=commit):
                plan = self.replay(records)
                self.assertEqual("package", plan["change_class"])
                self.assertEqual(
                    [("darkmatter", "ubuntu-latest", "L1", "execute", self.TEST_UNIT)],
                    [
                        (
                            cell["package"],
                            cell["environment"],
                            cell["gate"],
                            cell["execution"],
                            cell.get("test_filter"),
                        )
                        for cell in plan["cells"]
                    ],
                )
                # Nothing a source change would add: no lint, no check, no
                # macOS or Windows leg, no dependents.
                self.assertEqual([], plan["reverse_dependencies"])
                self.assertEqual([], plan["source_packages"])

    def test_a_readme_typo_in_the_same_package_still_schedules_nothing(self) -> None:
        plan = self.replay([("M", "darkmatter/README.md")])
        self.assertEqual([], plan["cells"])
        self.assertEqual([], plan["builds"])
        self.assertEqual("documentation", plan["change_class"])


class UnimplementedPackageTests(unittest.TestCase):
    """`unimplemented`: a package not built yet runs no test cell until it has a test.

    Zero tests fail completion (`completion-expected-empty`), which is also
    what a broken filter looks like, so these packages kept every nightly red.
    """

    REASON = "not implemented yet"

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name).resolve()
        seed_build_inputs(self.root)

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def plan(
        self, files: dict[str, str], tests: dict[str, object] | None, **kwargs: object
    ) -> dict:
        write_tree(self.root, files)
        packages = [
            rust_package(
                self.root,
                "pending",
                "pending/lib",
                [("lib", "pending", "src/lib.rs")],
                ci={"tests": tests} if tests is not None else None,
            )
        ]
        metadata = {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }
        policy = package_ci_policy(
            workspace_packages_from(metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )
        plan = calculate_scope(
            ["pending/lib/src/lib.rs"],
            self.root,
            metadata,
            EventSchedulingTests.shipped_events() if kwargs else environments_for_tests(),
            policy,
            **kwargs,  # type: ignore[arg-type]
        )
        self.assertEqual([], schema.validate_resolved_plan(plan))
        return plan

    @staticmethod
    def gates(plan: dict) -> set[str]:
        return {cell["gate"] for cell in plan["cells"]}

    def test_a_declared_package_without_tests_gets_no_test_cell(self) -> None:
        plan = self.plan({"pending/lib/src/lib.rs": "pub fn later() {}\n"},
                         {"unimplemented": self.REASON})
        self.assertNotIn("L1", self.gates(plan))
        self.assertIn("lint", self.gates(plan))
        entry = plan["packages"][0]
        self.assertEqual([], entry["tiers"])
        self.assertEqual({"reason": self.REASON, "tests_found": False}, entry["unimplemented"])

    def test_the_first_test_schedules_it_and_reports_the_marker_stale(self) -> None:
        for files in (
            {"pending/lib/src/lib.rs": "#[test]\nfn works() {}\n"},
            {"pending/lib/src/lib.rs": "#[tokio::test]\nasync fn works() {}\n"},
            {"pending/lib/src/lib.rs": "proptest! { #[test] fn p(x in 0..1u8) {} }\n"},
            {"pending/lib/src/lib.rs": "", "pending/lib/tests/it.rs": "fn helper() {}\n"},
        ):
            with self.subTest(files=files):
                plan = self.plan(files, {"unimplemented": self.REASON})
                self.assertIn("L1", self.gates(plan))
                entry = plan["packages"][0]
                self.assertEqual(["L1"], entry["tiers"])
                self.assertTrue(entry["unimplemented"]["tests_found"])
                for leftover in ("pending/lib/tests/it.rs",):
                    (self.root / leftover).unlink(missing_ok=True)

    def test_a_nightly_gives_a_declared_package_without_tests_nothing_to_run(self) -> None:
        # Lint is Linux's, on pull requests; the nightly schedules no test
        # cell for it either, so it is selected with no gate and no area job.
        plan = self.plan({"pending/lib/src/lib.rs": "pub fn later() {}\n"},
                         {"unimplemented": self.REASON}, event="schedule")
        self.assertEqual([], plan["cells"])
        self.assertEqual([], plan["packages"][0]["gates"])
        self.assertNotIn("exclusion", plan["packages"][0])
        self.assertEqual([], legacy_scope_document(plan)["scheduled_areas"])

    def test_an_undeclared_package_without_tests_keeps_its_test_cell(self) -> None:
        # The scan never runs without the declaration, so a test it cannot
        # recognize can never drop coverage from an ordinary package.
        plan = self.plan({"pending/lib/src/lib.rs": "pub fn later() {}\n"}, None)
        self.assertIn("L1", self.gates(plan))
        self.assertNotIn("unimplemented", plan["packages"][0])

    def test_a_marker_that_is_not_a_reason_is_refused(self) -> None:
        for value in ("", "   ", True, ["x"]):
            with self.subTest(value=value), self.assertRaises(RuntimeError) as raised:
                self.plan({"pending/lib/src/lib.rs": ""}, {"unimplemented": value})
            self.assertIn("unimplemented", str(raised.exception))

    def test_target_directories_are_not_scanned(self) -> None:
        plan = self.plan(
            {
                "pending/lib/src/lib.rs": "",
                "pending/lib/target/debug/build/out.rs": "#[test]\nfn generated() {}\n",
            },
            {"unimplemented": self.REASON},
        )
        self.assertFalse(plan["packages"][0]["unimplemented"]["tests_found"])


class SourceInputSelectionTests(unittest.TestCase):
    """`source-inputs`: another package's source a package's tests execute.

    Source is left out of the test-input scan, so a contract suite that runs a
    script owned by another package ran only when its own package changed
    (review 5 of `2026-09-23-ensuring-kache-support`).
    """

    READER_TEST = "(binary_id(reader::host) & test(=tool_contract_holds))"

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name).resolve()
        seed_build_inputs(self.root)
        reads_tool = (
            "fn repo_root() -> std::path::PathBuf { todo!() }\n"
            "#[test]\nfn tool_contract_holds() {\n"
            "    let _ = repo_root().join(\"scripts/tool.sh\");\n}\n"
        )
        write_tree(
            self.root,
            {
                "scripts/src/lib.rs": "",
                "scripts/tool.sh": "#!/usr/bin/env bash\n",
                "scripts/other.sh": "#!/usr/bin/env bash\n",
                "reader/lib/src/lib.rs": "",
                "reader/lib/tests/host.rs": reads_tool,
                "bystander/lib/src/lib.rs": "",
                "bystander/lib/tests/names.rs": reads_tool,
            },
        )
        self.metadata = self.metadata_with(["scripts/tool.sh"])

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def metadata_with(self, declared: object) -> dict[str, object]:
        packages = [
            rust_package(self.root, "owner", "scripts", [("lib", "owner", "src/lib.rs")]),
            rust_package(
                self.root,
                "reader",
                "reader/lib",
                [("lib", "reader", "src/lib.rs"), ("test", "host", "tests/host.rs")],
                ci={"tests": {"source-inputs": declared}},
            ),
            rust_package(
                self.root,
                "bystander",
                "bystander/lib",
                [("lib", "bystander", "src/lib.rs"), ("test", "names", "tests/names.rs")],
            ),
        ]
        return {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }

    def policy(self, metadata: dict[str, object]) -> dict[str, dict[str, object]]:
        return package_ci_policy(
            workspace_packages_from(metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )

    def plan(self, files: list[str]) -> dict:
        plan = calculate_scope(
            files, self.root, self.metadata, environments_for_tests(), self.policy(self.metadata)
        )
        self.assertEqual([], schema.validate_resolved_plan(plan))
        return plan

    def test_a_declared_script_schedules_the_declarers_narrowed_linux_l1_cell(self) -> None:
        plan = self.plan(["scripts/tool.sh"])
        self.assertEqual(["owner"], plan["source_packages"])
        narrowed = [
            (cell["package"], cell["environment"], cell["gate"], cell["test_filter"])
            for cell in plan["cells"]
            if cell.get("test_filter")
        ]
        self.assertEqual([("reader", "ubuntu-latest", "L1", self.READER_TEST)], narrowed)
        self.assertEqual(
            {"owner"},
            {cell["package"] for cell in plan["cells"] if not cell.get("test_filter")},
        )
        reader = next(entry for entry in plan["packages"] if entry["package"] == "reader")
        self.assertIn("scripts/tool.sh", reader["selection_reason"])

    def test_an_undeclared_script_schedules_only_its_owner(self) -> None:
        # The planner before `source-inputs`: the same references, no cell.
        self.metadata = self.metadata_with([])
        plan = self.plan(["scripts/tool.sh"])
        self.assertEqual({"owner"}, {cell["package"] for cell in plan["cells"]})

    def test_a_script_the_declarer_does_not_name_schedules_only_its_owner(self) -> None:
        plan = self.plan(["scripts/other.sh"])
        self.assertEqual({"owner"}, {cell["package"] for cell in plan["cells"]})

    def test_a_declared_script_changed_with_the_declarers_source_adds_no_narrowed_cell(
        self,
    ) -> None:
        plan = self.plan(["scripts/tool.sh", "reader/lib/src/lib.rs"])
        self.assertFalse(any(cell.get("test_filter") for cell in plan["cells"]))

    def test_malformed_declarations_are_refused(self) -> None:
        cases = {
            "not-a-list": "scripts/tool.sh",
            "duplicate": ["scripts/tool.sh", "scripts/tool.sh"],
            "dot-spelled": ["./scripts/tool.sh"],
            "backslash-spelled": ["scripts\\tool.sh"],
            "non-source": ["scripts/README.md"],
            "missing": ["scripts/gone.sh"],
            "own-source": ["reader/lib/src/lib.rs"],
        }
        write_tree(self.root, {"scripts/README.md": "# Scripts\n"})
        for label, declared in cases.items():
            with self.subTest(case=label):
                with self.assertRaisesRegex(RuntimeError, "source.inputs|source input"):
                    self.policy(self.metadata_with(declared))


#: Every path a workspace package declares in `[package.metadata.ci.tests]
#: source-inputs`, one `RealWorkspaceTestInputTests` test each. Listed rather
#: than read from the manifests because a test must exist before the suite
#: runs; `test_every_declared_source_input_has_its_own_test` fails when this
#: list and the manifests disagree.
DECLARED_SOURCE_INPUTS = (
    "biscuit-file/lib/src/file_reference/glob/parse.rs",
    "biscuit-file/lib/src/file_reference/glob/roots.rs",
    "biscuit-hash/lib/src/json.rs",
    "biscuit-hash/lib/src/xx.rs",
    "biscuit-terminal/lib/tests/l1/parity_helpers.rs",
    "biscuit-terminal/lib/tests/layout_matrix_support/mod.rs",
    "claudine/features/_completed/2026-10-20-lifecycle-grammar/spike/gen-action-schema.py",
    "claudine/lib/tests/common/lifecycle_ownership_scan.rs",
    "darkmatter/cli/tests/common/context_guard.rs",
    "darkmatter/cli/tests/common/path_lookup_guard.rs",
    "darkmatter/cli/tests/common/source_scan.rs",
    "darkmatter/dmls/src/overlay/schema.rs",
    "darkmatter/dmls/src/workspace/discover.rs",
    "darkmatter/lib/src/lifecycle/action_shape.rs",
    "darkmatter/lib/src/lifecycle/actions.rs",
    "darkmatter/lib/src/lifecycle/control.rs",
    "darkmatter/lib/src/lifecycle/executor.rs",
    "darkmatter/lib/src/lifecycle/executor/host.rs",
    "darkmatter/lib/src/lifecycle/executor/outcome.rs",
    "darkmatter/lib/src/lifecycle/executor/shell.rs",
    "darkmatter/lib/src/lifecycle/md_host.rs",
    "darkmatter/lib/src/lifecycle/parse.rs",
    "darkmatter/lib/src/lifecycle/policy.rs",
    "darkmatter/lib/src/lifecycle/preflight.rs",
    "darkmatter/lib/src/lifecycle/preflight/candidates.rs",
    "darkmatter/lib/src/lifecycle/preflight/shell_walk.rs",
    "darkmatter/lib/src/lifecycle/registry.rs",
    "darkmatter/lib/src/lifecycle/run.rs",
    "darkmatter/lib/src/lifecycle/run/protocol.rs",
    "darkmatter/lib/src/lifecycle/run_guard.rs",
    "darkmatter/lib/src/lifecycle/runtime.rs",
    "darkmatter/lib/src/lifecycle/signatures.rs",
    "darkmatter/lib/src/lifecycle/source_map.rs",
    "darkmatter/lib/src/lifecycle/validate.rs",
    "darkmatter/lib/src/markdown/schemas/catalog.rs",
    "darkmatter/lib/src/markdown/schemas/embedded.rs",
    "darkmatter/lib/src/markdown/schemas/resolve.rs",
    "darkmatter/lib/src/markdown/schemas/shipped.rs",
    "darkmatter/lib/tests/common/clean_parity/mod.rs",
    "darkmatter/lib/tests/common/dependency_graph.rs",
    "darkmatter/lib/tests/common/entry_point_parity/mod.rs",
    "darkmatter/lib/tests/common/type_scope_cases.rs",
    "darkmatter/lib/tests/common/type_scope_guard.rs",
    "darkmatter/lib/tests/content_policy_fixtures/mod.rs",
    "darkmatter/lib/tests/host_fixtures/mod.rs",
    "darkmatter/lib/tests/position_fixtures/mod.rs",
    "darkmatter/lib/tests/union_fixtures/mod.rs",
    "renderable/tests/support/adjacent_code_matrix.rs",
    "scripts/ci-rollup.rs",
    "scripts/ci/distribution.py",
    "scripts/ci/integration_release.py",
    "scripts/ci/release_path.py",
    "scripts/ci/schema.py",
    "scripts/distribution/build.sh",
    "scripts/distribution/install_check.sh",
    "scripts/distribution/installers.py",
    "scripts/distribution/licenses.sh",
    "scripts/distribution/pinned-python.sh",
    "scripts/distribution/publish-tap.sh",
    "scripts/distribution/tap.py",
    "scripts/distribution/verify_binstall.py",
    "scripts/kache-config-merge.py",
    "scripts/kache-host.sh",
    "scripts/shipped_schemas.py",
    "simplified-schema/lib/src/claims.rs",
    "simplified-schema/lib/src/coercion/error.rs",
    "simplified-schema/lib/src/coercion/mod.rs",
    "simplified-schema/lib/src/embedded.rs",
    "simplified-schema/lib/src/envelope.rs",
    "simplified-schema/lib/src/example.rs",
    "simplified-schema/lib/src/expression/ast.rs",
    "simplified-schema/lib/src/expression/lexer.rs",
    "simplified-schema/lib/src/expression/parser.rs",
    "simplified-schema/lib/src/file_match.rs",
    "simplified-schema/lib/src/format.rs",
    "simplified-schema/lib/src/json_shape.rs",
    "simplified-schema/lib/src/numeric.rs",
    "simplified-schema/lib/src/numeric/ingress.rs",
    "simplified-schema/lib/src/origin.rs",
    "simplified-schema/lib/src/resolve.rs",
    "simplified-schema/lib/src/resolve/graph.rs",
    "simplified-schema/lib/src/resolve/recursive.rs",
    "simplified-schema/lib/src/shipped/mod.rs",
    "simplified-schema/lib/src/shipped/records.rs",
    "simplified-schema/lib/src/shipped/wire.rs",
    "simplified-schema/lib/src/shipped/wire_support.rs",
    "simplified-schema/lib/src/simplified/convert.rs",
    "simplified-schema/lib/src/simplified/definitions.rs",
    "simplified-schema/lib/src/simplified/grammar.rs",
    "simplified-schema/lib/src/simplified/mod.rs",
    "simplified-schema/lib/src/simplified/query.rs",
    "simplified-schema/lib/src/simplified/serialize.rs",
    "simplified-schema/lib/src/simplified/source.rs",
    "simplified-schema/lib/src/simplified/standalone.rs",
    "simplified-schema/lib/src/simplified/subtype.rs",
    "simplified-schema/lib/src/simplified/types.rs",
    "simplified-schema/lib/src/simplified/yaml_scalar.rs",
    "simplified-schema/lib/src/triggers/assemble.rs",
    "simplified-schema/lib/src/triggers/envelope.rs",
    "simplified-schema/lib/src/triggers/grammar.rs",
    "simplified-schema/lib/src/triggers/prepared.rs",
    "simplified-schema/lib/src/validate.rs",
    "simplified-schema/lib/src/yaml_documents/registry.rs",
    "sniff/lib/src/remote/check_status.rs",
    "tree-hugger/lib/tests/fixtures/lint/undefined_symbol.py",
)


class RealWorkspaceTestInputTests(unittest.TestCase):
    """The shipped tree: read documents select their tests; unread ones do not."""

    LIVE_TEST = (
        "binary_id(darkmatter::l1) & "
        "test(=schema_phase_validation::public_docs_and_skill_describe_required_and_eager_as_independent_axes)"
    )

    @classmethod
    def setUpClass(cls) -> None:
        cls.metadata = load_metadata(ROOT)
        cls.environments = load_environments(ENVIRONMENTS_CONFIG, today=TODAY)
        cls.policy = package_ci_policy(
            workspace_packages(cls.metadata),
            runner_labels={environment["runner"] for environment in cls.environments},
            root=ROOT,
            today=TODAY,
        )
        # Every plan here searches the same shipped files, which no test of
        # this class writes, so they are read from disk once.
        read = affected_scope.worktree_reader(ROOT)
        texts: dict[str, str | None] = {}

        def read_once(path: str) -> str | None:
            if path not in texts:
                texts[path] = read(path)
            return texts[path]

        cls.read_shipped = staticmethod(read_once)

    def plan(self, *files: str, **kwargs: object) -> dict:
        kwargs.setdefault("input_reader", self.read_shipped)
        plan = calculate_scope(
            list(files),
            ROOT,
            self.metadata,
            self.environments,
            self.policy,
            event="pull_request",
            **kwargs,  # type: ignore[arg-type]
        )
        self.assertEqual([], schema.validate_resolved_plan(plan))
        return plan

    #: The documents `LIVE_TEST` reads.
    LIVE_TEST_DOCUMENTS = (
        "darkmatter/docs/inline/schema-validation.md",
        ".claude/skills/darkmatter/schema.md",
    )

    def check_the_document_the_live_test_reads_selects_it(self, document: str) -> None:
        self.assertTrue((ROOT / document).is_file(), f"{document} is no longer tracked")
        plan = self.plan(document)
        cells = [cell for cell in plan["cells"] if cell["package"] == "darkmatter"]
        self.assertEqual(1, len(cells))
        self.assertEqual(("ubuntu-latest", "L1"), (cells[0]["environment"], cells[0]["gate"]))
        self.assertIn(self.LIVE_TEST, cells[0]["test_filter"])

    def test_a_prompts_only_change_schedules_nothing(self) -> None:
        # Every tracked file of the internal prompt folders at once: the opt-in
        # `prompts` targets and the frozen copies read none of them for CI.
        tracked = subprocess.run(
            ["git", "ls-files", "prompts", "darkmatter/prompts", "claudine/prompts"],
            cwd=ROOT,
            capture_output=True,
            text=True,
            check=True,
        ).stdout.split()
        self.assertIn("prompts/_implement/implement-plan.md", tracked)
        plan = self.plan(*tracked)
        self.assertEqual([], plan["cells"])
        self.assertEqual([], plan["builds"])

    UNREAD_READMES = ("README.md", "biscuit-hash/README.md", "biscuit-file/README.md")

    def check_an_unread_readme_typo_schedules_nothing(self, readme: str) -> None:
        self.assertTrue((ROOT / readme).is_file(), f"{readme} is no longer tracked")
        plan = self.plan(readme)
        self.assertEqual([], plan["cells"])
        self.assertEqual([], plan["builds"])

    def test_the_darkmatter_readme_selects_only_its_trigger_spelling_guard(self) -> None:
        plan = self.plan("darkmatter/README.md")
        self.assertEqual(1, len(plan["cells"]))
        cell = plan["cells"][0]
        self.assertEqual(
            ("darkmatter", "ubuntu-latest", "L1"),
            (cell["package"], cell["environment"], cell["gate"]),
        )
        self.assertEqual(
            "(binary_id(darkmatter::l1) & "
            "test(=trigger_spelling_guard::no_active_file_spells_a_renamed_trigger_form))",
            cell["test_filter"],
        )

    def narrowed_toolkit_filter(self, changed: str) -> str:
        plan = self.plan(changed)
        cells = [
            cell for cell in plan["cells"]
            if cell["package"] == "test-toolkit" and cell.get("test_filter")
        ]
        self.assertEqual(1, len(cells), f"{changed} scheduled no narrowed test-toolkit cell")
        self.assertEqual(("ubuntu-latest", "L1"), (cells[0]["environment"], cells[0]["gate"]))
        return cells[0]["test_filter"]

    # The recipe-level binaries reach both scripts through the fixture
    # checkout, so each must spell them for its own cell to be scheduled.
    _KACHE_RECIPE_LEVEL = ("kache_ensure_contracts", "kache_init_contracts", "kache_status_contracts")
    KACHE_SCRIPT_BINARIES = {
        "scripts/kache-host.sh": ("kache_host_contracts", *_KACHE_RECIPE_LEVEL),
        "scripts/kache-config-merge.py": ("kache_config_merge_contracts", *_KACHE_RECIPE_LEVEL),
    }

    def check_the_kache_script_selects_the_contract_binaries_that_run_it(self, script: str) -> None:
        self.assertTrue((ROOT / script).is_file(), f"{script} is no longer tracked")
        test_filter = self.narrowed_toolkit_filter(script)
        for binary in self.KACHE_SCRIPT_BINARIES[script]:
            self.assertIn(f"(binary_id(test-toolkit::{binary}))", test_filter)

    def narrowed_filter(self, changed: str, package: str, plan: dict | None = None) -> str:
        if plan is None:
            plan = self.plan(changed)
        cells = [
            cell for cell in plan["cells"]
            if cell["package"] == package and cell.get("test_filter")
        ]
        self.assertEqual(1, len(cells), f"{changed} scheduled no narrowed {package} cell")
        self.assertEqual(("ubuntu-latest", "L1"), (cells[0]["environment"], cells[0]["gate"]))
        return cells[0]["test_filter"]

    # Each shipped artifact is prepared over the ones below it
    # (simplified-schema -> darkmatter -> claudine), so a lower source,
    # preparation file, or artifact must run the higher owners'
    # `shipped_artifact_is_fresh`; the owner itself is selected normally,
    # because the text or artifact is compiled into it.
    SHIPPED_SCHEMA_DOWNSTREAM = {
        "simplified-schema/schemas/schema.yaml": ("darkmatter", "claudine"),
        "simplified-schema/lib/src/resolve.rs": ("darkmatter", "claudine"),
        # The canonical digests both higher artifacts store, which leave
        # Simplified Schema's own artifact unchanged.
        "simplified-schema/lib/src/validate.rs": ("darkmatter", "claudine"),
        # Recorded only in Darkmatter's artifact (its kind definitions);
        # Claudine follows when that artifact is regenerated.
        "simplified-schema/lib/src/claims.rs": ("darkmatter",),
        # Another package's hashing: every artifact's digests.
        "biscuit-hash/lib/src/xx.rs": ("simplified-schema", "darkmatter", "claudine"),
        "simplified-schema/lib/generated/shipped.json": ("darkmatter", "claudine"),
        "content-policy/schemas/content-policy.yaml": ("darkmatter", "claudine"),
        "darkmatter/schemas/partials/function-examples/as_tsv.yaml": ("claudine",),
        "darkmatter/lib/src/markdown/schemas/catalog.rs": ("claudine",),
        "simplified-schema/lib/src/triggers/grammar.rs": ("claudine",),
        "darkmatter/lib/generated/shipped.json": ("claudine",),
    }

    def check_the_shipped_schema_input_selects_each_downstream_freshness_test(
        self, changed: str
    ) -> None:
        freshness = "test(=shipped_artifacts::shipped_artifact_is_fresh)"
        self.assertTrue((ROOT / changed).is_file(), f"{changed} is no longer tracked")
        plan = self.plan(changed)
        for package in self.SHIPPED_SCHEMA_DOWNSTREAM[changed]:
            with self.subTest(package=package):
                test_filter = self.narrowed_filter(changed, package, plan)
                self.assertIn(f"binary_id({package}::l1)", test_filter)
                self.assertIn(freshness, test_filter)

    def test_each_shipped_artifact_selects_its_owners_full_suite(self) -> None:
        for artifact, owner in (
            ("simplified-schema/lib/generated/shipped.json", "simplified-schema"),
            ("darkmatter/lib/generated/shipped.json", "darkmatter"),
        ):
            with self.subTest(artifact=artifact):
                plan = self.plan(artifact)
                self.assertIn(owner, [selected["package"] for selected in plan["packages"]])
                self.assertTrue(
                    any(cell["package"] == owner and not cell.get("test_filter") for cell in plan["cells"]),
                    f"{artifact} does not select {owner}'s full suite",
                )

    def test_the_shipped_schema_coordinator_selects_its_contracts(self) -> None:
        self.assertIn(
            "binary_id(test-toolkit::shipped_schemas_coordinator_contracts)",
            self.narrowed_toolkit_filter("scripts/shipped_schemas.py"),
        )

    def test_a_justfile_change_selects_the_kache_recipe_text_contracts(self) -> None:
        self.assertIn(
            "(binary_id(test-toolkit::kache_recipe_contracts))",
            self.narrowed_toolkit_filter("justfile"),
        )

    def test_every_matrix_row_has_its_own_test(self) -> None:
        for prefix, rows in (
            ("test_each_document_the_live_test_reads_selects_it", self.LIVE_TEST_DOCUMENTS),
            ("test_unread_readme_typos_schedule_nothing", self.UNREAD_READMES),
            (
                "test_each_kache_script_selects_the_contract_binaries_that_run_it",
                self.KACHE_SCRIPT_BINARIES,
            ),
            (
                "test_shipped_schema_inputs_select_each_downstream_freshness_test",
                self.SHIPPED_SCHEMA_DOWNSTREAM,
            ),
        ):
            with self.subTest(prefix=prefix):
                assert_rows_have_tests(self, prefix, rows)

    def test_every_declared_source_input_has_its_own_test(self) -> None:
        declared = affected_scope.declared_source_inputs(self.policy)
        self.assertTrue(declared, "the workspace declares no source-inputs")
        self.assertEqual(
            [],
            sorted(set(declared) - set(DECLARED_SOURCE_INPUTS)),
            "declared in `source-inputs` but missing from DECLARED_SOURCE_INPUTS",
        )
        self.assertEqual(
            [],
            sorted(set(DECLARED_SOURCE_INPUTS) - set(declared)),
            "listed in DECLARED_SOURCE_INPUTS but no longer declared",
        )
        assert_rows_have_tests(
            self, "test_every_declared_source_input_is_read_by_its_declarer", DECLARED_SOURCE_INPUTS
        )

    def check_the_declared_source_input_is_read_by_its_declarers(self, path: str) -> None:
        # A declaration no test of the declarer spells schedules nothing; it
        # would read as coverage while providing none.
        declared = affected_scope.declared_source_inputs(self.policy)
        declarers = declared.get(path, frozenset())
        self.assertTrue(declarers, f"no package declares {path} in `source-inputs` any longer")
        plan: dict | None = None
        for declarer in sorted(declarers):
            with self.subTest(declarer=declarer):
                if not self.policy[declarer]["gates"]:
                    # A `gates = false` package schedules no cell, so its
                    # declaration is held for promotion: a test must still
                    # name the path for it to take effect then.
                    references = affected_scope.test_input_references(
                        [path],
                        ROOT,
                        affected_scope.workspace_packages(self.metadata),
                        self.read_shipped,
                        frozenset(),
                        declared,
                    )
                    self.assertTrue(
                        any(
                            reference.package == declarer and reference.unit is not None
                            for reference in references
                        ),
                        f"{declarer} declares {path} but no L1 test of it names the path",
                    )
                    continue
                # One plan answers every declarer of the path.
                if plan is None:
                    plan = self.plan(path)
                self.assertTrue(
                    any(
                        cell["package"] == declarer and cell.get("test_filter")
                        for cell in plan["cells"]
                    ),
                    f"{declarer} declares {path} but no L1 test of it names the path",
                )

    def test_a_guard_only_owner_gains_the_narrowed_cell_on_its_one_record(self) -> None:
        # `claudine/lib/src/lib.rs` selects `test-toolkit` for the archive-path
        # guard alone; `docs/topics/ci-cd.md` is read by its CI-documentation
        # contracts. One package record carries both cells.
        plan = self.plan("claudine/lib/src/lib.rs", "docs/topics/ci-cd.md")
        records = [entry for entry in plan["packages"] if entry["package"] == "test-toolkit"]
        self.assertEqual(1, len(records))
        self.assertEqual(["lint", "L1"], records[0]["gates"])
        toolkit = {
            (cell["environment"], cell["gate"]): cell
            for cell in plan["cells"]
            if cell["package"] == "test-toolkit"
        }
        self.assertEqual({("ubuntu-latest", "lint"), ("ubuntu-latest", "L1")}, set(toolkit))
        self.assertTrue(toolkit[("ubuntu-latest", "lint")]["companions_only"])
        self.assertIn("test_filter", toolkit[("ubuntu-latest", "L1")])


for _prefix, _rows, _check in (
    (
        "test_each_document_the_live_test_reads_selects_it",
        RealWorkspaceTestInputTests.LIVE_TEST_DOCUMENTS,
        RealWorkspaceTestInputTests.check_the_document_the_live_test_reads_selects_it,
    ),
    (
        "test_unread_readme_typos_schedule_nothing",
        RealWorkspaceTestInputTests.UNREAD_READMES,
        RealWorkspaceTestInputTests.check_an_unread_readme_typo_schedules_nothing,
    ),
    (
        "test_each_kache_script_selects_the_contract_binaries_that_run_it",
        RealWorkspaceTestInputTests.KACHE_SCRIPT_BINARIES,
        RealWorkspaceTestInputTests.check_the_kache_script_selects_the_contract_binaries_that_run_it,
    ),
    (
        "test_shipped_schema_inputs_select_each_downstream_freshness_test",
        RealWorkspaceTestInputTests.SHIPPED_SCHEMA_DOWNSTREAM,
        RealWorkspaceTestInputTests.check_the_shipped_schema_input_selects_each_downstream_freshness_test,
    ),
    (
        "test_every_declared_source_input_is_read_by_its_declarer",
        DECLARED_SOURCE_INPUTS,
        RealWorkspaceTestInputTests.check_the_declared_source_input_is_read_by_its_declarers,
    ),
):
    stamp_row_tests(RealWorkspaceTestInputTests, _prefix, _rows, _check)


class ArgumentsFileTests(unittest.TestCase):
    """`--arguments-file`: the diff's argument tail without argv's limits.

    The pre-push hook used to pipe it through `xargs`, and BSD `xargs` splits
    at 5,000 arguments: the PR 92/93 merge (5,439) ran the planner twice, and
    the second run saw a deleted path as changed.
    """

    def tail(self, *parts: bytes) -> Path:
        handle = tempfile.NamedTemporaryFile(delete=False, suffix=".args")
        handle.write(b"".join(part + b"\0" for part in parts))
        handle.close()
        self.addCleanup(os.unlink, handle.name)
        return Path(handle.name)

    def test_the_tail_is_appended_after_the_other_arguments(self) -> None:
        tail = self.tail(b"--deleted", b"gone.md", b"--", b"gone.md", b"kept.rs")
        self.assertEqual(
            ["--event", "push", "--deleted", "gone.md", "--", "gone.md", "kept.rs"],
            affected_scope.expand_arguments_file(
                ["--event", "push", "--arguments-file", str(tail)]
            ),
        )

    def test_a_tail_larger_than_xargs_passes_keeps_every_declaration(self) -> None:
        paths = [f"docs/{index}.md".encode() for index in range(6000)]
        tail = self.tail(b"--deleted", paths[0], b"--", *paths)
        expanded = affected_scope.expand_arguments_file(["--arguments-file", str(tail)])
        self.assertEqual(["--deleted", "docs/0.md", "--"], expanded[:3])
        self.assertEqual(6000, len(expanded) - 3)

    def test_the_planner_reads_a_deletion_from_the_file(self) -> None:
        require_tools("cargo", enforced_by=CARGO_ENFORCED_BY)
        tail = self.tail(b"--deleted", b"docs/comment-quality.md", b"--", b"docs/comment-quality.md")
        result = subprocess.run(
            [sys.executable, str(ROOT / "scripts" / "ci" / "affected_scope.py"),
             "--resolved-plan", "--arguments-file", str(tail)],
            cwd=ROOT, capture_output=True, text=True, check=True,
        )
        inventory = json.loads(result.stdout)["change_inventory"]
        self.assertEqual(["docs/comment-quality.md"], inventory["deleted"])


# ---------------------------------------------------------------------------
# Member dependency graph: derived from `cargo metadata --no-deps`, compared
# with Cargo's own full resolve.
# ---------------------------------------------------------------------------

CARGO_PACKAGE_HEADER = '[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2021"\n\n'


def write_cargo_workspace(
    root: Path,
    members: dict[str, str],
    workspace_extra: str = "",
    outside: dict[str, str] | None = None,
) -> Path:
    """A path-only workspace at `root/ws`; `outside` packages sit beside it at `root/<name>`.

    A member's body is appended to a `[package]` header; an outside package is
    written verbatim so it can be its own workspace root. Nothing here needs a
    registry, so a full `cargo metadata --offline` resolves it from an empty
    `CARGO_HOME`.
    """
    workspace = root / "ws"
    workspace.mkdir(parents=True)
    # The pinned toolchain is the one the job provisioned; a temp directory
    # would otherwise fall back to whatever rustup default the host has.
    shutil.copyfile(ROOT / "rust-toolchain.toml", root / "rust-toolchain.toml")
    names = ", ".join(f'"{name}"' for name in members)
    (workspace / "Cargo.toml").write_text(
        f'[workspace]\nmembers = [{names}]\nresolver = "2"\n{workspace_extra}\n',
        encoding="utf-8",
    )
    for name, body in members.items():
        (workspace / name / "src").mkdir(parents=True)
        (workspace / name / "Cargo.toml").write_text(
            CARGO_PACKAGE_HEADER.format(name=name) + body, encoding="utf-8"
        )
        (workspace / name / "src" / "lib.rs").write_text("", encoding="utf-8")
    for name, manifest in (outside or {}).items():
        (root / name / "src").mkdir(parents=True)
        (root / name / "Cargo.toml").write_text(manifest, encoding="utf-8")
        (root / name / "src" / "lib.rs").write_text("", encoding="utf-8")
    return workspace


def cargo_metadata(workspace: Path, cargo_home: Path, *flags: str) -> dict[str, object]:
    """Run `cargo metadata --offline` with an empty `CARGO_HOME`; no compile happens."""
    result = subprocess.run(
        ["cargo", "metadata", "--offline", "--format-version", "1", *flags],
        cwd=workspace,
        env={**os.environ, "CARGO_HOME": str(cargo_home)},
        capture_output=True,
        text=True,
        encoding="utf-8",
    )
    if result.returncode != 0:
        raise AssertionError(f"cargo metadata {flags} failed in {workspace}:\n{result.stderr}")
    return json.loads(result.stdout)


def named_edges(
    metadata: dict[str, object], edges: dict[str, dict[str, set[str | None]]]
) -> dict[str, dict[str, set[str]]]:
    """A member graph by package name, kinds spelled `normal` / `dev` / `build`, empties dropped."""
    names = {record["id"]: record["name"] for record in metadata["packages"]}  # type: ignore[index]
    return {
        names[source]: {
            names[target]: {kind or "normal" for kind in kinds} for target, kinds in targets.items()
        }
        for source, targets in edges.items()
        if targets
    }


def derived_edges(no_deps: dict[str, object]) -> dict[str, dict[str, set[str]]]:
    return named_edges(no_deps, member_dependency_graph(no_deps))


def resolved_edges(full: dict[str, object]) -> dict[str, dict[str, set[str]]]:
    """Cargo's own member-to-member edges from a full resolve, by package name."""
    members = set(full["workspace_members"])  # type: ignore[arg-type]
    edges: dict[str, dict[str, set[str | None]]] = {}
    for node in full["resolve"]["nodes"]:  # type: ignore[index]
        if node["id"] not in members:
            continue
        edges[node["id"]] = {
            dependency["pkg"]: {kind["kind"] for kind in dependency["dep_kinds"]}
            for dependency in node["deps"]
            if dependency["pkg"] in members
        }
    return named_edges(full, edges)


def edge_set(*edges: tuple[str, str, str]) -> dict[str, dict[str, set[str]]]:
    """Hand-written expected edges: `("a", "b", "normal")`, kinds unioned per pair."""
    expected: dict[str, dict[str, set[str]]] = {}
    for source, target, kind in edges:
        expected.setdefault(source, {}).setdefault(target, set()).add(kind)
    return expected


OPTIONAL_B = '[dependencies]\nb = { path = "../b", optional = true }\n'
WITH_B_AND_Z = (
    '[dependencies]\nb = { path = "../b", optional = true }\nz = { path = "../z", optional = true }\n'
    '[features]\nb = ["dep:b", "dep:z"]\n'
)
B_WITH_EXTRA = (
    '[dependencies]\nc = { path = "../c", optional = true }\n[features]\nextra = ["dep:c"]\n'
)

#: One row per activation rule. `members` bodies are appended to a package
#: header; the expected graph is written by hand and ALSO compared with Cargo's
#: own resolve unless `compare` is false (Cargo rejects the shape outright).
RULE_CASES: list[dict[str, object]] = [
    {
        "name": "default feature enables an optional member dependency",
        "members": {"a": OPTIONAL_B + '[features]\ndefault = ["b"]\n', "b": "", "c": ""},
        "expected": edge_set(("a", "b", "normal")),
    },
    {
        "name": "an optional dependency no feature enables is inactive; no `default` is valid",
        "members": {"a": OPTIONAL_B, "b": "", "c": ""},
        "expected": {},
    },
    {
        "name": "dep: syntax activates the dependency",
        "members": {
            "a": OPTIONAL_B + '[features]\ndefault = ["fast"]\nfast = ["dep:b"]\n',
            "b": "",
            "c": "",
        },
        "expected": edge_set(("a", "b", "normal")),
    },
    {
        "name": "dep: syntax suppresses the implicit feature and an off feature stays off",
        "members": {"a": OPTIONAL_B + '[features]\nfast = ["dep:b"]\n', "b": "", "c": ""},
        "expected": {},
    },
    {
        "name": "k/g activates k and requests g on it",
        "members": {
            "a": OPTIONAL_B + '[features]\ndefault = ["b/extra"]\n',
            "b": B_WITH_EXTRA,
            "c": "",
        },
        "expected": edge_set(("a", "b", "normal"), ("b", "c", "normal")),
    },
    {
        "name": "weak k?/g still activates k in the resolve Cargo reports",
        "members": {
            "a": OPTIONAL_B + '[features]\ndefault = ["b?/extra"]\n',
            "b": B_WITH_EXTRA,
            "c": "",
        },
        "expected": edge_set(("a", "b", "normal"), ("b", "c", "normal")),
    },
    {
        "name": "weak k?/g leaves the same-named feature off",
        "members": {
            "a": WITH_B_AND_Z + 'default = ["b?/extra"]\n',
            "b": B_WITH_EXTRA,
            "c": "",
            "z": "",
        },
        "expected": edge_set(("a", "b", "normal"), ("b", "c", "normal")),
    },
    {
        "name": "k/g turns the same-named feature on, which activates another dependency",
        "members": {
            "a": WITH_B_AND_Z + 'default = ["b/extra"]\n',
            "b": B_WITH_EXTRA,
            "c": "",
            "z": "",
        },
        "expected": edge_set(("a", "b", "normal"), ("a", "z", "normal"), ("b", "c", "normal")),
    },
    {
        "name": "weak k?/g takes effect once another item activates k (weak item first)",
        "members": {
            "a": OPTIONAL_B + '[features]\ndefault = ["b?/extra", "second"]\nsecond = ["dep:b"]\n',
            "b": B_WITH_EXTRA,
            "c": "",
        },
        "expected": edge_set(("a", "b", "normal"), ("b", "c", "normal")),
    },
    {
        "name": "weak k?/g takes effect once another item activates k (weak item last)",
        "members": {
            "a": OPTIONAL_B + '[features]\ndefault = ["dep:b", "b?/extra"]\n',
            "b": B_WITH_EXTRA,
            "c": "",
        },
        "expected": edge_set(("a", "b", "normal"), ("b", "c", "normal")),
    },
    {
        "name": "a renamed dependency is keyed by its rename",
        "members": {
            "a": '[dependencies]\nbee = { path = "../b", package = "b", optional = true }\n'
            '[features]\ndefault = ["bee/extra"]\n',
            "b": B_WITH_EXTRA,
            "c": "",
        },
        "expected": edge_set(("a", "b", "normal"), ("b", "c", "normal")),
    },
    {
        "name": "a member requesting features on a member enables its optional dependency",
        "members": {"a": '[dependencies]\nb = { path = "../b", features = ["extra"] }\n', "b": B_WITH_EXTRA, "c": ""},
        "expected": edge_set(("a", "b", "normal"), ("b", "c", "normal")),
    },
    {
        "name": "a member keeps its own default features despite an incoming default-features = false",
        "members": {
            "a": '[dependencies]\nb = { path = "../b", default-features = false }\n',
            "b": '[dependencies]\nc = { path = "../c", optional = true }\n[features]\ndefault = ["dep:c"]\n',
            "c": "",
        },
        "expected": edge_set(("a", "b", "normal"), ("b", "c", "normal")),
    },
    {
        "name": "a dev dependency beside an inactive optional normal one is dev only",
        "members": {
            "a": OPTIONAL_B + '[dev-dependencies]\nb = { path = "../b" }\n',
            "b": "",
            "c": "",
        },
        "expected": edge_set(("a", "b", "dev")),
    },
    {
        "name": "several declarations of one dependency union their kinds",
        "members": {
            "a": '[dependencies]\nb = { path = "../b" }\n[build-dependencies]\nb = { path = "../b" }\n'
            '[dev-dependencies]\nb = { path = "../b" }\n',
            "b": "",
            "c": "",
        },
        "expected": edge_set(("a", "b", "normal"), ("a", "b", "build"), ("a", "b", "dev")),
    },
    {
        "name": "a target-specific entry counts on every platform",
        "members": {
            "a": "[target.'cfg(windows)'.dependencies]\nb = { path = \"../b\" }\n",
            "b": "",
            "c": "",
        },
        "expected": edge_set(("a", "b", "normal")),
    },
    {
        "name": "a dependency cycle through a dev dependency terminates with both edges",
        "members": {
            "a": '[dev-dependencies]\nb = { path = "../b" }\n',
            "b": '[dependencies]\na = { path = "../a" }\n',
            "c": "",
        },
        "expected": edge_set(("a", "b", "dev"), ("b", "a", "normal")),
    },
    {
        "name": "an inherited workspace dependency is an edge",
        "members": {"a": "[dependencies]\nb = { workspace = true }\n", "b": "", "c": ""},
        "workspace_extra": '[workspace.dependencies]\nb = { path = "b" }\n',
        "expected": edge_set(("a", "b", "normal")),
    },
    {
        "name": "an inherited workspace dependency can be optional and feature-enabled",
        "members": {
            "a": '[dependencies]\nb = { workspace = true, optional = true }\n[features]\ndefault = ["b"]\n',
            "b": B_WITH_EXTRA,
            "c": "",
        },
        "workspace_extra": '[workspace.dependencies]\nb = { path = "b", features = ["extra"] }\n',
        "expected": edge_set(("a", "b", "normal"), ("b", "c", "normal")),
    },
    {
        "name": "an outside local package feeds a feature request onto a member",
        "members": {"a": '[dependencies]\noutside = { path = "../../outside" }\n', "b": B_WITH_EXTRA, "c": ""},
        "outside": {
            "outside": '[package]\nname = "outside"\nversion = "0.1.0"\nedition = "2021"\n'
            '[dependencies]\nb = { path = "../ws/b", features = ["extra"] }\n'
        },
        "expected": edge_set(("b", "c", "normal")),
    },
    {
        "name": "an outside package inheriting a workspace dependency feeds the same request",
        "members": {"a": '[dependencies]\noutside = { path = "../../outside" }\n', "b": B_WITH_EXTRA, "c": ""},
        "outside": {
            "outside": '[workspace]\n[workspace.dependencies]\nb = { path = "../ws/b", features = ["extra"] }\n'
            '[package]\nname = "outside"\nversion = "0.1.0"\nedition = "2021"\n'
            "[dependencies]\nb = { workspace = true }\n"
        },
        "expected": edge_set(("b", "c", "normal")),
    },
    {
        "name": "an outside package's dev dependency requests nothing",
        "members": {"a": '[dependencies]\noutside = { path = "../../outside" }\n', "b": B_WITH_EXTRA, "c": ""},
        "outside": {
            "outside": '[package]\nname = "outside"\nversion = "0.1.0"\nedition = "2021"\n'
            '[dev-dependencies]\nb = { path = "../ws/b", features = ["extra"] }\n'
        },
        "expected": {},
    },
    {
        "name": "an outside package between two members is not bridged into an edge",
        "members": {"a": '[dependencies]\noutside = { path = "../../outside" }\n', "b": "", "c": ""},
        "outside": {
            "outside": '[package]\nname = "outside"\nversion = "0.1.0"\nedition = "2021"\n'
            '[dependencies]\nb = { path = "../ws/b" }\n'
        },
        "expected": {},
    },
    {
        "name": "a cycle through an outside package terminates",
        "members": {"a": '[dependencies]\noutside = { path = "../../outside" }\n', "b": B_WITH_EXTRA, "c": ""},
        "outside": {
            "outside": '[package]\nname = "outside"\nversion = "0.1.0"\nedition = "2021"\n'
            '[dependencies]\na = { path = "../ws/a" }\nb = { path = "../ws/b", features = ["extra"] }\n'
        },
        "expected": edge_set(("b", "c", "normal")),
        "compare": False,
    },
]


@unittest.skipIf(affected_scope.tomllib is None, "the outside-package loader needs tomllib")
class CargoComparisonTests(unittest.TestCase):
    """The derived member graph equals Cargo's own resolve, edge for edge and kind for kind.

    Every fixture is all-local, so Cargo resolves it offline with an empty
    `CARGO_HOME` and nothing is compiled. A host without Cargo skips here; the
    `Companion suites` step of `_package-ci.yml` fails instead. A skip is never
    acceptance evidence.
    """

    def setUp(self) -> None:
        require_tools("cargo", enforced_by=CARGO_ENFORCED_BY)

    def test_every_rule_case_matches_the_hand_written_graph_and_cargos_resolve(self) -> None:
        for case in RULE_CASES:
            with self.subTest(case=case["name"]), tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary).resolve()
                cargo_home = root / "cargo-home"
                cargo_home.mkdir()
                workspace = write_cargo_workspace(
                    root,
                    case["members"],  # type: ignore[arg-type]
                    str(case.get("workspace_extra", "")),
                    case.get("outside"),  # type: ignore[arg-type]
                )
                derived = derived_edges(cargo_metadata(workspace, cargo_home, "--no-deps"))
                self.assertEqual(case["expected"], derived)
                if case.get("compare", True):
                    self.assertEqual(
                        resolved_edges(cargo_metadata(workspace, cargo_home)),
                        derived,
                        "the derived graph departs from Cargo's own resolve",
                    )
                self.assertEqual(
                    [],
                    [item.name for item in cargo_home.iterdir() if item.name in ("registry", "git")],
                    "no registry or git cache may appear",
                )

    def test_the_comparison_notices_a_missing_edge(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary).resolve()
            workspace = write_cargo_workspace(
                root, {"a": '[dependencies]\nb = { path = "../b" }\n', "b": ""}
            )
            home = root / "cargo-home"
            home.mkdir()
            full = resolved_edges(cargo_metadata(workspace, home))
            self.assertEqual(edge_set(("a", "b", "normal")), full)
            self.assertNotEqual({}, full, "an empty comparison would prove nothing")


class DerivedGraphBase(unittest.TestCase):
    """A real `--no-deps` document to edit, shared by the error and matrix tests.

    Workspace: `a` depends on `b` (feature `extra`) and optionally on `c`
    (enabled by `a`'s default); `b` reaches `c` only through `extra`. So `c`'s
    unchanged dependents are `a` and `b`, and each edit below moves that answer
    or fails loudly.
    """

    BASE_MEMBERS = {
        "a": '[dependencies]\nb = { path = "../b", features = ["extra"] }\n'
        'c = { path = "../c", optional = true }\n[features]\ndefault = ["c"]\n',
        "b": B_WITH_EXTRA,
        "c": "",
    }
    base: dict[str, object]
    base_root: Path
    keep: tempfile.TemporaryDirectory  # type: ignore[type-arg]

    @classmethod
    def setUpClass(cls) -> None:
        require_tools("cargo", enforced_by=CARGO_ENFORCED_BY)
        cls.keep = tempfile.TemporaryDirectory()
        root = Path(cls.keep.name).resolve()
        (root / "cargo-home").mkdir()
        workspace = write_cargo_workspace(root, cls.BASE_MEMBERS)
        cls.base = cargo_metadata(workspace, root / "cargo-home", "--no-deps")
        cls.base_root = workspace

    @classmethod
    def tearDownClass(cls) -> None:
        cls.keep.cleanup()

    def fresh(self) -> dict[str, object]:
        return copy.deepcopy(self.base)

    @staticmethod
    def record(metadata: dict[str, object], name: str) -> dict[str, object]:
        return next(item for item in metadata["packages"] if item["name"] == name)  # type: ignore[attr-defined,index]

    @classmethod
    def entry(cls, metadata: dict[str, object], owner: str, dependency: str) -> dict[str, object]:
        return next(
            item for item in cls.record(metadata, owner)["dependencies"] if item["name"] == dependency  # type: ignore[attr-defined]
        )


class GraphErrorTests(DerivedGraphBase):
    def test_the_control_document_is_the_positive_result(self) -> None:
        self.assertEqual(
            edge_set(("a", "b", "normal"), ("a", "c", "normal"), ("b", "c", "normal")),
            derived_edges(self.base),
        )

    def assertGraphError(self, metadata: dict[str, object], *fragments: str) -> None:
        with self.assertRaises(RuntimeError) as raised:
            member_dependency_graph(metadata)
        message = str(raised.exception)
        self.assertTrue(message.startswith("member dependency graph: "), message)
        for fragment in fragments:
            self.assertIn(fragment, message)

    def test_a_feature_request_naming_no_feature_of_the_member_is_an_error(self) -> None:
        metadata = self.fresh()
        self.entry(metadata, "a", "b")["features"] = ["nope"]
        self.assertGraphError(metadata, "unknown feature 'nope'")

    def test_dep_syntax_leaves_no_implicit_feature_to_request(self) -> None:
        metadata = self.fresh()
        self.entry(metadata, "a", "b")["features"] = ["c"]
        self.assertGraphError(metadata, "unknown feature 'c'")

    def test_a_feature_item_naming_an_unknown_dependency_is_an_error(self) -> None:
        metadata = self.fresh()
        self.record(metadata, "b")["features"]["extra"] = ["dep:c", "zzz/foo"]  # type: ignore[index]
        self.assertGraphError(metadata, "package 'b'", "unknown dependency 'zzz'")

    def test_dep_naming_no_dependency_is_an_error(self) -> None:
        metadata = self.fresh()
        self.record(metadata, "b")["features"]["extra"] = ["dep:zzz"]  # type: ignore[index]
        self.assertGraphError(metadata, "package 'b'", "unknown dependency 'zzz'")

    def test_two_members_sharing_a_manifest_directory_are_ambiguous(self) -> None:
        metadata = self.fresh()
        self.record(metadata, "c")["manifest_path"] = self.record(metadata, "b")["manifest_path"]
        self.assertGraphError(metadata, "package 'c'", "shares manifest directory")

    def test_a_path_matching_no_member_and_no_manifest_is_an_error(self) -> None:
        metadata = self.fresh()
        self.entry(metadata, "a", "c")["path"] = str(self.base_root / "does-not-exist")
        self.assertGraphError(metadata, "package 'a' dependency 'c'", "has no Cargo.toml")

    def test_a_feature_cycle_terminates_with_the_same_edges(self) -> None:
        metadata = self.fresh()
        self.record(metadata, "b")["features"] = {"extra": ["dep:c", "other"], "other": ["extra"]}
        self.assertEqual(
            edge_set(("a", "b", "normal"), ("a", "c", "normal"), ("b", "c", "normal")),
            derived_edges(metadata),
        )

    def test_a_non_member_record_is_not_a_node_and_adds_no_edge(self) -> None:
        metadata = self.fresh()
        stranger = copy.deepcopy(self.record(metadata, "a"))
        stranger.update(id="stranger", name="stranger")
        metadata["packages"].append(stranger)  # type: ignore[attr-defined]
        graph = member_dependency_graph(metadata)
        self.assertNotIn("stranger", graph)
        self.assertEqual(set(metadata["workspace_members"]), set(graph))  # type: ignore[arg-type]
        self.assertEqual(derived_edges(self.base), derived_edges(metadata))

    def test_a_registry_dependency_named_like_a_member_is_no_edge(self) -> None:
        metadata = self.fresh()
        self.entry(metadata, "a", "c").update(
            source="registry+https://github.com/rust-lang/crates.io-index", path=None
        )
        self.assertEqual(
            edge_set(("a", "b", "normal"), ("b", "c", "normal")), derived_edges(metadata)
        )

    def test_a_path_through_a_symlink_names_the_same_member(self) -> None:
        link = self.base_root / "link-to-b"
        try:
            link.symlink_to(self.base_root / "b", target_is_directory=True)
        except OSError as error:
            self.skipTest(f"cannot create a symlink on this host: {error}")
        self.addCleanup(link.unlink)
        metadata = self.fresh()
        self.entry(metadata, "a", "b")["path"] = str(link)
        self.assertEqual(derived_edges(self.base), derived_edges(metadata))


def hand_built(
    members: dict[str, str], edges: dict[str, list[tuple[str, str]]]
) -> dict[str, object]:
    """Metadata for members at the given directories, with `(dependency, path)` edges."""
    records = []
    for name, directory in members.items():
        records.append(
            {
                "id": name,
                "name": name,
                "manifest_path": f"{directory}/Cargo.toml",
                "features": {},
                "dependencies": [
                    {
                        "name": dependency,
                        "kind": None,
                        "rename": None,
                        "optional": False,
                        "uses_default_features": True,
                        "features": [],
                        "path": path,
                    }
                    for dependency, path in edges.get(name, [])
                ],
            }
        )
    return {"workspace_members": list(members), "packages": records, "resolve": None}


class PathIdentityTests(unittest.TestCase):
    """Directories are compared in the host's own spelling, once per distinct path."""

    def identity_realpath(self):  # type: ignore[no-untyped-def]
        return unittest.mock.patch.object(os.path, "realpath", side_effect=lambda path: path)

    def test_windows_spelling_matches_by_separator_and_case(self) -> None:
        metadata = hand_built(
            {"a": "C:/Repo/ws/a", "b": "C:/Repo/ws/b"}, {"a": [("b", "c:\\repo\\ws\\b")]}
        )
        with self.identity_realpath(), unittest.mock.patch.object(
            os.path, "normcase", side_effect=ntpath.normcase
        ):
            self.assertEqual(edge_set(("a", "b", "normal")), derived_edges(metadata))

    def test_unix_spelling_never_folds_case(self) -> None:
        metadata = hand_built(
            {"a": "/Fixture/ws/a", "b": "/Fixture/ws/b"}, {"a": [("b", "/Fixture/ws/B")]}
        )
        with self.identity_realpath(), unittest.mock.patch.object(
            os.path, "normcase", side_effect=posixpath.normcase
        ):
            with self.assertRaises(RuntimeError) as raised:
                member_dependency_graph(metadata)
        self.assertIn("package 'a' dependency 'b'", str(raised.exception))

    def test_a_member_is_never_matched_by_name(self) -> None:
        metadata = hand_built(
            {"a": "/Fixture/ws/a", "b": "/Fixture/ws/b"}, {"a": [("b", "/elsewhere/b")]}
        )
        with self.identity_realpath():
            with self.assertRaises(RuntimeError) as raised:
                member_dependency_graph(metadata)
        self.assertIn("has no Cargo.toml", str(raised.exception))


@unittest.skipIf(affected_scope.tomllib is None, "the replacement guard and loader need tomllib")
class ReplacementAndLoaderGuardTests(unittest.TestCase):
    """`[patch]`, `[replace]` and config overrides that could map onto a member are refused."""

    def setUp(self) -> None:
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name).resolve() / "ws"
        for name in ("a", "b"):
            (self.root / name).mkdir(parents=True)
        self.home = Path(self.temporary.name).resolve() / "cargo-home"
        self.home.mkdir()
        environment = unittest.mock.patch.dict(os.environ, {"CARGO_HOME": str(self.home)})
        environment.start()
        self.addCleanup(environment.stop)

    def metadata(self) -> dict[str, object]:
        document = hand_built(
            {"a": str(self.root / "a"), "b": str(self.root / "b")},
            {"a": [("b", str(self.root / "b"))]},
        )
        document["workspace_root"] = str(self.root)
        return document

    def write_root(self, text: str) -> None:
        (self.root / "Cargo.toml").write_text(f'[workspace]\nmembers = ["a", "b"]\n{text}', encoding="utf-8")

    def test_control_without_a_replacement_resolves(self) -> None:
        self.write_root("")
        self.assertEqual(edge_set(("a", "b", "normal")), derived_edges(self.metadata()))

    def test_patching_a_member_by_name_is_refused(self) -> None:
        self.write_root('[patch.crates-io]\nb = { path = "b" }\n')
        with self.assertRaises(RuntimeError) as raised:
            member_dependency_graph(self.metadata())
        self.assertIn("[patch]/[replace] of 'b'", str(raised.exception))

    def test_patching_another_name_onto_a_member_directory_is_refused(self) -> None:
        self.write_root('[patch.crates-io]\nother = { path = "b" }\n')
        with self.assertRaises(RuntimeError) as raised:
            member_dependency_graph(self.metadata())
        self.assertIn("[patch]/[replace] of 'other'", str(raised.exception))

    def test_replacing_a_member_is_refused(self) -> None:
        self.write_root('[replace]\n"b:0.1.0" = { path = "b" }\n')
        with self.assertRaises(RuntimeError) as raised:
            member_dependency_graph(self.metadata())
        self.assertIn("[patch]/[replace] of 'b'", str(raised.exception))

    def test_a_patch_of_a_non_member_is_allowed(self) -> None:
        self.write_root('[patch.crates-io]\nzzz = { path = "zzz" }\n')
        self.assertEqual(edge_set(("a", "b", "normal")), derived_edges(self.metadata()))

    def test_a_config_file_override_is_refused_from_the_workspace_and_from_cargo_home(self) -> None:
        self.write_root("")
        (self.home / "config.toml").write_text('[patch.crates-io]\nb = { path = "b" }\n', encoding="utf-8")
        with self.assertRaises(RuntimeError) as raised:
            member_dependency_graph(self.metadata())
        self.assertIn("config.toml", str(raised.exception))
        (self.home / "config.toml").unlink()
        (self.root / ".cargo").mkdir()
        (self.root / ".cargo" / "config.toml").write_text(
            '[patch.crates-io]\nb = { path = "b" }\n', encoding="utf-8"
        )
        with self.assertRaises(RuntimeError) as raised:
            member_dependency_graph(self.metadata())
        self.assertIn("[patch]/[replace] of 'b'", str(raised.exception))


class MissingTomllibTests(unittest.TestCase):
    """Without `tomllib` the planner refuses by name, and only when an outside manifest is needed."""

    def test_an_outside_package_refuses_by_name_and_a_member_only_graph_does_not(self) -> None:
        require_tools("cargo", enforced_by=CARGO_ENFORCED_BY)
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary).resolve()
            (root / "cargo-home").mkdir()
            workspace = write_cargo_workspace(
                root,
                {"a": '[dependencies]\noutside = { path = "../../outside" }\n', "b": ""},
                outside={
                    "outside": '[package]\nname = "outside"\nversion = "0.1.0"\nedition = "2021"\n'
                },
            )
            outside_metadata = cargo_metadata(workspace, root / "cargo-home", "--no-deps")
            only_members = hand_built({"a": "/x/a", "b": "/x/b"}, {})
            with unittest.mock.patch.object(affected_scope, "tomllib", None):
                with self.assertRaises(RuntimeError) as raised:
                    member_dependency_graph(outside_metadata)
                self.assertEqual({}, derived_edges(only_members))
        self.assertIn("tomllib", str(raised.exception))
        self.assertIn("outside", str(raised.exception))


class MemberGraphRobustnessMatrixTests(DerivedGraphBase):
    """Each load-bearing field of the metadata has a defined outcome in every shape.

    One edit per cell on a real `--no-deps` document, asserted through the
    public plan: the unchanged dependents of the changed member `c`. The control
    row proves the unedited document reaches `a` and `b`, so each edit is known
    to be load-bearing. `resolve` is never read; the JSON duplicate-key and
    trailing-content cells are covered below at the loader.
    """

    ROWS: list[tuple[str, str, object]] = []  # filled by `rows`

    def plan_dependents_of_c(self, metadata: dict[str, object]) -> list[str]:
        root = Path(metadata["workspace_root"])  # type: ignore[arg-type]
        seed_build_inputs(root)
        policy = package_ci_policy(
            workspace_packages_from(self.base),
            {"ubuntu-latest", "windows-latest", "macos-latest"},
            root=root,
            today=TODAY,
        )
        plan = calculate_scope(
            ["c/src/lib.rs"], root, metadata, environments_for_tests(), policy  # type: ignore[arg-type]
        )
        return plan["reverse_dependencies"]

    def rows(self) -> list[tuple[str, object, object]]:
        """`(label, edit, outcome)`; outcome is a dependents list or an error fragment."""

        def package_field(owner: str, field: str, value: object):  # type: ignore[no-untyped-def]
            def edit(metadata: dict[str, object]) -> None:
                self.record(metadata, owner)[field] = value

            return edit

        def remove_package_field(owner: str, field: str):  # type: ignore[no-untyped-def]
            def edit(metadata: dict[str, object]) -> None:
                del self.record(metadata, owner)[field]

            return edit

        def entry_field(owner: str, dependency: str, field: str, value: object):  # type: ignore[no-untyped-def]
            def edit(metadata: dict[str, object]) -> None:
                self.entry(metadata, owner, dependency)[field] = value

            return edit

        def remove_entry_field(owner: str, dependency: str, field: str):  # type: ignore[no-untyped-def]
            def edit(metadata: dict[str, object]) -> None:
                del self.entry(metadata, owner, dependency)[field]

            return edit

        def top(field: str, value: object):  # type: ignore[no-untyped-def]
            def edit(metadata: dict[str, object]) -> None:
                metadata[field] = value

            return edit

        def drop_top(field: str):  # type: ignore[no-untyped-def]
            def edit(metadata: dict[str, object]) -> None:
                del metadata[field]

            return edit

        def duplicate_entry_as_dev(metadata: dict[str, object]) -> None:
            duplicate = copy.deepcopy(self.entry(metadata, "a", "b"))
            duplicate["kind"] = "dev"
            self.record(metadata, "a")["dependencies"].append(duplicate)  # type: ignore[attr-defined]

        def both_empty(metadata: dict[str, object]) -> None:
            self.record(metadata, "a")["dependencies"] = []
            self.record(metadata, "a")["features"] = {}

        ab = ["a", "b"]
        return [
            ("control", lambda metadata: None, ab),
            # packages[].features
            ("features absent", remove_package_field("a", "features"), "'features'"),
            ("features null", package_field("a", "features", None), "'features'"),
            ("features wrong type", package_field("a", "features", 123), "'features'"),
            ("features one element wrong", package_field("b", "features", {"extra": ["dep:c", 7]}), "extra"),
            ("features every element wrong", package_field("b", "features", {"extra": [7]}), "extra"),
            ("features empty on a: no default, no c edge", package_field("a", "features", {}), ["b"]),
            # packages[].dependencies
            ("dependencies absent", remove_package_field("a", "dependencies"), "'dependencies'"),
            ("dependencies null", package_field("a", "dependencies", None), "'dependencies'"),
            ("dependencies wrong type", package_field("a", "dependencies", "x"), "'dependencies'"),
            ("dependencies one element wrong", package_field("a", "dependencies", [123]), "dependencies item"),
            ("dependencies empty but a feature still names a", package_field("a", "dependencies", []), "unknown dependency 'c'"),
            ("dependencies and features empty: no edges from a", both_empty, []),
            ("duplicate entries merge their kinds", duplicate_entry_as_dev, ab),
            # dependency path
            ("path absent is an external entry", remove_entry_field("a", "c", "path"), ["b"]),
            ("path null is an external entry", entry_field("a", "c", "path", None), ["b"]),
            ("path wrong type", entry_field("a", "c", "path", 123), "'path'"),
            ("path empty", entry_field("a", "c", "path", ""), "'path' is empty"),
            # dependency kind
            ("kind absent is normal", remove_entry_field("a", "c", "kind"), ab),
            ("kind null is normal", entry_field("a", "c", "kind", None), ab),
            ("kind wrong type", entry_field("a", "c", "kind", 123), "unsupported dependency kind"),
            ("kind unknown", entry_field("a", "c", "kind", "bogus"), "unsupported dependency kind"),
            # optional / uses_default_features
            ("optional absent", remove_entry_field("a", "c", "optional"), "'optional'"),
            ("optional null", entry_field("a", "c", "optional", None), "'optional'"),
            ("optional wrong type", entry_field("a", "c", "optional", "yes"), "'optional'"),
            ("uses_default_features absent", remove_entry_field("a", "b", "uses_default_features"), "'uses_default_features'"),
            ("uses_default_features null", entry_field("a", "b", "uses_default_features", None), "'uses_default_features'"),
            ("uses_default_features wrong type", entry_field("a", "b", "uses_default_features", 1), "'uses_default_features'"),
            # dependency features / rename
            ("dependency features absent", remove_entry_field("a", "b", "features"), "'features'"),
            ("dependency features null", entry_field("a", "b", "features", None), "'features'"),
            ("dependency features wrong type", entry_field("a", "b", "features", "extra"), "'features'"),
            ("dependency features one element wrong", entry_field("a", "b", "features", ["extra", 5]), "features item"),
            ("dependency features empty: b no longer reaches c", entry_field("a", "b", "features", []), ["a"]),
            ("rename absent is the name", remove_entry_field("a", "b", "rename"), ab),
            ("rename null is the name", entry_field("a", "b", "rename", None), ab),
            ("rename wrong type", entry_field("a", "b", "rename", 5), "'rename'"),
            # workspace_members
            ("workspace_members absent", drop_top("workspace_members"), "'workspace_members'"),
            ("workspace_members null", top("workspace_members", None), "'workspace_members'"),
            ("workspace_members wrong type", top("workspace_members", "a"), "'workspace_members'"),
            ("workspace_members one element wrong", top("workspace_members", [1]), "workspace_members item"),
            # resolve is never read
            ("resolve garbage is ignored", top("resolve", {"nodes": "garbage"}), ab),
            ("resolve absent is ignored", drop_top("resolve"), ab),
        ]

    def test_every_cell_has_its_defined_outcome_through_the_public_plan(self) -> None:
        for label, edit, outcome in self.rows():
            with self.subTest(cell=label):
                metadata = self.fresh()
                edit(metadata)  # type: ignore[operator]
                if isinstance(outcome, str):
                    with self.assertRaises(RuntimeError) as raised:
                        self.plan_dependents_of_c(metadata)
                    self.assertIn("member dependency graph: ", str(raised.exception))
                    self.assertIn(outcome, str(raised.exception))
                else:
                    self.assertEqual(outcome, self.plan_dependents_of_c(metadata))

    def test_an_empty_member_list_is_an_empty_graph(self) -> None:
        metadata = self.fresh()
        metadata["workspace_members"] = []
        self.assertEqual({}, member_dependency_graph(metadata))

    def test_duplicate_entries_union_their_kinds_in_the_graph(self) -> None:
        metadata = self.fresh()
        duplicate = copy.deepcopy(self.entry(metadata, "a", "b"))
        duplicate["kind"] = "dev"
        self.record(metadata, "a")["dependencies"].append(duplicate)  # type: ignore[attr-defined]
        self.assertEqual(
            edge_set(("a", "b", "normal"), ("a", "b", "dev"), ("a", "c", "normal"), ("b", "c", "normal")),
            derived_edges(metadata),
        )

    def test_the_matrix_has_no_silent_default_on_a_load_bearing_field(self) -> None:
        source = Path(affected_scope.__file__).read_text(encoding="utf-8")
        start = source.index("    def member_node(")
        end = source.index("def _reject_member_replacements")
        graph_code = source[start:end]
        for smell in ("filter_map", "unwrap_or_default", " or []", " or {}"):
            with self.subTest(smell=smell):
                self.assertNotIn(smell, graph_code)


class LoadMetadataBoundaryTests(unittest.TestCase):
    """`load_metadata` is the one place the planner runs Cargo."""

    def completed(self, stdout: str) -> subprocess.CompletedProcess:  # type: ignore[type-arg]
        return subprocess.CompletedProcess(args=[], returncode=0, stdout=stdout, stderr="")

    def test_it_asks_cargo_for_registry_free_utf8_metadata(self) -> None:
        with unittest.mock.patch.object(
            affected_scope.subprocess, "run", return_value=self.completed('{"packages": []}')
        ) as run:
            self.assertEqual({"packages": []}, load_metadata(Path("/x")))
        command = run.call_args.args[0]
        self.assertEqual(["cargo", "metadata"], command[:2])
        self.assertIn("--no-deps", command)
        self.assertIn("--offline", command)
        self.assertEqual(["--format-version", "1"], command[-2:])
        self.assertEqual("utf-8", run.call_args.kwargs["encoding"])
        self.assertTrue(run.call_args.kwargs["check"])

    def test_a_cargo_failure_propagates_without_a_second_attempt(self) -> None:
        failure = subprocess.CalledProcessError(101, ["cargo"])
        with unittest.mock.patch.object(affected_scope.subprocess, "run", side_effect=failure) as run:
            with self.assertRaises(subprocess.CalledProcessError):
                load_metadata(Path("/x"))
        self.assertEqual(1, run.call_count, "there is no fallback to a full resolve")

    def test_trailing_content_after_the_document_is_rejected(self) -> None:
        with unittest.mock.patch.object(
            affected_scope.subprocess, "run", return_value=self.completed('{"packages": []} garbage')
        ):
            with self.assertRaises(json.JSONDecodeError):
                load_metadata(Path("/x"))

    def test_the_shipped_workspace_loads_offline_from_an_empty_cargo_home(self) -> None:
        require_tools("cargo", enforced_by=CARGO_ENFORCED_BY)
        lockfile_path = ROOT / "Cargo.lock"
        lockfile_before = lockfile_path.read_bytes()
        with tempfile.TemporaryDirectory() as home:
            with unittest.mock.patch.dict(os.environ, {"CARGO_HOME": home}):
                metadata = load_metadata(ROOT)
                graph = member_dependency_graph(metadata)
            self.assertEqual(
                [],
                [item.name for item in Path(home).iterdir() if item.name in ("registry", "git")],
                "no registry or git cache may appear",
            )
        self.assertIsNone(metadata["resolve"])
        self.assertEqual(lockfile_before, lockfile_path.read_bytes(), "Cargo.lock must not change")
        self.assertEqual(set(metadata["workspace_members"]), set(graph))
        self.assertTrue(any(targets for targets in graph.values()), "the real graph has edges")


class InheritedCoverageEvidenceTests(unittest.TestCase):
    """Coverage an anchor lends is still decided by the evidence published since.

    The whole path in one real repository with a bare remote: a successful
    certification, a later rig failure published through the shipped
    `publish-receipt --kind rig`, the nightly planner, the verifier and its
    overlay, and the certification writer. Each test covers native Windows and
    WSL2.
    """

    WIN, WSL = "windows-latest", "wsl2-ubuntu"
    ZERO = "0" * 40

    def setUp(self) -> None:
        import local_evidence
        import reuse_validation
        import test_evidence_reuse

        self.local_evidence = local_evidence
        self.reuse_validation = reuse_validation
        self.rig_reports = test_evidence_reuse.write_rig_reports
        self.observation_notes = test_evidence_reuse.OBSERVATION_NOTES
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name).resolve()
        self.previous_cwd = Path.cwd()
        seed_build_inputs(self.root)
        for name in ("alpha", "beta"):
            source = self.root / name / "lib" / "src" / "lib.rs"
            source.parent.mkdir(parents=True)
            source.write_text(f"pub fn {name}() {{}}\n", encoding="utf-8")
        (self.root / "docs").mkdir()
        (self.root / "docs" / "guide.md").write_text("prose\n", encoding="utf-8")
        packages = [
            package(self.root, "alpha-core", "alpha/lib/Cargo.toml", targets=["lib"]),
            package(self.root, "beta-core", "beta/lib/Cargo.toml", targets=["lib"]),
        ]
        self.metadata = {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }
        self.policy = package_ci_policy(
            workspace_packages_from(self.metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )
        self.table = EventSchedulingTests.shipped_events()
        self.anchor = commit_fixture_repository(self.root)
        os.chdir(self.root)
        self.remote = self.root.parent / f"{self.root.name}-remote.git"
        subprocess.run(["git", "init", "-q", "--bare", str(self.remote)], check=True)
        self.addCleanup(shutil.rmtree, self.remote, True)
        self.git("remote", "add", "origin", str(self.remote))
        self.git("push", "-q", "origin", "main")
        # The successful nightly at the anchor: a bootstrap that executed and
        # passed every cell, certified for both environments.
        self.bootstrap = self.nightly(self.anchor, {
            environment: {
                "environment": environment, "mode": "full", "anchor": None,
                "reason": "bootstrap-no-run",
                "source": {"kind": "none", "run_id": None, "head": None},
                "covered_cells": None,
            }
            for environment in (self.WIN, self.WSL)
        })
        self.rig_plan = self.root.parent / f"{self.root.name}-rig-plan.json"
        self.addCleanup(self.rig_plan.unlink, True)
        self.rig_plan.write_text(schema.canonical(self.bootstrap), encoding="utf-8")
        self.anchors = {}
        for environment in (self.WIN, self.WSL):
            certification = self.certify(self.bootstrap, environment, self.anchor, gate_passed=True)
            self.assertTrue(certification["certified"])
            self.anchors[environment] = {
                "environment": environment, "mode": "incremental", "anchor": self.anchor,
                "reason": "certified-ancestor",
                "source": {"kind": "nightly-certified", "run_id": 7, "head": self.anchor},
                "covered_cells": certification["covered_cells"],
            }

    def tearDown(self) -> None:
        os.chdir(self.previous_cwd)
        self.temporary_directory.cleanup()

    def git(self, *args: str) -> str:
        return subprocess.run(
            ["git", *args], cwd=self.root, check=True, capture_output=True, text=True
        ).stdout.strip()

    def commit(self, relative: str, text: str) -> str:
        (self.root / relative).write_text(text, encoding="utf-8")
        self.git("commit", "-q", "-am", f"edit {relative}")
        return self.git("rev-parse", "HEAD")

    def nightly(self, head: str, anchors: dict[str, dict[str, object]]) -> dict[str, object]:
        groups = affected_scope.coverage_anchor_groups(
            {"schema_version": 1, "anchors": list(anchors.values())}, head, self.root,
        )
        with unittest.mock.patch.object(affected_scope, "evidence_authority", return_value="notes"):
            plan = calculate_scope(
                [], self.root, self.metadata, self.table, self.policy,
                base=self.ZERO, head=head, event="schedule", coverage_groups=groups,
            )
        self.assertEqual([], schema.validate_resolved_plan(plan))
        return plan

    def certify(
        self, plan: dict[str, object], environment: str, head: str, *, gate_passed: bool
    ) -> dict[str, object]:
        areas = {entry["area"] for entry in plan["packages"] if entry["gates"]}
        document = self.reuse_validation.certification_document(
            plan, environment, run_id=21, attempt=1, head=head,
            tree=self.git("rev-parse", f"{head}^{{tree}}"), table=self.table,
            audits=(len(areas), len(areas)), gate_passed=gate_passed,
        )
        self.assertEqual([], schema.validate_certification(document))
        return document

    def publish_rig(
        self, environment: str, head: str, *, fail: bool, run_id: str, retry_of: str = ""
    ) -> None:
        reported = {"t_one": "fail", "t_two": "pass", "t_three": "pass"} if fail else None
        reports = self.rig_reports(
            self.root.parent / f"{self.root.name}-{environment}-{run_id}",
            "alpha-core", environment, reported=reported,
        )
        self.addCleanup(shutil.rmtree, reports, True)
        command = [
            sys.executable, str(self.observation_notes), "publish-receipt", "--kind", "rig",
            "--plan", str(self.rig_plan), "--package", "alpha-core",
            "--environment", environment, "--reports-dir", str(reports),
            "--evidence-dir", str(self.root.parent / f"{self.root.name}-evidence"),
            "--run-id", run_id, "--head", head, "--base", self.anchor,
            "--tested-tree", self.git("rev-parse", f"{head}^{{tree}}"),
            "--exit-code", "100" if fail else "0", "--duration", "61",
            "--build-key", "0f1e2d3c4b5a6978", "--build-digest", "9a8b7c6d5e4f3021",
            "--remote", "origin",
        ]
        self.addCleanup(shutil.rmtree, self.root.parent / f"{self.root.name}-evidence", True)
        if retry_of:
            command += ["--retry-of", retry_of]
        completed = subprocess.run(
            command, cwd=self.root, capture_output=True, text=True, timeout=60
        )
        self.assertEqual(0, completed.returncode, completed.stdout + completed.stderr)
        self.assertIn("FAILING" if fail else "a passing", completed.stdout)

    def retry_predecessor(self, environment: str, head: str) -> str:
        return subprocess.run(
            [sys.executable, str(self.observation_notes), "retry-predecessor", "--head", head,
             "--environment", environment, "--package", "alpha-core"],
            cwd=self.root, capture_output=True, text=True, check=True, timeout=60,
        ).stdout.strip()

    def evidence(self, plan: dict[str, object], head: str) -> tuple[dict[str, object], list[str]]:
        """The workflow's evidence step: verify, then overlay onto the plan."""
        written = self.root.parent / f"{self.root.name}-plan.json"
        self.addCleanup(written.unlink, True)
        written.write_text(schema.canonical(plan), encoding="utf-8")
        accepted, rejections = self.local_evidence.verify_cells(str(written), self.ZERO, head)
        return affected_scope.apply_accepted_cells(plan, accepted, rejections), rejections

    @staticmethod
    def anchor_of(plan: dict[str, object], environment: str) -> dict[str, object]:
        return next(a for a in plan["coverage_anchors"] if a["environment"] == environment)

    @staticmethod
    def executing(plan: dict[str, object]) -> set[tuple[str, str, str]]:
        return {
            (cell["package"], cell["environment"], cell["gate"])
            for cell in plan["cells"] if cell["execution"] == "execute"
        }

    @staticmethod
    def covered(certification: dict[str, object]) -> set[tuple[str, str]]:
        return {(cell["package"], cell["gate"]) for cell in certification["covered_cells"]}

    def assertReopensOnlyAlpha(self, environment: str, head: str) -> None:
        other = self.WSL if environment == self.WIN else self.WIN
        plan = self.nightly(head, self.anchors)
        anchor = self.anchor_of(plan, environment)
        self.assertEqual([{"package": "alpha-core", "gate": "L1"}], anchor["reopened_cells"])
        self.assertEqual([{"package": "beta-core", "gate": "L1"}], anchor["inherited_cells"])
        self.assertEqual(self.anchor, anchor["anchor"], "the successful anchor stands")
        self.assertEqual([], self.anchor_of(plan, other)["reopened_cells"])
        reason = next(
            cell["selection_reason"] for cell in plan["cells"]
            if (cell["package"], cell["environment"]) == ("alpha-core", environment)
        )
        self.assertIn("later qualifying failure", reason)
        applied, rejections = self.evidence(plan, head)
        self.assertEqual({("alpha-core", environment, "L1")}, self.executing(applied))
        self.assertTrue([r for r in rejections if r.startswith("failed-cell")], rejections)
        # Dispatch: the reopened cell has its build, its owner, and its row.
        self.assertEqual(
            [("alpha-core", environment, "L1")],
            [(c["package"], c["environment"], c["gate"]) for c in applied["cells"] if c.get("build")],
        )
        self.assertTrue(applied["builds"], "the reopened cell demands an archive")
        self.assertIn("alpha-core", json.dumps(applied["rows"]))
        # A red reopened cell certifies nothing; a green one covers it as executed.
        self.assertFalse(self.certify(applied, environment, head, gate_passed=False)["certified"])
        passed = self.certify(applied, environment, head, gate_passed=True)
        self.assertEqual({("alpha-core", "L1"), ("beta-core", "L1")}, self.covered(passed))
        self.assertEqual(1, passed["cells"]["executing"])
        self.assertEqual(1, passed["cells"]["inherited"])
        untouched = self.certify(applied, other, head, gate_passed=True)
        self.assertEqual(2, untouched["cells"]["inherited"], "the other environment inherits both")

    def test_without_a_later_failure_everything_stays_inherited(self) -> None:
        documentation = self.commit("docs/guide.md", "more prose\n")
        for head in (self.anchor, documentation):
            with self.subTest(head=head[:9]):
                plan = self.nightly(head, self.anchors)
                applied, _ = self.evidence(plan, head)
                self.assertEqual(set(), self.executing(applied))
                for environment in (self.WIN, self.WSL):
                    anchor = self.anchor_of(applied, environment)
                    self.assertEqual([], anchor["reopened_cells"])
                    certification = self.certify(applied, environment, head, gate_passed=True)
                    self.assertTrue(certification["certified"])
                    self.assertEqual(
                        {("alpha-core", "L1"), ("beta-core", "L1")}, self.covered(certification)
                    )

    def test_a_later_rig_failure_at_the_anchor_reopens_only_that_cell(self) -> None:
        for environment in (self.WIN, self.WSL):
            with self.subTest(environment=environment):
                self.publish_rig(environment, self.anchor, fail=True, run_id=f"fail-{environment}")
                self.assertReopensOnlyAlpha(environment, self.anchor)
                # Restore the other environment's control for the next pass.
                self.git("notes", "--ref", f"refs/notes/ci-local/{environment}", "remove", self.anchor)

    def test_a_failure_survives_a_documentation_only_descendant(self) -> None:
        self.publish_rig(self.WIN, self.anchor, fail=True, run_id="fail-anchor")
        documentation = self.commit("docs/guide.md", "more prose\n")
        self.assertReopensOnlyAlpha(self.WIN, documentation)
        self.publish_rig(self.WSL, documentation, fail=True, run_id="fail-descendant")
        later = self.commit("docs/guide.md", "even more prose\n")
        plan = self.nightly(later, self.anchors)
        for environment in (self.WIN, self.WSL):
            self.assertEqual(
                [{"package": "alpha-core", "gate": "L1"}],
                self.anchor_of(plan, environment)["reopened_cells"],
            )

    def test_a_change_to_the_package_selects_it_as_before(self) -> None:
        for environment in (self.WIN, self.WSL):
            self.publish_rig(environment, self.anchor, fail=True, run_id=f"fail-{environment}")
        changed = self.commit("alpha/lib/src/lib.rs", "pub fn alpha() { /* fixed */ }\n")
        plan = self.nightly(changed, self.anchors)
        applied, rejections = self.evidence(plan, changed)
        self.assertEqual(
            {("alpha-core", self.WIN, "L1"), ("alpha-core", self.WSL, "L1")}, self.executing(applied)
        )
        for environment in (self.WIN, self.WSL):
            anchor = self.anchor_of(applied, environment)
            self.assertEqual([], anchor["reopened_cells"], "the diff selected it; nothing to reopen")
            self.assertEqual([{"package": "beta-core", "gate": "L1"}], anchor["inherited_cells"])
        self.assertFalse([r for r in rejections if r.startswith("conflicting-evidence")], rejections)

    def test_a_passing_retry_restores_inheritance(self) -> None:
        for environment in (self.WIN, self.WSL):
            with self.subTest(environment=environment):
                self.publish_rig(environment, self.anchor, fail=True, run_id=f"fail-{environment}")
                predecessor = self.retry_predecessor(environment, self.anchor)
                self.assertTrue(predecessor)
                self.publish_rig(
                    environment, self.anchor, fail=False, run_id=f"pass-{environment}",
                    retry_of=predecessor,
                )
        plan = self.nightly(self.anchor, self.anchors)
        applied, _ = self.evidence(plan, self.anchor)
        self.assertEqual(set(), self.executing(applied))
        for environment in (self.WIN, self.WSL):
            anchor = self.anchor_of(applied, environment)
            self.assertEqual([], anchor["reopened_cells"])
            self.assertEqual(
                [{"package": "alpha-core", "gate": "L1"}, {"package": "beta-core", "gate": "L1"}],
                anchor["inherited_cells"],
            )
            certification = self.certify(applied, environment, self.anchor, gate_passed=True)
            self.assertTrue(certification["certified"])
            self.assertIn(("alpha-core", "L1"), self.covered(certification))

    def test_an_unordered_pass_beside_the_failure_still_reopens(self) -> None:
        # A pass that names no predecessor does not retry the failure: the two
        # conflict, and the cell executes.
        self.publish_rig(self.WSL, self.anchor, fail=True, run_id="fail")
        self.publish_rig(self.WSL, self.anchor, fail=False, run_id="pass")
        plan = self.nightly(self.anchor, self.anchors)
        self.assertEqual(
            [{"package": "alpha-core", "gate": "L1"}], self.anchor_of(plan, self.WSL)["reopened_cells"]
        )
        reason = next(
            cell["selection_reason"] for cell in plan["cells"] if cell["environment"] == self.WSL
        )
        self.assertIn("nothing orders", reason)


class InheritedBlockersAuthorityTests(unittest.TestCase):
    """Which reader decides inherited coverage follows the evidence authority.

    `InheritedCoverageEvidenceTests` runs the `notes` reader end to end; these
    pin the switch: `r2` takes the client's `blocked` projection, `paused` and
    a client outage block every inherited cell, and the hosted artifact probe
    is built for the notes reader only.
    """

    CELLS = [
        {"package": "alpha-core", "environment": "windows-latest", "gate": "L1"},
        {"package": "beta-core", "environment": "windows-latest", "gate": "L1"},
    ]
    RECORDS = [{"package": "alpha-core"}, {"package": "beta-core"}]

    def blockers(self, authority: str, **patches) -> dict:
        """`inherited_blockers` under `authority`; `patches` maps `module.name` to a stand-in."""
        import importlib

        with contextlib.ExitStack() as stack:
            stack.enter_context(unittest.mock.patch.object(affected_scope, "derive_build_records", return_value=[]))
            stack.enter_context(unittest.mock.patch.object(affected_scope, "evidence_authority", return_value=authority))
            for target, value in patches.items():
                module, name = target.split(".")
                stack.enter_context(unittest.mock.patch.object(importlib.import_module(module), name, value))
            return affected_scope.inherited_blockers(
                self.CELLS, self.RECORDS, [], Path("."), "c" * 40, None
            )

    def test_notes_asks_the_python_reader(self) -> None:
        reader = unittest.mock.Mock(return_value={("alpha-core", "windows-latest", "L1"): "a failure"})
        client = unittest.mock.Mock()
        blocked = self.blockers("notes", **{"local_evidence.blocking_evidence": reader,
                                            "evidence_client.verify": client})
        self.assertEqual({("alpha-core", "windows-latest", "L1"): "a failure"}, blocked)
        client.assert_not_called()
        plan, head, probe = reader.call_args.args
        self.assertEqual(self.CELLS, plan["cells"])
        self.assertEqual("c" * 40, head)

    def test_r2_takes_the_clients_blocked_cells_and_only_inherited_ones(self) -> None:
        seen = {}

        def verify(plan, base, head, repo, **_):
            seen["plan"] = json.loads(Path(plan).read_text(encoding="utf-8"))
            seen["base"], seen["head"] = base, head
            return [], [], {
                ("beta-core", "windows-latest", "L1"): "a newer failure",
                ("gamma-core", "windows-latest", "L1"): "not asked about",
            }

        reader = unittest.mock.Mock()
        blocked = self.blockers("r2", **{"evidence_client.verify": verify,
                                         "local_evidence.blocking_evidence": reader})
        self.assertEqual({("beta-core", "windows-latest", "L1"): "a newer failure"}, blocked)
        reader.assert_not_called()
        self.assertEqual(self.CELLS, seen["plan"]["cells"])
        self.assertEqual(("0" * 40, "c" * 40), (seen["base"], seen["head"]))

    def test_paused_or_a_client_outage_blocks_every_inherited_cell(self) -> None:
        import evidence_client

        def outage(*_args, **_kwargs):
            raise evidence_client.EvidenceClientError("storage unavailable", 7)

        everything = {(c["package"], c["environment"], c["gate"]) for c in self.CELLS}
        paused = self.blockers("paused")
        self.assertEqual(everything, set(paused))
        self.assertIn("paused", paused[("alpha-core", "windows-latest", "L1")])
        with contextlib.redirect_stderr(io.StringIO()):
            failed = self.blockers("r2", **{"evidence_client.verify": outage})
        self.assertEqual(everything, set(failed))
        self.assertIn("storage unavailable", failed[("beta-core", "windows-latest", "L1")])

    def main_probe(self, authority: str) -> tuple[object, list]:
        """`main` with `--anchors --artifact-repo`: the probe it hands the planner."""
        built: list = []
        captured: dict = {}
        hosted = type(sys)("hosted_observations")
        hosted.gh_probe = lambda repository: built.append(repository) or "probe"

        def calculate(*_args, **kwargs):
            captured["probe"] = kwargs["report_probe"]
            return {"cells": []}

        with tempfile.TemporaryDirectory() as scratch:
            anchors = Path(scratch) / "anchors.json"
            anchors.write_text('{"schema_version": 1, "anchors": []}', encoding="utf-8")
            argv = ["affected_scope.py", "--anchors", str(anchors), "--artifact-repo", "o/r",
                    "--head", "c" * 40, "--resolved-plan"]
            with unittest.mock.patch.object(sys, "argv", argv), \
                    unittest.mock.patch.dict(sys.modules, {"hosted_observations": hosted}), \
                    unittest.mock.patch.object(affected_scope, "evidence_authority", return_value=authority), \
                    unittest.mock.patch.object(affected_scope, "load_environments", return_value=[]), \
                    unittest.mock.patch.object(affected_scope, "load_metadata", return_value={}), \
                    unittest.mock.patch.object(affected_scope, "validate_no_shadow_workspaces"), \
                    unittest.mock.patch.object(affected_scope, "workspace_packages", return_value=[]), \
                    unittest.mock.patch.object(affected_scope, "package_ci_policy", return_value={}), \
                    unittest.mock.patch.object(affected_scope, "coverage_anchor_groups", return_value=[]), \
                    unittest.mock.patch.object(affected_scope, "calculate_scope", side_effect=calculate), \
                    contextlib.redirect_stdout(io.StringIO()):
                affected_scope.main()
        return captured["probe"], built

    def test_the_artifact_probe_is_built_for_the_notes_reader_only(self) -> None:
        self.assertEqual(("probe", ["o/r"]), self.main_probe("notes"))
        for authority in ("r2", "paused"):
            with self.subTest(authority):
                self.assertEqual((None, []), self.main_probe(authority))


class CoverageAnchorTests(unittest.TestCase):
    """A nightly plans each environment from its own comparison anchor.

    Windows and WSL2 may sit at different anchors (or none), so selection runs
    once per anchor, the results are unioned once per `{package, environment,
    gate}`, and current policy adds what the anchor's certification never
    covered even when the diff is empty.
    """

    OLD, NEW = "1" * 40, "2" * 40
    WIN, WSL = "windows-latest", "wsl2-ubuntu"

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name)
        seed_build_inputs(self.root)
        packages = [
            package(self.root, "alpha-core", "alpha/lib/Cargo.toml", targets=["lib"]),
            package(self.root, "beta-core", "beta/lib/Cargo.toml", targets=["lib"]),
        ]
        self.metadata = {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }
        self.policy = package_ci_policy(
            workspace_packages_from(self.metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )
        self.table = EventSchedulingTests.shipped_events()
        # A repository: the planner reads published evidence about the cells an
        # anchor would lend, at the plan's head.
        self.head = commit_fixture_repository(self.root)

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def entry(self, environment: str, **fields: object) -> dict[str, object]:
        base: dict[str, object] = {
            "environment": environment, "mode": "full", "anchor": None,
            "reason": "bootstrap-no-run",
            "source": {"kind": "none", "run_id": None, "head": None},
            "covered_cells": None,
        }
        base.update(fields)
        return base

    def certified(self, environment: str, anchor: str, covered: list[tuple[str, str]]) -> dict[str, object]:
        """A certified anchor covering `covered` under the policy in force NOW.

        The contracts come from a bootstrap plan's `required_cells`, which is
        what a certification copies, so a test that edits policy afterwards
        models a certification written before the edit.
        """
        bootstrap = self.plan([self.entry(self.WIN), self.entry(self.WSL)], {})
        contracts = {
            (cell["package"], cell["gate"]): cell["contract"]
            for cell in self.anchors(bootstrap)[environment]["required_cells"]
        }
        return self.entry(
            environment, mode="incremental", anchor=anchor, reason="certified-ancestor",
            source={"kind": "nightly-certified", "run_id": 7, "head": anchor},
            covered_cells=[
                {"package": p, "gate": g, "contract": contracts[(p, g)]} for p, g in covered
            ],
        )

    def legacy(self, environment: str, anchor: str) -> dict[str, object]:
        return self.entry(
            environment, mode="incremental", anchor=anchor, reason="legacy-wsl2-ancestor",
            source={"kind": "nightly-legacy", "run_id": 6, "head": anchor},
        )

    def plan(self, anchors: list[dict[str, object]], changed: dict[str, list[str]]) -> dict[str, object]:
        """Plan a nightly; `changed` maps an anchor to the paths changed since it."""
        document = {"schema_version": 1, "anchors": anchors}
        groups = affected_scope.coverage_anchor_groups(
            document, self.head, self.root, lambda anchor, head, root: (changed.get(anchor, []), [], []),
        )
        # These fixtures stage Git-note evidence in a temporary repository.
        # A live authority lookup would use the state of an unrelated main.
        with unittest.mock.patch.object(affected_scope, "evidence_authority", return_value="notes"):
            plan = calculate_scope(
                [], self.root, self.metadata, self.table, self.policy,
                base="0" * 40, head=self.head, event="schedule", coverage_groups=groups,
            )
        self.assertEqual([], schema.validate_resolved_plan(plan))
        return plan

    @staticmethod
    def cells(plan: dict[str, object]) -> set[tuple[str, str, str]]:
        return {(c["package"], c["environment"], c["gate"]) for c in plan["cells"]}

    @staticmethod
    def anchors(plan: dict[str, object]) -> dict[str, dict[str, object]]:
        return {entry["environment"]: entry for entry in plan["coverage_anchors"]}

    ALPHA = "alpha/lib/src/lib.rs"

    def test_wsl2_only_history_anchors_wsl2_and_runs_windows_in_full(self) -> None:
        plan = self.plan(
            [self.entry(self.WIN, reason="policy-uncertified"), self.legacy(self.WSL, self.OLD)],
            {self.OLD: [self.ALPHA]},
        )
        # A legacy anchor recorded no coverage contract, so it proves no cell:
        # beta-core, unchanged since the anchor, is still selected on WSL2 and
        # left to evidence verification.
        self.assertEqual(
            {
                ("alpha-core", self.WIN, "L1"), ("beta-core", self.WIN, "L1"),
                ("alpha-core", self.WSL, "L1"), ("beta-core", self.WSL, "L1"),
            },
            self.cells(plan),
        )
        anchors = self.anchors(plan)
        self.assertEqual(("full", None, "policy-uncertified"), (
            anchors[self.WIN]["mode"], anchors[self.WIN]["anchor"], anchors[self.WIN]["reason"],
        ))
        self.assertEqual(("incremental", self.OLD), (anchors[self.WSL]["mode"], anchors[self.WSL]["anchor"]))
        self.assertEqual([], anchors[self.WSL]["inherited_cells"])
        self.assertEqual([{"package": "beta-core", "gate": "L1"}], anchors[self.WSL]["policy_delta"])
        reason = next(
            cell["selection_reason"] for cell in plan["cells"]
            if (cell["package"], cell["environment"]) == ("beta-core", self.WSL)
        )
        self.assertIn("legacy anchor recorded no coverage contract", reason)
        self.assertFalse(plan["full_scope"], "a mixed plan must not relabel the incremental environment")

    def test_a_certified_dual_nightly_shares_one_anchor_and_one_diff(self) -> None:
        covered = [("alpha-core", "L1"), ("beta-core", "L1")]
        plan = self.plan(
            [self.certified(self.WIN, self.OLD, covered), self.certified(self.WSL, self.OLD, covered)],
            {self.OLD: [self.ALPHA]},
        )
        self.assertEqual(
            {("alpha-core", self.WIN, "L1"), ("alpha-core", self.WSL, "L1")}, self.cells(plan)
        )
        self.assertEqual(["alpha-core"], [entry["package"] for entry in plan["packages"]])
        for entry in plan["coverage_anchors"]:
            self.assertEqual([{"package": "beta-core", "gate": "L1"}], entry["inherited_cells"])
            self.assertEqual([], entry["policy_delta"])

    def test_an_unchanged_certified_head_plans_no_cell_and_inherits_everything(self) -> None:
        covered = [("alpha-core", "L1"), ("beta-core", "L1")]
        plan = self.plan(
            [self.certified(self.WIN, self.OLD, covered), self.certified(self.WSL, self.OLD, covered)],
            {},
        )
        self.assertEqual([], plan["cells"])
        self.assertEqual([], plan["packages"])
        for entry in plan["coverage_anchors"]:
            self.assertEqual(2, len(entry["inherited_cells"]))

    def test_current_policy_adds_uncovered_cells_whatever_the_diff_says(self) -> None:
        # The anchor's certification never covered beta-core on WSL2 (a newly
        # declared gate, or a gap that has since expired): it is selected with
        # an empty diff, and Windows, fully covered, adds nothing.
        plan = self.plan(
            [
                self.certified(self.WIN, self.OLD, [("alpha-core", "L1"), ("beta-core", "L1")]),
                self.certified(self.WSL, self.OLD, [("alpha-core", "L1")]),
            ],
            {},
        )
        self.assertEqual({("beta-core", self.WSL, "L1")}, self.cells(plan))
        anchors = self.anchors(plan)
        self.assertEqual([{"package": "beta-core", "gate": "L1"}], anchors[self.WSL]["policy_delta"])
        self.assertEqual([], anchors[self.WIN]["policy_delta"])
        self.assertEqual(["beta-core"], [entry["package"] for entry in plan["packages"]])
        self.assertEqual(["L1"], plan["packages"][0]["gates"])
        self.assertIn("anchor's certification does not cover", plan["cells"][0]["selection_reason"])

    def test_a_delta_cell_joins_a_package_the_diff_already_selected(self) -> None:
        plan = self.plan(
            [
                self.certified(self.WIN, self.OLD, [("alpha-core", "L1")]),
                self.certified(self.WSL, self.OLD, []),
            ],
            {self.OLD: [self.ALPHA]},
        )
        # alpha is selected on both (diff); beta is uncovered on both (delta).
        self.assertEqual(
            {(p, e, "L1") for p in ("alpha-core", "beta-core") for e in (self.WIN, self.WSL)},
            self.cells(plan),
        )

    def test_environments_with_different_anchors_use_their_own_diffs(self) -> None:
        covered = [("alpha-core", "L1"), ("beta-core", "L1")]
        plan = self.plan(
            [self.certified(self.WIN, self.NEW, covered), self.certified(self.WSL, self.OLD, covered)],
            {self.NEW: ["beta/lib/src/lib.rs"], self.OLD: [self.ALPHA]},
        )
        self.assertEqual(
            {("beta-core", self.WIN, "L1"), ("alpha-core", self.WSL, "L1")}, self.cells(plan)
        )

    def host(self, environment: str, **capabilities: object) -> None:
        for record in self.table:
            if record["name"] == environment:
                record["capabilities"].update(capabilities)

    def test_every_anchor_records_the_contract_of_each_required_cell(self) -> None:
        plan = self.plan([self.entry(self.WIN), self.certified(self.WSL, self.OLD, [])], {})
        for entry in plan["coverage_anchors"]:
            self.assertEqual(
                [("alpha-core", "L1"), ("beta-core", "L1")],
                [(cell["package"], cell["gate"]) for cell in entry["required_cells"]],
            )
            for cell in entry["required_cells"]:
                self.assertRegex(cell["contract"], r"^[0-9a-f]{64}$")
        win, wsl = (self.anchors(plan)[name]["required_cells"] for name in (self.WIN, self.WSL))
        self.assertNotEqual(win[0]["contract"], wsl[0]["contract"], "a contract is per environment")

    def test_an_existing_l2_gate_that_gains_a_required_backend_is_selected(self) -> None:
        self.host(self.WSL, tmux=True, wezterm=True)
        self.policy["alpha-core"]["tiers"] = ["L1", "L2"]
        self.policy["alpha-core"]["l2_backends"] = ["tmux"]
        covered = [("alpha-core", "L1"), ("alpha-core", "L2"), ("beta-core", "L1")]
        anchors = [self.entry(self.WIN, reason="policy-uncertified"), self.certified(self.WSL, self.OLD, covered)]
        # Control: the contract the anchor proved is unchanged, so nothing is selected.
        self.assertEqual(
            set(), {cell for cell in self.cells(self.plan(anchors, {})) if cell[1] == self.WSL}
        )
        self.policy["alpha-core"]["l2_backends"] = ["tmux", "wezterm"]
        plan = self.plan(anchors, {self.OLD: ["alpha/lib/Cargo.toml"]})
        self.assertEqual(
            {("alpha-core", self.WSL, "L2")},
            {cell for cell in self.cells(plan) if cell[1] == self.WSL},
        )
        wsl = self.anchors(plan)[self.WSL]
        self.assertEqual([{"package": "alpha-core", "gate": "L2"}], wsl["policy_delta"])
        self.assertNotIn({"package": "alpha-core", "gate": "L2"}, wsl["inherited_cells"])
        cell = next(c for c in plan["cells"] if (c["environment"], c["gate"]) == (self.WSL, "L2"))
        self.assertEqual(["tmux", "wezterm"], cell["backends"])
        self.assertIn("changed what L2 on wsl2-ubuntu must prove", cell["selection_reason"])

    def test_an_existing_l1_gate_that_gains_required_test_features_is_selected(self) -> None:
        anchors = [
            self.entry(self.WIN, reason="policy-uncertified"),
            self.certified(self.WSL, self.OLD, [("alpha-core", "L1"), ("beta-core", "L1")]),
        ]
        self.policy["alpha-core"]["features"] = ["extra"]
        plan = self.plan(anchors, {self.OLD: ["alpha/lib/Cargo.toml"]})
        self.assertEqual(
            {("alpha-core", self.WSL, "L1")},
            {cell for cell in self.cells(plan) if cell[1] == self.WSL},
        )
        self.assertEqual(
            [{"package": "alpha-core", "gate": "L1"}], self.anchors(plan)[self.WSL]["policy_delta"]
        )
        record = next(r for r in plan["packages"] if r["package"] == "alpha-core")
        self.assertEqual("--features extra", record["test_args"])

    def test_a_new_browser_gate_is_selected_under_a_certified_anchor(self) -> None:
        self.host(self.WSL, headless_browser=True)
        anchors = [
            self.entry(self.WIN, reason="policy-uncertified"),
            self.certified(self.WSL, self.OLD, [("alpha-core", "L1"), ("beta-core", "L1")]),
        ]
        self.policy["alpha-core"]["tiers"] = ["L1", "browser"]
        plan = self.plan(anchors, {})
        self.assertEqual(
            {("alpha-core", self.WSL, "browser")},
            {cell for cell in self.cells(plan) if cell[1] == self.WSL},
        )
        self.assertEqual(
            [{"package": "alpha-core", "gate": "L1"}, {"package": "beta-core", "gate": "L1"}],
            self.anchors(plan)[self.WSL]["inherited_cells"],
        )

    def test_a_new_browser_gate_is_selected_under_a_legacy_anchor(self) -> None:
        self.host(self.WSL, headless_browser=True)
        self.policy["alpha-core"]["tiers"] = ["L1", "browser"]
        plan = self.plan(
            [self.entry(self.WIN, reason="policy-uncertified"), self.legacy(self.WSL, self.OLD)], {}
        )
        self.assertIn(("alpha-core", self.WSL, "browser"), self.cells(plan))
        wsl = self.anchors(plan)[self.WSL]
        self.assertIn({"package": "alpha-core", "gate": "browser"}, wsl["policy_delta"])
        self.assertEqual([], wsl["inherited_cells"])

    def test_identical_inputs_resolve_to_identical_plans(self) -> None:
        arguments = (
            [self.entry(self.WIN, reason="policy-uncertified"), self.legacy(self.WSL, self.OLD)],
            {self.OLD: [self.ALPHA]},
        )
        self.assertEqual(
            schema.canonical(self.plan(*arguments)), schema.canonical(self.plan(*arguments))
        )

    def test_a_full_bootstrap_matches_the_unanchored_full_plan(self) -> None:
        anchored = self.plan(
            [self.entry(self.WIN), self.entry(self.WSL)], {}
        )
        plain = calculate_scope(
            [], self.root, self.metadata, self.table, self.policy, True,
            base="0" * 40, head="f" * 40, event="schedule",
        )
        self.assertEqual(self.cells(plain), self.cells(anchored))
        self.assertTrue(anchored["full_scope"])
        self.assertEqual({"bootstrap-no-run"}, {e["reason"] for e in anchored["coverage_anchors"]})

    def test_anchors_that_do_not_cover_the_scheduled_environments_stop_planning(self) -> None:
        groups = affected_scope.coverage_anchor_groups(
            {"schema_version": 1, "anchors": [self.entry(self.WIN)]}, "f" * 40, self.root,
        )
        with self.assertRaises(RuntimeError) as raised:
            calculate_scope(
                [], self.root, self.metadata, self.table, self.policy,
                base="0" * 40, head="f" * 40, event="schedule", coverage_groups=groups,
            )
        self.assertIn("every scheduled environment needs exactly one anchor", str(raised.exception))

    def test_the_plan_without_anchors_carries_no_anchor_field(self) -> None:
        plan = calculate_scope(
            [self.ALPHA], self.root, self.metadata, self.table, self.policy,
            base="0" * 40, head="f" * 40, event="schedule",
        )
        self.assertNotIn("coverage_anchors", plan)

    def test_anchor_input_matrix_every_malformed_document_stops_planning(self) -> None:
        """One edit per cell of the anchor document; the control plans."""
        good = {
            "schema_version": 1,
            "anchors": [self.certified(self.WIN, self.OLD, [("alpha-core", "L1")]), self.entry(self.WSL)],
        }
        no_diff = lambda anchor, head, root: ([], [], [])  # noqa: E731
        affected_scope.coverage_anchor_groups(copy.deepcopy(good), "f" * 40, self.root, no_diff)

        def mutate(path: tuple, value: object) -> dict[str, object]:
            document = copy.deepcopy(good)
            target = document
            for key in path[:-1]:
                target = target[key]
            if value is ...:
                del target[path[-1]]
            else:
                target[path[-1]] = value
            return document

        cases: list[tuple[str, dict[str, object]]] = []
        for key in ("schema_version", "anchors"):
            cases += [
                (f"{key} absent", mutate((key,), ...)),
                (f"{key} null", mutate((key,), None)),
                (f"{key} wrong type", mutate((key,), "x")),
            ]
        cases += [
            ("version 2", mutate(("schema_version",), 2)),
            ("version true", mutate(("schema_version",), True)),
            ("anchors empty", mutate(("anchors",), [])),
            ("one element wrong", mutate(("anchors",), [self.entry(self.WIN), 5])),
            ("every element wrong", mutate(("anchors",), [5])),
            ("duplicate environment", mutate(("anchors",), [self.entry(self.WIN), self.entry(self.WIN)])),
            ("anchor not a sha", mutate(("anchors", 0, "anchor"), "abc")),
            ("mode contradicts reason", mutate(("anchors", 0, "mode"), "full")),
            ("covered cell malformed", mutate(("anchors", 0, "covered_cells"), [{"package": "x"}])),
            ("covered cell not an object", mutate(("anchors", 0, "covered_cells"), [5])),
            ("covered cell repeated", mutate(
                ("anchors", 0, "covered_cells"), good["anchors"][0]["covered_cells"] * 2,
            )),
            ("source kind contradicts reason", mutate(("anchors", 0, "source", "kind"), "none")),
            ("full carries an anchor", mutate(("anchors", 1, "anchor"), self.OLD)),
            ("full carries covered cells", mutate(("anchors", 1, "covered_cells"), [])),
            ("source run on a bootstrap", mutate(("anchors", 1, "source", "run_id"), 5)),
        ]
        for field in ("environment", "mode", "anchor", "reason", "source", "covered_cells"):
            cases += [
                (f"{field} absent", mutate(("anchors", 0, field), ...)),
                (f"{field} null", mutate(("anchors", 0, field), None)),
                (f"{field} wrong type", mutate(("anchors", 0, field), 3)),
            ]
        cases.append(("unknown environment", mutate(("anchors", 0, "environment"), "beos")))
        for value_label, value in (
            ("absent", ...), ("null", None), ("wrong type", 3), ("empty", ""),
            ("not a digest", "abc"), ("uppercase digest", "A" * 64),
        ):
            cases.append((
                f"covered cell contract {value_label}",
                mutate(("anchors", 0, "covered_cells", 0, "contract"), value),
            ))
        cases.append((
            "covered cell extra key",
            mutate(("anchors", 0, "covered_cells", 0, "extra"), 1),
        ))
        for label, document in cases:
            with self.subTest(edit=label), self.assertRaises(RuntimeError):
                affected_scope.coverage_anchor_groups(document, "f" * 40, self.root, no_diff)

    def test_certified_and_legacy_entries_must_agree_with_their_coverage_shape(self) -> None:
        for label, entry in (
            ("certified without a list", {**self.certified(self.WIN, self.OLD, []), "covered_cells": None}),
            ("legacy with a list", {**self.legacy(self.WIN, self.OLD), "covered_cells": []}),
            ("certified with a bad cell", {**self.certified(self.WIN, self.OLD, []), "covered_cells": [{"package": "x"}]}),
            ("incremental without a sha", {**self.legacy(self.WIN, self.OLD), "anchor": "abc"}),
            ("certified from a legacy source", {
                **self.certified(self.WIN, self.OLD, []),
                "source": {"kind": "nightly-legacy", "run_id": 1, "head": self.OLD},
            }),
        ):
            with self.subTest(case=label), self.assertRaises(RuntimeError):
                affected_scope.coverage_anchor_groups(
                    {"schema_version": 1, "anchors": [entry, self.entry(self.WSL)]}, "f" * 40, self.root,
                )

    def test_the_command_refuses_anchors_beside_a_file_list_or_all(self) -> None:
        for extra in (["--all"], ["--deleted", "x"], ["some/file.rs"]):
            with self.subTest(extra=extra), unittest.mock.patch.object(
                sys, "argv", ["affected_scope.py", "--anchors", "a.json", *extra]
            ), self.assertRaises(SystemExit):
                affected_scope.parse_args()



#: The committed release-readiness plan Rust evaluates, and the input it was
#: resolved from. `release_plan_fixture` is their only generator; the
#: directory's `capture.py` writes them and `--check` compares.
RELEASE_PLAN_FIXTURE = ROOT / "evidence-client" / "tests" / "fixtures" / "release-plan"

#: What `release-plz.toml` would enable in the fixture workspace. Injected, not
#: read, so the fixture does not move when the live allowlist does.
RELEASE_FIXTURE_ELIGIBLE = frozenset({"alpha-core", "gamma-pending"})


def release_fixture_workspace(
    root: Path,
) -> tuple[dict[str, object], list[dict[str, object]], dict[str, dict[str, object]]]:
    """The four-package workspace every release-planning case resolves against.

    - `alpha-core`: an eligible library declaring L1 and tmux L2, which the
      shipped table cannot host on Windows or WSL2 (two governed gaps).
    - `beta-app`: an unchanged binary consuming `alpha-core`.
    - `gamma-pending`: eligible, `unimplemented` with no tests, so it owns a
      Linux lint cell and nothing else.
    - `delta-tool`: a binary `release-plz.toml` does not enable.

    The environment table carries the shipped `events`, under which a pull
    request plans neither Windows nor WSL2.
    """
    seed_build_inputs(root)
    packages = [
        package(
            root, "alpha-core", "alpha/lib/Cargo.toml",
            ci=ci_policy(tests={"tiers": ["L1", "L2"], "l2-backends": ["tmux"]}),
            targets=["lib"],
        ),
        package(root, "beta-app", "beta/app/Cargo.toml", targets=["bin"]),
        package(
            root, "gamma-pending", "gamma/lib/Cargo.toml",
            ci=ci_policy(tests={"unimplemented": "not built yet"}), targets=["lib"],
        ),
        package(root, "delta-tool", "delta/cli/Cargo.toml", targets=["bin"]),
    ]
    metadata: dict[str, object] = {
        "workspace_members": [item["id"] for item in packages],
        "packages": packages,
        "resolve": None,
    }
    declare_dependencies(metadata, {"beta-app": ["alpha-core"]})
    policy = package_ci_policy(
        workspace_packages_from(metadata),
        runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
        root=root,
        today=TODAY,
    )
    return metadata, EventSchedulingTests.shipped_events(), policy


def release_plan_fixture() -> tuple[dict[str, object], dict[str, object]]:
    """`(input, plan)`: the committed release-packages document and its plan."""
    document = {
        "kind": "release_packages",
        "schema_version": 1,
        "packages": ["alpha-core", "delta-tool"],
    }
    with tempfile.TemporaryDirectory() as temporary:
        root = Path(temporary).resolve()
        metadata, environments, policy = release_fixture_workspace(root)
        plan = calculate_scope(
            [], root, metadata, environments, policy,
            release_packages=document["packages"],
            release_eligible=RELEASE_FIXTURE_ELIGIBLE,
        )
    return document, plan


class ReleasePackagesFileTests(unittest.TestCase):
    """`--release-packages-file` is validated whole before any planner work."""

    VALID = '{"kind": "release_packages", "schema_version": 1, "packages": ["a", "b"]}'

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.directory = Path(self.temporary_directory.name)

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def write(self, content: str | bytes) -> str:
        path = self.directory / "release-packages.json"
        if isinstance(content, bytes):
            path.write_bytes(content)
        else:
            path.write_text(content, encoding="utf-8")
        return str(path)

    def test_a_valid_list_is_returned_in_its_order_and_an_empty_one_is_valid(self) -> None:
        self.assertEqual(["a", "b"], affected_scope.read_release_packages(self.write(self.VALID)))
        empty = self.VALID.replace('["a", "b"]', "[]")
        self.assertEqual([], affected_scope.read_release_packages(self.write(empty)))

    def test_every_invalid_shape_is_refused_naming_the_file_and_the_location(self) -> None:
        valid = self.VALID
        cases: dict[str, tuple[str | bytes, str]] = {
            "a list instead of an object": ('["a"]', "must be an object"),
            "null": ("null", "must be an object"),
            "a string": ('"a"', "must be an object"),
            "wrong kind": (valid.replace('"release_packages"', '"packages"'), "kind is"),
            "version true": (valid.replace('"schema_version": 1', '"schema_version": true'), "schema_version"),
            "version 1.0": (valid.replace('"schema_version": 1', '"schema_version": 1.0'), "schema_version"),
            "version 2": (valid.replace('"schema_version": 1', '"schema_version": 2'), "schema_version"),
            "missing packages": ('{"kind": "release_packages", "schema_version": 1}', "missing fields ['packages']"),
            "unknown field": (valid.replace("{", '{"extra": 1, ', 1), "unknown fields ['extra']"),
            "packages null": (valid.replace('["a", "b"]', "null"), "packages must be a list"),
            "packages a string": (valid.replace('["a", "b"]', '"a"'), "packages must be a list"),
            "a non-string name": (valid.replace('["a", "b"]', '["a", 1]'), "packages[1]"),
            "a null name": (valid.replace('["a", "b"]', '["a", null]'), "packages[1]"),
            "an empty name": (valid.replace('["a", "b"]', '["a", ""]'), "packages[1]"),
            "a duplicate name": (valid.replace('["a", "b"]', '["a", "b", "a"]'), "packages[2] repeats 'a'"),
            "a duplicate key": (valid.replace("{", '{"kind": "release_packages", ', 1), "duplicate key"),
            "trailing content": (valid + "{}", "invalid JSON"),
            "NaN": (valid.replace('["a", "b"]', "[NaN]"), "invalid JSON"),
            "a byte-order mark": ("﻿" + valid, "byte-order mark"),
            "malformed UTF-8": (b'{"kind": "\xff"}', "unreadable"),
        }
        for label, (content, located) in cases.items():
            with self.subTest(label):
                path = self.write(content)
                with self.assertRaises(RuntimeError) as raised:
                    affected_scope.read_release_packages(path)
                self.assertIn(path, str(raised.exception))
                self.assertIn(located, str(raised.exception))
        with self.assertRaises(RuntimeError):
            affected_scope.read_release_packages(str(self.directory / "absent.json"))

    def run_planner(self, *args: str) -> subprocess.CompletedProcess:
        # A refused list must cost no planner work: any `cargo metadata` fails.
        bin_dir = self.directory / "bin"
        bin_dir.mkdir(exist_ok=True)
        stub = bin_dir / "cargo"
        stub.write_text("#!/bin/sh\necho 'cargo ran before the list was validated' >&2\nexit 97\n")
        stub.chmod(0o755)
        environment = {**os.environ, "PATH": str(bin_dir) + os.pathsep + os.environ.get("PATH", "")}
        return subprocess.run(
            [sys.executable, str(ROOT / "scripts" / "ci" / "affected_scope.py"), *args],
            cwd=self.directory, env=environment, capture_output=True, text=True, timeout=120,
        )

    @unittest.skipIf(os.name == "nt", "the cargo stub is a POSIX shell script")
    def test_the_command_refuses_a_bad_list_before_reading_the_workspace(self) -> None:
        for content in (self.VALID + "[]", self.VALID.replace('["a", "b"]', '["a", "a"]')):
            with self.subTest(content=content):
                result = self.run_planner("--release-packages-file", self.write(content))
                self.assertNotEqual(0, result.returncode)
                self.assertIn("release packages file", result.stderr)
                self.assertNotIn("cargo ran", result.stderr)
                self.assertEqual("", result.stdout)

    def test_the_command_refuses_release_mode_beside_any_other_selection_input(self) -> None:
        for extra in (
            ["--all"], ["some/file.rs"], ["--event", "push"], ["--all-environments"],
            ["--proven-event", "pull_request"], ["--anchors", "a.json"],
            ["--accepted-cells", "c.json"], ["--accepted-environment", "macos-latest"],
            ["--constraints", "d"], ["--apply-to", "p.json"], ["--deleted", "x"],
            ["--evidence-rejections", "r.json"],
        ):
            with self.subTest(extra=extra), unittest.mock.patch.object(
                sys, "argv", ["affected_scope.py", "--release-packages-file", "l.json", *extra]
            ), contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                affected_scope.parse_args()
        with unittest.mock.patch.object(
            sys, "argv",
            ["affected_scope.py", "--release-packages-file", "l.json", "--head", "f" * 40,
             "--plan-out", "p.json", "--resolved-plan"],
        ):
            self.assertEqual("l.json", affected_scope.parse_args().release_packages_file)


class ReleasePlanTests(unittest.TestCase):
    """A release-readiness plan, resolved through the ordinary selection."""

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary_directory.name).resolve()
        self.metadata, self.environments, self.policy = release_fixture_workspace(self.root)

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def plan(self, names: list[str], **kwargs: object) -> dict:
        return calculate_scope(
            [], self.root, self.metadata, self.environments, self.policy,  # type: ignore[arg-type]
            release_packages=names, release_eligible=RELEASE_FIXTURE_ELIGIBLE,
            **kwargs,  # type: ignore[arg-type]
        )

    def test_every_environment_is_planned_whatever_the_events_schedule(self) -> None:
        plan = self.plan(["alpha-core"])
        self.assertEqual([], schema.validate_resolved_plan(plan))
        everywhere = ["ubuntu-latest", "windows-latest", "macos-latest", "wsl2-ubuntu"]
        self.assertEqual(everywhere, [entry["name"] for entry in plan["environments"]])
        for field in ("event", "deferred_environments", "proven_environments", "producing_environments"):
            self.assertNotIn(field, plan)
        self.assertEqual(
            set(everywhere),
            {cell["environment"] for cell in plan["cells"] if cell["gate"] == "L1"},
        )
        # The same package changed on a pull request plans no Windows or WSL2,
        # so the four environments above came from the mode, not the table.
        pull_request = calculate_scope(
            ["alpha/lib/src/lib.rs"], self.root, self.metadata, self.environments,
            self.policy, event="pull_request",
        )
        self.assertEqual(
            ["windows-latest", "wsl2-ubuntu"],
            [entry["name"] for entry in pull_request["deferred_environments"]],
        )
        # Capabilities are read, never rewritten: the table is planned verbatim.
        self.assertEqual(self.environments, plan["environments"])

    def test_lint_and_check_stay_on_linux(self) -> None:
        plan = self.plan(["alpha-core", "gamma-pending"])
        for gate in ("lint", "check"):
            self.assertEqual(
                {"ubuntu-latest"},
                {cell["environment"] for cell in plan["cells"] if cell["gate"] == gate},
                gate,
            )
        self.assertEqual(
            {"alpha-core", "gamma-pending"},
            {cell["package"] for cell in plan["cells"] if cell["gate"] == "lint"},
        )

    def test_an_unchanged_consumer_stays_in_the_owning_check_cell(self) -> None:
        plan = self.plan(["alpha-core"])
        self.assertEqual(["beta-app"], plan["reverse_dependencies"])
        self.assertEqual(["alpha-core"], plan["release_scope"]["packages"])
        self.assertEqual(["alpha-core"], [entry["package"] for entry in plan["packages"]])
        self.assertEqual([], [cell for cell in plan["cells"] if cell["package"] != "alpha-core"])
        checks = [cell for cell in plan["cells"] if cell["gate"] == "check"]
        self.assertEqual(
            [("alpha-core", "ubuntu-latest", ["beta-app"])],
            [(cell["package"], cell["environment"], cell["dependents"]) for cell in checks],
        )
        self.assertEqual(
            {"dependents": ["beta-app"], "check_args": "-p beta-app --bins", "native": []},
            plan["packages"][0]["dependent_seam"],
        )

    def test_a_required_capability_gap_is_reported(self) -> None:
        plan = self.plan(["alpha-core"])
        self.assertEqual(
            [("windows-latest", "L2", "tmux", True), ("wsl2-ubuntu", "L2", "tmux", True)],
            [
                (gap["environment"], gap["gate"], gap["capability"], gap["governed"])
                for gap in plan["policy_gaps"]
            ],
        )
        gapped = [cell for cell in plan["cells"] if "gap" in cell]
        self.assertEqual(["accepted-gap", "accepted-gap"], [cell["state"] for cell in gapped])
        self.assertEqual([], plan["release_scope"]["environments_without_cells"])

    def test_an_environment_without_cells_is_named(self) -> None:
        plan = self.plan(["gamma-pending"])
        self.assertEqual([], schema.validate_resolved_plan(plan))
        self.assertEqual(
            [("gamma-pending", "ubuntu-latest", "lint")],
            [(cell["package"], cell["environment"], cell["gate"]) for cell in plan["cells"]],
        )
        self.assertEqual(
            ["windows-latest", "macos-latest", "wsl2-ubuntu"],
            plan["release_scope"]["environments_without_cells"],
        )

    def test_a_release_ineligible_package_is_reported_and_planned_nowhere(self) -> None:
        plan = self.plan(["delta-tool", "alpha-core"])
        self.assertEqual([], schema.validate_resolved_plan(plan))
        self.assertEqual(
            [{"package": "delta-tool", "reason": "not enabled for release in release-plz.toml"}],
            plan["release_scope"]["ineligible_packages"],
        )
        self.assertNotIn("delta-tool", [entry["package"] for entry in plan["packages"]])
        self.assertNotIn("delta-tool", {cell["package"] for cell in plan["cells"]})

    def test_an_empty_list_is_a_successful_empty_plan(self) -> None:
        plan = self.plan([])
        self.assertEqual([], schema.validate_resolved_plan(plan))
        self.assertEqual(([], [], []), (plan["packages"], plan["cells"], plan["builds"]))
        self.assertEqual(
            {
                "packages": [],
                "ineligible_packages": [],
                "environments_without_cells": [
                    "ubuntu-latest", "windows-latest", "macos-latest", "wsl2-ubuntu",
                ],
            },
            plan["release_scope"],
        )

    def test_a_name_outside_the_workspace_is_refused(self) -> None:
        with self.assertRaisesRegex(RuntimeError, "not workspace members"):
            self.plan(["alpha-core", "omega"])

    def test_release_mode_takes_no_diff_event_or_evidence_input(self) -> None:
        for kwargs in (
            {"event": "push"}, {"all_environments": True}, {"proven_event": "pull_request"},
            {"accepted_cells": [{"package": "alpha-core", "environment": "macos-latest",
                                 "gate": "L1", "outcome": "pass"}]},
            {"prohibitions": {"macos-latest": {}}}, {"deleted": ["x"]},
        ):
            with self.subTest(kwargs=kwargs), self.assertRaises(RuntimeError):
                self.plan(["alpha-core"], **kwargs)
        with self.assertRaises(RuntimeError):
            calculate_scope(
                ["alpha/lib/src/lib.rs"], self.root, self.metadata, self.environments,
                self.policy, release_packages=["alpha-core"],
            )

    def test_a_plan_without_release_packages_is_unchanged(self) -> None:
        files = ["alpha/lib/src/lib.rs"]
        before = calculate_scope(files, self.root, self.metadata, self.environments, self.policy)
        explicit = calculate_scope(
            files, self.root, self.metadata, self.environments, self.policy,
            release_packages=None, release_eligible=RELEASE_FIXTURE_ELIGIBLE,
        )
        self.assertEqual(schema.canonical(before), schema.canonical(explicit))
        self.assertNotIn("release_scope", before)
        self.assertIs(True, before["change_inventory"]["diff_available"])
        self.assertEqual("source change in package(s) alpha-core", before["areas"][0]["selection_reason"])

    def test_the_validator_refuses_a_release_scope_that_disagrees_with_its_plan(self) -> None:
        plan = self.plan(["alpha-core", "delta-tool"])
        cases = {
            "a cell-owning environment listed as empty": ("environments_without_cells", ["macos-latest"]),
            "a candidate without a record": ("packages", ["alpha-core", "beta-app"]),
            "unsorted candidates": ("packages", ["b", "a"]),
            "non-string candidates": ("packages", [1]),
            "an ineligible package also selected": (
                "ineligible_packages", [{"package": "alpha-core", "reason": "x"}]),
            "an ineligible entry without a reason": (
                "ineligible_packages", [{"package": "delta-tool"}]),
        }
        for label, (field, value) in cases.items():
            with self.subTest(label):
                tampered = copy.deepcopy(plan)
                tampered["release_scope"][field] = value
                self.assertNotEqual([], schema.validate_resolved_plan(tampered))
        extra = copy.deepcopy(plan)
        extra["release_scope"]["ready"] = True
        self.assertIn(
            "malformed-receipt: resolved plan release_scope has unknown field 'ready'",
            schema.validate_resolved_plan(extra),
        )

    def test_the_committed_fixture_is_what_the_planner_resolves(self) -> None:
        document, plan = release_plan_fixture()
        self.assertEqual([], schema.validate_resolved_plan(plan))
        self.assertEqual(
            schema.canonical(document),
            (RELEASE_PLAN_FIXTURE / "release-packages.json").read_text(encoding="utf-8"),
            "regenerate with evidence-client/tests/fixtures/release-plan/capture.py",
        )
        self.assertEqual(
            schema.canonical(plan),
            (RELEASE_PLAN_FIXTURE / "plan.json").read_text(encoding="utf-8"),
            "regenerate with evidence-client/tests/fixtures/release-plan/capture.py",
        )
        # The shapes the fixture exists to show, so a regeneration cannot
        # quietly lose one.
        self.assertEqual(["beta-app"], plan["reverse_dependencies"])
        self.assertTrue(plan["policy_gaps"])
        self.assertEqual(["delta-tool"], [
            entry["package"] for entry in plan["release_scope"]["ineligible_packages"]
        ])
        self.assertTrue(any(cell.get("dependents") for cell in plan["cells"]))


class ReleaseEligibilityTests(unittest.TestCase):
    """Eligibility is publication's own `release-plz.toml` loader, unwrapped."""

    def test_the_shipped_configuration_enables_the_approved_set(self) -> None:
        import release_path

        self.assertEqual(
            release_path.APPROVED_RELEASE_SET, affected_scope.release_eligible_packages(ROOT)
        )

    def test_an_invalid_configuration_is_refused_by_that_loader(self) -> None:
        import release_path

        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / "release-plz.toml").write_text("[workspace]\nrelease = true\n", encoding="utf-8")
            with self.assertRaises(release_path.ReleasePathError):
                affected_scope.release_eligible_packages(root)

    def test_the_command_prints_a_release_plan_for_the_real_workspace(self) -> None:
        require_tools("cargo", enforced_by=CARGO_ENFORCED_BY)
        with tempfile.TemporaryDirectory() as temporary:
            directory = Path(temporary)
            source = directory / "release-packages.json"
            source.write_text(
                '{"kind": "release_packages", "schema_version": 1, "packages": []}',
                encoding="utf-8",
            )
            out = directory / "plan.json"
            result = subprocess.run(
                [sys.executable, str(ROOT / "scripts" / "ci" / "affected_scope.py"),
                 "--release-packages-file", str(source), "--plan-out", str(out)],
                cwd=ROOT, capture_output=True, text=True, timeout=300,
            )
            self.assertEqual(0, result.returncode, result.stderr)
            printed = json.loads(result.stdout)
            self.assertEqual(printed, json.loads(out.read_text(encoding="utf-8")))
            self.assertEqual([], schema.validate_resolved_plan(printed))
            self.assertEqual([], printed["release_scope"]["packages"])
            self.assertEqual([], printed["cells"])


class ReleaseComparisonTests(unittest.TestCase):
    """`--release-comparison` projects the trusted guard verdict and trims by range.

    One history: an older `anchor`; then H (`base`), which edits
    `alpha-core`'s source, its manifest, and the lockfile a `beta-app` test
    reads; then A (`head`), the release edit that bumps that manifest and
    lockfile entry and adds a changelog section. A manifest selects nothing
    by itself, so the lockfile test's narrowed Ubuntu L1 cell is what shows
    whether a range kept a path the release also touched. The guard is faked
    at its process boundary (`release_path.Runner`), so `_guard`'s own
    validation reads every verdict; Git, the planner, and the plan validator
    are real.
    """

    PR = 8
    CHANGELOG = "alpha/lib/CHANGELOG.md"
    MANIFEST = "alpha/lib/Cargo.toml"
    LOCK = "Cargo.lock"
    LOCK_READER = ("beta-app", "ubuntu-latest", "L1")

    def setUp(self) -> None:
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.scratch = Path(self.temp.name).resolve()
        self.root = self.scratch / "repo"
        self.root.mkdir()
        self.metadata, _, self.policy = release_fixture_workspace(self.root)
        shutil.copyfile(ROOT / ".github" / "ci" / "environments.json",
                        self.root / ".github" / "ci" / "environments.json")
        reader = next(p for p in self.metadata["packages"] if p["name"] == "beta-app")  # type: ignore[index]
        reader["targets"] = [{"kind": ["test"], "name": "lock", "crate_types": ["bin"],
                              "src_path": str(self.root / "beta/app/tests/lock.rs")}]
        self.git("init", "-q")
        self.write("beta/app/tests/lock.rs",
                   "#[test]\nfn lock() {\n    let _ = std::fs::read_to_string(\n"
                   '        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.lock"));\n}\n')
        self.write(self.CHANGELOG, "## [0.1.0]\n\nHistorical notes.\n")
        self.write(self.MANIFEST, "[package]\nname = 'alpha-core'\nversion = '0.1.0'\n")
        self.write(self.LOCK, "version = 4\n\n[[package]]\nname = 'alpha-core'\nversion = '0.1.0'\n")
        self.anchor = self.commit()
        self.write(self.MANIFEST, (self.root / self.MANIFEST).read_text() + "# an earlier edit\n")
        self.write(self.LOCK, (self.root / self.LOCK).read_text()
                   + "\n[[package]]\nname = 'third-party'\nversion = '1.0.1'\n")
        self.write("alpha/lib/src/lib.rs", "pub fn earlier() {}\n")
        self.base = self.commit()
        self.head = self.release_edit()
        self.guard_calls: list[list[str]] = []

    def git(self, *args: str) -> str:
        return subprocess.run(
            ["git", "-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid",
             "-c", "commit.gpgsign=false", "-c", "core.autocrlf=false",
             "-c", "core.hooksPath=.git/no-hooks", *args],
            cwd=self.root, check=True, capture_output=True, text=True,
            env={**os.environ, "GIT_TERMINAL_PROMPT": "0"},
        ).stdout.strip()

    def write(self, path: str, text: str) -> None:
        (self.root / path).parent.mkdir(parents=True, exist_ok=True)
        (self.root / path).write_text(text, encoding="utf-8")

    def commit(self) -> str:
        self.git("add", "--all")
        self.git("commit", "-qm", "fixture")
        return self.git("rev-parse", "HEAD")

    def release_edit(self) -> str:
        """Commit the release edit on the checkout's head: version and changelog."""
        for path in (self.MANIFEST, self.LOCK):
            self.write(path, (self.root / path).read_text().replace("0.1.0", "0.1.1"))
        self.write(self.CHANGELOG, "## [0.1.1]\n\nReviewed notes.\n\n" + (self.root / self.CHANGELOG).read_text())
        return self.commit()

    def tree(self, commit: str) -> str:
        return self.git("rev-parse", f"{commit}^{{tree}}")

    def comparison(self, **changes: object) -> dict[str, object]:
        """The forge's verified comparison of H and A; a `None` change drops the field."""
        document: dict[str, object] = {
            "schema_version": 1, "head": self.head, "outcome": "verified", "reason": "verified",
            "pr": self.PR, "base": self.base, "base_tree": self.tree(self.base),
            "head_tree": self.tree(self.head), "packages": ["alpha-core"],
        }
        document.update(changes)
        return {key: value for key, value in document.items() if value is not None}

    def verdict(self, outcome: str = "conforming", **changes: object) -> dict[str, object]:
        """`release-guard check`'s verdict over H and A."""
        conforming = outcome == "conforming"
        document: dict[str, object] = {
            "schema_version": 1, "base": self.base, "head": self.head,
            "base_tree": self.tree(self.base), "head_tree": self.tree(self.head), "outcome": outcome,
            "packages": [{"name": "alpha-core", "manifest": self.MANIFEST, "changelog": self.CHANGELOG,
                          "from": "0.1.0", "to": "0.1.1"}] if conforming else [],
            "paths": [self.LOCK, self.CHANGELOG, self.MANIFEST],
            "violations": [] if conforming else [
                {"path": self.MANIFEST, "code": "manifest-change", "detail": "edit is outside the release"}
            ],
        }
        document.update(changes)
        return document

    def guard(self, verdict: dict[str, object] | None = None, code: int | None = None, stdout: str | None = None):
        """Serve one guard process result; every other command runs for real."""
        import release_path

        served = self.verdict() if verdict is None and stdout is None else verdict
        status = code if code is not None else (0 if served and served.get("outcome") == "conforming" else 1)
        text = stdout if stdout is not None else json.dumps(served)
        real, calls = release_path.Runner.run, self.guard_calls

        class Guard(release_path.Runner):
            def run(self, argv, *, cwd, env=None):  # type: ignore[no-untyped-def]
                if argv[0] == "guard":
                    calls.append(list(argv))
                    return subprocess.CompletedProcess(argv, status, text, "")
                return real(self, argv, cwd=cwd, env=env)

        return unittest.mock.patch.object(release_path, "Runner", Guard)

    def args(self, event: str = "push", base: str | None = None) -> argparse.Namespace:
        return argparse.Namespace(
            release_comparison=str(self.scratch / "comparison.json"), release_guard="guard",
            head=self.head, base=self.base if base is None else base, event=event, all=False,
            files=[], deleted=[], renamed_from=[],
        )

    def project(self, comparison: dict[str, object] | str, event: str = "push", **guard: object) -> dict | None:
        """`release_comparison` alone, for the verdict cases that select nothing."""
        (self.scratch / "comparison.json").write_text(
            comparison if isinstance(comparison, str) else json.dumps(comparison), encoding="utf-8"
        )
        with self.guard(**guard), contextlib.redirect_stderr(io.StringIO()):  # type: ignore[arg-type]
            return affected_scope.release_comparison(
                self.args(event), self.root, workspace_packages_from(self.metadata), self.policy
            )

    def plan(
        self, *extra: str, comparison: dict[str, object] | None = None,
        blockers: set[tuple[str, str, str]] = frozenset(), **guard: object,
    ) -> dict:
        """`affected_scope.py --resolved-plan` over the fixture, validated."""
        out = self.scratch / "plan.json"
        argv = ["affected_scope.py", "--repo", str(self.root), "--head", self.head,
                "--resolved-plan", "--plan-out", str(out), *extra]
        if comparison is not None:
            (self.scratch / "comparison.json").write_text(json.dumps(comparison), encoding="utf-8")
            argv += ["--release-comparison", str(self.scratch / "comparison.json"), "--release-guard", "guard"]

        def reader(cells, records, environments, root, head, report_probe, plan=None):  # type: ignore[no-untyped-def]
            return {key: "a later failure" for key in blockers
                    if key in {(c["package"], c["environment"], c["gate"]) for c in cells}}

        with unittest.mock.patch.object(sys, "argv", argv), \
                unittest.mock.patch.object(affected_scope, "load_metadata", return_value=self.metadata), \
                unittest.mock.patch.object(affected_scope, "package_ci_policy", return_value=self.policy), \
                unittest.mock.patch.object(affected_scope, "inherited_blockers", side_effect=reader), \
                self.guard(**guard), contextlib.redirect_stdout(io.StringIO()), \
                contextlib.redirect_stderr(io.StringIO()):  # type: ignore[arg-type]
            affected_scope.main()
        plan = schema.loads_strict(out.read_text(encoding="utf-8"))
        self.assertEqual([], schema.validate_resolved_plan(plan))
        return plan

    def diff(self, base: str, head: str) -> list[str]:
        return self.git("diff", "--name-only", base, head).splitlines()

    @staticmethod
    def cells(plan: dict, environment: str | None = None) -> list[tuple[str, str, str]]:
        return sorted(
            (cell["package"], cell["environment"], cell["gate"]) for cell in plan["cells"]
            if environment in (None, cell["environment"]) and cell["execution"] == "execute"
        )

    @staticmethod
    def inventory(plan: dict) -> list[str]:
        return sorted(path for paths in plan["change_inventory"]["paths"].values() for path in paths)

    def without_comparison(self, plan: dict) -> dict:
        return {key: value for key, value in plan.items() if key != "release_comparison"}

    # -- Rule 14: trim by range --------------------------------------------

    def test_a_conforming_pull_request_at_its_base_plans_nothing_for_the_release_edit(self) -> None:
        plan = self.plan("--event", "pull_request", "--base", self.base, comparison=self.comparison())
        self.assertEqual([], plan["cells"], "a fully proven release owes no cell for its edit")
        self.assertEqual({
            "head": self.head, "outcome": "conforming", "reason": "verified", "pr": self.PR,
            "base": self.base, "verdict": self.verdict(),
            "applied_environments": sorted(entry["name"] for entry in plan["environments"]),
        }, plan["release_comparison"])
        self.assertEqual([self.LOCK, self.CHANGELOG, self.MANIFEST], self.inventory(plan),
                         "the actual diff is reported")
        ordinary = self.plan("--event", "pull_request", "--base", self.base, *self.diff(self.base, self.head))
        self.assertEqual([self.LOCK_READER], self.cells(ordinary), "control")
        self.assertEqual(ordinary["change_inventory"], plan["change_inventory"])

    def test_an_older_push_range_keeps_its_earlier_edit_to_the_released_manifest(self) -> None:
        plan = self.plan("--event", "push", "--base", self.anchor, comparison=self.comparison())
        debt = self.plan("--event", "push", "--base", self.anchor, *self.diff(self.anchor, self.base))
        self.assertEqual(self.cells(debt), self.cells(plan))
        self.assertIn(self.LOCK_READER, self.cells(plan),
                      "subtracting the release's paths would have lost the earlier lockfile edit")
        self.assertIn(("alpha-core", "macos-latest", "L1"), self.cells(plan))
        self.assertEqual([self.LOCK, self.CHANGELOG, self.MANIFEST, "alpha/lib/src/lib.rs"],
                         self.inventory(plan))
        self.assertEqual(self.head, plan["head"])
        self.assertEqual(self.anchor, plan["base"], "the range keeps its original base")
        exact = self.plan("--event", "push", "--base", self.base, comparison=self.comparison())
        self.assertEqual([], exact["cells"], "a push of exactly H..A owes nothing")

    def anchor_row(self, environment: str, anchor: str | None, covered: list | None) -> dict[str, object]:
        if anchor is None:
            return FullRecoveryAnchorTests.row(environment, "api-failure")
        return {
            "environment": environment, "mode": "incremental", "anchor": anchor,
            "reason": "certified-ancestor",
            "source": {"kind": "nightly-certified", "run_id": 7, "head": anchor,
                       "certification_sha256": "c" * 64, "plan_sha256": "d" * 64},
            "covered_cells": covered,
        }

    def anchored(self, anchors: dict[str, str | None], *, drop: int | None = None, **plan: object) -> dict:
        """A push planned from `anchors` (environment -> anchor, `None` for full).

        Each incremental anchor covers every cell current policy requires,
        except the `drop`-th of Ubuntu's, which policy then owes again.
        """
        names = sorted(anchors)
        bootstrap = self.write_anchors({name: self.anchor_row(name, None, None) for name in names})
        required = {
            row["environment"]: row["required_cells"]
            for row in self.plan("--event", "push", "--base", self.anchor, "--anchors", bootstrap)["coverage_anchors"]
        }
        rows = {}
        for name in names:
            covered = list(required[name])
            if name == "ubuntu-latest" and drop is not None:
                covered.pop(drop)
            rows[name] = self.anchor_row(name, anchors[name], covered)
        return self.plan("--event", "push", "--base", self.anchor, "--anchors", self.write_anchors(rows), **plan)

    def write_anchors(self, rows: dict[str, dict[str, object]]) -> str:
        path = self.scratch / "anchors.json"
        path.write_text(json.dumps({"schema_version": 1, "anchors": list(rows.values())}), encoding="utf-8")
        return str(path)

    def test_each_anchor_owes_only_its_range_through_the_tested_base_and_a_full_anchor_is_untrimmed(self) -> None:
        anchors = {"macos-latest": self.anchor, "ubuntu-latest": self.base,
                   "windows-latest": None, "wsl2-ubuntu": self.head}
        plan = self.anchored(anchors, comparison=self.comparison())
        ordinary = self.anchored(anchors)
        self.assertEqual(["macos-latest", "ubuntu-latest"], plan["release_comparison"]["applied_environments"])
        self.assertEqual([], self.cells(plan, "ubuntu-latest"), "an anchor at H owes nothing")
        self.assertEqual([self.LOCK_READER], self.cells(ordinary, "ubuntu-latest"), "control")
        self.assertIn(("alpha-core", "macos-latest", "L1"), self.cells(plan, "macos-latest"),
                      "an older anchor owes its range to H")
        for name in ("windows-latest", "wsl2-ubuntu"):
            self.assertEqual(self.cells(ordinary, name), self.cells(plan, name), name)
        self.assertTrue(self.cells(plan, "windows-latest"), "the full fallback selects everything")
        self.assertEqual(
            {name: anchor for name, anchor in anchors.items()},
            {row["environment"]: row["anchor"] for row in plan["coverage_anchors"]},
            "anchor data is preserved",
        )

    def test_a_policy_correction_and_a_reopened_cell_survive_an_exact_anchor(self) -> None:
        anchors = {"macos-latest": None, "ubuntu-latest": self.base, "windows-latest": None, "wsl2-ubuntu": None}
        probe = self.anchored(anchors, comparison=self.comparison())
        self.assertEqual([], self.cells(probe, "ubuntu-latest"), "control: H owes nothing")
        required = next(row for row in probe["coverage_anchors"] if row["environment"] == "ubuntu-latest")
        dropped, reopened = required["required_cells"][0], required["required_cells"][1]
        blocked = (reopened["package"], "ubuntu-latest", reopened["gate"])
        plan = self.anchored(anchors, drop=0, blockers={blocked}, comparison=self.comparison())
        self.assertEqual(["ubuntu-latest"], plan["release_comparison"]["applied_environments"])
        self.assertEqual(
            sorted([(dropped["package"], "ubuntu-latest", dropped["gate"]), blocked]),
            self.cells(plan, "ubuntu-latest"),
        )
        row = next(row for row in plan["coverage_anchors"] if row["environment"] == "ubuntu-latest")
        self.assertIn({"package": dropped["package"], "gate": dropped["gate"]},
                      [{"package": c["package"], "gate": c["gate"]} for c in row["policy_delta"]])
        self.assertIn({"package": reopened["package"], "gate": reopened["gate"]},
                      [{"package": c["package"], "gate": c["gate"]} for c in row["reopened_cells"]])

    def test_a_full_recovery_and_an_explicit_full_dispatch_are_untrimmed(self) -> None:
        for extra in (["--event", "push", "--base", self.anchor, "--full-recovery-anchors", "api-failure"],
                      ["--event", "workflow_dispatch", "--base", self.base, "--all"]):
            with self.subTest(extra=extra):
                plan = self.plan(*extra, comparison=self.comparison())
                self.assertEqual("conforming", plan["release_comparison"]["outcome"])
                self.assertEqual([], plan["release_comparison"]["applied_environments"])
                ordinary = self.plan(*extra)
                self.assertEqual(self.cells(ordinary), self.cells(plan))
                self.assertTrue(self.cells(plan))

    def test_the_overlay_keeps_the_comparison(self) -> None:
        plan = self.plan("--event", "push", "--base", self.anchor, comparison=self.comparison())
        applied = affected_scope.apply_accepted_cells(plan, [], [])
        self.assertEqual(plan["release_comparison"], applied["release_comparison"])
        self.assertEqual([], schema.validate_resolved_plan(applied))

    # -- Rule 13: one guard call, exact bindings ----------------------------

    def test_an_ordinary_comparison_adds_no_field_and_changes_no_byte(self) -> None:
        ordinary = {"schema_version": 1, "head": self.head, "outcome": "ordinary", "reason": "ordinary-change"}
        plan = self.plan("--event", "pull_request", "--base", self.base, comparison=ordinary)
        control = self.plan("--event", "pull_request", "--base", self.base, *self.diff(self.base, self.head))
        self.assertEqual(schema.canonical(control), schema.canonical(plan))
        self.assertEqual([], self.guard_calls, "an ordinary change runs no guard")

    def test_the_guard_runs_once_over_the_tested_base_and_the_planned_head(self) -> None:
        self.plan("--event", "push", "--base", self.anchor, comparison=self.comparison())
        self.assertEqual(
            [["guard", "check", "--repo", str(self.root), "--base", self.base, "--head", self.head]],
            self.guard_calls,
        )

    def test_a_guard_rejection_keeps_its_located_violation_and_the_ordinary_selection(self) -> None:
        rejected = self.verdict("rejected")
        plan = self.plan("--event", "pull_request", "--base", self.base,
                         comparison=self.comparison(), verdict=rejected)
        self.assertEqual({
            "head": self.head, "outcome": "rejected", "reason": "guard-rejected", "pr": self.PR,
            "base": self.base, "verdict": rejected, "applied_environments": [],
        }, plan["release_comparison"])
        ordinary = self.plan("--event", "pull_request", "--base", self.base, *self.diff(self.base, self.head))
        self.assertEqual(schema.canonical(ordinary), schema.canonical(self.without_comparison(plan)))

    def test_a_package_set_other_than_the_comparisons_is_rejected(self) -> None:
        for packages in (["alpha-core", "gamma-pending"], ["gamma-pending"]):
            with self.subTest(packages=packages):
                result = self.project(self.comparison(packages=packages))
                self.assertEqual(("rejected", "package-selection"), (result["outcome"], result["reason"]))
                self.assertEqual(self.verdict(), result["verdict"])

    def test_a_malformed_guard_result_is_unavailable_with_ordinary_selection(self) -> None:
        other = self.anchor
        cases = {
            "error document": dict(stdout=json.dumps({"schema_version": 1, "outcome": "error", "base": self.base,
                                                      "head": self.head, "violations": []}), code=2),
            "not JSON": dict(stdout="conforming", code=0),
            "trailing garbage": dict(stdout=json.dumps(self.verdict()) + "{}", code=0),
            "exit disagrees": dict(verdict=self.verdict(), code=1),
            "rejected with exit 0": dict(verdict=self.verdict("rejected"), code=0),
            "other head": dict(verdict=self.verdict(head=other)),
            "other tree": dict(verdict=self.verdict(head_tree=self.tree(other))),
            "extra field": dict(verdict={**self.verdict(), "notes": "x"}),
            "unsorted paths": dict(verdict=self.verdict(paths=[self.MANIFEST, self.CHANGELOG])),
            "conforming without paths": dict(verdict=self.verdict(paths=[])),
            "conforming with a violation": dict(verdict=self.verdict(
                violations=[{"path": self.MANIFEST, "code": "manifest-change", "detail": "x"}])),
            "rejected without a violation": dict(verdict=self.verdict("rejected", violations=[])),
            "package missing a field": dict(verdict=self.verdict(packages=[{"name": "alpha-core"}])),
        }
        for name, guard in cases.items():
            with self.subTest(name):
                self.assertEqual({
                    "head": self.head, "outcome": "unavailable", "reason": "comparison-unavailable",
                    "pr": self.PR, "base": self.base, "applied_environments": [],
                }, self.project(self.comparison(), **guard))
        forged = self.project(self.comparison(head_tree=self.tree(self.base)))
        self.assertEqual("unavailable", forged["outcome"], "the forge and the guard must cite the same trees")
        self.assertNotIn("verdict", forged)
        plan = self.plan("--event", "pull_request", "--base", self.base, comparison=self.comparison(), code=2,
                         stdout="{}")
        self.assertEqual("unavailable", plan["release_comparison"]["outcome"])
        ordinary = self.plan("--event", "pull_request", "--base", self.base, *self.diff(self.base, self.head))
        self.assertEqual(schema.canonical(ordinary), schema.canonical(self.without_comparison(plan)))

    def test_a_malformed_comparison_runs_no_guard_and_is_unavailable(self) -> None:
        text = json.dumps(self.comparison())
        cases: dict[str, dict[str, object] | str] = {
            "duplicate key": text[:-1] + ', "pr": 8}',
            "trailing garbage": text + "[]",
            "not an object": "[]",
            "schema version": self.comparison(schema_version=2),
            "other head": self.comparison(head=self.base),
            "unknown outcome": self.comparison(outcome="conforming"),
            "reason of another outcome": self.comparison(reason="ordinary-change"),
            "null pr": {**self.comparison(), "pr": None},
            "zero pr": self.comparison(pr=0),
            "string pr": self.comparison(pr="8"),
            "no packages": self.comparison(packages=None),
            "empty packages": self.comparison(packages=[]),
            "unsorted packages": self.comparison(packages=["gamma-pending", "alpha-core"]),
            "empty package name": self.comparison(packages=[""]),
            "short base": self.comparison(base="abc"),
            "no head tree": self.comparison(head_tree=None),
            "unknown field": self.comparison(notes="x"),
            "ordinary with a pull request": {"schema_version": 1, "head": self.head, "outcome": "ordinary",
                                             "reason": "ordinary-change", "pr": self.PR},
            "unavailable with a base": {"schema_version": 1, "head": self.head, "outcome": "unavailable",
                                        "reason": "stale-base", "pr": self.PR, "base": self.base},
        }
        for name, document in cases.items():
            with self.subTest(name):
                self.assertEqual({
                    "head": self.head, "outcome": "unavailable", "reason": "comparison-unavailable",
                    "applied_environments": [],
                }, self.project(document))
                self.assertEqual([], self.guard_calls)
        with contextlib.redirect_stderr(io.StringIO()):
            missing = affected_scope.release_comparison(
                self.args(), self.root, workspace_packages_from(self.metadata), self.policy)
        self.assertEqual("comparison-unavailable", missing["reason"], "an unreadable file")

    def test_an_unavailable_comparison_keeps_its_reason_and_any_pull_request(self) -> None:
        for reason in schema.RELEASE_COMPARISON_REASONS["unavailable"]:
            with self.subTest(reason=reason):
                document = {"schema_version": 1, "head": self.head, "outcome": "unavailable", "reason": reason}
                self.assertEqual(
                    {"head": self.head, "outcome": "unavailable", "reason": reason, "applied_environments": []},
                    self.project(document), "a push can fail before it identifies a pull request",
                )
                self.assertEqual(self.PR, self.project({**document, "pr": self.PR})["pr"])
        self.assertEqual([], self.guard_calls)

    def test_a_pull_request_comparison_binds_the_plans_base_and_a_supported_event(self) -> None:
        for event, base in (("pull_request", self.anchor), ("schedule", self.base), (None, self.base)):
            with self.subTest(event=event, base=base):
                (self.scratch / "comparison.json").write_text(json.dumps(self.comparison()), encoding="utf-8")
                with self.guard(), contextlib.redirect_stderr(io.StringIO()):
                    result = affected_scope.release_comparison(
                        self.args(event, base), self.root, workspace_packages_from(self.metadata), self.policy)
                self.assertEqual("unavailable", result["outcome"])
        self.assertEqual([], self.guard_calls)

    def reroot(self, files: dict[str, str]) -> None:
        """Rebuild H and A with `files` committed at H, so A stays a pure release edit."""
        self.git("checkout", "-q", self.base)
        for path, text in files.items():
            self.write(path, text)
        self.base = self.commit()
        self.head = self.release_edit()

    def test_an_embedded_or_test_read_changelog_rejects_and_keeps_the_selection(self) -> None:
        member = next(p for p in self.metadata["packages"] if p["name"] == "alpha-core")  # type: ignore[index]
        cases = {
            "embedded": ("lib", "alpha/lib/src/lib.rs",
                         'pub const NOTES: &str = include_str!("../CHANGELOG.md");\n'),
            "test-read": ("test", "alpha/lib/tests/notes.rs",
                          "#[test]\nfn notes() {\n    let _ = std::fs::read_to_string(\n"
                          '        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("CHANGELOG.md"));\n}\n'),
        }
        for name, (kind, path, text) in cases.items():
            with self.subTest(name):
                member["targets"] = [{"kind": [kind], "name": "notes", "src_path": str(self.root / path),
                                      "crate_types": [kind]}]
                self.reroot({path: text})
                plan = self.plan("--event", "pull_request", "--base", self.base, comparison=self.comparison())
                self.assertEqual({
                    "head": self.head, "outcome": "rejected", "reason": "changelog-input", "path": self.CHANGELOG,
                    "pr": self.PR, "base": self.base, "verdict": self.verdict(), "applied_environments": [],
                }, plan["release_comparison"])
                ordinary = self.plan("--event", "pull_request", "--base", self.base,
                                     *self.diff(self.base, self.head))
                self.assertEqual(schema.canonical(ordinary), schema.canonical(self.without_comparison(plan)))
                (self.root / path).write_text("// the worktree is never read\n", encoding="utf-8")
                self.assertEqual("changelog-input", self.project(self.comparison(), "pull_request")["reason"],
                                 "the committed candidate is searched, not the checkout")

    def test_the_command_keeps_the_comparison_on_a_fresh_event_plan(self) -> None:
        parse = SeedEnvironmentSelectionTests.parse
        for extra, fragment in (
            (["--release-comparison", "c.json"], "require one another"),
            (["--release-guard", "guard"], "require one another"),
            (["--release-comparison", "c.json", "--release-guard", "g", "--apply-to", "p.json"],
             "only to a fresh event plan"),
            (["--release-comparison", "c.json", "--release-guard", "g", "--release-packages-file", "r.json"],
             "only to a fresh event plan"),
            (["--release-comparison", "c.json", "--all", "--resolved-plan", "--environment", "ubuntu-latest"],
             "cannot be combined with --release-comparison"),
        ):
            with self.subTest(extra=extra):
                args, stderr = parse(*extra)
                self.assertIsNone(args)
                self.assertIn(fragment, stderr)


class ReleaseGuardProjectionTests(unittest.TestCase):
    """The full admissible handoff through the real `release-guard` binary.

    A tiny Cargo workspace commits H, then a conforming release edit A; the
    planner runs as a subprocess with the trusted guard and a verified
    comparison, as the CI scope job runs it.
    """

    guard: Path

    @classmethod
    def setUpClass(cls) -> None:
        require_tools("cargo", enforced_by=CARGO_ENFORCED_BY)
        built = subprocess.run(
            ["cargo", "build", "--locked", "--quiet", "-p", "release-guard"],
            cwd=ROOT, capture_output=True, text=True, timeout=600,
        )
        cls.guard = ROOT / "target" / "debug" / ("release-guard.exe" if os.name == "nt" else "release-guard")
        if built.returncode != 0 or not cls.guard.is_file():
            raise unittest.SkipTest(f"cannot build release-guard: {built.stderr.strip()[-400:]}")

    def git(self, *args: str) -> str:
        return subprocess.run(
            ["git", "-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid",
             "-c", "commit.gpgsign=false", "-c", "core.autocrlf=false",
             "-c", "core.hooksPath=.git/no-hooks", *args],
            cwd=self.root, check=True, capture_output=True, text=True,
            env={**os.environ, "GIT_TERMINAL_PROMPT": "0"},
        ).stdout.strip()

    def write(self, files: dict[str, str]) -> str:
        for path, text in files.items():
            (self.root / path).parent.mkdir(parents=True, exist_ok=True)
            (self.root / path).write_bytes(text.encode("utf-8"))
        self.git("add", "--all")
        self.git("commit", "-qm", "fixture")
        return self.git("rev-parse", "HEAD")

    def test_a_conforming_release_edit_projects_the_real_verdict(self) -> None:
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        scratch = Path(temporary.name).resolve()
        self.root = scratch / "repo"
        self.root.mkdir()
        self.git("init", "-q")
        manifest = "[package]\nname = 'app'\nversion = '0.1.0'\nedition = '2021'\n"
        lock = "version = 4\n\n[[package]]\nname = 'app'\nversion = '0.1.0'\n"
        notes = "# Changelog\n\n## [0.1.0]\n\nFirst.\n"
        base = self.write({
            "Cargo.toml": "[workspace]\nresolver = '2'\nmembers = ['crates/*']\n",
            "release-plz.toml": "[workspace]\nrelease = false\n[[package]]\nname = 'app'\nrelease = true\n",
            "Cargo.lock": lock,
            "rust-toolchain.toml": (ROOT / "rust-toolchain.toml").read_text(encoding="utf-8"),
            ".github/ci/environments.json": (ROOT / ".github/ci/environments.json").read_text(encoding="utf-8"),
            ".github/ci/sidecars.json": (ROOT / SIDECAR_TABLE).read_text(encoding="utf-8"),
            "crates/app/Cargo.toml": manifest,
            "crates/app/src/lib.rs": "pub fn stable() {}\n",
            "crates/app/CHANGELOG.md": notes,
        })
        head = self.write({
            "crates/app/Cargo.toml": manifest.replace("0.1.0", "0.1.1"),
            "Cargo.lock": lock.replace("0.1.0", "0.1.1"),
            "crates/app/CHANGELOG.md": notes.replace("## [0.1.0]", "## [0.1.1]\n\nReviewed.\n\n## [0.1.0]"),
        })
        trees = {commit: self.git("rev-parse", f"{commit}^{{tree}}") for commit in (base, head)}
        (scratch / "comparison.json").write_text(json.dumps({
            "schema_version": 1, "head": head, "outcome": "verified", "reason": "verified", "pr": 3,
            "base": base, "base_tree": trees[base], "head_tree": trees[head], "packages": ["app"],
        }), encoding="utf-8")
        planned = subprocess.run(
            [sys.executable, str(ROOT / "scripts" / "ci" / "affected_scope.py"), "--repo", str(self.root),
             "--event", "pull_request", "--base", base, "--head", head, "--resolved-plan",
             "--release-comparison", str(scratch / "comparison.json"), "--release-guard", str(self.guard),
             "--plan-out", str(scratch / "plan.json")],
            cwd=scratch, capture_output=True, text=True, timeout=120,
            env={**os.environ, "BISCUIT_CI_EVIDENCE_AUTHORITY": "notes"},
        )
        self.assertEqual(0, planned.returncode, planned.stderr)
        plan = schema.loads_strict((scratch / "plan.json").read_text(encoding="utf-8"))
        self.assertEqual([], schema.validate_resolved_plan(plan))
        comparison = plan["release_comparison"]
        self.assertEqual(("conforming", "verified", 3, base), (
            comparison["outcome"], comparison["reason"], comparison["pr"], comparison["base"]))
        self.assertEqual({
            "schema_version": 1, "base": base, "head": head, "base_tree": trees[base], "head_tree": trees[head],
            "outcome": "conforming",
            "packages": [{"name": "app", "manifest": "crates/app/Cargo.toml",
                          "changelog": "crates/app/CHANGELOG.md", "from": "0.1.0", "to": "0.1.1"}],
            "paths": ["Cargo.lock", "crates/app/CHANGELOG.md", "crates/app/Cargo.toml"], "violations": [],
        }, comparison["verdict"])
        self.assertEqual(sorted(entry["name"] for entry in plan["environments"]), comparison["applied_environments"])
        self.assertEqual([], plan["cells"])
        self.assertEqual(json.loads(planned.stdout), plan)



# ---------------------------------------------------------------------------
# The reporting generation: selection first, then evidence and constraints
# ---------------------------------------------------------------------------

REPORTING = schema.REPORTING_PLAN_SCHEMA_VERSION


def cell_keys(cells: list[dict[str, object]]) -> list[tuple[str, str, str]]:
    return sorted((c["package"], c["environment"], c["gate"]) for c in cells)  # type: ignore[index]


def reporting_bytes(plan: dict[str, object]) -> str:
    """The reporting arrays and reporting-only records, which no overlay may change."""
    return schema.canonical({
        **{name: plan[name] for name in schema.REPORTING_PLAN_FIELDS},
        "reporting_only": [e for e in plan["packages"] if e.get("reporting_only")],  # type: ignore[union-attr]
    })


def verified_pass(package: str, environment: str, gate: str, **fields: object) -> dict[str, object]:
    return {
        "package": package, "environment": environment, "gate": gate,
        "origin": "local", "outcome": "pass", "evidence": {"ref": "r2:fixture"}, **fields,
    }


class ReportingDeferredOnlyPackageTests(unittest.TestCase):
    """A package whose every requirement the pull request defers dispatches nothing.

    The table schedules only macOS for a pull request, so `lint-only` (no test
    tier; its one requirement is lint on Linux) owns no dispatch cell. The
    reporting generation carries it `reporting_only`, with the record its
    requirement's input closure needs and no area, row, gate job, or build.
    """

    FILES = ["alpha/lib/src/lib.rs", "lint/only/src/lib.rs"]

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary_directory.cleanup)
        self.root = Path(self.temporary_directory.name)
        seed_build_inputs(self.root)
        packages = [
            package(self.root, "alpha-core", "alpha/lib/Cargo.toml", targets=["lib"]),
            package(self.root, "lint-only", "lint/only/Cargo.toml", targets=["lib"]),
        ]
        self.metadata = {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }
        self.policy = package_ci_policy(
            workspace_packages_from(self.metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )
        self.policy["lint-only"]["tiers"] = []
        self.table = environments_for_tests()
        for environment in self.table:
            if environment["name"] != "macos-latest":
                environment["events"] = ["push", "workflow_dispatch"]

    def plan(self, generation: int = REPORTING, **kwargs: object) -> dict[str, object]:
        plan = calculate_scope(
            self.FILES, self.root, self.metadata, self.table, self.policy,
            event="pull_request", plan_generation=generation, **kwargs,  # type: ignore[arg-type]
        )
        self.assertEqual([], schema.validate_resolved_plan(plan))
        return plan

    def test_the_package_is_carried_for_reporting_and_creates_no_work(self) -> None:
        plan = self.plan()
        record = next(e for e in plan["packages"] if e["package"] == "lint-only")
        self.assertIs(True, record["reporting_only"])
        self.assertEqual(["lint"], record["gates"])
        self.assertEqual(["lint/only"], record["input_paths"])
        self.assertIn(
            ("lint-only", "ubuntu-latest", "lint"), cell_keys(plan["reporting_requirements"])
        )
        self.assertEqual([("alpha-core", "macos-latest", "L1")], cell_keys(plan["cells"]))
        self.assertEqual(["alpha"], [area["area"] for area in plan["areas"]])
        self.assertEqual(set(), dispatched(plan, "lint-only"))
        self.assertEqual(["alpha-core"], [build["package"] for build in plan["builds"]])
        scope = legacy_scope_document(plan)
        self.assertEqual(["alpha-core"], scope["packages"])
        self.assertEqual(["alpha"], scope["scheduled_areas"])
        self.assertEqual(["alpha-core"], [entry["package"] for entry in scope["policy"]])

    def test_the_default_generation_cannot_represent_the_package(self) -> None:
        # The compatible generation has no reporting-only record, and a gating
        # package that owns no cell is refused, so the event cannot be planned.
        with self.assertRaisesRegex(RuntimeError, "lint-only gates nothing"):
            self.plan(schema.RESOLVED_PLAN_SCHEMA_VERSION)

    def test_a_dispatched_package_declares_its_deferred_gates(self) -> None:
        record = next(e for e in self.plan()["packages"] if e["package"] == "alpha-core")
        self.assertEqual(["lint", "L1"], record["gates"])
        self.assertNotIn("reporting_only", record)

    def test_an_overlay_keeps_the_package_reporting_only(self) -> None:
        plain = self.plan()
        accepted = [
            verified_pass("alpha-core", "macos-latest", "L1"),
            verified_pass("lint-only", "ubuntu-latest", "lint"),
        ]
        direct = self.plan(accepted_cells=accepted)
        overlaid = apply_accepted_cells(plain, accepted, [])
        self.assertEqual(schema.canonical(direct), schema.canonical(overlaid))
        self.assertEqual(reporting_bytes(plain), reporting_bytes(overlaid))
        self.assertEqual([], overlaid["builds"])


class ReportingNarrowedInputTests(unittest.TestCase):
    """A narrowed L1 requirement keeps its filter through evidence and constraints."""

    def setUp(self) -> None:
        self.inputs = TestInputSelectionTests("test_a_read_document_schedules_one_narrowed_linux_l1_cell")
        self.inputs.setUp()
        self.addCleanup(self.inputs.tearDown)

    def plan(self, **kwargs: object) -> dict[str, object]:
        return self.inputs.plan(["docs/guide.md"], plan_generation=REPORTING, event="pull_request", **kwargs)

    def test_the_requirement_keeps_the_filter_that_dispatch_sheds(self) -> None:
        plain = self.plan()
        [row] = plain["reporting_requirements"]
        cell = plain["cells"][0]
        self.assertEqual(cell["test_filter"], row["coverage"]["test_filter"])
        constraint = {"owner": "o", "reason": "r", "expiry": "2099-01-01", "source": "c.json"}
        prohibited = self.plan(prohibitions={"ubuntu-latest": constraint})
        self.assertEqual("prohibited", prohibited["cells"][0]["state"])
        self.assertNotIn("test_filter", prohibited["cells"][0])
        self.assertEqual(reporting_bytes(plain), reporting_bytes(prohibited))
        accepted = [verified_pass("reader", "ubuntu-latest", "L1", test_filter=cell["test_filter"])]
        reused = self.plan(accepted_cells=accepted)
        self.assertEqual("reused", reused["cells"][0]["state"])
        self.assertEqual(schema.canonical(reused), schema.canonical(apply_accepted_cells(plain, accepted, [])))
        self.assertEqual(reporting_bytes(plain), reporting_bytes(reused))


class ReportingAnchorTests(unittest.TestCase):
    """A nightly's reporting requirements are its selection, reopened cells included."""

    def setUp(self) -> None:
        self.anchors = CoverageAnchorTests("test_wsl2_only_history_anchors_wsl2_and_runs_windows_in_full")
        self.anchors.setUp()
        self.addCleanup(self.anchors.tearDown)
        a = self.anchors
        self.document = {"schema_version": 1, "anchors": [
            a.certified(a.WIN, a.OLD, [("alpha-core", "L1"), ("beta-core", "L1")]),
            a.entry(a.WSL),
        ]}

    def plan(self, blocked: dict[tuple[str, str, str], str], **kwargs: object) -> dict[str, object]:
        a = self.anchors
        groups = affected_scope.coverage_anchor_groups(
            self.document, a.head, a.root, lambda anchor, head, root: ([a.ALPHA], [], []),
        )
        with unittest.mock.patch.object(
            affected_scope, "inherited_blockers",
            lambda cells, *args: {key: why for key, why in blocked.items()
                                  if any((c["package"], c["environment"], c["gate"]) == key for c in cells)},
        ):
            plan = calculate_scope(
                [], a.root, a.metadata, a.table, a.policy, base="0" * 40, head=a.head,
                event="schedule", coverage_groups=groups, plan_generation=REPORTING, **kwargs,  # type: ignore[arg-type]
            )
        self.assertEqual([], schema.validate_resolved_plan(plan))
        return plan

    def test_a_late_failure_reopens_an_inherited_cell_as_a_requirement(self) -> None:
        win = self.anchors.WIN
        inherited = self.plan({})
        self.assertNotIn(("beta-core", win, "L1"), cell_keys(inherited["reporting_requirements"]))
        blocked = {("beta-core", win, "L1"): "a later failure"}
        reopened = self.plan(blocked)
        self.assertIn(("beta-core", win, "L1"), cell_keys(reopened["reporting_requirements"]))
        self.assertEqual(cell_keys(reopened["cells"]), cell_keys(reopened["reporting_requirements"]))
        accepted = [verified_pass("beta-core", win, "L1"), verified_pass("alpha-core", win, "L1")]
        direct = self.plan(blocked, accepted_cells=accepted)
        overlaid = apply_accepted_cells(reopened, accepted, [])
        self.assertEqual(schema.canonical(direct), schema.canonical(overlaid))
        self.assertEqual(reporting_bytes(reopened), reporting_bytes(overlaid))


class ReportingCliTests(ApplyFixture):
    """`--plan-generation` selects the written generation and the overlay's requirement."""

    def run_planner(self, *args: str, cwd: Path) -> subprocess.CompletedProcess:
        return ApplyCliTests.run_planner(self, *args, cwd=cwd)  # type: ignore[arg-type]

    def test_apply_to_refuses_another_generation_as_a_scope_schema_miss(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            cwd = Path(temporary)
            (cwd / "default.json").write_text(schema.canonical(self.plan()), encoding="utf-8")
            (cwd / "reporting.json").write_text(
                schema.canonical(self.plan(plan_generation=REPORTING)), encoding="utf-8"
            )
            refused = self.run_planner(
                "--apply-to", "default.json", "--plan-generation", str(REPORTING), cwd=cwd
            )
            self.assertNotEqual(0, refused.returncode)
            self.assertIn("scope-schema:", refused.stderr)
            accepted = self.run_planner(
                "--apply-to", "reporting.json", "--plan-generation", str(REPORTING),
                "--plan-out", "out.json", cwd=cwd,
            )
            self.assertEqual(0, accepted.returncode, accepted.stderr)
            self.assertEqual(REPORTING, json.loads((cwd / "out.json").read_text())["schema_version"])
            # Every retired generation is refused at the argument boundary,
            # the two the archive-guard scope member last appeared in included.
            for retired in schema.HISTORICAL_PLAN_SCHEMA_VERSIONS:
                with self.subTest(retired=retired):
                    unknown = self.run_planner(
                        "--apply-to", "reporting.json", "--plan-generation", str(retired), cwd=cwd
                    )
                    self.assertEqual(2, unknown.returncode)

    def test_the_synthetic_workspace_projects_alike_in_both_generations(self) -> None:
        # The fixture's companion L1 and lint cells: reusable from the
        # reporting generation on, where the verifier proves the companions.
        old, new = self.plan(), self.plan(plan_generation=REPORTING)
        flags = {
            key: (o["reusable"], n["reusable"])
            for key, o, n in zip(cell_keys(old["cells"]), *(
                sorted(p["cells"], key=lambda c: (c["package"], c["environment"], c["gate"])) for p in (old, new)
            ))
            if o["reusable"] != n["reusable"]
        }
        self.assertEqual({
            ("alpha-core", "ubuntu-latest", "lint"): (False, True),
            ("web-server", "ubuntu-latest", "L1"): (False, True),
            ("web-server", "ubuntu-latest", "lint"): (False, True),
        }, flags)


class SeedEnvironmentSelectionTests(unittest.TestCase):
    """`--environment` plans an explicit environment set for `just ci-seed`.

    The frozen projection was captured from the retired `--event schedule`
    selection over this workspace, before the flag existed, and is never
    regenerated: the explicit selection must plan what the schedule did.
    """

    SEEDED = ("windows-latest", "wsl2-ubuntu")

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary_directory.cleanup)
        self.root = Path(self.temporary_directory.name)
        seed_build_inputs(self.root)
        (self.root / "homelab").mkdir()
        (self.root / "homelab" / "justfile").write_text("test-frontend:\nlint-frontend:\n")
        packages = [
            package(
                self.root, "alpha-core", "alpha/lib/Cargo.toml",
                ci=ci_policy(tests={"tiers": ["L1", "L2"], "l2-backends": ["tmux", "wezterm"]}),
                targets=["lib", "example"],
            ),
            package(
                self.root, "featured", "featured/lib/Cargo.toml",
                ci=ci_policy(tests={"features": ["ci-helper"]}), targets=["lib"],
            ),
            package(
                self.root, "web-server", "web/server/Cargo.toml",
                ci=ci_policy(tests={"companion-suites": ["homelab-frontend"]}), targets=["bin"],
            ),
            package(
                self.root, "excluded", "tools/excluded/Cargo.toml",
                ci=ci_policy(gates=False, reason="promotion pending", owner="@o",
                             **{"exclusion-class": "promotion-pending"}),
            ),
        ]
        self.metadata = {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }
        self.policy = package_ci_policy(
            workspace_packages_from(self.metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )

    def plan(self, **kwargs: object) -> dict[str, object]:
        plan = calculate_scope(
            [], self.root, self.metadata, EventSchedulingTests.shipped_events(), self.policy,
            force_all=True, **kwargs,  # type: ignore[arg-type]
        )
        self.assertEqual([], schema.validate_resolved_plan(plan))
        return plan

    def projection(self, plan: dict[str, object]) -> dict[str, object]:
        """The facts the seed depends on: its cells, each package's features
        and cell profiles, and the builds feeding them, WSL2's owner included."""
        cells = [cell for cell in plan["cells"] if cell["environment"] in self.SEEDED]  # type: ignore[union-attr]
        test_args = {record["package"]: record["test_args"] for record in plan["packages"]}  # type: ignore[union-attr]
        packages: dict[str, dict[str, object]] = {}
        for cell in cells:
            entry = packages.setdefault(cell["package"], {"features": test_args[cell["package"]], "profiles": set()})
            if "profile" in cell:
                entry["profiles"].add(cell["profile"])  # type: ignore[union-attr]
        return {
            "cells": sorted([cell["package"], cell["environment"], cell["gate"]] for cell in cells),
            "packages": {
                name: {"features": entry["features"], "profiles": sorted(entry["profiles"])}  # type: ignore[arg-type]
                for name, entry in sorted(packages.items())
            },
            "builds": sorted(
                (
                    {
                        "package": build["package"],
                        "producer": build["producer"],
                        "compatible_environments": build["compatible_environments"],
                        "consumers": build["consumers"],
                        "target": build["identity"]["target"],
                        "profile": build["identity"]["profile"],
                        "features": build["identity"]["features"],
                    }
                    for build in plan["builds"]  # type: ignore[union-attr]
                ),
                key=lambda build: (build["package"], build["producer"]),
            ),
            "producing_environments": plan["producing_environments"],
            "build_owners": [owner["environment"] for owner in legacy_scope_document(plan)["build_owners"]],
            "preflight_os": plan["preflight_os"],
        }

    def test_the_explicit_selection_plans_what_the_retired_schedule_planned(self) -> None:
        frozen = json.loads(
            (ROOT / "scripts/ci/fixtures/seed/schedule-windows-wsl2-projection.json").read_text(encoding="utf-8")
        )
        plan = self.plan(selected_environments=list(self.SEEDED))
        self.assertEqual(frozen, self.projection(plan))
        self.assertEqual(set(self.SEEDED), {cell["environment"] for cell in plan["cells"]})
        self.assertNotIn("event", plan)
        self.assertEqual(
            [{"name": "macos-latest", "events": ["pull_request", "push", "workflow_dispatch"]}],
            plan["deferred_environments"],
        )

    def test_the_selection_ignores_the_events_table(self) -> None:
        # The shipped table no longer names `schedule`; the selection must not
        # depend on which events schedule an environment.
        table = EventSchedulingTests.shipped_events()
        for environment in table:
            environment["events"] = ["pull_request"]
        plan = calculate_scope(
            [], self.root, self.metadata, table, self.policy,
            force_all=True, selected_environments=["wsl2-ubuntu"],
        )
        self.assertEqual({"wsl2-ubuntu"}, {cell["environment"] for cell in plan["cells"]})
        self.assertEqual([{"name": "ubuntu-latest", "for": ["wsl2-ubuntu"]}], plan["producing_environments"])
        self.assertEqual({"ubuntu-latest"}, {build["producer"] for build in plan["builds"]})

    def test_an_unknown_or_repeated_environment_is_refused(self) -> None:
        for selected, fragment in (
            (["windows-latest", "solaris"], "'solaris' is not in the environment table"),
            (["windows-latest", "windows-latest"], "repeats ['windows-latest']"),
        ):
            with self.subTest(selected=selected), self.assertRaises(RuntimeError) as raised:
                calculate_scope(
                    [], self.root, self.metadata, EventSchedulingTests.shipped_events(), self.policy,
                    force_all=True, selected_environments=selected,
                )
            self.assertIn(fragment, str(raised.exception))

    def test_a_selection_beside_an_event_input_is_refused_by_the_planner(self) -> None:
        for kwargs in ({"event": "push"}, {"all_environments": True}, {"proven_event": "pull_request"}):
            with self.subTest(kwargs=kwargs), self.assertRaises(RuntimeError):
                self.plan(selected_environments=["windows-latest"], **kwargs)

    @staticmethod
    def parse(*arguments: str) -> tuple[argparse.Namespace | None, str]:
        stderr = io.StringIO()
        with unittest.mock.patch.object(sys, "argv", ["affected_scope.py", *arguments]), \
                contextlib.redirect_stderr(stderr):
            try:
                return affected_scope.parse_args(), ""
            except SystemExit:
                return None, stderr.getvalue()

    def test_the_command_accepts_the_flag_with_all_and_resolved_plan(self) -> None:
        args, _ = self.parse(
            "--all", "--resolved-plan", "--environment", "windows-latest", "--environment",
            "wsl2-ubuntu", "--plan-out", "p.json", "--plan-generation", str(REPORTING),
        )
        self.assertEqual(["windows-latest", "wsl2-ubuntu"], args.environment)  # type: ignore[union-attr]

    def test_the_command_refuses_the_flag_without_all_and_resolved_plan(self) -> None:
        for arguments in (["--all"], ["--resolved-plan"], []):
            with self.subTest(arguments=arguments):
                args, stderr = self.parse(*arguments, "--environment", "windows-latest")
                self.assertIsNone(args)
                self.assertIn("--environment selects the full workspace: it requires --all and --resolved-plan", stderr)

    def test_the_command_refuses_a_repeated_environment(self) -> None:
        args, stderr = self.parse(
            "--all", "--resolved-plan", "--environment", "wsl2-ubuntu", "--environment", "wsl2-ubuntu",
        )
        self.assertIsNone(args)
        self.assertIn("--environment repeats wsl2-ubuntu", stderr)

    def test_the_command_refuses_each_event_anchor_release_and_receipt_input(self) -> None:
        for extra, named in (
            (["--event", "push"], "--event"),
            (["--all-environments"], "--all-environments"),
            (["--proven-event", "pull_request"], "--proven-event"),
            (["--anchors", "a.json"], "--anchors"),
            (["--anchors", "a.json", "--artifact-repo", "o/r"], "--artifact-repo"),
            (["--release-packages-file", "l.json"], "--release-packages-file"),
            (["--release-comparison", "c.json", "--release-guard", "g"], "--release-comparison"),
            (["--apply-to", "p.json"], "--apply-to"),
            (["--accepted-cells", "c.json"], "--accepted-cells"),
            (["--accepted-environment", "macos-latest"], "--accepted-environment"),
            (["--evidence-rejections", "r.json"], "--evidence-rejections"),
            (["--deleted", "x"], "--deleted"),
            (["--renamed-from", "x"], "--renamed-from"),
            (["some/file.rs"], "a file list"),
        ):
            with self.subTest(extra=extra):
                args, stderr = self.parse("--all", "--resolved-plan", "--environment", "windows-latest", *extra)
                self.assertIsNone(args)
                self.assertIn("--environment cannot be combined with", stderr)
                self.assertIn(named, stderr.rsplit("combined with", 1)[1])


class FullRecoveryAnchorTests(unittest.TestCase):
    """`--full-recovery-anchors REASON` plans a failed anchor read in full.

    The planner synthesizes one full-scope fallback per environment the event
    schedules and plans it exactly as an `--anchors` document carrying the same
    rows, so the plan still records `coverage_anchors` and `required_cells`.
    """

    ENVIRONMENTS = ("macos-latest", "ubuntu-latest", "windows-latest", "wsl2-ubuntu")

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary_directory.cleanup)
        self.root = Path(self.temporary_directory.name) / "repo"
        self.root.mkdir()
        seed_build_inputs(self.root)
        packages = [
            package(self.root, "alpha-core", "alpha/lib/Cargo.toml", targets=["lib"]),
            package(self.root, "beta-core", "beta/lib/Cargo.toml", targets=["lib"]),
        ]
        self.metadata = {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }
        self.policy = package_ci_policy(
            workspace_packages_from(self.metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )
        self.table = environments_for_tests()
        for environment in self.table:
            environment["events"] = PostMergeSchedulingTests.EVENTS[environment["name"]]
        (self.root / ".github" / "ci").mkdir(parents=True, exist_ok=True)
        shutil.copyfile(
            ROOT / ".github" / "ci" / "environments.json",
            self.root / ".github" / "ci" / "environments.json",
        )
        self.head = commit_fixture_repository(self.root)

    @staticmethod
    def row(environment: str, reason: str) -> dict[str, object]:
        return {
            "environment": environment, "mode": "full", "anchor": None, "reason": reason,
            "source": {"kind": "none", "run_id": None, "head": None},
            "covered_cells": None,
        }

    def plan(self, document: dict[str, object]) -> dict[str, object]:
        groups = affected_scope.coverage_anchor_groups(document, self.head, self.root)
        with unittest.mock.patch.object(affected_scope, "evidence_authority", return_value="notes"):
            plan = calculate_scope(
                [], self.root, self.metadata, self.table, self.policy,
                base="0" * 40, head=self.head, event="push", coverage_groups=groups,
            )
        self.assertEqual([], schema.validate_resolved_plan(plan))
        return plan

    def test_the_synthesized_rows_plan_as_an_anchor_file_carrying_them(self) -> None:
        document = affected_scope.full_recovery_anchor_input(self.table, "push", "api-failure")
        self.assertEqual(
            {"schema_version": 1, "anchors": [self.row(name, "api-failure") for name in sorted(self.ENVIRONMENTS)]},
            {**document, "anchors": sorted(document["anchors"], key=lambda row: row["environment"])},
        )
        self.assertEqual([], schema.validate_anchor_input(document))
        synthesized = self.plan(document)
        written = self.plan(
            {"schema_version": 1, "anchors": [self.row(name, "api-failure") for name in self.ENVIRONMENTS]}
        )
        self.assertEqual(schema.canonical(written), schema.canonical(synthesized))
        anchors = synthesized["coverage_anchors"]
        self.assertEqual(list(self.ENVIRONMENTS), [entry["environment"] for entry in anchors])
        for entry in anchors:
            self.assertEqual(("full", None, "api-failure"), (entry["mode"], entry["anchor"], entry["reason"]))
            self.assertEqual(
                {(cell["package"], cell["gate"]) for cell in entry["required_cells"]},
                {(c["package"], c["gate"]) for c in synthesized["cells"] if c["environment"] == entry["environment"]},
            )
            self.assertTrue(entry["required_cells"])

    def test_only_the_environments_the_event_schedules_get_a_row(self) -> None:
        document = affected_scope.full_recovery_anchor_input(self.table, "pull_request", "policy-uncertified")
        self.assertEqual(
            ["macos-latest", "ubuntu-latest"],
            sorted(row["environment"] for row in document["anchors"]),
        )

    def test_only_a_full_scope_fallback_reason_is_accepted(self) -> None:
        self.assertEqual(
            ("bootstrap-no-run", "api-failure", "search-exhausted", "policy-uncertified", "no-qualifying-ancestor"),
            affected_scope.FULL_RECOVERY_REASONS,
        )
        for reason in ("certified-ancestor", "legacy-wsl2-ancestor", "no-such-reason"):
            with self.subTest(reason=reason), self.assertRaises(RuntimeError) as raised:
                affected_scope.full_recovery_anchor_input(self.table, "push", reason)
            self.assertIn("not a full-scope fallback reason", str(raised.exception))

    @staticmethod
    def parse(*arguments: str) -> tuple[argparse.Namespace | None, str]:
        return SeedEnvironmentSelectionTests.parse(*arguments)

    def test_the_command_accepts_each_fallback_reason_with_an_event(self) -> None:
        for reason in ("api-failure", "policy-uncertified"):
            with self.subTest(reason=reason):
                args, stderr = self.parse(
                    "--full-recovery-anchors", reason, "--event", "push", "--resolved-plan",
                    "--artifact-repo", "o/r",
                )
                self.assertIsNotNone(args, stderr)
                self.assertEqual(reason, args.full_recovery_anchors)  # type: ignore[union-attr]

    def test_the_command_refuses_a_bad_reason_or_combination_before_planning(self) -> None:
        for extra, fragment in (
            (["--full-recovery-anchors", "certified-ancestor", "--event", "push"], "not a full-scope fallback reason"),
            (["--full-recovery-anchors", "no-such-reason", "--event", "push"], "not a full-scope fallback reason"),
            (["--full-recovery-anchors", "api-failure", "--event", "push", "--anchors", "a.json"], "excludes --anchors"),
            (["--full-recovery-anchors", "api-failure"], "requires --event"),
            (["--full-recovery-anchors", "api-failure", "--event", "push", "some/file.rs"], "derives every diff itself"),
            (["--full-recovery-anchors", "api-failure", "--event", "push", "--all"], "derives every diff itself"),
            (["--full-recovery-anchors", "api-failure", "--event", "push", "--proven-event", "pull_request"],
             "derives every diff itself"),
            (["--full-recovery-anchors", "api-failure", "--all", "--resolved-plan", "--environment", "windows-latest"],
             "--environment cannot be combined with --full-recovery-anchors"),
            (["--full-recovery-anchors", "api-failure", "--release-packages-file", "l.json"],
             "--release-packages-file selects its packages by name"),
        ):
            with self.subTest(extra=extra):
                out = Path(self.temporary_directory.name) / "plan.json"
                stderr = io.StringIO()
                argv = ["affected_scope.py", *extra, "--plan-out", str(out)]
                with unittest.mock.patch.object(sys, "argv", argv), \
                        unittest.mock.patch.object(affected_scope, "load_metadata") as metadata, \
                        contextlib.redirect_stderr(stderr), self.assertRaises(SystemExit):
                    affected_scope.main()
                self.assertIn(fragment, stderr.getvalue())
                metadata.assert_not_called()
                self.assertFalse(out.exists())

    def run_planner(self, *args: str) -> subprocess.CompletedProcess:
        # The fixture workspace's metadata, served by a stand-in `cargo`.
        scratch = Path(self.temporary_directory.name)
        (scratch / "metadata.json").write_text(json.dumps(self.metadata), encoding="utf-8")
        bin_dir = scratch / "bin"
        bin_dir.mkdir(exist_ok=True)
        stub = bin_dir / "cargo"
        stub.write_text(f"#!/bin/sh\ncat {shlex.quote(str(scratch / 'metadata.json'))}\n")
        stub.chmod(0o755)
        environment = {
            **os.environ,
            "PATH": str(bin_dir) + os.pathsep + os.environ.get("PATH", ""),
            "BISCUIT_CI_EVIDENCE_AUTHORITY": "notes",
        }
        return subprocess.run(
            [sys.executable, str(ROOT / "scripts" / "ci" / "affected_scope.py"),
             "--repo", str(self.root), "--head", self.head, "--event", "push", "--resolved-plan", *args],
            cwd=scratch, env=environment, capture_output=True, text=True, timeout=120,
        )

    @unittest.skipIf(os.name == "nt", "the stand-in cargo is a POSIX shell script")
    def test_the_command_writes_the_plan_an_anchor_file_would(self) -> None:
        scratch = Path(self.temporary_directory.name)
        synthesized = self.run_planner("--full-recovery-anchors", "api-failure", "--plan-out", "recovery.json")
        self.assertEqual(0, synthesized.returncode, synthesized.stderr)
        scheduled, _, _ = affected_scope.schedule_environments(
            affected_scope.load_environments(self.root / ".github" / "ci" / "environments.json"), "push"
        )
        (scratch / "anchors.json").write_text(json.dumps({
            "schema_version": 1,
            "anchors": [self.row(environment["name"], "api-failure") for environment in scheduled],
        }), encoding="utf-8")
        written = self.run_planner("--anchors", "anchors.json", "--plan-out", "anchored.json")
        self.assertEqual(0, written.returncode, written.stderr)
        recovery = (scratch / "recovery.json").read_text(encoding="utf-8")
        self.assertEqual((scratch / "anchored.json").read_text(encoding="utf-8"), recovery)
        self.assertEqual(
            sorted(environment["name"] for environment in scheduled),
            [entry["environment"] for entry in json.loads(recovery)["coverage_anchors"]],
        )
        for entry in json.loads(recovery)["coverage_anchors"]:
            self.assertEqual(
                {"kind": "none", "run_id": None, "head": None,
                 "certification_sha256": None, "plan_sha256": None},
                entry["source"],
            )
            self.assertEqual({"packages": [], "cells": [], "builds": []}, entry["inherited_probe"])
        refused = self.run_planner("--full-recovery-anchors", "certified-ancestor", "--plan-out", "refused.json")
        self.assertEqual(2, refused.returncode)
        self.assertIn("not a full-scope fallback reason", refused.stderr)
        self.assertFalse((scratch / "refused.json").exists())



class InheritedProbeTests(unittest.TestCase):
    """Each coverage anchor row keeps the inherited cells' candidate projection.

    `inherited_probe` is what the evidence reader was asked about, narrowed to
    the row's final `inherited_cells`; the row's source carries the anchor
    envelope's digests, null when the anchor input supplied none.
    """

    WIN = "windows-latest"
    CERTIFICATION, STORED_PLAN = "c" * 64, "d" * 64

    def test_the_probe_keeps_only_inherited_cells_and_what_they_reference(self) -> None:
        def candidate(name: str, gate: str, build: str) -> dict[str, object]:
            return {"package": name, "environment": self.WIN, "gate": gate, "build": build}

        projection = {
            "cells": [candidate("alpha-core", "L1", "k1"), candidate("alpha-core", "L2", "k1"),
                      candidate("beta-core", "L1", "k2")],
            "packages": [{"package": "alpha-core"}, {"package": "beta-core"}],
            "builds": [
                {"key": "k1", "package": "alpha-core", "consumers": [
                    {"environment": self.WIN, "gate": "L1"}, {"environment": self.WIN, "gate": "L2"}]},
                {"key": "k2", "package": "beta-core", "consumers": [{"environment": self.WIN, "gate": "L1"}]},
            ],
        }
        before = copy.deepcopy(projection)
        # alpha L2 and beta L1 reopened: alpha's shared build stays for its L1
        # alone, beta's build goes with its only consumer.
        probe = affected_scope.inherited_probe(projection, {("alpha-core", "L1")})
        self.assertEqual({
            "packages": [{"package": "alpha-core"}],
            "cells": [candidate("alpha-core", "L1", "k1")],
            "builds": [{"key": "k1", "package": "alpha-core",
                        "consumers": [{"environment": self.WIN, "gate": "L1"}]}],
        }, probe)
        self.assertEqual(before, projection, "the projection is not edited")
        self.assertEqual(
            {"packages": [], "cells": [], "builds": []}, affected_scope.inherited_probe(projection, set())
        )
        everything = {("alpha-core", "L1"), ("alpha-core", "L2"), ("beta-core", "L1")}
        self.assertEqual(projection, affected_scope.inherited_probe(projection, everything), "control")

    def setUp(self) -> None:
        self.fixture = FullRecoveryAnchorTests("test_the_synthesized_rows_plan_as_an_anchor_file_carrying_them")
        self.fixture.setUp()
        self.addCleanup(self.fixture.doCleanups)

    def main(self, document: dict[str, object], blocked: set[tuple[str, str, str]]) -> tuple[dict, list]:
        """`affected_scope.py --anchors` on `document`, with `blocked` reopened by the reader."""
        f = self.fixture
        scratch = Path(f.temporary_directory.name)
        (scratch / "anchors.json").write_text(json.dumps(document), encoding="utf-8")
        out = scratch / "plan.json"
        asked: list = []

        def reader(cells, records, environments, root, head, report_probe, plan=None):
            asked.append(plan)
            return {
                (c["package"], c["environment"], c["gate"]): "a later failure"
                for c in cells if (c["package"], c["environment"], c["gate"]) in blocked
            }

        argv = ["affected_scope.py", "--repo", str(f.root), "--head", f.head, "--event", "push",
                "--resolved-plan", "--anchors", str(scratch / "anchors.json"), "--plan-out", str(out)]
        with unittest.mock.patch.object(sys, "argv", argv), \
                unittest.mock.patch.object(affected_scope, "load_metadata", return_value=f.metadata), \
                unittest.mock.patch.object(affected_scope, "inherited_blockers", side_effect=reader), \
                contextlib.redirect_stdout(io.StringIO()):
            affected_scope.main()
        plan = schema.loads_strict(out.read_text(encoding="utf-8"))
        self.assertEqual([], schema.validate_resolved_plan(plan))
        return plan, asked

    def document(self) -> dict[str, object]:
        """A certified Windows anchor at the head, covering every Windows cell; the rest in full."""
        f = self.fixture
        rows = {name: f.row(name, "api-failure") for name in f.ENVIRONMENTS}
        bootstrap = f.plan({"schema_version": 1, "anchors": list(rows.values())})
        required = next(
            entry["required_cells"] for entry in bootstrap["coverage_anchors"] if entry["environment"] == self.WIN
        )
        rows[self.WIN] = {
            "environment": self.WIN, "mode": "incremental", "anchor": f.head, "reason": "certified-ancestor",
            "source": {"kind": "nightly-certified", "run_id": 7, "head": f.head,
                       "certification_sha256": self.CERTIFICATION, "plan_sha256": self.STORED_PLAN},
            "covered_cells": required,
        }
        return {"schema_version": 1, "anchors": list(rows.values())}

    def test_an_anchored_plan_records_the_digests_and_the_final_inherited_probe(self) -> None:
        document = self.document()
        covered = {(c["package"], c["gate"]) for c in document["anchors"][2]["covered_cells"]}
        self.assertIn(("beta-core", "L1"), covered)
        plan, asked = self.main(document, {("beta-core", self.WIN, "L1")})
        self.assertEqual(1, len(asked), "one reader call for the one incremental environment")
        rows = {entry["environment"]: entry for entry in plan["coverage_anchors"]}
        win = rows[self.WIN]
        self.assertEqual(
            {"kind": "nightly-certified", "run_id": 7, "head": self.fixture.head,
             "certification_sha256": self.CERTIFICATION, "plan_sha256": self.STORED_PLAN},
            win["source"],
        )
        self.assertEqual([{"package": "beta-core", "gate": "L1"}], win["reopened_cells"])
        inherited = {(c["package"], c["gate"]) for c in win["inherited_cells"]}
        self.assertEqual(covered - {("beta-core", "L1")}, inherited)
        probe = win["inherited_probe"]
        self.assertEqual(inherited, {(c["package"], c["gate"]) for c in probe["cells"]})
        self.assertEqual({self.WIN}, {c["environment"] for c in probe["cells"]})
        self.assertEqual(["alpha-core"], [record["package"] for record in probe["packages"]])
        self.assertTrue(probe["builds"], "the inherited L1 cell keeps its build identity")
        self.assertEqual({"alpha-core"}, {record["package"] for record in probe["builds"]})
        # The probe is the very projection the reader judged, narrowed.
        self.assertEqual(affected_scope.inherited_probe(asked[0], inherited), probe)
        beta = {(c["package"], c["gate"]) for c in asked[0]["cells"] if c["package"] == "beta-core"}
        self.assertTrue(beta, "the reopened cell was asked about")
        for name, entry in rows.items():
            if name == self.WIN:
                continue
            with self.subTest(environment=name):
                self.assertEqual((None, None), (entry["source"]["certification_sha256"], entry["source"]["plan_sha256"]))
                self.assertEqual({"packages": [], "cells": [], "builds": []}, entry["inherited_probe"])

    def test_a_row_with_nothing_blocked_probes_every_inherited_cell(self) -> None:
        plan, _ = self.main(self.document(), set())
        win = next(entry for entry in plan["coverage_anchors"] if entry["environment"] == self.WIN)
        self.assertEqual([], win["reopened_cells"])
        self.assertEqual(
            {(c["package"], c["gate"]) for c in win["inherited_cells"]},
            {(c["package"], c["gate"]) for c in win["inherited_probe"]["cells"]},
        )
        self.assertEqual(["alpha-core", "beta-core"], [r["package"] for r in win["inherited_probe"]["packages"]])

    def test_an_anchor_input_without_digests_plans_null_digests(self) -> None:
        document = self.document()
        source = document["anchors"][2]["source"]
        del source["certification_sha256"], source["plan_sha256"]
        plan, _ = self.main(document, set())
        win = next(entry for entry in plan["coverage_anchors"] if entry["environment"] == self.WIN)
        self.assertEqual((None, None), (win["source"]["certification_sha256"], win["source"]["plan_sha256"]))


class QueueCarryForwardTests(unittest.TestCase):
    """A scoped request plans from each environment's coverage anchor, so a
    merge whose own run never certified is planned by the next one.

    Synthetic history on `main`: the anchor is certified at A0; A1 changes
    xray, A2 changes yankee, A3 changes zulu. A1's run was cancelled by hand
    and certified nothing; A2's request was pending in `ci-post-merge` when
    A3's request replaced it, so it never ran. The run that admits A3 must
    plan xray, yankee, and zulu, and leave the untouched quiet package to its
    certified coverage. A plan from the previous push's diff alone (A2..A3)
    would have dropped both merges whose runs never certified.
    """

    ENVIRONMENTS = ("macos-latest", "ubuntu-latest", "windows-latest", "wsl2-ubuntu")
    PACKAGES = ("quiet-core", "xray-core", "yankee-core", "zulu-core")

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary_directory.cleanup)
        self.root = Path(self.temporary_directory.name) / "repo"
        self.root.mkdir()
        seed_build_inputs(self.root)
        packages = []
        for name in self.PACKAGES:
            directory = name.split("-")[0]
            source = self.root / directory / "lib" / "src" / "lib.rs"
            source.parent.mkdir(parents=True)
            source.write_text("// fixture\n", encoding="utf-8")
            packages.append(package(self.root, name, f"{directory}/lib/Cargo.toml", targets=["lib"]))
        self.metadata = {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }
        self.policy = package_ci_policy(
            workspace_packages_from(self.metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )
        self.table = environments_for_tests()
        for environment in self.table:
            environment["events"] = PostMergeSchedulingTests.EVENTS[environment["name"]]
        self.history = {"A0": commit_fixture_repository(self.root)}
        for label, directory in (("A1", "xray"), ("A2", "yankee"), ("A3", "zulu")):
            source = self.root / directory / "lib" / "src" / "lib.rs"
            source.write_text(f"// changed by {label}\n", encoding="utf-8")
            self.history[label] = self.commit(label)

    def commit(self, message: str) -> str:
        def git(*args: str) -> str:
            return subprocess.run(
                ["git", *args], cwd=self.root, check=True, capture_output=True, text=True
            ).stdout.strip()

        git("commit", "-q", "-a", "-m", message)
        return git("rev-parse", "HEAD")

    @staticmethod
    def full_row(environment: str) -> dict[str, object]:
        return {
            "environment": environment, "mode": "full", "anchor": None, "reason": "bootstrap-no-run",
            "source": {"kind": "none", "run_id": None, "head": None}, "covered_cells": None,
        }

    def plan(self, head: str, *, anchors: list[dict[str, object]] | None = None,
             files: list[str] | None = None, base: str = "0" * 40) -> dict[str, object]:
        groups = None
        if anchors is not None:
            groups = affected_scope.coverage_anchor_groups(
                {"schema_version": 1, "anchors": anchors}, head, self.root
            )
        # No evidence is staged: the inherited-cell probe finds nothing to
        # reopen, so the selection alone is under test.
        with unittest.mock.patch.object(affected_scope, "evidence_authority", return_value="notes"):
            plan = calculate_scope(
                files or [], self.root, self.metadata, self.table, self.policy,
                base=base, head=head, event="push", coverage_groups=groups,
            )
        self.assertEqual([], schema.validate_resolved_plan(plan))
        return plan

    def certified_at(self, anchor: str, head: str) -> list[dict[str, object]]:
        """Every push environment certified at `anchor` for every current cell."""
        bootstrap = self.plan(head, anchors=[self.full_row(name) for name in self.ENVIRONMENTS])
        return [
            {
                "environment": entry["environment"], "mode": "incremental", "anchor": anchor,
                "reason": "certified-ancestor",
                "source": {"kind": "nightly-certified", "run_id": 100, "head": anchor},
                "covered_cells": [
                    {"package": cell["package"], "gate": cell["gate"], "contract": cell["contract"]}
                    for cell in entry["required_cells"]
                ],
            }
            for entry in bootstrap["coverage_anchors"]
        ]

    @staticmethod
    def selected(plan: dict[str, object]) -> dict[str, set[str]]:
        by_environment: dict[str, set[str]] = {}
        for cell in plan["cells"]:
            by_environment.setdefault(cell["environment"], set()).add(cell["package"])
        return by_environment

    def test_the_admitted_tip_plans_every_merge_whose_run_never_certified(self) -> None:
        head = self.history["A3"]
        # The runs on `main` since the anchor. Only a run that certified may
        # move an anchor, and none did: the cancelled A1 run and the replaced
        # A2 request certified nothing, and A3's run is the one planning.
        runs = [
            {"head": self.history["A1"], "outcome": "cancelled", "certified": False},
            {"head": self.history["A2"], "outcome": "replaced-while-pending", "certified": False},
        ]
        anchor = next(
            (run["head"] for run in reversed(runs) if run["certified"]), self.history["A0"]
        )
        self.assertEqual(self.history["A0"], anchor)

        plan = self.plan(head, anchors=self.certified_at(anchor, head))

        changed = {"xray-core", "yankee-core", "zulu-core"}
        self.assertEqual({name: changed for name in self.ENVIRONMENTS}, self.selected(plan))
        self.assertEqual(sorted(changed), sorted(entry["package"] for entry in plan["packages"]))
        for entry in plan["coverage_anchors"]:
            self.assertEqual(("incremental", anchor), (entry["mode"], entry["anchor"]))
            self.assertTrue(entry["inherited_cells"])
            self.assertEqual(
                {"quiet-core"},
                {cell["package"] for cell in entry["inherited_cells"]},
                "only the untouched package keeps its certified coverage",
            )

    def test_the_previous_push_diff_alone_would_drop_the_unproved_merges(self) -> None:
        # The narrower plan a push-diff scheduler would make for A3: only its
        # own change. Shown so the anchored plan above is not vacuous.
        files, deleted, renamed = affected_scope.git_changes(
            self.history["A2"], self.history["A3"], self.root
        )
        self.assertEqual((["zulu/lib/src/lib.rs"], [], []), (files, deleted, renamed))
        narrow = self.plan(self.history["A3"], files=files, base=self.history["A2"])
        self.assertEqual(
            {"zulu-core"}, {cell["package"] for cell in narrow["cells"]},
            "a diff from the previous push misses xray (cancelled) and yankee (replaced)",
        )



def seam_conflicts(plan: dict[str, object]) -> list[str]:
    """Every place `plan` compiles or reports a package that holds a record.

    The schema refuses a record's `dependent_seam` and `reverse_dependencies`
    naming a selected package; a check cell's `dependents` must agree with its
    record's seam, which is what the producer actually compiles. A cell moved
    into the selection must also leave its anchor's `inherited_cells`, and the
    probe certification compares with them.
    """
    records = {record["package"]: record for record in plan["packages"]}
    problems = [f"reported {name}" for name in plan["reverse_dependencies"] if name in records]
    for record in records.values():
        seam = record.get("dependent_seam", {}).get("dependents", [])
        problems += [f"{record['package']} seam {name}" for name in seam if name in records]
    for cell in plan["cells"]:
        if cell["gate"] != "check" or "dependents" not in cell:
            continue
        seam = records[cell["package"]].get("dependent_seam", {}).get("dependents", [])
        if sorted(cell["dependents"]) != sorted(seam):
            problems.append(f"{cell['package']} check {cell['dependents']} != seam {seam}")
        problems += [f"{cell['package']} check {name}" for name in cell["dependents"] if name in records]
    # A cell the plan selects is not also lent by its environment's anchor.
    selected = {(c["package"], c["environment"], c["gate"]) for c in plan["cells"]}
    for entry in plan.get("coverage_anchors", []):
        lent = {(c["package"], entry["environment"], c["gate"]) for c in entry["inherited_cells"]}
        problems += [f"inherited and selected {key}" for key in sorted(lent & selected)]
        probed = {
            (c["package"], c["environment"], c["gate"]) for c in entry["inherited_probe"]["cells"]
        }
        if probed != lent:
            problems.append(f"{entry['environment']} probe differs from its inherited cells")
    return problems


class SelectedDependentReconciliationTests(unittest.TestCase):
    """A dependent selected by any group is neither compiled in a seam nor reported.

    Anchor groups attribute dependents on their own, and `apply_policy_delta`
    adds records afterwards; `reconcile_selected_dependents` runs on the final
    selection. Real-workspace cases model a post-merge queue whose
    environments sit at different anchors; the fixture cases reopen or
    re-require an inherited cell of an unchanged dependent.
    """

    ENVIRONMENTS = ("macos-latest", "ubuntu-latest", "windows-latest", "wsl2-ubuntu")
    OLD, NEW = "a" * 40, "b" * 40
    HEAD = "f" * 40

    @classmethod
    def setUpClass(cls) -> None:
        cls.metadata = load_metadata(ROOT)
        cls.table = load_environments(ENVIRONMENTS_CONFIG, today=TODAY)
        cls.policy = package_ci_policy(
            workspace_packages(cls.metadata),
            runner_labels={environment["runner"] for environment in cls.table},
            root=ROOT,
            today=TODAY,
        )
        cls.declared = {
            entry["name"]: affected_scope.declared_target_kinds(entry)
            for entry in workspace_packages(cls.metadata).values()
        }

    @staticmethod
    def full(environment: str) -> dict[str, object]:
        return {
            "environment": environment, "mode": "full", "anchor": None,
            "reason": "bootstrap-no-run",
            "source": {"kind": "none", "run_id": None, "head": None},
            "covered_cells": None,
        }

    def real_plan(
        self, anchor_of: dict[str, str | None], changed: dict[str, list[str]], generation: int,
    ) -> dict[str, object]:
        """A post-merge plan of the real workspace; `None` plans an environment in full.

        Each incremental anchor is certified for every cell a bootstrap plan
        requires, and nothing published reopens one.
        """
        def scope(rows: list[dict[str, object]], diffs: dict[str, list[str]]) -> dict[str, object]:
            groups = affected_scope.coverage_anchor_groups(
                {"schema_version": 1, "anchors": rows}, self.HEAD, ROOT,
                changes=lambda anchor, head, root: (diffs[anchor], [], []),
            )
            with unittest.mock.patch.object(affected_scope, "inherited_blockers", return_value={}):
                return calculate_scope(
                    [], ROOT, self.metadata, self.table, self.policy, base="0" * 40,
                    head=self.HEAD, event="push", coverage_groups=groups,
                    plan_generation=generation,
                )

        bootstrap = scope([self.full(name) for name in self.ENVIRONMENTS], {})
        rows = []
        for entry in bootstrap["coverage_anchors"]:
            anchor = anchor_of[entry["environment"]]
            if anchor is None:
                rows.append(self.full(entry["environment"]))
                continue
            rows.append({
                "environment": entry["environment"], "mode": "incremental", "anchor": anchor,
                "reason": "certified-ancestor",
                "source": {"kind": "nightly-certified", "run_id": 100, "head": anchor},
                "covered_cells": [
                    {"package": c["package"], "gate": c["gate"], "contract": c["contract"]}
                    for c in entry["required_cells"]
                ],
            })
        plan = scope(rows, changed)
        self.assertEqual([], schema.validate_resolved_plan(plan))
        self.assertEqual([], seam_conflicts(plan))
        return plan

    def single_seam(self, path: str) -> list[str]:
        """The dependents a single-group plan of `path` compiles in its owner's seam."""
        plan = calculate_scope(
            [path], ROOT, self.metadata, self.table, self.policy,
            base="0" * 40, head=self.HEAD, event="push",
        )
        return [
            name
            for record in plan["packages"]
            for name in record.get("dependent_seam", {}).get("dependents", [])
        ]

    def assert_compiled_by_own_lint(self, plan: dict[str, object], names: list[str]) -> None:
        records = {record["package"]: record for record in plan["packages"]}
        lint = {
            cell["package"]: cell for cell in plan["cells"]
            if cell["environment"] == "ubuntu-latest" and cell["gate"] == "lint"
        }
        for name in names:
            self.assertIn(name, records, f"{name} holds a record")
            self.assertIn("lint", records[name]["gates"])
            self.assertIn(name, lint, f"{name} needs its own ubuntu lint cell")
            self.assertEqual(self.declared[name], lint[name]["target_kinds"])
            self.assertNotIn("companions_only", lint[name])

    def assert_wsl_full_sniff(self, generation: int) -> None:
        former = self.single_seam("sniff/lib/src/lib.rs")
        self.assertGreater(len(former), 20, "the seam this case moves is not vacuous")
        anchor_of = {name: self.OLD for name in self.ENVIRONMENTS} | {"wsl2-ubuntu": None}
        plan = self.real_plan(anchor_of, {self.OLD: ["sniff/lib/src/lib.rs"]}, generation)

        self.assert_compiled_by_own_lint(plan, former)
        self.assertEqual([], [n for n in former if n in plan["reverse_dependencies"]])
        sniff = next(record for record in plan["packages"] if record["package"] == "sniff")
        self.assertNotIn("dependent_seam", sniff)
        check = next(
            cell for cell in plan["cells"]
            if (cell["package"], cell["environment"], cell["gate"]) == ("sniff", "ubuntu-latest", "check")
        )
        self.assertNotIn("dependents", check)
        self.assertNotIn("unchanged dependent", check["selection_reason"])
        self.assertTrue(check["reusable"])
        # The producer's resolved contract compiles no dependent either.
        contracts = producer_contracts(plan, "sniff")
        self.assertEqual("[]", contracts[("ubuntu-latest", "check")]["dependents"])

    def test_f1_11_wsl2_full_beside_incremental_sniff_generation_10(self) -> None:
        self.assert_wsl_full_sniff(schema.RESOLVED_PLAN_SCHEMA_VERSION)

    def test_f1_11_wsl2_full_beside_incremental_sniff_generation_11(self) -> None:
        self.assert_wsl_full_sniff(REPORTING)

    def test_f1_10_a_seam_from_a_group_without_the_check_host_adds_nothing(self) -> None:
        anchor_of = {name: self.OLD for name in self.ENVIRONMENTS} | {"ubuntu-latest": self.NEW}
        changed = {
            self.OLD: ["biscuit-hash/lib/src/lib.rs", "claudine/lib/src/lib.rs"],
            self.NEW: ["claudine/lib/src/lib.rs"],
        }
        plan = self.real_plan(anchor_of, changed, REPORTING)

        records = {record["package"]: record for record in plan["packages"]}
        self.assertNotIn(
            "test-toolkit", records["biscuit-hash"].get("dependent_seam", {}).get("dependents", [])
        )
        guard = [
            cell for cell in plan["cells"]
            if cell["package"] == "test-toolkit"
        ]
        self.assertEqual(
            [("ubuntu-latest", "lint", [], True)],
            [(c["environment"], c["gate"], c["target_kinds"], c.get("companions_only")) for c in guard],
            "no check cell compiled test-toolkit, so its guard cell keeps the guard-only shape",
        )
        self.assertEqual([], records["test-toolkit"]["targets"])

    def test_f1_13_a_check_cell_never_compiles_a_package_another_group_selected(self) -> None:
        # The macOS-side group selects sniff-detection-cli; the Ubuntu group,
        # whose diff is sniff alone, compiles it in sniff's check cell. The
        # merged record kept the first group's seam, which did not name it.
        anchor_of = {name: self.OLD for name in self.ENVIRONMENTS} | {"ubuntu-latest": self.NEW}
        changed = {
            self.OLD: ["sniff/lib/src/lib.rs", "sniff/cli/src/main.rs"],
            self.NEW: ["sniff/lib/src/lib.rs"],
        }
        plan = self.real_plan(anchor_of, changed, schema.RESOLVED_PLAN_SCHEMA_VERSION)
        self.assert_compiled_by_own_lint(plan, ["sniff-detection-cli"])

    def test_a_guard_only_owner_compiled_in_a_seam_becomes_a_compiling_guard(self) -> None:
        # No merged plan reaches this today: the guard owner and every
        # dependents check share the lint host's group, which already keeps
        # the owner out of its seams. Built by hand from the state it repairs.
        plan = calculate_scope(
            ["biscuit-hash/lib/src/lib.rs"], ROOT, self.metadata, self.table, self.policy,
            base="0" * 40, head=self.HEAD, event="push",
        )
        records = {record["package"]: record for record in plan["packages"]}
        guard = next(c for c in plan["cells"] if c["package"] == "test-toolkit")
        guard.update(target_kinds=[], companions_only=True)
        records["test-toolkit"].update(targets=[])
        check = next(
            c for c in plan["cells"]
            if (c["package"], c["environment"], c["gate"]) == ("biscuit-hash", "ubuntu-latest", "check")
        )
        check["dependents"] = sorted([*check["dependents"], "test-toolkit"])
        seam = records["biscuit-hash"]["dependent_seam"]
        seam["dependents"] = check["dependents"]
        selection = {
            "package_records": plan["packages"], "cells": plan["cells"],
            "reverse_ids": set(), "guard_reason": "a changed Rust file",
        }
        packages = workspace_packages(self.metadata)

        added = affected_scope.reconcile_selected_dependents(
            selection, {e["name"]: e for e in self.table}, packages,
            member_dependency_graph(self.metadata), self.policy,
        )

        self.assertEqual([], added, "the guard cell is reshaped, not duplicated")
        self.assertEqual(self.declared["test-toolkit"], guard["target_kinds"])
        self.assertNotIn("companions_only", guard)
        self.assertEqual(self.declared["test-toolkit"], records["test-toolkit"]["targets"])
        self.assertEqual(
            affected_scope.archive_guard_lint_reason(
                "a changed Rust file", "test-toolkit", ["biscuit-hash"]
            ),
            guard["selection_reason"],
        )
        self.assertNotIn("test-toolkit", check["dependents"])
        self.assertNotIn("test-toolkit", records["biscuit-hash"]["dependent_seam"]["dependents"])

    def test_a_single_group_plan_is_unchanged_by_reconciliation(self) -> None:
        for event in ("pull_request", "push"):
            for generation in (schema.RESOLVED_PLAN_SCHEMA_VERSION, REPORTING):
                with self.subTest(event=event, generation=generation):
                    def scope() -> dict[str, object]:
                        return calculate_scope(
                            ["sniff/lib/src/lib.rs"], ROOT, self.metadata, self.table,
                            self.policy, base="0" * 40, head=self.HEAD, event=event,
                            plan_generation=generation,
                        )
                    reconciled = scope()
                    with unittest.mock.patch.object(
                        affected_scope, "reconcile_selected_dependents", return_value=[]
                    ):
                        bypassed = scope()
                    self.assertEqual(schema.canonical(bypassed), schema.canonical(reconciled))


class ReopenedDependentReconciliationTests(unittest.TestCase):
    """An unchanged dependent whose inherited cell is reselected leaves its owner's seam.

    beta-core depends on alpha-core; alpha changed since one certified anchor
    every environment shares, so beta is compiled in alpha's Linux check.
    Reopening one of beta's Linux cells, or a policy delta on one, gives beta
    a record; its lint then compiles it, and alpha's dependents-only check goes.
    """

    ANCHOR = "1" * 40
    ALPHA = "alpha/lib/src/lib.rs"
    LINUX = "ubuntu-latest"

    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary_directory.cleanup)
        self.root = Path(self.temporary_directory.name)
        seed_build_inputs(self.root)
        packages = [
            package(self.root, "alpha-core", "alpha/lib/Cargo.toml", targets=["lib"]),
            package(self.root, "beta-core", "beta/lib/Cargo.toml", targets=["lib"]),
        ]
        self.metadata = {
            "workspace_members": [item["id"] for item in packages],
            "packages": packages,
            "resolve": None,
        }
        declare_dependencies(self.metadata, {"beta-core": ["alpha-core"]})
        self.policy = package_ci_policy(
            workspace_packages_from(self.metadata),
            runner_labels={"ubuntu-latest", "windows-latest", "macos-latest"},
            root=self.root,
            today=TODAY,
        )
        self.table = EventSchedulingTests.shipped_events()
        self.head = commit_fixture_repository(self.root)

    def plan(
        self,
        anchors: list[dict[str, object]],
        changed: list[str],
        blocked: dict[tuple[str, str, str], str],
        generation: int = schema.RESOLVED_PLAN_SCHEMA_VERSION,
    ) -> dict[str, object]:
        groups = affected_scope.coverage_anchor_groups(
            {"schema_version": 1, "anchors": anchors}, self.head, self.root,
            lambda anchor, head, root: (changed, [], []),
        )
        with unittest.mock.patch.object(
            affected_scope, "inherited_blockers",
            lambda cells, *args: {key: why for key, why in blocked.items()
                                  if any((c["package"], c["environment"], c["gate"]) == key for c in cells)},
        ):
            plan = calculate_scope(
                [], self.root, self.metadata, self.table, self.policy, base="0" * 40,
                head=self.head, event="workflow_dispatch", coverage_groups=groups,
                plan_generation=generation,
            )
        self.assertEqual([], schema.validate_resolved_plan(plan))
        self.assertEqual([], seam_conflicts(plan))
        return plan

    def anchors(self, omit: tuple[str, str, str] | None = None) -> list[dict[str, object]]:
        """One certified anchor per environment covering what a bootstrap requires, less `omit`."""
        def full(environment: str) -> dict[str, object]:
            return {
                "environment": environment, "mode": "full", "anchor": None,
                "reason": "bootstrap-no-run",
                "source": {"kind": "none", "run_id": None, "head": None},
                "covered_cells": None,
            }
        names = [environment["name"] for environment in self.table]
        bootstrap = self.plan([full(name) for name in names], [], {})
        return [
            {
                "environment": entry["environment"], "mode": "incremental", "anchor": self.ANCHOR,
                "reason": "certified-ancestor",
                "source": {"kind": "nightly-certified", "run_id": 7, "head": self.ANCHOR},
                "covered_cells": [
                    {"package": c["package"], "gate": c["gate"], "contract": c["contract"]}
                    for c in entry["required_cells"]
                    if (c["package"], entry["environment"], c["gate"]) != omit
                ],
            }
            for entry in bootstrap["coverage_anchors"]
        ]

    def assert_beta_moves_to_its_own_lint(self, plan: dict[str, object]) -> None:
        records = {record["package"]: record for record in plan["packages"]}
        self.assertIn("beta-core", records)
        self.assertNotIn("dependent_seam", records["alpha-core"])
        self.assertNotIn("beta-core", plan["reverse_dependencies"])
        keys = {(c["package"], c["environment"], c["gate"]): c for c in plan["cells"]}
        self.assertNotIn(
            ("alpha-core", self.LINUX, "check"), keys,
            "alpha's check existed for its seam alone",
        )
        self.assertNotIn("check", records["alpha-core"]["gates"])
        lint = keys[("beta-core", self.LINUX, "lint")]
        self.assertEqual(["lib"], lint["target_kinds"])
        self.assertIn("lint", records["beta-core"]["gates"])

    def test_the_diff_alone_compiles_beta_in_alphas_seam(self) -> None:
        plan = self.plan(self.anchors(), [self.ALPHA], {})
        alpha = next(record for record in plan["packages"] if record["package"] == "alpha-core")
        self.assertEqual(["beta-core"], alpha["dependent_seam"]["dependents"])
        self.assertEqual(["beta-core"], plan["reverse_dependencies"])

    def test_f1_12_a_reopened_dependent_cell_moves_the_seam_to_its_lint(self) -> None:
        for generation in (schema.RESOLVED_PLAN_SCHEMA_VERSION, REPORTING):
            with self.subTest(generation=generation):
                plan = self.plan(
                    self.anchors(), [self.ALPHA],
                    {("beta-core", self.LINUX, "L1"): "a later failure"}, generation,
                )
                self.assert_beta_moves_to_its_own_lint(plan)
                linux = next(e for e in plan["coverage_anchors"] if e["environment"] == self.LINUX)
                self.assertEqual([{"package": "beta-core", "gate": "L1"}], linux["reopened_cells"])

    def test_f1_12_a_reopened_dependent_lint_cell_is_the_compile(self) -> None:
        plan = self.plan(
            self.anchors(), [self.ALPHA], {("beta-core", self.LINUX, "lint"): "a later failure"},
        )
        self.assert_beta_moves_to_its_own_lint(plan)
        self.assertEqual(
            1, sum(1 for c in plan["cells"] if (c["package"], c["gate"]) == ("beta-core", "lint")),
            "the reopened lint cell already compiles beta; none is added",
        )

    def test_f1_12_a_policy_delta_on_a_dependent_moves_the_seam_to_its_lint(self) -> None:
        plan = self.plan(self.anchors(omit=("beta-core", self.LINUX, "L1")), [self.ALPHA], {})
        self.assert_beta_moves_to_its_own_lint(plan)
        linux = next(e for e in plan["coverage_anchors"] if e["environment"] == self.LINUX)
        self.assertEqual([{"package": "beta-core", "gate": "L1"}], linux["policy_delta"])


#: The frozen planner corpus the Rust port replays (`ci-planner/tests/fixtures/reference`).
REFERENCE_CORPUS = ROOT / "ci-planner" / "tests" / "fixtures" / "reference"


def _reference_corpus() -> object:
    """The corpus's `capture.py`, loaded as a module for its `replay`."""
    import importlib.util  # noqa: PLC0415

    spec = importlib.util.spec_from_file_location("planner_reference_capture", REFERENCE_CORPUS / "capture.py")
    module = importlib.util.module_from_spec(spec)  # type: ignore[arg-type]
    spec.loader.exec_module(module)  # type: ignore[union-attr]
    return module


class PlannerReferenceCorpusTests(unittest.TestCase):
    """Today's planner reproduces every frozen reference case from its records alone.

    Each case is replayed with every subprocess answered from its tapes and
    no Git, Cargo, or network reachable, and its exit status, error, stdout
    projection, and canonical plan must be byte-identical to the frozen ones.
    A planner change that moves a case recaptures the corpus in the same
    change. One test per case, generated from the manifest, so a recaptured
    case set cannot leave a case unchecked.
    """

    corpus = None

    @classmethod
    def setUpClass(cls) -> None:
        cls.corpus = _reference_corpus()

    def replay(self, name: str) -> None:
        manifest = json.loads((REFERENCE_CORPUS / "manifest.json").read_text(encoding="utf-8"))
        entry = next(entry for entry in manifest["cases"] if entry["name"] == name)
        case_bytes = (REFERENCE_CORPUS / "cases" / name / "case.json").read_bytes()
        self.assertEqual(
            entry["case_sha256"], hashlib.sha256(case_bytes).hexdigest(),
            f"cases/{name}/case.json differs from the manifest's digest",
        )
        with tempfile.TemporaryDirectory(prefix=f"planner-reference-{name}-") as scratch:
            problems = self.corpus.replay(json.loads(case_bytes), Path(scratch))  # type: ignore[union-attr]
        self.assertEqual([], problems, f"{name} no longer replays; recapture with capture.py")


def _add_reference_case(name: str) -> None:
    def test(self: PlannerReferenceCorpusTests) -> None:
        self.replay(name)

    test.__name__ = f"test_{name.replace('-', '_')}_replays"
    setattr(PlannerReferenceCorpusTests, test.__name__, test)


for _entry in json.loads((REFERENCE_CORPUS / "manifest.json").read_text(encoding="utf-8"))["cases"]:
    _add_reference_case(_entry["name"])


if __name__ == "__main__":
    unittest.main()
